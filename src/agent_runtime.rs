use crate::brain::Brain;
use crate::council::{all_agents, Agent, AgentRole};
use crate::organism::{append_episode, now, Episode};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunRecord {
    pub timestamp_unix: u64,
    pub agent_id: u16,
    pub council: String,
    pub role: String,
    pub goal: String,
    pub status: String, // ok | offline | error | budget_exhausted
    pub model: Option<String>,
    pub provider: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub tool_errors: Vec<String>,
    pub output: String,
    pub note: String,
}

fn role_label(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Explorer => "Explorer",
        AgentRole::Analyst => "Analyst",
        AgentRole::Verifier => "Verifier",
    }
}

fn prompt_for(agent: &Agent, goal: &str) -> String {
    format!(
        "You are agent #{} ({} / {}). Goal: {}. Return STRICT JSON with keys: claim, evidence_needed (array), risk, next_action. Be conservative. No claims of consciousness or subjective experience. Do not invent sources.",
        agent.id, role_label(agent.role), agent.council_name, goal
    )
}

fn write_record(path: &Path, record: &AgentRunRecord) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let line = serde_json::to_string(record).map_err(|e| e.to_string())?;
    f.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    f.write_all(b"\n").map_err(|e| e.to_string())
}

fn run_one(brain: &Option<Brain>, agent: &Agent, goal: &str) -> AgentRunRecord {
    let base = AgentRunRecord {
        timestamp_unix: now(),
        agent_id: agent.id,
        council: agent.council_name.clone(),
        role: role_label(agent.role).to_string(),
        goal: goal.to_string(),
        status: "offline".to_string(),
        model: None,
        provider: None,
        input_tokens: None,
        output_tokens: None,
        tool_errors: vec![],
        output: String::new(),
        note: "bounded single-agent call; no autonomous side effects; no self-modification"
            .to_string(),
    };
    let Some(brain) = brain else {
        return AgentRunRecord {
            output: "{\"claim\":\"no_api_key\",\"evidence_needed\":[\"configure provider\"],\"risk\":\"no external evidence\",\"next_action\":\"run offline discovery\"}".to_string(),
            ..base
        };
    };
    match brain.research_with_search_limit(&prompt_for(agent, goal), 0) {
        Ok(r) => AgentRunRecord {
            status: "ok".into(),
            model: Some(r.model),
            provider: Some(r.provider),
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            tool_errors: r.tool_errors,
            output: r.answer.chars().take(2000).collect(),
            ..base
        },
        Err(e) => AgentRunRecord {
            status: "error".into(),
            output: e.chars().take(500).collect(),
            ..base
        },
    }
}

/// Runs real per-agent model calls in bounded waves.
/// `max_agents` is clamped to 99. Each agent gets its own call (independent context).
/// No self-modification, no code writes, no weight updates.
pub fn run_agents(
    goal: &str,
    max_agents: usize,
    model_override: Option<&str>,
) -> Result<Vec<AgentRunRecord>, String> {
    let max_agents = max_agents.clamp(1, 99);
    let mut agents = all_agents();
    agents.truncate(max_agents);
    let brain = Brain::try_new_with_model_override(model_override)?;
    let out_path = Path::new("organism/agent_runs.jsonl");
    let mut records = Vec::new();
    for agent in &agents {
        let rec = run_one(&brain, agent, goal);
        write_record(out_path, &rec)?;
        let _ = append_episode(&Episode {
            timestamp_unix: rec.timestamp_unix,
            cycle: 0,
            kind: "agent-run".into(),
            goal: goal.to_string(),
            observation: format!(
                "agent#{} {} {}: {}",
                rec.agent_id, rec.role, rec.council, rec.status
            ),
            reflection: rec.output.chars().take(500).collect(),
            queries: vec![],
            provenance_note:
                "real per-agent call with isolated prompt; bounded by max_agents; no side effects"
                    .into(),
        });
        records.push(rec);
    }
    let summary = serde_json::json!({
        "timestamp_unix": now(),
        "goal": goal,
        "requested_agents": max_agents,
        "completed_agents": records.len(),
        "ok": records.iter().filter(|r| r.status=="ok").count(),
        "offline": records.iter().filter(|r| r.status=="offline").count(),
        "errors": records.iter().filter(|r| r.status=="error").count(),
        "budget_exhausted": records.iter().filter(|r| r.status=="budget_exhausted").count(),
        "models": records.iter().filter_map(|r| r.model.clone()).collect::<std::collections::BTreeSet<_>>(),
        "note": "Functional run log only. Not evidence of consciousness/subjective experience. No code/weights were modified."
    });
    fs::create_dir_all("organism").map_err(|e| e.to_string())?;
    fs::write(
        "organism/agent_runs_summary.json",
        serde_json::to_vec_pretty(&summary).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_contains_role_and_no_consciousness_claim() {
        let a = all_agents().remove(0);
        let p = prompt_for(&a, "test goal");
        assert!(p.contains("Explorer"));
        assert!(p.contains("No claims of consciousness"));
    }
}
