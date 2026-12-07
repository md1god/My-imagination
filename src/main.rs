mod audit;
mod brain;
mod council;
mod discovery;
mod engine;
mod evaluation;
mod evolution;
mod gateway;
mod identity;
mod memory;
mod organism;
mod scheduler;
mod seed;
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
  help                   Show this help

Examples:
  cargo run -- plan "ابحث عن تفسير قابل للاختبار"
  cargo run -- organism status
  cargo run -- organism run 3

Environment (free-first model gateway; empty values are treated as unset):
  MD1_PROVIDER           opencode-cli (default when configured) | openrouter | offline
  OPENCODE_API_KEY       Existing OpenCode secret (catalogue and CLI authentication)
  OPENROUTER_API_KEY     Optional existing OpenRouter secret; :free models only
  MD1_MODEL              Optional exact free OpenCode model override; default auto-free
  MD1_MAX_TOKENS         Output-token cap, clamped 128..8192 (default 4096)
  MD1_TIMEOUT_SECS       OpenCode request timeout in seconds, clamped 15..300 (default 150)
  MD1_MAX_RETRIES        Extra attempts on transient errors, clamped 0..2 (default 0)
  MD1_MAX_CALLS_PER_CYCLE Cloud calls per cycle, clamped 1..2 (default 1)
  MD1_MAX_SEARCHES_PER_CYCLE Search/fetch page cap, clamped 0..5 (default 3)
  MD1_DAILY_TOKEN_BUDGET Daily token budget; 0 disables cloud calls (default 12000)
The OpenCode CLI receives only the existing OPENCODE_API_KEY from the
automation runner and runs with websearch/webfetch permissions only.
Paid models are excluded. OpenRouter is an optional fallback restricted to
:free IDs with zero input/output pricing. Without a configured provider,
the cycle runs offline and does not make a cloud call.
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
