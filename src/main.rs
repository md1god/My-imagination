mod agent_runtime;
mod audit;
mod brain;
mod calibration;
mod candidate_sandbox;
mod council;
mod discovery;
mod engine;
mod evaluation;
mod evolution;
mod experiment;
mod functional_benchmark;
mod gateway;
mod global_workspace;
mod identity;
mod memory;
mod organism;
mod prediction;
mod safe_agent;
mod scheduler;
mod seed;
mod self_model;
mod semantic_memory;
mod semantic_verifier;
mod skill_registry;
mod source;
mod task;
mod tools;

use seed::Seed;
use std::{env, process};

fn help() {
    println!(
        r#"MD1RoBoTs-99 | Evidence-first discovery framework
Commands:
  status                 Show system identity and principles
  topology               List 33 councils and 99 logical agents
  agents run [n] [goal]  Run N real per-agent calls (1-99, bounded; offline when no provider)
  agents bench [n] [goal] Measure worker pool at parallelism 1 and 4 (n<=9 per level)
  plan <goal>            Build and persist a routed research plan
  demo                   Run evidence-gate demonstration
  seed [N]               Run legacy online research cycles
  organism status        Show persistent organism state
  organism reflect       Review saved episodes and state
  organism report        Generate evidence-linked report from semantic memory
  organism corrections   Export contradiction-linked correction pairs with provenance
  organism learn        Fit calibration weights on the prediction ledger (checkpoint only)
  organism health        Report load/health status of persisted components
  organism bench         Measure functional indicators (broadcast, ablation, recall, calibration)
  organism cycle         Run one web research cycle
  organism run [N]       Run 1..5 bounded research/reflection cycles
  evolve assess <base> <candidate>
                         Gate a candidate scorecard against a baseline (exit 1 = rejected)
  evolve assess-discovery <base> <candidate>
                         Gate discovery-quality metrics against a baseline (exit 1 = rejected)
  evolve candidate-check <candidate-dir> <artifact-dir>
                         Run isolated offline checks and rollback the candidate on failure
  evolve candidate-generate <goal> <output-dir>
  evolve skill-propose <name> <summary...> Record an unapplied skill proposal (human approval required)
  evolve skill-list        List recorded skill proposals
                         Generate an untrusted proposal outside the checkout (never applies it)
  safe-agent run [goal]  Run a bounded in-memory agent (allowlisted pure tools; no external effects)
  experiment preregister <id> <metric> <direction> <baseline-free-model> <candidate-free-model> <hypothesis>
                         Register a randomized, read-only model comparison
  experiment analyze <id>
                         Analyze recorded experiment cycles using Fisher's exact test
  experiment analyze-family <id1,id2,...>
                         Analyze a family with Bonferroni-corrected alpha
  help                   Show this help

Examples:
  cargo run -- plan "ابحث عن تفسير قابل للاختبار"
  cargo run -- organism status
  cargo run -- organism run 3

Environment (free-first model gateway; empty values are treated as unset):
  MD1_PROVIDER           opencode-cli (default when configured) | openrouter | offline
  OPENCODE_API_KEY       Existing OpenCode credential (optional when OpenRouter is set)
  OPENROUTER_API_KEY     Existing OpenRouter credential; :free models only
  MD1_MODEL              Optional full provider/model ID for an exact free model; default auto-free
  MD1_MAX_TOKENS         Output-token cap, clamped 128..8192 (default 4096)
  MD1_TIMEOUT_SECS       OpenCode request timeout in seconds, clamped 15..300 (default 150)
  MD1_MAX_RETRIES        Extra attempts on transient errors, clamped 0..2 (default 0)
  MD1_MAX_CALLS_PER_CYCLE Cloud calls per cycle, clamped 1..2 (default 1)
  MD1_MAX_SEARCHES_PER_CYCLE Search/fetch page cap, clamped 0..5 (default 3)
  MD1_DAILY_TOKEN_BUDGET Daily token budget; 0 disables cloud calls (default 12000)
  MD1_MAX_PARALLEL_AGENTS Parallel worker count for agents run, clamped 1..99 (default 8)
  MD1_AGENT_TIMEOUT_SECS Total cooperative queue timeout, clamped 5..3600 (default 600)
  MD1_AGENT_MAX_RETRIES Transient worker retries, clamped 0..2 (default 1)
  MD1_SEMANTIC_VERIFICATION 0/false/off/no disables verifier judgments (default enabled)
  MD1_VERIFIER_MODEL     Optional distinct free model ID for semantic judgments; unset reuses the cycle model (not independent)
The OpenCode CLI receives only the existing OpenCode/OpenRouter credentials
from the automation runner and runs with websearch/webfetch permissions only.
It prefers OpenRouter :free IDs with zero input/output pricing, then eligible
OpenCode -free models. No direct text-only fallback is used for research cycles.
Without a configured provider, the cycle runs offline and makes no cloud call.
"#
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("help");
    let result = match cmd {
        "status" => engine::print_status(),
        "topology" => {
            engine::print_topology();
            Ok(())
        }
        "demo" => engine::run_demo(),
        "plan" => {
            let goal = args.iter().skip(2).cloned().collect::<Vec<_>>().join(" ");
            if goal.trim().is_empty() {
                Err("اكتب الهدف بعد plan.".into())
            } else {
                engine::create_plan(&goal)
            }
        }
        "seed" => {
            if let Some(n) = args.get(2) {
                if n.parse::<u64>().is_err() {
                    Err("عدد الدورات غير صالح.".into())
                } else {
                    env::set_var("CYCLES", n);
                    run_seed()
                }
            } else {
                run_seed()
            }
        }
        "safe-agent" => match args.get(2).map(String::as_str).unwrap_or("run") {
            "run" => {
                let goal = args.iter().skip(3).cloned().collect::<Vec<_>>().join(" ");
                let goal = if goal.trim().is_empty() {
                    "demonstrate bounded safe self-steps".to_string()
                } else {
                    goal
                };
                safe_agent::run_demo(&goal)
            }
            _ => Err("safe-agent supports: run [goal]".into()),
        },
        "organism" => match args.get(2).map(String::as_str).unwrap_or("status") {
            "status" => organism::status(),
            "reflect" => organism::reflect(),
            "report" => organism::report(),
            "corrections" => organism::corrections(),
            "learn" => calibration::learn(),
            "health" => organism::health(),
            "bench" => functional_benchmark::run().map(|bench| {
                println!(
                    "Functional benchmark: broadcast_reach={} selected={} salience={:.3} compete_ms={} ablation_changed={} recall_hit={:?} neg_recall_hit={:?} empty_goal={}@{:.3} prediction_samples={} brier={:?} skill={:?}",
                    bench.broadcast_reach_councils,
                    bench.selected_kind,
                    bench.selected_salience,
                    bench.compete_elapsed_ms,
                    bench.ablation_changed_selection,
                    bench.memory_recall_hit,
                    bench.negative_control_recall_hit,
                    bench.negative_control_empty_goal_kind,
                    bench.negative_control_empty_goal_salience,
                    bench.prediction_samples,
                    bench.brier,
                    bench.prediction_skill
                );
                let count = |verdict: &str| bench.indicators.iter().filter(|indicator| indicator.verdict == verdict).count();
                println!(
                    "indicators: pass={} fail={} undefined={} (each with its theory and declared expectation in the JSON)",
                    count("pass"),
                    count("fail"),
                    count("undefined")
                );
                for indicator in bench.indicators.iter().filter(|indicator| indicator.verdict == "fail") {
                    println!("indicator FAILED: {} [{}] observed={}", indicator.name, indicator.theory, indicator.observed);
                }
                println!("log: organism/functional_benchmark.json (functional indicators only; not evidence of consciousness)");
            }),
            "cycle" => organism::cycle(),
            "run" => {
                let n = args
                    .get(3)
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(1);
                organism::run(n)
            }
            other => Err(format!("أمر organism غير معروف: {other}")),
        },
        "agents" => match args.get(2).map(String::as_str) {
            Some("run") => {
                let n = args
                    .get(3)
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(3)
                    .clamp(1, 99);
                let goal = args.iter().skip(4).cloned().collect::<Vec<_>>().join(" ");
                let goal = if goal.trim().is_empty() {
                    "inspect current state and propose one falsifiable next check".to_string()
                } else {
                    goal
                };
                match agent_runtime::run_agents(&goal, n, None) {
                    Ok(runs) => {
                        for r in &runs {
                            println!(
                                "agent#{:>2} {:<8} {:<24} {}",
                                r.agent_id, r.role, r.council, r.status
                            );
                        }
                        println!(
                            "runs={} ok={} offline={} errors={} budget_exhausted={}",
                            runs.len(),
                            runs.iter().filter(|r| r.status == "ok").count(),
                            runs.iter().filter(|r| r.status == "offline").count(),
                            runs.iter().filter(|r| r.status == "error").count(),
                            runs.iter()
                                .filter(|r| r.status == "budget_exhausted")
                                .count()
                        );
                        println!(
                            "log: organism/agent_runs.jsonl (functional indicators only; no consciousness claim)"
                        );
                        Ok(())
                    }
                    Err(error) => Err(format!("agents run failed: {error}")),
                }
            }
            Some("bench") => {
                let n = args
                    .get(3)
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(3)
                    .clamp(1, 9);
                let goal = args.iter().skip(4).cloned().collect::<Vec<_>>().join(" ");
                let goal = if goal.trim().is_empty() {
                    "inspect current state and propose one falsifiable next check".to_string()
                } else {
                    goal
                };
                match agent_runtime::run_benchmark(&goal, n, &[1, 4]) {
                    Ok(rows) => {
                        for row in &rows {
                            println!(
                                "parallelism={} scheduled={} ok={} offline={} errors={} cancelled={} elapsed_ms={} agents_per_minute={:.2}",
                                row.parallelism,
                                row.scheduled,
                                row.ok,
                                row.offline,
                                row.errors,
                                row.cancelled,
                                row.elapsed_ms,
                                row.agents_per_minute
                            );
                        }
                        println!("log: organism/agent_benchmark.json (only ok>0 rows measure live provider throughput)");
                        Ok(())
                    }
                    Err(error) => Err(format!("agents bench failed: {error}")),
                }
            }
            _ => Err("usage: agents run [n<=99] [goal] | agents bench [n<=9] [goal]".into()),
        },
        "experiment" => match args.get(2).map(String::as_str) {
            Some("preregister") => {
                let values = args.get(3..8).unwrap_or_default();
                let hypothesis = args.iter().skip(8).cloned().collect::<Vec<_>>().join(" ");
                if values.len() != 5 || hypothesis.trim().is_empty() {
                    Err("الاستخدام: experiment preregister <id> <metric> <higher|lower> <baseline-free-model> <candidate-free-model> <hypothesis>".into())
                } else {
                    match (
                        experiment::ExperimentMetric::parse(&values[1]),
                        experiment::ExpectedDirection::parse(&values[2]),
                    ) {
                        (Ok(metric), Ok(direction)) => experiment::preregister(
                            &values[0],
                            &hypothesis,
                            metric,
                            direction,
                            &values[3],
                            &values[4],
                        )
                        .and_then(|spec| {
                            println!("{}", serde_json::to_string_pretty(&spec).map_err(|e| e.to_string())?);
                            Ok(())
                        }),
                        (Err(error), _) | (_, Err(error)) => Err(error),
                    }
                }
            }
            Some("analyze") => match args.get(3) {
                Some(id) => experiment::analyze(id).map(|result| experiment::print_result(&result)),
                None => Err("الاستخدام: experiment analyze <id>".into()),
            },
            Some("analyze-family") => match args.get(3) {
                Some(list) => {
                    let ids: Vec<&str> = list
                        .split(',')
                        .map(|part| part.trim())
                        .filter(|part| !part.is_empty())
                        .collect();
                    experiment::analyze_family(&ids).map(|results| {
                        for result in &results {
                            experiment::print_result(result);
                        }
                    })
                }
                None => Err("usage: experiment analyze-family <id1,id2,...>".into()),
            },
            _ => Err("أمر experiment غير معروف. الاستخدام: experiment preregister|analyze ...".into()),
        },
        "evolve" => match args.get(2).map(String::as_str) {
            Some("assess") => {
                let baseline = args.get(3);
                let candidate = args.get(4);
                match (baseline, candidate) {
                    (Some(b), Some(c)) => evolution::run_assess(b, c),
                    _ => Err("الاستخدام: evolve assess <baseline.json> <candidate.json>".into()),
                }
            }
            Some("assess-discovery") => {
                let baseline = args.get(3);
                let candidate = args.get(4);
                match (baseline, candidate) {
                    (Some(b), Some(c)) => evolution::run_assess_discovery(b, c),
                    _ => Err(
                        "الاستخدام: evolve assess-discovery <baseline.json> <candidate.json>"
                            .into(),
                    ),
                }
            }
            Some("candidate-check") => {
                match (args.get(3), args.get(4)) {
                    (Some(candidate), Some(artifacts)) => candidate_sandbox::evaluate(
                        std::path::Path::new(candidate),
                        std::path::Path::new(artifacts),
                    )
                    .and_then(|report| {
                        println!(
                            "candidate-check format_ok={} tests_ok={} rollback={} promoted={}",
                            report.format_ok, report.tests_ok, report.rollback_performed, report.promoted
                        );
                        if report.failure.is_some() {
                            Err(report.failure.unwrap_or_else(|| "candidate rejected".into()))
                        } else {
                            Ok(())
                        }
                    }),
                    _ => Err("usage: evolve candidate-check <candidate-dir> <artifact-dir>".into()),
                }
            }
            Some("candidate-generate") => {
                let goal = args.get(3);
                let output = args.get(4);
                match (goal, output) {
                    (Some(goal), Some(output)) => candidate_sandbox::generate_candidate(
                        goal,
                        std::path::Path::new(output),
                        None,
                    )
                    .map(|proposal| {
                        println!(
                            "candidate-generated patch_extracted={} applied={} output={}",
                            proposal.patch_extracted,
                            proposal.applied,
                            output
                        );
                    }),
                    _ => Err("usage: evolve candidate-generate <goal> <output-dir>".into()),
                }
            }
            Some("skill-propose") => {
                let name = args.get(3);
                let summary = args.iter().skip(4).cloned().collect::<Vec<_>>().join(" ");
                match name {
                    Some(name) if !summary.trim().is_empty() => {
                        skill_registry::propose(name, &summary).map(|proposal| {
                            println!(
                                "skill-proposal id={} version={} status={} applied={} log={}",
                                proposal.id,
                                proposal.version,
                                proposal.status,
                                proposal.applied,
                                skill_registry::DEFAULT_PATH
                            );
                        })
                    }
                    _ => Err("usage: evolve skill-propose <name> <summary>".into()),
                }
            }
            Some("skill-list") => skill_registry::list().map(|proposals| {
                if proposals.is_empty() {
                    println!("skill-proposals: none");
                }
                for proposal in &proposals {
                    println!(
                        "{} v{} [{} applied={}] {}",
                        proposal.id,
                        proposal.version,
                        proposal.status,
                        proposal.applied,
                        proposal.summary
                    );
                }
            }),
            _ => Err(
                "أمر evolve غير معروف. الاستخدام: evolve assess|assess-discovery|candidate-check|candidate-generate|skill-propose|skill-list ..."
                    .into(),
            ),
        },
        "help" | "--help" | "-h" => {
            help();
            Ok(())
        }
        other => {
            help();
            Err(format!("أمر غير معروف: {other}"))
        }
    };
    if let Err(e) = result {
        eprintln!("خطأ: {e}");
        process::exit(1);
    }
}

fn run_seed() -> Result<(), String> {
    let mut seed = Seed::new("memory.json");
    let cycles = env::var("CYCLES")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(3);
    for i in 0..cycles {
        println!("--- دورة البحث {} ---", i + 1);
        seed.cycle();
    }
    Ok(())
}
