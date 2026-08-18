import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import {
  Select,
  SelectItem,
  SelectPopup,
  SelectTrigger,
} from "../../../components/ui/select";
import type { EngineType } from "../../../types";
import type { EngineDisplayInfo } from "../hooks/useEngineController";
import { useCliInstaller } from "../hooks/useCliInstaller";
import { EngineIcon } from "./EngineIcon";
import {
  getEngineAvailabilityStatusKey,
  isEngineSelectable,
} from "../utils/engineAvailability";
import { formatEngineVersionLabel } from "../utils/engineLabels";

type EngineSelectorProps = {
  engines: EngineDisplayInfo[];
  selectedEngine: EngineType;
  onSelectEngine: (engine: EngineType) => void;
  onEngineInstalled?: (engine: EngineType) => void;
  disabled?: boolean;
  showOnlyIfMultiple?: boolean;
  showAllEngines?: boolean;
  opencodeStatusTone?: "is-ok" | "is-runtime" | "is-fail";
};

/**
 * Engine selector dropdown component with inline install/login actions.
 */
export function EngineSelector({
  engines,
  selectedEngine,
  onSelectEngine,
  onEngineInstalled,
  disabled = false,
  showOnlyIfMultiple = true,
  showLabel = false,
  showAllEngines = true,
  opencodeStatusTone,
}: EngineSelectorProps & { showLabel?: boolean }) {
  const { t } = useTranslation();

  const handleInstallComplete = useCallback(
    (engine: EngineType) => {
      onEngineInstalled?.(engine);
    },
    [onEngineInstalled],
  );

  const { installerStates, installEngine } = useCliInstaller(handleInstallComplete);

  // Build the list of engines to show
  const engineList = showAllEngines ? engines : engines.filter((e) => e.installed);

  // Hide if only one engine is installed and showOnlyIfMultiple is true (only when not showing all)
  if (!showAllEngines && showOnlyIfMultiple) {
    const installedCount = engines.filter((e) => e.installed).length;
    if (installedCount <= 1) {
      return null;
    }
  }

  const selectedEngineInfo = engineList.find((e) => e.type === selectedEngine);

  const handleChange = (value: EngineType | null) => {
    if (!value) {
      return;
    }
    const newEngine = value as EngineType;
    if (isEngineSelectable(engineList, newEngine)) {
      onSelectEngine(newEngine);
    }
  };

  return (
    <div className="composer-select-wrap" title={selectedEngineInfo?.shortName || selectedEngine}>
      <span className="composer-icon" aria-hidden>
        <EngineIcon engine={selectedEngine} size={16} />
      </span>
      {showLabel && selectedEngineInfo && (
        <span className="composer-select-value">
          {selectedEngineInfo.shortName}
        </span>
      )}
      {selectedEngine === "opencode" && opencodeStatusTone && (
        <span
          className={`composer-engine-status-dot ${opencodeStatusTone}`}
          aria-hidden
          title={
            opencodeStatusTone === "is-ok"
              ? "Provider connected"
              : opencodeStatusTone === "is-runtime"
                ? "Session active"
                : "Provider disconnected"
          }
        />
      )}
      <Select
        value={selectedEngine}
        onValueChange={handleChange}
      >
        <SelectTrigger
          aria-label={t("composer.engine")}
          className="composer-inline-select-trigger"
          disabled={disabled}
        />
        <SelectPopup
          side="top"
          sideOffset={8}
          align="start"
          className="composer-inline-select-popup"
        >
        {engineList.map((engine) => {
          const statusKey = getEngineAvailabilityStatusKey(engineList, engine.type);
          const statusText = statusKey ? t(statusKey) : "";
          const versionLabel = engine.availabilityState === "loading"
            ? null
            : formatEngineVersionLabel(engine);
          const installerState = installerStates[engine.type];
          const isInstalling = installerState?.status === "running" || installerState?.status === "planning";
          const installFailed = installerState?.status === "error";
          const canInstall = engine.type === "codex" || engine.type === "claude";
          const showInstallButton = canInstall && !engine.installed && !isInstalling;
          const showInstallingLabel = canInstall && !engine.installed && isInstalling;
          const showRetryButton = canInstall && !engine.installed && installFailed;

          return (
            <SelectItem
              key={engine.type}
              value={engine.type}
              disabled={disabled || !isEngineSelectable(engineList, engine.type)}
            >
              <span className="composer-inline-select-item">
                <EngineIcon engine={engine.type} size={14} />
                <span className="composer-inline-select-item-label">
                  {engine.displayName}
                  {versionLabel ? ` (${versionLabel})` : ""}
                  {statusText ? `（${statusText}）` : ""}
                </span>
                {showInstallButton && (
                  <button
                    type="button"
                    className="engine-health-action-btn engine-health-install-btn"
                    onClick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      void installEngine(engine.type);
                    }}
                  >
                    {t("workspace.engineHealth.install")}
                  </button>
                )}
                {showInstallingLabel && (
                  <span className="engine-health-installing-label">
                    {t("workspace.engineHealth.installing")}
                  </span>
                )}
                {showRetryButton && (
                  <button
                    type="button"
                    className="engine-health-action-btn engine-health-retry-btn"
                    onClick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      void installEngine(engine.type);
                    }}
                  >
                    {t("workspace.engineHealth.retry")}
                  </button>
                )}
              </span>
            </SelectItem>
          );
        })}
        </SelectPopup>
      </Select>
    </div>
  );
}
