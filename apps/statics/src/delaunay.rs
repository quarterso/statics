//! Tetrahedra through points in space, so that no point lies in the ball around any of them (Delaunay), one point put in at a time (Bowyer and Watson).
//!
//! The places are whole numbers and both questions that are asked of them, on which side of a plane and whether in a ball, are answered exactly. So
//! many points in one plane or on one circle, as every machined part has them, cannot bring it out of step.

/// A place on the grid. Within [`WIDE`] of the middle.
pub type P = [i64; 3];

pub const NONE: u32 = u32::MAX;
/// The corners of the box around all. Points have to lie well inside of it: within a quarter of this.
pub const WIDE: i64 = 1 << 22;

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Above 0 when a, b, c go round against the clock seen from d: the sign of the room of the tetrahedron.
pub fn orient(a: P, b: P, c: P, d: P) -> i32 {
    let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
    // 24 bits each, so that these fit exactly.
    let m = [v[1] * w[2] - v[2] * w[1], v[2] * w[0] - v[0] * w[2], v[0] * w[1] - v[1] * w[0]];
    let t = [0, 1, 2].map(|k| u[k] as f64 * m[k] as f64);
    let (sum, all) = (t[0] + t[1] + t[2], t[0].abs() + t[1].abs() + t[2].abs());
    if sum.abs() > all * 1e-14 {
        return if sum > 0. { 1 } else { -1 };
    }
    let s: i128 = (0..3).map(|k| i128::from(u[k]) * i128::from(m[k])).sum();
    s.signum() as i32
}

/// Whether e lies in the ball through the corners of a tetrahedron with room above 0. On the ball is not in it.
pub fn inside(a: P, b: P, c: P, d: P, e: P) -> bool {
    let (a, b, c, d) = (sub(a, e), sub(b, e), sub(c, e), sub(d, e));
    let two = |p: P, q: P| p[0] * q[1] - q[0] * p[1];
    let (ab, bc, cd, ac, bd, ad) = (two(a, b), two(b, c), two(c, d), two(a, c), two(b, d), two(a, d));
    let lift = |p: P| p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
    let l = [lift(a), lift(b), lift(c), lift(d)];
    // Each: three numbers of which the sum counts.
    let rows = [
        [(b[2], cd), (-c[2], bd), (d[2], bc)],
        [(a[2], cd), (-c[2], ad), (d[2], ac)],
        [(a[2], bd), (-b[2], ad), (d[2], ab)],
        [(a[2], bc), (-b[2], ac), (c[2], ab)],
    ];
    let (mut sum, mut all) = (0.0f64, 0.0f64);
    for (k, r) in rows.iter().enumerate() {
        let t = r.map(|(x, y)| x as f64 * y as f64);
        let far = l[k] as f64;
        sum += (if k % 2 == 0 { -1. } else { 1. }) * far * (t[0] + t[1] + t[2]);
        all += far * (t[0].abs() + t[1].abs() + t[2].abs());
    }
    if sum.abs() > all * 1e-14 {
        return sum < 0.;
    }
    let exact: i128 = rows.iter().enumerate().map(|(k, r)| {
        let t: i128 = r.iter().map(|(x, y)| i128::from(*x) * i128::from(*y)).sum();
        (if k % 2 == 0 { -1 } else { 1 }) * i128::from(l[k]) * t
    }).sum();
    exact < 0
}

pub struct Cells {
    pub at: Vec<P>,
    /// Four points each, with room above 0. One whose first point is [`NONE`] is not there any more.
    pub tet: Vec<[u32; 4]>,
    /// The tetrahedron on the other side of the face across from each point.
    pub by: Vec<[u32; 4]>,
    free: Vec<u32>,
    mark: Vec<u32>,
    stamp: u32,
    last: u32,
}

/// What became of a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    New(u32),
    /// There is one at this place already.
    There(u32),
    /// It lies outside of the box.
    Out,
}

impl Default for Cells {
    fn default() -> Cells {
        Cells::new()
    }
}

impl Cells {
    /// The box alone, cut into six. Its corners are the points 0 to 7.
    pub fn new() -> Cells {
        let at: Vec<P> = (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { WIDE } else { -WIDE })).collect();
        let mut tet = vec![];
        for way in [[0usize, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [1, 0, 2], [2, 1, 0]] {
            let (a, b) = (1u32 << way[0], 1u32 << way[0] | 1 << way[1]);
            let mut t = [0, a, b, 7];
            if orient(at[0], at[a as usize], at[b as usize], at[7]) < 0 {
                t.swap(1, 2);
            }
            tet.push(t);
        }
        let mut by = vec![[NONE; 4]; 6];
        for i in 0..6 {
            for f in 0..4 {
                for o in (0..6).filter(|o| *o != i) {
                    if (0..4).filter(|k| *k != f).all(|k| tet[o].contains(&tet[i][k])) {
                        by[i][f] = o as u32;
                    }
                }
            }
        }
        Cells { at, tet, by, free: vec![], mark: vec![0; 6], stamp: 0, last: 0 }
    }

    pub fn alive(&self, t: usize) -> bool {
        self.tet[t][0] != NONE
    }

    /// Whether a corner of the box around all belongs to it.
    pub fn outer(&self, t: usize) -> bool {
        self.tet[t].iter().any(|p| *p < 8)
    }

    fn places(&self, t: u32) -> [P; 4] {
        self.tet[t as usize].map(|p| self.at[p as usize])
    }

    /// The tetrahedron that this place is in or on.
    fn find(&self, p: P) -> Option<u32> {
        let holds = |t: u32| -> Option<usize> {
            let q = self.places(t);
            (0..4).find(|f| {
                let mut c = q;
                c[*f] = p;
                orient(c[0], c[1], c[2], c[3]) < 0
            })
        };
        let mut t = self.last;
        for _ in 0..self.tet.len() + 16 {
            match holds(t) {
                None => return Some(t),
                Some(f) => {
                    let next = self.by[t as usize][f];
                    if next == NONE {
                        return None;
                    }
                    t = next;
                }
            }
        }
        (0..self.tet.len() as u32).find(|t| self.alive(*t as usize) && holds(*t).is_none())
    }

    pub fn put(&mut self, p: P) -> Put {
        if p.iter().any(|v| v.abs() >= WIDE) {
            return Put::Out;
        }
        let Some(home) = self.find(p) else { return Put::Out };
        if let Some(q) = self.tet[home as usize].iter().find(|q| self.at[**q as usize] == p) {
            return Put::There(*q);
        }
        // All whose ball holds the point hang together. In `mark` twice the stamp says yes and one more says no.
        self.stamp += 1;
        let (yes, no) = (self.stamp * 2, self.stamp * 2 + 1);
        let mut gone = vec![home];
        self.mark[home as usize] = yes;
        // The faces around them: the old tetrahedron with its place in it, and the one outside with its place.
        let mut rim: Vec<([u32; 4], usize, u32, usize)> = vec![];
        let mut i = 0;
        while i < gone.len() {
            let t = gone[i];
            i += 1;
            for f in 0..4 {
                let n = self.by[t as usize][f];
                if n != NONE && self.mark[n as usize] == yes {
                    continue;
                }
                if n != NONE && self.mark[n as usize] != no {
                    let [a, b, c, d] = self.places(n);
                    if inside(a, b, c, d, p) {
                        self.mark[n as usize] = yes;
                        gone.push(n);
                        continue;
                    }
                    self.mark[n as usize] = no;
                }
                let back = if n == NONE { 0 } else { self.by[n as usize].iter().position(|x| *x == t).unwrap_or(0) };
                rim.push((self.tet[t as usize], f, n, back));
            }
        }
        let new = self.at.len() as u32;
        self.at.push(p);
        for t in &gone {
            self.tet[*t as usize][0] = NONE;
        }
        self.free.extend(gone);
        // Two new ones that share an edge of the rim share the face through it and the point.
        let mut open: Vec<(u32, u32, u32, usize)> = Vec::with_capacity(rim.len() * 2);
        for (old, f, n, back) in rim {
            let mut t = old;
            t[f] = new;
            let id = match self.free.pop() {
                Some(id) => id,
                None => {
                    self.tet.push([NONE; 4]);
                    self.by.push([NONE; 4]);
                    self.mark.push(0);
                    self.tet.len() as u32 - 1
                }
            };
            self.tet[id as usize] = t;
            self.by[id as usize] = [NONE; 4];
            self.by[id as usize][f] = n;
            if n != NONE {
                self.by[n as usize][back] = id;
            }
            for k in (0..4).filter(|k| *k != f) {
                let mut e = (0..4).filter(|x| *x != f && *x != k).map(|x| t[x]);
                let (a, b) = (e.next().unwrap_or(0), e.next().unwrap_or(0));
                let (a, b) = (a.min(b), a.max(b));
                match open.iter().position(|o| o.0 == a && o.1 == b) {
                    Some(at) => {
                        let (_, _, o, slot) = open.swap_remove(at);
                        self.by[id as usize][k] = o;
                        self.by[o as usize][slot] = id;
                    }
                    None => open.push((a, b, id, k)),
                }
            }
            self.last = id;
        }
        Put::New(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed >> 8
    }

    /// The box is filled without a gap, every neighbour knows the other, and no point lies in a ball that is not its own.
    fn sound(c: &Cells) {
        let all: Vec<usize> = (0..c.tet.len()).filter(|t| c.alive(*t)).collect();
        let mut room = 0i128;
        for &t in &all {
            let [a, b, d, e] = c.places(t as u32);
            assert_eq!(orient(a, b, d, e), 1);
            let (u, v, w) = (sub(b, a), sub(d, a), sub(e, a));
            room += (0..3).map(|k| i128::from(u[k]) * i128::from(v[(k + 1) % 3] * w[(k + 2) % 3] - v[(k + 2) % 3] * w[(k + 1) % 3])).sum::<i128>();
            for f in 0..4 {
                let n = c.by[t][f];
                if n != NONE {
                    assert!(c.by[n as usize].contains(&(t as u32)) && (0..4).filter(|k| *k != f).all(|k| c.tet[n as usize].contains(&c.tet[t][k])));
                }
            }
            for (i, p) in c.at.iter().enumerate() {
                assert!(c.tet[t].contains(&(i as u32)) || !inside(a, b, d, e, *p), "point {i} in {t}");
            }
        }
        assert_eq!(room, 6 * i128::from(2 * WIDE).pow(3));
    }

    #[test]
    fn the_signs_are_right() {
        let (o, x, y, z) = ([0, 0, 0], [10, 0, 0], [0, 10, 0], [0, 0, 10]);
        assert_eq!((orient(o, x, y, z), orient(o, y, x, z), orient(o, x, y, [3, 4, 0])), (1, -1, 0));
        assert!(inside(o, x, y, z, [5, 5, 5]) && inside(o, x, y, z, [9, 9, 9]));
        assert!(!inside(o, x, y, z, [10, 10, 10]) && !inside(o, x, y, z, [11, 11, 11]) && !inside(o, x, y, z, [-1, -1, -1]));
        // By one step of the grid at the far end of it.
        let (big, one) = (WIDE - 1, 1);
        assert_eq!(orient([-big; 3], [big, -big, -big], [-big, big, -big], [big, big, -big + one]), 1);
    }

    #[test]
    fn points_by_chance_on_a_grid_and_on_a_circle_all_fit() {
        let mut seed = 88_172_645_463_325_252u64;
        let mut c = Cells::new();
        for _ in 0..250 {
            let p = [0, 1, 2].map(|_| (random(&mut seed) % 2_000_000) as i64 - 1_000_000);
            assert!(matches!(c.put(p), Put::New(_)));
        }
        sound(&c);
        // The worst there is: everything in one plane, on one line and on one ball at once.
        let mut c = Cells::new();
        for i in 0..216i64 {
            c.put([i % 6 * 1000, i / 6 % 6 * 1000, i / 36 * 1000]);
        }
        sound(&c);
        assert_eq!(c.put([1000, 2000, 3000]), Put::There(8 + 1 + 12 + 108));
        assert_eq!(c.put([WIDE, 0, 0]), Put::Out);
        let mut c = Cells::new();
        for i in 0..120 {
            let a = f64::from(i % 40) / 40. * std::f64::consts::TAU;
            c.put([(a.cos() * 300_000.).round() as i64, (a.sin() * 300_000.).round() as i64, i64::from(i / 40) * 90_000]);
        }
        sound(&c);
    }
}
