import { useI18n } from "../../../i18n";
import { DEFAULT_SQL_EDITOR_FONT_FAMILY, UI_SCALE, useSettingsStore } from "../../../stores/settingsStore";
import { DEFAULT_DENSITY_REGIONS } from "../../../lib/densityTokens";
import { DEFAULT_UI_FONT_SIZE } from "../../../lib/appearanceFonts";
import { WINDOW_MATERIAL_OPACITY } from "../../../lib/windowMaterial";
import { AppearancePreviewStage } from "./AppearancePreviewStage";
import { ThemeAccentGroup } from "./ThemeAccentGroup";
import { LayoutGroup } from "./LayoutGroup";
import { DensityGroup } from "./DensityGroup";
import { FontGroup } from "./FontGroup";
import { MaterialGroup } from "./MaterialGroup";
import { MotionGroup } from "./MotionGroup";

/** 「设置 → 外观」整页：英雄区 + 实时预览台 + 六个配置分组。 */
export function AppearanceSection() {
  const { t } = useI18n();
  const applyAppearancePatch = useSettingsStore((s) => s.applyAppearancePatch);
  const setUiScale = useSettingsStore((s) => s.setUiScale);
  const setTerminalSettings = useSettingsStore((s) => s.setTerminalSettings);
  const setDatabaseSettings = useSettingsStore((s) => s.setDatabaseSettings);

  const resetAll = () => {
    applyAppearancePatch({
      theme: "system",
      themePackId: "omni.theme.default",
      accentColor: "blue",
      customAccentHex: "#007aff",
      uiDensity: "standard",
      densityScale: 1,
      densityRegions: { ...DEFAULT_DENSITY_REGIONS },
      sidebarPosition: "left",
      uiFontFamily: "",
      uiFontSize: DEFAULT_UI_FONT_SIZE,
      monoFontFamily: "",
      readingFontFamily: "",
      dataGridFontFamily: "",
      terminalFontMode: "custom",
      codeFontMode: "custom",
      windowMaterial: "none",
      windowMaterialOpacity: WINDOW_MATERIAL_OPACITY.default,
      windowMaterialLayerFloors: {},
      motionLevel: "full",
    });
    setTerminalSettings({ terminalFontFamily: "Cascadia Code" });
    setDatabaseSettings({ sqlEditorFontFamily: DEFAULT_SQL_EDITOR_FONT_FAMILY });
    setUiScale(UI_SCALE.default);
  };

  return (
    <div className="ap-root">
      <header className="ap-hero">
        <div className="ap-hero__row">
          <div className="ap-hero__text">
            <span className="ap-eyebrow">{t("settings.appearance.eyebrow")}</span>
            <h2 className="ap-title">{t("settings.appearance.title")}</h2>
            <p className="ap-desc">{t("settings.appearance.desc")}</p>
          </div>
          <button type="button" className="ap-reset-btn ap-hero__reset" onClick={resetAll}>
            {t("settings.appearance.resetAll")}
          </button>
        </div>
      </header>

      <AppearancePreviewStage />

      <div className="ap-groups">
        <MaterialGroup />
        <ThemeAccentGroup />
        <LayoutGroup />
        <DensityGroup />
        <FontGroup />
        <MotionGroup />
      </div>
    </div>
  );
}