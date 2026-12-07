//! Permissioned tool policy. External side effects remain disabled by default.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPolicy {
    pub network_research_enabled: bool,
    pub local_file_write_enabled: bool,
    pub external_actions_require_approval: bool,
    pub model_weight_updates_enabled: bool,
}
impl Default for ToolPolicy {
    fn default() -> Self {
        Self {
            network_research_enabled: true,
            local_file_write_enabled: true,
            external_actions_require_approval: true,
            model_weight_updates_enabled: false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sensitive_actions_are_not_automatic() {
        let p = ToolPolicy::default();
        assert!(p.external_actions_require_approval);
        assert!(!p.model_weight_updates_enabled);
    }
}
