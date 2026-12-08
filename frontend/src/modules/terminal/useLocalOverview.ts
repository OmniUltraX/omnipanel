import { useCallback, useEffect } from "react";
import { commands } from "@/ipc/bindings";
import { useModuleVisibility } from "@/lib/moduleVisibility";
import { LOCAL_TERMINAL_RESOURCE_ID } from "@/modules/terminal/paneResource";
import { useSshStatsStore } from "@/stores/sshStatsStore";
import { useSshHostStore, useHostOverview } from "@/stores/sshHostStore";
import {
  acquireOverviewPoller,
  releaseOverviewPoller,
  runOverviewLoadDedup,
  updateOverviewLoader,
} from "@/modules/server/ssh/hooks/sshOverviewScheduler";

/** 本地系统指标轮询间隔（ms） */
const LOCAL_STATS_POLL_MS = 5_000;
/** 本地进程列表轮询间隔（ms） */
const LOCAL_PROCESS_POLL_MS = 60_000;

/**
 * 本地终端监控概览 hook。
 *
 * 与 useSshOverview 架构对齐：
 * - 进程列表存入 useSshHostStore（resourceId = LOCAL_TERMINAL_RESOURCE_ID），
 *   多个本地终端面板共享同一份数据，避免每实例独立 useState
 * - 轮询定时器通过 sshOverviewScheduler 全局共享
 */
export function useLocalOverview(enabled: boolean) {
  const resourceId = LOCAL_TERMINAL_RESOURCE_ID;
  const { active, suspended } = useModuleVisibility();
  // 面板保活后仍挂着监控时，离开模块就停 5s/60s 轮询；store 里的上一帧留着。
  const moduleShown = enabled && active && !suspended;
  const overview = useHostOverview(enabled ? resourceId : null);
  const setOverview = useSshHostStore((s) => s.setOverview);
  const stats = useSshStatsStore(
    (s) => s.statsMap[LOCAL_TERMINAL_RESOURCE_ID] ?? null,
  );

  const load = useCallback(
    async (opts?: {
      silent?: boolean;
      processesOnly?: boolean;
      statsOnly?: boolean;
    }) => {
      if (!enabled) return;

      const cachedStats =
        useSshStatsStore.getState().statsMap[LOCAL_TERMINAL_RESOURCE_ID] ?? null;
      const hasCache = cachedStats != null;

      if (opts?.processesOnly) {
        setOverview(resourceId, { refreshing: true });
        try {
          const processResult = await commands.localListProcesses();
          if (processResult.status === "ok") {
            setOverview(resourceId, {
              processes: Array.isArray(processResult.data) ? processResult.data : [],
              updatedAt: Date.now(),
              phase: "ready",
              refreshing: false,
            });
          } else {
            setOverview(resourceId, {
              refreshing: false,
            });
          }
        } catch {
          setOverview(resourceId, { refreshing: false });
        }
        return;
      }

      if (opts?.statsOnly) {
        if (opts.silent || hasCache) {
          setOverview(resourceId, { refreshing: true });
        }
        try {
          const statsResult = await commands.localFetchStats();
          if (statsResult.status === "ok") {
            useSshStatsStore.getState().setStats([statsResult.data]);
            setOverview(resourceId, {
              phase: "ready",
              error: null,
              updatedAt: Date.now(),
              refreshing: false,
            });
          } else if (!hasCache) {
            setOverview(resourceId, {
              error: statsResult.error?.message ?? "加载本机监控失败",
              phase: "error",
              refreshing: false,
            });
          } else {
            setOverview(resourceId, { refreshing: false });
          }
        } catch (e) {
          if (!hasCache) {
            setOverview(resourceId, {
              error: e instanceof Error ? e.message : String(e),
              phase: "error",
              refreshing: false,
            });
          } else {
            setOverview(resourceId, { refreshing: false });
          }
        }
        return;
      }

      const snapshot = useSshHostStore.getState().getSnapshot(resourceId).overview;
      const hasOverviewCache = snapshot.phase === "ready" && snapshot.stats != null;

      if (!opts?.silent && !hasCache && !hasOverviewCache) {
        setOverview(resourceId, { phase: "loading", error: null });
      } else if (opts?.silent || hasCache || hasOverviewCache) {
        setOverview(resourceId, { refreshing: true });
      }

      try {
        const [processResult, statsResult] = await Promise.all([
          commands.localListProcesses(),
          commands.localFetchStats(),
        ]);

        const processOk = processResult.status === "ok";
        const statsOk = statsResult.status === "ok";

        if (processOk) {
          setOverview(resourceId, {
            processes: Array.isArray(processResult.data) ? processResult.data : [],
            updatedAt: Date.now(),
          });
        }

        if (statsOk) {
          useSshStatsStore.getState().setStats([statsResult.data]);
        }

        if (processOk || statsOk) {
          setOverview(resourceId, {
            phase: "ready",
            error: null,
            refreshing: false,
          });
        } else {
          setOverview(resourceId, {
            error: hasCache
              ? null
              : (processResult.error?.message ??
                  statsResult.error?.message ??
                  "加载本机监控失败"),
            phase: hasCache ? "ready" : "error",
            refreshing: false,
          });
        }
      } catch (e) {
        setOverview(resourceId, {
          error: hasCache
            ? null
            : e instanceof Error
              ? e.message
              : String(e),
          phase: hasCache ? "ready" : "error",
          refreshing: false,
        });
      }
    },
    [enabled, resourceId, setOverview],
  );

  const statsPollLoad = useCallback(
    (opts?: { silent?: boolean; processesOnly?: boolean; statsOnly?: boolean }) => {
      if (opts?.processesOnly) {
        return load(opts);
      }
      if (opts?.silent) {
        return load({ silent: true, statsOnly: true });
      }
      return load(opts);
    },
    [load],
  );

  // 初始加载
  useEffect(() => {
    if (!moduleShown) return;
    const cachedStats =
      useSshStatsStore.getState().statsMap[LOCAL_TERMINAL_RESOURCE_ID] ?? null;
    const cachedOverview = useSshHostStore.getState().getSnapshot(resourceId).overview;
    const hasCache = cachedStats != null || cachedOverview.phase === "ready";
    setOverview(resourceId, { phase: hasCache ? "ready" : "loading" });
    void load({ silent: hasCache });
  }, [moduleShown, resourceId, load, setOverview]);

  // 全局轮询：仅刷新系统指标。不可见时释放定时器，不把概览打成 loading。
  useEffect(() => {
    if (!moduleShown) return;
    acquireOverviewPoller(resourceId, statsPollLoad, LOCAL_STATS_POLL_MS);
    return () => {
      releaseOverviewPoller(resourceId);
    };
  }, [moduleShown, resourceId, statsPollLoad]);

  useEffect(() => {
    if (!moduleShown) return;
    updateOverviewLoader(resourceId, statsPollLoad, LOCAL_STATS_POLL_MS);
  }, [moduleShown, resourceId, statsPollLoad]);

  // 进程列表单独低频刷新
  useEffect(() => {
    if (!moduleShown) return;
    void load({ silent: true, processesOnly: true });
    const timer = window.setInterval(() => {
      void load({ silent: true, processesOnly: true });
    }, LOCAL_PROCESS_POLL_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [moduleShown, load, resourceId]);

  const refreshProcesses = useCallback(() => {
    void load({ silent: true, processesOnly: true });
  }, [load]);

  const refresh = useCallback(() => {
    const promise = runOverviewLoadDedup(resourceId);
    if (promise) void promise;
    else void load();
  }, [resourceId, load]);

  return {
    phase: overview.phase,
    stats,
    processes: overview.processes,
    error: overview.error,
    processError: null,
    updatedAt: overview.updatedAt,
    refreshing: overview.refreshing,
    refresh,
    refreshProcesses,
  };
}
