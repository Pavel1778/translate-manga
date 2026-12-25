#!/usr/bin/env python3
"""Reproducible OCR benchmark for the real chapter-69 crops.

Compares the Tesseract model/preprocessing combinations used by the app:
  sim       chi_sim+eng only (v1.4.2 default)
  tra       chi_tra+eng only
  auto      both scripts, keep the higher confidence-weighted score
  auto+prep auto over original, contrast and Otsu-binary variants

RapidOCR is optional and developer-only; the app never depends on Python.

    python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.3/ocr-benchmark
    python3 scripts/ocr_benchmark.py --dir ... --rapid-python /tmp/ocrvenv/bin/python

CER is Levenshtein distance over whitespace-stripped text divided by the
reference length. Confidence is reported but is not proof of correctness.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import tempfile
import time
from pathlib import Path

PSMS = ("6", "11", "4")
VERTICAL_PSMS = ("5",)


def edit_distance(a: str, b: str) -> int:
    if len(a) < len(b):
        a, b = b, a
    previous = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        current = [i]
        for j, cb in enumerate(b, 1):
            current.append(
                min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + (ca != cb))
            )
        previous = current
    return previous[-1]


def cer(reference: str, hypothesis: str) -> float:
    compact_ref = "".join(reference.split())
    compact_hyp = "".join(hypothesis.split())
    if not compact_ref:
        return 0.0 if not compact_hyp else 1.0
    return edit_distance(compact_ref, compact_hyp) / len(compact_ref)


def tesseract_pass(image: Path, language: str, psm: str) -> tuple[str, float, int]:
    result = subprocess.run(
        ["tesseract", str(image), "stdout", "-l", language, "--psm", psm, "tsv"],
        capture_output=True,
        text=True,
        check=False,
    )
    words: list[str] = []
    confidences: list[float] = []
    for line in result.stdout.splitlines()[1:]:
        columns = line.split("\t")
        if len(columns) < 12 or not columns[11].strip():
            continue
        try:
            confidence = float(columns[10])
        except ValueError:
            continue
        if confidence < 0:
            continue
        words.append(columns[11].strip())
        confidences.append(confidence)
    text = " ".join(words)
    mean = sum(confidences) / len(confidences) if confidences else 0.0
    return text, mean, len(confidences)


def score(text: str, confidence: float) -> float:
    chars = len("".join(text.split()))
    return chars * (confidence / 100.0 + 0.2)


def run_language(image: Path, language: str, vertical: bool) -> tuple[str, float, int, float]:
    best = ("", 0.0, 0, -1.0)
    started = time.perf_counter()
    for psm in VERTICAL_PSMS if vertical else PSMS:
        text, confidence, words = tesseract_pass(image, language, psm)
        value = score(text, confidence)
        if value > best[3]:
            best = (text, confidence, words, value)
    return best[0], best[1], best[2], (time.perf_counter() - started) * 1000


def cjk_count(text: str) -> int:
    return sum(
        1
        for ch in text
        if 0x4E00 <= ord(ch) <= 0x9FFF or 0x3400 <= ord(ch) <= 0x4DBF
    )


def run_auto(image: Path, kind: str, vertical: bool) -> tuple[str, float, float]:
    if kind in {"jpn", "kor", "rus", "eng"}:
        language = f"{kind}_vert" if vertical and kind == "jpn" else kind
        text, confidence, _, elapsed = run_language(image, language, vertical)
        return text, confidence, elapsed
    sim_language = "chi_sim_vert" if vertical else "chi_sim+eng"
    sim_text, sim_conf, _, sim_ms = run_language(image, sim_language, vertical)
    # A very confident Simplified read is kept; otherwise Traditional replaces
    # it only when it is clearly better (8+ points) and does not merely rewrite
    # the same glyph count on a readable Simplified column.
    if sim_conf >= 90.0:
        return sim_text, sim_conf, sim_ms
    tra_language = "chi_tra_vert" if vertical else "chi_tra+eng"
    tra_text, tra_conf, _, tra_ms = run_language(image, tra_language, vertical)
    same_glyphs = cjk_count(sim_text) == cjk_count(tra_text)
    simplified_readable = sim_conf >= 50.0 and cjk_count(sim_text) >= 2
    if tra_conf >= sim_conf + 8.0 and not (same_glyphs and simplified_readable):
        return tra_text, tra_conf, tra_ms
    return sim_text, sim_conf, sim_ms


def preprocess_variants(image: Path, directory: Path) -> list[Path]:
    variants = [image]
    contrast = directory / f"{image.stem}_contrast.png"
    binary = directory / f"{image.stem}_binary.png"
    subprocess.run(
        ["convert", str(image), "-colorspace", "Gray", "-auto-level", str(contrast)],
        check=False,
        capture_output=True,
    )
    subprocess.run(
        ["convert", str(image), "-colorspace", "Gray", "-threshold", "55%", str(binary)],
        check=False,
        capture_output=True,
    )
    variants.extend(path for path in (contrast, binary) if path.exists())
    return variants


def rapid_text(image: Path, python: str) -> str:
    code = (
        "import sys,json;"
        "from rapidocr_onnxruntime import RapidOCR;"
        "r,_=RapidOCR()(sys.argv[1]);"
        "print(json.dumps(''.join(x[1] for x in (r or [])),ensure_ascii=False))"
    )
    result = subprocess.run(
        [python, "-c", code, str(image)], capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip()[-300:])
    return json.loads(result.stdout)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dir", required=True)
    parser.add_argument("--rapid-python", default="")
    args = parser.parse_args()
    directory = Path(args.dir)
    references = json.loads((directory / "references.json").read_text(encoding="utf-8"))
    rows = []
    with tempfile.TemporaryDirectory() as temporary:
        for name, entry in references.items():
            image = directory / name
            expected = entry["text"]
            vertical = bool(entry.get("vertical"))
            kind = entry.get("language", "chi")
            print(f"=== {name} ===")
            print(f"reference : {expected}")
            for mode in (("sim", "tra", "auto", "auto+prep") if kind == "chi" else ("sim", "auto")):
                if mode == "sim":
                    if kind == "jpn":
                        language = "jpn_vert" if vertical else "jpn"
                    elif kind == "chi":
                        language = "chi_sim_vert" if vertical else "chi_sim+eng"
                    else:
                        language = kind
                    text, confidence, _, elapsed = run_language(image, language, vertical)
                elif mode == "tra":
                    language = "chi_tra_vert" if vertical else "chi_tra+eng"
                    text, confidence, _, elapsed = run_language(image, language, vertical)
                elif mode == "auto":
                    text, confidence, elapsed = run_auto(image, kind, vertical)
                else:
                    best = ("", 0.0, 0.0, -1.0)
                    for variant in preprocess_variants(image, Path(temporary)):
                        candidate, candidate_conf, candidate_ms = run_auto(variant, kind, vertical)
                        value = score(candidate, candidate_conf)
                        if value > best[3]:
                            best = (candidate, candidate_conf, candidate_ms, value)
                    text, confidence, elapsed = best[0], best[1], best[2]
                value = cer(expected, text)
                rows.append((name, mode, value, len("".join(text.split())), confidence, elapsed))
                print(
                    f"{mode:10s} CER={value:.3f} chars={len(''.join(text.split())):3d} "
                    f"conf={confidence:5.1f} time={elapsed:6.0f}ms text={text!r}"
                )
            if args.rapid_python:
                try:
                    text = rapid_text(image, args.rapid_python)
                    value = cer(expected, text)
                    print(f"{'rapidocr':10s} CER={value:.3f} text={text!r}")
                except Exception as error:  # optional install
                    print(f"rapidocr unavailable: {error}")
    print("\n| image | mode | CER | chars | conf | ms |")
    print("| --- | --- | ---: | ---: | ---: | ---: |")
    for name, mode, value, chars, confidence, elapsed in rows:
        print(f"| {name} | {mode} | {value:.3f} | {chars} | {confidence:.1f} | {elapsed:.0f} |")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
