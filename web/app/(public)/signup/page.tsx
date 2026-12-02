"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { LOCALES, LOCALE_NAMES, useI18n } from "@/lib/i18n";
import { emailSchema, fieldError, passwordSchema, requiredText } from "@/lib/forms";
import { Button, Card, ErrorAlert, SelectField, TextField } from "@/components/ui";

const schema = z.object({
  organisation_name: requiredText,
  full_name: requiredText,
  email: emailSchema,
  password: passwordSchema,
  locale: z.enum(LOCALES),
});
type Values = z.infer<typeof schema>;

export default function SignUpPage() {
  const { t, locale } = useI18n();
  const router = useRouter();
  const qc = useQueryClient();
  const { register, handleSubmit, formState, setValue } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { locale },
  });
  useEffect(() => setValue("locale", locale), [locale, setValue]);

  const signUp = useMutation({
    mutationFn: (v: Values) => api<Schemas["SignUpResponse"]>("/tenants", { method: "POST", body: v }),
    onSuccess: () => {
      qc.clear();
      // Admins must set up MFA next; the app shell routes them there.
      router.push("/dashboard");
    },
  });

  const e = formState.errors;
  return (
    <Card>
      <h1 className="mb-6 text-2xl font-semibold">{t("auth.signup.title")}</h1>
      <form noValidate onSubmit={handleSubmit((v) => signUp.mutate(v))} className="flex flex-col gap-4">
        {signUp.error && <ErrorAlert error={signUp.error} />}
        <TextField label={t("auth.signup.organisation")} autoComplete="organization" error={fieldError(t, e.organisation_name?.message)} {...register("organisation_name")} />
        <TextField label={t("auth.signup.fullName")} autoComplete="name" error={fieldError(t, e.full_name?.message)} {...register("full_name")} />
        <TextField label={t("auth.signup.email")} type="email" autoComplete="email" error={fieldError(t, e.email?.message)} {...register("email")} />
        <TextField
          label={t("auth.signup.password")}
          type="password"
          autoComplete="new-password"
          hint={t("auth.signup.passwordHint")}
          error={fieldError(t, e.password?.message)}
          {...register("password")}
        />
        <SelectField
          label={t("auth.signup.locale")}
          options={LOCALES.map((l) => ({ value: l, label: LOCALE_NAMES[l] }))}
          {...register("locale")}
        />
        <Button type="submit" loading={signUp.isPending}>
          {t("auth.signup.submit")}
        </Button>
      </form>
      <p className="mt-6 border-t border-line pt-4 text-sm text-ink-muted">
        {t("auth.signup.haveAccount")}{" "}
        <Link href="/login" className="font-medium text-brand-700 underline">
          {t("auth.login.submit")}
        </Link>
      </p>
    </Card>
  );
}
