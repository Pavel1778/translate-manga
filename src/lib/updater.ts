import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { confirm } from "@tauri-apps/plugin-dialog";

type Notify = (text: string) => void;

export async function checkForUpdates(notify: Notify, silent = true): Promise<void> {
  if (!import.meta.env.PROD) return;

  let update;
  try {
    update = await check();
  } catch (error) {
    // Builds without a configured production updater endpoint have nothing to check.
    console.warn("Проверка обновлений недоступна", error);
    return;
  }

  if (!update) {
    if (!silent) notify("Обновлений нет — установлена последняя версия");
    return;
  }

  const accepted = await confirm(
    `Доступна версия ${update.version}. Установить сейчас?`,
    {
      title: "Обновление",
      kind: "info",
      okLabel: "Установить",
      cancelLabel: "Позже",
    }
  );
  if (!accepted) return;

  try {
    notify(`Скачиваю обновление ${update.version}…`);
    await update.downloadAndInstall();
    await relaunch();
  } catch (error) {
    notify(`Не удалось установить обновление: ${String(error)}`);
  }
}
