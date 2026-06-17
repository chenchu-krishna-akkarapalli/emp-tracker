#!/usr/bin/env bash
# Serves the phone-frame preview (which iframes the live Vite app on :1420, so it
# hot-reloads with the other surfaces) and then idles so the container stays up as
# an Android SDK build node:  docker compose -f docker-compose.dev.yml exec mobile pnpm android:build
set -euo pipefail

echo "[mobile] phone-frame preview → http://localhost:8100/"
echo "[mobile] Android SDK build node ready (ANDROID_HOME=${ANDROID_HOME:-unset})"

# Lightweight static server for the device-frame page.
( cd /preview && python3 -m http.server 8100 >/dev/null 2>&1 ) &

# Keep the container alive for on-demand APK builds via `docker exec`.
exec tail -f /dev/null
