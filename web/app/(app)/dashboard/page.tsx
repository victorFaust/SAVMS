"use client";

import { useEffect, useState } from "react";
import { useI18n } from "@/lib/i18n";
import { useSession } from "@/lib/session";
import { formatInZone, zoneLabel } from "@/lib/time";
import { Card, PageHeader } from "@/components/ui";

function useNow(intervalMs = 30_000) {
  const [now, setNow] = useState<Date | null>(null);
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setNow(new Date());
    const id = setInterval(() => setNow(new Date()), intervalMs);
    return () => clearInterval(id);
  }, [intervalMs]);
  return now;
}

export default function DashboardPage() {
  const { t, locale } = useI18n();
  const { me, sites, siteId } = useSession();
  const now = useNow();
  const shown = siteId ? sites.filter((s) => s.id === siteId) : sites;

  return (
    <>
      <PageHeader title={t("dashboard.title")} />
      <Card>
        <h2 className="mb-2 text-lg font-semibold">{t("dashboard.welcome", { name: me.user.full_name })}</h2>
        <p className="text-sm text-ink-muted">{t("dashboard.comingSoon")}</p>
        {now && shown.length > 0 && (
          <ul className="mt-4 flex flex-col gap-1 text-sm">
            {shown.map((s) => {
              const iso = now.toISOString();
              const time = `${formatInZone(iso, s.timezone, locale, { timeStyle: "short" })} ${zoneLabel(iso, s.timezone, locale)}`;
              return <li key={s.id}>{t("dashboard.siteTime", { site: s.name, time })}</li>;
            })}
          </ul>
        )}
      </Card>
    </>
  );
}
