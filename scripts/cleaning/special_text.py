"""Classify non-dialogue text (watermark / sfx / credits) and its handling policy."""
import re
WATERMARK_TOKENS = ("包子漫畫", "包子漫画", "變月文化", "变月文化", "編輯", "脚本", "腳本", "www.", "http",
                    "漫畫", "漫画", "漫书", "漫書", ".com")
SFX_HINTS = re.compile(r"^[^\w\u4e00-\u9fff]*$")  # punctuation/symbols only

def classify(text, watermarks=()):
    t = text.strip()
    if t in watermarks:
        return "watermark"
    if any(tok in t for tok in WATERMARK_TOKENS):
        return "watermark"
    if len(t) <= 2 and SFX_HINTS.match(t):
        return "sfx"
    # short, no sentence punctuation, often stylised => treat as sfx-ish decorative
    if len(t) <= 3 and not any(c in t for c in "，。？！,.?!"):
        return "sign"
    return "dialogue"


def chapter_watermarks(ocr_pages, min_share=0.3):
    """Text repeating on a large share of pages is a site logo band, not a line of the story.

    Chapter 69/70 carry "包子漫画" banners on the first pages; translating them burns quota
    and they must be erased, never typeset.
    """
    counts = {}
    for page in ocr_pages:
        for text in {r.get("text", "").strip() for r in page.get("regions", [])}:
            if text:
                counts[text] = counts.get(text, 0) + 1
    pages = max(1, len(ocr_pages))
    return {t for t, c in counts.items() if c >= max(2, int(pages * min_share))}

def policy(kind):
    # watermark: erase (localize/remove branding) if safe; sfx/sign: translate if safe else review; dialogue: translate
    if kind == "watermark":
        return "erase"
    return "translate"
