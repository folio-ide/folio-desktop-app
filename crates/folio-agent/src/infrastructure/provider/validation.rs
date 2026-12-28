use super::{AgentProviderKind, ProviderRequestConfig, discover_provider_models};
use serde_json::Value;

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
