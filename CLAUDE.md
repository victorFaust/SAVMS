# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project status

Greenfield. The repository currently contains only `SAVMS_Requirements_Specification.docx` (v1.0 draft, 1 Dec 2026) — the source of truth for scope. No code, build tooling or tests exist yet; update this file with real commands once the Rust and Next.js projects are scaffolded.

To read the spec as text (it contains non-ASCII characters, so force UTF-8 on Windows):

```sh
PYTHONIOENCODING=utf-8 python -c "import zipfile,re,sys;t=zipfile.ZipFile(sys.argv[1]).read('word/document.xml').decode();print(re.sub(r'<[^>]+>','',re.sub(r'</w:p>','\n',t)))" SAVMS_Requirements_Specification.docx
```

Requirement IDs (`ORG-`, `ATT-`, `VIS-`, `WFM-`, `SAF-`, `DEV-`, `SEC-`, `COM-`, user stories `US-01..13`) carry priorities P0 (commercial launch), P1 (growth), P2 (enterprise). Reference these IDs in code, tests and commits; don't build P1/P2 features unless asked.

Phased implementation plans live in [docs/](docs/README.md) (frontend and backend, phases 0–6). Decisions made so far are in the decisions logs at the end of `docs/frontend/06-*.md` and `docs/backend/06-*.md`. Highlights: locales en/fr/pt; the frontend polls (no push at launch); CompreFace for face verification; local Docker Compose only; Gmail SMTP for email; SMS and payments mocked; punches keep recording during billing grace.

## Product

SAVMS = Staff Attendance & Visitor Management: multi-tenant SaaS for staff timekeeping (QR/PIN/face, later fingerprint/RFID/GPS), shifts and timesheets, visitor invitations/check-in, emergency occupancy roll call, device/kiosk management and subscriptions. Out of scope: payroll/HR engines, CCTV, continuous employee tracking.

## Planned architecture

- **Modular Rust monolith + background worker** (not microservices): Axum, Tokio, SQLx, Serde, tracing, generated OpenAPI.
- **Next.js** (App Router, TypeScript, PWA) web UI. It must not hold business logic — Rust owns all business rules and authorization.
- **PostgreSQL** is the source of truth; object storage for documents; Redis optional (rate limits/cache only, never the attendance ledger). Outbox table for notifications/webhooks.
- REST JSON API under `/api/v1`: UUIDs, ISO 8601, cursor pagination, correlation IDs, problem-JSON errors. Status codes: 201 created, 400 malformed, 401/403 auth, 409 state conflict, 422 policy violation, 429 throttled. Idempotency keys: same key + same payload returns the original result; mismatched payload returns 409.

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
