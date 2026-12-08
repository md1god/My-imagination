//! Research brain: a thin compatibility layer over the model gateway.
//!
//! All provider logic (selection, retries, timeouts, usage) lives in
//! [`crate::gateway`]. This type preserves the original `Brain::new()` /
//! `research()` API used by the legacy seed cycle, and adds `try_new()` so
//! the persistent organism can run explicit offline local-check cycles when
//! no cloud credentials are configured.

use crate::gateway::{GatewayResponse, ModelGateway, WebFetchResult, WebSearchResult};

pub struct ResearchResult {
    pub answer: String,
    pub queries: Vec<String>,
    pub web_search_results: Vec<WebSearchResult>,
    pub web_fetch_results: Vec<WebFetchResult>,
    pub search_attempts: u32,
    pub completed_search_calls: u32,
    pub fetch_attempts: u32,
    pub completed_fetch_calls: u32,
    pub tool_errors: Vec<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub provider: String,
    pub model: String,
}

pub struct Brain {
    gateway: ModelGateway,
}

impl Brain {
    /// Builds the gateway from the environment.
    ///
    /// - `Ok(Some(brain))`: a provider key is configured.
    /// - `Ok(None)`: no key configured -> caller must use offline mode.
    /// - `Err(_)`: configuration is present but invalid (e.g. unknown provider).
    pub fn try_new() -> Result<Option<Self>, String> {
        Self::try_new_with_model_override(None)
    }

    pub fn try_new_with_model_override(
        model_override: Option<&str>,
    ) -> Result<Option<Self>, String> {
        Ok(ModelGateway::from_env_with_model_override(model_override)?
            .map(|gateway| Self { gateway }))
    }

    /// Legacy strict constructor: fails clearly when no key is configured.
    pub fn new() -> Result<Self, String> {
        match Self::try_new()? {
            Some(brain) => Ok(brain),
            None => Err(
                "لا توجد بيانات اعتماد OpenCode/OpenRouter في البيئة. لن يتم أي استدعاء سحابي؛ سيعمل النظام في وضع offline."
                    .to_string(),
            ),
        }
    }

    pub fn provider_label(&self) -> &'static str {
        self.gateway.provider_label()
    }

    pub fn model(&self) -> &str {
        self.gateway.model()
    }

    /// Runs one bounded research completion through the configured cloud provider.
    pub fn research(&self, prompt: &str) -> Result<ResearchResult, String> {
        self.research_with_search_limit(prompt, 3)
    }

    pub fn research_with_search_limit(
        &self,
        prompt: &str,
        search_limit: u32,
    ) -> Result<ResearchResult, String> {
        let response: GatewayResponse = self
            .gateway
            .complete_with_search_limit(prompt, search_limit)?;
        Ok(ResearchResult {
            answer: response.text,
            queries: response.queries,
            web_search_results: response.web_search_results,
            web_fetch_results: response.web_fetch_results,
            search_attempts: response.search_attempts,
            completed_search_calls: response.completed_search_calls,
            fetch_attempts: response.fetch_attempts,
            completed_fetch_calls: response.completed_fetch_calls,
            tool_errors: response.tool_errors,
            input_tokens: response.input_tokens,
            output_tokens: response.output_tokens,
            provider: response.provider,
            model: response.model,
        })
    }
}
