//! Preregistered-style functional indicator benchmark (offline, read-only).
//!
//! Aggregates already-implemented operational components into one report:
//! Global Workspace broadcast reach/latency, a memory-input ablation of the
//! deterministic competition, lexical memory recall of an open question,
//! and Brier-scored forecast calibration from the prediction ledger.
//!
//! These are functional indicators only. They are not evidence of
//! consciousness, subjective experience, recurrent neural processing, or
//! claim truth, and broadcast targets are logical routing labels rather
//! than independent model workers.

use crate::global_workspace;
use crate::organism::{now, OrganismState};
use crate::prediction::{self, PredictionSummary};
use crate::semantic_memory::{normalize_text, SemanticMemory};
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::Instant;

const KNOWLEDGE_PATH: &str = "organism/knowledge.jsonl";
const KNOWLEDGE_BAK_PATH: &str = "organism/knowledge.jsonl.bak";
const PREDICTIONS_PATH: &str = "organism/predictions.jsonl";
const BENCHMARK_PATH: &str = "organism/functional_benchmark.json";

/// One preregistered-style indicator: the theory it is inspired by, the
/// expectation declared before measurement, what was observed, and an
/// explicit verdict. `undefined` means the data needed to judge is absent;
/// it is never silently reported as a pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Indicator {
    pub theory: String,
    pub name: String,
    pub expected: String,
    pub observed: String,
    pub verdict: String,
}

fn verdict(ok: Option<bool>) -> &'static str {
    match ok {
        Some(true) => "pass",
        Some(false) => "fail",
        None => "undefined",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionalBenchmark {
    pub generated_at_unix: u64,
    pub goal: String,
    pub broadcast_reach_councils: usize,
    pub broadcast_targets: Vec<u8>,
    pub selected_kind: String,
    pub selected_salience: f64,
    pub compete_elapsed_ms: u64,
    pub ablation_selected_kind_without_memory: String,
    pub ablation_changed_selection: bool,
    pub memory_recall_hit: Option<bool>,
    /// Negative control: a disjoint-token probe that exists in no record
    /// must miss recall. `Some(false)` is the expected, healthy result.
    pub negative_control_recall_hit: Option<bool>,
    /// Negative control: selection produced by competing with an empty
    /// goal. Documents goal-free behavior of the deterministic competition.
    pub negative_control_empty_goal_kind: String,
    pub negative_control_empty_goal_salience: f64,
    pub prediction_samples: usize,
    pub brier: Option<f64>,
    pub prediction_skill: Option<f64>,
    pub holdout_test_samples: usize,
    pub holdout_test_brier: Option<f64>,
    pub holdout_test_skill: Option<f64>,
    /// Declared expectations with observed values and explicit verdicts.
    #[serde(default)]
    pub indicators: Vec<Indicator>,
    pub limits: Vec<String>,
}

fn kind_label(kind: global_workspace::CandidateKind) -> String {
    kind.label_ar().to_string()
}

/// Measure the indicators against the supplied memory and prediction
/// summary. Pure with respect to the supplied inputs (apart from timing):
/// it never writes to memory, state, or the prediction ledger.
pub fn measure(
    memory: &SemanticMemory,
    goal: &str,
    predictions: Option<&PredictionSummary>,
    holdout: Option<&prediction::TemporalHoldout>,
    now_unix: u64,
) -> FunctionalBenchmark {
    let started = Instant::now();
    let decision = global_workspace::compete(1, goal, memory, now_unix);
    let compete_elapsed_ms = started.elapsed().as_millis() as u64;

    // Memory ablation: same deterministic competition with empty memory.
    let empty_path = std::env::temp_dir().join(format!(
        "md1-functional-bench-empty-{}.jsonl",
        std::process::id()
    ));
    let empty_memory = SemanticMemory::load(&empty_path).unwrap_or_else(|_| {
        SemanticMemory::load(std::env::temp_dir().join("md1-functional-bench-empty.jsonl"))
            .expect("empty benchmark memory must load")
    });
    let ablated = global_workspace::compete(1, goal, &empty_memory, now_unix);
    let _ = fs::remove_file(&empty_path);

    // Negative controls: (1) a disjoint-token probe must not recall any
    // record; (2) an empty goal still yields a deterministic selection,
    // bounding what the competition does without goal input.
    let negative_probe = format!("zxqv{} nonexistenttokenzz", std::process::id());
    let negative_control_recall_hit = Some(!memory.relevant(&negative_probe, 3).is_empty());
    let empty_goal = global_workspace::compete(1, "", memory, now_unix);

    // Memory integration probe: can lexical retrieval recover the record
    // that owns the first open question, using that question as the query?
    let memory_recall_hit = memory.open_questions().first().map(|probe| {
        let probe_key = normalize_text(probe);
        memory.relevant(probe, 3).iter().any(|record| {
            normalize_text(&record.claim) == probe_key
                || record
                    .open_questions
                    .iter()
                    .any(|question| normalize_text(question) == probe_key)
        })
    });

    // Preregistered-style indicator table: each expectation is fixed here,
    // before the observed value is attached, and a missing denominator yields
    // `undefined` instead of a default pass.
    let repeat = global_workspace::compete(1, goal, memory, now_unix);
    let skill_needs = 8usize;
    let holdout_needs = 4usize;
    let mut indicators = Vec::new();
    let mut push =
        |theory: &str, name: &str, expected: &str, observed: String, ok: Option<bool>| {
            indicators.push(Indicator {
                theory: theory.into(),
                name: name.into(),
                expected: expected.into(),
                observed,
                verdict: verdict(ok).into(),
            });
        };
    push(
        "global_workspace",
        "broadcast_reach",
        "at least one council receives the selected focus",
        format!("{} councils", decision.broadcast_to_councils.len()),
        Some(!decision.broadcast_to_councils.is_empty()),
    );
    push(
        "control",
        "determinism_repeat",
        "identical inputs select the same candidate kind",
        format!(
            "{} vs {}",
            kind_label(decision.selected.kind),
            kind_label(repeat.selected.kind)
        ),
        Some(decision.selected.kind == repeat.selected.kind),
    );
    push(
        "memory_integration",
        "open_question_recall",
        "the record owning an open question is retrievable by that question",
        format!("{memory_recall_hit:?}"),
        memory_recall_hit,
    );
    push(
        "control",
        "disjoint_probe_miss",
        "a disjoint-token probe recalls nothing (a hit would be a false positive)",
        format!("{negative_control_recall_hit:?}"),
        negative_control_recall_hit.map(|hit| !hit),
    );
    push(
        "metacognition",
        "forecast_skill",
        "Brier skill above the constant baseline with enough samples",
        match predictions {
            Some(summary) => format!(
                "skill={:?} samples={} (needs {skill_needs})",
                summary.skill, summary.samples
            ),
            None => "no predictions".into(),
        },
        predictions.and_then(|summary| {
            if summary.samples >= skill_needs {
                Some(summary.skill > 0.0)
            } else {
                None
            }
        }),
    );
    push(
        "metacognition",
        "holdout_skill",
        "held-out Brier skill above the constant baseline with enough samples",
        match holdout {
            Some(test) => format!(
                "skill={:?} test_samples={} (needs {holdout_needs})",
                test.test_skill, test.test_samples
            ),
            None => "no holdout".into(),
        },
        holdout.and_then(|test| {
            if test.test_samples >= holdout_needs {
                Some(test.test_skill > 0.0)
            } else {
                None
            }
        }),
    );

    FunctionalBenchmark {
        generated_at_unix: now_unix,
        goal: goal.to_string(),
        broadcast_reach_councils: decision.broadcast_to_councils.len(),
        broadcast_targets: decision.broadcast_to_councils.clone(),
        selected_kind: kind_label(decision.selected.kind),
        selected_salience: decision.selected.salience,
        compete_elapsed_ms,
        ablation_selected_kind_without_memory: kind_label(ablated.selected.kind),
        ablation_changed_selection: ablated.selected.kind != decision.selected.kind,
        memory_recall_hit,
        negative_control_recall_hit,
        negative_control_empty_goal_kind: kind_label(empty_goal.selected.kind),
        negative_control_empty_goal_salience: empty_goal.selected.salience,
        prediction_samples: predictions.map(|summary| summary.samples).unwrap_or(0),
        brier: predictions.map(|summary| summary.brier),
        prediction_skill: predictions.map(|summary| summary.skill),
        holdout_test_samples: holdout.map(|holdout| holdout.test_samples).unwrap_or(0),
        holdout_test_brier: holdout.map(|holdout| holdout.test_brier),
        holdout_test_skill: holdout.map(|holdout| holdout.test_skill),
        indicators,
        limits: vec![
            "Functional indicators only; not evidence of consciousness or subjective experience."
                .into(),
            "Broadcast targets are logical council routing labels, not independent LLM workers."
                .into(),
            "The ablation removes memory input to the deterministic competition only; it is not a neural or recurrence ablation."
                .into(),
            "Calibration is scored against accepted-quotation outcomes, not claim truth."
                .into(),
            "Negative controls (disjoint-token recall probe, empty-goal competition) bound the indicators; they do not test any theory of consciousness."
                .into(),
        ],
    }
}

/// Load persisted organism state/memory/predictions, measure, write
/// `organism/functional_benchmark.json`, and return the report.
pub fn run() -> Result<FunctionalBenchmark, String> {
    let state = OrganismState::load()?;
    let goal = state
        .goals
        .iter()
        .filter(|goal| !goal.completed)
        .max_by_key(|goal| goal.priority)
        .map(|goal| goal.description.clone())
        .unwrap_or_default();
    let memory = SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH)?;
    let records = prediction::load(PREDICTIONS_PATH)?;
    let summary = prediction::summarize(&records);
    let holdout = prediction::temporal_holdout(&records);
    let benchmark = measure(&memory, &goal, summary.as_ref(), holdout.as_ref(), now());
    fs::create_dir_all("organism").map_err(|e| e.to_string())?;
    fs::write(
        BENCHMARK_PATH,
        serde_json::to_vec_pretty(&benchmark).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(benchmark)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prediction::PredictionRecord;
    use crate::semantic_memory::{KnowledgeDraft, KnowledgeKind};

    #[test]
    fn measure_reports_broadcast_recall_and_calibration_indicators() {
        let path =
            std::env::temp_dir().join(format!("md1-fbench-{}-{}.jsonl", std::process::id(), now()));
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(
                    KnowledgeKind::Question,
                    "what evidence supports the orbital claim?",
                ),
                100,
            )
            .unwrap();
        let records = vec![
            PredictionRecord {
                cycle: 1,
                predicted: 0.5,
                outcome: true,
                history_len: 0,
            },
            PredictionRecord {
                cycle: 2,
                predicted: 0.5,
                outcome: false,
                history_len: 1,
            },
        ];
        let summary = prediction::summarize(&records).unwrap();
        let holdout = prediction::temporal_holdout(&records).unwrap();
        let bench = measure(
            &memory,
            "orbital claim evidence",
            Some(&summary),
            Some(&holdout),
            200,
        );
        assert_eq!(bench.holdout_test_samples, 1);
        assert_eq!(bench.holdout_test_brier, Some(0.25));
        assert!(bench.broadcast_reach_councils > 0);
        assert_eq!(bench.prediction_samples, 2);
        assert_eq!(bench.brier, Some(0.25));
        assert_eq!(bench.memory_recall_hit, Some(true));
        assert_eq!(
            bench.negative_control_recall_hit,
            Some(false),
            "disjoint-token probe must not recall any record"
        );
        assert!(!bench.negative_control_empty_goal_kind.is_empty());
        assert!(bench
            .limits
            .iter()
            .any(|line| line.contains("not evidence of consciousness")));
        let indicator = |name: &str| {
            bench
                .indicators
                .iter()
                .find(|indicator| indicator.name == name)
                .unwrap_or_else(|| panic!("missing indicator {name}"))
        };
        assert_eq!(indicator("broadcast_reach").verdict, "pass");
        assert_eq!(indicator("determinism_repeat").verdict, "pass");
        assert_eq!(indicator("open_question_recall").verdict, "pass");
        assert_eq!(indicator("disjoint_probe_miss").verdict, "pass");
        // Two prediction samples are below the declared floor: no verdict.
        assert_eq!(indicator("forecast_skill").verdict, "undefined");
        assert_eq!(indicator("holdout_skill").verdict, "undefined");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn calibration_indicator_is_defined_only_with_enough_samples() {
        let path = std::env::temp_dir().join(format!(
            "md1-fbench-cal-{}-{}.jsonl",
            std::process::id(),
            now()
        ));
        let memory = SemanticMemory::load(&path).unwrap();
        let records: Vec<PredictionRecord> = (1..=8)
            .map(|cycle| PredictionRecord {
                cycle,
                predicted: 0.8,
                outcome: true,
                history_len: (cycle as usize - 1) as u32,
            })
            .collect();
        let summary = prediction::summarize(&records).unwrap();
        let bench = measure(&memory, "any goal", Some(&summary), None, 200);
        let forecast = bench
            .indicators
            .iter()
            .find(|indicator| indicator.name == "forecast_skill")
            .unwrap();
        assert!(
            summary.skill > 0.0,
            "predicted 0.8 with all-true outcomes must beat the 0.5 baseline"
        );
        assert_eq!(forecast.verdict, "pass");
        // Holdout needs its own floor and has none here.
        assert_eq!(
            bench
                .indicators
                .iter()
                .find(|indicator| indicator.name == "holdout_skill")
                .unwrap()
                .verdict,
            "undefined"
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn measure_with_empty_memory_and_no_predictions_is_well_defined() {
        let path = std::env::temp_dir().join(format!(
            "md1-fbench-empty-{}-{}.jsonl",
            std::process::id(),
            now()
        ));
        let memory = SemanticMemory::load(&path).unwrap();
        let bench = measure(&memory, "any goal", None, None, 200);
        assert_eq!(bench.prediction_samples, 0);
        assert_eq!(bench.holdout_test_samples, 0);
        assert_eq!(bench.holdout_test_brier, None);
        assert_eq!(bench.brier, None);
        assert_eq!(bench.memory_recall_hit, None);
        assert_eq!(bench.negative_control_recall_hit, Some(false));
        let _ = fs::remove_file(&path);
    }
}
