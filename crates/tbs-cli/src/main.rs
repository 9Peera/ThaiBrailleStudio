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
            // tbs music <file.mxl|file.musicxml|file.xml|file.abc|file.txt> [--set rules] [--thai] [--width n]
            //           [--lines n] [--brf] [-o file]
            // titles and lyrics are written with the rule set (--set, default th/g1; --words is the same);
            // --lines puts the music on braille pages; --brf writes braille ASCII pages (25 lines unless --lines)
            let path = &args[1];
            let bytes = std::fs::read(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) });
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            let width = opt("--width").and_then(|w| w.parse().ok()).unwrap_or(40);
            let brf = args.iter().any(|a| a == "--brf");
            let lines: Option<usize> = opt("--lines").and_then(|w| w.parse().ok()).or(if brf { Some(25) } else { None });
            let set = load(&opt("--set").or_else(|| opt("--words")).unwrap_or_else(|| "th/g1".into()));
            use tbs::music::*;
            let thai = args.iter().any(|a| a == "--thai");
            let score = if thai { None } else {
                Some(read(&bytes, path).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) }))
            };
            let thai_blocks = || -> Vec<Block> {
                let src = String::from_utf8_lossy(&bytes);
                set.translate(&format!("<โน้ตไทย>{src}</โน้ตไทย>")).cells.lines().map(|l| Block { lines: vec![l.to_string()], ..Default::default() }).collect()
            };
            let pages_or_lines: Result<Vec<Vec<String>>, String> = match (lines, &score) {
                (Some(n), Some(s)) => Ok(set.music_pages(s, width, n)),
                (Some(n), None) => Ok(paginate(thai_blocks(), width, n, "", false)),
                (None, Some(s)) => Err(set.music(s, width)),
                (None, None) => Err(thai_blocks().into_iter().flat_map(|b| b.lines).collect::<Vec<_>>().join("\n")),
            };
            write_braille(pages_or_lines, brf, opt("-o"));
        }
        Some("file") if args.len() >= 3 => {
            // tbs file <rules> <text file> [--brf] [-o file]: a whole text, line by line, with the music and
            // mathematics in it (see rules/music/spans.toml and the [math] delimiters)
            let set = load(&args[1]);
            let path = &args[2];
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) });
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            let cells = set.translate(&text.replace("\r\n", "\n")).cells;
            write_braille(Err(cells), args.iter().any(|a| a == "--brf"), opt("-o"));
        }
        Some("layout") if args.len() >= 3 => {
            // tbs layout <rules> <text file> [--paper id] [--cells n --lines n] [--page-numbers topleft|topright|bottomright|none]
            //            [--print-pages corner|line|both|none] [--running-head text] [--original] [--notes paragraph|chapter|end|inline]
            //            [--tables auto|columns|listed] [--cover --contents --volume-pages n --title t --author a]
            //            [--brf | --pef | --sim braille|under|beside [--scale n] [--no-shadow]] [-o file]
            use tbs::format::*;
            let set = load(&args[1]);
            let path = &args[2];
            let text = tbs::document::decode(&std::fs::read(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) }));
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            let flag = |name: &str| args.iter().any(|a| a == name);
            let mut p = Profile::default();
            if let Some(id) = opt("--paper") {
                let paper = tbs::paper::file_papers().into_iter().find(|x| x.id == id).unwrap_or_else(|| { eprintln!("no paper {id}"); std::process::exit(2) });
                p.cells = paper.text_cells(); p.lines = paper.text_lines();
            }
            if let Some(n) = opt("--cells").and_then(|x| x.parse().ok()) { p.cells = n; }
            if let Some(n) = opt("--lines").and_then(|x| x.parse().ok()) { p.lines = n; }
            if let Some(v) = opt("--page-numbers") { p.page_numbers = match v.as_str() { "topright" => PageNumbers::TopRight, "bottomright" => PageNumbers::BottomRight, "none" => PageNumbers::None, _ => PageNumbers::TopLeft }; }
            if let Some(v) = opt("--print-pages") { p.print_pages = match v.as_str() { "line" => PrintPages::Line, "both" => PrintPages::Both, "none" => PrintPages::None, _ => PrintPages::Corner }; }
            if let Some(v) = opt("--running-head") { p.running_head = v; }
            if let Some(v) = opt("--notes") { p.notes = match v.as_str() { "chapter" => Notes::Chapter, "end" => Notes::End, "inline" => Notes::Inline, _ => Notes::Paragraph }; }
            if let Some(v) = opt("--tables") { p.tables = match v.as_str() { "columns" => Tables::Columns, "listed" => Tables::Listed, _ => Tables::Auto }; }
            if flag("--original") { p.mode = Mode::Original; }
            p.markdown = path.ends_with(".md");
            p.book.cover = flag("--cover");
            p.book.contents = flag("--contents");
            if let Some(n) = opt("--volume-pages").and_then(|x| x.parse().ok()) { p.book.volume_pages = n; }
            if let Some(v) = opt("--title") { p.book.title = v; }
            if let Some(v) = opt("--author") { p.book.author = v; }
            let words = if set.has_lexicon() { None } else { Some(load("th/lexicon")) };
            let base = std::path::Path::new(path).parent().map(|x| x.to_path_buf());
            let lines = p.lines;
            let graphics = |args: &str, w: usize| tbs::tactile::marker_graphic(args, w, lines, base.as_deref(), &|t: &str, w: usize| {
                let c = set.translate(t).cells;
                c.chars().collect::<Vec<_>>().chunks(w.max(1)).map(|x| x.iter().collect()).collect()
            });
            let f = layout(&set, words.as_ref().unwrap_or(&set), &text, &p, &graphics);
            for c in &f.checks { eprintln!("ตรวจ: {}{}", if c.page.is_empty() { String::new() } else { format!("[{}] ", c.page) }, c.what); }
            if !f.report.is_empty() { eprintln!("จัดรูปแบบ: {}", f.report); }
            if let Some(l) = opt("--sim") {
                // simulated braille (ซิมเบรลล์) as an HTML file to print on an ordinary printer:
                // --sim braille|under|beside [--scale n] [--no-shadow] [--dot-size standard|small|jumbo]
                let mut o = tbs::simbraille::Options { layout: tbs::simbraille::Layout::parse(&l), shadow: !flag("--no-shadow"), ..Default::default() };
                if let Some(k) = opt("--scale").and_then(|x| x.parse().ok()) { o.scale = k; }
                if let Some(d) = opt("--dot-size") { o.geometry = tbs::paper::DotSize::parse(&d).geometry(); }
                let pages: Vec<Vec<String>> = f.pages.iter().map(|pg| pg.lines.clone()).collect();
                let labels: Vec<String> = f.pages.iter().map(|pg| pg.label.clone()).collect();
                let print: Option<Vec<Vec<String>>> = if o.layout == tbs::simbraille::Layout::Braille { None } else {
                    let b = tbs::back::Back::of(&args[1]).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
                    let (mut en, mut r, mut k) = (false, tbs::back::Read::default(), 0);
                    Some(pages.iter().map(|pg| pg.iter().map(|l| { k += 1; b.line(l.trim_matches('\u{2800}'), k - 1, &mut en, &mut r) }).collect()).collect())
                };
                let title = opt("--title").unwrap_or_else(|| std::path::Path::new(path).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default());
                let html = tbs::simbraille::document(&title, &labels, &pages, print.as_deref(), &o);
                match opt("-o") { Some(o) => std::fs::write(&o, html).unwrap(), None => { let _ = std::io::stdout().lock().write_all(html.as_bytes()); } }
                return;
            }
            let out = if flag("--brf") { to_brf(&f.pages) } else if flag("--pef") { to_pef(&f, p.cells, p.lines, &p.book.title, "th", false, "2026-12-15") }
                else { f.pages.iter().map(|pg| format!("── หน้า {} (เล่ม {}) ──\n{}", if pg.label.is_empty() { "ปก".into() } else { pg.label.clone() }, pg.volume, pg.lines.join("\n"))).collect::<Vec<_>>().join("\n") + "\n" };
            match opt("-o") { Some(o) => std::fs::write(&o, out).unwrap(), None => { let _ = std::io::stdout().lock().write_all(out.as_bytes()); } }
        }
        Some("tactile") if args.len() >= 2 => {
            // tbs tactile <picture> [--cells n] [--lines n] [--options "แบบ=เส้น หนา=1 …"] [--eight-dot] [--preview out.png]
            use tbs::tactile::*;
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            let img = Gray::load(std::path::Path::new(&args[1])).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
            let (o, _) = Options::parse(&opt("--options").unwrap_or_default()).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
            let cells = opt("--cells").and_then(|x| x.parse().ok()).unwrap_or(30);
            let lines = opt("--lines").and_then(|x| x.parse().ok()).unwrap_or(20);
            let eight = args.iter().any(|a| a == "--eight-dot");
            let rows = to_cells(&img, &o, cells, lines, eight);
            let dots = to_dots(&img, &o, cells * 2, lines * if eight { 4 } else { 3 }, 3.1, 10.0 / if eight { 4.0 } else { 3.0 });
            eprintln!("ผลภาพนูน: {}", dots.describe(0.0));
            if let Some(p) = opt("--preview") { std::fs::write(p, dots.preview(6).png()).ok(); }
            println!("{}", rows.join("\n"));
        }
        Some("report") if args.len() >= 2 => report(&args[1..]),
        Some("words") => words(&args[1..]),
        // tbs backup <file.tbsbackup> [--about "ข้อความ"]   |   tbs restore <file.tbsbackup>
        Some("backup") if args.len() >= 2 => match tbs::backup::save(std::path::Path::new(&args[1]), &option(&args, "--about").unwrap_or_default()) {
            Ok(n) => println!("สำรองการตั้งค่าและคำแก้ {n} คำแล้ว (ไม่มี API key)"),
            Err(e) => { eprintln!("{e}"); std::process::exit(2) }
        },
        Some("restore") if args.len() >= 2 => match tbs::backup::restore(std::path::Path::new(&args[1])) {
            Ok(r) => println!("ใช้การตั้งค่าจากข้อมูลสำรองแล้ว เพิ่มคำแก้ {} คำ (มีอยู่แล้ว {} คำ){}", r.added, r.kept, if r.about.is_empty() { String::new() } else { format!(" — {}", r.about) }),
            Err(e) => { eprintln!("{e}"); std::process::exit(2) }
        },
        Some("back") if args.len() >= 2 => back(&args[1..]),
        Some("import") if args.len() >= 2 => import(&args[1..]),
        Some("backtest") => backtest(&args[1..]),
        Some("batch") if args.len() >= 2 && std::path::Path::new(&args[1]).is_dir() => folder(&args[1..]),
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

/// Writes braille: pages (Ok) or plain lines (Err); as braille ASCII with --brf (CR LF, a form feed after
/// every page), else as Unicode braille followed by the dots of every line; to a file with -o.
fn write_braille(out: Result<Vec<Vec<String>>, String>, brf: bool, file: Option<String>) {
    let text = match (out, brf) {
        (Ok(pg), true) => pg.iter().map(|p| p.iter().map(|l| tbs::music::to_brf(l) + "\r\n").collect::<String>() + "\x0c").collect::<String>(),
        (Ok(pg), false) => pg.iter().map(|p| p.join("\n")).collect::<Vec<_>>().join("\n\x0c\n") + "\n",
        (Err(s), true) => s.lines().map(|l| tbs::music::to_brf(l) + "\r\n").collect(),
        (Err(s), false) => format!("{s}\n{}\n", s.lines().map(cells::dots_of).collect::<Vec<_>>().join("\n")),
    };
    match file {
        Some(f) => std::fs::write(&f, text).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(2) }),
        None => { if std::io::stdout().lock().write_all(text.as_bytes()).is_err() { std::process::exit(0); } }
    }
}

/// tbs report <mail.txt|issue.md|report.txt...> [--add]
/// Reads every report in the files (from a mail, an issue or a saved report), says whether it arrived
/// intact, translates its text again with today's rules and says whether the reporter's braille is now
/// given. --add keeps each translation report as a test case in golden/reports.jsonl.
fn report(args: &[String]) {
    let add = args.iter().any(|a| a == "--add");
    let (mut fixed, mut open, mut broken) = (0, 0, 0);
    let mut cases = vec![];
    for f in args.iter().filter(|a| !a.starts_with("--")) {
        let text = match std::fs::read(f) { Ok(b) => tbs::document::decode(&b), Err(e) => { eprintln!("{f}: {e}"); std::process::exit(2) } };
        let found = tbs::report::parse(&text);
        if found.is_empty() { println!("{f}: ไม่พบรายงาน"); }
        for r in found {
            let r = match r { Ok(r) => r, Err(e) => { broken += 1; println!("{f}: เสีย — {e}"); continue } };
            println!("{f}: {}", r.subject());
            if !r.comment.is_empty() { for l in r.comment.lines() { println!("    {l}"); } }
            if r.text.is_empty() || r.rules.is_empty() { continue }
            let set = load(&r.rules);
            let (now, ok) = tbs::report::check(&r, &set);
            println!("    ข้อความ  {}", r.text);
            println!("    ตอนรายงาน {}  ({})", r.got.cells, cells::dots_of(&r.got.cells));
            println!("    ตอนนี้    {}  ({})", now.cells, now.dots);
            if !r.want.cells.is_empty() { println!("    ที่ถูกต้อง {}  ({})  {}", r.want.cells, cells::dots_of(&r.want.cells), if ok { "✓ แก้แล้ว" } else { "✗ ยังไม่ตรง" }); }
            if !r.correct.is_empty() { println!("    ตัวพิมพ์   {}", r.correct); }
            if ok { fixed += 1 } else { open += 1 }
            if add && !r.want.cells.is_empty() && (r.kind == "translation" || r.kind == "back") { cases.push(tbs::report::Case::from_report(&r)); }
        }
    }
    if add && !cases.is_empty() {
        let path = rules_dir().parent().unwrap().join("golden/reports.jsonl");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
        let mut n = 0;
        for c in cases {
            let line = serde_json::to_string(&c).unwrap();
            if old.lines().any(|l| serde_json::from_str::<tbs::report::Case>(l).map(|o| o.rules == c.rules && o.text == c.text).unwrap_or(false)) { continue }
            writeln!(out, "{line}").unwrap();
            n += 1;
        }
        println!("เพิ่ม {n} กรณีใน {}", path.display());
    }
    println!("แก้แล้ว {fixed} · ยังไม่ตรง {open} · ข้อมูลเสีย {broken}");
    if broken > 0 { std::process::exit(1) }
}

/// tbs words                                   the corrections of this user (and the team's, if set)
/// tbs words add <word> <dots|braille> [--text] [--doc file] [--set rules] [--by name]
/// tbs words remove <word> [--text]
/// tbs words export <file.json> | import <file.json>
/// tbs words pending | approve <n…> | reject <n…>   (the team's proposals, for the approver)
fn words(args: &[String]) {
    use tbs::corrections::*;
    let fail = |e: String| -> ! { eprintln!("{e}"); std::process::exit(2) };
    let st = tbs::settings::Settings::load();
    let kind = if args.iter().any(|a| a == "--text") { Kind::Text } else { Kind::Braille };
    let show = |r: &Rule| format!("{}\t{}\t{}\t{}", r.source, if r.kind == Kind::Braille { format!("{} ({})", r.result, cells::dots_of(&r.result)) } else { r.result.clone() }, match r.kind { Kind::Braille => "อักษรเบรลล์", Kind::Text => "คำ", Kind::Back => "แปลกลับ" }, r.rules);
    let team = || Team::new(&st.team_folder).unwrap_or_else(|| fail("ยังไม่ได้ตั้งโฟลเดอร์คำแก้ร่วมของทีม (team_folder ในการตั้งค่า)".into()));
    match args.first().map(String::as_str) {
        None => {
            for r in user() { println!("{}", show(&r)); }
            if let Some(t) = Team::new(&st.team_folder) { for r in t.approved() { println!("{}\tทีม", show(&r)); } }
        }
        Some("add") if args.len() >= 3 => {
            let set = option(args, "--set").unwrap_or_else(|| st.rules.clone());
            let result = if kind == Kind::Braille { tbs::report::dots_to_cells(&args[2]).unwrap_or_else(|e| fail(e)) } else { args[2].clone() };
            let r = Rule { kind, source: args[1].clone(), result, rules: if kind == Kind::Text { "*".into() } else { set }, by: option(args, "--by").unwrap_or_else(|| st.user_name.clone()), ..Default::default() };
            println!("{}", show(&r));
            match option(args, "--doc") { Some(d) => save_document(std::path::Path::new(&d), r), None => save_user(r) }.unwrap_or_else(|e| fail(e));
        }
        Some("remove") if args.len() >= 2 => remove_user(kind, &args[1]).unwrap_or_else(|e| fail(e)),
        Some("export") if args.len() >= 2 => println!("{}", export(std::path::Path::new(&args[1])).unwrap_or_else(|e| fail(e))),
        Some("import") if args.len() >= 2 => println!("{}", import(std::path::Path::new(&args[1])).unwrap_or_else(|e| fail(e))),
        Some("propose") => println!("{}", team().propose(&user(), &st.user_name).unwrap_or_else(|e| fail(e))),
        Some("pending") => for (i, p) in team().pending().iter().enumerate() { println!("{}\t{}\t{}\t{}", i + 1, p.who, show(&p.rule), p.team.clone().unwrap_or_default()); },
        Some(d @ ("approve" | "reject")) => {
            let t = team();
            let all = t.pending();
            let items: Vec<(String, Rule)> = args[1..].iter().filter_map(|n| n.parse::<usize>().ok()).filter_map(|n| all.get(n.wrapping_sub(1))).map(|p| (p.file.clone(), p.rule.clone())).collect();
            println!("{}", t.decide(&items, d == "approve", &st.user_name).unwrap_or_else(|e| fail(e)));
        }
        _ => fail("tbs words [add <คำ> <จุด> [--text] [--doc ไฟล์] | remove <คำ> | export <ไฟล์> | import <ไฟล์> | propose | pending | approve <n…> | reject <n…>]".into()),
    }
}

fn option(args: &[String], name: &str) -> Option<String> { args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned()) }

/// tbs back <file.brf|file.pef|file.txt> [--set rules] [-o out.txt]   or   tbs back -t "⠛⠥"
/// Braille back to print. A file is read as pages (page numbers dropped, paragraphs joined).
fn back(args: &[String]) {
    let set = option(args, "--set").unwrap_or_else(|| "sets/th-g2-ueb-g2".into());
    let b = tbs::back::Back::of(&set).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    let r = if let Some(t) = option(args, "-t") { b.text(&cells::cells(&t).unwrap_or(t)) } else {
        let f = &args[0];
        let bytes = std::fs::read(f).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(2) });
        let pages = tbs::back::read_pages(&bytes).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(2) });
        let st = tbs::settings::Settings::load();
        b.pages_corrected(&pages, Default::default(), tbs::corrections::back_words(&tbs::corrections::active(None, &set, &st.team_folder)))
    };
    match option(args, "-o") {
        Some(o) => std::fs::write(&o, &r.text).unwrap_or_else(|e| { eprintln!("{o}: {e}"); std::process::exit(2) }),
        None => println!("{}", r.text),
    }
    for c in &r.choices { eprintln!("อ่านได้ทั้งสองแบบ (บรรทัด {}): {} = {} / {} → {}", c.line + 1, c.cells, c.thai, c.english, if c.chosen_english { &c.english } else { &c.thai }); }
    if r.unread > 0 { eprintln!("อ่านไม่ได้ {} ช่อง", r.unread); }
}

/// tbs backtest [--set rules] [--misses n]: the golden sentences translated with the set and read back.
fn backtest(args: &[String]) {
    let sets: Vec<String> = match option(args, "--set") { Some(s) => vec![s], None => vec!["th/g0".into(), "th/g1".into(), "th/g2".into(), "sets/th-g1-ueb-g2".into(), "sets/th-g2-ueb-g2".into()] };
    let misses: usize = option(args, "--misses").and_then(|n| n.parse().ok()).unwrap_or(0);
    let path = rules_dir().parent().unwrap().join("golden/sentences.jsonl.gz");
    let reader = BufReader::new(GzDecoder::new(std::fs::File::open(&path).unwrap()));
    let mut texts: Vec<String> = vec![];
    for l in reader.lines().map_while(Result::ok) {
        let v: serde_json::Value = serde_json::from_str(&l).unwrap();
        if v["table"] == "th-g1.utb" { if let Some(t) = v["text"].as_str() { if !t.starts_with("!error") && !t.contains('\n') && !t.chars().any(|c| "*#`[]|<>".contains(c)) && !t.trim_start().starts_with("- ") { texts.push(t.to_string()); } } }
    }
    for name in sets {
        let t0 = std::time::Instant::now();
        let set = load(&name);
        let b = tbs::back::Back::of(&name).unwrap();
        let built = t0.elapsed();
        let (mut ok, mut chars, mut good, mut shown) = (0, 0usize, 0usize, 0);
        let (mut thai_n, mut thai_ok) = (0, 0);
        for t in &texts {
            let pure = !t.chars().any(|c| c.is_ascii_alphabetic());
            let cells = set.translate(t).cells;
            let r = b.text(&cells).text;
            if pure { thai_n += 1; if r == *t { thai_ok += 1 } }
            let only_thai = args.iter().any(|a| a == "--thai");
            if r == *t { ok += 1 } else if shown < misses && (pure || !only_thai) { shown += 1; println!("  {t}\n≠ {r}"); }
            // characters right: the longest common subsequence would be exact; position by position is enough to compare
            let a: Vec<char> = t.chars().collect();
            let z: Vec<char> = r.chars().collect();
            chars += a.len();
            good += lcs(&a, &z);
        }
        println!("{name}: ประโยคถูก {ok}/{} ({:.2}%), ภาษาไทยล้วน {thai_ok}/{thai_n} ({:.2}%), ตัวอักษร {:.2}% (สร้างดัชนี {:.1} วินาที)", texts.len(), ok as f64 * 100.0 / texts.len() as f64, thai_ok as f64 * 100.0 / thai_n.max(1) as f64, good as f64 * 100.0 / chars.max(1) as f64, built.as_secs_f64());
    }
}

fn lcs(a: &[char], b: &[char]) -> usize {
    let mut prev = vec![0usize; b.len() + 1];
    for x in a {
        let mut cur = vec![0usize; b.len() + 1];
        for (j, y) in b.iter().enumerate() { cur[j + 1] = if x == y { prev[j] + 1 } else { prev[j + 1].max(cur[j]) }; }
        prev = cur;
    }
    prev[b.len()]
}

/// tbs import <file.docx|.html|.epub|ncc.html|.opf|.zip> [-o out.txt]: the document as text with its structure
/// marked ([[รูปแบบ …]], pipe tables, [[เชิงอรรถ …]], [[หน้า n]]), ready to translate or to check.
fn import(args: &[String]) {
    let f = std::path::Path::new(&args[0]);
    let bytes = std::fs::read(f).unwrap_or_else(|e| { eprintln!("{}: {e}", f.display()); std::process::exit(2) });
    let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // OCR for scanned pages and pictures: --ocr auto|typhoon|tesseract|none, --ocr-url, --tesseract
    let cfg = tbs_ocr::Config { kind: option(args, "--ocr").unwrap_or_else(|| "auto".into()), url: option(args, "--ocr-url").unwrap_or_default(), model: option(args, "--ocr-model").unwrap_or_default(), tesseract: option(args, "--tesseract").unwrap_or_default(), figure_language: "Thai".into() };
    let engine = tbs_ocr::engine(&cfg).unwrap_or_else(|e| { eprintln!("OCR: {e}"); std::process::exit(2) });
    if let Some(e) = &engine { eprintln!("OCR: {}", e.name()); }
    let read = engine.as_ref().map(|e| move |b: &[u8], m: &str| e.recognize(b, m));
    let ocr = read.as_ref().map(|f| f as tbs::import::Ocr);
    let force = args.iter().any(|a| a == "--force-ocr");
    let r = match tbs::import::recognise(&name, &bytes) {
        Some("pdf") => tbs::import::pdf_with(&bytes, ocr, force),
        Some("image") => match ocr { Some(o) => tbs::import::image_with(&bytes, tbs::import::image_mime(&bytes), o), None => Err("ภาพต้องอ่านด้วย OCR".into()) },
        _ => tbs::import::read_with_warnings(&name, &bytes, f.parent()),
    };
    let (blocks, notes) = r.unwrap_or_else(|e| { eprintln!("{name}: {e}"); std::process::exit(1) });
    let mut d = tbs::structured::build(&blocks);
    d.warnings.extend(notes);
    match option(args, "-o") {
        Some(o) => std::fs::write(&o, &d.text).unwrap_or_else(|e| { eprintln!("{o}: {e}"); std::process::exit(2) }),
        None => print!("{}", d.text),
    }
    for w in &d.warnings { eprintln!("{w}"); }
}

/// tbs batch <folder> [-o output] [--sub] [--set rules]: every document of a folder as BRF (and a BRF per volume,
/// and the .brf.tbs to read back exactly), with the settings of the main program; the list in batch.tsv.
fn folder(args: &[String]) {
    let input = std::path::PathBuf::from(&args[0]);
    let output = option(args, "-o").map(std::path::PathBuf::from).unwrap_or_else(|| tbs::batch::default_output(&input));
    let mut s = tbs::settings::Settings::load();
    if let Some(r) = option(args, "--set") { s.rules = r; }
    let files = tbs::batch::files(&input, args.iter().any(|a| a == "--sub"), &output);
    if files.is_empty() { eprintln!("ไม่พบเอกสารใน {}", input.display()); std::process::exit(1) }
    let mut set = tbs::builtin::load(&s.rules).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    let ocr = tbs_ocr::engine(&tbs_ocr::Config::from_settings(&s)).ok().flatten().map(tbs_ocr::reader);
    let mut items = tbs::batch::load_list(&output);
    let mut failed = 0;
    for (k, f) in files.iter().enumerate() {
        let it = tbs::batch::translate(&mut set, &s, &input, &output, f, ocr.clone());
        println!("[{}/{}] {} · {} · {} หน้า{}", k + 1, files.len(), f.strip_prefix(&input).unwrap_or(f).display(), it.status, it.pages, if it.checks.is_empty() { String::new() } else { format!(" · ควรตรวจ {}", it.checks.len()) });
        if it.status != "แปลแล้ว" { failed += 1; }
        match items.iter_mut().find(|x| x.file == it.file) { Some(old) => { let printed = old.printed.clone(); *old = it; old.printed = printed; } None => items.push(it) }
    }
    tbs::batch::save_list(&output, &items).unwrap_or_else(|e| eprintln!("{e}"));
    println!("ผลลัพธ์อยู่ที่ {}", output.display());
    if failed > 0 { std::process::exit(1) }
}
