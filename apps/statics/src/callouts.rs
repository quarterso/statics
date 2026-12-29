//! Rows 32 to 36: geometric tolerances and datums on the drawing of a part, each tied to a face, a hole or a round of the model:
//! `statics part-drawing PART.step --title FILE.title --callouts FILE.callouts --to OUT.pdf`.
//!
//! ```text
//! statics callouts 1
//! datum = A: on face z 0                                        the flat faces square to z at 0 mm from the lower corner of the part
//! datum = B: on face x 0
//! datum = C: on face y 0
//! tolerance = T1: kind flatness, zone 0.05 mm, on face z 10
//! tolerance = T2: kind position, zone 0.2 mm, at MMC, datum A+B+C, on holes z 6     every round hole of 6 mm along z: a pattern
//! tolerance = T3: kind angularity, zone 0.1 mm, angle 30 deg, datum A, on slant y 30
//! tolerance = T4: kind total runout, zone 0.03 mm, datum D-E, on round x 20
//! end of the callouts
//! ```
//! Features: `face AXIS PLACE`; `slant AXIS DEGREES`, a leaning flat face that runs along the axis and stands at this angle to the horizontal of that view; `hole AXIS P Q`, the hole along the axis whose middle is
//! at these two places from the lower corner, in the order x y z; `holes AXIS WIDTH`; `round AXIS WIDTH`, the round outside of this width. A feature that the model does not have, or has twice, is refused.
//!
//! A callout has to belong to its feature: the kind, its datums, and the angle that the model has between them. One that does not is not drawn, and fails. The rules are those of ASME Y14.5 as they are taught;
//! the standard is sold and was not opened.

use quarter_solid::Hole;
use quarter_units::{number, Kind};

use crate::faces::{axis_of, others, Face, Found};
use crate::facets::{dot, sub, Part, V};
use crate::field::{self, bare, Book, Got};
use crate::geotol;
use crate::roundout::{get, get_pos, named, need};
use crate::shop::{degrees, fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics callouts 1";
pub const END: &str = "end of the callouts";
const KNOWN: &str = "datum, tolerance";
const AXES: [&str; 3] = ["x", "y", "z"];

/// One field of a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Sign(String),
    /// Words, a letter in a ring behind them, and words behind that.
    Zone(String, Option<char>, String),
    Datum(String),
}

/// What stands together on one feature.
pub struct Entry {
    /// The axis along which the feature is looked at.
    pub look: usize,
    /// A place on the feature that the leader goes to.
    pub to: V,
    /// The size of a hole or a round, over its frames.
    pub head: Option<String>,
    pub frames: Vec<Vec<Cell>>,
    pub datum: Option<String>,
}

#[derive(Default)]
pub struct Placed {
    pub entries: Vec<Entry>,
    /// Places along an axis, from the lower corner, of a face (by its number) that are basic: no tolerance of their own.
    pub places: Vec<(usize, f64, usize)>,
    /// Faces by number: slants whose angle is basic, and holes and rounds whose size stands over a frame.
    pub angles: Vec<usize>,
    pub told: Vec<String>,
    pub checks: Vec<Check>,
    /// Faces whose size is written here.
    pub sized: Vec<usize>,
}

/// A feature of the model: the numbers of its faces.
#[derive(Clone)]
struct Feature {
    says: String,
    faces: Vec<usize>,
    /// The normal of a flat face, or the axis of a round one.
    way: V,
    round: bool,
    look: usize,
}

struct Model<'a> {
    part: &'a Part,
    found: &'a [Found],
    holes: &'a [Hole],
    lo: V,
}

/// The angle of a leaning face to the horizontal of the view along its axis, from 0 to 90 degrees.
pub fn lean(look: usize, out: V) -> f64 {
    let (u, w) = others(look);
    out[u].abs().atan2(out[w].abs()).to_degrees()
}

impl Model<'_> {
    /// Axis, middle and width of a hole or a round.
    fn round(&self, k: usize) -> Option<(usize, V, f64)> {
        match &self.found[k].face {
            Face::Hole(h) => self.holes.get(*h).and_then(|h| axis_of(h.along).map(|a| (a, h.at, h.across))),
            Face::Round { axis, at, across, full: true, .. } => Some((*axis, *at, *across)),
            _ => None,
        }
    }

    fn feature(&self, g: &Got) -> Result<Feature, String> {
        let w: Vec<&str> = g.1.split_whitespace().collect();
        let hint = || format!("line {}: \"on {}\" has to be face AXIS PLACE, slant AXIS DEGREES, hole AXIS P Q, holes AXIS WIDTH or round AXIS WIDTH, in mm, as in face z 10.", g.0, g.1);
        if w.len() < 3 || w.len() != if w[0] == "hole" { 4 } else { 3 } {
            return Err(hint());
        }
        let axis = AXES.iter().position(|a| *a == w[1]).ok_or_else(hint)?;
        let a = bare("place", g.0, w[2])?;
        let (u, v) = others(axis);
        let mut unit = [0.0f64; 3];
        unit[axis] = 1.;
        let near = |x: f64, y: f64| (x - y).abs() < 0.01;
        let all = 0..self.found.len();
        let (faces, way, round, look): (Vec<usize>, V, bool, usize) = match w[0] {
            "face" => (all.filter(|k| matches!(&self.found[*k].face, Face::Flat { axis: x, place } if *x == axis && near(place - self.lo[axis], a))).collect(), unit, false, if axis == 1 { 2 } else { 1 }),
            "slant" => {
                let mine: Vec<usize> = all.filter(|k| matches!(&self.found[*k].face, Face::Slant { look, out, .. } if *look == axis && (lean(axis, *out) - a).abs() < 0.05)).collect();
                let way = mine.first().and_then(|k| if let Face::Slant { out, .. } = &self.found[*k].face { Some(*out) } else { None }).unwrap_or(unit);
                (mine, way, false, axis)
            }
            "hole" => {
                let b = bare("place", g.0, w[3])?;
                (all.filter(|k| matches!(self.found[*k].face, Face::Hole(_)) && self.round(*k).is_some_and(|r| r.0 == axis && near(r.1[u] - self.lo[u], a) && near(r.1[v] - self.lo[v], b))).collect(), unit, true, axis)
            }
            "holes" => (all.filter(|k| matches!(self.found[*k].face, Face::Hole(_)) && self.round(*k).is_some_and(|r| r.0 == axis && near(r.2, a))).collect(), unit, true, axis),
            "round" => (all.filter(|k| matches!(self.found[*k].face, Face::Round { hole: false, .. }) && self.round(*k).is_some_and(|r| r.0 == axis && near(r.2, a))).collect(), unit, true, axis),
            _ => return Err(hint()),
        };
        if faces.is_empty() {
            return Err(format!("line {}: the model has no {}.", g.0, g.1));
        }
        if faces.len() > 1 && ["slant", "hole", "round"].contains(&w[0]) {
            return Err(format!("line {}: the model has {} of {}, and it is not clear which one is meant.", g.0, faces.len(), g.1));
        }
        Ok(Feature { says: w.join(" "), faces, way, round, look })
    }

    /// A place that the leader can touch: on the largest triangle of a flat face, or on the rim of a round one as it is seen.
    fn touch(&self, f: &Feature) -> V {
        let k = f.faces[0];
        if let Some((axis, at, across)) = self.round(k) {
            let (u, v) = others(axis);
            let mut p = at;
            p[u] -= across / 2. * 0.5f64.sqrt();
            p[v] += across / 2. * 0.5f64.sqrt();
            return p;
        }
        let most = f.faces.iter().flat_map(|k| self.found[*k].tri.iter()).max_by(|a, b| self.part.area[**a].total_cmp(&self.part.area[**b]));
        most.map_or(self.lo, |i| self.part.places(*i)[0])
    }

    /// Whether two round features turn about one line.
    fn one_axis(&self, a: usize, b: usize) -> bool {
        let (Some(a), Some(b)) = (self.round(a), self.round(b)) else { return false };
        let (u, v) = others(a.0);
        let d = sub(a.1, b.1);
        a.0 == b.0 && d[u].hypot(d[v]) < 0.01
    }

    /// Whether every face of a feature turns about the axis of a datum.
    fn coaxial(&self, f: &Feature, d: &Feature) -> bool {
        f.faces.iter().all(|x| self.one_axis(*x, d.faces[0]))
    }
}

/// The angle between two features, each a plane or a line, from 0 (they run along each other) to 90 degrees.
fn between(a: &Feature, b: &Feature) -> f64 {
    let w = dot(a.way, b.way).abs().min(1.).acos().to_degrees();
    if a.round == b.round { w } else { 90. - w }
}

fn letter(line: usize, s: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > 2 || !s.chars().all(|c| c.is_ascii_uppercase() && !"IOQ".contains(c)) {
        return Err(format!("line {line}: a datum is one or two capital letters, not I, O or Q: \"{s}\"."));
    }
    Ok(s.to_string())
}

pub fn read(text: &str, part: &Part, found: &[Found], holes: &[Hole]) -> Result<Placed, String> {
    let m = Model { part, found, holes, lo: part.shape.low.map(f64::from) };
    let mut b = Book::new(field::items(text, HEADER, END, "callouts")?);
    let mut out = Placed::default();
    let mut datums: Vec<(String, Feature)> = vec![];
    // One entry for each feature, in the order in which they are named.
    let mut on: Vec<(Feature, Entry)> = vec![];
    let entry = |on: &mut Vec<(Feature, Entry)>, f: &Feature| -> usize {
        if let Some(i) = on.iter().position(|o| o.0.faces == f.faces) {
            return i;
        }
        on.push((f.clone(), Entry { look: f.look, to: m.touch(f), head: None, frames: vec![], datum: None }));
        on.len() - 1
    };
    for g in b.many("datum") {
        let (name, k) = named(&g, &["on"])?;
        let name = letter(g.0, &name)?;
        let f = m.feature(need(&k, "on", &g)?)?;
        if datums.iter().any(|d| d.0 == name) {
            return Err(format!("line {}: the datum {name} is there twice.", g.0));
        }
        if let Some(d) = datums.iter().find(|d| d.1.faces == f.faces) {
            return Err(format!("line {}: {} is the datum {} already.", g.0, f.says, d.0));
        }
        if f.round && f.faces.len() > 1 {
            return Err(format!("line {}: a pattern of holes as one datum is not drawn here. Name one hole.", g.0));
        }
        let i = entry(&mut on, &f);
        on[i].1.datum = Some(name.clone());
        out.told.push(format!("[datum] {name} on {}", f.says));
        datums.push((name, f));
    }
    let mut names: Vec<String> = vec![];
    for g in b.many("tolerance") {
        let (name, k) = named(&g, &["kind", "zone", "at", "outside", "angle", "datum", "on"])?;
        if names.contains(&name) {
            return Err(format!("line {}: \"{name}\" is there twice.", g.0));
        }
        names.push(name.clone());
        let kind = need(&k, "kind", &g)?.1.to_lowercase();
        let zone = get_pos(&k, "zone", &g, Kind::LENGTH)? * 1e3;
        let f = m.feature(need(&k, "on", &g)?)?;
        let cells: Vec<String> = k.get("datum").map(|d| crate::more_a::names_cell(&d.1)).unwrap_or_default();
        // A-B is one axis out of two datums.
        let mut to: Vec<Vec<&Feature>> = vec![];
        for c in &cells {
            let mut both: Vec<&Feature> = vec![];
            for d in c.split('-') {
                both.push(datums.iter().find(|o| o.0 == d.trim()).map(|o| &o.1).ok_or_else(|| format!("line {}: there is no datum {}.", g.0, d.trim()))?);
            }
            to.push(both);
        }
        let position = kind == "position";
        let mut wrong: Vec<String> = match geotol::rules(&kind, &cells, k.contains_key("angle")) {
            Some(w) => w,
            None if position && cells.is_empty() => vec!["position has to name a datum".into()],
            None if position && k.contains_key("angle") => vec!["position takes no angle".into()],
            None if position => vec![],
            None => return Err(format!("line {}: the kind \"{kind}\" is not known.", g.0)),
        };
        if to.iter().flatten().any(|d| d.faces.iter().any(|x| f.faces.contains(x))) {
            wrong.push("the feature is its own datum".into());
        }
        if to.iter().any(|d| d.len() > 1 && !(d.iter().all(|x| x.round) && d.windows(2).all(|w| m.one_axis(w[0].faces[0], w[1].faces[0])))) {
            wrong.push("two datums make one axis only when both are round about it".into());
        }
        let runout = kind.ends_with("runout");
        let around = kind == "circularity" || kind == "cylindricity";
        if (around || position) && !f.round {
            wrong.push(format!("{kind} stands on a hole or a round"));
        }
        if (kind == "flatness" || kind == "straightness") && f.round {
            wrong.push(if kind == "flatness" { "flatness stands on a flat face".to_string() } else { "straightness is taken here for the lines of a flat face only".to_string() });
        }
        if let Some(first) = to.first().and_then(|d| d.first()) {
            let has = between(&f, first);
            let same = |x: f64| (has - x).abs() < 0.05;
            match kind.as_str() {
                "parallelism" if !same(0.) => wrong.push(format!("the model has {} deg between the two, and parallelism is 0", number(has))),
                "perpendicularity" if !same(90.) => wrong.push(format!("the model has {} deg between the two, and perpendicularity is 90", number(has))),
                "angularity" => {
                    if let Some(a) = k.get("angle") {
                        let a = degrees("angle", a.0, &a.1)?;
                        if !same(a) || same(0.) || same(90.) {
                            wrong.push(format!("the model has {} deg between the two, and the callout says {}", number(has), number(a)));
                        }
                    }
                }
                _ if runout => {
                    if !first.round {
                        wrong.push("runout turns about a datum axis: a hole or a round".into());
                    } else if f.round && !m.coaxial(&f, first) {
                        wrong.push("the feature does not turn about the datum axis".into());
                    } else if !f.round && !same(90.) {
                        wrong.push("a flat face with a runout is square to the datum axis".into());
                    }
                }
                _ => {}
            }
        }
        let ring = match k.get("at").map(|a| a.1.as_str()) {
            None | Some("RFS") => None,
            Some("MMC") => Some('M'),
            Some("LMC") => Some('L'),
            Some(o) => return Err(format!("line {}: \"at {o}\" has to be MMC, LMC or RFS.", g.0)),
        };
        let turned = ["parallelism", "perpendicularity", "angularity"].contains(&kind.as_str());
        if ring.is_some() && !(f.round && (position || turned)) {
            wrong.push("a material condition belongs to the place or the direction of a hole or a round".into());
        }
        let outside = if k.contains_key("outside") { Some(get(&k, "outside", &g, Kind::LENGTH)? * 1e3) } else { None };
        if outside.is_some_and(|o| !kind.starts_with("profile") || o < 0. || o > zone) {
            wrong.push("only a profile divides its zone, and the part outside is from 0 to the whole zone".into());
        }
        let label = format!("{name}, callout");
        if !wrong.is_empty() {
            out.checks.push(fail(label, format!("{}. It is not on the drawing.", wrong.join("; "))));
            continue;
        }
        // The zone of an axis is a cylinder, but for an axis along a plane or square to an axis.
        let wide = position || turned && f.round && to.first().and_then(|d| d.first()).is_some_and(|d| if d.round { kind != "perpendicularity" } else { kind != "parallelism" });
        let mut frame = vec![
            Cell::Sign(kind.clone()),
            Cell::Zone(format!("{}{}", if wide { "Ø" } else { "" }, number(zone)), if outside.is_some() { Some('U') } else { ring }, outside.map(number).unwrap_or_default()),
        ];
        frame.extend(cells.iter().map(|c| Cell::Datum(c.clone())));
        out.checks.push(pass(label, format!("{kind} {} mm{} on {}", number(zone), if cells.is_empty() { String::new() } else { format!(" to {}", cells.join(", ")) }, f.says)));
        out.told.push(format!("[callout] {name}: {kind} {}{}{}{} on {}", if wide { "Ø" } else { "" }, number(zone), ring.map_or(String::new(), |r| format!(" ({r})")), if cells.is_empty() { String::new() } else { format!(" | {}", cells.join(" | ")) }, f.says));
        let i = entry(&mut on, &f);
        on[i].1.frames.push(frame);
        // What the callout makes basic.
        if position {
            let axis = f.look;
            let (u, v) = others(axis);
            let mut free: Vec<&str> = vec![];
            for x in [u, v] {
                let from_face = to.iter().flatten().any(|d| d.faces.iter().any(|k| matches!(&found[*k].face, Face::Flat { axis, place } if *axis == x && (place - m.lo[x]).abs() < 0.01)));
                if from_face {
                    out.places.extend(f.faces.iter().filter_map(|k| m.round(*k).map(|r| (x, r.1[x] - m.lo[x], *k))));
                } else if !to.iter().flatten().any(|d| d.round && m.coaxial(&f, d)) {
                    free.push(AXES[x]);
                }
            }
            let label = format!("{name}, basic sizes start at its datums");
            out.checks.push(if free.is_empty() { pass(label, "from datum faces at the lower corner, or on the datum axis") } else { Check::not_checked(label, format!("the sizes of this drawing start at the lower corner, and no datum of {name} is there along {}. Add the basic sizes from the datums by hand.", free.join(" and "))) });
        }
        if kind == "angularity" || kind.starts_with("profile") {
            for k in &f.faces {
                match &found[*k].face {
                    Face::Slant { look, ends, .. } => {
                        out.angles.push(*k);
                        // An end on another flat face has the size of that face.
                        let (u, v) = others(*look);
                        if kind != "angularity" {
                            for (x, e) in [(u, ends[0]), (v, ends[0]), (u, ends[1]), (v, ends[1])] {
                                if !found.iter().any(|o| matches!(&o.face, Face::Flat { axis, place } if *axis == x && (place - e[x]).abs() < 0.01)) {
                                    out.places.push((x, e[x] - m.lo[x], *k));
                                }
                            }
                        }
                    }
                    // A profile to datums places the face, so its size is basic. Without datums it is a form alone.
                    Face::Flat { axis, place } if !cells.is_empty() => out.places.push((*axis, place - m.lo[*axis], *k)),
                    _ => {}
                }
            }
        }
    }
    b.finish(KNOWN)?;
    if on.is_empty() && out.checks.is_empty() {
        return Err("there is no datum and no tolerance.".into());
    }
    // The size of a hole or a round stands over its frames, so that they belong to it.
    for (f, e) in &mut on {
        if f.round && !e.frames.is_empty() {
            let widths: Vec<f64> = f.faces.iter().filter_map(|k| m.round(*k)).map(|r| r.2).collect();
            let deep: Vec<Option<f64>> = f.faces.iter().map(|k| if let Face::Hole(h) = &found[*k].face { holes.get(*h).map(|h| h.long) } else { None }).collect();
            let whole = f64::from(part.shape.high[f.look]) - m.lo[f.look];
            let same = deep.windows(2).all(|w| match (w[0], w[1]) { (Some(a), Some(b)) => (a - b).abs() < 0.01, (None, None) => true, _ => false });
            if !same {
                return Err(format!("the {} have different depths. Name each hole by its place.", f.says));
            }
            let count = if f.faces.len() > 1 { format!("{}X ", f.faces.len()) } else { String::new() };
            let depth = match deep.first().copied().flatten() {
                Some(l) if (l - whole).abs() < 0.01 => " THRU".to_string(),
                Some(l) => format!(" DEPTH {}", crate::partdrawing::size(l)),
                None => String::new(),
            };
            e.head = Some(format!("{count}Ø{}{depth}", crate::partdrawing::size(widths.first().copied().unwrap_or(0.))));
            out.sized.extend(&f.faces);
        }
    }
    out.entries = on.into_iter().map(|o| o.1).collect();
    Ok(out)
}
