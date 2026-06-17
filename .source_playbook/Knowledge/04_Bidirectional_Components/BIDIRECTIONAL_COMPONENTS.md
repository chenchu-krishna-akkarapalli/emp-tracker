# Bidirectional Components — Data Synchronization Relay

The synchronization relay establishes an offline-first bridge between Tauri desktop clients and the Axum sync server. It guarantees that mutations logged locally are securely pushed to the central server when connectivity is available.

---

## 1. Directory Structure
- **Client Offline Storage:** `src-tauri/src/modules/attendance.rs`
  - Defines the `punch` handler, which writes punches to the local SQLite database.
  - Defines `sync_punch_queue` which queries outstanding offline events and schedules sync payloads.
- **Server Sync Intake:** `server/src/main.rs` & `server/src/attendance.rs`
  - Binds the POST `/api/v1/sync/punch` endpoint to batch-insert incoming events.
- **Frontend Sync Transport:** `src/lib/transport.ts`
  - Exposes the `syncQueue()` interface that coordinates trigger events from the UI shell.

---

## 2. Sync Execution Flow

```mermaid
sequenceDiagram
    participant UI as Web/Desktop UI
    participant SQLite as Client SQLite
    participant Tauri as Tauri Core (Rust)
    participant Hub as Sync Server (Axum)

    UI->>Tauri: punch("in" / "out")
    Tauri->>SQLite: Insert into punch_queue (synced_at = NULL)
    Tauri-->>UI: Return PunchResult (accepted, queued = 1)
    
    Note over Tauri, Hub: Connection Restored / Sync Triggered
    
    Tauri->>SQLite: SELECT * WHERE synced_at IS NULL
    Tauri->>Hub: POST /api/v1/sync/punch (JSON batch)
    Hub->>Hub: Verify signatures & device binding (G1)
    Hub->>Hub: Insert into server database & append ledger
    Hub-->>Tauri: Return SyncReceipt (accepted count)
    Tauri->>SQLite: UPDATE punch_queue SET synced_at = now() WHERE id = :id
```

---

## 3. Sync Payload Schema

Sync payloads are modeled to guarantee data integrity across different SQLite/PostgreSQL databases:

```json
{
  "events": [
    {
      "employee_id": 1000,
      "event_type": "in",
      "occurred_at": "2026-06-14T13:04:47.000Z",
      "verified_offline": true,
      "device_sig": "desktop-client",
      "device_fp": "WEB-A82B9C",
      "device_os": "Windows",
      "device_specs": "16-Core · 16GB RAM",
      "ip_address": "103.172.208.200",
      "latitude": 12.99448,
      "longitude": 77.66711,
      "device_type": "Desktop"
    }
  ]
}
```
- **device_fp:** Fingerprint generated uniquely for each workstation key to verify the origin device.
- **device_sig:** Cryptographic signature generated in the client core.
- **occurred_at:** Monotonic time calculated from the system boot clock to prevent user clock-tampering.
