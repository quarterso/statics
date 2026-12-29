//! Row 40: the class of a general tolerance note. `statics general-tolerance DIMS.csv [--shop m] [--class m] [--json]`.
//!
//! ```text
//! name,kind,size,shorter side,allowed
//! overall length,length,50 mm,,0.35 mm
//! corner,radius,4 mm,,1 mm
//! ramp,angle,30 deg,30 mm,1 deg
//! end of the dimensions
//! ```
//! `allowed` is the largest deviation up or down with which the part still works. The coarsest class that keeps every dimension inside
//! it is chosen, but none finer than `--shop`, the finest class that the shop holds without extra care. `--class` holds a note that is
//! already on the drawing against the list.
//!
//! The limits are those of ISO 2768-1:1989. The numbers were read on 2026-12-24 from
//! <https://www.wevolver.com/article/iso-2768-general-tolerances-tables-classes-current-status> and all three tables were compared, cell by
//! cell, with IS 2102 (Part 1):1993, the Indian adoption that prints ISO 2768-1:1989 (<https://law.resource.org/pub/in/bis/S01/is.2102.1.1993.pdf>).
//! Shops for standards list ISO 2768:2026 as its replacement. That edition was not opened and its limits are not here.

use quarter_units::{number, Kind};

use crate::job::Job;
use crate::shared::cell;
use crate::shop::degrees;
use crate::tab;
use crate::verdict::{bad, parse_args, read_file, Check};

const USAGE: &str = "usage: statics general-tolerance DIMS.csv [--shop f|m|c|v] [--class f|m|c|v] [--json]\n";
const END: &str = "end of the dimensions";
const COLUMNS: [(&str, &[&str]); 5] = [("name", &["name", "dimension"]), ("kind", &["kind", "type"]), ("size", &["size", "nominal"]), ("shorter side", &["shorterside", "side"]), ("allowed", &["allowed", "alloweddeviation"])];
const CLASSES: [(&str, &str); 4] = [("f", "fine"), ("m", "medium"), ("c", "coarse"), ("v", "very coarse")];

/// Up to and with this size, mm; the deviation of f, m, c, v in mm. 0 where the standard gives none.
const LENGTHS: [(f64, [f64; 4]); 8] = [
    (3., [0.05, 0.1, 0.2, 0.]),
    (6., [0.05, 0.1, 0.3, 0.5]),
    (30., [0.1, 0.2, 0.5, 1.]),
    (120., [0.15, 0.3, 0.8, 1.5]),
    (400., [0.2, 0.5, 1.2, 2.5]),
    (1000., [0.3, 0.8, 2., 4.]),
    (2000., [0.5, 1.2, 3., 6.]),
    (4000., [0., 2., 4., 8.]),
];
/// External radii and chamfer heights, mm.
const EDGES: [(f64, [f64; 4]); 3] = [(3., [0.2, 0.2, 0.4, 0.4]), (6., [0.5, 0.5, 1., 1.]), (f64::INFINITY, [1., 1., 2., 2.])];
/// Angles, by the length of the shorter side in mm; the deviation in minutes of arc.
const ANGLES: [(f64, [f64; 4]); 5] = [(10., [60., 60., 90., 180.]), (50., [30., 30., 60., 120.]), (120., [20., 20., 30., 60.]), (400., [10., 10., 15., 30.]), (f64::INFINITY, [5., 5., 10., 20.])];

fn row(table: &[(f64, [f64; 4])], v: f64) -> Option<[f64; 4]> {
    // A size in inches can miss a step by its last digit.
    table.iter().find(|r| v <= r.0 * (1. + 1e-9)).map(|r| r.1)
}

struct Dim {
    name: String,
    what: String,
    unit: &'static str,
    allowed: f64,
    /// None where the size is outside the tables.
    classes: Option<[f64; 4]>,
}

fn class(name: &str, s: Option<&str>) -> Result<Option<usize>, String> {
    s.map(|s| CLASSES.iter().position(|c| c.0 == s.trim()).ok_or_else(|| format!("{name} \"{s}\" is not a class. It is f, m, c or v."))).transpose()
}

fn read(text: &str) -> Result<Vec<Dim>, String> {
    let t = tab::read(text, END, "list of dimensions", &COLUMNS)?;
    for k in [0, 1, 2, 4] {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing.", COLUMNS[k].0));
        }
    }
    let mut out: Vec<Dim> = vec![];
    for r in &t.rows {
        let at = |e: String| format!("line {}: {e}", r.line);
        let mm = |s: &str, what: &str| cell(s, Kind::LENGTH, &None, what, "a unit").map(|v| v * 1e3).map_err(at);
        let name = t.cell(r, 0).to_string();
        if name.is_empty() || out.iter().any(|d| d.name == name) {
            return Err(at("every dimension needs a name of its own.".into()));
        }
        let (kind, size, side, allowed) = (t.cell(r, 1).to_lowercase(), t.cell(r, 2), t.cell(r, 3), t.cell(r, 4));
        let d = match kind.as_str() {
            "length" | "radius" | "chamfer" => {
                if !side.is_empty() {
                    return Err(at("a shorter side is for an angle.".into()));
                }
                let v = mm(size, "size")?;
                let table: &[(f64, [f64; 4])] = if kind == "length" { &LENGTHS } else { &EDGES };
                let classes = if v < 0.5 * (1. - 1e-9) { None } else { row(table, v) };
                Dim { name, what: format!("{kind} {} mm", number(v)), unit: "mm", allowed: mm(allowed, "allowed deviation")?, classes }
            }
            "angle" => {
                let a = degrees("size", r.line, size)?;
                let s = mm(side, "shorter side")?;
                if s <= 0. {
                    return Err(at("the shorter side has to be more than 0.".into()));
                }
                Dim { name, what: format!("angle {}°, shorter side {} mm", number(a), number(s)), unit: "deg", allowed: degrees("allowed deviation", r.line, allowed)?, classes: row(&ANGLES, s).map(|c| c.map(|m| m / 60.)) }
            }
            o => return Err(at(format!("the kind \"{o}\" is not known. It is length, radius, chamfer or angle."))),
        };
        if d.allowed <= 0. {
            return Err(at("the allowed deviation has to be more than 0.".into()));
        }
        out.push(d);
    }
    if out.is_empty() {
        return Err("the list has a heading and no dimension.".into());
    }
    Ok(out)
}

/// Whether the class keeps this dimension inside what is allowed. A size outside the tables stops no class: it is told by itself.
fn keeps(d: &Dim, c: usize) -> bool {
    d.classes.is_none_or(|v| v[c] > 0. && v[c] <= d.allowed * (1. + 1e-12))
}

fn run(text: &str, shop: Option<usize>, asked: Option<usize>) -> Result<Job, String> {
    let dims = read(text)?;
    let all = (0..4).rev().find(|c| dims.iter().all(|d| keeps(d, *c)));
    let finest = shop.unwrap_or(0);
    let c = asked.unwrap_or_else(|| all.filter(|c| *c >= finest).unwrap_or(finest));
    let mut j = Job::new(format!("General tolerance ISO 2768-{} ({})", CLASSES[c].0, CLASSES[c].1));
    j.lines.push(match (asked, all) {
        (Some(_), _) => "The class is the one you gave.".to_string(),
        (None, Some(a)) if a >= finest => "This is the coarsest class that covers every dimension inside the tables.".to_string(),
        (None, _) => format!("No class that {} covers every dimension. The ones that fail below need a tolerance of their own.", if shop.is_some() { "the shop holds" } else { "there is" }),
    });
    j.lines.push(format!("Note for the drawing: General tolerances ISO 2768-1:1989, class {}", CLASSES[c].0));
    for d in &dims {
        j.checks.push(match d.classes {
            None => Check::not_checked(&d.name, format!("{}: outside the tables. Write its tolerance beside it.", d.what)),
            Some(v) if v[c] == 0. => Check::not_checked(&d.name, format!("{}: class {} gives no limit at this size. Write its tolerance beside it.", d.what, CLASSES[c].0)),
            Some(v) => Check::at_most(&d.name, v[c], d.allowed, d.unit, format!("{}: ±{} {} by the note, ±{} {} allowed", d.what, number(v[c]), d.unit, number(d.allowed), d.unit)),
        });
    }
    if let Some(s) = shop {
        j.checks.push(if c >= s {
            Check::with_margin("class against the shop", 0., 1., "", format!("the shop holds class {}", CLASSES[s].0))
        } else {
            Check::with_margin("class against the shop", -1., 1., "", format!("the shop holds class {} and the note asks for the finer {}", CLASSES[s].0, CLASSES[c].0))
        });
    }
    j.notes.push("Limits of ISO 2768-1:1989 as its Indian adoption IS 2102 (Part 1):1993 prints them. ISO 2768:2026 is listed as its replacement and its limits are not here: check which edition your drawing names.".into());
    j.notes.push("Lengths, external radii, chamfer heights and angles only. Form and position are not in this note.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let a = match parse_args(argv, USAGE, &["--shop", "--class"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let done = class("--shop", a.get("--shop")).and_then(|s| class("--class", a.get("--class")).map(|c| (s, c))).and_then(|(s, c)| read_file(&a.file).and_then(|t| run(&t, s, c).map_err(|e| format!("{}: {e}", a.file))));
    match done {
        Ok(j) => j.out(a.json),
        Err(e) => bad(e),
    }
}
