# Claude Code Playbook: Local-First Performance Management & Appraisal Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Performance Management & Appraisals |
| **Module ID** | `performance` |
| **Purpose** | KRAs, SMART goals, anonymous 360° feedback, appraisal normalization, and 9-box talent grids. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_PERFORMANCE_MANAGEMENT.md` |
| **Frontend** | `src/modules/performance/` |
| **Native Core** | `src-tauri/src/modules/performance.rs` |
| **Shared Types** | `src/types/performance.ts` |
| **Permission Prefix** | `PerfClearance::*` |

**Triggers — load this module when:**
- Implementing reviews, goal tracking, 360° loops, skill matrices, or the 9-box canvas.
- `compensation` requests appraisal outputs for hike proposals, or `okr`/`lms` link goals and skills.

**Dependencies:** `rbac` · `core-hr` · `okr` (goal alignment) · `lms` (skill records) · feeds `compensation`.

**Rules & Constraints:**
- Score aggregation, weightages, and normalization run in Rust — no frontend math.
- 360° feedback is anonymized via verification hashes before storage.
- Reviews can't close while mandatory multi-rater slots are unsubmitted; locked appraisals are immutable.

**Architecture — expected output:**
`TSX check-in console + 9-box plot` → `IPC firewall gates` → `Rust: submit_peer_feedback (hash-anonymized) + finalize_appraisal_rating (weighted normalization)` → `encrypted SQLite appraisal ledger`

---

## Role
The Senior Full-Stack Development Team manages the performance evaluation architecture within the `employee-tracker` application. Operating as platform architects, their responsibility is to enforce absolute data integrity, cryptographic anonymity, and high-precision evaluation rules at the native Rust Core layer, ensuring client surfaces (desktop, mobile, website) act solely as interfaces for secure IPC commands.

## Clear Goals
- **Competency Foundation**: Define and manage Departmental/Designation-level KRAs, SMART Goals, and employee Skill Set request matrices.
- **Bi-Directional 360° Appraisal**: Provide secure multi-rater feedback (Self, Peer, Subordinate, Manager) while protecting evaluator identity via cryptographic hashes.
- **Mathematical Precision**: Compute all year-end scores, goal weightages ($0.00 \text{ to } 100.00$), and normalization formulas exclusively in the Rust Core.
- **Grid Visualization**: Deliver a responsive 9-Box Performance/Potential canvas using TSX types bound strictly to backend schemas.

## Constraints
- Score aggregation, weightages, and normalization run in Rust — no frontend math.
- 360° feedback is anonymized via verification hashes before storage.
- Reviews can't close while mandatory multi-rater slots are unsubmitted; locked appraisals are immutable.
- Bitmask permissions (`PerfClearance::*`) must be strictly checked before execution:
  - `PerfClearance::SUBMIT_SELF_DATA  = 0b00000001` (Employee capability to log self-appraisals, set personal goals, and request skill upgrades)
  - `PerfClearance::PROVIDE_FEEDBACK  = 0b00000010` (Peer or subordinate capacity to submit anonymous or multi-rater reviews)
  - `PerfClearance::EXECUTE_APPRAISAL = 0b00000100` (Reporting manager authorization to assign final ratings and lock reviews)
  - `PerfClearance::CALIBRATE_MATRIX  = 0b00001000` (HR Admin privilege to configure global timelines, weightage rules, and run 9-box normalization plots)
- Zero-Trust boundary: every client request crosses native Rust middleware gates via IPC or secure sync APIs before execution.
- AEGIS Firewall Constraints: submitting feedback requires `PerfClearance::PROVIDE_FEEDBACK` (G5 firewall gate), completing appraisals requires `EXECUTE_APPRAISAL` (G5), and running calibrations requires `CALIBRATE_MATRIX` (G5), with all results written to the G7 audit ledger.
- PII fields must not leave the local database unencrypted, and peer feedback must be stripped of author names and replaced with verification hashes.

## Success Criteria
- Rust unit tests confirm performance rating aggregation contains no floating-point rounding errors.
- Cryptographic hash verification prevents the tracing of peer feedback back to the originator.
- The G1-G7 firewall blocks any unauthorized IPC requests lacking matching `PerfClearance` bitmasks.
- Safe type sharing between React 19 and Tauri 2 is fully operational with zero manual type overrides.
- The 9-Box grid correctly maps normalized coordinates derived exclusively from native core values.

## Task
- **Task 1: Micro-Component A - Competency Core (KRAs, Goals, & Skill Sets)**:
  - **Action:** Build a structural Rust schema for performance targets (`GoalRecord`) featuring parameters for target dates, priority levels, mathematical weightages ($0.00 \text{ to } 100.00$), and completion percentages.
  - **Action:** Define structural entities for Key Result Areas (`KRARecord`) linked directly to unique organizational designations or department rows.
  - **Action:** Implement an interactive skill assignment node (`SkillSetRecord`) that maps competencies to workers and supports an update request flow where employees upload completion files to be reviewed by their manager.
- **Task 2: Micro-Component B - Multi-Rater Matrix (360-Degree Feedback Loops)**:
  - **Action:** Program a multi-source review system supporting distinct evaluator assignments (Self, Reporting Manager, Peers, Subordinates).
  - **Action:** Build a cryptographic data protection step inside the feedback collection logic to strip author names and replace them with verification hashes, encouraging honest feedback while maintaining security.
  - **Action:** Create an entry validator function named `submit_peer_feedback` to confirm that an evaluator's identity matches an active appraisal cycle slot before saving data rows.
- **Task 3: Micro-Component C - Appraisal Aggregation & Normalization Middleware**:
  - **Action:** Construct a core transaction module named `finalize_appraisal_rating` inside the Rust native layer.
  - **Action:** Program a continuous evaluation formula that aggregates monthly or quarterly goal and KRA checks into a single year-end appraisal score matrix.
  - **Action:** Write an automated normalization check that blocks managers from closing a review loop if any mandatory prerequisite multi-rater feedback slots are left unsubmitted.
  - **Verification:** Assert that final performance score calculations apply the precise mathematical weightages configured by HR Admins without rounding errors.
- **Task 4: Micro-Component D - 9-Box Model & Skill Matrix Visualization Engine (TSX)**:
  - **Action:** Build a dashboard view in the TSX layer containing a continuous check-in console, a multi-rater review pane, a talent skill matrix lookup, and an interactive 9-box performance vs. potential matrix plot.
  - **Action:** Map computed appraisal statistics directly to coordinate blocks within a grid framework to render the 9-Box visual canvas cleanly.
  - **Action:** Configure complete type safety using automated compiler binding bridges, ensuring frontend appraisal data structures synchronize seamlessly with your native Rust verification core.

## Steps
1. **Initialize Rust Models**: Set up structs `GoalRecord`, `KRARecord`, and `SkillSetRecord` in `src-tauri/src/modules/performance.rs`.
2. **Setup Clearance Bitmasks**: Declare the `PerfClearance` bitmask flags and tie them to RBAC checking macros.
3. **Anonymization Logic**: Code helper functions using cryptographically secure hashing (e.g., SHA-256) to convert peer reviewer IDs and cycle IDs into irreversible verification hashes.
4. **Validation Endpoint**: Write a command validator to inspect active appraisal slots prior to accepting multi-rater submissions.
5. **Score Aggregation Implementation**: Code the `finalize_appraisal_rating` routine in Rust using precise decimal types (e.g., `rust_decimal` or custom fractional logic) to prevent precision loss.
6. **Closing Gates Verification**: Write checks that scan SQLite table states to confirm that all mandatory peer feedback slots for an appraisal are satisfied before final lock.
7. **Type Generation**: Export TS mappings for the performance structs to `src/types/performance.ts` using Tauri's TS generator.
8. **UI Construction**: Design the React check-in dashboard, KRA tracker, peer feedback submitter, and CSS Grid-based 9-Box plot.

## Rules
- All numeric appraisals, normalization curves, and weighted score sums must be evaluated inside the Rust core.
- Cryptographic hash conversion of feedback source IDs must take place on the native layer before DB commits.
- Appraisals in the `Locked` or `Closed` state are strictly read-only.
- All IPC functions must run checks against `PerfClearance::*` bitmasks on execution.
- Maintain a minimum cohort size of 5 for displaying aggregated peer feedback reports to protect employee anonymity.

## Information
### Core Concepts of Performance Management & Appraisals
- **KRAs (Key Result Areas)**: Core areas of performance mapped to designations/departments.
- **SMART Goals**: Targets linked to KRAs. Weightages across active goals for an appraisal cycle must sum to $100.00$.
- **360-Degree Feedback**: Feedback collected from multiple sources (Self, Manager, Peers, Subordinates).
- **9-Box Grid**: A standard matrix comparing performance (x-axis) vs potential (y-axis) on a $3 \times 3$ grid, splitting candidates into 9 talent blocks (e.g., Star, High Achiever, Enigma).
- **Appraisal Aggregation**: Weight-based normalization algorithms to consolidate KRAs and Goals into an aggregate score.

### Architectural Diagram
```
[ TSX PERFORMANCE DASH ]               [ ENCRYPTED IPC BRIDGE ]             [ NATIVE EVALUATION MIDDLEWARE ]
+------------------------------------+                                      +------------------------------------+
| 360 Feedback & Appraisals UI       |                                      | Appraisal Processing Middleware    |
|                                    |    Dispatches Appraisal Payload      |                                    |
| - Continuous Review Check-ins     | ==================================>  | 1. Evaluates Reviewer Anonymity    |
| - Drag & Drop 9-Box Matrix Plots   |                                      | 2. Computes KRA vs Goal Weights    |
| - Skill Set Upgrade Request Forms  |                                      | 3. Normalizes Multi-Rater Marks    |
+------------------------------------+                                      +------------------------------------+
```

## Output
- `src-tauri/src/modules/performance.rs` - Native Rust evaluation logic, schemas, and commands.
- `src/modules/performance/` - TSX dashboard components, 9-box view, and goal interfaces.
- `src/types/performance.ts` - Shared TypeScript types for performance entities.
- SQLite appraisal database tables and ledger entries documenting final reviews, goal updates, and hash-anonymized 360-degree feedback responses.

## Backend, Frontend Sync Live Desktop, Mobile and Web
The Performance Management module utilizes a hybrid, local-first synchronization posture between the Desktop client (Tauri), the Mobile application, and the Web browser interface, coordinated through the central Sync Hub.

### 1. Offline Queue Architecture (rusqlite)
- Local Desktop and Mobile surfaces store offline-created appraisal updates, self-appraisals, and goal track records in a local SQLite/rusqlite database sync queue.
- Transactions are serialized to JSON payloads representing action payloads (e.g., `SUBMIT_SELF_DATA`, `UPDATE_GOAL_PROGRESS`).
- When a network connection is established, the queue processes entries sequentially in FIFO order. Once the Sync Hub acknowledges a transaction, the local queue entry is deleted.

### 2. Authentication & Secure Communication
- All synchronization communication is conducted over HTTPS using secure Bearer tokens.
- Desktop and Mobile platforms pass the active token in the authorization header of each synchronization request.
- The token is verified at the Hub's ingress gate to ensure valid user sessions and decode user role claims.

### 3. Conflict Resolution Posture
- Due to the nature of appraisals and talent grids, conflict resolution relies on Cycle-State Locking and Last-Write-Wins (LWW) rules:
  - **LWW for Goal Tracking**: Incremental progress changes to SMART goals resolve by the latest cryptographic timestamp.
  - **State Overriding**: If a manager finalizes and locks an appraisal cycle (`EXECUTE_APPRAISAL`), the cycle is marked immutable on the Sync Hub. Subsequent offline edits from employee surfaces are rejected, and the client database is updated with the hub-authoritative finalized record.
  - **360 Feedback Loops**: Once a peer feedback slot is submitted, it is write-locked; duplicate uploads are ignored.

### 4. G1-G7 Firewall Validation Gates
Every sync transaction passing from a frontend surface to the Sync Hub must traverse the AEGIS layered security pipeline:
- **G1: Network/Transport validation**: Checks for replay attacks using anti-CSRF tokens and cryptographically signed request payloads.
- **G2: Authentication**: Validates the Bearer token and checks for session revocation.
- **G3: Rate Limiting & DDOS prevention**: Limits request volume per client identity and IP address.
- **G4: Schema/JSON Payload validation**: Enforces strict typing checks matching the TypeScript definitions (`src/types/performance.ts`).
- **G5: Authorization**: Verifies user capability matches required bitmasks (`PerfClearance::*`). Submitting peer feedback requires `PerfClearance::PROVIDE_FEEDBACK` (G5), finalizing ratings requires `PerfClearance::EXECUTE_APPRAISAL` (G5).
- **G6: PII Sanitization & Decryption**: Decrypts secure employee identifying columns and confirms 360-degree peer-to-peer feedback is properly hashed and stripped of author identity metadata.
- **G7: Logging & Audit Ledger**: Records a cryptographically chained, immutable entry to the audit log documenting the operation before execution in the database.

### 5. SSE Channels & Network Connection Pools
- **SSE (Server-Sent Events)**: The Sync Hub broadcasts real-time appraisal status updates (e.g., cycle closure alerts, review notifications, and task assignments) to all active client surfaces via dedicated SSE channels.
- **Network Connection Pools**: Client interfaces maintain resilient HTTP/2 connection pooling. If the network link drops, clients retry with exponential backoff, utilizing the local offline queue to guarantee no data is lost.