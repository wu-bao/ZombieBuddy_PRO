#!/usr/bin/env bash
# Kill any in-flight `tauri build` before starting a new one: a stale build
# holding the target lock makes the fresh one wait minutes for nothing.
set -u
cd "$(dirname "$0")/.." || exit 1

pids=$(powershell -NoProfile -Command "Get-CimInstance Win32_Process | Where-Object { \$_.Name -eq 'node.exe' -and \$_.CommandLine -like '*tauri build*' } | Select-Object -ExpandProperty ProcessId" 2>/dev/null | tr -d '\r')

for pid in $pids; do
  case "$pid" in
    ''|*[!0-9]*) continue ;;
  esac
  echo "killing stale build (pid $pid)"
  taskkill //F //T //PID "$pid" >/dev/null 2>&1 || true
done

exec npm run tauri build -- "$@"
