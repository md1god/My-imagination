//! High-level orchestration for the multi-agent discovery scaffold.
use crate::council::{all_agents, all_councils, AGENT_COUNT, COUNCIL_COUNT};
use crate::discovery::Hypothesis;
use crate::identity::Identity;
use std::{fs::{self, OpenOptions}, io::Write, path::Path};

pub fn print_status() -> Result<(), String> {
    let identity = Identity::load_or_create("identity.json")?;
    println!("{} v{}", identity.system_name, identity.version);
    println!("المجالس: {} | الوكلاء: {}", COUNCIL_COUNT, AGENT_COUNT);
    println!("مبادئ التشغيل:");
    for principle in identity.operating_principles {
        println!("  • {principle}");
    }
    println!("الأهداف:");
    for goal in identity.goals {
        println!("  • {goal}");
    }
    Ok(())
}

pub fn print_topology() {
    for council in all_councils() {
        println!("مجلس {:02}: {}", council.id, council.name);
        for agent in council.agents {
            println!("  وكيل {:03} | {} | الحرف: {}",
                agent.id, agent.role.label_ar(), agent.muqattaat_letter);
        }
    }
}

pub fn run_demo() -> Result<(), String> {
    fs::create_dir_all("research").map_err(|e| e.to_string())?;
    let mut hypothesis = Hypothesis::new(
        "demo-0001",
        "هل تكفي موافقة أغلبية الوكلاء لإثبات فرضية؟",
        "التصويت الجماعي وحده لا يثبت صحة الادعاء.",
    );
    hypothesis.reasoning = "عدد الأصوات يقيس الاتفاق داخل المجموعة، ولا يمثل مصدرًا مستقلًا للتحقق الخارجي.".into();
    hypothesis.assess();

    let record = serde_json::json!({
        "schema_version": 1,
        "record_type": "hypothesis",
        "agent_count": all_agents().len(),
        "hypothesis": hypothesis,
    });
    let line = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    let path = Path::new("research/records.jsonl");
    let mut file = OpenOptions::new().create(true).append(true).open(path)
        .map_err(|e| format!("تعذر فتح سجل الأبحاث: {e}"))?;
    writeln!(file, "{line}").map_err(|e| format!("تعذر كتابة سجل الأبحاث: {e}"))?;

    println!("تم تشغيل تجربة محلية آمنة.");
    println!("تم إنشاء سجل فرضية بحالة UNRESOLVED؛ لا توجد أدلة خارجية مرفقة.");
    println!("المجالس: {COUNCIL_COUNT} | الوكلاء: {AGENT_COUNT}");
    println!("السجل: {}", path.display());
    Ok(())
}
