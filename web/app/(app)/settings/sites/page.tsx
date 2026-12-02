"use client";

import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { tenantKey, useSession } from "@/lib/session";
import { formatInZone } from "@/lib/time";
import { TENANT } from "@/lib/auth/permissions";
import { SiteForm } from "@/features/sites/site-form";
import { RequirePermission } from "@/components/require-permission";
import { Button, EmptyState, ErrorAlert, Modal, PageHeader, PageLoading, StatusBadge, Table, Td, Th } from "@/components/ui";

type Site = Schemas["SiteView"];

function SitesList() {
  const { t, locale } = useI18n();
  const { tenantId, can } = useSession();
  const qc = useQueryClient();
  const sites = useQuery({ queryKey: tenantKey(tenantId, "sites"), queryFn: () => api<Site[]>("/sites") });
  const [editing, setEditing] = useState<Site | "new" | null>(null);

  const setStatus = useMutation({
    mutationFn: ({ id, status }: { id: string; status: string }) =>
      api<Site>(`/sites/${id}`, { method: "PATCH", body: { status } }),
    onSuccess: () => qc.invalidateQueries({ queryKey: tenantKey(tenantId, "sites") }),
  });

  const canCreate = can("sites.manage", TENANT);
  return (
    <>
      <PageHeader title={t("sites.title")} actions={canCreate && <Button onClick={() => setEditing("new")}>{t("sites.add")}</Button>} />
      {setStatus.error && <ErrorAlert error={setStatus.error} />}
      {sites.error && <ErrorAlert error={sites.error} onRetry={() => sites.refetch()} />}
      {sites.isPending && <PageLoading />}
      {sites.data?.length === 0 && <EmptyState>{t("sites.empty")}</EmptyState>}
      {sites.data && sites.data.length > 0 && (
        <Table caption={t("sites.title")}>
          <thead>
            <tr>
              <Th>{t("sites.name")}</Th>
              <Th>{t("sites.timezone")}</Th>
              <Th>{t("sites.address")}</Th>
              <Th>{t("sites.status")}</Th>
              <Th>{t("sites.created")}</Th>
              <Th>
                <span className="sr-only">{t("users.actions")}</span>
              </Th>
            </tr>
          </thead>
          <tbody>
            {sites.data.map((s) => {
              const manage = can("sites.manage", { scope_type: "site", scope_id: s.id });
              return (
                <tr key={s.id}>
                  <Td className="font-medium">{s.name}</Td>
                  <Td>{s.timezone}</Td>
                  <Td>{s.address ?? "—"}</Td>
                  <Td>
                    <StatusBadge tone={s.status === "active" ? "good" : "neutral"}>
                      {t(s.status === "active" ? "status.active" : "status.archived")}
                    </StatusBadge>
                  </Td>
                  <Td>{formatInZone(s.created_at, s.timezone, locale, { dateStyle: "medium" })}</Td>
                  <Td className="whitespace-nowrap text-right">
                    {manage && (
                      <div className="flex justify-end gap-2">
                        <Button variant="ghost" onClick={() => setEditing(s)} aria-label={`${t("common.edit")} ${s.name}`}>
                          {t("common.edit")}
                        </Button>
                        <Button
                          variant="ghost"
                          onClick={() => setStatus.mutate({ id: s.id, status: s.status === "active" ? "archived" : "active" })}
                          aria-label={`${t(s.status === "active" ? "common.archive" : "common.restore")} ${s.name}`}
                        >
                          {t(s.status === "active" ? "common.archive" : "common.restore")}
                        </Button>
                      </div>
                    )}
                  </Td>
                </tr>
              );
            })}
          </tbody>
        </Table>
      )}
      <Modal
        open={editing !== null}
        onClose={() => setEditing(null)}
        title={editing === "new" ? t("sites.add") : t("sites.editTitle")}
      >
        {editing !== null && (
          <SiteForm site={editing === "new" ? undefined : editing} onDone={() => setEditing(null)} />
        )}
      </Modal>
    </>
  );
}

export default function SitesPage() {
  return (
    <RequirePermission permission="sites.read">
      <SitesList />
    </RequirePermission>
  );
}
