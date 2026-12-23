# OCR и Vision

## OCR

`ocr::recognize_page_multi` (Tesseract CLI):
- `chi_auto` = chi_sim + chi_tra, выбор по confidence/quality;
- PSM 11 → 6/4/3 при слабом результате; вертикальные `_vert` + PSM 5;
- `parse_tsv` фильтрует мусорные токены и разрезает блок по большому
  межстрочному разрыву;
- `filter_page_noise` сохраняет короткие ответы (`嗯。`);
- `recognize_raw` — дополнительные проходы;
- обрезанные на границе страниц пузыри дочитываются со склеенной ленты
  (цветной + бинаризованный вариант, 2–3×).

Ограничение: Tesseract ошибается на стилизованном/разрезанном CJK. Глава 70
использует проверенный `proba/report/manifest.json`; глава 69 — автоматический
путь.

## Vision

`vision.rs` — быстрый CPU-слой без второй нейросети.

`RegionKind`: Speech, Thought, Narration, Message, Sign, Sfx, Decoration,
Watermark, Logo, Unknown.

Признаки: светлая доля, эллиптическая заполненность, аспект, насыщенность,
позиция, OCR confidence, маркеры водяных знаков. Политика: переводить
Speech/Thought/Narration/Message; SFX/Decoration/Watermark/Logo/Sign — нет.

`reading_order`: сверху вниз; внутри строки — справа налево для `jpn`, слева
направо для `zho/kor`.

## ML / ONNX (PR #15)

PR #15 (`release/ml-ort`) добавляет feature-gated `ml`:
- `ort` 2.0.0-rc.15 + `load-dynamic`, `libonnxruntime.so` из `ORT_DYLIB_PATH`;
- RT-DETR `ogkalu comic-text-and-bubble-detector` int8, 640×640, классы
  bubble/text_bubble/text_free, NMS;
- `ZPS_ML_DETECTOR`, `$ZPS_DATA_DIR/ml`, `./models`;
- `ZPS_ML_OCR=1` — opt-in замена эвристики, Tesseract fallback;
- CI `ml-check` зелёный; `ml_detect` на ch70 p035: bubble 0.961, text_bubble 0.919.

Состояние: PR mergeable, но **не слит** (правило задачи). `linux-native-smoke`
падает на `tauri-driver` (`tcp connect error`) — это GUI-smoke, не ML. Модель в
репозиторий не входит: скачивается отдельно.

## Модели

| Модель | Формат | Языки | CPU | Статус |
| --- | --- | --- | --- | --- |
| Tesseract 5 chi_sim/chi_tra/jpn/kor | CLI | CJK | да | используется |
| ogkalu comic-text-and-bubble-detector | ONNX int8 | визуальная детекция | да | PR #15, не слит |
| PaddleOCR v5 ONNX | ONNX | zh/ko | да | план A.2 |
| manga-ocr | PyTorch/ONNX | ja | да | план A.2 |
