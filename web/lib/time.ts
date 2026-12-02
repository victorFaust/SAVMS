// Times arrive from the API as UTC ISO 8601. They are shown in the *site's* timezone,
// never the browser's, so a manager in Lagos and one in Lisbon see the same wall time.

export function formatInZone(
  iso: string,
  timeZone: string,
  locale: string,
  opts: Intl.DateTimeFormatOptions = { dateStyle: "medium", timeStyle: "short" },
): string {
  return new Intl.DateTimeFormat(locale, { ...opts, timeZone }).format(new Date(iso));
}

/** Short zone label, e.g. "WAT" or "GMT+1", for showing next to a time. */
export function zoneLabel(iso: string, timeZone: string, locale: string): string {
  const parts = new Intl.DateTimeFormat(locale, { timeZone, timeZoneName: "short" }).formatToParts(
    new Date(iso),
  );
  return parts.find((p) => p.type === "timeZoneName")?.value ?? timeZone;
}

export function browserTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/** Whole minutes as "h:mm", e.g. 485 → "8:05". Negative values are clamped to zero. */
export function formatDuration(totalMinutes: number): string {
  const m = Math.max(0, Math.floor(totalMinutes));
  return `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}`;
}

/** Timezones offered when creating a site; the pilot markets first. */
export const COMMON_TIMEZONES = [
  "Africa/Lagos",
  "Africa/Accra",
  "Africa/Abidjan",
  "Africa/Dakar",
  "Africa/Douala",
  "Africa/Kinshasa",
  "Africa/Luanda",
  "Africa/Maputo",
  "Africa/Nairobi",
  "Africa/Johannesburg",
  "Europe/London",
  "Europe/Paris",
  "Europe/Lisbon",
  "America/Sao_Paulo",
  "UTC",
];
