//! Large symmetric sets of equations, kept row by row from the first number that is not 0, and the lowest modes of K x = w2 M x.
//! `frame` and `solidfe` share it.

/// The lower half of a symmetric matrix: row i holds the columns first[i] to i.
#[derive(Clone, Debug)]
pub struct Sky {
    first: Vec<usize>,
    rows: Vec<Vec<f64>>,
}

pub struct Factor {
    first: Vec<usize>,
    rows: Vec<Vec<f64>>,
    d: Vec<f64>,
}

impl Sky {
    /// `first`: the first column of each row, at most the row itself.
    pub fn new(first: Vec<usize>) -> Sky {
        let rows = first.iter().enumerate().map(|(i, f)| vec![0.; i + 1 - f]).collect();
        Sky { first, rows }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Adds to one place of the lower half. The place above the diagonal is the same number and is not added twice: call it once for a pair.
    pub fn add(&mut self, i: usize, j: usize, v: f64) {
        let (i, j) = if i >= j { (i, j) } else { (j, i) };
        let f = self.first[i];
        self.rows[i][j - f] += v;
    }

    pub fn diagonal(&self, i: usize) -> f64 {
        self.rows[i][i - self.first[i]]
    }

    /// self + by x other, where both have the same shape.
    pub fn plus(&self, other: &Sky, by: f64) -> Sky {
        let mut out = self.clone();
        for (r, o) in out.rows.iter_mut().zip(&other.rows) {
            for (a, b) in r.iter_mut().zip(o) {
                *a += by * b;
            }
        }
        out
    }

    pub fn times(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.; x.len()];
        for (i, r) in self.rows.iter().enumerate() {
            let f = self.first[i];
            let mut s = 0.;
            for (k, v) in r.iter().enumerate() {
                let j = f + k;
                s += v * x[j];
                if j != i {
                    y[j] += v * x[i];
                }
            }
            y[i] += s;
        }
        y
    }

    /// L D L'. An error names the row whose pivot is gone: nothing holds it. With `any` negative pivots are let through.
    pub fn factor(&self, any: bool) -> Result<Factor, usize> {
        let n = self.rows.len();
        let mut rows: Vec<Vec<f64>> = Vec::with_capacity(n);
        let mut d: Vec<f64> = Vec::with_capacity(n);
        for i in 0..n {
            let fi = self.first[i];
            let mut g = self.rows[i].clone();
            for j in fi..i {
                let fj = self.first[j];
                let from = fi.max(fj);
                let s: f64 = rows[j][from - fj..j - fj].iter().zip(&g[from - fi..j - fi]).map(|(a, b)| a * b).sum();
                g[j - fi] -= s;
            }
            let whole = g[i - fi].abs();
            let mut left = g[i - fi];
            for j in fi..i {
                let l = g[j - fi] / d[j];
                left -= l * g[j - fi];
                g[j - fi] = l;
            }
            if !left.is_finite() || left.abs() <= 1e-11 * whole || whole == 0. || (!any && left < 0.) {
                return Err(i);
            }
            g[i - fi] = 1.;
            d.push(left);
            rows.push(g);
        }
        Ok(Factor { first: self.first.clone(), rows, d })
    }
}

impl Factor {
    pub fn negative(&self) -> usize {
        self.d.iter().filter(|d| **d < 0.).count()
    }

    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let mut x = b.to_vec();
        for i in 0..x.len() {
            let f = self.first[i];
            let s: f64 = self.rows[i][..i - f].iter().zip(&x[f..i]).map(|(a, b)| a * b).sum();
            x[i] -= s;
        }
        x.iter_mut().zip(&self.d).for_each(|(v, d)| *v /= d);
        for i in (0..x.len()).rev() {
            let (f, xi) = (self.first[i], x[i]);
            for (k, l) in self.rows[i][..i - f].iter().enumerate() {
                x[f + k] -= l * xi;
            }
        }
        x
    }
}

pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The values and vectors (as columns v[row][column]) of a small symmetric matrix, by Jacobi's turns.
pub fn jacobi(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.; n]; n];
    (0..n).for_each(|i| v[i][i] = 1.);
    let size: f64 = a.iter().flatten().map(|x| x * x).sum();
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off <= 1e-30 * size {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q] == 0. {
                    continue;
                }
                let t = {
                    let z = (a[q][q] - a[p][p]) / (2. * a[p][q]);
                    let s = if z < 0. { -1. } else { 1. };
                    s / (z.abs() + (z * z + 1.).sqrt())
                };
                let c = 1. / (t * t + 1.).sqrt();
                let s = t * c;
                for r in a.iter_mut() {
                    let (x, y) = (r[p], r[q]);
                    r[p] = c * x - s * y;
                    r[q] = s * x + c * y;
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[q][k]);
                    a[p][k] = c * x - s * y;
                    a[q][k] = s * x + c * y;
                }
                for r in v.iter_mut() {
                    let (x, y) = (r[p], r[q]);
                    r[p] = c * x - s * y;
                    r[q] = s * x + c * y;
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

/// The lowest `count` values w2 of K x = w2 M x with their vectors (x' M x = 1), lowest first, by subspace iteration.
/// `shift` makes K + shift M stiff where a body is free to move. Err: the row that nothing holds, or usize::MAX when it does not settle.
#[allow(clippy::type_complexity)]
pub fn lowest(k: &Sky, m: &Sky, count: usize, shift: f64) -> Result<Vec<(f64, Vec<f64>)>, usize> {
    let n = k.len();
    let with_mass = (0..n).filter(|i| m.diagonal(*i) > 0.).count();
    let wide = (count + 8).max(2 * count).min(with_mass);
    if wide == 0 {
        return Ok(vec![]);
    }
    let f = k.plus(m, shift).factor(false)?;
    // Start vectors that no symmetry of the structure shares.
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    let mut x: Vec<Vec<f64>> = (0..wide).map(|_| (0..n).map(|_| random()).collect()).collect();
    let mut last: Vec<f64> = vec![];
    for _ in 0..1000 {
        let mx: Vec<Vec<f64>> = x.iter().map(|v| m.times(v)).collect();
        let y: Vec<Vec<f64>> = mx.iter().map(|v| f.solve(v)).collect();
        // y is made upright in M first (twice, against rounding), and what is left of it is turned to the modes.
        let mut z: Vec<Vec<f64>> = vec![];
        let mut mz: Vec<Vec<f64>> = vec![];
        for v in y {
            let mut v = v;
            for _ in 0..2 {
                for (a, ma) in z.iter().zip(&mz) {
                    let s = dot(&v, ma);
                    v.iter_mut().zip(a).for_each(|(p, q)| *p -= s * q);
                }
            }
            let mv = m.times(&v);
            let size = dot(&v, &mv);
            if size <= 0. || !size.is_finite() {
                continue;
            }
            let by = 1. / size.sqrt();
            z.push(v.iter().map(|p| p * by).collect());
            mz.push(mv.iter().map(|p| p * by).collect());
        }
        let kz: Vec<Vec<f64>> = z.iter().map(|v| k.times(v)).collect();
        let small: Vec<Vec<f64>> = (0..z.len()).map(|i| (0..z.len()).map(|j| 0.5 * (dot(&z[i], &kz[j]) + dot(&z[j], &kz[i]))).collect()).collect();
        let (w, turn) = jacobi(small);
        let mut order: Vec<usize> = (0..w.len()).collect();
        order.sort_by(|a, b| w[*a].total_cmp(&w[*b]));
        x = order.iter().map(|c| (0..n).map(|r| z.iter().enumerate().map(|(i, v)| v[r] * turn[i][*c]).sum()).collect()).collect();
        let now: Vec<f64> = order.iter().take(count).map(|c| w[*c]).collect();
        let settled = last.len() == now.len() && now.iter().zip(&last).all(|(a, b)| (a - b).abs() <= 1e-10 * (a.abs() + shift));
        if settled {
            return Ok(now.into_iter().zip(x).collect());
        }
        last = now;
    }
    Err(usize::MAX)
}

/// How many values w2 of K x = w2 M x are under `w2`: what the count of negative pivots says (Sylvester).
pub fn under(k: &Sky, m: &Sky, w2: f64) -> Option<usize> {
    k.plus(m, -w2).factor(true).ok().map(|f| f.negative())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_of_three_masses() {
        // Springs 1 between a wall and three masses of 1: w2 = 2 - 2 cos((2 i - 1) pi / 7).
        let (mut k, mut m) = (Sky::new(vec![0, 0, 1]), Sky::new(vec![0, 0, 1]));
        for i in 0..3 {
            k.add(i, i, if i == 2 { 1. } else { 2. });
            m.add(i, i, 1.);
        }
        k.add(1, 0, -1.);
        k.add(2, 1, -1.);
        let got = lowest(&k, &m, 3, 0.).expect("it settles");
        for (i, g) in got.iter().enumerate() {
            let want = 2. - 2. * ((2 * i + 1) as f64 * std::f64::consts::PI / 7.).cos();
            assert!((g.0 - want).abs() < 1e-9, "{} is not {want}", g.0);
        }
        assert_eq!(under(&k, &m, 0.5), Some(1));
        let x = k.factor(false).expect("held").solve(&[0., 0., 1.]);
        assert!(x.iter().zip([1.0f64, 2., 3.]).all(|(a, b)| (a - b).abs() < 1e-12));
    }
}
