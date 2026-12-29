//! A person's own formulas, with units, held against limits: `statics formula FILE.formula`.
//!
//! ```text
//! Statics formulas 1
//! title = Bending stress of a bracket
//! input: width = 12 mm
//! input: thick = 4 mm
//! input: force = 3 kN
//! input: arm = 40 mm
//! formula: stress [MPa] = 6 * force * arm / (width * thick * thick)
//! limit: stress <= 250 MPa
//! end of the formulas
//! ```
//!
//! The text is read, not run: numbers, the names of the file, `+ - * /`, brackets, and sin, cos, tan, abs, round, sqrt, min, max and
//! pi. round() gives whole millimetres for a length, else whole units of the answer (a plain number in a formula for a percent is not rounded). Every quantity has its unit and the units are carried through, so `12 mm + 3 kN` is refused, and a formula whose answer is
//! not in the unit of its brackets is not checked. A division by zero or a name that is not in the file has no answer, and the
//! verdicts that rest on it are Not checked. Whether the formula is the right one for the part is not something Statics can say.

use std::collections::HashMap;

use quarter_units::{number, read_in_formula, units, work_to, Kind};
use serde_json::json;

pub const HEADER: &str = "Statics formulas 1";
pub const END: &str = "end of the formulas";
pub const OPEN: &str = "These formulas are your own. Statics checks the units and the arithmetic. It does not check that a formula is the right one for the part, or that its inputs are.";
/// A result this near to its limit is too close to call, as on a sheet.
const NEAR: f64 = 0.005;
const KNOWN: [&str; 9] = ["pi", "sin", "cos", "tan", "abs", "round", "sqrt", "min", "max"];

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Pass,
    Fail,
    NotChecked(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    pub line: usize,
    pub most: bool,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Formula {
    pub line: usize,
    pub name: String,
    pub unit: String,
    pub expr: String,
    pub limits: Vec<Limit>,
}

#[derive(Debug, Clone)]
pub struct Sheet {
    pub title: String,
    pub inputs: Vec<(usize, String, String)>,
    pub formulas: Vec<Formula>,
}

/// What came out of one formula, and of each limit that was set for it.
#[derive(Debug, Clone)]
pub struct Result1 {
    pub name: String,
    pub unit: String,
    pub value: Option<f64>,
    pub why: Option<String>,
    pub limits: Vec<(Limit, Option<f64>, Verdict)>,
}

fn name_ok(n: &str) -> bool {
    n.chars().next().is_some_and(|c| c.is_alphabetic()) && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !KNOWN.contains(&n)
}

const WARM: &str = "°C and °F are read as a difference here, so 25 °C would count as 25 K. Write K: a difference has the same number in K as in °C, and a temperature is its °C + 273.15.";

fn warm(unit: &str) -> bool {
    matches!(unit.trim(), "°C" | "C" | "°F")
}

/// Whether a formula has a number in °C or °F in it: "25 °C", "25 C". A name such as k1C is a name.
fn warm_in(expr: &str) -> bool {
    if expr.contains("°C") || expr.contains("°F") { return true }
    let c: Vec<char> = expr.chars().collect();
    let word = |i: usize| c.get(i).is_some_and(|x| x.is_alphanumeric() || *x == '_');
    c.iter().enumerate().filter(|(i, x)| **x == 'C' && !word(i + 1)).any(|(i, _)| {
        let before: String = c[..i].iter().collect();
        let number = before.trim_end();
        let rest = number.trim_end_matches(|x: char| x.is_ascii_digit() || x == '.');
        rest.len() < number.len() && !rest.chars().last().is_some_and(|x| x.is_alphanumeric() || x == '_')
    })
}

/// A number and its unit: "12 mm", "3 kN", "0.5". No unit is a plain number.
fn quantity(text: &str) -> Result<(f64, Kind), String> {
    let t = text.trim();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') { i += 1 }
    let digits = i;
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') { i += 1 }
    if i == digits { return Err(format!("\"{t}\" does not begin with a number.")) }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'-' || b[j] == b'+') { j += 1 }
        if j < b.len() && b[j].is_ascii_digit() {
            while j < b.len() && b[j].is_ascii_digit() { j += 1 }
            i = j;
        }
    }
    let v: f64 = t[..i].parse().map_err(|_| format!("\"{}\" is not a number.", &t[..i]))?;
    let unit = t[i..].trim();
    let (f, k) = if unit.is_empty() { (1., Kind::NUMBER) } else { units(unit).ok_or_else(|| format!("\"{unit}\" is not a unit that is known here."))? };
    let v = v * f;
    if v.is_finite() { Ok((v, k)) } else { Err(format!("\"{t}\" is too large.")) }
}

impl Sheet {
    pub fn parse(text: &str) -> Result<Sheet, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
        let Some((first_line, first)) = lines.first() else { return Err("the file is empty.".into()) };
        if *first != HEADER { return Err(format!("line {first_line}: a file of formulas begins with \"{HEADER}\".")) }
        if !lines.last().is_some_and(|l| l.1.eq_ignore_ascii_case(END)) { return Err(format!("the file does not end with the line \"{END}\", so it may be cut.")) }
        let mut s = Sheet { title: String::new(), inputs: vec![], formulas: vec![] };
        let mut taken: Vec<(String, usize)> = vec![];
        let mut claim = |name: &str, n: usize| -> Result<(), String> {
            if !name_ok(name) { return Err(format!("line {n}: \"{name}\" is not a name. It begins with a letter, has letters, digits and _, and is not {}.", KNOWN.join(", "))) }
            if let Some(o) = taken.iter().find(|t| t.0 == name) { return Err(format!("line {n}: \"{name}\" is there already, on line {}.", o.1)) }
            taken.push((name.to_string(), n));
            Ok(())
        };
        let mut limits: Vec<(usize, String, bool, String)> = vec![];
        for (n, l) in &lines[1..lines.len() - 1] {
            let n = *n;
            if let Some(t) = l.strip_prefix("title").map(str::trim_start).and_then(|t| t.strip_prefix('=')) {
                if !s.title.is_empty() { return Err(format!("line {n}: \"title\" is there twice.")) }
                s.title = t.trim().to_string();
                continue;
            }
            let Some((kind, rest)) = l.split_once(':') else { return Err(format!("line {n}: not understood: \"{l}\".")) };
            match kind.trim() {
                "input" => {
                    let Some((name, v)) = rest.split_once('=') else { return Err(format!("line {n}: the form is \"input: name = value unit\".")) };
                    let name = name.trim();
                    claim(name, n)?;
                    if v.trim().is_empty() { return Err(format!("line {n}: \"{name}\" has no value.")) }
                    if warm(v.trim().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E' | ' '))) { return Err(format!("line {n}: {WARM}")) }
                    s.inputs.push((n, name.to_string(), v.trim().to_string()));
                }
                "formula" => {
                    let Some((left, expr)) = rest.split_once('=') else { return Err(format!("line {n}: the form is \"formula: name [unit] = expression\".")) };
                    let Some((name, unit)) = left.trim().strip_suffix(']').and_then(|x| x.split_once('[')) else { return Err(format!("line {n}: write the unit of the answer in brackets, as in \"stress [MPa]\".")) };
                    let (name, unit) = (name.trim(), unit.trim());
                    claim(name, n)?;
                    if unit.is_empty() || units(unit).is_none() { return Err(format!("line {n}: \"{unit}\" is not a unit that is known here.")) }
                    if warm(unit) || warm_in(expr) { return Err(format!("line {n}: {WARM}")) }
                    if expr.trim().is_empty() { return Err(format!("line {n}: \"{name}\" has no expression.")) }
                    s.formulas.push(Formula { line: n, name: name.to_string(), unit: unit.to_string(), expr: expr.trim().to_string(), limits: vec![] });
                }
                "limit" => {
                    let r = rest.trim();
                    let Some((at, most)) = r.find("<=").map(|a| (a, true)).or_else(|| r.find(">=").map(|a| (a, false))) else { return Err(format!("line {n}: the form is \"limit: name <= value\" or \"limit: name >= value\".")) };
                    let (name, value) = (r[..at].trim(), r[at + 2..].trim());
                    if value.is_empty() { return Err(format!("line {n}: the limit of \"{name}\" has no value.")) }
                    if warm_in(value) { return Err(format!("line {n}: {WARM}")) }
                    limits.push((n, name.to_string(), most, value.to_string()));
                }
                other => return Err(format!("line {n}: \"{other}\" is not known. Known: title, input, formula, limit.")),
            }
        }
        if s.formulas.is_empty() { return Err("the file has no formula.".into()) }
        for (n, name, most, value) in limits {
            let Some(f) = s.formulas.iter_mut().find(|f| f.name == name) else { return Err(format!("line {n}: there is no formula called \"{name}\" to hold a limit.")) };
            f.limits.push(Limit { line: n, most, text: value });
        }
        Ok(s)
    }

    /// Every formula in basic units, or why it has no answer. One input may be raised by a millionth.
    fn solve(&self, bump: Option<usize>) -> Vec<Result<f64, String>> {
        let mut known: HashMap<String, (f64, Kind)> = HashMap::new();
        // Why a name has no value: its input or formula could not be worked out.
        let mut lost: HashMap<String, String> = HashMap::new();
        for (i, (n, name, text)) in self.inputs.iter().enumerate() {
            match quantity(text) {
                Ok((v, k)) => _ = known.insert(name.clone(), (if bump == Some(i) { v * (1. + 1e-6) } else { v }, k)),
                Err(e) => _ = lost.insert(name.clone(), format!("the input \"{name}\" on line {n}: {e}")),
            }
        }
        let mut out = vec![];
        for f in &self.formulas {
            let (_, kind) = units(&f.unit).expect("a unit that parse has checked");
            let names = |n: &str| known.get(n).copied();
            // A number without a unit stays a plain number: it is not taken for the unit of the answer.
            let got = work_to(&f.expr, &f.unit, &names).map_err(|e| {
                let missing = e.strip_prefix("There is no value called ").and_then(|m| m.strip_suffix('.'));
                match missing.and_then(|m| lost.get(m)) {
                    Some(why) => format!("{why}, so \"{}\" has no answer", f.name),
                    None => e,
                }
            });
            match &got {
                Ok(v) if v.is_finite() => _ = known.insert(f.name.clone(), (*v, kind)),
                Ok(_) => _ = lost.insert(f.name.clone(), format!("\"{}\" on line {} is too large", f.name, f.line)),
                Err(e) => _ = lost.insert(f.name.clone(), format!("\"{}\" on line {} has no answer: {e}", f.name, f.line)),
            }
            out.push(got);
        }
        out
    }

    pub fn run(&self) -> Vec<Result1> {
        let base = self.solve(None);
        // A difference of nearly equal numbers loses its digits. If a millionth more of one input moves an answer by more than a
        // thousand times its size, the answer is not told: its digits are rounding.
        let bumped: Vec<Vec<Result<f64, String>>> = (0..self.inputs.len()).map(|i| self.solve(Some(i))).collect();
        let mut out = vec![];
        for (j, f) in self.formulas.iter().enumerate() {
            let (factor, kind) = units(&f.unit).expect("a unit that parse has checked");
            let lossy = match &base[j] {
                Ok(v0) => bumped.iter().any(|b| matches!(&b[j], Ok(v) if (v - v0).abs() > 1e3 * v0.abs())),
                Err(_) => false,
            };
            let value = base[j].as_ref().ok().map(|v| v / factor).filter(|v| v.is_finite());
            let why = match &base[j] {
                _ if lossy => Some("it is a difference of nearly equal numbers: a change of a millionth in an input changes it by more than 1000 times its size, so its digits are rounding".to_string()),
                Ok(_) if value.is_none() => Some("the answer is too large to hold".to_string()),
                Ok(_) => None,
                Err(e) => Some(e.clone()),
            };
            let limits = f.limits.iter().map(|l| {
                let (shown, verdict) = match (&why, read_in_formula(&l.text, kind, &f.unit)) {
                    (_, Err(e)) => (None, Verdict::NotChecked(format!("the limit \"{}\" on line {}: {e}", l.text, l.line))),
                    (Some(w), Ok(lim)) => (Some(lim / factor), Verdict::NotChecked(w.clone())),
                    (None, Ok(lim)) => {
                        let v = value.unwrap_or(f64::NAN) * factor;
                        let near = (v - lim).abs() <= NEAR * lim.abs();
                        (Some(lim / factor), if near { Verdict::NotChecked(format!("{} is within 0.5 % of the limit {}, too close to call", number(v / factor), number(lim / factor))) } else if (v <= lim) == l.most { Verdict::Pass } else { Verdict::Fail })
                    }
                };
                (l.clone(), shown, verdict)
            }).collect();
            out.push(Result1 { name: f.name.clone(), unit: f.unit.clone(), value, why, limits });
        }
        out
    }
}

/// The text, the JSON and the exit code of a run. 3 when a limit is crossed, 5 when something could not be judged or no limit was
/// set, else 0.
pub fn told(s: &Sheet, r: &[Result1], js: bool) -> (String, i32) {
    let all: Vec<&Verdict> = r.iter().flat_map(|x| x.limits.iter().map(|l| &l.2)).collect();
    let code = if all.contains(&&Verdict::Fail) { 3 } else if all.is_empty() || all.iter().any(|v| matches!(v, Verdict::NotChecked(_))) || r.iter().any(|x| x.value.is_none()) { 5 } else { 0 };
    if js {
        let say = |v: &Verdict| match v { Verdict::Pass => "PASS", Verdict::Fail => "FAIL", Verdict::NotChecked(_) => "NOT CHECKED" };
        let why = |v: &Verdict| match v { Verdict::NotChecked(w) => Some(w.clone()), _ => None };
        let limits = |x: &Result1| -> Vec<serde_json::Value> { x.limits.iter().map(|(l, lim, v)| json!({"line": l.line, "kind": if l.most { "at most" } else { "at least" }, "limit": lim, "verdict": say(v), "why": why(v)})).collect() };
        let rows: Vec<serde_json::Value> = r.iter().map(|x| json!({"name": x.name, "unit": x.unit, "value": x.value, "not_checked": x.why, "limits": limits(x)})).collect();
        return (format!("{:#}\n", json!({"title": s.title, "formulas": rows, "note": OPEN, "exit": code})), code);
    }
    let mut out = if s.title.is_empty() { String::new() } else { format!("{}\n", s.title) };
    for x in r {
        let shown = x.value.map_or("no answer".to_string(), |v| format!("{} {}", number(v), x.unit));
        out += &format!("  {} = {shown}{}\n", x.name, x.why.as_ref().map_or(String::new(), |w| format!(" ({w})")));
        for (l, lim, v) in &x.limits {
            let word = if l.most { "at most" } else { "at least" };
            let lim = lim.map_or(l.text.clone(), |v| format!("{} {}", number(v), x.unit));
            out += &match v {
                Verdict::Pass => format!("    PASS         {word} {lim}\n"),
                Verdict::Fail => format!("    FAIL         {word} {lim}\n"),
                Verdict::NotChecked(w) => format!("    NOT CHECKED  {word} {lim}: {w}\n"),
            };
        }
        if x.limits.is_empty() { out += "    no limit was set for it\n" }
    }
    (out + OPEN + "\n", code)
}

/// `statics formula FILE.formula [--json]`.
pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad("one file is needed.\nusage: statics formula FILE.formula [--json]".into()) };
    if file.starts_with("--") { return bad(format!("{file} is not known.")) }
    let text = match quarter_report::read_text(file, crate::LARGEST_FILE) {
        Ok(t) => t,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    match Sheet::parse(&text) {
        Ok(s) => {
            let r = s.run();
            let (out, code) = told(&s, &r, js);
            (out, String::new(), code)
        }
        Err(e) => bad(format!("{file}: {e}")),
    }
}
