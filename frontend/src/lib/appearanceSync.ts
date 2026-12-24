/**
 * 跨独立 WebView 同步外观（主题 / 强调色 / 语言 / 缩放 / 细粒度密度 / 字体 / 侧栏 / 材质 / 动效）
 * 以及 AI 助手场景默认模型（与设置 → AI 场景一致）。
 *
 * Windows 下子窗必须使用独立 `data_directory`，与主窗 localStorage 隔离；
 * `storage` 事件与 zustand rehydrate 无法跨 profile，需走 Tauri App Event。
 */

import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./isTauriRuntime";
import {
  useSettingsStore,
  type AccentColor,
  type AppearancePatch,
  type Locale,
  type MotionLevel,
  type SidebarPosition,
  type Theme,
  type UiDensity,
  type WindowMaterial,
} from "../stores/settingsStore";
import {
  isAccentColor,
  normalizeHexColor,
} from "./accentPalette";
import {
  clampDensityScale,
  isUiDensity,
  normalizeDensityRegions,
  type DensityRegions,
} from "./densityTokens";
import {
  clampWindowMaterialOpacity,
  isMotionLevel,
  isSidebarPosition,
  isWindowMaterial,
  isWindowMaterialLayerFloorsOverride,
  sanitizeWindowMaterialLayerFloors,
  type WindowMaterialLayerFloorsOverride,
} from "./windowMaterial";
import { clampUiFontSize } from "./appearanceFonts";

export const APPEARANCE_SYNC_EVENT = "omnipanel:appearance-sync";
export const APPEARANCE_REQUEST_EVENT = "omnipanel:appearance-request";

/**
 * 当前 WebView 的唯一发送者标识。Tauri `emit` 会把事件广播回发送者自身；
 * 若不丢弃自己的回声，拖拽滑块时迟到的旧快照会把新值回滚，触发「修改→广播→旧值回滚→再广播」的无限震荡。
 */
const SYNC_SENDER_ID =
  typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
    ? crypto.randomUUID()
    : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;

export interface AppearanceSnapshot {
  /** 发送方窗口标识；主窗监听时用于忽略自己的回声 */
  senderId?: string;
  theme: Theme;
  themePackId?: string;
  accentColor: AccentColor;
  customAccentHex?: string;
  locale: Locale;
  uiScale: number;
  uiDensity: UiDensity;
  densityScale?: number;
  densityRegions?: DensityRegions;
  sidebarPosition?: SidebarPosition;
  uiFontFamily?: string;
  uiFontSize?: number;
  monoFontFamily?: string;
  readingFontFamily?: string;
  dataGridFontFamily?: string;
  terminalFontMode?: "custom" | "mono";
  codeFontMode?: "custom" | "mono";
  windowMaterial?: WindowMaterial;
  windowMaterialOpacity?: number;
  windowMaterialLayerFloors?: WindowMaterialLayerFloorsOverride;
  motionLevel?: MotionLevel;
  /** 助手场景默认模型；缺省字段表示旧主窗未广播，子窗保持本地值 */
  aiScenarioAssistantModelSelectionId?: string | null;
  /** 终端内联 AI 场景默认模型 */
  aiScenarioTerminalModelSelectionId?: string | null;
}

function isTheme(value: unknown): value is Theme {
  return value === "system" || value === "light" || value === "dark";
}

function isNullableString(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function isValidDensityRegions(value: unknown): value is DensityRegions {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.nav === "number" &&
    typeof v.control === "number" &&
    typeof v.row === "number" &&
    typeof v.panel === "number"
  );
}

function isOptionalString(value: unknown): value is string | undefined {
  return value === undefined || typeof value === "string";
}

function isOptionalNumber(value: unknown): value is number | undefined {
  return value === undefined || typeof value === "number";
}

function isOptionalFontMode(value: unknown): value is "custom" | "mono" | undefined {
  return value === undefined || value === "custom" || value === "mono";
}

export function isAppearanceSnapshot(value: unknown): value is AppearanceSnapshot {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return (
    isOptionalString(v.senderId) &&
    isTheme(v.theme) &&
    isOptionalString(v.themePackId) &&
    typeof v.accentColor === "string" &&
    isOptionalString(v.customAccentHex) &&
    typeof v.locale === "string" &&
    typeof v.uiScale === "number" &&
    typeof v.uiDensity === "string" &&
    isOptionalNumber(v.densityScale) &&
    (v.densityRegions === undefined || isValidDensityRegions(v.densityRegions)) &&
    (v.sidebarPosition === undefined || isSidebarPosition(v.sidebarPosition)) &&
    isOptionalString(v.uiFontFamily) &&
    isOptionalNumber(v.uiFontSize) &&
    isOptionalString(v.monoFontFamily) &&
    isOptionalString(v.readingFontFamily) &&
    isOptionalString(v.dataGridFontFamily) &&
    isOptionalFontMode(v.terminalFontMode) &&
    isOptionalFontMode(v.codeFontMode) &&
    (v.windowMaterial === undefined || isWindowMaterial(v.windowMaterial)) &&
    isOptionalNumber(v.windowMaterialOpacity) &&
    (v.windowMaterialLayerFloors === undefined ||
      isWindowMaterialLayerFloorsOverride(v.windowMaterialLayerFloors)) &&
    (v.motionLevel === undefined || isMotionLevel(v.motionLevel)) &&
    (v.aiScenarioAssistantModelSelectionId === undefined ||
      isNullableString(v.aiScenarioAssistantModelSelectionId)) &&
    (v.aiScenarioTerminalModelSelectionId === undefined ||
      isNullableString(v.aiScenarioTerminalModelSelectionId))
  );
}

export function collectAppearanceSnapshot(): AppearanceSnapshot {
  const s = useSettingsStore.getState();
  return {
    theme: s.theme,
    themePackId: s.themePackId,
    accentColor: s.accentColor,
    customAccentHex: s.customAccentHex,
    locale: s.locale,
    uiScale: s.uiScale,
    uiDensity: s.uiDensity,
    densityScale: s.densityScale,
    densityRegions: s.densityRegions,
    sidebarPosition: s.sidebarPosition,
    uiFontFamily: s.uiFontFamily,
    uiFontSize: s.uiFontSize,
    monoFontFamily: s.monoFontFamily,
    readingFontFamily: s.readingFontFamily,
    dataGridFontFamily: s.dataGridFontFamily,
    terminalFontMode: s.terminalFontMode,
    codeFontMode: s.codeFontMode,
    windowMaterial: s.windowMaterial,
    windowMaterialOpacity: s.windowMaterialOpacity,
    windowMaterialLayerFloors: s.windowMaterialLayerFloors,
    motionLevel: s.motionLevel,
    aiScenarioAssistantModelSelectionId: s.aiScenarioAssistantModelSelectionId,
    aiScenarioTerminalModelSelectionId: s.aiScenarioTerminalModelSelectionId,
  };
}

export function applyAppearanceSnapshot(snapshot: AppearanceSnapshot): void {
  const store = useSettingsStore.getState();
  const patch: AppearancePatch = {};
  if (store.theme !== snapshot.theme) patch.theme = snapshot.theme;
  if (snapshot.themePackId && store.themePackId !== snapshot.themePackId) {
    patch.themePackId = snapshot.themePackId;
  }
  if (snapshot.accentColor && isAccentColor(snapshot.accentColor) && store.accentColor !== snapshot.accentColor) {
    patch.accentColor = snapshot.accentColor;
  }
  if (snapshot.customAccentHex !== undefined) {
    const hex = normalizeHexColor(snapshot.customAccentHex);
    if (hex && hex !== store.customAccentHex) patch.customAccentHex = hex;
  }
  if (store.locale !== snapshot.locale) patch.locale = snapshot.locale;
  if (store.uiScale !== snapshot.uiScale) patch.uiScale = snapshot.uiScale;
  if (snapshot.uiDensity && isUiDensity(snapshot.uiDensity) && store.uiDensity !== snapshot.uiDensity) {
    patch.uiDensity = snapshot.uiDensity;
  }
  if (snapshot.densityScale !== undefined) {
    const scale = clampDensityScale(snapshot.densityScale);
    if (scale !== store.densityScale) patch.densityScale = scale;
  }
  if (snapshot.densityRegions !== undefined) {
    const regions = normalizeDensityRegions(snapshot.densityRegions);
    if (
      regions.nav !== store.densityRegions.nav ||
      regions.control !== store.densityRegions.control ||
      regions.row !== store.densityRegions.row ||
      regions.panel !== store.densityRegions.panel
    ) {
      patch.densityRegions = regions;
    }
  }
  if (
    snapshot.sidebarPosition !== undefined &&
    isSidebarPosition(snapshot.sidebarPosition) &&
    store.sidebarPosition !== snapshot.sidebarPosition
  ) {
    patch.sidebarPosition = snapshot.sidebarPosition;
  }
  if (snapshot.uiFontFamily !== undefined && snapshot.uiFontFamily !== store.uiFontFamily) {
    patch.uiFontFamily = snapshot.uiFontFamily;
  }
  if (snapshot.uiFontSize !== undefined) {
    const size = clampUiFontSize(snapshot.uiFontSize);
    if (size !== store.uiFontSize) patch.uiFontSize = size;
  }
  if (snapshot.monoFontFamily !== undefined && snapshot.monoFontFamily !== store.monoFontFamily) {
    patch.monoFontFamily = snapshot.monoFontFamily;
  }
  if (snapshot.readingFontFamily !== undefined && snapshot.readingFontFamily !== store.readingFontFamily) {
    patch.readingFontFamily = snapshot.readingFontFamily;
  }
  if (snapshot.dataGridFontFamily !== undefined && snapshot.dataGridFontFamily !== store.dataGridFontFamily) {
    patch.dataGridFontFamily = snapshot.dataGridFontFamily;
  }
  if (
    snapshot.terminalFontMode !== undefined &&
    (snapshot.terminalFontMode === "custom" || snapshot.terminalFontMode === "mono") &&
    store.terminalFontMode !== snapshot.terminalFontMode
  ) {
    patch.terminalFontMode = snapshot.terminalFontMode;
  }
  if (
    snapshot.codeFontMode !== undefined &&
    (snapshot.codeFontMode === "custom" || snapshot.codeFontMode === "mono") &&
    store.codeFontMode !== snapshot.codeFontMode
  ) {
    patch.codeFontMode = snapshot.codeFontMode;
  }
  if (
    snapshot.windowMaterial !== undefined &&
    isWindowMaterial(snapshot.windowMaterial) &&
    store.windowMaterial !== snapshot.windowMaterial
  ) {
    patch.windowMaterial = snapshot.windowMaterial;
  }
  if (snapshot.windowMaterialOpacity !== undefined) {
    const opacity = clampWindowMaterialOpacity(snapshot.windowMaterialOpacity);
    if (opacity !== store.windowMaterialOpacity) patch.windowMaterialOpacity = opacity;
  }
  if (snapshot.windowMaterialLayerFloors !== undefined) {
    const floors = sanitizeWindowMaterialLayerFloors(snapshot.windowMaterialLayerFloors);
    if (JSON.stringify(floors) !== JSON.stringify(store.windowMaterialLayerFloors)) {
      patch.windowMaterialLayerFloors = floors;
    }
  }
  if (
    snapshot.motionLevel !== undefined &&
    isMotionLevel(snapshot.motionLevel) &&
    store.motionLevel !== snapshot.motionLevel
  ) {
    patch.motionLevel = snapshot.motionLevel;
  }
  if (Object.keys(patch).length > 0) {
    store.applyAppearancePatch(patch);
  }

  const scenarioPatch: {
    aiScenarioAssistantModelSelectionId?: string | null;
    aiScenarioTerminalModelSelectionId?: string | null;
  } = {};
  if (
    snapshot.aiScenarioAssistantModelSelectionId !== undefined &&
    store.aiScenarioAssistantModelSelectionId !== snapshot.aiScenarioAssistantModelSelectionId
  ) {
    scenarioPatch.aiScenarioAssistantModelSelectionId =
      snapshot.aiScenarioAssistantModelSelectionId;
  }
  if (
    snapshot.aiScenarioTerminalModelSelectionId !== undefined &&
    store.aiScenarioTerminalModelSelectionId !== snapshot.aiScenarioTerminalModelSelectionId
  ) {
    scenarioPatch.aiScenarioTerminalModelSelectionId =
      snapshot.aiScenarioTerminalModelSelectionId;
  }
  if (Object.keys(scenarioPatch).length > 0) {
    store.setAiScenarioSettings(scenarioPatch);
  }
}

export async function broadcastAppearance(
  snapshot: AppearanceSnapshot = collectAppearanceSnapshot(),
): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await emit(APPEARANCE_SYNC_EVENT, { ...snapshot, senderId: SYNC_SENDER_ID });
  } catch (e) {
    console.warn("[appearanceSync] broadcast failed", e);
  }
}

/** 是否为本窗口自己发出的快照回声（需忽略，绝不能回灌进本窗 store）。 */
export function isOwnAppearanceEcho(
  snapshot: { senderId?: string },
  ownerId: string = SYNC_SENDER_ID,
): boolean {
  return typeof snapshot.senderId === "string" && snapshot.senderId === ownerId;
}

/** 子窗主动向主窗请求当前外观（显示时 / 启动时）。 */
export async function requestAppearanceSync(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await emit(APPEARANCE_REQUEST_EVENT);
  } catch (e) {
    console.warn("[appearanceSync] request failed", e);
  }
}

/**
 * 主窗：设置变更时广播，并响应子窗请求。
 * 须在 settings persist 水合之后调用。
 */
export function initAppearanceSyncPublisher(): () => void {
  if (!isTauriRuntime()) return () => {};

  void broadcastAppearance();
  let lastSerialized = JSON.stringify(collectAppearanceSnapshot());

  const unsubStore = useSettingsStore.subscribe(() => {
    const serialized = JSON.stringify(collectAppearanceSnapshot());
    if (serialized === lastSerialized) return;
    lastSerialized = serialized;
    void broadcastAppearance();
  });

  let unlistenReq: UnlistenFn | undefined;
  void listen(APPEARANCE_REQUEST_EVENT, () => {
    void broadcastAppearance();
  }).then((fn) => {
    unlistenReq = fn;
  });

  // 子窗（如快捷启动）也可广播场景模型等变更；主窗 apply 后落盘并再广播
  let unlistenSync: UnlistenFn | undefined;
  void listen<AppearanceSnapshot>(APPEARANCE_SYNC_EVENT, (event) => {
    if (!isAppearanceSnapshot(event.payload)) return;
    if (isOwnAppearanceEcho(event.payload)) return;
    applyAppearanceSnapshot(event.payload);
  }).then((fn) => {
    unlistenSync = fn;
  });

  return () => {
    unsubStore();
    unlistenReq?.();
    unlistenSync?.();
  };
}

/**
 * 独立 WebView：监听主窗广播并应用；启动时主动请求一次。
 */
export function initAppearanceSyncSubscriber(): () => void {
  if (!isTauriRuntime()) return () => {};

  let unlisten: UnlistenFn | undefined;
  void listen<AppearanceSnapshot>(APPEARANCE_SYNC_EVENT, (event) => {
    if (!isAppearanceSnapshot(event.payload)) return;
    if (isOwnAppearanceEcho(event.payload)) return;
    applyAppearanceSnapshot(event.payload);
  }).then((fn) => {
    unlisten = fn;
  });

  void requestAppearanceSync();

  return () => {
    unlisten?.();
  };
}