//! Braille rule files (TOML) and their compiled form.
//!
//! A rule file:
//! ```toml
//! name = "th-g1"
//! include = ["th/g0"]                 # other rule files first; rules here win over them
//! exceptions = ["th/g1-words"]        # loaded after this file; their rules win over the ones here
//!
//! [classes]
//! consonant = "ก-ฮ"                   # characters and ranges
//! tone = "่้๊๋"
//!
//! [chars]                             # one character (or a fixed string) → cells
//! "ก" = "1245"
//!
//! [[rule]]                            # a pattern with classes, captures and context
//! match = "เ({consonant}+)({tone}?)า"
//! braille = "$1 1246 $2"              # cells and translated captures
//! before = "!{thai}"                  # conditions on the character before / after the match
//! examples = [["เกา", "⠛⠖"]]
//! ```
//! The longest match wins; between matches of the same length the rule defined later wins.

use crate::cells;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct RuleError(pub String);

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for RuleError {}

fn err<T>(msg: impl Into<String>) -> Result<T, RuleError> { Err(RuleError(msg.into())) }

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileRule {
    #[serde(rename = "match")]
    pattern: String,
    braille: String,
    #[serde(default)]
    before: Option<String>,
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    examples: Vec<[String; 2]>,
    /// Applies only when the text just before was matched by a rule of one character
    /// (not by a longer rule such as a compound vowel or a contraction).
    #[serde(default)]
    after_single: bool,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    include: Vec<String>,
    /// Rule files loaded after this file's own rules, so their rules win ties (word exceptions).
    #[serde(default)]
    exceptions: Vec<String>,
    #[serde(default)]
    classes: BTreeMap<String, String>,
    /// Pattern pieces with alternatives: `<C>` in a pattern = each alternative in turn (one rule each).
    #[serde(default)]
    macros: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    chars: BTreeMap<String, String>,
    #[serde(default, rename = "rule")]
    rules: Vec<FileRule>,
    #[serde(default)]
    capitals: Option<FileCapitals>,
    #[serde(default)]
    words: Option<FileWords>,
    /// `[[pass]]`: after translating, cells `from` become `to` (same number of cells), left to right.
    #[serde(default, rename = "pass")]
    passes: Vec<FilePass>,
    /// Thai grade 2 of the national standard (see thai2.rs).
    #[serde(default)]
    thai_g2: Option<FileThaiG2>,
    /// Mathematics in Nemeth Code (see nemeth.rs).
    #[serde(default)]
    math: Option<FileMath>,
    /// Braille music (see music.rs).
    #[serde(default)]
    music: Option<FileMusic>,
    /// Steps that prepare the text for the rules (see langs.rs): "vi-tones", "hangul", "zh-pinyin".
    #[serde(default)]
    prepare: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileMusic {
    /// The whole text is music in this notation: "abc", "musicxml" or "thai".
    #[serde(default)]
    whole: Option<String>,
    /// Music in ordinary text: [opening, closing, notation].
    #[serde(default)]
    delimiters: Vec<[String; 3]>,
    /// Cells per line.
    #[serde(default)]
    width: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileMath {
    /// The whole text is mathematics.
    #[serde(default)]
    whole: Option<bool>,
    /// Math spans in ordinary text: [opening, closing].
    #[serde(default)]
    delimiters: Vec<[String; 2]>,
    /// Signs written with a space before and after: character → dots.
    #[serde(default)]
    relations: BTreeMap<String, String>,
    /// Signs written without spaces: character → dots.
    #[serde(default)]
    signs: BTreeMap<String, String>,
    /// Greek letter → the Latin letter written after the Greek indicator.
    #[serde(default)]
    greek: BTreeMap<String, String>,
    #[serde(default)]
    functions: Vec<String>,
    /// Signs followed by a space (∠ △): character → dots.
    #[serde(default)]
    shapes: BTreeMap<String, String>,
    /// LaTeX command (without \\) → character.
    #[serde(default)]
    latex: BTreeMap<String, String>,
    #[serde(default)]
    examples: Vec<[String; 2]>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileThaiG2 {
    /// Kinds in use: phrase, attached, word, part, rhyme (all when not given).
    #[serde(default)]
    kinds: Option<Vec<String>>,
    /// Words for word segmentation.
    #[serde(default)]
    lexicon: Vec<String>,
    #[serde(default)]
    rhyme: Vec<FileRhyme>,
    #[serde(default)]
    part: Vec<FileEntry>,
    #[serde(default)]
    word: Vec<FileEntry>,
    #[serde(default)]
    attached: Vec<FileEntry>,
    #[serde(default)]
    phrase: Vec<FileEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRhyme {
    pattern: String,
    braille: String,
    place: String,
    #[serde(default)]
    tone_free: bool,
    #[serde(default)]
    example: Option<[String; 2]>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileEntry {
    text: String,
    braille: String,
    #[serde(default)]
    example: Option<[String; 2]>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePass { from: String, to: String, #[serde(default)] note: Option<String> }

/// `[capitals]`: indicators in dots and the classes they work on (see capitals.rs).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCapitals {
    letter: String,
    word: String,
    #[serde(default)]
    word_end: String,
    #[serde(default)]
    passage: String,
    #[serde(default)]
    passage_end: String,
    #[serde(default)]
    passage_words: usize,
    upper: String,
    lower: String,
    #[serde(default)]
    caseless: Option<String>,
    #[serde(default)]
    before_caps: String,
}

/// A set of characters: single characters and ranges.
#[derive(Clone, Debug, Default)]
pub struct CharClass {
    ranges: Vec<(char, char)>,
}

impl CharClass {
    fn parse(spec: &str) -> Self {
        let v: Vec<char> = spec.chars().collect();
        let mut ranges = Vec::new();
        let mut i = 0;
        while i < v.len() {
            if i + 2 < v.len() && v[i + 1] == '-' {
                ranges.push((v[i], v[i + 2]));
                i += 3;
            } else {
                ranges.push((v[i], v[i]));
                i += 1;
            }
        }
        CharClass { ranges }
    }
    pub fn contains(&self, c: char) -> bool { self.ranges.iter().any(|&(a, b)| c >= a && c <= b) }
    fn extend(&mut self, other: &CharClass) { self.ranges.extend_from_slice(&other.ranges) }
}

#[derive(Clone, Debug)]
enum Node {
    Lit(char),
    Class { class: usize, min: u32, max: u32 },
    Open(usize),
    Close(usize),
}

/// A condition on the character next to a match.
#[derive(Clone, Debug)]
enum Cond {
    /// The neighbour is in the class (false at the edge of the text).
    In(usize),
    /// The neighbour is not in the class (true at the edge of the text).
    NotIn(usize),
    /// The neighbour is this character.
    Is(char),
    IsNot(char),
    /// No neighbour (edge of the text).
    Edge,
    NotEdge,
    /// "|": the match stands alone as a word ([words] in the rule file says what may come between).
    Word,
}

/// `[words]`: what lets a group of letters "stand alone" (UEB 2.6): a space, a dash or the edge
/// of the text, with only opening marks (`lead`) before it or closing marks (`trail`) after it.
#[derive(Clone, Debug, Default)]
pub(crate) struct WordBounds { lead: CharClass, trail: CharClass, space: CharClass }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileWords { lead: String, trail: String, space: String }

#[derive(Clone, Debug)]
enum Out {
    Cells(String),
    Capture(usize),
    /// "$1@en/comp": the capture translated by another rule set (e.g. a web address in computer braille).
    CaptureIn(usize, String),
}

#[derive(Clone, Debug)]
pub struct Rule {
    nodes: Vec<Node>,
    out: Vec<Out>,
    before: Vec<Vec<Cond>>,
    after: Vec<Vec<Cond>>,
    first: Option<char>,
    after_single: bool,
    pub source: String,
    pub pattern: String,
    pub examples: Vec<(String, String)>,
}

/// Compiled rules of one braille code (e.g. Thai grade 1 with English UEB grade 1).
#[derive(Clone, Debug, Default)]
pub struct RuleSet {
    pub name: String,
    pub description: String,
    classes: Vec<CharClass>,
    class_ids: HashMap<String, usize>,
    macros: HashMap<String, Vec<String>>,
    pub(crate) rules: Vec<Rule>,
    pub(crate) capitals: Option<crate::capitals::Capitals>,
    /// Rule sets named by "$n@name" in outputs.
    pub(crate) others: HashMap<String, RuleSet>,
    words: Option<WordBounds>,
    /// Cell rewrites applied to the finished output (pairs of equal length).
    pub(crate) passes: Vec<(Vec<char>, Vec<char>)>,
    by_first: HashMap<char, Vec<usize>>,
    any_first: Vec<usize>,
    /// Thai grade 2 of the national standard, applied before the rules (see thai2.rs).
    pub(crate) thai2: Option<crate::thai2::ThaiG2>,
    /// Examples of `[thai_g2]` entries: (text, dots, file).
    pub(crate) thai2_examples: Vec<(String, String, String)>,
    /// Mathematics in Nemeth Code (see nemeth.rs).
    pub(crate) math: Option<crate::nemeth::Nemeth>,
    /// Braille music (see music.rs).
    pub(crate) music: Option<crate::music::MusicConf>,
    /// Steps that prepare the text before the rules (langs.rs), in order.
    pub(crate) prepare: Vec<String>,
}

impl RuleSet {
    /// Loads a rule file (and its includes) from a folder of rule files: `name` = "th/g1" → `<dir>/th/g1.toml`.
    pub fn load(dir: &Path, name: &str) -> Result<RuleSet, RuleError> {
        let mut set = RuleSet { name: name.to_string(), ..Default::default() };
        let mut seen = Vec::new();
        set.load_file(dir, name, &mut seen)?;
        set.index();
        for o in set.other_names() {
            let sub = RuleSet::load(dir, &o)?;
            set.others.insert(o, sub);
        }
        Ok(set)
    }

    /// Compiles rule files given as text (name → TOML), e.g. rules built into the program.
    pub fn from_sources(sources: &HashMap<String, String>, name: &str) -> Result<RuleSet, RuleError> {
        let mut set = RuleSet { name: name.to_string(), ..Default::default() };
        let mut seen = Vec::new();
        set.load_text(&|n: &str| sources.get(n).cloned().ok_or_else(|| RuleError(format!("no rule file {n}"))), name, &mut seen)?;
        set.index();
        for o in set.other_names() {
            let sub = RuleSet::from_sources(sources, &o)?;
            set.others.insert(o, sub);
        }
        Ok(set)
    }

    fn load_file(&mut self, dir: &Path, name: &str, seen: &mut Vec<String>) -> Result<(), RuleError> {
        let read = |n: &str| -> Result<String, RuleError> {
            let path: PathBuf = dir.join(format!("{n}.toml"));
            std::fs::read_to_string(&path).map_err(|e| RuleError(format!("{}: {e}", path.display())))
        };
        self.load_text(&read, name, seen)
    }

    fn load_text(&mut self, read: &dyn Fn(&str) -> Result<String, RuleError>, name: &str, seen: &mut Vec<String>) -> Result<(), RuleError> {
        if seen.iter().any(|s| s == name) {
            return Ok(());
        }
        seen.push(name.to_string());
        let text = read(name)?;
        let file: RuleFile = toml::from_str(&text).map_err(|e| RuleError(format!("{name}: {e}")))?;
        for inc in &file.include {
            self.load_text(read, inc, seen)?;
        }
        if let Some(d) = &file.description {
            self.description = d.clone();
        }
        let _ = &file.name;
        for (k, v) in &file.classes {
            let spec = self.expand_class(v);
            match self.class_ids.get(k) {
                Some(&id) => self.classes[id] = spec,
                None => {
                    self.class_ids.insert(k.clone(), self.classes.len());
                    self.classes.push(spec);
                }
            }
        }
        for (k, v) in &file.macros {
            self.macros.insert(k.clone(), v.clone());
        }
        for (text, braille) in &file.chars {
            let pattern: String = text.chars().flat_map(|c| if "{}()\\?+*".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
            let rule = self.compile(&pattern, braille, None, None, name, vec![])?;
            self.rules.push(rule);
        }
        for r in &file.rules {
            let ex: Vec<(String, String)> = r.examples.iter().map(|[a, b]| (a.clone(), b.clone())).collect();
            for (k, pattern) in self.expand_macros(&r.pattern).into_iter().enumerate() {
                let mut rule = self.compile(&pattern, &r.braille, r.before.as_deref(), r.after.as_deref(), name, if k == 0 { ex.clone() } else { vec![] })?;
                rule.after_single = r.after_single;
                self.rules.push(rule);
            }
            let _ = &r.note;
        }
        for p in &file.passes {
            let (f, t) = (crate::cells::cells(&p.from), crate::cells::cells(&p.to));
            let (Some(f), Some(t)) = (f, t) else { return Err(RuleError(format!("{name}: [[pass]] bad cells"))) };
            let (f, t): (Vec<char>, Vec<char>) = (f.chars().collect(), t.chars().collect());
            if f.len() != t.len() || f.is_empty() { return Err(RuleError(format!("{name}: [[pass]] from and to need the same number of cells"))); }
            let _ = &p.note;
            self.passes.push((f, t));
        }
        if let Some(m) = &file.music {
            let g = self.music.get_or_insert_with(Default::default);
            let notation = |n: &str| crate::music::Notation::parse(n).ok_or_else(|| RuleError(format!("{name}: [music] unknown notation {n:?}")));
            if let Some(w) = &m.whole { g.whole = Some(notation(w)?); }
            for [o, c, n] in &m.delimiters { g.delimiters.push((o.clone(), c.clone(), notation(n)?)); }
            if let Some(w) = m.width { g.width = w; }
        }
        if let Some(m) = &file.math {
            let g = self.math.get_or_insert_with(Default::default);
            let one = |k: &str, what: &str| -> Result<char, RuleError> {
                let mut it = k.chars();
                match (it.next(), it.next()) { (Some(c), None) => Ok(c), _ => err(format!("{name}: [math.{what}] {k:?} is not one character")) }
            };
            let cells = |dd: &str| crate::cells::cells(dd).ok_or_else(|| RuleError(format!("{name}: [math] bad dots {dd:?}")));
            if let Some(w) = m.whole { g.whole = w; }
            for [o, c] in &m.delimiters { g.delimiters.push((o.clone(), c.clone())); }
            for (k, v) in &m.relations { g.relations.insert(one(k, "relations")?, cells(v)?); }
            for (k, v) in &m.signs { g.signs.insert(one(k, "signs")?, cells(v)?); }
            for (k, v) in &m.greek { g.greek.insert(one(k, "greek")?, cells(v)?); }
            for (k, v) in &m.shapes { g.shapes.insert(one(k, "shapes")?, cells(v)?); }
            for f in &m.functions { g.functions.insert(f.clone()); }
            for (k, v) in &m.latex { g.latex.insert(k.clone(), one(v, "latex")?); }
            for [a, b] in &m.examples { self.thai2_examples.push((a.clone(), b.clone(), name.to_string())); }
        }
        if let Some(t) = &file.thai_g2 {
            let g = self.thai2.get_or_insert_with(Default::default);
            let cells = |d: &str| crate::cells::cells(d).ok_or_else(|| RuleError(format!("{name}: [thai_g2] bad dots {d:?}")));
            if let Some(k) = &t.kinds { g.kinds = k.clone(); }
            for w in &t.lexicon { g.add_lex(w); }
            for r in &t.rhyme {
                let before = match r.place.as_str() { "before" => true, "after" => false, p => return err(format!("{name}: rhyme {}: place {p:?} (before or after)", r.pattern)) };
                g.add_rhyme(&r.pattern, cells(&r.braille)?, before, r.tone_free).map_err(|e| RuleError(format!("{name}: {e}")))?;
                if let Some([a, b]) = &r.example { self.thai2_examples.push((a.clone(), b.clone(), name.to_string())); }
                let _ = &r.note;
            }
            for (list, kind) in [(&t.part, 0), (&t.word, 1), (&t.attached, 2), (&t.phrase, 3)] {
                for e in list {
                    let c = cells(&e.braille)?;
                    match kind { 0 => g.add_part(&e.text, c), 1 => g.add_word(&e.text, c), 2 => g.add_attached(&e.text, c), _ => g.add_phrase(&e.text, c) }
                    let [a, b] = e.example.clone().unwrap_or([e.text.clone(), e.braille.clone()]);
                    self.thai2_examples.push((a, b, name.to_string()));
                    let _ = &e.note;
                }
            }
        }
        for p in &file.prepare {
            if !crate::langs::STEPS.contains(&p.as_str()) { return err(format!("{name}: prepare {p:?}: {}", crate::langs::STEPS.join(", "))) }
            if !self.prepare.contains(p) { self.prepare.push(p.clone()); }
        }
        if let Some(w) = &file.words {
            self.words = Some(WordBounds { lead: CharClass::parse(&w.lead), trail: CharClass::parse(&w.trail), space: CharClass::parse(&w.space) });
        }
        if let Some(c) = &file.capitals {
            let cells = |d: &str| -> Result<String, RuleError> {
                if d.is_empty() { Ok(String::new()) } else { crate::cells::cells(d).ok_or_else(|| RuleError(format!("{name}: [capitals] bad dots {d:?}"))) }
            };
            let class = |n: &str| self.class(n, &format!("{name}: [capitals]"));
            self.capitals = Some(crate::capitals::Capitals {
                letter: cells(&c.letter)?, word: cells(&c.word)?, word_end: cells(&c.word_end)?,
                passage: cells(&c.passage)?, passage_end: cells(&c.passage_end)?, passage_words: c.passage_words,
                upper: class(&c.upper)?, lower: class(&c.lower)?,
                caseless: match &c.caseless { Some(n) => class(n)?, None => usize::MAX },
                before_caps: c.before_caps.split('|').filter(|x| !x.trim().is_empty()).map(|x| cells(x.trim())).collect::<Result<_, _>>()?,
            });
        }
        for inc in &file.exceptions {
            self.load_text(read, inc, seen)?;
        }
        Ok(())
    }

    /// "เ<C>า" → one pattern per alternative of macro C (all combinations when several macros are used).
    fn expand_macros(&self, pattern: &str) -> Vec<String> {
        let mut out = vec![String::new()];
        let mut rest = pattern;
        while let Some(i) = rest.find('<') {
            let Some(j) = rest[i..].find('>') else { break };
            let name = &rest[i + 1..i + j];
            let Some(alts) = self.macros.get(name) else {
                for o in out.iter_mut() { o.push_str(&rest[..i + j + 1]); }
                rest = &rest[i + j + 1..];
                continue;
            };
            let prefix = &rest[..i];
            out = out.iter().flat_map(|o| alts.iter().map(move |a| format!("{o}{prefix}{a}"))).collect();
            rest = &rest[i + j + 1..];
        }
        for o in out.iter_mut() { o.push_str(rest); }
        out
    }

    /// A class may name other classes: "{consonant}{vowel}ๆ".
    fn expand_class(&self, spec: &str) -> CharClass {
        let mut out = CharClass::default();
        let mut rest = String::new();
        let mut s = spec;
        while let Some(i) = s.find('{') {
            rest.push_str(&s[..i]);
            if let Some(j) = s[i..].find('}') {
                let name = &s[i + 1..i + j];
                if let Some(&id) = self.class_ids.get(name) {
                    out.extend(&self.classes[id]);
                }
                s = &s[i + j + 1..];
            } else {
                rest.push_str(&s[i..]);
                s = "";
            }
        }
        rest.push_str(s);
        out.extend(&CharClass::parse(&rest));
        out
    }

    fn class(&self, name: &str, ctx: &str) -> Result<usize, RuleError> {
        self.class_ids.get(name).copied().ok_or_else(|| RuleError(format!("{ctx}: unknown class {{{name}}}")))
    }

    fn compile(&self, pattern: &str, braille: &str, before: Option<&str>, after: Option<&str>, source: &str, examples: Vec<(String, String)>)
        -> Result<Rule, RuleError> {
        let ctx = format!("{source}: \"{pattern}\"");
        let v: Vec<char> = pattern.chars().collect();
        let mut nodes = Vec::new();
        let (mut groups, mut open) = (0usize, Vec::new());
        let mut i = 0;
        while i < v.len() {
            match v[i] {
                '\\' if i + 1 < v.len() => { nodes.push(Node::Lit(v[i + 1])); i += 2; }
                '(' => { nodes.push(Node::Open(groups)); open.push(groups); groups += 1; i += 1; }
                ')' => {
                    let g = match open.pop() { Some(g) => g, None => return err(format!("{ctx}: ')' without '('")) };
                    nodes.push(Node::Close(g));
                    i += 1;
                }
                '{' => {
                    let j = match v[i..].iter().position(|&c| c == '}') { Some(j) => i + j, None => return err(format!("{ctx}: '{{' without '}}'")) };
                    let name: String = v[i + 1..j].iter().collect();
                    let class = self.class(&name, &ctx)?;
                    let (min, max, skip) = match v.get(j + 1) {
                        Some('?') => (0, 1, 2),
                        Some('+') => (1, u32::MAX, 2),
                        Some('*') => (0, u32::MAX, 2),
                        _ => (1, 1, 1),
                    };
                    nodes.push(Node::Class { class, min, max });
                    i = j + skip;
                }
                c => { nodes.push(Node::Lit(c)); i += 1; }
            }
        }
        if !open.is_empty() {
            return err(format!("{ctx}: '(' without ')'"));
        }
        if !nodes.iter().any(|n| matches!(n, Node::Lit(_) | Node::Class { min: 1.., .. })) {
            return err(format!("{ctx}: the pattern can match nothing"));
        }
        let mut out = Vec::new();
        for tok in braille.split_whitespace() {
            if let Some(n) = tok.strip_prefix('$') {
                let (n, other) = match n.split_once('@') { Some((a, b)) => (a, Some(b)), None => (n, None) };
                let g: usize = n.parse().map_err(|_| RuleError(format!("{ctx}: bad capture {tok}")))?;
                if g == 0 || g > groups {
                    return err(format!("{ctx}: there is no capture {tok}"));
                }
                out.push(match other { Some(o) => Out::CaptureIn(g - 1, o.to_string()), None => Out::Capture(g - 1) });
            } else {
                match cells::cells(tok) {
                    Some(c) => out.push(Out::Cells(c)),
                    None => return err(format!("{ctx}: bad cells \"{tok}\" (dots 1–8, cells joined with '-')")),
                }
            }
        }
        let first = match nodes.iter().find(|n| !matches!(n, Node::Open(_) | Node::Close(_))) {
            Some(Node::Lit(c)) => Some(*c),
            _ => None,
        };
        Ok(Rule {
            before: self.conditions(before, &ctx)?,
            after: self.conditions(after, &ctx)?,
            nodes, out, first,
            source: source.to_string(), pattern: pattern.to_string(), examples, after_single: false,
        })
    }

    /// A context is one or more sequences separated by spaces, all of which must hold.
    /// A sequence lists characters in text order: before = "{digit}," means the two characters
    /// just before the match are a digit and then a comma; after = "{digit}" the one just after.
    /// "!" negates the next element; "^" or "$" = edge of the text.
    fn conditions(&self, spec: Option<&str>, ctx: &str) -> Result<Vec<Vec<Cond>>, RuleError> {
        let mut out = Vec::new();
        for tok in spec.unwrap_or("").split_whitespace() {
            let mut seq = Vec::new();
            let mut cs = tok.chars().peekable();
            while let Some(mut c) = cs.next() {
                let neg = c == '!';
                if neg {
                    c = cs.next().ok_or_else(|| RuleError(format!("{ctx}: \"!\" at the end of a context")))?;
                }
                if c == '|' && !neg {
                    seq.push(Cond::Word);
                } else if c == '^' || c == '$' {
                    seq.push(if neg { Cond::NotEdge } else { Cond::Edge });
                } else if c == '{' {
                    let name: String = cs.by_ref().take_while(|&x| x != '}').collect();
                    let k = self.class(&name, ctx)?;
                    seq.push(if neg { Cond::NotIn(k) } else { Cond::In(k) });
                } else {
                    let c = if c == '\\' { cs.next().unwrap_or('\\') } else { c };
                    seq.push(if neg { Cond::IsNot(c) } else { Cond::Is(c) });
                }
            }
            out.push(seq);
        }
        Ok(out)
    }

    fn index(&mut self) {
        self.by_first.clear();
        self.any_first.clear();
        for (i, r) in self.rules.iter().enumerate() {
            match r.first {
                Some(c) => self.by_first.entry(c).or_default().push(i),
                None => match self.first_chars(r) {
                    // a rule that starts with a small class is listed under each of its characters
                    Some(cs) => for c in cs { self.by_first.entry(c).or_default().push(i) },
                    None => self.any_first.push(i),
                },
            }
        }
        for v in self.by_first.values_mut() { v.sort_unstable(); v.dedup(); }
    }

    /// The characters a rule can start with, when there are few enough to list.
    fn first_chars(&self, r: &Rule) -> Option<Vec<char>> {
        for n in &r.nodes {
            match n {
                Node::Open(_) | Node::Close(_) => continue,
                Node::Lit(c) => return Some(vec![*c]),
                Node::Class { class, min, .. } if *min >= 1 => {
                    let cl = &self.classes[*class];
                    let size: u32 = cl.ranges.iter().map(|(a, b)| (*b as u32).saturating_sub(*a as u32) + 1).sum();
                    if size > 4096 { return None; }
                    return Some(cl.ranges.iter().flat_map(|(a, b)| *a..=*b).collect());
                }
                _ => return None,
            }
        }
        None
    }

    pub fn rule_count(&self) -> usize { self.rules.len() }

    /// The best rule at `pos`: (rule, end, captures as (start, end) per group).
    /// `prev_len`: characters matched by the rule just before `pos` (0 = none).
    pub(crate) fn best_at(&self, text: &[char], pos: usize, exclude: &[usize], prev_len: usize, no_wrap: Option<usize>) -> Option<(usize, usize, Vec<(usize, usize)>)> {
        let mut best: Option<(usize, usize, Vec<(usize, usize)>)> = None;
        // a literal in a rule also matches the capital of that letter: "and" matches "And" and "AND"
        // (the capital indicators come from [capitals])
        let low = fold(text[pos]);
        let folded = if low != text[pos] { self.by_first.get(&low) } else { None };
        let candidates = self.by_first.get(&text[pos]).into_iter().flatten().chain(folded.into_iter().flatten()).chain(self.any_first.iter());
        for &ri in candidates {
            if exclude.contains(&ri) { continue; }
            let r = &self.rules[ri];
            if r.after_single && prev_len != 1 { continue; }
            if !self.before_ok(&r.before, text, pos) {
                continue;
            }
            let mut caps = vec![(usize::MAX, usize::MAX); r.nodes.len()];
            if let Some(end) = self.match_nodes(r, &r.nodes, 0, text, pos, &mut caps) {
                if end == pos || (no_wrap == Some(end) && r.out.iter().any(|o| matches!(o, Out::Capture(_) | Out::CaptureIn(..)))) {
                    continue;
                }
                let better = match &best {
                    None => true,
                    Some((bi, be, _)) => end > *be || (end == *be && ri > *bi),
                };
                if better {
                    best = Some((ri, end, caps));
                }
            }
        }
        best
    }

    fn before_ok(&self, seqs: &[Vec<Cond>], text: &[char], pos: usize) -> bool {
        seqs.iter().all(|seq| if matches!(seq.as_slice(), [Cond::Word]) { self.word_edge(text, pos, false) } else { seq.iter().rev().enumerate().all(|(k, c)| self.cond_ok(c, pos.checked_sub(k + 1).and_then(|i| text.get(i)).copied())) })
    }

    fn after_ok(&self, seqs: &[Vec<Cond>], text: &[char], pos: usize) -> bool {
        seqs.iter().all(|seq| if matches!(seq.as_slice(), [Cond::Word]) { self.word_edge(text, pos, true) } else {
            seq.iter().enumerate().all(|(k, c)| self.cond_ok(c, text.get(pos + k).copied())) })
    }

    /// Does a word end (forward) or start (backward) at `pos`?
    fn word_edge(&self, text: &[char], pos: usize, forward: bool) -> bool {
        let Some(w) = &self.words else { return true };
        if forward {
            let mut i = pos;
            while i < text.len() && w.trail.contains(text[i]) { i += 1; }
            i == text.len() || w.space.contains(text[i])
        } else {
            let mut i = pos;
            while i > 0 && w.lead.contains(text[i - 1]) { i -= 1; }
            i == 0 || w.space.contains(text[i - 1])
        }
    }

    fn cond_ok(&self, cond: &Cond, c: Option<char>) -> bool {
        match (cond, c) {
            (Cond::Edge, c) => c.is_none(),
            (Cond::NotEdge, c) => c.is_some(),
            (Cond::In(k), Some(ch)) => self.classes[*k].contains(ch),
            (Cond::In(_), None) => false,
            (Cond::NotIn(k), Some(ch)) => !self.classes[*k].contains(ch),
            (Cond::NotIn(_), None) => true,
            (Cond::Is(x), Some(ch)) => *x == ch,
            (Cond::Is(_), None) => false,
            (Cond::IsNot(x), Some(ch)) => *x != ch,
            (Cond::IsNot(_), None) => true,
            (Cond::Word, _) => true,
        }
    }

    /// Backtracking match of nodes[ni..] at pos; greedy quantifiers. Returns the end of the whole match.
    fn match_nodes(&self, r: &Rule, nodes: &[Node], ni: usize, text: &[char], pos: usize, caps: &mut Vec<(usize, usize)>) -> Option<usize> {
        if ni == nodes.len() {
            return if self.after_ok(&r.after, text, pos) { Some(pos) } else { None };
        }
        match &nodes[ni] {
            Node::Lit(c) => {
                match text.get(pos) {
                    Some(t) if t == c || fold(*t) == *c => self.match_nodes(r, nodes, ni + 1, text, pos + 1, caps),
                    _ => None,
                }
            }
            Node::Open(g) => {
                let saved = caps[*g];
                caps[*g].0 = pos;
                let res = self.match_nodes(r, nodes, ni + 1, text, pos, caps);
                if res.is_none() { caps[*g] = saved; }
                res
            }
            Node::Close(g) => {
                let saved = caps[*g];
                caps[*g].1 = pos;
                let res = self.match_nodes(r, nodes, ni + 1, text, pos, caps);
                if res.is_none() { caps[*g] = saved; }
                res
            }
            Node::Class { class, min, max } => {
                let cls = &self.classes[*class];
                let mut n = 0u32;
                while n < *max && pos + (n as usize) < text.len() && cls.contains(text[pos + n as usize]) {
                    n += 1;
                }
                loop {
                    if n < *min { return None; }
                    if let Some(e) = self.match_nodes(r, nodes, ni + 1, text, pos + n as usize, caps) {
                        return Some(e);
                    }
                    if n == 0 { return None; }
                    n -= 1;
                }
            }
        }
    }

    pub(crate) fn rule(&self, i: usize) -> &Rule { &self.rules[i] }

    /// Every example of every rule: (rule source, pattern, text, expected cells).
    pub fn examples(&self) -> Vec<(String, String, String, String)> {
        let mut v: Vec<_> = self.rules.iter().flat_map(|r| r.examples.iter().map(move |(t, c)| (r.source.clone(), r.pattern.clone(), t.clone(), c.clone()))).collect();
        for (t, d, src) in &self.thai2_examples {
            v.push((src.clone(), "[thai_g2]".into(), t.clone(), crate::cells::cells(d).unwrap_or_default()));
        }
        v
    }
}

impl Rule {
    /// Each piece of the output: cells, or a capture (with the rule set that translates it, if another).
    pub(crate) fn output(&self) -> impl Iterator<Item = (Option<&str>, Option<usize>, Option<&str>)> {
        self.out.iter().map(|o| match o {
            Out::Cells(c) => (Some(c.as_str()), None, None),
            Out::Capture(g) => (None, Some(*g), None),
            Out::CaptureIn(g, s) => (None, Some(*g), Some(s.as_str())),
        })
    }
    /// The capture group's node index range in `caps` (captures are stored by group number).
    pub(crate) fn capture(&self, caps: &[(usize, usize)], g: usize) -> (usize, usize) { caps[g] }
}

impl RuleSet {
    fn other_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.rules.iter().flat_map(|r| r.out.iter()).filter_map(|o| match o {
            Out::CaptureIn(_, s) if *s != self.name => Some(s.clone()),
            _ => None,
        }).collect();
        v.sort(); v.dedup(); v
    }
    /// Is the character in the class (by index)? usize::MAX = an empty class.
    pub(crate) fn in_class(&self, k: usize, c: char) -> bool {
        self.classes.get(k).map_or(false, |cl| cl.contains(c))
    }
}

/// The small letter of a capital (one character only), else the character itself.
pub(crate) fn fold(c: char) -> char {
    if c.is_ascii() { return c.to_ascii_lowercase(); }
    if !c.is_uppercase() { return c; }
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) { (Some(x), None) => x, _ => c }
}
