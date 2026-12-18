//! Documents read with their structure: Word, HTML, EPUB (with headings only in CSS, and EPUB 3 with notes and
//! page breaks), DAISY 2.02 and DAISY 3, from a zip and from a folder.
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/import").join(name) }

fn import(name: &str) -> String {
    let p = fixture(name);
    let blocks = tbs::import::read(name, &std::fs::read(&p).unwrap(), p.parent()).unwrap();
    tbs::structured::build(&blocks).text
}

#[test]
fn word() {
    let t = import("rich.docx");
    for want in ["[[รูปแบบ หัวเรื่อง1]]บทที่ 1 สัตว์เลี้ยง", "[[รูปแบบ ย่อหน้า]]แมวเป็นสัตว์เลี้ยงที่นิยม[[เชิงอรรถ ข้อมูลจากสำนักงานสถิติ]]",
        "[[รูปแบบ รายการ1]]1. ข้อหนึ่ง", "[[รูปแบบ รายการ1]]2. ข้อสอง", "[[รูปแบบ รายการ1]]• จุด", "[[รูปแบบ ชิดซ้าย]]คำพูดของครู",
        "| ชื่อ | อายุ |", "| เหมียว | 3 |", "[[รูปแบบ ชิดซ้าย]]ภาพ: แมวสีส้มนอนบนโซฟา", "[[รูปแบบ หัวเรื่อง2]]ย่อย"] {
        assert!(t.lines().any(|l| l == want), "{want} not in:\n{t}");
    }
    assert_eq!(import("sample.docx").lines().next(), Some("[[รูปแบบ หัวเรื่อง1]]อักษรเบรลล์ไทย"));
}

#[test]
fn html_and_epub() {
    let h = import("sample.html");
    assert!(h.contains("[[รูปแบบ หัวเรื่อง2]]ประวัติ"), "{h}");
    // LibreOffice EPUB: headings only by font size
    let e = import("sample.epub");
    assert!(e.starts_with("[[รูปแบบ หัวเรื่อง1]]อักษรเบรลล์ไทย") && e.contains("[[รูปแบบ หัวเรื่อง2]]ประวัติ"), "{e}");
    let e3 = import("book3.epub");
    assert!(e3.contains("ข้อความแรก[[เชิงอรรถ เชิงอรรถในหนังสือ]] ต่อด้วยเรื่อง[[หน้า 2]]หน้าถัดไป"), "{e3}");
    assert!(e3.contains("ภาพ: ภาพประกอบ") && !e3.contains("บทนำ\n[[รูปแบบ รายการ"), "the table of contents is left out: {e3}");
}

#[test]
fn daisy() {
    let d2 = import("daisy202.zip");
    assert!(d2.contains("[[รูปแบบ หัวเรื่อง2]]ตอนที่ 1") && d2.contains("[[หน้า 1]]") && d2.contains("เนื้อหาตอนแรก"), "{d2}");
    let d3 = import("daisy3.zip");
    assert!(d3.contains("[[รูปแบบ รายการ1]]2. อากาศ") && d3.contains("| 1 | 2 ซม. |") && d3.contains("[[หน้า 7]]"), "{d3}");
    // a DAISY 2.02 book in a folder, opened by its ncc.html
    let dir = std::env::temp_dir().join(format!("tbs-daisy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in tbs::xml::unzip(&std::fs::read(fixture("daisy202.zip")).unwrap()).unwrap() {
        std::fs::write(dir.join(name.rsplit('/').next().unwrap()), bytes).unwrap();
    }
    let ncc = dir.join("ncc.html");
    let blocks = tbs::import::read("ncc.html", &std::fs::read(&ncc).unwrap(), Some(&dir)).unwrap();
    assert_eq!(tbs::structured::build(&blocks).text, d2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn word_to_braille_pages() {
    let p = fixture("rich.docx");
    let mut set = tbs::RuleSet::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules"), "th/g1").unwrap();
    let opts = tbs::document::Options { width: 28, lines: 25, base: p.parent().map(|x| x.to_path_buf()), ..Default::default() };
    let laid = tbs::document::layout(&mut set, "rich.docx", &std::fs::read(&p).unwrap(), &opts).unwrap();
    // no guesses: the structure came from the document
    assert!(laid.review.iter().all(|r| !r.what.contains("เดา")), "{:?}", laid.review);
    assert!(laid.pages.iter().flatten().any(|l| l.contains('\u{2824}')) || laid.pages.len() >= 1);
    assert_eq!(laid.paragraphs.iter().filter(|p| p.format == "หัวเรื่อง1").count(), 1, "{:?}", laid.paragraphs);
    assert_eq!(laid.paragraphs.iter().filter(|p| p.format == "รายการ1").count(), 3, "{:?}", laid.paragraphs);
}

#[test]
fn pdf_text_and_scans() {
    let read = |name: &str| std::fs::read(fixture(name)).unwrap();
    // the text layer: Thai through ToUnicode, headings by size
    let (b, w) = tbs::import::pdf_with(&read("sample.pdf"), None, false).unwrap();
    let t = tbs::structured::build(&b).text;
    assert!(t.starts_with("[[รูปแบบ หัวเรื่อง1]]อักษรเบรลล์ไทย\n[[รูปแบบ ย่อหน้า]]อักษรเบรลล์เป็นระบบการเขียนสำหรับผู้พิการทางการเห็น ประดิษฐ์โดยหลุยส์ เบรลล์ ชาวฝรั่งเศส"), "{t}");
    assert!(t.contains("[[รูปแบบ หัวเรื่อง2]]ประวัติ") && t.contains("พ.ศ. 2482 และใช้กันอย่างแพร่หลาย"), "{t}");
    assert!(w.is_empty(), "{w:?}");
    // scans: the page picture as stored, sent to OCR; without OCR, an error that asks for it
    for (file, mime) in [("scan-jpeg.pdf", "image/jpeg"), ("scan-flate.pdf", "image/png"), ("scan-g4.pdf", "image/tiff")] {
        let e = tbs::pdf::extract(&read(file)).unwrap();
        let img = e.pages[0].image.as_ref().unwrap_or_else(|| panic!("{file}: {:?}", e.pages[0].problem));
        assert_eq!(img.mime, mime, "{file}");
        assert!(img.width > 1000 && img.height > 1000, "{file}");
        assert!(tbs::import::pdf_with(&read(file), None, false).unwrap_err().contains("OCR"));
        let seen = std::cell::RefCell::new(String::new());
        let fake = |_: &[u8], m: &str| { *seen.borrow_mut() = m.to_string(); Ok("# หน้าสแกน\nข้อความจาก OCR".to_string()) };
        let (b, w) = tbs::import::pdf_with(&read(file), Some(&fake), false).unwrap();
        assert_eq!(*seen.borrow(), mime);
        assert_eq!(tbs::structured::build(&b).text, "[[รูปแบบ หัวเรื่อง1]]หน้าสแกน\n[[รูปแบบ ย่อหน้า]]ข้อความจาก OCR\n");
        assert!(w.iter().any(|x| x.contains("OCR")), "{w:?}");
    }
    // forced OCR: a page of text with no picture keeps its text
    let fake = |_: &[u8], _: &str| Ok("ไม่ควรเห็น".to_string());
    let (b, _) = tbs::import::pdf_with(&read("sample.pdf"), Some(&fake), true).unwrap();
    assert!(tbs::structured::build(&b).text.contains("อักษรเบรลล์ไทย"));
}
