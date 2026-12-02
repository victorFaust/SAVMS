import { describe, expect, it } from "vitest";
import en from "@/lib/i18n/messages/en";
import fr from "@/lib/i18n/messages/fr";
import pt from "@/lib/i18n/messages/pt";
import { translate } from "@/lib/i18n";

function leaves(obj: object, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "string" ? [`${prefix}${k}`] : leaves(v as object, `${prefix}${k}.`),
  );
}

function placeholders(locale: object, key: string): string[] {
  const v = key.split(".").reduce<unknown>((n, p) => (n as Record<string, unknown>)[p], locale) as string;
  return (v.match(/\{\w+\}/g) ?? []).sort();
}

describe("translations", () => {
  const keys = leaves(en);

  it.each([["fr", fr], ["pt", pt]] as const)("%s has exactly the English keys", (_, cat) => {
    expect(leaves(cat).sort()).toEqual([...keys].sort());
  });

  it.each([["fr", fr], ["pt", pt]] as const)("%s keeps every {placeholder}", (_, cat) => {
    for (const k of keys) expect(placeholders(cat, k), k).toEqual(placeholders(en, k));
  });

  it("interpolates variables", () => {
    expect(translate("fr", "dashboard.welcome", { name: "Ada" })).toBe("Bienvenue, Ada");
  });
});
