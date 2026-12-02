// Client-side permission checks. These only decide what UI to show; the API enforces
// every permission again on each request.

import type { Schemas } from "@/lib/api/client";

export type Grant = Schemas["Grant"];
export type Scope =
  | { scope_type: "tenant" }
  | { scope_type: "site"; scope_id: string }
  | { scope_type: "department"; scope_id: string };

export const TENANT: Scope = { scope_type: "tenant" };

function grantScopeId(g: Grant): string | undefined {
  return "scope_id" in g ? (g.scope_id as string) : undefined;
}

/** Mirrors api/src/authz.rs: a tenant-wide grant covers every scope. */
export function can(grants: Grant[], permission: string, target: Scope = TENANT): boolean {
  return grants.some(
    (g) =>
      g.permission === permission &&
      (g.scope_type === "tenant" ||
        (g.scope_type === target.scope_type &&
          "scope_id" in target &&
          grantScopeId(g) === target.scope_id)),
  );
}

/** True if the permission is held in any scope (e.g. to show a list page). */
export function canAny(grants: Grant[], permission: string): boolean {
  return grants.some((g) => g.permission === permission);
}
