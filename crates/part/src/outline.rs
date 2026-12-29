//! The outlines that the lines and arcs of a sketch close to, and which of them are holes.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use crate::sketch::{Item, Rule, Sketch};
use crate::solve::Solved;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Line([f64; 2], [f64; 2]),
    /// Middle, radius, from and by how much it turns, in radians, the left way round.
    Arc([f64; 2], f64, f64, f64),
}

impl Piece {
    pub fn at(&self, t: f64) -> [f64; 2] {
        match *self {
            Piece::Line(a, b) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Piece::Arc(c, r, from, by) => { let a = from + by * t; [c[0] + r * a.cos(), c[1] + r * a.sin()] }
        }
    }

    /// The same the other way round.
    fn back(&self) -> Piece {
        match *self {
            Piece::Line(a, b) => Piece::Line(b, a),
            Piece::Arc(c, r, from, by) => Piece::Arc(c, r, from + by, -by),
        }
    }

    /// Its share of the area of an outline, above 0 for one that goes the left way round.
    fn area(&self) -> f64 {
        let (a, b) = (self.at(0.), self.at(1.));
        let flat = (a[0] * b[1] - b[0] * a[1]) / 2.;
        match *self { Piece::Line(..) => flat, Piece::Arc(_, r, _, by) => flat + r * r * (by - by.sin()) / 2. }
    }

    fn long(&self) -> f64 {
        match *self { Piece::Line(a, b) => (a[0] - b[0]).hypot(a[1] - b[1]), Piece::Arc(_, r, _, by) => r * by.abs() }
    }

    /// Where two pieces meet, with the ends of one that lie on the other.
    fn meets(&self, o: &Piece) -> Vec<[f64; 2]> {
        let mut out: Vec<[f64; 2]> = match (*self, *o) {
            (Piece::Line(a, b), Piece::Line(c, d)) => {
                let (u, v, w) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]], [c[0] - a[0], c[1] - a[1]]);
                let k = u[0] * v[1] - u[1] * v[0];
                if k.abs() < 1e-12 * u[0].hypot(u[1]) * v[0].hypot(v[1]) { vec![] } else { vec![self.at((w[0] * v[1] - w[1] * v[0]) / k)] }
            }
            (Piece::Line(a, b), Piece::Arc(c, r, ..)) | (Piece::Arc(c, r, ..), Piece::Line(a, b)) => {
                let (u, w) = ([b[0] - a[0], b[1] - a[1]], [a[0] - c[0], a[1] - c[1]]);
                let l = u[0] * u[0] + u[1] * u[1];
                let half = -(u[0] * w[0] + u[1] * w[1]) / l;
                let root = half * half - (w[0] * w[0] + w[1] * w[1] - r * r) / l;
                if root < 0. { vec![] } else { [-1., 1.].map(|s| { let t = half + s * root.sqrt(); [a[0] + u[0] * t, a[1] + u[1] * t] }).to_vec() }
            }
            (Piece::Arc(c, r, ..), Piece::Arc(d, q, ..)) => {
                let u = [d[0] - c[0], d[1] - c[1]];
                let far = u[0].hypot(u[1]);
                let x = (far * far + r * r - q * q) / (2. * far.max(1e-300));
                if far < 1e-12 || x.abs() > r { vec![] } else { let h = (r * r - x * x).sqrt(); [-h, h].map(|h| [c[0] + (u[0] * x - u[1] * h) / far, c[1] + (u[1] * x + u[0] * h) / far]).to_vec() }
            }
        };
        out.extend([self.at(0.), self.at(1.), o.at(0.), o.at(1.)]);
        out.retain(|p| self.off(*p) < 1e-6 && o.off(*p) < 1e-6);
        out
    }

    /// As [`Piece::away`], also for an arc that goes the right way round.
    pub fn off(&self, p: [f64; 2]) -> f64 {
        if matches!(self, Piece::Arc(_, _, _, by) if *by < 0.) { self.back().away(p) } else { self.away(p) }
    }

    /// How far a point is from it.
    pub fn away(&self, p: [f64; 2]) -> f64 {
        match *self {
            Piece::Line(a, b) => {
                let (e, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let t = ((e[0] * v[0] + e[1] * v[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-300)).clamp(0., 1.);
                (v[0] - e[0] * t).hypot(v[1] - e[1] * t)
            }
            Piece::Arc(c, r, from, by) => {
                let a = (p[1] - c[1]).atan2(p[0] - c[0]);
                let t = (a - from).rem_euclid(TAU);
                if t <= by + 1e-9 { ((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs() } else { [0., 1.].map(|t| { let q = self.at(t); (p[0] - q[0]).hypot(p[1] - q[1]) }).into_iter().fold(f64::MAX, f64::min) }
            }
        }
    }
}

/// The pieces of a closed outline, the left way round, with the name of each.
pub type Ring = Vec<(Piece, String)>;

/// The closed outlines of a sketch that was worked out, and which of them are holes in another.
pub fn outlines(s: &Sketch, at: &Solved) -> Result<Vec<(Ring, bool)>, String> {
    // Points that a rule puts on one spot are one.
    let mut spot: HashMap<&str, &str> = s.items.iter().filter_map(|i| if let Item::Point { name, .. } = i { Some((name.as_str(), name.as_str())) } else { None }).chain([("origin", "origin")]).collect();
    for i in &s.items {
        if let Item::Rule { rule: Rule::Coincident, of, .. } = i && of.iter().all(|p| s.kind(p) == Some('p')) {
            let (a, b) = (spot[of[0].as_str()], spot[of[1].as_str()]);
            spot.values_mut().filter(|v| **v == b).for_each(|v| *v = a);
        }
    }
    let place = |n: &str| at.points.get(n).copied().unwrap_or_default();
    let mut rings: Vec<Ring> = vec![];
    // What has two ends: where they are, the piece, and its name.
    let mut open: Vec<([&str; 2], Piece, String)> = vec![];
    for i in &s.items {
        match i {
            Item::Line { name, ends: [a, b], help: false } => open.push(([spot[a.as_str()], spot[b.as_str()]], Piece::Line(place(a), place(b)), name.clone())),
            Item::Circle { name, middle, help: false, .. } => rings.push(vec![(Piece::Arc(place(middle), at.radius[name], 0., TAU), name.clone())]),
            Item::Arc { name, middle, ends: [a, b], help: false } => {
                let (m, p, q) = (place(middle), place(a), place(b));
                let from = (p[1] - m[1]).atan2(p[0] - m[0]);
                open.push(([spot[a.as_str()], spot[b.as_str()]], Piece::Arc(m, at.radius[name], from, ((q[1] - m[1]).atan2(q[0] - m[0]) - from).rem_euclid(TAU)), name.clone()));
            }
            _ => {}
        }
    }
    if rings.is_empty() && open.is_empty() {
        return Err("Nothing is drawn yet.".into());
    }
    let mut meets: HashMap<&str, Vec<usize>> = HashMap::new();
    open.iter().enumerate().for_each(|(i, o)| o.0.iter().for_each(|p| meets.entry(p).or_default().push(i)));
    let mut bad: Vec<(&str, usize)> = meets.iter().filter(|m| m.1.len() != 2).map(|m| (*m.0, m.1.len())).collect();
    bad.sort_unstable();
    if let Some((p, n)) = bad.iter().find(|b| b.1 > 2) {
        return Err(format!("{n} lines meet at {p}. An outline goes on from each point once. Make the others construction lines."));
    }
    if let [(p, _), rest @ ..] = bad.as_slice() {
        let near = rest.iter().find(|q| { let (a, b) = (place(p), place(q.0)); (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3 });
        return Err(match near { Some((q, _)) => format!("The outline is open: {p} and {q} are at the same position but not constrained. Add coincident {p} {q}."), None => format!("The outline is open at {}.", bad.iter().take(6).map(|b| b.0).collect::<Vec<_>>().join(", ")) });
    }
    let mut left: Vec<usize> = (0..open.len()).collect();
    while let Some(first) = left.first().copied() {
        let (mut r, mut i, mut from) = (Ring::new(), first, open[first].0[0]);
        while let Some(k) = left.iter().position(|l| *l == i) {
            left.remove(k);
            let (ends, piece, name) = &open[i];
            let ahead = ends[0] == from;
            r.push((if ahead { *piece } else { piece.back() }, name.clone()));
            from = ends[ahead as usize];
            i = meets[from].iter().copied().find(|j| *j != i).unwrap_or(i);
        }
        if r.iter().map(|(p, _)| p.area()).sum::<f64>() < 0. {
            r = r.into_iter().rev().map(|(p, n)| (p.back(), n)).collect();
        }
        rings.push(r);
    }
    let all: Vec<&(Piece, String)> = rings.iter().flatten().collect();
    for (i, (a, an)) in all.iter().map(|x| (x.0, &x.1)).enumerate() {
        for (b, bn) in all[..i].iter().map(|x| (x.0, &x.1)) {
            let joint: Vec<[f64; 2]> = open.iter().filter(|o| o.2 == *an).flat_map(|o| o.0).filter(|p| open.iter().any(|o| o.2 == *bn && o.0.contains(p))).map(place).collect();
            if a.meets(&b).iter().any(|p| joint.iter().all(|j| (p[0] - j[0]).hypot(p[1] - j[1]) > 2e-3)) {
                return Err(format!("{bn} and {an} cross or touch each other, so they do not bound one area."));
            }
        }
    }
    let deep: Vec<usize> = rings.iter().enumerate().map(|(i, r)| { let p = r[0].0.at(0.377); rings.iter().enumerate().filter(|(j, o)| *j != i && inside(o, p)).count() }).collect();
    if let Some(i) = deep.iter().position(|d| *d > 1) {
        return Err(format!("{} lies in a hole of the same sketch. Draw it in a step of its own.", rings[i][0].1));
    }
    // Lines pressed flat onto each other: three sides of which one is as long as the other two. What is thinner than a
    // thousandth of a millimetre is no part, and the solver comes no closer to such a place than that.
    for r in &rings {
        let (area, long) = (r.iter().map(|p| p.0.area()).sum::<f64>(), r.iter().map(|p| p.0.long()).sum::<f64>());
        if area < 5e-4 * long {
            return Err(format!("{} and the lines joined to it enclose no area. Use a dimension that leaves some.", r[0].1));
        }
    }
    Ok(rings.into_iter().zip(deep).map(|(r, d)| (r, d == 1)).collect())
}

/// The area that outlines bound, less the holes in them.
pub fn area(all: &[(Ring, bool)]) -> f64 {
    all.iter().map(|(r, hole)| r.iter().map(|p| p.0.area()).sum::<f64>() * if *hole { -1. } else { 1. }).sum()
}

/// The area times the distance of its middle from an axis: x, or y. Turned all the way round, that times 2π is the volume.
pub fn moment(all: &[(Ring, bool)], around_x: bool) -> f64 {
    // Along the border, as the area is. A straight piece has a formula, and an arc is taken in short ones with the middle
    // of each, after Simpson, which is far closer here than what it is compared with.
    let k = !around_x as usize;
    let of = |p: &Piece| {
        let term = |a: [f64; 2], m: [f64; 2], b: [f64; 2], d: [f64; 3]| (a[1 - k].powi(2) * d[0] + 4. * m[1 - k].powi(2) * d[1] + b[1 - k].powi(2) * d[2]) / 6.;
        match *p {
            Piece::Line(a, b) => { let d = b[k] - a[k]; term(a, [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.], b, [d; 3]) }
            Piece::Arc(_, r, from, by) => {
                let n = 200;
                let slope = |t: f64| { let a = from + by * t; r * by * if k == 0 { -a.sin() } else { a.cos() } };
                (0..n).map(|i| { let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64); let m = (a + b) / 2.; term(p.at(a), p.at(m), p.at(b), [slope(a), slope(m), slope(b)]) / n as f64 }).sum()
            }
        }
    };
    all.iter().map(|(r, hole)| r.iter().map(|p| of(&p.0)).sum::<f64>() * if *hole { -0.5 } else { 0.5 }).sum()
}

/// What somebody has to look at, though the outlines are closed. In a cut each outline is a hole, as bolt holes beside each
/// other are, so there is nothing to tell of those.
pub fn warnings(s: &Sketch, all: &[(Ring, bool)], cut: bool) -> Vec<String> {
    let told = told(all).filter(|_| !cut);
    let has = |name: &str| told.as_ref().is_some_and(|t| t.split([' ', ',']).any(|w| w == name));
    let mut out: Vec<String> = lost_holes(s, all).into_iter().filter(|l| !has(l.split(' ').next().unwrap_or_default())).collect();
    out.extend(told.clone());
    out
}

/// Holes of a sketch by their word in the file that are none any more.
fn lost_holes(s: &Sketch, all: &[(Ring, bool)]) -> Vec<String> {
    let solid: Vec<String> = all.iter().filter(|r| !r.1).flat_map(|r| names(&r.0)).collect();
    s.items.iter().filter_map(|i| if let Item::Rule { rule: Rule::Hole, of, .. } = i { of.first() } else { None }).filter(|n| solid.contains(n)).map(|n| format!("{n} is marked as a hole, but it is not inside another outline. It is an outline of its own now.")).collect()
}

/// Whether a point is in an outline: a line to the right crosses it an odd number of times.
fn inside(r: &Ring, p: [f64; 2]) -> bool {
    let mut odd = false;
    for (piece, _) in r {
        // An arc in parts that only go up or only go down.
        let cuts: Vec<f64> = match piece {
            Piece::Line(..) => vec![0., 1.],
            Piece::Arc(_, _, from, by) => {
                let (lo, hi) = (from.min(from + by), from.max(from + by));
                let mut v: Vec<f64> = (((lo / PI - 0.5).ceil() as i64)..=((hi / PI - 0.5).floor() as i64)).map(|k| ((k as f64 + 0.5) * PI - from) / by).collect();
                v.extend([0., 1.]);
                v.sort_by(f64::total_cmp);
                v
            }
        };
        for w in cuts.windows(2) {
            let (a, b) = (piece.at(w[0]), piece.at(w[1]));
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = match piece {
                    Piece::Line(..) => a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]),
                    Piece::Arc(c, r, ..) => c[0] + (r * r - (p[1] - c[1]).powi(2)).max(0.).sqrt().copysign(piece.at((w[0] + w[1]) / 2.)[0] - c[0]),
                };
                odd ^= x > p[0];
            }
        }
    }
    odd
}

/// The outlines that are solid, but lie outside the largest one, each by the names of its lines. They may be meant, as the
/// four feet of a table are. A hole that a smaller plate left outside is one too, so they are always told.
pub fn outside(all: &[(Ring, bool)]) -> Vec<Vec<String>> {
    let area = |r: &Ring| r.iter().map(|p| p.0.area()).sum::<f64>();
    let mut solid: Vec<&Ring> = all.iter().filter(|r| !r.1).map(|r| &r.0).collect();
    solid.sort_by(|a, b| area(b).total_cmp(&area(a)));
    solid.into_iter().skip(1).map(names).collect()
}

/// What a sketch that was worked out closes to.
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// Why it bounds no area.
    pub open: Option<String>,
    pub holes: Vec<Vec<String>>,
    pub solid: Vec<Vec<String>>,
    /// What is marked as a hole and is none.
    pub lost: Vec<String>,
    /// Holes are marked, and all that are marked are holes.
    pub kept: bool,
    pub told: Vec<String>,
    /// How far each arc goes, the left way round, in degrees.
    pub arcs: Vec<(String, f64)>,
}

pub fn look(s: &Sketch, at: &Solved, cut: bool) -> Look {
    let turn = |m: &String, p: &String| { let (m, p) = (at.points.get(m)?, at.points.get(p)?); Some((p[1] - m[1]).atan2(p[0] - m[0])) };
    let arcs = s.items.iter().filter_map(|i| if let Item::Arc { name, middle, ends: [a, b], .. } = i { Some((name.clone(), (turn(middle, b)? - turn(middle, a)?).rem_euclid(TAU).to_degrees())) } else { None }).collect();
    match outlines(s, at) {
        Err(e) => Look { open: Some(e), arcs, ..Look::default() },
        Ok(all) => { let of = |hole: bool| all.iter().filter(|r| r.1 == hole).map(|r| names(&r.0)).collect(); Look { open: None, holes: of(true), solid: of(false), told: warnings(s, &all, cut), kept: s.items.iter().any(|i| matches!(i, Item::Rule { rule: Rule::Hole, .. })) && lost_holes(s, &all).is_empty(), lost: lost_holes(s, &all), arcs } }
    }
}

/// The outlines that were holes before and are solid now. In a cut a hole is what was left standing.
pub fn turned_solid(before: &Look, now: &Look, cut: bool) -> Vec<String> {
    // All is as it is marked, so what it was a moment ago was the fault.
    if now.kept && !before.lost.is_empty() {
        return vec![];
    }
    now.solid.iter().filter(|r| before.holes.iter().flatten().any(|h| r.contains(h))).map(|r| if cut { format!("{} was left standing and is cut away now.", r[0]) } else { format!("{} was a hole and is solid now.", r[0]) }).collect()
}

fn names(r: &Ring) -> Vec<String> {
    r.iter().map(|p| p.1.clone()).collect()
}

/// That in words, or nothing.
pub fn told(all: &[(Ring, bool)]) -> Option<String> {
    let out: Vec<String> = outside(all).into_iter().map(|n| n[0].clone()).collect();
    match out.as_slice() {
        [] => None,
        [n] => Some(format!("{n} lies outside the rest of the sketch and is solid, not a hole.")),
        all => Some(format!("{} lie outside the rest of the sketch and are solid, not holes.", all.join(", "))),
    }
}
