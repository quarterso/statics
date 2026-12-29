//! What the faces of a part are, for the sizes of its drawing (row 25) and for the callouts that stand on them (rows 32 to 36): flat faces along an axis, slanted ones,
//! holes, round outsides and rounded corners, and cones. A face that is none of these is open: it is drawn, and its size has to be added.
//!
//! A round face is taken only when every corner of its triangles lies on one cylinder about a line along an axis, as near as a file that was read finely puts them.

use quarter_solid::{each_hole, surface, Form, Hole, NONE};

use crate::facets::{along, dot, sub, Part, V};

/// Faces that meet at less than this may be pieces of one curve: the cosine of 40 degrees.
const BEND: f64 = 0.765;
/// Two triangles of one plane.
const FLAT: f64 = 0.999_986;

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// Square to an axis, at this place along it.
    Flat { axis: usize, place: f64 },
    /// Runs along the axis `look` and leans against both others: its two ends as they are seen along that axis.
    Slant { look: usize, out: V, ends: [V; 2] },
    /// The wall of a hole of `each_hole`, by its number there.
    Hole(usize),
    /// `full`: more than half of the way round. `tangent`: it runs into two flat faces without an edge, so that its radius alone places it.
    Round { axis: usize, at: V, across: f64, hole: bool, full: bool, tangent: bool },
    /// Place along the axis and width of its two ends, the wider one first.
    Cone { axis: usize, at: V, ends: [(f64, f64); 2] },
    Open,
}

pub struct Found {
    pub face: Face,
    pub tri: Vec<usize>,
}

/// The two axes beside this one, the one that runs to the right in the view along it first.
pub fn others(axis: usize) -> (usize, usize) {
    match axis { 0 => (1, 2), 1 => (0, 2), _ => (0, 1) }
}

/// The axis that a direction runs along.
pub fn axis_of(d: V) -> Option<usize> {
    (0..3).find(|a| d[*a].abs() > 1. - 1e-6)
}

/// The circle with the least squares through these places, and how far the farthest of them is off it.
fn circle(p: &[[f64; 2]]) -> Option<([f64; 2], f64, f64)> {
    let k = p.len() as f64;
    let (mx, my) = (p.iter().map(|q| q[0]).sum::<f64>() / k, p.iter().map(|q| q[1]).sum::<f64>() / k);
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for q in p {
        let (x, y): (f64, f64) = (q[0] - mx, q[1] - my);
        let z = x * x + y * y;
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xz += x * z;
        yz += y * z;
    }
    let det = xx * yy - xy * xy;
    if det <= 1e-12 * (xx + yy).powi(2) {
        return None;
    }
    let (a, b) = ((xz * yy - yz * xy) / det / 2., (yz * xx - xz * xy) / det / 2.);
    let r = (a * a + b * b + (xx + yy) / k).sqrt();
    let c = [a + mx, b + my];
    let off = p.iter().map(|q| ((q[0] - c[0]).hypot(q[1] - c[1]) - r).abs()).fold(0.0f64, f64::max);
    Some((c, r, off))
}

/// The largest part of a turn about the axis, in degrees, towards which none of these triangles looks.
fn gap(p: &Part, tri: &[usize], axis: usize) -> f64 {
    let (u, w) = others(axis);
    let mut at: Vec<f64> = tri.iter().map(|i| p.normal[*i][w].atan2(p.normal[*i][u]).to_degrees()).collect();
    at.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (at.first(), at.last()) else { return 360. };
    let round = first + 360. - last;
    at.windows(2).map(|x| x[1] - x[0]).fold(round, f64::max)
}

/// The axis of a cylinder along one of the three axes, a place on it in the middle of its length, and its radius.
fn cylinder(p: &Part, tri: &[usize], way: V) -> Option<(usize, V, f64)> {
    let axis = axis_of(way)?;
    let (u, w) = others(axis);
    let flat: Vec<[f64; 2]> = tri.iter().flat_map(|i| p.tri[*i]).map(|q| [q[u], q[w]]).collect();
    let (c, r, off) = circle(&flat)?;
    if off > r * 6e-5 + p.size * 6e-6 {
        return None;
    }
    let (lo, hi) = tri.iter().flat_map(|i| p.tri[*i]).fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[axis]), m.1.max(q[axis])));
    let mut at = [0.0f64; 3];
    at[u] = c[0];
    at[w] = c[1];
    at[axis] = (lo + hi) / 2.;
    Some((axis, at, r))
}

/// All of a round face from these triangles of it, with its cylinder. The surface that they came from can have taken a large flat face at the
/// end of a rounded corner for a strip of a wider curve, and then it holds only the first strips of the corner: the rest of it is found here.
fn whole(p: &Part, mut mine: Vec<usize>, way: V, of: &[Option<usize>]) -> Option<(Vec<usize>, (usize, V, f64))> {
    let mut found = cylinder(p, &mine, way)?;
    let mut seen: std::collections::HashSet<usize> = mine.iter().copied().collect();
    loop {
        let (axis, at, r) = found;
        let (u, w) = others(axis);
        let on = |g: usize| p.normal[g][axis].abs() < 0.1 && p.tri[g].iter().all(|q| ((q[u] - at[u]).hypot(q[w] - at[w]) - r).abs() <= r * 6e-5 + p.size * 6e-6);
        let mut more = mine.clone();
        for f in &mine {
            for g in p.shape.beside[*f] {
                if g != NONE && of[g as usize].is_none() && dot(p.normal[*f], p.normal[g as usize]) > BEND && !seen.contains(&(g as usize)) && on(g as usize) {
                    seen.insert(g as usize);
                    more.push(g as usize);
                }
            }
        }
        // The cylinder is fitted again with each round of strips, so the few first ones do not have to place it alone.
        match cylinder(p, &more, way) {
            Some(c) if more.len() > mine.len() => (mine, found) = (more, c),
            _ => return Some((mine, found)),
        }
    }
}

/// A cone along an axis: its corners stand on two circles about one middle, or on one circle and its tip.
fn cone(p: &Part, tri: &[usize]) -> Option<Face> {
    let near = p.size * 1e-5 + 1e-3;
    let all: Vec<V> = tri.iter().flat_map(|i| p.tri[*i]).collect();
    for axis in 0..3 {
        let (u, w) = others(axis);
        let (lo, hi) = all.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[axis]), m.1.max(q[axis])));
        if hi - lo < 10. * near || all.iter().any(|q| q[axis] - lo > near && hi - q[axis] > near) || gap(p, tri, axis) >= 45. {
            continue;
        }
        // The middle and the radius of the corners at one end. A tip has no width.
        let ring = |place: f64| -> Option<([f64; 2], f64)> {
            let on: Vec<[f64; 2]> = all.iter().filter(|q| (q[axis] - place).abs() <= near).map(|q| [q[u], q[w]]).collect();
            let one = *on.first()?;
            if on.iter().all(|q| (q[0] - one[0]).hypot(q[1] - one[1]) <= near) {
                return Some((one, 0.));
            }
            circle(&on).filter(|c| c.2 <= near).map(|c| (c.0, c.1))
        };
        let (Some(a), Some(b)) = (ring(lo), ring(hi)) else { continue };
        if (a.0[0] - b.0[0]).hypot(a.0[1] - b.0[1]) > near || (a.1 - b.1).abs() < near {
            continue;
        }
        let mut at = [0.0f64; 3];
        at[u] = (a.0[0] + b.0[0]) / 2.;
        at[w] = (a.0[1] + b.0[1]) / 2.;
        at[axis] = (lo + hi) / 2.;
        let (a, b) = ((lo, 2. * a.1), (hi, 2. * b.1));
        return Some(Face::Cone { axis, at, ends: if a.1 > b.1 { [a, b] } else { [b, a] } });
    }
    None
}

/// The triangles that hang together with this one and lie in its plane.
fn plane(p: &Part, from: usize) -> Vec<usize> {
    let mut out = vec![from];
    let mut seen = std::collections::HashSet::from([from]);
    let mut at = 0;
    while at < out.len() {
        for g in p.shape.beside[out[at]] {
            if g != NONE && dot(p.normal[from], p.normal[g as usize]) > FLAT && seen.insert(g as usize) {
                out.push(g as usize);
            }
        }
        at += 1;
    }
    out
}

/// A flat face that leans: seen along the one axis that it runs along, or open when there is none.
fn slant(p: &Part, tri: &[usize]) -> Face {
    let out = p.normal[tri[0]];
    let Some(look) = (0..3).find(|a| out[*a].abs() < 1e-3) else { return Face::Open };
    let (u, w) = others(look);
    // Along the face, square to the axis.
    let mut way = [0.0f64; 3];
    way[u] = -out[w];
    way[w] = out[u];
    let all: Vec<V> = tri.iter().flat_map(|i| p.tri[*i]).collect();
    let least = all.iter().min_by(|a, b| dot(**a, way).total_cmp(&dot(**b, way)));
    let most = all.iter().max_by(|a, b| dot(**a, way).total_cmp(&dot(**b, way)));
    match (least, most) {
        (Some(a), Some(b)) => Face::Slant { look, out, ends: [*a, *b] },
        _ => Face::Open,
    }
}

/// Every face of the part, and the holes that its `Hole` faces point to.
pub fn find(p: &Part) -> (Vec<Found>, Vec<Hole>) {
    let holes = each_hole(&p.shape);
    let n = p.tri.len();
    let mut of: Vec<Option<usize>> = vec![None; n];
    let mut out: Vec<Found> = holes.iter().enumerate().map(|(k, _)| Found { face: Face::Hole(k), tri: vec![] }).collect();
    let mut pool: Vec<usize> = vec![];
    for i in 0..n {
        let m = p.places(i)[0];
        // The wall of a hole is told by its hole.
        let wall = holes.iter().position(|h| {
            let c = sub(m, h.at);
            let u = dot(c, h.along);
            let off = sub(c, along([0.; 3], h.along, u));
            (dot(off, off).sqrt() - h.across / 2.).abs() < h.across * 0.01 + 1e-3 && u.abs() <= h.long / 2. + 1e-3 && dot(p.normal[i], h.along).abs() < 0.1
        });
        if let Some(k) = wall {
            of[i] = Some(k);
            out[k].tri.push(i);
        }
    }
    let mut waits = vec![false; n];
    for i in 0..n {
        if of[i].is_some() || waits[i] || p.area[i] <= 0. {
            continue;
        }
        let s = surface(&p.shape, i);
        if let Form::Round { along: way, hole, .. } = s.form {
            let mine: Vec<usize> = s.faces.iter().map(|f| *f as usize).filter(|f| of[*f].is_none()).collect();
            if let Some((mine, (axis, at, r))) = whole(p, mine, way, &of) {
                mine.iter().for_each(|f| of[*f] = Some(out.len()));
                let full = gap(p, &mine, axis) < 179.;
                out.push(Found { face: Face::Round { axis, at, across: 2. * r, hole, full, tangent: false }, tri: mine });
                continue;
            }
        }
        let mine: Vec<usize> = plane(p, i).into_iter().filter(|f| of[*f].is_none()).collect();
        if let Some(axis) = axis_of(p.normal[i]) {
            mine.iter().for_each(|f| of[*f] = Some(out.len()));
            out.push(Found { face: Face::Flat { axis, place: p.tri[i][0][axis] }, tri: mine });
        } else {
            mine.iter().for_each(|f| waits[*f] = true);
            pool.push(i);
        }
    }
    // What leans is flat when nothing beside it goes on in a curve. A rounded corner that runs into it and a face along an axis are no curve of its own.
    let mut curved: Vec<usize> = vec![];
    for i in pool {
        if of[i].is_some() {
            continue;
        }
        let mine: Vec<usize> = plane(p, i).into_iter().filter(|f| of[*f].is_none()).collect();
        let bends = mine.iter().any(|f| p.shape.beside[*f].iter().any(|g| *g != NONE && !mine.contains(&(*g as usize)) && of[*g as usize].is_none() && dot(p.normal[*f], p.normal[*g as usize]) > BEND));
        if bends {
            curved.extend(mine);
        } else {
            mine.iter().for_each(|f| of[*f] = Some(out.len()));
            out.push(Found { face: slant(p, &mine), tri: mine });
        }
    }
    // The rest hangs together in lots: cones, and what has no name here.
    curved.sort_unstable();
    curved.dedup();
    let rest: std::collections::HashSet<usize> = curved.iter().copied().filter(|f| of[*f].is_none()).collect();
    for i in curved {
        if of[i].is_some() {
            continue;
        }
        let (mut lot, mut at) = (vec![i], 0);
        of[i] = Some(out.len());
        while at < lot.len() {
            for g in p.shape.beside[lot[at]] {
                if g != NONE && rest.contains(&(g as usize)) && of[g as usize].is_none() && dot(p.normal[lot[at]], p.normal[g as usize]) > BEND {
                    of[g as usize] = Some(out.len());
                    lot.push(g as usize);
                }
            }
            at += 1;
        }
        out.push(Found { face: cone(p, &lot).unwrap_or(Face::Open), tri: lot });
    }
    // A rounded corner that touches two flat faces needs no place for its middle.
    for k in 0..out.len() {
        let Face::Round { axis, at, across, .. } = out[k].face else { continue };
        let mut touched: Vec<usize> = vec![];
        for f in &out[k].tri {
            for g in p.shape.beside[*f] {
                let Some(o) = (g != NONE).then(|| of[g as usize]).flatten().filter(|o| *o != k && !touched.contains(o)) else { continue };
                let g = g as usize;
                let far = dot(sub(at, p.tri[g][0]), p.normal[g]).abs();
                if matches!(out[o].face, Face::Flat { .. } | Face::Slant { .. }) && p.normal[g][axis].abs() < 1e-3 && (far - across / 2.).abs() < across * 1e-3 + p.size * 2e-5 {
                    touched.push(o);
                }
            }
        }
        if let Face::Round { tangent, .. } = &mut out[k].face {
            *tangent = touched.len() > 1;
        }
    }
    (out, holes)
}
