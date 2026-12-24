import { create } from "zustand";
import { persist } from "zustand/middleware";
import { DEFAULT_KNOWLEDGE_EMBEDDING_OLLAMA_MODEL, migrateLegacyEmbeddingSettings } from "../lib/knowledgeEmbeddingModel";
import {
  DEFAULT_CONTROLLABLE_PROTOCOL_STATUS,
  normalizeControllableProtocolStatus,
  type ControllableProtocolTabKey,
} from "../lib/protocolLabConfig";
import type { SqlKeywordCase } from "../lib/sqlKeywordCase";
import {
  DEFAULT_SQL_KEYWORD_CASE,
  normalizeSqlKeywordCase,
} from "../lib/sqlKeywordCase";
import type { TerminalApprovalMode } from "../lib/terminalApprovalTypes";
import { restoreDockWindowChromeAfterLayout } from "../lib/restoreDockWindowChromeAfterLayout";
import {
  normalizeRecentModelIds,
  rememberRecentModelIds,
} from "../lib/ai/recentModelOptions";
import { isOmnipanelWebBuild } from "../lib/isTauriRuntime";
import {
  clampDensityScale,
  DEFAULT_DENSITY_REGIONS,
  DENSITY_PRESETS,
  isUiDensity,
  matchDensityPreset,
  normalizeDensityRegions,
  type DensityPreset,
  type DensityRegion,
  type DensityRegions,
  type UiDensity,
} from "../lib/densityTokens";
import {
  isAccentColor,
  normalizeHexColor,
  type AccentColor,
} from "../lib/accentPalette";
import {
  clampWindowMaterialLayerFloor,
  clampWindowMaterialOpacity,
  isActiveWindowMaterial,
  isMotionLevel,
  isSidebarPosition,
  isWindowMaterial,
  isWindowMaterialLayerKey,
  resolveWindowMaterialLayerFloors,
  sanitizeWindowMaterialLayerFloors,
  type ActiveWindowMaterial,
  type MotionLevel,
  type SidebarPosition,
  type WindowMaterial,
  type WindowMaterialLayerFloorsOverride,
  type WindowMaterialLayerKey,
} from "../lib/windowMaterial";
import { clampUiFontSize } from "../lib/appearanceFonts";
import {
  applyAccentVars,
  applyAppearanceToDocument,
  type AppearanceApplyState,
} from "../lib/appearanceApply";

export type Locale = "zh-CN" | "en-US";
export type Theme = "system" | "light" | "dark";

export * from "../lib/densityTokens";
export * from "../lib/accentPalette";
export * from "../lib/windowMaterial";
export {
  UI_FONT_SIZE_OPTIONS,
  DEFAULT_UI_FONT_SIZE,
  clampUiFontSize,
  resolveTerminalFontStack,
  resolveCodeFontStack,
  resolveMonoFontStack,
} from "../lib/appearanceFonts";

/** 主窗口 / 工作区独立窗口点击关闭时的行为 */
export type CloseBehavior = "ask" | "tray" | "quit";

export const CLOSE_BEHAVIOR_OPTIONS: readonly CloseBehavior[] = ["ask", "tray", "quit"];

export function normalizeCloseBehavior(value: unknown): CloseBehavior {
  if (value === "ask" || value === "tray" || value === "quit") return value;
  return "ask";
}

/** 表数据详情面板位置：右侧（默认）或底部 */
export type DatabaseTableDetailPosition = "right" | "bottom";

export function normalizeDatabaseTableDetailPosition(
  value: unknown,
): DatabaseTableDetailPosition {
  if (value === "right" || value === "bottom") return value;
  return "right";
}

/** 界面全局缩放（百分比），适用于 Tauri WebView（html zoom） */
export const UI_SCALE = {
  min: 80,
  max: 150,
  default: 100,
  step: 5,
} as const;

export type ProxyProtocol = "http" | "https" | "socks5";

export interface ProxyConfig {
  enabled: boolean;
  protocol: ProxyProtocol;
  host: string;
  port: number;
  username: string;
  password: string;
}

export const DEFAULT_PROXY: ProxyConfig = {
  enabled: false,
  protocol: "http",
  host: "",
  port: 8080,
  username: "",
  password: "",
};

export type AiDisplayMode = "subwindow" | "dockview";

/**
 * 发送给 AI 的上下文范围。
 * - minimal / full：注入模块与终端摘要（密钥类内容仍强制打码）
 * - none：不注入模块/终端/Composer 自动上下文
 */
export type AiDataSharing = "minimal" | "full" | "none";

export const AI_DATA_SHARING_OPTIONS: readonly AiDataSharing[] = [
  "minimal",
  "full",
  "none",
];

export function normalizeAiDataSharing(value: unknown): AiDataSharing {
  if (value === "minimal" || value === "full" || value === "none") return value;
  return "minimal";
}

/** 详情面板呈现方式：右侧滑入抽屉 / 居中浮动窗口 */
export type DetailPanelMode = "drawer" | "floating";

export type TerminalCursorStyle = "block" | "bar" | "underline";

/** 新终端 Tab 默认输入模式：直通 / 命令栏 */
export type TerminalDefaultInputMode = "interactive" | "external";

export const TERMINAL_DEFAULT_INPUT_MODE_OPTIONS: readonly TerminalDefaultInputMode[] = [
  "interactive",
  "external",
];

export function normalizeTerminalDefaultInputMode(
  value: unknown,
): TerminalDefaultInputMode {
  if (value === "interactive" || value === "external") return value;
  return "interactive";
}

/** 远程终端 tmux 复用模式：auto（探测可用就用）/ always（强制，不可用报错）/ never（直连） */
export type TerminalTmuxMode = "auto" | "always" | "never";

export const TERMINAL_TMUX_MODE_OPTIONS: readonly TerminalTmuxMode[] = ["auto", "always", "never"];

export function normalizeTerminalTmuxMode(value: unknown): TerminalTmuxMode {
  if (value === "auto" || value === "always" || value === "never") return value;
  return "auto";
}

export const AI_DOCK_WIDTH_MIN = 280;
export const AI_DOCK_WIDTH_DEFAULT = 380;

export const KNOWLEDGE_CHUNK_SIZE = {
  min: 200,
  max: 4000,
  default: 800,
  step: 100,
} as const;

export const KNOWLEDGE_CHUNK_OVERLAP = {
  min: 0,
  max: 1000,
  default: 100,
  step: 50,
} as const;

export const KNOWLEDGE_TOP_N = {
  min: 1,
  max: 50,
  default: 5,
  step: 1,
} as const;

export function clampKnowledgeChunkSize(value: number): number {
  const stepped = Math.round(value / KNOWLEDGE_CHUNK_SIZE.step) * KNOWLEDGE_CHUNK_SIZE.step;
  return Math.min(KNOWLEDGE_CHUNK_SIZE.max, Math.max(KNOWLEDGE_CHUNK_SIZE.min, stepped));
}

export function clampKnowledgeChunkOverlap(value: number, chunkSize: number): number {
  const stepped = Math.round(value / KNOWLEDGE_CHUNK_OVERLAP.step) * KNOWLEDGE_CHUNK_OVERLAP.step;
  const max = Math.max(0, chunkSize - 100);
  return Math.min(max, Math.max(KNOWLEDGE_CHUNK_OVERLAP.min, stepped));
}

export function clampKnowledgeTopN(value: number): number {
  return Math.min(KNOWLEDGE_TOP_N.max, Math.max(KNOWLEDGE_TOP_N.min, Math.round(value)));
}

/** SQL 查询结果每页行数（设置页可选值）。 */
export const DATABASE_QUERY_PAGE_SIZE_OPTIONS = [10, 100, 1000, 5000] as const;
export type DatabaseQueryPageSize = (typeof DATABASE_QUERY_PAGE_SIZE_OPTIONS)[number];
export const DEFAULT_DATABASE_QUERY_PAGE_SIZE: DatabaseQueryPageSize = 100;

export function clampDatabaseQueryPageSize(value: number): DatabaseQueryPageSize {
  const n = Math.round(value);
  if ((DATABASE_QUERY_PAGE_SIZE_OPTIONS as readonly number[]).includes(n)) {
    return n as DatabaseQueryPageSize;
  }
  return DEFAULT_DATABASE_QUERY_PAGE_SIZE;
}

/** SQL 编辑器字号可选值。 */
export const SQL_EDITOR_FONT_SIZE_OPTIONS = [11, 12, 13, 14, 15, 16, 18] as const;
export type SqlEditorFontSize = (typeof SQL_EDITOR_FONT_SIZE_OPTIONS)[number];
export const DEFAULT_SQL_EDITOR_FONT_SIZE: SqlEditorFontSize = 13;

/** SQL 编辑器行高可选值（倍数）。 */
export const SQL_EDITOR_LINE_HEIGHT_OPTIONS = [1.2, 1.4, 1.6, 1.8] as const;
export type SqlEditorLineHeight = (typeof SQL_EDITOR_LINE_HEIGHT_OPTIONS)[number];
export const DEFAULT_SQL_EDITOR_LINE_HEIGHT: SqlEditorLineHeight = 1.6;

export const DEFAULT_SQL_EDITOR_FONT_FAMILY = "Cascadia Code";

export type { SqlKeywordCase };
export { DEFAULT_SQL_KEYWORD_CASE, normalizeSqlKeywordCase };

export function clampSqlEditorFontSize(value: number): SqlEditorFontSize {
  const n = Math.round(value);
  if ((SQL_EDITOR_FONT_SIZE_OPTIONS as readonly number[]).includes(n)) {
    return n as SqlEditorFontSize;
  }
  return DEFAULT_SQL_EDITOR_FONT_SIZE;
}

/** 按可选档位放大/缩小一档（Ctrl+滚轮）。已在边界则保持不变。 */
export function stepSqlEditorFontSize(current: number, direction: 1 | -1): SqlEditorFontSize {
  const opts = SQL_EDITOR_FONT_SIZE_OPTIONS;
  let idx = opts.findIndex((n) => n === current);
  if (idx < 0) {
    idx = opts.reduce(
      (best, n, i) => (Math.abs(n - current) < Math.abs(opts[best]! - current) ? i : best),
      0,
    );
  }
  const next = Math.max(0, Math.min(opts.length - 1, idx + direction));
  return opts[next]!;
}

/** 表数据网格字号选项（与 SQL 编辑器一致，默认更紧凑 12） */
export const DATABASE_TABLE_GRID_FONT_SIZE_OPTIONS = SQL_EDITOR_FONT_SIZE_OPTIONS;
export type DatabaseTableGridFontSize = (typeof DATABASE_TABLE_GRID_FONT_SIZE_OPTIONS)[number];
export const DEFAULT_DATABASE_TABLE_GRID_FONT_SIZE: DatabaseTableGridFontSize = 12;

export function clampDatabaseTableGridFontSize(value: number): DatabaseTableGridFontSize {
  const n = Math.round(value);
  if ((DATABASE_TABLE_GRID_FONT_SIZE_OPTIONS as readonly number[]).includes(n)) {
    return n as DatabaseTableGridFontSize;
  }
  return DEFAULT_DATABASE_TABLE_GRID_FONT_SIZE;
}

function applyDocumentDatabaseTableGridFontSize(size: number) {
  const px = clampDatabaseTableGridFontSize(size);
  document.documentElement.style.setProperty("--omni-db-table-grid-font-size", `${px}px`);
}

export function clampSqlEditorLineHeight(value: number): SqlEditorLineHeight {
  const stepped = Math.round(value * 10) / 10;
  if ((SQL_EDITOR_LINE_HEIGHT_OPTIONS as readonly number[]).includes(stepped)) {
    return stepped as SqlEditorLineHeight;
  }
  return DEFAULT_SQL_EDITOR_LINE_HEIGHT;
}

/** 文件详情预览允许的最大文件大小（字节）。 */
export const FILE_PREVIEW_THRESHOLD_OPTIONS = [
  256 * 1024,
  512 * 1024,
  1024 * 1024,
  2 * 1024 * 1024,
  5 * 1024 * 1024,
  10 * 1024 * 1024,
] as const;
export type FilePreviewThresholdBytes = (typeof FILE_PREVIEW_THRESHOLD_OPTIONS)[number];
export const DEFAULT_FILE_PREVIEW_THRESHOLD_BYTES: FilePreviewThresholdBytes = 1024 * 1024;

export function clampFilePreviewThresholdBytes(value: number): FilePreviewThresholdBytes {
  const n = Math.round(value);
  if ((FILE_PREVIEW_THRESHOLD_OPTIONS as readonly number[]).includes(n)) {
    return n as FilePreviewThresholdBytes;
  }
  return DEFAULT_FILE_PREVIEW_THRESHOLD_BYTES;
}

export const DEFAULT_FILE_TRANSFER_CONCURRENCY = 2;

export function clampFileTransferConcurrency(value: number): number {
  if (!Number.isFinite(value)) return DEFAULT_FILE_TRANSFER_CONCURRENCY;
  return Math.min(8, Math.max(1, Math.round(value)));
}

/** 0 = 不限制；单位字节/秒 */
export const FILE_TRANSFER_RATE_LIMIT_OPTIONS = [
  0,
  512 * 1024,
  1024 * 1024,
  2 * 1024 * 1024,
  5 * 1024 * 1024,
  10 * 1024 * 1024,
  50 * 1024 * 1024,
] as const;
export type FileTransferRateLimitBps = (typeof FILE_TRANSFER_RATE_LIMIT_OPTIONS)[number];
export const DEFAULT_FILE_TRANSFER_RATE_LIMIT_BPS: FileTransferRateLimitBps = 0;

export function clampFileTransferRateLimitBps(value: number): FileTransferRateLimitBps {
  const n = Math.round(value);
  if ((FILE_TRANSFER_RATE_LIMIT_OPTIONS as readonly number[]).includes(n)) {
    return n as FileTransferRateLimitBps;
  }
  return DEFAULT_FILE_TRANSFER_RATE_LIMIT_BPS;
}

/** 外观配置的可同步子集（跨窗口同步 / handoff / 外观方案共用） */
export interface AppearancePatch {
  theme?: Theme;
  themePackId?: string;
  accentColor?: AccentColor;
  customAccentHex?: string;
  locale?: Locale;
  uiScale?: number;
  uiDensity?: UiDensity;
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
}

interface SettingsState {
  locale: Locale;
  uiDensity: UiDensity;
  /** 细粒度密度主系数（0.80–1.20）与四区域系数（0.85–1.15） */
  densityScale: number;
  densityRegions: DensityRegions;
  sidebarPosition: SidebarPosition;
  uiScale: number;
  theme: Theme;
  accentColor: AccentColor;
  customAccentHex: string;
  uiFontFamily: string;
  uiFontSize: number;
  monoFontFamily: string;
  readingFontFamily: string;
  dataGridFontFamily: string;
  terminalFontMode: "custom" | "mono";
  codeFontMode: "custom" | "mono";
  windowMaterial: WindowMaterial;
  windowMaterialOpacity: number;
  windowMaterialLayerFloors: WindowMaterialLayerFloorsOverride;
  motionLevel: MotionLevel;
  proxy: ProxyConfig;
  aiDisplayMode: AiDisplayMode;
  /** 发送给 AI 的数据范围（模块/终端上下文） */
  aiDataSharing: AiDataSharing;
  aiDockWidth: number;
  detailPanelMode: DetailPanelMode;
  terminalFontFamily: string;
  terminalFontSize: number;
  terminalLineHeight: number;
  terminalCursorStyle: TerminalCursorStyle;
  terminalCursorBlink: boolean;
  terminalScrollback: number;
  terminalGpuAccel: boolean;
  terminalCopyOnSelect: boolean;
  terminalHistoryPersist: boolean;
  terminalHistoryMaxBlocks: number;
  /** cd 成功后自动拼接 ls；初始化完成后也会执行一次 */
  terminalAutoLsAfterCd: boolean;
  /** 自动拼接的 ls 子命令，默认 ls，可填 ls -a */
  terminalAutoLsCommand: string;
  /** SSH 断线后自动重连（指数退避，最多 5 次） */
  terminalAutoReconnectSsh: boolean;
  /** 远程终端 tmux 复用模式：auto / always / never */
  terminalTmuxMode: TerminalTmuxMode;
  /** 新终端 Tab 默认输入模式（直通 / 命令栏） */
  terminalDefaultInputMode: TerminalDefaultInputMode;
  /** 直通模式：自然语言 Enter 进入 Shell Agent 环 */
  terminalPassthroughAiEnter: boolean;
  /** Shell Agent：命令执行后自动把 observation 续轮（依赖既有 tool result 管线） */
  terminalShellAgentAutocontinue: boolean;
  knowledgeChunkSize: number;
  knowledgeChunkOverlap: number;
  knowledgeTopN: number;
  knowledgeEmbeddingModelMode: import("../lib/knowledgeEmbeddingModel").KnowledgeEmbeddingModelMode;
  knowledgeEmbeddingModelSelectionId: string | null;
  knowledgeEmbeddingOllamaModel: import("../lib/knowledgeEmbeddingModel").KnowledgeEmbeddingOllamaModel;
  /** AI 助手场景默认模型（aiModelsStore selection id） */
  aiScenarioAssistantModelSelectionId: string | null;
  /** 终端内联 AI 默认模型 */
  aiScenarioTerminalModelSelectionId: string | null;
  /** 模型下拉里最近选过的 selection id，新的在前 */
  aiRecentModelSelectionIds: string[];
  /** Agent Router 是否启用 */
  aiGatewayEnabled: boolean;
  /** Agent Router 端口 */
  aiGatewayPort: number;
  /** Agent Router API Key（空表示不校验） */
  aiGatewayApiKey: string;
  /** 绑定 0.0.0.0（LAN）而非 127.0.0.1 */
  aiGatewayBindLan: boolean;
  /** 外部 MCP 调用终端工具是否需审批 */
  mcpExternalRequireApproval: boolean;
  /** 终端命令审批档位：严格 / 查看 / 宽松 */
  terminalApprovalMode: TerminalApprovalMode;
  /** AI 终端命令永久白名单（审批键，如 du / docker ps） */
  terminalCommandWhitelist: string[];
  databaseQueryPageSize: DatabaseQueryPageSize;
  /** 表数据「记录/值」详情面板位置 */
  databaseTableDetailPosition: DatabaseTableDetailPosition;
  /** 连接树是否允许表/视图节点展开显示字段、索引等详情 */
  databaseSchemaTreeShowTableChildren: boolean;
  /** 表数据面板网格文字字号（px） */
  databaseTableGridFontSize: DatabaseTableGridFontSize;
  sqlEditorFontFamily: string;
  sqlEditorFontSize: SqlEditorFontSize;
  sqlEditorLineHeight: SqlEditorLineHeight;
  sqlKeywordCase: SqlKeywordCase;
  formatSqlOnSave: boolean;
  /** 重新打开 SQL 查询时是否展开底部结果面板 */
  sqlResultPanelDefaultOpen: boolean;
  filePreviewThresholdBytes: FilePreviewThresholdBytes;
  /** 文件索引存储目录，空字符串表示默认 ~/.omnipd/files/index */
  fileIndexStorageDir: string;
  /** 跨 SFTP 远程直传策略：ask | always | never */
  fileRemoteDirectPolicy: "ask" | "always" | "never";
  /** 跨连接传输并发数（1–8） */
  fileTransferConcurrency: number;
  /** 中继限速（字节/秒，0=不限制） */
  fileTransferRateLimitBps: FileTransferRateLimitBps;
  /** 协议实验室可配置 Tab 的开关状态 */
  protocolLabTabs: Record<ControllableProtocolTabKey, "open" | "closed">;
  /** 危险操作优先使用操作系统在场验证 */
  osPresenceEnabled: boolean;
  /** 点击窗口关闭按钮：询问 / 最小化到托盘 / 直接退出 */
  closeBehavior: CloseBehavior;
  /** 主题包 id（v1 仅 CSS token，禁止 JS） */
  themePackId: string;
  resolved: "light" | "dark";
  setLocale: (locale: Locale) => void;
  setCloseBehavior: (closeBehavior: CloseBehavior) => void;
  setUiDensity: (density: UiDensity) => void;
  setDensityPreset: (preset: DensityPreset) => void;
  setDensityScale: (scale: number) => void;
  setDensityRegion: (region: DensityRegion, value: number) => void;
  resetDensity: () => void;
  setSidebarPosition: (position: SidebarPosition) => void;
  setUiScale: (percent: number) => void;
  setTheme: (theme: Theme) => void;
  setThemePackId: (themePackId: string) => void;
  setAccentColor: (color: AccentColor, customHex?: string) => void;
  setCustomAccentHex: (hex: string) => void;
  setUiFontFamily: (family: string) => void;
  setUiFontSize: (size: number) => void;
  setMonoFontFamily: (family: string) => void;
  setReadingFontFamily: (family: string) => void;
  setDataGridFontFamily: (family: string) => void;
  setTerminalFontMode: (mode: "custom" | "mono") => void;
  setCodeFontMode: (mode: "custom" | "mono") => void;
  setWindowMaterial: (material: WindowMaterial) => void;
  setWindowMaterialOpacity: (opacity: number) => void;
  setWindowMaterialLayerFloor: (
    material: ActiveWindowMaterial,
    layer: WindowMaterialLayerKey,
    value: number,
  ) => void;
  resetWindowMaterialLayerFloors: (material: ActiveWindowMaterial) => void;
  setMotionLevel: (level: MotionLevel) => void;
  applyAppearancePatch: (patch: Partial<AppearancePatch>) => void;
  setProxy: (proxy: ProxyConfig) => void;
  setAiDisplayMode: (mode: AiDisplayMode) => void;
  setAiDataSharing: (mode: AiDataSharing) => void;
  setAiDockWidth: (width: number) => void;
  setDetailPanelMode: (mode: DetailPanelMode) => void;
  setTerminalSettings: (patch: Partial<Pick<SettingsState,
    "terminalFontFamily" | "terminalFontMode" | "terminalFontSize" | "terminalLineHeight" |
    "terminalCursorStyle" | "terminalCursorBlink" | "terminalScrollback" |
    "terminalGpuAccel" | "terminalCopyOnSelect" | "terminalHistoryPersist" |
    "terminalHistoryMaxBlocks" | "terminalAutoLsAfterCd" | "terminalAutoLsCommand" |
    "terminalAutoReconnectSsh" | "terminalTmuxMode" |
    "terminalDefaultInputMode" | "terminalPassthroughAiEnter" |
    "terminalShellAgentAutocontinue"
  >>) => void;
  setKnowledgeSettings: (patch: Partial<Pick<SettingsState,
    "knowledgeChunkSize" | "knowledgeChunkOverlap" | "knowledgeTopN" |
    "knowledgeEmbeddingModelMode" | "knowledgeEmbeddingModelSelectionId" | "knowledgeEmbeddingOllamaModel"
  >>) => void;
  setAiScenarioSettings: (patch: Partial<Pick<SettingsState,
    "aiScenarioAssistantModelSelectionId" | "aiScenarioTerminalModelSelectionId"
  >>) => void;
  rememberRecentModel: (id: string) => void;
  setAiGatewaySettings: (patch: Partial<Pick<SettingsState,
    "aiGatewayEnabled" | "aiGatewayPort" | "aiGatewayApiKey" | "aiGatewayBindLan" | "mcpExternalRequireApproval"
  >>) => void;
  setTerminalApprovalMode: (
    mode: TerminalApprovalMode,
  ) => void;
  setTerminalCommandWhitelist: (keys: string[]) => void;
  setDatabaseSettings: (patch: Partial<Pick<SettingsState,
    | "databaseQueryPageSize"
    | "databaseTableDetailPosition"
    | "databaseSchemaTreeShowTableChildren"
    | "databaseTableGridFontSize"
    | "sqlEditorFontFamily"
    | "sqlEditorFontSize"
    | "sqlEditorLineHeight"
    | "sqlKeywordCase"
    | "formatSqlOnSave"
    | "sqlResultPanelDefaultOpen"
  >>) => void;
  setFileSettings: (patch: Partial<Pick<SettingsState, "filePreviewThresholdBytes" | "fileIndexStorageDir" | "fileRemoteDirectPolicy" | "fileTransferConcurrency" | "fileTransferRateLimitBps">>) => void;
  setProtocolLabSettings: (
    patch: Partial<Pick<SettingsState, "protocolLabTabs">>,
  ) => void;
  setOsPresenceEnabled: (enabled: boolean) => void;
}

export function clampUiScale(percent: number): number {
  const stepped = Math.round(percent / UI_SCALE.step) * UI_SCALE.step;
  return Math.min(UI_SCALE.max, Math.max(UI_SCALE.min, stepped));
}

function applyDocumentUiScale(percent: number) {
  const scale = clampUiScale(percent) / 100;
  document.documentElement.style.setProperty("--ui-scale", String(scale));
  document.documentElement.setAttribute("data-ui-scale", String(clampUiScale(percent)));
  // 100% 时卸掉 zoom，减少与系统 DPI / RasterizationScale 叠乘造成的跨屏脏帧
  if (scale === 1) {
    document.documentElement.style.removeProperty("zoom");
  } else {
    document.documentElement.style.zoom = String(scale);
  }
}

function applyDocumentLocale(locale: Locale) {
  document.documentElement.lang = locale;
}

function applyDocumentAccentColor(color: AccentColor, customHex?: string) {
  if (typeof document === "undefined") return;
  applyAccentVars(document.documentElement, {
    accentColor: color,
    customAccentHex: customHex ?? useSettingsStore.getState().customAccentHex,
  });
}

function getSystemTheme(): "light" | "dark" {
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function resolveTheme(theme: Theme): "light" | "dark" {
  return theme === "system" ? getSystemTheme() : theme;
}

/** 把当前 store 外观状态完整写入文档（属性 + CSS 变量）。 */
export function applyCurrentAppearance(): void {
  const state = useSettingsStore.getState();
  const applyState: AppearanceApplyState = {
    theme: state.theme,
    resolved: state.resolved,
    accentColor: state.accentColor,
    customAccentHex: state.customAccentHex,
    uiDensity: state.uiDensity,
    densityScale: state.densityScale,
    densityRegions: state.densityRegions,
    sidebarPosition: state.sidebarPosition,
    motionLevel: state.motionLevel,
    uiFontFamily: state.uiFontFamily,
    uiFontSize: state.uiFontSize,
    monoFontFamily: state.monoFontFamily,
    readingFontFamily: state.readingFontFamily,
    dataGridFontFamily: state.dataGridFontFamily,
    windowMaterial: state.windowMaterial,
    windowMaterialOpacity: state.windowMaterialOpacity,
    windowMaterialLayerFloors: state.windowMaterialLayerFloors,
  };
  applyAppearanceToDocument(applyState);
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      locale: "zh-CN",
      uiDensity: "standard",
      densityScale: 1,
      densityRegions: { ...DEFAULT_DENSITY_REGIONS },
      sidebarPosition: "left",
      uiScale: UI_SCALE.default,
      theme: "system",
      themePackId: "omni.theme.default",
      accentColor: "blue",
      customAccentHex: "#007aff",
      uiFontFamily: "",
      uiFontSize: 13,
      monoFontFamily: "",
      readingFontFamily: "",
      dataGridFontFamily: "",
      terminalFontMode: "custom",
      codeFontMode: "custom",
      windowMaterial: "none",
      windowMaterialOpacity: 80,
      windowMaterialLayerFloors: {},
      motionLevel: "full",
      proxy: { ...DEFAULT_PROXY },
      aiDisplayMode: isOmnipanelWebBuild() ? "dockview" : "subwindow",
      aiDataSharing: "minimal",
      aiDockWidth: AI_DOCK_WIDTH_DEFAULT,
      detailPanelMode: "drawer",
      terminalFontFamily: "Cascadia Code",
      terminalFontSize: 13,
      terminalLineHeight: 1.6,
      terminalCursorStyle: "bar",
      terminalCursorBlink: true,
      terminalScrollback: 10000,
      terminalGpuAccel: true,
      terminalCopyOnSelect: false,
      terminalHistoryPersist: true,
      terminalHistoryMaxBlocks: 200,
      terminalAutoLsAfterCd: true,
      terminalAutoLsCommand: "ls",
      terminalAutoReconnectSsh: true,
      terminalTmuxMode: "auto",
      terminalDefaultInputMode: "interactive",
      terminalPassthroughAiEnter: true,
      terminalShellAgentAutocontinue: true,
      knowledgeChunkSize: KNOWLEDGE_CHUNK_SIZE.default,
      knowledgeChunkOverlap: KNOWLEDGE_CHUNK_OVERLAP.default,
      knowledgeTopN: KNOWLEDGE_TOP_N.default,
      knowledgeEmbeddingModelMode: "configured",
      knowledgeEmbeddingModelSelectionId: null,
      knowledgeEmbeddingOllamaModel: { ...DEFAULT_KNOWLEDGE_EMBEDDING_OLLAMA_MODEL },
      aiScenarioAssistantModelSelectionId: null,
      aiScenarioTerminalModelSelectionId: null,
      aiRecentModelSelectionIds: [],
      aiGatewayEnabled: true,
      aiGatewayPort: import.meta.env.DEV ? 8766 : 8765,
      aiGatewayApiKey: "",
      aiGatewayBindLan: false,
      mcpExternalRequireApproval: true,
      terminalApprovalMode: "view",
      terminalCommandWhitelist: [],
      databaseQueryPageSize: DEFAULT_DATABASE_QUERY_PAGE_SIZE,
      databaseTableDetailPosition: "right",
      databaseSchemaTreeShowTableChildren: false,
      databaseTableGridFontSize: DEFAULT_DATABASE_TABLE_GRID_FONT_SIZE,
      sqlEditorFontFamily: DEFAULT_SQL_EDITOR_FONT_FAMILY,
      sqlEditorFontSize: DEFAULT_SQL_EDITOR_FONT_SIZE,
      sqlEditorLineHeight: DEFAULT_SQL_EDITOR_LINE_HEIGHT,
      sqlKeywordCase: DEFAULT_SQL_KEYWORD_CASE,
      formatSqlOnSave: true,
      sqlResultPanelDefaultOpen: true,
      filePreviewThresholdBytes: DEFAULT_FILE_PREVIEW_THRESHOLD_BYTES,
      fileIndexStorageDir: "",
      fileRemoteDirectPolicy: "ask",
      fileTransferConcurrency: DEFAULT_FILE_TRANSFER_CONCURRENCY,
      fileTransferRateLimitBps: DEFAULT_FILE_TRANSFER_RATE_LIMIT_BPS,
      protocolLabTabs: { ...DEFAULT_CONTROLLABLE_PROTOCOL_STATUS },
      osPresenceEnabled: true,
      closeBehavior: "ask",
      resolved: resolveTheme("system"),
      setLocale: (locale) => {
        applyDocumentLocale(locale);
        set({ locale });
      },
      setCloseBehavior: (closeBehavior) => set({ closeBehavior: normalizeCloseBehavior(closeBehavior) }),
      setUiDensity: (uiDensity) => {
        if (uiDensity !== "custom") {
          const def = DENSITY_PRESETS[uiDensity];
          set({ uiDensity, densityScale: def.scale, densityRegions: { ...def.regions } });
        } else {
          set({ uiDensity });
        }
        applyCurrentAppearance();
      },
      setDensityPreset: (preset) => {
        const def = DENSITY_PRESETS[preset];
        set({ uiDensity: preset, densityScale: def.scale, densityRegions: { ...def.regions } });
        applyCurrentAppearance();
      },
      setDensityScale: (scale) => {
        const densityScale = clampDensityScale(scale);
        set((state) => ({
          densityScale,
          uiDensity: matchDensityPreset(densityScale, state.densityRegions),
        }));
        applyCurrentAppearance();
      },
      setDensityRegion: (region, value) => {
        set((state) => {
          const densityRegions = normalizeDensityRegions({
            ...state.densityRegions,
            [region]: value,
          });
          return {
            densityRegions,
            uiDensity: matchDensityPreset(state.densityScale, densityRegions),
          };
        });
        applyCurrentAppearance();
      },
      resetDensity: () => {
        const def = DENSITY_PRESETS.standard;
        set({ uiDensity: "standard", densityScale: def.scale, densityRegions: { ...def.regions } });
        applyCurrentAppearance();
      },
      setSidebarPosition: (position) => {
        set({ sidebarPosition: isSidebarPosition(position) ? position : "left" });
        applyCurrentAppearance();
      },
      setUiScale: (percent) => {
        const uiScale = clampUiScale(percent);
        applyDocumentUiScale(uiScale);
        set({ uiScale });
      },
      setTheme: (theme) => {
        const resolved = resolveTheme(theme);
        set({ theme, resolved });
        applyCurrentAppearance();
      },
      setThemePackId: (themePackId) => set({ themePackId }),
      setAccentColor: (accentColor, customHex) => {
        const nextColor = isAccentColor(accentColor) ? accentColor : "blue";
        const normalizedHex = customHex !== undefined ? normalizeHexColor(customHex) : null;
        set((state) => ({
          accentColor: nextColor,
          customAccentHex: normalizedHex ?? state.customAccentHex,
        }));
        applyCurrentAppearance();
      },
      setCustomAccentHex: (hex) => {
        const normalized = normalizeHexColor(hex);
        if (!normalized) return;
        set({ customAccentHex: normalized, accentColor: "custom" });
        applyCurrentAppearance();
      },
      setUiFontFamily: (family) => {
        set({ uiFontFamily: family.trim() });
        applyCurrentAppearance();
      },
      setUiFontSize: (size) => {
        set({ uiFontSize: clampUiFontSize(size) });
        applyCurrentAppearance();
      },
      setMonoFontFamily: (family) => {
        set({ monoFontFamily: family.trim() });
        applyCurrentAppearance();
      },
      setReadingFontFamily: (family) => {
        set({ readingFontFamily: family.trim() });
        applyCurrentAppearance();
      },
      setDataGridFontFamily: (family) => {
        set({ dataGridFontFamily: family.trim() });
        applyCurrentAppearance();
      },
      setTerminalFontMode: (mode) => {
        set({ terminalFontMode: mode === "mono" ? "mono" : "custom" });
        applyCurrentAppearance();
      },
      setCodeFontMode: (mode) => {
        set({ codeFontMode: mode === "mono" ? "mono" : "custom" });
        applyCurrentAppearance();
      },
      setWindowMaterial: (material) => {
        if (!isWindowMaterial(material)) return;
        set({ windowMaterial: material });
        applyCurrentAppearance();
      },
      setWindowMaterialOpacity: (opacity) => {
        set({ windowMaterialOpacity: clampWindowMaterialOpacity(opacity) });
        applyCurrentAppearance();
      },
      setWindowMaterialLayerFloor: (material, layer, value) => {
        if (!isActiveWindowMaterial(material) || !isWindowMaterialLayerKey(layer)) return;
        set((state) => {
          const current = resolveWindowMaterialLayerFloors(
            material,
            state.windowMaterialLayerFloors[material],
          );
          const next = {
            ...current,
            [layer]: clampWindowMaterialLayerFloor(layer, value),
          };
          return {
            windowMaterialLayerFloors: {
              ...state.windowMaterialLayerFloors,
              [material]: next,
            },
          };
        });
        applyCurrentAppearance();
      },
      resetWindowMaterialLayerFloors: (material) => {
        if (!isActiveWindowMaterial(material)) return;
        set((state) => {
          if (state.windowMaterialLayerFloors[material] === undefined) return state;
          const next = { ...state.windowMaterialLayerFloors };
          delete next[material];
          return { windowMaterialLayerFloors: next };
        });
        applyCurrentAppearance();
      },
      setMotionLevel: (level) => {
        if (!isMotionLevel(level)) return;
        set({ motionLevel: level });
        applyCurrentAppearance();
      },
      applyAppearancePatch: (patch) => {
        set((state) => {
          const theme: Theme =
            patch.theme === "system" || patch.theme === "light" || patch.theme === "dark"
              ? patch.theme
              : state.theme;
          const accentColor =
            patch.accentColor !== undefined && isAccentColor(patch.accentColor)
              ? patch.accentColor
              : state.accentColor;
          const customHex =
            patch.customAccentHex !== undefined
              ? normalizeHexColor(patch.customAccentHex)
              : null;
          const locale: Locale =
            patch.locale === "zh-CN" || patch.locale === "en-US" ? patch.locale : state.locale;
          const uiScale = patch.uiScale !== undefined ? clampUiScale(patch.uiScale) : state.uiScale;
          const densityScale =
            patch.densityScale !== undefined ? clampDensityScale(patch.densityScale) : state.densityScale;
          const densityRegions =
            patch.densityRegions !== undefined
              ? normalizeDensityRegions(patch.densityRegions)
              : state.densityRegions;
          let uiDensity: UiDensity =
            patch.uiDensity !== undefined && isUiDensity(patch.uiDensity)
              ? patch.uiDensity
              : state.uiDensity;
          if (
            patch.uiDensity === undefined &&
            (patch.densityScale !== undefined || patch.densityRegions !== undefined)
          ) {
            uiDensity = matchDensityPreset(densityScale, densityRegions);
          }
          const next: Partial<SettingsState> = {
            theme,
            resolved: resolveTheme(theme),
            themePackId: patch.themePackId !== undefined ? patch.themePackId : state.themePackId,
            accentColor,
            customAccentHex: customHex ?? state.customAccentHex,
            locale,
            uiScale,
            uiDensity,
            densityScale,
            densityRegions,
            sidebarPosition:
              patch.sidebarPosition !== undefined && isSidebarPosition(patch.sidebarPosition)
                ? patch.sidebarPosition
                : state.sidebarPosition,
            uiFontFamily:
              patch.uiFontFamily !== undefined ? patch.uiFontFamily.trim() : state.uiFontFamily,
            uiFontSize: patch.uiFontSize !== undefined ? clampUiFontSize(patch.uiFontSize) : state.uiFontSize,
            monoFontFamily:
              patch.monoFontFamily !== undefined ? patch.monoFontFamily.trim() : state.monoFontFamily,
            readingFontFamily:
              patch.readingFontFamily !== undefined
                ? patch.readingFontFamily.trim()
                : state.readingFontFamily,
            dataGridFontFamily:
              patch.dataGridFontFamily !== undefined
                ? patch.dataGridFontFamily.trim()
                : state.dataGridFontFamily,
            terminalFontMode:
              patch.terminalFontMode === "mono" || patch.terminalFontMode === "custom"
                ? patch.terminalFontMode
                : state.terminalFontMode,
            codeFontMode:
              patch.codeFontMode === "mono" || patch.codeFontMode === "custom"
                ? patch.codeFontMode
                : state.codeFontMode,
            windowMaterial:
              patch.windowMaterial !== undefined && isWindowMaterial(patch.windowMaterial)
                ? patch.windowMaterial
                : state.windowMaterial,
            windowMaterialOpacity:
              patch.windowMaterialOpacity !== undefined
                ? clampWindowMaterialOpacity(patch.windowMaterialOpacity)
                : state.windowMaterialOpacity,
            windowMaterialLayerFloors:
              patch.windowMaterialLayerFloors !== undefined
                ? sanitizeWindowMaterialLayerFloors(patch.windowMaterialLayerFloors)
                : state.windowMaterialLayerFloors,
            motionLevel:
              patch.motionLevel !== undefined && isMotionLevel(patch.motionLevel)
                ? patch.motionLevel
                : state.motionLevel,
          };
          if (locale !== state.locale) applyDocumentLocale(locale);
          if (uiScale !== state.uiScale) applyDocumentUiScale(uiScale);
          return next;
        });
        applyCurrentAppearance();
      },
      setProxy: (proxy) => set({ proxy }),
      setAiDisplayMode: (aiDisplayMode) => set({ aiDisplayMode }),
      setAiDataSharing: (aiDataSharing) =>
        set({ aiDataSharing: normalizeAiDataSharing(aiDataSharing) }),
      setAiDockWidth: (aiDockWidth) => set({ aiDockWidth }),
      setDetailPanelMode: (detailPanelMode) => set({ detailPanelMode }),
      setTerminalSettings: (patch) => set(patch),
      setKnowledgeSettings: (patch) =>
        set((state) => {
          const chunkSize = patch.knowledgeChunkSize ?? state.knowledgeChunkSize;
          const nextChunkSize = clampKnowledgeChunkSize(chunkSize);
          const nextOverlap =
            patch.knowledgeChunkOverlap !== undefined
              ? clampKnowledgeChunkOverlap(patch.knowledgeChunkOverlap, nextChunkSize)
              : clampKnowledgeChunkOverlap(state.knowledgeChunkOverlap, nextChunkSize);
          return {
            ...patch,
            knowledgeChunkSize: nextChunkSize,
            knowledgeChunkOverlap: nextOverlap,
            knowledgeTopN:
              patch.knowledgeTopN !== undefined
                ? clampKnowledgeTopN(patch.knowledgeTopN)
                : state.knowledgeTopN,
          };
        }),
      setAiScenarioSettings: (patch) => set(patch),
      rememberRecentModel: (id) =>
        set((state) => {
          const aiRecentModelSelectionIds = rememberRecentModelIds(
            state.aiRecentModelSelectionIds,
            id,
          );
          if (
            aiRecentModelSelectionIds.length === state.aiRecentModelSelectionIds.length &&
            aiRecentModelSelectionIds.every(
              (item, index) => item === state.aiRecentModelSelectionIds[index],
            )
          ) {
            return state;
          }
          return { aiRecentModelSelectionIds };
        }),
      setAiGatewaySettings: (patch) => set(patch),
      setTerminalApprovalMode: (terminalApprovalMode) => set({ terminalApprovalMode }),
      setTerminalCommandWhitelist: (terminalCommandWhitelist) =>
        set({
          terminalCommandWhitelist: [
            ...new Set(
              terminalCommandWhitelist
                .map((key) => key.trim().toLowerCase())
                .filter(Boolean),
            ),
          ],
        }),
      setDatabaseSettings: (patch) => {
        const typographyChanged =
          patch.sqlEditorFontFamily !== undefined ||
          patch.sqlEditorFontSize !== undefined ||
          patch.sqlEditorLineHeight !== undefined;
        const nextTableGridFontSize =
          patch.databaseTableGridFontSize !== undefined
            ? clampDatabaseTableGridFontSize(patch.databaseTableGridFontSize)
            : undefined;
        set((state) => ({
          databaseQueryPageSize:
            patch.databaseQueryPageSize !== undefined
              ? clampDatabaseQueryPageSize(patch.databaseQueryPageSize)
              : state.databaseQueryPageSize,
          databaseTableDetailPosition:
            patch.databaseTableDetailPosition !== undefined
              ? normalizeDatabaseTableDetailPosition(patch.databaseTableDetailPosition)
              : state.databaseTableDetailPosition,
          databaseSchemaTreeShowTableChildren:
            patch.databaseSchemaTreeShowTableChildren !== undefined
              ? Boolean(patch.databaseSchemaTreeShowTableChildren)
              : state.databaseSchemaTreeShowTableChildren,
          databaseTableGridFontSize:
            nextTableGridFontSize !== undefined
              ? nextTableGridFontSize
              : state.databaseTableGridFontSize,
          sqlEditorFontFamily:
            patch.sqlEditorFontFamily !== undefined
              ? patch.sqlEditorFontFamily.trim() || DEFAULT_SQL_EDITOR_FONT_FAMILY
              : state.sqlEditorFontFamily,
          sqlEditorFontSize:
            patch.sqlEditorFontSize !== undefined
              ? clampSqlEditorFontSize(patch.sqlEditorFontSize)
              : state.sqlEditorFontSize,
          sqlEditorLineHeight:
            patch.sqlEditorLineHeight !== undefined
              ? clampSqlEditorLineHeight(patch.sqlEditorLineHeight)
              : state.sqlEditorLineHeight,
          sqlKeywordCase:
            patch.sqlKeywordCase !== undefined
              ? normalizeSqlKeywordCase(patch.sqlKeywordCase)
              : state.sqlKeywordCase,
          formatSqlOnSave:
            patch.formatSqlOnSave !== undefined ? patch.formatSqlOnSave : state.formatSqlOnSave,
          sqlResultPanelDefaultOpen:
            patch.sqlResultPanelDefaultOpen !== undefined
              ? patch.sqlResultPanelDefaultOpen
              : state.sqlResultPanelDefaultOpen,
        }));
        if (nextTableGridFontSize !== undefined) {
          applyDocumentDatabaseTableGridFontSize(nextTableGridFontSize);
        }
        if (typographyChanged) {
          restoreDockWindowChromeAfterLayout("database");
        }
      },
      setFileSettings: (patch) =>
        set((state) => ({
          filePreviewThresholdBytes:
            patch.filePreviewThresholdBytes !== undefined
              ? clampFilePreviewThresholdBytes(patch.filePreviewThresholdBytes)
              : state.filePreviewThresholdBytes,
          fileIndexStorageDir:
            patch.fileIndexStorageDir !== undefined
              ? patch.fileIndexStorageDir.trim()
              : state.fileIndexStorageDir,
          fileRemoteDirectPolicy:
            patch.fileRemoteDirectPolicy !== undefined
              ? patch.fileRemoteDirectPolicy
              : state.fileRemoteDirectPolicy,
          fileTransferConcurrency:
            patch.fileTransferConcurrency !== undefined
              ? clampFileTransferConcurrency(patch.fileTransferConcurrency)
              : state.fileTransferConcurrency,
          fileTransferRateLimitBps:
            patch.fileTransferRateLimitBps !== undefined
              ? clampFileTransferRateLimitBps(patch.fileTransferRateLimitBps)
              : state.fileTransferRateLimitBps,
        })),
      setProtocolLabSettings: (patch) =>
        set((state) => ({
          protocolLabTabs: patch.protocolLabTabs
            ? normalizeControllableProtocolStatus({
                ...state.protocolLabTabs,
                ...patch.protocolLabTabs,
              })
            : state.protocolLabTabs,
        })),
      setOsPresenceEnabled: (osPresenceEnabled) => set({ osPresenceEnabled }),
    }),
    {
      name: "omnipanel-settings",
      version: 4,
      migrate: (persistedState, version) => {
        const state = { ...(persistedState as Record<string, unknown>) };
        const migrated = migrateLegacyEmbeddingSettings(state);
        if (migrated) {
          Object.assign(state, migrated);
        }
        if (state.knowledgeEmbeddingModelMode === "custom") {
          state.knowledgeEmbeddingModelMode = "ollama";
        }
        delete state.knowledgeEmbeddingCustomModel;
        if (!state.knowledgeEmbeddingOllamaModel) {
          state.knowledgeEmbeddingOllamaModel = { ...DEFAULT_KNOWLEDGE_EMBEDDING_OLLAMA_MODEL };
        }
        // 旧默认 480 偏宽，迁移到新默认以收窄右侧 AI Dock
        if (version < 2 && state.aiDockWidth === 480) {
          state.aiDockWidth = AI_DOCK_WIDTH_DEFAULT;
        }
        // v2 → v3：外观配置扩展（细粒度密度 / 字体 / 材质 / 侧栏 / 动效）
        if (version < 3) {
          const legacyDensity = state.uiDensity;
          const preset =
            legacyDensity === "compact" || legacyDensity === "comfortable"
              ? DENSITY_PRESETS[legacyDensity]
              : DENSITY_PRESETS.standard;
          state.uiDensity =
            legacyDensity === "compact" ||
            legacyDensity === "comfortable" ||
            legacyDensity === "custom"
              ? legacyDensity
              : "standard";
          if (state.densityScale === undefined) state.densityScale = preset.scale;
          if (state.densityRegions === undefined) {
            state.densityRegions = { ...(legacyDensity === "custom" ? DEFAULT_DENSITY_REGIONS : preset.regions) };
          }
          if (state.sidebarPosition === undefined) state.sidebarPosition = "left";
          if (state.uiFontFamily === undefined) state.uiFontFamily = "";
          if (state.uiFontSize === undefined) state.uiFontSize = 13;
          if (state.monoFontFamily === undefined) state.monoFontFamily = "";
          if (state.readingFontFamily === undefined) state.readingFontFamily = "";
          if (state.dataGridFontFamily === undefined) state.dataGridFontFamily = "";
          if (state.customAccentHex === undefined) state.customAccentHex = "#007aff";
          if (state.terminalFontMode === undefined) state.terminalFontMode = "custom";
          if (state.codeFontMode === undefined) state.codeFontMode = "custom";
          if (state.windowMaterial === undefined) state.windowMaterial = "none";
          if (state.windowMaterialOpacity === undefined) state.windowMaterialOpacity = 80;
          if (state.windowMaterialLayerFloors === undefined) state.windowMaterialLayerFloors = {};
          if (state.motionLevel === undefined) {
            state.motionLevel = state.reduceMotion === true ? "reduced" : "full";
          }
          delete state.reduceMotion;
        }
        state.densityScale = clampDensityScale(state.densityScale ?? 1);
        state.densityRegions = normalizeDensityRegions(
          state.densityRegions ?? DEFAULT_DENSITY_REGIONS,
        );
        state.windowMaterialLayerFloors = sanitizeWindowMaterialLayerFloors(
          state.windowMaterialLayerFloors,
        );
        const resolvedDensity: UiDensity = isUiDensity(state.uiDensity)
          ? state.uiDensity
          : "standard";
        state.uiDensity = resolvedDensity;
        if (resolvedDensity !== "custom") {
          // 预设名与系数保持一致，避免历史脏数据
          const preset = DENSITY_PRESETS[resolvedDensity];
          if (version < 3) {
            state.densityScale = preset.scale;
            state.densityRegions = { ...preset.regions };
          }
        }
        return state;
      },
      // resolved 为派生态（依赖系统主题），不持久化
      partialize: (state) => ({
        locale: state.locale,
        uiDensity: state.uiDensity,
        densityScale: state.densityScale,
        densityRegions: state.densityRegions,
        sidebarPosition: state.sidebarPosition,
        uiScale: state.uiScale,
        theme: state.theme,
        themePackId: state.themePackId,
        accentColor: state.accentColor,
        customAccentHex: state.customAccentHex,
        uiFontFamily: state.uiFontFamily,
        uiFontSize: state.uiFontSize,
        monoFontFamily: state.monoFontFamily,
        readingFontFamily: state.readingFontFamily,
        dataGridFontFamily: state.dataGridFontFamily,
        terminalFontMode: state.terminalFontMode,
        codeFontMode: state.codeFontMode,
        windowMaterial: state.windowMaterial,
        windowMaterialOpacity: state.windowMaterialOpacity,
        windowMaterialLayerFloors: state.windowMaterialLayerFloors,
        motionLevel: state.motionLevel,
        proxy: state.proxy,
        aiDisplayMode: state.aiDisplayMode,
        aiDataSharing: state.aiDataSharing,
        aiDockWidth: state.aiDockWidth,
        detailPanelMode: state.detailPanelMode,
        terminalFontFamily: state.terminalFontFamily,
        terminalFontSize: state.terminalFontSize,
        terminalLineHeight: state.terminalLineHeight,
        terminalCursorStyle: state.terminalCursorStyle,
        terminalCursorBlink: state.terminalCursorBlink,
        terminalScrollback: state.terminalScrollback,
        terminalGpuAccel: state.terminalGpuAccel,
        terminalCopyOnSelect: state.terminalCopyOnSelect,
        terminalHistoryPersist: state.terminalHistoryPersist,
        terminalHistoryMaxBlocks: state.terminalHistoryMaxBlocks,
        terminalAutoLsAfterCd: state.terminalAutoLsAfterCd,
        terminalAutoLsCommand: state.terminalAutoLsCommand,
        terminalTmuxMode: state.terminalTmuxMode,
        terminalDefaultInputMode: state.terminalDefaultInputMode,
        terminalPassthroughAiEnter: state.terminalPassthroughAiEnter,
        terminalShellAgentAutocontinue: state.terminalShellAgentAutocontinue,
        knowledgeChunkSize: state.knowledgeChunkSize,
        knowledgeChunkOverlap: state.knowledgeChunkOverlap,
        knowledgeTopN: state.knowledgeTopN,
        knowledgeEmbeddingModelMode: state.knowledgeEmbeddingModelMode,
        knowledgeEmbeddingModelSelectionId: state.knowledgeEmbeddingModelSelectionId,
        knowledgeEmbeddingOllamaModel: state.knowledgeEmbeddingOllamaModel,
        aiScenarioAssistantModelSelectionId: state.aiScenarioAssistantModelSelectionId,
        aiScenarioTerminalModelSelectionId: state.aiScenarioTerminalModelSelectionId,
        aiRecentModelSelectionIds: state.aiRecentModelSelectionIds,
        aiGatewayEnabled: state.aiGatewayEnabled,
        aiGatewayPort: state.aiGatewayPort,
        aiGatewayApiKey: state.aiGatewayApiKey,
        aiGatewayBindLan: state.aiGatewayBindLan,
        mcpExternalRequireApproval: state.mcpExternalRequireApproval,
        terminalApprovalMode: state.terminalApprovalMode,
        terminalCommandWhitelist: state.terminalCommandWhitelist,
        databaseQueryPageSize: state.databaseQueryPageSize,
        databaseTableDetailPosition: state.databaseTableDetailPosition,
        databaseSchemaTreeShowTableChildren: state.databaseSchemaTreeShowTableChildren,
        databaseTableGridFontSize: state.databaseTableGridFontSize,
        sqlEditorFontFamily: state.sqlEditorFontFamily,
        sqlEditorFontSize: state.sqlEditorFontSize,
        sqlEditorLineHeight: state.sqlEditorLineHeight,
        sqlKeywordCase: state.sqlKeywordCase,
        formatSqlOnSave: state.formatSqlOnSave,
        sqlResultPanelDefaultOpen: state.sqlResultPanelDefaultOpen,
        filePreviewThresholdBytes: state.filePreviewThresholdBytes,
        fileIndexStorageDir: state.fileIndexStorageDir,
        fileRemoteDirectPolicy: state.fileRemoteDirectPolicy,
        fileTransferConcurrency: state.fileTransferConcurrency,
        fileTransferRateLimitBps: state.fileTransferRateLimitBps,
        protocolLabTabs: state.protocolLabTabs,
        osPresenceEnabled: state.osPresenceEnabled,
        closeBehavior: state.closeBehavior,
      }),
      onRehydrateStorage: () => (state) => {
        applyDocumentLocale(state?.locale ?? "zh-CN");
        applyDocumentUiScale(state?.uiScale ?? UI_SCALE.default);
        const tableGridFontSize = clampDatabaseTableGridFontSize(
          state?.databaseTableGridFontSize ?? DEFAULT_DATABASE_TABLE_GRID_FONT_SIZE,
        );
        applyDocumentDatabaseTableGridFontSize(tableGridFontSize);
        const theme: Theme =
          state?.theme === "light" || state?.theme === "dark" || state?.theme === "system"
            ? state.theme
            : "system";
        const resolved = resolveTheme(theme);
        useSettingsStore.setState({
          theme,
          resolved,
          accentColor:
            state?.accentColor && isAccentColor(state.accentColor) ? state.accentColor : "blue",
          customAccentHex: normalizeHexColor(state?.customAccentHex) ?? "#007aff",
          uiDensity: isUiDensity(state?.uiDensity) ? state.uiDensity : "standard",
          densityScale: clampDensityScale(state?.densityScale ?? 1),
          densityRegions: normalizeDensityRegions(state?.densityRegions ?? DEFAULT_DENSITY_REGIONS),
          sidebarPosition: isSidebarPosition(state?.sidebarPosition) ? state.sidebarPosition : "left",
          uiFontFamily: state?.uiFontFamily ?? "",
          uiFontSize: clampUiFontSize(state?.uiFontSize ?? 13),
          monoFontFamily: state?.monoFontFamily ?? "",
          readingFontFamily: state?.readingFontFamily ?? "",
          dataGridFontFamily: state?.dataGridFontFamily ?? "",
          terminalFontMode: state?.terminalFontMode === "mono" ? "mono" : "custom",
          codeFontMode: state?.codeFontMode === "mono" ? "mono" : "custom",
          windowMaterial: isWindowMaterial(state?.windowMaterial) ? state.windowMaterial : "none",
          windowMaterialOpacity: clampWindowMaterialOpacity(state?.windowMaterialOpacity ?? 80),
          windowMaterialLayerFloors: sanitizeWindowMaterialLayerFloors(
            state?.windowMaterialLayerFloors,
          ),
          motionLevel: isMotionLevel(state?.motionLevel) ? state.motionLevel : "full",
          databaseQueryPageSize:
            state?.databaseQueryPageSize ?? DEFAULT_DATABASE_QUERY_PAGE_SIZE,
          databaseTableDetailPosition: normalizeDatabaseTableDetailPosition(
            state?.databaseTableDetailPosition,
          ),
          databaseSchemaTreeShowTableChildren:
            state?.databaseSchemaTreeShowTableChildren ?? false,
          databaseTableGridFontSize: tableGridFontSize,
          sqlKeywordCase:
            normalizeSqlKeywordCase(state?.sqlKeywordCase),
          formatSqlOnSave: state?.formatSqlOnSave ?? true,
          sqlResultPanelDefaultOpen: state?.sqlResultPanelDefaultOpen !== false,
          filePreviewThresholdBytes:
            state?.filePreviewThresholdBytes ?? DEFAULT_FILE_PREVIEW_THRESHOLD_BYTES,
          fileIndexStorageDir: state?.fileIndexStorageDir ?? "",
          fileRemoteDirectPolicy:
            state?.fileRemoteDirectPolicy === "always" || state?.fileRemoteDirectPolicy === "never"
              ? state.fileRemoteDirectPolicy
              : "ask",
          fileTransferConcurrency: clampFileTransferConcurrency(
            state?.fileTransferConcurrency ?? DEFAULT_FILE_TRANSFER_CONCURRENCY,
          ),
          fileTransferRateLimitBps: clampFileTransferRateLimitBps(
            state?.fileTransferRateLimitBps ?? DEFAULT_FILE_TRANSFER_RATE_LIMIT_BPS,
          ),
          protocolLabTabs: normalizeControllableProtocolStatus(state?.protocolLabTabs),
          osPresenceEnabled: state?.osPresenceEnabled !== false,
          closeBehavior: normalizeCloseBehavior(state?.closeBehavior),
          aiDataSharing: normalizeAiDataSharing(state?.aiDataSharing),
          terminalTmuxMode: normalizeTerminalTmuxMode(state?.terminalTmuxMode),
          terminalDefaultInputMode: normalizeTerminalDefaultInputMode(
            state?.terminalDefaultInputMode,
          ),
          aiRecentModelSelectionIds: normalizeRecentModelIds(
            state?.aiRecentModelSelectionIds,
          ),
        });
        applyCurrentAppearance();
      },
    }
  )
);

applyDocumentLocale(useSettingsStore.getState().locale);
applyDocumentUiScale(useSettingsStore.getState().uiScale);
applyDocumentDatabaseTableGridFontSize(useSettingsStore.getState().databaseTableGridFontSize);
applyCurrentAppearance();

/** 主题插件卸下后，把设置里的强调色写回 :root。 */
export function reapplyDocumentAccentColor(): void {
  const state = useSettingsStore.getState();
  applyDocumentAccentColor(state.accentColor, state.customAccentHex);
}

/** 应用启动时调用：应用当前语言、主题、字体、密度等外观配置，并监听系统主题变化。 */
export function initSettings() {
  const state = useSettingsStore.getState();
  applyDocumentLocale(state.locale);
  applyDocumentUiScale(state.uiScale);
  applyDocumentDatabaseTableGridFontSize(state.databaseTableGridFontSize);
  const resolved = resolveTheme(state.theme);
  useSettingsStore.setState({ resolved });
  applyCurrentAppearance();

  // 同步持久化的 tmux 模式偏好到后端（后端为内存态，需每次启动同步）
  void import("../ipc/bindings").then(({ commands }) => {
    commands.setTerminalTmuxMode(state.terminalTmuxMode).catch(() => {
      // 非 Tauri 环境或后端未就绪时静默忽略
    });
    commands.presenceSetOsEnabled(state.osPresenceEnabled !== false).catch(() => {});
  });

  // 窗口材质运行时（能力探测 + 应用/降级）；动态导入避免循环依赖
  void import("../lib/appearanceRuntime").then(({ initAppearanceRuntime }) => {
    initAppearanceRuntime();
  });

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (useSettingsStore.getState().theme === "system") {
      useSettingsStore.setState({ resolved: resolveTheme("system") });
      applyCurrentAppearance();
    }
  });
}

export const LOCALE_OPTIONS: { value: Locale; labelKey: "settings.language.zhCN" | "settings.language.enUS" }[] = [
  { value: "zh-CN", labelKey: "settings.language.zhCN" },
  { value: "en-US", labelKey: "settings.language.enUS" },
];
