# The Hub — Online Sync Server Architecture

The Hub is the centralized sync server and backing service for the `employee-tracker` ecosystem. It orchestrates user authorization, database persistence, object storage, and notifications.

---

## 1. Directory Structure
- **Server Core:** `server/` (Rust cargo crate)
  - `server/src/main.rs`: Axum router registration and bootstrap config.
  - `server/src/profile.rs`: Session login (`/api/v1/auth/login`), profile reads, and updates.
  - `server/src/rbac.rs`: Role creation, permissions listings, and mapping.
  - `server/src/security.rs`: Centralized token authorization, AEGIS auditing, and PII keys.
  - `server/src/speculative.rs`: Server-side API endpoints for speculative modules.
- **Deployment & Edge Config:** `deploy/` + `docker-compose.yml`
  - `deploy/Dockerfile.server`: Multi-stage Rust build container.
  - `deploy/Dockerfile.web`: Nginx web server serving the SPA.
  - `deploy/nginx.conf`: Nginx edge proxy directing `/api` to the sync server and serving static files.

---

## 2. Infrastructure Wiring

The Hub is run via Docker Compose, which spins up a secure local network:

```mermaid
graph TD
    User["Web Client (Port 8088)"] -->|Nginx Edge| Proxy["deploy/nginx.conf"]
    Proxy -->|Static HTML/JS| Web["web (SPA container)"]
    Proxy -->|/api/* requests| Hub["server (Axum:8080)"]
    Hub -->|DB Pool| PG["PostgreSQL (5432)"]
    Hub -->|Cache / Rate limits| Redis["Redis (6379)"]
    Hub -->|Secure Document S3| Minio["Minio S3 (9000)"]
```

- **PostgreSQL Database:** Port `55432` mapped locally (internal 5432). Database migrations and initial seeds are loaded automatically from `deploy/postgres/init/` (e.g., `13_generic_workflow_rbac.sql`).
- **Redis Cache:** Port `56379` mapped locally. Handles caching and lock mechanisms.
- **Minio S3 Storage:** Ports `9100` (API) and `9101` (Console) mapped locally. Holds signed, encrypted PDFs and documents.
- **Nginx Web Edge:** Port `8088`. Proxies all requests:
  - `/readyz`, `/healthz` -> Server health gates.
  - `/api/v1/.../stream` -> Server SSE routes (EventSource).
  - `/api/*` -> Server REST JSON routes.

---

## 3. Database Schema Mapping
The sync server uses a PostgreSQL mirror of the desktop client's SQLite schemas:
- `employees`: Holds master record, status (`active`/`terminated`), and bitmask clearances.
- `ui_modules`: Holds L1 groups (`people`, `time`, `money`, `growth`, `pulse`, `intel`, `control`).
- `ui_components`: Holds views (e.g. `compensation/HikeSanctionGate` mapped to parent modules).
- `permissions` & `role_permissions`: Mapped permission actions (e.g., `READ`, `APPROVE`) assigned to Role IDs.
