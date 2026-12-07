//! Cloud model gateway: provider selection, bounded retries and usage accounting.
//!
//! The organism core only talks to this module, never to a vendor SDK directly.
//! Supported providers:
//! - `anthropic` (default): Messages API with the `web_search` tool enabled.
//! - `openai-compatible`: any Chat Completions endpoint (OpenAI or compatible
//!   gateways). Web search is not requested from this provider type.
//!
//! Configuration is read from the environment (see `GatewayConfig::from_lookup`).
//! An empty string is treated exactly like a missing variable: GitHub Actions
//! passes empty values for unset secrets/vars, and the program must never send
//! an empty model name or call a paid API without a real key.

use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Anthropic,
    OpenAiCompatible,
}

impl ProviderKind {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "anthropic" => Ok(Self::Anthropic),
            "openai" | "openai-compatible" | "openai_compatible" => Ok(Self::OpenAiCompatible),
            other => Err(format!(
                "مزود نموذج غير معروف: {other}. القيم المدعومة: anthropic, openai-compatible"
            )),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAiCompatible => "openai-compatible",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayConfig {
    pub provider: ProviderKind,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    /// Additional attempts after the first failure (bounded retries).
    pub max_retries: u32,
}

impl GatewayConfig {
    pub const DEFAULT_ANTHROPIC_MODEL: &'static str = "claude-haiku-4-5-20251001";
    pub const DEFAULT_OPENAI_MODEL: &'static str = "gpt-4o-mini";
    pub const DEFAULT_ANTHROPIC_BASE_URL: &'static str = "https://api.anthropic.com";
    pub const DEFAULT_OPENAI_BASE_URL: &'static str = "https://api.openai.com/v1";

    /// Reads the process environment.
    pub fn from_env() -> Result<Option<Self>, String> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Builds a config from a lookup function (also used by tests, no network).
    ///
    /// Returns `Ok(None)` when no API key is configured anywhere: callers must
    /// then run in offline/local-check mode and must not call any cloud API.
    pub fn from_lookup<F>(get: F) -> Result<Option<Self>, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let first_non_empty = |keys: &[&str]| -> Option<String> {
            keys.iter()
                .find_map(|key| get(key).and_then(|v| non_empty(v)))
        };

        let provider_raw = first_non_empty(&["MD1_PROVIDER", "MODEL_PROVIDER"])
            .unwrap_or_else(|| "anthropic".to_string());
        let provider = ProviderKind::parse(&provider_raw)?;

        let provider_key_vars: &[&str] = match provider {
            ProviderKind::Anthropic => &["ANTHROPIC_API_KEY"],
            ProviderKind::OpenAiCompatible => &["OPENAI_API_KEY"],
        };
        let mut key_vars: Vec<&str> = vec!["MD1_API_KEY", "MODEL_API_KEY"];
        key_vars.extend_from_slice(provider_key_vars);
        // Backwards compatibility: the original deployment only used Anthropic.
        if !key_vars.contains(&"ANTHROPIC_API_KEY") {
            key_vars.push("ANTHROPIC_API_KEY");
        }
        let Some(api_key) = first_non_empty(&key_vars) else {
            return Ok(None);
        };

        let model_vars: &[&str] = match provider {
            ProviderKind::Anthropic => &["MD1_MODEL", "MODEL_NAME", "CLAUDE_MODEL"],
            ProviderKind::OpenAiCompatible => &["MD1_MODEL", "MODEL_NAME", "OPENAI_MODEL"],
        };
        let default_model = match provider {
            ProviderKind::Anthropic => Self::DEFAULT_ANTHROPIC_MODEL,
            ProviderKind::OpenAiCompatible => Self::DEFAULT_OPENAI_MODEL,
        };
        let model = first_non_empty(model_vars).unwrap_or_else(|| default_model.to_string());

        let default_base_url = match provider {
            ProviderKind::Anthropic => Self::DEFAULT_ANTHROPIC_BASE_URL,
            ProviderKind::OpenAiCompatible => Self::DEFAULT_OPENAI_BASE_URL,
        };
        let base_url = first_non_empty(&["MD1_BASE_URL", "MODEL_BASE_URL"])
            .unwrap_or_else(|| default_base_url.to_string())
            .trim_end_matches('/')
            .to_string();

        let max_tokens = parse_clamped(
            first_non_empty(&["MD1_MAX_TOKENS", "MODEL_MAX_TOKENS"]),
            1024,
            128,
            8192,
        );
        let timeout_secs = parse_clamped(
            first_non_empty(&["MD1_TIMEOUT_SECS", "MODEL_TIMEOUT_SECS"]),
            60,
            5,
            300,
        ) as u64;
        let max_retries = parse_clamped(
            first_non_empty(&["MD1_MAX_RETRIES", "MODEL_MAX_RETRIES"]),
            1,
            0,
            3,
        );

        Ok(Some(Self {
            provider,
            api_key,
            model,
            base_url,
            max_tokens,
            timeout_secs,
            max_retries,
        }))
    }
}

/// Hard operating budget for cloud usage, configured only via environment.
/// Defaults are conservative; `daily_token_budget = 0` disables cloud calls
/// entirely (offline local-check mode). The organism checks this budget
/// before every provider call and stops using the cloud once exhausted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBudget {
    pub max_calls_per_cycle: u32,
    pub searches_per_cycle: u32,
    pub daily_token_budget: u64,
}

impl RunBudget {
    pub const DEFAULT_DAILY_TOKEN_BUDGET: u64 = 100_000;

    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup<F>(get: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let max_calls_per_cycle =
            parse_clamped(non_empty_value(&get, &["MD1_MAX_CALLS_PER_CYCLE"]), 1, 1, 5);
        let searches_per_cycle = parse_clamped(
            non_empty_value(&get, &["MD1_MAX_SEARCHES_PER_CYCLE"]),
            3,
            0,
            10,
        );
        let daily_token_budget = non_empty_value(&get, &["MD1_DAILY_TOKEN_BUDGET"])
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(Self::DEFAULT_DAILY_TOKEN_BUDGET)
            .min(10_000_000);
        Self {
            max_calls_per_cycle,
            searches_per_cycle,
            daily_token_budget,
        }
    }

    /// True only when at least one cloud call may still be made today.
    pub fn cloud_allowed(&self, day_tokens_used: u64) -> bool {
        self.max_calls_per_cycle > 0
            && self.daily_token_budget > 0
            && day_tokens_used < self.daily_token_budget
    }
}

fn non_empty_value<F>(get: &F, keys: &[&str]) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    keys.iter()
        .find_map(|key| get(key).and_then(|v| non_empty(v)))
}

fn non_empty(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_clamped(value: Option<String>, default: u32, min: u32, max: u32) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(default)
        .clamp(min, max)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebFetchResult {
    pub title: String,
    pub url: String,
    /// Plain-text document content returned by Anthropic's web_fetch tool.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayResponse {
    pub text: String,
    pub queries: Vec<String>,
    /// URLs returned by Anthropic's actual web_search tool result blocks.
    /// URLs mentioned only in generated text are deliberately not included.
    pub web_search_results: Vec<WebSearchResult>,
    pub web_fetch_results: Vec<WebFetchResult>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub provider: String,
    pub model: String,
}

struct RequestError {
    message: String,
    retryable: bool,
}

pub struct ModelGateway {
    config: GatewayConfig,
}

impl ModelGateway {
    /// `Ok(None)` means: no credentials configured -> offline mode, no API call.
    pub fn from_env() -> Result<Option<Self>, String> {
        Ok(GatewayConfig::from_env()?.map(|config| Self { config }))
    }

    pub fn from_config(config: GatewayConfig) -> Self {
        Self { config }
    }

    pub fn provider_label(&self) -> &'static str {
        self.config.provider.label()
    }

    pub fn model(&self) -> &str {
        &self.config.model
    }

    /// Executes one bounded completion. Transient failures (network, 429, 5xx)
    /// are retried at most `max_retries` additional times with a short backoff.
    pub fn complete(&self, prompt: &str) -> Result<GatewayResponse, String> {
        self.complete_with_search_limit(prompt, 3)
    }

    /// Executes one completion while enforcing the provider-side web-search
    /// use limit as well as the caller's prompt-level limit.
    pub fn complete_with_search_limit(
        &self,
        prompt: &str,
        search_limit: u32,
    ) -> Result<GatewayResponse, String> {
        let attempts = self.config.max_retries.saturating_add(1);
        let mut last_error: Option<RequestError> = None;
        for attempt in 1..=attempts {
            match self.request_once(prompt, search_limit) {
                Ok(response) => {
                    eprintln!(
                        "model-usage provider={} model={} input_tokens={:?} output_tokens={:?} attempts={}",
                        response.provider,
                        response.model,
                        response.input_tokens,
                        response.output_tokens,
                        attempt
                    );
                    return Ok(response);
                }
                Err(err) => {
                    let will_retry = err.retryable && attempt < attempts;
                    eprintln!(
                        "model-request attempt={}/{} provider={} retryable={} error={}",
                        attempt,
                        attempts,
                        self.config.provider.label(),
                        err.retryable,
                        err.message
                    );
                    last_error = Some(err);
                    if will_retry {
                        let backoff_ms = 500u64.saturating_mul(attempt as u64).min(4_000);
                        std::thread::sleep(Duration::from_millis(backoff_ms));
                    }
                }
            }
        }
        Err(last_error
            .map(|e| e.message)
            .unwrap_or_else(|| "فشل طلب النموذج دون رسالة خطأ.".to_string()))
    }

    fn request_once(
        &self,
        prompt: &str,
        search_limit: u32,
    ) -> Result<GatewayResponse, RequestError> {
        match self.config.provider {
            ProviderKind::Anthropic => self.request_anthropic(prompt, search_limit),
            ProviderKind::OpenAiCompatible => self.request_openai_compatible(prompt),
        }
    }

    fn send_json(
        &self,
        build_request: &dyn Fn() -> ureq::Request,
        body: Value,
    ) -> Result<Value, RequestError> {
        let response = build_request()
            .timeout(Duration::from_secs(self.config.timeout_secs))
            .set("content-type", "application/json")
            .send_json(body);
        match response {
            Ok(resp) => resp.into_json::<Value>().map_err(|e| RequestError {
                message: format!("فشل تحليل رد JSON من المزود: {e}"),
                retryable: false,
            }),
            Err(ureq::Error::Status(code, resp)) => {
                let text = resp.into_string().unwrap_or_default();
                Err(RequestError {
                    message: format!("خطأ من API ({code}): {text}"),
                    retryable: code == 429 || (500..600).contains(&code),
                })
            }
            Err(e) => Err(RequestError {
                message: format!("فشل الاتصال بـ API: {e}"),
                retryable: true,
            }),
        }
    }

    fn request_anthropic(
        &self,
        prompt: &str,
        search_limit: u32,
    ) -> Result<GatewayResponse, RequestError> {
        let url = format!("{}/v1/messages", self.config.base_url);
        let api_key = self.config.api_key.clone();
        let body = json!({
            "model": self.config.model,
            "max_tokens": self.config.max_tokens,
            "tools": [
                {
                    "type": "web_search_20250305",
                    "name": "web_search",
                    "max_uses": search_limit.clamp(1, 10)
                },
                {
                    "type": "web_fetch_20250910",
                    "name": "web_fetch",
                    "max_uses": search_limit.clamp(1, 10),
                    "citations": { "enabled": true },
                    "max_content_tokens": 12000
                }
            ],
            "messages": [
                { "role": "user", "content": prompt }
            ]
        });
        let parsed = self.send_json(
            &move || {
                ureq::post(url.as_str())
                    .set("x-api-key", &api_key)
                    .set("anthropic-version", "2023-06-01")
            },
            body,
        )?;

        let mut answer = String::new();
        let mut queries: Vec<String> = Vec::new();
        let mut web_search_results: Vec<WebSearchResult> = Vec::new();
        let mut web_fetch_results: Vec<WebFetchResult> = Vec::new();
        if let Some(blocks) = parsed["content"].as_array() {
            for block in blocks {
                match block["type"].as_str() {
                    Some("text") => {
                        if let Some(text) = block["text"].as_str() {
                            answer.push_str(text);
                            answer.push('\n');
                        }
                    }
                    Some("server_tool_use") | Some("tool_use") => {
                        if let Some(query) = block["input"]["query"].as_str() {
                            queries.push(query.to_string());
                        }
                    }
                    Some("web_search_tool_result") => {
                        let items = block["content"]
                            .as_array()
                            .or_else(|| block["results"].as_array());
                        if let Some(items) = items {
                            for item in items {
                                let url = item["url"].as_str().unwrap_or_default().trim();
                                if !url.starts_with("https://") {
                                    continue;
                                }
                                let title = item["title"].as_str().unwrap_or_default().trim();
                                if url.is_empty() || web_search_results.iter().any(|r| r.url == url)
                                {
                                    continue;
                                }
                                web_search_results.push(WebSearchResult {
                                    title: title.to_string(),
                                    url: url.to_string(),
                                });
                            }
                        }
                    }
                    Some("web_fetch_tool_result") => {
                        let fetched = &block["content"];
                        if fetched["type"].as_str() != Some("web_fetch_result") {
                            continue;
                        }
                        let url = fetched["url"].as_str().unwrap_or_default().trim();
                        if !url.starts_with("https://") {
                            continue;
                        }
                        let document = &fetched["content"];
                        let text = document["source"]["data"]
                            .as_str()
                            .or_else(|| document["text"].as_str())
                            .unwrap_or_default()
                            .trim();
                        if text.is_empty()
                            || web_fetch_results.iter().any(|r| r.url == url)
                        {
                            continue;
                        }
                        web_fetch_results.push(WebFetchResult {
                            title: document["title"]
                                .as_str()
                                .unwrap_or_default()
                                .trim()
                                .to_string(),
                            url: url.to_string(),
                            text: text.to_string(),
                        });
                    }
                    _ => {}
                }
            }
        }
        if answer.trim().is_empty() {
            return Err(RequestError {
                message: format!("رد غير متوقع من API (لا نص): {parsed}"),
                retryable: false,
            });
        }
        Ok(GatewayResponse {
            text: answer.trim().to_string(),
            queries,
            web_search_results,
            web_fetch_results,
            input_tokens: parsed["usage"]["input_tokens"].as_u64(),
            output_tokens: parsed["usage"]["output_tokens"].as_u64(),
            provider: self.config.provider.label().to_string(),
            model: self.config.model.clone(),
        })
    }

    fn request_openai_compatible(&self, prompt: &str) -> Result<GatewayResponse, RequestError> {
        let url = format!("{}/chat/completions", self.config.base_url);
        let api_key = self.config.api_key.clone();
        let body = json!({
            "model": self.config.model,
            "max_tokens": self.config.max_tokens,
            "messages": [
                { "role": "user", "content": prompt }
            ]
        });
        let parsed = self.send_json(
            &move || {
                let bearer = format!("Bearer {api_key}");
                ureq::post(url.as_str()).set("authorization", &bearer)
            },
            body,
        )?;

        let answer = parsed["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        if answer.is_empty() {
            return Err(RequestError {
                message: format!("رد غير متوقع من API (لا نص): {parsed}"),
                retryable: false,
            });
        }
        Ok(GatewayResponse {
            text: answer,
            queries: Vec::new(),
            web_search_results: Vec::new(),
            web_fetch_results: Vec::new(),
            input_tokens: parsed["usage"]["prompt_tokens"].as_u64(),
            output_tokens: parsed["usage"]["completion_tokens"].as_u64(),
            provider: self.config.provider.label().to_string(),
            model: self.config.model.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn missing_key_means_offline() {
        let config = GatewayConfig::from_lookup(lookup(&[])).unwrap();
        assert!(config.is_none());
    }

    #[test]
    fn empty_strings_are_treated_as_missing() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("ANTHROPIC_API_KEY", ""),
            ("CLAUDE_MODEL", ""),
            ("MD1_PROVIDER", ""),
        ]))
        .unwrap();
        assert!(config.is_none());

        let config = GatewayConfig::from_lookup(lookup(&[
            ("ANTHROPIC_API_KEY", "secret-key"),
            ("CLAUDE_MODEL", ""),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.provider, ProviderKind::Anthropic);
        assert_eq!(config.model, GatewayConfig::DEFAULT_ANTHROPIC_MODEL);
    }

    #[test]
    fn anthropic_defaults_and_model_override() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("ANTHROPIC_API_KEY", "k"),
            ("CLAUDE_MODEL", "claude-test"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.model, "claude-test");
        assert_eq!(config.max_tokens, 1024);
        assert_eq!(config.timeout_secs, 60);
        assert_eq!(config.max_retries, 1);
    }

    #[test]
    fn openai_compatible_provider_selection() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("MD1_PROVIDER", "openai-compatible"),
            ("OPENAI_API_KEY", "sk-test"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.provider, ProviderKind::OpenAiCompatible);
        assert_eq!(config.model, GatewayConfig::DEFAULT_OPENAI_MODEL);
        assert!(config.base_url.contains("openai.com"));
    }

    #[test]
    fn unknown_provider_is_an_error_not_a_silent_fallback() {
        let result = GatewayConfig::from_lookup(lookup(&[
            ("MD1_PROVIDER", "local-ollama"),
            ("MD1_API_KEY", "k"),
        ]));
        assert!(result.is_err());
    }

    #[test]
    fn numeric_limits_are_clamped() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("ANTHROPIC_API_KEY", "k"),
            ("MD1_MAX_TOKENS", "999999"),
            ("MD1_TIMEOUT_SECS", "1"),
            ("MD1_MAX_RETRIES", "99"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.max_tokens, 8192);
        assert_eq!(config.timeout_secs, 5);
        assert_eq!(config.max_retries, 3);
    }

    #[test]
    fn budget_defaults_and_clamps() {
        let budget = RunBudget::from_lookup(lookup(&[]));
        assert_eq!(budget.max_calls_per_cycle, 1);
        assert_eq!(budget.searches_per_cycle, 3);
        assert_eq!(
            budget.daily_token_budget,
            RunBudget::DEFAULT_DAILY_TOKEN_BUDGET
        );
        assert!(budget.cloud_allowed(0));
        assert!(budget.cloud_allowed(RunBudget::DEFAULT_DAILY_TOKEN_BUDGET - 1));
        assert!(!budget.cloud_allowed(RunBudget::DEFAULT_DAILY_TOKEN_BUDGET));

        let clamped = RunBudget::from_lookup(lookup(&[
            ("MD1_MAX_CALLS_PER_CYCLE", "99"),
            ("MD1_MAX_SEARCHES_PER_CYCLE", "99"),
            ("MD1_DAILY_TOKEN_BUDGET", "999999999"),
        ]));
        assert_eq!(clamped.max_calls_per_cycle, 5);
        assert_eq!(clamped.searches_per_cycle, 10);
        assert_eq!(clamped.daily_token_budget, 10_000_000);
    }

    #[test]
    fn budget_zero_daily_disables_cloud() {
        let budget = RunBudget::from_lookup(lookup(&[("MD1_DAILY_TOKEN_BUDGET", "0")]));
        assert_eq!(budget.daily_token_budget, 0);
        assert!(!budget.cloud_allowed(0));
    }

    #[test]
    fn generic_env_wins_over_legacy_vars() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("ANTHROPIC_API_KEY", "legacy"),
            ("MODEL_API_KEY", "generic"),
            ("CLAUDE_MODEL", "legacy-model"),
            ("MD1_MODEL", "generic-model"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.api_key, "generic");
        assert_eq!(config.model, "generic-model");
    }
}
