# Windows: что проверено и что нет

## Конфигурация

| Проверка | Статус | Детали |
| --- | --- | --- |
| NSIS как bundle target | PASS | `bundle.targets` содержит `nsis` |
| Архитектура x64 | PASS | payload установщика — PE32+ x86-64 |
| `installMode` | PASS | `currentUser` в `bundle.windows.nsis` |
| WebView2 bootstrapper | PASS | Tauri default `downloadBootstrapper`; в payload есть `WebView2`, в архиве — `NSISdl.dll` |
| Русский язык установщика | PASS | `languages: ["Russian"]`, без селектора |
| Сжатие | PASS | `lzma` |
| Authenticode | NOT CONFIGURED | сертификат код-подписи не задан |

Проверка артефакта `releases/zato-pereveli-studio_1.0.0_x64-setup.exe`:

- внешний файл — PE32 i386 NSIS-стаб (нормально для NSIS);
- внутри — `zato-pereveli-studio.exe` PE32+ x86-64, subsystem GUI;
- присутствует ссылка `WebView2` и `NSISdl.dll`, то есть используется
  download-bootstrapper.

## Что НЕ проверялось

Следующие сценарии требуют реального Windows 10/11 и **не выполнялись** в этом
окружении:

- установка `.exe`;
- первый запуск;
- повторный запуск;
- удаление приложения;
- отсутствие конфликта с уже установленной версией;
- сохранение пользовательских данных между запусками и обновлениями.

Они не помечены как PASS ни в README, ни в отчёте о релизе.

## Reproducible smoke test

```powershell
powershell -ExecutionPolicy Bypass -File scripts/windows-smoke-test.ps1 `
  -Installer .\releases\zato-pereveli-studio_1.0.0_x64-setup.exe `
  -ExpectedVersion 1.0.0
```

Скрипт:

1. отказывается работать, если продукт уже установлен (защита от конфликтов);
2. проверяет архитектуру стаба;
3. проверяет наличие WebView2 Runtime;
4. устанавливает приложение тихо (`/S`);
5. проверяет per-user установку и x64 payload;
6. запускает приложение дважды и проверяет, что процесс жив;
7. проверяет каталог пользовательских данных;
8. удаляет приложение и проверяет отсутствие каталога и записи Uninstall;
9. пишет `windows-smoke-report.json`.

Флаг `-KeepInstalled` оставляет приложение установленным для ручной проверки.
Флаг `-AllowExisting` разрешает работу при наличии установленной версии.

## CI

`.github/workflows/ci.yml` содержит job `rust` с `windows-latest`:
сборка frontend, `cargo fmt --check`, `cargo check`, `cargo test --lib`.
`.github/workflows/release.yml` собирает NSIS на `windows-latest`.

Это проверяет компиляцию и тесты на Windows, но **не** заменяет runtime smoke test.

## Известные ограничения

- Установщик не подписан кодом; SmartScreen может показать предупреждение.
- WebView2 download-bootstrapper требует доступа в интернет при установке.
- Удаление приложения не удаляет пользовательские проекты и автосохранение.
- Тесты на Windows будут выполнены только после push в GitHub и запуска workflow.
