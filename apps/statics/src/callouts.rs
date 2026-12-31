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
//! size = S1: from hole z 8 8, to hole z 52 8, along x, above 8 mm, tolerance ±0.1     a size that a person placed, its line 8 mm over the view
//! size = S2: of holes z 6, tolerance +0.02/0                                         the tolerance of a width
//! section = A: through hole z 8 8                                                    the right view cut open along the middle of this hole
//! end of the callouts
//! ```
//! A placed size takes the place of an automatic one, so that nothing has its size twice. One that would close a chain, or that goes to a basic place, stands in parentheses: for reference.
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
const KNOWN: &str = "datum, tolerance, size, section";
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

/// On which side of its view the line of a size stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

const SIDES: [(&str, Side); 4] = [("above", Side::Above), ("below", Side::Below), ("left", Side::Left), ("right", Side::Right)];

/// A size between two features that a person placed.
pub struct Span {
    pub name: String,
    /// The axis along which it is looked at, and the one along which it is measured.
    pub look: usize,
    pub axis: usize,
    /// For each end its place along the axis, and from where to where its feature reaches along the other axis of the view. In mm of the part.
    pub ends: [[f64; 3]; 2],
    pub side: Side,
    /// From the outline of the view to the line, in mm on the paper.
    pub off: f64,
    pub text: String,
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
    pub spans: Vec<Span>,
    /// An axis and a face whose automatic place along it is left out: a placed size gives it.
    pub hidden: Vec<(usize, usize)>,
    /// The letter of a section, and its place along x in the part. It stands in place of the right view.
    pub section: Option<(String, f64)>,
    /// Holes and rounds, by their faces, with the tolerance of their width.
    pub widths: Vec<(usize, String)>,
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

    /// The place of a feature along an axis, and from where to where it reaches along the other axis of this view.
    fn spot(&self, f: &Feature, look: usize, axis: usize) -> [f64; 3] {
        let (u, w) = others(look);
        let other = if axis == u { w } else { u };
        if let Some((_, at, across)) = self.round(f.faces[0]) {
            return [at[axis], at[other] - across / 2., at[other] + across / 2.];
        }
        let place = if let Face::Flat { place, .. } = &self.found[f.faces[0]].face { *place } else { self.lo[axis] };
        let reach = f.faces.iter().flat_map(|k| self.found[*k].tri.iter()).flat_map(|i| self.part.tri[*i]).fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[other]), m.1.max(q[other])));
        [place, reach.0, reach.1]
    }

    /// The view that shows a size between two features, and the axes along which there is one, each with its length in mm.
    fn spans(&self, line: usize, a: &Feature, b: &Feature) -> Result<(usize, Vec<(usize, f64)>), String> {
        // The axis of a flat face, and None for a round one.
        let flat = |f: &Feature| -> Result<Option<usize>, String> {
            if f.round {
                return if f.faces.len() > 1 { Err(format!("line {line}: there are {} of {}. A size goes to one of them: name it by its place.", f.faces.len(), f.says)) } else { Ok(None) };
            }
            match &self.found[f.faces[0]].face {
                Face::Flat { axis, .. } => Ok(Some(*axis)),
                _ => Err(format!("line {line}: {} leans. A size goes between flat faces along an axis, holes and round outsides.", f.says)),
            }
        };
        let (look, axes) = match (flat(a)?, flat(b)?) {
            (Some(x), Some(y)) if x == y => (a.look, vec![x]),
            (Some(_), Some(_)) => return Err(format!("line {line}: {} and {} are square to each other, so there is no distance between them.", a.says, b.says)),
            (None, None) if a.look == b.look => {
                let (u, w) = others(a.look);
                (a.look, vec![u, w])
            }
            (None, None) => return Err(format!("line {line}: {} and {} are round in two different views. No view shows a size between them.", a.says, b.says)),
            (Some(x), None) if x != b.look => (b.look, vec![x]),
            (None, Some(x)) if x != a.look => (a.look, vec![x]),
            _ => return Err(format!("line {line}: {} and {} are square to each other, so there is no distance between them.", a.says, b.says)),
        };
        let far: Vec<(usize, f64)> = axes.into_iter().map(|x| (x, (self.spot(a, look, x)[0] - self.spot(b, look, x)[0]).abs())).filter(|s| s.1 >= 0.01).collect();
        if far.is_empty() {
            return Err(format!("line {line}: {} and {} are at the same place, so there is no distance between them.", a.says, b.says));
        }
        Ok((look, far))
    }

    /// Where the automatic place of a face along an axis stands: the axis, the view and the place from the lower corner.
    fn auto(&self, k: usize, axis: usize) -> Option<Spot> {
        match &self.found[k].face {
            Face::Flat { axis: x, place } => (*x == axis).then(|| (axis, if axis == 1 { 2 } else { 1 }, place - self.lo[axis])),
            _ => self.round(k).filter(|r| r.0 != axis).map(|r| (axis, r.0, r.1[axis] - self.lo[axis])),
        }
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

/// A place along an axis as one view shows it: the axis, the view, and mm from the lower corner.
type Spot = (usize, usize, f64);
/// The lower corner is the same place in all views.
const CORNER: usize = 9;

fn same_spot(a: &Spot, b: &Spot) -> bool {
    a.0 == b.0 && a.1 == b.1 && (a.2 - b.2).abs() < 0.01
}

/// Ties two places by a size. Every group of tied places keeps one automatic place, or holds the corner. Given back is the automatic place that is not needed
/// any more; None when the two were tied already, so that this size says nothing new. The place of the far end of the part, at `whole`, is kept when there is a choice.
fn tie(groups: &mut Vec<(Vec<Spot>, Option<Spot>)>, a: Spot, b: Spot, whole: f64) -> Option<Spot> {
    let mut of = |s: Spot| {
        let s: Spot = if s.2.abs() < 0.01 { (s.0, CORNER, 0.) } else { s };
        if let Some(i) = groups.iter().position(|g| g.0.iter().any(|x| same_spot(x, &s))) {
            return i;
        }
        groups.push((vec![s], if s.1 == CORNER { None } else { Some(s) }));
        groups.len() - 1
    };
    let (i, j) = (of(a), of(b));
    if i == j {
        return None;
    }
    let (x, y) = (groups[i].1, groups[j].1);
    let end = y.is_some_and(|s| (s.2 - whole).abs() < 0.01);
    let (gone, stays) = if y.is_none() || (end && x.is_some()) { (x, y) } else { (y, x) };
    let more = std::mem::take(&mut groups[j].0);
    groups[i].0.extend(more);
    groups[i].1 = stays;
    gone
}

/// The upper and the lower limit of a tolerance on one size, in mm: ±0.1, +0.1/-0.05, +0.02/0, or 0.1 for both ways.
pub fn limits(typed: &str) -> Result<(f64, f64), String> {
    let t = typed.trim();
    let t = t.strip_suffix("mm").unwrap_or(t).trim_end();
    let no = || format!("\"{typed}\" is not a tolerance of a size here. Write it in mm, such as ±0.1, +0.1/-0.05 or +0.02/0.");
    let read = |s: &str| -> Option<f64> {
        let s = s.trim();
        if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || "+-.".contains(c)) {
            return None;
        }
        s.parse::<f64>().ok().filter(|v| v.is_finite())
    };
    let signed = |s: &str| s.trim().starts_with(['+', '-']);
    let marked = ["±", "+/-", "+-"].iter().find_map(|p| t.strip_prefix(*p));
    let both = if marked.is_none() && !signed(t) && !t.contains('/') { Some(t) } else { marked };
    let (up, low) = match both {
        Some(b) => {
            let v = read(b).filter(|v| *v > 0. && !signed(b)).ok_or_else(no)?;
            (v, -v)
        }
        None => {
            let (a, b) = t.split_once('/').ok_or_else(no)?;
            let one = |s: &str| read(s).filter(|v| *v == 0. || signed(s));
            let (a, b) = (one(a).ok_or_else(no)?, one(b).ok_or_else(no)?);
            (a.max(b), a.min(b))
        }
    };
    if up - low <= 0. { Err(no()) } else { Ok((up, low)) }
}

fn limits_text((up, low): (f64, f64)) -> String {
    let sign = |v: f64| if v > 0. { format!("+{v}") } else if v < 0. { format!("{v}") } else { "0".to_string() };
    if up == -low { format!("±{up}") } else { format!("{}/{}", sign(up), sign(low)) }
}

/// The faces that these words name, by their numbers.
pub fn faces_of(line: usize, words: &str, part: &Part, found: &[Found], holes: &[Hole]) -> Result<Vec<usize>, String> {
    let m = Model { part, found, holes, lo: part.shape.low.map(f64::from) };
    Ok(m.feature(&(line, words.to_string()))?.faces)
}

/// The view that shows a size between two features of these words, by the axis along which it is looked at, and each axis along which there is one, with its length.
pub fn spans(from: &str, to: &str, part: &Part, found: &[Found], holes: &[Hole]) -> Result<(usize, Vec<(usize, f64)>), String> {
    let m = Model { part, found, holes, lo: part.shape.low.map(f64::from) };
    m.spans(0, &m.feature(&(0, from.to_string()))?, &m.feature(&(0, to.to_string()))?)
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
    // The placed sizes. They come after the tolerances, which say what is basic.
    let mut tied: Vec<(Vec<Spot>, Option<Spot>)> = vec![];
    for g in b.many("size") {
        let (name, k) = named(&g, &["from", "to", "of", "along", "above", "below", "left", "right", "tolerance"])?;
        if names.contains(&name) {
            return Err(format!("line {}: \"{name}\" is there twice.", g.0));
        }
        names.push(name.clone());
        let tol = match k.get("tolerance") {
            Some(t) => Some(limits(&t.1).map_err(|e| format!("line {}: {e}", t.0))?),
            None => None,
        };
        let words = tol.map_or(String::new(), |t| format!(" {}", limits_text(t)));
        if tol.is_some_and(|t| t.0 - t.1 < 0.1) {
            out.checks.push(Check::not_checked(format!("{name}, nominal size"), "the size is measured on the model and written to a hundredth of a mm, and its tolerance is less than a tenth wide. Compare the nominal size with the model."));
        }
        if let Some(of) = k.get("of") {
            if tol.is_none() || k.len() != 2 {
                return Err(format!("line {}: a size \"of\" a hole or a round takes its tolerance and nothing else.", g.0));
            }
            let f = m.feature(of)?;
            if !f.round {
                return Err(format!("line {}: {} has no width. Choose a hole or a round outside, or a second feature to measure to.", g.0, f.says));
            }
            if f.faces.iter().any(|x| out.widths.iter().any(|w| w.0 == *x)) {
                return Err(format!("line {}: the width of {} has a tolerance already.", g.0, f.says));
            }
            out.widths.extend(f.faces.iter().map(|x| (*x, words.trim().to_string())));
            out.told.push(format!("[size] {name}: width of {},{words}", f.says));
            continue;
        }
        let (from, to) = (m.feature(need(&k, "from", &g)?)?, m.feature(need(&k, "to", &g)?)?);
        let (look, axes) = m.spans(g.0, &from, &to)?;
        let along = need(&k, "along", &g)?;
        let axis = AXES.iter().position(|a| *a == along.1).ok_or_else(|| format!("line {}: \"along {}\" has to be x, y or z.", g.0, along.1))?;
        let Some(far) = axes.iter().find(|a| a.0 == axis).map(|a| a.1) else {
            return Err(format!("line {}: there is no distance along {} between {} and {}.", g.0, AXES[axis], from.says, to.says));
        };
        let sides: Vec<(&str, Side)> = SIDES.iter().copied().filter(|s| k.contains_key(s.0)).collect();
        let [(word, side)] = sides[..] else { return Err(format!("line {}: one of above, below, left or right says where the line stands, as in above 8 mm.", g.0)) };
        if (axis == others(look).0) != matches!(side, Side::Above | Side::Below) {
            return Err(format!("line {}: the line of a size along {} cannot stand {word} here.", g.0, AXES[axis]));
        }
        let off = get(&k, word, &g, Kind::LENGTH)? * 1e3;
        if !(2.99..=1000.).contains(&off) {
            return Err(format!("line {}: the line of a size stands 3 mm or more from its view.", g.0));
        }
        let basic = |f: &Feature| f.faces.iter().any(|x| out.places.iter().any(|p| p.0 == axis && p.2 == *x));
        let is_basic = basic(&from) || basic(&to);
        if is_basic && tol.is_some() {
            return Err(format!("line {}: {name} goes to a place that a geometric tolerance makes basic along {}. A basic size has no tolerance of its own.", g.0, AXES[axis]));
        }
        let mut reference = is_basic;
        if !is_basic {
            let whole = f64::from(part.shape.high[axis]) - m.lo[axis];
            if let (Some(x), Some(y)) = (m.auto(from.faces[0], axis), m.auto(to.faces[0], axis)) {
                match tie(&mut tied, x, y, whole) {
                    Some(gone) => {
                        for f in 0..found.len() {
                            let there = m.auto(f, axis).is_some_and(|s| same_spot(&s, &gone));
                            if there && !out.places.iter().any(|p| p.0 == axis && p.2 == f) {
                                out.hidden.push((axis, f));
                            }
                        }
                    }
                    None => reference = true,
                }
            }
        }
        if reference && tol.is_some() {
            return Err(format!("line {}: the other sizes give {name} already, so it is for reference and takes no tolerance.", g.0));
        }
        let long = crate::partdrawing::size(far);
        let text = if reference { format!("({long})") } else { format!("{long}{words}") };
        out.told.push(format!("[size] {name}: {} view, {} {text} from {} to {}", ["right", "front", "top"][look], AXES[axis], from.says, to.says));
        out.spans.push(Span { name, look, axis, ends: [m.spot(&from, look, axis), m.spot(&to, look, axis)], side, off, text });
    }
    for g in b.many("section") {
        let (name, k) = named(&g, &["through"])?;
        let name = letter(g.0, &name)?;
        if out.section.is_some() {
            return Err(format!("line {}: a drawing has one section here, and there is one already.", g.0));
        }
        let f = m.feature(need(&k, "through", &g)?)?;
        let Some((axis, at, _)) = m.round(f.faces[0]).filter(|_| f.faces.len() == 1) else { return Err(format!("line {}: a section goes through the middle of one hole or one round, not {}.", g.0, f.says)) };
        if axis == 0 {
            return Err(format!("line {}: {} runs along x, and the section is looked at along x. Choose a hole along y or z.", g.0, f.says));
        }
        out.told.push(format!("[section] {name}-{name} through {}, in place of the right view", f.says));
        out.section = Some((name, at[0]));
    }
    b.finish(KNOWN)?;
    if on.is_empty() && out.checks.is_empty() && names.is_empty() && out.section.is_none() {
        return Err("there is no datum, no tolerance, no size and no section.".into());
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
            let tols: Vec<&str> = f.faces.iter().map(|k| out.widths.iter().find(|w| w.0 == *k).map_or("", |w| w.1.as_str())).collect();
            if tols.windows(2).any(|w| w[0] != w[1]) {
                return Err(format!("the {} do not all have the same tolerance of their width. Name each hole by its place.", f.says));
            }
            let tol = tols.first().filter(|t| !t.is_empty()).map_or(String::new(), |t| format!(" {t}"));
            e.head = Some(format!("{count}Ø{}{tol}{depth}", crate::partdrawing::size(widths.first().copied().unwrap_or(0.))));
            out.sized.extend(&f.faces);
        }
    }
    out.entries = on.into_iter().map(|o| o.1).collect();
    Ok(out)
}
