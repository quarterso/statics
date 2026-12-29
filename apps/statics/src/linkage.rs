//! Row 22: a planar mechanism of pin joints, rigid links and sliders, driven by one link about a ground pin. The positions
//! are solved by Newton's method in small steps from the pose you give, so the mechanism stays in the way it was put
//! together. The forces are those of static equilibrium under the loads you type: one linear solve with the transposed
//! constraint matrix gives the axial force of every link, the slider reactions and the torque at the drive.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{q, segs, Job};
use crate::shop::{degrees, fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics linkage 1";
pub const END: &str = "end of the linkage";
/// The step of the drive, degrees.
const STEP: f64 = 0.25;

#[derive(Clone)]
struct Point {
    name: String,
    p: [f64; 2],
    ground: bool,
}

struct Mech {
    pts: Vec<Point>,
    links: Vec<(usize, usize, f64)>,
    /// Point, a place on the line, the unit normal of the line.
    sliders: Vec<(usize, [f64; 2], [f64; 2])>,
    drive: (usize, usize),
}

impl Mech {
    fn var(&self, i: usize) -> Option<usize> {
        (!self.pts[i].ground).then(|| 2 * self.pts[..i].iter().filter(|p| !p.ground).count())
    }

    /// The residuals and their derivatives at these places, with the drive at `theta`.
    fn system(&self, x: &[[f64; 2]], theta: f64) -> (Vec<f64>, Vec<Vec<f64>>) {
        let n = 2 * self.pts.iter().filter(|p| !p.ground).count();
        let mut g = vec![];
        let mut j = vec![];
        let row = |parts: &[(usize, [f64; 2])]| {
            let mut r = vec![0.0; n];
            for (i, d) in parts {
                if let Some(v) = self.var(*i) {
                    r[v] += d[0];
                    r[v + 1] += d[1];
                }
            }
            r
        };
        for &(a, b, len) in &self.links {
            let d = [x[a][0] - x[b][0], x[a][1] - x[b][1]];
            let l = d[0].hypot(d[1]);
            let u = [d[0] / l, d[1] / l];
            g.push(l - len);
            j.push(row(&[(a, u), (b, [-u[0], -u[1]])]));
        }
        for &(i, at, nor) in &self.sliders {
            g.push((x[i][0] - at[0]) * nor[0] + (x[i][1] - at[1]) * nor[1]);
            j.push(row(&[(i, nor)]));
        }
        // The angle of the drive link, as a residual in radians with no jump.
        let (a, b) = self.drive;
        let d = [x[b][0] - x[a][0], x[b][1] - x[a][1]];
        let r2 = d[0] * d[0] + d[1] * d[1];
        let diff = d[1].atan2(d[0]) - theta;
        g.push(diff.sin().atan2(diff.cos()));
        let grad = [-d[1] / r2, d[0] / r2];
        j.push(row(&[(b, grad), (a, [-grad[0], -grad[1]])]));
        (g, j)
    }
}

/// Solves a square system by elimination with pivoting. None when it is singular. The second value is the smallest pivot.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<(Vec<f64>, f64)> {
    let n = b.len();
    let mut least = f64::INFINITY;
    for c in 0..n {
        let p = (c..n).max_by(|&i, &k| a[i][c].abs().total_cmp(&a[k][c].abs()))?;
        a.swap(c, p);
        b.swap(c, p);
        least = least.min(a[c][c].abs());
        if a[c][c].abs() < 1e-12 {
            return None;
        }
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    for c in (0..n).rev() {
        for k in c + 1..n {
            b[c] -= a[c][k] * b[k];
        }
        b[c] /= a[c][c];
    }
    Some((b, least))
}

/// Newton from `x`. The pose that fits the drive angle, or None.
fn settle(m: &Mech, mut x: Vec<[f64; 2]>, theta: f64, size: f64) -> Option<Vec<[f64; 2]>> {
    for _ in 0..50 {
        let (g, j) = m.system(&x, theta);
        if g.iter().all(|v| v.abs() < 1e-11 * size.max(1.)) {
            return Some(x);
        }
        let (d, _) = solve(j, g.iter().map(|v| -v).collect())?;
        for (i, place) in x.iter_mut().enumerate() {
            if let Some(v) = m.var(i) {
                if d[v].abs().max(d[v + 1].abs()) > 0.2 * size {
                    return None;
                }
                place[0] += d[v];
                place[1] += d[v + 1];
            }
        }
    }
    None
}

struct Pose {
    deg: f64,
    x: Vec<[f64; 2]>,
    /// Drive torque N·m, link forces N (tension above 0), the smallest pivot of the constraint matrix against its size.
    torque: f64,
    forces: Vec<f64>,
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "linkage")?);
    let mut pts: Vec<Point> = vec![];
    for (key, ground) in [("ground", true), ("point", false)] {
        for g in b.many(key) {
            let s = segs(&g.1);
            if s.len() != 3 {
                return Err(format!("line {}: a {key} is NAME; X; Y.", g.0));
            }
            if pts.iter().any(|p| p.name == s[0]) {
                return Err(format!("line {}: the point {} is there twice.", g.0, s[0]));
            }
            pts.push(Point { name: s[0].into(), p: [q("X", g.0, s[1], Kind::LENGTH)?, q("Y", g.0, s[2], Kind::LENGTH)?], ground });
        }
    }
    let find = |n: &str, line: usize| pts.iter().position(|p| p.name == n).ok_or_else(|| format!("line {line}: there is no point {n}."));
    let dist = |a: usize, c: usize| (pts[a].p[0] - pts[c].p[0]).hypot(pts[a].p[1] - pts[c].p[1]);
    let mut links = vec![];
    for g in b.many("link") {
        let s = segs(&g.1);
        if s.len() != 2 && s.len() != 3 {
            return Err(format!("line {}: a link is A; B, or A; B; LENGTH.", g.0));
        }
        let (a, c) = (find(s[0], g.0)?, find(s[1], g.0)?);
        let len = if s.len() == 3 { q("length", g.0, s[2], Kind::LENGTH)? } else { dist(a, c) };
        if a == c || len <= 0. || dist(a, c) <= 0. {
            return Err(format!("line {}: a link joins two points that stand apart, with a length above 0.", g.0));
        }
        links.push((a, c, len));
    }
    let mut sliders = vec![];
    for g in b.many("slider") {
        let s = segs(&g.1);
        if s.len() != 4 {
            return Err(format!("line {}: a slider is POINT; X; Y; ANGLE deg: the line that the point slides on.", g.0));
        }
        let i = find(s[0], g.0)?;
        if pts[i].ground {
            return Err(format!("line {}: {} is a ground point and cannot slide.", g.0, s[0]));
        }
        let at = [q("X", g.0, s[1], Kind::LENGTH)?, q("Y", g.0, s[2], Kind::LENGTH)?];
        let a = degrees("angle", g.0, s[3])?.to_radians();
        sliders.push((i, at, [-a.sin(), a.cos()]));
    }
    let d = b.need("drive", "Write drive = A; B; from 0 deg; to 360 deg, with A a ground point.")?;
    let s = segs(&d.1);
    if s.len() != 4 {
        return Err(format!("line {}: the drive is A; B; from ANGLE deg; to ANGLE deg.", d.0));
    }
    let (da, db) = (find(s[0], d.0)?, find(s[1], d.0)?);
    if !pts[da].ground || pts[db].ground || !links.iter().any(|l| (l.0, l.1) == (da, db) || (l.0, l.1) == (db, da)) {
        return Err(format!("line {}: the drive is a link from a ground point to a moving point, and that link is written as a link too.", d.0));
    }
    let end = |t: &str, word: &str| t.strip_prefix(word).ok_or_else(|| format!("line {}: \"{t}\" has to begin with {word}.", d.0)).and_then(|r| degrees(word.trim(), d.0, r));
    let (from, to) = (end(s[2], "from ")?, end(s[3], "to ")?);
    if !(to > from && to - from <= 360.) {
        return Err(format!("line {}: the drive goes from one angle up to a greater one, at most 360 deg further.", d.0));
    }
    let mut loads = vec![];
    for g in b.many("load") {
        let s = segs(&g.1);
        if s.len() != 3 {
            return Err(format!("line {}: a load is POINT; Fx; Fy.", g.0));
        }
        loads.push((find(s[0], g.0)?, [q("Fx", g.0, s[1], Kind::FORCE)?, q("Fy", g.0, s[2], Kind::FORCE)?]));
    }
    let mut travels = vec![];
    for g in b.many("travel") {
        let s = segs(&g.1);
        let (p, least) = match s[..] {
            [p, l] => (find(p, g.0)?, l.strip_prefix("at least ").ok_or_else(|| format!("line {}: travel is POINT; at least LENGTH.", g.0))?),
            _ => return Err(format!("line {}: travel is POINT; at least LENGTH.", g.0)),
        };
        travels.push((p, q("travel", g.0, least, Kind::LENGTH)?));
    }
    let torque_limit = b.once("torque limit")?.map(|g| field::pos("torque limit", &g, Kind::MOMENT)).transpose()?;
    let force_limit = b.once("link force limit")?.map(|g| field::pos("link force limit", &g, Kind::FORCE)).transpose()?;
    b.finish("ground, point, link, slider, drive, load, travel, torque limit, link force limit")?;

    let m = Mech { pts: pts.clone(), links, sliders, drive: (da, db) };
    let unknowns = 2 * pts.iter().filter(|p| !p.ground).count();
    let equations = m.links.len() + m.sliders.len() + 1;
    if unknowns != equations {
        return Err(format!("{unknowns} unknown places and {equations} conditions. {} Only a mechanism that one drive fixes is worked.", if equations < unknowns { "Something can move that the drive does not hold." } else { "It is held more than once, so it cannot move, or its forces cannot be told." }));
    }
    let size = m.links.iter().map(|l| l.2).fold(0.0f64, f64::max);
    let start: Vec<[f64; 2]> = pts.iter().map(|p| p.p).collect();
    let angle_of = |x: &[[f64; 2]]| (x[db][1] - x[da][1]).atan2(x[db][0] - x[da][0]).to_degrees();
    // From the pose as given to the first angle of the sweep, the short way round.
    let given = angle_of(&start);
    let turn = {
        let d = (from - given).rem_euclid(360.);
        if d > 180. { d - 360. } else { d }
    };
    let march = |x: Vec<[f64; 2]>, a: f64, c: f64| -> Result<Vec<[f64; 2]>, f64> {
        let n = ((c - a).abs() / STEP).ceil().max(1.) as usize;
        let mut x = x;
        for i in 1..=n {
            let t = a + (c - a) * i as f64 / n as f64;
            x = settle(&m, x, t.to_radians(), size).ok_or(t)?;
        }
        Ok(x)
    };
    let first = settle(&m, start, given.to_radians(), size)
        .ok_or("the pose as given cannot be closed: the lengths and the places do not fit together.")?;
    let mut x = march(first, given, given + turn).map_err(|t| format!("it cannot be turned to the first angle of the sweep: it stops near {} deg.", number(t)))?;
    let mut poses: Vec<Pose> = vec![];
    let mut stopped = None;
    let steps = ((to - from) / STEP).ceil() as usize;
    let mut last_sign = 0.0;
    let mut deg = from;
    for i in 0..=steps {
        let t = from + (to - from) * i as f64 / steps as f64;
        if i > 0 {
            match march(x.clone(), deg, t) {
                Ok(n) => x = n,
                Err(at) => {
                    stopped = Some(format!("it locks near {} deg of the drive", number(at)));
                    break;
                }
            }
        }
        deg = t;
        let (_, jac) = m.system(&x, t.to_radians());
        // The determinant's sign may not change on the way: a change means that the mechanism passed a dead point, where
        // it could go either way.
        let sign = determinant_sign(jac.clone(), size);
        if sign == 0.0 || (last_sign != 0.0 && sign != last_sign) {
            stopped = Some(format!("it passes a dead point near {} deg, where it could go either way", number(t)));
            break;
        }
        last_sign = sign;
        let mut f = vec![0.0; unknowns];
        for (p, load) in &loads {
            if let Some(v) = m.var(*p) {
                f[v] -= load[0];
                f[v + 1] -= load[1];
            }
        }
        let n = equations;
        let transposed: Vec<Vec<f64>> = (0..n).map(|r| (0..n).map(|c| jac[c][r]).collect()).collect();
        let Some((lambda, _)) = solve(transposed, f) else {
            stopped = Some(format!("it is at a dead point at {} deg", number(t)));
            break;
        };
        // F + J^T λ = 0. The force in link i is -λ (tension above 0), the drive torque is λ of the drive condition.
        poses.push(Pose { deg: t, x: x.clone(), torque: lambda[n - 1], forces: lambda[..m.links.len()].iter().map(|v| -v).collect() });
    }

    let mut j = Job::new("Planar linkage");
    j.value("unknowns", unknowns as f64, "");
    match &stopped {
        None => j.checks.push(pass("moves through the whole sweep", format!("from {} to {} deg in steps of {} deg", number(from), number(to), number(STEP)))),
        Some(w) => j.checks.push(fail("moves through the whole sweep", w.clone())),
    }
    if poses.is_empty() {
        return Ok(j);
    }
    let complete = stopped.is_none();
    let every = ((30. / STEP) as usize).max(1);
    for (i, p) in poses.iter().enumerate() {
        if i % every == 0 || i + 1 == poses.len() {
            let places: Vec<String> = pts.iter().enumerate().filter(|(_, q)| !q.ground).map(|(k, q)| format!("{} ({}, {}) mm", q.name, number(round(p.x[k][0] * 1000.)), number(round(p.x[k][1] * 1000.)))).collect();
            j.lines.push(format!("[drive {} deg] {}{}", number(p.deg), places.join(", "), if loads.is_empty() { String::new() } else { format!("; drive torque {} N·m", number(p.torque)) }));
        }
    }
    for (k, pt) in pts.iter().enumerate().filter(|(_, p)| !p.ground) {
        let range = |c: usize| {
            let v = poses.iter().map(|p| p.x[k][c] * 1000.);
            (v.clone().fold(f64::INFINITY, f64::min), v.fold(f64::NEG_INFINITY, f64::max))
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        j.value(format!("{}: least X", pt.name), x0, "mm");
        j.value(format!("{}: greatest X", pt.name), x1, "mm");
        j.value(format!("{}: least Y", pt.name), y0, "mm");
        j.value(format!("{}: greatest Y", pt.name), y1, "mm");
    }
    for (p, least) in &travels {
        // The greatest distance between two places of the point over the sweep.
        let mut far = 0.0f64;
        for a in &poses {
            for c in &poses {
                far = far.max((a.x[*p][0] - c.x[*p][0]).hypot(a.x[*p][1] - c.x[*p][1]));
            }
        }
        let name = format!("travel of {}", pts[*p].name);
        if !complete && far < *least {
            j.checks.push(Check::not_checked(name, "the sweep did not finish, so the travel is not known."));
        } else {
            j.at_least(&name, far * 1000., Some(least * 1000.), "mm");
        }
    }
    if !loads.is_empty() {
        let peak = poses.iter().max_by(|a, c| a.torque.abs().total_cmp(&c.torque.abs())).map(|p| (p.torque, p.deg)).unwrap_or_default();
        j.value("greatest drive torque", peak.0.abs(), "N·m");
        j.value("at drive angle", peak.1, "deg");
        let mut greatest = 0.0f64;
        for (i, l) in m.links.iter().enumerate() {
            let (lo, hi) = poses.iter().map(|p| p.forces[i]).fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(v), a.1.max(v)));
            greatest = greatest.max(lo.abs()).max(hi.abs());
            j.lines.push(format!("[link {} {}] axial force {} to {} N (above 0 is tension)", pts[l.0].name, pts[l.1].name, number(lo), number(hi)));
        }
        for (name, v, limit, unit) in [("drive torque", peak.0.abs(), torque_limit, "N·m"), ("greatest link force", greatest, force_limit, "N")] {
            match limit {
                Some(l) if !complete && v <= l => j.checks.push(Check::not_checked(name, "the sweep did not finish, so the greatest value is not known.")),
                Some(l) => j.at_most(name, v, Some(l), unit),
                None => j.checks.push(Check::not_checked(name, format!("{} {unit}. No limit was typed.", number(v)))),
            }
        }
    } else if torque_limit.is_some() || force_limit.is_some() {
        j.checks.push(Check::not_checked("torque and forces", "no load was typed, so there is nothing to hold against the limit."));
    }
    j.notes.push("Static forces under the loads typed, held constant in direction. Weight of the links, inertia, friction, joint clearance and collision of the links with each other are not looked at.".into());
    j.notes.push("The forces of a body made of three links are those of pin loads only: bending of a real plate or bar is not worked.".into());
    Ok(j)
}

/// A place that is 0 to the last digits of the solve is told as 0.
fn round(v: f64) -> f64 {
    if v.abs() < 1e-7 { 0. } else { v }
}

/// The sign of the determinant, or 0 when the matrix is as good as singular. Lengths are taken against the mechanism's size.
fn determinant_sign(mut a: Vec<Vec<f64>>, size: f64) -> f64 {
    let n = a.len();
    // The drive row is in radians per metre; the others are plain directions.
    if let Some(last) = a.last_mut() {
        last.iter_mut().for_each(|v| *v *= size);
    }
    let mut sign = 1.0;
    for c in 0..n {
        let Some(p) = (c..n).max_by(|&i, &k| a[i][c].abs().total_cmp(&a[k][c].abs())) else { return 0.0 };
        if a[p][c].abs() < 1e-7 {
            return 0.0;
        }
        if p != c {
            a.swap(c, p);
            sign = -sign;
        }
        sign *= a[c][c].signum();
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
        }
    }
    sign
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::job::one_file("linkage", argv, run)
}
