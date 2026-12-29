//! Row 18: an assembly with mates and joints, moved through its range: `statics assembly FILE.assembly [--json]`.
//!
//! ```text
//! statics assembly 1
//! ground = base
//! place = base.pin: at 0 0 0, z 0 0 1, x 1 0 0          a place on a part, in the part's own axes, mm
//! place = crank.big: at 0 0 0, z 0 0 1, x 1 0 0
//! joint = J1: kind hinge, on base.pin, part crank.big, from -10 deg, to 190 deg
//! joint = J4: kind slider, on base.rail, part piston.rail, from 0 mm, to 140 mm
//! drive = J1: 0 deg to 180 deg in 12
//! track = piston.pin
//! box = crank: 0 -5 -2 to 30 5 2                         the room a part takes, in its own axes
//! model = rod: rod.step                                  the part itself, one closed body in its own axes; it stands for its box
//! end of the assembly
//! ```
//! With models, `width 8 mm` behind a place says that the part has a round hole or a round outside of this width about the z of the place, and that is looked up in the model. Parts whose boxes meet are then held
//! against each other by their faces, and `--to OUT.stl` writes the parts as they stand at the start of the drive.
//! Kinds: fixed; hinge (turns about z, counted from x to x); slider (moves along z); cylinder (both); ball (any turn about one point). Parts are put on each other from the ground outward; a joint between two parts that stand
//! already closes a loop, and the free joints are moved until it does. At each step every joint is held against its range, and the boxes of parts that share no joint against each other.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use quarter_units::{number, Kind};

use crate::clash::{judge, Found};
use crate::facets::Part;
use crate::field::{self, bare, Book, Got};
use crate::job::{self, q, three, Job};
use crate::roundout::{named, need, solve};
use crate::shop::{degrees, fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics assembly 1";
pub const END: &str = "end of the assembly";
const KNOWN: &str = "title, ground, place, joint, drive, track, box, model";

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> Option<V> {
    let l = dot(a, a).sqrt();
    (l > 1e-9).then(|| a.map(|x| x / l))
}

/// Where something stands: its x, y and z, and its origin.
#[derive(Clone, Copy, Debug)]
struct Frame {
    r: [V; 3],
    o: V,
}

const HOME: Frame = Frame { r: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], o: [0.; 3] };

impl Frame {
    fn turn(&self, v: V) -> V {
        [0, 1, 2].map(|k| self.r[0][k] * v[0] + self.r[1][k] * v[1] + self.r[2][k] * v[2])
    }
    fn put(&self, v: V) -> V {
        let t = self.turn(v);
        [0, 1, 2].map(|k| t[k] + self.o[k])
    }
    /// `inner` told in this frame, told from outside.
    fn then(&self, inner: &Frame) -> Frame {
        Frame { r: inner.r.map(|v| self.turn(v)), o: self.put(inner.o) }
    }
    fn back(&self) -> Frame {
        let r = [0, 1, 2].map(|i| [self.r[0][i], self.r[1][i], self.r[2][i]]);
        Frame { r, o: [0, 1, 2].map(|i| -dot(self.r[i], self.o)) }
    }
    fn about_z(t: f64, along: f64) -> Frame {
        let (s, c) = t.sin_cos();
        Frame { r: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]], o: [0., 0., along] }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Fixed,
    Hinge,
    Slider,
    Cylinder,
    Ball,
}

struct Joint {
    name: String,
    sort: Sort,
    /// Part and place on it, held and moved.
    on: (usize, Frame),
    part: (usize, Frame),
    range: Option<(f64, f64)>,
    line: usize,
    /// It puts its part, and has unknowns from this one on. None closes a loop.
    first: Option<usize>,
    /// Its part stood first, so it is put the other way round.
    turned: bool,
}

impl Joint {
    fn many(&self) -> usize {
        match self.sort { Sort::Fixed => 0, Sort::Hinge | Sort::Slider => 1, Sort::Cylinder => 2, Sort::Ball => 3 }
    }
    fn moved(&self, x: &[f64]) -> Frame {
        match self.sort {
            Sort::Fixed => HOME,
            Sort::Hinge => Frame::about_z(x[0], 0.),
            // Ways are kept in tenths of a metre, so that they have the size of turns.
            Sort::Slider => Frame::about_z(0., x[0] * WAY),
            Sort::Cylinder => Frame::about_z(x[0], x[1] * WAY),
            Sort::Ball => {
                let l = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
                if l < 1e-12 {
                    return HOME;
                }
                let n = [x[0] / l, x[1] / l, x[2] / l];
                let (s, c) = l.sin_cos();
                let r = HOME.r.map(|v| { let (k, d) = (cross(n, v), dot(n, v) * (1. - c)); [0, 1, 2].map(|i| v[i] * c + k[i] * s + n[i] * d) });
                Frame { r, o: [0.; 3] }
            }
        }
    }
    /// How far it is from closed: 0 in every number when it is.
    fn open(&self, parts: &[Frame]) -> Vec<f64> {
        let (a, b) = (parts[self.on.0].then(&self.on.1), parts[self.part.0].then(&self.part.1));
        let g = a.back().then(&b);
        let o = g.o.map(|v| v / WAY);
        // The other's z told here: its x and y are 0 when both run the same way.
        let (z, x) = (g.r[2], g.r[0]);
        match self.sort {
            // With the two z alike, x alike too leaves no turn.
            Sort::Fixed => vec![o[0], o[1], o[2], z[0], z[1], x[1]],
            Sort::Hinge => vec![o[0], o[1], o[2], z[0], z[1]],
            Sort::Slider => vec![o[0], o[1], z[0], z[1], x[1]],
            Sort::Cylinder => vec![o[0], o[1], z[0], z[1]],
            Sort::Ball => o.to_vec(),
        }
    }
    /// Its turn and its way as they stand.
    fn told(&self, parts: &[Frame]) -> (f64, f64) {
        let (a, b) = (parts[self.on.0].then(&self.on.1), parts[self.part.0].then(&self.part.1));
        let g = a.back().then(&b);
        (g.r[0][1].atan2(g.r[0][0]).to_degrees(), g.o[2])
    }
}

const WAY: f64 = 100.;

struct Machine {
    parts: Vec<String>,
    ground: usize,
    joints: Vec<Joint>,
    /// The joints that put a part, in the order in which they do.
    order: Vec<usize>,
    unknowns: usize,
}

impl Machine {
    fn stand(&self, x: &[f64]) -> Vec<Frame> {
        let mut p = vec![HOME; self.parts.len()];
        for k in &self.order {
            let j = &self.joints[*k];
            let from = j.first.unwrap_or(0);
            let m = j.moved(&x[from..from + j.many()]);
            if j.turned {
                p[j.on.0] = p[j.part.0].then(&j.part.1).then(&m.back()).then(&j.on.1.back());
            } else {
                p[j.part.0] = p[j.on.0].then(&j.on.1).then(&m).then(&j.part.1.back());
            }
        }
        p
    }
    fn gaps(&self, x: &[f64]) -> Vec<f64> {
        let p = self.stand(x);
        self.joints.iter().filter(|j| j.first.is_none()).flat_map(|j| j.open(&p)).collect()
    }
    /// How the gaps change with each free unknown, a column for each.
    fn slopes(&self, x: &[f64], free: &[usize]) -> Vec<Vec<f64>> {
        free.iter().map(|k| {
            let at = |d: f64| { let mut y = x.to_vec(); y[*k] += d; self.gaps(&y) };
            at(1e-6).iter().zip(at(-1e-6)).map(|(a, b)| (a - b) / 2e-6).collect()
        }).collect()
    }
    /// Whether the joints that close a loop meet the right way round: axes that run against each other leave the same gaps of 0.
    fn right(&self, x: &[f64]) -> bool {
        let p = self.stand(x);
        self.joints.iter().filter(|j| j.first.is_none()).all(|j| {
            let g = p[j.on.0].then(&j.on.1).back().then(&p[j.part.0].then(&j.part.1));
            match j.sort {
                Sort::Ball => true,
                Sort::Fixed | Sort::Slider => g.r[2][2] > 0. && g.r[0][0] > 0.,
                Sort::Hinge | Sort::Cylinder => g.r[2][2] > 0.,
            }
        })
    }
    /// Moves the free unknowns until every loop closes. False when it does not.
    fn close(&self, x: &mut [f64], free: &[usize]) -> bool {
        let size = |g: &[f64]| g.iter().map(|v| v * v).sum::<f64>().sqrt();
        let mut soft = 1e-3;
        for _ in 0..200 {
            let g = self.gaps(x);
            if size(&g) < 1e-10 {
                return self.right(x);
            }
            if free.is_empty() {
                return false;
            }
            let s = self.slopes(x, free);
            let n = free.len();
            // The step of least squares, held back a little so that it never runs away.
            let a: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|k| s[i].iter().zip(&s[k]).map(|(p, q)| p * q).sum::<f64>() + if i == k { soft } else { 0. }).collect()).collect();
            let b: Vec<f64> = s.iter().map(|c| -c.iter().zip(&g).map(|(p, q)| p * q).sum::<f64>()).collect();
            let Some(d) = solve(a, b) else { return false };
            let mut y = x.to_vec();
            free.iter().zip(&d).for_each(|(k, d)| y[*k] += d);
            if size(&self.gaps(&y)) < size(&g) {
                x.copy_from_slice(&y);
                soft = (soft * 0.1).max(1e-14);
            } else {
                soft *= 10.;
                if soft > 1e6 {
                    return false;
                }
            }
        }
        false
    }
    /// The ways that are still free with the loops closed: the unknowns less what the loops hold.
    fn freedom(&self, x: &[f64], free: &[usize]) -> usize {
        let mut base: Vec<Vec<f64>> = vec![];
        for mut c in self.slopes(x, free) {
            let whole = c.iter().map(|v| v * v).sum::<f64>().sqrt();
            for _ in 0..2 {
                for b in &base {
                    let k: f64 = b.iter().zip(&c).map(|(p, q)| p * q).sum();
                    c.iter_mut().zip(b).for_each(|(v, b)| *v -= k * b);
                }
            }
            let l = c.iter().map(|v| v * v).sum::<f64>().sqrt();
            if l > 1e-6 * whole.max(1e-3) {
                base.push(c.into_iter().map(|v| v / l).collect());
            }
        }
        free.len() - base.len()
    }
}

/// Whether two boxes, each in the axes of its part, are in each other: no plane between them is found among the fifteen that can be one.
fn meet(a: (&Frame, V, V), b: (&Frame, V, V)) -> bool {
    let middle = |b: &(&Frame, V, V)| b.0.put([0, 1, 2].map(|k| (b.1[k] + b.2[k]) / 2.));
    let half = |b: &(&Frame, V, V)| [0, 1, 2].map(|k| (b.2[k] - b.1[k]) / 2.);
    let (p, q) = (middle(&a), middle(&b));
    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let (h, i) = (half(&a), half(&b));
    let mut ways: Vec<V> = a.0.r.iter().chain(&b.0.r).copied().collect();
    ways.extend(a.0.r.iter().flat_map(|u| b.0.r.iter().filter_map(move |v| unit(cross(*u, *v)))));
    ways.iter().all(|w| {
        let reach = |f: &Frame, h: V| (0..3).map(|k| h[k] * dot(f.r[k], *w).abs()).sum::<f64>();
        dot(d, *w).abs() < reach(a.0, h) + reach(b.0, i) - 1e-6
    })
}

/// "0 0 0 to 30 5 2".
fn corners(g: &Got, s: &str) -> Result<(V, V), String> {
    let (a, b) = s.split_once(" to ").ok_or_else(|| format!("line {}: a box is two corners with \"to\" between them.", g.0))?;
    let (a, b) = (three("box", g.0, a)?, three("box", g.0, b)?);
    if (0..3).any(|k| b[k] <= a[k]) { Err(format!("line {}: the second corner of a box is the larger one in x, y and z.", g.0)) } else { Ok((a, b)) }
}

/// The folder of the file that a command line names.
pub(crate) fn beside(argv: &[String]) -> PathBuf {
    argv.iter().find(|a| !a.starts_with("--")).and_then(|f| Path::new(f).parent()).filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// A hole or a round outside of a model: a point of its axis, its way, its width, and whether it is a hole.
type Round = (V, V, f64, bool);

fn rounds(p: &Part) -> Vec<Round> {
    let (found, holes) = crate::faces::find(p);
    let mut out: Vec<Round> = holes.iter().map(|h| (h.at, h.along, h.across, true)).collect();
    for f in &found {
        if let crate::faces::Face::Round { axis, at, across, hole, full: true, .. } = &f.face {
            out.push((*at, HOME.r[*axis], *across, *hole));
        }
    }
    out
}

/// The round face of this width about the z of a place.
fn about(all: &[Round], f: &Frame, wide: f64) -> Option<bool> {
    all.iter().find(|r| {
        let d = [r.0[0] - f.o[0], r.0[1] - f.o[1], r.0[2] - f.o[2]];
        let off = cross(d, f.r[2]);
        dot(r.1, f.r[2]).abs() > 1. - 1e-6 && dot(off, off).sqrt() < 0.01 && (r.2 - wide).abs() < 0.01
    }).map(|r| r.3)
}

type Triangles = Vec<[V; 3]>;

/// The answer, and the parts with a model as they stand at the start.
pub fn run(text: &str, dir: &Path) -> Result<(Job, Triangles), String> {
    let mut b = Book::new(field::items(text, HEADER, END, "assembly")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let ground = b.need("ground", "Name the part that stands still.")?.1;
    let mut parts: Vec<String> = vec![ground];
    let mut places: BTreeMap<String, (usize, Frame)> = BTreeMap::new();
    let mut widths: Vec<(String, usize, Frame, f64, usize)> = vec![];
    for g in b.many("place") {
        let (name, m) = named(&g, &["at", "z", "x", "width"])?;
        let (part, _) = name.split_once('.').ok_or_else(|| format!("line {}: a place is PART.NAME.", g.0))?;
        let v = |k: &str| three(k, g.0, &need(&m, k, &g)?.1);
        let z = unit(v("z")?).ok_or_else(|| format!("line {}: z is 0 0 0.", g.0))?;
        let x = v("x")?;
        let k = dot(x, z);
        let x = unit([0, 1, 2].map(|i| x[i] - k * z[i])).ok_or_else(|| format!("line {}: x runs along z.", g.0))?;
        let i = parts.iter().position(|p| p == part).unwrap_or_else(|| { parts.push(part.to_string()); parts.len() - 1 });
        let frame = Frame { r: [x, cross(z, x), z], o: v("at")? };
        if m.contains_key("width") {
            widths.push((name.clone(), i, frame, crate::roundout::get_pos(&m, "width", &g, Kind::LENGTH)? * 1e3, g.0));
        }
        if places.insert(name.clone(), (i, frame)).is_some() {
            return Err(format!("line {}: the place {name} is there twice.", g.0));
        }
    }
    let mut joints: Vec<Joint> = vec![];
    // The names of the two places of each joint.
    let mut pairs: Vec<(String, String, String)> = vec![];
    for g in b.many("joint") {
        let (name, m) = named(&g, &["kind", "on", "part", "from", "to"])?;
        if joints.iter().any(|j| j.name == name) {
            return Err(format!("line {}: the joint {name} is there twice.", g.0));
        }
        let sort = match need(&m, "kind", &g)?.1.as_str() { "fixed" => Sort::Fixed, "hinge" => Sort::Hinge, "slider" => Sort::Slider, "cylinder" => Sort::Cylinder, "ball" => Sort::Ball, o => return Err(format!("line {}: a joint is fixed, hinge, slider, cylinder or ball, not \"{o}\".", g.0)) };
        let at = |k: &str| -> Result<(usize, Frame), String> { let n = &need(&m, k, &g)?.1; places.get(n).copied().ok_or_else(|| format!("line {}: there is no place {n}.", g.0)) };
        let (on, part) = (at("on")?, at("part")?);
        if on.0 == part.0 {
            return Err(format!("line {}: {name} joins a part to itself.", g.0));
        }
        let end = |k: &str| -> Result<Option<f64>, String> { m.get(k).map(|v| if sort == Sort::Hinge { degrees(k, v.0, &v.1) } else { q(k, v.0, &v.1, Kind::LENGTH).map(|v| v * 1e3) }).transpose() };
        let range = match (end("from")?, end("to")?) {
            (None, None) => None,
            (Some(a), Some(z)) if a < z && (sort == Sort::Hinge || sort == Sort::Slider) => Some((a, z)),
            _ => return Err(format!("line {}: a range goes from the smaller to the larger, of a hinge or a slider.", g.0)),
        };
        if sort == Sort::Hinge || sort == Sort::Cylinder {
            pairs.push((name.clone(), need(&m, "on", &g)?.1.clone(), need(&m, "part", &g)?.1.clone()));
        }
        joints.push(Joint { name, sort, on, part, range, line: g.0, first: None, turned: false });
    }
    // Put the parts on each other from the ground outward.
    let (mut stands, mut order, mut unknowns) = (BTreeSet::from([0usize]), vec![], 0);
    while let Some(k) = joints.iter().position(|j| j.first.is_none() && stands.contains(&j.on.0) != stands.contains(&j.part.0)) {
        let j = &mut joints[k];
        j.turned = !stands.contains(&j.on.0);
        stands.insert(if j.turned { j.on.0 } else { j.part.0 });
        j.first = Some(unknowns);
        unknowns += j.many();
        order.push(k);
    }
    let loose: Vec<&str> = (0..parts.len()).filter(|p| !stands.contains(p)).map(|p| parts[p].as_str()).collect();
    if !loose.is_empty() {
        return Err(format!("no joint leads from the ground to {}.", loose.join(", ")));
    }
    let m = Machine { parts, ground: 0, joints, order, unknowns };
    // The driven joint, and the steps.
    let drive = b.once("drive")?.map(|g| -> Result<(usize, f64, f64, usize), String> {
        let bad = || format!("line {}: a drive is JOINT: FROM to TO in STEPS, as in J1: 0 deg to 180 deg in 12.", g.0);
        let (n, r) = g.1.split_once(':').ok_or_else(bad)?;
        let k = m.joints.iter().position(|j| j.name == n.trim()).ok_or_else(|| format!("line {}: there is no joint {}.", g.0, n.trim()))?;
        let j = &m.joints[k];
        if j.first.is_none() || !(j.sort == Sort::Hinge || j.sort == Sort::Slider) {
            return Err(format!("line {}: {} closes a loop or is no hinge or slider. Drive another joint, or list it before the others.", g.0, j.name));
        }
        let (r, steps) = r.rsplit_once(" in ").ok_or_else(bad)?;
        let (a, z) = r.split_once(" to ").ok_or_else(bad)?;
        let one = |s: &str| if j.sort == Sort::Hinge { degrees("drive", g.0, s).map(f64::to_radians) } else { q("drive", g.0, s, Kind::LENGTH).map(|v| v * 1e3 / WAY) };
        let steps = bare("steps", g.0, steps)?;
        if steps.fract() != 0. || !(1. ..=3600.).contains(&steps) {
            return Err(bad());
        }
        Ok((k, one(a)?, one(z)?, steps as usize))
    }).transpose()?;
    let mut tracks = vec![];
    for g in b.many("track") {
        let p = places.get(g.1.trim()).copied().ok_or_else(|| format!("line {}: there is no place {}.", g.0, g.1))?;
        tracks.push((g.1.trim().to_string(), p));
    }
    let mut boxes: Vec<(usize, V, V)> = vec![];
    for g in b.many("box") {
        let (n, c) = g.1.split_once(':').ok_or_else(|| format!("line {}: a box is PART: X Y Z to X Y Z.", g.0))?;
        let i = m.parts.iter().position(|p| p == n.trim()).ok_or_else(|| format!("line {}: there is no part {}.", g.0, n.trim()))?;
        let (lo, hi) = corners(&g, c)?;
        boxes.push((i, lo, hi));
    }
    let mut models: BTreeMap<usize, Part> = BTreeMap::new();
    for g in b.many("model") {
        let (n, file) = g.1.split_once(':').ok_or_else(|| format!("line {}: a model is PART: FILE.step.", g.0))?;
        let i = m.parts.iter().position(|p| p == n.trim()).ok_or_else(|| format!("line {}: there is no part {}.", g.0, n.trim()))?;
        if boxes.iter().any(|b| b.0 == i) {
            return Err(format!("line {}: {} has a box or a model already.", g.0, n.trim()));
        }
        let file = file.trim();
        let path = crate::release::file_under(dir, file).map_err(|e| format!("line {}: {e}", g.0))?;
        let bytes = quarter_report::read_file(&path, crate::LARGEST_FILE).map_err(|e| format!("{file}: {e}"))?;
        let part = Part::read(file, &bytes).map_err(|e| format!("{file}: {e}"))?;
        boxes.push((i, part.shape.low.map(f64::from), part.shape.high.map(f64::from)));
        models.insert(i, part);
    }
    b.finish(KNOWN)?;
    let mut j = Job::new(format!("Assembly {title}").trim_end().to_string());
    j.value("parts", m.parts.len() as f64, "");
    // Places that name a width sit on a round face of the model.
    let known: BTreeMap<usize, Vec<Round>> = models.iter().map(|(i, p)| (*i, rounds(p))).collect();
    let mut sits: BTreeMap<String, (f64, bool)> = BTreeMap::new();
    for (name, i, f, wide, line) in &widths {
        let label = format!("{name} is on a round face of its model");
        j.checks.push(match known.get(i).map(|k| about(k, f, *wide)) {
            None => return Err(format!("line {line}: {name} names a width, and {} has no model to look it up in.", m.parts[*i])),
            Some(Some(hole)) => {
                sits.insert(name.clone(), (*wide, hole));
                pass(label, format!("{} of {} mm", if hole { "a hole" } else { "a round" }, number(*wide)))
            }
            Some(None) => fail(label, format!("the model has no round face of {} mm about that axis", number(*wide))),
        });
    }
    for (name, on, part) in &pairs {
        if let (Some(a), Some(z)) = (sits.get(on), sits.get(part)) {
            let label = format!("{name}, pin in its hole");
            j.checks.push(match (a.1, z.1) {
                (true, false) => Check::at_least(label, a.0 - z.0, 0., "mm", format!("a hole of {} mm on a pin of {} mm", number(a.0), number(z.0))),
                (false, true) => Check::at_least(label, z.0 - a.0, 0., "mm", format!("a hole of {} mm on a pin of {} mm", number(z.0), number(a.0))),
                (true, true) => Check::not_checked(label, "both are holes: the pin between them is no part of this assembly."),
                _ => fail(label, "both are round outsides, and neither goes into the other"),
            });
        }
    }
    let mut x = vec![0.; m.unknowns];
    let driven = drive.map(|d| m.joints[d.0].first.unwrap_or(0));
    let free: Vec<usize> = (0..m.unknowns).filter(|k| Some(*k) != driven).collect();
    let steps = drive.map_or(0, |d| d.3);
    let joined = |a: usize, b: usize| m.joints.iter().any(|j| (j.on.0, j.part.0) == (a, b) || (j.on.0, j.part.0) == (b, a));
    let mut span: Vec<(f64, f64)> = vec![(f64::MAX, f64::MIN); m.joints.len()];
    let mut reach: Vec<[V; 2]> = vec![[[f64::MAX; 3], [f64::MIN; 3]]; tracks.len()];
    let (mut stuck, mut hits, mut left) = (None, BTreeMap::<(usize, usize), String>::new(), 0);
    let mut turns = vec![0f64; m.joints.len()];
    let mut unsure: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let mut start: Triangles = vec![];
    let placed = |i: usize, f: &Frame| -> Option<Triangles> { models.get(&i).map(|p| p.tri.iter().map(|t| t.map(|v| f.put(v))).collect()) };
    for n in 0..=steps {
        let mut at = "as put together".to_string();
        if let (Some((k, a, z, _)), Some(d)) = (drive, driven) {
            x[d] = a + (z - a) * n as f64 / steps as f64;
            let hinge = m.joints[k].sort == Sort::Hinge;
            at = format!("{} at {} {}", m.joints[k].name, number(if hinge { x[d].to_degrees() } else { x[d] * WAY }), if hinge { "deg" } else { "mm" });
        }
        if !m.close(&mut x, &free) {
            stuck = Some(at);
            break;
        }
        left = left.max(m.freedom(&x, &free));
        let p = m.stand(&x);
        let mut row = vec![];
        for (k, i) in m.joints.iter().enumerate() {
            let (mut turn, way) = i.told(&p);
            // A hinge that goes on past half a turn goes on counting.
            if n > 0 {
                turn += 360. * ((turns[k] - turn) / 360.).round();
            } else if let (Some((d, a, ..)), true) = (drive, i.first.is_some()) {
                if d == k && i.sort == Sort::Hinge {
                    turn = a.to_degrees();
                }
            }
            turns[k] = turn;
            let (v, unit) = match i.sort { Sort::Hinge => (turn, "deg"), Sort::Slider => (way, "mm"), _ => continue };
            span[k] = (span[k].0.min(v), span[k].1.max(v));
            row.push(format!("{} {} {unit}", i.name, number((v * 1e6).round() / 1e6)));
        }
        for (t, r) in tracks.iter().zip(&mut reach) {
            let q = p[t.1.0].put(t.1.1.o);
            (0..3).for_each(|k| { r[0][k] = r[0][k].min(q[k]); r[1][k] = r[1][k].max(q[k]); });
            row.push(format!("{} at {}", t.0, q.map(|v| number((v * 1e6).round() / 1e6 + 0.)).join(" ")));
        }
        j.lines.push(format!("[{at}] {}", row.join("; ")));
        if n == 0 {
            start = models.keys().filter_map(|i| placed(*i, &p[*i])).flatten().collect();
        }
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                if a.0 != b.0 && !joined(a.0, b.0) && meet((&p[a.0], a.1, a.2), (&p[b.0], b.1, b.2)) {
                    let pair = (a.0.min(b.0), a.0.max(b.0));
                    if hits.contains_key(&pair) {
                        continue;
                    }
                    // Boxes that meet say little about two parts whose faces are known.
                    if let (Some(s), Some(t)) = (placed(a.0, &p[a.0]), placed(b.0, &p[b.0])) {
                        let size = models.values().map(|m| m.size).fold(0.0f64, f64::max);
                        match judge(&s, &t, 0.001 + 2e-6 * size) {
                            Found::Clear => continue,
                            Found::Unsure(why) => {
                                unsure.entry(pair).or_insert_with(|| format!("{at}: {why}"));
                                continue;
                            }
                            Found::Clash(_) => {}
                        }
                    }
                    hits.insert(pair, at.clone());
                }
            }
        }
    }
    let name = "every joint closes over the whole drive";
    match &stuck {
        Some(at) => j.checks.push(fail(name, format!("not with {at}: the parts do not reach, lock, or meet with an axis the other way round."))),
        None => j.checks.push(pass(name, format!("{} positions", steps + 1))),
    }
    for (i, s) in m.joints.iter().zip(&span) {
        let unit = if i.sort == Sort::Hinge { "deg" } else { "mm" };
        if s.0 > s.1 {
            continue;
        }
        j.value(format!("{}, least", i.name), s.0, unit);
        j.value(format!("{}, most", i.name), s.1, unit);
        if let Some((lo, hi)) = i.range {
            let label = format!("{}, range of motion", i.name);
            let margin = (s.0 - lo).min(hi - s.1);
            // To a millionth, as the loops are closed.
            let c = Check::with_margin(label.clone(), if margin.abs() < 1e-6 { 0. } else { margin }, hi - lo, unit, format!("from {} to {} {unit}, in {} to {} {unit} (line {})", number(s.0), number(s.1), number(lo), number(hi), i.line));
            j.checks.push(if stuck.is_some() && margin >= 0. { Check::not_checked(label, "the drive did not come to its end.") } else { c });
        }
    }
    for (t, r) in tracks.iter().zip(&reach) {
        for k in 0..3 {
            if r[0][k] <= r[1][k] {
                j.value(format!("{}, least {}", t.0, ["x", "y", "z"][k]), r[0][k], "mm");
                j.value(format!("{}, most {}", t.0, ["x", "y", "z"][k]), r[1][k], "mm");
            }
        }
    }
    j.value("free movements left", left as f64, "");
    let name = "nothing is left loose";
    j.checks.push(if left == 0 { pass(name, "every part has one place for each position of the drive") } else { Check::not_checked(name, format!("{left} movements are held by no joint and no drive, so the positions told are only one way that it can stand.")) });
    let name = "parts keep clear of each other";
    j.checks.push(if !hits.is_empty() {
        fail(name, hits.iter().map(|(k, at)| format!("{} and {} ({at})", m.parts[k.0], m.parts[k.1])).collect::<Vec<_>>().join("; "))
    } else if boxes.len() < 2 || (0..m.parts.len()).any(|p| p != m.ground && !boxes.iter().any(|b| b.0 == p)) {
        Check::not_checked(name, "not every part has a box or a model.")
    } else if let Some((k, why)) = unsure.iter().next() {
        Check::not_checked(name, format!("{} and {}, {why}", m.parts[k.0], m.parts[k.1]))
    } else if stuck.is_some() {
        Check::not_checked(name, "the drive did not come to its end.")
    } else {
        let bare = if boxes.iter().any(|b| b.0 == m.ground) { String::new() } else { format!("; {} has no box or model, so nothing was held against it", m.parts[m.ground]) };
        pass(name, format!("the boxes or the faces of parts without a joint between them, at {} positions{bare}", steps + 1))
    });
    j.notes.push("A box is larger than its part, so boxes that meet may be parts that pass. What happens between two steps, and parts that a joint joins, are not looked at. Bodies of a STEP file are held against each other by `statics clash`.".into());
    Ok((j, start))
}

/// A binary STL file in mm.
fn stl(tris: &[[V; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out[..16].copy_from_slice(b"statics assembly");
    out.extend((tris.len() as u32).to_le_bytes());
    for t in tris {
        let e = |k: usize| [0, 1, 2].map(|i| t[k][i] - t[0][i]);
        let n = unit(cross(e(1), e(2))).unwrap_or([0.; 3]);
        for v in std::iter::once(&n).chain(t) {
            v.iter().for_each(|x| out.extend((*x as f32).to_le_bytes()));
        }
        out.extend([0u8, 0]);
    }
    out
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = crate::verdict::parse_args(argv, "usage: statics assembly FILE.assembly [--to OUT.stl] [--json]", &["--to"])?;
        let dir = Path::new(&a.file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let (mut j, start) = run(&job::read_text(&a.file)?, dir).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--to") {
            if start.is_empty() || !to.to_lowercase().ends_with(".stl") {
                return Err("--to names an .stl file, and at least one part needs a model.".into());
            }
            crate::shop::write_new(Path::new(to), &stl(&start))?;
            j.lines.push(format!("written to {to}, as it stands at the start"));
        }
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(crate::verdict::bad)
}
