//! Lightweight, transparent evaluation metrics.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evaluation {
    pub task_id: String,
    pub has_question: bool,
    pub has_claim: bool,
    pub supporting_evidence: usize,
    pub counter_evidence: usize,
    pub independent_sources: usize,
    pub citation_coverage: f32,
    pub verdict: String,
    pub passed_minimum_structure: bool,
}

pub fn evaluate(
    task_id: &str,
    question: &str,
    claim: &str,
    support: usize,
    counter: usize,
    independent: usize,
) -> Evaluation {
    let verdict = if support == 0 && counter == 0 {
        "UNRESOLVED"
    } else if support > 0 && counter > 0 {
        "PARTIALLY"
    } else if support >= 2 && counter == 0 && independent >= 2 {
        "YES"
    } else if counter >= 2 && support == 0 && independent >= 2 {
        "NO"
    } else {
        "UNRESOLVED"
    };
    Evaluation {
        task_id: task_id.into(),
        has_question: !question.trim().is_empty(),
        has_claim: !claim.trim().is_empty(),
        supporting_evidence: support,
        counter_evidence: counter,
        independent_sources: independent,
        citation_coverage: if support + counter == 0 {
            0.0
        } else {
            independent as f32 / (support + counter) as f32
        },
        verdict: verdict.into(),
        passed_minimum_structure: !question.trim().is_empty() && !claim.trim().is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evidence_free_claim_is_unresolved() {
        assert_eq!(evaluate("t", "q", "c", 0, 0, 0).verdict, "UNRESOLVED");
    }
    #[test]
    fn independent_evidence_is_required_for_yes() {
        assert_eq!(evaluate("t", "q", "c", 2, 0, 1).verdict, "UNRESOLVED");
        assert_eq!(evaluate("t", "q", "c", 2, 0, 2).verdict, "YES");
    }
    #[test]
    fn conflicting_evidence_is_partial() {
        assert_eq!(evaluate("t", "q", "c", 1, 1, 2).verdict, "PARTIALLY");
    }
}
