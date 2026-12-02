# Backend Implementation — Overview

## Purpose and boundary

The backend is a **modular Rust monolith** with a **background worker**, backed by PostgreSQL. It is the only place where business rules and authorization live (spec §8, §10). The frontend, kiosks, devices and customer integrations are all clients of the same versioned API.

Microservices are explicitly out of scope at launch. A module is extracted into its own service only when operational evidence (load, scaling, isolation needs) justifies it.

## Tech stack

| Concern | Choice | Notes |
|---|---|---|
| Language/runtime | Rust (stable), Tokio | |
| HTTP | Axum + tower middleware | Auth, tenancy, rate limiting, tracing, timeouts as layers |
| Database | PostgreSQL + SQLx (compile-time checked queries) | Source of truth, including the attendance ledger |
| Migrations | `sqlx migrate` | Forward-only, reviewed; zero-downtime patterns |
| Serialization | Serde | |
| OpenAPI | `utoipa` (or similar) generated from handlers | Published per build; the frontend generates its client from it |
| Background jobs | A worker binary using a Postgres-backed job queue and transactional outbox | No extra broker at launch |
| Cache/rate limits | Redis (optional) | Never the attendance ledger; the system must run correctly without it |
| Object storage | S3-compatible | Exports, CSV imports, documents; tenant-prefixed keys |
| Observability | `tracing` + OpenTelemetry (traces, metrics, logs) | Correlation ID on every request and job |
| Password/PIN hashing | Argon2id | |
| Crypto | `ring`/RustCrypto; envelope encryption with a managed KMS | Biometric templates, device secrets, integration credentials |
| Testing | `cargo test`, `sqlx::test` with real Postgres (testcontainers), property tests (`proptest`) for time and policy logic, k6 for load | |
| Deployment | Local only for now: Docker Compose (Postgres, Redis, MinIO, CompreFace, API, worker) | Hosting chosen before pilot; code stays container-ready |
| Email | Gmail SMTP (app password) via `lettre`, behind an `EmailSender` trait | Development only (Gmail sending limits); swap before pilot |
| SMS | Mock adapter (logs to the dev console) | Provider chosen later |
| Payments | Mock billing adapter | Provider chosen later |

## Workspace layout

> **As built (Phase 0):** a single crate `api/` with modules under `src/` and three binaries (`savms-api`, `savms-worker`, `savms-openapi`). Split into a Cargo workspace if compile times or boundaries demand it. Queries use SQLx runtime functions rather than compile-time macros, so building needs no database. PostgreSQL runs locally as a Windows service, not in Docker.

### Original proposal

```
api/
  Cargo.toml              workspace
  crates/
    app/                  binary: HTTP server (wires modules, middleware, router)
    worker/               binary: background jobs, outbox dispatcher, schedulers
    core/                 shared kernel: ids, time, errors, tenancy context, pagination, auth principal
    db/                   pool, transactions, migrations, test helpers
    modules/
      identity/           users, sessions, MFA, invitations, roles, permissions
      tenancy/            tenants, sites, departments, calendars, holidays
      attendance/         events (ledger), sessions (derived), corrections, policy engine
      credentials/        PINs, QR challenges, biometric enrolment, verification adapters
      visits/             visitors, visits, passes, approvals
      workforce/          shifts, assignments, timesheets
      safety/             occupancy, emergency register
      devices/            kiosks, pairing, heartbeats, device events
      notifications/      email/SMS/push providers, templates, delivery tracking
      reporting/          export jobs (CSV/XLSX)
      billing/            plans, entitlements, subscriptions, usage metering
      audit/              append-only audit events
      operator/           platform operator views
  migrations/
  openapi/                generated spec (CI checks it is up to date)
```

Each module owns its tables, domain types, service layer and HTTP routes. Modules call each other only through their public service interfaces, never through each other's tables, which keeps later extraction possible.

## Layering inside a module

```
http (Axum handlers, request/response DTOs, OpenAPI annotations)
  → service (use cases, authorization checks, transactions, audit + outbox writes)
    → domain (pure types, state machines, policy calculations — no I/O, heavily unit tested)
    → repository (SQLx queries; every query takes a TenantId)
```

## Cross-cutting rules

1. **Tenant isolation (ORG-04, SEC-01).**
   - Every tenant-owned table has `tenant_id`, and composite foreign keys include it (e.g. `(tenant_id, employee_id)`), so a row can't reference another tenant's row.
   - Repository functions require a `TenantId` taken from the authenticated principal, never from the request body.
   - **PostgreSQL row-level security** is a second line of defence: each transaction sets `app.tenant_id`, and RLS policies enforce it.
   - Jobs, cache keys, object storage paths and exports carry the tenant too.
   - A dedicated cross-tenant test suite runs in CI.
2. **Authorization.** Middleware resolves the principal (user, kiosk device, gateway, service account, visitor token). Services check `authorize(principal, action, resource_scope)` against scoped roles (tenant, site, department). Failures return 403 with no information about whether the resource exists.
3. **Append-only ledgers.** `attendance_events` and `audit_events` are insert-only. The application database role has no `UPDATE`/`DELETE` grants on them, and triggers reject modifications. Derived data (sessions, timesheets) can be rebuilt from events.
4. **Time.** All timestamps are stored as `timestamptz` (UTC). Durations are calculated as elapsed UTC time. Local-time logic (shift dates, reporting) uses the site's IANA timezone (`chrono-tz`). Every event stores both `occurred_at` (client or device) and `received_at` (server).
5. **Idempotency.** Mutating endpoints that matter (attendance events, visit actions, device batches, payments) require an `Idempotency-Key`. An `idempotency_keys` table stores the tenant, key, request hash, response and status. The same key with the same payload returns the stored response; the same key with a different payload returns 409.
6. **Concurrency.** Invariants are enforced in the database where possible: unique constraints (event ID per tenant/device, one open session per employee via a partial unique index), `SELECT … FOR UPDATE` on the aggregate row, and serializable transactions where needed. Never "check then insert" without a constraint behind it.
7. **Transactional outbox.** Any side effect (notification, webhook, recalculation, export) is written to `outbox` in the same transaction as the state change. The worker dispatches it with retries and backoff, and records delivery state.
8. **Audit (SEC-03).** Policy changes, approvals, credential operations, exports, access decisions, role changes and operator actions all write an `audit_events` row in the same transaction: actor, action, target, tenant, correlation ID and before/after summary (no secrets or biometric data).
9. **Errors.** One `AppError` type maps to problem+json (RFC 9457) with `type`, `title`, `status`, `detail`, `code` and `correlation_id`. Status codes: 201 created, 400 malformed, 401/403, 404, 409 state conflict or idempotency mismatch, 422 policy violation, 429 throttled.
10. **API conventions.** `/api/v1`, UUIDv7 IDs, ISO 8601, cursor pagination (`?cursor=&limit=`), `X-Correlation-Id` in and out. Mutable resources return an `allowed_actions` list where the UI needs it (visits, corrections). Breaking changes require a new version.
11. **Privacy.** No personal data, tokens, PINs or biometric data in logs or traces (a redaction layer and `Secret<T>` wrappers enforce this). Store only data minimised to the purpose. Retention jobs delete or anonymise data per tenant policy (SEC-04).
12. **Entitlements.** Plan features are checked in the service layer (`require_entitlement(tenant, Feature::FaceVerification)`). Read-only billing mode blocks writes except safety, attendance-critical exceptions as the policy defines, and data export (COM-03).

## Principals and authentication

| Principal | How it authenticates | Scope |
|---|---|---|
| User | Session (opaque token in HTTP-only cookie, server-side session table) + MFA for privileged roles | Scoped roles |
| Kiosk device | Device credential issued at pairing (key or long-lived secret, rotated), bound to tenant + site | Kiosk actions at its site |
| Gateway (P1) | Mutual TLS | Device event ingestion |
| Visitor | Opaque invitation token (only its digest is stored) | One visit |
| Service account (P2) | Scoped API keys | Customer API |
| Platform operator | User session + MFA, operator role | Tenant metadata only, no customer records |

## Face verification approach

Spec requirements: 1:1 verification, liveness/presentation-attack detection, confidence threshold, fallback, no raw images kept by default, encrypted and separated templates.

- A `FaceVerifier` trait in `credentials` with `enrol(samples) -> Template` and `verify(template, samples) -> Outcome { score, liveness, model_version }`. The vendor can be swapped without API changes.
- **Chosen stack: CompreFace** (Apache 2.0, self-hosted), run as an internal container that is never exposed publicly, in Docker Compose locally. The `CompreFaceVerifier` adapter calls its verification API with an API key held in config. An open-source anti-spoofing model is added for liveness.
- **Licence gate:** CompreFace itself is Apache 2.0, but some of the models it can run (e.g. InsightFace-based) are licensed for non-commercial use only. Confirm the selected model's licence before production.
- **Launch gate:** measure false match and false reject rates, liveness resistance and demographic performance on representative users before enabling the feature for customers. If the open-source liveness detection fails, switch adapters to a commercial vendor.
- Templates are encrypted with per-tenant data keys (envelope encryption) in a separate `biometric_templates` table with restricted grants. Raw frames are processed in memory and discarded.

## Phases

| Phase | Doc | Outcome |
|---|---|---|
| 0 | [01-phase-0-foundation.md](01-phase-0-foundation.md) | Workspace, infrastructure, tenancy, identity, RBAC, audit, outbox, OpenAPI |
| 1 | [02-phase-1-attendance.md](02-phase-1-attendance.md) | Attendance ledger, sessions, policy engine, QR/PIN/face, corrections, kiosk pairing |
| 2 | [03-phase-2-visitors.md](03-phase-2-visitors.md) | Visits, passes, approvals, check-in/out, notifications |
| 3 | [04-phase-3-workforce-safety.md](04-phase-3-workforce-safety.md) | Shifts, timesheets, imports, exports, dashboard, occupancy |
| 4 | [05-phase-4-admin-launch.md](05-phase-4-admin-launch.md) | Roles, devices, retention, billing, operator console, launch hardening |
| 5–6 | [06-phase-5-6-growth-enterprise.md](06-phase-5-6-growth-enterprise.md) | P1 and P2 roadmap |
