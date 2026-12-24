/**
 * 细粒度界面密度：预设锚点 + 主系数 + 四区域系数。
 * 纯函数模块，不依赖 store / DOM，供 store、文档应用层与预览台复用。
 */

export type DensityPreset = "compact" | "standard" | "comfortable";
export type UiDensity = DensityPreset | "custom";
export type DensityRegion = "nav" | "control" | "row" | "panel";

export interface DensityRegions {
  nav: number;
  control: number;
  row: number;
  panel: number;
}

export const DENSITY_REGIONS: readonly DensityRegion[] = ["nav", "control", "row", "panel"];

export const DENSITY_SCALE = {
  min: 0.8,
  max: 1.2,
  step: 0.02,
  default: 1,
} as const;

export const DENSITY_REGION_SCALE = {
  min: 0.85,
  max: 1.15,
  step: 0.05,
  default: 1,
} as const;

export const DENSITY_PRESETS: Record<DensityPreset, { scale: number; regions: DensityRegions }> = {
  compact: {
    scale: 0.88,
    regions: { nav: 0.95, control: 0.9, row: 0.9, panel: 0.9 },
  },
  standard: {
    scale: 1,
    regions: { nav: 1, control: 1, row: 1, panel: 1 },
  },
  comfortable: {
    scale: 1.1,
    regions: { nav: 1.05, control: 1.05, row: 1.1, panel: 1.05 },
  },
};

export const DENSITY_PRESET_ORDER: readonly DensityPreset[] = [
  "compact",
  "standard",
  "comfortable",
];

export const DEFAULT_DENSITY_REGIONS: DensityRegions = { ...DENSITY_PRESETS.standard.regions };

function roundToStep(value: number, step: number): number {
  return Math.round(value / step) * step;
}

function snapFloat(value: number): number {
  return Math.round(value * 1000) / 1000;
}

export function clampDensityScale(value: unknown): number {
  const n = typeof value === "number" && Number.isFinite(value) ? value : DENSITY_SCALE.default;
  const stepped = roundToStep(n, DENSITY_SCALE.step);
  return snapFloat(Math.min(DENSITY_SCALE.max, Math.max(DENSITY_SCALE.min, stepped)));
}

export function clampDensityRegion(value: unknown): number {
  const n =
    typeof value === "number" && Number.isFinite(value) ? value : DENSITY_REGION_SCALE.default;
  const stepped = roundToStep(n, DENSITY_REGION_SCALE.step);
  return snapFloat(
    Math.min(DENSITY_REGION_SCALE.max, Math.max(DENSITY_REGION_SCALE.min, stepped)),
  );
}

export function normalizeDensityRegions(value: unknown): DensityRegions {
  const raw = value && typeof value === "object" ? (value as Record<string, unknown>) : {};
  return {
    nav: clampDensityRegion(raw.nav),
    control: clampDensityRegion(raw.control),
    row: clampDensityRegion(raw.row),
    panel: clampDensityRegion(raw.panel),
  };
}

export function isUiDensity(value: unknown): value is UiDensity {
  return value === "compact" || value === "standard" || value === "comfortable" || value === "custom";
}

export function isDensityPreset(value: unknown): value is DensityPreset {
  return value === "compact" || value === "standard" || value === "comfortable";
}

export function regionsEqual(a: DensityRegions, b: DensityRegions): boolean {
  return a.nav === b.nav && a.control === b.control && a.row === b.row && a.panel === b.panel;
}

/** 数值恰好命中某预设时返回预设名，否则返回 custom。 */
export function matchDensityPreset(scale: number, regions: DensityRegions): UiDensity {
  for (const preset of DENSITY_PRESET_ORDER) {
    const def = DENSITY_PRESETS[preset];
    if (Math.abs(def.scale - scale) < 0.0005 && regionsEqual(def.regions, regions)) {
      return preset;
    }
  }
  return "custom";
}

export interface DensityFactors {
  scale: number;
  nav: number;
  control: number;
  row: number;
  panel: number;
}

/** 最终因子 = 主系数 × 分区系数。 */
export function computeDensityFactors(scale: number, regions: DensityRegions): DensityFactors {
  const s = clampDensityScale(scale);
  const r = normalizeDensityRegions(regions);
  return {
    scale: s,
    nav: snapFloat(s * r.nav),
    control: snapFloat(s * r.control),
    row: snapFloat(s * r.row),
    panel: snapFloat(s * r.panel),
  };
}

/** 写入 :root / 预览台的 CSS 因子变量。 */
export function densityFactorCssVars(factors: DensityFactors): Record<string, string> {
  return {
    "--density-scale": String(factors.scale),
    "--density-nav": String(factors.nav),
    "--density-control": String(factors.control),
    "--density-row": String(factors.row),
    "--density-panel": String(factors.panel),
  };
}

/**
 * 预览台使用的像素值表（与 tokens.css 中的 calc 基准保持一致）。
 * 仅在预览台内联覆盖局部变量，不影响全局。
 */
export interface DensityPixelTokens {
  spacing: Record<1 | 2 | 3 | 4 | 5 | 6 | 8 | 12, number>;
  controlHSm: number;
  controlHMd: number;
  controlHLg: number;
  controlPadX: number;
  rowPy: number;
  menuItemH: number;
  topbarH: number;
  sidebarItemSize: number;
  sidebarPadY: number;
  sidebarW: number;
  tabH: number;
  statusbarH: number;
  treeRowH: number;
  listRowH: number;
  tableRowH: number;
  panelHeaderH: number;
  panelPad: number;
  cardPad: number;
}

export function densityPixels(scale: number, regions: DensityRegions): DensityPixelTokens {
  const f = computeDensityFactors(scale, regions);
  const px = (base: number, factor: number) => Math.round(base * factor * 100) / 100;
  return {
    spacing: {
      1: px(4, f.scale),
      2: px(8, f.scale),
      3: px(12, f.scale),
      4: px(16, f.scale),
      5: px(20, f.scale),
      6: px(24, f.scale),
      8: px(32, f.scale),
      12: px(48, f.scale),
    },
    controlHSm: px(24, f.control),
    controlHMd: px(30, f.control),
    controlHLg: px(36, f.control),
    controlPadX: px(10, f.control),
    rowPy: px(12, f.control),
    menuItemH: px(28, f.control),
    topbarH: px(44, f.nav),
    sidebarItemSize: px(40, f.nav),
    sidebarPadY: px(12, f.nav),
    sidebarW: px(56, f.nav),
    tabH: px(32, f.nav),
    statusbarH: px(24, f.nav),
    treeRowH: px(26, f.row),
    listRowH: px(30, f.row),
    tableRowH: px(28, f.row),
    panelHeaderH: px(34, f.panel),
    panelPad: px(16, f.panel),
    cardPad: px(14, f.panel),
  };
}

/** 预览台内联 CSS 变量（像素化，避免依赖 calc 在局部作用域的继承差异）。 */
export function densityPixelCssVars(tokens: DensityPixelTokens): Record<string, string> {
  const px = (n: number) => `${n}px`;
  return {
    "--sp-1": px(tokens.spacing[1]),
    "--sp-2": px(tokens.spacing[2]),
    "--sp-3": px(tokens.spacing[3]),
    "--sp-4": px(tokens.spacing[4]),
    "--sp-5": px(tokens.spacing[5]),
    "--sp-6": px(tokens.spacing[6]),
    "--sp-8": px(tokens.spacing[8]),
    "--sp-12": px(tokens.spacing[12]),
    "--control-h-sm": px(tokens.controlHSm),
    "--control-h-md": px(tokens.controlHMd),
    "--control-h-lg": px(tokens.controlHLg),
    "--control-pad-x": px(tokens.controlPadX),
    "--row-py": px(tokens.rowPy),
    "--menu-item-h": px(tokens.menuItemH),
    "--topbar-h": px(tokens.topbarH),
    "--sidebar-item-size": px(tokens.sidebarItemSize),
    "--sidebar-pad-y": px(tokens.sidebarPadY),
    "--sidebar-w": px(tokens.sidebarW),
    "--tab-h": px(tokens.tabH),
    "--statusbar-h": px(tokens.statusbarH),
    "--tree-row-h": px(tokens.treeRowH),
    "--list-row-h": px(tokens.listRowH),
    "--table-row-h": px(tokens.tableRowH),
    "--panel-header-h": px(tokens.panelHeaderH),
    "--panel-pad": px(tokens.panelPad),
    "--card-pad": px(tokens.cardPad),
  };
}

export function formatDensityPercent(scale: number): string {
  return `${Math.round(clampDensityScale(scale) * 100)}%`;
}