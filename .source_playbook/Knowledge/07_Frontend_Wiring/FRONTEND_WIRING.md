# Frontend Wiring — React 19 Shell & Registry Mapping

The frontend world is a React 19 Single Page Application (SPA) designed to run seamlessly on three surfaces (Desktop Webview, Mobile Webview, and Standalone Browser). It is registry-driven to simplify adding new modules and enforce consistent permission boundaries.

---

## 1. Directory Structure
- **Frontend Core:** `src/`
  - `src/App.tsx`: Aurora Core responsive layout (desktop rail + sidebar vs mobile bottom tabs) and router.
  - `src/main.tsx`: Entry point and CSS imports.
  - `src/App.css`: Root Tailwind CSS directives.
- **Module Registry:** `src/modules/`
  - `src/modules/registry.tsx`: Registry of all system modules, sidebar menus, and component mapping.
  - `src/modules/rbac/AuthProvider.tsx`: React Context keeping session credentials and permissions.
  - `src/modules/rbac/bits.ts`: Permissions bit flags parity definitions.
- **Transport Library:** `src/lib/`
  - `src/lib/transport.ts`: Surface-aware API client wrapping Tauri commands and Axum HTTP endpoints.

---

## 2. Layout & Shell Routing

The application routes are driven by the modules registry in `src/modules/registry.tsx`:

```mermaid
graph TD
    Url["URL /workspace/:group/:moduleId"] --> Router["HashRouter (src/App.tsx)"]
    Router --> Layout["WorkspaceRouted()"]
    Layout --> Session{"Active Session?"}
    Session -->|No| Login["LoginView"]
    Session -->|Yes| Shell["Desktop / Mobile Shell"]
    Shell --> Sidebar["L1/L2 Navigation (from session.navigation_tree)"]
    Shell --> Canvas["Canvas(group, moduleId)"]
    Canvas --> Registry{"registry.tsx COMPONENT_MAP"}
    Registry -->|Found| View["Load Registered TSX Component"]
    Registry -->|Missing| Spec["Load SpecView (Routing Card Spec)"]
```

- **L1 Sidebar Rail:** Lists core Groups (People, Time, Money, Growth, Pulse, Intel, Control) using icons.
- **L2 Sidebar Menu:** Lists individual module views under the active Group.
- **Canvas Container:** Renders the active module view or displays a placeholder `SpecView` showing the playbook requirements.

---

## 3. Surface-Aware Transport Layer (`transport.ts`)

To keep a single codebase for multiple deployment targets, the transport client inspects the global window object:

```typescript
const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
```

- **If `isTauri` is true (Desktop app):**
  - Requests are routed directly to the native Rust core using Tauri's IPC bridges:
    ```typescript
    await invoke("login_local", { code, password, ... });
    ```
  - Sessions are managed securely in Rust memory (`SessionState` struct) and are never written to the webview storage.
- **If `isTauri` is false (Web / Mobile browser):**
  - Requests are routed as REST JSON payloads to the sync server:
    ```typescript
    await http("/v1/auth/login_local", "POST", { employee_code: code, ... });
    ```
  - Upon success, session headers and tokens are cached locally:
    - `sessionStorage.setItem("et.token", out.token)`
    - `sessionStorage.setItem("et.session", JSON.stringify(out.session))`
