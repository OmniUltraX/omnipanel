/** 窗口材质 / 侧栏位置 / 动效强度等外观枚举与校验。 */

export type WindowMaterial = "none" | "mica" | "mica-alt" | "acrylic" | "blur";
export const WINDOW_MATERIALS: readonly WindowMaterial[] = [
  "none",
  "mica",
  "mica-alt",
  "acrylic",
  "blur",
];

export const WINDOW_MATERIAL_OPACITY = {
  min: 50,
  max: 100,
  step: 1,
  default: 80,
} as const;

export function isWindowMaterial(value: unknown): value is WindowMaterial {
  return typeof value === "string" && (WINDOW_MATERIALS as readonly string[]).includes(value);
}

export function clampWindowMaterialOpacity(value: unknown): number {
  const n =
    typeof value === "number" && Number.isFinite(value) ? Math.round(value) : WINDOW_MATERIAL_OPACITY.default;
  return Math.min(WINDOW_MATERIAL_OPACITY.max, Math.max(WINDOW_MATERIAL_OPACITY.min, n));
}

export const ACTIVE_WINDOW_MATERIALS = ["mica", "mica-alt", "acrylic", "blur"] as const;
export type ActiveWindowMaterial = (typeof ACTIVE_WINDOW_MATERIALS)[number];

export const WINDOW_MATERIAL_LAYER_KEYS = ["chrome", "bg", "surface", "content", "overlay"] as const;
export type WindowMaterialLayerKey = (typeof WINDOW_MATERIAL_LAYER_KEYS)[number];

/** 各功能区的「通透底线」：全局不透明度滑到 50% 时，该层各自的最低不透明度（%）。 */
export type WindowMaterialLayerFloors = Record<WindowMaterialLayerKey, number>;

/** 按材质保存的用户自定义底线；缺省材质沿用内置默认值。 */
export type WindowMaterialLayerFloorsOverride = Partial<
  Record<ActiveWindowMaterial, Partial<WindowMaterialLayerFloors>>
>;

export const WINDOW_MATERIAL_LAYER_FLOOR_RANGES: Record<
  WindowMaterialLayerKey,
  { min: number; max: number; step: number }
> = {
  chrome: { min: 0, max: 60, step: 1 },
  bg: { min: 50, max: 95, step: 1 },
  surface: { min: 60, max: 98, step: 1 },
  content: { min: 70, max: 100, step: 1 },
  overlay: { min: 70, max: 100, step: 1 },
};

export const WINDOW_MATERIAL_LAYER_FLOORS: Record<ActiveWindowMaterial, WindowMaterialLayerFloors> = {
  acrylic: { chrome: 16, bg: 82, surface: 91, content: 97, overlay: 95 },
  mica: { chrome: 32, bg: 85, surface: 92, content: 97, overlay: 95 },
  "mica-alt": { chrome: 38, bg: 87, surface: 94, content: 98, overlay: 96 },
  blur: { chrome: 26, bg: 83, surface: 92, content: 97, overlay: 95 },
};

export function isActiveWindowMaterial(value: unknown): value is ActiveWindowMaterial {
  return typeof value === "string" && (ACTIVE_WINDOW_MATERIALS as readonly string[]).includes(value);
}

export function isWindowMaterialLayerKey(value: unknown): value is WindowMaterialLayerKey {
  return typeof value === "string" && (WINDOW_MATERIAL_LAYER_KEYS as readonly string[]).includes(value);
}

export function clampWindowMaterialLayerFloor(layer: WindowMaterialLayerKey, value: unknown): number {
  const range = WINDOW_MATERIAL_LAYER_FLOOR_RANGES[layer];
  const fallback = WINDOW_MATERIAL_LAYER_FLOORS.acrylic[layer];
  const n =
    typeof value === "number" && Number.isFinite(value)
      ? Math.round(value)
      : typeof value === "string" && value.trim() !== "" && Number.isFinite(Number(value))
        ? Math.round(Number(value))
        : fallback;
  return Math.min(range.max, Math.max(range.min, n));
}

/** 合并材质默认值与用户覆盖，返回完整且已夹紧的五层底线。 */
export function resolveWindowMaterialLayerFloors(
  material: ActiveWindowMaterial,
  override?: Partial<WindowMaterialLayerFloors> | null,
): WindowMaterialLayerFloors {
  const base = WINDOW_MATERIAL_LAYER_FLOORS[material];
  const result = { ...base };
  if (!override || typeof override !== "object") return result;
  for (const layer of WINDOW_MATERIAL_LAYER_KEYS) {
    if (override[layer] !== undefined) {
      result[layer] = clampWindowMaterialLayerFloor(layer, override[layer]);
    }
  }
  return result;
}

/** 清洗持久化/跨窗同步的底线覆盖对象，丢弃未知材质与非法字段。 */
export function sanitizeWindowMaterialLayerFloors(value: unknown): WindowMaterialLayerFloorsOverride {
  if (!value || typeof value !== "object") return {};
  const source = value as Record<string, unknown>;
  const result: WindowMaterialLayerFloorsOverride = {};
  for (const material of ACTIVE_WINDOW_MATERIALS) {
    const entry = source[material];
    if (!entry || typeof entry !== "object") continue;
    const raw = entry as Record<string, unknown>;
    const partial: Partial<WindowMaterialLayerFloors> = {};
    let hasAny = false;
    for (const layer of WINDOW_MATERIAL_LAYER_KEYS) {
      if (raw[layer] === undefined) continue;
      const rawValue = raw[layer];
      const numeric =
        typeof rawValue === "number"
          ? rawValue
          : typeof rawValue === "string" && rawValue.trim() !== ""
            ? Number(rawValue)
            : Number.NaN;
      if (!Number.isFinite(numeric)) continue;
      partial[layer] = clampWindowMaterialLayerFloor(layer, numeric);
      hasAny = true;
    }
    if (hasAny) result[material] = partial;
  }
  return result;
}

export function isWindowMaterialLayerFloorsOverride(
  value: unknown,
): value is WindowMaterialLayerFloorsOverride {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const source = value as Record<string, unknown>;
  for (const [material, entry] of Object.entries(source)) {
    if (!isActiveWindowMaterial(material)) return false;
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) return false;
    for (const [layer, raw] of Object.entries(entry as Record<string, unknown>)) {
      if (!isWindowMaterialLayerKey(layer)) return false;
      if (typeof raw !== "number" || !Number.isFinite(raw)) return false;
    }
  }
  return true;
}

export interface MaterialLayerAlphas {
  chrome: number;
  bg: number;
  deeper: number;
  surface: number;
  surfaceHover: number;
  surfaceActive: number;
  content: number;
  overlay: number;
}

/**
 * 材质分层不透明度（50% 通透 → 100% 实色）。
 *
 * - 外围 chrome（顶栏 / 功能栏 / 状态栏）下限最低，中等不透明度时仍保持通透；
 *   滑到 100% 时与内容一起回到实色。
 * - 内容区（bg / surface / content / overlay）下限更高，始终比外围实；
 *   每层在 50% 时的最低值（floor）可由用户在外观设置中分别调节。
 * - 文字颜色本身使用实色变量，不参与透明，保证任何底线设置下都清晰。
 * - deeper 用于菜单、弹层、吸顶行等叠在内容之上的实体表面，不低于浮层与内容层，
 *   避免透出下层文字形成重影。
 */
export function computeMaterialLayerAlphas(
  material: WindowMaterial,
  opacity: number,
  floorOverride?: Partial<WindowMaterialLayerFloors> | null,
): MaterialLayerAlphas | null {
  if (!isActiveWindowMaterial(material)) return null;
  const floors = resolveWindowMaterialLayerFloors(material, floorOverride);
  const k = (clampWindowMaterialOpacity(opacity) - WINDOW_MATERIAL_OPACITY.min) /
    (WINDOW_MATERIAL_OPACITY.max - WINDOW_MATERIAL_OPACITY.min);
  // 0→0、1→1 的凹曲线：k*(0.5+0.5k)，在中段压低不透明度、末段快速收拢到实色
  const eased = k * (0.5 + 0.5 * k);
  const mix = (floor: number) => floor + (100 - floor) * eased;
  const surface = mix(floors.surface);
  const content = mix(floors.content);
  const overlay = mix(floors.overlay);
  return {
    chrome: mix(floors.chrome),
    bg: mix(floors.bg),
    deeper: Math.min(100, Math.max(overlay + 1, content + 1)),
    surface,
    surfaceHover: Math.min(100, surface + 6),
    surfaceActive: Math.min(100, surface + 12),
    content,
    overlay,
  };
}

export type SidebarPosition = "left" | "right";
export const SIDEBAR_POSITIONS: readonly SidebarPosition[] = ["left", "right"];

export function isSidebarPosition(value: unknown): value is SidebarPosition {
  return value === "left" || value === "right";
}

export type MotionLevel = "full" | "reduced" | "off";
export const MOTION_LEVELS: readonly MotionLevel[] = ["full", "reduced", "off"];

export function isMotionLevel(value: unknown): value is MotionLevel {
  return value === "full" || value === "reduced" || value === "off";
}

/** 窗口材质后端返回的能力描述（与 src-tauri/src/commands/appearance.rs 对齐）。 */
export interface WindowMaterialCapabilities {
  os: string;
  build: number | null;
  supported: string[];
  notes: string | null;
}

export interface AppliedWindowMaterial {
  applied: string;
  fallbackReason: string | null;
}