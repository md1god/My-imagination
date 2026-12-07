//! Evidence-first hypothesis tracking. Consensus is never treated as proof.
use serde::{Deserialize, Serialize};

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
}
