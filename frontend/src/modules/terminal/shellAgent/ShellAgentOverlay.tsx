import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useI18n } from "../../../i18n";
import { UserQuestionForm } from "../../../components/ai/UserQuestionForm";
import type { UserQuestionFormData } from "../../../lib/ai/aiMessageParts";
import {
  EMPTY_TERMINAL_BLOCKS,
  isAiThreadMessage,
  useBlocksStore,
  type AiThreadToolCall,
} from "../../../stores/blocksStore";
import { getResolvedAiThread } from "../aiThreadBridge";
import {
  approveInlineTerminalTool,
  rejectInlineTerminalTool,
} from "../inlineToolBridge";
import { collectDisplayToolCalls, collectInlineTerminalToolCalls, hasUnshownDisplayTool, pickLiveStripTools, selectThreadForInlineTools } from "../inlineTerminalTool";
import { shouldHandleConfirmEnter } from "../passthroughAi/confirmEnterHotkey";
import { getXterm } from "../xtermRegistry";
import {
  cancelShellAgent,
  notifyShellAgentAfterDisplayTools,
  notifyShellAgentDisplayTool,
  notifyShellAgentPromoteToFinal,
  onShellAgentCardFitStable,
} from "./loop";
import {
  fitShellAgentCardToContent,
  getShellAgentGeometry,
  minCardRowsFor,
  relayoutShellAgentCard,
  shieldShellAgentDecorationPointer,
  subscribeShellAgentGeometry,
  SHELL_AGENT_PORTAL_HOST_CLASS,
} from "./shellAgentGeometry";
import { hasDomTextSelection } from "../terminalTextSelection";
import { useShellAgentStore } from "./shellAgentStore";
import { ShellAgentMarkdown } from "./ShellAgentMarkdown";
import {
  lastThinkingLine,
  mergeThinkingText,
  readFrozenThinkingFromCard,
  setShellAgentLastCmd,
  setShellAgentThinkingFull,
  clearShellAgentThinkingFull,
  getArchivedDisplayToolIds,
  getLastFrozenThinking,
  getShellAgentThinkingFull,
  isSameAsLastFrozenThinking,
  appendLastFrozenThinkingFragment,
  formatShellAgentToolResult,
} from "./thinkingCache";
import {
  assistantNoteForTool,
  currentTurnResultText,
  currentTurnThinkingText,
  isPendingTurnThread,
  scopeThreadToQuery,
  toolBoundaryLeftoverFragment,
  toolHasPriorInTurn,
} from "./threadTurnText";

function findAskFormInThread(
  thread: ReturnType<typeof getResolvedAiThread>,
  formId: string | null,
): UserQuestionFormData | null {
  if (!formId) return null;
  for (const item of thread) {
    if (!isAiThreadMessage(item)) continue;
    for (const part of item.parts ?? []) {
      if (part.type === "user-question" && part.form.formId === formId) {
        return part.form;
      }
    }
  }
  // fallback：最近一条 pending
  for (let i = thread.length - 1; i >= 0; i -= 1) {
    const item = thread[i]!;
    if (!isAiThreadMessage(item)) continue;
    for (const part of item.parts ?? []) {
      if (part.type === "user-question" && part.form.status === "pending") {
        return part.form;
      }
    }
  }
  return null;
}

type ShellAgentOverlayProps = {
  sessionId: string;
  promptSymbol?: string;
};

/** 仅思考 / 工具长内容用浮窗；锚定在展开按钮旁，非右下角 */
type FloatAnchor = {
  top: number;
  left: number;
  bottom: number;
  right: number;
  width: number;
};

type DetailFloat =
  | { kind: "thinking"; anchor: FloatAnchor; fullText?: string }
  | {
      kind: "tool";
      toolId: string;
      anchor: FloatAnchor;
      /** 冻结确认卡等无 thread 项时的命令兜底 */
      commandFallback?: string;
      /** 冻结确认卡上的执行结果（同意时还没有，执行完再盖） */
      resultFallback?: string;
    }
  | null;

function readAnchorRect(el: Element | null): FloatAnchor {
  const r = el?.getBoundingClientRect();
  if (!r) {
    return {
      top: 80,
      left: 24,
      bottom: 120,
      right: 320,
      width: 296,
    };
  }
  return {
    top: r.top,
    left: r.left,
    bottom: r.bottom,
    right: r.right,
    width: r.width,
  };
}

/** 同一锚点再点一次则关闭，否则打开/切换 */
function toggleDetailFloat(
  prev: DetailFloat,
  next: NonNullable<DetailFloat>,
): DetailFloat {
  if (!prev) return next;
  if (prev.kind !== next.kind) return next;
  if (prev.kind === "thinking" && next.kind === "thinking") return null;
  if (
    prev.kind === "tool" &&
    next.kind === "tool" &&
    prev.toolId === next.toolId
  ) {
    return null;
  }
  return next;
}

/**
 * 当前轮工具条：跑命令不进这里（确认卡已替代）。
 * 已冻进 scrollback 的工具不再画到活卡上，否则 search 会重复、把 fetch 挤出 2 行槽。
 */
function resolveStripTools(
  toolCalls: AiThreadToolCall[],
  archivedIds: ReadonlySet<string>,
): AiThreadToolCall[] {
  return pickLiveStripTools(toolCalls, archivedIds);
}

/** 浮窗贴在锚点下方，必要时翻到上方，并夹在视口内 */
function floatStyleFromAnchor(anchor: FloatAnchor): CSSProperties {
  const gap = 6;
  const maxW = Math.min(440, window.innerWidth - 16);
  const maxH = Math.min(window.innerHeight * 0.5, 420);
  let left = anchor.left;
  if (left + maxW > window.innerWidth - 8) {
    left = Math.max(8, window.innerWidth - 8 - maxW);
  }
  left = Math.max(8, left);

  const spaceBelow = window.innerHeight - anchor.bottom - gap - 8;
  const placeAbove = spaceBelow < 160 && anchor.top > spaceBelow;
  if (placeAbove) {
    return {
      position: "fixed",
      left,
      bottom: window.innerHeight - anchor.top + gap,
      width: Math.max(anchor.width, Math.min(maxW, 360)),
      maxWidth: maxW,
      maxHeight: Math.min(maxH, anchor.top - gap - 8),
      zIndex: 45,
    };
  }
  return {
    position: "fixed",
    left,
    top: anchor.bottom + gap,
    width: Math.max(anchor.width, Math.min(maxW, 360)),
    maxWidth: maxW,
    maxHeight: Math.min(maxH, spaceBelow),
    zIndex: 45,
  };
}

function syncShellAgentThemeVars(el: HTMLElement): void {
  const cs = getComputedStyle(document.documentElement);
  const keys = [
    "--bg",
    "--bg-deeper",
    "--surface",
    "--surface-hover",
    "--fg",
    "--fg-2",
    "--muted",
    "--meta",
    "--border",
    "--border-soft",
    "--accent",
    "--accent-hover",
    "--accent-soft",
    "--accent-fg",
    "--success",
    "--warn",
    "--danger",
    "--danger-soft",
    "--font-mono",
    "--r-sm",
    "--motion-fast",
  ];
  for (const key of keys) {
    const value = cs.getPropertyValue(key).trim();
    if (value) el.style.setProperty(key, value);
  }
}

function ensurePortalHost(
  decoEl: HTMLElement,
  opts?: { grow?: boolean; scrollable?: boolean; reuse?: HTMLElement | null },
): HTMLElement {
  let host = decoEl.querySelector(
    `:scope > .${SHELL_AGENT_PORTAL_HOST_CLASS}`,
  ) as HTMLElement | null;
  const reuse = opts?.reuse;
  if (!host && reuse?.parentElement === decoEl) {
    host = reuse;
  }
  if (!host && reuse?.classList.contains(SHELL_AGENT_PORTAL_HOST_CLASS)) {
    // xterm 刷新有时会清掉 decoration 子节点；把同一 host 挂回去，禁止新建触发 setState 环
    host = reuse;
    decoEl.appendChild(host);
  }
  if (!host) {
    host = document.createElement("div");
    host.className = SHELL_AGENT_PORTAL_HOST_CLASS;
    decoEl.replaceChildren(host);
  }
  const grow = Boolean(opts?.grow);
  const scrollable = Boolean(opts?.scrollable);
  // xterm decoration 有时不继承 html 主题变量，显式同步避免深色主题下白底
  syncShellAgentThemeVars(decoEl);
  syncShellAgentThemeVars(host);
  host.style.pointerEvents = "auto";
  host.style.boxSizing = "border-box";
  host.style.width = "100%";
  host.style.minHeight = "0";
  host.style.textAlign = "left";
  host.style.display = "flex";
  host.style.flexDirection = "column";
  host.style.justifyContent = "flex-start";
  host.style.alignItems = "flex-start";
  host.style.padding = "0";
  host.style.margin = "0";
  // final 结果卡需随内容增高；ask 卡触顶后卡内滚动；其它矮卡锁在 decoration 高度内
  if (grow) {
    host.style.height = "auto";
    host.style.maxHeight = "none";
    host.style.overflow = "visible";
    host.onwheel = null;
  } else if (scrollable) {
    host.style.height = "100%";
    host.style.maxHeight = "100%";
    host.style.overflowX = "hidden";
    host.style.overflowY = "auto";
    host.style.overscrollBehavior = "contain";
    host.onwheel = (e) => {
      e.stopPropagation();
    };
  } else {
    host.style.height = "100%";
    host.style.maxHeight = "100%";
    host.style.overflow = "hidden";
    host.onwheel = null;
  }
  return host;
}

function resolveToolCommand(item: AiThreadToolCall): string {
  const direct = item.command?.trim();
  if (direct) return direct;
  try {
    const parsed = JSON.parse(item.args) as { command?: string };
    if (typeof parsed.command === "string") return parsed.command.trim();
  } catch {
    // ignore
  }
  return "";
}

function shortAssistantNote(text: string, max = 480): string {
  return text
    .split(/\n+/)
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith("```") && !l.startsWith("#"))
    .slice(0, 8)
    .join(" ")
    .slice(0, max);
}

function isDangerRisk(level: AiThreadToolCall["riskLevel"] | undefined): boolean {
  return level === "high" || level === "critical";
}

function measurePartHeight(el: HTMLElement): number {
  const interpret = el.querySelector<HTMLElement>(".term-shell-agent-card__interpret");
  if (interpret) {
    const md = interpret.querySelector<HTMLElement>(".term-shell-agent-md");
    const footer = el.querySelector<HTMLElement>(".term-shell-agent-card__footer");
    const cs = getComputedStyle(el);
    const padY =
      (Number.parseFloat(cs.paddingTop) || 0) + (Number.parseFloat(cs.paddingBottom) || 0);
    const borderY =
      (Number.parseFloat(cs.borderTopWidth) || 0) +
      (Number.parseFloat(cs.borderBottomWidth) || 0);
    const gap = Number.parseFloat(cs.rowGap || cs.gap) || 0;
    const extras = (footer ? footer.scrollHeight + gap : 0) + padY + borderY;
    if (md) {
      // scrollHeight 在 max-height:100% 下至少等于撑满的 decoration，
      // 解读变短后测高仍是旧占位，卡会留一块空白。按内容盒高。
      try {
        const range = document.createRange();
        range.selectNodeContents(md);
        const h = range.getBoundingClientRect().height;
        range.detach();
        if (h > 0) return Math.ceil(h) + extras;
      } catch {
        // ignore
      }
      return md.scrollHeight + extras;
    }
    // 尚无 markdown：按一行占位。禁止把 flex 撑满的视口高度当成内容高度
    return 28 + extras;
  }
  // portal 锁了 overflow:hidden 时 getBoundingClientRect 是裁切高度，
  // 必须用 scrollHeight 才能把确认卡撑到按钮不被裁掉。
  // 上下 margin 不在 scrollHeight 里，漏掉的话底边框仍会贴着裁切线。
  const cs = getComputedStyle(el);
  const marginY =
    (Number.parseFloat(cs.marginTop) || 0) + (Number.parseFloat(cs.marginBottom) || 0);
  return (
    Math.max(el.scrollHeight, el.offsetHeight, el.getBoundingClientRect().height) + marginY
  );
}

function measureShellAgentCardHeight(container: HTMLElement): number {
  const parts = container.querySelectorAll<HTMLElement>(
    ".term-shell-agent-card, .term-shell-agent-tool",
  );
  if (parts.length === 0) {
    return Math.ceil(
      Math.max(container.scrollHeight, container.getBoundingClientRect().height),
    );
  }
  let total = 0;
  for (const el of parts) {
    total += measurePartHeight(el);
  }
  if (parts.length > 1) total += (parts.length - 1) * 4;
  return Math.ceil(total);
}

function toolStatusLabel(
  status: AiThreadToolCall["status"],
  t: (key: string) => string,
): string {
  switch (status) {
    case "pending":
      return t("terminal.shellAgent.awaitingApproval");
    case "running":
      return t("terminal.shellAgent.executing");
    case "completed":
      return t("terminal.shellAgent.toolDone");
    case "rejected":
      return t("terminal.shellAgent.rejected");
    case "failed":
      return t("terminal.shellAgent.failed");
    default:
      return status;
  }
}

/**
 * 直通 Shell Agent：流内 xterm decoration + portal；
 * 正文紧凑预览，完整思考/工具/解读点开弹窗查看。
 */
export function ShellAgentOverlay({ sessionId }: ShellAgentOverlayProps) {
  const { t } = useI18n();
  const agent = useShellAgentStore((s) => s.bySession[sessionId] ?? null);
  const blocks = useBlocksStore((s) => s.blocks[sessionId] ?? EMPTY_TERMINAL_BLOCKS);
  const [geoVersion, setGeoVersion] = useState(0);
  const [decoEl, setDecoEl] = useState<HTMLElement | null>(null);
  const portalHostRef = useRef<HTMLElement | null>(null);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [detail, setDetail] = useState<DetailFloat>(null);
  const measureRef = useRef<HTMLDivElement | null>(null);
  const floatRef = useRef<HTMLDivElement | null>(null);
  const editRef = useRef<HTMLTextAreaElement | null>(null);
  const approveBtnRef = useRef<HTMLButtonElement | null>(null);

  const geoSnapRef = useRef("");
  useEffect(() => {
    let raf = 0;
    let pendingSnap = "";
    const unsub = subscribeShellAgentGeometry((sid) => {
      if (sid !== sessionId) return;
      const g = getShellAgentGeometry(sessionId);
      const snap = `${g?.version ?? ""}|${g?.cardKind ?? ""}|${g?.rows ?? ""}|${g?.anchorLine ?? ""}|${g?.mode ?? ""}`;
      if (geoSnapRef.current === snap) return;
      // 钉卡会在 effect 里同步改几何。当场 setState 会让 effect 再跑，
      // 嵌套超过约 50 次就是 Maximum update depth。拖到下一帧再提交。
      pendingSnap = snap;
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        if (!pendingSnap || geoSnapRef.current === pendingSnap) return;
        geoSnapRef.current = pendingSnap;
        setGeoVersion((v) => v + 1);
      });
    });
    return () => {
      unsub();
      if (raf) cancelAnimationFrame(raf);
    };
  }, [sessionId]);

  const geometry = useMemo(
    () => getShellAgentGeometry(sessionId),
    // geoVersion 驱动重读
    [sessionId, geoVersion],
  );

  useLayoutEffect(() => {
    const deco = geometry?.decoration ?? null;
    const inline =
      Boolean(deco) && geometry?.mode === "inline" && Boolean(geometry?.cardKind);
    const isAsk = geometry?.cardKind === "ask";
    // final 禁止 grow+overflow:visible：超高内容会被终端视口裁掉，并盖住卡下 PS>。
    const scrollable = isAsk;

    if (!inline || !deco) {
      portalHostRef.current = null;
      setDecoEl((prev) => (prev === null ? prev : null));
      return;
    }

    let cancelled = false;
    let renderDisposable: { dispose: () => void } | null = null;

    const attach = (el: HTMLElement) => {
      if (cancelled) return;
      el.style.pointerEvents = "auto";
      el.style.boxSizing = "border-box";
      el.dataset.shellAgentDecoDisplay = "flex";
      el.style.display = "flex";
      el.style.flexDirection = "column";
      el.style.justifyContent = "flex-start";
      el.style.alignItems = "stretch";
      el.style.padding = "0";
      el.style.margin = "0";
      // 不要 height:100%：会盖过 xterm 按 rows 设的像素高，从 marker 撑满整个终端
      el.style.minHeight = "0";
      el.style.overflow = "hidden";
      shieldShellAgentDecorationPointer(el, getXterm(sessionId));
      const host = ensurePortalHost(el, {
        grow: false,
        scrollable,
        reuse: portalHostRef.current,
      });
      portalHostRef.current = host;
      // xterm 每次视口刷新都会 onRender；同一 host 禁止 setState，否则 portal 改 DOM 再触发刷新死循环
      setDecoEl((prev) => (prev === host ? prev : host));
    };

    const frame = requestAnimationFrame(() => {
      if (cancelled) return;
      if (deco.element) attach(deco.element);
    });
    // 元素未就绪时等第一次 onRender；之后只补样式 / 重挂 host，不再为同一 decoration 反复 setState
    renderDisposable = deco.onRender(attach);

    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      renderDisposable?.dispose();
    };
  }, [geometry?.decoration, geometry?.mode, geometry?.cardKind, sessionId]);

  // 历史冻结卡也可能没有 pointer shield（热更新 / 旧快照）；按会话扫一遍补上
  useEffect(() => {
    const term = getXterm(sessionId);
    const root = term?.element;
    if (!root) return;
    root.querySelectorAll(".term-shell-agent-deco-card").forEach((node) => {
      if (node instanceof HTMLElement) {
        shieldShellAgentDecorationPointer(node, term);
      }
    });
  }, [sessionId, geoVersion]);

  useEffect(() => {
    const term = getXterm(sessionId);
    if (!term) return;
    const disposable = term.onResize(() => relayoutShellAgentCard(sessionId));
    return () => disposable.dispose();
  }, [sessionId]);

  const blockId = useMemo(() => {
    if (!agent || agent.phase === "cancelled") return null;
    if (!agent.blockId) return null;
    const hit = blocks.find((b) => b.id === agent.blockId && b.kind === "ai");
    return hit?.id ?? null;
  }, [agent, blocks]);

  const thread = useMemo(() => {
    if (!blockId) return [];
    const block = blocks.find((b) => b.id === blockId);
    if (!block) return [];
    return getResolvedAiThread(block);
  }, [blockId, blocks]);

  const turnThread = useMemo(
    () => scopeThreadToQuery(thread, geometry?.query),
    [thread, geometry?.query],
  );

  const scopedThread = useMemo(
    () => selectThreadForInlineTools(thread, turnThread),
    [thread, turnThread],
  );

  const execTools = useMemo(
    () => collectInlineTerminalToolCalls(scopedThread),
    [scopedThread],
  );

  const displayTools = useMemo(
    () => collectDisplayToolCalls(scopedThread),
    [scopedThread],
  );

  const archivedToolIdsKey = [...getArchivedDisplayToolIds(sessionId)].sort().join(",");
  const stripTools = useMemo(
    () => resolveStripTools(displayTools, getArchivedDisplayToolIds(sessionId)),
    [displayTools, sessionId, archivedToolIdsKey],
  );

  const phase = agent?.phase ?? "idle";
  const phaseRef = useRef(phase);
  phaseRef.current = phase;

  const interpretRaw = useMemo(() => currentTurnResultText(turnThread), [turnThread]);
  const [latchedInterpret, setLatchedInterpret] = useState("");
  const [latchedThinking, setLatchedThinking] = useState("");
  const pinSigRef = useRef("");
  const afterToolsSigRef = useRef("");
  const promotedSlotRef = useRef("");
  const cardKindRef = useRef(geometry?.cardKind);

  useEffect(() => {
    pinSigRef.current = "";
    afterToolsSigRef.current = "";
    promotedSlotRef.current = "";
    cardKindRef.current = undefined;
    setLatchedInterpret("");
    setLatchedThinking("");
    clearShellAgentThinkingFull(sessionId);
  }, [sessionId, geometry?.query]);

  useEffect(() => {
    const prev = cardKindRef.current;
    cardKindRef.current = geometry?.cardKind;
    // 只在「进入」思考卡时清预览。锚点变化（重钉同一张卡）不能清，
    // 否则 latch 写回会再次触发升级，和重锚对打。
    if (geometry?.cardKind === "thinking" && prev !== "thinking") {
      setLatchedThinking((p) => (p ? "" : p));
    }
  }, [geometry?.cardKind]);

  useEffect(() => {
    if (!interpretRaw.trim()) return;
    setLatchedInterpret((prev) => {
      const next = mergeThinkingText(prev, interpretRaw);
      return next === prev ? prev : next;
    });
  }, [interpretRaw]);

  const interpretText = latchedInterpret.trim()
    ? mergeThinkingText(latchedInterpret, interpretRaw)
    : interpretRaw;

  const turnPending = isPendingTurnThread(turnThread);
  const pendingTool = execTools.find((tc) => tc.status === "pending") ?? null;
  const pendingDesc = useMemo(() => {
    if (toolHasPriorInTurn(turnThread, pendingTool?.id ?? null)) return "";
    return shortAssistantNote(assistantNoteForTool(turnThread, pendingTool?.id ?? null), 280);
  }, [turnThread, pendingTool?.id]);

  const displayToolsBusy = displayTools.some(
    (tc) => tc.status === "pending" || tc.status === "running",
  );

  const showFinal = geometry?.cardKind === "final";

  const displayToolIdsKey = useMemo(
    () =>
      displayTools
        .filter((tc) => tc.status !== "rejected")
        .map((tc) => `${tc.id}:${tc.status}`)
        .join(","),
    [displayTools],
  );
  const stripToolIdsKey = useMemo(
    () => stripTools.map((t) => `${t.id}:${t.status}`).join(","),
    [stripTools],
  );
  const thinkingFull = useMemo(() => currentTurnThinkingText(turnThread), [turnThread]);

  useEffect(() => {
    if (geometry?.cardKind !== "thinking") {
      if (geometry?.cardKind !== "final") promotedSlotRef.current = "";
      return;
    }
    if (pendingTool) return;
    // 仅当搜索等工具仍在跑时挡住思考→结果；已完成的工具条不能让思考卡卡死
    if (displayToolsBusy) return;
    if (hasUnshownDisplayTool(displayTools, getArchivedDisplayToolIds(sessionId))) {
      return;
    }
    // 只用本轮结果正文。上一轮 latch 会把空思考卡误升成「正在理解意图」结果卡。
    if (!interpretRaw.trim()) {
      promotedSlotRef.current = "";
      return;
    }
    const thinkingText =
      mergeThinkingText(latchedThinking, thinkingFull).trim() ||
      getShellAgentThinkingFull(sessionId).trim();
    // 最后一轮必须先有思考正文再升结果，否则会把思考卡同槽换成结果卡
    if (!thinkingText) return;
    // 读 ref：after-tools 会 setPhase("observing")。phase 若留在依赖里，
    // 这次 setState 会把本 effect 再跑一遍，和重锚对打。
    const phaseNow = phaseRef.current;
    if (
      phaseNow !== "streaming" &&
      phaseNow !== "observing" &&
      phaseNow !== "awaiting_approval"
    ) {
      return;
    }
    // 不把锚点放进签名：升级会重锚，锚点一变又会再升级。
    if (promotedSlotRef.current === "done") return;
    promotedSlotRef.current = "done";
    setShellAgentThinkingFull(sessionId, thinkingText);
    notifyShellAgentPromoteToFinal(sessionId);
  }, [
    geometry?.cardKind,
    interpretRaw,
    sessionId,
    pendingTool?.id,
    displayToolsBusy,
    displayToolIdsKey,
    archivedToolIdsKey,
    thinkingFull,
  ]);
  const leftoverFragment = useMemo(
    () => toolBoundaryLeftoverFragment(turnThread),
    [turnThread],
  );
  const thinkingToFreezeRef = useRef("");
  thinkingToFreezeRef.current = mergeThinkingText(latchedThinking, thinkingFull);

  useEffect(() => {
    if (geometry?.cardKind !== "thinking") return;
    if (!thinkingFull) return;
    setLatchedThinking((prev) => {
      const next = mergeThinkingText(prev, thinkingFull);
      return next === prev ? prev : next;
    });
    setShellAgentThinkingFull(sessionId, thinkingFull);
  }, [sessionId, thinkingFull, geometry?.cardKind]);

  useEffect(() => {
    if (pendingTool) return;
    if (geometry?.cardKind === "ask") return;
    if (turnPending) return;
    const archived = getArchivedDisplayToolIds(sessionId);
    if (geometry?.cardKind !== "thinking" && geometry?.cardKind !== "final" && geometry?.cardKind !== "cmd") {
      if (!hasUnshownDisplayTool(displayTools, archived)) return;
      const incomingIds = displayTools
        .filter((tc) => tc.status !== "rejected" && !archived.has(tc.id))
        .map((tc) => tc.id)
        .join(",");
      const pinSig = `idle|${incomingIds}`;
      if (pinSigRef.current === pinSig) return;
      if (notifyShellAgentDisplayTool(sessionId)) pinSigRef.current = pinSig;
      return;
    }
    const incomingIds = displayTools
      .filter((tc) => tc.status !== "rejected" && !archived.has(tc.id))
      .map((tc) => tc.id)
      .join(",");
    const pinSig = `${geometry.cardKind}|${incomingIds}|${stripToolIdsKey}`;
    const pin = () => {
      if (pinSigRef.current === pinSig) return;
      const text = thinkingToFreezeRef.current;
      if (text.trim()) setShellAgentThinkingFull(sessionId, text);
      if (notifyShellAgentDisplayTool(sessionId)) pinSigRef.current = pinSig;
    };
    if (geometry?.cardKind === "thinking" || geometry?.cardKind === "final") {
      if (!hasUnshownDisplayTool(displayTools, archived)) return;
      // 空占位就冻 = 正文丢失，思考会跑到 search 后面那张卡。必须先写上再钉。
      // final 空占位（误升）同样等思考，不能直接钉 search。
      if (
        !thinkingToFreezeRef.current.trim() &&
        !getLastFrozenThinking(sessionId) &&
        (geometry.cardKind === "thinking" || !interpretRaw.trim())
      ) {
        return;
      }
      if (displayToolsBusy) {
        const wait = window.setTimeout(pin, 80);
        return () => window.clearTimeout(wait);
      }
      pin();
      return;
    }
    const shownIds = new Set(stripTools.map((t) => t.id));
    if (!hasUnshownDisplayTool(displayTools, archived, shownIds)) return;
    const shownBusy = stripTools.some(
      (t) => t.status === "pending" || t.status === "running",
    );
    if (shownBusy) return;
    if (pinSigRef.current === pinSig) return;
    if (notifyShellAgentDisplayTool(sessionId)) pinSigRef.current = pinSig;
  }, [
    geometry?.cardKind,
    pendingTool?.id,
    displayToolsBusy,
    displayToolIdsKey,
    stripToolIdsKey,
    archivedToolIdsKey,
    sessionId,
    turnPending,
    thinkingFull,
    interpretRaw,
  ]);

  useEffect(() => {
    if (!leftoverFragment) return;
    const root = getXterm(sessionId)?.element;
    if (!root) return;
    appendLastFrozenThinkingFragment(sessionId, root, leftoverFragment);
  }, [leftoverFragment, sessionId, geometry?.cardKind]);

  useEffect(() => {
    if (geometry?.cardKind !== "cmd") return;
    if (pendingTool) return;
    if (displayTools.length === 0) return;
    if (displayToolsBusy) return;
    const shownIds = new Set(stripTools.map((t) => t.id));
    if (hasUnshownDisplayTool(displayTools, getArchivedDisplayToolIds(sessionId), shownIds)) {
      return;
    }
    const thinkingIsFresh =
      Boolean(thinkingFull.trim()) &&
      !isSameAsLastFrozenThinking(sessionId, thinkingFull);
    const hasResult = Boolean(interpretText.trim());
    // 用是否「有新思考/结果」而不是全文：token 变长不得反复钉卡
    const sig = `${shownIds.size}|${displayToolIdsKey}|${thinkingIsFresh}|${hasResult}`;
    if (afterToolsSigRef.current === sig) return;
    afterToolsSigRef.current = sig;
    // 工具条一完成：有新思考/结果才离开；否则留在条上接下一条工具
    notifyShellAgentAfterDisplayTools(sessionId);
  }, [
    geometry?.cardKind,
    pendingTool?.id,
    displayTools.length,
    displayToolsBusy,
    displayToolIdsKey,
    stripToolIdsKey,
    archivedToolIdsKey,
    thinkingFull,
    interpretText,
    sessionId,
  ]);

  const displayThinking = mergeThinkingText(latchedThinking, thinkingFull);

  /** 卡面预览只刷最后一行；展开 / 归档用 displayThinking 全文 */
  const thinkingPreviewLine = useMemo(
    () => lastThinkingLine(displayThinking),
    [displayThinking],
  );

  useEffect(() => {
    if (!pendingTool) return;
    setShellAgentLastCmd(sessionId, {
      command: resolveToolCommand(pendingTool),
      toolName: pendingTool.toolName,
      toolId: pendingTool.id,
      description: pendingDesc,
    });
  }, [
    sessionId,
    pendingTool?.id,
    pendingTool?.args,
    pendingTool?.command,
    pendingDesc,
  ]);

  // 冻结在 scrollback 的思考完成 / 已同意确认卡 / 工具条：委托点击展开
  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      const target = e.target;
      if (!(target instanceof Element)) return;

      // 拖选正文后不要抢展开浮层；按钮 / 展开控件仍可点
      const isActionClick = Boolean(
        target.closest("button") ||
          target.closest("[data-shell-agent-expand]") ||
          target.closest(".term-shell-agent-btn"),
      );
      if (!isActionClick && hasDomTextSelection()) return;

      const thinkingCard = target.closest(
        `.term-shell-agent-card[data-shell-agent-frozen-thinking="1"][data-session-id="${sessionId}"]`,
      );
      if (thinkingCard) {
        e.preventDefault();
        e.stopPropagation();
        const full = readFrozenThinkingFromCard(thinkingCard);
        setDetail((prev) =>
          toggleDetailFloat(prev, {
            kind: "thinking",
            anchor: readAnchorRect(thinkingCard),
            fullText: full,
          }),
        );
        return;
      }

      const cmdCard = target.closest(
        `.term-shell-agent-card[data-shell-agent-frozen-cmd="1"][data-session-id="${sessionId}"]`,
      );
      if (cmdCard) {
        e.preventDefault();
        e.stopPropagation();
        const toolId = cmdCard.getAttribute("data-tool-id") || "";
        const command = cmdCard.getAttribute("data-tool-command") || "";
        const result = cmdCard.getAttribute("data-tool-result") || "";
        setDetail((prev) =>
          toggleDetailFloat(prev, {
            kind: "tool",
            toolId: toolId || "__frozen_cmd__",
            anchor: readAnchorRect(cmdCard),
            commandFallback: command,
            resultFallback: result,
          }),
        );
        return;
      }

      const frozenTool = target.closest(
        `[data-shell-agent-frozen-tool="1"][data-session-id="${sessionId}"]`,
      );
      if (frozenTool) {
        e.preventDefault();
        e.stopPropagation();
        const toolId = frozenTool.getAttribute("data-tool-id") || "";
        if (!toolId) return;
        setDetail((prev) =>
          toggleDetailFloat(prev, {
            kind: "tool",
            toolId,
            anchor: readAnchorRect(frozenTool),
          }),
        );
      }
    };
    document.addEventListener("click", onClick, true);
    return () => document.removeEventListener("click", onClick, true);
  }, [sessionId]);

  useEffect(() => {
    setEditing(false);
    setDraft(pendingTool ? resolveToolCommand(pendingTool) : "");
  }, [pendingTool?.id, pendingTool?.status]);

  useEffect(() => {
    if (!editing) return;
    editRef.current?.focus();
  }, [editing]);

  const pendingToolId = pendingTool?.id ?? null;

  useEffect(() => {
    if (!pendingToolId || editing) return;
    const frame = window.requestAnimationFrame(() => {
      approveBtnRef.current?.focus({ preventScroll: true });
    });
    return () => window.cancelAnimationFrame(frame);
  }, [pendingToolId, editing, decoEl]);

  useEffect(() => {
    if (!pendingToolId || !blockId || editing) return;
    if (
      geometry?.cardKind === "thinking" ||
      geometry?.cardKind === "final" ||
      geometry?.cardKind === "ask"
    ) {
      return;
    }
    const onKey = (e: KeyboardEvent) => {
      if (!shouldHandleConfirmEnter(sessionId, e)) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      void approveInlineTerminalTool(blockId, pendingToolId);
    };
    // window 捕获早于 document / xterm textarea，不依赖 xterm 焦点
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [pendingToolId, blockId, editing, sessionId, geometry?.cardKind]);

  // 方案 C：只渲染流内 decoration / 审批·询问 detached；禁止 sticky 兜底与「仅 busy」复活
  const hasThinkingGeo = geometry?.cardKind === "thinking";
  const detached = geometry?.mode === "detached";
  const needsAction =
    phase === "awaiting_approval" || phase === "awaiting_user_input";
  const hasLivePresentation =
    Boolean(geometry?.cardKind) ||
    Boolean(geometry?.decoration) ||
    (detached && needsAction);
  const showOverlay =
    Boolean(agent) && agent?.phase !== "cancelled" && hasLivePresentation;
  const portalHost = decoEl?.isConnected ? decoEl : null;
  const inlineActive = Boolean(
    geometry?.cardKind && portalHost && showOverlay && !detached,
  );
  const showDetachedFallback = detached && showOverlay && needsAction;

  // 浮窗：点外部 / Esc / 终端滚动关闭（无模态遮罩，不挡终端操作）
  useEffect(() => {
    if (!detail) return;
    const onPointer = (e: PointerEvent) => {
      const el = floatRef.current;
      if (!el) return;
      if (e.target instanceof Node && el.contains(e.target)) return;
      // 点在「展开」按钮上由按钮自己 toggle，此处忽略以免抢先关掉又被打开
      if (e.target instanceof Element && e.target.closest("[data-shell-agent-expand]")) {
        return;
      }
      // 冻结卡本体点击也走委托 toggle，勿在此抢关闭
      if (
        e.target instanceof Element &&
        (e.target.closest("[data-shell-agent-frozen-tool]") ||
          e.target.closest("[data-shell-agent-frozen-cmd]") ||
          e.target.closest("[data-shell-agent-frozen-thinking]"))
      ) {
        return;
      }
      setDetail(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setDetail(null);
    };
    const closeOnScroll = () => setDetail(null);
    const term = getXterm(sessionId);
    const scrollDisp = term?.onScroll(closeOnScroll);
    const viewport = term?.element?.querySelector(".xterm-viewport");
    viewport?.addEventListener("scroll", closeOnScroll, { passive: true });
    // 延后绑定，避免打开浮窗的同一次点击立刻关掉
    const timer = window.setTimeout(() => {
      document.addEventListener("pointerdown", onPointer, true);
    }, 0);
    document.addEventListener("keydown", onKey);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("pointerdown", onPointer, true);
      document.removeEventListener("keydown", onKey);
      scrollDisp?.dispose();
      viewport?.removeEventListener("scroll", closeOnScroll);
    };
  }, [detail, sessionId]);

  const fitTextEpoch = `${Math.floor(displayThinking.length / 64)}:${Math.floor(interpretText.length / 64)}:${Math.floor(thinkingPreviewLine.length / 64)}:${Math.floor(pendingDesc.length / 64)}`;

  useLayoutEffect(() => {
    if (!inlineActive) return;

    const container = measureRef.current;
    if (!container) return;

    const isFinal = geometry?.cardKind === "final";
    const isThinking = geometry?.cardKind === "thinking";
    const cmdIsConfirm =
      geometry?.cardKind === "cmd" && Boolean(pendingTool);
    const cmdIsStrip =
      geometry?.cardKind === "cmd" &&
      !pendingTool &&
      displayTools.length > 0;
    const measure = () => {
      // 卡片顶部滚出视口上方时 xterm 会裁切 decoration，此时跳过避免测高异常。
      // 但长卡底部超出视口不应跳过：测高用 portal 内 range/scrollHeight，
      // 不受 xterm 视口影响，且需要 fit 缩掉流式峰值高度，否则卡内底部留白。
      const term = getXterm(sessionId);
      const geo = getShellAgentGeometry(sessionId);
      if (term && geo && geo.mode === "inline" && geo.rows > 0) {
        try {
          const buf = term.buffer.active;
          const viewTop = buf.viewportY;
          const cardTop = geo.anchorLine;
          if (cardTop < viewTop) {
            return;
          }
        } catch {
          // ignore
        }
      }
      const h = measureShellAgentCardHeight(container);
      if (h <= 0) return;
      // 思考卡固定矮占位：禁止按测高扩行。扩出去的 \r\n 冻结后缩不掉，空白会一张张累加。
      if (isThinking) return;
      const capped = h;
      fitShellAgentCardToContent(
        sessionId,
        capped,
        isFinal ? () => onShellAgentCardFitStable(sessionId) : undefined,
        cmdIsConfirm
          ? { minRows: minCardRowsFor("cmd"), padRows: 0 }
          : cmdIsStrip
            ? { minRows: 2, padRows: 0 }
            : undefined,
      );
    };

    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(container);
    for (const el of container.querySelectorAll<HTMLElement>(
      ".term-shell-agent-card, .term-shell-agent-tool",
    )) {
      ro.observe(el);
    }
    return () => ro.disconnect();
  }, [
    inlineActive,
    sessionId,
    geometry?.cardKind,
    // 按长度分桶，而不是整段流式正文。每个 token 都进依赖会让 fit 在 effect 里
    // 反复改几何，再把 React 更新嵌套进下一轮 effect。
    fitTextEpoch,
    pendingTool?.id,
    pendingTool?.status,
    execTools.length,
    displayTools.length,
    stripTools.length,
    editing,
    draft,
    agent?.pendingAskFormId,
  ]);

  const detailTool = useMemo(() => {
    if (detail?.kind !== "tool") return null;
    const fromBlocks = blocks.flatMap((b) =>
      b.kind === "ai" ? getResolvedAiThread(b) : [],
    );
    const pools = [
      ...collectDisplayToolCalls(fromBlocks),
      ...collectInlineTerminalToolCalls(fromBlocks),
      ...displayTools,
      ...execTools,
    ];
    const byId = pools.find((tc) => tc.id === detail.toolId);
    if (byId) return byId;
    const command = detail.commandFallback?.trim();
    if (!command) return null;
    return pools.find((tc) => resolveToolCommand(tc) === command) ?? null;
  }, [detail, blocks, displayTools, execTools]);

  if (!agent || agent.phase === "cancelled") return null;
  if (!showOverlay) return null;

  const cardKind = geometry?.cardKind ?? null;
  const askForm = findAskFormInThread(thread, agent.pendingAskFormId);
  const showAskCard = cardKind === "ask" && Boolean(askForm);
  /** 待确认：独立确认卡（设计 nl-card pending） */
  const showConfirmCard =
    Boolean(pendingTool) &&
    cardKind !== "final" &&
    cardKind !== "ask" &&
    cardKind !== "thinking" &&
    Boolean(blockId);
  /** 当前轮工具条：跑命令不进这里（确认卡已替代） */
  const showToolStrips =
    stripTools.length > 0 &&
    !showConfirmCard &&
    !showAskCard &&
    cardKind === "cmd";

  // 思考卡：仅流内 thinking 槽，不再 sticky 兜底
  const showThinking =
    !showFinal &&
    !showConfirmCard &&
    !showAskCard &&
    (cardKind === "thinking" || hasThinkingGeo);
  const thinkingVisible = showThinking;

  const danger = pendingTool ? isDangerRisk(pendingTool.riskLevel) : false;
  const confirmTool = pendingTool;

  const thinkingStreaming =
    thinkingVisible &&
    cardKind === "thinking" &&
    (phase === "streaming" || phase === "observing") &&
    !showConfirmCard;
  const thinkingDone = thinkingVisible && !thinkingStreaming;

  const openThinkingDetail = (
    e?: { currentTarget: EventTarget | null },
  ) => {
    const raw =
      e?.currentTarget instanceof Element ? e.currentTarget : null;
    const el =
      raw?.closest?.(".term-shell-agent-card") ??
      raw ??
      document.querySelector(
        `.term-shell-agent-card--note[data-session-id="${sessionId}"]`,
      );
    setDetail((prev) =>
      toggleDetailFloat(prev, {
        kind: "thinking",
        anchor: readAnchorRect(el),
        fullText: displayThinking,
      }),
    );
  };

  const thinkingCard = thinkingVisible ? (
    <div
      className={`term-shell-agent-card term-shell-agent-card--note is-fixed is-expandable${thinkingDone ? " is-done" : " is-thinking"}`}
      data-session-id={sessionId}
      role="button"
      tabIndex={0}
      data-shell-agent-expand
      onClick={(e) => openThinkingDetail(e)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openThinkingDetail(e);
        }
      }}
    >
      {thinkingStreaming ? (
        <span className="term-shell-agent-dots" aria-hidden>
          <span />
          <span />
          <span />
        </span>
      ) : (
        <span className="term-shell-agent-ico term-shell-agent-ico--check" aria-hidden>
          ✓
        </span>
      )}
      <div className="term-shell-agent-card__note is-clamp is-oneline">
        {thinkingDone
          ? interpretText.trim() && !displayThinking.trim()
            ? interpretText.trim()
            : t("terminal.shellAgent.thinkingDone")
          : thinkingPreviewLine || t("terminal.shellAgent.thinking")}
      </div>
      {displayThinking ? (
        <textarea
          className="term-shell-agent-thinking-src"
          hidden
          readOnly
          value={displayThinking}
        />
      ) : null}
      <div className="term-shell-agent-card__note-actions" onClick={(e) => e.stopPropagation()}>
        <button
          type="button"
          className="term-shell-agent-btn term-shell-agent-btn--ghost"
          data-shell-agent-expand
          onClick={(e) => openThinkingDetail(e)}
        >
          {t("terminal.shellAgent.expand")}
        </button>
        {thinkingStreaming ? (
          <button
            type="button"
            className="term-shell-agent-btn term-shell-agent-btn--ghost"
            onClick={() => cancelShellAgent(sessionId)}
          >
            {t("terminal.shellAgent.cancel")}
          </button>
        ) : null}
      </div>
    </div>
  ) : null;

  const askCard =
    showAskCard && askForm ? (
      <div
        className="term-shell-agent-card term-shell-agent-card--ask is-pending"
        onWheelCapture={(e) => {
          // 捕获阶段截住，避免滚轮落到 xterm（表单滚不动）
          e.stopPropagation();
        }}
      >
        <UserQuestionForm form={askForm} />
      </div>
    ) : null;

  const confirmCard =
    showConfirmCard && confirmTool && blockId ? (
      <div
        className={`term-shell-agent-card term-shell-agent-card--cmd ${danger ? "is-danger" : "is-pending"}`}
        data-session-id={sessionId}
        onMouseDown={(e) => {
          if (e.target instanceof HTMLElement && e.target.closest("button, textarea, input, a")) {
            return;
          }
          approveBtnRef.current?.focus({ preventScroll: true });
        }}
      >
        <div className="term-shell-agent-card__head">
          {danger ? (
            <span className="term-shell-agent-ico term-shell-agent-ico--danger" aria-hidden>
              !
            </span>
          ) : (
            <span className="term-shell-agent-ico term-shell-agent-ico--ai" aria-hidden>
              AI
            </span>
          )}
          <span className={`term-shell-agent-card__status-label ${danger ? "danger" : "accent"}`}>
            {danger
              ? t("terminal.shellAgent.danger")
              : t("terminal.shellAgent.awaitingApproval")}
          </span>
          <span className="term-shell-agent-card__head-spacer" />
          <span className="term-shell-agent-card__head-meta">
            {danger
              ? t("terminal.shellAgent.dangerMeta")
              : t("terminal.shellAgent.willExecute")}
          </span>
        </div>
        <div className="term-shell-agent-card__body">
          {pendingDesc ? (
            <p className="term-shell-agent-card__desc">{pendingDesc}</p>
          ) : null}
          {editing ? (
            <textarea
              ref={editRef}
              className="term-shell-agent-card__edit"
              value={draft}
              rows={Math.min(6, Math.max(2, draft.split("\n").length))}
              onChange={(e) => setDraft(e.target.value)}
              aria-label={t("terminal.shellAgent.editCommand")}
            />
          ) : resolveToolCommand(confirmTool) ? (
            <pre className="term-shell-agent-card__code">
              <code>{resolveToolCommand(confirmTool)}</code>
            </pre>
          ) : null}
          <div className="term-shell-agent-card__actions">
            <button
              ref={approveBtnRef}
              type="button"
              className={
                danger
                  ? "term-shell-agent-btn term-shell-agent-btn--danger"
                  : "term-shell-agent-btn term-shell-agent-btn--primary"
              }
              aria-keyshortcuts={editing ? undefined : "Enter"}
              title={editing ? undefined : t("terminal.shellAgent.enterToConfirm")}
              onClick={() =>
                void approveInlineTerminalTool(
                  blockId,
                  confirmTool.id,
                  editing ? draft : undefined,
                )
              }
            >
              {danger
                ? t("terminal.shellAgent.confirmDanger")
                : t("terminal.shellAgent.agree")}
              {editing ? null : (
                <kbd className="term-shell-agent-kbd" aria-hidden>
                  {t("terminal.shellAgent.enterKey")}
                </kbd>
              )}
            </button>
            <button
              type="button"
              className="term-shell-agent-btn"
              onClick={() => rejectInlineTerminalTool(blockId, confirmTool.id)}
            >
              {t("ai.approval.reject")}
            </button>
            <button
              type="button"
              className="term-shell-agent-btn term-shell-agent-btn--ghost"
              onClick={() => {
                if (!editing) {
                  setDraft(resolveToolCommand(confirmTool));
                  setEditing(true);
                } else {
                  setEditing(false);
                }
              }}
            >
              {editing
                ? t("terminal.shellAgent.cancelEdit")
                : t("terminal.shellAgent.editCommand")}
            </button>
          </div>
        </div>
      </div>
    ) : null;

  const toolStripCards = showToolStrips
    ? stripTools.map((tc) => {
        const stateClass =
          tc.status === "running"
            ? "is-running"
            : tc.status === "failed" || tc.status === "rejected"
              ? "is-fail"
              : "is-done";
        const stateText =
          tc.status === "running"
            ? t("terminal.shellAgent.executing")
            : tc.status === "failed"
              ? t("terminal.shellAgent.failed")
              : tc.status === "rejected"
                ? t("terminal.shellAgent.rejected")
                : t("terminal.shellAgent.toolDone");
        return (
          <div
            key={tc.id}
            className={`term-shell-agent-tool ${stateClass}`}
            data-session-id={sessionId}
            data-tool-id={tc.id}
          >
            <span className="term-shell-agent-tool__ico" aria-hidden>
              {tc.status === "running" ? "…" : tc.status === "completed" ? "✓" : "×"}
            </span>
            <span className="term-shell-agent-tool__name">
              {t("terminal.shellAgent.toolCallName", {
                name: tc.toolName || "shell",
              })}
            </span>
            <span
              className={`term-shell-agent-tool__state${
                tc.status === "completed"
                  ? " ok"
                  : tc.status === "failed" || tc.status === "rejected"
                    ? " fail"
                    : ""
              }`}
            >
              · {stateText}
            </span>
            <span className="term-shell-agent-tool__spacer" />
            <button
              type="button"
              className="term-shell-agent-btn term-shell-agent-btn--ghost"
              data-shell-agent-expand
              onClick={(e) => {
                const host =
                  e.currentTarget instanceof Element
                    ? (e.currentTarget.closest(".term-shell-agent-tool") ??
                      e.currentTarget)
                    : null;
                const anchor = readAnchorRect(host);
                setDetail((prev) =>
                  toggleDetailFloat(prev, {
                    kind: "tool",
                    toolId: tc.id,
                    anchor,
                  }),
                );
              }}
            >
              {t("terminal.shellAgent.viewTool")}
            </button>
          </div>
        );
      })
    : null;

  /** 结果卡：完整流式解读；滚轮勿交给 xterm */
  const finalCard = showFinal ? (
    <div
      className="term-shell-agent-card term-shell-agent-card--final is-interpret"
      onWheelCapture={(e) => {
        e.stopPropagation();
      }}
    >
      {interpretText ? (
        <div className="term-shell-agent-card__interpret">
          <ShellAgentMarkdown text={interpretText} />
        </div>
      ) : (
        <div className="term-shell-agent-card__interpret">
          {t("terminal.shellAgent.thinking")}
        </div>
      )}
    </div>
  ) : null;

  const detailCommand =
    detail?.kind === "tool"
      ? (detailTool ? resolveToolCommand(detailTool) || detailTool.toolName : "") ||
        detail.commandFallback ||
        ""
      : "";
  const detailResult =
    detail?.kind === "tool"
      ? formatShellAgentToolResult(detailTool?.result) ||
        formatShellAgentToolResult(detail.resultFallback)
      : "";

  const detailFloat =
    detail === null
      ? null
      : createPortal(
          <div
            ref={floatRef}
            className="term-shell-agent-float"
            data-session-id={sessionId}
            style={floatStyleFromAnchor(detail.anchor)}
            role="complementary"
            aria-label={
              detail.kind === "thinking"
                ? t("terminal.shellAgent.thinkingDetail")
                : t("terminal.shellAgent.toolDetail")
            }
          >
            <div className="term-shell-agent-float__head">
              <span className="term-shell-agent-float__title">
                {detail.kind === "thinking"
                  ? t("terminal.shellAgent.thinkingDetail")
                  : t("terminal.shellAgent.toolDetail")}
              </span>
              <button
                type="button"
                className="term-shell-agent-btn term-shell-agent-btn--ghost"
                onClick={() => setDetail(null)}
              >
                {t("terminal.shellAgent.closeFloat")}
              </button>
            </div>
            <div className="term-shell-agent-float__body">
              {detail.kind === "thinking" ? (
                <>
                  {detail.fullText ? (
                    <div className="term-shell-agent-float__section">
                      <ShellAgentMarkdown text={detail.fullText} />
                    </div>
                  ) : displayThinking ? (
                    <div className="term-shell-agent-float__section">
                      <ShellAgentMarkdown text={displayThinking} />
                    </div>
                  ) : (
                    <p className="term-shell-agent-float__empty">
                      {t("terminal.shellAgent.thinking")}
                    </p>
                  )}
                </>
              ) : null}
              {detail.kind === "tool" ? (
                <div className="term-shell-agent-float__section">
                  <div className="term-shell-agent-float__label">
                    {detailTool
                      ? toolStatusLabel(detailTool.status, t)
                      : t("terminal.shellAgent.agreed")}
                  </div>
                  {detailCommand ? (
                    <pre>
                      <code>{detailCommand}</code>
                    </pre>
                  ) : null}
                  <div className="term-shell-agent-float__label">
                    {t("terminal.shellAgent.toolResult")}
                  </div>
                  {detailResult ? (
                    <pre className="term-shell-agent-float__result">
                      <code>{detailResult}</code>
                    </pre>
                  ) : (
                    <p className="term-shell-agent-float__empty">
                      {t("terminal.shellAgent.noToolResult")}
                    </p>
                  )}
                </div>
              ) : null}
            </div>
          </div>,
          document.body,
        );

  const cardBody = (
    <>
      {thinkingCard}
      {askCard}
      {confirmCard}
      {toolStripCards}
      {finalCard}
    </>
  );

  const withFloat = (node: ReactNode) => (
    <>
      {node}
      {detailFloat}
    </>
  );

  if (showDetachedFallback) {
    return withFloat(
      createPortal(
        <div
          className="term-shell-agent-detached"
          data-session-id={sessionId}
          data-phase={phase}
          role="dialog"
          aria-label={t("terminal.shellAgent.title")}
        >
          <div className="term-shell-agent-detached__banner">
            {t("terminal.shellAgent.detachedFallback")}
          </div>
          {cardBody}
        </div>,
        document.body,
      ),
    );
  }

  if (!inlineActive || !portalHost) return withFloat(null);

  return withFloat(
    createPortal(
      <div
        ref={measureRef}
        className="term-shell-agent-deco-card"
        data-session-id={sessionId}
        data-phase={phase}
        data-card-kind={cardKind ?? ""}
      >
        {cardBody}
      </div>,
      portalHost,
    ),
  );
}
