import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { SegmentedControl } from "../../../components/settings/SegmentedControl";
import { AppearanceGroup } from "./AppearanceGroup";
import type { MotionLevel } from "../../../lib/windowMaterial";

/** 动效强度。 */
export function MotionGroup() {
  const { t } = useI18n();
  const motionLevel = useSettingsStore((s) => s.motionLevel);
  const setMotionLevel = useSettingsStore((s) => s.setMotionLevel);

  return (
    <AppearanceGroup
      title={t("settings.appearance.motion.title")}
      desc={t("settings.appearance.motion.desc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M4 12h4l3-7 4 14 3-7h2" />
        </svg>
      }
    >
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.motion.label")}</span>
          <span className="ap-row__desc">{t("settings.appearance.motion.desc")}</span>
        </div>
        <div className="ap-row__control">
          <SegmentedControl<MotionLevel>
            ariaLabel={t("settings.appearance.motion.label")}
            value={motionLevel}
            onChange={setMotionLevel}
            options={[
              { value: "full", label: t("settings.appearance.motion.options.full") },
              { value: "reduced", label: t("settings.appearance.motion.options.reduced") },
              { value: "off", label: t("settings.appearance.motion.options.off") },
            ]}
          />
        </div>
      </div>
    </AppearanceGroup>
  );
}