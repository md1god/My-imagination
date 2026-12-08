//! Evidence-first hypothesis tracking and the discovery cycle.
//! Consensus is never treated as proof. This module contains the legacy
//! `Hypothesis`/`Verdict` demo types (used by `engine::run_demo`) plus the
//! operational discovery engine that writes into the semantic memory.

use crate::brain::{Brain, ResearchResult};
use crate::gateway::{WebFetchResult, WebSearchResult};
use crate::semantic_memory::{
    jaccard, normalize_text, token_set, KnowledgeDraft, KnowledgeKind, SemanticMemory,
    VerificationStatus, UNSOURCED_MAX_CONFIDENCE, UNSOURCED_SOURCE,
};
use crate::semantic_verifier::{verify_claim, JudgmentLabel, ModelJudgment, SemanticVerification};
use crate::source;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Verdict {
    Yes,
    Partially,
    No,
    Unresolved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub source: String,
    pub locator: String,
    pub excerpt_or_note: String,
    pub supports_claim: bool,
    pub independently_verified: bool,
    /// Character offset of the normalized quote in the normalized fetched
    /// page; set only by the provenance filter for accepted evidence.
    #[serde(default)]
    pub quote_offset_chars: Option<usize>,
    /// Bounded surrounding context from the fetched page, set only by the
    /// provenance filter for accepted evidence.
    #[serde(default)]
    pub page_context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hypothesis {
    pub id: String,
    pub question: String,
    pub claim: String,
    pub reasoning: String,
    pub evidence: Vec<Evidence>,
    pub counter_evidence: Vec<Evidence>,
    pub verdict: Verdict,
    pub confidence: f32,
    pub limitations: Vec<String>,
}

impl Hypothesis {
    pub fn new(
        id: impl Into<String>,
        question: impl Into<String>,
        claim: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            question: question.into(),
            claim: claim.into(),
            reasoning: String::new(),
            evidence: Vec::new(),
            counter_evidence: Vec::new(),
            verdict: Verdict::Unresolved,
            confidence: 0.0,
            limitations: vec!["لم تُرفق أدلة مستقلة كافية بعد.".to_string()],
        }
    }

    /// Conservative gate: an agent vote or an unsupported assertion cannot resolve a claim.
    pub fn assess(&mut self) {
        let verified_support = self
            .evidence
            .iter()
            .filter(|e| e.independently_verified)
            .count();
        let verified_counter = self
            .counter_evidence
            .iter()
            .filter(|e| e.independently_verified)
            .count();

        self.verdict = if verified_support == 0 && verified_counter == 0 {
            Verdict::Unresolved
        } else if verified_support > 0 && verified_counter > 0 {
            Verdict::Partially
        } else if verified_support >= 2 && verified_counter == 0 {
            Verdict::Yes
        } else if verified_counter >= 2 && verified_support == 0 {
            Verdict::No
        } else {
            Verdict::Unresolved
        };

        let total = verified_support + verified_counter;
        self.confidence = if total == 0 {
            0.0
        } else {
            (total as f32 / (total as f32 + 2.0)).min(0.95)
        };
        if self.verdict == Verdict::Unresolved
            && !self.limitations.iter().any(|x| x.contains("الحسم"))
        {
            self.limitations
                .push("الأدلة الحالية لا تسمح بالحسم.".to_string());
        }
    }
}

/// Outcome of one discovery cycle. `Unverified` means no sourced evidence
/// was obtained at all (including every offline cycle); it is never a
/// positive claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryOutcome {
    Supported,
    PartiallySupported,
    Refuted,
    Inconclusive,
    Unverified,
}

impl DiscoveryOutcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::PartiallySupported => "partially_supported",
            Self::Refuted => "refuted",
            Self::Inconclusive => "inconclusive",
            Self::Unverified => "unverified",
        }
    }

    pub fn to_verification_status(self) -> VerificationStatus {
        match self {
            Self::Supported => VerificationStatus::Supported,
            Self::PartiallySupported => VerificationStatus::PartiallySupported,
            Self::Refuted => VerificationStatus::Refuted,
            Self::Inconclusive => VerificationStatus::Inconclusive,
            Self::Unverified => VerificationStatus::Unverified,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvidenceScore {
    /// Lexical relevance of the evidence text to the question, in [0, 1].
    pub relevance: f64,
    /// True when the evidence names a concrete source (URL or named source).
    pub sourced: bool,
    /// Distinct-source key (domain when a URL is present, else source name).
    pub source_key: String,
}

/// Extracts the registrable domain-ish host from a URL-ish locator string.
pub fn domain_of(locator: &str) -> String {
    let trimmed = locator.trim().to_lowercase();
    let after_scheme = trimmed.split("://").nth(1).unwrap_or(trimmed.as_str());
    let host = after_scheme.split('/').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

fn source_key(evidence: &Evidence) -> String {
    let locator = evidence.locator.trim();
    if locator.contains("://") {
        domain_of(locator)
    } else if !evidence.source.trim().is_empty() {
        normalize_text(&evidence.source)
    } else {
        String::new()
    }
}

/// Scores one evidence item against the question. Relevance is lexical
/// token overlap (Jaccard); this is a transparent heuristic, not a semantic
/// embedding, and its limits are part of the rationale recorded downstream.
pub fn assess_evidence(evidence: &Evidence, question: &str) -> EvidenceScore {
    let question_tokens = token_set(question);
    let evidence_tokens = token_set(&format!(
        "{} {} {}",
        evidence.source, evidence.locator, evidence.excerpt_or_note
    ));
    let sourced = !evidence.source.trim().is_empty() && evidence.source.trim() != UNSOURCED_SOURCE
        || evidence.locator.trim().contains("://");
    EvidenceScore {
        relevance: jaccard(&question_tokens, &evidence_tokens),
        sourced,
        source_key: source_key(evidence),
    }
}

fn distinct_sourced_keys(items: &[Evidence], question: &str) -> HashSet<String> {
    items
        .iter()
        .map(|e| assess_evidence(e, question))
        .filter(|score| score.sourced && !score.source_key.is_empty())
        .map(|score| score.source_key)
        .collect()
}

/// Structured multi-source synthesis summary over already-accepted
/// evidence. Publisher keys are host-derived (see `source_key`); this
/// counts distinct sourced publishers per side and their overlap. It is
/// a summary of provenance-bearing items, not a prose synthesis and not
/// evidence that either side is correct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSynthesis {
    pub supporting_publishers: usize,
    pub counter_publishers: usize,
    pub overlapping_publishers: usize,
    pub contested: bool,
}

pub fn synthesize(support: &[Evidence], counter: &[Evidence], question: &str) -> EvidenceSynthesis {
    let support_keys = distinct_sourced_keys(support, question);
    let counter_keys = distinct_sourced_keys(counter, question);
    EvidenceSynthesis {
        supporting_publishers: support_keys.len(),
        counter_publishers: counter_keys.len(),
        overlapping_publishers: support_keys.intersection(&counter_keys).count(),
        contested: !support_keys.is_empty() && !counter_keys.is_empty(),
    }
}

/// Conservative outcome rules. Evidence reaching this function has a URL
/// returned by web_search and an exact quotation matched against fetched page
/// text. This verifies quotation provenance, not the truth or interpretation
/// of the underlying claim; positive outcomes therefore remain partial.
/// Absence of counter-evidence is never proof either.
pub fn assess_outcome(
    support: &[Evidence],
    counter: &[Evidence],
    question: &str,
    evidence_from_search: bool,
) -> (DiscoveryOutcome, Vec<String>, f64) {
    let support_keys = distinct_sourced_keys(support, question);
    let counter_keys = distinct_sourced_keys(counter, question);
    let mut rationale: Vec<String> = vec![format!(
        "أدلة مؤيدة موثقة من {} مصدر متميز، وأدلة معارضة موثقة من {} مصدر متميز.",
        support_keys.len(),
        counter_keys.len()
    )];

    if support_keys.is_empty() && counter_keys.is_empty() {
        rationale
            .push("لا يوجد دليل موثق بمصدر؛ لا يمكن اعتبار النتيجة مثبتة أو مرفوضة.".to_string());
        return (DiscoveryOutcome::Unverified, rationale, 0.1);
    }
    if support_keys.is_empty() && counter_keys.len() >= 2 {
        rationale.push(
            "تطابقت اقتباسات معارضة مع نص صفحتين من مصدرين؛ هذا يثبت وجود العبارات لا أنها تنقض الادعاء في سياقها، لذا تبقى النتيجة غير محسومة."
                .to_string(),
        );
        return (DiscoveryOutcome::Inconclusive, rationale, 0.3);
    }
    if support_keys.len() >= 2 && counter_keys.is_empty() {
        if evidence_from_search {
            rationale.push(
                "تطابقت اقتباسات مؤيدة حرفيًا مع نص صفحات مسترجعة من مصدرين متميزين؛ هذا يثبت منشأ الاقتباسات، لا صحة تفسيرها للادعاء، لذا النتيجة جزئية."
                    .to_string(),
            );
            return (DiscoveryOutcome::PartiallySupported, rationale, 0.55);
        }
        rationale.push(
            "توجد أدلة موثقة الشكل، لكنها ليست من نتائج بحث ويب فعلية؛ تُسقف النتيجة جزئيًا عمدًا."
                .to_string(),
        );
        return (DiscoveryOutcome::PartiallySupported, rationale, 0.55);
    }
    if !support_keys.is_empty() && !counter_keys.is_empty() {
        rationale.push("يوجد دليل موثق في الاتجاهين؛ الصورة جزئية والتعارض مسجل.".to_string());
        return (DiscoveryOutcome::PartiallySupported, rationale, 0.55);
    }
    rationale.push("يوجد دليل موثق في اتجاه واحد فقط وبمصدر واحد؛ لا يكفي للحسم.".to_string());
    (DiscoveryOutcome::Inconclusive, rationale, 0.3)
}

/// Extracts the first JSON object embedded in model text output.
pub fn extract_json_object(text: &str) -> Option<Value> {
    let mut fallback = None;
    for (start, _) in text.match_indices('{') {
        let mut deserializer = serde_json::Deserializer::from_str(&text[start..]);
        let Ok(value) = Value::deserialize(&mut deserializer) else {
            continue;
        };
        if !value.is_object() {
            continue;
        }
        let has_discovery_schema = [
            "answer_summary",
            "supporting_evidence",
            "counter_evidence",
            "supporting_sources",
            "supporting_quotes",
            "contradicting_evidence",
            "counter_sources",
        ]
        .iter()
        .any(|key| value.get(key).is_some());
        if has_discovery_schema {
            return Some(value);
        }
        if fallback.is_none() {
            fallback = Some(value);
        }
    }
    fallback
}

const MAX_SEMANTIC_JUDGMENTS: usize = 2;

fn semantic_verification_enabled() -> bool {
    !matches!(
        std::env::var("MD1_SEMANTIC_VERIFICATION")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "0" | "false" | "off" | "no"
    )
}

fn verifier_model_override() -> Option<String> {
    std::env::var("MD1_VERIFIER_MODEL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Up to two explicitly configured free verifier models. If no list is
/// supplied, preserve the legacy single-model override; absent both, the
/// research model is reused and the result cannot claim model independence.
fn verifier_model_overrides() -> Vec<String> {
    let configured = std::env::var("MD1_VERIFIER_MODELS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut unique = Vec::new();
    for model in configured {
        if !unique
            .iter()
            .any(|seen: &String| seen.eq_ignore_ascii_case(&model))
        {
            unique.push(model);
        }
        if unique.len() == 2 {
            break;
        }
    }
    if unique.is_empty() {
        verifier_model_override().into_iter().collect()
    } else {
        unique
    }
}

/// Parse one verifier-model response. Unparsable responses become an
/// explicit `unclear` judgment with zero confidence; nothing is invented.
fn parse_semantic_judgment(model: &str, answer: &str, source_url: &str) -> ModelJudgment {
    let Some(parsed) = extract_json_object(answer) else {
        return ModelJudgment {
            model: model.to_string(),
            source_url: Some(source_url.to_string()),
            label: JudgmentLabel::Unclear,
            confidence: 0.0,
            rationale: "verifier response was not a JSON object".to_string(),
        };
    };
    let label = match parsed["label"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "entails" | "entail" | "supports" | "support" => JudgmentLabel::Entails,
        "contradicts" | "contradict" | "refutes" | "refute" => JudgmentLabel::Contradicts,
        _ => JudgmentLabel::Unclear,
    };
    let confidence = parsed["confidence"]
        .as_f64()
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(0.0);
    ModelJudgment {
        model: model.to_string(),
        source_url: Some(source_url.to_string()),
        label,
        confidence,
        rationale: parsed["rationale"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect(),
    }
}

/// Return the record's bounded page context only when it is complete:
/// the normalized context must contain the core quotation (the evidence
/// prefix added by the provenance filter is stripped first).
fn validated_page_context(record: &crate::source::SourceRecord) -> Option<&str> {
    let context = record.page_context.as_ref()?;
    let core = record
        .quote
        .strip_prefix("اقتباس مطابق لنص الصفحة المسترجع:")
        .map(str::trim)
        .unwrap_or(record.quote.as_str());
    crate::source::normalize_quote(context)
        .contains(&crate::source::normalize_quote(core))
        .then_some(context.as_str())
}

fn collect_judgments_with_brain(
    claim: &str,
    records: &[crate::source::SourceRecord],
    brain: &Brain,
) -> Vec<ModelJudgment> {
    let mut judgments = Vec::new();
    for record in records
        .iter()
        .filter(|r| r.verified)
        .take(MAX_SEMANTIC_JUDGMENTS)
    {
        let context_note = match validated_page_context(record) {
            Some(context) => format!("\nSurrounding verified page context (bounded): {context}"),
            None => "\nSurrounding page context: unavailable or incomplete; judge the quotation alone and prefer unclear when context matters.".to_string(),
        };
        let prompt = format!(
            "You are an independent claim verifier. Claim: {claim}\nVerified quotation: {}\nSource: {}{}\nDecide only whether the quotation, in context, entails or contradicts the claim. Return STRICT JSON only: {{\"label\":\"entails|contradicts|unclear\",\"confidence\":0.0,\"rationale\":\"short\"}}. Do not invent facts; use unclear when the quotation does not settle the claim.",
            record.quote, record.locator, context_note
        );
        judgments.push(match brain.research_with_search_limit(&prompt, 0) {
            Ok(result) => parse_semantic_judgment(&result.model, &result.answer, &record.url),
            Err(error) => ModelJudgment {
                model: brain.model().to_string(),
                source_url: Some(record.url.clone()),
                label: JudgmentLabel::Unclear,
                confidence: 0.0,
                rationale: format!(
                    "verifier call failed: {}",
                    error.chars().take(300).collect::<String>()
                ),
            },
        });
    }
    judgments
}

/// Collect at most `MAX_SEMANTIC_JUDGMENTS` independent verifier judgments
/// for provenance-verified sources. Returns no judgments when the cycle is
/// offline or semantic verification is disabled. When `MD1_VERIFIER_MODEL`
/// is configured, that model is used and failure to build it yields no
/// judgments rather than silently reusing the research model; without an
/// override the judgments come from the cycle's own brain and are therefore
/// NOT independent of the researcher (documented in the rationale).
fn collect_semantic_judgments(
    claim: &str,
    records: &[crate::source::SourceRecord],
    main_brain: Option<&Brain>,
) -> Vec<ModelJudgment> {
    let Some(main_brain) = main_brain else {
        return Vec::new();
    };
    if !semantic_verification_enabled() {
        return Vec::new();
    }
    let models = verifier_model_overrides();
    if models.is_empty() {
        return collect_judgments_with_brain(claim, records, main_brain);
    }
    let mut judgments = Vec::new();
    for model in models {
        if let Ok(Some(verifier)) = Brain::try_new_with_model_override(Some(&model)) {
            judgments.extend(collect_judgments_with_brain(claim, records, &verifier));
        }
    }
    judgments
}

/// Conservative semantic gate: it can only downgrade a positive outcome.
/// `supported` from judges never upgrades an unverified/inconclusive cycle.
fn apply_semantic_gate(
    outcome: DiscoveryOutcome,
    confidence: f64,
    verification: &SemanticVerification,
) -> (DiscoveryOutcome, f64) {
    let positive = matches!(
        outcome,
        DiscoveryOutcome::Supported | DiscoveryOutcome::PartiallySupported
    );
    match verification.status.as_str() {
        "contradicted" if positive => (DiscoveryOutcome::Inconclusive, confidence.min(0.3)),
        "disputed" if positive => (outcome, confidence.min(0.55)),
        _ => (outcome, confidence),
    }
}

/// Chooses the next research question without repeating the previous one
/// without cause. Falls back to deriving a falsification question from the
/// latest record, or to the active goal when memory is empty.
pub fn choose_question(memory: &SemanticMemory, exclude_last: &str, goal: &str) -> String {
    let excluded = normalize_text(exclude_last);
    for question in memory.open_questions() {
        if normalize_text(&question) != excluded {
            return question;
        }
    }
    if let Some(latest) = memory.all().last() {
        let claim: String = latest.claim.chars().take(120).collect();
        return format!("ما الدليل الذي قد يؤيد أو يفند الادعاء التالي، ولماذا؟: {claim}");
    }
    format!("ما الدليل القابل للتحقق بشأن الهدف الحالي: {goal}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub question: String,
    pub hypothesis_claim: String,
    pub search_queries: Vec<String>,
    pub search_attempts: u32,
    pub completed_search_calls: u32,
    pub search_result_count: usize,
    pub fetch_attempts: u32,
    pub completed_fetch_calls: u32,
    pub fetched_page_count: usize,
    pub tool_errors: Vec<String>,
    pub evidence_filter_diagnostics: String,
    pub outcome: DiscoveryOutcome,
    pub rationale: Vec<String>,
    pub support_count: usize,
    pub counter_count: usize,
    pub verified_sources: usize,
    pub independent_publishers: usize,
    pub claim_supported_quotes: usize,
    #[serde(default)]
    pub synthesis_supporting_publishers: usize,
    #[serde(default)]
    pub synthesis_counter_publishers: usize,
    #[serde(default)]
    pub synthesis_overlapping_publishers: usize,
    #[serde(default)]
    pub synthesis_contested: bool,
    #[serde(default)]
    pub semantic_status: String,
    #[serde(default)]
    pub semantic_entailments: usize,
    #[serde(default)]
    pub semantic_contradictions: usize,
    #[serde(default)]
    pub semantic_unclear: usize,
    #[serde(default)]
    pub semantic_confidence: f64,
    pub confidence: f64,
    pub new_questions: Vec<String>,
    pub alternative_explanations: Vec<String>,
    pub used_cloud: bool,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

fn first_nonempty_string<'a>(item: &'a Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| {
            item[*key]
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_default()
        .to_string()
}

fn parse_evidence_list(items: &Value, supports: bool) -> Vec<Evidence> {
    let Some(array) = items.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|item| {
            let source =
                first_nonempty_string(item, &["source", "title", "publisher", "source_name"]);
            let url = first_nonempty_string(item, &["url", "locator", "source_url"]);
            let note = first_nonempty_string(
                item,
                &["note", "quote", "excerpt", "excerpt_or_note", "quoted_text"],
            );
            if source.is_empty() && url.is_empty() && note.is_empty() {
                return None;
            }
            Some(Evidence {
                source,
                locator: url,
                excerpt_or_note: note,
                supports_claim: supports,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            })
        })
        .collect()
}

fn parse_evidence_field(parsed: &Value, supports: bool) -> Vec<Evidence> {
    let keys: &[&str] = if supports {
        &[
            "supporting_evidence",
            "supporting_sources",
            "supporting_quotes",
        ]
    } else {
        &[
            "counter_evidence",
            "contradicting_evidence",
            "counter_sources",
        ]
    };
    let selected = keys
        .iter()
        .filter_map(|key| parsed[*key].as_array())
        .find(|items| !items.is_empty())
        .or_else(|| keys.iter().find_map(|key| parsed[*key].as_array()));
    selected
        .map(|items| parse_evidence_list(&Value::Array(items.clone()), supports))
        .unwrap_or_default()
}

/// Keep only evidence whose HTTPS URL was returned by web_search and whose
/// submitted quotation appears verbatim (after whitespace normalization) in
/// the corresponding web_fetch page text. Model-invented URLs or quotations
/// are not accepted as evidence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct EvidenceFilterStats {
    candidates: u32,
    invalid_https_url: u32,
    not_in_search_results: u32,
    page_not_fetched: u32,
    quote_too_short: u32,
    quote_mismatch: u32,
    accepted: u32,
}

impl EvidenceFilterStats {
    fn add(&mut self, other: &Self) {
        self.candidates = self.candidates.saturating_add(other.candidates);
        self.invalid_https_url = self
            .invalid_https_url
            .saturating_add(other.invalid_https_url);
        self.not_in_search_results = self
            .not_in_search_results
            .saturating_add(other.not_in_search_results);
        self.page_not_fetched = self.page_not_fetched.saturating_add(other.page_not_fetched);
        self.quote_too_short = self.quote_too_short.saturating_add(other.quote_too_short);
        self.quote_mismatch = self.quote_mismatch.saturating_add(other.quote_mismatch);
        self.accepted = self.accepted.saturating_add(other.accepted);
    }

    fn diagnostic(&self) -> String {
        format!(
            "evidence-filter: candidates={} accepted={} invalid_https_url={} not_in_search_results={} page_not_fetched={} quote_too_short={} quote_mismatch={}",
            self.candidates,
            self.accepted,
            self.invalid_https_url,
            self.not_in_search_results,
            self.page_not_fetched,
            self.quote_too_short,
            self.quote_mismatch
        )
    }
}

fn retain_search_result_evidence(
    items: Vec<Evidence>,
    search_results: &[WebSearchResult],
    fetched_pages: &[WebFetchResult],
) -> Vec<Evidence> {
    let (accepted, stats) =
        retain_search_result_evidence_with_stats(items, search_results, fetched_pages);
    eprintln!("{}", stats.diagnostic());
    accepted
}

fn retain_search_result_evidence_with_stats(
    items: Vec<Evidence>,
    search_results: &[WebSearchResult],
    fetched_pages: &[WebFetchResult],
) -> (Vec<Evidence>, EvidenceFilterStats) {
    let mut stats = EvidenceFilterStats::default();
    let searched: HashSet<String> = search_results
        .iter()
        .filter_map(|item| canonical_https_url(&item.url))
        .collect();
    let mut accepted = Vec::new();

    for mut item in items {
        stats.candidates = stats.candidates.saturating_add(1);
        let Some(canonical) = canonical_https_url(&item.locator) else {
            stats.invalid_https_url = stats.invalid_https_url.saturating_add(1);
            continue;
        };
        if !searched.contains(&canonical) {
            stats.not_in_search_results = stats.not_in_search_results.saturating_add(1);
            continue;
        }
        let Some(page) = fetched_pages
            .iter()
            .find(|page| canonical_https_url(&page.url).as_deref() == Some(canonical.as_str()))
        else {
            stats.page_not_fetched = stats.page_not_fetched.saturating_add(1);
            continue;
        };

        let quote = normalize_for_quote_match(&item.excerpt_or_note);
        if quote.chars().count() < 24 {
            stats.quote_too_short = stats.quote_too_short.saturating_add(1);
            continue;
        }
        let page_text = normalize_for_quote_match(&page.text);
        if !page_text.contains(&quote) {
            stats.quote_mismatch = stats.quote_mismatch.saturating_add(1);
            continue;
        }
        item.quote_offset_chars = page_text
            .find(&quote)
            .map(|byte_index| page_text[..byte_index].chars().count());
        item.page_context = crate::source::bounded_context(&page_text, &quote, 240);

        item.locator = canonical;
        if !page.title.trim().is_empty() {
            item.source = page.title.trim().to_string();
        } else if let Some(result) = search_results.iter().find(|result| {
            canonical_https_url(&result.url).as_deref() == Some(item.locator.as_str())
        }) {
            if !result.title.trim().is_empty() {
                item.source = result.title.trim().to_string();
            }
        }
        item.excerpt_or_note =
            format!("اقتباس مطابق لنص الصفحة المسترجع: {}", item.excerpt_or_note);
        accepted.push(item);
        stats.accepted = stats.accepted.saturating_add(1);
    }

    (accepted, stats)
}

fn normalize_for_quote_match(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn canonical_https_url(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    Some(parsed.to_string())
}

fn build_evidence_extraction_prompt(
    question: &str,
    claim: &str,
    search_results: &[WebSearchResult],
    fetched_pages: &[WebFetchResult],
) -> String {
    let allowed_urls = search_results
        .iter()
        .take(12)
        .map(|item| format!("- {} | {}", item.title, item.url))
        .collect::<Vec<_>>()
        .join("\n");
    let page_text = fetched_pages
        .iter()
        .take(2)
        .map(|page| {
            format!(
                "TITLE: {}\nURL: {}\nPAGE TEXT (source of quotes):\n{}",
                page.title,
                page.url,
                page.text.chars().take(5_000).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n--- PAGE BREAK ---\n\n");
    format!(
        "You are a strict evidence extraction pass, not a researcher.\n         Research question: {question}\nClaim to assess: {claim}\n\n         Allowed URLs (the quote URL must match one of these exactly):\n{allowed_urls}\n\n         Fetched page text:\n{page_text}\n\n         Return STRICT JSON only with this schema: {{\"answer_summary\":\"...\",\"supporting_evidence\":[{{\"source\":\"page title\",\"url\":\"exact URL\",\"note\":\"one exact contiguous quotation copied from PAGE TEXT\"}}],\"counter_evidence\":[{{\"source\":\"page title\",\"url\":\"exact URL\",\"note\":\"one exact contiguous quotation copied from PAGE TEXT\"}}],\"alternative_explanations\":[],\"open_questions\":[]}}.\n         Copy quotes verbatim, preserving punctuation and wording. Each quote must be at least 24 characters and appear contiguously in the supplied page text. Never summarize inside note. Do not invent URLs, titles, or quotations. If no relevant exact quote exists, leave the evidence arrays empty. The original research answer is intentionally not trusted; use only the supplied page text."
    )
}

fn parse_string_list(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::trim).filter(|s| !s.is_empty()))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// One full discovery cycle: choose -> hypothesize -> gather (cloud if a
/// gateway is configured, otherwise explicit offline analysis) -> assess ->
/// attempt falsification -> persist question and hypothesis into semantic
/// memory. Offline cycles never invent sources or results.
pub fn explore(
    memory: &mut SemanticMemory,
    brain: Option<&Brain>,
    goal: &str,
    last_question: &str,
    skills_text: &str,
    searches_cap: u32,
    now: u64,
) -> Result<DiscoveryReport, String> {
    let question = choose_question(memory, last_question, goal);
    let hypothesis_claim = format!("توجد أدلة مستقلة كافية لحسم السؤال التالي: {question}");
    let searches_cap = searches_cap.min(10);

    let mut used_input_tokens: Option<u64> = None;
    let mut used_output_tokens: Option<u64> = None;
    let mut search_queries: Vec<String> = Vec::new();
    let mut search_attempts = 0u32;
    let mut completed_search_calls = 0u32;
    let mut search_result_count = 0usize;
    let mut fetch_attempts = 0u32;
    let mut completed_fetch_calls = 0u32;
    let mut fetched_page_count = 0usize;
    let mut tool_errors = Vec::new();
    let mut evidence_filter_stats = EvidenceFilterStats::default();
    let mut provider_failed = false;
    let (support, counter, alternatives, parsed_questions, used_cloud, search_backed) = match brain
    {
        Some(brain) if searches_cap > 0 => {
            let prompt = format!(
                    "أنت محرك الاستكشاف في MD1RoBoTs. الهدف العام: {goal}\n\n\
                     المهارات الإجرائية:\n{skills_text}\n\n\
                     السؤال البحثي: {question}\n\
                     الفرضية القابلة للاختبار: {hypothesis_claim}\n\
                     معيار التفنيد: دليلان مستقلان موثقان يناقضان الفرضية، أو غياب مصادر أولية، يجعلان النتيجة غير محسومة.\n\n\
                     إلزامي قبل إخراج الإجابة: استخدم أداة OpenCode المسماة websearch لتنفيذ بحث ويب فعلي بسؤال البحث أعلاه أو استعلامات أدق؛ لا تكتفِ بمعرفتك السابقة. بعد ظهور النتائج، اختر روابط HTTPS من النتائج نفسها واستدعِ webfetch لجلب صفحة واحدة على الأقل (والأفضل صفحتين مستقلتين) واقرأ نصها. لا تكتب JSON النهائي قبل إتمام استدعاءات الأدوات. إذا لم تتمكن من استدعاء websearch أو webfetch، صرّح بذلك داخل answer_summary واترك قوائم الأدلة فارغة. لا تخترع استدعاءات أو نتائج أدوات.\n\n\
                     أجب بعد البحث بنص JSON فقط دون أي نص خارجه، بالمخطط التالي:\n\
                     {{\"answer_summary\":\"...\",\"supporting_evidence\":[{{\"source\":\"...\",\"url\":\"https://...\",\"note\":\"...\"}}],\"counter_evidence\":[{{\"source\":\"...\",\"url\":\"https://...\",\"note\":\"...\"}}],\"alternative_explanations\":[\"...\"],\"open_questions\":[\"...\"]}}\n\
                     قواعد صارمة: لا تختلق روابط أو مصادر؛ استخدم web_fetch لجلب صفحات المصادر التي عثرت عليها عبر البحث؛ لا تذكر أي دليل إلا إذا كان اقتباسًا حرفيًا متصلًا لا يقل عن 24 حرفًا من نص صفحة جرى جلبها؛ اكتب في note الاقتباس الحرفي فقط دون تلخيص أو ترجمة؛ رابط الصفحة يجب أن يطابق نتيجة البحث والجلب؛ اترك الأدلة فارغة إذا لم ينجح الجلب أو لم تجد اقتباسًا مطابقًا؛ افصل تفسيرك عن الاقتباس في answer_summary؛ ابحث عن أدلة مضادة وتفسيرات بديلة؛ لا تدّع الوعي أو المشاعر؛ أخرج ما لا تعرفه صراحة.\n\
                     لا تستخدم أكثر من {searches_cap} عملية بحث ولا أكثر من {searches_cap} عملية جلب صفحات في هذه الدورة."
                );
            let result = match brain.research_with_search_limit(&prompt, searches_cap) {
                Ok(result) => result,
                Err(error) => {
                    provider_failed = true;
                    let category = if error.contains("429")
                        || error.to_ascii_lowercase().contains("rate-limit")
                        || error.contains("free-models-per-day")
                    {
                        "rate-limited"
                    } else {
                        "provider-error"
                    };
                    eprintln!("research-provider-unavailable category={category}");
                    ResearchResult {
                        answer: String::new(),
                        queries: Vec::new(),
                        web_search_results: Vec::new(),
                        web_fetch_results: Vec::new(),
                        search_attempts: 0,
                        completed_search_calls: 0,
                        fetch_attempts: 0,
                        completed_fetch_calls: 0,
                        tool_errors: vec![format!("provider:{category}")],
                        input_tokens: None,
                        output_tokens: None,
                        provider: "offline".into(),
                        model: "none".into(),
                    }
                }
            };
            used_input_tokens = result.input_tokens;
            used_output_tokens = result.output_tokens;
            search_queries = result.queries.clone();
            search_attempts = result.search_attempts;
            completed_search_calls = result.completed_search_calls;
            search_result_count = result.web_search_results.len();
            fetch_attempts = result.fetch_attempts;
            completed_fetch_calls = result.completed_fetch_calls;
            fetched_page_count = result.web_fetch_results.len();
            tool_errors = result.tool_errors.clone();
            let mut parsed_response = extract_json_object(&result.answer);
            if parsed_response.is_none() && !result.web_fetch_results.is_empty() {
                let extraction_prompt = build_evidence_extraction_prompt(
                    &question,
                    &hypothesis_claim,
                    &result.web_search_results,
                    &result.web_fetch_results,
                );
                match brain.research_with_search_limit(&extraction_prompt, 0) {
                    Ok(extraction) => {
                        used_input_tokens = match (used_input_tokens, extraction.input_tokens) {
                            (Some(a), Some(b)) => Some(a.saturating_add(b)),
                            (None, Some(b)) => Some(b),
                            (current, None) => current,
                        };
                        used_output_tokens = match (used_output_tokens, extraction.output_tokens) {
                            (Some(a), Some(b)) => Some(a.saturating_add(b)),
                            (None, Some(b)) => Some(b),
                            (current, None) => current,
                        };
                        parsed_response = extract_json_object(&extraction.answer);
                        eprintln!(
                            "evidence-output: extraction_fallback=true json_parsed={} answer_chars={}",
                            parsed_response.is_some(),
                            extraction.answer.chars().count()
                        );
                    }
                    Err(error) => {
                        eprintln!("evidence-output: extraction_fallback=false error={}", error);
                    }
                }
            }
            match parsed_response {
                Some(parsed) => {
                    let parsed_support = parse_evidence_field(&parsed, true);
                    let parsed_counter = parse_evidence_field(&parsed, false);
                    eprintln!(
                        "evidence-output: json_parsed=true support_candidates={} counter_candidates={}",
                        parsed_support.len(),
                        parsed_counter.len()
                    );
                    let (support, support_stats) = retain_search_result_evidence_with_stats(
                        parsed_support,
                        &result.web_search_results,
                        &result.web_fetch_results,
                    );
                    let (counter, counter_stats) = retain_search_result_evidence_with_stats(
                        parsed_counter,
                        &result.web_search_results,
                        &result.web_fetch_results,
                    );
                    evidence_filter_stats.add(&support_stats);
                    evidence_filter_stats.add(&counter_stats);
                    eprintln!(
                        "evidence-filter-total {}",
                        evidence_filter_stats.diagnostic()
                    );
                    let alternatives = parse_string_list(&parsed["alternative_explanations"]);
                    let questions = parse_string_list(&parsed["open_questions"]);
                    // A provider name alone is not proof that web search ran.
                    // Require actual web_search_tool_result URLs in the response.
                    let search_backed = !result.web_search_results.is_empty()
                        && !result.web_fetch_results.is_empty();
                    (
                        support,
                        counter,
                        alternatives,
                        questions,
                        true,
                        search_backed,
                    )
                }
                None => {
                    if provider_failed {
                        eprintln!("evidence-output: skipped_after_provider_error=true");
                        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), false, false)
                    } else {
                        eprintln!(
                            "evidence-output: json_parsed=false answer_chars={}",
                            result.answer.chars().count()
                        );
                        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), true, false)
                    }
                }
            }
        }
        _ => (Vec::new(), Vec::new(), Vec::new(), Vec::new(), false, false),
    };

    let (mut outcome, mut rationale, mut confidence) =
        assess_outcome(&support, &counter, &question, search_backed);
    rationale.push(format!(
        "novelty_vs_prior_memory: {:.3} (lexical Jaccard distance to the closest prior record; informational only — not a literature novelty check and never used to filter questions)",
        memory.novelty(&question)
    ));
    let synthesis = synthesize(&support, &counter, &question);
    rationale.push(format!(
        "multi_source_synthesis: supporting_publishers={} counter_publishers={} overlapping_publishers={} contested={} (host-derived publisher counts over accepted evidence; summary only, not a correctness judgment)",
        synthesis.supporting_publishers,
        synthesis.counter_publishers,
        synthesis.overlapping_publishers,
        synthesis.contested
    ));

    // Source/provenance records, then conservative semantic verification.
    // This runs before persistence so a contradicted/disputed verdict can
    // only downgrade the outcome that is written to semantic memory.
    let mut source_records: Vec<crate::source::SourceRecord> = support
        .iter()
        .chain(counter.iter())
        .map(|e| crate::source::SourceRecord {
            url: e.locator.clone(),
            title: e.source.clone(),
            publisher: crate::source::publisher_from_url(&e.locator),
            quote: e.excerpt_or_note.clone(),
            locator: e.locator.clone(),
            verified: e.independently_verified,
            supports_claim: e.supports_claim
                && crate::source::lexical_claim_support(&hypothesis_claim, &e.excerpt_or_note),
            published_at: None,
            quote_offset_chars: e.quote_offset_chars,
            page_context: e.page_context.clone(),
        })
        .collect();
    crate::source::dedupe(&mut source_records);
    let verified_sources = source_records.iter().filter(|r| r.verified).count();
    let independent_publishers = crate::source::independent_publishers(&source_records);
    let claim_supported_quotes = source_records
        .iter()
        .filter(|r| {
            r.verified
                && r.supports_claim
                && crate::source::lexical_claim_support(&hypothesis_claim, &r.quote)
        })
        .count();
    let semantic_judgments = collect_semantic_judgments(&hypothesis_claim, &source_records, brain);
    let semantic_verification =
        verify_claim(&hypothesis_claim, &source_records, semantic_judgments);
    let (gated_outcome, gated_confidence) =
        apply_semantic_gate(outcome, confidence, &semantic_verification);
    if gated_outcome != outcome {
        rationale.push(format!(
            "semantic_gate: outcome downgraded {0} -> {1} (status={2}); judicial agreement alone never upgrades an outcome",
            outcome.label(),
            gated_outcome.label(),
            semantic_verification.status
        ));
    }
    outcome = gated_outcome;
    confidence = gated_confidence;
    if verified_sources > 0 {
        rationale.push(format!(
            "source_provenance: verified_sources={} independent_publishers={} claim_supported_quotes={} (quote matched fetched page; lexical claim support is heuristic, not semantic proof)",
            verified_sources, independent_publishers, claim_supported_quotes
        ));
    }
    rationale.push(format!(
        "semantic_verification: status={} entailments={} contradictions={} unclear={} distinct_models={} confidence={:.3} verifier_models_configured={} warnings={:?}",
        semantic_verification.status,
        semantic_verification.entailment_count,
        semantic_verification.contradiction_count,
        semantic_verification.unclear_count,
        semantic_verification.distinct_model_count,
        semantic_verification.confidence,
        verifier_model_overrides().len(),
        semantic_verification.warnings
    ));

    // Falsification attempt (explicit, never treated as proof by absence).
    if !used_cloud {
        rationale.push(
            "محاولة التفنيد: لم تُنفذ أي محاولة خارجية لغياب مزود؛ الفرضية باقية غير مفحوصة خارجيًا."
                .to_string(),
        );
    } else if counter.is_empty() {
        rationale.push(
            "محاولة التفنيد: لم يُرجع المزود دليلًا مضادًا موثقًا؛ غياب الدليل المضاد لا يثبت الفرضية."
                .to_string(),
        );
    }
    for alternative in &alternatives {
        rationale.push(format!("تفسير بديل مطروح للفحص: {alternative}"));
    }

    let new_questions: Vec<String> = if parsed_questions.is_empty() {
        vec![question.clone()]
    } else {
        parsed_questions.into_iter().take(10).collect()
    };

    // Persist the question (resolved only on a decisive outcome).
    let question_status = match outcome {
        DiscoveryOutcome::Supported => VerificationStatus::Supported,
        DiscoveryOutcome::Refuted => VerificationStatus::Refuted,
        DiscoveryOutcome::PartiallySupported => VerificationStatus::PartiallySupported,
        DiscoveryOutcome::Inconclusive => VerificationStatus::Inconclusive,
        DiscoveryOutcome::Unverified => VerificationStatus::Unverified,
    };
    let mut question_draft = KnowledgeDraft::new(KnowledgeKind::Question, question.clone());
    question_draft.verification_status = question_status;
    question_draft.confidence = confidence;
    question_draft.open_questions = new_questions.clone();
    let question_id = memory.upsert(question_draft, now)?;

    // Persist the hypothesis with separated supporting/counter evidence.
    let mut evidence_strings: Vec<String> = support
        .iter()
        .map(|e| {
            format!(
                "[مؤيد] {} — {} — {}",
                e.source, e.locator, e.excerpt_or_note
            )
        })
        .collect();
    evidence_strings.extend(counter.iter().map(|e| {
        format!(
            "[معارض] {} — {} — {}",
            e.source, e.locator, e.excerpt_or_note
        )
    }));
    let mut hypothesis_draft = if let Some(first) = support.first() {
        KnowledgeDraft::sourced(
            KnowledgeKind::Hypothesis,
            hypothesis_claim.clone(),
            first.source.clone(),
            first.locator.clone(),
        )
    } else {
        KnowledgeDraft::new(KnowledgeKind::Hypothesis, hypothesis_claim.clone())
    };
    hypothesis_draft.evidence = evidence_strings;
    hypothesis_draft.confidence = confidence;
    hypothesis_draft.verification_status = outcome.to_verification_status();
    hypothesis_draft.related_ids = vec![question_id.clone()];
    hypothesis_draft.open_questions = new_questions.clone();
    let hypothesis_id = memory.upsert(hypothesis_draft, now)?;

    // Link the first counter-evidence claim as an explicit contradiction.
    if let Some(first_counter) = counter.first() {
        if !first_counter.excerpt_or_note.is_empty() {
            let mut counter_draft = KnowledgeDraft::sourced(
                KnowledgeKind::Discovery,
                format!("دليل مضاد محتمل للفرضية: {}", first_counter.excerpt_or_note),
                first_counter.source.clone(),
                first_counter.locator.clone(),
            );
            counter_draft.evidence = vec![format!(
                "{} — {}",
                first_counter.source, first_counter.locator
            )];
            counter_draft.verification_status = VerificationStatus::Unverified;
            if let Ok(counter_id) = memory.upsert(counter_draft, now) {
                let _ = memory.link_contradiction(&hypothesis_id, &counter_id, now);
            }
        }
    }

    Ok(DiscoveryReport {
        question,
        hypothesis_claim,
        search_queries,
        search_attempts,
        completed_search_calls,
        search_result_count,
        fetch_attempts,
        completed_fetch_calls,
        fetched_page_count,
        tool_errors,
        evidence_filter_diagnostics: evidence_filter_stats.diagnostic(),
        outcome,
        rationale,
        support_count: support.len(),
        counter_count: counter.len(),
        verified_sources,
        independent_publishers,
        claim_supported_quotes,
        synthesis_supporting_publishers: synthesis.supporting_publishers,
        synthesis_counter_publishers: synthesis.counter_publishers,
        synthesis_overlapping_publishers: synthesis.overlapping_publishers,
        synthesis_contested: synthesis.contested,
        semantic_status: semantic_verification.status.clone(),
        semantic_entailments: semantic_verification.entailment_count,
        semantic_contradictions: semantic_verification.contradiction_count,
        semantic_unclear: semantic_verification.unclear_count,
        semantic_confidence: semantic_verification.confidence,
        confidence,
        new_questions,
        alternative_explanations: alternatives,
        used_cloud,
        input_tokens: used_input_tokens,
        output_tokens: used_output_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(source: &str, supports: bool) -> Evidence {
        Evidence {
            source: source.into(),
            locator: "test".into(),
            excerpt_or_note: "test evidence".into(),
            supports_claim: supports,
            independently_verified: true,
            quote_offset_chars: None,
            page_context: None,
        }
    }

    #[test]
    fn no_evidence_means_unresolved() {
        let mut h = Hypothesis::new("H1", "Q", "Claim");
        h.assess();
        assert_eq!(h.verdict, Verdict::Unresolved);
        assert_eq!(h.confidence, 0.0);
    }

    #[test]
    fn votes_are_not_evidence() {
        let mut h = Hypothesis::new("H1", "Q", "Claim");
        h.assess();
        assert_eq!(h.verdict, Verdict::Unresolved);
    }

    #[test]
    fn conflicting_verified_evidence_is_partial() {
        let mut h = Hypothesis::new("H1", "Q", "Claim");
        h.evidence.push(evidence("source-a", true));
        h.counter_evidence.push(evidence("source-b", false));
        h.assess();
        assert_eq!(h.verdict, Verdict::Partially);
    }

    fn sourced_evidence(source: &str, url: &str, supports: bool) -> Evidence {
        Evidence {
            source: source.into(),
            locator: url.into(),
            excerpt_or_note: "evidence note".into(),
            supports_claim: supports,
            independently_verified: false,
            quote_offset_chars: None,
            page_context: None,
        }
    }

    #[test]
    fn no_sourced_evidence_is_unverified_not_supported() {
        let (outcome, rationale, confidence) = assess_outcome(&[], &[], "سؤال؟", true);
        assert_eq!(outcome, DiscoveryOutcome::Unverified);
        assert!(confidence <= UNSOURCED_MAX_CONFIDENCE);
        assert!(!rationale.is_empty());
    }

    #[test]
    fn model_only_evidence_is_capped_at_partial() {
        let support = vec![
            sourced_evidence("وكالة أ", "https://a.example.org/x", true),
            sourced_evidence("صحيفة ب", "https://b.example.org/y", true),
        ];
        let (outcome, _, _) = assess_outcome(&support, &[], "سؤال؟", false);
        assert_eq!(outcome, DiscoveryOutcome::PartiallySupported);
    }

    #[test]
    fn search_backed_two_distinct_sources_can_support() {
        let support = vec![
            sourced_evidence("وكالة أ", "https://a.example.org/x", true),
            sourced_evidence("صحيفة ب", "https://b.example.org/y", true),
        ];
        let (outcome, _, _) = assess_outcome(&support, &[], "سؤال؟", true);
        assert_eq!(outcome, DiscoveryOutcome::PartiallySupported);
    }

    #[test]
    fn duplicate_source_does_not_count_twice() {
        let support = vec![
            sourced_evidence("وكالة أ", "https://a.example.org/x", true),
            sourced_evidence("وكالة أ", "https://a.example.org/z", true),
        ];
        let (outcome, _, _) = assess_outcome(&support, &[], "سؤال؟", true);
        assert_ne!(outcome, DiscoveryOutcome::Supported);
    }

    #[test]
    fn two_independent_counters_refute() {
        let counter = vec![
            sourced_evidence("مختبر أ", "https://lab-a.example.org/r", false),
            sourced_evidence("مختبر ب", "https://lab-b.example.org/r", false),
        ];
        let (outcome, _, _) = assess_outcome(&[], &counter, "سؤال؟", true);
        assert_eq!(outcome, DiscoveryOutcome::Inconclusive);
    }

    #[test]
    fn synthesis_counts_distinct_publishers_overlap_and_contested() {
        let support = vec![
            sourced_evidence("وكالة أ", "https://a.example.org/x", true),
            sourced_evidence("وكالة أ", "https://a.example.org/y", true),
            sourced_evidence("وكالة ب", "https://b.example.org/z", true),
        ];
        let counter = vec![sourced_evidence(
            "وكالة ب",
            "https://b.example.org/counter",
            false,
        )];
        let summary = synthesize(&support, &counter, "سؤال؟");
        assert_eq!(summary.supporting_publishers, 2);
        assert_eq!(summary.counter_publishers, 1);
        assert_eq!(summary.overlapping_publishers, 1);
        assert!(summary.contested);

        let one_sided = synthesize(&support, &[], "سؤال؟");
        assert!(!one_sided.contested);
        assert_eq!(one_sided.counter_publishers, 0);
    }

    #[test]
    fn evidence_filter_reports_each_provenance_rejection_reason() {
        let search_url = "https://search.example.org/page";
        let not_searched = "https://not-searched.example.org/page";
        let not_fetched = "https://not-fetched.example.org/page";
        let fetched = vec![WebFetchResult {
            title: "Search page".into(),
            url: search_url.into(),
            text: "This page contains an exact quotation that is long enough to be retained."
                .into(),
        }];
        let searched = vec![
            WebSearchResult {
                title: "Search page".into(),
                url: search_url.into(),
            },
            WebSearchResult {
                title: "Not fetched".into(),
                url: not_fetched.into(),
            },
        ];
        let quote = "This page contains an exact quotation that is long enough to be retained.";
        let items = vec![
            Evidence {
                source: "invalid".into(),
                locator: "http://insecure.example.org".into(),
                excerpt_or_note: quote.into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
            Evidence {
                source: "not searched".into(),
                locator: not_searched.into(),
                excerpt_or_note: quote.into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
            Evidence {
                source: "not fetched".into(),
                locator: not_fetched.into(),
                excerpt_or_note: quote.into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
            Evidence {
                source: "short".into(),
                locator: search_url.into(),
                excerpt_or_note: "too short".into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
            Evidence {
                source: "mismatch".into(),
                locator: search_url.into(),
                excerpt_or_note: "This is a plausible but fabricated quotation not in the page."
                    .into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
            Evidence {
                source: "valid".into(),
                locator: search_url.into(),
                excerpt_or_note: quote.into(),
                supports_claim: true,
                independently_verified: false,
                quote_offset_chars: None,
                page_context: None,
            },
        ];

        let (accepted, stats) =
            retain_search_result_evidence_with_stats(items, &searched, &fetched);
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].quote_offset_chars, Some(0));
        assert!(accepted[0]
            .page_context
            .as_deref()
            .unwrap_or_default()
            .contains("exact quotation"));
        assert_eq!(stats.candidates, 6);
        assert_eq!(stats.invalid_https_url, 1);
        assert_eq!(stats.not_in_search_results, 1);
        assert_eq!(stats.page_not_fetched, 1);
        assert_eq!(stats.quote_too_short, 1);
        assert_eq!(stats.quote_mismatch, 1);
        assert_eq!(stats.accepted, 1);
    }

    #[test]
    fn evidence_parser_accepts_common_quote_and_locator_aliases() {
        let parsed = serde_json::json!({
            "supporting_sources": [{
                "title": "Example source",
                "source_url": "https://example.org/paper",
                "quote": "A verbatim quotation that is long enough to pass provenance validation."
            }]
        });
        let evidence = parse_evidence_field(&parsed, true);
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].source, "Example source");
        assert_eq!(evidence[0].locator, "https://example.org/paper");
        assert!(evidence[0]
            .excerpt_or_note
            .starts_with("A verbatim quotation"));
        assert!(evidence[0].supports_claim);
    }

    #[test]
    fn nonempty_evidence_alias_wins_over_empty_primary_array() {
        let parsed = serde_json::json!({
            "supporting_evidence": [],
            "supporting_sources": [{
                "title": "Example source",
                "source_url": "https://example.org/paper",
                "quote": "A verbatim quotation that is long enough to pass provenance validation."
            }]
        });
        let evidence = parse_evidence_field(&parsed, true);
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].locator, "https://example.org/paper");
    }

    #[test]
    fn evidence_must_match_a_real_search_result_url() {
        let url = "https://real.example.org/story";
        let quote = "توضح الصفحة أن التجربة أُجريت في عام 2024 وفق بروتوكول منشور.";
        let returned = vec![WebSearchResult {
            title: "العنوان الذي أعاده البحث".into(),
            url: url.into(),
        }];
        let fetched = vec![WebFetchResult {
            title: "عنوان الصفحة الأصلية".into(),
            url: url.into(),
            text: quote.into(),
        }];
        assert_eq!(canonical_https_url(url).as_deref(), Some(url));
        assert!(normalize_for_quote_match(quote).chars().count() >= 24);
        let evidence = Evidence {
            source: "عنوان غير موثوق".into(),
            locator: url.into(),
            excerpt_or_note: quote.into(),
            supports_claim: true,
            independently_verified: false,
            quote_offset_chars: None,
            page_context: None,
        };
        let accepted = retain_search_result_evidence(vec![evidence], &returned, &fetched);
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].source, "عنوان الصفحة الأصلية");
        assert_eq!(accepted[0].locator, url);
        assert!(accepted[0].excerpt_or_note.contains("اقتباس مطابق"));
    }

    #[test]
    fn non_https_search_urls_are_rejected() {
        let model_evidence = vec![
            sourced_evidence("محلي", "http://example.org/a", true),
            sourced_evidence("بيانات اعتماد", "https://user:pass@example.org/a", true),
        ];
        let returned = vec![
            WebSearchResult {
                title: "محلي".into(),
                url: "http://example.org/a".into(),
            },
            WebSearchResult {
                title: "غير صالح".into(),
                url: "https://example.org/a".into(),
            },
        ];
        assert!(retain_search_result_evidence(model_evidence, &returned, &[]).is_empty());
    }

    #[test]
    fn fabricated_or_inexact_quotes_are_rejected() {
        let searched = vec![WebSearchResult {
            title: "مصدر".into(),
            url: "https://source.example.org/page".into(),
        }];
        let fetched = vec![WebFetchResult {
            title: "مصدر".into(),
            url: "https://source.example.org/page".into(),
            text: "النص الأصلي يحتوي على معلومة محددة يمكن التحقق منها.".into(),
        }];
        let fabricated = vec![sourced_evidence(
            "مصدر",
            "https://source.example.org/page",
            true,
        )];
        assert!(retain_search_result_evidence(fabricated, &searched, &fetched).is_empty());
    }

    #[test]
    fn fetched_page_must_match_a_search_result() {
        let searched = vec![WebSearchResult {
            title: "نتيجة بحث".into(),
            url: "https://search.example.org/page".into(),
        }];
        let fetched = vec![WebFetchResult {
            title: "صفحة أخرى".into(),
            url: "https://other.example.org/page".into(),
            text: "اقتباس حرفي طويل بما يكفي لاختبار المطابقة هنا.".into(),
        }];
        let evidence = vec![sourced_evidence(
            "صفحة أخرى",
            "https://other.example.org/page",
            true,
        )];
        assert!(retain_search_result_evidence(evidence, &searched, &fetched).is_empty());
    }

    #[test]
    fn extract_json_object_finds_schema_after_malformed_preamble() {
        let text = "ملاحظة {not-json} ثم النتيجة:\n```json\n{\"answer_summary\":\"brace } inside string\",\"supporting_evidence\":[]}\n```";
        let parsed = extract_json_object(text).expect("schema JSON object expected");
        assert_eq!(parsed["answer_summary"], "brace } inside string");
        assert!(parsed["supporting_evidence"].is_array());
        assert!(extract_json_object("لا يوجد JSON هنا").is_none());
    }

    fn temp_memory(tag: &str) -> (std::path::PathBuf, SemanticMemory) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "md1-discovery-test-{}-{tag}-{nanos}.jsonl",
            std::process::id()
        ));
        let memory = SemanticMemory::load(&path).unwrap();
        (path, memory)
    }

    #[test]
    fn choose_question_skips_the_previous_question() {
        let (path, mut memory) = temp_memory("choose");
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Question, "السؤال الأول المفتوح؟"),
                100,
            )
            .unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Question, "السؤال الثاني المفتوح؟"),
                110,
            )
            .unwrap();
        let chosen = choose_question(&memory, "السؤال الأول المفتوح؟", "هدف");
        assert_eq!(chosen, "السؤال الثاني المفتوح؟");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn validated_page_context_requires_core_quote_inside_context() {
        let make_record = |page_context: Option<String>| crate::source::SourceRecord {
            url: "https://a.example.org/x".into(),
            title: "t".into(),
            publisher: "a.example.org".into(),
            quote: "اقتباس مطابق لنص الصفحة المسترجع: the core quotation text here".into(),
            locator: "https://a.example.org/x".into(),
            verified: true,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: Some(12),
            page_context,
        };
        let complete = make_record(Some(
            "prefix words the core quotation text here suffix words".into(),
        ));
        assert!(validated_page_context(&complete).is_some());
        let incomplete = make_record(Some("prefix words without the passage suffix".into()));
        assert!(validated_page_context(&incomplete).is_none());
        let missing = make_record(None);
        assert!(validated_page_context(&missing).is_none());
    }

    #[test]
    fn semantic_judgment_parser_never_invents_entailment() {
        let entails = parse_semantic_judgment(
            "m1",
            "{\"label\":\"entails\",\"confidence\":0.8,\"rationale\":\"quote states it\"}",
            "https://a.example/source",
        );
        assert_eq!(entails.label, JudgmentLabel::Entails);
        assert_eq!(entails.confidence, 0.8);
        assert_eq!(
            entails.source_url.as_deref(),
            Some("https://a.example/source")
        );
        let contradicts = parse_semantic_judgment(
            "m1",
            "{\"label\":\"contradicts\",\"confidence\":0.7,\"rationale\":\"opposite\"}",
            "https://b.example/source",
        );
        assert_eq!(contradicts.label, JudgmentLabel::Contradicts);
        let invalid = parse_semantic_judgment("m1", "not json at all", "https://a.example/source");
        assert_eq!(invalid.label, JudgmentLabel::Unclear);
        assert_eq!(invalid.confidence, 0.0);
        let bad_confidence = parse_semantic_judgment(
            "m1",
            "{\"label\":\"entails\",\"confidence\":\"high\"}",
            "https://a.example/source",
        );
        assert_eq!(bad_confidence.confidence, 0.0);
    }

    fn fake_verification(status: &str) -> SemanticVerification {
        SemanticVerification {
            claim: "claim".into(),
            verified_source_count: 2,
            independent_publisher_count: 2,
            distinct_model_count: 2,
            entailing_model_count: 2,
            independently_confirming_model_count: 2,
            common_entailing_source_count: 2,
            entailment_count: 0,
            contradiction_count: 0,
            unclear_count: 0,
            confidence: 0.0,
            status: status.into(),
            judgments: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn semantic_gate_only_downgrades_never_upgrades() {
        let (outcome, confidence) = apply_semantic_gate(
            DiscoveryOutcome::PartiallySupported,
            0.55,
            &fake_verification("contradicted"),
        );
        assert_eq!(outcome, DiscoveryOutcome::Inconclusive);
        assert_eq!(confidence, 0.3);
        let (outcome, confidence) = apply_semantic_gate(
            DiscoveryOutcome::Unverified,
            0.1,
            &fake_verification("supported"),
        );
        assert_eq!(outcome, DiscoveryOutcome::Unverified);
        assert_eq!(confidence, 0.1);
        let (outcome, confidence) = apply_semantic_gate(
            DiscoveryOutcome::PartiallySupported,
            0.8,
            &fake_verification("disputed"),
        );
        assert_eq!(outcome, DiscoveryOutcome::PartiallySupported);
        assert_eq!(confidence, 0.55);
    }

    #[test]
    fn offline_explore_never_fabricates_evidence() {
        let (path, mut memory) = temp_memory("offline");
        let report = explore(&mut memory, None, "هدف تجريبي", "", "skills", 3, 500).unwrap();
        assert!(!report.used_cloud);
        assert_eq!(report.outcome, DiscoveryOutcome::Unverified);
        assert_eq!(report.support_count, 0);
        assert_eq!(report.counter_count, 0);
        let records = memory.all();
        let hypothesis = records
            .iter()
            .find(|r| r.kind == KnowledgeKind::Hypothesis)
            .expect("offline cycle must still record the hypothesis");
        assert!(hypothesis.evidence.is_empty());
        assert_ne!(
            hypothesis.verification_status,
            VerificationStatus::Supported
        );
        assert_eq!(hypothesis.source, UNSOURCED_SOURCE);
        assert!(report
            .rationale
            .iter()
            .any(|line| line.starts_with("novelty_vs_prior_memory:")));
        let _ = std::fs::remove_file(&path);
    }
}
