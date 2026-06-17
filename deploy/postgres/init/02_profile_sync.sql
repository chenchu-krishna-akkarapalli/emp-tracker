-- employee-tracker hub — profile self-service sync (PLAYBOOK_CORE_HR Tasks 1–3)
-- Adds the ESS profile columns the hub encrypts at rest (ChaCha20-Poly1305,
-- "hexnonce:hexciphertext" — same format as the desktop vault) and the demo
-- clearance masks matching src-tauri/src/storage.rs seeds.
--
-- Idempotent by construction: safe on fresh init (runs after 01_init.sql via
-- /docker-entrypoint-initdb.d) AND on re-apply against a live database:
--   docker compose exec -T postgres psql -U hrms -d employee_tracker \
--     -f /docker-entrypoint-initdb.d/02_profile_sync.sql

BEGIN;

-- ── ESS profile columns (PII columns hold ciphertext only) ──────────────────
ALTER TABLE employees ADD COLUMN IF NOT EXISTS phone TEXT;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS personal_address_enc TEXT;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS bank_token_enc TEXT;

-- ── demo clearances (smoke tests only — remove before production rollout) ───
-- EMP-0001: READ_PROFILE | WRITE_PERSONAL (0b0011) — matches the desktop seed.
INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, status)
VALUES (1, 'EMP-0001', 'Demo Employee',
        'demo@employee-tracker.local', 'Engineering', 'Software Engineer', 3, 'active')
ON CONFLICT (employee_code) DO NOTHING;
UPDATE employees SET clearance_mask = 3 WHERE employee_code = 'EMP-0001';

-- EMP-9000: full ESS space (0b1111) — HR admin demo identity.
INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, status)
VALUES (900, 'EMP-9000', 'HR Administrator',
        'hradmin@employee-tracker.local', 'Human Resources', 'HR Admin', 15, 'active')
ON CONFLICT (employee_code) DO NOTHING;

COMMIT;
