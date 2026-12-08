//! Conservative, model-agnostic semantic verification.
//!
//! This module does not pretend that lexical overlap or model agreement proves
//! truth. It preserves each independent judgment, counts support/refutation,
//! detects disagreement, and requires provenance plus publisher diversity.

use crate::source::{independent_publishers, SourceRecord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JudgmentLabel {
    Entails,
    Contradicts,
    Unclear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelJudgment {
    pub model: String,
    /// Canonical source judged by this model; required for cross-model, same-source agreement.
    #[serde(default)]
    pub source_url: Option<String>,
    pub label: JudgmentLabel,
    pub confidence: f64,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticVerification {
    pub claim: String,
    pub verified_source_count: usize,
    pub independent_publisher_count: usize,
    #[serde(default)]
    pub distinct_model_count: usize,
    #[serde(default)]
    pub entailing_model_count: usize,
    /// Models that independently entail the same two or more verified sources.
    #[serde(default)]
    pub independently_confirming_model_count: usize,
    /// Number of shared, independently published sources affirmed by those models.
    #[serde(default)]
    pub common_entailing_source_count: usize,
    pub entailment_count: usize,
    pub contradiction_count: usize,
    pub unclear_count: usize,
    pub confidence: f64,
    pub status: String, // supported | contradicted | disputed | insufficient-evidence
    pub judgments: Vec<ModelJudgment>,
    pub warnings: Vec<String>,
}

/// Aggregate judgments without erasing disagreement. Repeated outputs from
/// one model are retained for audit but never count as independent model votes.
/// A claim is `supported` only when two distinct models entail the same two or
/// more verified sources from independent publishers. This is a policy, not proof.
pub fn verify_claim(
    claim: &str,
    sources: &[SourceRecord],
    judgments: Vec<ModelJudgment>,
) -> SemanticVerification {
    let verified: Vec<SourceRecord> = sources.iter().filter(|s| s.verified).cloned().collect();
    let publishers = independent_publishers(&verified);
    let distinct_models: BTreeSet<String> = judgments
        .iter()
        .map(|j| j.model.trim().to_ascii_lowercase())
        .filter(|model| !model.is_empty())
        .collect();
    let distinct_model_count = distinct_models.len();
    let entailing_models: BTreeSet<String> = judgments
        .iter()
        .filter(|j| j.label == JudgmentLabel::Entails)
        .map(|j| j.model.trim().to_ascii_lowercase())
        .filter(|model| !model.is_empty())
        .collect();
    let entailing_model_count = entailing_models.len();
    let verified_urls: BTreeSet<String> = verified
        .iter()
        .filter_map(|source| crate::source::canonical_url(&source.url))
        .collect();
    let mut entailing_sources_by_model: std::collections::BTreeMap<String, BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for judgment in judgments
        .iter()
        .filter(|j| j.label == JudgmentLabel::Entails)
    {
        let model = judgment.model.trim().to_ascii_lowercase();
        let Some(url) = judgment
            .source_url
            .as_deref()
            .and_then(crate::source::canonical_url)
        else {
            continue;
        };
        if !model.is_empty() && verified_urls.contains(&url) {
            entailing_sources_by_model
                .entry(model)
                .or_default()
                .insert(url);
        }
    }
    let model_source_sets: Vec<(&String, &BTreeSet<String>)> =
        entailing_sources_by_model.iter().collect();
    // Count every model that participates in at least one qualifying
    // cross-model pair. Preserve the union of qualifying shared sources for
    // audit, rather than stopping at the first pair encountered.
    let mut common_entailing_sources = BTreeSet::new();
    let mut independently_confirming_models = BTreeSet::new();
    for left in 0..model_source_sets.len() {
        for right in (left + 1)..model_source_sets.len() {
            let common: BTreeSet<String> = model_source_sets[left]
                .1
                .intersection(model_source_sets[right].1)
                .cloned()
                .collect();
            if common.len() < 2 {
                continue;
            }
            let common_records: Vec<SourceRecord> = verified
                .iter()
                .filter(|source| {
                    crate::source::canonical_url(&source.url)
                        .is_some_and(|url| common.contains(&url))
                })
                .cloned()
                .collect();
            if independent_publishers(&common_records) >= 2 {
                independently_confirming_models.insert(model_source_sets[left].0.clone());
                independently_confirming_models.insert(model_source_sets[right].0.clone());
                common_entailing_sources.extend(common);
            }
        }
    }
    let independently_confirming_model_count = independently_confirming_models.len();
    let common_entailing_source_count = common_entailing_sources.len();
    let common_entailing_publishers = if common_entailing_sources.is_empty() {
        0
    } else {
        independent_publishers(
            &verified
                .iter()
                .filter(|source| {
                    crate::source::canonical_url(&source.url)
                        .is_some_and(|url| common_entailing_sources.contains(&url))
                })
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let entailment_count = judgments
        .iter()
        .filter(|j| j.label == JudgmentLabel::Entails)
        .count();
    let contradiction_count = judgments
        .iter()
        .filter(|j| j.label == JudgmentLabel::Contradicts)
        .count();
    let unclear_count = judgments.len() - entailment_count - contradiction_count;
    let mut warnings = Vec::new();
    if verified.is_empty() {
        warnings.push("لا يوجد مصدر موثق؛ أحكام النموذج وحدها لا تكفي".into());
    }
    if publishers < 2 {
        warnings.push("استقلال ناشرين غير كافٍ للتحقق متعدد المصادر".into());
    }
    if independently_confirming_model_count < 2 {
        warnings.push(
            "يلزم نموذجان مختلفان يؤيدان المصدرين الموثقين نفسيهما على الأقل ومن ناشرين مستقلين؛ تكرار الأحكام أو توزيع التأييد على مصادر مختلفة لا يكفي".into(),
        );
    }
    if contradiction_count > 0 && entailment_count > 0 {
        warnings.push("تعارض صريح بين أحكام النماذج أو الأدلة؛ حُفظ ولم يُسوَّ بالإجماع".into());
    }
    if judgments
        .iter()
        .any(|j| !j.confidence.is_finite() || !(0.0..=1.0).contains(&j.confidence))
    {
        warnings.push("ثقة نموذجية غير صالحة؛ خُفضت إلى صفر في التجميع".into());
    }
    let confidence_sum: f64 = judgments
        .iter()
        .filter(|j| j.label == JudgmentLabel::Entails)
        .map(|j| {
            if j.confidence.is_finite() {
                j.confidence.clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .sum();
    let confidence = if entailment_count == 0 {
        0.0
    } else {
        (confidence_sum / entailment_count as f64)
            * (publishers.min(2) as f64 / 2.0)
            * (verified.len().min(2) as f64 / 2.0)
            * (independently_confirming_model_count.min(2) as f64 / 2.0)
    };
    let status = if contradiction_count > 0 && entailment_count > 0 {
        "disputed"
    } else if contradiction_count > 0 && entailment_count == 0 {
        "contradicted"
    } else if entailment_count >= 2
        && verified.len() >= 2
        && publishers >= 2
        && independently_confirming_model_count >= 2
        && common_entailing_source_count >= 2
        && common_entailing_publishers >= 2
    {
        "supported"
    } else {
        "insufficient-evidence"
    };
    SemanticVerification {
        claim: claim.to_string(),
        verified_source_count: verified.len(),
        independent_publisher_count: publishers,
        distinct_model_count,
        entailing_model_count,
        independently_confirming_model_count,
        common_entailing_source_count,
        entailment_count,
        contradiction_count,
        unclear_count,
        confidence,
        status: status.into(),
        judgments,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE_A: &str = "https://a.example/x";
    const SOURCE_B: &str = "https://b.example/y";

    fn source(url: &str) -> SourceRecord {
        SourceRecord {
            url: url.into(),
            title: "t".into(),
            publisher: String::new(),
            quote: "verified quote".into(),
            locator: url.into(),
            verified: true,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: None,
            page_context: None,
        }
    }
    fn judgment(model: &str, label: JudgmentLabel, source_url: &str) -> ModelJudgment {
        ModelJudgment {
            model: model.into(),
            source_url: Some(source_url.into()),
            label,
            confidence: 0.9,
            rationale: "test".into(),
        }
    }

    #[test]
    fn requires_independent_models_to_entail_the_same_independent_sources() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("model-a", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-a", JudgmentLabel::Entails, SOURCE_B),
                judgment("model-b", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-b", JudgmentLabel::Entails, SOURCE_B),
            ],
        );
        assert_eq!(result.status, "supported");
        assert_eq!(result.independent_publisher_count, 2);
        assert_eq!(result.distinct_model_count, 2);
        assert_eq!(result.entailing_model_count, 2);
        assert_eq!(result.independently_confirming_model_count, 2);
        assert_eq!(result.common_entailing_source_count, 2);
    }

    #[test]
    fn counts_all_models_participating_in_independent_confirmation() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("model-a", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-a", JudgmentLabel::Entails, SOURCE_B),
                judgment("model-b", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-b", JudgmentLabel::Entails, SOURCE_B),
                judgment("model-c", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-c", JudgmentLabel::Entails, SOURCE_B),
                // This model only agrees on one source and must not count.
                judgment("model-d", JudgmentLabel::Entails, SOURCE_A),
            ],
        );
        assert_eq!(result.status, "supported");
        assert_eq!(result.distinct_model_count, 4);
        assert_eq!(result.entailing_model_count, 4);
        assert_eq!(result.independently_confirming_model_count, 3);
        assert_eq!(result.common_entailing_source_count, 2);
    }

    #[test]
    fn repeated_judgments_from_one_model_are_not_independent_votes() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("same-model", JudgmentLabel::Entails, SOURCE_A),
                judgment(" SAME-MODEL ", JudgmentLabel::Entails, SOURCE_B),
            ],
        );
        assert_eq!(result.entailment_count, 2);
        assert_eq!(result.distinct_model_count, 1);
        assert_eq!(result.entailing_model_count, 1);
        assert_eq!(result.status, "insufficient-evidence");
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("نموذجان مختلفان")));
    }

    #[test]
    fn a_second_model_that_only_says_unclear_does_not_create_support() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("model-a", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-a", JudgmentLabel::Entails, SOURCE_B),
                judgment("model-b", JudgmentLabel::Unclear, SOURCE_A),
                judgment("model-b", JudgmentLabel::Unclear, SOURCE_B),
            ],
        );
        assert_eq!(result.distinct_model_count, 2);
        assert_eq!(result.entailing_model_count, 1);
        assert_eq!(result.status, "insufficient-evidence");
    }

    #[test]
    fn split_support_across_different_sources_is_not_independent_confirmation() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("model-a", JudgmentLabel::Entails, SOURCE_A),
                judgment("model-a", JudgmentLabel::Unclear, SOURCE_B),
                judgment("model-b", JudgmentLabel::Unclear, SOURCE_A),
                judgment("model-b", JudgmentLabel::Entails, SOURCE_B),
            ],
        );
        assert_eq!(result.entailing_model_count, 2);
        assert_eq!(result.independently_confirming_model_count, 0);
        assert_eq!(result.common_entailing_source_count, 0);
        assert_eq!(result.status, "insufficient-evidence");
    }

    #[test]
    fn disagreement_is_not_collapsed_into_consensus() {
        let result = verify_claim(
            "claim",
            &[source(SOURCE_A), source(SOURCE_B)],
            vec![
                judgment("m1", JudgmentLabel::Entails, SOURCE_A),
                judgment("m1", JudgmentLabel::Entails, SOURCE_B),
                judgment("m2", JudgmentLabel::Contradicts, SOURCE_A),
                judgment("m2", JudgmentLabel::Contradicts, SOURCE_B),
            ],
        );
        assert_eq!(result.status, "disputed");
        assert_eq!(result.contradiction_count, 2);
        assert!(!result.warnings.is_empty());
    }
}
