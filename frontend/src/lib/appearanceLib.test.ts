import { describe, expect, it } from "vitest";
import {
  DENSITY_PRESETS,
  clampDensityRegion,
  clampDensityScale,
  computeDensityFactors,
  densityFactorCssVars,
  densityPixelCssVars,
  densityPixels,
  formatDensityPercent,
  isUiDensity,
  matchDensityPreset,
  normalizeDensityRegions,
} from "./densityTokens";
import {
  ACCENT_ORDER,
  ACCENT_PRESETS,
  buildAccentPaletteFromHex,
  hexToRgba,
  isAccentColor,
  normalizeHexColor,
  resolveAccentPalette,
  shiftHexLightness,
} from "./accentPalette";
import {
  DATA_GRID_FALLBACK,
  MONO_FONT_FALLBACK,
  UI_FONT_FALLBACK,
  buildFontStack,
  clampUiFontSize,
  quoteFontFamily,
  resolveCodeFontStack,
  resolveDataGridFontStack,
  resolveMonoFontStack,
  resolveReadingFontStack,
  resolveTerminalFontStack,
  resolveUiFontStack,
} from "./appearanceFonts";
import {
  WINDOW_MATERIALS,
  WINDOW_MATERIAL_LAYER_FLOORS,
  clampWindowMaterialLayerFloor,
  clampWindowMaterialOpacity,
  computeMaterialLayerAlphas,
  isMotionLevel,
  isSidebarPosition,
  isWindowMaterial,
  isWindowMaterialLayerFloorsOverride,
  resolveWindowMaterialLayerFloors,
  sanitizeWindowMaterialLayerFloors,
} from "./windowMaterial";
import {
  applyAccentVars,
  applyDensityVars,
  applyFontVars,
  applyMaterialVars,
  type AppearanceApplyState,
} from "./appearanceApply";
import { isAppearanceSnapshot, isOwnAppearanceEcho } from "./appearanceSync";

describe("densityTokens", () => {
  it("主系数按 0.02 步长吸附并限制在 80–120%", () => {
    expect(clampDensityScale(0.5)).toBe(0.8);
    expect(clampDensityScale(9)).toBe(1.2);
    expect(clampDensityScale(0.913)).toBe(0.92);
    expect(clampDensityScale("bad")).toBe(1);
    expect(clampDensityScale(Number.NaN)).toBe(1);
  });

  it("区域系数按 0.05 步长吸附并保留三位以内小数", () => {
    expect(clampDensityRegion(0.1)).toBe(0.85);
    expect(clampDensityRegion(2)).toBe(1.15);
    expect(clampDensityRegion(0.97)).toBe(0.95);
    expect(clampDensityRegion(null)).toBe(1);
  });

  it("缺失或非法的区域对象补全为默认值", () => {
    expect(normalizeDensityRegions(undefined)).toEqual({ nav: 1, control: 1, row: 1, panel: 1 });
    expect(normalizeDensityRegions({ nav: 0.9, row: 1.1 })).toEqual({
      nav: 0.9,
      control: 1,
      row: 1.1,
      panel: 1,
    });
  });

  it("数值命中预设时返回预设名，微调后变为 custom", () => {
    expect(matchDensityPreset(1, DENSITY_PRESETS.standard.regions)).toBe("standard");
    expect(matchDensityPreset(0.88, DENSITY_PRESETS.compact.regions)).toBe("compact");
    expect(matchDensityPreset(1.1, DENSITY_PRESETS.comfortable.regions)).toBe("comfortable");
    expect(matchDensityPreset(1.02, DENSITY_PRESETS.standard.regions)).toBe("custom");
    expect(isUiDensity("custom")).toBe(true);
    expect(isUiDensity("dense")).toBe(false);
  });

  it("最终因子 = 主系数 × 区域系数，并写入 CSS 变量", () => {
    const factors = computeDensityFactors(0.9, { nav: 0.95, control: 1, row: 1.05, panel: 0.9 });
    expect(factors).toEqual({ scale: 0.9, nav: 0.855, control: 0.9, row: 0.945, panel: 0.81 });
    expect(densityFactorCssVars(factors)).toEqual({
      "--density-scale": "0.9",
      "--density-nav": "0.855",
      "--density-control": "0.9",
      "--density-row": "0.945",
      "--density-panel": "0.81",
    });
  });

  it("标准预设的像素表与模板基准一致", () => {
    const px = densityPixels(1, DENSITY_PRESETS.standard.regions);
    expect(px.spacing[4]).toBe(16);
    expect(px.controlHMd).toBe(30);
    expect(px.topbarH).toBe(44);
    expect(px.sidebarItemSize).toBe(40);
    expect(px.sidebarW).toBe(56);
    expect(px.panelHeaderH).toBe(34);
    const compact = densityPixels(0.88, DENSITY_PRESETS.compact.regions);
    expect(compact.rowPy).toBeCloseTo(12 * (0.88 * 0.9), 2);
    expect(compact.sidebarW).toBeLessThan(px.sidebarW);
    expect(normalizeDensityRegions(DENSITY_PRESETS.compact.regions)).toEqual(
      DENSITY_PRESETS.compact.regions,
    );
    expect(
      matchDensityPreset(0.88, normalizeDensityRegions(DENSITY_PRESETS.compact.regions)),
    ).toBe("compact");
    expect(
      matchDensityPreset(1.1, normalizeDensityRegions(DENSITY_PRESETS.comfortable.regions)),
    ).toBe("comfortable");
    expect(densityPixelCssVars(px)["--topbar-h"]).toBe("44px");
    expect(densityPixelCssVars(px)["--sidebar-w"]).toBe("56px");
    expect(densityPixelCssVars(px)["--sp-4"]).toBe("16px");
    expect(formatDensityPercent(0.884)).toBe("88%");
  });
});

describe("accentPalette", () => {
  it("十六进制颜色归一化支持 3 位、6 位与大小写", () => {
    expect(normalizeHexColor("#ABC")).toBe("#aabbcc");
    expect(normalizeHexColor("007AFF")).toBe("#007aff");
    expect(normalizeHexColor("zzzzzz")).toBeNull();
    expect(normalizeHexColor(123)).toBeNull();
  });

  it("由主色派生 hover/active/soft", () => {
    const palette = buildAccentPaletteFromHex("#007aff");
    expect(palette.accent).toBe("#007aff");
    expect(palette.accentHover).not.toBe(palette.accent);
    expect(palette.accentActive).not.toBe(palette.accentHover);
    expect(palette.accentSoft).toBe("rgba(0, 122, 255, 0.12)");
    expect(hexToRgba("#ffffff", 0.5)).toBe("rgba(255, 255, 255, 0.5)");
    expect(shiftHexLightness("bad", 0.8)).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("预设解析、自定义色与非法 id 防护", () => {
    expect(ACCENT_ORDER).toHaveLength(8);
    expect(resolveAccentPalette("green").swatch).toBe(ACCENT_PRESETS.green.swatch);
    expect(resolveAccentPalette("custom", "#f00").accent).toBe("#ff0000");
    expect(resolveAccentPalette("custom", "xyz").accent).toBe("#007aff");
    expect(resolveAccentPalette("todo" as never).id).toBe("blue");
    expect(isAccentColor("blue")).toBe(true);
    expect(isAccentColor("custom")).toBe(true);
    expect(isAccentColor("toString")).toBe(false);
    expect(isAccentColor(42)).toBe(false);
  });
});

describe("appearanceFonts", () => {
  it("字体族名带引号并转义，空值回退默认栈", () => {
    expect(quoteFontFamily('Maple "Mono"')).toBe('"Maple \\"Mono\\""');
    expect(buildFontStack("", UI_FONT_FALLBACK)).toBe(UI_FONT_FALLBACK);
    expect(buildFontStack("  Inter  ", UI_FONT_FALLBACK)).toBe(`"Inter", ${UI_FONT_FALLBACK}`);
    expect(resolveUiFontStack({ uiFontFamily: "" })).toBe(UI_FONT_FALLBACK);
    expect(resolveMonoFontStack({ monoFontFamily: "JetBrains Mono" })).toBe(
      `"JetBrains Mono", ${MONO_FONT_FALLBACK}`,
    );
  });

  it("阅读与数据表格场景按需跟随标准字体或使用回退栈", () => {
    expect(resolveReadingFontStack({ readingFontFamily: "", uiFontFamily: "MiSans" })).toBe(
      `"MiSans", ${UI_FONT_FALLBACK}`,
    );
    expect(resolveReadingFontStack({ readingFontFamily: "Source Han Serif", uiFontFamily: "MiSans" })).toBe(
      `"Source Han Serif", ${UI_FONT_FALLBACK}`,
    );
    expect(resolveDataGridFontStack({ dataGridFontFamily: "", uiFontFamily: "MiSans" })).toBe(
      DATA_GRID_FALLBACK,
    );
    expect(resolveDataGridFontStack({ dataGridFontFamily: "Noto Sans", uiFontFamily: "" })).toBe(
      `"Noto Sans", ${UI_FONT_FALLBACK}`,
    );
  });

  it("终端与代码编辑器可跟随等宽或使用独立字体", () => {
    const base = {
      monoFontFamily: "IBM Plex Mono",
      terminalFontFamily: "Cascadia Code",
      terminalFontMode: "custom" as const,
      sqlEditorFontFamily: "Fira Code",
      codeFontMode: "custom" as const,
    };
    expect(resolveTerminalFontStack(base)).toBe(`"Cascadia Code", ${MONO_FONT_FALLBACK}`);
    expect(resolveTerminalFontStack({ ...base, terminalFontMode: "mono" })).toBe(
      `"IBM Plex Mono", ${MONO_FONT_FALLBACK}`,
    );
    expect(resolveCodeFontStack(base)).toBe(`"Fira Code", ${MONO_FONT_FALLBACK}`);
    expect(resolveCodeFontStack({ ...base, codeFontMode: "mono" })).toBe(
      `"IBM Plex Mono", ${MONO_FONT_FALLBACK}`,
    );
  });

  it("界面字号只接受 12–15 的整数档位", () => {
    expect(clampUiFontSize(14)).toBe(14);
    expect(clampUiFontSize(99)).toBe(13);
    expect(clampUiFontSize("14")).toBe(13);
    expect(clampUiFontSize(undefined)).toBe(13);
  });
});

describe("windowMaterial guards", () => {
  it("材质枚举、透明度与侧栏/动效枚举校验", () => {
    expect(WINDOW_MATERIALS).toEqual(["none", "mica", "mica-alt", "acrylic", "blur"]);
    expect(isWindowMaterial("mica-alt")).toBe(true);
    expect(isWindowMaterial("glass")).toBe(false);
    expect(clampWindowMaterialOpacity(10)).toBe(50);
    expect(clampWindowMaterialOpacity(200)).toBe(100);
    expect(clampWindowMaterialOpacity(72.6)).toBe(73);
    expect(clampWindowMaterialOpacity("80")).toBe(80);
    expect(isSidebarPosition("right")).toBe(true);
    expect(isSidebarPosition("top")).toBe(false);
    expect(isMotionLevel("reduced")).toBe(true);
    expect(isMotionLevel("none")).toBe(false);
  });
});

describe("appearanceApply DOM 写入", () => {
  const state: AppearanceApplyState = {
    theme: "dark",
    resolved: "dark",
    accentColor: "custom",
    customAccentHex: "#ff5500",
    uiDensity: "custom",
    densityScale: 0.9,
    densityRegions: { nav: 1, control: 1, row: 0.95, panel: 1 },
    sidebarPosition: "right",
    motionLevel: "reduced",
    uiFontFamily: "MiSans",
    uiFontSize: 14,
    monoFontFamily: "JetBrains Mono",
    readingFontFamily: "",
    dataGridFontFamily: "",
    windowMaterial: "acrylic",
    windowMaterialOpacity: 72,
  };

  it("强调色变量写入并设置 data-accent，主题包激活时仍由用户强调色接管", () => {
    const el = document.createElement("div");
    applyAccentVars(el, state);
    expect(el.getAttribute("data-accent")).toBe("custom");
    expect(el.style.getPropertyValue("--accent")).toBe("#ff5500");
    expect(el.style.getPropertyValue("--color-accent")).toBe("#ff5500");
    expect(el.style.getPropertyValue("--accent-soft")).toContain("rgba(255, 85, 0,");
    expect(el.style.getPropertyValue("--border-focus")).toBe("var(--accent)");

    const themed = document.createElement("div");
    themed.setAttribute("data-plugin-theme", "1");
    applyAccentVars(themed, state);
    expect(themed.style.getPropertyValue("--accent")).toBe("#ff5500");
    expect(themed.style.getPropertyValue("--color-accent")).toBe("#ff5500");
    expect(themed.getAttribute("data-accent")).toBe("custom");
  });

  it("材质角色透明度按缓动分层：外围 chrome 最低、内容区更实、菜单/吸顶接近实色，100% 回到全实色", () => {
    const floor50 = computeMaterialLayerAlphas("acrylic", 50)!;
    expect(floor50).toMatchObject({
      chrome: 16,
      bg: 82,
      surface: 91,
      content: 97,
      overlay: 95,
      deeper: 98,
      surfaceHover: 97,
      surfaceActive: 100,
    });

    const acrylic = computeMaterialLayerAlphas("acrylic", 81)!;
    expect(acrylic.chrome).toBeLessThan(acrylic.bg);
    expect(acrylic.bg).toBeLessThan(acrylic.surface);
    expect(acrylic.surface).toBeLessThan(acrylic.content);
    expect(acrylic.content).toBeLessThan(acrylic.deeper);
    expect(acrylic.deeper).toBeGreaterThanOrEqual(97);
    expect(acrylic.chrome).toBeCloseTo(58.18, 1);
    expect(acrylic.bg).toBeCloseTo(91.04, 1);
    expect(acrylic.content).toBeCloseTo(98.51, 1);
    expect(computeMaterialLayerAlphas("none", 81)).toBeNull();

    const solid = computeMaterialLayerAlphas("mica", 100)!;
    expect(solid).toEqual({
      chrome: 100,
      bg: 100,
      deeper: 100,
      surface: 100,
      surfaceHover: 100,
      surfaceActive: 100,
      content: 100,
      overlay: 100,
    });

    const el = document.createElement("div");
    applyMaterialVars(el, state);
    expect(el.style.getPropertyValue("--material-alpha")).toBe("72%");
    expect(el.style.getPropertyValue("--mat-chrome-a")).toMatch(/%$/);
    expect(el.style.getPropertyValue("--mat-deeper-a")).toMatch(/%$/);
    expect(el.style.getPropertyValue("--mat-content-a")).toMatch(/%$/);
  });

  it("各层通透底线可按材质覆盖、夹紧并写入 CSS 变量", () => {
    expect(clampWindowMaterialLayerFloor("chrome", 99)).toBe(60);
    expect(clampWindowMaterialLayerFloor("chrome", -5)).toBe(0);
    expect(clampWindowMaterialLayerFloor("bg", 120)).toBe(95);
    expect(clampWindowMaterialLayerFloor("content", "101")).toBe(100);

    const resolved = resolveWindowMaterialLayerFloors("acrylic", { bg: 90 });
    expect(resolved).toEqual({ ...WINDOW_MATERIAL_LAYER_FLOORS.acrylic, bg: 90 });
    expect(WINDOW_MATERIAL_LAYER_FLOORS.acrylic.bg).toBe(82);

    const sanitized = sanitizeWindowMaterialLayerFloors({
      acrylic: { bg: 90, chrome: 24, content: "bad" },
      mica: { surface: 999 },
      unknown: { bg: 90 },
    });
    expect(sanitized).toEqual({
      acrylic: { bg: 90, chrome: 24 },
      mica: { surface: 98 },
    });
    expect(isWindowMaterialLayerFloorsOverride(sanitized)).toBe(true);
    expect(isWindowMaterialLayerFloorsOverride({ acrylic: { bg: "90" } })).toBe(false);
    expect(isWindowMaterialLayerFloorsOverride({ unknown: {} })).toBe(false);

    const custom = computeMaterialLayerAlphas("acrylic", 50, {
      bg: 90,
      chrome: 24,
      content: 99,
    })!;
    expect(custom).toMatchObject({
      chrome: 24,
      bg: 90,
      surface: 91,
      content: 99,
      overlay: 95,
      deeper: 100,
    });

    const el = document.createElement("div");
    applyMaterialVars(el, {
      windowMaterial: "acrylic",
      windowMaterialOpacity: 50,
      windowMaterialLayerFloors: { acrylic: { bg: 90, chrome: 24, content: 99 } },
    });
    expect(el.style.getPropertyValue("--mat-bg-a")).toBe("90.00%");
    expect(el.style.getPropertyValue("--mat-chrome-a")).toBe("24.00%");
    expect(el.style.getPropertyValue("--mat-content-a")).toBe("99.00%");
    expect(el.style.getPropertyValue("--mat-overlay-a")).toBe("95.00%");
    expect(el.style.getPropertyValue("--mat-deeper-a")).toBe("100.00%");
  });

  it("字体变量与密度变量按状态计算并写入", () => {
    const el = document.createElement("div");
    applyFontVars(el, state);
    expect(el.style.getPropertyValue("--font-ui")).toBe(`"MiSans", ${UI_FONT_FALLBACK}`);
    expect(el.style.getPropertyValue("--font-mono-stack")).toBe(
      `"JetBrains Mono", ${MONO_FONT_FALLBACK}`,
    );
    expect(el.style.getPropertyValue("--font-reading")).toBe(`"MiSans", ${UI_FONT_FALLBACK}`);
    expect(el.style.getPropertyValue("--font-size")).toBe("14px");

    applyDensityVars(el, state);
    expect(el.getAttribute("data-density")).toBe("custom");
    expect(el.style.getPropertyValue("--density-scale")).toBe("0.9");
    expect(el.style.getPropertyValue("--density-row")).toBe("0.855");
    expect(el.style.getPropertyValue("--density-nav")).toBe("0.9");
  });
});

describe("appearanceSync 回声过滤", () => {
  const baseSnapshot = {
    theme: "light",
    accentColor: "blue",
    locale: "zh-CN",
    uiScale: 100,
    uiDensity: "custom",
    densityScale: 0.9,
    windowMaterialOpacity: 72,
  };

  it("识别并丢弃本窗口自己发出的快照回声，不误伤其他窗口", () => {
    expect(isOwnAppearanceEcho({ senderId: "win-a" }, "win-a")).toBe(true);
    expect(isOwnAppearanceEcho({ senderId: "win-b" }, "win-a")).toBe(false);
    expect(isOwnAppearanceEcho({}, "win-a")).toBe(false);
  });

  it("快照校验允许 senderId 为可选字符串并拒绝非法类型", () => {
    expect(isAppearanceSnapshot({ ...baseSnapshot, senderId: "win-a" })).toBe(true);
    expect(isAppearanceSnapshot(baseSnapshot)).toBe(true);
    expect(isAppearanceSnapshot({ ...baseSnapshot, senderId: 42 })).toBe(false);
    expect(
      isAppearanceSnapshot({
        ...baseSnapshot,
        windowMaterialLayerFloors: { acrylic: { chrome: 24, content: 99 } },
      }),
    ).toBe(true);
    expect(
      isAppearanceSnapshot({
        ...baseSnapshot,
        windowMaterialLayerFloors: { acrylic: { chrome: "24" } },
      }),
    ).toBe(false);
  });
});