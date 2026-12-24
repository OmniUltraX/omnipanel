import { useI18n } from "../../i18n";
import {
  WINDOW_MATERIALS,
  type WindowMaterial,
  type WindowMaterialCapabilities,
} from "../../lib/windowMaterial";

const MATERIAL_OPTION_KEY: Record<WindowMaterial, string> = {
  none: "none",
  mica: "mica",
  "mica-alt": "micaAlt",
  acrylic: "acrylic",
  blur: "blur",
};

const MATERIAL_EN_NAME: Record<WindowMaterial, string> = {
  none: "Solid",
  mica: "Mica",
  "mica-alt": "Mica Alt",
  acrylic: "Acrylic",
  blur: "Blur",
};

export interface MaterialPickerProps {
  value: WindowMaterial;
  onChange: (material: WindowMaterial) => void;
  capabilities: WindowMaterialCapabilities | null;
  capabilitiesLoaded: boolean;
}

/** 窗口材质选择：五张可视化材质卡片，按系统能力禁用不可用项。 */
export function MaterialPicker({
  value,
  onChange,
  capabilities,
  capabilitiesLoaded,
}: MaterialPickerProps) {
  const { t } = useI18n();
  const supported = capabilities?.supported;

  return (
    <div
      className="ap-material-grid"
      role="radiogroup"
      aria-label={t("settings.appearance.material.pickerLabel")}
    >
      {WINDOW_MATERIALS.map((material) => {
        const key = MATERIAL_OPTION_KEY[material];
        const isSupported =
          !capabilitiesLoaded || !supported ? true : supported.includes(material);
        const selected = value === material;
        const desc = t(`settings.appearance.material.options.${key}.desc`);
        return (
          <button
            key={material}
            type="button"
            role="radio"
            aria-checked={selected}
            className={`ap-material${selected ? " is-selected" : ""}`}
            disabled={!isSupported}
            title={isSupported ? desc : `${t("settings.appearance.material.unsupported")} · ${desc}`}
            onClick={() => {
              if (isSupported && material !== value) onChange(material);
            }}
          >
            <span className={`ap-material__swatch ap-material__swatch--${material}`} aria-hidden />
            <span className="ap-material__label">
              <span>{t(`settings.appearance.material.options.${key}.name`)}</span>
              {!isSupported ? (
                <svg
                  className="ap-material__lock"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2.2"
                  aria-hidden
                >
                  <rect x="5" y="11" width="14" height="9" rx="2" />
                  <path d="M8 11V8a4 4 0 018 0v3" />
                </svg>
              ) : null}
            </span>
            <span className="ap-material__name-en">{MATERIAL_EN_NAME[material]}</span>
          </button>
        );
      })}
    </div>
  );
}