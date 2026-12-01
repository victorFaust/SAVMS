# Frontend Phase 4 — Administration, Devices, Billing & Launch

**Goal:** tenant admins can run their organisation without support: roles, devices, retention and subscription. The application is hardened for the commercial MVP launch.

**Spec coverage:** ORG-05 (full), DEV-01, DEV-02 (admin side), SEC-03 (audit viewer), SEC-04 (retention UI), COM-01, COM-02, COM-03; US-10, US-13; §16 release gates (frontend part).

## Screens

### 4.1 Settings — roles and access (ORG-05)
- Role list (built-in and custom). A custom role editor listing permissions grouped by area, with clear descriptions and least-privilege defaults.
- Assign roles with scope (tenant, site, department). Invitations, deactivation and reactivation.
- **Access review:** a list of users with privileged roles and last activity, so admins can confirm or revoke access.

### 4.2 Settings — organisation
- Sites and departments management (extends Phase 0), visitor categories and approval rules (VIS-03 configuration), notification preferences.
- Retention settings (SEC-04): per data category retention periods within the limits the API allows, and legal hold indicators (read-only unless permitted).

### 4.3 Device console (`(app)/devices`) (DEV-01)
- Device list: name, type (kiosk), site, status, last heartbeat, app version.
- Register (generate a pairing code), rename, move site and revoke (with confirmation; the kiosk returns to pairing).
- Device detail: heartbeat history, recent events and a "send test event" action where supported.
- Health indicators: stale heartbeat warning.

### 4.4 Credentials and biometric administration (SEC-06, US-13)
- Per staff member: credential list (PIN set or unset, face enrolled with date, method only, never template data).
- Revoke credential or delete biometric template with confirmation. Show the audit outcome and the backup-expiry note returned by the API.
- PIN reset (supervised recovery flow).

### 4.5 Audit log (SEC-03)
- A searchable, filterable list: actor, action, target, time and correlation ID. Read-only. Export only for permitted roles (and the export itself is audited server-side).

### 4.6 Subscription and billing (COM-01, COM-02, COM-03)
- Plan overview: current plan, entitlements, usage against limits (active staff, sites), trial days left, renewal date.
- Invoices list and download. Payment method management through the payment provider's hosted UI (no card data handled by our frontend).
- Upgrade and downgrade flow showing feature differences.
- **Grace period and read-only mode:** a persistent banner. All write actions are disabled with an explanation, while safety screens, exports and data export stay available.
- Entitlement-gated features show an upgrade prompt.

### 4.7 Platform operator console (basic, required for launch)
- A separate `(operator)` route group, restricted to the platform operator role, with mandatory MFA.
- **Tenant list:** name, created date, plan, trial or subscription status (active, grace, read-only, cancelled), active staff and site counts.
- **Tenant detail:** provisioning status, plan and entitlements, billing state, and actions such as extending a trial or suspending and reactivating a tenant (confirmation and reason required; audited).
- **Service health:** API status, background queue age, device sync and notification delivery summaries.
- **No access to customer records** (staff, attendance, visitors), as spec §2 requires. Time-limited, audited support access is a later feature.

## Launch hardening
- **Accessibility audit:** manual WCAG 2.2 AA review of all P0 screens (keyboard, screen reader, contrast, zoom to 200%, reduced motion). Fix all blockers.
- **Performance:** route-level code splitting. Kiosk and visitor bundles kept small. Lighthouse budgets in CI. Check-in UI interaction to confirmation within the p95 ≤ 3 s target on supported devices (excluding user interaction).
- **Browser matrix:** test the latest two versions of Chrome, Edge, Firefox and Safari on desktop and mobile, including camera behaviour. The kiosk device list will be added once decided.
- **Security review:** CSP headers, no secrets in the client bundle, dependency audit, a check that no personal data reaches analytics or logs, clickjacking protection (except where kiosk embedding is required), secure cookie flags.
- **Localisation:** English, French and Portuguese reviewed by native speakers and tested end to end, including the visitor portal, invitations and kiosk.
- **Error and empty states:** review across all screens.
- **Support:** correlation IDs visible in error UIs; in-app help links.
- **Pilot readiness:** E2E suite for all P0 user stories passing against staging.

## Backend endpoints needed
Roles and permissions catalogue, role assignment, access review data, devices CRUD/revoke/heartbeat history, credential listing and revocation, audit log query and export, retention settings, subscription/plan/usage/invoices, payment provider session links, and the tenant read-only status in `GET /me`.

## Testing
- E2E: US-10 (onboard a tenant; a second tenant cannot see its data, checked through the UI and direct URL access), US-13 (delete a template; credential shows revoked), custom role restricts navigation, revoked device loses access, read-only mode blocks writes but allows the safety register and exports.
- Full P0 regression suite and accessibility audit report.

## Exit criteria (MVP launch, frontend)
- [ ] Every P0 requirement has a traceable screen and passing test.
- [ ] Accessibility audit completed with no outstanding blockers.
- [ ] Performance budgets met; browser and device matrix published.
- [ ] Security review of the frontend completed.
- [ ] Pilot customer acceptance on staging.
