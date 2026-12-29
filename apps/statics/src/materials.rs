//! Row 85: compare materials on strength, stiffness, mass and cost, with the performance index of a tie, a beam or a plate, from values that you type:
//! `statics materials TABLE.csv --shape tie|beam|plate --limited-by stiffness|strength [limits] [--json]`.
//!
//! ```text
//! material,modulus (GPa),strength (MPa),density (kg/m3),cost per kg
//! alloy A,70,275,2700,3.1
//! alloy B,205,350,7850,1.2
//! end of the materials
//! ```
//! One row for each material; the values are yours (a material card, a test, a supplier) and Statics has no table of them. A cell may carry its unit ("70 GPa");
//! a cell without one takes the unit of its heading, and with neither it is refused. The strength is the strength that you design to (yield, or what you
//! say). A blank cell is not 0: the material is Not checked where that value is needed. The cost is per kg, in the unit that `--cost-unit` names (EUR/kg, say);
//! it is needed only when the table has a cost column.
//! The performance index M is the one that makes the part lightest for the same stiffness or strength, its length and loads fixed and its section free: a tie
//! (stiffness E / rho, strength strength / rho), a beam of a fixed section shape (stiffness E^(1/2) / rho, strength strength^(2/3) / rho) and a plate with free thickness
//! (stiffness E^(1/3) / rho, strength strength^(1/2) / rho): the usual indices of Ashby, derived from the mass of the part and not read from a table. A higher M is a lighter part.
//! The relative mass of a material is the best M over its M (1 for the lightest) and the relative cost is the smallest (cost per kg / M) over its own: the cost of the
//! part is its mass times the cost per kg. Both are told, with the rank.
//! Limits, each optional: `--min-strength "250 MPa"`, `--min-stiffness "70 GPa"`, `--max-density "3000 kg/m3"`, `--max-cost 5` (in the cost unit). Each material
//! passes when it meets every limit that was typed, fails when it misses one, and is Not checked when a value that a limit or the index needs is blank.
//! The exit code: 3 when every material fails, 5 when a material is Not checked (a better one may be among them), else 0. Without limits the materials are
//! ranked and nothing passes or fails. Not in this sum: other shapes of loading (buckling, torsion, thermal), joining, availability, and the scatter of the values.

use quarter_units::{number, read, Kind};
use serde_json::json;

use crate::field::bare;
use crate::margins::Say;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, quantity, read_file, Check};

pub const END: &str = "end of the materials";
static PRESSURE: [Kind; 1] = [Kind::PRESSURE];
static DENSITY: [Kind; 1] = [Kind::DENSITY];
const COLUMNS: [(&str, &[&str]); 5] = [
    ("material", &["material", "name", "alloy", "grade"]),
    ("modulus", &["modulus", "e", "youngsmodulus", "stiffness"]),
    ("strength", &["strength", "yield", "yieldstrength", "sy"]),
    ("density", &["density", "rho"]),
    ("cost", &["cost", "costperkg", "price", "priceperkg"]),
];

#[derive(Debug, Clone)]
pub struct Material {
    pub line: usize,
    pub name: String,
    /// Pa, Pa, kg/m3, cost per kg.
    pub modulus: Option<f64>,
    pub strength: Option<f64>,
    pub density: Option<f64>,
    pub cost: Option<f64>,
}

fn cell_value(text: &str, kind: Kind, plain: &str, line: usize, what: &str, name: &str) -> Result<Option<f64>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    if text.contains(',') {
        return Err(format!("line {line}: the {what} of {name} \"{text}\" has a comma. Write it without a comma: it can mean two numbers."));
    }
    let v = read(text, kind, plain).map_err(|e| {
        if e.starts_with("This has to be") && plain.is_empty() && text.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            format!("line {line}: the {what} of {name} \"{text}\" has no unit. Write it in the cell or in the heading: nothing is taken for a missing unit.")
        } else {
            format!("line {line}: the {what} of {name} \"{text}\": {e}")
        }
    })?;
    if !(v.is_finite() && v > 0.) {
        return Err(format!("line {line}: the {what} of {name} has to be more than 0."));
    }
    Ok(Some(v))
}

pub fn parse(text: &str) -> Result<(Vec<Material>, bool), String> {
    let t = tab::read_with(text, END, "materials", &COLUMNS, |c| match c {
        "modulus" | "strength" => &PRESSURE,
        "density" => &DENSITY,
        _ => &[],
    })?;
    if t.at[0].is_none() {
        return Err("the column \"material\" is missing.".into());
    }
    if t.rows.is_empty() {
        return Err("the table has a heading and no material.".into());
    }
    let mut out: Vec<Material> = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0);
        if name.is_empty() {
            return Err(format!("line {}: the name of the material is blank.", r.line));
        }
        if let Some(first) = out.iter().find(|m| m.name.to_lowercase() == name.to_lowercase()) {
            return Err(format!("line {}: the material \"{name}\" is there twice (line {}).", r.line, first.line));
        }
        let get = |k: usize, kind: Kind, what: &str| -> Result<Option<f64>, String> {
            if t.at[k].is_none() {
                return Ok(None);
            }
            cell_value(t.cell(r, k), kind, t.units[k].as_deref().unwrap_or(""), r.line, what, name)
        };
        let cost = if t.at[4].is_some() && !t.cell(r, 4).is_empty() {
            let v = bare("cost", r.line, t.cell(r, 4))?;
            if v <= 0. {
                return Err(format!("line {}: the cost of {name} has to be more than 0.", r.line));
            }
            Some(v)
        } else {
            None
        };
        out.push(Material { line: r.line, name: name.to_string(), modulus: get(1, Kind::PRESSURE, "modulus")?, strength: get(2, Kind::PRESSURE, "strength")?, density: get(3, Kind::DENSITY, "density")?, cost });
    }
    Ok((out, t.at[4].is_some()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Tie,
    Beam,
    Plate,
}

/// The exponent of the property in the index of this shape, for stiffness and for strength.
pub fn exponent(shape: Shape, stiffness: bool) -> f64 {
    match (shape, stiffness) {
        (Shape::Tie, _) => 1.,
        (Shape::Beam, true) => 1. / 2.,
        (Shape::Beam, false) => 2. / 3.,
        (Shape::Plate, true) => 1. / 3.,
        (Shape::Plate, false) => 1. / 2.,
    }
}

pub struct Row {
    pub material: Material,
    pub index: Option<f64>,
    pub rel_mass: Option<f64>,
    pub rel_cost: Option<f64>,
    pub rank: Option<usize>,
    pub check: Check,
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics materials TABLE.csv --shape tie|beam|plate --limited-by stiffness|strength [--min-strength \"250 MPa\"] [--min-stiffness \"70 GPa\"] [--max-density \"3000 kg/m3\"] [--max-cost X] [--cost-unit U] [--json]\n";
    let a = match parse_args(argv, usage, &["--shape", "--limited-by", "--min-strength", "--min-stiffness", "--max-density", "--max-cost", "--cost-unit"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let go = || -> Result<(String, String, i32), String> {
        let shape = match a.get("--shape") {
            Some("tie") => Shape::Tie,
            Some("beam") => Shape::Beam,
            Some("plate") => Shape::Plate,
            Some(o) => return Err(format!("--shape \"{o}\" is not known. Say tie, beam or plate.")),
            None => return Err(format!("--shape is needed: tie, beam or plate. Nothing is taken for a missing one.\n{usage}")),
        };
        let stiff = match a.get("--limited-by") {
            Some("stiffness") => true,
            Some("strength") => false,
            Some(o) => return Err(format!("--limited-by \"{o}\" is not known. Say stiffness or strength.")),
            None => return Err(format!("--limited-by is needed: stiffness or strength. Nothing is taken for a missing one.\n{usage}")),
        };
        let min_strength = a.get("--min-strength").map(|s| quantity("--min-strength", s, Kind::PRESSURE)).transpose()?;
        let min_stiff = a.get("--min-stiffness").map(|s| quantity("--min-stiffness", s, Kind::PRESSURE)).transpose()?;
        let max_density = a.get("--max-density").map(|s| quantity("--max-density", s, Kind::DENSITY)).transpose()?;
        let max_cost = a.number("--max-cost")?;
        for (name, v) in [("--min-strength", min_strength), ("--min-stiffness", min_stiff), ("--max-density", max_density), ("--max-cost", max_cost)] {
            if v.is_some_and(|x| x <= 0.) {
                return Err(format!("{name} has to be more than 0."));
            }
        }
        let text = read_file(&a.file)?;
        let (mats, has_cost) = parse(&text).map_err(|e| format!("{}: {e}", a.file))?;
        let cost_unit = a.get("--cost-unit").map(|s| s.trim().to_string());
        if has_cost && cost_unit.as_deref().map_or(true, |u| u.is_empty()) {
            return Err("the table has a cost column and --cost-unit is not given. Say the unit of the cost per kg, as in --cost-unit EUR/kg: nothing is taken for a missing one.".into());
        }
        if !has_cost && (max_cost.is_some() || cost_unit.is_some()) {
            return Err("--max-cost or --cost-unit is given and the table has no cost column.".into());
        }
        let prop_missing = |col: &str, any: bool| -> Result<(), String> {
            if any { Err(format!("the table has no column \"{col}\", and the index or a limit needs it.")) } else { Ok(()) }
        };
        let col_exists = |f: fn(&Material) -> Option<f64>| mats.iter().any(|m| f(m).is_some());
        // A column that is needed has to be in the table (a blank cell is another matter: that material is Not checked).
        if stiff { prop_missing("modulus", !col_exists(|m| m.modulus))? } else { prop_missing("strength", !col_exists(|m| m.strength))? }
        prop_missing("density", !col_exists(|m| m.density))?;
        if min_strength.is_some() { prop_missing("strength", !col_exists(|m| m.strength))? }
        if min_stiff.is_some() { prop_missing("modulus", !col_exists(|m| m.modulus))? }
        let limits_typed = min_strength.is_some() || min_stiff.is_some() || max_density.is_some() || max_cost.is_some();
        let expo = exponent(shape, stiff);
        let index = |m: &Material| -> Option<f64> {
            let p = (if stiff { m.modulus } else { m.strength })?;
            Some(p.powf(expo) / m.density?)
        };
        let best_index = mats.iter().filter_map(index).fold(f64::NEG_INFINITY, f64::max);
        let cost_part = |m: &Material| -> Option<f64> { Some(m.cost? / index(m)?) };
        let best_cost = mats.iter().filter_map(cost_part).fold(f64::INFINITY, f64::min);
        let mut rows: Vec<Row> = vec![];
        for m in &mats {
            let mut checks: Vec<Check> = vec![];
            let mut missing: Vec<String> = vec![];
            let mut want = |what: &str, v: Option<f64>| {
                if v.is_none() {
                    missing.push(what.to_string());
                }
            };
            want(if stiff { "modulus" } else { "strength" }, if stiff { m.modulus } else { m.strength });
            want("density", m.density);
            if let Some(l) = min_strength {
                want("strength", m.strength);
                if let Some(v) = m.strength {
                    checks.push(Check::at_least("strength", v / l, 1., "", format!("strength {} MPa against at least {} MPa", number(v / 1e6), number(l / 1e6))));
                }
            }
            if let Some(l) = min_stiff {
                want("modulus", m.modulus);
                if let Some(v) = m.modulus {
                    checks.push(Check::at_least("stiffness", v / l, 1., "", format!("modulus {} GPa against at least {} GPa", number(v / 1e9), number(l / 1e9))));
                }
            }
            if let Some(l) = max_density {
                if let Some(v) = m.density {
                    checks.push(Check::at_most("density", v / l, 1., "", format!("density {} kg/m3 against at most {} kg/m3", number(v), number(l))));
                }
            }
            if let Some(l) = max_cost {
                want("cost", m.cost);
                if let Some(v) = m.cost {
                    checks.push(Check::at_most("cost", v / l, 1., "", format!("cost {} against at most {} {}", number(v), number(l), cost_unit.clone().unwrap_or_default())));
                }
            }
            missing.dedup();
            let idx = index(m);
            let say = if checks.iter().any(|c| c.say == Say::Fail) {
                Say::Fail
            } else if !missing.is_empty() {
                Say::NotChecked
            } else {
                Say::Pass
            };
            let tight = checks.iter().filter_map(|c| c.margin).fold(f64::INFINITY, f64::min);
            let fails: Vec<String> = checks.iter().filter(|c| c.say == Say::Fail).map(|c| c.detail.clone()).collect();
            let detail = match say {
                Say::Fail => fails.join("; "),
                Say::NotChecked => format!("the value of {} is blank.", missing.join(" and ")),
                Say::Pass => if limits_typed { "meets every limit that was typed".to_string() } else { "no limit was typed; ranked only".to_string() },
            };
            let check = Check { name: m.name.clone(), say, margin: if tight.is_finite() { Some(tight) } else { None }, unit: if tight.is_finite() { "relative to the limit".into() } else { String::new() }, detail };
            rows.push(Row { material: m.clone(), index: idx, rel_mass: idx.map(|i| best_index / i), rel_cost: cost_part(m).map(|c| c / best_cost), rank: None, check });
        }
        // Rank by the index among the materials that have one.
        let mut order: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].index.is_some()).collect();
        order.sort_by(|x, y| rows[*y].index.unwrap_or(0.).total_cmp(&rows[*x].index.unwrap_or(0.)).then(rows[*x].material.line.cmp(&rows[*y].material.line)));
        for (pos, i) in order.iter().enumerate() {
            rows[*i].rank = Some(pos + 1);
        }
        let (passes, fails, opens) = (rows.iter().filter(|r| r.check.say == Say::Pass).count(), rows.iter().filter(|r| r.check.say == Say::Fail).count(), rows.iter().filter(|r| r.check.say == Say::NotChecked).count());
        let code = if opens > 0 { 5 } else if limits_typed && passes == 0 { 3 } else { 0 };
        let index_name = format!("{} of a {}, limited by {}", if stiff { "stiffness" } else { "strength" }, match shape { Shape::Tie => "tie", Shape::Beam => "beam", Shape::Plate => "plate" }, if stiff { "stiffness" } else { "strength" });
        let formula = format!("M = {}{} / density", if stiff { "modulus" } else { "strength" }, if (expo - 1.).abs() < 1e-12 { String::new() } else if (expo - 0.5).abs() < 1e-12 { "^(1/2)".to_string() } else if (expo - 1. / 3.).abs() < 1e-12 { "^(1/3)".to_string() } else { "^(2/3)".to_string() });
        let notes = vec![
            format!("Index for the lightest part for the same {}: {formula}, in SI units; a higher M is a lighter part. Relative mass 1 is the lightest material of this table.", if stiff { "stiffness" } else { "strength" }),
            "The values are the ones you typed. Statics has no table of materials, and the index leaves out buckling, joining, thermal loads and the scatter of the values.".to_string(),
            if limits_typed { "Without any material that passes the limits the exit code is 3; a material that is Not checked gives 5.".to_string() } else { "No limit was typed: the materials are ranked, and nothing passes or fails.".to_string() },
        ];
        let sorted: Vec<&Row> = {
            let mut v: Vec<&Row> = rows.iter().collect();
            v.sort_by(|x, y| x.rank.unwrap_or(usize::MAX).cmp(&y.rank.unwrap_or(usize::MAX)).then(x.material.line.cmp(&y.material.line)));
            v
        };
        if a.json {
            let mj: Vec<_> = sorted
                .iter()
                .map(|r| json!({"material": r.material.name, "line": r.material.line, "rank": r.rank, "index": r.index, "relative_mass": r.rel_mass, "relative_cost": r.rel_cost, "modulus_pa": r.material.modulus, "strength_pa": r.material.strength, "density_kg_m3": r.material.density, "cost_per_kg": r.material.cost,
                    "result": if limits_typed || r.check.say != Say::Pass { verdict::word(r.check.say) } else { "ranked" }, "margin": r.check.margin, "detail": r.check.detail, "not_checked": if r.check.say == Say::NotChecked { Some(r.check.detail.clone()) } else { None }}))
                .collect();
            let v = json!({"result": verdict::result_word(code), "exit": code, "shape": index_name, "index_formula": formula, "cost_unit": cost_unit, "pass": passes, "fail": fails, "not_checked": opens, "materials": mj, "notes": notes});
            return Ok(pretty(&v, code));
        }
        let mut t = format!("Materials compared by the index for the {index_name}: {formula}\n{} materials: {passes} pass, {fails} fail, {opens} not checked\n", rows.len());
        for r in &sorted {
            let rank = r.rank.map_or("-".to_string(), |k| k.to_string());
            let word = if limits_typed || r.check.say != Say::Pass { verdict::word(r.check.say) } else { "ranked" };
            let cost = r.rel_cost.map_or(String::new(), |c| format!(", relative cost {}", number(c)));
            t += &format!("  {rank}. [{word}] {}: {}{cost}; {}\n", r.material.name, r.rel_mass.map_or("no index (a value is blank)".to_string(), |m| format!("relative mass {}", number(m))), r.check.detail);
        }
        notes.iter().for_each(|x| t += &format!("{x}\n"));
        Ok((t, String::new(), code))
    };
    match go() {
        Ok(x) => x,
        Err(e) => bad(e),
    }
}
