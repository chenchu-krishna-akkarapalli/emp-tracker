# Unified Dev Workflow (Docker)

One command brings up the sync hub **and** all three client surfaces, each
hot-reloading from the same `./src`. Edit a shared component once and web, desktop,
and mobile previews all update — no per-platform build step.

```powershell
docker compose -f docker-compose.yml -f docker-compose.dev.yml up -d --build
```

To make that the default for a bare `docker compose up`, add to `.env`:

```dotenv
COMPOSE_FILE=docker-compose.yml:docker-compose.dev.yml
```

## Surfaces

| Surface | Open | What it is |
|---|---|---|
| **Web** | http://localhost:1420 | Vite dev server with HMR. `/api` is proxied to the hub. |
| **Desktop** | http://localhost:6080/vnc.html | The **Linux** Tauri GUI running in a virtual display (Xvfb), streamed via noVNC. |
| **Mobile** | http://localhost:8100 | Phone-frame preview that iframes the live web app (the Tauri Android webview renders this same bundle). |
| Hub API | http://localhost:8089 | From the base `docker-compose.yml` (unchanged). |

All three share the bind-mounted source, so saving a file hot-reloads every surface
at once (criteria 1 & 4). Each container keeps its **own** `node_modules` / cargo /
gradle caches in named volumes, so the host's folders are never clobbered.

## Building a real Android APK

The mobile container is a full Android SDK + NDK build node (no emulator — see
below). Build an installable APK from the same source on demand:

```powershell
docker compose -f docker-compose.yml -f docker-compose.dev.yml exec mobile pnpm android:build
```

## Build performance (provenance hang, context size, caches)

If a build ever hangs at `resolving provenance for metadata file` or `exporting`,
or the context transfer balloons to gigabytes, it's one of these — all now handled:

- **Provenance/SBOM attestations are disabled** per service (`build.provenance: false`
  in both compose files). These exports are what stall local BuildKit runs. As a
  global belt-and-suspenders you can also export once per shell:
  ```powershell
  $env:BUILDX_NO_DEFAULT_ATTESTATIONS = "1"
  ```
- **Build context is ~0.5 MB**, not gigabytes. The root `.dockerignore` excludes the
  giants — `src-tauri/target` (~43 GB), `src-tauri/gen` (~7 GB), `server/target`
  (~3.4 GB), `node_modules`, `dist`, `.git`. Confirm in any build log: the
  `transferring context:` line should read kilobytes.
- **Cache mounts** keep rebuilds fast (BuildKit, default in Docker 23+):
  - Rust (`Dockerfile.server`): `--mount=type=cache` over the cargo registry, git,
    and `target/` — a code-only change recompiles in seconds, not minutes. The binary
    is `cp`'d out inside the cached `RUN` (cache-mount contents don't enter the image).
  - Node (`Dockerfile.web*`, `.desktop`, `.mobile`): `--mount=type=cache` over the
    pnpm content-addressable store, so installs hit the warm store.
- **WSL2 / Windows friendliness:** none of `target/`, `gen/`, or `node_modules/` is
  copied into the context (no host→daemon I/O thrash), and the dev containers keep
  their `node_modules` / cargo / gradle caches in **named volumes** — never on the
  bind-mounted host path, so there's no cross-filesystem churn.

## Windows-host tradeoffs (read this)

These are inherent to containerizing native GUI/mobile runtimes on Windows/WSL2,
and were chosen deliberately (the "pragmatic previews" path):

- **Desktop = Linux build, not the Windows `.exe`.** The container compiles and runs
  the Linux Tauri app and shows it over noVNC. It's perfect for cross-surface sync
  testing, but to ship the Windows desktop binary you still run `pnpm tauri build`
  natively on the host.
- **No live Android emulator.** A real emulator needs KVM / nested virtualization,
  which Docker Desktop on Windows does not expose to containers. The mobile surface
  is therefore a hot-reloading phone-frame preview plus an APK **build** node — not a
  booting emulator.
- **First desktop boot is slow.** It compiles the Rust core (`src-tauri`) inside the
  container. The cargo registry and target dir are named volumes, so only the first
  run pays that cost.
- **Mobile image is large.** JDK + Android SDK + NDK. Pulled/installed once.

## How it fits the base stack

`docker-compose.dev.yml` is **additive** — it never redeclares `postgres`, `redis`,
or `server`. It attaches the three dev surfaces to the existing `edge` network and
points them at `http://server:8080`. The production `web` (nginx, port 8088) keeps
working alongside the dev `web-dev` (Vite, port 1420); use whichever you need.
