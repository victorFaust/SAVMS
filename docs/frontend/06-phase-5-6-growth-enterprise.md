# Frontend Phases 5 & 6 — Growth (P1) and Enterprise (P2)

These phases are outside the launch commitment. They are outlined at roadmap level and will be expanded into full phase docs once promoted.

## Phase 5 — Growth (P1)

| Area | Frontend work | Spec |
|---|---|---|
| Geofencing | Request location only at punch time. Show accuracy. Flag uncertain readings and send them to an exception workflow. Site geofence editor (map with radius or polygon). | ATT-10 |
| Offline kiosk capture | Encrypted local queue (IndexedDB + WebCrypto) with sequence numbers. Visible "pending sync (n)" state, retry with backoff, and reconciliation results (accepted, duplicate, conflict for review). | ATT-11, DEV-05 |
| NFC/RFID, fingerprint | Device console support for gateways and terminals, credential issuing UI, and project/job time allocation on punches. | ATT-12, DEV-03/04 |
| Passkeys | WebAuthn sign-in and management. | §4 |
| Branding & localisation | Tenant logo and colours applied to the app, kiosk and visitor portal; custom registration fields; more locales; delegated admin. | ORG-06 |
| Visitors+ | Group and recurring invitations, host delegation, VIP privacy, badge template designer and printing through the print bridge, photo capture, versioned NDAs and induction questionnaires, overstay alerts, feedback, delivery workflow. | VIS-08–11, DEV-06 |
| Workforce+ | Shift publishing and swaps, overtime approval, break rules, holiday multipliers, pay-period lock and reopen (audited), scheduled reports, leave and payroll mapping. | WFM-04–06 |
| Safety+ | Incident initiation, muster points, roll call with safe / unaccounted / needs-assistance states, offline roll call, contractor onboarding, permits and expiry alerts. | SAF-03–05 |
| Billing+ | Local currency, add-on purchase (biometrics, SMS, reports, locations), reseller views. | COM-04/05 |

**Key technical work:** service worker and offline storage strategy (Phase 5 is when the PWA becomes properly offline-capable), a location permission UX, and a print bridge integration.

## Phase 6 — Enterprise (P2)

| Area | Frontend work | Spec |
|---|---|---|
| Identity | SSO (OIDC/SAML) login, SCIM provisioning status, enterprise MFA. | ORG-07, SEC-09 |
| Organisation | Subsidiary hierarchy navigation and cross-entity reporting. | ORG-07 |
| Access control | Zones, turnstiles, temporary credentials, denial alerts, door controller status and grant/revoke reconciliation views. | SAF-06, DEV-07 |
| Visitors | Approved ID verification flows; scoped watchlist screening with a human-review queue (no automatic adverse decisions). | VIS-12 |
| Analytics | Anomaly flags for review, workforce trends and forecasts, all labelled as requiring human review. | ATT-13, WFM-07 |
| Devices | Compatibility matrix viewer (vendor, model, firmware). | DEV-08 |
| Customer API | Service account and API key management, webhook subscriptions, delivery logs. | §7 |
| Deployment | Residency and dedicated-deployment indicators, customer-managed key status. | SEC-10 |
| Biometrics | Optional iris/palm adapters after legal review. | §4 |

## Decisions log

| # | Question | Decision |
|---|---|---|
| 1 | Platform operator console at launch (Phase 4.7)? | Yes, basic: customer list, plan, subscription status, service health; no customer records |
| 2 | Launch locales | English, French, Portuguese |
| 3 | Supported browsers | All current major browsers (Chrome, Edge, Firefox, Safari, desktop and mobile; latest two versions). Kiosk devices to be decided later |
| 4 | Face verification provider | Open. Evaluating open-source options; must stay behind the adapter interface |
| 5 | Live updates at launch | The frontend polls; no SSE/WebSocket at P0 |
