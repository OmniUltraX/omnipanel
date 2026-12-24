/** 外观字体栈构建与场景解析（纯函数，可单测）。 */

export const UI_FONT_FALLBACK =
  'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", sans-serif';

export const MONO_FONT_FALLBACK =
  '"Cascadia Mono", "Cascadia Code", "JetBrains Mono", Consolas, "Liberation Mono", "Maple Mono NF CN", ui-monospace, monospace';

export const DATA_GRID_FALLBACK =
  '"Geist Variable", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI", system-ui, sans-serif';

export const UI_FONT_SIZE_OPTIONS = [12, 13, 14, 15] as const;
export type UiFontSize = (typeof UI_FONT_SIZE_OPTIONS)[number];
export const DEFAULT_UI_FONT_SIZE: UiFontSize = 13;

export function clampUiFontSize(value: unknown): UiFontSize {
  const n = typeof value === "number" && Number.isFinite(value) ? Math.round(value) : DEFAULT_UI_FONT_SIZE;
  if ((UI_FONT_SIZE_OPTIONS as readonly number[]).includes(n)) {
    return n as UiFontSize;
  }
  return DEFAULT_UI_FONT_SIZE;
}

export function quoteFontFamily(family: string): string {
  return `"${family.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
}

/** 空字符串使用默认栈；否则用所选字体 + 默认回退栈。 */
export function buildFontStack(family: string | undefined, fallback: string): string {
  const trimmed = (family ?? "").trim();
  return trimmed ? `${quoteFontFamily(trimmed)}, ${fallback}` : fallback;
}

export interface FontSceneSource {
  uiFontFamily: string;
  monoFontFamily: string;
  readingFontFamily: string;
  dataGridFontFamily: string;
  terminalFontFamily: string;
  terminalFontMode: "custom" | "mono";
  sqlEditorFontFamily: string;
  codeFontMode: "custom" | "mono";
}

export function resolveUiFontStack(s: Pick<FontSceneSource, "uiFontFamily">): string {
  return buildFontStack(s.uiFontFamily, UI_FONT_FALLBACK);
}

export function resolveMonoFontStack(s: Pick<FontSceneSource, "monoFontFamily">): string {
  return buildFontStack(s.monoFontFamily, MONO_FONT_FALLBACK);
}

/** 阅读场景：自定义 > 跟随标准字体栈。 */
export function resolveReadingFontStack(
  s: Pick<FontSceneSource, "readingFontFamily" | "uiFontFamily">,
): string {
  const trimmed = s.readingFontFamily.trim();
  if (!trimmed) return resolveUiFontStack(s);
  return `${quoteFontFamily(trimmed)}, ${UI_FONT_FALLBACK}`;
}

export function resolveDataGridFontStack(
  s: Pick<FontSceneSource, "dataGridFontFamily" | "uiFontFamily">,
): string {
  const trimmed = s.dataGridFontFamily.trim();
  if (!trimmed) return DATA_GRID_FALLBACK;
  return `${quoteFontFamily(trimmed)}, ${UI_FONT_FALLBACK}`;
}

/** 终端：跟随等宽 或 自定义终端字体。 */
export function resolveTerminalFontStack(
  s: Pick<FontSceneSource, "terminalFontMode" | "terminalFontFamily" | "monoFontFamily">,
): string {
  if (s.terminalFontMode === "mono") return resolveMonoFontStack(s);
  return buildFontStack(s.terminalFontFamily, MONO_FONT_FALLBACK);
}

/** 代码编辑器（SQL / JSON / YAML）：跟随等宽 或 自定义编辑器字体。 */
export function resolveCodeFontStack(
  s: Pick<FontSceneSource, "codeFontMode" | "sqlEditorFontFamily" | "monoFontFamily">,
): string {
  if (s.codeFontMode === "mono") return resolveMonoFontStack(s);
  return buildFontStack(s.sqlEditorFontFamily, MONO_FONT_FALLBACK);
}