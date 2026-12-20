"""Checks the harness itself without pretending to exercise a Tauri GUI."""
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import MagicMock, call, patch

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("tauri_smoke", HERE / "tauri_smoke.py")
smoke = importlib.util.module_from_spec(spec)
spec.loader.exec_module(smoke)


class HarnessTests(unittest.TestCase):
    def test_capabilities_include_wry_and_application(self):
        options = smoke.TauriOptions()
        options.set_capability("tauri:options", {"application": "/tmp/app"})
        self.assertEqual(options.to_capabilities()["browserName"], "wry")
        self.assertEqual(options.to_capabilities()["tauri:options"]["application"], "/tmp/app")

    def test_proxy_and_native_ports_must_both_be_ready(self):
        process = object()
        with patch.object(smoke, "wait_port") as wait:
            smoke.wait_driver_ports(process, 1234, 4321)
        self.assertEqual(wait.call_args_list, [call(process, 1234), call(process, 4321)])

    def test_menu_item_matches_label_without_shortcut(self):
        driver = MagicMock()
        item = MagicMock()
        item.is_displayed.return_value = True
        label, shortcut = MagicMock(), MagicMock()
        label.text, shortcut.text = "Отменить", "Ctrl+Z"
        item.find_elements.return_value = [label, shortcut]
        driver.find_elements.return_value = [item]
        self.assertIs(smoke.find_menu_item(driver, "Отменить"), item)
        self.assertFalse(smoke.find_menu_item(driver, "Повторить"))

    def test_non_read_only_ipc_is_rejected_without_invocation(self):
        with self.assertRaises(ValueError):
            smoke.invoke_readonly(None, "apply_brush", {})

    def test_missing_binary_writes_blocked_report_and_exit_two(self):
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, str(HERE / "tauri_smoke.py"), "--binary", str(Path(directory) / "absent"),
                 "--artifacts", directory], capture_output=True, text=True, check=False,
            )
            self.assertEqual(result.returncode, 2, result.stderr)
            report = json.loads((Path(directory) / "report.json").read_text())
            self.assertEqual(report["status"], "BLOCKED")
            self.assertEqual(report["steps"], [])
            self.assertIn("save and reopen project", report["not_tested"])

    def test_20_unique_tool_labels(self):
        self.assertEqual(len(smoke.TOOL_LABELS), 20)
        self.assertEqual(len(set(smoke.TOOL_LABELS)), 20)


if __name__ == "__main__":
    unittest.main()
