//! A small XML reader (MusicXML, Word, EPUB, DAISY) and zip reader, with no dependencies beyond flate2.

#[derive(Debug, Default, Clone)]
pub struct X { pub name: String, pub attrs: Vec<(String, String)>, pub kids: Vec<X>, pub text: String }

impl X {
    pub fn child(&self, n: &str) -> Option<&X> { self.kids.iter().find(|k| k.name == n) }
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a X> + 'a { self.kids.iter().filter(move |k| k.name == n) }
    pub fn attr(&self, n: &str) -> Option<&str> { self.attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str()) }
    pub fn text_of(&self, n: &str) -> Option<String> { self.child(n).map(|c| c.text.trim().to_string()) }
    pub fn find(&self, path: &[&str]) -> Option<&X> {
        let mut x = self;
        for p in path { x = x.child(p)?; }
        Some(x)
    }
}

/// Character references and the entities of XML and the common ones of HTML.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.to_string() }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..].find(|c: char| c == ';' || c == '&' || c.is_whitespace()).map(|k| k + 1);
        let decoded = end.filter(|&k| rest.as_bytes().get(k) == Some(&b';')).and_then(|k| {
            let name = &rest[1..k];
            let c = if let Some(h) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) { u32::from_str_radix(h, 16).ok().and_then(char::from_u32) }
                else if let Some(d) = name.strip_prefix('#') { d.parse().ok().and_then(char::from_u32) }
                else { match name { "lt" => Some('<'), "gt" => Some('>'), "amp" => Some('&'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some('\u{a0}'),
                    "ndash" => Some('–'), "mdash" => Some('—'), "hellip" => Some('…'), "lsquo" => Some('‘'), "rsquo" => Some('’'), "ldquo" => Some('“'), "rdquo" => Some('”'),
                    "bull" => Some('•'), "middot" => Some('·'), "copy" => Some('©'), "reg" => Some('®'), "deg" => Some('°'), "times" => Some('×'), "divide" => Some('÷'),
                    "shy" => Some('\u{ad}'), "zwnj" => Some('\u{200c}'), "zwj" => Some('\u{200d}'), "laquo" => Some('«'), "raquo" => Some('»'), _ => None } };
            c.map(|c| (c, k + 1))
        });
        match decoded { Some((c, k)) => { out.push(c); rest = &rest[k..]; } None => { out.push('&'); rest = &rest[1..]; } }
    }
    out.push_str(rest);
    out
}

pub fn parse_xml(src: &str) -> X {
    let b = src.as_bytes();
    let mut stack: Vec<X> = vec![X { name: "#root".into(), ..Default::default() }];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'<' {
            if src[i..].starts_with("<!--") { i = src[i..].find("-->").map(|p| i + p + 3).unwrap_or(b.len()); continue; }
            if src[i..].starts_with("<![CDATA[") {
                let e = src[i..].find("]]>").map(|p| i + p).unwrap_or(b.len());
                stack.last_mut().unwrap().text.push_str(&src[i + 9..e]);
                i = e + 3; continue;
            }
            if src[i..].starts_with("<?") || src[i..].starts_with("<!") { i = src[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len()); continue; }
            let e = src[i..].find('>').map(|p| i + p).unwrap_or(b.len());
            let tag = &src[i + 1..e];
            i = e + 1;
            if let Some(name) = tag.strip_prefix('/') {
                let name = name.trim();
                if stack.len() > 1 && stack.last().map_or(false, |x| x.name == name) {
                    let x = stack.pop().unwrap();
                    stack.last_mut().unwrap().kids.push(x);
                }
                continue;
            }
            let selfclose = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let mut parts = tag.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or("").to_string();
            let mut attrs = vec![];
            if let Some(rest) = parts.next() {
                let r: Vec<char> = rest.chars().collect();
                let mut k = 0;
                while k < r.len() {
                    while k < r.len() && r[k].is_whitespace() { k += 1; }
                    let s = k;
                    while k < r.len() && r[k] != '=' && !r[k].is_whitespace() { k += 1; }
                    let key: String = r[s..k].iter().collect();
                    while k < r.len() && (r[k] == '=' || r[k].is_whitespace()) { k += 1; }
                    if k < r.len() && (r[k] == '"' || r[k] == '\'') {
                        let q = r[k];
                        k += 1;
                        let s2 = k;
                        while k < r.len() && r[k] != q { k += 1; }
                        attrs.push((key, unescape(&r[s2..k].iter().collect::<String>())));
                        k += 1;
                    } else if !key.is_empty() { attrs.push((key, String::new())); }
                }
            }
            let x = X { name, attrs, ..Default::default() };
            if selfclose { stack.last_mut().unwrap().kids.push(x); } else { stack.push(x); }
        } else {
            let e = src[i..].find('<').map(|p| i + p).unwrap_or(b.len());
            stack.last_mut().unwrap().text.push_str(&unescape(&src[i..e]));
            i = e;
        }
    }
    while stack.len() > 1 { let x = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(x); }
    stack.pop().unwrap()
}


/// The files of a zip archive (stored or deflated).
pub fn unzip(z: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    use std::io::Read;
    let u16_at = |o: usize| -> Option<usize> { z.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize) };
    let u32_at = |o: usize| -> Option<usize> { z.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) };
    let bad = || "ไฟล์ zip เสีย".to_string();
    let eocd = (0..z.len().saturating_sub(21)).rev().find(|&i| z[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let count = u16_at(eocd + 10).ok_or_else(bad)?;
    let mut at = u32_at(eocd + 16).ok_or_else(bad)?;
    let mut out = vec![];
    for _ in 0..count {
        if !z.get(at..).map_or(false, |r| r.starts_with(b"PK\x01\x02")) { return Err(bad()); }
        let method = u16_at(at + 10).ok_or_else(bad)?;
        let csize = u32_at(at + 20).ok_or_else(bad)?;
        let (nlen, xlen, clen) = (u16_at(at + 28).ok_or_else(bad)?, u16_at(at + 30).ok_or_else(bad)?, u16_at(at + 32).ok_or_else(bad)?);
        let local = u32_at(at + 42).ok_or_else(bad)?;
        let name = String::from_utf8_lossy(z.get(at + 46..at + 46 + nlen).ok_or_else(bad)?).into_owned();
        at += 46 + nlen + xlen + clen;
        let data_at = local + 30 + u16_at(local + 26).ok_or_else(bad)? + u16_at(local + 28).ok_or_else(bad)?;
        let data = z.get(data_at..data_at + csize).ok_or_else(bad)?;
        let bytes = match method {
            0 => data.to_vec(),
            8 => { let mut v = vec![]; flate2::read::DeflateDecoder::new(data).read_to_end(&mut v).map_err(|_| bad())?; v }
            _ => continue,
        };
        out.push((name, bytes));
    }
    Ok(out)
}

