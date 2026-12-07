//! Task contracts and auditable task lifecycle.
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Proposed,
    Planned,
    Running,
    Completed,
    Failed,
    NeedsReview,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub goal: String,
    pub status: TaskStatus,
    pub created_at_unix: u64,
    pub assigned_agent_ids: Vec<u16>,
    pub plan: Vec<String>,
    pub result: Option<String>,
    pub limitations: Vec<String>,
}

impl Task {
    pub fn new(id: impl Into<String>, goal: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            goal: goal.into(),
            status: TaskStatus::Proposed,
            created_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            assigned_agent_ids: Vec::new(),
            plan: vec![
                "تحديد السؤال والادعاء القابل للاختبار".into(),
                "جمع مصادر مستقلة وأدلة مؤيدة ومضادة".into(),
                "توزيع التحليل والنقد والتحقق على الوكلاء".into(),
                "تقييم النتائج وتوثيق عدم اليقين".into(),
            ],
            result: None,
            limitations: vec!["لا تُعد هذه الخطة بحثًا منفذًا حتى تُجمع مصادر وتُراجع فعليًا.".into()],
        }
    }
}
