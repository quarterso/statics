//! An assembly as solids: reads the parts, finds the faces that its mates name, puts every part in its place, and says
//! what is left free, what is in it and what it weighs.
//!
//! A face of a drawn part has the name of the step that made it, such as "Plate.top", so a mate still finds it after a size
//! was changed. A face of a STEP file has no name that lasts, so it is called by where it is: "flat z 8". When the file
//! changes and there is no such face any more, the mate says so and is left out. It is never put on another face.

use std::collections::HashMap;
use std::sync::Arc;

use quarter_part::Doc;
use quarter_part::assembly::{Assembly, How, Mate};
use quarter_part::mates::{Form, Joint, Move, Pose, solve};
use quarter_solid::measure::Whole;
use quarter_solid::step::Frame;
use quarter_solid::vec::f;
use quarter_solid::{Edge, Form as Seen, Shape, Surface, surface};

use crate::Engine;

type V = [f64; 3];

/// A part as its file has it.
pub struct Loaded {
    pub look: Arc<Shape>,
    /// For each triangle its face, and for each face its name and what a mate can use of it.
    pub face_of: Vec<u32>,
    pub faces: Vec<(String, Option<Form>)>,
    pub name: String,
    pub material: String,
    /// g/cm³, where the file itself says it.
    density: Option<f64>,
    /// mm³, and the middle of it.
    pub volume: Option<f64>,
    pub centre: Option<V>,
    /// The part as STEP.
    step: String,
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// What triangles tell of a direction is good to about a millionth: what is that close to an axis is on it.
fn straight(v: V) -> V {
    let v = v.map(|x| if x.abs() < 3e-6 { 0. } else { x });
    let l = dot(v, v).sqrt();
    v.map(|x| x / l)
}

/// The same for a place: a ten thousandth of a mm, when it is that close.
fn round(v: V) -> V {
    v.map(|x| { let r = (x * 1e4).round() / 1e4; if (r - x).abs() < 2e-5 { r + 0. } else { x } })
}

fn form(s: &Surface) -> Option<Form> {
    match s.form {
        Seen::Flat { at, out } => Some(Form::Flat { at: round(at), out: straight(out) }),
        Seen::Round { at, along, .. } => {
            let along = straight(along);
            // Always the same way round, whichever triangle was looked at first.
            let most = along.iter().copied().fold(0f64, |m, x| if x.abs() > m.abs() + 1e-9 { x } else { m });
            Some(Form::Axis { at: round(at), along: along.map(|x| x * most.signum() + 0.) })
        }
        Seen::Free => None,
    }
}

/// A face by where it is: "flat z 8", "flat -x 40", "hole z 5.5 at -30 0", or with all numbers when it is slanted.
fn called(s: &Surface, form: &Form) -> String {
    let n = |v: f64| quarter_units::number((v * 1e3).round() / 1e3 + 0.);
    let all = |v: V| v.map(n).join(" ");
    let axis = |v: V| (0..3).find(|k| (v[*k].abs() - 1.).abs() < 1e-9).map(|k| (k, v[k] < 0.));
    match (*form, s.form) {
        (Form::Flat { at, out }, _) => {
            let far = dot(at, out);
            match axis(out) {
                // As a person reads it: where it is along the axis, and a minus when it looks back.
                Some((k, back)) => format!("flat {}{} {}", if back { "-" } else { "" }, ["x", "y", "z"][k], n(at[k])),
                None => format!("flat {} at {}", all(out), n(far)),
            }
        }
        (Form::Axis { at, along }, Seen::Round { across, hole, all: whole, .. }) => {
            let kind = match (hole, whole) { (true, true) => "hole", (false, true) => "round", _ => "curve" };
            match axis(along) {
                Some((k, _)) => { let (a, b) = [(1, 2), (0, 2), (0, 1)][k]; format!("{kind} {} {} at {} {}", ["x", "y", "z"][k], n(across), n(at[a]), n(at[b])) }
                None => { let t = dot(at, along); format!("{kind} {} {} at {}", all(along), n(across), all([0, 1, 2].map(|k| at[k] - along[k] * t))) }
            }
        }
        _ => String::new(),
    }
}

/// More triangles than this in one part take too long to be sorted into faces.
const MOST: usize = 2_000_000;

impl Loaded {
    /// Reads a `.part` or a STEP file. A part of which a step did not work is not read: it would stand there without it.
    pub fn read(file: &str, bytes: &[u8]) -> Result<Loaded, String> {
        let low = file.to_ascii_lowercase();
        let stem = std::path::Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if low.ends_with(".part") {
            let text = std::str::from_utf8(bytes).map_err(|_| "it is not saved as UTF-8 text".to_string())?;
            let doc = Doc::read(text)?;
            return Loaded::drawn(doc, stem);
        }
        if ![".step", ".stp", ".p21"].iter().any(|e| low.ends_with(e)) {
            return Err("only parts drawn in Statics (.part) and STEP files can stand in an assembly".into());
        }
        let text = String::from_utf8_lossy(bytes).into_owned();
        let (model, uses) = quarter_solid::read_step(bytes);
        let model = model?;
        if model.faces.len() > MOST {
            return Err(format!("it has {} triangles, more than an assembly takes for one part", model.faces.len()));
        }
        if model.missing > 0 {
            return Err(format!("{} of its faces could not be read", model.missing));
        }
        let look = Shape::new(model);
        let (mut face_of, mut faces) = (vec![u32::MAX; look.model.faces.len()], Vec::<(String, Option<Form>)>::new());
        for t in 0..face_of.len() {
            if face_of[t] != u32::MAX {
                continue;
            }
            let s = surface(&look, t);
            let form = form(&s);
            let name = form.as_ref().map_or_else(|| "a curved face".to_string(), |f| called(&s, f));
            // Two faces in one plane, or two walls of one hole, are one thing to a mate.
            let at = faces.iter().position(|x| x.0 == name).unwrap_or_else(|| { faces.push((name, form)); faces.len() - 1 }) as u32;
            s.faces.iter().for_each(|i| if face_of[*i as usize] == u32::MAX { face_of[*i as usize] = at });
            face_of[t] = at;
        }
        // The density that the file gives, when all in it have the same.
        let density = uses.ok().and_then(|a| {
            let all: Vec<f64> = a.uses.iter().map(|u| u.density.as_ref()?.as_ref().ok().map(|d| d.0 / 1000.)).collect::<Option<_>>()?;
            all.first().copied().filter(|d| all.iter().all(|x| (x / d - 1.).abs() < 1e-9))
        });
        let whole = Whole::of(&look);
        let closed = whole.open == 0;
        Ok(Loaded { face_of, faces, name: stem, material: String::new(), density, volume: whole.volume.filter(|_| closed), centre: whole.centre.filter(|_| closed), step: text, look: Arc::new(look) })
    }

    fn drawn(doc: Doc, stem: String) -> Result<Loaded, String> {
        let (name, material, steps) = (doc.name.clone(), doc.material.clone(), doc.steps.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
        let (_, b) = Engine::default().build(doc, true);
        if let Some((i, why)) = b.wrong.first() {
            return Err(format!("{}: {why}", steps.get(*i).map_or("a step", String::as_str)));
        }
        let step = b.step_file.clone().ok_or("there is no solid in it that can be written as STEP")?;
        let mut first: Vec<Option<usize>> = vec![None; b.faces.len()];
        b.face_of.iter().enumerate().for_each(|(t, f)| if first[*f as usize].is_none() { first[*f as usize] = Some(t) });
        let found: Vec<(String, Option<(Form, String)>)> = b.faces.iter().zip(first).map(|(name, t)| {
            let at = t.and_then(|t| {
                let s = surface(&b.look, t);
                let mut x = form(&s)?;
                // The plane as the step has it is exact. Which way it looks, the triangles know.
                if let (Form::Flat { at, out }, Some(p)) = (&mut x, b.planes.get(name)) {
                    let same = dot(*out, p.out);
                    let off = dot([0, 1, 2].map(|k| at[k] - p.at[k]), p.out);
                    if same.abs() > 1. - 1e-9 && off.abs() < 1e-3 {
                        (*at, *out) = (p.at, p.out.map(|v| v * same.signum()));
                    }
                }
                let words = called(&s, &x);
                Some((x, words))
            });
            (name.clone(), at)
        }).collect();
        // A cut can leave two faces of one name. Where they are not in one plane, each says where it is.
        let faces = found.iter().map(|(name, at)| {
            let twice = at.as_ref().is_some_and(|a| found.iter().any(|(n, b)| n == name && b.as_ref().is_some_and(|b| b.1 != a.1)));
            (if let (true, Some((_, w))) = (twice, at) { format!("{name}, {w}") } else { name.clone() }, at.as_ref().map(|a| a.0))
        }).collect();
        let whole = Whole::of(&b.look);
        Ok(Loaded { face_of: b.face_of, faces, name: if name.trim().is_empty() { stem } else { name }, material, density: None, volume: b.volume, centre: whole.centre, step, look: b.look })
    }

    pub fn face(&self, name: &str) -> Option<&Form> {
        self.faces.iter().find(|f| f.0 == name)?.1.as_ref()
    }

    /// The triangles of a face.
    pub fn triangles<'a>(&'a self, name: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.face_of.iter().enumerate().filter(move |(_, f)| self.faces.get(**f as usize).is_some_and(|x| x.0 == name)).map(|(t, _)| t)
    }
}

/// The density of a material in g/cm³, where its name begins with one that has a source.
pub fn density(material: &str) -> Option<f64> {
    let m = material.trim().replace("Aluminium", "Aluminum");
    quarter_solid::MATERIALS.iter().find(|x| m.starts_with(x.0)).map(|x| x.1)
}

/// The parts that were read, by the file they came from: a screw that is used eight times is read once.
#[derive(Clone, Default)]
pub struct Shelf {
    parts: HashMap<String, Result<Arc<Loaded>, String>>,
}

impl Shelf {
    /// Reads the files that are not here yet.
    pub fn fill(&mut self, doc: &Assembly, bytes: &dyn Fn(&str) -> Result<Vec<u8>, String>) {
        for p in &doc.parts {
            if !self.parts.contains_key(&p.file) {
                let got = bytes(&p.file).and_then(|b| Loaded::read(&p.file, &b)).map(Arc::new).map_err(|e| format!("{} could not be read: {}", p.file, e.trim_end_matches('.').to_string() + "."));
                self.parts.insert(p.file.clone(), got);
            }
        }
    }

    pub fn forget(&mut self, file: &str) {
        self.parts.remove(file);
    }

    /// The same part under another name, as after its file was saved beside the assembly.
    pub fn rename(&mut self, from: &str, to: &str) {
        if let Some(p) = self.parts.remove(from) {
            self.parts.insert(to.into(), p);
        }
    }

    pub fn has(&self, file: &str) -> bool {
        self.parts.contains_key(file)
    }

    pub fn get(&self, file: &str) -> Result<&Arc<Loaded>, String> {
        self.parts.get(file).map_or_else(|| Err(format!("{file} was not read yet.")), |r| r.as_ref().map_err(Clone::clone))
    }
}

/// How an assembly stands.
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub poses: Vec<Pose>,
    /// For each mate, why it does not hold. One that is off holds.
    pub mates: Vec<Result<(), String>>,
    pub free: Vec<usize>,
    pub moves: Vec<Option<Move>>,
    pub total: usize,
    /// Parts whose file could not be read.
    pub missing: usize,
}

/// "x", or "a slanted line".
fn way(v: V) -> String {
    (0..3).find(|k| v[*k].abs() > 1. - 1e-6).map_or("a slanted line".into(), |k| ["x", "y", "z"][k].into())
}

impl Stand {
    /// Every part is there and every mate holds.
    pub fn whole(&self) -> bool {
        self.missing == 0 && self.mates.iter().all(Result::is_ok)
    }

    /// What is left of the freedom of a part.
    pub fn words(&self, i: usize, fixed: bool) -> String {
        match (fixed, self.free.get(i).copied().unwrap_or(0), self.moves.get(i).copied().flatten()) {
            (true, ..) => "fixed".into(),
            (_, 0, _) => "fully placed".into(),
            (_, 1, Some(Move::Slide(v))) => format!("can slide along {}", way(v)),
            (_, 1, Some(Move::Turn(v))) => format!("can turn around {}", way(v)),
            (_, 1, _) => "can move one way".into(),
            (_, 6, _) => "free".into(),
            (_, n, _) => format!("can move {n} ways"),
        }
    }
}

fn joint(doc: &Assembly, shelf: &Shelf, m: &Mate) -> Result<Joint, String> {
    let end = |s: &quarter_part::assembly::Spot| {
        let i = doc.parts.iter().position(|p| p.name == s.part).ok_or_else(|| format!("There is no part called {}.", s.part))?;
        let l = shelf.get(&doc.parts[i].file)?;
        let f = l.face(&s.face).ok_or_else(|| format!("{} has no face \"{}\" any more. Pick it again.", s.part, s.face))?;
        Ok::<_, String>((i, *f))
    };
    let (b, a) = (end(&m.part)?, end(&m.to)?);
    fits(m.how, &a.1, &b.1)?;
    if a.0 == b.0 {
        return Err("Both faces are on one part.".into());
    }
    Ok(Joint { how: m.how, a, b, by: m.value()? })
}

/// Whether two faces can have such a mate.
pub fn fits(how: How, a: &Form, b: &Form) -> Result<(), String> {
    let flat = |f: &Form| matches!(f, Form::Flat { .. });
    match how {
        How::Against | How::Flush if !flat(a) || !flat(b) => Err("This mate needs two flat faces.".into()),
        How::Concentric if flat(a) || flat(b) => Err("This mate needs two round faces.".into()),
        How::Angle if flat(a) != flat(b) => Err("An angle needs two flat faces, or two round ones.".into()),
        _ => Ok(()),
    }
}

/// Solves the mates, and writes into the assembly where its parts stand now. `last` is a part that was just mated: it moves,
/// and the others stay when they can.
pub fn stand(doc: &mut Assembly, shelf: &Shelf, last: Option<usize>) -> Stand {
    let poses: Vec<Pose> = doc.parts.iter().map(|p| Pose::new(p.at, p.turn)).collect();
    let fixed: Vec<bool> = doc.parts.iter().map(|p| p.fixed).collect();
    let mut mates: Vec<Result<(), String>> = vec![Ok(()); doc.mates.len()];
    let (mut joints, mut which) = (vec![], vec![]);
    for (i, m) in doc.mates.iter().enumerate().filter(|(_, m)| !m.off) {
        match joint(doc, shelf, m) {
            Ok(j) => { joints.push(j); which.push(i) }
            Err(e) => mates[i] = Err(e),
        }
    }
    let size = doc.parts.iter().filter_map(|p| shelf.get(&p.file).ok()).map(|l| f64::from(l.look.across())).fold(1., f64::max);
    let s = solve(&poses, &fixed, &joints, size, last);
    for (i, met) in which.into_iter().zip(&s.met) {
        if !met {
            mates[i] = Err("This cannot hold together with the mates above it. Change it, or turn one of them off.".into());
        }
    }
    for (p, at) in doc.parts.iter_mut().zip(&s.poses).filter(|(p, _)| !p.fixed) {
        (p.at, p.turn) = (at.at, at.turn());
    }
    let missing = doc.parts.iter().filter(|p| shelf.get(&p.file).is_err()).count();
    Stand { poses: s.poses, mates, free: s.free, moves: s.moves, total: s.total, missing }
}

/// A shape where the assembly has it.
pub fn moved(s: &Shape, p: &Pose) -> Shape {
    let put = |v: [f32; 3]| f(p.put(v.map(f64::from)));
    let turn = |v: [f32; 3]| f(p.way(v.map(f64::from)));
    let mut m = s.model.clone();
    m.points.iter_mut().for_each(|v| *v = put(*v));
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    m.points.iter().for_each(|v| (0..3).for_each(|k| (low[k], high[k]) = (low[k].min(v[k]), high[k].max(v[k]))));
    Shape { model: m, normals: s.normals.iter().map(|v| turn(*v)).collect(), round: s.round.iter().map(|c| c.map(turn)).collect(), beside: s.beside.clone(), edges: s.edges.iter().map(|e| Edge { a: put(e.a), b: put(e.b), open: e.open }).collect(), low, high, loose: s.loose, gaps: s.gaps.clone() }
}

/// A line of the parts list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub number: String,
    pub name: String,
    pub material: String,
    pub count: usize,
    /// In g, or none when its density or its volume is not known.
    pub each: Option<f64>,
}

fn mass(l: &Loaded, material: &str) -> Option<f64> {
    let d = if material.trim().is_empty() { l.density.or_else(|| density(&l.material)) } else { density(material) };
    Some(l.volume? * d? / 1000.)
}

/// The parts list: one line for each part number, in the order of the assembly.
pub fn rows(doc: &Assembly, shelf: &Shelf) -> Vec<Row> {
    let mut out: Vec<(String, Row)> = vec![];
    for p in &doc.parts {
        let l = shelf.get(&p.file).ok();
        let stem = std::path::Path::new(&p.file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // The number of one use is the number of the part, so it is written once.
        let number = std::iter::once(p).chain(doc.parts.iter().filter(|o| o.file == p.file && o.material == p.material)).map(|o| o.number.trim()).find(|n| !n.is_empty()).map_or(stem, String::from);
        let material = if p.material.trim().is_empty() { l.map_or(String::new(), |l| l.material.clone()) } else { p.material.clone() };
        let key = format!("{}\n{number}\n{material}", p.file);
        match out.iter_mut().find(|r| r.0 == key) {
            Some(r) => r.1.count += 1,
            None => out.push((key, Row { number, name: l.map_or_else(|| p.name.clone(), |l| l.name.clone()), each: l.and_then(|l| mass(l, &p.material)), material, count: 1 })),
        }
    }
    out.into_iter().map(|r| r.1).collect()
}

/// The parts list for a spreadsheet, with the headings that a PLM and `statics bom` read.
pub fn csv(rows: &[Row]) -> String {
    let q = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"").replace('\n', " ")) } else { s.to_string() };
    let g = |v: Option<f64>| v.map_or(String::new(), |v| format!("{:.2}", v));
    let mut o = "Item,Part Number,Description,Qty,Material,Mass each (g),Mass (g)\n".to_string();
    for (i, r) in rows.iter().enumerate() {
        o += &format!("{},{},{},{},{},{},{}\n", i + 1, q(&r.number), q(&r.name), r.count, q(&r.material), g(r.each), g(r.each.map(|m| m * r.count as f64)));
    }
    o
}

/// What the whole weighs.
#[derive(Clone, Debug, PartialEq)]
pub struct Weight {
    /// In g. Only when every part has a mass: a sum that leaves one out would look like the whole.
    pub total: Option<f64>,
    /// The balance point, in mm.
    pub centre: Option<V>,
    /// The parts without a mass.
    pub open: Vec<String>,
}

pub fn weight(doc: &Assembly, shelf: &Shelf) -> Weight {
    let (mut total, mut sum, mut open, mut even) = (0., [0.; 3], vec![], true);
    for p in &doc.parts {
        let Some((l, m)) = shelf.get(&p.file).ok().and_then(|l| Some((l, mass(l, &p.material)?))) else {
            open.push(p.name.clone());
            continue;
        };
        total += m;
        match l.centre {
            Some(c) => { let c = Pose::new(p.at, p.turn).put(c); (0..3).for_each(|k| sum[k] += c[k] * m) }
            None => even = false,
        }
    }
    let whole = open.is_empty() && total > 0.;
    Weight { total: whole.then_some(total), centre: (whole && even).then(|| sum.map(|v| v / total)), open }
}

/// The assembly as STEP, each part once and exactly as its own file has it, with every use in its place.
pub fn step(doc: &Assembly, shelf: &Shelf) -> Result<String, String> {
    let mut parts: Vec<(&str, &Arc<Loaded>)> = vec![];
    let mut placed = vec![];
    for p in &doc.parts {
        let l = shelf.get(&p.file)?;
        let i = parts.iter().position(|x| x.0 == p.file).unwrap_or_else(|| { parts.push((p.file.as_str(), l)); parts.len() - 1 });
        let at = Pose::new(p.at, p.turn);
        placed.push((i, p.name.clone(), Frame { at: at.at, x: at.way([1., 0., 0.]), y: at.way([0., 1., 0.]), z: at.way([0., 0., 1.]) }));
    }
    let texts: Vec<(String, &str)> = parts.iter().map(|(f, l)| (f.to_string(), l.step.as_str())).collect();
    quarter_solid::step::join(if doc.name.trim().is_empty() { "Assembly" } else { &doc.name }, &texts, &placed)
}

/// The part of the assembly whose own file lies at `out`, however the path is written. An export must not write over it.
pub fn part_at<'a>(doc: &'a Assembly, folder: &std::path::Path, out: &std::path::Path) -> Option<&'a str> {
    let out = out.canonicalize().ok()?;
    doc.parts.iter().map(|p| p.file.as_str()).find(|f| folder.join(f).canonicalize().is_ok_and(|p| p == out))
}

/// Where a new part goes: on the ground, beside all that is there.
pub fn beside(doc: &Assembly, shelf: &Shelf, new: &Loaded) -> V {
    let far = doc.parts.iter().filter_map(|p| Some(moved(&shelf.get(&p.file).ok()?.look, &Pose::new(p.at, p.turn)).high[0])).fold(f32::MIN, f32::max);
    if far == f32::MIN {
        return [0.; 3];
    }
    let gap = (new.look.across() * 0.25).max(5.);
    [f64::from((far + gap - new.look.low[0]).ceil()), 0., f64::from(-new.look.low[2])]
}
