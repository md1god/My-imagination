//! Free-first model gateway for Actions runners.
//!
//! Supported execution path:
//! - OpenCode CLI 2.x orchestrates model calls and keyless TinyFish web search.
//!   It prefers OpenRouter :free models when the existing key is available,
//!   otherwise OpenCode Zen -free models; both require zero input/output pricing.
//! - Search and fetch stay inside OpenCode so their tool events retain provenance.
//!
//! No Anthropic, paid-model fallback, local model server, or model weights.

use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const OPENCODE_MODELS_URL: &str = "https://opencode.ai/zen/v1/models";
const OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1";
const MIN_OPENROUTER_CONTEXT: u64 = 32_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    OpenCodeCli,
    OpenRouter,
}

impl ProviderKind {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "opencode" | "opencode-cli" | "opencode_cli" => Ok(Self::OpenCodeCli),
            "openrouter" | "openrouter-free" | "openrouter_free" => Ok(Self::OpenRouter),
            other => Err(format!(
                "مزود النموذج غير مدعوم: {other}. القيم المدعومة: opencode-cli, openrouter"
            )),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenCodeCli => "opencode-cli",
            Self::OpenRouter => "openrouter-free",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayConfig {
    pub provider: ProviderKind,
    /// Existing OpenCode credential used for the free-model catalogue and
    /// authenticated OpenCode CLI. Never passed to other providers.
    pub opencode_api_key: String,
    /// Existing OpenRouter credential. Only :free models with zero input/output
    /// prices are eligible, including when routed through OpenCode CLI.
    pub openrouter_api_key: String,
    pub model: String,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    pub max_retries: u32,
}

impl GatewayConfig {
    pub fn from_env() -> Result<Option<Self>, String> {
        Self::from_env_with_model_override(None)
    }

    /// Overrides only the selected model for a single gateway instance.
    /// Used by preregistered experiments without mutating process environment.
    pub fn from_env_with_model_override(
        model_override: Option<&str>,
    ) -> Result<Option<Self>, String> {
        Self::from_lookup(|key| {
            if key == "MD1_MODEL" {
                model_override
                    .map(str::to_owned)
                    .or_else(|| std::env::var(key).ok())
            } else {
                std::env::var(key).ok()
            }
        })
    }

    pub fn from_lookup<F>(get: F) -> Result<Option<Self>, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let first_non_empty = |keys: &[&str]| -> Option<String> {
            keys.iter().find_map(|key| get(key).and_then(non_empty))
        };

        let opencode_api_key =
            first_non_empty(&["OPENCODE_API_KEY", "OPENCODE"]).unwrap_or_default();
        let openrouter_api_key =
            first_non_empty(&["OPENROUTER_API_KEY", "OPENROUTER"]).unwrap_or_default();

        let provider_raw =
            first_non_empty(&["MD1_PROVIDER", "MODEL_PROVIDER"]).unwrap_or_else(|| {
                if !opencode_api_key.is_empty() || !openrouter_api_key.is_empty() {
                    "opencode-cli".to_string()
                } else {
                    "offline".to_string()
                }
            });
        if provider_raw.eq_ignore_ascii_case("offline") {
            return Ok(None);
        }
        let provider = ProviderKind::parse(&provider_raw)?;

        if provider == ProviderKind::OpenRouter && openrouter_api_key.is_empty() {
            return Err(
                "MD1_PROVIDER=openrouter يتطلب OPENROUTER_API_KEY الموجود مسبقًا في مستودع التشغيل."
                    .into(),
            );
        }

        let model = first_non_empty(&["MD1_MODEL", "MODEL_NAME"])
            .unwrap_or_else(|| "auto-free".to_string());

        let max_tokens = parse_clamped(
            first_non_empty(&["MD1_MAX_TOKENS", "MODEL_MAX_TOKENS"]),
            4096,
            128,
            8192,
        );
        let timeout_secs = parse_clamped(
            first_non_empty(&["MD1_TIMEOUT_SECS", "MODEL_TIMEOUT_SECS"]),
            150,
            15,
            300,
        ) as u64;
        let max_retries = parse_clamped(
            first_non_empty(&["MD1_MAX_RETRIES", "MODEL_MAX_RETRIES"]),
            0,
            0,
            2,
        );

        Ok(Some(Self {
            provider,
            opencode_api_key,
            openrouter_api_key,
            model,
            max_tokens,
            timeout_secs,
            max_retries,
        }))
    }
}

fn non_empty(value: String) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn parse_clamped(value: Option<String>, default: u32, min: u32, max: u32) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(default)
        .clamp(min, max)
}

/// Hard operating budget for cloud usage, configured only via environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBudget {
    pub max_calls_per_cycle: u32,
    pub searches_per_cycle: u32,
    pub daily_token_budget: u64,
}

impl RunBudget {
    pub const DEFAULT_DAILY_TOKEN_BUDGET: u64 = 12_000;

    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup<F>(get: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let max_calls_per_cycle =
            parse_clamped(non_empty_value(&get, &["MD1_MAX_CALLS_PER_CYCLE"]), 1, 1, 2);
        let searches_per_cycle = parse_clamped(
            non_empty_value(&get, &["MD1_MAX_SEARCHES_PER_CYCLE"]),
            3,
            0,
            5,
        );
        let daily_token_budget = non_empty_value(&get, &["MD1_DAILY_TOKEN_BUDGET"])
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(Self::DEFAULT_DAILY_TOKEN_BUDGET)
            .min(100_000);
        Self {
            max_calls_per_cycle,
            searches_per_cycle,
            daily_token_budget,
        }
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebFetchResult {
    pub title: String,
    pub url: String,
    /// Text returned by OpenCode's actual webfetch tool event.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayResponse {
    pub text: String,
    pub queries: Vec<String>,
    /// URLs extracted only from completed OpenCode websearch tool events.
    pub web_search_results: Vec<WebSearchResult>,
    /// Page text extracted only from completed OpenCode webfetch tool events.
    pub web_fetch_results: Vec<WebFetchResult>,
    /// Attempted calls, including tool errors.
    pub search_attempts: u32,
    pub completed_search_calls: u32,
    pub fetch_attempts: u32,
    pub completed_fetch_calls: u32,
    /// Sanitized tool-error categories, never raw secrets or page contents.
    pub tool_errors: Vec<String>,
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
    pub fn from_env() -> Result<Option<Self>, String> {
        Self::from_env_with_model_override(None)
    }

    pub fn from_env_with_model_override(
        model_override: Option<&str>,
    ) -> Result<Option<Self>, String> {
        Ok(GatewayConfig::from_env_with_model_override(model_override)?
            .map(|config| Self { config }))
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

    pub fn complete(&self, prompt: &str) -> Result<GatewayResponse, String> {
        self.complete_with_search_limit(prompt, 3)
    }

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
                        response.provider, response.model, response.input_tokens,
                        response.output_tokens, attempt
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
                        std::thread::sleep(Duration::from_millis(500 * attempt as u64));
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
            ProviderKind::OpenCodeCli => self.request_opencode_cli(prompt, search_limit),
            ProviderKind::OpenRouter => self.request_openrouter_free(prompt),
        }
    }

    fn opencode_catalog_free_models(&self) -> HashSet<String> {
        if self.config.opencode_api_key.is_empty() {
            return HashSet::new();
        }
        let bearer = format!("Bearer {}", self.config.opencode_api_key);
        let response = ureq::get(OPENCODE_MODELS_URL)
            .set("authorization", &bearer)
            .timeout(Duration::from_secs(30))
            .call();
        let Ok(response) = response else {
            return HashSet::new();
        };
        let Ok(data) = response.into_json::<Value>() else {
            return HashSet::new();
        };
        let rows = data["data"].as_array().or_else(|| data.as_array());
        let Some(rows) = rows else {
            return HashSet::new();
        };
        rows.iter()
            .filter_map(|item| {
                let raw_id = item["id"].as_str()?.trim();
                if raw_id.is_empty() {
                    return None;
                }
                let id = raw_id.rsplit('/').next().unwrap_or(raw_id);
                let cost = item.get("cost").or_else(|| item.get("pricing"));
                let Some(cost) = cost else {
                    return id.ends_with("-free").then(|| id.to_string());
                };
                let input = cost.get("input").or_else(|| cost.get("prompt"));
                let output = cost.get("output").or_else(|| cost.get("completion"));
                match (zero_price(input), zero_price(output)) {
                    (true, true) => Some(id.to_string()),
                    _ => None,
                }
            })
            .collect()
    }

    fn opencode_cli_models(&self) -> Result<Vec<String>, RequestError> {
        let mut command = Command::new("timeout");
        command
            .args(["45", "opencode", "models"])
            .env_remove("GROQ_API_KEY");
        if self.config.opencode_api_key.is_empty() {
            command.env_remove("OPENCODE_API_KEY");
        } else {
            command.env("OPENCODE_API_KEY", &self.config.opencode_api_key);
        }
        if self.config.openrouter_api_key.is_empty() {
            command.env_remove("OPENROUTER_API_KEY");
        } else {
            command.env("OPENROUTER_API_KEY", &self.config.openrouter_api_key);
        }
        let output = command.output().map_err(|e| RequestError {
            message: format!("تعذر تشغيل OpenCode CLI: {e}"),
            retryable: false,
        })?;
        if !output.status.success() {
            return Err(RequestError {
                message: format!(
                    "فشل تعداد نماذج OpenCode CLI: {}",
                    String::from_utf8_lossy(&output.stderr)
                        .chars()
                        .take(500)
                        .collect::<String>()
                ),
                retryable: true,
            });
        }
        Ok(parse_free_cli_models(&String::from_utf8_lossy(
            &output.stdout,
        )))
    }

    fn request_opencode_cli(
        &self,
        prompt: &str,
        search_limit: u32,
    ) -> Result<GatewayResponse, RequestError> {
        let cli_models = self.opencode_cli_models()?;
        let catalogue_free = self.opencode_catalog_free_models();
        let openrouter_free: HashSet<String> = if self.config.openrouter_api_key.is_empty() {
            HashSet::new()
        } else {
            match self.openrouter_free_models() {
                Ok(models) => models.into_iter().collect(),
                Err(error) => {
                    eprintln!("openrouter-free-catalogue-error {}", error.message);
                    HashSet::new()
                }
            }
        };
        let mut free_models: Vec<String> = cli_models
            .into_iter()
            .filter(|model| {
                if let Some(id) = model.strip_prefix("opencode/") {
                    if !catalogue_free.is_empty() {
                        catalogue_free.contains(id)
                    } else {
                        id.ends_with("-free")
                    }
                } else if let Some(id) = model.strip_prefix("openrouter/") {
                    openrouter_free.contains(id)
                } else {
                    false
                }
            })
            .collect();
        free_models = prioritize_free_models(free_models, &self.config.model);
        let Some(model) = free_models.first() else {
            return Err(RequestError {
                message: "لم يعرض OpenCode نموذجًا مجانيًا مؤكد السعر من OpenRouter أو OpenCode؛ رُفض اختيار نموذج مدفوع."
                    .into(),
                retryable: false,
            });
        };

        let permission_config = opencode_config_content();
        let workspace =
            OpenCodeWorkspace::create(&permission_config).map_err(|message| RequestError {
                message: format!("تعذر إعداد مساحة OpenCode المؤقتة: {message}"),
                retryable: false,
            })?;
        let model_arg = model.clone();
        let timeout_secs = self.config.timeout_secs.to_string();
        let home = workspace.home.to_string_lossy().to_string();
        let xdg_config = workspace.home.join(".config").to_string_lossy().to_string();
        let xdg_data = workspace
            .home
            .join(".local/share")
            .to_string_lossy()
            .to_string();
        let xdg_cache = workspace.home.join(".cache").to_string_lossy().to_string();
        let mut command = Command::new("timeout");
        command
            .args([
                timeout_secs.as_str(),
                "opencode",
                "run",
                "--agent",
                "research",
                "--format",
                "json",
                "--model",
                model_arg.as_str(),
                prompt,
            ])
            .env_remove("GROQ_API_KEY")
            .env_remove("OPENCODE_CONFIG_CONTENT")
            .env_remove("OPENCODE_CONFIG")
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &xdg_config)
            .env("XDG_DATA_HOME", &xdg_data)
            .env("XDG_CACHE_HOME", &xdg_cache)
            .current_dir(&workspace.root);
        if self.config.opencode_api_key.is_empty() {
            command.env_remove("OPENCODE_API_KEY");
        } else {
            command.env("OPENCODE_API_KEY", &self.config.opencode_api_key);
        }
        if self.config.openrouter_api_key.is_empty() {
            command.env_remove("OPENROUTER_API_KEY");
        } else {
            command.env("OPENROUTER_API_KEY", &self.config.openrouter_api_key);
        }
        let output = command.output().map_err(|e| RequestError {
            message: format!("تعذر تنفيذ OpenCode CLI: {e}"),
            retryable: true,
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim()
            } else if !stdout.trim().is_empty() {
                stdout.trim()
            } else {
                "لم يُرجع OpenCode CLI أي تفاصيل على stdout أو stderr"
            };
            let detail = if self.config.opencode_api_key.is_empty() {
                detail.to_string()
            } else {
                detail.replace(&self.config.opencode_api_key, "[REDACTED]")
            };
            let retryable = is_retryable_cli_failure(output.status.code(), &detail);
            return Err(RequestError {
                message: format!(
                    "OpenCode CLI انتهى برمز {:?}: {}",
                    output.status.code(),
                    detail
                        .chars()
                        .rev()
                        .take(1_200)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<String>()
                ),
                retryable,
            });
        }

        let mut response = parse_opencode_events(
            &String::from_utf8_lossy(&output.stdout),
            model,
            search_limit,
        )
        .map_err(|message| RequestError {
            message,
            retryable: true,
        })?;
        eprintln!(
            "opencode-tool-stats model={} search_attempts={} searches_completed={} results={} fetch_attempts={} fetches_completed={} pages={} errors={}",
            model,
            response.search_attempts,
            response.completed_search_calls,
            response.web_search_results.len(),
            response.fetch_attempts,
            response.completed_fetch_calls,
            response.web_fetch_results.len(),
            response.tool_errors.len()
        );
        for error in &response.tool_errors {
            eprintln!("opencode-tool-error {error}");
        }
        response.provider = ProviderKind::OpenCodeCli.label().to_string();
        response.model = model.clone();
        Ok(response)
    }

    fn openrouter_free_models(&self) -> Result<Vec<String>, RequestError> {
        let bearer = format!("Bearer {}", self.config.openrouter_api_key);
        let response = ureq::get(&format!(
            "{OPENROUTER_BASE_URL}/models?supported_parameters=tools"
        ))
        .set("authorization", &bearer)
        .set("user-agent", "MD1RoBoTs-FreeDiscovery/1.0")
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| RequestError {
            message: format!("تعذر قراءة كتالوج OpenRouter: {e}"),
            retryable: true,
        })?;
        let data: Value = response.into_json().map_err(|e| RequestError {
            message: format!("كتالوج OpenRouter ليس JSON صالحًا: {e}"),
            retryable: false,
        })?;
        let rows = data["data"].as_array().ok_or_else(|| RequestError {
            message: "كتالوج OpenRouter لا يحتوي قائمة نماذج.".into(),
            retryable: false,
        })?;

        let mut candidates: Vec<(u64, String)> = rows
            .iter()
            .filter_map(|item| {
                let id = item["id"].as_str()?.trim();
                if !id.ends_with(":free") {
                    return None;
                }
                let pricing = &item["pricing"];
                if !zero_price(pricing.get("prompt")) || !zero_price(pricing.get("completion")) {
                    return None;
                }
                let supported = item["supported_parameters"].as_array()?;
                if !supported
                    .iter()
                    .any(|value| value.as_str() == Some("tools"))
                {
                    return None;
                }
                let architecture = &item["architecture"];
                let inputs = architecture["input_modalities"].as_array()?;
                let outputs = architecture["output_modalities"].as_array()?;
                let text_in = inputs.iter().any(|v| v.as_str() == Some("text"));
                let text_out = outputs.iter().any(|v| v.as_str() == Some("text"));
                if !text_in || !text_out {
                    return None;
                }
                let context = item["context_length"].as_u64().unwrap_or(0);
                (context >= MIN_OPENROUTER_CONTEXT).then(|| (context, id.to_string()))
            })
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(candidates.into_iter().map(|(_, id)| id).collect())
    }

    fn request_openrouter_free(&self, prompt: &str) -> Result<GatewayResponse, RequestError> {
        if self.config.openrouter_api_key.is_empty() {
            return Err(RequestError {
                message: "لا يوجد مفتاح OpenRouter في مستودع التشغيل؛ لم يُطلب أي نموذج.".into(),
                retryable: false,
            });
        }
        let models: Vec<String> = self.openrouter_free_models()?.into_iter().take(4).collect();
        if models.is_empty() {
            return Err(RequestError {
                message: "لم يعرض OpenRouter أي نموذج :free بسعر إدخال وإخراج يساوي صفرًا؛ لم يُطلب نموذج مدفوع.".into(),
                retryable: false,
            });
        }
        for model in models {
            let body = json!({
                "model": model,
                "max_tokens": self.config.max_tokens,
                "messages": [{ "role": "user", "content": prompt }]
            });
            let bearer = format!("Bearer {}", self.config.openrouter_api_key);
            let response = ureq::post(&format!("{OPENROUTER_BASE_URL}/chat/completions"))
                .set("authorization", &bearer)
                .set("content-type", "application/json")
                .set("http-referer", "https://github.com/md1god/My-imagination")
                .set("x-title", "MD1RoBoTs Free Discovery")
                .timeout(Duration::from_secs(self.config.timeout_secs))
                .send_json(body);
            let parsed = match response {
                Ok(resp) => match resp.into_json::<Value>() {
                    Ok(value) => value,
                    Err(error) => {
                        return Err(RequestError {
                            message: format!("رد OpenRouter غير صالح: {error}"),
                            retryable: false,
                        });
                    }
                },
                Err(ureq::Error::Status(code, response)) => {
                    if code == 429 || (500..600).contains(&code) {
                        continue;
                    }
                    let text = response.into_string().unwrap_or_default();
                    return Err(RequestError {
                        message: format!("رفض OpenRouter الطلب (HTTP {code}): {text}"),
                        retryable: false,
                    });
                }
                Err(error) => {
                    return Err(RequestError {
                        message: format!("تعذر الاتصال بـ OpenRouter: {error}"),
                        retryable: true,
                    });
                }
            };
            let answer = parsed["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string();
            if answer.is_empty() {
                continue;
            }
            return Ok(GatewayResponse {
                text: answer,
                queries: Vec::new(),
                web_search_results: Vec::new(),
                web_fetch_results: Vec::new(),
                search_attempts: 0,
                completed_search_calls: 0,
                fetch_attempts: 0,
                completed_fetch_calls: 0,
                tool_errors: Vec::new(),
                input_tokens: parsed["usage"]["prompt_tokens"].as_u64(),
                output_tokens: parsed["usage"]["completion_tokens"].as_u64(),
                provider: ProviderKind::OpenRouter.label().to_string(),
                model,
            });
        }
        Err(RequestError {
            message: "لم يستجب أي نموذج OpenRouter مجاني متاح؛ لم تتم محاولة أي نموذج مدفوع."
                .into(),
            retryable: true,
        })
    }
}

fn parse_free_cli_models(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for line in output.lines() {
        let Some(model) = line
            .split_whitespace()
            .find(|part| part.starts_with("opencode/") || part.starts_with("openrouter/"))
        else {
            continue;
        };
        let eligible_suffix = (model.starts_with("opencode/") && model.ends_with("-free"))
            || (model.starts_with("openrouter/") && model.ends_with(":free"));
        if eligible_suffix && !models.iter().any(|current| current == model) {
            models.push(model.to_string());
        }
    }
    models
}

struct OpenCodeWorkspace {
    root: PathBuf,
    home: PathBuf,
}

impl OpenCodeWorkspace {
    fn create(config: &str) -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("md1-opencode-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).map_err(|error| error.to_string())?;
        let home = root.join("home");
        for directory in [
            home.join(".config"),
            home.join(".local/share"),
            home.join(".cache"),
        ] {
            if let Err(error) = fs::create_dir_all(&directory) {
                let _ = fs::remove_dir_all(&root);
                return Err(error.to_string());
            }
        }
        if let Err(error) = fs::write(root.join("opencode.json"), config) {
            let _ = fs::remove_dir_all(&root);
            return Err(error.to_string());
        }
        Ok(Self { root, home })
    }
}

impl Drop for OpenCodeWorkspace {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            eprintln!("warning: unable to clean temporary OpenCode workspace: {error}");
        }
    }
}

fn opencode_config_content() -> String {
    json!({
        "$schema": "https://opencode.ai/config.json",
        "websearch": {
            "provider": "tinyfish"
        },
        "permissions": [
            { "action": "*", "resource": "*", "effect": "deny" },
            { "action": "websearch", "resource": "*", "effect": "allow" },
            { "action": "webfetch", "resource": "*", "effect": "allow" }
        ],
        "default_agent": "research",
        "agents": {
            "research": {
                "description": "Read-only evidence research. Search the web, fetch result pages, and report exact quotations.",
                "mode": "primary",
                "steps": 8,
                "system": "You are a source-first research agent. Before any final response, call websearch at least once, then call webfetch on one or more HTTPS URLs returned by websearch. Do not invent searches, URLs or quotations. If a tool fails, report the failure and do not present unsourced claims as evidence. Return the requested structured result only after the tool calls.",
                "permissions": [
                    { "action": "*", "resource": "*", "effect": "deny" },
                    { "action": "websearch", "resource": "*", "effect": "allow" },
                    { "action": "webfetch", "resource": "*", "effect": "allow" }
                ]
            }
        }
    })
    .to_string()
}

fn is_retryable_cli_failure(exit_code: Option<i32>, message: &str) -> bool {
    let normalized = message.to_ascii_lowercase();
    let rate_limited = normalized.contains("429")
        || normalized.contains("rate limit")
        || normalized.contains("free-models-per-day")
        || normalized.contains("retry-after");
    let timed_out = exit_code == Some(124);
    !rate_limited && !timed_out
}

fn prioritize_free_models(mut models: Vec<String>, requested: &str) -> Vec<String> {
    models.sort_by_key(|model| {
        if model.starts_with("openrouter/") {
            0
        } else {
            1
        }
    });
    if requested != "auto-free" {
        models.retain(|model| model == requested.trim());
    } else {
        // Keep automatic fallback bounded, but never truncate an explicit,
        // catalogue-verified model override before matching it.
        models.truncate(4);
    }
    models
}

fn zero_price(value: Option<&Value>) -> bool {
    let Some(value) = value else {
        return false;
    };
    if let Some(number) = value.as_f64() {
        return number == 0.0;
    }
    value
        .as_str()
        .and_then(|raw| raw.trim().trim_start_matches('$').parse::<f64>().ok())
        .is_some_and(|number| number == 0.0)
}

fn is_https_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
}

fn extract_url_title_pairs(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for line in text.lines() {
        let mut rest = line;
        while let Some(start) = rest.find("https://") {
            let tail = &rest[start..];
            let end = tail
                .find(|ch: char| ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\''))
                .unwrap_or(tail.len());
            let raw = tail[..end].trim_end_matches(|ch: char| {
                matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}')
            });
            if is_https_url(raw) {
                let title = line
                    .replace(raw, "")
                    .trim()
                    .trim_matches(|ch: char| matches!(ch, '-' | '*' | '#' | '[' | ']' | '(' | ')'))
                    .trim()
                    .to_string();
                let title = if title.is_empty() {
                    raw.to_string()
                } else {
                    title
                };
                if !found.iter().any(|(_, url)| url == raw) {
                    found.push((title, raw.to_string()));
                }
            }
            let consumed = end.max("https://".len());
            rest = &tail[consumed..];
            if rest.is_empty() {
                break;
            }
        }
    }
    found
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(value_text)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(object) => {
            for key in ["text", "content", "data", "output"] {
                if let Some(child) = object.get(key) {
                    let text = value_text(child);
                    if !text.is_empty() {
                        return text;
                    }
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn first_url(value: &Value) -> Option<String> {
    for key in ["url", "href", "link"] {
        if let Some(url) = value.get(key).and_then(Value::as_str) {
            if is_https_url(url) {
                return Some(url.to_string());
            }
        }
    }
    value
        .get("urls")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str)
        .filter(|url| is_https_url(url))
        .map(str::to_string)
}

fn classify_tool_error(value: &Value) -> &'static str {
    let message = value.as_str().unwrap_or_default().to_ascii_lowercase();
    if message.contains("401") || message.contains("unauthorized") {
        "unauthorized"
    } else if message.contains("403") || message.contains("forbidden") {
        "forbidden"
    } else if message.contains("429") || message.contains("rate limit") {
        "rate_limited"
    } else if message.contains("timeout") || message.contains("timed out") {
        "timeout"
    } else if message.contains("permission") || message.contains("denied") {
        "permission_denied"
    } else if message.contains("provider") || message.contains("integration") {
        "provider_unavailable"
    } else if message.contains("cancel") {
        "cancelled"
    } else {
        "unclassified"
    }
}

fn parse_opencode_events(
    stream: &str,
    model: &str,
    search_limit: u32,
) -> Result<GatewayResponse, String> {
    let mut answer = String::new();
    let mut queries = Vec::new();
    let mut search_results: Vec<WebSearchResult> = Vec::new();
    let mut fetched_pages: Vec<WebFetchResult> = Vec::new();
    let mut search_attempts = 0u32;
    let mut completed_search_calls = 0u32;
    let mut fetch_attempts = 0u32;
    let mut completed_fetch_calls = 0u32;
    let mut tool_errors = Vec::new();
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut saw_usage = false;

    for line in stream.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let event_type = event["type"].as_str().unwrap_or_default();
        let part = &event["part"];
        match event_type {
            "text" => {
                if let Some(text) = part["text"].as_str() {
                    if !text.trim().is_empty() {
                        answer.push_str(text);
                        answer.push('\n');
                    }
                }
            }
            "tool_use" => {
                let tool = part["tool"]
                    .as_str()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let state = &part["state"];
                let input = &state["input"];
                let status = state["status"].as_str().unwrap_or_default();
                let completed = matches!(status, "completed" | "success" | "done");

                // Record intent before checking status. Failed calls are telemetry,
                // never successful search results or fetched evidence.
                if tool.contains("search") {
                    search_attempts = search_attempts.saturating_add(1);
                    if let Some(query) = input.get("query").and_then(Value::as_str) {
                        let query = query.trim();
                        if !query.is_empty()
                            && !queries.iter().any(|existing: &String| existing == query)
                        {
                            queries.push(query.to_string());
                        }
                    }
                } else if tool.contains("fetch") {
                    fetch_attempts = fetch_attempts.saturating_add(1);
                }

                if !completed {
                    if tool.contains("search") || tool.contains("fetch") {
                        let category = classify_tool_error(&state["error"]);
                        let entry = format!("{tool}:{status}:{category}");
                        if !tool_errors.contains(&entry) {
                            tool_errors.push(entry);
                        }
                    }
                    continue;
                }

                let output = state
                    .get("output")
                    .or_else(|| state.pointer("/metadata/output"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let output_text = value_text(&output);

                if tool.contains("search") {
                    completed_search_calls = completed_search_calls.saturating_add(1);
                    for (title, url) in extract_url_title_pairs(&output_text) {
                        if search_results.len() < (search_limit as usize).saturating_mul(10)
                            && !search_results.iter().any(|item| item.url == url)
                        {
                            search_results.push(WebSearchResult { title, url });
                        }
                    }
                } else if tool.contains("fetch") {
                    let Some(url) = first_url(input) else {
                        continue;
                    };
                    if output_text.trim().is_empty()
                        || fetched_pages.iter().any(|page| page.url == url)
                        || fetched_pages.len() >= search_limit as usize
                    {
                        continue;
                    }
                    completed_fetch_calls = completed_fetch_calls.saturating_add(1);
                    // In the V2 CLI, state.title is the tool name; prefer a result title.
                    let title = search_results
                        .iter()
                        .find(|result| result.url == url)
                        .map(|result| result.title.clone())
                        .unwrap_or_default();
                    fetched_pages.push(WebFetchResult {
                        title,
                        url,
                        text: output_text,
                    });
                }
            }
            "step_finish" => {
                if let Some(value) = part["tokens"]["input"].as_u64() {
                    input_tokens = input_tokens.saturating_add(value);
                    saw_usage = true;
                }
                if let Some(value) = part["tokens"]["output"].as_u64() {
                    output_tokens = output_tokens.saturating_add(value);
                    saw_usage = true;
                }
            }
            _ => {}
        }
    }

    if answer.trim().is_empty() {
        return Err("لم يُرجع OpenCode CLI نصًا نهائيًا قابلًا للقراءة.".into());
    }

    Ok(GatewayResponse {
        text: answer.trim().to_string(),
        queries,
        web_search_results: search_results,
        web_fetch_results: fetched_pages,
        search_attempts,
        completed_search_calls,
        fetch_attempts,
        completed_fetch_calls,
        tool_errors,
        input_tokens: saw_usage.then_some(input_tokens),
        output_tokens: saw_usage.then_some(output_tokens),
        provider: ProviderKind::OpenCodeCli.label().to_string(),
        model: model.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn no_provider_secret_means_explicit_offline_mode() {
        assert!(GatewayConfig::from_lookup(lookup(&[])).unwrap().is_none());
    }

    #[test]
    fn existing_opencode_secret_selects_cli_without_openrouter() {
        let config = GatewayConfig::from_lookup(lookup(&[("OPENCODE_API_KEY", "secret")]))
            .unwrap()
            .unwrap();
        assert_eq!(config.provider, ProviderKind::OpenCodeCli);
        assert_eq!(config.model, "auto-free");
        assert_eq!(config.max_retries, 0);
    }

    #[test]
    fn cli_provider_can_use_the_keyless_free_cli_without_a_secret() {
        let config = GatewayConfig::from_lookup(lookup(&[("MD1_PROVIDER", "opencode-cli")]))
            .unwrap()
            .unwrap();
        assert_eq!(config.provider, ProviderKind::OpenCodeCli);
        assert!(config.opencode_api_key.is_empty());
    }

    #[test]
    fn openrouter_provider_requires_an_existing_key() {
        assert!(GatewayConfig::from_lookup(lookup(&[("MD1_PROVIDER", "openrouter")])).is_err());
        let config = GatewayConfig::from_lookup(lookup(&[
            ("MD1_PROVIDER", "openrouter"),
            ("OPENROUTER_API_KEY", "or-test"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.provider, ProviderKind::OpenRouter);
    }

    #[test]
    fn anthro_or_unknown_provider_is_not_silently_selected() {
        assert!(GatewayConfig::from_lookup(lookup(&[
            ("MD1_PROVIDER", "anthropic"),
            ("ANTHROPIC_API_KEY", "not-used"),
        ]))
        .is_err());
    }

    #[test]
    fn explicit_model_limits_and_timeout_are_clamped() {
        let config = GatewayConfig::from_lookup(lookup(&[
            ("MD1_PROVIDER", "opencode-cli"),
            ("OPENCODE_API_KEY", "test"),
            ("MD1_MODEL", "mimo-v2.6-flash-free"),
            ("MD1_MAX_TOKENS", "999999"),
            ("MD1_TIMEOUT_SECS", "1"),
            ("MD1_MAX_RETRIES", "99"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(config.model, "mimo-v2.6-flash-free");
        assert_eq!(config.max_tokens, 8192);
        assert_eq!(config.timeout_secs, 15);
        assert_eq!(config.max_retries, 2);
    }

    #[test]
    fn cli_rate_limits_and_timeouts_are_not_retried() {
        assert!(!is_retryable_cli_failure(
            Some(1),
            "HTTP 429 free-models-per-day retry-after 64000000"
        ));
        assert!(!is_retryable_cli_failure(Some(124), "command timed out"));
        assert!(is_retryable_cli_failure(
            Some(1),
            "temporary connection reset"
        ));
    }

    #[test]
    fn explicit_free_model_is_not_lost_to_the_automatic_four_model_cap() {
        let models = vec![
            "openrouter/a:free".to_string(),
            "openrouter/b:free".to_string(),
            "openrouter/c:free".to_string(),
            "openrouter/d:free".to_string(),
            "openrouter/gemma:free".to_string(),
        ];
        assert_eq!(
            prioritize_free_models(models, "openrouter/gemma:free"),
            vec!["openrouter/gemma:free".to_string()]
        );
    }

    #[test]
    fn automatic_free_model_fallback_remains_bounded_to_four() {
        let models = vec![
            "opencode/a-free".to_string(),
            "openrouter/a:free".to_string(),
            "openrouter/b:free".to_string(),
            "openrouter/c:free".to_string(),
            "openrouter/d:free".to_string(),
            "openrouter/e:free".to_string(),
        ];
        let selected = prioritize_free_models(models, "auto-free");
        assert_eq!(selected.len(), 4);
        assert!(selected
            .iter()
            .all(|model| model.starts_with("openrouter/")));
    }

    #[test]
    fn openrouter_zero_price_requires_free_variant_suffix() {
        let free = json!({"id":"vendor/model:free","pricing":{"prompt":"0","completion":"0"}});
        let funded_zero = json!({"id":"vendor/model","pricing":{"prompt":"0","completion":"0"}});
        let paid = json!({"id":"vendor/model:paid","pricing":{"prompt":"0.1","completion":"0.2"}});
        assert!(free["id"].as_str().unwrap().ends_with(":free"));
        assert!(zero_price(free["pricing"].get("prompt")));
        assert!(!funded_zero["id"].as_str().unwrap().ends_with(":free"));
        assert!(!zero_price(paid["pricing"].get("prompt")));
    }

    #[test]
    fn cli_model_parser_keeps_only_explicitly_free_models_from_supported_providers() {
        let models = parse_free_cli_models(
            "opencode/deepseek-v4.1-flash-free (free)\n\
             openrouter/particle-ai/particle-1:free\n\
             opencode/big-pickle\n\
             openrouter/vendor/paid-model\n\
             openrouter/vendor/model:free\n\
             groq/llama-3\n",
        );
        assert_eq!(
            models,
            vec![
                "opencode/deepseek-v4.1-flash-free".to_string(),
                "openrouter/particle-ai/particle-1:free".to_string(),
                "openrouter/vendor/model:free".to_string()
            ]
        );
    }

    #[test]
    fn opencode_workspace_writes_real_project_config_and_cleans_up() {
        let workspace = OpenCodeWorkspace::create(&opencode_config_content()).unwrap();
        let config_path = workspace.root.join("opencode.json");
        let disk = std::fs::read_to_string(config_path).unwrap();
        let parsed: Value = serde_json::from_str(&disk).unwrap();
        assert_eq!(parsed["default_agent"], "research");
        assert_eq!(parsed["websearch"]["provider"], "tinyfish");
        assert!(workspace.home.join(".config").is_dir());
        assert!(workspace.home.join(".local/share").is_dir());
        let root = workspace.root.clone();
        drop(workspace);
        assert!(!root.exists());
    }

    #[test]
    fn opencode_config_uses_keyless_tinyfish_and_allows_only_web_tools() {
        let config: Value = serde_json::from_str(&opencode_config_content()).unwrap();
        assert_eq!(config["websearch"]["provider"], "tinyfish");
        let rules = config["permissions"].as_array().unwrap();
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0]["action"], "*");
        assert_eq!(rules[0]["effect"], "deny");
        assert_eq!(rules[1]["action"], "websearch");
        assert_eq!(rules[1]["effect"], "allow");
        assert_eq!(rules[2]["action"], "webfetch");
        assert_eq!(rules[2]["effect"], "allow");

        assert_eq!(config["default_agent"], "research");
        assert_eq!(config["agents"]["research"]["mode"], "primary");
        assert_eq!(config["agents"]["research"]["steps"], 8);
        assert!(config["agents"]["research"]["system"]
            .as_str()
            .unwrap()
            .contains("call websearch"));
        let research_rules = config["agents"]["research"]["permissions"]
            .as_array()
            .unwrap();
        assert_eq!(research_rules.len(), 3);
        assert_eq!(research_rules[0]["effect"], "deny");
        assert_eq!(research_rules[1]["action"], "websearch");
        assert_eq!(research_rules[2]["action"], "webfetch");
    }

    #[test]
    fn parse_opencode_captures_only_real_search_and_fetch_tool_events() {
        let stream = [
            json!({"type":"tool_use","part":{"tool":"websearch","state":{
                "status":"completed","input":{"query":"test query"},
                "output":"- Example source https://example.org/page"
            }}}),
            json!({"type":"tool_use","part":{"tool":"webfetch","state":{
                "status":"completed","title":"Example page",
                "input":{"url":"https://example.org/page"},
                "output":"This is a verified quotation from the fetched page body."
            }}}),
            json!({"type":"text","part":{"text":"{\"answer_summary\":\"done\"}"}}),
            json!({"type":"step_finish","part":{"tokens":{"input":120,"output":40}}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");

        let parsed = parse_opencode_events(&stream, "model-free", 3).unwrap();
        assert_eq!(parsed.queries, vec!["test query"]);
        assert_eq!(parsed.web_search_results.len(), 1);
        assert_eq!(parsed.web_search_results[0].url, "https://example.org/page");
        assert_eq!(parsed.web_fetch_results.len(), 1);
        assert_eq!(parsed.search_attempts, 1);
        assert_eq!(parsed.completed_search_calls, 1);
        assert_eq!(parsed.fetch_attempts, 1);
        assert_eq!(parsed.completed_fetch_calls, 1);
        assert!(parsed.tool_errors.is_empty());
        assert!(parsed.web_fetch_results[0]
            .text
            .contains("verified quotation"));
        assert_eq!(parsed.input_tokens, Some(120));
        assert_eq!(parsed.output_tokens, Some(40));
    }

    #[test]
    fn failed_websearch_keeps_attempted_query_but_never_fabricates_results() {
        let stream = json!({
            "type":"tool_use",
            "part":{
                "tool":"websearch",
                "state":{
                    "status":"error",
                    "input":{"query":"  test query  "},
                    "error":"Web search authentication failed (HTTP 401)"
                }
            }
        })
        .to_string();

        let parsed = parse_opencode_events(
            &format!(
                "{stream}\n{}",
                json!({"type":"text","part":{"text":"No sources available."}})
            ),
            "model-free",
            3,
        )
        .unwrap();

        assert_eq!(parsed.queries, vec!["test query"]);
        assert_eq!(parsed.search_attempts, 1);
        assert_eq!(parsed.completed_search_calls, 0);
        assert!(parsed.web_search_results.is_empty());
        assert!(parsed.web_fetch_results.is_empty());
        assert_eq!(
            parsed.tool_errors,
            vec!["websearch:error:unauthorized".to_string()]
        );
    }

    #[test]
    fn failed_webfetch_is_counted_but_does_not_become_page_evidence() {
        let stream = [
            json!({
                "type":"tool_use",
                "part":{
                    "tool":"websearch",
                    "state":{
                        "status":"completed",
                        "input":{"query":"test"},
                        "output":"Example https://example.org/page"
                    }
                }
            }),
            json!({
                "type":"tool_use",
                "part":{
                    "tool":"webfetch",
                    "state":{
                        "status":"error",
                        "input":{"url":"https://example.org/page"},
                        "error":"Request timed out"
                    }
                }
            }),
            json!({"type":"text","part":{"text":"The source could not be fetched."}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");

        let parsed = parse_opencode_events(&stream, "model-free", 3).unwrap();
        assert_eq!(parsed.search_attempts, 1);
        assert_eq!(parsed.completed_search_calls, 1);
        assert_eq!(parsed.web_search_results.len(), 1);
        assert_eq!(parsed.fetch_attempts, 1);
        assert_eq!(parsed.completed_fetch_calls, 0);
        assert!(parsed.web_fetch_results.is_empty());
        assert_eq!(
            parsed.tool_errors,
            vec!["webfetch:error:timeout".to_string()]
        );
    }

    #[test]
    fn generated_urls_in_text_are_not_promoted_to_search_results() {
        let stream =
            json!({"type":"text","part":{"text":"See https://not-searched.example/"}}).to_string();
        let parsed = parse_opencode_events(&stream, "model-free", 2).unwrap();
        assert!(parsed.web_search_results.is_empty());
        assert!(parsed.web_fetch_results.is_empty());
    }

    #[test]
    fn non_https_urls_are_rejected() {
        assert!(!is_https_url("http://example.org"));
        assert!(!is_https_url("https://user:pass@example.org"));
        assert!(is_https_url("https://example.org/path"));
    }

    #[test]
    fn budget_defaults_and_clamps() {
        let budget = RunBudget::from_lookup(lookup(&[]));
        assert_eq!(budget.max_calls_per_cycle, 1);
        assert_eq!(budget.searches_per_cycle, 3);
        assert_eq!(budget.daily_token_budget, 12_000);
        assert!(budget.cloud_allowed(0));
        assert!(!budget.cloud_allowed(12_000));

        let clamped = RunBudget::from_lookup(lookup(&[
            ("MD1_MAX_CALLS_PER_CYCLE", "99"),
            ("MD1_MAX_SEARCHES_PER_CYCLE", "99"),
            ("MD1_DAILY_TOKEN_BUDGET", "999999999"),
        ]));
        assert_eq!(clamped.max_calls_per_cycle, 2);
        assert_eq!(clamped.searches_per_cycle, 5);
        assert_eq!(clamped.daily_token_budget, 100_000);
    }

    #[test]
    fn zero_daily_budget_disables_cloud() {
        let budget = RunBudget::from_lookup(lookup(&[("MD1_DAILY_TOKEN_BUDGET", "0")]));
        assert!(!budget.cloud_allowed(0));
    }
}
