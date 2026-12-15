//! tbs — Thai Braille Studio on the command line.
//!   tbs translate <rules> <text…>        braille for a text (rules: th/g1, en/ueb-g2 …)
//!   tbs examples <rules>                 checks every example written in the rule files
//!   tbs batch <rules> < lines            one JSON line per input line, with the source of each cell
//!   tbs parity <golden.jsonl.gz> <table=rules>… [--show n]
//!                                        compares with the golden corpus of version 0.3.0

use flate2::read::GzDecoder;
use std::io::Write;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use tbs::{cells, RuleSet};

fn rules_dir() -> PathBuf {
    if let Ok(d) = std::env::var("TBS_RULES") { return PathBuf::from(d); }
    let exe = std::env::current_exe().unwrap_or_default();
    for anc in exe.ancestors() {
        let c = anc.join("rules");
        if c.is_dir() { return c; }
    }
    PathBuf::from("rules")
}

fn load(name: &str) -> RuleSet {
    RuleSet::load(&rules_dir(), name).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("translate") if args.len() >= 3 => {
            let set = load(&args[1]);
            let t = set.translate(&args[2..].join(" "));
            // a closed pipe (| head) ends the program quietly
            let mut o = std::io::stdout().lock();
            if writeln!(o, "{}", t.cells).and_then(|_| writeln!(o, "{}", cells::dots_of(&t.cells))).is_err() { std::process::exit(0); }
        }
        Some("examples") if args.len() >= 2 => {
            // each example is checked against the rules of the file it is written in
            let set = load(&args[1]);
            let mut own: std::collections::HashMap<String, tbs::RuleSet> = Default::default();
            let (mut ok, mut bad) = (0, 0);
            for (src, pat, text, want) in set.examples() {
                let want = cells::cells(&want).unwrap_or(want);
                let rules = own.entry(src.clone()).or_insert_with(|| load(&src));
                let got = rules.translate(&text).cells;
                if got == want { ok += 1 } else {
                    bad += 1;
                    println!("FAIL {src} \"{pat}\": {text} → {} ({}), expected {} ({})", got, cells::dots_of(&got), want, cells::dots_of(&want));
                }
            }
            println!("examples: {ok} passed, {bad} failed");
            if bad > 0 { std::process::exit(1) }
        }
        Some("parity") if args.len() >= 3 => parity(&args[1..]),
        Some("music") if args.len() >= 2 => {
            // tbs music <file.musicxml|file.xml|file.abc|file.txt> [--thai] [--width n] [--lines n] [--brf]
            //           [--words rules] [-o file]
            // words (titles, lyrics) are written with --words (default th/g1); --lines puts the music on
            // braille pages; --brf writes braille ASCII pages (25 lines unless --lines) with CR LF and form feeds
            let path = &args[1];
            let src = std::fs::read_to_string(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) });
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            let width = opt("--width").and_then(|w| w.parse().ok()).unwrap_or(40);
            let brf = args.iter().any(|a| a == "--brf");
            let lines: Option<usize> = opt("--lines").and_then(|w| w.parse().ok()).or(if brf { Some(25) } else { None });
            let words = load(&opt("--words").unwrap_or_else(|| "th/g1".into()));
            let tr = |t: &str| words.translate(t).cells;
            use tbs::music::*;
            let thai = args.iter().any(|a| a == "--thai");
            let score = if thai { None } else if path.ends_with(".abc") { Some(parse_abc(&src)) } else { Some(parse_musicxml(&src)) };
            let thai_blocks = || -> Vec<Block> {
                thai_notation(&src, &tr).lines().map(|l| Block { lines: vec![l.to_string()], ..Default::default() }).collect()
            };
            let text = match lines {
                Some(n) => {
                    let pg = match &score { Some(s) => pages(s, width, n, &tr), None => paginate(thai_blocks(), width, n, "", false) };
                    if brf {
                        pg.iter().map(|p| p.iter().map(|l| to_brf(l) + "\r\n").collect::<String>()).collect::<Vec<_>>().join("\x0c") + "\x0c"
                    } else {
                        pg.iter().map(|p| p.join("\n")).collect::<Vec<_>>().join("\n\x0c\n") + "\n"
                    }
                }
                None => {
                    let bl = match &score { Some(s) => tbs::music::blocks(s, width, &tr), None => thai_blocks() };
                    let out = bl.into_iter().flat_map(|b| b.lines).collect::<Vec<_>>().join("\n");
                    format!("{out}\n{}\n", out.lines().map(cells::dots_of).collect::<Vec<_>>().join("\n"))
                }
            };
            match opt("-o") {
                Some(f) => std::fs::write(&f, text).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(2) }),
                None => { if std::io::stdout().lock().write_all(text.as_bytes()).is_err() { std::process::exit(0); } }
            }
        }
        Some("batch") if args.len() >= 2 => {
            // one text per input line → JSON line {"text","dots","sources"}
            let set = load(&args[1]);
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                let line = line.unwrap();
                let t = set.translate(&line);
                if writeln!(std::io::stdout().lock(), "{}", serde_json::json!({"text": line, "dots": cells::dots_of(&t.cells), "sources": t.sources})).is_err() { std::process::exit(0); }
            }
        }
        _ => {
            eprintln!("tbs translate <rules> <text> | tbs examples <rules> | tbs parity <golden.jsonl.gz> <table=rules>… [--show n] [--field text]");
            std::process::exit(2);
        }
    }
}

fn parity(args: &[String]) {
    let path = &args[0];
    let mut map: HashMap<String, String> = HashMap::new();
    let mut show = 20usize;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--show" { show = args[i + 1].parse().unwrap_or(20); i += 2; continue; }
        if let Some((t, r)) = args[i].split_once('=') { map.insert(t.to_string(), r.to_string()); }
        i += 1;
    }
    let sets: HashMap<String, RuleSet> = map.iter().map(|(t, r)| (t.clone(), load(r))).collect();
    let file = std::fs::File::open(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) });
    let reader = BufReader::new(GzDecoder::new(file));
    let mut stats: HashMap<String, (usize, usize)> = HashMap::new();
    let mut shown = 0;
    for line in reader.lines() {
        let line = line.unwrap();
        let row: serde_json::Value = serde_json::from_str(&line).unwrap();
        let table = row["table"].as_str().unwrap_or("");
        let Some(set) = sets.get(table) else { continue };
        let text = row["text"].as_str().unwrap_or("");
        let want = row["cells"].as_str().unwrap_or("");
        if want.starts_with("!error") { continue; }
        let got = set.translate(text).cells;
        let e = stats.entry(table.to_string()).or_default();
        if got == want { e.0 += 1 } else {
            e.1 += 1;
            if shown < show {
                shown += 1;
                println!("{table}: {text}\n   got  {}\n   want {}", cells::dots_of(&got), cells::dots_of(want));
            }
        }
    }
    let mut keys: Vec<_> = stats.keys().cloned().collect();
    keys.sort();
    for k in keys {
        let (ok, bad) = stats[&k];
        println!("{k} → {}: {ok}/{} = {:.2}%", map[&k], ok + bad, 100.0 * ok as f64 / (ok + bad).max(1) as f64);
    }
}
