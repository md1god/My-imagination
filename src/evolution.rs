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
}
