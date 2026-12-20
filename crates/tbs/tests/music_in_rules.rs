//! Music through the rule sets: a music-only set, music inside a Thai document, line breaks.

use std::path::PathBuf;
use tbs::{cells, RuleSet};

fn rules() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rules") }
fn set(name: &str) -> RuleSet { RuleSet::load(&rules(), name).expect("rules") }

#[test]
fn abc_set_writes_the_whole_text_as_music() {
    let t = set("music/abc").translate("M:4/4\nL:1/4\nK:C\nCDEF|GABc|]");
    let lines: Vec<String> = t.cells.lines().map(cells::dots_of).collect();
    assert_eq!(lines, vec!["3456-145-256", "5-1456-156-1246-12456-0-1256-246-2456-1456-126-13"]);
}

#[test]
fn music_inside_a_thai_document() {
    // the tune between ```abc fences becomes music lines; the letters of the tune take no capital signs;
    // the Thai lines around it and the line breaks stay
    let t = set("sets/th-g2-ueb-g2").translate("ก\n```abc\nL:1/4\nK:C\nCDEF|G4|]\n```\nข");
    let lines: Vec<String> = t.cells.lines().map(cells::dots_of).collect();
    assert_eq!(lines, vec!["1245", "5-1456-156-1246-12456-0-12356-126-13", "13"]);
}

#[test]
fn thai_notation_inside_a_document() {
    let t = set("th/g1").translate("<โน้ตไทย>---ด ---ร</โน้ตไทย>");
    let g1 = set("th/g1");
    let want = format!("{}\u{2800}{}", g1.translate("---ด").cells, g1.translate("---ร").cells);
    assert_eq!(t.cells, want);
}
