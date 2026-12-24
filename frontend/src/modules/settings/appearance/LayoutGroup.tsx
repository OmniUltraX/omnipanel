import { useI18n } from "../../../i18n";
import {
  UI_SCALE,
  clampUiScale,
  useSettingsStore,
  type DetailPanelMode,
} from "../../../stores/settingsStore";
import { SegmentedControl } from "../../../components/settings/SegmentedControl";
import { AppearanceGroup } from "./AppearanceGroup";
import type { SidebarPosition } from "../../../lib/windowMaterial";

function UiScaleControl({
  value,
  onChange,
  ariaLabel,
}: {
  value: number;
  onChange: (percent: number) => void;
  ariaLabel: string;
}) {
  const { t } = useI18n();
  const atMin = value <= UI_SCALE.min;
  const atMax = value >= UI_SCALE.max;
  const stepBy = (delta: number) => onChange(clampUiScale(value + delta));

  return (
    <div className="setting-control setting-scale">
      <div className="setting-scale__group" role="group" aria-label={ariaLabel}>
        <button
          type="button"
          className="setting-scale__step"
          disabled={atMin}
          onClick={() => stepBy(-UI_SCALE.step)}
          aria-label={t("settings.uiScale.decrease")}
        >
          −
        </button>
        <div className="setting-scale__field">
          <input
            type="number"
            className="setting-scale__input"
            min={UI_SCALE.min}
            max={UI_SCALE.max}
            step={UI_SCALE.step}
            value={value}
            onChange={(e) => {
              const v = e.target.valueAsNumber;
              if (Number.isFinite(v)) onChange(v);
            }}
            onBlur={(e) => {
              const v = e.target.valueAsNumber;
              if (Number.isFinite(v)) onChange(v);
              else onChange(value);
            }}
            aria-label={t("settings.uiScale.value", { percent: value })}
          />
          <span className="setting-scale__suffix" aria-hidden>
            %
          </span>
        </div>
        <button
          type="button"
          className="setting-scale__step"
          disabled={atMax}
          onClick={() => stepBy(UI_SCALE.step)}
          aria-label={t("settings.uiScale.increase")}
        >
          +
        </button>
      </div>
      {value !== UI_SCALE.default && (
        <>
          <span className="setting-scale__sep" aria-hidden />
          <button
            type="button"
            className="setting-scale__reset"
            onClick={() => onChange(UI_SCALE.default)}
          >
            {t("settings.uiScale.reset")}
          </button>
        </>
      )}
    </div>
  );
}

/** 布局：侧栏位置、详情面板形态、界面缩放。 */
export function LayoutGroup() {
  const { t } = useI18n();
  const sidebarPosition = useSettingsStore((s) => s.sidebarPosition);
  const setSidebarPosition = useSettingsStore((s) => s.setSidebarPosition);
  const detailPanelMode = useSettingsStore((s) => s.detailPanelMode);
  const setDetailPanelMode = useSettingsStore((s) => s.setDetailPanelMode);
  const uiScale = useSettingsStore((s) => s.uiScale);
  const setUiScale = useSettingsStore((s) => s.setUiScale);

  return (
    <AppearanceGroup
      title={t("settings.appearance.layout.title")}
      desc={t("settings.appearance.layout.desc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M9 4v16M15 9h3M15 13h3" />
        </svg>
      }
    >
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.layout.sidebarLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.layout.sidebarDesc")}</span>
        </div>
        <div className="ap-row__control">
          <SegmentedControl<SidebarPosition>
            ariaLabel={t("settings.appearance.layout.sidebarLabel")}
            value={sidebarPosition}
            onChange={setSidebarPosition}
            options={[
              { value: "left", label: t("settings.appearance.layout.sidebarLeft") },
              { value: "right", label: t("settings.appearance.layout.sidebarRight") },
            ]}
          />
        </div>
      </div>
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.detailPanel.label")}</span>
          <span className="ap-row__desc">{t("settings.detailPanel.desc")}</span>
        </div>
        <div className="ap-row__control">
          <SegmentedControl<DetailPanelMode>
            ariaLabel={t("settings.detailPanel.label")}
            value={detailPanelMode}
            onChange={setDetailPanelMode}
            options={[
              { value: "drawer", label: t("settings.detailPanel.drawer") },
              { value: "floating", label: t("settings.detailPanel.floating") },
            ]}
          />
        </div>
      </div>
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.layout.uiScaleLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.layout.uiScaleDesc")}</span>
        </div>
        <div className="ap-row__control">
          <UiScaleControl
            value={uiScale}
            onChange={setUiScale}
            ariaLabel={t("settings.appearance.layout.uiScaleLabel")}
          />
        </div>
      </div>
    </AppearanceGroup>
  );
}