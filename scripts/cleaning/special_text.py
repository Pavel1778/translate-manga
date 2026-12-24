"""Classify non-dialogue text (watermark / sfx / credits) and its handling policy."""
import re
WATERMARK_TOKENS = ("包子漫畫", "包子漫画", "變月文化", "变月文化", "編輯", "脚本", "腳本", "www.", "http", "漫畫", "漫画", ".com")
SFX_HINTS = re.compile(r"^[^\w\u4e00-\u9fff]*$")  # punctuation/symbols only

def classify(text):
    t = text.strip()
    if any(tok in t for tok in WATERMARK_TOKENS):
        return "watermark"
    if len(t) <= 2 and SFX_HINTS.match(t):
        return "sfx"
    # short, no sentence punctuation, often stylised => treat as sfx-ish decorative
    if len(t) <= 3 and not any(c in t for c in "，。？！,.?!"):
        return "sign"
    return "dialogue"

def policy(kind):
    # watermark: erase (localize/remove branding) if safe; sfx/sign: translate if safe else review; dialogue: translate
    if kind == "watermark":
        return "erase"
    return "translate"
