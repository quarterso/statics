//! How a mesh of 10-node tetrahedra (`tetmesh`) moves under a load, and the stress in it. N, mm and MPa.
//!
//! The equations are kept as blocks of 3 by 3, the lower half alone, and solved by conjugate gradients with one sweep over them before and after
//! (Eisenstat's way: each step costs as much as one product with the matrix). The stress is taken at the four places of each element where it is best,
//! carried to its nodes and averaged there.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::facets::{cross, dot, sub, V};
use crate::tetmesh::{Tets, EDGES};

type B = [[f64; 3]; 3];
const ZERO: B = [[0.; 3]; 3];

/// Places of an element where the sums are taken, each with a weight of 1/24.
const A: f64 = 0.585_410_196_624_968_5;
const C: f64 = 0.138_196_601_125_010_5;
const POINTS: [V; 4] = [[C, C, C], [A, C, C], [C, A, C], [C, C, A]];

pub fn mises(s: &[f64; 6]) -> f64 {
    (((s[0] - s[1]).powi(2) + (s[1] - s[2]).powi(2) + (s[2] - s[0]).powi(2)) / 2. + 3. * (s[3] * s[3] + s[4] * s[4] + s[5] * s[5])).sqrt()
}

/// The slopes of the ten functions along x, y and z at a place, and the room that it stands for.
fn slopes(at: &[V; 10], p: V) -> ([V; 10], f64) {
    const D: [V; 4] = [[-1., -1., -1.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let l = [1. - p[0] - p[1] - p[2], p[0], p[1], p[2]];
    let mut own = [[0.0f64; 3]; 10];
    for i in 0..4 {
        own[i] = D[i].map(|d| (4. * l[i] - 1.) * d);
    }
    for (n, (a, b)) in EDGES.iter().enumerate() {
        own[4 + n] = [0, 1, 2].map(|k| 4. * (l[*a] * D[*b][k] + l[*b] * D[*a][k]));
    }
    let mut j = [[0.0f64; 3]; 3];
    for (g, q) in own.iter().zip(at) {
        for i in 0..3 {
            for k in 0..3 {
                j[i][k] += g[i] * q[k];
            }
        }
    }
    let det = dot(j[0], cross(j[1], j[2]));
    let inv = [cross(j[1], j[2]), cross(j[2], j[0]), cross(j[0], j[1])];
    (own.map(|g| [0, 1, 2].map(|k| (inv[0][k] * g[0] + inv[1][k] * g[1] + inv[2][k] * g[2]) / det)), det)
}

/// Everything about the material that the sums need, in MPa.
#[derive(Clone, Copy)]
pub struct Stiff {
    l: f64,
    g: f64,
}

impl Stiff {
    pub fn new(e: f64, nu: f64) -> Stiff {
        Stiff { l: e * nu / (1. + nu) / (1. - 2. * nu), g: e / 2. / (1. + nu) }
    }
    fn block(&self, a: V, b: V) -> B {
        let ab = dot(a, b) * self.g;
        let mut out = ZERO;
        for i in 0..3 {
            for k in 0..3 {
                out[i][k] = self.l * a[i] * b[k] + self.g * a[k] * b[i];
            }
            out[i][i] += ab;
        }
        out
    }
    fn stress(&self, g: &[V; 10], u: &[V; 10]) -> [f64; 6] {
        let mut d = ZERO;
        for (g, u) in g.iter().zip(u) {
            for i in 0..3 {
                for k in 0..3 {
                    d[i][k] += u[i] * g[k];
                }
            }
        }
        let v = self.l * (d[0][0] + d[1][1] + d[2][2]);
        [v + 2. * self.g * d[0][0], v + 2. * self.g * d[1][1], v + 2. * self.g * d[2][2], self.g * (d[0][1] + d[1][0]), self.g * (d[1][2] + d[2][1]), self.g * (d[2][0] + d[0][2])]
    }
}

fn nodes(m: &Tets, e: &[usize; 10]) -> [V; 10] {
    e.map(|i| m.at[i])
}

fn times(a: &B, v: V) -> V {
    [dot(a[0], v), dot(a[1], v), dot(a[2], v)]
}

/// The lower half of the equations, scaled so that every block on the diagonal is 1.
struct Lower {
    start: Vec<usize>,
    col: Vec<u32>,
    val: Vec<B>,
    /// The inverse of the root of each block on the diagonal: a lower triangle.
    root: Vec<B>,
}

/// The inverse of the lower root of a small matrix that is positive. None when it is not.
fn root(a: &B) -> Option<B> {
    let mut l = ZERO;
    for i in 0..3 {
        for k in 0..=i {
            let s: f64 = (0..k).map(|m| l[i][m] * l[k][m]).sum();
            if i == k {
                let d = a[i][i] - s;
                if !(d > 0.) {
                    return None;
                }
                l[i][i] = d.sqrt();
            } else {
                l[i][k] = (a[i][k] - s) / l[k][k];
            }
        }
    }
    let mut inv = ZERO;
    for c in 0..3 {
        for i in c..3 {
            let s: f64 = (c..i).map(|m| l[i][m] * inv[m][c]).sum();
            inv[i][c] = (if i == c { 1. } else { 0. } - s) / l[i][i];
        }
    }
    Some(inv)
}

impl Lower {
    fn of(m: &Tets, stuff: Stiff, held: &[[bool; 3]]) -> Result<Lower, String> {
        let n = m.at.len();
        // Which nodes meet, each pair once under the higher number.
        let mut start = vec![0usize; n + 1];
        for e in &m.elements {
            for a in e {
                start[a + 1] += e.iter().filter(|b| *b < a).count();
            }
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut raw = vec![0u32; start[n]];
        let mut fill = start.clone();
        for e in &m.elements {
            for a in e {
                for b in e.iter().filter(|b| *b < a) {
                    raw[fill[*a]] = *b as u32;
                    fill[*a] += 1;
                }
            }
        }
        let (mut begin, mut col) = (vec![0usize], Vec::with_capacity(raw.len() / 3));
        for i in 0..n {
            let row = &mut raw[start[i]..start[i + 1]];
            row.sort_unstable();
            for k in 0..row.len() {
                if k == 0 || row[k] != row[k - 1] {
                    col.push(row[k]);
                }
            }
            begin.push(col.len());
        }
        let mut val = vec![ZERO; col.len()];
        let mut whole = vec![ZERO; n];
        for e in &m.elements {
            let at = nodes(m, e);
            let mut k = [[ZERO; 10]; 10];
            for p in POINTS {
                let (g, det) = slopes(&at, p);
                if !(det > 0.) {
                    return Err("an element of the mesh is folded.".into());
                }
                for a in 0..10 {
                    for b in 0..10 {
                        if e[b] <= e[a] {
                            let s = stuff.block(g[a], g[b]);
                            (0..3).for_each(|i| (0..3).for_each(|j| k[a][b][i][j] += s[i][j] * det / 24.));
                        }
                    }
                }
            }
            for a in 0..10 {
                for b in 0..10 {
                    let into = if a == b {
                        &mut whole[e[a]]
                    } else if e[b] < e[a] {
                        let row = &col[begin[e[a]]..begin[e[a] + 1]];
                        let Ok(at) = row.binary_search(&(e[b] as u32)) else { continue };
                        &mut val[begin[e[a]] + at]
                    } else {
                        continue;
                    };
                    (0..3).for_each(|i| (0..3).for_each(|j| into[i][j] += k[a][b][i][j]));
                }
            }
        }
        // What is held does not move: its row and column are those of an equation of its own.
        for i in 0..n {
            for k in 0..3 {
                if held[i][k] {
                    for j in 0..3 {
                        whole[i][k][j] = 0.;
                        whole[i][j][k] = 0.;
                    }
                    whole[i][k][k] = 1.;
                }
            }
            for p in begin[i]..begin[i + 1] {
                let j = col[p] as usize;
                for a in 0..3 {
                    for b in 0..3 {
                        if held[i][a] || held[j][b] {
                            val[p][a][b] = 0.;
                        }
                    }
                }
            }
        }
        let root: Vec<B> = whole.iter().map(root).collect::<Option<_>>().ok_or("a node of the mesh has no stiffness.")?;
        for i in 0..n {
            for p in begin[i]..begin[i + 1] {
                let j = col[p] as usize;
                // root(i) * value * root(j) turned over.
                let (l, v, r) = (&root[i], val[p], &root[j]);
                let half: B = std::array::from_fn(|a| std::array::from_fn(|b| (0..3).map(|m| l[a][m] * v[m][b]).sum()));
                val[p] = std::array::from_fn(|a| std::array::from_fn(|b| (0..3).map(|m| half[a][m] * r[b][m]).sum()));
            }
        }
        Ok(Lower { start: begin, col, val, root })
    }

    /// Solves with the lower half and the 1 on the diagonal.
    fn down(&self, x: &mut [V]) {
        for i in 0..x.len() {
            let mut s = x[i];
            for p in self.start[i]..self.start[i + 1] {
                let t = times(&self.val[p], x[self.col[p] as usize]);
                s = [s[0] - t[0], s[1] - t[1], s[2] - t[2]];
            }
            x[i] = s;
        }
    }

    /// The same with the upper half.
    fn up(&self, x: &mut [V]) {
        for i in (0..x.len()).rev() {
            let s = x[i];
            for p in self.start[i]..self.start[i + 1] {
                let (a, to) = (&self.val[p], &mut x[self.col[p] as usize]);
                for k in 0..3 {
                    to[k] -= a[0][k] * s[0] + a[1][k] * s[1] + a[2][k] * s[2];
                }
            }
        }
    }

    fn solve(&self, load: &[V], stop: &AtomicBool) -> Result<(Vec<V>, usize), String> {
        let n = load.len();
        let mut b: Vec<V> = load.iter().zip(&self.root).map(|(v, r)| times(r, *v)).collect();
        self.down(&mut b);
        let inner = |a: &[V], b: &[V]| a.iter().zip(b).map(|(x, y)| dot(*x, *y)).sum::<f64>();
        let whole = inner(&b, &b);
        let (mut x, mut r) = (vec![[0.0f64; 3]; n], b.clone());
        let mut p = b;
        let mut rr = whole;
        let mut steps = 0;
        while rr > whole * 1e-18 {
            if stop.load(Ordering::Relaxed) {
                return Err("stopped.".into());
            }
            steps += 1;
            if steps > 12_000 || !rr.is_finite() {
                return Err("the sums do not come to rest. Hold the part so that it cannot move or turn.".into());
            }
            let mut t = p.clone();
            self.up(&mut t);
            let mut q: Vec<V> = p.iter().zip(&t).map(|(p, t)| sub(*p, *t)).collect();
            self.down(&mut q);
            q.iter_mut().zip(&t).for_each(|(q, t)| (0..3).for_each(|k| q[k] += t[k]));
            let pq = inner(&p, &q);
            if !(pq > 0.) {
                return Err("the sums do not come to rest: the mesh is too poor.".into());
            }
            let a = rr / pq;
            for i in 0..n {
                for k in 0..3 {
                    x[i][k] += a * p[i][k];
                    r[i][k] -= a * q[i][k];
                }
            }
            let next = inner(&r, &r);
            let k = next / rr;
            rr = next;
            p.iter_mut().zip(&r).for_each(|(p, r)| (0..3).for_each(|i| p[i] = r[i] + k * p[i]));
        }
        self.up(&mut x);
        for (x, r) in x.iter_mut().zip(&self.root) {
            // Turned over: the root is a lower triangle.
            *x = [0, 1, 2].map(|k| r[0][k] * x[0] + r[1][k] * x[1] + r[2][k] * x[2]);
        }
        Ok((x, steps))
    }
}

/// What a push on one side of the mesh gives to its six nodes. `push` says it for a place and the way out of the material there, in MPa. Also the area.
pub fn side(at: &[V; 6], push: impl Fn(V, V) -> V) -> ([V; 6], f64) {
    // Seven places: right up to the fifth power.
    let (a, b, c, d) = (0.059_715_871_789_77, 0.470_142_064_105_115, 0.797_426_985_353_087, 0.101_286_507_323_456);
    let (u, v) = (0.066_197_076_394_253, 0.062_969_590_272_413_6);
    let rule = [([1. / 3., 1. / 3.], 0.1125), ([b, b], u), ([a, b], u), ([b, a], u), ([d, d], v), ([c, d], v), ([d, c], v)];
    let (mut out, mut area) = ([[0.0f64; 3]; 6], 0.);
    for ([r, s], w) in rule {
        let l = [1. - r - s, r, s];
        const D: [[f64; 2]; 3] = [[-1., -1.], [1., 0.], [0., 1.]];
        let (mut f, mut g) = ([0.0f64; 6], [[0.0f64; 2]; 6]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            f[i] = l[i] * (2. * l[i] - 1.);
            f[3 + i] = 4. * l[i] * l[j];
            for k in 0..2 {
                g[i][k] = (4. * l[i] - 1.) * D[i][k];
                g[3 + i][k] = 4. * (l[i] * D[j][k] + l[j] * D[i][k]);
            }
        }
        let sum = |w: &dyn Fn(usize) -> f64| -> V { [0, 1, 2].map(|k| (0..6).map(|i| at[i][k] * w(i)).sum()) };
        let n = cross(sum(&|i| g[i][0]), sum(&|i| g[i][1]));
        let long = dot(n, n).sqrt();
        let t = push(sum(&|i| f[i]), n.map(|x| x / long.max(1e-300)));
        area += long * w;
        for i in 0..6 {
            (0..3).for_each(|k| out[i][k] += f[i] * t[k] * long * w);
        }
    }
    (out, area)
}

pub struct Moved {
    pub u: Vec<V>,
    /// At each node, the mean of the elements round it.
    pub stress: Vec<[f64; 6]>,
    /// How far the von Mises stress of the elements at a node is from that mean, at most.
    pub spread: Vec<f64>,
    /// What the supports push with.
    pub back: V,
    pub steps: usize,
}

/// Whether what is held lets the part move or turn as one piece: the eigenvalues of the six ways to do so say it.
pub fn loose(m: &Tets, held: &[[bool; 3]]) -> bool {
    let all: Vec<usize> = (0..held.len()).filter(|i| held[*i].contains(&true)).collect();
    if all.is_empty() {
        return true;
    }
    let c = [0, 1, 2].map(|k| all.iter().map(|i| m.at[*i][k]).sum::<f64>() / all.len() as f64);
    let whole = m.at.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k]))));
    let size = (0..3).map(|k| whole.1[k] - whole.0[k]).fold(0., f64::max).max(1e-12);
    let mut s = vec![vec![0.0f64; 6]; 6];
    for i in &all {
        let p = sub(m.at[*i], c).map(|v| v / size);
        for k in (0..3).filter(|k| held[*i][*k]) {
            // How the held direction moves with three ways to go and three to turn.
            let mut row = [0.0f64; 6];
            row[k] = 1.;
            let mut e = [0.; 3];
            e[k] = 1.;
            let t = cross(p, e);
            row[3..].copy_from_slice(&t);
            for a in 0..6 {
                for b in 0..6 {
                    s[a][b] += row[a] * row[b] / all.len() as f64;
                }
            }
        }
    }
    crate::sky::jacobi(s).0.into_iter().fold(f64::MAX, f64::min) < 1e-7
}

/// The whole answer for one mesh.
pub fn solve(m: &Tets, stuff: Stiff, held: &[[bool; 3]], load: &[V], stop: &AtomicBool) -> Result<Moved, String> {
    if loose(m, held) {
        return Err("the part can still move or turn: hold one more place.".into());
    }
    let mut b = load.to_vec();
    b.iter_mut().zip(held).for_each(|(b, h)| (0..3).filter(|k| h[*k]).for_each(|k| b[k] = 0.));
    let (u, steps) = Lower::of(m, stuff, held)?.solve(&b, stop)?;
    let n = m.at.len();
    let mut sum = vec![([0.0f64; 6], 0.0f64); n];
    let mut push = vec![[0.0f64; 3]; n];
    let mut own: Vec<[[f64; 6]; 10]> = Vec::with_capacity(m.elements.len());
    for e in &m.elements {
        let (at, mine) = (nodes(m, e), e.map(|i| u[i]));
        let mut four = [[0.0f64; 6]; 4];
        let mut room = 0.;
        for (p, s) in POINTS.iter().zip(&mut four) {
            let (g, det) = slopes(&at, *p);
            *s = stuff.stress(&g, &mine);
            room += det / 24.;
            for (g, i) in g.iter().zip(e) {
                push[*i][0] += (s[0] * g[0] + s[3] * g[1] + s[5] * g[2]) * det / 24.;
                push[*i][1] += (s[3] * g[0] + s[1] * g[1] + s[4] * g[2]) * det / 24.;
                push[*i][2] += (s[5] * g[0] + s[4] * g[1] + s[2] * g[2]) * det / 24.;
            }
        }
        // Straight between the four places and on to the corners. A middle node is half way.
        let mean: [f64; 6] = std::array::from_fn(|k| four.iter().map(|s| s[k]).sum::<f64>());
        let corner: [[f64; 6]; 4] = std::array::from_fn(|i| std::array::from_fn(|k| (four[i][k] - C * mean[k]) / (A - C)));
        let mut all = [[0.0f64; 6]; 10];
        all[..4].copy_from_slice(&corner);
        for (n, (a, b)) in EDGES.iter().enumerate() {
            all[4 + n] = std::array::from_fn(|k| (corner[*a][k] + corner[*b][k]) / 2.);
        }
        for (s, i) in all.iter().zip(e) {
            (0..6).for_each(|k| sum[*i].0[k] += s[k] * room);
            sum[*i].1 += room;
        }
        own.push(all);
    }
    let stress: Vec<[f64; 6]> = sum.into_iter().map(|(s, w)| s.map(|v| if w > 0. { v / w } else { 0. })).collect();
    let mut spread = vec![0.0f64; n];
    for (all, e) in own.iter().zip(&m.elements) {
        for (s, i) in all.iter().zip(e) {
            spread[*i] = spread[*i].max((mises(s) - mises(&stress[*i])).abs());
        }
    }
    let (mut back, mut on, mut size, mut wrong) = ([0.0f64; 3], [0.0f64; 3], 0.0f64, 0.0f64);
    for i in 0..n {
        for k in 0..3 {
            on[k] += load[i][k];
            size += load[i][k].abs();
            if held[i][k] {
                back[k] += push[i][k] - load[i][k];
            } else {
                wrong = wrong.max((push[i][k] - load[i][k]).abs());
            }
        }
    }
    if (0..3).any(|k| (on[k] + back[k]).abs() > size * 1e-5) || wrong > size * 1e-5 {
        return Err("the supports do not carry the load: the sums are not sound.".into());
    }
    Ok(Moved { u, stress, spread, back, steps })
}
