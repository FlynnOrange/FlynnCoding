import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import Eye from "lucide-react/dist/esm/icons/eye";
import EyeOff from "lucide-react/dist/esm/icons/eye-off";
import Plus from "lucide-react/dist/esm/icons/plus";
import Trash2 from "lucide-react/dist/esm/icons/trash-2";
import Check from "lucide-react/dist/esm/icons/check";
import type {
  UnifiedProviderApiFormat,
  UnifiedProviderConfig,
  UnifiedProviderModel,
} from "../types";
import { UNIFIED_PROVIDER_PRESETS } from "../types";
import { probeUnifiedProviderModels } from "../../../services/tauri";

interface UnifiedProviderDialogProps {
  isOpen: boolean;
  provider: UnifiedProviderConfig | null;
  onClose: () => void;
  onSave: (provider: UnifiedProviderConfig) => void;
}

const API_FORMAT_OPTIONS: Array<{
  value: UnifiedProviderApiFormat;
  label: string;
}> = [
  { value: "anthropic", label: "Anthropic Messages (/v1/messages)" },
  { value: "openai-responses", label: "OpenAI Responses (/v1/responses)" },
  { value: "openai-chat", label: "OpenAI Chat Completions (/v1/chat/completions)" },
  { value: "gemini", label: "Gemini Compatible" },
];

function normalizeModels(models: UnifiedProviderModel[], legacyModel?: string): UnifiedProviderModel[] {
  const source = models.length > 0
    ? models
    : legacyModel?.trim()
      ? [{ id: legacyModel.trim(), label: legacyModel.trim(), isDefault: true }]
      : [];
  const seen = new Set<string>();
  const normalized = source
    .map((item) => ({
      ...item,
      id: item.id.trim(),
      label: item.label?.trim() || item.id.trim(),
    }))
    .filter((item) => {
      if (!item.id || seen.has(item.id)) return false;
      seen.add(item.id);
      return true;
    });
  if (normalized.length > 0 && !normalized.some((item) => item.isDefault)) {
    normalized[0] = { ...normalized[0], isDefault: true };
  }
  return normalized;
}

function inferApiFormat(provider: UnifiedProviderConfig | null): UnifiedProviderApiFormat {
  if (provider?.apiFormat) return provider.apiFormat;
  if (provider?.baseUrl.endsWith("/anthropic")) return "anthropic";
  return "openai-responses";
}

export function UnifiedProviderDialog({
  isOpen,
  provider,
  onClose,
  onSave,
}: UnifiedProviderDialogProps) {
  const { t } = useTranslation();
  const isAdding = !provider;

  const [presetId, setPresetId] = useState("custom");
  const [name, setName] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [apiFormat, setApiFormat] = useState<UnifiedProviderApiFormat>("openai-responses");
  const [models, setModels] = useState<UnifiedProviderModel[]>([]);
  const [newModelId, setNewModelId] = useState("");
  const [showApiKey, setShowApiKey] = useState(false);
  const [loadingModels, setLoadingModels] = useState(false);
  const [modelLoadError, setModelLoadError] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    if (provider) {
      setPresetId(provider.presetId ?? "custom");
      setName(provider.name);
      setApiKey(provider.apiKey);
      setBaseUrl(provider.baseUrl);
      setApiFormat(inferApiFormat(provider));
      setModels(normalizeModels(provider.models ?? [], provider.model));
    } else {
      setPresetId("custom");
      setName("");
      setApiKey("");
      setBaseUrl("");
      setApiFormat("openai-responses");
      setModels([]);
    }
    setNewModelId("");
    setShowApiKey(false);
    setLoadingModels(false);
    setModelLoadError(null);
  }, [isOpen, provider]);

  useEffect(() => {
    if (!isOpen) return;
    const handleEscape = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleEscape);
    return () => window.removeEventListener("keydown", handleEscape);
  }, [isOpen, onClose]);

  const defaultModelId = useMemo(
    () => models.find((item) => item.isDefault)?.id ?? models[0]?.id ?? "",
    [models],
  );

  const handlePresetChange = (id: string) => {
    const preset = UNIFIED_PROVIDER_PRESETS.find((p) => p.id === id);
    if (!preset) return;
    setPresetId(id);
    if (id !== "custom") {
      setName(t(preset.nameKey));
      setBaseUrl(preset.baseUrl);
      setApiFormat(preset.apiFormat);
      setModels(normalizeModels(
        preset.models.map((model, index) => ({
          id: model,
          label: model,
          isDefault: index === 0 || model === preset.defaultModel,
        })),
      ));
    }
  };

  const handleAddModel = () => {
    const id = newModelId.trim();
    if (!id || models.some((item) => item.id === id)) return;
    setModels((prev) => normalizeModels([
      ...prev,
      { id, label: id, isDefault: prev.length === 0 },
    ]));
    setNewModelId("");
    setModelLoadError(null);
  };

  const handleRemoveModel = (id: string) => {
    setModels((prev) => normalizeModels(prev.filter((item) => item.id !== id)));
  };

  const handleSetDefaultModel = (id: string) => {
    setModels((prev) => prev.map((item) => ({ ...item, isDefault: item.id === id })));
  };

  const handleProbeModels = async () => {
    if (!baseUrl.trim() || !apiKey.trim() || !apiFormat) return;
    setLoadingModels(true);
    setModelLoadError(null);
    try {
      const loaded = await probeUnifiedProviderModels(baseUrl.trim(), apiKey.trim(), apiFormat);
      const normalized = normalizeModels(loaded);
      if (normalized.length === 0) {
        setModelLoadError(t("settings.vendor.unified.modelProbeEmpty"));
        return;
      }
      setModels(normalized);
    } catch (error) {
      setModelLoadError(error instanceof Error ? error.message : String(error));
    } finally {
      setLoadingModels(false);
    }
  };

  const handleSave = () => {
    const normalizedModels = normalizeModels(models);
    const defaultModel = normalizedModels.find((item) => item.isDefault)?.id ?? normalizedModels[0]?.id ?? "";
    const config: UnifiedProviderConfig = {
      id: provider?.id ?? "",
      name: name.trim(),
      presetId: presetId !== "custom" ? presetId : undefined,
      apiKey: apiKey.trim(),
      baseUrl: baseUrl.trim(),
      apiFormat,
      models: normalizedModels,
      model: defaultModel,
      engines: apiFormat === "anthropic" ? ["claude"] : apiFormat === "gemini" ? ["gemini"] : ["codex"],
      createdAt: provider?.createdAt,
    };
    onSave(config);
  };

  if (!isOpen) return null;

  const canProbeModels = baseUrl.trim() && apiKey.trim() && apiFormat && !loadingModels;
  const canSave = name.trim() && apiKey.trim() && baseUrl.trim() && apiFormat && models.length > 0;

  return (
    <div className="vendor-dialog-overlay" onClick={onClose}>
      <div className="vendor-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="vendor-dialog-header">
          <div>
            <h3>{isAdding ? "添加模型供应商" : "编辑模型供应商"}</h3>
            <p className="vendor-hint">配置一个完全自定义的 API 端点和初始模型。</p>
          </div>
          <button
            type="button"
            className="vendor-dialog-close"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            &times;
          </button>
        </div>

        <div className="vendor-dialog-body">
          <div className="vendor-form-group">
            <label>{t("settings.vendor.unified.preset")}</label>
            <select
              className="vendor-input"
              value={presetId}
              onChange={(e) => handlePresetChange(e.target.value)}
            >
              {UNIFIED_PROVIDER_PRESETS.map((preset) => (
                <option key={preset.id} value={preset.id}>
                  {t(preset.nameKey)}
                </option>
              ))}
            </select>
          </div>

          <div className="vendor-form-group">
            <label>
              名称 <span className="vendor-required">*</span>
            </label>
            <input
              type="text"
              className="vendor-input"
              placeholder="如：智谱 GLM"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>

          <div className="vendor-form-group">
            <label>
              Base URL <span className="vendor-required">*</span>
            </label>
            <input
              type="text"
              className="vendor-input"
              placeholder="https://api.example.com/v1"
              value={baseUrl}
              onChange={(e) => setBaseUrl(e.target.value)}
            />
          </div>

          <div className="vendor-form-group">
            <label>
              API Key <span className="vendor-required">*</span>
            </label>
            <div className="vendor-input-row">
              <input
                type={showApiKey ? "text" : "password"}
                className="vendor-input"
                placeholder="输入 API Key"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
              />
              <button
                type="button"
                className="vendor-btn-icon"
                onClick={() => setShowApiKey((s) => !s)}
                title={showApiKey ? t("settings.vendor.hide") : t("settings.vendor.show")}
              >
                {showApiKey ? <EyeOff size={14} /> : <Eye size={14} />}
              </button>
            </div>
          </div>

          <div className="vendor-form-group">
            <label>
              API 格式 <span className="vendor-required">*</span>
            </label>
            <select
              className="vendor-input"
              value={apiFormat}
              onChange={(e) => setApiFormat(e.target.value as UnifiedProviderApiFormat)}
            >
              {API_FORMAT_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>

          <div className="vendor-form-group">
            <div className="vendor-model-list-header">
              <label>
                模型列表 <span className="vendor-required">*</span>
              </label>
              <button
                type="button"
                className="vendor-btn-enable"
                disabled={!canProbeModels}
                onClick={handleProbeModels}
              >
                {loadingModels ? "加载中..." : "自动加载模型"}
              </button>
            </div>

            <div className="vendor-model-list-box">
              {models.length > 0 ? (
                models.map((item) => (
                  <div key={item.id} className="vendor-model-list-item">
                    <button
                      type="button"
                      className="vendor-btn-icon"
                      title="设为默认模型"
                      onClick={() => handleSetDefaultModel(item.id)}
                    >
                      {item.id === defaultModelId ? <Check size={14} /> : null}
                    </button>
                    <span className="vendor-model-list-id">{item.id}</span>
                    {item.id === defaultModelId && <span className="vendor-badge">默认</span>}
                    <button
                      type="button"
                      className="vendor-btn-icon vendor-btn-danger"
                      title="删除模型"
                      onClick={() => handleRemoveModel(item.id)}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                ))
              ) : (
                <div className="vendor-empty">请自动加载模型，或手动添加至少一个模型 ID。</div>
              )}
            </div>

            <div className="vendor-input-row">
              <input
                type="text"
                className="vendor-input"
                placeholder="输入 model id，例如 glm-5.2"
                value={newModelId}
                onChange={(e) => setNewModelId(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    handleAddModel();
                  }
                }}
              />
              <button type="button" className="vendor-btn-add" onClick={handleAddModel}>
                <Plus size={14} />
                添加模型
              </button>
            </div>
            {modelLoadError && <small className="vendor-hint vendor-error-text">{modelLoadError}</small>}
          </div>
        </div>

        <div className="vendor-dialog-footer">
          <button type="button" className="vendor-btn-cancel" onClick={onClose}>
            {t("settings.vendor.cancel")}
          </button>
          <button
            type="button"
            className="vendor-btn-save"
            onClick={handleSave}
            disabled={!canSave}
          >
            {isAdding ? "添加供应商" : t("settings.vendor.dialog.saveChanges")}
          </button>
        </div>
      </div>
    </div>
  );
}
