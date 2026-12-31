//! Row 20: clash and interference in an assembly read from its STEP file. Two bodies clash when their surfaces cross, or
//! a point of one lies inside the other by more than the fineness of the triangles. Bodies that only touch do not clash.

use std::path::Path;

use quarter_solid::vec::V;
use quarter_solid::{Shape, Size};

use crate::job::Job;
use crate::sag::{self, T};
use crate::shop::{fail, pass};
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics clash ASSEMBLY.step [--json]";
/// Triangle pairs and point tests beyond this for one pair of bodies are not worked.
const MOST_WORK: usize = 200_000_000;

type P = [f64; 3];
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P, b: P, s: f64) -> P {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn wide(p: V) -> P {
    p.map(f64::from)
}

fn bounds(t: &[T]) -> (P, P) {
    t.iter().flatten().fold(([f64::MAX; 3], [f64::MIN; 3]), |(mut lo, mut hi), p| {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        (lo, hi)
    })
}

fn apart(a: (P, P), b: (P, P), by: f64) -> bool {
    (0..3).any(|k| a.0[k] > b.1[k] + by || b.0[k] > a.1[k] + by)
}

/// The part of the line where two planes meet that a triangle covers, given its signed distances to the other plane.
fn span(t: &T, d: [f64; 3], along: P) -> (f64, f64) {
    let mut out = (f64::MAX, f64::MIN);
    for i in 0..3 {
        let j = (i + 1) % 3;
        if d[i] == 0. {
            let x = dot(t[i], along);
            out = (out.0.min(x), out.1.max(x));
        }
        if d[i] * d[j] < 0. {
            let s = d[i] / (d[i] - d[j]);
            let x = dot(add(t[i], sub(t[j], t[i]), s), along);
            out = (out.0.min(x), out.1.max(x));
        }
    }
    out
}

/// Whether two triangles pass through each other by more than `tol`.
fn crosses(a: &T, b: &T, tol: f64) -> bool {
    let normal = |t: &T| {
        let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let l = len(n);
        (l > 0.).then(|| n.map(|v| v / l))
    };
    let (Some(na), Some(nb)) = (normal(a), normal(b)) else { return false };
    let dist = |t: &T, n: P, at: P| t.map(|p| {
        let d = dot(sub(p, at), n);
        if d.abs() <= tol { 0. } else { d }
    });
    let (db, da) = (dist(b, na, a[0]), dist(a, nb, b[0]));
    let both = |d: [f64; 3]| d.iter().any(|v| *v > 0.) && d.iter().any(|v| *v < 0.);
    if !both(da) || !both(db) {
        return false;
    }
    let line = cross(na, nb);
    let l = len(line);
    if l < 1e-9 {
        return false;
    }
    let line = line.map(|v| v / l);
    let (x, y) = (span(a, da, line), span(b, db, line));
    x.1.min(y.1) - x.0.max(y.0) > tol
}

/// The distance from a point to a triangle.
fn to_triangle(p: P, t: &T) -> f64 {
    let (ab, ac, ap) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let n = cross(ab, ac);
    let nn = dot(n, n);
    if nn > 0. {
        let v = dot(cross(ap, ac), n) / nn;
        let w = dot(cross(ab, ap), n) / nn;
        if v >= 0. && w >= 0. && v + w <= 1. {
            return (dot(ap, n) / nn.sqrt()).abs();
        }
    }
    (0..3).map(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let e = sub(b, a);
        let s = if dot(e, e) > 0. { (dot(sub(p, a), e) / dot(e, e)).clamp(0., 1.) } else { 0. };
        len(sub(p, add(a, e, s)))
    }).fold(f64::MAX, f64::min)
}

/// Whether a point lies inside a closed body by more than `tol`: by the solid angle of all its triangles.
pub(crate) fn inside(p: P, t: &[T], tol: f64) -> bool {
    let mut angle = 0.0;
    for tri in t {
        let [a, b, c] = tri.map(|q| sub(q, p));
        let (la, lb, lc) = (len(a), len(b), len(c));
        let num = dot(a, cross(b, c));
        let den = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
        angle += 2. * num.atan2(den);
    }
    angle.abs() > 2. * std::f64::consts::PI && t.iter().all(|tri| to_triangle(p, tri) > tol)
}

/// Some(point) where the two bodies are in each other; Err when the work is too much.
fn clash(a: &[T], b: &[T], tol: f64) -> Result<Option<P>, ()> {
    let (ba, bb) = (bounds(a), bounds(b));
    let near = |t: &[T], other: (P, P)| t.iter().filter(|t| !apart(bounds(std::slice::from_ref(*t)), other, tol)).copied().collect::<Vec<T>>();
    let (na, nb) = (near(a, bb), near(b, ba));
    if na.len().saturating_mul(nb.len()) > MOST_WORK || nb.len().saturating_mul(a.len() * 7) > MOST_WORK || na.len().saturating_mul(b.len() * 7) > MOST_WORK {
        return Err(());
    }
    for x in &na {
        let bx = bounds(std::slice::from_ref(x));
        for y in &nb {
            if !apart(bx, bounds(std::slice::from_ref(y)), tol) && crosses(x, y, tol) {
                return Ok(Some(add(x[0], sub(y[0], x[0]), 0.5)));
            }
        }
    }
    // Surfaces that do not cross: one body in the other, or in part along shared faces. Points on and just under each face.
    for (mine, other, box_) in [(&nb, a, ba), (&na, b, bb)] {
        for t in mine.iter() {
            let mid = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.);
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = len(n);
            if l == 0. {
                continue;
            }
            // The faces of a closed body look out, so against the normal is into it.
            let under = add(mid, n, -4. * tol / l);
            let half = |i: usize, j: usize| [0, 1, 2].map(|k| (t[i][k] + t[j][k]) / 2.);
            for p in [under, mid, t[0], t[1], t[2], half(0, 1), half(1, 2)] {
                if !apart((p, p), box_, 0.) && inside(p, other, tol) {
                    return Ok(Some(p));
                }
            }
        }
    }
    Ok(None)
}

/// The distance between two straight pieces (Ericson, Real-Time Collision Detection 5.1.9).
fn between(p1: P, q1: P, p2: P, q2: P) -> f64 {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (c, b) = (dot(d1, r), dot(d1, d2));
    let den = a * e - b * b;
    let mut s = if den > 1e-12 * a * e { ((b * f - c * e) / den).clamp(0., 1.) } else { 0. };
    let mut t = if e > 0. { (b * s + f) / e } else { 0. };
    if !(0.0..=1.).contains(&t) {
        t = t.clamp(0., 1.);
        s = if a > 0. { ((b * t - c) / a).clamp(0., 1.) } else { 0. };
    }
    len(sub(add(p1, d1, s), add(p2, d2, t)))
}

/// The distance from a straight piece to a triangle: 0 where it goes through.
pub(crate) fn wire(a: P, b: P, t: &T) -> f64 {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let (da, db) = (dot(sub(a, t[0]), n), dot(sub(b, t[0]), n));
    if da * db < 0. {
        let p = add(a, sub(b, a), da / (da - db));
        if to_triangle(p, t) < 1e-9 * (1. + len(sub(b, a))) {
            return 0.;
        }
    }
    (0..3).map(|i| between(a, b, t[i], t[(i + 1) % 3])).fold(to_triangle(a, t).min(to_triangle(b, t)), f64::min)
}

fn gap(a: &T, b: &T) -> f64 {
    let mut d = f64::MAX;
    for i in 0..3 {
        d = d.min(to_triangle(a[i], b)).min(to_triangle(b[i], a));
        for k in 0..3 {
            d = d.min(between(a[i], a[(i + 1) % 3], b[k], b[(k + 1) % 3]));
        }
    }
    d
}

/// Whether a plane stands between two pieces of surface, with the true surface that each stands for. That one bulges out of
/// its triangle along the normal, by no more than the second number, and not along the triangle: the wall of a hole that
/// ends at a flat face never goes through that face. So two plates on each other are clear, also around their holes.
fn parted(a: (&T, f64), b: (&T, f64), tol: f64) -> bool {
    let unit = |v: P| { let l = len(v); (l > 1e-12).then(|| v.map(|x| x / l)) };
    let side = |t: &T, i: usize| sub(t[(i + 1) % 3], t[i]);
    let (Some(na), Some(nb)) = (unit(cross(side(a.0, 0), side(a.0, 1))), unit(cross(side(b.0, 0), side(b.0, 1)))) else { return false };
    let reach = |(t, sag): (&T, f64), n: P, d: P| {
        let out = if dot(n, d).abs() < 1e-4 { 0. } else { sag };
        let (lo, hi) = t.iter().map(|p| dot(*p, d)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
        (lo - out, hi + out)
    };
    [na, nb].into_iter().chain((0..3).flat_map(|i| [side(a.0, i), side(b.0, i)]).filter_map(unit)).any(|d| {
        let (x, y) = (reach(a, na, d), reach(b, nb, d));
        x.1 <= y.0 + tol || y.1 <= x.0 + tol
    })
}

/// Whether, somewhere, the two come so close that their round faces could be in each other between the corners.
fn may_touch_round(a: &[T], sa: &[f64], b: &[T], sb: &[f64], tol: f64) -> Result<bool, ()> {
    let most = sa.iter().chain(sb).fold(0.0f64, |m, v| m.max(*v));
    if most == 0. {
        return Ok(false);
    }
    let by = 2. * most + tol;
    let near = |t: &[T], s: &[f64], other: (P, P)| t.iter().zip(s).filter(|(t, _)| !apart(bounds(std::slice::from_ref(*t)), other, by)).map(|(t, s)| (*t, *s, bounds(std::slice::from_ref(t)))).collect::<Vec<_>>();
    let (na, nb) = (near(a, sa, bounds(b)), near(b, sb, bounds(a)));
    if na.len().saturating_mul(nb.len()) > MOST_WORK / 20 {
        return Err(());
    }
    Ok(na.iter().any(|x| nb.iter().any(|y| {
        let reach = x.1 + y.1;
        reach > 0. && !apart(x.2, y.2, reach + tol) && gap(&x.0, &y.0) <= reach + tol && !parted((&x.0, x.1), (&y.0, y.1), tol)
    })))
}

pub(crate) enum Found {
    Clash(P),
    Clear,
    Unsure(&'static str),
}

/// Two closed bodies. An overlap deeper than what their triangles can be off by is a clash; a place where the round
/// faces could be in each other and it cannot be told is not passed.
pub(crate) fn judge(a: &[T], b: &[T], tol: f64) -> Found {
    let (sa, sb) = (sag::of(a), sag::of(b));
    let most = |s: &[f64]| s.iter().fold(0.0f64, |m, v| m.max(*v));
    let wide = tol + most(&sa) + most(&sb);
    let many = Found::Unsure("too many triangles to compare.");
    match clash(a, b, wide) {
        Err(()) => return many,
        Ok(Some(p)) => return Found::Clash(p),
        Ok(None) => {}
    }
    let shallow = "they come closer than the triangles of their round faces can be trusted to, so whether they are in each other cannot be told (a pin in its hole reads so). Measure it in the CAD model.";
    if wide > tol {
        match clash(a, b, tol) {
            Err(()) => return many,
            Ok(Some(_)) => return Found::Unsure(shallow),
            Ok(None) => {}
        }
    }
    match may_touch_round(a, &sa, b, &sb, tol) {
        Err(()) => many,
        Ok(true) => Found::Unsure(shallow),
        Ok(false) => Found::Clear,
    }
}

/// Whether the name is that of a STEP file.
pub(crate) fn is_step(name: &str) -> bool {
    matches!(name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(), "step" | "stp" | "p21")
}

/// How many bodies have the triangles of one before them: one part placed twice at one place.
fn twice(bodies: &[(String, Vec<T>)]) -> usize {
    let mut seen = std::collections::HashSet::new();
    bodies
        .iter()
        .filter(|b| {
            let mut tris: Vec<[[u64; 3]; 3]> = b.1.iter().map(|t| {
                let mut corners = t.map(|p| p.map(f64::to_bits));
                corners.sort_unstable();
                corners
            }).collect();
            tris.sort_unstable();
            !seen.insert(tris)
        })
        .count()
}

pub fn run(name: &str, bytes: &[u8]) -> Result<Job, String> {
    let model = quarter_solid::read(name, bytes)?;
    // A STEP file without its unit is read on: two parts are in each other in any unit, and `left_out` keeps it from a pass.
    if model.size != Size::Said && !is_step(name) {
        return Err("the file says no unit. Give the assembly as STEP.".into());
    }
    let missing = model.missing;
    let shape = Shape::new(model);
    let m = &shape.model;
    let bodies: Vec<(String, Vec<T>)> = m.bodies.iter().map(|b| (b.name.clone(), b.faces.clone().map(|f| m.corners(f).map(wide)).collect())).collect();
    let mut j = Job::new("Clash check");
    j.value("bodies", bodies.len() as f64, "");
    let all: Vec<T> = bodies.iter().flat_map(|b| b.1.iter().copied()).collect();
    let (lo, hi) = bounds(&all);
    // The triangles stand this close to the true faces, so nothing shallower is told.
    let tol = 0.001 + 2e-6 * len(sub(hi, lo));
    let step = is_step(name);
    if step {
        for g in quarter_solid::step::left_out(&String::from_utf8_lossy(bytes))? {
            j.checks.push(Check::not_checked("every part read", g));
        }
    }
    j.value("overlaps shallower than this are not seen", tol, "mm");
    if missing > 0 {
        j.checks.push(Check::not_checked("every face read", format!("{missing} face(s) of the file could not be drawn.")));
    }
    if bodies.len() < 2 {
        j.checks.push(Check::not_checked("no clash", "there is one body only, so there is nothing to clash with."));
        return Ok(j);
    }
    let names: Vec<String> = bodies.iter().enumerate().map(|(i, b)| if bodies.iter().filter(|x| x.0 == b.0).count() > 1 { format!("{} (body {})", b.0, i + 1) } else { b.0.clone() }).collect();
    for (i, open) in shape.gaps.iter().enumerate() {
        if *open {
            j.checks.push(Check::not_checked(format!("{} is closed", names[i]), "it has open edges, so what lies inside it cannot be told."));
        }
    }
    let identical = if step { quarter_solid::step::identical(&String::from_utf8_lossy(bytes))? } else { twice(&bodies) };
    if identical > 0 {
        j.checks.push(Check::not_checked("no two parts at one place", format!("{identical} solid(s) stand again exactly where they already are. It may be one part named twice, or two parts on each other: look in the CAD model.")));
    }
    let mut found = 0;
    let mut pairs = 0;
    for i in 0..bodies.len() {
        for k in i + 1..bodies.len() {
            // Round faces can reach a little past their corners.
            let slack = sag::of(&bodies[i].1).into_iter().chain(sag::of(&bodies[k].1)).fold(0.0f64, f64::max);
            if apart(bounds(&bodies[i].1), bounds(&bodies[k].1), tol + 2. * slack) {
                continue;
            }
            pairs += 1;
            let label = format!("{} and {}", names[i], names[k]);
            match judge(&bodies[i].1, &bodies[k].1, tol) {
                Found::Unsure(why) => j.checks.push(Check::not_checked(label, why)),
                Found::Clash(p) => {
                    found += 1;
                    j.checks.push(fail(label, format!("they are in each other, for example near x {} y {} z {} mm", quarter_units::number(p[0]), quarter_units::number(p[1]), quarter_units::number(p[2]))));
                }
                Found::Clear => {}
            }
        }
    }
    j.value("pairs looked at closely", pairs as f64, "");
    j.value("clashes", found as f64, "");
    if found == 0 && j.checks.is_empty() {
        j.checks.push(pass("no clash", "no two bodies are in each other"));
    }
    j.notes.push("Bodies that touch do not clash. Press fits and threads shallower than the figure above are not seen. Clearance is not measured, and only the places that the file gives are looked at, not motion.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [file] = files[..] else { return verdict::bad(USAGE.into()) };
    let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy().into_owned();
    match quarter_report::read_file(file, crate::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|b| run(&name, &b)) {
        Ok(j) => j.out(js),
        Err(e) => verdict::bad(format!("{file}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed prism of `n` sides on the circle of radius `r` about (x, 0), from z 0 to 10, its corners turned by `turn`.
    fn round(n: usize, r: f64, x: f64, turn: f64) -> Vec<T> {
        let at = |i: usize, z: f64| {
            let a = turn + std::f64::consts::TAU * (i % n) as f64 / n as f64;
            [x + r * a.cos(), r * a.sin(), z]
        };
        let mut t = vec![];
        for i in 0..n {
            t.push([at(i, 0.), at(i + 1, 0.), at(i + 1, 10.)]);
            t.push([at(i, 0.), at(i + 1, 10.), at(i, 10.)]);
            t.push([[x, 0., 10.], at(i, 10.), at(i + 1, 10.)]);
            t.push([[x, 0., 0.], at(i + 1, 0.), at(i, 0.)]);
        }
        t
    }

    /// Two round bars of radius 100 whose axes are 199.95 apart are 0.05 in each other. With a flat of each towards the
    /// other, the triangles stand 0.9 apart, which must not read as clear.
    #[test]
    fn a_shallow_overlap_of_round_faces_is_never_clear() {
        let half = std::f64::consts::PI / 90.;
        let (a, b) = (round(90, 100., 0., half), round(90, 100., 199.95, half));
        assert!(matches!(judge(&a, &b, 0.002), Found::Unsure(_)));
        // Well in each other is a clash, and well apart is clear.
        assert!(matches!(judge(&a, &round(90, 100., 190., half), 0.002), Found::Clash(_)));
        assert!(matches!(judge(&a, &round(90, 100., 205., half), 0.002), Found::Clear));
    }

    /// A bar that stands on another one touches it, and is clear: the round walls end at the plane between them. One that
    /// stands 0.01 deep in it is not, and a pin that fills its hole still cannot be told.
    #[test]
    fn round_walls_that_end_at_a_flat_face_do_not_doubt_it() {
        let up = |t: Vec<T>, z: f64| t.into_iter().map(|t| t.map(|p| [p[0], p[1], p[2] + z])).collect::<Vec<T>>();
        let a = round(90, 100., 0., 0.);
        assert!(matches!(judge(&a, &up(round(90, 100., 0., 0.), 10.), 0.002), Found::Clear));
        assert!(matches!(judge(&a, &up(round(90, 60., 20., 0.), 10.), 0.002), Found::Clear));
        assert!(!matches!(judge(&a, &up(round(90, 60., 20., 0.), 9.99), 0.002), Found::Clear));
        // A ring around a pin of its own width: inner wall at 60, looking in.
        let (pin, wide) = (round(90, 60., 0., 0.), round(90, 100., 0., 0.));
        let wall = |t: &T| t.iter().all(|p| p[0].hypot(p[1]) > 1.);
        let mut ring: Vec<T> = wide.iter().filter(|t| wall(t)).copied().chain(pin.iter().filter(|t| wall(t)).map(|t| [t[0], t[2], t[1]])).collect();
        for i in 0..90 {
            let at = |i: usize, r: f64, z: f64| { let a = std::f64::consts::TAU * (i % 90) as f64 / 90.; [r * a.cos(), r * a.sin(), z] };
            ring.extend([[at(i, 60., 10.), at(i, 100., 10.), at(i + 1, 100., 10.)], [at(i, 60., 10.), at(i + 1, 100., 10.), at(i + 1, 60., 10.)]]);
            ring.extend([[at(i, 60., 0.), at(i + 1, 100., 0.), at(i, 100., 0.)], [at(i, 60., 0.), at(i + 1, 60., 0.), at(i + 1, 100., 0.)]]);
        }
        assert!(matches!(judge(&ring, &pin, 0.002), Found::Unsure(_)));
    }
}
