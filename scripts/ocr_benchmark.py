#!/usr/bin/env python3
"""Compare Tesseract with RapidOCR on a fixed image/reference set.

Developer benchmark only; the app does not depend on Python or RapidOCR.

    python3 -m venv /tmp/ocrvenv
    /tmp/ocrvenv/bin/pip install rapidocr-onnxruntime
    python3 scripts/ocr_benchmark.py --dir /tmp/ocr-bench \
        --rapid-python /tmp/ocrvenv/bin/python

`--dir` must contain images and `references.json` mapping file -> expected text.
CER = Levenshtein distance / reference length after whitespace removal.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path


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


def tesseract_texts(image: Path) -> str:
    best_text = ""
    best_score = -1.0
    for psm in ("6", "13", "11", "4"):
        result = subprocess.run(
            ["tesseract", str(image), "stdout", "-l", "chi_sim+eng", "--psm", psm, "tsv"],
            capture_output=True,
            text=True,
            check=False,
        )
        words = []
        confidences = []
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
        text = "".join(words)
        if not text:
            continue
        average = sum(confidences) / len(confidences)
        score = len(text) * (average / 100.0 + 0.2)
        if score > best_score:
            best_score = score
            best_text = text
    return best_text


def rapid_texts(image: Path, python: str) -> str:
    code = (
        "import sys,json;"
        "from rapidocr_onnxruntime import RapidOCR;"
        "r,_=RapidOCR()(sys.argv[1]);"
        "print(json.dumps([''.join(x[1].split()) for x in (r or [])],ensure_ascii=False))"
    )
    result = subprocess.run(
        [python, "-c", code, str(image)], capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip()[-300:])
    return "".join(json.loads(result.stdout))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dir", required=True)
    parser.add_argument("--rapid-python", default="/tmp/ocrvenv/bin/python")
    args = parser.parse_args()
    directory = Path(args.dir)
    references = json.loads((directory / "references.json").read_text(encoding="utf-8"))
    for name, expected in references.items():
        image = directory / name
        tesseract = tesseract_texts(image)
        try:
            rapid = rapid_texts(image, args.rapid_python)
        except Exception as error:  # optional install
            rapid = ""
            print(f"rapidocr unavailable for {name}: {error}", file=sys.stderr)
        print(f"=== {name} ===")
        print(f"reference : {expected}")
        print(f"tesseract : {tesseract}  CER={cer(expected, tesseract):.3f}")
        print(f"rapidocr  : {rapid}  CER={cer(expected, rapid):.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
