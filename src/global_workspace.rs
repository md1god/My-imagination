//! Global Workspace competition for operational attention.
//!
//! This module selects a single research focus from goals, open questions,
//! unresolved claims and contradictions. It is a deterministic broadcast
//! mechanism over logical councils, not evidence of subjective experience
//! and not a launcher for independent model processes.

use crate::council::COUNCIL_COUNT;
use crate::semantic_memory::{
    jaccard, normalize_text, token_set, KnowledgeRecord, SemanticMemory, VerificationStatus,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

const GOAL_WEIGHT: f64 = 0.40;
const NOVELTY_WEIGHT: f64 = 0.20;
const UNCERTAINTY_WEIGHT: f64 = 0.20;
const ACTIONABILITY_WEIGHT: f64 = 0.20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateKind {
    ActiveGoal,
    OpenQuestion,
    UnresolvedClaim,
    Contradiction,
}

impl CandidateKind {
    pub fn label_ar(self) -> &'static str {
        match self {
            Self::ActiveGoal => "الهدف النشط",
            Self::OpenQuestion => "سؤال مفتوح",
            Self::UnresolvedClaim => "ادعاء غير محسوم",
            Self::Contradiction => "تعارض يحتاج مراجعة",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceCandidate {
    pub id: String,
    pub kind: CandidateKind,
    pub content: String,
    pub goal_relevance: f64,
    pub novelty: f64,
    pub uncertainty: f64,
    pub actionability: f64,
    pub salience: f64,
}

impl WorkspaceCandidate {
    fn new(
        id: impl Into<String>,
        kind: CandidateKind,
        content: impl Into<String>,
        goal_relevance: f64,
        novelty: f64,
        uncertainty: f64,
        actionability: f64,
    ) -> Self {
        let goal_relevance = unit(goal_relevance);
        let novelty = unit(novelty);
        let uncertainty = unit(uncertainty);
        let actionability = unit(actionability);
        let salience = unit(
            GOAL_WEIGHT * goal_relevance
                + NOVELTY_WEIGHT * novelty
                + UNCERTAINTY_WEIGHT * uncertainty
                + ACTIONABILITY_WEIGHT * actionability,
        );
        Self {
            id: id.into(),
            kind,
            content: content.into(),
            goal_relevance,
            novelty,
            uncertainty,
            actionability,
            salience,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceDecision {
    pub cycle: u64,
    pub created_at_unix: u64,
    pub goal: String,
    pub selected: WorkspaceCandidate,
    pub competition: Vec<WorkspaceCandidate>,
    pub broadcast_to_councils: Vec<u8>,
}

impl WorkspaceDecision {
    pub fn prompt_context(&self) -> String {
        format!(
            "Global Workspace focus (cycle {}): {}\nCandidate type: {}\nSalience: {:.3} (relevance {:.2}, novelty {:.2}, uncertainty {:.2}, actionability {:.2}).\nBroadcast targets: logical councils {:?}. These are routing labels, not independent LLM workers.\nInvestigate this focus and preserve counter-evidence: {}",
            self.cycle,
            self.selected.content,
            self.selected.kind.label_ar(),
            self.selected.salience,
            self.selected.goal_relevance,
            self.selected.novelty,
            self.selected.uncertainty,
            self.selected.actionability,
            self.broadcast_to_councils,
            self.selected.content
        )
    }

    pub fn append<P: AsRef<Path>>(&self, path: P) -> Result<(), String> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, self).map_err(|e| e.to_string())?;
        writeln!(file).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())
    }
}

pub fn latest<P: AsRef<Path>>(path: P) -> Result<Option<WorkspaceDecision>, String> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).map_err(|error| error.to_string())?;
    for line in raw.lines().rev() {
        if let Ok(decision) = serde_json::from_str::<WorkspaceDecision>(line) {
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

pub fn compete(cycle: u64, goal: &str, memory: &SemanticMemory, now: u64) -> WorkspaceDecision {
    let goal_tokens = token_set(goal);
    let mut candidates = vec![WorkspaceCandidate::new(
        "goal:active",
        CandidateKind::ActiveGoal,
        goal.trim(),
        1.0,
        novelty(goal, memory, None),
        0.35,
        0.9,
    )];

    for (index, question) in memory.open_questions().into_iter().enumerate() {
        let relevance = similarity(&goal_tokens, &token_set(&question));
        if relevance < 0.06 {
            continue;
        }
        let normalized = normalize_text(&question);
        let matching_id = memory
            .all()
            .into_iter()
            .find(|record| normalize_text(&record.claim) == normalized)
            .map(|record| record.id.clone());
        candidates.push(WorkspaceCandidate::new(
            format!("question:{index}"),
            CandidateKind::OpenQuestion,
            question.clone(),
            relevance,
            novelty(&question, memory, matching_id.as_deref()),
            0.9,
            0.85,
        ));
    }

    for record in memory.all() {
        if !record.verification_status.is_open() {
            continue;
        }
        let content = if record.open_questions.is_empty() {
            record.claim.clone()
        } else {
            format!(
                "{} — سؤال مفتوح: {}",
                record.claim,
                record.open_questions.join("؛ ")
            )
        };
        let relevance = similarity(&goal_tokens, &token_set(&content));
        if relevance < 0.06 {
            continue;
        }
        let is_contradiction = !record.contradicts.is_empty();
        let (kind, id, uncertainty, actionability) = if is_contradiction {
            (
                CandidateKind::Contradiction,
                format!("contradiction:{}", record.id),
                0.95,
                0.9,
            )
        } else {
            (
                CandidateKind::UnresolvedClaim,
                format!("claim:{}", record.id),
                0.8,
                0.7,
            )
        };
        candidates.push(WorkspaceCandidate::new(
            id,
            kind,
            content.clone(),
            relevance,
            novelty(&content, memory, Some(&record.id)),
            uncertainty,
            actionability,
        ));
    }

    candidates.sort_by(|a, b| {
        b.salience
            .partial_cmp(&a.salience)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    let selected = candidates
        .first()
        .cloned()
        .expect("the active goal is always a workspace candidate");
    let broadcast_to_councils = broadcast_for(selected.kind);

    WorkspaceDecision {
        cycle,
        created_at_unix: now,
        goal: goal.to_string(),
        selected,
        competition: candidates,
        broadcast_to_councils,
    }
}

fn similarity(a: &std::collections::HashSet<String>, b: &std::collections::HashSet<String>) -> f64 {
    jaccard(a, b)
}

fn novelty(content: &str, memory: &SemanticMemory, exclude_id: Option<&str>) -> f64 {
    let tokens = token_set(content);
    if tokens.is_empty() {
        return 0.0;
    }
    let nearest = memory
        .all()
        .into_iter()
        .filter(|record| Some(record.id.as_str()) != exclude_id)
        .map(|record| jaccard(&tokens, &token_set(&record.claim)))
        .fold(0.0_f64, f64::max);
    unit(1.0 - nearest)
}

fn unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn broadcast_for(kind: CandidateKind) -> Vec<u8> {
    let councils: &[u8] = match kind {
        CandidateKind::ActiveGoal => &[2, 24, 25, 32, 33],
        CandidateKind::OpenQuestion => &[2, 5, 17, 29, 33],
        CandidateKind::UnresolvedClaim => &[5, 15, 17, 18, 32, 33],
        CandidateKind::Contradiction => &[5, 6, 17, 18, 33],
    };
    let mut unique = BTreeSet::new();
    unique.extend(councils.iter().copied());
    unique
        .into_iter()
        .filter(|id| *id as usize <= COUNCIL_COUNT)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_memory::{KnowledgeDraft, KnowledgeKind};
    use std::path::PathBuf;

    fn temp_path(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "md1-workspace-{}-{tag}-{n}.jsonl",
            std::process::id()
        ))
    }

    #[test]
    fn active_goal_always_enters_competition_and_broadcast_is_bounded() {
        let path = temp_path("goal");
        let memory = SemanticMemory::load(&path).unwrap();
        let result = compete(4, "ابحث في مصادر موثوقة عن تاريخ الكتابة", &memory, 100);
        assert!(!result.competition.is_empty());
        assert!(result
            .competition
            .iter()
            .any(|candidate| candidate.kind == CandidateKind::ActiveGoal));
        assert_eq!(result.selected.id, "goal:active");
        assert!(!result.broadcast_to_councils.is_empty());
        assert!(result
            .broadcast_to_councils
            .iter()
            .all(|id| (1..=33).contains(id)));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn relevant_open_question_can_win_salience_competition() {
        let path = temp_path("question");
        let mut memory = SemanticMemory::load(&path).unwrap();
        let question =
            "ما المصادر الأولية المستقلة التي توثق تاريخ الكتابة المسمارية في بلاد الرافدين؟";
        memory
            .upsert(KnowledgeDraft::new(KnowledgeKind::Question, question), 10)
            .unwrap();
        let result = compete(
            5,
            "تحقق من المصادر الأولية المستقلة حول تاريخ الكتابة المسمارية في بلاد الرافدين",
            &memory,
            200,
        );
        assert!(matches!(
            result.selected.kind,
            CandidateKind::OpenQuestion | CandidateKind::UnresolvedClaim
        ));
        assert!(result
            .competition
            .windows(2)
            .all(|pair| pair[0].salience >= pair[1].salience));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unrelated_questions_do_not_enter_workspace() {
        let path = temp_path("unrelated");
        let mut memory = SemanticMemory::load(&path).unwrap();
        memory
            .upsert(
                KnowledgeDraft::new(KnowledgeKind::Question, "كيف تتشكل الثقوب السوداء؟"),
                10,
            )
            .unwrap();
        let result = compete(1, "تاريخ الكتابة المسمارية", &memory, 100);
        assert_eq!(result.selected.kind, CandidateKind::ActiveGoal);
        assert_eq!(result.competition.len(), 1);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn decisions_append_as_jsonl() {
        let path = temp_path("append");
        let memory = SemanticMemory::load(&path).unwrap();
        let result = compete(1, "اختبار البث المنطقي", &memory, 100);
        let log = temp_path("log");
        result.append(&log).unwrap();
        let raw = fs::read_to_string(&log).unwrap();
        let parsed: WorkspaceDecision = serde_json::from_str(raw.trim()).unwrap();
        assert_eq!(parsed.selected.id, result.selected.id);
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(log);
    }
}
