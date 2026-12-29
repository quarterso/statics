//! Which bearing of a list that the person gives holds a load, and why the others do not. `statics bearing --list FILE`.
//!
//! The list is a table (comma, semicolon or tab) with one bearing in a row: name, bore, C, C0, limiting speed, and the factors of
//! the maker: e, X, Y for the life and X0, Y0 for the static load. Nothing of a maker is in Statics for this: every number is the
//! person's, and Statics says so. The file ends with the line `end of the list`, so that a cut file is known as cut.
//!
//! Life is ISO 281, L10 = (C / P)^a, 90 % of bearings reach it. P = X1·Fr + Y1·Fa when Fa / Fr is not over e, else X·Fr + Y·Fa.
//! X1 and Y1 are 1 and 0 when the list has none; a spherical or self-aligning bearing has others, and without its Y1 it is not checked. The static
//! load is P0 = X0·Fr + Y0·Fa but at least Fr (ISO 76), and C0 / P0 has to reach the factor that was asked for.

use quarter_units::{read, Kind};
use serde_json::json;

use crate::csv;
use crate::tab;
use crate::sheet::Check;
use crate::sums::number;

pub const END: &str = "end of the list";
/// As in `bearings`: a bearing this near to a limit is not told to hold.
const ROOM: f64 = 0.01;
/// What a choice does not say.
pub const OPEN: &str = "Life is L10 at 90 %: nine of ten bearings reach it. Not checked: lubrication, dirt and wear particles, misalignment and tilt, a hot bearing, shaft and housing fits, shocks, and whether e, X, Y, X0 and Y0 are the right ones for the bearing and its load. They are taken from the file as written.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Holds,
    DoesNot,
    NotChecked,
}

/// One row of the list, worked out for a need.
#[derive(Debug, Clone)]
pub struct Listed {
    /// The line of the file where the row began.
    pub line: usize,
    pub name: String,
    pub bore: Option<f64>,
    /// The ratings in N, the static factors, and whether it is a roller bearing: what a sheet needs of the row.
    pub c: Option<f64>,
    pub c0: Option<f64>,
    pub x0: Option<f64>,
    pub y0: Option<f64>,
    pub roller: bool,
    pub say: Say,
    pub ratio: Option<f64>,
    pub e: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// The factors that count when Fa / Fr is not over e.
    pub x1: f64,
    pub y1: f64,
    pub p: Option<f64>,
    /// In hours.
    pub life: Option<f64>,
    pub still: Option<f64>,
    /// Why it does not hold, and why it could not be judged.
    pub why: Vec<String>,
    pub unsure: Vec<String>,
}

pub struct Table {
    pub rows: Vec<Listed>,
    /// Rows left out for their bore: name and line.
    pub other_bore: Vec<(String, usize)>,
}

const COLUMNS: [(&str, &[&str]); 15] = [
    ("name", &["name"]),
    ("bore", &["bore"]),
    ("c", &["c"]),
    ("c0", &["c0"]),
    ("speed", &["speed", "limitingspeed", "limit"]),
    ("e", &["e"]),
    ("x", &["x"]),
    ("y", &["y"]),
    ("x0", &["x0"]),
    ("y0", &["y0"]),
    ("type", &["type"]),
    ("from", &["fac0from", "fac0min"]),
    ("to", &["fac0to", "fac0max"]),
    ("x1", &["x1"]),
    ("y1", &["y1"]),
];
const NEEDED: [&str; 10] = ["name", "bore", "c", "c0", "speed", "e", "x", "y", "x0", "y0"];

/// A cell: nothing when it is blank, a number in SI units, or what is wrong with it.
fn cell(text: &str, kind: Kind, plain: &str) -> Result<Option<f64>, String> {
    if text.trim().is_empty() { return Ok(None) }
    match read(text, kind, plain) {
        Ok(v) if v.is_finite() => Ok(Some(v)),
        Ok(_) => Err(format!("\"{}\" is not a number", text.trim())),
        Err(e) => Err(format!("\"{}\": {e}", text.trim())),
    }
}

/// The units that headings carry, "C (kN)", by column.
pub type Units = Vec<Option<String>>;

/// The table of a file, or why it is refused.
pub fn parse(text: &str) -> Result<(Vec<usize>, Units, Vec<csv::Record>), String> {
    // A line that begins with # is a note. It stays as an empty line, so that the line numbers are those of the file.
    let clean: String = text.strip_prefix('\u{feff}').unwrap_or(text).lines().map(|l| if l.trim_start().starts_with('#') { "" } else { l }).collect::<Vec<_>>().join("\n");
    if clean.trim().is_empty() { return Err("the list is empty.".into()) }
    let mut rows = csv::parse(&clean).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let Some(last) = rows.pop() else { return Err("the list is empty.".into()) };
    if last.fields.len() != 1 || !last.fields[0].trim().eq_ignore_ascii_case(END) {
        return Err(format!("the list does not end with the line \"{END}\", so it may be cut."));
    }
    if rows.is_empty() { return Err("the list has no header line.".into()) }
    let head = rows.remove(0);
    let mut at = vec![usize::MAX; COLUMNS.len()];
    let mut has: Units = vec![None; COLUMNS.len()];
    for (n, h) in head.fields.iter().enumerate() {
        let find = |h: &str| COLUMNS.iter().position(|(_, names)| names.contains(&tab::key(h).as_str()));
        let kinds = |k: usize| -> &'static [Kind] { match COLUMNS[k].0 { "bore" => &[Kind::LENGTH], "c" | "c0" => &[Kind::FORCE], "speed" => &[Kind::RATE], _ => &[] } };
        let with = || tab::split(h).and_then(|(name, unit)| find(name).filter(|k| !kinds(*k).is_empty()).map(|k| (k, unit)));
        let Some((k, unit)) = find(h).map(|k| (k, "")).or_else(with) else { return Err(format!("the column \"{}\" is not known. Known: name, bore, C, C0, limiting speed, e, X, Y, X0, Y0, type, Fa/C0 from, Fa/C0 to.", h.trim())) };
        if at[k] != usize::MAX { return Err(format!("the column \"{}\" is there twice.", COLUMNS[k].0)) }
        at[k] = n;
        if !unit.is_empty() { has[k] = tab::unit_of(h.trim(), unit, kinds(k))? }
    }
    if let Some(m) = NEEDED.iter().find(|n| at[COLUMNS.iter().position(|c| c.0 == **n).unwrap()] == usize::MAX) { return Err(format!("the column \"{m}\" is missing.")) }
    if rows.is_empty() { return Err("the list has a header and no bearing.".into()) }
    let mut seen: Vec<(&str, usize)> = vec![];
    for r in &rows {
        let n = r.fields.get(at[0]).map_or("", |s| s.trim());
        if n.is_empty() { continue }
        if let Some(o) = seen.iter().find(|s| s.0.eq_ignore_ascii_case(n)) { return Err(format!("\"{n}\" is on line {} and on line {}. Each bearing has to be there once.", o.1, r.line)) }
        seen.push((n, r.line));
    }
    Ok((at, has, rows))
}

/// Every bearing of the file against the need of the person.
pub fn table(need: &crate::bearings::Need, text: &str) -> Result<Table, String> {
    let (at, units, rows) = parse(text)?;
    let mut out = Table { rows: vec![], other_bore: vec![] };
    for r in &rows {
        let got = work(need, &at, &units, r);
        match got {
            Ok(l) => out.rows.push(l),
            Err(name) => out.other_bore.push((name, r.line)),
        }
    }
    Ok(out)
}

/// Err with the name when the bore is not the one that was asked for.
fn work(need: &crate::bearings::Need, at: &[usize], units: &Units, r: &csv::Record) -> Result<Listed, String> {
    let get = |k: &str| COLUMNS.iter().position(|c| c.0 == k).and_then(|i| r.fields.get(at[i])).map_or("", |s| s.as_str());
    let unit = |k: &str, plain: &'static str| COLUMNS.iter().position(|c| c.0 == k).and_then(|i| units[i].clone()).unwrap_or(plain.into());
    let name = get("name").trim().to_string();
    let mut l = Listed { line: r.line, name: if name.is_empty() { format!("(line {})", r.line) } else { name.clone() }, bore: None, c: None, c0: None, x0: None, y0: None, roller: false, say: Say::NotChecked, ratio: None, e: None, x: None, y: None, x1: 1., y1: 0., p: None, life: None, still: None, why: vec![], unsure: vec![] };
    let want = |l: &mut Listed, what: &str, v: Result<Option<f64>, String>| -> Option<f64> {
        match v {
            Ok(Some(v)) => Some(v),
            Ok(None) => {
                l.unsure.push(format!("{what} is blank"));
                None
            }
            Err(e) => {
                l.unsure.push(format!("{what}: {e}"));
                None
            }
        }
    };
    let cells = at.iter().filter(|a| **a != usize::MAX).count();
    if r.fields.len() != cells {
        // A row that is short or long may be cut or shifted: no cell of it is trusted.
        l.unsure.push(format!("the row has {} cells, and the header has {}, so no number of it is used", r.fields.len(), cells));
        return Ok(l);
    }
    if name.is_empty() { l.unsure.push("the name is blank".into()) }
    let above = |l: &mut Listed, what: &str, v: Option<f64>| v.filter(|v| *v > 0.).or_else(|| {
        if !l.unsure.iter().any(|u| u.starts_with(what)) { l.unsure.push(format!("{what} has to be more than 0")) }
        None
    });
    let bore = want(&mut l, "the bore", cell(get("bore"), Kind::LENGTH, &unit("bore", "mm")).map(|v| v.map(|v| v * 1e3)));
    let bore = above(&mut l, "the bore", bore);
    l.bore = bore;
    if let (Some(b), Some(a)) = (bore, need.bore) {
        if (a - b).abs() >= 1e-6 { return Err(l.name) }
    }
    let c = want(&mut l, "C", cell(get("c"), Kind::FORCE, &unit("c", "N")));
    let c = above(&mut l, "C", c);
    let c0 = want(&mut l, "C0", cell(get("c0"), Kind::FORCE, &unit("c0", "N")));
    let c0 = above(&mut l, "C0", c0);
    (l.c, l.c0) = (c, c0);
    let top = want(&mut l, "the limiting speed", cell(get("speed"), Kind::RATE, &unit("speed", "rpm")).map(|v| v.map(|v| v * 60.)));
    let top = above(&mut l, "the limiting speed", top);
    let kind = get("type").trim().to_lowercase();
    let a = match kind.as_str() {
        "" | "ball" => 3.,
        "roller" => {
            l.roller = true;
            10. / 3.
        }
        other => {
            l.unsure.push(format!("the type \"{other}\" is not ball or roller"));
            3.
        }
    };
    // The speed.
    if let Some(top) = top {
        if need.turns * 60. > top { l.why.push(format!("its limiting speed is {} rpm", number(top))) }
    }
    let (fr, fa) = (need.fr, need.fa);
    // The load. Without an axial load no factor is needed: P = P0 = Fr.
    let (mut p, mut p0) = (Some(fr), Some(fr));
    if fa > 0. {
        let range = |l: &mut Listed, k: &str| match cell(get(k), Kind::NUMBER, "") {
            Ok(v) => v,
            Err(e) => {
                l.unsure.push(format!("Fa/C0 {k}: {e}"));
                None
            }
        };
        let (from, to) = (range(&mut l, "from"), range(&mut l, "to"));
        if let Some(c0) = c0 {
            let r = fa / c0;
            // The factors of a catalog go by Fa / C0. One row is one set of them, so it answers only where the person says it holds.
            if from.is_some_and(|f| r < f) || to.is_some_and(|t| r > t) {
                l.unsure.push(format!("Fa/C0 is {} here, and the factors of the row are for {} to {}", number(r), from.map_or("0".to_string(), number), to.map_or("any".to_string(), number)));
                p = None;
                p0 = None;
            }
        }
        let factor = |l: &mut Listed, what: &str, k: &str, lo: f64, hi: f64| -> Option<f64> {
            match cell(get(k), Kind::NUMBER, "") {
                Ok(Some(v)) if v >= lo && v <= hi => Some(v),
                Ok(Some(v)) => {
                    l.unsure.push(format!("{what} is {}, which is out of range", number(v)));
                    None
                }
                Ok(None) => {
                    l.unsure.push(format!("{what} is blank"));
                    None
                }
                Err(e) => {
                    l.unsure.push(format!("{what}: {e}"));
                    None
                }
            }
        };
        let (e, x, y) = (factor(&mut l, "e", "e", 1e-6, 10.), factor(&mut l, "X", "x", 1e-6, 1.), factor(&mut l, "Y", "y", 1e-6, 10.));
        (l.e, l.x, l.y) = (e, x, y);
        // Under e: 1 and 0 for most bearings. A blank cell is that; a cell that cannot be read is not.
        let under = |l: &mut Listed, what: &str, k: &str, lo: f64, hi: f64| -> Option<Option<f64>> {
            match cell(get(k), Kind::NUMBER, "") {
                Ok(None) => Some(None),
                Ok(Some(v)) if v >= lo && v <= hi => Some(Some(v)),
                Ok(Some(v)) => {
                    l.unsure.push(format!("{what} is {}, which is out of range", number(v)));
                    None
                }
                Err(e) => {
                    l.unsure.push(format!("{what}: {e}"));
                    None
                }
            }
        };
        let (x1, y1) = (under(&mut l, "X1", "x1", 0.5, 1.), under(&mut l, "Y1", "y1", 0., 10.));
        if let (Some(x1), Some(y1)) = (x1, y1) {
            (l.x1, l.y1) = (x1.unwrap_or(1.), y1.unwrap_or(0.));
        }
        // X of 0.55 to 0.75 with Y of about 1 / e is the mark of self-aligning, spherical, double row and paired bearings, which carry
        // Y1·Fa under e too.
        let needs = y1 == Some(None) && x.is_some_and(|x| (0.55..=0.75).contains(&x)) && y.zip(e).is_some_and(|(y, e)| (0.9..=1.1).contains(&(y * e)));
        let read = x1.is_some() && y1.is_some();
        l.ratio = Some(if fr > 0. { fa / fr } else { f64::INFINITY });
        p = match (e, x, y, p) {
            (Some(e), ..) if fr > 0. && fa / fr <= e && x.is_some() && y.is_some() && p.is_some() => {
                if needs {
                    l.unsure.push("Fa/Fr is not over e, and the factors are those of a spherical, self-aligning or double row bearing, whose load has a part of Fa there too: give X1 and Y1".into());
                    None
                } else {
                    read.then(|| (l.x1 * fr + l.y1 * fa).max(fr))
                }
            }
            (Some(_), Some(x), Some(y), Some(_)) => {
                let sum = x * fr + y * fa;
                // Factors of one row meet at e: X + Y·e is about 1. A load well under the radial one is a wrong factor, never a rest.
                if sum < 0.95 * fr {
                    l.unsure.push(format!("X·Fr + Y·Fa is {} N, less than the radial load alone, so e, X and Y do not belong together", number(sum)));
                    None
                } else {
                    Some(sum.max(fr))
                }
            }
            _ => None,
        };
        let (x0, y0) = (factor(&mut l, "X0", "x0", 0., 2.), factor(&mut l, "Y0", "y0", 1e-6, 5.));
        (l.x0, l.y0) = (x0, y0);
        p0 = match (x0, y0, p0) {
            (Some(x0), Some(y0), Some(_)) => Some(fr.max(x0 * fr + y0 * fa)),
            _ => None,
        };
    }
    l.p = p;
    // The static load.
    if let (Some(c0), Some(p0)) = (c0, p0) {
        let s = c0 / p0;
        l.still = Some(s);
        let asked = need.still.max(1.);
        if s < asked * (1. + ROOM) { l.why.push(if s >= asked { format!("its static safety factor is {}, less than 1 % over the {} that is asked, which is too near", number(s), number(asked)) } else { format!("its static safety factor is {}, and {} is asked", number(s), number(asked)) }) }
    } else if fa > 0. {
        l.unsure.push("the static load was not checked".into());
    }
    // The life.
    if let (Some(c), Some(p)) = (c, p) {
        if p > c / 2. {
            l.unsure.push("the load is above half of C, where the life of ISO 281 is not valid".into());
        } else {
            let life = (c / p).powf(a) * 1e6 / need.turns / 3600.;
            l.life = Some(life);
            let asked = need.life / 3600.;
            if life < asked * (1. + ROOM) { l.why.push(if life >= asked { format!("its life is {} h, less than 1 % over the {} h that is asked, which is too near", number(life), number(asked)) } else { format!("its life is {} h, and {} h is asked", number(life), number(asked)) }) }
        }
    }
    l.say = if !l.why.is_empty() { Say::DoesNot } else if !l.unsure.is_empty() { Say::NotChecked } else { Say::Holds };
    Ok(l)
}

impl Listed {
    pub fn says(&self) -> String {
        let facts = [self.bore.map(|b| format!("bore {} mm", number(b))), self.life.map(|v| format!("L10h {} h", number(v))), self.still.map(|s| format!("C0/P0 {}", number(s)))];
        facts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    /// Puts it into the boxes of a bearing calculation, with the factors that count for this load: 1 and 0 when Fa / Fr is not
    /// over e. A number that the row does not have empties its box, so that none of another bearing is left there.
    pub fn fill(&self, c: &mut Check, list: &str) {
        let force = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v} N"));
        let plain = |v: Option<f64>| v.map_or(String::new(), |v| v.to_string());
        let radial = self.e.zip(self.ratio).is_none_or(|(e, r)| r <= e);
        let (x, y) = if radial { (Some(self.x1), Some(self.y1)) } else { (self.x, self.y) };
        c.given.extend([("type", if self.roller { "1" } else { "0" }.to_string()), ("by", "1".into()), ("c", force(self.c)), ("c0", force(self.c0)), ("x", plain(x)), ("y", plain(y)), ("x0", plain(self.x0)), ("y0", plain(self.y0))]);
        c.name = format!("Bearing {}", self.name);
        c.why = format!("C, C0, X, Y, X0 and Y0: {list}, line {}, as the person entered them", self.line);
    }
}

/// What it prints, and the exit code: 5 when some hold (as a bearing is never all checked here), 5 when some could not be judged
/// and none holds, 3 when none holds and each was judged.
pub fn told(t: &Table, js: bool, file: &str) -> (String, i32) {
    let holds = t.rows.iter().filter(|l| l.say == Say::Holds).count();
    let unsure = t.rows.iter().filter(|l| l.say == Say::NotChecked).count();
    let code = if holds == 0 && unsure == 0 { 3 } else { 5 };
    let result = format!("{holds} of {} bearings in {file} hold, {unsure} could not be judged", t.rows.len());
    if js {
        let rows: Vec<_> = t.rows.iter().map(|l| json!({"bearing": l.name, "line": l.line, "answer": match l.say { Say::Holds => "holds", Say::DoesNot => "does not hold", Say::NotChecked => "not checked" }, "bore_mm": l.bore, "fa_over_fr": l.ratio.filter(|r| r.is_finite()), "e": l.e, "x": l.x, "y": l.y, "p_n": l.p, "life_h": l.life, "static": l.still, "why": l.why, "not_checked": l.unsure})).collect();
        let other: Vec<_> = t.other_bore.iter().map(|(n, line)| json!({"bearing": n, "line": line})).collect();
        return (format!("{:#}\n", json!({"result": result, "bearings": rows, "other_bore": other, "not_checked": OPEN, "exit": code})), code);
    }
    let mut out = format!("{result}.\n");
    let mut line = |l: &Listed| {
        let load = match (l.ratio, l.e) {
            (Some(r), Some(e)) => format!("Fa/Fr {} against e {}, ", if r.is_finite() { number(r) } else { "(no radial load)".into() }, number(e)),
            _ => String::new(),
        };
        let facts = [l.p.map(|p| format!("P {} N", number(p))), l.life.map(|v| format!("L10h {} h", number(v))), l.still.map(|s| format!("C0/P0 {}", number(s)))].into_iter().flatten().collect::<Vec<_>>().join(", ");
        match l.say {
            Say::Holds => format!("  holds       {:<10}{load}{facts}\n", l.name),
            Say::DoesNot => format!("  does not    {:<10}{}{}\n", l.name, l.why.join(", and "), if l.unsure.is_empty() { String::new() } else { format!(". Also not checked: {}", l.unsure.join(", and ")) }),
            Say::NotChecked => format!("  not checked {:<10}{}\n", l.name, l.unsure.join(", and ")),
        }
    };
    for s in [Say::Holds, Say::NotChecked, Say::DoesNot] {
        t.rows.iter().filter(|l| l.say == s).for_each(|l| out += &line(l));
    }
    if !t.other_bore.is_empty() {
        out += &format!("  left out, other bore: {}\n", t.other_bore.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
    }
    (out + &format!("{OPEN}\n"), code)
}
