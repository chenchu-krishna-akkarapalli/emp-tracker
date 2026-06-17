-- employee-tracker hub — People Module Integration schema (08_people_integration.sql)
-- Creates candidates, onboarding_tasks, secure_documents, exit_requests, and exit_clearances tables.
--
-- Idempotent by construction: safe on fresh init and on re-apply.

BEGIN;

-- ── secure documents ──────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS secure_documents (
    id            BIGSERIAL PRIMARY KEY,
    employee_id   BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    document_type TEXT NOT NULL CHECK(document_type IN ('Policy', 'Contract', 'Tax_ID')),
    file_hash     TEXT NOT NULL,
    signature     TEXT,
    signed_at     TIMESTAMPTZ,
    status        TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Signed', 'Locked')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── candidates ──────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS candidates (
    id               BIGSERIAL PRIMARY KEY,
    name             TEXT NOT NULL,
    email            TEXT NOT NULL UNIQUE,
    onboarding_stage TEXT NOT NULL CHECK(onboarding_stage IN ('Sourced', 'PreOnboarding', 'Converted')),
    mapped_equipment TEXT NOT NULL DEFAULT '[]',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── onboarding tasks ─────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS onboarding_tasks (
    id              BIGSERIAL PRIMARY KEY,
    employee_id     BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    task_name       TEXT NOT NULL,
    department_mask INTEGER NOT NULL,
    status          TEXT NOT NULL CHECK(status IN ('Blocked', 'Pending', 'Completed')),
    dependency_id   BIGINT REFERENCES onboarding_tasks(id) ON DELETE SET NULL,
    document_id     BIGINT REFERENCES secure_documents(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── exit requests ────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS exit_requests (
    id                BIGSERIAL PRIMARY KEY,
    employee_id       BIGINT NOT NULL UNIQUE REFERENCES employees(id) ON DELETE CASCADE,
    category          TEXT NOT NULL CHECK(category IN ('Resignation', 'Termination', 'Deceased')),
    reason            TEXT NOT NULL,
    last_working_day  TEXT NOT NULL,
    status            TEXT NOT NULL CHECK(status IN ('Draft', 'PendingClearance', 'Approved', 'Rejected')),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── exit clearances ──────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS exit_clearances (
    id              BIGSERIAL PRIMARY KEY,
    exit_request_id BIGINT NOT NULL REFERENCES exit_requests(id) ON DELETE CASCADE,
    department      TEXT NOT NULL CHECK(department IN ('IT', 'Finance', 'HR', 'Operations')),
    signed_off_by   BIGINT REFERENCES employees(id) ON DELETE SET NULL,
    signed_off_at   TIMESTAMPTZ,
    status          TEXT NOT NULL DEFAULT 'Pending' CHECK(status IN ('Pending', 'Completed')),
    UNIQUE(exit_request_id, department)
);

COMMIT;
