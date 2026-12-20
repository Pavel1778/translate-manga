import { useMemo, useState } from "react";
import {
  AlertTriangle,
  BookMarked,
  CheckCircle2,
  ChevronRight,
  Languages,
  Replace,
  Save,
  Search,
  Trash2,
  Type,
} from "lucide-react";
import type {
  GlossaryEntry,
  Item,
  OcrRegion,
  PageInfo,
  TextStyle,
  TranslationItem,
} from "../../types";
import {
  chapterTranslationStats,
  planTranslationInsert,
  searchChapter,
  textItemStats,
  type StyleScope,
  type TextSearchOptions,
  type TextSearchScope,
} from "../../lib/chapterText";
import type { TextPreset } from "../../lib/textPresets";
import { chapterReviewIssues, type ReviewReason } from "../../lib/chapterReview";

interface Props {
  items: Item[];
  pages: PageInfo[];
  activePage: number;
  selectedIds: string[];
  translations: TranslationItem[];
  regions: OcrRegion[];
  glossary: GlossaryEntry[];
  textStyle: TextStyle;
  presets: TextPreset[];
  busy?: boolean;
  onFocusItem: (id: string) => void;
  onFocusTranslation: (id: string) => void;
  onFocusRegion: (id: string) => void;
  onReplace: (
    query: string,
    replacement: string,
    scope: TextSearchScope,
    options: TextSearchOptions,
    includeSource?: boolean
  ) => number;
  onApplyStyle: (style: Partial<TextStyle>, scope: StyleScope, label?: string) => number;
  onApplyPreset: (preset: TextPreset, scope: StyleScope) => number;
  onSavePreset: (name: string, style: TextStyle) => TextPreset;
  onDeletePreset: (id: string) => void;
  onApplyGlossary: () => number;
  onInsertAllTranslations: () => number;
  onGoToPage: (index: number) => void;
}

const scopes: Array<[TextSearchScope, string]> = [
  ["all", "Везде"],
  ["text", "Текст"],
  ["translations", "Перевод"],
];

const styleScopes: Array<[StyleScope, string]> = [
  ["selected", "Выделение"],
  ["page", "Страница"],
  ["chapter", "Глава"],
];

function Progress({ value }: { value: number }) {
  return (
    <div className="h-1.5 w-full overflow-hidden rounded bg-panel2">
      <div
        className="h-full bg-emerald-500 transition-all"
        style={{ width: `${Math.round(Math.min(1, Math.max(0, value)) * 100)}%` }}
      />
    </div>
  );
}

function Section({
  title,
  icon,
  children,
}: {
  title: string;
  icon: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="space-y-2 border-b border-line px-2.5 py-2.5">
      <div className="flex items-center gap-1.5 text-[11px] font-semibold text-body">
        <span className="text-accent">{icon}</span>
        {title}
      </div>
      {children}
    </section>
  );
}

export default function ChapterPanel({
  items,
  pages,
  activePage,
  selectedIds,
  translations,
  regions,
  glossary,
  textStyle,
  presets,
  busy,
  onFocusItem,
  onFocusTranslation,
  onFocusRegion,
  onReplace,
  onApplyStyle,
  onApplyPreset,
  onSavePreset,
  onDeletePreset,
  onApplyGlossary,
  onInsertAllTranslations,
  onGoToPage,
}: Props) {
  const [reviewPage, setReviewPage] = useState(0);
  const [query, setQuery] = useState("");
  const [replacement, setReplacement] = useState("");
  const [searchScope, setSearchScope] = useState<TextSearchScope>("all");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [wholeWord, setWholeWord] = useState(false);
  const [includeSource, setIncludeSource] = useState(false);
  const [styleScope, setStyleScope] = useState<StyleScope>("selected");
  const [presetId, setPresetId] = useState(presets[0]?.id ?? "");
  const [presetName, setPresetName] = useState("");
  const [message, setMessage] = useState<string | null>(null);

  const options: TextSearchOptions = { caseSensitive, wholeWord };
  const matches = useMemo(
    () =>
      searchChapter(
        items,
        translations,
        regions,
        pages,
        query,
        searchScope,
        options,
        150
      ),
    [items, translations, regions, pages, query, searchScope, caseSensitive, wholeWord]
  );
  const translationStats = useMemo(
    () => chapterTranslationStats(translations, regions, pages),
    [translations, regions, pages]
  );
  const textStats = useMemo(() => textItemStats(items), [items]);
  const readyUnlinked = useMemo(
    () => planTranslationInsert(translations, regions).length,
    [translations, regions]
  );
  const reviewIssues = useMemo(() => chapterReviewIssues(regions, translations), [regions, translations]);
  const reviewPageSize = 50;
  const reviewLastPage = Math.max(0, Math.ceil(reviewIssues.length / reviewPageSize) - 1);
  const visibleReviewPage = Math.min(reviewPage, reviewLastPage);
  const visibleReviewIssues = reviewIssues.slice(visibleReviewPage * reviewPageSize, (visibleReviewPage + 1) * reviewPageSize);
  const reviewLabels: Record<ReviewReason, string> = {
    missing: "нет перевода", pending: "ожидает перевода", error: "ошибка перевода", empty: "пустой перевод",
    "low-confidence": "низкая уверенность OCR (< 60%)",
  };
  const activePreset = presets.find((preset) => preset.id === presetId) ?? presets[0];

  const runReplace = () => {
    if (!query) return;
    const count = onReplace(query, replacement, searchScope, options, includeSource);
    setMessage(count ? `Заменено вхождений: ${count}` : "Совпадений не найдено");
  };

  const runPreset = () => {
    if (!activePreset) return;
    const count = onApplyPreset(activePreset, styleScope);
    setMessage(count ? `Пресет применён: ${count} блок(ов)` : "Нет текстовых блоков");
  };

  return (
    <div className="flex h-full flex-col overflow-y-auto text-[11px]">
      <Section title="Готовность главы" icon={<CheckCircle2 size={13} />}>
        <div className="flex items-center justify-between text-[10px] text-muted">
          <span>
            Переведено {translationStats.ready} из {translationStats.total}
          </span>
          <span className="font-mono text-body">
            {Math.round(translationStats.readiness * 100)}%
          </span>
        </div>
        <Progress value={translationStats.readiness} />
        <div className="grid grid-cols-4 gap-1 text-center">
          {(
            [
              ["Ожидают", translationStats.pending, "text-muted"],
              ["Готово", translationStats.ready, "text-emerald-400"],
              ["Правка", translationStats.edited, "text-amber-400"],
              ["Ошибки", translationStats.error, "text-rose-400"],
            ] as const
          ).map(([label, value, color]) => (
            <div key={label} className="rounded bg-panel2/60 py-1">
              <div className={`text-[13px] font-semibold ${color}`}>{value}</div>
              <div className="text-[9px] text-muted">{label}</div>
            </div>
          ))}
        </div>
        <button
          className="btn h-7 w-full px-2"
          disabled={busy || readyUnlinked === 0}
          onClick={() => {
            const count = onInsertAllTranslations();
            setMessage(count ? `Вставлено переводов: ${count}` : "Нет готовых переводов");
          }}
        >
          <Type size={12} /> Вставить готовые переводы ({readyUnlinked})
        </button>
        <div className="flex flex-wrap gap-x-3 gap-y-0.5 text-[10px] text-muted">
          <span>Текстовых блоков: {textStats.total}</span>
          <span>Пустых: {textStats.empty}</span>
          <span>Вертикальных: {textStats.vertical}</span>
          <span>Вставлено в текст: {translationStats.linked}</span>
          {translationStats.excluded > 0 && (
            <span>Исключено: {translationStats.excluded}</span>
          )}
          {translationStats.orphan > 0 && (
            <span>Без региона: {translationStats.orphan}</span>
          )}
        </div>
      </Section>

      <Section title="Проверка главы" icon={<AlertTriangle size={13} />}>
        <p className="text-[10px] text-muted">
          Области для ручной проверки: отсутствующий, ожидающий или пустой перевод, ошибка и низкая уверенность OCR. Исключённые области не учитываются.
        </p>
        <div className="max-h-44 overflow-y-auto rounded border border-line/70" aria-label="Области для проверки">
          {visibleReviewIssues.map((issue) => (
            <button
              key={issue.regionId}
              type="button"
              className="flex w-full items-start gap-1.5 border-b border-line/50 px-2 py-1.5 text-left last:border-0 hover:bg-panel2/70"
              onClick={() => onFocusRegion(issue.regionId)}
            >
              <span className="shrink-0 font-mono text-muted">стр. {issue.pageIndex + 1}</span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-body">{issue.text || "Пустой текст OCR"}</span>
                <span className="text-amber-400">{issue.reasons.map((reason) => reviewLabels[reason]).join(" · ")}</span>
              </span>
              <ChevronRight size={11} className="mt-0.5 shrink-0 text-muted" />
            </button>
          ))}
          {!reviewIssues.length && (
            <div className="px-2 py-2 text-center text-muted">
              {regions.some((region) => !region.excluded) ? "По этим критериям замечаний нет" : "Нет областей для проверки"}
            </div>
          )}
        </div>
        {reviewIssues.length > reviewPageSize && (
          <div className="flex items-center justify-between gap-1 text-[10px] text-muted">
            <button type="button" className="btn h-7 px-2" disabled={visibleReviewPage === 0}
              onClick={() => setReviewPage(visibleReviewPage - 1)}>Назад</button>
            <span>Области {visibleReviewPage * reviewPageSize + 1}–{Math.min((visibleReviewPage + 1) * reviewPageSize, reviewIssues.length)} из {reviewIssues.length}</span>
            <button type="button" className="btn h-7 px-2" disabled={visibleReviewPage === reviewLastPage}
              onClick={() => setReviewPage(visibleReviewPage + 1)}>Далее</button>
          </div>
        )}
        <p className="text-[10px] text-muted">Список не проверяет смысл перевода или качество вёрстки.</p>
      </Section>

      <Section title="Поиск и замена по главе" icon={<Search size={13} />}>
        <div className="flex items-center gap-1">
          <input
            className="field h-7 min-w-0 flex-1 py-0"
            placeholder="Найти…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <button
            className="btn h-7 px-2"
            onClick={runReplace}
            disabled={!query || busy}
            title="Заменить все совпадения"
          >
            <Replace size={12} />
          </button>
        </div>
        <input
          className="field h-7 w-full py-0"
          placeholder="Заменить на…"
          value={replacement}
          onChange={(event) => setReplacement(event.target.value)}
        />
        <div className="flex flex-wrap items-center gap-1">
          {scopes.map(([key, label]) => (
            <button
              key={key}
              className={`chip ${searchScope === key ? "border-accent text-body" : ""}`}
              onClick={() => setSearchScope(key)}
            >
              {label}
            </button>
          ))}
          <label className="ml-auto flex items-center gap-1 text-[10px] text-muted">
            <input
              type="checkbox"
              checked={caseSensitive}
              onChange={(event) => setCaseSensitive(event.target.checked)}
            />
            Регистр
          </label>
          <label className="flex items-center gap-1 text-[10px] text-muted">
            <input
              type="checkbox"
              checked={wholeWord}
              onChange={(event) => setWholeWord(event.target.checked)}
            />
            Слово
          </label>
          <label
            className="flex items-center gap-1 text-[10px] text-muted"
            title="Заменять также исходный текст OCR, а не только перевод"
          >
            <input
              type="checkbox"
              checked={includeSource}
              onChange={(event) => setIncludeSource(event.target.checked)}
            />
            Оригинал
          </label>
        </div>
        {message && <div className="text-[10px] text-accent">{message}</div>}
        <div className="max-h-44 overflow-y-auto rounded border border-line/70">
          {matches.map((match) => (
            <button
              key={match.id}
              className="flex w-full items-start gap-1.5 border-b border-line/50 px-1.5 py-1 text-left last:border-0 hover:bg-panel2/70"
              onClick={() =>
                match.kind === "text"
                  ? onFocusItem(match.itemId as string)
                  : onFocusTranslation(match.translationId as string)
              }
            >
              <span className="mt-0.5 shrink-0 rounded bg-panel2 px-1 text-[9px] text-muted">
                {match.pageIndex + 1}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-body">{match.snippet}</span>
                <span className="text-[9px] text-muted">
                  {match.kind === "text" ? "холст" : `перевод · ${match.field}`}
                </span>
              </span>
              <ChevronRight size={11} className="mt-0.5 shrink-0 text-muted" />
            </button>
          ))}
          {query && matches.length === 0 && (
            <div className="px-2 py-2 text-center text-muted">Ничего не найдено</div>
          )}
          {!query && (
            <div className="px-2 py-2 text-center text-muted">
              Введите запрос — найдёт по тексту на холсте и переводам
            </div>
          )}
        </div>
      </Section>

      <Section title="Стили и шаблоны" icon={<Type size={13} />}>
        <select
          className="field h-7 w-full py-0"
          value={activePreset?.id ?? ""}
          onChange={(event) => setPresetId(event.target.value)}
        >
          {presets.map((preset) => (
            <option key={preset.id} value={preset.id}>
              {preset.name}
              {preset.builtin ? "" : " · свой"}
            </option>
          ))}
        </select>
        <div className="flex flex-wrap items-center gap-1">
          {styleScopes.map(([key, label]) => (
            <button
              key={key}
              className={`chip ${styleScope === key ? "border-accent text-body" : ""}`}
              onClick={() => setStyleScope(key)}
            >
              {label}
            </button>
          ))}
          <button className="btn ml-auto h-7 px-2" onClick={runPreset} disabled={!activePreset || busy}>
            Применить
          </button>
        </div>
        <div className="flex gap-1">
          <input
            className="field h-7 min-w-0 flex-1 py-0"
            placeholder="Имя нового пресета"
            value={presetName}
            onChange={(event) => setPresetName(event.target.value)}
          />
          <button
            className="btn h-7 px-2"
            disabled={!presetName.trim()}
            onClick={() => {
              const preset = onSavePreset(presetName, textStyle);
              setPresetName("");
              setPresetId(preset.id);
              setMessage(`Пресет сохранён: ${preset.name}`);
            }}
            title="Сохранить текущий стиль как пресет"
          >
            <Save size={12} />
          </button>
        </div>
        <div className="flex flex-wrap gap-1">
          {presets
            .filter((preset) => !preset.builtin)
            .map((preset) => (
              <span
                key={preset.id}
                className="flex items-center gap-1 rounded border border-line bg-panel2/50 px-1.5 py-0.5"
              >
                {preset.name}
                <button
                  className="text-muted hover:text-rose-400"
                  onClick={() => {
                    onDeletePreset(preset.id);
                    if (presetId === preset.id) setPresetId(presets[0]?.id ?? "");
                  }}
                  title="Удалить пресет"
                >
                  <Trash2 size={10} />
                </button>
              </span>
            ))}
        </div>
        <button
          className="btn h-7 w-full px-2"
          onClick={() => {
            const count = onApplyStyle(textStyle, styleScope, "Текущий стиль по главе");
            setMessage(count ? `Текущий стиль применён: ${count}` : "Нет текстовых блоков");
          }}
          disabled={busy}
        >
          Применить текущий стиль к области
        </button>
      </Section>

      <Section title="Глоссарий и термины" icon={<BookMarked size={13} />}>
        <div className="text-[10px] text-muted">
          Терминов: {glossary.length}. Замена идёт по всем переводам, длинные термины
          обрабатываются первыми.
        </div>
        <button
          className="btn h-7 w-full px-2"
          disabled={!glossary.length || busy}
          onClick={() => {
            const count = onApplyGlossary();
            setMessage(count ? `Глоссарий применён: ${count}` : "Совпадений нет");
          }}
        >
          <Languages size={12} /> Применить глоссарий ко всем переводам
        </button>
      </Section>

      <Section title="Страницы и прогресс" icon={<CheckCircle2 size={13} />}>
        <div className="max-h-56 space-y-1 overflow-y-auto">
          {translationStats.perPage.map((page) => {
            const total = page.total || 1;
            const progress = page.total ? page.ready / total : 0;
            const hasError = page.error > 0;
            return (
              <button
                key={page.pageIndex}
                className={`w-full rounded border px-1.5 py-1 text-left ${
                  page.pageIndex === activePage
                    ? "border-accent/70 bg-accent/10"
                    : "border-line/60 hover:bg-panel2/60"
                }`}
                onClick={() => onGoToPage(page.pageIndex)}
                title={`Страница ${page.pageIndex + 1}: ${page.ready}/${page.total}`}
              >
                <div className="flex items-center gap-1">
                  <span className="font-mono text-[10px] text-body">
                    {page.pageIndex + 1}
                  </span>
                  <span className="text-[9px] text-muted">
                    {page.ready}/{page.total}
                  </span>
                  {hasError && <AlertTriangle size={10} className="text-rose-400" />}
                  <span className="ml-auto text-[9px] text-muted">
                    {page.total ? `${Math.round(progress * 100)}%` : "нет переводов"}
                  </span>
                </div>
                <div className="mt-0.5">
                  <Progress value={progress} />
                </div>
              </button>
            );
          })}
          {!translationStats.perPage.length && (
            <div className="py-2 text-center text-muted">Страницы не загружены</div>
          )}
        </div>
        <div className="text-[10px] text-muted">
          Выделено объектов: {selectedIds.length}
        </div>
      </Section>
    </div>
  );
}
