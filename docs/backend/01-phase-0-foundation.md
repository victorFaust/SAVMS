# Backend Phase 0 — Foundation

**Goal:** a deployed, observable API and worker with tenancy, identity, scoped RBAC, audit and outbox in place, plus a published OpenAPI contract the frontend can build against.

**Spec coverage:** ORG-01, ORG-02 (core entities), ORG-04, ORG-05 (basic), SEC-01, SEC-02, SEC-03 (framework), and the §16 Foundation stage (tenant, RBAC, data model, Rust API, observability, threat model).

## Scope

### 0.1 Workspace and tooling
- Cargo workspace per the overview layout, with `app` and `worker` binaries.
- `rustfmt`, `clippy -D warnings`, `cargo deny` (licences and advisories), `cargo audit`.
- Configuration through environment variables, validated at startup (a typed config struct); secrets come from the secret manager.
- Local environment (the only environment for now): `docker compose` with Postgres, Redis (optional), S3-compatible storage (MinIO), CompreFace, the API and the worker. Seed scripts create a demo tenant.
- Email: Gmail SMTP using an app password from a local `.env` (never committed). A config switch sends email to a local mail catcher instead, for tests and day-to-day development.
- CI: fmt, clippy, tests with a real Postgres, OpenAPI drift check, container build, migration dry run.

### 0.2 HTTP platform
- Axum router under `/api/v1`, with health endpoints `/health/live` and `/health/ready` (database check).
- Middleware stack: request ID and correlation ID, tracing span, timeout, body size limit, CORS (frontend origins only), security headers, authentication → principal, tenant context, rate limiting (Redis if available, in-memory per instance as a fallback), panic recovery.
- `AppError` → problem+json mapping, and an extractor-rejection mapping so malformed JSON returns 400 with a consistent shape.
- Cursor pagination helper (opaque base64 cursor over `(sort_key, id)`).
- OpenAPI generation, served at `/api/v1/openapi.json` and committed to `openapi/` in CI.

### 0.3 Database foundation
- Migrations framework, naming conventions, UUIDv7 generation.
- Base tables: `tenants`, `sites` (timezone, status), `departments` (parent), `users`, `tenant_memberships`, `roles`, `role_permissions`, `role_assignments` (role + scope: tenant / site / department), `sessions`, `invitations`, `idempotency_keys`, `outbox`, `jobs`, `audit_events`.
- Row-level security policies on tenant tables. A transaction helper sets `app.tenant_id` and `app.actor_id` for every unit of work.
- Separate DB roles: migration owner, app role (no `UPDATE`/`DELETE` on ledgers) and a read-only reporting role.

### 0.4 Identity and sessions
- Registration (tenant sign-up), login, logout, password reset (email token), invitation acceptance.
- Argon2id password hashing; login rate limiting and lockout with backoff.
- Server-side sessions: opaque random token, only its hash stored, HTTP-only Secure SameSite cookie, idle and absolute expiry, rotation on privilege change.
- MFA: TOTP enrolment and verification with recovery codes. Required for privileged roles (tenant admin, HR, platform operator), with the requirement enforced by policy.
- `GET /me`: user, memberships, scoped roles, permissions, tenant status (active, trial, grace, read-only) and entitlements.

### 0.5 Authorization
- A permission catalogue (e.g. `attendance.events.create`, `visits.approve`, `reports.export`) defined in code and seeded into the database.
- Built-in roles from spec §2: tenant admin, HR/payroll, manager, reception/security, employee, auditor/safety marshal. Custom roles come in Phase 4.
- `authorize(principal, permission, scope)` in services; an extractor for common route-level checks.
- Manager scope: assigned teams or departments resolved through department hierarchy and reporting lines.

### 0.6 Tenancy APIs (ORG-01, ORG-02 core)
- Create tenant (self-service sign-up) → first admin → trial plan (billing comes in Phase 4; a stub entitlement set for now).
- Sites CRUD (timezone validated against IANA), departments CRUD with hierarchy.
- Users: list, invite (email via outbox), deactivate (revokes sessions).

### 0.7 Audit and outbox framework
- `audit::record(tx, AuditEvent)` used by all modules; insert-only table protected by grants and a trigger.
- Outbox: `outbox::enqueue(tx, Message)` in the same transaction; the worker polls with `FOR UPDATE SKIP LOCKED`, dispatches, retries with exponential backoff, and moves failures to a dead-letter state with alerts.
- Generic job queue on the same mechanism (scheduled and delayed jobs).
- `EmailSender` trait with a Gmail SMTP implementation and a mail-catcher implementation; templates in English, French and Portuguese from day one. `SmsSender` trait with a mock implementation.

### 0.8 Observability
- Structured JSON logs with redaction, OpenTelemetry traces (HTTP, SQL, jobs) and metrics: request rate, errors, latency histograms, queue age, outbox lag.
- Dashboards and basic alerts (error rate, p95 latency, queue age, database connections).

### 0.9 Security baseline
- Threat model document (STRIDE over the trust boundaries in spec Figure 1) reviewed by security, as the §16 gate requires.
- TLS at ingress, encrypted database and storage, KMS-backed envelope encryption helper ready for later modules.

## API delivered
Auth (`/auth/login`, `/auth/logout`, `/auth/password/*`, `/auth/mfa/*`, `/invitations/{token}/accept`), `GET /me`, `POST /tenants` (sign-up), `/sites`, `/departments`, `/users`, health and OpenAPI.

## Testing
- Unit: permission resolution across scopes, cursor encoding, error mapping.
- Integration (`sqlx::test`): RLS blocks cross-tenant reads even with a buggy query; ledger tables reject `UPDATE`/`DELETE`; idempotency (same key returns the same response, a different payload returns 409); outbox delivered exactly once per message under concurrent workers.
- **Cross-tenant suite:** for every endpoint, a tenant B principal requesting tenant A resources gets 403/404 and no data. This suite grows with every phase.
- Security: session fixation, lockout, MFA bypass attempts.

## Exit criteria
- [ ] `docker compose up` brings up the full local stack (API, worker, Postgres, MinIO, CompreFace) with metrics and traces viewable locally.
- [ ] Tenant sign-up, login (with MFA for admins), site and department setup, and user invitation all work end to end with the frontend Phase 0.
- [ ] RLS, ledger protection and cross-tenant tests pass in CI.
- [ ] OpenAPI published and consumed by the frontend client generator.
- [ ] Threat model reviewed.
