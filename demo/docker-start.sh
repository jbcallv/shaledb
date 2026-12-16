#!/usr/bin/env sh
# Container entrypoint: engine on localhost, API on $PORT (Render sets PORT).
set -eu
cd /app
shale --cache-dir /tmp/shale_cache serve --addr 127.0.0.1:8080 &
ENGINE_PID=$!
trap 'kill $ENGINE_PID 2>/dev/null || true' INT TERM EXIT

# wait for the engine before taking traffic
i=0
until python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8080/health')" 2>/dev/null; do
  i=$((i+1)); [ "$i" -gt 50 ] && { echo "engine did not start"; exit 1; }
  sleep 0.2
done

exec python -m uvicorn api.main:app --host 0.0.0.0 --port "${PORT:-8000}" --proxy-headers --forwarded-allow-ips='*'
