/** 强调色预设与自定义颜色派生（纯函数，可单测）。 */

export type AccentPreset = "blue" | "green" | "orange" | "red" | "purple" | "teal" | "pink" | "amber";
export type AccentColor = AccentPreset | "custom";

export interface AccentPalette {
  id: AccentColor;
  /** UI 中显示的色块 */
  swatch: string;
  accent: string;
  accentHover: string;
  accentActive: string;
  accentSoft: string;
}

export function isHexColor(value: unknown): value is string {
  return typeof value === "string" && /^#?([0-9a-fA-F]{6}|[0-9a-fA-F]{3})$/.test(value.trim());
}

/** 规范为小写 #rrggbb；非法值返回 null。 */
export function normalizeHexColor(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const raw = value.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(raw)) {
    return `#${raw
      .split("")
      .map((c) => c + c)
      .join("")
      .toLowerCase()}`;
  }
  if (/^[0-9a-fA-F]{6}$/.test(raw)) {
    return `#${raw.toLowerCase()}`;
  }
  return null;
}

function hexToRgb(hex: string): { r: number; g: number; b: number } {
  const normalized = normalizeHexColor(hex) ?? "#007aff";
  const raw = normalized.slice(1);
  return {
    r: parseInt(raw.slice(0, 2), 16),
    g: parseInt(raw.slice(2, 4), 16),
    b: parseInt(raw.slice(4, 6), 16),
  };
}

function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

function rgbToHsl(r: number, g: number, b: number): { h: number; s: number; l: number } {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return { h: 0, s: 0, l };
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return { h: h / 6, s, l };
}

function hslToRgb(h: number, s: number, l: number): { r: number; g: number; b: number } {
  if (s === 0) {
    const v = l * 255;
    return { r: v, g: v, b: v };
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const hue = (t: number) => {
    let tt = t;
    if (tt < 0) tt += 1;
    if (tt > 1) tt -= 1;
    if (tt < 1 / 6) return p + (q - p) * 6 * tt;
    if (tt < 1 / 2) return q;
    if (tt < 2 / 3) return p + (q - p) * (2 / 3 - tt) * 6;
    return p;
  };
  return {
    r: hue(h + 1 / 3) * 255,
    g: hue(h) * 255,
    b: hue(h - 1 / 3) * 255,
  };
}

/** 将亮度乘以系数后转回 hex（hover 压暗 / active 更暗）。 */
export function shiftHexLightness(hex: string, factor: number): string {
  const { r, g, b } = hexToRgb(hex);
  const { h, s, l } = rgbToHsl(r, g, b);
  const nextL = Math.max(0, Math.min(1, l * factor));
  const rgb = hslToRgb(h, s, nextL);
  return rgbToHex(rgb.r, rgb.g, rgb.b);
}

export function hexToRgba(hex: string, alpha: number): string {
  const { r, g, b } = hexToRgb(hex);
  return `rgba(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)}, ${alpha})`;
}

/** 由单个十六进制主色派生完整调色板（用于自定义强调色与新增预设）。 */
export function buildAccentPaletteFromHex(hex: string, id: AccentColor = "custom"): AccentPalette {
  const normalized = normalizeHexColor(hex) ?? "#007aff";
  return {
    id,
    swatch: normalized,
    accent: normalized,
    accentHover: shiftHexLightness(normalized, 0.84),
    accentActive: shiftHexLightness(normalized, 0.68),
    accentSoft: hexToRgba(normalized, 0.12),
  };
}

export const ACCENT_PRESETS: Record<AccentPreset, AccentPalette> = {
  blue: {
    id: "blue",
    swatch: "#007aff",
    accent: "#007aff",
    accentHover: "#0056b3",
    accentActive: "#004085",
    accentSoft: "rgba(0, 122, 255, 0.12)",
  },
  green: {
    id: "green",
    swatch: "#30d158",
    accent: "#30d158",
    accentHover: "#27ae44",
    accentActive: "#1f8a36",
    accentSoft: "rgba(48, 209, 88, 0.12)",
  },
  orange: {
    id: "orange",
    swatch: "#ff9f0a",
    accent: "#ff9f0a",
    accentHover: "#e08a00",
    accentActive: "#b37000",
    accentSoft: "rgba(255, 159, 10, 0.12)",
  },
  red: {
    id: "red",
    swatch: "#ff3b30",
    accent: "#ff3b30",
    accentHover: "#e02e23",
    accentActive: "#b3241c",
    accentSoft: "rgba(255, 59, 48, 0.12)",
  },
  purple: {
    id: "purple",
    swatch: "#bf5af2",
    accent: "#bf5af2",
    accentHover: "#a13ed4",
    accentActive: "#8030a8",
    accentSoft: "rgba(191, 90, 242, 0.12)",
  },
  teal: {
    id: "teal",
    swatch: "#30b0c7",
    accent: "#30b0c7",
    accentHover: "#2893a6",
    accentActive: "#217685",
    accentSoft: "rgba(48, 176, 199, 0.12)",
  },
  pink: {
    id: "pink",
    swatch: "#ff375f",
    accent: "#ff375f",
    accentHover: "#e02b4f",
    accentActive: "#b3223f",
    accentSoft: "rgba(255, 55, 95, 0.12)",
  },
  amber: {
    id: "amber",
    swatch: "#ffcc00",
    accent: "#ffcc00",
    accentHover: "#d9ae00",
    accentActive: "#b38f00",
    accentSoft: "rgba(255, 204, 0, 0.14)",
  },
};

export const ACCENT_ORDER: AccentPreset[] = [
  "blue",
  "green",
  "orange",
  "red",
  "purple",
  "teal",
  "pink",
  "amber",
];

export function isAccentColor(value: unknown): value is AccentColor {
  return (
    value === "custom" ||
    (typeof value === "string" && Object.prototype.hasOwnProperty.call(ACCENT_PRESETS, value))
  );
}

export function resolveAccentPalette(color: AccentColor, customHex?: string): AccentPalette {
  if (color === "custom") {
    return buildAccentPaletteFromHex(customHex ?? "#007aff", "custom");
  }
  return ACCENT_PRESETS[color] ?? ACCENT_PRESETS.blue;
}