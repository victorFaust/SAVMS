"use client";

import { useState } from "react";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { tenantKey, useSession } from "@/lib/session";
import { TENANT } from "@/lib/auth/permissions";
import { useDepartments } from "@/features/departments/hooks";
import { RequirePermission } from "@/components/require-permission";
import {
  Alert,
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

type User = Schemas["UserView"];
type ScopeType = "tenant" | "site" | "department";

function InviteForm({ onSent }: { onSent: (email: string) => void }) {
  const { t } = useI18n();
  const { tenantId, sites, canAny } = useSession();
  const roles = useQuery({
    queryKey: tenantKey(tenantId, "roles"),
    queryFn: () => api<Schemas["RoleView"][]>("/roles"),
    enabled: canAny("roles.read"),
  });
  const departments = useDepartments();
  const [email, setEmail] = useState("");
  const [roleKey, setRoleKey] = useState("employee");
  const [scopeType, setScopeType] = useState<ScopeType>("tenant");
  const [scopeId, setScopeId] = useState("");
  const [touched, setTouched] = useState(false);

  const invite = useMutation({
    mutationFn: () =>
      api<Schemas["InviteResponse"]>("/users/invitations", {
        method: "POST",
        body: { email, role_key: roleKey, scope_type: scopeType, scope_id: scopeType === "tenant" ? null : scopeId },
      }),
    onSuccess: () => onSent(email),
  });

  const targets =
    scopeType === "site"
      ? sites.map((s) => ({ value: s.id, label: s.name }))
      : (departments.data ?? []).filter((d) => d.status === "active").map((d) => ({ value: d.id, label: d.name }));

  const emailError = touched && !/^\S+@\S+\.\S+$/.test(email) ? t("errors.invalid_email") : undefined;
  const targetError = touched && scopeType !== "tenant" && !scopeId ? t("errors.required") : undefined;

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        setTouched(true);
        if (/^\S+@\S+\.\S+$/.test(email) && (scopeType === "tenant" || scopeId)) invite.mutate();
      }}
    >
      {invite.error && <ErrorAlert error={invite.error} />}
      <TextField label={t("users.email")} type="email" value={email} onChange={(e) => setEmail(e.target.value)} error={emailError} />
      <SelectField
        label={t("users.role")}
        value={roleKey}
        onChange={(e) => setRoleKey(e.target.value)}
        options={(roles.data ?? [{ key: "employee", name: "Employee / contractor" }]).map((r) => ({ value: r.key, label: r.name }))}
      />
      <SelectField
        label={t("users.scope")}
        value={scopeType}
        onChange={(e) => {
          setScopeType(e.target.value as ScopeType);
          setScopeId("");
        }}
        options={[
          { value: "tenant", label: t("users.scopeTenant") },
          { value: "site", label: t("users.scopeSite") },
          { value: "department", label: t("users.scopeDepartment") },
        ]}
      />
      {scopeType !== "tenant" && (
        <SelectField
          label={t("users.scopeTarget")}
          value={scopeId}
          onChange={(e) => setScopeId(e.target.value)}
          error={targetError}
          options={[{ value: "", label: "—" }, ...targets]}
        />
      )}
      <Button type="submit" loading={invite.isPending} className="self-start">
        {t("users.invite")}
      </Button>
    </form>
  );
}

function UsersList() {
  const { t } = useI18n();
  const { tenantId, me, can } = useSession();
  const qc = useQueryClient();
  const [inviting, setInviting] = useState(false);
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<User | null>(null);

  const users = useInfiniteQuery({
    queryKey: tenantKey(tenantId, "users"),
    queryFn: ({ pageParam }) =>
      api<Schemas["Page_UserView"]>(`/users${pageParam ? `?cursor=${encodeURIComponent(pageParam)}` : ""}`),
    initialPageParam: "",
    getNextPageParam: (last) => last.next_cursor ?? undefined,
  });

  const deactivate = useMutation({
    mutationFn: (id: string) => api(`/users/${id}/deactivate`, { method: "POST" }),
    onSuccess: () => {
      setConfirming(null);
      return qc.invalidateQueries({ queryKey: tenantKey(tenantId, "users") });
    },
  });

  const rows = users.data?.pages.flatMap((p) => p.items) ?? [];
  const canInvite = can("users.invite", TENANT);
  const canDeactivate = can("users.deactivate", TENANT);

  return (
    <>
      <PageHeader
        title={t("users.title")}
        actions={
          canInvite && (
            <Button
              onClick={() => {
                setSentTo(null);
                setInviting(true);
              }}
            >
              {t("users.invite")}
            </Button>
          )
        }
      />
      {sentTo && (
        <div className="mb-4">
          <Alert tone="success">{t("users.inviteSent", { email: sentTo })}</Alert>
        </div>
      )}
      {users.error && <ErrorAlert error={users.error} onRetry={() => users.refetch()} />}
      {users.isPending && <PageLoading />}
      {!users.isPending && rows.length === 0 && <EmptyState>{t("users.empty")}</EmptyState>}
      {rows.length > 0 && (
        <Table caption={t("users.title")}>
          <thead>
            <tr>
              <Th>{t("users.name")}</Th>
              <Th>{t("users.email")}</Th>
              <Th>{t("users.roles")}</Th>
              <Th>{t("users.status")}</Th>
              <Th>{t("users.security")}</Th>
              {canDeactivate && (
                <Th>
                  <span className="sr-only">{t("users.actions")}</span>
                </Th>
              )}
            </tr>
          </thead>
          <tbody>
            {rows.map((u) => {
              const self = u.id === me.user.id;
              return (
                <tr key={u.id}>
                  <Td className="font-medium">
                    {u.full_name}
                    {self && <span className="ml-1 text-ink-muted">({t("users.you")})</span>}
                  </Td>
                  <Td>{u.email}</Td>
                  <Td>{u.roles.join(", ") || "—"}</Td>
                  <Td>
                    <StatusBadge tone={u.status === "active" ? "good" : "neutral"}>
                      {t(u.status === "active" ? "status.active" : "status.deactivated")}
                    </StatusBadge>
                  </Td>
                  <Td>
                    <StatusBadge tone={u.mfa_enabled ? "good" : "warn"}>{t(u.mfa_enabled ? "status.mfa_on" : "status.mfa_off")}</StatusBadge>
                  </Td>
                  {canDeactivate && (
                    <Td className="text-right">
                      {!self && u.status === "active" && (
                        <Button variant="ghost" onClick={() => setConfirming(u)} aria-label={`${t("users.deactivate")} ${u.full_name}`}>
                          {t("users.deactivate")}
                        </Button>
                      )}
                    </Td>
                  )}
                </tr>
              );
            })}
          </tbody>
        </Table>
      )}
      {users.hasNextPage && (
        <Button variant="secondary" className="mt-4" loading={users.isFetchingNextPage} onClick={() => users.fetchNextPage()}>
          {t("users.loadMore")}
        </Button>
      )}

      <Modal open={inviting} onClose={() => setInviting(false)} title={t("users.inviteTitle")}>
        <InviteForm
          onSent={(email) => {
            setInviting(false);
            setSentTo(email);
          }}
        />
      </Modal>
      <Modal open={confirming !== null} onClose={() => setConfirming(null)} title={t("users.deactivate")}>
        {confirming && (
          <div className="flex flex-col gap-4">
            <p>{t("users.deactivateConfirm", { name: confirming.full_name })}</p>
            {deactivate.error && <ErrorAlert error={deactivate.error} />}
            <div className="flex gap-3">
              <Button variant="danger" loading={deactivate.isPending} onClick={() => deactivate.mutate(confirming.id)}>
                {t("users.deactivate")}
              </Button>
              <Button variant="secondary" onClick={() => setConfirming(null)}>
                {t("common.cancel")}
              </Button>
            </div>
          </div>
        )}
      </Modal>
    </>
  );
}

export default function UsersPage() {
  return (
    <RequirePermission permission="users.read">
      <UsersList />
    </RequirePermission>
  );
}
