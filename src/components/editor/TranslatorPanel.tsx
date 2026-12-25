import { useEffect, useRef, useState } from "react";
import { ArrowRightLeft, Clipboard, Copy, Loader2, Trash2 } from "lucide-react";
import * as api from "../../lib/api";
import { DEFAULT_ENDPOINTS, languageLabel, languagesFor, type MtProviderId } from "../../lib/mt";
import type { GlossaryEntry } from "../../types";
import OfflineModels from "./OfflineModels";

interface Props {
  onInsert?: (text: string) => void;
  onMessage?: (text: string) => void;
  /** Text handed over from another panel (e.g. OCR); replaces the source field. */
  seedText?: string;
  /** Bumped each time a new seed arrives, even with identical text. */
  seedNonce?: number;
  /** Chapter glossary (names and terminology) applied to offline translation. */
  glossary?: GlossaryEntry[];
}

const STORAGE_KEY = "zps-translator";

interface Persisted {
  provider: MtProviderId;
  endpoint: string;
  source: string;
  target: string;
  sourceText: string;
}

function loadPersisted(): Persisted {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) throw new Error("empty");
    const parsed = JSON.parse(raw) as Partial<Persisted>;
    const provider: MtProviderId =
      parsed.provider === "deepl"
        ? "deepl"
        : parsed.provider === "libretranslate"
        ? "libretranslate"
        : "offline";
    const allowed = languagesFor(provider).map((l) => l.code);
    // A stored "auto" source from an older session is invalid for the offline
    // provider (no auto model); fall back to a real source language.
    const source = allowed.includes(parsed.source ?? "") ? (parsed.source as string) : "zh";
    return {
      provider,
      endpoint: parsed.endpoint ?? "",
      source,
      target: parsed.target ?? "ru",
      sourceText: parsed.sourceText ?? "",
    };
  } catch {
    return {
      provider: "offline",
      endpoint: "",
      source: "zh",
      target: "ru",
      sourceText: "",
    };
  }
}

/**
 * Standalone translator: paste text from any OCR app, translate it, copy the
 * result or drop it straight onto the page as a new text block.
 *
 * This is deliberately independent of the OCR pipeline — the usual workflow is
 * "scan or OCR elsewhere, then paste the text here".
 */
export default function TranslatorPanel({
  onInsert,
  onMessage,
  seedText,
  seedNonce,
  glossary = [],
}: Props) {
  const [state, setState] = useState<Persisted>(loadPersisted);
  const [target, setTarget] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [keyDraft, setKeyDraft] = useState("");
  const [keyStored, setKeyStored] = useState(false);
  const lastSeedRef = useRef<number>(-1);

  // When the OCR panel hands over recognised text, load it into the source
  // field once per nonce so the user can translate it right here.
  useEffect(() => {
    if (seedText === undefined || seedNonce === undefined) return;
    if (lastSeedRef.current === seedNonce) return;
    lastSeedRef.current = seedNonce;
    setState((previous) => ({ ...previous, sourceText: seedText }));
    setTarget("");
    setError(null);
  }, [seedText, seedNonce]);
  // Bumped on every request and on Cancel: a response that arrives after the
  // user cancelled (or started a new one) is dropped instead of overwriting the
  // panel. Tauri commands cannot be aborted mid-flight, so this is how the UI
  // "cancels": the result is simply ignored.
  const requestRef = useRef(0);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    } catch {
      // Settings are a convenience; storage may be full or blocked.
    }
  }, [state]);

  // Keys belong in the OS keyring, not in WebView localStorage. Move any key
  // saved by an older version, then show whether one is already stored.
  useEffect(() => {
    let cancelled = false;
    const providerId = `mt-${state.provider}`;
    const legacyKey = localStorage.getItem(`zps-mt-key-${state.provider}`);
    const load = async () => {
      if (legacyKey) {
        try {
          await api.aiKeySet(providerId, legacyKey);
          localStorage.removeItem(`zps-mt-key-${state.provider}`);
        } catch {
          // Keyring unavailable: keep the legacy value so the key is not lost.
        }
      }
      const stored = await api.aiKeyStatus(providerId).catch(() => false);
      if (!cancelled) {
        setKeyStored(stored);
        setKeyDraft("");
      }
    };
    void load();
    return () => {
      cancelled = true;
    };
  }, [state.provider]);

  const languages = languagesFor(state.provider);
  const endpoint =
    state.endpoint.trim() || DEFAULT_ENDPOINTS[state.provider];

  const run = async () => {
    const text = state.sourceText.trim();
    if (!text) {
      setError("Вставьте исходный текст");
      return;
    }
    const generation = requestRef.current + 1;
    requestRef.current = generation;
    setBusy(true);
    setError(null);
    try {
      const result =
        state.provider === "offline"
          ? await api.offlineMtTranslate(state.source, state.target, text, glossary)
          : await api.mtTranslate({
              provider: state.provider,
              endpoint,
              apiKey: keyDraft.trim() || undefined,
              source: state.source,
              target: state.target,
              text,
            });
      if (requestRef.current !== generation) return; // cancelled or superseded
      setTarget(result);
    } catch (cause) {
      if (requestRef.current !== generation) return;
      setError(String(cause));
    } finally {
      if (requestRef.current === generation) setBusy(false);
    }
  };

  const cancel = () => {
    requestRef.current += 1;
    if (state.provider === "offline") {
      void api.offlineMtCancel().catch(() => undefined);
    }
    setBusy(false);
    setError("Перевод отменён");
  };

  const copy = async () => {
    if (!target) return;
    try {
      await navigator.clipboard.writeText(target);
      onMessage?.("Перевод скопирован");
    } catch {
      onMessage?.("Буфер обмена недоступен");
    }
  };

  const paste = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text) {
        setError("Буфер обмена пуст");
        return;
      }
      setState((previous) => ({ ...previous, sourceText: text }));
    } catch {
      setError("Нет доступа к буферу обмена — вставьте текст через Ctrl+V в поле");
    }
  };

  return (
    <div className="flex h-full flex-col gap-2 overflow-y-auto p-2 text-[11px]">
      <div className="flex items-center gap-1.5">
        <select
          className="field h-7 flex-1 px-1 py-0 text-[11px]"
          value={state.provider}
          onChange={(event) => {
            const provider = event.target.value as MtProviderId;
            const allowed = languagesFor(provider).map((l) => l.code);
            setState((previous) => ({
              ...previous,
              provider,
              endpoint: "",
              source: allowed.includes(previous.source) ? previous.source : "zh",
              target: allowed.includes(previous.target) ? previous.target : "ru",
            }));
          }}
        >
          <option value="offline">Офлайн (локальные модели, без ключа)</option>
          <option value="libretranslate">LibreTranslate (бесплатно, свой сервер)</option>
          <option value="deepl">DeepL (ключ, качество)</option>
        </select>
      </div>

      {state.provider === "offline" ? (
        <>
          {glossary.length > 0 ? (
            <div className="rounded border border-emerald-500/30 bg-emerald-500/10 px-2 py-1 text-[9px] text-emerald-200">
              Глоссарий главы: {glossary.length} терм. Имена и термины сохраняются.
            </div>
          ) : null}
          <OfflineModels onChanged={() => setError(null)} onMessage={onMessage} />
        </>
      ) : (
        <>
          {state.provider === "libretranslate" ? (
            <div className="rounded border border-amber-500/30 bg-amber-500/10 px-2 py-1 text-[9px] text-amber-200">
              Публичный libretranslate.com требует API-ключ. Бесплатный вариант —
              офлайн-модели выше или свой сервер.
            </div>
          ) : null}
        <>
          <input
            className="field h-7 px-2 py-0 text-[11px]"
            placeholder={`Endpoint: ${DEFAULT_ENDPOINTS[state.provider]}`}
            value={state.endpoint}
            onChange={(event) =>
              setState((previous) => ({ ...previous, endpoint: event.target.value }))
            }
          />

          <input
            className="field h-7 px-2 py-0 text-[11px]"
            type="password"
            placeholder={
              keyStored
                ? "Ключ сохранён в системном хранилище"
                : state.provider === "deepl"
                ? "API-ключ DeepL (системное хранилище)"
                : "API-ключ (если нужен)"
            }
            value={keyDraft}
            onChange={(event) => setKeyDraft(event.target.value)}
            onBlur={(event) => {
              const key = event.target.value.trim();
              const providerId = `mt-${state.provider}`;
              void (key ? api.aiKeySet(providerId, key) : api.aiKeyDelete(providerId))
                .then(() => {
                  setKeyStored(Boolean(key));
                  setError(null);
                })
                .catch((cause) => setError(String(cause)));
            }}
          />
        </>
        </>
      )}

      <div className="flex items-center gap-1">
        <select
          className="field h-7 flex-1 px-1 py-0 text-[11px]"
          value={state.source}
          onChange={(event) => setState((previous) => ({ ...previous, source: event.target.value }))}
        >
          {languages.map((language) => (
            <option key={language.code} value={language.code}>
              {language.label}
            </option>
          ))}
        </select>
        <button
          className="icon-btn h-7 w-7"
          title="Поменять языки местами"
          onClick={() =>
            setState((previous) => ({
              ...previous,
              source: previous.target,
              target: previous.source === "auto" ? "en" : previous.source,
            }))
          }
        >
          <ArrowRightLeft size={13} />
        </button>
        <select
          className="field h-7 flex-1 px-1 py-0 text-[11px]"
          value={state.target}
          onChange={(event) => setState((previous) => ({ ...previous, target: event.target.value }))}
        >
          {languages
            .filter((language) => language.code !== "auto")
            .map((language) => (
              <option key={language.code} value={language.code}>
                {language.label}
              </option>
            ))}
        </select>
      </div>

      <div className="flex items-center justify-between">
        <span className="text-[10px] uppercase tracking-wide text-muted">Исходный текст</span>
        <div className="flex gap-1">
          <button className="icon-btn h-6 w-6" title="Вставить из буфера" onClick={() => void paste()}>
            <Clipboard size={12} />
          </button>
          <button
            className="icon-btn h-6 w-6"
            title="Очистить"
            onClick={() => {
              setState((previous) => ({ ...previous, sourceText: "" }));
              setTarget("");
              setError(null);
            }}
          >
            <Trash2 size={12} />
          </button>
        </div>
      </div>
      <textarea
        className="field min-h-[110px] resize-y px-2 py-1 font-mono text-[11px]"
        value={state.sourceText}
        placeholder="Вставьте текст из OCR-приложения или браузера"
        onChange={(event) =>
          setState((previous) => ({ ...previous, sourceText: event.target.value }))
        }
      />

      <button
        className="btn btn-primary h-8"
        disabled={busy || !state.sourceText.trim()}
        onClick={() => void run()}
      >
        {busy ? (
          <>
            <Loader2 size={13} className="animate-spin" /> Перевожу…
          </>
        ) : (
          <>Перевести {languageLabel(state.source)} → {languageLabel(state.target)}</>
        )}
      </button>

      {busy && (
        <button className="btn h-7 text-[10px]" onClick={cancel}>
          Отменить
        </button>
      )}

      {error && (
        <div className="rounded border border-red-500/40 bg-red-500/10 px-2 py-1 text-[10px] text-red-300">
          {error}
        </div>
      )}

      <div className="flex items-center justify-between">
        <span className="text-[10px] uppercase tracking-wide text-muted">Перевод</span>
        <div className="flex gap-1">
          <button className="icon-btn h-6 w-6" title="Копировать перевод" onClick={() => void copy()}>
            <Copy size={12} />
          </button>
        </div>
      </div>
      <textarea
        className="field min-h-[110px] resize-y px-2 py-1 font-mono text-[11px]"
        value={target}
        readOnly
        placeholder="Здесь появится перевод"
      />
      <button
        className="btn h-8"
        disabled={!target.trim()}
        onClick={() => onInsert?.(target)}
        title="Создать текстовый блок на странице с этим переводом"
      >
        Вставить на страницу
      </button>
    </div>
  );
}
