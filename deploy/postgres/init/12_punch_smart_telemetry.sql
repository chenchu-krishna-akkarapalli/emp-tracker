-- employee-tracker hub — smart attendance: device telemetry + hash-chained punches
-- (PLAYBOOK_TIME_ATTENDANCE / Bug attendance-smart). Additive columns on the
-- append-only punch ledger. Idempotent — safe to re-run / apply to live volumes.
--
--   device_fp     SHA-256 device fingerprint (os|specs|ip|workstation), set natively
--   device_os     e.g. "Windows 11", "Android 13"
--   device_specs  e.g. "16-Core · 32GB RAM"
--   ip_address    source IP at punch time
--   latitude/longitude  check-in coordinates (PII — monitor exposure gated by clearance)
--   chain_hash    per-employee punch hash chain: SHA256(prev || emp || ts || event || fp)

ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS device_fp    TEXT;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS device_os    TEXT;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS device_specs TEXT;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS ip_address   TEXT;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS latitude     DOUBLE PRECISION;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS longitude    DOUBLE PRECISION;
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS chain_hash   TEXT;
-- device_type: "Web" | "Desktop" | "Mobile" — drives the cross-device active badge.
ALTER TABLE punch_events ADD COLUMN IF NOT EXISTS device_type  TEXT;
