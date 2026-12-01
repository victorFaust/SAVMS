# Frontend Phase 3 — Workforce, Reporting & Safety

**Goal:** HR can configure shifts and see timesheets, managers and admins get a live operational dashboard, and security can see who is on site and export an emergency list.

**Spec coverage:** ORG-02 (calendars/holidays UI), ORG-03, ATT-04 (configuration UI), ATT-08 (display), WFM-01, WFM-02, WFM-03, SAF-01, SAF-02; US-05, US-09 (register part), US-12 (export part).

## Screens

### 3.1 HR console — staff (`(app)/hr/staff`)
- Staff directory: search, filter by site, department and status. Detail page with assignments, credentials summary (method types only) and attendance summary.
- **CSV import (ORG-03):** upload → server validation → row-level error table (row, column, message) and duplicate warnings → confirm the import of valid rows → result summary. Provide a downloadable template. Large files run as a background job with progress.

### 3.2 Calendars and policies (ORG-02, ATT-04)
- Per site: timezone, working calendar, holidays (import or add).
- Attendance policy editor: grace periods, break rules, remote-work allowance and overnight handling. The editor shows the **version** and effective date. Saving creates a new version (the server handles versioning), and the UI shows the history of versions.

### 3.3 Shifts (WFM-01)
- Shift templates: fixed, flexible, rotating and overnight (start, end, crossing midnight, break allowance).
- Assignment: assign templates to staff or groups over date ranges. A calendar or roster grid (week view by staff) with clear overnight rendering.
- Conflicts reported by the API (422/409) are shown inline on the grid.

### 3.4 Timesheets (WFM-02, ATT-08)
- Daily, weekly and monthly grid by employee: hours, lateness, early departure, absences and incomplete sessions, **all computed server-side**.
- Drill down to sessions and events (reusing Phase 1 components). Exceptions link to corrections.
- **Export (CSV/XLSX):** `POST /reports/jobs` → a job status list (queued, running, ready, failed) → download. The export button is permission-gated, and an unauthorised export shows 403 handling.

### 3.5 Operations dashboard (`(app)/dashboard`) (WFM-03)
- A site selector (or all permitted sites).
- Tiles: present, late, absent, incomplete, expected staff; expected and onsite visitors; open exceptions. Each tile links to a filtered list.
- An occupancy freshness indicator ("updated 40 s ago", "estimated" when flagged).
- Auto-refresh at a sensible interval, paused when the tab is hidden.
- Load the dataviz guidance before building charts. Keep P0 to tiles and simple trends.

### 3.6 Live register and emergency export (`(app)/safety`) (SAF-01, SAF-02)
- A live list of checked-in staff, contractors and visitors for a site: name (shown only to authorised roles on the authenticated app, not on kiosks), type, last known location or zone, last event time, and a freshness badge.
- An "estimated" banner whenever the API flags gaps.
- **Emergency export:** one-tap PDF/CSV of current occupancy with a generation timestamp. Must work quickly and from a phone.
- Make the register printable and resilient: keep the last fetched register cached in memory with its timestamp, so a marshal still sees it if the network drops (clearly labelled with its age). Full offline roll call is Phase 5 (SAF-04).
- Accessible to the auditor / safety marshal role with read-only scope.

## Implementation notes
- Overnight shifts and sessions are rendered by **shift date**, with an explicit "+1 day" marker on the end time.
- The timesheet grid can be large: use virtualised rows and server-side pagination and sorting.
- The policy and shift editors use the schema-driven form patterns from Phase 2 where it makes sense.
- Safety screens must stay available in billing read-only mode (COM-03), and that is tested.

## Backend endpoints needed
Staff CRUD and import jobs, sites/calendars/holidays, versioned policies, shift templates and assignments, `GET /attendance/sessions` (aggregated timesheet view), `POST /reports/jobs` and job status/download, a dashboard summary endpoint, `GET /sites/{id}/occupancy`, and the emergency export.

## Testing
- E2E: US-05 (overnight shift: next-day clock-out appears under the assigned shift date with correct hours), CSV import with row errors, timesheet export download, an unauthorised export is denied, the dashboard tiles drill down correctly.
- Visual tests for the roster grid across DST change weeks.
- The safety register renders and exports while the tenant is in read-only mode.

## Exit criteria
- [ ] HR can import staff, define shifts and policies, and assign them.
- [ ] Timesheets display server-computed values and export to CSV/XLSX.
- [ ] The dashboard shows live per-site figures with freshness.
- [ ] The live register and emergency export work, including in billing read-only mode.
