# Frontend Implementation — Overview

## Purpose and boundary

The frontend is a Next.js (App Router, TypeScript) web application that serves every SAVMS user: staff, managers, HR, reception, tenant admins, visitors, kiosks and safety marshals.

**The frontend contains no business logic.** The Rust API owns all business rules and authorization. The frontend:

- renders data and collects input,
- does client-side validation for usability only (the server validates again),
- hides UI the user isn't permitted to use, but never relies on that for security,
- never calculates hours, lateness, occupancy or entitlements itself. It displays values the API computed.

Next.js server features (route handlers, server actions) may only do session handling, proxying and rendering. They must not become a second backend.

## Surfaces

The single codebase serves four very different surfaces. Route groups keep them apart:

| Surface | Route group | Users | Auth model | Notes |
|---|---|---|---|---|
| Staff app | `(app)` | Employees, managers, HR, reception, admins, auditors | User session (password/SSO, MFA for privileged roles) | Responsive desktop/tablet/mobile; PWA |
| Kiosk | `(kiosk)` | Shared device at a site | Device credential bound to tenant + site | Locked mode, timed reset, no names displayed |
| Visitor portal | `(visitor)` | External visitors | Opaque invitation token only | Minimal data, mobile-first, public endpoints rate-limited server-side |
| Operator console | `(operator)` | Your own platform team | User session + MFA, operator role | Customer metadata and service health only; no customer records |
| Public/onboarding | `(public)` | Prospects, new tenants | None, then new session | Sign-up, trial, login, password reset |

## Tech stack (proposed)

| Concern | Choice | Reason |
|---|---|---|
| Framework | Next.js App Router, TypeScript strict | Mandated by spec §8 |
| API client | Types generated from the backend OpenAPI spec | The API is the contract; avoids hand-written drift |
| Server state | TanStack Query | Caching, retries, pagination, optimistic states |
| Forms | React Hook Form + Zod | Zod schemas mirror the OpenAPI types |
| UI components | Headless accessible primitives (e.g. Radix) + Tailwind | Meets the WCAG 2.2 AA target |
| i18n | `next-intl` or equivalent | Launch locales: English, French, Portuguese; kiosk language selector |
| Live data | Polling via TanStack Query `refetchInterval` | No SSE/WebSocket at launch |
| Browsers | Latest two versions of Chrome, Edge, Firefox, Safari (desktop and mobile) | Kiosk devices decided later |
| Dates | Timezone-aware library (e.g. date-fns-tz / Temporal) | Show times in site local time, never browser time |
| Testing | Vitest + Testing Library, Playwright for E2E, axe for accessibility | Spec §13 testing strategy |
| Mocking | MSW driven by OpenAPI examples | Frontend can move ahead of backend endpoints |

Final library choices are confirmed in Phase 0.

## Cross-cutting rules

These apply in every phase. Reviewers should check them on every PR.

1. **Tenant and site context.** Every request carries the active tenant (from the session) and, where relevant, the selected site. Query cache keys include the tenant and site, so switching either never shows another scope's cached data.
2. **Permissions drive the UI.** The session includes the user's scoped roles. A `can(action, scope)` helper gates navigation, buttons and routes. A 403 from the API is still handled gracefully.
3. **Time display.** The API sends UTC ISO 8601. Display in the **site's** timezone, labelled when it differs from the viewer's. Overnight sessions show under their assigned shift date.
4. **Idempotency.** Every mutating attendance, visit or device action sends an `Idempotency-Key` generated once per user intent. Retries reuse the same key, so double-taps and network retries never create duplicates.
5. **Error model.** Parse problem-JSON responses centrally. 409 means a state conflict (refresh and explain), 422 a policy violation (show the server's reason), 429 means throttled (show a cooldown). Every error shows the correlation ID for support.
6. **Explicit states.** Every action shows success, failure, pending and, where it applies, *pending sync* / *retrying*. Never show a success that wasn't confirmed by the server.
7. **Accessibility.** WCAG 2.2 AA: keyboard navigation, visible focus, labels, status shown as text plus colour, touch targets of at least 24px (larger on kiosks).
8. **Privacy.** No staff or visitor names on public kiosk screens. No biometric data, tokens or personal data in logs, analytics, URLs (except opaque visitor tokens) or local storage. Camera frames are sent to the verification flow and never persisted client-side.
9. **Estimated data is labelled.** Occupancy and live registers show a freshness timestamp, and "estimated" when the API flags missing data.
10. **Entitlements.** Plan features come from the API. Features outside the plan show an upgrade prompt rather than disappearing silently. Read-only billing mode disables writes but keeps safety screens and exports working.

## Proposed directory structure

```
web/
  app/
    (public)/        login, signup, reset, trial onboarding
    (app)/           authenticated staff application
      dashboard/ attendance/ visitors/ reception/ hr/ safety/ devices/ settings/
    (kiosk)/         kiosk shell and flows
    (visitor)/       invitation registration and passes
  components/        shared UI (design system)
  features/          feature modules: attendance, visits, shifts, ... (hooks, components, schemas)
  lib/
    api/             generated client, fetch wrapper, error parsing, idempotency
    auth/            session, permissions (can()), tenant/site context
    i18n/ time/ telemetry/
  tests/             e2e (Playwright), fixtures, MSW handlers
```

## Phases

| Phase | Doc | Outcome |
|---|---|---|
| 0 | [01-phase-0-foundation.md](01-phase-0-foundation.md) | Project, design system, auth, tenancy, API layer, app shell |
| 1 | [02-phase-1-attendance.md](02-phase-1-attendance.md) | Employee clocking, kiosk QR/PIN/face, history, corrections |
| 2 | [03-phase-2-visitors.md](03-phase-2-visitors.md) | Invitations, visitor portal, reception, kiosk check-in |
| 3 | [04-phase-3-workforce-safety.md](04-phase-3-workforce-safety.md) | Shifts, timesheets, dashboard, live register, emergency export |
| 4 | [05-phase-4-admin-launch.md](05-phase-4-admin-launch.md) | Settings, roles, devices, subscriptions, launch hardening |
| 5–6 | [06-phase-5-6-growth-enterprise.md](06-phase-5-6-growth-enterprise.md) | P1 and P2 roadmap |

Each phase doc lists scope (with requirement IDs), screens, the API endpoints it depends on, key implementation notes, tests and exit criteria.

## Dependency on the backend

The frontend depends on the backend's OpenAPI spec. For each phase:

1. Agree the endpoint contract (paths, schemas, errors) before UI work starts.
2. Build the UI against MSW mocks generated from that contract.
3. Switch to the real API as soon as endpoints land, and run E2E tests against it.

The backend docs (to follow) will use the same phase numbers.
