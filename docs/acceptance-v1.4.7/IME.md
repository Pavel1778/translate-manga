# IME acceptance — v1.4.7

Real IBus composition in WebKitGTK under Xvfb, not clipboard insertion.

Environment: Debian container, Xvfb 1600×1000, IBus 1.5.32, engines
`pinyin`, `hangul`, `mozc-jp`; app release binary; inline text editor.

```bash
export DISPLAY=:98
export GTK_IM_MODULE=ibus QT_IM_MODULE=ibus XMODIFIERS=@im=ibus
ibus-daemon -drx
ibus engine <engine>
```

## Chinese — Pinyin

- Engine `pinyin`, selected before the app started.
- Typed `nihao` → IBus candidate window showed `你好`, candidates 1–9.
- Space + Enter committed **你好** into the inline editor.
- Evidence: `v147_ime_pinyin_preedit.png`, `v147_ime_pinyin_commit.png`.

## Korean — Hangul

- Engine `hangul`. It starts in Latin mode; the Hangul mode key
  (`xdotool key Hangul`, equivalent to Alt_R) is required.
- Typed `gksrmf` → preedit **한**, then commit → **한글**.
- Evidence: `v147_ime_hangul_preedit.png`, `v147_ime_hangul_commit.png`.

## Japanese — Mozc

- Engine `mozc-jp`; press `Zenkaku_Hankaku` to enter Japanese input.
- Typed `nihongo` → candidate window `日本語 / 日本語字幕 / 日本語訳`.
- Space + Enter committed **日本語**.
- Evidence: `v147_ime_mozc_preedit.png`, `v147_ime_mozc_commit.png`.

## Cancel, commit, undo

- Escape during composition cancels the preedit and leaves the editor open
  (`v147_ime_escape_cancel.png`).
- After composing `日本語`, Ctrl+Enter commits the text block
  (`v147_ime_block_commit.png`); the document becomes dirty.
- Ctrl+Z removes the block and restores «Сохранено»
  (`v147_ime_undo.png`).

## Fonts

- DejaVu Sans has no Hangul: Korean renders as boxes.
- Selecting `Noto Sans CJK KR` renders `한글` correctly; Japanese and Cyrillic
  render with the default font.
- Missing fonts affect display only, not the stored Unicode text.

## Limits

- Linux Xvfb/IBus only. Windows/macOS IME, candidate-window styling and
  dead-key/composition edge cases on real desktops are not covered.
- The app does not bundle a CJK font; users without a CJK font see boxes for
  Korean/Chinese.
