//! Row 167: the stress at a cut-out with or without a doubler, and at a joggle, by finite elements that are meshed here:
//! `statics cutout FILE.cutout [--json]` and `statics joggle FILE.joggle [--json]`.
//!
//! Cut-out: a rectangular plate, a hole in its middle (an ellipse, or a rectangle with round corners) and, where asked, a doubler of one
//! width round the hole on both sides. Even stresses act on the edges of the plate. Joggle: a strip that steps aside over a length with
//! two bends, pulled, its ends kept from turning and free to move sideways, wide enough that it does not draw in.
//!
//! Each is worked on two meshes. Where the largest stress still changes by more than 3 % the answer is Not checked.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::fem::{invariants, Axes, Body, Element, Mesh, Stuff, V3};
use crate::field::{self, Book};
use crate::hold::{margin, need_factor, need_ratio_in, whole};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::shop::pass;
use crate::verdict::Check;

pub const HEADER: &str = "statics cutout 1";
pub const END: &str = "end of the cutout";
pub const JOGGLE: &str = "statics joggle 1";
pub const JOGGLE_END: &str = "end of the joggle";
const CHANGE: f64 = 0.03;

#[derive(Clone, Copy)]
pub enum Hole {
    Ellipse,
    /// The radius of the corners.
    Round(f64),
}

pub struct Plate {
    pub width: f64,
    pub height: f64,
    pub hole: Hole,
    pub a: f64,
    pub b: f64,
    pub thick: f64,
    /// Width of the doubler round the hole, and how much thickness of the plate's own material it adds.
    pub doubler: Option<(f64, f64)>,
    pub e: f64,
    pub nu: f64,
    /// Along x, along y, and shear, at the edges.
    pub load: V3,
}

impl Plate {
    /// A point of the hole and the way out of the plate there turned round, that is into the plate. Octants go round from +x.
    fn outline(&self, octant: usize, x: f64) -> ([f64; 2], [f64; 2]) {
        let (quarter, second) = (octant / 2, octant % 2 == 1);
        // From the axis at 0 to the diagonal at 1.
        let d = if second { 1. - x } else { x };
        // In the first quarter: near the x axis, or near the y axis.
        let near_x = second == (quarter % 2 == 1);
        let (p, n) = match self.hole {
            Hole::Ellipse => {
                let t = if near_x { PI / 4. * d } else { PI / 2. - PI / 4. * d };
                ([self.a * t.cos(), self.b * t.sin()], [self.b * t.cos(), self.a * t.sin()])
            }
            Hole::Round(r) => {
                let straight = if near_x { self.b - r } else { self.a - r };
                let part = if straight < 1e-9 * self.a { 0. } else { 0.5 };
                if d < part {
                    // Finer towards the corner.
                    let along = straight * (1. - (1. - d / part).powf(1.6));
                    if near_x { ([self.a, along], [1., 0.]) } else { ([along, self.b], [0., 1.]) }
                } else {
                    let turn = (d - part) / (1. - part) * PI / 4.;
                    let t = if near_x { turn } else { PI / 2. - turn };
                    ([self.a - r + r * t.cos(), self.b - r + r * t.sin()], [t.cos(), t.sin()])
                }
            }
        };
        let l = n[0].hypot(n[1]);
        let (sx, sy) = (if quarter == 0 || quarter == 3 { 1. } else { -1. }, if quarter < 2 { 1. } else { -1. });
        ([sx * p[0], sy * p[1]], [sx * n[0] / l, sy * n[1] / l])
    }

    /// `round`: elements round the hole, a multiple of 16. `rows`: rows in the doubler and outside it.
    pub fn work(&self, round: usize, rows: (usize, usize)) -> Result<Found, String> {
        let m = 2 * round;
        let per = m / 8;
        let inner = if self.doubler.is_some() { rows.0 } else { 0 };
        let wide = self.doubler.map_or(0., |d| d.0);
        let (hw, hh) = (self.width / 2., self.height / 2.);
        let corner = hh.atan2(hw);
        let keys = [0., corner, PI / 2., PI - corner, PI, PI + corner, 1.5 * PI, 2. * PI - corner, 2. * PI];
        let edge = |j: usize| -> [f64; 2] {
            let (i, x) = (j / per, (j % per) as f64 / per as f64);
            let t = keys[i] + (keys[i + 1] - keys[i]) * x;
            let (c, s) = (t.cos(), t.sin());
            let r = (hw / c.abs().max(1e-300)).min(hh / s.abs().max(1e-300));
            [r * c, r * s]
        };
        let hole = |j: usize, k: f64| -> [f64; 2] {
            let (p, n) = self.outline(j / per, (j % per) as f64 / per as f64);
            [p[0] + n[0] * k, p[1] + n[1] * k]
        };
        let away = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
        // The first row outside is as thick as the shortest side of an element there, and the rows grow evenly to the edge.
        let short = (0..round).map(|j| away(hole((2 * j + 2) % m, wide), hole(2 * j, wide))).fold(f64::INFINITY, f64::min);
        let gap = (0..m).map(|j| away(edge(j), hole(j, wide))).fold(f64::INFINITY, f64::min);
        let n = rows.1;
        let (mut lo, mut hi) = (1.0001f64, 3.0f64);
        if short * (n as f64) < gap {
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if short * (mid.powi(n as i32) - 1.) / (mid - 1.) < gap { lo = mid } else { hi = mid }
            }
        }
        let grow = lo;
        let place = |i: usize, j: usize| -> [f64; 2] {
            if inner > 0 && i <= inner {
                return hole(j, wide * i as f64 / inner as f64);
            }
            let f = (grow.powi((i - inner) as i32) - 1.) / (grow.powi(n as i32) - 1.);
            let (p, q) = (hole(j, wide), edge(j));
            [p[0] * (1. - f) + q[0] * f, p[1] * (1. - f) + q[1] * f]
        };
        let r = 2 * (inner + n);
        let mut mesh = Mesh::default();
        let mut at = vec![vec![usize::MAX; m]; r + 1];
        for (i, row) in at.iter_mut().enumerate() {
            for (j, k) in row.iter_mut().enumerate() {
                if i % 2 == 1 && j % 2 == 1 {
                    continue;
                }
                let p = if i % 2 == 0 { place(i / 2, j) } else {
                    let (p, q) = (place(i / 2, j), place(i / 2 + 1, j));
                    [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]
                };
                *k = mesh.nodes.len();
                mesh.ids.push(mesh.nodes.len() as u64 + 1);
                mesh.nodes.push([p[0], p[1], 0.]);
            }
        }
        let (mut of, mut thickness) = (vec![], vec![]);
        for i in (0..r).step_by(2) {
            for j in (0..m).step_by(2) {
                let q = |a: usize, b: usize| at[a][b % m];
                let nodes = vec![q(i, j), q(i + 2, j), q(i + 2, j + 2), q(i, j + 2), q(i + 1, j), q(i + 2, j + 1), q(i + 1, j + 2), q(i, j + 1)];
                mesh.elements.push(Element { id: mesh.elements.len() as u64 + 1, kind: crate::fem::Kind::Quad, thick: false, nodes });
                let doubled = i / 2 < inner;
                of.push(usize::from(doubled));
                thickness.push(self.thick + if doubled { self.doubler.map_or(0., |d| d.1) } else { 0. });
            }
        }
        let stuff = Stuff::even(self.e, self.nu, 0.)?;
        let count = mesh.elements.len();
        let body = Body { mesh: &mesh, stuff: vec![stuff.clone(), stuff], of, axes: vec![Axes::Whole; count], thickness, warm: None };
        let mut loads = vec![0.; 2 * mesh.nodes.len()];
        for j in (0..m).step_by(2) {
            let side = vec![at[r][j], at[r][(j + 2) % m], at[r][j + 1]];
            let mid = mesh.nodes[side[2]];
            // Which edge of the plate it lies on.
            let on = if (mid[0].abs() - hw).abs() < 1e-9 * hw { [mid[0].signum(), 0.] } else { [0., mid[1].signum()] };
            let t = [self.load[0] * on[0] + self.load[2] * on[1], self.load[2] * on[0] + self.load[1] * on[1], 0.];
            let element = (r / 2 - 1) * round + j / 2;
            body.push(&[(element, side)], t, 0., &mut loads);
        }
        // The loads balance: three holds that carry nothing.
        let (p, q) = (at[r][0], at[r][m / 2]);
        let held = BTreeMap::from([((p, 0), 0.), ((p, 1), 0.), ((q, 1), 0.)]);
        let u = body.solve(&held, &loads)?;
        let s = body.stresses(&u)?;
        let mut f = Found::default();
        for ((ring, node), v) in &s {
            let size = invariants(v).0;
            let row = if (0..m).any(|j| at[0][j] == *node) { 0 } else if inner > 0 && *ring == 0 && (0..m).any(|j| at[2 * inner][j] == *node) { 1 } else { 2 };
            if row == 0 {
                // At a free edge the stress along it is all there is.
                let along = v[0] + v[1];
                if along > f.most.0 { f.most = (along, mesh.nodes[*node]) }
                if along < f.least.0 { f.least = (along, mesh.nodes[*node]) }
            }
            if row == 1 && size > f.beside.0 {
                f.beside = (size, mesh.nodes[*node]);
            }
            if size > f.mises.0 {
                f.mises = (size, mesh.nodes[*node]);
            }
        }
        f.nodes = mesh.nodes.len();
        Ok(f)
    }
}

/// Stress and place: the largest and least along the edge of the hole, the largest von Mises stress anywhere, and in the plate beside a doubler.
#[derive(Default, Clone, Copy, Debug)]
pub struct Found {
    pub most: (f64, V3),
    pub least: (f64, V3),
    pub mises: (f64, V3),
    pub beside: (f64, V3),
    pub nodes: usize,
}

fn settled(j: &mut Job, what: &str, before: f64, now: f64) -> bool {
    let off = (now / before - 1.).abs();
    let ok = off <= CHANGE;
    let name = format!("{what}, mesh fine enough");
    j.checks.push(if ok { pass(name, format!("{} % between two meshes", number(off * 100.))) } else { Check::not_checked(name, format!("{} % between two meshes. Write a larger fineness.", number(off * 100.))) });
    ok
}

fn place(p: V3) -> String {
    format!("x {} mm, y {} mm", number(p[0] * 1e3), number(p[1] * 1e3))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "cut-out")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (width, height) = (need_pos(&mut b, "plate width", Kind::LENGTH)?, need_pos(&mut b, "plate height", Kind::LENGTH)?);
    let thick = need_pos(&mut b, "plate thickness", Kind::LENGTH)?;
    let g = b.need("hole", "Write ellipse (a circle is one too), or rectangle.")?;
    let (hx, hy) = (need_pos(&mut b, "hole width", Kind::LENGTH)?, need_pos(&mut b, "hole height", Kind::LENGTH)?);
    let radius = opt_pos(&mut b, "corner radius", Kind::LENGTH)?;
    let hole = match (g.1.as_str(), radius) {
        ("ellipse", None) => Hole::Ellipse,
        ("rectangle", Some(r)) if r <= hx.min(hy) / 2. * (1. + 1e-9) => Hole::Round(r.min(hx.min(hy) / 2.)),
        ("rectangle", Some(_)) => return Err("the corner radius is at most half of the smaller side of the hole.".into()),
        ("rectangle", None) => return Err("a rectangular hole needs its corner radius: at a sharp corner the stress has no end.".into()),
        ("ellipse", Some(_)) => return Err("an ellipse has no corner radius.".into()),
        (o, _) => return Err(format!("line {}: the hole is ellipse or rectangle, not \"{o}\".", g.0)),
    };
    let doubler = match (opt_pos(&mut b, "doubler width", Kind::LENGTH)?, opt_pos(&mut b, "doubler thickness", Kind::LENGTH)?) {
        (Some(w), Some(t)) => Some((w, t)),
        (None, None) => None,
        _ => return Err("a doubler needs its width round the hole and its thickness, that of both sides together.".into()),
    };
    let both = match b.once("doubler sides")? {
        None => None,
        Some(g) => match g.1.as_str() {
            "two" => Some(true),
            "one" => Some(false),
            o => return Err(format!("line {}: doubler sides is one or two, not \"{o}\".", g.0)),
        },
    };
    if doubler.is_some() != both.is_some() {
        return Err("a doubler needs doubler sides = two, or one; without a doubler the line has no place.".into());
    }
    let reach = doubler.map_or(0., |d| d.0);
    if hx / 2. + reach >= 0.9 * width / 2. || hy / 2. + reach >= 0.9 * height / 2. {
        return Err("the hole with its doubler has to end before nine tenths of the way to the edge of the plate.".into());
    }
    let e = need_pos(&mut b, "modulus", Kind::PRESSURE)?;
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.49, "Of the plate.")?;
    let mut stress = |k: &str| -> Result<f64, String> { field::qty(k, &b.need(k, "At the edge of the plate. Write 0 MPa if there is none.")?, Kind::PRESSURE) };
    let load = [stress("stress x")?, stress("stress y")?, stress("shear")?];
    let largest = load.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    if largest == 0. {
        return Err("no stress acts on the plate.".into());
    }
    let factor = need_factor(&mut b, "factor")?;
    let allow = opt_pos(&mut b, "allowable stress", Kind::PRESSURE)?;
    let fine = b.once("fineness")?.map_or(Ok(1), |g| whole("fineness", &g, 1, 4))?;
    b.finish("title, plate width, plate height, plate thickness, hole, hole width, hole height, corner radius, doubler width, doubler thickness, doubler sides, modulus, poisson ratio, stress x, stress y, shear, factor, allowable stress, fineness")?;
    let p = Plate { width, height, hole, a: hx / 2., b: hy / 2., thick, doubler, e, nu, load };
    let (coarse, now) = (p.work(16 * (fine + 1), (2 + fine, 4 * fine + 4))?, p.work(16 * (fine + 2), (3 + fine, 4 * fine + 8))?);
    let mut j = Job::new(format!("Stress at a cut-out {title}"));
    j.value("largest stress along the edge of the hole", now.most.0 / 1e6, "MPa");
    j.value("least stress along the edge of the hole", now.least.0 / 1e6, "MPa");
    j.value("largest von Mises stress", now.mises.0 / 1e6, "MPa");
    j.value("largest stress over the largest edge stress", now.most.0.max(-now.least.0) / largest, "");
    j.lines.push(format!("largest at {}, least at {}, von Mises at {}", place(now.most.1), place(now.least.1), place(now.mises.1)));
    let peak = |f: &Found| f.most.0.max(-f.least.0);
    let mut ok = settled(&mut j, "hole edge", peak(&coarse), peak(&now));
    if doubler.is_some() {
        j.value("von Mises stress in the plate beside the doubler", now.beside.0 / 1e6, "MPa");
        ok &= settled(&mut j, "beside the doubler", coarse.beside.0, now.beside.0);
    }
    if both == Some(false) {
        ok = false;
        j.checks.push(Check::not_checked("doubler on one side", "it bends the plate, which is not worked here: the stresses above are too low for it."));
    }
    margin(&mut j, "largest stress", now.mises.0, allow, factor, 1e6, "MPa", "allowable stress");
    if !ok {
        crate::hold::no_pass(&mut j, "largest stress", "The stress itself is not certain yet.");
    }
    j.notes.push(format!("Plane stress, elastic, {} nodes in the finer mesh. The doubler is taken as one with the plate, as if bonded all over: rivets that slip pass on less and load their own holes. Buckling of the plate and a load on the hole itself are not worked.", now.nodes));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("cutout", argv, run)
}

pub struct Joggle {
    pub thick: f64,
    pub depth: f64,
    pub length: f64,
    pub radius: f64,
    pub flat: f64,
    pub e: f64,
    pub nu: f64,
}

impl Joggle {
    /// The angle of the ramp, and the length of its straight part.
    pub fn ramp(&self) -> Result<(f64, f64), String> {
        let straight = |t: f64| (self.length - 2. * self.radius * t.sin()) / t.cos();
        let step = |t: f64| 2. * self.radius * (1. - t.cos()) + straight(t) * t.sin();
        let most = (self.length / 2. / self.radius).min(1.).asin().min(80f64.to_radians());
        if step(most) < self.depth {
            return Err("the joggle does not reach its depth over this length with these bends (up to 80 deg). Make it longer, or the bends tighter.".into());
        }
        let (mut lo, mut hi) = (0., most);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if step(mid) < self.depth { lo = mid } else { hi = mid }
        }
        Ok((lo, straight(lo).max(0.)))
    }

    /// The largest and the least principal stress for a mean stress of 1 in the flats, with their places, and the stresses of the two faces
    /// in the middle of the first flat.
    pub fn work(&self, rows: usize) -> Result<((f64, V3), (f64, V3), [f64; 2]), String> {
        let (angle, straight) = self.ramp()?;
        let h = self.thick / rows as f64;
        // Way along the middle line: length, and +1 or -1 where it bends.
        let parts = [(self.flat, 0.), (self.radius * angle, 1.), (straight, 0.), (self.radius * angle, -1.), (self.flat, 0.)];
        let (mut x, mut y, mut a) = (0.0f64, 0.0f64, 0.0f64);
        let mut line: Vec<[f64; 3]> = vec![];
        for (l, bend) in parts {
            if l < 1e-6 * self.thick {
                continue;
            }
            let n = (if bend == 0. { (l / (2. * h)).ceil().max(1.) } else { (l / h).ceil().max(2.) }) as usize;
            let go = |u: f64| -> [f64; 3] {
                if bend == 0. {
                    [x + u * a.cos(), y + u * a.sin(), a]
                } else {
                    let b = a + bend * u / self.radius;
                    [x + bend * self.radius * (b.sin() - a.sin()), y - bend * self.radius * (b.cos() - a.cos()), b]
                }
            };
            line.extend((0..2 * n).map(|i| go(l * i as f64 / (2 * n) as f64)));
            let end = go(l);
            (x, y, a) = (end[0], end[1], end[2]);
        }
        line.push([x, y, a]);
        let across = 2 * rows;
        let mut mesh = Mesh::default();
        let mut at = vec![vec![usize::MAX; across + 1]; line.len()];
        for (i, p) in line.iter().enumerate() {
            for j in 0..=across {
                if i % 2 == 1 && j % 2 == 1 {
                    continue;
                }
                let o = self.thick * (j as f64 / across as f64 - 0.5);
                at[i][j] = mesh.nodes.len();
                mesh.ids.push(mesh.nodes.len() as u64 + 1);
                mesh.nodes.push([p[0] - o * p[2].sin(), p[1] + o * p[2].cos(), 0.]);
            }
        }
        for i in (0..line.len() - 1).step_by(2) {
            for j in (0..across).step_by(2) {
                let nodes = vec![at[i][j], at[i + 2][j], at[i + 2][j + 2], at[i][j + 2], at[i + 1][j], at[i + 2][j + 1], at[i + 1][j + 2], at[i][j + 1]];
                mesh.elements.push(Element { id: mesh.elements.len() as u64 + 1, kind: crate::fem::Kind::Quad, thick: true, nodes });
            }
        }
        let count = mesh.elements.len();
        let body = Body { mesh: &mesh, stuff: vec![Stuff::even(self.e, self.nu, 0.)?], of: vec![0; count], axes: vec![Axes::Whole; count], thickness: vec![1.; count], warm: None };
        // Both ends stay upright. One is drawn away by a hundredth of the thickness, and the pull that this takes is worked back to 1.
        let last = line.len() - 1;
        let mut held = BTreeMap::new();
        for j in 0..=across {
            held.insert((at[0][j], 0), 0.);
            held.insert((at[last][j], 0), self.thick / 100.);
        }
        held.insert((at[0][rows], 1), 0.);
        let u = body.solve(&held, &vec![0.; 2 * mesh.nodes.len()])?;
        let pushes = body.pushes(&u)?;
        let pull: f64 = (0..=across).map(|j| pushes[2 * at[last][j]]).sum();
        let by = self.thick / pull;
        let s = body.stresses(&u)?;
        let (mut most, mut least) = ((f64::NEG_INFINITY, [0.; 3]), (f64::INFINITY, [0.; 3]));
        for ((_, n), v) in &s {
            let (_, hi, lo) = invariants(&v.map(|x| x * by));
            if hi > most.0 { most = (hi, mesh.nodes[*n]) }
            if lo < least.0 { least = (lo, mesh.nodes[*n]) }
        }
        // A station with corner nodes near the middle of the flat.
        let mid = (0..=last).step_by(2).min_by(|p, q| (line[*p][0] - self.flat / 2.).abs().total_cmp(&(line[*q][0] - self.flat / 2.).abs())).unwrap_or(0);
        Ok((most, least, [s[&(0, at[mid][0])][0] * by, s[&(0, at[mid][across])][0] * by]))
    }
}

pub fn joggle(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, JOGGLE, JOGGLE_END, "joggle")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let thick = need_pos(&mut b, "thickness", Kind::LENGTH)?;
    let depth = need_pos(&mut b, "depth", Kind::LENGTH)?;
    let length = need_pos(&mut b, "length", Kind::LENGTH)?;
    let inside = need_pos(&mut b, "inside bend radius", Kind::LENGTH)?;
    let e = need_pos(&mut b, "modulus", Kind::PRESSURE)?;
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.49, "Of the strip.")?;
    let pull = need_pos(&mut b, "pull per width", Kind::LINE_LOAD)?;
    let factor = need_factor(&mut b, "factor")?;
    let allow = opt_pos(&mut b, "allowable stress", Kind::PRESSURE)?;
    let fine = b.once("fineness")?.map_or(Ok(1), |g| whole("fineness", &g, 1, 4))?;
    b.finish("title, thickness, depth, length, inside bend radius, modulus, poisson ratio, pull per width, factor, allowable stress, fineness")?;
    // Flats of eight thicknesses: the bends are over by then.
    let g = Joggle { thick, depth, length, radius: inside + thick / 2., flat: 8. * thick, e, nu };
    let mut j = Job::new(format!("Stress at a joggle {title}"));
    let mean = pull / thick;
    let ((before, _), _, _) = g.work(2 + 2 * fine)?;
    let (most, least, faces) = g.work(4 + 2 * fine)?;
    j.value("angle of the ramp", g.ramp()?.0.to_degrees(), "deg");
    j.value("mean stress", mean / 1e6, "MPa");
    j.value("largest stress", most.0 * mean / 1e6, "MPa");
    j.value("least stress", least.0 * mean / 1e6, "MPa");
    j.value("largest stress over the mean", most.0, "");
    j.value("stress in the flat, one face", faces[0] * mean / 1e6, "MPa");
    j.value("stress in the flat, other face", faces[1] * mean / 1e6, "MPa");
    j.lines.push(format!("largest at {}, least at {} from the middle of the held end", place(most.1), place(least.1)));
    let ok = settled(&mut j, "bend", before, most.0);
    margin(&mut j, "largest stress", most.0.max(-least.0) * mean, allow, factor, 1e6, "MPa", "allowable stress");
    if !ok {
        crate::hold::no_pass(&mut j, "largest stress", "The stress itself is not certain yet.");
    }
    j.notes.push("Elastic, plane strain, ends kept from turning and free to move sideways: the pull bends the whole step, which is on the safe side for a joggle that is fastened down close by. Small movements: the pull does not straighten the step. Stress left from forming, contact and fasteners are not worked.".into());
    Ok(j)
}

pub fn joggle_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("joggle", argv, joggle)
}
