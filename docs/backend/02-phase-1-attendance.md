# Backend Phase 1 — Attendance

**Goal:** a correct, tamper-evident attendance ledger with derived work sessions, supporting web, kiosk QR, kiosk PIN and face verification, plus corrections with independent approval.

**Spec coverage:** ATT-01 to ATT-09, the §3 attendance rules, the §4 credential methods (dynamic QR, PIN, face), DEV-01 (kiosk pairing and heartbeat, minimal), SEC-06, SEC-07, SEC-08; US-01, US-02, US-04.

## Data model

| Table | Key columns / constraints |
|---|---|
| `employees` | `tenant_id`, `id`, `user_id` (nullable for kiosk-only staff), `employee_number` (unique per tenant), `primary_site_id`, `department_id`, `status` |
| `attendance_events` | **insert-only.** `tenant_id`, `id`, `employee_id`, `site_id`, `device_id?`, `event_type` (clock_in, clock_out, break_start, break_end), `method` (web, kiosk_qr, kiosk_pin, face, manual), `occurred_at`, `received_at`, `verification_id?`, `policy_version`, `source_event_id` (unique per tenant + device), `is_manual`, `recorded_by?`, `reason?` |
| `work_sessions` | Derived. `employee_id`, `shift_date`, `start_event_id`, `end_event_id?`, `break_seconds`, `worked_seconds`, `status` (open, complete, incomplete, exception), `flags` (late, early_departure), `policy_version`, `calculated_at`. Partial unique index: **one open session per employee** |
| `attendance_policies` | Versioned: `tenant_id`, `site_id?`, `version`, `effective_from`, rules (JSONB validated by a typed schema): grace periods, break rules, allowed methods, remote work |
| `corrections` | `original_event_ids[]`, `session_id?`, proposed events, `reason`, `requested_by`, `status`, `decided_by?`, `decision_reason?`, `decided_at?`. Check: `decided_by <> requested_by` |
| `devices` | `tenant_id`, `site_id`, `type` (kiosk), `name`, `credential_hash`, `status`, `last_heartbeat_at`, `app_version` |
| `qr_challenges` | `device_id`, `site_id`, `nonce`, `expires_at`; plus `qr_redemptions` (unique `(challenge_id, employee_id)`) to reject replay |
| `pin_credentials` | `employee_id`, `pin_hash` (Argon2id), `failed_attempts`, `locked_until` |
| `biometric_templates` | Separate table with restricted grants: `employee_id`, `ciphertext`, `key_id`, `algorithm`, `model_version`, `enrolled_at`, `enrolled_by`, `status` |
| `verifications` | Record of each verification: method, outcome, score, liveness result, model version, device. **No images** |

## Core logic

### 1.1 Recording an event (`POST /attendance/events`)
One transaction:
1. Resolve the principal (user or kiosk device) and the employee. Check permission, site scope, entitlement and that the policy allows the method.
2. Check idempotency.
3. Validate verification evidence server-side: a QR redemption or a `verifications` row that succeeded, belongs to this employee and is fresh. **Never accept a client-supplied "verified: true".**
4. Lock the employee's attendance state (`SELECT … FOR UPDATE` on an `employee_attendance_state` row) to serialise concurrent punches.
5. Validate the transition with the domain state machine (out → in → break → in → out). Invalid transitions return 409 with the current state.
6. Insert the event (`received_at = now()`), update or create the derived session, and write audit and outbox records (e.g. notifications, dashboard counters).
7. Return 201 with the event, the session snapshot and server time.

### 1.2 Session derivation and policy engine (ATT-04, ATT-08)
- A pure domain function: `derive_sessions(events, shifts, policy, site_tz) -> Vec<WorkSession>`, deterministic and heavily property-tested.
- Shift date = the assigned shift's date. Overnight work stays on its shift date. With no shift, the shift date is the local date of clock-in.
- Lateness and early departure come from the assigned shift and the grace period. Worked time = elapsed UTC time minus breaks.
- **No silent midnight closure:** a scheduled job flags sessions open past the shift end plus a threshold as `incomplete` / exception, and sends missing-punch reminders (ATT-06) through the outbox.
- Recalculation: when a policy, shift or correction changes, enqueue a recalculation job for the affected employee and date range. Sessions record the policy version used.

### 1.3 Dynamic QR (US-01)
- A kiosk requests `POST /verification/challenges` (device principal), and receives a token signed with HMAC (or Ed25519) containing tenant, site, device, nonce and expiry (e.g. 30 s).
- The staff member's device submits the token with their attendance event. The server verifies the signature, expiry and binding (tenant, site), then inserts the redemption (the unique constraint rejects replay). Expired or replayed challenges return 422 with a specific `code`.

### 1.4 PIN (SEC-07)
- The kiosk submits employee identifier + PIN. Constant-time comparison via Argon2 verify; per-employee and per-device rate limits; lockout after N failures; reset by a supervisor only (audited).
- PINs must be unique per tenant (spec §4) — enforce uniqueness via a keyed hash (HMAC with a tenant key) in a unique index, separate from the Argon2 hash used for verification.

### 1.5 Face verification (US-02)
- `POST /credentials/enrolments`: an operator with permission, after a privacy notice is acknowledged (stored as an agreement acknowledgement). Samples → `FaceVerifier::enrol` → encrypted template. Quality checks; raw samples discarded.
- `POST /verification/results`: the kiosk sends capture frames → server calls `FaceVerifier::verify` (1:1 against the claimed employee, identified through employee number or QR) → liveness + score vs tenant threshold → a `verifications` row. Low confidence or failed liveness returns an outcome that tells the kiosk to offer PIN.
- The adapter runs as an internal sidecar service (see overview); timeouts and circuit breaking produce a "use fallback" response.
- Never search across the population. Templates are excluded from logs, exports and analytics.

### 1.6 Corrections (ATT-07, US-04)
- `POST /corrections`: reference the original events or a missing day, proposed events and a reason.
- `POST /corrections/{id}/decision`: the approver must have scope over the employee and must not be the requester (checked in the service plus a DB check constraint).
- Approval **inserts new compensating events** marked with the correction ID. The originals are never changed. Then sessions are recalculated and the change audited.

### 1.7 Manual attendance (ATT-09)
- A permission-gated endpoint inserting events with `method = manual`, `recorded_by` and a mandatory reason; audited.

### 1.8 Kiosk pairing and heartbeat (minimal DEV-01)
- An admin creates a pairing code (short-lived, single use). The kiosk exchanges it for a device credential (a random secret; the hash is stored). Rotation is supported.
- `POST /devices/heartbeat` updates `last_heartbeat_at` and `app_version`. Revoked devices get 401 everywhere.

## API delivered
`POST /attendance/events`, `GET /attendance/status`, `GET /attendance/sessions`, `GET /attendance/sessions/{id}` (with events), `POST /attendance/manual`, `POST /corrections`, `GET /corrections`, `POST /corrections/{id}/decision`, `POST /verification/challenges`, `POST /verification/results`, `POST /credentials/enrolments`, `DELETE /credentials/{id}`, `POST /credentials/pin` (set/reset), `POST /devices/pairing-codes`, `POST /devices/pair`, `POST /devices/heartbeat`, `/attendance-policies` CRUD (versioned).

## Testing
- Property tests: session derivation across random event sequences, DST transitions (spring forward and fall back), overnight shifts, events out of order; elapsed time is always non-negative and consistent.
- Concurrency: 50 parallel clock-in requests for one employee give exactly one event or session; the same idempotency key gives one event.
- QR: expired, wrong site, tampered signature and replayed tokens are all rejected.
- Corrections: self-approval rejected; originals unchanged after approval; totals recalculated.
- PIN brute force triggers lockout; the face adapter timeout returns the fallback outcome.
- Cross-tenant suite extended to all new endpoints.

## Exit criteria
- [ ] US-01, US-02 and US-04 pass end to end with the frontend.
- [ ] Ledger immutability, single open session and replay protection are enforced by the database and tested.
- [ ] The CompreFace adapter works in the local stack behind a feature flag. Accuracy and liveness testing is planned before enabling it for customers.
- [ ] p95 ≤ 500 ms for attendance event writes at the pilot benchmark load (excluding face verification).
