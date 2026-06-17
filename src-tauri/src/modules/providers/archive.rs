//! Last-known-good archive for provider usage snapshots.
//!
//! Every successful live fetch is archived per `(employee, provider)` in
//! `provider_usage_archive` (storage migration v10). When a provider's live
//! source stops answering (offline, expired auth, API change), the archived
//! snapshot is served instead so quota sync keeps working — re-labelled
//! `archive:<original source>` so downstream consumers can tell it apart from
//! live data (zero-trust honesty: never present cached data as fresh).

use chrono::{DateTime, Duration, Utc};
use rusqlite::Connection;

use crate::core::{ProviderError, ProviderFetchResult};

/// Snapshots older than this are stale and no longer served as fallback.
const MAX_SNAPSHOT_AGE_DAYS: i64 = 7;

/// An archived fetch result plus the moment it was captured live.
pub struct ArchivedFetch {
    pub result: ProviderFetchResult,
    pub fetched_at: DateTime<Utc>,
}

/// Normalizes every provider alias the UI or CLI may send into the canonical
/// archive key. Unknown providers get no archive slot.
pub fn canonical_provider_key(provider: &str) -> Option<&'static str> {
    match provider.to_lowercase().as_str() {
        "claude" => Some("claude"),
        "gemini" => Some("gemini"),
        "cursor" => Some("cursor"),
        "copilot" => Some("copilot"),
        "codex" | "openai" => Some("codex"),
        "antigravity" | "droid" => Some("antigravity"),
        _ => None,
    }
}

/// Upserts the snapshot for `(employee_id, provider_key)`.
pub fn save_snapshot(
    conn: &Connection,
    employee_id: i64,
    provider_key: &str,
    result: &ProviderFetchResult,
) -> Result<(), String> {
    let snapshot =
        serde_json::to_string(result).map_err(|e| format!("serialize snapshot: {e}"))?;
    conn.execute(
        "INSERT INTO provider_usage_archive (employee_id, provider, snapshot, source, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(employee_id, provider) DO UPDATE SET
            snapshot = excluded.snapshot,
            source = excluded.source,
            fetched_at = excluded.fetched_at",
        rusqlite::params![
            employee_id,
            provider_key,
            snapshot,
            result.source,
            Utc::now().to_rfc3339()
        ],
    )
    .map_err(|e| format!("storage error (archive): {e}"))?;
    Ok(())
}

/// Loads the archived snapshot with the default staleness window.
pub fn load_snapshot(
    conn: &Connection,
    employee_id: i64,
    provider_key: &str,
) -> Option<ArchivedFetch> {
    load_snapshot_with_max_age(
        conn,
        employee_id,
        provider_key,
        Duration::days(MAX_SNAPSHOT_AGE_DAYS),
    )
}

/// Loads the archived snapshot if one exists and is younger than `max_age`.
/// The result's `source` is re-labelled `archive:<original source>`.
pub fn load_snapshot_with_max_age(
    conn: &Connection,
    employee_id: i64,
    provider_key: &str,
    max_age: Duration,
) -> Option<ArchivedFetch> {
    let (snapshot, source, fetched_at): (String, String, String) = conn
        .query_row(
            "SELECT snapshot, source, fetched_at FROM provider_usage_archive
             WHERE employee_id = ?1 AND provider = ?2",
            rusqlite::params![employee_id, provider_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()?;

    let fetched_at = DateTime::parse_from_rfc3339(&fetched_at)
        .ok()?
        .with_timezone(&Utc);
    if Utc::now() - fetched_at > max_age {
        return None;
    }

    let mut result: ProviderFetchResult = serde_json::from_str(&snapshot).ok()?;
    result.source = format!("archive:{source}");
    Some(ArchivedFetch { result, fetched_at })
}

/// Live-first resolution: a successful fetch refreshes the archive and is
/// returned as-is; a failed fetch falls back to the archived snapshot.
pub fn resolve_with_archive(
    conn: &Connection,
    employee_id: i64,
    provider_key: &str,
    live: Result<ProviderFetchResult, ProviderError>,
) -> Option<ProviderFetchResult> {
    match live {
        Ok(result) => {
            if let Err(e) = save_snapshot(conn, employee_id, provider_key, &result) {
                tracing::warn!("failed to archive {provider_key} snapshot: {e}");
            }
            Some(result)
        }
        Err(err) => {
            let archived = load_snapshot(conn, employee_id, provider_key);
            match &archived {
                Some(a) => tracing::info!(
                    "live {provider_key} fetch failed ({err}); serving archived snapshot from {}",
                    a.fetched_at
                ),
                None => tracing::warn!(
                    "live {provider_key} fetch failed ({err}); no archived snapshot available"
                ),
            }
            archived.map(|a| a.result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{CostSnapshot, RateWindow, UsageSnapshot};

    const EMP: i64 = 999;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory db");
        crate::storage::migrate(&conn).expect("migrations apply");
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, updated_at)
             VALUES (?1, 'EMP-TEST', 'Archive Tester', 'archive@test.local', '2026-01-01T00:00:00Z')",
            rusqlite::params![EMP],
        )
        .expect("seed employee");
        conn
    }

    fn sample_result(used_percent: f64, plan: &str, balance: f64) -> ProviderFetchResult {
        let usage =
            UsageSnapshot::new(RateWindow::new(used_percent)).with_login_method(plan);
        ProviderFetchResult::new(usage, "oauth")
            .with_cost(CostSnapshot::new(balance, "USD", "Credits"))
    }

    #[test]
    fn canonical_key_covers_every_provider_alias() {
        assert_eq!(canonical_provider_key("claude"), Some("claude"));
        assert_eq!(canonical_provider_key("Claude"), Some("claude"));
        assert_eq!(canonical_provider_key("gemini"), Some("gemini"));
        assert_eq!(canonical_provider_key("cursor"), Some("cursor"));
        assert_eq!(canonical_provider_key("copilot"), Some("copilot"));
        assert_eq!(canonical_provider_key("codex"), Some("codex"));
        assert_eq!(canonical_provider_key("openai"), Some("codex"));
        assert_eq!(canonical_provider_key("antigravity"), Some("antigravity"));
        assert_eq!(canonical_provider_key("droid"), Some("antigravity"));
        assert_eq!(canonical_provider_key("notaprovider"), None);
    }

    #[test]
    fn round_trip_preserves_snapshot_accuracy() {
        let conn = test_conn();
        let original = sample_result(63.5, "Max", 42.75);

        save_snapshot(&conn, EMP, "claude", &original).expect("save");
        let archived = load_snapshot(&conn, EMP, "claude").expect("load");

        assert_eq!(archived.result.usage.primary.used_percent, 63.5);
        assert_eq!(archived.result.usage.login_method.as_deref(), Some("Max"));
        let cost = archived.result.cost.expect("cost survives round trip");
        assert_eq!(cost.balance, 42.75);
        assert_eq!(cost.currency, "USD");
        // Archived data must be labelled as archived, never as live.
        assert_eq!(archived.result.source, "archive:oauth");
    }

    #[test]
    fn load_returns_none_when_archive_is_empty() {
        let conn = test_conn();
        assert!(load_snapshot(&conn, EMP, "claude").is_none());
    }

    #[test]
    fn upsert_overwrites_older_snapshot() {
        let conn = test_conn();
        save_snapshot(&conn, EMP, "codex", &sample_result(10.0, "Plus", 5.0)).unwrap();
        save_snapshot(&conn, EMP, "codex", &sample_result(55.0, "Pro", 80.0)).unwrap();

        let archived = load_snapshot(&conn, EMP, "codex").expect("load");
        assert_eq!(archived.result.usage.primary.used_percent, 55.0);
        assert_eq!(archived.result.usage.login_method.as_deref(), Some("Pro"));

        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM provider_usage_archive WHERE employee_id = ?1",
                rusqlite::params![EMP],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "upsert must not accumulate rows");
    }

    #[test]
    fn snapshots_are_scoped_per_provider() {
        let conn = test_conn();
        save_snapshot(&conn, EMP, "claude", &sample_result(20.0, "Max", 1.0)).unwrap();
        save_snapshot(&conn, EMP, "gemini", &sample_result(90.0, "Ultra", 2.0)).unwrap();

        let claude = load_snapshot(&conn, EMP, "claude").expect("claude row");
        let gemini = load_snapshot(&conn, EMP, "gemini").expect("gemini row");
        assert_eq!(claude.result.usage.primary.used_percent, 20.0);
        assert_eq!(gemini.result.usage.primary.used_percent, 90.0);
        assert!(load_snapshot(&conn, 888, "claude").is_none());
    }

    #[test]
    fn stale_snapshots_are_not_served() {
        let conn = test_conn();
        save_snapshot(&conn, EMP, "copilot", &sample_result(33.0, "Business", 0.0)).unwrap();

        // Age the row past the default 7-day staleness window.
        let old = (Utc::now() - Duration::days(8)).to_rfc3339();
        conn.execute(
            "UPDATE provider_usage_archive SET fetched_at = ?1",
            rusqlite::params![old],
        )
        .unwrap();

        assert!(
            load_snapshot(&conn, EMP, "copilot").is_none(),
            "default window must reject an 8-day-old snapshot"
        );
        assert!(
            load_snapshot_with_max_age(&conn, EMP, "copilot", Duration::days(30)).is_some(),
            "a wider window may still serve it"
        );
    }

    #[test]
    fn live_success_refreshes_archive() {
        let conn = test_conn();
        save_snapshot(&conn, EMP, "antigravity", &sample_result(5.0, "Dev", 0.0)).unwrap();

        let resolved =
            resolve_with_archive(&conn, EMP, "antigravity", Ok(sample_result(70.0, "Dev", 0.0)))
                .expect("live result returned");

        assert_eq!(resolved.source, "oauth", "live result is served unrelabelled");
        assert_eq!(resolved.usage.primary.used_percent, 70.0);

        let archived = load_snapshot(&conn, EMP, "antigravity").expect("archive refreshed");
        assert_eq!(archived.result.usage.primary.used_percent, 70.0);
    }

    #[test]
    fn live_failure_falls_back_to_archived_snapshot() {
        let conn = test_conn();
        save_snapshot(&conn, EMP, "claude", &sample_result(48.0, "Max", 12.5)).unwrap();

        let resolved = resolve_with_archive(&conn, EMP, "claude", Err(ProviderError::Timeout))
            .expect("archive must answer when live fetch fails");

        assert_eq!(resolved.usage.primary.used_percent, 48.0);
        assert_eq!(resolved.usage.login_method.as_deref(), Some("Max"));
        assert_eq!(resolved.source, "archive:oauth");
    }

    #[test]
    fn live_failure_without_archive_yields_none() {
        let conn = test_conn();
        let resolved =
            resolve_with_archive(&conn, EMP, "cursor", Err(ProviderError::AuthRequired));
        assert!(resolved.is_none());
    }
}
