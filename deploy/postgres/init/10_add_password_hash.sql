-- employee-tracker hub — password credential column (10_add_password_hash.sql)
-- Adds password_hash (Argon2id PHC string) to employees.
-- Idempotent: ADD COLUMN IF NOT EXISTS + ON CONFLICT guards.

BEGIN;

ALTER TABLE employees ADD COLUMN IF NOT EXISTS password_hash TEXT;

-- Backfill demo/seed accounts so fresh installs can log in immediately.
-- Hash = Argon2id("password"), m=19456, t=2, p=1 — dev only, rotate in production.
UPDATE employees
SET password_hash = '$argon2id$v=19$m=19456,t=2,p=1$Lp32ciuo6soQHAiyk5BbWw$OZWeS0DqwZGYNDMwuTu8z3y7VdxctGE0ju72GImd+78'
WHERE employee_code IN ('EMP-0001', 'EMP-9000')
  AND password_hash IS NULL;

COMMIT;
