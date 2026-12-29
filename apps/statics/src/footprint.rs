//! Row 95: energy and carbon of a design, from its BOM export: mass of each line times the factor of its material, plus
//! the energy it draws in use. Every factor is yours; a line that cannot be worked stops the total.

use std::collections::BTreeMap;

use quarter_units::{number, read, Kind};

use crate::csv;
use crate::job::Job;
use crate::shared;
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics footprint BOM.csv --factors FACTORS.csv [--power \"5 W\" --hours N --grid KGCO2E_PER_KWH] [--limit KGCO2E] [--json]\n\
FACTORS.csv: material, kgco2e per kg, mj per kg; its last line is: end of the factors";
pub const END: &str = "end of the factors";

fn norm(s: &str) -> String {
    s.trim().replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The unit written in a heading, as in "Mass (kg)" or "Mass [g]".
fn heading(s: &str) -> (String, Option<String>) {
    let t = s.trim();
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let Some(body) = t.strip_suffix(close) {
            if let Some((name, unit)) = body.rsplit_once(open) {
                return (norm(name), Some(unit.trim().to_string()));
            }
        }
    }
    (norm(t), None)
}

fn factors(text: &str) -> Result<BTreeMap<String, (f64, f64)>, String> {
    let rows = csv::parse(text).map_err(|e| format!("factors line {}: {}", e.line, e.message))?;
    if rows.len() < 3 || rows.last().is_none_or(|r| r.fields.join("").trim() != END) {
        return Err(format!("the factors file needs a heading, a material and the last line \"{END}\"."));
    }
    let head: Vec<String> = rows[0].fields.iter().map(|f| norm(f)).collect();
    if head != ["material", "kgco2e per kg", "mj per kg"] {
        return Err("the factors file's heading is: material, kgco2e per kg, mj per kg.".into());
    }
    let mut out = BTreeMap::new();
    for r in &rows[1..rows.len() - 1] {
        if r.fields.len() != 3 {
            return Err(format!("factors line {}: three cells are needed.", r.line));
        }
        let n = |i: usize| crate::field::bare("factor", r.line, &r.fields[i]).and_then(|v| if v >= 0. { Ok(v) } else { Err(format!("factors line {}: a factor is not below 0.", r.line)) });
        if out.insert(norm(&r.fields[0]), (n(1)?, n(2)?)).is_some() {
            return Err(format!("factors line {}: {} is there twice.", r.line, r.fields[0]));
        }
    }
    Ok(out)
}

pub fn run(bom: &str, factor_text: &str, use_: Option<(f64, f64, f64)>, limit: Option<f64>) -> Result<Job, String> {
    let factors = factors(factor_text)?;
    let rows = csv::parse(bom).map_err(|e| format!("BOM line {}: {}", e.line, e.message))?;
    let is = |f: &str, names: &[&str]| names.contains(&heading(f).0.as_str());
    const PART: [&str; 6] = ["part number", "partnumber", "part no", "pn", "number", "item number"];
    let head = rows.iter().take(10).position(|r| r.fields.iter().any(|f| is(f, &PART))).ok_or("no part number column in the first ten lines of the BOM.")?;
    let names = &rows[head].fields;
    let column = |want: &[&str], what: &str| -> Result<usize, String> {
        let found: Vec<usize> = (0..names.len()).filter(|&i| is(&names[i], want)).collect();
        match found[..] {
            [i] => Ok(i),
            [] => Err(format!("the BOM has no {what} column.")),
            _ => Err(format!("the BOM has more than one {what} column.")),
        }
    };
    if names.iter().any(|f| is(f, &["level", "bom level"])) {
        return Err("the BOM is indented (it has a level column), so masses of assemblies and of their parts would be counted twice. Export the parts only.".into());
    }
    let (part, qty, material) = (column(&PART, "part number")?, column(&["quantity", "qty", "qty."], "quantity")?, column(&["material"], "material")?);
    let mass = column(&["mass", "weight", "unit mass", "unit weight"], "mass of one piece (Mass, Weight, Unit Mass)")?;
    let unit = heading(&names[mass]).1;
    // A column named only "unit" is that of the mass where it stands right after it. Elsewhere it is that of the quantity.
    let there = |want: &[&str]| (0..names.len()).find(|&i| is(&names[i], want));
    let plain_unit = there(&["unit", "units", "uom", "unit of measure"]);
    let mass_unit = there(&["mass unit", "weight unit", "massunit", "weightunit"]).or(plain_unit.filter(|&u| u == mass + 1));
    let count_unit = plain_unit.filter(|&u| Some(u) != mass_unit);
    let mut j = Job::new("Energy and carbon of the design");
    let (mut kg, mut co2, mut mj, mut bad) = (0.0, 0.0, 0.0, 0);
    let mut by: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for r in &rows[head + 1..] {
        if r.fields.len() < names.len() {
            return Err(format!("BOM line {}: it has fewer cells than the heading, so it may be cut.", r.line));
        }
        let name = r.fields[part].trim();
        let worked = (|| -> Result<(f64, f64, f64, String), String> {
            let n: f64 = verdict::plain_number("the quantity", &r.fields[qty])?;
            if n <= 0. {
                return Err("the quantity is 0 or less".into());
            }
            let cell = r.fields[mass].trim();
            if cell.is_empty() {
                return Err("its mass is blank".into());
            }
            let mut said_mass = None;
            for (column, of_mass) in [(count_unit, false), (mass_unit, true)] {
                let said = column.map_or("", |u| r.fields[u].trim());
                if !shared::pieces(said) {
                    said_mass = Some(shared::mass_said(cell, said, of_mass, &unit, "a unit in the heading")?);
                }
            }
            let m = match said_mass {
                Some(m) => m,
                None => {
                    let plain = match (read(cell, Kind::NUMBER, "").is_ok(), &unit) {
                        (true, None) => return Err(format!("its mass \"{cell}\" has no unit, in the cell or the heading")),
                        (true, Some(u)) => u.as_str(),
                        (false, _) => "",
                    };
                    read(cell, Kind::MASS, plain).map_err(|e| format!("its mass \"{cell}\": {e}"))?
                }
            };
            if !(m > 0.) || !m.is_finite() {
                return Err("its mass is 0 or less".into());
            }
            let mat = norm(&r.fields[material]);
            let f = factors.get(&mat).ok_or_else(|| if mat.is_empty() { "its material is blank".to_string() } else { format!("there is no factor for {}", r.fields[material].trim()) })?;
            Ok((n * m, n * m * f.0, n * m * f.1, r.fields[material].trim().to_string()))
        })();
        match worked {
            Ok((m, c, e, mat)) => {
                kg += m;
                co2 += c;
                mj += e;
                let at = by.entry(mat).or_default();
                *at = (at.0 + m, at.1 + c);
            }
            Err(why) => {
                bad += 1;
                j.checks.push(Check::not_checked(format!("line {} ({name})", r.line), why));
            }
        }
    }
    if rows.len() == head + 1 {
        return Err("the BOM has no line under its heading.".into());
    }
    j.value("BOM lines", (rows.len() - head - 1) as f64, "");
    j.value("lines not worked", f64::from(bad), "");
    j.value("mass of the lines worked", kg, "kg");
    j.value("material carbon", co2, "kg CO2e");
    j.value("material energy", mj, "MJ");
    for (m, (mass, c)) in &by {
        j.lines.push(format!("[material] {m}: {} kg, {} kg CO2e", number(*mass), number(*c)));
    }
    let mut total = co2;
    if let Some((watt, hours, grid)) = use_ {
        let kwh = watt * hours / 1000.;
        j.value("energy in use", kwh, "kWh");
        j.value("carbon in use", kwh * grid, "kg CO2e");
        total += kwh * grid;
    }
    j.value("total carbon of what was worked", total, "kg CO2e");
    match limit {
        // More of it only adds, so a total already over the limit fails whatever is left.
        Some(l) if bad == 0 || total > l => j.at_most("carbon", total, Some(l), "kg CO2e"),
        Some(_) => j.checks.push(Check::not_checked("carbon", "some lines are not worked, so the total is not known.")),
        None => j.checks.push(Check::not_checked("carbon", "no --limit was given.")),
    }
    j.notes.push("Material only and use as typed: making, transport, scrap and end of life are not counted. The factors are those of your file.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<(String, String, i32), String> {
        let a = verdict::parse_args(argv, USAGE, &["--factors", "--power", "--hours", "--grid", "--limit"])?;
        let use_ = match (a.get("--power"), a.number("--hours")?, a.number("--grid")?) {
            (None, None, None) => None,
            (Some(p), Some(h), Some(g)) => {
                let w = verdict::quantity("--power", p, Kind::POWER)?;
                if w < 0. || h < 0. || g < 0. {
                    return Err("power, hours and grid factor are not below 0.".into());
                }
                Some((w, h, g))
            }
            _ => return Err(format!("--power, --hours and --grid go together.\n{USAGE}")),
        };
        let factors = verdict::read_file(a.get("--factors").ok_or(USAGE)?)?;
        Ok(run(&verdict::read_file(&a.file)?, &factors, use_, a.number("--limit")?).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(verdict::bad)
}
