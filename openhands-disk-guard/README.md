# OpenHands Disk Guard

A small, dependency-free Python guard that keeps an OpenHands sandbox (or a
normal Linux host) from running out of disk space. It monitors free space and
inodes, and in `safe`/`emergency` mode removes only objects that are provably
disposable. It never touches projects, Git data, backups, conversations,
databases, keys, release artifacts or Docker volumes.

> **Deleting the wrong thing is worse than running out of disk.** Every
> ambiguous case is skipped and logged.

## Files

| File | Purpose |
| --- | --- |
| `disk_guard.py` | Monitor and cleanup engine (Python 3, stdlib only) |
| `config.json` | Thresholds, allow-lists and protected paths |
| `install.sh` | Installs exactly one scheduler (systemd → cron → fallback daemon) |
| `uninstall.sh` | Stops and removes the scheduler; keeps logs |
| `tests/test_disk_guard.py` | 26 tests, all in throwaway directories |
| `logs/` | Audit log, rotated log, lock file, daemon pid |

## Modes

```bash
# Read-only report; exit code 1 when a threshold is breached.
python3 disk_guard.py --mode monitor

# Safe automatic cleanup (only expired temp files, rotated logs, caches).
python3 disk_guard.py --mode safe

# Extended cleanup: shorter temp age and extra configured cache roots.
python3 disk_guard.py --mode emergency

# Show what would be removed, delete nothing.
python3 disk_guard.py --mode safe --dry-run

# Machine-readable output.
python3 disk_guard.py --mode monitor --json

# Run every 15 minutes without a scheduler (used by install.sh fallback).
python3 disk_guard.py --mode safe --daemon --interval 900
```

Exit codes: `0` ok, `1` threshold breached (monitor), `2` configuration or
safety error, `3` another instance holds the lock, `4` a cleanup error occurred.

## Thresholds (`config.json`)

| Setting | Default | Meaning |
| --- | --- | --- |
| `warn_free_percent` | 20 | Warning |
| `safe_free_percent` | 15 | Safe cleanup starts |
| `critical_free_percent` | 10 | Critical |
| `target_free_percent` | 20 | Cleanup stops once reached |
| `warn_free_bytes` | 2 GiB | Absolute warning floor |
| `safe_free_bytes` | 1.5 GiB | Absolute safe floor |
| `critical_free_bytes` | 1 GiB | Absolute critical floor |
| `warn_inode_percent` | 20 | Inode warning |

Both percentages **and** absolute bytes are checked; whichever is lower wins.

## What may be removed

1. **Temporary entries** directly inside `cleanup.temp_roots` (default `/tmp`)
   whose names match `temp_patterns` (`zps-*`, `pytest-*`, `cargo-target-*`) and
   are older than `temp_min_age_minutes` (24 h; 1 h in emergency).
2. **Rotated logs** matching `log_patterns` (`*.log.1`, `*.log.gz`, `*.log.old`)
   older than 7 days. An active `app.log` is never matched.
3. **Explicit cache roots** from `cleanup.cache_roots` (and
   `emergency_cache_roots` in emergency mode). Empty by default.
4. **Docker build cache** via `docker builder prune --filter until=168h`.
   Images, containers and volumes are never pruned. If any container is running,
   the build cache is skipped (conservative default).

## What is never removed

- Git repositories, `.git`, working trees, uncommitted changes, branches, tags;
- user projects, `/workspace/project`, backups (`/workspace/project/.backups`);
- OpenHands conversations/state (`~/.openhands`, `/workspace/.openhands-*`);
- databases (`*.db`, `*.sqlite*`), project files (`*.zpproj`);
- API keys and secrets (`*.key`, `*.pem`, `*.env`, `.ssh`, `.gnupg`);
- release artifacts (`releases/`), `/mnt/data`, `/root`, `/var/lib/docker`;
- Docker volumes, images and running containers;
- anything whose safety cannot be proven.

The guard also refuses a cleanup root of `/` and ignores a configuration with
unknown or contradictory thresholds.

## Safety mechanisms

- **Single instance** — `fcntl.flock` lock; a parallel run exits with code 3.
- **Allowed-root check** — a candidate must resolve inside its configured root.
- **Symlink refusal** — symlinks are skipped; `shutil.rmtree` never follows
  symlinked directories.
- **Protected paths** — resolved against `protected_paths`, protected names
  (`.git`, `releases`, `conversations`, …) and protected suffixes.
- **Ownership** — only files owned by the current user or root are considered.
- **Active-process check** — `/proc/<pid>/fd` and `/proc/<pid>/cwd` are scanned;
  a file or directory used by any process is skipped. If `/proc` cannot be read,
  the object is treated as in use.
- **Per-run byte limit** — `max_delete_bytes_per_run` (20 GiB by default).
- **Audit log** — every deletion and every skip is logged; the log rotates at
  2 MiB with 3 backups. If the audit log cannot be opened, cleanup refuses to
  delete anything.
- **Fail closed** — a corrupt config, invalid thresholds or an unknown state
  aborts before any deletion.

## Installation

```bash
./install.sh --dry-run           # show the plan
./install.sh --mode safe         # install one scheduler
./uninstall.sh                   # stop and remove it
```

`install.sh` chooses exactly one scheduler:

1. **systemd** — system unit when running as root, otherwise a user unit
   (`~/.config/systemd/user`). A timer runs every 15 minutes and on boot.
2. **cron** — only when the `cron` daemon is actually running.
3. **Fallback daemon** — `setsid nohup … --daemon --interval 900`. This is
   **sandbox-only**: it does not survive sandbox recreation. It is never
   presented as a persistent service.

## Environment findings in this sandbox

Checked directly, not assumed:

| Capability | Result |
| --- | --- |
| PID 1 | `openhands-agent` (no systemd as PID 1) |
| `/run/systemd/system` | absent |
| `crontab` / running `cron` | not installed |
| Docker CLI | installed; **no daemon socket** (`/var/run/docker.sock` absent) |
| Docker volumes | not available to the sandbox |
| `/workspace` | separate ext4 mount (`/dev/nvme0n2`) |
| Persistence | sandbox filesystem is not a guaranteed persistent host |
| Root access | passwordless `sudo` inside the sandbox only |

Therefore the guard cannot be installed as a **persistent host service** from
this sandbox. `install.sh` installs the fallback daemon and reports
`INSTALLED — SANDBOX ONLY`; on a real host with systemd or cron it installs a
persistent unit/timer instead.

## Testing

```bash
cd openhands-disk-guard
python3 -m unittest discover -s tests -v
```

The suite covers: monitor levels, inode shortage, safe/emergency/dry-run,
protected directories, `.git`, symlinks, traversal, ownership, active files and
processes, lock contention, corrupt config, invalid thresholds, deletion errors,
per-run byte limit, target-space stop, rotated logs, relative log roots, Docker
absent/busy, and the CLI JSON contract. No test fills the real disk.

## Limitations

- The fallback daemon is not persistent across sandbox recreation.
- Docker cleanup requires a reachable Docker daemon; none is available here, so
  only the skip path was exercised.
- The guard is Linux-oriented (`/proc`, `statvfs`, `flock`).
- It does not manage quotas, only free space and inodes.
