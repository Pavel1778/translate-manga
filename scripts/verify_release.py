#!/usr/bin/env python3
"""Release readiness checks that run locally and in CI.

Exit code is non-zero only for real failures. Checks that need unavailable
tooling are reported as BLOCKED and do not fail the run unless --strict is set.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FAILURES: list[str] = []
BLOCKED: list[str] = []
PASSES: list[str] = []

SECRET_PATTERNS = [
    re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----"),
    re.compile(r"minisign encrypted secret key"),
    re.compile(r"\bghp_[A-Za-z0-9]{20,}\b"),
    re.compile(r"\bgithub_pat_[A-Za-z0-9_]{20,}\b"),
    re.compile(r"\bsk-[A-Za-z0-9]{24,}\b"),
    re.compile(r"\bAKIA[0-9A-Z]{16}\b"),
]
SKIP_SECRET_SUFFIXES = {".lock", ".png", ".ico", ".icns", ".svg", ".jpg", ".jpeg", ".deb", ".exe", ".AppImage"}


def ok(message: str) -> None:
    PASSES.append(message)
    print(f"PASS: {message}")


def fail(message: str) -> None:
    FAILURES.append(message)
    print(f"FAIL: {message}")


def blocked(message: str) -> None:
    BLOCKED.append(message)
    print(f"BLOCKED: {message}")


def read_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def check_versions(version: str) -> None:
    package = read_json(ROOT / "package.json")
    tauri = read_json(ROOT / "src-tauri" / "tauri.conf.json")
    cargo = (ROOT / "src-tauri" / "Cargo.toml").read_text(encoding="utf-8")
    cargo_version = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.MULTILINE)

    for label, actual in [
        ("package.json", package.get("version")),
        ("Cargo.toml", cargo_version.group(1) if cargo_version else None),
        ("tauri.conf.json", tauri.get("version")),
    ]:
        if actual != version:
            fail(f"{label}: версия {actual!r} не совпадает с {version!r}")
        else:
            ok(f"{label}: версия {actual}")


def check_tauri_config() -> None:
    tauri = read_json(ROOT / "src-tauri" / "tauri.conf.json")
    bundle = tauri.get("bundle", {})
    targets = set(bundle.get("targets", []))
    for target in ("deb", "appimage", "nsis"):
        if target in targets:
            ok(f"bundle.targets содержит {target}")
        else:
            fail(f"bundle.targets не содержит {target}")

    nsis = bundle.get("windows", {}).get("nsis", {})
    if nsis.get("installMode") == "currentUser":
        ok("NSIS installMode=currentUser")
    else:
        fail(f"NSIS installMode={nsis.get('installMode')!r}, ожидался currentUser")

    webview = nsis.get("webviewInstallMode", {})
    if webview.get("type") in {"downloadBootstrapper", "embedBootstrapper", "offlineInstaller"}:
        ok(f"NSIS WebView2 mode={webview.get('type')}")
    elif not webview:
        ok("NSIS WebView2 mode: default downloadBootstrapper (silent)")
    else:
        fail(f"NSIS WebView2 mode={webview.get('type')!r} не устанавливает WebView2")

    csp = tauri.get("app", {}).get("security", {}).get("csp")
    if isinstance(csp, str) and csp.strip() and csp.strip() != "null":
        ok("CSP задан")
    else:
        fail("CSP не задан (app.security.csp)")

    base_updater = tauri.get("plugins", {}).get("updater")
    if base_updater is None:
        fail("plugins.updater отсутствует: updater-плагин упадёт при инициализации")
    elif base_updater.get("pubkey") == "" and base_updater.get("endpoints") == []:
        ok("updater в базовой сборке явно отключён")
    elif base_updater.get("pubkey") and base_updater.get("endpoints"):
        ok("updater в базовой сборке настроен")
    else:
        fail(f"plugins.updater имеет неполную конфигурацию: {base_updater!r}")

    template = ROOT / "src-tauri" / "tauri.updater.template.json"
    if template.is_file():
        data = read_json(template)
        updater = data.get("plugins", {}).get("updater", {})
        if data.get("bundle", {}).get("createUpdaterArtifacts") is True:
            ok("updater template включает createUpdaterArtifacts")
        else:
            fail("updater template не включает createUpdaterArtifacts")
        if updater.get("pubkey") == "__TAURI_UPDATER_PUBKEY__":
            ok("updater template ожидает production pubkey из окружения")
        else:
            fail("updater template содержит не-placeholder pubkey")
        if updater.get("endpoints") == ["__TAURI_UPDATER_ENDPOINT__"]:
            ok("updater template ожидает endpoint из окружения")
        else:
            fail("updater template содержит не-placeholder endpoint")
    else:
        fail("нет src-tauri/tauri.updater.template.json")


def check_gitignore(releases: Path) -> None:
    artifacts = sorted(
        path for path in releases.iterdir() if path.is_file() and path.name != "SHA256SUMS.txt"
    ) if releases.is_dir() else []
    if not artifacts:
        blocked("в releases/ нет артефактов для проверки .gitignore")
        return
    for artifact in artifacts:
        try:
            relative = artifact.relative_to(ROOT)
        except ValueError:
            # Staging directories outside the repo (e.g. AppImage assets that
            # are gitignored) cannot be checked against .gitignore.
            ok(f"{artifact} вне репозитория — .gitignore не применяется")
            continue
        result = subprocess.run(
            ["git", "check-ignore", "-q", str(relative)], cwd=ROOT, check=False
        )
        if result.returncode == 0:
            fail(f"{relative} игнорируется git — артефакт потеряется")
        else:
            ok(f"{relative} не игнорируется git")


def check_secrets() -> None:
    try:
        tracked = subprocess.run(
            ["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True
        ).stdout.split(b"\0")
    except subprocess.CalledProcessError:
        blocked("git ls-files недоступен")
        return
    suspicious_names = []
    hits = []
    for raw in tracked:
        if not raw:
            continue
        relative = raw.decode("utf-8", "replace")
        if relative == "scripts/verify_release.py":
            continue  # the scanner contains the patterns it searches for
        path = ROOT / relative
        name = path.name
        if name in {"id_rsa", "id_ed25519"} or name.endswith((".key", ".pem")):
            suspicious_names.append(relative)
            continue
        if path.suffix.lower() in SKIP_SECRET_SUFFIXES or not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        for pattern in SECRET_PATTERNS:
            if pattern.search(text):
                hits.append(f"{relative}: {pattern.pattern}")
                break
    if suspicious_names:
        fail(f"в git отслеживаются ключевые файлы: {', '.join(suspicious_names)}")
    else:
        ok("в git нет файлов *.key, *.pem, id_rsa")
    if hits:
        fail("найдены секреты: " + "; ".join(hits[:5]))
    else:
        ok("высокоточный скан секретов не нашёл совпадений")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def check_checksums(releases: Path, version: str) -> None:
    sums = releases / "SHA256SUMS.txt"
    if not sums.is_file():
        fail("нет releases/SHA256SUMS.txt")
        return
    listed: dict[str, str] = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) != 2:
            fail(f"некорректная строка SHA256SUMS: {line}")
            continue
        digest, name = parts
        listed[Path(name).name] = digest
    for name, digest in listed.items():
        path = releases / name
        if not path.is_file():
            fail(f"SHA256SUMS ссылается на отсутствующий {name}")
        elif sha256(path) != digest:
            fail(f"несовпадающая контрольная сумма {name}")
        else:
            ok(f"SHA256 {name} совпадает")

    artifact_suffixes = (".deb", ".exe", ".AppImage", ".sig", ".msi")
    for path in releases.iterdir():
        if path.is_file() and path.name != "SHA256SUMS.txt" and path.suffix in artifact_suffixes:
            if path.name not in listed:
                fail(f"{path.name} отсутствует в SHA256SUMS.txt")


def check_deb(path: Path, version: str) -> None:
    if not shutil.which("dpkg-deb"):
        blocked(f"dpkg-deb недоступен, метаданные {path.name} не проверены")
        return
    info = subprocess.run(
        ["dpkg-deb", "-f", str(path), "Version", "Architecture", "Depends"],
        check=False,
        capture_output=True,
        text=True,
    )
    if info.returncode != 0:
        fail(f"dpkg-deb не смог прочитать {path.name}")
        return
    fields = {}
    for line in info.stdout.splitlines():
        if ":" in line:
            key, value = line.split(":", 1)
            fields[key.strip()] = value.strip()
    if fields.get("Version") == version:
        ok(f"DEB Version={version}")
    else:
        fail(f"DEB Version={fields.get('Version')!r}")
    if fields.get("Architecture") == "amd64":
        ok("DEB Architecture=amd64")
    else:
        fail(f"DEB Architecture={fields.get('Architecture')!r}")
    depends = fields.get("Depends", "")
    if "libgtk-3-0t64" in depends and "libwebkit2gtk-4.1-0" in depends:
        ok("DEB зависимости совместимы с Debian 13")
    else:
        fail(f"DEB зависимости выглядят неверно: {depends}")

    contents = subprocess.run(
        ["dpkg-deb", "-c", str(path)], check=False, capture_output=True, text=True
    ).stdout
    forbidden = ("node_modules", "/target/", ".map", ".pdb", "/.git/", ".zpproj")
    found = [item for item in forbidden if item in contents]
    if found:
        fail(f"в DEB найдены dev-файлы: {found}")
    else:
        ok("в DEB нет dev-файлов")


def pe_machine(data: bytes) -> int | None:
    try:
        offset = struct.unpack_from("<I", data, 0x3C)[0]
        if data[offset : offset + 4] != b"PE\0\0":
            return None
        return struct.unpack_from("<H", data, offset + 4)[0]
    except (IndexError, struct.error):
        return None


def check_exe(path: Path) -> None:
    data = path.read_bytes()
    machine = pe_machine(data)
    if machine == 0x14C:
        ok("EXE NSIS stub: i386 (ожидаемо для NSIS)")
    else:
        fail(f"EXE stub machine={machine!r}, ожидался i386 NSIS stub")

    seven_zip = shutil.which("7z") or shutil.which("7za")
    if not seven_zip:
        blocked(f"7z недоступен, payload {path.name} не проверен")
        return
    with tempfile.TemporaryDirectory(prefix="zps-nsis-") as directory:
        result = subprocess.run(
            [seven_zip, "x", "-y", f"-o{directory}", str(path)],
            check=False,
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            fail(f"не удалось распаковать {path.name}")
            return
        payloads = sorted(
            Path(directory).rglob("*.exe"), key=lambda item: item.stat().st_size, reverse=True
        )
        if not payloads:
            fail("в NSIS-архиве не найден payload .exe")
            return
        payload = payloads[0]
        payload_data = payload.read_bytes()
        payload_machine = pe_machine(payload_data)
        if payload_machine == 0x8664:
            ok(f"EXE payload {payload.name}: x86-64")
        else:
            fail(f"EXE payload machine={payload_machine!r}, ожидался x86-64")
        if b"WebView2" in payload_data:
            ok("EXE payload содержит WebView2 runtime reference")
        else:
            fail("EXE payload не содержит WebView2 reference")


def check_appimage(path: Path) -> None:
    with path.open("rb") as handle:
        magic = handle.read(4)
    if magic == b"\x7fELF":
        ok(f"AppImage {path.name}: ELF")
    else:
        fail(f"AppImage {path.name}: неверная сигнатура {magic!r}")


def check_artifacts(releases: Path, version: str, linux_only: bool = False) -> None:
    if not releases.is_dir():
        fail("нет каталога releases/")
        return
    debs = sorted(releases.glob("*.deb"))
    exes = sorted(releases.glob("*.exe"))
    appimages = sorted(releases.glob("*.AppImage"))
    if not debs:
        fail("нет DEB-артефакта")
    for path in debs:
        check_deb(path, version)
    if not exes:
        if linux_only:
            ok("EXE не требуется для Linux-only релиза")
        else:
            fail("нет EXE-артефакта")
    for path in exes:
        check_exe(path)
    if not appimages:
        blocked("AppImage отсутствует в releases/ — Linux updater не сможет обновляться")
    for path in appimages:
        check_appimage(path)

    signatures = sorted(releases.glob("*.sig"))
    if signatures:
        ok(f"найдено подписей updater: {len(signatures)}")
    else:
        blocked("нет .sig — production updater артефакты не собраны (нет production key)")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", default=None)
    parser.add_argument("--releases-dir", type=Path, default=ROOT / "releases")
    parser.add_argument("--config-only", action="store_true")
    parser.add_argument(
        "--linux-only",
        action="store_true",
        help="Linux-only релиз: EXE не обязателен, Linux-артефакты проверяются как обычно",
    )
    parser.add_argument("--strict", action="store_true", help="BLOCKED считать ошибкой")
    args = parser.parse_args()

    args.releases_dir = args.releases_dir.resolve()
    version = args.version or read_json(ROOT / "package.json")["version"]
    print(f"=== Release verification for {version} ===")
    check_versions(version)
    check_tauri_config()
    check_secrets()
    if not args.config_only:
        check_gitignore(args.releases_dir)
        check_checksums(args.releases_dir, version)
        check_artifacts(args.releases_dir, version, linux_only=args.linux_only)

    print("\n=== Summary ===")
    print(f"PASS: {len(PASSES)}  FAIL: {len(FAILURES)}  BLOCKED: {len(BLOCKED)}")
    if BLOCKED:
        for item in BLOCKED:
            print(f"  BLOCKED: {item}")
    if FAILURES:
        return 1
    if args.strict and BLOCKED:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
