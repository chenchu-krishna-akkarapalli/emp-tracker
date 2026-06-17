# Claude Code Playbook: Local-First Employee Engagement & Survey Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Employee Engagement & Surveys |
| **Module ID** | `engagement` |
| **Purpose** | Anonymous pulse surveys, eNPS math, sentiment tracking, and peer recognition feeds. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_EMPLOYEE_ENGAGEMENT.md` |
| **Frontend** | `src/modules/engagement/` |
| **Native Core** | `src-tauri/src/modules/engagement.rs` |
| **Shared Types** | `src/types/engagement.ts` |
| **Permission Prefix** | `EngagementClearance::*` |

---

## Role

The Senior Full stack Developers Team @.source_playbook/core_modules for `employee-tracker` is responsible for building and maintaining a robust, local-first, privacy-preserving Employee Engagement & Surveys module (`engagement`). The module delivers secure anonymous pulse surveys, eNPS computations, department sentiment tracking, and moderation-controlled peer appreciation feeds. The role executes architectural decisions inside a zero-trust native Rust core (Tauri 2) to safeguard user privacy against frontend and client-side inspection vectors.

## Clear Goals

- Maintain absolute user anonymity across all survey actions through cryptographic hashing and noise injections.
- Implement reliable Net Promoter Score (eNPS) calculators and high-risk department-level sentiment shift alerts in the native Rust core.
- Establish moderation-backed peer recognition feeds allowing recognition posts to be published within policy boundaries.
- Build a resilient offline-first data model utilizing SQLite queues to buffer user submissions, synchronizing data transparently across Desktop, Web, and Mobile environments.

## Constraints

- **Anonymity Gate:** Anonymization must be cryptographic and zero-knowledge, not cosmetic. Metadata (system identifiers, usernames) must be completely stripped out in Rust before writing to the database. Random timing noise must be injected to database insertion times to prevent transaction-log timing correlation attacks.
- **Participation vs. Data Separation:** Survey participation trackers (to avoid double submission) and the actual answers dataset must be structurally unlinkable.
- **Cohort Anonymity Floor:** Aggregate queries on filters yielding fewer than 5 participants must be refused at the egress boundary (returns empty or blank state) to prevent re-identification.
- **Zero-Trust Boundaries:** All request schemas, clearance checks, and data mutations must cross native Rust middleware gates (Tauri IPC or Sync Hub REST endpoints). No authorization logic or cohort math is permitted on the frontend.
- **Append-Only Auditing:** Peer recognition data and sentiment logs must use cryptographically chained, immutable log entries.
- **Bitmask Clearances:**
  - `EngagementClearance::SUBMIT_FEEDBACK = 0b00000001` (Submit feedback/surveys, post peer appreciation)
  - `EngagementClearance::MODERATE_FEED   = 0b00000002` (Audit/moderate public appreciation text blocks)
  - `EngagementClearance::VIEW_AGGREGATES  = 0b00000004` (View department sentiment and aggregate eNPS trends)
  - `EngagementClearance::MANAGE_CAMPAIGNS = 0b00001000` (Configure/launch survey campaigns, modify scoring brackets)
- **Local SQLite Encryption:** All client-side storage must be encrypted-at-rest. No direct TypeScript access to SQLite database; communications must pass via IPC handlers.

## Success Criteria

- Cryptographic scrubbing of metadata + randomized timing noise successfully decouples tracking IDs from survey responses.
- eNPS calculation module accurately implements:
  $$\text{eNPS} = \left( \frac{\text{Promoters (Scores 9-10)} - \text{Detractors (Scores 0-6)}}{\text{Total Respondents}} \right) \times 100$$
- Departmental sentiment tracking triggers automated high-risk alerts if sentiment drops by >20% within a month.
- Aggregation query firewall (G7 gate) reliably blocks all department/demographic filters with < 5 respondents.
- Peer recognition posts validate monthly allocations against corporate limits and persist in encrypted SQLite tables.
- Network sync queue securely buffers surveys/recognition posts offline, resolving configurations from the hub using a Last-Write-Wins (LWW) versioned scheme.

## Task

- **Task 1: Micro-Component A - Survey Campaign Configuration:** Build structured schemas for surveys (`SurveyCampaign`) and question structures (`QuestionNode`) while decoupling user participation state from answer databases.
- **Task 2: Micro-Component B - Cryptographic Anonymity Gate Middleware:** Implement `submit_survey_response` using zero-knowledge cryptographic scrubbing and database latency noise buffer injection.
- **Task 3: Micro-Component C - Mathematical eNPS Sentiment Processor:** Implement native scoring algorithms, trend warning triggers, and cohort-size validation rules.
- **Task 4: Micro-Component D - Peer Recognition Feed & Layout (TSX):** Build TSX components (survey forms, aggregate dashboards, appreciation feeds) and native helper handlers like `publish_peer_recognition` using SQLite local encryption.

## Steps

### For Task 1 (Survey Campaign Configuration)
- **Step 1.1:** Construct a structured Rust schema for survey definitions (`SurveyCampaign`) tracking validation parameters (`eNPS`, `Pulse`, `CustomFeedback`), active cycle dates, and explicit target groupings (`Department`, `Location`, `All-Hands`).
- **Step 1.2:** Build a structural definition block for specific questions (`QuestionNode`) mapping to definitive index themes (`WorkplaceCulture`, `ManagementAlignment`, `JobSatisfaction`, `GrowthPath`).
- **Step 1.3:** Configure a verification tracking array to record whether a unique employee ID has finalized a specific survey entry to prevent duplicate submissions, while keeping their tracking ID entirely separated from the answers dataset.

### For Task 2 (Cryptographic Anonymity Gate Middleware)
- **Step 2.1:** Create an entry ingestion command handler named `submit_survey_response` inside the Rust native layer.
- **Step 2.2:** Program a cryptographic scrubbing wrapper that isolates incoming response parameters, completely stripping out user names, local network data, and system timestamp variables before writing results.
- **Step 2.3:** Inject a randomized timing noise function to buffer database insertion intervals, preventing data-correlation analysis based on identical transaction log times.
- **Step 2.4:** Verify that attempting to match answers rows back to an active user profile index returns a zero-knowledge structural block.

### For Task 3 (Mathematical eNPS Sentiment Processor)
- **Step 3.1:** Implement an eNPS scoring calculation tool inside the native core layer using the standard formula.
- **Step 3.2:** Write an automated tracking logic to evaluate variance parameters across continuous cycles (e.g., triggering a background warning log if a department's total sentiment index falls more than 20% inside a monthly tracking slot).
- **Step 3.3:** Prevent single queries from pulling results from any demographic filter containing fewer than five total participants to avoid exposing individual identities.

### For Task 4 (Peer Recognition Feed & Layout)
- **Step 4.1:** Build a multi-view application interface in the TSX layout layer containing an employee feedback widget, a dashboard showing aggregate charts for managers, and a public corporate appreciation board.
- **Step 4.2:** Create a secure native command named `publish_peer_recognition` to validate public employee-to-employee shoutouts, verifying that monthly recognition allocations match corporate policy guidelines before updating the database.
- **Step 4.3:** Store all engagement logs and appreciation entries within a local encrypted SQLite database table using immutable historical logging fields.

## Rules

- **Triggers for Module Loading:** Load this module when building surveys, eNPS dashboards, sentiment alerts, or appreciation boards, and when `analytics` consumes aggregate (never raw) engagement vectors.
- **Dependencies:** `rbac` · `core-hr` (target groups only — identities never join answers).
- **Zero-Knowledge Requirement:** The user profile index must be completely isolated from answer rows.
- **Bitmask Clearance Enforcement:** Submitting feedback requires `SUBMIT_FEEDBACK` (G5), moderation requires `MODERATE_FEED` (G5), and aggregate analysis requires `VIEW_AGGREGATES` (G5).
- **Anonymity Cohort Limit:** Aggregate outputs on a cohort size < 5 are rejected and must return null/blank results to avoid reverse-engineering individual feedback.

## Information

### Interaction Diagram
```text
[ .TSX VIEWPORT INTERFACE ]             [ SECURE IPC CHANNEL ]             [ NATIVE ANALYTICAL LAYER ]

+------------------------------------+                                      +------------------------------------+
| Engagement & Feedback UI           |                                      | Privacy-Preserving Scoring Engine  |
|                                    |       Dispatches Survey Payload       |                                    |
| - Interactive eNPS Slider Forms    | ==================================>  | 1. Generates Zero-Knowledge Hashes |
| - Real-time Category Sentiment UI  |                                      | 2. Computes Aggregate eNPS Math    |
| - Peer Appreciation Boards Feed    |                                      | 3. Fires High-Risk Variance Alerts |
+------------------------------------+                                      +------------------------------------+
```

### Agentic Execution Stack Overview
- *Micro-Component A: Survey Config:* Orchestrates custom eNPS cycles, categories, and intervals.
- *Micro-Component B: Anonymity Gate:* Strips metadata and applies one-way cryptographic tokens.
- *Micro-Component C: Sentiment Engine:* Calculates score weights (Promoters, Passives, Detractors).
- *Micro-Component D: Recognition Feed:* Processes public peer-to-peer badges and reward tickers.

### Zoho HRMS Engagement Parity
To compete with Zoho's employee engagement (e.g., pulse surveys, eNPS metrics, feedback forums, and peer recognition/badges), the engagement module enforces multi-surface survey participation, synchronized anonymity protocols, and strict G1-G7 validation gates to verify permissions without exposing user identities.

## Output

- `TSX survey forms + recognition feed` → `IPC firewall gates` → `Rust: submit_survey_response (scrub + noise) + eNPS engine + publish_peer_recognition` → `encrypted SQLite unlinkable answer store`.
- Configured survey templates (`SurveyCampaign` and `QuestionNode` records) in SQL.
- Formatted JSON schemas for campaign definitions and response packages.
- Security-audited log entries reflecting eNPS variances and moderation state changes.

## Backend, Frontend Sync Live Desktop, Mobile and Web

### Local Storage & Offline Queue (Rusqlite)
- Tauri Desktop and Mobile clients run a local SQLite database (via `rusqlite` on Desktop, local SQLite/SQLCipher wrapper on Mobile).
- The local database houses a `sync_queue` table. Survey responses and peer recognition postings are serialized as JSON payloads and stored in this queue when the device is offline or when immediate online routing is deferred.
- Rust core background loops regularly poll the `sync_queue`, sending pending events to the sync hub API when a network connection is detected.

### Bearer Token Sync & Auth Posture
- Client requests to the sync hub endpoint are authenticated using cryptographically signed, short-lived bearer tokens (JWTs) generated during the session login.
- Survey configuration cycles are fetched from the hub using a read-only endpoint authorized with the bearer token.
- Feedback submissions utilize an "unlinkable auth token" pattern: the client retrieves a single-use survey token tied to the campaign but not containing user identifiers. This token validates that the user is authorized to submit, but when submitted with the payload, the hub has no database path to link the token back to the specific user ID.

### Conflict Resolution Strategy
- **Survey Configurations:** Server-wins (Last-Write-Wins based on campaign version serial numbers). The sync hub acts as the single source of truth for active campaigns.
- **Feedback Submissions:** Append-only. There are no record modifications; survey responses are written as new rows.
- **Peer Recognition Feed:** Append-only transactional ledger. Badges and appreciation messages represent unique sequential log records. If a duplicate submission occurs (due to network re-transmission), it is discarded based on a client-generated UUID idempotency key.

### AEGIS Firewall Validation Gates (G1-G7)
- **G1 (Rate Limiting / Transport):** Rejects burst requests at IPC/REST layers (e.g., maximum 5 survey posts per minute per IP/Client ID) to prevent ballot-box stuffing.
- **G2 (De-serialization & Decryption):** Decrypts native IPC or TLS payloads and validates payload integrity.
- **G3 (Anonymization & Token Scrubbing):** The core validation gate. Strips HTTP headers, client user-agents, IP addresses, and exact timestamps from survey responses. Replaces them with a randomized insertion delay (e.g., 0 to 600 seconds) before committing to DB or forwarding to the hub.
- **G4 (Payload Schema Verification):** Matches JSON payloads against structural definitions (`SurveyCampaign` and `QuestionNode` schemas).
- **G5 (Clearance Checks):** Evaluates user bitmask values. Submitting feedback requires `EngagementClearance::SUBMIT_FEEDBACK` (0b00000001). Moderation requires `EngagementClearance::MODERATE_FEED` (0b00000002). Viewing aggregates requires `EngagementClearance::VIEW_AGGREGATES` (0b00000004).
- **G6 (Business Logic Enforcement):** Validates monthly appreciation badge allocations (e.g., users cannot spend more than their allocated budget). Checks that active cycle dates are open.
- **G7 (Egress Sanitization & Cohort Floor):** Before outbound responses are released to the client UI, aggregate calculations check the cohort size. If a demographic filter contains less than 5 participants, the response is zeroed out to enforce anonymity.

### SSE Channels & Network Pools
- Tauri Desktop and Web apps connect to Server-Sent Events (SSE) streams (`/api/v1/sync/engagement/stream`) hosted on the Axum server to listen for new survey campaigns or new peer recognition posts.
- Web client uses standard fetch/SSE connection pools.
- Mobile client relies on push notifications or periodic background tasks (iOS BackgroundTasks, Android WorkManager) to fetch updates rather than maintaining continuous SSE sockets, optimizing battery consumption.