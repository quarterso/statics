//! Linear elastic finite elements of the second order, which `solid-stress`, `cutout` and `crack-field` share: triangles and rectangles in a
//! plane (plane stress or plane strain), tetrahedra and bricks. Isotropic and layered material, heat, tractions on faces.
//!
//! Elements of the first order are refused: they are too stiff in bending, and a stress from them reads low.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::sky::Sky;

pub type V3 = [f64; 3];
pub type M6 = [[f64; 6]; 6];
/// Numbers kept for the equations: 8 bytes each.
const MOST: usize = 60_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tri,
    Quad,
    Tet,
    Hex,
}

impl Kind {
    pub fn space(self) -> usize {
        if matches!(self, Kind::Tri | Kind::Quad) { 2 } else { 3 }
    }
    pub fn nodes(self) -> usize {
        match self {
            Kind::Tri => 6,
            Kind::Quad => 8,
            Kind::Tet => 10,
            Kind::Hex => 20,
        }
    }
    fn simplex(self) -> bool {
        matches!(self, Kind::Tri | Kind::Tet)
    }
    /// The nodes of each side, as a side of its own second order kind: edges of three, triangles of six, rectangles of eight.
    fn sides(self) -> &'static [&'static [usize]] {
        match self {
            Kind::Tri => &[&[0, 1, 3], &[1, 2, 4], &[2, 0, 5]],
            Kind::Quad => &[&[0, 1, 4], &[1, 2, 5], &[2, 3, 6], &[3, 0, 7]],
            Kind::Tet => &[&[0, 2, 1, 6, 5, 4], &[0, 1, 3, 4, 8, 7], &[1, 2, 3, 5, 9, 8], &[2, 0, 3, 6, 7, 9]],
            Kind::Hex => &[
                &[0, 3, 2, 1, 11, 10, 9, 8],
                &[4, 5, 6, 7, 12, 13, 14, 15],
                &[0, 1, 5, 4, 8, 17, 12, 16],
                &[1, 2, 6, 5, 9, 18, 13, 17],
                &[2, 3, 7, 6, 10, 19, 14, 18],
                &[3, 0, 4, 7, 11, 16, 15, 19],
            ],
        }
    }
}

const QUAD: [[f64; 3]; 8] = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.], [0., -1., 0.], [1., 0., 0.], [0., 1., 0.], [-1., 0., 0.]];
const HEX: [[f64; 3]; 20] = [
    [-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.], [-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.],
    [0., -1., -1.], [1., 0., -1.], [0., 1., -1.], [-1., 0., -1.], [0., -1., 1.], [1., 0., 1.], [0., 1., 1.], [-1., 0., 1.],
    [-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.],
];
const TRI_MID: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];
const TET_MID: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];

/// The place of each node in the element's own directions.
fn corner(kind: Kind, i: usize) -> V3 {
    let simple = |n: usize| -> V3 { let mut p = [0.; 3]; if n > 0 { p[n - 1] = 1. } p };
    let half = |a: V3, b: V3| [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.];
    match kind {
        Kind::Quad => QUAD[i],
        Kind::Hex => HEX[i],
        Kind::Tri => if i < 3 { simple(i) } else { half(simple(TRI_MID[i - 3].0), simple(TRI_MID[i - 3].1)) },
        Kind::Tet => if i < 4 { simple(i) } else { half(simple(TET_MID[i - 4].0), simple(TET_MID[i - 4].1)) },
    }
}

/// The shape functions and their slopes at a place in the element's own directions.
pub fn shape(kind: Kind, p: V3) -> (Vec<f64>, Vec<V3>) {
    let d = kind.space();
    let count = kind.nodes();
    let (mut n, mut s) = (vec![0.; count], vec![[0.; 3]; count]);
    if kind.simplex() {
        // Shares: the first one is what is left.
        let mut l = vec![1. - p[..d].iter().sum::<f64>()];
        l.extend_from_slice(&p[..d]);
        let slope = |i: usize| -> V3 { let mut g = [0.; 3]; for (k, v) in g.iter_mut().enumerate().take(d) { *v = if i == 0 { -1. } else if k == i - 1 { 1. } else { 0. } } g };
        for i in 0..=d {
            n[i] = l[i] * (2. * l[i] - 1.);
            s[i] = slope(i).map(|g| (4. * l[i] - 1.) * g);
        }
        let mids: &[(usize, usize)] = if d == 2 { &TRI_MID } else { &TET_MID };
        for (k, &(a, b)) in mids.iter().enumerate() {
            let (ga, gb) = (slope(a), slope(b));
            n[d + 1 + k] = 4. * l[a] * l[b];
            for m in 0..3 {
                s[d + 1 + k][m] = 4. * (ga[m] * l[b] + l[a] * gb[m]);
            }
        }
        return (n, s);
    }
    for i in 0..count {
        let c = if d == 2 { QUAD[i] } else { HEX[i] };
        let f: Vec<f64> = (0..d).map(|k| if c[k] == 0. { 1. - p[k] * p[k] } else { 1. + p[k] * c[k] }).collect();
        let g: Vec<f64> = (0..d).map(|k| if c[k] == 0. { -2. * p[k] } else { c[k] }).collect();
        let all: f64 = f.iter().product();
        let but = |m: usize| (0..d).filter(|k| *k != m).map(|k| f[k]).product::<f64>();
        if c[..d].iter().all(|v| *v != 0.) {
            let by = 0.5f64.powi(d as i32);
            let sum = (0..d).map(|k| p[k] * c[k]).sum::<f64>() - (d as f64 - 1.);
            n[i] = by * all * sum;
            for m in 0..d {
                s[i][m] = by * (g[m] * but(m) * sum + all * c[m]);
            }
        } else {
            let by = 0.5f64.powi(d as i32 - 1);
            n[i] = by * all;
            for m in 0..d {
                s[i][m] = by * g[m] * but(m);
            }
        }
    }
    (n, s)
}

/// Places and weights: `full` to build the stiffness, else the few places where the stress is best.
fn places(kind: Kind, full: bool) -> Vec<(V3, f64)> {
    let d = kind.space();
    match kind {
        Kind::Tri if full => {
            // Seven places, right to the fifth order.
            let (r, w0) = (15f64.sqrt(), 9. / 80.);
            let mut out = vec![([1. / 3., 1. / 3., 0.], w0)];
            for (a, w) in [((6. - r) / 21., (155. - r) / 2400.), ((6. + r) / 21., (155. + r) / 2400.)] {
                out.extend([([a, a, 0.], w), ([1. - 2. * a, a, 0.], w), ([a, 1. - 2. * a, 0.], w)]);
            }
            out
        }
        Kind::Tri => [[1. / 6., 1. / 6., 0.], [2. / 3., 1. / 6., 0.], [1. / 6., 2. / 3., 0.]].map(|p| (p, 1. / 6.)).to_vec(),
        Kind::Tet if full => {
            // Fifteen places, right to the fifth order (Keast).
            let r = 15f64.sqrt();
            let mut out = vec![([0.25; 3], 16. / 135. / 6.)];
            for (a, w) in [((7. - r) / 34., (2665. + 14. * r) / 37800. / 6.), ((7. + r) / 34., (2665. - 14. * r) / 37800. / 6.)] {
                let b = 1. - 3. * a;
                out.extend([([a, a, a], w), ([b, a, a], w), ([a, b, a], w), ([a, a, b], w)]);
            }
            let (a, b, w) = ((10. - 2. * r) / 40., (10. + 2. * r) / 40., 20. / 378. / 6.);
            out.extend([([a, a, b], w), ([a, b, a], w), ([b, a, a], w), ([b, b, a], w), ([b, a, b], w), ([a, b, b], w)]);
            out
        }
        Kind::Tet => {
            let (a, b) = ((5. + 3. * 5f64.sqrt()) / 20., (5. - 5f64.sqrt()) / 20.);
            vec![([b, b, b], 1. / 24.), ([a, b, b], 1. / 24.), ([b, a, b], 1. / 24.), ([b, b, a], 1. / 24.)]
        }
        _ => {
            let g: &[(f64, f64)] = if full { &[(-0.774_596_669_241_483_4, 5. / 9.), (0., 8. / 9.), (0.774_596_669_241_483_4, 5. / 9.)] } else { &[(-0.577_350_269_189_625_8, 1.), (0.577_350_269_189_625_8, 1.)] };
            let mut out = vec![];
            for a in g {
                for b in g {
                    if d == 2 {
                        out.push(([a.0, b.0, 0.], a.1 * b.1));
                    } else {
                        out.extend(g.iter().map(|c| ([a.0, b.0, c.0], a.1 * b.1 * c.1)));
                    }
                }
            }
            out
        }
    }
}

/// How much each of the few places counts at a place of the element, for numbers that run straight between them.
fn spread(kind: Kind, p: V3) -> Vec<f64> {
    let few = places(kind, false);
    if kind.simplex() {
        let d = kind.space();
        let mut l = vec![1. - p[..d].iter().sum::<f64>()];
        l.extend_from_slice(&p[..d]);
        // Place 0 stands near node 0, and so on.
        let (a, b) = if d == 2 { (2. / 3., 1. / 6.) } else { ((5. + 3. * 5f64.sqrt()) / 20., (5. - 5f64.sqrt()) / 20.) };
        return l.iter().map(|v| (v - b) / (a - b)).collect();
    }
    few.iter().map(|(q, _)| (0..kind.space()).map(|k| 0.5 * (1. + 3. * q[k] * p[k])).product()).collect()
}

#[derive(Clone, Debug)]
pub struct Element {
    pub id: u64,
    pub kind: Kind,
    /// Plane strain, for one that lies in a plane.
    pub thick: bool,
    pub nodes: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub ids: Vec<u64>,
    pub nodes: Vec<V3>,
    pub elements: Vec<Element>,
    pub nsets: BTreeMap<String, BTreeSet<usize>>,
    pub elsets: BTreeMap<String, BTreeSet<usize>>,
    /// What the file holds besides the mesh and is not read.
    pub left: BTreeSet<String>,
}

impl Mesh {
    /// A mesh in the .inp form of Abaqus, CalculiX, Gmsh and FreeCAD. `scale`: metres for one unit of the file.
    pub fn read(text: &str, scale: f64) -> Result<Mesh, String> {
        enum At {
            Other,
            Node(Option<String>),
            Element(Kind, bool, Option<String>),
            Set(bool, String, bool),
        }
        let mut m = Mesh::default();
        let mut node_at: HashMap<u64, usize> = HashMap::new();
        let mut element_at: HashMap<u64, usize> = HashMap::new();
        let mut at = At::Other;
        let mut pending: Vec<u64> = vec![];
        let mut sets: Vec<(bool, String, usize, String)> = vec![];
        for (i, raw) in text.lines().enumerate() {
            let (ln, line) = (i + 1, raw.trim());
            if line.is_empty() || line.starts_with("**") {
                continue;
            }
            if let Some(k) = line.strip_prefix('*') {
                if !pending.is_empty() {
                    return Err(format!("line {ln}: the element before this line has too few nodes."));
                }
                let parts: Vec<String> = k.split(',').map(|s| s.trim().to_uppercase()).collect();
                let option = |name: &str| parts.iter().skip(1).find_map(|p| p.split_once('=').filter(|x| x.0.trim() == name).map(|x| x.1.trim().to_string()));
                if option("INPUT").is_some() {
                    return Err(format!("line {ln}: a part of the mesh stands in another file. Put it all in one."));
                }
                at = match parts[0].as_str() {
                    "NODE" if option("SYSTEM").is_some_and(|s| s != "R") => return Err(format!("line {ln}: nodes in another coordinate system are not read.")),
                    "NODE" => At::Node(option("NSET")),
                    "ELEMENT" => {
                        let t = option("TYPE").ok_or_else(|| format!("line {ln}: *ELEMENT without TYPE."))?;
                        let (kind, thick) = match t.as_str() {
                            "CPS6" => (Kind::Tri, false),
                            "CPE6" => (Kind::Tri, true),
                            "CPS8" | "CPS8R" => (Kind::Quad, false),
                            "CPE8" | "CPE8R" => (Kind::Quad, true),
                            "C3D10" => (Kind::Tet, false),
                            "C3D20" | "C3D20R" => (Kind::Hex, false),
                            _ => return Err(format!("line {ln}: elements of type {t} are not worked. Mesh in second order: CPS6, CPS8, CPE6, CPE8, C3D10 or C3D20.")),
                        };
                        At::Element(kind, thick, option("ELSET"))
                    }
                    "NSET" | "ELSET" => {
                        let nodes = parts[0] == "NSET";
                        let name = option(&parts[0]).ok_or_else(|| format!("line {ln}: the set has no name."))?;
                        At::Set(nodes, name, parts.iter().any(|p| p == "GENERATE"))
                    }
                    "INSTANCE" | "INCLUDE" | "NGEN" | "NFILL" | "ELGEN" | "ELCOPY" | "NCOPY" | "NMAP" | "SYSTEM" => return Err(format!("line {ln}: *{} makes or moves a part of the mesh and is not read. Write the mesh out flat.", parts[0])),
                    "HEADING" | "PART" | "END PART" | "ASSEMBLY" | "END ASSEMBLY" => At::Other,
                    _ => {
                        m.left.insert(format!("*{}", parts[0]));
                        At::Other
                    }
                };
                continue;
            }
            match &at {
                At::Other => {}
                At::Node(set) => {
                    let f: Vec<&str> = line.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                    if f.is_empty() {
                        return Err(format!("line {ln}: the line has commas and no number."));
                    }
                    let id: u64 = f[0].parse().map_err(|_| format!("line {ln}: \"{}\" is not a node number.", f[0]))?;
                    if f.len() < 3 || f.len() > 4 {
                        return Err(format!("line {ln}: a node needs a number and two or three places."));
                    }
                    let mut p = [0.; 3];
                    for (k, v) in f[1..].iter().enumerate() {
                        p[k] = v.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("line {ln}: \"{v}\" is not a number."))? * scale;
                    }
                    if node_at.insert(id, m.nodes.len()).is_some() {
                        return Err(format!("line {ln}: node {id} is there twice."));
                    }
                    if let Some(s) = set {
                        m.nsets.entry(s.clone()).or_default().insert(m.nodes.len());
                    }
                    m.ids.push(id);
                    m.nodes.push(p);
                }
                At::Element(kind, thick, set) => {
                    for v in line.split(',').map(str::trim).filter(|v| !v.is_empty()) {
                        pending.push(v.parse().map_err(|_| format!("line {ln}: \"{v}\" is not a whole number."))?);
                    }
                    let want = kind.nodes() + 1;
                    if pending.len() > want || (pending.len() < want && !line.ends_with(',')) {
                        return Err(format!("line {ln}: the element needs {} nodes.", want - 1));
                    }
                    if pending.len() == want {
                        let id = pending[0];
                        let nodes = pending[1..].iter().map(|n| node_at.get(n).copied().ok_or_else(|| format!("line {ln}: node {n} is not listed before."))).collect::<Result<Vec<usize>, String>>()?;
                        if element_at.insert(id, m.elements.len()).is_some() {
                            return Err(format!("line {ln}: element {id} is there twice."));
                        }
                        if let Some(s) = set {
                            m.elsets.entry(s.clone()).or_default().insert(m.elements.len());
                        }
                        m.elements.push(Element { id, kind: *kind, thick: *thick, nodes });
                        pending.clear();
                    }
                }
                At::Set(nodes, name, run) => {
                    if *run {
                        let v: Vec<u64> = line.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| s.parse().map_err(|_| format!("line {ln}: \"{s}\" is not a whole number."))).collect::<Result<_, _>>()?;
                        let (Some(a), Some(b)) = (v.first(), v.get(1)) else { return Err(format!("line {ln}: GENERATE needs a first and a last number.")) };
                        let step = v.get(2).copied().unwrap_or(1);
                        if step == 0 || a > b || (b - a) / step > 10_000_000 {
                            return Err(format!("line {ln}: this row of numbers is not understood."));
                        }
                        (*a..=*b).step_by(step as usize).for_each(|n| sets.push((*nodes, name.clone(), ln, n.to_string())));
                    } else {
                        line.split(',').map(str::trim).filter(|s| !s.is_empty()).for_each(|s| sets.push((*nodes, name.clone(), ln, s.to_uppercase())));
                    }
                }
            }
        }
        if !pending.is_empty() {
            return Err("the file ends inside an element: it may be cut.".into());
        }
        if m.elements.is_empty() {
            return Err("no element was found.".into());
        }
        for (nodes, name, ln, what) in sets {
            let (at, into) = if nodes { (&node_at, &mut m.nsets) } else { (&element_at, &mut m.elsets) };
            if let Ok(id) = what.parse::<u64>() {
                let k = at.get(&id).copied().ok_or_else(|| format!("line {ln}: {id} in the set {name} is not in the mesh."))?;
                into.entry(name).or_default().insert(k);
            } else {
                let other = into.get(&what).cloned().ok_or_else(|| format!("line {ln}: the set {what} is not known before."))?;
                into.entry(name).or_default().extend(other);
            }
        }
        if m.elements.iter().any(|e| e.kind.space() != m.elements[0].kind.space()) {
            return Err("plane and solid elements stand in one mesh. Work them apart.".into());
        }
        if m.elements.iter().any(|e| e.kind == Kind::Tet) && m.elements.iter().any(|e| e.kind == Kind::Hex) {
            return Err("tetrahedra and bricks stand in one mesh, and their faces do not join. Mesh the part with one kind.".into());
        }
        // An element that is there twice would make the part twice as stiff there, and its stress half as large.
        let mut seen: HashSet<Vec<usize>> = HashSet::new();
        for e in &m.elements {
            let mut k = e.nodes.clone();
            k.sort_unstable();
            if !seen.insert(k) {
                return Err(format!("the element {} has the same nodes as one before it. Each may be there once.", e.id));
            }
        }
        if m.space() == 2 {
            if m.elements.iter().any(|e| e.thick != m.elements[0].thick) {
                return Err("elements of plane stress (CPS) and of plane strain (CPE) stand in one mesh. Work them apart.".into());
            }
            // Only x and y are worked: a plane that leans would be worked as its shadow, which is smaller.
            let used = || m.elements.iter().flat_map(|e| e.nodes.iter()).map(|n| m.nodes[*n]);
            let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
            for p in used() {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            if hi[2] - lo[2] > 1e-6 * (hi[0] - lo[0]).hypot(hi[1] - lo[1]) {
                return Err("the plane elements do not lie in one plane of x and y: their z differs. Turn the part into that plane.".into());
            }
        }
        Ok(m)
    }

    /// Moves the middle node of each edge that ends at a corner node of a plane mesh to a quarter of the way from it.
    pub fn quarter(&mut self, tip: usize) {
        for e in self.elements.iter().filter(|e| e.kind.space() == 2) {
            for s in e.kind.sides() {
                let (a, b, m) = (e.nodes[s[0]], e.nodes[s[1]], e.nodes[s[2]]);
                let (near, far) = if a == tip { (a, b) } else if b == tip { (b, a) } else { continue };
                let (p, q) = (self.nodes[near], self.nodes[far]);
                self.nodes[m] = [0, 1, 2].map(|i| 0.75 * p[i] + 0.25 * q[i]);
            }
        }
    }

    /// The first element that is folded at one of its nodes, as a middle node that stands too near to a corner makes it. The places where the stiffness is summed may not
    /// show it. One that is only closed to a point there is let through.
    fn folded(&self) -> Option<u64> {
        self.elements.iter().enumerate().find(|(k, e)| {
            let whole = self.det(*k, if e.kind.simplex() { [1. / (e.kind.space() + 1) as f64; 3] } else { [0.; 3] });
            (0..e.nodes.len()).any(|i| self.det(*k, corner(e.kind, i)) < -1e-6 * whole.abs())
        }).map(|x| x.1.id)
    }

    /// The volume (in a plane: the area) that a unit of the element's own directions fills at a place in it. 0 or less: it is folded there.
    fn det(&self, k: usize, p: V3) -> f64 {
        let e = &self.elements[k];
        let mut j = [[0.; 3]; 3];
        for (node, s) in e.nodes.iter().zip(shape(e.kind, p).1) {
            for (a, row) in j.iter_mut().enumerate() {
                (0..3).for_each(|b| row[b] += s[a] * self.nodes[*node][b]);
            }
        }
        if e.kind.space() == 2 {
            j[2] = [0., 0., 1.];
        }
        dot(j[0], cross(j[1], j[2]))
    }

    /// The size of the elements that meet at the node nearest to a place.
    pub fn size_near(&self, p: V3) -> f64 {
        let far = |n: usize| { let d = crate::beams::sub(self.nodes[n], p); dot(d, d) };
        let Some(near) = self.elements.iter().flat_map(|e| e.nodes.iter().copied()).min_by(|a, b| far(*a).total_cmp(&far(*b))) else { return 0. };
        let (mut sum, mut count) = (0.0f64, 0.0f64);
        for (k, e) in self.elements.iter().enumerate().filter(|e| e.1.nodes.contains(&near)) {
            sum += match e.kind {
                Kind::Tri => self.det(k, [1. / 3., 1. / 3., 0.]) / 2.,
                Kind::Quad => self.det(k, [0.; 3]) * 4.,
                Kind::Tet => self.det(k, [0.25; 3]) / 6.,
                Kind::Hex => self.det(k, [0.; 3]) * 8.,
            }.abs();
            count += 1.;
        }
        (sum / count.max(1.)).powf(1. / self.space() as f64)
    }

    /// The outer edges of a plane mesh, by their ends.
    pub fn outline(&self) -> Vec<[usize; 2]> {
        self.sides(&(0..self.nodes.len()).collect()).into_iter().map(|(_, on)| [on[0], on[1]]).collect()
    }

    /// The elements that share a side, two by two, with the middle of that side in the directions of each.
    pub fn joined(&self) -> Vec<[(usize, V3); 2]> {
        let mut seen: HashMap<Vec<usize>, Vec<(usize, V3)>> = HashMap::new();
        for (k, e) in self.elements.iter().enumerate() {
            for s in e.kind.sides() {
                let mut key: Vec<usize> = s.iter().map(|i| e.nodes[*i]).collect();
                key.sort_unstable();
                let mut mid = [0.0f64; 3];
                for i in s.iter() {
                    let c = corner(e.kind, *i);
                    (0..3).for_each(|x| mid[x] += c[x] / s.len() as f64);
                }
                seen.entry(key).or_default().push((k, mid));
            }
        }
        let mut out: Vec<[(usize, V3); 2]> = seen.into_values().filter(|v| v.len() == 2).map(|v| [v[0], v[1]]).collect();
        out.sort_by_key(|p| (p[0].0, p[1].0));
        out
    }

    /// How many nodes stand at the place of another one: there the elements touch and are not joined.
    pub fn doubled(&self) -> usize {
        crate::solidmesh::same_place(&self.nodes, &self.elements.iter().flat_map(|e| e.nodes.iter().copied()).collect())
    }

    pub fn space(&self) -> usize {
        self.elements.first().map_or(3, |e| e.kind.space())
    }

    /// The sides of elements whose nodes are all in the set, and that belong to one element only: its outside.
    pub fn sides(&self, of: &BTreeSet<usize>) -> Vec<(usize, Vec<usize>)> {
        let mut seen: HashMap<Vec<usize>, Vec<(usize, Vec<usize>)>> = HashMap::new();
        for (k, e) in self.elements.iter().enumerate() {
            for s in e.kind.sides() {
                let on: Vec<usize> = s.iter().map(|i| e.nodes[*i]).collect();
                if on.iter().all(|n| of.contains(n)) {
                    let mut key = on.clone();
                    key.sort_unstable();
                    seen.entry(key).or_default().push((k, on));
                }
            }
        }
        let mut out: Vec<(usize, Vec<usize>)> = seen.into_values().filter(|v| v.len() == 1).flatten().collect();
        out.sort();
        out
    }
}

/// How a side is built: its places with weights, shape functions and slopes.
fn side_shape(count: usize) -> Vec<(f64, Vec<f64>, Vec<V3>)> {
    if count == 3 {
        // An edge: ends and middle.
        return places(Kind::Quad, true).into_iter().filter(|(p, _)| p[1] == 0.).map(|(p, w)| {
            let x = p[0];
            (w / (8. / 9.), vec![x * (x - 1.) / 2., x * (x + 1.) / 2., 1. - x * x], vec![[x - 0.5, 0., 0.], [x + 0.5, 0., 0.], [-2. * x, 0., 0.]])
        }).collect();
    }
    let kind = if count == 6 { Kind::Tri } else { Kind::Quad };
    places(kind, true).into_iter().map(|(p, w)| { let (n, s) = shape(kind, p); (w, n, s) }).collect()
}

/// The way that material directions lie in an element.
#[derive(Clone, Debug)]
pub enum Axes {
    /// Those of the whole.
    Whole,
    /// Layers: the third direction is square to the layer (through the element, from its first four nodes to its last), the first is this
    /// direction laid into the layer and turned by an angle (radians) about the third.
    Layer(V3, f64),
}

#[derive(Clone, Debug)]
pub struct Stuff {
    /// Stiffness for xx, yy, zz, xy, yz, zx (shear as an angle), in its own directions.
    pub d: M6,
    pub alpha: V3,
}

/// The inverse of a small matrix.
fn inverse(a: &M6) -> Option<M6> {
    let mut out = [[0.; 6]; 6];
    for c in 0..6 {
        let mut e = vec![0.; 6];
        e[c] = 1.;
        let x = crate::roundout::solve(a.iter().map(|r| r.to_vec()).collect(), e)?;
        (0..6).for_each(|r| out[r][c] = x[r]);
    }
    Some(out)
}

impl Stuff {
    /// Moduli along 1, 2, 3; nu12, nu23, nu13; G12, G23, G13.
    pub fn new(e: V3, nu: V3, g: V3, alpha: V3) -> Result<Stuff, String> {
        let mut s = [[0.; 6]; 6];
        (0..3).for_each(|i| s[i][i] = 1. / e[i]);
        for (i, j, v) in [(0, 1, nu[0]), (1, 2, nu[1]), (0, 2, nu[2])] {
            s[i][j] = -v / e[i];
            s[j][i] = s[i][j];
        }
        (0..3).for_each(|i| s[3 + i][3 + i] = 1. / g[i]);
        let wrong = "the elastic constants do not fit together: no material could have them.";
        // Every push has to cost energy.
        let two = s[0][0] * s[1][1] - s[0][1] * s[1][0];
        let three = s[0][0] * (s[1][1] * s[2][2] - s[1][2] * s[2][1]) - s[0][1] * (s[1][0] * s[2][2] - s[1][2] * s[2][0]) + s[0][2] * (s[1][0] * s[2][1] - s[1][1] * s[2][0]);
        if two <= 0. || three <= 0. {
            return Err(wrong.into());
        }
        Ok(Stuff { d: inverse(&s).ok_or(wrong)?, alpha })
    }

    pub fn even(e: f64, nu: f64, alpha: f64) -> Result<Stuff, String> {
        let g = e / (2. * (1. + nu));
        Stuff::new([e; 3], [nu; 3], [g; 3], [alpha; 3])
    }

    /// With no stress along the third direction.
    pub fn flat(&self) -> Stuff {
        let mut d = self.d;
        for (i, r) in d.iter_mut().enumerate() {
            for (j, v) in r.iter_mut().enumerate() {
                *v -= self.d[i][2] * self.d[2][j] / self.d[2][2];
            }
        }
        Stuff { d, alpha: self.alpha }
    }

    fn stress(&self, e: &[f64; 6], warm: f64) -> [f64; 6] {
        let mut x = *e;
        (0..3).for_each(|i| x[i] -= self.alpha[i] * warm);
        std::array::from_fn(|i| (0..6).map(|j| self.d[i][j] * x[j]).sum())
    }
}

const PAIR: [(usize, usize); 6] = [(0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0)];

/// Strains (shear as an angle) seen along other directions, the rows of `r`.
fn turn_strain(r: &[V3; 3]) -> M6 {
    let mut t = [[0.; 6]; 6];
    for (o, (i, j)) in PAIR.iter().enumerate() {
        for (n, (a, b)) in PAIR.iter().enumerate() {
            t[o][n] = match (o < 3, n < 3) {
                (true, true) => r[*i][*a] * r[*i][*a],
                (true, false) => r[*i][*a] * r[*i][*b],
                (false, true) => 2. * r[*i][*a] * r[*j][*a],
                (false, false) => r[*i][*a] * r[*j][*b] + r[*i][*b] * r[*j][*a],
            };
        }
    }
    t
}

fn cross(a: V3, b: V3) -> V3 {
    crate::beams::cross(a, b)
}
fn unit(a: V3) -> V3 {
    crate::beams::unit(a)
}
fn dot(a: V3, b: V3) -> f64 {
    crate::beams::dot3(a, b)
}

pub struct Body<'a> {
    pub mesh: &'a Mesh,
    pub stuff: Vec<Stuff>,
    /// For each element: its material, the directions of it, and its thickness (1 for solids).
    pub of: Vec<usize>,
    pub axes: Vec<Axes>,
    pub thickness: Vec<f64>,
    /// How much warmer each node is than where nothing is stressed.
    pub warm: Option<Vec<f64>>,
}

/// One place in an element: weight times volume, its place, shape functions with slopes along x, y, z, and the material directions.
pub struct Spot {
    pub w: f64,
    pub at: V3,
    pub n: Vec<f64>,
    pub g: Vec<V3>,
    pub r: [V3; 3],
}

impl Body<'_> {
    pub fn spot(&self, k: usize, p: V3, w: f64) -> Result<Spot, String> {
        let e = &self.mesh.elements[k];
        let (n, s) = shape(e.kind, p);
        let mut j = [[0.; 3]; 3];
        let mut at = [0.; 3];
        for (i, node) in e.nodes.iter().enumerate() {
            let x = self.mesh.nodes[*node];
            for a in 0..3 {
                at[a] += n[i] * x[a];
                for b in 0..3 {
                    j[a][b] += s[i][a] * x[b];
                }
            }
        }
        if e.kind.space() == 2 {
            j[2] = [0., 0., 1.];
        }
        let det = dot(j[0], cross(j[1], j[2]));
        if det.is_nan() || det <= 0. {
            return Err(format!("the element {} is flat or inside out.", e.id));
        }
        // The columns of the inverse.
        let (a, b, c) = (cross(j[1], j[2]), cross(j[2], j[0]), cross(j[0], j[1]));
        let g = s.iter().map(|v| [0, 1, 2].map(|x| (a[x] * v[0] + b[x] * v[1] + c[x] * v[2]) / det)).collect();
        let r = match &self.axes[k] {
            Axes::Whole => [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            Axes::Layer(way, turn) => {
                let z = unit(cross(j[0], j[1]));
                let laid = cross(cross(z, *way), z);
                if dot(laid, laid).sqrt() < 0.05 * dot(*way, *way).sqrt() {
                    return Err(format!("the fibre direction of the element {} stands square to its layer.", e.id));
                }
                let x = unit(laid);
                let y = cross(z, x);
                let (co, si) = (turn.cos(), turn.sin());
                let one = [0, 1, 2].map(|i| co * x[i] + si * y[i]);
                [one, cross(z, one), z]
            }
        };
        Ok(Spot { w: w * det * self.thickness[k], at, n, g, r })
    }

    pub fn material(&self, k: usize) -> Stuff {
        let e = &self.mesh.elements[k];
        let s = &self.stuff[self.of[k]];
        if e.kind.space() == 2 && !e.thick { s.flat() } else { s.clone() }
    }

    /// The strain in the material directions for a push of 1 of each freedom.
    fn b(s: &Spot, space: usize) -> Vec<[f64; 6]> {
        let t = turn_strain(&s.r);
        let mut out = Vec::with_capacity(s.g.len() * space);
        for g in &s.g {
            for d in 0..space {
                let mut e = [0.; 6];
                e[d] = g[d];
                match d {
                    0 => { e[3] = g[1]; e[5] = g[2]; }
                    1 => { e[3] = g[0]; e[4] = g[2]; }
                    _ => { e[4] = g[1]; e[5] = g[0]; }
                }
                out.push(std::array::from_fn(|i| (0..6).map(|j| t[i][j] * e[j]).sum()));
            }
        }
        out
    }

    fn heat(&self, k: usize, n: &[f64]) -> f64 {
        self.warm.as_ref().map_or(0., |w| self.mesh.elements[k].nodes.iter().zip(n).map(|(i, v)| w[*i] * v).sum())
    }

    /// The movements of all nodes (`space` numbers for each). `held`: node, direction and how far it is moved.
    pub fn solve(&self, held: &BTreeMap<(usize, usize), f64>, loads: &[f64]) -> Result<Vec<f64>, String> {
        let space = self.mesh.space();
        let all = space * self.mesh.nodes.len();
        let order = order(self.mesh);
        // A node that no element uses stays where it is.
        let used: BTreeSet<usize> = self.mesh.elements.iter().flat_map(|e| e.nodes.iter().copied()).collect();
        let mut free = vec![usize::MAX; all];
        let mut n = 0;
        for node in &order {
            for d in 0..space {
                if used.contains(node) && !held.contains_key(&(*node, d)) {
                    free[space * node + d] = n;
                    n += 1;
                }
            }
        }
        let dofs = |e: &Element| -> Vec<usize> { e.nodes.iter().flat_map(|i| (0..space).map(move |d| space * i + d)).collect() };
        let mut first: Vec<usize> = (0..n).collect();
        for e in &self.mesh.elements {
            let on: Vec<usize> = dofs(e).into_iter().map(|d| free[d]).filter(|f| *f != usize::MAX).collect();
            let low = on.iter().copied().min().unwrap_or(0);
            on.iter().for_each(|f| first[*f] = first[*f].min(low));
        }
        let size: usize = first.iter().enumerate().map(|(i, f)| i + 1 - f).sum();
        if size > MOST {
            return Err(format!("the mesh needs {} MB of equations, more than the {} MB that are worked here. Take a coarser mesh, or half of a symmetric part.", size / 125_000, MOST / 125_000));
        }
        let mut k = Sky::new(first);
        let mut right = vec![0.; n];
        for (d, v) in loads.iter().enumerate() {
            if free[d] != usize::MAX {
                right[free[d]] += v;
            }
        }
        for (i, e) in self.mesh.elements.iter().enumerate() {
            let on = dofs(e);
            let m = self.material(i);
            let mut ke = vec![vec![0.; on.len()]; on.len()];
            let mut fe = vec![0.; on.len()];
            for (p, w) in places(e.kind, true) {
                let s = self.spot(i, p, w)?;
                let b = Body::b(&s, space);
                let warm = self.heat(i, &s.n);
                let own = m.stress(&[0.; 6], warm).map(|v| -v);
                for (r, br) in b.iter().enumerate() {
                    let db: [f64; 6] = std::array::from_fn(|x| (0..6).map(|y| m.d[x][y] * br[y]).sum::<f64>() * s.w);
                    for (c, bc) in b.iter().enumerate().take(r + 1) {
                        ke[r][c] += (0..6).map(|x| db[x] * bc[x]).sum::<f64>();
                    }
                    fe[r] += (0..6).map(|x| own[x] * br[x]).sum::<f64>() * s.w;
                }
            }
            for r in 0..on.len() {
                let fr = free[on[r]];
                if fr != usize::MAX {
                    right[fr] += fe[r];
                }
                for c in 0..=r {
                    let fc = free[on[c]];
                    let v = ke[r][c];
                    match (fr != usize::MAX, fc != usize::MAX) {
                        (true, true) => k.add(fr, fc, v),
                        // What a held node pushes with because it is moved.
                        (true, false) => right[fr] -= v * held[&(on[c] / space, on[c] % space)],
                        (false, true) => right[fc] -= v * held[&(on[r] / space, on[r] % space)],
                        _ => {}
                    }
                }
            }
        }
        let f = k.factor(false).map_err(|r| {
            let d = free.iter().position(|f| *f == r).unwrap_or(0);
            format!("nothing holds the part at node {} along {}: it can move there without a force.", self.mesh.ids[d / space], ["x", "y", "z"][d % space])
        })?;
        let x = f.solve(&right);
        Ok((0..all).map(|d| if free[d] == usize::MAX { held.get(&(d / space, d % space)).copied().unwrap_or(0.) } else { x[free[d]] }).collect())
    }

    /// Adds a traction (N/m², along x, y, z) and a pressure (against the outside) on sides to the loads of the nodes.
    pub fn push(&self, sides: &[(usize, Vec<usize>)], traction: V3, pressure: f64, into: &mut [f64]) -> f64 {
        let space = self.mesh.space();
        let mut area = 0.;
        for (k, on) in sides {
            let t = self.thickness[*k];
            let e = &self.mesh.elements[*k];
            let mean = |of: &[usize]| { let mut c = [0.; 3]; for n in of { (0..3).for_each(|i| c[i] += self.mesh.nodes[*n][i] / of.len() as f64); } c };
            let inside = mean(&e.nodes);
            for (w, n, s) in side_shape(on.len()) {
                let along = |d: usize| { let mut v = [0.; 3]; for (i, node) in on.iter().enumerate() { (0..3).for_each(|x| v[x] += s[i][d] * self.mesh.nodes[*node][x]); } v };
                let mut out = if on.len() == 3 { cross(along(0), [0., 0., 1.]) } else { cross(along(0), along(1)) };
                // Away from the middle of the element.
                let from = crate::beams::sub(mean(on), inside);
                if dot(out, from) < 0. {
                    out = out.map(|v| -v);
                }
                let size = dot(out, out).sqrt() * w * t;
                area += size;
                for (i, node) in on.iter().enumerate() {
                    for d in 0..space {
                        into[space * node + d] += n[i] * (traction[d] * size - pressure * out[d] * w * t);
                    }
                }
            }
        }
        area
    }

    /// The strain and stress at one place of an element, in the material directions.
    pub fn state(&self, k: usize, p: V3, u: &[f64]) -> Result<([f64; 6], [f64; 6]), String> {
        let space = self.mesh.space();
        let s = self.spot(k, p, 1.)?;
        let b = Body::b(&s, space);
        let mut e = [0.; 6];
        for (i, node) in self.mesh.elements[k].nodes.iter().enumerate() {
            for d in 0..space {
                (0..6).for_each(|x| e[x] += b[space * i + d][x] * u[space * node + d]);
            }
        }
        Ok((e, self.material(k).stress(&e, self.heat(k, &s.n))))
    }

    /// The stress at each node of each material: from the best places of its elements, carried to the node and averaged there.
    pub fn stresses(&self, u: &[f64]) -> Result<BTreeMap<(usize, usize), [f64; 6]>, String> {
        if let Some(id) = self.mesh.folded() {
            return Err(format!("the element {id} is folded at one of its nodes, so its stress is not to be trusted. Repair the mesh there."));
        }
        let mut sum: BTreeMap<(usize, usize), ([f64; 6], f64)> = BTreeMap::new();
        for (k, e) in self.mesh.elements.iter().enumerate() {
            let few: Vec<[f64; 6]> = places(e.kind, false).iter().map(|(p, _)| self.state(k, *p, u).map(|s| s.1)).collect::<Result<_, _>>()?;
            for (i, node) in e.nodes.iter().enumerate() {
                let share = spread(e.kind, corner(e.kind, i));
                let at = sum.entry((self.of[k], *node)).or_insert(([0.; 6], 0.));
                (0..6).for_each(|x| at.0[x] += few.iter().zip(&share).map(|(s, w)| s[x] * w).sum::<f64>());
                at.1 += 1.;
            }
        }
        Ok(sum.into_iter().map(|(k, (s, n))| (k, s.map(|v| v / n))).collect())
    }

    /// What the elements push on the nodes with: at a held node it is what the support gives, less the load there.
    pub fn pushes(&self, u: &[f64]) -> Result<Vec<f64>, String> {
        let space = self.mesh.space();
        let mut out = vec![0.; u.len()];
        for (k, e) in self.mesh.elements.iter().enumerate() {
            for (p, w) in places(e.kind, true) {
                let s = self.spot(k, p, w)?;
                let b = Body::b(&s, space);
                let stress = self.state(k, p, u)?.1;
                for (i, node) in e.nodes.iter().enumerate() {
                    for d in 0..space {
                        out[space * node + d] += (0..6).map(|x| b[space * i + d][x] * stress[x]).sum::<f64>() * s.w;
                    }
                }
            }
        }
        Ok(out)
    }

    /// The places where the stiffness is summed, for one element.
    pub fn spots(&self, k: usize) -> Result<Vec<(V3, Spot)>, String> {
        places(self.mesh.elements[k].kind, true).into_iter().map(|(p, w)| self.spot(k, p, w).map(|s| (p, s))).collect()
    }
}

/// An order of the nodes that keeps neighbours near each other (Cuthill and McKee, turned round).
fn order(m: &Mesh) -> Vec<usize> {
    let n = m.nodes.len();
    let mut next: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for e in &m.elements {
        for a in &e.nodes {
            next[*a].extend(e.nodes.iter().copied().filter(|b| b != a));
        }
    }
    let walk = |from: usize, seen: &mut Vec<bool>| -> Vec<usize> {
        let mut out = vec![from];
        seen[from] = true;
        let mut i = 0;
        while i < out.len() {
            let mut more: Vec<usize> = next[out[i]].iter().copied().filter(|b| !seen[*b]).collect();
            more.sort_by_key(|b| next[*b].len());
            for b in more {
                seen[b] = true;
                out.push(b);
            }
            i += 1;
        }
        out
    };
    let mut seen = vec![false; n];
    let mut out = vec![];
    for s in 0..n {
        if seen[s] {
            continue;
        }
        // From one far end of the part to the other: the last one reached, twice.
        let mut from = s;
        for _ in 0..2 {
            let mut tried = seen.clone();
            from = walk(from, &mut tried).last().copied().unwrap_or(from);
        }
        out.extend(walk(from, &mut seen));
    }
    out.reverse();
    out
}

/// The von Mises stress and the largest and the least principal stress.
pub fn invariants(s: &[f64; 6]) -> (f64, f64, f64) {
    let mises = (0.5 * ((s[0] - s[1]).powi(2) + (s[1] - s[2]).powi(2) + (s[2] - s[0]).powi(2)) + 3. * (s[3] * s[3] + s[4] * s[4] + s[5] * s[5])).sqrt();
    let (w, _) = crate::sky::jacobi(vec![vec![s[0], s[3], s[5]], vec![s[3], s[1], s[4]], vec![s[5], s[4], s[2]]]);
    (mises, w.iter().copied().fold(f64::NEG_INFINITY, f64::max), w.iter().copied().fold(f64::INFINITY, f64::min))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape functions sum to 1, their slopes to 0, each is 1 at its own node only, and the weights sum to the size of the shape.
    #[test]
    fn shapes_and_weights() {
        for (kind, size) in [(Kind::Tri, 0.5), (Kind::Quad, 4.), (Kind::Tet, 1. / 6.), (Kind::Hex, 8.)] {
            for full in [true, false] {
                let w: f64 = places(kind, full).iter().map(|p| p.1).sum();
                assert!((w - size).abs() < 1e-12, "{kind:?} {w}");
            }
            for i in 0..kind.nodes() {
                let (n, _) = shape(kind, corner(kind, i));
                assert!(n.iter().enumerate().all(|(k, v)| (*v - if k == i { 1.0f64 } else { 0. }).abs() < 1e-12), "{kind:?} {i} {n:?}");
            }
            for (p, _) in places(kind, true) {
                let (n, s) = shape(kind, p);
                assert!((n.iter().sum::<f64>() - 1.).abs() < 1e-12);
                for m in 0..3 {
                    assert!(s.iter().map(|g| g[m]).sum::<f64>().abs() < 1e-12);
                    // Against a small step.
                    let h = 1e-6;
                    let (mut a, mut b) = (p, p);
                    a[m] -= h;
                    b[m] += h;
                    if m < kind.space() {
                        let (x, y) = (shape(kind, a).0, shape(kind, b).0);
                        assert!((0..n.len()).all(|i| ((y[i] - x[i]) / (2. * h) - s[i][m]).abs() < 1e-8));
                    }
                }
                let few = places(kind, false);
                let share = spread(kind, p);
                for m in 0..kind.space() {
                    let got: f64 = few.iter().zip(&share).map(|(q, w)| q.0[m] * w).sum();
                    assert!((got - p[m]).abs() < 1e-12);
                }
            }
        }
    }
}
