-- employee-tracker hub — bootstrap schema
-- Mirrors the playbook contracts: bitmask clearances, append-only ledgers,
-- hash-chain columns for AEGIS G7. Runs once on first `docker compose up`.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ── core identity (PLAYBOOK_CORE_HR) ────────────────────────────────────────
CREATE TABLE employees (
    id              BIGSERIAL PRIMARY KEY,
    employee_code   TEXT NOT NULL UNIQUE CHECK (employee_code ~ '^[A-Z0-9-]{4,12}$'),
    full_name       TEXT NOT NULL CHECK (char_length(full_name) BETWEEN 1 AND 120),
    email           TEXT NOT NULL UNIQUE CHECK (char_length(email) <= 254),
    department      TEXT,
    designation     TEXT,
    clearance_mask  BIGINT NOT NULL DEFAULT 1,
    status          TEXT NOT NULL DEFAULT 'active'
                    CHECK (status IN ('active', 'terminated', 'suspended')),
    password_hash   TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── sessions (AEGIS G1 — workstation-bound, fixation-safe) ──────────────────
CREATE TABLE sessions (
    id                      BIGSERIAL PRIMARY KEY,
    employee_id             BIGINT NOT NULL REFERENCES employees(id),
    workstation_fingerprint TEXT NOT NULL CHECK (char_length(workstation_fingerprint) <= 128),
    token_hash              TEXT NOT NULL,
    issued_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at              TIMESTAMPTZ NOT NULL,
    revoked                 BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX idx_sessions_employee ON sessions (employee_id, expires_at DESC);

-- ── punch ledger (PLAYBOOK_TIME_ATTENDANCE — offline queue sync target) ─────
CREATE TABLE punch_events (
    id               BIGSERIAL PRIMARY KEY,
    employee_id      BIGINT NOT NULL REFERENCES employees(id),
    event_type       TEXT NOT NULL CHECK (event_type IN ('in', 'out')),
    occurred_at      TIMESTAMPTZ NOT NULL,
    verified_offline BOOLEAN NOT NULL DEFAULT false,
    device_sig       TEXT NOT NULL CHECK (char_length(device_sig) <= 512),
    workstation_id   TEXT NOT NULL CHECK (char_length(workstation_id) <= 128),
    synced_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_punch_employee_time ON punch_events (employee_id, occurred_at DESC);

-- ── audit ledger (AEGIS G7 — hash-chained, append-only) ─────────────────────
CREATE TABLE audit_ledger (
    id          BIGSERIAL PRIMARY KEY,
    actor_id    BIGINT,
    module      TEXT NOT NULL,
    action      TEXT NOT NULL,
    before_hash TEXT,
    after_hash  TEXT,
    prev_hash   TEXT,
    entry_hash  TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- append-only enforcement: UPDATE/DELETE on ledgers is a hard fault
CREATE OR REPLACE FUNCTION forbid_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'table % is append-only (AEGIS G7)', TG_TABLE_NAME;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER audit_ledger_append_only
    BEFORE UPDATE OR DELETE ON audit_ledger
    FOR EACH ROW EXECUTE FUNCTION forbid_mutation();

CREATE TRIGGER punch_events_append_only
    BEFORE UPDATE OR DELETE ON punch_events
    FOR EACH ROW EXECUTE FUNCTION forbid_mutation();

-- ── demo seed ───────────────────────────────────────────────────────────────
-- Role-based demo accounts (HR Admin / Project Manager / Team Lead) are seeded in
-- 13_role_based_seed.sql, which runs after all the per-module mask columns exist.
