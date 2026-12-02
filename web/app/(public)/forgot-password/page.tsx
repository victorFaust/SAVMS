"use client";

import Link from "next/link";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useMutation } from "@tanstack/react-query";
import { api } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { emailSchema, fieldError } from "@/lib/forms";
import { Alert, Button, Card, ErrorAlert, TextField } from "@/components/ui";

const schema = z.object({ email: emailSchema });
type Values = z.infer<typeof schema>;

export default function ForgotPasswordPage() {
  const { t } = useI18n();
  const { register, handleSubmit, formState } = useForm<Values>({ resolver: zodResolver(schema) });
  const send = useMutation({
    mutationFn: (v: Values) => api("/auth/password/forgot", { method: "POST", body: v }),
  });

  return (
    <Card>
      <h1 className="mb-2 text-2xl font-semibold">{t("auth.forgot.title")}</h1>
      <p className="mb-6 text-sm text-ink-muted">{t("auth.forgot.help")}</p>
      {send.isSuccess ? (
        <Alert tone="success">{t("auth.forgot.sent")}</Alert>
      ) : (
        <form noValidate onSubmit={handleSubmit((v) => send.mutate(v))} className="flex flex-col gap-4">
          {send.error && <ErrorAlert error={send.error} />}
          <TextField
            label={t("auth.login.email")}
            type="email"
            autoComplete="email"
            error={fieldError(t, formState.errors.email?.message)}
            {...register("email")}
          />
          <Button type="submit" loading={send.isPending}>
            {t("auth.forgot.submit")}
          </Button>
        </form>
      )}
      <Link href="/login" className="mt-6 inline-block text-sm font-medium text-brand-700 underline">
        {t("auth.forgot.backToLogin")}
      </Link>
    </Card>
  );
}
