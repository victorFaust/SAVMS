# Backend Phase 4 — Administration, Devices, Billing & Launch

**Goal:** complete tenant self-administration, device management, retention, subscriptions with safe read-only mode, and a basic operator console; then harden the system for the commercial MVP launch.

**Spec coverage:** ORG-05 (full), DEV-01, DEV-02 (server side), SEC-02 to SEC-08, COM-01, COM-02, COM-03; US-10, US-13; §13 reliability targets; §16 release gates.

## Scope

### 4.1 Custom roles and access review (ORG-05)
- Custom roles: a selection of catalogue permissions, assigned with scope. Built-in roles are immutable.
- Guardrails: a user can't grant permissions they don't hold; the last tenant admin can't be removed.
- Access review endpoint: privileged role holders with last login and MFA status; confirm or revoke actions audited.

### 4.2 Device management (DEV-01, DEV-02)
- Devices list and detail: heartbeat history (stored compactly, e.g. hourly buckets), recent events, app version.
- Revoke (immediate 401), rotate credential, move site (re-binding requires re-pairing), and a test event endpoint.
- Worker job: stale heartbeat alerts to tenant admins; feeds `estimated` occupancy (Phase 3).
- Kiosk config endpoint: inactivity timeout, allowed methods and locale, delivered at heartbeat.

### 4.3 Credentials administration (SEC-06, US-13)
- List credentials per employee (type, status, enrolled_at, model version; never template data).
- Revoke credential or delete template: hard-delete the ciphertext from the active table, record an audit entry, and return the backup expiry date (from the backup retention policy) so the UI can show it.
- Key rotation: re-encrypt templates under new data keys as a background job; a per-tenant key hierarchy is ready for customer-managed keys later.
- Offboarding hook: deactivating an employee revokes all credentials and deletes templates (configurable grace period).

### 4.4 Retention and privacy (SEC-04, SEC-05)
- Per tenant retention settings within platform limits for each data category (visitor records, attendance, verifications, audit, exports).
- A retention worker deletes or anonymises expired data in batches. Legal hold flags block deletion. Every run is audited.
- Data subject requests: tenant-level export of a person's data and deletion workflows (admin-initiated).
- Agreement acknowledgements (privacy notice versions) stored for biometric enrolment and visitors.

### 4.5 Billing and entitlements (COM-01, COM-02, COM-03)
- `plans` (Starter, Professional, Enterprise per spec §15) → `entitlements` (features and limits). `subscriptions` with status: trialing, active, past_due (grace), read_only, cancelled.
- `PaymentProvider` trait with a **mock implementation** for now. The mock simulates checkout, a customer portal, invoices and webhook events (payment succeeded, failed, renewed, cancelled) through a local admin/test endpoint, so grace and read-only flows can be exercised end to end. A real provider is plugged in later using hosted checkout, so **no card data touches our systems**. Webhooks are processed idempotently by event ID.
- Usage metering: a daily job counts active staff and sites, stores snapshots and reports them to the provider where metered.
- **Read-only mode:** an enforcement layer in the service layer, plus a middleware fast path. Writes are blocked with 422 `tenant_read_only`, **except** safety (occupancy, emergency export), data export and billing recovery. **Attendance punches keep being recorded throughout the grace period** (decided).
- `GET /billing/overview`: plan, limits vs usage, invoices (from the provider), renewal and trial dates.

### 4.6 Basic operator console API
- Operator principal (operator role + MFA); routes under `/api/v1/operator/*`, **outside tenant RLS** but restricted to tenant metadata tables via a dedicated DB role.
- `GET /operator/tenants` (name, created, plan, subscription status, active staff and site counts), `GET /operator/tenants/{id}`, `POST /operator/tenants/{id}/trial-extension`, `/suspend`, `/reactivate` (reason required; audited).
- `GET /operator/health`: API error rate, queue age, outbox lag, device sync summary, notification delivery rates.
- No endpoint returns staff, attendance or visitor records. A test asserts this from the OpenAPI schema.

### 4.7 Audit query (SEC-03)
- `GET /audit-events` with filters (actor, action, target, date) and cursor pagination; export permission-gated and itself audited.

## Launch hardening

> Development is local-only for now. Items that need real infrastructure (backups/PITR, the restore drill, the pen test, the status page, load tests at full scale) and real providers (production email, SMS, payments) are done once hosting is chosen, before the pilot.

| Area | Work |
|---|---|
| Performance | k6 load test at the pilot benchmark (100 tenants, 50,000 staff, 100 events/s sustained, 500/s burst); p95 ≤ 500 ms for ordinary reads and writes; query plan review; connection pool sizing |
| Reliability | Backups with PITR (RPO ≤ 15 min); a tested restore (RTO ≤ 4 h); graceful shutdown; worker crash recovery; outbox and job dead-letter alerts |
| Security | External penetration test; dependency and container scanning; secret rotation runbook; rate limit review on login, PIN, QR and public visitor endpoints (SEC-07); upload validation and malware scanning |
| Privacy | Biometric impact assessment input; legal review per market (Nigeria Data Protection Act, GDPR where applicable); confirm no personal or biometric data in logs, traces or analytics |
| Biometrics | Launch gate: measured false match and false reject rates, liveness and demographic testing for the chosen face stack, independently reviewed. Without that, face verification stays disabled for customers |
| Operations | Runbooks (incident, rollback, restore, key rotation), on-call alerts, status page, support access policy (time-limited, audited; no impersonation) |
| Quality | Full P0 user story suite (US-01 to US-13) passing against staging with the frontend; cross-tenant suite covering every endpoint |

## API delivered
`/roles` CRUD, `/role-assignments`, `GET /access-review`, `/devices` (list/detail/revoke/rotate/test-event/config), `/employees/{id}/credentials` (+ revoke), `/retention-settings`, `/data-requests`, `/billing/overview`, `/billing/checkout-session`, `/billing/portal-session`, `POST /webhooks/billing/{provider}`, `/operator/*`, `GET /audit-events`.

## Testing
- US-10: a full onboarding, and a second tenant cannot reach any of the first tenant's data (the automated cross-tenant suite over all endpoints).
- US-13: template deleted, credential revoked, audit recorded, backup expiry returned.
- Read-only mode: writes blocked; safety, exports and billing recovery still work.
- Billing webhooks: duplicate and out-of-order events handled idempotently.
- The operator role cannot access customer records (tested from both the API and DB grants).

## Exit criteria (MVP launch, backend)
- [ ] All P0 requirements trace to endpoints and passing tests.
- [ ] Load, backup/restore and pen-test gates passed.
- [ ] Privacy and legal sign-off on the biometric workflow (or face verification disabled at launch).
- [ ] Runbooks, alerts and on-call in place; pilot customer acceptance on staging.
