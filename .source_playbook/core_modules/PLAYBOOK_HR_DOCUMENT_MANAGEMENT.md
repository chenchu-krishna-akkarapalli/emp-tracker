# Claude Code Playbook: Secure HR Document Management & E-Sign Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | HR Document Management & E-Sign |
| **Module ID** | `documents` |
| **Purpose** | Encrypted document vault, policy distribution, versioning, and cryptographic e-signatures. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_HR_DOCUMENT_MANAGEMENT.md` |
| **Frontend** | `src/modules/documents/` |
| **Native Core** | `src-tauri/src/modules/documents.rs` |
| **Shared Types** | `src/types/documents.ts` |
| **Permission Prefix** | `DocClearance::*` |

**Triggers — load this module when:**
- Handling file uploads, contracts, policy acknowledgments, or e-sign flows.
- `onboarding`/`exit-offboarding` generate letters and signed paperwork.

**Dependencies:** `rbac` · `core-hr` · consumed by `onboarding`, `exit-offboarding`.

**Rules & Constraints:**
- Files encrypted on write (ChaCha20-Poly1305); raw files never visible to the file explorer or webview.
- Reading vaults requires ownership or `MANAGE_TEMPLATES`; signatures hash doc + workstation + identity.
- External tampering with encrypted assets invalidates validation hashes at boot check.

**Architecture — expected output:**
`TSX doc hub + drag-drop vault` → `IPC firewall gates` → `Rust: ingest_secure_hr_document + apply_cryptographic_signature + version locks` → `encrypted vault + un-falsifiable signature audit nodes`

---

## Role
Senior Full stack Developers Team @.source_playbook/core_modules, platform architects, and security automation specialists. Responsible for establishing a zero-trust, local-first secure HR document storage mechanism, implementing cryptographically verified e-signatures, and organizing multi-surface secure sync across Desktop, Mobile, and Web platforms.

## Clear Goals
- Implement a zero-trust HR Document Management module mapping physical document assets securely to employee identity records.
- Protect and encrypt all HR documents on write locally and in remote vaults, avoiding raw file exposure.
- Enforce cryptographic, un-falsifiable digital signatures bound to document contents, workstation context, and signer identity.
- Maintain policy distribution and document templates with automated read-only version archives for historical lock-downs.
- Deliver multi-surface, local-first hybrid synchronization with Zoho HRMS parity across Desktop (Tauri), Mobile, and Web platforms.

## Constraints
- **Encryption Algorithm:** Use ChaCha20-Poly1305 for all disk-level document encryption; raw files must never be visible to desktop explorers or frontend webviews.
- **Access Isolation:** Reading vaults requires verification of document ownership or the administrative `MANAGE_TEMPLATES` bitmask permission.
- **External Tampering Detection:** Any direct file modification or renaming in the storage directory must invalidate validation hashes on boot check.
- **AEGIS Firewall Rules:**
  - Vault writes require G5 `DocClearance::UPLOAD_PERSONAL` or `DocClearance::MANAGE_TEMPLATES`.
  - Signing requests require G5 `DocClearance::EXECUTE_SIGNATURE`.
  - All document uploads must pass G2 envelope limits (≤ 256 KB per chunk).
  - All file and signature operations must be recorded in the G7 immutable audit ledger.

## Success Criteria
- Native Rust engine correctly implements `ingest_secure_hr_document` to write encrypted bytes to disk.
- Digital signature operations via `apply_cryptographic_signature` lock files, appending workstation-bound audit blocks.
- Manual changes to physical vault files trigger validation failures on application boot.
- Personal and confidential documents are decrypted in-memory only upon active, verified credentials check.
- Custom templates distribute correctly, with previous versions archived as read-only.
- The TSX Document Hub layout presents clean folders, dragging area, signature flows, and lock-downs on signed states.

## Task
- **Task 1: Secure File Virtual Vault and Metadata Mapping**
- **Task 2: Native Encryption Sandboxing Middleware**
- **Task 3: Local Cryptographic Digital Signature Validation**
- **Task 4: TSX Document Hub & Form Interaction Console**

## Steps
### Task 1: Secure File Virtual Vault and Metadata Mapping
- **Step 1.1:** Construct a structured Rust schema for tracked document nodes (`DocumentRecord`) featuring parameters for storage hashes, version strings, categorization markers (`Policy`, `Contract`, `Tax_ID`), and historical signature lists.
- **Step 1.2:** Build a relational mapping structure inside local SQLite tables to pair distinct asset vectors to concrete individual worker identity lines.
- **Step 1.3:** Establish a strict configuration template mapping rule to pair document templates directly with recruitment offers and onboarding tasks, flagging whether specific records require mandatory digital signatures or two-tier organizational sign-offs.

### Task 2: Native Encryption Sandboxing Middleware
- **Step 2.1:** Build a file import processing engine called `ingest_secure_hr_document` inside the Rust native runtime thread.
- **Step 2.2:** Use authenticated encryption algorithms (e.g., ChaCha20-Poly1305) to encrypt raw files directly as they are written to the local storage disk, preventing raw file visibility from standard desktop file explorers.
- **Step 2.3:** Write a secure permission check inside the command execution path to verify that the calling identity possesses either explicit document ownership or the `MANAGE_TEMPLATES` bitmask before reading encrypted files from the disk.

### Task 3: Local Cryptographic Digital Signature Validation
- **Step 3.1:** Implement an e-signature execution handler named `apply_cryptographic_signature`.
- **Step 3.2:** Program the engine to hash the target document combined with unique local workstation metadata parameters and user identity keys, appending an un-falsifiable audit node directly onto the `DocumentRecord`.
- **Step 3.3:** Build an automated version control manager that locks previous file revisions into a read-only historical archive state whenever an administrative template override is uploaded.
- **Step 3.4:** Verify that any direct manual attempts to overwrite or rename encrypted asset structures inside the desktop directory automatically invalidate the document's validation hash during initial boot system checks.
- **Step 3.5:** Fire a standard callback event (`DocumentSigned`) upon successful signature verification to mark dependent onboarding tasks as Completed.

### Task 4: TSX Document Hub & Form Interaction Console
- **Step 4.1:** Build a clean dashboard workspace in the TSX layout layer containing a document distribution tracker tab, an acknowledgment queue, and a dedicated personal upload drag-and-drop vault.
- **Step 4.2:** Design a signature module view that disables action controls and presents a clean visual lockdown screen if a document's validation state indicates it has already been signed or locked.
- **Step 4.3:** Configure complete type safety using automated compiler binding bridges, ensuring file metadata changes synchronize instantly with your front-end layout elements.

## Rules
- **Bitmask Clearance Map:**
  - `DocClearance::VIEW_PUBLIC      = 0b00000001` (Base worker ability to browse published company handbooks and generic policies)
  - `DocClearance::UPLOAD_PERSONAL   = 0b00000010` (Permission for employees to submit identity proofs or signed tax sheets)
  - `DocClearance::EXECUTE_SIGNATURE = 0b00000100` (Cryptographic clearance allowing explicit e-signing of corporate agreements)
  - `DocClearance::MANAGE_TEMPLATES  = 0b00001000` (Administrative authority to upload base templates, configure distribution groups, and read all employee vaults)
- **PII Isolation:** Strictly decrypt sensitive files in memory. Raw documents must never write to disk unencrypted or show up in client webviews.
- **Audit Trails:** Every upload, view, deletion, and sign action must log to the G7 immutable ledger with caller metadata.
- **People Module Integration Rules:**
  - **Recruitment & Onboarding Association:** Document templates (e.g., offer letters, NDAs, direct deposit authorizations) must map directly to recruitment offers and onboarding tasks.
  - **Signature Completion Callback:** The core cryptographic module must fire a callback event (`DocumentSigned` with payload containing `document_id`, `employee_id`, and `task_id`) immediately upon verification of a signature. This event triggers the onboarding module to mark the corresponding onboarding tasks as Completed.

## Information
HR documents contain highly confidential personal data (such as tax declarations, background verification details, and medical clearances). Because the client webview environment is fundamentally vulnerable to file scraping or asset modification, all cryptographic signing keys, document encryption hashes, and file system reads/writes are processed exclusively by the native Rust Core layer.

### People Module Integration Spec
- **Document Template Bindings:**
  Document templates are tied to recruitment offers and onboarding tasks. When a new candidate offer is generated or a new worker starts onboarding, the template is instantiated to create a dedicated `DocumentRecord` instance.
- **Verification Callback Routing:**
  Upon verifying the digital signature on an instantiated template, the native core executes a callback. This triggers a `DocumentSigned` event on the global bus. The Onboarding coordinator consumes this event to locate the dependent onboarding task (mapped via metadata) and mark it as `Completed` without requiring manual administrator intervention.

### Zoho HRMS Parity
To compete with Zoho's document management and e-signing (e.g., centralized document folders, policy distribution, document templates, custom folders, and secure e-signatures), the document module enforces secure custom vaults, dynamic template mapping, and centralized distribution with strict permission boundaries.

<Image src="image_agent_tag_14178760060135228524" alt="Digital document management system dashboard displaying folder structures, document approval progress tracking states, and recent employee files" caption="Secure Document System Workspace Layout Strategy" />

## Output
`TSX doc hub + drag-drop vault` → `IPC firewall gates` → `Rust: ingest_secure_hr_document + apply_cryptographic_signature + version locks` → `encrypted vault + un-falsifiable signature audit nodes`

## Backend, Frontend Sync Live Desktop, Mobile and Web

### 1. Multi-Surface Vault Sync & Offline Queues
- **Rusqlite Offline Queuing:** Tauri Desktop clients stage document metadata edits and acknowledgment events locally in `rusqlite` when offline. Once network status changes to online, transactions are synced sequentially.
- **Web and Mobile Buffering:** Web clients utilize indexedDB/in-memory buffers, while mobile clients use local sandboxed storage queues to cache actions before dispatching them to the Hub.

### 2. Bearer Token Auth Sync
- Every file chunk upload and signature check carries a cryptographically validated Bearer Token JWT.
- Tokens are retrieved on client startup from secure, native OS keychain storage (e.g., keychain/credential manager) and passed via IPC / Web headers.

### 3. File Chunking & Network Management
- Files are split into chunks of up to 256 KB (per G2 firewall limits) and individual chunk hashes verified using SHA-256.
- **SSE Sync Notification Channels:** Server-Sent Events (SSE) stream state updates (e.g., newly assigned contracts or policy changes) from the Axum sync hub to active clients.
- **Network Connection Pools:** Heavy transfers leverage concurrent client pool connections on high-bandwidth desktop environments, downscaling to sequential chunking for low-bandwidth mobile.

### 4. Conflict Resolution Strategy
- **Last-Write-Wins (LWW) with Cryptographic Signatures:** Standard metadata edits resolve via LWW based on centralized server-verified timestamps.
- **Version Lock Checks:** Conflict resolution rejects updates to documents where local version locks or signatures mismatch. If a template changes administrative states, a new document version is locked, and previous client copies are frozen as read-only.

### 5. G1-G7 Firewall Validation Gates Integration
- **G1 (Access Ingress):** Checks network authentication and limits route accessibility.
- **G2 (Envelope & Chunk Verification):** Validates envelope limits (≤ 256 KB) and structure format.
- **G3 (In-Memory Isolation):** Processes decryption and parsing purely in RAM to avoid raw disk leaks.
- **G4 (Rate Limiting):** Screens document endpoints to prevent denial-of-service file loops.
- **G5 (Clearance Checks):** Matches user profile bitmasks against operations (requires `UPLOAD_PERSONAL` or `MANAGE_TEMPLATES` for vaults; `EXECUTE_SIGNATURE` for signing).
- **G6 (Sanitization Engine):** Escapes metadata properties and file descriptors to avoid command injections.
- **G7 (Immutable Audit Logging):** Writes signatures, hash results, and client workstation info into the append-only ledger.