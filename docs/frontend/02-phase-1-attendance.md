# Frontend Phase 1 — Attendance

**Goal:** staff can clock in and out, take breaks and review their history, from their own device or a site kiosk, using QR, PIN or face verification. They can request corrections, and managers can approve them.

**Spec coverage:** ATT-01, ATT-02, ATT-03 (display), ATT-05 (client side), ATT-06, ATT-07, ATT-09; DEV-01/02 (kiosk shell side); credential methods from §4 (dynamic QR, PIN, face); US-01, US-02, US-04.

## Screens

### 1.1 Employee home (`(app)/attendance`)
- A large primary action whose state comes from the API: **Clock in**, **Start break / End break**, **Clock out**.
- The current status card: on shift since X (site time), current break, assigned shift today.
- Method selection where the policy allows: web/mobile (authenticated), scan the kiosk QR, face verification.
- Recent punches (last 7 days) and a link to full history.
- A missing-punch banner when the API reports an open or incomplete session (ATT-06).

### 1.2 Scan kiosk QR (employee device)
- Camera QR scanner (with permission handling and a manual code-entry fallback).
- Sends the scanned challenge plus the authenticated staff session to the API. The client never decides validity.
- Results: success (time and site shown), expired challenge, replayed challenge, wrong site, policy blocked. Each has a clear message and next step.

### 1.3 Attendance history (`(app)/attendance/history`)
- Sessions list by shift date: start, end, breaks, total, and status (complete, incomplete, late, early departure) as computed by the API.
- Expand a session to see its source events: method, device, event time vs server receipt time, verification outcome.
- "Request correction" from a session or for a missing day.

### 1.4 Corrections (ATT-07)
- **Submit:** choose the session or date, proposed times or event type, and a reason (required). Show the original events read-only beside the proposal.
- **My requests:** status (pending, approved, rejected) with the approver's comment.
- **Manager queue** (`(app)/attendance/approvals`): filter by team, site and date. Side-by-side original vs proposed. Approve or reject with a comment. Hide or disable approval on the manager's own requests (the server enforces independent approval too). Bulk actions only where the API supports them.
- After a decision, invalidate the affected session and timesheet queries.

### 1.5 Manual attendance (ATT-09)
- An authorised user records attendance on behalf of staff: reason required, clearly marked "manual" in all views.
- This also serves as the accessible non-biometric path.

### 1.6 Kiosk (`(kiosk)`)
- **Device pairing:** an admin generates a pairing code in the app (Phase 4 device console; a minimal version here), and the kiosk enters it to receive a device credential bound to tenant and site.
- **Locked mode:** full screen, no navigation outside kiosk routes, inactivity reset (configurable, e.g. 30 s), periodic heartbeat, and an admin exit gesture plus PIN.
- **Home:** large "Staff" and "Visitor" actions (the visitor flow comes in Phase 2), a language selector, and the site clock.
- **Dynamic QR display:** a rotating signed challenge fetched from the API, refreshed before expiry, with a countdown ring. If refresh fails, show "QR unavailable — use PIN".
- **PIN flow:** large keypad, masked entry, staff identifier + PIN (as the API defines). Lockout and rate-limit messages come from the API (429 or a lockout code).
- **Face flow:** camera permission and preview → capture the frames the verification provider requires → submit → result. Low confidence or liveness failure offers PIN fallback. Raw frames are never stored client-side.
- **Confirmation:** show the action and time, with no full name (initials or employee number only), then auto-reset.
- **Connectivity:** if offline, show "Offline — attendance not recorded, please retry or use another method". The P0 kiosk does not queue punches; encrypted offline capture is Phase 5 (ATT-11).

### 1.7 Face enrolment (operator-assisted)
- Shown only to operators with enrolment permission: select the staff member → privacy notice and lawful-basis acknowledgement (wording from tenant config) → guided quality capture → submit → result.
- Revoke enrolment action.
- The UI must state that a failed match is not proof of absence and always point to alternatives.

## Implementation notes
- **Idempotency:** one key per button press, held until a definitive server response. Disable the button while a request is in flight. A retry after a timeout reuses the key.
- **Concurrent sessions:** if the API returns 409 (e.g. already clocked in on another device), refetch the status and explain what happened.
- **Server time:** display server receipt time, never the device clock.
- **Camera:** an abstraction around `getUserMedia` handling denied, unavailable and multiple cameras. QR decoding in a web worker.
- **Live status:** the manager approvals queue and kiosk status poll (no push at launch).
- **Face provider:** the verification SDK sits behind an adapter interface so the vendor can change. The client submits evidence; the API decides (spec: never trust a client boolean).
- **Kiosk security:** the device credential is stored in the most protected browser storage available, and can be revoked remotely (the next heartbeat or request gets 401 → returns to the pairing screen).

## Backend endpoints needed
`POST /attendance/events`, `GET /attendance/status` (current state), `GET /attendance/sessions`, `POST /corrections`, `GET /corrections`, `POST /corrections/{id}/decision`, `POST /verification/challenges`, `POST /verification/results`, `POST /credentials/enrolments`, device pairing and heartbeat, kiosk challenge issuance, PIN verification.

## Testing
- Unit: action state machine (clocked out → in → break → in → out), idempotency on retry, timezone display of overnight sessions.
- E2E: US-01 (valid QR creates one event; expired or replayed QR rejected), US-02 (face pass; low confidence → PIN fallback), US-04 (correction approved, original unchanged, totals updated), a double-tap creates one event, kiosk inactivity reset, a revoked kiosk returns to pairing.
- Accessibility: kiosk keypad by keyboard and screen reader; status announced through live regions.
- Manual: tablets and phones in the compatibility matrix, camera on iOS Safari and Android Chrome.

## Exit criteria
- [ ] Staff can clock in and out and take breaks via web, kiosk QR, kiosk PIN and face, against the real API.
- [ ] No duplicate events from retries or double taps (verified by E2E).
- [ ] Correction submit and approve flow works, and original events stay visible.
- [ ] Kiosk shows no personal names, resets on inactivity, and handles revocation.
- [ ] Every biometric path has a working non-biometric fallback.
