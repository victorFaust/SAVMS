"use client";

import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { MIN_PASSWORD } from "@/lib/forms";
import { Alert, Button, Card, ErrorAlert, PageLoading, TextField } from "@/components/ui";

function InviteForm() {
  const { t } = useI18n();
  const router = useRouter();
  const qc = useQueryClient();
  const token = useSearchParams().get("token") ?? "";
  const [fullName, setFullName] = useState("");
  const [password, setPassword] = useState("");
  const [touched, setTouched] = useState(false);

  const invitation = useQuery({
    queryKey: ["invitation", token],
    queryFn: () => api<Schemas["InvitationView"]>(`/invitations/${encodeURIComponent(token)}`),
    enabled: !!token,
    retry: false,
  });

  const accept = useMutation({
    mutationFn: () =>
      api<Schemas["LoginResponse"]>(`/invitations/${encodeURIComponent(token)}/accept`, {
        method: "POST",
        body: { full_name: fullName || null, password },
      }),
    onSuccess: (res) => {
      qc.clear();
      router.push(res.mfa_required ? "/mfa" : "/dashboard");
    },
  });

  if (!token || invitation.isError) return <Alert tone="error">{t("auth.invite.invalid")}</Alert>;
  if (!invitation.data) return <PageLoading />;
  const inv = invitation.data;
  const existing = inv.existing_account;
  const nameError = touched && !existing && !fullName.trim() ? t("errors.required") : undefined;
  const pwError = touched && !existing && password.length < MIN_PASSWORD ? t("errors.weak_password") : undefined;

  return (
    <>
      <h1 className="mb-2 text-2xl font-semibold">{t("auth.invite.title", { tenant: inv.tenant_name })}</h1>
      <p className="mb-6 text-sm text-ink-muted">
        {t("auth.invite.help", { email: inv.email })} {existing && t("auth.invite.existingHelp")}
      </p>
      <form
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          setTouched(true);
          const valid = existing ? password.length > 0 : fullName.trim() && password.length >= MIN_PASSWORD;
          if (valid) accept.mutate();
        }}
        className="flex flex-col gap-4"
      >
        {accept.error && <ErrorAlert error={accept.error} />}
        {!existing && (
          <TextField label={t("auth.invite.fullName")} autoComplete="name" value={fullName} onChange={(e) => setFullName(e.target.value)} error={nameError} />
        )}
        <TextField
          label={existing ? t("auth.invite.existingPassword") : t("auth.invite.password")}
          type="password"
          autoComplete={existing ? "current-password" : "new-password"}
          hint={existing ? undefined : t("auth.signup.passwordHint")}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          error={pwError}
        />
        <Button type="submit" loading={accept.isPending}>
          {t("auth.invite.submit")}
        </Button>
      </form>
    </>
  );
}

export default function InvitePage() {
  return (
    <Card>
      <Suspense fallback={<PageLoading />}>
        <InviteForm />
      </Suspense>
    </Card>
  );
}
