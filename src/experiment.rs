//! Preregistered, randomized experiments over real research cycles.
//!
//! Assigns each cloud cycle to a baseline or candidate free model, preserves
//! the assignment in the performance self-model, and analyzes binary outcomes
//! using a two-sided Fisher exact test. It never modifies source code or model
//! weights. Small samples are reported as inconclusive.

use crate::self_model::CycleMetrics;
use rand::random;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

const ROOT: &str = "organism/experiments";
const DEFAULT_ALPHA: f64 = 0.05;
const MIN_SAMPLES_PER_GROUP: u32 = 5;
const MAX_EXPERIMENT_CYCLES: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentMetric {
    SearchResults,
    FetchedPages,
    AcceptedQuotes,
}

impl ExperimentMetric {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "search" | "search_results" => Ok(Self::SearchResults),
            "fetch" | "fetched_pages" => Ok(Self::FetchedPages),
            "quote" | "accepted_quotes" => Ok(Self::AcceptedQuotes),
            other => Err(format!("مقياس تجربة غير مدعوم: {other}")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SearchResults => "search_results",
            Self::FetchedPages => "fetched_pages",
            Self::AcceptedQuotes => "accepted_quotes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpectedDirection {
    Higher,
    Lower,
}

impl ExpectedDirection {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "higher" => Ok(Self::Higher),
            "lower" => Ok(Self::Lower),
            other => Err(format!("اتجاه تجربة غير مدعوم: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExperimentSpec {
    pub id: String,
    pub hypothesis: String,
    pub metric: ExperimentMetric,
    pub expected_direction: ExpectedDirection,
    pub baseline_model: String,
    pub candidate_model: String,
    pub alpha: f64,
    pub min_samples_per_group: u32,
    pub registered_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExperimentAssignment {
    pub id: String,
    pub group: String,
    pub model_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct GroupResult {
    pub samples: u32,
    pub successes: u32,
    pub failures: u32,
    pub success_rate: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentVerdict {
    Supported,
    Refuted,
    Inconclusive,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExperimentResult {
    pub experiment_id: String,
    pub metric: ExperimentMetric,
    pub baseline: GroupResult,
    pub candidate: GroupResult,
    pub effect_candidate_minus_baseline: Option<f64>,
    pub p_value_two_sided: Option<f64>,
    pub alpha: f64,
    /// Family-wise (Bonferroni) alpha actually applied when this result was
    /// produced by `analyze_family`; `None` for legacy single analyses.
    #[serde(default)]
    pub corrected_alpha: Option<f64>,
    /// Number of comparisons in the family used for the correction.
    #[serde(default)]
    pub comparisons_in_family: usize,
    pub verdict: ExperimentVerdict,
    pub note: String,
}

/// Bonferroni-corrected alpha for a family of `comparisons` tests.
/// A non-finite or out-of-range alpha falls back to `DEFAULT_ALPHA`.
pub fn bonferroni_alpha(alpha: f64, comparisons: usize) -> f64 {
    let base = if alpha.is_finite() && alpha > 0.0 && alpha <= 1.0 {
        alpha
    } else {
        DEFAULT_ALPHA
    };
    if comparisons == 0 {
        base
    } else {
        (base / comparisons as f64).clamp(0.0, 1.0)
    }
}

fn decide_verdict(
    p_value: Option<f64>,
    effect: Option<f64>,
    direction: ExpectedDirection,
    alpha: f64,
) -> ExperimentVerdict {
    match (p_value, effect) {
        (Some(p), Some(delta)) if p <= alpha => match direction {
            ExpectedDirection::Higher if delta > 0.0 => ExperimentVerdict::Supported,
            ExpectedDirection::Lower if delta < 0.0 => ExperimentVerdict::Supported,
            _ => ExperimentVerdict::Refuted,
        },
        _ => ExperimentVerdict::Inconclusive,
    }
}

pub fn preregister(
    id: &str,
    hypothesis: &str,
    metric: ExperimentMetric,
    direction: ExpectedDirection,
    baseline_model: &str,
    candidate_model: &str,
) -> Result<ExperimentSpec, String> {
    validate_id(id)?;
    if hypothesis.trim().is_empty() || hypothesis.chars().count() > 2_000 {
        return Err("يجب أن تكون الفرضية بين حرف واحد و2000 حرف.".into());
    }
    validate_free_model_id(baseline_model)?;
    validate_free_model_id(candidate_model)?;
    if baseline_model == candidate_model {
        return Err("يجب أن يختلف نموذج baseline عن candidate.".into());
    }

    let spec = ExperimentSpec {
        id: id.to_string(),
        hypothesis: hypothesis.trim().to_string(),
        metric,
        expected_direction: direction,
        baseline_model: baseline_model.to_string(),
        candidate_model: candidate_model.to_string(),
        alpha: DEFAULT_ALPHA,
        min_samples_per_group: MIN_SAMPLES_PER_GROUP,
        registered_at_unix: unix_now(),
    };
    fs::create_dir_all(ROOT).map_err(|error| error.to_string())?;
    let path = spec_path(id)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("تعذر تسجيل التجربة دون استبدال تسجيل سابق: {error}"))?;
    serde_json::to_writer_pretty(&mut file, &spec).map_err(|error| error.to_string())?;
    file.write_all(b"\n").map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(spec)
}

pub fn assignment_from_env() -> Result<Option<ExperimentAssignment>, String> {
    let id = std::env::var("MD1_EXPERIMENT_ID").unwrap_or_default();
    let requested_group = std::env::var("MD1_EXPERIMENT_GROUP").unwrap_or_default();
    if id.trim().is_empty() && requested_group.trim().is_empty() {
        return Ok(None);
    }
    if id.trim().is_empty() {
        return Err("MD1_EXPERIMENT_GROUP لا يعمل دون MD1_EXPERIMENT_ID.".into());
    }
    validate_id(&id)?;
    let spec = read_spec(&id)?;

    let provider = std::env::var("MD1_PROVIDER").unwrap_or_default();
    if !provider.is_empty() && provider != "opencode-cli" && provider != "opencode" {
        return Err(
            "التجارب تتطلب MD1_PROVIDER=opencode-cli كي تبقى أدوات البحث والجلب موثقة.".into(),
        );
    }

    let group = match requested_group.trim().to_ascii_lowercase().as_str() {
        "" | "random" => {
            if random::<bool>() {
                "candidate"
            } else {
                "baseline"
            }
        }
        "baseline" => "baseline",
        "candidate" => "candidate",
        other => return Err(format!("مجموعة تجربة غير صالحة: {other}")),
    };
    let model_override = match group {
        "baseline" => spec.baseline_model,
        "candidate" => spec.candidate_model,
        _ => unreachable!(),
    };
    Ok(Some(ExperimentAssignment {
        id,
        group: group.to_string(),
        model_override: Some(model_override),
    }))
}

fn cycle_log_path(id: &str) -> Result<PathBuf, String> {
    validate_id(id)?;
    Ok(Path::new(ROOT).join(format!("{id}-cycles.jsonl")))
}

pub fn record_cycle(
    assignment: &ExperimentAssignment,
    metrics: &CycleMetrics,
) -> Result<(), String> {
    validate_id(&assignment.id)?;
    if !metrics.used_cloud {
        return Err("لا تُسجل الدورة غير السحابية كعينة تجربة.".into());
    }
    if metrics.experiment_id != assignment.id
        || metrics.experiment_group != assignment.group
        || metrics.model_id != assignment.model_override.as_deref().unwrap_or_default()
    {
        return Err("تعيين التجربة لا يطابق بيانات الدورة؛ رُفض تسجيل العينة.".into());
    }
    let spec = read_spec(&assignment.id)?;
    let expected_model = match assignment.group.as_str() {
        "baseline" => &spec.baseline_model,
        "candidate" => &spec.candidate_model,
        _ => return Err("مجموعة تجربة غير معروفة.".into()),
    };
    if metrics.model_id != *expected_model {
        return Err("النموذج الفعلي لا يطابق مجموعة التجربة المسجلة.".into());
    }

    fs::create_dir_all(ROOT).map_err(|error| error.to_string())?;
    let path = cycle_log_path(&assignment.id)?;
    if path.exists() {
        let raw = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let mut count = 0usize;
        for line in raw.lines().filter(|line| !line.trim().is_empty()) {
            count += 1;
            let previous: CycleMetrics =
                serde_json::from_str(line).map_err(|error| error.to_string())?;
            if previous.cycle == metrics.cycle {
                return Err(format!(
                    "cycle {} is already recorded for experiment {}",
                    metrics.cycle, assignment.id
                ));
            }
        }
        if count >= MAX_EXPERIMENT_CYCLES {
            return Err(format!(
                "experiment {} reached its {}-cycle safety cap",
                assignment.id, MAX_EXPERIMENT_CYCLES
            ));
        }
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut file, metrics).map_err(|error| error.to_string())?;
    file.write_all(b"\n").map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn read_cycle_log(id: &str) -> Result<Vec<CycleMetrics>, String> {
    let path = cycle_log_path(id)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut cycles = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if cycles.len() >= MAX_EXPERIMENT_CYCLES {
            return Err(format!(
                "experiment cycle log exceeds safety cap of {MAX_EXPERIMENT_CYCLES}"
            ));
        }
        let cycle: CycleMetrics = serde_json::from_str(line)
            .map_err(|error| format!("invalid experiment cycle at line {}: {error}", index + 1))?;
        if cycle.experiment_id != id {
            return Err(format!("experiment id mismatch at line {}", index + 1));
        }
        cycles.push(cycle);
    }
    Ok(cycles)
}

pub fn analyze(id: &str) -> Result<ExperimentResult, String> {
    analyze_with_correction(id, None, 1)
}

/// Analyze a family of preregistered experiments with a Bonferroni
/// correction: every verdict uses `alpha / family_size`, so a nominal
/// p-value that only passes the uncorrected alpha does not survive the
/// family-wise gate. Each result is appended to its own ledger.
pub fn analyze_family(ids: &[&str]) -> Result<Vec<ExperimentResult>, String> {
    let unique: Vec<&str> = {
        let mut seen = std::collections::HashSet::new();
        ids.iter().copied().filter(|id| seen.insert(*id)).collect()
    };
    if unique.len() < 2 {
        return Err(
            "experiment analyze-family requires at least two distinct experiment ids".into(),
        );
    }
    let comparisons = unique.len();
    unique
        .iter()
        .map(|id| analyze_with_correction(id, Some(comparisons), comparisons))
        .collect()
}

fn analyze_with_correction(
    id: &str,
    family_size: Option<usize>,
    comparisons_in_family: usize,
) -> Result<ExperimentResult, String> {
    validate_id(id)?;
    let spec = read_spec(id)?;
    let cycles = read_cycle_log(id)?;
    let baseline = collect_group(&cycles, &spec, "baseline", &spec.baseline_model);
    let candidate = collect_group(&cycles, &spec, "candidate", &spec.candidate_model);
    let effect = match (baseline.success_rate, candidate.success_rate) {
        (Some(base), Some(treatment)) => Some(treatment - base),
        _ => None,
    };

    let enough_samples = baseline.samples >= spec.min_samples_per_group
        && candidate.samples >= spec.min_samples_per_group;
    let p_value = if enough_samples {
        Some(fisher_exact_two_sided(
            baseline.successes as u64,
            baseline.failures as u64,
            candidate.successes as u64,
            candidate.failures as u64,
        ))
    } else {
        None
    };

    let corrected_alpha = family_size.map(|size| bonferroni_alpha(spec.alpha, size));
    let effective_alpha = corrected_alpha.unwrap_or(spec.alpha);
    let verdict = decide_verdict(p_value, effect, spec.expected_direction, effective_alpha);
    let mut note = if !enough_samples {
        format!(
            "عينة غير كافية: baseline={} candidate={}؛ الحد الأدنى لكل مجموعة={}. لا يوجد استنتاج.",
            baseline.samples, candidate.samples, spec.min_samples_per_group
        )
    } else if verdict == ExperimentVerdict::Inconclusive {
        "لم يصل الاختبار الدقيق إلى مستوى الدلالة المحدد؛ النتيجة غير حاسمة.".into()
    } else {
        "مقارنة دورات تشغيل موزعة عشوائيًا. لا تثبت وحدها السببية خارج ظروف هذه التجربة.".into()
    };
    if let Some(corrected) = corrected_alpha {
        note.push_str(&format!(
            " Bonferroni family correction: comparisons={comparisons_in_family} corrected_alpha={corrected:.4}."
        ));
    }

    let result = ExperimentResult {
        experiment_id: id.to_string(),
        metric: spec.metric,
        baseline,
        candidate,
        effect_candidate_minus_baseline: effect,
        p_value_two_sided: p_value,
        alpha: spec.alpha,
        corrected_alpha,
        comparisons_in_family,
        verdict,
        note,
    };
    append_result(id, &result)?;
    Ok(result)
}

fn collect_group(
    cycles: &[CycleMetrics],
    spec: &ExperimentSpec,
    group: &str,
    expected_model: &str,
) -> GroupResult {
    let mut result = GroupResult::default();
    for cycle in cycles.iter().filter(|cycle| {
        cycle.used_cloud
            && cycle.experiment_id == spec.id
            && cycle.experiment_group == group
            && cycle.model_id == expected_model
    }) {
        let success = match spec.metric {
            ExperimentMetric::SearchResults => cycle.search_results > 0,
            ExperimentMetric::FetchedPages => cycle.fetched_pages > 0,
            ExperimentMetric::AcceptedQuotes => cycle.accepted_quotes > 0,
        };
        result.samples = result.samples.saturating_add(1);
        if success {
            result.successes = result.successes.saturating_add(1);
        } else {
            result.failures = result.failures.saturating_add(1);
        }
    }
    result.success_rate =
        (result.samples > 0).then(|| result.successes as f64 / result.samples as f64);
    result
}

fn append_result(id: &str, result: &ExperimentResult) -> Result<(), String> {
    let path = results_path(id)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut file, result).map_err(|error| error.to_string())?;
    writeln!(file).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn read_spec(id: &str) -> Result<ExperimentSpec, String> {
    let path = spec_path(id)?;
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("التجربة {id} غير مسجلة مسبقًا: {error}"))?;
    let spec: ExperimentSpec = serde_json::from_str(&raw).map_err(|error| error.to_string())?;
    if spec.id != id {
        return Err("معرّف التجربة داخل الملف لا يطابق اسم الملف.".into());
    }
    Ok(spec)
}

fn spec_path(id: &str) -> Result<PathBuf, String> {
    validate_id(id)?;
    Ok(Path::new(ROOT).join(format!("{id}.json")))
}

fn results_path(id: &str) -> Result<PathBuf, String> {
    validate_id(id)?;
    let directory = Path::new(ROOT);
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    Ok(directory.join(format!("{id}-results.jsonl")))
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 48
        || !id.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '_'
                || character == '-'
        })
    {
        return Err("معرّف التجربة يجب أن يحتوي فقط على a-z و0-9 و_ و- وبحد أقصى 48 حرفًا.".into());
    }
    Ok(())
}

fn validate_free_model_id(model: &str) -> Result<(), String> {
    let openrouter_free = model.starts_with("openrouter/") && model.ends_with(":free");
    let opencode_free = model.starts_with("opencode/") && model.ends_with("-free");
    if !openrouter_free && !opencode_free {
        return Err(format!(
            "نموذج التجربة يجب أن يكون محددًا بوضوح كنسخة مجانية (:free أو -free): {model}"
        ));
    }
    Ok(())
}

fn fisher_exact_two_sided(a: u64, b: u64, c: u64, d: u64) -> f64 {
    let row_one = a + b;
    let row_two = c + d;
    let successes = a + c;
    let total = row_one + row_two;
    if total == 0 {
        return 1.0;
    }
    let observed = hypergeometric_probability(a, row_one, row_two, successes);
    let minimum = successes.saturating_sub(row_two);
    let maximum = row_one.min(successes);
    let mut probability = 0.0;
    for value in minimum..=maximum {
        let current = hypergeometric_probability(value, row_one, row_two, successes);
        if current <= observed + 1e-12 {
            probability += current;
        }
    }
    probability.clamp(0.0, 1.0)
}

fn hypergeometric_probability(x: u64, row_one: u64, row_two: u64, successes: u64) -> f64 {
    let total = row_one + row_two;
    if x > row_one || successes < x || successes - x > row_two {
        return 0.0;
    }
    (log_choose(row_one, x) + log_choose(row_two, successes - x) - log_choose(total, successes))
        .exp()
}

fn log_choose(n: u64, k: u64) -> f64 {
    log_factorial(n) - log_factorial(k) - log_factorial(n - k)
}

fn log_factorial(n: u64) -> f64 {
    (2..=n).map(|value| (value as f64).ln()).sum()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn print_result(result: &ExperimentResult) {
    println!(
        "experiment={} metric={} verdict={:?} baseline={:?} candidate={:?} effect={:?} p_two_sided={:?} alpha={:.3}",
        result.experiment_id,
        result.metric.label(),
        result.verdict,
        result.baseline.success_rate,
        result.candidate.success_rate,
        result.effect_candidate_minus_baseline,
        result.p_value_two_sided,
        result.alpha
    );
    if let Some(corrected_alpha) = result.corrected_alpha {
        println!(
            "family_correction comparisons={} corrected_alpha={:.4}",
            result.comparisons_in_family, corrected_alpha
        );
    }
    println!("{}", result.note);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preregistration_rejects_path_traversal_and_non_free_models() {
        assert!(validate_id("../secret").is_err());
        assert!(validate_id("normal-01").is_ok());
        assert!(validate_free_model_id("openrouter/vendor/model:free").is_ok());
        assert!(validate_free_model_id("openrouter/vendor/model").is_err());
        assert!(validate_free_model_id("opencode/model-free").is_ok());
    }

    #[test]
    fn bonferroni_correction_scales_alpha_and_guards_input() {
        assert_eq!(bonferroni_alpha(0.05, 1), 0.05);
        assert!((bonferroni_alpha(0.05, 4) - 0.0125).abs() < 1e-12);
        assert_eq!(bonferroni_alpha(0.05, 0), 0.05);
        assert!((bonferroni_alpha(f64::NAN, 2) - 0.025).abs() < 1e-12);
        // A nominally significant p=0.03 survives alpha=0.05 but not the
        // four-comparison Bonferroni gate.
        assert_eq!(
            decide_verdict(Some(0.03), Some(0.4), ExpectedDirection::Higher, 0.05),
            ExperimentVerdict::Supported
        );
        assert_eq!(
            decide_verdict(
                Some(0.03),
                Some(0.4),
                ExpectedDirection::Higher,
                bonferroni_alpha(0.05, 4)
            ),
            ExperimentVerdict::Inconclusive
        );
    }

    #[test]
    fn fisher_exact_is_bounded_and_symmetric() {
        let p = fisher_exact_two_sided(8, 2, 1, 9);
        let reverse = fisher_exact_two_sided(1, 9, 8, 2);
        assert!((0.0..=1.0).contains(&p));
        assert!((p - reverse).abs() < 1e-10);
        assert!(p < 0.05);
    }

    #[test]
    fn experiment_cycle_ledger_roundtrips_and_rejects_duplicate_cycles() {
        let id = format!("test_{}", std::process::id());
        let _ = fs::remove_file(spec_path(&id).unwrap());
        let _ = fs::remove_file(cycle_log_path(&id).unwrap());
        let _ = fs::remove_file(results_path(&id).unwrap());

        let _spec = preregister(
            &id,
            "Candidate improves successful web searches",
            ExperimentMetric::SearchResults,
            ExpectedDirection::Higher,
            "openrouter/vendor/base:free",
            "openrouter/vendor/candidate:free",
        )
        .unwrap();
        let assignment = ExperimentAssignment {
            id: id.clone(),
            group: "baseline".into(),
            model_override: Some("openrouter/vendor/base:free".into()),
        };
        let metrics = CycleMetrics {
            cycle: 9,
            used_cloud: true,
            search_attempts: 1,
            completed_search_calls: 1,
            search_results: 2,
            fetch_attempts: 0,
            completed_fetch_calls: 0,
            fetched_pages: 0,
            accepted_quotes: 0,
            tool_errors: vec![],
            input_tokens: 100,
            output_tokens: 20,
            outcome: "unverified".into(),
            confidence: 0.55,
            experiment_id: id.clone(),
            experiment_group: "baseline".into(),
            model_id: "openrouter/vendor/base:free".into(),
        };
        record_cycle(&assignment, &metrics).unwrap();
        assert!(record_cycle(&assignment, &metrics).is_err());
        let recorded = read_cycle_log(&id).unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0], metrics);

        let _ = fs::remove_file(spec_path(&id).unwrap());
        let _ = fs::remove_file(cycle_log_path(&id).unwrap());
        let _ = fs::remove_file(results_path(&id).unwrap());
    }

    #[test]
    fn low_sample_experiment_is_inconclusive() {
        let spec = ExperimentSpec {
            id: "test".into(),
            hypothesis: "model b improves search".into(),
            metric: ExperimentMetric::SearchResults,
            expected_direction: ExpectedDirection::Higher,
            baseline_model: "openrouter/a:free".into(),
            candidate_model: "openrouter/b:free".into(),
            alpha: 0.05,
            min_samples_per_group: 5,
            registered_at_unix: 1,
        };
        let samples = vec![CycleMetrics {
            cycle: 1,
            used_cloud: true,
            search_attempts: 1,
            completed_search_calls: 1,
            search_results: 1,
            fetch_attempts: 0,
            completed_fetch_calls: 0,
            fetched_pages: 0,
            accepted_quotes: 0,
            tool_errors: vec![],
            input_tokens: 1,
            output_tokens: 1,
            outcome: "unverified".into(),
            confidence: 0.1,
            experiment_id: "test".into(),
            experiment_group: "baseline".into(),
            model_id: "openrouter/a:free".into(),
        }];
        let baseline = collect_group(&samples, &spec, "baseline", "openrouter/a:free");
        let candidate = collect_group(&samples, &spec, "candidate", "openrouter/b:free");
        assert_eq!(baseline.samples, 1);
        assert_eq!(candidate.samples, 0);
        assert_eq!(baseline.success_rate, Some(1.0));
        assert_eq!(candidate.success_rate, None);
    }
}
