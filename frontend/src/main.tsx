import { StrictMode, type ReactNode } from "react";
import { isTauriRuntime } from "./lib/isTauriRuntime";
import { webAuthStatus } from "./ipc/webAuth";
import { WebLogin, WebSessionLock } from "./components/shell/WebLogin";
import { createRoot } from "react-dom/client";
// 壳层 CSS 静态按序引入。模块 CSS 走 preloadModuleStyles，单 chunk 内仍按原顺序，避免 Promise.all 打乱级联。
import "./styles/global.css";
import "./styles/appearance.css";
import "./styles/workbench.css";
import "./styles/react-json-view-lite.css";
import "./styles/subwindow.css";
import "react-grid-layout/css/styles.css";
import { preloadModuleStyles } from "./lib/preloadModuleStyles";
import { initDesktopShell } from "./lib/desktopShell";
import { initProductionDiagnostics } from "./lib/productionDiagnostics";
import { parseWorkspaceWindowParams, workspaceWindowDebugLog } from "./lib/workspaceWindow";
import { parseModuleWindowParams } from "./lib/moduleWindow";
import { isQuickLauncherWindow } from "./lib/quickLauncher";
import { dismissHtmlBootSplash } from "./lib/dismissBootSplash";

initProductionDiagnostics();
initDesktopShell();

const root = createRoot(document.getElementById("root")!);
let webAuthenticated = false;
window.addEventListener("omnipanel-auth-required", () => {
  if (!isTauriRuntime()) { webAuthenticated = false; mount(<WebLogin onAuthenticated={() => { void boot(); }} />); }
});

function mount(node: ReactNode): void {
  dismissHtmlBootSplash();
  root.render(<StrictMode>{node}{webAuthenticated && <WebSessionLock />}</StrictMode>);
}

/** Vite 冷启动时 WebView 第一次动态 import 偶尔会直接断连，短重试即可。 */
async function importFresh<T>(load: () => Promise<T>): Promise<T> {
  let last: unknown;
  for (let attempt = 0; attempt < 4; attempt++) {
    try {
      return await load();
    } catch (error) {
      last = error;
      await new Promise((resolve) => window.setTimeout(resolve, 200 * (attempt + 1)));
    }
  }
  throw last;
}

async function boot(): Promise<void> {
  if (!isTauriRuntime()) {
    try {
      const status = await webAuthStatus();
      if (!status.authenticated) { mount(<WebLogin onAuthenticated={() => { void boot(); }} />); return; }
      webAuthenticated = status.required;
    } catch {
      mount(<WebLogin initialError="无法连接服务器 / Server unavailable" onAuthenticated={() => { void boot(); }} />); return;
    }
  }

  const quickLauncher = isQuickLauncherWindow();
  // 快捷启动窗用不到模块样式。其余窗口尽早开始加载，点击前样式已在。
  if (!quickLauncher) {
    void preloadModuleStyles();
  }
  const moduleWindow = quickLauncher ? null : parseModuleWindowParams();
  const workspaceWindow =
    quickLauncher || moduleWindow ? null : parseWorkspaceWindowParams();

  void workspaceWindowDebugLog(
    `main.tsx boot role=${
      quickLauncher
        ? "quick-launcher"
        : moduleWindow
          ? `module-window:${moduleWindow.moduleKey}`
          : workspaceWindow
            ? "workspace-window"
            : "main"
    } ws=${workspaceWindow?.workspaceId ?? "-"} href=${location.href}`,
  );

  try {
    // 仅拆 JS 入口：模块窗不拉 Bootstrap。模块 CSS 由 preloadModuleStyles 按原顺序单独成块。
    if (quickLauncher) {
      const { QuickLauncherRoot } = await importFresh(() => import("./components/shell/QuickLauncherRoot"));
      mount(<QuickLauncherRoot />);
      return;
    }

    if (moduleWindow) {
      const { ModuleWindowRoot } = await importFresh(() => import("./ModuleWindowRoot"));
      mount(<ModuleWindowRoot moduleKey={moduleWindow.moduleKey} />);
      return;
    }

    if (workspaceWindow) {
      const { WorkspaceWindowRoot } = await importFresh(() => import("./WorkspaceWindowRoot"));
      mount(<WorkspaceWindowRoot workspaceId={workspaceWindow.workspaceId} />);
      return;
    }

    const { Bootstrap } = await importFresh(() => import("./Bootstrap"));
    mount(<Bootstrap />);
  } catch (e) {
    console.error("[boot] failed", e);
    dismissHtmlBootSplash();
    const msg = e instanceof Error ? e.stack || e.message : String(e);
    document.body.innerHTML = `<pre style="padding:16px;color:#f88;white-space:pre-wrap">${msg}</pre>`;
  }
}

void boot();
