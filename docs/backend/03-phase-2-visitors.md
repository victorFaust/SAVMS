# Backend Phase 2 — Visitor Management

**Goal:** a visit lifecycle state machine with invitations, opaque QR passes, approvals, check-in and check-out, and host notifications by email and SMS.

**Spec coverage:** VIS-01 to VIS-07, Visitor QR (§4), the §5 lifecycle, messaging integration (§7); US-06, US-07, US-08.

## Data model

| Table | Key columns / constraints |
|---|---|
| `visitors` | `tenant_id`, minimal contact data (name, email?, phone?), `created_at`. Minimised and covered by retention rules |
| `visitor_categories` | Per tenant: `requires_approval`, approver rule (host, role, specific users), required fields, custom field schema (JSON Schema), per-site overrides |
| `visits` | `tenant_id`, `site_id`, `visitor_id`, `host_employee_id`, `category_id`, `purpose`, `window_start`, `window_end`, `status`, `custom_fields` (JSONB validated against the category schema), `checked_in_at?`, `checked_out_at?`, `created_by` |
| `visit_transitions` | Insert-only history: from, to, actor, reason, at |
| `visit_passes` | `visit_id`, `token_digest` (SHA-256 of a 256-bit random token; unique), `valid_from`, `valid_until`, `status` (active, used, revoked), `revoked_at?` |
| `notification_deliveries` | Channel, recipient (masked), template, status, provider ID, attempts, last error |

## Core logic

### 2.1 State machine
`invited → registered → pending_approval → approved → checked_in → checked_out`; terminal alternatives `cancelled`, `rejected`, `no_show`, `expired`.

- Implemented as a pure domain function `transition(visit, action, actor_ctx) -> Result<NewState, DomainError>`. Every transition writes `visit_transitions`, an audit record and outbox messages.
- Each visit response includes `allowed_actions`, computed from state and the caller's permissions.
- Concurrency: transitions lock the visit row. Double check-in returns 409 with the existing check-in time (VIS-04).
- Scheduled jobs: mark `expired` after the window ends (with grace), `no_show` for approved visits never checked in, and revoke their passes (VIS-07).

### 2.2 Invitations and passes (VIS-01, VIS-02)
- `POST /visits` creates the visitor, visit and pass in one transaction. The raw token is returned only once (inside the invitation link and QR), and only its digest is stored.
- The QR encodes only the opaque token (no personal data). Lookup is by digest; constant-time comparison is implicit in the hash lookup.
- Invitation email/SMS goes out through the outbox, using per-tenant templates in English, French and Portuguese chosen by the visitor's or tenant's locale.

### 2.3 Public visitor endpoints
- `GET /public/visits/{token}` returns minimal details: host first name, site name and address, window, status, required fields and privacy notice.
- `POST /public/visits/{token}/registration` validates against the category schema → `registered` → `pending_approval` or `approved`.
- Strict rate limiting by IP and token. Invalid, expired and unknown tokens all return the same generic 404 (no enumeration).

### 2.4 Approvals (VIS-03)
- The approver is resolved from the category rule. `POST /visits/{id}/decision` (approve or reject with reason) → notify the visitor and host.
- Walk-ins (US-07): reception creates the visit. If approval is required, the pass is created inactive and only activated on approval.

### 2.5 Check-in and check-out (VIS-04, VIS-07)
- `POST /visits/{id}/check-in` or `POST /visits/check-in` with a scanned token: validate the pass (active, within window, matches the site) → `checked_in` → mark the pass `used` for entry → notify the host (VIS-05).
- Reception justified exceptions: a separate permission, reason required, audited.
- `POST /visits/{id}/check-out` → `checked_out` → pass `revoked` → occupancy updated (Phase 3 reads this).
- Kiosk principals can check in and out at their bound site only.

### 2.6 Notifications (VIS-05)
- `notifications` module: channel adapters (email, SMS). Each is a trait with a provider implementation chosen per deployment.
- Delivery tracking with retries, provider callbacks (signed webhook verification) and opt-out rules.
- In-app notification feed for hosts: a `user_notifications` table and `GET /notifications` (the frontend polls).

## API delivered
`POST /visits`, `GET /visits` (filters: status, site, host, date; cursor), `GET /visits/{id}`, `POST /visits/{id}/decision`, `POST /visits/{id}/check-in`, `POST /visits/check-in` (by token), `POST /visits/{id}/check-out`, `POST /visits/{id}/cancel`, `POST /visits/{id}/resend`, `GET/POST /public/visits/{token}…`, `/visitor-categories` CRUD, `GET /notifications`, `POST /notifications/{id}/read`.

## Testing
- Domain: an exhaustive transition table test (every state × action → expected result).
- Integration: US-06, US-07 (no active pass before approval), US-08 (check-out revokes the pass; a reused token fails). Concurrent double check-in gives one success. The expiry job revokes passes.
- Security: the token appears in no logs; enumeration attempts get identical responses and get rate-limited.
- Notification retries and dead-lettering.

## Exit criteria
- [ ] Full visitor flow works end to end with the frontend (reception, kiosk and visitor portal).
- [ ] Pass tokens are opaque and stored only as digests; revocation is enforced.
- [ ] Email and SMS delivery are tracked, with retries.
