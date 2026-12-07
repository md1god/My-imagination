//! Safe self-improvement gate: compare a candidate scorecard with a baseline.
//!
//! This module decides accept/reject from *measured* numbers only (build,
//! formatting, locked tests, aggregate score). It never edits source code,
//! never touches `main`, and never grants secrets. A candidate produced in an
//! isolated sandbox/worktree is scored externally (CI runs fmt/check/test and
//! writes the two JSON scorecards); this gate then records the decision as an
//! organism episode. Changing text files or a curiosity counter is not, by
//! itself, an improvement and is always rejected here.

use crate::organism::{append_episode, Episode};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scorecard {
    pub build_ok: bool,
    pub format_ok: bool,
    pub tests_passed: u32,
    pub tests_failed: u32,
    /// Aggregate quality score in [0, 1] computed by the external harness
    /// (for example: weighted pass rate of the locked test suite).
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub accepted: bool,
    pub reasons: Vec<String>,
}

/// Score regressions smaller than this are treated as noise, not improvement
/// or regression.
pub const SCORE_EPSILON: f64 = 0.005;

/// Pure gate: a candidate is accepted only if every hard gate passes and no
/// measured dimension regresses against the baseline.
pub fn assess(baseline: &Scorecard, candidate: &Scorecard) -> Decision {
    let mut reasons: Vec<String> = Vec::new();

    if !candidate.build_ok {
        reasons.push("reject: candidate build_ok is false".into());
    }
    if !candidate.format_ok {
        reasons.push("reject: candidate format_ok is false".into());
    }
    if candidate.tests_failed > baseline.tests_failed {
        reasons.push(format!(
            "reject: failed tests increased ({} -> {})",
            baseline.tests_failed, candidate.tests_failed
        ));
    }
    if candidate.tests_passed < baseline.tests_passed {
        reasons.push(format!(
            "reject: passed tests decreased ({} -> {})",
            baseline.tests_passed, candidate.tests_passed
        ));
    }
    if !candidate.score.is_finite() || !(0.0..=1.0).contains(&candidate.score) {
        reasons.push("reject: candidate score is not a finite value in [0,1]".into());
    } else if candidate.score < baseline.score - SCORE_EPSILON {
        reasons.push(format!(
            "reject: score regressed ({:.4} -> {:.4})",
            baseline.score, candidate.score
        ));
    }

    if reasons.is_empty() {
        reasons.push(format!(
            "accept: all gates pass; score {:.4} vs baseline {:.4}; tests {}/{} passed, {} failed",
            candidate.score,
            baseline.score,
            candidate.tests_passed,
            candidate.tests_passed + candidate.tests_failed,
            candidate.tests_failed
        ));
        Decision {
            accepted: true,
            reasons,
        }
    } else {
        Decision {
            accepted: false,
            reasons,
        }
    }
}

/// Measurable discovery-quality metrics, computed from the semantic memory
/// and token accounting (see `SemanticMemory::stats`). Record count and
/// self-declared confidence are deliberately *not* inputs: only sourced,
/// non-duplicate, challenged knowledge counts as progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveryMetrics {
    pub new_nonduplicate_claims: u32,
    pub sourced_claims: u32,
    pub total_claims: u32,
    pub unsourced_ratio: f64,
    pub hypotheses_challenged: u32,
    pub contradictions_found: u32,
    pub open_questions_closed_with_evidence: u32,
    pub open_questions_total: u32,
    pub duplicate_ratio: f64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl DiscoveryMetrics {
    fn total_tokens(&self) -> u64 {
        self.input_tokens.saturating_add(self.output_tokens)
    }
}

/// Gate for discovery quality: rejects fake improvement (more records with
/// worse sourcing/duplication), stagnant cycles, and token blowouts that
/// buy no additional sourced knowledge.
pub fn assess_discovery(baseline: &DiscoveryMetrics, candidate: &DiscoveryMetrics) -> Decision {
    let mut reasons: Vec<String> = Vec::new();
    let valid_ratio = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);

    if !valid_ratio(candidate.unsourced_ratio) || !valid_ratio(candidate.duplicate_ratio) {
        reasons.push("reject: candidate ratios must be finite values in [0,1]".into());
    }
    if candidate.unsourced_ratio > baseline.unsourced_ratio + 0.05 {
        reasons.push(format!(
            "reject: unsourced ratio worsened ({:.3} -> {:.3})",
            baseline.unsourced_ratio, candidate.unsourced_ratio
        ));
    }
    if candidate.duplicate_ratio > baseline.duplicate_ratio + 0.05 {
        reasons.push(format!(
            "reject: duplicate ratio worsened ({:.3} -> {:.3})",
            baseline.duplicate_ratio, candidate.duplicate_ratio
        ));
    }
    if candidate.sourced_claims < baseline.sourced_claims {
        reasons.push(format!(
            "reject: sourced claims decreased ({} -> {})",
            baseline.sourced_claims, candidate.sourced_claims
        ));
    }

    let measurable_progress = candidate.new_nonduplicate_claims > baseline.new_nonduplicate_claims
        || candidate.sourced_claims > baseline.sourced_claims
        || candidate.contradictions_found > baseline.contradictions_found
        || candidate.open_questions_closed_with_evidence
            > baseline.open_questions_closed_with_evidence;
    if !measurable_progress {
        reasons.push(
            "reject: no measurable discovery progress (record count or stated confidence alone does not count)"
                .into(),
        );
    }

    let baseline_tokens = baseline.total_tokens();
    let token_ceiling = baseline_tokens
        .saturating_mul(3)
        .max(baseline_tokens.saturating_add(50_000));
    if candidate.total_tokens() > token_ceiling
        && candidate.sourced_claims <= baseline.sourced_claims
    {
        reasons.push(format!(
            "reject: token use {} exceeds ceiling {} without more sourced claims",
            candidate.total_tokens(),
            token_ceiling
        ));
    }

    if reasons.is_empty() {
        reasons.push(format!(
            "accept: sourced {} -> {}, unsourced_ratio {:.3} -> {:.3}, contradictions {} -> {}, tokens {} -> {}",
            baseline.sourced_claims,
            candidate.sourced_claims,
            baseline.unsourced_ratio,
            candidate.unsourced_ratio,
            baseline.contradictions_found,
            candidate.contradictions_found,
            baseline_tokens,
            candidate.total_tokens()
        ));
        Decision {
            accepted: true,
            reasons,
        }
    } else {
        Decision {
            accepted: false,
            reasons,
        }
    }
}

fn read_discovery_metrics(path: &str) -> Result<DiscoveryMetrics, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("تعذر قراءة {path}: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("بطاقة مؤشرات استكشاف غير صالحة في {path}: {e}"))
}

/// CLI entry point:
/// `evolve assess-discovery <baseline.json> <candidate.json>` (exit 1 = rejected).
pub fn run_assess_discovery(baseline_path: &str, candidate_path: &str) -> Result<(), String> {
    let baseline = read_discovery_metrics(baseline_path)?;
    let candidate = read_discovery_metrics(candidate_path)?;
    let decision = assess_discovery(&baseline, &candidate);
    let observation = decision.reasons.join("; ");
    println!(
        "discovery-decision accepted={} reasons={}",
        decision.accepted, observation
    );
    let episode = Episode {
        timestamp_unix: crate::organism::now(),
        cycle: 0,
        kind: "evolution-decision".into(),
        goal: "تقييم جودة نتائج الاستكشاف مقابل خط الأساس".into(),
        observation: observation.clone(),
        reflection: if decision.accepted {
            "قُبلت مؤشرات الاستكشاف لاجتيازها بوابات الجودة دون تحسن وهمي.".into()
        } else {
            "رُفضت مؤشرات الاستكشاف: لا تقدم مقاسًا حقيقيًا أو تراجع في التوثيق/التكرار/التكلفة.".into()
        },
        queries: vec![],
        provenance_note: format!(
            "بوابة جودة اكتشاف على بطاقتي مؤشرات ({baseline_path}, {candidate_path})."
        ),
    };
    if let Err(e) = append_episode(&episode) {
        eprintln!("تحذير: تعذر تسجيل قرار التطور في سجل الحلقات: {e}");
    }
    if decision.accepted {
        Ok(())
    } else {
        Err(format!("رُفضت مؤشرات الاستكشاف: {observation}"))
    }
}

fn read_scorecard(path: &str) -> Result<Scorecard, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("تعذر قراءة {path}: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("بطاقة درجات غير صالحة في {path}: {e}"))
}

/// CLI entry point: `evolve assess <baseline.json> <candidate.json>`.
///
/// Exit behavior is encoded by the returned `Err` on rejection (the binary
/// exits 1), so CI can branch on it directly. The decision is always recorded
/// as an episode when the organism log is writable.
pub fn run_assess(baseline_path: &str, candidate_path: &str) -> Result<(), String> {
    let baseline = read_scorecard(baseline_path)?;
    let candidate = read_scorecard(candidate_path)?;
    let decision = assess(&baseline, &candidate);

    let observation = decision.reasons.join("; ");
    println!(
        "evolution-decision accepted={} reasons={}",
        decision.accepted, observation
    );

    let episode = Episode {
        timestamp_unix: crate::organism::now(),
        cycle: 0,
        kind: "evolution-decision".into(),
        goal: "تقييم تحسين مرشح مقابل خط الأساس".into(),
        observation: observation.clone(),
        reflection: if decision.accepted {
            "قُبل المرشح لاجتيازه كل البوابات دون تراجع مقاس.".into()
        } else {
            "رُفض المرشح بسبب تراجع مقاس أو فشل بوابة؛ لا يُطبَّق أي تغيير.".into()
        },
        queries: vec![],
        provenance_note: format!(
            "بوابة تطور آلية على بطاقتي درجات ({baseline_path}, {candidate_path})؛ لا تعديل كود ولا وصول لأسرار."
        ),
    };
    if let Err(e) = append_episode(&episode) {
        eprintln!("تحذير: تعذر تسجيل قرار التطور في سجل الحلقات: {e}");
    }

    if decision.accepted {
        Ok(())
    } else {
        Err(format!("رُفض المرشح: {observation}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(build_ok: bool, format_ok: bool, passed: u32, failed: u32, score: f64) -> Scorecard {
        Scorecard {
            build_ok,
            format_ok,
            tests_passed: passed,
            tests_failed: failed,
            score,
        }
    }

    #[test]
    fn accepts_candidate_that_matches_or_beats_baseline() {
        let baseline = card(true, true, 40, 0, 0.80);
        let better = card(true, true, 44, 0, 0.88);
        let decision = assess(&baseline, &better);
        assert!(decision.accepted, "{:?}", decision.reasons);
    }

    #[test]
    fn rejects_score_regression() {
        let baseline = card(true, true, 40, 0, 0.80);
        let worse = card(true, true, 40, 0, 0.60);
        let decision = assess(&baseline, &worse);
        assert!(!decision.accepted);
        assert!(decision
            .reasons
            .iter()
            .any(|r| r.contains("score regressed")));
    }

    #[test]
    fn rejects_failed_build_or_format() {
        let baseline = card(true, true, 40, 0, 0.80);
        assert!(!assess(&baseline, &card(false, true, 40, 0, 0.90)).accepted);
        assert!(!assess(&baseline, &card(true, false, 40, 0, 0.90)).accepted);
    }

    #[test]
    fn rejects_more_failures_or_fewer_passes() {
        let baseline = card(true, true, 40, 1, 0.80);
        assert!(!assess(&baseline, &card(true, true, 41, 2, 0.90)).accepted);
        assert!(!assess(&baseline, &card(true, true, 39, 1, 0.90)).accepted);
    }

    #[test]
    fn rejects_non_finite_score() {
        let baseline = card(true, true, 40, 0, 0.80);
        assert!(!assess(&baseline, &card(true, true, 40, 0, f64::NAN)).accepted);
    }

    fn metrics(
        new_claims: u32,
        sourced: u32,
        total: u32,
        unsourced_ratio: f64,
        contradictions: u32,
        duplicate_ratio: f64,
        tokens: u64,
    ) -> DiscoveryMetrics {
        DiscoveryMetrics {
            new_nonduplicate_claims: new_claims,
            sourced_claims: sourced,
            total_claims: total,
            unsourced_ratio,
            hypotheses_challenged: contradictions,
            contradictions_found: contradictions,
            open_questions_closed_with_evidence: 0,
            open_questions_total: 10,
            duplicate_ratio,
            input_tokens: tokens,
            output_tokens: 0,
        }
    }

    #[test]
    fn accepts_genuine_discovery_progress() {
        let baseline = metrics(2, 3, 10, 0.4, 0, 0.1, 5_000);
        let candidate = metrics(6, 9, 20, 0.3, 2, 0.08, 9_000);
        let decision = assess_discovery(&baseline, &candidate);
        assert!(decision.accepted, "{:?}", decision.reasons);
    }

    #[test]
    fn rejects_fake_improvement_more_records_worse_sourcing() {
        // More records, but a higher unsourced share and more duplication:
        // classic fake progress must be rejected.
        let baseline = metrics(2, 8, 10, 0.2, 0, 0.05, 5_000);
        let candidate = metrics(30, 8, 40, 0.8, 0, 0.6, 6_000);
        let decision = assess_discovery(&baseline, &candidate);
        assert!(!decision.accepted);
        assert!(decision
            .reasons
            .iter()
            .any(|r| r.contains("unsourced ratio worsened")));
    }

    #[test]
    fn rejects_stagnant_cycle_with_no_measurable_progress() {
        let baseline = metrics(2, 3, 10, 0.4, 0, 0.1, 5_000);
        let candidate = metrics(2, 3, 10, 0.4, 0, 0.1, 5_500);
        assert!(!assess_discovery(&baseline, &candidate).accepted);
    }

    #[test]
    fn rejects_token_blowout_without_sourced_gain() {
        let baseline = metrics(2, 3, 10, 0.4, 0, 0.1, 5_000);
        let candidate = metrics(3, 3, 12, 0.4, 0, 0.1, 500_000);
        let decision = assess_discovery(&baseline, &candidate);
        assert!(!decision.accepted);
        assert!(decision.reasons.iter().any(|r| r.contains("token use")));
    }
}
