import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";
import { Button } from "../../../components/ui/primitives/Button";
import { Select } from "../../../components/ui/form/Select";
import {
  IconClock,
  IconSettings,
  IconStop,
  IconCheckCircle,
  IconXCircle,
} from "../../../components/ui/Icons";
import { useI18n } from "../../../i18n";
import {
  useSettingsStore,
  clampDatabaseQueryPageSize,
  clampSqlEditorFontSize,
  clampSqlEditorLineHeight,
  DATABASE_QUERY_PAGE_SIZE_OPTIONS,
  SQL_EDITOR_FONT_SIZE_OPTIONS,
  SQL_EDITOR_LINE_HEIGHT_OPTIONS,
} from "../../../stores/settingsStore";
/** 设置浮层；Select 下拉需高于此值，否则会被面板挡住 */
const SQL_TOOLBAR_POPOVER_Z_INDEX = 200000;
const SQL_TOOLBAR_SELECT_Z_INDEX = SQL_TOOLBAR_POPOVER_Z_INDEX + 10;

function AnchorPopover({
  anchorRef,
  open,
  onClose,
  children,
  className,
}: {
  anchorRef: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  className?: string;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const [coords, setCoords] = useState<{ left: number; top: number } | null>(null);

  const updatePosition = useCallback(() => {
    const anchor = anchorRef.current;
    const el = panelRef.current;
    if (!anchor || !el) return;
    const rect = anchor.getBoundingClientRect();
    const { width } = el.getBoundingClientRect();
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));
    const top = rect.bottom + 6;
    setCoords((prev) =>
      prev && prev.left === left && prev.top === top ? prev : { left, top },
    );
  }, [anchorRef]);

  useLayoutEffect(() => {
    if (!open) {
      setCoords((prev) => (prev == null ? prev : null));
      return;
    }
    updatePosition();
    // Reposition when popover content size changes (replaces unstable children dep).
    const el = panelRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      updatePosition();
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [open, updatePosition]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (panelRef.current?.contains(t) || anchorRef.current?.contains(t)) return;
      // Select 下拉挂到 body，点击选项时不应关掉设置面板
      if (t instanceof Element && t.closest(".omni-select-panel")) return;
      onClose();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    window.addEventListener("resize", updatePosition);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("resize", updatePosition);
    };
  }, [open, onClose, anchorRef, updatePosition]);

  if (!open) return null;
  return createPortal(
    <div
      ref={panelRef}
      className={className}
      style={{
        position: "fixed",
        left: coords?.left ?? -9999,
        top: coords?.top ?? -9999,
        zIndex: SQL_TOOLBAR_POPOVER_Z_INDEX,
        visibility: coords ? "visible" : "hidden",
      }}
    >
      {children}
    </div>,
    document.body,
  );
}

export interface SqlToolbarLeftControlsProps {
  running: boolean;
  autoCommit: boolean;
  inTransaction: boolean;
  supportsManualTxn: boolean;
  onFormat: () => void;
  onCancel: () => void;
  onAutoCommitChange: (autoCommit: boolean) => void;
  onCommit: () => void;
  onRollback: () => void;
  resultsOpen: boolean;
  onToggleResults: () => void;
}

export function SqlToolbarLeftControls({
  running,
  autoCommit,
  inTransaction,
  supportsManualTxn,
  onFormat,
  onCancel,
  onAutoCommitChange,
  onCommit,
  onRollback,
  resultsOpen,
  onToggleResults,
}: SqlToolbarLeftControlsProps) {
  const { t } = useI18n();
  const settingsAnchorRef = useRef<HTMLSpanElement>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const sqlKeywordCase = useSettingsStore((s) => s.sqlKeywordCase);
  const sqlEditorFontFamily = useSettingsStore((s) => s.sqlEditorFontFamily);
  const sqlEditorFontSize = useSettingsStore((s) => s.sqlEditorFontSize);
  const sqlEditorLineHeight = useSettingsStore((s) => s.sqlEditorLineHeight);
  const formatSqlOnSave = useSettingsStore((s) => s.formatSqlOnSave);
  const sqlResultPanelDefaultOpen = useSettingsStore((s) => s.sqlResultPanelDefaultOpen);
  const databaseQueryPageSize = useSettingsStore((s) => s.databaseQueryPageSize);
  const setDatabaseSettings = useSettingsStore((s) => s.setDatabaseSettings);

  return (
    <div className="sql-toolbar-left">
      <Button
        variant="icon"
        size="icon-xs"
        className={resultsOpen ? "sql-toolbar-history is-on" : "sql-toolbar-history"}
        title={
          resultsOpen
            ? t("database.sqlToolbar.hideResults")
            : t("database.sqlToolbar.history")
        }
        aria-label={t("database.sqlToolbar.history")}
        aria-pressed={resultsOpen}
        onClick={onToggleResults}
      >
        <IconClock size={12} />
      </Button>
      <span ref={settingsAnchorRef} className="sql-toolbar-left__anchor">
        <Button
          variant="icon"
          size="icon-xs"
          title={t("database.sqlToolbar.settings")}
          aria-label={t("database.sqlToolbar.settings")}
          aria-expanded={settingsOpen}
          onClick={() => {
            setSettingsOpen((v) => !v);
          }}
        >
          <IconSettings size={12} />
        </Button>
      </span>
      <Button
        variant="icon"
        size="icon-xs"
        className={autoCommit ? "sql-toolbar-txn is-on" : "sql-toolbar-txn is-off"}
        title={
          supportsManualTxn
            ? autoCommit
              ? t("database.sqlToolbar.autoCommitOn")
              : t("database.sqlToolbar.autoCommitOff")
            : t("database.sqlToolbar.autoCommitUnsupported")
        }
        aria-label={t("database.sqlToolbar.autoCommit")}
        aria-pressed={autoCommit}
        disabled={!supportsManualTxn || running}
        onClick={() => onAutoCommitChange(!autoCommit)}
      >
        <span className="sql-toolbar-txn__dot" aria-hidden />
        <span className="sql-toolbar-txn__label">{autoCommit ? "AC" : "TX"}</span>
      </Button>
      {!autoCommit ? (
        <>
          <Button
            variant="icon"
            size="icon-xs"
            title={t("database.sqlToolbar.commit")}
            aria-label={t("database.sqlToolbar.commit")}
            disabled={running || !inTransaction}
            onClick={onCommit}
          >
            <IconCheckCircle size={12} />
          </Button>
          <Button
            variant="icon"
            size="icon-xs"
            title={t("database.sqlToolbar.rollback")}
            aria-label={t("database.sqlToolbar.rollback")}
            disabled={running || !inTransaction}
            onClick={onRollback}
          >
            <IconXCircle size={12} />
          </Button>
        </>
      ) : null}
      <Button
        variant="icon"
        size="icon-xs"
        title={t("database.formatSqlFile")}
        aria-label={t("database.formatSqlFile")}
        disabled={running}
        onClick={onFormat}
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" width="12" height="12" aria-hidden>
          <path d="M2 3.5h12" strokeLinecap="round" />
          <path d="M2 7h8" strokeLinecap="round" />
          <path d="M2 10.5h10" strokeLinecap="round" />
          <path d="M2 14h6" strokeLinecap="round" />
        </svg>
      </Button>
      <Button
        variant="icon"
        size="icon-xs"
        className="sql-toolbar-stop"
        title={t("database.cancelSql")}
        aria-label={t("database.cancelSql")}
        disabled={!running}
        onClick={onCancel}
      >
        <IconStop size={12} />
      </Button>

      <AnchorPopover
        anchorRef={settingsAnchorRef}
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        className="sql-toolbar-popover sql-toolbar-popover--settings"
      >
        <div className="sql-toolbar-popover__title">{t("database.sqlToolbar.settingsTitle")}</div>
        <div className="sql-toolbar-popover__section">{t("database.sqlToolbar.settingsEditor")}</div>
        <label className="sql-toolbar-popover__field">
          <span>{t("database.sqlToolbar.keywordCase")}</span>
          <Select
            value={sqlKeywordCase}
            onChange={(v) => setDatabaseSettings({ sqlKeywordCase: v as "upper" | "lower" })}
            options={[
              { value: "upper", label: t("database.sqlToolbar.keywordUpper") },
              { value: "lower", label: t("database.sqlToolbar.keywordLower") },
            ]}
            panelZIndex={SQL_TOOLBAR_SELECT_Z_INDEX}
          />
        </label>
        <label className="sql-toolbar-popover__field">
          <span>{t("database.sqlToolbar.fontFamily")}</span>
          <input
            className="input"
            value={sqlEditorFontFamily}
            onChange={(e) => {
              setDatabaseSettings({ sqlEditorFontFamily: e.target.value });
              useSettingsStore.getState().setCodeFontMode("custom");
            }}
          />
        </label>
        <label className="sql-toolbar-popover__field">
          <span>{t("database.sqlToolbar.fontSize")}</span>
          <Select
            value={String(sqlEditorFontSize)}
            onChange={(v) =>
              setDatabaseSettings({ sqlEditorFontSize: clampSqlEditorFontSize(Number(v)) })
            }
            options={SQL_EDITOR_FONT_SIZE_OPTIONS.map((n) => ({
              value: String(n),
              label: String(n),
            }))}
            panelZIndex={SQL_TOOLBAR_SELECT_Z_INDEX}
          />
        </label>
        <label className="sql-toolbar-popover__field">
          <span>{t("database.sqlToolbar.lineHeight")}</span>
          <Select
            value={String(sqlEditorLineHeight)}
            onChange={(v) =>
              setDatabaseSettings({ sqlEditorLineHeight: clampSqlEditorLineHeight(Number(v)) })
            }
            options={SQL_EDITOR_LINE_HEIGHT_OPTIONS.map((n) => ({
              value: String(n),
              label: String(n),
            }))}
            panelZIndex={SQL_TOOLBAR_SELECT_Z_INDEX}
          />
        </label>
        <label className="sql-toolbar-popover__check">
          <input
            type="checkbox"
            checked={formatSqlOnSave}
            onChange={(e) => setDatabaseSettings({ formatSqlOnSave: e.target.checked })}
          />
          <span>{t("database.sqlToolbar.formatOnSave")}</span>
        </label>
        <div className="sql-toolbar-popover__section">{t("database.sqlToolbar.settingsExec")}</div>
        <label className="sql-toolbar-popover__check">
          <input
            type="checkbox"
            checked={sqlResultPanelDefaultOpen}
            onChange={(e) =>
              setDatabaseSettings({ sqlResultPanelDefaultOpen: e.target.checked })
            }
          />
          <span>{t("database.sqlToolbar.resultPanelDefaultOpen")}</span>
        </label>
        <label className="sql-toolbar-popover__field">
          <span>{t("database.sqlToolbar.resultPageSize")}</span>
          <Select
            value={String(databaseQueryPageSize)}
            onChange={(v) =>
              setDatabaseSettings({
                databaseQueryPageSize: clampDatabaseQueryPageSize(Number(v)),
              })
            }
            options={DATABASE_QUERY_PAGE_SIZE_OPTIONS.map((n) => ({
              value: String(n),
              label: String(n),
            }))}
            panelZIndex={SQL_TOOLBAR_SELECT_Z_INDEX}
          />
        </label>
      </AnchorPopover>
    </div>
  );
}
