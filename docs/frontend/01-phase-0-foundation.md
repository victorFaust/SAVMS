# Frontend Phase 0 — Foundation

**Goal:** a deployable, empty-but-real application. Users can sign up, log in, choose tenant and site, and move through a permission-aware shell. Every later phase plugs features into this.

**Spec coverage:** ORG-01 (UI for creating a tenant), ORG-04 (scope in the client), ORG-05 (basic invites), SEC-02 (MFA UI), the §11 interaction design rules, and the §16 Foundation stage.

## Scope

### 0.1 Project setup
- Next.js App Router, TypeScript strict, ESLint, Prettier, path aliases.
- Route groups `(public)`, `(app)`, `(kiosk)`, `(visitor)` with separate layouts.
- Environment config (API base URL, feature flags) validated at startup.
- CI: typecheck, lint, unit tests, build, Playwright smoke test, axe check. Preview deployments for each PR.

### 0.2 API layer
- Generate TypeScript types and client from the backend OpenAPI spec; a script regenerates them and CI fails on drift.
- A fetch wrapper that:
  - attaches auth, tenant context and a per-request correlation ID,
  - parses problem-JSON into a typed `ApiError` (status, code, detail, correlationId),
  - supports an `Idempotency-Key` header through a `useIdempotentMutation` helper (one key per user intent, reused on retry).
- TanStack Query setup: cache keys always include `tenantId` (and `siteId` where scoped), with sensible retry rules (never auto-retry 4xx).
- Cursor pagination hook (`useCursorList`) shared by all list screens.
- MSW handlers seeded from OpenAPI examples for development and tests.

### 0.3 Authentication and session
- Login, logout, password reset, accept invitation, MFA enrolment and challenge (required for privileged roles).
- Session handling: HTTP-only secure cookies handled by Next.js route handlers or the API directly. Tokens are never placed in localStorage.
- Session expiry and refresh, plus a "session expired" re-auth modal that keeps in-progress form data.
- SSO buttons are stubbed behind a flag (built in Phase 6).

### 0.4 Tenancy, roles and permissions
- Session payload includes the user, tenant memberships, scoped roles (tenant, site, department) and plan entitlements.
- `TenantProvider` and `SiteProvider`: a site selector in the header, remembered per user. Changing tenant clears the query cache.
- `can(action, scope)` helper plus `<Can>` component and route guards. The navigation is generated from permissions.
- Handle 401 (redirect to login), 403 (an "insufficient access" page that names the missing scope) and suspended or read-only tenants (a banner).

### 0.5 Tenant onboarding (ORG-01)
- Sign-up → create tenant → choose plan or trial → wizard for the first admin, first site (timezone, address), and departments.
- Each wizard step resumes safely if abandoned.

### 0.6 Design system
- Design tokens (colour, spacing, type, radius) with a light theme. Dark theme is optional and decided later.
- Accessible primitives: Button, Input, Select, Combobox, DatePicker (site-timezone aware), Dialog, Drawer, Toast, Tabs, Table (sortable, paginated, empty/loading/error states), Badge (status = text + colour + icon), Form field with error, Skeleton, EmptyState.
- `<StatusBadge>` vocabulary shared across features (present, late, absent, incomplete, pending, onsite, expired…).
- `<Timestamp>` component: renders in site timezone, with UTC and viewer-local time in a tooltip.
- Layout shell: responsive sidebar or bottom nav, header with tenant/site switcher, user menu, notifications slot.
- Storybook (or similar) with accessibility checks in CI.

### 0.7 Internationalisation and formatting
- i18n framework wired in with English (default), French and Portuguese, and all strings externalised from day one. CI fails on missing translation keys. Layouts are tested with longer French and Portuguese strings.
- Locale-aware numbers, dates and durations (hours:minutes display helper).

### 0.8 Observability
- Client error reporting with personal-data scrubbing.
- Web vitals, and the correlation ID attached to error reports.
- An analytics event wrapper that blocks known personal or biometric fields.

### 0.9 Basic user management (ORG-05, minimal)
- User list, invite user with role and scope, deactivate. Full custom roles come in Phase 4.

## Backend endpoints needed
Auth (login/logout/refresh/MFA/reset/invite accept), `GET /me` (session, memberships, roles, entitlements), tenant creation and onboarding, sites and departments CRUD (minimal), users list/invite/deactivate. The OpenAPI document must be published.

## Testing
- Unit: fetch wrapper error parsing, idempotency key reuse, `can()` rules, timestamp/timezone formatting (including DST transitions).
- Component: design system primitives with axe.
- E2E: sign-up → onboarding → login → site switch. A user with no permission for a route gets 403 handling. Switching tenant shows no stale data.

## Exit criteria
- [ ] A new tenant can be created and onboarded end to end against the real API.
- [ ] The navigation and routes respect scoped roles; the cross-tenant cache test passes.
- [ ] CI runs typecheck, lint, unit, E2E smoke and axe on every PR, with preview deploys.
- [ ] OpenAPI client generation is automated.
- [ ] Design system primitives are documented and pass accessibility checks.
