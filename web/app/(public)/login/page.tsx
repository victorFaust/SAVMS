"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { emailSchema, fieldError } from "@/lib/forms";
import { Button, Card, ErrorAlert, TextField } from "@/components/ui";

const schema = z.object({ email: emailSchema, password: z.string().min(1, "errors.required") });
type Values = z.infer<typeof schema>;

export default function LoginPage() {
  const { t } = useI18n();
  const router = useRouter();
  const qc = useQueryClient();
  const { register, handleSubmit, formState } = useForm<Values>({ resolver: zodResolver(schema) });

  const login = useMutation({
    mutationFn: (v: Values) => api<Schemas["LoginResponse"]>("/auth/login", { method: "POST", body: v }),
    onSuccess: (res) => {
      qc.clear();
      router.push(res.mfa_required ? "/mfa" : "/dashboard");
    },
  });

  return (
    <Card>
      <h1 className="mb-6 text-2xl font-semibold">{t("auth.login.title")}</h1>
      <form noValidate onSubmit={handleSubmit((v) => login.mutate(v))} className="flex flex-col gap-4">
        {login.error && <ErrorAlert error={login.error} />}
        <TextField
          label={t("auth.login.email")}
          type="email"
          autoComplete="username"
          error={fieldError(t, formState.errors.email?.message)}
          {...register("email")}
        />
        <TextField
          label={t("auth.login.password")}
          type="password"
          autoComplete="current-password"
          error={fieldError(t, formState.errors.password?.message)}
          {...register("password")}
        />
        <Button type="submit" loading={login.isPending} loadingText={t("auth.login.submitting")}>
          {t("auth.login.submit")}
        </Button>
        <Link href="/forgot-password" className="text-sm font-medium text-brand-700 underline">
          {t("auth.login.forgot")}
        </Link>
      </form>
      <p className="mt-6 border-t border-line pt-4 text-sm text-ink-muted">
        {t("auth.login.noAccount")}{" "}
        <Link href="/signup" className="font-medium text-brand-700 underline">
          {t("auth.login.signUp")}
        </Link>
      </p>
    </Card>
  );
}
