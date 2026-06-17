-- employee-tracker hub — Interns & Login Device Logging Schema (09_interns_and_device_logging.sql)
-- Creates interns and login_device_logs tables.
--
-- Idempotent by construction.

BEGIN;

-- ── interns ──────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS interns (
    id         BIGSERIAL PRIMARY KEY,
    name       TEXT NOT NULL,
    email      TEXT NOT NULL UNIQUE,
    start_date TEXT NOT NULL,
    end_date   TEXT NOT NULL,
    status     TEXT NOT NULL DEFAULT 'Interning' CHECK(status IN ('Interning', 'Converted', 'Extended', 'Terminated')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Seed interns matching SQLite seeds if empty
INSERT INTO interns (id, name, email, start_date, end_date, status)
VALUES 
    (10001, 'David Miller', 'david.miller@gmail.com', '2026-06-01', '2026-09-01', 'Interning'),
    (10002, 'Eve Harris', 'eve.harris@gmail.com', '2026-05-15', '2026-08-15', 'Interning')
ON CONFLICT (email) DO NOTHING;

-- ── login device logs ────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS login_device_logs (
    id          BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    session_id  TEXT NOT NULL,
    os          TEXT NOT NULL,
    cpu         TEXT NOT NULL,
    ram         TEXT NOT NULL,
    ip_address  TEXT NOT NULL,
    latitude    DOUBLE PRECISION,
    longitude   DOUBLE PRECISION,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMIT;
