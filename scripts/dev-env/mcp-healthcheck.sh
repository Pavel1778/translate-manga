#!/usr/bin/env bash
# Read-only healthcheck for the MCP toolchain in the OpenHands sandbox.
# The Firecrawl check uses the keyless endpoint, so it spends no credits.
set -u

pass=0
fail=0

ok()   { printf 'PASS  %-34s %s\n' "$1" "${2:-}"; pass=$((pass + 1)); }
bad()  { printf 'FAIL  %-34s %s\n' "$1" "${2:-}"; fail=$((fail + 1)); }
info() { printf 'INFO  %-34s %s\n' "$1" "${2:-}"; }

have() { command -v "$1" >/dev/null 2>&1; }
proc() { pgrep -f "$1" >/dev/null 2>&1; }

# Redis (redis-mcp-server -> redis://localhost:6379)
if have redis-cli && redis-cli -h 127.0.0.1 ping >/dev/null 2>&1; then
  ok "redis" "$(redis-cli -h 127.0.0.1 info server 2>/dev/null | awk -F: '/redis_version/{print $2}')"
else
  bad "redis" "run .openhands/setup.sh"
fi

# Chromium + headless render (Playwright)
if have chromium; then
  ok "chromium" "$(chromium --version 2>/dev/null)"
  if timeout 40 chromium --headless --no-sandbox --disable-gpu --dump-dom about:blank >/dev/null 2>&1; then
    ok "chromium headless render"
  else
    bad "chromium headless render"
  fi
else
  bad "chromium" "not installed"
fi

# Node / npx (stdio MCP servers)
if have node; then ok "node" "$(node -v)"; else bad "node"; fi

# Filesystem MCP roots
missing=""
for d in /workspace /tmp /mnt/data; do [ -d "$d" ] || missing="$missing $d"; done
if [ -z "$missing" ]; then ok "filesystem roots" "/workspace /tmp /mnt/data"; else bad "filesystem roots" "missing:$missing"; fi

# Fetch (network egress)
if curl -fsS --max-time 15 https://example.com >/dev/null 2>&1; then
  ok "fetch / egress"
else
  bad "fetch / egress"
fi

# Firecrawl keyless (free, no API key, no credits)
if curl -fsS --max-time 20 https://api.firecrawl.dev/v2/scrape \
  -X POST -H 'Content-Type: application/json' \
  -d '{"url":"https://example.com","formats":["markdown"]}' 2>/dev/null | grep -q '"success":true'; then
  ok "firecrawl keyless" "no credits spent"
else
  bad "firecrawl keyless"
fi

# stdio MCP servers that are already running in this sandbox
proc "@playwright/mcp"            && ok "mcp playwright"          || bad "mcp playwright"
proc "server-sequential-thinking" && ok "mcp sequential-thinking" || bad "mcp sequential-thinking"
proc "server-everything"          && ok "mcp everything"          || bad "mcp everything"
proc "server-memory"              && ok "mcp memory"              || bad "mcp memory"
proc "mcp-server-fetch"           && ok "mcp fetch"               || bad "mcp fetch"
proc "mcp-server-time"            && ok "mcp time"                || bad "mcp time"
proc "redis-mcp-server"           && ok "mcp redis"               || bad "mcp redis"
proc "server-filesystem"          && ok "mcp filesystem"          || bad "mcp filesystem"
proc "firecrawl-mcp"              && ok "mcp firecrawl"           || bad "mcp firecrawl"

# Browser MCP needs the Chrome extension; the daemon runs but never attaches
# in a headless sandbox. Playwright is the supported path here.
info "mcp browser" "needs Chrome extension; use Playwright"

# VNC is a platform setting, not something the sandbox can enable.
info "vnc" "OH_ENABLE_VNC=${OH_ENABLE_VNC:-unset}"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
