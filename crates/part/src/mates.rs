//! Puts parts where their mates want them. Every part that is not fixed can move along three ways and turn around three.
//! A mate takes some of that away. All mates are solved together, from where the parts stand, by least squares; what is
//! left free is counted from the same equations, so a mate that says again what others said takes nothing away.
//!
//! No geometry engine is needed: a mate knows a point and a direction of each of its two faces.

use crate::assembly::How;

pub type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, k: f64) -> V {
    a.map(|x| x * k)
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

/// Where a part stands: its origin, and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: V,
    /// A unit quaternion, the plain number first.
    q: [f64; 4],
}

fn spin(w: V) -> [f64; 4] {
    let a = len(w);
    if a < 1e-300 {
        return [1., 0., 0., 0.];
    }
    let (s, c) = (a / 2.).sin_cos();
    let k = s / a;
    [c, w[0] * k, w[1] * k, w[2] * k]
}

impl Pose {
    pub const STILL: Pose = Pose { at: [0.; 3], q: [1., 0., 0., 0.] };

    /// `turn` is a direction as long as the angle, in degrees.
    pub fn new(at: V, turn: V) -> Pose {
        Pose { at, q: spin(turn.map(f64::to_radians)) }
    }

    /// The turn as [`Pose::new`] takes it, never more than 180 degrees.
    pub fn turn(&self) -> V {
        let v = [self.q[1], self.q[2], self.q[3]];
        let l = len(v);
        if l < 1e-15 {
            return [0.; 3];
        }
        // Half a turn can be told in two ways: the one along its largest axis is taken.
        let most = v.iter().copied().fold(0f64, |m, x| if x.abs() > m.abs() + 1e-9 { x } else { m });
        let sign = if self.q[0].abs() < 1e-9 { most.signum() } else { self.q[0].signum() };
        mul(v, sign * 2. * l.atan2(self.q[0].abs()).to_degrees() / l)
    }

    /// A direction of the part, in space.
    pub fn way(&self, v: V) -> V {
        let (w, u) = (self.q[0], [self.q[1], self.q[2], self.q[3]]);
        let t = mul(cross(u, v), 2.);
        add(add(v, mul(t, w)), cross(u, t))
    }

    /// A point of the part, in space.
    pub fn put(&self, p: V) -> V {
        add(self.at, self.way(p))
    }

    /// Turned further around its own origin, by a direction as long as the angle in radians.
    pub fn turned(&self, w: V) -> Pose {
        let (a, b) = (spin(w), self.q);
        let q = [a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3], a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2], a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1], a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0]];
        let l = q.iter().map(|x| x * x).sum::<f64>().sqrt();
        Pose { at: self.at, q: q.map(|x| x / l) }
    }
}

/// What a mate needs of a face, in the axes of its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// A point of it, and which way it looks, out of the material.
    Flat { at: V, out: V },
    /// A point of its axis, and the way of that.
    Axis { at: V, along: V },
}

impl Form {
    fn both(&self) -> (V, V) {
        match *self {
            Form::Flat { at, out } => (at, out),
            Form::Axis { at, along } => (at, along),
        }
    }
}

/// A mate between part `a`, what something is put on, and part `b`, what is put there.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub how: How,
    pub a: (usize, Form),
    pub b: (usize, Form),
    /// In mm, or in degrees for an angle.
    pub by: f64,
}

/// How a part that has one way left can move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Slide(V),
    Turn(V),
    Both(V),
}

#[derive(Clone, Debug)]
pub struct Solved {
    pub poses: Vec<Pose>,
    /// For each mate, whether it holds. One that cannot hold together with those before it is left out.
    pub met: Vec<bool>,
    /// How many ways each part can still move, with the parts that hang on it.
    pub free: Vec<usize>,
    pub moves: Vec<Option<Move>>,
    /// How many ways the whole can still move.
    pub total: usize,
}

/// One equation: how far off it is, and how that changes with each way that `a` and `b` can move.
struct Row {
    off: f64,
    a: [f64; 6],
    b: [f64; 6],
}

fn six(slide: V, turn: V, size: f64) -> [f64; 6] {
    [slide[0], slide[1], slide[2], turn[0] / size, turn[1] / size, turn[2] / size]
}

/// The equations of a mate, all in mm: a direction that is off counts as what it is off at the edge of the parts.
fn rows(j: &Joint, poses: &[Pose], size: f64) -> Vec<Row> {
    let ((la, da), (lb, db)) = (j.a.1.both(), j.b.1.both());
    let (pa, pb) = (&poses[j.a.0], &poses[j.b.0]);
    let (na, nb) = (pa.way(da), pb.way(db));
    let (ra, rb) = (pa.way(la), pb.way(lb));
    let w = sub(add(pb.at, rb), add(pa.at, ra));
    let unit = |k: usize| { let mut u = [0.; 3]; u[k] = 1.; u };
    let none = [0.; 3];
    // The two look at each other for 1, and the same way for -1.
    let lined = |s: f64| (0..3).map(|k| {
        let u = unit(k);
        Row { off: size * (nb[k] + s * na[k]), a: six(none, mul(cross(na, u), s * size), size), b: six(none, mul(cross(nb, u), size), size) }
    }).collect::<Vec<Row>>();
    match j.how {
        How::Against | How::Flush => {
            let mut out = lined(if j.how == How::Against { 1. } else { -1. });
            out.push(Row { off: dot(na, w) - j.by, a: six(mul(na, -1.), sub(cross(na, w), cross(ra, na)), size), b: six(na, cross(rb, na), size) });
            out
        }
        How::Concentric => {
            let c = cross(na, nb);
            let mut out: Vec<Row> = (0..3).map(|k| {
                let u = unit(k);
                Row { off: size * c[k], a: six(none, mul(cross(na, cross(nb, u)), size), size), b: six(none, mul(cross(nb, cross(u, na)), size), size) }
            }).collect();
            out.extend((0..3).map(|k| {
                let u = unit(k);
                let m = sub(u, mul(na, na[k]));
                let lean = add(mul(cross(na, w), -na[k]), mul(cross(na, u), -dot(w, na)));
                Row { off: dot(w, m), a: six(mul(m, -1.), sub(lean, cross(ra, m)), size), b: six(m, cross(rb, m), size) }
            }));
            out
        }
        // No angle, or a half turn, holds the way in both directions and not in one.
        How::Angle if j.by.abs() < 1e-9 => lined(-1.),
        How::Angle if (j.by - 180.).abs() < 1e-9 => lined(1.),
        How::Angle => {
            let c = cross(na, nb);
            let (s, k) = (len(c), dot(na, nb));
            // Straight on or straight back there is no one line that it turns around. Any will do.
            let axis = if s > 1e-9 { mul(c, 1. / s) } else { let o = if na[0].abs() < 0.7 { [1., 0., 0.] } else { [0., 1., 0.] }; let x = cross(na, o); mul(x, k.signum() / len(x)) };
            vec![Row { off: size * (s.atan2(k) - j.by.to_radians()), a: six(none, mul(axis, -size), size), b: six(none, mul(axis, size), size) }]
        }
    }
}

fn worst(j: &Joint, poses: &[Pose], size: f64) -> f64 {
    rows(j, poses, size).iter().fold(0., |m, r| r.off.abs().max(m))
}

/// The equations of all joints as one square matrix, and the way that makes them less off.
fn normal(poses: &[Pose], col: &[Option<usize>], joints: &[Joint], size: f64) -> (Vec<f64>, Vec<f64>, f64) {
    let n = col.iter().flatten().count() * 6;
    let (mut h, mut g, mut cost) = (vec![0.; n * n], vec![0.; n], 0.);
    for j in joints {
        for r in rows(j, poses, size) {
            cost += r.off * r.off;
            let sides = [(col[j.a.0], r.a), (col[j.b.0], r.b)];
            for (ci, x) in sides.iter().filter_map(|(c, x)| Some(((*c)?, x))) {
                for i in 0..6 {
                    g[ci + i] += x[i] * r.off;
                    for (cj, y) in sides.iter().filter_map(|(c, y)| Some(((*c)?, y))) {
                        for k in 0..6 {
                            h[(ci + i) * n + cj + k] += x[i] * y[k];
                        }
                    }
                }
            }
        }
    }
    (h, g, cost)
}

/// Solves (h + more) x = -g for a matrix that has the same numbers on both sides of its diagonal.
fn cholesky(h: &[f64], more: f64, g: &[f64]) -> Option<Vec<f64>> {
    let n = g.len();
    let mut l = h.to_vec();
    for i in 0..n {
        l[i * n + i] += more;
    }
    for i in 0..n {
        for k in 0..=i {
            let mut s = l[i * n + k];
            for m in 0..k {
                s -= l[i * n + m] * l[k * n + m];
            }
            if i == k {
                if s <= 0. || !s.is_finite() {
                    return None;
                }
                l[i * n + i] = s.sqrt();
            } else {
                l[i * n + k] = s / l[k * n + k];
            }
        }
    }
    let mut x: Vec<f64> = g.iter().map(|v| -v).collect();
    for i in 0..n {
        for m in 0..i {
            x[i] -= l[i * n + m] * x[m];
        }
        x[i] /= l[i * n + i];
    }
    for i in (0..n).rev() {
        for m in i + 1..n {
            x[i] -= l[m * n + i] * x[m];
        }
        x[i] /= l[i * n + i];
    }
    Some(x)
}

/// Moves the parts until the joints hold, or no step brings them closer.
fn settle(poses: &mut [Pose], col: &[Option<usize>], joints: &[Joint], size: f64) {
    let mut lam = 1e-4;
    let (mut h, mut g, mut cost) = normal(poses, col, joints, size);
    if g.is_empty() {
        return;
    }
    for _ in 0..100 {
        if cost < 1e-22 {
            break;
        }
        let mut better = None;
        for _ in 0..14 {
            if let Some(x) = cholesky(&h, lam, &g) {
                let next: Vec<Pose> = poses.iter().zip(col).map(|(p, c)| match c {
                    Some(c) => Pose { at: add(p.at, [x[*c], x[c + 1], x[c + 2]]), ..p.turned([x[c + 3], x[c + 4], x[c + 5]].map(|v| v / size)) },
                    None => *p,
                }).collect();
                let new = normal(&next, col, joints, size);
                if new.2 < cost {
                    better = Some((next, new));
                    lam = (lam * 0.1).max(1e-10);
                    break;
                }
            }
            lam *= 8.;
        }
        let Some((next, new)) = better else { break };
        let gain = cost - new.2;
        poses.copy_from_slice(&next);
        (h, g, cost) = new;
        if gain < cost * 1e-9 && gain < 1e-14 {
            break;
        }
    }
}

/// A mate holds when nothing of it is off by more than this, in mm.
fn close(size: f64) -> f64 {
    1e-3 + 1e-5 * size
}

/// Settles, and where that ends at a wrong turn, such as two faces that look the same way and have to look at each other,
/// turns the parts of the joints that are off and tries again: by half turns and quarter turns first, so that a part that
/// stood square stays square.
fn reach(poses: &[Pose], col: &[Option<usize>], joints: &[Joint], size: f64) -> Option<Vec<Pose>> {
    use std::f64::consts::{FRAC_PI_2, PI};
    let all = |p: &[Pose]| joints.iter().all(|j| worst(j, p, size) <= close(size));
    let mut first = poses.to_vec();
    settle(&mut first, col, joints, size);
    if all(&first) {
        return Some(first);
    }
    let mut off: Vec<usize> = joints.iter().filter(|j| worst(j, &first, size) > close(size)).filter_map(|j| [j.b.0, j.a.0].into_iter().find(|p| col[*p].is_some())).collect();
    off.sort_unstable();
    off.dedup();
    let square = [PI, FRAC_PI_2, -FRAC_PI_2].into_iter().flat_map(|a| (0..3).map(move |k| { let mut w = [0.; 3]; w[k] = a; w }));
    let slant = [[0.7, 1.9, -0.4], [2.1, -0.6, 1.1], [-1.3, 0.8, 2.2], [0.4, -2.4, -0.9]].into_iter();
    square.chain(slant).find_map(|w| {
        let mut p = poses.to_vec();
        off.iter().for_each(|i| p[*i] = p[*i].turned(w));
        settle(&mut p, col, joints, size);
        all(&p).then_some(p)
    })
}

/// What is left free: how many ways, and those ways as columns.
fn freedom(mut h: Vec<f64>, n: usize) -> Vec<Vec<f64>> {
    let mut order: Vec<usize> = (0..n).collect();
    let mut rank = 0;
    // The largest that is left comes next, and when that is nothing, the rest can move.
    while rank < n {
        let Some(m) = (rank..n).max_by(|a, b| h[a * n + a].total_cmp(&h[b * n + b])).filter(|m| h[m * n + m] > 1e-7) else { break };
        order.swap(rank, m);
        for k in 0..n {
            h.swap(rank * n + k, m * n + k);
        }
        for k in 0..n {
            h.swap(k * n + rank, k * n + m);
        }
        let d = h[rank * n + rank].sqrt();
        h[rank * n + rank] = d;
        for i in rank + 1..n {
            h[i * n + rank] /= d;
        }
        for i in rank + 1..n {
            for k in rank + 1..n {
                h[i * n + k] -= h[i * n + rank] * h[k * n + rank];
            }
        }
        rank += 1;
    }
    (rank..n).map(|f| {
        let mut x: Vec<f64> = (0..rank).map(|k| -h[f * n + k]).collect();
        for i in (0..rank).rev() {
            for m in i + 1..rank {
                x[i] -= h[m * n + i] * x[m];
            }
            x[i] /= h[i * n + i];
        }
        let l = (1. + x.iter().map(|v| v * v).sum::<f64>()).sqrt();
        let mut out = vec![0.; n];
        x.iter().enumerate().for_each(|(k, v)| out[order[k]] = v / l);
        out[order[f]] = 1. / l;
        out
    }).collect()
}

/// How many ways one part has in them, and which, when it is one.
fn own(ways: &[Vec<f64>], c: usize, size: f64) -> (usize, Option<Move>) {
    let mut g = [[0.; 6]; 6];
    for w in ways {
        for i in 0..6 {
            for k in 0..6 {
                g[i][k] += w[c + i] * w[c + k];
            }
        }
    }
    let most = (0..6).max_by(|a, b| g[*a][*a].total_cmp(&g[*b][*b])).unwrap_or(0);
    let one = [0, 1, 2, 3, 4, 5].map(|i| g[i][most]);
    let (mut n, mut top) = (0, g[most][most]);
    let least = 1e-9;
    while n < 6 && top > least {
        let p = (0..6).max_by(|a, b| g[*a][*a].total_cmp(&g[*b][*b])).unwrap_or(0);
        let (d, line) = (g[p][p], g[p]);
        for i in 0..6 {
            for k in 0..6 {
                g[i][k] -= line[i] * line[k] / d;
            }
        }
        n += 1;
        top = (0..6).map(|i| g[i][i]).fold(0., f64::max);
    }
    if n != 1 {
        return (n, None);
    }
    let (slide, turn) = ([one[0], one[1], one[2]], [one[3], one[4], one[5]].map(|v| v / size));
    let unit = |v: V| { let l = len(v); let s = v.iter().copied().fold(0f64, |m, x| if x.abs() > m.abs() + 1e-9 { x } else { m }).signum(); mul(v, s / l) };
    let along = if len(turn) * size < 1e-6 * len(slide) { Move::Slide(unit(slide)) } else if dot(slide, turn).abs() < 1e-6 * (len(slide) * len(turn)).max(1e-12) { Move::Turn(unit(turn)) } else { Move::Both(unit(turn)) };
    (1, Some(along))
}

/// Solves the joints from where the parts stand. `size` is about how large the parts are, in mm. `last` is a part that was
/// just mated: when it alone can move into place, the others stay where they are.
pub fn solve(poses: &[Pose], fixed: &[bool], joints: &[Joint], size: f64, last: Option<usize>) -> Solved {
    let size = if size.is_finite() { size.max(1.) } else { 1. };
    let columns = |held: &dyn Fn(usize) -> bool| { let mut n = 0; (0..poses.len()).map(|i| (!held(i)).then(|| { n += 6; n - 6 })).collect::<Vec<_>>() };
    let col = columns(&|i| fixed[i]);
    let alone = last.filter(|l| *l < poses.len() && !fixed[*l]).and_then(|l| reach(poses, &columns(&|i| i != l), joints, size));
    let (mut poses, mut met) = (poses.to_vec(), vec![true; joints.len()]);
    let mut held: Vec<Joint> = joints.to_vec();
    if let Some(p) = alone.or_else(|| reach(&poses, &col, joints, size)) {
        poses = p;
    } else {
        // They do not all hold together. One after the other, each that can hold with those before it stays.
        held.clear();
        for (i, j) in joints.iter().enumerate() {
            held.push(*j);
            match reach(&poses, &col, &held, size) {
                Some(p) => poses = p,
                None => {
                    held.pop();
                    met[i] = false;
                }
            }
        }
    }
    let n = col.iter().flatten().count() * 6;
    let ways = freedom(normal(&poses, &col, &held, size).0, n);
    let (free, moves) = col.iter().map(|c| c.map_or((0, None), |c| own(&ways, c, size))).unzip();
    Solved { poses, met, free, moves, total: ways.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: V = [1., 0., 0.];
    const Y: V = [0., 1., 0.];
    const Z: V = [0., 0., 1.];
    fn not(v: V) -> V {
        mul(v, -1.)
    }
    fn flat(at: V, out: V) -> Form {
        Form::Flat { at, out }
    }
    fn axis(at: V, along: V) -> Form {
        Form::Axis { at, along }
    }
    fn joint(how: How, a: Form, b: Form, by: f64) -> Joint {
        Joint { how, a: (0, a), b: (1, b), by }
    }
    #[track_caller]
    fn near(a: V, b: V) {
        assert!(len(sub(a, b)) < 1e-6, "{a:?} is not {b:?}");
    }

    #[test]
    fn a_turn_is_read_back_as_it_was_written() {
        for t in [[0.; 3], [90., 0., 0.], [0., 180., 0.], [180., 0., 0.], [10., -20., 30.], [0., 0., -135.]] {
            near(Pose::new([0.; 3], t).turn(), t);
        }
        // 270 degrees one way are 90 the other.
        near(Pose::new([0.; 3], [0., 0., 270.]).turn(), [0., 0., -90.]);
        near(Pose::new([1., 2., 3.], [0., 0., 90.]).put(X), [1., 3., 3.]);
    }

    /// A box of 10 on a plate that is 8 thick: three pairs of faces take away three ways, two more and the last one.
    #[test]
    fn a_box_on_a_plate_loses_its_freedom_mate_by_mate() {
        let start = [Pose::STILL, Pose::new([31., -7., 50.], [12., 25., -8.])];
        let down = joint(How::Against, flat([0., 0., 8.], Z), flat([5., 5., 0.], not(Z)), 0.);
        let side = joint(How::Flush, flat([40., 0., 0.], X), flat([10., 0., 0.], X), 0.);
        let back = joint(How::Flush, flat([0., 20., 0.], Y), flat([0., 10., 0.], Y), -3.);
        let s = solve(&start, &[true, false], &[], 50., None);
        assert_eq!((s.total, s.free), (6, vec![0, 6]));
        let s = solve(&start, &[true, false], &[down], 50., None);
        assert_eq!((s.met, s.total, s.free), (vec![true], 3, vec![0, 3]));
        assert!((s.poses[1].at[2] - 8.).abs() < 1e-6);
        let s = solve(&start, &[true, false], &[down, side], 50., None);
        assert!(s.total == 1 && matches!(s.moves[1], Some(Move::Slide(v)) if len(sub(v, Y)) < 1e-6), "{:?}", s.moves);
        let s = solve(&start, &[true, false], &[down, side, back], 50., None);
        assert_eq!((s.met.clone(), s.total), (vec![true; 3], 0));
        // Its corner: 40 - 10, 20 - 3 - 10, and on the plate.
        near(s.poses[1].at, [30., 7., 8.]);
        near(s.poses[1].turn(), [0.; 3]);
        // Said twice it holds as well, and takes nothing more away.
        let s = solve(&start, &[true, false], &[down, side, back, down], 50., None);
        assert!(s.met.iter().all(|m| *m) && s.total == 0);
    }

    /// A pin in a hole can slide and turn. Its shoulder on the face leaves the turn.
    #[test]
    fn a_pin_in_a_hole_turns() {
        let start = [Pose::STILL, Pose::new([3., 4., 5.], [80., 10., 0.])];
        let hole = joint(How::Concentric, axis([30., 0., 4.], Z), axis([0., 0., 7.], Z), 0.);
        let s = solve(&start, &[true, false], &[hole], 60., None);
        assert_eq!((s.met.clone(), s.total), (vec![true], 2));
        near([s.poses[1].at[0], s.poses[1].at[1], 0.], [30., 0., 0.]);
        // The shoulder at 16 looks down the pin, and has to look at a face that looks down: the pin goes in from below.
        let rest = joint(How::Against, flat([0.; 3], not(Z)), flat([0., 0., 16.], not(Z)), 0.);
        let s = solve(&start, &[true, false], &[hole, rest], 60., None);
        assert_eq!((s.met.clone(), s.total), (vec![true; 2], 1));
        let Some(Move::Turn(way)) = s.moves[1] else { panic!("{:?}", s.moves) };
        near(way, Z);
        near(s.poses[1].at, [30., 0., 16.]);
        near(s.poses[1].way(Z), not(Z));
    }

    /// Two faces that look the same way have to look at each other: straight on there is no way to turn that is better, and
    /// it is found all the same, by half a turn, so the part stays square.
    #[test]
    fn a_part_that_looks_the_wrong_way_is_turned_over() {
        let start = [Pose::STILL, Pose::new([0., 0., 20.], [0.; 3])];
        let s = solve(&start, &[true, false], &[joint(How::Against, flat([0., 0., 8.], Z), flat([0., 0., 10.], Z), 2.)], 30., None);
        assert!(s.met[0]);
        near(s.poses[1].way(Z), not(Z));
        assert!((s.poses[1].put([0., 0., 10.])[2] - 10.).abs() < 1e-6, "2 mm off a face at 8");
        let x = s.poses[1].way(X);
        assert!(x.iter().filter(|v| v.abs() > 1e-6).count() == 1, "{x:?} is square");
    }

    /// Two bolts through two pairs of holes. Holes as far apart as each other hold, and with 1 mm between them the second
    /// mate cannot hold with the first, and is the one that is named.
    #[test]
    fn a_mate_that_cannot_hold_with_the_others_is_named() {
        let start = [Pose::STILL, Pose::new([4., 9., 30.], [0., 0., 20.])];
        let down = joint(How::Against, flat([0., 0., 8.], Z), flat([0.; 3], not(Z)), 0.);
        let hole = |x: f64, y: f64| joint(How::Concentric, axis([x, 0., 0.], Z), axis([y, 0., 0.], Z), 0.);
        let s = solve(&start, &[true, false], &[down, hole(-30., -30.), hole(30., 30.)], 80., None);
        assert_eq!((s.met.clone(), s.total), (vec![true; 3], 0));
        near(s.poses[1].at, [0., 0., 8.]);
        let s = solve(&start, &[true, false], &[down, hole(-30., -30.), hole(30., 31.)], 80., None);
        assert_eq!(s.met, [true, true, false]);
        assert!((s.poses[1].put([-30., 0., 0.])[0] + 30.).abs() < 1e-6, "the ones before it still hold");
    }

    /// A lid on a hinge pin along y, opened by 30 degrees: the end of its 100 mm is 50 mm up.
    #[test]
    fn a_lid_opens_by_an_angle() {
        let start = [Pose::STILL, Pose::new([0., 0., 1.], [0., -10., 0.])];
        let pin = joint(How::Concentric, axis([0.; 3], Y), axis([0.; 3], Y), 0.);
        let end = joint(How::Flush, flat([0., 20., 0.], Y), flat([0., 20., 0.], Y), 0.);
        let open = |by| joint(How::Angle, flat([0.; 3], Z), flat([0.; 3], Z), by);
        let s = solve(&start, &[true, false], &[pin, end], 100., None);
        assert!(s.total == 1 && matches!(s.moves[1], Some(Move::Turn(v)) if len(sub(v, Y)) < 1e-6), "{:?}", s.moves);
        let s = solve(&start, &[true, false], &[pin, end, open(30.)], 100., None);
        assert_eq!((s.met.clone(), s.total), (vec![true; 3], 0));
        near(s.poses[1].put([100., 0., 0.]), [100. * 0.75f64.sqrt(), 0., 50.]);
    }

    /// Faces that look the same way, or against each other, leave a free block its three slides and the turn around that way.
    /// So a hinge with no angle is shut, whichever way its axis lies.
    #[test]
    fn an_angle_of_nothing_or_of_half_a_turn_takes_two_turns_away() {
        let start = [Pose::STILL, Pose::new([5., 6., 7.], [20., 10., 0.])];
        let turned = |by| joint(How::Angle, flat([0.; 3], Z), flat([0.; 3], Z), by);
        for (by, way) in [(0., Z), (180., not(Z))] {
            let s = solve(&start, &[true, false], &[turned(by)], 100., None);
            assert_eq!((s.met.clone(), s.total), (vec![true], 4), "{by}");
            near(s.poses[1].way(Z), way);
        }
        let start = [Pose::STILL, Pose::new([0., 0., 1.], [-10., 0., 0.])];
        let pin = joint(How::Concentric, axis([0.; 3], X), axis([0.; 3], X), 0.);
        let end = joint(How::Flush, flat([20., 0., 0.], X), flat([20., 0., 0.], X), 0.);
        for (by, way) in [(0., Z), (180., not(Z))] {
            let s = solve(&start, &[true, false], &[pin, end, turned(by)], 100., None);
            assert_eq!((s.met.clone(), s.total), (vec![true; 3], 0), "{by}");
            near(s.poses[1].way(Z), way);
        }
    }

    /// A chain: a block on the plate and a cap on the block. The part that was mated last moves, and the block stays.
    #[test]
    fn only_the_part_that_was_mated_last_moves() {
        let start = [Pose::STILL, Pose::new([5., 0., 8.], [0.; 3]), Pose::new([70., 0., 0.], [0.; 3])];
        let lid = Joint { how: How::Against, a: (1, flat([0., 0., 40.], Z)), b: (2, flat([0.; 3], not(Z))), by: 0. };
        let s = solve(&start, &[true, false, false], &[lid], 80., Some(2));
        near(s.poses[1].at, start[1].at);
        near(s.poses[2].at, [70., 0., 48.]);
        // The block has all six ways, and the cap comes with it and has three of its own.
        assert_eq!((s.total, s.free), (9, vec![0, 6, 6]));
    }
}
