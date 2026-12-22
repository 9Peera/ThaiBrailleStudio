//! Corrections people make to the translation, kept and used again: a word whose braille was wrong (the right
//! braille), a word written or split wrongly (the right text, '|' for a word break), and words read back wrongly
//! from braille. They apply, narrowest first, for one document (beside it, "<name>.tbs-words.json"), for all of
//! a person's documents (in the settings folder), and for a team: approved corrections in a shared folder
//! (team-rules.json), with proposals from each person (proposals/<who>.json) for the approver.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The word was right, its braille wrong: `result` is braille.
    #[default]
    Braille,
    /// The word itself was wrong (OCR, spelling, split): `result` is text, '|' a word break.
    Text,
    /// Reading back: `source` is braille, `result` its print.
    Back,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub kind: Kind,
    pub source: String,
    pub result: String,
    /// The rule set it was made with, "*" for all.
    pub rules: String,
    pub by: String,
    pub date: String,
    pub approved_by: String,
    pub note: String,
}

impl Rule {
    /// A rule made with one rule set applies to sets of the same Thai grade (th-g2-ueb-g2 and th-g2-ebae);
    /// text rules apply everywhere.
    pub fn applies_to(&self, set: &str) -> bool {
        if self.rules == "*" || self.rules.is_empty() || self.rules == set || self.kind == Kind::Text { return true }
        let grade = |s: &str| s.split(['/', '-']).find(|p| p.starts_with('g')).map(|g| g.to_string());
        self.source.chars().any(crate::thai2::is_thai) && grade(&self.rules).is_some() && grade(&self.rules) == grade(set)
    }
}

fn read(path: &Path) -> Vec<Rule> { std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// Written to a temporary name and moved into place, so no one reads half a file.
fn write(path: &Path, rules: &[Rule]) -> Result<(), String> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(rules).unwrap()).map_err(|e| crate::trf!("บันทึกคำแก้ไม่ได้: {e}", "Could not save the corrections: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| crate::trf!("บันทึกคำแก้ไม่ได้: {e}", "Could not save the corrections: {e}"))
}

/// The same word of the same kind replaced, or added.
fn put(list: &mut Vec<Rule>, r: Rule) {
    list.retain(|x| !(x.kind == r.kind && x.source == r.source && (x.rules == r.rules || x.kind == Kind::Text)));
    if !r.result.is_empty() { list.push(r); }
}

pub fn user_path() -> Option<PathBuf> { crate::settings::Settings::default_path().and_then(|p| p.parent().map(|d| d.join("corrections.json"))) }
pub fn document_path(doc: &Path) -> PathBuf { let mut n = doc.as_os_str().to_os_string(); n.push(".tbs-words.json"); PathBuf::from(n) }

pub fn user() -> Vec<Rule> { user_path().map(|p| read(&p)).unwrap_or_default() }
pub fn document(doc: &Path) -> Vec<Rule> { read(&document_path(doc)) }

pub fn save_user(r: Rule) -> Result<(), String> {
    let p = user_path().ok_or(crate::tr!("ไม่พบโฟลเดอร์การตั้งค่า", "The settings folder was not found"))?;
    let mut l = read(&p);
    put(&mut l, r);
    write(&p, &l)
}

pub fn save_document(doc: &Path, r: Rule) -> Result<(), String> {
    let p = document_path(doc);
    let mut l = read(&p);
    put(&mut l, r);
    write(&p, &l)
}

pub fn remove_user(kind: Kind, source: &str) -> Result<(), String> {
    let p = user_path().ok_or(crate::tr!("ไม่พบโฟลเดอร์การตั้งค่า", "The settings folder was not found"))?;
    let mut l = read(&p);
    l.retain(|x| !(x.kind == kind && x.source == source));
    write(&p, &l)
}

/// Corrections from a file (an export of someone's): the words the person has no correction for added to
/// their own; their own corrections of the same words are kept. Returns how many were added.
pub fn import(file: &Path) -> Result<usize, String> {
    let incoming = read(file);
    if incoming.is_empty() { return Err(crate::tr!("ไม่พบคำแก้ในไฟล์นี้", "No corrections found in this file").into()) }
    merge_user(incoming)
}

/// As `import`, from rules in hand (a backup).
pub fn merge_user(incoming: Vec<Rule>) -> Result<usize, String> {
    let p = user_path().ok_or(crate::tr!("ไม่พบโฟลเดอร์การตั้งค่า", "The settings folder was not found"))?;
    let mut l = read(&p);
    let mut n = 0;
    for r in incoming { if !l.iter().any(|x| x.kind == r.kind && x.source == r.source) { l.push(r); n += 1; } }
    if n > 0 { write(&p, &l)?; }
    Ok(n)
}

pub fn export(file: &Path) -> Result<usize, String> { let l = user(); write(file, &l)?; Ok(l.len()) }

// ───────────────────────────── team ─────────────────────────────

/// A team's shared folder.
pub struct Team { pub folder: PathBuf }

#[derive(Clone, Debug, Serialize)]
pub struct Proposal { pub file: String, pub who: String, pub rule: Rule, /// What the team list says now for the word.
    pub team: Option<String> }

impl Team {
    pub fn new(folder: &str) -> Option<Team> { (!folder.trim().is_empty()).then(|| Team { folder: PathBuf::from(folder.trim()) }) }
    fn rules_path(&self) -> PathBuf { self.folder.join("team-rules.json") }
    fn proposals(&self) -> PathBuf { self.folder.join("proposals") }

    /// The approved corrections; none when the folder cannot be reached (translation goes on without them).
    pub fn approved(&self) -> Vec<Rule> { read(&self.rules_path()) }

    /// Corrections sent for approval (merged into this person's file): how many are new.
    pub fn propose(&self, rules: &[Rule], who: &str) -> Result<usize, String> {
        let name: String = who.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let p = self.proposals().join(format!("{}.json", if name.is_empty() { "user" } else { &name }));
        let mut l = read(&p);
        let team = self.approved();
        let mut n = 0;
        for r in rules {
            if team.iter().any(|t| t.kind == r.kind && t.source == r.source && t.result == r.result) { continue }
            if l.iter().any(|x| x.kind == r.kind && x.source == r.source && x.result == r.result) { continue }
            put(&mut l, Rule { by: who.to_string(), ..r.clone() });
            n += 1;
        }
        write(&p, &l)?;
        Ok(n)
    }

    pub fn pending(&self) -> Vec<Proposal> {
        let team = self.approved();
        let mut out = vec![];
        let Ok(rd) = std::fs::read_dir(self.proposals()) else { return out };
        let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map_or(false, |e| e == "json")).collect();
        files.sort();
        for f in files {
            let who = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            for r in read(&f) {
                let now = team.iter().find(|t| t.kind == r.kind && t.source == r.source).map(|t| t.result.clone());
                out.push(Proposal { file: f.display().to_string(), who: if r.by.is_empty() { who.clone() } else { r.by.clone() }, rule: r, team: now });
            }
        }
        out
    }

    /// Proposals approved (into the team list) or rejected; either way they leave the proposal files.
    pub fn decide(&self, items: &[(String, Rule)], approve: bool, by: &str) -> Result<usize, String> {
        let mut team = self.approved();
        let mut by_file: HashMap<String, Vec<Rule>> = HashMap::new();
        for (f, r) in items { by_file.entry(f.clone()).or_default().push(r.clone()); }
        for (f, rs) in &by_file {
            let p = PathBuf::from(f);
            let mut l = read(&p);
            l.retain(|x| !rs.iter().any(|r| r.kind == x.kind && r.source == x.source && r.result == x.result));
            write(&p, &l)?;
            if approve { for r in rs { put(&mut team, Rule { approved_by: by.to_string(), ..r.clone() }); } }
        }
        if approve { write(&self.rules_path(), &team)?; }
        Ok(items.len())
    }

    pub fn remove(&self, kind: Kind, source: &str) -> Result<(), String> {
        let mut team = self.approved();
        team.retain(|x| !(x.kind == kind && x.source == source));
        write(&self.rules_path(), &team)
    }
}

// ───────────────────────────── using them ─────────────────────────────

/// The corrections that apply to a document with a rule set, the narrowest first (document, own, team).
pub fn active(doc: Option<&Path>, set: &str, team_folder: &str) -> Vec<Rule> {
    let mut out: Vec<Rule> = vec![];
    let mut seen: HashSet<(Kind, String)> = HashSet::new();
    let team = Team::new(team_folder).map(|t| t.approved()).unwrap_or_default();
    for r in doc.map(document).unwrap_or_default().into_iter().chain(user()).chain(team) {
        if r.applies_to(set) && seen.insert((r.kind, r.source.clone())) { out.push(r); }
    }
    out
}

/// The braille of a correction's result: braille as it is, text translated (each part of a split alone).
fn cells_of(r: &Rule, set: &crate::RuleSet) -> String {
    match r.kind {
        Kind::Braille => crate::report::dots_to_cells(&r.result).unwrap_or_else(|_| r.result.clone()),
        _ => r.result.split('|').map(|p| set.translate(p).cells).collect(),
    }
}

/// The text with the corrections put in: each corrected word (a whole word: for Thai, where the dictionary with
/// the corrected words splits the text) replaced by its braille, which the translator passes through.
/// Text inside [[ ]] markers is left as it is.
pub fn apply(text: &str, rules: &[Rule], set: &crate::RuleSet) -> String {
    let forward: Vec<&Rule> = rules.iter().filter(|r| r.kind != Kind::Back && !r.source.is_empty()).collect();
    if forward.is_empty() { return text.to_string() }
    let map: HashMap<&str, String> = forward.iter().map(|r| (r.source.as_str(), cells_of(r, set))).collect();
    let thai: HashSet<String> = forward.iter().filter(|r| r.source.chars().any(crate::thai2::is_thai)).map(|r| r.source.clone()).collect();
    let other: Vec<&str> = forward.iter().filter(|r| !r.source.chars().any(crate::thai2::is_thai)).map(|r| r.source.as_str()).collect();
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut marker = 0;
    while i < c.len() {
        if c[i] == '[' && c.get(i + 1) == Some(&'[') { marker += 1; out.push_str("[["); i += 2; continue }
        if c[i] == ']' && c.get(i + 1) == Some(&']') && marker > 0 { marker -= 1; out.push_str("]]"); i += 2; continue }
        if marker > 0 { out.push(c[i]); i += 1; continue }
        if crate::thai2::is_thai(c[i]) && !thai.is_empty() {
            let j = (i..c.len()).find(|&k| !crate::thai2::is_thai(c[k])).unwrap_or(c.len());
            let run: String = c[i..j].iter().collect();
            if thai.iter().any(|w| run.contains(w.as_str())) {
                for (a, b) in crate::repair::words_with(&c[i..j], &thai) {
                    let w: String = c[i + a..i + b].iter().collect();
                    match map.get(w.as_str()) { Some(cells) => out.push_str(cells), None => out.push_str(&w) }
                }
            } else { out.push_str(&run); }
            i = j;
            continue;
        }
        if c[i].is_alphanumeric() && !other.is_empty() && (i == 0 || !c[i - 1].is_alphanumeric()) {
            let j = (i..c.len()).find(|&k| !(c[k].is_alphanumeric() || c[k] == '\'' || c[k] == '-')).unwrap_or(c.len());
            let w: String = c[i..j].iter().collect();
            match map.get(w.as_str()) { Some(cells) => out.push_str(cells), None => out.push_str(&w) }
            i = j;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// The back-translation corrections: braille word → print. Choices remembered while reading back come
/// first, then braille corrections read the other way (the cells a word was corrected to read as the word).
/// The narrowest rule (document, then user, then team) wins.
pub fn back_words(rules: &[Rule]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for r in rules.iter().filter(|r| r.kind == Kind::Back) { m.entry(r.source.clone()).or_insert_with(|| r.result.clone()); }
    for r in rules.iter().filter(|r| r.kind == Kind::Braille) { m.entry(crate::report::dots_to_cells(&r.result).unwrap_or_else(|_| r.result.clone())).or_insert_with(|| r.source.clone()); }
    m
}

#[cfg(all(test, feature = "builtin-rules"))]
mod tests {
    use super::*;
    #[test]
    fn corrected_words() {
        let set = crate::builtin::load("sets/th-g2-ueb-g2").unwrap();
        let rules = vec![
            Rule { kind: Kind::Braille, source: "ตา".into(), result: "12".into(), ..Default::default() },
            Rule { kind: Kind::Text, source: "ถูกวาง".into(), result: "ถูก|วาง".into(), ..Default::default() },
            Rule { kind: Kind::Braille, source: "cat".into(), result: "⠉⠁⠞".into(), ..Default::default() },
        ];
        let t = apply("ตาก ตา ถูกวาง cat category [[หน้า ตา]]", &rules, &set);
        assert!(t.starts_with("ตาก ⠃ "), "{t}");
        assert!(t.contains(&(set.translate("ถูก").cells + &set.translate("วาง").cells)), "{t}");
        assert!(t.contains(" ⠉⠁⠞ category [[หน้า ตา]]"), "{t}");
        let back = crate::back::Back::of("sets/th-g2-ueb-g2").unwrap();
        let mut w = back_words(&rules);
        assert_eq!(w.get("⠃").map(String::as_str), Some("ตา"));
        w.insert("⠃".into(), "ต๊ะ".into());
        let r = back.pages_corrected(&[vec!["⠃⠀⠉⠁⠞".into()]], Default::default(), w);
        assert!(r.text.starts_with("ต๊ะ cat"), "{}", r.text);
        // inside a Thai run with no blank
        let fix = vec![Rule { kind: Kind::Braille, source: "มานะ".into(), result: "134-1-1345-1".into(), ..Default::default() }];
        let cells = set.translate("นายมานะไปตลาด").cells;
        let cells = cells.replace(&set.translate("มานะ").cells, "⠍⠁⠝⠁");
        let r = back.pages_corrected(&[vec![cells]], Default::default(), back_words(&fix));
        assert!(r.text.starts_with("นายมานะไปตลาด"), "{}", r.text);
        assert!(Rule { source: "แมว".into(), rules: "sets/th-g2-ueb-g2".into(), ..Default::default() }.applies_to("sets/th-g2-ebae-g2"));
        assert!(!Rule { source: "แมว".into(), rules: "sets/th-g2-ueb-g2".into(), ..Default::default() }.applies_to("sets/th-g1-ueb-g1"));
    }

    #[test]
    fn team_folder() {
        let dir = std::env::temp_dir().join(format!("tbs-team-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Team::new(dir.to_str().unwrap()).unwrap();
        assert!(t.approved().is_empty());
        let r = Rule { kind: Kind::Braille, source: "นามสกุล".into(), result: "⠝⠍".into(), rules: "*".into(), ..Default::default() };
        assert_eq!(t.propose(&[r.clone()], "ครูสมชาย").unwrap(), 1);
        assert_eq!(t.propose(&[r.clone()], "ครูสมชาย").unwrap(), 0);
        let p = t.pending();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].who, "ครูสมชาย");
        t.decide(&[(p[0].file.clone(), p[0].rule.clone())], true, "ผู้อนุมัติ").unwrap();
        assert!(t.pending().is_empty());
        assert_eq!(t.approved()[0].approved_by, "ผู้อนุมัติ");
        assert_eq!(active(None, "th/g1", dir.to_str().unwrap()).iter().filter(|x| x.source == "นามสกุล").count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
