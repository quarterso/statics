//! Rows 32, 33, 35 and 36: form, orientation, profile and runout tolerances, from the callout to the measured points:
//! `statics geometric FILE.geometric [--json]`.
//!
//! ```text
//! statics geometric 1
//! tolerance = T1: kind flatness, zone 0.05 mm, size tolerance 0.2 mm
//! tolerance = T2: kind perpendicularity, zone 0.1 mm, datum A
//! tolerance = T3: kind profile of a surface, zone 0.2 mm, outside 0.1 mm, datum A+B+C
//! tolerance = T4: kind circular runout, zone 0.03 mm, datum A
//! points = T1: 0 0 0.01, 50 0 0.02, 0 50 0.00, 50 50 0.03       x y z in mm
//! deviations = T3: 0.02, -0.05, 0.08                            along the normal, + out of the material, in mm
//! readings = T4: 0.00 0.01 0.02 0.01, 0.01 0.02 0.02 0.00       one circle after another, in mm
//! direction = T2: 0 0 1                                         the normal of the datum plane, or the datum axis
//! end of the tolerances
//! ```
//! Kinds: straightness of a line (points in one plane: along, height), straightness of an axis is not worked; flatness; circularity (points x y of one cut); cylindricity (points x y z, axis near z);
//! parallelism, perpendicularity and angularity of a flat face to a datum plane (points x y z; angularity takes `angle 30 deg`), perpendicularity of an axis (`of axis`, points of
//! the axis); profile of a line and of a surface (deviations from the nominal, measured in the datum frame); circular and total runout (readings of an indicator while the part turns about the datum axis).
//! The zone of straightness, flatness, circularity, parallelism and perpendicularity is the least one for the points, found among every zone that can be the least; that of
//! cylindricity and angularity is searched, and a zone over the limit there is Not checked unless a lower bound is over it too. The rules on datums are those of ASME Y14.5 as taught; the standard is sold and was not opened.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::job::{self, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::{degrees, fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics geometric 1";
pub const END: &str = "end of the tolerances";
const KNOWN: &str = "title, tolerance, points, deviations, readings, direction";
const MOST: usize = 40;

type V = [f64; 3];
type P = [f64; 2];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> Option<V> {
    let l = dot(a, a).sqrt();
    (l > 1e-12).then(|| a.map(|x| x / l))
}
fn spread(v: impl Iterator<Item = f64>) -> f64 {
    let (lo, hi) = v.fold((f64::MAX, f64::MIN), |m, x| (m.0.min(x), m.1.max(x)));
    hi - lo
}

/// Two lines that hold all points: the least is along a line through two of them.
pub fn width_2d(p: &[P]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for i in 0..p.len() {
        for k in i + 1..p.len() {
            let d = [p[k][0] - p[i][0], p[k][1] - p[i][1]];
            let l = d[0].hypot(d[1]);
            if l > 1e-12 {
                let w = spread(p.iter().map(|q| (q[0] * d[1] - q[1] * d[0]) / l));
                best = Some(best.map_or(w, |b| b.min(w)));
            }
        }
    }
    best
}

/// Two planes that hold all points: the least lies on three points and one, or on two and two.
pub fn width_3d(p: &[V]) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut one = |n: V| {
        if let Some(n) = unit(n) {
            let w = spread(p.iter().map(|q| dot(*q, n)));
            best = Some(best.map_or(w, |b: f64| b.min(w)));
        }
    };
    let mut lines = vec![];
    for i in 0..p.len() {
        for k in i + 1..p.len() {
            if let Some(d) = unit(sub(p[k], p[i])) {
                lines.push(d);
            }
        }
    }
    // Every plane of three points has two of these lines, so both sorts are among the pairs.
    for i in 0..lines.len() {
        for k in i + 1..lines.len() {
            one(cross(lines[i], lines[k]));
        }
    }
    best
}

/// Two circles about one centre that hold all points: the least has four points on it, three and one or two and two.
pub fn ring(p: &[P]) -> Option<f64> {
    ring_at(p).map(|r| r.0)
}

/// The room between the two circles, and their centre.
fn ring_at(p: &[P]) -> Option<(f64, P)> {
    let mut best: Option<(f64, P)> = None;
    let mut one = |c: P| {
        let w = spread(p.iter().map(|q| (q[0] - c[0]).hypot(q[1] - c[1])));
        if best.is_none_or(|b| w < b.0) {
            best = Some((w, c));
        }
    };
    // The line of the points that are as far from i as from k: a x + b y = c.
    let mut middle = vec![];
    for i in 0..p.len() {
        for k in i + 1..p.len() {
            let (a, b) = (2. * (p[k][0] - p[i][0]), 2. * (p[k][1] - p[i][1]));
            middle.push([a, b, p[k][0].powi(2) + p[k][1].powi(2) - p[i][0].powi(2) - p[i][1].powi(2)]);
        }
    }
    for i in 0..middle.len() {
        for k in i + 1..middle.len() {
            let (m, n) = (middle[i], middle[k]);
            let det = m[0] * n[1] - m[1] * n[0];
            if det.abs() > 1e-9 * m[0].hypot(m[1]) * n[0].hypot(n[1]) {
                one([(m[2] * n[1] - m[1] * n[2]) / det, (m[0] * n[2] - m[2] * n[0]) / det]);
            }
        }
    }
    best
}

/// The largest part of the circle, in degrees, on which there is no point, seen from this centre.
fn empty_arc(p: &[P], c: P) -> f64 {
    let mut a: Vec<f64> = p.iter().map(|q| (q[1] - c[1]).atan2(q[0] - c[0]).to_degrees()).collect();
    a.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (a.first().copied(), a.last().copied()) else { return 360. };
    a.windows(2).map(|w| w[1] - w[0]).fold(first + 360. - last, f64::max)
}

/// The least circle around the points: its diameter.
pub fn around(p: &[P]) -> f64 {
    let holds = |c: P, r: f64| p.iter().all(|q| (q[0] - c[0]).hypot(q[1] - c[1]) <= r * (1. + 1e-9) + 1e-12);
    let mut best = f64::MAX;
    for i in 0..p.len() {
        for k in i..p.len() {
            let c = [(p[i][0] + p[k][0]) / 2., (p[i][1] + p[k][1]) / 2.];
            let r = (p[i][0] - c[0]).hypot(p[i][1] - c[1]);
            if r < best && holds(c, r) {
                best = r;
            }
            for m in k + 1..p.len() {
                let (a, b) = ([p[k][0] - p[i][0], p[k][1] - p[i][1]], [p[m][0] - p[i][0], p[m][1] - p[i][1]]);
                let det = 2. * (a[0] * b[1] - a[1] * b[0]);
                if det.abs() < 1e-15 {
                    continue;
                }
                let (u, v) = (a[0] * a[0] + a[1] * a[1], b[0] * b[0] + b[1] * b[1]);
                let d = [(b[1] * u - a[1] * v) / det, (a[0] * v - b[0] * u) / det];
                let (c, r) = ([p[i][0] + d[0], p[i][1] + d[1]], d[0].hypot(d[1]));
                if r < best && holds(c, r) {
                    best = r;
                }
            }
        }
    }
    2. * best
}

/// The least number of a function of an angle that changes by no more than `steep` for each radian: what was found, and what it cannot be under.
fn least(f: impl Fn(f64) -> f64, steep: f64, fine: f64) -> (f64, f64) {
    let n = 360;
    let step = 2. * PI / n as f64;
    // Middle of each piece, its half width, and the value there.
    let mut pieces: Vec<(f64, f64, f64)> = (0..n).map(|i| { let a = (i as f64 + 0.5) * step; (a, step / 2., f(a)) }).collect();
    let mut best = pieces.iter().fold(f64::MAX, |m, p| m.min(p.2));
    for _ in 0..40 {
        pieces.retain(|p| p.2 - steep * p.1 < best);
        let low = pieces.iter().fold(best, |m, p| m.min(p.2 - steep * p.1));
        if best - low < fine || pieces.len() > 20_000 {
            return (best, low);
        }
        pieces = pieces.iter().flat_map(|p| [p.0 - p.1 / 2., p.0 + p.1 / 2.].map(|a| (a, p.1 / 2., f(a)))).collect();
        best = pieces.iter().fold(best, |m, p| m.min(p.2));
    }
    let low = pieces.iter().fold(best, |m, p| m.min(p.2 - steep * p.1));
    (best, low)
}

/// How far the points reach to the side of a line along their longest way: near 0 when they lie along one line.
fn aside(p: &[V]) -> f64 {
    let mut long = (0., [0.; 3]);
    for a in p {
        for b in p {
            let d = sub(*b, *a);
            let l = dot(d, d).sqrt();
            if l > long.0 {
                long = (l, d.map(|x| x / l));
            }
        }
    }
    p.iter().map(|q| { let c = cross(sub(*q, p[0]), long.1); dot(c, c).sqrt() }).fold(0., f64::max)
}

/// Two cylinders about one axis near z: a search for the place and the lean of the axis. An upper bound, and the lean against z.
fn cylinders(p: &[V]) -> (f64, f64) {
    let n = p.len() as f64;
    let mid = [0, 1, 2].map(|k| p.iter().map(|q| q[k]).sum::<f64>() / n);
    let long = spread(p.iter().map(|q| q[2])).max(1e-9);
    let size = spread(p.iter().map(|q| q[0]));
    let zone = |x: &[f64; 4]| {
        let way = unit([x[2] / long, x[3] / long, 1.]).unwrap_or([0., 0., 1.]);
        spread(p.iter().map(|q| { let c = cross(sub(*q, [mid[0] + x[0], mid[1] + x[1], mid[2]]), way); dot(c, c).sqrt() }))
    };
    let mut x = [0.; 4];
    let mut best = zone(&x);
    let mut step = size / 20.;
    // Along each of 40 directions of the four numbers, with the step made smaller when none helps.
    let mut ways: Vec<[f64; 4]> = vec![];
    for a in -1..=1i32 { for b in -1..=1i32 { for c in -1..=1i32 { for d in -1..=1i32 {
        if (a, b, c, d) != (0, 0, 0, 0) { ways.push([a, b, c, d].map(f64::from)) }
    } } } }
    while step > size * 1e-9 {
        let mut better = false;
        for w in &ways {
            let y = [0, 1, 2, 3].map(|k| x[k] + step * w[k]);
            let z = zone(&y);
            if z < best {
                (x, best, better) = (y, z, true);
            }
        }
        if !better {
            step /= 2.;
        }
    }
    (best, x[2].hypot(x[3]) / long)
}

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Never,
    Always,
    May,
}

struct Kinds {
    name: &'static str,
    datum: Need,
    /// It has to be under the tolerance of the size of the feature.
    inside_size: bool,
}

const KINDS: [Kinds; 11] = [
    Kinds { name: "straightness", datum: Need::Never, inside_size: true },
    Kinds { name: "flatness", datum: Need::Never, inside_size: true },
    Kinds { name: "circularity", datum: Need::Never, inside_size: true },
    Kinds { name: "cylindricity", datum: Need::Never, inside_size: true },
    Kinds { name: "parallelism", datum: Need::Always, inside_size: true },
    Kinds { name: "perpendicularity", datum: Need::Always, inside_size: false },
    Kinds { name: "angularity", datum: Need::Always, inside_size: false },
    Kinds { name: "profile of a line", datum: Need::May, inside_size: false },
    Kinds { name: "profile of a surface", datum: Need::May, inside_size: false },
    Kinds { name: "circular runout", datum: Need::Always, inside_size: false },
    Kinds { name: "total runout", datum: Need::Always, inside_size: false },
];

const ANGLE: &str = "angularity, and only angularity, takes an angle";

fn wrong_datums(kind: &Kinds, datum: &[String]) -> Vec<String> {
    let mut wrong: Vec<String> = vec![];
    match kind.datum {
        Need::Never if !datum.is_empty() => wrong.push(format!("{} is a form of the feature alone and takes no datum", kind.name)),
        Need::Always if datum.is_empty() => wrong.push(format!("{} has to name a datum", kind.name)),
        _ => {}
    }
    if datum.iter().enumerate().any(|(i, d)| datum[..i].contains(d)) {
        wrong.push("a datum is named twice".into());
    }
    wrong
}

/// What is wrong with a callout of this kind, whatever feature it stands on. None for a kind that is not known here.
pub fn rules(said: &str, datum: &[String], angle: bool) -> Option<Vec<String>> {
    let kind = KINDS.iter().find(|k| k.name == said)?;
    let mut wrong = wrong_datums(kind, datum);
    if angle != (said == "angularity") {
        wrong.push(ANGLE.into());
    }
    Some(wrong)
}

/// "NAME: rest" of the lines of one key, by name.
fn by_name(b: &mut Book, key: &str) -> Result<Vec<(String, Got)>, String> {
    let mut out: Vec<(String, Got)> = vec![];
    for g in b.many(key) {
        let (n, v) = g.1.split_once(':').ok_or_else(|| format!("line {}: {key} is a name, a colon, and numbers.", g.0))?;
        let n = n.trim().to_string();
        if out.iter().any(|o| o.0 == n) {
            return Err(format!("line {}: {key} of {n} is there twice.", g.0));
        }
        out.push((n, (g.0, v.trim().to_string())));
    }
    Ok(out)
}

/// Groups of numbers, divided by commas, the numbers of a group by spaces.
fn groups(what: &str, g: &Got) -> Result<Vec<Vec<f64>>, String> {
    g.1.split(',').map(|s| s.split_whitespace().map(|w| bare(what, g.0, w)).collect::<Result<Vec<f64>, String>>()).collect()
}

/// The least zone over the limit fails; one that was only searched fails when what it cannot be under is over the limit.
fn judge(j: &mut Job, name: &str, found: f64, low: f64, zone: f64, says: &str) {
    j.value(format!("{name}, actual zone"), found, "mm");
    let label = format!("{name}, measured");
    if found > zone * (1. + 1e-9) && low <= zone {
        j.checks.push(Check::not_checked(label, format!("the best zone found is {} mm against {} mm, and a smaller one is not ruled out.", number(found), number(zone))));
    } else {
        j.checks.push(Check::at_most(label, found, zone * (1. + 1e-9), "mm", format!("{says}: {} mm against {} mm", number(found), number(zone))));
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "geometric tolerance")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Geometric tolerances {title}").trim_end().to_string());
    let (points, deviations, readings, directions) = (by_name(&mut b, "points")?, by_name(&mut b, "deviations")?, by_name(&mut b, "readings")?, by_name(&mut b, "direction")?);
    let mut names: Vec<String> = vec![];
    for g in b.many("tolerance") {
        let (name, m) = named(&g, &["kind", "zone", "datum", "size tolerance", "outside", "angle", "of"])?;
        if names.contains(&name) {
            return Err(format!("line {}: \"{name}\" is there twice.", g.0));
        }
        names.push(name.clone());
        let said = need(&m, "kind", &g)?.1.to_lowercase();
        let Some(kind) = KINDS.iter().find(|k| k.name == said) else { return Err(format!("line {}: the kind \"{said}\" is not known: {}.", g.0, KINDS.iter().map(|k| k.name).collect::<Vec<_>>().join(", "))) };
        let mm = |k: &str| get_pos(&m, k, &g, Kind::LENGTH).map(|v| v * 1e3);
        let zone = mm("zone")?;
        let datum: Vec<String> = m.get("datum").map(|d| crate::more_a::names_cell(&d.1)).unwrap_or_default();
        let of_axis = match m.get("of").map(|o| o.1.as_str()) {
            None => false,
            Some("axis") if said == "perpendicularity" => true,
            Some(o) => return Err(format!("line {}: \"of {o}\" is not worked here: only the perpendicularity of an axis.", g.0)),
        };
        // The callout itself.
        let label = format!("{name}, callout");
        let mut wrong = wrong_datums(kind, &datum);
        let size = if m.contains_key("size tolerance") { Some(mm("size tolerance")?) } else { None };
        if kind.inside_size && size.is_some_and(|s| zone >= s) {
            wrong.push(format!("the size already holds the form within {} mm, so a zone of {} mm adds nothing", number(size.unwrap_or(0.)), number(zone)));
        }
        let outside = if m.contains_key("outside") { Some(crate::roundout::get(&m, "outside", &g, Kind::LENGTH)? * 1e3) } else { None };
        if outside.is_some() && !said.starts_with("profile") {
            wrong.push("only a profile divides its zone inside and outside".into());
        }
        if outside.is_some_and(|o| o < 0. || o > zone) {
            wrong.push("the part of the zone outside is from 0 to the whole zone".into());
        }
        if m.contains_key("angle") != (said == "angularity") {
            wrong.push(ANGLE.into());
        }
        let bad = !wrong.is_empty();
        j.checks.push(if bad { fail(label, wrong.join("; ")) } else { pass(label, format!("{said} {} mm{}", number(zone), if datum.is_empty() { String::new() } else { format!(" to {}", datum.join(", ")) })) });
        let label = format!("{name}, measured");
        if bad {
            j.checks.push(Check::not_checked(label, "the callout is wrong, so nothing is held against it."));
            continue;
        }
        let of = |all: &[(String, Got)]| all.iter().find(|p| p.0 == name).map(|p| p.1.clone());
        if said.starts_with("profile") {
            let Some(d) = of(&deviations) else {
                j.checks.push(Check::not_checked(label, "no deviations were entered."));
                continue;
            };
            let d: Vec<f64> = groups("deviation", &d)?.into_iter().flatten().collect();
            if d.len() < 3 {
                return Err(format!("line {}: a profile needs three deviations or more.", g.0));
            }
            let out = outside.unwrap_or(zone / 2.);
            let (hi, lo) = d.iter().fold((0f64, 0f64), |m, v| (m.0.max(*v), m.1.min(*v)));
            // The number that a report gives: the zone, divided in the same way, that would just hold every point.
            let mut actual = 0f64;
            for (dev, room) in [(hi, out), (-lo, zone - out)] {
                if dev > 0. {
                    actual = if room > 0. { actual.max(dev / room * zone) } else { f64::INFINITY };
                }
            }
            if !actual.is_finite() || actual > zone * (1. + 1e-9) {
                // With no datum the points may still be moved to a better place.
                if datum.is_empty() {
                    j.checks.push(Check::not_checked(label, "the points leave the zone where they are, and with no datum they may be moved: fit them first, and enter the deviations after the fit."));
                } else {
                    j.checks.push(fail(label, format!("deviations from {} to {} mm, and the zone goes from {} to {} mm", number(lo), number(hi), number(out - zone), number(out))));
                }
            } else {
                j.value(format!("{name}, actual zone"), actual, "mm");
                j.checks.push(Check::with_margin(label, zone - actual, zone, "mm", format!("deviations from {} to {} mm are in the zone from {} to {} mm", number(lo), number(hi), number(out - zone), number(out))));
            }
            continue;
        }
        if said.ends_with("runout") {
            let Some(r) = of(&readings) else {
                j.checks.push(Check::not_checked(label, "no readings were entered."));
                continue;
            };
            let r = groups("reading", &r)?;
            if r.iter().any(|c| c.len() < 4) {
                return Err(format!("line {}: a circle of {name} has fewer than four readings.", g.0));
            }
            if said == "total runout" && r.len() < 2 {
                return Err(format!("line {}: total runout goes over the whole surface: enter two circles or more.", g.0));
            }
            let each: Vec<f64> = r.iter().map(|c| spread(c.iter().copied())).collect();
            j.lines.push(format!("{name}: movement on each circle {} mm", each.iter().map(|v| number(*v)).collect::<Vec<_>>().join(", ")));
            let found = if said == "total runout" { spread(r.iter().flatten().copied()) } else { each.iter().copied().fold(0., f64::max) };
            judge(&mut j, &name, found, found, zone, "full movement of the indicator");
            continue;
        }
        let Some(p) = of(&points) else {
            j.checks.push(Check::not_checked(label, "no points were entered."));
            continue;
        };
        let line = p.0;
        let p = groups("point", &p)?;
        let flat = ["straightness", "circularity"].contains(&said.as_str());
        let (wide, few) = (if flat { 2 } else { 3 }, match said.as_str() { "straightness" => 3, "cylindricity" => 8, _ if of_axis => 2, _ => 4 });
        if p.iter().any(|q| q.len() != wide) {
            return Err(format!("line {line}: each point of {name} is {wide} numbers."));
        }
        if p.len() < few || p.len() > MOST {
            return Err(format!("line {line}: {name} has {} points. {few} to {MOST} are taken.", p.len()));
        }
        let two: Vec<P> = p.iter().map(|q| [q[0], q[1]]).collect();
        let three: Vec<V> = if flat { vec![] } else { p.iter().map(|q| [q[0], q[1], q[2]]).collect() };
        // The datum looks along z after this turn.
        let turned = |need: &str| -> Result<Vec<V>, String> {
            let d = directions.iter().find(|d| d.0 == name).ok_or_else(|| format!("line {}: enter direction = {name}: X Y Z, the {need}.", g.0))?;
            let n = groups("direction", &d.1)?.concat();
            let n = <[f64; 3]>::try_from(n).ok().and_then(unit).ok_or_else(|| format!("line {}: a direction is three numbers, not all 0.", d.1.0))?;
            let u = unit(cross(n, if n[0].abs() < 0.7 { [1., 0., 0.] } else { [0., 1., 0.] })).unwrap_or([1., 0., 0.]);
            let w = cross(n, u);
            Ok(three.iter().map(|q| [dot(*q, u), dot(*q, w), dot(*q, n)]).collect())
        };
        // A zone that may turn goes along with a single line of points, however far that line leans.
        if ["flatness", "perpendicularity", "angularity"].contains(&said.as_str()) && !of_axis && aside(&three) <= 10. * zone {
            j.checks.push(Check::not_checked(label, "the points lie along one line, which does not say how the face stands. Measure over the whole face."));
            continue;
        }
        // Points at one height tell where the axis is, and not how it stands.
        if of_axis && spread(turned("normal of the datum plane")?.iter().map(|q| q[2])) <= 10. * zone {
            j.checks.push(Check::not_checked(label, "the points of the axis are all at about one height, which does not say how it stands. Measure it over its length."));
            continue;
        }
        let none = || format!("line {line}: the points of {name} lie on one spot or line, so they say nothing.");
        let (found, low, says) = match said.as_str() {
            "straightness" => { let w = width_2d(&two).ok_or_else(none)?; (w, w, "two lines") }
            "flatness" => { let w = width_3d(&three).ok_or_else(none)?; (w, w, "two planes") }
            "circularity" => { let w = ring(&two).ok_or_else(none)?; (w, w, "two circles about one centre") }
            "cylindricity" => {
                // Points at one height are held by the cut of the cylinders there: circles, but for a lean of the axis: the one that was
                // found, and what the zone leaves over the length. It counts squared.
                let long = spread(three.iter().map(|q| q[2]));
                let size = spread(three.iter().map(|q| q[0])).max(spread(three.iter().map(|q| q[1])));
                if long <= 1e-3 * size {
                    return Err(format!("line {line}: the points of {name} are all at one height: that is circularity."));
                }
                let (found, lean) = cylinders(&three);
                let slack = size * (lean + 4. * found.max(zone) / long).powi(2);
                let low = three.iter().map(|a| three.iter().filter(|q| (q[2] - a[2]).abs() < 1e-6).map(|q| [q[0], q[1]]).collect::<Vec<P>>()).filter(|c| c.len() > 3).filter_map(|c| ring(&c)).fold(0., f64::max);
                (found, low - slack, "two cylinders about one axis")
            }
            "parallelism" => { let w = spread(turned("normal of the datum plane")?.iter().map(|q| q[2])); (w, w, "two planes along the datum") }
            "perpendicularity" if of_axis => { let w = around(&turned("normal of the datum plane")?.iter().map(|q| [q[0], q[1]]).collect::<Vec<P>>()); (w, w, "a cylinder square to the datum") }
            "perpendicularity" => { let w = width_2d(&turned("normal of the datum plane")?.iter().map(|q| [q[0], q[1]]).collect::<Vec<P>>()).ok_or_else(none)?; (w, w, "two planes square to the datum") }
            _ => {
                let a = need(&m, "angle", &g)?;
                let a = degrees("angle", a.0, &a.1)?;
                if !(a > 0. && a < 90.) {
                    return Err(format!("line {}: the angle is between 0 and 90 deg; 0 is parallelism and 90 perpendicularity.", g.0));
                }
                let q = turned("normal of the datum plane")?;
                let (s, c) = a.to_radians().sin_cos();
                // The normal of the zone leans by the angle and may go round the datum.
                let f = |t: f64| spread(q.iter().map(|q| s * (t.cos() * q[0] + t.sin() * q[1]) + c * q[2]));
                let across = q.iter().flat_map(|x| q.iter().map(move |y| (x[0] - y[0]).hypot(x[1] - y[1]))).fold(0., f64::max);
                let (best, low) = least(f, s * across, 1e-7);
                (best, low, "two planes at the angle to the datum")
            }
        };
        // One spot measured twice is one point, also when the machine gives it a hair beside the first: with fewer points than the form
        // needs, a zone of nearly 0 is always found. Points closer than the zone are one place.
        let mut apart: Vec<&Vec<f64>> = vec![];
        for q in &p {
            if apart.len() < few && apart.iter().all(|a| a.iter().zip(q.iter()).map(|(x, y)| (x - y) * (x - y)).sum::<f64>().sqrt() > zone) {
                apart.push(q);
            }
        }
        if apart.len() < few && low <= zone {
            j.checks.push(Check::not_checked(label, format!("only {} of its {} points are at different places, farther from each other than the zone, and {few} are needed. Measure at more places.", apart.len(), p.len())));
            continue;
        }
        // A short arc is close to round about some centre, whatever the rest of the circle is.
        if ["circularity", "cylindricity"].contains(&said.as_str()) && low <= zone && ring_at(&two).is_some_and(|r| empty_arc(&two, r.1) > 181.) {
            j.checks.push(Check::not_checked(label, "the points stand on less than half of the circle, which does not say how round it is. Measure all round."));
            continue;
        }
        judge(&mut j, &name, found, low, zone, says);
    }
    let all = [&points, &deviations, &readings, &directions];
    if let Some(p) = all.iter().flat_map(|l| l.iter()).find(|p| !names.contains(&p.0)) {
        return Err(format!("line {}: there is no tolerance named \"{}\".", p.1.0, p.0));
    }
    b.finish(KNOWN)?;
    if names.is_empty() {
        return Err("there is no tolerance.".into());
    }
    j.notes.push("The points stand for the whole surface: what lies between them, and the doubt of the measuring machine, are not in the answer. Points on a datum feature have to be measured from the datum itself, and runout while the part turns about it.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("geometric", argv, run)
}
