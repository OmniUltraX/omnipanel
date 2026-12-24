import { useEffect, useRef } from "react";
import { Annotation, EditorState, Compartment, type Extension } from "@codemirror/state";
import {
  EditorView,
  keymap,
  lineNumbers,
  highlightActiveLine,
  drawSelection,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { json } from "@codemirror/lang-json";
import { sql } from "@codemirror/lang-sql";
import { yaml } from "@codemirror/lang-yaml";
import { StreamLanguage } from "@codemirror/language";
import { nginx } from "@codemirror/legacy-modes/mode/nginx";
import { properties } from "@codemirror/legacy-modes/mode/properties";
import { python } from "@codemirror/legacy-modes/mode/python";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { javascript as javascriptLegacy } from "@codemirror/legacy-modes/mode/javascript";
import { xml as xmlLegacy } from "@codemirror/legacy-modes/mode/xml";
import { getSearchHighlightExtension, updateSearchHighlight } from "../../../modules/database/sql/sqlSearchHighlight";
import { getSqlEditorThemeExtensions, isLightTheme } from "../../../modules/database/sql/sqlEditorTheme";
import { attachSqlEditorWheelZoom } from "../../../modules/database/sql/sqlEditorZoom";
import { useSettingsStore } from "../../../stores/settingsStore";
import { resolveCodeFontStack } from "../../../lib/appearanceFonts";
import { restoreDockWindowChromeAfterLayout } from "../../../lib/restoreDockWindowChromeAfterLayout";
import { createEditorSearchExtensions } from "./editorSearch";

/** 程序化同步文档（受控 value），不应触发 onChange / dirty */
const ExternalSync = Annotation.define<boolean>();

/** CodeMirror 文档一律 \n；与磁盘 CRLF 对齐，避免误标 dirty */
export function normalizeEditorNewlines(text: string): string {
  return text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
}

/** MySQL .cnf / .ini 语法高亮（legacy properties 模式，支持 [section]、# 注释与 key= value） */
const iniLanguage = StreamLanguage.define(properties);
/** Nginx / OpenResty 配置语法高亮 */
const nginxLanguage = StreamLanguage.define(nginx);
/** Shell 脚本语法高亮（bash / sh） */
const shellLanguage = StreamLanguage.define(shell);
/** Python 脚本语法高亮 */
const pythonLanguage = StreamLanguage.define(python);
/** 插件 JS 入口高亮（legacy 模式，零新依赖） */
const javascriptLanguage = StreamLanguage.define(javascriptLegacy);
/** 插件 overlay HTML 高亮（xml 模式覆盖标签结构） */
const htmlLanguage = StreamLanguage.define(xmlLegacy);

export type CodeEditorLanguage =
  | "text"
  | "sql"
  | "json"
  | "yaml"
  | "shell"
  | "python"
  | "javascript"
  | "html"
  | "dockerfile"
  | "ini"
  | "nginx";

interface CodeEditorProps {
  value: string;
  onChange: (value: string) => void;
  language?: CodeEditorLanguage;
  readOnly?: boolean;
  /** 搜索高亮关键词（与 ScopedSearch 联动，由父组件传入） */
  highlightQuery?: string;
  height?: number | string;
  className?: string;
}

function languageExtension(language: CodeEditorLanguage): Extension {
  switch (language) {
    case "sql":
      return sql();
    case "json":
      return json();
    case "yaml":
      return yaml();
    case "ini":
      return iniLanguage;
    case "nginx":
      return nginxLanguage;
    case "shell":
      return shellLanguage;
    case "python":
      return pythonLanguage;
    case "javascript":
      return javascriptLanguage;
    case "html":
      return htmlLanguage;
    default:
      return [];
  }
}

function languageFromFilePath(filePath: string | null | undefined): CodeEditorLanguage {
  if (!filePath) return "text";
  if (filePath.endsWith(".sql")) return "sql";
  if (filePath.endsWith(".json")) return "json";
  if (filePath.endsWith(".cnf") || filePath.endsWith(".ini")) {
    return "ini";
  }
  if (filePath.endsWith(".conf") || /(^|[/\\])nginx\.conf$/i.test(filePath)) {
    return "nginx";
  }
  if (filePath.endsWith(".yaml") || filePath.endsWith(".yml")) return "yaml";
  if (filePath.endsWith(".sh")) return "shell";
  if (filePath.endsWith(".py")) return "python";
  if (filePath.endsWith(".js") || filePath.endsWith(".mjs")) return "javascript";
  if (filePath.endsWith(".html") || filePath.endsWith(".htm")) return "html";
  if (filePath.endsWith(".svg") || filePath.endsWith(".xml")) return "html";
  return "dockerfile";
}

export function codeEditorLanguageFromPath(filePath: string): CodeEditorLanguage {
  return languageFromFilePath(filePath);
}

/** 轻量 CodeMirror 编辑器，复用 SQL 编辑器的主题与字体设置 */
export function CodeEditor({
  value,
  onChange,
  language = "text",
  readOnly = false,
  highlightQuery = "",
  height = "100%",
  className,
}: CodeEditorProps) {
  const sqlEditorFontFamily = useSettingsStore((s) => s.sqlEditorFontFamily);
  const codeFontMode = useSettingsStore((s) => s.codeFontMode);
  const monoFontFamily = useSettingsStore((s) => s.monoFontFamily);
  const sqlEditorFontSize = useSettingsStore((s) => s.sqlEditorFontSize);
  const sqlEditorLineHeight = useSettingsStore((s) => s.sqlEditorLineHeight);
  const codeFontStack = resolveCodeFontStack({ codeFontMode, sqlEditorFontFamily, monoFontFamily });

  const containerRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onChange);
  const normalizedValue = normalizeEditorNewlines(value);
  const valueRef = useRef(normalizedValue);
  const languageRef = useRef(language);
  const themeCompartment = useRef(new Compartment());
  const readOnlyCompartment = useRef(new Compartment());
  const languageCompartment = useRef(new Compartment());

  onChangeRef.current = onChange;
  valueRef.current = normalizedValue;
  languageRef.current = language;

  useEffect(() => {
    if (!containerRef.current) return;

    const extensions: Extension[] = [
      lineNumbers(),
      highlightActiveLine(),
      drawSelection(),
      history(),
      EditorState.tabSize.of(2),
      languageCompartment.current.of(languageExtension(languageRef.current)),
      EditorView.lineWrapping,
      keymap.of([...defaultKeymap, ...historyKeymap]),
      ...createEditorSearchExtensions(),
      themeCompartment.current.of(
        getSqlEditorThemeExtensions(isLightTheme(), {
          fontFamily: codeFontStack,
          fontSize: sqlEditorFontSize,
          lineHeight: sqlEditorLineHeight,
        }),
      ),
      readOnlyCompartment.current.of(EditorState.readOnly.of(readOnly)),
      EditorView.updateListener.of((update) => {
        if (!update.docChanged) return;
        // 忽略受控同步 / 非用户输入导致的文档变更，避免误报 dirty
        if (update.transactions.every((tr) => tr.annotation(ExternalSync))) return;
        const next = update.state.doc.toString();
        if (next !== valueRef.current) {
          valueRef.current = next;
          onChangeRef.current(next);
        }
      }),
      getSearchHighlightExtension(),
    ];

    const view = new EditorView({
      state: EditorState.create({ doc: normalizedValue, extensions }),
      parent: containerRef.current,
    });
    viewRef.current = view;

    const detachZoom = attachSqlEditorWheelZoom(containerRef.current);

    return () => {
      detachZoom();
      view.destroy();
      viewRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- mount once
  }, []);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: languageCompartment.current.reconfigure(languageExtension(language)),
    });
  }, [language]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current !== normalizedValue) {
      valueRef.current = normalizedValue;
      view.dispatch({
        changes: { from: 0, to: current.length, insert: normalizedValue },
        annotations: ExternalSync.of(true),
      });
    }
  }, [normalizedValue]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: readOnlyCompartment.current.reconfigure(EditorState.readOnly.of(readOnly)),
    });
  }, [readOnly]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    updateSearchHighlight(view, highlightQuery);
  }, [value, highlightQuery]);

  useEffect(() => {
    const observer = new MutationObserver(() => {
      const view = viewRef.current;
      if (!view) return;
      view.dispatch({
        effects: themeCompartment.current.reconfigure(
          getSqlEditorThemeExtensions(isLightTheme(), {
            fontFamily: codeFontStack,
            fontSize: sqlEditorFontSize,
            lineHeight: sqlEditorLineHeight,
          }),
        ),
      });
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => observer.disconnect();
  }, [codeFontStack, sqlEditorFontSize, sqlEditorLineHeight]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: themeCompartment.current.reconfigure(
        getSqlEditorThemeExtensions(isLightTheme(), {
          fontFamily: codeFontStack,
          fontSize: sqlEditorFontSize,
          lineHeight: sqlEditorLineHeight,
        }),
      ),
    });
    restoreDockWindowChromeAfterLayout("database");
  }, [codeFontStack, sqlEditorFontSize, sqlEditorLineHeight]);

  return (
    <div
      className={className ? `code-editor ${className}` : "code-editor"}
      style={{ height, minHeight: 0, overflow: "hidden" }}
    >
      <div ref={containerRef} className="code-editor__host" style={{ height: "100%" }} />
    </div>
  );
}

