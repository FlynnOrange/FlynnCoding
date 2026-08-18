import { useTranslation } from "react-i18next";
import Plus from "lucide-react/dist/esm/icons/plus";
import Pencil from "lucide-react/dist/esm/icons/pencil";
import Trash2 from "lucide-react/dist/esm/icons/trash-2";
import type { UnifiedEngine, UnifiedProviderConfig } from "../types";
import { Button } from "@/components/ui/button";

interface UnifiedProviderListProps {
  providers: UnifiedProviderConfig[];
  loading: boolean;
  onAdd: () => void;
  onEdit: (provider: UnifiedProviderConfig) => void;
  onDelete: (provider: UnifiedProviderConfig) => void;
  onSwitch: (id: string, engine: UnifiedEngine) => void;
  currentClaudeId?: string;
  currentCodexId?: string;
}

const API_FORMAT_LABELS: Record<string, string> = {
  anthropic: "Anthropic Messages",
  "openai-responses": "OpenAI Responses",
  "openai-chat": "OpenAI Chat Completions",
  gemini: "Gemini Compatible",
};

function getDefaultModel(provider: UnifiedProviderConfig): string {
  return (
    provider.models?.find((model) => model.isDefault)?.id ??
    provider.models?.[0]?.id ??
    provider.model ??
    ""
  );
}

export function UnifiedProviderList({
  providers,
  loading,
  onAdd,
  onEdit,
  onDelete,
}: UnifiedProviderListProps) {
  const { t } = useTranslation();

  return (
    <section className="vendor-provider-list">
      <div className="vendor-list-header">
        <span className="vendor-list-title">模型供应商</span>
        <div className="vendor-list-actions">
          <Button size="sm" onClick={onAdd}>
            <Plus aria-hidden />
            添加供应商
          </Button>
        </div>
      </div>

      {loading && <div className="vendor-loading">{t("settings.loading")}</div>}

      {!loading && providers.length > 0 && (
        <div className="vendor-cards">
          {providers.map((provider) => {
            const defaultModel = getDefaultModel(provider);
            const modelCount = provider.models?.length || (provider.model ? 1 : 0);
            return (
              <div key={provider.id} className="vendor-card">
                <div className="vendor-card-info">
                  <div className="vendor-card-name">{provider.name}</div>
                  <div className="vendor-card-remark" title={provider.baseUrl}>
                    {API_FORMAT_LABELS[provider.apiFormat] ?? provider.apiFormat} · {provider.baseUrl}
                  </div>
                  <span className="vendor-badge">
                    模型：{defaultModel || "未设置"}{modelCount > 1 ? `，另有 ${modelCount - 1} 个` : ""}
                  </span>
                </div>
                <div className="vendor-card-actions">
                  <Button variant="ghost" size="icon-xs" onClick={() => onEdit(provider)} title={t("settings.vendor.edit")}>
                    <Pencil aria-hidden />
                  </Button>
                  <Button variant="ghost" size="icon-xs" className="hover:text-destructive" onClick={() => onDelete(provider)} title={t("settings.vendor.delete")}>
                    <Trash2 aria-hidden />
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {!loading && providers.length === 0 && (
        <div className="vendor-empty">还没有模型供应商。点击「添加供应商」配置一个。</div>
      )}
    </section>
  );
}
