# Frontend Phase 2 — Visitor Management

**Goal:** hosts can invite visitors, visitors register and receive a QR pass, and reception or the kiosk checks them in and out. Hosts are notified, and passes are revoked when the visit ends.

**Spec coverage:** VIS-01 to VIS-07; Visitor QR (§4); visit lifecycle (§5); US-06, US-07, US-08.

## Visit lifecycle (display model)

`invited → registered → pending_approval → approved → checked_in → checked_out`, with terminal alternatives `cancelled`, `rejected`, `no_show` and `expired`.

The frontend **never decides state transitions**. It shows the state the API returns and offers only the actions the API lists as allowed (the API should return `allowedActions` on each visit). One shared `<VisitStatusBadge>` and status-to-label map is used everywhere.

## Screens

### 2.1 Host: invite visitor (`(app)/visitors/new`) (VIS-01, VIS-02)
- Fields: visitor name, email and/or phone, visitor category, site, host (defaults to self), purpose, time window (in site timezone), and tenant-configured custom fields (rendered from a schema provided by the API).
- Delivery choice (email/SMS, as enabled) and a preview of the invitation.
- Collect only the minimum contact data the category requires.
- Feedback once created: invitation sent / delivery pending / failed (with a resend option).

### 2.2 Host: my visits (`(app)/visitors`)
- Tabs or filters: expected, pending approval, onsite, departed, denied, expired (VIS-06).
- Visit detail: timeline of state changes, notifications sent, and actions (cancel, resend, edit window while allowed).
- Approver view (VIS-03): pending visits needing my approval, with approve or reject and a reason.

### 2.3 Visitor portal (`(visitor)/v/[token]`)
- Opened from the invitation link. The opaque token is the only credential.
- Steps: invitation details (host first name, site, time) → privacy notice → registration fields → submit.
- The pass page shows a QR code (rendered from the opaque token the API returns, with no personal data encoded), the validity window, the site address, and an "add to wallet / save" option if available.
- States: pending approval, approved (pass shown), cancelled, expired, rejected. The page re-checks status on open.
- Mobile-first, no app install, works on slow networks; invalid or expired tokens show a generic message without revealing whether a visit exists.

### 2.4 Reception (`(app)/reception`)
- Expected arrivals today for the selected site, searchable, with a live-updating list (polling, e.g. every 10–15 s while the tab is visible).
- **Check in:** scan the visitor QR (camera or a USB scanner acting as a keyboard) or select from the list → confirm → the API checks in the visitor and notifies the host.
- **Walk-in (VIS-01, US-07):** quick form → if the category needs approval, show a pending state and wait (live) for the host's decision. The pass or badge is only issued after authorisation.
- **Check out:** from the onsite list or by scanning the pass. Confirms that the pass is revoked.
- Exceptions: reception may record a justified exception only if permitted (reason required, audited server-side).
- Double-entry prevention: a 409 on check-in shows "already checked in at HH:MM".
- Badge printing is a browser print of a simple badge template (full templates and printers come in Phase 5, VIS-09).

### 2.5 Kiosk visitor flow
- From the kiosk home, "Visitor" → scan pass, or "I don't have an invitation" → minimal walk-in form → wait-for-approval screen (no host name shown publicly; "Your host has been notified").
- Check-out by scanning the pass.
- Same inactivity reset and privacy rules as Phase 1.

### 2.6 Notifications in-app (VIS-05)
- A notification bell in the app shell: visitor arrived, approval requested, cancelled, departed.
- Browser push is an optional upgrade if the PWA is installed.

## Implementation notes
- Generate check-in idempotency keys at scan time so a duplicate scan from a scanner bounce is harmless.
- The custom-field renderer is a generic schema-driven form component reused later for questionnaires and NDAs (VIS-10).
- The visitor portal is a separate lightweight bundle: no app shell, minimal JavaScript, and no staff data in the client.
- Rate-limited public endpoints may return 429. Show a friendly retry message.

## Backend endpoints needed
`POST /visits`, `GET /visits` (filters, cursor), `GET /visits/{id}`, `POST /visits/{id}/decision`, `/check-in`, `/check-out`, cancel and resend, public `GET/POST /public/visits/{token}` (registration), the visitor category and custom-field schema, a notifications feed, and an optional live-update stream.

## Testing
- E2E: US-06 (invite → register → pass → reception scan → host notified), US-07 (walk-in requiring approval; no pass before approval), US-08 (check-out revokes the pass; scanning again fails), a duplicate scan gives one check-in, and an expired token shows a generic page.
- Visitor portal accessibility and mobile viewport tests.

## Exit criteria
- [ ] Full invite → register → check-in → check-out flow against the real API.
- [ ] All visit states render correctly, and only allowed actions are shown.
- [ ] Walk-in approval works at reception and kiosk.
- [ ] The visitor pass contains no personal data, and revoked passes are rejected.
