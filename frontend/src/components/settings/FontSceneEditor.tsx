import { useI18n } from "../../i18n";
import { FontFamilySelect } from "./FontFamilySelect";
import { SegmentedControl } from "./SegmentedControl";

export interface FontSceneEditorProps {
  /** 场景标识，用于无障碍标签 */
  scene: "reading" | "dataGrid" | "terminal" | "code";
  family: string;
  onFamilyChange: (family: string) => void;
  placeholder: string;
  monospaceOnly?: boolean;
  previewText: string;
  previewFontFamily: string;
  /** 可选模式切换（终端 / 代码编辑器：跟随等宽 vs 指定字体） */
  mode?: "mono" | "custom";
  onModeChange?: (mode: "mono" | "custom") => void;
  followLabel?: string;
  customLabel?: string;
  /** 允许一键清空为默认/跟随 */
  onReset?: () => void;
  resetLabel?: string;
}

/** 场景字体编辑：字体选择 + 实时示例文本。 */
export function FontSceneEditor({
  scene,
  family,
  onFamilyChange,
  placeholder,
  monospaceOnly = false,
  previewText,
  previewFontFamily,
  mode,
  onModeChange,
  followLabel,
  customLabel,
  onReset,
  resetLabel,
}: FontSceneEditorProps) {
  const { t } = useI18n();
  const followMono = mode === "mono";
  const showModeSwitch = Boolean(mode && onModeChange);
  const disabled = followMono;

  return (
    <div className="ap-font-scene">
      <div className="ap-font-scene__controls">
        {showModeSwitch && onModeChange && mode ? (
          <div className="ap-font-scene__modes">
            <SegmentedControl<"mono" | "custom">
              ariaLabel={t(`settings.appearance.fonts.${scene}Label`)}
              value={mode}
              onChange={onModeChange}
              options={[
                { value: "mono", label: followLabel ?? t("settings.appearance.fonts.followMono") },
                { value: "custom", label: customLabel ?? t("settings.appearance.fonts.customFont") },
              ]}
            />
          </div>
        ) : null}
        <FontFamilySelect
          value={family}
          onChange={onFamilyChange}
          monospaceOnly={monospaceOnly}
          disabled={disabled}
          placeholder={disabled ? (followLabel ?? placeholder) : placeholder}
          aria-label={t(`settings.appearance.fonts.${scene}Label`)}
        />
        {!disabled && family.trim() && onReset ? (
          <button
            type="button"
            className="ap-reset-btn"
            onClick={onReset}
            title={resetLabel ?? t("settings.appearance.density.reset")}
          >
            {resetLabel ?? t("settings.appearance.density.reset")}
          </button>
        ) : null}
      </div>
      <div
        className="ap-font-scene__sample"
        style={{ fontFamily: previewFontFamily }}
        title={previewText}
      >
        {previewText}
      </div>
      {disabled ? (
        <div className="ap-inline-note">{placeholder}</div>
      ) : null}
    </div>
  );
}