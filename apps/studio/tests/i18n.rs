//! Every Thai label of the window and every message of app.js has its English translation in i18n.js.

const HTML: &str = include_str!("../ui/index.html");
const APP: &str = include_str!("../ui/app.js");
const I18N: &str = include_str!("../ui/i18n.js");

fn thai(s: &str) -> bool { s.chars().any(|c| ('\u{e00}'..='\u{e7f}').contains(&c)) }

/// The keys of the EN table: 'Thai': 'English', one per line.
fn keys() -> std::collections::HashSet<String> {
    let table = &I18N[I18N.find("const EN = {").unwrap()..I18N.find("\n};").unwrap()];
    table.lines().filter_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix('\'')?;
        let mut key = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c { '\\' => key.push(chars.next()?), '\'' => return Some(key), c => key.push(c) }
        }
        None
    }).collect()
}

/// Text between tags and the values of aria-label, title and placeholder, as the page shows them.
fn page_texts() -> Vec<String> {
    let mut out = Vec::new();
    let body = &HTML[HTML.find("<body>").unwrap()..];
    let mut rest = body;
    while let Some(i) = rest.find('<') {
        let text = rest[..i].split_whitespace().collect::<Vec<_>>().join(" ");
        if thai(&text) { out.push(text.replace("&amp;", "&").replace("&quot;", "\"")); }
        let end = rest[i..].find('>').unwrap() + i;
        let tag = &rest[i..end];
        if tag.starts_with("<!--") { rest = &rest[rest[i..].find("-->").unwrap() + i + 3..]; continue }
        for attr in ["aria-label=\"", "title=\"", "placeholder=\""] {
            if let Some(a) = tag.find(attr) {
                let v = &tag[a + attr.len()..];
                let v = &v[..v.find('"').unwrap()];
                if thai(v) { out.push(v.to_string()); }
            }
        }
        rest = &rest[end + 1..];
    }
    out
}

#[test]
fn the_page_is_translated() {
    let keys = keys();
    assert!(keys.len() > 300);
    let missing: Vec<String> = page_texts().into_iter().filter(|t| !keys.contains(t)).collect();
    assert!(missing.is_empty(), "labels with no English: {missing:#?}");
}

#[test]
fn messages_are_translated() {
    let keys = keys();
    let mut missing = Vec::new();
    for (k, _) in APP.match_indices("tx('") {
        let rest = &APP[k + 4..];
        let mut key = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c { '\\' => key.push(chars.next().unwrap()), '\'' => break, c => key.push(c) }
        }
        if thai(&key) && !keys.contains(&key) { missing.push(key); }
    }
    assert!(missing.is_empty(), "messages with no English: {missing:#?}");
}

#[test]
fn no_thai_message_is_left_out_of_tx() {
    // Thai string literals in app.js that are shown without tx(): only the values the code compares or
    // writes into markers ([[ภาพนูน ชนิด=…]]) may stay.
    let data = ["ข้อความ", "โน้ตดนตรีสากล", "โน้ตไทย", "ไฟล์อักษรเบรลล์ ไม่ต้องแปล", "เอกสาร", "แปลแล้ว", "ลายเส้น", "อัตโนมัติ", "ทึบ",
        "ไม่ซับซ้อน", "พื้นที่", "ห่าง", "แผนที่", "แผนภูมิ", "ทแยง", "ภาพถ่าย", "เส้น", "ละเอียด", "กลับสี", "ล่าง", "คำอธิบาย=ล่าง", "บน",
        "ชนิด", "แบบ", "ลาย", "หนา", "ลบจุด", "เข้ม", "คำอธิบาย", "ชนิด=… ป้าย=…"];
    // the program without the messages already given to tx()
    let mut app = String::new();
    let mut rest = APP;
    while let Some(k) = rest.find("tx('") {
        app.push_str(&rest[..k]);
        let mut chars = rest[k + 4..].char_indices();
        let mut end = rest.len() - k - 4;
        while let Some((i, c)) = chars.next() {
            if c == '\\' { chars.next(); } else if c == '\'' { end = i + 1; break }
        }
        rest = &rest[k + 4 + end..];
    }
    app.push_str(rest);
    let mut left = Vec::new();
    for q in ['\'', '"'] {
        let mut rest = app.as_str();
        while let Some(i) = rest.find(q) {
            let after = &rest[i + 1..];
            let Some(j) = after.find(q) else { break };
            let lit = &after[..j];
            let before = &rest[..i];
            if thai(lit) && !lit.contains('\n') && !before.ends_with("tx(") && !data.contains(&lit) && !lit.contains("=${") {
                left.push(lit.to_string());
            }
            rest = &after[j + 1..];
        }
    }
    left.retain(|l| !l.starts_with("<!DOCTYPE") && !l.contains("${"));
    assert!(left.is_empty(), "Thai text shown without tx(): {left:#?}");
}
