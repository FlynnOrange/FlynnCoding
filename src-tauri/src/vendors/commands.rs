use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::process::Command;
use tokio::time::timeout;

use crate::app_paths;
use crate::backend::app_server::build_codex_path_env;
use crate::types::{CodexProviderConfig, ProviderConfig, UnifiedProviderConfig, UnifiedProviderModel};
use crate::utils::async_command;
#[cfg(windows)]
use crate::utils::async_command_with_console_visibility;

// ==================== Claude Settings Sync ====================

/// Fields in ~/.claude/settings.json that are managed by the system and should NOT be overwritten
const PROTECTED_SYSTEM_FIELDS: &[&str] = &[
    "mcpServers",
    "disabledMcpServers",
    "plugins",
    "trustedDirectories",
    "trustedFiles",
];

/// Fields that a provider's settingsConfig can manage (overwrite) in ~/.claude/settings.json
const PROVIDER_MANAGED_FIELDS: &[&str] = &[
    "env",
    "model",
    "alwaysThinkingEnabled",
    "codemossProviderId",
    "ccSwitchProviderId",
    "maxContextLengthTokens",
    "temperature",
    "topP",
    "topK",
];

const LOCAL_SETTINGS_PROVIDER_ID: &str = "__local_settings_json__";
const LOCAL_SETTINGS_PROVIDER_NAME: &str = "Local settings.json";
const LOCAL_SETTINGS_PROVIDER_REMARK: &str =
    "Use configuration directly from ~/.claude/settings.json";
const LOCAL_PROVIDER_MODEL_MAPPING_KEYS: &[&str] = &[
    "ANTHROPIC_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
];
const GEMINI_PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(8);
const GEMINI_DEFAULT_AUTH_MODE: &str = "login_google";

fn default_enabled_true() -> bool {
    true
}

fn default_gemini_auth_mode() -> String {
    GEMINI_DEFAULT_AUTH_MODE.to_string()
}

fn claude_settings_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Cannot determine home directory".to_string())?;
    Ok(home.join(".claude").join("settings.json"))
}

fn read_claude_settings() -> Result<serde_json::Map<String, Value>, String> {
    let path = claude_settings_path()?;
    if !path.exists() {
        return Ok(serde_json::Map::new());
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read claude settings: {}", e))?;
    if content.trim().is_empty() {
        return Ok(serde_json::Map::new());
    }
    let val: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse claude settings: {}", e))?;
    match val {
        Value::Object(map) => Ok(map),
        _ => Ok(serde_json::Map::new()),
    }
}

fn write_claude_settings(settings: &serde_json::Map<String, Value>) -> Result<(), String> {
    let path = claude_settings_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create claude settings dir: {}", e))?;
    }

    // Ensure env.CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
    let mut settings = settings.clone();
    let env = settings
        .entry("env")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if let Value::Object(ref mut env_map) = env {
        env_map.insert(
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
            Value::String("1".into()),
        );
    }

    let content = serde_json::to_string_pretty(&Value::Object(settings))
        .map_err(|e| format!("Failed to serialize claude settings: {}", e))?;

    // Atomic write: write to temp file first, then rename
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, &content)
        .map_err(|e| format!("Failed to write claude settings temp file: {}", e))?;
    std::fs::rename(&tmp_path, &path)
        .map_err(|e| format!("Failed to rename claude settings temp file: {}", e))
}

fn ensure_local_claude_settings_ready() -> Result<(), String> {
    let path = claude_settings_path()?;
    if !path.exists() {
        return Err("~/.claude/settings.json does not exist. Please create it first.".to_string());
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read ~/.claude/settings.json: {}", e))?;
    if content.trim().is_empty() {
        return Err("~/.claude/settings.json is empty. Please provide valid JSON.".to_string());
    }
    let value: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Invalid JSON in ~/.claude/settings.json: {}", e))?;
    if !value.is_object() {
        return Err("~/.claude/settings.json must contain a JSON object.".to_string());
    }
    Ok(())
}

fn extract_local_model_mapping_settings() -> Option<Value> {
    let settings = read_claude_settings().ok()?;
    let env = settings.get("env")?.as_object()?;

    let mut filtered_env = serde_json::Map::new();
    for key in LOCAL_PROVIDER_MODEL_MAPPING_KEYS {
        if let Some(value) = env.get(*key) {
            filtered_env.insert((*key).to_string(), value.clone());
        }
    }

    if filtered_env.is_empty() {
        return None;
    }

    let mut settings_config = serde_json::Map::new();
    settings_config.insert("env".into(), Value::Object(filtered_env));
    Some(Value::Object(settings_config))
}

fn build_local_provider(is_active: bool) -> ProviderConfig {
    ProviderConfig {
        id: LOCAL_SETTINGS_PROVIDER_ID.to_string(),
        name: LOCAL_SETTINGS_PROVIDER_NAME.to_string(),
        remark: Some(LOCAL_SETTINGS_PROVIDER_REMARK.to_string()),
        website_url: None,
        category: None,
        created_at: Some(0),
        is_active,
        source: None,
        is_local_provider: Some(true),
        settings_config: extract_local_model_mapping_settings(),
    }
}

/// Apply the active provider's settingsConfig to ~/.claude/settings.json
/// Uses incremental merge: provider-managed fields are overwritten, system fields are preserved
fn apply_provider_to_claude_settings(
    provider_value: &Value,
    provider_id: &str,
) -> Result<(), String> {
    let settings_config = match provider_value.get("settingsConfig") {
        Some(sc) if sc.is_object() => sc,
        _ => return Ok(()), // No settingsConfig, nothing to sync
    };

    let mut claude_settings = read_claude_settings()?;

    if let Value::Object(config_map) = settings_config {
        for (key, value) in config_map {
            if value.is_null() {
                continue;
            }
            if PROTECTED_SYSTEM_FIELDS.contains(&key.as_str()) {
                continue;
            }
            if PROVIDER_MANAGED_FIELDS.contains(&key.as_str()) {
                claude_settings.insert(key.clone(), value.clone());
            }
        }
    }

    // Tag with the provider ID for traceability
    claude_settings.insert(
        "codemossProviderId".into(),
        Value::String(provider_id.to_string()),
    );

    write_claude_settings(&claude_settings)
}

// ==================== Config File Types ====================

/// Represents the ~/.flynncoding/config.json file structure shared with idea-claude-code-gui
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
struct CodemossConfig {
    #[serde(default)]
    version: Option<Value>,
    #[serde(default)]
    claude: ClaudeSection,
    #[serde(default)]
    codex: CodexSection,
    #[serde(default)]
    gemini: GeminiSection,
    #[serde(default)]
    unified: UnifiedSection,
    /// Preserve all other top-level fields (mcpServers, agents, ui, etc.)
    #[serde(flatten)]
    extra: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
struct ClaudeSection {
    #[serde(default)]
    providers: HashMap<String, Value>,
    #[serde(default)]
    current: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
struct CodexSection {
    #[serde(default)]
    providers: HashMap<String, Value>,
    #[serde(default)]
    current: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct GeminiSection {
    #[serde(default = "default_enabled_true")]
    enabled: bool,
    #[serde(default)]
    env: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auth_mode: Option<String>,
}

impl Default for GeminiSection {
    fn default() -> Self {
        Self {
            enabled: true,
            env: HashMap::new(),
            auth_mode: Some(default_gemini_auth_mode()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
struct UnifiedSection {
    #[serde(default)]
    providers: HashMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_claude: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_codex: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClaudeCurrentConfig {
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    auth_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiVendorSettings {
    #[serde(default = "default_enabled_true")]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) env: BTreeMap<String, String>,
    #[serde(default = "default_gemini_auth_mode")]
    pub(crate) auth_mode: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiVendorPreflightCheck {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) status: String,
    pub(crate) message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiVendorPreflightResult {
    pub(crate) checks: Vec<GeminiVendorPreflightCheck>,
}

// ==================== Helpers ====================

fn config_path() -> PathBuf {
    app_paths::config_file_path().unwrap_or_else(|_| PathBuf::from("config.json"))
}

fn read_config() -> Result<CodemossConfig, String> {
    let path = config_path();
    if !path.exists() {
        return Ok(CodemossConfig::default());
    }
    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("Failed to read config: {}", e))?;
    if content.trim().is_empty() {
        return Ok(CodemossConfig::default());
    }
    serde_json::from_str(&content).map_err(|e| format!("Failed to parse config: {}", e))
}

fn write_config(config: &CodemossConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir: {}", e))?;
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    std::fs::write(&path, content).map_err(|e| format!("Failed to write config: {}", e))
}

fn provider_created_at(value: &Value) -> Option<i64> {
    value.get("createdAt").and_then(Value::as_i64)
}

fn next_provider_created_at(providers: &HashMap<String, Value>) -> i64 {
    let next_from_existing = providers
        .values()
        .filter_map(provider_created_at)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(next_from_existing);

    now_ms.max(next_from_existing)
}

fn updated_provider_created_at(
    existing_provider: Option<&Value>,
    updates_created_at: Option<i64>,
) -> Option<i64> {
    existing_provider
        .and_then(provider_created_at)
        .or(updates_created_at)
}

fn set_provider_created_at(value: &mut Value, created_at: i64) {
    if let Value::Object(map) = value {
        map.insert("createdAt".into(), Value::Number(created_at.into()));
    }
}

fn sort_claude_providers_by_created_at(providers: &mut [ProviderConfig]) {
    providers.sort_by(|a, b| {
        a.created_at
            .unwrap_or(0)
            .cmp(&b.created_at.unwrap_or(0))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn sort_codex_providers_by_created_at(providers: &mut [CodexProviderConfig]) {
    providers.sort_by(|a, b| {
        a.created_at
            .unwrap_or(0)
            .cmp(&b.created_at.unwrap_or(0))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn resolve_provider_name(config: &CodemossConfig, provider_id: &str) -> Option<String> {
    if provider_id == LOCAL_SETTINGS_PROVIDER_ID {
        return Some(LOCAL_SETTINGS_PROVIDER_NAME.to_string());
    }
    config
        .claude
        .providers
        .get(provider_id)
        .and_then(|provider| provider.get("name"))
        .and_then(|name| name.as_str())
        .map(String::from)
}

/// Convert a raw JSON Value from config.json providers map into ProviderConfig for frontend
fn value_to_claude_provider(
    id: &str,
    value: &Value,
    is_active: bool,
) -> Result<ProviderConfig, String> {
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let remark = value
        .get("remark")
        .and_then(|v| v.as_str())
        .map(String::from);
    let website_url = value
        .get("websiteUrl")
        .and_then(|v| v.as_str())
        .map(String::from);
    let category = value
        .get("category")
        .and_then(|v| v.as_str())
        .map(String::from);
    let created_at = value.get("createdAt").and_then(|v| v.as_i64());
    let source = value
        .get("source")
        .and_then(|v| v.as_str())
        .map(String::from);
    let is_local_provider = value.get("isLocalProvider").and_then(|v| v.as_bool());
    let settings_config = value.get("settingsConfig").cloned();

    Ok(ProviderConfig {
        id: id.to_string(),
        name,
        remark,
        website_url: website_url,
        category,
        created_at,
        is_active,
        source,
        is_local_provider,
        settings_config,
    })
}

/// Convert a ProviderConfig back to JSON Value for storage in config.json
fn claude_provider_to_value(provider: &ProviderConfig) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("id".into(), Value::String(provider.id.clone()));
    map.insert("name".into(), Value::String(provider.name.clone()));
    if let Some(ref remark) = provider.remark {
        map.insert("remark".into(), Value::String(remark.clone()));
    }
    if let Some(ref url) = provider.website_url {
        map.insert("websiteUrl".into(), Value::String(url.clone()));
    }
    if let Some(ref cat) = provider.category {
        map.insert("category".into(), Value::String(cat.clone()));
    }
    if let Some(ts) = provider.created_at {
        map.insert("createdAt".into(), Value::Number(ts.into()));
    }
    if let Some(ref src) = provider.source {
        map.insert("source".into(), Value::String(src.clone()));
    }
    if let Some(local) = provider.is_local_provider {
        map.insert("isLocalProvider".into(), Value::Bool(local));
    }
    if let Some(ref sc) = provider.settings_config {
        map.insert("settingsConfig".into(), sc.clone());
    }
    Value::Object(map)
}

fn value_to_codex_provider(
    id: &str,
    value: &Value,
    is_active: bool,
) -> Result<CodexProviderConfig, String> {
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let remark = value
        .get("remark")
        .and_then(|v| v.as_str())
        .map(String::from);
    let created_at = value.get("createdAt").and_then(|v| v.as_i64());
    let config_toml = value
        .get("configToml")
        .and_then(|v| v.as_str())
        .map(String::from);
    let auth_json = value
        .get("authJson")
        .and_then(|v| v.as_str())
        .map(String::from);
    let custom_models = value
        .get("customModels")
        .and_then(|v| serde_json::from_value(v.clone()).ok());

    Ok(CodexProviderConfig {
        id: id.to_string(),
        name,
        remark,
        created_at,
        is_active,
        config_toml,
        auth_json,
        custom_models,
    })
}

fn codex_provider_to_value(provider: &CodexProviderConfig) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("id".into(), Value::String(provider.id.clone()));
    map.insert("name".into(), Value::String(provider.name.clone()));
    if let Some(ref remark) = provider.remark {
        map.insert("remark".into(), Value::String(remark.clone()));
    }
    if let Some(ts) = provider.created_at {
        map.insert("createdAt".into(), Value::Number(ts.into()));
    }
    if let Some(ref toml) = provider.config_toml {
        map.insert("configToml".into(), Value::String(toml.clone()));
    }
    if let Some(ref auth) = provider.auth_json {
        map.insert("authJson".into(), Value::String(auth.clone()));
    }
    if let Some(ref models) = provider.custom_models {
        if let Ok(v) = serde_json::to_value(models) {
            map.insert("customModels".into(), v);
        }
    }
    Value::Object(map)
}

fn normalize_gemini_auth_mode(mode: &str) -> String {
    let normalized = mode.trim().to_lowercase();
    match normalized.as_str() {
        "custom"
        | "login_google"
        | "gemini_api_key"
        | "vertex_adc"
        | "vertex_service_account"
        | "vertex_api_key" => normalized,
        _ => GEMINI_DEFAULT_AUTH_MODE.to_string(),
    }
}

fn sanitize_env_map(input: BTreeMap<String, String>) -> HashMap<String, String> {
    let mut output = HashMap::new();
    for (key, value) in input {
        let normalized_key = key.trim();
        if normalized_key.is_empty() {
            continue;
        }
        output.insert(normalized_key.to_string(), value.trim().to_string());
    }
    output
}

fn build_preflight_command(candidate: &str) -> Command {
    #[cfg(windows)]
    {
        // Some .cmd/.bat wrappers can fail with hidden console + piped stdio.
        let lower = candidate.to_ascii_lowercase();
        if lower.ends_with(".cmd") || lower.ends_with(".bat") {
            return async_command_with_console_visibility(candidate, false);
        }
        return async_command(candidate);
    }
    #[cfg(not(windows))]
    {
        async_command(candidate)
    }
}

async fn run_preflight_probe(command_candidates: &[&str], args: &[&str]) -> Result<String, String> {
    let path_env = build_codex_path_env(None);
    let mut last_error: Option<String> = None;

    for candidate in command_candidates {
        let mut cmd: Command = build_preflight_command(candidate);
        if let Some(path) = &path_env {
            cmd.env("PATH", path);
        }
        cmd.args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        let output = match timeout(GEMINI_PREFLIGHT_TIMEOUT, cmd.output()).await {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                last_error = Some(format!("{} execution failed: {}", candidate, error));
                continue;
            }
            Err(_) => {
                last_error = Some(format!("{} timed out", candidate));
                continue;
            }
        };

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !stdout.is_empty() {
                return Ok(stdout);
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Ok(if stderr.is_empty() {
                "ok".to_string()
            } else {
                stderr
            });
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        last_error = Some(if !stderr.is_empty() {
            format!("{} failed: {}", candidate, stderr)
        } else if !stdout.is_empty() {
            format!("{} failed: {}", candidate, stdout)
        } else {
            format!("{} exited with status {}", candidate, output.status)
        });
    }

    Err(last_error.unwrap_or_else(|| "command probe failed".to_string()))
}

fn build_preflight_check(
    id: &str,
    label: &str,
    result: Result<String, String>,
) -> GeminiVendorPreflightCheck {
    match result {
        Ok(message) => GeminiVendorPreflightCheck {
            id: id.to_string(),
            label: label.to_string(),
            status: "pass".to_string(),
            message,
        },
        Err(message) => GeminiVendorPreflightCheck {
            id: id.to_string(),
            label: label.to_string(),
            status: "fail".to_string(),
            message,
        },
    }
}

// ==================== Claude Provider Commands ====================

#[tauri::command]
pub(crate) async fn vendor_get_claude_providers() -> Result<Vec<ProviderConfig>, String> {
    let config = read_config()?;
    let current = config.claude.current.as_deref();
    let mut regular_providers: Vec<ProviderConfig> = config
        .claude
        .providers
        .iter()
        .filter_map(|(id, value)| {
            if id == LOCAL_SETTINGS_PROVIDER_ID {
                return None;
            }
            let is_active = current == Some(id.as_str());
            value_to_claude_provider(id, value, is_active).ok()
        })
        .collect();
    sort_claude_providers_by_created_at(&mut regular_providers);

    let mut providers = Vec::with_capacity(regular_providers.len() + 1);
    providers.push(build_local_provider(
        current == Some(LOCAL_SETTINGS_PROVIDER_ID),
    ));
    providers.extend(regular_providers);

    Ok(providers)
}

#[tauri::command]
pub(crate) async fn vendor_get_current_claude_config() -> Result<ClaudeCurrentConfig, String> {
    let settings = read_claude_settings()?;

    let mut api_key = String::new();
    let mut auth_type = "none".to_string();
    let mut base_url = String::new();

    if let Some(env) = settings.get("env").and_then(|v| v.as_object()) {
        if let Some(token) = env.get("ANTHROPIC_AUTH_TOKEN").and_then(|v| v.as_str()) {
            if !token.is_empty() {
                api_key = token.to_string();
                auth_type = "auth_token".to_string();
            }
        }
        if api_key.is_empty() {
            if let Some(key) = env.get("ANTHROPIC_API_KEY").and_then(|v| v.as_str()) {
                if !key.is_empty() {
                    api_key = key.to_string();
                    auth_type = "api_key".to_string();
                }
            }
        }
        if let Some(url) = env.get("ANTHROPIC_BASE_URL").and_then(|v| v.as_str()) {
            base_url = url.to_string();
        }
    }

    let provider_id = settings
        .get("codemossProviderId")
        .and_then(|v| v.as_str())
        .map(String::from);
    let provider_name = provider_id.as_ref().and_then(|id| {
        read_config()
            .ok()
            .and_then(|config| resolve_provider_name(&config, id))
    });

    Ok(ClaudeCurrentConfig {
        api_key,
        base_url,
        auth_type,
        provider_id,
        provider_name,
    })
}

#[tauri::command]
pub(crate) async fn vendor_add_claude_provider(provider: ProviderConfig) -> Result<(), String> {
    if provider.id == LOCAL_SETTINGS_PROVIDER_ID {
        return Err("Reserved provider id".to_string());
    }
    let mut config = read_config()?;
    if config.claude.providers.contains_key(&provider.id) {
        return Err(format!("Provider with id {} already exists", provider.id));
    }
    let created_at = provider
        .created_at
        .unwrap_or_else(|| next_provider_created_at(&config.claude.providers));
    let mut provider_value = claude_provider_to_value(&provider);
    set_provider_created_at(&mut provider_value, created_at);
    config
        .claude
        .providers
        .insert(provider.id.clone(), provider_value);
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_update_claude_provider(
    id: String,
    updates: ProviderConfig,
) -> Result<(), String> {
    if id == LOCAL_SETTINGS_PROVIDER_ID {
        return Err("Local settings provider cannot be updated".to_string());
    }
    let mut config = read_config()?;
    if !config.claude.providers.contains_key(&id) {
        return Err(format!("Provider {} not found", id));
    }
    let existing_created_at =
        updated_provider_created_at(config.claude.providers.get(&id), updates.created_at);
    let mut provider_value = claude_provider_to_value(&updates);
    if let Some(created_at) = existing_created_at {
        set_provider_created_at(&mut provider_value, created_at);
    }
    config.claude.providers.insert(id, provider_value);
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_delete_claude_provider(id: String) -> Result<(), String> {
    if id == LOCAL_SETTINGS_PROVIDER_ID {
        return Err("Local settings provider cannot be deleted".to_string());
    }
    let mut config = read_config()?;
    if config.claude.providers.remove(&id).is_none() {
        return Err(format!("Provider {} not found", id));
    }
    if config.claude.current.as_ref() == Some(&id) {
        config.claude.current = None;
    }
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_switch_claude_provider(id: String) -> Result<(), String> {
    let mut config = read_config()?;
    if id == LOCAL_SETTINGS_PROVIDER_ID {
        ensure_local_claude_settings_ready()?;
        config.claude.current = Some(id);
        write_config(&config)?;
        return Ok(());
    }
    let provider_value = config
        .claude
        .providers
        .get(&id)
        .ok_or_else(|| format!("Provider {} not found", id))?
        .clone();
    config.claude.current = Some(id.clone());
    write_config(&config)?;

    // Sync the provider's settingsConfig to ~/.claude/settings.json
    apply_provider_to_claude_settings(&provider_value, &id)?;

    Ok(())
}

#[tauri::command]
pub(crate) async fn vendor_get_claude_always_thinking_enabled() -> Result<bool, String> {
    let settings = read_claude_settings()?;
    Ok(settings
        .get("alwaysThinkingEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false))
}

#[tauri::command]
pub(crate) async fn vendor_set_claude_always_thinking_enabled(enabled: bool) -> Result<(), String> {
    let mut settings = read_claude_settings()?;
    settings.insert("alwaysThinkingEnabled".into(), Value::Bool(enabled));
    write_claude_settings(&settings)
}

// ==================== Codex Provider Commands ====================

#[tauri::command]
pub(crate) async fn vendor_get_codex_providers() -> Result<Vec<CodexProviderConfig>, String> {
    let config = read_config()?;
    let current = config.codex.current.as_deref();
    let mut providers: Vec<CodexProviderConfig> = config
        .codex
        .providers
        .iter()
        .filter_map(|(id, value)| {
            let is_active = current == Some(id.as_str());
            value_to_codex_provider(id, value, is_active).ok()
        })
        .collect();
    sort_codex_providers_by_created_at(&mut providers);
    Ok(providers)
}

#[tauri::command]
pub(crate) async fn vendor_add_codex_provider(provider: CodexProviderConfig) -> Result<(), String> {
    let mut config = read_config()?;
    if config.codex.providers.contains_key(&provider.id) {
        return Err(format!(
            "Codex provider with id {} already exists",
            provider.id
        ));
    }
    let created_at = provider
        .created_at
        .unwrap_or_else(|| next_provider_created_at(&config.codex.providers));
    let mut provider_value = codex_provider_to_value(&provider);
    set_provider_created_at(&mut provider_value, created_at);
    config
        .codex
        .providers
        .insert(provider.id.clone(), provider_value);
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_update_codex_provider(
    id: String,
    updates: CodexProviderConfig,
) -> Result<(), String> {
    let mut config = read_config()?;
    if !config.codex.providers.contains_key(&id) {
        return Err(format!("Codex provider {} not found", id));
    }
    let existing_created_at =
        updated_provider_created_at(config.codex.providers.get(&id), updates.created_at);
    let mut provider_value = codex_provider_to_value(&updates);
    if let Some(created_at) = existing_created_at {
        set_provider_created_at(&mut provider_value, created_at);
    }
    config.codex.providers.insert(id, provider_value);
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_delete_codex_provider(id: String) -> Result<(), String> {
    let mut config = read_config()?;
    if config.codex.providers.remove(&id).is_none() {
        return Err(format!("Codex provider {} not found", id));
    }
    if config.codex.current.as_ref() == Some(&id) {
        config.codex.current = None;
    }
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_switch_codex_provider(id: String) -> Result<(), String> {
    let mut config = read_config()?;
    if !config.codex.providers.contains_key(&id) {
        return Err(format!("Codex provider {} not found", id));
    }
    config.codex.current = Some(id);
    write_config(&config)
}

// ==================== Gemini Vendor Commands ====================

#[tauri::command]
pub(crate) async fn vendor_get_gemini_settings() -> Result<GeminiVendorSettings, String> {
    let config = read_config()?;
    let mut env = BTreeMap::new();
    for (key, value) in config.gemini.env {
        let normalized_key = key.trim();
        if normalized_key.is_empty() {
            continue;
        }
        env.insert(normalized_key.to_string(), value);
    }
    Ok(GeminiVendorSettings {
        enabled: config.gemini.enabled,
        env,
        auth_mode: config
            .gemini
            .auth_mode
            .as_deref()
            .map(normalize_gemini_auth_mode)
            .unwrap_or_else(default_gemini_auth_mode),
    })
}

#[tauri::command]
pub(crate) async fn vendor_save_gemini_settings(
    settings: GeminiVendorSettings,
) -> Result<(), String> {
    let mut config = read_config()?;
    config.gemini = GeminiSection {
        enabled: settings.enabled,
        env: sanitize_env_map(settings.env),
        auth_mode: Some(normalize_gemini_auth_mode(&settings.auth_mode)),
    };
    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_gemini_preflight() -> Result<GeminiVendorPreflightResult, String> {
    let gemini_result =
        run_preflight_probe(&["gemini", "gemini.cmd", "gemini.exe"], &["--version"]).await;
    let node_result = run_preflight_probe(&["node", "node.exe"], &["--version"]).await;
    let npm_result = run_preflight_probe(&["npm", "npm.cmd", "npm.exe"], &["--version"]).await;

    let checks = vec![
        build_preflight_check("gemini_version", "Gemini CLI", gemini_result),
        build_preflight_check("node", "Node.js", node_result),
        build_preflight_check("npm", "npm", npm_result),
    ];

    Ok(GeminiVendorPreflightResult { checks })
}

// ==================== Unified Provider Commands ====================

fn normalize_api_format(api_format: &str) -> String {
    match api_format {
        "anthropic" | "openai-responses" | "openai-chat" | "gemini" => api_format.to_string(),
        _ => "openai-responses".to_string(),
    }
}

fn infer_api_format(base_url: &str) -> String {
    if base_url.trim_end_matches('/').ends_with("/anthropic") {
        "anthropic".to_string()
    } else {
        "openai-responses".to_string()
    }
}

fn normalize_unified_models(mut models: Vec<UnifiedProviderModel>, legacy_model: Option<&str>) -> Vec<UnifiedProviderModel> {
    if models.is_empty() {
        if let Some(model) = legacy_model.map(str::trim).filter(|m| !m.is_empty()) {
            models.push(UnifiedProviderModel {
                id: model.to_string(),
                label: Some(model.to_string()),
                is_default: Some(true),
            });
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut normalized: Vec<UnifiedProviderModel> = models
        .into_iter()
        .filter_map(|model| {
            let id = model.id.trim().to_string();
            if id.is_empty() || !seen.insert(id.clone()) {
                return None;
            }
            Some(UnifiedProviderModel {
                label: model
                    .label
                    .map(|label| label.trim().to_string())
                    .filter(|label| !label.is_empty())
                    .or_else(|| Some(id.clone())),
                id,
                is_default: model.is_default,
            })
        })
        .collect();

    if !normalized.is_empty()
        && !normalized
            .iter()
            .any(|model| model.is_default.unwrap_or(false))
    {
        normalized[0].is_default = Some(true);
    }
    normalized
}

fn unified_default_model(unified: &UnifiedProviderConfig) -> String {
    unified
        .models
        .iter()
        .find(|model| model.is_default.unwrap_or(false))
        .or_else(|| unified.models.first())
        .map(|model| model.id.clone())
        .or_else(|| unified.model.clone())
        .unwrap_or_default()
}

fn value_to_unified_provider(
    id: &str,
    value: &Value,
) -> Result<UnifiedProviderConfig, String> {
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let preset_id = value
        .get("presetId")
        .and_then(|v| v.as_str())
        .map(String::from);
    let api_key = value
        .get("apiKey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let base_url = value
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let model = value
        .get("model")
        .and_then(|v| v.as_str())
        .map(String::from);
    let api_format = value
        .get("apiFormat")
        .and_then(|v| v.as_str())
        .map(normalize_api_format)
        .unwrap_or_else(|| infer_api_format(&base_url));
    let models = value
        .get("models")
        .and_then(|v| serde_json::from_value::<Vec<UnifiedProviderModel>>(v.clone()).ok())
        .unwrap_or_default();
    let engines: Vec<String> = value
        .get("engines")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let created_at = value.get("createdAt").and_then(|v| v.as_i64());
    let claude_role_mapping = value.get("claudeRoleMapping").cloned();
    let codex_config_toml_override = value
        .get("codexConfigTomlOverride")
        .and_then(|v| v.as_str())
        .map(String::from);
    let codex_auth_json_override = value
        .get("codexAuthJsonOverride")
        .and_then(|v| v.as_str())
        .map(String::from);

    Ok(UnifiedProviderConfig {
        id: id.to_string(),
        name,
        preset_id,
        api_key,
        base_url,
        api_format,
        models: normalize_unified_models(models, model.as_deref()),
        created_at,
        model,
        engines,
        claude_role_mapping,
        codex_config_toml_override,
        codex_auth_json_override,
    })
}

fn unified_provider_to_value(provider: &UnifiedProviderConfig) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("id".into(), Value::String(provider.id.clone()));
    map.insert("name".into(), Value::String(provider.name.clone()));
    if let Some(ref preset) = provider.preset_id {
        map.insert("presetId".into(), Value::String(preset.clone()));
    }
    map.insert("apiKey".into(), Value::String(provider.api_key.clone()));
    map.insert(
        "baseUrl".into(),
        Value::String(provider.base_url.clone()),
    );
    map.insert("apiFormat".into(), Value::String(provider.api_format.clone()));
    let normalized_models = normalize_unified_models(provider.models.clone(), provider.model.as_deref());
    map.insert(
        "models".into(),
        serde_json::to_value(&normalized_models).unwrap_or_else(|_| Value::Array(Vec::new())),
    );
    map.insert("model".into(), Value::String(unified_default_model(provider)));
    map.insert(
        "engines".into(),
        Value::Array(
            provider
                .engines
                .iter()
                .map(|e| Value::String(e.clone()))
                .collect(),
        ),
    );
    if let Some(ts) = provider.created_at {
        map.insert("createdAt".into(), Value::Number(ts.into()));
    }
    if let Some(ref mapping) = provider.claude_role_mapping {
        map.insert("claudeRoleMapping".into(), mapping.clone());
    }
    if let Some(ref toml_override) = provider.codex_config_toml_override {
        map.insert(
            "codexConfigTomlOverride".into(),
            Value::String(toml_override.clone()),
        );
    }
    if let Some(ref auth_override) = provider.codex_auth_json_override {
        map.insert(
            "codexAuthJsonOverride".into(),
            Value::String(auth_override.clone()),
        );
    }
    Value::Object(map)
}

/// Generate a Claude ProviderConfig from a unified provider (mirrors frontend generator)
fn generate_claude_provider(unified: &UnifiedProviderConfig) -> ProviderConfig {
    let default_model = unified_default_model(unified);
    let role_mapping = unified.claude_role_mapping.as_ref();
    let get_role = |key: &str| -> String {
        role_mapping
            .and_then(|m| m.get(key))
            .and_then(|v| v.as_str())
            .map(String::from)
            .unwrap_or_else(|| default_model.clone())
    };

    let mut env = serde_json::Map::new();
    env.insert(
        "ANTHROPIC_AUTH_TOKEN".into(),
        Value::String(unified.api_key.clone()),
    );
    env.insert(
        "ANTHROPIC_BASE_URL".into(),
        Value::String(unified.base_url.clone()),
    );
    env.insert(
        "ANTHROPIC_MODEL".into(),
        Value::String(default_model.clone()),
    );
    env.insert(
        "ANTHROPIC_DEFAULT_SONNET_MODEL".into(),
        Value::String(get_role("sonnet")),
    );
    env.insert(
        "ANTHROPIC_DEFAULT_OPUS_MODEL".into(),
        Value::String(get_role("opus")),
    );
    env.insert(
        "ANTHROPIC_DEFAULT_HAIKU_MODEL".into(),
        Value::String(get_role("haiku")),
    );

    ProviderConfig {
        id: unified.id.clone(),
        name: unified.name.clone(),
        remark: None,
        website_url: None,
        category: None,
        created_at: unified.created_at,
        is_active: false,
        source: None,
        is_local_provider: None,
        settings_config: Some(Value::Object(serde_json::Map::from_iter([(
            "env".to_string(),
            Value::Object(env),
        )]))),
    }
}

/// Generate a Codex ProviderConfig from a unified provider (mirrors frontend generator)
fn generate_codex_provider(unified: &UnifiedProviderConfig) -> CodexProviderConfig {
    // Resolve codex base URL: strip /anthropic suffix if no explicit override
    let codex_base_url = {
        let url = &unified.base_url;
        if url.ends_with("/anthropic") {
            url.trim_end_matches("/anthropic").to_string()
        } else {
            url.clone()
        }
    };

    let default_model = unified_default_model(unified);
    let wire_api = match unified.api_format.as_str() {
        "openai-chat" => "chat",
        _ => "responses",
    };

    let config_toml = unified
        .codex_config_toml_override
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            format!(
                r#"disable_response_storage = true
	model = "{}"
	model_provider = "crs"

	[model_providers.crs]
	base_url = "{}"
	name = "crs"
	requires_openai_auth = true
	wire_api = "{}""#,
                default_model, codex_base_url, wire_api
            )
        });

    let auth_json = unified
        .codex_auth_json_override
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            serde_json::to_string_pretty(&serde_json::json!({
                "OPENAI_API_KEY": unified.api_key
            }))
            .unwrap_or_default()
        });

    CodexProviderConfig {
        id: unified.id.clone(),
        name: unified.name.clone(),
        remark: None,
        created_at: unified.created_at,
        is_active: false,
        config_toml: Some(config_toml),
        auth_json: Some(auth_json),
        custom_models: Some(
            normalize_unified_models(unified.models.clone(), unified.model.as_deref())
                .into_iter()
                .map(|model| crate::types::CodexCustomModel {
                    id: model.id.clone(),
                    label: model.label.unwrap_or(model.id),
                    description: None,
                })
                .collect(),
        ),
    }
}

fn unified_runtime_engines(provider: &UnifiedProviderConfig) -> Vec<String> {
    match provider.api_format.as_str() {
        "anthropic" => vec!["claude".to_string()],
        "gemini" => vec!["gemini".to_string()],
        _ => vec!["codex".to_string()],
    }
}

fn sort_unified_providers_by_created_at(providers: &mut [UnifiedProviderConfig]) {
    providers.sort_by(|a, b| {
        a.created_at
            .unwrap_or(0)
            .cmp(&b.created_at.unwrap_or(0))
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[tauri::command]
pub(crate) async fn vendor_probe_unified_provider_models(
    base_url: String,
    api_key: String,
    api_format: String,
) -> Result<Vec<UnifiedProviderModel>, String> {
    let api_format = normalize_api_format(&api_format);
    if api_format == "anthropic" {
        return Err("当前供应商格式通常不提供标准模型列表接口，请手动添加模型 ID。".to_string());
    }

    let endpoint = match api_format.as_str() {
        "gemini" => {
            let base = base_url.trim_end_matches('/');
            format!("{}/models?key={}", base, api_key)
        }
        _ => {
            let base = base_url.trim_end_matches('/');
            format!("{}/models", base)
        }
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| format!("创建请求客户端失败: {}", error))?;

    let mut request = client.get(endpoint);
    if api_format != "gemini" {
        request = request.bearer_auth(api_key);
    }

    let response = request
        .send()
        .await
        .map_err(|error| format!("连接模型接口失败: {}", error))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("读取模型接口响应失败: {}", error))?;
    if !status.is_success() {
        return Err(format!("模型接口返回失败: HTTP {}", status.as_u16()));
    }

    let value: Value = serde_json::from_str(&body)
        .map_err(|_| "模型接口返回格式无法识别".to_string())?;

    let mut ids = Vec::new();
    if let Some(data) = value.get("data").and_then(|v| v.as_array()) {
        for item in data {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                ids.push(id.to_string());
            }
        }
    } else if let Some(models) = value.get("models").and_then(|v| v.as_array()) {
        for item in models {
            if let Some(name) = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(|v| v.as_str())
            {
                ids.push(name.trim_start_matches("models/").to_string());
            }
        }
    }

    let models = normalize_unified_models(
        ids.into_iter()
            .map(|id| UnifiedProviderModel {
                label: Some(id.clone()),
                id,
                is_default: None,
            })
            .collect(),
        None,
    );

    if models.is_empty() {
        return Err("没有从模型接口中解析到模型 ID".to_string());
    }
    Ok(models)
}

#[tauri::command]
pub(crate) async fn vendor_get_unified_providers() -> Result<Vec<UnifiedProviderConfig>, String> {
    let config = read_config()?;
    let mut providers: Vec<UnifiedProviderConfig> = config
        .unified
        .providers
        .iter()
        .filter_map(|(id, value)| value_to_unified_provider(id, value).ok())
        .collect();
    sort_unified_providers_by_created_at(&mut providers);
    Ok(providers)
}

#[tauri::command]
pub(crate) async fn vendor_add_unified_provider(
    provider: UnifiedProviderConfig,
) -> Result<(), String> {
    let mut config = read_config()?;
    if config.unified.providers.contains_key(&provider.id) {
        return Err(format!(
            "Unified provider with id {} already exists",
            provider.id
        ));
    }
    let created_at = provider
        .created_at
        .unwrap_or_else(|| next_provider_created_at(&config.unified.providers));
    let mut provider_value = unified_provider_to_value(&provider);
    set_provider_created_at(&mut provider_value, created_at);
    config
        .unified
        .providers
        .insert(provider.id.clone(), provider_value);

    // Sync to engine-specific providers internally based on API format.
    let engines: Vec<String> = unified_runtime_engines(&provider);
    for engine in &engines {
        match engine.as_str() {
            "claude" => {
                let claude_provider = generate_claude_provider(&provider);
                let mut claude_value = claude_provider_to_value(&claude_provider);
                set_provider_created_at(&mut claude_value, created_at);
                config
                    .claude
                    .providers
                    .insert(provider.id.clone(), claude_value);
            }
            "codex" => {
                let codex_provider = generate_codex_provider(&provider);
                let mut codex_value = codex_provider_to_value(&codex_provider);
                set_provider_created_at(&mut codex_value, created_at);
                config
                    .codex
                    .providers
                    .insert(provider.id.clone(), codex_value);
            }
            _ => {}
        }
    }

    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_update_unified_provider(
    id: String,
    updates: UnifiedProviderConfig,
) -> Result<(), String> {
    let mut config = read_config()?;
    if !config.unified.providers.contains_key(&id) {
        return Err(format!("Unified provider {} not found", id));
    }
    let existing_created_at =
        updated_provider_created_at(config.unified.providers.get(&id), updates.created_at);
    let mut provider_value = unified_provider_to_value(&updates);
    if let Some(created_at) = existing_created_at {
        set_provider_created_at(&mut provider_value, created_at);
    }
    config
        .unified
        .providers
        .insert(id.clone(), provider_value);

    // Remove old engine-specific entries, then re-add for current engines
    config.claude.providers.remove(&id);
    config.codex.providers.remove(&id);

    let created_at = existing_created_at.or(updates.created_at);
    for engine in unified_runtime_engines(&updates) {
        match engine.as_str() {
            "claude" => {
                let mut updated = updates.clone();
                updated.created_at = created_at;
                let claude_provider = generate_claude_provider(&updated);
                let mut claude_value = claude_provider_to_value(&claude_provider);
                if let Some(ca) = created_at {
                    set_provider_created_at(&mut claude_value, ca);
                }
                config.claude.providers.insert(id.clone(), claude_value);
            }
            "codex" => {
                let mut updated = updates.clone();
                updated.created_at = created_at;
                let codex_provider = generate_codex_provider(&updated);
                let mut codex_value = codex_provider_to_value(&codex_provider);
                if let Some(ca) = created_at {
                    set_provider_created_at(&mut codex_value, ca);
                }
                config.codex.providers.insert(id.clone(), codex_value);
            }
            _ => {}
        }
    }

    // Clear current pointer if the provider was removed from that engine
    let runtime_engines = unified_runtime_engines(&updates);
    if !runtime_engines.iter().any(|e| e == "claude") {
        if config.claude.current.as_ref() == Some(&id) {
            config.claude.current = None;
        }
    }
    if !runtime_engines.iter().any(|e| e == "codex") {
        if config.codex.current.as_ref() == Some(&id) {
            config.codex.current = None;
        }
    }

    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_delete_unified_provider(id: String) -> Result<(), String> {
    let mut config = read_config()?;
    if config.unified.providers.remove(&id).is_none() {
        return Err(format!("Unified provider {} not found", id));
    }

    // Also remove from engine-specific providers
    config.claude.providers.remove(&id);
    config.codex.providers.remove(&id);

    if config.claude.current.as_ref() == Some(&id) {
        config.claude.current = None;
    }
    if config.codex.current.as_ref() == Some(&id) {
        config.codex.current = None;
    }
    if config.unified.current_claude.as_ref() == Some(&id) {
        config.unified.current_claude = None;
    }
    if config.unified.current_codex.as_ref() == Some(&id) {
        config.unified.current_codex = None;
    }

    write_config(&config)
}

#[tauri::command]
pub(crate) async fn vendor_switch_unified_provider(
    id: String,
    engine: String,
) -> Result<(), String> {
    match engine.as_str() {
        "claude" => {
            vendor_switch_claude_provider(id.clone()).await?;
            let mut config = read_config()?;
            config.unified.current_claude = Some(id);
            write_config(&config)?;
        }
        "codex" => {
            vendor_switch_codex_provider(id.clone()).await?;
            let mut config = read_config()?;
            config.unified.current_codex = Some(id);
            write_config(&config)?;
        }
        _ => {
            return Err(format!("Unknown engine: {}", engine));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn codex_provider(id: &str, created_at: Option<i64>) -> CodexProviderConfig {
        CodexProviderConfig {
            id: id.to_string(),
            name: id.to_string(),
            remark: None,
            created_at,
            is_active: false,
            config_toml: None,
            auth_json: None,
            custom_models: None,
        }
    }

    #[test]
    fn provider_order_uses_stable_tie_breaker_when_created_at_is_missing() {
        let mut providers = vec![
            codex_provider("provider-c", None),
            codex_provider("provider-a", None),
            codex_provider("provider-b", None),
        ];

        sort_codex_providers_by_created_at(&mut providers);

        let ordered_ids: Vec<&str> = providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect();
        assert_eq!(ordered_ids, vec!["provider-a", "provider-b", "provider-c"]);
    }

    #[test]
    fn provider_order_keeps_created_at_before_tie_breaker() {
        let mut providers = vec![
            codex_provider("provider-c", Some(30)),
            codex_provider("provider-b", Some(10)),
            codex_provider("provider-a", Some(10)),
        ];

        sort_codex_providers_by_created_at(&mut providers);

        let ordered_ids: Vec<&str> = providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect();
        assert_eq!(ordered_ids, vec!["provider-a", "provider-b", "provider-c"]);
    }

    #[test]
    fn next_provider_created_at_appends_after_existing_timestamps() {
        let providers = HashMap::from([
            ("first".to_string(), json!({ "createdAt": 100 })),
            ("second".to_string(), json!({ "createdAt": 120 })),
        ]);

        assert!(next_provider_created_at(&providers) > 120);
    }

    #[test]
    fn set_provider_created_at_overwrites_storage_value() {
        let mut value = json!({ "name": "Provider", "createdAt": 10 });

        set_provider_created_at(&mut value, 42);

        assert_eq!(provider_created_at(&value), Some(42));
    }

    #[test]
    fn updated_provider_created_at_keeps_existing_order_timestamp() {
        let existing = json!({ "name": "Provider", "createdAt": 10 });

        let created_at = updated_provider_created_at(Some(&existing), Some(42));

        assert_eq!(created_at, Some(10));
    }
}
