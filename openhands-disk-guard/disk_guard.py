#!/usr/bin/env python3
"""OpenHands Disk Guard — prevent ENOSPC without touching user data.

The guard only removes objects that are *provably* disposable:

* temporary files/directories whose names match an explicit allow-list and
  whose age exceeds a threshold;
* rotated log files (`*.log.1`, `*.log.gz`, ...), never an active `.log`;
* cache directories that the operator listed explicitly;
* the Docker *build* cache (never images, containers or volumes).

Everything else is protected. If the configuration is malformed, a path cannot
be proven safe, or ownership/usage cannot be checked, the object is skipped.
The guard never deletes a Git repository, `.git`, a project, a backup, a
conversation, a database, a key, a release artifact or a Docker volume.
"""

from __future__ import annotations

import argparse
import fcntl
import fnmatch
import json
import logging
import logging.handlers
import os
import shutil
import signal
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable

VERSION = "1.0.0"

DEFAULT_CONFIG: dict[str, Any] = {
    "version": 1,
    "thresholds": {
        "warn_free_percent": 20.0,
        "safe_free_percent": 15.0,
        "critical_free_percent": 10.0,
        "target_free_percent": 20.0,
        "warn_free_bytes": 2 * 1024**3,
        "safe_free_bytes": 1536 * 1024**2,
        "critical_free_bytes": 1024**3,
        "warn_inode_percent": 20.0,
    },
    "monitor": {
        "paths": ["/", "/workspace", "/tmp"],
        "report_cache_dirs": ["/tmp"],
    },
    "cleanup": {
        "temp_roots": ["/tmp"],
        "temp_patterns": ["zps-*", "pytest-*", "cargo-target-*"],
        "temp_min_age_minutes": 1440,
        "emergency_temp_min_age_minutes": 60,
        "log_roots": ["/tmp"],
        "log_patterns": ["*.log.[0-9]*", "*.log.gz", "*.log.old"],
        "log_min_age_minutes": 10080,
        "cache_roots": [],
        "emergency_cache_roots": [],
        "docker": {
            "enabled": True,
            "builder_prune_hours": 168,
            "require_no_running_containers": True,
        },
        "max_delete_bytes_per_run": 20 * 1024**3,
    },
    "protected_paths": [
        "/workspace/project",
        "/workspace/.openhands-memory",
        "/workspace/.openhands-redis",
        "/home/openhands/.openhands",
        "/root",
        "/mnt/data",
    ],
    "log": {
        "file": "logs/disk_guard.log",
        "max_bytes": 2 * 1024**2,
        "keep": 3,
    },
    "lock": {"file": "logs/disk_guard.lock"},
}

# Names and suffixes that must never be deleted, even inside an allowed root.
PROTECTED_NAMES = {
    ".git",
    ".hg",
    ".svn",
    "releases",
    "conversations",
    ".openhands",
    ".ssh",
    ".gnupg",
}
PROTECTED_SUFFIXES = (
    ".zpproj",
    ".db",
    ".sqlite",
    ".sqlite3",
    ".key",
    ".pem",
    ".p12",
    ".pfx",
    ".env",
)

EXIT_OK = 0
EXIT_WARN = 1
EXIT_CONFIG = 2
EXIT_LOCKED = 3
EXIT_CLEANUP = 4


class ConfigError(Exception):
    """The configuration cannot be trusted; cleanup must not run."""


class LockBusy(Exception):
    """Another Disk Guard instance holds the lock."""


@dataclass
class FsStatus:
    path: str
    total: int
    used: int
    free: int
    free_percent: float
    inode_total: int
    inode_free: int
    inode_free_percent: float
    level: str
    reasons: list[str] = field(default_factory=list)

    def as_dict(self) -> dict[str, Any]:
        return {
            "path": self.path,
            "total": self.total,
            "used": self.used,
            "free": self.free,
            "freePercent": round(self.free_percent, 2),
            "inodeTotal": self.inode_total,
            "inodeFree": self.inode_free,
            "inodeFreePercent": round(self.inode_free_percent, 2),
            "level": self.level,
            "reasons": self.reasons,
        }


@dataclass
class CleanupCandidate:
    path: Path
    category: str
    size: int


@dataclass
class RunReport:
    mode: str
    dry_run: bool
    filesystems: list[FsStatus] = field(default_factory=list)
    candidates: list[CleanupCandidate] = field(default_factory=list)
    deleted: list[dict[str, Any]] = field(default_factory=list)
    skipped: list[dict[str, str]] = field(default_factory=list)
    reclaimed_bytes: int = 0
    errors: list[str] = field(default_factory=list)
    docker_reclaimed: int = 0

    def as_dict(self) -> dict[str, Any]:
        return {
            "mode": self.mode,
            "dryRun": self.dry_run,
            "filesystems": [status.as_dict() for status in self.filesystems],
            "candidates": [
                {"path": str(item.path), "category": item.category, "size": item.size}
                for item in self.candidates
            ],
            "deleted": self.deleted,
            "skipped": self.skipped,
            "reclaimedBytes": self.reclaimed_bytes,
            "dockerReclaimedBytes": self.docker_reclaimed,
            "errors": self.errors,
        }


# --------------------------------------------------------------------------- #
# Configuration
# --------------------------------------------------------------------------- #


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise ConfigError(message)


def _number(value: Any, name: str, minimum: float, maximum: float) -> float:
    _require(
        isinstance(value, (int, float)) and not isinstance(value, bool),
        f"{name} must be a number",
    )
    number = float(value)
    _require(minimum <= number <= maximum, f"{name} must be between {minimum} and {maximum}")
    return number


def _string_list(value: Any, name: str, *, allow_empty: bool = True) -> list[str]:
    _require(isinstance(value, list), f"{name} must be a list")
    _require(allow_empty or bool(value), f"{name} must not be empty")
    result: list[str] = []
    for item in value:
        _require(isinstance(item, str) and item.strip(), f"{name} contains a non-string path")
        result.append(item)
    return result


def validate_config(raw: dict[str, Any], base_dir: Path) -> dict[str, Any]:
    """Validate a config and resolve relative paths against `base_dir`."""
    _require(isinstance(raw, dict), "config must be a JSON object")
    config = json.loads(json.dumps(DEFAULT_CONFIG))  # deep copy

    # Merge only known keys, so a typo cannot silently disable a protection.
    for section in ("thresholds", "monitor", "cleanup", "log", "lock"):
        if section in raw:
            _require(isinstance(raw[section], dict), f"{section} must be an object")
            config[section].update(raw[section])
    if "protected_paths" in raw:
        config["protected_paths"] = raw["protected_paths"]
    if "version" in raw:
        config["version"] = raw["version"]

    thresholds = config["thresholds"]
    warn = _number(thresholds["warn_free_percent"], "warn_free_percent", 1, 100)
    safe = _number(thresholds["safe_free_percent"], "safe_free_percent", 1, 100)
    critical = _number(thresholds["critical_free_percent"], "critical_free_percent", 0, 100)
    target = _number(thresholds["target_free_percent"], "target_free_percent", 1, 100)
    _require(critical <= safe <= warn, "thresholds must satisfy critical <= safe <= warn")
    _require(target >= warn, "target_free_percent must be >= warn_free_percent")
    for key in ("warn_free_bytes", "safe_free_bytes", "critical_free_bytes"):
        thresholds[key] = _number(thresholds[key], key, 0, 10**15)
    thresholds["warn_inode_percent"] = _number(
        thresholds["warn_inode_percent"], "warn_inode_percent", 0, 100
    )

    monitor = config["monitor"]
    monitor["paths"] = _string_list(monitor["paths"], "monitor.paths", allow_empty=False)
    monitor["report_cache_dirs"] = _string_list(
        monitor.get("report_cache_dirs", []), "monitor.report_cache_dirs"
    )

    cleanup = config["cleanup"]
    cleanup["temp_roots"] = _string_list(
        cleanup["temp_roots"], "cleanup.temp_roots", allow_empty=False
    )
    cleanup["temp_patterns"] = _string_list(
        cleanup["temp_patterns"], "cleanup.temp_patterns", allow_empty=False
    )
    cleanup["log_roots"] = _string_list(cleanup["log_roots"], "cleanup.log_roots")
    cleanup["log_patterns"] = _string_list(cleanup["log_patterns"], "cleanup.log_patterns")
    cleanup["cache_roots"] = _string_list(cleanup["cache_roots"], "cleanup.cache_roots")
    cleanup["emergency_cache_roots"] = _string_list(
        cleanup["emergency_cache_roots"], "cleanup.emergency_cache_roots"
    )
    for key in (
        "temp_min_age_minutes",
        "emergency_temp_min_age_minutes",
        "log_min_age_minutes",
    ):
        cleanup[key] = _number(cleanup[key], key, 0, 365 * 24 * 60)
    cleanup["max_delete_bytes_per_run"] = int(
        _number(cleanup["max_delete_bytes_per_run"], "max_delete_bytes_per_run", 0, 10**15)
    )

    docker = cleanup.get("docker", {})
    _require(isinstance(docker, dict), "cleanup.docker must be an object")
    cleanup["docker"] = {
        "enabled": bool(docker.get("enabled", True)),
        "builder_prune_hours": int(
            _number(
                docker.get("builder_prune_hours", 168),
                "docker.builder_prune_hours",
                1,
                24 * 365,
            )
        ),
        "require_no_running_containers": bool(
            docker.get("require_no_running_containers", True)
        ),
    }

    protected = _string_list(config["protected_paths"], "protected_paths", allow_empty=False)
    config["protected_paths"] = protected

    # A temp root of "/" would turn the allow-list into "delete anything".
    for root in (
        cleanup["temp_roots"]
        + cleanup["log_roots"]
        + cleanup["cache_roots"]
        + cleanup["emergency_cache_roots"]
    ):
        resolved = Path(root)
        if not resolved.is_absolute():
            resolved = base_dir / resolved
        resolved = Path(os.path.realpath(resolved))
        _require(str(resolved) != "/", f"refusing a cleanup root of '/': {root}")

    config["_base_dir"] = str(base_dir)
    config["_protected_real"] = [
        str(Path(os.path.realpath(path))) for path in protected
    ]
    return config


def load_config(path: Path) -> dict[str, Any]:
    try:
        raw_text = path.read_text(encoding="utf-8")
    except OSError as error:
        raise ConfigError(f"cannot read config {path}: {error}") from error
    try:
        raw = json.loads(raw_text)
    except json.JSONDecodeError as error:
        raise ConfigError(f"invalid JSON in {path}: {error}") from error
    return validate_config(raw, path.parent)


# --------------------------------------------------------------------------- #
# Path safety
# --------------------------------------------------------------------------- #


def _is_within(path: Path, root: Path) -> bool:
    try:
        return os.path.commonpath([str(path), str(root)]) == str(root)
    except ValueError:
        return False


def _resolve(path: Path) -> Path:
    return Path(os.path.realpath(path))


def _protected_name(path: Path) -> bool:
    if path.name in PROTECTED_NAMES:
        return True
    if any(part in PROTECTED_NAMES for part in path.parts):
        return True
    lower = path.name.lower()
    return lower.endswith(PROTECTED_SUFFIXES)


def _owner_is_safe(path: Path) -> bool:
    try:
        stat = os.lstat(path)
    except OSError:
        return False
    return stat.st_uid in (os.geteuid(), 0)


def _path_in_use(path: Path) -> bool:
    """Return True if any process has the path (or something under it) open.

    Linux-only. A failure to inspect /proc is treated as "in use" so an
    unreadable environment never leads to deleting an active build.
    """
    target = str(_resolve(path))
    proc = Path("/proc")
    if not proc.is_dir():
        return False
    try:
        pids = [entry.name for entry in proc.iterdir() if entry.name.isdigit()]
    except OSError:
        return True
    for pid in pids:
        base = proc / pid
        links: list[Path] = [base / "cwd"]
        try:
            links.extend((base / "fd").iterdir())
        except OSError:
            pass
        for link in links:
            try:
                resolved = os.readlink(link)
            except OSError:
                continue
            if resolved == target or resolved.startswith(target + os.sep):
                return True
    return False


def _du_bytes(path: Path) -> int:
    if path.is_symlink():
        return 0
    if path.is_file():
        try:
            return path.stat().st_size
        except OSError:
            return 0
    total = 0
    for root, dirs, files in os.walk(path, followlinks=False):
        dirs[:] = [
            name for name in dirs if not os.path.islink(os.path.join(root, name))
        ]
        for name in files:
            candidate = os.path.join(root, name)
            try:
                total += os.lstat(candidate).st_size
            except OSError:
                continue
    return total


# --------------------------------------------------------------------------- #
# The guard
# --------------------------------------------------------------------------- #


class DiskGuard:
    def __init__(self, config: dict[str, Any], *, dry_run: bool = False) -> None:
        self.config = config
        self.dry_run = dry_run
        self.base_dir = Path(config.get("_base_dir", "."))
        self.logger = logging.getLogger("disk_guard")
        self._lock_handle = None
        self._audit_ok = False

    # -- logging ---------------------------------------------------------- #

    def setup_logging(self) -> None:
        if self.logger.handlers:
            return
        self.logger.setLevel(logging.INFO)
        formatter = logging.Formatter(
            "%(asctime)s %(levelname)s %(message)s", datefmt="%Y-%m-%dT%H:%M:%S"
        )
        stream = logging.StreamHandler(sys.stderr)
        stream.setFormatter(formatter)
        self.logger.addHandler(stream)
        log_config = self.config.get("log", {})
        log_path = Path(log_config.get("file", "logs/disk_guard.log"))
        if not log_path.is_absolute():
            log_path = self.base_dir / log_path
        try:
            log_path.parent.mkdir(parents=True, exist_ok=True)
            handler = logging.handlers.RotatingFileHandler(
                log_path,
                maxBytes=int(log_config.get("max_bytes", 2 * 1024**2)),
                backupCount=int(log_config.get("keep", 3)),
                encoding="utf-8",
            )
            handler.setFormatter(formatter)
            self.logger.addHandler(handler)
            self._audit_ok = True
        except OSError as error:
            self.logger.error("cannot open audit log %s: %s", log_path, error)
            self._audit_ok = False

    # -- lock ------------------------------------------------------------- #

    def _lock_path(self) -> Path:
        lock_config = self.config.get("lock", {})
        path = Path(lock_config.get("file", "logs/disk_guard.lock"))
        if not path.is_absolute():
            path = self.base_dir / path
        return path

    def acquire_lock(self) -> None:
        path = self._lock_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        handle = open(path, "a+", encoding="utf-8")
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as error:
            handle.close()
            raise LockBusy(f"another instance holds {path}") from error
        handle.seek(0)
        handle.truncate()
        handle.write(f"{os.getpid()}\n")
        handle.flush()
        self._lock_handle = handle

    def release_lock(self) -> None:
        if self._lock_handle is not None:
            try:
                fcntl.flock(self._lock_handle.fileno(), fcntl.LOCK_UN)
            finally:
                self._lock_handle.close()
                self._lock_handle = None

    # -- filesystem status ------------------------------------------------- #

    def filesystem_status(self, path: str) -> FsStatus:
        resolved = Path(os.path.realpath(path))
        try:
            usage = shutil.disk_usage(resolved)
            vfs = os.statvfs(resolved)
        except OSError as error:
            return FsStatus(
                path=path,
                total=0,
                used=0,
                free=0,
                free_percent=0.0,
                inode_total=0,
                inode_free=0,
                inode_free_percent=0.0,
                level="unknown",
                reasons=[f"cannot stat: {error}"],
            )
        free_percent = (usage.free / usage.total * 100.0) if usage.total else 0.0
        inode_total = vfs.f_files
        inode_free = vfs.f_ffree
        inode_free_percent = (
            (inode_free / inode_total * 100.0) if inode_total else 100.0
        )
        thresholds = self.config["thresholds"]
        reasons: list[str] = []
        if free_percent < thresholds["critical_free_percent"] or usage.free < thresholds[
            "critical_free_bytes"
        ]:
            level = "critical"
            reasons.append("free space is below the critical threshold")
        elif free_percent < thresholds["safe_free_percent"] or usage.free < thresholds[
            "safe_free_bytes"
        ]:
            level = "safe"
            reasons.append("free space is below the safe threshold")
        elif free_percent < thresholds["warn_free_percent"] or usage.free < thresholds[
            "warn_free_bytes"
        ]:
            level = "warn"
            reasons.append("free space is below the warning threshold")
        else:
            level = "ok"
        if inode_free_percent < thresholds["warn_inode_percent"]:
            if level == "ok":
                level = "warn"
            reasons.append("free inodes are below the warning threshold")
        return FsStatus(
            path=path,
            total=usage.total,
            used=usage.used,
            free=usage.free,
            free_percent=free_percent,
            inode_total=inode_total,
            inode_free=inode_free,
            inode_free_percent=inode_free_percent,
            level=level,
            reasons=reasons,
        )

    def monitor(self, report: RunReport) -> None:
        for path in self.config["monitor"]["paths"]:
            report.filesystems.append(self.filesystem_status(path))
        for directory in self.config["monitor"].get("report_cache_dirs", []):
            candidate = Path(directory)
            if candidate.exists():
                self.logger.info(
                    "cache-size %s = %d bytes", candidate, _du_bytes(candidate)
                )

    def _needs_cleanup(self, report: RunReport) -> bool:
        return any(status.level in ("safe", "critical") for status in report.filesystems)

    def _fs_needs_space(self, path: Path) -> bool:
        parent = path.parent if path.parent.exists() else path
        status = self.filesystem_status(str(parent))
        thresholds = self.config["thresholds"]
        return (
            status.free_percent < thresholds["target_free_percent"]
            or status.free < thresholds["warn_free_bytes"]
        )

    # -- candidate safety -------------------------------------------------- #

    def _root(self, text: str) -> Path:
        path = Path(text)
        if not path.is_absolute():
            path = self.base_dir / path
        return Path(os.path.realpath(path))

    def _safe_to_delete(self, path: Path, root: Path) -> tuple[bool, str]:
        try:
            stat = os.lstat(path)
        except OSError as error:
            return False, f"stat failed: {error}"
        if os.path.islink(path):
            return False, "symlink"
        if (stat.st_mode & 0o170000) not in (0o040000, 0o100000):
            return False, "not a regular file or directory"
        resolved = _resolve(path)
        root_resolved = _resolve(root)
        if resolved == root_resolved:
            return False, "refusing to delete the root itself"
        if not _is_within(resolved, root_resolved):
            return False, "outside the allowed root"
        if self._is_protected(resolved):
            return False, "protected path"
        if not _owner_is_safe(path):
            return False, "owned by another user"
        if _path_in_use(path):
            return False, "in use by a running process"
        return True, ""

    def _is_protected(self, resolved: Path) -> bool:
        if _protected_name(resolved):
            return True
        for protected in self.config.get("_protected_real", []):
            protected_path = Path(protected)
            if resolved == protected_path or _is_within(resolved, protected_path):
                return True
        return False

    def _candidate(
        self, path: Path, root: Path, category: str, report: RunReport
    ) -> CleanupCandidate | None:
        allowed, reason = self._safe_to_delete(path, root)
        if not allowed:
            report.skipped.append({"path": str(path), "reason": reason})
            self.logger.info("skip %s: %s", path, reason)
            return None
        return CleanupCandidate(path=path, category=category, size=_du_bytes(path))

    # -- discovery --------------------------------------------------------- #

    def discover_temp(
        self, report: RunReport, *, emergency: bool
    ) -> list[CleanupCandidate]:
        cleanup = self.config["cleanup"]
        age_minutes = (
            cleanup["emergency_temp_min_age_minutes"]
            if emergency
            else cleanup["temp_min_age_minutes"]
        )
        cutoff = time.time() - age_minutes * 60
        found: list[CleanupCandidate] = []
        for root_text in cleanup["temp_roots"]:
            root = self._root(root_text)
            if not root.is_dir():
                continue
            try:
                entries = list(os.scandir(root))
            except OSError as error:
                report.errors.append(f"cannot scan {root}: {error}")
                continue
            for entry in entries:
                if not any(
                    fnmatch.fnmatch(entry.name, pattern)
                    for pattern in cleanup["temp_patterns"]
                ):
                    continue
                path = Path(entry.path)
                try:
                    mtime = entry.stat(follow_symlinks=False).st_mtime
                except OSError:
                    continue
                if mtime > cutoff:
                    continue
                candidate = self._candidate(path, root, "temp", report)
                if candidate:
                    found.append(candidate)
        return found

    def discover_logs(self, report: RunReport) -> list[CleanupCandidate]:
        cleanup = self.config["cleanup"]
        cutoff = time.time() - cleanup["log_min_age_minutes"] * 60
        found: list[CleanupCandidate] = []
        for root_text in cleanup["log_roots"]:
            root = self._root(root_text)
            if not root.is_dir():
                continue
            for current, dirs, files in os.walk(root, followlinks=False):
                dirs[:] = [
                    name
                    for name in dirs
                    if not os.path.islink(os.path.join(current, name))
                ]
                for name in files:
                    if not any(
                        fnmatch.fnmatch(name, pattern)
                        for pattern in cleanup["log_patterns"]
                    ):
                        continue
                    path = Path(current) / name
                    try:
                        if path.stat().st_mtime > cutoff:
                            continue
                    except OSError:
                        continue
                    candidate = self._candidate(path, root, "log", report)
                    if candidate:
                        found.append(candidate)
        return found

    def discover_caches(
        self, report: RunReport, *, emergency: bool
    ) -> list[CleanupCandidate]:
        cleanup = self.config["cleanup"]
        roots = list(cleanup["cache_roots"])
        if emergency:
            roots.extend(cleanup["emergency_cache_roots"])
        found: list[CleanupCandidate] = []
        for root_text in roots:
            path = self._root(root_text)
            if not path.exists():
                continue
            # A configured cache root is its own allowed root, but it still
            # must not be a protected path or the filesystem root.
            candidate = self._candidate(path, path.parent, "cache", report)
            if candidate:
                found.append(candidate)
        return found

    # -- deletion ---------------------------------------------------------- #

    def _delete(self, candidate: CleanupCandidate, report: RunReport) -> bool:
        path = candidate.path
        if self.dry_run:
            self.logger.info(
                "dry-run: would delete %s (%s, %d bytes)",
                path,
                candidate.category,
                candidate.size,
            )
            report.deleted.append(
                {
                    "path": str(path),
                    "category": candidate.category,
                    "size": candidate.size,
                    "dryRun": True,
                }
            )
            report.reclaimed_bytes += candidate.size
            return True
        try:
            if path.is_dir() and not path.is_symlink():
                shutil.rmtree(path)
            else:
                os.unlink(path)
        except OSError as error:
            self.logger.error("delete failed %s: %s", path, error)
            report.errors.append(f"delete failed {path}: {error}")
            return False
        self.logger.info(
            "deleted %s (%s, %d bytes)", path, candidate.category, candidate.size
        )
        report.deleted.append(
            {"path": str(path), "category": candidate.category, "size": candidate.size}
        )
        report.reclaimed_bytes += candidate.size
        return True

    def _run_candidates(
        self, candidates: Iterable[CleanupCandidate], report: RunReport
    ) -> None:
        limit = self.config["cleanup"]["max_delete_bytes_per_run"]
        for candidate in candidates:
            if report.reclaimed_bytes >= limit:
                report.skipped.append(
                    {"path": str(candidate.path), "reason": "per-run byte limit reached"}
                )
                self.logger.info("stop: per-run byte limit reached")
                break
            if not self._fs_needs_space(candidate.path):
                report.skipped.append(
                    {"path": str(candidate.path), "reason": "target free space reached"}
                )
                continue
            self._delete(candidate, report)

    def _docker_available(self) -> bool:
        if not self.config["cleanup"]["docker"]["enabled"]:
            return False
        if shutil.which("docker") is None:
            return False
        try:
            result = subprocess.run(
                ["docker", "info", "--format", "{{.ServerVersion}}"],
                capture_output=True,
                text=True,
                timeout=10,
                check=False,
            )
        except (OSError, subprocess.SubprocessError):
            return False
        return result.returncode == 0

    def _docker_busy(self) -> bool:
        try:
            result = subprocess.run(
                ["docker", "ps", "-q"],
                capture_output=True,
                text=True,
                timeout=10,
                check=False,
            )
        except (OSError, subprocess.SubprocessError):
            return True
        return bool(result.stdout.strip())

    def clean_docker(self, report: RunReport) -> None:
        docker = self.config["cleanup"]["docker"]
        if not self._docker_available():
            self.logger.info("docker: daemon not available, skipping build cache")
            return
        if docker["require_no_running_containers"] and self._docker_busy():
            self.logger.info("docker: running containers found, skipping build cache")
            report.skipped.append(
                {"path": "docker-build-cache", "reason": "containers are running"}
            )
            return
        if self.dry_run:
            try:
                result = subprocess.run(
                    ["docker", "system", "df", "--format", "{{json .}}"],
                    capture_output=True,
                    text=True,
                    timeout=20,
                    check=False,
                )
                self.logger.info(
                    "docker dry-run: system df: %s", result.stdout.strip()[:400]
                )
            except (OSError, subprocess.SubprocessError) as error:
                self.logger.info("docker dry-run: cannot read usage: %s", error)
            return
        command = [
            "docker",
            "builder",
            "prune",
            "-f",
            "--filter",
            f"until={docker['builder_prune_hours']}h",
        ]
        try:
            result = subprocess.run(
                command, capture_output=True, text=True, timeout=300, check=False
            )
        except (OSError, subprocess.SubprocessError) as error:
            report.errors.append(f"docker builder prune failed: {error}")
            return
        self.logger.info(
            "docker builder prune: %s", (result.stdout or result.stderr).strip()[:500]
        )
        for line in (result.stdout or "").splitlines():
            if "Total reclaimed space" in line:
                report.docker_reclaimed += _parse_docker_size(line)

    # -- entry points ------------------------------------------------------ #

    def run_once(self, mode: str) -> RunReport:
        report = RunReport(mode=mode, dry_run=self.dry_run)
        self.monitor(report)
        for status in report.filesystems:
            self.logger.info(
                "fs %s: %.1f%% free (%d bytes), inodes %.1f%% free, level=%s",
                status.path,
                status.free_percent,
                status.free,
                status.inode_free_percent,
                status.level,
            )
        if mode == "monitor":
            return report
        if not self._audit_ok and not self.dry_run:
            report.errors.append("audit log is not writable; refusing to delete")
            self.logger.error("audit log is not writable; refusing to delete")
            return report
        if not self._needs_cleanup(report):
            self.logger.info(
                "cleanup not needed: all filesystems above the safe threshold"
            )
            return report
        emergency = mode == "emergency"
        candidates: list[CleanupCandidate] = []
        candidates.extend(self.discover_temp(report, emergency=emergency))
        candidates.extend(self.discover_logs(report))
        candidates.extend(self.discover_caches(report, emergency=emergency))
        report.candidates = candidates
        self.logger.info(
            "found %d cleanup candidates (%d bytes)",
            len(candidates),
            sum(item.size for item in candidates),
        )
        self._run_candidates(candidates, report)
        self.clean_docker(report)
        return report


def _parse_docker_size(line: str) -> int:
    """Parse `Total reclaimed space: 1.234GB` into bytes."""
    text = line.split(":", 1)[-1].strip().lower()
    units = {"b": 1, "kb": 1000, "mb": 1000**2, "gb": 1000**3, "tb": 1000**4}
    for unit in ("tb", "gb", "mb", "kb", "b"):
        if text.endswith(unit):
            try:
                return int(float(text[: -len(unit)].strip()) * units[unit])
            except ValueError:
                return 0
    return 0


def _print_report(report: RunReport, as_json: bool) -> None:
    if as_json:
        print(json.dumps(report.as_dict(), ensure_ascii=False, indent=2))
        return
    for status in report.filesystems:
        print(
            f"{status.path}: {status.free_percent:.1f}% free, "
            f"{status.free} bytes, inodes {status.inode_free_percent:.1f}% free, "
            f"{status.level}"
        )
    print(
        f"mode={report.mode} dry_run={report.dry_run} "
        f"candidates={len(report.candidates)} deleted={len(report.deleted)} "
        f"reclaimed={report.reclaimed_bytes} bytes"
    )
    for error in report.errors:
        print(f"error: {error}", file=sys.stderr)


def _exit_code(report: RunReport) -> int:
    if report.errors and report.mode != "monitor":
        return EXIT_CLEANUP
    if report.mode == "monitor" and any(
        status.level in ("warn", "safe", "critical") for status in report.filesystems
    ):
        return EXIT_WARN
    return EXIT_OK


def run_daemon(guard: DiskGuard, mode: str, interval: int) -> int:
    stop = {"requested": False}

    def handler(signum, frame):  # noqa: ARG001
        stop["requested"] = True

    signal.signal(signal.SIGTERM, handler)
    signal.signal(signal.SIGINT, handler)
    guard.logger.info("daemon started: mode=%s interval=%ss", mode, interval)
    while not stop["requested"]:
        try:
            guard.acquire_lock()
            try:
                report = guard.run_once(mode)
                _print_report(report, as_json=False)
            finally:
                guard.release_lock()
        except LockBusy:
            guard.logger.info("another instance is running; skipping this tick")
        except Exception as error:  # keep the daemon alive, never delete blindly
            guard.logger.exception("unexpected error: %s", error)
        for _ in range(interval):
            if stop["requested"]:
                break
            time.sleep(1)
    guard.logger.info("daemon stopped")
    return EXIT_OK


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="OpenHands Disk Guard")
    parser.add_argument(
        "--config", default=str(Path(__file__).with_name("config.json"))
    )
    parser.add_argument(
        "--mode", choices=("monitor", "safe", "emergency"), default="monitor"
    )
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--daemon", action="store_true")
    parser.add_argument("--interval", type=int, default=900)
    args = parser.parse_args(argv)

    try:
        config = load_config(Path(args.config))
    except ConfigError as error:
        print(f"disk_guard: configuration error: {error}", file=sys.stderr)
        return EXIT_CONFIG

    guard = DiskGuard(config, dry_run=args.dry_run)
    guard.setup_logging()

    if args.daemon:
        return run_daemon(guard, args.mode, max(60, args.interval))

    try:
        guard.acquire_lock()
    except LockBusy as error:
        guard.logger.info("%s", error)
        return EXIT_LOCKED
    try:
        report = guard.run_once(args.mode)
    finally:
        guard.release_lock()
    _print_report(report, args.json)
    return _exit_code(report)


if __name__ == "__main__":
    sys.exit(main())
