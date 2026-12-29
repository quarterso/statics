//! Row 150: the results of a flow solver held against a specification: `statics cfd-check FILE.cfd [--json]`.
//!
//! ```text
//! statics cfd 1
//! density = 1.2 kg/m3                       or a column density in every file
//! inlet = intake: intake.csv                one row for each face of the opening
//! outlet = grille: grille.csv
//! inside = cells: cells.csv                 one row for each cell or node of the flow
//! mass balance = 0.5 %                      how much of what comes in may be missing or too much
//! flow = 0.024 kg/s within 5 %              what comes in
//! largest velocity = 12 m/s
//! pressure drop = 150 Pa                    at most, mean of the inlets less mean of the outlets
//! largest pressure = 400 Pa
//! end of the cfd
//! ```
//! Any solver that writes its values as a table will do (ParaView, Fluent, OpenFOAM, SimScale, STAR-CCM+). Columns with their unit in the
//! heading: for openings `area` with `normal velocity` (+ out of the flow), or the area as a vector `area x`, `area y`, `area z` (outwards) with
//! `u`, `v`, `w`; `pressure`; `density`. Inside: `velocity`, or `u`, `v`, `w`; `pressure`. Other columns are left out and told. Each file ends
//! with the line `end of the export`, or the line in the job says how many rows it has: `inlet = intake: intake.csv, rows 1200`.

use std::path::Path;

use quarter_units::{number, units, Kind};

use crate::field::{self, Book, Got};
use crate::heat::{read_table, Table};
use crate::hold::whole;
use crate::job::{read_text, Job};
use crate::shop::fail;
use crate::verdict::{percent, Check};

pub const HEADER: &str = "statics cfd 1";
pub const END: &str = "end of the cfd";
const MASS_FLOW: Kind = Kind([1, 0, -1, 0, 0]);
const COLUMNS: [(&str, &[&str]); 11] = [
    ("area", &["area", "facearea", "areamagnitude"]),
    ("area x", &["areax", "ax", "facearea0", "sfx"]),
    ("area y", &["areay", "ay", "facearea1", "sfy"]),
    ("area z", &["areaz", "az", "facearea2", "sfz"]),
    ("normal velocity", &["normalvelocity", "un", "vn"]),
    ("u", &["u", "ux", "u0", "velocityx", "xvelocity", "velocityi", "velocity0"]),
    ("v", &["v", "uy", "u1", "velocityy", "yvelocity", "velocityj", "velocity1"]),
    ("w", &["w", "uz", "u2", "velocityz", "zvelocity", "velocityk", "velocity2"]),
    ("velocity", &["velocity", "velocitymagnitude", "speed", "magu"]),
    ("pressure", &["pressure", "p", "staticpressure"]),
    ("density", &["density", "rho"]),
];
const KINDS: [Kind; 11] = [Kind::AREA, Kind::AREA, Kind::AREA, Kind::AREA, Kind::SPEED, Kind::SPEED, Kind::SPEED, Kind::SPEED, Kind::SPEED, Kind::PRESSURE, Kind::DENSITY];

struct Sheet {
    name: String,
    file: String,
    t: Table,
    scale: [f64; 11],
}

impl Sheet {
    fn read(g: &Got, dir: &Path) -> Result<Sheet, String> {
        let Some((name, rest)) = g.1.split_once(':') else { return Err(format!("line {}: this line is NAME: FILE.csv.", g.0)) };
        let (file, rows) = match rest.split_once(", rows ") {
            Some((f, n)) => (f.trim(), Some(whole("rows", &(g.0, n.trim().into()), 1, 100_000_000)?)),
            None => (rest.trim(), None),
        };
        let t = read_table(&read_text(&quarter_engine::reach::beside(dir, file).to_string_lossy())?, "end of the export", "export", &COLUMNS, rows, true).map_err(|e| format!("{file}: {e}"))?;
        let mut scale = [1.; 11];
        for k in 0..11 {
            if t.at[k].is_some() {
                scale[k] = match t.units[k].as_deref().map(units) {
                    Some(Some((f, kind))) if kind == KINDS[k] => f,
                    Some(_) => return Err(format!("{file}: the unit of the column {} is not one of {}.", COLUMNS[k].0, KINDS[k].word())),
                    None => return Err(format!("{file}: the heading of {} has no unit. Write it behind the name in brackets, as in pressure (Pa).", COLUMNS[k].0)),
                };
            }
        }
        Ok(Sheet { name: name.trim().into(), file: file.into(), t, scale })
    }

    fn has(&self, k: usize) -> bool {
        self.t.at[k].is_some()
    }

    fn get(&self, row: usize, k: usize) -> Result<f64, String> {
        let r = &self.t.rows[row];
        crate::shared::plain(self.t.cell(r, k), COLUMNS[k].0).map(|v| v * self.scale[k]).map_err(|e| format!("{}, line {}: {e}", self.file, r.line))
    }

    fn speed(&self, row: usize) -> Result<Option<f64>, String> {
        if (5..8).all(|k| self.has(k)) {
            let v = [self.get(row, 5)?, self.get(row, 6)?, self.get(row, 7)?];
            return Ok(Some(crate::beams::dot3(v, v).sqrt()));
        }
        if self.has(8) { self.get(row, 8).map(|v| Some(v.abs())) } else if self.has(4) { self.get(row, 4).map(|v| Some(v.abs())) } else { Ok(None) }
    }
}

/// What passes through one opening: kg/s (+ out), its area, the mean pressure over the area, and how much flows the other way.
struct Opening {
    mass: f64,
    area: f64,
    pressure: Option<f64>,
    back: f64,
}

fn opening(s: &Sheet, density: Option<f64>, out: bool) -> Result<Opening, String> {
    let vector = (1..4).all(|k| s.has(k)) && (5..8).all(|k| s.has(k));
    let normal = s.has(0) && s.has(4);
    if !vector && !normal {
        return Err(format!("{}: an opening needs area and normal velocity, or area x, area y, area z with u, v, w.", s.file));
    }
    if density.is_some() == s.has(10) {
        return Err(format!("{}: the density is either typed or a column of every opening.", s.file));
    }
    let mut o = Opening { mass: 0., area: 0., pressure: None, back: 0. };
    let mut push = 0.;
    for i in 0..s.t.rows.len() {
        let (area, volume) = if normal {
            let a = s.get(i, 0)?;
            (a, a * s.get(i, 4)?)
        } else {
            let (a, u) = ([s.get(i, 1)?, s.get(i, 2)?, s.get(i, 3)?], [s.get(i, 5)?, s.get(i, 6)?, s.get(i, 7)?]);
            (crate::beams::dot3(a, a).sqrt(), crate::beams::dot3(a, u))
        };
        if area <= 0. {
            return Err(format!("{}, line {}: the area has to be more than 0.", s.file, s.t.rows[i].line));
        }
        let rho = match density { Some(d) => d, None => s.get(i, 10)? };
        if rho <= 0. {
            return Err(format!("{}, line {}: the density has to be more than 0.", s.file, s.t.rows[i].line));
        }
        let m = rho * volume;
        o.mass += m;
        o.area += area;
        if (m > 0.) != out {
            o.back += m.abs();
        }
        if s.has(9) {
            push += area * s.get(i, 9)?;
        }
    }
    o.pressure = s.has(9).then(|| push / o.area);
    Ok(o)
}

pub fn run(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "cfd")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut one = |k: &str, kind: Kind| b.once(k)?.map(|g| field::pos(k, &g, kind)).transpose();
    let density = one("density", Kind::DENSITY)?;
    let fast = one("largest velocity", Kind::SPEED)?;
    let drop = one("pressure drop", Kind::PRESSURE)?;
    let high = b.once("largest pressure")?.map(|g| field::qty("largest pressure", &g, Kind::PRESSURE)).transpose()?;
    let g = b.need("mass balance", "How much of the flow may be missing or too much, as in 0.5 %.")?;
    let slack = percent("mass balance", g.0, &g.1)?;
    if slack < 0. {
        return Err(format!("line {}: the mass balance is 0 % or more.", g.0));
    }
    let flow = b.once("flow")?.map(|g| {
        let (f, by) = g.1.split_once(" within ").ok_or_else(|| format!("line {}: flow = 0.024 kg/s within 5 %.", g.0))?;
        Ok::<_, String>((field::pos("flow", &(g.0, f.into()), MASS_FLOW)?, percent("flow", g.0, by)?))
    }).transpose()?;
    let sheets = |v: Vec<Got>| v.iter().map(|g| Sheet::read(g, dir)).collect::<Result<Vec<_>, _>>();
    let (inlets, outlets, inside) = (sheets(b.many("inlet"))?, sheets(b.many("outlet"))?, sheets(b.many("inside"))?);
    b.finish("title, density, inlet, outlet, inside, mass balance, flow, largest velocity, pressure drop, largest pressure")?;
    if inlets.is_empty() || outlets.is_empty() {
        return Err("an inlet and an outlet are needed: without both nothing can balance.".into());
    }
    let all: Vec<&Sheet> = inlets.iter().chain(&outlets).chain(&inside).collect();
    for (k, s) in all.iter().enumerate() {
        if all[..k].iter().any(|o| o.name == s.name || o.file == s.file) {
            return Err(format!("\"{}\" or its file {} is there twice.", s.name, s.file));
        }
    }
    let mut j = Job::new(format!("Flow results against the specification {title}"));
    let mut side = |list: &[Sheet], out: bool| -> Result<(f64, f64, Option<f64>, f64), String> {
        let (mut mass, mut area, mut push, mut back) = (0., 0., Some(0.), 0.);
        for s in list {
            let o = opening(s, density, out)?;
            j.value(format!("{}, flow {}", s.name, if out { "out" } else { "in" }), if out { o.mass } else { -o.mass }, "kg/s");
            j.value(format!("{}, area", s.name), o.area * 1e6, "mm²");
            if let Some(p) = o.pressure {
                j.value(format!("{}, mean pressure", s.name), p, "Pa");
            }
            mass += o.mass;
            back += o.back;
            push = push.zip(o.pressure).map(|(a, p)| a + p * o.area);
            area += o.area;
        }
        Ok((mass, area, push.map(|p| p / area), back))
    };
    let (came, _, before, back_in) = side(&inlets, false)?;
    let (left, _, after, back_out) = side(&outlets, true)?;
    let came = -came;
    if came <= 0. {
        return Err("nothing flows in through the inlets. The velocity or the area has to be + out of the flow, so - at an inlet.".into());
    }
    let off = (left - came).abs() / came * 100.;
    j.checks.push(Check::at_most("mass balance", off, slack, "%", format!("{} kg/s in and {} kg/s out: {} % apart, at most {} %", number(came), number(left), number(off), number(slack))));
    for (name, back) in [("inlets", back_in), ("outlets", back_out)] {
        if back > 1e-3 * came {
            j.lines.push(format!("{} % of the flow goes the wrong way through a part of the {name}: a boundary that stands in a whirl.", number(back / came * 100.)));
        }
    }
    if let Some((want, by)) = flow {
        j.checks.push(Check::at_most("flow", (came / want - 1.).abs() * 100., by, "%", format!("{} kg/s against {} kg/s", number(came), number(want))));
    }
    // The fastest and the highest over every file that has them. Openings alone do not show the inside.
    let mut speed: Option<(f64, String)> = None;
    let mut press: Option<(f64, String)> = None;
    for s in &all {
        for i in 0..s.t.rows.len() {
            let here = || format!("{}, line {}", s.file, s.t.rows[i].line);
            if let Some(v) = s.speed(i)? {
                if speed.as_ref().is_none_or(|x| v > x.0) {
                    speed = Some((v, here()));
                }
            }
            if s.has(9) {
                let p = s.get(i, 9)?;
                if press.as_ref().is_none_or(|x| p > x.0) {
                    press = Some((p, here()));
                }
            }
        }
    }
    let (moving, pressed) = (!inside.is_empty() && inside.iter().all(|s| s.has(8) || (5..8).all(|k| s.has(k))), !inside.is_empty() && inside.iter().all(|s| s.has(9)));
    for (label, found, limit, known, unit) in [("largest velocity", &speed, fast, moving, "m/s"), ("largest pressure", &press, high, pressed, "Pa")] {
        if let Some((v, at)) = found {
            j.value(label, *v, unit);
            j.lines.push(format!("{label}: {} {unit} at {at}", number(*v)));
        }
        let Some(l) = limit else { continue };
        j.checks.push(match found {
            Some((v, at)) if *v > l => fail(label, format!("{} {unit} at {at}, at most {} {unit}", number(*v), number(l))),
            Some((v, _)) if known => Check::at_most(label, *v, l, unit, format!("{} {unit} against {} {unit}", number(*v), number(l))),
            _ => Check::not_checked(label, "not every file of the inside has it, or there is none: the largest may stand where nothing was read."),
        });
    }
    let fall = before.zip(after).map(|(a, b)| a - b);
    if let Some(d) = fall {
        j.value("pressure drop", d, "Pa");
    }
    if let Some(l) = drop {
        j.checks.push(match fall {
            Some(d) if d >= 0. => Check::at_most("pressure drop", d, l, "Pa", format!("{} Pa against {} Pa", number(d), number(l))),
            Some(d) => Check::not_checked("pressure drop", format!("{} Pa: the outlets stand higher than the inlets. Look for a mistaken file or a fan between them.", number(d))),
            None => Check::not_checked("pressure drop", "an opening has no pressure column."),
        });
    }
    let mut told: Vec<String> = all.iter().filter(|s| !s.t.not_used.is_empty()).map(|s| format!("{}: {}", s.file, s.t.not_used.join(", "))).collect();
    told.dedup();
    if !told.is_empty() {
        j.notes.push(format!("Columns that were not used: {}.", told.join("; ")));
    }
    j.notes.push("Pressures are means over the area, of the kind that the files hold (static or total, gauge or absolute): it has to be one kind in all. A result that holds here can still be wrong: the mesh, the turbulence model and whether the solve settled are not in these files.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::rowsb::one_file_in("cfd-check", argv, run)
}
