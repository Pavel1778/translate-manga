import { useEffect, useState, type ReactNode } from "react";
import { Check, Loader2, RefreshCw, X } from "lucide-react";
import type { ExportResult, ProviderSettings, TextItem } from "../types";

function Overlay({
  children,
  onClose,
  width = "max-w-lg",
}: {
  children: ReactNode;
  onClose: () => void;
  width?: string;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className={`w-full ${width} overflow-hidden rounded-2xl border border-line bg-panel shadow-2xl`}
      >
        {children}
      </div>
    </div>
  );
}

export function TextEditModal({
  item,
  onSave,
  onClose,
}: {
  item: TextItem;
  onSave: (text: string) => void;
  onClose: () => void;
}) {
  const [value, setValue] = useState(item.text);
  return (
    <Overlay onClose={onClose}>
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-sm font-semibold text-white">Редактирование текста</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-3 p-4">
        <div className="text-[11px] text-muted">
          Введите реплику. Перенос строки сохраняется, текст автоматически переносится по
          ширине блока.
        </div>
        <textarea
          autoFocus
          value={value}
          onChange={(event) => setValue(event.target.value)}
          rows={6}
          className="field resize-none"
        />
        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onClose}>
            Отмена
          </button>
          <button
            className="btn btn-primary"
            onClick={() => {
              onSave(value);
              onClose();
            }}
          >
            <Check size={15} /> Сохранить
          </button>
        </div>
      </div>
    </Overlay>
  );
}

export function SettingsModal({
  provider,
  setProvider,
  agentMode,
  setAgentMode,
  models,
  onRefresh,
  onClose,
}: {
  provider: ProviderSettings;
  setProvider: (provider: ProviderSettings) => void;
  agentMode: boolean;
  setAgentMode: (value: boolean) => void;
  models: string[];
  onRefresh: () => Promise<void>;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<ProviderSettings>(provider);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    setDraft(provider);
  }, [provider]);

  const refresh = async () => {
    setLoading(true);
    try {
      await onRefresh();
    } finally {
      setLoading(false);
    }
  };

  return (
    <Overlay onClose={onClose} width="max-w-xl">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-sm font-semibold text-white">Настройки ИИ</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-4 p-4">
        <div className="grid grid-cols-2 gap-2">
          {(["ollama", "openai"] as const).map((kind) => (
            <button
              key={kind}
              className={`btn ${draft.kind === kind ? "btn-primary" : ""}`}
              onClick={() =>
                setDraft({
                  ...draft,
                  kind,
                  host:
                    kind === "ollama"
                      ? "http://127.0.0.1:11434"
                      : "https://api.openai.com",
                })
              }
            >
              {kind === "ollama" ? "Локальная Ollama" : "OpenAI-совместимый API"}
            </button>
          ))}
        </div>

        <label className="block space-y-1">
          <span className="label">Адрес API</span>
          <input
            className="field"
            value={draft.host}
            onChange={(event) => setDraft({ ...draft, host: event.target.value })}
            placeholder={
              draft.kind === "ollama"
                ? "http://127.0.0.1:11434"
                : "https://api.openai.com/v1"
            }
          />
        </label>

        <label className="block space-y-1">
          <span className="label">Модель</span>
          <div className="flex gap-2">
            <input
              className="field"
              value={draft.model}
              onChange={(event) => setDraft({ ...draft, model: event.target.value })}
              placeholder="qwen2.5, llava, gpt-4o-mini…"
            />
            <button
              className="btn"
              onClick={refresh}
              disabled={loading}
              title="Загрузить модели"
            >
              {loading ? (
                <Loader2 size={15} className="animate-spin" />
              ) : (
                <RefreshCw size={15} />
              )}
            </button>
          </div>
        </label>

        {models.length > 0 && (
          <label className="block space-y-1">
            <span className="label">Доступные модели</span>
            <select
              className="field"
              value={models.includes(draft.model) ? draft.model : ""}
              onChange={(event) =>
                event.target.value && setDraft({ ...draft, model: event.target.value })
              }
            >
              <option value="">— выберите модель —</option>
              {models.map((model) => (
                <option key={model} value={model}>
                  {model}
                </option>
              ))}
            </select>
          </label>
        )}

        {draft.kind === "openai" && (
          <label className="block space-y-1">
            <span className="label">API-ключ</span>
            <input
              type="password"
              className="field"
              value={draft.apiKey}
              onChange={(event) => setDraft({ ...draft, apiKey: event.target.value })}
              placeholder="sk-…"
            />
          </label>
        )}

        <label className="flex items-start gap-2 text-xs text-slate-300">
          <input
            type="checkbox"
            checked={agentMode}
            onChange={(event) => setAgentMode(event.target.checked)}
            className="mt-0.5 accent-[#7c9cff]"
          />
          <span>
            Режим агента: разрешить ИИ вызывать инструменты приложения (обрезка, перевод,
            вставка текста, экспорт).
          </span>
        </label>

        <div className="rounded-lg border border-line bg-[#11141b] p-3 text-[11px] text-muted">
          <div className="font-medium text-slate-300">Подсказки</div>
          <div>
            Ollama: запустите «ollama serve» и скачайте модель, например «ollama pull
            qwen2.5».
          </div>
          <div>
            Для распознавания текста с картинки выберите мультимодальную модель: llava,
            qwen2.5-vl, minicpm-v.
          </div>
          <div>OpenAI-совместимый API: укажите базовый URL, ключ и модель.</div>
        </div>

        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onClose}>
            Отмена
          </button>
          <button
            className="btn btn-primary"
            onClick={() => {
              setProvider(draft);
              onClose();
            }}
          >
            <Check size={15} /> Сохранить
          </button>
        </div>
      </div>
    </Overlay>
  );
}

const HOTKEYS: Array<[string, string]> = [
  ["V", "Выбор и перемещение объектов"],
  ["I", "Пипетка — взять цвет с ленты"],
  ["B", "Кисть"],
  ["S", "Штамп (Alt+клик — источник)"],
  ["E", "Умный ластик / inpainting-маска"],
  ["R", "Прямоугольное выделение"],
  ["T", "Текст"],
  ["1 / 2 / 3 / 4", "Прямоугольник / скругление / овал / линия"],
  ["Ctrl + колесо", "Масштаб холста"],
  ["Space + ЛКМ / СКМ", "Панорамирование"],
  ["Ctrl + Z / Ctrl + Y", "Отменить / повторить"],
  ["Ctrl + O", "Открыть папку с главой"],
  ["Ctrl + S", "Сохранить проект"],
  ["Ctrl + E", "Экспортировать главу"],
  ["Delete", "Удалить выделенный объект"],
  ["Esc", "Снять выделение"],
];

export function HotkeysModal({ onClose }: { onClose: () => void }) {
  return (
    <Overlay onClose={onClose} width="max-w-xl">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-sm font-semibold text-white">Горячие клавиши</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="max-h-[70vh] overflow-y-auto p-4">
        <table className="w-full text-xs">
          <tbody>
            {HOTKEYS.map(([keys, description]) => (
              <tr key={keys} className="border-b border-line/60 last:border-0">
                <td className="w-40 py-2 pr-3 font-mono text-[11px] text-accent">
                  {keys}
                </td>
                <td className="py-2 text-slate-300">{description}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Overlay>
  );
}

export function ExportResultModal({
  result,
  onOpenFolder,
  onClose,
}: {
  result: ExportResult;
  onOpenFolder: () => void;
  onClose: () => void;
}) {
  return (
    <Overlay onClose={onClose} width="max-w-lg">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-sm font-semibold text-white">Экспорт завершён</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-3 p-4 text-sm text-slate-300">
        <div className="text-2xl font-semibold text-white">{result.pages} страниц</div>
        <div className="text-xs text-muted">
          Нарезка по пробелам между кадрами · JPEG с заданным качеством
        </div>
        {result.zip_path && (
          <div className="rounded-lg border border-line bg-[#11141b] p-3 text-xs">
            <div className="label">ZIP-архив</div>
            <div className="break-all font-mono text-[11px] text-slate-200">
              {result.zip_path}
            </div>
          </div>
        )}
        <div className="rounded-lg border border-line bg-[#11141b] p-3 text-xs">
          <div className="label">Файлы</div>
          <div className="break-all font-mono text-[11px] text-slate-200">
            {result.files[0]} … {result.files[result.files.length - 1]}
          </div>
        </div>
        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onOpenFolder}>
            Открыть папку
          </button>
          <button className="btn btn-primary" onClick={onClose}>
            Закрыть
          </button>
        </div>
      </div>
    </Overlay>
  );
}
