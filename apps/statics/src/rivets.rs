//! Row 222: rivets and pins against the allowables of a data table:
//! `statics rivets LOADS.csv --table TABLE.csv --basis B --ultimate 1.5 --yield 1.0 --fitting 1.15 [--json]`.
//!
//! The table has a row for each fastener, sheet, diameter and sheet thickness: ultimate and yield shear and tension of one fastener in that
//! sheet. A blank is not known and never passes. Between two thicknesses the values are taken in a straight line; outside them nothing is. Loads are limit loads.
//! Shear and tension are added as ratios in a straight line, which is on the safe side of the curves in use.

use quarter_units::{number, Kind};

use crate::job::{read_text, Job};
use crate::shared::cell;
use crate::tab;
use crate::verdict::{bad, parse_args, plain_number, Check};

const USAGE: &str = "usage: statics rivets LOADS.csv --table TABLE.csv --basis A|B|S --ultimate F --yield F --fitting F [--json]\n";
const TABLE: [(&str, &[&str]); 10] = [
    ("fastener", &["fastener"]),
    ("sheet", &["sheet"]),
    ("diameter", &["diameter"]),
    ("thickness", &["thickness"]),
    ("ultimate shear", &["ultimateshear"]),
    ("yield shear", &["yieldshear"]),
    ("ultimate tension", &["ultimatetension"]),
    ("basis", &["basis"]),
    ("source", &["source"]),
    ("yield tension", &["yieldtension"]),
];
const LOADS: [(&str, &[&str]); 7] = [
    ("joint", &["joint"]),
    ("fastener", &["fastener"]),
    ("sheet", &["sheet"]),
    ("diameter", &["diameter"]),
    ("thickness", &["thickness"]),
    ("shear", &["shear"]),
    ("tension", &["tension"]),
];

fn kinds(name: &str) -> &'static [Kind] {
    match name {
        "diameter" | "thickness" => &[Kind::LENGTH],
        "ultimate shear" | "yield shear" | "ultimate tension" | "yield tension" | "shear" | "tension" => &[Kind::FORCE],
        _ => &[],
    }
}

struct Row {
    line: usize,
    fastener: String,
    sheet: String,
    d: f64,
    t: f64,
    /// Ultimate shear, yield shear, ultimate tension, yield tension: a blank is not known.
    can: [Option<f64>; 4],
    basis: String,
    source: String,
}

fn whole(t: &tab::Table, columns: &[(&str, &[&str])]) -> Result<(), String> {
    match t.at.iter().position(Option::is_none) {
        Some(k) => Err(format!("the column \"{}\" is missing.", columns[k].0)),
        None => Ok(()),
    }
}

fn table(text: &str) -> Result<Vec<Row>, String> {
    let t = tab::read_with(text, "end of the table", "table of allowables", &TABLE, kinds)?;
    whole(&t, &TABLE)?;
    let mut out: Vec<Row> = vec![];
    for r in &t.rows {
        let q = |k: usize| -> Result<f64, String> {
            let v = cell(t.cell(r, k), kinds(TABLE[k].0)[0], &t.units[k], TABLE[k].0, "it in the heading").map_err(|e| format!("line {}: {e}", r.line))?;
            if v > 0. { Ok(v) } else { Err(format!("line {}: the {} has to be more than 0.", r.line, TABLE[k].0)) }
        };
        let maybe = |k: usize| if t.cell(r, k).is_empty() { Ok(None) } else { q(k).map(Some) };
        let row = Row { line: r.line, fastener: t.cell(r, 0).into(), sheet: t.cell(r, 1).into(), d: q(2)?, t: q(3)?, can: [maybe(4)?, maybe(5)?, maybe(6)?, maybe(9)?], basis: t.cell(r, 7).to_uppercase(), source: t.cell(r, 8).into() };
        if row.fastener.is_empty() || row.sheet.is_empty() || crate::shop::says_nothing(&row.source) {
            return Err(format!("line {}: the fastener, the sheet and the source are needed in every row.", r.line));
        }
        if !["A", "B", "S"].contains(&row.basis.as_str()) {
            return Err(format!("line {}: the basis is A, B or S, not \"{}\".", r.line, row.basis));
        }
        if let Some(o) = out.iter().find(|o| same(o, &row.fastener, &row.sheet, row.d) && (o.t - row.t).abs() <= 1e-9 * row.t) {
            return Err(format!("lines {} and {}: the same fastener, sheet, diameter and thickness.", o.line, row.line));
        }
        out.push(row);
    }
    Ok(out)
}

fn same(r: &Row, fastener: &str, sheet: &str, d: f64) -> bool {
    r.fastener.eq_ignore_ascii_case(fastener) && r.sheet.eq_ignore_ascii_case(sheet) && (r.d - d).abs() <= 1e-6 * d
}

/// The rows on both sides of the thickness and how far it is between them, or why there are none.
fn between<'a>(all: &'a [Row], fastener: &str, sheet: &str, d: f64, t: f64) -> Result<(&'a Row, &'a Row, f64), String> {
    let mut mine: Vec<&Row> = all.iter().filter(|r| same(r, fastener, sheet, d)).collect();
    mine.sort_by(|a, b| a.t.total_cmp(&b.t));
    if let Some(&r) = mine.iter().find(|r| (r.t - t).abs() <= 1e-9 * t) {
        return Ok((r, r, 0.));
    }
    match mine.windows(2).find(|w| w[0].t < t && t < w[1].t) {
        Some(w) => Ok((w[0], w[1], (t - w[0].t) / (w[1].t - w[0].t))),
        None if mine.is_empty() => Err(format!("the table has no {fastener} of {} mm in {sheet}.", number(d * 1e3))),
        None => Err(format!("the sheet of {} mm is outside the table, which goes from {} to {} mm. Nothing is extrapolated.", number(t * 1e3), number(mine[0].t * 1e3), number(mine[mine.len() - 1].t * 1e3))),
    }
}

/// Factors: ultimate and yield, each with the fitting factor in.
pub fn run(loads: &str, allow: &str, basis: &str, fu: f64, fy: f64) -> Result<Job, String> {
    let rows = table(allow).map_err(|e| format!("the table: {e}"))?;
    let t = tab::read_with(loads, "end of the loads", "table of loads", &LOADS, kinds)?;
    whole(&t, &LOADS)?;
    if t.rows.is_empty() {
        return Err("there is no joint.".into());
    }
    let good: &[&str] = match basis {
        "A" => &["A"],
        "B" => &["A", "B"],
        _ => &["A", "B", "S"],
    };
    let mut j = Job::new("Fasteners against a table of allowables");
    let (mut seen, mut sources): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for r in &t.rows {
        let q = |k: usize| cell(t.cell(r, k), kinds(LOADS[k].0)[0], &t.units[k], LOADS[k].0, "it in the heading").map_err(|e| format!("line {}: {e}", r.line));
        let name = t.cell(r, 0).to_string();
        if name.is_empty() || seen.contains(&name) {
            return Err(format!("line {}: every joint needs a name of its own.", r.line));
        }
        seen.push(name.clone());
        let (d, thick, shear, pull) = (q(3)?, q(4)?, q(5)?.abs(), q(6)?);
        if d <= 0. || thick <= 0. || pull < 0. {
            return Err(format!("line {}: the diameter and the thickness are more than 0, and the tension is 0 or more.", r.line));
        }
        if shear + pull == 0. {
            return Err(format!("line {}: the joint \"{name}\" has no load.", r.line));
        }
        let (ultimate, yields) = (format!("{name}, ultimate"), format!("{name}, yield"));
        let found = between(&rows, t.cell(r, 1), t.cell(r, 2), d, thick).and_then(|f| {
            let poor: Vec<&str> = [f.0, f.1].into_iter().map(|x| x.basis.as_str()).filter(|x| !good.contains(x)).collect();
            if poor.is_empty() { Ok(f) } else { Err(format!("the table has a {} basis there, and {basis} is asked for.", poor[0])) }
        });
        let (a, b, f) = match found {
            Ok(x) => x,
            Err(why) => {
                j.checks.push(Check::not_checked(ultimate, why.clone()));
                j.checks.push(Check::not_checked(yields, why));
                continue;
            }
        };
        for x in [a, b] {
            if !sources.contains(&x.source) {
                sources.push(x.source.clone());
            }
        }
        let can = [0, 1, 2, 3].map(|k| a.can[k].zip(b.can[k]).map(|(x, y)| x + f * (y - x)));
        for (k, word) in ["ultimate shear", "yield shear", "ultimate tension", "yield tension"].iter().enumerate() {
            if let Some(v) = can[k] {
                j.value(format!("{name}, {word} allowable"), v, "N");
            }
        }
        // A part with no load needs no allowable.
        let part = |load: f64, can: Option<f64>| if load == 0. { Some(0.) } else { can.map(|c| load / c) };
        for (label, factor, k, word) in [(ultimate, fu, 0, "ultimate"), (yields, fy, 1, "yield")] {
            j.checks.push(match (part(shear * factor, can[k]), part(pull * factor, can[k + 2])) {
                (Some(s), Some(p)) => Check::at_most(label, s + p, 1., "of the strength", format!("shear {} and tension {} of their {word} allowables", number(s), number(p))),
                (s, _) => Check::not_checked(label, format!("the table gives no {word} {} there.", if s.is_none() { "shear" } else { "tension" })),
            });
        }
    }
    j.notes.push(format!("Allowables typed from: {}. They are not compared with that source here.", sources.join("; ")));
    j.notes.push("One fastener in one shear plane, in the thinner sheet. The table has to be for the head, the hole and the edge distance of the joint; net section and tear out of the sheet are not in this calculation.".into());
    Ok(j)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--table", "--basis", "--ultimate", "--yield", "--fitting"]) { Ok(a) => a, Err(e) => return bad(e) };
    let work = || -> Result<Job, String> {
        let need = |k: &str| a.get(k).ok_or_else(|| format!("{k} is missing. {USAGE}"));
        let basis = need("--basis")?.to_uppercase();
        if !["A", "B", "S"].contains(&basis.as_str()) {
            return Err(format!("--basis is A, B or S, not \"{basis}\"."));
        }
        let factor = |k: &str| plain_number(k, need(k)?).and_then(|v| if v >= 1. { Ok(v) } else { Err(format!("{k} is a factor of 1 or more.")) });
        let (fu, fy, fit) = (factor("--ultimate")?, factor("--yield")?, factor("--fitting")?);
        run(&read_text(&a.file)?, &read_text(need("--table")?)?, &basis, fu * fit, fy * fit)
    };
    match work() { Ok(j) => j.out(a.json), Err(e) => bad(e) }
}
