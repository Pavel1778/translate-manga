#!/usr/bin/env bash
# Idempotent install of the system packages the sandbox needs for Rust/Tauri
# checks, OCR, PDF validation and parser E2E. Safe to re-run after a reset.
set -euo pipefail
sudo apt-get update -qq
sudo apt-get install -y -qq \
  pkg-config libglib2.0-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev \
  cmake clang tesseract-ocr tesseract-ocr-chi-sim tesseract-ocr-jpn \
  tesseract-ocr-kor fonts-noto-cjk poppler-utils
