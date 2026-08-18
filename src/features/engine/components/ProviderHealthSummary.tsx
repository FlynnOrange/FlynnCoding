import { useTranslation } from "react-i18next";
import type { EngineType } from "../../../types";
import type { EngineDisplayInfo } from "../hooks/useEngineController";
import { EngineIcon } from "./EngineIcon";

type ProviderHealthSummaryProps = {
  engines: EngineDisplayInfo[];
  selectedEngine: EngineType;
  onSelectEngine?: (engine: EngineType) => void;
};

type HealthTone = "ready" | "loading" | "warning" | "error";

function resolveHealthTone(engine: EngineDisplayInfo): HealthTone {
  if (engine.availabilityState === "loading") {
    return "loading";
  }
  if (engine.availabilityState === "version-outdated") {
    return "warning";
  }
  if (engine.availabilityState === "ready" || (!engine.availabilityState && engine.installed)) {
    return "ready";
  }
  if (engine.availabilityState === "requires-login") {
    return "warning";
  }
  return "error";
}

function resolveStatusText(
  t: (key: string) => string,
  engine: EngineDisplayInfo,
): string {
  if (engine.availabilityState === "loading") {
    return t("workspace.engineStatusLoading");
  }
  if (engine.availabilityState === "version-outdated") {
    return t("workspace.engineHealth.versionOutdated");
  }
  if (engine.availabilityState === "ready" || (!engine.availabilityState && engine.installed)) {
    return engine.version ?? "";
  }
  if (engine.availabilityState === "requires-login") {
    return t("workspace.engineStatusRequiresLogin");
  }
  return t("sidebar.cliNotInstalled");
}

/**
 * Compact inline health summary showing all engines at a glance.
 * Each engine renders as a status dot + name + status text.
 * Clicking an engine selects it.
 */
export function ProviderHealthSummary({
  engines,
  selectedEngine,
  onSelectEngine,
}: ProviderHealthSummaryProps) {
  const { t } = useTranslation();

  if (engines.length === 0) {
    return null;
  }

  return (
    <div className="provider-health-summary" role="group" aria-label={t("composer.engine")}>
      {engines.map((engine) => {
        const tone = resolveHealthTone(engine);
        const statusText = resolveStatusText(t, engine);
        const isSelected = engine.type === selectedEngine;
        const isClickable = onSelectEngine && (engine.availabilityState === "ready" || engine.availabilityState === "version-outdated" || (!engine.availabilityState && engine.installed));

        return (
          <button
            key={engine.type}
            type="button"
            className={`provider-health-chip${isSelected ? " is-selected" : ""}${isClickable ? "" : " is-static"}`}
            onClick={() => {
              if (isClickable) {
                onSelectEngine?.(engine.type);
              }
            }}
            disabled={!isClickable}
            title={`${engine.displayName} — ${statusText || t("workspace.engineStatusLoading")}`}
          >
            <span className={`provider-health-dot provider-health-dot--${tone}`} aria-hidden />
            <EngineIcon engine={engine.type} size={12} />
            <span className="provider-health-name">{engine.shortName}</span>
            {statusText && (
              <span className="provider-health-status">{statusText}</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
