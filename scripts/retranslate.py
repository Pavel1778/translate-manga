#!/usr/bin/env python3
"""Re-translate manga pages: RapidOCR (zh) -> Google translate -> erase -> typeset RU.

    python scripts/retranslate.py page.webp out.jpg [--debug]
    python scripts/retranslate.py --chapter <src_dir> <out_dir> [--debug]
    python scripts/retranslate.py --audit <out_dir>
    python scripts/retranslate.py --pdf <images_dir> out.pdf

Pages produced by earlier corpus runs already carry faint Russian over the
original Chinese. The erase step therefore removes *every* OCR-detected text
region (Chinese and the faint Latin/Cyrillic ghost), while only Chinese lines
are translated and typeset again.
"""
import atexit
import json
import math
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import numpy as np
from PIL import Image, ImageDraw, ImageFont

_HERE = os.path.dirname(os.path.abspath(__file__))
FONTS = [os.path.join(_HERE, "..", "src-tauri", "assets", "fonts", "BalsamiqSans-Bold.ttf"),
         os.path.join(_HERE, "..", "src-tauri", "assets", "fonts", "BalsamiqSans-Regular.ttf"),
         "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
         "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
SCALE = 2
MAX_SKEW = 8
MAX_FONT = 30
MIN_FONT = 9
LINE_SPACING = 1.12
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]")
SKIP_TEXT = re.compile(
    r"(baozimh|包子|漫畫|漫画|漫书|集云|ACloud|acola|https?:|\.com|"
    r"编辑|編輯|剧本|劇本|原著|监制|監制|主笔|主筆|平台|改编|改編|责编|責編|"
    r"出品|爱奇艺|愛奇藝|童话|童話|作者|校对|校對|嵌字|免费漫|最新免费|数据|看漫|君漫)", re.I)

_ocr = None
_cache = {}
_cache_path = os.environ.get("ZPS_RT_CACHE")
_cache_loaded = False


def _load_cache():
    global _cache_loaded
    if _cache_loaded:
        return
    _cache_loaded = True
    if _cache_path and os.path.isfile(_cache_path):
        try:
            _cache.update(json.load(open(_cache_path, encoding="utf-8")))
        except (OSError, ValueError):
            pass


def _save_cache():
    if not _cache_path or not _cache:
        return
    try:
        with open(_cache_path, "w", encoding="utf-8") as fh:
            json.dump(_cache, fh, ensure_ascii=False)
    except OSError:
        pass


atexit.register(_save_cache)


# --------------------------------------------------------------------------- OCR
def _load_ocr():
    global _ocr
    if _ocr is None:
        from rapidocr_onnxruntime import RapidOCR
        _ocr = RapidOCR()
    return _ocr


def _ghost_mask(arr):
    """Faint grey overlay text from earlier runs: neutral and mid-bright."""
    luma = 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]
    sat = arr.max(axis=2) - arr.min(axis=2)
    return (luma >= 150) & (luma < 238) & (sat < 8)


def ocr_all(path):
    """Every OCR box on the page: list of {box, text, score, angle, points}."""
    img = Image.open(path).convert("RGB")
    arr = np.array(img)
    clean = arr.copy()
    clean[_ghost_mask(arr)] = 255
    big = Image.fromarray(clean).resize((img.width * SCALE, img.height * SCALE),
                                       Image.LANCZOS)
    res, _ = _load_ocr()(np.array(big))
    out = []
    for box, text, score in (res or []):
        text = (text or "").strip()
        if not text:
            continue
        xs = [p[0] / SCALE for p in box]
        ys = [p[1] / SCALE for p in box]
        ang = math.degrees(math.atan2(box[1][1] - box[0][1], box[1][0] - box[0][0]))
        ang = ((ang + 45) % 90) - 45
        out.append({"box": (min(xs), min(ys), max(xs), max(ys)),
                    "text": text, "score": float(score), "angle": ang,
                    "points": [(p[0] / SCALE, p[1] / SCALE) for p in box]})
    return out


def ocr_boxes(path):
    """CJK text boxes only, as (x0, y0, x1, y1, text) tuples."""
    return [(*b["box"], b["text"]) for b in ocr_all(path)
            if CJK.search(b["text"]) and not SKIP_TEXT.search(b["text"])]


# --------------------------------------------------------------- bubble grouping
def _h_overlap(a, b):
    return min(a[2], b[2]) - max(a[0], b[0])


def _v_overlap(a, b):
    return min(a[3], b[3]) - max(a[1], b[1])


def _white_ratio(arr, a, b):
    """Share of near-white pixels in the gap band between two ordered boxes.

    `a` is the upper box in the stacked case and the left box in the
    side-by-side case; `b` is the other.
    """
    hov = min(a[2], b[2]) - max(a[0], b[0])
    vov = min(a[3], b[3]) - max(a[1], b[1])
    if hov > 0 and vov <= 0:
        x0, x1 = int(max(a[0], b[0])), int(min(a[2], b[2]))
        y0, y1 = int(a[3]), int(b[1])
    elif vov > 0 and hov <= 0:
        x0, x1 = int(a[2]), int(b[0])
        y0, y1 = int(max(a[1], b[1])), int(min(a[3], b[3]))
    else:
        return 1.0
    if x1 <= x0 or y1 <= y0:
        return 0.0
    band = arr[max(0, y0):y1, max(0, x0):x1]
    if band.size == 0:
        return 1.0
    luma = band.reshape(-1, 3).mean(axis=1)
    med = float(np.median(luma))
    return float((np.abs(luma - med) < 28).mean())


def _dark_text_frac(arr, box):
    """Share of clearly dark pixels in a box; low for stylised outline/light text."""
    h, w = arr.shape[:2]
    x0, y0, x1, y1 = _expand(box, 0, w, h)
    if x1 - x0 < 2 or y1 - y0 < 2:
        return 0.0
    region = arr[y0:y1 + 1, x0:x1 + 1].astype(np.float32)
    luma = 0.299 * region[:, :, 0] + 0.587 * region[:, :, 1] + 0.114 * region[:, :, 2]
    return float((luma < 120).mean())


def background_kind(arr, box):
    """Classify the box background: flat bubble, light artwork, or skip."""
    h, w = arr.shape[:2]
    x0, y0, x1, y1 = _expand(box, 0, w, h)
    if x1 - x0 < 3 or y1 - y0 < 3:
        return "skip"
    crop = arr[y0:y1 + 1, x0:x1 + 1].astype(np.float32)
    luma = 0.299 * crop[:, :, 0] + 0.587 * crop[:, :, 1] + 0.114 * crop[:, :, 2]
    med = np.median(crop.reshape(-1, 3), axis=0)
    med_luma = float(0.299 * med[0] + 0.587 * med[1] + 0.114 * med[2])
    frac = float((np.abs(crop.reshape(-1, 3) - med).sum(axis=1) < 60).mean())
    if frac >= 0.92 and med_luma >= 215:
        return "bubble"
    if frac >= 0.5 and med_luma >= 120:
        return "light"
    return "skip"


def _same_bubble(a, b, arr):
    """Decide whether two text boxes belong to one speech bubble / paragraph."""
    ha, wa = a[3] - a[1], a[2] - a[0]
    hb, wb = b[3] - b[1], b[2] - b[0]
    minw, minh = min(wa, wb), min(ha, hb)
    hov, vov = _h_overlap(a, b), _v_overlap(a, b)
    # one box nested inside the other
    if hov > 0.8 * minw and vov > 0.8 * minh:
        return True
    # stacked lines of one column: horizontal overlap + white gap
    if hov > 0.3 * minw:
        upper, lower = (a, b) if a[1] <= b[1] else (b, a)
        gap = lower[1] - upper[3]
        if -0.4 * minh <= gap <= 1.6 * minh and _white_ratio(arr, upper, lower) > 0.72:
            return True
    # side-by-side columns of vertical text: vertical overlap + white gap
    if vov > 0.45 * minh:
        left, right = (a, b) if a[0] <= b[0] else (b, a)
        gap = right[0] - left[2]
        if -0.4 * minw <= gap <= 0.6 * minw and _white_ratio(arr, left, right) > 0.72:
            return True
    return False


def group_lines(boxes, arr):
    """Merge CJK boxes that share a bubble into one region + joined text."""
    n = len(boxes)
    parent = list(range(n))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    def union(i, j):
        parent[find(i)] = find(j)

    for i in range(n):
        for j in range(i + 1, n):
            if _same_bubble(boxes[i][:4], boxes[j][:4], arr):
                union(i, j)

    groups = {}
    for i, b in enumerate(boxes):
        groups.setdefault(find(i), []).append(b)

    out = []
    for members in groups.values():
        members.sort(key=lambda b: (round(b[1]), b[0]))
        x0 = min(m[0] for m in members)
        y0 = min(m[1] for m in members)
        x1 = max(m[2] for m in members)
        y1 = max(m[3] for m in members)
        text = "".join(m[4] for m in members)
        out.append((x0, y0, x1, y1, text))
    out.sort(key=lambda g: (g[1], g[0]))
    return out


# ------------------------------------------------------------------- erase text
def _expand(box, pad, w, h):
    return (max(0, int(box[0] - pad)), max(0, int(box[1] - pad)),
            min(w - 1, int(box[2] + pad)), min(h - 1, int(box[3] + pad)))


def erase_region(pil, box, pad=3, thresh=24):
    """Paint pixels that differ from the local background back to that background."""
    arr = np.array(pil)
    h, w = arr.shape[:2]
    x0, y0, x1, y1 = _expand(box, pad, w, h)
    if x1 - x0 < 2 or y1 - y0 < 2:
        return pil
    region = arr[y0:y1 + 1, x0:x1 + 1].astype(np.int16)
    ring = np.concatenate([region[0], region[-1], region[:, 0], region[:, -1]])
    bg = np.median(ring, axis=0)
    diff = np.abs(region - bg).sum(axis=2)
    region[diff > thresh] = bg
    arr[y0:y1 + 1, x0:x1 + 1] = np.clip(region, 0, 255).astype(np.uint8)
    return Image.fromarray(arr)


def erase_glyphs(pil, box, pad=2):
    """Remove dark-neutral glyphs and grey ghost text, keeping coloured artwork."""
    arr = np.array(pil)
    h, w = arr.shape[:2]
    x0, y0, x1, y1 = _expand(box, pad, w, h)
    if x1 - x0 < 2 or y1 - y0 < 2:
        return pil
    region = arr[y0:y1 + 1, x0:x1 + 1].astype(np.int16)
    rx0, ry0, rx1, ry1 = _expand(box, pad + 4, w, h)
    ring = arr[ry0:ry1 + 1, rx0:rx1 + 1].reshape(-1, 3)
    bg = np.median(ring, axis=0)
    bg_luma = 0.299 * bg[0] + 0.587 * bg[1] + 0.114 * bg[2]
    luma = 0.299 * region[:, :, 0] + 0.587 * region[:, :, 1] + 0.114 * region[:, :, 2]
    sat = region.max(axis=2) - region.min(axis=2)
    darker = luma < bg_luma - 22
    ghost = (luma >= 150) & (luma < 238) & (sat < 8)
    region[darker | ghost] = bg
    arr[y0:y1 + 1, x0:x1 + 1] = np.clip(region, 0, 255).astype(np.uint8)
    return Image.fromarray(arr)


def _hull(points):
    pts = sorted(set((round(x, 1), round(y, 1)) for x, y in points))
    if len(pts) <= 2:
        return pts

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower = []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    upper = []
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def erase_polygon(pil, points, pad=3):
    """Repaint dark-neutral glyphs inside a rotated polygon back to its background."""
    from PIL import ImageFilter
    arr = np.array(pil)
    h, w = arr.shape[:2]
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).polygon([(float(x), float(y)) for x, y in points], fill=255)
    mask = mask.filter(ImageFilter.MaxFilter(2 * pad + 1))
    m = np.array(mask) > 0
    if not m.any():
        return pil
    region = arr.astype(np.int16)
    luma = 0.299 * region[:, :, 0] + 0.587 * region[:, :, 1] + 0.114 * region[:, :, 2]
    sat = region.max(axis=2) - region.min(axis=2)
    inside = luma[m]
    bright = inside[inside > np.percentile(inside, 60)] if inside.size else inside
    bg_luma = float(np.median(bright)) if bright.size else 255.0
    bg = np.median(region[m][luma[m] > np.percentile(inside, 60)], axis=0) \
        if bright.size else np.array([255, 255, 255])
    ghost = (luma >= 150) & (luma < 238) & (sat < 8)
    kill = m & ((luma < bg_luma - 55) | ghost)
    region[kill] = bg
    return Image.fromarray(np.clip(region, 0, 255).astype(np.uint8))


def draw_rotated(pil, text, points, angle, font_path):
    """Render wrapped text rotated along the polygon and paste it centred."""
    rad = math.radians(angle)
    ux, uy = math.cos(rad), math.sin(rad)
    vx, vy = -uy, ux
    us = [x * ux + y * uy for x, y in points]
    vs = [x * vx + y * vy for x, y in points]
    length = max(us) - min(us)
    height = max(vs) - min(vs)
    cu = (max(us) + min(us)) / 2
    cv = (max(vs) + min(vs)) / 2
    cx, cy = cu * ux + cv * vx, cu * uy + cv * vy

    canvas = Image.new("RGBA", (max(8, int(length) + 8), max(8, int(height) + 8)),
                       (0, 0, 0, 0))
    draw = ImageDraw.Draw(canvas)
    font, rows, lh, fits = fit(draw, text, (4, 4, 4 + length, 4 + height), font_path)
    total = len(rows) * lh
    y = 4 + max(0.0, (height - total) / 2)
    for row in rows:
        tw = draw.textlength(row, font=font)
        draw.text((4 + (length - tw) / 2, y), row, font=font, fill=(16, 16, 16, 255))
        y += lh
    rot = canvas.rotate(-angle, expand=True, resample=Image.BICUBIC)
    pil.paste(rot, (int(cx - rot.width / 2), int(cy - rot.height / 2)), rot)
    return fits


def group_rotated(boxes):
    """Group rotated CJK boxes with similar angle that sit close together."""
    n = len(boxes)
    parent = list(range(n))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for i in range(n):
        for j in range(i + 1, n):
            a, b = boxes[i], boxes[j]
            if abs(a["angle"] - b["angle"]) > 8:
                continue
            ax = (a["box"][0] + a["box"][2]) / 2
            ay = (a["box"][1] + a["box"][3]) / 2
            bx = (b["box"][0] + b["box"][2]) / 2
            by = (b["box"][1] + b["box"][3]) / 2
            if abs(ax - bx) < 260 and abs(ay - by) < 120:
                parent[find(i)] = find(j)

    groups = {}
    for i, b in enumerate(boxes):
        groups.setdefault(find(i), []).append(b)
    return list(groups.values())


# --------------------------------------------------------------------- translate
LLM_KEY = os.environ.get("OPENROUTER_API_KEY", "")
LLM_MODEL = os.environ.get("ZPS_MT_MODEL", "openrouter/free")
LLM_URL = "https://openrouter.ai/api/v1/chat/completions"
LLM_BATCH = int(os.environ.get("ZPS_MT_BATCH", "40"))
_google_blocked = False
_mymemory_blocked = False


def _llm_batch(texts):
    """Translate a list of Chinese lines to Russian in one request; [] on failure."""
    if not LLM_KEY or not texts:
        return [""] * len(texts)
    prompt = ("Ты переводчик манги с китайского на русский. Переведи каждый элемент "
              "JSON-массива естественным литературным русским, сохраняя имена, тон и "
              "эмоцию. Верни ТОЛЬКО JSON-массив строк той же длины, без пояснений.\n"
              + json.dumps(texts, ensure_ascii=False))
    for model in _models():
        payload = json.dumps({"model": model,
                              "messages": [{"role": "user", "content": prompt}],
                              "temperature": 0.3}).encode()
        req = urllib.request.Request(LLM_URL, data=payload, headers={
            "Authorization": f"Bearer {LLM_KEY}", "Content-Type": "application/json",
            "HTTP-Referer": "https://localhost", "X-Title": "manga-retranslate"})
        try:
            with urllib.request.urlopen(req, timeout=120) as resp:
                data = json.load(resp)
            content = data["choices"][0]["message"]["content"]
            match = re.search(r"\[.*\]", content, re.S)
            arr = json.loads(match.group(0)) if match else json.loads(content)
            if isinstance(arr, list) and len(arr) == len(texts):
                return [str(x).strip() for x in arr]
        except Exception:
            continue
    return [""] * len(texts)


def _models():
    raw = os.environ.get("ZPS_MT_MODELS")
    if raw:
        return [m.strip() for m in raw.split(",") if m.strip()]
    return [LLM_MODEL, "nvidia/nemotron-3-ultra-550b-a55b:free"]


def _google(text, sl="zh-CN", tl="ru", retries=2):
    global _google_blocked
    if _google_blocked:
        return ""
    q = urllib.parse.urlencode({"client": "gtx", "sl": sl, "tl": tl, "dt": "t", "q": text})
    req = urllib.request.Request(
        "https://translate.googleapis.com/translate_a/single?" + q,
        headers={"User-Agent": "Mozilla/5.0"})
    for attempt in range(retries):
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                data = json.load(resp)
            return "".join(p[0] for p in data[0] if p[0]).strip()
        except urllib.error.HTTPError as exc:
            if exc.code == 429:
                _google_blocked = True
                return ""
            if attempt == retries - 1:
                return ""
            time.sleep(1.5 * (attempt + 1))
        except Exception:
            if attempt == retries - 1:
                return ""
            time.sleep(1.5 * (attempt + 1))
    return ""


def _mymemory(text, retries=2):
    """MyMemory free translation memory (zh-CN|ru); good for short manga lines."""
    global _mymemory_blocked
    if _mymemory_blocked:
        return ""
    if len(text) > 480:
        text = text[:480]
    url = "https://api.mymemory.translated.net/get?" + urllib.parse.urlencode(
        {"q": text, "langpair": "zh-CN|ru"})
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    for attempt in range(retries):
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                data = json.load(resp)
            out = (data.get("responseData") or {}).get("translatedText", "") or ""
            out = out.strip()
            if out and "MYMEMORY WARNING" not in out.upper():
                return out
            return ""
        except urllib.error.HTTPError as exc:
            if exc.code == 429:
                _mymemory_blocked = True
                return ""
            if attempt == retries - 1:
                return ""
            time.sleep(1.5 * (attempt + 1))
        except Exception:
            if attempt == retries - 1:
                return ""
            time.sleep(1.5 * (attempt + 1))
    return ""


def _argos(text):
    """Offline fallback via Argos Translate zh->en->ru (lower quality, no quota)."""
    try:
        from argostranslate import translate as _at
        en = _at.translate(text, "zh", "en")
        ru = _at.translate(en, "en", "ru")
        return (ru or "").strip()
    except Exception:
        return ""


def translate_many(texts):
    """Translate a batch, using the LLM first, then the Google fallback, with cache."""
    clean = [re.sub(r"\s+", " ", t).strip() for t in texts]
    _load_cache()
    missing = []
    for t in clean:
        if t and t not in _cache and t not in missing:
            missing.append(t)
    for start in range(0, len(missing), LLM_BATCH):
        chunk = missing[start:start + LLM_BATCH]
        for text, ru in zip(chunk, _llm_batch(chunk)):
            if ru:
                _cache[text] = ru
    for text in missing:
        if not _cache.get(text):
            ru = _google(text)
            if not ru:
                ru = _mymemory(text)
            if not ru:
                ru = _argos(text)
            if ru:
                _cache[text] = ru
    return [_cache.get(t, "") for t in clean]


def translate(text, sl="zh-CN", tl="ru", retries=3):
    return translate_many([text])[0]


# ------------------------------------------------------------------------ layout
def wrap(draw, text, font, max_w, allow_break=False):
    rows, cur = [], ""
    for word in text.split():
        probe = (cur + " " + word).strip()
        if draw.textlength(probe, font=font) <= max_w:
            cur = probe
        else:
            if cur:
                rows.append(cur)
            if allow_break:
                while draw.textlength(word, font=font) > max_w and len(word) > 1:
                    cut = len(word)
                    while cut > 1 and draw.textlength(word[:cut], font=font) > max_w:
                        cut -= 1
                    rows.append(word[:cut])
                    word = word[cut:]
            cur = word
    if cur:
        rows.append(cur)
    return rows


def fit(draw, text, box, font_path):
    x0, y0, x1, y1 = box
    max_w, max_h = max(12, x1 - x0), max(12, y1 - y0)
    start = max(MIN_FONT, min(int(max_h * 0.9), MAX_FONT))
    for size in range(start, MIN_FONT - 1, -1):
        font = ImageFont.truetype(font_path, size)
        rows = wrap(draw, text, font, max_w)
        lh = size * LINE_SPACING
        if rows and len(rows) * lh <= max_h and all(
                draw.textlength(r, font=font) <= max_w for r in rows):
            return font, rows, lh, True
    font = ImageFont.truetype(font_path, MIN_FONT)
    return font, wrap(draw, text, font, max_w, allow_break=True), MIN_FONT * LINE_SPACING, False


def draw_text(draw, text, box, font_path):
    font, rows, lh, fits = fit(draw, text, box, font_path)
    total = len(rows) * lh
    y = box[1] + max(0.0, ((box[3] - box[1]) - total) / 2)
    for row in rows:
        tw = draw.textlength(row, font=font)
        draw.text((box[0] + ((box[2] - box[0]) - tw) / 2, y), row,
                  font=font, fill=(16, 16, 16))
        y += lh
    return fits


# ------------------------------------------------------------------- per page
def _center_inside(inner, outer):
    cx = (inner[0] + inner[2]) / 2
    cy = (inner[1] + inner[3]) / 2
    return outer[0] <= cx <= outer[2] and outer[1] <= cy <= outer[3]


def _plan_page(src):
    """OCR + group + erase one page; return (image, horizontal draws, rotated draws)."""
    pil = Image.open(src).convert("RGB")
    arr = np.array(pil)
    all_boxes = [b for b in ocr_all(src) if not SKIP_TEXT.search(b["text"])]
    cjk = [(b["box"][0], b["box"][1], b["box"][2], b["box"][3], b["text"])
           for b in all_boxes
           if CJK.search(b["text"]) and abs(b["angle"]) <= MAX_SKEW]
    groups = [g for g in group_lines(cjk, arr)
              if background_kind(arr, g[:4]) != "skip"
              and _dark_text_frac(arr, g[:4]) > 0.01]

    h_draws = []
    for gx0, gy0, gx1, gy1, zh in groups:
        region = (gx0 - 10, gy0 - 10, gx1 + 10, gy1 + 10)
        members = [b["box"] for b in all_boxes
                   if _center_inside(b["box"], region)
                   and abs(b["angle"]) <= MAX_SKEW
                   and background_kind(arr, b["box"]) != "skip"]
        if members:
            box = (min(m[0] for m in members), min(m[1] for m in members),
                   max(m[2] for m in members), max(m[3] for m in members))
        else:
            box = (gx0, gy0, gx1, gy1)
        if background_kind(arr, box) == "bubble":
            trial = erase_region(pil, box, pad=3)
        else:
            trial = pil
            for m in members or [box]:
                trial = erase_glyphs(trial, m, pad=6)
        trial = erase_glyphs(trial, (gx0, gy0, gx1, gy1), pad=6)
        before = _dark_text_frac(arr, (gx0, gy0, gx1, gy1))
        after = _dark_text_frac(np.array(trial), (gx0, gy0, gx1, gy1))
        if after > max(0.03, 0.8 * before):
            continue
        pil = trial
        h_draws.append(((gx0, gy0, gx1, gy1), zh))

    r_draws = []
    rot_boxes = [b for b in all_boxes
                 if CJK.search(b["text"]) and abs(b["angle"]) > MAX_SKEW]
    for grp in group_rotated(rot_boxes):
        pts = _hull([p for b in grp for p in b["points"]])
        if len(pts) < 3:
            continue
        bbox = (min(p[0] for p in pts), min(p[1] for p in pts),
                max(p[0] for p in pts), max(p[1] for p in pts))
        if background_kind(arr, bbox) == "skip" or _dark_text_frac(arr, bbox) <= 0.01:
            continue
        pil = erase_polygon(pil, pts, pad=3)
        ang = sum(b["angle"] for b in grp) / len(grp)
        zh = "".join(b["text"] for b in sorted(grp, key=lambda b: b["box"][1]))
        r_draws.append((pts, ang, zh))
    return pil, h_draws, r_draws


def _draw_plan(pil, h_draws, r_draws, tmap, font_path):
    """Draw translated text for a planned page; return (placed, misses)."""
    placed = misses = 0
    for box, zh in h_draws:
        ru = tmap.get(zh, "")
        if not ru:
            misses += 1
            continue
        if draw_text(ImageDraw.Draw(pil), ru, box, font_path):
            placed += 1
        else:
            misses += 1
    for pts, ang, zh in r_draws:
        ru = tmap.get(zh, "")
        if not ru:
            misses += 1
            continue
        if draw_rotated(pil, ru, pts, ang, font_path):
            placed += 1
        else:
            misses += 1
    return placed, misses


def process_page(src, dst, debug=False):
    font_path = next((f for f in FONTS if os.path.exists(f)), None)
    if not font_path:
        raise SystemExit("no Cyrillic font")
    pil, h_draws, r_draws = _plan_page(src)
    texts = [zh for _, zh in h_draws] + [zh for _, _, zh in r_draws]
    tmap = dict(zip(texts, translate_many(texts)))
    placed, misses = _draw_plan(pil, h_draws, r_draws, tmap, font_path)
    pil.save(dst, quality=92)
    total = len(h_draws) + len(r_draws)
    if debug:
        print(f"{os.path.basename(src)}: groups={total} placed={placed} miss={misses}")
    return {"groups": total, "placed": placed, "miss": misses}


def run_chapter(src_dir, out_dir, debug=False):
    """Two-phase run: OCR/erase all pages, translate the chapter in batches, draw."""
    os.makedirs(out_dir, exist_ok=True)
    font_path = next((f for f in FONTS if os.path.exists(f)), None)
    if not font_path:
        raise SystemExit("no Cyrillic font")
    pages = sorted(f for f in os.listdir(src_dir)
                   if f.lower().endswith((".webp", ".jpg", ".jpeg", ".png")))
    plans = []
    all_texts = []
    for i, name in enumerate(pages, 1):
        dst = os.path.join(out_dir, os.path.splitext(name)[0] + ".jpg")
        try:
            pil, h_draws, r_draws = _plan_page(os.path.join(src_dir, name))
        except Exception as exc:
            print(f"  {name}: ERROR {exc}")
            continue
        plans.append((dst, pil, h_draws, r_draws))
        all_texts.extend(zh for _, zh in h_draws)
        all_texts.extend(zh for _, _, zh in r_draws)
        if i % 10 == 0:
            print(f"  {i}/{len(pages)} pages planned", flush=True)

    uniq = list(dict.fromkeys(all_texts))
    print(f"  translating {len(uniq)} lines via {LLM_MODEL} ...", flush=True)
    tmap = dict(zip(uniq, translate_many(uniq)))

    total = {"pages": len(plans), "groups": 0, "placed": 0, "miss": 0}
    for dst, pil, h_draws, r_draws in plans:
        total["groups"] += len(h_draws) + len(r_draws)
        placed, misses = _draw_plan(pil, h_draws, r_draws, tmap, font_path)
        total["placed"] += placed
        total["miss"] += misses
        pil.save(dst, quality=92)
    print(f"done: {total['pages']} pages, groups={total['groups']} "
          f"placed={total['placed']} miss={total['miss']} -> {out_dir}")
    if total["groups"] and total["placed"] < 0.6 * total["groups"]:
        raise SystemExit(f"TRANSLATION FAILURE: only {total['placed']}/{total['groups']} "
                         "bubbles translated; not committing")
    return total


# ------------------------------------------------------------------------ audit
def audit_dir(path):
    """Re-OCR rendered pages and count residual CJK characters."""
    pages = sorted(f for f in os.listdir(path)
                   if f.lower().endswith((".jpg", ".jpeg", ".png", ".webp")))
    dirty = []
    for name in pages:
        chars = []
        for b in ocr_all(os.path.join(path, name)):
            if SKIP_TEXT.search(b["text"]):
                continue
            chars.extend(CJK.findall(b["text"]))
        if chars:
            dirty.append((name, "".join(chars)))
    print(f"pages={len(pages)} pages_with_cjk={len(dirty)}")
    for name, txt in dirty:
        print(f"  {name}: {txt}")
    return dirty


# -------------------------------------------------------------------------- pdf
def build_pdf(images_dir, pdf_path, dpi=150):
    import pymupdf
    pages = sorted(f for f in os.listdir(images_dir)
                   if f.lower().endswith((".jpg", ".jpeg", ".png")))
    doc = pymupdf.open()
    for name in pages:
        w, h = Image.open(os.path.join(images_dir, name)).size
        pw, ph = w * 72.0 / dpi, h * 72.0 / dpi
        page = doc.new_page(width=pw, height=ph)
        page.insert_image(pymupdf.Rect(0, 0, pw, ph),
                          filename=os.path.join(images_dir, name))
    doc.save(pdf_path, deflate=True)
    doc.close()
    print(f"pdf: {len(pages)} pages -> {pdf_path}")


if __name__ == "__main__":
    argv = sys.argv[1:]
    debug = "--debug" in argv
    argv = [a for a in argv if a != "--debug"]
    if argv and argv[0] == "--chapter":
        run_chapter(argv[1], argv[2], debug=debug)
    elif argv and argv[0] == "--audit":
        audit_dir(argv[1])
    elif argv and argv[0] == "--pdf":
        build_pdf(argv[1], argv[2])
    else:
        print("translated:", process_page(argv[0], argv[1], debug=debug))
