//! A mesh of tetrahedra of 10 nodes for a part, made from its surface: it keeps every edge and every corner, its nodes stand on the true planes,
//! cylinders and cones, and its sides are curved with them.
//!
//! Places are put along the edges, over the faces and through the room, as far apart as the size there (`tetshape`). Delaunay's tetrahedra through them
//! are sorted into those in the part and those outside. Where the border between both is not on one face of the part, a place is added. Then the
//! places are evened out, and flat tetrahedra are turned round or have a corner moved. At the end the mesh has to fill the room of the part and cover
//! each of its faces, or there is no mesh: a mesh of another part would give the numbers of another part.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::delaunay::{Cells, Put, WIDE};
use crate::facets::{along, cross, dot, sub, unit, V};
use crate::tetshape::{far, mid, Geo, Sizes};

/// The middle nodes of the edges, in the order of a C3D10.
pub const EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
/// The corners of the faces, going round so that they look outward, and the middle nodes between them. Each face is across from the corner of its number.
pub const SIDES: [[usize; 6]; 4] = [[1, 2, 3, 5, 9, 8], [2, 0, 3, 6, 7, 9], [0, 1, 3, 4, 8, 7], [0, 2, 1, 6, 5, 4]];

/// The most places that one mesh gets.
const MOST: usize = 80_000;
/// Two places are not nearer to each other than this part of the size there.
const APART: f64 = 0.78;

pub struct Tets {
    pub at: Vec<V>,
    pub elements: Vec<[usize; 10]>,
    pub skin: Vec<Side>,
    /// The shape of the worst element, from 0 (flat) to 1 (even).
    pub worst: f64,
    /// Curved edges that had to stay straight, so that no element folds.
    pub straight: usize,
    /// The room of the mesh over that of the part.
    pub room: f64,
}

pub struct Side {
    pub nodes: [usize; 6],
    /// The face of the part, by its number.
    pub face: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// It stays: on a corner or an edge.
    Fixed,
    Face,
    Room,
}

struct Places {
    at: Vec<V>,
    kind: Vec<Kind>,
    of: Vec<Vec<u32>>,
}

impl Places {
    fn add(&mut self, at: V, kind: Kind, of: Vec<u32>) -> usize {
        self.at.push(at);
        self.kind.push(kind);
        self.of.push(of);
        self.at.len() - 1
    }
}

/// Finds what is near, with cells of many sizes: small places stand in small cells.
#[derive(Default)]
struct Near {
    cells: HashMap<(i32, [i32; 3]), Vec<u32>>,
    levels: std::collections::BTreeSet<i32>,
}

impl Near {
    fn level(h: f64) -> i32 {
        h.max(1e-12).log2().ceil() as i32
    }
    fn cell(level: i32, p: V) -> [i32; 3] {
        let a = 2f64.powi(level);
        p.map(|x| (x / a).floor() as i32)
    }
    fn put(&mut self, id: usize, p: V, h: f64) {
        let l = Near::level(h);
        self.levels.insert(l);
        self.cells.entry((l, Near::cell(l, p))).or_default().push(id as u32);
    }
    /// Whether one that `counts` stands nearer than `r`.
    fn any(&self, p: V, r: f64, at: &[V], counts: impl Fn(usize) -> bool) -> bool {
        self.levels.iter().any(|l| {
            let (a, b) = (Near::cell(*l, p.map(|x| x - r)), Near::cell(*l, p.map(|x| x + r)));
            (a[0]..=b[0]).any(|x| (a[1]..=b[1]).any(|y| (a[2]..=b[2]).any(|z| self.cells.get(&(*l, [x, y, z])).is_some_and(|all| all.iter().any(|i| far(at[*i as usize], p) < r && counts(*i as usize))))))
        })
    }
}

/// Numbers by chance that are the same at every run.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The shape of a tetrahedron: 1 for an even one, 0 for a flat one, and below 0 for one that is inside out.
pub fn shape(a: V, b: V, c: V, d: V) -> f64 {
    let six = dot(sub(b, a), cross(sub(c, a), sub(d, a)));
    let long: f64 = [(a, b), (b, c), (c, a), (a, d), (b, d), (c, d)].iter().map(|(p, q)| { let e = sub(*q, *p); dot(e, e) }).sum();
    six.signum() * 12. * (six.abs() / 2.).powf(2. / 3.) / long.max(1e-300)
}

fn six_rooms(a: V, b: V, c: V, d: V) -> f64 {
    dot(sub(b, a), cross(sub(c, a), sub(d, a)))
}

const STOPPED: &str = "stopped.";

fn go_on(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) { Err(STOPPED.into()) } else { Ok(()) }
}

/// Cubes that fill the part, each as large as the elements there: their middles and corners, and how many tetrahedra a mesh of them would have. None when it is more than `most`.
fn cubes(geo: &Geo, size: &Sizes, most: usize) -> Option<(Vec<(V, f64)>, usize)> {
    let (lo, hi) = (geo.part.shape.low.map(f64::from), geo.part.shape.high.map(f64::from));
    let side = (0..3).map(|k| hi[k] - lo[k]).fold(0., f64::max);
    let top = size.top.min(side);
    let first = side / (side / top).ceil().max(1.);
    let n = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / first).ceil().max(1.) as i64);
    if n.iter().product::<i64>() > 3_000_000 {
        return None;
    }
    let mut todo: Vec<(V, f64)> = vec![];
    for x in 0..n[0] {
        for y in 0..n[1] {
            for z in 0..n[2] {
                // The net stands in the middle of the part.
                todo.push(([(x, 0), (y, 1), (z, 2)].map(|(i, k)| (lo[k] + hi[k]) / 2. + (i as f64 - n[k] as f64 / 2.) * first), first));
            }
        }
    }
    let (mut out, mut count, mut looked) = (vec![], 0usize, 0usize);
    while let Some((at, a)) = todo.pop() {
        looked += 1;
        if looked > 4_000_000 || count > most {
            return None;
        }
        let m = at.map(|v| v + a / 2.);
        if a > size.at(m) * 1.25 {
            let h = a / 2.;
            for i in 0..8 {
                todo.push(([0, 1, 2].map(|k| at[k] + if i >> k & 1 == 1 { h } else { 0. }), h));
            }
            continue;
        }
        if geo.inside(m) {
            count += 12;
        }
        out.push((m, a));
        out.push((at, a));
    }
    Some((out, count))
}

/// How many tetrahedra a mesh of these sizes would have, about. None: more than `most`.
pub fn count(geo: &Geo, size: &Sizes, most: usize) -> Option<usize> {
    cubes(geo, size, most).map(|c| c.1)
}

fn on_curves(geo: &Geo, size: &Sizes, p: &mut Places) -> Result<(), String> {
    for (at, of) in &geo.corners {
        p.add(*at, Kind::Fixed, of.clone());
    }
    for c in &geo.curves {
        let mut line = c.at.clone();
        if c.ring {
            line.push(c.at[0]);
        }
        // Along the curve: the length, and that length counted in elements.
        let mut run = vec![(0.0f64, 0.0f64, line[0])];
        for w in line.windows(2) {
            let long = far(w[0], w[1]);
            let n = (long / size.at(mid(w[0], w[1])) * 4.).ceil().clamp(1., 400.) as usize;
            for i in 0..n {
                let (a, b) = (along(w[0], sub(w[1], w[0]), i as f64 / n as f64), along(w[0], sub(w[1], w[0]), (i + 1) as f64 / n as f64));
                let d = far(a, b);
                if let Some(last) = run.last().copied() {
                    run.push((last.0 + d, last.1 + d / size.at(mid(a, b)), b));
                }
            }
        }
        let all = run.last().map_or(0., |r| r.1);
        if !all.is_finite() || all > 20_000. {
            return Err("an edge of the part is too long for elements of this size.".into());
        }
        let n = (all.round() as usize).max(if c.ring { 8 } else { 1 });
        let mut k = 0;
        for i in usize::from(!c.ring)..n {
            let want = all * i as f64 / n as f64;
            while k + 2 < run.len() && run[k + 1].1 < want {
                k += 1;
            }
            let (a, b) = (run[k], run[k + 1]);
            let q = along(a.2, sub(b.2, a.2), if b.1 > a.1 { (want - a.1) / (b.1 - a.1) } else { 0. });
            let q = geo.onto_both(c.of, q).filter(|o| far(*o, q) < size.at(q) * 0.2).unwrap_or(q);
            p.add(q, Kind::Fixed, c.of.to_vec());
        }
    }
    Ok(())
}

/// Two directions square to this one.
fn frame(n: V) -> (V, V) {
    let k = (0..3).min_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(0);
    let mut e = [0.; 3];
    e[k] = 1.;
    let u = unit(cross(n, e)).unwrap_or([1., 0., 0.]);
    (u, cross(n, u))
}

fn on_faces(geo: &Geo, size: &Sizes, p: &mut Places, stop: &AtomicBool) -> Result<(), String> {
    let mut chance = Chance(0x9E37_79B9_7F4A_7C15);
    for patch in 0..geo.faces.len() as u32 {
        go_on(stop)?;
        let mut near = Near::default();
        let mut front: Vec<usize> = (0..p.at.len()).filter(|i| p.of[*i].contains(&patch)).collect();
        for i in &front {
            near.put(*i, p.at[*i], size.at(p.at[*i]));
        }
        if front.is_empty() {
            let Some(t) = geo.tri[patch as usize].iter().max_by(|a, b| geo.part.area[**a as usize].total_cmp(&geo.part.area[**b as usize])) else { continue };
            let q = geo.part.places(*t as usize)[0];
            let q = geo.onto(patch, q).unwrap_or(q);
            near.put(p.at.len(), q, size.at(q));
            front.push(p.add(q, Kind::Face, vec![patch]));
        }
        // From each place on to six and more around it, one size away: the rows begin along the edges.
        let mut i = 0;
        while i < front.len() {
            let from = p.at[front[i]];
            i += 1;
            let Some((_, t)) = geo.nearest(Some(patch), from) else { continue };
            let (u, w) = frame(geo.part.normal[t]);
            let h = size.at(from);
            let phase = chance.next();
            for k in 0..14 {
                let (s, c) = ((k as f64 * 0.618_034 + phase) * std::f64::consts::TAU).sin_cos();
                let long = h * if k < 8 { 1. } else { 1.35 };
                let q = [0, 1, 2].map(|x| from[x] + long * (c * u[x] + s * w[x]));
                let near_enough = APART * size.at(q);
                if near.any(q, near_enough * 0.8, &p.at, |_| true) {
                    continue;
                }
                let Some(q) = geo.onto(patch, q) else { continue };
                if near.any(q, near_enough, &p.at, |_| true) || !geo.within(patch, q, h * 0.02 + geo.part.size * 2e-5) {
                    continue;
                }
                near.put(p.at.len(), q, size.at(q));
                front.push(p.add(q, Kind::Face, vec![patch]));
                if p.at.len() > MOST {
                    return Err("the mesh of the surface gets too large.".into());
                }
            }
        }
    }
    Ok(())
}

fn in_room(geo: &Geo, size: &Sizes, p: &mut Places) -> Result<(), String> {
    let (all, _) = cubes(geo, size, MOST * 12).ok_or("the mesh gets too large.")?;
    let mut near = Near::default();
    for (i, q) in p.at.iter().enumerate() {
        near.put(i, *q, size.at(*q));
    }
    for (q, _) in all {
        let h = size.at(q);
        if near.any(q, h * APART, &p.at, |_| true) || !geo.inside(q) {
            continue;
        }
        near.put(p.at.len(), q, h);
        p.add(q, Kind::Room, vec![]);
        if p.at.len() > MOST {
            return Err("the mesh gets too large.".into());
        }
    }
    Ok(())
}

/// Between the places of the part and those of the grid that Delaunay works on.
struct Net {
    mid: V,
    by: f64,
}

impl Net {
    fn of(geo: &Geo) -> Net {
        let (lo, hi) = (geo.part.shape.low.map(f64::from), geo.part.shape.high.map(f64::from));
        let side = (0..3).map(|k| hi[k] - lo[k]).fold(0., f64::max);
        Net { mid: mid(lo, hi), by: (WIDE / 4) as f64 / (side / 2.) }
    }
    fn put(&self, p: V) -> [i64; 3] {
        [0, 1, 2].map(|k| ((p[k] - self.mid[k]) * self.by).round() as i64)
    }
}

struct Sorted {
    /// The tetrahedra in the part, by the numbers of the places.
    tets: Vec<[usize; 4]>,
    /// Sides of them on the surface whose corners share no patch.
    bad: Vec<[usize; 3]>,
}

/// Whether the four lie flat on one plane or one curve of the surface: such a one has no room of its own.
fn flat(p: &Places, t: [usize; 4]) -> bool {
    let one = p.of[t[0]].iter().any(|k| t.iter().all(|i| p.of[*i].contains(k)));
    one && shape(p.at[t[0]], p.at[t[1]], p.at[t[2]], p.at[t[3]]) < 0.02
}

struct Filled {
    cells: Cells,
    /// The place of each point of the cells, after the 8 of the box.
    names: Vec<usize>,
}

impl Filled {
    fn of(net: &Net, p: &Places) -> Filled {
        let mut order: Vec<(u64, usize)> = p.at.iter().enumerate().map(|(i, q)| {
            // Along a curve that fills the room, so that each place is near to the one before it.
            let g = net.put(*q).map(|v| ((v + WIDE / 4).max(0) >> 11) as u64);
            ((0..10).flat_map(|b| (0..3).map(move |k| (g[k] >> b & 1) << (3 * b + k))).fold(0, |m, v| m | v), i)
        }).collect();
        order.sort_unstable();
        let mut f = Filled { cells: Cells::new(), names: vec![] };
        for (_, i) in order {
            f.put(net, p, i);
        }
        f
    }
    fn put(&mut self, net: &Net, p: &Places, i: usize) -> bool {
        let new = matches!(self.cells.put(net.put(p.at[i])), Put::New(_));
        if new {
            self.names.push(i);
        }
        new
    }
    fn sort(&self, geo: &Geo, p: &Places) -> Sorted {
        let c = &self.cells;
        let named = |t: usize| c.tet[t].map(|i| self.names[i as usize - 8]);
        let keep: Vec<bool> = (0..c.tet.len()).map(|t| {
            if !c.alive(t) || c.outer(t) {
                return false;
            }
            let n = named(t);
            if flat(p, n) {
                return false;
            }
            geo.inside([0, 1, 2].map(|k| n.iter().map(|i| p.at[*i][k]).sum::<f64>() / 4.))
        }).collect();
        let (mut tets, mut bad) = (vec![], vec![]);
        for t in (0..c.tet.len()).filter(|t| keep[*t]) {
            let n = named(t);
            tets.push(n);
            for f in 0..4 {
                let o = c.by[t][f];
                if o != crate::delaunay::NONE && keep[o as usize] {
                    continue;
                }
                let s = [0, 1, 2].map(|k| n[SIDES[f][k]]);
                if !p.of[s[0]].iter().any(|k| p.of[s[1]].contains(k) && p.of[s[2]].contains(k)) {
                    bad.push(s);
                }
            }
        }
        Sorted { tets, bad }
    }
}

/// Adds places until the border of the tetrahedra lies on the faces of the part.
fn conform(geo: &Geo, size: &Sizes, net: &Net, p: &mut Places, stop: &AtomicBool) -> Result<Vec<[usize; 4]>, String> {
    let mut f = Filled::of(net, p);
    let start = p.at.len();
    for round in 0..40 {
        go_on(stop)?;
        let s = f.sort(geo, p);
        if s.tets.is_empty() {
            return Err("no element lies in the part.".into());
        }
        if s.bad.is_empty() {
            return Ok(s.tets);
        }
        if round == 39 || p.at.len() > start * 2 + 200 {
            break;
        }
        let mut near = Near::default();
        let mut put = 0;
        for b in s.bad {
            // Onto the surface under the middle of the side, or of one of its edges.
            let q = b.map(|i| p.at[i]);
            let spots = [[0, 1, 2].map(|k| (q[0][k] + q[1][k] + q[2][k]) / 3.), mid(q[0], q[1]), mid(q[1], q[2]), mid(q[2], q[0])];
            for m in spots {
                let Some((on, t)) = geo.nearest(None, m) else { continue };
                let patch = geo.patch[t];
                let mut on = geo.onto(patch, on).filter(|o| far(*o, on) < geo.part.size * 1e-3).unwrap_or(on);
                let h = size.at(on);
                let mut of = vec![patch];
                let mut kind = Kind::Face;
                // Near to an edge it goes onto the edge, and not beside it.
                if let Some((d, c, e)) = nearest_curve(geo, on).filter(|n| n.0 < h * 0.3) {
                    let e = geo.onto_both(geo.curves[c].of, e).filter(|o| far(*o, e) < d + h * 0.05).unwrap_or(e);
                    (on, of, kind) = (e, geo.curves[c].of.to_vec(), Kind::Fixed);
                }
                let least = 0.22 * h.min(far(q[0], q[1]).max(far(q[1], q[2])));
                if b.iter().any(|i| far(p.at[*i], on) < least) || near.any(on, least, &p.at, |_| true) || p.at.iter().enumerate().any(|(i, o)| far(*o, on) < least && p.kind[i] != Kind::Room) {
                    continue;
                }
                let i = p.add(on, kind, of);
                near.put(i, on, h);
                if f.put(net, p, i) {
                    put += 1;
                }
                break;
            }
        }
        if put == 0 {
            break;
        }
    }
    let left = f.sort(geo, p);
    Err(format!("the mesh does not close at {} places, the first near {}.", left.bad.len(), left.bad.first().map_or(String::new(), |b| crate::facets::told(p.at[b[0]]))))
}

fn nearest_curve(geo: &Geo, p: V) -> Option<(f64, usize, V)> {
    let mut best: Option<(f64, usize, V)> = None;
    for (c, k) in geo.curves.iter().enumerate() {
        let n = k.at.len();
        for i in 0..if k.ring { n } else { n - 1 } {
            let (a, b) = (k.at[i], k.at[(i + 1) % n]);
            let e = sub(b, a);
            let q = along(a, e, (dot(sub(p, a), e) / dot(e, e).max(1e-300)).clamp(0., 1.));
            let d = far(p, q);
            if best.is_none_or(|o| d < o.0) {
                best = Some((d, c, q));
            }
        }
    }
    best
}

/// Moves each place that may move toward the middle of what is around it.
fn even(geo: &Geo, p: &mut Places, tets: &[[usize; 4]]) {
    let mut sum = vec![([0.0f64; 3], 0.0f64); p.at.len()];
    let mut sides: HashMap<[usize; 3], [usize; 3]> = HashMap::new();
    for t in tets {
        let [a, b, c, d] = t.map(|i| p.at[i]);
        let v = six_rooms(a, b, c, d).abs();
        let m = [0, 1, 2].map(|k| (a[k] + b[k] + c[k] + d[k]) / 4.);
        for i in t.iter().filter(|i| p.kind[**i] == Kind::Room) {
            (0..3).for_each(|k| sum[*i].0[k] += v * m[k]);
            sum[*i].1 += v;
        }
        for f in SIDES {
            let s = [t[f[0]], t[f[1]], t[f[2]]];
            let mut key = s;
            key.sort_unstable();
            if sides.remove(&key).is_none() {
                sides.insert(key, s);
            }
        }
    }
    let mut sides: Vec<[usize; 3]> = sides.into_values().collect();
    // In one order, so that every run gives the same mesh.
    sides.sort_unstable();
    for s in &sides {
        let [a, b, c] = s.map(|i| p.at[i]);
        let n = cross(sub(b, a), sub(c, a));
        let w = dot(n, n).sqrt();
        for i in s.iter().filter(|i| p.kind[**i] == Kind::Face) {
            (0..3).for_each(|k| sum[*i].0[k] += w * (a[k] + b[k] + c[k]) / 3.);
            sum[*i].1 += w;
        }
    }
    for (i, (s, w)) in sum.into_iter().enumerate() {
        if w <= 0. {
            continue;
        }
        let to = s.map(|v| v / w);
        match p.kind[i] {
            Kind::Room if geo.inside(to) => p.at[i] = to,
            Kind::Face => {
                if let Some(q) = geo.onto(p.of[i][0], to).filter(|q| geo.within(p.of[i][0], *q, geo.part.size * 1e-3)) {
                    p.at[i] = q;
                }
            }
            _ => {}
        }
    }
}

/// The tetrahedra with what lies about each place, so that a few of them can be changed.
struct Work<'a, 'b> {
    geo: &'a Geo<'b>,
    p: &'a mut Places,
    tets: Vec<Option<[usize; 4]>>,
    on: Vec<Vec<u32>>,
}

impl Work<'_, '_> {
    fn q(&self, t: [usize; 4]) -> f64 {
        shape(self.p.at[t[0]], self.p.at[t[1]], self.p.at[t[2]], self.p.at[t[3]])
    }
    fn drop(&mut self, t: usize) {
        if let Some(n) = self.tets[t].take() {
            n.iter().for_each(|i| self.on[*i].retain(|x| *x as usize != t));
        }
    }
    fn add(&mut self, n: [usize; 4]) {
        n.iter().for_each(|i| self.on[*i].push(self.tets.len() as u32));
        self.tets.push(Some(n));
    }
    fn about(&self, all: &[usize]) -> Vec<usize> {
        self.on[all[0]].iter().map(|t| *t as usize).filter(|t| self.tets[*t].is_some_and(|n| all.iter().all(|i| n.contains(i)))).collect()
    }
    fn share(&self, all: &[usize]) -> Option<u32> {
        self.p.of[all[0]].iter().copied().find(|k| all.iter().all(|i| self.p.of[*i].contains(k)))
    }

    /// What goes round an edge, in order: the points, and whether the ring is closed. None when it is no plain ring.
    fn ring(&self, a: usize, b: usize, about: &[usize]) -> Option<(Vec<usize>, bool)> {
        let mut next: Vec<(usize, usize)> = vec![];
        for t in about {
            let n = self.tets[*t]?;
            let mut o = n.iter().copied().filter(|i| *i != a && *i != b);
            let (c, d) = (o.next()?, o.next()?);
            // So that a, b, c, d has room above 0. The sign comes from the order in the tetrahedron.
            let place = |x: usize| n.iter().position(|i| *i == x).unwrap_or(0);
            let s = [place(a), place(b), place(c), place(d)];
            let turns = (0..4).flat_map(|i| (i + 1..4).map(move |k| (i, k))).filter(|(i, k)| s[*i] > s[*k]).count();
            next.push(if turns % 2 == 0 { (c, d) } else { (d, c) });
        }
        let start = next.iter().map(|x| x.0).find(|x| !next.iter().any(|y| y.1 == *x));
        let mut line = vec![start.unwrap_or(next.first()?.0)];
        while let Some(n) = next.iter().find(|x| Some(&x.0) == line.last()) {
            if n.1 == line[0] {
                return (start.is_none() && line.len() == next.len()).then_some((line, true));
            }
            if line.len() > next.len() {
                return None;
            }
            line.push(n.1);
        }
        (line.len() == next.len() + 1).then_some((line, false))
    }

    /// Takes the edge out and fills the hole round it anew, when the worst that comes is better than the worst that was.
    fn turn(&mut self, a: usize, b: usize) -> bool {
        let about = self.about(&[a, b]);
        if about.is_empty() || about.len() > 9 {
            return false;
        }
        let Some((ring, closed)) = self.ring(a, b, &about) else { return false };
        let n = ring.len();
        if n < 2 {
            return false;
        }
        if !closed {
            // On the surface: the two faces beside it have to be of one patch, and the edge no edge of the part.
            let ends = [a, b, ring[0], ring[n - 1]];
            if self.share(&ends).is_none() || (self.p.kind[a] == Kind::Fixed && self.p.kind[b] == Kind::Fixed && self.p.of[a].iter().filter(|k| self.p.of[b].contains(k)).count() > 1) {
                return false;
            }
            // The new edge between its ends must not be on the surface already.
            let across = self.about(&[ring[0], ring[n - 1]]);
            if !across.is_empty() && !matches!(self.ring(ring[0], ring[n - 1], &across), Some((_, true))) {
                return false;
            }
        }
        let was = about.iter().filter_map(|t| self.tets[*t]).map(|t| self.q(t)).fold(f64::MAX, f64::min);
        if n == 2 {
            // One flat tetrahedron on the surface: without it the surface goes the other way over the same four.
            if closed || was > 0.12 {
                return false;
            }
            self.drop(about[0]);
            return true;
        }
        // The best way to cut the ring into triangles, from the short pieces of it to the long ones.
        let mut best = vec![vec![(f64::MAX, 0usize); n]; n];
        for wide in 2..n {
            for i in 0..n - wide {
                let j = i + wide;
                let mut top = (f64::MIN, 0);
                for k in i + 1..j {
                    let (x, y, z) = (ring[i], ring[k], ring[j]);
                    let q = self.q([x, y, z, b]).min(self.q([x, z, y, a])).min(best[i][k].0).min(best[k][j].0);
                    if q > top.0 {
                        top = (q, k);
                    }
                }
                best[i][j] = top;
            }
        }
        if best[0][n - 1].0 <= was + 1e-4 {
            return false;
        }
        about.iter().for_each(|t| self.drop(*t));
        let mut todo = vec![(0, n - 1)];
        while let Some((i, j)) = todo.pop() {
            if j < i + 2 {
                continue;
            }
            let k = best[i][j].1;
            self.add([ring[i], ring[k], ring[j], b]);
            self.add([ring[i], ring[j], ring[k], a]);
            todo.extend([(i, k), (k, j)]);
        }
        true
    }

    /// Two that share a face become three round the line between their far points.
    fn split(&mut self, t: usize) -> bool {
        let Some(n) = self.tets[t] else { return false };
        for f in 0..4 {
            let s = [n[SIDES[f][0]], n[SIDES[f][1]], n[SIDES[f][2]]];
            let Some(o) = self.about(&s).into_iter().find(|o| *o != t) else { continue };
            let Some(m) = self.tets[o] else { continue };
            let Some(e) = m.iter().copied().find(|i| !s.contains(i)) else { continue };
            let was = self.q(n).min(self.q(m));
            // The side looks from n[f] to e, so round the line from n[f] to e it goes against the clock.
            let new = [[n[f], e, s[0], s[1]], [n[f], e, s[1], s[2]], [n[f], e, s[2], s[0]]];
            if new.iter().map(|x| self.q(*x)).fold(f64::MAX, f64::min) > was + 1e-4 {
                self.drop(t);
                self.drop(o);
                new.into_iter().for_each(|x| self.add(x));
                return true;
            }
        }
        false
    }

    /// Moves one place to where the worst of those about it is best.
    fn shift(&mut self, i: usize, chance: &mut Chance) -> bool {
        if self.p.kind[i] == Kind::Fixed || self.on[i].is_empty() {
            return false;
        }
        let mine: Vec<[usize; 4]> = self.on[i].iter().filter_map(|t| self.tets[*t as usize]).collect();
        let was = self.p.at[i];
        let worst = |w: &Work, at: V| mine.iter().map(|t| { let c = t.map(|k| if k == i { at } else { w.p.at[k] }); shape(c[0], c[1], c[2], c[3]) }).fold(f64::MAX, f64::min);
        let mut best = (worst(self, was), was);
        let first = best.0;
        let near = mine.iter().flatten().filter(|k| **k != i).map(|k| far(self.p.at[*k], was)).fold(f64::MAX, f64::min);
        let mut step = near * 0.35;
        for _ in 0..5 {
            for _ in 0..8 {
                let d = [0, 1, 2].map(|_| (chance.next() * 2. - 1.) * step);
                let to = [0, 1, 2].map(|k| best.1[k] + d[k]);
                let to = if self.p.kind[i] == Kind::Face { match self.geo.onto(self.p.of[i][0], to) { Some(q) => q, None => continue } } else { to };
                let q = worst(self, to);
                if q > best.0 {
                    best = (q, to);
                }
            }
            step *= 0.55;
        }
        if best.0 <= first + 1e-4 || (self.p.kind[i] == Kind::Face && !self.geo.within(self.p.of[i][0], best.1, self.geo.part.size * 1e-3)) {
            return false;
        }
        self.p.at[i] = best.1;
        true
    }

    /// Betters the worst ones until all are good enough or nothing helps any more.
    fn better(&mut self, stop: &AtomicBool) -> Result<(), String> {
        let mut chance = Chance(0x2545_F491_4F6C_DD1D);
        for round in 0..14 {
            go_on(stop)?;
            let good = if round < 4 { 0.35 } else { 0.25 };
            let mut poor: Vec<(f64, usize)> = self.tets.iter().enumerate().filter_map(|(t, n)| n.map(|n| (self.q(n), t))).filter(|x| x.0 < good).collect();
            if poor.is_empty() && round >= 4 {
                break;
            }
            poor.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut done = 0;
            for (_, t) in poor {
                let Some(n) = self.tets[t] else { continue };
                if self.q(n) >= good {
                    continue;
                }
                let helped = EDGES.iter().any(|(a, b)| self.turn(n[*a], n[*b])) || self.split(t) || {
                    let mut any = false;
                    for i in n {
                        any |= self.shift(i, &mut chance);
                    }
                    any
                };
                done += usize::from(helped);
            }
            if done == 0 && round >= 4 {
                break;
            }
        }
        Ok(())
    }
}

/// How much room a place in an element of 10 nodes stands for, as a multiple of the element's own: 0 or less where it is folded.
fn stretch(at: &[V; 10], p: V) -> f64 {
    let l = [1. - p[0] - p[1] - p[2], p[0], p[1], p[2]];
    const D: [V; 4] = [[-1., -1., -1.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let mut j = [[0.0f64; 3]; 3];
    let mut add = |g: V, q: V| (0..3).for_each(|i| (0..3).for_each(|k| j[i][k] += g[i] * q[k]));
    for i in 0..4 {
        add(D[i].map(|d| (4. * l[i] - 1.) * d), at[i]);
    }
    for (n, (a, b)) in EDGES.iter().enumerate() {
        add([0, 1, 2].map(|k| 4. * (l[*a] * D[*b][k] + l[*b] * D[*a][k])), at[4 + n]);
    }
    dot(j[0], cross(j[1], j[2]))
}

/// The corners, the middles of the edges, and the places where the stiffness is summed.
fn looks() -> Vec<V> {
    let c = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let (a, b) = (0.585_410_196_624_968_5, 0.138_196_601_125_010_5);
    let mut v = c.to_vec();
    v.extend(EDGES.map(|(i, k)| mid(c[i], c[k])));
    v.extend([[b, b, b], [a, b, b], [b, a, b], [b, b, a]]);
    v
}

/// The mesh of the part with these sizes.
pub fn mesh(geo: &Geo, size: &Sizes, stop: &AtomicBool) -> Result<Tets, String> {
    let mut p = Places { at: vec![], kind: vec![], of: vec![] };
    on_curves(geo, size, &mut p)?;
    on_faces(geo, size, &mut p, stop)?;
    in_room(geo, size, &mut p)?;
    let net = Net::of(geo);
    let mut tets = conform(geo, size, &net, &mut p, stop)?;
    for _ in 0..3 {
        // Evened out it may not close any more: then the one before is taken.
        let before = Places { at: p.at.clone(), kind: p.kind.clone(), of: p.of.clone() };
        even(geo, &mut p, &tets);
        match conform(geo, size, &net, &mut p, stop) {
            Ok(t) => tets = t,
            Err(e) if e == STOPPED => return Err(e),
            Err(_) => {
                p = before;
                break;
            }
        }
    }
    let mut on = vec![vec![]; p.at.len()];
    for (t, n) in tets.iter().enumerate() {
        n.iter().for_each(|i| on[*i].push(t as u32));
    }
    let mut w = Work { geo, p: &mut p, tets: tets.into_iter().map(Some).collect(), on };
    w.better(stop)?;
    let tets: Vec<[usize; 4]> = w.tets.iter().flatten().copied().collect();
    let at = p.at;
    finish(geo, size, at, &tets)
}

/// The middle nodes, on the true surface, and what the mesh has to show before it is used.
fn finish(geo: &Geo, size: &Sizes, corners: Vec<V>, tets: &[[usize; 4]]) -> Result<Tets, String> {
    // Only the places that an element uses, near ones with near numbers.
    let mut number: HashMap<usize, usize> = HashMap::new();
    let mut at: Vec<V> = vec![];
    let mut order: Vec<usize> = (0..tets.len()).collect();
    let low = geo.part.shape.low.map(f64::from);
    let cell = size.top * 2.;
    let key = |t: usize| { let c = [0, 1, 2].map(|k| tets[t].iter().map(|i| corners[*i][k]).sum::<f64>() / 4.); [0, 1, 2].map(|k| ((c[k] - low[k]) / cell) as i64) };
    order.sort_by_cached_key(|t| key(*t));
    let mut middle: HashMap<(usize, usize), usize> = HashMap::new();
    let mut elements: Vec<[usize; 10]> = Vec::with_capacity(tets.len());
    let mut worst = 1.0f64;
    for t in order {
        let n = tets[t];
        let mut e = [0usize; 10];
        for k in 0..4 {
            e[k] = *number.entry(n[k]).or_insert_with(|| {
                at.push(corners[n[k]]);
                at.len() - 1
            });
        }
        let q = shape(at[e[0]], at[e[1]], at[e[2]], at[e[3]]);
        worst = worst.min(q);
        for (k, (a, b)) in EDGES.iter().enumerate() {
            let (a, b) = (e[*a].min(e[*b]), e[*a].max(e[*b]));
            e[4 + k] = *middle.entry((a, b)).or_insert_with(|| {
                at.push(mid(at[a], at[b]));
                at.len() - 1
            });
        }
        elements.push(e);
    }
    if worst < 0.02 {
        return Err(format!("some elements of the mesh are nearly flat (shape {worst:.4}), and a stress from them would be wrong."));
    }
    // The sides that only one element has.
    let mut seen: HashMap<[usize; 3], Option<[usize; 6]>> = HashMap::new();
    for e in &elements {
        for f in SIDES {
            let n = f.map(|i| e[i]);
            let mut k = [n[0], n[1], n[2]];
            k.sort_unstable();
            seen.entry(k).and_modify(|x| *x = None).or_insert(Some(n));
        }
    }
    let mut sides: Vec<[usize; 6]> = seen.into_values().flatten().collect();
    sides.sort_unstable();
    // Each side belongs to the patch under its middle: a corner alone may be on many.
    let mut skin = vec![];
    let mut meets: HashMap<usize, Vec<u32>> = HashMap::new();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    for s in &sides {
        let m = [0, 1, 2].map(|k| (at[s[0]][k] + at[s[1]][k] + at[s[2]][k]) / 3.);
        let way = unit(cross(sub(at[s[1]], at[s[0]]), sub(at[s[2]], at[s[0]]))).unwrap_or([0.; 3]);
        let Some((_, t)) = geo.nearest(None, m).map(|(q, t)| {
            // In an inner corner the other wall may be as near: the one that looks the same way is meant.
            if dot(geo.part.normal[t], way) > 0.5 { return (q, t) }
            geo.part.shape.beside[t].iter().filter(|g| **g != quarter_solid::NONE).map(|g| *g as usize).find(|g| dot(geo.part.normal[*g], way) > 0.5 && far(m, crate::facets::closest(m, geo.part.tri[*g])) < size.top * 0.2).map_or((q, t), |g| (q, g))
        }) else { return Err("the surface of the mesh is not that of the part.".into()) };
        skin.push(Side { nodes: *s, face: geo.of[t] });
        for k in 3..6 {
            let on = meets.entry(s[k]).or_default();
            if !on.contains(&geo.patch[t]) {
                on.push(geo.patch[t]);
            }
            let (a, b) = (s[k - 3], s[(k - 2) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    if edges.values().any(|n| *n != 2) {
        return Err("the surface of the mesh is not closed.".into());
    }
    let flat: HashMap<usize, V> = meets.iter().map(|(m, _)| (*m, at[*m])).collect();
    let mut bent: HashSet<usize> = HashSet::new();
    for (m, on) in &meets {
        let q = match on[..] { [a] => geo.onto(a, at[*m]), [a, b] => geo.onto_both([a, b], at[*m]), _ => None };
        // Farther than a part of the element it is another surface that was found.
        if let Some(q) = q.filter(|q| far(*q, at[*m]) < size.at(at[*m]) * 0.35) {
            if far(q, at[*m]) > geo.part.size * 1e-9 {
                bent.insert(*m);
            }
            at[*m] = q;
        }
    }
    let looks = looks();
    let mut straight: HashSet<usize> = HashSet::new();
    for step in 0..6 {
        let mut back: HashSet<usize> = HashSet::new();
        for e in elements.iter().filter(|e| e[4..].iter().any(|m| bent.contains(m))) {
            let c = e.map(|i| at[i]);
            let own = six_rooms(c[0], c[1], c[2], c[3]);
            if looks.iter().any(|p| stretch(&c, *p) < own * 0.15) {
                back.extend(e[4..].iter().copied().filter(|m| bent.contains(m)));
            }
        }
        if back.is_empty() {
            break;
        }
        for m in back {
            straight.insert(m);
            let line = flat[&m];
            at[m] = if step == 5 { line } else { mid(at[m], line) };
        }
    }
    // The room, by the places where the stiffness is summed: exact enough to tell one part from another.
    let mut room = 0.;
    for e in &elements {
        let c = e.map(|i| at[i]);
        for p in &looks[10..] {
            let v = stretch(&c, *p);
            if v <= 0. {
                return Err("an element of the mesh is folded.".into());
            }
            room += v / 24.;
        }
    }
    let room = room / geo.room;
    if (room - 1.).abs() > 0.01 {
        return Err(format!("the mesh has {:.1} percent of the room of the part, so it is not that part.", room * 100.));
    }
    let mut covered = vec![0.0f64; geo.faces.len()];
    for s in &skin {
        let c = s.nodes.map(|i| at[i]);
        let patch = geo.faces.iter().position(|f| f.contains(&s.face)).unwrap_or(0);
        covered[patch] += crate::solidmesh::face(&c, false).0.iter().sum::<f64>();
    }
    let whole: f64 = geo.part.area.iter().sum();
    for (k, a) in covered.iter().enumerate() {
        let own: f64 = geo.tri[k].iter().map(|t| geo.part.area[*t as usize]).sum();
        if (a - own).abs() > own * 0.03 + whole * 2e-3 {
            return Err(format!("the mesh covers {a:.2} mm² of a face of {own:.2} mm², near {}.", crate::facets::told(geo.part.places(geo.tri[k][0] as usize)[0])));
        }
    }
    Ok(Tets { at, elements, skin, worst, straight: straight.len(), room })
}
