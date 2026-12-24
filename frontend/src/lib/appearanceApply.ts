/**
 * 外观统一文档应用层：把 settingsStore 中的外观状态一次性写入 <html> 属性与 :root CSS 变量。
 * 所有 setter / 水合 / initSettings / 跨窗快照都必须走这里。
 */

import { resolveAccentPalette, type AccentColor } from "./accentPalette";
import {
  resolveDataGridFontStack,
  resolveMonoFontStack,
  resolveReadingFontStack,
  resolveUiFontStack,
  clampUiFontSize,
} from "./appearanceFonts";
import {
  clampWindowMaterialOpacity,
  computeMaterialLayerAlphas,
  isActiveWindowMaterial,
  type MaterialLayerAlphas,
  type MotionLevel,
  type SidebarPosition,
  type WindowMaterial,
  type WindowMaterialLayerFloorsOverride,
} from "./windowMaterial";
import {
  computeDensityFactors,
  densityFactorCssVars,
  type DensityRegions,
  type UiDensity,
} from "./densityTokens";

export type AppearanceTheme = "system" | "light" | "dark";

export interface AppearanceApplyState {
  theme: AppearanceTheme;
  resolved: "light" | "dark";
  accentColor: AccentColor;
  customAccentHex: string;
  uiDensity: UiDensity;
  densityScale: number;
  densityRegions: DensityRegions;
  sidebarPosition: SidebarPosition;
  motionLevel: MotionLevel;
  uiFontFamily: string;
  uiFontSize: number;
  monoFontFamily: string;
  readingFontFamily: string;
  dataGridFontFamily: string;
  windowMaterial: WindowMaterial;
  windowMaterialOpacity: number;
  windowMaterialLayerFloors?: WindowMaterialLayerFloorsOverride;
}

/**
 * 写入强调色变量。
 * 强调色始终归用户所有：主题包（包括内置 omni.theme.default）不得覆盖，
 * 因此这里不再因 data-plugin-theme="1" 提前返回。
 */
export function applyAccentVars(
  root: HTMLElement,
  state: Pick<AppearanceApplyState, "accentColor" | "customAccentHex">,
): void {
  const palette = resolveAccentPalette(state.accentColor, state.customAccentHex);
  root.style.setProperty("--border-focus", "var(--accent)");
  root.style.setProperty("--accent", palette.accent);
  root.style.setProperty("--accent-hover", palette.accentHover);
  root.style.setProperty("--accent-active", palette.accentActive);
  root.style.setProperty("--accent-soft", palette.accentSoft);
  root.style.setProperty("--color-accent", palette.accent);
  root.style.setProperty("--color-accent-hover", palette.accentHover);
  root.style.setProperty("--color-accent-active", palette.accentActive);
  root.style.setProperty("--color-accent-soft", palette.accentSoft);
  root.setAttribute("data-accent", state.accentColor);
}

export function applyFontVars(
  root: HTMLElement,
  state: Pick<
    AppearanceApplyState,
    | "uiFontFamily"
    | "uiFontSize"
    | "monoFontFamily"
    | "readingFontFamily"
    | "dataGridFontFamily"
  >,
): void {
  root.style.setProperty("--font-ui", resolveUiFontStack(state));
  root.style.setProperty("--font-mono-stack", resolveMonoFontStack(state));
  root.style.setProperty("--font-reading", resolveReadingFontStack(state));
  root.style.setProperty("--font-data-grid", resolveDataGridFontStack(state));
  root.style.setProperty("--font", "var(--font-ui)");
  root.style.setProperty("--font-size", `${clampUiFontSize(state.uiFontSize)}px`);
}

export function applyDensityVars(
  root: HTMLElement,
  state: Pick<AppearanceApplyState, "uiDensity" | "densityScale" | "densityRegions">,
): void {
  const factors = computeDensityFactors(state.densityScale, state.densityRegions);
  const vars = densityFactorCssVars(factors);
  for (const [key, value] of Object.entries(vars)) {
    root.style.setProperty(key, value);
  }
  // 同步写入像素值：grid 列宽与 workspaceDockMeasure 直接读取 --sidebar-w 时拿到精确宽度
  root.style.setProperty(
    "--sidebar-w",
    `${Math.round(56 * factors.nav * 100) / 100}px`,
  );
  root.setAttribute("data-density", state.uiDensity);
}

const MATERIAL_ALPHA_VARS: ReadonlyArray<[keyof MaterialLayerAlphas, string]> = [
  ["chrome", "--mat-chrome-a"],
  ["bg", "--mat-bg-a"],
  ["deeper", "--mat-deeper-a"],
  ["surface", "--mat-surface-a"],
  ["surfaceHover", "--mat-surface-hover-a"],
  ["surfaceActive", "--mat-surface-active-a"],
  ["content", "--mat-content-a"],
  ["overlay", "--mat-overlay-a"],
];

export function applyMaterialVars(
  root: HTMLElement,
  state: Pick<
    AppearanceApplyState,
    "windowMaterial" | "windowMaterialOpacity" | "windowMaterialLayerFloors"
  >,
): void {
  root.style.setProperty(
    "--material-alpha",
    `${clampWindowMaterialOpacity(state.windowMaterialOpacity)}%`,
  );
  const floorOverride = isActiveWindowMaterial(state.windowMaterial)
    ? state.windowMaterialLayerFloors?.[state.windowMaterial]
    : undefined;
  const alphas = computeMaterialLayerAlphas(
    state.windowMaterial,
    state.windowMaterialOpacity,
    floorOverride,
  );
  if (!alphas) {
    for (const [, cssVar] of MATERIAL_ALPHA_VARS) root.style.removeProperty(cssVar);
    return;
  }
  for (const [key, cssVar] of MATERIAL_ALPHA_VARS) {
    root.style.setProperty(cssVar, `${alphas[key].toFixed(2)}%`);
  }
}

export function applyAppearanceToDocument(state: AppearanceApplyState): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.setAttribute("data-theme", state.resolved);
  root.setAttribute("data-sidebar-position", state.sidebarPosition);
  root.setAttribute("data-motion", state.motionLevel);
  applyDensityVars(root, state);
  applyAccentVars(root, state);
  applyFontVars(root, state);
  applyMaterialVars(root, state);
}