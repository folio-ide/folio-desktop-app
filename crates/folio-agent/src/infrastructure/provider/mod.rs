//! LLM provider adapters (Gemini, OpenAI-compatible, Anthropic, `OpenRouter`, Ollama)
//! with real-time SSE streaming, token usage reporting, and model discovery.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::AgentError;
use crate::infrastructure::tools::AgentMode;


mod backends;
use backends::{request_anthropic_streaming, request_gemini_streaming, request_openai_streaming};

/// Supported LLM provider backends for native Folio agent threads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentProviderKind {
    /// Google Gemini REST API (`GEMINI_API_KEY`).
    #[default]
    Gemini,
    /// OpenAI-compatible Chat Completions API (`OPENAI_API_KEY` or custom base URL).
    OpenAi,
    /// Anthropic Messages API (`ANTHROPIC_API_KEY`).
    Anthropic,
    /// `OpenRouter` gateway (`OPENROUTER_API_KEY`).
    OpenRouter,
    /// Local Ollama server (`http://localhost:11434/v1`, no API key required).
    Ollama,
}

impl AgentProviderKind {
    /// All built-in provider variants in display order.
    pub const ALL: &'static [Self] = &[
        Self::Gemini,
        Self::OpenAi,
        Self::Anthropic,
        Self::OpenRouter,
        Self::Ollama,
    ];

    /// Stable config identifier string.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::OpenRouter => "open_router",
            Self::Ollama => "ollama",
        }
    }

    /// Parses a provider config string (defaults to [`Self::Gemini`]).
    #[must_use]
    pub fn from_id(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "openai" => Self::OpenAi,
            "anthropic" | "claude" => Self::Anthropic,
            "open_router" | "openrouter" => Self::OpenRouter,
            "ollama" | "local" => Self::Ollama,
            _ => Self::Gemini,
        }
    }

    /// Default model identifier for this provider.
    #[must_use]
    pub const fn default_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAi => "gpt-4o-mini",
            Self::Anthropic => "claude-sonnet-4-20250514",
            Self::OpenRouter => "anthropic/claude-3.7-sonnet",
            Self::Ollama => "qwen2.5-coder:7b",
        }
    }

    /// Curated preset models shown in the quick model selector.
    #[must_use]
    pub const fn preset_models(self) -> &'static [&'static str] {
        match self {
            Self::Gemini => &["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"],
            Self::OpenAi => &["gpt-4o-mini", "gpt-4o", "o3-mini"],
            Self::Anthropic => &[
                "claude-sonnet-4-20250514",
                "claude-3-7-sonnet-latest",
                "claude-3-5-haiku-latest",
            ],
            Self::OpenRouter => &[
                "anthropic/claude-3.7-sonnet",
                "google/gemini-2.5-flash",
                "openai/gpt-4o-mini",
                "deepseek/deepseek-chat",
            ],
            Self::Ollama => &["qwen2.5-coder:7b", "llama3.2", "deepseek-r1:8b"],
        }
    }

    /// Display name shown in the UI.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Claude (Anthropic)",
            Self::OpenRouter => "OpenRouter",
            Self::Ollama => "Ollama (Local)",
        }
    }

    /// Environment variable name checked when no explicit API key is saved.
    #[must_use]
    pub const fn env_var_name(self) -> Option<&'static str> {
        match self {
            Self::Gemini => Some("GEMINI_API_KEY"),
            Self::OpenAi => Some("OPENAI_API_KEY"),
            Self::Anthropic => Some("ANTHROPIC_API_KEY"),
            Self::OpenRouter => Some("OPENROUTER_API_KEY"),
            Self::Ollama => None,
        }
    }

    /// Approximate context window limit in tokens for progress meter display.
    #[must_use]
    pub const fn context_window_tokens(self) -> u64 {
        match self {
            Self::Gemini => 1_000_000,
            Self::Anthropic => 200_000,
            Self::OpenAi | Self::OpenRouter => 128_000,
            Self::Ollama => 32_768,
        }
    }
}

/// A single tool invocation requested by the LLM.
#[derive(Debug, Clone)]
pub struct ProviderToolCall {
    /// Unique call identifier.
    pub id: String,
    /// Tool name (e.g., `read_file`, `edit_file`).
    pub name: String,
    /// JSON arguments object.
    pub args: Value,
}

/// Normalized conversation item exchanged with an LLM provider.
#[derive(Debug, Clone)]
pub enum AgentTurnMessage {
    /// User prompt text.
    User(String),
    /// Assistant response text and/or requested tool calls.
    Assistant {
        /// Optional assistant text.
        text: String,
        /// Tool calls emitted in this step.
        tool_calls: Vec<ProviderToolCall>,
    },
    /// Tool execution observation returned to the LLM.
    ToolResult {
        /// Matching call id.
        id: String,
        /// Tool name.
        name: String,
        /// Result or error text.
        output: String,
    },
}

/// Single step response from an LLM provider.
#[derive(Debug, Clone)]
pub struct ProviderStepResponse {
    /// Assistant prose text produced in this step.
    pub text: String,
    /// Tool calls requested by the model (empty when finished).
    pub tool_calls: Vec<ProviderToolCall>,
    /// Input/prompt tokens consumed in this step (when reported by the provider).
    pub input_tokens: u64,
    /// Output/completion tokens generated in this step (when reported by the provider).
    pub output_tokens: u64,
    /// True when the local model rejected tool calling and fell back to chat-only mode.
    pub tools_unsupported: bool,
}

/// Configuration for executing an LLM step.
#[derive(Debug, Clone)]
pub struct ProviderRequestConfig {
    /// Provider kind.
    pub kind: AgentProviderKind,
    /// Model identifier.
    pub model: String,
    /// Optional explicit API key (falls back to provider env var).
    pub api_key: Option<String>,
    /// Optional custom OpenAI-compatible base URL.
    pub base_url: Option<String>,
}

impl ProviderRequestConfig {
    /// Resolves the API key from explicit config or environment variables.
    ///
    /// Returns `Ok(String::new())` for local providers like Ollama that do not require a key.
    ///
    /// # Errors
    ///
    /// Returns [`AgentError::Config`] when a required key is missing.
    pub fn resolve_api_key(&self) -> Result<String, AgentError> {
        if let Some(key) = self
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(key.to_owned());
        }
        let Some(env_name) = self.kind.env_var_name() else {
            return Ok(String::new());
        };
        std::env::var(env_name)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AgentError::Config(format!(
                    "Missing API key: set {env_name} or configure it in Settings → Agent."
                ))
            })
    }

    fn effective_model(&self) -> &str {
        let trimmed = self.model.trim();
        if trimmed.is_empty() {
            self.kind.default_model()
        } else {
            trimmed
        }
    }

    fn openai_base_url(&self) -> &str {
        let custom = self
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(url) = custom {
            return url.trim_end_matches('/');
        }
        match self.kind {
            AgentProviderKind::OpenRouter => "https://openrouter.ai/api/v1",
            AgentProviderKind::Ollama => "http://localhost:11434/v1",
            _ => "https://api.openai.com/v1",
        }
    }
}

/// Tests connectivity / API key validity and returns discovered model IDs.
///
/// # Errors
///
/// Returns [`AgentError`] if authentication fails or the endpoint cannot be reached.
#[expect(clippy::too_many_lines)]
pub fn discover_provider_models(cfg: &ProviderRequestConfig) -> Result<Vec<String>, AgentError> {
    let api_key = cfg.resolve_api_key()?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|err| AgentError::Provider(err.to_string()))?;

    match cfg.kind {
        AgentProviderKind::Ollama => {
            let openai_base = cfg.openai_base_url();
            let base = openai_base.trim_end_matches("/v1");
            let tags_url = format!("{base}/api/tags");
            if let Ok(resp) = client.get(&tags_url).send()
                && resp.status().is_success()
                && let Ok(payload) = resp.json::<Value>()
            {
                let models = payload
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| m.get("name").and_then(Value::as_str).map(str::to_owned))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                return Ok(models);
            }
            let models_url = format!("{openai_base}/models");
            let resp = client
                .get(&models_url)
                .send()
                .map_err(|err| AgentError::Provider(format!("Local server unreachable: {err}")))?;
            let status = resp.status();
            let payload: Value = resp
                .json()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            if !status.is_success() {
                return Err(AgentError::Provider(format!("HTTP {status}: {payload}")));
            }
            let models = payload
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Ok(models)
        }
        AgentProviderKind::Gemini => {
            let url =
                format!("https://generativelanguage.googleapis.com/v1beta/models?key={api_key}");
            let resp = client
                .get(&url)
                .send()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            let status = resp.status();
            let payload: Value = resp
                .json()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            if !status.is_success() {
                return Err(AgentError::Provider(format!("HTTP {status}: {payload}")));
            }
            let models = payload
                .get("models")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| {
                            m.get("name")
                                .and_then(Value::as_str)
                                .map(|s| s.trim_start_matches("models/").to_owned())
                        })
                        .filter(|name| name.contains("gemini"))
                        .take(15)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Ok(models)
        }
        AgentProviderKind::Anthropic => {
            let resp = client
                .get("https://api.anthropic.com/v1/models")
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01")
                .send()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            let status = resp.status();
            let payload: Value = resp
                .json()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            if !status.is_success() {
                return Err(AgentError::Provider(format!("HTTP {status}: {payload}")));
            }
            let models = payload
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_owned))
                        .take(15)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Ok(models)
        }
        AgentProviderKind::OpenAi | AgentProviderKind::OpenRouter => {
            let url = format!("{}/models", cfg.openai_base_url());
            let mut req = client.get(&url);
            if !api_key.is_empty() {
                req = req.bearer_auth(&api_key);
            }
            let resp = req
                .send()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            let status = resp.status();
            let payload: Value = resp
                .json()
                .map_err(|err| AgentError::Provider(err.to_string()))?;
            if !status.is_success() {
                return Err(AgentError::Provider(format!("HTTP {status}: {payload}")));
            }
            let models = payload
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_owned))
                        .take(20)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Ok(models)
        }
    }
}

/// Executes one LLM generation step with real-time SSE text streaming.
///
/// # Errors
///
/// Returns [`AgentError`] on missing configuration, network error, or malformed response.
pub fn request_provider_step_streaming(
    cfg: &ProviderRequestConfig,
    mode: AgentMode,
    system_prompt: &str,
    history: &[AgentTurnMessage],
    on_delta: &mut dyn FnMut(&str),
) -> Result<ProviderStepResponse, AgentError> {
    let api_key = cfg.resolve_api_key()?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|err| AgentError::Provider(err.to_string()))?;

    match cfg.kind {
        AgentProviderKind::Gemini => request_gemini_streaming(
            &client,
            &api_key,
            cfg,
            mode,
            system_prompt,
            history,
            on_delta,
        ),
        AgentProviderKind::OpenAi | AgentProviderKind::OpenRouter | AgentProviderKind::Ollama => {
            request_openai_streaming(
                &client,
                &api_key,
                cfg,
                mode,
                system_prompt,
                history,
                on_delta,
            )
        }
        AgentProviderKind::Anthropic => request_anthropic_streaming(
            &client,
            &api_key,
            cfg,
            mode,
            system_prompt,
            history,
            on_delta,
        ),
    }
}

/// Convenience non-streaming wrapper kept for callers/tests.
///
/// # Errors
///
/// Returns [`AgentError`] on missing configuration, network error, or malformed response.
pub fn request_provider_step(
    cfg: &ProviderRequestConfig,
    system_prompt: &str,
    history: &[AgentTurnMessage],
) -> Result<ProviderStepResponse, AgentError> {
    request_provider_step_streaming(cfg, AgentMode::Write, system_prompt, history, &mut |_| {})
}

/// Classification for provider authentication, balance, or transport errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderErrorKind {
    /// Key is missing, malformed, revoked, or rejected (`401`/`403`).
    InvalidKey,
    /// Account has run out of credits or quota (`402`/`429` credit/quota errors).
    InsufficientBalance,
    /// Network, timeout, or other non-auth provider failure.
    NetworkOrOther,
}

/// Result of validating a provider API key and discovering its models.
#[derive(Debug, Clone)]
pub struct ProviderValidationResult {
    /// Whether the connection and key succeeded.
    pub ok: bool,
    /// Models returned by the provider.
    pub models: Vec<String>,
    /// Classified error category when `ok` is false.
    pub error_kind: Option<ProviderErrorKind>,
    /// Clean human-readable error detail from the provider.
    pub detail: Option<String>,
}

/// Extracts the most concise provider error message from an HTTP/JSON error string.
#[must_use]
pub fn extract_provider_error_message(raw: &str) -> String {
    if let Some(json_start) = raw.find('{')
        && let Ok(val) = serde_json::from_str::<Value>(&raw[json_start..])
        && let Some(msg) = val
            .pointer("/error/message")
            .or_else(|| val.get("message"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        return msg.to_owned();
    }
    raw.trim().to_owned()
}

/// Classifies a provider HTTP status and/or response message into [`ProviderErrorKind`].
#[must_use]
pub fn classify_provider_error(status: Option<u16>, msg: &str) -> ProviderErrorKind {
    let low = msg.to_ascii_lowercase();
    let parsed_status = status.or_else(|| {
        if low.contains("http 402") || low.contains("402 payment") {
            Some(402)
        } else if low.contains("http 401") || low.contains("401 unauthorized") {
            Some(401)
        } else if low.contains("http 403") || low.contains("403 forbidden") {
            Some(403)
        } else if low.contains("http 429") || low.contains("429 too many") {
            Some(429)
        } else {
            None
        }
    });

    if parsed_status == Some(402)
        || low.contains("credit balance")
        || low.contains("too low")
        || low.contains("insufficient_quota")
        || low.contains("credit_balance_exhausted")
        || low.contains("insufficient credits")
        || low.contains("out of credits")
        || low.contains("exceeded your current quota")
        || low.contains("billing")
    {
        return ProviderErrorKind::InsufficientBalance;
    }

    if matches!(parsed_status, Some(401 | 403))
        || low.contains("invalid x-api-key")
        || low.contains("invalid_api_key")
        || low.contains("incorrect api key")
        || low.contains("api key not valid")
        || low.contains("api_key_invalid")
        || low.contains("authentication_error")
        || low.contains("invalid authentication")
        || low.contains("unauthorized")
    {
        return ProviderErrorKind::InvalidKey;
    }

    ProviderErrorKind::NetworkOrOther
}

/// Status of a local LLM runner (Ollama, LM Studio, llama.cpp, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalRunnerStatus {
    /// Local server is running and returned these models.
    Running(Vec<String>),
    /// A runner binary/app is installed on this computer, but the server is not running.
    NotRunning {
        /// Human-readable runner name (`Ollama`, `LM Studio`, `llama.cpp`, etc.).
        runner: String,
    },
    /// No supported local runner binary or server was found.
    NotInstalled,
}

fn find_executable_on_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        #[cfg(windows)]
        let match_win = [".exe", ".cmd", ".bat"]
            .iter()
            .any(|ext| dir.join(format!("{bin}{ext}")).is_file());
        #[cfg(not(windows))]
        let match_win = false;
        dir.join(bin).is_file() || match_win
    })
}

fn detect_installed_local_runner() -> Option<&'static str> {
    for (bin, label) in [
        ("ollama", "Ollama"),
        ("lms", "LM Studio"),
        ("llama-server", "llama.cpp"),
        ("jan", "Jan"),
    ] {
        if find_executable_on_path(bin) {
            return Some(label);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if std::path::Path::new("/Applications/Ollama.app").exists()
            || std::path::Path::new("/opt/homebrew/bin/ollama").is_file()
            || std::path::Path::new("/usr/local/bin/ollama").is_file()
        {
            return Some("Ollama");
        }
        if std::path::Path::new("/Applications/LM Studio.app").exists() {
            return Some("LM Studio");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
            let p = std::path::PathBuf::from(local_app)
                .join("Programs")
                .join("Ollama")
                .join("ollama.exe");
            if p.is_file() {
                return Some("Ollama");
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if std::path::Path::new("/usr/local/bin/ollama").is_file()
            || std::path::Path::new("/usr/bin/ollama").is_file()
        {
            return Some("Ollama");
        }
    }

    None
}

/// Probes whether the local model server is running, installed-but-stopped, or missing.
#[must_use]
pub fn probe_local_runner(cfg: &ProviderRequestConfig) -> LocalRunnerStatus {
    if let Ok(models) = discover_provider_models(cfg) {
        return LocalRunnerStatus::Running(models);
    }
    if let Some(runner) = detect_installed_local_runner() {
        LocalRunnerStatus::NotRunning {
            runner: runner.to_owned(),
        }
    } else {
        LocalRunnerStatus::NotInstalled
    }
}

/// Inspects a local Ollama model via `POST /api/show` to determine whether it supports tool calling.
///
/// Returns `Some(false)` when `capabilities` is reported and omits `"tools"`, `Some(true)` when
/// `"tools"` is present, or `None` if the server does not expose `/api/show` capabilities.
#[must_use]
pub fn check_local_model_supports_tools(cfg: &ProviderRequestConfig, model: &str) -> Option<bool> {
    let base = cfg.openai_base_url().trim_end_matches("/v1");
    let url = format!("{base}/api/show");
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;
    let resp = client
        .post(&url)
        .json(&serde_json::json!({ "name": model }))
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let payload: Value = resp.json().ok()?;
    let caps = payload.get("capabilities")?.as_array()?;
    Some(caps.iter().any(|v| v.as_str() == Some("tools")))
}

/// Validates a provider API key without consuming generation tokens and returns discovered models.
#[must_use]
pub fn validate_provider_api_key(cfg: &ProviderRequestConfig) -> ProviderValidationResult {
    if cfg.kind == AgentProviderKind::OpenRouter {
        let Ok(api_key) = cfg.resolve_api_key() else {
            return ProviderValidationResult {
                ok: false,
                models: Vec::new(),
                error_kind: Some(ProviderErrorKind::InvalidKey),
                detail: Some("Missing API key".to_owned()),
            };
        };
        if let Ok(client) = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            && let Ok(resp) = client
                .get("https://openrouter.ai/api/v1/auth/key")
                .bearer_auth(&api_key)
                .send()
        {
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().unwrap_or_default();
                let detail = extract_provider_error_message(&body);
                let kind = classify_provider_error(Some(status.as_u16()), &detail);
                return ProviderValidationResult {
                    ok: false,
                    models: Vec::new(),
                    error_kind: Some(kind),
                    detail: Some(if detail.is_empty() {
                        format!("HTTP {status}")
                    } else {
                        detail
                    }),
                };
            }
        }
    }

    match discover_provider_models(cfg) {
        Ok(models) => ProviderValidationResult {
            ok: true,
            models,
            error_kind: None,
            detail: None,
        },
        Err(err) => {
            let raw = err.to_string();
            let detail = extract_provider_error_message(&raw);
            let kind = classify_provider_error(None, &raw);
            ProviderValidationResult {
                ok: false,
                models: Vec::new(),
                error_kind: Some(kind),
                detail: Some(detail),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ProviderErrorKind, classify_provider_error, extract_provider_error_message};

    #[test]
    fn classifies_invalid_key_and_insufficient_balance_errors() {
        assert_eq!(
            classify_provider_error(Some(401), "invalid x-api-key"),
            ProviderErrorKind::InvalidKey
        );
        assert_eq!(
            classify_provider_error(None, "HTTP 400 Bad Request: {\"error\":{\"message\":\"Your credit balance is too low\"}}"),
            ProviderErrorKind::InsufficientBalance
        );
        assert_eq!(
            classify_provider_error(Some(429), "credit_balance_exhausted"),
            ProviderErrorKind::InsufficientBalance
        );
        assert_eq!(
            extract_provider_error_message("HTTP 401: {\"error\":{\"message\":\"invalid x-api-key\"}}"),
            "invalid x-api-key"
        );
    }
}
