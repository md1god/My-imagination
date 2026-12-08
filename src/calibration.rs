//! Learned probability calibration over the prediction ledger.
//!
//! Fits a two-parameter logistic recalibration `p' = sigmoid(a * logit(p) + b)`
//! on the earlier half of the append-ordered ledger and scores it on the later
//! half (temporal holdout), comparing Brier scores before and after learning.
//! The checkpoint is never applied automatically: adopting learned weights
//! requires human approval. Two learned parameters are not a language-model
//! brain, and a better Brier score is not evidence of consciousness.

use crate::prediction::PredictionRecord;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const CHECKPOINT_PATH: &str = "organism/calibration_checkpoint.json";
const PREDICTIONS_PATH: &str = "organism/predictions.jsonl";
/// Declared floors: below them the report is refused instead of noisy.
const MIN_TRAIN: usize = 8;
const MIN_TEST: usize = 4;
const EPOCHS: usize = 2_000;
const LEARNING_RATE: f64 = 0.1;
/// Keeps the sigmoid finite; logits beyond this are effectively saturated.
const CLAMP: f64 = 30.0;
const BASELINE_BRIER: f64 = 0.25;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationWeights {
    pub a: f64,
    pub b: f64,
}

impl CalibrationWeights {
    pub fn identity() -> Self {
        Self { a: 1.0, b: 0.0 }
    }
    pub fn apply(&self, probability: f64) -> f64 {
        sigmoid(self.a * logit(probability) + self.b)
    }
}

fn logit(probability: f64) -> f64 {
    let p = probability.clamp(1e-6, 1.0 - 1e-6);
    (p / (1.0 - p)).ln()
}

fn sigmoid(z: f64) -> f64 {
    let z = z.clamp(-CLAMP, CLAMP);
    1.0 / (1.0 + (-z).exp())
}

/// Deterministic full-batch gradient descent on the log loss. Returns `None`
/// only for an empty training slice.
pub fn fit(
    records: &[PredictionRecord],
    epochs: usize,
    learning_rate: f64,
) -> Option<CalibrationWeights> {
    if records.is_empty() {
        return None;
    }
    let mut weights = CalibrationWeights::identity();
    let n = records.len() as f64;
    for _ in 0..epochs {
        let mut grad_a = 0.0;
        let mut grad_b = 0.0;
        for record in records {
            let observed = if record.outcome { 1.0 } else { 0.0 };
            let feature = logit(record.predicted);
            let predicted = sigmoid(weights.a * feature + weights.b);
            let error = predicted - observed;
            grad_a += error * feature;
            grad_b += error;
        }
        weights.a -= learning_rate * grad_a / n;
        weights.b -= learning_rate * grad_b / n;
    }
    Some(weights)
}

fn brier(records: &[PredictionRecord], weights: Option<&CalibrationWeights>) -> f64 {
    let total: f64 = records
        .iter()
        .map(|record| {
            let predicted = weights.map_or(record.predicted, |w| w.apply(record.predicted));
            let observed = if record.outcome { 1.0 } else { 0.0 };
            (predicted - observed).powi(2)
        })
        .sum();
    total / records.len() as f64
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationReport {
    pub generated_at_unix: u64,
    pub train_samples: usize,
    pub test_samples: usize,
    pub weights: CalibrationWeights,
    pub test_brier_before: f64,
    pub test_brier_after: f64,
    pub test_skill_before: f64,
    pub test_skill_after: f64,
    /// Held-out Brier improved. Necessary but not sufficient for adoption.
    pub improved: bool,
    /// Always false: this module never applies learned weights.
    pub adopted: bool,
    pub requires_human_approval: bool,
    /// Non-cryptographic integrity hash of the report content (FNV-1a 64).
    pub checkpoint_hash: String,
    pub note: String,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn checkpoint_hash(report: &CalibrationReport) -> Result<String, String> {
    let mut copy = report.clone();
    copy.checkpoint_hash.clear();
    let bytes = serde_json::to_vec(&copy).map_err(|error| error.to_string())?;
    Ok(format!("fnv1a64:{:016x}", fnv1a(&bytes)))
}

/// Fit on the first half and score on the second half. Refuses below the
/// declared sample floors. Never mutates the ledger or applies the result.
pub fn evaluate(records: &[PredictionRecord], now_unix: u64) -> Result<CalibrationReport, String> {
    let split = records.len() / 2;
    let (train, test) = records.split_at(split);
    if train.len() < MIN_TRAIN || test.len() < MIN_TEST {
        return Err(format!(
            "not enough samples: train {} (need {MIN_TRAIN}), test {} (need {MIN_TEST})",
            train.len(),
            test.len()
        ));
    }
    let weights = fit(train, EPOCHS, LEARNING_RATE).ok_or("calibration fit failed")?;
    let before = brier(test, None);
    let after = brier(test, Some(&weights));
    let mut report = CalibrationReport {
        generated_at_unix: now_unix,
        train_samples: train.len(),
        test_samples: test.len(),
        weights,
        test_brier_before: before,
        test_brier_after: after,
        test_skill_before: 1.0 - before / BASELINE_BRIER,
        test_skill_after: 1.0 - after / BASELINE_BRIER,
        improved: after < before,
        adopted: false,
        requires_human_approval: true,
        checkpoint_hash: String::new(),
        note: "Two-parameter logistic recalibration fitted on the earlier half and scored on the later half of the prediction ledger. Never applied automatically. Improved calibration is not evidence of consciousness, understanding or claim truth.".into(),
    };
    report.checkpoint_hash = checkpoint_hash(&report)?;
    Ok(report)
}

/// Load the ledger, evaluate, and write the checkpoint. Prints the outcome
/// and does not adopt anything.
pub fn learn() -> Result<(), String> {
    let records = crate::prediction::load(PREDICTIONS_PATH)?;
    let report = evaluate(&records, crate::organism::now())?;
    let bytes = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
    if let Some(parent) = Path::new(CHECKPOINT_PATH).parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(CHECKPOINT_PATH, bytes).map_err(|error| error.to_string())?;
    println!(
        "Calibration: train={} test={} brier {:.4} -> {:.4} improved={} adopted=false (human approval required)",
        report.train_samples,
        report.test_samples,
        report.test_brier_before,
        report.test_brier_after,
        report.improved
    );
    println!("log: {CHECKPOINT_PATH}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(cycle: u64, predicted: f64, outcome: bool) -> PredictionRecord {
        PredictionRecord {
            cycle,
            predicted,
            outcome,
            history_len: 0,
        }
    }

    /// A forecaster that always says 0.95 but is right half the time is
    /// overconfident; recalibration must lower held-out Brier.
    fn overconfident_ledger() -> Vec<PredictionRecord> {
        (1..=20)
            .map(|cycle| record(cycle, 0.95, cycle % 2 == 0))
            .collect()
    }

    #[test]
    fn fit_improves_heldout_brier_for_an_overconfident_forecaster() {
        let ledger = overconfident_ledger();
        let report = evaluate(&ledger, 100).unwrap();
        assert_eq!(report.train_samples, 10);
        assert_eq!(report.test_samples, 10);
        assert!(
            report.test_brier_after < report.test_brier_before,
            "before {} after {}",
            report.test_brier_before,
            report.test_brier_after
        );
        assert!(report.improved);
        assert!(
            report.weights.a < 1.0,
            "overconfidence must shrink the slope"
        );
        assert!(report.weights.a.is_finite() && report.weights.b.is_finite());
    }

    #[test]
    fn refuses_below_the_declared_sample_floors() {
        let few: Vec<PredictionRecord> = (1..=5).map(|c| record(c, 0.5, c % 2 == 0)).collect();
        let error = evaluate(&few, 100).unwrap_err();
        assert!(error.contains("not enough samples"), "{error}");
        assert!(evaluate(&[], 100).is_err());
    }

    #[test]
    fn evaluation_is_deterministic_and_never_adopts() {
        let ledger = overconfident_ledger();
        let first = evaluate(&ledger, 100).unwrap();
        let second = evaluate(&ledger, 100).unwrap();
        assert_eq!(first.weights, second.weights);
        assert_eq!(first.checkpoint_hash, second.checkpoint_hash);
        assert_eq!(first.adopted, false);
        assert_eq!(first.requires_human_approval, true);
        // The checkpoint hash covers the content: a changed weight changes it.
        let mut tampered = first.clone();
        tampered.weights.a += 0.01;
        assert_ne!(checkpoint_hash(&tampered).unwrap(), first.checkpoint_hash);
    }

    #[test]
    fn well_calibrated_constant_forecasts_stay_finite() {
        let ledger: Vec<PredictionRecord> = (1..=20)
            .map(|cycle| record(cycle, 0.5, cycle % 2 == 0))
            .collect();
        let report = evaluate(&ledger, 100).unwrap();
        assert!(report.weights.a.is_finite() && report.weights.b.is_finite());
        assert!((report.test_brier_before - 0.25).abs() < 1e-12);
        // No adoption is ever implied, improved or not.
        assert_eq!(report.adopted, false);
    }
}
