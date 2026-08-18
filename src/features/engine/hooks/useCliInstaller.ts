import { useCallback, useEffect, useRef, useState } from "react";
import type {
  CliInstallAction,
  CliInstallEngine,
  CliInstallPlan,
  CliInstallProgressEvent,
  CliInstallResult,
  EngineType,
} from "../../../types";
import { getCliInstallPlan, runCliInstaller } from "../../../services/tauri";
import { subscribeCliInstallerEvents } from "../../../services/events";

// Re-export for consumers that need the event type
export type { CliInstallProgressEvent };

export type InstallerStatus = "idle" | "planning" | "running" | "done" | "error";

export type EngineInstallerState = {
  status: InstallerStatus;
  plan: CliInstallPlan | null;
  result: CliInstallResult | null;
  error: string | null;
  logLines: string[];
};

const IDLE_STATE: EngineInstallerState = {
  status: "idle",
  plan: null,
  result: null,
  error: null,
  logLines: [],
};

const MAX_LOG_LINES = 60;

function engineToCliInstallEngine(engine: EngineType): CliInstallEngine | null {
  if (engine === "codex" || engine === "claude") {
    return engine;
  }
  return null;
}

/**
 * Lightweight hook for triggering CLI install/update from the engine selector
 * or provider health summary. Wraps the existing cliInstaller Tauri commands
 * and subscribes to progress events scoped to a single engine at a time.
 */
export function useCliInstaller(onComplete?: (engine: EngineType) => void) {
  const [installerStates, setInstallerStates] = useState<
    Partial<Record<EngineType, EngineInstallerState>>
  >({});
  const progressRunIdRef = useRef<string | null>(null);
  const activeEngineRef = useRef<EngineType | null>(null);
  const onCompleteRef = useRef(onComplete);
  onCompleteRef.current = onComplete;

  useEffect(() => {
    const unsubscribe = subscribeCliInstallerEvents((event) => {
      if (
        progressRunIdRef.current &&
        event.runId !== progressRunIdRef.current
      ) {
        return;
      }
      const engine = activeEngineRef.current;
      if (!engine) {
        return;
      }

      setInstallerStates((prev) => {
        const current = prev[engine] ?? IDLE_STATE;
        if (event.phase === "stdout" || event.phase === "stderr") {
          const message = event.message ?? "";
          if (!message) {
            return prev;
          }
          const logLines = [...current.logLines, message].slice(-MAX_LOG_LINES);
          return { ...prev, [engine]: { ...current, logLines } };
        }
        if (event.phase === "finished" || event.phase === "error") {
          const failed = event.phase === "error" || (event.exitCode != null && event.exitCode !== 0);
          return {
            ...prev,
            [engine]: {
              ...current,
              status: failed ? "error" : "done",
              error: failed ? event.message ?? "Install failed" : null,
            },
          };
        }
        return prev;
      });

      if (event.phase === "finished" || event.phase === "error") {
        progressRunIdRef.current = null;
        const cb = onCompleteRef.current;
        activeEngineRef.current = null;
        if (cb) {
          cb(engine);
        }
      }
    });
    return unsubscribe;
  }, []);

  const installEngine = useCallback(
    async (engine: EngineType, action: CliInstallAction = "installLatest") => {
      const cliEngine = engineToCliInstallEngine(engine);
      if (!cliEngine) {
        return;
      }

      setInstallerStates((prev) => ({
        ...prev,
        [engine]: { ...IDLE_STATE, status: "planning" },
      }));

      try {
        const plan = await getCliInstallPlan(cliEngine, action);
        if (!plan.canRun) {
          setInstallerStates((prev) => ({
            ...prev,
            [engine]: {
              ...IDLE_STATE,
              status: "error",
              error: plan.blockers.join("; ") || plan.manualFallback || "Cannot install",
              plan,
            },
          }));
          return;
        }

        activeEngineRef.current = engine;
        setInstallerStates((prev) => ({
          ...prev,
          [engine]: { ...IDLE_STATE, status: "running", plan },
        }));

        const runId = `${engine}-${Date.now()}`;
        progressRunIdRef.current = runId;
        const result = await runCliInstaller(cliEngine, action, plan.strategy, runId);

        setInstallerStates((prev) => {
          const current = prev[engine] ?? IDLE_STATE;
          return {
            ...prev,
            [engine]: {
              ...current,
              status: result.ok ? "done" : "error",
              result,
              error: result.ok ? null : result.stderrSummary || "Install failed",
            },
          };
        });

        if (result.ok) {
          progressRunIdRef.current = null;
          activeEngineRef.current = null;
          onCompleteRef.current?.(engine);
        }
      } catch (error) {
        setInstallerStates((prev) => ({
          ...prev,
          [engine]: {
            ...IDLE_STATE,
            status: "error",
            error: error instanceof Error ? error.message : String(error),
          },
        }));
        progressRunIdRef.current = null;
        activeEngineRef.current = null;
      }
    },
    [],
  );

  const resetInstaller = useCallback((engine: EngineType) => {
    setInstallerStates((prev) => {
      if (!prev[engine]) {
        return prev;
      }
      const next = { ...prev };
      delete next[engine];
      return next;
    });
  }, []);

  return {
    installerStates,
    installEngine,
    resetInstaller,
  };
}
