//! High-level orchestration for the multi-agent discovery runtime.
use crate::{
    audit,
    council::{all_agents, all_councils, AGENT_COUNT, COUNCIL_COUNT},
    discovery::Hypothesis,
    identity::Identity,
    scheduler,
    task::{Task, TaskStatus},
};
use std::{fs, path::Path};

pub fn print_status() -> Result<(), String> {
    let id = Identity::load_or_create("identity.json")?;
    println!("{} v{}", id.system_name, id.version);
    println!(
        "المجالس: {} | الوكلاء المنطقيون: {}",
        COUNCIL_COUNT, AGENT_COUNT
    );
    println!("مبادئ التشغيل:");
    for p in id.operating_principles {
        println!(" • {p}");
    }
    println!("الأهداف:");
    for g in id.goals {
        println!(" • {g}");
    }
    println!("حالة التنفيذ: النواة المحلية والجدولة وسجل الأدلة متاحة؛ مزود النماذج متعدد الوكلاء ما زال مرحلة تالية.");
    Ok(())
}
pub fn print_topology() {
    for c in all_councils() {
        println!("مجلس {:02}: {}", c.id, c.name);
        for a in c.agents {
            println!(
                "  #{:03} {} | {}",
                a.id,
                a.role.label_ar(),
                a.muqattaat_letter
            );
        }
    }
}
pub fn create_plan(goal: &str) -> Result<(), String> {
    fs::create_dir_all("research").map_err(|e| e.to_string())?;
    let mut task = Task::new(
        format!(
            "task-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ),
        goal,
    );
    let assigned = scheduler::route(goal, 9);
    task.assigned_agent_ids = assigned.iter().map(|a| a.id).collect();
    task.status = TaskStatus::Planned;
    task.limitations.push(
        "التوزيع حاليًا منطقي ومحلي؛ لا توجد استدعاءات نموذج منفصلة لكل وكيل في هذا الإصدار.".into(),
    );
    audit::append("research/tasks.jsonl", &task)?;
    println!(
        "تم إنشاء خطة {} وإسنادها إلى {} وكلاء.",
        task.id,
        task.assigned_agent_ids.len()
    );
    for a in assigned {
        println!(
            "وكيل {:03} | مجلس {:02} | {}",
            a.id,
            a.council_id,
            a.role.label_ar()
        );
    }
    println!("الخطة محفوظة في research/tasks.jsonl");
    Ok(())
}
pub fn run_demo() -> Result<(), String> {
    fs::create_dir_all("research").map_err(|e| e.to_string())?;
    let mut h = Hypothesis::new(
        "demo-0001",
        "هل تكفي موافقة الأغلبية لإثبات ادعاء؟",
        "التصويت وحده لا يثبت صحة الادعاء.",
    );
    h.reasoning = "الاتفاق يقيس توافق الوكلاء، وليس تحققًا مستقلًا من المصدر.".into();
    h.assess();
    audit::append("research/records.jsonl", &h)?;
    println!(
        "Demo complete: verdict={:?}, confidence={:.2}",
        h.verdict, h.confidence
    );
    println!("لا توجد أدلة مرفقة؛ لذلك النتيجة غير محسومة.");
    Ok(())
}
