import { useEffect, useState, type ReactNode } from "react";
import { AlertTriangle, Check, Loader2, RefreshCw, RotateCcw, X } from "lucide-react";
import { aiModels, aiTestConnection } from "../lib/api";
import { AI_TARGET_LANGUAGES } from "../lib/mt";
import {
  CONTEXT_LABELS,
  type ContextLevel,
  type MangaProfile,
} from "../lib/mangaProfiles";
import type {
  AiSettings,
  ExportResult,
  ProviderConfig,
  ProviderKind,
  TextItem,
} from "../types";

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
        <div className="text-sm font-semibold text-body">Редактирование текста</div>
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
  settings,
  activeProviderId,
  keyStatus,
  agentMode,
  setAgentMode,
  onSave,
  onKeySet,
  onKeyDelete,
  onClose,
  theme,
  onThemeChange,
  targetLanguage,
  onTargetLanguageChange,
  contextLevel,
  onContextLevelChange,
  aiInstructions,
  onAiInstructionsChange,
  profiles,
  activeProfileId,
  onApplyProfile,
  onSaveProfile,
  onDeleteProfile,
}: {
  theme: "dark" | "light" | "system";
  onThemeChange: (theme: "dark" | "light" | "system") => void;
  targetLanguage: string;
  onTargetLanguageChange: (code: string) => void;
  contextLevel: ContextLevel;
  onContextLevelChange: (level: ContextLevel) => void;
  aiInstructions: string;
  onAiInstructionsChange: (value: string) => void;
  profiles: MangaProfile[];
  activeProfileId: string | null;
  onApplyProfile: (id: string) => void;
  onSaveProfile: (name: string) => void;
  onDeleteProfile: (id: string) => void;
  settings: AiSettings;
  activeProviderId: string;
  keyStatus: Record<string, boolean>;
  agentMode: boolean;
  setAgentMode: (value: boolean) => void;
  onSave: (settings: AiSettings) => Promise<void>;
  onKeySet: (providerId: string, apiKey: string) => Promise<void>;
  onKeyDelete: (providerId: string) => Promise<void>;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<AiSettings>(settings);
  const [selectedId, setSelectedId] = useState(activeProviderId);
  const [keyInput, setKeyInput] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [status, setStatus] = useState<{ kind: "ok" | "error"; text: string } | null>(null);
  const activeProfile = profiles.find((profile) => profile.id === activeProfileId);
  const [profileName, setProfileName] = useState(activeProfile?.name ?? "");

  useEffect(() => {
    setProfileName(activeProfile?.name ?? "");
  }, [activeProfile?.id, activeProfile?.name]);

  useEffect(() => {
    setDraft(settings);
    setSelectedId(activeProviderId);
  }, [settings, activeProviderId]);

  const selected =
    draft.providers.find((item) => item.id === selectedId) ?? draft.providers[0];

  const defaults: Record<ProviderKind, string> = {
    ollama: "http://127.0.0.1:11434",
    openai: "https://api.openai.com/v1",
    openrouter: "https://openrouter.ai/api/v1",
    anthropic: "https://api.anthropic.com/v1",
    gemini: "https://generativelanguage.googleapis.com/v1beta",
    custom: "",
  };

  const update = (patch: Partial<ProviderConfig>) =>
    setDraft((previous) => ({
      ...previous,
      providers: previous.providers.map((item) =>
        item.id === selected.id ? { ...item, ...patch } : item
      ),
    }));

  const addProvider = () => {
    const id = `provider-${Date.now().toString(36)}`;
    setDraft((previous) => ({
      ...previous,
      activeProvider: id,
      providers: [
        ...previous.providers,
        { id, name: "Новый провайдер", kind: "custom", baseUrl: "", model: "" },
      ],
    }));
    setSelectedId(id);
    setKeyInput("");
    setModels([]);
    setStatus(null);
  };

  const removeProvider = () => {
    if (draft.providers.length <= 1) {
      setStatus({ kind: "error", text: "Нельзя удалить единственного провайдера." });
      return;
    }
    const remaining = draft.providers.filter((item) => item.id !== selected.id);
    const fallback = remaining[0];
    const roles = Object.fromEntries(
      Object.entries(draft.roles).map(([role, binding]) => [
        role,
        binding.provider === selected.id
          ? { provider: fallback.id, model: fallback.model }
          : binding,
      ])
    );
    setDraft({
      ...draft,
      activeProvider: draft.activeProvider === selected.id ? fallback.id : draft.activeProvider,
      providers: remaining,
      roles,
    });
    setSelectedId(fallback.id);
    setKeyInput("");
    setModels([]);
    setStatus(null);
  };

  const loadModels = async () => {
    setBusy("models");
    setStatus(null);
    try {
      const list = await aiModels(selected, keyInput.trim() || undefined);
      setModels(list);
      if (list.length && !selected.model) update({ model: list[0] });
      setStatus({
        kind: "ok",
        text: list.length ? `Доступно моделей: ${list.length}` : "Список моделей пуст.",
      });
    } catch (error) {
      setStatus({ kind: "error", text: String(error) });
    } finally {
      setBusy(null);
    }
  };

  const test = async () => {
    setBusy("test");
    setStatus(null);
    try {
      setStatus({
        kind: "ok",
        text: await aiTestConnection(selected, keyInput.trim() || undefined),
      });
    } catch (error) {
      setStatus({ kind: "error", text: String(error) });
    } finally {
      setBusy(null);
    }
  };

  const save = async () => {
    setBusy("save");
    setStatus(null);
    try {
      if (keyInput.trim() && selected.kind !== "ollama") {
        await onKeySet(selected.id, keyInput.trim());
        setKeyInput("");
      }
      await onSave(draft);
    } catch (error) {
      setStatus({ kind: "error", text: String(error) });
      setBusy(null);
    }
  };

  const roles: Array<[string, string]> = [
    ["chat", "Чат"],
    ["translate", "Перевод текста"],
    ["vision", "Перевод по изображению"],
  ];

  return (
    <Overlay onClose={onClose} width="max-w-3xl">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="text-sm font-semibold text-body">Настройки ИИ</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>

      <div className="max-h-[70vh] space-y-4 overflow-y-auto p-4">
        <div className="flex items-center gap-3 rounded-lg border border-line bg-panel2/50 px-3 py-2 text-xs">
          <span className="font-medium text-body">Оформление</span>
          <select
            className="field h-8 max-w-[180px] py-0"
            value={theme}
            onChange={(event) =>
              onThemeChange(event.target.value as "dark" | "light" | "system")
            }
          >
            <option value="dark">Тёмная тема</option>
            <option value="light">Светлая тема</option>
            <option value="system">Как в системе</option>
          </select>
          <span className="text-muted">Тема сохраняется между запусками</span>
        </div>
        <div className="flex items-center gap-3 rounded-lg border border-line bg-panel2/50 px-3 py-2 text-xs">
          <span className="font-medium text-body">Язык перевода</span>
          <select
            className="field h-8 max-w-[180px] py-0"
            value={targetLanguage}
            onChange={(event) => onTargetLanguageChange(event.target.value)}
          >
            {AI_TARGET_LANGUAGES.map((language) => (
              <option key={language.code} value={language.code}>
                {language.label}
              </option>
            ))}
          </select>
          <span className="text-muted">Целевой язык AI-перевода главы</span>
        </div>
        <div className="space-y-2 rounded-lg border border-line bg-panel2/50 px-3 py-2 text-xs">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-medium text-body">Профиль манги</span>
            <select
              className="field h-8 max-w-[200px] py-0"
              value={activeProfileId ?? ""}
              onChange={(event) => {
                if (event.target.value) onApplyProfile(event.target.value);
              }}
            >
              <option value="">Не выбран</option>
              {profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.name}
                </option>
              ))}
            </select>
            <input
              className="field h-8 min-w-[150px] flex-1 py-0"
              placeholder="Название профиля"
              maxLength={80}
              value={profileName}
              onChange={(event) => setProfileName(event.target.value)}
            />
            <button
              className="btn h-8"
              disabled={!profileName.trim()}
              onClick={() => onSaveProfile(profileName)}
            >
              Сохранить текущие
            </button>
            <button
              className="btn h-8"
              disabled={!activeProfileId}
              onClick={() => activeProfileId && onDeleteProfile(activeProfileId)}
            >
              Удалить
            </button>
          </div>
          <p className="text-muted">
            Профиль хранит язык OCR, целевой язык, контекст, инструкции, глоссарий и стиль
            текста. Выбор профиля применяет его сразу.
          </p>
        </div>
        <div className="flex items-center gap-3 rounded-lg border border-line bg-panel2/50 px-3 py-2 text-xs">
          <span className="font-medium text-body">Контекст перевода</span>
          <select
            className="field h-8 max-w-[180px] py-0"
            value={contextLevel}
            onChange={(event) =>
              onContextLevelChange(event.target.value as ContextLevel)
            }
          >
            {CONTEXT_LABELS.map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <span className="text-muted">
            Сколько соседних реплик получает модель для связного перевода
          </span>
        </div>
        <div className="space-y-1 rounded-lg border border-line bg-panel2/50 px-3 py-2 text-xs">
          <div className="flex items-center justify-between">
            <span className="font-medium text-body">Инструкции для ИИ</span>
            <span className="text-muted">{aiInstructions.length}/2000</span>
          </div>
          <textarea
            className="field min-h-[64px] resize-none"
            maxLength={2000}
            placeholder="Например: сохраняй обращение «господин», не переводить имена кланов"
            value={aiInstructions}
            onChange={(event) => onAiInstructionsChange(event.target.value)}
          />
        </div>
        <div className="grid gap-3 md:grid-cols-[210px_1fr]">
          <div className="space-y-1.5">
            <div className="panel-title">Провайдеры</div>
            {draft.providers.map((item) => (
              <button
                key={item.id}
                className={`flex w-full items-center justify-between rounded-lg border px-2.5 py-2 text-left text-xs ${
                  item.id === selected.id
                    ? "border-accent bg-accent/10 text-body"
                    : "border-line bg-panel/50 text-body"
                }`}
                onClick={() => {
                  setSelectedId(item.id);
                  setDraft((previous) => ({ ...previous, activeProvider: item.id }));
                  setKeyInput("");
                  setModels([]);
                  setStatus(null);
                }}
              >
                <span className="min-w-0">
                  <span className="block truncate">{item.name}</span>
                  <span className="block text-[10px] text-muted">{item.kind}</span>
                </span>
                <span className="ml-2 flex items-center gap-1">
                  {keyStatus[item.id] && (
                    <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                  )}
                  {item.id === draft.activeProvider && (
                    <span className="rounded bg-accent/20 px-1 text-[9px] text-accent">актив</span>
                  )}
                </span>
              </button>
            ))}
            <button className="btn w-full" onClick={addProvider}>
              + Добавить провайдера
            </button>
          </div>

          <div className="space-y-3 rounded-xl border border-line bg-panel/40 p-3">
            <div className="grid grid-cols-2 gap-2">
              <label className="block space-y-1">
                <span className="label">Название</span>
                <input
                  className="field"
                  value={selected.name}
                  onChange={(event) => update({ name: event.target.value })}
                />
              </label>
              <label className="block space-y-1">
                <span className="label">Тип API</span>
                <select
                  className="field"
                  value={selected.kind}
                  onChange={(event) => {
                    const kind = event.target.value as ProviderKind;
                    update({ kind, baseUrl: defaults[kind] });
                  }}
                >
                  <option value="ollama">Ollama</option>
                  <option value="openai">OpenAI</option>
                  <option value="openrouter">OpenRouter</option>
                  <option value="anthropic">Anthropic</option>
                  <option value="gemini">Google Gemini</option>
                  <option value="custom">Свой OpenAI-совместимый</option>
                </select>
              </label>
            </div>

            <label className="block space-y-1">
              <span className="label">Base URL</span>
              <input
                className="field"
                value={selected.baseUrl}
                onChange={(event) => update({ baseUrl: event.target.value })}
                placeholder={defaults[selected.kind] || "https://example.com/v1"}
              />
            </label>

            <label className="block space-y-1">
              <span className="label">Модель</span>
              <div className="flex gap-2">
                <input
                  className="field"
                  value={selected.model}
                  onChange={(event) => update({ model: event.target.value })}
                  placeholder="Идентификатор модели"
                />
                <button className="btn" onClick={() => void loadModels()} disabled={busy !== null}>
                  {busy === "models" ? (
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
                  value={models.includes(selected.model) ? selected.model : ""}
                  onChange={(event) => event.target.value && update({ model: event.target.value })}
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

            {selected.kind !== "ollama" && (
              <div className="space-y-1">
                <span className="label">API-ключ</span>
                <div className="flex gap-2">
                  <input
                    type="password"
                    className="field"
                    value={keyInput}
                    onChange={(event) => setKeyInput(event.target.value)}
                    placeholder={
                      keyStatus[selected.id]
                        ? "Ключ сохранён в системном хранилище"
                        : "Введите API-ключ"
                    }
                  />
                  {keyStatus[selected.id] && (
                    <button className="btn" onClick={() => void onKeyDelete(selected.id)}>
                      Удалить
                    </button>
                  )}
                </div>
                <div className="text-[10px] text-muted">
                  Ключ хранится в системном хранилище секретов, не в localStorage и не в
                  проекте.
                </div>
              </div>
            )}

            <div className="flex flex-wrap gap-2">
              <button className="btn" onClick={() => void test()} disabled={busy !== null}>
                {busy === "test" ? (
                  <Loader2 size={15} className="animate-spin" />
                ) : (
                  <Check size={15} />
                )}
                Проверить подключение
              </button>
              <button className="btn" onClick={removeProvider}>
                Удалить провайдера
              </button>
            </div>

            {status && (
              <div
                className={`rounded-lg border px-2.5 py-2 text-[11px] ${
                  status.kind === "ok"
                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
                    : "border-red-500/40 bg-red-500/10 text-red-200"
                }`}
              >
                {status.text}
              </div>
            )}
          </div>
        </div>

        <div className="rounded-xl border border-line bg-panel/40 p-3">
          <div className="panel-title mb-2">Модели для задач</div>
          <div className="grid gap-2 md:grid-cols-3">
            {roles.map(([role, label]) => {
              const binding = draft.roles[role] ?? {
                provider: draft.activeProvider,
                model: selected.model,
              };
              return (
                <div key={role} className="space-y-1">
                  <span className="label">{label}</span>
                  <select
                    className="field"
                    value={binding.provider}
                    onChange={(event) => {
                      const provider = draft.providers.find(
                        (item) => item.id === event.target.value
                      );
                      setDraft({
                        ...draft,
                        roles: {
                          ...draft.roles,
                          [role]: {
                            provider: event.target.value,
                            model: provider?.model ?? "",
                          },
                        },
                      });
                    }}
                  >
                    {draft.providers.map((item) => (
                      <option key={item.id} value={item.id}>
                        {item.name}
                      </option>
                    ))}
                  </select>
                  <input
                    className="field"
                    value={binding.model}
                    placeholder="Модель"
                    onChange={(event) =>
                      setDraft({
                        ...draft,
                        roles: {
                          ...draft.roles,
                          [role]: { ...binding, model: event.target.value },
                        },
                      })
                    }
                  />
                </div>
              );
            })}
          </div>
        </div>

        <label className="flex items-start gap-2 text-xs text-body">
          <input
            type="checkbox"
            checked={agentMode}
            onChange={(event) => setAgentMode(event.target.checked)}
            className="mt-0.5 accent-[#7c9cff]"
          />
          <span>
            Режим агента: ИИ может вызывать инструменты приложения. Поддерживается Ollama и
            OpenAI-совместимыми провайдерами.
          </span>
        </label>

        <div className="rounded-lg border border-line bg-field p-3 text-[11px] text-muted">
          Ollama: запустите «ollama serve» и скачайте модель. Для перевода по изображению
          нужна мультимодальная модель. Ключи не попадают в проекты и экспорт.
        </div>
      </div>

      <div className="flex justify-end gap-2 border-t border-line px-4 py-3">
        <button className="btn" onClick={onClose}>
          Отмена
        </button>
        <button className="btn btn-primary" onClick={() => void save()} disabled={busy !== null}>
          {busy === "save" ? (
            <Loader2 size={15} className="animate-spin" />
          ) : (
            <Check size={15} />
          )}
          Сохранить
        </button>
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
        <div className="text-sm font-semibold text-body">Горячие клавиши</div>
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
                <td className="py-2 text-body">{description}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Overlay>
  );
}

const plural = (value: number, one: string, few: string, many: string) => {
  const last = value % 10;
  const lastTwo = value % 100;
  if (last === 1 && lastTwo !== 11) return one;
  if (last >= 2 && last <= 4 && !(lastTwo >= 12 && lastTwo <= 14)) return few;
  return many;
};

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
        <div className="text-sm font-semibold text-body">Экспорт завершён</div>
        <button className="icon-btn h-8 w-8" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-3 p-4 text-sm text-body">
        <div className="text-2xl font-semibold text-body">
          {result.pages} {plural(result.pages, "страница", "страницы", "страниц")}
        </div>
        <div className="text-xs text-muted">
          Нарезка по пробелам между кадрами · формат и качество — из настроек экспорта
        </div>
        {result.zip_path && (
          <div className="rounded-lg border border-line bg-field p-3 text-xs">
            <div className="label">ZIP-архив</div>
            <div className="break-all font-mono text-[11px] text-body">
              {result.zip_path}
            </div>
          </div>
        )}
        <div className="rounded-lg border border-line bg-field p-3 text-xs">
          <div className="label">Файлы</div>
          <div className="break-all font-mono text-[11px] text-body">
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

/**
 * Shown when the OS asks to close the editor with unsaved changes. The Rust
 * backend prevents the close until one of these actions is chosen.
 */
export function ClosePromptModal({
  busy,
  onSave,
  onDiscard,
  onCancel,
}: {
  busy?: boolean;
  onSave: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  return (
    <Overlay onClose={onCancel} width="max-w-md">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="flex items-center gap-2 text-sm font-semibold text-body">
          <AlertTriangle size={16} className="text-amber-400" />
          Несохранённые изменения
        </div>
        <button className="icon-btn h-8 w-8" title="Отмена" onClick={onCancel}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-4 p-4 text-xs text-body">
        <p>
          В документе есть изменения, которые ещё не сохранены. Сохранить их перед
          закрытием?
        </p>
        <div className="flex flex-wrap justify-end gap-2">
          <button className="btn" onClick={onCancel} disabled={busy}>
            Отмена
          </button>
          <button className="btn" onClick={onDiscard} disabled={busy}>
            Закрыть без сохранения
          </button>
          <button className="btn btn-primary" onClick={onSave} disabled={busy}>
            {busy ? <Loader2 size={14} className="animate-spin" /> : null}
            Сохранить и закрыть
          </button>
        </div>
      </div>
    </Overlay>
  );
}

/** Offers to restore the last workspace after startup, with explicit consent. */
export function RestoreWorkspaceModal({
  name,
  documentTitle,
  windowCount,
  reason,
  onRestore,
  onDecline,
}: {
  name: string;
  documentTitle: string;
  windowCount: number;
  reason: string | null;
  onRestore: () => void;
  onDecline: () => void;
}) {
  return (
    <Overlay onClose={onDecline} width="max-w-md">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="flex items-center gap-2 text-sm font-semibold text-body">
          <RotateCcw size={16} className="text-accent" />
          Восстановить рабочее пространство?
        </div>
        <button className="icon-btn h-8 w-8" title="Не сейчас" onClick={onDecline}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-3 p-4 text-xs text-body">
        <div className="rounded-lg border border-line bg-panel2/50 px-3 py-2">
          <div className="font-medium">{name}</div>
          <div className="text-muted">
            {documentTitle || "Документ не сохранён"} · окон: {windowCount}
          </div>
        </div>
        {reason ? (
          <p className="flex items-start gap-2 text-amber-300">
            <AlertTriangle size={14} className="mt-0.5 shrink-0" />
            {reason}. Откройте нужную главу и восстановите пространство из меню «Окна».
          </p>
        ) : (
          <p className="text-muted">
            Будут открыты сохранённые дополнительные окна и восстановлены страницы и
            синхронизация.
          </p>
        )}
        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onDecline}>
            Не сейчас
          </button>
          <button className="btn btn-primary" onClick={onRestore} disabled={!!reason}>
            Восстановить
          </button>
        </div>
      </div>
    </Overlay>
  );
}

/** Save/discard/cancel prompt before replacing the current document. */
export function UnsavedChangesModal({
  action,
  busy,
  onSave,
  onDiscard,
  onCancel,
}: {
  action: string;
  busy?: boolean;
  onSave: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  return (
    <Overlay onClose={onCancel} width="max-w-md">
      <div className="flex items-center justify-between border-b border-line px-4 py-3">
        <div className="flex items-center gap-2 text-sm font-semibold text-body">
          <AlertTriangle size={16} className="text-amber-400" />
          Несохранённые изменения
        </div>
        <button className="icon-btn h-8 w-8" title="Отмена" onClick={onCancel}>
          <X size={16} />
        </button>
      </div>
      <div className="space-y-4 p-4 text-xs text-body">
        <p>
          Перед тем как {action}, нужно сохранить текущие изменения. Иначе они будут
          потеряны.
        </p>
        <div className="flex flex-wrap justify-end gap-2">
          <button className="btn" onClick={onCancel} disabled={busy}>
            Отмена
          </button>
          <button className="btn" onClick={onDiscard} disabled={busy}>
            Не сохранять
          </button>
          <button className="btn btn-primary" onClick={onSave} disabled={busy}>
            {busy ? <Loader2 size={14} className="animate-spin" /> : null}
            Сохранить и продолжить
          </button>
        </div>
      </div>
    </Overlay>
  );
}
