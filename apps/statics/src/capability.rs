//! Row 47: the tolerance to use, from what the shop has measured and what the vendor's guide gives. The measurement
//! export has one line for each measured piece (feature, nominal, actual); the smallest symmetric tolerance that keeps the
//! Cpk asked for is |mean - nominal| + 3 Cpk s. The guide is your table of process, size and tolerance.

use std::collections::BTreeMap;

use quarter_units::{number, read, Kind};

use crate::csv;
use crate::job::Job;
use crate::shop::{fail, pass};
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics capability MEASURED.csv --cpk 1.33 [--guide GUIDE.csv --process NAME] [--json]\n\
MEASURED.csv: columns Feature, Nominal (mm), Actual (mm). GUIDE.csv: process, up to mm, tolerance mm; last line: end of the guide";
pub const END: &str = "end of the guide";
/// Fewer pieces than this say too little about the spread.
const LEAST: usize = 30;

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The guide's rows of one process: up to this size, this tolerance, by size.
fn guide(text: &str, process: &str) -> Result<Vec<(f64, f64)>, String> {
    let rows = csv::parse(text).map_err(|e| format!("guide line {}: {}", e.line, e.message))?;
    if rows.len() < 3 || rows.last().is_none_or(|r| r.fields.join("").trim() != END) {
        return Err(format!("the guide needs a heading, a line and the last line \"{END}\"."));
    }
    if rows[0].fields.iter().map(|f| norm(f)).collect::<Vec<_>>() != ["process", "up to mm", "tolerance mm"] {
        return Err("the guide's heading is: process, up to mm, tolerance mm.".into());
    }
    let mut out = vec![];
    for r in &rows[1..rows.len() - 1] {
        if r.fields.len() != 3 {
            return Err(format!("guide line {}: three cells are needed.", r.line));
        }
        let n = |i: usize| crate::field::bare("number", r.line, &r.fields[i]).and_then(|v| if v > 0. { Ok(v) } else { Err(format!("guide line {}: sizes and tolerances are above 0.", r.line)) });
        let (size, tol) = (n(1)?, n(2)?);
        if norm(&r.fields[0]) == norm(process) {
            if out.iter().any(|x: &(f64, f64)| x.0 == size) {
                return Err(format!("guide line {}: this size is there twice for {process}.", r.line));
            }
            out.push((size, tol));
        }
    }
    if out.is_empty() {
        return Err(format!("the guide has no line for the process \"{process}\"."));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

struct Feature {
    nominal: f64,
    values: Vec<f64>,
    bad: Vec<usize>,
}

pub fn run(measured: &str, cpk: f64, table: Option<(&str, &str)>) -> Result<Job, String> {
    let table = table.map(|(t, p)| guide(t, p).map(|g| (g, p))).transpose()?;
    let rows = csv::parse(measured).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let Some(head) = rows.first() else { return Err("the file is empty.".into()) };
    let column = |name: &str| -> Result<(usize, String), String> {
        let found: Vec<(usize, String)> = head.fields.iter().enumerate().filter_map(|(i, f)| {
            let f = f.trim();
            let (base, unit) = f.strip_suffix(')').and_then(|b| b.rsplit_once('(')).map_or((f, ""), |(b, u)| (b, u));
            (norm(base) == name).then(|| (i, unit.trim().to_string()))
        }).collect();
        match &found[..] {
            [one] => Ok(one.clone()),
            _ => Err(format!("the file needs exactly one column {name}.")),
        }
    };
    let (feature, nominal, actual) = (column("feature")?, column("nominal")?, column("actual")?);
    for (c, name) in [(&nominal, "Nominal"), (&actual, "Actual")] {
        if c.1 != "mm" && c.1 != "in" {
            return Err(format!("say the unit in the heading: {name} (mm) or {name} (in)."));
        }
    }
    let mut all: BTreeMap<String, Feature> = BTreeMap::new();
    let mut order = vec![];
    for r in &rows[1..] {
        if r.fields.len() < head.fields.len() {
            return Err(format!("line {}: it has fewer cells than the heading, so it may be cut.", r.line));
        }
        let name = r.fields[feature.0].trim().to_string();
        if name.is_empty() {
            return Err(format!("line {}: the feature has no name.", r.line));
        }
        let mm = |c: &(usize, String)| read(r.fields[c.0].trim(), Kind::LENGTH, &c.1).ok().filter(|v| v.is_finite()).map(|v| v * 1000.);
        let Some(n) = mm(&nominal) else { return Err(format!("line {}: the nominal size is not a number.", r.line)) };
        let at = all.entry(name.clone()).or_insert_with(|| {
            order.push(name.clone());
            Feature { nominal: n, values: vec![], bad: vec![] }
        });
        if (at.nominal - n).abs() > 1e-9 {
            return Err(format!("line {}: {name} has two nominal sizes.", r.line));
        }
        match mm(&actual) {
            Some(v) => at.values.push(v),
            None => at.bad.push(r.line),
        }
    }
    if order.is_empty() {
        return Err("there is no measurement.".into());
    }
    let mut j = Job::new("Tolerances from measured capability");
    j.value("Cpk asked for", cpk, "");
    for name in &order {
        let f = &all[name];
        if !f.bad.is_empty() {
            j.checks.push(Check::not_checked(name.clone(), format!("line(s) {} hold no number. A piece that could not be measured is not left out.", f.bad.iter().take(8).map(usize::to_string).collect::<Vec<_>>().join(", "))));
            continue;
        }
        let n = f.values.len();
        if n < LEAST {
            j.checks.push(Check::not_checked(name.clone(), format!("{n} pieces measured; {LEAST} or more are needed to say anything of the spread.")));
            continue;
        }
        let mean = f.values.iter().sum::<f64>() / n as f64;
        let s = (f.values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64).sqrt();
        if s <= 1e-9 {
            j.checks.push(Check::not_checked(name.clone(), "every piece reads the same: the gauge is too coarse for this feature."));
            continue;
        }
        let need = (mean - f.nominal).abs() + 3. * cpk * s;
        j.value(format!("{name}: smallest tolerance that keeps the Cpk"), need, "mm");
        j.lines.push(format!("[measured] {name}: nominal {} mm, {n} pieces, mean {} mm, s {} mm, use +/- {} mm or wider", number(f.nominal), number(mean), number(s), number(need)));
        match &table {
            None => j.checks.push(Check::not_checked(name.clone(), "no vendor guide was given to hold it against.")),
            Some((g, process)) => match g.iter().find(|x| f.nominal <= x.0 + 1e-6) {
                None => j.checks.push(Check::not_checked(name.clone(), format!("the guide has no size up to {} mm for {process}.", number(f.nominal)))),
                Some((_, tol)) => {
                    let says = format!("the guide gives +/- {} mm for {process}; the measured pieces need +/- {} mm", number(*tol), number(need));
                    j.checks.push(if need <= *tol * (1. + 1e-9) { pass(name.clone(), says) } else { fail(name.clone(), says) });
                }
            },
        }
    }
    j.notes.push("The pieces are taken as normally spread, from one stable process. Neither is tested here, and the gauge's own error is in the spread.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<(String, String, i32), String> {
        let a = verdict::parse_args(argv, USAGE, &["--cpk", "--guide", "--process"])?;
        let cpk = a.number("--cpk")?.filter(|v| *v > 0.).ok_or_else(|| format!("say the Cpk asked for, above 0.\n{USAGE}"))?;
        let table = match (a.get("--guide"), a.get("--process")) {
            (Some(g), Some(p)) => Some((verdict::read_file(g)?, p)),
            (None, None) => None,
            _ => return Err(format!("--guide and --process go together.\n{USAGE}")),
        };
        let table = table.as_ref().map(|(t, p)| (t.as_str(), *p));
        Ok(run(&verdict::read_file(&a.file)?, cpk, table).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(verdict::bad)
}
