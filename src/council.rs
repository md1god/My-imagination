//! Definition of the 33 councils and 99 functional agents.
use serde::{Deserialize, Serialize};

pub const COUNCIL_COUNT: usize = 33;
pub const AGENTS_PER_COUNCIL: usize = 3;
pub const AGENT_COUNT: usize = COUNCIL_COUNT * AGENTS_PER_COUNCIL;
pub const MUQATTAAT: [char; 14] = [
    'ا', 'ل', 'م', 'ص', 'ر', 'ك', 'ه', 'ي', 'ع', 'ط', 'س', 'ح', 'ق', 'ن',
];

const COUNCIL_NAMES: [&str; COUNCIL_COUNT] = [
    "تفكيك الجذور الوجودية",
    "البحث والاستكشاف",
    "اللغة والدلالة",
    "التحليل القرآني والنصي",
    "التحقق من المصادر",
    "المنطق والاستدلال",
    "الرياضيات والإحصاء",
    "الأنماط والعلاقات",
    "التاريخ والسياق",
    "العلوم الطبيعية",
    "الفيزياء والكون",
    "الأحياء والأنظمة الحية",
    "الحوسبة والذكاء الاصطناعي",
    "الذاكرة والمعرفة",
    "الفرضيات والنمذجة",
    "التجارب والمحاكاة",
    "النقد والتفنيد",
    "الاحتمالات وعدم اليقين",
    "الابتكار والتصميم",
    "الأخلاقيات والسلامة",
    "التواصل واللغة",
    "الرؤية والوسائط",
    "الصوت والإدراك",
    "التخطيط وإدارة الأهداف",
    "التعلم وتقييم الأداء",
    "الربط بين التخصصات",
    "تحليل الشبكات",
    "الاستدلال السببي",
    "مراجعة الأدبيات",
    "إعادة الإنتاج",
    "تقييم الجدة",
    "التوليف وصناعة التقارير",
    "التدقيق النهائي",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AgentRole {
    Explorer,
    Analyst,
    Verifier,
}

impl AgentRole {
    pub fn label_ar(self) -> &'static str {
        match self {
            Self::Explorer => "المستكشف",
            Self::Analyst => "المحلل الناقد",
            Self::Verifier => "المحقق",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: u16,
    pub council_id: u8,
    pub council_name: String,
    pub role: AgentRole,
    pub muqattaat_letter: char,
}

#[derive(Debug, Clone)]
pub struct Council {
    pub id: u8,
    pub name: &'static str,
    pub agents: [Agent; AGENTS_PER_COUNCIL],
}

pub fn all_agents() -> Vec<Agent> {
    let roles = [AgentRole::Explorer, AgentRole::Analyst, AgentRole::Verifier];
    (0..AGENT_COUNT)
        .map(|index| {
            let council_index = index / AGENTS_PER_COUNCIL;
            Agent {
                id: (index + 1) as u16,
                council_id: (council_index + 1) as u8,
                council_name: COUNCIL_NAMES[council_index].to_string(),
                role: roles[index % AGENTS_PER_COUNCIL],
                muqattaat_letter: MUQATTAAT[index % MUQATTAAT.len()],
            }
        })
        .collect()
}

pub fn all_councils() -> Vec<Council> {
    let agents = all_agents();
    (0..COUNCIL_COUNT)
        .map(|index| Council {
            id: (index + 1) as u8,
            name: COUNCIL_NAMES[index],
            agents: [
                agents[index * 3].clone(),
                agents[index * 3 + 1].clone(),
                agents[index * 3 + 2].clone(),
            ],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topology_is_exactly_33_by_3() {
        let councils = all_councils();
        let agents = all_agents();
        assert_eq!(councils.len(), 33);
        assert_eq!(agents.len(), 99);
        assert!(councils.iter().all(|c| c.agents.len() == 3));
        assert_eq!(agents.first().unwrap().id, 1);
        assert_eq!(agents.last().unwrap().id, 99);
    }
}
