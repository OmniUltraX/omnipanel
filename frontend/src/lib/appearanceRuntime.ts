/**
 * 窗口材质运行时：
 * - 启动时探测系统能力（appearance_window_capabilities）
 * - 订阅 settingsStore 的 windowMaterial / resolved 变化，防抖调用
 *   appearance_apply_window_material（作用于主窗 / 工作区窗 / 模块窗）
 * - 仅在后端确认生效后写入 html[data-window-material]，失败/不支持时降级为 none 并记录原因
 */

import { isTauriRuntime } from "./isTauriRuntime";
import { isWindowMaterial, type WindowMaterial, type WindowMaterialCapabilities } from "./windowMaterial";
import { useSettingsStore } from "../stores/settingsStore";
import { useAppearanceRuntimeStore } from "../stores/appearanceRuntimeStore";

let initialized = false;
let applyTimer: ReturnType<typeof setTimeout> | null = null;
let applySeq = 0;

function setDocumentMaterial(material: WindowMaterial): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (material === "none") {
    root.removeAttribute("data-window-material");
  } else {
    root.setAttribute("data-window-material", material);
  }
}

const WEB_CAPABILITIES: WindowMaterialCapabilities = {
  os: "web",
  build: null,
  supported: ["none"],
  notes: "Web 版不支持原生窗口材质。",
};

async function applyMaterial(
  material: WindowMaterial,
  dark: boolean,
  unsupportedWanted?: string,
): Promise<void> {
  const seq = ++applySeq;
  const runtime = useAppearanceRuntimeStore.getState();
  if (!isTauriRuntime()) {
    setDocumentMaterial("none");
    runtime.setApplied("none", unsupportedWanted ? `当前环境不支持窗口材质（${unsupportedWanted}）` : null);
    return;
  }
  runtime.setApplying(true);
  try {
    const { commands } = await import("../ipc/bindings");
    const res = await commands.appearanceApplyWindowMaterial(material, dark);
    if (seq !== applySeq) return;
    if (res.status === "error") {
      setDocumentMaterial("none");
      useAppearanceRuntimeStore.getState().setApplied("none", `应用窗口材质失败：${String(res.error)}`);
      return;
    }
    const data = res.data;
    const applied: WindowMaterial = isWindowMaterial(data.applied) ? data.applied : "none";
    setDocumentMaterial(applied);
    const reason = unsupportedWanted
      ? `当前系统不支持窗口材质（${unsupportedWanted}）`
      : (data.fallbackReason ?? null);
    useAppearanceRuntimeStore.getState().setApplied(applied, reason);
  } catch (e) {
    if (seq !== applySeq) return;
    setDocumentMaterial("none");
    useAppearanceRuntimeStore.getState().setApplied("none", `应用窗口材质失败：${String(e)}`);
  }
}

async function reconcileWindowMaterial(): Promise<void> {
  const settings = useSettingsStore.getState();
  const runtime = useAppearanceRuntimeStore.getState();
  if (!isTauriRuntime()) {
    setDocumentMaterial("none");
    runtime.setApplied("none", null);
    return;
  }
  const wanted = settings.windowMaterial;
  const caps = runtime.capabilities;
  const dark = settings.resolved === "dark";
  if (wanted !== "none" && caps && !caps.supported.includes(wanted)) {
    await applyMaterial("none", dark, wanted);
    return;
  }
  await applyMaterial(wanted, dark);
}

function scheduleReconcile(): void {
  if (applyTimer !== null) clearTimeout(applyTimer);
  applyTimer = setTimeout(() => {
    applyTimer = null;
    void reconcileWindowMaterial();
  }, 60);
}

/**
 * 初始化窗口材质运行时（幂等）。返回取消订阅函数。
 */
export function initAppearanceRuntime(): () => void {
  if (initialized) return () => {};
  initialized = true;

  if (!isTauriRuntime()) {
    useAppearanceRuntimeStore.getState().setCapabilities(WEB_CAPABILITIES, true);
    setDocumentMaterial("none");
    return () => {
      initialized = false;
    };
  }

  void (async () => {
    try {
      const { commands } = await import("../ipc/bindings");
      const res = await commands.appearanceWindowCapabilities();
      if (res.status === "ok") {
        useAppearanceRuntimeStore.getState().setCapabilities(res.data, true);
      } else {
        useAppearanceRuntimeStore.getState().setCapabilities(
          { os: "unknown", build: null, supported: ["none"], notes: String(res.error) },
          true,
        );
      }
    } catch (e) {
      useAppearanceRuntimeStore.getState().setCapabilities(
        { os: "unknown", build: null, supported: ["none"], notes: String(e) },
        true,
      );
    }
    await reconcileWindowMaterial();
  })();

  const unsubscribe = useSettingsStore.subscribe((state, prev) => {
    if (state.windowMaterial !== prev.windowMaterial || state.resolved !== prev.resolved) {
      scheduleReconcile();
    }
  });

  return () => {
    unsubscribe();
    if (applyTimer !== null) {
      clearTimeout(applyTimer);
      applyTimer = null;
    }
    initialized = false;
  };
}

/** 供测试重置内部状态。 */
export function resetAppearanceRuntimeForTest(): void {
  initialized = false;
  applySeq = 0;
  if (applyTimer !== null) {
    clearTimeout(applyTimer);
    applyTimer = null;
  }
}