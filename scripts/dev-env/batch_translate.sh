#!/usr/bin/env bash
set -uo pipefail
cd /workspace/project/2d3c1f74b7074fc9b6ad97fa84860d79/translate-manga
SLUG=shaoshuaimeitianduzaichicu-bianyuewenhua
TM=/tmp/target/debug/tmanga
PIPE=/tmp/target/debug/examples/chapter69_pipeline
export PATH="/workspace/.toolchain/cargo/bin:$PATH"
CHROME=/usr/bin/chromium
STATUS=translate-all/BATCH_STATUS.jsonl
CH_LIST="${CH_LIST:-72 73 74 75}"
for N in $CH_LIST; do
  OUT="translate-all/Глава_${N}"
  if [ -f "$OUT/Глава_${N}.pdf" ]; then echo "$(date -u +%FT%TZ) ${N} skip_done" | tee -a "$STATUS"; continue; fi
  echo "$(date -u +%FT%TZ) ${N} start" | tee -a "$STATUS"
  rm -rf "$OUT"; mkdir -p "$OUT/original"
  CHROME="$CHROME" "$TM" parse --url "https://www.twmanga.com/comic/chapter/$SLUG/0_$((N+1)).html" \
    --out "$OUT/original" --profile ".twmanga-profile/Глава_${N}" --headless --json >> /tmp/batch_dl.log 2>&1
  if [ -d "$OUT/original/Глава_0" ]; then mv "$OUT/original/Глава_0"/*.webp "$OUT/original/" 2>/dev/null; rm -rf "$OUT/original/Глава_0"; fi
  echo "$(date -u +%FT%TZ) ${N} downloaded_pages=$(ls "$OUT/original"/*.webp 2>/dev/null | wc -l)" | tee -a "$STATUS"
  CH69_CHAPTER="$PWD/$OUT/original" CH69_OUT="$PWD/$OUT" CH69_STAGE=all CH69_LANG=chi_sim \
    CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_API_KEY="${GEMINI_API_KEY:-}" CH69_BATCH=6 \
    "$PIPE" >> "/tmp/batch_${N}.log" 2>&1
  [ -f "$OUT/pdf/Глава_70.pdf" ] && mv "$OUT/pdf/Глава_70.pdf" "$OUT/pdf/Глава_${N}.pdf"
  [ -f "$OUT/Глава_70_длинный.png" ] && mv "$OUT/Глава_70_длинный.png" "$OUT/Глава_${N}_длинный.png"
  [ -f "$OUT/pdf/Глава_${N}.pdf" ] && cp "$OUT/pdf/Глава_${N}.pdf" "$OUT/Глава_${N}.pdf"
  rm -rf "$OUT"/*.zpproj 2>/dev/null
  echo "$(date -u +%FT%TZ) ${N} done pdf=$([ -f "$OUT/Глава_${N}.pdf" ] && echo yes || echo no) pages_out=$(ls "$OUT/pages" 2>/dev/null|wc -l)" | tee -a "$STATUS"
done
echo "$(date -u +%FT%TZ) BATCH2_COMPLETE" | tee -a "$STATUS"
