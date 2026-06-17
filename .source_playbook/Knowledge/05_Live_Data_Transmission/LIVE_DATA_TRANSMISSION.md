# Live Data Transmission — Real-Time SSE Streams & Clock Synchronization

Real-time data feeds and clock synchronization are critical to prevent client-side clock tampering and guarantee that live monitor views, shift countdowns, and alerts update instantly without polling.

---

## 1. Directory Structure
- **Server-Side SSE Stream Managers:** `server/src/notifications.rs` & `server/src/attendance.rs`
  - `server/src/notifications.rs`: Sets up Axum Server-Sent Events (SSE) channels and broadcasts clock ticks.
  - `server/src/attendance.rs`: Exposes the `attendance_stream` and live `monitor_stream` handlers.
- **Desktop client-side loop:** `src-tauri/src/lib.rs` & `src-tauri/src/modules/attendance.rs`
  - `src-tauri/src/modules/attendance.rs`: Runs a native fanned clock loop.
- **Frontend EventSource Hooks:** `src/App.tsx` & `src/components/NotificationBell.tsx`
  - Initiates EventSource handlers listening to the Hub streams.

---

## 2. Server-Sent Events (SSE) Channels

The Hub exposes three primary real-time stream endpoints:

- **Notifications Stream (`/api/v1/notifications/stream`):**
  - Pushes real-time messages for payslip releases, leave request submissions/approvals, tax declarations, and system alerts.
- **Attendance Monitor Stream (`/api/v1/attendance/monitor/stream`):**
  - Pushes live updates when an employee punches in/out. Feed updates the Live Monitor dashboard (`HRLiveMonitor`) reactively.
- **System Clock Stream (`/api/v1/attendance/stream`):**
  - Pushes a fanned 1Hz tick carrying the authoritative UTC timestamp from the server.

---

## 3. Clock Synchronization & Tamper-Prevention

To prevent clock manipulation (e.g. changing the workstation's OS time to hide late logins):

1. **Boot Clock Capture:** During client startup (`storage::init`), the Rust core samples the system clock exactly once and binds it as the `BootClock`.
2. **Authoritative 1Hz Ticker:** The Tauri app launches a native background thread fanning out ticks derived from `BootClock + elapsed_time` rather than referencing the volatile local clock.
3. **Server Clock Override:** When connected, the frontend overrides local clock values with UTC ticks pushed from the `/api/v1/attendance/stream` SSE channel. All shift timers, countdowns, and punch records derive from this authoritative timestamp.
