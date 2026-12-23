#!/usr/bin/env python3
"""Import the curated chapter-70 manifest into the ground-truth format.

The manifest (`proba/report/manifest.json`) holds 23 bubbles whose text and
translation were verified by hand during the curated run. It annotates **text
boxes**, not bubble contours, so every imported bubble is marked
`bubble_bbox_confirmed: false` and the page `annotation_scope: "text_only"`.

This is legitimate ground truth for text detection and recognition, and it is
NOT ground truth for bubble detection.

Usage:
  python3 scripts/dev-env/import_manifest_gt.py \
      --source proba/original/Глава_70 --manifest proba/report/manifest.json \
      --out proba/validation/ground_truth
"""

import argparse
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from eval_chapter_ocr import natural_key, offsets_for  # noqa: E402


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    from PIL import Image

    names = sorted(
        [n for n in os.listdir(args.source) if n.lower().endswith(".webp")],
        key=natural_key,
    )
    sizes = []
    for name in names:
        with Image.open(os.path.join(args.source, name)) as image:
            sizes.append(image.size)
    offsets = offsets_for([h for _, h in sizes], 1)

    manifest = json.load(open(args.manifest, encoding="utf-8"))
    pages = {}
    skipped = []
    for item in manifest:
        page = item["page"] - 1
        width, height = sizes[page]
        local_y = item["y"] - offsets[page]
        entry = pages.setdefault(
            item["page"],
            {
                "page_id": f"page_{item['page']:03d}",
                "image": f"{args.source.rstrip('/')}/{names[page]}",
                "image_width": width,
                "image_height": height,
                "reading_direction": "rtl",
                "source": "curated_manifest",
                "annotation_scope": "text_only",
                "notes": (
                    "Imported from proba/report/manifest.json (hand-verified text). "
                    "Bubble boxes equal the text boxes: contours were not drawn."
                ),
                "bubbles": [],
            },
        )
        if local_y < 0 or local_y + item["h"] > height or item["x"] + item["w"] > width:
            skipped.append(
                {
                    "id": item["id"],
                    "page": item["page"],
                    "local_bbox": [item["x"], local_y, item["w"], item["h"]],
                    "page_height": height,
                    "reason": "bbox falls outside the page in the source geometry",
                }
            )
            continue
        entry["bubbles"].append(
            {
                "id": item["id"],
                "bbox": [item["x"], local_y, item["w"], item["h"]],
                "kind": "speech",
                "bubble_bbox_confirmed": False,
                "text_regions": [
                    {
                        "id": f"{item['id']}-text",
                        "bbox": [item["x"], local_y, item["w"], item["h"]],
                        "language": "zh",
                        "transcript": item["text"],
                        "translation": item.get("translation", ""),
                    }
                ],
            }
        )

    out_dir = os.path.join(args.out, "annotations")
    os.makedirs(out_dir, exist_ok=True)
    written = 0
    for page, data in sorted(pages.items()):
        path = os.path.join(out_dir, f"page_{page:03d}.json")
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(data, handle, ensure_ascii=False, indent=2)
        written += 1
    with open(os.path.join(args.out, "needs_correction.json"), "w", encoding="utf-8") as handle:
        json.dump(
            {
                "reason": "curated manifest boxes that do not fit the source page",
                "count": len(skipped),
                "boxes": skipped,
            },
            handle,
            ensure_ascii=False,
            indent=2,
        )
    print(
        f"imported {written} pages, {len(manifest) - len(skipped)} text regions, "
        f"{len(skipped)} skipped (needs_correction.json)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
