//! Prediction-error tracking for the performance self-model.
//!
//! Before each cloud research cycle the organism predicts one measurable
//! outcome — "will at least one provenance-verified quotation be accepted?" —
//! from its own recorded history. After the cycle the real outcome is stored
//! next to the prediction and scored with the Brier score.
//!
//! This is an operational calibration measure of a deliberately simple
//! predictor (Laplace-smoothed recent success rate). It is not evidence of
//! metacognition in any phenomenal sense, and offline cycles are never scored
//! because they cannot accept quotations.

use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

/// Constant 0.5 forecast; its Brier score is exactly 0.25 for any outcomes.
const BASELINE_BRIER: f64 = 0.25;
/// Upper bound on ledger size read back for scoring (defensive limit).
const MAX_LEDGER_BYTES: u64 = 5_000_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PredictionRecord {
    pub cycle: u64,
    /// Forecast probability that at least one quotation is accepted.
    pub predicted: f64,
    /// Observed outcome of the same cycle.
    pub outcome: bool,
    /// Number of earlier scored cloud cycles the forecast was based on.
    pub history_len: u32,
}

impl PredictionRecord {
    fn squared_error(&self) -> f64 {
        let observed = if self.outcome { 1.0 } else { 0.0 };
        (self.predicted - observed).powi(2)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PredictionSummary {
    pub samples: usize,
    pub brier: f64,
    pub baseline_brier: f64,
    /// 1 - brier/baseline; positive means better than a constant 0.5 forecast.
    pub skill: f64,
    pub mean_predicted: f64,
    pub observed_rate: f64,
}

/// Laplace-smoothed success rate; 0.5 when there is no history.
pub fn predict(history: &[bool]) -> f64 {
    let successes = history.iter().filter(|hit| **hit).count() as f64;
    (successes + 1.0) / (history.len() as f64 + 2.0)
}

fn validate(record: &PredictionRecord) -> Result<(), String> {
    if !record.predicted.is_finite() || !(0.0..=1.0).contains(&record.predicted) {
        return Err("prediction must be a finite probability in [0, 1]".into());
    }
    Ok(())
}

/// Append one scored prediction. A cycle already present is rejected so a
/// retried run cannot double-count the same observation.
pub fn append<P: AsRef<Path>>(path: P, record: &PredictionRecord) -> Result<(), String> {
    validate(record)?;
    let path = path.as_ref();
    let existing = load(path)?;
    if let Some(last) = existing.last() {
        if record.cycle <= last.cycle {
            return Err(format!(
                "prediction cycles must be appended in strictly increasing order (last {}, received {})",
                last.cycle, record.cycle
            ));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut line = serde_json::to_string(record).map_err(|error| error.to_string())?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(line.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|error| error.to_string())
}

/// Load the ledger. A missing file is empty; a corrupt or oversized one is an
/// error rather than silently ignored, so scores are never computed from
/// partial data.
pub fn load<P: AsRef<Path>>(path: P) -> Result<Vec<PredictionRecord>, String> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > MAX_LEDGER_BYTES {
        return Err("prediction ledger exceeds its size limit".into());
    }
    let raw = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut records: Vec<PredictionRecord> = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record: PredictionRecord = serde_json::from_str(line)
            .map_err(|error| format!("prediction ledger line {}: {error}", index + 1))?;
        validate(&record)
            .map_err(|error| format!("prediction ledger line {}: {error}", index + 1))?;
        if let Some(previous) = records.last() {
            if record.cycle <= previous.cycle {
                return Err(format!(
                    "prediction ledger line {}: cycle {} is not greater than previous cycle {}",
                    index + 1,
                    record.cycle,
                    previous.cycle
                ));
            }
        }
        records.push(record);
    }
    Ok(records)
}

pub fn summarize(records: &[PredictionRecord]) -> Option<PredictionSummary> {
    if records.is_empty() {
        return None;
    }
    let n = records.len() as f64;
    let brier = records
        .iter()
        .map(PredictionRecord::squared_error)
        .sum::<f64>()
        / n;
    Some(PredictionSummary {
        samples: records.len(),
        brier,
        baseline_brier: BASELINE_BRIER,
        skill: 1.0 - brier / BASELINE_BRIER,
        mean_predicted: records.iter().map(|item| item.predicted).sum::<f64>() / n,
        observed_rate: records.iter().filter(|item| item.outcome).count() as f64 / n,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemporalHoldout {
    pub train_samples: usize,
    pub test_samples: usize,
    pub test_brier: f64,
    pub test_skill: f64,
}

/// Temporal holdout evaluation over the append-ordered ledger: the first
/// half is the training period (count only; forecasts in the second half
/// were already recorded pre-cycle), and Brier/skill are scored on the
/// second half. Returns `None` with fewer than two records. This evaluates
/// recorded forecasts on later cycles; it is not an independent dataset.
pub fn temporal_holdout(records: &[PredictionRecord]) -> Option<TemporalHoldout> {
    if records.len() < 2 {
        return None;
    }
    let split = records.len() / 2;
    let test = &records[split..];
    let test_brier = test
        .iter()
        .map(PredictionRecord::squared_error)
        .sum::<f64>()
        / test.len() as f64;
    Some(TemporalHoldout {
        train_samples: split,
        test_samples: test.len(),
        test_brier,
        test_skill: 1.0 - test_brier / BASELINE_BRIER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("md1-pred-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("predictions.jsonl")
    }

    fn record(cycle: u64, predicted: f64, outcome: bool) -> PredictionRecord {
        PredictionRecord {
            cycle,
            predicted,
            outcome,
            history_len: 0,
        }
    }

    #[test]
    fn empty_history_predicts_one_half_and_smoothing_never_reaches_extremes() {
        assert_eq!(predict(&[]), 0.5);
        assert!(predict(&[true; 50]) < 1.0);
        assert!(predict(&[false; 50]) > 0.0);
        assert!((predict(&[true, false, true]) - 0.6).abs() < 1e-12);
    }

    #[test]
    fn brier_score_matches_hand_computation() {
        let records = [record(1, 0.5, true), record(2, 0.8, false)];
        let summary = summarize(&records).unwrap();
        // ((0.5-1)^2 + (0.8-0)^2) / 2 = (0.25 + 0.64) / 2
        assert!((summary.brier - 0.445).abs() < 1e-12);
        assert!((summary.skill - (1.0 - 0.445 / 0.25)).abs() < 1e-12);
        assert!((summary.observed_rate - 0.5).abs() < 1e-12);
        assert!(summarize(&[]).is_none());
    }

    #[test]
    fn constant_half_forecast_has_zero_skill() {
        let records = [
            record(1, 0.5, true),
            record(2, 0.5, false),
            record(3, 0.5, true),
        ];
        let summary = summarize(&records).unwrap();
        assert!((summary.brier - 0.25).abs() < 1e-12);
        assert!(summary.skill.abs() < 1e-12);
    }

    #[test]
    fn temporal_holdout_scores_only_the_second_half() {
        let records = vec![
            record(1, 0.9, true),
            record(2, 0.9, true),
            record(3, 0.5, true),
            record(4, 0.5, false),
        ];
        let holdout = temporal_holdout(&records).unwrap();
        assert_eq!(holdout.train_samples, 2);
        assert_eq!(holdout.test_samples, 2);
        // Second half only: ((0.5-1)^2 + (0.5-0)^2)/2 = 0.25, skill 0.
        assert!((holdout.test_brier - 0.25).abs() < 1e-12);
        assert!(holdout.test_skill.abs() < 1e-12);
        assert!(temporal_holdout(&records[..1]).is_none());
        assert!(temporal_holdout(&[]).is_none());
    }

    #[test]
    fn ledger_roundtrip_and_duplicate_cycle_rejected() {
        let path = temp_path("roundtrip");
        append(&path, &record(1, 0.5, true)).unwrap();
        append(&path, &record(2, 0.67, false)).unwrap();
        assert!(append(&path, &record(2, 0.1, true)).is_err());
        assert!(append(&path, &record(1, 0.1, true)).is_err());
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[1], record(2, 0.67, false));
    }

    #[test]
    fn loader_rejects_duplicate_and_out_of_order_cycles() {
        let path = temp_path("cycle-order");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            concat!(
                "{\"cycle\":2,\"predicted\":0.5,\"outcome\":true,\"history_len\":0}\n",
                "{\"cycle\":2,\"predicted\":0.5,\"outcome\":false,\"history_len\":1}\n"
            ),
        )
        .unwrap();
        assert!(load(&path).unwrap_err().contains("not greater"));
        fs::write(
            &path,
            concat!(
                "{\"cycle\":3,\"predicted\":0.5,\"outcome\":true,\"history_len\":0}\n",
                "{\"cycle\":1,\"predicted\":0.5,\"outcome\":false,\"history_len\":1}\n"
            ),
        )
        .unwrap();
        assert!(load(&path).unwrap_err().contains("not greater"));
    }

    #[test]
    fn invalid_probabilities_and_corrupt_ledgers_fail_loudly() {
        let path = temp_path("invalid");
        assert!(append(&path, &record(1, 1.5, true)).is_err());
        assert!(append(&path, &record(1, f64::NAN, true)).is_err());
        assert!(load(&path).unwrap().is_empty());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{not json}\n").unwrap();
        assert!(load(&path).is_err());
    }
}
