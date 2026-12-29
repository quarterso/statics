//! Rows 173 and 174: the allowable of an alloy, temper, form, thickness and grain direction from a table that you bring, with the
//! A-basis value for a single load path and the B-basis value for a redundant one:
//! `statics allowable TABLE.csv --material 7075 --temper T7351 --form plate --thickness "20 mm" --grain L --property Ftu
//! --path single|redundant [--applied "300 MPa" --factor 1.5] [--json]`.
//!
//! ```text
//! material,temper,form,thickness from (mm),thickness to (mm),grain,property,basis,value (MPa),source
//! 7075,T7351,plate,6.35,25.4,L,Ftu,A,470,our allowables book p. 12
//! end of the allowables
//! ```
//! No allowable is built in: handbooks such as MMPDS are licensed, so the table is yours. The thickness has to lie in the range of a
//! row, both ends included. A single load path takes the A-basis row and a redundant one the B-basis row (the rule of 14 CFR 25.613,
//! from memory, not opened). A missing row is Not checked: one basis is never taken for the other. Rows that match and differ are
//! Not checked too.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::roundout::{answer, Out};
use crate::shared::cell;
use crate::tab;
use crate::verdict::{bad, parse_args, plain_number, quantity, read_file, Check};

pub const END: &str = "end of the allowables";
const USAGE: &str = "usage: statics allowable TABLE.csv --material M --temper T --form F --thickness \"20 mm\" --grain L --property Ftu --path single|redundant [--applied \"300 MPa\" --factor 1.5] [--json]\n";
const COLUMNS: [(&str, &[&str]); 10] = [
    ("material", &["material", "alloy"]),
    ("temper", &["temper"]),
    ("form", &["form", "productform"]),
    ("thickness from", &["thicknessfrom", "from"]),
    ("thickness to", &["thicknessto", "to"]),
    ("grain", &["grain", "graindirection", "direction"]),
    ("property", &["property"]),
    ("basis", &["basis"]),
    ("value", &["value", "allowable"]),
    ("source", &["source", "reference"]),
];
const OPTIONS: [&str; 9] = ["--material", "--temper", "--form", "--thickness", "--grain", "--property", "--path", "--applied", "--factor"];

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &OPTIONS) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<Out, String> {
        let want = |k: &str| a.get(k).map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| format!("{k} is needed.\n{USAGE}"));
        let (material, temper, form, grain, property) = (want("--material")?, want("--temper")?, want("--form")?, want("--grain")?, want("--property")?);
        let thick = quantity("--thickness", want("--thickness")?, Kind::LENGTH)?;
        if thick <= 0. {
            return Err("--thickness has to be more than 0.".into());
        }
        let basis = match want("--path")?.to_lowercase().as_str() {
            "single" => "A",
            "redundant" => "B",
            other => return Err(format!("--path \"{other}\" is not known: single or redundant.")),
        };
        let applied = match (a.get("--applied"), a.get("--factor")) {
            (Some(s), Some(f)) => {
                let (s, f) = (quantity("--applied", s, Kind::PRESSURE)?, plain_number("--factor", f)?);
                if s <= 0. || f < 1. {
                    return Err("--applied has to be more than 0, and --factor 1 or more.".into());
                }
                Some((s, f))
            }
            (None, None) => None,
            _ => return Err("--applied and --factor go together.".into()),
        };
        let t = tab::read_with(&read_file(&a.file)?, END, "allowables table", &COLUMNS, |c| match c { "thickness from" | "thickness to" => &[Kind::LENGTH], "value" => &[Kind::PRESSURE], _ => &[] })?;
        let mut found: Vec<(f64, String, usize)> = vec![];
        let mut others = vec![];
        for r in &t.rows {
            let at = |e: String| format!("line {}: {e}", r.line);
            let from = cell(t.cell(r, 3), Kind::LENGTH, &t.units[3], "thickness from", "a unit in the heading").map_err(at)?;
            let to = cell(t.cell(r, 4), Kind::LENGTH, &t.units[4], "thickness to", "a unit in the heading").map_err(at)?;
            let value = cell(t.cell(r, 8), Kind::PRESSURE, &t.units[8], "value", "a unit in the heading").map_err(at)?;
            let row_basis = t.cell(r, 7).to_uppercase();
            if !(from >= 0. && to >= from && value > 0.) {
                return Err(at("the thickness range or the value is not one.".into()));
            }
            if !["A", "B", "S"].contains(&row_basis.as_str()) {
                return Err(at(format!("the basis \"{row_basis}\" is not A, B or S.")));
            }
            if t.cell(r, 9).is_empty() {
                return Err(at("the value has no source.".into()));
            }
            let same = [(0, material), (1, temper), (2, form), (5, grain), (6, property)].iter().all(|(c, w)| t.cell(r, *c).eq_ignore_ascii_case(w));
            if !same || thick < from * (1. - 1e-9) || thick > to * (1. + 1e-9) {
                continue;
            }
            if row_basis == basis {
                found.push((value, t.cell(r, 9).to_string(), r.line));
            } else {
                others.push(row_basis);
            }
        }
        let mut o = Out { title: format!("{property} of {material} {temper} {form}, {} mm, grain {grain}: {basis}-basis", number(thick * 1e3)), ..Out::default() };
        o.put("basis", json!(basis));
        match found.as_slice() {
            [] => {
                let have = if others.is_empty() { "the table has no row for this material, temper, form, thickness, grain and property".to_string() } else { format!("the table has {} basis only, and it is not taken for {basis}", others.join(" and ")) };
                o.checks.push(Check::not_checked("allowable", format!("no {basis}-basis value: {have}.")));
            }
            [first, rest @ ..] if rest.iter().all(|r| r.0 == first.0) => {
                o.lines.push(format!("{basis}-basis {property}: {} MPa (line {}, {}).", number(first.0 * 1e-6), first.2, first.1));
                o.put("value_mpa", json!(first.0 * 1e-6));
                o.put("source", json!(first.1));
                match applied {
                    Some((s, f)) => o.checks.push(Check::with_margin("margin", first.0 / (f * s) - 1., 1., "MS", format!("{} MPa x {} against {} MPa", number(s * 1e-6), number(f), number(first.0 * 1e-6)))),
                    None => {}
                }
            }
            several => o.checks.push(Check::not_checked("allowable", format!("rows {} match and give different values: correct the table.", several.iter().map(|r| r.2.to_string()).collect::<Vec<_>>().join(", ")))),
        }
        o.notes.push("The value is the one of your table. Temperature, moisture and other knock-downs are not applied.".into());
        Ok(o)
    };
    answer(run(), a.json)
}
