//! Rows 201 and 202: an item of mass held by its attachments, under load factors: `launch-loads` and `crash-loads`.
//!
//! The item is rigid and every attachment is equally stiff in all directions. The force F = m n g acts at the centre of mass; with r from
//! the middle of the attachments each one takes F / N + theta x r, where theta solves sum(r^2 I - r r') theta = moment of F.
//! An attachment is in tension when the item pulls away from the structure. Its ratio is tension / allowable + shear / allowable.
//! Random vibration: Miles' equation, three sigma, added to the quasi-static factors on one axis at a time, with both signs.

use std::f64::consts::FRAC_PI_2;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{need_factor, need_ratio_pos, points};
use crate::job::{self, need_pos, three, Job};
use crate::random::{Spectrum, FLAT};
use crate::roundout::{get, get_pos, named, solve};
use crate::verdict::Check;

const G0: f64 = 9.80665;
type V = [f64; 3];

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn less(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub struct Point {
    pub name: String,
    pub at: V,
    /// Tension and shear, ultimate and then yield.
    pub ultimate: (f64, f64),
    pub yields: Option<(f64, f64)>,
}

pub struct Item {
    pub mass: f64,
    pub centre: V,
    pub points: Vec<Point>,
    /// From the item into the structure.
    pub side: V,
}

impl Item {
    /// Tension (0 when pressed on) and shear at each attachment for load factors in g.
    pub fn loads(&self, n: V) -> Result<Vec<(f64, f64)>, String> {
        let count = self.points.len() as f64;
        let f = n.map(|x| x * G0 * self.mass);
        let mut mid = [0.; 3];
        self.points.iter().for_each(|p| (0..3).for_each(|k| mid[k] += p.at[k] / count));
        let m = cross(less(self.centre, mid), f);
        let mut a = vec![vec![0.; 3]; 3];
        for p in &self.points {
            let r = less(p.at, mid);
            for (i, row) in a.iter_mut().enumerate() {
                for (k, v) in row.iter_mut().enumerate() {
                    *v += (if i == k { dot(r, r) } else { 0. }) - r[i] * r[k];
                }
            }
        }
        let t = solve(a, m.to_vec()).ok_or("the attachments lie in one line or at one place, so they do not hold the item against turning.")?;
        Ok(self.points.iter().map(|p| {
            let turn = cross([t[0], t[1], t[2]], less(p.at, mid));
            let one = [0, 1, 2].map(|k| f[k] / count + turn[k]);
            let into = dot(one, self.side);
            let flat = [0, 1, 2].map(|k| one[k] - into * self.side[k]);
            ((-into).max(0.), dot(flat, flat).sqrt())
        }).collect())
    }
}

/// The item, and its load cases by name, in g.
fn read(b: &mut Book, yields: bool) -> Result<(Item, Vec<(String, V)>), String> {
    let (mut mass, mut centre) = (0., [0.; 3]);
    for g in b.many("mass") {
        let (_, m) = named(&g, &["mass", "x", "y", "z"])?;
        let one = get_pos(&m, "mass", &g, Kind::MASS)?;
        mass += one;
        for (k, axis) in ["x", "y", "z"].iter().enumerate() {
            centre[k] += one * get(&m, axis, &g, Kind::LENGTH)?;
        }
    }
    if mass <= 0. {
        return Err("no mass is there. Write mass = NAME: mass 20 kg, x 0 mm, y 0 mm, z 300 mm.".into());
    }
    let mut points: Vec<Point> = vec![];
    let keys: &[&str] = if yields { &["x", "y", "z", "tension", "shear", "yield tension", "yield shear"] } else { &["x", "y", "z", "tension", "shear"] };
    for g in b.many("attachment") {
        let (name, m) = named(&g, keys)?;
        if points.iter().any(|p| p.name == name) {
            return Err(format!("line {}: the attachment \"{name}\" is there twice.", g.0));
        }
        let at = [get(&m, "x", &g, Kind::LENGTH)?, get(&m, "y", &g, Kind::LENGTH)?, get(&m, "z", &g, Kind::LENGTH)?];
        let ultimate = (get_pos(&m, "tension", &g, Kind::FORCE)?, get_pos(&m, "shear", &g, Kind::FORCE)?);
        let low = if yields { Some((get_pos(&m, "yield tension", &g, Kind::FORCE)?, get_pos(&m, "yield shear", &g, Kind::FORCE)?)) } else { None };
        points.push(Point { name, at, ultimate, yields: low });
    }
    if points.len() < 3 {
        return Err("three attachments or more are needed to hold an item.".into());
    }
    let g = b.need("structure side", "The way from the item into the structure: +x, -x, +y, -y, +z or -z.")?;
    let side = match g.1.as_str() {
        "+x" => [1., 0., 0.],
        "-x" => [-1., 0., 0.],
        "+y" => [0., 1., 0.],
        "-y" => [0., -1., 0.],
        "+z" => [0., 0., 1.],
        "-z" => [0., 0., -1.],
        o => return Err(format!("line {}: the structure side is +x, -x, +y, -y, +z or -z, not \"{o}\".", g.0)),
    };
    let mut cases: Vec<(String, V)> = vec![];
    for g in b.many("load case") {
        let Some((name, v)) = g.1.split_once(':') else { return Err(format!("line {}: a load case is NAME: x y z, three load factors in g.", g.0)) };
        let (name, v) = (name.trim().to_string(), three("load case", g.0, v)?);
        if name.is_empty() || cases.iter().any(|c| c.0 == name) {
            return Err(format!("line {}: every load case needs a name of its own.", g.0));
        }
        if v == [0.; 3] {
            return Err(format!("line {}: the load case has no load.", g.0));
        }
        cases.push((name, v));
    }
    if cases.is_empty() {
        return Err("no load case is there. Write load case = NAME: x y z, three load factors in g.".into());
    }
    let source = b.need("load source", "Name the rule or the document that the load factors are from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the load source is empty or names nothing.", source.0));
    }
    Ok((Item { mass, centre: centre.map(|c| c / mass), points, side }, cases))
}

/// The worst attachment over these load factors: ratio, name, tension, shear, all with the factor in.
fn worst(item: &Item, all: &[V], factor: f64, low: bool) -> Result<(f64, String, f64, f64), String> {
    let mut out = (-1., String::new(), 0., 0.);
    for n in all {
        for (p, (t, s)) in item.points.iter().zip(item.loads(*n)?) {
            let can = if low { p.yields.unwrap_or(p.ultimate) } else { p.ultimate };
            let r = factor * (t / can.0 + s / can.1);
            if r > out.0 {
                out = (r, p.name.clone(), factor * t, factor * s);
            }
        }
    }
    Ok(out)
}

fn judge(j: &mut Job, name: String, w: (f64, String, f64, f64)) {
    let detail = format!("attachment {}: tension {} N, shear {} N, together {} of what it holds", w.1, number(w.2), number(w.3), number(w.0));
    j.checks.push(Check::at_most(name, w.0, 1., "of the strength", detail));
}

fn told(j: &mut Job, item: &Item) {
    j.value("mass", item.mass, "kg");
    for (k, axis) in ["x", "y", "z"].iter().enumerate() {
        j.value(format!("centre of mass, {axis}"), item.centre[k] * 1e3, "mm");
    }
    j.notes.push("The item is taken as rigid and its attachments as equally stiff. Tension and shear are added in a straight line, which is on the safe side. Not in this calculation: the strength of the item itself, of the structure under it, and what an attachment takes when it is pressed on.".into());
}

pub fn crash(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, "statics crash loads 1", "end of the crash loads", "crash loads")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (item, cases) = read(&mut b, false)?;
    let fit = need_factor(&mut b, "fitting factor")?;
    b.finish("title, mass, attachment, structure side, load case, load source, fitting factor")?;
    let mut j = Job::new(format!("Emergency landing loads {title}"));
    told(&mut j, &item);
    for (name, n) in &cases {
        judge(&mut j, name.clone(), worst(&item, &[*n], fit, false)?);
    }
    // A case counts for the way of its greatest factor: a small part to one side in the forward case is no side case.
    let goes = |n: &V, k: usize| {
        let along = if k % 2 == 0 { n[k / 2] } else { -n[k / 2] };
        along > 0. && n.iter().all(|x| x.abs() <= along)
    };
    let missing: Vec<&str> = ["+x", "-x", "+y", "-y", "+z", "-z"].into_iter().enumerate().filter(|(k, _)| !cases.iter().any(|c| goes(&c.1, *k))).map(|(_, w)| w).collect();
    j.checks.push(if missing.is_empty() {
        crate::shop::pass("all six directions", "there is a load case mainly each way along x, y and z")
    } else {
        Check::not_checked("all six directions", format!("no load case goes mainly {}. An emergency landing has loads forward, aft, up, down and to both sides.", missing.join(", ")))
    });
    j.notes.push("The load factors are ultimate, as typed, and are not compared with the rule here. A seat is worked with its occupant as a mass of its own.".into());
    Ok(j)
}

/// Three sigma of Miles' equation in g, and why it cannot be relied on, if so.
fn random(b: &mut Book, axis: &str) -> Result<(f64, Option<String>), String> {
    let g = b.need(&format!("asd {axis}"), "The spectrum on this axis as Hz g2/Hz, Hz g2/Hz, or none.")?;
    if g.1.eq_ignore_ascii_case("none") {
        return Ok((0., None));
    }
    let s = Spectrum { points: points("the asd", g.0, &g.1)? };
    let f = need_pos(b, &format!("frequency {axis}"), Kind::RATE)?;
    let q = need_ratio_pos(b, &format!("q {axis}"), "The amplification at resonance: it is never assumed.")?;
    let wide = 1. + 1. / (2. * q);
    let (lo, hi) = (f / wide, f * wide);
    if !s.covers(lo) || !s.covers(hi) {
        return Ok((0., Some(format!("the spectrum on {axis} does not cover {} to {} Hz, the band of the natural frequency", number(lo), number(hi)))));
    }
    let band: Vec<f64> = [s.at(lo), s.at(f), s.at(hi)].into_iter().chain(s.points.iter().filter(|p| p.0 > lo && p.0 < hi).map(|p| p.1)).collect();
    let (least, most) = band.iter().fold((f64::INFINITY, 0.0f64), |m, x| (m.0.min(*x), m.1.max(*x)));
    let why = (most / least > FLAT * (1. + 1e-12)).then(|| format!("the spectrum on {axis} is not flat round the natural frequency, which Miles' equation needs"));
    // The highest density of the band.
    Ok((3. * (FRAC_PI_2 * f * q * most).sqrt(), why))
}

pub fn launch(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, "statics launch loads 1", "end of the launch loads", "launch loads")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (item, cases) = read(&mut b, true)?;
    let fit = need_factor(&mut b, "fitting factor")?;
    let (fu, fy) = (need_factor(&mut b, "ultimate factor")?, need_factor(&mut b, "yield factor")?);
    let mut j = Job::new(format!("Launch loads {title}"));
    told(&mut j, &item);
    let (mut shake, mut open) = ([0.; 3], vec![]);
    for (k, axis) in ["x", "y", "z"].iter().enumerate() {
        let (g, why) = random(&mut b, axis)?;
        shake[k] = g;
        if why.is_none() {
            j.value(format!("random vibration on {axis}, three sigma"), g, "g");
        }
        open.extend(why);
    }
    b.finish("title, mass, attachment, structure side, load case, load source, fitting factor, ultimate factor, yield factor, and for each of x, y and z: asd x, frequency x, q x")?;
    for (name, n) in &cases {
        let mut all = vec![*n];
        for k in 0..3 {
            for sign in [1., -1.] {
                let mut one = *n;
                one[k] += sign * shake[k];
                all.push(one);
            }
        }
        for (word, factor, low) in [("ultimate", fu, false), ("yield", fy, true)] {
            let label = format!("{name}, {word}");
            judge(&mut j, label.clone(), worst(&item, &all, factor * fit, low)?);
            if !open.is_empty() {
                crate::hold::no_pass(&mut j, &label, &format!("Not all of the vibration is in it: {}.", open.join("; ")));
            }
        }
    }
    j.notes.push("The load factors are limit loads, as typed. The vibration is that of one mass on one spring at the frequency that you type, for each axis, and is added on one axis at a time. Shock, sound and the coupled loads of the launcher are not in this calculation.".into());
    Ok(j)
}

pub fn crash_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("crash-loads", argv, crash)
}

pub fn launch_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("launch-loads", argv, launch)
}
