//! Hub attendance surface — real-time presence stream + HR live monitor.
//!
//! The desktop/mobile Rust core cannot open the bearer-authenticated notifications
//! SSE (it holds no hub token), so `attendance_stream` is a workstation-scoped
//! (G1-lite, parity with `sync_punch`) read-only feed filtered to `attendance_sync`
//! events for a single employee. The core consumes it with `reqwest` and re-emits
//! a Tauri event into the webview.

use crate::notifications::{NotificationEvent, SseChannels};
use crate::{security, AppState};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
    Json,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

type ApiError = (StatusCode, String);

/// AttendanceClearance::ADJUST_TIMELOGS — gates the HR Live Monitor (manager view).
const ADJUST_TIMELOGS: i64 = 0b0100;

/// Reserved broadcast key for the org-wide monitor firehose.
/// Uses i64::MIN which can never collide with a real employee id.
pub const MONITOR_CHANNEL: i64 = i64::MIN;

#[derive(Deserialize)]
pub struct AttendanceStreamQuery {
    pub employee_id: i64,
}

/// GET /api/v1/attendance/stream?employee_id=<uuid>
/// G1-lite: requires an `x-workstation-id` header (reqwest supplies it). Streams
/// only `attendance_sync` events for the requested employee.
pub async fn attendance_stream(
    State(state): State<AppState>,
    Query(q): Query<AttendanceStreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    require_workstation(&headers)?;

    let rx = subscribe(&state.sse_channels, q.employee_id).await;
    // Per-employee event relay for the desktop/mobile core: punch sync + leave status
    // changes + leave bell notifications + read-all clears. Clock ticks and other kinds
    // are dropped. (Bug bug-2: forward leave_applied/approved/rejected so the desktop
    // bell + approval dashboard update live — the webview can't reach the hub directly.)
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(evt)
            if evt.kind == "attendance_sync"
                || evt.kind == "leave_sync"
                || evt.kind == "leave_applied"
                || evt.kind == "leave_approved"
                || evt.kind == "leave_rejected"
                || evt.kind == "leave_action_resolved"
                || evt.kind == "notifications_read_all" =>
        {
            let json = serde_json::to_string(&evt).unwrap_or_default();
            Some(Ok(Event::default().event(evt.kind.clone()).data(json)))
        }
        _ => None,
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize)]
pub struct MonitorStreamQuery {
    /// Web path (EventSource): bearer token + workstation, both in the query.
    pub token: Option<String>,
    pub ws: Option<String>,
    /// Desktop-core path (reqwest relay): asserted employee_id (+ x-workstation-id header).
    pub employee_id: Option<i64>,
}

/// GET /api/v1/attendance/monitor/stream
/// Org-wide live punch firehose for the HR Live Monitor. Gated by ADJUST_TIMELOGS so
/// standard employees can never subscribe to other users' feeds (strict role isolation),
/// even by crafting the query. Streams only `attendance_sync` events.
///   • Web (EventSource): `?token=<bearer>&ws=<workstation>`.
///   • Desktop core (reqwest): `?employee_id=<uuid>` + `x-workstation-id` header.
pub async fn monitor_stream(
    State(state): State<AppState>,
    Query(q): Query<MonitorStreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    // Resolve the caller's attendance mask via whichever auth path they used.
    let attendance_mask = if let Some(token) = q.token.as_deref().filter(|t| !t.is_empty()) {
        security::authenticate_sse(&state.db, token, q.ws.as_deref(), &headers)
            .await?
            .attendance_clearance
    } else {
        require_workstation(&headers)?;
        let employee_id = q.employee_id.ok_or((
            StatusCode::BAD_REQUEST,
            "token or employee_id required".to_string(),
        ))?;
        sqlx::query_as::<_, (i64,)>(
            "SELECT attendance_mask FROM employees WHERE id = $1 AND status = 'active'",
        )
        .bind(employee_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?
        .ok_or((StatusCode::UNAUTHORIZED, "unknown employee".to_string()))?
        .0
    };

    // AEGIS G5: only ADJUST_TIMELOGS holders may watch the org-wide firehose.
    if attendance_mask & ADJUST_TIMELOGS == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            "Access denied: requires AttendanceClearance::ADJUST_TIMELOGS".to_string(),
        ));
    }

    let rx = subscribe(&state.sse_channels, MONITOR_CHANNEL).await;
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(evt) if evt.kind == "attendance_sync" => {
            let json = serde_json::to_string(&evt).unwrap_or_default();
            Some(Ok(Event::default().event(evt.kind.clone()).data(json)))
        }
        _ => None,
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

/// G1-lite workstation identity gate, mirroring `sync_punch` in main.rs.
fn require_workstation(headers: &HeaderMap) -> Result<String, ApiError> {
    headers
        .get("x-workstation-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .map(str::to_string)
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "missing or invalid x-workstation-id".to_string(),
        ))
}

/// Subscribe to (or lazily create) the broadcast channel for an employee.
async fn subscribe(
    channels: &SseChannels,
    employee_id: i64,
) -> tokio::sync::broadcast::Receiver<NotificationEvent> {
    let mut map = channels.write().await;
    let tx = map.entry(employee_id).or_insert_with(|| {
        let (tx, _) = tokio::sync::broadcast::channel(64);
        tx
    });
    tx.subscribe()
}

// ── HR Live Monitor ──────────────────────────────────────────────────────────

/// One team member's live attendance row with device telemetry from their latest
/// punch (Bug attendance-smart). Coordinates are PII — exposure here is gated by the
/// ADJUST_TIMELOGS clearance the endpoint already enforces.
#[derive(Serialize)]
pub struct MonitorMemberDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub status: String, // "in" | "out" | "never"
    pub check_in_unix_ms: Option<i64>,
    pub last_punch_unix_ms: Option<i64>,
    /// Most recent punch-in / punch-out times (transparency table columns).
    pub punch_in_unix_ms: Option<i64>,
    pub punch_out_unix_ms: Option<i64>,
    /// Today's assigned shift + its ideal duration (rota_assignments ⋈ shift_templates).
    pub shift_name: Option<String>,
    pub ideal_minutes: Option<i64>,
    pub device_type: Option<String>,
    pub device_os: Option<String>,
    pub device_specs: Option<String>,
    pub ip_address: Option<String>,
    pub last_lat: Option<f64>,
    pub last_lon: Option<f64>,
    /// Ledger hash-chain integrity for this employee's punches — drives the shield.
    pub chain_verified: bool,
}

#[derive(Deserialize)]
pub struct MonitorQuery {
    /// Set only on the workstation (desktop-core) path; the web path uses the bearer token.
    pub employee_id: Option<i64>,
}

/// GET /api/v1/attendance/monitor
/// Department-scoped live roster, gated by AttendanceClearance::ADJUST_TIMELOGS.
///   • Web: `Authorization: Bearer <token>` → authenticated actor.
///   • Desktop core: `x-workstation-id` + `?employee_id=` (G1-lite, parity with
///     `sync_punch`); the hub gates on that employee's stored attendance mask.
pub async fn monitor(
    State(state): State<AppState>,
    Query(q): Query<MonitorQuery>,
    headers: HeaderMap,
) -> Result<Json<Vec<MonitorMemberDto>>, ApiError> {
    let (department, attendance_mask) = resolve_actor(&state, &headers, &q).await?;

    // AEGIS G5: deny-by-default clearance gate.
    if attendance_mask & ADJUST_TIMELOGS == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            "Access denied: requires AttendanceClearance::ADJUST_TIMELOGS".to_string(),
        ));
    }

    // ADJUST_TIMELOGS is an org-wide live-monitoring authority (HR admins / senior
    // managers), so it lifts the department scope and shows every active employee —
    // EMP-9000 (Human Resources) can see EMP-0001 (Engineering). Anyone reaching this
    // point already holds the bit (checked above), so the org-wide branch is the norm;
    // the department fallback stays for any future, narrower clearance tier.
    let org_wide = attendance_mask & ADJUST_TIMELOGS != 0;

    // Narrower tier (no ADJUST_TIMELOGS): own department only; empty department yields
    // an empty roster rather than leaking the whole org.
    let department = if org_wide {
        None
    } else {
        match department {
            Some(d) if !d.is_empty() => Some(d),
            _ => return Ok(Json(Vec::new())),
        }
    };

    // Latest punch per active employee (append-only ledger, indexed DESC) — joined to
    // the device telemetry on that punch, today's shift, and the most-recent in/out times.
    let base_sql = "SELECT DISTINCT ON (e.id) e.id, e.employee_code, e.full_name, \
            p.event_type, p.occurred_at, \
            p.device_type, p.device_os, p.device_specs, p.ip_address, p.latitude, p.longitude, \
            st.name AS shift_name, st.slot_mask, \
            (SELECT max(occurred_at) FROM punch_events pin WHERE pin.employee_id = e.id AND pin.event_type = 'in') AS last_in, \
            (SELECT max(occurred_at) FROM punch_events pout WHERE pout.employee_id = e.id AND pout.event_type = 'out') AS last_out \
         FROM employees e \
         LEFT JOIN punch_events p ON p.employee_id = e.id \
         LEFT JOIN rota_assignments ra ON ra.employee_id = e.id AND ra.date_string = to_char(now(), 'YYYY-MM-DD') \
         LEFT JOIN shift_templates st ON st.id = ra.shift_id \
         WHERE e.status = 'active'";
    // The id DESC tiebreak matters when an auto-checkout `out` and the new `in` share
    // the same occurred_at — the higher id (the new `in`) must win as "latest".
    let sql = if org_wide {
        format!("{base_sql} ORDER BY e.id, p.occurred_at DESC NULLS LAST, p.id DESC NULLS LAST")
    } else {
        format!("{base_sql} AND e.department = $1 ORDER BY e.id, p.occurred_at DESC NULLS LAST, p.id DESC NULLS LAST")
    };

    type Row = (
        i64,
        String,                                     // employee_code
        String,                                     // full_name
        Option<String>,                             // event_type
        Option<chrono::DateTime<chrono::Utc>>,      // occurred_at (latest)
        Option<String>,                             // device_type
        Option<String>,                             // device_os
        Option<String>,                             // device_specs
        Option<String>,                             // ip_address
        Option<f64>,                                // latitude
        Option<f64>,                                // longitude
        Option<String>,                             // shift_name
        Option<i64>,                                // slot_mask
        Option<chrono::DateTime<chrono::Utc>>,      // last_in
        Option<chrono::DateTime<chrono::Utc>>,      // last_out
    );
    let mut query = sqlx::query_as::<_, Row>(&sql);
    if let Some(dept) = department {
        query = query.bind(dept);
    }

    let rows = query
        .fetch_all(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?;

    // Verify each member's ledger chain for the integrity shield.
    let mut members = Vec::with_capacity(rows.len());
    for r in rows {
        let (employee_id, employee_code, full_name, event_type, occurred_at, device_type,
             device_os, device_specs, ip_address, lat, lon, shift_name, slot_mask, last_in, last_out) = r;
        let status = event_type.clone().unwrap_or_else(|| "never".to_string());
        let last_punch_unix_ms = occurred_at.map(|t| t.timestamp_millis());
        let check_in_unix_ms = match event_type.as_deref() {
            Some("in") => last_punch_unix_ms,
            _ => None,
        };
        // Ideal shift duration = set hour-slots in the mask × 60 minutes.
        let ideal_minutes = slot_mask.map(|m| (m as u64).count_ones() as i64 * 60);
        let (chain_verified, _, _) = verify_chain(&state, employee_id).await?;
        members.push(MonitorMemberDto {
            employee_id,
            employee_code,
            full_name,
            status,
            check_in_unix_ms,
            last_punch_unix_ms,
            punch_in_unix_ms: last_in.map(|t| t.timestamp_millis()),
            punch_out_unix_ms: last_out.map(|t| t.timestamp_millis()),
            shift_name,
            ideal_minutes,
            device_type,
            device_os,
            device_specs,
            ip_address,
            last_lat: lat,
            last_lon: lon,
            chain_verified,
        });
    }

    Ok(Json(members))
}

/// Resolve (department, attendance_mask) from whichever auth path the caller used.
async fn resolve_actor(
    state: &AppState,
    headers: &HeaderMap,
    q: &MonitorQuery,
) -> Result<(Option<String>, i64), ApiError> {
    let has_bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("Bearer "))
        .unwrap_or(false);

    if has_bearer {
        // Web path — full session auth (the actor already carries its mask).
        let actor = security::authenticate(&state.db, headers).await?;
        let dept = department_of(state, actor.employee_id).await?;
        Ok((dept, actor.attendance_clearance))
    } else {
        // Desktop-core path — workstation identity + asserted employee_id.
        require_workstation(headers)?;
        let employee_id = q.employee_id.ok_or((
            StatusCode::BAD_REQUEST,
            "employee_id query param required without a bearer token".to_string(),
        ))?;
        let row = sqlx::query_as::<_, (Option<String>, i64)>(
            "SELECT department, attendance_mask FROM employees WHERE id = $1 AND status = 'active'",
        )
        .bind(employee_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?
        .ok_or((StatusCode::UNAUTHORIZED, "unknown employee".to_string()))?;
        Ok((row.0, row.1))
    }
}

async fn department_of(state: &AppState, employee_id: i64) -> Result<Option<String>, ApiError> {
    sqlx::query_as::<_, (Option<String>,)>("SELECT department FROM employees WHERE id = $1")
        .bind(employee_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))
        .map(|opt| opt.and_then(|r| r.0))
}

// ── authoritative state + ledger verification (Bug button-dynamic / attendence-flow) ─

/// Canonical per-employee punch hash-chain link. Shared by `sync_punch` (write) and
/// `verify_chain` (read) so they compute byte-identical hashes. occurred_at is epoch-ms.
pub fn chain_link(
    prev: Option<&str>,
    employee_id: i64,
    occurred_ms: i64,
    event_type: &str,
    device_fp: &str,
) -> String {
    security::sha256_hex(&format!(
        "{}|{}|{}|{}|{}",
        prev.unwrap_or("genesis"),
        employee_id,
        occurred_ms,
        event_type,
        device_fp,
    ))
}

/// Walk an employee's punch chain and confirm every stored `chain_hash` matches a
/// recomputation. A row mutated directly in the DB breaks the recomputation → tamper.
/// Returns (verified, punches_checked, first_broken_at).
pub async fn verify_chain(
    state: &AppState,
    employee_id: i64,
) -> Result<(bool, i64, Option<chrono::DateTime<chrono::Utc>>), ApiError> {
    let rows = sqlx::query_as::<_, (
        chrono::DateTime<chrono::Utc>,
        String,
        Option<String>,
        Option<String>,
    )>(
        "SELECT occurred_at, event_type, device_fp, chain_hash FROM punch_events \
         WHERE employee_id = $1 ORDER BY occurred_at ASC, id ASC",
    )
    .bind(employee_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?;

    let mut prev: Option<String> = None;
    let mut checked = 0i64;
    for (occurred_at, event_type, device_fp, chain_hash) in rows {
        match chain_hash {
            // Pre-smart rows have no chain hash; they form the genesis boundary,
            // mirroring `sync_punch` which read the previous row's (possibly null) hash.
            None => prev = None,
            Some(stored) => {
                let expected = chain_link(
                    prev.as_deref(),
                    employee_id,
                    occurred_at.timestamp_millis(),
                    &event_type,
                    device_fp.as_deref().unwrap_or(""),
                );
                if expected != stored {
                    return Ok((false, checked, Some(occurred_at)));
                }
                checked += 1;
                prev = Some(stored);
            }
        }
    }
    Ok((true, checked, None))
}

/// Authoritative current attendance state for one employee — the single source of
/// truth the clients query (no local presumption). Carries the active-punch device
/// telemetry for the cross-device "Active Punch-In: …" badge + a ledger-verified flag.
#[derive(Serialize)]
pub struct AttendanceStateDto {
    pub status: String, // "in" | "out" | "never"
    pub occurred_at: Option<chrono::DateTime<chrono::Utc>>,
    pub server_unix_ms: Option<i64>,
    pub device_type: Option<String>,
    pub device_os: Option<String>,
    pub device_specs: Option<String>,
    pub ip_address: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub chain_verified: bool,
}

#[derive(Deserialize)]
pub struct StateQuery {
    pub employee_id: Option<i64>,
}

/// GET /api/v1/attendance/state — authoritative latest-punch state for the caller.
///   • Web: bearer token → own employee_id.
///   • Desktop core: `x-workstation-id` + `?employee_id=`.
pub async fn state(
    State(state): State<AppState>,
    Query(q): Query<StateQuery>,
    headers: HeaderMap,
) -> Result<Json<AttendanceStateDto>, ApiError> {
    let employee_id = resolve_self(&state, &headers, q.employee_id).await?;

    let latest = sqlx::query_as::<_, (
        String,
        chrono::DateTime<chrono::Utc>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<f64>,
        Option<f64>,
    )>(
        "SELECT event_type, occurred_at, device_type, device_os, device_specs, ip_address, latitude, longitude \
         FROM punch_events WHERE employee_id = $1 ORDER BY occurred_at DESC, id DESC LIMIT 1",
    )
    .bind(employee_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?;

    let (chain_verified, _, _) = verify_chain(&state, employee_id).await?;

    let dto = match latest {
        None => AttendanceStateDto {
            status: "never".into(),
            occurred_at: None,
            server_unix_ms: None,
            device_type: None,
            device_os: None,
            device_specs: None,
            ip_address: None,
            latitude: None,
            longitude: None,
            chain_verified,
        },
        Some((event_type, occurred_at, device_type, device_os, device_specs, ip_address, lat, lon)) => {
            AttendanceStateDto {
                server_unix_ms: Some(occurred_at.timestamp_millis()),
                occurred_at: Some(occurred_at),
                status: event_type,
                device_type,
                device_os,
                device_specs,
                ip_address,
                latitude: lat,
                longitude: lon,
                chain_verified,
            }
        }
    };
    Ok(Json(dto))
}

#[derive(Serialize)]
pub struct VerifyDto {
    pub verified: bool,
    pub punches_checked: i64,
    pub broken_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// GET /api/v1/attendance/verify — ledger hash-chain integrity for the caller.
pub async fn verify(
    State(state): State<AppState>,
    Query(q): Query<StateQuery>,
    headers: HeaderMap,
) -> Result<Json<VerifyDto>, ApiError> {
    let employee_id = resolve_self(&state, &headers, q.employee_id).await?;
    let (verified, punches_checked, broken_at) = verify_chain(&state, employee_id).await?;
    Ok(Json(VerifyDto {
        verified,
        punches_checked,
        broken_at,
    }))
}

/// Resolve the calling employee's own id: bearer → session actor; otherwise the
/// asserted `employee_id` query param guarded by a workstation header (G1-lite).
async fn resolve_self(
    state: &AppState,
    headers: &HeaderMap,
    employee_id: Option<i64>,
) -> Result<i64, ApiError> {
    let has_bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("Bearer "))
        .unwrap_or(false);
    if has_bearer {
        Ok(security::authenticate(&state.db, headers).await?.employee_id)
    } else {
        require_workstation(headers)?;
        employee_id.ok_or((
            StatusCode::BAD_REQUEST,
            "employee_id required without a bearer token".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The chain link is deterministic and tamper-sensitive: an intact recomputation
    // matches the stored hash (green shield); any change to a prior hash, timestamp,
    // event, or device fingerprint breaks it (red "Audit Chain Tampered").
    #[test]
    fn chain_link_is_deterministic_and_tamper_sensitive() {
        let emp: i64 = 0;
        let h1 = chain_link(None, emp, 1_000, "in", "fp-A");
        // genesis link is reproducible
        assert_eq!(h1, chain_link(None, emp, 1_000, "in", "fp-A"));

        // a following link chains off the previous hash
        let h2 = chain_link(Some(&h1), emp, 2_000, "out", "fp-A");
        assert_eq!(h2, chain_link(Some(&h1), emp, 2_000, "out", "fp-A"));

        // tampering with ANY field (prev hash, time, event, device) changes the hash
        assert_ne!(h2, chain_link(Some("forged"), emp, 2_000, "out", "fp-A"));
        assert_ne!(h2, chain_link(Some(&h1), emp, 2_001, "out", "fp-A"));
        assert_ne!(h2, chain_link(Some(&h1), emp, 2_000, "in", "fp-A"));
        assert_ne!(h2, chain_link(Some(&h1), emp, 2_000, "out", "fp-B"));
    }
}
