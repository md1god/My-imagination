//! Persistent semantic memory: an append-only JSONL knowledge log with a
//! derived in-memory index that can always be rebuilt from the log.
//!
//! Design decisions (honest scope):
//! - Storage is one JSONL file (`organism/knowledge.jsonl`). Every update
//!   appends a *new version* of a record; history is never erased, and the
//!   latest version per `id` is the current view.
//! - Retrieval is lexical (token overlap), not embeddings: there is no
//!   external vector database and no local model, by design.
//! - A claim without a source is stored, but it is labeled `unsourced`,
//!   its confidence is capped at 0.2, and it can never be recorded as
//!   supported. Evidence is required for any supported status.
//! - Corrupt lines are skipped on load (counted), and a `.bak` copy of the
//!   last written file supports recovery when the main file is unusable.

use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub const MAX_DISTINCT_RECORDS: usize = 5000;
pub const MAX_CLAIM_CHARS: usize = 2000;
pub const MAX_EVIDENCE_ITEMS: usize = 20;
pub const MAX_OPEN_QUESTIONS: usize = 10;
pub const UNSOURCED_SOURCE: &str = "unsourced";
pub const UNSOURCED_MAX_CONFIDENCE: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeKind {
    Fact,
    Discovery,
    Hypothesis,
    Question,
    Inference,
    Opinion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Supported,
    PartiallySupported,
    Refuted,
    Inconclusive,
    Unverified,
}

impl VerificationStatus {
    pub fn is_open(self) -> bool {
        matches!(
            self,
            Self::Unverified | Self::Inconclusive | Self::PartiallySupported
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnowledgeRecord {
    pub id: String,
    pub kind: KnowledgeKind,
    pub claim: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    pub confidence: f64,
    pub verification_status: VerificationStatus,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub related_ids: Vec<String>,
    #[serde(default)]
    pub contradicts: Vec<String>,
    #[serde(default)]
    pub open_questions: Vec<String>,
}

impl KnowledgeRecord {
    pub fn has_source(&self) -> bool {
        has_source(&self.source, &self.source_url)
    }
}

fn has_source(source: &str, source_url: &str) -> bool {
    let source = source.trim();
    (!source_url.trim().is_empty()) || (!source.is_empty() && source != UNSOURCED_SOURCE)
}

/// Input for [`SemanticMemory::upsert`]. Timestamps and ids are assigned by
/// the memory itself.
#[derive(Debug, Clone)]
pub struct KnowledgeDraft {
    pub kind: KnowledgeKind,
    pub claim: String,
    pub source: String,
    pub source_url: String,
    pub evidence: Vec<String>,
    pub confidence: f64,
    pub verification_status: VerificationStatus,
    pub related_ids: Vec<String>,
    pub contradicts: Vec<String>,
    pub open_questions: Vec<String>,
}

impl KnowledgeDraft {
    pub fn new(kind: KnowledgeKind, claim: impl Into<String>) -> Self {
        Self {
            kind,
            claim: claim.into(),
            source: String::new(),
            source_url: String::new(),
            evidence: Vec::new(),
            confidence: 0.0,
            verification_status: VerificationStatus::Unverified,
            related_ids: Vec::new(),
            contradicts: Vec::new(),
            open_questions: Vec::new(),
        }
    }

    pub fn sourced(
        kind: KnowledgeKind,
        claim: impl Into<String>,
        source: impl Into<String>,
        source_url: impl Into<String>,
    ) -> Self {
        let mut draft = Self::new(kind, claim);
        draft.source = source.into();
        draft.source_url = source_url.into();
        draft
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MemoryStats {
    pub total_records: usize,
    pub sourced_records: usize,
    pub unsourced_ratio: f64,
    pub open_questions: usize,
    pub contradiction_pairs: usize,
    pub supported: usize,
    pub refuted: usize,
}

pub struct SemanticMemory {
    path: PathBuf,
    records: HashMap<String, KnowledgeRecord>,
    order: Vec<String>,
    skipped_lines: usize,
}

/// Normalizes text for duplicate detection: lowercase, punctuation removed,
/// whitespace collapsed. Arabic letters are alphanumeric and preserved.
pub fn normalize_text(text: &str) -> String {
    let lowered = text.to_lowercase();
    let cleaned: String = lowered
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn token_set(text: &str) -> HashSet<String> {
    normalize_text(text)
        .split_whitespace()
        .filter(|t| t.chars().count() > 1)
        .map(str::to_string)
        .collect()
}

pub(crate) fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let intersection = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    intersection / union
}

fn short_hash(text: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:08x}", hasher.finish() & 0xffff_ffff)
}

impl SemanticMemory {
    /// Loads from `path` (missing file = empty memory). Malformed lines are
    /// skipped and counted in [`SemanticMemory::skipped_lines`]; the latest
    /// version per id wins without erasing file history.
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path = path.as_ref().to_path_buf();
        let mut memory = Self {
            path,
            records: HashMap::new(),
            order: Vec::new(),
            skipped_lines: 0,
        };
        if !memory.path.exists() {
            return Ok(memory);
        }
        let raw = fs::read_to_string(&memory.path).map_err(|e| e.to_string())?;
        for line in raw.lines() {
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<KnowledgeRecord>(line) {
                Ok(record) => memory.insert_loaded(record),
                Err(_) => memory.skipped_lines += 1,
            }
        }
        Ok(memory)
    }

    /// Loads the main file, falling back to `bak_path` when the main file
    /// yields no valid records despite being non-empty.
    pub fn load_recovering<P: AsRef<Path>>(path: P, bak_path: P) -> Result<Self, String> {
        let path = path.as_ref();
        let memory = Self::load(path)?;
        if !memory.records.is_empty() || !path.exists() {
            return Ok(memory);
        }
        let raw_len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if raw_len == 0 {
            return Ok(memory);
        }
        match Self::load(bak_path.as_ref()) {
            Ok(backup) if !backup.records.is_empty() => {
                eprintln!(
                    "تحذير: ملف الذاكرة الدلالية الأساسي غير قابل للقراءة ({} أسطر تالفة)؛ استُعيدت النسخة الاحتياطية.",
                    memory.skipped_lines
                );
                Ok(backup)
            }
            _ => Ok(memory),
        }
    }

    fn insert_loaded(&mut self, record: KnowledgeRecord) {
        if !self.records.contains_key(&record.id) {
            self.order.push(record.id.clone());
        }
        self.records.insert(record.id.clone(), record);
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn skipped_lines(&self) -> usize {
        self.skipped_lines
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&KnowledgeRecord> {
        self.records.get(id)
    }

    /// All current records sorted by creation time, then id.
    pub fn all(&self) -> Vec<&KnowledgeRecord> {
        let mut records: Vec<&KnowledgeRecord> = self.records.values().collect();
        records.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        records
    }

    /// Copies the main log to `<path>.bak` (best effort is caller's choice).
    pub fn backup(&self) -> Result<(), String> {
        if self.path.exists() {
            let bak: PathBuf = format!("{}.bak", self.path.display()).into();
            fs::copy(&self.path, bak).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn append_line(&self, record: &KnowledgeRecord) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| e.to_string())?;
        let line = serde_json::to_string(record).map_err(|e| e.to_string())?;
        writeln!(file, "{line}").map_err(|e| e.to_string())?;
        let _ = file.flush();
        let _ = file.sync_all();
        Ok(())
    }

    /// Links two records as contradicting each other by appending updated
    /// versions of both (history preserved in the log).
    pub fn link_contradiction(&mut self, a: &str, b: &str, now: u64) -> Result<(), String> {
        if a == b {
            return Err("لا يمكن لادعاء أن يناقض نفسه.".into());
        }
        let mut first = self
            .records
            .get(a)
            .cloned()
            .ok_or_else(|| format!("معرف غير موجود: {a}"))?;
        let mut second = self
            .records
            .get(b)
            .cloned()
            .ok_or_else(|| format!("معرف غير موجود: {b}"))?;
        push_unique(&mut first.contradicts, b);
        push_unique(&mut first.related_ids, b);
        push_unique(&mut second.contradicts, a);
        push_unique(&mut second.related_ids, a);
        first.updated_at = now;
        second.updated_at = now;
        self.append_line(&first)?;
        self.append_line(&second)?;
        self.insert_loaded(first);
        self.insert_loaded(second);
        Ok(())
    }

    /// Inserts or updates a knowledge draft.
    ///
    /// - Duplicate claims (after normalization) update the existing record
    ///   by appending a merged new version and return its id.
    /// - Unsourced drafts are labeled `unsourced`, confidence-capped, and
    ///   can never be `supported`/`partially_supported`.
    /// - Empty evidence likewise prevents any supported status.
    pub fn upsert(&mut self, draft: KnowledgeDraft, now: u64) -> Result<String, String> {
        validate_draft(&draft)?;
        let normalized = normalize_text(&draft.claim);
        let existing_id = self
            .records
            .values()
            .find(|r| normalize_text(&r.claim) == normalized)
            .map(|r| r.id.clone());

        let (mut record, is_new) = match &existing_id {
            Some(id) => {
                let mut record = self.records[id].clone();
                merge_draft(&mut record, &draft, now);
                (record, false)
            }
            None => {
                if self.records.len() >= MAX_DISTINCT_RECORDS {
                    return Err(format!(
                        "تجاوز حد الذاكرة الدلالية: {MAX_DISTINCT_RECORDS} سجلًا كحد أقصى."
                    ));
                }
                let mut id = format!("K-{now}-{}", short_hash(&normalized));
                let mut suffix = 2;
                while self.records.contains_key(&id) {
                    id = format!("K-{now}-{}-{suffix}", short_hash(&normalized));
                    suffix += 1;
                }
                (
                    KnowledgeRecord {
                        id,
                        kind: draft.kind,
                        claim: draft.claim.trim().to_string(),
                        source: draft.source.trim().to_string(),
                        source_url: draft.source_url.trim().to_string(),
                        evidence: dedup_strings(&draft.evidence),
                        confidence: sanitize_confidence(draft.confidence),
                        verification_status: draft.verification_status,
                        created_at: now,
                        updated_at: now,
                        related_ids: dedup_strings(&draft.related_ids),
                        contradicts: dedup_strings(&draft.contradicts),
                        open_questions: dedup_strings(&draft.open_questions),
                    },
                    true,
                )
            }
        };

        enforce_source_rules(&mut record);
        if is_new {
            let related = self.auto_related(&record);
            for rel in related {
                push_unique(&mut record.related_ids, &rel);
            }
            record
                .related_ids
                .retain(|rel| rel != &record.id && !record.contradicts.contains(rel));
        }
        let id = record.id.clone();
        self.append_line(&record)?;
        self.insert_loaded(record);
        Ok(id)
    }

    fn auto_related(&self, candidate: &KnowledgeRecord) -> Vec<String> {
        let candidate_tokens = token_set(&format!(
            "{} {}",
            candidate.claim,
            candidate.evidence.join(" ")
        ));
        let mut scored: Vec<(String, f64)> = self
            .records
            .values()
            .filter(|r| r.id != candidate.id && !candidate.contradicts.contains(&r.id))
            .map(|r| {
                let other = token_set(&format!("{} {}", r.claim, r.evidence.join(" ")));
                (r.id.clone(), jaccard(&candidate_tokens, &other))
            })
            .filter(|(_, score)| *score >= 0.3)
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(3);
        scored.into_iter().map(|(id, _)| id).collect()
    }

    /// Lexical retrieval with an explicit scoring contract:
    /// `score = 3 * claim_token_overlap + 1 * rest_token_overlap
    ///        + 1 if the record has a source`.
    /// Rest tokens cover evidence, open questions, and source/publisher
    /// labels/URLs. Ties break by `updated_at` descending (newest first),
    /// then record id ascending. The +1 sourced bonus marks provenance
    /// *presence* only; it is not a reliability judgment and a URL match
    /// never makes a source trustworthy. This is not semantic entailment.
    pub fn relevant(&self, query: &str, limit: usize) -> Vec<&KnowledgeRecord> {
        self.relevant_as_of(query, limit, None)
    }

    /// Temporal variant of [`SemanticMemory::relevant`]: only records whose
    /// `updated_at <= as_of_unix` are eligible (the latest version of each
    /// record as stored; this is an as-of filter over current versions, not
    /// a historical snapshot reconstruction). Scoring and ordering follow
    /// the same contract as `relevant`. Pass `None` via `relevant` for the
    /// unfiltered current view.
    pub fn relevant_as_of(
        &self,
        query: &str,
        limit: usize,
        as_of_unix: Option<u64>,
    ) -> Vec<&KnowledgeRecord> {
        let query_tokens = token_set(query);
        if query_tokens.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(&KnowledgeRecord, usize)> = self
            .records
            .values()
            .filter(|record| as_of_unix.map_or(true, |as_of| record.updated_at <= as_of))
            .map(|record| {
                let claim_tokens = token_set(&record.claim);
                let rest_tokens = token_set(&format!(
                    "{} {} {} {} {}",
                    record.evidence.join(" "),
                    record.open_questions.join(" "),
                    record.source,
                    record.source_url,
                    record
                        .source_url
                        .strip_prefix("https://")
                        .unwrap_or(&record.source_url)
                ));
                let score = query_tokens.intersection(&claim_tokens).count() * 3
                    + query_tokens.intersection(&rest_tokens).count()
                    + usize::from(record.has_source());
                (record, score)
            })
            .filter(|(_, score)| *score > 0)
            .collect();
        scored.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.0.updated_at.cmp(&a.0.updated_at))
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
        scored.truncate(limit);
        scored.into_iter().map(|(record, _)| record).collect()
    }

    /// Lexical novelty of a candidate text against prior memory:
    /// `1 - max Jaccard(candidate, record)` over record claims and their
    /// attached open questions. Returns 1.0 for an empty candidate or empty
    /// memory (no overlap measurable) and 0.0 for an exact token-set match
    /// with any prior record. This is a lexical distance to *this* memory
    /// only — not a literature novelty check and not semantic novelty.
    pub fn novelty(&self, candidate: &str) -> f64 {
        let candidate_tokens = token_set(candidate);
        if candidate_tokens.is_empty() || self.records.is_empty() {
            return 1.0;
        }
        let closest = self
            .records
            .values()
            .map(|record| {
                let record_tokens = token_set(&format!(
                    "{} {}",
                    record.claim,
                    record.open_questions.join(" ")
                ));
                jaccard(&candidate_tokens, &record_tokens)
            })
            .fold(0.0_f64, f64::max);
        (1.0 - closest).clamp(0.0, 1.0)
    }

    /// Open questions: explicit Question records that are not resolved, plus
    /// open questions attached to unverified/inconclusive/partial records.
    /// Order is by record creation; duplicates collapse by normalization.
    pub fn open_questions(&self) -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut questions: Vec<String> = Vec::new();
        for record in self.all() {
            let mut candidates: Vec<String> = Vec::new();
            if record.kind == KnowledgeKind::Question && record.verification_status.is_open() {
                candidates.push(record.claim.clone());
            }
            if matches!(
                record.verification_status,
                VerificationStatus::Unverified
                    | VerificationStatus::Inconclusive
                    | VerificationStatus::PartiallySupported
            ) {
                candidates.extend(record.open_questions.iter().cloned());
            }
            for question in candidates {
                let key = normalize_text(&question);
                if !key.is_empty() && seen.insert(key) {
                    questions.push(question);
                }
            }
        }
        questions
    }

    pub fn contradiction_pairs(&self) -> usize {
        let mut pairs: HashSet<(String, String)> = HashSet::new();
        for record in self.records.values() {
            for other in &record.contradicts {
                if self.records.contains_key(other) {
                    let pair = if record.id < *other {
                        (record.id.clone(), other.clone())
                    } else {
                        (other.clone(), record.id.clone())
                    };
                    pairs.insert(pair);
                }
            }
        }
        pairs.len()
    }

    pub fn stats(&self) -> MemoryStats {
        let total = self.records.len();
        let sourced = self.records.values().filter(|r| r.has_source()).count();
        MemoryStats {
            total_records: total,
            sourced_records: sourced,
            unsourced_ratio: if total == 0 {
                0.0
            } else {
                1.0 - (sourced as f64 / total as f64)
            },
            open_questions: self.open_questions().len(),
            contradiction_pairs: self.contradiction_pairs(),
            supported: self
                .records
                .values()
                .filter(|r| r.verification_status == VerificationStatus::Supported)
                .count(),
            refuted: self
                .records
                .values()
                .filter(|r| r.verification_status == VerificationStatus::Refuted)
                .count(),
        }
    }
}

fn validate_draft(draft: &KnowledgeDraft) -> Result<(), String> {
    let claim = draft.claim.trim();
    if claim.is_empty() {
        return Err("الادعاء فارغ.".into());
    }
    if claim.chars().count() > MAX_CLAIM_CHARS {
        return Err(format!(
            "الادعاء أطول من الحد الأقصى ({MAX_CLAIM_CHARS} حرفًا)."
        ));
    }
    if draft.evidence.len() > MAX_EVIDENCE_ITEMS {
        return Err(format!(
            "عدد الأدلة يتجاوز الحد الأقصى ({MAX_EVIDENCE_ITEMS})."
        ));
    }
    if draft.open_questions.len() > MAX_OPEN_QUESTIONS {
        return Err(format!(
            "عدد الأسئلة المفتوحة يتجاوز الحد الأقصى ({MAX_OPEN_QUESTIONS})."
        ));
    }
    Ok(())
}

fn sanitize_confidence(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Hard honesty rules: no source or no evidence can never be "supported".
fn enforce_source_rules(record: &mut KnowledgeRecord) {
    record.confidence = sanitize_confidence(record.confidence);
    if !record.has_source() {
        if record.source.trim().is_empty() {
            record.source = UNSOURCED_SOURCE.to_string();
        }
        record.confidence = record.confidence.min(UNSOURCED_MAX_CONFIDENCE);
    }
    let lacks_basis = !record.has_source() || record.evidence.is_empty();
    if lacks_basis {
        record.verification_status = match record.verification_status {
            VerificationStatus::Supported => VerificationStatus::Unverified,
            VerificationStatus::PartiallySupported => VerificationStatus::Inconclusive,
            other => other,
        };
    }
    if record.source.trim().is_empty() && !record.has_source() {
        record.source = UNSOURCED_SOURCE.to_string();
    }
}

fn merge_draft(record: &mut KnowledgeRecord, draft: &KnowledgeDraft, now: u64) {
    record.updated_at = now;
    if !draft.source.trim().is_empty() {
        record.source = draft.source.trim().to_string();
    }
    if !draft.source_url.trim().is_empty() {
        record.source_url = draft.source_url.trim().to_string();
    }
    for item in &draft.evidence {
        push_unique(&mut record.evidence, item.trim());
    }
    for item in &draft.open_questions {
        push_unique(&mut record.open_questions, item.trim());
    }
    for item in &draft.related_ids {
        push_unique(&mut record.related_ids, item.trim());
    }
    for item in &draft.contradicts {
        push_unique(&mut record.contradicts, item.trim());
    }
    record.confidence = record.confidence.max(sanitize_confidence(draft.confidence));
    if !draft.evidence.is_empty() {
        record.verification_status = draft.verification_status;
    }
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !item.is_empty() && !list.iter().any(|existing| existing == item) {
        list.push(item.to_string());
    }
}

fn dedup_strings(items: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in items {
        push_unique(&mut out, item.trim());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "md1-semantic-test-{}-{tag}-{nanos}.jsonl",
            std::process::id()
        ))
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_file(path);
        let bak: PathBuf = format!("{}.bak", path.display()).into();
        let _ = fs::remove_file(bak);
    }

    #[test]
    fn create_and_read_roundtrip_after_restart() {
        let path = temp_path("roundtrip");
        let id = {
            let mut memory = SemanticMemory::load(&path).unwrap();
            let mut draft = KnowledgeDraft::sourced(
                KnowledgeKind::Fact,
                "الشمس نجم متوسط الحجم",
                "NASA",
                "https://science.nasa.gov/sun/",
            );
            draft.evidence = vec!["صفحة الشمس الرسمية".into()];
            draft.confidence = 0.9;
            draft.verification_status = VerificationStatus::Supported;
            memory.upsert(draft, 100).unwrap()
        };
        let loaded = SemanticMemory::load(&path).unwrap();
        let record = loaded.get(&id).expect("record must survive reload");
        assert_eq!(record.claim, "الشمس نجم متوسط الحجم");
        assert_eq!(record.source_url, "https://science.nasa.gov/sun/");
        assert_eq!(record.verification_status, VerificationStatus::Supported);
        cleanup(&path);
    }

    #[test]
    fn duplicate_claim_updates_same_id_instead_of_new_record() {
        let path = temp_path("dedup");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let first = memory
            .upsert(KnowledgeDraft::new(KnowledgeKind::Fact, "الماء يغلي"), 100)
            .unwrap();
        let mut again = KnowledgeDraft::new(KnowledgeKind::Fact, "  الماء   يغلي!  ");
        again.evidence = vec!["دليل جديد".into()];
        let second = memory.upsert(again, 200).unwrap();
        assert_eq!(first, second);
        assert_eq!(memory.len(), 1);
        let record = memory.get(&first).unwrap();
        assert_eq!(record.created_at, 100);
        assert_eq!(record.updated_at, 200);
        assert!(record.evidence.iter().any(|e| e == "دليل جديد"));
        cleanup(&path);
    }

    #[test]
    fn unsourced_claim_is_labeled_and_capped() {
        let path = temp_path("unsourced");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let mut draft = KnowledgeDraft::new(KnowledgeKind::Fact, "ادعاء بلا مصدر");
        draft.confidence = 0.95;
        draft.verification_status = VerificationStatus::Supported;
        let id = memory.upsert(draft, 100).unwrap();
        let record = memory.get(&id).unwrap();
        assert_eq!(record.source, UNSOURCED_SOURCE);
        assert!(record.confidence <= UNSOURCED_MAX_CONFIDENCE);
        assert_eq!(record.verification_status, VerificationStatus::Unverified);
        cleanup(&path);
    }

    #[test]
    fn hypothesis_without_evidence_is_never_supported() {
        let path = temp_path("hypothesis");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let mut draft = KnowledgeDraft::sourced(
            KnowledgeKind::Hypothesis,
            "فرضية غير مفحوصة بعد",
            "ملاحظة داخلية",
            "https://example.org/note",
        );
        draft.verification_status = VerificationStatus::Supported;
        draft.confidence = 0.8;
        let id = memory.upsert(draft, 100).unwrap();
        let record = memory.get(&id).unwrap();
        assert_ne!(record.verification_status, VerificationStatus::Supported);
        cleanup(&path);
    }

    #[test]
    fn counter_evidence_and_contradiction_links_persist() {
        let path = temp_path("contradiction");
        let (a, b) = {
            let mut memory = SemanticMemory::load(&path).unwrap();
            let a = memory
                .upsert(
                    KnowledgeDraft::new(KnowledgeKind::Hypothesis, "النظرية أ تصف الظاهرة بدقة"),
                    100,
                )
                .unwrap();
            let mut counter =
                KnowledgeDraft::new(KnowledgeKind::Hypothesis, "النظرية أ لا تصف الظاهرة بدقة");
            counter.evidence = vec!["دليل مضاد: قياس مخالف".into()];
            let b = memory.upsert(counter, 110).unwrap();
            memory.link_contradiction(&a, &b, 200).unwrap();
            (a, b)
        };
        let loaded = SemanticMemory::load(&path).unwrap();
        assert!(loaded.get(&a).unwrap().contradicts.contains(&b));
        assert!(loaded.get(&b).unwrap().contradicts.contains(&a));
        assert_eq!(loaded.stats().contradiction_pairs, 1);
        assert!(loaded
            .get(&b)
            .unwrap()
            .evidence
            .iter()
            .any(|e| e.contains("دليل مضاد")));
        cleanup(&path);
    }

    #[test]
    fn corrupt_lines_are_skipped_and_backup_recovers() {
        let path = temp_path("corrupt");
        {
            let mut memory = SemanticMemory::load(&path).unwrap();
            memory
                .upsert(
                    KnowledgeDraft::new(KnowledgeKind::Fact, "حقيقة قابلة للاسترجاع"),
                    100,
                )
                .unwrap();
            memory.backup().unwrap();
        }
        // Corrupt the main file completely; the .bak copy still parses.
        fs::write(&path, "this is not json\n{broken\n").unwrap();
        let bak: PathBuf = format!("{}.bak", path.display()).into();
        let recovered = SemanticMemory::load_recovering(&path, &bak).unwrap();
        assert_eq!(recovered.len(), 1);
        cleanup(&path);
    }

    #[test]
    fn validation_limits_reject_oversized_claims() {
        let path = temp_path("limits");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let long_claim = "x".repeat(MAX_CLAIM_CHARS + 1);
        assert!(memory
            .upsert(KnowledgeDraft::new(KnowledgeKind::Fact, long_claim), 100)
            .is_err());
        let mut many_evidence = KnowledgeDraft::new(KnowledgeKind::Fact, "ادعاء قصير");
        many_evidence.evidence = (0..MAX_EVIDENCE_ITEMS + 1)
            .map(|i| format!("evidence {i}"))
            .collect();
        assert!(memory.upsert(many_evidence, 100).is_err());
        cleanup(&path);
    }

    #[test]
    fn relevant_retrieval_ranks_matching_records_first() {
        let path = temp_path("relevant");
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "التمثيل الضوئي في النباتات الخضراء"),
                100,
            )
            .unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "الجاذبية بين الكواكب والأجرام"),
                110,
            )
            .unwrap();
        let hits = memory.relevant("كيف يحدث التمثيل الضوئي?", 5);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].claim.contains("التمثيل الضوئي"));
        cleanup(&path);
    }

    #[test]
    fn relevant_retrieval_finds_records_by_source_provenance() {
        let path = temp_path("source-retrieval");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let mut draft = KnowledgeDraft::sourced(
            KnowledgeKind::Fact,
            "الماء يغطي معظم سطح الأرض",
            "NASA Earth Observatory",
            "https://earthobservatory.nasa.gov/features/Water",
        );
        draft.evidence = vec!["معلومة منشورة عن الماء".into()];
        draft.verification_status = VerificationStatus::Supported;
        memory.upsert(draft, 100).unwrap();

        let hits = memory.relevant("earthobservatory nasa", 5);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].source_url.contains("earthobservatory.nasa.gov"));
        cleanup(&path);
    }

    #[test]
    fn novelty_is_zero_for_prior_claim_and_one_for_disjoint_text() {
        let path = temp_path("novelty");
        let mut memory = SemanticMemory::load(&path).unwrap();
        assert_eq!(memory.novelty("anything at all here"), 1.0);
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "photosynthesis in green plants"),
                100,
            )
            .unwrap();
        assert_eq!(
            memory.novelty("photosynthesis in green plants"),
            0.0,
            "exact token-set match with a prior record has zero novelty"
        );
        assert_eq!(
            memory.novelty("quantum chromodynamics lattice gauge"),
            1.0,
            "disjoint token sets have maximal lexical novelty"
        );
        let partial = memory.novelty("photosynthesis and respiration cycles");
        assert!(
            partial > 0.0 && partial < 1.0,
            "partial overlap must land strictly between bounds, got {partial}"
        );
        cleanup(&path);
    }

    #[test]
    fn sourced_record_outranks_unsourced_at_equal_lexical_overlap() {
        // Scoring contract: equal lexical overlap, sourced +1 bonus wins
        // even against a newer unsourced record (bonus is checked before
        // the updated_at tie-breaker).
        let path = temp_path("rank-sourced");
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "probes orbit alpha"),
                200,
            )
            .unwrap();
        let mut sourced = KnowledgeDraft::sourced(
            KnowledgeKind::Fact,
            "probes orbit beta",
            "Example",
            "https://example.org/beta",
        );
        sourced.evidence = vec!["quoted evidence".into()];
        memory.upsert(sourced, 100).unwrap();

        let hits = memory.relevant("probes orbit", 5);
        assert_eq!(hits.len(), 2);
        assert!(
            hits[0].claim.contains("beta"),
            "sourced record must rank first: {:?}",
            hits[0].claim
        );
        cleanup(&path);
    }

    #[test]
    fn newer_record_wins_equal_score_tie() {
        let path = temp_path("rank-newer");
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "probes orbit alpha"),
                100,
            )
            .unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "probes orbit gamma"),
                200,
            )
            .unwrap();

        let hits = memory.relevant("probes orbit", 5);
        assert_eq!(hits.len(), 2);
        assert!(
            hits[0].claim.contains("gamma"),
            "newest must win the tie: {:?}",
            hits[0].claim
        );
        cleanup(&path);
    }

    #[test]
    fn relevant_as_of_excludes_records_newer_than_the_cutoff() {
        let path = temp_path("rank-asof");
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "probes orbit alpha"),
                100,
            )
            .unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Fact, "probes orbit gamma"),
                200,
            )
            .unwrap();

        let both = memory.relevant("probes orbit", 5);
        assert_eq!(both.len(), 2);
        let as_of_150 = memory.relevant_as_of("probes orbit", 5, Some(150));
        assert_eq!(as_of_150.len(), 1);
        assert!(as_of_150[0].claim.contains("alpha"));
        assert!(memory
            .relevant_as_of("probes orbit", 5, Some(99))
            .is_empty());
        cleanup(&path);
    }
}
