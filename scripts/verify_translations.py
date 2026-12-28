#!/usr/bin/env python3
"""Audit committed chapter translations under proba/translated/Глава_N.

Recomputes the headline numbers from each chapter's own artifacts
(report.json, translations.json, source_chapter.json, PDF) instead of
trusting summary.tsv, and cross-checks the TSV rows where they exist.

Read-only. Stdlib only.

Usage:
  python3 scripts/verify_translations.py [--root proba/translated]
      [--json out.json] [--md out.md] [--chapters 71-200]
Exit code 1 if any chapter has a hard error (missing/corrupt artifacts,
empty translations, missing PDF).
"""

import argparse
import json
import re
import sys
from pathlib import Path

CHAPTER_RE = re.compile(r"^Глава_(\d+)$")
PDF_PAGE_RE = re.compile(rb"/Type\s*/Page(?![a-zA-Z])")
PDF_COUNT_RE = re.compile(rb"/Count\s+(\d+)")


def pdf_page_count(pdf_path):
    """Best-effort page count: /Count of the pages tree, else /Type /Page hits."""
    try:
        data = Path(pdf_path).read_bytes()
    except OSError:
        return None
    counts = [int(m) for m in PDF_COUNT_RE.findall(data)]
    counts = [c for c in counts if 0 < c < 100000]
    if counts:
        return max(counts)
    hits = len(PDF_PAGE_RE.findall(data))
    return hits or None


def _get(d, *keys, default=None):
    cur = d
    for k in keys:
        if not isinstance(cur, dict) or k not in cur:
            return default
        cur = cur[k]
    return cur


def parse_range(spec, available):
    if not spec:
        return available
    wanted = set()
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            lo, hi = part.split("-", 1)
            wanted.update(range(int(lo), int(hi) + 1))
        else:
            wanted.add(int(part))
    return [c for c in available if c in wanted]


def collect_chapter(chapter_dir):
    """Collect one chapter's numbers and hard errors. Never raises on bad data."""
    chapter_dir = Path(chapter_dir)
    m = CHAPTER_RE.match(chapter_dir.name)
    rec = {
        "chapter": int(m.group(1)) if m else None,
        "dir": chapter_dir.name,
        "errors": [],
    }
    report = translations = source = None
    for name in ("report.json", "translations.json", "source_chapter.json"):
        p = chapter_dir / name
        if not p.is_file():
            rec["errors"].append(f"missing {name}")
            continue
        try:
            value = json.loads(p.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            rec["errors"].append(f"unreadable {name}: {exc}")
            continue
        if name == "report.json":
            report = value
        elif name == "translations.json":
            translations = value
        else:
            source = value
    if report is None:
        return rec

    rec["pages"] = _get(report, "import", "pages", default=_get(report, "chapterMap", "pages"))
    rec["bubbles"] = _get(report, "translation", "bubbles", default=_get(report, "ocr", "bubbles"))
    rec["translated"] = _get(report, "translation", "translated")
    rec["fits"] = _get(report, "textFit", "fits")
    rec["misses"] = _get(report, "textFit", "misses")
    rec["missing_glyphs"] = _get(report, "layout", "missingGlyphs", default=_get(report, "textFit", "missingGlyphs"))
    rec["untranslated_cjk"] = _get(report, "layout", "untranslatedCjk")
    rec["truncated"] = _get(report, "layout", "truncated")
    rec["fragment"] = _get(report, "layout", "fragment")
    rec["overflow"] = len(_get(report, "layout", "overflow", default=[]) or [])
    rec["damage_pages"] = _get(report, "visualQa", "damagePages")
    rec["erased_ink"] = _get(report, "visualQa", "erasedInk")
    rec["model"] = _get(report, "translation", "model")
    rec["provider"] = _get(report, "translation", "provider")
    rec["flags"] = sorted((_get(report, "quality", "flags", default={}) or {}).keys())
    rec["needs_review"] = len(_get(report, "quality", "needsReview", default=[]) or [])

    if isinstance(translations, dict):
        values = list(translations.values())
        rec["translation_entries"] = len(values)
        rec["empty_translations"] = sum(1 for v in values if not isinstance(v, str) or not v.strip())
        if rec["empty_translations"]:
            rec["errors"].append(f"{rec['empty_translations']} empty translations")
        if rec.get("translated") is not None and rec["translation_entries"] != rec["translated"]:
            rec["errors"].append(
                f"translations.json has {rec['translation_entries']} entries, report says {rec['translated']} translated"
            )
    else:
        rec["errors"].append("translations.json is not an object")

    if isinstance(source, dict):
        rec["source_chapter_field"] = source.get("chapter")
        rec["source_index_field"] = source.get("index")
        if rec["source_chapter_field"] is not None and rec["chapter"] is not None \
                and rec["source_chapter_field"] != rec["chapter"]:
            rec["errors"].append(
                f"source_chapter.json chapter={rec['source_chapter_field']} != dir chapter={rec['chapter']}"
            )

    pdfs = [p for p in chapter_dir.glob("*.pdf")]
    if not pdfs:
        rec["errors"].append("missing PDF")
    else:
        pdf = pdfs[0]
        rec["pdf"] = pdf.name
        rec["pdf_bytes"] = pdf.stat().st_size
        rec["pdf_pages"] = pdf_page_count(pdf)
        if rec["pdf_pages"] is not None and rec.get("pages") is not None and rec["pdf_pages"] != rec["pages"]:
            rec["errors"].append(f"PDF has {rec['pdf_pages']} pages, report says {rec['pages']}")
        if rec["pdf_bytes"] == 0:
            rec["errors"].append("empty PDF")
    return rec


def load_summary(root, filename):
    """Return {chapter: row-dict-of-strings} from a summary TSV, or {}."""
    path = Path(root) / filename
    if not path.is_file():
        return {}
    lines = path.read_text(encoding="utf-8").splitlines()
    if not lines:
        return {}
    header = lines[0].split("\t")
    rows = {}
    for line in lines[1:]:
        if not line.strip():
            continue
        parts = line.split("\t")
        row = dict(zip(header, parts))
        try:
            rows[int(row["chapter"])] = row
        except (KeyError, ValueError):
            continue
    return rows


def audit(root, chapter_spec=None):
    root = Path(root)
    dirs = []
    for p in root.iterdir() if root.is_dir() else []:
        if p.is_dir() and CHAPTER_RE.match(p.name):
            dirs.append(p)
    dirs.sort(key=lambda p: int(CHAPTER_RE.match(p.name).group(1)))
    available = [int(CHAPTER_RE.match(p.name).group(1)) for p in dirs]
    wanted = parse_range(chapter_spec, available)
    keep = set(wanted)
    summary = {}
    for name in ("summary.tsv", "summary_151_200.tsv", "summary_201_250.tsv", "summary_251_300.tsv", "summary_301_373.tsv"):
        summary.update(load_summary(root, name))

    chapters = []
    for p in dirs:
        n = int(CHAPTER_RE.match(p.name).group(1))
        if n not in keep:
            continue
        rec = collect_chapter(p)
        row = summary.get(n)
        if row is None:
            rec["summary_row"] = "missing"
        else:
            rec["summary_row"] = "ok"
            for field, key in (("pages", "pages"), ("bubbles", "bubbles"),
                               ("translated", "translated"), ("fits", "fits"), ("misses", "misses")):
                try:
                    want = int(row[field])
                except (KeyError, ValueError):
                    continue
                if rec.get(key) is not None and rec[key] != want:
                    rec["errors"].append(f"summary.tsv {field}={want} != report {key}={rec[key]}")
        chapters.append(rec)

    def total(key):
        return sum(r[key] for r in chapters if isinstance(r.get(key), int))

    problems = [r for r in chapters if r["errors"]]
    fit_checked = total("fits") + total("misses")
    result = {
        "root": str(root),
        "chapters_audited": len(chapters),
        "chapter_range": [min(wanted), max(wanted)] if wanted else None,
        "missing_in_range": [n for n in range(min(wanted), max(wanted) + 1) if n not in set(wanted)] if wanted else [],
        "totals": {
            "pages": total("pages"),
            "bubbles": total("bubbles"),
            "translated": total("translated"),
            "fits": total("fits"),
            "misses": total("misses"),
            "fit_rate": round(100.0 * total("fits") / fit_checked, 1) if fit_checked else None,
            "missing_glyphs": total("missing_glyphs"),
            "untranslated_cjk": total("untranslated_cjk"),
            "truncated": total("truncated"),
            "fragment": total("fragment"),
            "overflow": total("overflow"),
            "damage_pages": total("damage_pages"),
            "erased_ink": total("erased_ink"),
            "needs_review": total("needs_review"),
        },
        "chapters_with_errors": len(problems),
        "errors": [{"chapter": r["chapter"], "errors": r["errors"]} for r in problems],
        "chapters_without_summary_row": [r["chapter"] for r in chapters if r.get("summary_row") == "missing"],
        "worst_by_miss_rate": [
            {"chapter": r["chapter"], "fits": r.get("fits"), "misses": r.get("misses"),
             "miss_rate_pct": round(100.0 * r["misses"] / (r["fits"] + r["misses"]), 1) if r.get("fits") is not None and r.get("misses") is not None and (r["fits"] + r["misses"]) else None}
            for r in sorted(
                (r for r in chapters if r.get("misses") is not None and r.get("fits") is not None and (r["fits"] + r["misses"])),
                key=lambda r: r["misses"] / (r["fits"] + r["misses"]), reverse=True)[:10]
        ],
        "flag_counts": _count_flags(chapters),
        "models": _count_models(chapters),
        "chapters": chapters,
    }
    return result


def _count_flags(chapters):
    counts = {}
    for r in chapters:
        for f in r.get("flags") or []:
            counts[f] = counts.get(f, 0) + 1
    return counts


def _count_models(chapters):
    counts = {}
    for r in chapters:
        key = f"{r.get('provider')}/{r.get('model')}"
        counts[key] = counts.get(key, 0) + 1
    return counts


def render_md(result):
    t = result["totals"]
    lines = [
        "# Проверка предыдущих переводов (proba/translated)",
        "",
        f"Глав проверено: {result['chapters_audited']} "
        f"(диапазон {result['chapter_range']}), "
        f"глав с ошибками артефактов: {result['chapters_with_errors']}.",
        "",
        "| Метрика | Значение |",
        "|---|---|",
        f"| Страниц | {t['pages']} |",
        f"| Реплик (bubbles) | {t['bubbles']} |",
        f"| Переведено | {t['translated']} |",
        f"| Вписано в боксы (fits) | {t['fits']} ({t['fit_rate']}%) |",
        f"| Не вписалось (misses) | {t['misses']} |",
        f"| Missing glyphs | {t['missing_glyphs']} |",
        f"| Untranslated CJK (layout) | {t['untranslated_cjk']} |",
        f"| Truncated / fragment / overflow | {t['truncated']} / {t['fragment']} / {t['overflow']} |",
        f"| Visual QA damage pages / erased ink | {t['damage_pages']} / {t['erased_ink']} |",
        f"| needsReview | {t['needs_review']} |",
        "",
        f"Флаги качества по главам: {result['flag_counts'] or 'нет'}.",
        f"Модели по главам: {result['models']}.",
        f"Главы без строки в summary.tsv: {result['chapters_without_summary_row'] or 'нет'}.",
        f"Пропуски внутри диапазона: {result['missing_in_range'] or 'нет'}.",
        "",
        "## Худшие по доле невписавшихся реплик",
        "",
        "| Глава | fits | misses | miss rate % |",
        "|---|---|---|---|",
    ]
    for w in result["worst_by_miss_rate"]:
        lines.append(f"| {w['chapter']} | {w['fits']} | {w['misses']} | {w['miss_rate_pct']} |")
    lines += ["", "## Ошибки артефактов", ""]
    if result["errors"]:
        for e in result["errors"]:
            lines.append(f"- Глава {e['chapter']}: {'; '.join(e['errors'])}")
    else:
        lines.append("- нет")
    lines.append("")
    lines.append("Сгенерировано `scripts/verify_translations.py`. Это проверка артефактов и "
                 "самоотчётов пайплайна, а не оценка литературного качества русского текста.")
    lines.append("")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default="proba/translated")
    parser.add_argument("--chapters", default=None, help="e.g. 71-200 or 151,152,200")
    parser.add_argument("--json", default=None)
    parser.add_argument("--md", default=None)
    args = parser.parse_args(argv)

    result = audit(args.root, args.chapters)
    t = result["totals"]
    print(f"chapters={result['chapters_audited']} pages={t['pages']} bubbles={t['bubbles']} "
          f"translated={t['translated']} fits={t['fits']} ({t['fit_rate']}%) misses={t['misses']} "
          f"errors={result['chapters_with_errors']}")
    for e in result["errors"]:
        print(f"  ch{e['chapter']}: {'; '.join(e['errors'])}")
    if args.json:
        Path(args.json).write_text(json.dumps(result, ensure_ascii=False, indent=1), encoding="utf-8")
    if args.md:
        Path(args.md).write_text(render_md(result), encoding="utf-8")
    return 1 if result["chapters_with_errors"] else 0


if __name__ == "__main__":
    sys.exit(main())
