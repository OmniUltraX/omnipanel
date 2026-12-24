import { useI18n } from "../../../i18n";
import { useSettingsStore } from "../../../stores/settingsStore";
import { FontFamilySelect } from "../../../components/settings/FontFamilySelect";
import { SegmentedControl } from "../../../components/settings/SegmentedControl";
import { FontSceneEditor } from "../../../components/settings/FontSceneEditor";
import { AppearanceGroup } from "./AppearanceGroup";
import {
  UI_FONT_SIZE_OPTIONS,
  resolveCodeFontStack,
  resolveDataGridFontStack,
  resolveMonoFontStack,
  resolveReadingFontStack,
  resolveTerminalFontStack,
  resolveUiFontStack,
} from "../../../lib/appearanceFonts";

/** 字体：标准/等宽/字号 + 阅读、数据表格、终端、代码编辑器四个场景字体。 */
export function FontGroup() {
  const { t } = useI18n();
  const uiFontFamily = useSettingsStore((s) => s.uiFontFamily);
  const setUiFontFamily = useSettingsStore((s) => s.setUiFontFamily);
  const uiFontSize = useSettingsStore((s) => s.uiFontSize);
  const setUiFontSize = useSettingsStore((s) => s.setUiFontSize);
  const monoFontFamily = useSettingsStore((s) => s.monoFontFamily);
  const setMonoFontFamily = useSettingsStore((s) => s.setMonoFontFamily);
  const readingFontFamily = useSettingsStore((s) => s.readingFontFamily);
  const setReadingFontFamily = useSettingsStore((s) => s.setReadingFontFamily);
  const dataGridFontFamily = useSettingsStore((s) => s.dataGridFontFamily);
  const setDataGridFontFamily = useSettingsStore((s) => s.setDataGridFontFamily);
  const terminalFontMode = useSettingsStore((s) => s.terminalFontMode);
  const terminalFontFamily = useSettingsStore((s) => s.terminalFontFamily);
  const setTerminalFontMode = useSettingsStore((s) => s.setTerminalFontMode);
  const setTerminalSettings = useSettingsStore((s) => s.setTerminalSettings);
  const codeFontMode = useSettingsStore((s) => s.codeFontMode);
  const sqlEditorFontFamily = useSettingsStore((s) => s.sqlEditorFontFamily);
  const setCodeFontMode = useSettingsStore((s) => s.setCodeFontMode);
  const setDatabaseSettings = useSettingsStore((s) => s.setDatabaseSettings);

  const sceneFonts = {
    uiFontFamily,
    monoFontFamily,
    readingFontFamily,
    dataGridFontFamily,
    terminalFontFamily,
    terminalFontMode,
    sqlEditorFontFamily,
    codeFontMode,
  };

  return (
    <AppearanceGroup
      title={t("settings.appearance.fonts.title")}
      desc={t("settings.appearance.fonts.desc")}
      icon={
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M5 19l5.5-14h3L19 19M7.5 14h9" />
        </svg>
      }
    >
      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.standardLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.standardDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <div className="ap-font-scene">
            <div className="ap-font-scene__controls">
              <FontFamilySelect
                value={uiFontFamily}
                onChange={setUiFontFamily}
                placeholder={t("settings.appearance.fonts.standardPlaceholder")}
                aria-label={t("settings.appearance.fonts.standardLabel")}
              />
              {uiFontFamily.trim() ? (
                <button
                  type="button"
                  className="ap-reset-btn"
                  onClick={() => setUiFontFamily("")}
                >
                  {t("settings.appearance.fonts.standardPlaceholder")}
                </button>
              ) : null}
            </div>
            <div
              className="ap-font-scene__sample"
              style={{ fontFamily: resolveUiFontStack({ uiFontFamily }) }}
            >
              {t("settings.appearance.fonts.sampleUi")}
            </div>
          </div>
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.monoLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.monoDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <div className="ap-font-scene">
            <div className="ap-font-scene__controls">
              <FontFamilySelect
                value={monoFontFamily}
                onChange={setMonoFontFamily}
                monospaceOnly
                placeholder={t("settings.appearance.fonts.monoPlaceholder")}
                aria-label={t("settings.appearance.fonts.monoLabel")}
              />
              {monoFontFamily.trim() ? (
                <button
                  type="button"
                  className="ap-reset-btn"
                  onClick={() => setMonoFontFamily("")}
                >
                  {t("settings.appearance.fonts.monoPlaceholder")}
                </button>
              ) : null}
            </div>
            <div
              className="ap-font-scene__sample"
              style={{ fontFamily: resolveMonoFontStack({ monoFontFamily }) }}
            >
              {t("settings.appearance.fonts.sampleMono")}
            </div>
          </div>
        </div>
      </div>

      <div className="ap-row">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.sizeLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.sizeDesc")}</span>
        </div>
        <div className="ap-row__control">
          <SegmentedControl
            ariaLabel={t("settings.appearance.fonts.sizeLabel")}
            value={String(uiFontSize)}
            onChange={(v) => setUiFontSize(Number(v))}
            options={UI_FONT_SIZE_OPTIONS.map((size) => ({
              value: String(size),
              label: `${size}px`,
            }))}
          />
        </div>
      </div>

      <div className="ap-row ap-row--stack">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.sceneLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.sceneDesc")}</span>
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.readingLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.readingDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <FontSceneEditor
            scene="reading"
            family={readingFontFamily}
            onFamilyChange={setReadingFontFamily}
            onReset={() => setReadingFontFamily("")}
            resetLabel={t("settings.appearance.fonts.readingModeFollow")}
            placeholder={t("settings.appearance.fonts.readingPlaceholder")}
            previewText={t("settings.appearance.fonts.sampleReading")}
            previewFontFamily={resolveReadingFontStack(sceneFonts)}
          />
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.dataGridLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.dataGridDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <FontSceneEditor
            scene="dataGrid"
            family={dataGridFontFamily}
            onFamilyChange={setDataGridFontFamily}
            onReset={() => setDataGridFontFamily("")}
            resetLabel={t("settings.appearance.fonts.dataGridModeDefault")}
            placeholder={t("settings.appearance.fonts.dataGridPlaceholder")}
            previewText={t("settings.appearance.fonts.sampleDataGrid")}
            previewFontFamily={resolveDataGridFontStack(sceneFonts)}
          />
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.terminalLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.terminalDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <FontSceneEditor
            scene="terminal"
            family={terminalFontFamily}
            onFamilyChange={(family) => setTerminalSettings({ terminalFontFamily: family })}
            onReset={() => setTerminalFontMode("mono")}
            resetLabel={t("settings.appearance.fonts.followMono")}
            monospaceOnly
            placeholder={t("settings.appearance.fonts.terminalPlaceholder")}
            previewText={t("settings.appearance.fonts.sampleTerminal")}
            previewFontFamily={resolveTerminalFontStack(sceneFonts)}
            mode={terminalFontMode}
            onModeChange={setTerminalFontMode}
            followLabel={t("settings.appearance.fonts.followMono")}
            customLabel={t("settings.appearance.fonts.customFont")}
          />
        </div>
      </div>

      <div className="ap-row ap-row--top">
        <div className="ap-row__label">
          <span className="ap-row__title">{t("settings.appearance.fonts.codeLabel")}</span>
          <span className="ap-row__desc">{t("settings.appearance.fonts.codeDesc")}</span>
        </div>
        <div className="ap-row__control ap-row__control--stretch">
          <FontSceneEditor
            scene="code"
            family={sqlEditorFontFamily}
            onFamilyChange={(family) => setDatabaseSettings({ sqlEditorFontFamily: family })}
            onReset={() => setCodeFontMode("mono")}
            resetLabel={t("settings.appearance.fonts.followMono")}
            monospaceOnly
            placeholder={t("settings.appearance.fonts.codePlaceholder")}
            previewText={t("settings.appearance.fonts.sampleCode")}
            previewFontFamily={resolveCodeFontStack(sceneFonts)}
            mode={codeFontMode}
            onModeChange={setCodeFontMode}
            followLabel={t("settings.appearance.fonts.followMono")}
            customLabel={t("settings.appearance.fonts.customFont")}
          />
        </div>
      </div>
    </AppearanceGroup>
  );
}