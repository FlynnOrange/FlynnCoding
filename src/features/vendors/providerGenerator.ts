/**
 * Configuration generators — convert a UnifiedProviderConfig into
 * engine-specific formats (Claude settingsConfig / Codex config.toml + auth.json).
 *
 * When an override is present on the unified provider, it is used as-is.
 * Otherwise the generator synthesizes the config from the supplier fields.
 */

import type {
  CodexCustomModel,
  CodexProviderConfig,
  ProviderConfig,
  UnifiedProviderConfig,
  UnifiedProviderModel,
  UnifiedProviderPreset,
} from "./types";
import { UNIFIED_PROVIDER_PRESETS } from "./types";

/** Find a preset by id, falling back to "custom". */
export function findPreset(presetId: string | undefined): UnifiedProviderPreset {
  if (!presetId) return UNIFIED_PROVIDER_PRESETS[0];
  return (
    UNIFIED_PROVIDER_PRESETS.find((p) => p.id === presetId) ??
    UNIFIED_PROVIDER_PRESETS[0]
  );
}

function normalizeModels(provider: UnifiedProviderConfig): UnifiedProviderModel[] {
  const models = provider.models?.length
    ? provider.models
    : provider.model
      ? [{ id: provider.model, label: provider.model, isDefault: true }]
      : [];
  return models.map((model, index) => ({
    ...model,
    label: model.label || model.id,
    isDefault: model.isDefault || index === 0,
  }));
}

function defaultModel(provider: UnifiedProviderConfig): string {
  const models = normalizeModels(provider);
  return models.find((model) => model.isDefault)?.id ?? models[0]?.id ?? provider.model ?? "";
}

/** Resolve the Codex base URL for a provider. */
export function resolveCodexBaseUrl(provider: UnifiedProviderConfig): string {
  const preset = findPreset(provider.presetId);
  return preset.codexBaseUrl || provider.baseUrl.replace(/\/anthropic$/, "");
}

/** Generate a Claude ProviderConfig from a unified provider. */
export function generateClaudeConfig(
  provider: UnifiedProviderConfig,
): ProviderConfig {
  const model = defaultModel(provider);
  const roleMapping = provider.claudeRoleMapping;
  const sonnet = roleMapping?.sonnet || model;
  const opus = roleMapping?.opus || model;
  const haiku = roleMapping?.haiku || model;

  const env: Record<string, string> = {
    ANTHROPIC_AUTH_TOKEN: provider.apiKey,
    ANTHROPIC_BASE_URL: provider.baseUrl,
    ANTHROPIC_MODEL: model,
    ANTHROPIC_DEFAULT_SONNET_MODEL: sonnet,
    ANTHROPIC_DEFAULT_OPUS_MODEL: opus,
    ANTHROPIC_DEFAULT_HAIKU_MODEL: haiku,
  };

  return {
    id: provider.id,
    name: provider.name,
    settingsConfig: { env },
    createdAt: provider.createdAt,
  };
}

/** Generate a Codex ProviderConfig from a unified provider. */
export function generateCodexConfig(
  provider: UnifiedProviderConfig,
): CodexProviderConfig {
  const codexBaseUrl = resolveCodexBaseUrl(provider);
  const model = defaultModel(provider);
  const wireApi = provider.apiFormat === "openai-chat" ? "chat" : "responses";

  const configToml =
    provider.codexConfigTomlOverride?.trim() ||
    `disable_response_storage = true
model = "${model}"
model_provider = "crs"

[model_providers.crs]
base_url = "${codexBaseUrl}"
name = "crs"
requires_openai_auth = true
wire_api = "${wireApi}"`;

  const authJson =
    provider.codexAuthJsonOverride?.trim() ||
    JSON.stringify(
      { OPENAI_API_KEY: provider.apiKey },
      null,
      2,
    );

  const customModels: CodexCustomModel[] = normalizeModels(provider).map((item) => ({
    id: item.id,
    label: item.label || item.id,
  }));

  return {
    id: provider.id,
    name: provider.name,
    configToml,
    authJson,
    customModels,
    createdAt: provider.createdAt,
  };
}

export function hasClaudeManualOverride(provider: UnifiedProviderConfig): boolean {
  return provider.claudeRoleMapping !== undefined;
}

export function hasCodexManualOverride(provider: UnifiedProviderConfig): boolean {
  return (
    provider.codexConfigTomlOverride !== undefined &&
    provider.codexConfigTomlOverride.trim().length > 0
  );
}
