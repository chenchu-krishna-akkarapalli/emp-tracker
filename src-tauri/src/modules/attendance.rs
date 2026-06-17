//! Module `attendance` — Anti-Tamper Time & Attendance.
//! Implements PLAYBOOK_TIME_ATTENDANCE Task 2 (monotonic time verification)
//! and Task 3 (signed offline punch queue + hub batch sync).
//! Task 1 (Haversine geofencing) is explicitly deferred to the mobile phase:
//! desktop punches carry no coordinates yet, so `BYPASS_GEOFENCE` stays reserved.
//! Pipeline per the routing card: TSX punch terminal → IPC firewall gates →
//! Rust monotonic verifier → signed append-only punch queue → Docker hub sync.

use crate::auth::{enforce_attendance, AttendanceClearance, SessionState};
use crate::middleware::{aegis, FieldKind, RequestCtx};
use crate::storage::{audit_append, sha256_hex, Db};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant, SystemTime};
use tauri::State;
use ts_rs::TS;

/// Playbook Task 2: divergence between monotonic-derived time and the OS wall
/// clock beyond this threshold is treated as a time-manipulation attempt.
const MAX_CLOCK_VARIANCE: Duration = Duration::from_secs(60);

/// G2-style envelope cap for a single hub sync batch.
const SYNC_BATCH_LIMIT: i64 = 256;

/// Base URL of the sync hub. Honors `EMPLOYEE_TRACKER_HUB_URL`; otherwise defaults
/// per platform. Android emulators reach the host machine's loopback only via
/// `10.0.2.2` — `localhost`/`127.0.0.1` resolve to the device itself and time out,
/// which is what made mobile sync + login appear to hang.
pub fn hub_base_url() -> String {
    if let Ok(url) = std::env::var("EMPLOYEE_TRACKER_HUB_URL") {
        return url;
    }
    #[cfg(target_os = "android")]
    {
        "http://10.0.2.2:8088".to_string()
    }
    #[cfg(not(target_os = "android"))]
    {
        "http://localhost:8088".to_string()
    }
}

// ── monotonic tamper gate (playbook Task 2) ──────────────────────────────────

/// Captured once in `lib.rs` setup and managed as Tauri state. The wall clock
/// is sampled exactly once per launch; from then on punch time flows only
/// through the monotonic counter, which the OS clock UI cannot rewind.
pub struct BootClock {
    boot_wall: SystemTime,
    boot_instant: Instant,
}

impl BootClock {
    pub fn capture() -> Self {
        Self {
            boot_wall: SystemTime::now(),
            boot_instant: Instant::now(),
        }
    }

    /// Expected "now" = boot wall-clock anchor + elapsed monotonic uptime.
    pub fn expected_now(&self) -> SystemTime {
        self.boot_wall + self.boot_instant.elapsed()
    }

    /// Authoritative epoch-ms for the 1 Hz clock tick. Derived from the monotonic
    /// anchor — the OS clock UI cannot rewind it mid-session, so UI shift timers
    /// driven by this value resist time-manipulation (PLAYBOOK_TIME_ATTENDANCE Task 2).
    pub fn expected_unix_ms(&self) -> i64 {
        self.expected_now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Payload for the `clock-tick` Tauri event (emitted once per second). Not an IPC
/// return value, so it is a plain `Serialize` (no ts-rs export needed).
#[derive(Clone, Serialize)]
pub struct ClockTickDto {
    pub server_unix_ms: i64,
}

/// Spawns the authoritative 1 Hz clock-tick emitter. Called once from `lib.rs`
/// setup. Each tick carries the monotonic-derived epoch-ms; the webview's
/// `useAuthoritativeTimer` hook subtracts the check-in time to render elapsed
/// shift duration without ever reading the client wall clock.
pub fn spawn_clock_tick(app: tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        loop {
            ticker.tick().await;
            let ms = app.state::<BootClock>().expected_unix_ms();
            // A failed emit just means no window is listening yet — keep ticking.
            let _ = app.emit("clock-tick", ClockTickDto { server_unix_ms: ms });
        }
    });
}

// ── cross-surface sync relays (desktop/mobile) ───────────────────────────────

/// AttendanceClearance::ADJUST_TIMELOGS bit (mirrors auth.rs) — managers also relay
/// the org-wide monitor firehose.
const ADJUST_TIMELOGS_BITS: u32 = 0b0100;

/// Holds the running relay tasks (own events + optional manager firehose) so they
/// can all be aborted on logout/re-login.
#[derive(Default)]
pub struct AttendanceSyncHandle(pub std::sync::Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>);

/// (Re)start this session's relays, aborting any prior tasks. Always relays the
/// employee's own `attendance_sync`; managers (ADJUST_TIMELOGS) additionally relay
/// the org-wide monitor firehose so their Live Monitor updates the instant any
/// teammate punches on any surface (mobile → desktop).
pub fn restart_sync_listeners(
    app: &tauri::AppHandle,
    handle: &AttendanceSyncHandle,
    employee_id: i64,
    workstation: String,
    is_manager: bool,
) {
    let mut guard = handle.0.lock().unwrap_or_else(|p| p.into_inner());
    for t in guard.drain(..) {
        t.abort();
    }
    // Own-events stream carries attendance_sync + leave_sync + notifications_read_all;
    // `None` makes the relay derive the Tauri event name from each frame's kind.
    guard.push(spawn_sse_relay(
        app.clone(),
        format!("/api/v1/attendance/stream?employee_id={employee_id}"),
        None,
        workstation.clone(),
    ));
    if is_manager {
        guard.push(spawn_sse_relay(
            app.clone(),
            format!("/api/v1/attendance/monitor/stream?employee_id={employee_id}"),
            Some("attendance-monitor-sync"),
            workstation,
        ));
    }
}

/// Abort all relays (called on logout).
pub fn stop_sync_listeners(handle: &AttendanceSyncHandle) {
    let mut guard = handle.0.lock().unwrap_or_else(|p| p.into_inner());
    for t in guard.drain(..) {
        t.abort();
    }
}

/// Background relay: subscribes to a hub SSE `path` over reqwest and re-emits each
/// event's `payload` into the webview. If `event_name` is `Some`, every frame is
/// emitted under that fixed Tauri event; if `None`, the event name is derived from
/// each frame's SSE kind (`leave_sync` → `leave-sync`). The webview can't open the
/// hub stream itself (CSP + no hub URL), so the Rust core bridges it.
fn spawn_sse_relay(
    app: tauri::AppHandle,
    path: String,
    event_name: Option<&'static str>,
    workstation: String,
) -> tauri::async_runtime::JoinHandle<()> {
    use tauri::Emitter;
    tauri::async_runtime::spawn(async move {
        let url = format!("{}{}", hub_base_url().trim_end_matches('/'), path);
        let client = reqwest::Client::new();
        loop {
            if let Ok(resp) = client
                .get(&url)
                .header("x-workstation-id", &workstation)
                .send()
                .await
            {
                if resp.status().is_success() {
                    let mut resp = resp;
                    let mut buf = String::new();
                    // SSE frames are separated by a blank line ("\n\n").
                    while let Ok(Some(bytes)) = resp.chunk().await {
                        buf.push_str(&String::from_utf8_lossy(&bytes));
                        while let Some(idx) = buf.find("\n\n") {
                            let frame: String = buf.drain(..idx + 2).collect();
                            if let Some(payload) = parse_sse_payload(&frame) {
                                let name = match event_name {
                                    Some(n) => n.to_string(),
                                    None => parse_sse_kind(&frame)
                                        .map(|k| k.replace('_', "-"))
                                        .unwrap_or_default(),
                                };
                                if !name.is_empty() {
                                    let _ = app.emit(name.as_str(), payload);
                                }
                            }
                        }
                    }
                }
            }
            // stream closed or unreachable — back off, then reconnect.
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    })
}

/// Read the SSE frame's `event:` kind line (e.g. "leave_sync").
fn parse_sse_kind(frame: &str) -> Option<String> {
    frame
        .lines()
        .find_map(|l| l.strip_prefix("event:"))
        .map(|s| s.trim().to_string())
}

/// Pull the inner `payload` object out of an SSE frame's `data:` line.
fn parse_sse_payload(frame: &str) -> Option<serde_json::Value> {
    let data_line = frame.lines().find_map(|l| l.strip_prefix("data:"))?;
    let val: serde_json::Value = serde_json::from_str(data_line.trim()).ok()?;
    val.get("payload").cloned()
}

/// Pure variance check, factored out of `punch` so unit tests need no Tauri
/// state and no real clock manipulation.
pub fn check_clock_variance(expected: SystemTime, actual: SystemTime) -> Result<(), String> {
    let variance = match expected.duration_since(actual) {
        Ok(ahead) => ahead,
        Err(behind) => behind.duration(),
    };
    if variance > MAX_CLOCK_VARIANCE {
        return Err("Blocked (tamper): system clock diverges from monotonic time".to_string());
    }
    Ok(())
}

// ── DTOs (ts-rs exported to src/types/) ──────────────────────────────────────

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct PunchResultDto {
    pub accepted: bool,
    pub event_type: String,
    pub occurred_at: String,
    pub verified_offline: bool,
    pub queued: u32,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct AttendanceStateDto {
    pub last_event_type: Option<String>,
    pub last_occurred_at: Option<String>,
    pub queued: u32,
    pub synced_total: u32,
    // Authoritative-state additions (Bug button-dynamic / attendence-flow): the
    // active-punch device telemetry drives the cross-device badge; chain_verified
    // backs the "Ledger Verified" shield. Populated from the hub; defaulted offline.
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub device_os: Option<String>,
    #[serde(default)]
    pub device_specs: Option<String>,
    #[serde(default)]
    pub ip_address: Option<String>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub chain_verified: bool,
}

/// One team member's live row in the HR Live Monitor. Deserialized from the hub
/// response on desktop; the field names mirror the hub `MonitorMemberDto`.
/// `last_lat`/`last_lon` are PII and deferred to the geofence phase (always null).
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct MonitorMemberDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub status: String,
    pub check_in_unix_ms: Option<i64>,
    pub last_punch_unix_ms: Option<i64>,
    pub punch_in_unix_ms: Option<i64>,
    pub punch_out_unix_ms: Option<i64>,
    pub shift_name: Option<String>,
    pub ideal_minutes: Option<i64>,
    pub device_type: Option<String>,
    pub device_os: Option<String>,
    pub device_specs: Option<String>,
    pub ip_address: Option<String>,
    pub last_lat: Option<f64>,
    pub last_lon: Option<f64>,
    pub chain_verified: bool,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct SyncReportDto {
    pub uploaded: u32,
    pub remaining: u32,
    pub hub: String,
}

/// Wire shape of one queued punch inside the hub sync envelope (not IPC-facing).
#[derive(Serialize)]
struct PunchEventWire {
    employee_id: i64,
    event_type: String,
    occurred_at: String,
    verified_offline: bool,
    device_sig: String,
    // Smart attendance device telemetry (collected natively in the core).
    device_fp: Option<String>,
    device_os: Option<String>,
    device_specs: Option<String>,
    ip_address: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    device_type: Option<String>,
}

/// Device class for this build — "Mobile" on Android, "Desktop" otherwise. Drives
/// the cross-device "Active Punch-In: …" badge.
fn device_type() -> &'static str {
    #[cfg(target_os = "android")]
    {
        "Mobile"
    }
    #[cfg(not(target_os = "android"))]
    {
        "Desktop"
    }
}

/// Native device telemetry for the smart punch (Bug attendance-smart). Collected in
/// the Rust core — never from JS — so the webview cannot spoof it. The fingerprint
/// binds OS + specs to the vault-derived workstation tag.
fn collect_device(workstation: &str) -> (String, String, String) {
    let os = format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH);
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let specs = format!("{cores}-Core");
    let fp = sha256_hex(&format!("{os}|{specs}|{workstation}"));
    (fp, os, specs)
}

// ── queue helpers (Connection-level, unit-testable without Tauri state) ──────

fn last_event_type(conn: &Connection, employee_id: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT event_type FROM punch_queue WHERE employee_id = ?1 ORDER BY id DESC LIMIT 1",
        rusqlite::params![employee_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("storage error: {e}"))
}

/// Sequence rule: first punch must be "in"; afterwards events strictly
/// alternate — offline cycles preserve sequence (playbook Task 3 verification).
fn check_sequence(last: Option<&str>, requested: &str) -> Result<(), String> {
    match (last, requested) {
        (None, "in") => Ok(()),
        (None, _) => Err("Blocked (sequence): first punch must be 'in'".to_string()),
        (Some(prev), req) if prev == req => Err(format!(
            "Blocked (sequence): cannot punch '{req}' twice in a row"
        )),
        _ => Ok(()),
    }
}

#[allow(clippy::too_many_arguments)]
fn insert_punch(
    conn: &Connection,
    employee_id: i64,
    event_type: &str,
    occurred_at: &str,
    device_sig: &str,
    device_fp: &str,
    device_os: &str,
    device_specs: &str,
    device_type: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO punch_queue \
         (employee_id, event_type, occurred_at, device_sig, created_at, synced_at, \
          device_fp, device_os, device_specs, device_type)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            employee_id,
            event_type,
            occurred_at,
            device_sig,
            chrono::Utc::now().to_rfc3339(),
            device_fp,
            device_os,
            device_specs,
            device_type
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;
    Ok(())
}

fn queued_count(conn: &Connection, employee_id: i64) -> Result<u32, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM punch_queue WHERE employee_id = ?1 AND synced_at IS NULL",
        rusqlite::params![employee_id],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n as u32)
    .map_err(|e| format!("storage error: {e}"))
}

fn synced_count(conn: &Connection, employee_id: i64) -> Result<u32, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM punch_queue WHERE employee_id = ?1 AND synced_at IS NOT NULL",
        rusqlite::params![employee_id],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n as u32)
    .map_err(|e| format!("storage error: {e}"))
}

fn mark_synced(conn: &Connection, ids: &[i64], synced_at: &str) -> Result<(), String> {
    for id in ids {
        conn.execute(
            "UPDATE punch_queue SET synced_at = ?1 WHERE id = ?2",
            rusqlite::params![synced_at, id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }
    Ok(())
}

// ── commands ─────────────────────────────────────────────────────────────────

/// Clock-in/out. Geofence gate intentionally absent here — deferred to the
/// mobile phase per the routing decision; the monotonic verifier is the
/// desktop tamper boundary.
#[tauri::command]
pub fn punch(
    event_type: String,
    db: State<Db>,
    session: State<SessionState>,
    clock: State<BootClock>,
) -> Result<PunchResultDto, String> {
    let actor = enforce_attendance(&session, AttendanceClearance::CAN_PUNCH)?; // G5
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS pipeline (G1..G6) — strict allowlist on the event type.
    let mut ctx = RequestCtx::new("punch")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field(
            "event_type",
            event_type,
            8,
            FieldKind::Choice(&["in", "out"]),
        );
    aegis().inspect(&mut ctx)?;
    let event_type = ctx.take("event_type");

    // Playbook Task 2 — never trust the OS wall clock. occurred_at comes from
    // the monotonic-derived expected time, and any >60s divergence is logged
    // as tampering before the punch is refused.
    let expected_now = clock.expected_now();
    if let Err(block) = check_clock_variance(expected_now, SystemTime::now()) {
        audit_append(
            &conn,
            Some(actor.employee_id),
            "attendance",
            "tamper.clock_block",
            None,
            None,
        )?; // G7
        return Err(block);
    }
    let occurred_at = chrono::DateTime::<chrono::Utc>::from(expected_now).to_rfc3339();

    let last = last_event_type(&conn, actor.employee_id)?;
    check_sequence(last.as_deref(), &event_type)?;

    // Device-bound signature: the workstation tag is derived from the vault key
    // (sha256, truncated) — the key itself never reaches this module.
    let device_sig = sha256_hex(&format!(
        "{}|{}|{}|{}",
        actor.employee_id,
        event_type,
        occurred_at,
        db.workstation_tag()
    ));
    // Native device telemetry (collected in-core, not from JS) for binding + monitor.
    let (device_fp, device_os, device_specs) = collect_device(&db.workstation_tag());
    insert_punch(
        &conn,
        actor.employee_id,
        &event_type,
        &occurred_at,
        &device_sig,
        &device_fp,
        &device_os,
        &device_specs,
        device_type(),
    )?;
    let queued = queued_count(&conn, actor.employee_id)?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "attendance",
        "attendance.punch",
        None,
        Some(&device_sig),
    )?; // G7

    Ok(PunchResultDto {
        accepted: true,
        event_type,
        occurred_at,
        verified_offline: true,
        queued,
    })
}

/// Hub `/attendance/state` response shape (subset we consume).
#[derive(Deserialize)]
struct HubState {
    status: String,
    occurred_at: Option<String>,
    device_type: Option<String>,
    device_os: Option<String>,
    device_specs: Option<String>,
    ip_address: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    chain_verified: bool,
}

/// Authoritative attendance state. Per Bug button-dynamic, the button never trusts a
/// local guess: this queries the HUB (source of record across all devices) so a punch
/// on any surface is reflected here. Falls back to the local queue only when the hub
/// is unreachable (offline-first), where queued punches still drive the button.
#[tauri::command]
pub async fn get_attendance_state(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<AttendanceStateDto, String> {
    let actor = enforce_attendance(&session, AttendanceClearance::CAN_PUNCH)?; // G5
    let workstation = db.workstation_tag();

    // Local queue counts + last punch (queued/synced badges + offline fallback). The
    // rusqlite guard is dropped before the HTTP await (Connection is !Send).
    let (queued, synced, local_last) = {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
        let mut ctx = RequestCtx::new("get_attendance_state")
            .with_db(&conn)
            .with_session(actor.clone())
            .with_workstation(workstation.clone());
        aegis().inspect(&mut ctx)?;
        let last: Option<(String, String)> = conn
            .query_row(
                "SELECT event_type, occurred_at FROM punch_queue \
                 WHERE employee_id = ?1 ORDER BY id DESC LIMIT 1",
                rusqlite::params![actor.employee_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("storage error: {e}"))?;
        (
            queued_count(&conn, actor.employee_id)?,
            synced_count(&conn, actor.employee_id)?,
            last,
        )
    };

    // Authoritative state from the hub.
    let url = format!(
        "{}/api/v1/attendance/state?employee_id={}",
        hub_base_url().trim_end_matches('/'),
        actor.employee_id
    );
    if let Ok(resp) = reqwest::Client::new()
        .get(&url)
        .header("x-workstation-id", &workstation)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(hs) = resp.json::<HubState>().await {
                return Ok(AttendanceStateDto {
                    last_event_type: (hs.status != "never").then_some(hs.status),
                    last_occurred_at: hs.occurred_at,
                    queued,
                    synced_total: synced,
                    device_type: hs.device_type,
                    device_os: hs.device_os,
                    device_specs: hs.device_specs,
                    ip_address: hs.ip_address,
                    latitude: hs.latitude,
                    longitude: hs.longitude,
                    chain_verified: hs.chain_verified,
                });
            }
        }
    }

    // Offline fallback — local queue's last punch keeps the button working.
    Ok(AttendanceStateDto {
        last_event_type: local_last.as_ref().map(|(t, _)| t.clone()),
        last_occurred_at: local_last.map(|(_, at)| at),
        queued,
        synced_total: synced,
        device_type: None,
        device_os: None,
        device_specs: None,
        ip_address: None,
        latitude: None,
        longitude: None,
        chain_verified: false,
    })
}

/// Batch-push queued punches to the Docker hub. On any failure the rows stay
/// untouched and re-sync on the next call — offline cycles lose nothing.
/// NOTE async + State: rusqlite::Connection is not Send, so every DB read is
/// copied out and the guard dropped BEFORE the HTTP await; we re-lock after.
#[tauri::command]
pub async fn sync_punch_queue(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<SyncReportDto, String> {
    let actor = enforce_attendance(&session, AttendanceClearance::CAN_PUNCH)?; // G5

    // AEGIS pipeline (G1..G6) runs before dropping connection to await HTTP
    {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
        let mut ctx = RequestCtx::new("sync_punch_queue")
            .with_db(&conn)
            .with_session(actor.clone())
            .with_workstation(db.workstation_tag());
        aegis().inspect(&mut ctx)?;
    }

    let hub = hub_base_url();

    let (ids, events, workstation_tag) = {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, employee_id, event_type, occurred_at, device_sig, \
                        device_fp, device_os, device_specs, ip_address, latitude, longitude, device_type \
                 FROM punch_queue \
                 WHERE employee_id = ?1 AND synced_at IS NULL ORDER BY id ASC LIMIT ?2",
            )
            .map_err(|e| format!("storage error: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![actor.employee_id, SYNC_BATCH_LIMIT], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    PunchEventWire {
                        employee_id: r.get(1)?,
                        event_type: r.get(2)?,
                        occurred_at: r.get(3)?,
                        verified_offline: true,
                        device_sig: r.get(4)?,
                        device_fp: r.get(5)?,
                        device_os: r.get(6)?,
                        device_specs: r.get(7)?,
                        ip_address: r.get(8)?,
                        latitude: r.get(9)?,
                        longitude: r.get(10)?,
                        device_type: r.get(11)?,
                    },
                ))
            })
            .map_err(|e| format!("storage error: {e}"))?;

        let mut ids: Vec<i64> = Vec::new();
        let mut events: Vec<PunchEventWire> = Vec::new();
        for row in rows {
            let (id, event) = row.map_err(|e| format!("storage error: {e}"))?;
            ids.push(id);
            events.push(event);
        }
        (ids, events, db.workstation_tag())
    }; // guard (and stmt) dropped here — nothing !Send crosses the await below

    if events.is_empty() {
        return Ok(SyncReportDto {
            uploaded: 0,
            remaining: 0,
            hub,
        });
    }

    let response = reqwest::Client::new()
        .post(format!("{hub}/api/v1/sync/punch"))
        .header("x-workstation-id", workstation_tag)
        .json(&serde_json::json!({ "events": events }))
        .send()
        .await
        .map_err(|e| format!("Sync failed: {e} — punches remain queued"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Sync failed: HTTP {} — punches remain queued",
            response.status()
        ));
    }

    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    mark_synced(&conn, &ids, &chrono::Utc::now().to_rfc3339())?;
    let remaining = queued_count(&conn, actor.employee_id)?;
    audit_append(
        &conn,
        Some(actor.employee_id),
        "attendance",
        "attendance.sync",
        None,
        None,
    )?; // G7

    Ok(SyncReportDto {
        uploaded: ids.len() as u32,
        remaining,
        hub,
    })
}

/// HR Live Monitor (desktop): proxies the department roster from the hub — the
/// source of record — so cross-surface punches are reflected. Gated locally by
/// AttendanceClearance::ADJUST_TIMELOGS (the hub re-validates against its own
/// stored mask). The webview can't reach the hub directly (CSP), so the core fetches.
#[tauri::command]
pub async fn get_attendance_monitor(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<Vec<MonitorMemberDto>, String> {
    let actor = enforce_attendance(&session, AttendanceClearance::ADJUST_TIMELOGS)?; // G5
    let workstation = db.workstation_tag();

    let hub = hub_base_url();
    let url = format!(
        "{}/api/v1/attendance/monitor?employee_id={}",
        hub.trim_end_matches('/'),
        actor.employee_id
    );

    let response = reqwest::Client::new()
        .get(&url)
        .header("x-workstation-id", workstation)
        .send()
        .await
        .map_err(|e| format!("Monitor fetch failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Monitor fetch failed: HTTP {}", response.status()));
    }
    response
        .json::<Vec<MonitorMemberDto>>()
        .await
        .map_err(|e| format!("Monitor parse failed: {e}"))
}

/// Ledger integrity result for the "Verified Chain" / "Audit Chain Tampered" badge.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct LedgerVerifyDto {
    pub verified: bool,
    pub punches_checked: i64,
    pub broken_at: Option<String>,
}

/// Walk this employee's punch hash-chain on the hub (source of record) and report
/// whether it is mathematically intact (Bug button-dynamic §6 / attendence-flow §5).
#[tauri::command]
pub async fn verify_ledger_integrity(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<LedgerVerifyDto, String> {
    let actor = enforce_attendance(&session, AttendanceClearance::CAN_PUNCH)?; // G5
    let url = format!(
        "{}/api/v1/attendance/verify?employee_id={}",
        hub_base_url().trim_end_matches('/'),
        actor.employee_id
    );
    let response = reqwest::Client::new()
        .get(&url)
        .header("x-workstation-id", db.workstation_tag())
        .send()
        .await
        .map_err(|e| format!("Verify failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Verify failed: HTTP {}", response.status()));
    }
    response
        .json::<LedgerVerifyDto>()
        .await
        .map_err(|e| format!("Verify parse failed: {e}"))
}

// ── unit tests (no network, no hub, no Tauri runtime) ────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory db");
        crate::storage::migrate(&conn).expect("schema migration");
        conn
    }

    #[test]
    fn sequence_blocks_double_in() {
        let conn = test_conn();
        insert_punch(&conn, 1, "in", "2026-06-11T09:00:00+00:00", "sig-1", "fp", "linux", "1-Core", "Desktop").unwrap();
        let last = last_event_type(&conn, 1).unwrap();
        let err = check_sequence(last.as_deref(), "in").unwrap_err();
        assert!(err.starts_with("Blocked (sequence):"), "got: {err}");
    }

    #[test]
    fn sequence_requires_in_first_then_alternates() {
        let err = check_sequence(None, "out").unwrap_err();
        assert!(err.starts_with("Blocked (sequence):"), "got: {err}");
        assert!(check_sequence(None, "in").is_ok());
        assert!(check_sequence(Some("in"), "out").is_ok());
        assert!(check_sequence(Some("out"), "in").is_ok());
        assert!(check_sequence(Some("out"), "out").is_err());
    }

    #[test]
    fn queue_insert_then_mark_synced_flow() {
        let conn = test_conn();
        insert_punch(&conn, 1, "in", "2026-06-11T09:00:00+00:00", "sig-1", "fp", "linux", "1-Core", "Desktop").unwrap();
        insert_punch(&conn, 1, "out", "2026-06-11T17:00:00+00:00", "sig-2", "fp", "linux", "1-Core", "Desktop").unwrap();
        assert_eq!(queued_count(&conn, 1).unwrap(), 2);
        assert_eq!(synced_count(&conn, 1).unwrap(), 0);

        let mut stmt = conn
            .prepare(
                "SELECT id FROM punch_queue
                 WHERE employee_id = ?1 AND synced_at IS NULL ORDER BY id ASC",
            )
            .unwrap();
        let ids: Vec<i64> = stmt
            .query_map(rusqlite::params![1], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(ids.len(), 2);

        mark_synced(&conn, &ids, "2026-06-11T17:05:00+00:00").unwrap();
        assert_eq!(queued_count(&conn, 1).unwrap(), 0);
        assert_eq!(synced_count(&conn, 1).unwrap(), 2);
    }

    #[test]
    fn clock_variance_blocks_beyond_60s_both_directions() {
        let now = SystemTime::now();
        // wall clock pushed forward past the monotonic expectation
        assert!(check_clock_variance(now, now + Duration::from_secs(120)).is_err());
        // wall clock rolled backwards
        assert!(check_clock_variance(now + Duration::from_secs(120), now).is_err());
        // inside the tolerance window
        assert!(check_clock_variance(now, now + Duration::from_secs(30)).is_ok());
        assert!(check_clock_variance(now, now + Duration::from_secs(60)).is_ok());
        let err = check_clock_variance(now, now + Duration::from_secs(61)).unwrap_err();
        assert_eq!(
            err,
            "Blocked (tamper): system clock diverges from monotonic time"
        );
    }

    #[test]
    fn migration_upgrades_pre_versioning_dev_db() {
        // Emulate the existing dev DB: v1 tables already on disk, user_version 0.
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE employees (
                id                   TEXT PRIMARY KEY,
                employee_code        TEXT NOT NULL UNIQUE,
                full_name            TEXT NOT NULL,
                email                TEXT NOT NULL UNIQUE,
                department           TEXT,
                designation          TEXT,
                phone                TEXT,
                personal_address_enc TEXT,
                bank_token_enc       TEXT,
                clearance_mask       INTEGER NOT NULL DEFAULT 1,
                status               TEXT NOT NULL DEFAULT 'active',
                updated_at           TEXT NOT NULL
            );",
        )
        .unwrap();

        crate::storage::migrate(&conn).expect("upgrade from v0 dev shape");
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 18);

        // attendance_mask exists with DEFAULT 1 (CAN_PUNCH) — seeds need no change
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, updated_at)
             VALUES (1, 'EMP-0002', 'Test', 't@x.local', '2026-01-01T00:00:00+00:00')",
            [],
        )
        .unwrap();
        let mask: i64 = conn
            .query_row(
                "SELECT attendance_mask FROM employees WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(mask, 1);

        // punch_queue exists and enforces the event_type CHECK constraint
        insert_punch(&conn, 1, "in", "2026-06-11T09:00:00+00:00", "sig", "fp", "linux", "1-Core", "Desktop").unwrap();
        assert!(insert_punch(&conn, 1, "lunch", "2026-06-11T12:00:00+00:00", "sig", "fp", "linux", "1-Core", "Desktop").is_err());

        // re-running the migration is a no-op (idempotent under user_version guard)
        crate::storage::migrate(&conn).expect("idempotent re-run");
    }
}
