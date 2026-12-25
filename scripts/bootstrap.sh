#!/usr/bin/env bash
# Restore the toolchain needed by the Python pipeline after a sandbox reset
# (the sandbox wipes /tmp and apt packages). Idempotent.
set -uo pipefail
echo "[bootstrap] apt deps"
sudo apt-get update -qq >/dev/null 2>&1 || true
sudo apt-get install -y python3 python3-pil python3-numpy tesseract-ocr tesseract-ocr-chi-sim poppler-utils >/dev/null 2>&1 || true
echo "[bootstrap] versions"
/usr/bin/python3 -c "import PIL,numpy;print('PIL',PIL.__version__,'numpy',numpy.__version__)" 2>/dev/null || echo "python3-pil/numpy missing"
tesseract --version 2>/dev/null | head -1 || echo "tesseract missing"
echo "[bootstrap] done. Python entrypoint: /usr/bin/python3"
