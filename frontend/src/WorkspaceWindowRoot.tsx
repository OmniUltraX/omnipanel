import { Component, Suspense, useEffect, useMemo, useState, type ErrorInfo, type ReactNode } from "react";
import { MemoryRouter } from "react-router-dom";
import { WorkspacePanel } from "./components/workspace/WorkspacePanel";
import { AppDialogHost } from "./components/ui/overlay/AppDialogHost";
import { CloseBehaviorDialogHost } from "./components/ui/overlay/CloseBehaviorDialogHost";
import { ToastHost } from "./components/ui/feedback/ToastHost";
import { QuickInputHost } from "./components/ui/form/QuickInputHost";
import { initSettings, useSettingsStore } from "./stores/settingsStore";
import { subscribePersistStoreCrossWindow } from "./lib/crossWindowPersist";
import { initAppearanceSyncSubscriber } from "./lib/appearanceSync";
import { initConnections } from "./stores/connectionStore";
import { initConnectionPool } from "./stores/connectionPoolStore";
import { initAppModuleStore } from "./stores/appModuleStore";
import { useBottomPanelStore } from "./stores/bottomPanelStore";
import { useWorkspaceStore, DEFAULT_WORKSPACE, type WorkspaceInfo } from "./stores/workspaceStore";
import { useWorkspaceBottomDockStore } from "./stores/workspaceBottomDockStore";
import { useTerminalStore } from "./stores/terminalStore";
import { syncAppWindowTitle } from "./lib/appWindowTitle";
import { initWorkspaceWindowLifecycle, workspaceWindowDebugLog } from "./lib/workspaceWindow";
import { hydrateWorkspaceWindowFromHandoff } from "./lib/workspaceWindowHandoff";
import { useCrossWindowDragInit } from "./lib/useCrossWindowDragInit";
import { initWorkspaceAddSnapshotListener } from "./lib/workspaceSnapshotDelivery";
import { initTabStateTransferListener } from "./lib/tabStateTransfer";
import { CrossWindowDragVisualLayer } from "./components/shell/CrossWindowDragVisualLayer";
import { CommandPalette } from "./components/shell/CommandPalette";
import { dismissHtmlBootSplash } from "./lib/dismissBootSplash";
import { relayoutDockviewInstances } from "./lib/dockviewRegistry";
import { useI18n } from "./i18n";
import { LazyDatabasePanel } from "./routes/lazyModules";
import { ModuleVisibilityProvider } from "./lib/moduleVisibility";
import { startTerminalHistorySync } from "./modules/terminal/terminalHistorySync";
import { preloadModuleStyles } from "./lib/preloadModuleStyles";
import { useAiDrawerShortcut } from "./hooks/useAiDrawerShortcut";
import { useSettingsShortcut } from "./hooks/useSettingsShortcut";
import { useBottomWorkspaceShortcut } from "./hooks/useBottomWorkspaceShortcut";
import { useGlobalShortcuts } from "./hooks/useGlobalShortcuts";
import "./lib/registerSyncBridges";

interface WorkspaceWindowRootProps {
  workspaceId: string;
}

async function waitPersistHydrated(
  store: {
    persist: {
      hasHydrated: () => boolean;
      onFinishHydration: (fn: () => void) => () => void;
    };
  },
): Promise<void> {
  if (store.persist.hasHydrated()) return;
  await new Promise<void>((resolve) => {
    const unsub = store.persist.onFinishHydration(() => {
      unsub();
      resolve();
    });
    window.setTimeout(() => {
      unsub();
      resolve();
    }, 1500);
  });
}

class WorkspaceWindowErrorBoundary extends Component<
  { children: ReactNode },
  { error: string | null }
> {
  state: { error: string | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error: error?.stack || error?.message || String(error) };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("[workspaceWindow] render crash", error, info);
    void workspaceWindowDebugLog(
      `child ErrorBoundary: ${error?.stack || error?.message || String(error)} | ${info.componentStack ?? ""}`,
    );
  }

  render() {
    if (this.state.error) {
      return (
        <div className="workspace-window-root workspace-window-root--error">
          <pre className="workspace-window-error">{this.state.error}</pre>
        </div>
      );
    }
    return this.props.children;
  }
}

/**
 * 工作区独立窗口：复用 WorkspacePanel 全屏布局，无 Bootstrap 启动页。
 */
export function WorkspaceWindowRoot({ workspaceId }: WorkspaceWindowRootProps) {
  return (
    <WorkspaceWindowErrorBoundary>
      <WorkspaceWindowBoot workspaceId={workspaceId} />
    </WorkspaceWindowErrorBoundary>
  );
}

function WorkspaceWindowBoot({ workspaceId }: WorkspaceWindowRootProps) {
  const [ready, setReady] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);
  const workspaces = useWorkspaceStore((state) => state.workspaces);

  useEffect(() => {
    dismissHtmlBootSplash();
    useBottomPanelStore.setState({
      workspaceMode: "fullscreen",
      isFullscreen: true,
      isOpen: true,
      embeddedMode: "off",
    });
  }, []);

  const workspace = useMemo<WorkspaceInfo>(() => {
    const found = workspaces.find((ws) => ws.id === workspaceId);
    if (found) return found;
    return { ...DEFAULT_WORKSPACE, id: workspaceId, name: DEFAULT_WORKSPACE.name };
  }, [workspaces, workspaceId]);

  useEffect(() => {
    syncAppWindowTitle(workspace.name || `工作区 ${workspaceId}`);
  }, [workspace.name, workspaceId]);

  useEffect(() => {
    let cleanup: (() => void) | null = null;
    void initWorkspaceWindowLifecycle(workspaceId).then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, [workspaceId]);

  useEffect(() => {
    return subscribePersistStoreCrossWindow("omnipanel-settings", useSettingsStore);
  }, []);

  // handoff 负责首屏；此处接收主窗后续主题/外观变更
  useEffect(() => {
    return initAppearanceSyncSubscriber();
  }, []);

  useCrossWindowDragInit();

  useEffect(() => {
    try {
      return initWorkspaceAddSnapshotListener();
    } catch (e) {
      console.warn("[workspaceSnapshotDelivery] init failed", e);
      return () => {};
    }
  }, []);

  // 跨窗口 tab 状态转移监听：子窗口接收来自主窗口的 tab 运行时状态
  useEffect(() => {
    let cleanup: (() => void) | null = null;
    void initTabStateTransferListener().then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, []);

  // 与主窗一致：订阅 blocks → SQLite 脏块落盘（独立窗缺此订阅会导致历史只读不写）
  useEffect(() => {
    return startTerminalHistorySync();
  }, []);

  useEffect(() => {
    let cancelled = false;

    const boot = async () => {
      await workspaceWindowDebugLog(`child boot start id=${workspaceId}`);
      try {
        initSettings();
        initConnections();
        initConnectionPool();
        await initAppModuleStore().catch(() => {});
        await import("@xterm/xterm/css/xterm.css").catch(() => {});

        await Promise.all([
          waitPersistHydrated(useWorkspaceBottomDockStore),
          waitPersistHydrated(useTerminalStore),
          waitPersistHydrated(useWorkspaceStore),
          waitPersistHydrated(useSettingsStore),
          preloadModuleStyles(),
        ]);

        await hydrateWorkspaceWindowFromHandoff(workspaceId);
        await workspaceWindowDebugLog("child handoff hydrated");

        if (!cancelled) setReady(true);
      } catch (e) {
        console.error("[workspaceWindow] boot failed", e);
        if (!cancelled) {
          setBootError(e instanceof Error ? e.stack || e.message : String(e));
        }
      }
    };

    void boot();
    return () => {
      cancelled = true;
    };
  }, [workspaceId]);

  useEffect(() => {
    if (!ready) return;
    const relayout = () => {
      const width = window.innerWidth;
      const height = window.innerHeight;
      if (width > 0 && height > 0) {
        relayoutDockviewInstances("workspace-bottom", { width, height });
      }
    };
    relayout();
    window.addEventListener("resize", relayout);
    const raf = requestAnimationFrame(relayout);
    return () => {
      window.removeEventListener("resize", relayout);
      cancelAnimationFrame(raf);
    };
  }, [ready, workspaceId]);

  if (bootError) {
    return (
      <div className="workspace-window-root workspace-window-root--error">
        <pre className="workspace-window-error">{bootError}</pre>
      </div>
    );
  }

  return (
    <MemoryRouter>
      <WorkspaceWindowShell workspace={workspace} ready={ready} />
      <QuickInputHost />
      <AppDialogHost />
      <CloseBehaviorDialogHost />
      <ToastHost />
      <CrossWindowDragVisualLayer />
      {/* 隐藏挂载 DatabasePanel：独立窗口中 DatabasePanel 不挂载会导致
          dbWorkspaceMirrorStore 的 mirrorContext 永为 null，工作区 dock 中的
          数据库 tab 全部空白。用 overlay 方式隐藏挂载（不可用 display:none，
          会导致 dockview 测量到 0 尺寸），让 DatabasePanel 执行初始化和镜像发布。 */}
      <div
        className="route-panel route-panel--overlay route-panel--keep-layout"
        style={{ visibility: "hidden", pointerEvents: "none", opacity: 0 }}
        aria-hidden
      >
        <ModuleVisibilityProvider active={false} suspended={false}>
          <Suspense fallback={null}>
            <LazyDatabasePanel />
          </Suspense>
        </ModuleVisibilityProvider>
      </div>
    </MemoryRouter>
  );
}

function WorkspaceWindowShell({
  workspace,
  ready,
}: {
  workspace: WorkspaceInfo;
  ready: boolean;
}) {
  useI18n();
  // 工作区独立窗口也挂载全局快捷键（与主窗口一致）
  useAiDrawerShortcut();
  useBottomWorkspaceShortcut();
  useSettingsShortcut();
  useGlobalShortcuts();

  return (
    <div
      className="workspace-window-root workspace-preview workspace-preview--fullscreen workspace-preview--detached"
      data-ready={ready ? "true" : "false"}
    >
      <div className="workspace-preview__bottom-stack">
        <div className="workspace-preview__dock" data-visible="true">
          {ready ? <WorkspacePanel workspace={workspace} detached /> : null}
        </div>
      </div>
      <CommandPalette />
    </div>
  );
}
