# Опубликованные ассеты 1.5.6

GitHub Release: <https://github.com/Pavel1778/translate-manga/releases/tag/v1.5.6>
Собрано CI (`ubuntu-24.04` + `windows-latest`). Хэши — из ассета
`SHA256SUMS.txt` этого релиза.

| Ассет | Размер, Б | SHA256 |
|---|---|---|
| `zato-pereveli-studio_1.5.6_amd64.deb` | 12 703 966 | `1269b7a72dce437f59dfc806dcdf6c0f6f0d4c024598a706a80625c94b6a0d69` |
| `zato-pereveli-studio_1.5.6_amd64.AppImage` | 90 278 392 | `1258235305d5e8e79e25df2feb1ceb9653283629c9f2c3d120ba7aee6044a7f1` |
| `zato-pereveli-studio_1.5.6_x64-setup.exe` | 8 726 178 | `a6d534786e57f883aa30ca1c19c56e4473f960b3994719551410a34f48b24afb` |

Примечание: `releases/1.5.6/*.deb` и `*.AppImage` в git — локальная сборка
(хэши отличаются от CI). Публикуются ассеты CI из релиза выше. Windows NSIS
собран CI; runtime на реальной Windows не проверялся. Updater signing не
настроен. ML-OCR/детектор пузырей — BLOCKED (см. `KNOWN_LIMITATIONS.md`).
