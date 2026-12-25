# OCR benchmark v1.4.6

Окружение: Tesseract 5.5.0, Debian, CPU. Реальные кропы главы 69 из
`docs/acceptance-v1.4.3/ocr-benchmark`; CER = Levenshtein по тексту без
пробелов / длина эталона. Команда:

```bash
python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.3/ocr-benchmark
```

## Результат (воспроизведён в v1.4.6)

| Изображение | sim | tra | auto | auto+prep |
| --- | ---: | ---: | ---: | ---: |
| title_traditional.png | 1.107 | 0.393 | **0.393** | 0.607 |
| bubble_simplified.png | 0.167 | 0.500 | **0.167** | 0.167 |
| credits_simplified.png | 0.000 | 0.500 | **0.000** | 0.000 |
| vertical_japanese.png (chi_* passes) | 1.000 | 1.000 | 1.000 | 1.000 |

`vertical_japanese.png` в этом скрипте читается горизонтальными `chi_*`
моделями и потому 1.000; приложение использует `jpn_vert` + PSM 5, реальные
ignored-тесты `ocr_region_reads_vertical_japanese/chinese` проходят.

## Альтернативные backend’ы (проверены в v1.4.5 addendum)

- **RapidOCR** (`rapidocr-onnxruntime`, PP-OCR ch+en): полная страница 001
  CER 0.143, но `畫`→`蛊`, обводочная подпись `抬头` не найдена, вертикальный
  JP отсутствует. +~100 МБ, Python/ONNX runtime — **не интегрирован**.
- **tessdata_best**: традиционный титул CER 0.179→0.107, но на упрощённых
  строках только пробелы, `抬头` без улучшения. **Не shipped**; документирован
  как optional manual upgrade.

## Ограничения

- Обводочная подпись `抬头` читается как `格/头` (conf 45.2) — OPEN.
- CER считается только для 4 кропов с эталоном; это не оценка всей главы.
- Скринтоны/декоративные шрифты остаются ограничением Tesseract.
