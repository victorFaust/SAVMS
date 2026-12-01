# Backend Phases 5 & 6 — Growth (P1) and Enterprise (P2)

These phases are outside the launch commitment. They are outlined at roadmap level and will be expanded into full phase docs once promoted.

## Phase 5 — Growth (P1)

| Area | Backend work | Spec |
|---|---|---|
| Geofencing | Site geofences (PostGIS or a simple radius/polygon check). Validate coordinates and accuracy at punch time only; flag uncertain readings into exceptions. No continuous tracking | ATT-10 |
| Offline capture & sync | Signed, sequence-numbered device event batches (`POST /devices/{id}/events`): dedupe by `(tenant, device, source_event_id)`, detect gaps, estimate clock drift from heartbeats, keep both device and server time, and send conflicts to review | ATT-11, DEV-05 |
| Gateways & terminals | Mutual-TLS gateway enrolment, certificate rotation, a vendor adapter trait for fingerprint and RFID terminals, signed device results, credential mapping (cryptographic cards preferred) | ATT-12, DEV-03, DEV-04 |
| Passkeys | WebAuthn registration and authentication (`webauthn-rs`) | §4 |
| Live updates | Optional SSE for reception, dashboard and roll call if polling becomes costly (frontend polls at launch) | — |
| Branding & localisation | Tenant branding assets, more locales, delegated administration | ORG-06 |
| Visitors+ | Group and recurring visits, host delegation, VIP privacy, badge templates and print bridge API, versioned NDAs and questionnaires, overstay jobs, delivery workflow | VIS-08–11, DEV-06 |
| Workforce+ | Shift publishing and swaps, overtime approvals, break rules, holiday multipliers, pay-period locking (reopen through an audited workflow), scheduled reports, leave and payroll mapping | WFM-04–06 |
| Safety+ | Incidents, muster points, roll-call statuses, offline roll-call sync, contractor permits and expiry jobs | SAF-03–05 |
| Billing+ | Local currencies, add-ons, reseller/partner accounts | COM-04, COM-05 |

## Phase 6 — Enterprise (P2)

| Area | Backend work | Spec |
|---|---|---|
| Identity | OIDC/SAML SSO, SCIM 2.0 provisioning, enterprise MFA policies | ORG-07, SEC-09 |
| Organisation | Subsidiary hierarchy, cross-entity scoped reporting | ORG-07 |
| Integrations | HRIS sync, payroll export APIs, customer API with scoped service accounts, signed webhooks with retries and delivery audit | §7 |
| Access control | Door controller and turnstile adapters, zones, temporary credentials, grant/revoke reconciliation, denial alerts | SAF-06, DEV-07 |
| Visitors | ID verification provider adapter; watchlist screening with mandatory human review (no automatic adverse decisions) | VIS-12 |
| Analytics | Configurable anomaly flags and forecasts, always routed to human review | ATT-13, WFM-07 |
| Deployment | Regional residency, dedicated tenant deployments, customer-managed keys (the key hierarchy from Phase 4), security event export | SEC-09, SEC-10 |
| Devices | Certified compatibility matrix (vendor, model, firmware) | DEV-08 |
| Biometrics | Optional iris/palm adapters after legal and accuracy review | §4 |
| Scaling | Extract modules (e.g. device ingestion, notifications) into services only if metrics justify it | §8 |

## Decisions log (backend)

| # | Question | Decision | Follow-up |
|---|---|---|---|
| 1 | Face verification stack | **CompreFace** (self-hosted) behind the `FaceVerifier` adapter | Confirm the chosen model weights allow commercial use before production; pick a liveness model |
| 2 | Hosting | **Local only for now** (Docker Compose on developer machines) | Choose hosting and region before pilot; launch-hardening items that need real infrastructure wait until then |
| 3 | Email provider | **Gmail SMTP** (app password) behind the email adapter | Gmail's daily sending limits suit development only; replace before pilot. SMS is mocked until a provider is chosen |
| 4 | Payment provider | **Mocked** behind the billing adapter | Choose a real provider before charging customers |
| 5 | Attendance during billing grace | **Keep recording punches** through the grace period | — |
