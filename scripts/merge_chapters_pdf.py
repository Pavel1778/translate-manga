#!/usr/bin/env python3
"""Merge per-chapter PDFs under proba/translated into multi-chapter volumes.

Every chapter PDF is written by src-tauri/src/pdf.rs: one manga page per PDF
page, each page a single JPEG image XObject with /DCTDecode. Merging therefore
clones page objects verbatim (pypdf never decodes or re-encodes the images),
so the volume keeps the exact bytes of every chapter page.

Volume layout is greedy: chapters are added in numeric order until the volume
reaches --per-volume chapters or the next chapter would push it over
--max-bytes (GitHub rejects files above 100 MB, so the default stays below).

Requires pypdf:  pip install pypdf

Usage:
  python3 scripts/merge_chapters_pdf.py --dry-run
  python3 scripts/merge_chapters_pdf.py
  python3 scripts/merge_chapters_pdf.py --chapters 71-100
  python3 scripts/merge_chapters_pdf.py --verify
Exit code 1 on a page-count mismatch, a missing chapter PDF or a failed check.
"""

import argparse
import hashlib
import json
import os
import re
import sys
import time
from pathlib import Path

try:
    from pypdf import PdfReader, PdfWriter
except ImportError:  # pragma: no cover - dependency hint
    sys.exit("pypdf не установлен: pip install pypdf")

CHAPTER_RE = re.compile(r"^Глава_(\d+)$")
RANGE_RE = re.compile(r"^(\d+)(?:-(\d+))?$")
SERIES = "少帥每天都在吃醋"

MB = 1024 * 1024


def parse_range(text):
    match = RANGE_RE.match(text.strip())
    if not match:
        raise argparse.ArgumentTypeError(f"ожидался N или N-M, получено {text!r}")
    start = int(match.group(1))
    end = int(match.group(2) or start)
    if end < start:
        raise argparse.ArgumentTypeError(f"пустой диапазон {text!r}")
    return start, end


def discover(root, chapter_range=None):
    """Return [(number, pdf_path)] for chapters that have a chapter PDF."""
    found, missing = [], []
    for entry in root.iterdir():
        match = CHAPTER_RE.match(entry.name)
        if not entry.is_dir() or not match:
            continue
        number = int(match.group(1))
        if chapter_range and not chapter_range[0] <= number <= chapter_range[1]:
            continue
        pdf = entry / f"Глава_{number}.pdf"
        if pdf.is_file() and pdf.stat().st_size > 0:
            found.append((number, pdf))
        else:
            missing.append(number)
    found.sort(key=lambda item: item[0])
    return found, sorted(missing)


def plan_volumes(chapters, per_volume, max_bytes):
    """Greedy grouping; a single chapter over max_bytes still gets its own volume."""
    groups, current, current_bytes = [], [], 0
    for number, pdf in chapters:
        size = pdf.stat().st_size
        over_count = len(current) >= per_volume
        over_bytes = current and current_bytes + size > max_bytes
        if current and (over_count or over_bytes):
            groups.append(current)
            current, current_bytes = [], 0
        current.append((number, pdf))
        current_bytes += size
    if current:
        groups.append(current)
    return groups


def volume_name(numbers):
    return f"Главы_{numbers[0]:03d}-{numbers[-1]:03d}.pdf"


def sha256_of(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def merge_volume(group, out_dir):
    """Clone chapter pages into one PDF with one bookmark per chapter."""
    numbers = [number for number, _ in group]
    target = out_dir / volume_name(numbers)
    tmp = target.with_name(target.name + ".part")
    expected_pages = 0
    writer = PdfWriter()
    for number, pdf in group:
        reader = PdfReader(pdf)
        first_page = len(writer.pages)
        for page in reader.pages:
            writer.add_page(page)
        writer.add_outline_item(title=f"Глава {number}", page_number=first_page)
        expected_pages += len(reader.pages)
    writer.add_metadata(
        {
            "/Title": f"{SERIES} — главы {numbers[0]}–{numbers[-1]}",
            "/Author": "Manga Translation Studio",
            "/Creator": "scripts/merge_chapters_pdf.py",
        }
    )
    with open(tmp, "wb") as handle:
        writer.write(handle)
    writer.close()
    pages = len(PdfReader(tmp).pages)
    if pages != expected_pages:
        tmp.unlink(missing_ok=True)
        raise RuntimeError(
            f"{target.name}: страниц {pages}, ожидалось {expected_pages}"
        )
    os.replace(tmp, target)
    return {
        "file": target.name,
        "chapters": numbers,
        "pages": pages,
        "bytes": target.stat().st_size,
        "sha256": sha256_of(target),
    }


def verify(manifest_path, out_dir):
    manifest = json.loads(Path(manifest_path).read_text(encoding="utf-8"))
    problems = []
    for volume in manifest["volumes"]:
        path = out_dir / volume["file"]
        if not path.is_file():
            problems.append(f"{volume['file']}: файла нет")
            continue
        pages = len(PdfReader(path).pages)
        if pages != volume["pages"]:
            problems.append(f"{volume['file']}: страниц {pages}, в манифесте {volume['pages']}")
        if path.stat().st_size != volume["bytes"]:
            problems.append(f"{volume['file']}: размер {path.stat().st_size}, в манифесте {volume['bytes']}")
        if sha256_of(path) != volume["sha256"]:
            problems.append(f"{volume['file']}: sha256 не совпадает")
    totals = manifest["totals"]
    volumes = len(manifest["volumes"])
    chapters = sum(len(v["chapters"]) for v in manifest["volumes"])
    pages = sum(v["pages"] for v in manifest["volumes"])
    if (volumes, chapters, pages) != (totals["volumes"], totals["chapters"], totals["pages"]):
        problems.append("итоги манифеста не совпадают с суммами по томам")
    return problems, {"volumes": volumes, "chapters": chapters, "pages": pages}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=Path("proba/translated"),
                        help="каталог с Глава_N/ (по умолчанию proba/translated)")
    parser.add_argument("--out", type=Path, default=Path("proba/volumes"),
                        help="каталог для томов (по умолчанию proba/volumes)")
    parser.add_argument("--per-volume", type=int, default=10,
                        help="максимум глав в томе (по умолчанию 10)")
    parser.add_argument("--max-bytes", type=int, default=96 * MB,
                        help="предел размера тома в байтах (по умолчанию 96 MiB)")
    parser.add_argument("--chapters", type=parse_range, default=None,
                        help="ограничить диапазон глав, например 71-150")
    parser.add_argument("--manifest", type=Path, default=None,
                        help="путь к volumes.json (по умолчанию <out>/volumes.json)")
    parser.add_argument("--force", action="store_true", help="перезаписать готовые тома")
    parser.add_argument("--dry-run", action="store_true", help="только показать раскладку")
    parser.add_argument("--verify", action="store_true",
                        help="проверить существующие тома по манифесту")
    args = parser.parse_args(argv)

    manifest_path = args.manifest or args.out / "volumes.json"
    if args.verify:
        problems, totals = verify(manifest_path, args.out)
        for problem in problems:
            print(f"ОШИБКА: {problem}", file=sys.stderr)
        print(f"томов {totals['volumes']}, глав {totals['chapters']}, страниц {totals['pages']}")
        return 1 if problems else 0

    chapters, missing = discover(args.root, args.chapters)
    if not chapters:
        print(f"в {args.root} нет PDF глав", file=sys.stderr)
        return 1
    if missing:
        print(f"нет PDF у глав: {', '.join(map(str, missing))}", file=sys.stderr)

    groups = plan_volumes(chapters, args.per_volume, args.max_bytes)
    total_bytes = sum(pdf.stat().st_size for _, pdf in chapters)
    print(f"глав {len(chapters)}, томов {len(groups)}, исходный объём {total_bytes / MB:.1f} МБ")
    args.out.mkdir(parents=True, exist_ok=True)

    volumes, started = [], time.time()
    for index, group in enumerate(groups, 1):
        numbers = [number for number, _ in group]
        size = sum(pdf.stat().st_size for _, pdf in group)
        if args.dry_run:
            print(f"[{index:02d}] {volume_name(numbers)}  глав {len(numbers)}  {size / MB:.1f} МБ")
            continue
        target = args.out / volume_name(numbers)
        if target.exists() and not args.force:
            print(f"[{index:02d}] {target.name} уже есть, пропуск (--force для перезаписи)")
            continue
        record = merge_volume(group, args.out)
        volumes.append(record)
        print(f"[{index:02d}] {record['file']}  глав {len(numbers)}  "
              f"страниц {record['pages']}  {record['bytes'] / MB:.1f} МБ")
    if args.dry_run:
        return 0

    if volumes:
        manifest = {
            "generated": time.strftime("%Y-%m-%d"),
            "branch": "translate-all",
            "source": str(args.root),
            "series": SERIES,
            "chapters_per_volume": args.per_volume,
            "max_bytes": args.max_bytes,
            "volumes": volumes,
            "totals": {
                "volumes": len(volumes),
                "chapters": sum(len(v["chapters"]) for v in volumes),
                "pages": sum(v["pages"] for v in volumes),
                "bytes": sum(v["bytes"] for v in volumes),
            },
        }
        manifest_path.write_text(
            json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        totals = manifest["totals"]
        print(f"манифест: {manifest_path}; томов {totals['volumes']}, глав "
              f"{totals['chapters']}, страниц {totals['pages']}, "
              f"{totals['bytes'] / MB:.1f} МБ за {time.time() - started:.0f} с")
    return 0


if __name__ == "__main__":
    sys.exit(main())
