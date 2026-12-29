//! The mesh and the sums that `statics fe` works with: tetrahedra of 4 or 10 nodes and bricks of 8, read from an .inp file; the stiffness of each, and a solver that needs little memory.
//! Everything is in N, mm, s, tonne, K and mW inside, so stresses are in MPa.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type V = [f64; 3];

pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub struct Mesh {
    pub at: Vec<V>,
    /// Nodes by their place in `at`: 4, 10 or 8 of them.
    pub elements: Vec<Vec<usize>>,
    pub sets: BTreeMap<String, Vec<usize>>,
    /// What the file holds besides the mesh and is not read.
    pub left: BTreeSet<String>,
}

const MOST: usize = 300_000;

/// Nodes and elements, their places times `scale`. What would change the mesh and is not read here refuses the file.
pub fn read(text: &str, scale: f64) -> Result<Mesh, String> {
    let mut m = Mesh { at: vec![], elements: vec![], sets: BTreeMap::new(), left: BTreeSet::new() };
    let mut number: HashMap<u64, usize> = HashMap::new();
    #[derive(Clone, PartialEq)]
    enum At {
        Other,
        Node,
        Element(usize),
        Set(String, bool),
    }
    let mut state = At::Other;
    let mut row: Vec<usize> = vec![];
    for (n, raw) in text.lines().enumerate() {
        let (line, ln) = (raw.trim(), n + 1);
        if line.is_empty() || line.starts_with("**") {
            continue;
        }
        if let Some(k) = line.strip_prefix('*') {
            if !row.is_empty() {
                return Err(format!("line {ln}: the element before this line has too few nodes."));
            }
            let parts: Vec<String> = k.split(',').map(|s| s.trim().to_uppercase()).collect();
            let option = |name: &str| parts.iter().skip(1).find_map(|p| p.split_once('=').filter(|x| x.0.trim() == name).map(|x| x.1.trim().to_string()));
            state = match parts[0].as_str() {
                "NODE" => {
                    if option("SYSTEM").is_some_and(|s| s != "R") || option("INPUT").is_some() {
                        return Err(format!("line {ln}: nodes in another system of axes, or from another file, are not read here."));
                    }
                    At::Node
                }
                "ELEMENT" => {
                    if option("INPUT").is_some() {
                        return Err(format!("line {ln}: elements from another file are not read here."));
                    }
                    let t = option("TYPE").ok_or_else(|| format!("line {ln}: *ELEMENT without TYPE."))?;
                    At::Element(match t.as_str() {
                        "C3D4" => 4,
                        "C3D10" => 10,
                        "C3D8" | "C3D8I" => 8,
                        // Lines and faces that a mesher writes beside the solid carry nothing.
                        "T3D2" | "T3D3" | "CPS3" | "CPS4" | "CPS6" | "CPS8" => 0,
                        "S3" | "S4" | "S6" | "S8" => {
                            m.left.insert(format!("shells of the type {t}"));
                            0
                        }
                        _ => return Err(format!("line {ln}: elements of the type {t} are not worked here. Mesh with C3D10, C3D8 or C3D4.")),
                    })
                }
                "NSET" => At::Set(option("NSET").ok_or_else(|| format!("line {ln}: *NSET without its name."))?, parts.iter().any(|p| p == "GENERATE")),
                "PART" | "INSTANCE" | "INCLUDE" | "NGEN" | "NFILL" | "ELGEN" | "ELCOPY" | "NCOPY" | "NMAP" | "SYSTEM" => return Err(format!("line {ln}: *{} is not read here. Write one flat mesh.", parts[0])),
                "HEADING" | "ELSET" => At::Other,
                _ => {
                    m.left.insert(format!("*{}", parts[0]));
                    At::Other
                }
            };
            continue;
        }
        let f: Vec<&str> = line.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        let whole = |s: &str| s.parse::<u64>().map_err(|_| format!("line {ln}: \"{s}\" is not a whole number."));
        if f.is_empty() && state != At::Other {
            return Err(format!("line {ln}: the line has commas and no number."));
        }
        match &state {
            At::Other | At::Element(0) => {}
            At::Node => {
                if f.len() < 4 {
                    return Err(format!("line {ln}: a node is a number and three places."));
                }
                let mut p = [0.; 3];
                for k in 0..3 {
                    p[k] = f[k + 1].parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("line {ln}: \"{}\" is not a number.", f[k + 1]))? * scale;
                }
                if number.insert(whole(f[0])?, m.at.len()).is_some() {
                    return Err(format!("line {ln}: the node {} is there twice.", f[0]));
                }
                m.at.push(p);
            }
            At::Element(count) => {
                // The first number of an element is its own.
                let from = if row.is_empty() { row.push(usize::MAX); whole(f[0])?; 1 } else { 0 };
                for s in &f[from..] {
                    row.push(*number.get(&whole(s)?).ok_or_else(|| format!("line {ln}: there is no node {s} before this line."))?);
                }
                if row.len() > count + 1 {
                    return Err(format!("line {ln}: the element has more than {count} nodes."));
                }
                if row.len() == count + 1 {
                    m.elements.push(row[1..].to_vec());
                    row.clear();
                }
            }
            At::Set(name, steps) => {
                let set = m.sets.entry(name.clone()).or_default();
                let of = |n: u64| number.get(&n).copied().ok_or_else(|| format!("line {ln}: there is no node {n} before this line."));
                if *steps {
                    let (a, z, by) = (whole(f[0])?, whole(f.get(1).copied().unwrap_or(f[0]))?, f.get(2).map_or(Ok(1), |s| whole(s))?.max(1));
                    let mut i = a;
                    while i <= z {
                        set.push(of(i)?);
                        i += by;
                    }
                } else {
                    for s in &f {
                        set.push(of(whole(s)?)?);
                    }
                }
            }
        }
    }
    if !row.is_empty() {
        return Err("the last element has too few nodes, so the file may be cut.".into());
    }
    if m.elements.is_empty() {
        return Err("the file has no solid element.".into());
    }
    if m.elements.iter().any(|e| e.len() != m.elements[0].len()) {
        return Err("elements of different kinds stand in one mesh, and their faces do not join. Mesh the part with one kind.".into());
    }
    // An element that is there twice would make the part twice as stiff there, and its stress half as large.
    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    for (n, e) in m.elements.iter().enumerate() {
        let mut k = e.clone();
        k.sort_unstable();
        if !seen.insert(k) {
            return Err(format!("the element that comes as number {} of the solid ones has the same nodes as one before it. Each may be there once.", n + 1));
        }
    }
    if m.at.len() > MOST {
        return Err(format!("the mesh has {} nodes. Up to {MOST} are worked here.", m.at.len()));
    }
    Ok(m)
}

/// The nodes of the faces of an element, corners first, each going round.
pub fn faces(e: &[usize]) -> Vec<Vec<usize>> {
    let pick = |f: &[usize]| f.iter().map(|i| e[*i]).collect::<Vec<_>>();
    match e.len() {
        4 => [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]].iter().map(|f| pick(f)).collect(),
        10 => [[0, 2, 1, 6, 5, 4], [0, 1, 3, 4, 8, 7], [1, 2, 3, 5, 9, 8], [2, 0, 3, 6, 7, 9]].iter().map(|f| pick(f)).collect(),
        _ => [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]].iter().map(|f| pick(f)).collect(),
    }
}

/// How much room one element takes for each of its steps: one of 10 nodes has two steps along each edge.
fn room(at: &[V]) -> f64 {
    let tet = || dot(sub(at[1], at[0]), cross(sub(at[2], at[0]), sub(at[3], at[0]))).abs() / 6.;
    match at.len() {
        4 => tet(),
        10 => tet() / 8.,
        _ => jacobian(at, [0.; 3]).1.abs() * 8.,
    }
}

/// The elements that meet at the node nearest to a place, each as the places of its nodes.
fn about(m: &Mesh, p: V) -> Vec<Vec<V>> {
    let far = |n: usize| { let d = sub(m.at[n], p); dot(d, d) };
    let Some(near) = m.elements.iter().flatten().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))) else { return vec![] };
    m.elements.iter().filter(|e| e.contains(&near)).map(|e| e.iter().map(|n| m.at[*n]).collect()).collect()
}

/// The size of the elements about a place.
pub fn size_near(m: &Mesh, p: V) -> f64 {
    let all = about(m, p);
    (all.iter().map(|e| room(e)).sum::<f64>() / all.len().max(1) as f64).cbrt()
}

/// How many steps of the mesh fill the part: the cube root of the ratio for two meshes is how much finer one of them is on the whole.
pub fn cells(m: &Mesh) -> f64 {
    m.elements.iter().map(|e| if e.len() == 10 { 8. } else { 1. }).sum()
}

/// The shape of the worst element about a place: 1 for an even tetrahedron or a right-angled brick, 0 for a flat one.
pub fn shape_near(m: &Mesh, p: V) -> f64 {
    about(m, p).iter().map(|at| {
        if at.len() == 8 {
            // Each corner with the three edges that leave it.
            const FROM: [[usize; 3]; 8] = [[1, 3, 4], [2, 0, 5], [3, 1, 6], [0, 2, 7], [7, 5, 0], [4, 6, 1], [5, 7, 2], [6, 4, 3]];
            return FROM.iter().enumerate().map(|(i, f)| {
                let e = f.map(|k| sub(at[k], at[i]));
                dot(e[0], cross(e[1], e[2])) / e.iter().map(|v| dot(*v, *v).sqrt()).product::<f64>().max(1e-300)
            }).fold(1.0f64, f64::min);
        }
        let v = dot(sub(at[1], at[0]), cross(sub(at[2], at[0]), sub(at[3], at[0]))) / 6.;
        let long: f64 = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)].iter().map(|(a, b): &(usize, usize)| { let d = sub(at[*b], at[*a]); dot(d, d) }).sum();
        12. * (3. * v.max(0.)).powf(2. / 3.) / long.max(1e-300)
    }).fold(1.0f64, f64::min)
}

/// How many nodes stand at the place of another one: there the elements touch and are not joined.
pub fn doubled(m: &Mesh) -> usize {
    same_place(&m.at, &m.elements.iter().flatten().copied().collect())
}

/// How many of these nodes stand at the place of another one.
pub fn same_place(at: &[V], used: &BTreeSet<usize>) -> usize {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for n in used {
        for k in 0..3 {
            lo[k] = lo[k].min(at[*n][k]);
            hi[k] = hi[k].max(at[*n][k]);
        }
    }
    let d = sub(hi, lo);
    let near = (dot(d, d).sqrt() * 1e-7).max(1e-300);
    let mut seen: HashSet<[i64; 3]> = HashSet::new();
    used.iter().filter(|n| !seen.insert([0, 1, 2].map(|k| ((at[**n][k] - lo[k]) / near).round() as i64))).count()
}

/// The faces that only one element has.
pub fn skin(m: &Mesh) -> Vec<Vec<usize>> {
    let mut seen: HashMap<Vec<usize>, (usize, Vec<usize>)> = HashMap::new();
    for e in &m.elements {
        for f in faces(e) {
            let mut k = f.clone();
            k.sort_unstable();
            seen.entry(k).or_insert((0, f)).0 += 1;
        }
    }
    let mut out: Vec<Vec<usize>> = seen.into_values().filter(|s| s.0 == 1).map(|s| s.1).collect();
    out.sort_unstable();
    out
}

/// Shape functions and their slopes at a place of the element of its own.
fn shape(n: usize, p: V) -> (Vec<f64>, Vec<V>) {
    let [r, s, t] = p;
    match n {
        4 => (vec![1. - r - s - t, r, s, t], vec![[-1., -1., -1.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]),
        10 => {
            let l = [1. - r - s - t, r, s, t];
            let d = [[-1., -1., -1.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
            let (mut v, mut g) = (vec![], vec![]);
            for i in 0..4 {
                v.push(l[i] * (2. * l[i] - 1.));
                g.push([0, 1, 2].map(|k| (4. * l[i] - 1.) * d[i][k]));
            }
            for (i, j) in [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)] {
                v.push(4. * l[i] * l[j]);
                g.push([0, 1, 2].map(|k| 4. * (l[i] * d[j][k] + l[j] * d[i][k])));
            }
            (v, g)
        }
        _ => {
            const C: [V; 8] = [[-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.], [-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]];
            let f = |c: V| [1. + c[0] * r, 1. + c[1] * s, 1. + c[2] * t];
            (C.iter().map(|c| { let f = f(*c); f[0] * f[1] * f[2] / 8. }).collect(), C.iter().map(|c| { let f = f(*c); [c[0] * f[1] * f[2] / 8., f[0] * c[1] * f[2] / 8., f[0] * f[1] * c[2] / 8.] }).collect())
        }
    }
}

/// Places and weights to add up over an element. `fine` for the mass, whose functions are of twice the order.
fn points(n: usize, fine: bool) -> Vec<(V, f64)> {
    let g = 1. / 3f64.sqrt();
    match n {
        4 if !fine => vec![([0.25; 3], 1. / 6.)],
        8 => (0..8).map(|i| ([0, 1, 2].map(|k| if i >> k & 1 == 1 { g } else { -g }), 1.)).collect(),
        10 if !fine => {
            let (a, b) = (0.585_410_196_624_968_5, 0.138_196_601_125_010_5);
            vec![([b, b, b], 1. / 24.), ([a, b, b], 1. / 24.), ([b, a, b], 1. / 24.), ([b, b, a], 1. / 24.)]
        }
        // A brick folded into the tetrahedron, with four places each way: right for every product that is needed here.
        _ => {
            let (x, w): ([f64; 4], [f64; 4]) = ([-0.861_136_311_594_052_6, -0.339_981_043_584_856_3, 0.339_981_043_584_856_3, 0.861_136_311_594_052_6], [0.347_854_845_137_453_8, 0.652_145_154_862_546_1, 0.652_145_154_862_546_1, 0.347_854_845_137_453_8]);
            let mut out = vec![];
            for i in 0..4 {
                for j in 0..4 {
                    for k in 0..4 {
                        let (u, v, q) = ((1. + x[i]) / 2., (1. + x[j]) / 2., (1. + x[k]) / 2.);
                        out.push(([u, v * (1. - u), q * (1. - u) * (1. - v)], w[i] * w[j] * w[k] / 8. * (1. - u).powi(2) * (1. - v)));
                    }
                }
            }
            out
        }
    }
}

/// The functions, their slopes along x, y and z, and how much volume the place stands for.
pub fn local(at: &[V], p: V) -> Result<(Vec<f64>, Vec<V>, f64), String> {
    let (n, g) = shape(at.len(), p);
    let mut j = [[0.; 3]; 3];
    for (a, d) in at.iter().zip(&g) {
        for i in 0..3 {
            for k in 0..3 {
                j[i][k] += d[i] * a[k];
            }
        }
    }
    let det = dot(j[0], cross(j[1], j[2]));
    if det <= 0. {
        return Err("an element is inside out or flat. Repair the mesh: statics mesh quality names it.".into());
    }
    // The rows of the inverse, transposed: slope along x = sum of the inverse times the slopes of its own axes.
    let inv = [cross(j[1], j[2]), cross(j[2], j[0]), cross(j[0], j[1])].map(|r| r.map(|x| x / det));
    Ok((n, g.iter().map(|d| [0, 1, 2].map(|k| inv[0][k] * d[0] + inv[1][k] * d[1] + inv[2][k] * d[2])).collect(), det))
}

/// Stress of a strain (xx, yy, zz, xy, yz, zx with the whole angles).
pub fn stress(e: f64, nu: f64, s: [f64; 6]) -> [f64; 6] {
    let (l, g) = (e * nu / (1. + nu) / (1. - 2. * nu), e / 2. / (1. + nu));
    let v = l * (s[0] + s[1] + s[2]);
    [v + 2. * g * s[0], v + 2. * g * s[1], v + 2. * g * s[2], g * s[3], g * s[4], g * s[5]]
}

/// The strain that moving one node along one axis makes.
fn strain(d: V, axis: usize) -> [f64; 6] {
    match axis {
        0 => [d[0], 0., 0., d[1], 0., d[2]],
        1 => [0., d[1], 0., d[0], d[2], 0.],
        _ => [0., 0., d[2], 0., d[1], d[0]],
    }
}

fn six(a: [f64; 6], b: [f64; 6]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The strains that each unknown makes at a place, and the volume there. A brick gets three modes of its own to bend with (Wilson and Taylor), or it would be
/// far too stiff: their slopes are taken with the shape at the middle, so that an even strain stays even.
fn strains(at: &[V], p: V) -> Result<(Vec<[f64; 6]>, f64), String> {
    let (_, g, det) = local(at, p)?;
    let mut b: Vec<[f64; 6]> = g.iter().flat_map(|d| (0..3).map(move |a| strain(*d, a))).collect();
    if at.len() == 8 {
        let (inv, d0) = jacobian(at, [0.; 3]);
        for m in 0..3 {
            // The mode 1 - r^2 has the slope -2 r along r.
            let d = inv[m].map(|x| x * -2. * p[m] * d0 / det);
            b.extend((0..3).map(|a| strain(d, a)));
        }
    }
    Ok((b, det))
}

/// The stiffness with the added modes of a brick in the last rows, already worked out of the rows before: `all` by `all`.
fn full(at: &[V], e: f64, nu: f64) -> Result<(Vec<f64>, usize), String> {
    let n = at.len() * 3;
    let all = if at.len() == 8 { n + 9 } else { n };
    let mut k = vec![0.; all * all];
    for (p, w) in points(at.len(), false) {
        let (b, det) = strains(at, p)?;
        let s: Vec<[f64; 6]> = b.iter().map(|b| stress(e, nu, *b)).collect();
        for i in 0..all {
            for j in 0..all {
                k[i * all + j] += w * det * six(b[i], s[j]);
            }
        }
    }
    // The added modes find their own rest, the last one first.
    for m in (n..all).rev() {
        let d = k[m * all + m];
        for i in 0..m {
            let f = k[i * all + m] / d;
            for j in 0..m {
                k[i * all + j] -= f * k[m * all + j];
            }
        }
    }
    Ok((k, all))
}

pub fn stiffness(at: &[V], e: f64, nu: f64) -> Result<Vec<f64>, String> {
    let n = at.len() * 3;
    let (k, all) = full(at, e, nu)?;
    Ok((0..n).flat_map(|i| k[i * all..i * all + n].to_vec()).collect())
}

/// The stress at each node of an element that is moved by `u`.
pub fn stresses(at: &[V], u: &[f64], e: f64, nu: f64) -> Result<Vec<[f64; 6]>, String> {
    let n = at.len() * 3;
    let mut u = u.to_vec();
    if at.len() == 8 {
        let (k, all) = full(at, e, nu)?;
        for m in n..all {
            let s: f64 = (0..m).map(|j| k[m * all + j] * u[j]).sum();
            u.push(-s / k[m * all + m]);
        }
    }
    let own: Vec<V> = match at.len() {
        8 => vec![[-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.], [-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]],
        n => {
            let c = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
            let mut v = c.to_vec();
            if n == 10 {
                v.extend([(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)].map(|(i, j): (usize, usize)| [0, 1, 2].map(|k| (c[i][k] + c[j][k]) / 2.)));
            }
            v
        }
    };
    own.into_iter().map(|p| {
        let (b, _) = strains(at, p)?;
        let mut s = [0.; 6];
        for (b, u) in b.iter().zip(&u) {
            (0..6).for_each(|k| s[k] += b[k] * u);
        }
        Ok(stress(e, nu, s))
    }).collect()
}

fn jacobian(at: &[V], p: V) -> ([V; 3], f64) {
    let g = shape(at.len(), p).1;
    let mut j = [[0.; 3]; 3];
    for (a, d) in at.iter().zip(&g) {
        for i in 0..3 {
            for k in 0..3 {
                j[i][k] += d[i] * a[k];
            }
        }
    }
    let det = dot(j[0], cross(j[1], j[2]));
    ([cross(j[1], j[2]), cross(j[2], j[0]), cross(j[0], j[1])].map(|r| r.map(|x| x / det)), det)
}

/// The flow of heat of one element, for a conductivity of 1.
pub fn conduct(at: &[V]) -> Result<Vec<f64>, String> {
    let n = at.len();
    let mut k = vec![0.; n * n];
    for (p, w) in points(n, false) {
        let (_, g, det) = local(at, p)?;
        for i in 0..n {
            for j in 0..n {
                k[i * n + j] += w * det * dot(g[i], g[j]);
            }
        }
    }
    Ok(k)
}

/// The mass of one element for a density of 1, node against node.
pub fn mass(at: &[V]) -> Result<Vec<f64>, String> {
    let n = at.len();
    let mut k = vec![0.; n * n];
    for (p, w) in points(n, true) {
        let (v, _, det) = local(at, p)?;
        for i in 0..n {
            for j in 0..n {
                k[i * n + j] += w * det * v[i] * v[j];
            }
        }
    }
    Ok(k)
}

/// For each node of a face, the part of its area that it carries, and with `both` how two nodes share it.
pub fn face(at: &[V], both: bool) -> (Vec<f64>, Vec<f64>) {
    let n = at.len();
    let quad = n == 4;
    let rule: Vec<([f64; 2], f64)> = if quad {
        let g = 1. / 3f64.sqrt();
        [[-g, -g], [g, -g], [g, g], [-g, g]].map(|p| (p, 1.)).to_vec()
    } else {
        // Seven places: right up to the fifth power.
        let (a, b, c, d) = (0.059_715_871_789_77, 0.470_142_064_105_115, 0.797_426_985_353_087, 0.101_286_507_323_456);
        let (u, v) = (0.066_197_076_394_253, 0.062_969_590_272_413_6);
        vec![([1. / 3., 1. / 3.], 0.1125), ([b, b], u), ([a, b], u), ([b, a], u), ([d, d], v), ([c, d], v), ([d, c], v)]
    };
    let (mut one, mut two) = (vec![0.; n], vec![0.; if both { n * n } else { 0 }]);
    for ([r, s], w) in rule {
        let (f, g): (Vec<f64>, Vec<[f64; 2]>) = if quad {
            [[-1., -1.], [1., -1.], [1., 1.], [-1., 1f64]].iter().map(|c| ((1. + c[0] * r) * (1. + c[1] * s) / 4., [c[0] * (1. + c[1] * s) / 4., c[1] * (1. + c[0] * r) / 4.])).unzip()
        } else {
            let (l, d) = ([1. - r - s, r, s], [[-1., -1.], [1., 0.], [0., 1f64]]);
            if n == 3 {
                (l.to_vec(), d.to_vec())
            } else {
                let mut f: Vec<(f64, [f64; 2])> = (0..3).map(|i| (l[i] * (2. * l[i] - 1.), [0, 1].map(|k| (4. * l[i] - 1.) * d[i][k]))).collect();
                f.extend([(0, 1), (1, 2), (2, 0)].map(|(i, j)| (4. * l[i] * l[j], [0, 1].map(|k| 4. * (l[i] * d[j][k] + l[j] * d[i][k])))));
                f.into_iter().unzip()
            }
        };
        let way = |k: usize| at.iter().zip(&g).fold([0.; 3], |m, (p, g)| [0, 1, 2].map(|i| m[i] + p[i] * g[k]));
        let c = cross(way(0), way(1));
        let da = dot(c, c).sqrt() * w;
        for i in 0..n {
            one[i] += f[i] * da;
            if both {
                for j in 0..n {
                    two[i * n + j] += f[i] * f[j] * da;
                }
            }
        }
    }
    (one, two)
}

/// A symmetric matrix by rows, only what is not 0.
#[derive(Clone)]
pub struct Sparse {
    start: Vec<usize>,
    col: Vec<u32>,
    val: Vec<f64>,
}

impl Sparse {
    /// `parts`: the unknowns of each part and its full matrix.
    pub fn of(n: usize, parts: &[(Vec<usize>, Vec<f64>)]) -> Sparse {
        let mut beside: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); n];
        for (d, _) in parts {
            for i in d {
                beside[*i].extend(d.iter().map(|j| *j as u32));
            }
        }
        let mut start = vec![0];
        let mut col = vec![];
        for b in &beside {
            col.extend(b);
            start.push(col.len());
        }
        let mut s = Sparse { val: vec![0.; col.len()], start, col };
        parts.iter().for_each(|(d, k)| s.add(d, k));
        s
    }
    /// One part more, whose unknowns meet in the matrix already.
    pub fn add(&mut self, d: &[usize], k: &[f64]) {
        for (a, i) in d.iter().enumerate() {
            for (b, j) in d.iter().enumerate() {
                if let Some(p) = self.place(*i, *j) {
                    self.val[p] += k[a * d.len() + b];
                }
            }
        }
    }
    /// This one and `f` times another that is filled in the same places. None when it is not.
    pub fn plus(&self, o: &Sparse, f: f64) -> Option<Sparse> {
        if self.start != o.start || self.col != o.col {
            return None;
        }
        Some(Sparse { start: self.start.clone(), col: self.col.clone(), val: self.val.iter().zip(&o.val).map(|(a, b)| a + f * b).collect() })
    }
    fn place(&self, i: usize, j: usize) -> Option<usize> {
        self.col[self.start[i]..self.start[i + 1]].binary_search(&(j as u32)).ok().map(|p| p + self.start[i])
    }
    pub fn times(&self, x: &[f64]) -> Vec<f64> {
        (0..x.len()).map(|i| (self.start[i]..self.start[i + 1]).map(|p| self.val[p] * x[self.col[p] as usize]).sum()).collect()
    }
    /// Solves for the unknowns that are not `held`, which stay 0: conjugate gradients, smoothed by one sweep forward and back over the rows.
    pub fn solve(&self, b: &[f64], held: &[bool], first: Option<&[f64]>, tight: f64) -> Result<Vec<f64>, String> {
        let n = b.len();
        let diag: Vec<f64> = (0..n).map(|i| self.place(i, i).map_or(0., |p| self.val[p])).collect();
        if (0..n).any(|i| !held[i] && diag[i] <= 0.) {
            return Err("a node is in no element, or has no stiffness.".into());
        }
        let free = |v: &mut Vec<f64>| (0..n).for_each(|i| if held[i] { v[i] = 0. });
        let sweep = |r: &[f64]| -> Vec<f64> {
            let mut z = vec![0.; n];
            for i in 0..n {
                if !held[i] {
                    let s: f64 = (self.start[i]..self.start[i + 1]).map(|p| (self.col[p] as usize, self.val[p])).take_while(|c| c.0 < i).filter(|c| !held[c.0]).map(|c| c.1 * z[c.0]).sum();
                    z[i] = (r[i] - s) / diag[i];
                }
            }
            for i in (0..n).rev() {
                if !held[i] {
                    let s: f64 = (self.start[i]..self.start[i + 1]).rev().map(|p| (self.col[p] as usize, self.val[p])).take_while(|c| c.0 > i).filter(|c| !held[c.0]).map(|c| c.1 * z[c.0]).sum();
                    z[i] -= s / diag[i];
                }
            }
            z
        };
        let inner = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut b = b.to_vec();
        free(&mut b);
        let size = inner(&b, &b).sqrt();
        let mut x = first.map_or_else(|| vec![0.; n], <[f64]>::to_vec);
        free(&mut x);
        if size == 0. {
            return Ok(vec![0.; n]);
        }
        let mut r = self.times(&x);
        (0..n).for_each(|i| r[i] = b[i] - r[i]);
        free(&mut r);
        let mut z = sweep(&r);
        let mut p = z.clone();
        let mut rz = inner(&r, &z);
        for _ in 0..(20 * n).clamp(200, 40_000) {
            if inner(&r, &r).sqrt() <= tight * size {
                return Ok(x);
            }
            let mut q = self.times(&p);
            free(&mut q);
            let pq = inner(&p, &q);
            if !(pq > 0.) {
                break;
            }
            let a = rz / pq;
            for i in 0..n {
                x[i] += a * p[i];
                r[i] -= a * q[i];
            }
            z = sweep(&r);
            let next = inner(&r, &z);
            let k = next / rz;
            rz = next;
            for i in 0..n {
                p[i] = z[i] + k * p[i];
            }
        }
        Err("the sums do not come to rest: the part can move or turn freely, or the mesh is very bad. Hold it so that it cannot.".into())
    }
}
