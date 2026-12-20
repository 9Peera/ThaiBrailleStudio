//! The built-in rules (feature builtin-rules): every rule set offered to users loads and translates as the
//! rules folder does.
#![cfg(feature = "builtin-rules")]

use std::path::PathBuf;

#[test]
fn every_choice_loads_like_the_rules_folder() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rules");
    let text = "ภาษาไทย English 123 \\(x^2\\)";
    for name in tbs::builtin::CHOICES {
        let a = tbs::builtin::load(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let b = tbs::RuleSet::load(&dir, name).unwrap();
        assert_eq!(a.translate(text).cells, b.translate(text).cells, "{name}");
        assert!(!tbs::builtin::describe(name).is_empty());
    }
    assert_eq!(tbs::builtin::describe("th/g1"), "อักษรเบรลล์ไทยเกรด 1");
}
