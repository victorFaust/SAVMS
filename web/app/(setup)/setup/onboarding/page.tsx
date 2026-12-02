"use client";

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { meQueryKey, tenantKey, useSession } from "@/lib/session";
import { SiteForm } from "@/features/sites/site-form";
import { useCreateDepartment, useDepartments } from "@/features/departments/hooks";
import { Button, Card, ErrorAlert, PageLoading, TextField } from "@/components/ui";

type Step = "site" | "departments" | "done";
const STEPS: { key: Step; label: MessageKey }[] = [
  { key: "site", label: "onboarding.stepSite" },
  { key: "departments", label: "onboarding.stepDepartments" },
  { key: "done", label: "onboarding.stepDone" },
];

function Stepper({ current }: { current: Step }) {
  const { t } = useI18n();
  const idx = STEPS.findIndex((s) => s.key === current);
  return (
    <ol className="mb-6 flex gap-2 text-sm">
      {STEPS.map((s, i) => (
        <li
          key={s.key}
          aria-current={i === idx ? "step" : undefined}
          className={`flex-1 rounded-md border px-3 py-2 ${i === idx ? "border-brand-600 bg-brand-50 font-semibold text-brand-800" : i < idx ? "border-line text-ink" : "border-line text-ink-muted"}`}
        >
          <span aria-hidden>{i < idx ? "✓ " : `${i + 1}. `}</span>
          {t(s.label)}
        </li>
      ))}
    </ol>
  );
}

function DepartmentsStep({ onNext }: { onNext: () => void }) {
  const { t } = useI18n();
  const { sites } = useSession();
  const departments = useDepartments();
  const create = useCreateDepartment();
  const [name, setName] = useState("");

  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-ink-muted">{t("onboarding.departmentsHelp")}</p>
      {departments.data && departments.data.length > 0 ? (
        <ul className="flex flex-col gap-1 rounded-md bg-surface-muted p-3 text-sm">
          {departments.data.map((d) => (
            <li key={d.id}>{d.name}</li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-ink-muted">{t("onboarding.noDepartments")}</p>
      )}
      <form
        noValidate
        className="flex flex-col gap-3 sm:flex-row sm:items-end"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim()) return;
          create.mutate({ name: name.trim(), site_id: sites[0]?.id ?? null }, { onSuccess: () => setName("") });
        }}
      >
        <div className="flex-1">
          <TextField label={t("onboarding.departmentName")} value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <Button type="submit" variant="secondary" loading={create.isPending}>
          {t("onboarding.addDepartment")}
        </Button>
      </form>
      {create.error && <ErrorAlert error={create.error} />}
      <div className="flex gap-3 border-t border-line pt-4">
        <Button onClick={onNext}>{t("common.continue")}</Button>
        {!departments.data?.length && (
          <Button variant="ghost" onClick={onNext}>
            {t("onboarding.skip")}
          </Button>
        )}
      </div>
    </div>
  );
}

export default function OnboardingPage() {
  const { t } = useI18n();
  const { me, tenantId } = useSession();
  const router = useRouter();
  const qc = useQueryClient();
  const sites = useQuery({ queryKey: tenantKey(tenantId, "sites"), queryFn: () => api<Schemas["SiteView"][]>("/sites") });
  const [chosen, setStep] = useState<Step | null>(null);
  // Resume where the admin left off: with a site already created, start at departments.
  const step: Step | null = chosen ?? (sites.data ? (sites.data.length > 0 ? "departments" : "site") : null);

  useEffect(() => {
    if (me.tenant.onboarding_completed) router.replace("/dashboard");
  }, [me.tenant.onboarding_completed, router]);

  const complete = useMutation({
    mutationFn: () => api("/tenant/onboarding/complete", { method: "POST" }),
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: meQueryKey });
      router.replace("/dashboard");
    },
  });

  if (sites.error) return <ErrorAlert error={sites.error} onRetry={() => sites.refetch()} />;
  if (!step) return <PageLoading />;

  return (
    <Card>
      <h1 className="mb-4 text-2xl font-semibold">{t("onboarding.title", { tenant: me.tenant.name })}</h1>
      <Stepper current={step} />
      {step === "site" && (
        <div className="flex flex-col gap-4">
          <p className="text-sm text-ink-muted">{t("onboarding.siteHelp")}</p>
          <SiteForm submitLabel={t("common.continue")} onDone={() => setStep("departments")} />
        </div>
      )}
      {step === "departments" && <DepartmentsStep onNext={() => setStep("done")} />}
      {step === "done" && (
        <div className="flex flex-col gap-4">
          <p>{t("onboarding.doneHelp")}</p>
          {complete.error && <ErrorAlert error={complete.error} />}
          <Button onClick={() => complete.mutate()} loading={complete.isPending} className="self-start">
            {t("onboarding.finish")}
          </Button>
        </div>
      )}
    </Card>
  );
}
