//! Every problem report kept in golden/reports.jsonl (`tbs report --add`) must still translate as the
//! reporter said it should.
use std::path::Path;

#[test]
fn reported_words_stay_fixed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(text) = std::fs::read_to_string(root.join("golden/reports.jsonl")) else { return };
    let mut sets: std::collections::HashMap<String, tbs::RuleSet> = Default::default();
    let mut bad = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let c: tbs::report::Case = serde_json::from_str(line).expect(line);
        let set = sets.entry(c.rules.clone()).or_insert_with(|| tbs::RuleSet::load(&root.join("rules"), &c.rules).unwrap());
        let got = set.translate(&c.text).cells;
        if got != c.want { bad.push(format!("{} [{}]: {} ({}) ≠ {} ({})", c.text, c.rules, got, tbs::cells::dots_of(&got), c.want, c.dots)); }
    }
    assert!(bad.is_empty(), "{} reported words translate wrongly again:\n{}", bad.len(), bad.join("\n"));
}
