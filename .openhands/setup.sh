#!/usr/bin/env bash
# OpenHands runs this file on every conversation start (Repository Customization).
# Keep it idempotent and non-fatal: a failed step must not block the agent.
set -u

log() { printf '[setup] %s\n' "$*"; }
redis_ok=0

# redis-mcp-server connects to redis://localhost:6379. The sandbox has no IPv6,
# so the server must bind IPv4 only.
ensure_redis() {
  if ! command -v redis-server >/dev/null 2>&1; then
    log "installing redis-server"
    local tmo=""
    command -v timeout >/dev/null 2>&1 && tmo="timeout 120"
    sudo $tmo apt-get update -qq >/dev/null 2>&1 || true
    if ! sudo DEBIAN_FRONTEND=noninteractive $tmo apt-get install -y -qq redis-server >/dev/null 2>&1; then
      log "redis-server install failed; redis MCP stays unavailable"
      return 0
    fi
  fi

  local dir="${ZPS_REDIS_DIR:-/workspace/.openhands-redis}"

  if redis-cli -h 127.0.0.1 ping >/dev/null 2>&1; then
    local cur
    cur=$(redis-cli -h 127.0.0.1 config get dir 2>/dev/null | tail -1)
    if [ -n "$cur" ] && [ "$cur" != "$dir" ]; then
      log "warning: redis runs with dir=$cur, expected $dir; persistence not guaranteed"
    else
      log "redis already running"
    fi
    redis_ok=1
    return 0
  fi

  if ! mkdir -p "$dir" 2>/dev/null; then
    log "cannot create $dir; redis not started"
    return 0
  fi
  chmod 700 "$dir" 2>/dev/null || true

  redis-server --port 6379 --bind 127.0.0.1 --protected-mode yes \
    --dir "$dir" --appendonly yes --appendfsync everysec \
    --daemonize yes --pidfile "$dir/redis.pid" --logfile "$dir/redis.log" >/dev/null 2>&1 || true

  local i
  for i in 1 2 3 4 5; do
    if redis-cli -h 127.0.0.1 ping >/dev/null 2>&1; then
      log "redis started (dir: $dir)"
      redis_ok=1
      return 0
    fi
    sleep 0.2
  done
  log "redis did not start; see $dir/redis.log"
}

# The filesystem MCP server is configured with /workspace /tmp /mnt/data, but
# /mnt/data is not mounted in this sandbox. A fresh server start needs the dir
# to exist, otherwise that root is dropped from the allowed list.
ensure_mnt_data() {
  [ -d /mnt/data ] && return 0
  if sudo mkdir -p /mnt/data 2>/dev/null && sudo chown "$(id -u):$(id -g)" /mnt/data 2>/dev/null; then
    log "created /mnt/data"
  else
    log "could not create /mnt/data"
  fi
}

# Memory MCP writes MEMORY_FILE_PATH here. Keep it outside the repository and
# outside the npx cache so the graph survives a server restart.
ensure_memory_dir() {
  local dir="/workspace/.openhands-memory"
  [ -d "$dir" ] && return 0
  if mkdir -p "$dir" 2>/dev/null; then
    log "created $dir"
  else
    log "could not create $dir"
  fi
}

ensure_redis
ensure_mnt_data
ensure_memory_dir

if [ "$redis_ok" -eq 1 ]; then
  exit 0
fi
log "redis is not reachable; bootstrap incomplete"
exit 1
