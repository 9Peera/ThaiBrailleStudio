//! Problem and suggestion reports that reach the developers intact, by e-mail or as a GitHub issue.
//!
//! A report is readable text (the braille also as dot numbers, which no mail program changes) followed by
//! a data block: the report as JSON in base64, in lines of 76 characters, with a CRC-32 of the JSON. The
//! block survives line wrapping, quoting ("> ") and changed character sets; a damaged block is detected.
//! `parse` finds every report in a text (a mail, an issue, a file), so that each can be checked against the
//! rules and kept as a test (golden/reports.jsonl).

use serde::{Deserialize, Serialize};

pub const EMAIL: &str = "9peera@gmail.com";
pub const REPOSITORY: &str = "9Peera/ThaiBrailleStudio";
const BEGIN: &str = "-----BEGIN TBS REPORT-----";
const END: &str = "-----END TBS REPORT-----";

/// Braille as cells and as dot numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Braille { pub cells: String, pub dots: String }

impl Braille {
    pub fn from_cells(cells: &str) -> Braille { Braille { cells: cells.to_string(), dots: crate::cells::dots_of(cells) } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// 1
    pub version: u32,
    /// "translation" (แปลผิด), "back" (แปลกลับผิด), "suggestion" (ข้อเสนอแนะ), "problem" (ปัญหาการใช้งาน).
    pub kind: String,
    /// The rule set.
    pub rules: String,
    /// The print text that was translated wrongly.
    pub text: String,
    /// What the program gave, and what it should give (typed by the reporter in braille).
    pub got: Braille,
    pub want: Braille,
    /// The right print word (for a back-translation or a word written wrongly in print).
    pub correct: String,
    /// The text around it (a sentence), when the word alone translates differently.
    pub context: String,
    pub comment: String,
    /// Name, e-mail or phone, if the reporter wants an answer.
    pub contact: String,
    pub program: String,
    pub engine: String,
    pub system: String,
    /// The settings in short (embosser, paper, layout).
    pub settings: String,
    /// Recent errors.
    pub errors: Vec<String>,
    pub date: String,
}

impl Default for Report {
    fn default() -> Self {
        Report { version: 1, kind: "translation".into(), rules: String::new(), text: String::new(), got: Braille::default(), want: Braille::default(),
            correct: String::new(), context: String::new(), comment: String::new(), contact: String::new(),
            program: String::new(), engine: env!("CARGO_PKG_VERSION").into(), system: std::env::consts::OS.into(), settings: String::new(), errors: vec![], date: String::new() }
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind { "translation" => "แปลผิด", "back" => "แปลกลับผิด", "suggestion" => "ข้อเสนอแนะ", _ => "ปัญหาการใช้งาน" }
}

// ───────── CRC-32 and base64 (no extra crates) ─────────

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, t) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
        *t = c;
    }
    let mut r = 0xFFFF_FFFFu32;
    for &b in data { r = table[((r ^ b as u32) & 0xFF) as usize] ^ (r >> 8); }
    r ^ 0xFFFF_FFFF
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(bytes: &[u8]) -> String {
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { s.push(if k <= c.len() { B64[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }); }
    }
    s
}

pub fn unbase64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let mut buf = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return Err(format!("อักขระ {:?} ไม่ใช่ base64", c as char)),
        };
        buf = buf << 6 | v as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((buf >> bits) as u8); }
    }
    Ok(out)
}

impl Report {
    /// A one-line subject: "[แปลผิด] นามสกุล (sets/th-g2-ueb-g2)"
    pub fn subject(&self) -> String {
        let what = if !self.text.is_empty() { self.text.chars().take(40).collect::<String>() } else { self.comment.lines().next().unwrap_or("").chars().take(50).collect() };
        if self.rules.is_empty() { format!("[{}] {what}", kind_label(&self.kind)) } else { format!("[{}] {what} ({})", kind_label(&self.kind), self.rules) }
    }

    /// The report as text: readable lines, then the data block.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        let mut line = |k: &str, v: &str| { if !v.trim().is_empty() { s.push_str(&format!("{k}: {v}\n")); } };
        line("ประเภท", kind_label(&self.kind));
        line("ชุดกฎ", &self.rules);
        line("ข้อความ", &self.text);
        line("ข้อความรอบข้าง", &self.context);
        if !self.got.cells.is_empty() { line("โปรแกรมแปลเป็น", &format!("{}  (จุด {})", self.got.cells, self.got.dots)); }
        if !self.want.cells.is_empty() { line("ที่ถูกต้อง", &format!("{}  (จุด {})", self.want.cells, self.want.dots)); }
        line("คำที่ถูกต้อง (ตัวพิมพ์)", &self.correct);
        line("รายละเอียด", &self.comment);
        line("ติดต่อกลับ", &self.contact);
        line("โปรแกรม", &format!("{} · เครื่องแปล {} · {}", self.program, self.engine, self.system));
        line("การตั้งค่า", &self.settings);
        if !self.errors.is_empty() { s.push_str("ข้อผิดพลาดล่าสุด:\n"); for e in &self.errors { s.push_str(&format!("  {e}\n")); } }
        s.push('\n');
        s.push_str("ข้อมูลสำหรับผู้แก้ไข (อย่าแก้ส่วนนี้):\n");
        s.push_str(&self.block());
        s
    }

    /// The data block: base64 JSON in lines of 76, then the CRC-32.
    pub fn block(&self) -> String {
        let json = serde_json::to_string(self).unwrap();
        let b = base64(json.as_bytes());
        let mut s = format!("{BEGIN}\n");
        for chunk in b.as_bytes().chunks(76) { s.push_str(std::str::from_utf8(chunk).unwrap()); s.push('\n'); }
        s.push_str(&format!("CRC32: {:08X}\n{END}\n", crc32(json.as_bytes())));
        s
    }

    /// The report as a GitHub issue: the text in a code block, so GitHub keeps every character.
    pub fn issue_url(&self, max: usize) -> String {
        let body = format!("```\n{}```\n", self.to_text());
        let body = if body.len() > max { format!("```\n{}```\n(รายงานยาวเกินที่ลิงก์รับได้ — วางฉบับเต็มจากคลิปบอร์ด)\n", self.block()) } else { body };
        format!("https://github.com/{REPOSITORY}/issues/new?title={}&body={}&labels=report", url_encode(&self.subject()), url_encode(&body))
    }

    /// The report as an e-mail (mailto: for a mail program, a Gmail page for the browser); long reports
    /// carry only their data block (the full text goes on the clipboard).
    pub fn mail_urls(&self, max: usize) -> (String, String) {
        let full = self.to_text();
        let body = if full.len() > max { format!("รายงานฉบับเต็มอยู่ในคลิปบอร์ด กด Ctrl+V วางต่อจากบรรทัดนี้\n\n{}", self.block()) } else { full };
        let (s, b) = (url_encode(&self.subject()), url_encode(&body));
        (format!("mailto:{EMAIL}?subject={s}&body={b}"), format!("https://mail.google.com/mail/?view=cm&fs=1&to={EMAIL}&su={s}&body={b}"))
    }
}

pub fn url_encode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

/// Every report in a text (a mail, an issue, a saved file): each decoded and checked, or why it cannot be.
/// Lines may be quoted ("> "), wrapped or indented; the base64 and the CRC are what count.
pub fn parse(text: &str) -> Vec<Result<Report, String>> {
    let mut out = vec![];
    let lines: Vec<String> = text.lines().map(|l| l.trim_start_matches(|c: char| c == '>' || c.is_whitespace()).trim_end().to_string()).collect();
    let mut i = 0;
    while i < lines.len() {
        if !lines[i].contains(BEGIN) { i += 1; continue; }
        let mut b64 = String::new();
        let mut crc: Option<u32> = None;
        let mut j = i + 1;
        while j < lines.len() && !lines[j].contains(END) {
            let l = &lines[j];
            if let Some(h) = l.strip_prefix("CRC32:") { crc = u32::from_str_radix(h.trim(), 16).ok(); } else { b64.push_str(l.trim()); }
            j += 1;
        }
        i = j + 1;
        if j >= lines.len() { out.push(Err("รายงานไม่มีบรรทัดปิด (ถูกตัด)".into())); break; }
        let r = unbase64(&b64).and_then(|bytes| {
            let c = crc32(&bytes);
            match crc { Some(x) if x == c => {}, Some(x) => return Err(format!("ข้อมูลเสียระหว่างส่ง (CRC {x:08X} ≠ {c:08X})")), None => return Err("ไม่มี CRC32".into()) }
            serde_json::from_slice::<Report>(&bytes).map_err(|e| format!("อ่าน JSON ไม่ได้: {e}"))
        });
        out.push(r);
    }
    out
}

/// Braille from dot numbers typed by a person: cells separated by "-", "/" or spaces ("1245-3 0 16");
/// "0" is a blank cell. Unicode braille passes through.
pub fn dots_to_cells(s: &str) -> Result<String, String> {
    let mut out = String::new();
    for part in s.split(|c: char| c == '-' || c == '/' || c.is_whitespace()).filter(|p| !p.is_empty()) {
        if part.chars().all(|c| ('\u{2800}'..='\u{28ff}').contains(&c)) { out.push_str(part); continue; }
        if part == "0" { out.push('\u{2800}'); continue; }
        let mut bits = 0u32;
        for c in part.chars() {
            match c.to_digit(10) { Some(d @ 1..=8) => bits |= 1 << (d - 1), _ => return Err(crate::trf!("\"{part}\" ไม่ใช่เลขจุด (1–8)", "\"{part}\" is not dot numbers (1–8)")) }
        }
        out.push(char::from_u32(0x2800 + bits).unwrap());
    }
    Ok(out)
}

/// A report checked against the rules as they are now: the braille they give, and whether that is what
/// the reporter wanted.
pub fn check(r: &Report, set: &crate::RuleSet) -> (Braille, bool) {
    let now = Braille::from_cells(&set.translate(&r.text).cells);
    let ok = !r.want.cells.is_empty() && now.cells == r.want.cells;
    (now, ok)
}

/// A report kept as a test case: one JSON line of golden/reports.jsonl.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Case { pub rules: String, pub text: String, pub want: String, pub dots: String, pub note: String }

impl Case {
    pub fn from_report(r: &Report) -> Case {
        Case { rules: r.rules.clone(), text: r.text.clone(), want: r.want.cells.clone(), dots: crate::cells::dots_of(&r.want.cells), note: format!("{} {}", r.date, r.comment.lines().next().unwrap_or("")).trim().to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Report {
        Report { rules: "sets/th-g2-ueb-g2".into(), text: "นามสกุล".into(), got: Braille::from_cells("⠝⠡⠍"), want: Braille::from_cells(&dots_to_cells("1345-16 134").unwrap()),
            comment: "ย่อผิด\nบรรทัดสอง".into(), program: "Thai Braille Studio 1.0".into(), date: "2026-12-15".into(), ..Default::default() }
    }
    #[test]
    fn survives_mail_programs() {
        let r = sample();
        let text = r.to_text();
        assert!(text.contains("(จุด 1345-16-134)") || text.contains("จุด 1345-16-0-134"));
        assert_eq!(parse(&text), vec![Ok(r.clone())]);
        // quoted in a reply, lines indented, CR LF, inside an issue's code block
        let quoted: String = text.lines().map(|l| format!(">  {l}\r\n")).collect();
        assert_eq!(parse(&quoted), vec![Ok(r.clone())]);
        assert_eq!(parse(&format!("hello\n```\n{text}```\nbye"))[0].as_ref().unwrap(), &r);
        // a changed character is caught
        let block = r.block();
        let damaged = block.replacen("A", "B", 1);
        assert!(damaged == block || parse(&damaged)[0].is_err());
        // cut in the middle
        assert!(parse(&text[..text.len() / 2 + text.len() / 4]).iter().all(|x| x.is_err()));
    }
    #[test]
    fn dots_typed_by_people() {
        assert_eq!(dots_to_cells("1245-3 0 16").unwrap(), "\u{281b}\u{2804}\u{2800}\u{2821}");
        assert_eq!(dots_to_cells("⠁⠃").unwrap(), "⠁⠃");
        assert!(dots_to_cells("19").is_err());
    }
    #[test]
    fn links() {
        let r = sample();
        let issue = r.issue_url(6000);
        assert!(issue.starts_with("https://github.com/9Peera/ThaiBrailleStudio/issues/new?title=%5B"));
        assert!(issue.contains("BEGIN%20TBS%20REPORT"));
        let (mail, gmail) = r.mail_urls(1500);
        assert!(mail.starts_with("mailto:9peera@gmail.com?subject=") && gmail.contains("to=9peera@gmail.com"));
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(unbase64(&base64("ภาษาไทย ⠁".as_bytes())).unwrap(), "ภาษาไทย ⠁".as_bytes());
    }
}
