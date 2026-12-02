"use client";

import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import en, { type Messages } from "./messages/en";
import fr from "./messages/fr";
import pt from "./messages/pt";
import { ApiError, NetworkError } from "@/lib/api/client";

export const LOCALES = ["en", "fr", "pt"] as const;
export type Locale = (typeof LOCALES)[number];
export const LOCALE_NAMES: Record<Locale, string> = { en: "English", fr: "Français", pt: "Português" };

const CATALOGUES: Record<Locale, Messages> = { en, fr, pt };
const STORAGE_KEY = "savms_locale";

type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type MessageKey = Leaves<Messages>;

export function isLocale(v: unknown): v is Locale {
  return typeof v === "string" && (LOCALES as readonly string[]).includes(v);
}

export function translate(locale: Locale, key: string, vars?: Record<string, string | number>): string {
  const lookup = (cat: Messages) =>
    key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown> | undefined)?.[part], cat);
  const raw = lookup(CATALOGUES[locale]) ?? lookup(en);
  const text = typeof raw === "string" ? raw : key;
  return vars ? text.replace(/\{(\w+)\}/g, (m, name) => (name in vars ? String(vars[name]) : m)) : text;
}

interface I18n {
  locale: Locale;
  setLocale: (l: Locale) => void;
  t: (key: MessageKey, vars?: Record<string, string | number>) => string;
  /** Human message for any thrown error, using the API error code when we have a translation. */
  errorMessage: (e: unknown) => string;
}

const I18nContext = createContext<I18n | null>(null);

function initialLocale(): Locale {
  if (typeof window === "undefined") return "en";
  const stored = window.localStorage.getItem(STORAGE_KEY);
  if (isLocale(stored)) return stored;
  const browser = navigator.language.slice(0, 2);
  return isLocale(browser) ? browser : "en";
}

export function I18nProvider({ children }: { children: React.ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>("en");

  useEffect(() => {
    // Read the saved/browser language after hydration to avoid a server/client mismatch.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setLocaleState(initialLocale());
  }, []);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const setLocale = useCallback((l: Locale) => {
    window.localStorage.setItem(STORAGE_KEY, l);
    setLocaleState(l);
  }, []);

  const value = useMemo<I18n>(() => {
    const t = (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars);
    const errorMessage = (e: unknown) => {
      if (e instanceof NetworkError) return t("errors.network");
      if (e instanceof ApiError) {
        const known = translate(locale, `errors.${e.code}`);
        if (known !== `errors.${e.code}`) return known;
        if (e.status === 403) return t("errors.forbidden");
        if (e.status === 404) return t("errors.not_found");
      }
      return t("errors.generic");
    };
    return { locale, setLocale, t, errorMessage };
  }, [locale, setLocale]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used inside I18nProvider");
  return ctx;
}
