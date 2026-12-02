"use client";

import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { QRCodeSVG } from "qrcode.react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { meQueryKey, useSession } from "@/lib/session";
import { requiredDetour } from "@/components/auth-gate";
import { Alert, Button, Card, ErrorAlert, PageLoading, TextField } from "@/components/ui";

export default function MfaSetupPage() {
  const { t } = useI18n();
  const { me } = useSession();
  const router = useRouter();
  const qc = useQueryClient();
  const [code, setCode] = useState("");
  const [codes, setCodes] = useState<string[] | null>(null);
  const [copied, setCopied] = useState(false);
  const started = useRef(false);

  const start = useMutation({
    mutationFn: () => api<Schemas["MfaEnrolmentStart"]>("/auth/mfa/enrolment", { method: "POST" }),
  });
  const confirm = useMutation({
    mutationFn: () =>
      api<Schemas["MfaEnrolmentDone"]>("/auth/mfa/enrolment/confirm", { method: "POST", body: { code } }),
    onSuccess: (res) => setCodes(res.recovery_codes),
  });

  const alreadyEnabled = me.user.mfa_enabled;
  useEffect(() => {
    if (alreadyEnabled) {
      router.replace("/dashboard");
    } else if (!started.current) {
      started.current = true;
      start.mutate();
    }
  }, [alreadyEnabled, router, start]);

  const finish = async () => {
    await qc.invalidateQueries({ queryKey: meQueryKey });
    const fresh = await qc.fetchQuery({ queryKey: meQueryKey, queryFn: () => api<Schemas["Me"]>("/me") });
    router.replace(requiredDetour(fresh) ?? "/dashboard");
  };

  if (codes) {
    return (
      <Card>
        <h1 className="mb-2 text-2xl font-semibold">{t("auth.mfaSetup.codesTitle")}</h1>
        <p className="mb-4 text-sm text-ink-muted">{t("auth.mfaSetup.codesHelp")}</p>
        <ul className="mb-4 grid grid-cols-2 gap-2 rounded-md bg-surface-muted p-4 font-mono text-sm">
          {codes.map((c) => (
            <li key={c}>{c}</li>
          ))}
        </ul>
        <div className="flex flex-wrap gap-3">
          <Button
            variant="secondary"
            onClick={async () => {
              await navigator.clipboard.writeText(codes.join("\n"));
              setCopied(true);
            }}
          >
            {copied ? t("common.copied") : t("common.copy")}
          </Button>
          <Button onClick={finish}>{t("auth.mfaSetup.codesDone")}</Button>
        </div>
      </Card>
    );
  }

  return (
    <Card>
      <h1 className="mb-2 text-2xl font-semibold">{t("auth.mfaSetup.title")}</h1>
      <Alert tone="info">{t("auth.mfaSetup.why")}</Alert>
      {start.error && (
        <div className="mt-4">
          <ErrorAlert error={start.error} onRetry={() => start.mutate()} />
        </div>
      )}
      {!start.data && !start.error && <PageLoading />}
      {start.data && (
        <div className="mt-6 flex flex-col gap-6">
          <section className="flex flex-col gap-3">
            <p className="text-sm">
              <strong>1.</strong> {t("auth.mfaSetup.step1")}
            </p>
            <div className="self-center rounded-md bg-white p-3 ring-1 ring-line">
              <QRCodeSVG value={start.data.otpauth_url} size={180} title={t("auth.mfaSetup.step1")} />
            </div>
            <p className="text-sm text-ink-muted">{t("auth.mfaSetup.manual")}</p>
            <code className="break-all rounded bg-surface-muted p-2 text-sm">{start.data.secret}</code>
          </section>
          <form
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              if (code.trim()) confirm.mutate();
            }}
            className="flex flex-col gap-4"
          >
            <p className="text-sm">
              <strong>2.</strong> {t("auth.mfaSetup.step2")}
            </p>
            {confirm.error && <ErrorAlert error={confirm.error} />}
            <TextField
              label={t("auth.mfa.code")}
              inputMode="numeric"
              autoComplete="one-time-code"
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
            <Button type="submit" loading={confirm.isPending}>
              {t("auth.mfaSetup.submit")}
            </Button>
          </form>
        </div>
      )}
    </Card>
  );
}
