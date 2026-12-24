import { useEffect, useMemo, useState } from "react";
import { useI18n } from "../../i18n";
import {
  ACCENT_ORDER,
  ACCENT_PRESETS,
  normalizeHexColor,
  resolveAccentPalette,
  type AccentColor,
} from "../../lib/accentPalette";

export interface AccentPickerProps {
  value: AccentColor;
  customHex: string;
  onSelect: (color: AccentColor, customHex?: string) => void;
}

/** 强调色选择：8 个预设色块 + 自定义十六进制取色。 */
export function AccentPicker({ value, customHex, onSelect }: AccentPickerProps) {
  const { t } = useI18n();
  const normalizedCustom = normalizeHexColor(customHex) ?? "#007aff";
  const [draft, setDraft] = useState(normalizedCustom);

  useEffect(() => {
    setDraft(normalizedCustom);
  }, [normalizedCustom]);

  const draftNormalized = useMemo(() => normalizeHexColor(draft), [draft]);
  const currentPalette = resolveAccentPalette(value, customHex);

  const applyCustom = (hex: string) => {
    const normalized = normalizeHexColor(hex);
    if (!normalized) return;
    setDraft(normalized);
    onSelect("custom", normalized);
  };

  const draftDirty = value !== "custom" || (draftNormalized ?? "") !== normalizedCustom;

  return (
    <div className="ap-accent">
      <div className="ap-accent__grid" role="group" aria-label={t("settings.appearance.accentTitle")}>
        {ACCENT_ORDER.map((id) => {
          const palette = ACCENT_PRESETS[id];
          const selected = value === id;
          return (
            <button
              key={id}
              type="button"
              className={`ap-accent__swatch${selected ? " is-selected" : ""}`}
              style={{ ["--swatch-color" as string]: palette.swatch }}
              title={t(`settings.appearance.accent.${id}`)}
              aria-label={t(`settings.appearance.accent.${id}`)}
              aria-pressed={selected}
              onClick={() => onSelect(id)}
            >
              {selected ? (
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" aria-hidden>
                  <path d="M5 12.5l4.5 4.5L19 7.5" />
                </svg>
              ) : null}
            </button>
          );
        })}
        <button
          type="button"
          className={`ap-accent__swatch ap-accent__swatch--custom${value === "custom" ? " is-selected" : ""}`}
          title={t("settings.appearance.accent.custom")}
          aria-label={t("settings.appearance.accent.custom")}
          aria-pressed={value === "custom"}
          onClick={() => applyCustom(draftNormalized ?? normalizedCustom)}
        >
          {value === "custom" ? (
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" aria-hidden>
              <path d="M5 12.5l4.5 4.5L19 7.5" />
            </svg>
          ) : null}
        </button>
      </div>
      <div className="ap-accent__custom">
        <input
          type="color"
          className="ap-accent__color-input"
          value={draftNormalized ?? normalizedCustom}
          aria-label={t("settings.appearance.accent.custom")}
          onChange={(e) => applyCustom(e.target.value)}
        />
        <input
          type="text"
          className={`ap-accent__hex${draft.trim() && !draftNormalized ? " is-invalid" : ""}`}
          value={draft}
          spellCheck={false}
          maxLength={7}
          aria-label={t("settings.appearance.accentCustomHexLabel")}
          aria-invalid={Boolean(draft.trim()) && !draftNormalized}
          placeholder="#007aff"
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && draftNormalized) {
              e.preventDefault();
              applyCustom(draftNormalized);
            }
          }}
        />
        <button
          type="button"
          className="ap-accent__apply"
          disabled={!draftNormalized || !draftDirty}
          onClick={() => draftNormalized && applyCustom(draftNormalized)}
        >
          {t("settings.appearance.accentApply")}
        </button>
        <span className="ap-accent__name">
          {value === "custom"
            ? t("settings.appearance.accent.custom")
            : t(`settings.appearance.accent.${currentPalette.id}`)}
          {" · "}
          {currentPalette.accent}
        </span>
      </div>
      {draft.trim() && !draftNormalized ? (
        <div className="ap-note ap-note--warn" role="status">
          <span className="ap-note__dot" aria-hidden />
          <span>{t("settings.appearance.accentInvalid")}</span>
        </div>
      ) : null}
    </div>
  );
}