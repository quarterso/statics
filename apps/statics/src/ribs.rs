//! Row 14: the ribs of a moulded part, found in its shape: `--rib find`.
//!
//! A rib is taken to be a web with two flat sides that face away from each other, parallel to within their draft. Both sides stand on a wall
//! at an inner edge, sharp or with a round, and the web is free at its far end. It is higher than it is thick, and at least twice as long as it
//! is thick. The outer walls of a box are no ribs: only one of their sides stands on the bottom. Over a flange or an ear both sides stand on something. Such a
//! web is marked with `ledge`, because its shape alone does not say whether it is a wall or a rib.

use quarter_solid::NONE;

use crate::facets::{along, cross, dot, sub, unit, Part, V};

pub struct Rib {
    /// At the foot, where it is thickest. A round at the foot is not counted.
    pub thick: f64,
    /// Over the wall that it stands on. Two when it stands on two walls and is free over both, such as a gusset in a corner.
    pub high: Vec<f64>,
    pub at: V,
    /// One side stands in a room, where another side looks back at it, and the other on a different flat where none does: a flange, an ear or an open plate.
    pub ledge: bool,
}

/// A foot of a flat side: the flat side that it stands on, and the edge at the end of the side itself.
struct Foot {
    base: usize,
    edge: (V, V),
}

struct Flats<'a> {
    part: &'a Part,
    /// Which flat side each triangle belongs to.
    of: Vec<usize>,
    /// The triangles of each flat side.
    all: Vec<Vec<usize>>,
}

const NOWHERE: usize = usize::MAX;

impl Flats<'_> {
    fn new(part: &Part) -> Flats<'_> {
        let mut f = Flats { part, of: vec![NOWHERE; part.tri.len()], all: vec![] };
        for i in 0..part.tri.len() {
            if f.of[i] != NOWHERE || part.area[i] <= 0. {
                continue;
            }
            f.of[i] = f.all.len();
            let (mut todo, mut mine) = (vec![i], vec![]);
            while let Some(t) = todo.pop() {
                mine.push(t);
                for g in part.shape.beside[t].iter().filter(|g| **g != NONE).map(|g| *g as usize) {
                    if f.of[g] == NOWHERE && part.area[g] > 0. && dot(part.normal[i], part.normal[g]) > 1. - 1e-6 {
                        f.of[g] = f.all.len();
                        todo.push(g);
                    }
                }
            }
            f.all.push(mine);
        }
        f
    }

    fn normal(&self, side: usize) -> V {
        self.part.normal[self.all[side][0]]
    }
    fn area(&self, side: usize) -> f64 {
        self.all[side].iter().map(|t| self.part.area[*t]).sum()
    }
    fn corners(&self, side: usize) -> Vec<V> {
        self.all[side].iter().flat_map(|t| self.part.tri[*t]).collect()
    }

    /// The flat side that a side stands on over this inner edge, straight or by way of a round: the largest one square to it.
    fn base(&self, side: usize, first: usize) -> Option<usize> {
        let own = self.normal(side);
        let turned = |s: usize| dot(self.normal(s), own);
        let (mut todo, mut seen) = (vec![first], vec![first]);
        while let Some(s) = todo.pop() {
            for t in &self.all[s] {
                for k in 0..3 {
                    let g = self.part.shape.beside[*t][k];
                    let next = if g == NONE { NOWHERE } else { self.of[g as usize] };
                    if next == NOWHERE || next == side || seen.contains(&next) {
                        continue;
                    }
                    // The strips of a round turn on a little at a time, and a chamfer once by half, away from the side and not past the wall.
                    let on = dot(self.normal(s), self.normal(next)) > 0.65 && turned(next) < turned(s) && turned(next) > -0.1;
                    if on && self.part.inner(*t, g as usize, self.part.tri[*t][k]) {
                        seen.push(next);
                        todo.push(next);
                    }
                }
            }
        }
        seen.into_iter().filter(|s| turned(*s).abs() < 0.35).max_by(|a, b| self.area(*a).total_cmp(&self.area(*b)))
    }

    fn feet(&self, side: usize) -> Vec<Foot> {
        let mut out = vec![];
        for t in &self.all[side] {
            for k in 0..3 {
                let g = self.part.shape.beside[*t][k];
                let next = if g == NONE { NOWHERE } else { self.of[g as usize] };
                let edge = (self.part.tri[*t][k], self.part.tri[*t][(k + 1) % 3]);
                if next == NOWHERE || next == side || !self.part.inner(*t, g as usize, edge.0) {
                    continue;
                }
                if let Some(base) = self.base(side, next) {
                    out.push(Foot { base, edge });
                }
            }
        }
        out
    }
}

/// What was measured of two sides from one of the walls that they stand on.
struct Seen {
    sides: (usize, usize),
    up: V,
    thick: f64,
    high: f64,
    long: f64,
    at: V,
    ledge: bool,
}

/// The ribs, and the webs that are too low or too thick to be taken for one.
pub fn find(part: &Part) -> (Vec<Rib>, Vec<Rib>) {
    let flats = Flats::new(part);
    let feet: Vec<Vec<Foot>> = (0..flats.all.len()).map(|s| flats.feet(s)).collect();
    // A little up from the foot and a little in, to be inside of the material.
    let bit = part.size * 1e-5;
    let mut seen: Vec<Seen> = vec![];
    // Whether a side that stands on the same base looks back at this one, as the opposite wall of a box does.
    let faced = |s: usize, base: usize| {
        let (out, from) = (flats.normal(s), part.tri[flats.all[s][0]][0]);
        (0..feet.len()).any(|o| dot(flats.normal(o), out) < -0.7 && dot(sub(part.tri[flats.all[o][0]][0], from), out) > 0. && feet[o].iter().any(|f| f.base == base))
    };
    for (a, own) in feet.iter().enumerate() {
        for foot in own {
            let up = flats.normal(foot.base);
            // A side that also ends under a wall is not free there: the rib goes from wall to wall that way.
            let shut = |s: usize| feet[s].iter().any(|f| dot(flats.normal(f.base), up) < -0.7);
            let out = flats.normal(a);
            let Some(across) = unit(along(out, up, -dot(out, up))).map(|v| v.map(|x| -x)) else { continue };
            if shut(a) {
                continue;
            }
            for share in [0.1, 0.5, 0.9] {
                let p = along(foot.edge.0, sub(foot.edge.1, foot.edge.0), share);
                let o = along(along(p, up, bit), across, bit);
                let Some((far, hit)) = part.next(o, across) else { continue };
                let b = flats.of[hit];
                if b == NOWHERE || b == a || dot(out, flats.normal(b)) > -0.94 || shut(b) {
                    continue;
                }
                let Some(other) = feet[b].iter().find(|f| dot(flats.normal(f.base), up) > 0.94) else { continue };
                let thick = far + bit;
                // Over the lower one of the two walls, up to the highest corner of the sides or to the top of a round end.
                let level = |s: usize| dot(part.tri[flats.all[s][0]][0], up);
                let from = level(foot.base).min(level(other.base));
                let corner = flats.corners(a).iter().chain(&flats.corners(b)).map(|c| dot(*c, up)).fold(f64::MIN, f64::max);
                let middle = along(o, across, thick / 2.);
                let top = part.next(middle, up).map_or(f64::MIN, |t| dot(middle, up) + t.0);
                // Through the end of a rib the look goes on from one outer wall of a box to the other. A web goes on along its length at least as far as it is thick.
                let run: f64 = unit(cross(up, out)).map_or(0., |way| [way, way.map(|x| -x)].iter().filter_map(|d| part.next(middle, *d)).map(|t| t.0).sum());
                if run < thick {
                    continue;
                }
                let span = |s: usize, way: V| {
                    let (lo, hi) = flats.corners(s).iter().map(|c| dot(*c, way)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
                    hi - lo
                };
                let (sides, high, long) = ((a.min(b), a.max(b)), corner.max(top) - from, span(a, cross(up, out)));
                // Two strips of the rounds at the foot face away from each other too. The flat of a rib is more than half of it.
                if span(a, up).min(span(b, up)) < high / 2. {
                    continue;
                }
                let ledge = foot.base != other.base && faced(a, foot.base) != faced(b, other.base);
                match seen.iter_mut().find(|s| s.sides == sides && dot(s.up, up) > 0.94) {
                    Some(s) => (s.thick, s.high, s.long, s.ledge) = (s.thick.max(thick), s.high.max(high), s.long.max(long), s.ledge || ledge),
                    None => seen.push(Seen { sides, up, thick, high, long, at: p, ledge }),
                }
            }
        }
    }
    let (mut ribs, mut low): (Vec<Rib>, Vec<Rib>) = (vec![], vec![]);
    // The numbers of a mesh are single precision: a ten thousandth of a mm is all that they hold.
    let round = |v: f64| (v * 1e4).round() / 1e4;
    let mut done: Vec<(usize, usize)> = vec![];
    for s in &seen {
        if done.contains(&s.sides) {
            continue;
        }
        done.push(s.sides);
        let same: Vec<&Seen> = seen.iter().filter(|t| t.sides == s.sides).collect();
        let thick = round(same.iter().map(|t| t.thick).fold(0., f64::max));
        let mut high: Vec<f64> = same.iter().map(|t| round(t.high)).collect();
        high.sort_by(f64::total_cmp);
        // A post or a boss is as wide as it is thick.
        if same.iter().any(|t| t.long < 2. * thick) {
            continue;
        }
        let is = high[0] > thick;
        let rib = Rib { thick, high, at: s.at, ledge: same.iter().any(|t| t.ledge) };
        if is { ribs.push(rib) } else { low.push(rib) }
    }
    (ribs, low)
}
