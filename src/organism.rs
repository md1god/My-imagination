//! Persistent research runtime with embedded skills, explicit self-model and bounded autonomy.
//! This is an operational architecture, not evidence of subjective consciousness.
use crate::brain::Brain;
use crate::gateway::RunBudget;
use crate::global_workspace::{self, WorkspaceDecision};
use crate::self_model::{CapabilitySummary, CycleMetrics, PerformanceSelfModel};
use crate::semantic_memory::{KnowledgeKind, SemanticMemory, VerificationStatus};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const ROOT: &str = "organism";
const STATE_PATH: &str = "organism/state.json";
const STATE_BAK_PATH: &str = "organism/state.json.bak";
const EPISODES_PATH: &str = "organism/episodes.jsonl";
const KNOWLEDGE_PATH: &str = "organism/knowledge.jsonl";
const KNOWLEDGE_BAK_PATH: &str = "organism/knowledge.jsonl.bak";
const WORKSPACE_PATH: &str = "organism/workspace.jsonl";
const SELF_MODEL_PATH: &str = "organism/self_model.json";
const PREDICTION_PATH: &str = "organism/predictions.jsonl";
const SELF_MODEL_BAK_PATH: &str = "organism/self_model.json.bak";
const REPORT_PATH: &str = "organism/research_report.json";
const CORRECTIONS_PATH: &str = "organism/corrections.json";
const MAX_CYCLES_PER_RUN: usize = 5;
const CORE_SKILLS: &str = include_str!("../skills/CORE_SKILLS.md");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: String,
    pub description: String,
    pub priority: u8,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganismState {
    pub name: String,
    pub created_at_unix: u64,
    pub cycles: u64,
    pub curiosity: f32,
    pub integrity_score: f32,
    pub current_goal: usize,
    pub goals: Vec<Goal>,
    pub last_reflection: String,
    pub operating_limits: Vec<String>,
    /// Last discovery question asked (prevents thoughtless repetition).
    #[serde(default)]
    pub last_discovery_question: String,
    /// Day bucket (`day-<unix_days>`) for the daily token budget.
    #[serde(default)]
    pub day_key: String,
    #[serde(default)]
    pub day_tokens_used: u64,
    #[serde(default)]
    pub total_tokens_used: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Episode {
    pub timestamp_unix: u64,
    pub cycle: u64,
    pub kind: String,
    pub goal: String,
    pub observation: String,
    pub reflection: String,
    pub queries: Vec<String>,
    pub provenance_note: String,
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Default for OrganismState {
    fn default() -> Self {
        Self {
            name: "MD1RoBoTs".into(),
            created_at_unix: now(),
            cycles: 0,
            curiosity: 0.7,
            integrity_score: 1.0,
            current_goal: 0,
            goals: vec![
                Goal {
                    id: "G-001".into(),
                    description: "تعلم موضوع علمي جديد والتحقق من حدود المعرفة المتاحة".into(),
                    priority: 10,
                    completed: false,
                },
                Goal {
                    id: "G-002".into(),
                    description: "مراجعة فرضية سابقة ومحاولة العثور على تفسير مضاد".into(),
                    priority: 8,
                    completed: false,
                },
                Goal {
                    id: "G-003".into(),
                    description: "تحسين جودة الذاكرة والتوثيق دون تعديل الشيفرة ذاتيًا".into(),
                    priority: 6,
                    completed: false,
                },
            ],
            last_reflection: "لم تبدأ دورة تشغيل بعد.".into(),
            last_discovery_question: String::new(),
            day_key: String::new(),
            day_tokens_used: 0,
            total_tokens_used: 0,
            operating_limits: vec![
                "لا تدّع امتلاك تجربة شعورية أو وعي مثبت.".into(),
                "لا تعدّل الشيفرة أو أوزان النموذج ذاتيًا.".into(),
                "لا تنفذ أفعالًا خارجية أو عالية التأثير دون موافقة بشرية.".into(),
                "ميّز دائمًا بين الملاحظة والاستنتاج والفرضية.".into(),
                "احتفظ بسجل قابل للمراجعة لكل دورة.".into(),
            ],
        }
    }
}

impl OrganismState {
    pub fn load() -> Result<Self, String> {
        Self::load_from(Path::new(STATE_PATH), Path::new(STATE_BAK_PATH))
    }

    /// Loads state with corruption recovery:
    /// 1. parse the main file if present;
    /// 2. if it is corrupt, fall back to the last known-good `.bak` copy and
    ///    restore it over the main file;
    /// 3. if neither exists, create and save a fresh default state;
    /// 4. if the main file is corrupt and no valid backup exists, fail loudly
    ///    instead of silently discarding history.
    fn load_from(state_path: &Path, bak_path: &Path) -> Result<Self, String> {
        if let Some(parent) = state_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if state_path.exists() {
            let raw = fs::read_to_string(state_path).map_err(|e| e.to_string())?;
            match serde_json::from_str::<Self>(&raw) {
                Ok(state) => return Ok(state),
                Err(parse_error) => {
                    if bak_path.exists() {
                        if let Ok(bak_raw) = fs::read_to_string(bak_path) {
                            if let Ok(state) = serde_json::from_str::<Self>(&bak_raw) {
                                eprintln!(
                                    "تحذير: ملف الحالة الرئيسي تالف ({parse_error})؛ استُعيدت آخر حالة سليمة من النسخة الاحتياطية."
                                );
                                fs::write(state_path, bak_raw).map_err(|e| e.to_string())?;
                                return Ok(state);
                            }
                        }
                    }
                    return Err(format!(
                        "ملف حالة الكيان غير صالح ولا توجد نسخة احتياطية سليمة: {parse_error}"
                    ));
                }
            }
        }
        if bak_path.exists() {
            if let Ok(bak_raw) = fs::read_to_string(bak_path) {
                if let Ok(state) = serde_json::from_str::<Self>(&bak_raw) {
                    fs::write(state_path, bak_raw).map_err(|e| e.to_string())?;
                    return Ok(state);
                }
            }
        }
        let state = Self::default();
        state.save_to(state_path, bak_path)?;
        Ok(state)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(Path::new(STATE_PATH), Path::new(STATE_BAK_PATH))
    }

    /// Atomic save: keep the previous good state as `.bak`, write to a temp
    /// file, then rename over the main file.
    fn save_to(&self, state_path: &Path, bak_path: &Path) -> Result<(), String> {
        if let Some(parent) = state_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if state_path.exists() {
            // Best effort: a failed backup must not block saving new state,
            // but a successful one is what makes corruption recovery possible.
            let _ = fs::copy(state_path, bak_path);
        }
        let tmp: PathBuf = format!("{}.tmp", state_path.display()).into();
        let raw = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, raw).map_err(|e| e.to_string())?;
        fs::rename(&tmp, state_path).map_err(|e| e.to_string())
    }

    fn active_goal(&self) -> Option<&Goal> {
        self.goals
            .iter()
            .filter(|g| !g.completed)
            .max_by_key(|g| g.priority)
    }
}

/// Stable identity of an episode for duplicate detection. The timestamp is
/// deliberately excluded: re-running the same cycle with the same content
/// must not append a second copy (this bounds log growth across scheduled runs).
fn episode_key(
    cycle: u64,
    kind: &str,
    goal: &str,
    observation: &str,
    queries: &[String],
) -> String {
    format!(
        "{cycle}\u{1f}{kind}\u{1f}{goal}\u{1f}{observation}\u{1f}{}",
        queries.join("\u{1f}")
    )
}

fn contains_episode(path: &Path, key: &str) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    raw.lines().any(|line| {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            return false;
        };
        let kind = value["kind"].as_str().unwrap_or_default();
        let goal = value["goal"].as_str().unwrap_or_default();
        let observation = value["observation"].as_str().unwrap_or_default();
        let queries: Vec<String> = value["queries"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let cycle = value["cycle"].as_u64().unwrap_or_default();
        episode_key(cycle, kind, goal, observation, &queries) == key
    })
}

/// Appends one episode unless an identical episode (same kind/goal/content)
/// is already recorded. This is episodic-log deduplication only; it is not a
/// semantic/vector memory, which does not exist in this codebase yet.
pub fn append_episode(episode: &Episode) -> Result<(), String> {
    append_episode_at(Path::new(EPISODES_PATH), episode)
}

/// Append-to-path variant used by `append_episode`; separated so tests can
/// exercise the exact duplicate-suppression branch (the duplicate-offline
/// fallback) against a temporary ledger instead of the real one.
fn append_episode_at(path: &Path, episode: &Episode) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let key = episode_key(
        episode.cycle,
        &episode.kind,
        &episode.goal,
        &episode.observation,
        &episode.queries,
    );
    if contains_episode(path, &key) {
        println!(
            "تخطي حلقة مكررة (نفس المحتوى مسجل مسبقًا): kind={}",
            episode.kind
        );
        return Ok(());
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, episode).map_err(|e| e.to_string())?;
    writeln!(file).map_err(|e| e.to_string())
}

pub fn status() -> Result<(), String> {
    let state = OrganismState::load()?;
    println!("الكيان: {}", state.name);
    println!("دورات التشغيل المسجلة: {}", state.cycles);
    println!(
        "حقل الفضول القديم (غير مستخدم كمقياس أداء): {:.2}",
        state.curiosity
    );
    println!(
        "حقل السلامة القديم (ليس مقياسًا تجريبيًا): {:.2}",
        state.integrity_score
    );
    println!(
        "الهدف الحالي: {}",
        state
            .active_goal()
            .map(|g| g.description.as_str())
            .unwrap_or("لا يوجد هدف نشط")
    );
    println!("آخر مراجعة ذاتية: {}", state.last_reflection);
    match SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH) {
        Ok(memory) => {
            let stats = memory.stats();
            println!(
                "الذاكرة الدلالية: {} سجلًا ({} موثقة المصدر، {} سؤالًا مفتوحًا، {} زوج تعارض)؛ أسطر تالفة متخطاة: {}",
                stats.total_records,
                stats.sourced_records,
                stats.open_questions,
                stats.contradiction_pairs,
                memory.skipped_lines()
            );
        }
        Err(e) => println!("الذاكرة الدلالية: تعذر التحميل ({e})"),
    }
    println!(
        "آخر سؤال استكشافي: {}",
        if state.last_discovery_question.is_empty() {
            "لا يوجد بعد"
        } else {
            &state.last_discovery_question
        }
    );
    println!(
        "رموز النموذج اليوم: {} (الإجمالي: {})",
        state.day_tokens_used, state.total_tokens_used
    );
    match PerformanceSelfModel::load_recovering(SELF_MODEL_PATH, SELF_MODEL_BAK_PATH) {
        Ok(model) => print_self_model_summary(model.summary()),
        Err(error) => println!("self-model: تعذر التحميل ({error})"),
    }
    match crate::prediction::load(PREDICTION_PATH) {
        Ok(records) => match crate::prediction::summarize(&records) {
            Some(score) => println!(
                "Prediction error (cloud cycles): n={} brier={:.3} (constant-0.5 baseline {:.2}) skill={:+.3}؛ مؤشر معايرة تشغيلي لمتنبئ بسيط وليس دليلًا على وعي.",
                score.samples, score.brier, score.baseline_brier, score.skill
            ),
            None => println!("Prediction error: لا توجد دورات سحابية مسجلة بعد"),
        },
        Err(error) => println!("Prediction error: تعذر التحميل ({error})"),
    }
    if let Ok(Some(workspace)) = global_workspace::latest(WORKSPACE_PATH) {
        println!(
            "Global Workspace: {} (salience {:.3})؛ broadcast councils {:?}",
            workspace.selected.kind.label_ar(),
            workspace.selected.salience,
            workspace.broadcast_to_councils
        );
    }
    println!("هذه مؤشرات أداء تشغيلية وليست قياسًا للوعي أو الشعور.");
    Ok(())
}

fn print_self_model_summary(summary: &CapabilitySummary) {
    println!(
        "Performance self-model: cycles={} cloud_cycles={} searches={}/{} fetches={}/{} results={} pages={} accepted_quotes={} unverified_rate={:?}",
        summary.cycles,
        summary.cloud_cycles,
        summary.completed_search_calls,
        summary.search_attempts,
        summary.completed_fetch_calls,
        summary.fetch_attempts,
        summary.search_results,
        summary.fetched_pages,
        summary.accepted_quotes,
        summary.unverified_rate
    );
    println!(
        "Tool success rates: search={:?}, fetch={:?}; tokens input={} output={}; tool errors={}",
        summary.search_success_rate,
        summary.fetch_success_rate,
        summary.input_tokens,
        summary.output_tokens,
        summary.classified_tool_errors.values().sum::<u64>()
    );
}

/// Build an evidence-linked research report from current semantic memory.
/// Pure/deterministic over the loaded memory: counts by kind and
/// verification status plus the sourced-record index. Presence of a
/// source URL is provenance metadata only, not truth verification.
pub fn build_report(memory: &SemanticMemory) -> serde_json::Value {
    let stats = memory.stats();
    let mut by_kind = serde_json::Map::new();
    let mut by_status = serde_json::Map::new();
    for (label, count) in [
        ("fact", 0usize),
        ("discovery", 0),
        ("hypothesis", 0),
        ("question", 0),
        ("inference", 0),
        ("opinion", 0),
    ] {
        by_kind.insert(label.to_string(), serde_json::json!(count));
    }
    for (label, count) in [
        ("supported", 0usize),
        ("partially_supported", 0),
        ("refuted", 0),
        ("inconclusive", 0),
        ("unverified", 0),
    ] {
        by_status.insert(label.to_string(), serde_json::json!(count));
    }
    let mut sourced_records = Vec::new();
    for record in memory.all() {
        let kind_key = kind_label(record.kind).to_string();
        let next = by_kind
            .get(&kind_key)
            .and_then(|value| value.as_u64())
            .unwrap_or(0)
            + 1;
        by_kind.insert(kind_key, serde_json::json!(next));
        let status_key = status_label(record.verification_status).to_string();
        let next = by_status
            .get(&status_key)
            .and_then(|value| value.as_u64())
            .unwrap_or(0)
            + 1;
        by_status.insert(status_key, serde_json::json!(next));
        if record.has_source() {
            sourced_records.push(serde_json::json!({
                "id": record.id,
                "kind": kind_label(record.kind),
                "verification_status": status_label(record.verification_status),
                "source": record.source,
                "source_url": record.source_url,
                "confidence": record.confidence,
                "evidence_items": record.evidence.len(),
                "contradicts": record.contradicts,
            }));
        }
    }
    serde_json::json!({
        "generated_at_unix": now(),
        "total_records": stats.total_records,
        "sourced_records": stats.sourced_records,
        "unsourced_ratio": stats.unsourced_ratio,
        "open_questions": stats.open_questions,
        "open_question_texts": memory.open_questions(),
        "contradiction_pairs": stats.contradiction_pairs,
        "supported": stats.supported,
        "refuted": stats.refuted,
        "by_kind": by_kind,
        "by_verification_status": by_status,
        "sourced_record_index": sourced_records,
        "note": "Derived evidence-linked index from lexical semantic memory. A listed source is provenance metadata, not proof that the claim is true.",
    })
}

/// Generate `organism/research_report.json` from the persisted semantic
/// memory and print a compact summary. The report is derived output and
/// can be regenerated at any time from `knowledge.jsonl`.
pub fn report() -> Result<(), String> {
    let memory = SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH)?;
    let value = build_report(&memory);
    fs::create_dir_all(ROOT).map_err(|e| e.to_string())?;
    fs::write(
        REPORT_PATH,
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Research report: records={} sourced={} open_questions={} contradictions={} supported={} refuted={}",
        value["total_records"],
        value["sourced_records"],
        value["open_questions"],
        value["contradiction_pairs"],
        value["supported"],
        value["refuted"]
    );
    println!("log: {REPORT_PATH}");
    Ok(())
}

fn kind_label(kind: KnowledgeKind) -> &'static str {
    match kind {
        KnowledgeKind::Fact => "fact",
        KnowledgeKind::Discovery => "discovery",
        KnowledgeKind::Hypothesis => "hypothesis",
        KnowledgeKind::Question => "question",
        KnowledgeKind::Inference => "inference",
        KnowledgeKind::Opinion => "opinion",
    }
}

fn status_label(status: VerificationStatus) -> &'static str {
    match status {
        VerificationStatus::Supported => "supported",
        VerificationStatus::PartiallySupported => "partially_supported",
        VerificationStatus::Refuted => "refuted",
        VerificationStatus::Inconclusive => "inconclusive",
        VerificationStatus::Unverified => "unverified",
    }
}

/// Derived correction dataset: for every explicit contradiction link, pair
/// the older and newer record with both claims and their provenance.
/// Recency orders the pair for review; it never marks the newer claim true,
/// and no record is modified or resolved by this export.
pub fn build_corrections(memory: &SemanticMemory) -> serde_json::Value {
    let mut pairs = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for record in memory.all() {
        for other_id in &record.contradicts {
            let other = match memory.get(other_id) {
                Some(other) => other,
                None => continue,
            };
            let mut ids = [record.id.clone(), other.id.clone()];
            ids.sort();
            if !seen.insert(format!("{}|{}", ids[0], ids[1])) {
                continue;
            }
            // Linking a contradiction updates both records' updated_at, so
            // creation time orders the pair first; updated_at and id break ties.
            let order_key = |row: &crate::semantic_memory::KnowledgeRecord| {
                (row.created_at, row.updated_at, row.id.clone())
            };
            let (older, newer) = if order_key(record) <= order_key(other) {
                (record, other)
            } else {
                (other, record)
            };
            let side = |row: &crate::semantic_memory::KnowledgeRecord| {
                serde_json::json!({
                    "id": row.id,
                    "claim": row.claim,
                    "kind": kind_label(row.kind),
                    "verification_status": status_label(row.verification_status),
                    "source": row.source,
                    "source_url": row.source_url,
                    "confidence": row.confidence,
                    "updated_at": row.updated_at,
                })
            };
            pairs.push(serde_json::json!({
                "superseded_id": older.id,
                "superseding_id": newer.id,
                "equal_timestamp": older.updated_at == newer.updated_at,
                "provenance_complete": older.has_source() && newer.has_source(),
                "superseded": side(older),
                "superseding": side(newer),
            }));
        }
    }
    let with_provenance = pairs
        .iter()
        .filter(|pair| pair["provenance_complete"].as_bool().unwrap_or(false))
        .count();
    let equal_timestamps = pairs
        .iter()
        .filter(|pair| pair["equal_timestamp"].as_bool().unwrap_or(false))
        .count();
    serde_json::json!({
        "generated_at_unix": now(),
        "pairs": pairs.len(),
        "with_provenance": with_provenance,
        "equal_timestamps": equal_timestamps,
        "corrections": pairs,
        "note": "Derived from explicit contradiction links in semantic memory. The newer record is not automatically correct; no record is modified, resolved or deleted. Provenance presence is metadata, not source reliability or truth.",
    })
}

/// Generate `organism/corrections.json` from persisted semantic memory and
/// print a compact summary. Derived output: regenerate any time.
pub fn corrections() -> Result<(), String> {
    let memory = SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH)?;
    let value = build_corrections(&memory);
    fs::create_dir_all(ROOT).map_err(|e| e.to_string())?;
    fs::write(
        CORRECTIONS_PATH,
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Corrections: pairs={} with_provenance={} equal_timestamps={}",
        value["pairs"], value["with_provenance"], value["equal_timestamps"]
    );
    println!("log: {CORRECTIONS_PATH}");
    Ok(())
}

/// Assemble the health value from already-performed load checks.
/// `healthy` is true only when every persisted component loaded.
pub fn build_health(
    state_cycles: Option<u64>,
    memory_records: Option<usize>,
    self_model_cycles: Option<u64>,
    prediction_samples: Option<usize>,
    workspace_present: Option<bool>,
) -> serde_json::Value {
    let checks = serde_json::json!({
        "state": state_cycles.is_some(),
        "semantic_memory": memory_records.is_some(),
        "self_model": self_model_cycles.is_some(),
        "prediction_ledger": prediction_samples.is_some(),
        "global_workspace": workspace_present.is_some(),
    });
    let healthy = checks
        .as_object()
        .map(|map| map.values().all(|value| value.as_bool().unwrap_or(false)))
        .unwrap_or(false);
    serde_json::json!({
        "generated_at_unix": now(),
        "healthy": healthy,
        "checks": checks,
        "state_cycles": state_cycles,
        "memory_records": memory_records,
        "self_model_cycles": self_model_cycles,
        "prediction_samples": prediction_samples,
        "workspace_decision_present": workspace_present,
        "note": "Load/health indicators only; a healthy result proves files parse, not that model output is correct or conscious.",
    })
}

/// Print load/health status for persisted organism components. Read-only:
/// corrupt components are reported as failed checks instead of aborting
/// the whole report, and the command exits non-zero when unhealthy.
pub fn health() -> Result<(), String> {
    let state = OrganismState::load();
    let memory = SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH);
    let self_model = PerformanceSelfModel::load_recovering(SELF_MODEL_PATH, SELF_MODEL_BAK_PATH);
    let predictions = crate::prediction::load(PREDICTION_PATH);
    let workspace = global_workspace::latest(WORKSPACE_PATH);
    let value = build_health(
        state.as_ref().ok().map(|state| state.cycles),
        memory.as_ref().ok().map(|memory| memory.len()),
        self_model.as_ref().ok().map(|model| model.summary().cycles),
        predictions.as_ref().ok().map(|records| records.len()),
        workspace.as_ref().ok().map(|latest| latest.is_some()),
    );
    println!(
        "Organism health: {}",
        serde_json::to_string(&value).unwrap_or_default()
    );
    if value["healthy"].as_bool().unwrap_or(false) {
        Ok(())
    } else {
        Err("one or more organism components failed health checks".into())
    }
}

pub fn reflect() -> Result<(), String> {
    let mut state = OrganismState::load()?;
    let goal = state
        .active_goal()
        .map(|g| g.description.clone())
        .unwrap_or_else(|| "اقتراح هدف بحثي جديد يحتاج موافقة المستخدم".into());
    let record_count = if Path::new(EPISODES_PATH).exists() {
        fs::read_to_string(EPISODES_PATH)
            .map(|s| s.lines().count())
            .unwrap_or(0)
    } else {
        0
    };
    let reflection = format!(
        "راجعت {} حلقة ذاكرة. الهدف النشط: {}. لا أملك في هذه الدورة دليلًا على أنني أمتلك خبرة ذاتية؛ ما أستطيع فحصه هو حالة البرنامج وسجلاته. الخطوة التالية: جمع ملاحظة قابلة للتحقق ثم اختبار تفسير بديل.",
        record_count, goal
    );
    state.last_reflection = reflection.clone();
    // Legacy integrity_score is intentionally not auto-updated: a count of
    // configured limits is not a measured integrity/performance indicator.
    state.save()?;
    append_episode(&Episode {
        timestamp_unix: now(),
        cycle: state.cycles,
        kind: "reflection".into(),
        goal,
        observation: format!("عدد الحلقات السابقة: {record_count}"),
        reflection,
        queries: vec![],
        provenance_note: "مراجعة داخلية لسجلات البرنامج؛ ليست ملاحظة عن تجربة شعورية.".into(),
    })?;
    println!("اكتملت المراجعة وحُفظت في {EPISODES_PATH}");
    println!("{}", state.last_reflection);
    Ok(())
}

/// One bounded discovery cycle: restore state and semantic memory, run the
/// discovery engine (cloud-backed when a gateway key is configured and the
/// daily budget allows, otherwise an explicit offline discovery pass),
/// persist memory and state atomically, and record a detailed episode.
pub fn cycle() -> Result<(), String> {
    let mut state = OrganismState::load()?;
    let goal = state
        .active_goal()
        .map(|g| g.description.clone())
        .ok_or_else(|| "لا توجد أهداف نشطة. أضف هدفًا بمراجعة بشرية.".to_string())?;
    let ts = now();

    // Daily token-budget rollover (day bucket derived from the unix clock).
    let today_key = format!("day-{}", ts / 86_400);
    if state.day_key != today_key {
        state.day_key = today_key;
        state.day_tokens_used = 0;
    }

    // Semantic memory: back up the last written log, then load with recovery.
    let mut memory = SemanticMemory::load_recovering(KNOWLEDGE_PATH, KNOWLEDGE_BAK_PATH)?;
    let _ = memory.backup();

    // Compete for attention before research; broadcast is logical council routing only.
    let next_cycle = state.cycles.saturating_add(1);
    let workspace = global_workspace::compete(next_cycle, &goal, &memory, ts);
    let workspace_skills = format!("{}\n\n{}", CORE_SKILLS, workspace.prompt_context());
    workspace.append(WORKSPACE_PATH)?;

    // Load measured runtime history with backup recovery.
    let mut self_model =
        PerformanceSelfModel::load_recovering(SELF_MODEL_PATH, SELF_MODEL_BAK_PATH)?;

    // Forecast the measurable outcome of this cycle from recorded history
    // before any provider call; scored only if the cycle really uses the cloud.
    let quote_history: Vec<bool> = self_model
        .recent
        .iter()
        .filter(|item| item.used_cloud)
        .map(|item| item.accepted_quotes > 0)
        .collect();
    let predicted_quote_probability = crate::prediction::predict(&quote_history);

    // Cloud is used only when credentials exist AND the budget allows it.
    // Invalid configuration (e.g. unknown provider) still fails loudly.
    let budget = RunBudget::from_env();
    let experiment_assignment = crate::experiment::assignment_from_env()?;
    let configured = Brain::try_new_with_model_override(
        experiment_assignment
            .as_ref()
            .and_then(|assignment| assignment.model_override.as_deref()),
    )?;
    let brain = match configured {
        Some(brain) if budget.cloud_allowed(state.day_tokens_used) => Some(brain),
        Some(_) => {
            eprintln!(
                "ميزانية رموز اليوم مستنفدة أو معطلة (MD1_DAILY_TOKEN_BUDGET={})؛ تُنفذ دورة محلية دون استدعاء سحابي.",
                budget.daily_token_budget
            );
            None
        }
        None => None,
    };

    let report = crate::discovery::explore(
        &mut memory,
        brain.as_ref(),
        &goal,
        &state.last_discovery_question,
        &workspace_skills,
        budget.searches_per_cycle,
        ts,
    )?;

    if report.used_cloud {
        let spent = report
            .input_tokens
            .unwrap_or_default()
            .saturating_add(report.output_tokens.unwrap_or_default());
        state.day_tokens_used = state.day_tokens_used.saturating_add(spent);
        state.total_tokens_used = state.total_tokens_used.saturating_add(spent);
    }

    let cycle_metrics = CycleMetrics {
        cycle: next_cycle,
        used_cloud: report.used_cloud,
        search_attempts: report.search_attempts,
        completed_search_calls: report.completed_search_calls,
        search_results: report.search_result_count as u32,
        fetch_attempts: report.fetch_attempts,
        completed_fetch_calls: report.completed_fetch_calls,
        fetched_pages: report.fetched_page_count as u32,
        accepted_quotes: (report.support_count + report.counter_count) as u32,
        tool_errors: report.tool_errors.clone(),
        input_tokens: report.input_tokens.unwrap_or_default(),
        output_tokens: report.output_tokens.unwrap_or_default(),
        outcome: report.outcome.label().to_string(),
        confidence: report.confidence,
        experiment_id: experiment_assignment
            .as_ref()
            .map(|assignment| assignment.id.clone())
            .unwrap_or_default(),
        experiment_group: experiment_assignment
            .as_ref()
            .map(|assignment| assignment.group.clone())
            .unwrap_or_default(),
        model_id: experiment_assignment
            .as_ref()
            .and_then(|assignment| assignment.model_override.clone())
            .unwrap_or_default(),
    };
    if let Some(assignment) = &experiment_assignment {
        crate::experiment::record_cycle(assignment, &cycle_metrics)?;
    }
    let scored_outcome = cycle_metrics.accepted_quotes > 0;
    self_model.record_cycle(cycle_metrics)?;
    self_model.save_atomic(SELF_MODEL_PATH, SELF_MODEL_BAK_PATH)?;
    if report.used_cloud {
        // Telemetry must never abort a cycle after the self-model was saved.
        if let Err(error) = crate::prediction::append(
            PREDICTION_PATH,
            &crate::prediction::PredictionRecord {
                cycle: next_cycle,
                predicted: predicted_quote_probability,
                outcome: scored_outcome,
                history_len: quote_history.len() as u32,
            },
        ) {
            eprintln!("warning: prediction ledger not updated: {error}");
        }
    }

    state.cycles = next_cycle;
    // Do not increase the legacy curiosity field without a behavioral measure.
    state.last_discovery_question = report.question.clone();
    state.last_reflection = format!(
        "اكتملت دورة {} بنتيجة {} (ثقة {:.2})؛ أدلة مؤيدة {} / معارضة {}؛ تركيز مساحة العمل: {} (salience {:.3})؛ سؤال: {}",
        state.cycles,
        report.outcome.label(),
        report.confidence,
        report.support_count,
        report.counter_count,
        workspace.selected.kind.label_ar(),
        workspace.selected.salience,
        report.question
    );
    state.save()?;

    let kind = if report.used_cloud {
        "discovery"
    } else {
        "offline-discovery"
    };
    let experiment_note = experiment_assignment
        .as_ref()
        .map(|assignment| {
            format!(
                "\nExperiment: id={} group={} model={}",
                assignment.id,
                assignment.group,
                assignment
                    .model_override
                    .as_deref()
                    .unwrap_or("unspecified")
            )
        })
        .unwrap_or_default();
    let observation = format!(
        "سؤال: {}\nفرضية: {}\nنتيجة: {}\nتعليل: {}\nتفسيرات بديلة: {}{}",
        report.question,
        report.hypothesis_claim,
        report.outcome.label(),
        report.rationale.join(" | "),
        report.alternative_explanations.join(" | "),
        experiment_note
    );
    let tool_telemetry = format!(
        "بحث: محاولات={}، عمليات مكتملة={}، نتائج={}؛ جلب: محاولات={}، عمليات مكتملة={}، صفحات={}؛ أخطاء أدوات={:?}.",
        report.search_attempts,
        report.completed_search_calls,
        report.search_result_count,
        report.fetch_attempts,
        report.completed_fetch_calls,
        report.fetched_page_count,
        report.tool_errors
    );
    let provenance_note = if report.used_cloud {
        format!(
            "استكشاف عبر مزود سحابي (رموز مدخلة={:?}، مخرجة={:?})؛ {tool_telemetry} {} الاقتباسات المقبولة محفوظة فقط عند التطابق الحرفي مع نص الصفحة.",
            report.input_tokens, report.output_tokens, report.evidence_filter_diagnostics
        )
    } else {
        format!("استكشاف محلي دون API؛ لا مصادر خارجية جُمعت ولا نتائج مختلقة. {tool_telemetry}")
    };
    append_episode(&Episode {
        timestamp_unix: ts,
        cycle: state.cycles,
        kind: kind.into(),
        goal,
        observation: format!(
            "{}\nGlobal Workspace focus: {} (salience {:.3})",
            observation, workspace.selected.content, workspace.selected.salience
        ),
        reflection: state.last_reflection.clone(),
        queries: report.search_queries.clone(),
        provenance_note: if report.search_result_count > 0 {
            format!(
                "{provenance_note} نتائج البحث: {}؛ الصفحات المسترجعة: {}؛ لا تُقبل الأدلة إلا باقتباس مطابق للنص المسترجع.",
                report.search_result_count,
                report.fetched_page_count
            )
        } else {
            provenance_note
        },
    })?;

    println!(
        "اكتملت دورة الاستكشاف {} ({}) وحُفظت الذاكرة في {KNOWLEDGE_PATH} و{EPISODES_PATH}",
        state.cycles,
        report.outcome.label()
    );
    println!("سؤال: {}", report.question);
    println!("فرضية: {}", report.hypothesis_claim);
    println!(
        "مساحة العمل: {} — {:.3}؛ البث المنطقي للمجالس {:?}",
        workspace.selected.kind.label_ar(),
        workspace.selected.salience,
        workspace.broadcast_to_councils
    );
    for line in &report.rationale {
        println!("- {line}");
    }
    Ok(())
}

pub fn run(cycles: usize) -> Result<(), String> {
    if cycles == 0 || cycles > MAX_CYCLES_PER_RUN {
        return Err(format!(
            "عدد الدورات يجب أن يكون بين 1 و{MAX_CYCLES_PER_RUN} حفاظًا على حدود التشغيل."
        ));
    }
    for index in 0..cycles {
        println!("\n=== دورة الكيان {}/{} ===", index + 1, cycles);
        cycle()?;
        reflect()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_bounded_goals_and_safety_limits() {
        let state = OrganismState::default();
        assert!(!state.goals.is_empty());
        assert!(state.goals.iter().all(|g| g.priority <= 10));
        assert!(state
            .operating_limits
            .iter()
            .any(|x| x.contains("موافقة بشرية")));
        assert!(state.operating_limits.iter().any(|x| x.contains("وعي")));
    }

    #[test]
    fn active_goal_selects_highest_priority_uncompleted_goal() {
        let state = OrganismState::default();
        assert_eq!(state.active_goal().unwrap().id, "G-001");
    }

    #[test]
    fn embedded_skills_are_present_in_binary() {
        assert!(CORE_SKILLS.contains("Falsification"));
        assert!(CORE_SKILLS.contains("Memory discipline"));
        assert!(CORE_SKILLS.contains("Required research report"));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "md1-organism-test-{}-{tag}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn state_roundtrip_and_backup_recovery_after_corruption() {
        let dir = temp_dir("recovery");
        let state_path = dir.join("state.json");
        let bak_path = dir.join("state.json.bak");

        let mut state = OrganismState::default();
        state.cycles = 7;
        state.save_to(&state_path, &bak_path).unwrap();

        // Second save creates state.json.bak from the cycles=7 file.
        state.cycles = 8;
        state.save_to(&state_path, &bak_path).unwrap();

        let loaded = OrganismState::load_from(&state_path, &bak_path).unwrap();
        assert_eq!(loaded.cycles, 8);

        // Corrupt the main file: recovery must fall back to the backup (7)
        // and restore a parseable main file.
        fs::write(&state_path, "this is not json").unwrap();
        let recovered = OrganismState::load_from(&state_path, &bak_path).unwrap();
        assert_eq!(recovered.cycles, 7);
        let restored_raw = fs::read_to_string(&state_path).unwrap();
        assert!(serde_json::from_str::<OrganismState>(&restored_raw).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_state_without_backup_fails_loudly() {
        let dir = temp_dir("corrupt-nobak");
        let state_path = dir.join("state.json");
        let bak_path = dir.join("state.json.bak");
        fs::write(&state_path, "{invalid").unwrap();
        assert!(OrganismState::load_from(&state_path, &bak_path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn episode_dedup_detects_identical_content_but_not_new_content() {
        let dir = temp_dir("dedup");
        let path = dir.join("episodes.jsonl");
        let episode = Episode {
            timestamp_unix: 1,
            cycle: 1,
            kind: "offline-check".into(),
            goal: "G".into(),
            observation: "same observation".into(),
            reflection: "r".into(),
            queries: vec!["q1".into()],
            provenance_note: "p".into(),
        };
        fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&episode).unwrap()),
        )
        .unwrap();

        let same_key = episode_key(
            episode.cycle,
            &episode.kind,
            &episode.goal,
            &episode.observation,
            &episode.queries,
        );
        assert!(contains_episode(&path, &same_key));

        // A later cycle with identical content is still a new episode.
        let next_cycle_key = episode_key(
            episode.cycle + 1,
            &episode.kind,
            &episode.goal,
            &episode.observation,
            &episode.queries,
        );
        assert!(!contains_episode(&path, &next_cycle_key));

        let different_key = episode_key(
            episode.cycle,
            &episode.kind,
            &episode.goal,
            "different observation",
            &episode.queries,
        );
        assert!(!contains_episode(&path, &different_key));

        // Missing file is simply "not contained", never an error.
        assert!(!contains_episode(&dir.join("missing.jsonl"), &same_key));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_offline_episode_append_is_suppressed() {
        // Regression for the duplicate-offline fallback: re-running the same
        // offline cycle must not append a second identical episode, even
        // when wall-clock timestamps differ. A new cycle number is a new
        // episode.
        let dir = temp_dir("dup-append");
        let path = dir.join("episodes.jsonl");
        let first = Episode {
            timestamp_unix: 100,
            cycle: 3,
            kind: "offline-discovery".into(),
            goal: "goal".into(),
            observation: "offline cycle completed".into(),
            reflection: "first".into(),
            queries: Vec::new(),
            provenance_note: "offline".into(),
        };
        append_episode_at(&path, &first).unwrap();

        let mut repeat = first.clone();
        repeat.timestamp_unix = 200;
        repeat.reflection = "retry with a later timestamp".into();
        append_episode_at(&path, &repeat).unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().count(), 1);

        let mut next_cycle = first;
        next_cycle.cycle = 4;
        next_cycle.timestamp_unix = 300;
        append_episode_at(&path, &next_cycle).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().count(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn research_report_indexes_sourced_records_and_open_questions() {
        use crate::semantic_memory::{KnowledgeDraft, KnowledgeKind, VerificationStatus};
        let dir = temp_dir("report");
        let path = dir.join("knowledge.jsonl");
        let mut memory = SemanticMemory::load(&path).unwrap();

        let mut sourced = KnowledgeDraft::sourced(
            KnowledgeKind::Fact,
            "sourced claim about probes",
            "Example Agency",
            "https://example.org/probes",
        );
        sourced.evidence = vec!["exact quotation from the page".into()];
        sourced.verification_status = VerificationStatus::PartiallySupported;
        memory.upsert(sourced, 10).unwrap();

        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Question, "open question about orbits?"),
                11,
            )
            .unwrap();

        let report = build_report(&memory);
        assert_eq!(report["total_records"], 2);
        assert_eq!(report["sourced_records"], 1);
        assert_eq!(report["by_verification_status"]["partially_supported"], 1);
        assert_eq!(report["by_verification_status"]["unverified"], 1);
        assert_eq!(report["by_kind"]["fact"], 1);
        assert_eq!(report["by_kind"]["question"], 1);
        let index = report["sourced_record_index"].as_array().unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(index[0]["source_url"], "https://example.org/probes");
        let questions = report["open_question_texts"].as_array().unwrap();
        assert!(questions
            .iter()
            .any(|q| q.as_str().unwrap_or_default().contains("orbits")));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrections_export_pairs_newer_record_as_superseding_with_provenance() {
        use crate::semantic_memory::{KnowledgeDraft, KnowledgeKind};
        let dir = temp_dir("corrections");
        let path = dir.join("knowledge.jsonl");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let older = memory
            .upsert(
                KnowledgeDraft::sourced(
                    KnowledgeKind::Fact,
                    "the orbital period is 10 days",
                    "Agency A",
                    "https://a.example/orbit",
                ),
                10,
            )
            .unwrap();
        let newer = memory
            .upsert(
                KnowledgeDraft::sourced(
                    KnowledgeKind::Fact,
                    "the orbital period is 12 days",
                    "Agency B",
                    "https://b.example/orbit",
                ),
                20,
            )
            .unwrap();
        memory.link_contradiction(&older, &newer, 21).unwrap();

        let value = build_corrections(&memory);
        assert_eq!(
            value["pairs"], 1,
            "one unordered pair, not two directed links"
        );
        assert_eq!(value["with_provenance"], 1);
        // link_contradiction rewrites both updated_at values, so the export
        // reports that honestly and orders the pair by creation time instead.
        assert_eq!(value["equal_timestamps"], 1);
        assert_eq!(value["corrections"][0]["superseded_id"], older);
        assert_eq!(value["corrections"][0]["superseding_id"], newer);
        assert_eq!(
            value["corrections"][0]["superseding"]["source_url"],
            "https://b.example/orbit"
        );
        // The export is read-only: both records remain, unchanged.
        assert_eq!(memory.len(), 2);

        let empty = build_corrections(&SemanticMemory::load(dir.join("empty.jsonl")).unwrap());
        assert_eq!(empty["pairs"], 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn health_value_requires_every_component() {
        let healthy = build_health(Some(3), Some(10), Some(3), Some(2), Some(true));
        assert_eq!(healthy["healthy"], true);
        assert_eq!(healthy["checks"]["state"], true);
        let degraded = build_health(Some(3), None, Some(3), Some(2), Some(false));
        assert_eq!(degraded["healthy"], false);
        assert_eq!(degraded["checks"]["semantic_memory"], false);
        // A present-but-empty workspace is still a successful load.
        let empty_workspace = build_health(Some(0), Some(0), Some(0), Some(0), Some(false));
        assert_eq!(empty_workspace["healthy"], true);
    }
}
