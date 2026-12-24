/** 全屏工程工作区扣除侧栏与底栏状态条后的可用尺寸（不触碰 DOM 测量）。 */
export const WORKSPACE_FULLSCREEN_STATUSBAR_PX = 26;

export function measureFullscreenWorkspaceDockSize(): { width: number; height: number } {
  // 优先取真实侧栏渲染宽度（密度、窄轨/右置翻转都会反映在布局里），再回退到令牌
  const sidebarEl = document.querySelector<HTMLElement>(".sidebar");
  const measured = sidebarEl?.getBoundingClientRect().width ?? 0;
  const tokenW =
    parseFloat(
      getComputedStyle(document.documentElement).getPropertyValue("--sidebar-w"),
    ) || 56;
  const sidebarW = measured > 0 ? measured : tokenW;
  return {
    width: Math.max(0, window.innerWidth - sidebarW),
    height: Math.max(0, window.innerHeight - WORKSPACE_FULLSCREEN_STATUSBAR_PX),
  };
}
