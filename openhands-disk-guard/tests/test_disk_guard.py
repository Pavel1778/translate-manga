"""Tests for OpenHands Disk Guard.

Every test runs in a throwaway directory tree. The real disk is never filled
and no production path is touched. Safety tests assert that protected files
survive, which is the property that matters most.
"""

from __future__ import annotations

import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("disk_guard", HERE / "disk_guard.py")
dg = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
sys.modules["disk_guard"] = dg
SPEC.loader.exec_module(dg)


def free_percent(path: Path) -> float:
    usage = shutil.disk_usage(path)
    return usage.free / usage.total * 100.0


class DiskGuardTestCase(unittest.TestCase):
    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp(prefix="zps-dg-test-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        logger = dg.logging.getLogger("disk_guard")
        for handler in list(logger.handlers):
            logger.removeHandler(handler)
        logger.setLevel(dg.logging.INFO)

    def tearDown(self) -> None:
        logger = dg.logging.getLogger("disk_guard")
        for handler in list(logger.handlers):
            logger.removeHandler(handler)
            try:
                handler.close()
            except Exception:
                pass

    def thresholds(self, *, cleanup: bool = True) -> dict:
        percent = free_percent(self.root)
        if cleanup:
            return {
                "warn_free_percent": min(99.9, percent + 4),
                "safe_free_percent": min(99.9, percent + 3),
                "critical_free_percent": min(99.9, percent + 2),
                "target_free_percent": min(100.0, percent + 5),
                "warn_free_bytes": 0,
                "safe_free_bytes": 0,
                "critical_free_bytes": 0,
                "warn_inode_percent": 0,
            }
        return {
            "warn_free_percent": 1,
            "safe_free_percent": 1,
            "critical_free_percent": 0,
            "target_free_percent": 1,
            "warn_free_bytes": 0,
            "safe_free_bytes": 0,
            "critical_free_bytes": 0,
            "warn_inode_percent": 0,
        }

    def config(self, **overrides) -> dict:
        raw = {
            "thresholds": self.thresholds(),
            "monitor": {"paths": [str(self.root)], "report_cache_dirs": []},
            "cleanup": {
                "temp_roots": [str(self.root)],
                "temp_patterns": ["zps-*", "old-*"],
                "temp_min_age_minutes": 60,
                "emergency_temp_min_age_minutes": 0,
                "log_roots": [str(self.root)],
                "log_patterns": ["*.log.[0-9]*", "*.log.gz"],
                "log_min_age_minutes": 60,
                "cache_roots": [],
                "emergency_cache_roots": [],
                "docker": {
                    "enabled": False,
                    "builder_prune_hours": 168,
                    "require_no_running_containers": True,
                },
                "max_delete_bytes_per_run": 10**9,
            },
            "protected_paths": [str(self.root / "zps-protected")],
            "log": {"file": str(self.root / "guard.log"), "max_bytes": 10**6, "keep": 2},
            "lock": {"file": str(self.root / "guard.lock")},
        }
        for section, values in overrides.items():
            if isinstance(values, dict) and isinstance(raw.get(section), dict):
                raw[section].update(values)
            else:
                raw[section] = values
        return dg.validate_config(raw, self.root)

    def guard(self, *, dry_run: bool = False, **overrides) -> "dg.DiskGuard":
        guard = dg.DiskGuard(self.config(**overrides), dry_run=dry_run)
        guard.setup_logging()
        return guard

    def old_file(self, name: str, *, age_minutes: int = 120, content: bytes = b"x") -> Path:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
        stamp = time.time() - age_minutes * 60
        os.utime(path, (stamp, stamp))
        return path

    # -- monitoring -------------------------------------------------------- #

    def test_monitor_reports_ok_when_space_is_plentiful(self) -> None:
        guard = self.guard(thresholds=self.thresholds(cleanup=False))
        report = guard.run_once("monitor")
        self.assertEqual(report.filesystems[0].level, "ok")
        self.assertEqual(dg._exit_code(report), dg.EXIT_OK)

    def test_monitor_detects_low_space(self) -> None:
        usage = type(shutil.disk_usage(self.root))(100, 95, 5)
        original = dg.shutil.disk_usage
        dg.shutil.disk_usage = lambda _path: usage
        self.addCleanup(setattr, dg.shutil, "disk_usage", original)
        guard = self.guard(
            thresholds={
                "warn_free_percent": 20,
                "safe_free_percent": 15,
                "critical_free_percent": 10,
                "target_free_percent": 20,
                "warn_free_bytes": 0,
                "safe_free_bytes": 0,
                "critical_free_bytes": 0,
                "warn_inode_percent": 0,
            }
        )
        report = guard.run_once("monitor")
        self.assertEqual(report.filesystems[0].level, "critical")
        self.assertEqual(dg._exit_code(report), dg.EXIT_WARN)

    def test_monitor_detects_inode_shortage(self) -> None:
        statvfs = os.statvfs(self.root)
        fake = type("Vfs", (), {})()
        fake.f_files = 100
        fake.f_ffree = 3
        fake.f_favail = 3
        fake.f_bsize = statvfs.f_bsize
        fake.f_frsize = statvfs.f_frsize
        fake.f_blocks = statvfs.f_blocks
        fake.f_bfree = statvfs.f_bfree
        fake.f_bavail = statvfs.f_bavail
        original = dg.os.statvfs
        dg.os.statvfs = lambda _path: fake
        self.addCleanup(setattr, dg.os, "statvfs", original)
        thresholds = self.thresholds(cleanup=False)
        thresholds["warn_inode_percent"] = 20
        guard = self.guard(thresholds=thresholds)
        status = guard.filesystem_status(str(self.root))
        self.assertEqual(status.level, "warn")
        self.assertTrue(any("inodes" in reason for reason in status.reasons))

    # -- safe cleanup ------------------------------------------------------ #

    def test_safe_removes_only_expired_matching_temp_files(self) -> None:
        expired = self.old_file("zps-expired")
        fresh = self.old_file("zps-fresh", age_minutes=1)
        unrelated = self.old_file("keep-me", age_minutes=120)
        guard = self.guard()
        report = guard.run_once("safe")
        self.assertFalse(expired.exists(), "expired temp file must be removed")
        self.assertTrue(fresh.exists(), "fresh temp file must stay")
        self.assertTrue(unrelated.exists(), "non-matching file must stay")
        self.assertGreater(report.reclaimed_bytes, 0)

    def test_protected_directory_is_never_deleted(self) -> None:
        protected = self.root / "zps-protected"
        protected.mkdir()
        inside = self.old_file("zps-protected/zps-inside")
        stamp = time.time() - 120 * 60
        os.utime(protected, (stamp, stamp))
        guard = self.guard()
        report = guard.run_once("safe")
        self.assertTrue(protected.exists(), "protected directory must survive")
        self.assertTrue(inside.exists(), "file inside a protected directory must survive")
        self.assertTrue(
            any(item["reason"] == "protected path" for item in report.skipped),
            report.skipped,
        )

    def test_git_directory_is_never_deleted(self) -> None:
        git = self.root / ".git"
        git.mkdir()
        object_file = self.old_file(".git/zps-object")
        stamp = time.time() - 120 * 60
        os.utime(git, (stamp, stamp))
        guard = self.guard(cleanup={"temp_patterns": ["zps-*", "old-*", ".git"]})
        guard.run_once("safe")
        self.assertTrue(git.exists())
        self.assertTrue(object_file.exists())

    def test_symlink_is_skipped_and_its_target_survives(self) -> None:
        outside = self.root.parent / f"{self.root.name}-outside.txt"
        outside.write_text("important", encoding="utf-8")
        self.addCleanup(outside.unlink, missing_ok=True)
        link = self.root / "zps-link"
        link.symlink_to(outside)
        guard = self.guard()
        guard.run_once("safe")
        self.assertTrue(outside.exists(), "symlink target must survive")
        self.assertTrue(link.is_symlink(), "the symlink itself is not a candidate")

    def test_path_outside_allowed_root_is_rejected(self) -> None:
        outside = self.root.parent / f"{self.root.name}-outside"
        outside.mkdir()
        self.addCleanup(shutil.rmtree, outside, ignore_errors=True)
        guard = self.guard()
        allowed, reason = guard._safe_to_delete(outside, self.root)
        self.assertFalse(allowed)
        self.assertIn("outside", reason)

    def test_dry_run_deletes_nothing(self) -> None:
        expired = self.old_file("zps-expired")
        guard = self.guard(dry_run=True)
        report = guard.run_once("safe")
        self.assertTrue(expired.exists(), "dry run must not delete")
        self.assertTrue(report.deleted)
        self.assertTrue(all(item.get("dryRun") for item in report.deleted))

    def test_per_run_byte_limit_stops_after_first_file(self) -> None:
        first = self.old_file("zps-one", content=b"a" * 100)
        second = self.old_file("zps-two", content=b"b" * 100)
        guard = self.guard(cleanup={"max_delete_bytes_per_run": 1})
        report = guard.run_once("safe")
        remaining = [path for path in (first, second) if path.exists()]
        self.assertEqual(len(remaining), 1, "only one file may be removed")
        self.assertTrue(
            any("byte limit" in item["reason"] for item in report.skipped),
            report.skipped,
        )

    def test_target_free_space_reached_skips_deletion(self) -> None:
        path = self.old_file("zps-expired")
        guard = self.guard()
        report = dg.RunReport(mode="safe", dry_run=False)
        candidate = dg.CleanupCandidate(path=path, category="temp", size=1)
        guard.config["thresholds"]["target_free_percent"] = 1
        guard.config["thresholds"]["warn_free_bytes"] = 0
        guard._run_candidates([candidate], report)
        self.assertTrue(path.exists())
        self.assertTrue(any("target" in item["reason"] for item in report.skipped))

    def test_deletion_error_is_logged_and_other_files_are_processed(self) -> None:
        first = self.old_file("zps-one")
        second = self.old_file("zps-two")
        original_unlink = dg.os.unlink
        calls = {"count": 0}

        def flaky_unlink(path, *args, **kwargs):
            calls["count"] += 1
            if calls["count"] == 1:
                raise OSError("simulated failure")
            return original_unlink(path, *args, **kwargs)

        dg.os.unlink = flaky_unlink
        self.addCleanup(setattr, dg.os, "unlink", original_unlink)
        guard = self.guard()
        report = guard.run_once("safe")
        self.assertTrue(report.errors, "the failure must be reported")
        self.assertEqual(
            len([path for path in (first, second) if path.exists()]),
            1,
            "the other candidate must still be processed",
        )

    # -- logs -------------------------------------------------------------- #

    def test_rotated_logs_are_removed_but_active_log_stays(self) -> None:
        active = self.root / "app.log"
        active.write_text("active", encoding="utf-8")
        rotated = self.old_file("app.log.1")
        guard = self.guard()
        guard.run_once("safe")
        self.assertTrue(active.exists(), "an active .log must never be deleted")
        self.assertFalse(rotated.exists(), "an old rotated log must be removed")

    def test_relative_log_root_resolves_against_base_dir(self) -> None:
        logs = self.root / "logs"
        logs.mkdir()
        rotated = logs / "old.log.1"
        rotated.write_text("old", encoding="utf-8")
        stamp = time.time() - 120 * 60
        os.utime(rotated, (stamp, stamp))
        guard = self.guard(cleanup={"log_roots": ["logs"]})
        report = dg.RunReport(mode="safe", dry_run=False)
        found = guard.discover_logs(report)
        self.assertEqual([item.path for item in found], [rotated])

    # -- emergency --------------------------------------------------------- #

    def test_emergency_uses_shorter_age_and_extra_cache_roots(self) -> None:
        recent = self.old_file("zps-recent", age_minutes=30)
        cache = self.root / "cache"
        cache.mkdir()
        (cache / "blob").write_bytes(b"z" * 10)
        guard = self.guard(
            cleanup={"emergency_cache_roots": [str(cache)]},
        )
        safe_report = dg.RunReport(mode="safe", dry_run=True)
        self.assertEqual(guard.discover_temp(safe_report, emergency=False), [])
        self.assertEqual(guard.discover_caches(safe_report, emergency=False), [])
        emergency_temp = guard.discover_temp(
            dg.RunReport(mode="emergency", dry_run=True), emergency=True
        )
        emergency_cache = guard.discover_caches(
            dg.RunReport(mode="emergency", dry_run=True), emergency=True
        )
        self.assertEqual([item.path for item in emergency_temp], [recent])
        self.assertEqual([item.path for item in emergency_cache], [cache])

    # -- locking and config ------------------------------------------------ #

    def test_lock_prevents_a_parallel_run(self) -> None:
        first = self.guard()
        second = self.guard()
        first.acquire_lock()
        try:
            with self.assertRaises(dg.LockBusy):
                second.acquire_lock()
        finally:
            first.release_lock()
        second.acquire_lock()
        second.release_lock()

    def test_corrupt_config_aborts_without_deleting(self) -> None:
        expired = self.old_file("zps-expired")
        config = self.root / "broken.json"
        config.write_text("{not json", encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(HERE / "disk_guard.py"), "--config", str(config), "--mode", "safe"],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, dg.EXIT_CONFIG)
        self.assertTrue(expired.exists(), "a corrupt config must never lead to deletion")

    def test_invalid_thresholds_are_rejected(self) -> None:
        with self.assertRaises(dg.ConfigError):
            dg.validate_config(
                {"thresholds": {"warn_free_percent": 10, "safe_free_percent": 20}},
                self.root,
            )

    def test_root_as_temp_root_is_rejected(self) -> None:
        with self.assertRaises(dg.ConfigError):
            dg.validate_config({"cleanup": {"temp_roots": ["/"]}}, self.root)

    def test_cli_monitor_json_is_machine_readable(self) -> None:
        config = self.root / "config.json"
        raw = {
            "thresholds": self.thresholds(cleanup=False),
            "monitor": {"paths": [str(self.root)], "report_cache_dirs": []},
            "cleanup": {
                "temp_roots": [str(self.root)],
                "log_roots": [],
                "docker": {"enabled": False},
            },
            "protected_paths": [str(self.root / "zps-protected")],
            "log": {"file": str(self.root / "guard.log")},
            "lock": {"file": str(self.root / "guard.lock")},
        }
        config.write_text(json.dumps(raw), encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(HERE / "disk_guard.py"), "--config", str(config), "--mode", "monitor", "--json"],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertIn(result.returncode, (dg.EXIT_OK, dg.EXIT_WARN))
        payload = json.loads(result.stdout)
        self.assertEqual(payload["mode"], "monitor")
        self.assertTrue(payload["filesystems"])

    # -- process, ownership, docker --------------------------------------- #

    def test_open_file_is_detected_as_in_use(self) -> None:
        path = self.old_file("zps-open")
        with open(path, "rb") as handle:
            self.assertTrue(dg._path_in_use(path))
            self.assertIsNotNone(handle.read(1))

    def test_working_directory_of_a_process_is_detected(self) -> None:
        workdir = self.root / "zps-work"
        workdir.mkdir()
        process = subprocess.Popen(["sleep", "30"], cwd=workdir)
        try:
            time.sleep(0.2)
            self.assertTrue(dg._path_in_use(workdir))
        finally:
            process.terminate()
            process.wait(timeout=10)

    def test_file_owned_by_another_user_is_rejected(self) -> None:
        path = self.old_file("zps-other")
        original = dg.os.geteuid
        dg.os.geteuid = lambda: 4242
        self.addCleanup(setattr, dg.os, "geteuid", original)
        self.assertFalse(dg._owner_is_safe(path))

    def test_docker_absent_does_not_crash(self) -> None:
        guard = self.guard()
        original = dg.shutil.which
        dg.shutil.which = lambda _name: None
        self.addCleanup(setattr, dg.shutil, "which", original)
        report = dg.RunReport(mode="safe", dry_run=False)
        guard.clean_docker(report)
        self.assertEqual(report.errors, [])

    def test_docker_is_skipped_while_containers_run(self) -> None:
        guard = self.guard()
        guard.config["cleanup"]["docker"]["enabled"] = True
        guard._docker_available = lambda: True  # type: ignore[method-assign]
        guard._docker_busy = lambda: True  # type: ignore[method-assign]
        report = dg.RunReport(mode="safe", dry_run=False)
        guard.clean_docker(report)
        self.assertTrue(any(item["path"] == "docker-build-cache" for item in report.skipped))

    def test_docker_size_parser(self) -> None:
        self.assertEqual(dg._parse_docker_size("Total reclaimed space: 1.5GB"), 1500000000)
        self.assertEqual(dg._parse_docker_size("Total reclaimed space: 0B"), 0)
        self.assertEqual(dg._parse_docker_size("no numbers"), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
