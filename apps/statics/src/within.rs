//! Row 24: does the layout fit its product envelope. The extent of a STEP or STL model, as placed in its file, against a
//! box of the sizes allowed, and with its corner given, against the place too.

use std::path::Path;

use quarter_solid::Size;
use quarter_units::{number, Kind};

use crate::job::Job;
use crate::margins::Say;
use crate::sag;
use crate::shop::fail;
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics within MODEL.step|MODEL.stl --envelope \"200 mm; 100 mm; 50 mm\" [--corner \"0 mm; 0 mm; 0 mm\"] [--stl-unit mm|in] [--json]";
const AXES: [&str; 3] = ["X", "Y", "Z"];

fn three(what: &str, s: &str) -> Result<[f64; 3], String> {
    let v: Vec<&str> = s.split(';').map(str::trim).collect();
    if v.len() != 3 {
        return Err(format!("{what} is X; Y; Z, each with its unit."));
    }
    let q = |t: &str| verdict::quantity(what, t, Kind::LENGTH).map(|m| m * 1000.);
    Ok([q(v[0])?, q(v[1])?, q(v[2])?])
}

pub fn run(name: &str, bytes: &[u8], size: [f64; 3], corner: Option<[f64; 3]>, stl_unit: Option<&str>) -> Result<Job, String> {
    let model = quarter_solid::read(name, bytes)?;
    // Its parts may have units of their own, so one unit for the whole file is not taken from the command line.
    if model.size == Size::Assumed && crate::clash::is_step(name) {
        return Err("the STEP file does not say its unit of length, so its size is not known. Export it again with its unit.".into());
    }
    let scale = match (model.size, stl_unit) {
        (Size::Said, None) => 1.,
        (Size::Said, Some(_)) => return Err("the file says its own unit, so --stl-unit is not taken.".into()),
        (Size::Assumed, Some("mm")) => 1.,
        (Size::Assumed, Some("in")) => 25.4,
        (Size::Assumed, _) => return Err("the file says no unit. Say --stl-unit mm or --stl-unit in.".into()),
    };
    // Only the points that faces use.
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    let mut far: Vec<(String, [f64; 3], [f64; 3])> = vec![];
    // Each triangle's reach along each axis, and how far the true surface may stand beyond it.
    let mut reach: Vec<([f64; 3], [f64; 3], f64)> = vec![];
    for b in &model.bodies {
        let (mut l, mut h) = ([f64::MAX; 3], [f64::MIN; 3]);
        let tris: Vec<sag::T> = b.faces.clone().map(|f| model.corners(f).map(|p| p.map(|v| f64::from(v) * scale))).collect();
        for (t, s) in tris.iter().zip(sag::of(&tris)) {
            let (mut tl, mut th) = ([f64::MAX; 3], [f64::MIN; 3]);
            for p in t {
                for k in 0..3 {
                    tl[k] = tl[k].min(p[k]);
                    th[k] = th[k].max(p[k]);
                }
            }
            for k in 0..3 {
                l[k] = l[k].min(tl[k]);
                h[k] = h[k].max(th[k]);
            }
            reach.push((tl, th, s));
        }
        for k in 0..3 {
            lo[k] = lo[k].min(l[k]);
            hi[k] = hi[k].max(h[k]);
        }
        far.push((b.name.clone(), l, h));
    }
    if lo[0] > hi[0] {
        return Err("there is no face in the model.".into());
    }
    let span = [0, 1, 2].map(|k| hi[k] - lo[k]);
    // A 3MF says its unit too, and is no STEP file.
    let gaps = if crate::clash::is_step(name) { quarter_solid::step::left_out(&String::from_utf8_lossy(bytes))? } else { vec![] };
    // The numbers of a model are single precision.
    let float = 0.001 + 2e-7 * span.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut j = Job::new("Fit in the envelope");
    for k in 0..3 {
        j.value(format!("extent {}", AXES[k]), span[k], "mm");
        j.value(format!("least {}", AXES[k]), lo[k], "mm");
    }
    for k in 0..3 {
        // The room left: on the size alone, or the nearer of the two walls when the place is given.
        // How far beyond the triangles the true surface may stand, at each end.
        let below = reach.iter().map(|t| t.2 - (t.0[k] - lo[k])).fold(0.0f64, f64::max);
        let above = reach.iter().map(|t| t.2 - (hi[k] - t.1[k])).fold(0.0f64, f64::max);
        let (room, unsure) = match corner {
            None => (size[k] - span[k], size[k] - span[k] - below - above < float),
            Some(c) => {
                let (a, b) = (lo[k] - c[k], c[k] + size[k] - hi[k]);
                (a.min(b), a - below < float || b - above < float)
            }
        };
        let label = format!("inside the envelope along {}", AXES[k]);
        let flat = model.missing == 0;
        if room < -0.001 {
            let out: Vec<&str> = corner.map_or(vec![], |c| far.iter().filter(|b| b.1[k] < c[k] - 0.001 || b.2[k] > c[k] + size[k] + 0.001).map(|b| b.0.as_str()).collect());
            j.checks.push(fail(label, format!("{} mm too much{}", number(-room), if out.is_empty() { String::new() } else { format!(": {}", out.join(", ")) })));
        } else if !flat {
            j.checks.push(Check::not_checked(label, format!("{} face(s) of the file could not be drawn, and may stick out.", model.missing)));
        } else if unsure {
            j.checks.push(Check::not_checked(label, format!("{} mm of room, and a round face may stand up to {} mm beyond its triangles. Measure it in the CAD model.", number(room), number(below.max(above) + float))));
        } else {
            j.checks.push(Check::with_margin(label, room, size[k], "mm", format!("{} mm of model in {} mm", number(span[k]), number(size[k]))));
        }
    }
    // What may be left out can only stick out further, so no axis passes.
    if !gaps.is_empty() {
        for c in j.checks.iter_mut().filter(|c| c.say == Say::Pass) {
            *c = Check::not_checked(c.name.clone(), "the file was not read whole (see below).");
        }
        for g in &gaps {
            j.checks.push(Check::not_checked("every part read", g.clone()));
        }
    }
    j.notes.push("The axes and places are those of the file. The model is not turned to find another way in, and room for assembly, cables and movement is not added.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<(String, String, i32), String> {
        let a = verdict::parse_args(argv, USAGE, &["--envelope", "--corner", "--stl-unit"])?;
        let size = three("--envelope", a.get("--envelope").ok_or(USAGE)?)?;
        if size.iter().any(|v| *v <= 0.) {
            return Err("the envelope's sizes have to be above 0.".into());
        }
        let corner = a.get("--corner").map(|c| three("--corner", c)).transpose()?;
        let name = Path::new(&a.file).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let bytes = quarter_report::read_file(&a.file, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", a.file))?;
        Ok(run(&name, &bytes, size, corner, a.get("--stl-unit")).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(verdict::bad)
}
