# Backend Wiring — Tauri Core & SQLite Engine

The desktop native world resides in the `src-tauri` folder. It provides offline-first database access, hardware clock binding, local PII encryption, and interfaces with the React frontend via the Tauri IPC bridge.

---

## 1. Directory Structure
- **Application Boot & Handlers:** `src-tauri/src/lib.rs` & `src-tauri/src/main.rs`
  - `src-tauri/src/lib.rs`: Registers state parameters, initializes storage, and registers IPC invoke commands.
- **Storage Engine:** `src-tauri/src/storage.rs`
  - Manages SQLite connection pool (configured in WAL mode with foreign keys enabled).
  - Runs database migrations (versions v1 to v20).
  - Handles PII encryption using `ChaCha20Poly1305`.
  - Appends audit logs to the cryptographic ledger.
- **Native Modules:** `src-tauri/src/modules/`
  - `core_hr.rs`: Local profile updates, Argon2 authentication, and layout query handlers.
  - `attendance.rs`: Punch execution, client boot-clock validation, and sync tasks.
  - `leave.rs`, `shifts.rs`, `timesheets.rs`, `payroll.rs`, `rbac.rs`: Local logic for standard playbooks.

---

## 2. SQLite Database & Schema Configuration

The database resides locally on the client machine:
- **Path (Windows):** `C:\Users\<username>\AppData\Roaming\com.nmahe.employee-tracker\hrms.db`
- **Tauri initialization:**
  ```rust
  let conn = Connection::open(data_dir.join("hrms.db"))?;
  conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
  ```
- **PII Encryption (ChaCha20-Poly1305):**
  - Personal data (like addresses and bank tokens) are encrypted before writing.
  - The local workstation generates a random 32-byte key (`vault.key`) stored in the AppData directory.
  - Encryption output format: `<hex_nonce>:<hex_ciphertext>`.

---

## 3. SQLite Schema Migration History
Database schema changes are processed sequentially via `PRAGMA user_version`:
- **v1 - v7:** Base schema (employees, audit ledger, punch queues, logins, leaves, shifts, timesheets, payroll).
- **v8:** Role permissions mapping tables (`roles`, `role_permissions`).
- **v9 - v10:** AI usage tracking and providers telemetry caches.
- **v11 - v12:** Onboarding tasks, secure documents, exit requests, and device log files.
- **v13 - v17:** Password hashing and employee profiles seeding (HR Administrator, Project Manager, Team Lead).
- **v18:** UI Module and Component definition seeds (the initial 25 default views).
- **v19:** Speculative database structures (salary proposal revisions, expense claims, course enrollments, grievance tickets, channel chats).
- **v20 (Current):** Seeding of 9 new speculative components and role permissions.
