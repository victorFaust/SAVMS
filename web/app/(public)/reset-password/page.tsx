"use client";

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useMutation } from "@tanstack/react-query";
import { api } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { fieldError, passwordSchema } from "@/lib/forms";
import { Alert, Button, Card, ErrorAlert, PageLoading, TextField } from "@/components/ui";

const schema = z
  .object({ password: passwordSchema, confirm: z.string() })
  .refine((v) => v.password === v.confirm, { path: ["confirm"], message: "errors.passwords_differ" });
type Values = z.infer<typeof schema>;

function ResetForm() {
  const { t } = useI18n();
  const token = useSearchParams().get("token") ?? "";
  const { register, handleSubmit, formState } = useForm<Values>({ resolver: zodResolver(schema) });
  const reset = useMutation({
    mutationFn: (v: Values) => api("/auth/password/reset", { method: "POST", body: { token, password: v.password } }),
  });

  if (reset.isSuccess) {
    return (
      <div className="flex flex-col gap-4">
        <Alert tone="success">{t("auth.reset.done")}</Alert>
        <Link href="/login" className="text-sm font-medium text-brand-700 underline">
          {t("auth.forgot.backToLogin")}
        </Link>
      </div>
    );
  }
  if (!token) return <Alert tone="error">{t("errors.invalid_token")}</Alert>;

  return (
    <form noValidate onSubmit={handleSubmit((v) => reset.mutate(v))} className="flex flex-col gap-4">
      {reset.error && <ErrorAlert error={reset.error} />}
      <TextField
        label={t("auth.reset.password")}
        type="password"
        autoComplete="new-password"
        hint={t("auth.signup.passwordHint")}
        error={fieldError(t, formState.errors.password?.message)}
        {...register("password")}
      />
      <TextField
        label={t("auth.reset.confirm")}
        type="password"
        autoComplete="new-password"
        error={fieldError(t, formState.errors.confirm?.message)}
        {...register("confirm")}
      />
      <Button type="submit" loading={reset.isPending}>
        {t("auth.reset.submit")}
      </Button>
    </form>
  );
}

export default function ResetPasswordPage() {
  const { t } = useI18n();
  return (
    <Card>
      <h1 className="mb-6 text-2xl font-semibold">{t("auth.reset.title")}</h1>
      <Suspense fallback={<PageLoading />}>
        <ResetForm />
      </Suspense>
    </Card>
  );
}
