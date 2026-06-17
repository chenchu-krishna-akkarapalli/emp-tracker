# Claude Code Playbook: AI Resource Monitoring & Cost Ledger Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | AI Resource Monitoring & Cost Ledger |
| **Module ID** | `ai-monitoring` |
| **Purpose** | Token/cost telemetry across AI providers, 5-hour session windows, quotas, and tray/floating HUD. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_SYSTEM_MONITORING.md` |
| **Frontend** | `src/modules/ai-monitoring/` |
| **Native Core** | `src-tauri/src/modules/ai_monitoring.rs` |
| **Shared Types** | `src/types/ai-monitoring.ts` |
| **Permission Prefix** | `MonitorClearance::*` |

**Triggers — load this module when:**
- Building usage telemetry, cost ledgers, quota alerts, or the system-tray HUD (inspired by CodexBar).
- Pricing context needed: see `.source_playbook/Knowledge/claude-fable-second-brain.md` (Fable: $10/M input, $50/M output, 5-hour session windows).

**Dependencies:** `rbac` · `core-hr` (account lines) · Windows DPAPI (credential isolation) · `keyring-rs` · `sqlite3`.

---

## Role

An elite, senior-level platform architect and automation specialist tasked with building a secure, local-first AI Resource Monitoring & Cost Ledger engine. This engine runs inside a Tauri native core, communicating securely with Windows system-tray features and floating TSX widgets, and syncing token/cost telemetry across a hybrid desktop/mobile/web ecosystem to a centralized HR compliance database.

---

## Clear Goals

- **HUD Display:** Render active session reset countdowns and total budget consumption rates via a borderless, click-through overlay window and a system-tray icon.
- **Accurate Telemetry:** Log detailed token usage metrics and compute fixed or relative provider costs with high precision (6 decimal places).
- **Secure Extraction:** Automatically locate, isolate, and decrypt active authentication session tokens from Chromium-based profile directories without exposing plaintext secrets to the frontend.
- **Quota Enforcement:** Enforce weekly compute limits and manage 5-hour session windows at the native level.
- **Central Compliance Sync:** Safely transport encrypted telemetry batches to the department billing databases, aligning with corporate budget allocations.

---

## Constraints

- **Execution Boundary:** Telemetry gathering, cost calculations, session signing, and database extraction must run exclusively in the native Rust layer. Webview-based inputs are considered untrusted.
- **Session Extraction Integrity:** Browser token extraction must read directly from the user's encrypted local data directories (Chromium Local State / LevelDB) using DPAPI decryption on the native thread. No plaintext tokens may exist in the frontend layer.
- **Anti-Tampering:** Any manual alteration of the local SQLite database files must be detected, setting a data-tampering alert flag on the next synchronization cycle.
- **Zero-Trust Firewall:** Every synchronization attempt and client-side data mutation must pass validation through the native Rust firewall gates (`.source_playbook/Middleware/plan.md`).
- **Anonymity Floor:** Aggregate reporting must enforce a minimum cohort size of 5 for PII protection.

---

## Success Criteria

- The floating overlay updates in real-time, showing accurate countdowns for 5-hour session resets and exact token budget indicators.
- Chromium master key decryption and cookie retrieval routines handle SQLite write-locks gracefully without causing file-lock errors.
- Cost computation results align perfectly with provider scales (input/output token metrics) and are assigned to department billing codes.
- Local ledger mutations automatically trigger verification hashes to ensure data integrity.
- Sync payloads are encrypted using workstation-bound keys before network transmission.

---

## Task

### Task 1: Micro-Component A - Telemetry Bridge & Chromium Token Extraction
- **Action:** Construct a structured Rust schema for tracking telemetry entries (`UsageTelemetry`) featuring parameters for target model names, request/response token counts, execution contexts (`CLI`, `IDE_Extension`, `Automation`), and accurate timestamps.
- **Action:** Implement a background search module targeting local machine file paths to pinpoint Chromium installation roots (Google Chrome, Microsoft Edge, Cursor AppData profiles).
- **Action:** Write a native decoupling routine using the `dpapi` crate to read the OS-encrypted AES-256 master key contained inside the Chromium `Local State` JSON configuration file.
- **Action:** Program a LevelDB/SQLite reader to parse target cookies (such as `_clerk_session`, `intercom-session`, or auth bearer fields) associated with AI providers, storing them within Windows DPAPI-protected application configurations.
- **Action:** Create a communication bridge or an input handler named `log_cli_invocation` to let the standalone terminal interface (`gill-bar`) securely send metrics to the background Tauri process.

### Task 2: Micro-Component B - Ledger Computation Engine
- **Action:** Build a configuration map within the native layer to house cost rules for various AI providers, supporting both input/output token pricing scales and subscription models.
- **Action:** Program a calculation method to compute real-time operational costs based on token sizes, mapping expenditures back to distinct enterprise account lines.
- **Action:** Create an automated monitoring loop to track active session durations, checking usage totals against the user's weekly budget limitations.
- **Verification:** Ensure that token accumulation rules apply exact pricing math calculations up to 6 decimal places to prevent billing calculation mismatches.

### Task 3: Micro-Component C - Windows Native System-Tray & Floating UI Management
- **Action:** Utilize Tauri’s native menu and tray APIs to embed an operational background dashboard shortcut icon into the Windows desktop tray environment (matching the user experience paradigms of CodexBar).
- **Action:** Design a compact floating status bar layout inside the TSX frontend to show active session reset countdowns and total budget consumption rates.
- **Action:** Configure a borderless, click-through overlay window profile configuration inside your `tauri.conf.json` file to support floating heads-up display options.

### Task 4: Micro-Component D - Centralized HR Synchronization Router
- **Action:** Create an automated background data sync pipeline inside the Rust core to batch-process local usage logs.
- **Action:** Program a data security check to encrypt the synchronization payloads using local workstation signature keys before pushing them to the production database tables.
- **Action:** Build a clean dashboard view in the TSX layer for HR administrators, featuring an organization-wide usage matrix, cost allocation analytics, and automated alerting thresholds to flag team members approaching quota boundaries.
- **Verification:** Assert that any manual attempt to clear or modify the local usage data tables inside the desktop folder architecture sets a data-tampering alert flag on the next synchronization cycle.

---

## Steps

### Step 1: Mapping Target Chromium Paths
Chromium profiles on Windows are stored within the user's `%LOCALAPPDATA%` environment block. The extraction engine targets these directories systematically:

| Target Application | Target Profiles / Database Relative Path |
|---|---|
| **Google Chrome** | `%LOCALAPPDATA%\Google\Chrome\User Data\Default\Network\Cookies` |
| **Microsoft Edge** | `%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Network\Cookies` |
| **Cursor Editor** | `%LOCALAPPDATA%\Programs\cursor\resources\` (or local LevelDB profiles) |

### Step 2: Locating and Decrypting the Master AES Key
Modern Chromium installations (v80+) no longer encrypt cookie values directly with DPAPI. Instead, they generate a random 32-byte AES-GCM key, encrypt that key with Windows DPAPI, and save it inside the main configuration folder.

1. Read the text file located at `%LOCALAPPDATA%\Google\Chrome\User Data\Local State` as a JSON payload.
2. Drill down to the JSON path: `os_crypt.encrypted_key`.
3. The value is a Base64-encoded string. Decode this string into a raw byte vector.
4. Strip out the signature header prefix (the first 5 bytes, which usually read "DPAPI" in ASCII text).
5. Pass the remaining data to the Windows API function `CryptUnprotectData` via the Rust `dpapi` or `winapi` crates. This yields the true, decrypted 256-bit AES Master Key.

```rust
// Conceptual snippet for Master Key parsing
pub fn get_chromium_master_key(local_state_path: &Path) -> Result<Vec<u8>, String> {
    let file_content = fs::read_to_string(local_state_path).map_err(|e| e.to_string())?;
    let json_parsed: serde_json::Value = serde_json::from_str(&file_content).map_err(|e| e.to_string())?;
    
    let encrypted_key_b64 = json_parsed["os_crypt"]["encrypted_key"]
        .as_str()
        .ok_or("Missing encrypted key field")?;
        
    let mut encrypted_key = base64::decode(encrypted_key_b64).map_err(|e| e.to_string())?;
    
    // Remove "DPAPI" prefix
    let clean_encrypted_data = &encrypted_key[5..];
    
    // Call Native DPAPI Decryption Layer
    let decrypted_master_key = dpapi::decrypt(clean_encrypted_data)?;
    Ok(decrypted_master_key)
}
```

### Step 3: Extracting Target Session Tokens from the SQLite Cookie Database
Chromium handles cookie synchronization using an active SQLite database locked inside the user's file registry.

> [!WARNING]
> **Critical Lockout Mitigation:** Chromium holds a hard write-lock on the active `Cookies` database file while open. If your Tauri app tries to read it directly while Chrome or Cursor is running, the operation will fail with a `Database Locked` error. Your automated extraction routine must create a temporary copy of the file before processing.

1. Copy `%LOCALAPPDATA%\Google\Chrome\User Data\Default\Network\Cookies` to a secure temp cache directory inside your Tauri structure (`std::env::temp_dir()`).
2. Establish a connection to this temporary SQLite database file using the `rusqlite` crate.
3. Query the cookies table filtering down to target AI providers:
```sql
SELECT host_key, name, encrypted_value FROM cookies WHERE host_key LIKE '%claude.ai%' OR host_key LIKE '%cursor%' OR host_key LIKE '%gemini%';
```

### Step 4: Decrypting Individual Cookie Values via AES-GCM
Individual `encrypted_value` binary blobs from the SQLite database are structured in three parts:
1. **Prefix Check:** The first 3 bytes will spell out "v10" or "v11" in ASCII.
2. **Initialization Vector (IV):** The next 12 bytes contain the explicit nonce initialization vector required for AES decryption.
3. **Payload Ciphertext:** The remaining bytes correspond to the true encrypted session string data appended alongside an authentication tag block.

Using your extracted AES Master Key (from Step 2), initialize an aes-gcm block cipher instance inside your Rust service layer. Feed the 12-byte IV and ciphertext block through to resolve your target session values in clean text.

### Step 5: Bridging Tokens to Tauri + TSX Securely
Once isolated on the native side, raw session strings must never be exposed to frontend console tracking logs or standard storage items.

```typescript
// src/modules/ai-monitoring/bridge.ts
import { invoke } from '@tauri-apps/api/core';

export async function checkActiveAISession(provider: 'claude' | 'cursor' | 'gemini'): Promise<boolean> {
  // Invokes native side token validity checks without leaking the token text string to the UI layer
  return await invoke('plugin:ai-monitoring|verify_session_integrity', { provider });
}
```

---

## Rules

- **Zero-Trust Access Boundary:** Every client invocation must cross the native Rust middleware gates (`.source_playbook/Middleware/plan.md`) via the IPC bridge before execution.
- **Anonymity Constraints:** Aggregate reports must enforce an anonymity floor (minimum cohort of 5) to protect employee identity.
- **Append-Only Audit Ledger:** All data mutations must write cryptographically chained, immutable log entries to detect and prevent tampering.
- **Granular Clearance Bitmasks:**
  - `MonitorClearance::CONSUME_BUDGET  = 0b00000001` (Base employee privilege to run AI tools, check personal usage counters, and view floating status widgets)
  - `MonitorClearance::RESET_TIMERS    = 0b00000002` (Manager authority to reset or extend a subordinate's 5-hour session window)
  - `MonitorClearance::ALLOCATE_CREDIT = 0b00000004` (HR Admin capability to modify weekly dollar quotas, add computing credits, or assign model tiers to profiles)
  - `MonitorClearance::AUDIT_ENTERPRISE = 0b00001000` (Executive HR authority to pull cost summaries, inspect token efficiency trends, and flag anomalies across all workstations)
- **Math Precision:** All token cost calculations must be executed with exactly 6 decimal places of precision.
- **Secrets Protocol:** No API keys or authorization tokens may be stored in raw configuration text files or local web storage. DPAPI protection and Native keyring-rs integrations are mandatory.

---

## Information

### Architecture Concept Map
```
[ .TSX WORKSPACE / TRAY UI ]           [ DATA TRANSPORT BOUNDARY ]           [ CENTRAL HR COMPLIANCE DB ]
+------------------------------------+                                      +------------------------------------+
| Floating Dashboard / Tray View     |                                      | Native Monitoring Middleware       |
|                                    |       Dispatches Usage Metrics       |                                    |
| - 5-Hour Session Reset Progress Bar | ==================================>  | 1. Intercepts CLI/App Token Usage  |
| - Total Budget Credit Balance Alerts|                                      | 2. Computes Fixed Provider Costs   |
| - Real-Time Token Burn Indicators  |                                      | 3. Writes Audited Logs via SQLite  |
+------------------------------------+                                      +------------------------------------+
^
| Extracts Auth Tokens
[ Chromium Profile Engine / LevelDB ]
```

### Integrated Micro-Components Map
```
+--------------------------------------------------------------------------------------------------------+
|                                      Agentic Execution Stack                                           |
|                                                                                                        |
|  [Micro-Component A: Telemetry & Token Bridge] ===> Hooks into system processes, locates Chromium      |
|                                                     profiles, decrypts local storage cookies.          |
|  [Micro-Component B: Ledger Engine]            ===> Calculates usage rates across providers/models.    |
|  [Micro-Component C: Window Manager]           ===> Controls Windows native system-tray & floating bar.|
|  [Micro-Component D: HR Sync Router]           ===> Encrypts & pushes usage entries to central HR.     |
+--------------------------------------------------------------------------------------------------------+
```

---

## Output

- **Native Core Implementation:** `src-tauri/src/modules/ai_monitoring.rs` (handles token validation, Chromium file mining, DPAPI decryption, and localized cost logic).
- **TypeScript Core Modules:** `src/modules/ai-monitoring/` containing tray menus, overlay hooks, and the department cost matrix UI.
- **Shared Type Interfaces:** `src/types/ai-monitoring.ts` (describing token counters, session metadata, and cost metrics).
- **Config Entry:** Borderless overlay window settings inside `src-tauri/tauri.conf.json`.
- **IPC Handlers:** Command mappings routing telemetry entries to the SQLite database via the AEGIS G1-G7 firewall validator gates.

---

## Backend, Frontend Sync Live Desktop, Mobile and Web

### 1. Offline Queue Architecture (rusqlite)
- The Tauri desktop client maintains an offline-first telemetry queue using a local SQLite database file, accessed via the `rusqlite` crate.
- Every API telemetry event is appended to an append-only table `ai_telemetry_queue`.
- To prevent offline logs from being retroactively modified or omitted, each queue entry is cryptographically chained using a SHA-256 hash containing the previous entry's signature, timestamp, token count, and client-side status.
- When an active network connection is detected, the native thread retrieves the queued logs in FIFO order, batches them, and pushes them to the central hub. Successful sync updates prune the queue database.

### 2. Bearer Token Sync & Gateway Security
- All synchronization API communications with the centralized Axum sync hub (`server/`) require standardized Bearer token authentication containing the workstation signature.
- Requests pass through the hub's G1-G7 firewall validation gates:
  - **G1 (Access Gate):** Validates the Bearer token signature and matches it to the user's active session.
  - **G2 (Rate Limit Gate):** Verifies the request frequency against active network pool rules.
  - **G3 (Schema Validation Gate):** Strict JSON parsing ensures payload conformances.
  - **G4 (Clearance Validation Gate):** Verifies if the user holds `MonitorClearance::CONSUME_BUDGET` permissions.
  - **G5 (Cryptographic Integrity Gate):** Checks the hash chains of offline log payloads to ensure no data tampering has occurred.
  - **G6 (Anti-Replay Gate):** Ensures timestamps fall within a strict synchronization latency threshold.
  - **G7 (Anonymity/PII Guard):** Filters or anonymizes personal identifiers before saving metrics to the organizational ledger if cohort sizes are under the threshold of 5.

### 3. Conflict Resolution Strategy
- In the event of parallel sync uploads (e.g., from Web, Mobile, and Desktop clients simultaneously), the hub implements a last-write-wins (LWW) conflict strategy based on the client's cryptographically signed timestamp.
- If the token counts diverge or duplicate payload signatures are submitted, the hub discards duplicates and enforces the canonical transaction order defined by the client-generated hash chains.
- Budget quotas are managed server-side. If a client exceeds their weekly quota while offline, the hub marks the account as "budget-locked". Upon next sync, the hub signals the client, triggering the desktop native layer to set the local status to locked and immediately freeze the model usage.

### 4. SSE (Server-Sent Events) Channels & Network Pools
- The system establishes a persistent Server-Sent Events (SSE) connection channel between the sync hub and active clients (Tauri tray app, web page, or mobile dashboard).
- Real-time updates to department budgets, credit allocations (`MonitorClearance::ALLOCATE_CREDIT`), and session reset events (`MonitorClearance::RESET_TIMERS`) are broadcast over the SSE channel.
- Desktop clients utilize native connection pooling to reuse HTTP connections for sync uploads, while subscribing to the SSE stream on a background thread.
- Upon receiving a quota update or session reset event via SSE, the client UI instantly updates the floating HUD progress indicators.