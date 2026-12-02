"use client";

import { useState } from "react";
import { useI18n } from "@/lib/i18n";
import { useSession } from "@/lib/session";
import { TENANT } from "@/lib/auth/permissions";
import { useCreateDepartment, useDepartments, useUpdateDepartment } from "@/features/departments/hooks";
import { RequirePermission } from "@/components/require-permission";
import {
  Button,
  EmptyState,
  ErrorAlert,
  Modal,
  PageHeader,
  PageLoading,
  SelectField,
  StatusBadge,
  Table,
  Td,
  TextField,
  Th,
} from "@/components/ui";

function AddDepartment({ onDone }: { onDone: () => void }) {
  const { t } = useI18n();
  const { sites } = useSession();
  const departments = useDepartments();
  const create = useCreateDepartment();
  const [name, setName] = useState("");
  const [siteId, setSiteId] = useState("");
  const [parentId, setParentId] = useState("");
  const [touched, setTouched] = useState(false);

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        setTouched(true);
        if (!name.trim()) return;
        create.mutate({ name: name.trim(), site_id: siteId || null, parent_id: parentId || null }, { onSuccess: onDone });
      }}
    >
      {create.error && <ErrorAlert error={create.error} />}
      <TextField
        label={t("departments.name")}
        value={name}
        onChange={(e) => setName(e.target.value)}
        error={touched && !name.trim() ? t("errors.required") : undefined}
      />
      <SelectField
        label={t("departments.site")}
        optional
        value={siteId}
        onChange={(e) => setSiteId(e.target.value)}
        options={[{ value: "", label: t("common.none") }, ...sites.map((s) => ({ value: s.id, label: s.name }))]}
      />
      <SelectField
        label={t("departments.parent")}
        optional
        value={parentId}
        onChange={(e) => setParentId(e.target.value)}
        options={[
          { value: "", label: t("common.none") },
          ...(departments.data ?? []).filter((d) => d.status === "active").map((d) => ({ value: d.id, label: d.name })),
        ]}
      />
      <Button type="submit" loading={create.isPending} className="self-start">
        {t("common.create")}
      </Button>
    </form>
  );
}

function DepartmentsList() {
  const { t } = useI18n();
  const { sites, can } = useSession();
  const departments = useDepartments();
  const update = useUpdateDepartment();
  const [adding, setAdding] = useState(false);
  const manage = can("departments.manage", TENANT);

  const byId = new Map((departments.data ?? []).map((d) => [d.id, d.name]));
  const siteName = new Map(sites.map((s) => [s.id, s.name]));

  return (
    <>
      <PageHeader title={t("departments.title")} actions={manage && <Button onClick={() => setAdding(true)}>{t("departments.add")}</Button>} />
      {update.error && <ErrorAlert error={update.error} />}
      {departments.error && <ErrorAlert error={departments.error} onRetry={() => departments.refetch()} />}
      {departments.isPending && <PageLoading />}
      {departments.data?.length === 0 && <EmptyState>{t("departments.empty")}</EmptyState>}
      {departments.data && departments.data.length > 0 && (
        <Table caption={t("departments.title")}>
          <thead>
            <tr>
              <Th>{t("departments.name")}</Th>
              <Th>{t("departments.site")}</Th>
              <Th>{t("departments.parent")}</Th>
              <Th>{t("departments.status")}</Th>
              {manage && (
                <Th>
                  <span className="sr-only">{t("users.actions")}</span>
                </Th>
              )}
            </tr>
          </thead>
          <tbody>
            {departments.data.map((d) => (
              <tr key={d.id}>
                <Td className="font-medium">{d.name}</Td>
                <Td>{(d.site_id && siteName.get(d.site_id)) || "—"}</Td>
                <Td>{(d.parent_id && byId.get(d.parent_id)) || "—"}</Td>
                <Td>
                  <StatusBadge tone={d.status === "active" ? "good" : "neutral"}>
                    {t(d.status === "active" ? "status.active" : "status.archived")}
                  </StatusBadge>
                </Td>
                {manage && (
                  <Td className="text-right">
                    <Button
                      variant="ghost"
                      onClick={() => update.mutate({ id: d.id, status: d.status === "active" ? "archived" : "active" })}
                      aria-label={`${t(d.status === "active" ? "common.archive" : "common.restore")} ${d.name}`}
                    >
                      {t(d.status === "active" ? "common.archive" : "common.restore")}
                    </Button>
                  </Td>
                )}
              </tr>
            ))}
          </tbody>
        </Table>
      )}
      <Modal open={adding} onClose={() => setAdding(false)} title={t("departments.add")}>
        <AddDepartment onDone={() => setAdding(false)} />
      </Modal>
    </>
  );
}

export default function DepartmentsPage() {
  return (
    <RequirePermission permission="departments.read">
      <DepartmentsList />
    </RequirePermission>
  );
}
