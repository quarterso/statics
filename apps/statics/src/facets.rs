//! What the rows 14 and 96 look at: the triangles of one closed part, with the straight look from a place on them to the next one.

use std::collections::HashMap;
use std::f64::consts::PI;

use quarter_solid::{Shape, Size, NONE};

use crate::sag;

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
pub fn unit(a: V) -> Option<V> {
    let l = dot(a, a).sqrt();
    (l > 1e-12).then(|| a.map(|x| x / l))
}
pub fn along(a: V, d: V, k: f64) -> V {
    [a[0] + d[0] * k, a[1] + d[1] * k, a[2] + d[2] * k]
}

/// The place on a triangle that is nearest to p.
pub fn closest(p: V, [a, b, c]: [V; 3]) -> V {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return along(a, ab, if d1 - d3 > 0. { d1 / (d1 - d3) } else { 0. });
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return along(a, ac, if d2 - d6 > 0. { d2 / (d2 - d6) } else { 0. });
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        let k = (d4 - d3) + (d5 - d6);
        return along(b, sub(c, b), if k > 0. { (d4 - d3) / k } else { 0. });
    }
    let k = 1. / (va + vb + vc);
    along(along(a, ab, vb * k), ac, vc * k)
}

/// More than this takes too long here: every look is held against every triangle.
const MOST: usize = 20_000;

pub struct Part {
    pub shape: Shape,
    pub tri: Vec<[V; 3]>,
    pub normal: Vec<V>,
    pub area: Vec<f64>,
    /// From corner to corner of the box around it.
    pub size: f64,
    /// How far a true round face may stand off each triangle.
    pub off: Vec<f64>,
}

impl Part {
    pub fn read(name: &str, bytes: &[u8]) -> Result<Part, String> {
        Part::read_up_to(name, bytes, MOST)
    }

    /// The same for one who does not hold every look against every triangle.
    pub fn read_up_to(name: &str, bytes: &[u8], most: usize) -> Result<Part, String> {
        let m = quarter_solid::read(name, bytes)?;
        if m.missing > 0 {
            return Err(format!("{} face(s) of the file could not be read, so the part is not whole.", m.missing));
        }
        if m.size == Size::Assumed && crate::clash::is_step(name) {
            return Err("the STEP file does not say its unit of length.".into());
        }
        if m.bodies.len() != 1 {
            return Err(format!("the file holds {} bodies. One part is looked at.", m.bodies.len()));
        }
        let shape = Shape::new(m);
        if shape.loose > 0 {
            return Err(format!("the surface has {} open edges, so inside and outside are not known.", shape.loose));
        }
        if shape.model.faces.len() > most {
            return Err(format!("the part has {} triangles, more than the {most} that are looked at here.", shape.model.faces.len()));
        }
        let mut tri: Vec<[V; 3]> = (0..shape.model.faces.len()).map(|f| shape.model.corners(f).map(|p| p.map(f64::from))).collect();
        if tri.iter().map(|t| dot(t[0], cross(t[1], t[2]))).sum::<f64>() < 0. {
            return Err("the faces of the part look inward.".into());
        }
        let off = sag::of(&tri);
        let wide: Vec<V> = tri.iter().map(|t| cross(sub(t[1], t[0]), sub(t[2], t[0]))).collect();
        let normal = wide.iter().map(|n| unit(*n).unwrap_or([0.; 3])).collect();
        let area = wide.iter().map(|n| dot(*n, *n).sqrt() / 2.).collect();
        let size = f64::from(shape.across());
        tri.shrink_to_fit();
        Ok(Part { shape, tri, normal, area, size, off })
    }

    /// The next triangle from a place along a direction, a little away from the place itself.
    pub fn next(&self, o: V, d: V) -> Option<(f64, usize)> {
        let near = self.size * 1e-6;
        let mut best: Option<(f64, usize)> = None;
        for (i, t) in self.tri.iter().enumerate() {
            let (e, f) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let p = cross(d, f);
            let det = dot(e, p);
            // A triangle that is seen from its edge is not met.
            if det.abs() < 1e-9 * self.area[i].max(1e-12) {
                continue;
            }
            let s = sub(o, t[0]);
            let u = dot(s, p) / det;
            if !(-1e-9..=1. + 1e-9).contains(&u) {
                continue;
            }
            let q = cross(s, e);
            let v = dot(d, q) / det;
            if v < -1e-9 || u + v > 1. + 1e-9 {
                continue;
            }
            let k = dot(f, q) / det;
            if k > near && best.is_none_or(|b| k < b.0) {
                best = Some((k, i));
            }
        }
        best
    }

    /// Places on a triangle: its middle and three near its corners, all a little inside of it.
    pub fn places(&self, i: usize) -> [V; 4] {
        let t = self.tri[i];
        let m = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.);
        [m, along(m, sub(t[0], m), 0.97), along(m, sub(t[1], m), 0.97), along(m, sub(t[2], m), 0.97)]
    }

    /// The thickness from a place straight in, to a face that stands against it within 45 degrees. None where the material ends in a corner.
    pub fn thick(&self, i: usize, at: V) -> Option<f64> {
        let d = self.normal[i].map(|x| -x);
        self.next(at, d).filter(|h| dot(self.normal[i], self.normal[h.1]) < -0.7).map(|h| h.0)
    }

    /// The largest ball that fits into the material and touches the surface at this place: its width. At a corner it is small, and where two walls meet
    /// it is larger than either of them, as the lump of material there is.
    pub fn ball(&self, i: usize, at: V) -> Option<f64> {
        let d = self.normal[i].map(|x| -x);
        let mut r = self.next(at, d)?.0 / 2.;
        for _ in 0..60 {
            let c = along(at, d, r);
            let q = self.tri.iter().map(|t| closest(c, *t)).min_by(|a, b| dot(sub(*a, c), sub(*a, c)).total_cmp(&dot(sub(*b, c), sub(*b, c))))?;
            let far = dot(sub(q, c), sub(q, c)).sqrt();
            if far >= r * (1. - 1e-6) {
                break;
            }
            let v = sub(q, at);
            let deep = dot(v, d);
            if deep <= 0. {
                break;
            }
            r = dot(v, v) / (2. * deep);
        }
        Some(2. * r)
    }

    /// The thinnest place, straight through, and the thickest, by the ball that fits; each with where it is.
    pub fn walls(&self) -> Option<((f64, V), (f64, V))> {
        let all: Vec<(usize, V)> = (0..self.tri.len()).filter(|i| self.area[*i] > 0.).flat_map(|i| self.places(i).map(|p| (i, p))).collect();
        let thin = all.iter().filter_map(|(i, p)| self.thick(*i, *p).map(|t| (t, *p))).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let thick = all.iter().filter_map(|(i, p)| self.ball(*i, *p).map(|t| (t, *p))).max_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((thin, thick))
    }

    /// The edges at which two faces meet: the triangles beside each, and its ends.
    pub fn edges(&self) -> Vec<(usize, usize, V, V)> {
        let mut out = vec![];
        for (i, b) in self.shape.beside.iter().enumerate() {
            for k in 0..3 {
                if b[k] != NONE && (b[k] as usize) > i {
                    out.push((i, b[k] as usize, self.tri[i][k], self.tri[i][(k + 1) % 3]));
                }
            }
        }
        out
    }

    /// Whether the material goes round the edge: the far corner of one triangle stands in front of the other.
    pub fn inner(&self, a: usize, b: usize, on: V) -> bool {
        let far = self.tri[b].iter().map(|p| dot(sub(*p, on), self.normal[a])).fold(0., |m: f64, v| if v.abs() > m.abs() { v } else { m });
        far > self.size * 1e-6
    }
}

pub fn told(p: V) -> String {
    p.map(|v| quarter_units::number((v * 100.).round() / 100. + 0.)).join(" ")
}

/// How many lots of joined places there are, and the first place of each: triangles that share an edge are one lot.
pub fn lots(part: &Part, which: &[usize]) -> Vec<(f64, V)> {
    let place: HashMap<usize, usize> = which.iter().enumerate().map(|(n, i)| (*i, n)).collect();
    let mut seen = vec![false; which.len()];
    let mut out = vec![];
    for n in 0..which.len() {
        if seen[n] {
            continue;
        }
        seen[n] = true;
        let (mut todo, mut area) = (vec![which[n]], 0.);
        while let Some(i) = todo.pop() {
            area += part.area[i];
            for g in part.shape.beside[i] {
                if let Some(m) = (g != NONE).then(|| place.get(&(g as usize))).flatten() {
                    if !seen[*m] {
                        seen[*m] = true;
                        todo.push(which[*m]);
                    }
                }
            }
        }
        out.push((area, part.places(which[n])[0]));
    }
    out
}

pub const TURN: f64 = 180. / PI;
