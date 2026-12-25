# Release validation v1.4.6

Заполняется после сборки артефактов и публикации.

- Version metadata: 1.4.6.
- DEB: 4 481 052 Б, SHA256
  `fd9308ea3313eb9f7f2910bf437b5396fa8e07593b8e6fe97de7cb9630beb455`.
- AppImage: 97 212 920 Б, SHA256
  `a5019421b0174c67ef0033d7787bb23518df409d0afcad7f268261ad96b3b025`.
- `SHA256SUMS.txt` проверен `sha256sum -c`.
- DEB и AppImage запущены под Xvfb, версия v1.4.6, 82 страницы
  (`v146_deb.jpg`, `v146_appimage.jpg`).
- CI: см. итоговый отчёт.

## Публикация

- `main` = `9438937c45a9597adcd959f8b1dfafb740cf111a`.
- Аннотированный тег `v1.4.6` → `f4b53c0` → `9438937`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.6
- CI `main` run `49043497202`: Rust ubuntu, Rust windows-latest, frontend,
  release config — success.
- Ассеты скачаны обратно и проверены `sha256sum -c` → DEB и AppImage OK.
- DEB и AppImage запущены под Xvfb (v1.4.6, 82 стр.).
