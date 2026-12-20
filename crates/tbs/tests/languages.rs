//! The rule sets of other languages: every example in their rule files, checked against the rules of the file
//! it is written in (as `tbs examples` does).

use std::collections::HashMap;

fn check(set: &str) {
    let all = tbs::builtin::load(set).unwrap_or_else(|e| panic!("{set}: {e}"));
    let mut own: HashMap<String, tbs::RuleSet> = HashMap::new();
    let mut bad = vec![];
    let mut n = 0;
    for (src, pat, text, want) in all.examples() {
        let want = tbs::cells::cells(&want).unwrap_or(want);
        let rules = own.entry(src.clone()).or_insert_with(|| tbs::builtin::load(&src).unwrap());
        let got = rules.translate(&text).cells;
        n += 1;
        if got != want { bad.push(format!("{src} {pat:?}: {text} → {} expected {}", tbs::cells::dots_of(&got), tbs::cells::dots_of(&want))); }
    }
    assert!(n > 0, "{set}: no examples");
    assert!(bad.is_empty(), "{set}:\n{}", bad.join("\n"));
}

#[test]
fn vietnamese() { check("vi/g0"); }

#[test]
fn lao() { check("lo/g1"); }

#[test]
fn korean() { check("ko/std"); }

#[test]
fn japanese() { check("ja/kana"); }

#[test]
fn chinese() { check("zh/std"); }

#[test]
fn vietnamese_grade_1() { check("vi/g1"); }

#[test]
fn korean_roman_letters() { check("ko/roman"); }

#[test]
fn vietnamese_grade_2() { check("vi/g2"); }
