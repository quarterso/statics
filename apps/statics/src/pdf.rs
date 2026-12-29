//! The words of a PDF drawing with their places. Only what a PDF writes as text is read: words that are drawn as lines or are part of a picture are
//! not, and how much was not read is told, so that nobody takes a missing word for one that is not on the drawing.

use std::collections::HashMap;
use std::io::Read;

type Dict = HashMap<String, O>;

#[derive(Clone, Debug)]
enum O {
    Null,
    Num(f64),
    Str(Vec<u8>),
    Name(String),
    Arr(Vec<O>),
    Dict(Dict),
    Ref(u32),
    Stream(Dict, Vec<u8>),
    /// A word that is none of these: an operator, or true and false.
    Word(String),
}

/// Words on one line of the page that belong together.
#[derive(Clone, Debug)]
pub struct Cell {
    /// Points from the left and from the bottom of the page, and where it ends.
    pub x: f64,
    pub y: f64,
    pub end: f64,
    pub size: f64,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Page {
    pub size: (f64, f64),
    /// From the top down, and on one height from left to right.
    pub cells: Vec<Cell>,
    /// Pieces of text whose letters the file does not tell.
    pub unread: usize,
    pub pictures: usize,
}

const MOST: usize = 200 << 20;
const DEEP: usize = 60;
/// Stands for a letter that the file does not tell, so that "1?" is not read as 1.
const UNKNOWN: char = '\u{fffd}';

struct Lex<'a> {
    b: &'a [u8],
    at: usize,
}

fn white(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn ends(c: u8) -> bool {
    white(c) || matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl Lex<'_> {
    fn skip(&mut self) {
        while let Some(&c) = self.b.get(self.at) {
            if c == b'%' {
                while self.b.get(self.at).is_some_and(|c| *c != 10 && *c != 13) {
                    self.at += 1;
                }
            } else if white(c) {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn word(&mut self) -> &str {
        let from = self.at;
        while self.b.get(self.at).is_some_and(|c| !ends(*c)) {
            self.at += 1;
        }
        std::str::from_utf8(&self.b[from..self.at]).unwrap_or("")
    }

    /// The next thing. None at the end, or at a bracket that closes.
    fn next(&mut self, deep: usize) -> Option<O> {
        self.skip();
        let c = *self.b.get(self.at)?;
        if deep > DEEP {
            return None;
        }
        match c {
            b'/' => {
                self.at += 1;
                let raw = self.word().as_bytes().to_vec();
                // #41 is a letter by its number.
                let (mut out, mut i) = (vec![], 0);
                while i < raw.len() {
                    let code = (raw[i] == b'#').then(|| raw.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    out.push(code.unwrap_or(raw[i]));
                    i += if code.is_some() { 3 } else { 1 };
                }
                Some(O::Name(String::from_utf8_lossy(&out).into_owned()))
            }
            b'(' => Some(O::Str(self.text())),
            b'<' if self.b.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                let mut d = Dict::new();
                loop {
                    self.skip();
                    if self.b[self.at..].starts_with(b">>") {
                        self.at += 2;
                        return Some(O::Dict(d));
                    }
                    let O::Name(k) = self.next(deep + 1)? else { return None };
                    let v = self.value(deep + 1)?;
                    d.insert(k, v);
                }
            }
            b'<' => {
                self.at += 1;
                let mut hex: Vec<u8> = vec![];
                while let Some(&c) = self.b.get(self.at) {
                    self.at += 1;
                    match (c as char).to_digit(16) {
                        Some(v) => hex.push(v as u8),
                        None if c == b'>' => break,
                        None => {}
                    }
                }
                if hex.len() % 2 == 1 {
                    hex.push(0);
                }
                Some(O::Str(hex.chunks(2).map(|h| h[0] * 16 + h[1]).collect()))
            }
            b'[' => {
                self.at += 1;
                let mut a = vec![];
                loop {
                    self.skip();
                    if self.b.get(self.at)? == &b']' {
                        self.at += 1;
                        return Some(O::Arr(a));
                    }
                    a.push(self.value(deep + 1)?);
                }
            }
            b')' | b'>' | b']' | b'{' | b'}' => None,
            _ => {
                let w = self.word().to_string();
                Some(match w.as_str() {
                    "null" => O::Null,
                    _ => w.parse::<f64>().ok().filter(|_| !w.starts_with(|c: char| c.is_ascii_alphabetic())).map_or(O::Word(w), O::Num),
                })
            }
        }
    }

    /// The next thing, with "12 0 R" as one.
    fn value(&mut self, deep: usize) -> Option<O> {
        let v = self.next(deep)?;
        if let O::Num(n) = v {
            if n >= 0. && n.fract() == 0. {
                let back = self.at;
                self.skip();
                if self.b.get(self.at).is_some_and(u8::is_ascii_digit) && self.word().bytes().all(|c| c.is_ascii_digit()) {
                    self.skip();
                    if self.word() == "R" {
                        return Some(O::Ref(n as u32));
                    }
                }
                self.at = back;
            }
        }
        Some(v)
    }

    fn text(&mut self) -> Vec<u8> {
        self.at += 1;
        let (mut out, mut open) = (vec![], 1);
        while let Some(&c) = self.b.get(self.at) {
            self.at += 1;
            match c {
                b'(' => open += 1,
                b')' => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let Some(&e) = self.b.get(self.at) else { break };
                    self.at += 1;
                    match e {
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'0'..=b'7' => {
                            let mut v = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.b.get(self.at) {
                                    Some(&d @ b'0'..=b'7') => {
                                        v = v * 8 + (d - b'0') as u32;
                                        self.at += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(v as u8);
                        }
                        13 => {
                            if self.b.get(self.at) == Some(&10) {
                                self.at += 1;
                            }
                        }
                        10 => {}
                        o => out.push(o),
                    }
                    continue;
                }
                _ => {}
            }
            out.push(c);
        }
        out
    }
}

fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

#[derive(Default)]
struct Pdf {
    all: HashMap<u32, O>,
    /// The list of pages that the end of the file names.
    root: Option<u32>,
}

impl Pdf {
    fn get<'a>(&'a self, o: &'a O) -> &'a O {
        let mut o = o;
        for _ in 0..DEEP {
            match o {
                O::Ref(n) => o = self.all.get(n).unwrap_or(&O::Null),
                _ => return o,
            }
        }
        &O::Null
    }
    fn at<'a>(&'a self, d: &'a Dict, k: &str) -> &'a O {
        d.get(k).map_or(&O::Null, |o| self.get(o))
    }
    fn dict<'a>(&'a self, o: &'a O) -> Option<&'a Dict> {
        match self.get(o) {
            O::Dict(d) | O::Stream(d, _) => Some(d),
            _ => None,
        }
    }
    fn num(&self, d: &Dict, k: &str) -> Option<f64> {
        match self.at(d, k) { O::Num(n) => Some(*n), _ => None }
    }
    fn name<'a>(&'a self, d: &'a Dict, k: &str) -> Option<&'a str> {
        match self.at(d, k) { O::Name(n) => Some(n), _ => None }
    }
    fn nums(&self, o: &O) -> Vec<f64> {
        match self.get(o) { O::Arr(a) => a.iter().filter_map(|x| match self.get(x) { O::Num(n) => Some(*n), _ => None }).collect(), _ => vec![] }
    }

    /// The bytes of a stream, when its filters are known here.
    fn bytes(&self, d: &Dict, raw: &[u8]) -> Option<Vec<u8>> {
        let filters: Vec<String> = match self.at(d, "Filter") {
            O::Null => vec![],
            O::Name(n) => vec![n.clone()],
            O::Arr(a) => a.iter().map(|f| match self.get(f) { O::Name(n) => n.clone(), _ => String::new() }).collect(),
            _ => return None,
        };
        let parms = match self.at(d, "DecodeParms") { O::Arr(a) => a.iter().filter_map(|p| self.dict(p)).next(), o => self.dict(o) };
        if parms.and_then(|p| self.num(p, "Predictor")).is_some_and(|p| p > 1.) {
            return None;
        }
        let mut b = raw.to_vec();
        for f in filters {
            b = match f.as_str() {
                "FlateDecode" | "Fl" => {
                    let mut out = vec![];
                    // A stream that ends early is not read in part: words would be missing.
                    flate2::read::ZlibDecoder::new(&b[..]).take(MOST as u64 + 1).read_to_end(&mut out).ok()?;
                    if out.len() > MOST {
                        return None;
                    }
                    out
                }
                "ASCIIHexDecode" | "AHx" => {
                    let mut with = b"<".to_vec();
                    with.extend(&b);
                    match (Lex { b: &with, at: 0 }).next(0)? { O::Str(s) => s, _ => return None }
                }
                "ASCII85Decode" | "A85" => ascii85(&b)?,
                _ => return None,
            };
        }
        Some(b)
    }
}

fn ascii85(b: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut part): (Vec<u8>, Vec<u32>) = (vec![], vec![]);
    let b = b.strip_prefix(b"<~").unwrap_or(b);
    let mut word = |p: &[u32], keep: usize| -> Option<()> {
        let v = p.iter().fold(0u64, |v, d| v * 85 + *d as u64);
        out.extend(&u32::try_from(v).ok()?.to_be_bytes()[..keep]);
        Some(())
    };
    for &c in b {
        match c {
            b'~' => break,
            b'z' if part.is_empty() => word(&[0; 5], 4)?,
            b'!'..=b'u' => {
                part.push((c - b'!') as u32);
                if part.len() == 5 {
                    word(&part, 4)?;
                    part.clear();
                }
            }
            c if white(c) => {}
            _ => return None,
        }
    }
    if part.len() == 1 {
        return None;
    }
    if !part.is_empty() {
        let keep = part.len() - 1;
        part.resize(5, 84);
        word(&part, keep)?;
    }
    Some(out)
}

fn load(b: &[u8]) -> Result<Pdf, String> {
    if find(&b[..b.len().min(1024)], b"%PDF-", 0).is_none() {
        return Err("this is not a PDF.".into());
    }
    if find(&b[b.len().saturating_sub(2048)..], b"%%EOF", 0).is_none() {
        return Err("the PDF has no end, so it may be cut.".into());
    }
    let mut p = Pdf::default();
    let mut lex = Lex { b, at: 0 };
    // What the packed objects of the whole file may take. A small file can unpack to any size, and name one object many times.
    let mut room = MOST;
    let large = "the PDF unpacks to more than is read here.";
    // From the start to the end: what stands later in the file takes the place of what stood before.
    while let Some(at) = find(b, b"obj", lex.at) {
        lex.at = at + 3;
        // "12 0 obj": the number before the one before.
        let before = &b[at.saturating_sub(24)..at];
        let mut words = before.split(|c| white(*c)).filter(|w| !w.is_empty()).rev();
        let (_, id) = (words.next(), words.next());
        // "endobj5 0 obj" is written by some programs.
        let id = id.and_then(|w| std::str::from_utf8(w).ok()).map(|w| w.trim_start_matches(|c: char| !c.is_ascii_digit())).and_then(|w| w.parse::<u32>().ok());
        if before.ends_with(b"end") {
            continue;
        }
        let Some(id) = id else { continue };
        let Some(o) = lex.value(0) else { continue };
        let O::Dict(d) = o else {
            p.all.insert(id, o);
            continue;
        };
        lex.skip();
        if !b[lex.at..].starts_with(b"stream") {
            p.all.insert(id, O::Dict(d));
            continue;
        }
        let mut from = lex.at + 6;
        if b.get(from) == Some(&13) {
            from += 1;
        }
        if b.get(from) == Some(&10) {
            from += 1;
        }
        let told = p.num(&d, "Length").map(|n| from.saturating_add(n as usize)).filter(|to| *to <= b.len() && b[*to..].iter().skip_while(|c| white(**c)).take(9).eq(b"endstream"));
        let to = match told {
            Some(t) => t,
            None => find(b, b"endstream", from).ok_or("a stream of the PDF has no end, so it may be cut.")?,
        };
        lex.at = to;
        let raw = b[from..to].to_vec();
        if p.name(&d, "Type") == Some("ObjStm") {
            let inner = p.bytes(&d, &raw).ok_or("objects of the PDF are packed in a way that is not read here.")?;
            room = room.checked_sub(inner.len()).ok_or(large)?;
            // Each object stands there once.
            let mut left = 2 * inner.len();
            let (n, first) = (p.num(&d, "N").unwrap_or(0.) as usize, p.num(&d, "First").unwrap_or(0.) as usize);
            let mut head = Lex { b: &inner, at: 0 };
            let mut places = vec![];
            for _ in 0..n {
                let (Some(O::Num(id)), Some(O::Num(at))) = (head.next(0), head.next(0)) else { return Err("a list of objects of the PDF is damaged.".into()) };
                places.push((id as u32, first.saturating_add(at as usize)));
            }
            for (id, at) in places {
                let mut one = Lex { b: &inner, at: at.min(inner.len()) };
                let begins = one.at;
                let o = one.value(0);
                left = left.checked_sub(one.at - begins).ok_or(large)?;
                if let Some(o) = o {
                    p.all.insert(id, o);
                }
            }
        }
        p.all.insert(id, O::Stream(d, raw));
    }
    // Its key stands in the trailer, or in the dictionary of a stream of places.
    let locked = p.all.values().any(|o| matches!(o, O::Stream(d, _) if d.contains_key("Encrypt")));
    let mut at = 0;
    while let Some(t) = find(b, b"trailer", at) {
        at = t + 7;
        if let Some(O::Dict(d)) = (Lex { b, at }).value(0) {
            if d.contains_key("Encrypt") {
                return Err("the PDF is locked with a key. Save it without one.".into());
            }
            if let Some(O::Ref(n)) = d.get("Root") {
                p.root = Some(*n);
            }
        }
    }
    if locked {
        return Err("the PDF is locked with a key. Save it without one.".into());
    }
    Ok(p)
}

/// How the bytes of a text become letters.
#[derive(Default)]
struct Font {
    /// Two bytes for a letter.
    wide: bool,
    map: HashMap<u32, String>,
    /// Bytes that are not in `map` are letters by the usual table.
    usual: bool,
    /// Those over 127 too: other tables than the one of Windows have other letters there.
    high: bool,
    widths: HashMap<u32, f64>,
    other: f64,
}

/// The letters of the Windows table that are not at the place of their Unicode number.
const HIGH: [(u8, char); 14] = [(0x80, '€'), (0x85, '…'), (0x8c, 'Œ'), (0x91, '\''), (0x92, '\''), (0x93, '"'), (0x94, '"'), (0x95, '•'), (0x96, '-'), (0x97, '-'), (0x99, '™'), (0x9c, 'œ'), (0x82, ','), (0x84, '"')];

fn usual(c: u8) -> Option<char> {
    match c {
        32..=126 | 161..=255 => Some(c as char),
        160 => Some(' '),
        _ => HIGH.iter().find(|h| h.0 == c).map(|h| h.1),
    }
}

/// A letter by the name that a font gives it.
fn glyph(n: &str) -> Option<String> {
    const NAMES: [(&str, &str); 46] = [("space", " "), ("period", "."), ("comma", ","), ("hyphen", "-"), ("minus", "-"), ("plus", "+"), ("plusminus", "±"), ("degree", "°"), ("slash", "/"), ("colon", ":"), ("semicolon", ";"), ("parenleft", "("), ("parenright", ")"), ("bracketleft", "["), ("bracketright", "]"), ("equal", "="), ("quotedbl", "\""), ("quotesingle", "'"), ("quoteright", "'"), ("underscore", "_"), ("ampersand", "&"), ("percent", "%"), ("numbersign", "#"), ("asterisk", "*"), ("at", "@"), ("less", "<"), ("greater", ">"), ("question", "?"), ("exclam", "!"), ("Oslash", "Ø"), ("oslash", "ø"), ("mu", "µ"), ("multiply", "×"), ("zero", "0"), ("one", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"), ("six", "6"), ("seven", "7"), ("eight", "8"), ("nine", "9"), ("fi", "fi"), ("fl", "fl"), ("endash", "-")];
    if n.len() == 1 {
        return Some(n.to_string());
    }
    if let Some(c) = n.strip_prefix("uni").filter(|h| h.len() == 4).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
        return Some(c.to_string());
    }
    NAMES.iter().find(|x| x.0 == n).map(|x| x.1.to_string())
}

fn code(b: &[u8]) -> u32 {
    b.iter().fold(0, |v, c| (v << 8) | *c as u32)
}

fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks(2).map(|c| code(c) as u16).collect::<Vec<_>>())
}

impl Font {
    fn of(p: &Pdf, d: &Dict) -> Font {
        let mut f = Font { other: 0.5, ..Font::default() };
        f.wide = p.name(d, "Subtype") == Some("Type0");
        if let O::Stream(sd, raw) = p.at(d, "ToUnicode") {
            if let Some(b) = p.bytes(sd, raw) {
                f.unicode(&b);
            }
        }
        if f.wide {
            // W: first [w w w], or first last w.
            if let O::Arr(a) = p.at(d, "DescendantFonts") {
                if let Some(c) = a.first().and_then(|c| p.dict(c)) {
                    f.other = p.num(c, "DW").unwrap_or(1000.) / 1000.;
                    if let O::Arr(w) = p.at(c, "W") {
                        let mut i = 0;
                        while let (Some(O::Num(first)), Some(next)) = (w.get(i).map(|o| p.get(o)), w.get(i + 1).map(|o| p.get(o))) {
                            if let O::Arr(_) = next {
                                p.nums(next).iter().enumerate().for_each(|(k, v)| { f.widths.insert((*first as u32).wrapping_add(k as u32), v / 1000.); });
                                i += 2;
                            } else if let (O::Num(last), Some(O::Num(v))) = (next, w.get(i + 2).map(|o| p.get(o))) {
                                (*first as u32..=(*last as u32).min((*first as u32).saturating_add(65_535))).for_each(|k| { f.widths.insert(k, v / 1000.); });
                                i += 3;
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            return f;
        }
        let first = p.num(d, "FirstChar").unwrap_or(0.) as u32;
        p.nums(p.at(d, "Widths")).iter().enumerate().for_each(|(k, v)| { f.widths.insert(first.wrapping_add(k as u32), v / 1000.); });
        let about = p.dict(p.at(d, "FontDescriptor"));
        let own = about.is_some_and(|a| ["FontFile", "FontFile2", "FontFile3"].iter().any(|k| a.contains_key(*k)));
        let symbols = about.and_then(|a| p.num(a, "Flags")).is_some_and(|v| (v as u32) & 4 != 0);
        let base = p.name(d, "BaseFont").unwrap_or_default();
        // A font of its own signs, without a table of what they are, could mean anything.
        f.usual = p.name(d, "Subtype") != Some("Type3") && !base.ends_with("Symbol") && !base.ends_with("ZapfDingbats") && !(own && symbols && matches!(p.at(d, "Encoding"), O::Null));
        let table = match p.at(d, "Encoding") { O::Name(n) => Some(n.as_str()), O::Dict(e) => p.name(e, "BaseEncoding"), _ => None };
        f.high = table == Some("WinAnsiEncoding");
        if let Some(e) = p.dict(p.at(d, "Encoding")) {
            if let O::Arr(a) = p.at(e, "Differences") {
                let mut at = 0;
                for o in a {
                    match p.get(o) {
                        O::Num(n) => at = *n as u32,
                        O::Name(n) => {
                            let known = f.map.contains_key(&at);
                            if !known {
                                // An unknown name leaves its place unread, and not taken for the usual letter.
                                f.map.insert(at, glyph(n).unwrap_or_default());
                            }
                            at = at.wrapping_add(1);
                        }
                        _ => {}
                    }
                }
            }
        }
        f
    }

    fn unicode(&mut self, b: &[u8]) {
        let mut lex = Lex { b, at: 0 };
        let mut stack: Vec<O> = vec![];
        while lex.at < b.len() {
            let Some(o) = lex.next(0) else {
                lex.at += 1;
                continue;
            };
            let O::Word(w) = &o else {
                stack.push(o);
                continue;
            };
            match w.as_str() {
                "endbfchar" => {
                    for c in stack.chunks(2) {
                        if let [O::Str(a), O::Str(z)] = c {
                            self.map.insert(code(a), utf16(z));
                        }
                    }
                }
                "endbfrange" => {
                    for c in stack.chunks(3) {
                        match c {
                            [O::Str(a), O::Str(z), O::Str(to)] if to.len() >= 2 => {
                                let last = code(&to[to.len() - 2..]);
                                for (k, i) in (code(a)..=code(z).min(code(a).saturating_add(65_535))).enumerate() {
                                    let mut t = to[..to.len() - 2].to_vec();
                                    t.extend(((last + k as u32) as u16).to_be_bytes());
                                    self.map.insert(i, utf16(&t));
                                }
                            }
                            [O::Str(a), O::Str(_), O::Arr(to)] => to.iter().enumerate().for_each(|(k, t)| {
                                if let O::Str(t) = t {
                                    self.map.insert(code(a).wrapping_add(k as u32), utf16(t));
                                }
                            }),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            stack.clear();
        }
    }

    /// The letters, how wide they are (in sizes of the font), and whether each was known. The number of letters and of spaces are for the extra room.
    fn read(&self, b: &[u8]) -> (String, f64, bool, f64, f64) {
        let (mut t, mut w, mut all, mut n, mut spaces) = (String::new(), 0., true, 0., 0.);
        for c in b.chunks(if self.wide { 2 } else { 1 }) {
            let k = code(c);
            w += self.widths.get(&k).copied().unwrap_or(self.other);
            n += 1.;
            if !self.wide && k == 32 {
                spaces += 1.;
            }
            match self.map.get(&k) {
                Some(s) if !s.is_empty() => t += s,
                Some(_) => { all = false; t.push(UNKNOWN) }
                None if self.usual && (self.high || k < 128) => match usual(k as u8) { Some(c) => t.push(c), None => { all = false; t.push(UNKNOWN) } },
                None => { all = false; t.push(UNKNOWN) }
            }
        }
        (t, w, all, n, spaces)
    }
}

type M = [f64; 6];

/// First `a`, then `b`.
fn times(a: M, b: M) -> M {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]
}

const ONE: M = [1., 0., 0., 1., 0., 0.];

struct Draw<'a> {
    p: &'a Pdf,
    page: Page,
    fonts: HashMap<usize, Font>,
    work: usize,
}

impl Draw<'_> {
    fn go(&mut self, b: &[u8], resources: &Dict, base: M, deep: usize) {
        let p = self.p;
        let fonts = p.dict(p.at(resources, "Font"));
        let things = p.dict(p.at(resources, "XObject"));
        let (mut ctm, mut kept) = (base, vec![]);
        let (mut tm, mut line) = (ONE, ONE);
        let (mut size, mut lead, mut letter, mut word, mut wide, mut rise) = (1., 0., 0., 0., 1., 0.);
        let mut font: Option<usize> = None;
        let mut lex = Lex { b, at: 0 };
        let mut stack: Vec<O> = vec![];
        while lex.at < b.len() {
            let Some(o) = lex.next(0) else {
                lex.at += 1;
                continue;
            };
            let O::Word(op) = o else {
                stack.push(o);
                continue;
            };
            let n: Vec<f64> = stack.iter().filter_map(|o| match o { O::Num(n) => Some(*n), _ => None }).collect();
            let mut show: Vec<O> = vec![];
            match (op.as_str(), &n[..]) {
                // The font and its settings are kept with the place.
                ("q", _) => kept.push((ctm, size, lead, letter, word, wide, rise, font)),
                ("Q", _) => if let Some(k) = kept.pop() { (ctm, size, lead, letter, word, wide, rise, font) = k },
                ("cm", &[a, b, c, d, e, f]) => ctm = times([a, b, c, d, e, f], ctm),
                ("BT", _) => (tm, line) = (ONE, ONE),
                ("Tf", &[s]) => {
                    size = s;
                    font = None;
                    if let (Some(O::Name(f)), Some(fonts)) = (stack.first(), fonts) {
                        if let Some(d) = fonts.get(f).and_then(|f| p.dict(f)) {
                            let key = d as *const Dict as usize;
                            self.fonts.entry(key).or_insert_with(|| Font::of(p, d));
                            font = Some(key);
                        }
                    }
                }
                ("Td", &[x, y]) => (line, tm) = { let l = times([1., 0., 0., 1., x, y], line); (l, l) },
                ("TD", &[x, y]) => {
                    lead = -y;
                    (line, tm) = { let l = times([1., 0., 0., 1., x, y], line); (l, l) };
                }
                ("Tm", &[a, b, c, d, e, f]) => (line, tm) = ([a, b, c, d, e, f], [a, b, c, d, e, f]),
                ("TL", &[l]) => lead = l,
                ("Tc", &[v]) => letter = v,
                ("Tw", &[v]) => word = v,
                ("Tz", &[v]) => wide = v / 100.,
                ("Ts", &[v]) => rise = v,
                ("T*", _) => (line, tm) = { let l = times([1., 0., 0., 1., 0., -lead], line); (l, l) },
                ("Tj", _) => show = std::mem::take(&mut stack),
                ("'", _) | ("\"", _) => {
                    if let ("\"", &[w, c]) = (op.as_str(), &n[..]) {
                        (word, letter) = (w, c);
                    }
                    (line, tm) = { let l = times([1., 0., 0., 1., 0., -lead], line); (l, l) };
                    show = std::mem::take(&mut stack);
                    show.retain(|o| matches!(o, O::Str(_)));
                }
                ("TJ", _) => {
                    if let Some(O::Arr(a)) = stack.pop() {
                        show = a;
                    }
                }
                ("BI", _) => {
                    // A picture inside the page: on to its end.
                    self.page.pictures += 1;
                    lex.at = (lex.at..b.len()).find(|i| b[*i..].starts_with(b"EI") && white(b[i - 1]) && b.get(i + 2).is_none_or(|c| white(*c))).map_or(b.len(), |i| i + 2);
                }
                ("Do", _) => {
                    if let (Some(O::Name(x)), Some(things)) = (stack.first(), things) {
                        if let Some(O::Stream(d, raw)) = things.get(x).map(|x| p.get(x)) {
                            if p.name(d, "Subtype") == Some("Image") {
                                self.page.pictures += 1;
                            } else if deep < 12 && self.work < 2_000_000 {
                                // A drawing in a drawing that calls itself twice would never end.
                                self.work += 100;
                                let m = <[f64; 6]>::try_from(p.nums(p.at(d, "Matrix"))).unwrap_or(ONE);
                                match p.bytes(d, raw) {
                                    Some(b) => self.go(&b, p.dict(p.at(d, "Resources")).unwrap_or(resources), times(m, ctm), deep + 1),
                                    None => self.page.unread += 1,
                                }
                            } else {
                                self.page.unread += 1;
                            }
                        }
                    }
                }
                _ => {}
            }
            stack.clear();
            for o in show {
                self.work += 1;
                if self.work > 2_000_000 {
                    self.page.unread += 1;
                    return;
                }
                match o {
                    // A move between letters, in thousandths of the size.
                    O::Num(k) => tm = times([1., 0., 0., 1., -k / 1000. * size * wide, 0.], tm),
                    O::Str(s) => {
                        let Some(f) = font.and_then(|k| self.fonts.get(&k)) else {
                            self.page.unread += 1;
                            continue;
                        };
                        let (t, w, all, count, spaces) = f.read(&s);
                        if !all {
                            self.page.unread += 1;
                        }
                        let from = times([1., 0., 0., 1., 0., rise], times(tm, ctm));
                        tm = times([1., 0., 0., 1., (w * size + letter * count + word * spaces) * wide, 0.], tm);
                        let to = times(tm, ctm);
                        if !t.is_empty() {
                            self.page.cells.push(Cell { x: from[4], y: from[5], end: from[4] + (to[4] - from[4]).hypot(to[5] - from[5]), size: size * from[2].hypot(from[3]), text: t });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Pieces on one height that stand close become one, with a space where there is room for one.
fn joined(mut c: Vec<Cell>) -> Vec<Cell> {
    c.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
    // Heights that differ by less than a third of the letters are one line.
    let mut lines: Vec<Vec<Cell>> = vec![];
    for x in c {
        match lines.last_mut() {
            Some(l) if (l[0].y - x.y).abs() < 0.3 * l[0].size.max(x.size) => l.push(x),
            _ => lines.push(vec![x]),
        }
    }
    let mut out: Vec<Cell> = vec![];
    for mut l in lines {
        l.sort_by(|a, b| a.x.total_cmp(&b.x));
        let from = out.len();
        for x in l {
            if out.len() > from {
                if let Some(o) = out.last_mut() {
                    let room = x.x - o.end;
                    if room < 0.8 * x.size && room > -0.5 * x.size {
                        if room > 0.12 * x.size && !o.text.ends_with(' ') && !x.text.starts_with(' ') {
                            o.text.push(' ');
                        }
                        o.text += &x.text;
                        o.end = x.end;
                        continue;
                    }
                }
            }
            out.push(x);
        }
    }
    out.iter_mut().for_each(|c| c.text = c.text.split_whitespace().collect::<Vec<_>>().join(" "));
    out.retain(|c| !c.text.is_empty());
    out
}

fn pages<'a>(p: &'a Pdf, node: &'a O, above: (Option<&'a O>, Option<&'a O>), out: &mut Vec<(&'a Dict, Option<&'a O>, Option<&'a O>)>, deep: usize) -> Result<(), String> {
    let d = p.dict(node).ok_or("a page that the PDF names is not in it, so it may be cut.")?;
    if deep > DEEP || out.len() >= 1000 {
        return Err("the PDF has more than 1000 pages, or a list of pages that goes round. It is not read in part.".into());
    }
    let (r, m) = (d.get("Resources").or(above.0), d.get("MediaBox").or(above.1));
    match p.at(d, "Kids") {
        O::Arr(k) => {
            let before = out.len();
            for k in k {
                pages(p, k, (r, m), out, deep + 1)?;
            }
            // Lists without a page can name one another so often that they are never all looked at.
            if out.len() == before {
                return Err("the PDF has no page in a list of pages.".into());
            }
        }
        _ => out.push((d, r, m)),
    }
    Ok(())
}

pub fn read(b: &[u8]) -> Result<Vec<Page>, String> {
    let p = load(b)?;
    let named = p.root.and_then(|n| p.all.get(&n)).and_then(|o| match o { O::Dict(d) => Some(d), _ => None });
    let root = named.into_iter().chain(p.all.values().filter_map(|o| match o { O::Dict(d) if p.name(d, "Type") == Some("Catalog") => Some(d), _ => None })).next().ok_or("the PDF has no list of pages.")?;
    let mut list = vec![];
    if let Some(top) = root.get("Pages") {
        pages(&p, top, (None, None), &mut list, 0)?;
    }
    if list.is_empty() {
        return Err("the PDF has no page.".into());
    }
    let none = Dict::new();
    let mut out = vec![];
    for (d, r, m) in list {
        let mut draw = Draw { p: &p, page: Page::default(), fonts: HashMap::new(), work: 0 };
        let parts: Vec<&O> = match p.at(d, "Contents") { O::Arr(a) => a.iter().map(|o| p.get(o)).collect(), O::Null => vec![], o => vec![o] };
        // The parts of a page are one text: a piece may end in the middle.
        let mut text = vec![];
        for o in parts {
            match o {
                O::Stream(d, raw) => match p.bytes(d, raw) {
                    Some(b) => {
                        text.extend(b);
                        text.push(b'\n');
                    }
                    None => draw.page.unread += 1,
                },
                _ => draw.page.unread += 1,
            }
        }
        let own = r.and_then(|r| p.dict(r)).unwrap_or(&none);
        let media = m.map(|m| p.nums(m)).filter(|m| m.len() == 4).unwrap_or_else(|| vec![0., 0., 612., 792.]);
        draw.go(&text, own, [1., 0., 0., 1., -media[0], -media[1]], 0);
        // A page that is turned to be read is turned here too.
        let (w, h) = (media[2] - media[0], media[3] - media[1]);
        let turn = p.num(d, "Rotate").unwrap_or(0.).rem_euclid(360.);
        let mut page = draw.page;
        page.size = if turn == 90. || turn == 270. { (h, w) } else { (w, h) };
        for c in &mut page.cells {
            let long = c.end - c.x;
            (c.x, c.y) = if turn == 90. { (c.y, w - c.x) } else if turn == 180. { (w - c.x, h - c.y) } else if turn == 270. { (h - c.y, c.x) } else { (c.x, c.y) };
            c.end = c.x + long;
        }
        // Stamps, typed boxes and fields of a form lie on the page and are not part of its text.
        if let O::Arr(a) = p.at(d, "Annots") {
            page.unread += a.iter().filter(|n| p.dict(n).is_some_and(|n| !matches!(p.name(n, "Subtype"), Some("Link" | "Popup")))).count();
        }
        page.cells = joined(std::mem::take(&mut page.cells));
        // Of a cell with no letter that is known nothing was read.
        page.cells.retain(|c| c.text.chars().any(|c| c != UNKNOWN && c != ' '));
        out.push(page);
    }
    Ok(out)
}

/// Words, or a number in a ring, that are written onto a page.
#[derive(Clone, Debug)]
pub struct Stamp {
    /// From 0.
    pub page: usize,
    /// Points from the left and from the bottom of the page as it is read, as in `Cell`: the start of the words, or the middle of the ring.
    pub at: (f64, f64),
    pub size: f64,
    pub text: String,
    /// The radius of a ring round the words, which then stand in its middle.
    pub ring: Option<f64>,
    /// From the ring to what it belongs to.
    pub leader: Option<(f64, f64)>,
}

fn write(o: &O, out: &mut Vec<u8>) -> Result<(), String> {
    match o {
        O::Null => out.extend(b"null"),
        O::Num(n) if n.fract() == 0. && n.abs() < 1e15 => out.extend(format!("{}", *n as i64).bytes()),
        O::Num(n) => out.extend(format!("{n:.6}").bytes()),
        O::Str(s) => {
            out.push(b'<');
            s.iter().for_each(|c| out.extend(format!("{c:02x}").bytes()));
            out.push(b'>');
        }
        O::Name(n) => {
            if n.contains('\u{fffd}') {
                return Err("a name in the PDF has letters that cannot be written again.".into());
            }
            out.push(b'/');
            for c in n.bytes() {
                if ends(c) || c == b'#' || !(33..127).contains(&c) { out.extend(format!("#{c:02x}").bytes()) } else { out.push(c) }
            }
        }
        O::Arr(a) => {
            out.push(b'[');
            for x in a {
                write(x, out)?;
                out.push(b' ');
            }
            out.push(b']');
        }
        O::Dict(d) => {
            out.extend(b"<<");
            // In the order of their names, so that the same file gives the same bytes.
            let mut keys: Vec<&String> = d.keys().collect();
            keys.sort();
            for k in keys {
                write(&O::Name(k.clone()), out)?;
                out.push(b' ');
                write(&d[k], out)?;
                out.push(b'\n');
            }
            out.extend(b">>");
        }
        O::Ref(n) => out.extend(format!("{n} 0 R").bytes()),
        O::Word(w) => out.extend(w.bytes()),
        O::Stream(..) => return Err("a stream stands where the PDF may have none.".into()),
    }
    Ok(())
}

/// A page with what it takes from the lists above it.
#[derive(Clone)]
struct Leaf {
    id: u32,
    d: Dict,
    /// Resources, MediaBox, CropBox, Rotate.
    from: [Option<O>; 4],
}

fn leaves(p: &Pdf, node: &O, above: &[Option<O>; 4], out: &mut Vec<Leaf>, deep: usize) -> Result<(), String> {
    let Some(d) = p.dict(node) else { return Ok(()) };
    if deep > DEEP || out.len() >= 1000 {
        return Err("the PDF has more pages than are written here.".into());
    }
    let own: [Option<O>; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"].map(|k| d.get(k).cloned());
    let mut from = above.clone();
    for (f, o) in from.iter_mut().zip(own) {
        if o.is_some() {
            *f = o;
        }
    }
    if let O::Arr(k) = p.at(d, "Kids") {
        let before = out.len();
        k.iter().try_for_each(|k| leaves(p, k, &from, out, deep + 1))?;
        return if out.len() == before { Err("the PDF has no page in a list of pages.".into()) } else { Ok(()) };
    }
    let O::Ref(id) = node else { return Err("a page of the PDF has no number of its own.".into()) };
    out.push(Leaf { id: *id, d: d.clone(), from });
    Ok(())
}

/// The place in the file that the last `startxref` names.
fn last_table(b: &[u8]) -> Option<usize> {
    let from = b.len().saturating_sub(2048);
    let mut at = None;
    let mut next = from;
    while let Some(i) = find(b, b"startxref", next) {
        at = Some(i);
        next = i + 9;
    }
    let mut lex = Lex { b, at: at? + 9 };
    match lex.next(0)? { O::Num(n) if n > 0. && (n as usize) < b.len() => Some(n as usize), _ => None }
}

/// A copy of the PDF with these words on its pages. Everything that was in the file stays in it byte for byte, and what is new stands behind it, as the format provides for changes.
pub fn stamp(b: &[u8], stamps: &[Stamp]) -> Result<Vec<u8>, String> {
    let p = load(b)?;
    let table = last_table(b).ok_or("the PDF does not say where its table of places is. Save it anew in the program that made it.")?;
    // The numbers of objects are taken up again here without their second number, which is 0 in every file that was not changed in a rare way.
    let mut at = 0;
    while let Some(i) = find(b, b" obj", at) {
        at = i + 4;
        let second = b[..i].iter().rev().take_while(|c| c.is_ascii_digit()).count();
        if second > 0 && b[i - second..i].iter().any(|c| *c != b'0') && b[..i - second].ends_with(b" ") {
            return Err("the PDF has objects of a second generation, which are not written here. Save it anew in the program that made it.".into());
        }
    }
    let classic = b[table..].starts_with(b"xref");
    let mut lex = Lex { b, at: table };
    if classic {
        lex.at = find(b, b"trailer", table).ok_or("the PDF has no trailer.")? + 7;
    } else {
        // "12 0 obj" before the dictionary.
        lex.at = find(b, b"obj", table).ok_or("the PDF has no table of places.")? + 3;
    }
    let Some(O::Dict(old)) = lex.value(0) else { return Err("the end of the PDF is damaged.".into()) };
    if old.contains_key("Encrypt") {
        return Err("the PDF is locked with a key. Save it without one.".into());
    }
    let root = old.get("Root").cloned().ok_or("the PDF has no list of pages.")?;
    let top = p.dict(&root).and_then(|r| r.get("Pages")).ok_or("the PDF has no list of pages.")?;
    let mut list: Vec<Leaf> = vec![];
    leaves(&p, top, &[None, None, None, None], &mut list, 0)?;
    let size = p.num(&old, "Size").unwrap_or(0.) as u32;
    let mut free = p.all.keys().copied().max().unwrap_or(0).max(size.saturating_sub(1)) + 1;
    let mut fresh = || { free += 1; free - 1 };
    let (font, before) = (fresh(), fresh());
    let name = |k: &str, v: &str| (k.to_string(), O::Name(v.to_string()));
    let mut new: Vec<(u32, Vec<u8>)> = vec![];
    let mut body = vec![];
    write(&O::Dict(Dict::from([name("Type", "Font"), name("Subtype", "Type1"), name("BaseFont", "Helvetica"), name("Encoding", "WinAnsiEncoding")])), &mut body)?;
    new.push((font, body));
    new.push((before, b"<< /Length 2 >>\nstream\nq\n\nendstream".to_vec()));
    for (n, leaf) in list.iter().enumerate() {
        let mine: Vec<&Stamp> = stamps.iter().filter(|s| s.page == n).collect();
        if mine.is_empty() {
            continue;
        }
        let media: Vec<f64> = leaf.from[1].as_ref().map(|m| p.nums(m)).filter(|m| m.len() == 4).unwrap_or_else(|| vec![0., 0., 612., 792.]);
        let (w, h) = (media[2] - media[0], media[3] - media[1]);
        let turn = match leaf.from[3].as_ref().map(|r| p.get(r)) { Some(O::Num(r)) => r.rem_euclid(360.), _ => 0. };
        if turn != 0. && !leaf.d.contains_key("Rotate") {
            return Err(format!("page {} is turned by the list above it, which is not read here. Save the PDF anew in the program that made it.", n + 1));
        }
        // From the page as it is read back to the page as it is written.
        let back = |(x, y): (f64, f64)| -> (f64, f64) {
            let (a, c) = if turn == 90. { (w - y, x) } else if turn == 180. { (w - x, h - y) } else if turn == 270. { (y, h - x) } else { (x, y) };
            (a + media[0], c + media[1])
        };
        let way = if turn == 90. { "0 1 -1 0" } else if turn == 180. { "-1 0 0 -1" } else if turn == 270. { "0 -1 1 0" } else { "1 0 0 1" };
        let mut draw: Vec<u8> = b"Q q 0.63 0 0 rg 0.63 0 0 RG 0.7 w\n".to_vec();
        for s in mine {
            let mut start = s.at;
            if let Some(r) = s.ring {
                let (x, y) = back(s.at);
                let k = 0.552_284_75 * r;
                if let Some(l) = s.leader {
                    let far = (l.0 - s.at.0).hypot(l.1 - s.at.1);
                    if far > r {
                        let (a, z) = (back((s.at.0 + (l.0 - s.at.0) * r / far, s.at.1 + (l.1 - s.at.1) * r / far)), back(l));
                        draw.extend(format!("{:.3} {:.3} m {:.3} {:.3} l S\n", a.0, a.1, z.0, z.1).bytes());
                    }
                }
                draw.extend(format!("{:.3} {y:.3} m {:.3} {:.3} {:.3} {:.3} {x:.3} {:.3} c {:.3} {:.3} {:.3} {:.3} {:.3} {y:.3} c ", x + r, x + r, y + k, x + k, y + r, y + r, x - k, y + r, x - r, y + k, x - r).bytes());
                draw.extend(format!("{:.3} {:.3} {:.3} {:.3} {x:.3} {:.3} c {:.3} {:.3} {:.3} {:.3} {:.3} {y:.3} c S\n", x - r, y - k, x - k, y - r, y - r, x + k, y - r, x + r, y - k, x + r).bytes());
                // Digits of Helvetica are 0.556 of the size wide and 0.72 high.
                start = (s.at.0 - s.text.chars().count() as f64 * 0.278 * s.size, s.at.1 - 0.36 * s.size);
            }
            let (x, y) = back(start);
            draw.extend(format!("BT /QuarterStamp {:.3} Tf {way} {x:.3} {y:.3} Tm (", s.size).bytes());
            for l in s.text.chars() {
                let c = u8::try_from(l as u32).ok().filter(|c| (32..127).contains(c) || *c >= 161).ok_or_else(|| format!("the letter \"{l}\" cannot be written into the PDF. Spell \"{}\" without it.", s.text))?;
                if matches!(c, b'(' | b')' | b'\\') {
                    draw.push(b'\\');
                }
                draw.push(c);
            }
            draw.extend(b") Tj ET\n");
        }
        draw.extend(b"Q\n");
        let own = fresh();
        new.push((own, [format!("<< /Length {} >>\nstream\n", draw.len()).into_bytes(), draw, b"\nendstream".to_vec()].concat()));
        let mut d = leaf.d.clone();
        let mut parts = vec![O::Ref(before)];
        match (d.get("Contents"), p.at(&d, "Contents")) {
            (_, O::Arr(a)) => parts.extend(a.iter().cloned()),
            (Some(O::Ref(r)), O::Stream(..)) => parts.push(O::Ref(*r)),
            (_, O::Null) => {}
            _ => return Err("the text of a page of the PDF is damaged.".into()),
        }
        parts.push(O::Ref(own));
        d.insert("Contents".into(), O::Arr(parts));
        let mut resources = leaf.from[0].as_ref().and_then(|r| p.dict(r)).cloned().unwrap_or_default();
        let mut fonts = p.dict(p.at(&resources, "Font")).cloned().unwrap_or_default();
        fonts.insert("QuarterStamp".into(), O::Ref(font));
        resources.insert("Font".into(), O::Dict(fonts));
        d.insert("Resources".into(), O::Dict(resources));
        let mut body = vec![];
        write(&O::Dict(d), &mut body)?;
        new.push((leaf.id, body));
    }
    if let Some(s) = stamps.iter().find(|s| s.page >= list.len()) {
        return Err(format!("the PDF has {} pages, and no page {}.", list.len(), s.page + 1));
    }
    if b.len() > u32::MAX as usize / 2 {
        return Err("the PDF is too large.".into());
    }
    let mut out = b.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let mut places: Vec<(u32, usize)> = vec![];
    for (id, body) in &new {
        places.push((*id, out.len()));
        out.extend(format!("{id} 0 obj\n").bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let mut end = Dict::new();
    for k in ["Root", "Info", "ID"] {
        if let Some(v) = old.get(k) {
            end.insert(k.into(), v.clone());
        }
    }
    end.insert("Prev".into(), O::Num(table as f64));
    let start = out.len();
    if classic {
        places.sort_unstable();
        out.extend(b"xref\n");
        places.iter().for_each(|(id, at)| out.extend(format!("{id} 1\n{at:010} 00000 n \n").bytes()));
        let next = fresh();
        end.insert("Size".into(), O::Num(f64::from(next)));
        out.extend(b"trailer\n");
        write(&O::Dict(end), &mut out)?;
    } else {
        // A file whose table is a stream goes on with one. It lists itself too.
        let own = fresh();
        places.push((own, start));
        places.sort_unstable();
        end.insert("Size".into(), O::Num(f64::from(own) + 1.));
        end.insert("Type".into(), O::Name("XRef".into()));
        end.insert("W".into(), O::Arr([1., 4., 1.].map(O::Num).to_vec()));
        end.insert("Index".into(), O::Arr(places.iter().flat_map(|x| [O::Num(f64::from(x.0)), O::Num(1.)]).collect()));
        let rows: Vec<u8> = places.iter().flat_map(|x| { let mut r = vec![1u8]; r.extend((x.1 as u32).to_be_bytes()); r.push(0); r }).collect();
        end.insert("Length".into(), O::Num(rows.len() as f64));
        out.extend(format!("{own} 0 obj\n").bytes());
        write(&O::Dict(end), &mut out)?;
        out.extend(b"\nstream\n");
        out.extend(rows);
        out.extend(b"\nendstream\nendobj");
    }
    out.extend(format!("\nstartxref\n{start}\n%%EOF\n").bytes());
    Ok(out)
}

/// The words of a page in one line.
pub fn words(p: &Page) -> String {
    p.cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// A copy with these words across every page, over or under everything that is written there where there is room.
pub fn banner(b: &[u8], text: &str) -> Result<Vec<u8>, String> {
    let pages = read(b)?;
    let p = load(b)?;
    let mut stamps = vec![];
    const SIZE: f64 = 8.;
    const LINE: f64 = 10.;
    for (n, page) in pages.iter().enumerate() {
        let (w, h) = page.size;
        // 0.72 of the size is wider than nearly every letter of Helvetica on the average.
        let room = ((w - 72.) / (0.72 * SIZE)).floor();
        if room < 20. {
            return Err(format!("page {} is too narrow for the marking.", n + 1));
        }
        let mut lines: Vec<String> = vec![String::new()];
        for word in text.split_whitespace() {
            let last = lines.last_mut().ok_or("no line")?;
            if !last.is_empty() && last.chars().count() + 1 + word.chars().count() > room as usize {
                lines.push(word.to_string());
            } else {
                if !last.is_empty() {
                    last.push(' ');
                }
                last.push_str(word);
            }
        }
        let high = LINE * lines.len() as f64;
        // A band across the page that no word reaches into: from the top down, half an inch from the edge.
        let steps = ((h - 72. - high) / 4.).max(0.) as usize;
        let clear = |low: f64| page.cells.iter().all(|c| c.y > low + high + 3. || c.y + c.size < low - 3.);
        let low = (0..=steps).map(|k| h - 36. - high - 4. * k as f64).find(|low| clear(*low)).ok_or_else(|| format!("page {} has no band without words for the marking.", n + 1))?;
        lines.into_iter().enumerate().for_each(|(k, t)| stamps.push(Stamp { page: n, at: (36., low + high - LINE * (k + 1) as f64 + 2.), size: SIZE, text: t, ring: None, leader: None }));
    }
    // A page that shows only a part of itself could hide the words.
    let hidden = p.all.values().any(|o| matches!(o, O::Dict(d) if d.contains_key("CropBox") && p.nums(p.at(d, "CropBox")) != p.nums(p.at(d, "MediaBox"))));
    if hidden {
        return Err("a page of the PDF shows only a part of itself, and the marking could fall outside of it.".into());
    }
    let out = stamp(b, &stamps)?;
    let want = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let after = read(&out)?;
    if after.len() != pages.len() || after.iter().zip(&pages).any(|(a, o)| !words(a).contains(&want) || a.cells.len() < o.cells.len()) {
        return Err("the marking could not be read back from the copy.".into());
    }
    Ok(out)
}
