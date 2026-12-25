import { useState } from "react";
import { Bot, Send, Settings2, Sparkles, Trash2, User } from "lucide-react";
import type { ChatMessage, ProviderConfig } from "../types";
import { supportsAgentMode } from "../lib/agentMode";

interface Props {
  messages: ChatMessage[];
  busy: boolean;
  provider: ProviderConfig;
  agentMode: boolean;
  setAgentMode: (value: boolean) => void;
  onSend: (text: string) => void;
  onOpenSettings: () => void;
  onClear: () => void;
  status: string;
}

export default function ChatPanel({
  messages,
  busy,
  provider,
  agentMode,
  setAgentMode,
  onSend,
  onOpenSettings,
  onClear,
  status,
}: Props) {
  const [text, setText] = useState("");
  const agentSupported = supportsAgentMode(provider.kind);

  const send = () => {
    const value = text.trim();
    if (!value || busy) return;
    onSend(value);
    setText("");
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center justify-between border-b border-line px-3 py-2">
        <div className="flex items-center gap-2">
          <Sparkles size={16} className="text-accent" />
          <div className="leading-tight">
            <div className="text-xs font-semibold text-body">ИИ-ассистент</div>
            <div className="text-[10px] text-muted">
              {provider.name} · {provider.model || "модель не выбрана"}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-1">
          <button className="icon-btn h-8 w-8" onClick={onOpenSettings} title="Настройки ИИ">
            <Settings2 size={15} />
          </button>
          <button className="icon-btn h-8 w-8" onClick={onClear} title="Очистить чат">
            <Trash2 size={15} />
          </button>
        </div>
      </div>

      <label
        className={`flex items-center gap-2 border-b border-line px-3 py-2 text-[11px] text-muted ${
          agentSupported ? "" : "opacity-60"
        }`}
      >
        <input
          type="checkbox"
          checked={agentSupported && agentMode}
          disabled={!agentSupported}
          onChange={(event) => setAgentMode(event.target.checked)}
          className="accent-[#7c9cff]"
        />
        {agentSupported
          ? "Режим агента: ИИ может обрезать, переводить, вставлять текст и экспортировать"
          : `Режим агента недоступен для ${provider.name}: доступен только чат`}
      </label>

      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto p-3">
        {messages.length === 0 && (
          <div className="space-y-3 rounded-xl border border-line bg-panel/60 p-3 text-xs text-body">
            <p className="text-body">
              Привет! Я помогу с литературным переводом и могу управлять приложением.
            </p>
            <p className="text-muted">
              Попробуйте: «переведи выделенный бабл», «убери рекламную шапку сверху 120 px»,
              «вставь перевод в бабл», «экспортируй главу».
            </p>
            <div className="flex flex-wrap gap-1.5">
              {[
                "Переведи выделенный бабл",
                "Убери рекламную шапку сверху 120 px",
                "Экспортируй главу в ZIP",
              ].map((hint) => (
                <button
                  key={hint}
                  className="chip hover:border-accent/60 hover:text-body"
                  onClick={() => onSend(hint)}
                >
                  {hint}
                </button>
              ))}
            </div>
          </div>
        )}

        {messages.map((message, index) => {
          if (message.role === "tool") {
            return (
              <div key={index} className="flex items-start gap-2 text-[11px] text-muted">
                <Bot size={13} className="mt-0.5 text-accent2" />
                <div className="rounded-lg border border-line bg-field px-2 py-1.5">
                  <span className="text-body">
                    Результат инструмента {message.tool_name ?? ""}:
                  </span>{" "}
                  <span className="whitespace-pre-wrap">{message.content}</span>
                </div>
              </div>
            );
          }
          const isUser = message.role === "user";
          return (
            <div
              key={index}
              className={`flex gap-2 ${isUser ? "justify-end" : "justify-start"}`}
            >
              {!isUser && (
                <div className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-accent/15 text-accent">
                  <Bot size={14} />
                </div>
              )}
              <div
                className={`max-w-[85%] rounded-xl px-3 py-2 text-xs leading-relaxed ${
                  isUser
                    ? "bg-accent/20 text-body"
                    : "border border-line bg-panel/80 text-body"
                }`}
              >
                <div className="whitespace-pre-wrap">{message.content || "…"}</div>
                {message.tool_calls && message.tool_calls.length > 0 && (
                  <div className="mt-2 space-y-1">
                    {message.tool_calls.map((call) => (
                      <div
                        key={call.id}
                        className="rounded-md border border-accent/30 bg-accent/10 px-2 py-1 text-[10px] text-accent"
                      >
                        вызов инструмента: {call.name}
                      </div>
                    ))}
                  </div>
                )}
              </div>
              {isUser && (
                <div className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-panel2 text-body">
                  <User size={14} />
                </div>
              )}
            </div>
          );
        })}

        {busy && (
          <div className="flex items-center gap-2 text-[11px] text-muted">
            <span className="h-2 w-2 animate-pulse rounded-full bg-accent" />
            {status || "ИИ думает…"}
          </div>
        )}
      </div>

      <div className="border-t border-line p-3">
        <div className="flex items-end gap-2">
          <textarea
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                send();
              }
            }}
            placeholder="Напишите сообщение или команду…"
            className="field min-h-[44px] max-h-32 resize-none"
            rows={2}
          />
          <button
            className="btn btn-primary h-10 px-3"
            onClick={send}
            disabled={busy || !text.trim()}
            title="Отправить"
          >
            <Send size={16} />
          </button>
        </div>
        <div className="mt-1.5 text-[10px] text-muted">
          Enter — отправить, Shift+Enter — новая строка
        </div>
      </div>
    </div>
  );
}
