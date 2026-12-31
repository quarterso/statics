//! Row 25: a drawing made from a model: `statics part-drawing PART.step --title FILE.title [--callouts FILE.callouts] --to OUT.svg|OUT.dxf|OUT.pdf [--to ...] [--json]`.
//!
//! Three views in first or third angle, with hidden lines, and sizes that are measured on the model: the places of all flat faces along each axis, from one corner; each round hole with its width, depth and
//! place; the angle and the ends of a leaning flat face; round outsides, rounded corners and cones along an axis. The title block is the one of `statics title-block`. A face that leans in two directions, a ball, a
//! blend or a free shape is drawn and not dimensioned: then the drawing is not complete, and that is said.
//! With `--callouts FILE.callouts` the datums, the geometric tolerances and the placed sizes of that file stand on it (see `callouts`), and the sizes that they make basic are in a box.
//!
//! The command and the window both read a [`Model`] and lay it out with [`Model::sheet`], so what they draw cannot differ.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use quarter_solid::Hole;
use quarter_units::number;

use crate::callouts::{self, lean, Cell, Entry, Placed, Side, Span};
use crate::faces::{self, axis_of, others, Face, Found};
use crate::facets::{along, dot, sub, unit, Part, V};
use crate::job::Job;
use crate::margins::Say;
use crate::shop::{pass, write_new};
use crate::titleblock::{self, Title, Who};
use crate::verdict::{bad, Check};

const USAGE: &str = "usage: statics part-drawing PART.step --title FILE.title [--callouts FILE.callouts] --to OUT.svg|OUT.dxf|OUT.pdf [--to ...] [--json]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Visible,
    Hidden,
    Size,
    Frame,
    /// Datums, geometric tolerances and the boxes of basic sizes.
    Callout,
}

impl Ink {
    fn layer(self) -> &'static str {
        match self { Ink::Visible => "VISIBLE", Ink::Hidden => "HIDDEN", Ink::Size => "SIZES", Ink::Frame => "FRAME", Ink::Callout => "CALLOUTS" }
    }
    /// In mm.
    pub fn wide(self) -> f64 {
        match self { Ink::Visible | Ink::Frame => 0.5, _ => 0.25 }
    }
}

/// In mm on the paper, from its lower left corner.
#[derive(Clone, Default)]
pub struct Sheet {
    pub lines: Vec<([f64; 4], Ink)>,
    /// Place, height of the letters, words.
    pub words: Vec<(f64, f64, f64, String)>,
}

/// Which axis of the part runs to the right and which up, and from where a person looks.
struct View {
    name: &'static str,
    right: usize,
    up: usize,
    eye: V,
}

const FRONT: View = View { name: "front", right: 0, up: 2, eye: [0., -1., 0.] };
const TOP: View = View { name: "top", right: 0, up: 1, eye: [0., 0., 1.] };
const RIGHT: View = View { name: "right", right: 1, up: 2, eye: [1., 0., 0.] };

impl View {
    /// The axis along which a person looks.
    fn look(&self) -> usize {
        (0..3).find(|a| self.eye[*a] != 0.).unwrap_or(1)
    }
    fn axes(&self) -> (usize, usize) {
        (self.right, self.up)
    }
}

/// Pieces of the edges of one view, in mm of the part, each seen or hidden.
type Pieces = Vec<([f64; 4], bool)>;
/// Letters, and the room between a view and its sizes.
const LETTER: f64 = 3.;
const ROOM: f64 = 30.;

/// The edges of a view as short pieces, each seen or hidden. `flat`: the number of the flat face that each triangle belongs to. Two flat faces meet in an edge however little they lean.
/// None when `stop` said so. With `cut` the part ends at this place along x, is looked at along x from there, and what is hidden is left out, as in every section.
fn seen(p: &Part, v: &View, flat: &[Option<usize>], cut: Option<f64>, stop: &dyn Fn() -> bool) -> Option<Pieces> {
    let mut out: Pieces = vec![];
    let mut at: HashMap<[i64; 4], usize> = HashMap::new();
    for (a, b, from, to) in p.edges() {
        if stop() {
            return None;
        }
        let (from, to) = match cut {
            Some(c) => {
                let (x, y) = (from[0], to[0]);
                if x >= c && y >= c {
                    continue;
                }
                let on = |x: f64, y: f64| along(from, sub(to, from), (c - x) / (y - x));
                if x > c { (on(x, y), to) } else if y > c { (from, on(x, y)) } else { (from, to) }
            }
            None => (from, to),
        };
        let (na, nb) = (p.normal[a], p.normal[b]);
        // Seen from its edge a face counts as turned away.
        let (fa, fb) = (dot(na, v.eye) > 1e-4, dot(nb, v.eye) > 1e-4);
        let sharp = dot(na, nb) < 0.94 || matches!((flat[a], flat[b]), (Some(x), Some(y)) if x != y);
        if !sharp && fa == fb {
            continue;
        }
        let (e, long) = (sub(to, from), dot(sub(to, from), sub(to, from)).sqrt());
        // An edge along the look is a dot.
        if (e[v.right].hypot(e[v.up])) < p.size * 1e-6 {
            continue;
        }
        let n = ((long / p.size * 150.).ceil() as usize).clamp(1, 400);
        let away = unit([0, 1, 2].map(|k| na[k] + nb[k])).unwrap_or(na);
        // Coming from the edge itself, a little out of the material and a little towards the eye.
        let shown: Vec<bool> = (0..n).map(|i| {
            let m = along(from, e, (i as f64 + 0.5) / n as f64);
            let start = along(along(m, away, p.size * 2e-5), v.eye, p.size * 1e-5);
            // What stands in front of the cut is gone.
            (fa || fb) && p.next(start, v.eye).is_none_or(|h| cut.is_some_and(|c| start[0] + h.0 > c))
        }).collect();
        let mut i = 0;
        while i < n {
            let mut k = i;
            while k < n && shown[k] == shown[i] {
                k += 1;
            }
            let (s, t) = (along(from, e, i as f64 / n as f64), along(from, e, k as f64 / n as f64));
            let l = [s[v.right], s[v.up], t[v.right], t[v.up]];
            // Two edges behind each other are one line, and it is seen when one of them is.
            let r = l.map(|x| (x * 1000.).round() as i64);
            let key = if (r[0], r[1]) <= (r[2], r[3]) { r } else { [r[2], r[3], r[0], r[1]] };
            match at.get(&key) {
                Some(o) => out[*o].1 |= shown[i],
                None => {
                    at.insert(key, out.len());
                    out.push((l, shown[i]));
                }
            }
            i = k;
        }
    }
    if cut.is_some() {
        out.retain(|o| o.1);
    }
    // A hidden line under a seen one that it is a part of is not drawn.
    let seen: Vec<[f64; 4]> = out.iter().filter(|o| o.1).map(|o| o.0).collect();
    let on = |x: f64, y: f64, l: &[f64; 4]| {
        let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
        let long = dx * dx + dy * dy;
        let t = ((x - l[0]) * dx + (y - l[1]) * dy) / long;
        (-1e-6..=1. + 1e-6).contains(&t) && (x - l[0] - t * dx).hypot(y - l[1] - t * dy) < p.size * 1e-5
    };
    out.retain(|o| o.1 || !seen.iter().any(|l| on(o.0[0], o.0[1], l) && on(o.0[2], o.0[3], l)));
    Some(out)
}

/// The part cut open square to x: its letter, its place, the edges behind the cut, and the border of the cut material, as y and z.
struct Section {
    letter: String,
    at: f64,
    behind: Pieces,
    rim: Vec<[f64; 4]>,
}

/// Where the surface meets the plane at this place along x.
fn rim(p: &Part, at: f64) -> Vec<[f64; 4]> {
    let mut out = vec![];
    for t in &p.tri {
        let far = [0, 1, 2].map(|k| t[k][0] - at);
        let mut ends: Vec<V> = vec![];
        for k in 0..3 {
            let m = (k + 1) % 3;
            if (far[k] < 0.) != (far[m] < 0.) {
                ends.push(along(t[k], sub(t[m], t[k]), far[k] / (far[k] - far[m])));
            }
        }
        if let [a, b] = ends[..] {
            out.push([a[1], a[2], b[1], b[2]]);
        }
    }
    out
}

/// Lines at 45 degrees, `apart` from each other, over all that this border bounds.
fn hatch(rim: &[[f64; 4]], apart: f64) -> Vec<[f64; 4]> {
    // Turned by 45 degrees: along the lines, and across them.
    let turn = |x: f64, y: f64| ((x + y) * HALF, (y - x) * HALF);
    let all: Vec<((f64, f64), (f64, f64))> = rim.iter().map(|l| (turn(l[0], l[1]), turn(l[2], l[3]))).collect();
    let (lo, hi) = all.iter().fold((f64::MAX, f64::MIN), |m, l| (m.0.min(l.0 .1).min(l.1 .1), m.1.max(l.0 .1).max(l.1 .1)));
    let mut out = vec![];
    if !(hi > lo && apart > 0.) {
        return out;
    }
    let count = ((hi - lo) / apart).min(4000.) as usize;
    for i in 0..=count {
        let at = lo + (i as f64 + 0.5) * apart;
        let mut meets: Vec<f64> = all.iter().filter(|(a, b)| (a.1 < at) != (b.1 < at)).map(|(a, b)| a.0 + (b.0 - a.0) * (at - a.1) / (b.1 - a.1)).collect();
        // Out of a closed border it comes as often as it goes in.
        if meets.len() % 2 == 1 {
            continue;
        }
        meets.sort_by(f64::total_cmp);
        for w in meets.chunks(2).filter(|w| w[1] - w[0] > apart * 1e-3) {
            let back = |t: f64| ((t - at) * HALF, (t + at) * HALF);
            let (a, b) = (back(w[0]), back(w[1]));
            out.push([a.0, a.1, b.0, b.1]);
        }
    }
    out
}

/// Numbers that are the same to a hundredth of a mm are one. A basic one and one with a tolerance stay two.
fn once(v: Vec<(f64, bool)>) -> Vec<(f64, bool)> {
    let mut out: Vec<(f64, bool)> = vec![];
    for basic in [false, true] {
        let mut some: Vec<f64> = v.iter().filter(|x| x.1 == basic).map(|x| x.0).collect();
        some.sort_by(f64::total_cmp);
        some.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        out.extend(some.into_iter().map(|x| (x, basic)));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// A size as it is written: to a hundredth, since the numbers of the mesh are single precision.
pub fn size(v: f64) -> String {
    let t = format!("{:.2}", v + 0.);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// How wide words are at most, in the letters of the sheet.
fn long(t: &str) -> f64 {
    t.chars().count() as f64 * LETTER * 0.75
}

fn boxed(s: &mut Sheet, [x, y, a, b]: [f64; 4], ink: Ink) {
    for l in [[x, y, a, y], [a, y, a, b], [a, b, x, b], [x, b, x, y]] {
        s.lines.push((l, ink));
    }
}

fn ring(s: &mut Sheet, x: f64, y: f64, r: f64) {
    let at = |k: usize| { let a = k as f64 / 16. * std::f64::consts::TAU; (x + r * a.cos(), y + r * a.sin()) };
    for k in 0..16 {
        let (a, b) = (at(k), at(k + 1));
        s.lines.push(([a.0, a.1, b.0, b.1], Ink::Callout));
    }
}

/// How high a frame is, and a sign in it.
const HIGH: f64 = 6.;

/// The sign of a kind of tolerance about this middle, in a square of 4 mm.
fn sign(s: &mut Sheet, kind: &str, x: f64, y: f64) {
    let mut lines: Vec<[f64; 4]> = vec![];
    match kind {
        "straightness" => lines.push([-2., 0., 2., 0.]),
        "flatness" => lines.extend([[-2., -1., 1., -1.], [1., -1., 2., 1.], [2., 1., -1., 1.], [-1., 1., -2., -1.]]),
        "circularity" => ring(s, x, y, 1.6),
        "cylindricity" => {
            ring(s, x, y, 1.1);
            lines.extend([[-2., -1.6, -0.6, 1.9], [0.6, -1.9, 2., 1.6]]);
        }
        "parallelism" => lines.extend([[-1.6, -1.8, 0.2, 1.8], [-0.2, -1.8, 1.6, 1.8]]),
        "perpendicularity" => lines.extend([[-2., -1.6, 2., -1.6], [0., -1.6, 0., 1.8]]),
        "angularity" => lines.extend([[-2., -1.4, 2., -1.4], [-2., -1.4, 1.4, 1.6]]),
        "position" => {
            ring(s, x, y, 1.2);
            lines.extend([[-2., 0., 2., 0.], [0., -2., 0., 2.]]);
        }
        "profile of a line" | "profile of a surface" => {
            let at = |k: usize| { let a = k as f64 / 8. * std::f64::consts::PI; (1.8 * a.cos(), 1.8 * a.sin() - 0.9) };
            lines.extend((0..8).map(|k| { let (a, b) = (at(k), at(k + 1)); [a.0, a.1, b.0, b.1] }));
            if kind == "profile of a surface" {
                lines.push([-1.8, -0.9, 1.8, -0.9]);
            }
        }
        // An arrow for a runout, and two on one foot for a total one.
        _ => {
            let two = kind == "total runout";
            let feet: Vec<f64> = if two { vec![-1.3, 0.7] } else { vec![-0.4] };
            for d in feet {
                lines.extend([[d - 0.9, -1.7, d + 1.2, 1.7], [d + 1.2, 1.7, d + 0.2, 1.1], [d + 1.2, 1.7, d + 1.2, 0.6]]);
            }
            if two {
                lines.push([-2.2, -1.7, -0.2, -1.7]);
            }
        }
    }
    s.lines.extend(lines.into_iter().map(|l| ([x + l[0], y + l[1], x + l[2], y + l[3]], Ink::Callout)));
}

fn cell_width(c: &Cell) -> f64 {
    match c {
        Cell::Sign(_) => HIGH,
        Cell::Zone(a, ring, z) => 2. + long(a) + if ring.is_some() { 5. } else { 0. } + long(z),
        Cell::Datum(d) => (2. + long(d)).max(HIGH),
    }
}

fn entry_size(e: &Entry) -> (f64, f64) {
    let wide = e.frames.iter().map(|f| f.iter().map(cell_width).sum::<f64>()).fold(e.head.as_ref().map_or(HIGH, |h| long(h)), f64::max);
    (wide, HIGH * (e.frames.len() + usize::from(e.head.is_some()) + usize::from(e.datum.is_some())) as f64 + 2.)
}

/// One feature's size, frames and datum with their upper left corner here, and the leader to the feature. It goes down beside the frames, at `beside`, as far as `foot`.
fn entry(s: &mut Sheet, e: &Entry, (x, top): (f64, f64), beside: f64, foot: f64, to: (f64, f64)) {
    let mut y = top;
    if let Some(h) = &e.head {
        y -= HIGH;
        s.words.push((x + 1., y + 1.5, LETTER, h.clone()));
    }
    for f in &e.frames {
        y -= HIGH;
        let mut at = x;
        for c in f {
            let wide = cell_width(c);
            boxed(s, [at, y, at + wide, y + HIGH], Ink::Callout);
            match c {
                Cell::Sign(k) => sign(s, k, at + wide / 2., y + HIGH / 2.),
                Cell::Zone(a, r, z) => {
                    s.words.push((at + 1., y + 1.5, LETTER, a.clone()));
                    if let Some(r) = r {
                        let m = at + 1. + long(a) + 2.5;
                        ring(s, m, y + HIGH / 2., 2.2);
                        s.words.push((m - 1.2, y + 1.7, LETTER * 0.8, r.to_string()));
                        s.words.push((m + 2.5, y + 1.5, LETTER, z.clone()));
                    }
                }
                Cell::Datum(d) => s.words.push((at + 1.5, y + 1.5, LETTER, d.clone())),
            }
            at += wide;
        }
    }
    if let Some(d) = &e.datum {
        y -= HIGH;
        let wide = cell_width(&Cell::Datum(d.clone()));
        boxed(s, [x, y, x + wide, y + HIGH], Ink::Callout);
        s.words.push((x + 1.5, y + 1.5, LETTER, d.clone()));
    }
    // From the left end of what stands lowest. A datum by itself ends in its triangle, and a frame in an arrow.
    let from = (beside, foot);
    for l in [[x, y + HIGH / 2., beside, y + HIGH / 2.], [beside, y + HIGH / 2., beside, foot], [beside, foot, to.0, to.1]] {
        s.lines.push((l, Ink::Callout));
    }
    let (dx, dy) = (from.0 - to.0, from.1 - to.1);
    let far = dx.hypot(dy).max(1e-9);
    let (dx, dy) = (dx / far, dy / far);
    let (deep, half) = if e.frames.is_empty() { (2.2, 1.3) } else { (2.5, 0.45) };
    let (a, b) = ((to.0 + dx * deep - dy * half, to.1 + dy * deep + dx * half), (to.0 + dx * deep + dy * half, to.1 + dy * deep - dx * half));
    let corners = if e.frames.is_empty() {
        // The foot of the triangle lies on the feature.
        let (tip, f, g) = ((to.0 + dx * deep, to.1 + dy * deep), (to.0 - dy * half, to.1 + dx * half), (to.0 + dy * half, to.1 - dx * half));
        [tip, f, g]
    } else {
        [to, a, b]
    };
    for k in 0..3 {
        let (m, n) = (corners[k], corners[(k + 1) % 3]);
        s.lines.push(([m.0, m.1, n.0, n.1], Ink::Callout));
    }
}

const HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// The ways in which a leader leaves a whole circle.
const ALL: [(f64, f64); 4] = [(HALF, HALF), (-HALF, HALF), (HALF, -HALF), (-HALF, -HALF)];

/// Words on a leader from the edge of something round, in one of these ways: the first place about it where no other words stand.
fn label(s: &mut Sheet, taken: &mut Vec<[f64; 4]>, (x, y): (f64, f64), r: f64, ways: &[(f64, f64)], text: &str) {
    let wide = long(text);
    let mut last: Option<([f64; 4], f64, f64, [f64; 4])> = None;
    'search: for step in 0..8 {
        for (dx, dy) in ways.iter().copied() {
            let out: f64 = (4. + 5. * step as f64) / HALF;
            let (fx, fy) = (x + dx * r, y + dy * r);
            let (tx, ty) = (fx + dx * out, fy + dy * out);
            let left = if dx >= 0. { tx + 0.5 } else { tx - 0.5 - wide };
            let room = [left, ty - 0.5, left + wide, ty + LETTER + 0.5];
            let free = !taken.iter().any(|o| room[0] < o[2] && o[0] < room[2] && room[1] < o[3] && o[1] < room[3]);
            if free || last.is_none() {
                last = Some(([fx, fy, tx, ty], left, ty, room));
            }
            if free {
                break 'search;
            }
        }
    }
    if let Some((line, left, ty, room)) = last {
        taken.push(room);
        s.lines.push((line, Ink::Size));
        s.words.push((left, ty, LETTER, text.to_string()));
    }
}

/// From the middle of a rounded corner to the middle of its arc, as it is seen.
fn bow(p: &Part, tri: &[usize], hole: bool, v: &View) -> (f64, f64) {
    let (x, y) = tri.iter().fold((0.0f64, 0.0f64), |m, i| (m.0 + p.normal[*i][v.right] * p.area[*i], m.1 + p.normal[*i][v.up] * p.area[*i]));
    let far = x.hypot(y).max(1e-12) * if hole { -1. } else { 1. };
    (x / far, y / far)
}

/// A size between two features. `ends`, on the paper: for each its place along the size, and from where to where the feature reaches across it. `line`: where the
/// line of the size stands. Words that have no room between the arrows go beyond them.
fn span(s: &mut Sheet, taken: &mut Vec<[f64; 4]>, d: &Span, ends: [[f64; 3]; 2], line: f64, (w, h): (f64, f64)) -> Result<(), String> {
    let level = matches!(d.side, Side::Above | Side::Below);
    let out: f64 = if matches!(d.side, Side::Above | Side::Right) { 1. } else { -1. };
    let at = |t: f64, c: f64| if level { [t, c] } else { [c, t] };
    let mut lines: Vec<[f64; 4]> = vec![];
    let mut add = |a: [f64; 2], b: [f64; 2]| lines.push([a[0], a[1], b[0], b[1]]);
    for e in ends {
        add(at(e[0], if out > 0. { e[2] + 1. } else { e[1] - 1. }), at(e[0], line + out * 1.5));
    }
    let (p, q) = (ends[0][0].min(ends[1][0]), ends[0][0].max(ends[1][0]));
    let wide = long(&d.text);
    let need = if level { wide + 2. } else { LETTER + 2. };
    let inside = q - p >= need + 6.;
    let (x, y) = if inside {
        let mid = (p + q) / 2.;
        add(at(p, line), at(mid - need / 2., line));
        add(at(mid + need / 2., line), at(q, line));
        if level { (mid - wide / 2., line - LETTER / 2.) } else { (line - wide / 2., mid - LETTER / 2.) }
    } else {
        add(at(p - 6., line), at(q + 6., line));
        if level { (q + 7., line - LETTER / 2.) } else { (line - wide / 2., q + 7.) }
    };
    let way: f64 = if inside { 1. } else { -1. };
    for (tip, way) in [(p, way), (q, -way)] {
        let (a, b, c) = (at(tip, line), at(tip + way * 2.5, line + 0.45), at(tip + way * 2.5, line - 0.45));
        add(a, b);
        add(b, c);
        add(c, a);
    }
    let room = [x - 0.5, y - 0.5, x + wide + 0.5, y + LETTER + 0.5];
    // Inside the frame, and over the title block and the list of changes.
    let fits = |x: f64, y: f64| x > EDGE + 1. && x < w - EDGE - 1. && y > EDGE + BLOCK + 1. && y < h - EDGE - 1.;
    if !lines.iter().chain([&room]).all(|l| fits(l[0], l[1]) && fits(l[2], l[3])) {
        return Err(format!("the size {} runs off the sheet or into the title block. Put its line closer to the view, or take a larger sheet.", d.name));
    }
    taken.push(room);
    s.lines.extend(lines.into_iter().map(|l| (l, Ink::Size)));
    s.words.push((x, y, LETTER, d.text.clone()));
    Ok(())
}

/// The room between the edge of the paper and the frame, and how high the title block is.
const EDGE: f64 = 10.;
const BLOCK: f64 = 48.;

/// Where the front, the top and the right view stand on a sheet of this size, each by its lower left corner. Refused when they or their callouts have no room.
fn stand(p: &Part, k: f64, third: bool, (w, h): (f64, f64), placed: &Placed) -> Result<[(f64, f64); 3], String> {
    let whole = sub(p.shape.high.map(f64::from), p.shape.low.map(f64::from));
    let (edge, block) = (EDGE, BLOCK);
    let (fw, fh, d) = (whole[0] * k, whole[2] * k, whole[1] * k);
    // The front view in the middle of its corner; the top above it in third angle and below in first, the right one to the right or to the left.
    // Over each view stands what is called out on it.
    let over = |look: usize| placed.entries.iter().filter(|e| e.look == look).map(|e| entry_size(e).1).sum::<f64>();
    let (lower, upper) = if third { (over(1).max(over(0)), over(2)) } else { (over(2), over(1).max(over(0))) };
    let (wide, high) = (fw + d + 3. * ROOM, fh + d + 3. * ROOM + lower + upper);
    if wide > w - 2. * edge || high > h - 2. * edge - block {
        return Err(format!("the views need {} x {} mm and the sheet has {} x {} mm for them. Take a larger sheet or a smaller scale.", number(wide), number(high), number(w - 2. * edge), number(h - 2. * edge - block)));
    }
    let (left, low) = (edge + ROOM, edge + block + ROOM);
    let front = if third { (left, low) } else { (left + d + ROOM, low + d + ROOM + lower) };
    let top = if third { (front.0, front.1 + fh + ROOM + lower) } else { (front.0, low) };
    let right = if third { (front.0 + fw + ROOM, front.1) } else { (left, front.1) };
    for v in [FRONT, TOP, RIGHT] {
        for e in placed.entries.iter().filter(|e| e.look == v.look()) {
            let (wide, has) = (entry_size(e).0, whole[v.right] * k + ROOM - 12.);
            if wide > has {
                return Err(format!("the callouts over the {} view are {} mm wide and have {} mm of room. Take a larger scale.", v.name, number(wide), number(has)));
            }
        }
    }
    Ok([front, top, right])
}

/// The lines and the words of the sheet, the sizes on it as words, and how many triangles belong to faces without a size.
fn draw(m: &Model, t: &Title, placed: &Placed, views: &[(f64, f64); 3], edges: [&Pieces; 3], section: Option<&Section>) -> Result<(Sheet, Vec<String>, usize), String> {
    let (p, found, holes) = (&m.part, &m.found[..], &m.holes[..]);
    let mut s = Sheet::default();
    let k = t.scale;
    let (lo, hi) = (p.shape.low.map(f64::from), p.shape.high.map(f64::from));
    let whole = sub(hi, lo);
    let (w, h) = t.size;
    let (edge, block) = (EDGE, BLOCK);
    // Over each view stands what is called out on it.
    let over = |look: usize| placed.entries.iter().filter(|e| e.look == look).map(|e| entry_size(e).1).sum::<f64>();
    // The places of the flat faces along each axis, and of the ends of cones.
    let mut flats: [Vec<(f64, bool)>; 3] = Default::default();
    let mut open = 0usize;
    let basic = |face: usize, axis: usize, x: f64| placed.places.iter().any(|b| b.2 == face && b.0 == axis && (b.1 - x).abs() < 0.01);
    // The automatic place of a face is left out when a placed size gives it.
    let given = |face: usize, axis: usize| placed.hidden.contains(&(axis, face));
    let tol = |face: usize| placed.widths.iter().find(|w| w.0 == face).map_or(String::new(), |w| format!(" {}", w.1));
    for (i, f) in found.iter().enumerate() {
        match &f.face {
            Face::Flat { axis, .. } if given(i, *axis) => {}
            Face::Flat { axis, place } => { let x = place - lo[*axis]; flats[*axis].push((x, basic(i, *axis, x))) }
            Face::Cone { axis, ends, .. } => flats[*axis].extend(ends.map(|e| (e.0 - lo[*axis], false))),
            Face::Open => open += f.tri.len(),
            _ => {}
        }
    }
    let mut told = vec![];
    for (n, v) in [FRONT, TOP, RIGHT].into_iter().enumerate() {
        let at = views[n];
        let place = |x: f64, y: f64| (at.0 + (x - lo[v.right]) * k, at.1 + (y - lo[v.up]) * k);
        for (l, shown) in edges[n] {
            let ((a, b), (c, d)) = (place(l[0], l[1]), place(l[2], l[3]));
            s.lines.push(([a, b, c, d], if *shown { Ink::Visible } else { Ink::Hidden }));
        }
        let look = v.look();
        let mine: Vec<(usize, &Hole)> = holes.iter().enumerate().filter(|h| axis_of(h.1.along) == Some(look)).collect();
        let mut taken: Vec<[f64; 4]> = vec![];
        if let Some(c) = section {
            let top = at.1 + whole[v.up] * k;
            if v.name == "right" {
                for l in c.rim.iter() {
                    let (a, b) = (place(l[0], l[1]), place(l[2], l[3]));
                    s.lines.push(([a.0, a.1, b.0, b.1], Ink::Visible));
                }
                for l in hatch(&c.rim, 3. / k) {
                    let (a, b) = (place(l[0], l[1]), place(l[2], l[3]));
                    s.lines.push(([a.0, a.1, b.0, b.1], Ink::Size));
                }
                let (text, y) = (format!("SECTION {0}-{0}", c.letter), top + 2. + over(look));
                taken.push([at.0, y - 0.5, at.0 + long(&text), y + LETTER + 0.5]);
                s.words.push((at.0, y, LETTER, text));
            } else if v.name == "front" {
                // Where it is cut, and which way it is looked at: along x, away from the eye.
                let (x, low, high) = (place(c.at, 0.).0, at.1 - 4., top + 4.);
                let mut y = low;
                for (n, dash) in [6., 1.5].into_iter().cycle().enumerate() {
                    if y >= high || n > 2000 {
                        break;
                    }
                    s.lines.push(([x, y, x, (y + dash).min(high)], Ink::Size));
                    y += dash + 1.5;
                }
                for y in [low, high] {
                    for l in [[x, y, x - 6., y], [x - 6., y, x - 3.5, y + 0.8], [x - 3.5, y + 0.8, x - 3.5, y - 0.8], [x - 3.5, y - 0.8, x - 6., y]] {
                        s.lines.push((l, Ink::Visible));
                    }
                    let room = [x + 1., y - LETTER / 2., x + 1. + long(&c.letter), y + LETTER / 2.];
                    s.words.push((room[0], room[1], LETTER, c.letter.clone()));
                    taken.push(room);
                }
            }
        }
        // The placed sizes first, so that no other words are put on them.
        for d in placed.spans.iter().filter(|d| d.look == look) {
            let level = d.axis == v.right;
            let ends = d.ends.map(|e| if level { [place(e[0], 0.).0, place(0., e[1]).1, place(0., e[2]).1] } else { [place(0., e[0]).1, place(e[1], 0.).0, place(e[2], 0.).0] });
            let line = match d.side {
                Side::Above => at.1 + whole[v.up] * k + d.off,
                Side::Below => at.1 - d.off,
                Side::Right => at.0 + whole[v.right] * k + d.off,
                Side::Left => at.0 - d.off,
            };
            span(&mut s, &mut taken, d, ends, line, t.size)?;
        }
        // Each axis is dimensioned once: x and z on the front, y on the top. Holes in the view where they are round.
        let (mut across, mut upward): (Vec<(f64, bool)>, Vec<(f64, bool)>) = (vec![], vec![]);
        let mut middle = |face: usize, at: V| {
            let (x, y) = (at[v.right] - lo[v.right], at[v.up] - lo[v.up]);
            if !given(face, v.right) {
                across.push((x, basic(face, v.right, x)));
            }
            if !given(face, v.up) {
                upward.push((y, basic(face, v.up, y)));
            }
        };
        // The faces of the holes stand first among all faces, in the same order.
        mine.iter().for_each(|h| middle(h.0, h.1.at));
        for (i, f) in found.iter().enumerate() {
            match &f.face {
                Face::Round { axis, at, full, tangent, .. } if *axis == look && (*full || !*tangent) => middle(i, *at),
                Face::Cone { axis, at, .. } if *axis == look => middle(i, *at),
                Face::Slant { look: l, ends, .. } if *l == look => ends.iter().for_each(|e| middle(i, *e)),
                _ => {}
            }
        }
        match v.name {
            "front" => {
                across.extend(&flats[0]);
                upward.extend(&flats[2]);
            }
            "top" => upward.extend(&flats[1]),
            _ => {}
        }
        // Places along the bottom and along the left side, from the corner of the part. One that has no room goes a row further out.
        let mut rows: Vec<f64> = vec![];
        for (x, boxes) in once(across) {
            let text = size(x);
            let (px, half) = (at.0 + x * k, text.len() as f64 * LETTER * 0.3 + 0.7);
            let row = rows.iter().position(|end| px - half > *end).unwrap_or(rows.len());
            if row == rows.len() { rows.push(0.) }
            rows[row] = px + half;
            let y = at.1 - 6. - row as f64 * (LETTER + 1.5);
            s.lines.push(([px, at.1 - 1.5, px, y], Ink::Size));
            s.words.push((px - half + 0.7, y - LETTER - 0.5, LETTER, text.clone()));
            if boxes {
                boxed(&mut s, [px - half, y - LETTER - 1.2, px + half, y - 0.1], Ink::Callout);
            }
            told.push(format!("{} view, {} {text}{}", v.name, ["x", "y", "z"][v.right], if boxes { " basic" } else { "" }));
        }
        let mut last = f64::MIN;
        for (y, boxes) in once(upward) {
            let text = size(y);
            // Pushed up when the one below needs the room.
            let py = at.1 + y * k;
            let ty = py.max(last + LETTER + 1.);
            last = ty;
            s.lines.push(([at.0 - 1.5, py, at.0 - 6., py], Ink::Size));
            s.lines.push(([at.0 - 6., py, at.0 - 9., ty], Ink::Size));
            let begin = at.0 - 10. - text.len() as f64 * LETTER * 0.6;
            s.words.push((begin, ty - LETTER / 3., LETTER, text.clone()));
            if boxes {
                boxed(&mut s, [begin - 0.6, ty - LETTER / 3. - 0.6, at.0 - 9.2, ty + LETTER * 0.75], Ink::Callout);
            }
            told.push(format!("{} view, {} {text}{}", v.name, ["x", "y", "z"][v.up], if boxes { " basic" } else { "" }));
        }
        for (n, h) in &mine {
            let (x, y) = place(h.at[v.right], h.at[v.up]);
            let r = h.across / 2. * k;
            for l in [[x - r - 1.5, y, x + r + 1.5, y], [x, y - r - 1.5, x, y + r + 1.5]] {
                s.lines.push((l, Ink::Size));
            }
            let through = (h.long - whole[look]).abs() < 0.01;
            let text = format!("Ø{}{}{}", size(h.across), tol(*n), if through { " THRU".to_string() } else { format!(" DEPTH {}", size(h.long)) });
            told.push(format!("{} view, {text}", v.name));
            // Over a frame it is written there.
            if !found.iter().enumerate().any(|(i, f)| f.face == Face::Hole(*n) && placed.sized.contains(&i)) {
                label(&mut s, &mut taken, (x, y), r, &ALL, &text);
            }
        }
        // Round outsides, rounded corners and cones, those that are alike as one.
        let mut alike: Vec<(V, f64, String, usize, Vec<(f64, f64)>)> = vec![];
        for (i, f) in found.iter().enumerate() {
            let (at, across, text, loose): (V, f64, String, bool) = match &f.face {
                Face::Round { axis, at, across, full, tangent, .. } if *axis == look => (*at, *across, if *full { format!("Ø{}{}", size(*across), tol(i)) } else { format!("R{}", size(across / 2.)) }, !*full && *tangent),
                Face::Cone { axis, at, ends, .. } if *axis == look => (*at, ends[0].1, format!("CONE Ø{} TO Ø{}", size(ends[0].1), size(ends[1].1)), false),
                _ => continue,
            };
            if placed.sized.contains(&i) {
                told.push(format!("{} view, {text}", v.name));
                continue;
            }
            let ways = match &f.face { Face::Round { hole, full: false, .. } => vec![bow(p, &f.tri, *hole, &v)], _ => ALL.to_vec() };
            // Corners of one radius wherever they are, and the rest about one middle.
            match alike.iter_mut().find(|a| a.2 == text && (loose || (a.0[v.right] - at[v.right]).hypot(a.0[v.up] - at[v.up]) < 0.01)) {
                Some(a) => a.3 += 1,
                None => alike.push((at, across, text, 1, ways)),
            }
        }
        for (at, across, text, n, ways) in alike {
            let (x, y) = place(at[v.right], at[v.up]);
            let text = if n > 1 { format!("{n}X {text}") } else { text };
            told.push(format!("{} view, {text}", v.name));
            label(&mut s, &mut taken, (x, y), across / 2. * k, &ways, &text);
        }
        for (i, f) in found.iter().enumerate() {
            let Face::Slant { look: l, out, ends } = &f.face else { continue };
            if *l != look {
                continue;
            }
            let text = format!("{}°", size(lean(look, *out)));
            let is_basic = placed.angles.contains(&i);
            let (a, b) = (place(ends[0][v.right], ends[0][v.up]), place(ends[1][v.right], ends[1][v.up]));
            // A level line at the lower end, and the angle beside it, outside of the material.
            let (low, high) = if a.1 < b.1 { (a, b) } else { (b, a) };
            let side: f64 = if high.0 > low.0 { 1. } else { -1. };
            s.lines.push(([low.0, low.1, low.0 + side * 12., low.1], Ink::Size));
            let (mx, my) = ((a.0 + b.0) / 2. + out[v.right] * 3., (a.1 + b.1) / 2. + out[v.up] * 3.);
            let left = if out[v.right] < 0. { mx - long(&text) } else { mx };
            s.words.push((left, my, LETTER, text.clone()));
            taken.push([left, my - 0.5, left + long(&text), my + LETTER + 0.5]);
            if is_basic {
                boxed(&mut s, [left - 0.6, my - 0.7, left + long(&text), my + LETTER + 0.6], Ink::Callout);
            }
            told.push(format!("{} view, slant {text}{}", v.name, if is_basic { " basic" } else { "" }));
        }
        // What is called out stands over the view, one under the other.
        let mut top = at.1 + (whole[v.up] * k) + 2. + over(look);
        let mut left = placed.entries.iter().filter(|e| e.look == look).count();
        for e in placed.entries.iter().filter(|e| e.look == look) {
            left -= 1;
            let high = entry_size(e).1;
            entry(&mut s, e, (at.0, top), at.0 - 2. - 1.5 * left as f64, at.1 + whole[v.up] * k + 1., place(e.to[v.right], e.to[v.up]));
            top -= high;
        }
    }
    let slanted = holes.iter().filter(|h| axis_of(h.along).is_none()).count();
    // The frame, the title block at the lower right, and the changes at the lower left.
    let frame = |s: &mut Sheet, x: f64, y: f64, a: f64, b: f64| {
        for l in [[x, y, a, y], [a, y, a, b], [a, b, x, b], [x, b, x, y]] {
            s.lines.push((l, Ink::Frame));
        }
    };
    frame(&mut s, edge, edge, w - edge, h - edge);
    let (bx, bw) = (w - edge - 170., 170.);
    frame(&mut s, bx, edge, bx + bw, edge + block);
    let who = |p: &Option<Who>| p.as_ref().map_or("-".to_string(), |p| format!("{} {}", p.0, p.1));
    let rows = [
        [format!("PART NO. {}", t.number), format!("REV {}", t.revision)],
        [format!("TITLE {}", t.title), format!("SHEET {}", t.sheet)],
        [format!("MATERIAL {}", t.material), format!("SCALE {}", t.scale_text)],
        [format!("TOLERANCES {}", t.tolerance), format!("{} ANGLE PROJECTION", if t.third { "THIRD" } else { "FIRST" })],
        [format!("DRAWN {}", who(&t.drafter)), "ALL SIZES IN MM".to_string()],
        [format!("CHECKED {}", who(&t.checker)), format!("APPROVED {}", who(&t.approver))],
    ];
    for (n, r) in rows.iter().enumerate() {
        let y = edge + block - 8. * (n as f64 + 1.);
        if n < 5 {
            s.lines.push(([bx, y, bx + bw, y], Ink::Frame));
        }
        s.words.push((bx + 2., y + 2.5, LETTER, r[0].clone()));
        s.words.push((bx + 102., y + 2.5, LETTER, r[1].clone()));
    }
    s.lines.push(([bx + 100., edge, bx + 100., edge + block], Ink::Frame));
    if t.is_draft() {
        s.words.push((bx + 148., edge + block - 5.5, LETTER, "DRAFT".into()));
    }
    if open + slanted > 0 {
        s.words.push((edge + 2., edge + block + 1.5, LETTER, "NOT EVERY FACE HAS ITS SIZE".into()));
    }
    // The newest changes stand lowest, as many as there is room for.
    let room = ((block - 8.) / 5.) as usize;
    if t.changes.len() > room {
        return Err(format!("the sheet has room for {room} changes and {} are listed. Leave the oldest out.", t.changes.len()));
    }
    for (n, c) in t.changes.iter().rev().enumerate() {
        s.words.push((edge + 2., edge + 2. + 5. * n as f64, LETTER, format!("{}  {}  {}  {}", c.revision, c.what, c.who.1, c.who.0)));
    }
    s.words.push((edge + 2., edge + block - 5., LETTER, "REV  CHANGE  DATE  BY".into()));
    Ok((s, told, open + slanted))
}

/// The scales that are taken by themselves, the largest first (ISO 5455).
pub const SCALES: [&str; 13] = ["50:1", "20:1", "10:1", "5:1", "2:1", "1:1", "1:2", "1:5", "1:10", "1:20", "1:50", "1:100", "1:200"];

/// A part that was read, its faces, and once they were worked out the edges of its three views. Laying it out on a sheet is quick then.
pub struct Model {
    /// The name of its file and the SHA-256 of it, to say later whether an issue was made from this very part.
    pub source: (String, String),
    part: Part,
    found: Vec<Found>,
    holes: Vec<Hole>,
    edges: OnceLock<[Pieces; 3]>,
    /// The section that was asked for last: working it out takes as long as a view.
    section: Mutex<Option<Arc<Section>>>,
}

/// A face, a hole or a round of the part, or some that are alike, for a list to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// As a person reads it: "4 holes Ø4.5 along z".
    pub label: String,
    /// As a callout names it: "holes z 4.5". None: no datum and no tolerance can stand on it here.
    pub words: Option<String>,
    /// The axis along which it is looked at.
    pub look: usize,
    /// Its places in the part, and how far it reaches about each of them, in mm of the part.
    pub marks: Vec<(V, f64)>,
}

/// A drawing that is made: the sheet, and what is said of it.
pub struct Made {
    pub sheet: Sheet,
    /// Wide and high, in mm.
    pub size: (f64, f64),
    pub told: Vec<String>,
    pub checks: Vec<Check>,
    pub notes: Vec<String>,
    /// Where the front, the top and the right view stand, the scale, and the lower corner of the part.
    views: [(f64, f64); 3],
    scale: f64,
    lo: V,
    hi: V,
    /// How high the callouts over the view along each axis are.
    over: [f64; 3],
}

impl Made {
    /// Where a place of the part lies on the sheet, in mm from its lower left corner, in the view that looks along this axis.
    pub fn on(&self, look: usize, at: V) -> (f64, f64) {
        let n = [FRONT, TOP, RIGHT].iter().position(|v| v.look() == look).unwrap_or(0);
        let v = [FRONT, TOP, RIGHT][n].axes();
        (self.views[n].0 + (at[v.0] - self.lo[v.0]) * self.scale, self.views[n].1 + (at[v.1] - self.lo[v.1]) * self.scale)
    }

    /// Where the line of a size stands that goes through this place of the sheet: its axis, one of these; the side of the view along `look`; and how far from it, in mm.
    /// Over or under the view it is a size across, and beside the view one upward, when there are both.
    pub fn line_at(&self, look: usize, axes: &[usize], (x, y): (f64, f64)) -> Option<(usize, &'static str, f64)> {
        let (low, high) = (self.on(look, self.lo), self.on(look, self.hi));
        let (right, up) = faces::others(look);
        let beside = (low.0 - x).max(x - high.0).max(0.);
        let over = (low.1 - y).max(y - high.1).max(0.);
        let axis = match axes {
            [one] => *one,
            _ if over >= beside => right,
            _ => up,
        };
        if !axes.contains(&axis) {
            return None;
        }
        let (at, a, b, words) = if axis == right { (y, low.1, high.1, ["above", "below"]) } else { (x, low.0, high.0, ["right", "left"]) };
        let (side, off) = if at > (a + b) / 2. { (words[0], at - b) } else { (words[1], a - at) };
        Some((axis, side, off.max(4.)))
    }

    /// Where the line of a size stands that nobody gave a place: clear of the callouts and of this many sizes on the same side.
    pub fn line_free(&self, look: usize, axis: usize, sizes: usize) -> (&'static str, f64) {
        let off = 8. + 7. * sizes as f64;
        if axis == faces::others(look).0 { ("above", off + self.over[look]) } else { ("right", off) }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// The bytes of a file with this ending: svg, dxf or pdf.
    pub fn bytes(&self, ending: &str) -> Result<Vec<u8>, String> {
        match ending {
            "svg" => Ok(svg(&self.sheet, self.size).into_bytes()),
            "dxf" => Ok(dxf(&self.sheet).into_bytes()),
            "pdf" => pdf(&self.sheet, self.size),
            o => Err(format!("a drawing is saved as SVG, DXF or PDF, not as {o}.")),
        }
    }
}

impl Model {
    /// Slow for a part with many faces: not for the thread of a window.
    pub fn read(name: &str, bytes: &[u8]) -> Result<Model, String> {
        let part = Part::read(name, bytes)?;
        let (found, holes) = faces::find(&part);
        Ok(Model { source: (name.to_string(), quarter_report::sha256(bytes)), part, found, holes, edges: OnceLock::new(), section: Mutex::new(None) })
    }

    /// Works out what is seen and what is hidden, once. This is the slow part. False when `stop` said so.
    pub fn look(&self, stop: &dyn Fn() -> bool) -> bool {
        if self.edges.get().is_some() {
            return true;
        }
        let flat = self.flat();
        let mut all: [Pieces; 3] = Default::default();
        for (to, v) in all.iter_mut().zip([FRONT, TOP, RIGHT]) {
            match seen(&self.part, &v, &flat, None, stop) {
                Some(l) => *to = l,
                None => return false,
            }
        }
        let _ = self.edges.set(all);
        true
    }

    /// The number of the flat face that each triangle belongs to.
    fn flat(&self) -> Vec<Option<usize>> {
        let mut flat: Vec<Option<usize>> = vec![None; self.part.tri.len()];
        for (i, f) in self.found.iter().enumerate().filter(|f| matches!(f.1.face, Face::Flat { .. } | Face::Slant { .. })) {
            f.tri.iter().for_each(|t| flat[*t] = Some(i));
        }
        flat
    }

    /// The part cut open at this place along x. Refused when a feature whose size stands on the right view would be gone.
    fn open_at(&self, letter: &str, at: f64) -> Result<Arc<Section>, String> {
        let gone = self.found.iter().find_map(|f| {
            let (what, from) = match &f.face {
                Face::Hole(h) => self.holes.get(*h).filter(|h| axis_of(h.along) == Some(0)).map(|h| (format!("the hole Ø{}", size(h.across)), h.at[0] - h.long / 2.))?,
                Face::Round { axis: 0, across, .. } => (format!("the round of R{}", size(across / 2.)), self.from_x(&f.tri)),
                Face::Cone { axis: 0, .. } => ("a cone".to_string(), self.from_x(&f.tri)),
                Face::Slant { look: 0, .. } => ("a slanted face".to_string(), self.from_x(&f.tri)),
                _ => return None,
            };
            (from >= at - 0.01).then_some(what)
        });
        if let Some(what) = gone {
            return Err(format!("the section {letter}-{letter} takes away {what}, whose size stands on the right view. Choose a hole with a larger x, or remove the section."));
        }
        let mut kept = self.section.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = kept.as_ref().filter(|s| s.at == at && s.letter == letter) {
            return Ok(s.clone());
        }
        let behind = seen(&self.part, &RIGHT, &self.flat(), Some(at), &|| false).ok_or("the section was not worked out.")?;
        let s = Arc::new(Section { letter: letter.to_string(), at, behind, rim: rim(&self.part, at) });
        *kept = Some(s.clone());
        Ok(s)
    }

    /// The outline of a flat part at 1:1, for a machine that cuts sheet or plate.
    pub fn outline(&self) -> Result<crate::cutfile::Outline, String> {
        crate::cutfile::outline(&self.part, &self.found, &self.holes)
    }

    /// The smallest x of these triangles.
    fn from_x(&self, tri: &[usize]) -> f64 {
        tri.iter().flat_map(|i| self.part.tri[*i]).map(|q| q[0]).fold(f64::MAX, f64::min)
    }

    /// The callouts of a file on this part. Without one there are none.
    pub fn place(&self, calls: Option<&str>) -> Result<Placed, String> {
        calls.map_or_else(|| Ok(Placed::default()), |c| callouts::read(c, &self.part, &self.found, &self.holes))
    }

    /// The view that shows a size between the features of these words, by the axis along which it is looked at, and each axis along which there is one, with its length in mm.
    pub fn spans(&self, from: &str, to: &str) -> Result<(usize, Vec<(usize, f64)>), String> {
        callouts::spans(from, to, &self.part, &self.found, &self.holes)
    }

    /// Why these callouts are not taken, or why the tolerance of this name is not put on the drawing. None: it stands.
    pub fn refuses(&self, calls: &str, name: Option<&str>) -> Option<String> {
        match self.place(Some(calls)) {
            Err(e) => Some(e),
            Ok(p) => name.and_then(|n| p.checks.iter().find(|c| c.say == Say::Fail && c.name == format!("{n}, callout")).map(|c| c.detail.clone())),
        }
    }

    /// Whether the part does not have the feature of these words, such as "hole z 22 22". A callout names a feature by its place,
    /// so a changed dimension can take it away.
    pub fn lacks(&self, words: &str) -> bool {
        let one = format!("{}\ntolerance = X: kind flatness, zone 1 mm, on {words}\n{}\n", callouts::HEADER, callouts::END);
        self.place(Some(&one)).is_err_and(|e| e.contains(": the model has no "))
    }

    /// The largest of [`SCALES`] at which the views and their callouts have room on a sheet.
    pub fn fitting(&self, size: (f64, f64), third: bool, placed: &Placed) -> Option<&'static str> {
        SCALES.into_iter().find(|s| titleblock::scale_of(s).is_some_and(|k| stand(&self.part, k, third, size, placed).is_ok()))
    }

    /// The drawing. `placed` comes from [`Model::place`].
    pub fn sheet(&self, t: &Title, placed: &Placed) -> Result<Made, String> {
        // Refused before the slow part.
        let views = stand(&self.part, t.scale, t.third, t.size, placed)?;
        self.look(&|| false);
        let edges = self.edges.get().ok_or("the views were not worked out.")?;
        let section = match &placed.section {
            Some((letter, at)) => Some(self.open_at(letter, *at)?),
            None => None,
        };
        let edges = [&edges[0], &edges[1], section.as_ref().map_or(&edges[2], |s| &s.behind)];
        let (sheet, sizes, open) = draw(self, t, placed, &views, edges, section.as_deref())?;
        let told = sizes.into_iter().map(|l| format!("[size] {l}")).chain(placed.told.iter().cloned()).collect();
        let mut j = Job::default();
        let name = "every face has its size";
        j.checks.push(if open == 0 { pass(name, "flat faces, holes, rounds and cones, all measured on the model") } else { Check::not_checked(name, format!("{open} triangles belong to faces that lean in two directions, or to blends and free shapes. They are drawn, and their sizes have to be added.")) });
        j.checks.extend(placed.checks.iter().cloned());
        titleblock::judge(t, &mut j);
        if let Some(why) = t.moved_on(&self.source.0, &self.source.1) {
            j.checks.push(Check::not_checked("the revision and the part", why));
        }
        j.notes.push("Sizes are places from the lower left corner of each view, to a hundredth of a mm, but for those that you placed. Tolerances of single sizes, datums and finish are not made up: only the general tolerance of the title block, and the callouts and tolerances that you name stand on it.".into());
        if self.part.shape.model.size == quarter_solid::Size::Assumed {
            j.notes.push("The file of the part says no unit of length. Its numbers are taken as mm: hold one size against the real part.".into());
        }
        // The words under a section need room too, and so does the end of its line on the front view.
        let words = |look: usize| if placed.section.is_none() { 0. } else { [6., 6., 0.][look] };
        let over = [0, 1, 2].map(|look| words(look) + placed.entries.iter().filter(|e| e.look == look).map(|e| entry_size(e).1).sum::<f64>());
        Ok(Made { sheet, size: t.size, told, checks: j.checks, notes: j.notes, views, scale: t.scale, lo: self.part.shape.low.map(f64::from), hi: self.part.shape.high.map(f64::from), over })
    }

    /// What can be chosen on the drawing: flat faces, holes, round outsides, then what is drawn and takes no callout.
    pub fn features(&self) -> Vec<Feature> {
        const AXES: [&str; 3] = ["x", "y", "z"];
        let lo = self.part.shape.low.map(f64::from);
        let whole = sub(self.part.shape.high.map(f64::from), lo);
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        // To a hundredth, and never "-0".
        let say = |v: f64| size((v * 100.).round() / 100. + 0.);
        let largest = |tri: &[usize]| tri.iter().max_by(|a, b| self.part.area[**a].total_cmp(&self.part.area[**b])).map(|i| self.part.places(*i)[0]);
        let mut out: Vec<Feature> = vec![];
        let mut flats: Vec<(usize, f64, Vec<usize>)> = vec![];
        for f in &self.found {
            if let Face::Flat { axis, place } = &f.face {
                let at = place - lo[*axis];
                match flats.iter_mut().find(|o| o.0 == *axis && near(o.1, at)) {
                    Some(o) => o.2.extend(&f.tri),
                    None => flats.push((*axis, at, f.tri.clone())),
                }
            }
        }
        flats.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        for (axis, at, tri) in &flats {
            let words = format!("face {} {}", AXES[*axis], say(*at));
            out.push(Feature { label: format!("Flat face, {} {}", AXES[*axis], say(*at)), words: Some(words), look: if *axis == 1 { 2 } else { 1 }, marks: largest(tri).map(|p| (p, 0.)).into_iter().collect() });
        }
        // Holes of one width along one axis, and each of them by its place.
        let round: Vec<(usize, &Hole)> = self.holes.iter().filter_map(|h| axis_of(h.along).map(|a| (a, h))).collect();
        let place = |axis: usize, at: V| { let (u, v) = others(axis); (at[u] - lo[u], at[v] - lo[v]) };
        let deep = |axis: usize, h: &Hole| if near(h.long, whole[axis]) { " THRU".to_string() } else { format!(" DEPTH {}", say(h.long)) };
        let mut done: Vec<(usize, f64)> = vec![];
        for (axis, h) in &round {
            if done.iter().any(|d| d.0 == *axis && near(d.1, h.across)) {
                continue;
            }
            done.push((*axis, h.across));
            let alike: Vec<&Hole> = round.iter().filter(|o| o.0 == *axis && near(o.1.across, h.across)).map(|o| o.1).collect();
            let pattern = format!("holes {} {}", AXES[*axis], say(h.across));
            // A callout on a pattern wants one depth.
            if alike.len() > 1 && alike.iter().all(|o| near(o.long, h.long)) {
                out.push(Feature { label: format!("{} holes Ø{}{} along {}", alike.len(), say(h.across), deep(*axis, h), AXES[*axis]), words: Some(pattern.clone()), look: *axis, marks: alike.iter().map(|o| (o.at, o.across / 2.)).collect() });
            }
            for o in &alike {
                let (p, q) = place(*axis, o.at);
                // Two holes about one line, such as a counterbore and its bore, are told apart by their width.
                let alone = round.iter().filter(|x| { let (a, b) = place(*axis, x.1.at); x.0 == *axis && near(a, p) && near(b, q) }).count() == 1;
                let words = if alone { Some(format!("hole {} {} {}", AXES[*axis], say(p), say(q))) } else if alike.len() == 1 { Some(pattern.clone()) } else { None };
                out.push(Feature { label: format!("Hole Ø{}{} along {} at {}, {}", say(o.across), deep(*axis, o), AXES[*axis], say(p), say(q)), words, look: *axis, marks: vec![(o.at, o.across / 2.)] });
            }
        }
        let outside: Vec<(usize, V, f64)> = self.found.iter().filter_map(|f| if let Face::Round { axis, at, across, hole: false, full: true, .. } = &f.face { Some((*axis, *at, *across)) } else { None }).collect();
        for (axis, at, across) in &outside {
            let one = outside.iter().filter(|o| o.0 == *axis && near(o.2, *across)).count() == 1;
            out.push(Feature { label: format!("Round outside Ø{} along {}", say(*across), AXES[*axis]), words: one.then(|| format!("round {} {}", AXES[*axis], say(*across))), look: *axis, marks: vec![(*at, across / 2.)] });
        }
        let slants: Vec<(usize, f64, V)> = self.found.iter().filter_map(|f| if let Face::Slant { look, out, ends } = &f.face { Some((*look, lean(*look, *out), [0, 1, 2].map(|k| (ends[0][k] + ends[1][k]) / 2.))) } else { None }).collect();
        for (look, angle, at) in &slants {
            let one = slants.iter().filter(|o| o.0 == *look && (o.1 - angle).abs() < 0.06).count() == 1;
            out.push(Feature { label: format!("Slanted face, {}° seen along {}", say(*angle), AXES[*look]), words: one.then(|| format!("slant {} {}", AXES[*look], say(*angle))), look: *look, marks: vec![(*at, 0.)] });
        }
        // The rest is told and marked. No callout names it here.
        let mut rest: Vec<(String, usize, Vec<(V, f64)>)> = vec![];
        let mut open = 0usize;
        for f in &self.found {
            let (label, look, mark) = match &f.face {
                Face::Round { axis, at, across, full: false, hole, .. } => (format!("{} R{} along {}", if *hole { "Inner round" } else { "Rounded corner" }, say(across / 2.), AXES[*axis]), *axis, (*at, across / 2.)),
                Face::Round { axis, at, across, full: true, hole: true, .. } => (format!("Round inside Ø{} along {}", say(*across), AXES[*axis]), *axis, (*at, across / 2.)),
                Face::Cone { axis, at, ends } => (format!("Cone Ø{} to Ø{} along {}", say(ends[0].1), say(ends[1].1), AXES[*axis]), *axis, (*at, ends[0].1 / 2.)),
                Face::Open => {
                    open += 1;
                    continue;
                }
                _ => continue,
            };
            match rest.iter_mut().find(|r| r.0 == label) {
                Some(r) => r.2.push(mark),
                None => rest.push((label, look, vec![mark])),
            }
        }
        out.extend(rest.into_iter().map(|(label, look, marks)| Feature { label: if marks.len() > 1 { format!("{label}, {} of them", marks.len()) } else { label }, words: None, look, marks }));
        let slanted = self.holes.len() - round.len();
        if open + slanted > 0 {
            out.push(Feature { label: format!("{} without a size here", if open + slanted == 1 { "1 face".to_string() } else { format!("{} faces", open + slanted) }), words: None, look: 1, marks: vec![] });
        }
        out
    }
}

fn svg(s: &Sheet, (w, h): (f64, f64)) -> String {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>\n");
    for (l, ink) in &s.lines {
        o += &format!("<line class=\"{}\" x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"black\" stroke-width=\"{}\" stroke-linecap=\"round\"{}/>\n", ink.layer().to_lowercase(), l[0], h - l[1], l[2], h - l[3], ink.wide(), if *ink == Ink::Hidden { " stroke-dasharray=\"2 1.5\"" } else { "" });
    }
    for (x, y, high, t) in &s.words {
        o += &format!("<text x=\"{x:.3}\" y=\"{:.3}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"{:.2}\">{}</text>\n", h - y, high * 1.35, safe(t));
    }
    o + "</svg>\n"
}

fn dxf(s: &Sheet) -> String {
    let mut o = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLTYPE\n70\n2\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid\n72\n65\n73\n0\n40\n0.0\n0\nLTYPE\n2\nHIDDEN\n70\n0\n3\nHidden\n72\n65\n73\n2\n40\n3.5\n49\n2.0\n49\n-1.5\n0\nENDTAB\n0\nTABLE\n2\nLAYER\n70\n5\n");
    for ink in [Ink::Visible, Ink::Hidden, Ink::Size, Ink::Frame, Ink::Callout] {
        o += &format!("0\nLAYER\n2\n{}\n70\n0\n62\n7\n6\n{}\n", ink.layer(), if ink == Ink::Hidden { "HIDDEN" } else { "CONTINUOUS" });
    }
    o += "0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
    for (l, ink) in &s.lines {
        o += &format!("0\nLINE\n8\n{}\n10\n{:.4}\n20\n{:.4}\n11\n{:.4}\n21\n{:.4}\n", ink.layer(), l[0], l[1], l[2], l[3]);
    }
    for (x, y, high, t) in &s.words {
        // %%c is the sign for a diameter in a DXF, %%d the one for degrees, and %%p the one for plus and minus.
        o += &format!("0\nTEXT\n8\nSIZES\n10\n{x:.4}\n20\n{y:.4}\n40\n{high}\n1\n{}\n", t.replace('Ø', "%%c").replace('°', "%%d").replace('±', "%%p"));
    }
    o + "0\nENDSEC\n0\nEOF\n"
}

fn pdf(s: &Sheet, (w, h): (f64, f64)) -> Result<Vec<u8>, String> {
    let k = 72. / 25.4;
    let mut c: Vec<u8> = b"1 J\n".to_vec();
    for ink in [Ink::Visible, Ink::Hidden, Ink::Size, Ink::Frame, Ink::Callout] {
        c.extend(format!("{:.3} w {} d\n", ink.wide() * k, if ink == Ink::Hidden { "[5.7 4.3] 0" } else { "[] 0" }).bytes());
        for (l, _) in s.lines.iter().filter(|l| l.1 == ink) {
            c.extend(format!("{:.3} {:.3} m {:.3} {:.3} l S\n", l[0] * k, l[1] * k, l[2] * k, l[3] * k).bytes());
        }
    }
    for (x, y, high, t) in &s.words {
        c.extend(format!("BT /F1 {:.2} Tf {:.3} {:.3} Td (", high * 1.35 * k, x * k, y * k).bytes());
        for l in t.chars() {
            // The table of the font holds the letters of Western Europe at the place of their number.
            let b = u8::try_from(l as u32).ok().filter(|b| (32..127).contains(b) || *b >= 161).ok_or_else(|| format!("the letter \"{l}\" cannot be written into the PDF. Save as SVG or DXF, or spell \"{t}\" without it."))?;
            if matches!(b, b'(' | b')' | b'\\') {
                c.push(b'\\');
            }
            c.push(b);
        }
        c.extend(b") Tj ET\n");
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    let bodies: [Vec<u8>; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>", w * k, h * k).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        [format!("<< /Length {} >>\nstream\n", c.len()).into_bytes(), c, b"\nendstream".to_vec()].concat(),
    ];
    for (n, b) in bodies.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n", n + 1).bytes());
        out.extend(b);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    at.iter().for_each(|a| out.extend(format!("{a:010} 00000 n \n").bytes()));
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", at.len() + 1).bytes());
    Ok(out)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let (mut js, mut file, mut title, mut calls, mut to) = (false, None::<&String>, None::<&String>, None::<&String>, vec![]);
        let mut it = argv.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--json" => js = true,
                "--title" if title.is_none() => title = Some(it.next().ok_or(USAGE)?),
                "--callouts" if calls.is_none() => calls = Some(it.next().ok_or(USAGE)?),
                "--to" => to.push(it.next().ok_or(USAGE)?),
                f if !f.starts_with("--") && file.is_none() => file = Some(a),
                _ => return Err(USAGE.into()),
            }
        }
        let (Some(file), Some(title)) = (file, title) else { return Err(USAGE.into()) };
        if to.is_empty() || to.iter().any(|t| ![".svg", ".dxf", ".pdf"].iter().any(|e| t.to_lowercase().ends_with(e))) {
            return Err(format!("--to names a file that ends with .svg, .dxf or .pdf.\n{USAGE}"));
        }
        let t = titleblock::read(&crate::verdict::read_file(title)?).map_err(|e| format!("{title}: {e}"))?;
        let name = crate::more_a::file_name(file);
        let bytes = quarter_report::read_file(file, crate::LARGEST_FILE).map_err(|e| format!("{file}: {e}"))?;
        let model = Model::read(&name, &bytes).map_err(|e| format!("{name}: {e}"))?;
        let placed = match calls {
            Some(c) => model.place(Some(&crate::verdict::read_file(c)?)).map_err(|e| format!("{c}: {e}"))?,
            None => Placed::default(),
        };
        let made = model.sheet(&t, &placed)?;
        let mut j = Job::new(format!("Drawing of {} {} from {name}", t.number, t.title));
        for f in &to {
            let small = f.to_lowercase();
            let bytes = made.bytes(small.rsplit('.').next().unwrap_or(""))?;
            write_new(Path::new(f.as_str()), &bytes)?;
            j.lines.push(format!("written to {f}"));
        }
        j.lines.extend(made.told);
        j.checks.extend(made.checks);
        j.notes.extend(made.notes);
        if calls.is_some() {
            j.notes.push("Whether the zones are the right ones for the function of the part is not judged. `statics geometric` and `statics pattern` hold measured points against them.".into());
        }
        Ok(j.out(js))
    };
    done().unwrap_or_else(bad)
}
