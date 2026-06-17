-- Migration 07: Intelligence Module (Analytics & AI Resource Monitoring)

-- ① AI budget, quota, and HUD configurations on employees table
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_budget_limit NUMERIC(12,2) NOT NULL DEFAULT 50.00;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_model_tier TEXT NOT NULL DEFAULT 'standard';
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_float_enabled INTEGER NOT NULL DEFAULT 1;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_float_opacity NUMERIC(3,2) NOT NULL DEFAULT 0.85;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_tray_enabled INTEGER NOT NULL DEFAULT 1;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_hover_details INTEGER NOT NULL DEFAULT 1;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_alert_threshold NUMERIC(12,2) NOT NULL DEFAULT 5.00;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS ai_sound_enabled INTEGER NOT NULL DEFAULT 1;

-- ② Analytics derived snapshots table
CREATE TABLE IF NOT EXISTS metric_snapshots (
    id              BIGSERIAL PRIMARY KEY,
    metric_key      TEXT NOT NULL,
    period_stamp    TEXT NOT NULL,
    dimension_hash  TEXT NOT NULL,
    value           NUMERIC(18,4) NOT NULL,
    dimensions_json JSONB NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_metric_snapshots_key_period ON metric_snapshots(metric_key, period_stamp);

-- ③ AI usage telemetry facts
CREATE TABLE IF NOT EXISTS ai_usage_telemetry (
    id           BIGSERIAL PRIMARY KEY,
    employee_id  BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    model_name   TEXT NOT NULL,
    token_input  BIGINT NOT NULL,
    token_output BIGINT NOT NULL,
    cost         NUMERIC(14,6) NOT NULL,
    context      TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ④ AI active session windows (5-hour limits)
CREATE TABLE IF NOT EXISTS ai_session_windows (
    id              BIGSERIAL PRIMARY KEY,
    employee_id     BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    session_start   TIMESTAMPTZ NOT NULL,
    session_end     TIMESTAMPTZ NOT NULL,
    budget_consumed NUMERIC(12,4) NOT NULL DEFAULT 0.0,
    is_active       INTEGER NOT NULL DEFAULT 1
);
