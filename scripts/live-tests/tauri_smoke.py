#!/usr/bin/env python3
"""Native Tauri/WebKit smoke test. Runs only against a newly created blank document.

No mocks and no production changes: actions go through the UI; get_pixel is a
read-only assertion through the app's real IPC. A temporary home/data directory
keeps autosave, settings and projects away from the user's files.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import traceback
from pathlib import Path

# Import after checking dependencies so failures have an actionable message.
try:
    from selenium import webdriver
    from selenium.webdriver.common.action_chains import ActionChains
    from selenium.webdriver.common.by import By
    from selenium.webdriver.common.options import BaseOptions
    from selenium.webdriver.support.ui import WebDriverWait
except ImportError:
    print("BLOCKED: install scripts/live-tests/requirements.txt", file=sys.stderr)
    sys.exit(2)

class TauriOptions(BaseOptions):
    @property
    def default_capabilities(self):
        return {"browserName": "wry"}

    def to_capabilities(self):
        return self._caps.copy()


TOOL_LABELS = [
    "Выбор и перемещение", "Рука (панорамирование)", "Обрезка", "Разрезание страницы",
    "Распознавание текста (OCR)", "Прямоугольное выделение", "Эллиптическое выделение",
    "Лассо", "Текст", "Кисть", "Ластик (возврат оригинала)", "Восстанавливающая кисть",
    "Штамп", "Заливка", "Пипетка", "Прямоугольник", "Скруглённая плашка", "Овал",
    "Линия", "Inpainting-маска",
]

NOT_TESTED = [
    "import folder/ZIP/CBZ", "save and reopen project", "export formats",
    "eraser variants and edge cases", "stamp", "fill", "pipette", "selection and lasso", "crop and split",
    "shapes", "text and typography", "layers", "OCR and translation", "AI providers",
    "multi-document and multi-window", "recovery", "performance and long sessions",
    "Windows and macOS", "native file dialogs",
]


def available_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def wait_port(process, port, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"tauri-driver exited with {process.returncode}; see driver.log")
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.3):
                return
        except OSError:
            time.sleep(0.1)
    raise TimeoutError("tauri-driver did not start; see driver.log")


def wait_driver_ports(process, port, native_port):
    # tauri-driver starts its HTTP proxy and WebKitWebDriver independently.
    # A listening proxy alone does not mean its upstream is ready.
    wait_port(process, port)
    wait_port(process, native_port)


def invoke_readonly(driver, command, payload):
    if command not in {"get_pixel", "document_info"}:
        raise ValueError("Only read-only assertions are permitted")
    result = driver.execute_async_script("""
        const done = arguments[arguments.length - 1];
        window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1])
          .then(value => done({ok: true, value}))
          .catch(error => done({ok: false, error: String(error)}));
    """, command, payload)
    if not result or not result.get("ok"):
        raise RuntimeError(f"IPC {command}: {result}")
    return result["value"]


def find_button(driver, text):
    for element in driver.find_elements(By.TAG_NAME, "button"):
        if element.is_displayed() and element.text.strip() == text:
            return element
    return False


def find_menu_item(driver, label):
    for element in driver.find_elements(By.CSS_SELECTOR, '[role="menuitem"]'):
        if element.is_displayed() and any(
            span.text.strip() == label for span in element.find_elements(By.TAG_NAME, "span")
        ):
            return element
    return False


def menu_action(driver, label, menu="Правка"):
    wait = WebDriverWait(driver, 15)
    wait.until(lambda d: find_button(d, menu)).click()
    button = wait.until(lambda d: find_menu_item(d, label))
    if not button.is_enabled():
        raise AssertionError(f"Menu action {label!r} is disabled")
    button.click()


def enter_native_path(title, path, directory=False):
    """Operate the real GTK dialog in the isolated Xvfb session, not Tauri IPC."""
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        found = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", title],
            capture_output=True, text=True, check=False,
        )
        windows = found.stdout.split()
        if windows:
            window = windows[-1]
            for args in (["windowfocus", "--sync", window],
                         ["key", "--window", window, "ctrl+l"],
                         ["type", "--window", window, "--clearmodifiers", "--", str(path)],
                         ["key", "--window", window, "Return"]):
                subprocess.run(["xdotool", *args], check=True, timeout=10)
            if directory:
                # GTK first navigates to the path; a folder chooser then needs
                # the explicit Open/Select action to accept that directory.
                time.sleep(0.6)
                # Depending on GTK version the accept button is Open or Select.
                # Use real XTEST key events with input focus rather than XSendEvent.
                for key in ("alt+o", "alt+s", "Return"):
                    still_visible = subprocess.run(
                        ["xdotool", "search", "--onlyvisible", "--name", title],
                        capture_output=True, text=True, check=False,
                    ).stdout.split()
                    if window not in still_visible:
                        break
                    subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True, timeout=10)
                    subprocess.run(["xdotool", "key", "--clearmodifiers", key], check=True, timeout=10)
                    time.sleep(0.6)
            return
        time.sleep(0.2)
    raise TimeoutError(f"native_dialog_timeout: {title}")


def run_smoke(driver, record, root, artifacts):
    wait = WebDriverWait(driver, 30)
    button = wait.until(lambda d: find_button(d, "Новый пустой документ"))
    button.click()
    wait.until(lambda d: d.find_elements(By.CSS_SELECTOR, ".konvajs-content canvas"))
    info = wait.until(lambda d: invoke_readonly(d, "document_info", {}))
    if not info.get("width") or not info.get("height"):
        raise AssertionError(f"Invalid document: {info}")
    record("create blank document", "PASS", f"{info['width']}x{info['height']}")

    # This checks selection and visual pressed state, not each tool's editing result.
    rail = driver.find_element(By.CSS_SELECTOR, 'aside[aria-label="Инструменты"]')
    for label in TOOL_LABELS:
        candidates = [button for button in rail.find_elements(By.TAG_NAME, "button")
                      if button.get_attribute("title") == label
                      or button.get_attribute("title").startswith(label + " (")]
        if len(candidates) != 1:
            raise AssertionError(f"Expected one tool button for {label!r}, found {len(candidates)}")
        button = candidates[0]
        driver.execute_script("arguments[0].scrollIntoView({block:'nearest'});", button)
        button.click()
        wait.until(lambda d: button.get_attribute("aria-pressed") == "true")
    record("tool buttons selectable", "PASS", f"{len(TOOL_LABELS)} buttons; behaviour not tested")

    brush = wait.until(lambda d: d.find_element(By.CSS_SELECTOR, 'button[title^="Кисть ("]'))
    driver.execute_script("arguments[0].scrollIntoView({block:'nearest'});", brush)
    brush.click()
    wait.until(lambda d: brush.get_attribute("aria-pressed") == "true")
    # Use the native setter to notify React. The actual brush stroke below is a
    # WebDriver pointer gesture, not an injected backend edit.
    color = driver.find_element(By.CSS_SELECTOR, 'input[aria-label="Цвет инструмента"]')
    driver.execute_script("""
        const element = arguments[0];
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(element, '#000000');
        element.dispatchEvent(new Event('input', {bubbles:true}));
        element.dispatchEvent(new Event('change', {bubbles:true}));
    """, color)
    wait.until(lambda d: d.find_element(By.CSS_SELECTOR, 'input[aria-label="Цвет инструмента"]').get_attribute("value").lower() == "#000000")
    record("select brush and colour", "PASS", "black brush selected")

    stage = driver.find_element(By.CSS_SELECTOR, ".konvajs-content")
    ActionChains(driver).move_to_element(stage).perform()
    # The status bar reports the actual scene coordinate under the pointer,
    # avoiding assumptions about the canvas pan and zoom.
    def pointer_position(d):
        text = d.find_element(By.TAG_NAME, "footer").text
        match = re.search(r"x:\s*(-?\d+),\s*y:\s*(-?\d+)", text)
        return (int(match.group(1)), int(match.group(2))) if match else False
    x, y = wait.until(pointer_position)
    if not (0 <= x < info["width"] and 0 <= y < info["height"]):
        raise AssertionError(f"Canvas centre outside image: {x},{y}")
    pixel = lambda: invoke_readonly(driver, "get_pixel", {"x": x, "y": y, "layer": "clean"})
    before = pixel()
    if before == [0, 0, 0]:
        raise AssertionError(f"Brush target already black: {before}")
    ActionChains(driver).move_to_element(stage).click_and_hold().pause(0.15).move_by_offset(30, 0).pause(0.15).release().perform()
    wait.until(lambda d: pixel() != before)
    painted = pixel()
    record("brush modifies raster", "PASS", f"pixel {x},{y}: {before} -> {painted}")

    menu_action(driver, "Отменить")
    wait.until(lambda d: pixel() == before)
    record("undo restores raster", "PASS", f"pixel {x},{y}: {before}")
    menu_action(driver, "Повторить")
    wait.until(lambda d: pixel() == painted)
    record("redo restores brush", "PASS", f"pixel {x},{y}: {painted}")

    eraser = wait.until(lambda d: d.find_element(By.CSS_SELECTOR, 'button[title^="Ластик (возврат оригинала)"]'))
    driver.execute_script("arguments[0].scrollIntoView({block:'nearest'});", eraser)
    eraser.click()
    wait.until(lambda d: eraser.get_attribute("aria-pressed") == "true")
    ActionChains(driver).move_to_element(stage).click_and_hold().pause(0.15).move_by_offset(30, 0).pause(0.15).release().perform()
    wait.until(lambda d: pixel() == before)
    record("eraser restores original pixel", "PASS", f"pixel {x},{y}: {painted} -> {before}")
    menu_action(driver, "Отменить")
    wait.until(lambda d: pixel() == painted)
    record("undo restores erased brush", "PASS", f"pixel {x},{y}: {painted}")
    menu_action(driver, "Повторить")
    wait.until(lambda d: pixel() == before)
    record("redo restores eraser", "PASS", f"pixel {x},{y}: {before}")

    # Save a visible raster change, then close the saved tab before opening it
    # again, so the backend cannot merely switch to an already-open document.
    menu_action(driver, "Отменить")
    wait.until(lambda d: pixel() == painted)
    project = root / "roundtrip.zpproj"
    menu_action(driver, "Сохранить", "Файл")
    enter_native_path("Сохранить проект", project)
    wait.until(lambda d: (project / "project.json").is_file() and
               "Проект сохранён:" in d.find_element(By.TAG_NAME, "body").text)
    if not all((project / name).is_file() for name in ("clean.png", "original.jpg")):
        raise AssertionError("Project is missing raster files")
    record("save project through native dialog", "PASS", "manifest, clean PNG and original JPEG created")

    menu_action(driver, "Новый проект", "Файл")
    wait.until(lambda d: len(d.find_elements(By.CSS_SELECTOR, '[role="tab"]')) == 2)
    old = wait.until(lambda d: d.find_element(By.CSS_SELECTOR, '[role="tab"][aria-selected="false"]'))
    old.find_element(By.CSS_SELECTOR, 'button[title="Закрыть документ"]').click()
    wait.until(lambda d: not d.find_elements(By.CSS_SELECTOR, '[role="tablist"]'))
    if pixel() != before:
        raise AssertionError("Replacement blank document is not blank")
    record("close saved document", "PASS", "saved tab closed; replacement document is blank")

    menu_action(driver, "Открыть проект…", "Файл")
    enter_native_path("Открыть проект", project, directory=True)
    try:
        wait.until(lambda d: len(d.find_elements(By.CSS_SELECTOR, '[role="tab"]')) == 2)
    except Exception as error:
        windows = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "Открыть проект"],
                                 capture_output=True, text=True, check=False)
        if windows.stdout.split():
            subprocess.run(["import", "-window", windows.stdout.split()[-1], "-resize", "600x600>",
                            "-colors", "16", str(artifacts / "native-dialog.png")],
                           check=False, timeout=10)
        text = driver.find_element(By.TAG_NAME, "body").text[-2500:]
        raise AssertionError(f"Open did not create a new tab; dialog windows={windows.stdout!r}; UI={text}") from error
    wait.until(lambda d: pixel() == painted)
    reopened = invoke_readonly(driver, "document_info", {})
    if (reopened.get("width"), reopened.get("height")) != (info["width"], info["height"]):
        raise AssertionError(f"Reopened dimensions differ: {reopened}")
    record("reopen saved project through native dialog", "PASS", f"dimensions and clean pixel {x},{y} restored")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, help="Absolute path to the built Tauri executable")
    parser.add_argument("--artifacts", required=True, help="Output directory for report and diagnostic screenshot")
    args = parser.parse_args()
    artifacts = Path(args.artifacts).resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    result = {"suite": "native-tauri-smoke", "status": "BLOCKED", "steps": [], "not_tested": NOT_TESTED}
    driver = None
    process = None
    binary = Path(args.binary).resolve()
    driver_path = shutil.which("tauri-driver")
    native_path = shutil.which("WebKitWebDriver")
    def record(name, status, detail):
        result["steps"].append({"name": name, "status": status, "detail": detail})
        print(f"{status}: {name}: {detail}", flush=True)
    try:
        if not binary.is_file() or not os.access(binary, os.X_OK):
            raise FileNotFoundError(f"Application binary not executable: {binary}")
        if not driver_path or not native_path or not shutil.which("xdotool") or not os.environ.get("DISPLAY"):
            raise RuntimeError("Requires tauri-driver, WebKitWebDriver, xdotool and a DISPLAY (e.g. xvfb-run)")
        with tempfile.TemporaryDirectory(prefix="zps-live-") as temp:
            root = Path(temp)
            for name in ("home", "data", "config", "cache"):
                (root / name).mkdir()
            env = os.environ.copy()
            env.update({"HOME": str(root / "home"), "ZPS_DATA_DIR": str(root / "data"),
                        "XDG_CONFIG_HOME": str(root / "config"), "XDG_DATA_HOME": str(root / "data"),
                        "XDG_CACHE_HOME": str(root / "cache")})
            port, native_port = available_port(), available_port()
            while native_port == port:
                native_port = available_port()
            with (artifacts / "driver.log").open("w", encoding="utf-8") as log:
                process = subprocess.Popen([driver_path, "--port", str(port), "--native-port", str(native_port),
                                            "--native-driver", native_path], env=env, stdout=log, stderr=subprocess.STDOUT)
                try:
                    wait_driver_ports(process, port, native_port)
                    options = TauriOptions()
                    options.set_capability("tauri:options", {"application": str(binary)})
                    driver = webdriver.Remote(command_executor=f"http://127.0.0.1:{port}", options=options)
                    record("create WebDriver session", "PASS", "native application connected")
                    driver.set_window_size(1560, 980)
                    run_smoke(driver, record, root, artifacts)
                    result["status"] = "PASS"
                except Exception as error:
                    result["status"] = "FAIL"
                    result["error"] = f"{type(error).__name__}: {error}"
                    result["traceback"] = traceback.format_exc()
                    if driver:
                        try:
                            driver.save_screenshot(str(artifacts / "failure.png"))
                        except Exception as capture_error:
                            result["screenshot_error"] = str(capture_error)
                    print(f"FAIL: {error}", file=sys.stderr)
                finally:
                    if driver:
                        try:
                            driver.quit()
                        except Exception:
                            pass
                    if process.poll() is None:
                        process.terminate()
                        try:
                            process.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait()
    except Exception as error:
        result["error"] = str(error)
        print(f"BLOCKED: {error}", file=sys.stderr)
    finally:
        (artifacts / "report.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return {"PASS": 0, "FAIL": 1, "BLOCKED": 2}[result["status"]]


if __name__ == "__main__":
    sys.exit(main())
