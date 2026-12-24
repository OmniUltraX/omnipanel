import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { useAppearanceRuntimeStore } from "../../../stores/appearanceRuntimeStore";
import { MaterialPicker } from "../../../components/settings/MaterialPicker";
import { DensityRulerSlider } from "../../../components/settings/DensityRulerSlider";
import { AppearanceGroup } from "./AppearanceGroup";
import {
  WINDOW_MATERIAL_LAYER_FLOOR_RANGES,
  WINDOW_MATERIAL_OPACITY,
  resolveWindowMaterialLayerFloors,
  type ActiveWindowMaterial,
  type WindowMaterial,
  type WindowMaterialLayerKey,
} from "../../../lib/windowMaterial";

const MATERIAL_NAME_KEY: Record<WindowMaterial, string> = {
  none: "none",
  mica: "mica",
  "mica-alt": "micaAlt",
  acrylic: "acrylic",
  blur: "blur",
};

const MATERIAL_LAYER_ROWS: ReadonlyArray<{
  layer: WindowMaterialLayerKey;
  labelKey: string;
  descKey: string;
  wide?: boolean;
}> = [
  { layer: "chrome", labelKey: "layerChrome", descKey: "layerChromeDesc" },
  { layer: "bg", labelKey: "layerBg", descKey: "layerBgDesc" },
  { layer: "surface", labelKey: "layerSurface", descKey: "layerSurfaceDesc" },
  { layer: "content", labelKey: "layerContent", descKey: "layerContentDesc" },
  { layer: "overlay", labelKey: "layerOverlay", descKey: "layerOverlayDesc", wide: true },
];

/** 窗口材质：材质卡片、半透明强度、系统能力与降级提示。 */
export function MaterialGroup() {
  const { t } = useI18n();
  const windowMaterial = useSettingsStore((s) => s.windowMaterial);
  const setWindowMaterial = useSettingsStore((s) => s.setWindowMaterial);
  const windowMaterialOpacity = useSettingsStore((s) => s.windowMaterialOpacity);
  const setWindowMaterialOpacity = useSettingsStore((s) => s.setWindowMaterialOpacity);
  const windowMaterialLayerFloors = useSettingsStore((s) => s.windowMaterialLayerFloors);
  const setWindowMaterialLayerFloor = useSettingsStore((s) => s.setWindowMaterialLayerFloor);
  const resetWindowMaterialLayerFloors = useSettingsStore(
    (s) => s.resetWindowMaterialLayerFloors,
  );

  const capabilities = useAppearanceRuntimeStore((s) => s.capabilities);
  const capabilitiesLoaded = useAppearanceRuntimeStore((s) => s.capabilitiesLoaded);
  const effectiveMaterial = useAppearanceRuntimeStore((s) => s.effectiveMaterial);
  const fallbackReason = useAppearanceRuntimeStore((s) => s.fallbackReason);

  const osLabel = (() => {
    const os = capabilities?.os ?? "";
    switch (os) {
      case "windows":
        return t("settings.appearance.material.capOsWindows");
      case "macos":
        return t("settings.appearance.material.capOsMacos");
      case "linux":
        return t("settings.appearance.material.capOsLinux");
      case "web":
        return t("settings.appearance.material.capOsWeb");
      default:
        return t("settings.appearance.material.capOsUnknown");
    }
  })();

  const supportedList = (capabilities?.supported ?? [])
    .map((id) => {
      const key = MATERIAL_NAME_KEY[id as WindowMaterial];
      return key ? t(`settings.appearance.material.options.${key}.name`) : id;
    })
    .join(" / ");

  const materialName = (id: string) => {
    const key = MATERIAL_NAME_KEY[id as WindowMaterial];
    return key ? t(`settings.appearance.material.options.${key}.name`) : id;
  };

  const opacityDisabled = windowMaterial === "none";
  const activeMaterial: ActiveWindowMaterial =
    windowMaterial === "none" ? "acrylic" : windowMaterial;
  const layerFloors = resolveWindowMaterialLayerFloors(
    activeMaterial,
    windowMaterialLayerFloors[activeMaterial],
  );
  const hasCustomLayerFloors = windowMaterialLayerFloors[activeMaterial] !== undefined;

  return (
    <AppearanceGroup
      title={t("settings.appearance.material.title")}
      desc={t("settings.appearance.material.desc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M3 10h18M7 4v6M17 4v6" opacity="0.6" />
          <path d="M7 15h6" />
        </svg>
      }
    >
      <div className="ap-row ap-row--stack">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.material.pickerLabel")}</span>
        </div>
        <MaterialPicker
          value={windowMaterial}
          onChange={setWindowMaterial}
          capabilities={capabilities}
          capabilitiesLoaded={capabilitiesLoaded}
        />
      </div>

      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.material.opacityLabel")}</span>
          <span className="ap-row__desc">
            {opacityDisabled
              ? t("settings.appearance.material.opacityDisabled")
              : t("settings.appearance.material.opacityDesc")}
          </span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <div style={{ maxWidth: 280 }}>
            <DensityRulerSlider
              label={t("settings.appearance.material.opacityLabel")}
              value={windowMaterialOpacity}
              min={WINDOW_MATERIAL_OPACITY.min}
              max={WINDOW_MATERIAL_OPACITY.max}
              step={WINDOW_MATERIAL_OPACITY.step}
              disabled={opacityDisabled}
              onChange={setWindowMaterialOpacity}
              formatValue={(v) => `${Math.round(v)}%`}
              ariaLabel={t("settings.appearance.material.opacityLabel")}
              minLabel={t("settings.appearance.material.opacityMin")}
              maxLabel={t("settings.appearance.material.opacityMax")}
              maxTicks={11}
            />
          </div>
        </div>
      </div>

      <div className="ap-row ap-row--stack">
        <div className="ap-material-layers__head">
          <div className="ap-row__label">
            <span className="ap-row__title">
              {t("settings.appearance.material.layersLabel")}
            </span>
            <span className="ap-row__desc">
              {opacityDisabled
                ? t("settings.appearance.material.layersDisabled")
                : t("settings.appearance.material.layersDesc")}
            </span>
          </div>
          <button
            type="button"
            className="ap-reset-btn ap-material-layers__reset"
            onClick={() => resetWindowMaterialLayerFloors(activeMaterial)}
            disabled={opacityDisabled || !hasCustomLayerFloors}
          >
            {t("settings.appearance.material.layersReset")}
          </button>
        </div>
        <div
          className={`ap-density-regions ap-material-layers${
            opacityDisabled ? " ap-material-layers--disabled" : ""
          }`}
        >
          {MATERIAL_LAYER_ROWS.map(({ layer, labelKey, descKey, wide }) => {
            const range = WINDOW_MATERIAL_LAYER_FLOOR_RANGES[layer];
            const label = t(`settings.appearance.material.${labelKey}`);
            return (
              <div
                key={layer}
                className={`ap-density-region ap-material-layer${
                  wide ? " ap-material-layer--wide" : ""
                }`}
              >
                <DensityRulerSlider
                  label={label}
                  value={layerFloors[layer]}
                  min={range.min}
                  max={range.max}
                  step={range.step}
                  disabled={opacityDisabled}
                  onChange={(next) => setWindowMaterialLayerFloor(activeMaterial, layer, next)}
                  formatValue={(v) => `${Math.round(v)}%`}
                  ariaLabel={label}
                  minLabel={`${range.min}%`}
                  maxLabel={`${range.max}%`}
                  maxTicks={6}
                />
                <span className="ap-density-region__desc">
                  {t(`settings.appearance.material.${descKey}`)}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {!capabilitiesLoaded ? (
        <div className="ap-note" role="status">
          <span className="ap-note__dot" aria-hidden />
          <span>{t("settings.appearance.material.capLoading")}</span>
        </div>
      ) : (
        <div className="ap-note" role="status">
          <span className="ap-note__dot" aria-hidden />
          <span>
            {capabilities?.build != null
              ? t("settings.appearance.material.capSummaryWithBuild", {
                  os: osLabel,
                  build: capabilities.build,
                  list: supportedList || "—",
                })
              : t("settings.appearance.material.capSummary", {
                  os: osLabel,
                  list: supportedList || "—",
                })}
          </span>
        </div>
      )}

      {fallbackReason ? (
        <div className="ap-note ap-note--warn" role="alert">
          <span className="ap-note__dot" aria-hidden />
          <span>{t("settings.appearance.material.fallbackWarn", { reason: fallbackReason })}</span>
        </div>
      ) : windowMaterial !== "none" && effectiveMaterial === windowMaterial ? (
        <div className="ap-note" role="status">
          <span className="ap-note__dot" aria-hidden />
          <span>
            {t("settings.appearance.material.appliedOk", {
              material: materialName(effectiveMaterial),
            })}
          </span>
        </div>
      ) : null}
    </AppearanceGroup>
  );
}