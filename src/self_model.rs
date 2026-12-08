//! Performance-based self-model.
//!
//! Stores measurable operational history only: tool attempts/successes,
//! fetched pages, accepted quotations, token use and classified tool errors.
//! It does not model or claim subjective experience.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const RECENT_CYCLES: usize = 32;
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CycleMetrics {
    pub cycle: u64,
    pub used_cloud: bool,
    pub search_attempts: u32,
    pub completed_search_calls: u32,
    pub search_results: u32,
    pub fetch_attempts: u32,
    pub completed_fetch_calls: u32,
    pub fetched_pages: u32,
    pub accepted_quotes: u32,
    pub tool_errors: Vec<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub outcome: String,
    /// Cycle confidence recorded at assessment time (0..=1). Used only as a
    /// prediction-error/calibration proxy against whether the cycle ended
    /// with accepted quotations; it is not a measure of truth.
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub experiment_id: String,
    #[serde(default)]
    pub experiment_group: String,
    #[serde(default)]
    pub model_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CapabilitySummary {
    pub cycles: u64,
    pub cloud_cycles: u64,
    pub search_attempts: u64,
    pub completed_search_calls: u64,
    pub search_success_rate: Option<f64>,
    pub fetch_attempts: u64,
    pub completed_fetch_calls: u64,
    pub fetch_success_rate: Option<f64>,
    pub search_results: u64,
    pub fetched_pages: u64,
    pub accepted_quotes: u64,
    pub unverified_cycles: u64,
    pub unverified_rate: Option<f64>,
    /// Calibration tracking: cycles with a recorded confidence and the
    /// summed |confidence - observed| prediction error, where observed is
    /// 1.0 when the cycle produced accepted quotations and 0.0 otherwise.
    #[serde(default)]
    pub calibration_cycles: u64,
    #[serde(default)]
    pub calibration_error_total: f64,
    #[serde(default)]
    pub mean_calibration_error: Option<f64>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub classified_tool_errors: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PerformanceSelfModel {
    pub schema_version: u32,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub summary: CapabilitySummary,
    pub recent: Vec<CycleMetrics>,
}

impl CycleMetrics {
    /// Absolute prediction error for this cycle: recorded confidence vs.
    /// the binary observed outcome "at least one quotation was accepted".
    /// Invalid confidences are treated as 0.0 here; `record_cycle` rejects
    /// them before they can enter the accumulated summary.
    pub fn prediction_error(&self) -> f64 {
        let predicted = if self.confidence.is_finite() {
            self.confidence.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let observed = if self.accepted_quotes > 0 { 1.0 } else { 0.0 };
        (predicted - observed).abs()
    }
}

impl Default for PerformanceSelfModel {
    fn default() -> Self {
        let now = unix_now();
        Self {
            schema_version: SCHEMA_VERSION,
            created_at_unix: now,
            updated_at_unix: now,
            summary: CapabilitySummary::default(),
            recent: Vec::new(),
        }
    }
}

impl PerformanceSelfModel {
    pub fn load_recovering<P: AsRef<Path>>(path: P, backup_path: P) -> Result<Self, String> {
        let path = path.as_ref();
        let backup_path = backup_path.as_ref();
        if path.exists() {
            match read_model(path) {
                Ok(model) => return Ok(model),
                Err(primary_error) => {
                    if backup_path.exists() {
                        if let Ok(model) = read_model(backup_path) {
                            fs::copy(backup_path, path).map_err(|error| error.to_string())?;
                            eprintln!("warning: recovered performance self-model from backup after: {primary_error}");
                            return Ok(model);
                        }
                    }
                    return Err(format!("performance self-model is corrupt and no valid backup exists: {primary_error}"));
                }
            }
        }
        if backup_path.exists() {
            let model = read_model(backup_path)?;
            fs::copy(backup_path, path).map_err(|error| error.to_string())?;
            return Ok(model);
        }
        Ok(Self::default())
    }

    pub fn record_cycle(&mut self, metrics: CycleMetrics) -> Result<(), String> {
        if metrics.completed_search_calls > metrics.search_attempts {
            return Err("completed searches exceed attempted searches".into());
        }
        if metrics.completed_fetch_calls > metrics.fetch_attempts {
            return Err("completed fetches exceed attempted fetches".into());
        }
        if !metrics.confidence.is_finite() || !(0.0..=1.0).contains(&metrics.confidence) {
            return Err("cycle confidence must be finite and within 0..=1".into());
        }
        if self.recent.iter().any(|item| item.cycle == metrics.cycle) {
            return Err(format!(
                "cycle {} is already present in the self-model",
                metrics.cycle
            ));
        }
        self.summary.cycles = self.summary.cycles.saturating_add(1);
        if metrics.used_cloud {
            self.summary.cloud_cycles = self.summary.cloud_cycles.saturating_add(1);
        }
        self.summary.search_attempts = self
            .summary
            .search_attempts
            .saturating_add(metrics.search_attempts as u64);
        self.summary.completed_search_calls = self
            .summary
            .completed_search_calls
            .saturating_add(metrics.completed_search_calls as u64);
        self.summary.fetch_attempts = self
            .summary
            .fetch_attempts
            .saturating_add(metrics.fetch_attempts as u64);
        self.summary.completed_fetch_calls = self
            .summary
            .completed_fetch_calls
            .saturating_add(metrics.completed_fetch_calls as u64);
        self.summary.search_results = self
            .summary
            .search_results
            .saturating_add(metrics.search_results as u64);
        self.summary.fetched_pages = self
            .summary
            .fetched_pages
            .saturating_add(metrics.fetched_pages as u64);
        self.summary.accepted_quotes = self
            .summary
            .accepted_quotes
            .saturating_add(metrics.accepted_quotes as u64);
        self.summary.input_tokens = self
            .summary
            .input_tokens
            .saturating_add(metrics.input_tokens);
        self.summary.output_tokens = self
            .summary
            .output_tokens
            .saturating_add(metrics.output_tokens);
        if metrics.accepted_quotes == 0 {
            self.summary.unverified_cycles = self.summary.unverified_cycles.saturating_add(1);
        }
        self.summary.calibration_cycles = self.summary.calibration_cycles.saturating_add(1);
        self.summary.calibration_error_total += metrics.prediction_error();
        for category in &metrics.tool_errors {
            if valid_error_category(category) {
                let entry = self
                    .summary
                    .classified_tool_errors
                    .entry(category.clone())
                    .or_default();
                *entry = entry.saturating_add(1);
            }
        }
        self.summary.search_success_rate = ratio(
            self.summary.completed_search_calls,
            self.summary.search_attempts,
        );
        self.summary.fetch_success_rate = ratio(
            self.summary.completed_fetch_calls,
            self.summary.fetch_attempts,
        );
        self.summary.unverified_rate = ratio(self.summary.unverified_cycles, self.summary.cycles);
        self.summary.mean_calibration_error = (self.summary.calibration_cycles > 0)
            .then(|| self.summary.calibration_error_total / self.summary.calibration_cycles as f64);
        self.updated_at_unix = unix_now();
        self.recent.push(metrics);
        if self.recent.len() > RECENT_CYCLES {
            let excess = self.recent.len() - RECENT_CYCLES;
            self.recent.drain(0..excess);
        }
        Ok(())
    }

    pub fn save_atomic<P: AsRef<Path>>(&self, path: P, backup_path: P) -> Result<(), String> {
        let path = path.as_ref();
        let backup_path = backup_path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        if path.exists() {
            fs::copy(path, backup_path).map_err(|error| error.to_string())?;
        }
        let temporary = temporary_path(path);
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        write_and_sync(file, self)?;
        fs::rename(&temporary, path).map_err(|error| {
            let _ = fs::remove_file(&temporary);
            error.to_string()
        })?;
        Ok(())
    }

    pub fn summary(&self) -> &CapabilitySummary {
        &self.summary
    }
}

fn read_model(path: &Path) -> Result<PerformanceSelfModel, String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut raw = String::new();
    file.read_to_string(&mut raw)
        .map_err(|error| error.to_string())?;
    let model: PerformanceSelfModel =
        serde_json::from_str(&raw).map_err(|error| error.to_string())?;
    if model.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "unsupported self-model schema version: {}",
            model.schema_version
        ));
    }
    Ok(model)
}

fn write_and_sync(mut file: File, model: &PerformanceSelfModel) -> Result<(), String> {
    serde_json::to_writer_pretty(&mut file, model).map_err(|error| error.to_string())?;
    file.write_all(b"\n").map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn temporary_path(path: &Path) -> PathBuf {
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("self-model");
    path.with_file_name(format!("{filename}.tmp-{}", std::process::id()))
}

fn valid_error_category(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '_'
                || character == ':'
        })
}

fn ratio(numerator: u64, denominator: u64) -> Option<f64> {
    (denominator > 0).then(|| numerator as f64 / denominator as f64)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "md1-self-model-{}-{tag}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn metrics(cycle: u64) -> CycleMetrics {
        CycleMetrics {
            cycle,
            used_cloud: true,
            search_attempts: 2,
            completed_search_calls: 1,
            search_results: 4,
            fetch_attempts: 2,
            completed_fetch_calls: 1,
            fetched_pages: 1,
            accepted_quotes: 1,
            tool_errors: vec!["websearch:error:rate_limited".into()],
            input_tokens: 100,
            output_tokens: 40,
            outcome: "partially_supported".into(),
            confidence: 0.8,
            experiment_id: String::new(),
            experiment_group: String::new(),
            model_id: String::new(),
        }
    }

    #[test]
    fn rates_are_derived_only_from_recorded_attempts() {
        let model = PerformanceSelfModel::default();
        assert_eq!(model.summary.search_success_rate, None);
        assert_eq!(model.summary.fetch_success_rate, None);
        assert_eq!(model.summary.unverified_rate, None);
    }

    #[test]
    fn records_measured_tool_performance() {
        let mut model = PerformanceSelfModel::default();
        model.record_cycle(metrics(1)).unwrap();
        assert_eq!(model.summary.cycles, 1);
        assert_eq!(model.summary.search_success_rate, Some(0.5));
        assert_eq!(model.summary.fetch_success_rate, Some(0.5));
        assert_eq!(model.summary.unverified_rate, Some(0.0));
        assert_eq!(model.summary.accepted_quotes, 1);
        assert_eq!(model.summary.input_tokens, 100);
        assert_eq!(
            model.summary.classified_tool_errors["websearch:error:rate_limited"],
            1
        );
    }

    #[test]
    fn rejects_impossible_tool_success_counts_and_duplicate_cycles() {
        let mut model = PerformanceSelfModel::default();
        let mut impossible = metrics(1);
        impossible.completed_search_calls = 3;
        assert!(model.record_cycle(impossible).is_err());
        model.record_cycle(metrics(1)).unwrap();
        assert!(model.record_cycle(metrics(1)).is_err());
    }

    #[test]
    fn persists_and_recovers_previous_snapshot() {
        let dir = temp_dir("recovery");
        let path = dir.join("self_model.json");
        let backup = dir.join("self_model.json.bak");
        let mut model = PerformanceSelfModel::default();
        model.record_cycle(metrics(1)).unwrap();
        model.save_atomic(&path, &backup).unwrap();
        model.record_cycle(metrics(2)).unwrap();
        model.save_atomic(&path, &backup).unwrap();
        fs::write(&path, "{broken").unwrap();

        let recovered = PerformanceSelfModel::load_recovering(&path, &backup).unwrap();
        assert_eq!(recovered.summary.cycles, 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn prediction_error_and_calibration_accumulate() {
        let mut model = PerformanceSelfModel::default();
        assert_eq!(model.summary.mean_calibration_error, None);
        let first = metrics(1);
        assert!((first.prediction_error() - 0.2).abs() < 1e-12);
        model.record_cycle(first).unwrap();
        let mean = model.summary.mean_calibration_error.unwrap();
        assert!((mean - 0.2).abs() < 1e-12);

        let mut second = metrics(2);
        second.accepted_quotes = 0;
        second.confidence = 0.25;
        assert!((second.prediction_error() - 0.25).abs() < 1e-12);
        model.record_cycle(second).unwrap();
        assert_eq!(model.summary.calibration_cycles, 2);
        let mean = model.summary.mean_calibration_error.unwrap();
        assert!((mean - 0.225).abs() < 1e-12);
    }

    #[test]
    fn record_cycle_rejects_invalid_confidence() {
        let mut model = PerformanceSelfModel::default();
        let mut nan_cycle = metrics(1);
        nan_cycle.confidence = f64::NAN;
        assert!(model.record_cycle(nan_cycle).is_err());
        let mut overconfident = metrics(1);
        overconfident.confidence = 1.5;
        assert!(model.record_cycle(overconfident).is_err());
        assert_eq!(model.summary.cycles, 0);
    }

    #[test]
    fn rejects_untrusted_error_text_as_a_category() {
        let mut model = PerformanceSelfModel::default();
        let mut observation = metrics(1);
        observation.tool_errors = vec!["websearch: full exception, possible secret".into()];
        model.record_cycle(observation).unwrap();
        assert!(model.summary.classified_tool_errors.is_empty());
    }
}
