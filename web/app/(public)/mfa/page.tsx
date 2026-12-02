"use client";

import { useRouter } from "next/navigation";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { Button, Card, ErrorAlert, TextField } from "@/components/ui";

export default function MfaVerifyPage() {
  const { t } = useI18n();
  const router = useRouter();
  const qc = useQueryClient();
  const [code, setCode] = useState("");

  const verify = useMutation({
    mutationFn: () => api("/auth/mfa/verify", { method: "POST", body: { code } }),
    onSuccess: () => {
      qc.clear();
      router.push("/dashboard");
    },
  });

  const signOut = async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => undefined);
    router.push("/login");
  };

  return (
    <Card>
      <h1 className="mb-2 text-2xl font-semibold">{t("auth.mfa.title")}</h1>
      <p className="mb-6 text-sm text-ink-muted">{t("auth.mfa.help")}</p>
      <form
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          if (code.trim()) verify.mutate();
        }}
        className="flex flex-col gap-4"
      >
        {verify.error && <ErrorAlert error={verify.error} />}
        <TextField
          label={t("auth.mfa.code")}
          inputMode="numeric"
          autoComplete="one-time-code"
          autoFocus
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <Button type="submit" loading={verify.isPending}>
          {t("auth.mfa.submit")}
        </Button>
        <button type="button" onClick={signOut} className="text-sm font-medium text-brand-700 underline">
          {t("auth.mfa.useDifferent")}
        </button>
      </form>
    </Card>
  );
}
