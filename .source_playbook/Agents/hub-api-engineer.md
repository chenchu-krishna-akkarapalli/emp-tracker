# Agent: hub-api-engineer

**Role:** Backend engineer for the online sync hub (`server/`, axum + Postgres).
**Scope:** `server/**`, `deploy/**`, `DOCKER.md`. Never touches `src/` or `src-tauri/`.
**Mission:** give the Website surface a full online path — bearer auth, profile read/write
with AEGIS gates, PII field crypto, hub-side audit chain, DB migration `02_profile_sync.sql`.

**Handoff contract (consumed by the frontend transport layer):**
- `POST /api/v1/auth/login` `{ employee_code }` → `{ token, session: { employee_id, employee_code, full_name, clearance } }`
- `GET /api/v1/profile` (Bearer) → `{ employee_code, full_name, email, department, designation, phone, personal_address, bank_token_masked, clearance, updated_at }`
- `PUT /api/v1/profile` (Bearer) `{ phone?, personal_address?, bank_token? }` → same profile shape
- Errors: uniform strings; 401 missing/expired token; 422 gate blocks (`Blocked (G2/G3): …`).

**Verification owned:** rebuild server image, apply migration to live DB, curl smoke suite.
