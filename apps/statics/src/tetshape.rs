//! What the mesher (`tetmesh`) knows of a part: its faces as true planes, cylinders and cones, the edges between them as curves, which side of the
//! surface a place is on, how thick the walls are, and from all that how small the mesh has to be where.

use std::collections::HashMap;

use quarter_solid::{Hole, NONE};

use crate::faces::{Face, Found};
use crate::facets::{along, closest, cross, dot, sub, unit, Part, V};

/// Two faces that a mesh may run over without an edge between them meet at less than this: the cosine of 30 degrees.
const SMOOTH: f64 = 0.866;

pub fn far(a: V, b: V) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

pub fn mid(a: V, b: V) -> V {
    [0, 1, 2].map(|k| (a[k] + b[k]) / 2.)
}

/// The true shape under the triangles of a face.
#[derive(Clone, Copy, Debug)]
enum Form {
    Plane(V, V),
    /// A place on the axis, its direction, the radius.
    Round(V, V, f64),
    /// The same axis with the place along it where the radius is the third number, and how much it grows along the axis.
    Cone(V, V, f64, f64),
    /// Only the triangles are known.
    Open,
}

impl Form {
    fn onto(&self, p: V) -> Option<V> {
        match self {
            Form::Plane(at, n) => Some(along(p, *n, -dot(sub(p, *at), *n))),
            Form::Round(at, d, r) => {
                let u = dot(sub(p, *at), *d);
                let axis = along(*at, *d, u);
                unit(sub(p, axis)).map(|o| along(axis, o, *r))
            }
            Form::Cone(at, d, r, grows) => {
                let u = dot(sub(p, *at), *d);
                let axis = along(*at, *d, u);
                let out = sub(p, axis);
                let o = unit(out)?;
                // In the half plane through the axis: straight onto the line.
                let (q, wide) = (dot(out, o), (1. + grows * grows).sqrt());
                let off = (q - (r + grows * u)) / wide;
                Some(along(along(p, o, -off / wide), *d, off * grows / wide))
            }
            Form::Open => None,
        }
    }
}

/// An edge of the part, from corner to corner or in a ring.
pub struct Curve {
    pub at: Vec<V>,
    pub ring: bool,
    /// The patches on both sides.
    pub of: [u32; 2],
    /// The material goes round it by more than 210 degrees: stress has no end there.
    pub inner: bool,
}

pub struct Geo<'a> {
    pub part: &'a Part,
    form: Vec<Form>,
    /// For each triangle its face by its number in `found`, and its patch: faces that a mesh runs over without an edge are one.
    pub of: Vec<u32>,
    pub patch: Vec<u32>,
    /// The faces of each patch, and its triangles.
    pub faces: Vec<Vec<u32>>,
    pub tri: Vec<Vec<u32>>,
    pub curves: Vec<Curve>,
    /// The corners, each with its patches.
    pub corners: Vec<(V, Vec<u32>)>,
    low: V,
    cell: f64,
    grid: HashMap<[i32; 3], Vec<u32>>,
    /// Triangles over each place of a net in x and y.
    net: Vec<Vec<u32>>,
    pub room: f64,
    /// Where a small size is needed, the size there, and how far around that place it reaches.
    needs: Vec<Need>,
    /// Places on the narrow faces that the mesh runs over.
    pub over: Vec<V>,
    walls: Vec<(V, f64)>,
    /// Faces that are held, by their numbers.
    calm: Vec<u32>,
}

struct Need {
    at: V,
    /// For a round face its direction, radius and half its length.
    round: Option<(V, f64, f64)>,
    size: f64,
    /// It follows from the thickness of a wall, and not from a curve.
    wall: bool,
}

const NET: usize = 96;

fn root(of: &mut [u32], mut i: u32) -> u32 {
    while of[i as usize] != i {
        of[i as usize] = of[of[i as usize] as usize];
        i = of[i as usize];
    }
    i
}

impl<'a> Geo<'a> {
    pub fn new(part: &'a Part, found: &[Found], holes: &[Hole], calm: Vec<u32>) -> Result<Geo<'a>, String> {
        let n = part.tri.len();
        let mut of = vec![NONE; n];
        for (k, f) in found.iter().enumerate() {
            f.tri.iter().for_each(|t| of[*t] = k as u32);
        }
        // A triangle without area has no face of its own: it goes to one beside it.
        for _ in 0..8 {
            for t in 0..n {
                if of[t] == NONE {
                    if let Some(g) = part.shape.beside[t].iter().find(|g| **g != NONE && of[**g as usize] != NONE) {
                        of[t] = of[*g as usize];
                    }
                }
            }
        }
        if of.contains(&NONE) {
            return Err("some faces of the part have no area, so no mesh is made of it.".into());
        }
        let form: Vec<Form> = found.iter().map(|f| match &f.face {
            Face::Flat { .. } | Face::Slant { .. } => f.tri.iter().max_by(|a, b| part.area[**a].total_cmp(&part.area[**b])).map_or(Form::Open, |t| Form::Plane(part.tri[*t][0], part.normal[*t])),
            Face::Hole(h) => holes.get(*h).map_or(Form::Open, |h| Form::Round(h.at, h.along, h.across / 2.)),
            Face::Round { axis, at, across, .. } => { let mut d = [0.; 3]; d[*axis] = 1.; Form::Round(*at, d, across / 2.) }
            Face::Cone { axis, at, ends } => {
                let mut d = [0.; 3];
                d[*axis] = 1.;
                let [a, b] = ends;
                let mut base = *at;
                base[*axis] = a.0;
                Form::Cone(base, d, a.1 / 2., (b.1 - a.1) / 2. / (b.0 - a.0))
            }
            Face::Open => Form::Open,
        }).collect();
        // A form that its own triangles do not stand on is no form: a fit that was poor, or a hole that took something in that is not of it.
        let near = part.size * 3e-5 + 2e-3;
        let mut form = form;
        for (k, f) in found.iter().enumerate() {
            let off = f.tri.iter().flat_map(|t| part.tri[*t]).map(|p| form[k].onto(p).map_or(0., |q| far(p, q))).fold(0., f64::max);
            if off > near.max(match form[k] { Form::Round(_, _, r) => r * 2e-3, _ => 0. }) {
                form[k] = Form::Open;
            }
        }
        let mut geo = Geo { part, form, patch: vec![], of, faces: vec![], tri: vec![], curves: vec![], corners: vec![], low: part.shape.low.map(f64::from), cell: part.size / 48., grid: HashMap::new(), net: vec![vec![]; NET * NET], room: part.tri.iter().map(|t| dot(t[0], cross(t[1], t[2]))).sum::<f64>() / 6., needs: vec![], over: vec![], walls: Geo::looked_through(part), calm };
        if geo.room <= 0. {
            return Err("the part has no room inside it.".into());
        }
        for (i, t) in part.tri.iter().enumerate() {
            let (lo, hi) = (geo.cell_of([0, 1, 2].map(|k| t[0][k].min(t[1][k]).min(t[2][k]))), geo.cell_of([0, 1, 2].map(|k| t[0][k].max(t[1][k]).max(t[2][k]))));
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        // Only the cells that it comes near to: a large triangle that leans would fill them all.
                        let c = [x, y, z];
                        let m = [0, 1, 2].map(|k| geo.low[k] + (f64::from(c[k]) + 0.5) * geo.cell);
                        if far(m, closest(m, *t)) <= geo.cell * 0.9 {
                            geo.grid.entry(c).or_default().push(i as u32);
                        }
                    }
                }
            }
            let (a, b) = (geo.net_of([t[0][0].min(t[1][0]).min(t[2][0]), t[0][1].min(t[1][1]).min(t[2][1])]), geo.net_of([t[0][0].max(t[1][0]).max(t[2][0]), t[0][1].max(t[1][1]).max(t[2][1])]));
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    geo.net[x * NET + y].push(i as u32);
                }
            }
        }
        geo.patches(found, 0.);
        geo.edges()?;
        geo.sizes(found);
        Ok(geo)
    }

    fn cell_of(&self, p: V) -> [i32; 3] {
        [0, 1, 2].map(|k| ((p[k] - self.low[k]) / self.cell).floor() as i32)
    }

    fn net_of(&self, p: [f64; 2]) -> [usize; 2] {
        [0, 1].map(|k| {
            let wide = (f64::from(self.part.shape.high[k]) - self.low[k]).max(1e-9);
            (((p[k] - self.low[k]) / wide * NET as f64).floor().max(0.) as usize).min(NET - 1)
        })
    }

    /// Which faces are one patch. A strip that is narrower than `least` goes with a face beside it, so that the mesh runs over it.
    fn patches(&mut self, found: &[Found], least: f64) {
        let p = self.part;
        let named = |k: u32| !matches!(found[k as usize].face, Face::Open);
        let mut up: Vec<u32> = (0..found.len() as u32).collect();
        let mut rim = vec![0.0f64; found.len()];
        let mut meets: HashMap<(u32, u32), (f64, f64)> = HashMap::new();
        for (a, b, x, y) in p.edges() {
            let (i, k) = (self.of[a], self.of[b]);
            if i == k {
                continue;
            }
            let (long, turn) = (far(x, y), dot(p.normal[a], p.normal[b]));
            rim[i as usize] += long;
            rim[k as usize] += long;
            let e = meets.entry((i.min(k), i.max(k))).or_insert((0., 1.));
            e.0 += long;
            e.1 = e.1.min(turn);
        }
        for ((i, k), (_, turn)) in &meets {
            // Two pieces of one plane are one too.
            if (!(named(*i) && named(*k)) && *turn > SMOOTH) || *turn > 0.999_999 {
                let (a, b) = (root(&mut up, *i), root(&mut up, *k));
                up[a.max(b) as usize] = a.min(b);
            }
        }
        if least > 0. {
            let area: Vec<f64> = found.iter().map(|f| f.tri.iter().map(|t| p.area[*t]).sum()).collect();
            for k in 0..found.len() {
                if rim[k] > 0. && 2. * area[k] / rim[k] < least {
                    // The one that it meets longest and bends to least.
                    let best = meets.iter().filter(|m| m.0.0 == k as u32 || m.0.1 == k as u32).max_by(|a, b| (a.1.0 * (1.1 + a.1.1)).total_cmp(&(b.1.0 * (1.1 + b.1.1))).then(b.0.cmp(a.0)));
                    if let Some(((i, j), _)) = best {
                        let (a, b) = (root(&mut up, *i), root(&mut up, *j));
                        up[a.max(b) as usize] = a.min(b);
                    }
                }
            }
        }
        let mut number: HashMap<u32, u32> = HashMap::new();
        self.faces.clear();
        let to: Vec<u32> = (0..found.len() as u32).map(|k| {
            let r = root(&mut up, k);
            let next = number.len() as u32;
            let id = *number.entry(r).or_insert(next);
            if id as usize == self.faces.len() {
                self.faces.push(vec![]);
            }
            self.faces[id as usize].push(k);
            id
        }).collect();
        self.patch = self.of.iter().map(|k| to[*k as usize]).collect();
        self.tri = vec![vec![]; self.faces.len()];
        for (t, k) in self.patch.iter().enumerate() {
            self.tri[*k as usize].push(t as u32);
        }
    }

    /// Strips narrower than this are run over by the mesh. How many patches went.
    pub fn plain(&mut self, found: &[Found], least: f64) -> Result<usize, String> {
        self.patches(found, 0.);
        let before = self.faces.len();
        self.patches(found, least);
        self.edges()?;
        let mut over: Vec<V> = vec![];
        for f in found.iter().filter(|f| self.wide(f) < least) {
            for t in &f.tri {
                for q in self.part.places(*t) {
                    if over.len() < 2000 && over.iter().all(|o| far(*o, q) > least) {
                        over.push(q);
                    }
                }
            }
        }
        self.sizes(found);
        // What is run over asks for nothing.
        self.needs.retain(|n| n.wall || n.round.is_some() || over.iter().all(|o| far(*o, n.at) > least));
        self.over = over;
        Ok(before - self.faces.len())
    }

    /// How wide a face is: twice its area over the length round it, which is right for a strip.
    fn wide(&self, f: &Found) -> f64 {
        let p = self.part;
        let own = self.of[f.tri.first().copied().unwrap_or(0)];
        let (mut area, mut rim) = (0., 0.);
        for t in &f.tri {
            area += p.area[*t];
            for k in 0..3 {
                let g = p.shape.beside[*t][k];
                if g == NONE || self.of[g as usize] != own {
                    rim += far(p.tri[*t][k], p.tri[*t][(k + 1) % 3]);
                }
            }
        }
        if rim > 0. { 2. * area / rim } else { f64::MAX }
    }

    /// The curves between patches, and the corners where they end.
    fn edges(&mut self) -> Result<(), String> {
        let p = self.part;
        let faces = &p.shape.model.faces;
        struct Bit {
            ends: [u32; 2],
            of: [u32; 2],
            inner: bool,
        }
        let mut bits: Vec<Bit> = vec![];
        for (i, b) in p.shape.beside.iter().enumerate() {
            for k in 0..3 {
                let j = b[k];
                if j == NONE || (j as usize) < i || self.patch[i] == self.patch[j as usize] {
                    continue;
                }
                let j = j as usize;
                let (x, y) = (self.patch[i], self.patch[j]);
                let inner = dot(p.normal[i], p.normal[j]) < SMOOTH && p.inner(i, j, p.tri[i][k]);
                bits.push(Bit { ends: [faces[i][k], faces[i][(k + 1) % 3]], of: [x.min(y), x.max(y)], inner });
            }
        }
        let mut at: HashMap<u32, Vec<usize>> = HashMap::new();
        for (n, b) in bits.iter().enumerate() {
            b.ends.iter().for_each(|e| at.entry(*e).or_default().push(n));
        }
        let place = |v: u32| p.shape.model.points[v as usize].map(f64::from);
        let other = |n: usize, v: u32| if bits[n].ends[0] == v { bits[n].ends[1] } else { bits[n].ends[0] };
        let corner = |v: u32| {
            let on = &at[&v];
            let [a, b] = on[..] else { return true };
            if bits[a].of != bits[b].of {
                return true;
            }
            let (x, y) = (unit(sub(place(v), place(other(a, v)))), unit(sub(place(other(b, v)), place(v))));
            match (x, y) { (Some(x), Some(y)) => dot(x, y) < 0.8, _ => false }
        };
        let mut ends: Vec<u32> = at.keys().copied().filter(|v| corner(*v)).collect();
        ends.sort_unstable();
        let is_end: std::collections::HashSet<u32> = ends.iter().copied().collect();
        self.corners = ends.iter().map(|v| {
            let mut of: Vec<u32> = at[v].iter().flat_map(|n| bits[*n].of).collect();
            of.sort_unstable();
            of.dedup();
            (place(*v), of)
        }).collect();
        let mut used = vec![false; bits.len()];
        let mut curves = vec![];
        let mut walk = |from: u32, first: usize, used: &mut Vec<bool>| {
            let (mut v, mut n) = (from, first);
            let mut line = vec![place(from)];
            loop {
                used[n] = true;
                v = other(n, v);
                if v == from && !is_end.contains(&v) {
                    curves.push(Curve { at: line, ring: true, of: bits[first].of, inner: bits[first].inner });
                    return;
                }
                line.push(place(v));
                if is_end.contains(&v) {
                    break;
                }
                match at[&v].iter().find(|m| !used[**m]) {
                    Some(m) => n = *m,
                    None => break,
                }
            }
            curves.push(Curve { at: line, ring: false, of: bits[first].of, inner: bits[first].inner });
        };
        for v in &ends {
            for n in &at[v] {
                if !used[*n] {
                    walk(*v, *n, &mut used);
                }
            }
        }
        for n in 0..bits.len() {
            if !used[n] {
                walk(bits[n].ends[0], n, &mut used);
            }
        }
        self.curves = curves;
        if self.curves.len() > 4000 {
            return Err(format!("the part has {} edges, more than are meshed here.", self.curves.len()));
        }
        Ok(())
    }

    /// The nearest place on the triangles of this patch (of any with None), with its triangle.
    pub fn nearest(&self, patch: Option<u32>, p: V) -> Option<(V, usize)> {
        let c = self.cell_of(p);
        let mut best: Option<(f64, V, usize)> = None;
        for ring in 0..120i32 {
            for x in -ring..=ring {
                for y in -ring..=ring {
                    let step = if x.abs() == ring || y.abs() == ring || ring == 0 { 1 } else { 2 * ring };
                    let mut z = -ring;
                    while z <= ring {
                        if let Some(all) = self.grid.get(&[c[0] + x, c[1] + y, c[2] + z]) {
                            for t in all.iter().filter(|t| patch.is_none_or(|k| self.patch[**t as usize] == k)) {
                                let q = closest(p, self.part.tri[*t as usize]);
                                let d = far(p, q);
                                if best.is_none_or(|b| d < b.0) {
                                    best = Some((d, q, *t as usize));
                                }
                            }
                        }
                        z += step.max(1);
                    }
                }
            }
            if best.is_some_and(|b| b.0 <= f64::from(ring) * self.cell) {
                break;
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The place on the true surface of a patch, with the direction out of the material there.
    pub fn onto(&self, patch: u32, p: V) -> Option<V> {
        if let [one] = self.faces[patch as usize][..] {
            if let Some(q) = self.form[one as usize].onto(p) {
                return Some(q);
            }
        }
        let (q, t) = self.nearest(Some(patch), p)?;
        // On the form of that face, when it is not far from the triangle: past the rim of a face its form goes on, and the face does not.
        let on = self.form[self.of[t] as usize].onto(q);
        Some(on.filter(|o| far(*o, q) < self.cell * 0.05).unwrap_or(q))
    }

    /// The place on both patches of an edge.
    pub fn onto_both(&self, of: [u32; 2], p: V) -> Option<V> {
        let mut q = p;
        for _ in 0..12 {
            let a = self.onto(of[0], q)?;
            let b = self.onto(of[1], a)?;
            let step = far(b, q);
            q = b;
            if step < self.part.size * 1e-9 {
                break;
            }
        }
        Some(q)
    }

    /// Whether a place that was put onto the form of a patch lies on its triangles too, and not past its rim.
    pub fn within(&self, patch: u32, p: V, tol: f64) -> bool {
        self.nearest(Some(patch), p).is_some_and(|(q, _)| far(p, q) <= tol)
    }

    pub fn inside(&self, p: V) -> bool {
        let mut votes = 0i32;
        for k in 1..8 {
            let (x, y) = (p[0] + self.part.size * 1.3e-6 * f64::from(k), p[1] + self.part.size * 0.71e-6 * f64::from(k));
            let c = self.net_of([x, y]);
            let (mut under, mut all) = (0, 0);
            for t in &self.net[c[0] * NET + c[1]] {
                let [a, b, d] = self.part.tri[*t as usize];
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - a[0], d[1] - a[1]]);
                let det = u[0] * v[1] - u[1] * v[0];
                if det.abs() < 1e-14 {
                    continue;
                }
                let (dx, dy) = (x - a[0], y - a[1]);
                let (s, r) = ((dx * v[1] - dy * v[0]) / det, (u[0] * dy - u[1] * dx) / det);
                if s >= 0. && r >= 0. && s + r <= 1. {
                    all += 1;
                    under += i32::from(a[2] + s * (b[2] - a[2]) + r * (d[2] - a[2]) < p[2]);
                }
            }
            // A line that meets an edge counts both triangles beside it or none: then another one is asked.
            if all % 2 == 0 {
                votes += if under % 2 == 1 { 1 } else { -1 };
                if votes.abs() == 2 {
                    break;
                }
            }
        }
        votes > 0
    }

    /// How thick the part is, looked through at up to 400 places.
    fn looked_through(p: &Part) -> Vec<(V, f64)> {
        let mut out = vec![];
        let whole: f64 = p.area.iter().sum();
        let each = whole / 400.;
        let mut left = 0.;
        for t in 0..p.tri.len() {
            left += p.area[t];
            if left < each {
                continue;
            }
            let count = (left / each).floor();
            left -= count * each;
            for q in p.places(t).into_iter().take(count.min(4.) as usize) {
                if let Some(thick) = p.thick(t, q) {
                    out.push((q, thick));
                }
            }
        }
        out
    }

    /// Where the mesh has to be small, for a size of 1 on the whole: at round faces for their radius, at narrow ones for their width, at walls for their thickness.
    fn sizes(&mut self, found: &[Found]) {
        let p = self.part;
        let mut needs = vec![];
        for (k, f) in found.iter().enumerate() {
            let points = || f.tri.iter().flat_map(|t| p.tri[*t]);
            if let Form::Round(at, d, r) = self.form[k] {
                let (lo, hi) = points().map(|q| dot(sub(q, at), d)).fold((f64::MAX, f64::MIN), |m, u| (m.0.min(u), m.1.max(u)));
                let size = r * if self.calm.contains(&(k as u32)) { CALM } else { ROUND };
                let whole = matches!(&f.face, Face::Hole(_) | Face::Round { full: true, .. });
                if whole {
                    needs.push(Need { at: along(at, d, (lo + hi) / 2.), round: Some((d, r, (hi - lo) / 2.)), size, wall: false });
                } else {
                    // Only a part of the turn: places on the face itself.
                    let mut last: Vec<V> = vec![];
                    for t in &f.tri {
                        for q in p.places(*t) {
                            if last.iter().all(|o| far(*o, q) > r * 0.5) && last.len() < 200 {
                                last.push(q);
                            }
                        }
                    }
                    needs.extend(last.into_iter().map(|at| Need { at, round: None, size, wall: false }));
                }
            }
        }
        // Narrow faces, as wide as one or two elements.
        for f in found {
            let w = self.wide(f);
            if w > p.size * 0.05 {
                continue;
            }
            let mut last: Vec<V> = vec![];
            for t in &f.tri {
                let [a, b, d] = p.tri[*t];
                for q in p.places(*t).into_iter().chain([mid(a, b), mid(b, d), mid(d, a)]) {
                    if last.len() < 300 && last.iter().all(|o| far(*o, q) > w * 2.) {
                        last.push(q);
                    }
                }
            }
            needs.extend(last.into_iter().map(|at| Need { at, round: None, size: STRIP * w, wall: false }));
        }
        // Curved faces without a form: how much the triangles bend over the way from one to the next.
        let mut seen: Vec<(V, f64)> = vec![];
        for (a, b, x, y) in p.edges() {
            let free = |t: usize| matches!(self.form[self.of[t] as usize], Form::Open | Form::Cone(..));
            let turn = dot(p.normal[a], p.normal[b]);
            if !(free(a) && free(b)) || !(SMOOTH..0.999_999).contains(&turn) {
                continue;
            }
            let long = far(x, y);
            let wide = (p.area[a] + p.area[b]) / long.max(1e-12);
            let r = wide / turn.acos();
            let at = mid(x, y);
            if r > p.size || long < 1e-6 {
                continue;
            }
            let room = seen.len() < 600;
            match seen.iter_mut().find(|s| far(s.0, at) < s.1.min(r) * 0.6) {
                Some(s) => s.1 = s.1.min(r),
                None if room => seen.push((at, r)),
                None => {}
            }
        }
        needs.extend(seen.into_iter().map(|(at, r)| Need { at, round: None, size: ROUND * r, wall: false }));
        needs.extend(self.walls.iter().map(|(at, thick)| Need { at: *at, round: None, size: WALL * thick, wall: true }));
        needs.sort_by(|a, b| a.size.total_cmp(&b.size));
        // One that another place asks for already is left out.
        let mut kept: Vec<Need> = vec![];
        for n in needs {
            if n.round.is_some() || !kept.iter().any(|k| k.at_size(n.at) <= n.size * 1.05) {
                kept.push(n);
            }
        }
        self.needs = kept;
    }

    /// The size that the walls ask for in the middle of all: the coarsest mesh has this one where nothing asks for less.
    pub fn usual(&self) -> f64 {
        let mut all: Vec<f64> = self.needs.iter().filter(|n| n.wall).map(|n| n.size).collect();
        all.sort_by(f64::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(self.part.size / 10.).min(self.part.size / 6.)
    }

    /// The sizes for one mesh: at most `top`, those that the part asks for times `by`, and at least `floor`.
    pub fn sized(&self, top: f64, by: f64, floor: f64) -> Sizes<'_> {
        Sizes { geo: self, top, by, floor }
    }
}

/// Elements of the first mesh along a radius: small, since the stress climbs toward a hole, and larger where the round is held and no stress is judged. And through a wall.
const ROUND: f64 = 0.3;
const CALM: f64 = 0.55;
const WALL: f64 = 1.;
/// And across a narrow face.
const STRIP: f64 = 1.3;
/// How much longer the elements get on the way from a small place.
const GROWS: f64 = 0.4;

impl Need {
    fn at_size(&self, p: V) -> f64 {
        let off = match self.round {
            None => far(p, self.at),
            Some((d, r, half)) => {
                let v = sub(p, self.at);
                let u = dot(v, d);
                let out = sub(v, d.map(|x| x * u));
                (dot(out, out).sqrt() - r).abs().hypot((u.abs() - half).max(0.))
            }
        };
        self.size + GROWS * off
    }
}

/// How large the elements are at each place.
pub struct Sizes<'a> {
    geo: &'a Geo<'a>,
    /// The largest, how much all others are scaled, and the smallest.
    pub top: f64,
    pub by: f64,
    pub floor: f64,
}

impl Sizes<'_> {
    pub fn at(&self, p: V) -> f64 {
        let mut h = self.top;
        for n in &self.geo.needs {
            // They stand in the order of their size.
            if n.size * self.by >= h {
                break;
            }
            h = h.min((n.size * self.by).max(self.floor) + (n.at_size(p) - n.size));
        }
        h.max(self.floor)
    }
}

/// Whether a face of the part runs round an axis along x, y or z, for a person who pushes on it like a pin.
pub fn pin(f: &Face, holes: &[Hole]) -> Option<(V, V)> {
    match f {
        Face::Hole(h) => holes.get(*h).map(|h| (h.at, h.along)),
        Face::Round { axis, at, full: true, .. } => { let mut d = [0.; 3]; d[*axis] = 1.; Some((*at, d)) }
        _ => None,
    }
}
