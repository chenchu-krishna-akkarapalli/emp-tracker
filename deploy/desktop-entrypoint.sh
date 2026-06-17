#!/usr/bin/env bash
# Boots a headless virtual desktop and runs `tauri dev` inside it, streamed to the
# browser via noVNC. Logs from Vite + the Rust compile appear in `docker logs`.
set -euo pipefail

export DISPLAY=:0
SCREEN_GEOMETRY="${SCREEN_GEOMETRY:-1280x820x24}"

echo "[desktop] starting Xvfb on ${DISPLAY} (${SCREEN_GEOMETRY})"
Xvfb :0 -screen 0 "${SCREEN_GEOMETRY}" -nolisten tcp &
sleep 1

# Minimal window manager so the Tauri window has decorations / can be focused.
fluxbox >/dev/null 2>&1 &

# A session dbus + unlocked gnome-keyring so the core's keyring calls don't hang.
eval "$(dbus-launch --sh-syntax)"
echo -n "" | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1 || true

# VNC server bound to the virtual display, then the noVNC web bridge on :6080.
x11vnc -display :0 -forever -shared -nopw -quiet -bg
websockify --web=/usr/share/novnc 6080 localhost:5900 >/dev/null 2>&1 &

echo "[desktop] noVNC ready → open http://localhost:6080/vnc.html"
echo "[desktop] launching tauri dev (first run compiles the Rust core — be patient)…"

# tauri dev runs `pnpm dev` (Vite) per tauri.conf.json beforeDevCommand, compiles
# src-tauri, and opens the webkit window inside Xvfb.
exec pnpm tauri dev
