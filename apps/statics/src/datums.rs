//! Rows 30 and 31: a datum reference frame chosen for a part, and the frames of its callouts reviewed: `statics datums FILE.datums [--json]`.
//!
//! ```text
//! statics datums 1
//! feature = A: kind plane, direction 0 0 1, at 0 0 0, span 60 mm, mates yes, tolerance 0.05 mm
//! feature = B: kind hole, direction 0 0 1, at 20 20 0, span 12 mm, mates yes, tolerance 0.05 mm
//! feature = C: kind slot, direction 1 0 0, at 80 20 0, span 12 mm, mates yes, tolerance 0.05 mm
//! locks = x y z rx ry rz                    what the frame has to hold: places along and turns about the axes
//! callout = H1: kind position, zone 0.2 mm, modifier MMC, of B, datums A+C
//! end of the datums
//! ```
//! Kinds of feature: plane (direction is its normal), slot (the middle plane of a slot or a tab, direction across it), hole and pin (direction is the axis), point.
//! Places are told at the first axis or point of a frame. `span` is what steadies the part on it: the shorter side of a face, the length of a bore. `mates` says whether it touches the part that it is mounted to. `tolerance` is
//! the form or place tolerance that the feature itself has.
//!
//! A plane holds one place and two turns, an axis two and two, a point three places. What a frame holds is the rank of these together, worked out from where the features are,
//! so two parallel planes or a hole square to a plane count only for what they add. These are the rules of ASME Y14.5 as taught; the standard is sold and was not opened.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::yes;
use crate::job::{self, three, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics datums 1";
pub const END: &str = "end of the datums";
const KNOWN: &str = "title, feature, locks, callout";
const FREE: [&str; 6] = ["x", "y", "z", "rx", "ry", "rz"];
/// Places are in mm and turns in this many mm, so that both have one size.
const SCALE: f64 = 100.;

type V = [f64; 3];
/// A movement that is held: along x, y, z and about x, y, z.
type Row = [f64; 6];

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V) -> Option<V> {
    let l = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    (l > 1e-12).then(|| a.map(|x| x / l))
}

/// The point q does not move along n.
fn held(n: V, q: V) -> Row {
    let m = cross(q, n);
    [n[0], n[1], n[2], m[0] / SCALE, m[1] / SCALE, m[2] / SCALE]
}

fn dot(a: &Row, b: &Row) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// What of `row` is not in the span of `base` (which stands square to each other).
fn rest(base: &[Row], row: Row) -> Row {
    let mut r = row;
    // Twice, so that rounding does not leave a part of it.
    for _ in 0..2 {
        for b in base {
            let k = dot(b, &r);
            (0..6).for_each(|i| r[i] -= k * b[i]);
        }
    }
    r
}

fn add(base: &mut Vec<Row>, rows: &[Row]) -> usize {
    let before = base.len();
    for row in rows {
        let r = rest(base, *row);
        let (l, whole) = (dot(&r, &r).sqrt(), dot(row, row).sqrt());
        if l > 1e-6 * whole {
            base.push(r.map(|x| x / l));
        }
    }
    base.len() - before
}

fn within(base: &[Row], row: &Row) -> bool {
    let r = rest(base, *row);
    dot(&r, &r).sqrt() <= 1e-6 * dot(row, row).sqrt()
}

struct Feature {
    name: String,
    kind: String,
    way: V,
    at: V,
    span: f64,
    mates: bool,
    tolerance: Option<f64>,
}

impl Feature {
    fn sized(&self) -> bool {
        ["hole", "pin", "slot"].contains(&self.kind.as_str())
    }
    /// Two directions square to its own.
    fn sides(&self) -> (V, V) {
        let u = unit(cross(self.way, if self.way[0].abs() < 0.7 { [1., 0., 0.] } else { [0., 1., 0.] })).unwrap_or([1., 0., 0.]);
        (u, cross(self.way, u))
    }
    fn rows(&self) -> Vec<Row> {
        let (u, w) = self.sides();
        let far = |d: V| [0, 1, 2].map(|k| self.at[k] + SCALE * d[k]);
        match self.kind.as_str() {
            "plane" | "slot" => vec![held(self.way, self.at), held(self.way, far(u)), held(self.way, far(w))],
            "point" => vec![held([1., 0., 0.], self.at), held([0., 1., 0.], self.at), held([0., 0., 1.], self.at)],
            _ => vec![held(u, self.at), held(w, self.at), held(u, far(self.way)), held(w, far(self.way))],
        }
    }
    fn flat(&self) -> bool {
        ["plane", "slot"].contains(&self.kind.as_str())
    }
    fn round(&self) -> bool {
        ["hole", "pin"].contains(&self.kind.as_str())
    }
    /// Whether it stands parallel and whether it stands square to another one, by their directions. The direction of a flat one is its normal.
    fn stands(&self, o: &Feature) -> (bool, bool) {
        let c = cross(self.way, o.way);
        let along = c.iter().map(|x| x * x).sum::<f64>().sqrt() < 1e-6;
        let square = self.way.iter().zip(&o.way).map(|(x, y)| x * y).sum::<f64>().abs() < 1e-6;
        if self.flat() == o.flat() { (along, square) } else { (square, along) }
    }
    /// Whether it goes round the axis of another one, or is a flat face square to that axis.
    fn turns_about(&self, axis: &Feature) -> bool {
        let off = cross([0, 1, 2].map(|k| self.at[k] - axis.at[k]), axis.way);
        let (along, square) = self.stands(axis);
        if self.kind == "plane" { square } else { self.round() && along && off.iter().map(|x| x * x).sum::<f64>().sqrt() < 1e-3 }
    }
}

/// A place along an axis, at the point q, or a turn about it.
fn axis(i: usize, q: V) -> Row {
    let mut r = [0.; 6];
    if i < 3 {
        let mut n = [0.; 3];
        n[i] = 1.;
        return held(n, q);
    }
    r[i] = 1.;
    r
}

/// Where the places of a frame are told: at its first axis or point, since a part that can still turn does so about that one.
fn origin(frame: &[&Feature]) -> V {
    frame.iter().find(|f| ["hole", "pin", "point"].contains(&f.kind.as_str())).map_or([0.; 3], |f| f.at)
}

/// The frame that holds what is asked: only of features that mate if that can be, of as few as can be, and of the steadiest first.
fn choose(all: &[Feature], locks: &[usize]) -> Option<Vec<usize>> {
    let mut best: Option<((usize, usize), Vec<f64>, Vec<usize>)> = None;
    let n = all.len();
    let mut tries: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    for size in 1..=3 {
        let mut longer = vec![];
        for t in &tries {
            let mut base = vec![];
            if t.iter().any(|i| add(&mut base, &all[*i].rows()) == 0) {
                continue;
            }
            let at = origin(&t.iter().map(|i| &all[*i]).collect::<Vec<_>>());
            if locks.iter().all(|l| within(&base, &axis(*l, at))) {
                let key = (t.iter().filter(|i| !all[**i].mates).count(), size);
                let spans: Vec<f64> = t.iter().map(|i| all[*i].span).collect();
                // A longer span first: of two frames of one key the one that is larger at the first difference.
                let better = best.as_ref().is_none_or(|b| key < b.0 || key == b.0 && spans.partial_cmp(&b.1) == Some(std::cmp::Ordering::Greater));
                if better {
                    best = Some((key, spans, t.clone()));
                }
            } else {
                longer.extend((0..n).filter(|i| !t.contains(i)).map(|i| { let mut l = t.clone(); l.push(i); l }));
            }
        }
        tries = longer;
    }
    best.map(|b| b.2)
}

fn told(base: &[Row], at: V) -> String {
    let free: Vec<&str> = (0..6).filter(|i| !within(base, &axis(*i, at))).map(|i| FREE[i]).collect();
    if free.is_empty() { "nothing is free".into() } else { format!("free or held only in part: {}", free.join(" ")) }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "datums")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Datums {title}").trim_end().to_string());
    let mut all: Vec<Feature> = vec![];
    for g in b.many("feature") {
        let (name, m) = named(&g, &["kind", "direction", "at", "span", "mates", "tolerance"])?;
        if all.iter().any(|f| f.name == name) {
            return Err(format!("line {}: the feature \"{name}\" is there twice.", g.0));
        }
        let kind = need(&m, "kind", &g)?.1.to_lowercase();
        if !["plane", "slot", "hole", "pin", "point"].contains(&kind.as_str()) {
            return Err(format!("line {}: the kind of a feature is plane, slot, hole, pin or point.", g.0));
        }
        let way = if kind == "point" { [0., 0., 1.] } else { unit(three("direction", g.0, &need(&m, "direction", &g)?.1)?).ok_or_else(|| format!("line {}: the direction is 0 0 0.", g.0))? };
        let at = three("at", g.0, &need(&m, "at", &g)?.1)?;
        let tolerance = if m.contains_key("tolerance") { Some(get_pos(&m, "tolerance", &g, Kind::LENGTH)? * 1e3) } else { None };
        all.push(Feature { span: get_pos(&m, "span", &g, Kind::LENGTH)? * 1e3, mates: yes("mates", need(&m, "mates", &g)?)?, name, kind, way, at, tolerance });
    }
    if all.is_empty() || all.len() > 20 {
        return Err("enter 1 to 20 features.".into());
    }
    let locks = b.once("locks")?;
    let callouts = b.many("callout");
    b.finish(KNOWN)?;
    if locks.is_none() && callouts.is_empty() {
        return Err("enter locks, to choose a frame, or a callout to review.".into());
    }
    if let Some(g) = locks {
        let want = g.1.split_whitespace().map(|w| FREE.iter().position(|f| *f == w).ok_or_else(|| format!("line {}: locks are of x y z rx ry rz, not \"{w}\".", g.0))).collect::<Result<Vec<usize>, String>>()?;
        if want.is_empty() {
            return Err(format!("line {}: say what the frame has to hold.", g.0));
        }
        let name = "a datum frame that holds what is asked";
        match choose(&all, &want) {
            None => j.checks.push(fail(name, format!("no three of these features hold {}.", g.1))),
            Some(c) => {
                let mut base = vec![];
                for (n, i) in c.iter().enumerate() {
                    let f = &all[*i];
                    let adds = add(&mut base, &f.rows());
                    let control = match (n, f.kind.as_str()) { (0, "plane") => "a flatness", (0, "slot" | "point") => "a form or size tolerance", (0, _) => "a cylindricity or its size at RFS", (_, "plane") => "an orientation to the datums before it", _ => "a position to the datums before it" };
                    j.lines.push(format!("{}. {} ({}): adds {adds}, {}; give it {control}", n + 1, f.name, f.kind, if f.mates { "it mates" } else { "it does not mate" }));
                }
                j.value("movements held", base.len() as f64, "");
                let frame = c.iter().map(|i| all[*i].name.as_str()).collect::<Vec<_>>().join(" | ");
                let at = origin(&c.iter().map(|i| &all[*i]).collect::<Vec<_>>());
                j.checks.push(if c.iter().all(|i| all[*i].mates) { pass(name, format!("{frame}; {}", told(&base, at))) } else { Check::not_checked(name, format!("{frame} holds it, but not only with features that mate: the part would be measured from where it does not sit.")) });
            }
        }
    }
    let mut names: Vec<String> = vec![];
    for g in callouts {
        let (name, m) = named(&g, &["kind", "zone", "modifier", "of", "datums"])?;
        if names.contains(&name) {
            return Err(format!("line {}: the callout \"{name}\" is there twice.", g.0));
        }
        let find = |n: &str| all.iter().find(|f| f.name == n);
        let kind = need(&m, "kind", &g)?.1.to_lowercase();
        let zone = get_pos(&m, "zone", &g, Kind::LENGTH)? * 1e3;
        let of = &need(&m, "of", &g)?.1;
        let of = find(of).ok_or_else(|| format!("line {}: there is no feature \"{of}\".", g.0))?;
        let datums = m.get("datums").map(|d| crate::more_a::names_cell(&d.1)).unwrap_or_default();
        let place = ["position", "profile"].contains(&kind.as_str());
        let turn = ["parallelism", "perpendicularity", "angularity"].contains(&kind.as_str());
        let form = ["flatness", "straightness", "circularity", "cylindricity"].contains(&kind.as_str());
        let run_out = ["circular runout", "total runout"].contains(&kind.as_str());
        if !(place || turn || form || run_out) {
            return Err(format!("line {}: the kind \"{kind}\" is not known.", g.0));
        }
        let mut wrong: Vec<String> = vec![];
        let mut open: Vec<String> = vec![];
        if kind == "position" && !of.sized() {
            wrong.push(format!("a position is for a feature of size, and {} is a {}", of.name, of.kind));
        }
        if kind == "flatness" && of.kind != "plane" || ["circularity", "cylindricity"].contains(&kind.as_str()) && !["hole", "pin"].contains(&of.kind.as_str()) {
            wrong.push(format!("{kind} does not go with a {}", of.kind));
        }
        match m.get("modifier").map(|x| x.1.as_str()) {
            None | Some("RFS") => {}
            Some("MMC" | "LMC") => {
                if !of.sized() || !(kind == "position" || turn || kind == "straightness") {
                    wrong.push(format!("a material modifier needs a feature of size and a tolerance of its axis or middle plane, not {kind} of a {}", of.kind));
                }
            }
            Some(o) => return Err(format!("line {}: the modifier is MMC, LMC or RFS, not \"{o}\".", g.0)),
        }
        if form && !datums.is_empty() {
            wrong.push(format!("{kind} takes no datum"));
        }
        // A profile with no datum holds the form alone.
        if !form && kind != "profile" && datums.is_empty() {
            wrong.push(format!("{kind} names no datum"));
        }
        if datums.len() > 3 {
            wrong.push("a frame has three datums at most".into());
        }
        let mut base = vec![];
        for d in &datums {
            let Some(f) = find(d) else {
                wrong.push(format!("the datum {d} is on no feature"));
                continue;
            };
            if f.name == of.name {
                wrong.push(format!("{d} is toleranced to itself"));
            }
            if add(&mut base, &f.rows()) == 0 {
                wrong.push(format!("{d} adds nothing to the datums before it"));
            }
            match f.tolerance {
                None => open.push(format!("{d} has no tolerance of its own")),
                Some(t) if t > zone => wrong.push(format!("{d} is held to {} mm only, looser than the {} mm that rest on it", number(t), number(zone))),
                _ => {}
            }
        }
        if run_out && !datums.is_empty() {
            match datums.iter().filter_map(|d| find(d)).find(|f| f.round()) {
                None => wrong.push("runout goes about an axis, and no datum is one".into()),
                Some(a) if !of.turns_about(a) => wrong.push(format!("{} neither goes round the axis of {} nor stands square to it", of.name, a.name)),
                _ => {}
            }
        }
        if let (true, true, Some(d)) = (turn, wrong.is_empty(), datums.first().and_then(|d| find(d))) {
            let (along, square) = of.stands(d);
            if of.kind == "point" || d.kind == "point" {
                wrong.push("a point has no direction".into());
            } else if kind == "parallelism" && !along || kind == "perpendicularity" && !square {
                wrong.push(format!("{} does not stand {} to {} as the two are entered", of.name, if kind == "parallelism" { "parallel" } else { "square" }, d.name));
            }
        }
        if place && !datums.is_empty() && wrong.is_empty() {
            let rows = of.rows();
            let loose = rows.iter().filter(|r| !within(&base, r)).count();
            if loose > 0 {
                wrong.push(format!("the datums do not fix the place of {}: {}", of.name, told(&base, origin(&datums.iter().filter_map(|d| find(d)).collect::<Vec<_>>()))));
            }
        }
        let label = format!("{name}, datums and callout");
        j.checks.push(if !wrong.is_empty() {
            fail(label, wrong.join("; "))
        } else if !open.is_empty() {
            Check::not_checked(label, open.join("; "))
        } else {
            pass(label, format!("{kind} {} mm of {}{}", number(zone), of.name, if datums.is_empty() { String::new() } else { format!(" to {}", datums.join(" | ")) }))
        });
        names.push(name);
    }
    j.notes.push("Whether the features listed as mating are the ones that do, whether a gauge reaches them, and how the part bends when it is clamped, is for a person to judge.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("datums", argv, run)
}
