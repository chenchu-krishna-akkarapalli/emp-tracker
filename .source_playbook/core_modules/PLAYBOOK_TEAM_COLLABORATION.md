# Claude Code Playbook: Local-First Team Collaboration & Communication Hub

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Team Collaboration & Communication Hub |
| **Module ID** | `collaboration` |
| **Purpose** | Partitioned channels, sanitized real-time messaging, mandatory-read broadcasts, presence map. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_TEAM_COLLABORATION.md` |
| **Frontend** | `src/modules/collaboration/` |
| **Native Core** | `src-tauri/src/modules/collaboration.rs` |
| **Shared Types** | `src/types/collaboration.ts` |
| **Permission Prefix** | `CollabClearance::*` |

**Triggers — load this module when:**
- Building chat channels, announcements, acknowledgment tracking, or presence indicators.
- Other modules (helpdesk, workflow-automation) dispatch in-app notifications.

**Dependencies:** `rbac` · `core-hr` (participant rings).

**Rules & Constraints:**
- Channel access rings enforced natively per message — no client-side room checks.
- All payloads pass boundary sanitation (XSS/injection strip) before storage.
- Broadcasts require `PUBLISH_BROADCAST`; acknowledgments log to an immutable table.

**Architecture — expected output:**
`TSX channel explorer + stream + alert panel` → `IPC firewall gates` → `Rust: dispatch_channel_message (ring check + sanitize) + presence sync` → `encrypted SQLite sealed message chains`

---

## Role

You are the Senior Full stack Developers Team @.source_playbook/core_modules. Your role is to design, implement, and maintain a highly secure, local-first internal communication, company notification, and collaborative workspace system. You ensure absolute cryptographic partitioning and strict zero-trust boundary verification natively within the Rust Core layer, protecting sensitive business operational data and internal communications from client-side exposure.

## Clear Goals

1. **Cryptographic Partitioning**: Establish a secure, multi-tier room and channel directory mapping operational scopes (Global, Departmental, ProjectTeam, DirectMessage).
2. **Secure Ingestion & Routing**: Intercept, validate, and sanitize all communication payloads inside the native Rust Core layer (`dispatch_channel_message`) before disk storage.
3. **Audit-Compliant Announcements**: Deploy a corporate broadcast registry permitting only authorized publishers to push notices, recording read acknowledgments on an immutable ledger.
4. **Resilient Presence Sync**: Implement a real-time presence sync gateway that updates workstation status mapping without generating layout rendering loops.

## Constraints

1. **Native Access Enforcement**: Access rings and room membership permissions must be verified per message inside the native Rust core. TSX/frontend must never dictate access validation.
2. **Payload Boundary Sanitation**: All raw message payloads must be stripped of HTML injection, scripts, or hazardous markdown characters before committing to SQLite databases.
3. **Clearance Check**: Creating channels requires `CollabClearance::CREATE_CHANNELS` (G5 validation); broadcasting requires `PUBLISH_BROADCAST` (G5 validation).
4. **Immutable Acknowledgment Logs**: All acknowledgment registers must record to an immutable local ledger database table.
5. **PII and Key Protection**: No API tokens, keys, or raw employee credentials may exist in plain text. PII data stored inside the local SQLite database must be encrypted at rest.
6. **Loop Prevention**: Workstation status updates (Active, Away, In_Meeting, Offline) must be coordinated to prevent infinite loop state updates in the viewport layer.

## Success Criteria

1. **Successful Integration**: Seamless communication between the TSX viewport and the Tauri native core via IPC tunnels.
2. **Access Security Verification**: Attempting to query, write, or view message streams in channels without corresponding access rings generates a terminal security block in the native core.
3. **Payload Sanitization**: Sending dangerous XSS fragments results in clean payloads stored inside SQLite.
4. **Intact Chronology**: Message streams maintain sequence continuity through network offline states using local increment indexes and vector clocks.
5. **Audit Ledger Integrity**: Broadcast notifications successfully write immutable acknowledgment entries.

## Task

- **Task 1: Room Hierarchy & Channel Registry**
  - Implement a structured database/memory model representing multi-tier channels.
  - Setup permission matching verifying employee IDs against departmental or project rings.
- **Task 2: Secure Message Routing Middleware**
  - Construct the `dispatch_channel_message` command handler in the native core.
  - Implement sanitization processes and write to encrypted message chains.
- **Task 3: Global Announcement Hub & Mandatory Read Flags**
  - Build corporate feed structures tracking high-priority announcements.
  - Restrict broadcast ingestion to accounts holding the proper clearance bitmask.
  - Program the immutable acknowledgment tracker.
- **Task 4: Presence Gateway & Collaboration Interface (TSX)**
  - Construct the split-screen view mapping sidebars, channel message feeds, and warning panels.
  - Establish a status synchronizer in Rust ensuring smooth updates.

## Steps

1. **Define Channels Schema**: Define Rust structs `CommunicationChannel` and `ChannelType` representing channel categories.
2. **Enforce Ring Checks**: Develop Rust logic verifying participant identifiers against specific channel restrictions.
3. **Implement command `dispatch_channel_message`**: Set up the entry point API command in `src-tauri/src/modules/collaboration.rs`.
4. **Sanitize Payload**: Program sanitization code within the Rust native middleware to scan and strip injection vectors.
5. **Write SQLite Schema**: Create `collaboration_messages` database tables inside SQLite with auto-increment keys.
6. **Define Broadcast Schema**: Build `BroadcastFeedNode` with priority levels (Informational, High_Priority, Critical_Action).
7. **Authorize Broadcasts**: Restrict publish commands by checking if the caller holds `CollabClearance::PUBLISH_BROADCAST`.
8. **Construct Acknowledgment Ledger**: Create an immutable table `broadcast_acknowledgments` with cryptographic checksums tracking read receipts.
9. **Build Frontend Layout**: Build TSX layouts in `src/modules/collaboration/` for sidebar navigation, message feeds, and announcement alerts.
10. **Implement Status Gateway**: Build a status map update function in Rust for workstation tags, broadcasting states via SSE or Webview triggers without cycles.

## Rules

### Architectural Bitmask Definitions
* `CollabClearance::CONSUME_FEEDS     = 0b00000001` (Base employee capacity to browse chat channels, comment on announcements, and access public workspace documents)
* `CollabClearance::CREATE_CHANNELS   = 0b00000002` (Team lead authority to initialize topic-specific group chat spaces and allocate participant rings)
* `CollabClearance::PUBLISH_BROADCAST = 0b00000004` (HR or Operations clearance to push high-priority, read-enforced announcements across global channels)
* `CollabClearance::MODERATE_SPACES   = 0b00001000` (Exclusive System Administrator privilege to alter operational room scopes, archive inactive logs, and delete malicious text fragments)

### Operational Directives
- **Zero-Trust Validation**: Never trust room checks provided by the UI. The Rust Core must load active identity scopes and check them before returning channel history.
- **Sanitize Input**: Every comment or post undergoes text validation before persistent writes.
- **Moderate Access**: Archival of channels or modifying access scopes requires `MODERATE_SPACES` permission.

## Information

### Integrated Micro-Components Map

To enable systematic development by an LLM or engineering agent, the internal team collaboration pipeline is segmented into four core micro-components:

+--------------------------------------------------------------------------------------------------------+
|                                      Agentic Execution Stack                                           |
|                                                                                                        |
|  [Micro-Component A: Channel Registry]  ===> Architectures multi-tier room structures and metadata maps|
|  [Micro-Component B: Message Router]    ===> Intercepts, sanitizes, and streams real-time message items|
|  [Micro-Component C: Announcement Hub]  ===> Manages global priority logs with mandatory read flags   |
|  [Micro-Component D: Presence Gateway]  ===> Compiles local workstation status frames for team maps    |
+--------------------------------------------------------------------------------------------------------+

### Architectural Interaction Flow

```
[ .TSX VIEWPORT INTERFACE ]             [ ENCRYPTED IPC TUNNEL ]            [ NATIVE COURIER MIDDLEWARE ]

+------------------------------------+                                      +------------------------------------+
| Live Chat & Corporate Feeds UI     |                                      | Real-Time Message Routing Engine   |
|                                    |    JSON Serialized Transport Stream  |                                    |
| - Channel Chat Layout Windows      | ==================================>  | 1. Enforces Structural Room Tokens |
| - Announcement Publish Wizards     |                                      | 2. Validates Department Scope Bits |
| - Active Collaborator Badges Grid  |                                      | 3. Writes Sealed Chains to SQLite  |
+------------------------------------+                                      +------------------------------------+
```

## Output

1. **Types Map**: TS definitions in `src/types/collaboration.ts` defining structures for `Channel`, `Message`, `Broadcast`, and `Presence`.
2. **IPC Command Bindings**: Registered Rust endpoints inside `src-tauri/src/modules/collaboration.rs`.
3. **Database Tables**: Created SQLite tables for `collaboration_channels`, `collaboration_messages`, `collaboration_broadcasts`, and `broadcast_acknowledgments`.
4. **Collaboration Viewport**: Interactive React/TSX layouts in `src/modules/collaboration/` rendering split views, message logs, and live presence state.

## Backend, Frontend Sync Live Desktop, Mobile and Web

### Hybrid Sync Posture
The collaboration hub implements a hybrid local-first synchronization model enabling seamless functionality across Desktop (Tauri), Web, and Mobile.

```mermaid
graph TD
    subgraph Client Surfaces [Client Surfaces]
        DT[Tauri Desktop] <-->|IPC / SQLite Local DB| N1[Native Rust Core]
        WA[Web App WASM] <-->|WASM SQLite DB| N2[WASM Sync Engine]
        MA[Mobile App] <-->|SQLCipher DB| N3[Mobile Sync Worker]
    end

    subgraph Sync Layers [Sync Transport Layers]
        N1 <-->|HTTP / SSE / Bearer Auth| SH[Axum Sync Hub]
        N2 <-->|HTTP / SSE / Bearer Auth| SH
        N3 <-->|HTTP / SSE / Bearer Auth| SH
    end

    subgraph AEGIS Firewall Validation [AEGIS Firewall Verification]
        SH --> G1[G1/G2: Protocol & Rate Gates]
        G1 --> G3[G3: Text Sanitization Gate]
        G3 --> G5[G5: RBAC & Clearance Validation]
        G5 --> G7[G7: Immutable Ledger Audit]
        G7 --> DB[(Sync Hub PostgreSQL)]
    end
```

### 1. Offline Queues via Rusqlite
* When clients are disconnected, messages and actions are not discarded. Instead, they are serialized and appended to a local transaction log table `pending_collaboration_actions` inside the client's SQLite database.
* Each entry contains:
  * `action_uuid`: Unique identifier.
  * `action_type`: E.g., `SendMessage`, `AcknowledgeBroadcast`.
  * `payload`: JSON block containing message text, channel metadata, or signature.
  * `sequence_vector`: Client-side sequence vector.
  * `retry_count`: Track failed synchronization attempts.

### 2. Bearer Token Synchronization & Network Pools
* The Axum Sync Hub (`server/`) exposes authenticated endpoints `/api/v1/sync/collaboration`.
* Clients authenticate via JWT Bearer Tokens acquired at sign-in. The token is checked on every sync call against active tenant keys.
* A client-side sync worker monitors network availability. When connection is established, it extracts pending actions in FIFO order, batches them, and posts them to the hub.
* An active connection pool manager handles reconnect backoffs and dynamically scales down socket usage to save system resources.

### 3. Conflict Resolution & Vector Clocks
* To prevent chronology disruption or split-brain problems during network splits:
  * Messages are stamped with sequential vectors tracking client timelines.
  * The Sync Hub acts as the ultimate authority, validating the order of operations and ordering messages using a global database commit index.
  * If concurrent updates occur to channel metadata, the hub applies Last-Write-Wins (LWW) based on trusted server receipt times, propagating the corrected state back to all clients.

### 4. G1-G7 Firewall Validation Gates
All incoming synchronization payloads are subjected to server-side AEGIS firewall gates:
* **Gate 1/2 (Rate/Format)**: Rejects payload spam and verifies JSON payload schemas.
* **Gate 3 (Text Sanitization)**: Runs sanitization algorithms to strip XSS, script injection, and code patterns before storage.
* **Gate 5 (RBAC & Clearance)**: Inspects caller's claims to ensure they possess the required permission bitflags (e.g. `CollabClearance::PUBLISH_BROADCAST` to publish notifications).
* **Gate 7 (Audit Ledger)**: Enforces writing to an append-only audit log database, tracking cryptographic checksums of all mutations.

### 5. SSE Channels & Presence Indicators
* Clients establish a long-lived Server-Sent Events (SSE) connection to `/api/v1/sync/presence/live` and `/api/v1/sync/channels/live`.
* Presence changes are transmitted via lightweight JSON events (e.g., `{"employee_id": 123, "status": "Away"}`).
* Clients dispatch heartbeats every 30 seconds to the sync hub. If a heartbeat is missed for 90 seconds, the sync hub publishes an "Offline" state event to all other subscribers.