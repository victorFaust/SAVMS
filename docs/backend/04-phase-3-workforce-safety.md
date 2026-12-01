# Backend Phase 3 — Workforce, Reporting & Safety

**Goal:** shifts and calendars feed the attendance policy engine, timesheets and exports are generated reliably, the dashboard gets fast aggregates, and the live occupancy register and emergency export are dependable.

**Spec coverage:** ORG-02 (calendars and holidays), ORG-03, ATT-04, ATT-08, WFM-01, WFM-02, WFM-03, SAF-01, SAF-02; US-05, US-09 (register), US-12 (export).

## Data model

| Table | Key columns |
|---|---|
| `calendars`, `holidays` | Per site: working days, holiday dates and names |
| `shift_templates` | `kind` (fixed, flexible, rotating, overnight), start/end local times, `crosses_midnight`, break allowance, flexible core hours, rotation pattern |
| `shift_assignments` | `employee_id`, `template_id`, `date_from`, `date_to`; materialised into `shifts` (one row per employee per shift date with UTC start/end computed in site timezone) |
| `import_jobs` | Upload reference, status, row counts, `errors` (row, column, message) |
| `report_jobs` | `kind`, parameters, `status`, `file_key`, `requested_by`, `expires_at` |
| `occupancy` | A projection: `site_id`, `subject_type` (employee, contractor, visitor), `subject_id`, `since`, `last_event_at`, `last_location`, `source` |

## Core logic

### 3.1 Shifts (WFM-01, ATT-04)
- Template + assignment → a worker job materialises `shifts` for a rolling window (e.g. 60 days ahead), recomputed on change.
- Overnight shifts: the shift date is the start day; UTC start/end are computed with the site timezone, handling DST (a non-existent local time moves forward; an ambiguous one uses the first occurrence; documented).
- Conflict detection (overlapping shifts for an employee) returns 422 with details.
- The Phase 1 policy engine reads `shifts` for lateness, early departure and shift date assignment (US-05). Changing shifts triggers a session recalculation job.

### 3.2 Staff import (ORG-03)
- Upload CSV to object storage (size and type validated, malware-scanned) → `import_jobs` → the worker parses, validates each row (required fields, formats, duplicate employee numbers or emails within the file and against existing data) → stores row errors.
- Two-step: **validate** (dry run with errors) → **commit** (imports valid rows in batches, idempotent per job).

### 3.3 Timesheets (WFM-02, ATT-08)
- `GET /timesheets?period=daily|weekly|monthly&site=&department=&from=&to=`: aggregates `work_sessions` per employee (worked, break, late count, early departures, absences against scheduled shifts, incomplete sessions).
- Absences are computed as scheduled shifts with no session, after the shift ends plus a threshold and excluding holidays.
- Indexes on `(tenant_id, site_id, shift_date)` and `(tenant_id, employee_id, shift_date)`.

### 3.4 Report exports (WFM-02, US-12)
- `POST /reports/jobs` (permission `reports.export`, audited) → the worker generates CSV (streamed) or XLSX (`rust_xlsxwriter`) → object storage with a tenant prefix → a short-lived signed download URL from `GET /reports/jobs/{id}`.
- Files expire automatically. Generation runs on the read-only reporting DB role.

### 3.5 Dashboard (WFM-03)
- `GET /dashboard/summary?site=`: present, late, absent, incomplete and expected staff; expected and onsite visitors; open exceptions; plus `generated_at`.
- Computed from indexed queries on today's sessions, shifts and visits. Cached for 15–30 s per tenant and site (Redis or in-process) to absorb frontend polling.

### 3.6 Occupancy and emergency register (SAF-01, SAF-02)
- The occupancy projection is updated in the same transaction as attendance events (clock-in/out) and visit check-in/out.
- `GET /sites/{id}/occupancy`: subjects, last event time, and `freshness` per entry. A site-level `estimated: true` when sessions are open past threshold, kiosks are offline (stale heartbeat), or other data gaps exist, with the reasons listed.
- `POST /sites/{id}/emergency-export`: synchronous fast path (no queue) producing CSV/PDF with a generation timestamp; audited.
- **Available in billing read-only mode** and prioritised: a separate connection pool slot and minimal dependencies (no Redis or external providers required).
- A nightly reconciliation job rebuilds the projection from source data and alerts on drift.

## API delivered
`/calendars`, `/holidays`, `/shift-templates`, `/shift-assignments`, `GET /shifts`, `POST /imports/staff` (+ validate/commit/status), `/employees` CRUD, `GET /timesheets`, `POST /reports/jobs`, `GET /reports/jobs/{id}`, `GET /dashboard/summary`, `GET /sites/{id}/occupancy`, `POST /sites/{id}/emergency-export`.

## Testing
- Property tests: shift materialisation across DST and overnight boundaries; timesheet totals equal the sum of sessions.
- US-05: next-day clock-out attributed to the assigned shift date with correct elapsed hours.
- Import: duplicate detection; rerunning a commit does not duplicate staff.
- Export: unauthorised users denied; files are scoped to the tenant prefix; signed URLs expire.
- Occupancy: the projection matches a rebuild after randomised event streams; the emergency export works with Redis and providers down, and in read-only mode.
- Load: the dashboard and occupancy endpoints stay within p95 ≤ 500 ms at the pilot benchmark with polling traffic.

## Exit criteria
- [ ] Shifts drive attendance calculations; US-05 passes.
- [ ] Timesheets and CSV/XLSX exports are correct and authorised (US-12 export part).
- [ ] The dashboard summary meets latency targets under polling.
- [ ] The occupancy register shows freshness and estimation, and the emergency export is resilient.
