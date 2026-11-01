use serde::Serialize;

use super::enums::CompatStatus;

/// Resultado de uma regra de compatibilidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompatResult {
    pub status: CompatStatus,
    pub reason: &'static str,
    pub code: &'static str,
}

impl CompatResult {
    pub const fn new(status: CompatStatus, reason: &'static str, code: &'static str) -> Self {
        Self {
            status,
            reason,
            code,
        }
    }
}

/// Resultado de uma regra, como exposto em `compatibility_checks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RuleCheck {
    pub rule: &'static str,
    pub status: CompatStatus,
    pub reason: &'static str,
    pub code: &'static str,
}

impl RuleCheck {
    pub const fn from_compat(rule: &'static str, result: CompatResult) -> Self {
        Self {
            rule,
            status: result.status,
            reason: result.reason,
            code: result.code,
        }
    }
}
