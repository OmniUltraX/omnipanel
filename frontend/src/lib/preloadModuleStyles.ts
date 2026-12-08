let pending: Promise<void> | null = null;
let ready = false;

export function moduleStylesReady(): boolean {
  return ready;
}

/** 按固定顺序加载模块 CSS。重复调用共享同一次请求。 */
export function preloadModuleStyles(): Promise<void> {
  if (!pending) {
    pending = import("./moduleStyles").then(() => {
      ready = true;
    });
  }
  return pending;
}
