"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useId, useState } from "react";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { useSession } from "@/lib/session";
import { Alert } from "@/components/ui";
import { LanguageSelect } from "@/components/language-select";

interface NavItem {
  href: string;
  label: MessageKey;
  /** Shown only if the user holds this permission in some scope. */
  permission?: string;
}

const NAV: { heading?: MessageKey; items: NavItem[] }[] = [
  { items: [{ href: "/dashboard", label: "nav.dashboard" }] },
  {
    heading: "nav.settings",
    items: [
      { href: "/settings/sites", label: "nav.sites", permission: "sites.read" },
      { href: "/settings/departments", label: "nav.departments", permission: "departments.read" },
      { href: "/settings/users", label: "nav.users", permission: "users.read" },
    ],
  },
];

function TenantSwitcher() {
  const { me, switchTenant } = useSession();
  const { t } = useI18n();
  const id = useId();
  if (me.memberships.length < 2) {
    return <span className="truncate text-sm font-semibold">{me.tenant.name}</span>;
  }
  return (
    <div className="flex items-center gap-2">
      <label htmlFor={id} className="sr-only">
        {t("nav.tenant")}
      </label>
      <select
        id={id}
        value={me.tenant.id}
        onChange={(e) => void switchTenant(e.target.value)}
        className="min-h-9 max-w-48 rounded-md border border-line bg-white px-2 text-sm font-semibold"
      >
        {me.memberships.map((m) => (
          <option key={m.tenant_id} value={m.tenant_id}>
            {m.tenant_name}
          </option>
        ))}
      </select>
    </div>
  );
}

function SiteSelector() {
  const { sites, siteId, setSiteId } = useSession();
  const { t } = useI18n();
  const id = useId();
  if (sites.length === 0) return null;
  return (
    <div className="flex items-center gap-2 text-sm">
      <label htmlFor={id} className="text-ink-muted">
        {t("nav.site")}
      </label>
      <select
        id={id}
        value={siteId ?? ""}
        onChange={(e) => setSiteId(e.target.value || null)}
        className="min-h-9 max-w-48 rounded-md border border-line bg-white px-2"
      >
        <option value="">{t("nav.allSites")}</option>
        {sites.map((s) => (
          <option key={s.id} value={s.id}>
            {s.name}
          </option>
        ))}
      </select>
    </div>
  );
}

function TenantStatusBanner() {
  const { me } = useSession();
  const { t } = useI18n();
  const s = me.tenant.status;
  if (s !== "grace" && s !== "read_only" && s !== "suspended") return null;
  return (
    <div className="px-4 pt-4 sm:px-8">
      <Alert tone={s === "grace" ? "warning" : "error"}>{t(`readOnly.${s}`)}</Alert>
    </div>
  );
}

export function AppShell({ children }: { children: React.ReactNode }) {
  const { me, canAny, signOut } = useSession();
  const { t } = useI18n();
  const pathname = usePathname();
  const [menuOpen, setMenuOpen] = useState(false);

  const nav = NAV.map((group) => ({
    ...group,
    items: group.items.filter((i) => !i.permission || canAny(i.permission)),
  })).filter((g) => g.items.length > 0);

  return (
    <div className="min-h-screen">
      <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-4 focus:z-50 focus:rounded focus:bg-white focus:px-4 focus:py-2">
        {t("nav.skipToContent")}
      </a>
      <header className="sticky top-0 z-30 flex flex-wrap items-center gap-3 border-b border-line bg-white px-4 py-2 sm:px-8">
        <button
          type="button"
          className="rounded-md border border-line px-3 py-1.5 text-sm md:hidden"
          aria-expanded={menuOpen}
          aria-controls="sidebar"
          onClick={() => setMenuOpen((o) => !o)}
        >
          {menuOpen ? t("nav.closeMenu") : t("nav.openMenu")}
        </button>
        <Link href="/dashboard" className="text-lg font-bold text-brand-800">
          SAVMS
        </Link>
        <TenantSwitcher />
        <div className="ml-auto flex flex-wrap items-center gap-4">
          <SiteSelector />
          <LanguageSelect />
          <span className="hidden text-sm text-ink-muted lg:inline">{me.user.full_name}</span>
          <button type="button" onClick={() => void signOut()} className="text-sm font-medium text-brand-700 underline">
            {t("auth.signOut")}
          </button>
        </div>
      </header>

      <div className="flex">
        <nav
          id="sidebar"
          aria-label={t("nav.main")}
          className={`${menuOpen ? "block" : "hidden"} fixed inset-y-0 top-[57px] z-20 w-64 border-r border-line bg-white p-4 md:static md:block md:min-h-[calc(100vh-57px)]`}
        >
          {nav.map((group, gi) => (
            <div key={gi} className="mb-6">
              {group.heading && (
                <h2 className="mb-2 px-3 text-xs font-semibold uppercase tracking-wide text-ink-muted">{t(group.heading)}</h2>
              )}
              <ul className="flex flex-col gap-1">
                {group.items.map((item) => {
                  const active = pathname === item.href || pathname.startsWith(`${item.href}/`);
                  return (
                    <li key={item.href}>
                      <Link
                        href={item.href}
                        aria-current={active ? "page" : undefined}
                        onClick={() => setMenuOpen(false)}
                        className={`block rounded-md px-3 py-2 text-sm ${active ? "bg-brand-50 font-semibold text-brand-800" : "text-ink hover:bg-surface-muted"}`}
                      >
                        {t(item.label)}
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </nav>
        <div className="min-w-0 flex-1">
          <TenantStatusBanner />
          <main id="main" tabIndex={-1} className="mx-auto max-w-6xl px-4 py-8 sm:px-8">
            {children}
          </main>
        </div>
      </div>
    </div>
  );
}
