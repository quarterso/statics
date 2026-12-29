//! Row 23, the end that moves: a hose or a cable between a fixed end and an end that goes from place to place. At each
//! place, and at nine points on the way to the next one, it gives the length that is needed to keep the bend radius, the
//! slack that is left, and the tightest bend of the shape that the hose takes. It is read by `statics route`:
//!
//! ```text
//! statics route 1
//! hose length = 1000 mm               the free length between the two fittings
//! outside diameter = 20 mm
//! min bend radius = 120 mm
//! bend radius at = inside             inside or centre line: where the maker of the hose measures it
//! min slack = 20 mm                   (may be left out: then the hose may not be too short)
//! max slack = 500 mm                  (may be left out)
//! fixed end = 0 mm; 0 mm; 0 mm; 1 0 0           X; Y; Z; the direction in which the hose leaves the fitting
//! moving end = home; 0 mm; 0 mm; -300 mm; 1 0 0   a name, then the same, one line for each place in the order of the movement
//! moving end = out; 400 mm; 0 mm; -300 mm; 1 0 0
//! end of the route
//! ```
//!
//! The length needed is the shortest flat path of arcs and straights between two directions (Dubins, 1957). The shape is
//! the one of least bending of an even, springy strip with both ends held (Euler's elastica), solved in small steps.

use quarter_units::{number, Kind};

use crate::field::Book;
use crate::margins::Say;
use crate::job::{need_pos, opt_pos, q, segs, three, Job};
use crate::shop::{fail, pass};
use crate::verdict::Check;

use std::f64::consts::{PI, TAU};

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn mix(a: V, s: f64, b: V, t: f64) -> V {
    [0, 1, 2].map(|i| a[i] * s + b[i] * t)
}

/// An end of the hose: where the fitting is and the way the hose leaves it, of length one.
#[derive(Clone, Copy)]
struct End {
    at: V,
    out: V,
}

/// The moving end seen from the fixed one in the plane of both: along the way the hose leaves, across it, and the
/// heading with which it arrives. None when the two ends and their directions do not lie in one plane.
fn flat(a: End, b: End) -> Option<(f64, f64, f64)> {
    let c = mix(b.at, 1., a.at, -1.);
    let far = len(c);
    let (u, t, d) = (a.out, b.out.map(|x| -x), c.map(|x| x / far));
    let n = [cross(u, d), cross(u, t), cross(d, t)].into_iter().max_by(|p, q| len(*p).total_cmp(&len(*q)))?;
    if len(n) < 1e-9 {
        return Some((dot(c, u), 0., if dot(u, t) > 0. { 0. } else { PI }));
    }
    let n = n.map(|x| x / len(n));
    if [u, t, d].iter().any(|v| dot(n, *v).abs() > 1e-6) {
        return None;
    }
    let w = cross(n, u);
    Some((dot(c, u), dot(c, w), dot(t, w).atan2(dot(t, u))))
}

/// The shortest flat path from 0, 0 with heading 0 to x, y with this heading that never bends tighter than r. Where two arcs
/// meet with no straight between them its direction is lost in the last digit, so a hair less than r is tried too.
fn needed(x: f64, y: f64, heading: f64, r: f64) -> f64 {
    shortest(x, y, heading, r).min(shortest(x, y, heading, r * (1. - 1e-9)))
}

fn shortest(x: f64, y: f64, heading: f64, r: f64) -> f64 {
    // A turn of a hair less than a whole one is no turn.
    let m = |v: f64| {
        let v = v.rem_euclid(TAU);
        if v > TAU - 1e-9 { 0. } else { v }
    };
    let (d, th) = (x.hypot(y) / r, y.atan2(x));
    let (a, b) = (m(-th), m(heading - th));
    let ((sa, ca), (sb, cb), c) = (a.sin_cos(), b.sin_cos(), (a - b).cos());
    let mut best = f64::INFINITY;
    // Two arcs to the same side and a straight between them, to the left and to the right.
    let p = 2. + d * d - 2. * c + 2. * d * (sa - sb);
    if p >= -1e-12 {
        let t = (cb - ca).atan2(d + sa - sb);
        best = best.min(m(t - a) + p.max(0.).sqrt() + m(b - t));
    }
    let p = 2. + d * d - 2. * c + 2. * d * (sb - sa);
    if p >= -1e-12 {
        let t = (ca - cb).atan2(d - sa + sb);
        best = best.min(m(a - t) + p.max(0.).sqrt() + m(t - b));
    }
    // Two arcs to different sides.
    let p = -2. + d * d + 2. * c + 2. * d * (sa + sb);
    if p >= -1e-12 {
        let p = p.max(0.).sqrt();
        let t = (-ca - cb).atan2(d + sa + sb) - (-2_f64).atan2(p);
        best = best.min(m(t - a) + p + m(t - b));
    }
    let p = -2. + d * d + 2. * c - 2. * d * (sa + sb);
    if p >= -1e-12 {
        let p = p.max(0.).sqrt();
        let t = (ca + cb).atan2(d - sa - sb) - 2_f64.atan2(p);
        best = best.min(m(a - t) + p + m(b - t));
    }
    // Three arcs.
    let v = (6. - d * d + 2. * c + 2. * d * (sa - sb)) / 8.;
    if v.abs() <= 1. {
        let p = m(TAU - v.acos());
        let t = m(a - (ca - cb).atan2(d - sa + sb) + p / 2.);
        best = best.min(t + p + m(a - b - t + p));
    }
    let v = (6. - d * d + 2. * c + 2. * d * (sb - sa)) / 8.;
    if v.abs() <= 1. {
        let p = m(TAU - v.acos());
        let t = m(-a + (cb - ca).atan2(d + sa - sb) + p / 2.);
        best = best.min(t + p + m(b - a - t + p));
    }
    best * r
}

/// A shape of length one: the heading at even steps along it, and the two forces that hold its end in place.
struct Shape {
    th: Vec<f64>,
    fx: f64,
    fy: f64,
}

impl Shape {
    fn steps(&self) -> f64 {
        (self.th.len() - 1) as f64
    }
    fn energy(&self) -> f64 {
        self.th.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() * self.steps() / 2.
    }
    /// The largest bend, one over its radius. The two ends lie half a step past the first and the last piece.
    fn tightest(&self) -> f64 {
        let k: Vec<f64> = self.th.windows(2).map(|w| (w[1] - w[0]) * self.steps()).collect();
        let n = k.len();
        let ends = [1.5 * k[0] - 0.5 * k[1], 1.5 * k[n - 1] - 0.5 * k[n - 2]];
        k.iter().chain(&ends).fold(0_f64, |a, v| a.max(v.abs()))
    }
    /// The same shape in twice as many steps.
    fn finer(&self) -> Shape {
        let mut th: Vec<f64> = self.th.windows(2).flat_map(|w| [w[0], (w[0] + w[1]) / 2.]).collect();
        th.extend(self.th.last());
        Shape { th, ..*self }
    }
    /// Newton's method for the shape of least bending whose end lies at x, y. The first and the last heading stay.
    fn settle(mut self, x: f64, y: f64) -> Option<Shape> {
        let n = self.th.len() - 1;
        let h = 1. / n as f64;
        let inner = n - 1;
        for _ in 0..60 {
            let (s, c): (Vec<f64>, Vec<f64>) = self.th.iter().map(|t| t.sin_cos()).unzip();
            let sum = |v: &[f64]| h * (v.iter().sum::<f64>() - (v[0] + v[n]) / 2.);
            let (gx, gy) = (sum(&c) - x, sum(&s) - y);
            // Three right hand sides for one matrix of three diagonals: what is out of balance, and the pull of each force.
            let mut diag = vec![0.; inner];
            let mut rhs = [vec![0.; inner], vec![0.; inner], vec![0.; inner]];
            for i in 1..n {
                let t = &self.th;
                diag[i - 1] = 2. / h + h * (self.fx * c[i] + self.fy * s[i]);
                rhs[0][i - 1] = -((2. * t[i] - t[i - 1] - t[i + 1]) / h + h * (self.fx * s[i] - self.fy * c[i]));
                rhs[1][i - 1] = -h * s[i];
                rhs[2][i - 1] = h * c[i];
            }
            let off = rhs[0].iter().fold(0_f64, |a, v| a.max(v.abs())) / h;
            if !(off.is_finite() && gx.is_finite() && gy.is_finite()) {
                return None;
            }
            if off.max(gx.abs()).max(gy.abs()) < 1e-7 {
                return Some(self);
            }
            let (pull_x, pull_y) = (rhs[1].clone(), rhs[2].clone());
            let mut next = vec![0.; inner];
            for i in 0..inner {
                let pivot = diag[i] + if i > 0 { next[i - 1] / h } else { 0. };
                if pivot.abs() < 1e-14 {
                    return None;
                }
                next[i] = -1. / h / pivot;
                for r in &mut rhs {
                    r[i] = (r[i] + if i > 0 { r[i - 1] / h } else { 0. }) / pivot;
                }
            }
            for i in (0..inner - 1).rev() {
                for r in &mut rhs {
                    r[i] -= next[i] * r[i + 1];
                }
            }
            let by = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
            let (a11, a12, a22) = (by(&pull_x, &rhs[1]), by(&pull_x, &rhs[2]), by(&pull_y, &rhs[2]));
            let (b1, b2) = (-gx - by(&pull_x, &rhs[0]), -gy - by(&pull_y, &rhs[0]));
            let det = a11 * a22 - a12 * a12;
            if det.abs() < 1e-300 {
                return None;
            }
            let (dx, dy) = ((b1 * a22 - b2 * a12) / det, (a11 * b2 - a12 * b1) / det);
            let step: Vec<f64> = (0..inner).map(|i| rhs[0][i] + rhs[1][i] * dx + rhs[2][i] * dy).collect();
            let part = (0.5 / step.iter().fold(1e-300_f64, |a, v| a.max(v.abs()))).min(1.);
            for (t, s) in self.th[1..n].iter_mut().zip(&step) {
                *t += part * s;
            }
            self.fx += part * dx;
            self.fy += part * dy;
        }
        None
    }
}

/// The tightest radius of the shape that a hose of this length takes, and how far the number may be off. It is infinite
/// for a hose that is just straight. None when no shape was found.
fn bend(x: f64, y: f64, heading: f64, length: f64) -> Option<(f64, f64)> {
    let (x, y) = (x / length, y / length);
    if (x - 1.).abs() < 1e-9 && y.abs() < 1e-9 && heading.abs() < 1e-9 {
        return Some((f64::INFINITY, 0.));
    }
    const STEPS: usize = 100;
    let mut best: Option<(f64, Shape)> = None;
    // Many starts: with no whole turn, or one to either side, and waves of some sizes on top.
    for turn in [0., TAU, -TAU] {
        for wave in [0., 1., -1., 2., -2.] {
            for bow in [0., 1.2, -1.2, 2.5, -2.5] {
                let th = (0..=STEPS).map(|i| {
                    let s = i as f64 / STEPS as f64;
                    if i == STEPS { heading + turn } else { (heading + turn) * s + wave * (TAU * s).sin() + bow * (PI * s).sin() }
                }).collect();
                if let Some(s) = (Shape { th, fx: 0., fy: 0. }).settle(x, y) {
                    let e = s.energy();
                    if best.as_ref().is_none_or(|b| e < b.0) {
                        best = Some((e, s));
                    }
                }
            }
        }
    }
    let coarse = best?.1.finer().settle(x, y)?;
    let rough = length / coarse.tightest();
    let fine = length / coarse.finer().settle(x, y)?.tightest();
    Some((fine, (fine - rough).abs()))
}

/// What is known of the hose with its end at one place.
enum Seen {
    /// Length needed, tightest radius of the centre line and its doubt.
    Flat(f64, Option<(f64, f64)>),
    /// The ends are further apart than the hose is long, by this much.
    Apart(f64),
    Twisted,
}

fn look(a: End, b: End, length: f64, r: f64) -> Seen {
    let far = len(mix(b.at, 1., a.at, -1.));
    if far > length * (1. + 1e-9) {
        return Seen::Apart(far - length);
    }
    match flat(a, b) {
        None => Seen::Twisted,
        Some((x, y, heading)) => Seen::Flat(needed(x, y, heading, r), bend(x, y, heading, length)),
    }
}

/// The end on its way from one place to the next: along a straight line, turning evenly. None when it turns straight round,
/// which it can do to either side.
fn between(a: End, b: End, t: f64) -> Option<End> {
    let (axis, c) = (cross(a.out, b.out), dot(a.out, b.out));
    let angle = len(axis).atan2(c);
    if angle.to_degrees() > 179. {
        return None;
    }
    let at = mix(a.at, 1. - t, b.at, t);
    if angle < 1e-9 {
        return Some(End { at, out: a.out });
    }
    let side = cross(axis.map(|x| x / len(axis)), a.out);
    Some(End { at, out: mix(a.out, (angle * t).cos(), side, (angle * t).sin()) })
}

const NOT_FLAT: &str = "the two ends and their directions do not lie in one plane, so the hose twists. Its shape was not worked out.";

fn end(line: usize, s: &[&str]) -> Result<End, String> {
    let at = [q("X", line, s[0], Kind::LENGTH)?, q("Y", line, s[1], Kind::LENGTH)?, q("Z", line, s[2], Kind::LENGTH)?];
    let out = three("direction", line, s[3])?;
    let l = len(out);
    if !(l.is_finite() && l > 1e-9) {
        return Err(format!("line {line}: the direction 0 0 0 points nowhere."));
    }
    Ok(End { at, out: out.map(|x| x / l) })
}

pub fn run(mut b: Book) -> Result<Job, String> {
    let length = need_pos(&mut b, "hose length", Kind::LENGTH)?;
    let od = need_pos(&mut b, "outside diameter", Kind::LENGTH)?;
    let limit = need_pos(&mut b, "min bend radius", Kind::LENGTH)?;
    let g = b.need("bend radius at", "Write inside or center line: where the maker of the hose measures the radius.")?;
    let inside = match g.1.to_lowercase().as_str() {
        "inside" => od / 2.,
        "centre line" | "center line" => 0.,
        _ => return Err(format!("line {}: bend radius at \"{}\" is not understood. Write inside or center line.", g.0, g.1)),
    };
    let min_slack = opt_pos(&mut b, "min slack", Kind::LENGTH)?.unwrap_or(0.);
    let max_slack = opt_pos(&mut b, "max slack", Kind::LENGTH)?;
    let shape = "X; Y; Z; and the direction in which the hose leaves the fitting, such as 1 0 0";
    let g = b.need("fixed end", &format!("Write {shape}."))?;
    let s = segs(&g.1);
    if s.len() != 4 {
        return Err(format!("line {}: a fixed end is {shape}.", g.0));
    }
    let fixed = end(g.0, &s)?;
    let mut places: Vec<(String, End)> = vec![];
    for g in b.many("moving end") {
        let s = segs(&g.1);
        if s.len() != 5 {
            return Err(format!("line {}: a moving end is NAME; {shape}.", g.0));
        }
        let e = end(g.0, &s[1..])?;
        if places.iter().any(|p| p.0 == s[0]) {
            return Err(format!("line {}: the place \"{}\" is there twice.", g.0, s[0]));
        }
        if len(mix(e.at, 1., fixed.at, -1.)) < 1e-9 {
            return Err(format!("line {}: this end stands on the fixed end.", g.0));
        }
        places.push((s[0].to_string(), e));
    }
    b.finish("hose length, outside diameter, min bend radius, bend radius at, min slack, max slack, fixed end, moving end")?;

    // The radius of the centre line that is asked for.
    let r = limit + inside;
    let mut j = Job::new("Hose or cable with an end that moves");
    for (name, e) in &places {
        let (slack, radius) = (format!("slack at {name}"), format!("bend radius at {name}"));
        match look(fixed, *e, length, r) {
            Seen::Apart(by) => {
                j.checks.push(fail(slack, format!("the ends are {} mm further apart than the hose is long", number(by * 1000.))));
                j.checks.push(fail(radius, "the hose does not reach"));
            }
            Seen::Twisted => {
                j.checks.push(Check::not_checked(slack, NOT_FLAT));
                j.checks.push(Check::not_checked(radius, NOT_FLAT));
            }
            Seen::Flat(need, tight) => {
                let left = length - need;
                // A hose of just this length has no slack, and not a hair too little.
                let left = if left.abs() < 1e-8 * length { 0. } else { left };
                j.value(format!("length needed at {name}"), need * 1000., "mm");
                j.value(format!("slack at {name}"), left * 1000., "mm");
                j.at_least(&slack, left * 1000., Some(min_slack * 1000.), "mm");
                if let Some(m) = max_slack {
                    j.at_most(&format!("not too much slack at {name}"), left * 1000., Some(m * 1000.), "mm");
                }
                if let Some((v, _)) = tight.filter(|t| t.0.is_finite()) {
                    j.value(format!("bend radius at {name}"), (v - inside) * 1000., "mm");
                }
                j.checks.push(held(radius, tight, r, inside));
            }
        }
    }
    for w in places.windows(2) {
        let ((from, a), (to, b)) = (&w[0], &w[1]);
        j.checks.push(way(format!("on the way from {from} to {to}"), fixed, (*a, *b), length, (r, inside), (min_slack, max_slack)));
    }
    if places.len() == 1 {
        j.lines.push("One place was typed, so no movement was looked at.".into());
    }
    if max_slack.is_none() {
        j.lines.push("No max slack was typed, so a hose that is too long is not looked for.".into());
    }
    j.notes.push(format!("The bend radius is {}. The length needed is the shortest flat path of arcs and straights that keeps it.", if inside > 0. { "at the inside of the bend" } else { "of the center line" }));
    j.notes.push("The shape is that of least bending: an even, springy hose that is flat, held in line with both fittings, and touches nothing. Its weight, its pressure, a set from the drum and clamps on the way can change it.".into());
    j.notes.push("A hose can get shorter under pressure: type its shortest length. On the way the end goes along a straight line and turns evenly, and nine points of each way are looked at, and 999 for the largest slack. Twist and wear are not looked at.".into());
    Ok(j)
}

/// The bend against its limit. A number that lies closer to the limit than it is known decides nothing.
fn held(name: String, tight: Option<(f64, f64)>, r: f64, inside: f64) -> Check {
    match tight {
        None => Check::not_checked(name, "no shape was found for this place."),
        Some((v, _)) if v.is_infinite() => pass(name, "the hose is just straight"),
        Some((v, off)) if (v - r).abs() <= off => Check::not_checked(name, format!("{} mm against at least {} mm is too close to call", number((v - inside) * 1000.), number((r - inside) * 1000.))),
        Some((v, _)) => {
            let (v, l) = ((v - inside) * 1000., (r - inside) * 1000.);
            Check::at_least(name, v, l, "mm", format!("{} mm against at least {} mm", number(v), number(l)))
        }
    }
}

fn way(name: String, fixed: End, (a, b): (End, End), length: f64, (r, inside): (f64, f64), (min_slack, max_slack): (f64, Option<f64>)) -> Check {
    let (mut least, mut worst): (f64, Option<(f64, f64)>) = (f64::INFINITY, None);
    let mut open: Option<&str> = None;
    for i in 1..10 {
        let Some(e) = between(a, b, f64::from(i) / 10.) else { return Check::not_checked(name, "the end turns straight round, and to which side is not known. Type a place between.") };
        if len(mix(e.at, 1., fixed.at, -1.)) < 1e-9 {
            return fail(name, "the moving end runs into the fixed end");
        }
        match look(fixed, e, length, r) {
            Seen::Apart(by) => return fail(name, format!("the ends are {} mm further apart than the hose is long", number(by * 1000.))),
            Seen::Twisted => open = Some(NOT_FLAT),
            Seen::Flat(need, tight) => {
                least = least.min(length - need);
                match tight {
                    None => open = Some("no shape was found for a point on the way."),
                    Some(t) if worst.is_none_or(|w| t.0 - t.1 < w.0 - w.1) => worst = Some(t),
                    Some(_) => {}
                }
            }
        }
    }
    // The end is often furthest away at one of its places and nearest somewhere between them, so the largest slack is looked for in small steps.
    // It needs no shape, and the nine points above are among them.
    let most = (1..1000).filter_map(|i| between(a, b, f64::from(i) / 1000.)).filter_map(|e| flat(fixed, e)).map(|(x, y, heading)| length - needed(x, y, heading, r)).fold(f64::NEG_INFINITY, f64::max);
    let say = |v: f64| if v.is_finite() { format!("{} mm", number(v * 1000.)) } else { "no bend".into() };
    // As at the places: a slack that is at its limit but for the last digits is at its limit.
    let hair = 1e-8 * length;
    let least = if least.abs() < hair { 0. } else { least };
    if least < min_slack - hair {
        return fail(name, format!("least slack {} against at least {}", say(least), say(min_slack)));
    }
    if let Some(m) = max_slack.filter(|m| most > *m + hair) {
        return fail(name, format!("largest slack {} against at most {}", say(most), say(m)));
    }
    let bent = worst.map(|w| held(name.clone(), Some(w), r, inside));
    match (bent, open) {
        // One point that fails is enough. For a pass every point has to be known.
        (Some(c), _) if c.say == Say::Fail => c,
        (_, Some(why)) => Check::not_checked(name, why),
        (Some(c), None) => Check { detail: format!("least slack {}, largest {}, bend radius {}", say(least), say(most), c.detail), ..c },
        (None, None) => Check::not_checked(name, "no shape was found."),
    }
}
