# Docker Ecosystem — Quickstart

The online half of employee-tracker: every employee-facing surface is reachable over the
network, while the Tauri desktop client keeps its offline queue and syncs to this hub.

## Stack

| Service | Image / Build | Port (host) | Role |
|---|---|---|---|
| `web` | `deploy/Dockerfile.web` (Vite → nginx) | **8088** (public door) | SPA + `/api` reverse proxy |
| `server` | `deploy/Dockerfile.server` (Rust/axum) | 127.0.0.1:8089 | AEGIS-gated sync hub API |
| `postgres` | postgres:16-alpine | 127.0.0.1:55432 | Central HR database (schema auto-applied) |
| `redis` | redis:7-alpine | 127.0.0.1:56379 | Sessions / queues / presence (phase P1+) |
| `minio` | minio/minio | 127.0.0.1:9100 / 9101 | Document-vault object storage |
| `adminer` | adminer (dev profile only) | 127.0.0.1:8090 | DB inspector |

Network split: `edge` (web ⇄ server) and `core` (server ⇄ data stores). Data stores are
never published beyond localhost; the only public door is the web edge.

## Run it

```powershell
Copy-Item .env.example .env        # then change the passwords
docker compose up -d --build       # full ecosystem
docker compose --profile dev up -d # …plus adminer
```

- App: http://localhost:8088 · API health: http://localhost:8088/healthz · readiness: `/readyz`
- Smoke test the offline-punch sync (the seeded demo employee):

```powershell
Invoke-RestMethod -Uri http://localhost:8088/api/v1/sync/punch -Method Post `
  -Headers @{ 'x-workstation-id' = 'WS-DEMO-01' } -ContentType 'application/json' `
  -Body '{"events":[{"employee_id":"00000000-0000-0000-0000-000000000001","event_type":"in","occurred_at":"2026-06-11T09:00:00Z","verified_offline":true,"device_sig":"demo-sig"}]}'
```

## Operations

```powershell
docker compose ps                  # status + health
docker compose logs -f server      # hub logs
docker compose down                # stop (data volumes survive)
docker compose down -v             # stop AND wipe data — destructive, ask first
```

## Production notes (before exposing beyond the LAN)

1. **TLS:** put Caddy/Traefik or a cloud load balancer in front of `web:80` — never serve
   employees plain HTTP across the internet.
2. **Secrets:** rotate every `change-me-dev-only` value; move to Docker secrets or a vault.
3. **Seed row:** delete `EMP-0001` from `deploy/postgres/init/01_init.sql` (and the DB).
4. **Gates:** the hub currently enforces AEGIS G2/G1-lite/G6-lite — complete phases P1–P4
   from `.source_playbook/Middleware/plan.md` before real PII flows through.
5. **Backups:** schedule `pg_dump` off the `pgdata` volume; MinIO versioning on.
