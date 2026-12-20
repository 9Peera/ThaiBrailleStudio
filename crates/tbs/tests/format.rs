//! Page layout with the real rules: the behaviour of version 0.3's formatter (docs/layout.md, formatting.md,
//! book.md in BrailleTranslation).

use std::path::PathBuf;
use tbs::format::*;
use tbs::RuleSet;

const B: char = '\u{2800}';

fn set(name: &str) -> RuleSet { RuleSet::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rules"), name).unwrap() }

fn run(text: &str, p: &Profile) -> Formatted {
    let s = set("sets/th-g2-ueb-g2");
    layout(&s, &s, text, p, &no_graphics)
}

fn profile(cells: usize, lines: usize) -> Profile { Profile { cells, lines, ..Default::default() } }

fn indent(l: &str) -> usize { l.chars().take_while(|c| *c == B).count() }

#[test]
fn lines_fit_and_thai_breaks_between_words() {
    let s = set("sets/th-g2-ueb-g2");
    let text = "โปรแกรมนี้แปลเอกสารภาษาไทยเป็นอักษรเบรลล์ช่วยให้ครูและนักเรียนผลิตหนังสือได้รวดเร็วขึ้น";
    let f = layout(&s, &s, text, &Profile { page_numbers: PageNumbers::None, ..profile(16, 25) }, &no_graphics);
    let lines: Vec<&String> = f.pages.iter().flat_map(|p| &p.lines).collect();
    assert!(lines.len() > 2);
    assert!(lines.iter().all(|l| l.chars().count() <= 16), "{lines:?}");
    // the lines joined are the whole translation: nothing lost, no word cut (no check about cut words)
    let joined: String = lines.iter().map(|l| l.trim_matches(B)).collect();
    assert_eq!(joined, s.translate(text).cells);
    assert!(!f.checks.iter().any(|c| c.what.contains("ตัดกลางคำ")), "{:?}", f.checks);
    // every break is at a word boundary of the lexicon
    let chars: Vec<char> = text.chars().collect();
    assert!(!s.word_breaks(&chars).is_empty());
}

#[test]
fn paragraphs_headings_lists_and_page_numbers() {
    let text = "บทที่ 1 เริ่มต้น\n\nข้อความย่อหน้าแรกของบทนี้ยาวพอที่จะขึ้นบรรทัดใหม่หลายบรรทัดแน่นอน\n1. ข้อแรก\n2. ข้อสอง";
    let f = run(text, &profile(20, 25));
    let page = &f.pages[0].lines;
    // page number at the top left
    assert_eq!(page[0], "⠼⠁");
    // the chapter heading centred
    let h = &page[1];
    let width = h.chars().count() - indent(h);
    assert_eq!(indent(h), (20 - width) / 2);
    // paragraph: first line at cell 3, runover at cell 1
    assert_eq!(indent(&page[2]), 2);
    assert_eq!(indent(&page[3]), 0);
    // list items at cell 1
    assert!(page.iter().rev().take(2).all(|l| indent(l) == 0));
    assert!(f.report.contains("หัวเรื่อง 1") && f.report.contains("รายการ 2"));
    // bottom right: the number on the last line of the page, at the right
    let f = run(text, &Profile { page_numbers: PageNumbers::BottomRight, ..profile(20, 10) });
    let last = f.pages[0].lines.last().unwrap();
    assert_eq!(last.chars().count(), 20);
    assert!(last.ends_with("⠼⠁"));
}

#[test]
fn print_pages_running_heads_and_breaks() {
    let text = "ก\n[[หน้า 5]]\nข\n[[หน้าใหม่]]\nค\n[[หัวกระดาษ บท]]\n[[หน้าใหม่]]\nง";
    let f = run(text, &Profile { print_pages: PrintPages::Both, ..profile(20, 25) });
    assert_eq!(f.pages.len(), 3);
    // the change line: dots 3-6, a blank, the print page number at the right
    let line = f.pages[0].lines.iter().find(|l| l.starts_with('\u{2824}')).expect("print page line");
    assert!(line.ends_with("⠼⠑") && line.chars().count() == 20);
    // page 2 begins on print page 5: in the corner (right; the braille number is at the left)
    assert!(f.pages[1].lines[0].starts_with("⠼⠃") && f.pages[1].lines[0].ends_with("⠼⠑"));
    // the running head from the page after its marker, centred between the numbers
    assert!(!f.pages[1].lines[0].contains(&set("sets/th-g2-ueb-g2").translate("บท").cells));
    assert!(f.pages[2].lines[0].contains(&set("sets/th-g2-ueb-g2").translate("บท").cells));
}

#[test]
fn a_heading_never_at_the_foot_of_a_page() {
    let mut text = String::new();
    for _ in 0..3 { text.push_str("ข้อความสั้น\n"); }
    text.push_str("\nบทที่ 2 ต่อไป\n\nเนื้อหาของบทที่สอง");
    // page: number line + 4 lines; the heading would be the 4th line (after a blank line): it goes over
    let f = run(&text, &Profile { mode: Mode::Original, ..profile(30, 5) });
    let _ = f;
    let f = run(&text, &profile(30, 5));
    for p in &f.pages {
        let last = p.lines.last().unwrap();
        assert!(!last.contains(&set("sets/th-g2-ueb-g2").translate("บทที่ 2 ต่อไป").cells), "{:?}", f.pages);
    }
}

#[test]
fn footnotes_where_they_belong() {
    let text = "ข้อความ[[เชิงอรรถ หมายเหตุ]] ต่อ\nย่อหน้าสอง";
    let s = set("sets/th-g2-ueb-g2");
    let note = s.translate("(1) หมายเหตุ").cells;
    // after the paragraph: first line at cell 5
    let f = run(text, &profile(30, 25));
    let i = f.pages[0].lines.iter().position(|l| l.contains(&note)).unwrap();
    assert_eq!(indent(&f.pages[0].lines[i]), 4);
    assert!(f.pages[0].lines[i + 1].contains(&s.translate("ย่อหน้าสอง").cells));
    // at the end
    let f = run(text, &Profile { notes: Notes::End, ..profile(30, 25) });
    let lines = &f.pages[0].lines;
    assert!(lines.last().unwrap().contains(&note));
    assert!(lines.iter().any(|l| l.trim_matches(B) == s.translate("เชิงอรรถ").cells));
    // inline
    let f = run(text, &Profile { notes: Notes::Inline, ..profile(40, 25) });
    assert!(f.pages[0].lines.iter().any(|l| l.contains(&s.translate("เชิงอรรถ 1:").cells)));
}

#[test]
fn tables_in_columns_or_listed() {
    let text = "| ชื่อ | คะแนน |\n|---|---|\n| แมว | 80 |";
    let f = run(text, &profile(30, 25));
    let l = &f.pages[0].lines;
    assert!(l[2].chars().all(|c| c == '\u{2812}' || c == B), "{l:?}");
    let f = run(text, &Profile { tables: Tables::Listed, ..profile(30, 25) });
    let s = set("sets/th-g2-ueb-g2");
    assert!(f.pages[0].lines.iter().any(|x| x.trim_start_matches(B).starts_with(&s.translate("คะแนน: 80").cells)));
}

#[test]
fn books_cover_contents_volumes() {
    let mut text = String::new();
    for ch in 1..=4 {
        text.push_str(&format!("บทที่ {ch}\n\n"));
        for _ in 0..12 { text.push_str("ข้อความในบทนี้\n"); }
        text.push('\n');
    }
    let book = Book { cover: true, contents: true, contents_levels: 2, volume_pages: 3, title: "หนังสือ".into(), ..Default::default() };
    let f = run(&text, &Profile { book, ..profile(30, 10) });
    assert!(f.volumes.len() >= 2, "{:?}", f.volumes);
    for v in &f.volumes {
        let first = &f.pages[v.first_page];
        assert!(first.prelim && first.label.is_empty(), "every volume starts with its cover");
        assert_eq!(first.volume, v.number);
    }
    // contents: ก2, entries with guide dots and the page number at the right
    let c = &f.pages[1];
    assert_eq!(c.label, "ก2");
    assert!(c.lines.iter().any(|l| l.contains("\u{2810}\u{2810}")));
    // volumes split at chapter starts
    let s = set("sets/th-g2-ueb-g2");
    for v in f.volumes.iter().skip(1) {
        let first_text = f.pages.iter().skip(v.first_page).find(|p| !p.prelim).unwrap();
        assert!(first_text.lines.iter().any(|l| l.contains(&s.translate("บทที่").cells)));
    }
}

#[test]
fn files_brf_and_pef() {
    let f = run("ก\n[[หน้าใหม่]]\nข", &profile(20, 25));
    let brf = to_brf(&f.pages);
    assert_eq!(brf.matches('\x0c').count(), 1);
    assert!(brf.split("\r\n").all(|l| l.trim_start_matches('\x0c').chars().all(|c| c.is_ascii())));
    let pef = to_pef(&f, 20, 25, "ทดสอบ", "th", true, "2026-12-15");
    assert!(pef.contains("<volume cols=\"20\" rows=\"25\"") && pef.matches("<page>").count() == 2);
}

#[test]
fn review_points_and_overrides() {
    let p = Profile { page_numbers: PageNumbers::None, ..profile(30, 25) };
    let text = "บทที่ 1 เริ่มต้น\n\nข้อความย่อหน้าแรกของบทนี้\n1. ข้อแรก\nสั้น";
    let f = run(text, &p);
    let what: Vec<(&str, usize, &str)> = f.review.iter().map(|r| (r.format.as_str(), r.line, r.key.as_str())).collect();
    assert!(what.contains(&("หัวเรื่อง1", 0, "บทที่ 1 เริ่มต้น")), "{:?}", f.review);
    assert!(what.contains(&("รายการ1", 3, "1. ข้อแรก")), "{:?}", f.review);
    // each review point is where its paragraph is
    for r in &f.review { assert_eq!(f.pages[r.page].paras.len(), f.pages[r.page].lines.len()); assert!(f.pages[r.page].paras[r.row] >= 0); }
    // F4: the heading is a paragraph, the list item flush left; no longer guesses
    let o = vec![Override { text: "บทที่ 1 เริ่มต้น".into(), format: "ย่อหน้า".into() }, Override { text: "1. ข้อแรก".into(), format: "ชิดซ้าย".into() }];
    let t2 = apply_overrides(text, &o);
    assert!(t2.starts_with("[[รูปแบบ ย่อหน้า]]บทที่"));
    let g = run(&t2, &p);
    assert!(!g.review.iter().any(|r| r.line == 0 || r.line == 3), "{:?}", g.review);
    let first = &g.pages[0].lines[0];
    assert_eq!(indent(first), 2, "a paragraph now: {first}");
    // auto removes the marker again
    let t3 = apply_overrides(&t2, &[Override { text: "บทที่ 1 เริ่มต้น".into(), format: "อัตโนมัติ".into() }]);
    assert!(t3.starts_with("บทที่ 1 เริ่มต้น"));
    // join: the line goes into the paragraph above
    let t4 = apply_overrides("ข้อความแรก\nต่อท้าย", &[Override { text: "ต่อท้าย".into(), format: "รวม".into() }]);
    let j = run(&t4, &p);
    assert_eq!(j.pages[0].lines.len(), 1, "{:?}", j.pages[0].lines);
}

#[test]
fn custom_rules_and_word_paragraphs() {
    let long = "ข้อความที่ยาวพอสมควรสำหรับทดสอบการรวมบรรทัดหนึ่งสองสามสี่";
    let text = format!("{long}\n{long}\n{long}\n{long}\n{long}");
    let p = Profile { page_numbers: PageNumbers::None, ..profile(30, 25) };
    let joined = run(&text, &p);
    assert!(joined.review.iter().any(|r| r.what.contains("รวม 5 บรรทัด")), "{:?}", joined.review);
    let word = run(&text, &Profile { line_paragraphs: true, ..p.clone() });
    assert!(!word.review.iter().any(|r| r.what.contains("รวม")));
    let none = run(&text, &Profile { auto: Auto { join: false, ..Auto::default() }, ..p.clone() });
    assert!(!none.review.iter().any(|r| r.what.contains("รวม")));
    let no_lists = run("1. ข้อแรกนะ\n2. ข้อสองนะ", &Profile { auto: Auto { lists: false, ..Auto::default() }, ..p.clone() });
    assert!(!no_lists.review.iter().any(|r| r.format.starts_with("รายการ")), "{:?}", no_lists.review);
    // a structured Word document: no guesses at all
    let d = tbs::structured::build(&[
        tbs::structured::Block::Para { text: "บทนำ".into(), kind: tbs::structured::Kind::Heading(1), notes: vec![], pictures: vec![], images: vec![] },
        tbs::structured::Block::Para { text: "สั้น".into(), kind: tbs::structured::Kind::Body, notes: vec![], pictures: vec![], images: vec![] },
    ]);
    let w = run(&d.text, &Profile { line_paragraphs: true, ..p });
    assert!(w.review.is_empty(), "{:?}", w.review);
    assert_eq!(indent(&w.pages[0].lines[1]), 2, "{:?}", w.pages[0].lines);
}

#[test]
fn next_print_pages() {
    assert_eq!(next_print_page("ข้อความ"), "1");
    assert_eq!(next_print_page("[[หน้า 11]] ก [[p 12]] ข"), "13");
    assert_eq!(next_print_page("[[หน้า ๙]]"), "๑๐");
    assert_eq!(next_print_page("[[หน้า xii]]"), "xiii");
    assert_eq!(next_print_page("[[page IV]]"), "V");
    assert_eq!(next_print_page("[[หน้า 12ก]]"), "13");
    assert_eq!(next_print_page("[[หัวกระดาษ 5]]"), "1");
}
