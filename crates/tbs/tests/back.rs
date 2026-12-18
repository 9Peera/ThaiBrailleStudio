//! Back-translation: the golden sentences (Thai only) translated and read back; a laid-out document read back
//! into paragraphs. The thresholds are where version 1.0 stands; they may only go up.
#![cfg(feature = "builtin-rules")]
use std::io::{BufRead, BufReader};

fn thai_sentences() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/sentences.jsonl.gz");
    let r = BufReader::new(flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()));
    r.lines().map_while(Result::ok).filter_map(|l| {
        let v: serde_json::Value = serde_json::from_str(&l).ok()?;
        let t = v["text"].as_str()?.to_string();
        (v["table"] == "th-g1.utb" && !t.starts_with("!error") && !t.contains('\n') && !t.chars().any(|c| c.is_ascii_alphabetic() || "*#`[]|<>".contains(c)) && !t.trim_start().starts_with("- ")).then_some(t)
    }).collect()
}

#[test]
fn thai_reads_back() {
    let texts = thai_sentences();
    for (name, at_least) in [("th/g1", 99.0), ("sets/th-g2-ueb-g2", 93.0)] {
        let set = tbs::builtin::load(name).unwrap();
        let b = tbs::back::Back::of(name).unwrap();
        let ok = texts.iter().filter(|t| b.text(&set.translate(t).cells).text == **t).count();
        let pct = ok as f64 * 100.0 / texts.len() as f64;
        assert!(pct >= at_least, "{name}: {ok}/{} = {pct:.2}% < {at_least}%", texts.len());
    }
}

#[test]
fn pages_read_back_as_paragraphs() {
    let name = "th/g1";
    let mut set = tbs::builtin::load(name).unwrap();
    let text = "บทที่ 1 แมว\n\nแมวเป็นสัตว์เลี้ยงที่คนไทยนิยมเลี้ยงกันมากเพราะน่ารักและเลี้ยงง่าย [[หน้า 5]]แมวชอบนอนตอนกลางวัน\n\nสุนัขก็เป็นสัตว์เลี้ยงเหมือนกัน";
    let mut opts = tbs::document::Options { width: 20, lines: 5, ..Default::default() };
    opts.profile.print_pages = tbs::format::PrintPages::Line;
    let laid = tbs::document::text_layout(&mut set, text, &opts);
    assert!(laid.pages.len() > 1);
    let b = tbs::back::Back::of(name).unwrap();
    let r = b.pages(&laid.pages);
    let lines: Vec<&str> = r.text.lines().collect();
    assert_eq!(lines[0], "บทที่ 1 แมว", "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("แมวเป็นสัตว์เลี้ยงที่คนไทยนิยมเลี้ยงกันมาก")), "{lines:?}");
    assert!(r.text.contains("[[หน้า 5]]แมวชอบ"), "{lines:?}");
    assert_eq!(*lines.last().unwrap(), "สุนัขก็เป็นสัตว์เลี้ยงเหมือนกัน", "{lines:?}");
    // through a BRF file
    let brf = tbs::document::to_brf(&laid.pages);
    let pages = tbs::back::read_pages(brf.as_bytes()).unwrap();
    assert_eq!(b.pages(&pages).text, r.text);
}
