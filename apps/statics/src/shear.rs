//! Rows 157, 158 and 159: shear flow, shear centre, torsion and bending stress of a thin-walled section with straight walls:
//! `statics shear FILE.shear [--json]`.
//!
//! ```text
//! Statics shear 1
//! title = invented channel
//! direct stress = walls and booms   or: booms only | idealised (the walls are lumped into the booms at their ends)
//! node = A: 100 mm, 200 mm          x to the right, y up
//! node = B: 0 mm, 200 mm
//! wall = A B: 2 mm                  the two nodes, then the thickness
//! boom = A: 300 mm2                 optional area at a node
//! cell = B C D E                    a closed cell: its nodes in order (one line for each cell; none for an open section)
//! shear x = 0 N                     the shear forces on the section, and the point they act through
//! shear y = 10 kN
//! at = 0 mm, 100 mm
//! torque = 0 N·m                    more torque, anticlockwise positive. All three lines are needed: 0 is typed, never assumed.
//! moment mx = 0 N·m                 bending moments as in statics bending: Mx = integral of stress times y, My = minus that of stress times x
//! moment my = 0 N·m                 (a positive My pulls where x is negative); both are needed with an allowable direct stress and with idealised booms
//! shear modulus = 27 GPa            optional: then the twist for each length is given
//! allowable shear stress = 150 MPa  optional, each needs the safety factor
//! allowable direct stress = 300 MPa
//! safety factor = 1.5
//! end of the shear
//! ```
//! Method (thin-walled beam theory as in Megson, from memory and not checked against the book here): q = q0 - the integral of
//! (cx x + cy y) t ds with cx = (Sx Ixx - Sy Ixy)/D, cy = (Sy Iyy - Sx Ixy)/D, D = Ixx Iyy - Ixy², about the centroid; a boom takes
//! (cx B x + cy B y) from the flow. The sum of flows at every node is 0 and every closed cell twists by the same amount, which gives the
//! unknown flows of one cell or many. The shear centre is where the shear forces cause no twist. An open section carries the torque about
//! its shear centre by St Venant torsion (J = sum of L t³/3); a closed one by shear flow (the little that open branches add is left out).
//! Idealising: for each wall, the boom at one end gets t L/6 (2 + stress at the other end / stress at this end), under the typed moments.
//! Idealised booms hold for the bending they were lumped for. Shear forces that do not go with it (dMx/dz = Sy, dMy/dz = -Sx, so
//! Sx Mx = -Sy My) are Not checked, and the shear centre and the inertia of the other direction are not given.
//! Not in this: curved walls (give them as several straight ones), warping restraint, buckling, shear lag, cut-outs and taper.

use std::collections::BTreeMap;

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, pos, qty, Book, Got};
use crate::roundout::{factor, one_file, solve, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics shear 1";
pub const END: &str = "end of the shear";
const USAGE: &str = "usage: statics shear FILE.shear [--json]\n";
const KNOWN: &str = "title, direct stress, node, wall, boom, cell, shear x, shear y, at, torque, moment mx, moment my, shear modulus, allowable shear stress, allowable direct stress, safety factor";
pub const NOTE: &str = "Thin-walled theory with straight walls, from memory (Megson), not checked against a book here. No warping restraint, buckling, shear lag, cut-outs or taper.";

struct Wall {
    a: usize,
    b: usize,
    t: f64,
    len: f64,
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Skin,
    Booms,
    Ideal,
}

struct Props {
    cx: f64,
    cy: f64,
    ixx: f64,
    iyy: f64,
    ixy: f64,
}

fn pair(name: &str, g: &Got) -> Result<(f64, f64), String> {
    let p: Vec<&str> = g.1.split(',').collect();
    let [x, y] = p.as_slice() else { return Err(format!("line {}: {name} has to be two lengths with one comma between, as in 10 mm, 0 mm (a point for decimals).", g.0)) };
    Ok((qty(name, &(g.0, x.trim().to_string()), Kind::LENGTH)?, qty(name, &(g.0, y.trim().to_string()), Kind::LENGTH)?))
}

fn section(xy: &[(f64, f64)], booms: &[f64], walls: &[Wall], skin: bool) -> Result<Props, String> {
    let (mut a, mut sx, mut sy) = (0., 0., 0.);
    for (k, &(x, y)) in xy.iter().enumerate() {
        a += booms[k];
        sx += booms[k] * x;
        sy += booms[k] * y;
    }
    if skin {
        for w in walls {
            let area = w.t * w.len;
            a += area;
            sx += area * (xy[w.a].0 + xy[w.b].0) / 2.;
            sy += area * (xy[w.a].1 + xy[w.b].1) / 2.;
        }
    }
    if a.is_nan() || a <= 0. {
        return Err("no area carries direct stress: give booms, or say direct stress = walls and booms.".into());
    }
    let (cx, cy) = (sx / a, sy / a);
    let (mut ixx, mut iyy, mut ixy) = (0., 0., 0.);
    for (k, &(x, y)) in xy.iter().enumerate() {
        let (x, y) = (x - cx, y - cy);
        ixx += booms[k] * y * y;
        iyy += booms[k] * x * x;
        ixy += booms[k] * x * y;
    }
    if skin {
        for w in walls {
            let (xa, ya, xb, yb) = (xy[w.a].0 - cx, xy[w.a].1 - cy, xy[w.b].0 - cx, xy[w.b].1 - cy);
            let area = w.t * w.len;
            ixx += area * (ya * ya + ya * yb + yb * yb) / 3.;
            iyy += area * (xa * xa + xa * xb + xb * xb) / 3.;
            ixy += area * (2. * xa * ya + 2. * xb * yb + xa * yb + xb * ya) / 6.;
        }
    }
    if ixx * iyy - ixy * ixy <= 1e-9 * ixx * iyy || ixx <= 0. || iyy <= 0. {
        return Err("the areas that carry direct stress lie on one line, so the section has no stiffness about one axis. Give a section with width and height.".into());
    }
    Ok(Props { cx, cy, ixx, iyy, ixy })
}

fn stress(p: &Props, mx: f64, my: f64, x: f64, y: f64) -> f64 {
    let d = p.ixx * p.iyy - p.ixy * p.ixy;
    let (x, y) = (x - p.cx, y - p.cy);
    (mx * (p.iyy * y - p.ixy * x) + my * (p.ixx * x - p.ixy * y)) / d
}

/// The booms with the walls lumped into them, under the moments.
fn idealise(xy: &[(f64, f64)], own: &[f64], walls: &[Wall], mx: f64, my: f64) -> Result<Vec<f64>, String> {
    if mx == 0. && my == 0. {
        return Err("idealised booms depend on the bending that the section carries: give moment mx or moment my.".into());
    }
    let mut booms = own.to_vec();
    for w in walls {
        booms[w.a] += w.t * w.len / 2.;
        booms[w.b] += w.t * w.len / 2.;
    }
    for _ in 0..500 {
        let p = section(xy, &booms, walls, false)?;
        let s: Vec<f64> = xy.iter().map(|&(x, y)| stress(&p, mx, my, x, y)).collect();
        let most = s.iter().fold(0., |m: f64, v| m.max(v.abs()));
        let mut next = own.to_vec();
        for w in walls {
            let (sa, sb) = (s[w.a], s[w.b]);
            let zero = |v: f64| v.abs() <= 1e-9 * most;
            let k = w.t * w.len / 6.;
            let (ra, rb) = if zero(sa) && zero(sb) {
                (1., 1.)
            } else if zero(sa) || zero(sb) {
                return Err("a node with a wall lies on the neutral axis while the other end of the wall does not: the lumping has no answer there. Move the node or add one.".into());
            } else {
                (sb / sa, sa / sb)
            };
            next[w.a] += k * (2. + ra);
            next[w.b] += k * (2. + rb);
        }
        if next.iter().any(|v| *v < 0.) {
            return Err("the lumping gives a boom with an area below 0 (a node close to the neutral axis). Add or move nodes.".into());
        }
        let moved = next.iter().zip(&booms).map(|(a, b)| (a - b).abs()).fold(0., f64::max);
        let size = next.iter().fold(0., |m: f64, v| m.max(*v));
        booms = next.iter().zip(&booms).map(|(a, b)| (a + b) / 2.).collect();
        if moved <= 1e-12 * size {
            return Ok(next);
        }
    }
    Err("the lumped boom areas do not settle for this section and these moments.".into())
}

struct Flows<'a> {
    xy: Vec<(f64, f64)>,
    walls: &'a [Wall],
    booms: Vec<f64>,
    skin: bool,
    cells: Vec<Vec<(usize, f64)>>,
    areas: Vec<f64>,
}

impl Flows<'_> {
    /// The integral of q along a wall from its start, for a start flow q0.
    fn integral(&self, w: &Wall, q0: f64, c: (f64, f64)) -> f64 {
        let (xa, ya) = self.xy[w.a];
        let (xb, yb) = self.xy[w.b];
        let t = if self.skin { w.t } else { 0. };
        q0 * w.len - t * w.len * w.len * (c.0 * (2. * xa + xb) + c.1 * (2. * ya + yb)) / 6.
    }

    fn rise(&self, w: &Wall, c: (f64, f64)) -> f64 {
        let t = if self.skin { w.t } else { 0. };
        t * w.len * (c.0 * (self.xy[w.a].0 + self.xy[w.b].0) + c.1 * (self.xy[w.a].1 + self.xy[w.b].1)) / 2.
    }

    /// The start flows for the terms c = (cx, cy). `torque` None: no twist (shear through the shear centre).
    /// Some(t): the flows make the moment t about the centroid. Gives the start flows and G times the twist rate.
    fn solve(&self, c: (f64, f64), torque: Option<f64>) -> Result<(Vec<f64>, f64), String> {
        let m = self.walls.len();
        let free = if torque.is_some() { m + 1 } else { m };
        let mut rows = vec![];
        let mut rhs = vec![];
        for n in 0..self.xy.len() - 1 {
            let mut r = vec![0.; free];
            let mut b = -self.booms[n] * (c.0 * self.xy[n].0 + c.1 * self.xy[n].1);
            for (i, w) in self.walls.iter().enumerate() {
                if w.a == n {
                    r[i] += 1.;
                }
                if w.b == n {
                    r[i] -= 1.;
                    b -= self.rise(w, c);
                }
            }
            rows.push(r);
            rhs.push(b);
        }
        for (k, cell) in self.cells.iter().enumerate() {
            let mut r = vec![0.; free];
            let mut b = 0.;
            for &(i, s) in cell {
                let w = &self.walls[i];
                r[i] += s * w.len / w.t;
                b -= s * (self.integral(w, 0., c)) / w.t;
            }
            if torque.is_some() {
                r[m] = -2. * self.areas[k];
            }
            rows.push(r);
            rhs.push(b);
        }
        if let Some(t) = torque {
            let mut r = vec![0.; free];
            let mut b = t;
            for (i, w) in self.walls.iter().enumerate() {
                let arm = self.arm(w);
                r[i] = arm * w.len;
                b -= arm * self.integral(w, 0., c);
            }
            rows.push(r);
            rhs.push(b);
        }
        let x = solve(rows, rhs).ok_or("the cells listed are not independent: list each closed cell once, none made of the others.")?;
        Ok((x[..m].to_vec(), if torque.is_some() { x[m] } else { 0. }))
    }

    /// The moment arm of a wall about the centroid, for each unit of the integral of q.
    fn arm(&self, w: &Wall) -> f64 {
        let (xa, ya) = self.xy[w.a];
        let (xb, yb) = self.xy[w.b];
        (xa * yb - xb * ya) / w.len
    }

    fn moment(&self, q0: &[f64], c: (f64, f64)) -> f64 {
        self.walls.iter().zip(q0).map(|(w, q)| self.arm(w) * self.integral(w, *q, c)).sum()
    }

    fn force(&self, q0: &[f64], c: (f64, f64)) -> (f64, f64) {
        let mut f = (0., 0.);
        for (w, q) in self.walls.iter().zip(q0) {
            let i = self.integral(w, *q, c) / w.len;
            f.0 += i * (self.xy[w.b].0 - self.xy[w.a].0);
            f.1 += i * (self.xy[w.b].1 - self.xy[w.a].1);
        }
        f
    }

    /// The largest size of the flow along a wall.
    fn peak(&self, w: &Wall, q0: f64, c: (f64, f64)) -> f64 {
        let t = if self.skin { w.t } else { 0. };
        let (xa, ya) = self.xy[w.a];
        let (xb, yb) = self.xy[w.b];
        let q = |s: f64| q0 - t * (c.0 * (xa * s + (xb - xa) * s * s / (2. * w.len)) + c.1 * (ya * s + (yb - ya) * s * s / (2. * w.len)));
        let mut most = q(0.).abs().max(q(w.len).abs());
        let (f0, f1) = (c.0 * xa + c.1 * ya, c.0 * xb + c.1 * yb);
        if f0 * f1 < 0. {
            most = most.max(q(w.len * f0 / (f0 - f1)).abs());
        }
        most
    }
}

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "shear")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "thin-walled section".into());
    let g = b.need("direct stress", "Say walls and booms, booms only, or idealised.")?;
    let mode = match g.1.to_lowercase().as_str() {
        "walls and booms" => Mode::Skin,
        "booms only" => Mode::Booms,
        "idealised" => Mode::Ideal,
        other => return Err(format!("line {}: direct stress \"{other}\" is not known. Say walls and booms, booms only, or idealised.", g.0)),
    };
    let mut names: Vec<String> = vec![];
    let mut xy: Vec<(f64, f64)> = vec![];
    let mut index = BTreeMap::new();
    for g in b.many("node") {
        let Some((name, at)) = g.1.split_once(':') else { return Err(format!("line {}: a node is a name, a colon, then x, y.", g.0)) };
        let name = name.trim().to_string();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!("line {}: a node name is one word.", g.0));
        }
        if index.insert(name.clone(), xy.len()).is_some() {
            return Err(format!("line {}: node {name} is there twice.", g.0));
        }
        xy.push(pair("node", &(g.0, at.trim().to_string()))?);
        names.push(name);
    }
    if xy.len() < 2 || xy.len() > 300 {
        return Err("give between 2 and 300 nodes.".into());
    }
    let node = |line: usize, n: &str| index.get(n).copied().ok_or_else(|| format!("line {line}: there is no node {n}."));
    let mut walls: Vec<Wall> = vec![];
    for g in b.many("wall") {
        let Some((ends, t)) = g.1.split_once(':') else { return Err(format!("line {}: a wall is two node names, a colon, then the thickness.", g.0)) };
        let ends: Vec<&str> = ends.split_whitespace().collect();
        let [a, z] = ends.as_slice() else { return Err(format!("line {}: a wall joins two nodes.", g.0)) };
        let (a, z) = (node(g.0, a)?, node(g.0, z)?);
        let t = pos("thickness", &(g.0, t.trim().to_string()), Kind::LENGTH)?;
        let len = (xy[z].0 - xy[a].0).hypot(xy[z].1 - xy[a].1);
        if len.is_nan() || len <= 0. {
            return Err(format!("line {}: the wall has no length.", g.0));
        }
        if walls.iter().any(|w| (w.a == a && w.b == z) || (w.a == z && w.b == a)) {
            return Err(format!("line {}: this wall is there twice.", g.0));
        }
        walls.push(Wall { a, b: z, t, len });
    }
    if walls.is_empty() || walls.len() > 400 {
        return Err("give between 1 and 400 walls.".into());
    }
    let mut own = vec![0.; xy.len()];
    for g in b.many("boom") {
        let Some((n, a)) = g.1.split_once(':') else { return Err(format!("line {}: a boom is a node name, a colon, then the area.", g.0)) };
        let k = node(g.0, n.trim())?;
        if own[k] != 0. {
            return Err(format!("line {}: node {} has two booms.", g.0, n.trim()));
        }
        own[k] = pos("boom area", &(g.0, a.trim().to_string()), Kind::AREA)?;
    }
    // The walls have to hang together.
    let mut seen = vec![false; xy.len()];
    let mut todo = vec![walls[0].a];
    while let Some(k) = todo.pop() {
        if std::mem::replace(&mut seen[k], true) {
            continue;
        }
        for w in &walls {
            if w.a == k { todo.push(w.b) }
            if w.b == k { todo.push(w.a) }
        }
    }
    if let Some(k) = seen.iter().position(|s| !s) {
        return Err(format!("node {} is not joined to the rest by walls.", names[k]));
    }
    let mut cells = vec![];
    let mut areas = vec![];
    for g in b.many("cell") {
        let mut ids = g.1.split_whitespace().map(|n| node(g.0, n)).collect::<Result<Vec<_>, _>>()?;
        if ids.len() < 3 {
            return Err(format!("line {}: a cell has at least three nodes.", g.0));
        }
        let mut area: f64 = (0..ids.len()).map(|i| { let (p, q) = (xy[ids[i]], xy[ids[(i + 1) % ids.len()]]); (p.0 * q.1 - q.0 * p.1) / 2. }).sum();
        if area < 0. {
            ids.reverse();
            area = -area;
        }
        if area.is_nan() || area <= 0. {
            return Err(format!("line {}: the cell encloses no area.", g.0));
        }
        let mut cell = vec![];
        for i in 0..ids.len() {
            let (p, q) = (ids[i], ids[(i + 1) % ids.len()]);
            let found = walls.iter().enumerate().find_map(|(k, w)| if w.a == p && w.b == q { Some((k, 1.)) } else if w.a == q && w.b == p { Some((k, -1.)) } else { None });
            cell.push(found.ok_or_else(|| format!("line {}: there is no wall between {} and {}.", g.0, names[p], names[q]))?);
        }
        cells.push(cell);
        areas.push(area);
    }
    let loops = walls.len() + 1 - xy.len();
    if cells.len() != loops {
        return Err(format!("the walls close {loops} cell(s), and {} are listed. List every closed cell with a line cell = ...", cells.len()));
    }
    let load = |b: &mut Book, key: &str, kind: Kind| -> Result<f64, String> { let g = b.need(key, "Type it, 0 when there is none: no load is assumed.")?; qty(key, &g, kind) };
    let (sx, sy) = (load(&mut b, "shear x", Kind::FORCE)?, load(&mut b, "shear y", Kind::FORCE)?);
    let torque = load(&mut b, "torque", Kind::MOMENT)?;
    let moment = |b: &mut Book, key: &str| -> Result<Option<f64>, String> { match b.once(key)? { Some(g) => qty(key, &g, Kind::MOMENT).map(Some), None => Ok(None) } };
    let (typed_mx, typed_my) = (moment(&mut b, "moment mx")?, moment(&mut b, "moment my")?);
    // From here on `my` is the integral of stress times x. What is typed is minus that, the right-hand rule, as in `statics bending`.
    let (mx, my) = (typed_mx.unwrap_or(0.), -typed_my.unwrap_or(0.));
    let at = match b.once("at")? {
        Some(g) => Some(pair("at", &g)?),
        None if sx != 0. || sy != 0. => return Err("the line \"at\" is missing: say the point x, y that the shear forces act through.".into()),
        None => None,
    };
    let modulus = match b.once("shear modulus")? { Some(g) => Some(pos("shear modulus", &g, Kind::PRESSURE)?), None => None };
    let allow_q = match b.once("allowable shear stress")? { Some(g) => Some(pos("allowable shear stress", &g, Kind::PRESSURE)?), None => None };
    let allow_s = match b.once("allowable direct stress")? { Some(g) => Some(pos("allowable direct stress", &g, Kind::PRESSURE)?), None => None };
    let fs = match b.once("safety factor")? { Some(g) => Some(factor("safety factor", &g)?), None => None };
    b.finish(KNOWN)?;
    if (allow_q.is_some() || allow_s.is_some()) && fs.is_none() {
        return Err("an allowable stress needs the line safety factor = ...".into());
    }
    if (allow_s.is_some() || mode == Mode::Ideal) && (typed_mx.is_none() || typed_my.is_none()) {
        return Err("give both moment mx and moment my (0 N·m when there is none): an allowable direct stress and idealised booms need them.".into());
    }
    if mode == Mode::Booms && own.iter().all(|v| *v == 0.) {
        return Err("direct stress = booms only, and there is no boom.".into());
    }
    let skin = mode == Mode::Skin;
    let booms = if mode == Mode::Ideal { idealise(&xy, &own, &walls, mx, my)? } else { own.clone() };
    let p = section(&xy, &booms, &walls, skin)?;
    let local: Vec<(f64, f64)> = xy.iter().map(|&(x, y)| (x - p.cx, y - p.cy)).collect();
    let f = Flows { xy: local, walls: &walls, booms: booms.clone(), skin, cells, areas };
    let d = p.ixx * p.iyy - p.ixy * p.ixy;
    let terms = |sx: f64, sy: f64| ((sx * p.ixx - sy * p.ixy) / d, (sy * p.iyy - sx * p.ixy) / d);
    // The shear centre: the moment of the flows that a unit force in y, then in x, makes without twist.
    let (cy1, cx1) = (terms(0., 1.), terms(1., 0.));
    let xs = f.moment(&f.solve(cy1, None)?.0, cy1);
    let ys = -f.moment(&f.solve(cx1, None)?.0, cx1);
    let c = terms(sx, sy);
    let (mut q0, _) = f.solve(c, None)?;
    let arm = at.map_or((0., 0.), |a| (a.0 - p.cx, a.1 - p.cy));
    let twisting = torque + arm.0 * sy - arm.1 * sx - (xs * sy - ys * sx);
    let closed = loops > 0;
    let j: f64 = walls.iter().map(|w| w.len * w.t.powi(3) / 3.).sum();
    let mut g_twist = 0.;
    if closed {
        let (qt, u) = f.solve((0., 0.), Some(twisting))?;
        q0.iter_mut().zip(qt).for_each(|(a, b)| *a += b);
        g_twist = u;
    } else {
        g_twist += twisting / j;
    }
    let got = f.force(&q0, c);
    let size = sx.abs().max(sy.abs());
    let mut o = Out { title, ..Out::default() };
    let mm = |v: f64| number(v * 1e3);
    // Lumped booms belong to the bending they were lumped for: Mx goes with Sy, My with Sx.
    let lumped = mode == Mode::Ideal;
    let other_way = lumped && (sx * mx - sy * my).abs() > 1e-9 * (sx.abs() + sy.abs()) * (mx.abs() + my.abs());
    // What belongs to shear in y (the x of the shear centre, Ixx) and to shear in x (its y, Iyy).
    let (in_y, in_x) = (!lumped || my == 0., !lumped || mx == 0.);
    let given = |ok: bool, v: f64| if ok { number(v) } else { "not given".into() };
    o.lines.push(format!("Centroid: x {} mm, y {} mm. Ixx {} mm4, Iyy {} mm4, Ixy {} mm4.", mm(p.cx), mm(p.cy), given(in_y, p.ixx * 1e12), given(in_x, p.iyy * 1e12), given(in_x && in_y, p.ixy * 1e12)));
    let (scx, scy) = (xs + p.cx, ys + p.cy);
    o.lines.push(format!("Shear centre: x {} mm, y {} mm.", given(in_y, scx * 1e3), given(in_x, scy * 1e3)));
    o.lines.push(format!("Torque about the shear centre: {} N·m.", number(twisting)));
    o.put("centroid_mm", json!([p.cx * 1e3, p.cy * 1e3]));
    let some = |ok: bool, v: f64| ok.then_some(v);
    o.put("shear_centre_mm", json!([some(in_y, scx * 1e3), some(in_x, scy * 1e3)]));
    o.put("inertia_mm4", json!({"ixx": some(in_y, p.ixx * 1e12), "iyy": some(in_x, p.iyy * 1e12), "ixy": some(in_x && in_y, p.ixy * 1e12)}));
    if other_way {
        o.checks.push(Check::not_checked("shear flows", "the booms are lumped for moment mx and my, and these shear forces bend the section another way (Sx Mx is not -Sy My). Work each direction in its own file."));
    }
    o.put("torque_about_shear_centre_nm", json!(twisting));
    if let Some(g) = modulus {
        let rate = g_twist / g;
        o.lines.push(format!("Twist: {} deg for each metre.", number(rate.to_degrees())));
        o.put("twist_deg_per_m", json!(rate.to_degrees()));
    }
    if size > 0. && ((got.0 - sx).abs() > 1e-6 * size || (got.1 - sy).abs() > 1e-6 * size) {
        o.checks.push(Check::not_checked("the flows add up to the shear", "they do not, so the flows below are not to be used."));
    }
    let mut walls_json = vec![];
    let mut worst = (0., String::new());
    for (w, q) in walls.iter().zip(&q0) {
        let q_end = q - f.rise(w, c);
        let mut tau = f.peak(w, *q, c) / w.t;
        if !closed {
            tau += twisting.abs() * w.t / j;
        }
        let name = format!("{} {}", names[w.a], names[w.b]);
        o.lines.push(format!("Wall {name}: shear flow {} N/mm at {}, {} N/mm at {}; largest shear stress {} MPa.", number(q * 1e-3), names[w.a], number(q_end * 1e-3), names[w.b], number(tau * 1e-6)));
        walls_json.push(json!({"wall": name, "flow_start_n_per_mm": q * 1e-3, "flow_end_n_per_mm": q_end * 1e-3, "max_shear_stress_mpa": tau * 1e-6}));
        if tau >= worst.0 {
            worst = (tau, name);
        }
    }
    o.put("walls", json!(walls_json));
    if let (Some(a), Some(fs), false) = (allow_q, fs, other_way) {
        if sx == 0. && sy == 0. && torque == 0. {
            o.checks.push(Check::not_checked("shear stress", "no shear force and no torque is given."));
        } else {
        o.checks.push(Check::at_most("shear stress", worst.0 * fs * 1e-6, a * 1e-6, "MPa", format!("wall {}: {} MPa times the factor {} against {} MPa", worst.1, number(worst.0 * 1e-6), number(fs), number(a * 1e-6))));
        }
    }
    let mut nodes_json = vec![];
    let mut top = (0., 0);
    for (k, &(x, y)) in xy.iter().enumerate() {
        let s = stress(&p, mx, my, x, y);
        o.lines.push(format!("Node {}: boom area {} mm2, direct stress {} MPa.", names[k], number(booms[k] * 1e6), number(s * 1e-6)));
        nodes_json.push(json!({"node": names[k], "boom_area_mm2": booms[k] * 1e6, "direct_stress_mpa": s * 1e-6}));
        // A node with no area that carries direct stress has none.
        let carries = skin && walls.iter().any(|w| w.a == k || w.b == k) || booms[k] > 0.;
        if carries && s.abs() >= top.0 {
            top = (s.abs(), k);
        }
    }
    o.put("nodes", json!(nodes_json));
    if let (Some(a), Some(fs)) = (allow_s, fs) {
        if mx == 0. && my == 0. {
            o.checks.push(Check::not_checked("direct stress", "no bending moment is given (moment mx, moment my)."));
        } else {
            o.checks.push(Check::at_most("direct stress", top.0 * fs * 1e-6, a * 1e-6, "MPa", format!("node {}: {} MPa times the factor {} against {} MPa", names[top.1], number(top.0 * 1e-6), number(fs), number(a * 1e-6))));
        }
    }
    if my != 0. {
        o.notes.push("A positive My pulls where x is negative (right-hand rule), as in statics bending. Before 24 December 2026 this command had the other sign.".into());
    }
    o.notes.push(NOTE.into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
