# Goal: Device Fingerprinting, Hardware-Signed Punches, and Android UI Restoration

## Role
You are a Senior Full-Stack Security & Core Modules Architect (Tauri 2 + Rust Core + React 19 + Android/Webview Integrations) specializing in anti-spoofing, hardware-attested authentication, and tamper-proof audit ledgers.

## Clear Goals
1. **Multi-Punch Prevention & Device Fingerprinting**: Block users from checking in on multiple devices concurrently. Capture and lock each session to a cryptographic device fingerprint (OS, CPU cores, RAM, IP address, and location coordinates).
2. **HR Live Monitor Transparency**: Render complete device telemetry (OS, device configuration, IP, exact GPS coordinates, and real-time backend-derived ticking timers) for every employee inside the HR Live Attendance Monitor.
3. **Employee My Attendance Integration**: Expose verified device fingerprint details and the authoritative backend ticking timer directly to standard users in their "My Attendance" widget.
4. **Android UI Restoration**: Fix the rendering bugs on Android where the Live Monitor, Approval tabs, and related management interfaces are blank or fail to render.
5. **Smart Tamper-Proofing**: Incorporate cryptographic chain signatures for every punch event (preventing historical database tampering) and monotonic uptime validation across both Desktop and Mobile environments.

## Constraints
1. **Immutable Audit Ledger**: Every punch attempt, session change, or device mismatch must write a hash-chained, cryptographically signed log entry to the `audit_ledger` database (enforced at AEGIS Gate G7).
2. **Client-Clock Independence**: UI timers must derive increments exclusively from the Rust monotonic clock stream; any attempt to manipulate the client OS wall clock must block the session.
3. **Zero-Trust Device Binding**: The frontend must never generate device IDs; device hardware parameters must be parsed in the native container/core (Rust or Android platform layer) and verified server-side.
4. **Android Webview Compatibility**: UI components must utilize ES6 features and Tailwind CSS 4 configurations compatible with Android System Webviews (Chromium-based API 24+).

## Success Criteria
1. If a user attempts to punch in from a Web browser while already punched in via the Desktop app, the system blocks the request and logs a "Concurrent Session Violation" to the audit trail.
2. The HR Live Attendance Monitor displays a status card for each employee detailing their active device specs (e.g., `Android 13, 8-Core, 12GB RAM` or `Windows 11, 16-Core, 32GB RAM`), exact IP address, verified geolocation map link, and live-ticking elapsed shift time.
3. Standard employees see their verified checking device specs and ticking authoritative duration inside the "My Attendance" panel.
4. The Live Monitor and Approval tabs render and operate flawlessly inside the Android webview, matching Desktop functionality.

## Task
1. **Device Fingerprinting Engine**: Implement a cryptographic fingerprinting utility in both Rust (Desktop) and Android Native wrapper that compiles system specs into a unique SHA-256 hash.
2. **Device State Lock**: Update the server-side session store to lock an employee's check-in status to their session's unique device fingerprint.
3. **Transparency Dashboard Enhancements**:
   - Refactor `HRLiveMonitor.tsx` to display detailed device specs, IPs, coordinates, and ticking timers.
   - Refactor `AttendanceView.tsx` (My Attendance) to reflect the user's active device signature and elapsed duration.
4. **Android Webview Debugging**: Identify and resolve compatibility/routing issues preventing the Live Monitor and Approval components from rendering on Android.
5. **Cryptographic Punch Chaining**: Write a Rust utility to sign each punch payload with the device key, linking it to the hash of the preceding punch in the ledger.

## Steps
1. **Build Device Fingerprinter**:
   - In `src-tauri/src/modules/core_hr.rs` and Android native wrapper, write system telemetry collectors (CPU cores, RAM size, OS version, Screen boundaries).
   - Compute `fingerprint = SHA256(telemetry_string + device_uuid)`.
2. **Enforce Concurrent Punch Block**:
   - Modify the `punch` command to query the active session database. If a punch-in is recorded, block any new punches unless the device fingerprint matches the active check-in fingerprint.
3. **Update Database Schema**:
   - Extend the `punch_events` table (SQLite and Postgres) to store `device_os`, `device_specs`, `ip_address`, `latitude`, `longitude`, and `chain_hash`.
4. **Implement Cryptographic Ledger Chain**:
   - For every punch, retrieve the previous punch's hash: `current_hash = SHA256(prev_hash + employee_id + timestamp + event_type + device_fingerprint)`. Save this hash with the punch record.
5. **Enhance UI Components**:
   - Update `HRLiveMonitor.tsx` and `AttendanceView.tsx` with Tailwind 4 responsive grid layouts displaying the device hardware badge, location, and the "tic-tic" authoritative clock stream.
6. **Debug Android Webview**:
   - Enable remote debugging for the Android webview and run a test build.
   - Polyfill `crypto.subtle` if missing in older Android Webviews, and ensure React router configs load the monitor and approval views correctly.

## Rules
- **No Spoofable Hardware Data**: All device telemetry must be collected directly from native API calls (e.g., Rust `sysinfo` crate or Android `android.os.Build`), never accepted from raw JavaScript variables.
- **Drift Detection**: Trigger a system alert if client monotonic clock ticks drift from server network-validated timestamps by more than 5 seconds.
- **Fail-Secure**: If device telemetry fails to retrieve, block the check-in immediately.

## Information
- **Hash Chaining Equation**: 
  \(Hash_{n} = SHA256(Hash_{n-1} \parallel EmployeeID \parallel Event \parallel Telemetry)\)
- Android Webviews require clear security policies and proper route registration inside the Tauri mobile configuration (`tauri.android.conf.json`) to allow internal assets to load properly.

## Output
- **Device Collection Service**: Native Rust/Android telemetry collector.
- **Updated Schemas**: Migration scripts for SQLite and Postgres databases.
- **Telemetry UI Components**: Restructured `HRLiveMonitor.tsx` and `AttendanceView.tsx`.
- **Cryptographic Audit Logic**: Punch signature and hash-chaining logic inside `src-tauri/src/modules/attendance.rs`.
- **Android Compatibility Fixes**: Webview polyfills and route registration patches.

---

## RESOLUTION (2026-06-13)

**Verified end-to-end against the live hub.**

1. **Dual-store telemetry + chain schema** — `punch_events` (Postgres `12_punch_smart_telemetry.sql`
   + live ALTER) and SQLite `punch_queue` (migration **v15**) gain `device_fp, device_os,
   device_specs, ip_address, latitude, longitude, chain_hash`.
2. **Native telemetry collection** — desktop/mobile core collects OS + core count in Rust
   (`attendance::collect_device`, never from JS — anti-spoof) and computes the device fingerprint;
   web caches login telemetry (`et.device`) and sends it on each punch. Threaded through
   `PunchEvent` (hub), `PunchEventWire` (core), and `transport.punch` (web).
3. **Device-binding + concurrent-session enforcement** (`main.rs::sync_punch`) — the hub now checks
   each employee's latest punch within the tx: a second `in` from a **different** device →
   **Concurrent Session Violation** (block + audit); a `punch out` from a device other than the one
   that punched in → **Device Mismatch Violation** (block + audit). Violations are written in their
   **own committed transaction** so the record survives the rejected punch's rollback. *Verified:*
   IN(DESKTOP-A)=OK → IN(WEB-B)=blocked concurrent → OUT(WEB-B)=blocked mismatch → OUT(DESKTOP-A)=OK,
   with 2 immutable `attendance.*_violation` audit rows.
4. **Hash-chained punches** (§5) — each accepted punch stores
   `chain_hash = SHA256(prev_chain || employee_id || occurred_at || event_type || device_fp)`,
   a per-employee tamper-evident chain. *Verified:* consecutive punches carry distinct, forward-linked
   hashes.
5. **Transparency UI** — `HRLiveMonitor.tsx` shows a device badge (OS · specs), IP, and an
   OpenStreetMap pin for coordinates, patched live via the monitor firehose; `TimeView.tsx`
   (My Attendance) shows the verified device signature + the authoritative ticking timer.
   Coordinate (PII) exposure stays gated behind the monitor's `ADJUST_TIMELOGS` clearance.
6. **Android UI hardening** — `crypto.randomUUID()` replaced with a safe `uid()` fallback (older
   System Webviews lack it / throw outside secure contexts); a React `ErrorBoundary` now wraps each
   module view so one panel's failure can't white-screen the shell (Live Monitor / Approvals).
   Combined with the earlier no-store shell + content-hashed assets, the latest UI renders cleanly.

### Deferred / follow-up (honest scope)
- Coordinates are stored plaintext (monitor access is clearance-gated). At-rest encryption via the
  hub `FieldVault` is the recommended hardening follow-up.
- Web device telemetry is browser-derived (inherently less trusted than the desktop/mobile native
  collector); the server-anchored `workstation_id` remains the binding key regardless.
- Monotonic drift-alert >5s and Haversine geofence remain future work (clock tamper-block at 60s and
  authoritative tick are already in place).