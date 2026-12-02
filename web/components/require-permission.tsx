"use client";

import { useI18n } from "@/lib/i18n";
import { useSession } from "@/lib/session";
import { Card } from "@/components/ui";

/** Shows an "insufficient access" page naming the missing permission. The API enforces it regardless. */
export function RequirePermission({ permission, children }: { permission: string; children: React.ReactNode }) {
  const { canAny } = useSession();
  const { t } = useI18n();
  if (canAny(permission)) return <>{children}</>;
  return (
    <Card className="mx-auto mt-8 max-w-lg">
      <h1 className="mb-2 text-xl font-semibold">{t("forbidden.title")}</h1>
      <p className="text-sm text-ink-muted">{t("forbidden.help", { permission })}</p>
    </Card>
  );
}
