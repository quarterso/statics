//! How far the true surface may stand outside the triangles that stand for it. Curved faces are cut into flat pieces
//! whose corners lie on the surface, so between them the surface is up to (width x angle between pieces) / 8 away.
//! Twice that is taken. Flat faces and sharp edges (more than 0.5 rad) have none.

use std::collections::HashMap;

pub type P = [f64; 3];
pub type T = [P; 3];

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// For each triangle of one body.
pub fn of(t: &[T]) -> Vec<f64> {
    let key = |p: P| p.map(|v| (v + 0.).to_bits());
    let mut edges: HashMap<([u64; 3], [u64; 3]), Vec<(usize, usize)>> = HashMap::new();
    for (n, tri) in t.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (key(tri[i]), key(tri[(i + 1) % 3]));
            edges.entry((a.min(b), a.max(b))).or_default().push((n, i));
        }
    }
    let normals: Vec<P> = t.iter().map(|x| cross(sub(x[1], x[0]), sub(x[2], x[0]))).collect();
    let mut out = vec![0.0f64; t.len()];
    for both in edges.values() {
        let [(a, i), (b, k)] = both[..] else { continue };
        let (na, nb) = (normals[a], normals[b]);
        let c = cross(na, nb);
        let angle = dot(c, c).sqrt().atan2(dot(na, nb));
        if !(1e-4..0.5).contains(&angle) {
            continue;
        }
        for (n, side) in [(a, i), (b, k)] {
            let e = sub(t[n][(side + 1) % 3], t[n][side]);
            let long = dot(e, e).sqrt();
            if long > 0. {
                let width = dot(normals[n], normals[n]).sqrt() / long;
                out[n] = out[n].max(2. * width * angle / 8.);
            }
        }
    }
    out
}
