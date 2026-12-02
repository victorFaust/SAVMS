"use client";

import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";
import { fieldError, requiredText } from "@/lib/forms";
import { browserTimeZone, COMMON_TIMEZONES } from "@/lib/time";
import { tenantKey, useSession } from "@/lib/session";
import { Button, ErrorAlert, SelectField, TextField } from "@/components/ui";

const schema = z.object({
  name: requiredText,
  timezone: z.string().min(1, "errors.required"),
  address: z.string().trim().max(500).optional(),
});
type Values = z.infer<typeof schema>;

function timezoneOptions(current?: string) {
  const list = new Set([...(current ? [current] : []), browserTimeZone(), ...COMMON_TIMEZONES]);
  if (typeof Intl.supportedValuesOf === "function") Intl.supportedValuesOf("timeZone").forEach((z) => list.add(z));
  return [...list].map((z) => ({ value: z, label: z.replaceAll("_", " ") }));
}

/** Creates a site, or edits one when `site` is given. */
export function SiteForm({
  site,
  onDone,
  submitLabel,
}: {
  site?: Schemas["SiteView"];
  onDone: (site: Schemas["SiteView"]) => void;
  submitLabel?: string;
}) {
  const { t } = useI18n();
  const { tenantId } = useSession();
  const qc = useQueryClient();
  const { register, handleSubmit, formState } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      name: site?.name ?? "",
      timezone: site?.timezone ?? browserTimeZone(),
      address: site?.address ?? "",
    },
  });

  const save = useMutation({
    mutationFn: (v: Values) => {
      const body = { name: v.name, timezone: v.timezone, address: v.address || null };
      return site
        ? api<Schemas["SiteView"]>(`/sites/${site.id}`, { method: "PATCH", body })
        : api<Schemas["SiteView"]>("/sites", { method: "POST", body });
    },
    onSuccess: async (saved) => {
      await qc.invalidateQueries({ queryKey: tenantKey(tenantId, "sites") });
      onDone(saved);
    },
  });

  const e = formState.errors;
  return (
    <form noValidate onSubmit={handleSubmit((v) => save.mutate(v))} className="flex flex-col gap-4">
      {save.error && <ErrorAlert error={save.error} />}
      <TextField label={t("sites.name")} error={fieldError(t, e.name?.message)} {...register("name")} />
      <SelectField
        label={t("sites.timezone")}
        hint={t("sites.timezoneHelp")}
        options={timezoneOptions(site?.timezone)}
        error={fieldError(t, e.timezone?.message)}
        {...register("timezone")}
      />
      <TextField label={t("sites.address")} optional autoComplete="street-address" {...register("address")} />
      <Button type="submit" loading={save.isPending} loadingText={t("common.saving")} className="self-start">
        {submitLabel ?? t("common.save")}
      </Button>
    </form>
  );
}
