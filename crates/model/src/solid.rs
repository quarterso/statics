//! Makes the solid of a part, step by step. The only place that names the geometry engine, so another one could stand
//! here. Each step works on a copy; one that does not work leaves the solid as it was and says why.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::f64::consts::TAU;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use quarter_solid::{Edge, Model, Shape as Look};
use solidcore::curve::curve::CurveKind;
use solidcore::kernel::UpstreamFixes;
use solidcore::topology::{brep::seam_turn::turn_seam, edge};
use solidcore_ops::provenance::{Carrier, FIRST_ID, Provenance};
use solidcore_ops::query::Query;
use solidcore_ops::sweep::{Curve, DraftCorner, LoftSection, SweepFrame, extrude, loft, match_loft_sections, revolve, sweep_placed};
use solidcore_ops::{Blend, BlendOptions, Body, BooleanOp, Corners, Order, affine, blend_ordered, boolean::boolean, make_cylinder, offset, session, tangent_chain};
use solidcore_record::brep::{Brep as Record, Loop, Shell, Surface};

use crate::SCREWS;
use crate::doc::{Doc, Make, Outline, Place, Shape, Step, Worked, length, plain, worked};
use crate::draw::{Frame, Piece, Ring, ring};

/// The name of a face, which the engine carries along through every cut and join.
#[derive(Clone, Debug, PartialEq)]
struct Tag(Arc<str>);

impl Provenance for Tag {
    const ID: u64 = FIRST_ID + 71;
    fn split(&self, _: Option<&Self>) -> Option<Self> {
        Some(self.clone())
    }
    fn merge(&self, has: Option<&Self>) -> Option<Self> {
        has.is_none().then(|| self.clone())
    }
    fn coincident(&self, has: Option<&Self>) -> Option<Self> {
        has.is_none().then(|| self.clone())
    }
}

/// An edge of the solid, for drawing and for picking.
#[derive(Clone, Debug)]
pub struct Wire {
    /// The two faces beside it: "Plate.side 1 & Plate.top".
    pub name: String,
    pub points: Vec<[f32; 3]>,
    /// A seam of a round face, which is no edge to a person.
    pub seam: bool,
}

/// What came out.
#[derive(Clone, Default)]
pub struct Built {
    pub look: Arc<Look>,
    /// For each triangle, its face, and for each face, its name.
    pub face_of: Vec<u32>,
    pub faces: Vec<String>,
    pub wires: Vec<Wire>,
    /// The step, and why it did nothing.
    pub wrong: Vec<(usize, String)>,
    /// The step, and what may not be as it was meant, though it was made.
    pub notes: Vec<(usize, String)>,
    /// How many separate pieces the part is in.
    pub pieces: usize,
    /// The faces of closed cavities.
    cavity: Vec<usize>,
    /// Values that could not be worked out.
    pub values: Vec<Worked>,
    /// The planes that can be drawn on: the three first ones and every flat face.
    pub planes: HashMap<String, Frame>,
    pub volume: Option<f64>,
    /// The corners of the box around it, and whether that is exact.
    pub sides: Option<([f64; 3], [f64; 3], bool)>,
    pub step_file: Option<String>,
}

#[derive(Default)]
struct State {
    body: Option<Body>,
    planes: HashMap<String, Frame>,
    /// The ends of a revolve, which had the name of the wall beside them before. Files still say that name.
    before: HashMap<String, String>,
    /// What each step added or took away, to do it again elsewhere.
    tools: Vec<Tool>,
    pieces: usize,
    /// Closed cavities.
    voids: usize,
    /// Of the last step.
    notes: Vec<String>,
    /// Places whose plane was another one under the rules of before, with what is different.
    moved: HashMap<String, &'static str>,
    /// The part is drawn with the rules of now.
    current: bool,
}

/// What a step adds or takes away, as one body, and each outline of it by its name.
struct Tool {
    step: String,
    body: Body,
    op: BooleanOp,
    parts: Vec<(String, Body)>,
    /// Of each of the parts what a counterbore or a countersink takes beside its hole, with its name.
    heads: Vec<(String, Body)>,
}

impl State {
    fn copy(&self) -> Result<State, String> {
        let one = |b: &Body| b.copy().map_err(say);
        let each = |t: &Tool| Ok(Tool { step: t.step.clone(), body: one(&t.body)?, op: t.op, parts: t.parts.iter().map(|(n, b)| Ok((n.clone(), one(b)?))).collect::<Out<_>>()?, heads: t.heads.iter().map(|(n, b)| Ok((n.clone(), one(b)?))).collect::<Out<_>>()? });
        Ok(State { pieces: self.pieces, voids: self.voids, notes: vec![], body: self.body.as_ref().map(one).transpose()?, planes: self.planes.clone(), before: self.before.clone(), moved: self.moved.clone(), current: self.current, tools: self.tools.iter().map(each).collect::<Out<_>>()? })
    }
}

/// Keeps the solid after each step, so a change to the last one is quick however long the list is.
#[derive(Default)]
pub struct Engine {
    kept: Vec<(u64, State, Option<String>)>,
}

type Out<T> = Result<T, String>;

/// The engine's own words, made fit for a person where they are known.
fn say(e: solidcore_ops::Error) -> String {
    use solidcore_ops::Error as E;
    match &e {
        E::NoRoom { .. } => "Too large for the adjacent faces.".into(),
        E::Empty => "This removes the whole part.".into(),
        E::NoEffect { .. } => "This step changes nothing.".into(),
        E::TooLarge { size, .. } if *size > 0. => format!("Too large. The maximum here is about {} mm.", quarter_units::number(*size)),
        E::TooLarge { .. } => "Too large.".into(),
        E::SectionPastCorner { reach, radius, .. } => format!("The bend radius of {} mm is too small: the profile reaches {} mm in from the path.", quarter_units::number(*radius), quarter_units::number(*reach)),
        _ => { let s = e.to_string(); if s.len() > 220 { format!("{}…", s.chars().take(220).collect::<String>()) } else { s } }
    }
}

const FIRST: [(&str, [f64; 3], [f64; 3]); 3] = [("ground", [1., 0., 0.], [0., 0., 1.]), ("front", [1., 0., 0.], [0., -1., 0.]), ("right", [0., 1., 0.], [1., 0., 0.])];

impl Engine {
    /// Makes the part. It needs room on the stack, so it runs on a thread of its own.
    pub fn build(self, doc: Doc, export: bool) -> (Engine, Built) {
        let run = move || {
            let mut me = self;
            let _ = session::set_thread_fixes(UpstreamFixes::NAMES.iter().copied());
            let b = me.go(&doc, export);
            (me, b)
        };
        std::thread::Builder::new().name("part".into()).stack_size(256 << 20).spawn(run).ok().and_then(|t| t.join().ok()).unwrap_or_else(|| (Engine::default(), Built { wrong: vec![(0, "The geometry engine failed on this part. Undo the last change.".into())], ..Built::default() }))
    }

    fn go(&mut self, doc: &Doc, export: bool) -> Built {
        let values = worked(&doc.values);
        let size = |t: &str| length(t, &values);
        let number = |t: &str| plain(t, &values);
        let mut out = Built { values: values.clone(), ..Built::default() };
        let mut key = DefaultHasher::new();
        doc.rules.hash(&mut key);
        out.values.iter().for_each(|(n, v)| { n.hash(&mut key); v.as_ref().map(|v| v.0.to_bits()).map_err(|_| 0).unwrap_or(0).hash(&mut key) });
        let mut good = 0;
        for (i, s) in doc.steps.iter().enumerate() {
            format!("{s:?}").hash(&mut key);
            let k = key.finish();
            if good == i && self.kept.get(i).is_some_and(|x| x.0 == k) {
                good = i + 1;
                continue;
            }
            self.kept.truncate(i);
            let before = match self.kept.last() {
                Some(x) => x.1.copy(),
                None => Ok(State { current: doc.rules >= crate::doc::RULES_NOW, planes: FIRST.iter().map(|(n, x, o)| (n.to_string(), Frame { at: [0.; 3], x: *x, out: *o })).collect(), ..State::default() }),
            };
            let made = before.and_then(|b| {
                if s.off {
                    return Ok((b, None));
                }
                let safe = b.copy()?;
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(b, s, &size, &number).and_then(|mut n| { (n.pieces, n.voids) = n.body.as_ref().map_or(Ok((0, 0)), rooms)?; Ok(n) }))).unwrap_or_else(|_| Err("The geometry engine failed at this step.".into()));
                Ok(match done { Ok(n) => (n, None), Err(e) => (safe, Some(e)) })
            });
            match made {
                Ok((state, wrong)) => self.kept.push((k, state, wrong)),
                Err(e) => {
                    out.wrong.push((i, e));
                    return out;
                }
            }
        }
        self.kept.truncate(doc.steps.len());
        out.wrong = self.kept.iter().enumerate().filter_map(|(i, x)| Some((i, x.2.clone()?))).collect();
        let Some((_, state, _)) = self.kept.last() else {
            out.planes = FIRST.iter().map(|(n, x, o)| (n.to_string(), Frame { at: [0.; 3], x: *x, out: *o })).collect();
            return out;
        };
        out.planes = state.planes.clone();
        out.pieces = state.pieces;
        out.notes = self.kept.iter().enumerate().flat_map(|(i, x)| x.1.notes.iter().map(move |n| (i, n.clone()))).collect();
        // The last step that left more pieces than there were, if they are still apart at the end.
        let before = |i: usize| if i == 0 { 1 } else { self.kept[i - 1].1.pieces.max(1) };
        if state.pieces > 1 && let Some(i) = (0..self.kept.len()).rev().find(|i| self.kept[*i].1.pieces > before(*i)) {
            out.notes.push((i, format!("The part is in {} separate pieces since this step.", self.kept[i].1.pieces)));
            out.notes.sort_by_key(|n| n.0);
        }
        // A shell with no open face has a cavity because somebody asked for it.
        for i in (0..self.kept.len()).filter(|_| state.voids > 0) {
            let asked = matches!(&doc.steps[i].make, Make::Hollow { open, .. } if open.is_empty());
            if !asked && self.kept[i].1.voids > if i == 0 { 0 } else { self.kept[i - 1].1.voids } {
                out.notes.push((i, "There is a closed cavity inside the part since this step.".into()));
            }
        }
        if let Some(b) = &state.body {
            // What was found twice is told at the later step of the two.
            let mut told: Vec<(usize, String)> = thin(b).unwrap_or_default().into_iter().map(|(x, y)| {
                let of = |n: &str| doc.steps.iter().rposition(|s| n.strip_prefix(s.name.as_str()).is_some_and(|r| r.starts_with('.'))).unwrap_or(0);
                (of(&x).max(of(&y)), format!("The wall between {x} and {y} is thinner than 0.01 mm."))
            }).collect();
            told.sort();
            told.dedup();
            let more = told.len().saturating_sub(5);
            told.truncate(5);
            if more > 0 && let Some(last) = told.last_mut() {
                last.1 += &format!(" And {more} more such walls.");
            }
            out.notes.extend(told);
            out.notes.sort_by_key(|n| n.0);
            if let Err(e) = look(b, doc, &mut out) {
                out.wrong.push((doc.steps.len().saturating_sub(1), e));
            }
            out.volume = b.volume(1e-7).ok();
            out.sides = around(b).ok();
            if export {
                let header = solidcore_step::write::product::Header { file_name: doc.name.clone(), originating_system: "Statics".into(), preprocessor_version: "solidcore".into(), ..Default::default() };
                out.step_file = solidcore_step::write::product::solidcore_bodies(&[(if doc.name.is_empty() { "Part" } else { &doc.name }, b)], &header).ok();
            }
        }
        out
    }
}

impl Built {
    /// Whether a hole that was found in it is a closed cavity, which no tool reaches: its wall is that of one.
    pub fn closed(&self, h: &quarter_solid::Hole) -> bool {
        let m = &self.look.model;
        m.faces.iter().zip(&self.face_of).filter(|(_, f)| self.cavity.contains(&(**f as usize))).any(|(t, _)| t.iter().all(|p| {
            let d = [0, 1, 2].map(|k| m.points[*p as usize][k] as f64 - h.at[k]);
            let along = dot(d, h.along);
            ((dot(d, d) - along * along).max(0.).sqrt() - h.across / 2.).abs() < 0.02 && along.abs() < h.long / 2. + 0.02
        }))
    }

    /// The plane that something is drawn on, if it is there.
    pub fn frame(&self, p: &Place) -> Option<Frame> {
        let on = if p.on.trim().is_empty() { "ground" } else { p.on.trim() };
        let f = self.planes.get(on).copied().or_else(|| FIRST.iter().find(|x| x.0 == on).map(|(_, x, o)| Frame { at: [0.; 3], x: *x, out: *o }))?;
        Some(if p.lift.trim().is_empty() { f } else { f.lifted(length(&p.lift, &self.values).ok()?) })
    }

    /// The drawing of a step, as lines in space, for the screen.
    pub fn sketch(&self, s: &Step) -> Vec<Vec<[f32; 3]>> {
        let (Make::Pull { place, shapes, .. } | Make::Turn { place, shapes, .. } | Make::Sweep { place, shapes, .. } | Make::Loft { place, shapes, .. }) = &s.make else { return vec![] };
        let size = |t: &str| length(t, &self.values);
        let number = |t: &str| plain(t, &self.values);
        let state = State { planes: self.planes.clone(), ..State::default() };
        if let Some(k) = s.make.sketch() {
            let Ok(f) = plane(&state, place, &size) else { return vec![] };
            let at = crate::doc::solve::solve(k, &size, &number).unwrap_or_else(|_| crate::doc::pen::drawn(k));
            return k.items.iter().map(|i| crate::doc::pen::trace(k, &at, &i.id()).into_iter().map(|p| f.put(p).map(|x| x as f32)).collect::<Vec<_>>()).filter(|l| !l.is_empty()).collect();
        }
        let (Ok(f), Ok((all, _))) = (plane(&state, place, &size), rings(shapes, &size, &number)) else { return vec![] };
        all.iter().map(|(r, _)| { let mut p: Vec<[f32; 3]> = crate::draw::points(r).iter().map(|p| f.put(*p).map(|x| x as f32)).collect(); p.extend(p.first().copied()); p }).collect()
    }
}

/// Triangles, names and edges of the solid, for the screen.
fn look(b: &Body, doc: &Doc, out: &mut Built) -> Out<()> {
    let (record, order) = b.to_record().map_err(say)?;
    let tags = b.carried::<Tag>(&order).map_err(say)?;
    out.cavity = record.regions.iter().skip(1).filter(|r| r.void).flat_map(|r| &r.shells).flat_map(|s| match &record.shells[*s as usize] { Shell::Faces { faces, .. } => faces.iter().map(|f| f.face as usize).collect(), _ => vec![] }).collect();
    out.faces = tags.faces.iter().enumerate().map(|(i, t)| t.as_ref().map_or_else(|| format!("face {}", i + 1), |t| t.0.to_string())).collect();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for v in &record.vertices {
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(v.point[k]), hi[k].max(v.point[k])));
    }
    let size = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt().max(1e-3);
    let (plan, _) = solidcore_tess::plan(&record, &solidcore_tess::MeshTolerance::display_of(size), size).map_err(|e| format!("Could not be displayed: {e}"))?;
    let (mesh, _) = plan.evaluate();
    let points: Vec<[f32; 3]> = mesh.positions.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    // The shape leaves out triangles whose corners meet. The list of faces has to leave out the same ones.
    let same = |a: u32, b: u32| points[a as usize].map(|x| (x + 0.).to_bits()) == points[b as usize].map(|x| (x + 0.).to_bits());
    let keep: Vec<usize> = (0..mesh.triangles.len()).filter(|&i| { let [a, b, c] = mesh.triangles[i]; !same(a, b) && !same(b, c) && !same(c, a) }).collect();
    out.face_of = keep.iter().map(|&i| mesh.tri_face[i]).collect();
    let mut m = Model::default();
    m.push(if doc.name.is_empty() { "Part" } else { &doc.name }, None, &points, &keep.iter().map(|&i| mesh.triangles[i]).collect::<Vec<_>>());
    let mut look = Look::new(m);
    let q = Query::new(&record);
    out.wires = (0..record.edges.len()).map(|e| {
        let mut f: Vec<usize> = record.edges[e].uses.iter().map(|u| u.face as usize).collect();
        f.sort_unstable();
        f.dedup();
        let mut names: Vec<&str> = f.iter().map(|&f| out.faces[f].as_str()).collect();
        names.sort_unstable();
        Wire { seam: f.len() < 2, name: names.join(" & "), points: q.edge_points(e, size * 4e-4).unwrap_or_default().iter().map(|(_, p)| [p.x as f32, p.y as f32, p.z as f32]).collect() }
    }).collect();
    look.edges = out.wires.iter().filter(|w| !w.seam).flat_map(|w| w.points.windows(2).map(|p| Edge { a: p[0], b: p[1], open: false }).collect::<Vec<_>>()).collect();
    out.look = Arc::new(look);
    Ok(())
}

fn curve(p: &Piece, f: &Frame) -> Curve {
    match *p {
        Piece::Line(a, b) => Curve::Line { start: f.put(a), end: f.put(b) },
        Piece::Arc(c, r, from, by) => {
            let (from, by, axis) = if by > 0. { (from, by, f.out) } else { (-from, -by, f.out.map(|x| -x)) };
            let from = from.rem_euclid(TAU);
            Curve::Arc { center: f.put(c), axis, reference: f.x, radius: r, start: from, end: from + by }
        }
    }
}

fn vec3(p: [f64; 3]) -> solidcore_ops::bspline::Vec3 {
    solidcore_ops::bspline::Vec3 { x: p[0], y: p[1], z: p[2] }
}

fn add3(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How many pieces a body is in, the rooms of space that are material, and how many closed cavities it has.
fn rooms(b: &Body) -> Out<(usize, usize)> {
    let (r, _) = b.to_record().map_err(say)?;
    let voids = r.regions.iter().skip(1).filter(|r| r.void).count();
    Ok((r.regions.len().saturating_sub(1 + voids), voids))
}

/// A wall of less than this, in mm, no one can make.
const THIN: f64 = 0.01;

/// The pairs of faces with less than [`THIN`] of material between them, or none: flat and round ones, each held against each
/// with a formula. Other faces are not looked at, and nothing is said of a wall that is only rather thin.
fn thin(b: &Body) -> Out<Vec<(String, String)>> {
    enum Form {
        Flat([f64; 3], [f64; 3]),
        /// A place on its axis, the axis, the radius, and whether it is a hole.
        Round([f64; 3], [f64; 3], f64, bool),
    }
    let (r, order) = b.to_record().map_err(say)?;
    let tags = b.carried::<Tag>(&order).map_err(say)?;
    let q = Query::new(&r);
    let mut rim: Vec<Vec<[f64; 3]>> = vec![vec![]; r.faces.len()];
    for (e, edge) in r.edges.iter().enumerate() {
        let points: Vec<[f64; 3]> = q.edge_points(e, 0.05).unwrap_or_default().iter().map(|(_, p)| [p.x, p.y, p.z]).collect();
        // A straight edge has only its ends, and something may lie across its middle.
        let points: Vec<[f64; 3]> = if let [a, z] = points[..] { (0..=8).map(|i| [0, 1, 2].map(|k| a[k] + (z[k] - a[k]) * i as f64 / 8.)).collect() } else { points };
        let mut faces: Vec<usize> = edge.uses.iter().map(|u| u.face as usize).collect();
        faces.dedup();
        faces.into_iter().for_each(|f| rim[f].extend(&points));
    }
    let less = |a: [f64; 3], b: [f64; 3]| add3(a, b, -1.);
    let long = |v: [f64; 3]| dot(v, v).sqrt();
    let forms: Vec<(usize, Form)> = (0..r.faces.len()).filter_map(|f| Some((f, match &r.faces[f].surface {
        Surface::Cylinder { frame, radius } => {
            let (c, a, p) = (frame.origin, cross(frame.x_axis, frame.y_axis), *rim[f].first()?);
            let n = q.face_normal(f, q.face_uv(f, vec3(p), 1e-5)?)?;
            Form::Round(c, a, *radius, dot([n.x, n.y, n.z], less(p, c)) < 0.)
        }
        _ => flat(&r, f).map(|(on, out)| Form::Flat(on, out))?,
    }))).collect();
    // Whether the wall is there: both its sides, at the same spot.
    let both = |f: usize, g: usize, p: [f64; 3], u: [f64; 3], gap: f64| q.face_contains(f, vec3(p), 1e-6) && q.face_contains(g, vec3(add3(p, u, gap)), 1e-6);
    let close = |gap: f64| (-1e-7..THIN - 1e-9).contains(&gap);
    let mut out = vec![];
    for (i, (f, a)) in forms.iter().enumerate() {
        for (g, b) in &forms[i + 1..] {
            let (f, g, a, b) = match (a, b) { (Form::Flat(..), Form::Round(..)) | (Form::Round(.., false), Form::Round(.., true)) => (*g, *f, b, a), _ => (*f, *g, a, b) };
            // Along a hole, at nine places between its ends.
            let along = |c: [f64; 3], way: [f64; 3], f: usize| {
                let (lo, hi) = rim[f].iter().map(|p| dot(less(*p, c), way)).fold((f64::MAX, f64::MIN), |m, t| (m.0.min(t), m.1.max(t)));
                (0..9).map(move |k| add3(c, way, lo + (hi - lo) * (k as f64 + 0.5) / 9.))
            };
            let found = match (a, b) {
                (Form::Round(c, way, r, true), Form::Flat(on, n)) if dot(*way, *n).abs() < 1e-9 => {
                    let gap = dot(less(*on, *c), *n) - r;
                    close(gap) && along(*c, *way, f).any(|m| both(f, g, add3(m, *n, *r), *n, gap))
                }
                (Form::Round(c, way, r, true), Form::Round(d, other, s, hole)) => {
                    let w = less(*d, *c);
                    let tilt = dot(*way, *other);
                    if tilt.abs() > 1. - 1e-12 {
                        let across = add3(w, *way, -dot(w, *way));
                        let far = long(across);
                        // Between two holes it is thinnest on the line that joins them, and inside a round where the hole is off to.
                        let gap = if *hole { far - r - s } else { s - r - far };
                        let u = if far > 1e-9 { across.map(|v| v / if *hole { far } else { -far }) } else { let p = less(rim[f][0], *c); let p = add3(p, *way, -dot(p, *way)); let l = long(p); p.map(|v| v / l) };
                        close(gap) && along(*c, *way, f).any(|m| both(f, g, add3(m, u, *r), u, gap))
                    } else if *hole {
                        // Two holes that cross beside each other: the spot where their axes are closest.
                        let k = 1. - tilt * tilt;
                        let (x, y) = (dot(w, *way), dot(w, *other));
                        let (p, q) = (add3(*c, *way, (x - tilt * y) / k), add3(*d, *other, (tilt * x - y) / k));
                        let u = less(q, p);
                        let far = long(u);
                        let gap = far - r - s;
                        close(gap) && { let u = u.map(|v| v / far); both(f, g, add3(p, u, *r), u, gap) }
                    } else { false }
                }
                (Form::Flat(on, n), Form::Flat(to, m)) if dot(*n, *m) < -1. + 1e-12 => {
                    // From the one behind to the one in front, out of both.
                    let gap = dot(less(*on, *to), *n);
                    gap > 1e-7 && close(gap) && (rim[f].iter().any(|p| both(f, g, *p, *n, -gap)) || rim[g].iter().any(|p| both(g, f, *p, *n, gap)))
                }
                _ => false,
            };
            if found {
                let of = |f: usize| tags.faces[f].as_ref().map_or_else(|| format!("face {}", f + 1), |t| t.0.to_string());
                let (x, y) = (of(f), of(g));
                out.push(if x < y { (x, y) } else { (y, x) });
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The box around a solid, exactly, and whether it is exact. The outermost point of a flat face, a cylinder or a cone is on
/// one of its edges, and that of a ball or a ring is known by a formula. For any other surface its edges are all that is
/// looked at, and then it is only about right.
fn around(b: &Body) -> Out<([f64; 3], [f64; 3], bool)> {
    let (r, _) = b.to_record().map_err(say)?;
    let q = Query::new(&r);
    let (mut lo, mut hi, mut exact) = ([f64::MAX; 3], [f64::MIN; 3], true);
    let mut take = |p: [f64; 3]| (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
    r.vertices.iter().for_each(|v| take(v.point));
    for e in 0..r.edges.len() {
        let Some(points) = q.edge_points(e, 0.05) else { exact = false; continue };
        points.iter().for_each(|(_, p)| take([p.x, p.y, p.z]));
        if points.len() < 3 {
            continue;
        }
        // Between two of these points an edge can turn back. There its slope along x, y or z is 0.
        for w in points.windows(2) {
            let slope = |t: f64, k: usize| q.edge_at(e, t).map(|(_, d)| [d.x, d.y, d.z][k]);
            for k in 0..3 {
                let (mut t, mut u) = (w[0].0, w[1].0);
                let (Some(a), Some(z)) = (slope(t, k), slope(u, k)) else { exact = false; break };
                if a * z >= 0. {
                    continue;
                }
                for _ in 0..60 {
                    let m = (t + u) / 2.;
                    if slope(m, k).is_some_and(|s| s * a > 0.) { t = m } else { u = m }
                }
                if let Some((p, _)) = q.edge_at(e, t) {
                    take([p.x, p.y, p.z]);
                }
            }
        }
    }
    for (f, face) in r.faces.iter().enumerate() {
        let tops: Vec<[f64; 3]> = match &face.surface {
            Surface::Plane { .. } | Surface::PlaneThrough { .. } | Surface::Cylinder { .. } | Surface::Cone { .. } => continue,
            Surface::Sphere { frame, radius } => (0..6).map(|i| { let mut p = frame.origin; p[i / 2] += if i % 2 == 0 { *radius } else { -radius }; p }).collect(),
            Surface::BallPatch { center, radius } => (0..6).map(|i| { let mut p = *center; p[i / 2] += if i % 2 == 0 { *radius } else { -radius }; p }).collect(),
            Surface::Torus { frame, major_radius, minor_radius, .. } => (0..6).flat_map(|i| {
                let mut k = [0.; 3];
                k[i / 2] = if i % 2 == 0 { 1. } else { -1. };
                let z = cross(frame.x_axis, frame.y_axis);
                let flat = add3(k, z, -dot(k, z));
                let l = dot(flat, flat).sqrt();
                // Seen along its axis every spot of its ridge is as far out, and its edges and corners have those.
                let round = if l > 1e-9 { flat.map(|v| v / l) } else { frame.x_axis };
                [1., -1.].map(|s| add3(add3(frame.origin, round, s * major_radius), k, *minor_radius))
            }).collect(),
            _ => { exact = false; continue }
        };
        tops.into_iter().filter(|p| q.face_contains(f, vec3(*p), 1e-6)).for_each(&mut take);
    }
    Ok((lo, hi, exact))
}

/// How far along a direction the solid reaches from a point, both ways.
fn reach(b: &Body, at: [f64; 3], way: [f64; 3]) -> Out<(f64, f64)> {
    let (lo, hi, _) = around(b)?;
    let (mut a, mut z) = (f64::MAX, f64::MIN);
    for i in 0..8 {
        let p = [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] });
        let d = dot([0, 1, 2].map(|k| p[k] - at[k]), way);
        (a, z) = (a.min(d), z.max(d));
    }
    Ok((a, z))
}

/// Which way a flat face looks, out of the material, and a point of it.
fn flat(r: &Record, face: usize) -> Option<([f64; 3], [f64; 3])> {
    let (o, n) = match &r.faces[face].surface {
        Surface::Plane { origin, u_axis, v_axis } => (*origin, cross(*u_axis, *v_axis)),
        Surface::PlaneThrough { origin, u_point, v_point } => (*origin, cross([0, 1, 2].map(|k| u_point[k] - origin[k]), [0, 1, 2].map(|k| v_point[k] - origin[k]))),
        _ => return None,
    };
    let forward = r.shells.iter().find_map(|s| if let Shell::Faces { faces, .. } = s { faces.iter().find(|f| f.face as usize == face).map(|f| f.forward) } else { None }).unwrap_or(true);
    let l = dot(n, n).sqrt();
    Some((o, n.map(|x| x / l * if forward { 1. } else { -1. })))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The middle of each edge of a face.
fn middles(r: &Record, q: &Query, face: usize) -> Vec<[f64; 3]> {
    r.faces[face].loops.iter().flat_map(|l| if let Loop::Edges { edges } = l { edges.iter().map(|e| e.edge as usize).collect() } else { vec![] }).filter_map(|e: usize| {
        let [a, b] = q.edge_interval(e)?;
        q.edge_at(e, (a + b) / 2.).map(|(p, _)| [p.x, p.y, p.z])
    }).collect()
}

/// Gives every face of a fresh solid its name.
fn name_faces(b: &Body, name: impl Fn(&Record, &Query, usize) -> String) -> Out<()> {
    let (r, order) = b.to_record().map_err(say)?;
    let q = Query::new(&r);
    let tags = (0..r.faces.len()).map(|f| (Carrier::Face(f), Tag(name(&r, &q, f).into()))).collect();
    b.attach(&order, tags).map_err(say)
}

type Sized<'a> = dyn Fn(&str) -> Result<f64, String> + 'a;

/// The outlines, with what the solver had to say of them.
fn rings(shapes: &[Shape], size: &Sized, number: &Sized) -> Out<(Vec<(Ring, bool)>, Vec<String>)> {
    if shapes.is_empty() {
        return Err("No profile yet.".into());
    }
    if let [Shape { kind: Outline::Sketch(s), .. }] = shapes {
        let at = crate::doc::solve::solve(s, size, number).map_err(|w| w.why)?;
        let all = crate::draw::outlines(s, &at)?;
        return Ok((all, at.notes));
    }
    let zero = |t: &str| if t.trim().is_empty() { Ok(0.) } else { size(t) };
    shapes.iter().enumerate().map(|(i, s)| {
        let which = |what: &str, e: String| if shapes.len() > 1 { format!("Shape {}, {what}: {e}", i + 1) } else { format!("{}: {e}", what) };
        let at = [zero(&s.at[0]).map_err(|e| which("place", e))?, zero(&s.at[1]).map_err(|e| which("place", e))?];
        let turn = if s.turn.trim().is_empty() { 0. } else { number(&s.turn).map_err(|e| which("turn", e))? };
        let r = ring(&s.kind, at, turn, &|w, t| size(t).map_err(|e| format!("{w}: {e}")), &|w, t| number(t).map_err(|e| format!("{w}: {e}"))).map_err(|e| if shapes.len() > 1 { format!("Shape {}: {e}", i + 1) } else { let mut c = e.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() })?;
        Ok((r, s.hole))
    }).collect::<Out<_>>().map(|all| (all, vec![]))
}

/// The name of the piece of a drawing that a point lies on. In a sketch each has a name of its own.
fn piece_at(all: &[(Ring, bool)], own: bool, p: [f64; 2]) -> Option<(String, Piece)> {
    if own {
        return all.iter().flat_map(|r| &r.0).min_by(|a, b| a.0.off(p).total_cmp(&b.0.off(p))).map(|(piece, n)| (n.clone(), *piece));
    }
    let many = all.len() > 1;
    all.iter().enumerate().flat_map(|(i, (r, _))| r.iter().map(move |(piece, n)| (i, piece, n))).min_by(|a, b| a.1.away(p).total_cmp(&b.1.away(p))).map(|(i, piece, n)| (if many { format!("{n} of {}", i + 1) } else { n.clone() }, *piece))
}

/// Several solids as one, and those of holes taken out of it. Also each solid by itself, less the holes in it.
fn together(bodies: Vec<(Body, bool, String)>) -> Out<(Body, Vec<(String, Body)>)> {
    let (holes, solids): (Vec<_>, Vec<_>) = bodies.into_iter().partition(|b| b.1);
    let (mut all, mut parts): (Option<Body>, Vec<(String, Body)>) = (None, vec![]);
    for (b, _, name) in solids {
        let mut one = Some(b.copy().map_err(say)?);
        for (h, ..) in &holes {
            one = match one { Some(o) => nothing(boolean(o, h.copy().map_err(say)?, BooleanOp::Subtract), &b)?, None => None };
        }
        parts.extend(one.map(|o| (name, o)));
        all = Some(match all { None => b, Some(a) => boolean(a, b, BooleanOp::Union).map_err(say)?.ok_or("The result is empty.")? });
    }
    let mut all = all.ok_or("Every shape is a hole. At least one must be solid.")?;
    for (b, ..) in holes {
        all = boolean(all, b, BooleanOp::Subtract).map_err(say)?.ok_or("The holes remove the whole profile.")?;
    }
    Ok((all, parts))
}

/// A hole that does not touch a solid leaves it as it was.
fn nothing(made: solidcore_ops::Result<Option<Body>>, was: &Body) -> Out<Option<Body>> {
    match made {
        Err(solidcore_ops::Error::NoEffect { .. }) => Ok(Some(was.copy().map_err(say)?)),
        Err(solidcore_ops::Error::Empty) => Ok(None),
        other => other.map_err(say),
    }
}

fn volume(b: &Body) -> Out<f64> {
    b.volume(1e-9).map_err(say)
}

/// How much of a tool is in the part, in mm³.
fn shared(part: &Body, tool: &Body) -> Out<f64> {
    let ((a, b, _), (c, d, _)) = (around(part)?, around(tool)?);
    if (0..3).any(|k| b[k] <= c[k] || d[k] <= a[k]) {
        return Ok(0.);
    }
    match boolean(part.copy().map_err(say)?, tool.copy().map_err(say)?, BooleanOp::Intersect) {
        Ok(Some(x)) => volume(&x),
        Ok(None) | Err(solidcore_ops::Error::Empty) => Ok(0.),
        // All of one is in the other.
        Err(solidcore_ops::Error::NoEffect { .. }) => Ok(volume(part)?.min(volume(tool)?)),
        Err(e) => Err(say(e)),
    }
}

/// Which of some outlines did nothing: all that a cut takes was air, or all that is added was there already. And how much
/// of all of them is in the part.
fn idle(part: &Body, parts: &[(String, Body)], cut: bool) -> Out<(Vec<String>, f64)> {
    let (mut out, mut sum) = (vec![], 0.);
    for (name, b) in parts {
        let (has, all) = (shared(part, b)?, volume(b)?);
        if if cut { has } else { all - has } <= all * 1e-9 {
            out.push(name.clone());
        }
        sum += has;
    }
    Ok((out, sum))
}

/// The counterbores and countersinks that take nothing, of the holes that take something.
fn lost_heads(part: &Body, parts: &[(String, Body)], heads: &[(String, Body)]) -> Out<Vec<String>> {
    if heads.is_empty() {
        return Ok(vec![]);
    }
    let (air, none) = (idle(part, heads, true)?.0, idle(part, parts, true)?.0);
    Ok(heads.iter().zip(parts).filter(|(h, p)| air.contains(&h.0) && !none.contains(&p.0)).map(|(h, _)| h.0.clone()).collect())
}

/// `apart`: the parts of the tool do not overlap, as the outlines of a sketch never do.
fn join(s: &mut State, name: &str, tool: Body, parts: Vec<(String, Body)>, cut: bool, apart: bool) -> Out<()> {
    let op = if cut { BooleanOp::Subtract } else { BooleanOp::Union };
    let Some(b) = s.body.take() else {
        if cut {
            return Err("There is no solid to cut yet.".into());
        }
        s.body = Some(tool.copy().map_err(say)?);
        s.tools.push(Tool { step: name.into(), body: tool, op, parts, heads: vec![] });
        return Ok(());
    };
    let (none, has) = idle(&b, &parts, cut)?;
    let what = if cut { "removes no material" } else { "adds no material" };
    let inside = if cut { "" } else { " It is inside the part." };
    if none.len() == parts.len() {
        s.notes.push(format!("{} {what}.{inside}", if cut { "This cut" } else { "This step" }));
    } else if !none.is_empty() {
        s.notes.push(format!("{} {}.{inside}", none.join(", "), if none.len() > 1 { what.replacen("s ", " ", 1) } else { what.into() }));
    }
    let keep = tool.copy().map_err(say)?;
    s.body = Some(if none.len() == parts.len() { b } else { weighed(b, tool, op, (apart || parts.len() == 1).then_some(has))? });
    s.tools.push(Tool { step: name.into(), body: keep, op, parts, heads: vec![] });
    Ok(())
}

/// Adds or takes away, and weighs what comes out: by as much as the two share, and by nothing else. So a fault of the
/// geometry engine is an error of this step and not a wrong part.
fn weighed(b: Body, tool: Body, op: BooleanOp, has: Option<f64>) -> Out<Body> {
    let (before, all) = (volume(&b)?, volume(&tool)?);
    let has = match has { Some(h) => h, None => shared(&b, &tool)? };
    let want = if op == BooleanOp::Subtract { before - has } else { before + all - has };
    let out = boolean(b, tool, op).map_err(say)?.ok_or("This removes the whole part.")?;
    whole_seams(&out)?;
    let v = volume(&out)?;
    if (v - want).abs() > 1e-6 * before.max(all) {
        return Err(format!("The geometry engine failed at this step: the part would have {} mm³ instead of {} mm³.", quarter_units::number(v), quarter_units::number(want)));
    }
    Ok(out)
}

/// Where two halves of a round wall become one, as at a hole on the plane of a mirror, the engine closes the wall with a seam
/// that it holds only as a curve on the surface, and then it cannot write the solid down ("an edge curve with no B-spline
/// form"). Each such wall gets its own surface once more by the engine's `turn_seam`, which puts the same seam in as an exact
/// curve. No other edge changes, and if it fails the engine puts the solid back as it was.
fn whole_seams(b: &Body) -> Out<()> {
    let mut walls = vec![];
    {
        let k = b.lock();
        for &e in k.edge_list() {
            let on_surface = k.edge(e).is_ok_and(|x| x.curve.as_ref().is_some_and(|c| matches!(c.kind(), CurveKind::CrvOnSurf(_))));
            if !on_surface {
                continue;
            }
            let sides = edge::faces(&k, e, None).map_err(|e| e.to_string())?;
            if let [f] = sides[..] && !walls.contains(&f) {
                walls.push(f);
            }
        }
    }
    if walls.is_empty() {
        return Ok(());
    }
    session::with_body("whole_seams", b, |k, b| {
        for &f in &walls {
            let own = b.face(f)?.surface.clone();
            if let Some(own) = own {
                turn_seam(k, b, f, own)?;
            }
        }
        Ok(())
    }).map_err(say)
}

/// What a solid has to have, from the lines of its sketch alone.
fn as_drawn(tool: &Body, want: f64) -> Out<()> {
    let v = volume(tool)?;
    if (v - want).abs() > 1e-6 * want { Err(format!("The geometry engine failed at this step: it made {} mm³ of a sketch that gives {} mm³.", quarter_units::number(v), quarter_units::number(want))) } else { Ok(()) }
}

fn plane(s: &State, p: &Place, size: &Sized) -> Out<Frame> {
    let on = if p.on.trim().is_empty() { "ground" } else { p.on.trim() };
    let f = s.planes.get(on).ok_or_else(|| format!("There is no flat face named {on}."))?;
    Ok(if p.lift.trim().is_empty() { *f } else { f.lifted(size(&p.lift)?) })
}

/// The edges that the names mean: "A & B" is the one between two faces, and "A" all around a face.
/// The edges of these names, and whether a name meant more of them before.
fn edges(b: &Body, names: &[String], before: &HashMap<String, String>) -> Out<(Order, Vec<usize>, bool)> {
    if names.is_empty() {
        return Err("No edge selected.".into());
    }
    let (r, order) = b.to_record().map_err(say)?;
    let tags = b.carried::<Tag>(&order).map_err(say)?;
    let of = |f: usize| tags.faces[f].as_ref().map_or_else(|| format!("face {}", f + 1), |t| t.0.to_string());
    let (mut out, mut fewer) = (vec![], false);
    for n in names {
        let mut want: Vec<&str> = n.split(" & ").map(str::trim).collect();
        want.sort_unstable();
        let find = |old: bool| (0..r.edges.len()).filter(|&e| {
            let mut f: Vec<usize> = r.edges[e].uses.iter().map(|u| u.face as usize).collect();
            f.sort_unstable();
            f.dedup();
            let mut has: Vec<String> = f.iter().map(|&f| of(f)).map(|n| if old { before.get(&n).cloned().unwrap_or(n) } else { n }).collect();
            has.sort_unstable();
            f.len() > 1 && if want.len() == 1 { has.iter().any(|h| h == want[0]) } else { has.iter().map(String::as_str).eq(want.iter().copied()) }
        }).collect::<Vec<usize>>();
        let mut found = find(false);
        let old = if found.is_empty() || want.len() == 1 && before.values().any(|b| b == want[0]) { find(true) } else { vec![] };
        if found.is_empty() {
            found = old;
        } else {
            fewer |= old.iter().any(|e| !found.contains(e));
        }
        if found.is_empty() {
            return Err(format!("Edge not found: \"{n}\". An earlier step changed it."));
        }
        out.extend(found);
    }
    out.sort_unstable();
    out.dedup();
    Ok((order, out, fewer))
}

fn step(mut s: State, x: &Step, size: &Sized, number: &Sized) -> Out<State> {
    let name = &x.name;
    let more = |what: &str, t: &str| { let v = size(t).map_err(|e| format!("{what}: {e}"))?; if v > 0. { Ok(v) } else { Err(format!("{what} must be greater than 0.")) } };
    match &x.make {
        Make::Pull { place, shapes, by, through, both, draft, cut } => {
            let f = plane(&s, place, size)?;
            let (all, notes) = rings(shapes, size, number)?;
            s.notes = notes;
            s.notes.extend(x.make.sketch().map(|s| crate::doc::outline::warnings(s, &all, *cut)).unwrap_or_default());
            s.notes.extend(s.moved.get(place.on.trim()).filter(|_| !s.current).map(|w| different(w)));
            let face = !FIRST.iter().any(|p| p.0 == place.on || place.on.is_empty());
            // A cut goes into the face it is drawn on.
            let way = if *cut && face { f.out.map(|x| -x) } else { f.out };
            let (from, long) = if *through {
                let b = s.body.as_ref().ok_or("There is no solid to cut through yet.")?;
                let (a, z) = reach(b, f.at, way)?;
                // It begins on its plane, so nothing in front of that is cut, and ends a little behind the part.
                let (a, z) = if face && !*both { (0., z + 1.) } else { (a - 1., z + 1.) };
                if z <= a || face && !*both && z <= 1. + 1e-9 { return Err("The cut does not reach the part on that side.".into()) }
                (a, z - a)
            } else {
                let d = more(if *cut { "Depth" } else { "Height" }, by)?;
                if *both { (-d / 2., d) } else { (0., d) }
            };
            let draft = if draft.trim().is_empty() { 0. } else { number(draft).map_err(|e| format!("Draft: {e}"))?.to_radians() };
            let (from, long) = if draft != 0. { let (a, z) = (from.min(0.), (from + long).max(0.)); (a, z - a) } else { (from, long) };
            let base = f.lifted(if draft == 0. { from * dot(way, f.out) } else { 0. });
            if *through && face && !*both {
                let mut nick = false;
                for (r, _) in all.iter().filter(|r| !r.1) {
                    nick |= nicked(&s, &r.iter().map(|(p, _)| curve(p, &f)).collect::<Vec<_>>(), way)?;
                }
                if nick {
                    s.notes.push(different(NICK));
                }
            }
            if draft != 0. && (from < 0. || *through) && !s.current {
                s.notes.push(different("it is now as wide as drawn on its own plane"));
            }
            let many = all.len() > 1;
            let mut bodies = vec![];
            for (i, (r, hole)) in all.iter().enumerate() {
                let c: Vec<Curve> = r.iter().map(|(p, _)| curve(p, &base)).collect();
                let pulled = |way: [f64; 3], long: f64, draft: f64| extrude(&c, way, long, draft, DraftCorner::default(), true).map_err(say);
                // With a draft it is as wide as drawn on its own plane, and goes on leaning the same way behind it.
                let body = if draft == 0. { pulled(way, long, 0.)? } else {
                    let ahead = if from + long > 0. { Some(pulled(way, from + long, draft)?) } else { None };
                    let back = if from < 0. { Some(pulled(way.map(|x| -x), -from, -draft)?) } else { None };
                    match (ahead, back) { (Some(a), Some(b)) => boolean(a, b, BooleanOp::Union).map_err(say)?.ok_or("The result is empty.")?, (a, b) => a.or(b).ok_or("The result is empty.")? }
                };
                bodies.push((body, *hole, if x.make.sketch().is_some() { r[0].1.clone() } else if many { format!("shape {}", i + 1) } else { "it".into() }));
            }
            let (tool, parts) = together(bodies)?;
            if draft == 0. && x.make.sketch().is_some() {
                as_drawn(&tool, long * crate::doc::outline::area(&all))?;
            }
            let half = std::cell::RefCell::new(HashMap::new());
            name_faces(&tool, |r, q, i| {
                let at = middles(r, q, i);
                if let Some((_, n)) = flat(r, i) && dot(n, way).abs() > 0.999_999 {
                    return format!("{name}.{}", if dot(n, way) > 0. { "top" } else { "bottom" });
                }
                // A side is named by the piece that it stands on: the lowest of its edges lies there.
                // With a draft it is the one on the plane itself, since only there it is as wide as drawn.
                let deep = |p: &[f64; 3]| if draft == 0. { p[2] * dot(way, f.out) } else { p[2].abs() };
                let low = at.iter().map(|p| f.of(*p)).min_by(|a, b| deep(a).total_cmp(&deep(b))).unwrap_or_default();
                let (n, piece) = piece_at(&all, x.make.sketch().is_some(), [low[0], low[1]]).unwrap_or_default_piece();
                if let Some((on, out)) = flat(r, i) && let Piece::Line(a, b) = piece {
                    let m = add3(f.put([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]), way, from + long / 2.);
                    // Straight over the middle of the line, and from there across to the face itself, which leans with a draft.
                    let h = add3(out, way, -dot(out, way));
                    let l = dot(h, h).sqrt();
                    let h = h.map(|v| v / l);
                    let off = dot([0, 1, 2].map(|k| on[k] - m[k]), out) / dot(h, out);
                    half.borrow_mut().insert(format!("{name}.{n}"), (if draft == 0. { m } else { add3(m, h, off) }, out));
                }
                format!("{name}.{n}")
            })?;
            // A face looks out of the material: the end of a cut back to where it came from. Its y is that of the sketch, and
            // its x is turned round when it looks the other way.
            let end = |d: f64, out: [f64; 3]| Frame { at: add3(f.at, way, d), x: if dot(out, f.out) > 0. { f.x } else { f.x.map(|x| -x) }, out };
            if *cut {
                s.moved.insert(format!("{name}.top"), "the floor of a cut now faces out of the part");
            }
            s.planes.insert(format!("{name}.top"), end(from + long, if *cut { way.map(|x| -x) } else { way }));
            s.planes.insert(format!("{name}.bottom"), end(from, way.map(|x| -x)));
            for (n, (at, out)) in half.into_inner() {
                // Up on a side is the way it was pulled, so its x lies along the side.
                let out = if *cut { out.map(|x| -x) } else { out };
                if draft != 0. {
                    s.moved.insert(n.clone(), "the plane of a drafted side now lies on that side");
                }
                let x = cross(way, out);
                let l = dot(x, x).sqrt();
                s.planes.insert(n, Frame { at, x: x.map(|v| v / l), out });
            }
            let away = *cut && !*through && s.body.as_ref().is_some_and(|b| reach(b, f.at, way).is_ok_and(|r| r.1 <= 1e-9));
            join(&mut s, name, tool, parts, *cut, x.make.sketch().is_some())?;
            if away && let Some(n) = s.notes.last_mut() {
                *n += " The part is on the other side of the sketch plane.";
            }
            // Where a cut begins is open as a rule, and then its bottom is only a place. A cut to both sides that ends in the
            // part has a floor there too, and that looks the other way.
            let low = format!("{name}.bottom");
            if *cut && let Some(out) = s.body.as_ref().map(|b| looks(b, &low)).transpose()?.flatten() {
                if dot(out, way) > 0. {
                    s.moved.insert(low.clone(), "the second floor of a cut to both sides now faces out of the part");
                }
                s.planes.insert(low, end(from, out));
            }
        }
        Make::Turn { place, shapes, around, angle, cut } => {
            let f = plane(&s, place, size)?;
            let (all, notes) = rings(shapes, size, number)?;
            s.notes = notes;
            s.notes.extend(x.make.sketch().map(|s| crate::doc::outline::warnings(s, &all, *cut)).unwrap_or_default());
            s.notes.extend(s.moved.get(place.on.trim()).filter(|_| !s.current).map(|w| different(w)));
            let turn = if angle.trim().is_empty() { 360. } else { number(angle).map_err(|e| format!("Angle: {e}"))? };
            if !(0.01..=360.).contains(&turn) {
                return Err("The angle must be between 0 and 360 degrees.".into());
            }
            let along_x = around.trim() != "y";
            let own = x.make.sketch().is_some();
            let axis = if along_x { f.x } else { f.y() };
            let many = all.len() > 1;
            let mut bodies = vec![];
            for (i, (r, hole)) in all.iter().enumerate() {
                let side = crate::draw::points(r).iter().map(|p| if along_x { p[1] } else { p[0] }).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
                if side.0 < -1e-9 && side.1 > 1e-9 {
                    return Err("The profile crosses the axis.".into());
                }
                let c: Vec<Curve> = r.iter().map(|(p, _)| curve(p, &f)).collect();
                bodies.push((revolve(&c, f.at, axis, turn.to_radians(), true).map_err(say)?, *hole, if own { r[0].1.clone() } else if many { format!("shape {}", i + 1) } else { "it".into() }));
            }
            let (tool, parts) = together(bodies)?;
            if own {
                as_drawn(&tool, turn.to_radians() * crate::doc::outline::moment(&all, along_x).abs())?;
            }
            let (flats, renamed) = (std::cell::RefCell::new(vec![]), std::cell::RefCell::new(HashMap::new()));
            name_faces(&tool, |r, q, i| {
                // A face across the axis comes from a line across it, also when it shares its only edge with a wall.
                let across = flat(r, i).is_some_and(|(_, n)| dot(n, axis).abs() > 0.999_999);
                // Turned back onto the drawing, the middle of an edge tells which piece it came from.
                let (mut votes, mut upright): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
                for p in middles(r, q, i) {
                    let l = f.of(p);
                    let (a, b) = if along_x { (l[0], l[1].hypot(l[2])) } else { (l[1], l[0].hypot(l[2])) };
                    let sign = if crate::draw::points(&all[0].0).iter().map(|p| if along_x { p[1] } else { p[0] }).sum::<f64>() < 0. { -1. } else { 1. };
                    // Corners belong to two pieces, so a middle counts for all that it touches.
                    for (n, piece) in all.iter().enumerate().flat_map(|(k, (r, _))| r.iter().map(move |(p, n)| (if k > 0 && !own { format!("{n} of {}", k + 1) } else { n.clone() }, p))) {
                        let away = |p| if own { piece.off(p) } else { piece.away(p) };
                        if away(if along_x { [a, b * sign] } else { [b * sign, a] }) < 1e-5 {
                            if matches!(piece, Piece::Line(a, b) if (a[!along_x as usize] - b[!along_x as usize]).abs() < 1e-9) {
                                *upright.entry(n.clone()).or_default() += 1;
                            }
                            *votes.entry(n).or_default() += 1;
                        }
                    }
                }
                let end = flat(r, i).is_some_and(|(_, n)| dot(n, axis).abs() < 1e-6) && turn < 359.99;
                let vote = |votes: &HashMap<String, usize>| votes.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|v| v.0.clone()).unwrap_or_else(|| "side".into());
                let was = vote(&votes);
                let best = if across && !upright.is_empty() { vote(&upright) } else { was.clone() };
                if best != was {
                    renamed.borrow_mut().insert(format!("{name}.{best}"), format!("{name}.{was}"));
                }
                let n = format!("{name}.{}", if end { if dot(flat(r, i).map_or([0.; 3], |x| x.1), cross(axis, [0, 1, 2].map(|k| f.y()[k]))) > 0.5 { "end".into() } else { "start".into() } } else { best });
                flats.borrow_mut().extend(flat(r, i).map(|(on, out)| (n.clone(), on, out)));
                n
            })?;
            // Its flat faces can be drawn on as well. Across the axis 0, 0 is on it, and x is that of the plane it was drawn
            // on, or its y when it turns around x. Along the axis it is where the axis begins, with y along it.
            s.before.extend(renamed.into_inner());
            for (n, on, out) in flats.into_inner() {
                let out = if *cut { out.map(|x| -x) } else { out };
                let along = dot(out, axis);
                let place = if along.abs() > 0.999_999 {
                    let x = if along_x { f.y() } else { f.x };
                    Some(Frame { at: add3(f.at, axis, dot([0, 1, 2].map(|k| on[k] - f.at[k]), axis)), x: if along > 0. { x } else { x.map(|v| -v) }, out })
                } else if along.abs() < 1e-6 { Some(Frame { at: f.at, x: cross(axis, out), out }) } else { None };
                s.planes.extend(place.map(|p| (n, p)));
            }
            join(&mut s, name, tool, parts, *cut, own)?;
        }
        Make::Hole { on, at, size: wide, fit, depth, head } => {
            let f = plane(&s, &Place { on: on.clone(), lift: String::new() }, size)?;
            if at.is_empty() {
                return Err("No hole position yet.".into());
            }
            let screw = SCREWS.iter().find(|x| x.0.eq_ignore_ascii_case(wide.trim()));
            let d = match screw {
                Some(x) => match fit.trim() { "" | "normal" => x.2, "close" => x.1, "thread" => x.3, other => return Err(format!("\"{other}\" is not a fit. It is close, normal or thread.")) },
                None => more("Width", wide)?,
            };
            let b = s.body.as_ref().ok_or("There is no solid to drill yet.")?;
            let into = f.out.map(|x| -x);
            let deep = if matches!(depth.trim(), "" | "through") { reach(b, f.at, into)?.1 + 1. } else { more("Depth", depth)? };
            let cap = match head.trim() {
                "" => None,
                h @ ("cap" | "flat") => Some((h == "cap", *screw.ok_or("A counterbore or countersink needs a screw size, such as M3.")?)),
                other => return Err(format!("\"{other}\" is not a head. It is cap or flat.")),
            };
            s.notes.extend(s.moved.get(on.trim()).filter(|_| !s.current).map(|w| different(w)));
            let mut nick = false;
            let (mut tools, mut parts, mut heads): (Option<Body>, Vec<(String, Body)>, Vec<(String, Body)>) = (None, vec![], vec![]);
            for (i, p) in at.iter().enumerate() {
                let p = f.put([size(&p[0]).map_err(|e| format!("Hole {}: {e}", i + 1))?, size(&p[1]).map_err(|e| format!("Hole {}: {e}", i + 1))?]);
                let widest = cap.map_or(d / 2., |(flat, x)| if flat { x.4 / 2. + 0.3 } else { x.6 / 2. }).max(d / 2.);
                let rim = Curve::Arc { center: p, axis: f.out, reference: f.x, radius: widest, start: 0., end: TAU };
                if nicked(&s, &[rim], into)? {
                    nick = true;
                }
                let n = |what: &str| format!("{name}.{what}{}", if at.len() > 1 { format!(" {}", i + 1) } else { String::new() });
                // It begins on the face, so a wall that stands on it is not cut.
                let mut one = rod(p, into, 0., deep, d / 2., d / 2., &n("wall"), &n("end"))?;
                s.planes.insert(n("end"), Frame { at: add3(p, into, deep), ..f });
                if let Some((flat_bottom, x)) = cap {
                    let h = if flat_bottom { s.planes.insert(n("seat"), Frame { at: add3(p, into, x.5), ..f }); rod(p, into, 0., x.5, x.4 / 2. + 0.3, x.4 / 2. + 0.3, &n("head"), &n("seat"))? } else { let r = x.6 / 2.; rod(p, into, 0., r, r, 0., &n("head"), &n("seat"))? };
                    // The bore hides what its head does, so that is looked at without it.
                    if let Some(ring) = boolean(h.copy().map_err(say)?, one.copy().map_err(say)?, BooleanOp::Subtract).map_err(say)? {
                        heads.push((format!("counter{}{}", if flat_bottom { "bore" } else { "sink" }, if at.len() > 1 { format!(" of hole {}", i + 1) } else { String::new() }), ring));
                    }
                    one = boolean(one, h, BooleanOp::Union).map_err(say)?.ok_or("The result is empty.")?;
                }
                parts.push((if at.len() > 1 { format!("hole {}", i + 1) } else { "it".into() }, one.copy().map_err(say)?));
                tools = Some(match tools { None => one, Some(a) => boolean(a, one, BooleanOp::Union).map_err(say)?.ok_or("The result is empty.")? });
            }
            if nick {
                s.notes.push(different(NICK));
            }
            for n in s.body.as_ref().map(|b| lost_heads(b, &parts, &heads)).transpose()?.unwrap_or_default() {
                s.notes.push(format!("The {n} removes no material. Place the step on the floor of the pocket."));
            }
            join(&mut s, name, tools.ok_or("No hole position yet.")?, parts, true, false)?;
            if let Some(t) = s.tools.last_mut() {
                t.heads = heads;
            }
        }
        Make::Round { edges: e, by } | Make::Bevel { edges: e, by } => {
            let b = s.body.as_ref().ok_or("There is no solid yet.")?;
            let round = matches!(x.make, Make::Round { .. });
            let r = more(if round { "Radius" } else { "Width" }, by)?;
            let (order, mut e, fewer) = edges(b, e, &s.before)?;
            if fewer && !s.current {
                s.notes.push(different("the ends of a revolve now have names of their own, so the name of the wall beside them means fewer edges"));
            }
            // A round goes on along edges that run smoothly into each other.
            if let Ok(c) = tangent_chain(b, Some(&order), &e, &[], 2f64.to_radians()) {
                e = c.members;
            }
            let made = blend_ordered(b, &order, if round { Blend::Round } else { Blend::Chamfer }, &e, &[r], &[], Corners::Filled, BlendOptions::default()).map_err(say)?;
            let own = b.own_order();
            let tags = made.made.iter().enumerate().map(|(i, &f)| (Carrier::Face(f), Tag(format!("{name}.{}", i + 1).into()))).collect();
            b.attach(&own, tags).map_err(say)?;
        }
        Make::Hollow { open, wall } => {
            let b = s.body.as_ref().ok_or("There is no solid yet.")?;
            let t = more("Wall", wall)?;
            let (_, order) = b.to_record().map_err(say)?;
            let tags = b.carried::<Tag>(&order).map_err(say)?;
            let mut faces = vec![];
            for n in open {
                let found: Vec<usize> = (0..tags.faces.len()).filter(|&i| tags.faces[i].as_ref().is_some_and(|t| *t.0 == **n)).collect();
                if found.is_empty() {
                    return Err(format!("Face not found: {n}. An earlier step changed it."));
                }
                faces.extend(found);
            }
            offset::shell(b, &order, &faces, -t).map_err(say)?;
            // The inner walls are new, and some carry the name of the outer one.
            let (r, order) = b.to_record().map_err(say)?;
            let now = b.carried::<Tag>(&order).map_err(say)?;
            let mut count: HashMap<String, usize> = HashMap::new();
            let mut fresh = vec![];
            for i in 0..r.faces.len() {
                let old = now.faces[i].as_ref().map(|t| t.0.to_string());
                let n = old.clone().unwrap_or_else(|| "inside".into());
                let k = count.entry(n.clone()).or_default();
                *k += 1;
                if old.is_none() || *k > 1 {
                    fresh.push((Carrier::Face(i), Tag(format!("{name}.{}{}", if old.is_none() { "inside" } else { "wall" }, i + 1).into())));
                }
            }
            b.attach(&order, fresh).map_err(say)?;
        }
        Make::Repeat { steps, along, around, count, angle } => {
            let n = number(count).map_err(|e| format!("How many: {e}"))?.round();
            if !(2. ..=500.).contains(&n) {
                return Err("The number must be 2 to 500, including the first one.".into());
            }
            let n = n as usize;
            let mut by = [0.; 3];
            for k in 0..3 {
                if !along[k].trim().is_empty() {
                    by[k] = size(&along[k]).map_err(|e| format!("Along {}: {e}", ["x", "y", "z"][k]))?;
                }
            }
            let axis = match around.trim() { "" => None, "x" => Some([1., 0., 0.]), "y" => Some([0., 1., 0.]), "z" => Some([0., 0., 1.]), o => return Err(format!("\"{o}\" is not a line to go around. It is x, y or z.")) };
            if axis.is_none() && by == [0.; 3] {
                return Err("Enter a spacing, or select an axis.".into());
            }
            let all = if angle.trim().is_empty() { 360. } else { number(angle).map_err(|e| format!("Angle: {e}"))? };
            // A whole turn ends where it began, so the last one is left out.
            let each = if (all.abs() - 360.).abs() < 1e-9 { all / n as f64 } else { all / (n - 1) as f64 };
            for want in steps {
                let tool = s.tools.iter().find(|t| t.step == *want).ok_or_else(|| format!("{want} cannot be patterned. Extrudes, cuts, revolves and holes can."))?;
                let (op, cut) = (tool.op, tool.op == BooleanOp::Subtract);
                let part = s.body.as_ref().ok_or("There is no solid yet.")?;
                let mut copies: Option<Body> = None;
                // Copies that did nothing at all, and what of the others did nothing.
                let (mut idles, mut some, mut lost) = (vec![], vec![], vec![]);
                for k in 1..n {
                    let c = tool.body.copy().map_err(say)?;
                    let mut m = affine::translation(by.map(|x| x * k as f64)).map_err(say)?;
                    if let Some(a) = axis {
                        m = affine::then(&affine::rotation([0.; 3], a, (each * k as f64).to_radians()).map_err(say)?, &m).map_err(say)?;
                    }
                    c.transform(&m).map_err(say)?;
                    let mine: Vec<(String, Body)> = tool.parts.iter().map(|(n, b)| { let b = b.copy().map_err(say)?; b.transform(&m).map_err(say)?; Ok((n.clone(), b)) }).collect::<Out<_>>()?;
                    let tops: Vec<(String, Body)> = tool.heads.iter().map(|(n, b)| { let b = b.copy().map_err(say)?; b.transform(&m).map_err(say)?; Ok((n.clone(), b)) }).collect::<Out<_>>()?;
                    lost.extend(lost_heads(part, &mine, &tops)?.into_iter().map(|n| format!("In {want}, the {n} of copy {} removes no material.", k + 1)));
                    let (none, _) = idle(part, &mine, cut)?;
                    if none.len() == mine.len() {
                        idles.push((k + 1).to_string());
                    } else if !none.is_empty() {
                        some.push(format!("{} of copy {}", none.join(", "), k + 1));
                    }
                    let (_, order) = c.to_record().map_err(say)?;
                    let tags = c.carried::<Tag>(&order).map_err(say)?;
                    c.attach(&order, tags.faces.iter().enumerate().filter_map(|(i, t)| Some((Carrier::Face(i), Tag(format!("{} #{}", t.as_ref()?.0, k + 1).into())))).collect()).map_err(say)?;
                    copies = Some(match copies { None => c, Some(a) => boolean(a, c, BooleanOp::Union).map_err(say)?.ok_or("The result is empty.")? });
                }
                s.notes.append(&mut lost);
                let what = if cut { "no material" } else { "no material, inside the part" };
                let verb = |many: bool| format!("{}{}", if cut { "remove" } else { "add" }, if many { "" } else { "s" });
                if !idles.is_empty() {
                    s.notes.push(format!("{} {} of {want} {} {what}.", if idles.len() > 1 { "Copies" } else { "Copy" }, idles.join(", "), verb(idles.len() > 1)));
                }
                if !some.is_empty() {
                    s.notes.push(format!("In {want}, {} {} {what}.", some.join(", "), verb(true)));
                }
                if let Some(c) = copies.filter(|_| idles.len() + 1 < n) {
                    let b = s.body.take().ok_or("There is no solid yet.")?;
                    s.body = Some(weighed(b, c, op, None)?);
                }
            }
        }
        Make::Sweep { place, shapes, path, bend, cut } => {
            let f = plane(&s, place, size)?;
            let (all, notes) = rings(shapes, size, number)?;
            s.notes = notes;
            let zero = |t: &str| if t.trim().is_empty() { Ok(0.) } else { size(t) };
            let mut points = vec![[0.; 3]];
            for (i, p) in path.iter().enumerate() {
                let at = |k: usize| zero(&p[k]).map_err(|e| format!("Path point {}: {e}", i + 1));
                points.push([at(0)?, at(1)?, at(2)?]);
            }
            let bend = zero(bend).map_err(|e| format!("Bend radius: {e}"))?;
            let legs = legs(&points, bend)?;
            let y = f.y();
            // A direction of the drawing, and a place, in space.
            let way = |v: [f64; 3]| [0, 1, 2].map(|k| f.x[k] * v[0] + y[k] * v[1] + f.out[k] * v[2]);
            let put = |v: [f64; 3]| add3(f.at, way(v), 1.);
            let along: Vec<Curve> = legs.iter().map(|l| match *l {
                Leg::Line(a, b) => Curve::Line { start: put(a), end: put(b) },
                Leg::Arc { middle, axis, from, turn } => Curve::Arc { center: put(middle), axis: way(axis), reference: way(from), radius: bend, start: 0., end: turn },
            }).collect();
            let many = all.len() > 1;
            let mut bodies = vec![];
            for (i, (r, hole)) in all.iter().enumerate() {
                let c: Vec<Curve> = r.iter().map(|(p, _)| curve(p, &f)).collect();
                let (body, _, _) = sweep_placed(&c, &along, SweepFrame::Follow, true).map_err(say)?;
                bodies.push((body, *hole, if many { format!("shape {}", i + 1) } else { "it".into() }));
            }
            let (tool, parts) = together(bodies)?;
            // With the middle of its area on the path it has its area times the length of the path, whatever the bends.
            let (area, long) = (crate::doc::outline::area(&all), legs.iter().map(|l| match *l { Leg::Line(a, b) => { let d = add3(b, a, -1.); dot(d, d).sqrt() } Leg::Arc { turn, .. } => bend * turn }).sum::<f64>());
            let off = [true, false].map(|x| crate::doc::outline::moment(&all, x).abs() / area.abs().max(1e-12));
            if off[0] < 1e-6 && off[1] < 1e-6 {
                as_drawn(&tool, area.abs() * long)?;
            }
            // Where the path ends, which way it goes there, and the x of the drawing carried along to it.
            let (mut last, mut x) = ([0., 0., 1.], [1., 0., 0.]);
            for l in &legs {
                match *l {
                    Leg::Line(a, b) => { let d = add3(b, a, -1.); let l = dot(d, d).sqrt(); last = d.map(|v| v / l) }
                    Leg::Arc { axis, turn, .. } => (last, x) = (turned(last, axis, turn), turned(x, axis, turn)),
                }
            }
            let first = if points.len() > 1 && points[1][2] < 0. { -1. } else { 1. };
            let (begin, finish) = (f.out.map(|v| -v * first), way(last));
            let end = put(points[points.len() - 1]);
            let count = std::cell::Cell::new(0);
            name_faces(&tool, |r, _, i| {
                let on = |at: [f64; 3], out: [f64; 3]| flat(r, i).is_some_and(|(p, n)| dot(n, out) > 0.999_999 && dot(add3(p, at, -1.), out).abs() < 1e-6);
                if on(f.at, begin) {
                    return format!("{name}.start");
                }
                if on(end, finish) {
                    return format!("{name}.end");
                }
                count.set(count.get() + 1);
                format!("{name}.side {}", count.get())
            })?;
            let faces = |out: [f64; 3]| if *cut { out.map(|v| -v) } else { out };
            s.planes.insert(format!("{name}.start"), Frame { at: f.at, x: if dot(faces(begin), f.out) > 0. { f.x } else { f.x.map(|v| -v) }, out: faces(begin) });
            s.planes.insert(format!("{name}.end"), Frame { at: end, x: way(x), out: faces(finish) });
            join(&mut s, name, tool, parts, *cut, false)?;
        }
        Make::Loft { place, shapes, by, cut } => {
            let f = plane(&s, place, size)?;
            let (all, notes) = rings(shapes, size, number)?;
            s.notes = notes;
            let [(low, false), (high, false)] = &all[..] else { return Err("A loft goes from one outline to a second one. It needs two shapes, and neither is a hole.".into()) };
            let far = more("Height", by)?;
            // A cut goes into the face that it is drawn on.
            let face = !FIRST.iter().any(|p| p.0 == place.on || place.on.is_empty());
            let far = if *cut && face { -far } else { far };
            let top = f.lifted(far);
            let v3 = |p: [f64; 3]| solidcore_record::Vec3::new(p[0], p[1], p[2]);
            let section = |r: &Ring, f: &Frame| LoftSection { plane: solidcore_record::Plane { origin: v3(f.at), x: v3(f.x), y: v3(f.y()) }, segs: r.iter().map(|(p, _)| segment(p)).collect() };
            let given = [section(low, &f), section(high, &top)];
            let matched = match_loft_sections(&given, 400).map_err(say)?.ok_or("These two outlines have too many corners for a loft.")?;
            let walls = matched.iter().zip(&given).map(|(m, g)| m.segs.iter().map(|s| Curve::from_seg2(s, &g.plane)).collect::<Option<Vec<_>>>()).collect::<Option<Vec<_>>>().ok_or("A piece of an outline could not be placed.")?;
            let tool = loft(&walls, 1, true).map_err(say)?;
            // It cannot be more than the box around both outlines, nor nothing.
            let every: Vec<[f64; 2]> = all.iter().flat_map(|r| crate::draw::points(&r.0)).collect();
            let span = |k: usize| every.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p[k]), m.1.max(p[k])));
            let (across, along) = (span(0), span(1));
            let (v, most) = (volume(&tool)?, (across.1 - across.0) * (along.1 - along.0) * far.abs());
            if !(v > 0. && v <= most * 1.01) {
                return Err(format!("The geometry engine failed at this step: it made {} mm³, and the box around both outlines has {} mm³.", quarter_units::number(v), quarter_units::number(most)));
            }
            let way = if far > 0. { f.out } else { f.out.map(|v| -v) };
            let count = std::cell::Cell::new(0);
            name_faces(&tool, |r, _, i| {
                if let Some((_, n)) = flat(r, i) && dot(n, way).abs() > 0.999_999 {
                    return format!("{name}.{}", if dot(n, way) > 0. { "top" } else { "bottom" });
                }
                count.set(count.get() + 1);
                format!("{name}.side {}", count.get())
            })?;
            for (n, at, out) in [("top", top.at, way), ("bottom", f.at, way.map(|v| -v))] {
                let out = if *cut { out.map(|v| -v) } else { out };
                s.planes.insert(format!("{name}.{n}"), Frame { at, x: if dot(out, f.out) > 0. { f.x } else { f.x.map(|v| -v) }, out });
            }
            let whole = tool.copy().map_err(say)?;
            join(&mut s, name, tool, vec![("it".into(), whole)], *cut, false)?;
        }
        Make::Mirror { across } => {
            let n = match across.trim() { "" | "x" => [1., 0., 0.], "y" => [0., 1., 0.], "z" => [0., 0., 1.], o => return Err(format!("\"{o}\" is not a side to mirror to. It is x, y or z.")) };
            let b = s.body.take().ok_or("There is no solid to mirror yet.")?;
            let c = b.copy().map_err(say)?;
            c.transform(&affine::reflection([0.; 3], n).map_err(say)?).map_err(say)?;
            let (_, order) = c.to_record().map_err(say)?;
            let tags = c.carried::<Tag>(&order).map_err(say)?;
            c.attach(&order, tags.faces.iter().enumerate().filter_map(|(i, t)| Some((Carrier::Face(i), Tag(format!("{} mirrored", t.as_ref()?.0).into())))).collect()).map_err(say)?;
            let (all, has) = (volume(&c)?, shared(&b, &c)?);
            if all - has <= all * 1e-9 {
                s.notes.push("This step adds no material. The part is already symmetric.".into());
                s.body = Some(b);
            } else {
                s.body = Some(weighed(b, c, BooleanOp::Union, Some(has))?);
            }
        }
    }
    Ok(s)
}

/// A piece of a path, in the axes of the drawing that goes along it.
enum Leg {
    Line([f64; 3], [f64; 3]),
    /// Its middle, the axis that it turns about, the way from its middle to where it begins, and how far it turns, in radians.
    Arc { middle: [f64; 3], axis: [f64; 3], from: [f64; 3], turn: f64 },
}

/// A direction turned about a unit axis.
fn turned(v: [f64; 3], axis: [f64; 3], by: f64) -> [f64; 3] {
    let (s, c) = by.sin_cos();
    let (side, along) = (cross(axis, v), dot(axis, v) * (1. - c));
    [0, 1, 2].map(|k| v[k] * c + side[k] * s + axis[k] * along)
}

/// The straight pieces between these points, with a round of radius `bend` at each corner.
fn legs(points: &[[f64; 3]], bend: f64) -> Out<Vec<Leg>> {
    if points.len() < 2 {
        return Err("The path has no point yet. Add one.".into());
    }
    let mut ways = vec![];
    for (i, p) in points.windows(2).enumerate() {
        let d = add3(p[1], p[0], -1.);
        let l = dot(d, d).sqrt();
        if l < 1e-6 {
            return Err(format!("Path point {} is at the same place as the one before it.", i + 1));
        }
        ways.push((d.map(|v| v / l), l));
    }
    if ways[0].0[2].abs() < 0.999_999_999 {
        return Err("The path has to leave the sketch plane at a right angle: the first point needs x 0 and y 0.".into());
    }
    let mut out = vec![];
    // Where the piece before ends, and how much of this straight that took.
    let (mut at, mut taken) = (points[0], 0.);
    for i in 0..ways.len() {
        let (u, long) = ways[i];
        let Some((v, _)) = ways.get(i + 1).copied() else {
            if long - taken < -1e-9 {
                return Err(format!("The bend at path point {i} needs more length than there is behind it."));
            }
            if long - taken > 1e-9 {
                out.push(Leg::Line(at, points[i + 1]));
            }
            break;
        };
        let axis = cross(u, v);
        let sine = dot(axis, axis).sqrt();
        let turn = sine.atan2(dot(u, v));
        if turn < 1e-9 {
            // Straight on.
            out.push(Leg::Line(at, points[i + 1]));
            (at, taken) = (points[i + 1], 0.);
            continue;
        }
        if turn > std::f64::consts::PI - 1e-6 {
            return Err(format!("The path turns back on itself at point {}.", i + 1));
        }
        if bend <= 0. {
            return Err(format!("The path turns at point {}. Enter a bend radius greater than 0.", i + 1));
        }
        let back = bend * (turn / 2.).tan();
        if long - taken - back < -1e-9 {
            return Err(format!("A bend radius of {} mm does not fit at path point {}: the straight piece before it is too short.", quarter_units::number(bend), i + 1));
        }
        let begin = add3(points[i + 1], u, -back);
        if long - taken - back > 1e-9 {
            out.push(Leg::Line(at, begin));
        }
        let axis = axis.map(|x| x / sine);
        // From where the round begins, its middle lies square to the way, on the side that it turns to.
        let inward = cross(axis, u);
        let middle = add3(begin, inward, bend);
        out.push(Leg::Arc { middle, axis, from: inward.map(|x| -x), turn });
        (at, taken) = (add3(points[i + 1], v, back), back);
    }
    Ok(out)
}

/// A piece of an outline as the engine takes it for a loft.
fn segment(p: &Piece) -> solidcore_record::Seg2 {
    let v = |p: [f64; 2]| solidcore_record::Vec2 { x: p[0], y: p[1] };
    match *p {
        Piece::Line(a, b) => solidcore_record::Seg2::Line { a: v(a), b: v(b) },
        Piece::Arc(c, r, from, by) => solidcore_record::Seg2::Arc { center: v(c), radius: r, start: from, sweep: by },
    }
}

/// A cut of an old file began 1 mm in front of its plane. Whether that took something away there.
fn nicked(s: &State, ends: &[Curve], into: [f64; 3]) -> Out<bool> {
    let Some(b) = s.body.as_ref().filter(|_| !s.current) else { return Ok(false) };
    let slab = extrude(ends, into.map(|x| -x), 1., 0., DraftCorner::default(), true).map_err(say)?;
    Ok(shared(b, &slab)? > 1e-9)
}

const NICK: &str = "this cut no longer begins 1 mm in front of its plane";

fn different(what: &str) -> String {
    format!("This part was saved by an earlier version, and this step comes out different now: {what}. Check it, and save the part to confirm.")
}

/// Which way the flat face of this name looks on the part, out of the material, if it is there.
fn looks(b: &Body, name: &str) -> Out<Option<[f64; 3]>> {
    let (r, order) = b.to_record().map_err(say)?;
    let tags = b.carried::<Tag>(&order).map_err(say)?;
    Ok((0..r.faces.len()).filter(|f| tags.faces[*f].as_ref().is_some_and(|t| *t.0 == *name)).find_map(|f| flat(&r, f)).map(|x| x.1))
}

trait OrPlain {
    fn unwrap_or_default_piece(self) -> (String, Piece);
}
impl OrPlain for Option<(String, Piece)> {
    fn unwrap_or_default_piece(self) -> (String, Piece) {
        self.unwrap_or_else(|| ("side".into(), Piece::Line([0.; 2], [0.; 2])))
    }
}

/// A rod or a cone from one depth to another, with its wall and its far end named.
#[allow(clippy::too_many_arguments)]
fn rod(at: [f64; 3], way: [f64; 3], from: f64, to: f64, wide: f64, far: f64, wall: &str, end: &str) -> Out<Body> {
    let b = if wide == far { make_cylinder([0.; 3], wide, to - from) } else { solidcore_ops::make_cone([0.; 3], wide, far, to - from) }.map_err(say)?;
    let x = if way[0].abs() < 0.9 { cross(way, [1., 0., 0.]) } else { cross(way, [0., 1., 0.]) };
    let l = dot(x, x).sqrt();
    let x = x.map(|v| v / l);
    let y = cross(way, x);
    let p = add3(at, way, from);
    b.transform(&[[x[0], x[1], x[2], 0.], [y[0], y[1], y[2], 0.], [way[0], way[1], way[2], 0.], [p[0], p[1], p[2], 1.]]).map_err(say)?;
    name_faces(&b, |r, _, i| match flat(r, i) {
        Some((_, n)) if dot(n, way) > 0.5 => end.into(),
        Some(_) => format!("{wall}, start"),
        None => wall.into(),
    })?;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, side: f64) -> Body {
        let p = [[x, 0., 0.], [x + side, 0., 0.], [x + side, side, 0.], [x, side, 0.]];
        let c: Vec<Curve> = (0..4).map(|i| Curve::Line { start: p[i], end: p[(i + 1) % 4] }).collect();
        extrude(&c, [0., 0., 1.], 10., 0., DraftCorner::default(), true).unwrap()
    }

    /// The geometry engine makes no such fault that we know of, so here it is the expected volume that is wrong.
    #[test]
    fn a_fault_of_the_engine_is_an_error_and_no_part() {
        assert_eq!(as_drawn(&square(0., 10.), 1000.), Ok(()));
        assert!(as_drawn(&square(0., 10.), 1000.01).unwrap_err().starts_with("The geometry engine failed at this step"));
        let made = |has| weighed(square(0., 10.), square(5., 10.), BooleanOp::Subtract, has).map(|b| volume(&b).unwrap().round());
        assert_eq!((made(None), made(Some(500.))), (Ok(500.), Ok(500.)));
        assert!(made(Some(0.)).unwrap_err().starts_with("The geometry engine failed at this step"));
    }
}
