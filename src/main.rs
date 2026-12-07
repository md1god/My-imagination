mod brain;
mod council;
mod discovery;
mod engine;
mod identity;
mod memory;
mod seed;

use seed::Seed;
use std::{env, process};

fn print_help() {
    println!(r#"MD1RoBoTs-99 — evidence-first multi-agent research foundation

Usage:
  cargo run -- status       Show identity and operating principles
  cargo run -- topology     Print all 33 councils and 99 logical agents
  cargo run -- demo         Run a local evidence-gate demonstration
  cargo run -- seed [N]     Run N legacy research cycles (requires ANTHROPIC_API_KEY)

Environment:
  ANTHROPIC_API_KEY         Required only for the legacy online research adapter
  CLAUDE_MODEL              Optional model override
  CYCLES                    Optional cycle count for seed mode

The 99 agents are logical roles in this release, not 99 concurrently running models.
"#);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("help");

    let result = match command {
        "status" => engine::print_status(),
        "topology" => {
            engine::print_topology();
            Ok(())
        }
        "demo" => engine::run_demo(),
        "seed" => {
            if let Some(count) = args.get(2) {
                if count.parse::<u64>().is_err() {
                    Err("عدد الدورات يجب أن يكون عددًا صحيحًا موجبًا.".to_string())
                } else {
                    env::set_var("CYCLES", count);
                    run_seed()
                }
            } else {
                run_seed()
            }
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => {
            print_help();
            Err(format!("أمر غير معروف: {other}"))
        }
    };

    if let Err(error) = result {
        eprintln!("خطأ: {error}");
        process::exit(1);
    }
}

fn run_seed() -> Result<(), String> {
    println!("🌱 Genesis Seed — legacy research-cycle runner");
    let mut seed = Seed::new("memory.json");
    let cycles = env::var("CYCLES")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(3);

    for index in 0..cycles {
        println!("\n--- دورة البحث {} ---", index + 1);
        seed.cycle();
    }
    println!("اكتملت الدورات.");
    Ok(())
}
