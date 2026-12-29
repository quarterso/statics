//! Row 23: the route of a tube, hose or cable through points, with straight runs and bends of one radius. It gives the
//! cut length, the bend table (straight length, turn of the bend plane, bend angle) and holds the route against the
//! least bend radius, the least straight between bends, and the boxes and the parts of a model that it has to stay clear of:
//!
//! ```text
//! model = engine.step                 a STEP file of a part or an assembly beside this one: every body in it is kept clear of, in the axes of the file
//! ends in = left port + tank          bodies that the tube is fastened to, which it may touch
//! ```
//!
//! A file with a line `moving end` is a hose or a cable whose end moves: see `hose.rs`.

use std::path::Path;

use quarter_solid::{Shape, Size};
use quarter_units::{number, Kind};

use crate::sag::{self, T};

use crate::field::{self, Book};
use crate::job::{opt_pos, q, segs, need_pos, Job};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics route 1";
pub const END: &str = "end of the route";

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    mul(a, 1. / len(a))
}

/// The distance from the point to the box. 0 inside it.
fn to_box(p: V, lo: V, hi: V) -> f64 {
    let d: V = [0, 1, 2].map(|i| (lo[i] - p[i]).max(0.).max(p[i] - hi[i]));
    len(d)
}

/// The least distance from a straight piece to the box. The distance along the piece is convex, so a ternary search finds it.
fn segment_to_box(a: V, b: V, lo: V, hi: V) -> f64 {
    let at = |t: f64| to_box(add(a, mul(sub(b, a), t)), lo, hi);
    let (mut l, mut h) = (0.0, 1.0);
    for _ in 0..80 {
        let (x, y) = (l + (h - l) / 3., h - (h - l) / 3.);
        if at(x) < at(y) { h = y } else { l = x }
    }
    at((l + h) / 2.)
}

/// A body of a model: its name, its triangles in mm, and whether they close.
type Body = (String, Vec<T>, bool);

fn bodies(dir: &Path, file: &str) -> Result<Vec<Body>, String> {
    let path = crate::release::file_under(dir, file)?;
    let bytes = quarter_report::read_file(&path, crate::LARGEST_FILE).map_err(|e| format!("{file}: {e}"))?;
    let m = quarter_solid::read(file, &bytes).map_err(|e| format!("{file}: {e}"))?;
    if m.missing > 0 {
        return Err(format!("{file}: {} face(s) could not be read, so the tube cannot be held against all of it.", m.missing));
    }
    if m.size == Size::Assumed {
        return Err(format!("{file} does not say its unit of length. Give the model as STEP."));
    }
    let shape = Shape::new(m);
    let m = &shape.model;
    let same = |n: &str| m.bodies.iter().filter(|b| b.name == n).count() > 1;
    Ok(m.bodies.iter().enumerate().map(|(i, b)| {
        let tris: Vec<T> = b.faces.clone().map(|f| m.corners(f).map(|p| p.map(f64::from))).collect();
        (if same(&b.name) { format!("{} (body {})", b.name, i + 1) } else { b.name.clone() }, tris, !shape.gaps.get(i).copied().unwrap_or(true))
    }).collect())
}

pub fn run(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "route")?);
    // An end that moves: the hose finds its own shape, so there are no points and no bends to type.
    if b.has("moving end") {
        return crate::hose::run(b);
    }
    let od = need_pos(&mut b, "outside diameter", Kind::LENGTH)?;
    let r = need_pos(&mut b, "bend radius", Kind::LENGTH)?;
    let min_radius = opt_pos(&mut b, "min bend radius", Kind::LENGTH)?;
    let min_straight = opt_pos(&mut b, "min straight", Kind::LENGTH)?;
    let clearance = opt_pos(&mut b, "min clearance", Kind::LENGTH)?;
    let extra = opt_pos(&mut b, "extra at ends", Kind::LENGTH)?;
    let longest = opt_pos(&mut b, "longest length", Kind::LENGTH)?;
    let xyz = |line: usize, s: &[&str]| -> Result<V, String> { Ok([q("X", line, s[0], Kind::LENGTH)?, q("Y", line, s[1], Kind::LENGTH)?, q("Z", line, s[2], Kind::LENGTH)?]) };
    let mut pts: Vec<V> = vec![];
    for g in b.many("point") {
        let s = segs(&g.1);
        if s.len() != 3 {
            return Err(format!("line {}: a point is X; Y; Z.", g.0));
        }
        let p = xyz(g.0, &s)?;
        if pts.last().is_some_and(|l| len(sub(p, *l)) < 1e-9) {
            return Err(format!("line {}: this point stands on the one before it.", g.0));
        }
        pts.push(p);
    }
    let mut boxes = vec![];
    for g in b.many("keep out") {
        let s = segs(&g.1);
        if s.len() != 7 {
            return Err(format!("line {}: a keep out box is NAME; X1; Y1; Z1; X2; Y2; Z2, two opposite corners.", g.0));
        }
        let (a, c) = (xyz(g.0, &s[1..4])?, xyz(g.0, &s[4..7])?);
        boxes.push((s[0].to_string(), [0, 1, 2].map(|i| a[i].min(c[i])), [0, 1, 2].map(|i| a[i].max(c[i]))));
    }
    let mut parts: Vec<Body> = vec![];
    for g in b.many("model") {
        parts.extend(bodies(dir, &g.1).map_err(|e| format!("line {}: {e}", g.0))?);
    }
    let ends: Vec<String> = b.once("ends in")?.map(|g| (g.0, crate::more_a::names_cell(&g.1))).map(|(line, n)| match n.iter().find(|n| !parts.iter().any(|p| p.0 == **n)) {
        Some(n) => Err(format!("line {line}: the model has no body \"{n}\". It has: {}.", parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))),
        None => Ok(n),
    }).transpose()?.unwrap_or_default();
    b.finish("outside diameter, bend radius, min bend radius, min straight, min clearance, extra at ends, longest length, point, keep out, model, ends in")?;
    if pts.len() < 2 {
        return Err("a route needs two points or more.".into());
    }
    if r < od / 2. {
        return Err("the bend radius is less than half the outside diameter, so the tube would fold into itself.".into());
    }
    // Points that lie on a straight run are no bends.
    let mut i = 1;
    while i + 1 < pts.len() {
        let (u, v) = (unit(sub(pts[i], pts[i - 1])), unit(sub(pts[i + 1], pts[i])));
        if len(cross(u, v)) < 1e-9 && dot(u, v) > 0. {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
    let n = pts.len();
    let dirs: Vec<V> = (0..n - 1).map(|i| unit(sub(pts[i + 1], pts[i]))).collect();
    let mut angles = vec![0.0; n];
    for i in 1..n - 1 {
        let a = len(cross(dirs[i - 1], dirs[i])).atan2(dot(dirs[i - 1], dirs[i]));
        if a.to_degrees() > 179. {
            return Err(format!("point {}: the route turns straight back on itself, so no bend can be made there.", i + 1));
        }
        angles[i] = a;
    }
    let tangent: Vec<f64> = angles.iter().map(|a| r * (a / 2.).tan()).collect();
    let straight: Vec<f64> = (0..n - 1).map(|i| len(sub(pts[i + 1], pts[i])) - tangent[i] - tangent[i + 1]).collect();
    let mut j = Job::new("Tube, hose or cable route");
    if let Some((i, s)) = straight.iter().enumerate().find(|(_, s)| **s < -1e-9) {
        j.checks.push(fail("the bends fit their runs", format!("between point {} and point {} the run is {} mm too short for its bends", i + 1, i + 2, number(-s * 1000.))));
        return Ok(j);
    }
    j.checks.push(pass("the bends fit their runs", "every run is long enough for the bends at its ends"));
    let arcs: f64 = angles.iter().map(|a| a * r).sum();
    let total: f64 = straight.iter().sum::<f64>() + arcs;
    let cut = total + 2. * extra.unwrap_or(0.);
    j.value("centre line length", total * 1000., "mm");
    j.value("cut length", cut * 1000., "mm");
    j.value("number of bends", (n - 2) as f64, "");
    let mut normal: Option<V> = None;
    for i in 0..n - 1 {
        let rot = if i > 0 && i < n - 1 {
            let nn = unit(cross(dirs[i - 1], dirs[i]));
            let rot = normal.map(|p| dot(dirs[i - 1], cross(p, nn)).atan2(dot(p, nn)).to_degrees());
            normal = Some(nn);
            rot
        } else {
            None
        };
        // Row i: the straight before bend i, and that bend.
        if i == 0 {
            j.lines.push(format!("[run 1] straight {} mm", number(straight[0].max(0.) * 1000.)));
        } else {
            j.lines.push(format!("[bend {i}] turn the plane {}, bend {} deg, radius {} mm", rot.map_or("(first bend)".into(), |v| format!("{} deg", number(clean(v)))), number(angles[i].to_degrees()), number(r * 1000.)));
            j.lines.push(format!("[run {}] straight {} mm", i + 1, number(straight[i].max(0.) * 1000.)));
        }
    }
    j.at_least("bend radius", r * 1000., min_radius.map(|v| v * 1000.), "mm");
    if n > 2 {
        let least = straight.iter().copied().fold(f64::INFINITY, f64::min);
        j.at_least("shortest straight run", least.max(0.) * 1000., min_straight.map(|v| v * 1000.), "mm");
    }
    if let Some(l) = longest {
        j.at_most("cut length", cut * 1000., Some(l * 1000.), "mm");
    }

    // The centre line as pieces: straights, and the arcs cut into chords.
    let mut pieces: Vec<(V, V, f64)> = vec![];
    for i in 0..n - 1 {
        let start = add(pts[i], mul(dirs[i], tangent[i]));
        let end = sub(pts[i + 1], mul(dirs[i], tangent[i + 1]));
        pieces.push((start, end, 0.));
        let k = i + 1;
        if k < n - 1 && angles[k] > 0. {
            // The arc from the end of this run to the start of the next: its centre lies towards the new direction.
            let (u, v) = (dirs[i], dirs[k]);
            let inward = unit(sub(v, mul(u, dot(u, v))));
            let centre = add(end, mul(inward, r));
            let steps = (angles[k].to_degrees() / 0.5).ceil() as usize;
            let at = |t: f64| add(centre, add(mul(inward, -r * t.cos()), mul(u, r * t.sin())));
            let h = angles[k] / steps as f64;
            // A chord stands this far inside its arc at most.
            let sag = r * (1. - (h / 2.).cos());
            for s in 0..steps {
                pieces.push((at(h * s as f64), at(h * (s + 1) as f64), sag));
            }
        }
    }
    for (name, lo, hi) in &boxes {
        let d = pieces.iter().map(|(a, c, sag)| segment_to_box(*a, *c, *lo, *hi) - sag).fold(f64::INFINITY, f64::min) - od / 2.;
        let label = format!("clearance to {name}");
        if d <= 0. {
            j.checks.push(fail(label, "the tube runs into the box or touches it".to_string()));
        } else {
            match clearance {
                Some(c) => j.at_least(&label, d * 1000., Some(c * 1000.), "mm"),
                None => j.checks.push(Check::not_checked(label, format!("{} mm between the tube and the box. No min clearance was typed.", number(d * 1000.)))),
            }
        }
    }
    for (name, tris, closed) in &parts {
        let label = format!("clearance to {name}");
        if ends.contains(name) {
            j.lines.push(format!("{name}: the tube is fastened to it, and is not held clear of it"));
            continue;
        }
        let off = sag::of(tris);
        let mm = |v: V| mul(v, 1000.);
        // A round face may stand a little out of its triangles, and an arc out of its chords.
        let d = pieces.iter().map(|(a, c, s)| tris.iter().zip(&off).map(|(t, o)| crate::clash::wire(mm(*a), mm(*c), t) - o).fold(f64::INFINITY, f64::min) - s * 1000.).fold(f64::INFINITY, f64::min) - od * 500.;
        if d <= 0. {
            j.checks.push(fail(label, "the tube runs into the part or touches it"));
        } else if !closed {
            j.checks.push(Check::not_checked(label, "the part has open edges, so what lies inside of it cannot be told."));
        } else if crate::clash::inside(mm(pieces[0].0), tris, 0.) {
            j.checks.push(fail(label, "the tube runs inside of its material"));
        } else {
            match clearance {
                Some(c) => j.at_least(&label, d, Some(c * 1000.), "mm"),
                None => j.checks.push(Check::not_checked(label, format!("{} mm between the tube and the part. No min clearance was typed.", number(d)))),
            }
        }
    }
    j.notes.push("Lengths are along the centre line. Stretch of the material in a bend, springback, the tool's grip length at the ends and movement are not looked at. For a hose with an end that moves, type moving end lines.".into());
    j.notes.push("Only the boxes and models that are typed are kept clear of. The turn of the plane is by the right hand about the direction of travel.".into());
    Ok(j)
}

fn clean(v: f64) -> f64 {
    if v.abs() < 1e-7 { 0. } else if (v.abs() - 180.).abs() < 1e-7 { 180. } else { v }
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let dir = crate::mates::beside(argv);
    crate::job::one_file("route", argv, |t| run(t, &dir))
}
