//! A structure of beams, rods and shear panels in three directions, which `internal-loads`, `assembly-modes` and `distortion` share.
//!
//! ```text
//! statics structure 1
//! material = al: modulus 72 GPa, poisson 0.33, density 2800 kg/m3, expansion 23e-6 1/K
//! node = A: 0 m; 0 m; 0 m
//! beam = spar 1: from A, to B, of al, area 800 mm2, iy 2e6 mm4, iz 1e6 mm4, torsion 5e5 mm4, up z
//! rod = strut: from A, to C, of al, area 200 mm2
//! panel = web: corners A | B | C | D, of al, thickness 1 mm
//! mass = engine: node B, mass 500 kg, ixx 40 kg*m2, iyy 60 kg*m2, izz 60 kg*m2
//! fix = A: x y z rx ry rz
//! load = pull up: node B, fz 10 kN, mx 1 kNm
//! load factor = pull up: z 2.5
//! balance = pull up: yes
//! warm = sun: member spar 1, change 20 K, slope z 100 K/m
//! end of the structure
//! ```
//! A beam runs along its own x. Its own z is the part of `up` that is square to it, and y = z x x. `iy` holds bending in the plane of x and z.
//! Beams are straight and slender: bending, stretch and twist, no shear flexibility. Rods only pull and push. A panel is a rectangle that
//! only carries a shear flow. Both ends of all members are joined at the middle of the node.

use std::collections::BTreeMap;

use quarter_units::Kind;

use crate::field::{self, bare, Book, Got};
use crate::job::segs;
use crate::roundout::{get_pos, named, need};
use crate::sky::{Factor, Sky};

pub const HEADER: &str = "statics structure 1";
pub const END: &str = "end of the structure";
pub const COMMON: &str = "title, material, node, beam, rod, panel, mass, fix, load, load factor, balance, warm";
const MOST: usize = 3000;
/// kg m², and K/m.
const TURNING: Kind = Kind([1, 2, 0, 0, 0]);
const SLOPE: Kind = Kind([0, -1, 0, 1, 0]);
pub const WAYS: [&str; 6] = ["x", "y", "z", "rx", "ry", "rz"];

type V3 = [f64; 3];
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn unit(a: V3) -> V3 {
    let l = dot3(a, a).sqrt();
    a.map(|v| v / l)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Beam,
    Rod,
    Panel,
}

/// One member between nodes, with its matrices in its own directions. A panel has its twelve pushes at four corners instead.
#[derive(Clone, Debug)]
pub struct Piece {
    pub member: String,
    pub sort: Sort,
    pub nodes: Vec<usize>,
    pub turn: [V3; 3],
    pub length: f64,
    pub height: f64,
    /// The freedoms that it takes hold of.
    pub dofs: Vec<usize>,
    pub k: Vec<Vec<f64>>,
    pub m: Vec<Vec<f64>>,
    /// Pull for each kelvin, and the moment for each kelvin a metre along its own y and z.
    pub warm: [f64; 3],
    /// G t of a panel.
    pub shear: f64,
}

#[derive(Clone, Debug)]
pub struct Lump {
    pub node: usize,
    pub mass: f64,
    pub turning: V3,
}

#[derive(Clone, Debug, Default)]
pub struct Loads {
    pub name: String,
    pub at: Vec<(usize, [f64; 6])>,
    pub factor: Option<V3>,
    pub balance: bool,
    /// Member, change of temperature, its slope along the member's own y and z.
    pub warm: Vec<(String, V3)>,
}

pub struct Model {
    pub nodes: Vec<(String, V3)>,
    pub pieces: Vec<Piece>,
    pub lumps: Vec<Lump>,
    pub fixed: Vec<[bool; 6]>,
    pub cases: Vec<Loads>,
}

struct Material {
    e: f64,
    g: f64,
    rho: Option<f64>,
    alpha: Option<f64>,
}

fn turn12(t: &[V3; 3], v: &[f64], back: bool) -> Vec<f64> {
    let mut out = vec![0.; v.len()];
    for b in 0..v.len() / 3 {
        for i in 0..3 {
            out[3 * b + i] = (0..3).map(|j| (if back { t[j][i] } else { t[i][j] }) * v[3 * b + j]).sum();
        }
    }
    out
}

impl Piece {
    pub fn to_own(&self, v: &[f64]) -> Vec<f64> {
        turn12(&self.turn, v, false)
    }
    pub fn to_all(&self, v: &[f64]) -> Vec<f64> {
        turn12(&self.turn, v, true)
    }
    fn times(m: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
        m.iter().map(|r| r.iter().zip(v).map(|(a, b)| a * b).sum()).collect()
    }
    /// A matrix of its own directions, in the directions of all.
    fn all(&self, m: &[Vec<f64>]) -> Vec<Vec<f64>> {
        let n = m.len();
        // Column by column: T' M T e.
        let columns: Vec<Vec<f64>> = (0..n).map(|c| {
            let mut e = vec![0.; n];
            e[c] = 1.;
            self.to_all(&Piece::times(m, &self.to_own(&e)))
        }).collect();
        (0..n).map(|r| (0..n).map(|c| 0.5 * (columns[c][r] + columns[r][c])).collect()).collect()
    }
    /// The pushes of the nodes on it in its own directions, from the movements of all and what already acts along it.
    pub fn ends(&self, u: &[f64], along: &[f64]) -> Vec<f64> {
        let own = self.to_own(&self.dofs.iter().map(|d| u[*d]).collect::<Vec<_>>());
        let push = self.to_own(along);
        Piece::times(&self.k, &own).iter().zip(&push).map(|(a, b)| a - b).collect()
    }
    /// The shear flow of a panel: + when it is pulled long from its first corner to its third.
    pub fn flow(&self, u: &[f64]) -> f64 {
        let own = self.to_own(&self.dofs.iter().map(|d| u[*d]).collect::<Vec<_>>());
        self.shear * strain(self.length, self.height).iter().zip(&own).map(|(a, b)| a * b).sum::<f64>()
    }
}

/// The mean shear strain of a rectangle w by h from the movements of its corners in its own directions.
fn strain(w: f64, h: f64) -> [f64; 12] {
    let (x, y) = (1. / (2. * h), 1. / (2. * w));
    [-x, -y, 0., -x, y, 0., x, y, 0., x, -y, 0.]
}

/// Adds a 4 by 4 of bending (v1, r1, v2, r2) into a 12 by 12.
fn put(m: &mut [Vec<f64>], at: [usize; 4], from: [[f64; 4]; 4], by: f64, sign: f64) {
    for i in 0..4 {
        for j in 0..4 {
            // The turn about y goes the other way round than the one about z.
            let s = if (i % 2 == 1) != (j % 2 == 1) { sign } else { 1. };
            m[at[i]][at[j]] += s * by * from[i][j];
        }
    }
}

fn line(l: f64, turn: [V3; 3], nodes: [usize; 2], member: &str, mat: &Material, area: f64, bend: Option<[f64; 3]>) -> Piece {
    let mut k = vec![vec![0.; 12]; 12];
    let mut m = k.clone();
    let mass = mat.rho.unwrap_or(0.) * area * l;
    let pair = |m: &mut [Vec<f64>], a: usize, own: f64, other: f64| {
        m[a][a] += own;
        m[a + 6][a + 6] += own;
        m[a][a + 6] += other;
        m[a + 6][a] += other;
    };
    pair(&mut k, 0, mat.e * area / l, -mat.e * area / l);
    pair(&mut m, 0, mass / 3., mass / 6.);
    let mut warm = [mat.e * area * mat.alpha.unwrap_or(0.), 0., 0.];
    if let Some([iy, iz, j]) = bend {
        pair(&mut k, 3, mat.g * j / l, -mat.g * j / l);
        let polar = mass * (iy + iz) / area;
        pair(&mut m, 3, polar / 3., polar / 6.);
        let s = [[12., 6. * l, -12., 6. * l], [6. * l, 4. * l * l, -6. * l, 2. * l * l], [-12., -6. * l, 12., -6. * l], [6. * l, 2. * l * l, -6. * l, 4. * l * l]];
        let w = [[156., 22. * l, 54., -13. * l], [22. * l, 4. * l * l, 13. * l, -3. * l * l], [54., 13. * l, 156., -22. * l], [-13. * l, -3. * l * l, -22. * l, 4. * l * l]];
        put(&mut k, [1, 5, 7, 11], s, mat.e * iz / l.powi(3), 1.);
        put(&mut k, [2, 4, 8, 10], s, mat.e * iy / l.powi(3), -1.);
        put(&mut m, [1, 5, 7, 11], w, mass / 420., 1.);
        put(&mut m, [2, 4, 8, 10], w, mass / 420., -1.);
        warm[1] = mat.e * iz * mat.alpha.unwrap_or(0.);
        warm[2] = mat.e * iy * mat.alpha.unwrap_or(0.);
    } else {
        pair(&mut m, 1, mass / 3., mass / 6.);
        pair(&mut m, 2, mass / 3., mass / 6.);
    }
    let dofs = nodes.iter().flat_map(|n| (0..6).map(move |i| 6 * n + i)).collect();
    Piece { member: member.into(), sort: if bend.is_some() { Sort::Beam } else { Sort::Rod }, nodes: nodes.to_vec(), turn, length: l, height: 0., dofs, k, m, warm, shear: 0. }
}

fn find(nodes: &[(String, V3)], name: &str, line: usize) -> Result<usize, String> {
    nodes.iter().position(|n| n.0 == name.trim()).ok_or_else(|| format!("line {line}: \"{}\" is no node.", name.trim()))
}

fn case<'a>(all: &'a mut Vec<Loads>, name: &str) -> &'a mut Loads {
    let at = all.iter().position(|c| c.name == name).unwrap_or_else(|| {
        all.push(Loads { name: name.into(), ..Loads::default() });
        all.len() - 1
    });
    &mut all[at]
}

/// Reads the structure. Each beam is divided into `parts` pieces of one length.
pub fn read(b: &mut Book, parts: usize) -> Result<Model, String> {
    let mut mats: BTreeMap<String, Material> = BTreeMap::new();
    for g in b.many("material") {
        let (name, v) = named(&g, &["modulus", "poisson", "density", "expansion"])?;
        let e = get_pos(&v, "modulus", &g, Kind::PRESSURE)?;
        let nu = crate::hold::ratio_in("poisson", need(&v, "poisson", &g)?, 0., 0.5)?;
        let m = Material { e, g: e / (2. * (1. + nu)), rho: v.get("density").map(|x| field::pos("density", x, Kind::DENSITY)).transpose()?, alpha: v.get("expansion").map(|x| field::qty("expansion", x, Kind::EXPANSION)).transpose()? };
        if mats.insert(name.clone(), m).is_some() {
            return Err(format!("line {}: the material \"{name}\" is there twice.", g.0));
        }
    }
    let mut nodes: Vec<(String, V3)> = vec![];
    for g in b.many("node") {
        let Some((name, at)) = g.1.split_once(':') else { return Err(format!("line {}: a node is NAME: x; y; z, each with its unit.", g.0)) };
        let p = segs(at);
        let [x, y, z] = p[..] else { return Err(format!("line {}: a node has three places, with ; between them.", g.0)) };
        let q = |s: &str| crate::job::q("place", g.0, s, Kind::LENGTH);
        let name = name.trim().to_string();
        if name.is_empty() || nodes.iter().any(|n| n.0 == name) {
            return Err(format!("line {}: the node \"{name}\" is there twice, or has no name.", g.0));
        }
        nodes.push((name, [q(x)?, q(y)?, q(z)?]));
    }
    let typed = nodes.len();
    let mut pieces: Vec<Piece> = vec![];
    let mut names: Vec<String> = vec![];
    let of = |v: &BTreeMap<String, Got>, g: &Got| -> Result<String, String> {
        let m = need(v, "of", g)?;
        if mats.contains_key(&m.1) { Ok(m.1.clone()) } else { Err(format!("line {}: \"{}\" is no material.", g.0, m.1)) }
    };
    for (what, beam) in [("beam", true), ("rod", false)] {
        for g in b.many(what) {
            let keys: &[&str] = if beam { &["from", "to", "of", "area", "iy", "iz", "torsion", "up"] } else { &["from", "to", "of", "area"] };
            let (name, v) = named(&g, keys)?;
            if names.contains(&name) {
                return Err(format!("line {}: the member \"{name}\" is there twice.", g.0));
            }
            let (from, to) = (find(&nodes[..typed], &need(&v, "from", &g)?.1, g.0)?, find(&nodes[..typed], &need(&v, "to", &g)?.1, g.0)?);
            let way = sub(nodes[to].1, nodes[from].1);
            let whole = dot3(way, way).sqrt();
            if whole <= 1e-9 {
                return Err(format!("line {}: the member \"{name}\" has no length.", g.0));
            }
            let x = unit(way);
            let up = match v.get("up").map(|u| u.1.as_str()) {
                Some("x") => [1., 0., 0.],
                Some("y") => [0., 1., 0.],
                Some("z") => [0., 0., 1.],
                Some(o) => return Err(format!("line {}: up is x, y or z, not \"{o}\".", g.0)),
                None if beam => return Err(format!("line {}: the beam needs up: the way that its own z looks.", g.0)),
                // A rod has no sides: any square direction does.
                None => if x[2].abs() < 0.9 { [0., 0., 1.] } else { [1., 0., 0.] },
            };
            let square = cross(up, x);
            if dot3(square, square).sqrt() < 0.05 {
                return Err(format!("line {}: up runs along the beam \"{name}\". Take another direction.", g.0));
            }
            let y = unit(square);
            let turn = [x, y, cross(x, y)];
            let mat = &mats[&of(&v, &g)?];
            let area = get_pos(&v, "area", &g, Kind::AREA)?;
            let bend = if beam { Some([get_pos(&v, "iy", &g, Kind::INERTIA)?, get_pos(&v, "iz", &g, Kind::INERTIA)?, get_pos(&v, "torsion", &g, Kind::INERTIA)?]) } else { None };
            let n = if beam { parts.max(1) } else { 1 };
            let mut before = from;
            for i in 1..=n {
                let next = if i == n { to } else {
                    let s = i as f64 / n as f64;
                    let a = nodes[from].1;
                    nodes.push((format!("{name} {i}/{n}"), [a[0] + way[0] * s, a[1] + way[1] * s, a[2] + way[2] * s]));
                    nodes.len() - 1
                };
                pieces.push(line(whole / n as f64, turn, [before, next], &name, mat, area, bend));
                before = next;
            }
            names.push(name);
        }
    }
    for g in b.many("panel") {
        let (name, v) = named(&g, &["corners", "of", "thickness"])?;
        if names.contains(&name) {
            return Err(format!("line {}: the member \"{name}\" is there twice.", g.0));
        }
        let at: Vec<usize> = need(&v, "corners", &g)?.1.split('|').map(|n| find(&nodes[..typed], n, g.0)).collect::<Result<_, _>>()?;
        let [a, c, d, e] = at[..] else { return Err(format!("line {}: a panel has four corners, going round, with | between them.", g.0)) };
        let (w, h) = (sub(nodes[c].1, nodes[a].1), sub(nodes[e].1, nodes[a].1));
        let (wide, high) = (dot3(w, w).sqrt(), dot3(h, h).sqrt());
        let last = sub(sub(nodes[d].1, nodes[c].1), h);
        if wide <= 1e-9 || high <= 1e-9 || dot3(w, h).abs() > 1e-6 * wide * high || dot3(last, last).sqrt() > 1e-6 * wide.max(high) {
            return Err(format!("line {}: the panel \"{name}\" is no rectangle. Only rectangles are worked.", g.0));
        }
        let mat = &mats[&of(&v, &g)?];
        let t = get_pos(&v, "thickness", &g, Kind::LENGTH)?;
        let (x, y) = (unit(w), unit(h));
        let s = strain(wide, high);
        let by = mat.g * t * wide * high;
        let k = s.iter().map(|p| s.iter().map(|q| by * p * q).collect()).collect();
        let quarter = mat.rho.unwrap_or(0.) * t * wide * high / 4.;
        let m = (0..12).map(|i| (0..12).map(|j| if i == j { quarter } else { 0. }).collect()).collect();
        let dofs = [a, c, d, e].iter().flat_map(|n| (0..3).map(move |i| 6 * n + i)).collect();
        pieces.push(Piece { member: name.clone(), sort: Sort::Panel, nodes: vec![a, c, d, e], turn: [x, y, cross(x, y)], length: wide, height: high, dofs, k, m, warm: [0.; 3], shear: mat.g * t });
        names.push(name);
    }
    if pieces.is_empty() {
        return Err("there is no member: a beam, a rod or a panel.".into());
    }
    let mut lumps = vec![];
    for g in b.many("mass") {
        let (_, v) = named(&g, &["node", "mass", "ixx", "iyy", "izz"])?;
        let i = |k: &str| v.get(k).map(|x| field::pos(k, x, TURNING)).transpose().map(|x| x.unwrap_or(0.));
        lumps.push(Lump { node: find(&nodes[..typed], &need(&v, "node", &g)?.1, g.0)?, mass: get_pos(&v, "mass", &g, Kind::MASS)?, turning: [i("ixx")?, i("iyy")?, i("izz")?] });
    }
    let mut fixed = vec![[false; 6]; nodes.len()];
    for g in b.many("fix") {
        let Some((name, ways)) = g.1.split_once(':') else { return Err(format!("line {}: fix = NODE: x y z rx ry rz, as many of them as are held.", g.0)) };
        let n = find(&nodes[..typed], name, g.0)?;
        if ways.trim().is_empty() {
            return Err(format!("line {}: the fix says no way that is held: x y z rx ry rz.", g.0));
        }
        for w in ways.split_whitespace() {
            let k = WAYS.iter().position(|x| *x == w).ok_or_else(|| format!("line {}: \"{w}\" is none of x y z rx ry rz.", g.0))?;
            fixed[n][k] = true;
        }
    }
    let mut cases: Vec<Loads> = vec![];
    for g in b.many("load") {
        let (name, v) = named(&g, &["node", "fx", "fy", "fz", "mx", "my", "mz"])?;
        let n = find(&nodes[..typed], &need(&v, "node", &g)?.1, g.0)?;
        let mut f = [0.; 6];
        for (k, key) in ["fx", "fy", "fz", "mx", "my", "mz"].iter().enumerate() {
            if let Some(x) = v.get(*key) {
                f[k] = field::qty(key, x, if k < 3 { Kind::FORCE } else { Kind::MOMENT })?;
            }
        }
        case(&mut cases, &name).at.push((n, f));
    }
    for g in b.many("load factor") {
        let (name, v) = named(&g, &["x", "y", "z"])?;
        let i = |k: &str| v.get(k).map(|x| bare(k, x.0, &x.1)).transpose().map(|x| x.unwrap_or(0.));
        let f = [i("x")?, i("y")?, i("z")?];
        if case(&mut cases, &name).factor.replace(f).is_some() {
            return Err(format!("line {}: the case \"{name}\" has its load factor already.", g.0));
        }
    }
    for g in b.many("balance") {
        let Some((name, y)) = g.1.split_once(':') else { return Err(format!("line {}: balance = CASE: yes.", g.0)) };
        case(&mut cases, name.trim()).balance = crate::hold::yes("balance", &(g.0, y.trim().into()))?;
    }
    for g in b.many("warm") {
        let (name, v) = named(&g, &["member", "change", "slope y", "slope z"])?;
        let m = need(&v, "member", &g)?.1.clone();
        let Some(p) = pieces.iter().find(|p| p.member == m) else { return Err(format!("line {}: \"{m}\" is no member.", g.0)) };
        let slope = |k: &str| v.get(k).map(|x| field::qty(k, x, SLOPE)).transpose().map(|x| x.unwrap_or(0.));
        let by = [v.get("change").map(|x| field::qty("change", x, Kind::HEAT)).transpose()?.unwrap_or(0.), slope("slope y")?, slope("slope z")?];
        if p.warm[0] == 0. {
            return Err(format!("line {}: the member \"{m}\" is a panel, or its material has no expansion.", g.0));
        }
        if p.sort == Sort::Rod && (by[1] != 0. || by[2] != 0.) {
            return Err(format!("line {}: a rod does not bend, so it takes no slope.", g.0));
        }
        let c = case(&mut cases, &name);
        if c.warm.iter().any(|w| w.0 == m) {
            return Err(format!("line {}: \"{m}\" is warmed twice in one case.", g.0));
        }
        c.warm.push((m, by));
    }
    // A name that is misspelt in one line makes a case of its own, and the case that was meant goes without that line.
    if let Some(c) = cases.iter().find(|c| c.at.is_empty() && c.factor.is_none() && c.warm.is_empty()) {
        return Err(format!("the case \"{}\" has a balance line and nothing that loads it. Is its name the one of a load?", c.name));
    }
    if 6 * nodes.len() > MOST {
        return Err(format!("{} nodes, with those that divide the beams, are more than the {} that are worked.", nodes.len(), MOST / 6));
    }
    Ok(Model { nodes, pieces, lumps, fixed, cases })
}

/// The structure with its supports, ready to be solved.
pub struct Held {
    /// The place of each freedom among those that are free.
    pub free: Vec<Option<usize>>,
    pub k: Sky,
    pub m: Sky,
}

impl Model {
    pub fn held(&self) -> Held {
        let all = 6 * self.nodes.len();
        // A freedom that no member holds, such as the turn of a node of rods, is left out. A load on it is refused later.
        let mut stiff = vec![0.0f64; all];
        let big: Vec<(Vec<Vec<f64>>, Vec<Vec<f64>>)> = self.pieces.iter().map(|p| (p.all(&p.k), p.all(&p.m))).collect();
        for (p, (k, _)) in self.pieces.iter().zip(&big) {
            let most = k.iter().enumerate().fold(0.0f64, |a, (i, r)| a.max(r[i]));
            p.dofs.iter().enumerate().for_each(|(i, d)| if k[i][i] > 1e-12 * most { stiff[*d] += k[i][i] });
        }
        let mut free = vec![None; all];
        let mut n = 0;
        for d in 0..all {
            if stiff[d] > 0. && !self.fixed[d / 6][d % 6] {
                free[d] = Some(n);
                n += 1;
            }
        }
        let mut first: Vec<usize> = (0..n).collect();
        for p in &self.pieces {
            let on: Vec<usize> = p.dofs.iter().filter_map(|d| free[*d]).collect();
            if let Some(low) = on.iter().min() {
                on.iter().for_each(|i| first[*i] = first[*i].min(*low));
            }
        }
        let (mut k, mut m) = (Sky::new(first.clone()), Sky::new(first));
        for (p, (pk, pm)) in self.pieces.iter().zip(&big) {
            for (i, a) in p.dofs.iter().enumerate() {
                for (j, c) in p.dofs.iter().enumerate() {
                    if let (Some(x), Some(y)) = (free[*a], free[*c]) {
                        if x >= y {
                            k.add(x, y, pk[i][j]);
                            m.add(x, y, pm[i][j]);
                        }
                    }
                }
            }
        }
        for l in &self.lumps {
            for i in 0..6 {
                if let Some(x) = free[6 * l.node + i] {
                    m.add(x, x, if i < 3 { l.mass } else { l.turning[i - 3] });
                }
            }
        }
        Held { free, k, m }
    }

    /// The name of a freedom, for a message.
    pub fn name(&self, held: &Held, row: usize) -> String {
        let d = held.free.iter().position(|f| *f == Some(row)).unwrap_or(0);
        format!("node {}, {}", self.nodes[d / 6].0, WAYS[d % 6])
    }

    pub fn factor(&self, held: &Held) -> Result<Factor, String> {
        held.k.factor(false).map_err(|r| format!("nothing holds the structure at {}: it can move there without a force. Fix it, or join it with more members.", self.name(held, r)))
    }

    /// The six ways to move as one piece, for every freedom, about the point `o`.
    pub fn rigid(&self, o: V3) -> Vec<Vec<f64>> {
        (0..6).map(|w| {
            let mut v = vec![0.; 6 * self.nodes.len()];
            for (n, (_, at)) in self.nodes.iter().enumerate() {
                if w < 3 {
                    v[6 * n + w] = 1.;
                } else {
                    let mut turn = [0.; 3];
                    turn[w - 3] = 1.;
                    let s = cross(turn, sub(*at, o));
                    (0..3).for_each(|i| v[6 * n + i] = s[i]);
                    v[6 * n + w] = 1.;
                }
            }
            v
        }).collect()
    }

    /// Mass times a movement of every freedom: of each member at its own freedoms, and of the lumps.
    pub fn mass_times(&self, v: &[f64]) -> (Vec<Vec<f64>>, Vec<f64>) {
        let each = self.pieces.iter().map(|p| p.to_all(&Piece::times(&p.m, &p.to_own(&p.dofs.iter().map(|d| v[*d]).collect::<Vec<_>>())))).collect();
        let mut lumps = vec![0.; v.len()];
        for l in &self.lumps {
            for i in 0..6 {
                lumps[6 * l.node + i] += v[6 * l.node + i] * if i < 3 { l.mass } else { l.turning[i - 3] };
            }
        }
        (each, lumps)
    }

    /// The same, all in one.
    pub fn mass_all(&self, v: &[f64]) -> Vec<f64> {
        let (each, mut out) = self.mass_times(v);
        self.gather(&each, &mut out);
        out
    }

    pub fn gather(&self, each: &[Vec<f64>], into: &mut [f64]) {
        for (p, e) in self.pieces.iter().zip(each) {
            p.dofs.iter().zip(e).for_each(|(d, x)| into[*d] += x);
        }
    }
}

/// One case, worked out.
pub struct Answer {
    pub u: Vec<f64>,
    /// What acts along each member and is not a push of a node, in the directions of all.
    pub along: Vec<Vec<f64>>,
    /// What the supports push with, at every freedom.
    pub support: Vec<f64>,
    /// All the loads on every freedom, inertia included.
    pub load: Vec<f64>,
    /// The acceleration that balances the case: along x, y, z at the centre of mass, and about them.
    pub moves: Option<[f64; 6]>,
}

pub const G: f64 = 9.806_65;

impl Model {
    pub fn work(&self, c: &Loads, held: &Held, f: &Factor) -> Result<Answer, String> {
        let all = 6 * self.nodes.len();
        let mut load = vec![0.; all];
        for (n, v) in &c.at {
            (0..6).for_each(|i| load[6 * n + i] += v[i]);
        }
        let mut along: Vec<Vec<f64>> = self.pieces.iter().map(|p| vec![0.; p.dofs.len()]).collect();
        // The inertia of a movement `v` of every freedom, against it.
        let press = |v: &[f64], load: &mut Vec<f64>, along: &mut Vec<Vec<f64>>| {
            let (each, lumps) = self.mass_times(v);
            for (a, e) in along.iter_mut().zip(&each) {
                a.iter_mut().zip(e).for_each(|(x, y)| *x -= y);
            }
            load.iter_mut().zip(&lumps).for_each(|(x, y)| *x -= y);
        };
        if let Some(n) = c.factor {
            let r = self.rigid([0.; 3]);
            if crate::sky::dot(&r[0], &self.mass_all(&r[0])) <= 0. {
                return Err(format!("the case \"{}\" has a load factor and the structure no mass, so it would load nothing. Type densities or masses.", c.name));
            }
            let v: Vec<f64> = (0..all).map(|d| (0..3).map(|w| r[w][d] * n[w] * G).sum()).collect();
            press(&v, &mut load, &mut along);
        }
        let mut moves = None;
        if c.balance {
            let r = self.rigid([0.; 3]);
            let mr: Vec<Vec<f64>> = r.iter().map(|v| self.mass_all(v)).collect();
            let m: Vec<Vec<f64>> = r.iter().map(|a| mr.iter().map(|b| crate::sky::dot(a, b)).collect()).collect();
            let mut sum = load.clone();
            self.gather(&along, &mut sum);
            let push: Vec<f64> = r.iter().map(|a| crate::sky::dot(a, &sum)).collect();
            let a = crate::roundout::solve(m.clone(), push).ok_or(format!("the case \"{}\" cannot be balanced: the structure has no mass that resists every way of turning. Type densities or masses.", c.name))?;
            let v: Vec<f64> = (0..all).map(|d| (0..6).map(|w| r[w][d] * a[w]).sum()).collect();
            press(&v, &mut load, &mut along);
            // m holds the mass, and the mass times the place of its centre.
            let o = [m[1][5] / m[0][0], m[2][3] / m[0][0], m[0][4] / m[0][0]];
            let t = cross([a[3], a[4], a[5]], o);
            moves = Some([a[0] + t[0], a[1] + t[1], a[2] + t[2], a[3], a[4], a[5]]);
        }
        for (m, by) in &c.warm {
            for (p, a) in self.pieces.iter().zip(along.iter_mut()).filter(|x| x.0.member == *m) {
                let (pull, y, z) = (p.warm[0] * by[0], p.warm[1] * by[1], p.warm[2] * by[2]);
                // Warmer on the side of +z it bends towards -z; the turn about y grows along it, and the one about z falls.
                let own = [-pull, 0., 0., 0., -z, y, pull, 0., 0., 0., z, -y];
                a.iter_mut().zip(p.to_all(&own)).for_each(|(x, v)| *x += v);
            }
        }
        self.gather(&along, &mut load);
        let size = load.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        for (d, v) in load.iter().enumerate() {
            if held.free[d].is_none() && !self.fixed[d / 6][d % 6] && v.abs() > 1e-9 * size {
                return Err(format!("in the case \"{}\" a load acts on node {}, {}, where no member holds it.", c.name, self.nodes[d / 6].0, WAYS[d % 6]));
            }
        }
        let mut right = vec![0.; held.k.len()];
        held.free.iter().zip(&load).for_each(|(f, v)| if let Some(i) = f { right[*i] = *v });
        let x = f.solve(&right);
        let u: Vec<f64> = held.free.iter().map(|f| f.map_or(0., |i| x[i])).collect();
        // A support pushes with what the members ask for there and the loads do not give.
        let mut support = vec![0.; all];
        for (p, a) in self.pieces.iter().zip(&along) {
            let e = p.to_all(&p.ends(&u, a));
            p.dofs.iter().zip(e).for_each(|(d, x)| support[*d] += x);
        }
        let mut nodal = load.clone();
        for (p, a) in self.pieces.iter().zip(&along) {
            p.dofs.iter().zip(a).for_each(|(d, x)| nodal[*d] -= x);
        }
        support.iter_mut().zip(&nodal).for_each(|(s, n)| *s -= n);
        Ok(Answer { u, along, support, load, moves })
    }
}
