import { useMemo, type CSSProperties } from "react";
import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { useAppearanceRuntimeStore } from "../../../stores/appearanceRuntimeStore";
import {
  computeDensityFactors,
  densityPixels,
  densityPixelCssVars,
  formatDensityPercent,
} from "../../../lib/densityTokens";
import { resolveAccentPalette } from "../../../lib/accentPalette";
import {
  resolveDataGridFontStack,
  resolveMonoFontStack,
  resolveReadingFontStack,
  resolveUiFontStack,
} from "../../../lib/appearanceFonts";

/**
 * 实时预览台：用当前外观状态（含尚未离开本页的改动）驱动一座微缩工作区，
 * 直观展示主题、强调色、字号字体、密度与窗口材质的组合效果。
 */
export function AppearancePreviewStage() {
  const { t } = useI18n();
  const accentColor = useSettingsStore((s) => s.accentColor);
  const customAccentHex = useSettingsStore((s) => s.customAccentHex);
  const densityScale = useSettingsStore((s) => s.densityScale);
  const densityRegions = useSettingsStore((s) => s.densityRegions);
  const uiFontFamily = useSettingsStore((s) => s.uiFontFamily);
  const uiFontSize = useSettingsStore((s) => s.uiFontSize);
  const monoFontFamily = useSettingsStore((s) => s.monoFontFamily);
  const readingFontFamily = useSettingsStore((s) => s.readingFontFamily);
  const dataGridFontFamily = useSettingsStore((s) => s.dataGridFontFamily);
  const windowMaterial = useSettingsStore((s) => s.windowMaterial);
  const windowMaterialOpacity = useSettingsStore((s) => s.windowMaterialOpacity);
  const sidebarPosition = useSettingsStore((s) => s.sidebarPosition);
  const effectiveMaterial = useAppearanceRuntimeStore((s) => s.effectiveMaterial);

  const palette = resolveAccentPalette(accentColor, customAccentHex);
  const factors = computeDensityFactors(densityScale, densityRegions);
  const tokens = densityPixels(densityScale, densityRegions);
  const pxVars = densityPixelCssVars(tokens);

  const stageStyle = useMemo(() => {
    const uiStack = resolveUiFontStack({ uiFontFamily });
    return {
      ...pxVars,
      "--accent": palette.accent,
      "--accent-hover": palette.accentHover,
      "--accent-active": palette.accentActive,
      "--accent-soft": palette.accentSoft,
      "--font-ui": uiStack,
      "--font": uiStack,
      "--font-mono": resolveMonoFontStack({ monoFontFamily }),
      "--font-reading": resolveReadingFontStack({ readingFontFamily, uiFontFamily }),
      "--font-data-grid": resolveDataGridFontStack({ dataGridFontFamily, uiFontFamily }),
      "--font-size": `${uiFontSize}px`,
    } as CSSProperties;
  }, [
    palette,
    pxVars,
    uiFontFamily,
    uiFontSize,
    monoFontFamily,
    readingFontFamily,
    dataGridFontFamily,
  ]);

  const densityPercent = formatDensityPercent(densityScale);
  const activeMaterial = effectiveMaterial !== "none" ? effectiveMaterial : windowMaterial;
  const materialLabel =
    activeMaterial === "none"
      ? t("settings.appearance.material.options.none.name")
      : `${activeMaterial} · ${windowMaterialOpacity}%`;

  const railItems = ["O", "S", "D", "T"] as const;
  const rows = [
    { title: t("settings.appearance.preview.row1"), meta: t("settings.appearance.preview.meta1"), active: true },
    { title: t("settings.appearance.preview.row2"), meta: t("settings.appearance.preview.meta2") },
    { title: t("settings.appearance.preview.row3"), meta: t("settings.appearance.preview.meta2") },
    { title: t("settings.appearance.preview.row4"), meta: t("settings.appearance.preview.meta3") },
  ];

  return (
    <section
      className="ap-stage"
      style={stageStyle}
      aria-label={t("settings.appearance.preview.label")}
    >
      <div
        className="ap-stage__window"
        data-preview-sidebar={sidebarPosition}
        aria-hidden
      >
        <div className="ap-stage__rail">
          {railItems.map((item, index) => (
            <span
              key={item}
              className={`ap-stage__rail-item${index === 0 ? " is-active" : ""}`}
            >
              {item}
            </span>
          ))}
        </div>
        <div className="ap-stage__main">
          <div className="ap-stage__topbar">
            <span className="ap-stage__dots">
              <i />
              <i />
              <i />
            </span>
            <span className="ap-stage__tab">
              <i />
              {t("settings.appearance.preview.tab")}
            </span>
            <span className="ap-stage__topbar-spacer" />
            <span className="ap-stage__pill">
              {t("settings.appearance.preview.newConnection")}
            </span>
          </div>
          <div className="ap-stage__body">
            <div className="ap-stage__list">
              <span className="ap-stage__section-label">
                {t("settings.appearance.preview.listLabel")}
              </span>
              {rows.map((row) => (
                <div
                  key={row.title}
                  className={`ap-stage__row${row.active ? " is-active" : ""}`}
                >
                  <span
                    className={`ap-stage__row-dot${row.active ? "" : " ap-stage__row-dot--muted"}`}
                  />
                  <span className="ap-stage__row-title">{row.title}</span>
                  <span className="ap-stage__row-meta">{row.meta}</span>
                </div>
              ))}
            </div>
            <div className="ap-stage__detail">
              <div className="ap-stage__detail-head">
                <span className="ap-stage__detail-title">
                  {t("settings.appearance.preview.detailTitle")}
                </span>
                <span className="ap-stage__chips">
                  <span className="ap-stage__chip ap-stage__chip--accent">
                    {t("settings.appearance.preview.chip1")}
                  </span>
                  <span className="ap-stage__chip">
                    {t("settings.appearance.preview.chip2")}
                  </span>
                  <span className="ap-stage__chip">
                    {t("settings.appearance.preview.chip3")}
                  </span>
                </span>
              </div>
              <p className="ap-stage__reading">
                {t("settings.appearance.preview.reading")}
              </p>
              <div className="ap-stage__code">
                <b>$</b> {t("settings.appearance.preview.code")}
              </div>
              <div className="ap-stage__table">
                <span>{t("settings.appearance.preview.table1")}</span>
                <span>{t("settings.appearance.preview.table2")}</span>
                <span>{t("settings.appearance.preview.table3")}</span>
                <span>cn-north</span>
                <span>4 GiB</span>
                <span>ok</span>
              </div>
              <div className="ap-stage__actions">
                <span className="ap-stage__input">
                  {t("settings.appearance.preview.input")}
                </span>
                <span className="ap-stage__btn ap-stage__btn--ghost">
                  {t("settings.appearance.preview.cancel")}
                </span>
                <span className="ap-stage__btn ap-stage__btn--primary">
                  {t("settings.appearance.preview.save")}
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="ap-stage__meta">
        <span className="ap-stage__meta-group">
          <span className="ap-stage__meta-swatch" />
          {palette.accent}
        </span>
        <span className="ap-stage__meta-group">
          {t("settings.appearance.preview.densityLabel")} {densityPercent} · {factors.scale.toFixed(2)}×
        </span>
        <span className="ap-stage__meta-group">
          {t("settings.appearance.preview.fontLabel")} {uiFontFamily || t("settings.appearance.fonts.systemDefault")} · {uiFontSize}px
        </span>
        <span className="ap-stage__meta-group">
          {t("settings.appearance.preview.materialLabel")} {materialLabel}
        </span>
      </div>
    </section>
  );
}