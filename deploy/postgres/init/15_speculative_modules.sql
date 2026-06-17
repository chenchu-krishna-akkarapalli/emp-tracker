-- Migration 15: Speculative / Futuristic Modules Schema Init
-- Defines schemas for Compensation, Expenses, Performance, OKRs, LMS, Engagement, Helpdesk, and Collaboration.
-- Idempotent by construction (IF NOT EXISTS).

BEGIN;

-- ── 1. Compensation ──────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS salary_revisions (
    id             BIGSERIAL PRIMARY KEY,
    employee_id    BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    old_salary_id  BIGINT REFERENCES employee_salaries(id) ON DELETE SET NULL,
    new_annual_ctc DOUBLE PRECISION NOT NULL,
    proposed_by    BIGINT NOT NULL REFERENCES employees(id),
    status         TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Pending', 'Sanctioned', 'Rejected')),
    justification  TEXT NOT NULL,
    sanctioned_at  TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS hike_gates (
    id             BIGSERIAL PRIMARY KEY,
    revision_id    BIGINT NOT NULL REFERENCES salary_revisions(id) ON DELETE CASCADE,
    manager_id     BIGINT NOT NULL REFERENCES employees(id),
    rank_level     INTEGER NOT NULL,
    approved       INTEGER NOT NULL DEFAULT 0,
    signature_hash TEXT,
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(revision_id, manager_id)
);

-- ── 2. Travel & Expenses ─────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS travel_trips (
    id          BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    purpose     TEXT NOT NULL,
    destination TEXT NOT NULL,
    start_date  DATE NOT NULL,
    end_date    DATE NOT NULL,
    status      TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Approved', 'Closed')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS expense_claims (
    id                 BIGSERIAL PRIMARY KEY,
    trip_id            BIGINT REFERENCES travel_trips(id) ON DELETE SET NULL,
    employee_id        BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    category           TEXT NOT NULL CHECK(category IN ('Travel', 'Lodging', 'Meals', 'Incidentals')),
    amount             DOUBLE PRECISION NOT NULL,
    currency           TEXT NOT NULL DEFAULT 'USD',
    receipt_file_hash  TEXT NOT NULL,
    compliance_status  TEXT NOT NULL DEFAULT 'Compliant' CHECK(compliance_status IN ('Compliant', 'ViolationFlagged')),
    justification      TEXT,
    reimbursed_at      TIMESTAMPTZ,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 3. Performance Cycles ────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS performance_cycles (
    id         BIGSERIAL PRIMARY KEY,
    name       TEXT NOT NULL,
    start_date DATE NOT NULL,
    end_date   DATE NOT NULL,
    status     TEXT NOT NULL DEFAULT 'Active' CHECK(status IN ('Active', 'Closed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS kra_records (
    id          BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    cycle_id    BIGINT NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
    title       TEXT NOT NULL,
    weight      DOUBLE PRECISION NOT NULL CHECK (weight > 0.0 AND weight <= 100.0),
    score       DOUBLE PRECISION,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS peer_feedback (
    id                 BIGSERIAL PRIMARY KEY,
    employee_id        BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    cycle_id           BIGINT NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
    feedback_scrambled TEXT NOT NULL,
    rating             DOUBLE PRECISION NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 4. OKRs ──────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS okr_objectives (
    id            BIGSERIAL PRIMARY KEY,
    employee_id   BIGINT REFERENCES employees(id) ON DELETE CASCADE,
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    target_year   INTEGER NOT NULL,
    target_quarter INTEGER NOT NULL CHECK (target_quarter BETWEEN 1 AND 4),
    progress      DOUBLE PRECISION NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS okr_key_results (
    id           BIGSERIAL PRIMARY KEY,
    objective_id BIGINT NOT NULL REFERENCES okr_objectives(id) ON DELETE CASCADE,
    title        TEXT NOT NULL,
    start_value  DOUBLE PRECISION NOT NULL DEFAULT 0.00,
    target_value DOUBLE PRECISION NOT NULL,
    current_value DOUBLE PRECISION NOT NULL DEFAULT 0.00,
    weight       DOUBLE PRECISION NOT NULL DEFAULT 100.00,
    progress     DOUBLE PRECISION NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS okr_checkins (
    id            BIGSERIAL PRIMARY KEY,
    kr_id         BIGINT NOT NULL REFERENCES okr_key_results(id) ON DELETE CASCADE,
    checked_in_by BIGINT NOT NULL REFERENCES employees(id),
    value         DOUBLE PRECISION NOT NULL,
    notes         TEXT,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 5. Learning Management (LMS) ─────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS courses (
    id          BIGSERIAL PRIMARY KEY,
    title       TEXT NOT NULL,
    description TEXT,
    difficulty  TEXT NOT NULL DEFAULT 'Beginner' CHECK(difficulty IN ('Beginner', 'Intermediate', 'Advanced')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS course_lessons (
    id            BIGSERIAL PRIMARY KEY,
    course_id     BIGINT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    content_url   TEXT NOT NULL,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS course_enrollments (
    id           BIGSERIAL PRIMARY KEY,
    employee_id  BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    course_id    BIGINT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    progress     DOUBLE PRECISION NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    status       TEXT NOT NULL DEFAULT 'Enrolled' CHECK(status IN ('Enrolled', 'InProgress', 'Completed')),
    completed_at TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 6. Engagement ────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS surveys (
    id               BIGSERIAL PRIMARY KEY,
    title            TEXT NOT NULL,
    active_until     TIMESTAMPTZ NOT NULL,
    min_cohort_size  INTEGER NOT NULL DEFAULT 5,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS survey_responses (
    id            BIGSERIAL PRIMARY KEY,
    survey_id     BIGINT NOT NULL REFERENCES surveys(id) ON DELETE CASCADE,
    response_data TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS peer_recognitions (
    id           BIGSERIAL PRIMARY KEY,
    sender_id    BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    recipient_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    badge_type   TEXT NOT NULL,
    message      TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 7. Helpdesk ──────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS helpdesk_tickets (
    id                BIGSERIAL PRIMARY KEY,
    title             TEXT NOT NULL,
    category          TEXT NOT NULL,
    status            TEXT NOT NULL DEFAULT 'Open' CHECK(status IN ('Open', 'InProgress', 'Resolved', 'Closed')),
    sla_deadline      TIMESTAMPTZ NOT NULL,
    is_anonymous      INTEGER NOT NULL DEFAULT 0,
    encrypted_payload TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS helpdesk_threads (
    id                BIGSERIAL PRIMARY KEY,
    ticket_id         BIGINT NOT NULL REFERENCES helpdesk_tickets(id) ON DELETE CASCADE,
    sender_id         BIGINT,
    message_encrypted TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── 8. Team Collaboration ────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS channels (
    id            BIGSERIAL PRIMARY KEY,
    name          TEXT NOT NULL,
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS channel_messages (
    id                BIGSERIAL PRIMARY KEY,
    channel_id        BIGINT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    sender_id         BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    message_sanitized TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS broadcasts (
    id         BIGSERIAL PRIMARY KEY,
    sender_id  BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    content    TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS broadcast_reads (
    broadcast_id BIGINT NOT NULL REFERENCES broadcasts(id) ON DELETE CASCADE,
    employee_id  BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    read_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (broadcast_id, employee_id)
);

COMMIT;
