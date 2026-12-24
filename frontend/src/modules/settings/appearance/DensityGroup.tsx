import { useMemo } from "react";
import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { SegmentedControl } from "../../../components/settings/SegmentedControl";
import { DensityRulerSlider } from "../../../components/settings/DensityRulerSlider";
import { AppearanceGroup } from "./AppearanceGroup";
import {
  DENSITY_PRESET_ORDER,
  DENSITY_REGION_SCALE,
  DENSITY_SCALE,
  computeDensityFactors,
  formatDensityPercent,
  type DensityRegion,
  type DensityPreset,
  type UiDensity,
} from "../../../lib/densityTokens";

const REGION_ROWS: { region: DensityRegion; labelKey: string; descKey: string }[] = [
  { region: "nav", labelKey: "regionNav", descKey: "regionNavDesc" },
  { region: "control", labelKey: "regionControl", descKey: "regionControlDesc" },
  { region: "row", labelKey: "regionRow", descKey: "regionRowDesc" },
  { region: "panel", labelKey: "regionPanel", descKey: "regionPanelDesc" },
];

/** 细粒度界面密度：预设锚点 + 主系数滑块 + 四区域微调。 */
export function DensityGroup() {
  const { t } = useI18n();
  const uiDensity = useSettingsStore((s) => s.uiDensity);
  const densityScale = useSettingsStore((s) => s.densityScale);
  const densityRegions = useSettingsStore((s) => s.densityRegions);
  const setDensityPreset = useSettingsStore((s) => s.setDensityPreset);
  const setDensityScale = useSettingsStore((s) => s.setDensityScale);
  const setDensityRegion = useSettingsStore((s) => s.setDensityRegion);
  const resetDensity = useSettingsStore((s) => s.resetDensity);

  const factors = useMemo(
    () => computeDensityFactors(densityScale, densityRegions),
    [densityScale, densityRegions],
  );

  const presetOptions = useMemo(() => {
    const base: { value: UiDensity; label: string }[] = DENSITY_PRESET_ORDER.map((preset) => ({
      value: preset,
      label: t(`settings.appearance.density.presets.${preset}`),
    }));
    if (uiDensity === "custom") {
      base.push({ value: "custom", label: t("settings.appearance.density.presets.custom") });
    }
    return base;
  }, [t, uiDensity]);

  return (
    <AppearanceGroup
      title={t("settings.appearance.density.title")}
      desc={t("settings.appearance.density.desc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M4 6h16M4 12h10M4 18h6" />
          <path d="M18 10v4M15 12h6" />
        </svg>
      }
    >
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.density.presetLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.density.presetDesc")}</span>
        </div>
        <div className="ap-row__control">
          <span className="ap-badge">
            {t("settings.appearance.density.effective", {
              percent: formatDensityPercent(densityScale),
            })}
          </span>
          <SegmentedControl<UiDensity>
            ariaLabel={t("settings.appearance.density.presetLabel")}
            value={uiDensity}
            onChange={(value) => {
              if (value !== "custom") setDensityPreset(value as DensityPreset);
            }}
            options={presetOptions}
          />
          <button
            type="button"
            className="ap-reset-btn"
            onClick={() => resetDensity()}
            disabled={uiDensity === "standard"}
          >
            {t("settings.appearance.density.reset")}
          </button>
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.density.scaleLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.density.scaleDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <DensityRulerSlider
            label={t("settings.appearance.density.scaleLabel")}
            value={densityScale}
            min={DENSITY_SCALE.min}
            max={DENSITY_SCALE.max}
            step={DENSITY_SCALE.step}
            onChange={setDensityScale}
            formatValue={formatDensityPercent}
            ariaLabel={t("settings.appearance.density.scaleLabel")}
            minLabel={t("settings.appearance.density.scaleMin")}
            maxLabel={t("settings.appearance.density.scaleMax")}
          />
        </div>
      </div>

      <div className="ap-row ap-row--stack">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.density.regionsLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.density.regionsDesc")}</span>
        </div>
        <div className="ap-density-regions">
          {REGION_ROWS.map(({ region, labelKey, descKey }) => {
            const value = densityRegions[region];
            const effectivePercent = Math.round(factors[region] * 100);
            return (
              <div key={region} className="ap-density-region">
                <DensityRulerSlider
                  label={t(`settings.appearance.density.${labelKey}`)}
                  value={value}
                  min={DENSITY_REGION_SCALE.min}
                  max={DENSITY_REGION_SCALE.max}
                  step={DENSITY_REGION_SCALE.step}
                  onChange={(next) => setDensityRegion(region, next)}
                  formatValue={(v) => `${Math.round(v * 100)}% · ${t("settings.appearance.density.effective", {
                    percent: `${effectivePercent}%`,
                  })}`}
                  ariaLabel={t(`settings.appearance.density.${labelKey}`)}
                  minLabel="85%"
                  maxLabel="115%"
                  maxTicks={7}
                />
                <span className="ap-density-region__desc">
                  {t(`settings.appearance.density.${descKey}`)}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    </AppearanceGroup>
  );
}