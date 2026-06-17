# Goal: Fix Live Attendance Cross-Department Monitoring, Mobile Sync, and Android Login Performance

## Role
You are a Senior Full-Stack Architect & Core Modules Developer (Tauri 2 + Rust + React 19 + TypeScript + Android/Mobile integrations) specializing in real-time synchronized local-first HR systems.

## Clear Goals
1. **Fix HR Monitor Department Scope**: Allow HR Administrators and authorized managers to view live punches from employees in *all* departments (e.g., `EMP-0001` in Engineering), rather than restricting the view to the manager's own department.
2. **Enable Real-Time Team Sync (Mobile-to-Desktop/Web)**: Ensure that when an employee punches in/out on a mobile device, the event propagates through the sync hub to update the HR Live Monitor on Desktop and Web interfaces instantly.
3. **Optimize Android Login Performance**: Resolve the high latency/slowness when clicking the login button on Android devices.
4. **Fix Android Assets Caching / Rendering**: Ensure the latest frontend assets and updated attendance features render correctly on the Android client without displaying stale UI elements.

## Constraints
1. **Security & RBAC Enforcement**: Bypassing department scoping in the monitor must be strictly restricted to users with `clearance_mask & EssAccess::MANAGER_REVIEW` or `AttendanceClearance::ADJUST_TIMELOGS`.
2. **Local-First Resiliency**: If the sync hub is offline, local punches on desktop must queue correctly, and the local UI must fall back to showing local workstation punches.
3. **Argon2 Performance**: Mobile login validation must be optimized without compromising password hashing security standards (e.g., compile Rust with appropriate optimization flags, or offload hashing to the server if appropriate).
4. **Zero-Trust Boundaries**: All sync events must pass through the AEGIS firewall gates on both the client (Tauri) and the Sync Hub (`server/`).

## Success Criteria
1. When `EMP-0001` (Engineering Manager) punches in from Desktop or Mobile, their active status, time, and coordinates instantly render on `EMP-9000`'s (HR Admin in Human Resources) Live Monitor on both Web and Desktop.
2. The Android mobile login button validates credentials and logs the user in under 1.5 seconds on standard emulator/hardware configurations.
3. The Android webview displays the latest React 19 + Tailwind CSS 4 components, matching the desktop/web layouts exactly.
4. Real-time updates pushed from the Mobile client show up on the Desktop and Web monitors without requiring manual page refreshes.

## Task
1. **Remove Strict Department Scoping for Admins**: Refactor the database query in `server/src/attendance.rs` to fetch all active employees (or department-wide profiles) if the caller has HR/Manager clearances.
2. **Upgrade SSE Broadcast Channel**: Implement a team/department-wide SSE subscription mechanism in the Sync Hub so that managers receive live attendance events for their subordinates in real-time.
3. **Optimize Mobile Rust Compilation**: Configure the Cargo profiles for Android build (`cargo-apk` / Tauri CLI) to compile with release-level optimizations (`opt-level = 3`) to speed up local Argon2 password verification.
4. **Fix Android Emulator Networking**: Update host addresses in the mobile configuration to resolve using the proper loopback interface (e.g., changing `127.0.0.1` to `10.0.2.2` inside the Android environment) to eliminate connection timeouts.
5. **Clear Android Webview Cache**: Configure the Tauri Android Gradle shell to clear the webview's asset cache on startup and ensure clean assets are bundled.

## Steps
1. **Refactor `resolve_actor` and `monitor`**:
   - Open `server/src/attendance.rs`.
   - Update the database query in `monitor` to check if `attendance_mask` contains `ADJUST_TIMELOGS`. If true, bypass the `e.department = $1` restriction to allow a global organization monitor view.
2. **Implement Manager SSE Stream Channel**:
   - Refactor `spawn_hub_sync_listener` in `src-tauri/src/modules/attendance.rs` to subscribe to a broader notification scope if the actor is a manager, or ensure the server pushes child-department events to the manager's channel.
3. **Tune Mobile Hashing & Compiler Profiles**:
   - Check `src-tauri/Cargo.toml`. Ensure that the `[profile.dev.package.argon2]` and `[profile.dev.package.adler]` are set to `opt-level = 3` so that debug builds on mobile do not run unoptimized cryptographic math.
4. **Fix Mobile Loopback Address**:
   - Inspect the network config for the mobile build. Ensure the API endpoint maps to `10.0.2.2` when running inside the Android Emulator instead of `localhost` or `127.0.0.1`.
5. **Enforce Android Clean Asset Builds**:
   - Clean the Tauri Android cache by running `pnpm tauri android clean`.
   - Update `tauri.android.conf.json` (or Gradle configuration) to enforce cash-busting hashes on static JS/CSS assets.

## Rules
- **No Direct DB Query from UI**: The monitor view must query `/api/v1/attendance/monitor` through the transport layer.
- **Strict Role Isolation**: Standard employees must never receive other users' live attendance feeds, even if they manipulate the SSE channel queries.
- **Maintain Monotonic Integrity**: Real-time events received from mobile must still be validated against the monotonic clock logic when synchronized with the server.

## Information
- In Tauri v2 Android, debug builds compile Rust code without optimizations by default, causing Argon2 password verification to take up to 8–10 seconds. Using `opt-level = 3` for crypto crates in Cargo profiles resolves this.
- Android emulators route host network traffic through `10.0.2.2`. Requests made to `localhost` or `127.0.0.1` fail or timeout.

## Output
- **Backend Roster Update**: Modified `monitor` function in `server/src/attendance.rs`.
- **SSE Sync Handler Refactoring**: Modified `spawn_hub_sync_listener` in `src-tauri/src/modules/attendance.rs`.
- **Compiler Optimizations config**: Updated `src-tauri/Cargo.toml` with optimized package profiles.
- **Build Scripts**: Verification of clean Android build commands and configuration files.

---

## RESOLUTION (2026-06-13)

1. **Monitor department scope** — `server/src/attendance.rs::monitor` now branches on the
   caller's `attendance_mask`: `ADJUST_TIMELOGS` holders get the **org-wide** roster (every
   active employee — EMP-9000/HR sees EMP-0001/Engineering); a narrower tier keeps the
   department filter. The gate already requires `ADJUST_TIMELOGS`, so org-wide is the norm.
2. **Manager-wide live SSE** — every `attendance_sync` is now mirrored to a reserved org-wide
   **firehose channel** (`MONITOR_CHANNEL` = nil UUID) in `main.rs::sync_punch`. New gated
   endpoint `GET /api/v1/attendance/monitor/stream` (web: `?token=&ws=`; desktop-core:
   `?employee_id=` + workstation header) streams it, **403 without `ADJUST_TIMELOGS`** (strict
   role isolation). Web `HRLiveMonitor` subscribes via `useMonitorSync`; the desktop core relays
   it as a Tauri `attendance-monitor-sync` event (managers only, started in `login_local`). The
   8 s poll is now a 30 s safety-net for roster membership only.
3. **Argon2 Android latency** — `src-tauri/Cargo.toml` compiles `argon2` + `blake2` +
   `password-hash` at `opt-level = 3` even in the dev profile, so debug/Android login isn't
   the unoptimized 8–10 s. Hashing parameters are unchanged.
4. **Android loopback** — `attendance.rs::hub_base_url()` defaults to `http://10.0.2.2:8088`
   on `target_os = "android"` (emulator host loopback), `localhost` elsewhere;
   `EMPLOYEE_TRACKER_HUB_URL` still overrides. All three hub callers use it.
5. **Android stale assets** — Vite already content-hashes JS/CSS (auto cache-bust); added a
   `no-store` directive on `index.html` so the webview never serves a stale shell.

### Clean Android rebuild (run on the host, native — needs the Android SDK)
```powershell
# wipe the generated Android build cache, then rebuild a debug APK
cd src-tauri/gen/android ; ./gradlew clean ; cd ../../..
pnpm tauri android build --debug
# install: adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```