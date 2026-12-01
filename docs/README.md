# SAVMS Implementation Docs

Implementation plans derived from `SAVMS_Requirements_Specification.docx` (v1.0). Requirement IDs (e.g. `ATT-01`, `US-04`) refer to that spec.

| Area | Status | Entry point |
|---|---|---|
| Frontend (Next.js) | Reviewed | [frontend/00-overview.md](frontend/00-overview.md) |
| Backend (Rust) | Draft for review | [backend/00-overview.md](backend/00-overview.md) |

## Phase alignment

Frontend and backend phases share numbering so they can ship together. Each phase maps to a delivery stage in spec §16. Within a phase, the backend agrees the API contract first, then both sides build in parallel (the frontend against mocks).

| Phase | Name | Spec stage | Priority |
|---|---|---|---|
| 0 | Foundation | Foundation | P0 |
| 1 | Attendance | Commercial MVP | P0 |
| 2 | Visitor management | Commercial MVP | P0 |
| 3 | Workforce, reporting & safety | Commercial MVP | P0 |
| 4 | Administration, devices & billing → launch | Commercial MVP | P0 |
| 5 | Growth | Growth | P1 |
| 6 | Enterprise | Enterprise | P2 |
