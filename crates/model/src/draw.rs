//! Drawings on a plane: their lines and arcs, each with a name, so that the side it makes has one too.

use std::f64::consts::{PI, TAU};

use crate::doc::Outline;
pub use crate::doc::outline::{Piece, Ring, outlines};

/// A plane in space: where its 0, 0 is, and which way x, y and out are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: [f64; 3],
    pub x: [f64; 3],
    pub out: [f64; 3],
}

impl Frame {
    pub fn y(&self) -> [f64; 3] {
        let (o, x) = (self.out, self.x);
        [o[1] * x[2] - o[2] * x[1], o[2] * x[0] - o[0] * x[2], o[0] * x[1] - o[1] * x[0]]
    }
    pub fn put(&self, p: [f64; 2]) -> [f64; 3] {
        let y = self.y();
        [0, 1, 2].map(|k| self.at[k] + self.x[k] * p[0] + y[k] * p[1])
    }
    pub fn lifted(&self, by: f64) -> Frame {
        Frame { at: [0, 1, 2].map(|k| self.at[k] + self.out[k] * by), ..*self }
    }
    pub fn of(&self, p: [f64; 3]) -> [f64; 3] {
        let q = [0, 1, 2].map(|k| p[k] - self.at[k]);
        let dot = |a: [f64; 3]| a[0] * q[0] + a[1] * q[1] + a[2] * q[2];
        [dot(self.x), dot(self.y()), dot(self.out)]
    }
}

/// Corners joined by lines, each corner rounded.
fn joined(p: &[[f64; 2]], round: f64) -> Result<Ring, String> {
    let n = p.len();
    if n < 3 {
        return Err("a shape needs at least three points".into());
    }
    let area: f64 = (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.;
    if area.abs() < 1e-9 {
        return Err("all points are on one line".into());
    }
    let p: Vec<[f64; 2]> = if area > 0. { p.to_vec() } else { p.iter().rev().copied().collect() };
    if round <= 0. {
        return Ok((0..n).map(|i| (Piece::Line(p[i], p[(i + 1) % n]), format!("side {}", i + 1))).collect());
    }
    // Where the round of each corner begins and ends, and its middle.
    let mut corner = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let unit = |from: [f64; 2], to: [f64; 2]| { let d = [to[0] - from[0], to[1] - from[1]]; let l = d[0].hypot(d[1]); ([d[0] / l, d[1] / l], l) };
        let ((u, lu), (v, lv)) = (unit(b, a), unit(b, c));
        let open = (u[0] * v[0] + u[1] * v[1]).clamp(-1., 1.).acos();
        let back = round / (open / 2.).tan();
        if back > lu.min(lv) / if n > 2 { 1. } else { 2. } + 1e-9 {
            return Err(format!("the corner radius of {round} mm does not fit"));
        }
        let left = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) > 0.;
        let (s, e) = ([b[0] + u[0] * back, b[1] + u[1] * back], [b[0] + v[0] * back, b[1] + v[1] * back]);
        let m = [u[0] + v[0], u[1] + v[1]];
        let l = m[0].hypot(m[1]);
        let far = round / (open / 2.).sin();
        let mid = [b[0] + m[0] / l * far, b[1] + m[1] / l * far];
        corner.push((s, e, mid, back, PI - open, left));
    }
    let mut out = Ring::new();
    for i in 0..n {
        let (a, b) = (&corner[i], &corner[(i + 1) % n]);
        let long = (p[(i + 1) % n][0] - p[i][0]).hypot(p[(i + 1) % n][1] - p[i][1]);
        if a.3 + b.3 > long + 1e-9 {
            return Err(format!("corner radii of {round} mm overlap"));
        }
        if a.3 + b.3 < long - 1e-9 {
            out.push((Piece::Line(a.1, b.0), format!("side {}", i + 1)));
        }
        let from = |q: [f64; 2]| (q[1] - b.2[1]).atan2(q[0] - b.2[0]);
        // A corner that points in is run the other way.
        let arc = if b.5 { Piece::Arc(b.2, round, from(b.0), b.4) } else { Piece::Arc(b.2, round, from(b.0), -b.4) };
        out.push((arc, format!("corner {}", (i + 1) % n + 1)));
    }
    Ok(out)
}

/// `size` works a text out in mm, and `number` without a unit.
pub fn ring(o: &Outline, at: [f64; 2], turn: f64, size: &dyn Fn(&str, &str) -> Result<f64, String>, number: &dyn Fn(&str, &str) -> Result<f64, String>) -> Result<Ring, String> {
    let more = |what: &str, v: f64| if v > 0. { Ok(v) } else { Err(format!("the {what} must be greater than 0")) };
    let round = |c: &str| if c.trim().is_empty() { Ok(0.) } else { size("corner", c) };
    let ring = match o {
        Outline::Rect { size: s, corner } => {
            let (w, h) = (more("width", size("width", &s[0])?)? / 2., more("height", size("height", &s[1])?)? / 2.);
            joined(&[[-w, -h], [w, -h], [w, h], [-w, h]], round(corner)?)?
        }
        Outline::Circle(d) => vec![(Piece::Arc([0.; 2], more("width", size("width", d)?)? / 2., 0., TAU), "wall".into())],
        Outline::Slot(s) => {
            let (l, r) = (size("length", &s[0])? / 2., more("width", size("width", &s[1])?)? / 2.);
            let k = l - r;
            if k <= 0. {
                return Err("a slot must be longer than it is wide".into());
            }
            vec![(Piece::Line([-k, -r], [k, -r]), "side 1".into()), (Piece::Arc([k, 0.], r, -PI / 2., PI), "end 1".into()), (Piece::Line([k, r], [-k, r]), "side 2".into()), (Piece::Arc([-k, 0.], r, PI / 2., PI), "end 2".into())]
        }
        Outline::Polygon(s) => {
            let (n, w) = (number("number of sides", &s[0])?.round(), more("width", size("width", &s[1])?)?);
            if !(3. ..=200.).contains(&n) {
                return Err("a polygon must have 3 to 200 sides".into());
            }
            let r = w / 2. / (PI / n).cos();
            joined(&(0..n as usize).map(|i| { let a = PI / n + i as f64 * TAU / n; [r * a.cos(), r * a.sin()] }).collect::<Vec<_>>(), 0.)?
        }
        Outline::Sketch(_) => return Err("a sketch stands alone in its step".into()),
        Outline::Points { at, corner } => joined(&at.iter().map(|p| Ok([size("point", &p[0])?, size("point", &p[1])?])).collect::<Result<Vec<_>, String>>()?, round(corner)?)?,
    };
    let (s, c) = turn.to_radians().sin_cos();
    let go = |p: [f64; 2]| [at[0] + p[0] * c - p[1] * s, at[1] + p[0] * s + p[1] * c];
    Ok(ring.into_iter().map(|(p, n)| (match p {
        Piece::Line(a, b) => Piece::Line(go(a), go(b)),
        Piece::Arc(m, r, from, by) => Piece::Arc(go(m), r, from + turn.to_radians(), by),
    }, n)).collect())
}

/// The outline as points, for drawing it.
pub fn points(r: &Ring) -> Vec<[f64; 2]> {
    r.iter().flat_map(|(p, _)| {
        let n = match p { Piece::Line(..) => 1, Piece::Arc(_, _, _, by) => (by.abs() / 0.09).ceil().max(2.) as usize };
        (0..n).map(|i| p.at(i as f64 / n as f64)).collect::<Vec<_>>()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(_: &str, s: &str) -> Result<f64, String> {
        s.trim().trim_end_matches("mm").trim().parse().map_err(|_| "no number".into())
    }
    fn area(r: &Ring) -> f64 {
        let p: Vec<[f64; 2]> = r.iter().flat_map(|(p, _)| (0..400).map(|i| p.at(i as f64 / 400.)).collect::<Vec<_>>()).collect();
        (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.
    }

    #[test]
    fn outlines_have_the_area_of_the_sum() {
        let r = |o: Outline| ring(&o, [3., 4.], 30., &num, &num).unwrap();
        let near = |a: f64, b: f64| assert!((a - b).abs() < b.abs() * 1e-4, "{a} is not {b}");
        near(area(&r(Outline::Rect { size: ["40".into(), "20".into()], corner: "3".into() })), 800. - (4. - PI) * 9.);
        near(area(&r(Outline::Circle("10".into()))), PI * 25.);
        near(area(&r(Outline::Slot(["30".into(), "10".into()]))), 200. + PI * 25.);
        near(area(&r(Outline::Polygon(["6".into(), "10".into()]))), 50. * 3f64.sqrt());
        // An L, given the right way round, with the corner that points in rounded as well.
        let l: Vec<[String; 2]> = [[0, 0], [0, 30], [10, 30], [10, 10], [30, 10], [30, 0]].iter().map(|p| p.map(|x: i32| x.to_string())).collect();
        near(area(&r(Outline::Points { at: l.clone(), corner: "2".into() })), 500. - 4. * (4. - PI));
        assert!(ring(&Outline::Points { at: l, corner: "6".into() }, [0.; 2], 0., &num, &num).unwrap_err().contains("corner radii of 6 mm overlap"));
    }
}
