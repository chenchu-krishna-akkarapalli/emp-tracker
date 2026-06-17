# Claude Code Playbook: Dockerized Online Sync Ecosystem

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Online Sync Ecosystem (Docker hub) |
| **Module ID** | `online-sync` |
| **Purpose** | Containerized online backbone — central DB, sync hub API, web edge — so every employee surface works over the network while desktop clients stay offline-resilient. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_ONLINE_SYNC_ECOSYSTEM.md` |
| **Compose** | `docker-compose.yml` · runbook: `DOCKER.md` |
| **Hub Source** | `server/src/main.rs` (Rust/axum) |
| **Deploy Assets** | `deploy/Dockerfile.server` · `deploy/Dockerfile.web` · `deploy/nginx.conf` · `deploy/postgres/init/01_init.sql` |
| **Permission Prefix** | inherits per-module `*Clearance::*` at the API boundary |

---

## Role

Senior Full Stack Platform Architect Team @.source_playbook/core_modules. Responsible for building and maintaining the containerized online sync backbone, ensuring full-fledged secure APIs, and coordinating hybrid sync architectures across Tauri Desktop, Mobile, and Web surfaces while upholding strict zero-trust security and data integrity principles.

---

## Clear Goals

1. **Hybrid Sync Architecture:** Establish a robust containerized online backbone featuring a central database (Postgres), sync hub API (axum/Rust), and web edge (nginx) to support seamless multi-surface synchronization.
2. **Zoho HRMS Sync Parity:** Replicate Zoho HRMS enterprise-grade synchronization behavior, keeping all client platforms (Desktop, Mobile, Web) in lockstep with secure real-time or offline-resilient sync.
3. **Zero-Trust Boundary Validation:** Re-host the identical AEGIS firewall gate pipeline (G1–G7) server-side, verifying rather than assuming client state.
4. **Append-Only Auditing:** Enforce strict immutable, cryptographically chained logs of all state modifications on the central DB.

---

## Constraints

* **Triggers:**
  - Loaded when any work touches `docker-compose.yml`, `deploy/`, `server/`, or online/sync behavior.
  - Loaded when any other module playbook requires pushing to the central database or syncing on reconnection.
* **Dependencies:** `rbac` (gate contract), AEGIS firewall (`.source_playbook/Middleware/plan.md`), and consumed by every module that syncs (`attendance`, `ai-monitoring`, `collaboration`, etc.).
* **AEGIS Firewall Parity:** The hub must enforce the same AEGIS gates as the Tauri IPC bridge.
* **Network Isolation:** Core data stores (Postgres, Redis, MinIO) live strictly on the `core` internal Docker network and are never exposed publicly; only the nginx edge on the `edge` network handles external requests.
* **Secret Management:** Every `change-me-dev-only` secret must be rotated before non-local deployment; the default demo seed `EMP-0001` must be removed.
* **Workstation Binding:** Session validation binds active session tokens to DPAPI-sealed (or OS keychain-sealed) machine fingerprints to prevent token hijacking.

---

## Success Criteria

1. **Topology Health:** `docker compose config --quiet` passes and services startup in dependency order (`postgres`, `redis`, `minio` healthy before the hub starts).
2. **API Readiness:** Hub `/healthz` and `/readyz` endpoints return successful status.
3. **Payload Sanitization:** Endpoint `/api/v1/sync/punch` rejects any payload violating G2 rules (envelope body size > 256 KB, batch size > 4096, future timestamps, or unknown fields).
4. **Append-Only Triggers:** Central DB database triggers block silent `UPDATE` or `DELETE` queries with exception errors.
5. **Session & Workstation Integrity:** Sync attempts with mismatched workstation fingerprints or stale nonces are blocked and logged.

---

## Task

* **Task 1: Micro-Component A — Compose Topology**
  * Status: ✅ Implemented
  * Focus: Internal/external network split, Docker configurations, volume mapping.
* **Task 2: Micro-Component B — Sync Hub API**
  * Status: ✅ Scaffolded
  * Focus: Axum server setup, endpoint validations, initial G1 & G2 gateway gates.
* **Task 3: Micro-Component C — Schema Bootstrap**
  * Status: ✅ Implemented
  * Focus: SQL init file, tables structure, triggers for append-only audit tracking.
* **Task 4: Micro-Component D — Client Sync Layer (Tauri)**
  * Status: ⏳ Next
  * Focus: Client offline queues, encrypted SQLite caching, sync state reconciliation.

---

## Steps

### Task 1: Micro-Component A — Compose Topology
1. Maintain `docker-compose.yml` with health-gated `depends_on` rules.
2. Establish and verify internal `core` and external `edge` networks.
3. Verify storage persistence using named Docker volumes.

### Task 2: Micro-Component B — Sync Hub API
1. Implement basic axum router in `server/src/main.rs`.
2. Configure G2 envelope gate checks on incoming sync payloads.
3. Integrate Redis-backed session verification (G1) and validation headers.
4. Future phases: Roll out G3 sanitizers, G5 RBAC checks, G6 rate limiting, and G7 cryptographic auditing.

### Task 3: Micro-Component C — Schema Bootstrap
1. Initialize the central Postgres storage via `deploy/postgres/init/01_init.sql`.
2. Bootstrap tables: `employees` (including `clearance_mask`), `sessions`, `punch_events`, and `audit_ledger`.
3. Apply DB triggers preventing `UPDATE` and `DELETE` on punch and audit ledgers.
4. Transition to versioned migrations (`sqlx::migrate`) as schema complexity increases.

### Task 4: Micro-Component D — Client Sync Layer (Tauri)
1. Write SQLite offline queueing mechanism inside `src-tauri` using `rusqlite`.
2. Capture modifications locally while offline, sign batches with the workstation signature, and persist.
3. Build network listener to trigger a batch upload to `/api/v1/sync/*` upon reconnection.
4. Map client frontend assets to the hub using `VITE_API_BASE_URL`.

---

## Rules

1. **No Frontend Trust:** The client applications (Web, Mobile, Desktop) are untrusted. Every synchronization packet must undergo G1–G7 verification.
2. **Immutable Audit Trail:** Once written to the database, a transaction must never be altered or deleted. Corrective adjustments require new, sequential entries.
3. **Least Privilege Sync:** Sync tasks must restrict database access scopes using the corresponding module prefix bitmasks (e.g. `Clearance::*` checks).
4. **Secure Defaults:** All configuration parameters must fallback to secure, air-gapped defaults unless explicitly set otherwise in production envs.

---

## Information

### Architecture Topology
```
[ CLIENTS ]                     [ EDGE ]              [ HUB ]                [ CORE STORES ]

Tauri desktop (offline queue) ─┐
                               ├──► nginx :80 ──► axum :8080 (AEGIS) ──► Postgres 16 (ledgers)
Browser SPA (online)          ─┘        │                │              Redis 7   (sessions)
                                   static SPA       gate pipeline       MinIO     (doc vault)
```

The system is split into two network zones:
- `edge` network: Handles web-to-server traffic. Served SPA static assets and proxies request payloads safely.
- `core` network: Internal-only channel connecting the axum hub to Postgres, Redis, and MinIO storage. No external service can communicate with these stores directly.

---

## Output

* **Primary Stack Orchestrator:** `docker-compose.yml`
* **Web Entry / Router Config:** `deploy/nginx.conf`
* **Rust Hub API:** `server/src/main.rs`
* **Database Init Schema:** `deploy/postgres/init/01_init.sql`
* **Deployment Blueprints:** `deploy/Dockerfile.server` & `deploy/Dockerfile.web`

---

## Backend, Frontend Sync Live Desktop, Mobile and Web

This section details the synchronization architecture required to sustain live state consistency across Tauri Desktop, Mobile applications, and Web surfaces.

### 1. Multi-Surface Synchronization Posture

| Surface | Sync Model | Data Store | Cryptographic Signatures |
|---|---|---|---|
| **Tauri Desktop** | Offline-First (Resilient) | Local Encrypted SQLite (`rusqlite`) | OS-level sealed machine key (DPAPI / SecretService) |
| **Mobile App** | Offline-First (Resilient) | Encrypted Local Cache | Hardware-bound keypair (Secure Enclave / KeyStore) |
| **Web Browser** | Online-First (Real-Time) | Volatile Session Cache / In-Memory | WebCrypto-generated ephemeral signatures |

### 2. Desktop & Mobile Offline Queue Architecture
* **Local Buffer Queue:** Local operations (such as attendance punches) are written directly to a local transaction log table in SQLite.
* **Payload Structure:** Each record receives an auto-incrementing local ID, a UUID, a UTC timestamp, the operation payload, a sequential nonce, and a cryptographic signature.
* **Automatic Flush Engine:** A background service in the native client monitors connection states. When the network becomes active:
  1. The client retrieves the oldest un-synced batch (up to 4096 records).
  2. The batch is wrapped in a G2 envelope containing the client's current session token and workstation fingerprint.
  3. The batch is POSTed to the hub's sync API.
  4. On a successful `200 OK` response, the local records are marked as synced.

### 3. Web & Real-Time Client Path
* **Bypassing Persistent Queue:** Unlike native clients, the Web SPA writes directly to the network. If the connection fails, the operation is rejected immediately (UI displays offline warning).
* **Bearer Token Sync:** Session persistence relies on secure, HttpOnly, SameSite=Strict cookies coupled with short-lived bearer tokens stored in memory.

### 4. Conflict Resolution & Deterministic Merge Engine
* **No Last-Write-Wins (LWW) Blindly:** To combat clock skew, all operations are structured as state-independent mutations (append-only ledger entries).
* **Deterministic Sequencing:** If two updates conflict:
  - Sequence order is resolved using a combination of the client-side cryptographic timestamp, the batch transaction sequence, and the hub registration arrival time.
  - Inconsistent clock offsets (e.g. client time set in the future) are rejected by Gate G2.
* **Conflict Resolution Strategy:**
  1. **Ledger Reconciliation:** Divergent timelines are processed as distinct audit events. The server recalculates the final state by executing ledger transactions in strict sequence.
  2. **Audit Chaining:** Each ledger entry contains a back-hash to the previous record's SHA-256 hash. Any attempt to insert an event out-of-order breaks the chain validation, raising an immediate security alert.

### 5. G1–G7 Firewall Validation Gates
Every sync payload must pass through the hub-level firewall:
* **G0 (Edge Nginx):** Strips unsafe headers, enforces payload size limits, and terminates TLS.
* **G1 (Session & Fingerprint):** Validates the session token in Redis and verifies that the workstation fingerprint matches the active session configuration.
* **G2 (Envelope Validation):** Asserts the batch envelope meets limits (body size ≤ 256 KB, batch length ≤ 4096, timestamps within acceptable drift window).
* **G3 (Sanitization):** Parses JSON payloads with a strict schema, scrubbing input strings for injection patterns.
* **G4 (PII Gates):** Automatically identifies and encrypts sensitive fields before persisting to the DB.
* **G5 (RBAC Clearance):** Decodes employee permission bitmasks (`clearance_mask`) to verify authorization for the operation.
* **G6 (Token Bucket):** Evaluates client/session rate limits via Redis to prevent DoS attempts.
* **G7 (Immutable Write):** Appends the entries to the Postgres database, triggering the audit ledger verification.

### 6. Live SSE & Network Pool Allocation
* **SSE Channels:** The hub maintains persistent Server-Sent Events (SSE) connections for active clients to broadcast real-time configurations, security revocation events, and sync confirmations.
* **Database Connection Pools:** The axum hub isolates database operations using a pool size cap (via `sqlx::PgPool`) to prevent network spikes from exhausting resources during bulk flushes.
