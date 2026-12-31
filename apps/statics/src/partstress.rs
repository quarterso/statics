//! The stress in a part and how far it bends, straight from its STEP file: `statics part-stress FILE.partstress [--report OUT.html] [--json]`. The mesh is made here.
//!
//! ```text
//! statics part stress 1
//! part = bracket.step                         beside this page, or: example bracket, example L bracket
//! material = Steel S235                       a material of Statics, or: E = 210 GPa, nu = 0.3, yield = 235 MPa
//! hold = hole y 15 35                         a flat face, a hole or a round, by the words of the drawing; it does not move
//! hold = face x 0: x                          only along these axes
//! hold = at 12 0 40.5                         the face at this place, whatever its shape
//! load = hole z 30 73: force 0 0 -1000 N      the whole force. In a hole it pushes like a pin
//! load = face z 8: pressure 0.1 MPa
//! safety factor = 2                           against yield
//! most deflection = 0.5 mm
//! size = 6 mm                                 of the elements of the first mesh, optional
//! clear = 5 mm                                no stress is judged nearer than this to what is held and to a sharp inner corner, optional
//! end of the part stress
//! ```
//! `face AXIS PLACE`, `hole AXIS P Q`, `holes AXIS WIDTH` and `round AXIS WIDTH` are places from the lower corner of the part, as in `callouts`, and so are the three numbers of `at`.
//!
//! Three meshes are made (`tetmesh`), each with elements two thirds as large as the one before, and all three are worked out. A stress is only given a PASS when the last step hardly
//! moved it. Two places have no stress to read: where something is held rigid beside something free, and a sharp inner corner. There every finer mesh says more. What is found near them is
//! told, and it is not the answer; when it is over the limit, the part is Not checked and not passed.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use quarter_solid::Hole;
use quarter_units::{number, Kind};

use crate::callouts;
use crate::faces::{self, axis_of, others, Face, Found};
use crate::facets::{closest, cross, dot, sub, unit, Part, V};
use crate::field::{self, Book};
use crate::job::{opt_pos, q, three, Job};
use crate::margins::Say;
use crate::tetmesh::{self, Tets};
use crate::tetshape::{far, pin, Geo};
use crate::tetsolve::{self, mises, Stiff};
use crate::verdict::{self, bad, parse_args, Check};

pub const HEADER: &str = "statics part stress 1";
pub const END: &str = "end of the part stress";
const USAGE: &str = "usage: statics part-stress FILE.partstress [--report OUT.html] [--json]";
const KNOWN: &str = "title, part, size, material, E, nu, yield, hold, load, most deflection, allowable stress, safety factor, clear";
/// The names of the parts that come with Statics.
const EXAMPLES: [(&str, &str, &[u8]); 2] = [("example bracket", "wall-bracket.step", crate::sample::WALL_BRACKET), ("example L bracket", "l-bracket.step", crate::sample::L_BRACKET)];
/// Each mesh against the one before.
const STEP: f64 = 1.5;
/// Elements of the finest mesh as they are counted before it is made, which is about twice what it gets: as many as are taken by themselves, and at most when a size is typed.
const USUAL: usize = 65_000;
const MOST: usize = 180_000;
/// The mesh may be so many times as coarse as the walls and rounds of the part ask for.
const COARSE: f64 = 8.;
/// No stress of a mesh is known better than this.
const DOUBT: f64 = 0.03;
/// Triangles of the surface that is read.
const SURFACE: usize = 120_000;
/// How much the last mesh may move a number that is given a PASS.
const STRESS_MOVES: f64 = 0.05;
const BEND_MOVES: f64 = 0.03;

pub const STRESS: &str = "largest von Mises stress";
pub const BENDS: &str = "largest deflection";
pub const FACTOR: &str = "safety factor against yield";

/// What is done to some faces of the part.
struct Put {
    /// By their numbers.
    faces: Vec<u32>,
    words: String,
    how: How,
    /// As it was written.
    said: String,
}

enum How {
    Hold([bool; 3]),
    /// N.
    Force(V),
    /// MPa.
    Pressure(f64),
}

/// A part with its faces, and everything that a page says of it.
struct Study {
    part: Part,
    found: Vec<Found>,
    holes: Vec<Hole>,
    e: f64,
    nu: f64,
    limit: Option<f64>,
    factor: f64,
    most: Option<f64>,
    size: Option<f64>,
    clear: Option<f64>,
    puts: Vec<Put>,
}

/// What one mesh said.
#[derive(Clone, Debug)]
pub struct Level {
    pub elements: usize,
    pub nodes: usize,
    pub size: f64,
    /// The shape of the worst element, from 0 to 1.
    pub worst: f64,
    /// The largest von Mises stress of what is judged, in MPa, and where.
    pub stress: f64,
    pub at: V,
    /// How far the elements round that place are from their mean there.
    pub spread: f64,
    /// The largest one where nothing is judged.
    pub near: f64,
    pub near_at: V,
    /// mm.
    pub bends: f64,
    pub bends_at: V,
    pub steps: usize,
}

/// The finest mesh with its answer, for the picture.
pub struct Field {
    pub at: Vec<V>,
    /// Six nodes for each side of the surface: three corners, and the middles between them.
    pub skin: Vec<[usize; 6]>,
    pub moved: Vec<V>,
    /// Von Mises, in MPa.
    pub stress: Vec<f64>,
    pub tensor: Vec<[f64; 6]>,
    /// Too near to what is held or to a sharp inner corner.
    pub out: Vec<bool>,
}

pub struct Solved {
    pub job: Job,
    pub levels: Vec<Level>,
    pub field: Field,
    /// Places in the text count from here.
    pub low: V,
    pub limit: Option<f64>,
    /// Seconds.
    pub took: f64,
}

fn millimetres(v: f64) -> f64 {
    (v * 100.).round() / 100. + 0.
}

fn told(p: V) -> String {
    p.map(|v| number(millimetres(v))).join(" ")
}

/// Three digits are what a mesh is good for.
fn short(v: f64) -> String {
    if v == 0. || !v.is_finite() {
        return number(v);
    }
    let by = 10f64.powi(3 - v.abs().log10().floor() as i32);
    number((v * by).round() / by)
}

/// The part of a page: its name and its bytes.
fn load(line: usize, name: &str, dir: &Path) -> Result<(String, Vec<u8>), String> {
    if let Some(e) = EXAMPLES.iter().find(|e| e.0.eq_ignore_ascii_case(name)) {
        return Ok((e.1.to_string(), e.2.to_vec()));
    }
    Ok((crate::more_a::file_name(name), quarter_report::read_file(dir.join(name), crate::LARGEST_FILE).map_err(|e| format!("line {line}: {name}: {e}"))?))
}

/// The bytes of a part that a page names, for a window that shows it.
pub fn part_of(name: &str, dir: &Path) -> Result<(String, Vec<u8>), String> {
    load(0, name, dir).map_err(|e| e.trim_start_matches("line 0: ").to_string())
}

/// The part, looked at once, for a window in which its faces are pressed.
pub struct Looked {
    pub part: Part,
    pub found: Vec<Found>,
    pub holes: Vec<Hole>,
}

impl Looked {
    pub fn read(name: &str, bytes: &[u8]) -> Result<Looked, String> {
        let part = Part::read_up_to(name, bytes, SURFACE).map_err(|e| format!("{name}: {e}"))?;
        if part.shape.model.size == quarter_solid::Size::Assumed {
            return Err(format!("{name} does not say its unit of length. Give the part as STEP."));
        }
        let (found, holes) = faces::find(&part);
        Ok(Looked { part, found, holes })
    }

    fn low(&self) -> V {
        self.part.shape.low.map(f64::from)
    }

    /// The face that a triangle belongs to.
    pub fn face(&self, triangle: usize) -> Option<usize> {
        self.found.iter().position(|f| f.tri.contains(&triangle))
    }

    /// The words that name this face alone on a page: those of the drawing when they fit it only, else a place on it.
    pub fn words(&self, face: usize) -> String {
        const AXES: [&str; 3] = ["x", "y", "z"];
        let lo = self.low();
        let say = |v: f64| number(millimetres(v));
        let own = match &self.found[face].face {
            Face::Flat { axis, place } => Some(format!("face {} {}", AXES[*axis], say(place - lo[*axis]))),
            Face::Hole(h) => axis_of(self.holes[*h].along).map(|a| {
                let ((u, w), h) = (others(a), &self.holes[*h]);
                format!("hole {} {} {}", AXES[a], say(h.at[u] - lo[u]), say(h.at[w] - lo[w]))
            }),
            Face::Round { axis, across, hole: false, full: true, .. } => Some(format!("round {} {}", AXES[*axis], say(*across))),
            _ => None,
        };
        if let Some(w) = own.filter(|w| callouts::faces_of(0, w, &self.part, &self.found, &self.holes).is_ok_and(|f| f == [face])) {
            return w;
        }
        // In the middle of its largest triangle.
        let t = self.found[face].tri.iter().max_by(|a, b| self.part.area[**a].total_cmp(&self.part.area[**b])).copied().unwrap_or(0);
        format!("at {}", told(sub(self.part.places(t)[0], lo)))
    }

    /// The faces that words name.
    pub fn named(&self, line: usize, words: &str) -> Result<Vec<usize>, String> {
        let Some(at) = words.strip_prefix("at ") else { return callouts::faces_of(line, words, &self.part, &self.found, &self.holes) };
        let (p, lo) = (three("place", line, at)?, self.low());
        let p = [0, 1, 2].map(|k| p[k] + lo[k]);
        let near = (0..self.part.tri.len()).map(|t| (far(p, closest(p, self.part.tri[t])), t)).min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((d, t)) if d <= self.part.size * 1e-3 + 0.02 => self.face(t).map(|f| vec![f]).ok_or_else(|| format!("line {line}: no face was found at {at}.")),
            Some((d, _)) => Err(format!("line {line}: there is no face at {at}. The nearest one is {} mm away.", short(d))),
            None => Err(format!("line {line}: the part has no face.")),
        }
    }

    /// What a face is, in words for a person.
    pub fn called(&self, face: usize) -> String {
        let mm = |v: f64| number(millimetres(v));
        let area: f64 = self.found[face].tri.iter().map(|t| self.part.area[*t]).sum();
        match &self.found[face].face {
            Face::Flat { .. } | Face::Slant { .. } => format!("Flat face, {} mm²", short(area)),
            Face::Hole(h) => format!("Hole, {} mm wide", mm(self.holes[*h].across)),
            Face::Round { across, hole, full, .. } => format!("{}, radius {} mm", match (*full, *hole) { (true, _) => "Round", (_, true) => "Inner curve", _ => "Outer curve" }, mm(across / 2.)),
            Face::Cone { .. } => format!("Cone, {} mm²", short(area)),
            Face::Open => format!("Curved face, {} mm²", short(area)),
        }
    }
}

fn read(text: &str, dir: &Path) -> Result<(Study, String), String> {
    let mut b = Book::new(field::items(text, HEADER, END, "part stress")?);
    let title = b.once("title")?.map_or(String::new(), |g| g.1);
    let g = b.need("part", "The STEP file of the part, or \"example L bracket\".")?;
    if g.1.is_empty() {
        return Err(format!("line {}: name the STEP file of the part.", g.0));
    }
    let (name, bytes) = load(g.0, &g.1, dir)?;
    let l = Looked::read(&name, &bytes)?;
    // The material by its name, and each of its numbers can be typed over it.
    let known = match b.once("material")?.filter(|g| !g.1.is_empty()) {
        None => None,
        Some(g) => Some(crate::sums::material_called(&g.1).ok_or_else(|| format!("line {}: the material \"{}\" is not known here. Known: {}. For another one leave this line out and enter E, nu and yield.", g.0, g.1, crate::sums::MATERIALS.iter().map(|m| m.name).collect::<Vec<_>>().join(", ")))?),
    };
    let e = match opt_pos(&mut b, "e", Kind::PRESSURE)? { Some(v) => v, None => known.map(|m| m.e).ok_or("the line \"E\" is missing. Name a material of Statics, or write E, nu and yield with their units.")? } / 1e6;
    let nu = match b.once("nu")? { Some(g) => crate::hold::ratio_in("nu", &g, 0., 0.49)?, None => known.map(|m| m.nu).ok_or("the line \"nu\" is missing. Poisson's ratio, as in 0.3.")? };
    let limit = match (opt_pos(&mut b, "yield", Kind::PRESSURE)?, opt_pos(&mut b, "allowable stress", Kind::PRESSURE)?) {
        (Some(_), Some(_)) => return Err("write yield or allowable stress, not both.".into()),
        (Some(v), None) | (None, Some(v)) => Some(v),
        _ => known.map(|m| m.yields),
    }.map(|v| v / 1e6);
    let factor = if b.has("safety factor") { crate::hold::need_factor(&mut b, "safety factor")? } else { 1. };
    let most = b.once("most deflection")?.filter(|g| !g.1.is_empty()).map(|g| field::pos("most deflection", &g, Kind::LENGTH)).transpose()?.map(|v| v * 1e3);
    let size = opt_pos(&mut b, "size", Kind::LENGTH)?.map(|v| v * 1e3);
    let clear = opt_pos(&mut b, "clear", Kind::LENGTH)?.map(|v| v * 1e3);
    let mut puts = vec![];
    for (key, none) in [("hold", "nothing holds the part. Enter hold = face x 0."), ("load", "nothing loads the part. Enter load = face x 0: force 0 0 -100 N.")] {
        let all: Vec<_> = b.many(key).into_iter().filter(|g| !g.1.is_empty()).collect();
        if all.is_empty() {
            return Err(none.into());
        }
        for g in all {
            let (words, how) = match g.1.split_once(':') {
                Some((w, h)) => (w.trim(), h.trim()),
                None if key == "hold" => (g.1.trim(), "x y z"),
                None => return Err(format!("line {}: a load is a place, a colon, and force X Y Z N or pressure P.", g.0)),
            };
            let faces: Vec<u32> = l.named(g.0, words)?.into_iter().map(|f| f as u32).collect();
            let how_is = if key == "hold" {
                let mut h = [false; 3];
                for a in how.split_whitespace() {
                    h[["x", "y", "z"].iter().position(|x| *x == a).ok_or_else(|| format!("line {}: the axis is x, y or z, not \"{a}\".", g.0))?] = true;
                }
                if h == [false; 3] {
                    return Err(format!("line {}: say which of x y z are held.", g.0));
                }
                How::Hold(h)
            } else if let Some(f) = how.strip_prefix("force ") {
                let (v, unit) = f.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: a force is three numbers and a unit.", g.0))?;
                let one = q("force", g.0, &format!("1 {unit}"), Kind::FORCE)?;
                let v = three("force", g.0, v)?.map(|v| v * one);
                if v == [0.; 3] {
                    return Err(format!("line {}: the force is 0.", g.0));
                }
                How::Force(v)
            } else if let Some(p) = how.strip_prefix("pressure ") {
                How::Pressure(q("pressure", g.0, p, Kind::PRESSURE)? / 1e6)
            } else {
                return Err(format!("line {}: a load is force X Y Z N, or pressure P.", g.0));
            };
            puts.push(Put { faces, words: words.to_string(), how: how_is, said: format!("{key}: {words}, {how}") });
        }
    }
    b.finish(KNOWN)?;
    for h in puts.iter().filter(|p| matches!(p.how, How::Hold(_))) {
        if let Some(l) = puts.iter().find(|p| !matches!(p.how, How::Hold(_)) && p.faces.iter().any(|f| h.faces.contains(f))) {
            return Err(format!("{} is held and loaded at once. What is held rigid does not feel a load.", l.words));
        }
    }
    Ok((Study { part: l.part, found: l.found, holes: l.holes, e, nu, limit, factor, most, size, clear, puts }, title))
}

/// The forces on the nodes: a pressure and an even force go over the area, and a force square to a hole pushes on the half of its wall that a pin would push on.
fn loads(s: &Study, m: &Tets) -> Result<Vec<V>, String> {
    let mut b = vec![[0.0f64; 3]; m.at.len()];
    for p in s.puts.iter() {
        if let How::Hold(_) = p.how {
            continue;
        }
        let sides = |f: u32| m.skin.iter().filter(move |x| x.face == f).map(move |x| (x.nodes, x.nodes.map(|i| m.at[i])));
        let area_of = |f: u32| sides(f).map(|x| tetsolve::side(&x.1, |_, _| [0.; 3]).1).sum::<f64>();
        let whole: f64 = p.faces.iter().map(|f| area_of(*f)).sum();
        if !(whole > 0.) {
            return Err(format!("no element lies on {}.", p.words));
        }
        for f in &p.faces {
            let mut add = |push: &dyn Fn(V, V) -> V| -> V {
                let mut sum = [0.0f64; 3];
                for (n, at) in sides(*f) {
                    for (i, v) in n.iter().zip(tetsolve::side(&at, push).0) {
                        (0..3).for_each(|k| { b[*i][k] += v[k]; sum[k] += v[k]; });
                    }
                }
                sum
            };
            match p.how {
                How::Pressure(q) => _ = add(&|_, out| out.map(|x| -q * x)),
                How::Force(v) => {
                    let area = area_of(*f);
                    // Each face gets as much of the force as it has of the area.
                    let mine = v.map(|x| x * area / whole);
                    let mut rest = mine;
                    if let Some((at, d)) = pin(&s.found[*f as usize].face, &s.holes) {
                        let across = sub(mine, d.map(|x| x * dot(mine, d)));
                        let long = dot(across, across).sqrt();
                        if long > 1e-9 * dot(mine, mine).sqrt() {
                            let way = across.map(|x| x / long);
                            // Straight at the wall, most in the middle of that half and nothing at its ends.
                            let push = |p: V, out: V| {
                                let r = sub(p, at);
                                let r = unit(sub(r, d.map(|x| x * dot(r, d)))).unwrap_or(way);
                                // Into the material: in a hole away from its axis, on a pin toward it.
                                let into = if dot(r, out) < 0. { r } else { r.map(|x| -x) };
                                into.map(|x| x * dot(into, way).max(0.))
                            };
                            let one: V = sides(*f).map(|x| tetsolve::side(&x.1, &push).0).fold([0.; 3], |m, v| [0, 1, 2].map(|k| m[k] + v.iter().map(|x| x[k]).sum::<f64>()));
                            let along = dot(one, way);
                            if along > 0. {
                                let by = long / along;
                                let got = add(&|p, out| push(p, out).map(|x| x * by));
                                rest = sub(mine, got);
                            }
                        }
                    }
                    if rest.iter().any(|x| *x != 0.) {
                        add(&|_, _| rest.map(|x| x / area));
                    }
                }
                How::Hold(_) => {}
            }
        }
    }
    Ok(b)
}

fn holds(s: &Study, m: &Tets) -> Result<Vec<[bool; 3]>, String> {
    let mut h = vec![[false; 3]; m.at.len()];
    for p in &s.puts {
        let How::Hold(ways) = p.how else { continue };
        let mut any = false;
        for x in m.skin.iter().filter(|x| p.faces.contains(&x.face)) {
            any = true;
            x.nodes.iter().for_each(|i| (0..3).filter(|k| ways[*k]).for_each(|k| h[*i][k] = true));
        }
        if !any {
            return Err(format!("no element lies on {}. Enter a smaller size.", p.words));
        }
    }
    Ok(h)
}

/// Where a stress is not judged: within `clear` of a face that is held so that it cannot slide or shrink, and of an inner edge without a round.
fn zones(s: &Study, geo: &Geo, clear: f64) -> impl Fn(V) -> bool {
    let mut tri: Vec<[V; 3]> = vec![];
    for p in &s.puts {
        let How::Hold(ways) = p.how else { continue };
        for f in &p.faces {
            // Held only square to itself, a flat face is like the middle of a part twice as large: nothing is wrong with the stress there.
            let slides = matches!(&s.found[*f as usize].face, Face::Flat { axis, .. } if (0..3).all(|k| ways[k] == (k == *axis)));
            if !slides {
                tri.extend(s.found[*f as usize].tri.iter().map(|t| s.part.tri[*t]));
            }
        }
    }
    for c in geo.curves.iter().filter(|c| c.inner) {
        let n = c.at.len();
        tri.extend((0..if c.ring { n } else { n - 1 }).map(|i| [c.at[i], c.at[(i + 1) % n], c.at[(i + 1) % n]]));
    }
    tri.extend(geo.over.iter().map(|p| [*p; 3]));
    let boxes: Vec<(V, V)> = tri.iter().map(|t| ([0, 1, 2].map(|k| t[0][k].min(t[1][k]).min(t[2][k]) - clear), [0, 1, 2].map(|k| t[0][k].max(t[1][k]).max(t[2][k]) + clear))).collect();
    move |p: V| tri.iter().zip(&boxes).any(|(t, (lo, hi))| (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]) && {
        // A line and a point are triangles too, but ones without a face to stand over.
        let e = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let q = if dot(e, e) > 0. { closest(p, *t) } else {
            let d = sub(t[1], t[0]);
            let u = (dot(sub(p, t[0]), d) / dot(d, d).max(1e-300)).clamp(0., 1.);
            [0, 1, 2].map(|k| t[0][k] + d[k] * u)
        };
        far(p, q) < clear
    })
}

/// One number from three meshes: the last one, how far the last step moved it, how far off it may still be, and whether it has come to rest.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub value: f64,
    /// As a part of the value.
    pub moved: f64,
    /// In the unit of the value.
    pub off: f64,
}

/// What is left of the error after the last of three steps: it goes on shrinking as it did from the first step to the second, but no better than the elements can and no worse than their size.
pub fn rest(v: [f64; 3]) -> Rest {
    let (a, b) = (v[1] - v[0], v[2] - v[1]);
    let sinks = if a * b > 0. { (b / a).abs().clamp(1. / STEP.powi(3), 1. / STEP) } else { 1. / STEP };
    let last = if a * b > 0. { b.abs() } else { b.abs().max(a.abs() / STEP.powi(2)) };
    Rest { value: v[2], moved: b.abs() / v[2].abs().max(1e-300), off: 1.25 * last * sinks / (1. - sinks) }
}

pub fn run(text: &str, dir: &Path) -> Result<Job, String> {
    work(text, dir, &AtomicBool::new(false), &|_| {}).map(|s| s.job)
}

/// `far` hears how much of the work is done, from 0 to 1.
pub fn work(text: &str, dir: &Path, stop: &AtomicBool, far_on: &(dyn Fn(f64) + Sync)) -> Result<Solved, String> {
    let began = std::time::Instant::now();
    let (s, title) = read(text, dir)?;
    let mut geo = Geo::new(&s.part, &s.found, &s.holes, s.puts.iter().filter(|p| matches!(p.how, How::Hold(_))).flat_map(|p| p.faces.iter().copied()).collect())?;
    let usual = geo.usual();
    let (top, by) = s.size.map_or((usual, 1.), |v| (v.min(s.part.size / 2.), (v / usual).min(1.)));
    let last = STEP.powi(2);
    // All three grow together until the finest has no more elements than can be worked in a short time.
    let mut scale = 1.0f64;
    let mut over;
    let floor = s.part.size / 160.;
    loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("stopped.".into());
        }
        over = geo.plain(&s.found, 0.3 * top * scale / last)?;
        let most = if s.size.is_some() { MOST } else { USUAL };
        if tetmesh::count(&geo, &geo.sized(top * scale / last, by * scale / last, floor * scale / last), most).is_some() {
            break;
        }
        if s.size.is_some() {
            return Err(format!("elements of {} mm are too many for this part. Enter a larger size, or leave the line out.", number(s.size.unwrap_or(0.))));
        }
        scale *= 1.12;
        if scale > COARSE {
            return Err("the part is too thin for its size, or has too many small faces, for a mesh of the size that is worked here. Leave small rounds and engravings out of the model, work out a piece of it, or mesh it with another program and use statics fe.".into());
        }
    }
    let first = top * scale;
    let clear = s.clear.unwrap_or(first);
    let left_out = zones(&s, &geo, clear);
    let stuff = Stiff::new(s.e, s.nu);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let step = |w: usize| far_on((done.fetch_add(w, std::sync::atomic::Ordering::Relaxed) + w) as f64 / 100.);
    let one = |n: usize| -> Result<(Level, Tets, tetsolve::Moved, Vec<bool>), String> {
        let mut why = String::new();
        // A mesh that does not close is tried again with the places a little farther apart.
        for wide in [1., 0.93, 1.07, 0.87] {
            let by_n = wide * scale / STEP.powi(n as i32);
            let sizes = geo.sized(top * by_n, by * by_n, floor * by_n);
            let m = match tetmesh::mesh(&geo, &sizes, stop) {
                Ok(m) => m,
                Err(e) if e == "stopped." => return Err(e),
                Err(e) => { why = e; continue }
            };
            step([5, 10, 25][n]);
            let held = holds(&s, &m)?;
            let r = match tetsolve::solve(&m, stuff, &held, &loads(&s, &m)?, stop) {
                Ok(r) => r,
                Err(e) if e.contains("folded") || e.contains("poor") => { why = e; continue }
                Err(e) => return Err(e),
            };
            let out: Vec<bool> = m.at.iter().map(|p| left_out(*p)).collect();
            let v: Vec<f64> = r.stress.iter().map(mises).collect();
            let peak = |judged: bool| (0..v.len()).filter(|i| out[*i] != judged).max_by(|a, b| v[*a].total_cmp(&v[*b]));
            let bends = (0..v.len()).map(|i| (dot(r.u[i], r.u[i]).sqrt(), i)).fold((0., 0), |m, x| if x.0 > m.0 { x } else { m });
            let Some(top_i) = peak(true) else { return Err(format!("all of the part is nearer than {} mm to what is held or to a sharp inner corner, so no stress can be judged. Enter a smaller clear, or hold less of it.", short(clear))) };
            let near = peak(false);
            let l = Level { elements: m.elements.len(), nodes: m.at.len(), size: top * by_n, worst: m.worst, stress: v[top_i], at: m.at[top_i], spread: r.spread[top_i], near: near.map_or(0., |i| v[i]), near_at: near.map_or([0.; 3], |i| m.at[i]), bends: bends.0, bends_at: m.at[bends.1], steps: r.steps };
            step([5, 15, 40][n]);
            return Ok((l, m, r, out));
        }
        Err(format!("no sound mesh could be made of this part: {why}"))
    };
    let all: Vec<Result<_, String>> = std::thread::scope(|t| {
        let one = &one;
        let run: Vec<_> = (0..3).map(|n| t.spawn(move || one(n))).collect();
        run.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("the mesh could not be made: an internal error.".into()))).collect()
    });
    let mut levels = vec![];
    let mut finest = None;
    for r in all {
        let (l, m, moved, out) = r?;
        levels.push(l);
        finest = Some((m, moved, out));
    }
    let Some((m, moved, out)) = finest else { return Err("no mesh was made.".into()) };
    let low = s.part.shape.low.map(f64::from);
    let job = judge(&s, &title, &levels, &m, &moved, clear, over, geo.curves.iter().any(|c| c.inner), low);
    let field = Field { skin: m.skin.iter().map(|x| x.nodes).collect(), stress: moved.stress.iter().map(mises).collect(), tensor: moved.stress, moved: moved.u, at: m.at, out };
    Ok(Solved { job, levels, field, low, limit: s.limit, took: began.elapsed().as_secs_f64() })
}

/// What the three meshes say, held against the limits.
#[allow(clippy::too_many_arguments)]
fn judge(s: &Study, title: &str, v: &[Level], m: &Tets, moved: &tetsolve::Moved, clear: f64, over: usize, sharp: bool, low: V) -> Job {
    let best = &v[v.len() - 1];
    let three = |of: &dyn Fn(&Level) -> f64| -> [f64; 3] { std::array::from_fn(|i| of(&v[i])) };
    let (mut stress, bends) = (rest(three(&|l| l.stress)), rest(three(&|l| l.bends)));
    stress.off = stress.off.max(best.spread).max(DOUBT * stress.value);
    let row = |of: &dyn Fn(&Level) -> f64| v.iter().map(|l| short(of(l))).collect::<Vec<_>>().join(", then ");
    let mut j = Job::new(format!("Stress on a part {title}").trim_end().to_string());
    j.value(STRESS, stress.value, "MPa");
    j.value(BENDS, bends.value, "mm");
    let found = s.limit.map(|l| l / stress.value).filter(|n| n.is_finite());
    if let Some(n) = found {
        j.value(FACTOR, n, "");
    }
    j.value(format!("{STRESS}, change with the last finer mesh"), stress.moved * 100., "percent");
    j.value(format!("{BENDS}, change with the last finer mesh"), bends.moved * 100., "percent");
    let place = |p: V| told(sub(p, low));
    j.lines.extend(s.puts.iter().map(|p| p.said.clone()));
    j.lines.push(format!("largest stress at {}, largest deflection at {}, in mm from the lower corner of the part", place(best.at), place(best.bends_at)));
    // What is left of a sum that is 0.
    let whole = moved.back.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let back = moved.back.map(|v| if v.abs() < whole * 1e-6 { 0. } else { v });
    j.lines.push(format!("the supports push with {} {} {} N", short(back[0]), short(back[1]), short(back[2])));
    j.lines.push(format!("three meshes of {} elements of 10 nodes, the largest {} mm wide", v.iter().map(|l| l.elements.to_string()).collect::<Vec<_>>().join(", then "), v.iter().map(|l| short(l.size)).collect::<Vec<_>>().join(", then ")));
    j.lines.push(format!("largest stress: {} MPa; largest deflection: {} mm", row(&|l| l.stress), row(&|l| l.bends)));
    // Whether the numbers have come to rest.
    let why_stress = if stress.moved > STRESS_MOVES {
        Some(format!("the last finer mesh still moved the stress by {} percent ({} MPa). It has not come to rest, so {} MPa is no result. Enter a smaller size.", short(stress.moved * 100.), row(&|l| l.stress), short(stress.value)))
    } else if best.spread > 0.2 * stress.value {
        Some(format!("the elements at the place of the largest stress differ by {} percent, so the mesh there is too coarse for it. Enter a smaller size.", short(best.spread / stress.value * 100.)))
    } else if v.iter().any(|l| l.worst < 0.05) {
        Some("some elements of the mesh are nearly flat, and a stress from them is not to be trusted. Enter another size.".into())
    } else {
        None
    };
    let why_bends = (bends.moved > BEND_MOVES).then(|| format!("the last finer mesh still moved the deflection by {} percent ({} mm). It has not come to rest. Enter a smaller size.", short(bends.moved * 100.), row(&|l| l.bends)));
    j.checks.push(match &why_stress {
        None => Check { name: "the stress has come to rest".into(), say: Say::Pass, margin: None, unit: String::new(), detail: format!("{} MPa. It may still be off by about {} MPa", row(&|l| l.stress), short(stress.off)) },
        Some(w) => Check::not_checked("the stress has come to rest", w.clone()),
    });
    // The stress against its limit, with the required factor.
    j.checks.push(match s.limit {
        None => Check::not_checked(STRESS, format!("{} MPa. No yield strength was typed.", short(stress.value))),
        Some(l) => {
            let allowed = l / s.factor;
            let said = format!("{} MPa against {} MPa{}", short(stress.value), short(allowed), if s.factor > 1. { format!(", which is {} MPa over the safety factor {}", short(l), number(s.factor)) } else { String::new() });
            if stress.value > allowed && v[1].stress > allowed {
                // Finer meshes do not bring it back under the limit.
                Check::at_most(STRESS, stress.value, allowed, "MPa", said)
            } else if let Some(w) = &why_stress {
                Check::not_checked(STRESS, format!("{said}. {w}"))
            } else if stress.value + stress.off > allowed {
                Check::not_checked(STRESS, format!("{said}. The limit is nearer than the {} MPa by which the number may still be off.", short(stress.off)))
            } else if best.near > allowed {
                Check::not_checked(STRESS, format!("{said}. But nearer than {} mm to what is held{} the mesh shows {} MPa, which is over it. That number is not real: a rigid hold and a sharp corner have a stress without an end. Yet the true one there is not known. Look at that place by hand{}.", short(clear), if sharp { " or to a sharp inner corner" } else { "" }, short(best.near), if sharp { ", or give the corner its round" } else { "" }))
            } else {
                Check::at_most(STRESS, stress.value, allowed, "MPa", said)
            }
        }
    });
    if sharp {
        j.checks.push(Check::not_checked("the sharp inner corner", format!("the part has an inner corner without a round, and the stress in it has no end: the three meshes say {} MPa near it or near what is held. The results above leave out what is nearer than {} mm. Draw the round that the real part has.", row(&|l| l.near), short(clear))));
    }
    let before = j.checks.len();
    j.at_most(BENDS, millimetres_fine(bends.value), s.most, "mm");
    if j.checks[before].say == Say::Pass {
        let limit = s.most.unwrap_or(f64::MAX);
        if let Some(w) = why_bends.or_else(|| (bends.value + bends.off > limit).then(|| format!("the limit is nearer than the {} mm by which the number may still be off.", short(bends.off)))) {
            j.checks[before] = Check::not_checked(BENDS, format!("{}. {w}", j.checks[before].detail));
        }
    } else if let (Say::NotChecked, Some(w)) = (j.checks[before].say, why_bends) {
        j.checks[before].detail += &format!(" {w}");
    }
    if best.near > 0. {
        let grows = v[2].near > v[1].near * 1.03 && v[1].near > v[0].near * 1.03;
        j.notes.push(format!("Not judged: what lies nearer than {} mm to a face that is held rigid{}. The largest stress there is {} MPa at {} on the three meshes{}. A rigid hold has no true stress at its edge.", short(clear), if sharp { " or to an inner corner without a round" } else { "" }, row(&|l| l.near), place(best.near_at), if grows { ", and it grows with every finer mesh, as at every sharp edge" } else { "" }));
    }
    if over > 0 {
        j.notes.push(format!("{over} narrow face{} smaller than the elements, as small chamfers and rounds are, and the mesh runs over {}. No stress is judged beside {}.", if over == 1 { " is" } else { "s are" }, if over == 1 { "it" } else { "them" }, if over == 1 { "it" } else { "them" }));
    }
    if m.straight * 50 > m.skin.len() {
        j.notes.push(format!("{} edges of elements on curved faces had to stay straight.", m.straight));
    }
    j.notes.push("Small moves, one even material that springs back, nothing that touches or slides. A force in a hole pushes on half of its wall, as a pin does, and a force along the hole goes over all of it. What a screw head and its preload do is not in the numbers.".into());
    j
}

fn millimetres_fine(v: f64) -> f64 {
    let by = 10f64.powi(5 - v.abs().max(1e-12).log10().floor() as i32);
    (v * by).round() / by
}

/// What can be held and loaded, by the words to write.
pub fn places(bytes: &[u8], name: &str) -> Result<Vec<(String, String)>, String> {
    let model = crate::partdrawing::Model::read(name, bytes)?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    Ok(model.features().into_iter().filter_map(|f| f.words.map(|w| (w, f.label))).filter(|w| !w.0.starts_with("slant") && seen.insert(w.0.clone())).collect())
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--report"])?;
        let dir = Path::new(&a.file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let text = verdict::read_file(&a.file)?;
        let s = work(&text, dir, &AtomicBool::new(false), &|_| {}).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--report") {
            crate::shop::write_new(Path::new(to), html(&s, &crate::more_a::file_name(&a.file), &text)?.as_bytes())?;
        }
        Ok(s.job.out(a.json))
    };
    done().unwrap_or_else(bad)
}

// ---------- the picture

/// What the colors show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Show {
    Stress,
    Bends,
}

/// How many colors there are from nothing to the most. The next one is for what is not judged.
pub const BANDS: usize = 20;

/// The colors from the least to the most, and grey for where no stress is judged.
pub fn inks() -> Vec<[u8; 3]> {
    const STOPS: [[f64; 3]; 6] = [[40., 70., 170.], [45., 150., 205.], [70., 185., 120.], [225., 210., 70.], [240., 145., 50.], [205., 45., 45.]];
    (0..BANDS).map(|i| {
        let x = i as f64 / (BANDS - 1) as f64 * (STOPS.len() - 1) as f64;
        let k = (x.floor() as usize).min(STOPS.len() - 2);
        [0, 1, 2].map(|c| (STOPS[k][c] + (STOPS[k + 1][c] - STOPS[k][c]) * (x - k as f64)).round() as u8)
    }).chain([[168, 168, 172]]).collect()
}

impl Solved {
    /// What the last color stands for.
    pub fn top(&self, show: Show) -> f64 {
        self.levels.last().map_or(0., |l| match show { Show::Stress => l.stress, Show::Bends => l.bends })
    }

    /// How many times larger than true the bending is drawn, so that it is seen: a tenth of the part at most.
    pub fn enlarged(&self) -> f64 {
        let size = self.field.at.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k]))));
        let want = far(size.0, size.1) * 0.08 / self.top(Show::Bends).max(1e-12);
        let ten = 10f64.powf(want.log10().floor());
        ([5., 2., 1.].into_iter().find(|k| k * ten <= want).unwrap_or(1.) * ten).max(1.)
    }

    /// The surface of the mesh in small triangles with a color for each, moved by `bent` times what it bends.
    pub fn picture(&self, show: Show, bent: f64) -> (quarter_solid::Model, Vec<u8>) {
        const N: usize = 4;
        let f = &self.field;
        let top = self.top(show).max(1e-300);
        let value = |i: usize| match show { Show::Stress => f.stress[i], Show::Bends => dot(f.moved[i], f.moved[i]).sqrt() };
        let place = |i: usize| -> V { [0, 1, 2].map(|k| f.at[i][k] + bent * f.moved[i][k]) };
        let (mut points, mut faces, mut tint): (Vec<[f32; 3]>, Vec<[u32; 3]>, Vec<u8>) = (vec![], vec![], vec![]);
        // Two sides share the places on the edge between them, so that no gap opens.
        let mut on_edge: HashMap<(usize, usize, usize), u32> = HashMap::new();
        for s in &f.skin {
            let corner = s.map(place);
            let worth = s.map(value);
            let left = s.map(|i| if show == Show::Stress && f.out[i] { 1. } else { 0. });
            let shape = |a: usize, b: usize| {
                let l = [(N - a - b) as f64 / N as f64, a as f64 / N as f64, b as f64 / N as f64];
                [l[0] * (2. * l[0] - 1.), l[1] * (2. * l[1] - 1.), l[2] * (2. * l[2] - 1.), 4. * l[0] * l[1], 4. * l[1] * l[2], 4. * l[2] * l[0]]
            };
            // Straight between the six nodes, so that nothing is higher than they are.
            let level = |worth: &[f64; 6], a: f64, b: f64| {
                let l = [1. - a - b, a, b];
                match (0..3).find(|i| l[*i] >= 0.5) {
                    Some(i) => {
                        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                        // Middle nodes: 3 between 0 and 1, 4 between 1 and 2, 5 between 2 and 0.
                        let (mj, mk) = ([3, 4, 5][i], [5, 3, 4][i]);
                        worth[i] * (2. * l[i] - 1.) + worth[mj] * 2. * l[j] + worth[mk] * 2. * l[k]
                    }
                    None => worth[3] * (1. - 2. * l[2]) + worth[4] * (1. - 2. * l[0]) + worth[5] * (1. - 2. * l[1]),
                }
            };
            let mut ids = [[0u32; N + 1]; N + 1];
            for a in 0..=N {
                for b in 0..=N - a {
                    // On an edge from one corner to another one: the lower number first.
                    let c = N - a - b;
                    let key = match (c, a, b) {
                        (0, 0, _) => Some((s[2], s[2], 0)),
                        (0, _, 0) => Some((s[1], s[1], 0)),
                        (_, 0, 0) => Some((s[0], s[0], 0)),
                        (0, _, _) => Some(if s[1] < s[2] { (s[1], s[2], b) } else { (s[2], s[1], a) }),
                        (_, 0, _) => Some(if s[0] < s[2] { (s[0], s[2], b) } else { (s[2], s[0], c) }),
                        (_, _, 0) => Some(if s[0] < s[1] { (s[0], s[1], a) } else { (s[1], s[0], c) }),
                        _ => None,
                    };
                    let mut new = || {
                        let w = shape(a, b);
                        points.push([0, 1, 2].map(|k| (0..6).map(|i| corner[i][k] * w[i]).sum::<f64>() as f32));
                        points.len() as u32 - 1
                    };
                    ids[a][b] = match key { Some(k) => *on_edge.entry(k).or_insert_with(new), None => new() };
                }
            }
            let mut put = |t: [(usize, usize); 3]| {
                let m = [t.iter().map(|x| x.0).sum::<usize>() as f64 / 3. / N as f64, t.iter().map(|x| x.1).sum::<usize>() as f64 / 3. / N as f64];
                faces.push(t.map(|(a, b)| ids[a][b]));
                tint.push(if level(&left, m[0], m[1]) > 0.5 { BANDS as u8 } else { ((level(&worth, m[0], m[1]) / top * BANDS as f64).max(0.) as usize).min(BANDS - 1) as u8 });
            };
            for a in 0..N {
                for b in 0..N - a {
                    put([(a, b), (a + 1, b), (a, b + 1)]);
                    if a + b + 1 < N {
                        put([(a + 1, b), (a + 1, b + 1), (a, b + 1)]);
                    }
                }
            }
        }
        let mut model = quarter_solid::Model::default();
        model.push("part", None, &points, &faces);
        (model, tint)
    }

    /// The largest stress as a person looks for it: the same place on the part as it is drawn.
    pub fn marked(&self, show: Show, bent: f64) -> [f32; 3] {
        let Some(l) = self.levels.last() else { return [0.; 3] };
        let at = match show { Show::Stress => l.at, Show::Bends => l.bends_at };
        let i = (0..self.field.at.len()).min_by(|a, b| far(self.field.at[*a], at).total_cmp(&far(self.field.at[*b], at))).unwrap_or(0);
        [0, 1, 2].map(|k| (self.field.at[i][k] + bent * self.field.moved[i][k]) as f32)
    }

    /// What a person reads who presses on a small triangle of the picture: von Mises in MPa, how far it moves in mm, the place from the lower corner, and whether a stress is judged there.
    pub fn read(&self, triangle: usize, spot: [f32; 3], bent: f64) -> Option<(f64, f64, V, bool)> {
        const EACH: usize = 16;
        let (f, p) = (&self.field, spot.map(f64::from));
        let drawn = |i: usize| -> V { [0, 1, 2].map(|k| f.at[i][k] + bent * f.moved[i][k]) };
        let i = f.skin.get(triangle / EACH)?.iter().copied().min_by(|a, b| far(drawn(*a), p).total_cmp(&far(drawn(*b), p)))?;
        Some((f.stress[i], dot(f.moved[i], f.moved[i]).sqrt(), sub(f.at[i], self.low), !f.out[i]))
    }

    /// The stress at the node nearest to a place of the file, for a test and for a pointer.
    pub fn stress_at(&self, p: V) -> ([f64; 6], V) {
        let i = (0..self.field.at.len()).min_by(|a, b| far(self.field.at[*a], p).total_cmp(&far(self.field.at[*b], p))).unwrap_or(0);
        (self.field.tensor[i], self.field.at[i])
    }
}

fn base64(b: &[u8]) -> String {
    const S: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = u32::from(c[0]) << 16 | u32::from(c.get(1).copied().unwrap_or(0)) << 8 | u32::from(c.get(2).copied().unwrap_or(0));
        for k in 0..4 {
            out.push(if k <= c.len() { S[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The part in color, as a PNG.
pub fn image(s: &Solved, show: Show, bent: f64, w: usize, h: usize) -> Result<Vec<u8>, String> {
    use quarter_solid::{draw, Camera, Layer, Scene, Shape};
    let (model, tint) = s.picture(show, bent);
    let shape = std::sync::Arc::new(Shape::new(model));
    let camera = Camera::around(shape.low, shape.high);
    // Shape::new may leave out a face without area, and then the colors would slide.
    if shape.model.faces.len() != tint.len() {
        return Err("the picture could not be drawn.".into());
    }
    let layers = [Layer { tint: std::sync::Arc::new(tint), ..Layer::of(shape) }];
    let scene = Scene { layers: &layers, inks: &inks(), plain: [176, 190, 212], back: [255; 3], edge: [44, 54, 72], open: [226, 148, 98], picked: &[], cut: None, edges: true, haze: 0.58, ground: None };
    crate::picture::png(w, h, &[draw(&scene, &camera, w, h, 2).pixels], 2)
}

/// A page to print or to hand over: both pictures with their scale, the results, and the inputs that make them again.
pub fn html(s: &Solved, name: &str, text: &str) -> Result<String, String> {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let bent = s.enlarged();
    let mut pictures = String::new();
    for (show, what, unit) in [(Show::Stress, "Von Mises stress", "MPa"), (Show::Bends, "Deflection", "mm")] {
        let bar: String = inks()[..BANDS].iter().map(|c| format!("<i style=\"background:rgb({},{},{})\"></i>", c[0], c[1], c[2])).collect();
        let top = s.top(show);
        pictures += &format!("<figure><img alt=\"{what}\" src=\"data:image/png;base64,{}\"><div class=\"bar\">{bar}</div><div class=\"ends\"><span>0</span><span>{}</span><span>{} {unit}</span></div><figcaption>{what}. Drawn bent {} times as far as it is.{}</figcaption></figure>\n",
            base64(&image(s, show, bent, 900, 640)?), short(top / 2.), short(top), number(bent), if show == Show::Stress && s.field.out.iter().any(|o| *o) { " Grey: too near to what is held or to a sharp inner corner, so not judged." } else { "" });
    }
    let row = |c: &Check| { let class = match c.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "open" }; format!("<div class=\"{class}\">{}</div>\n", safe(verdict::check_line(c).trim())) };
    let values: String = s.job.values.iter().map(|(n, v, u)| format!("<tr><td>{}</td><td>{} {u}</td></tr>\n", safe(n), short(*v))).collect();
    let checks: String = s.job.checks.iter().map(row).collect();
    let lines: String = s.job.lines.iter().chain(&s.job.notes).map(|l| format!("<p>{}</p>\n", safe(l))).collect();
    Ok(format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{0}</title><style>body{{font:14px/1.5 sans-serif;max-width:62em;margin:2em auto;padding:0 1em}}figure{{margin:1.5em 0;break-inside:avoid}}img{{max-width:100%}}.bar{{display:flex;height:14px;max-width:420px}}.bar i{{flex:1;-webkit-print-color-adjust:exact;print-color-adjust:exact}}.ends{{display:flex;justify-content:space-between;max-width:420px}}td{{padding:2px 1.5em 2px 0}}pre{{font:12px/1.6 monospace;white-space:pre-wrap;border:1px solid #bbb;padding:1em}}.pass{{color:#060}}.fail{{color:#a00;font-weight:bold}}.open{{color:#850}}</style></head><body>\n<h1>{0}</h1>\n<p>{1}</p>\n<h2>Results</h2>\n<table>{values}</table>\n{checks}{pictures}<h2>How it was worked out</h2>\n{lines}<h2>Inputs</h2>\n<pre>{2}</pre>\n<p>Statics {3}, {4}. SHA-256 of the inputs: {5}</p>\n<p>Whether the part is acceptable is for the engineer to decide.</p>\n</body></html>\n",
        safe(&s.job.title), safe(name), safe(text), env!("CARGO_PKG_VERSION"), quarter_report::today(), quarter_report::sha256(text.as_bytes())))
}
