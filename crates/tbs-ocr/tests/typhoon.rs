//! The Typhoon OCR client against a local server: an OpenAI-compatible request with the v1.5 prompt and the
//! picture, and the Markdown answer cleaned into paragraphs.
use std::io::{BufRead, BufReader, Read, Write};

#[test]
fn typhoon_request_and_answer() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let (mut len, mut auth, mut line) = (0usize, String::new(), String::new());
        r.read_line(&mut line).unwrap();
        let first = line.clone();
        loop {
            line.clear();
            r.read_line(&mut line).unwrap();
            if line.trim().is_empty() { break }
            let l = line.to_ascii_lowercase();
            if let Some(v) = l.strip_prefix("content-length:") { len = v.trim().parse().unwrap(); }
            if l.starts_with("authorization:") { auth = line.trim().to_string(); }
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        let answer = r##"{"choices":[{"message":{"content":"# บทที่ 1\n\nข้อความ **หนา**\n<page_number>3</page_number>"}}]}"##;
        write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()).unwrap();
        (first, auth, String::from_utf8(body).unwrap())
    });
    std::env::set_var("TYPHOON_OCR_API_KEY", "test-key");
    let cfg = tbs_ocr::Config { kind: "typhoon".into(), url, model: "typhoon-ocr-test".into(), ..Default::default() };
    let e = tbs_ocr::engine(&cfg).unwrap().unwrap();
    let text = e.recognize(&[0x89, b'P', b'N', b'G'], "image/png").unwrap();
    assert_eq!(text, "# บทที่ 1\nข้อความ หนา");
    let (first, auth, body) = server.join().unwrap();
    assert!(first.starts_with("POST /v1/chat/completions"), "{first}");
    assert_eq!(auth, "Authorization: Bearer test-key");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["model"], "typhoon-ocr-test");
    let content = &v["messages"][0]["content"];
    assert!(content[0]["text"].as_str().unwrap().contains("Thai"));
    assert_eq!(content[1]["image_url"]["url"], "data:image/png;base64,iVBORw==");
}
