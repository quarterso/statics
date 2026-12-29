//! Row 232: weighed masses replace estimates, with the gap shown:
//! `statics weighed PARTS.csv --weighed WEIGHED.csv [--tolerance "5 percent"] [--to NEW.csv] [--json]`.
//!
//! PARTS.csv is the parts list of `statics balance` (ends with `end of the parts`). WEIGHED.csv has part, mass (of one piece, unit in
//! the cell or the heading) and date, and ends with `end of the weighed`. NEW.csv is the parts list with every weighed mass put in
//! the place of its estimate, in kg; it is written only where nothing stands, and only when nothing is Not checked.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::fieldd::write_new;
use crate::roundout::{answer, Out};
use crate::shared;
use crate::tab;
use crate::verdict::{bad, parse_args, percent, read_file, Check};

const USAGE: &str = "usage: statics weighed PARTS.csv --weighed WEIGHED.csv [--tolerance \"5 percent\"] [--to NEW.csv] [--json]\n";
const PARTS: [(&str, &[&str]); 8] = [("part", &["part", "item", "name", "partnumber"]), ("qty", &["qty", "quantity", "count", "number"]), ("mass", &["mass", "weight", "unitmass", "unitweight"]), ("x", &["x", "xposition", "cgx", "xcg", "comx", "xcom"]), ("y", &["y", "yposition", "cgy", "ycg", "comy", "ycom"]), ("z", &["z", "zposition", "cgz", "zcg", "comz", "zcom"]), ("case", &["case", "cases", "loadcase", "loadingcase", "loading"]), ("unit", shared::UNIT_COLUMN)];
const WEIGHED: [(&str, &[&str]); 4] = [("part", &["part", "item", "name", "partnumber"]), ("mass", &["mass", "weight", "unitmass"]), ("date", &["date", "weighedon"]), ("unit", shared::UNIT_COLUMN)];

fn kinds(c: &str) -> &'static [Kind] {
    match c {
        "mass" => &[Kind::MASS],
        "x" | "y" | "z" => &[Kind::LENGTH],
        "qty" => &[Kind::NUMBER],
        _ => &[],
    }
}

fn quoted(s: &str) -> String {
    if s.contains([',', ';', '"', '\t', '\n']) || s.starts_with('#') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn run(parts: &str, weighed: &str, tol: Option<f64>, to: Option<&str>) -> Result<Out, String> {
    let p = tab::read_with(parts, "end of the parts", "parts list", &PARTS, kinds)?;
    let w = tab::read_with(weighed, "end of the weighed", "table of weighed masses", &WEIGHED, kinds)?;
    let (Some(_), Some(mass_at)) = (p.at[0], p.at[2]) else { return Err("the parts list needs the columns part and mass.".into()) };
    if w.at[0].is_none() || w.at[1].is_none() || w.at[2].is_none() {
        return Err("the table of weighed masses needs the columns part, mass and date.".into());
    }
    if p.at[6].is_some() {
        return Err("the parts list has a case column: its rows belong to different loadings, so they are not added up or given one weighed mass. Weigh against a list without cases.".into());
    }
    let mut o = Out { title: "Weighed masses against the estimates".into(), ..Out::default() };
    let mut scale: std::collections::BTreeMap<String, (f64, String, bool)> = Default::default();
    for r in &w.rows {
        let name = w.cell(r, 0).to_lowercase();
        if name.is_empty() {
            return Err(format!("line {} of the weighed masses: the part is blank.", r.line));
        }
        // A table of weighed masses has no quantity, so its unit column is that of the mass.
        let m = shared::mass_said(w.cell(r, 1), w.cell(r, 3), true, &w.units[1], "a unit in the heading").map_err(|e| format!("line {} of the weighed masses: {e}", r.line))?;
        if m <= 0. {
            return Err(format!("line {} of the weighed masses: the mass has to be more than 0.", r.line));
        }
        shared::date("date", w.cell(r, 2)).map_err(|e| format!("line {} of the weighed masses: {e}", r.line))?;
        if scale.insert(name, (m, w.cell(r, 2).to_string(), false)).is_some() {
            return Err(format!("line {}: \"{}\" was weighed twice. Keep the one that holds.", r.line, w.cell(r, 0)));
        }
    }
    let (mut old, mut new, mut est_of_weighed, mut meas, mut full, mut still) = (0., 0., 0., 0., true, 0usize);
    let mut heads = p.heads.clone();
    heads[mass_at] = "mass (kg)".into();
    let of_mass = shared::unit_is_of_mass(&p, 7, 2, Some(1));
    let mut csv = heads.iter().map(|h| quoted(h)).collect::<Vec<_>>().join(",") + "\n";
    let mut list = vec![];
    for r in &p.rows {
        let name = p.cell(r, 0).to_string();
        let q = if p.at[1].is_some() { shared::plain(p.cell(r, 1), "quantity").ok().filter(|q| *q >= 1. && q.fract() == 0.) } else { Some(1.) };
        // A unit that can be that of the quantity stops here also with no estimate: 2 with lb is not two pieces of the weighed mass.
        let said = p.cell(r, 7);
        if !of_mass && !shared::pieces(said) {
            return Err(format!("line {}: the unit \"{said}\" can be that of the quantity, which is then not a number of pieces. Name the column mass unit, or put the unit of the mass in its heading or its cell.", r.line));
        }
        let est = if p.cell(r, 2).is_empty() { None } else { Some(shared::mass_said(p.cell(r, 2), p.cell(r, 7), of_mass, &p.units[2], "a unit in the heading").map_err(|e| format!("line {}: {e}", r.line))?) };
        if est.is_some_and(|e| e <= 0.) {
            return Err(format!("line {}: the estimate has to be more than 0.", r.line));
        }
        let found = scale.get_mut(&name.to_lowercase()).map(|s| {
            s.2 = true;
            (s.0, s.1.clone())
        });
        let used = found.as_ref().map(|f| f.0).or(est);
        match (q, used) {
            (Some(q), Some(m)) => {
                new += q * m;
                match est {
                    Some(e) => old += q * e,
                    None => full = false,
                }
                if let (Some((m, date)), Some(e)) = (&found, est) {
                    est_of_weighed += q * e;
                    meas += q * m;
                    let gap = (m - e) / e * 100.;
                    o.lines.push(format!("{name}: estimate {} kg, weighed {} kg on {date}: gap {} kg ({} percent) each, {} pieces", number(e), number(*m), number(m - e), number(gap), number(q)));
                    list.push(json!({"part": name, "estimate_kg": e, "weighed_kg": m, "gap_kg": m - e, "gap_percent": gap, "qty": q}));
                    if let Some(t) = tol {
                        o.checks.push(Check::at_most(format!("{name}, line {}", r.line), gap.abs(), t, "percent", format!("the weighed mass is {} percent from the estimate, at most {}", number(gap.abs()), number(t))));
                    }
                } else if let Some((m, date)) = &found {
                    if tol.is_some() {
                        o.checks.push(Check::not_checked(format!("{name}, line {}", r.line), "it has no estimate, so its gap cannot be held against the tolerance."));
                    }
                    o.lines.push(format!("{name}: no estimate, weighed {} kg on {date}", number(*m)));
                } else {
                    still += 1;
                }
                let mut cells: Vec<String> = r.fields.iter().map(|c| quoted(c.trim())).collect();
                cells[mass_at] = format!("{m}");
                if let Some(u) = p.at[7].filter(|_| of_mass && !shared::pieces(p.cell(r, 7))) {
                    cells[u] = "kg".into();
                }
                csv += &(cells.join(",") + "\n");
            }
            _ => {
                full = false;
                o.checks.push(Check::not_checked(format!("{name}, line {}", r.line), if q.is_none() { "the quantity is not a whole number of 1 or more." } else { "it has no estimate and was not weighed." }));
            }
        }
    }
    for (name, s) in &scale {
        if !s.2 {
            o.checks.push(Check::not_checked(name.clone(), "it was weighed and is in no row of the parts list."));
        }
    }
    let open = o.checks.iter().any(|c| c.say == crate::margins::Say::NotChecked);
    o.lines.push(format!("Weighed parts: estimate {} kg, weighed {} kg, gap {} kg", number(est_of_weighed), number(meas), number(meas - est_of_weighed)));
    if !open {
        o.lines.push(format!("Total now {} kg{}; {still} row(s) are still estimates", number(new), if full { format!(", before {} kg, gap {} kg", number(old), number(new - old)) } else { String::new() }));
        o.put("total_kg", json!(new));
        o.put("total_before_kg", json!(if full { Some(old) } else { None }));
    }
    o.put("still_estimated_rows", json!(still));
    o.put("parts", json!(list));
    if let Some(to) = to {
        if open {
            o.lines.push(format!("{to} was not written: something is Not checked."));
        } else {
            write_new(to, (csv + "end of the parts\n").as_bytes())?;
            o.lines.push(format!("Written: {to}"));
        }
    }
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--weighed", "--tolerance", "--to"]) { Ok(a) => a, Err(e) => return bad(e) };
    let Some(w) = a.get("--weighed") else { return bad(format!("--weighed is needed.\n{USAGE}")) };
    let tol = match a.get("--tolerance").map(|t| percent("--tolerance", 0, t)).transpose() { Ok(t) if t.is_none_or(|t| t >= 0.) => t, Ok(_) => return bad("--tolerance is 0 or more.".into()), Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|p| run(&p, &read_file(w)?, tol, a.get("--to"))), a.json)
}
