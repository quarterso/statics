//! Row 151: a solver result held against a hand sum, with a gap that is flagged over a typed percentage:
//! `statics gap TABLE.csv --tolerance "5 percent" [--rows N] [--json]`. A guard against a solver that was set up wrong (a unit, a load, a support).
//!
//! ```text
//! name,solver (MPa),hand (MPa),abs limit (MPa)        one result in a row; the unit stands in the heading or in the cell ("12 MPa")
//! bracket peak stress,128,120,
//! hinge force,-3.1 kN,3.0 kN,
//! tip deflection,0.0012 m,1.1 mm,0.2 mm
//! end of the table
//! ```
//! The table may be a solver export (comma, semicolon, tab or plain columns; columns that are not wanted are left out and told) and ends with its own line, or
//! the person says how many rows it has with `--rows N`. Each row gives the gap |solver - hand|, held against the larger of the typed percentage of the
//! hand value and the typed absolute limit of the row (the column `abs limit`, optional): the percentage is no use near zero, where it asks for the
//! impossible, so a row whose hand value is 0 and that has no absolute limit is Not checked, and a hand value that is only small is judged by the percentage
//! unless an absolute limit is typed. A gap exactly at the allowed one passes. The solver value and the hand value that have different signs (neither being 0) are
//! always flagged FAIL, whatever the tolerance: a sign that is wrong is no small gap. A solver value of another kind than the hand value (a stress against a force),
//! a blank cell and a cell with no unit are Not checked for that row. A temperature in C or F has no zero of its own to take a percentage of: its row needs
//! an absolute limit, and is Not checked without one. The percentage is of the hand value, which is the one that was worked out by a person. The margin is in
//! the unit of the hand value: the allowed gap less the gap. A name twice, a cell that is not a number and a unit that is not known refuse the table.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::heat;
use crate::margins::Say;
use crate::requirements::{quantity, same_unit};
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const END: &str = "end of the table";
const USAGE: &str = "usage: statics gap TABLE.csv --tolerance \"5 percent\" [--rows N] [--json]\n";
const COLS: [(&str, &[&str]); 4] = [
    ("name", &["name", "item", "quantity", "result", "check"]),
    ("solver", &["solver", "fea", "simulation", "computed", "solverresult", "model"]),
    ("hand", &["hand", "handsum", "handcalc", "analytical", "handresult"]),
    ("abs", &["abslimit", "absolutelimit", "floor", "nearzerolimit", "abstol"]),
];

type Q = (f64, f64, Kind, String);

/// A cell: Ok(Some) a quantity, Ok(None) with a reason when it cannot be used for this row, Err when the table is refused.
fn cell(text: &str, head: &Option<String>, what: &str, line: usize) -> Result<Result<Q, String>, String> {
    let t = text.trim();
    if t.is_empty() { return Ok(Err(format!("the {what} is blank"))) }
    if let Ok(v) = t.parse::<f64>() {
        if !v.is_finite() { return Err(format!("line {line}: the {what} \"{t}\" is not a finite number.")) }
        return match head {
            None => Ok(Err(format!("the {what} \"{t}\" has no unit, in the cell or in the heading"))),
            Some(u) => quantity(what, &format!("{t} {u}")).map(Ok).map_err(|e| format!("line {line}: {e}")),
        };
    }
    quantity(what, t).map(Ok).map_err(|e| format!("line {line}: {e}"))
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--tolerance", "--rows"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let Some(ts) = a.get("--tolerance") else { return Err(format!("--tolerance is needed: the percentage of the hand value that is allowed, as in 5 percent.\n{USAGE}")) };
        let tn = ts.trim().strip_suffix("percent").or_else(|| ts.trim().strip_suffix('%')).ok_or_else(|| format!("--tolerance \"{ts}\" has to be a number and the word percent, as in 5 percent."))?;
        let tol = crate::shared::plain(tn, "--tolerance")?;
        if tol < 0. { return Err("--tolerance is below 0.".into()) }
        let rows = heat::rows_option(a.get("--rows"))?;
        let t = heat::read_table(&read_file(&a.file)?, END, "table", &COLS, rows, true).map_err(|e| format!("{}: {e}", a.file))?;
        for k in 0..3 {
            if t.at[k].is_none() { return Err(format!("{}: the table needs the columns name, solver and hand.", a.file)) }
        }
        let mut names: Vec<(String, usize)> = vec![];
        let mut checks: Vec<Check> = vec![];
        let mut gaps: Vec<serde_json::Value> = vec![];
        for r in &t.rows {
            let name = t.cell(r, 0);
            if name.is_empty() { return Err(format!("{}: line {}: the name is blank.", a.file, r.line)) }
            if let Some(p) = names.iter().find(|p| p.0.eq_ignore_ascii_case(name)) { return Err(format!("{}: line {}: \"{name}\" is in line {} too.", a.file, r.line, p.1)) }
            names.push((name.to_string(), r.line));
            let (s, h) = (cell(t.cell(r, 1), &t.units[1], "solver value", r.line)?, cell(t.cell(r, 2), &t.units[2], "hand value", r.line)?);
            let abs = if t.at[3].is_some() && !t.cell(r, 3).is_empty() { Some(cell(t.cell(r, 3), &t.units[3], "absolute limit", r.line)?) } else { None };
            let (s, h) = match (s, h) {
                (Ok(s), Ok(h)) => (s, h),
                (Err(why), _) | (_, Err(why)) => { checks.push(Check::not_checked(name, why)); continue }
            };
            if s.2 != h.2 {
                checks.push(Check::not_checked(name, format!("the solver value is {} ({}) and the hand value is {} ({}): they cannot be compared", s.2.word(), s.3, h.2.word(), h.3)));
                continue;
            }
            // A temperature is a place on its scale: 80 F is not 44 C, though a step of 80 F is one of 44 C.
            if h.2 == Kind::HEAT && !same_unit(&s.3, &h.3) {
                checks.push(Check::not_checked(name, format!("the solver value is in {} and the hand value in {}: write both temperatures in one unit", s.3, h.3)));
                continue;
            }
            let abs = match abs {
                None => None,
                Some(Ok(q)) if q.2 == h.2 && q.0 >= 0. => Some(q.0),
                Some(Ok(q)) => { checks.push(Check::not_checked(name, format!("the absolute limit is {} ({}), not {} and not below 0", q.2.word(), q.3, h.2.word()))); continue }
                Some(Err(why)) => { checks.push(Check::not_checked(name, why)); continue }
            };
            let (sv, hv, f) = (s.0, h.0, h.1);
            let gap = (sv - hv).abs();
            let shown = |x: f64| format!("{} {}", number(x / f), h.3);
            if sv * hv < 0. {
                checks.push(Check { name: name.to_string(), say: Say::Fail, margin: Some(-gap / f), unit: h.3.clone(), detail: format!("the signs differ: the solver says {} and the hand sum {}. A wrong sign is no small gap, whatever the tolerance", shown(sv), shown(hv)) });
                gaps.push(json!({"name": name, "solver": sv / f, "hand": hv / f, "gap": gap / f, "unit": h.3}));
                continue;
            }
            let allowed = if h.2 == Kind::HEAT {
                match abs {
                    Some(x) => x,
                    None => { checks.push(Check::not_checked(name, format!("a temperature in {} has no zero of its own to take a percentage of: type an absolute limit", h.3))); continue }
                }
            } else if hv == 0. {
                match abs {
                    Some(x) => x,
                    None => { checks.push(Check::not_checked(name, "the hand value is 0, so a percentage of it is 0 and means nothing: type an absolute limit for this row".to_string())); continue }
                }
            } else {
                (tol / 100. * hv.abs()).max(abs.unwrap_or(0.))
            };
            let pct = if hv == 0. { String::new() } else { format!(", {} percent of the hand value", number(gap / hv.abs() * 100.)) };
            let detail = format!("solver {}, hand {}: gap {}{pct}, allowed {}", shown(sv), shown(hv), shown(gap), shown(allowed));
            checks.push(Check::at_most(name, gap / f, allowed / f, &h.3, detail));
            gaps.push(json!({"name": name, "solver": sv / f, "hand": hv / f, "gap": gap / f, "unit": h.3}));
        }
        let code = verdict::code(&checks);
        let mut o = format!("Solver against hand sum: {} results, tolerance {} percent of the hand value\n", checks.len(), number(tol));
        if !t.not_used.is_empty() { o += &format!("Columns left out, not wanted here: {}\n", t.not_used.join(", ")) }
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "tolerance_percent": tol, "columns_left_out": t.not_used, "gaps": gaps, "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
