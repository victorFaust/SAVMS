# SAVMS — Staff Attendance & Visitor Management

A multi-tenant platform for staff timekeeping, digital reception, visitor management and workplace safety.

- **Backend:** Rust (Axum, SQLx, PostgreSQL) in [`api/`](api/)
- **Frontend:** Next.js 16 (App Router, TypeScript, Tailwind) in [`web/`](web/)
- **Docs:** requirements and phased implementation plans in [`docs/`](docs/README.md)

**Status:** Phase 0 (Foundation) is built: sign-up, sign-in, two-step verification, organisations, roles, sites, departments, user invitations, audit log and email delivery. Attendance (Phase 1) is next.

## How it fits together

```
Browser ──► Next.js (localhost:3000) ──/api/v1/*──► Rust API (localhost:8080) ──► PostgreSQL
                                                    Rust worker ──────────────────┘   └─► Gmail SMTP
```

- The browser only talks to Next.js. Requests to `/api/v1/*` are forwarded to the Rust API, so the session cookie stays first-party and HTTP-only.
- All business rules and permission checks live in the API. The frontend only decides what to show.
- Every organisation's data is isolated by PostgreSQL row-level security. The API connects as `savms_app`, a role that can only see rows for the organisation set on each transaction.
- Emails are written to an outbox table in the same transaction as the change. The worker sends them and retries failures.

## Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Rust | stable (1.85+) | Install with [rustup](https://rustup.rs). On Windows, the Visual Studio C++ build tools are also needed |
| Node.js | 22+ | npm is included |
| PostgreSQL | 17 | Installed locally, running on port 5432 |

## First-time setup

### 1. Database

Create the roles and the database once, as the `postgres` superuser:

```sql
create role savms login password 'savms' createdb;   -- owns the schema, runs migrations and tests
create role savms_app login password 'savms_app';    -- what the API connects as (row-level security applies)
grant savms_app to savms;
create database savms owner savms;
```

On Windows: `"C:\Program Files\PostgreSQL\17\bin\psql.exe" -U postgres -h localhost`, then paste the SQL above.

The API runs migrations itself on startup (from [`api/migrations/`](api/migrations/)).

### 2. API configuration

```sh
cp api/.env.example api/.env
```

Then edit `api/.env`:

- `ENCRYPTION_KEY`: 32 random bytes, base64-encoded (`openssl rand -base64 32`). It encrypts the two-step verification secrets. Don't change it after users have enrolled.
- `SMTP_USERNAME`, `SMTP_PASSWORD`, `EMAIL_FROM`: your Gmail address and a Google [app password](https://myaccount.google.com/apppasswords). App passwords need 2-Step Verification turned on for that Gmail account. Without these, the app still works but invitation and password-reset emails stay queued.

`api/.env` is git-ignored. Never commit it.

### 3. Frontend dependencies

```sh
cd web && npm install
```

## Running locally

Use three terminals:

```sh
# 1. API (http://localhost:8080)
cd api && cargo run --bin savms-api

# 2. Worker (sends queued emails)
cd api && cargo run --bin savms-worker

# 3. Web app (http://localhost:3000)
cd web && npm run dev
```

Open http://localhost:3000 and choose **Create an account**. The first user of a new organisation is its admin. Admins must set up two-step verification with an authenticator app, and then go through onboarding: first site, then departments.

## Tests and checks

### Backend (`api/`)

```sh
cargo test --lib                         # unit tests, no database needed
DATABASE_URL=postgres://savms:savms@localhost:5432/savms cargo test   # everything, including integration tests
cargo test --test api tenants_cannot     # one integration test, by name
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The integration tests create a throwaway database per test, run as the restricted `savms_app` role, and cover:
- tenant isolation and row-level security;
- the append-only audit log;
- MFA, lockout and password reset;
- invitations, idempotency and outbox retries.

### Frontend (`web/`)

```sh
npm test               # unit tests (Vitest)
npx vitest run tests/i18n.test.ts   # one test file
npm run typecheck
npm run lint
npm run build
```

### Keeping the API contract in sync

The API publishes an OpenAPI document. After changing any endpoint or request/response type:

```sh
cd api && cargo run -q --bin savms-openapi > openapi/openapi.json
cd ../web && npm run gen:api            # regenerates web/lib/api/schema.d.ts
```

The running API also serves the document at http://localhost:8080/api/v1/openapi.json.

## Project layout

```
api/
  migrations/          SQL migrations (schema, row-level security, built-in roles)
  openapi/             generated OpenAPI document
  templates/email/     standalone HTML email templates, one per template and language
  src/
    bin/               savms-api, savms-worker, savms-openapi
    modules/           identity (auth, MFA, users, invitations), tenancy (sign-up, sites, departments)
    auth/              sessions, MFA, request authentication
    authz.rs           permission catalogue and scoped checks
    db.rs              tenant-scoped transactions (sets the RLS context)
    audit.rs outbox.rs idempotency.rs email.rs
  tests/               integration tests against a real database
web/
  app/(public)/        sign-in, sign-up, MFA code, password reset, invitations
  app/(setup)/         MFA enrolment and onboarding wizard
  app/(app)/           signed-in app: dashboard, settings
  components/          design system, app shell, auth gate
  features/            feature modules (sites, departments, ...)
  lib/                 API client and generated types, session, permissions, i18n (en/fr/pt), time
  tests/               Vitest unit tests
docs/                  requirements-derived implementation plans
```

## Languages

The UI and emails are available in English, French and Portuguese.
- UI text: `web/lib/i18n/messages/{en,fr,pt}.ts`. A test fails if a key or `{placeholder}` is missing in any language.
- Emails: `api/templates/email/{template}.{locale}.html`.

## Branches

- `main`: stable. Changes arrive only through pull requests from `dev`.
- `dev`: integration branch for ongoing work.
