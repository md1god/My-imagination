use crate::brain::Brain;
use crate::council::{all_agents, Agent, AgentRole};
use crate::organism::{append_episode, now, Episode};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};

const MAX_AGENTS: usize = 99;
const DEFAULT_PARALLELISM: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunRecord {
    pub timestamp_unix: u64,
    pub agent_id: u16,
    pub council: String,
    pub role: String,
    pub goal: String,
    pub status: String, // ok | offline | error | budget_exhausted | cancelled
    pub model: Option<String>,
    pub provider: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub tool_errors: Vec<String>,
    pub output: String,
    pub note: String,
    pub attempts: u8,
    pub cancelled: bool,
    /// Wall-clock time spent on this agent's attempts (including retry
    /// backoff observed by the worker). Zero for queued-cancelled records.
    #[serde(default)]
    pub duration_ms: u64,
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

fn agent_progress(path: &Path, goal: &str) -> Result<(HashSet<u16>, HashSet<u16>), String> {
    if !path.exists() {
        return Ok((HashSet::new(), HashSet::new()));
    }
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut completed = HashSet::new();
    let mut attempted = HashSet::new();
    for (index, line) in BufReader::new(file).lines().enumerate() {
        let line = line.map_err(|error| error.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let record: AgentRunRecord = serde_json::from_str(&line)
            .map_err(|error| format!("invalid agent run record at line {}: {error}", index + 1))?;
        if record.goal == goal {
            attempted.insert(record.agent_id);
            if record.status == "ok" {
                completed.insert(record.agent_id);
            }
        }
    }
    Ok((completed, attempted))
}

fn select_pending_agents(
    agents: Vec<Agent>,
    completed: &HashSet<u16>,
    attempted: &HashSet<u16>,
    batch_size: usize,
) -> Vec<Agent> {
    let mut pending: Vec<Agent> = agents
        .into_iter()
        .filter(|agent| !completed.contains(&agent.id))
        .collect();
    // Give every registered agent one first attempt before spending later
    // batches retrying failures from earlier IDs. This prevents starvation
    // when a provider quota outage affects the first batch repeatedly.
    pending.sort_by_key(|agent| (attempted.contains(&agent.id), agent.id));
    pending.truncate(batch_size);
    pending
}

fn write_record(path: &Path, record: &AgentRunRecord) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(
        serde_json::to_string(record)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    file.write_all(b"\n").map_err(|e| e.to_string())
}

fn base_record(agent: &Agent, goal: &str) -> AgentRunRecord {
    AgentRunRecord {
        timestamp_unix: now(),
        agent_id: agent.id,
        council: agent.council_name.clone(),
        role: role_label(agent.role).to_string(),
        goal: goal.to_string(),
        status: "offline".into(),
        model: None,
        provider: None,
        input_tokens: None,
        output_tokens: None,
        tool_errors: vec![],
        output: String::new(),
        note: "bounded independent context; no autonomous side effects; no self-modification"
            .into(),
        attempts: 1,
        cancelled: false,
        duration_ms: 0,
    }
}

/// (max, mean) of per-agent durations in milliseconds; `(0, 0)` when empty.
fn summarize_durations(records: &[AgentRunRecord]) -> (u64, u64) {
    if records.is_empty() {
        return (0, 0);
    }
    let max = records.iter().map(|r| r.duration_ms).max().unwrap_or(0);
    let total: u64 = records.iter().map(|r| r.duration_ms).sum();
    (max, total / records.len() as u64)
}

fn run_one(brain: Option<&Brain>, agent: &Agent, goal: &str) -> AgentRunRecord {
    let base = base_record(agent, goal);
    let Some(brain) = brain else {
        return AgentRunRecord {
            output: "{\"claim\":\"no_api_key\",\"evidence_needed\":[\"configure provider\"],\"risk\":\"no external evidence\",\"next_action\":\"run offline discovery\"}".into(),
            ..base
        };
    };
    match brain.research_with_search_limit(&prompt_for(agent, goal), 0) {
        Ok(result) => {
            let output = result.answer.chars().take(2000).collect::<String>();
            if worker_output_is_structured(&result.answer) {
                AgentRunRecord {
                    status: "ok".into(),
                    model: Some(result.model),
                    provider: Some(result.provider),
                    input_tokens: result.input_tokens,
                    output_tokens: result.output_tokens,
                    tool_errors: result.tool_errors,
                    output,
                    ..base
                }
            } else {
                AgentRunRecord {
                    status: "error".into(),
                    model: Some(result.model),
                    provider: Some(result.provider),
                    input_tokens: result.input_tokens,
                    output_tokens: result.output_tokens,
                    tool_errors: result.tool_errors,
                    output,
                    note:
                        "worker response did not match the required JSON schema; not checkpointed"
                            .into(),
                    ..base
                }
            }
        }
        Err(error) => AgentRunRecord {
            status: "error".into(),
            output: error.chars().take(500).collect(),
            ..base
        },
    }
}

fn worker_output_is_structured(answer: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(answer.trim()) else {
        return false;
    };
    let Some(object) = value.as_object() else {
        return false;
    };
    let non_empty_string = |key: &str| {
        object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
    };
    let evidence_is_string_list = object
        .get("evidence_needed")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .all(|item| item.as_str().is_some_and(|value| !value.trim().is_empty()))
        });

    non_empty_string("claim")
        && evidence_is_string_list
        && non_empty_string("risk")
        && non_empty_string("next_action")
}

fn daily_quota_error(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    [
        "free-models-per-day",
        "openrouter_free_tier_daily",
        "free tier daily limit",
        "daily quota exhausted",
        "daily token budget",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn retryable_error(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    if daily_quota_error(&lower) {
        return false;
    }
    [
        "timeout",
        "timed out",
        "temporarily unavailable",
        "connection reset",
        "connection refused",
        "rate limit",
        "too many requests",
        "status 429",
        "status 500",
        "status 502",
        "status 503",
        "status 504",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn configured_retries() -> u8 {
    std::env::var("MD1_AGENT_MAX_RETRIES")
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(1)
        .min(2)
}

fn should_retry(error: &str, attempt: u8, max_attempts: u8, cancelled: bool) -> bool {
    attempt < max_attempts && retryable_error(error) && !cancelled
}

fn cancelled_record(agent: &Agent, goal: &str, reason: &str) -> AgentRunRecord {
    AgentRunRecord {
        status: "cancelled".into(),
        note: reason.into(),
        cancelled: true,
        attempts: 0,
        ..base_record(agent, goal)
    }
}

fn cancellation_reason(cancel: &CancellationToken) -> &'static str {
    if cancel.quota_exhausted() {
        "cancelled after provider daily quota exhaustion"
    } else {
        "queue cancelled by timeout or caller"
    }
}

#[derive(Clone)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
    quota_exhausted: Arc<AtomicBool>,
    deadline: Instant,
}

impl CancellationToken {
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            quota_exhausted: Arc::new(AtomicBool::new(false)),
            deadline: Instant::now() + timeout,
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Stop queued work immediately when the provider reports a daily quota
    /// exhaustion; this is not a transient error and must not fan out retries.
    pub fn cancel_for_quota(&self) {
        self.quota_exhausted.store(true, Ordering::SeqCst);
        self.cancel();
    }

    pub fn quota_exhausted(&self) -> bool {
        self.quota_exhausted.load(Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || Instant::now() >= self.deadline
    }
}

fn run_with_retry(
    brain: Option<&Brain>,
    agent: &Agent,
    goal: &str,
    cancel: &CancellationToken,
) -> AgentRunRecord {
    let started = Instant::now();
    let max_attempts = configured_retries().saturating_add(1);
    let mut last = run_one(brain, agent, goal);
    while last.status == "error"
        && should_retry(
            &last.output,
            last.attempts,
            max_attempts,
            cancel.is_cancelled(),
        )
    {
        thread::sleep(Duration::from_millis(100 * u64::from(last.attempts)));
        if cancel.is_cancelled() {
            let mut record = cancelled_record(agent, goal, "cancelled during retry backoff");
            record.duration_ms = started.elapsed().as_millis() as u64;
            return record;
        }
        let mut next = run_one(brain, agent, goal);
        next.attempts = last.attempts.saturating_add(1);
        next.note = format!(
            "retryable provider error; attempt {}/{}",
            next.attempts, max_attempts
        );
        last = next;
    }
    last = classify_quota_failure(last, cancel);
    last.duration_ms = started.elapsed().as_millis() as u64;
    last
}

fn classify_quota_failure(
    mut record: AgentRunRecord,
    cancel: &CancellationToken,
) -> AgentRunRecord {
    if record.status == "error" && daily_quota_error(&record.output) {
        // Do not persist provider error payloads: they can contain unneeded
        // metadata. The fixed note is enough to classify this non-retryable
        // failure and to stop workers before they take more queued work.
        cancel.cancel_for_quota();
        record.status = "budget_exhausted".into();
        record.output = "provider daily quota exhausted".into();
        record.note = "provider daily quota exhausted; request not retried".into();
    }
    record
}

fn configured_parallelism(agent_count: usize) -> usize {
    std::env::var("MD1_MAX_PARALLEL_AGENTS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_PARALLELISM)
        .clamp(1, MAX_AGENTS)
        .min(agent_count.max(1))
}

fn configured_timeout() -> Duration {
    Duration::from_secs(
        std::env::var("MD1_AGENT_TIMEOUT_SECS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(600)
            .clamp(5, 3600),
    )
}

pub fn run_agents(
    goal: &str,
    max_agents: usize,
    model_override: Option<&str>,
) -> Result<Vec<AgentRunRecord>, String> {
    run_agents_with_token(
        goal,
        max_agents,
        model_override,
        CancellationToken::with_timeout(configured_timeout()),
    )
}

/// Runs a bounded queue. Cancellation is cooperative: queued tasks are
/// marked cancelled and workers stop between provider calls; the provider's
/// own timeout bounds an in-flight call. Retries happen only for transient
/// transport/rate-limit/server errors, never for auth, budget, or bad input.
pub fn run_agents_with_token(
    goal: &str,
    max_agents: usize,
    model_override: Option<&str>,
    cancel: CancellationToken,
) -> Result<Vec<AgentRunRecord>, String> {
    let run_started = Instant::now();
    let max_agents = max_agents.clamp(1, MAX_AGENTS);
    let all = all_agents();
    let total_registered_agents = all.len();
    let out_path = Path::new("organism/agent_runs.jsonl");
    let (completed_before, attempted_before) = agent_progress(out_path, goal)?;
    let agents = select_pending_agents(all, &completed_before, &attempted_before, max_agents);
    let scheduled_agents = agents.len();
    let brain = if scheduled_agents > 0 {
        Arc::new(Brain::try_new_with_model_override(model_override)?)
    } else {
        Arc::new(None)
    };
    let queue = Arc::new(Mutex::new(VecDeque::from(agents)));
    let goal = Arc::new(goal.to_string());
    let (sender, receiver) = mpsc::channel();
    let worker_count = if scheduled_agents == 0 {
        0
    } else {
        configured_parallelism(scheduled_agents)
    };
    let mut handles = Vec::with_capacity(worker_count);

    for _ in 0..worker_count {
        let queue = Arc::clone(&queue);
        let goal = Arc::clone(&goal);
        let brain = Arc::clone(&brain);
        let sender = sender.clone();
        let cancel = cancel.clone();
        handles.push(thread::spawn(move || loop {
            let agent = queue.lock().ok().and_then(|mut tasks| tasks.pop_front());
            let Some(agent) = agent else { break };
            let record = if cancel.is_cancelled() {
                cancelled_record(&agent, &goal, cancellation_reason(&cancel))
            } else {
                run_with_retry(brain.as_ref().as_ref(), &agent, &goal, &cancel)
            };
            if sender.send(record).is_err() {
                break;
            }
        }));
    }
    drop(sender);

    let mut records: Vec<AgentRunRecord> = receiver.into_iter().collect();
    for handle in handles {
        handle
            .join()
            .map_err(|_| "agent worker panicked; results were not promoted".to_string())?;
    }
    records.sort_by_key(|record| record.agent_id);

    for record in &records {
        write_record(out_path, record)?;
        let _ = append_episode(&Episode {
            timestamp_unix: record.timestamp_unix,
            cycle: 0,
            kind: "agent-run".into(),
            goal: goal.to_string(),
            observation: format!(
                "agent#{} {} {}: {}",
                record.agent_id, record.role, record.council, record.status
            ),
            reflection: record.output.chars().take(500).collect(),
            queries: vec![],
            provenance_note: format!(
                "independent worker; queue_parallelism={worker_count}; attempts={}; cancellation_cooperative=true",
                record.attempts
            ),
        });
    }
    let elapsed_ms = run_started.elapsed().as_millis() as u64;
    let (max_duration_ms, mean_duration_ms) = summarize_durations(&records);
    let agents_per_minute = if elapsed_ms > 0 {
        records.len() as f64 * 60_000.0 / elapsed_ms as f64
    } else {
        0.0
    };
    let summary = serde_json::json!({
        "timestamp_unix": now(),
        "goal": goal.as_str(),
        "requested_agents": max_agents,
        "scheduled_agents": scheduled_agents,
        "completed_this_run": records.len(),
        "already_completed_for_goal": completed_before.len(),
        "completed_for_goal": completed_before.len() + records.iter().filter(|r| r.status == "ok").count(),
        "remaining_for_goal": total_registered_agents.saturating_sub(
            completed_before.len() + records.iter().filter(|r| r.status == "ok").count()
        ),
        "total_registered_agents": total_registered_agents,
        "parallelism": worker_count,
        "queue_bounded": true,
        "elapsed_ms": elapsed_ms,
        "agents_per_minute": agents_per_minute,
        "max_agent_duration_ms": max_duration_ms,
        "mean_agent_duration_ms": mean_duration_ms,
        "ok": records.iter().filter(|r| r.status == "ok").count(),
        "offline": records.iter().filter(|r| r.status == "offline").count(),
        "errors": records.iter().filter(|r| r.status == "error").count(),
        "budget_exhausted": records.iter().filter(|r| r.status == "budget_exhausted").count(),
        "cancelled": records.iter().filter(|r| r.cancelled).count(),
        "max_retries": configured_retries(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkRow {
    pub parallelism: usize,
    pub agents_requested: usize,
    pub scheduled: usize,
    pub elapsed_ms: u64,
    pub agents_per_minute: f64,
    pub ok: usize,
    pub offline: usize,
    pub errors: usize,
    pub cancelled: usize,
}

fn normalize_levels(levels: &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for level in levels {
        let clamped = (*level).clamp(1, MAX_AGENTS);
        if !out.contains(&clamped) {
            out.push(clamped);
        }
    }
    if out.is_empty() {
        out.push(1);
    }
    out
}

fn agents_per_minute(count: usize, elapsed_ms: u64) -> f64 {
    if elapsed_ms == 0 {
        0.0
    } else {
        count as f64 * 60_000.0 / elapsed_ms as f64
    }
}

/// Measure the bounded worker pool at several parallelism levels.
///
/// Each level uses a distinct goal suffix, so the resumable per-goal queue
/// does not skip agents completed at a previous level. The per-level agent
/// count is capped at 9 to bound free-quota consumption; a manual live run
/// still needs provider credentials and quota. Rows with `ok=0` measure
/// offline/error behavior only and are not provider-throughput evidence.
/// The previous `MD1_MAX_PARALLEL_AGENTS` value is restored afterwards.
pub fn run_benchmark(
    goal: &str,
    agents_per_level: usize,
    levels: &[usize],
) -> Result<Vec<BenchmarkRow>, String> {
    let agents_per_level = agents_per_level.clamp(1, 9);
    let levels = normalize_levels(levels);
    let previous_parallelism = std::env::var("MD1_MAX_PARALLEL_AGENTS").ok();
    let outcome = (|| {
        let mut rows = Vec::new();
        for level in &levels {
            std::env::set_var("MD1_MAX_PARALLEL_AGENTS", level.to_string());
            let bench_goal = format!("{goal} [worker-benchmark parallelism={level}]");
            let started = Instant::now();
            let records = run_agents(&bench_goal, agents_per_level, None)?;
            let elapsed_ms = started.elapsed().as_millis() as u64;
            rows.push(BenchmarkRow {
                parallelism: *level,
                agents_requested: agents_per_level,
                scheduled: records.len(),
                elapsed_ms,
                agents_per_minute: agents_per_minute(records.len(), elapsed_ms),
                ok: records.iter().filter(|r| r.status == "ok").count(),
                offline: records.iter().filter(|r| r.status == "offline").count(),
                errors: records.iter().filter(|r| r.status == "error").count(),
                cancelled: records.iter().filter(|r| r.cancelled).count(),
            });
        }
        Ok::<Vec<BenchmarkRow>, String>(rows)
    })();
    match &previous_parallelism {
        Some(value) => std::env::set_var("MD1_MAX_PARALLEL_AGENTS", value),
        None => std::env::remove_var("MD1_MAX_PARALLEL_AGENTS"),
    }
    let rows = outcome?;
    let report = serde_json::json!({
        "timestamp_unix": now(),
        "goal": goal,
        "agents_per_level": agents_per_level,
        "rows": rows,
        "note": "Worker-pool timing harness. Only rows with ok>0 measure live provider throughput; offline/error rows do not. Timing is not evidence of consciousness or of 99 concurrent minds.",
    });
    fs::create_dir_all("organism").map_err(|e| e.to_string())?;
    fs::write(
        "organism/agent_benchmark.json",
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(rows)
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

    #[test]
    fn worker_output_must_match_the_declared_json_schema() {
        assert!(worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":[],"risk":"low","next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            "A plausible paragraph is not structured evidence."
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":"not-an-array","risk":"low","next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"","evidence_needed":[],"risk":"low","next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":[""],"risk":"low","next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":[42],"risk":"low","next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":[],"risk":null,"next_action":"verify"}"#
        ));
        assert!(!worker_output_is_structured(
            r#"{"claim":"x","evidence_needed":[],"risk":"low","next_action":" "}"#
        ));
    }

    #[test]
    fn daily_quota_errors_are_non_retryable_and_stop_the_shared_queue() {
        let quota = "OpenRouter rate limit exceeded: free-models-per-day";
        assert!(daily_quota_error(quota));
        assert!(!retryable_error(quota));
        assert!(!daily_quota_error("HTTP 429: rate limit per minute"));
        let token = CancellationToken::with_timeout(Duration::from_secs(60));
        token.cancel_for_quota();
        assert!(token.is_cancelled());
        assert!(token.quota_exhausted());
    }

    #[test]
    fn daily_quota_failure_is_sanitized_and_counted_as_budget_exhausted() {
        let agent = all_agents().into_iter().next().unwrap();
        let mut record = base_record(&agent, "quota test");
        record.status = "error".into();
        record.output = "free-models-per-day; sensitive provider metadata".into();
        let token = CancellationToken::with_timeout(Duration::from_secs(60));

        let record = classify_quota_failure(record, &token);

        assert_eq!(record.status, "budget_exhausted");
        assert_eq!(record.output, "provider daily quota exhausted");
        assert_eq!(
            record.note,
            "provider daily quota exhausted; request not retried"
        );
        assert!(!record.output.contains("sensitive"));
        assert!(token.is_cancelled());
        assert!(token.quota_exhausted());
    }

    #[test]
    fn queued_quota_cancellation_is_recorded_without_an_attempt() {
        let agent = all_agents().into_iter().next().unwrap();
        let token = CancellationToken::with_timeout(Duration::from_secs(60));
        token.cancel_for_quota();

        let record = cancelled_record(&agent, "quota test", cancellation_reason(&token));

        assert_eq!(record.status, "cancelled");
        assert_eq!(
            record.note,
            "cancelled after provider daily quota exhaustion"
        );
        assert!(record.cancelled);
        assert_eq!(record.attempts, 0);
    }

    #[test]
    fn ordinary_cancellation_does_not_claim_quota_exhaustion() {
        let token = CancellationToken::with_timeout(Duration::from_secs(60));
        token.cancel();
        assert!(token.is_cancelled());
        assert!(!token.quota_exhausted());
    }

    #[test]
    fn retry_policy_excludes_auth_and_budget_errors() {
        let transient = [
            "HTTP status 429 Too Many Requests",
            "status 500 server error",
            "status 502 bad gateway",
            "request timeout",
            "connection reset by peer",
            "temporarily unavailable",
        ];
        for error in transient {
            assert!(retryable_error(error), "should retry: {error}");
        }
        let permanent = [
            "authentication failed",
            "invalid request body",
            "daily token budget exhausted",
            "rate limit exceeded: free-models-per-day",
            "openrouter_free_tier_daily",
            "permission denied",
        ];
        for error in permanent {
            assert!(!retryable_error(error), "must not retry: {error}");
        }
    }

    #[test]
    fn retry_stops_at_provider_budget_and_cancellation_boundary() {
        assert!(should_retry("429 too many requests", 1, 3, false));
        assert!(!should_retry("429 too many requests", 3, 3, false));
        assert!(!should_retry("429 too many requests", 1, 3, true));
    }

    #[test]
    fn resumable_queue_prioritizes_never_attempted_agents_before_retries() {
        let agents = all_agents();
        let completed: HashSet<u16> = HashSet::new();
        let attempted: HashSet<u16> = (1..=20).collect();
        let pending = select_pending_agents(agents, &completed, &attempted, 20);
        assert_eq!(pending.len(), 20);
        assert_eq!(pending.first().map(|agent| agent.id), Some(21));
        assert_eq!(pending.last().map(|agent| agent.id), Some(40));
    }

    #[test]
    fn resumable_queue_retries_failures_after_every_agent_has_been_attempted() {
        let agents = all_agents();
        let completed: HashSet<u16> = (21..=99).collect();
        let attempted: HashSet<u16> = (1..=99).collect();
        let pending = select_pending_agents(agents, &completed, &attempted, 20);
        assert_eq!(pending.len(), 20);
        assert_eq!(pending.first().map(|agent| agent.id), Some(1));
        assert_eq!(pending.last().map(|agent| agent.id), Some(20));
    }

    #[test]
    fn agent_progress_is_loaded_from_the_persistent_jsonl_ledger() {
        let path = std::env::temp_dir().join(format!(
            "my-imagination-agent-runs-{}-{}.jsonl",
            std::process::id(),
            now()
        ));
        let agents = all_agents();
        let mut success = base_record(&agents[0], "goal-a");
        success.status = "ok".into();
        let mut failed = base_record(&agents[1], "goal-a");
        failed.status = "error".into();
        let mut other_goal = base_record(&agents[2], "goal-b");
        other_goal.status = "ok".into();
        let content = [
            serde_json::to_string(&success).unwrap(),
            serde_json::to_string(&failed).unwrap(),
            serde_json::to_string(&other_goal).unwrap(),
        ]
        .join("\n");
        fs::write(&path, content + "\n").unwrap();
        let (completed, attempted) = agent_progress(&path, "goal-a").unwrap();
        assert!(completed.contains(&agents[0].id));
        assert!(attempted.contains(&agents[0].id));
        assert!(!completed.contains(&agents[1].id));
        assert!(attempted.contains(&agents[1].id));
        assert!(!attempted.contains(&agents[2].id));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn cancellation_token_can_be_triggered() {
        let token = CancellationToken::with_timeout(Duration::from_secs(60));
        assert!(!token.is_cancelled());
        token.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn duration_summary_reports_max_and_mean() {
        let agent = all_agents();
        let mut records: Vec<AgentRunRecord> = agent
            .iter()
            .take(3)
            .map(|a| base_record(a, "goal"))
            .collect();
        records[0].duration_ms = 100;
        records[1].duration_ms = 300;
        records[2].duration_ms = 200;
        assert_eq!(summarize_durations(&records), (300, 200));
        assert_eq!(summarize_durations(&[]), (0, 0));
    }

    #[test]
    fn deadline_cancels_token_without_explicit_cancel() {
        let token = CancellationToken::with_timeout(Duration::from_millis(1));
        thread::sleep(Duration::from_millis(5));
        assert!(token.is_cancelled());
    }

    #[test]
    fn benchmark_levels_are_clamped_and_deduplicated() {
        assert_eq!(normalize_levels(&[0, 4, 4, 200]), vec![1, 4, 99]);
        assert_eq!(normalize_levels(&[]), vec![1]);
        assert_eq!(agents_per_minute(6, 30_000), 12.0);
        assert_eq!(agents_per_minute(6, 0), 0.0);
    }
}
