//! Deterministic council routing; logical agents are scheduled without spawning 99 LLMs.
use crate::council::{all_agents, Agent, AgentRole};
pub fn route(goal: &str, limit: usize) -> Vec<Agent> {
    let lower = goal.to_lowercase();
    let mut agents = all_agents();
    agents.sort_by_key(|a| {
        let score = match a.role {
            AgentRole::Explorer => {
                if lower.contains("ابحث") || lower.contains("اكتشف") || lower.contains("research")
                {
                    0
                } else {
                    2
                }
            }
            AgentRole::Analyst => {
                if lower.contains("حلل") || lower.contains("قارن") || lower.contains("analy")
                {
                    0
                } else {
                    1
                }
            }
            AgentRole::Verifier => {
                if lower.contains("تحقق") || lower.contains("دليل") || lower.contains("verify")
                {
                    0
                } else {
                    1
                }
            }
        };
        (score, a.council_id, a.id)
    });
    agents.truncate(limit.min(99));
    agents
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_limit() {
        assert_eq!(route("ابحث وتحقق", 5).len(), 5);
    }
    #[test]
    fn never_exceeds_registry() {
        assert_eq!(route("goal", 1000).len(), 99);
    }
    #[test]
    fn returns_unique_ids() {
        let a = route("حلل", 99);
        let mut ids = a.iter().map(|x| x.id).collect::<Vec<_>>();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 99);
    }
}
