//! Row 228: weight and balance roll-up of a parts list: `statics balance PARTS.csv [--mass-unit kg] [--length-unit mm] [--json]`.
//!
//! One part in a row: part, qty, mass, x, y, z. The mass is of one piece, and x, y, z are where its centre of mass is, from the
//! origin of the drawing; the pieces of a quantity are taken to be in the same place. The total mass is Σ qty · mass, the moments are
//! Σ qty · mass · x (and y, z), and the centre is a moment over the total mass. Cells may carry their units (2 lb, 120 mm, 0.3 m) and
//! are converted; a cell without a unit uses that of its heading, "mass (kg)", or --mass-unit or --length-unit, and without those the row is Not checked: no unit is assumed.
//! A column `unit` right after the mass (or `mass unit` anywhere) says the unit of the mass of its row, so pounds and ounces can stand in one list.
//! A blank mass or position is Not checked and named, never 0. A quantity that is blank, 0, negative or not a whole number is Not
//! checked too. With no quantity column every part counts once, and the answer says so. When a row is Not checked the totals are
//! only those of the rows that were complete, and the answer is Not checked: a total over missing parts is not the total.
//! The table ends with the line `end of the parts`.
//! Round ten: an optional column `case` names the loadings that a part belongs to, divided by `|` (`all` for every loading), and `--case NAME` rolls up
//! one loading; `statics cg` uses this for its loading cases. A list with a case column and no `--case` is refused: it would add the loadings up.

use quarter_units::{number, read, units, Kind};
use serde_json::json;

use crate::shared;
use crate::tab;

pub const END: &str = "end of the parts";

const COLUMNS: [(&str, &[&str]); 8] = [
    ("part", &["part", "item", "name", "partnumber"]),
    ("qty", &["qty", "quantity", "count", "number"]),
    ("mass", &["mass", "weight", "unitmass", "unitweight"]),
    ("x", &["x", "xposition", "cgx", "xcg", "comx", "xcom"]),
    ("y", &["y", "yposition", "cgy", "ycg", "comy", "ycom"]),
    ("z", &["z", "zposition", "cgz", "zcg", "comz", "zcom"]),
    ("case", &["case", "cases", "loadcase", "loadingcase", "loading"]),
    ("unit", shared::UNIT_COLUMN),
];

/// Whether a cell of the case column names a case: the cases are divided by `|`, and the word `all` stands for every case.
fn in_case(cell: &str, case: &str) -> bool {
    cell.split('|').map(str::trim).any(|w| w.eq_ignore_ascii_case("all") || w.eq_ignore_ascii_case(case))
}

/// The cases that a parts list with a case column names, in the order in which they first stand (`all` is not a case).
pub fn case_names(text: &str) -> Result<Vec<String>, String> {
    let t = tab::read_with(text, END, "parts list", &COLUMNS, |c| match c { "mass" => &[Kind::MASS], "x" | "y" | "z" => &[Kind::LENGTH], "qty" => &[Kind::NUMBER], _ => &[] })?;
    if t.at[6].is_none() { return Err("the parts list has no case column.".into()) }
    let mut names: Vec<String> = vec![];
    for r in &t.rows {
        for w in t.cell(r, 6).split('|').map(str::trim).filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case("all")) {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(w)) { names.push(w.to_string()) }
        }
    }
    Ok(names)
}

#[derive(Debug, Clone)]
pub struct Row {
    pub line: usize,
    pub part: String,
    pub qty: f64,
    pub mass: f64,
    pub pos: [f64; 3],
}

/// A sum that keeps the small digits (Neumaier).
#[derive(Default, Clone, Copy)]
struct Sum {
    s: f64,
    c: f64,
    abs: f64,
}

impl Sum {
    fn add(&mut self, v: f64) {
        let t = self.s + v;
        self.c += if self.s.abs() >= v.abs() { (self.s - t) + v } else { (v - t) + self.s };
        self.s = t;
        self.abs += v.abs();
    }
    fn get(&self) -> f64 { self.s + self.c }
}

pub struct Rollup {
    pub rows: Vec<Row>,
    pub open: Vec<(usize, String, String)>,
    pub qty_column: bool,
    pub mass: f64,
    pub moment: [f64; 3],
    pub centre: [Option<f64>; 3],
    pub repeated: Vec<String>,
}

fn cell(text: &str, kind: Kind, default: &Option<String>, name: &str) -> Result<f64, String> {
    let bare = read(text, Kind::NUMBER, "").is_ok();
    let plain = match (bare, default) {
        (true, None) => return Err(format!("the {name} \"{text}\" has no unit. Write it in the cell or in the heading, or say --{} for the whole table. No unit is assumed.", if kind == Kind::MASS { "mass-unit kg" } else { "length-unit mm" })),
        (true, Some(u)) => u.as_str(),
        (false, _) => "",
    };
    read(text, kind, plain).map_err(|e| format!("the {name} \"{text}\": {e}"))
}

pub fn roll(text: &str, mass_unit: &Option<String>, length_unit: &Option<String>) -> Result<Rollup, String> {
    roll_case(text, mass_unit, length_unit, None)
}

/// The roll-up of one loading case: only the rows of the case column that name it (or `all`) are counted. A blank case cell is Not checked.
/// Without a case a list that has a case column is refused: its rows would be added up over every loading at once.
pub fn roll_case(text: &str, mass_unit: &Option<String>, length_unit: &Option<String>, case: Option<&str>) -> Result<Rollup, String> {
    let t = tab::read_with(text, END, "parts list", &COLUMNS, |c| match c { "mass" => &[Kind::MASS], "x" | "y" | "z" => &[Kind::LENGTH], "qty" => &[Kind::NUMBER], _ => &[] })?;
    // The heading and the command have to agree: which of the two is right is not known here.
    let unit = |k: usize, given: &Option<String>| -> Result<Option<String>, String> {
        match (&t.units[k], given) {
            (Some(h), Some(g)) if units(h) != units(g) => Err(format!("the heading \"{}\" says {h}, and the command says {g}.", t.heads[t.at[k].unwrap()])),
            (h, g) => Ok(h.clone().or(g.clone())),
        }
    };
    let (mass_unit, length_units) = (unit(2, mass_unit)?, [unit(3, length_unit)?, unit(4, length_unit)?, unit(5, length_unit)?]);
    for (k, c) in COLUMNS.iter().enumerate() {
        if t.at[k].is_none() && c.0 != "qty" && c.0 != "part" && c.0 != "case" && c.0 != "unit" { return Err(format!("the column \"{}\" is missing.", c.0)) }
    }
    if t.rows.is_empty() { return Err("the parts list has a heading and no part.".into()) }
    if t.at[6].is_some() && case.is_none() { return Err("the parts list has a case column, so its rows belong to different loadings. Say which one with --case NAME.".into()) }
    if t.at[6].is_none() && case.is_some() { return Err("--case needs a case column in the parts list.".into()) }
    let qty_column = t.at[1].is_some();
    let of_mass = shared::unit_is_of_mass(&t, 7, 2, Some(1));
    let (mut rows, mut open) = (vec![], vec![]);
    let (mut m, mut mom) = (Sum::default(), [Sum::default(); 3]);
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut repeated = vec![];
    for r in &t.rows {
        let name = { let p = t.cell(r, 0); if p.is_empty() { format!("(line {})", r.line) } else { p.to_string() } };
        if let Some(c) = case {
            let cs = t.cell(r, 6);
            if cs.is_empty() { open.push((r.line, name.clone(), "the case is blank. A blank is not every case: write all.".into())); continue }
            if !in_case(cs, c) { continue }
        }
        let one = || -> Result<Row, String> {
            if t.cell(r, 0).is_empty() && t.at[0].is_some() { return Err("the part name is blank.".into()) }
            let qty = if qty_column {
                let q = t.cell(r, 1);
                if q.is_empty() { return Err("the quantity is blank. A blank is not 1.".into()) }
                let v = read(q, Kind::NUMBER, "").map_err(|e| format!("the quantity \"{q}\": {e}"))?;
                if v < 1. || v.fract() != 0. { return Err(format!("the quantity \"{q}\" is not a whole number of 1 or more.")) }
                v
            } else { 1. };
            let ms = t.cell(r, 2);
            if ms.is_empty() { return Err("the mass is blank. A blank is not 0.".into()) }
            let mass = if t.at[7].is_some() {
                shared::mass_said(ms, t.cell(r, 7), of_mass, &mass_unit, "--mass-unit kg")?
            } else {
                cell(ms, Kind::MASS, &mass_unit, "mass")?
            };
            if mass <= 0. { return Err(format!("the mass \"{ms}\" is 0 or negative. A 0 may mean that nobody entered it.")) }
            let mut pos = [0.; 3];
            for (k, axis) in ["x", "y", "z"].iter().enumerate() {
                let s = t.cell(r, 3 + k);
                if s.is_empty() { return Err(format!("the {axis} position is blank. A blank is not 0.")) }
                pos[k] = cell(s, Kind::LENGTH, &length_units[k], &format!("{axis} position"))?;
            }
            if !(qty * mass).is_finite() || pos.iter().any(|p| !(qty * mass * p).is_finite()) { return Err("the numbers are too large: a moment is not a number.".into()) }
            Ok(Row { line: r.line, part: name.clone(), qty, mass, pos })
        };
        match one() {
            Ok(row) => {
                m.add(row.qty * row.mass);
                for k in 0..3 { mom[k].add(row.qty * row.mass * row.pos[k]) }
                rows.push(row);
            }
            Err(why) => open.push((r.line, name.clone(), why)),
        }
        if !t.cell(r, 0).is_empty() {
            if let Some(first) = seen.insert(t.cell(r, 0).to_lowercase(), r.line) { if repeated.len() < 20 { repeated.push(format!("\"{}\" is in line {first} and in line {}. Both rows are counted: check that it is not the same part twice.", t.cell(r, 0), r.line)) } }
        }
    }
    let mass = m.get();
    let moment = [mom[0].get(), mom[1].get(), mom[2].get()];
    // Moments that cancel leave a speck: it is 0, to the digits that the terms have.
    let centre = [0, 1, 2].map(|k| if mass > 0. { Some(if moment[k].abs() <= 1e-12 * mom[k].abs { 0. } else { moment[k] / mass }) } else { None });
    Ok(Rollup { rows, open, qty_column, mass, moment, centre, repeated })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics balance PARTS.csv [--mass-unit kg] [--length-unit mm] [--case NAME] [--json]\n";
    let (mut file, mut mu, mut lu, mut js, mut case) = (None, None, None, false, None::<String>);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--mass-unit" | "--length-unit" | "--case" => match it.next() {
                Some(v) => if a == "--mass-unit" { mu = Some(v.clone()) } else if a == "--case" { case = Some(v.clone()) } else { lu = Some(v.clone()) },
                None => return bad(format!("{a} needs a unit.\n{usage}")),
            },
            f if !f.starts_with("--") && file.is_none() => file = Some(f.to_string()),
            _ => return bad(usage.to_string()),
        }
    }
    let Some(file) = file else { return bad(format!("one file is needed.\n{usage}")) };
    for (u, kind, name) in [(&mu, Kind::MASS, "--mass-unit"), (&lu, Kind::LENGTH, "--length-unit")] {
        if let Some(u) = u { if !matches!(units(u), Some((_, k)) if k == kind) { return bad(format!("{name} {u} is not a unit of {}.", if kind == Kind::MASS { "mass" } else { "length" })) } }
    }
    let text = match quarter_report::read_file(&file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let r = match roll_case(&text, &mu, &lu, case.as_deref()) { Ok(r) => r, Err(e) => return bad(format!("{file}: {e}")) };
    let code = if !r.open.is_empty() || r.rows.is_empty() { 5 } else { 0 };
    let all = r.rows.len() + r.open.len();
    if js {
        let c = |k: usize| r.centre[k];
        let v = json!({"result": if code == 0 { "complete" } else { "not checked" }, "exit": code, "parts_in_the_list": all, "parts_counted": r.rows.len(), "pieces_counted": r.rows.iter().map(|x| x.qty).sum::<f64>(), "quantity_column": r.qty_column,
            "total_mass_kg": if r.rows.is_empty() { None } else { Some(r.mass) }, "centre_m": if r.rows.is_empty() { json!(null) } else { json!({"x": c(0), "y": c(1), "z": c(2)}) },
            "moments_kg_m": if r.rows.is_empty() { json!(null) } else { json!({"x": r.moment[0], "y": r.moment[1], "z": r.moment[2]}) },
            "not_checked": r.open.iter().map(|o| json!({"line": o.0, "part": o.1, "reason": o.2})).collect::<Vec<_>>(), "repeated": r.repeated});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mut t = format!("Weight and balance of {} parts, {} pieces, origin of the drawing\n", all, number(r.rows.iter().map(|x| x.qty).sum()));
    if !r.qty_column { t += "There is no quantity column, so every part counts once.\n" }
    if r.rows.is_empty() { t += "No row was complete, so there is no total.\n" } else {
        let c = |k: usize| number(r.centre[k].unwrap_or(0.));
        let which = if r.open.is_empty() { String::new() } else { format!(" of the {} complete part{} only, not of the whole list", r.rows.len(), if r.rows.len() == 1 { "" } else { "s" }) };
        t += &format!("Total mass{which}: {} kg\nCentre of mass: x = {} m, y = {} m, z = {} m\nMoments about the origin: Mx = {} kg·m, My = {} kg·m, Mz = {} kg·m\n", number(r.mass), c(0), c(1), c(2), number(r.moment[0]), number(r.moment[1]), number(r.moment[2]));
    }
    for (line, part, why) in r.open.iter().take(50) { t += &format!("Not checked: line {line}, {part}: {why}\n") }
    if r.open.len() > 50 { t += &format!("Not checked: and {} more rows\n", r.open.len() - 50) }
    if !r.open.is_empty() { t += "The total is not the total of the parts list: rows that are not checked are in none of the numbers.\n" }
    r.repeated.iter().for_each(|x| t += &format!("Note: {x}\n"));
    (t, String::new(), code)
}
