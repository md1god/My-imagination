//! Conservative, model-agnostic semantic verification.
//!
//! This module does not pretend that lexical overlap or model agreement proves
//! truth. It preserves each independent judgment, counts support/refutation,
//! detects disagreement, and requires provenance plus publisher diversity.

use crate::source::{independent_publishers, SourceRecord};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JudgmentLabel {
    Entails,
    Contradicts,
    Unclear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelJudgment {
    pub model: String,
    pub label: JudgmentLabel,
    pub confidence: f64,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticVerification {
    pub claim: String,
    pub verified_source_count: usize,
    pub independent_publisher_count: usize,
    pub entailment_count: usize,
    pub contradiction_count: usize,
    pub unclear_count: usize,
    pub confidence: f64,
    pub status: String, // supported | contradicted | disputed | insufficient-evidence
    pub judgments: Vec<ModelJudgment>,
    pub warnings: Vec<String>,
}

/// Aggregate independent judgments without erasing disagreement.
/// A claim is `supported` only when it has at least two verified sources from
/// two publishers and no contradiction judgment. This is a decision policy,
/// not a proof of truth or an LLM consciousness test.
pub fn verify_claim(
    claim: &str,
    sources: &[SourceRecord],
    judgments: Vec<ModelJudgment>,
) -> SemanticVerification {
    let verified: Vec<SourceRecord> = sources.iter().filter(|s| s.verified).cloned().collect();
    let publishers = independent_publishers(&verified);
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
    };
    let status = if contradiction_count > 0 && entailment_count > 0 {
        "disputed"
    } else if contradiction_count > 0 && entailment_count == 0 {
        "contradicted"
    } else if entailment_count >= 2 && verified.len() >= 2 && publishers >= 2 {
        "supported"
    } else {
        "insufficient-evidence"
    };
    SemanticVerification {
        claim: claim.to_string(),
        verified_source_count: verified.len(),
        independent_publisher_count: publishers,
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
        }
    }
    fn judgment(model: &str, label: JudgmentLabel) -> ModelJudgment {
        ModelJudgment {
            model: model.into(),
            label,
            confidence: 0.9,
            rationale: "test".into(),
        }
    }

    #[test]
    fn requires_independent_sources_and_preserves_support() {
        let result = verify_claim(
            "claim",
            &[source("https://a.example/x"), source("https://b.example/y")],
            vec![
                judgment("m1", JudgmentLabel::Entails),
                judgment("m2", JudgmentLabel::Entails),
            ],
        );
        assert_eq!(result.status, "supported");
        assert_eq!(result.independent_publisher_count, 2);
    }

    #[test]
    fn disagreement_is_not_collapsed_into_consensus() {
        let result = verify_claim(
            "claim",
            &[source("https://a.example/x"), source("https://b.example/y")],
            vec![
                judgment("m1", JudgmentLabel::Entails),
                judgment("m2", JudgmentLabel::Contradicts),
            ],
        );
        assert_eq!(result.status, "disputed");
        assert_eq!(result.contradiction_count, 1);
        assert!(!result.warnings.is_empty());
    }
}
