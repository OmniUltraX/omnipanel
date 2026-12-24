import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { SegmentedControl } from "../../../components/settings/SegmentedControl";
import { AccentPicker } from "../../../components/settings/AccentPicker";
import { AppearanceGroup } from "./AppearanceGroup";

const THEME_DOT: Record<"system" | "light" | "dark", string> = {
  system: "linear-gradient(135deg, #1d1d1f 50%, #f5f5f7 50%)",
  light: "#f5f5f7",
  dark: "#1d1d1f",
};

/** 主题与强调色。 */
export function ThemeAccentGroup() {
  const { t } = useI18n();
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const accentColor = useSettingsStore((s) => s.accentColor);
  const customAccentHex = useSettingsStore((s) => s.customAccentHex);
  const setAccentColor = useSettingsStore((s) => s.setAccentColor);

  return (
    <AppearanceGroup
      title={t("settings.appearance.theme.title") + " · " + t("settings.appearance.accentTitle")}
      desc={t("settings.appearance.theme.desc") + " " + t("settings.appearance.accentDesc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <circle cx="12" cy="12" r="9" />
          <path d="M12 3a9 9 0 000 18V3z" fill="currentColor" stroke="none" />
        </svg>
      }
    >
      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.theme.title")}</span>
          <span className="ap-row__desc">{t("settings.appearance.theme.desc")}</span>
        </div>
        <div className="ap-row__control">
          <SegmentedControl<"system" | "light" | "dark">
            ariaLabel={t("settings.appearance.theme.title")}
            value={theme}
            onChange={(v) => setTheme(v)}
            options={[
              {
                value: "system",
                label: t("settings.appearance.theme.options.system"),
                dotColor: THEME_DOT.system,
              },
              {
                value: "light",
                label: t("settings.appearance.theme.options.light"),
                dotColor: THEME_DOT.light,
              },
              {
                value: "dark",
                label: t("settings.appearance.theme.options.dark"),
                dotColor: THEME_DOT.dark,
              },
            ]}
          />
        </div>
      </div>
      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.accentTitle")}</span>
          <span className="ap-row__desc">{t("settings.appearance.accentDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <AccentPicker
            value={accentColor}
            customHex={customAccentHex}
            onSelect={(color, hex) => {
              if (color === "custom" && hex) setAccentColor("custom", hex);
              else setAccentColor(color);
            }}
          />
        </div>
      </div>
    </AppearanceGroup>
  );
}