//! Notifications — SSE fan-out broadcaster + notification inbox API.
//! Uses `tokio::sync::broadcast` for per-employee multi-session push.

use crate::security;
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
    Json,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

type ApiError = (StatusCode, String);

// ── SSE Channel Types ─────────────────────────────────────────────────────────

/// An event pushed over SSE to all active sessions for an employee.
#[derive(Clone, Debug, Serialize)]
pub struct NotificationEvent {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

pub type SseChannels =
    std::sync::Arc<tokio::sync::RwLock<std::collections::HashMap<i64, tokio::sync::broadcast::Sender<NotificationEvent>>>>;

pub fn new_sse_channels() -> SseChannels {
    std::sync::Arc::new(tokio::sync::RwLock::new(std::collections::HashMap::new()))
}

/// Fan-out a notification event to all active SSE sessions for an employee.
/// If the employee has no active streams, this is a no-op.
pub async fn broadcast_to_employee(
    channels: &SseChannels,
    employee_id: i64,
    event: NotificationEvent,
) {
    let map = channels.read().await;
    if let Some(sender) = map.get(&employee_id) {
        let _ = sender.send(event); // ignore SendError (no receivers = no-op)
    }
}

/// Fan-out one event to EVERY connected employee channel. Used by the global
/// authoritative clock tick (every web client gets the same heartbeat).
pub async fn broadcast_to_all(channels: &SseChannels, event: NotificationEvent) {
    let map = channels.read().await;
    for sender in map.values() {
        let _ = sender.send(event.clone()); // lagged/empty receivers are dropped downstream
    }
}

/// Spawns the authoritative 1 Hz hub clock tick. Called once from `main.rs`.
/// Mirrors the desktop Tauri `clock-tick`: carries hub UTC epoch-ms so every web
/// client renders shift timers from the server clock, never the browser's.
pub fn spawn_clock_tick(channels: SseChannels) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            ticker.tick().await;
            let now = chrono::Utc::now();
            let evt = NotificationEvent {
                id: String::new(),
                kind: "clock_tick".to_string(),
                title: String::new(),
                body: String::new(),
                payload: serde_json::json!({ "server_unix_ms": now.timestamp_millis() }),
                created_at: now.to_rfc3339(),
            };
            broadcast_to_all(&channels, evt).await;
        }
    });
}

// ── DTOs ──────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct NotificationDto {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub payload_json: Option<serde_json::Value>,
    pub read_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize)]
pub struct UnreadCountDto {
    pub count: i64,
}

// ── Handlers ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct StreamQuery {
    token: Option<String>,
    ws: Option<String>,
}

/// GET /api/v1/notifications/stream?token=<bearer>&ws=<workstation>
/// Long-lived SSE connection. EventSource cannot send headers, so token AND the
/// workstation fingerprint are accepted via query params (G1 binding preserved).
pub async fn stream(
    State(state): State<AppState>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let token = q.token.as_deref().unwrap_or("");
    let actor = security::authenticate_sse(&state.db, token, q.ws.as_deref(), &headers).await?;

    // Register / retrieve the broadcast channel for this employee
    let rx = {
        let mut map = state.sse_channels.write().await;
        let tx = map
            .entry(actor.employee_id)
            .or_insert_with(|| {
                let (tx, _) = tokio::sync::broadcast::channel(64);
                tx
            });
        tx.subscribe()
    };

    let stream = BroadcastStream::new(rx).filter_map(|msg| {
        match msg {
            Ok(evt) => {
                let json = serde_json::to_string(&evt).unwrap_or_default();
                Some(Ok(Event::default()
                    .event(evt.kind.clone())
                    .data(json)))
            }
            Err(_) => None, // lagged — drop and continue
        }
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

/// GET /api/v1/notifications
/// Returns last 50 notifications for the authenticated employee, unread first.
pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<NotificationDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;

    let rows = sqlx::query!(
        r#"SELECT id, kind, title, body, payload_json, read_at, created_at
           FROM notifications
           WHERE employee_id = $1
           ORDER BY read_at NULLS FIRST, created_at DESC
           LIMIT 50"#,
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| NotificationDto {
            id: r.id,
            kind: r.kind,
            title: r.title,
            body: r.body,
            payload_json: r.payload_json,
            read_at: r.read_at,
            created_at: r.created_at,
        })
        .collect();

    Ok(Json(list))
}

/// POST /api/v1/notifications/:id/read
/// Marks a notification as read; returns updated unread count.
pub async fn mark_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(notification_id): Path<i64>,
) -> Result<Json<UnreadCountDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;

    sqlx::query!(
        "UPDATE notifications SET read_at = now()
         WHERE id = $1 AND employee_id = $2 AND read_at IS NULL",
        notification_id,
        actor.employee_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    let count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE employee_id = $1 AND read_at IS NULL",
        actor.employee_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    Ok(Json(UnreadCountDto { count }))
}

/// POST /api/v1/notifications/read-all
/// Marks all notifications as read; returns 0.
pub async fn mark_all_read(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UnreadCountDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;

    sqlx::query!(
        "UPDATE notifications SET read_at = now() WHERE employee_id = $1 AND read_at IS NULL",
        actor.employee_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    // Tell the employee's OTHER active devices to clear their unread badge + list
    // (Bug leave_bug §4).
    let evt = NotificationEvent {
        id: String::new(),
        kind: "notifications_read_all".to_string(),
        title: String::new(),
        body: String::new(),
        payload: serde_json::json!({ "employee_id": actor.employee_id }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    broadcast_to_employee(&state.sse_channels, actor.employee_id, evt).await;

    Ok(Json(UnreadCountDto { count: 0 }))
}

/// GET /api/v1/notifications/unread-count
/// Fast badge count — returns { count: N }.
pub async fn unread_count(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UnreadCountDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;

    let count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE employee_id = $1 AND read_at IS NULL",
        actor.employee_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    Ok(Json(UnreadCountDto { count }))
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Insert a notification row and fan-out over SSE.
/// Called from payroll release handler.
pub async fn push_notification(
    db: &sqlx::PgPool,
    channels: &SseChannels,
    employee_id: i64,
    kind: &str,
    title: &str,
    body: &str,
    payload: serde_json::Value,
) -> Result<(), String> {
    let now = chrono::Utc::now();

    let id = sqlx::query_scalar!(
        "INSERT INTO notifications (employee_id, kind, title, body, payload_json, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
        employee_id,
        kind,
        title,
        body,
        payload,
        now,
    )
    .fetch_one(db)
    .await
    .map_err(|e| format!("notification insert: {e}"))?;

    let event = NotificationEvent {
        id: id.to_string(),
        kind: kind.to_string(),
        title: title.to_string(),
        body: body.to_string(),
        payload,
        created_at: now.to_rfc3339(),
    };

    broadcast_to_employee(channels, employee_id, event).await;
    Ok(())
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}"))
}
