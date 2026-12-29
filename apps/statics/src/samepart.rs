//! Whether a part is still the one that a sheet was made for, when its file is not the same byte for byte.
//!
//! A program that exports a STEP file again writes another time stamp in its header. So the file is held against the old one
//! without its HEADER section first: when all the rest is equal, it is the same part, and the sheet stands. Else the sizes that
//! Statics reads are held against the ones that the sheet kept, and what moved is named with its old and new value.
//!
//! That only says more. A sheet whose part has other data stays Not checked until a person has looked at it, also when all the
//! sizes agree: something that is not compared can have changed.

use quarter_report::{sha256, Cell, Table};
use quarter_solid::Hole;
use quarter_units::{read, Kind};

use crate::sheet::{fields, Now, Seen, Sheet};
use crate::sums::Ask;

/// How the words begin that say so. A note of the part is known by them.
const AGAIN: &str = "The same part, exported again.";
/// A sheet is a page to read. A part with more round places than this keeps none of them.
const MOST_ROUNDS: usize = 200;
/// More than this are not listed in one sentence. The page and the JSON have them all.
const MOST_NAMED: usize = 8;
/// Two volumes or areas that are nearer than this part of them are the same.
const NEAR: f64 = 1e-4;

/// A round hole, or a round outside such as the step of a shaft, in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub hole: bool,
    pub across: f64,
    pub long: f64,
    /// The middle of it.
    pub at: [f64; 3],
}

/// What Statics reads of a part, as far as it is kept in a sheet. Lengths in mm. Nothing where it could not be read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measures {
    /// The SHA-256 of the file that they were read from. For any other file they say nothing.
    pub of: String,
    /// The SHA-256 of all of a STEP file but its HEADER section.
    pub data: Option<String>,
    pub sides: Option<[f64; 3]>,
    pub volume: Option<f64>,
    pub area: Option<f64>,
    /// The faces that a STEP file names.
    pub faces: Option<usize>,
    pub bodies: Option<usize>,
    pub rounds: Option<Vec<Round>>,
}

/// One size that is not what it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moved {
    pub what: String,
    pub before: String,
    pub after: String,
    /// The old value in mm, when it is a length that a calculation can have as an input.
    pub old: Option<f64>,
    /// The inputs of the sheet that have the old value: "1 Arm, Length".
    pub entered: Vec<String>,
}

/// The sizes of two files of a part beside each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub moved: Vec<Moved>,
    /// What was held against each other.
    pub compared: Vec<&'static str>,
    /// What one of the two does not have.
    pub open: Vec<&'static str>,
    /// Lengths that are nearer than this are the same, in mm.
    pub room: f64,
    /// Both are STEP files whose data sections are known, and differ.
    pub data: bool,
}

// ---------- the file without its header

/// Signs that stand between two words, so that a space beside one says nothing.
const BETWEEN: &[u8] = b"(),;=";

/// The next statement of a STEP file up to its semicolon, without comments, and without the spaces that say nothing. Texts in
/// quotes stay as they are. Nothing at the end of the file, and nothing when a text or a comment does not end.
///
/// In the `data` a comment with a # stays too: the reader of the shape looks for "#1 =", also inside a comment.
fn statement(b: &[u8], at: &mut usize, data: bool) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = vec![];
    let mut space = false;
    while *at < b.len() {
        let c = b[*at];
        if c.is_ascii_whitespace() {
            (space, *at) = (true, *at + 1);
            continue;
        }
        if b[*at..].starts_with(b"/*") {
            let long = b[*at + 2..].windows(2).position(|w| w == b"*/")?;
            let comment = &b[*at..*at + long + 4];
            if data && comment.contains(&b'#') {
                out.extend_from_slice(comment);
            }
            (space, *at) = (true, *at + long + 4);
            continue;
        }
        if space && !BETWEEN.contains(&c) && out.last().is_some_and(|l| !BETWEEN.contains(l)) {
            out.push(b' ');
        }
        space = false;
        if c == b'\'' || c == b'"' {
            let long = b[*at + 1..].iter().position(|x| *x == c)?;
            out.extend_from_slice(&b[*at..*at + long + 2]);
            *at += long + 2;
            continue;
        }
        out.push(c);
        *at += 1;
        if c == b';' {
            return Some(out);
        }
    }
    None
}

/// The SHA-256 of a STEP file without its HEADER section, and how many faces it names. Nothing when it is not built as a
/// STEP file is, and then it is only the same when every byte is.
pub fn without_header(bytes: &[u8]) -> Option<(String, usize)> {
    let b = if bytes.starts_with(b"\xef\xbb\xbf") { &bytes[3..] } else { bytes };
    let mut at = 0;
    if statement(b, &mut at, false)?.as_slice() != b"ISO-10303-21;" || statement(b, &mut at, false)?.as_slice() != b"HEADER;" {
        return None;
    }
    loop {
        let s = statement(b, &mut at, false)?;
        if s.as_slice() == b"ENDSEC;" {
            break;
        }
        // A header without its end would take the data along, and then any two parts are the same.
        if s.starts_with(b"#") || s.starts_with(b"DATA;") || s.starts_with(b"DATA(") {
            return None;
        }
    }
    let mut all: Vec<u8> = vec![];
    let (mut faces, mut ended) = (0, false);
    loop {
        let from = at;
        let Some(s) = statement(b, &mut at, true) else {
            // Only an empty rest is the end of the file.
            if !b[from..].iter().all(|c| c.is_ascii_whitespace()) {
                return None;
            }
            break;
        };
        if let Some(n) = s.iter().position(|c| *c == b'=') {
            faces += usize::from(s[n + 1..].starts_with(b"ADVANCED_FACE(") || s[n + 1..].starts_with(b"FACE_SURFACE("));
        }
        ended = s.as_slice() == b"END-ISO-10303-21;";
        all.extend_from_slice(&s);
    }
    ended.then(|| (sha256(&all), faces))
}

// ---------- the sizes in a sheet

/// No more digits than asked for, and none that say nothing.
fn plain(x: f64, digits: usize) -> String {
    let t = format!("{x:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { t.as_str() };
    if t == "-0" { "0".to_string() } else { t.to_string() }
}

/// A length with three digits: one that moved by more than the reading accuracy never looks the same.
fn mm(x: f64) -> String {
    format!("{} mm", plain(x, 3))
}

fn place(p: &[f64; 3]) -> String {
    format!("({}) mm", p.map(|x| plain(x, 3)).join(", "))
}

fn large(v: f64, unit: &str) -> String {
    let digits = if v < 10. { 5 } else if v < 1000. { 3 } else if v < 1e5 { 1 } else { 0 };
    format!("{} {unit}", plain(v, digits))
}

fn numbers(v: &str) -> Result<Vec<f64>, String> {
    v.split('|').map(|t| t.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| "enter numbers with | between them.".to_string())).collect()
}

fn one(v: &str) -> Result<Option<f64>, String> {
    if v.is_empty() {
        return Ok(None);
    }
    let n = numbers(v)?;
    let [x] = n[..] else { return Err("enter one number.".into()) };
    Ok(Some(x))
}

fn count(v: &str) -> Result<Option<usize>, String> {
    if v.is_empty() {
        return Ok(None);
    }
    v.parse::<usize>().map(Some).map_err(|_| "enter a whole number.".to_string())
}

/// The round places of a part to keep, or nothing when they are too many.
pub fn rounds(all: &[(bool, Hole)]) -> Option<Vec<Round>> {
    (all.len() <= MOST_ROUNDS).then(|| all.iter().map(|(hole, h)| Round { hole: *hole, across: h.across, long: h.long, at: h.at }).collect())
}

impl Measures {
    /// What the text of the file says, without its shape: only a STEP file has a header that can be left out.
    pub fn of_file(name: &str, bytes: &[u8]) -> Measures {
        let name = name.to_lowercase();
        let step = [".step", ".stp", ".p21"].iter().any(|e| name.ends_with(e));
        let (data, faces) = if step { without_header(bytes).map_or((None, None), |(d, n)| (Some(d), Some(n))) } else { (None, None) };
        Measures { data, faces, ..Measures::default() }
    }

    /// The lines of a sheet for them, each with its name and its value.
    pub fn lines(&self) -> Vec<(String, String)> {
        let length = |x: &f64| plain(*x, 4);
        // More digits than a length has: the volume of a very small part is a small number, and has to agree within 0.01 %.
        let value = |v: Option<f64>| v.map_or(String::new(), |v| plain(v, 6));
        let whole = |v: Option<usize>| v.map_or(String::new(), |v| v.to_string());
        let mut out: Vec<(String, String)> = vec![
            ("SHA-256 of the file that the sizes below were read from [part measured]".into(), self.of.clone()),
            ("SHA-256 of that STEP file without its header [part data]".into(), self.data.clone().unwrap_or_default()),
            ("Outer sizes of the part in mm: x | y | z [part sides]".into(), self.sides.map_or(String::new(), |s| s.iter().map(length).collect::<Vec<_>>().join(" | "))),
            ("Volume of the part in mm³ [part volume]".into(), value(self.volume)),
            ("Surface area of the part in mm² [part area]".into(), value(self.area)),
            ("Number of faces in the file [part faces]".into(), whole(self.faces)),
            ("Number of bodies [part bodies]".into(), whole(self.bodies)),
            ("Round holes and round outsides are listed, yes or no [part rounds]".into(), String::from(if self.rounds.is_some() { "yes" } else { "no" })),
        ];
        for (i, r) in self.rounds.iter().flatten().enumerate() {
            let n = i + 1;
            let v: Vec<String> = [&r.across, &r.long].into_iter().chain(&r.at).map(length).collect();
            out.push((format!("Round {n} in mm: hole or outside | diameter | length | x | y | z of its middle [part round {n}]"), format!("{} | {}", if r.hole { "hole" } else { "outside" }, v.join(" | "))));
        }
        out
    }

    /// Reads one of these lines, by the name in its brackets.
    pub fn take(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key {
            "part measured" => self.of = v.to_lowercase(),
            "part data" => self.data = if v.is_empty() { None } else { Some(v.to_lowercase()) },
            "part sides" => {
                self.sides = if v.is_empty() {
                    None
                } else {
                    let n = numbers(v)?;
                    let [x, y, z] = n[..] else { return Err("the outer sizes are three numbers: x | y | z.".into()) };
                    Some([x, y, z])
                };
            }
            "part volume" => self.volume = one(v)?,
            "part area" => self.area = one(v)?,
            "part faces" => self.faces = count(v)?,
            "part bodies" => self.bodies = count(v)?,
            "part rounds" => self.rounds = match v { "yes" => Some(vec![]), "no" => None, _ => return Err("enter yes or no.".into()) },
            _ => {
                let n = key.strip_prefix("part round ").and_then(|n| n.parse::<usize>().ok()).ok_or_else(|| "this key is not recognized.".to_string())?;
                let all = self.rounds.as_mut().ok_or_else(|| "the line before it says that no round holes are listed.".to_string())?;
                if n != all.len() + 1 || n > MOST_ROUNDS {
                    return Err(format!("round places must be numbered 1, 2, 3 … in order, and there can be at most {MOST_ROUNDS}."));
                }
                let (word, rest) = v.split_once('|').ok_or_else(|| "enter hole or outside, and five numbers.".to_string())?;
                let hole = match word.trim() { "hole" => true, "outside" => false, _ => return Err("enter hole or outside first.".into()) };
                let n = numbers(rest)?;
                let [across, long, x, y, z] = n[..] else { return Err("a round place has five numbers: diameter | length | x | y | z.".into()) };
                all.push(Round { hole, across, long, at: [x, y, z] });
            }
        }
        Ok(())
    }
}

// ---------- the old sizes and the new ones

fn apart(a: &Round, b: &Round) -> f64 {
    a.at.iter().zip(&b.at).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
}

/// Which of the new round places is each of the old ones: the one that is the same, else the one at the same place, else the
/// nearest one of the same diameter.
fn pairs(old: &[Round], new: &[Round], room: f64) -> Vec<Option<usize>> {
    let same_width = |a: &Round, b: &Round| (a.across - b.across).abs() <= room;
    let same_place = |a: &Round, b: &Round| apart(a, b) <= room;
    let (mut to, mut taken) = (vec![None; old.len()], vec![false; new.len()]);
    for rule in 0..3 {
        loop {
            let mut best: Option<(f64, usize, usize)> = None;
            for (i, a) in old.iter().enumerate().filter(|x| to[x.0].is_none()) {
                for (j, b) in new.iter().enumerate().filter(|x| !taken[x.0]) {
                    let fits = a.hole == b.hole && match rule { 0 => same_width(a, b) && same_place(a, b), 1 => same_place(a, b), _ => same_width(a, b) };
                    let far = apart(a, b);
                    if fits && best.is_none_or(|x| far < x.0) {
                        best = Some((far, i, j));
                    }
                }
            }
            let Some((_, i, j)) = best else { break };
            (to[i], taken[j]) = (Some(j), true);
        }
    }
    to
}

fn round_changes(old: &[Round], new: &[Round], room: f64) -> Vec<Moved> {
    let name = |r: &Round| format!("{} {}", if r.hole { "Round hole" } else { "Round outside" }, mm(r.across));
    let to = pairs(old, new, room);
    let mut out = vec![];
    for (a, j) in old.iter().zip(&to) {
        let Some(b) = j.map(|j| &new[j]) else {
            out.push(Moved { what: format!("{} at {}", name(a), place(&a.at)), before: "there".into(), after: "gone".into(), old: Some(a.across), ..Moved::default() });
            continue;
        };
        if (a.across - b.across).abs() > room {
            out.push(Moved { what: format!("{} at {}, diameter", if a.hole { "Round hole" } else { "Round outside" }, place(&a.at)), before: mm(a.across), after: mm(b.across), old: Some(a.across), ..Moved::default() });
        }
        if (a.long - b.long).abs() > room {
            out.push(Moved { what: format!("{} at {}, length", name(a), place(&a.at)), before: mm(a.long), after: mm(b.long), old: Some(a.long), ..Moved::default() });
        }
        if apart(a, b) > room {
            out.push(Moved { what: format!("{}, middle", name(a)), before: place(&a.at), after: place(&b.at), ..Moved::default() });
        }
    }
    for (_, b) in new.iter().enumerate().filter(|x| !to.contains(&Some(x.0))) {
        out.push(Moved { what: format!("{} at {}", name(b), place(&b.at)), before: "not there".into(), after: "there".into(), ..Moved::default() });
    }
    out
}

/// What is not the same in two readings of a part.
pub fn compare(old: &Measures, new: &Measures) -> Change {
    let across = |m: &Measures| m.sides.map_or(0., |s| s.iter().map(|x| x * x).sum::<f64>().sqrt());
    // A curve is read as straight pieces that are up to a forty thousandth of the part beside it, on both sides.
    let room = (across(old).max(across(new)) * 5e-5).max(5e-3);
    let mut c = Change { room, data: old.data.is_some() && new.data.is_some() && old.data != new.data, ..Change::default() };
    if let (Some(a), Some(b)) = (old.sides, new.sides) {
        c.compared.push("outer sizes");
        for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
            if (a[k] - b[k]).abs() > room {
                c.moved.push(Moved { what: format!("Outer size along {axis}"), before: mm(a[k]), after: mm(b[k]), old: Some(a[k]), ..Moved::default() });
            }
        }
    } else {
        c.open.push("outer sizes");
    }
    if let (Some(a), Some(b)) = (&old.rounds, &new.rounds) {
        c.compared.push("round holes and round outsides with their diameter, length and place");
        c.moved.extend(round_changes(a, b, room));
    } else {
        c.open.push("round holes and round outsides");
    }
    for (what, name, unit, a, b) in [("volume", "Volume", "mm³", old.volume, new.volume), ("surface area", "Surface area", "mm²", old.area, new.area)] {
        let (Some(a), Some(b)) = (a, b) else {
            c.open.push(what);
            continue;
        };
        c.compared.push(what);
        if (a - b).abs() > a.abs().max(b.abs()) * NEAR {
            c.moved.push(Moved { what: name.into(), before: large(a, unit), after: large(b, unit), ..Moved::default() });
        }
    }
    for (what, name, a, b) in [("number of faces", "Number of faces", old.faces, new.faces), ("number of bodies", "Number of bodies", old.bodies, new.bodies)] {
        let (Some(a), Some(b)) = (a, b) else {
            c.open.push(what);
            continue;
        };
        c.compared.push(what);
        if a != b {
            c.moved.push(Moved { what: name.into(), before: a.to_string(), after: b.to_string(), ..Moved::default() });
        }
    }
    c
}

impl Change {
    /// In sentences, for the reason why the sheet is not checked.
    pub fn told(&self) -> String {
        let mut out: Vec<String> = vec![];
        if self.compared.is_empty() {
            out.push("None of its sizes could be compared.".into());
        } else if self.moved.is_empty() {
            out.push(format!("The sizes that Statics reads agree within its reading accuracy of {}, and 0.01 % for volume and area. Compared: {}.", mm(self.room), self.compared.join(", ")));
            out.push(format!("But the {} is not the same, so something that is not compared can have changed. A person has to look at the part.", if self.data { "DATA section of the file" } else { "file" }));
        } else {
            let one = |m: &Moved| format!("{} from {} to {}{}", m.what, m.before, m.after, if m.entered.is_empty() { String::new() } else { format!(" (the old value is an input of calculation {})", m.entered.join(" and of calculation ")) });
            let named: Vec<String> = self.moved.iter().take(MOST_NAMED).map(one).collect();
            let more = self.moved.len() - named.len();
            out.push(format!("What moved: {}{}.", named.join("; "), if more > 0 { format!("; and {more} more") } else { String::new() }));
            if self.moved.iter().all(|m| m.entered.is_empty()) {
                out.push("No calculation of this sheet has one of the old values as an input.".into());
            }
            out.push("The sheet does not say where each of its dimensions is from, so check them all.".into());
        }
        if !self.open.is_empty() && !self.compared.is_empty() {
            out.push(format!("Not compared: {}.", self.open.join(", ")));
        }
        out.join(" ")
    }
}

// ---------- the sheet

impl Sheet {
    /// The sizes that it kept, when they are of the file that it was made for.
    pub fn sizes(&self) -> Option<&Measures> {
        let p = self.part.as_ref()?;
        self.measures.as_ref().filter(|m| !p.sha256.is_empty() && m.of == p.sha256)
    }

    /// The part as it was read, held against the sheet: the same file, the same part exported again, or another one.
    pub fn stand(&self, seen: Seen) -> Now {
        let mut seen = seen;
        seen.notes.retain(|n| !n.starts_with(AGAIN));
        let Some(p) = &self.part else { return Now::Changed(seen) };
        if seen.sha256.eq_ignore_ascii_case(&p.sha256) {
            return Now::Same(seen);
        }
        let then = self.sizes().and_then(|m| m.data.clone());
        let is = seen.measures.as_ref().and_then(|m| m.data.clone());
        if then.is_none() || then != is {
            return Now::Changed(seen);
        }
        seen.notes.push(format!("{AGAIN} Without its header, {} is equal to the file that the sheet was made for, so the results stand. SHA-256 then: {}. SHA-256 now: {}.", p.file, p.sha256, seen.sha256));
        Now::Same(seen)
    }

    /// Takes the sizes of its part into the sheet, so that a later change can be named. Only from the file that it was made for.
    pub fn keep_sizes(&mut self, now: &Now) -> Result<(), String> {
        let Some(p) = &self.part else { return Err("The sheet names no part, so there are no sizes to keep.".into()) };
        match now {
            Now::Same(s) if s.sha256.eq_ignore_ascii_case(&p.sha256) => {
                let m = s.measures.clone().ok_or_else(|| format!("Statics reads no sizes from {}, so there are none to keep. A sheet can keep the sizes of a STEP or a mesh file.", p.file))?;
                self.measures = Some(m);
                Ok(())
            }
            // The same part, exported again: only a sheet that has its sizes already is told so.
            Now::Same(_) => Ok(()),
            Now::Not(why) => Err(why.clone()),
            Now::Changed(_) | Now::None => Err(format!("{} is not the file that the sheet was made for, so its sizes were not kept. Check the dimensions first.", p.file)),
        }
    }

    /// The inputs that have this length, by the calculation and the name of the box.
    fn entered(&self, old: f64, room: f64) -> Vec<String> {
        // A person types what was shown, with two digits.
        let near = |v: f64| (v - old).abs() <= room + 5e-3;
        let (mut out, units) = (vec![], self.stated());
        for (n, c) in self.checks.iter().enumerate() {
            if c.is_stack() {
                let rows = c.chain.iter().filter(|r| crate::stack::mm_of(&r.nominal).is_ok_and(near) && !self.nothing_for(&units, Some(n), "size", &r.nominal, "mm"));
                out.extend(rows.map(|r| format!("{}, size \"{}\"", self.label(n), r.name.trim())));
                continue;
            }
            let given = |id: &str| c.value(id);
            for f in fields(c.sum(), &given) {
                let Ask::Number { kind: Kind::LENGTH, unit, .. } = f.ask else { continue };
                if read(&c.value(f.id), Kind::LENGTH, unit).is_ok_and(|v| near(v * 1e3)) && !self.nothing_for(&units, Some(n), f.id, &c.value(f.id), unit) {
                    out.push(format!("{}, {}", self.label(n), f.name));
                }
            }
        }
        out
    }

    /// What is not the same in a part that has changed. Nothing when the sheet kept no sizes.
    pub fn part_change(&self, now: &Now) -> Option<Change> {
        let Now::Changed(seen) = now else { return None };
        let mut c = compare(self.sizes()?, seen.measures.as_ref()?);
        for m in &mut c.moved {
            m.entered = m.old.map(|v| self.entered(v, c.room)).unwrap_or_default();
        }
        Some(c)
    }

    /// The same as a table of the report.
    pub fn moved_table(&self, now: &Now) -> Option<Table> {
        let c = self.part_change(now).filter(|c| !c.moved.is_empty())?;
        let rows = c.moved.into_iter().map(|m| {
            let inputs = if m.entered.is_empty() { "none".to_string() } else { m.entered.join("; ") };
            vec![Cell::from(m.what), Cell::from(m.before), Cell::from(m.after), Cell::from(inputs)]
        }).collect();
        Some(Table { title: "What moved in the part".into(), head: ["Size", "Then", "Now", "Inputs with the old value"].map(String::from).into(), rows })
    }

    /// How the part stands, for another program. Nothing when the sheet names none.
    pub fn part_json(&self, now: &Now) -> Option<serde_json::Value> {
        use serde_json::json;
        let p = self.part.as_ref()?;
        let state = match now {
            Now::Same(_) if now.exported_again().is_some() => "exported again",
            Now::Same(_) => "same file",
            Now::Changed(_) => "changed",
            Now::Not(_) | Now::None => "not read",
        };
        let c = self.part_change(now).unwrap_or_default();
        let moved: Vec<_> = c.moved.iter().map(|m| json!({"what": m.what, "before": m.before, "after": m.after, "entered_in": m.entered})).collect();
        let why = now.exported_again().map(String::from).or_else(|| self.against(now));
        Some(json!({"file": p.file, "state": state, "sha256_then": p.sha256, "sha256_now": now.seen().map(|s| s.sha256.clone()), "sizes_kept": self.sizes().is_some(), "moved": moved, "compared": c.compared, "not_compared": c.open, "why": why}))
    }
}

impl Now {
    /// The words for a part that was only exported again.
    pub fn exported_again(&self) -> Option<&str> {
        let Now::Same(s) = self else { return None };
        s.notes.iter().find(|n| n.starts_with(AGAIN)).map(|n| n.as_str())
    }
}
