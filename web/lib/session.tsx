"use client";

import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRouter } from "next/navigation";
import { api, type Schemas } from "@/lib/api/client";
import { can as canFn, canAny as canAnyFn, type Scope } from "@/lib/auth/permissions";
import { isLocale, useI18n } from "@/lib/i18n";

export type Me = Schemas["Me"];
export type Site = Schemas["SiteView"];

export const meQueryKey = ["me"] as const;

export function useMeQuery() {
  return useQuery({ queryKey: meQueryKey, queryFn: () => api<Me>("/me"), staleTime: 60_000 });
}

/** Query keys for tenant data always start with the tenant id, so switching tenant can never show cached data from another one. */
export function tenantKey(tenantId: string, ...rest: unknown[]) {
  return ["t", tenantId, ...rest] as const;
}

interface Session {
  me: Me;
  tenantId: string;
  can: (permission: string, scope?: Scope) => boolean;
  canAny: (permission: string) => boolean;
  sites: Site[];
  /** null means "all sites". */
  siteId: string | null;
  setSiteId: (id: string | null) => void;
  switchTenant: (tenantId: string) => Promise<void>;
  signOut: () => Promise<void>;
}

const SessionContext = createContext<Session | null>(null);

function siteStorageKey(me: Me) {
  return `savms_site:${me.user.id}:${me.tenant.id}`;
}

export function SessionProvider({ me, children }: { me: Me; children: React.ReactNode }) {
  const qc = useQueryClient();
  const router = useRouter();
  const { setLocale } = useI18n();
  const tenantId = me.tenant.id;

  useEffect(() => {
    if (isLocale(me.user.locale)) setLocale(me.user.locale);
  }, [me.user.locale, setLocale]);

  const canReadSites = canAnyFn(me.permissions, "sites.read");
  const sitesQuery = useQuery({
    queryKey: tenantKey(tenantId, "sites"),
    queryFn: () => api<Site[]>("/sites"),
    enabled: canReadSites && !me.mfa_enrolment_required,
  });
  const sites = useMemo(() => (sitesQuery.data ?? []).filter((s) => s.status === "active"), [sitesQuery.data]);

  const [siteId, setSiteIdState] = useState<string | null>(null);
  useEffect(() => {
    const stored = window.localStorage.getItem(siteStorageKey(me));
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setSiteIdState(stored && sites.some((s) => s.id === stored) ? stored : null);
  }, [me, sites]);

  const setSiteId = useCallback(
    (id: string | null) => {
      if (id) window.localStorage.setItem(siteStorageKey(me), id);
      else window.localStorage.removeItem(siteStorageKey(me));
      setSiteIdState(id);
    },
    [me],
  );

  const switchTenant = useCallback(
    async (next: string) => {
      await api("/auth/switch-tenant", { method: "POST", body: { tenant_id: next } });
      qc.clear();
      await qc.invalidateQueries();
    },
    [qc],
  );

  const signOut = useCallback(async () => {
    try {
      await api("/auth/logout", { method: "POST" });
    } finally {
      qc.clear();
      router.replace("/login");
    }
  }, [qc, router]);

  const value = useMemo<Session>(
    () => ({
      me,
      tenantId,
      can: (p, scope) => canFn(me.permissions, p, scope),
      canAny: (p) => canAnyFn(me.permissions, p),
      sites,
      siteId,
      setSiteId,
      switchTenant,
      signOut,
    }),
    [me, tenantId, sites, siteId, setSiteId, switchTenant, signOut],
  );

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

export function useSession(): Session {
  const ctx = useContext(SessionContext);
  if (!ctx) throw new Error("useSession must be used inside SessionProvider");
  return ctx;
}
