//! What a text DXF drawing asks for: its dimensions with their limits, its geometric tolerance frames, and its notes, each with its place.
//! `first-article` and `inspection-plan` share it.
//!
//! Read: DIMENSION of the model and the paper space (its text, or its measurement with the tolerance of its style and its own overrides),
//! TOLERANCE frames, and TEXT and MTEXT on the layers that are named as notes. What cannot be looked into (blocks, leaders with text) is
//! counted and told, because a requirement may stand in it.

use std::collections::BTreeMap;

pub type Pairs = Vec<(i32, String)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Length,
    Diameter,
    Radius,
    Angle,
    /// A geometric tolerance, by its name.
    Frame(&'static str),
    Thread,
    Note,
}

impl What {
    pub fn word(self) -> &'static str {
        match self {
            What::Length => "length",
            What::Diameter => "diameter",
            What::Radius => "radius",
            What::Angle => "angle",
            What::Frame(n) => n,
            What::Thread => "thread",
            What::Note => "note",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Need {
    /// Lower and upper limit, in mm or degrees.
    Limits(f64, f64),
    /// A size without a tolerance of its own.
    Bare,
    /// A size with more behind it, such as a fit (H7), that is not read here.
    Open,
    /// The exact place from which a frame counts.
    Basic,
    Reference,
    /// Words: somebody judges them.
    Words,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub what: What,
    pub need: Need,
    /// In mm or degrees. None for words.
    pub nominal: Option<f64>,
    /// How many features have it ("4x").
    pub times: usize,
    pub text: String,
    /// Where it stands, in units of the drawing.
    pub at: (f64, f64),
    pub line: usize,
}

pub struct Drawing {
    pub items: Vec<Item>,
    /// Kinds that may hold a requirement and were not looked into, with how many there are.
    pub closed: BTreeMap<String, usize>,
    /// Layers with texts that nobody named as notes, with how many there are.
    pub other: BTreeMap<String, usize>,
    /// The height of the dimension text.
    pub tall: f64,
    pub mm: f64,
}

struct Entity {
    kind: String,
    line: usize,
    codes: Pairs,
}

impl Entity {
    fn text(&self, code: i32) -> Option<&str> {
        // Extended data (1001 on) repeats low numbers of nothing; the first one counts.
        self.codes.iter().find(|c| c.0 == code).map(|c| c.1.as_str())
    }
    fn num(&self, code: i32) -> Option<f64> {
        self.text(code).and_then(|t| t.trim().parse().ok())
    }
}

/// Style values that count: 47 plus, 48 minus, 71 tolerance shown, 72 limits shown, 144 scale of lengths, 147 gap (below 0 for a box), 140 height.
type Style = BTreeMap<i32, f64>;

fn entities(pairs: &[(usize, i32, String)], section: &str) -> Vec<Entity> {
    let Some(from) = pairs.windows(2).position(|w| w[0].1 == 0 && w[0].2 == "SECTION" && w[1].1 == 2 && w[1].2 == section) else { return vec![] };
    let mut out: Vec<Entity> = vec![];
    for p in &pairs[from + 2..] {
        if p.1 == 0 {
            if p.2 == "ENDSEC" {
                break;
            }
            out.push(Entity { kind: p.2.to_uppercase(), line: p.0, codes: vec![] });
        } else if let Some(e) = out.last_mut() {
            e.codes.push((p.1, p.2.clone()));
        }
    }
    out
}

pub fn pairs(text: &str) -> Result<Vec<(usize, i32, String)>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    let mut i = 0;
    while i + 1 < lines.len() {
        let code = lines[i].trim().parse::<i32>().map_err(|_| format!("line {}: \"{}\" is not a group code. Only a text DXF is read.", i + 1, lines[i].trim().chars().take(20).collect::<String>()))?;
        // The blanks of a text are kept; those of a word are not.
        let v = lines[i + 1].trim_end_matches('\r');
        out.push((i + 1, code, if [1, 3].contains(&code) { v.to_string() } else { v.trim().to_string() }));
        i += 2;
        if code == 0 && v.trim() == "EOF" {
            return Ok(out);
        }
    }
    Err("the drawing does not end with EOF, so it may be cut.".into())
}

/// The words of a TEXT or MTEXT without its codes. A stacked pair a over b becomes "\u{1}a^b\u{2}".
pub fn words(s: &str) -> String {
    let mut out = String::new();
    let v: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < v.len() {
        let next = v.get(i + 1).copied();
        match (v[i], next) {
            ('%', Some('%')) => {
                match v.get(i + 2).map(char::to_ascii_lowercase) {
                    Some('c') => out.push('⌀'),
                    Some('p') => out.push('±'),
                    Some('d') => out.push('°'),
                    // The lines of a frame are parted by %%v; underline and overline are looks.
                    Some('v') => out.push('|'),
                    Some('u' | 'o') => {}
                    Some(c) => out.push(c),
                    None => {}
                }
                i += 3;
            }
            ('\\', Some('U')) if v.get(i + 2) == Some(&'+') && v.len() >= i + 7 => {
                let hex: String = v[i + 3..i + 7].iter().collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some('\u{2205}' | '\u{d8}' | '\u{f8}' | '\u{2300}') => out.push('⌀'),
                    Some(c) => out.push(c),
                    None => {}
                }
                i += 7;
            }
            ('\\', Some('S')) => {
                let end = (i + 2..v.len()).find(|k| v[*k] == ';').unwrap_or(v.len());
                let inner: String = v[i + 2..end].iter().collect();
                // "1#2" and "1/2" are the fraction one half, and no upper and lower limit.
                let fraction = matches!(inner.split(['#', '/']).collect::<Vec<_>>()[..], [a, b] if [a, b].iter().all(|n| !n.trim().is_empty() && n.trim().chars().all(|c| c.is_ascii_digit())));
                if fraction {
                    out.push(' ');
                    out += &inner.replace('#', "/");
                } else {
                    out.push('\u{1}');
                    out += &inner.replace(['#', '/'], "^");
                    out.push('\u{2}');
                }
                i = end + 1;
            }
            ('\\', Some('P' | '~' | 'X' | 'N')) => {
                out.push(' ');
                i += 2;
            }
            ('\\', Some('L' | 'l' | 'O' | 'o' | 'K' | 'k')) => i += 2,
            ('\\', Some(c @ ('\\' | '{' | '}'))) => {
                out.push(c);
                i += 2;
            }
            // Font, height, colour and the like go on to a semicolon.
            ('\\', Some(_)) => i = (i..v.len()).find(|k| v[*k] == ';').map_or(v.len(), |k| k + 1),
            ('{' | '}', _) => i += 1,
            ('Ø' | 'ø' | '∅', _) => {
                out.push('⌀');
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// A number at the front, with a point or a comma, and what is left.
fn front(s: &str) -> Option<(f64, &str)> {
    let t = s.trim_start();
    let end = t.char_indices().find(|(i, c)| !(c.is_ascii_digit() || matches!(*c, '.' | ',') || (*i == 0 && matches!(*c, '+' | '-')))).map_or(t.len(), |x| x.0);
    let n = t[..end].trim_end_matches(['.', ',']);
    let v: f64 = n.replace(',', ".").parse().ok()?;
    v.is_finite().then(|| (v, &t[n.len()..]))
}

/// Words behind a size that change nothing about it.
fn silent(more: &str) -> bool {
    more.is_empty() || ["thru", "thru all", "through", "typ", "typ."].iter().any(|w| more.eq_ignore_ascii_case(w))
}

/// How many features the words behind a size count: 4 for "4X", "THRU 4X", "(4X)", "4 PLCS" or "4 HOLES", and 1 when they count nothing.
fn behind(more: &str) -> usize {
    let low = more.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';')).map(|w| w.trim_end_matches('.')).filter(|w| !w.is_empty()).collect();
    for (k, &w) in words.iter().enumerate() {
        let at = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let Some(n) = w[..at].parse::<usize>().ok().filter(|n| (1..10_000).contains(n)) else { continue };
        // "4x" is one word and "4 x" are two.
        let after = if at < w.len() { k } else { k + 1 };
        let word = if at < w.len() { &w[at..] } else { words.get(k + 1).copied().unwrap_or("") };
        // "2 x 45°" is a chamfer and counts nothing.
        let chamfer = words.get(after + 1).is_some_and(|t| t.ends_with('°'));
        if ["x", "×"].contains(&word) && !chamfer || ["pl", "plc", "plcs", "place", "places", "hole", "holes", "off"].contains(&word) {
            return n;
        }
    }
    1
}

/// What a dimension text says: how many, which kind, and its size with its limits. None when it is no size.
fn said(text: &str, kind: What) -> Option<(usize, What, f64, Need)> {
    let mut t = text.trim();
    let mut times = 1;
    // "4x 10" and "4 x ⌀10".
    if let Some((n, rest)) = front(t) {
        let r = rest.trim_start();
        if n.fract() == 0. && n >= 1. && n < 10_000. && (r.starts_with(['x', 'X', '×'])) {
            let after = r.trim_start_matches(['x', 'X', '×']).trim_start();
            if after.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '⌀' | 'R' | 'M' | '\u{1}')) {
                times = n as usize;
                t = after;
            }
        }
    }
    let bracket = t.starts_with('(') && t.ends_with(')');
    if bracket {
        t = t[1..t.len() - 1].trim();
    }
    let mut kind = kind;
    if let Some(r) = t.strip_prefix('⌀') {
        (kind, t) = (What::Diameter, r);
    } else if let Some(r) = t.strip_prefix('R') {
        (kind, t) = (What::Radius, r);
    } else if let Some(r) = t.strip_prefix('M').filter(|r| r.starts_with(|c: char| c.is_ascii_digit())) {
        // A thread is held by its gauge, and its text says its class.
        return front(r).map(|(v, more)| (times * behind(more), What::Thread, v, Need::Words));
    }
    // Limits alone, one over the other.
    if let Some(r) = t.trim_start().strip_prefix('\u{1}') {
        let (limits, more) = r.split_once('\u{2}')?;
        let (a, b) = limits.split_once('^')?;
        let (a, b) = (front(a)?.0, front(b)?.0);
        return Some((times * behind(more), kind, (a + b) / 2., Need::Limits(a.min(b), a.max(b))));
    }
    let (v, rest) = front(t)?;
    if bracket {
        return Some((times, kind, v, Need::Reference));
    }
    // "1 x 45°" on a length is a chamfer: two sizes in one.
    if rest.trim_start().starts_with('°') && kind != What::Angle {
        return Some((times, kind, v, Need::Open));
    }
    let rest = rest.trim_start_matches(['°', ' ']);
    if let Some(r) = rest.strip_prefix('±') {
        let (d, more) = front(r)?;
        return Some((times * behind(more), kind, v, Need::Limits(v - d, v + d)));
    }
    if let Some(r) = rest.strip_prefix('\u{1}') {
        let (limits, more) = r.split_once('\u{2}')?;
        let (a, b) = limits.split_once('^')?;
        let (a, b) = (front(a)?.0, front(b)?.0);
        return Some((times * behind(more), kind, v, Need::Limits(v + a.min(b), v + a.max(b))));
    }
    if let Some(r) = rest.strip_prefix(['-', '–']) {
        // "9.9 - 10.1".
        if let Some((w, tail)) = front(r).filter(|w| w.0 > v) {
            // "0.25-20 UNC" is a thread, and no size from 0.25 to 20.
            return Some(if silent(tail.trim_start_matches('°').trim()) { (times, kind, (v + w) / 2., Need::Limits(v, w)) } else { (times, kind, v, Need::Open) });
        }
    }
    // Only words that change nothing about the size may stand behind it. A fit, MAX, a depth or "+0.1 -0.05" may.
    let more = rest.trim();
    Some((times, kind, v, if silent(more) { Need::Bare } else { Need::Open }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_with_a_fit_is_not_a_bare_one() {
        let need = |t: &str| said(t, What::Length).map(|s| s.3);
        for t in ["50 H7", "⌀10H7", "R5 MAX", "50 +0.1 -0.05", "⌀6.6 x 90°", "1 x 45°", "50 h6"] {
            assert_eq!(need(t), Some(Need::Open), "{t}");
        }
        for t in ["50", "4x ⌀6.6", "⌀6.6 THRU", "R5"] {
            assert_eq!(need(t), Some(Need::Bare), "{t}");
        }
        assert_eq!(need("50±0.1"), Some(Need::Limits(49.9, 50.1)));
        assert_eq!(said("45°", What::Angle).map(|s| s.3), Some(Need::Bare));
    }

    /// Four holes with one tolerance need four results, wherever the 4 stands.
    #[test]
    fn a_count_behind_the_tolerance_counts() {
        let times = |t: &str| said(t, What::Length).map(|s| s.0);
        for t in ["4x ⌀10±0.1", "⌀10±0.1 4X", "⌀10±0.1 (4X)", "10±0.1 4 PLCS", "10±0.1 4 places", "10\u{1}+0.1^-0.2\u{2} 4X", "⌀10±0.1 THRU 4X", "⌀10±0.1 4X THRU", "10±0.1 4X 12 DEEP", "10±0.1 4 HOLES", "\u{1}10.1^9.9\u{2} (4X)", "M6x1-6H 4X"] {
            assert_eq!(times(t), Some(4), "{t}");
        }
        assert_eq!(said("45°±0.5° 4X", What::Angle).map(|s| s.0), Some(4));
        // Other words and numbers behind it are no count, and the limits stay.
        for t in ["⌀10±0.1", "⌀10±0.1 THRU", "10±0.1 mm", "10±0.1 12 DEEP", "10±0.1 2 x 45°", "M6x1-6H", "M10 x 1.5"] {
            assert_eq!(times(t), Some(1), "{t}");
        }
        assert_eq!(said("8±0.5 4X", What::Length).map(|s| s.3), Some(Need::Limits(7.5, 8.5)));
    }
}

const FRAMES: [(char, &str); 14] = [('a', "angularity"), ('b', "perpendicularity"), ('c', "flatness"), ('d', "profile of a surface"), ('e', "circularity"), ('f', "parallelism"), ('g', "cylindricity"), ('h', "circular runout"), ('i', "symmetry"), ('j', "position"), ('k', "profile of a line"), ('r', "concentricity"), ('t', "total runout"), ('u', "straightness")];

/// "{\Fgdt;j}%%v{\Fgdt;n}0.1{\Fgdt;m}%%vA%%vB": the letter of the gdt font, then the cells.
/// And how many lines with something in them were not understood, such as the lower line of a composite frame.
fn frame(raw: &str, mm: f64) -> (Vec<(&'static str, f64, String)>, usize) {
    let (mut out, mut missed) = (vec![], 0);
    for line in raw.split("^J").flat_map(|l| l.split('\n')) {
        let low = line.to_ascii_lowercase();
        let name = low.find("\\fgdt;").and_then(|at| low[at + 6..].chars().next()).and_then(|letter| FRAMES.iter().find(|f| f.0 == letter)).map(|f| f.1);
        let Some(name) = name else {
            missed += usize::from(words(line).chars().any(char::is_alphanumeric));
            continue;
        };
        let cells: Vec<String> = line.split("%%v").skip(1).map(|c| {
            // Marks of the font inside a cell: n diameter, m and l material condition.
            let c = c.replace("{\\Fgdt;n}", "⌀").replace("{\\fgdt;n}", "⌀").replace("{\\Fgdt;m}", " (M)").replace("{\\fgdt;m}", " (M)").replace("{\\Fgdt;l}", " (L)").replace("{\\fgdt;l}", " (L)");
            words(&c).trim().to_string()
        }).filter(|c| !c.is_empty()).collect();
        let Some(v) = cells.first().and_then(|c| front(c.trim_start_matches('⌀'))).map(|v| v.0) else {
            missed += 1;
            continue;
        };
        out.push((name, v * mm, format!("{name} {}", cells.join(" | "))));
    }
    (out, missed)
}

/// `notes`: layers whose texts are requirements.
pub fn read(text: &str, notes: &[String], typed: Option<f64>) -> Result<Drawing, String> {
    let all = pairs(text)?;
    let written = all.iter().position(|p| p.1 == 9 && p.2 == "$INSUNITS").and_then(|k| all.get(k + 1)).and_then(|p| match p.2.as_str() { "1" => Some(25.4), "4" => Some(1.), "5" => Some(10.), "6" => Some(1000.), _ => None });
    let mm = match (written, typed) {
        (Some(w), Some(t)) if w != t => return Err("the unit in the drawing is not the drawing unit that you typed.".into()),
        (Some(w), _) => w,
        (None, Some(t)) => t,
        (None, None) => return Err("the drawing does not say its unit in a way that is known here. Enter drawing unit = mm or in.".into()),
    };
    let mut styles: BTreeMap<String, Style> = BTreeMap::new();
    // Code 3 of a style: words round every measurement, as in "<> H7".
    let mut posts: BTreeMap<String, String> = BTreeMap::new();
    for e in entities(&all, "TABLES").iter().filter(|e| e.kind == "DIMSTYLE") {
        if let Some(n) = e.text(2) {
            posts.insert(n.to_uppercase(), e.text(3).unwrap_or("").to_string());
            styles.insert(n.to_uppercase(), e.codes.iter().filter(|c| [47, 48, 71, 72, 140, 144, 147].contains(&c.0)).filter_map(|c| Some((c.0, c.1.trim().parse().ok()?))).collect());
        }
    }
    let mut d = Drawing { items: vec![], closed: BTreeMap::new(), other: BTreeMap::new(), tall: 0., mm };
    let list = entities(&all, "ENTITIES");
    if list.is_empty() {
        return Err("the drawing has no entities.".into());
    }
    for e in &list {
        let place = |x: i32| Some((e.num(x)?, e.num(x + 10)?));
        match e.kind.as_str() {
            "DIMENSION" => {
                let named = e.text(3).unwrap_or("STANDARD").to_uppercase();
                let mut style = styles.get(&named).cloned().unwrap_or_default();
                let mut post = posts.get(&named).cloned().unwrap_or_default();
                // Its own values stand in extended data as pairs: 1070 which one, then the value.
                if let Some(k) = e.codes.iter().position(|c| c.0 == 1000 && c.1 == "DSTYLE") {
                    let rest: Vec<&(i32, String)> = e.codes[k + 1..].iter().filter(|c| [1040, 1070, 1005, 1000].contains(&c.0)).collect();
                    for w in rest.chunks(2) {
                        if let ([a, b], Ok(code)) = (w, w[0].1.trim().parse::<i32>()) {
                            if a.0 == 1070 {
                                if code == 3 {
                                    post = b.1.clone();
                                } else if let Ok(v) = b.1.trim().parse() {
                                    style.insert(code, v);
                                }
                            }
                        }
                    }
                }
                let on = |c: i32| style.get(&c).copied().unwrap_or(0.);
                d.tall = d.tall.max(style.get(&140).copied().unwrap_or(0.));
                let kind = match e.num(70).unwrap_or(0.) as i64 & 7 { 2 | 5 => What::Angle, 3 => What::Diameter, 4 => What::Radius, _ => What::Length };
                let angle = kind == What::Angle;
                // An angle is measured in radians in the file.
                let measured = e.num(42).filter(|v| *v > 0.).map(|v| if angle { v.to_degrees() } else { v * style.get(&144).copied().filter(|s| *s > 0.).unwrap_or(1.) });
                let raw = e.text(1).unwrap_or("").to_string();
                let line = format!("line {}: a dimension", e.line);
                let shown = |v: f64| { let s = format!("{v:.4}"); s.trim_end_matches('0').trim_end_matches('.').to_string() };
                let text = if raw.trim().is_empty() { "<>".to_string() } else { raw };
                let text = if angle || post.trim().is_empty() { text } else { text.replace("<>", &if post.contains("<>") { post } else { format!("<>{post}") }) };
                let text = if text.contains("<>") { text.replace("<>", &shown(measured.ok_or_else(|| format!("{line} has neither a text nor a measurement."))?)) } else { text };
                let clean = words(&text);
                let unit = if angle { 1. } else { mm };
                let Some((times, what, v, need)) = said(&clean, kind) else {
                    d.items.push(Item { what: What::Note, need: Need::Words, nominal: None, times: 1, text: clean.replace(['\u{1}', '\u{2}'], " "), at: place(11).or(place(10)).unwrap_or((0., 0.)), line: e.line });
                    continue;
                };
                // The style adds its tolerance to a size that has none in its text, and a box makes it basic.
                let need = if need == Need::Bare && on(147) < 0. { Need::Basic } else if need == Need::Bare && (on(71) == 1. || on(72) == 1.) { Need::Limits(v - on(48), v + on(47)) } else { need };
                let need = if let Need::Limits(a, b) = need { Need::Limits(a * unit, b * unit) } else { need };
                let mut told = clean.replace('\u{1}', " ").replace('\u{2}', "").replace('^', " / ");
                if what == What::Diameter && !told.contains('⌀') { told = format!("⌀{told}") }
                if what == What::Radius && !told.contains('R') { told = format!("R{told}") }
                if angle && !told.contains('°') { told += "°" }
                d.items.push(Item { what, need, nominal: Some(v * unit), times, text: told.split_whitespace().collect::<Vec<_>>().join(" "), at: place(11).or(place(10)).unwrap_or((0., 0.)), line: e.line });
            }
            "TOLERANCE" => {
                let (found, missed) = frame(e.text(1).unwrap_or(""), mm);
                let missed = missed.max(usize::from(found.is_empty()));
                if missed > 0 {
                    *d.closed.entry("TOLERANCE that is not understood".into()).or_default() += missed;
                }
                for (n, (name, v, text)) in found.into_iter().enumerate() {
                    let at = place(10).unwrap_or((0., 0.));
                    d.items.push(Item { what: What::Frame(name), need: Need::Limits(0., v), nominal: Some(0.), times: 1, text, at: (at.0, at.1 - 2. * n as f64 * d.tall), line: e.line });
                }
            }
            "TEXT" | "MTEXT" => {
                let layer = e.text(8).unwrap_or("0");
                if notes.iter().any(|n| n.eq_ignore_ascii_case(layer)) {
                    // A long MTEXT begins in codes 3 and ends in code 1.
                    let whole: String = e.codes.iter().filter(|c| c.0 == 3).chain(e.codes.iter().filter(|c| c.0 == 1)).map(|c| c.1.as_str()).collect();
                    let text = words(&whole).replace(['\u{1}', '\u{2}'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() {
                        d.items.push(Item { what: What::Note, need: Need::Words, nominal: None, times: 1, text, at: place(10).unwrap_or((0., 0.)), line: e.line });
                    }
                } else {
                    *d.other.entry(layer.to_string()).or_default() += 1;
                }
            }
            "INSERT" | "MULTILEADER" | "MLEADER" | "ACAD_TABLE" | "ACAD_PROXY_ENTITY" | "ARC_DIMENSION" | "LARGE_RADIAL_DIMENSION" => *d.closed.entry(e.kind.clone()).or_default() += 1,
            _ => {}
        }
    }
    if d.tall <= 0. {
        d.tall = 2.5;
    }
    // As one reads: from the top down, and from left to right.
    d.items.sort_by(|a, b| b.at.1.total_cmp(&a.at.1).then(a.at.0.total_cmp(&b.at.0)).then(a.line.cmp(&b.line)));
    Ok(d)
}

/// A part of a PDF page that holds no requirement, such as the title block: the page (from 1), and its upper left and lower right corner in parts of the page.
pub struct Area {
    pub page: usize,
    pub corners: [f64; 4],
}

impl Area {
    fn holds(&self, page: usize, x: f64, y: f64) -> bool {
        let [a, b, c, d] = self.corners;
        self.page == page && a <= x && x <= c && b <= y && y <= d
    }
}

/// A name of a geometric tolerance as it is known here.
pub fn frame_name(s: &str) -> Option<&'static str> {
    FRAMES.iter().find(|f| f.1 == s).map(|f| f.1)
}

/// The words of a PDF drawing as requirements. A PDF does not say which words are sizes, so every piece of text outside of the areas is one: a size where it reads as one, and a note where not.
/// A small number, or one with a datum letter behind it, may be the zone of a tolerance frame: it is left open and never taken for a size with the general tolerance. `line` is the page.
pub fn from_pdf(pages: &[crate::pdf::Page], out: &[Area], mm: f64) -> Drawing {
    let mut d = Drawing { items: vec![], closed: BTreeMap::new(), other: BTreeMap::new(), tall: 0., mm };
    for (n, p) in pages.iter().enumerate() {
        if p.unread > 0 {
            *d.closed.entry("pieces of text whose letters are not told, stamps or typed boxes".into()).or_default() += p.unread;
        }
        if p.pictures > 0 {
            *d.closed.entry("pictures".into()).or_default() += p.pictures;
        }
        let letter = |t: &str| t.len() == 1 && t.starts_with(|c: char| c.is_ascii_uppercase());
        for c in &p.cells {
            if out.iter().any(|a| a.holds(n + 1, c.x / p.size.0.max(1.), 1. - c.y / p.size.1.max(1.))) {
                continue;
            }
            // The letter of a datum, or of a zone at the edge of the sheet.
            if letter(&c.text) {
                continue;
            }
            d.tall = d.tall.max(c.size);
            let text = c.text.replace(['Ø', 'ø', '∅'], "⌀");
            let kind = if front(text.trim_start_matches('(')).is_some_and(|f| f.1.trim_start().starts_with('°')) { What::Angle } else { What::Length };
            let datum = p.cells.iter().any(|o| letter(&o.text) && (o.y - c.y).abs() < 0.5 * c.size && o.x > c.x && o.x - c.end < 4. * c.size);
            let item = |what: What, need: Need, nominal: Option<f64>, times: usize| Item { what, need, nominal, times, text: text.clone(), at: (c.x, c.y), line: n + 1 };
            d.items.push(match said(&text, kind) {
                None => item(What::Note, Need::Words, None, 1),
                Some((times, what, v, need)) => {
                    let unit = if what == What::Angle { 1. } else { mm };
                    let zone = what != What::Angle && need == Need::Bare && (v * mm <= 0.5 || datum);
                    let need = match need { Need::Limits(a, b) => Need::Limits(a * unit, b * unit), _ if zone => Need::Open, o => o };
                    item(what, need, Some(v * unit), times)
                }
            });
        }
    }
    if d.tall <= 0. {
        d.tall = 8.;
    }
    d.items.sort_by(|a, b| a.line.cmp(&b.line).then(b.at.1.total_cmp(&a.at.1)).then(a.at.0.total_cmp(&b.at.0)));
    d
}

/// A numbered ring beside each item of a PDF, where no words and no other ring stand, with a line to the item.
pub fn pdf_balloons(bytes: &[u8], pages: &[crate::pdf::Page], d: &Drawing) -> Result<Vec<u8>, String> {
    let mut stamps: Vec<crate::pdf::Stamp> = vec![];
    // Page, left, low, right, high.
    let mut taken: Vec<(usize, [f64; 4])> = pages.iter().enumerate().flat_map(|(n, p)| p.cells.iter().map(move |c| (n + 1, [c.x, c.y - 0.2 * c.size, c.end, c.y + c.size]))).collect();
    for (k, i) in d.items.iter().enumerate() {
        let Some(p) = i.line.checked_sub(1).and_then(|n| pages.get(n)) else { return Err("an item stands on no page.".into()) };
        let Some(c) = p.cells.iter().find(|c| (c.x, c.y) == i.at) else { return Err("an item stands on no words.".into()) };
        let size = c.size.clamp(6., 12.);
        let r = 1.1 * size;
        let mid = c.y + 0.36 * c.size;
        let gap = 0.9 * size + r;
        let mut spots: Vec<(f64, f64)> = vec![];
        for far in [1., 2., 3.5, 5.] {
            let g = gap * far;
            spots.extend([(c.x - g, mid), (c.x + r, mid + g + 0.5 * c.size), (c.end + g, mid), (c.x + r, mid - g - 0.5 * c.size), (c.x - g, mid + g), (c.end + g, mid + g), (c.x - g, mid - g), (c.end + g, mid - g)]);
        }
        let room = |s: &(f64, f64)| [s.0 - r - 1., s.1 - r - 1., s.0 + r + 1., s.1 + r + 1.];
        let fits = |s: &&(f64, f64)| {
            let b = room(*s);
            b[0] > 0. && b[1] > 0. && b[2] < p.size.0 && b[3] < p.size.1 && !taken.iter().any(|(n, o)| *n == i.line && b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3])
        };
        let at = *spots.iter().find(fits).ok_or_else(|| format!("there is no room for the balloon {} beside \"{}\".", k + 1, i.text))?;
        taken.push((i.line, room(&at)));
        // The line ends at the nearest place on the edge of the words.
        let to = (at.0.clamp(c.x, c.end), at.1.clamp(c.y, c.y + 0.72 * c.size));
        stamps.push(crate::pdf::Stamp { page: i.line - 1, at, size, text: (k + 1).to_string(), ring: Some(r), leader: Some(to) });
    }
    crate::pdf::stamp(bytes, &stamps)
}

/// The drawing with a numbered circle beside each item, on a layer of their own.
pub fn balloons(text: &str, d: &Drawing) -> Result<String, String> {
    let all = pairs(text)?;
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut next = all.iter().filter(|p| p.1 == 5 || p.1 == 105).filter_map(|p| u64::from_str_radix(&p.2, 16).ok()).max().unwrap_or(0) + 1;
    // Files since AutoCAD 2000 name the class of each entity and number it.
    let modern = all.iter().any(|p| p.1 == 100);
    let mut handle = || { next += 1; format!("{:X}", next - 1) };
    let mut out: Vec<(i32, String)> = vec![];
    let mut table = String::new();
    let mut put = false;
    let mut in_entities = false;
    let has = all.windows(2).any(|w| w[0].2 == "LAYER" && w[1].2 == "BALLOONS");
    for (k, p) in all.iter().enumerate() {
        if p.1 == 0 && p.2 == "TABLE" {
            table = all.get(k + 1).map_or(String::new(), |n| n.2.clone());
        }
        if p.1 == 0 && p.2 == "ENDTAB" && table == "LAYER" && !has {
            out.push((0, "LAYER".into()));
            if modern {
                out.extend([(5, handle()), (100, "AcDbSymbolTableRecord".into()), (100, "AcDbLayerTableRecord".into())]);
            }
            out.extend([(2, "BALLOONS".into()), (70, "0".into()), (62, "1".into()), (6, "CONTINUOUS".into())]);
        }
        if p.1 == 2 && p.2 == "ENTITIES" && k > 0 && all[k - 1].2 == "SECTION" {
            in_entities = true;
        }
        if p.1 == 0 && p.2 == "ENDSEC" && in_entities && !put {
            put = true;
            let r = 1.6 * d.tall;
            for (n, i) in d.items.iter().enumerate() {
                let label = (n + 1).to_string();
                let (x, y) = (i.at.0, i.at.1 + 2. * d.tall + r);
                out.push((0, "CIRCLE".into()));
                if modern {
                    out.extend([(5, handle()), (100, "AcDbEntity".into())]);
                }
                out.push((8, "BALLOONS".into()));
                if modern {
                    out.push((100, "AcDbCircle".into()));
                }
                out.extend([(10, format!("{x:.6}")), (20, format!("{y:.6}")), (30, "0.0".into()), (40, format!("{r:.6}"))]);
                out.push((0, "TEXT".into()));
                if modern {
                    out.extend([(5, handle()), (100, "AcDbEntity".into())]);
                }
                out.push((8, "BALLOONS".into()));
                if modern {
                    out.push((100, "AcDbText".into()));
                }
                // Digits are about 0.8 as wide as they are high.
                let left = x - 0.4 * d.tall * label.len() as f64;
                out.extend([(10, format!("{left:.6}")), (20, format!("{:.6}", y - d.tall / 2.)), (30, "0.0".into()), (40, format!("{:.6}", d.tall)), (1, label)]);
                if modern {
                    out.push((100, "AcDbText".into()));
                }
            }
        }
        out.push((p.1, p.2.clone()));
    }
    // The next free number of the file.
    if let Some(k) = out.iter().position(|p| p.0 == 9 && p.1 == "$HANDSEED") {
        let free = handle();
        if let Some(v) = out.get_mut(k + 1) {
            v.1 = free;
        }
    }
    Ok(out.iter().map(|p| format!("{}{end}{}{end}", p.0, p.1)).collect())
}
