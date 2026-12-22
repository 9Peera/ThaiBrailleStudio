//! Rule files compiled into the program (feature `builtin-rules`), and the rule sets offered to users.

use std::collections::HashMap;
use crate::{RuleError, RuleSet};

/// (name, TOML) of every rule file under rules/; empty without the `builtin-rules` feature.
pub const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/builtin_rules.rs"));

/// The built-in rule files by name.
pub fn sources() -> HashMap<String, String> {
    FILES.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Loads a built-in rule set.
pub fn load(name: &str) -> Result<RuleSet, RuleError> {
    RuleSet::from_sources(&sources(), name)
}

/// The rule sets a user chooses from; the first is the default.
pub const CHOICES: &[&str] = &[
    "sets/th-g2-ueb-g2", "sets/th-g2-ueb-g1", "sets/th-g1-ueb-g2", "sets/th-g2-ebae-g2", "sets/th-g2-ebae-g1",
    "sets/th-g1-ebae-g2", "sets/th-g1-ebae-g1", "sets/th-g2-comp", "th/g2", "th/g1", "th/g0", "math/nemeth",
    "lo/g1", "vi/g2", "vi/g1", "vi/g0", "zh/std", "ja/kana", "ko/std",
];

/// The `description` line of a built-in rule file (its name when it has none).
pub fn describe(name: &str) -> String {
    FILES.iter().find(|(k, _)| *k == name)
        .and_then(|(_, text)| text.lines().find_map(|l| l.strip_prefix("description").map(|r| r.trim_start().trim_start_matches('=').trim())))
        .map(|d| d.trim_matches('"').to_string())
        .unwrap_or_else(|| name.to_string())
}

/// The name of a built-in rule set for menus, in the interface language.
pub fn label(name: &str) -> String {
    if crate::i18n::english() { if let Some(n) = crate::i18n::rule_set_name_en(name) { return n.into() } }
    describe(name)
}

/// The Thai lexicon (rules/th/lexicon), loaded once: word boundaries for line breaks with any rule set.
pub fn lexicon() -> Option<&'static RuleSet> {
    static L: std::sync::OnceLock<Option<RuleSet>> = std::sync::OnceLock::new();
    L.get_or_init(|| load("th/lexicon").ok()).as_ref()
}
