//! Mathematics in Nemeth Code (The Nemeth Braille Code for Mathematics and Science Notation, 1972),
//! as the Thai national manual uses it (คู่มือมาตรฐานการใช้อักษรเบรลล์ในประเทศไทย พ.ศ. 2559, บทที่ 5).
//!
//! Input is linear mathematics: Unicode math characters (× ÷ ≤ √ π ² ₁ ½ …) and a LaTeX subset
//! (`\frac{a}{b}`, `\sqrt[n]{x}`, `x^{2}`, `x_{i}`, `\sum_{i=1}^{n}`, `\lim_{x\to 0}`, `\alpha`, …). It is parsed
//! into a tree and written with the Nemeth rules: numeric indicator after a space or at the start, digits in
//! the lower cells, spaced comparison signs, level indicators for scripts with the return to the baseline,
//! fraction, radical and modification indicators. Symbols come from rule files (`[math]`, see
//! `rules/math/nemeth-data.toml`); words that are not mathematics (Thai, English text) go to the
//! ordinary rules through a callback.

use std::collections::{HashMap, HashSet};

/// The tables of the code (from rule files).
#[derive(Clone, Debug, Default)]
pub struct Nemeth {
    /// Signs written with a space before and after (= < ≤ ∈ →).
    pub relations: HashMap<char, String>,
    /// Signs written without spaces (+ − × ∪ ∞ %).
    pub signs: HashMap<char, String>,
    /// Greek letters: the Greek letter → the cell written after the Greek indicator (capitals add dot 6).
    pub greek: HashMap<char, String>,
    /// Signs followed by a space, like a function name (∠ △ □).
    pub shapes: HashMap<char, String>,
    /// Function names written as words with a space after them (sin, log, lim).
    pub functions: HashSet<String>,
    /// LaTeX commands → the character they stand for.
    pub latex: HashMap<String, char>,
    /// Math spans in ordinary text: (opening, closing).
    pub delimiters: Vec<(String, String)>,
    /// The whole text is mathematics (a math-only rule set).
    pub whole: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Space,
    Num(String),
    Letter(char),
    Greek(char),
    Func(String),
    Sym(char),
    /// Words outside the code (Thai): written by the ordinary rules.
    Text(String),
    Group(char, Vec<Node>),
    Frac(Vec<Node>, Vec<Node>),
    /// A fraction typed with a slash between two numbers (3/4): ?3_/4#
    SlashFrac(String, String),
    Root(Option<Vec<Node>>, Vec<Node>),
    Sup(Vec<Node>),
    Sub(Vec<Node>),
    /// Punctuation that ends the expression (written after the punctuation indicator).
    Punct(char),
    /// Something written directly over an expression (bar, arrow, arc, dot): "<expr><<mark>]
    Over(Vec<Node>, &'static str),
    /// Binomial coefficient: (n%r)
    Binom(Vec<Node>, Vec<Node>),
    /// Rows of a matrix, determinant or cases: (kind, rows of cells)
    Rows(&'static str, Vec<Vec<Vec<Node>>>),
    /// A colon between numbers (time 12:30): _3 and the numeric indicator again
    TimeColon,
}

fn d(dots: &str) -> String { crate::cells::cells(dots).unwrap_or_default() }

/// Nemeth digits: the lower cells.
fn digit(c: char) -> &'static str {
    match c { '1' => "2", '2' => "23", '3' => "25", '4' => "256", '5' => "26", '6' => "235", '7' => "2356", '8' => "236", '9' => "35", _ => "356" }
}
fn letter_dots(c: char) -> &'static str {
    const L: [&str; 26] = ["1", "12", "14", "145", "15", "124", "1245", "125", "24", "245", "13", "123", "134", "1345", "135", "1234", "12345", "1235", "234", "2345", "136", "1236", "2456", "1346", "13456", "1356"];
    L[(c.to_ascii_lowercase() as u8 - b'a') as usize]
}
fn sup_digit(c: char) -> Option<char> { "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|x| x == c).map(|k| (b'0' + k as u8) as char) }
fn sub_digit(c: char) -> Option<char> { "₀₁₂₃₄₅₆₇₈₉".chars().position(|x| x == c).map(|k| (b'0' + k as u8) as char) }
fn thai_digit(c: char) -> Option<char> { ('๐'..='๙').contains(&c).then(|| (b'0' + (c as u32 - '๐' as u32) as u8) as char) }

struct Parser<'a> { s: Vec<char>, i: usize, t: &'a Nemeth }

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> { self.s.get(self.i).copied() }
    fn starts(&self, w: &str) -> bool { w.chars().enumerate().all(|(k, c)| self.s.get(self.i + k) == Some(&c)) }

    /// 20/8/58: a slash between numbers more than once is not a fraction.
    fn slash_chain(&self) -> bool {
        let before = self.s[..self.i].iter().rev().skip_while(|c| c.is_ascii_digit()).next() == Some(&'/');
        let after = self.s[self.i + 1..].iter().skip_while(|c| c.is_ascii_digit()).next() == Some(&'/');
        before || after
    }

    /// A LaTeX command name after `\`.
    fn command(&mut self) -> String {
        let mut n = String::new();
        while let Some(c) = self.peek() { if c.is_ascii_alphabetic() { n.push(c); self.i += 1; } else { break; } }
        if n.is_empty() { if let Some(c) = self.peek() { self.i += 1; n.push(c); } }
        n
    }

    /// The argument of ^ _ \frac \sqrt: {…}, (…) without its parentheses, or one item.
    fn arg(&mut self) -> Vec<Node> {
        while self.peek() == Some(' ') { self.i += 1; }
        match self.peek() {
            Some('{') => { self.i += 1; self.seq(Some('}')) }
            Some('(') => { self.i += 1; self.seq(Some(')')) }
            _ => self.item().map(|n| vec![n]).unwrap_or_default(),
        }
    }

    fn seq(&mut self, close: Option<char>) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        while let Some(c) = self.peek() {
            if Some(c) == close { self.i += 1; break; }
            if c == '}' && close.is_none() { self.i += 1; continue; }
            if c == '\\' && (self.starts("\\)") || self.starts("\\]")) && close.is_none() { break; }
            match c {
                ' ' | '\t' | '\n' => { self.i += 1; if out.last() != Some(&Node::Space) { out.push(Node::Space); } }
                '^' => { self.i += 1; let a = self.arg(); out.push(Node::Sup(a)); }
                '_' => { self.i += 1; let a = self.arg(); out.push(Node::Sub(a)); }
                '/' if matches!(self.s.get(self.i + 1), Some('{')) || matches!(out.last(), Some(Node::Group('{', _))) => {
                    self.i += 1;
                    let num = match out.pop() { Some(Node::Group('{', b)) => b, Some(n) => vec![n], None => vec![] };
                    let den = self.arg();
                    out.push(Node::Frac(num, den));
                }
                '/' if matches!(out.last(), Some(Node::Num(_)))
                    && self.s.get(self.i + 1).map_or(false, |c| c.is_ascii_digit()) && !self.slash_chain() => {
                    self.i += 1;
                    let Some(Node::Num(a)) = out.pop() else { unreachable!() };
                    let mut b = String::new();
                    while let Some(c) = self.peek() { if c.is_ascii_digit() { b.push(c); self.i += 1; } else { break; } }
                    out.push(Node::SlashFrac(a, b));
                }
                '{' => {
                    self.i += 1;
                    let b = self.seq(Some('}'));
                    // {…} before / is a fraction's numerator; elsewhere it is a set's braces
                    out.push(Node::Group(if self.peek() == Some('/') { '{' } else { '⦃' }, b));
                }
                c if sup_digit(c).is_some() || "⁺⁻ⁿ".contains(c) => {
                    let mut b = Vec::new();
                    while let Some(c) = self.peek() {
                        if let Some(x) = sup_digit(c) { b.push(Node::Num(x.to_string())); }
                        else if c == '⁺' { b.push(Node::Sym('+')); } else if c == '⁻' { b.push(Node::Sym('-')); }
                        else if c == 'ⁿ' { b.push(Node::Letter('n')); } else { break; }
                        self.i += 1;
                    }
                    out.push(Node::Sup(merge_nums(b)));
                }
                c if sub_digit(c).is_some() => {
                    let mut n = String::new();
                    while let Some(x) = self.peek().and_then(sub_digit) { n.push(x); self.i += 1; }
                    out.push(Node::Sub(vec![Node::Num(n)]));
                }
                _ => {
                    // final punctuation: the last character, or before a space and not between numbers
                    let next = self.s.get(self.i + 1).copied();
                    if ".?:;".contains(c) && close.is_none() && (next.is_none() || next == Some(' '))
                        && !(c == '.' && matches!(out.last(), Some(Node::Letter(_))) && next.is_some()) {
                        if next.is_none() { self.i += 1; out.push(Node::Punct(c)); continue; }
                    }
                    if c == ':' {
                        let prev_num = matches!(out.last(), Some(Node::Num(_)));
                        let next_digit = next.map_or(false, |x| x.is_ascii_digit());
                        if prev_num && next_digit { self.i += 1; out.push(Node::TimeColon); continue; }
                        if out.last() == Some(&Node::Space) && next == Some(' ') { self.i += 1; out.push(Node::Sym('∶')); continue; }
                    }
                    match self.item() { Some(n) => out.push(n), None => { self.i += 1; } }
                }
            }
        }
        out
    }

    /// The rows of \begin{…} … \end{…}: cells separated by &, rows by \\.
    fn rows(&mut self) -> Vec<Vec<Vec<Node>>> {
        let mut rows = vec![vec![Vec::new()]];
        loop {
            match self.peek() {
                None => break,
                Some('&') => { self.i += 1; rows.last_mut().unwrap().push(Vec::new()); continue; }
                Some('\\') if self.s.get(self.i + 1) == Some(&'\\') => { self.i += 2; rows.push(vec![Vec::new()]); continue; }
                Some('\\') if self.starts("\\end") => { self.i += 4; self.arg(); break; }
                _ => {}
            }
            // one item into the current cell, reusing the sequence parser for a single step
            let start = self.i;
            let mut sub = Parser { s: self.s.clone(), i: self.i, t: self.t };
            let n = sub.cell_item();
            self.i = sub.i.max(start + 1);
            if let Some(n) = n { rows.last_mut().unwrap().last_mut().unwrap().push(n); }
        }
        rows.retain(|r| r.iter().any(|c| c.iter().any(|n| *n != Node::Space)));
        for r in rows.iter_mut() { for c in r.iter_mut() { trim(c); } }
        rows
    }

    /// One item of a matrix cell (stops before & and \\).
    fn cell_item(&mut self) -> Option<Node> {
        match self.peek()? {
            ' ' | '\t' | '\n' => { self.i += 1; Some(Node::Space) }
            '^' => { self.i += 1; Some(Node::Sup(self.arg())) }
            '_' => { self.i += 1; Some(Node::Sub(self.arg())) }
            _ => self.item(),
        }
    }

    fn item(&mut self) -> Option<Node> {
        let c = self.peek()?;
        if c == '\\' {
            self.i += 1;
            let name = self.command();
            return Some(match name.as_str() {
                "frac" | "dfrac" | "tfrac" => { let a = self.arg(); let b = self.arg(); Node::Frac(a, b) }
                "sqrt" => {
                    let idx = if self.peek() == Some('[') { self.i += 1; Some(self.seq(Some(']'))) } else { None };
                    let b = self.arg();
                    Node::Root(idx, b)
                }
                "left" | "right" | "big" | "Big" | "bigl" | "bigr" | "," | ";" | "!" | "quad" | "displaystyle" => return self.item().or(Some(Node::Space)),
                "text" | "mathrm" | "textrm" | "mbox" => { let b = self.arg(); Node::Group('⧼', b) }
                "operatorname" => {
                    let b = self.arg();
                    Node::Func(b.iter().filter_map(|n| if let Node::Letter(c) = n { Some(*c) } else { None }).collect())
                }
                "overline" | "bar" => Node::Over(self.arg(), "156"),
                "vec" | "overrightarrow" => Node::Over(self.arg(), "1246-135"),
                "overleftrightarrow" => Node::Over(self.arg(), "1246-246-25-25-135"),
                "overleftarrow" => Node::Over(self.arg(), "1246-246-25-25"),
                "overarc" | "wideparen" | "arc" => Node::Over(self.arg(), "1246-1"),
                "dot" | "overdot" => Node::Over(self.arg(), "16"),
                "hat" | "widehat" => Node::Over(self.arg(), "5"),
                "binom" | "dbinom" | "tbinom" => { let a = self.arg(); let b = self.arg(); Node::Binom(a, b) }
                "begin" => {
                    let env: String = self.arg().iter().filter_map(|n| if let Node::Letter(c) = n { Some(*c) } else { None }).collect();
                    let kind: &'static str = match env.as_str() {
                        "pmatrix" => "p", "bmatrix" => "b", "Bmatrix" => "B", "vmatrix" => "v", "Vmatrix" => "V", "cases" => "c", _ => "m",
                    };
                    Node::Rows(kind, self.rows())
                }
                "end" => { self.arg(); Node::Space }
                "mathbb" | "mathbf" | "mathcal" | "boldsymbol" | "mathit" => {
                    let b = self.arg();
                    return b.into_iter().next().or(Some(Node::Space));
                }
                "{" => { let b = self.seq(Some('}')); Node::Group('⦃', b) }
                "|" => Node::Sym('‖'),
                n if self.t.functions.contains(n) => Node::Func(n.to_string()),
                n => match self.t.latex.get(n) {
                    Some(&ch) => return self.char_node(ch),
                    None => Node::Text(format!("\\{n}")),
                },
            });
        }
        if c.is_ascii_digit() || (c == '.' && self.s.get(self.i + 1).map_or(false, |x| x.is_ascii_digit())) {
            let mut n = String::new();
            while let Some(c) = self.peek() {
                let next_digit = self.s.get(self.i + 1).map_or(false, |x| x.is_ascii_digit());
                if c.is_ascii_digit() || ((c == '.' || c == ',') && next_digit && (c == '.' || self.s[self.i + 1..].iter().take(3).all(|x| x.is_ascii_digit()))) {
                    n.push(c); self.i += 1;
                } else { break; }
            }
            return Some(Node::Num(n));
        }
        if let Some(_) = thai_digit(c) {
            let mut n = String::from("๑");
            while let Some(x) = self.peek().and_then(thai_digit) { n.push(x); self.i += 1; }
            return Some(Node::Num(n));
        }
        if c.is_ascii_alphabetic() {
            // a function name standing as a word
            let mut w = String::new();
            let mut k = self.i;
            while k < self.s.len() && self.s[k].is_ascii_alphabetic() { w.push(self.s[k]); k += 1; }
            if let Some(f) = (1..=w.len()).rev().map(|l| &w[..l]).find(|f| self.t.functions.contains(*f) && (f.len() == w.len() || f.len() >= 3)) {
                let f = f.to_string();
                if f.len() == w.len() || !self.t.functions.contains(&w) {
                    self.i += f.len();
                    return Some(Node::Func(f));
                }
            }
            self.i += 1;
            return Some(Node::Letter(c));
        }
        if crate::thai2::is_thai(c) {
            let mut w = String::new();
            while let Some(x) = self.peek() {
                // a Thai abbreviation keeps its full stops (ซม. ก.ก.)
                let dot = x == '.' && (self.s.get(self.i + 1).map_or(true, |y| !y.is_ascii_digit()));
                if (crate::thai2::is_thai(x) && thai_digit(x).is_none()) || dot { w.push(x); self.i += 1; } else { break; }
            }
            return Some(Node::Text(w));
        }
        self.i += 1;
        match c {
            '(' => Some(Node::Group('(', self.seq(Some(')')))),
            '[' => Some(Node::Group('[', self.seq(Some(']')))),
            '⟨' => Some(Node::Group('⟨', self.seq(Some('⟩')))),
            'ℕ' => Some(Node::Letter('N')), 'ℤ' => Some(Node::Letter('Z')), 'ℚ' => Some(Node::Letter('Q')),
            'ℝ' => Some(Node::Letter('R')), 'ℂ' => Some(Node::Letter('C')),
            '∆' => Some(Node::Greek('Δ')), 'µ' => Some(Node::Greek('μ')),
            '|' => Some(Node::Group('|', self.seq(Some('|')))),
            '√' | '∛' | '∜' => {
                let b = self.arg();
                let idx = match c { '∛' => Some(vec![Node::Num("3".into())]), '∜' => Some(vec![Node::Num("4".into())]), _ => None };
                Some(Node::Root(idx, b))
            }
            '½' => Some(Node::Frac(vec![Node::Num("1".into())], vec![Node::Num("2".into())])),
            '⅓' => Some(Node::Frac(vec![Node::Num("1".into())], vec![Node::Num("3".into())])),
            '¼' => Some(Node::Frac(vec![Node::Num("1".into())], vec![Node::Num("4".into())])),
            '¾' => Some(Node::Frac(vec![Node::Num("3".into())], vec![Node::Num("4".into())])),
            _ => self.char_node(c),
        }
    }

    fn char_node(&mut self, c: char) -> Option<Node> {
        // typed with ASCII: <= >= != +- -> <-> ... *
        let next = self.peek();
        let two = |p: &mut Self, ch: char| { p.i += 1; Some(Node::Sym(ch)) };
        match (c, next) {
            ('<', Some('=')) => return two(self, '≤'),
            ('>', Some('=')) => return two(self, '≥'),
            ('!', Some('=')) => return two(self, '≠'),
            ('+', Some('-')) => return two(self, '±'),
            ('-', Some('>')) => return two(self, '→'),
            ('<', Some('-')) if self.s.get(self.i + 1) == Some(&'>') => { self.i += 2; return Some(Node::Sym('↔')); }
            ('.', Some('.')) if self.s.get(self.i + 1) == Some(&'.') => { self.i += 2; return Some(Node::Sym('…')); }
            ('*', _) => return Some(Node::Sym('·')),
            _ => {}
        }
        if self.t.greek.contains_key(&c) { return Some(Node::Greek(c)); }
        if c == '°' { return Some(Node::Sup(vec![Node::Sym('°')])); }
        Some(Node::Sym(c))
    }
}

fn trim(v: &mut Vec<Node>) {
    while v.first() == Some(&Node::Space) { v.remove(0); }
    while v.last() == Some(&Node::Space) { v.pop(); }
}

fn merge_nums(v: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::new();
    for n in v {
        if let (Node::Num(b), Some(Node::Num(a))) = (&n, out.last_mut()) { a.push_str(b); continue; }
        out.push(n);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Prev { Start, Space, Sign, Other }

struct Writer<'a> {
    t: &'a Nemeth,
    out: String,
    prev: Prev,
    /// Level indicator to write before the next sign on the current level (return from a script).
    pending: Option<String>,
    text: &'a dyn Fn(&str) -> String,
    /// Inside the under- or overscript of a modified expression.
    in_mod: bool,
    /// Inside something written over (Thai letters of a segment กข are written without spaces).
    tight: bool,
    /// Inside grouping symbols.
    groups: usize,
}

impl<'a> Writer<'a> {
    fn put(&mut self, cells: &str) {
        if let Some(p) = self.pending.take() { self.out.push_str(&p); }
        self.out.push_str(cells);
    }
    fn space(&mut self) {
        self.pending = None;
        if !self.out.is_empty() && !self.out.ends_with('\u{2800}') { self.out.push('\u{2800}'); }
        self.prev = Prev::Space;
    }
    /// Level indicator cells: ^ = 4-5, ; = 5-6, baseline = 5.
    fn level(l: &str) -> String {
        if l.is_empty() { return d("5"); }
        l.chars().map(|c| if c == '^' { d("45") } else { d("56") }).collect()
    }

    fn nodes(&mut self, v: &[Node], level: &str, depth: usize) {
        let mut k = 0;
        while k < v.len() {
            let n = &v[k];
            match n {
                Node::Space => {
                    // a typed space is written between words and after a comma (then ac, (a, b), {1, 2});
                    // elsewhere mathematics has no spaces (20 + 30 → #20+30, ∫₀^∞ f(x) → !;0^,="f(x))
                    let wordish = |m: Option<&Node>| matches!(m, Some(Node::Letter(_) | Node::Text(_) | Node::Func(_) | Node::Group('⧼', _)));
                    let prev = if k > 0 { v.get(k - 1) } else { None };
                    let keep = (wordish(prev) && wordish(v.get(k + 1))) || matches!(prev, Some(Node::Sym(',')));
                    if keep && level.is_empty() { self.space(); }
                }
                Node::Num(s) => {
                    let numeric = level.is_empty() && matches!(self.prev, Prev::Start | Prev::Space | Prev::Sign);
                    let (thai, s) = match s.strip_prefix('๑') { Some(r) => (true, r), None => (false, s.as_str()) };
                    let mut c = String::new();
                    if thai { c.push_str(&d("6")); }
                    if numeric || thai { c.push_str(&d("3456")); }
                    for ch in s.chars() {
                        c.push_str(&d(match ch { '.' => "46", ',' => "6", x => digit(x) }));
                    }
                    self.put(&c);
                    self.prev = Prev::Other;
                    // a number right before a fraction: a mixed number (3 2/5 → #3_?2/5_#)
                    if let Some(Node::Frac(a, b)) = v.get(k + 1) {
                        self.frac(a, b, level, depth, true);
                        k += 2;
                        continue;
                    }
                }
                Node::Letter(c) => {
                    let mut s = String::new();
                    // a lower-case letter or roman numeral standing alone, not next to a sign of comparison:
                    // the English letter indicator 5-6 (find the sum of the ;n · ;iv)
                    if level.is_empty() && self.groups == 0 && !self.tight && c.is_ascii_lowercase()
                        && matches!(if k > 0 { v.get(k - 1) } else { None }, None | Some(Node::Space)) {
                        let mut e = k;
                        while let Some(Node::Letter(x)) = v.get(e) { if x.is_ascii_lowercase() { e += 1; } else { break; } }
                        let word: String = v[k..e].iter().map(|n| if let Node::Letter(x) = n { *x } else { ' ' }).collect();
                        let roman = word.chars().all(|x| "ivxlcdm".contains(x));
                        let ends = matches!(v.get(e), None | Some(Node::Space) | Some(Node::Punct(_)) | Some(Node::Sym(',')));
                        let rel = |m: Option<&Node>| matches!(m, Some(Node::Sym(x)) if self.t.relations.contains_key(x));
                        let near_rel = rel(if k >= 2 { v.get(k - 2) } else { None }) || rel(v.get(e + 1)) || rel(v.get(e));
                        let alone_expr = k == 0 && e == v.len();
                        if ends && !near_rel && !alone_expr && (word.len() == 1 || roman) && !(word.len() == 1 && k >= 2 && matches!(v.get(k - 2), Some(Node::Func(_)))) {
                            s.push_str(&d("56"));
                        }
                    }
                    if c.is_ascii_uppercase() { s.push_str(&d("6")); }
                    s.push_str(&d(letter_dots(*c)));
                    self.put(&s);
                    self.prev = Prev::Other;
                    // a letter with a subscript of digits only: no level indicator (x1, a11)
                    if level.is_empty() {
                        if let Some(Node::Sub(b)) = v.get(k + 1) {
                            if let [Node::Num(dg)] = b.as_slice() {
                                if dg.chars().all(|x| x.is_ascii_digit()) {
                                    let s: String = dg.chars().map(|x| d(digit(x))).collect();
                                    self.put(&s);
                                    k += 2;
                                    continue;
                                }
                            }
                        }
                    }
                }
                Node::Greek(c) => {
                    let mut s = d("46");
                    if c.is_uppercase() { s.push_str(&d("6")); }
                    s.push_str(&self.t.greek[c]);
                    self.put(&s);
                    self.prev = Prev::Other;
                }
                Node::Func(f) => {
                    let big = f == "lim";
                    let scripts = scripts_after(v, k + 1);
                    if big && scripts.0.is_some() {
                        // modified expression: "lim%x $o #0]
                        self.modified(&f.chars().map(|c| d(letter_dots(c))).collect::<String>(), scripts.0, scripts.1, depth);
                        k = scripts.2;
                        if v.get(k) == Some(&Node::Space) { self.space(); k += 1; }
                    } else {
                        let s: String = f.chars().map(|c| d(letter_dots(c))).collect();
                        self.put(&s);
                        self.prev = Prev::Other;
                        k += 1;
                        // its scripts, then a space before the argument (sin^2 ,a · log;a x)
                        while let Some(Node::Sup(_) | Node::Sub(_)) = v.get(k) {
                            // log10: a subscript of digits needs no indicator
                            if let Node::Sub(b) = &v[k] {
                                if let [Node::Num(dg)] = b.as_slice() {
                                    let s: String = dg.chars().map(|x| d(digit(x))).collect();
                                    self.put(&s);
                                    k += 1;
                                    continue;
                                }
                            }
                            self.script(&v[k], level, depth, v.get(k - 1));
                            k += 1;
                        }
                        if v.get(k).is_some() { self.space(); }
                        if v.get(k) == Some(&Node::Space) { k += 1; }
                    }
                    continue;
                }
                Node::Sym(c) => {
                    if let Some(r) = self.t.relations.get(c) {
                        // the arrow under lim is the short one: lim%x $o #0]
                        let r = if self.in_mod && *c == '→' { d("1246-135") } else { r.clone() };
                        if level.is_empty() { self.space(); }
                        self.out.push_str(&r);
                        if level.is_empty() { self.space(); } else { self.prev = Prev::Other; }
                        if !level.is_empty() { self.prev = Prev::Other; }
                    } else if let Some(sh) = self.t.shapes.get(c) {
                        let sh = sh.clone();
                        self.put(&sh);
                        self.prev = Prev::Other;
                        if !matches!(v.get(k + 1), None | Some(Node::Space) | Some(Node::Sym(_))) { self.space(); }
                    } else if (*c == '∑' || *c == '∏') && scripts_after(v, k + 1).0.is_some() {
                        let s = self.t.signs.get(c).cloned().unwrap_or_default();
                        let sc = scripts_after(v, k + 1);
                        self.modified(&s, sc.0, sc.1, depth);
                        k = sc.2;
                        continue;
                    } else if *c == ',' && !level.is_empty() {
                        // a comma inside a script: 2-4-6 (x_{i,j} → x;i[j)
                        self.put(&d("246"));
                        self.prev = Prev::Other;
                    } else if let Some(s) = self.t.signs.get(c) {
                        let s = s.clone();
                        let at_start = matches!(self.prev, Prev::Start | Prev::Space);
                        self.put(&s);
                        self.prev = if at_start && "-−+±∓".contains(*c) { Prev::Sign } else { Prev::Other };
                    } else {
                        let s = (self.text)(&c.to_string());
                        self.put(&s);
                        self.prev = Prev::Other;
                    }
                }
                Node::Text(w) => {
                    if !w.starts_with('\\') {
                        if !self.tight { self.space(); }
                        let s = (self.text)(w);
                        self.put(&s);
                        // a unit with a power (ซม.^2) keeps the script on the word
                        if self.tight || matches!(v.get(k + 1), Some(Node::Sup(_) | Node::Sub(_) | Node::Punct(_))) { self.prev = Prev::Other; } else { self.space(); }
                    }
                }
                Node::TimeColon => {
                    // 12:30 → #12_3#30
                    self.put(&d("456-25"));
                    self.prev = Prev::Start;
                }
                Node::Over(b, mark) => {
                    // a single letter with a bar: the contracted form x:
                    if let ([Node::Letter(_)], "156") = (b.as_slice(), *mark) {
                        self.nodes(b, level, depth);
                        self.put(&d("156"));
                    } else {
                        self.put(&d("5"));
                        self.prev = Prev::Other;
                        let t = std::mem::replace(&mut self.tight, true);
                        self.nodes(b, level, depth);
                        self.tight = t;
                        self.pending = None;
                        self.out.push_str(&d(&format!("126-{mark}-12456")));
                    }
                    self.prev = Prev::Other;
                }
                Node::Binom(a, b) => {
                    self.put(&d("12356"));
                    self.prev = Prev::Other;
                    self.nodes(a, level, depth);
                    self.put(&d("146"));
                    self.prev = Prev::Other;
                    self.nodes(b, level, depth);
                    self.put(&d("23456"));
                    self.prev = Prev::Other;
                }
                Node::Rows(kind, rows) => {
                    let (o, c) = match *kind {
                        "p" => ("6-12356", "6-23456"), "b" => ("4-6-12356", "4-6-23456"), "B" => ("46-6-12356", "46-6-23456"),
                        "v" => ("6-1256", "6-1256"), "V" => ("6-1256-6-1256", "6-1256-6-1256"), "c" => ("46-6-12356", ""), _ => ("", ""),
                    };
                    for (r, row) in rows.iter().enumerate() {
                        if r > 0 { self.pending = None; self.out.push('\n'); }
                        self.prev = Prev::Start;
                        // a number right after the enlarged bracket takes the numeric indicator (@,(#1 #2 #3@,))
                        if !o.is_empty() { self.out.push_str(&d(o)); }
                        self.groups += 1;
                        for (k, cell) in row.iter().enumerate() {
                            if k > 0 { self.space(); }
                            self.nodes(cell, level, depth);
                        }
                        self.groups -= 1;
                        if !c.is_empty() { self.put(&d(c)); }
                        self.prev = Prev::Other;
                    }
                }
                Node::Group(open, b) => {
                    let (o, c) = match open {
                        '(' => (d("12356"), d("23456")),
                        '[' => (d("4-12356"), d("4-23456")),
                        '⦃' => (d("46-12356"), d("46-23456")),
                        '|' => (d("1256"), d("1256")),
                        '⟨' => (d("4-126"), d("4-345")),
                        _ => (String::new(), String::new()),
                    };
                    if *open == '⧼' {
                        // \text{…}: words outside the code
                        let w: String = b.iter().map(|n| match n { Node::Letter(c) => c.to_string(), Node::Space => " ".into(), Node::Text(t) => t.clone(), _ => String::new() }).collect();
                        self.space();
                        let s = (self.text)(w.trim());
                        self.out.push_str(&s);
                        self.space();
                    } else {
                        self.put(&o);
                        self.prev = Prev::Other;
                        self.groups += 1;
                        self.nodes(b, level, depth);
                        self.groups -= 1;
                        self.put(&c);
                        self.prev = Prev::Other;
                    }
                }
                Node::Frac(a, b) => self.frac(a, b, level, depth, false),
                Node::SlashFrac(a, b) => {
                    let ds = |x: &str| -> String { x.chars().map(|c| d(digit(c))).collect() };
                    let s = format!("{}{}{}{}{}", d("1456"), ds(a), d("456-34"), ds(b), d("3456"));
                    self.put(&s);
                    self.prev = Prev::Other;
                }
                Node::Root(idx, b) => {
                    let lead = d(&vec!["46"; depth].join("-"));
                    let lead = if depth == 0 { String::new() } else { lead };
                    if let Some(ix) = idx {
                        self.put(&d("126"));
                        self.prev = Prev::Other;
                        let saved = std::mem::take(&mut self.out);
                        self.nodes(ix, level, depth);
                        let ixs = std::mem::replace(&mut self.out, saved);
                        self.out.push_str(&ixs);
                    }
                    self.put(&format!("{lead}{}", d("345")));
                    self.prev = Prev::Other;
                    self.nodes(b, level, depth + 1);
                    self.put(&format!("{lead}{}", d("12456")));
                    self.prev = Prev::Other;
                }
                Node::Sup(_) | Node::Sub(_) => {
                    let base = if k > 0 { v.get(k - 1) } else { None };
                    self.script(n, level, depth, base);
                }
                Node::Punct(c) => {
                    self.pending = None;
                    let p = match c { '.' => "256", '?' => "236", ':' => "25", _ => "23" };
                    self.out.push_str(&d("456"));
                    self.out.push_str(&d(p));
                }
            }
            k += 1;
        }
    }

    fn script(&mut self, n: &Node, level: &str, depth: usize, base: Option<&Node>) {
        let (mark, b) = match n { Node::Sup(b) => ('^', b), Node::Sub(b) => (';', b), _ => return };
        // straight after another script of the same base: change level without returning first
        if matches!(base, Some(Node::Sup(_) | Node::Sub(_))) { self.pending = None; }
        let new = format!("{level}{mark}");
        self.put(&Self::level(&new));
        self.prev = Prev::Other;
        self.nodes(b, &new, depth);
        self.pending = Some(Self::level(level));
        self.prev = Prev::Other;
    }

    fn frac(&mut self, a: &[Node], b: &[Node], level: &str, depth: usize, mixed: bool) {
        let complex = a.iter().chain(b).any(|n| matches!(n, Node::Frac(..)));
        let (o, m, c) = if mixed { ("456-1456", "34", "456-3456") } else if complex { ("6-1456", "6-34", "6-3456") } else { ("1456", "34", "3456") };
        self.put(&d(o));
        self.prev = Prev::Other;
        self.nodes(a, level, depth);
        self.put(&d(m));
        self.prev = Prev::Other;
        self.nodes(b, level, depth);
        self.put(&d(c));
        self.prev = Prev::Other;
    }

    /// A sign with something written under and over it: "<sign>%<under><<over>]
    fn modified(&mut self, sign: &str, under: Option<&Vec<Node>>, over: Option<&Vec<Node>>, depth: usize) {
        self.put(&d("5"));
        self.out.push_str(sign);
        self.in_mod = true;
        if let Some(u) = under {
            self.out.push_str(&d("146"));
            self.prev = Prev::Other;
            self.nodes(u, "", depth);
        }
        if let Some(o) = over {
            self.pending = None;
            self.out.push_str(&d("126"));
            self.prev = Prev::Other;
            self.nodes(o, "", depth);
        }
        self.in_mod = false;
        self.pending = None;
        self.out.push_str(&d("12456"));
        self.prev = Prev::Other;
    }
}

/// The sub- and superscript right after position k: (sub, sup, position after them).
fn scripts_after(v: &[Node], k: usize) -> (Option<&Vec<Node>>, Option<&Vec<Node>>, usize) {
    let (mut sub, mut sup, mut j) = (None, None, k);
    while let Some(n) = v.get(j) {
        match n { Node::Sub(b) if sub.is_none() => sub = Some(b), Node::Sup(b) if sup.is_none() => sup = Some(b), _ => break }
        j += 1;
    }
    (sub, sup, j)
}

impl Nemeth {
    /// Writes a mathematical expression in Nemeth Code. `text` writes words outside the code (Thai).
    pub fn translate(&self, expr: &str, text: &dyn Fn(&str) -> String) -> String {
        let mut p = Parser { s: expr.trim().chars().collect(), i: 0, t: self };
        let tree = p.seq(None);
        // \to inside a limit is the short arrow
        let mut w = Writer { t: self, out: String::new(), prev: Prev::Start, pending: None, text, in_mod: false, tight: false, groups: 0 };
        w.nodes(&tree, "", 0);
        w.out.trim_end_matches('\u{2800}').to_string()
    }

    /// Math spans of a text: (start, end of the expression, end including the closing delimiter), in characters.
    pub fn spans(&self, text: &[char]) -> Vec<(usize, usize, usize, usize)> {
        let mut out = Vec::new();
        let mut i = 0;
        'outer: while i < text.len() {
            for (o, c) in &self.delimiters {
                let o: Vec<char> = o.chars().collect();
                let c: Vec<char> = c.chars().collect();
                if text[i..].starts_with(&o) {
                    let s = i + o.len();
                    if let Some(e) = (s..text.len()).find(|&e| text[e..].starts_with(&c)) {
                        out.push((i, s, e, e + c.len()));
                        i = e + c.len();
                        continue 'outer;
                    }
                }
            }
            i += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t() -> Nemeth {
        let mut n = Nemeth::default();
        for (c, dd) in [('=', "46-13"), ('<', "5-13"), ('>', "46-2"), ('≤', "5-13-156"), ('≥', "46-2-156")] { n.relations.insert(c, d(dd)); }
        for (c, dd) in [('+', "346"), ('-', "36"), ('×', "4-16"), ('÷', "46-34"), ('±', "346-36"), ('/', "456-34"), ('∞', "6-123456"), ('°', "46-16")] { n.signs.insert(c, d(dd)); }
        n.greek.insert('π', d("1234"));
        for f in ["sin", "cos", "log", "lim"] { n.functions.insert(f.into()); }
        n
    }
    fn brf(s: &str) -> String {
        const A: &str = " A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";
        s.chars().map(|c| if ('\u{2800}'..'\u{2840}').contains(&c) { A.chars().nth(c as usize - 0x2800).unwrap().to_ascii_lowercase() } else { c }).collect()
    }
    fn n(e: &str) -> String { brf(&t().translate(e, &|w| w.to_string())) }
    #[test]
    fn numbers_and_relations() {
        assert_eq!(n("20 + 30"), "#20+30");
        assert_eq!(n("2+3 = 5"), "#2+3 .k #5");
        assert_eq!(n("-1"), "-#1");
        assert_eq!(n("5,150-1,834"), "#5,150-1,834");
        assert_eq!(n("5.46"), "#5.46");
    }
    #[test]
    fn scripts() {
        assert_eq!(n("2^3"), "#2^3");
        assert_eq!(n("x^2+5y^2"), "x^2\"+5y^2");
        assert_eq!(n("(x^2y^2)"), "(x^2\"y^2\")");
        assert_eq!(n("x_1"), "x1");
        assert_eq!(n("x_i^3"), "x;i^3");
        assert_eq!(n("a^{2^3}"), "a^2^^3");
    }
    #[test]
    fn fractions_and_roots() {
        assert_eq!(n("\\frac{3}{4}"), "?3/4#");
        assert_eq!(n("{a+b}/{c+d}"), "?a+b/c+d#");
        assert_eq!(n("3\\frac{2}{5}"), "#3_?2/5_#");
        assert_eq!(n("\\frac{\\frac{1}{4}}{\\frac{3}{4}}"), ",??1/4#,/?3/4#,#");
        assert_eq!(n("√(x+3)"), ">x+3]");
        assert_eq!(n("\\sqrt[3]{27}"), "<3>27]");
        assert_eq!(n("\\sqrt{x+\\sqrt{3+y}}"), ">x+.>3+y.]]");
    }
}
