//! The interface language (Thai or English) of the program, the Word add-in and the Notepad++ plugin,
//! the user manual in both languages, and the manual as HTML.
//!
//! Messages are written in both languages where they are made: `tr!("ไทย", "English")`. The language is set
//! once from the settings (`ui_language`: "auto", "th" or "en") with [`set`].

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// The language a setting means: "th" or "en". "auto" (or anything else) follows the system: Thai when the
/// system language is Thai, otherwise English.
pub fn resolve(setting: &str, system_is_thai: bool) -> &'static str {
    match setting {
        "th" => "th",
        "en" => "en",
        _ => if system_is_thai { "th" } else { "en" },
    }
}

/// Use this language ("th" or "en") for messages from now on.
pub fn set(lang: &str) { ENGLISH.store(lang == "en", Ordering::Relaxed); }

/// Messages are in English.
pub fn english() -> bool { ENGLISH.load(Ordering::Relaxed) }

/// "th" or "en": the language in use.
pub fn current() -> &'static str { if english() { "en" } else { "th" } }

/// The text in the language in use: `tr!("ไทย", "English")`, or with format arguments for both:
/// `tr!("หน้า {}", "Page {}", n)`.
#[macro_export]
macro_rules! tr {
    ($th:expr, $en:expr) => { if $crate::i18n::english() { $en } else { $th } };
    ($th:expr, $en:expr, $($arg:tt)+) => {
        if $crate::i18n::english() { format!($en, $($arg)+) } else { format!($th, $($arg)+) }
    };
}

/// `format!` in the language in use, with arguments named inside the strings: `trf!("เปิด {path} ไม่ได้", "Could not open {path}")`.
#[macro_export]
macro_rules! trf {
    ($th:literal, $en:literal) => { if $crate::i18n::english() { format!($en) } else { format!($th) } };
}

/// Whether a Windows UI language id (LANGID) is Thai.
pub fn langid_is_thai(langid: u16) -> bool { langid & 0x3ff == 0x1e }

/// Whether a locale name such as "th_TH.UTF-8" or "th-TH" is Thai.
pub fn locale_is_thai(name: &str) -> bool { name.to_ascii_lowercase().starts_with("th") }

const MANUAL_TH: &str = include_str!("../../../docs/manual/th.md");
const MANUAL_EN: &str = include_str!("../../../docs/manual/en.md");

/// The user manual in Markdown: "en" in English, anything else in Thai.
pub fn manual(lang: &str) -> &'static str { if lang == "en" { MANUAL_EN } else { MANUAL_TH } }

/// English names of the built-in rule sets (their `description` lines are in Thai).
pub fn rule_set_name_en(name: &str) -> Option<&'static str> {
    Some(match name {
        "sets/th-g2-ueb-g2" => "Thai grade 2 (2016 standard) with English UEB grade 2",
        "sets/th-g2-ueb-g1" => "Thai grade 2 (2016 standard) with English UEB grade 1",
        "sets/th-g1-ueb-g2" => "Thai grade 1 with English UEB grade 2",
        "sets/th-g2-ebae-g2" => "Thai grade 2 (2016 standard) with English EBAE grade 2",
        "sets/th-g2-ebae-g1" => "Thai grade 2 (2016 standard) with English EBAE grade 1",
        "sets/th-g1-ebae-g2" => "Thai grade 1 with English EBAE grade 2",
        "sets/th-g1-ebae-g1" => "Thai grade 1 with English EBAE grade 1",
        "sets/th-g2-comp" => "Thai grade 2 (2016 standard) with computer braille",
        "th/g2" => "Thai braille grade 2 (2016 standard)",
        "th/g1" => "Thai braille grade 1",
        "th/g0" => "Thai braille grade 0",
        "math/nemeth" => "Nemeth mathematics (the whole text is mathematics; Thai words in Thai grade 1)",
        "lo/g1" => "Lao (uncontracted)",
        "vi/g2" => "Vietnamese grade 2 (one-syllable word contractions, Sao Mai)",
        "vi/g1" => "Vietnamese grade 1 (consonant, diphthong and rhyme contractions, Sao Mai)",
        "vi/g0" => "Vietnamese uncontracted (grade 0)",
        "zh/std" => "Mandarin Chinese (国家通用盲文, with tones)",
        "ja/kana" => "Japanese (kana; kanji need a reading)",
        "ko/std" => "Korean (한국 점자, 2024 standard)",
        _ => return None,
    })
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Inline Markdown: `code`, **bold**, and bare https:// links. Everything else is escaped.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        // code spans: any number of backticks, closed by the same number
        if rest.starts_with('`') {
            let ticks = rest.chars().take_while(|&c| c == '`').count();
            let fence = &rest[..ticks];
            if let Some(end) = rest[ticks..].find(fence) {
                let code = rest[ticks..ticks + end].trim();
                out.push_str(&format!("<code>{}</code>", escape(code)));
                rest = &rest[ticks + end + ticks..];
                continue;
            }
        }
        if let Some(r) = rest.strip_prefix("**") {
            if let Some(end) = r.find("**") {
                out.push_str(&format!("<strong>{}</strong>", inline(&r[..end])));
                rest = &r[end + 2..];
                continue;
            }
        }
        if rest.starts_with("https://") {
            let end = rest.find(|c: char| c.is_whitespace() || c == ')' || c == '<').unwrap_or(rest.len());
            let url = rest[..end].trim_end_matches(['.', ',']);
            out.push_str(&format!("<a href=\"{0}\">{0}</a>", escape(url)));
            rest = &rest[url.len()..];
            continue;
        }
        let next = rest.char_indices().skip(1).find(|&(_, c)| c == '`' || c == '*' || c == 'h').map(|(i, _)| i).unwrap_or(rest.len());
        out.push_str(&escape(&rest[..next]));
        rest = &rest[next..];
    }
    out
}

fn table_cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}

/// The manual (or any simple Markdown: headings, paragraphs, lists, tables, code blocks) as HTML for a
/// screen reader: real headings, lists and tables with header cells. Headings get ids (`h-1`, `h-2`, …)
/// for the table of contents.
pub fn markdown_html(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    let mut html = String::new();
    let mut i = 0;
    let mut heading = 0;
    let mut para: Vec<String> = Vec::new();
    // open lists: (indent, "ul" | "ol")
    let mut lists: Vec<(usize, &str)> = Vec::new();
    let mut item_open = false;

    fn close_para(html: &mut String, para: &mut Vec<String>) {
        if !para.is_empty() { html.push_str(&format!("<p>{}</p>\n", para.join("<br>\n"))); para.clear(); }
    }
    fn close_lists(html: &mut String, lists: &mut Vec<(usize, &str)>, item_open: &mut bool, to: usize) {
        while lists.len() > to {
            let (_, kind) = lists.pop().unwrap();
            if *item_open { html.push_str("</li>"); }
            html.push_str(&format!("</{kind}>\n"));
            *item_open = !lists.is_empty();
        }
    }

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();

        if trimmed.starts_with("```") && !trimmed[3..].contains("```") {
            close_para(&mut html, &mut para);
            close_lists(&mut html, &mut lists, &mut item_open, 0);
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") { code.push(lines[i]); i += 1; }
            html.push_str(&format!("<pre><code>{}</code></pre>\n", escape(&code.join("\n"))));
            i += 1;
            continue;
        }
        if trimmed.is_empty() {
            close_para(&mut html, &mut para);
            i += 1;
            continue;
        }
        if let Some(level) = (1..=6).find(|&n| trimmed.starts_with(&format!("{} ", "#".repeat(n)))) {
            close_para(&mut html, &mut para);
            close_lists(&mut html, &mut lists, &mut item_open, 0);
            heading += 1;
            html.push_str(&format!("<h{level} id=\"h-{heading}\">{}</h{level}>\n", inline(trimmed[level + 1..].trim())));
            i += 1;
            continue;
        }
        if trimmed.starts_with('|') && i + 1 < lines.len() && lines[i + 1].trim_start().starts_with("|-") || trimmed.starts_with("|---") {
            close_para(&mut html, &mut para);
            close_lists(&mut html, &mut lists, &mut item_open, 0);
            let head = table_cells(trimmed);
            html.push_str("<table>\n<thead><tr>");
            for c in &head { html.push_str(&format!("<th scope=\"col\">{}</th>", inline(c))); }
            html.push_str("</tr></thead>\n<tbody>\n");
            i += 2;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                html.push_str("<tr>");
                for (k, c) in table_cells(lines[i]).iter().enumerate() {
                    if k == 0 { html.push_str(&format!("<th scope=\"row\">{}</th>", inline(c))); } else { html.push_str(&format!("<td>{}</td>", inline(c))); }
                }
                html.push_str("</tr>\n");
                i += 1;
            }
            html.push_str("</tbody>\n</table>\n");
            continue;
        }
        let bullet = trimmed.strip_prefix("- ").map(|t| ("ul", t));
        let number = trimmed.find(". ").filter(|&k| k > 0 && k <= 3 && trimmed[..k].chars().all(|c| c.is_ascii_digit())).map(|k| ("ol", &trimmed[k + 2..]));
        if let Some((kind, text)) = bullet.or(number) {
            close_para(&mut html, &mut para);
            while lists.last().is_some_and(|&(d, _)| d > indent) { let to = lists.len() - 1; close_lists(&mut html, &mut lists, &mut item_open, to); }
            if lists.last().is_some_and(|&(d, k)| d == indent && k != kind) { let to = lists.len() - 1; close_lists(&mut html, &mut lists, &mut item_open, to); }
            if lists.last().is_none_or(|&(d, _)| d < indent) {
                html.push_str(&format!("<{kind}>\n"));
                lists.push((indent, kind));
            } else if item_open {
                html.push_str("</li>\n");
            }
            html.push_str(&format!("<li>{}", inline(text)));
            item_open = true;
            i += 1;
            continue;
        }
        if !lists.is_empty() && indent > 0 {
            // a continuation line of a list item
            html.push_str(&format!("<br>{}", inline(trimmed)));
            i += 1;
            continue;
        }
        close_lists(&mut html, &mut lists, &mut item_open, 0);
        para.push(inline(trimmed));
        i += 1;
    }
    close_para(&mut html, &mut para);
    close_lists(&mut html, &mut lists, &mut item_open, 0);
    html
}

/// The headings of Markdown as (level, id, text) for a table of contents, matching [`markdown_html`]'s ids.
pub fn markdown_headings(md: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim_start();
        if t.starts_with("```") && !t[3..].contains("```") { in_code = !in_code; continue; }
        if in_code { continue; }
        if let Some(level) = (1..=6).find(|&n| t.starts_with(&format!("{} ", "#".repeat(n)))) {
            let n = out.len() + 1;
            out.push((level, format!("h-{n}"), t[level + 1..].trim().replace("**", "")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        assert_eq!(resolve("th", false), "th");
        assert_eq!(resolve("en", true), "en");
        assert_eq!(resolve("auto", true), "th");
        assert_eq!(resolve("auto", false), "en");
        assert!(langid_is_thai(0x041e) && !langid_is_thai(0x0409));
        assert!(locale_is_thai("th_TH.UTF-8") && !locale_is_thai("en_US"));
    }

    #[test]
    fn markdown() {
        let h = markdown_html("# Title\n\nA **bold** `code` line\nnext\n\n1. one\n   more\n2. two\n   - inner\n\n| a | b |\n|---|---|\n| x | y |\n\n```\n<raw>\n```\nsee https://example.com/x.\n");
        assert!(h.contains("<h1 id=\"h-1\">Title</h1>"), "{h}");
        assert!(h.contains("<p>A <strong>bold</strong> <code>code</code> line<br>\nnext</p>"), "{h}");
        assert!(h.contains("<ol>\n<li>one<br>more</li>\n<li>two<ul>\n<li>inner</li></ul>\n</li></ol>"), "{h}");
        assert!(h.contains("<th scope=\"col\">a</th>") && h.contains("<th scope=\"row\">x</th><td>y</td>"), "{h}");
        assert!(h.contains("<pre><code>&lt;raw&gt;</code></pre>"), "{h}");
        assert!(h.contains("<a href=\"https://example.com/x\">https://example.com/x</a>."), "{h}");
        assert_eq!(markdown_html("```` ```abc ````"), "<p><code>```abc</code></p>\n");
    }

    #[test]
    fn manuals_have_the_same_chapters() {
        let th = markdown_headings(manual("th"));
        let en = markdown_headings(manual("en"));
        assert!(th.len() > 20);
        assert_eq!(th.len(), en.len(), "the Thai and English manuals should have the same headings");
        for (a, b) in th.iter().zip(&en) {
            assert_eq!(a.0, b.0, "{} / {}", a.2, b.2);
            // numbered chapters keep their numbers
            let num = |s: &str| s.split('.').next().filter(|n| n.chars().all(|c| c.is_ascii_digit())).map(str::to_string);
            assert_eq!(num(&a.2), num(&b.2), "{} / {}", a.2, b.2);
        }
        let html = markdown_html(manual("th"));
        assert!(!html.contains("**") && !html.contains("<p>|"), "unconverted Markdown");
    }

    #[test]
    fn rule_sets_have_english_names() {
        for name in crate::builtin::CHOICES { assert!(rule_set_name_en(name).is_some(), "{name}"); }
    }
}
