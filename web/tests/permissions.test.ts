import { describe, expect, it } from "vitest";
import { can, canAny, TENANT, type Grant } from "@/lib/auth/permissions";

const SITE_A = "0193a000-0000-7000-8000-00000000000a";
const SITE_B = "0193a000-0000-7000-8000-00000000000b";

describe("can()", () => {
  it("tenant-wide grants cover every scope", () => {
    const grants = [{ permission: "sites.read", scope_type: "tenant" }] as Grant[];
    expect(can(grants, "sites.read", TENANT)).toBe(true);
    expect(can(grants, "sites.read", { scope_type: "site", scope_id: SITE_A })).toBe(true);
    expect(can(grants, "sites.manage")).toBe(false);
  });

  it("site grants only cover that site", () => {
    const grants = [{ permission: "sites.read", scope_type: "site", scope_id: SITE_A }] as Grant[];
    expect(can(grants, "sites.read", { scope_type: "site", scope_id: SITE_A })).toBe(true);
    expect(can(grants, "sites.read", { scope_type: "site", scope_id: SITE_B })).toBe(false);
    expect(can(grants, "sites.read", TENANT)).toBe(false);
    expect(canAny(grants, "sites.read")).toBe(true);
  });
});
