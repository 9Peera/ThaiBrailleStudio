//! Text from PDF files, without OCR: a small PDF reader (objects found by scanning, so broken cross-reference
//! tables do not matter; object streams; the common filters), fonts (ToUnicode, CID fonts, Differences,
//! TIS-620 for old Thai software), the content streams (with ActualText, which Thai PDFs use for clusters) and
//! a layout that turns positioned text into paragraphs and headings (by size). Thai text then goes through
//! tbs::repair (floating marks, spaces from the layout). Pages with no usable text are listed for OCR.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type Dict = HashMap<String, Obj>;

#[derive(Clone, Debug, Default)]
pub enum Obj {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Name(String),
    Str(Vec<u8>),
    Arr(Rc<Vec<Obj>>),
    Dict(Rc<Dict>),
    Stream(Rc<Stream>),
    Ref(u32),
    Op(String),
}

#[derive(Debug, Default)]
pub struct Stream { pub dict: Dict, pub raw: Vec<u8> }

impl Obj {
    pub fn num(&self) -> Option<f64> { if let Obj::Num(n) = self { Some(*n) } else { None } }
    pub fn name(&self) -> Option<&str> { if let Obj::Name(n) = self { Some(n) } else { None } }
    pub fn dict(&self) -> Option<&Dict> { match self { Obj::Dict(d) => Some(d), Obj::Stream(s) => Some(&s.dict), _ => None } }
    pub fn arr(&self) -> Option<&[Obj]> { if let Obj::Arr(a) = self { Some(a) } else { None } }
    pub fn bytes(&self) -> Option<&[u8]> { if let Obj::Str(s) = self { Some(s) } else { None } }
}

fn white(c: u8) -> bool { matches!(c, 0 | 9 | 10 | 12 | 13 | 32) }
fn delim(c: u8) -> bool { matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%') }
fn hexv(c: u8) -> Option<u8> { (c as char).to_digit(16).map(|v| v as u8) }

// ───────────────────────────── lexer ─────────────────────────────

pub struct Lexer<'a> { b: &'a [u8], pub pos: usize }

impl<'a> Lexer<'a> {
    pub fn new(b: &'a [u8], pos: usize) -> Self { Lexer { b, pos } }
    pub fn end(&self) -> bool { self.pos >= self.b.len() }

    fn skip(&mut self) {
        while self.pos < self.b.len() {
            let c = self.b[self.pos];
            if white(c) { self.pos += 1; continue }
            if c == b'%' { while self.pos < self.b.len() && self.b[self.pos] != 10 && self.b[self.pos] != 13 { self.pos += 1; } continue }
            break;
        }
    }

    /// The next token; operators (and in content streams, all bare words) come back as Op. None at the end.
    pub fn next(&mut self, content: bool) -> Option<Obj> {
        self.skip();
        let b = self.b;
        if self.pos >= b.len() { return None }
        let c = b[self.pos];
        match c {
            b'/' => return Some(self.name()),
            b'(' => return Some(self.literal()),
            b'[' => {
                self.pos += 1;
                let mut a = vec![];
                loop {
                    self.skip();
                    if self.pos >= b.len() { break }
                    if b[self.pos] == b']' { self.pos += 1; break }
                    match self.value(content) { Some(v) => a.push(v), None => break }
                }
                return Some(Obj::Arr(Rc::new(a)));
            }
            b'<' if b.get(self.pos + 1) == Some(&b'<') => {
                self.pos += 2;
                let mut d = Dict::new();
                loop {
                    self.skip();
                    if self.pos >= b.len() { break }
                    if b[self.pos] == b'>' && b.get(self.pos + 1) == Some(&b'>') { self.pos += 2; break }
                    match self.next(content) {
                        Some(Obj::Name(k)) => { let v = self.value(content).unwrap_or_default(); d.insert(k, v); }
                        None => break,
                        _ => {}
                    }
                }
                return Some(Obj::Dict(Rc::new(d)));
            }
            b'<' => return Some(self.hex()),
            b']' | b'>' | b'{' | b'}' | b')' => { self.pos += 1; return Some(Obj::Op((c as char).to_string())) }
            _ => {}
        }
        if c == b'+' || c == b'-' || c == b'.' || c.is_ascii_digit() { return Some(self.number()) }
        let s = self.pos;
        while self.pos < b.len() && !white(b[self.pos]) && !delim(b[self.pos]) { self.pos += 1; }
        if self.pos == s { self.pos += 1; return Some(Obj::Op((c as char).to_string())) }
        let w = String::from_utf8_lossy(&b[s..self.pos]).into_owned();
        Some(match w.as_str() { "true" => Obj::Bool(true), "false" => Obj::Bool(false), "null" => Obj::Null, _ => Obj::Op(w) })
    }

    /// A value, with "n g R" folded into a reference (not in content streams).
    pub fn value(&mut self, content: bool) -> Option<Obj> {
        let v = self.next(content)?;
        if !content {
            if let Obj::Num(n) = v {
                if n >= 0.0 && n.fract() == 0.0 {
                    let save = self.pos;
                    if let Some(Obj::Num(g)) = self.next(false) {
                        if g.fract() == 0.0 {
                            if let Some(Obj::Op(r)) = self.next(false) { if r == "R" { return Some(Obj::Ref(n as u32)) } }
                        }
                    }
                    self.pos = save;
                }
            }
        }
        Some(v)
    }

    fn name(&mut self) -> Obj {
        self.pos += 1;
        let b = self.b;
        let mut o = vec![];
        while self.pos < b.len() && !white(b[self.pos]) && !delim(b[self.pos]) {
            if b[self.pos] == b'#' && self.pos + 2 < b.len() {
                if let (Some(h), Some(l)) = (hexv(b[self.pos + 1]), hexv(b[self.pos + 2])) { o.push(h * 16 + l); self.pos += 3; continue }
            }
            o.push(b[self.pos]);
            self.pos += 1;
        }
        Obj::Name(String::from_utf8_lossy(&o).into_owned())
    }

    fn number(&mut self) -> Obj {
        let b = self.b;
        let s = self.pos;
        self.pos += 1;
        while self.pos < b.len() && (b[self.pos] == b'.' || b[self.pos].is_ascii_digit() || b[self.pos] == b'-') { self.pos += 1; }
        let mut t = String::from_utf8_lossy(&b[s..self.pos]).into_owned();
        if let Some(k) = t[1..].find('-') { t.truncate(k + 1); } // "1--2" in broken files
        Obj::Num(t.parse().unwrap_or(0.0))
    }

    fn literal(&mut self) -> Obj {
        self.pos += 1;
        let b = self.b;
        let mut o = vec![];
        let mut depth = 1;
        while self.pos < b.len() {
            let c = b[self.pos];
            self.pos += 1;
            if c == b'\\' && self.pos < b.len() {
                let e = b[self.pos];
                self.pos += 1;
                match e {
                    b'n' => o.push(10), b'r' => o.push(13), b't' => o.push(9), b'b' => o.push(8), b'f' => o.push(12),
                    13 => { if b.get(self.pos) == Some(&10) { self.pos += 1; } }
                    10 => {}
                    b'0'..=b'7' => {
                        let mut v = (e - b'0') as u32;
                        for _ in 0..2 { match b.get(self.pos) { Some(&d @ b'0'..=b'7') => { v = v * 8 + (d - b'0') as u32; self.pos += 1; } _ => break } }
                        o.push(v as u8);
                    }
                    e => o.push(e),
                }
                continue;
            }
            if c == b'(' { depth += 1; } else if c == b')' { depth -= 1; if depth == 0 { break } }
            o.push(c);
        }
        Obj::Str(o)
    }

    fn hex(&mut self) -> Obj {
        self.pos += 1;
        let b = self.b;
        let mut o = vec![];
        let mut hi: Option<u8> = None;
        while self.pos < b.len() && b[self.pos] != b'>' {
            if let Some(v) = hexv(b[self.pos]) { match hi { None => hi = Some(v), Some(h) => { o.push(h * 16 + v); hi = None; } } }
            self.pos += 1;
        }
        self.pos += 1;
        if let Some(h) = hi { o.push(h * 16); }
        Obj::Str(o)
    }

    /// Inline image data after ID: up to the EI that ends it.
    fn skip_inline_image(&mut self) {
        let b = self.b;
        self.pos += 1;
        while self.pos + 2 < b.len() {
            if b[self.pos] == b'E' && b[self.pos + 1] == b'I' && white(b[self.pos - 1]) && (white(b[self.pos + 2]) || delim(b[self.pos + 2])) { self.pos += 2; return }
            self.pos += 1;
        }
        self.pos = b.len();
    }
}

// ───────────────────────────── filters ─────────────────────────────

const IMAGE_CODECS: &[&str] = &["DCTDecode", "DCT", "JPXDecode", "CCITTFaxDecode", "CCF", "JBIG2Decode"];

fn inflate(data: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = vec![];
    if flate2::read::ZlibDecoder::new(data).read_to_end(&mut out).is_ok() || !out.is_empty() { return out }
    out.clear();
    let _ = flate2::read::DeflateDecoder::new(data.get(2..).unwrap_or(&[])).read_to_end(&mut out);
    out
}

fn int(d: Option<&Dict>, k: &str, def: i64) -> i64 { d.and_then(|d| d.get(k)).and_then(|v| v.num()).map(|v| v as i64).unwrap_or(def) }

fn predict(data: Vec<u8>, parms: Option<&Dict>) -> Vec<u8> {
    let pred = int(parms, "Predictor", 1);
    if pred < 2 { return data }
    let (colors, bpc, cols) = (int(parms, "Colors", 1) as usize, int(parms, "BitsPerComponent", 8) as usize, int(parms, "Columns", 1) as usize);
    let bpp = ((colors * bpc + 7) / 8).max(1);
    let row = (colors * bpc * cols + 7) / 8;
    if row == 0 { return data }
    let mut out = Vec::with_capacity(data.len());
    if pred == 2 {
        for chunk in data.chunks(row) {
            let mut line = chunk.to_vec();
            if bpc == 8 { for i in bpp..line.len() { line[i] = line[i].wrapping_add(line[i - bpp]); } }
            out.extend(line);
        }
        return out;
    }
    let mut prev = vec![0u8; row];
    let mut pos = 0;
    while pos < data.len() {
        let t = data[pos];
        pos += 1;
        let mut cur = vec![0u8; row];
        let n = row.min(data.len() - pos);
        cur[..n].copy_from_slice(&data[pos..pos + n]);
        pos += row;
        for i in 0..row {
            let a = if i >= bpp { cur[i - bpp] as i32 } else { 0 };
            let b = prev[i] as i32;
            let c = if i >= bpp { prev[i - bpp] as i32 } else { 0 };
            let add = match t { 1 => a, 2 => b, 3 => (a + b) >> 1, 4 => { let p = a + b - c; let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } } _ => 0 };
            cur[i] = (cur[i] as i32 + add) as u8;
        }
        out.extend_from_slice(&cur);
        prev = cur;
    }
    out
}

fn ascii_hex(d: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    let mut hi = None;
    for &c in d { if c == b'>' { break } if let Some(v) = hexv(c) { match hi { None => hi = Some(v), Some(h) => { o.push(h * 16 + v); hi = None; } } } }
    if let Some(h) = hi { o.push(h * 16); }
    o
}

fn ascii85(d: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    let (mut acc, mut n) = (0u32, 0);
    let start = if d.starts_with(b"<~") { 2 } else { 0 };
    for &c in &d[start..] {
        if c == b'~' { break }
        if white(c) { continue }
        if c == b'z' && n == 0 { o.extend([0, 0, 0, 0]); continue }
        if !(b'!'..=b'u').contains(&c) { continue }
        acc = acc.wrapping_mul(85).wrapping_add((c - b'!') as u32);
        n += 1;
        if n == 5 { o.extend(acc.to_be_bytes()); acc = 0; n = 0; }
    }
    if n > 0 {
        for _ in n..5 { acc = acc.wrapping_mul(85).wrapping_add(84); }
        o.extend(&acc.to_be_bytes()[..n - 1]);
    }
    o
}

fn run_length(d: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    let mut i = 0;
    while i < d.len() {
        let len = d[i] as usize;
        i += 1;
        if len == 128 { break }
        if len < 128 { let e = (i + len + 1).min(d.len()); o.extend_from_slice(&d[i..e]); i = e; }
        else if i < d.len() { o.extend(std::iter::repeat(d[i]).take(257 - len)); i += 1; }
    }
    o
}

fn lzw(d: &[u8], parms: Option<&Dict>) -> Vec<u8> {
    let early = int(parms, "EarlyChange", 1) as usize;
    let mut o = vec![];
    let reset = || { let mut t: Vec<Vec<u8>> = (0..256).map(|k| vec![k as u8]).collect(); t.push(vec![]); t.push(vec![]); t };
    let mut dict = reset();
    let (mut bits, mut buf, mut nbits) = (9usize, 0u64, 0usize);
    let mut prev: Option<Vec<u8>> = None;
    for &b in d {
        buf = (buf << 8) | b as u64;
        nbits += 8;
        while nbits >= bits {
            let code = ((buf >> (nbits - bits)) & ((1 << bits) - 1)) as usize;
            nbits -= bits;
            if code == 256 { dict = reset(); bits = 9; prev = None; continue }
            if code == 257 { return o }
            let entry = if code < dict.len() { dict[code].clone() } else if let Some(p) = &prev { let mut e = p.clone(); e.push(p[0]); e } else { return o };
            o.extend_from_slice(&entry);
            if let Some(p) = &prev { let mut ne = p.clone(); ne.push(entry[0]); dict.push(ne); }
            prev = Some(entry);
            if dict.len() + early >= (1 << bits) && bits < 12 { bits += 1; }
        }
    }
    o
}

/// The data of a stream, decoded up to an image codec: (data, the codec it is still in, its parameters).
pub fn decode(s: &Stream, doc: &Pdf) -> (Vec<u8>, Option<String>, Option<Dict>) {
    let f = doc.resolve(s.dict.get("Filter").or_else(|| s.dict.get("F")).cloned().unwrap_or_default());
    let p = doc.resolve(s.dict.get("DecodeParms").or_else(|| s.dict.get("DP")).cloned().unwrap_or_default());
    let (names, parms): (Vec<String>, Vec<Option<Dict>>) = match &f {
        Obj::Name(n) => (vec![n.clone()], vec![doc.resolve(p.clone()).dict().cloned()]),
        Obj::Arr(a) => a.iter().enumerate().filter_map(|(i, x)| doc.resolve(x.clone()).name().map(|n| (n.to_string(), p.arr().and_then(|pa| pa.get(i)).and_then(|q| doc.resolve(q.clone()).dict().cloned())))).unzip(),
        _ => (vec![], vec![]),
    };
    let mut data = s.raw.clone();
    for (n, pm) in names.iter().zip(parms) {
        if IMAGE_CODECS.contains(&n.as_str()) { return (data, Some(n.clone()), pm) }
        data = match n.as_str() {
            "FlateDecode" | "Fl" => predict(inflate(&data), pm.as_ref()),
            "LZWDecode" | "LZW" => predict(lzw(&data, pm.as_ref()), pm.as_ref()),
            "ASCIIHexDecode" | "AHx" => ascii_hex(&data),
            "ASCII85Decode" | "A85" => ascii85(&data),
            "RunLengthDecode" | "RL" => run_length(&data),
            _ => data,
        };
    }
    (data, None, None)
}

// ───────────────────────────── document ─────────────────────────────

pub struct Pdf {
    b: Vec<u8>,
    offsets: HashMap<u32, usize>,
    in_streams: HashMap<u32, (u32, usize)>,
    cache: RefCell<HashMap<u32, Obj>>,
    obj_streams: RefCell<HashMap<u32, Rc<(Vec<u8>, usize, Vec<usize>)>>>,
    pub trailer: Dict,
    pub encrypted: bool,
}

fn find(hay: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None }
    (start..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

impl Pdf {
    pub fn open(bytes: Vec<u8>) -> Result<Pdf, String> {
        if find(&bytes[..bytes.len().min(1024)], b"%PDF-", 0).is_none() { return Err("ไม่ใช่ไฟล์ PDF".into()) }
        let mut p = Pdf { b: bytes, offsets: HashMap::new(), in_streams: HashMap::new(), cache: RefCell::new(HashMap::new()), obj_streams: RefCell::new(HashMap::new()), trailer: Dict::new(), encrypted: false };
        p.scan();
        p.trailers();
        p.index_object_streams();
        Ok(p)
    }

    /// "n g obj" anywhere in the file; later definitions win, as incremental updates mean.
    fn scan(&mut self) {
        let b = &self.b;
        let mut i = 0;
        while let Some(k) = find(b, b"obj", i) {
            i = k + 3;
            if b.get(k + 3).map_or(false, |&c| !white(c) && !delim(c)) { continue }
            if k == 0 || !white(b[k - 1]) { continue }
            let mut j = k as isize - 1;
            while j >= 0 && white(b[j as usize]) { j -= 1; }
            let gen_end = j;
            while j >= 0 && b[j as usize].is_ascii_digit() { j -= 1; }
            if j == gen_end || j < 0 || !white(b[j as usize]) { continue }
            while j >= 0 && white(b[j as usize]) { j -= 1; }
            let num_end = j;
            while j >= 0 && b[j as usize].is_ascii_digit() { j -= 1; }
            if j == num_end { continue }
            if j >= 0 && !white(b[j as usize]) && !delim(b[j as usize]) { continue }
            let start = (j + 1) as usize;
            if let Ok(n) = std::str::from_utf8(&b[start..=num_end as usize]).unwrap_or("").parse::<u32>() { self.offsets.insert(n, start); }
        }
    }

    fn trailers(&mut self) {
        let mut i = 0;
        let mut tr = Dict::new();
        while let Some(k) = find(&self.b, b"trailer", i) {
            let mut lx = Lexer::new(&self.b, k + 7);
            if let Some(Obj::Dict(d)) = lx.next(false) { for (k, v) in d.iter() { tr.insert(k.clone(), v.clone()); } }
            i = k + 7;
        }
        let nums: Vec<u32> = self.offsets.keys().copied().collect();
        for n in nums {
            if let Obj::Stream(s) = self.load(n) {
                if s.dict.get("Type").and_then(|t| t.name()) == Some("XRef") {
                    for k in ["Root", "Info", "Encrypt", "ID"] { if let Some(v) = s.dict.get(k) { tr.insert(k.into(), v.clone()); } }
                }
            }
        }
        self.encrypted = tr.contains_key("Encrypt");
        self.trailer = tr;
    }

    fn index_object_streams(&mut self) {
        let nums: Vec<u32> = self.offsets.keys().copied().collect();
        for num in nums {
            let Obj::Stream(s) = self.load(num) else { continue };
            if s.dict.get("Type").and_then(|t| t.name()) != Some("ObjStm") { continue }
            let n = self.resolve(s.dict.get("N").cloned().unwrap_or_default()).num().unwrap_or(0.0) as usize;
            let (data, _, _) = decode(&s, self);
            let mut lx = Lexer::new(&data, 0);
            for k in 0..n {
                let Some(Obj::Num(on)) = lx.next(false) else { break };
                lx.next(false);
                let on = on as u32;
                if !self.offsets.contains_key(&on) { self.in_streams.entry(on).or_insert((num, k)); }
            }
        }
    }

    pub fn resolve(&self, mut o: Obj) -> Obj {
        for _ in 0..32 { match o { Obj::Ref(n) => o = self.load(n), _ => return o } }
        Obj::Null
    }

    pub fn get(&self, d: &Dict, k: &str) -> Obj { self.resolve(d.get(k).cloned().unwrap_or_default()) }

    fn load(&self, num: u32) -> Obj {
        if let Some(v) = self.cache.borrow().get(&num) { return v.clone() }
        self.cache.borrow_mut().insert(num, Obj::Null); // breaks reference cycles
        let v = if let Some(&off) = self.offsets.get(&num) { self.indirect(off) } else if let Some(&(s, k)) = self.in_streams.get(&num) { self.from_object_stream(s, k) } else { Obj::Null };
        self.cache.borrow_mut().insert(num, v.clone());
        v
    }

    fn from_object_stream(&self, stream: u32, index: usize) -> Obj {
        let os = self.obj_streams.borrow().get(&stream).cloned();
        let os = match os {
            Some(o) => o,
            None => {
                let Obj::Stream(s) = self.load(stream) else { return Obj::Null };
                let (data, _, _) = decode(&s, self);
                let n = self.get(&s.dict, "N").num().unwrap_or(0.0) as usize;
                let first = self.get(&s.dict, "First").num().unwrap_or(0.0) as usize;
                let mut lx = Lexer::new(&data, 0);
                let mut offs = vec![];
                for _ in 0..n { lx.next(false); offs.push(lx.next(false).and_then(|v| v.num()).unwrap_or(0.0) as usize); }
                let o = Rc::new((data, first, offs));
                self.obj_streams.borrow_mut().insert(stream, o.clone());
                o
            }
        };
        let Some(off) = os.2.get(index) else { return Obj::Null };
        Lexer::new(&os.0, os.1 + off).value(false).unwrap_or_default()
    }

    fn indirect(&self, off: usize) -> Obj {
        let b = &self.b;
        let mut lx = Lexer::new(b, off);
        lx.next(false); lx.next(false); lx.next(false);
        let v = lx.value(false).unwrap_or_default();
        if let Obj::Dict(d) = &v {
            let save = lx.pos;
            if let Some(Obj::Op(op)) = lx.next(false) {
                if op == "stream" {
                    let mut p = lx.pos;
                    if b.get(p) == Some(&13) { p += 1; }
                    if b.get(p) == Some(&10) { p += 1; }
                    let len = match d.get("Length") { Some(Obj::Num(n)) => Some(*n as usize), Some(Obj::Ref(r)) => self.load(*r).num().map(|n| n as usize), _ => None };
                    let ok = len.map_or(false, |l| p + l <= b.len() && (p + l..(p + l + 4).min(b.len())).any(|k| b[k..].starts_with(b"endstream")));
                    let len = if ok { len.unwrap() } else {
                        let e = find(b, b"endstream", p).unwrap_or(b.len());
                        let mut l = e - p;
                        while l > 0 && (b[p + l - 1] == 10 || b[p + l - 1] == 13) { l -= 1; }
                        l
                    };
                    return Obj::Stream(Rc::new(Stream { dict: (**d).clone(), raw: b[p..p + len].to_vec() }));
                }
            }
            let _ = save;
        }
        v
    }

    fn catalog(&self) -> Option<Rc<Dict>> {
        if let Obj::Dict(d) = self.resolve(self.trailer.get("Root").cloned().unwrap_or_default()) { return Some(d) }
        self.offsets.keys().find_map(|&n| match self.load(n) { Obj::Dict(d) if d.get("Type").and_then(|t| t.name()) == Some("Catalog") => Some(d), _ => None })
    }

    /// The pages in order: (page dictionary, its resources, inherited from the tree).
    pub fn pages(&self) -> Vec<(Rc<Dict>, Rc<Dict>)> {
        let mut out = vec![];
        let Some(cat) = self.catalog() else { return out };
        fn walk(p: &Pdf, node: Obj, res: Option<Rc<Dict>>, out: &mut Vec<(Rc<Dict>, Rc<Dict>)>, depth: usize) {
            let Obj::Dict(node) = p.resolve(node) else { return };
            if depth > 64 { return }
            let res = match p.get(&node, "Resources") { Obj::Dict(d) => Some(d), _ => res };
            let ty = node.get("Type").and_then(|t| t.name().map(|s| s.to_string()));
            if let (Obj::Arr(kids), false) = (p.get(&node, "Kids"), ty.as_deref() == Some("Page")) {
                for k in kids.iter() { walk(p, k.clone(), res.clone(), out, depth + 1); }
                return;
            }
            out.push((node, res.unwrap_or_default()));
        }
        walk(self, cat.get("Pages").cloned().unwrap_or_default(), None, &mut out, 0);
        out
    }

    pub fn contents(&self, page: &Dict) -> Vec<u8> {
        let mut out = vec![];
        let mut add = |o: Obj| { if let Obj::Stream(s) = self.resolve(o) { out.extend(decode(&s, self).0); out.push(10); } };
        match self.get(page, "Contents") { Obj::Arr(a) => for x in a.iter() { add(x.clone()) }, o => add(o) }
        out
    }
}

/// A PDF text string: UTF-16 with a byte order mark, UTF-8 with one, else PDFDocEncoding (as Latin-1).
pub fn text_string(b: &[u8]) -> String {
    if b.starts_with(&[0xFE, 0xFF]) { let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect(); return String::from_utf16_lossy(&u).trim().to_string() }
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) { return String::from_utf8_lossy(&b[3..]).trim().to_string() }
    b.iter().map(|&c| c as char).collect::<String>().trim().to_string()
}

fn utf16(b: &[u8]) -> String { let u: Vec<u16> = b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect(); String::from_utf16_lossy(&u) }

// ───────────────────────────── fonts ─────────────────────────────

#[derive(Default)]
struct CMap {
    space: Vec<(usize, u32, u32)>,
    text: HashMap<(usize, u32), String>,
    cid: HashMap<(usize, u32), u32>,
    cid_ranges: Vec<(usize, u32, u32, u32)>,
}

fn be(b: &[u8]) -> u32 { b.iter().fold(0u32, |v, &x| (v << 8) | x as u32) }

impl CMap {
    fn parse(data: &[u8]) -> CMap {
        let mut m = CMap::default();
        let mut lx = Lexer::new(data, 0);
        let mut st: Vec<Obj> = vec![];
        while let Some(t) = lx.next(true) {
            let Obj::Op(op) = &t else { st.push(t); continue };
            match op.as_str() {
                "endcodespacerange" => for p in st.chunks(2) { if let [Obj::Str(a), Obj::Str(b)] = p { m.space.push((a.len(), be(a), be(b))); } },
                "endbfchar" => for p in st.chunks(2) { if let [Obj::Str(a), v] = p { m.text.insert((a.len(), be(a)), v.bytes().map(utf16).unwrap_or_default()); } },
                "endbfrange" => for p in st.chunks(3) {
                    let [Obj::Str(lo), Obj::Str(hi), dst] = p else { continue };
                    let (l, h) = (be(lo), be(hi));
                    if h < l || h - l > 65535 { continue }
                    match dst {
                        Obj::Arr(a) => for (k, c) in (l..=h).enumerate() { if let Some(v) = a.get(k).and_then(|x| x.bytes()) { m.text.insert((lo.len(), c), utf16(v)); } },
                        Obj::Str(d) if !d.is_empty() => {
                            let mut bytes = d.clone();
                            for c in l..=h {
                                m.text.insert((lo.len(), c), utf16(&bytes));
                                for k in (0..bytes.len()).rev() { bytes[k] = bytes[k].wrapping_add(1); if bytes[k] != 0 { break } }
                            }
                        }
                        _ => {}
                    }
                },
                "endcidchar" => for p in st.chunks(2) { if let [Obj::Str(a), Obj::Num(c)] = p { m.cid.insert((a.len(), be(a)), *c as u32); } },
                "endcidrange" => for p in st.chunks(3) { if let [Obj::Str(a), Obj::Str(b), Obj::Num(c)] = p { m.cid_ranges.push((a.len(), be(a), be(b), *c as u32)); } },
                _ => {}
            }
            if op.starts_with("end") || op.starts_with("begin") || op == "def" || op == "findresource" || op == "usecmap" { st.clear(); }
        }
        m
    }

    fn code_len(&self, b: &[u8], i: usize, fallback: usize) -> usize {
        if self.space.is_empty() { return fallback }
        for len in 1..=4 {
            if i + len > b.len() { break }
            let v = be(&b[i..i + len]);
            if self.space.iter().any(|&(l, lo, hi)| l == len && v >= lo && v <= hi) { return len }
        }
        fallback
    }

    fn cid_of(&self, len: usize, code: u32) -> Option<u32> {
        self.cid.get(&(len, code)).copied().or_else(|| self.cid_ranges.iter().find(|r| r.0 == len && code >= r.1 && code <= r.2).map(|r| r.3 + code - r.1))
    }
}

#[derive(Default)]
struct Font {
    composite: bool,
    to_unicode: Option<CMap>,
    encoding: Option<CMap>,
    first_char: i64,
    widths: Vec<f64>,
    missing: f64,
    default_width: f64,
    cid_widths: HashMap<u32, f64>,
    differences: HashMap<u32, String>,
    type3_scale: f64,
}

impl Font {
    fn load(f: &Dict, doc: &Pdf) -> Font {
        let mut font = Font { missing: 500.0, default_width: 1000.0, type3_scale: 0.001, ..Default::default() };
        let subtype = doc.get(f, "Subtype").name().map(|s| s.to_string());
        if let Obj::Stream(s) = doc.get(f, "ToUnicode") { font.to_unicode = Some(CMap::parse(&decode(&s, doc).0)); }
        if subtype.as_deref() == Some("Type0") {
            font.composite = true;
            if let Obj::Stream(s) = doc.get(f, "Encoding") { font.encoding = Some(CMap::parse(&decode(&s, doc).0)); }
            if let Some(cid) = doc.get(f, "DescendantFonts").arr().and_then(|a| a.first().cloned()).map(|c| doc.resolve(c)) {
                if let Some(cid) = cid.dict() {
                    if let Some(dw) = doc.get(cid, "DW").num() { font.default_width = dw; }
                    if let Obj::Arr(w) = doc.get(cid, "W") {
                        let w: Vec<Obj> = w.iter().map(|x| doc.resolve(x.clone())).collect();
                        let mut i = 0;
                        while i < w.len() {
                            let Some(c1) = w[i].num() else { i += 1; continue };
                            match w.get(i + 1) {
                                Some(Obj::Arr(ws)) => { for (k, x) in ws.iter().enumerate() { if let Some(v) = doc.resolve(x.clone()).num() { font.cid_widths.insert(c1 as u32 + k as u32, v); } } i += 2; }
                                Some(Obj::Num(c2)) => { if let Some(v) = w.get(i + 2).and_then(|x| x.num()) { for c in c1 as u32..=(*c2 as u32).min(c1 as u32 + 65535) { font.cid_widths.insert(c, v); } } i += 3; }
                                _ => i += 1,
                            }
                        }
                    }
                }
            }
            return font;
        }
        font.first_char = doc.get(f, "FirstChar").num().unwrap_or(0.0) as i64;
        if let Obj::Arr(w) = doc.get(f, "Widths") { font.widths = w.iter().map(|x| doc.resolve(x.clone()).num().unwrap_or(0.0)).collect(); }
        if let Obj::Dict(fd) = doc.get(f, "FontDescriptor") { if let Some(m) = doc.get(&fd, "MissingWidth").num() { font.missing = m; } }
        if subtype.as_deref() == Some("Type3") { if let Some(s) = doc.get(f, "FontMatrix").arr().and_then(|a| a.first()).and_then(|x| x.num()) { font.type3_scale = s; } }
        if let Obj::Dict(e) = doc.get(f, "Encoding") {
            if let Obj::Arr(diffs) = doc.get(&e, "Differences") {
                let mut code = 0u32;
                for x in diffs.iter() { match doc.resolve(x.clone()) { Obj::Num(n) => code = n as u32, Obj::Name(n) => { font.differences.insert(code, n); code += 1; } _ => {} } }
            }
        }
        font
    }

    fn codes(&self, b: &[u8]) -> Vec<(u32, usize)> {
        let mut out = vec![];
        let mut i = 0;
        while i < b.len() {
            let mut len = if !self.composite { 1 } else { self.encoding.as_ref().or(self.to_unicode.as_ref()).map_or(2, |m| m.code_len(b, i, 2)) };
            if self.composite && self.encoding.is_none() && self.to_unicode.as_ref().map_or(false, |t| t.space.is_empty()) { len = 2; }
            let len = len.min(b.len() - i);
            out.push((be(&b[i..i + len]), len));
            i += len;
        }
        out
    }

    fn width(&self, code: u32, len: usize) -> f64 {
        if self.composite {
            let cid = self.encoding.as_ref().and_then(|e| e.cid_of(len, code)).unwrap_or(code);
            return self.cid_widths.get(&cid).copied().unwrap_or(self.default_width);
        }
        let idx = code as i64 - self.first_char;
        match self.widths.get(idx.max(0) as usize) {
            Some(&w) if idx >= 0 && w > 0.0 => if self.type3_scale != 0.001 { w * self.type3_scale * 1000.0 } else { w },
            _ => self.missing,
        }
    }

    fn text(&self, code: u32, len: usize) -> String {
        if let Some(t) = self.to_unicode.as_ref().and_then(|m| m.text.get(&(len, code))) { return t.clone() }
        if self.composite { return "\u{FFFD}".into() }
        if let Some(g) = self.differences.get(&code).and_then(|g| glyph(g)) { return g }
        let c = code as u8;
        if c < 0x20 { return if matches!(c, 9 | 10 | 13) { " ".into() } else { String::new() } }
        if c < 0x80 { return (c as char).to_string() }
        // no ToUnicode: old Thai software wrote TIS-620 positions; otherwise WinAnsi
        if (0xA1..=0xFB).contains(&c) && !(0xDB..=0xDE).contains(&c) { return char::from_u32(0x0E01 + (c - 0xA1) as u32).unwrap().to_string() }
        const HI: &str = "€\u{FFFD}‚ƒ„…†‡ˆ‰Š‹Œ\u{FFFD}Ž\u{FFFD}\u{FFFD}‘’“”•–—˜™š›œ\u{FFFD}žŸ";
        if (0x80..0xA0).contains(&c) { return HI.chars().nth((c - 0x80) as usize).unwrap().to_string() }
        (c as char).to_string()
    }
}

/// The glyph names that matter for text.
fn glyph(n: &str) -> Option<String> {
    let s = match n {
        "space" => " ", "period" => ".", "comma" => ",", "colon" => ":", "semicolon" => ";", "hyphen" => "-", "quotesingle" => "'", "quotedbl" => "\"",
        "parenleft" => "(", "parenright" => ")", "slash" => "/", "question" => "?", "exclam" => "!", "percent" => "%", "ampersand" => "&", "endash" => "–",
        "emdash" => "—", "quoteleft" => "‘", "quoteright" => "’", "quotedblleft" => "“", "quotedblright" => "”", "bullet" => "•", "zero" => "0", "one" => "1",
        "two" => "2", "three" => "3", "four" => "4", "five" => "5", "six" => "6", "seven" => "7", "eight" => "8", "nine" => "9", "fi" => "fi", "fl" => "fl",
        "ellipsis" => "…", "numbersign" => "#", "dollar" => "$", "plus" => "+", "equal" => "=", "at" => "@", "bracketleft" => "[", "bracketright" => "]",
        "underscore" => "_", "asterisk" => "*", "less" => "<", "greater" => ">",
        _ => {
            if n.chars().count() == 1 && n.chars().all(|c| c.is_alphabetic()) { return Some(n.to_string()) }
            if let Some(h) = n.strip_prefix("uni").filter(|h| h.len() >= 4) { return u32::from_str_radix(&h[..4], 16).ok().and_then(char::from_u32).map(|c| c.to_string()) }
            if let Some(h) = n.strip_prefix('u').filter(|h| h.len() >= 4) { return u32::from_str_radix(h, 16).ok().and_then(char::from_u32).map(|c| c.to_string()) }
            return None;
        }
    };
    Some(s.to_string())
}

// ───────────────────────────── content streams ─────────────────────────────

/// A run of text at its place on the page.
#[derive(Clone, Debug)]
pub struct Run { pub x: f64, pub y: f64, pub end: f64, pub size: f64, pub text: String }

/// An image drawn on a page: its stream and the area it covers.
pub struct Image { pub area: f64, pub stream: Rc<Stream> }

#[derive(Clone, Copy)]
struct M { a: f64, b: f64, c: f64, d: f64, e: f64, f: f64 }
const ID: M = M { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
fn mul(x: M, y: M) -> M {
    M { a: x.a * y.a + x.b * y.c, b: x.a * y.b + x.b * y.d, c: x.c * y.a + x.d * y.c, d: x.c * y.b + x.d * y.d, e: x.e * y.a + x.f * y.c + y.e, f: x.e * y.b + x.f * y.d + y.f }
}
fn tr(e: f64, f: f64) -> M { M { e, f, ..ID } }

/// A gap the layout is not sure is a space (tbs::repair decides with the dictionary).
pub const UNCERTAIN: char = '\u{2009}';

#[derive(Clone)]
struct State { ctm: M, font: Option<Rc<Font>>, size: f64, tc: f64, tw: f64, th: f64, tl: f64 }

pub struct PageReader<'a> { doc: &'a Pdf, fonts: HashMap<String, Rc<Font>>, pub runs: Vec<Run>, pub images: Vec<Image> }

impl<'a> PageReader<'a> {
    pub fn new(doc: &'a Pdf) -> Self { PageReader { doc, fonts: HashMap::new(), runs: vec![], images: vec![] } }

    pub fn read(&mut self, page: &Dict, res: &Dict) {
        let c = self.doc.contents(page);
        self.run(&c, res, ID, 0);
    }

    fn font(&mut self, res: &Dict, name: &str) -> Option<Rc<Font>> {
        let fonts = self.doc.get(res, "Font");
        let raw = fonts.dict()?.get(name)?.clone();
        let key = match &raw { Obj::Ref(n) => format!("#{n}"), _ => format!("{:p}/{name}", res) };
        if let Some(f) = self.fonts.get(&key) { return Some(f.clone()) }
        let f = Rc::new(Font::load(self.doc.resolve(raw).dict()?, self.doc));
        self.fonts.insert(key, f.clone());
        Some(f)
    }

    fn run(&mut self, content: &[u8], res: &Dict, base: M, depth: usize) {
        if depth > 12 { return }
        let doc = self.doc;
        let mut lx = Lexer::new(content, 0);
        let mut ops: Vec<Obj> = vec![];
        let mut st = State { ctm: base, font: None, size: 12.0, tc: 0.0, tw: 0.0, th: 1.0, tl: 0.0 };
        let mut stack: Vec<State> = vec![];
        let (mut tm, mut tlm) = (ID, ID);
        // marked content: /Span <</ActualText …>> BDC … EMC replaces the glyphs' text
        let mut marked: Vec<(Option<String>, usize)> = vec![];
        let num = |ops: &Vec<Obj>, i: usize| ops.get(i).and_then(|o| o.num()).unwrap_or(0.0);
        while let Some(t) = lx.next(true) {
            let Obj::Op(op) = t else { ops.push(t); continue };
            let show = |me: &mut Self, st: &State, tm: &mut M, b: &[u8]| {
                let Some(font) = st.font.clone() else { return };
                let trm = mul(M { a: st.size * st.th, d: st.size, ..ID }, mul(*tm, st.ctm));
                let size = (trm.c * trm.c + trm.d * trm.d).sqrt();
                let start = mul(*tm, st.ctm);
                let mut text = String::new();
                let mut adv = 0.0;
                for (code, len) in font.codes(b) {
                    text.push_str(&font.text(code, len));
                    let mut w = font.width(code, len) / 1000.0 * st.size + st.tc;
                    if len == 1 && code == 32 { w += st.tw; }
                    adv += w * st.th;
                }
                *tm = mul(tr(adv, 0.0), *tm);
                let end = mul(*tm, st.ctm);
                if !text.is_empty() { me.runs.push(Run { x: start.e, y: start.f, end: end.e, size: if size > 0.0 { size } else { st.size }, text }); }
            };
            match op.as_str() {
                "q" => stack.push(st.clone()),
                "Q" => { if let Some(s) = stack.pop() { st = s; } }
                "cm" => st.ctm = mul(M { a: num(&ops, 0), b: num(&ops, 1), c: num(&ops, 2), d: num(&ops, 3), e: num(&ops, 4), f: num(&ops, 5) }, st.ctm),
                "BT" => { tm = ID; tlm = ID; }
                "Tf" => { if let Some(Obj::Name(n)) = ops.first() { st.font = self.font(res, n); st.size = num(&ops, 1); } }
                "Tc" => st.tc = num(&ops, 0),
                "Tw" => st.tw = num(&ops, 0),
                "Tz" => st.th = num(&ops, 0) / 100.0,
                "TL" => st.tl = num(&ops, 0),
                "Td" => { tlm = mul(tr(num(&ops, 0), num(&ops, 1)), tlm); tm = tlm; }
                "TD" => { st.tl = -num(&ops, 1); tlm = mul(tr(num(&ops, 0), num(&ops, 1)), tlm); tm = tlm; }
                "Tm" => { tlm = M { a: num(&ops, 0), b: num(&ops, 1), c: num(&ops, 2), d: num(&ops, 3), e: num(&ops, 4), f: num(&ops, 5) }; tm = tlm; }
                "T*" => { tlm = mul(tr(0.0, -st.tl), tlm); tm = tlm; }
                "Tj" => { if let Some(Obj::Str(s)) = ops.last() { let s = s.clone(); show(self, &st, &mut tm, &s); } }
                "'" | "\"" => {
                    if op == "\"" { st.tw = num(&ops, 0); st.tc = num(&ops, 1); }
                    tlm = mul(tr(0.0, -st.tl), tlm);
                    tm = tlm;
                    if let Some(Obj::Str(s)) = ops.last() { let s = s.clone(); show(self, &st, &mut tm, &s); }
                }
                "TJ" => {
                    if let Some(Obj::Arr(a)) = ops.last() {
                        let a = a.clone();
                        for x in a.iter() {
                            match x {
                                Obj::Str(s) => show(self, &st, &mut tm, s),
                                Obj::Num(adj) => {
                                    // a kerning gap wide enough to be a space; narrower ones maybe
                                    if *adj < -250.0 { if let Some(r) = self.runs.last_mut() { r.text.push(if *adj < -450.0 { ' ' } else { UNCERTAIN }); } }
                                    tm = mul(tr(-adj / 1000.0 * st.size * st.th, 0.0), tm);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "Do" => {
                    if let Some(Obj::Name(n)) = ops.first() {
                        if let Obj::Stream(xs) = doc.resolve(doc.get(res, "XObject").dict().and_then(|d| d.get(n)).cloned().unwrap_or_default()) {
                            match xs.dict.get("Subtype").and_then(|s| s.name()) {
                                Some("Image") => self.images.push(Image { area: (st.ctm.a * st.ctm.d - st.ctm.b * st.ctm.c).abs(), stream: xs.clone() }),
                                Some("Form") => {
                                    let fm = match doc.get(&xs.dict, "Matrix") { Obj::Arr(m) if m.len() == 6 => { let v: Vec<f64> = m.iter().map(|x| doc.resolve(x.clone()).num().unwrap_or(0.0)).collect(); M { a: v[0], b: v[1], c: v[2], d: v[3], e: v[4], f: v[5] } } _ => ID };
                                    let r = match doc.get(&xs.dict, "Resources") { Obj::Dict(d) => d, _ => Rc::new(res.clone()) };
                                    let data = decode(&xs, doc).0;
                                    self.run(&data, &r, mul(fm, st.ctm), depth + 1);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "BMC" => marked.push((None, self.runs.len())),
                "BDC" => {
                    let props = match ops.get(1) { Some(Obj::Name(n)) => doc.get(res, "Properties").dict().and_then(|d| d.get(n)).cloned().map(|x| doc.resolve(x)).unwrap_or_default(), Some(o) => doc.resolve(o.clone()), None => Obj::Null };
                    let actual = props.dict().and_then(|d| doc.get(d, "ActualText").bytes().map(text_string));
                    marked.push((actual, self.runs.len()));
                }
                "EMC" => {
                    if let Some((Some(actual), first)) = marked.pop() {
                        if first < self.runs.len() {
                            let (r0, rl) = (self.runs[first].clone(), self.runs.last().unwrap().clone());
                            self.runs.truncate(first);
                            self.runs.push(Run { x: r0.x, y: r0.y, size: r0.size, end: rl.end, text: actual });
                        } else if let Some(r) = self.runs.last_mut() { r.text.push_str(&actual); }
                    }
                }
                "BI" => {
                    while let Some(p) = lx.next(true) { if matches!(&p, Obj::Op(o) if o == "ID") { break } }
                    lx.skip_inline_image();
                }
                _ => {}
            }
            ops.clear();
        }
    }
}

// ───────────────────────────── layout ─────────────────────────────

fn is_thai(c: char) -> bool { ('\u{0E00}'..='\u{0E7F}').contains(&c) || ('\u{F700}'..='\u{F71F}').contains(&c) }
fn is_mark(c: char) -> bool { c == 'ั' || ('ิ'..='ฺ').contains(&c) || ('็'..='๎').contains(&c) || ('\u{F700}'..='\u{F71F}').contains(&c) }

struct Line { text: String, y: f64, size: f64, max_size: f64, x0: f64, x1: f64 }

/// Positioned runs as paragraphs, one a line; headings (by size) start with # marks. Content-stream order is
/// kept (it follows reading order in most PDFs).
pub fn paragraphs(runs: &[Run]) -> String {
    let mut lines: Vec<Line> = vec![];
    let mut last_end = 0.0;
    for r in runs {
        let text = r.text.replace('\u{a0}', " ");
        if text.trim().is_empty() && !text.contains(UNCERTAIN) {
            if let Some(c) = lines.last_mut() { if !c.text.ends_with(' ') && !c.text.is_empty() { c.text.push(' '); } }
            last_end = r.end;
            continue;
        }
        let first = text.chars().next().unwrap_or(' ');
        let mut new_line = lines.last().map_or(true, |c| (r.y - c.y).abs() > c.size.max(r.size) * 0.5);
        // a tone mark or vowel placed above or below its consonant
        if new_line { if let Some(c) = lines.last() { if is_mark(first) && (r.y - c.y).abs() < c.size.max(r.size) * 1.2 { new_line = false; } } }
        if new_line { lines.push(Line { text: String::new(), y: r.y, size: r.size, max_size: r.size, x0: r.x, x1: 0.0 }); }
        let cur = lines.last_mut().unwrap();
        if !new_line && !cur.text.is_empty() && !cur.text.ends_with(' ') && !is_mark(first) && first != ' ' {
            let gap = r.x - last_end;
            if gap > r.size * 0.45 || gap < -r.size * 2.0 { cur.text.push(' '); } else if gap > r.size * 0.22 { cur.text.push(UNCERTAIN); }
        }
        cur.text.push_str(&text);
        cur.max_size = cur.max_size.max(r.size);
        if !text.trim().is_empty() { cur.x1 = cur.x1.max(r.end); }
        last_end = r.end;
    }
    if lines.is_empty() { return String::new() }
    // body size: the size with most text; line pitch: the median gap between lines
    let mut by_size: HashMap<i64, usize> = HashMap::new();
    for l in &lines { *by_size.entry(l.size.round() as i64).or_default() += l.text.chars().count(); }
    let body = *by_size.iter().max_by_key(|x| (*x.1, -*x.0)).unwrap().0 as f64;
    let mut gaps: Vec<f64> = lines.windows(2).map(|w| w[0].y - w[1].y).filter(|g| *g > 0.0 && *g < body * 4.0).collect();
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pitch = gaps.get(gaps.len() / 2).copied().unwrap_or(body * 1.2);
    let body_lines: Vec<&Line> = lines.iter().filter(|l| l.size.round() == body).collect();
    let left = body_lines.iter().map(|l| l.x0).fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 0.0 };
    let mut rights: Vec<f64> = body_lines.iter().map(|l| l.x1).collect();
    rights.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let right = rights.get((rights.len() as f64 * 0.9) as usize).copied().unwrap_or(0.0);
    let avg = lines.iter().map(|l| l.text.chars().count()).sum::<usize>() as f64 / lines.len() as f64;
    let ends_sentence = |s: &str| s.trim_end().chars().last().map_or(false, |c| ".:!?ฯๆ๚๛)\"".contains(c));

    let mut out = String::new();
    let mut para = String::new();
    let mut heading = 0;
    let flush = |out: &mut String, para: &mut String, heading: usize| {
        let p = collapse(para);
        if !p.is_empty() { if heading > 0 { out.push_str(&"#".repeat(heading)); out.push(' '); } out.push_str(&p); out.push('\n'); }
        para.clear();
    };
    for i in 0..lines.len() {
        let l = &lines[i];
        let text = l.text.trim();
        if text.is_empty() { continue }
        let h = if l.max_size >= body * 1.7 { 1 } else if l.max_size >= body * 1.3 { 2 } else if l.max_size >= body * 1.1 { 3 } else { 0 };
        let mut brk = i == 0 || h != heading;
        if i > 0 && !brk {
            let prev = &lines[i - 1];
            let gap = prev.y - l.y;
            if gap > pitch * 1.45 || gap < 0.0 { brk = true; }
            else if l.x0 > left + body * 1.5 && h == 0 { brk = true; }
            else if rights.len() >= 3 && prev.x1 < right - body * 5.0 { brk = true; }
            else if ends_sentence(&prev.text) && (prev.text.chars().count() as f64) < 0.6 * avg { brk = true; }
        }
        if brk { flush(&mut out, &mut para, heading); heading = h; }
        else if !para.is_empty() {
            let a = para.chars().last().unwrap();
            let b = text.chars().next().unwrap();
            let prev_space = lines[i - 1].text.ends_with(' ');
            let n = para.chars().count();
            if a == '-' && b.is_alphabetic() && n > 1 && para.chars().nth(n - 2).map_or(false, |c| c.is_alphabetic()) { para.pop(); }
            else if prev_space || !(is_thai(a) && is_thai(b)) { para.push(' '); }
        }
        para.push_str(text);
    }
    flush(&mut out, &mut para, heading);
    out.trim_end_matches('\n').to_string()
}

fn collapse(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c == UNCERTAIN { if !space && !o.is_empty() && !o.ends_with(c) { o.push(c); } continue }
        if c.is_whitespace() { if o.ends_with(UNCERTAIN) { o.pop(); } space = !o.is_empty(); continue }
        if space { o.push(' '); space = false; }
        o.push(c);
    }
    o
}

/// Text that cannot be used (no letters, or mostly unknown glyphs): the page needs OCR.
pub fn garbled(text: &str) -> bool {
    let (mut letters, mut bad) = (0, 0);
    for c in text.chars() {
        if c.is_alphabetic() || is_thai(c) { letters += 1 }
        else if c == '\u{FFFD}' || (c < ' ' && c != '\n') || (('\u{E000}'..='\u{F8FF}').contains(&c) && !('\u{F700}'..='\u{F71F}').contains(&c)) { bad += 1 }
    }
    letters < 3 || bad > letters / 4
}

/// A page of a PDF: its text (paragraphs, # headings), or, when it has none (a scan), the picture to read with OCR.
pub struct PageText { pub text: Option<String>, pub image: Option<OcrImage>, pub problem: Option<String> }

/// A PDF read page by page; `title` from its information.
pub struct Extracted { pub pages: Vec<PageText>, pub encrypted: bool, pub title: Option<String> }

impl Extracted {
    pub fn text(&self) -> String { self.pages.iter().filter_map(|p| p.text.clone()).collect::<Vec<_>>().join("\n") }
    pub fn pages_without_text(&self) -> Vec<usize> { self.pages.iter().enumerate().filter(|(_, p)| p.text.is_none()).map(|(i, _)| i + 1).collect() }
}

/// `force_ocr`: every page's picture is taken (for PDFs whose text layer is wrong).
pub fn extract(bytes: &[u8]) -> Result<Extracted, String> { extract_with(bytes, false) }

pub fn extract_with(bytes: &[u8], force_ocr: bool) -> Result<Extracted, String> {
    let doc = Pdf::open(bytes.to_vec())?;
    let mut pages = vec![];
    for (page, res) in doc.pages().iter() {
        let mut r = PageReader::new(&doc);
        r.read(page, res);
        let t = paragraphs(&r.runs);
        if !force_ocr && !garbled(&t) { pages.push(PageText { text: Some(t), image: None, problem: None }); continue }
        // the biggest picture of the page is the scan
        let big = r.images.iter().max_by(|a, b| a.area.partial_cmp(&b.area).unwrap_or(std::cmp::Ordering::Equal));
        let (image, problem) = match big { Some(im) => match image_of(&im.stream, &doc) { Ok(i) => (Some(i), None), Err(e) => (None, Some(e)) }, None => (None, Some("หน้านี้ไม่มีทั้งข้อความและภาพ".into())) };
        // forced OCR: a page with text and no picture keeps its text
        if force_ocr && image.is_none() && !garbled(&t) { pages.push(PageText { text: Some(t), image: None, problem: None }); continue }
        pages.push(PageText { text: None, image, problem });
    }
    let title = match doc.get(&doc.trailer, "Info") { Obj::Dict(d) => doc.get(&d, "Title").bytes().map(text_string).filter(|t| !t.is_empty()), _ => None };
    Ok(Extracted { pages, encrypted: doc.encrypted, title })
}

// ───────────────────────────── page pictures for OCR ─────────────────────────────

/// A picture ready for OCR.
#[derive(Clone, Debug)]
pub struct OcrImage { pub data: Vec<u8>, pub mime: &'static str, pub width: u32, pub height: u32 }

/// The picture of a scanned page as it is stored: JPEG and JPEG 2000 as they are, bitmaps as PNG, CCITT fax
/// images wrapped in TIFF (no rendering).
pub fn image_of(s: &Stream, doc: &Pdf) -> Result<OcrImage, String> {
    let g = |a: &str, b: &str| doc.resolve(s.dict.get(a).or_else(|| s.dict.get(b)).cloned().unwrap_or_default());
    let w = g("Width", "W").num().unwrap_or(0.0) as u32;
    let h = g("Height", "H").num().unwrap_or(0.0) as u32;
    let mask = matches!(g("ImageMask", "IM"), Obj::Bool(true));
    let bpc = if mask { 1 } else { g("BitsPerComponent", "BPC").num().unwrap_or(8.0) as u32 };
    let (data, codec, parms) = decode(s, doc);
    match codec.as_deref() {
        Some("DCTDecode") | Some("DCT") => return Ok(OcrImage { data, mime: "image/jpeg", width: w, height: h }),
        Some("JPXDecode") => return Ok(OcrImage { data, mime: "image/jp2", width: w, height: h }),
        Some("CCITTFaxDecode") | Some("CCF") => return Ok(OcrImage { data: tiff_ccitt(&data, w, h, parms.as_ref(), doc), mime: "image/tiff", width: w, height: h }),
        Some("JBIG2Decode") => return Err("ภาพแบบ JBIG2 ยังไม่รองรับ".into()),
        _ => {}
    }
    if w == 0 || h == 0 { return Err("ขนาดภาพไม่ถูกต้อง".into()) }
    let cs = g("ColorSpace", "CS");
    let name = match &cs { Obj::Name(n) => n.clone(), Obj::Arr(a) => a.first().map(|x| doc.resolve(x.clone())).and_then(|x| x.name().map(|s| s.to_string())).unwrap_or_default(), _ => "DeviceGray".into() };
    let mut comps = 1;
    let mut palette: Option<Vec<u8>> = None;
    match name.as_str() {
        "DeviceRGB" | "RGB" | "CalRGB" => comps = 3,
        "DeviceCMYK" | "CMYK" => comps = 4,
        "ICCBased" => comps = cs.arr().and_then(|a| a.get(1)).map(|x| doc.resolve(x.clone())).and_then(|x| x.dict().and_then(|d| doc.get(d, "N").num())).unwrap_or(3.0) as u32,
        "Indexed" | "I" => {
            if let Some(a) = cs.arr().filter(|a| a.len() >= 4) {
                let gray = matches!(doc.resolve(a[1].clone()).name(), Some("DeviceGray") | Some("G"));
                let lut = match doc.resolve(a[3].clone()) { Obj::Str(b) => b, Obj::Stream(st) => decode(&st, doc).0, _ => vec![] };
                palette = Some(if gray { lut.iter().flat_map(|&v| [v, v, v]).collect() } else { lut });
            }
        }
        _ => {}
    }
    let invert = g("Decode", "D").arr().and_then(|a| a.first()).and_then(|x| doc.resolve(x.clone()).num()) == Some(1.0);
    Ok(OcrImage { data: png(&data, w, h, bpc, comps, palette.as_deref(), invert), mime: "image/png", width: w, height: h })
}

fn tiff_ccitt(data: &[u8], w: u32, h: u32, parms: Option<&Dict>, doc: &Pdf) -> Vec<u8> {
    let p = |k: &str| parms.map(|d| doc.get(d, k)).unwrap_or_default();
    let k = p("K").num().unwrap_or(0.0) as i64;
    let w = if w == 0 { p("Columns").num().unwrap_or(1728.0) as u32 } else { w };
    let h = if h == 0 { p("Rows").num().unwrap_or(0.0) as u32 } else { h };
    let black1 = matches!(p("BlackIs1"), Obj::Bool(true));
    let mut tags: Vec<(u16, u16, u32)> = vec![(256, 4, w), (257, 4, h), (258, 3, 1), (259, 3, if k < 0 { 4 } else { 3 }), (262, 3, u32::from(black1)), (273, 4, 0), (277, 3, 1), (278, 4, h), (279, 4, data.len() as u32)];
    if k > 0 { tags.push((292, 4, 1)); }
    tags.sort_by_key(|t| t.0);
    let offset = 8 + 2 + tags.len() as u32 * 12 + 4;
    let mut o = b"II*\0".to_vec();
    o.extend(8u32.to_le_bytes());
    o.extend((tags.len() as u16).to_le_bytes());
    for (tag, ty, v) in tags {
        o.extend(tag.to_le_bytes());
        o.extend(ty.to_le_bytes());
        o.extend(1u32.to_le_bytes());
        let v = if tag == 273 { offset } else { v };
        if ty == 3 { o.extend((v as u16).to_le_bytes()); o.extend([0, 0]); } else { o.extend(v.to_le_bytes()); }
    }
    o.extend(0u32.to_le_bytes());
    o.extend_from_slice(data);
    o
}

/// PNG of raw samples: 1/2/4/8-bit gray, 8-bit RGB, CMYK (as RGB), or indexed with a palette.
pub fn png(samples: &[u8], w: u32, h: u32, bpc: u32, comps: u32, palette: Option<&[u8]>, invert: bool) -> Vec<u8> {
    use std::io::Write;
    let color = if palette.is_some() { 3 } else if comps >= 3 { 2 } else { 0 };
    let out_comps = if color == 2 { 3 } else { 1 };
    let depth = if color == 2 || comps == 4 { 8 } else { bpc };
    let in_row = ((w * comps * bpc + 7) / 8) as usize;
    let out_row = ((w * out_comps * depth + 7) / 8) as usize;
    let mut raw = vec![0u8; (out_row + 1) * h as usize];
    for y in 0..h as usize {
        let o = y * (out_row + 1);
        let i = y * in_row;
        if i >= samples.len() { break }
        if comps == 4 {
            for x in 0..w as usize {
                let p = i + x * 4;
                if p + 3 >= samples.len() { break }
                let k = samples[p + 3] as u32;
                for c in 0..3 { raw[o + 1 + x * 3 + c] = 255 - (samples[p + c] as u32 + k).min(255) as u8; }
            }
        } else {
            let n = out_row.min(samples.len() - i);
            raw[o + 1..o + 1 + n].copy_from_slice(&samples[i..i + n]);
            if invert { for b in &mut raw[o + 1..o + 1 + n] { *b = !*b; } }
        }
    }
    let chunk = |out: &mut Vec<u8>, t: &[u8], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let mut td = t.to_vec();
        td.extend_from_slice(d);
        out.extend_from_slice(&td);
        out.extend(crate::report::crc32(&td).to_be_bytes());
    };
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = vec![];
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([depth as u8, color, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    if let Some(p) = palette { chunk(&mut out, b"PLTE", &p[..p.len() / 3 * 3]); }
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
    z.write_all(&raw).unwrap();
    chunk(&mut out, b"IDAT", &z.finish().unwrap());
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexer_and_filters() {
        let mut lx = Lexer::new(b"<< /A 1 0 R /B [1 (x\\)y) <414>] /C#20D true >>", 0);
        let Some(Obj::Dict(d)) = lx.value(false) else { panic!() };
        assert!(matches!(d["A"], Obj::Ref(1)));
        let a = d["B"].arr().unwrap();
        assert_eq!(a[1].bytes().unwrap(), b"x)y");
        assert_eq!(a[2].bytes().unwrap(), &[0x41, 0x40]);
        assert!(matches!(d["C D"], Obj::Bool(true)));
        assert_eq!(ascii85(b"<~87cURD]i,\"Ebo80~>"), b"Hello World!");
        assert_eq!(run_length(&[2, b'a', b'b', b'c', 254, b'z', 128]), b"abczzz");
    }
}
