import type {
  GlossaryEntry,
  ItemGroup,
  Layer,
  OcrRegion,
  PageInfo,
  ProjectVersion,
  TranslationItem,
} from "../types";

export interface ProjectMetaInput {
  base: Record<string, unknown>;
  title: string;
  pages: PageInfo[];
  groups: ItemGroup[];
  layers: Layer[];
  activeLayer: string;
  ocrRegions: OcrRegion[];
  translations: TranslationItem[];
  glossary: GlossaryEntry[];
  versions: ProjectVersion[];
}

/**
 * Composes persisted meta from live editor state. `page_infos` must always be
 * written explicitly: a chapter imported directly has no page metadata in
 * `meta`, and losing it turns the strip back into one giant page on reopen.
 */
export function buildProjectMeta(input: ProjectMetaInput): Record<string, unknown> {
  return {
    ...input.base,
    title: input.title,
    groups: input.groups,
    layers: input.layers,
    active_layer: input.activeLayer,
    page_infos: input.pages,
    ocr_regions: input.ocrRegions,
    translations: input.translations,
    glossary: input.glossary,
    versions: input.versions,
  };
}
