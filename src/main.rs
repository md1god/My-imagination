mod audit;
mod brain;
mod council;
mod discovery;
mod engine;
mod evaluation;
mod evolution;
mod experiment;
mod gateway;
mod global_workspace;
mod identity;
mod memory;
mod organism;
mod scheduler;
mod seed;
mod self_model;
mod semantic_memory;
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
  plan <goal>            Build and persist a routed research plan
  demo                   Run evidence-gate demonstration
  seed [N]               Run legacy online research cycles
  organism status        Show persistent organism state
  organism reflect       Review saved episodes and state
  organism cycle         Run one web research cycle
  organism run [N]       Run 1..5 bounded research/reflection cycles
  evolve assess <base> <candidate>
                         Gate a candidate scorecard against a baseline (exit 1 = rejected)
  evolve assess-discovery <base> <candidate>
                         Gate discovery-quality metrics against a baseline (exit 1 = rejected)
  experiment preregister <id> <metric> <direction> <baseline-free-model> <candidate-free-model> <hypothesis>
                         Register a randomized, read-only model comparison
  experiment analyze <id>
                         Analyze recorded experiment cycles using Fisher's exact test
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
        "organism" => match args.get(2).map(String::as_str).unwrap_or("status") {
            "status" => organism::status(),
            "reflect" => organism::reflect(),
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
            _ => Err(
                "أمر evolve غير معروف. الاستخدام: evolve assess|assess-discovery <baseline.json> <candidate.json>"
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
