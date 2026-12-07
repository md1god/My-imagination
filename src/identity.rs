//! Persistent, explicit system identity. This is software state, not a claim of consciousness.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub system_name: String,
    pub version: String,
    pub language: String,
    pub operating_principles: Vec<String>,
    pub goals: Vec<String>,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            system_name: "MD1RoBoTs-99".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            language: "ar".into(),
            operating_principles: vec![
                "الدليل قبل التصويت أو الانطباع".into(),
                "الفصل بين الحقيقة والفرضية والاستنتاج".into(),
                "حفظ مصادر المعرفة وحدودها".into(),
                "إظهار عدم اليقين وعدم اختلاق المراجع".into(),
                "عدم تنفيذ أفعال خارجية حساسة دون تصريح".into(),
                "الاحتفاظ بسجل قابل للمراجعة للتغييرات".into(),
            ],
            goals: vec![
                "البحث المنهجي والاكتشاف القابل للاختبار".into(),
                "تحسين جودة الاستدلال والتحقق".into(),
                "التعاون بين 33 مجلسًا و99 وكيلًا وظيفيًا".into(),
            ],
        }
    }
}

impl Identity {
    pub fn load_or_create(path: &str) -> Result<Self, String> {
        if Path::new(path).exists() {
            let raw = fs::read_to_string(path).map_err(|e| format!("تعذر قراءة الهوية: {e}"))?;
            serde_json::from_str(&raw).map_err(|e| format!("ملف الهوية غير صالح: {e}"))
        } else {
            let identity = Self::default();
            identity.save(path)?;
            Ok(identity)
        }
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let raw = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, raw).map_err(|e| format!("تعذر حفظ الهوية: {e}"))
    }
}
