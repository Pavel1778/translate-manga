# Опубликованные ассеты 1.5.4

GitHub Release: <https://github.com/Pavel1778/translate-manga/releases/tag/v1.5.4>
Собрано CI (`ubuntu-24.04` + `windows-latest`). Хэши — из ассета
`SHA256SUMS.txt` этого релиза.

| Ассет | Размер, Б | SHA256 |
|---|---|---|
| `zato-pereveli-studio_1.5.4_amd64.deb` | 12 688 038 | `068eb3556ea2ca39b4a52d5b6e9ca829c2f7e9c5e4c2b7bcd60817ba436da8b9` |
| `zato-pereveli-studio_1.5.4_amd64.AppImage` | 90 249 720 | `5e9af1423dc2b09baf0768f37a330b47d0f0f0970376213930371f2f83ffcf3b` |
| `zato-pereveli-studio_1.5.4_x64-setup.exe` | 8 713 688 | `fe33e68085be2703930f99dec9f246c68cd31ed2975c703938d606f338851173` |

Примечание: `releases/1.5.4/zato-pereveli-studio_1.5.4_amd64.deb` в git — это
локальная сборка (её хэш отличается от CI-сборки, как и в 1.5.2). Публикуются
ассеты CI из релиза выше. Windows NSIS собран CI; runtime на реальной Windows
не проверялся. Updater signing не настроен (нужен ключ владельца).
