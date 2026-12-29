//! What the commands `testreport`, `testplan`, `fmea` and `weighed` share: table cells with a unit column, and a new file that
//! never takes the place of another.

use quarter_units::{number, units, Kind};

use crate::shared::plain;
use crate::tab;

/// A number of a table with its unit from the unit cell: the value in SI units and the kind. `-` is no unit.
pub fn measured(value: &str, unit: &str, what: &str) -> Result<(f64, Kind), String> {
    let v = plain(value, what)?;
    let u = unit.trim();
    if u.is_empty() {
        return Err(format!("the {what} has no unit. Write - when it is a plain count or ratio."));
    }
    let (f, k) = if u == "-" { (1., Kind::NUMBER) } else { units(u).ok_or_else(|| format!("the unit \"{u}\" is not known here."))? };
    Ok((v * f, k))
}

/// Two units can be held against each other: the same kind, and for temperatures the same unit (C and K differ by 273.15).
pub fn comparable(a: &str, b: &str) -> Result<(), String> {
    let kind = |u: &str| if u.trim() == "-" { Some(Kind::NUMBER) } else { units(u.trim()).map(|x| x.1) };
    match (kind(a), kind(b)) {
        (Some(x), Some(y)) if x == y && (x != Kind::HEAT || a.trim() == b.trim()) => Ok(()),
        (Some(x), Some(y)) if x == y => Err(format!("temperatures in {a} and in {b} are not converted here. Write both in the same unit.")),
        _ => Err(format!("the unit {a} does not go with the unit {b}.")),
    }
}

/// A value in SI units, told in the unit of the table.
pub fn told(si: f64, unit: &str) -> String {
    let f = if unit.trim() == "-" { 1. } else { units(unit.trim()).map_or(1., |x| x.0) };
    format!("{}{}", number(si / f), if unit.trim() == "-" { String::new() } else { format!(" {}", unit.trim()) })
}

/// The names that stand in a column of a table, each once, in the order of the file.
pub fn names(t: &tab::Table, col: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for r in &t.rows {
        let n = t.cell(r, col).to_string();
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// A file that is written only when nothing stands at its path (a link included).
pub fn write_new(path: &str, bytes: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
        .map_err(|e| format!("{path} was not written: {e}"))
}
