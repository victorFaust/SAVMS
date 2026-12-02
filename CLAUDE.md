# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project status

Phase 0 (Foundation) is implemented in `api/` (Rust) and `web/` (Next.js 16). Scope comes from `SAVMS_Requirements_Specification.docx`; phased plans are in [docs/](docs/README.md). Decisions so far are in the decisions logs at the end of `docs/frontend/06-*.md` and `docs/backend/06-*.md`:
- locales: en/fr/pt;
- live data: the frontend polls (no push at launch);
- face verification: CompreFace;
- infrastructure: local PostgreSQL 17 only, no hosting yet;
- email: Gmail SMTP; SMS and payments are mocked;
- billing: punches keep recording during the grace period.

Requirement IDs (`ORG-`, `ATT-`, `VIS-`, `WFM-`, `SAF-`, `DEV-`, `SEC-`, `COM-`, user stories `US-01..13`) carry priorities P0 (launch), P1 (growth), P2 (enterprise). Reference them in code, tests and commits; don't build P1/P2 features unless asked.

Git: work on `dev`, open PRs into `main`. Never add Claude co-author trailers or "Generated with Claude Code" lines to commits or PRs.

## Commands

Backend (`api/`; Rust may need `$HOME/.cargo/bin` on PATH):
- Run: `cargo run --bin savms-api` (port 8080, runs migrations when `MIGRATION_DATABASE_URL` is set) and `cargo run --bin savms-worker` (sends outbox emails). Config is in `api/.env`; see `api/.env.example`.
- Tests: `cargo test --lib` (no DB). Full suite: `DATABASE_URL=postgres://savms:savms@localhost:5432/savms cargo test`. One test: `cargo test --test api <name>`.
- Lint: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- After any endpoint or DTO change: `cargo run -q --bin savms-openapi > openapi/openapi.json`, then in `web/` run `npm run gen:api`.

Frontend (`web/`):
- `npm run dev` (port 3000; proxies `/api/v1/*` to `API_ORIGIN`, default `http://127.0.0.1:8080`).
- `npm test` (Vitest), `npx vitest run tests/<file>`, `npm run typecheck`, `npm run lint`, `npm run build`.
- Next.js 16 differs from older versions: read `web/node_modules/next/dist/docs/` before using unfamiliar APIs. Middleware is now `proxy.ts`. `cacheComponents` is on, so wrap `useSearchParams` users in `<Suspense>`.

Local database: PostgreSQL 17 Windows service on :5432. Roles: `savms` (schema owner, createdb, used by tests) and `savms_app` (the API's runtime role, subject to RLS).

## How the code fits together

- **Tenant isolation:** every tenant-owned table has `tenant_id`, composite FKs include it, and RLS policies filter on `app_tenant_id()`. Run tenant work inside `db::tenant_tx(pool, tenant, user)`, which sets `app.tenant_id`/`app.user_id` for the transaction. Without it, RLS returns no rows. `users`, `sessions`, `password_resets` and `outbox` are global (no RLS); pre-tenant lookups such as invitation tokens go through `security definer` functions.
- **Auth extractors** (`api/src/auth/extractor.rs`):
  - `PendingSession`: any live session.
  - `AuthUserAllowEnrolment`: MFA passed; privileged users may not have enrolled yet. Used by `/me` and MFA enrolment.
  - `AuthUser`: everything else. Privileged roles (`roles.privileged`) must have MFA enrolled.
- **Permissions:** the catalogue is in `api/src/authz.rs` and built-in role grants are seeded in the migration; a unit test keeps them in sync. Check permissions in handlers with `user.perms.require(perm, Scope)`. `web/lib/auth/permissions.ts` mirrors the logic for the UI only.
- **Side effects and audit:** emails go through `outbox::enqueue` in the same transaction as the change. Auditable changes call `audit::record` in that transaction too. `audit_events` is append-only, enforced by a trigger and revoked grants.
- **Errors:** handlers return `AppResult<T>`. `AppError` renders problem+json with a `code` and `correlation_id`. The frontend maps `code` to `errors.<code>` translation keys (`web/lib/i18n`).
- **Frontend data:** `web/lib/api/client.ts` wraps fetch. Types come from `lib/api/schema.d.ts`, which is generated, so don't hand-edit it. Tenant data query keys use `tenantKey(tenantId, ...)`. `components/auth-gate.tsx` routes users to login, MFA, MFA setup or onboarding as needed.
- **Translations:** UI text is in `web/lib/i18n/messages/{en,fr,pt}.ts`, with `en.ts` as the source of the key types. Email templates are standalone HTML files in `api/templates/email/{name}.{locale}.html`, embedded at compile time.

## Product

SAVMS = Staff Attendance & Visitor Management: multi-tenant SaaS for staff timekeeping (QR/PIN/face, later fingerprint/RFID/GPS), shifts and timesheets, visitor invitations/check-in, emergency occupancy roll call, device/kiosk management and subscriptions. Out of scope: payroll/HR engines, CCTV, continuous employee tracking.

## Invariants that span the codebase

- **Tenant isolation everywhere** (ORG-04, SEC-01): every query, export, cache key, storage path and background job is scoped by tenant (and site/department where applicable). Composite foreign keys include `tenant_id`. Cross-tenant access needs tests.
- **Attendance ledger is append-only**: accepted punches are never updated or deleted. Work sessions are derived and recalculable under a versioned policy. Corrections reference originals and need independent approval; they never overwrite evidence. Open sessions are not auto-closed at midnight — a missing checkout produces an exception.
- **Time**: store UTC; compute durations as elapsed UTC; report in site local time; overnight work belongs to the assigned shift date. Test DST, clock skew and overnight boundaries.
- **Concurrency/dedup**: no duplicate or conflicting sessions under concurrent requests; device event IDs are unique per tenant/device; offline batches are replay-safe.
- **Credentials**: dynamic QR = short-lived signed challenge bound to tenant/site/device, replay-rejected. Visitor QR = opaque random token (store only a digest), single-use, contains no personal data. PINs hashed and rate-limited.
- **Biometrics**: 1:1 verification only (never searching a population or passive surveillance); no raw images/samples retained by default; templates stored separately and encrypted, never in logs, QR codes, analytics or exports. Verify biometric evidence server-side — never trust a client boolean. Failed match ≠ absence; always offer a non-biometric fallback.
- **Audit**: append-only audit events for policy changes, approvals, credentials, exports and access decisions.
- **Visit lifecycle**: invited → registered → pending approval (optional) → approved → checked in → checked out; terminal alternatives: cancelled, rejected, no-show, expired. Checkout/cancel/expiry revokes the pass. Screening hits require human review.
- **Safety**: occupancy is labelled "estimated" when data is missing. Billing failure moves to read-only mode but must never disable safety-critical features or data export.
- **UI**: WCAG 2.2 AA; status shown with text plus colour; no staff/visitor names on public kiosk screens; explicit pending-sync/retry states.
