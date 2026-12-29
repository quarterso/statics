//! Row 188: fatigue life under a spectrum, from the person's own S-N curve: `statics life CURVE.sn HISTORY.csv|--table BLOCKS.csv
//! --mean goodman|gerber|morrow|swt|none --scatter J (--unit MPa | --factor F) [--blocks B] [--column NAME|N] [--whole] [--json]`.
//!
//! The curve is a file (`Statics S-N curve 1` ... `end of the S-N curve`) with the unit of stress, either points (`point = 1000 | 400`
//! or only `1000 | 400`: cycles | stress amplitude, joined as a straight line in log-log) or one Basquin line S = A·N^b with the range of cycles where it holds. The
//! curve is for a fully reversed load (mean 0). The mean stress rule is named by the person:
//!   none     S_eq = S_a
//!   goodman  S_eq = S_a / (1 - S_m / S_u) for S_m > 0 (S_u from the file, never assumed); a mean of 0 or below is not helped (S_eq = S_a)
//!   gerber   S_eq = S_a / (1 - (S_m / S_u)^2) for S_m > 0 (S_u from the file, never assumed)
//!   morrow   S_eq = S_a / (1 - S_m / S_f) for S_m > 0 (S_f, the true fracture strength, from the line `fracture = ...` of the file, never assumed)
//!   swt      S_eq = sqrt(S_max · S_a), S_max = S_m + S_a; with S_max <= 0 the cycle does no damage (the rule of Smith, Watson and Topper)
//! The cycles come from the rainflow count of the history (see `rainflow`) or from a typed table of blocks (amplitude, mean, count).
//! A life in blocks means that the history comes again and again, so it is counted as one that repeats: from its highest point round
//! to its highest point. Counted once from end to end, the swing from its last value to its first one, and the halves left over, would
//! be missing, and the life too long. A cycle whose peak is over the ultimate strength is not a fatigue cycle and is not judged.
//! Damage is Miner's sum D = Σ n / N, one block of the history is D, the life is 1 / D blocks, and the part holds when
//! D · scatter · blocks <= 1. A cycle above the curve or below its lowest point is outside it: it is not extrapolated, and the answer
//! is Not checked unless the damage that is known already fails it. D is then only a floor and no life is given, as the cycles that were
//! left out can be nearly all of the damage. With a FAIL the most that the life can be is said. Below the lowest point counts as no damage only when the file
//! says `below = no damage`. The standards behind the rules (ASTM E1049, the Basquin and Goodman forms of any fatigue textbook) were
//! not opened. A history with blank values, a hole in its time or one value for a quarter of its points and more is Not checked: a
//! peak may be missing from it. So is one whose highest or lowest value is held flat as at the end of the range of a gauge (see
//! `rainflow::clipped`): the peaks that were cut do the most damage, so what is counted is a floor. A FAIL on it stands. The same goes for a history without its
//! closing line, which may be cut off, unless a person states with `--whole` that it is whole. The least history is 3 points: a choice of Statics, a history of two points is one half cycle and says nothing.

use quarter_units::{number, read, typed, units, Kind};
use serde_json::json;

use crate::{rainflow, tab};

pub const HEADER: &str = "Statics S-N curve 1";
pub const END: &str = "end of the S-N curve";
pub const BLOCKS_END: &str = "end of the blocks";
/// A history of fewer points than this is not judged.
pub const LEAST_POINTS: usize = 3;
const TOL: f64 = 1e-12;
/// So many different cycles outside the curve are named in the text. The JSON has all of them.
const NAMED: usize = 10;
/// The usage of `statics life`.
pub const USAGE: &str = "usage: statics life CURVE.sn HISTORY.csv|--table BLOCKS.csv --mean goodman|gerber|morrow|swt|none --scatter J (--unit MPa | --factor F) [--blocks B] [--column NAME|N] [--whole] [--json]\n";
/// The curve of the help and of the guide.
pub const EXAMPLE: &str = "\
Statics S-N curve 1
title = my curve
unit = MPa
ultimate = 600 MPa
point = 1000 | 400
point = 1000000 | 150
below = no damage
end of the S-N curve
";

fn help() -> String {
    format!("{USAGE}
Fatigue life under a recorded load, by Miner's rule and your own S-N curve. An example of CURVE.sn, with cycles | stress amplitude:

{EXAMPLE}
{}
statics life curve.sn history.csv --mean goodman --scatter 3 --factor 60

--unit is the unit of the values when they are stresses. --factor is the stress for one unit of the history, in the unit of the curve.
Exit codes: 0 passed, 2 refused, 3 failed, 5 not checked.
", rainflow::FILE_HELP)
}
/// One value in this many points in a row and more may be a channel that stuck, when it is a quarter of the history too.
const STUCK: usize = 16;

/// The longest run of one value in a row, when it is long enough to be a channel that stuck: the value and how many points. A
/// load that goes in steps has long runs too, so it has to be twenty times as long as the usual run.
fn stuck(values: &[f64]) -> Option<(f64, usize)> {
    let mut runs: Vec<(f64, usize)> = vec![];
    for v in values {
        match runs.last_mut() {
            Some(r) if r.0 == *v => r.1 += 1,
            _ => runs.push((*v, 1)),
        }
    }
    let mut lengths: Vec<usize> = runs.iter().map(|r| r.1).collect();
    lengths.sort_unstable();
    let usual = lengths.get(lengths.len() / 2).copied()?;
    let longest = runs.iter().copied().max_by_key(|r| r.1)?;
    (runs.len() > 1 && longest.1 >= STUCK && 4 * longest.1 >= values.len() && longest.1 >= 20 * usual).then_some(longest)
}

#[derive(Debug, Clone)]
pub enum Shape {
    /// Cycles and stress amplitude in Pa, the cycles going up and the stress going down.
    Points(Vec<(f64, f64)>),
    /// S = a·N^b, a in Pa, b below 0, valid for cycles from to.
    Basquin { a: f64, b: f64, from: f64, to: f64 },
}

#[derive(Debug, Clone)]
pub struct Curve {
    pub title: String,
    pub unit: String,
    pub to_pa: f64,
    pub shape: Shape,
    pub ultimate: Option<f64>,
    pub fracture: Option<f64>,
    pub below_ok: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    None,
    Goodman,
    Gerber,
    Morrow,
    Swt,
}

impl Rule {
    fn word(self) -> &'static str {
        match self { Rule::None => "none (the amplitude is used as it is)", Rule::Goodman => "Goodman", Rule::Gerber => "Gerber", Rule::Morrow => "Morrow", Rule::Swt => "Smith-Watson-Topper" }
    }
}

fn once(slot: &mut Option<String>, n: usize, name: &str, v: &str) -> Result<(), String> {
    if slot.replace(v.to_string()).is_some() { Err(format!("line {n}: {name} is there twice.")) } else { Ok(()) }
}

fn plain(n: usize, name: &str, s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s.is_empty() { return Err(format!("line {n}: the {name} is blank. A blank is not 0.")) }
    typed::number(s).ok_or_else(|| format!("line {n}: the {name} \"{s}\" is not a number."))
}

pub fn parse_curve(text: &str) -> Result<Curve, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
    let Some(first) = lines.first() else { return Err("the curve file is empty.".into()) };
    if first.1 != HEADER { return Err(format!("line {}: this is not an S-N curve file. It has to begin with the line \"{HEADER}\".", first.0)) }
    if lines.len() < 2 || lines[lines.len() - 1].1 != END { return Err(format!("add the line \"{END}\" at the end of the curve file. Without it the file may be cut.")) }
    let (mut title, mut unit, mut ult, mut below, mut frac) = (None, None, None, None, None);
    let (mut pts, mut bas): (Vec<(usize, String)>, Vec<(usize, String)>) = (vec![], vec![]);
    for (n, l) in &lines[1..lines.len() - 1] {
        let Some(at) = l.find([':', '=']) else {
            // A line of the table as it stands in a report, "1000 | 400": cycles and stress amplitude.
            if l.contains('|') {
                pts.push((*n, l.to_string()));
                continue;
            }
            return Err(format!("line {n}: \"{l}\" is not understood. Known lines: title, unit, ultimate, fracture, below, point, basquin. A point is written as cycles | stress amplitude, such as: point = 1000 | 400"));
        };
        let key = l[..at].split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let val = l[at + 1..].trim();
        match key.as_str() {
            "title" => once(&mut title, *n, "the title", val)?,
            "unit" => once(&mut unit, *n, "the unit", val)?,
            "ultimate" => once(&mut ult, *n, "the ultimate strength", val)?,
            "fracture" => once(&mut frac, *n, "the fracture strength", val)?,
            "below" => once(&mut below, *n, "the line below", val)?,
            "point" => pts.push((*n, val.to_string())),
            "basquin" => bas.push((*n, val.to_string())),
            _ => return Err(format!("line {n}: \"{key}\" is not known. Known lines: title, unit, ultimate, fracture, below, point, basquin.")),
        }
    }
    let unit = unit.ok_or("the line \"unit = MPa\" is missing. Nothing is taken for the unit of stress.")?;
    let to_pa = match units(&unit) {
        Some((f, k)) if k == Kind::PRESSURE => f,
        _ => return Err(format!("the unit \"{unit}\" is not a unit of stress (MPa, ksi, psi ...).")),
    };
    let ultimate: Option<f64> = match &ult {
        Some(u) => {
            let v = read(u, Kind::PRESSURE, &unit).map_err(|e| format!("the ultimate strength: {e}"))?;
            if v <= 0. { return Err("the ultimate strength has to be more than 0.".into()) }
            Some(v)
        }
        None => None,
    };
    let fracture: Option<f64> = match &frac {
        Some(u) => {
            let v = read(u, Kind::PRESSURE, &unit).map_err(|e| format!("the fracture strength: {e}"))?;
            if v <= 0. { return Err("the fracture strength has to be more than 0.".into()) }
            Some(v)
        }
        None => None,
    };
    let below_ok = match below.as_deref().map(|b| b.to_lowercase()) {
        None => false,
        Some(b) if b == "no damage" => true,
        Some(b) => return Err(format!("below = {b}: the only value known is \"no damage\". Leave the line out when a cycle below the curve should not be passed.")),
    };
    if !pts.is_empty() && !bas.is_empty() { return Err("the curve has points and a Basquin line. Give one of them.".into()) }
    let shape = if !bas.is_empty() {
        if bas.len() > 1 { return Err(format!("line {}: more than one Basquin line.", bas[1].0)) }
        let (n, v) = &bas[0];
        let f: Vec<&str> = v.split('|').map(str::trim).collect();
        if f.len() != 4 { return Err(format!("line {n}: a Basquin line has four fields: A | b | cycles from | cycles to.")) }
        let a = plain(*n, "A", f[0])?;
        let b = plain(*n, "b", f[1])?;
        let (from, to) = (plain(*n, "first cycle count", f[2])?, plain(*n, "last cycle count", f[3])?);
        if a <= 0. { return Err(format!("line {n}: A has to be more than 0.")) }
        if b >= 0. { return Err(format!("line {n}: b has to be below 0: the stress falls as the cycles rise.")) }
        if from <= 0. || to <= from { return Err(format!("line {n}: the range of cycles has to begin above 0 and end above its beginning.")) }
        Shape::Basquin { a: a * to_pa, b, from, to }
    } else {
        if pts.len() < 2 { return Err("the curve needs at least two points, or a Basquin line.".into()) }
        let mut v: Vec<(f64, f64)> = vec![];
        for (n, p) in &pts {
            let f: Vec<&str> = p.split('|').map(str::trim).collect();
            if f.len() != 2 { return Err(format!("line {n}: a point has two fields: cycles | stress amplitude.")) }
            let (c, s) = (plain(*n, "cycles", f[0])?, plain(*n, "stress", f[1])?);
            if c <= 0. || s <= 0. { return Err(format!("line {n}: cycles and stress have to be more than 0.")) }
            if let Some(last) = v.last() {
                if c <= last.0 { return Err(format!("line {n}: the cycles have to rise from point to point.")) }
                if s * to_pa >= last.1 { return Err(format!("line {n}: the stress has to fall as the cycles rise. A flat part is said with \"below = no damage\" after the last point.")) }
            }
            v.push((c, s * to_pa));
        }
        Shape::Points(v)
    };
    Ok(Curve { title: title.unwrap_or_default(), unit, to_pa, shape, ultimate, fracture, below_ok })
}

/// What a stress amplitude does to the curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Life {
    Cycles(f64),
    Above,
    Below,
}

impl Curve {
    pub fn cycles_at(&self, s: f64) -> Life {
        match &self.shape {
            Shape::Points(p) => {
                if s > p[0].1 * (1. + TOL) { return Life::Above }
                if s < p[p.len() - 1].1 * (1. - TOL) { return Life::Below }
                let k = (0..p.len() - 1).find(|k| s <= p[*k].1 * (1. + TOL) && s >= p[*k + 1].1 * (1. - TOL)).unwrap_or(p.len() - 2);
                let ((n1, s1), (n2, s2)) = (p[k], p[k + 1]);
                let t = (s1.ln() - s.ln()) / (s1.ln() - s2.ln());
                Life::Cycles((n1.ln() + t * (n2.ln() - n1.ln())).exp())
            }
            Shape::Basquin { a, b, from, to } => {
                let n = (s / a).powf(1. / b);
                if !(n >= *from * (1. - TOL)) { Life::Above } else if n > *to * (1. + TOL) { Life::Below } else { Life::Cycles(n) }
            }
        }
    }
}

enum Equiv {
    Value(f64),
    Nothing,
    Beyond,
}

fn equivalent(rule: Rule, ult: Option<f64>, fracture: Option<f64>, sa: f64, sm: f64) -> Equiv {
    match rule {
        Rule::None => Equiv::Value(sa),
        Rule::Goodman => match ult {
            Some(u) if sm > 0. => if sm >= u { Equiv::Beyond } else { Equiv::Value(sa / (1. - sm / u)) },
            _ => Equiv::Value(sa),
        },
        Rule::Gerber => match ult {
            Some(u) if sm > 0. => if sm >= u { Equiv::Beyond } else { Equiv::Value(sa / (1. - (sm / u).powi(2))) },
            _ => Equiv::Value(sa),
        },
        Rule::Morrow => match fracture {
            Some(f) if sm > 0. => if sm >= f { Equiv::Beyond } else { Equiv::Value(sa / (1. - sm / f)) },
            _ => Equiv::Value(sa),
        },
        Rule::Swt => { let max = sm + sa; if max <= 0. { Equiv::Nothing } else { Equiv::Value((max * sa).sqrt()) } }
    }
}

/// One group of cycles: stress amplitude and mean in Pa and the count.
#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub amp: f64,
    pub mean: f64,
    pub count: f64,
}

pub struct Outcome {
    pub damage: f64,
    pub above: Vec<(Block, String)>,
    pub below: Vec<Block>,
    pub nothing: f64,
}

pub fn damage(curve: &Curve, rule: Rule, blocks: &[Block]) -> Outcome {
    let mut o = Outcome { damage: 0., above: vec![], below: vec![], nothing: 0. };
    for b in blocks {
        if curve.ultimate.is_some_and(|u| b.mean + b.amp > u * (1. + TOL)) {
            o.above.push((*b, "its highest stress is over the ultimate strength".into()));
            continue;
        }
        match equivalent(rule, curve.ultimate, curve.fracture, b.amp, b.mean) {
            Equiv::Nothing => o.nothing += b.count,
            Equiv::Beyond => o.above.push((*b, "the mean stress is at or over the ultimate strength".into())),
            Equiv::Value(s) => match curve.cycles_at(s) {
                Life::Cycles(n) => o.damage += b.count / n,
                Life::Above => o.above.push((*b, format!("its equivalent amplitude {} {} is above the curve", number(s / curve.to_pa), curve.unit))),
                Life::Below => if curve.below_ok { o.nothing += b.count } else { o.below.push(*b) },
            },
        }
    }
    o
}

/// The blocks of a typed table: amplitude, mean, count, in the unit that was given.
pub fn parse_blocks(text: &str, to_pa: f64) -> Result<Vec<Block>, String> {
    let cols: [(&str, &[&str]); 3] = [("amplitude", &["amplitude", "stressamplitude"]), ("mean", &["mean", "meanstress"]), ("count", &["count", "cycles", "n"])];
    let t = tab::read(text, BLOCKS_END, "table of blocks", &cols)?;
    for (k, c) in cols.iter().enumerate() { if t.at[k].is_none() { return Err(format!("the column \"{}\" is missing.", c.0)) } }
    if t.rows.is_empty() { return Err("the table of blocks has a heading and no block.".into()) }
    let mut out = vec![];
    for r in &t.rows {
        let mut v = [0.; 3];
        for (k, c) in cols.iter().enumerate() {
            let s = t.cell(r, k);
            if s.is_empty() { return Err(format!("line {}: the {} is blank. A blank is not 0.", r.line, c.0)) }
            v[k] = typed::number(s).ok_or_else(|| format!("line {}: the {} \"{s}\" is not a number.", r.line, c.0))?;
        }
        if v[0] <= 0. { return Err(format!("line {}: the amplitude has to be more than 0.", r.line)) }
        if v[2] <= 0. { return Err(format!("line {}: the count has to be more than 0.", r.line)) }
        out.push(Block { amp: v[0] * to_pa, mean: v[1] * to_pa, count: v[2] });
    }
    Ok(out)
}

/// The history as one that repeats: from its highest point, over its end and its beginning, back to its highest point.
pub fn repeating(values: &[f64]) -> Vec<f64> {
    let Some(top) = (0..values.len()).max_by(|a, b| values[*a].total_cmp(&values[*b])) else { return vec![] };
    let mut v = values[top..].to_vec();
    v.extend_from_slice(&values[..=top]);
    v
}

/// The cycles outside the curve that read the same, as one with their number. The highest stress is the first.
fn alike(above: &[(Block, String)], to_pa: f64) -> Vec<(Block, String)> {
    let mut at = std::collections::HashMap::new();
    let mut out: Vec<(Block, String)> = vec![];
    for (b, why) in above {
        let n = *at.entry((number(b.amp / to_pa), number(b.mean / to_pa), why.as_str())).or_insert(out.len());
        match out.get_mut(n) { Some(o) => o.0.count += b.count, None => out.push((*b, why.clone())) }
    }
    out.sort_by(|a, b| (b.0.amp + b.0.mean).total_cmp(&(a.0.amp + a.0.mean)));
    out
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = USAGE;
    if crate::job::asks_help(args) { return (help(), String::new(), 0) }
    let (mut files, mut table, mut mean, mut scatter, mut unit, mut factor, mut blocks_wanted) = (vec![], None, None, None, None, None, None);
    let (mut column, mut js, mut whole, mut stated) = (None, false, false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| -> Result<String, String> { it.next().cloned().ok_or_else(|| format!("{name} needs a value.\n{usage}")) };
        let r: Result<(), String> = (|| {
            match a.as_str() {
                "--json" => js = true,
                "--whole" => whole = true,
                "--table" => table = Some(value("--table")?),
                "--mean" => mean = Some(value("--mean")?),
                "--scatter" => scatter = Some(value("--scatter")?),
                "--unit" => unit = Some(value("--unit")?),
                "--factor" => factor = Some(value("--factor")?),
                "--blocks" => blocks_wanted = Some(value("--blocks")?),
                "--column" => column = Some(value("--column")?),
                f if !f.starts_with("--") => files.push(f.to_string()),
                _ => return Err(usage.to_string()),
            }
            Ok(())
        })();
        if let Err(e) = r { return bad(e) }
    }
    let want = if table.is_some() { 1 } else { 2 };
    if files.len() != want { return bad(format!("{}.\n{usage}", if table.is_some() { "one curve file and --table, and no history file" } else { "a curve file and a history file are needed" })) }
    if table.is_some() && whole { return bad(format!("--whole is for a history file. Close the table of blocks with the line \"{BLOCKS_END}\".")) }
    let rule = match mean.as_deref() {
        Some("none") => Rule::None,
        Some("goodman") => Rule::Goodman,
        Some("gerber") => Rule::Gerber,
        Some("morrow") => Rule::Morrow,
        Some("swt") => Rule::Swt,
        Some(m) => return bad(format!("--mean {m} is not known. Name goodman, gerber, morrow, swt or none.\n{usage}")),
        None => return bad(format!("the mean stress rule is not named. Say --mean goodman, gerber, morrow, swt or none: nothing is chosen for you.\n{usage}")),
    };
    let number_of = |s: &Option<String>, name: &str| -> Result<Option<f64>, String> {
        match s { None => Ok(None), Some(s) => typed::number(s).filter(|v| *v > 0.).map(Some).ok_or_else(|| format!("{name} has to be a number above 0, not \"{s}\".")) }
    };
    let scatter = match number_of(&scatter, "--scatter") { Ok(Some(v)) if v >= 1. => v, Ok(Some(_)) => return bad("--scatter is a factor of 1 or more.".into()), Ok(None) => return bad(format!("the scatter factor that is wanted is not given. Say --scatter J, for example 3.\n{usage}")), Err(e) => return bad(e) };
    let wanted = match number_of(&blocks_wanted, "--blocks") { Ok(v) => v.unwrap_or(1.), Err(e) => return bad(e) };
    let factor = match number_of(&factor, "--factor") { Ok(v) => v, Err(e) => return bad(e) };
    let (curve_file, curve) = {
        let f = &files[0];
        let text = match quarter_report::read_file(f, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{f}: {e}")) };
        match parse_curve(&text) { Ok(c) => (f.clone(), c), Err(e) => return bad(format!("{f}: {e}")) }
    };
    if rule == Rule::Goodman && curve.ultimate.is_none() { return bad(format!("{curve_file}: the Goodman rule needs the ultimate strength, and the curve file has no line \"ultimate = ...\". None is assumed.")) }
    if rule == Rule::Gerber && curve.ultimate.is_none() { return bad(format!("{curve_file}: the Gerber rule needs the ultimate strength, and the curve file has no line \"ultimate = ...\". None is assumed.")) }
    if rule == Rule::Morrow && curve.fracture.is_none() { return bad(format!("{curve_file}: the Morrow rule needs the true fracture strength, and the curve file has no line \"fracture = ...\". None is assumed.")) }
    // The stress that one unit of the history or the table stands for, in Pa.
    let (scale, scale_word) = match (&unit, factor) {
        (Some(_), Some(_)) => return bad(format!("--unit and --factor are both given. Give one.\n{usage}")),
        (None, None) => return bad(format!("the history has no stress unit. Say --unit MPa when it is in stress, or --factor F with the stress in {} for one unit of the history.\n{usage}", curve.unit)),
        (Some(u), None) => match units(u) { Some((f, k)) if k == Kind::PRESSURE => (f, format!("in {u}")), _ => return bad(format!("--unit {u} is not a unit of stress.")) },
        (None, Some(f)) => (f * curve.to_pa, format!("times {} to get stress in {}", number(f), curve.unit)),
    };
    let mut blocks: Vec<Block> = vec![];
    let points: usize;
    let source: String;
    // What the history lacks: a peak in it would add damage, so what is counted is a floor.
    let mut lacks: Vec<String> = vec![];
    // What a person has to look at, and what changes no answer.
    let mut look: Vec<String> = vec![];
    if let Some(t) = &table {
        let text = match quarter_report::read_file(t, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{t}: {e}")) };
        blocks = match parse_blocks(&text, scale) { Ok(b) => b, Err(e) => return bad(format!("{t}: {e}")) };
        points = blocks.len();
        source = format!("a typed table of {} blocks", blocks.len());
    } else {
        let f = &files[1];
        let text = match quarter_report::read_file(f, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{f}: {e}")) };
        let h = match rainflow::history(&text, column.as_deref(), whole) { Ok(h) => h, Err(e) => return bad(format!("{f}: {e}")) };
        // 80 ksi read as 80 MPa is a stress seven times too small.
        if let Some(why) = h.named.as_deref().zip(unit.as_deref()).and_then(|(n, u)| rainflow::other_unit(n, u, scale)) { return bad(format!("{f}: {why}")) }
        let (cut, rests) = rainflow::flat_words(&h);
        let rainflow::History { values, empty, hole, unclosed, stated: said, .. } = h;
        points = values.len();
        stated = said;
        lacks.extend(unclosed);
        if let Some(line) = empty.first() { lacks.push(format!("{} value{} of the history {} blank, the first in line {line}, so what the part carried then is not known. Nothing was counted.", empty.len(), if empty.len() == 1 { "" } else { "s" }, if empty.len() == 1 { "is" } else { "are" })) }
        lacks.extend(hole);
        lacks.extend(cut);
        look = rests;
        if let Some((v, n)) = stuck(&values) { lacks.push(format!("{n} of {} points in a row have the same value, {}. A channel that stuck reads like that, and what the part carried then is not known. If the load really stood still, leave the repeats out of the file: a load that stays makes no cycle.", values.len(), number(v))) }
        // Over a blank value a count would make cycles that did not happen.
        if values.len() >= LEAST_POINTS && empty.is_empty() {
            let c = rainflow::count(&repeating(&values), rainflow::Residue::Half);
            if c.cycles.iter().any(|x| !x.range.is_finite() || !x.mean.is_finite()) { return bad(format!("{f}: the values are too large: a range is not a number.")) }
            blocks = c.cycles.iter().map(|x| Block { amp: x.range / 2. * scale, mean: x.mean * scale, count: x.count }).collect();
        }
        source = format!("the rainflow count of a history of {} points that repeats", values.len());
    }
    if blocks.iter().any(|b| !b.amp.is_finite() || !b.mean.is_finite()) { return bad("the stresses are too large: a value is not a number.".into()) }
    let blank = lacks.iter().any(|l| l.ends_with("Nothing was counted."));
    let mut open: Vec<String> = lacks;
    let o = damage(&curve, rule, &blocks);
    if table.is_none() && points < LEAST_POINTS { open.push(format!("The history has {points} point{}. Fewer than {LEAST_POINTS} points are not judged (a choice of Statics): one rise or fall is one half cycle and says nothing about a life.", if points == 1 { "" } else { "s" })) }
    else if blocks.is_empty() && !blank { open.push("The history has no cycle to count.".into()) }
    let limit = 1. / (scatter * wanted);
    let failed = o.damage > limit * (1. + TOL);
    let above = alike(&o.above, curve.to_pa);
    for (b, why) in above.iter().take(NAMED) { open.push(format!("{} cycles of amplitude {} {} and mean {} {} are outside the curve: {why}. The curve is not extended.", number(b.count), number(b.amp / curve.to_pa), curve.unit, number(b.mean / curve.to_pa), curve.unit)) }
    if above.len() > NAMED {
        open.push(format!("{} cycles in all are outside the curve. The {NAMED} with the highest stress are named here, and --json lists every one.", number(above.iter().map(|(b, _)| b.count).sum())));
    }
    if !o.below.is_empty() {
        let n: f64 = o.below.iter().map(|b| b.count).sum();
        open.push(format!("{} cycles are below the lowest point of the curve. Say \"below = no damage\" in the curve file when the curve has an endurance limit there. They were not counted as harmless.", number(n)));
    }
    // Damage that is known already is a floor. A failure on it stands, a pass does not.
    let (result, code) = if failed { ("fail", 3) } else if !open.is_empty() { ("not checked", 5) } else { ("pass", 0) };
    // So 1 / D and the margin of that floor are the most that they can be, and no result.
    let floor = !open.is_empty();
    let most = if o.damage > 0. { Some(1. / o.damage) } else { None };
    let margin = if o.damage > 0. { Some(limit / o.damage - 1.) } else { None };
    let life = most.filter(|_| !floor);
    // When only the history may lack something, every cycle that is there was counted, and 1 / D is a bound that is worth its line. Beside cycles that the
    // curve does not reach it is the life of another part, unless what was counted fails already.
    let bound = floor && (failed || o.above.is_empty() && o.below.is_empty());
    if js {
        let outside: Vec<_> = above.iter().map(|(b, w)| json!({"amplitude": b.amp / curve.to_pa, "mean": b.mean / curve.to_pa, "count": b.count, "why": w})).collect();
        let v = json!({"result": result, "exit": code, "unit": curve.unit, "curve": curve.title, "curve_file": curve_file, "mean_rule": rule.word(), "source": source, "blocks_in_the_count": blocks.len(), "damage_per_block": o.damage, "damage_is_a_floor": floor, "life_in_blocks": life, "life_in_blocks_at_most": most.filter(|_| bound), "scatter": scatter, "blocks_wanted": wanted, "margin": margin.filter(|_| !floor), "margin_at_most": margin.filter(|_| bound), "history_scale": scale_word, "cycles_outside_the_curve": outside, "cycles_below_the_curve": o.below.iter().map(|b| b.count).sum::<f64>(), "not_checked": open, "look_at": look, "stated_whole": stated});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mut t = format!("Fatigue life by Miner's rule, S-N curve {} in {}\nCycles from {}; stress {scale_word}\nMean stress rule: {}\n", if curve.title.is_empty() { "(no title)" } else { &curve.title }, curve.unit, source, rule.word());
    if stated { t += rainflow::STATED }
    t += &format!("Damage per block D = {}{}\n", if floor { "at least " } else { "" }, number(o.damage));
    match (life, most) {
        (Some(l), _) => t += &format!("Life = {} blocks (1 / D)\n", number(l)),
        (None, Some(l)) if bound => t += &format!("Life: at most {} blocks (1 / D), as cycles are missing from the count or may be\n", number(l)),
        (None, Some(_)) => t += "Life: cannot be determined, as cycles are missing from the count or may be. The reason is below\n",
        (None, None) if code == 0 => t += "Life: no cycle does damage by this curve, so the curve sets no limit to the life\n",
        (None, None) => t += "Life: cannot be determined, no damage was counted\n",
    }
    t += &format!("Wanted: {} block{} with a scatter factor of {}, so D has to be at most {}\n", number(wanted), if wanted == 1. { "" } else { "s" }, number(scatter), number(limit));
    match (result, margin) {
        ("pass", Some(m)) => t += &format!("PASS, margin {}\n", number(m)),
        ("pass", None) => t += "PASS, no cycle does damage by this curve\n",
        ("fail", Some(m)) => t += &format!("FAIL, margin {}{}\n", number(m), if open.is_empty() { "" } else { " (the margin at most: the damage that is counted is already too much)" }),
        _ => {}
    }
    if rule == Rule::None && blocks.iter().any(|b| b.mean > 0.) { t += "Some cycles have a mean stress in tension, and the rule \"none\" does not count it: the life is shorter than this if the curve is for a mean of 0.\n" }
    if o.nothing > 0. { t += &format!("{} cycles do no damage by the rule or by the curve file.\n", number(o.nothing)) }
    for x in &look { t += &format!("Look at this: {x}\n") }
    for x in &open { t += &format!("Not checked: {x}\n") }
    if code == 0 || code == 3 { t += "Not in this sum: notches, surface and size, environment, scatter of the curve itself and the order of the blocks. The curve was used as written.\n" }
    (t, String::new(), code)
}
