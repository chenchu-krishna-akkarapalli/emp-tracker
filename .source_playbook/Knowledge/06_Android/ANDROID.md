# Android — Mobile Compilation & Surface Wiring

The mobile surface of `employee-tracker` is designed as a hybrid application compiled using Tauri 2's mobile CLI. It shares the same React/TypeScript frontend as the web and desktop clients, but communicates via standard HTTP requests.

---

## 1. Directory Structure
- **Mobile Environment Configurations:** `deploy/`
  - `deploy/Dockerfile.mobile`: Build environment containing Android SDK, NDK, Rust targets, and Java tools.
  - `deploy/mobile-entrypoint.sh`: Build scripts for bootstrapping target builds and emulator run states.
- **Tauri Mobile Entry:** `src-tauri/src/lib.rs`
  - Uses the `#[cfg_attr(mobile, tauri::mobile_entry_point)]` macro to generate NDK activity hooks and bind to Android's native lifecycle.

---

## 2. Compilation Target & Setup

Tauri compiles the React frontend assets into a Webview container running inside a native Android APK:

```mermaid
graph TD
    React["React 19 SPA (src/)"] -->|Vite Build| Build["Dist Assets (dist/)"]
    Build -->|Tauri Android CLI| Webview["Android System Webview"]
    Webview -->|NDK Activity Hooks| Lib["src-tauri/src/lib.rs (Rust NDK)"]
    Lib -->|APK Compilation| Gradle["gen/android/ (Gradle Wrapper)"]
```

- **Android SDK Requirements:** Needs Android SDK Command-line tools, NDK (Side by side), CMake, and JDK 17.
- **Tauri v2 Mobile Target:** Command to bootstrap the Android source tree:
  ```powershell
  pnpm tauri android init
  ```
- **Development build:**
  ```powershell
  pnpm tauri android dev
  ```

---

## 3. Communication Wiring

Unlike the desktop client (which invokes local SQLite commands), the Android app operates in online-first client mode:
- **Transport Resolution:** `src/lib/transport.ts` detects that it is running outside of desktop Tauri (`isTauri` evaluates to false) and automatically directs requests to `/api/*` endpoints of the sync hub.
- **Biometric & Push notifications:** Integrated via Tauri mobile plugins (e.g. `tauri-plugin-notification`).
- **Geofencing:** Planned for integration within Android's location manager hooks, passing coordinates to sync punch requests.
