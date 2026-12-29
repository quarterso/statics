//! Row 57: a free body in space (or in the x-y plane): the reactions of its supports from force and moment equilibrium,
//! and the stress at a point turned: principal stresses, the largest shear, and the stress on a plane you name.
//!
//! Equilibrium only: a body that equilibrium alone cannot solve (more unknown reactions than equations) is Not checked,
//! and one whose supports cannot carry the loads FAILS. Moments are taken about the origin of the positions.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{self, segs, three, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics body 1";
pub const END: &str = "end of the body";

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: [f64; 3], line: usize) -> Result<[f64; 3], String> {
    let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n == 0. || !n.is_finite() {
        return Err(format!("line {line}: a direction of 0 0 0 points nowhere."));
    }
    Ok(v.map(|x| x / n))
}

/// "at 1 0 0 m": a position in metres.
fn position(line: usize, s: &str) -> Result<[f64; 3], String> {
    let rest = s.strip_prefix("at ").ok_or_else(|| format!("line {line}: \"{s}\" has to be a position, as in at 1 0 0 m."))?;
    let (nums, u) = rest.trim().rsplit_once(' ').ok_or_else(|| format!("line {line}: the position \"{s}\" has no unit."))?;
    let f = quarter_units::units(u).filter(|x| x.1 == Kind::LENGTH).ok_or_else(|| format!("line {line}: the position \"{s}\" needs a length unit at its end."))?.0;
    Ok(three("position", line, nums)?.map(|x| x * f))
}

fn after<'a>(line: usize, s: &'a str, word: &str) -> Result<&'a str, String> {
    s.strip_prefix(word).map(str::trim).ok_or_else(|| format!("line {line}: \"{s}\" has to begin with \"{word}\"."))
}

struct Unknown {
    support: usize,
    what: String,
    force: [f64; 3],
    moment: [f64; 3],
    couple: bool,
}

struct Support {
    name: String,
    force_limit: Option<f64>,
    moment_limit: Option<f64>,
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "free body")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Free body {title}"));
    let plane = match b.once("plane")? {
        Some((_, v)) if v == "xy" => true,
        Some((l, v)) => return Err(format!("line {l}: the plane \"{v}\" is not known. Write plane = xy, or leave it out for space.")),
        None => false,
    };
    // Loads: the sum of the forces, and of their moments about the origin.
    let (mut f, mut m) = ([0.; 3], [0.; 3]);
    let mut reach: f64 = 0.;
    let forces = b.many("force");
    for (l, v) in &forces {
        let s = segs(v);
        let [name, size, at, along] = s[..] else { return Err(format!("line {l}: a force is name; size; at x y z m; along x y z.")) };
        let size = job::q(name, *l, size, Kind::FORCE)?;
        let p = position(*l, at)?;
        let d = unit(three("direction", *l, after(*l, along, "along")?)?, *l)?;
        let load = d.map(|x| x * size);
        let c = cross(p, load);
        for i in 0..3 {
            f[i] += load[i];
            m[i] += c[i];
            reach = reach.max(p[i].abs());
        }
    }
    let moments = b.many("moment");
    for (l, v) in &moments {
        let s = segs(v);
        let [name, size, about] = s[..] else { return Err(format!("line {l}: a moment is name; size; about x y z.")) };
        let size = job::q(name, *l, size, Kind::MOMENT)?;
        let d = unit(three("axis", *l, after(*l, about, "about")?)?, *l)?;
        (0..3).for_each(|i| m[i] += d[i] * size);
    }
    let mut supports = vec![];
    let mut un: Vec<Unknown> = vec![];
    for (l, v) in b.many("support") {
        let s = segs(&v);
        if s.len() < 3 {
            return Err(format!("line {l}: a support is name; at x y z m; holds x y z mx my mz (or holds along x y z)."));
        }
        let p = position(l, s[1])?;
        p.iter().for_each(|x| reach = reach.max(x.abs()));
        let holds = after(l, s[2], "holds")?;
        let at = supports.len();
        let mut push = |what: &str, d: [f64; 3], couple: bool| {
            let (force, moment) = if couple { ([0.; 3], d) } else { (d, cross(p, d)) };
            un.push(Unknown { support: at, what: what.into(), force, moment, couple });
        };
        if let Some(d) = holds.strip_prefix("along ") {
            push("along its direction", unit(three("direction", l, d)?, l)?, false);
        } else {
            for w in holds.split_whitespace() {
                match w {
                    "x" => push("Fx", [1., 0., 0.], false),
                    "y" => push("Fy", [0., 1., 0.], false),
                    "z" => push("Fz", [0., 0., 1.], false),
                    "mx" => push("Mx", [1., 0., 0.], true),
                    "my" => push("My", [0., 1., 0.], true),
                    "mz" => push("Mz", [0., 0., 1.], true),
                    _ => return Err(format!("line {l}: \"{w}\" cannot be held. Write x y z mx my mz.")),
                }
            }
        }
        let (mut fl, mut ml) = (None, None);
        for extra in &s[3..] {
            if let Some(v) = extra.strip_prefix("force limit ") {
                fl = Some(job::q("force limit", l, v, Kind::FORCE)?);
            } else if let Some(v) = extra.strip_prefix("moment limit ") {
                ml = Some(job::q("moment limit", l, v, Kind::MOMENT)?);
            } else {
                return Err(format!("line {l}: \"{extra}\" is not known. Write force limit or moment limit."));
            }
        }
        supports.push(Support { name: s[0].to_string(), force_limit: fl, moment_limit: ml });
    }
    let stress = b.once("stress")?;
    let normal = b.once("normal")?;
    let allow_n = job::opt_pos(&mut b, "allowable principal", Kind::PRESSURE)?;
    let allow_t = job::opt_pos(&mut b, "allowable shear", Kind::PRESSURE)?;
    b.finish("title, plane, force, moment, support, stress, normal, allowable principal, allowable shear")?;

    let loaded = !forces.is_empty() || !moments.is_empty() || !supports.is_empty();
    if loaded {
        if supports.is_empty() || (forces.is_empty() && moments.is_empty()) {
            return Err("a free body needs at least one load and one support.".into());
        }
        solve(&mut j, plane, f, m, reach.max(1.), &supports, &un)?;
    }
    if let Some((l, v)) = stress {
        let (nums, u) = v.rsplit_once(' ').ok_or_else(|| format!("line {l}: the stress is sx sy sz txy tyz tzx and a unit."))?;
        let fac = quarter_units::units(u).filter(|x| x.1 == Kind::PRESSURE).ok_or_else(|| format!("line {l}: the stress needs a stress unit, such as MPa."))?.0;
        let n: Vec<f64> = nums.split_whitespace().map(|x| field::bare("stress", l, x)).collect::<Result<_, _>>()?;
        let [sx, sy, sz, txy, tyz, tzx] = n[..] else { return Err(format!("line {l}: the stress is six numbers: sx sy sz txy tyz tzx.")) };
        let t = [[sx, txy, tzx], [txy, sy, tyz], [tzx, tyz, sz]].map(|r| r.map(|x| x * fac / 1e6));
        let mut p = quarter_solid::vec::axes(t).map(|a| a.0);
        p.sort_by(|a, b| b.total_cmp(a));
        j.value("principal stress 1", p[0], "MPa");
        j.value("principal stress 2", p[1], "MPa");
        j.value("principal stress 3", p[2], "MPa");
        j.value("largest shear stress", (p[0] - p[2]) / 2., "MPa");
        j.at_most("largest principal stress by size", p[0].abs().max(p[2].abs()), allow_n.map(|x| x / 1e6), "MPa");
        j.at_most("largest shear stress", (p[0] - p[2]) / 2., allow_t.map(|x| x / 1e6), "MPa");
        if let Some((l, v)) = normal {
            let d = unit(three("normal", l, &v)?, l)?;
            let tr = [0, 1, 2].map(|i| (0..3).map(|k| t[i][k] * d[k]).sum::<f64>());
            let sn = (0..3).map(|i| tr[i] * d[i]).sum::<f64>();
            j.value("normal stress on the plane", sn, "MPa");
            j.value("shear stress on the plane", (tr.iter().map(|x| x * x).sum::<f64>() - sn * sn).max(0.).sqrt(), "MPa");
        }
    } else if normal.is_some() || allow_n.is_some() || allow_t.is_some() {
        return Err("a plane or an allowable stress is typed, and there is no line stress.".into());
    }
    if j.values.is_empty() && j.checks.is_empty() {
        return Err("there is nothing to work out: no force, support or stress.".into());
    }
    Ok(j)
}

fn solve(j: &mut Job, plane: bool, f: [f64; 3], m: [f64; 3], reach: f64, supports: &[Support], un: &[Unknown]) -> Result<(), String> {
    let rows: &[usize] = if plane { &[0, 1, 5] } else { &[0, 1, 2, 3, 4, 5] };
    let load = [f[0], f[1], f[2], m[0], m[1], m[2]];
    let size = (0..6).map(|i| (load[i] / if i < 3 { 1. } else { reach }).abs()).fold(0., f64::max).max(1e-30);
    if plane {
        if [2, 3, 4].iter().any(|i| (load[*i] / if *i < 3 { 1. } else { reach }).abs() > 1e-9 * size) {
            return Err("plane = xy is written, and a load leaves the x-y plane.".into());
        }
        if un.iter().any(|u| [u.force[2], u.moment[0] / reach, u.moment[1] / reach].iter().any(|x| x.abs() > 1e-9)) {
            return Err("plane = xy is written: a support may hold only x, y and mz (at z = 0).".into());
        }
    }
    let n = un.len();
    let ne = rows.len();
    // The equations, moments divided by a length so that all rows are of one size. The unknown couples are scaled the same.
    let mut a: Vec<Vec<f64>> = rows
        .iter()
        .map(|&i| {
            let s = if i < 3 { 1. } else { reach };
            let mut r: Vec<f64> = un.iter().map(|u| (if i < 3 { u.force[i] } else { u.moment[i - 3] }) * if u.couple { reach } else { 1. } / s).collect();
            r.push(-load[i] / s);
            r
        })
        .collect();
    let mut order: Vec<usize> = (0..n).collect();
    let mut rank = 0;
    while rank < ne.min(n) {
        let mut best = (rank, rank, 0.);
        for r in rank..ne {
            for c in rank..n {
                if a[r][c].abs() > best.2 {
                    best = (r, c, a[r][c].abs());
                }
            }
        }
        if best.2 < 1e-9 {
            break;
        }
        a.swap(rank, best.0);
        a.iter_mut().for_each(|r| r.swap(rank, best.1));
        order.swap(rank, best.1);
        for r in 0..ne {
            if r != rank {
                let k = a[r][rank] / a[rank][rank];
                for c in rank..=n {
                    a[r][c] -= k * a[rank][c];
                }
            }
        }
        rank += 1;
    }
    j.value("equations", ne as f64, "");
    j.value("unknown reactions", n as f64, "");
    if (rank..ne).any(|r| a[r][n].abs() > 1e-7 * size) {
        j.checks.push(Check::with_margin("equilibrium", -1., 1., "", "the supports cannot carry these loads: the body moves. No reaction is told."));
        return Ok(());
    }
    if rank < n {
        j.checks.push(Check::not_checked("equilibrium", format!("statically indeterminate: {n} unknown reactions and {rank} independent equations. It needs the stiffness of the body; no reaction is told.")));
        return Ok(());
    }
    let mut x = vec![0.; n];
    for r in 0..n {
        x[order[r]] = a[r][n] / a[r][r];
    }
    let mut total = vec![([0.; 3], [0.; 3]); supports.len()];
    for (u, v) in un.iter().zip(&x) {
        let v = v * if u.couple { reach } else { 1. };
        let v = if v.abs() < 1e-9 * size { 0. } else { v };
        j.value(format!("{} {}", supports[u.support].name, u.what), v, if u.couple { "N·m" } else { "N" });
        for i in 0..3 {
            if u.couple {
                total[u.support].1[i] += v * u.moment[i];
            } else {
                total[u.support].0[i] += v * u.force[i];
            }
        }
    }
    if rank < ne {
        j.checks.push(Check::not_checked("held in every direction", format!("the supports leave {} movement(s) free; these loads do not push on them, others would move the body.", ne - rank)));
    } else {
        j.checks.push(Check::with_margin("equilibrium", 0., 1., "", "every equation of equilibrium holds with these reactions"));
    }
    for (s, (f, m)) in supports.iter().zip(&total) {
        let big = |v: &[f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        j.value(format!("{} resultant force", s.name), big(f), "N");
        if let Some(l) = s.force_limit {
            j.at_most(&format!("{} force", s.name), big(f), Some(l), "N");
        }
        if let Some(l) = s.moment_limit {
            j.at_most(&format!("{} moment", s.name), big(m), Some(l), "N·m");
        }
    }
    j.notes.push(format!("Signs are along the axes you typed. Moments are about the origin. Loads: force {} {} {} N.", number(f[0]), number(f[1]), number(f[2])));
    Ok(())
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("body", argv, run)
}
