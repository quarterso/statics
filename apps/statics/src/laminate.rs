//! Rows 178 to 181: a laminate of one ply material by classical laminate theory: `statics laminate FILE.laminate [--json]`.
//!
//! ```text
//! Statics laminate 1
//! title = invented test laminate
//! E1 = 140 GPa              ply properties, all typed: nothing is taken
//! E2 = 10 GPa
//! G12 = 5 GPa
//! nu12 = 0.3
//! thickness = 0.125 mm      of one ply
//! Xt = 2000 MPa             strengths along the fibre (tension, compression), across it, and in shear: magnitudes
//! Xc = 1200 MPa
//! Yt = 50 MPa
//! Yc = 200 MPa
//! S = 80 MPa
//! F12 star = -0.5           the Tsai-Wu interaction term F12 = F12star * sqrt(F11 * F22), between -1 and 1 (not 1): typed, never assumed
//! layup = 0 / 90 / 90 / 0   angles in degrees from the x axis to the fibre, from the bottom ply up
//! Nx = 100 N/mm             loads per width: the six of them, 0 when there is none
//! Ny = 0 N/mm
//! Nxy = 0 N/mm
//! Mx = 0 N                  a moment per width is a force (N·mm/mm)
//! My = 0 N
//! Mxy = 0 N
//! rule = symmetric          optional, any number: symmetric, balanced, ten percent, stack N (at most N equal plies together)
//! drop = 2 | 12 mm          optional: plies dropped in one step | the length of the step
//! taper ratio min = 20      the smallest step length over the dropped thickness; needed when there is a drop
//! end of the laminate
//! ```
//! Method: the reduced stiffness Q of a ply, rotated to Qbar, summed over the plies into A, B and D (A = sum Qbar (z2 - z1),
//! B = 1/2 sum Qbar (z2² - z1²), D = 1/3 sum Qbar (z2³ - z1³), z from the mid plane). The strains of the mid plane and the curvatures solve
//! [N; M] = [A B; B D] [e0; k]. A ply has its strains and stresses in its own axes at its bottom and its top. First ply failure: the load
//! factor is the number that all the loads are multiplied by to reach the limit in the first ply, so MS = factor - 1. Maximum stress:
//! each of s1, s2, t12 against its strength (tension or compression by its sign). Tsai-Wu: F1 s1 + F2 s2 + F11 s1² + F22 s2² + F66 t12² +
//! 2 F12 s1 s2 = 1 solved for the factor. The typed load is the load to be carried: put your factor of safety into it.
//! Not in this sum: heat and moisture strains, interlaminar stresses, edges, buckling, and a failure that does not begin in one ply.

use quarter_units::Kind;
use serde_json::json;

use crate::field::{bare, items, margin, n, plain, pos, qty, Book};

pub const HEADER: &str = "Statics laminate 1";
pub const END: &str = "end of the laminate";
const TOL: f64 = 1e-12;
const MOST_PLIES: usize = 400;

#[derive(Debug, Clone)]
pub struct Mat {
    pub e1: f64,
    pub e2: f64,
    pub g12: f64,
    pub nu12: f64,
    pub t: f64,
    pub xt: f64,
    pub xc: f64,
    pub yt: f64,
    pub yc: f64,
    pub s: f64,
    pub f12s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    Symmetric,
    Balanced,
    TenPercent,
    Stack(usize),
}

#[derive(Debug, Clone)]
pub struct Laminate {
    pub title: String,
    pub m: Mat,
    pub angles: Vec<f64>,
    pub load_n: [f64; 3],
    pub load_m: [f64; 3],
    pub rules: Vec<Rule>,
    /// Line, plies dropped, step length in m.
    pub drops: Vec<(usize, usize, f64)>,
    pub taper_min: Option<f64>,
}

pub fn parse(text: &str) -> Result<Laminate, String> {
    let mut b = Book::new(items(text, HEADER, END, "laminate")?);
    let known = "title, E1, E2, G12, nu12, thickness, Xt, Xc, Yt, Yc, S, F12 star, layup, Nx, Ny, Nxy, Mx, My, Mxy, rule, drop, taper ratio min";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut p = |key: &str, kind: Kind, hint: &str| -> Result<f64, String> {
        let g = b.need(key, hint)?;
        pos(key, &g, kind)
    };
    let e1 = p("e1", Kind::PRESSURE, "Nothing is taken for a ply property.")?;
    let e2 = p("e2", Kind::PRESSURE, "Nothing is taken for a ply property.")?;
    let g12 = p("g12", Kind::PRESSURE, "Nothing is taken for a ply property.")?;
    let t = p("thickness", Kind::LENGTH, "Nothing is taken for the thickness of a ply.")?;
    let xt = p("xt", Kind::PRESSURE, "Nothing is taken for a strength.")?;
    let xc = p("xc", Kind::PRESSURE, "Nothing is taken for a strength. Type the compression strength as a positive number.")?;
    let yt = p("yt", Kind::PRESSURE, "Nothing is taken for a strength.")?;
    let yc = p("yc", Kind::PRESSURE, "Nothing is taken for a strength. Type the compression strength as a positive number.")?;
    let s = p("s", Kind::PRESSURE, "Nothing is taken for the shear strength.")?;
    let g = b.need("nu12", "Nothing is taken for the Poisson ratio.")?;
    let nu12 = plain("nu12", &g)?;
    if nu12 * nu12 * e2 / e1 >= 1. {
        return Err(format!("line {}: nu12 {} with E1 and E2 as typed cannot be: nu12² · E2 / E1 has to be under 1.", g.0, n(nu12)));
    }
    let g = b.need("f12 star", "Nothing is taken for the Tsai-Wu interaction term. Type 0 if you mean none; it is a choice of yours, between -1 and 1.")?;
    let f12s = plain("F12 star", &g)?;
    if f12s <= -1. || f12s >= 1. {
        return Err(format!("line {}: F12 star {} has to be between -1 and 1, not at either end.", g.0, n(f12s)));
    }
    let g = b.need("layup", "Give the angles in degrees from the bottom ply up, separated by /.")?;
    let mut angles = vec![];
    for tok in g.1.split('/') {
        let a = bare("angle", g.0, tok)?;
        if a.abs() > 360. {
            return Err(format!("line {}: the angle {} is beyond 360 degrees.", g.0, n(a)));
        }
        angles.push(a);
    }
    if angles.len() > MOST_PLIES {
        return Err(format!("line {}: more than {MOST_PLIES} plies.", g.0));
    }
    let mut load = |key: &str, kind: Kind| -> Result<f64, String> {
        let g = b.need(key, "Give all six loads; write 0 for one that is not there.")?;
        qty(key, &g, kind)
    };
    let load_n = [load("nx", Kind::LINE_LOAD)?, load("ny", Kind::LINE_LOAD)?, load("nxy", Kind::LINE_LOAD)?];
    let load_m = [load("mx", Kind::FORCE)?, load("my", Kind::FORCE)?, load("mxy", Kind::FORCE)?];
    if load_n.iter().chain(load_m.iter()).all(|v| *v == 0.) {
        return Err("all six loads are 0: there is nothing to check.".into());
    }
    let mut rules: Vec<Rule> = vec![];
    for (line, v) in b.many("rule") {
        let v = v.to_lowercase();
        let r = if v == "symmetric" {
            Rule::Symmetric
        } else if v == "balanced" {
            Rule::Balanced
        } else if v == "ten percent" {
            Rule::TenPercent
        } else if let Some(k) = v.strip_prefix("stack ") {
            match k.trim().parse::<usize>() {
                Ok(k) if k >= 1 => Rule::Stack(k),
                _ => return Err(format!("line {line}: \"{v}\": the number of plies that may be stacked has to be a whole number from 1.")),
            }
        } else {
            return Err(format!("line {line}: the rule \"{v}\" is not known. Known: symmetric, balanced, ten percent, stack N."));
        };
        if rules.iter().any(|x| std::mem::discriminant(x) == std::mem::discriminant(&r)) {
            return Err(format!("line {line}: the rule \"{v}\" is there twice."));
        }
        rules.push(r);
    }
    let mut drops = vec![];
    for (line, v) in b.many("drop") {
        let f: Vec<&str> = v.split('|').map(str::trim).collect();
        if f.len() != 2 {
            return Err(format!("line {line}: a drop has two fields: plies dropped | length of the step."));
        }
        let k = f[0].parse::<usize>().ok().filter(|k| *k >= 1).ok_or_else(|| format!("line {line}: the plies dropped \"{}\" have to be a whole number from 1.", f[0]))?;
        if k >= angles.len() {
            return Err(format!("line {line}: {k} plies dropped from a laminate of {} plies leaves nothing.", angles.len()));
        }
        let len = pos("length of the step", &(line, f[1].to_string()), Kind::LENGTH)?;
        drops.push((line, k, len));
    }
    let taper_min = match b.once("taper ratio min")? {
        Some(g) => Some(pos("taper ratio min", &g, Kind::NUMBER)?),
        None => None,
    };
    b.finish(known)?;
    let m = Mat { e1, e2, g12, nu12, t, xt, xc, yt, yc, s, f12s };
    Ok(Laminate { title, m, angles, load_n, load_m, rules, drops, taper_min })
}

/// Cosine and sine of an angle in degrees; the multiples of 45 degrees come out exact, so that opposite plies cancel to 0.
fn cs(th: f64) -> (f64, f64) {
    let t = ((th % 360.) + 360.) % 360.;
    let h = 0.5f64.sqrt();
    for (a, c, s) in [(0., 1., 0.), (45., h, h), (90., 0., 1.), (135., -h, h), (180., -1., 0.), (225., -h, -h), (270., 0., -1.), (315., h, -h)] {
        if t == a {
            return (c, s);
        }
    }
    let r = th.to_radians();
    (r.cos(), r.sin())
}

fn reduced(m: &Mat) -> [f64; 4] {
    let nu21 = m.nu12 * m.e2 / m.e1;
    let d = 1. - m.nu12 * nu21;
    [m.e1 / d, m.e2 / d, m.nu12 * m.e2 / d, m.g12]
}

fn qbar(q: [f64; 4], th: f64) -> [[f64; 3]; 3] {
    let [q11, q22, q12, q66] = q;
    let (c, s) = cs(th);
    let (c2, s2) = (c * c, s * s);
    let c4 = c2 * c2;
    let s4 = s2 * s2;
    let k = q12 + 2. * q66;
    let q16 = (q11 - q12 - 2. * q66) * c2 * c * s - (q22 - q12 - 2. * q66) * c * s2 * s;
    let q26 = (q11 - q12 - 2. * q66) * c * s2 * s - (q22 - q12 - 2. * q66) * c2 * c * s;
    let b11 = q11 * c4 + 2. * k * c2 * s2 + q22 * s4;
    let b12 = (q11 + q22 - 4. * q66) * c2 * s2 + q12 * (c4 + s4);
    let b22 = q11 * s4 + 2. * k * c2 * s2 + q22 * c4;
    let b66 = (q11 + q22 - 2. * q12 - 2. * q66) * c2 * s2 + q66 * (c4 + s4);
    [[b11, b12, q16], [b12, b22, q26], [q16, q26, b66]]
}

/// Gauss elimination with the largest pivot of the column. A pivot that is nothing against the matrix means that it has no solution.
fn solve(a: &[Vec<f64>], rhs: &[f64]) -> Result<Vec<f64>, String> {
    let k = a.len();
    let mut m: Vec<Vec<f64>> = a.iter().zip(rhs).map(|(r, b)| { let mut r = r.clone(); r.push(*b); r }).collect();
    let scale = a.iter().flatten().fold(0f64, |s, v| s.max(v.abs()));
    for c in 0..k {
        let mut p = c;
        for r in c + 1..k {
            if m[r][c].abs() > m[p][c].abs() {
                p = r;
            }
        }
        if !(m[p][c].abs() > 1e-12 * scale) {
            return Err("the stiffness matrix of the laminate cannot be solved: it has no stiffness in one direction.".into());
        }
        m.swap(c, p);
        for r in 0..k {
            if r != c {
                let f = m[r][c] / m[c][c];
                for j in c..=k {
                    let v = m[c][j];
                    m[r][j] -= f * v;
                }
            }
        }
    }
    Ok((0..k).map(|i| m[i][k] / m[i][i]).collect())
}

#[derive(Debug, Clone)]
pub struct Face {
    pub eps_xy: [f64; 3],
    pub eps12: [f64; 3],
    pub sig12: [f64; 3],
    pub lam_ms: f64,
    pub mode: &'static str,
    pub lam_tw: f64,
}

#[derive(Debug, Clone)]
pub struct PlyOut {
    pub angle: f64,
    pub z0: f64,
    pub z1: f64,
    pub bottom: Face,
    pub top: Face,
}

#[derive(Debug, Clone)]
pub struct RuleOut {
    pub name: &'static str,
    pub asked: bool,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct DropOut {
    pub line: usize,
    pub plies: usize,
    pub length: f64,
    pub ratio: f64,
    /// None: no smallest ratio was typed, so it is not checked.
    pub ok: Option<bool>,
}

pub struct Answer {
    pub a: [[f64; 3]; 3],
    pub b: [[f64; 3]; 3],
    pub d: [[f64; 3]; 3],
    pub eps0: [f64; 3],
    pub kappa: [f64; 3],
    pub ex: f64,
    pub ey: f64,
    pub gxy: f64,
    pub nuxy: f64,
    pub nuyx: f64,
    pub exf: f64,
    pub eyf: f64,
    pub b_ratio: f64,
    pub h: f64,
    pub plies: Vec<PlyOut>,
    /// Load factor, ply (from 1), face, mode.
    pub crit_ms: (f64, usize, &'static str, &'static str),
    pub crit_tw: (f64, usize, &'static str),
    pub rules: Vec<RuleOut>,
    pub drops: Vec<DropOut>,
}

fn face(m: &Mat, q: [f64; 4], th: f64, e: [f64; 3]) -> Face {
    let (c, s) = cs(th);
    let e1 = c * c * e[0] + s * s * e[1] + c * s * e[2];
    let e2 = s * s * e[0] + c * c * e[1] - c * s * e[2];
    let g = -2. * c * s * e[0] + 2. * c * s * e[1] + (c * c - s * s) * e[2];
    let [q11, q22, q12, q66] = q;
    let (s1, s2, t12) = (q11 * e1 + q12 * e2, q12 * e1 + q22 * e2, q66 * g);
    let cands = [
        (if s1 > 0. { m.xt / s1 } else if s1 < 0. { m.xc / -s1 } else { f64::INFINITY }, if s1 >= 0. { "fibre tension, s1 against Xt" } else { "fibre compression, s1 against Xc" }),
        (if s2 > 0. { m.yt / s2 } else if s2 < 0. { m.yc / -s2 } else { f64::INFINITY }, if s2 >= 0. { "across the fibre in tension, s2 against Yt" } else { "across the fibre in compression, s2 against Yc" }),
        (if t12 != 0. { m.s / t12.abs() } else { f64::INFINITY }, "shear, t12 against S"),
    ];
    let mut best = cands[0];
    for c in &cands[1..] {
        if c.0 < best.0 {
            best = *c;
        }
    }
    let (f1, f2) = (1. / m.xt - 1. / m.xc, 1. / m.yt - 1. / m.yc);
    let (f11, f22, f66) = (1. / (m.xt * m.xc), 1. / (m.yt * m.yc), 1. / (m.s * m.s));
    let f12 = m.f12s * (f11 * f22).sqrt();
    let a = f11 * s1 * s1 + f22 * s2 * s2 + f66 * t12 * t12 + 2. * f12 * s1 * s2;
    let bb = f1 * s1 + f2 * s2;
    let den = bb + (bb * bb + 4. * a).sqrt();
    let lam_tw = if den > 0. { 2. / den } else { f64::INFINITY };
    Face { eps_xy: e, eps12: [e1, e2, g], sig12: [s1, s2, t12], lam_ms: best.0, mode: best.1, lam_tw }
}

fn norm180(a: f64) -> f64 {
    ((a % 180.) + 180.) % 180.
}

fn same(a: f64, b: f64) -> bool {
    (norm180(a) - norm180(b)).abs() < 1e-9 || (norm180(a) - norm180(b)).abs() > 180. - 1e-9
}

pub fn work(l: &Laminate) -> Result<Answer, String> {
    let q = reduced(&l.m);
    let np = l.angles.len();
    let t = l.m.t;
    let h = np as f64 * t;
    let (mut a, mut b, mut d) = ([[0.; 3]; 3], [[0.; 3]; 3], [[0.; 3]; 3]);
    for (k, th) in l.angles.iter().enumerate() {
        let z0 = (2. * k as f64 - np as f64) * t / 2.;
        let z1 = z0 + t;
        let qb = qbar(q, *th);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += qb[i][j] * (z1 - z0);
                b[i][j] += qb[i][j] * (z1 * z1 - z0 * z0) / 2.;
                d[i][j] += qb[i][j] * (z1 * z1 * z1 - z0 * z0 * z0) / 3.;
            }
        }
    }
    // The curvature is solved as k·h and the moment as M/h, so that all the blocks of the matrix are of one size.
    let mut big = vec![vec![0.; 6]; 6];
    for i in 0..3 {
        for j in 0..3 {
            big[i][j] = a[i][j];
            big[i][j + 3] = b[i][j] / h;
            big[i + 3][j] = b[i][j] / h;
            big[i + 3][j + 3] = d[i][j] / (h * h);
        }
    }
    let rhs: Vec<f64> = (0..6).map(|i| if i < 3 { l.load_n[i] } else { l.load_m[i - 3] / h }).collect();
    let x = solve(&big, &rhs)?;
    let eps0 = [x[0], x[1], x[2]];
    let kappa = [x[3] / h, x[4] / h, x[5] / h];
    let am: Vec<Vec<f64>> = a.iter().map(|r| r.to_vec()).collect();
    let dm: Vec<Vec<f64>> = d.iter().map(|r| r.to_vec()).collect();
    let col = |m: &Vec<Vec<f64>>, i: usize| -> Result<Vec<f64>, String> { solve(m, &(0..3).map(|j| if j == i { 1. } else { 0. }).collect::<Vec<_>>()) };
    let (c0, c1, c2) = (col(&am, 0)?, col(&am, 1)?, col(&am, 2)?);
    let (ex, ey, gxy) = (1. / (h * c0[0]), 1. / (h * c1[1]), 1. / (h * c2[2]));
    let (nuxy, nuyx) = (-c1[0] / c0[0], -c0[1] / c1[1]);
    let (f0, f1) = (col(&dm, 0)?, col(&dm, 1)?);
    let (exf, eyf) = (12. / (h * h * h * f0[0]), 12. / (h * h * h * f1[1]));
    let amax = a.iter().flatten().fold(0f64, |s, v| s.max(v.abs()));
    let bmax = b.iter().flatten().fold(0f64, |s, v| s.max(v.abs()));
    let b_ratio = bmax / (amax * h / 2.);
    let mut plies = vec![];
    let mut crit_ms = (f64::INFINITY, 0usize, "", "");
    let mut crit_tw = (f64::INFINITY, 0usize, "");
    for (k, th) in l.angles.iter().enumerate() {
        let z0 = (2. * k as f64 - np as f64) * t / 2.;
        let z1 = z0 + t;
        let at = |z: f64| [eps0[0] + z * kappa[0], eps0[1] + z * kappa[1], eps0[2] + z * kappa[2]];
        let (bo, to) = (face(&l.m, q, *th, at(z0)), face(&l.m, q, *th, at(z1)));
        for (f, name) in [(&bo, "bottom"), (&to, "top")] {
            if f.lam_ms < crit_ms.0 {
                crit_ms = (f.lam_ms, k + 1, name, f.mode);
            }
            if f.lam_tw < crit_tw.0 {
                crit_tw = (f.lam_tw, k + 1, name);
            }
        }
        plies.push(PlyOut { angle: *th, z0, z1, bottom: bo, top: to });
    }
    if !crit_ms.0.is_finite() || !crit_tw.0.is_finite() {
        return Err("no ply carries any stress for these loads, so there is no margin.".into());
    }
    let all = [ex, ey, gxy, nuxy, nuyx, exf, eyf, crit_ms.0, crit_tw.0];
    if !all.iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    // The layup rules, all worked out; only the ones that were asked for count in the verdict.
    let asked = |f: &dyn Fn(&Rule) -> bool| l.rules.iter().any(f);
    let angs = &l.angles;
    let sym = (0..np).all(|i| same(angs[i], angs[np - 1 - i]));
    let mut unpaired: Vec<String> = vec![];
    for (i, a0) in angs.iter().enumerate() {
        let na = norm180(*a0);
        if na < 1e-9 || (na - 90.).abs() < 1e-9 || angs[..i].iter().any(|x| same(*x, *a0) || same(*x, -*a0)) {
            continue;
        }
        let plus = angs.iter().filter(|x| same(**x, *a0)).count();
        let minus = angs.iter().filter(|x| same(**x, -*a0)).count();
        if plus != minus {
            unpaired.push(format!("{plus} at {} and {minus} at {}", n(*a0), n(-*a0)));
        }
    }
    let count = |a: f64| angs.iter().filter(|x| same(**x, a)).count();
    let fam = [("0", count(0.)), ("+45", count(45.)), ("-45", count(-45.)), ("90", count(90.))];
    let ten_ok = fam.iter().all(|f| f.1 * 10 >= np);
    let (mut run, mut longest) = (1usize, 1usize);
    for i in 1..np {
        if same(angs[i], angs[i - 1]) {
            run += 1;
        } else {
            run = 1;
        }
        longest = longest.max(run);
    }
    let stack_max = l.rules.iter().find_map(|r| if let Rule::Stack(k) = r { Some(*k) } else { None });
    let rules = vec![
        RuleOut { name: "symmetric", asked: asked(&|r| *r == Rule::Symmetric), ok: sym, detail: if sym { "the plies mirror about the mid plane".into() } else { "the plies do not mirror about the mid plane, so B is not 0".into() } },
        RuleOut { name: "balanced", asked: asked(&|r| *r == Rule::Balanced), ok: unpaired.is_empty(), detail: if unpaired.is_empty() { "every angle other than 0 and 90 has as many plies at its opposite".into() } else { format!("not paired: {}", unpaired.join("; ")) } },
        RuleOut {
            name: "ten percent",
            asked: asked(&|r| *r == Rule::TenPercent),
            ok: ten_ok,
            detail: format!("plies at {} of {np} (each family needs at least 10 percent: 10 x plies >= {np})", fam.iter().map(|f| format!("{} deg: {}", f.0, f.1)).collect::<Vec<_>>().join(", ")),
        },
        RuleOut { name: "stack", asked: stack_max.is_some(), ok: stack_max.map_or(true, |k| longest <= k), detail: format!("most equal plies together: {longest}{}", stack_max.map_or(", no limit typed".to_string(), |k| format!(", limit {k}"))) },
    ];
    let drops = l
        .drops
        .iter()
        .map(|(line, k, len)| {
            let ratio = len / (*k as f64 * t);
            DropOut { line: *line, plies: *k, length: *len, ratio, ok: l.taper_min.map(|m| ratio >= m * (1. - TOL)) }
        })
        .collect();
    Ok(Answer { a, b, d, eps0, kappa, ex, ey, gxy, nuxy, nuyx, exf, eyf, b_ratio, h, plies, crit_ms, crit_tw, rules, drops })
}

fn mats(m: &[[f64; 3]; 3], unit: f64) -> String {
    m.iter().map(|r| format!("  [{}]\n", r.iter().map(|v| n(v / unit)).collect::<Vec<_>>().join(", "))).collect()
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics laminate FILE.laminate [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let l = match parse(&text) { Ok(l) => l, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&l) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let (ms_m, tw_m) = (a.crit_ms.0 - 1., a.crit_tw.0 - 1.);
    let rule_fail = a.rules.iter().any(|r| r.asked && !r.ok);
    let drop_fail = a.drops.iter().any(|d| d.ok == Some(false));
    let drop_open = a.drops.iter().any(|d| d.ok.is_none());
    let fail = ms_m < -TOL || tw_m < -TOL || rule_fail || drop_fail;
    let code = if fail { 3 } else if drop_open { 5 } else { 0 };
    let say = |ok: bool| if ok { "pass" } else { "fail" };
    let mut notes = vec![
        "Classical laminate theory: thin plate, straight and linear elastic, all plies of one material and perfectly bonded.".to_string(),
        format!("Tsai-Wu: F12 = F12star x sqrt(F11 x F22) with F12star = {} (typed).", n(l.m.f12s)),
        "The typed load was taken as the load to be carried (no factor of safety was added). Heat and moisture strains, interlaminar stresses, edges and buckling are not in this sum.".to_string(),
    ];
    if a.b_ratio > 1e-9 {
        notes.push("The laminate is not symmetric (B is not 0): in-plane loads bend it and moments stretch it, and that is in the stresses. The effective in-plane constants below are from A alone and hold for a symmetric laminate only.".into());
    }
    if drop_open {
        notes.push("A ply drop was typed without \"taper ratio min\": the drop is not checked. Only the taper ratio is checked here (not the covering plies, the stagger or the number of dropped plies).".into());
    }
    if js {
        let face_j = |f: &Face| json!({"strain_xy": f.eps_xy, "strain_ply": f.eps12, "stress_ply_pa": f.sig12, "load_factor_max_stress": f.lam_ms, "mode": f.mode, "load_factor_tsai_wu": f.lam_tw});
        let plies: Vec<_> = a.plies.iter().enumerate().map(|(k, p)| json!({"ply": k + 1, "angle_deg": p.angle, "z_bottom_m": p.z0, "z_top_m": p.z1, "bottom": face_j(&p.bottom), "top": face_j(&p.top)})).collect();
        let rules: Vec<_> = a.rules.iter().map(|r| json!({"rule": r.name, "asked": r.asked, "result": if !r.asked { "not asked" } else { say(r.ok) }, "holds": r.ok, "detail": r.detail})).collect();
        let drops: Vec<_> = a.drops.iter().map(|d| json!({"line": d.line, "plies_dropped": d.plies, "step_length_m": d.length, "taper_ratio": d.ratio, "result": match d.ok { Some(true) => "pass", Some(false) => "fail", None => "not checked" }})).collect();
        let v = json!({
            "result": if code == 0 { "pass" } else if code == 3 { "fail" } else { "not checked" }, "exit": code, "title": l.title, "plies": plies.len(), "thickness_m": a.h,
            "A_n_per_m": a.a, "B_n": a.b, "D_nm": a.d, "mid_plane_strain": a.eps0, "curvature_per_m": a.kappa,
            "effective": {"ex_pa": a.ex, "ey_pa": a.ey, "gxy_pa": a.gxy, "nuxy": a.nuxy, "nuyx": a.nuyx, "flexural_ex_pa": a.exf, "flexural_ey_pa": a.eyf},
            "first_ply_failure": {
                "max_stress": {"load_factor": a.crit_ms.0, "margin": ms_m, "result": say(ms_m >= -TOL), "ply": a.crit_ms.1, "angle_deg": a.plies[a.crit_ms.1 - 1].angle, "face": a.crit_ms.2, "mode": a.crit_ms.3},
                "tsai_wu": {"load_factor": a.crit_tw.0, "margin": tw_m, "result": say(tw_m >= -TOL), "ply": a.crit_tw.1, "angle_deg": a.plies[a.crit_tw.1 - 1].angle, "face": a.crit_tw.2, "f12_star": l.m.f12s},
            },
            "plies_detail": plies, "layup_rules": rules, "ply_drops": drops, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mpa = |v: f64| n(v / 1e6);
    let mut t = format!("Laminate{}: {} plies of {} mm, {} mm thick, layup (bottom up) [{}]\n", if l.title.is_empty() { String::new() } else { format!(" {}", l.title) }, a.plies.len(), n(l.m.t * 1e3), n(a.h * 1e3), l.angles.iter().map(|x| n(*x)).collect::<Vec<_>>().join("/"));
    t += &format!("A in N/mm:\n{}B in N:\n{}D in N·mm:\n{}", mats(&a.a, 1e3), mats(&a.b, 1.), mats(&a.d, 1e-3));
    t += &format!("Effective in-plane constants (from A): Ex = {} GPa, Ey = {} GPa, Gxy = {} GPa, nuxy = {}, nuyx = {}\n", n(a.ex / 1e9), n(a.ey / 1e9), n(a.gxy / 1e9), n(a.nuxy), n(a.nuyx));
    t += &format!("Effective bending (from D): Ex = {} GPa, Ey = {} GPa\n", n(a.exf / 1e9), n(a.eyf / 1e9));
    t += "Ply stresses in the ply axes (s1 along the fibre, s2 across, t12 shear), in MPa:\n";
    for (k, p) in a.plies.iter().enumerate() {
        for (name, f) in [("bottom", &p.bottom), ("top", &p.top)] {
            t += &format!("  ply {} ({} deg) {name}: s1 {}, s2 {}, t12 {}; strain e1 {}, e2 {}, g12 {}; load factor {} (max stress), {} (Tsai-Wu)\n", k + 1, n(p.angle), mpa(f.sig12[0]), mpa(f.sig12[1]), mpa(f.sig12[2]), n(f.eps12[0]), n(f.eps12[1]), n(f.eps12[2]), n(f.lam_ms), n(f.lam_tw));
        }
    }
    let at = |ply: usize| format!("ply {ply} ({} deg)", n(a.plies[ply - 1].angle));
    t += &format!("First ply failure, maximum stress: {}, load factor {}, margin {}, critical {} {}, {}\n", if ms_m >= -TOL { "PASS" } else { "FAIL" }, n(a.crit_ms.0), margin(ms_m), at(a.crit_ms.1), a.crit_ms.2, a.crit_ms.3);
    t += &format!("First ply failure, Tsai-Wu: {}, load factor {}, margin {}, critical {} {}\n", if tw_m >= -TOL { "PASS" } else { "FAIL" }, n(a.crit_tw.0), margin(tw_m), at(a.crit_tw.1), a.crit_tw.2);
    t += "(margin = load factor - 1; the load factor is what all the loads are multiplied by to reach the limit)\n";
    for r in &a.rules {
        t += &format!("Layup rule {}: {}, {}\n", r.name, if !r.asked { "not asked" } else if r.ok { "PASS" } else { "FAIL" }, r.detail);
    }
    for d in &a.drops {
        t += &format!("Ply drop (line {}): {} ply{} in a step of {} mm, taper ratio {}: {}\n", d.line, d.plies, if d.plies == 1 { "" } else { "ies" }, n(d.length * 1e3), n(d.ratio), match d.ok { Some(true) => "PASS", Some(false) => "FAIL", None => "Not checked, no taper ratio min was typed" });
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
