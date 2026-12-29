//! Row 13: a welded frame from its centre lines: the length and the angles of every cut, the mass, the welds, and the bars to buy: `statics frame FILE.frame [--json]`.
//!
//! ```text
//! statics frame 1
//! density = 7850 kg/m3
//! stock length = 6 m
//! saw cut = 3 mm
//! profile = SQ40: width 40 mm, height 40 mm, wall 3 mm          no wall is a solid bar
//! profile = RT: shape round tube, width 42.4 mm, wall 2.6 mm   no wall is a round bar
//! profile = L50: shape angle, width 50 mm, height 50 mm, wall 5 mm
//! profile = U80: shape channel, width 45 mm, height 80 mm, web 6 mm, flange 8 mm
//! profile = I100: shape I, width 55 mm, height 100 mm, web 4.1 mm, flange 5.7 mm
//! node = A: 0 0 0                                               in mm
//! member = bottom: from A miter, to B miter, profile SQ40, up 0 0 1
//! end of the frame
//! ```
//! `up` is the way in which the height of the profile stands. An end is `miter` (two members of one node, both cut at half of the angle), `butt` (it stops at the face of a member that goes
//! through the node, or past it), `through` (it goes on to the far face of the member that butts against it, at a right angle) or `free` (cut square at the node).
//! The length that is sawn is that of the longest side. The mass takes the length along the centre line, which is right for a cut through a profile with two equal halves.
//! Rounds at the corners of a tube, and those inside a rolled profile, are not in the area.
//!
//! The centre line runs through the middle of the box around the profile. Looked at along the member from its start, with `up` upwards, an angle has its legs at the foot and at the right, and a channel has
//! its web at the right: `side` is the way of the member turned with `up`, and their backs stand against it. Nothing is butted against an open side of a profile: that needs a piece cut to fit.
//! A round tube that butts against a round one is coped: its length is the one of its longest point, and its mass takes the mean over the wall.

use std::collections::BTreeMap;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{self, need_pos, three, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::{fail, pass};

pub const HEADER: &str = "statics frame 1";
pub const END: &str = "end of the frame";
const KNOWN: &str = "title, density, stock length, saw cut, profile, node, member";

type V = [f64; 3];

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
    (l > 1e-9).then(|| a.map(|x| x / l))
}
/// What of a is square to t, as a direction.
fn square(a: V, t: V) -> Option<V> {
    let k = dot(a, t);
    unit(sub(a, t.map(|x| x * k)))
}

#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// A tube or a bar with four sides.
    Box,
    Round,
    Angle,
    Channel,
    I,
}

struct Profile {
    form: Form,
    width: f64,
    height: f64,
    area: f64,
    /// Of the inside of a tube.
    inner: f64,
    /// Along the side and along the height, from the middle of the box: the outline that is welded, and the middle of the material.
    outline: Vec<[f64; 2]>,
    middle: [f64; 2],
}

impl Profile {
    fn new(form: Form, w: f64, h: f64, wall: f64, web: f64, flange: f64) -> Profile {
        let (x, y) = (w / 2., h / 2.);
        let outline: Vec<[f64; 2]> = match form {
            Form::Box => vec![[-x, -y], [x, -y], [x, y], [-x, y]],
            Form::Round => (0..720).map(|k| { let a = f64::from(k) / 720. * std::f64::consts::TAU; [x * a.cos(), x * a.sin()] }).collect(),
            Form::Angle => vec![[-x, -y], [x, -y], [x, wall - y], [wall - x, wall - y], [wall - x, y], [-x, y]],
            Form::Channel => vec![[-x, -y], [x, -y], [x, flange - y], [web - x, flange - y], [web - x, y - flange], [x, y - flange], [x, y], [-x, y]],
            Form::I => {
                let t = web / 2.;
                vec![[-x, -y], [x, -y], [x, flange - y], [t, flange - y], [t, y - flange], [x, y - flange], [x, y], [-x, y], [-x, y - flange], [-t, y - flange], [-t, flange - y], [-x, flange - y]]
            }
        };
        let (mut area, mut mx, mut my) = (0.0f64, 0.0f64, 0.0f64);
        for (k, p) in outline.iter().enumerate() {
            let q = outline[(k + 1) % outline.len()];
            let c = p[0] * q[1] - q[0] * p[1];
            area += c / 2.;
            mx += (p[0] + q[0]) * c / 6.;
            my += (p[1] + q[1]) * c / 6.;
        }
        let middle = [mx / area, my / area];
        // A tube has a hole in its middle, which does not move the middle of the material. The area of a circle is not taken from its corners.
        let hollow = wall > 0. && (form == Form::Box || form == Form::Round);
        let inner = if hollow && form == Form::Round { x - wall } else { 0. };
        let area = match form {
            Form::Round => std::f64::consts::PI * (x * x - inner * inner),
            Form::Box if hollow => w * h - (w - 2. * wall) * (h - 2. * wall),
            _ => area,
        };
        Profile { form, width: w, height: h, area, inner, outline, middle }
    }

    /// Whether a flat side of the material closes the box in this direction, along the side and along the height.
    fn closed(&self, d: [f64; 2]) -> bool {
        match self.form {
            Form::Box => true,
            Form::Round => false,
            Form::Angle => d[0] < -0.5 || d[1] < -0.5,
            Form::Channel => d[0] < -0.5 || d[1].abs() > 0.5,
            Form::I => d[1].abs() > 0.5,
        }
    }

    /// How long the outline is where a plane cuts it that leans in the direction d: what runs along d is longer by 1 / sin.
    fn round(&self, d: [f64; 2], sin: f64) -> f64 {
        (0..self.outline.len()).map(|k| {
            let (p, q) = (self.outline[k], self.outline[(k + 1) % self.outline.len()]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let (along, across) = (e[0] * d[0] + e[1] * d[1], e[0] * d[1] - e[1] * d[0]);
            (along / sin).hypot(across)
        }).sum()
    }
}

/// A round tube (radius r, inside i) that ends on another round one of radius `big` whose axis it meets, at this angle between them: from the axis of the other one along its own, the least and the mean
/// over its wall, and the length of the edge outside.
fn cope(r: f64, i: f64, big: f64, sin: f64, cos: f64) -> (f64, f64, f64) {
    const N: usize = 1440;
    let reach = |r: f64, a: f64| ((big * big - (r * a.sin()).powi(2)).max(0.).sqrt() - r * a.cos() * cos) / sin;
    let turn = |k: usize| k as f64 / N as f64 * std::f64::consts::TAU;
    let least = (0..N).map(|k| reach(r, turn(k))).fold(f64::MAX, f64::min);
    // Rings of equal area.
    const RINGS: usize = 40;
    let mut mean = 0.0f64;
    for m in 0..RINGS {
        let at = (i * i + (r * r - i * i) * (m as f64 + 0.5) / RINGS as f64).sqrt();
        mean += (0..N).map(|k| reach(at, turn(k))).sum::<f64>() / (N * RINGS) as f64;
    }
    let place = |k: usize| { let a = turn(k); [r * a.cos(), r * a.sin(), reach(r, a)] };
    let edge = (0..N).map(|k| { let d = sub(place(k + 1), place(k)); dot(d, d).sqrt() }).sum();
    (least, mean, edge)
}

struct Member {
    name: String,
    ends: [(String, String); 2],
    at: [V; 2],
    profile: String,
    /// Along it, along its height, along its width.
    way: V,
    up: V,
    side: V,
    line: usize,
}

impl Member {
    /// How far its section reaches from its centre line in a direction square to it. None when that is neither along its height nor along its width.
    fn half(&self, d: V, p: &Profile) -> Option<f64> {
        if p.form == Form::Round {
            return Some(p.width / 2.);
        }
        if dot(d, self.up).abs() > 1. - 1e-6 { Some(p.height / 2.) } else if dot(d, self.side).abs() > 1. - 1e-6 { Some(p.width / 2.) } else { None }
    }

    /// A direction along its side and along its height.
    fn flat(&self, d: V) -> [f64; 2] {
        [dot(d, self.side), dot(d, self.up)]
    }
}

struct Cut {
    /// Added to the centre line, and to its longest side besides.
    centre: f64,
    long: f64,
    /// Degrees off square.
    angle: f64,
    weld: f64,
    /// To the side that is the longer one. 0 when the end is square.
    lean: V,
    /// What the length for the mass has more than the centre line, and what else is cut.
    more: f64,
    cope: String,
}

fn cut(all: &[Member], profiles: &BTreeMap<String, Profile>, m: &Member, end: usize) -> Result<Cut, String> {
    let (node, kind) = &m.ends[end];
    let me = &profiles[&m.profile];
    // Out of the member, through its end.
    let out = if end == 1 { m.way } else { m.way.map(|x| -x) };
    let here = m.at[end];
    let others: Vec<(&Member, usize)> = all.iter().filter(|o| o.name != m.name).flat_map(|o| (0..2).filter(move |e| o.ends[*e].0 == *node).map(move |e| (o, e))).collect();
    let bad = |why: &str| format!("line {}: {} at {node}: {why}", m.line, m.name);
    match kind.as_str() {
        "free" => Ok(Cut { centre: 0., long: 0., angle: 0., weld: 0., lean: [0.; 3], more: 0., cope: String::new() }),
        "miter" => {
            let mates: Vec<&(&Member, usize)> = others.iter().filter(|o| o.0.ends[o.1].1 == "miter").collect();
            let [(o, e)] = mates[..] else { return Err(bad("a miter needs one other member that is mitered there.")) };
            // Both looked at from the node into the member.
            let (a, b) = (out.map(|x| -x), if *e == 1 { o.way.map(|x| -x) } else { o.way });
            let half = dot(a, b).clamp(-1., 1.).acos() / 2.;
            let Some(plane) = square(b, a) else { return Err(bad("the two members lie on one line, so there is nothing to miter.")) };
            let mine = m.half(plane, me).ok_or_else(|| bad("the frame turns there about an edge of the profile. Set up to one of its sides."))?;
            let theirs = square(a, b).and_then(|p| o.half(p, &profiles[&o.profile])).ok_or_else(|| bad("the other member stands on its edge there."))?;
            if (mine - theirs).abs() > 1e-6 {
                return Err(bad(&format!("the two sides are {} and {} mm wide there, so a miter does not meet. Butt them.", number(2. * mine), number(2. * theirs))));
            }
            let their = &profiles[&o.profile];
            if (me.form == Form::Round) != (their.form == Form::Round) {
                return Err(bad("a round profile and one with sides do not meet in a miter."));
            }
            if [me.form, their.form].iter().any(|f| matches!(f, Form::Angle | Form::Channel | Form::I)) {
                // The plane of the cut is a mirror between the two: what stands on one side of it has to stand on the other.
                let n = unit(sub(a, b)).ok_or_else(|| bad("the two members run along each other."))?;
                let seen = |v: V| { let k = 2. * dot(v, n); [v[0] - k * n[0], v[1] - k * n[1], v[2] - k * n[2]] };
                let (side, up) = (dot(seen(m.side), o.side), dot(seen(m.up), o.up));
                let fits = match me.form { Form::Angle => side > 1. - 1e-6 && up > 1. - 1e-6, Form::Channel => side > 1. - 1e-6, _ => up.abs() > 1. - 1e-6 };
                if m.profile != o.profile || !fits {
                    return Err(bad("the two profiles are not the mirror image of each other there. Turn one with its up, or let it run the other way."));
                }
            }
            // The cut is longer than the side by the slant. One weld for two members: each has a half of it.
            let lean = plane.map(|x| -x);
            let k = m.flat(lean);
            Ok(Cut { centre: 0., long: mine / half.tan(), angle: 90. - half.to_degrees(), weld: me.round(k, half.sin()) / 2., lean, more: (me.middle[0] * k[0] + me.middle[1] * k[1]) / half.tan(), cope: String::new() })
        }
        "butt" | "through" => {
            // The one that runs on at the node: it says through there, or it passes the node between its own ends.
            let passes = |o: &Member| { let (p, l) = (sub(here, o.at[0]), dot(sub(o.at[1], o.at[0]), o.way)); let k = dot(p, o.way); let off = cross(p, o.way); dot(off, off).sqrt() < 1e-6 * l.max(1.) && k > 1e-6 * l && k < l * (1. - 1e-6) };
            let want = if kind == "butt" { "through" } else { "butt" };
            let mut mates: Vec<&Member> = others.iter().filter(|o| o.0.ends[o.1].1 == want).map(|o| o.0).collect();
            if kind == "butt" {
                mates.extend(all.iter().filter(|o| o.name != m.name && passes(o)));
            }
            let Some(o) = mates.first() else { return Err(bad(if kind == "butt" { "no member goes through there for it to stop at." } else { "no member butts against it there." })) };
            if mates.len() > 1 && kind == "butt" {
                return Err(bad("two members go through there, and it is not clear at which it stops."));
            }
            let Some(n) = square(out, o.way) else { return Err(bad("the two members run along each other.")) };
            let sin = dot(out, n);
            let theirs = o.half(n, &profiles[&o.profile]).ok_or_else(|| bad("it meets an edge of the other member, not a side. Set up to one of its sides."))?;
            if kind == "through" {
                if sin < 1. - 1e-6 {
                    return Err(bad("a member goes through only at a right angle. Miter it, or let it pass the node."));
                }
                return Ok(Cut { centre: theirs, long: 0., angle: 0., weld: 0., lean: [0.; 3], more: 0., cope: String::new() });
            }
            let their = &profiles[&o.profile];
            let angle = 90. - sin.clamp(-1., 1.).asin().to_degrees();
            if their.form == Form::Round {
                let (r, big) = (me.width / 2., their.width / 2.);
                if me.form != Form::Round || r > big * (1. + 1e-9) {
                    return Err(bad("against a round member only a round one that is no wider is cut here."));
                }
                let (least, mean, edge) = cope(r, me.inner, big, sin, (1. - sin * sin).max(0.).sqrt());
                return Ok(Cut { centre: -mean, long: mean - least, angle, weld: edge, lean: [0.; 3], more: 0., cope: format!(", coped to {} mm round", number(their.width)) });
            }
            // The side that it meets looks towards it.
            if !their.closed(o.flat(n.map(|x| -x))) {
                return Err(bad("it meets an open side of the other profile. Turn that one, or cut a piece to fit by hand."));
            }
            let (mut long, mut slant, mut lean, mut more) = (0., me.round([1., 0.], 1.), [0.; 3], 0.);
            if sin < 1. - 1e-9 {
                let plane = square(o.way, out).ok_or_else(|| bad("the two members run along each other."))?;
                let mine = m.half(plane, me).ok_or_else(|| bad("it stands on its edge against the other member."))?;
                long = mine * (1. - sin * sin).sqrt() / sin;
                lean = if dot(plane, n) > 0. { plane.map(|x| -x) } else { plane };
                let k = m.flat(lean);
                slant = me.round(k, sin);
                more = (me.middle[0] * k[0] + me.middle[1] * k[1]) * long / mine;
            }
            Ok(Cut { centre: -theirs / sin, long, angle, weld: slant, lean, more, cope: String::new() })
        }
        o => Err(bad(&format!("an end is miter, butt, through or free, not \"{o}\"."))),
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    if field::first_line(text) == Some(crate::beams::HEADER) {
        return Err(format!("this is a structure of beams, rods and panels (\"{}\"), which `statics internal-loads`, `assembly-modes` and `distortion` read. A welded frame begins with \"{HEADER}\".", crate::beams::HEADER));
    }
    let mut b = Book::new(field::items(text, HEADER, END, "welded frame")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let density = need_pos(&mut b, "density", Kind::DENSITY)?;
    let stock = need_pos(&mut b, "stock length", Kind::LENGTH)? * 1e3;
    let saw = crate::hold::need_zero_up(&mut b, "saw cut", Kind::LENGTH)? * 1e3;
    let mut profiles: BTreeMap<String, Profile> = BTreeMap::new();
    for g in b.many("profile") {
        let (name, m) = named(&g, &["shape", "width", "height", "wall", "web", "flange"])?;
        let mm = |k: &str| get_pos(&m, k, &g, Kind::LENGTH).map(|v| v * 1e3);
        // Each shape has its own sizes, and one that does not belong to it is not passed over.
        let (form, sizes): (Form, &[&str]) = match m.get("shape").map(|s| s.1.to_lowercase()).as_deref() {
            None | Some("tube" | "bar") => (Form::Box, &["width", "height"]),
            Some("round tube") => (Form::Round, &["width", "wall"]),
            Some("round bar") => (Form::Round, &["width"]),
            Some("angle") => (Form::Angle, &["width", "height", "wall"]),
            Some("channel") => (Form::Channel, &["width", "height", "web", "flange"]),
            Some("i") => (Form::I, &["width", "height", "web", "flange"]),
            Some(o) => return Err(format!("line {}: the shape is tube, bar, round tube, round bar, angle, channel or I, not \"{o}\".", g.0)),
        };
        if let Some(k) = m.keys().find(|k| *k != "shape" && !sizes.contains(&k.as_str()) && !(form == Form::Box && *k == "wall")) {
            return Err(format!("line {}: this shape has no {k}. It has {}.", g.0, sizes.join(", ")));
        }
        for k in sizes {
            get_pos(&m, k, &g, Kind::LENGTH)?;
        }
        let of = |k: &str| if m.contains_key(k) { mm(k) } else { Ok(0.) };
        let width = mm("width")?;
        let height = if form == Form::Round { width } else { mm("height")? };
        let (wall, web, flange) = (of("wall")?, of("web")?, of("flange")?);
        let full = match form {
            Form::Box | Form::Round => 2. * wall >= width.min(height),
            Form::Angle => wall >= width.min(height),
            Form::Channel | Form::I => web >= width || 2. * flange >= height,
        };
        if full {
            return Err(format!("line {}: the wall fills the whole profile.", g.0));
        }
        if profiles.insert(name.clone(), Profile::new(form, width, height, wall, web, flange)).is_some() {
            return Err(format!("line {}: the profile {name} is there twice.", g.0));
        }
    }
    let mut nodes: BTreeMap<String, V> = BTreeMap::new();
    for g in b.many("node") {
        let (n, p) = g.1.split_once(':').ok_or_else(|| format!("line {}: a node is its name, a colon, and three places in mm.", g.0))?;
        if nodes.insert(n.trim().to_string(), three("node", g.0, p)?).is_some() {
            return Err(format!("line {}: the node {} is there twice.", g.0, n.trim()));
        }
    }
    let mut all: Vec<Member> = vec![];
    for g in b.many("member") {
        let (name, m) = named(&g, &["from", "to", "profile", "up"])?;
        let end = |k: &str| -> Result<((String, String), V), String> {
            let v = &need(&m, k, &g)?.1;
            let (n, kind) = v.rsplit_once(' ').ok_or_else(|| format!("line {}: \"{k}\" is a node and how the end is cut, as in A miter.", g.0))?;
            let at = nodes.get(n.trim()).ok_or_else(|| format!("line {}: there is no node {n}.", g.0))?;
            Ok(((n.trim().to_string(), kind.to_string()), *at))
        };
        let ((a, p), (z, q)) = (end("from")?, end("to")?);
        let profile = need(&m, "profile", &g)?.1.clone();
        if !profiles.contains_key(&profile) || all.iter().any(|o| o.name == name) {
            return Err(format!("line {}: there is no profile {profile}, or {name} is there twice.", g.0));
        }
        let way = unit(sub(q, p)).ok_or_else(|| format!("line {}: {name} has no length.", g.0))?;
        let up = square(three("up", g.0, &need(&m, "up", &g)?.1)?, way).ok_or_else(|| format!("line {}: up runs along {name}.", g.0))?;
        all.push(Member { name, ends: [a, z], at: [p, q], profile, way, up, side: cross(way, up), line: g.0 });
    }
    b.finish(KNOWN)?;
    if all.is_empty() {
        return Err("the frame has no member.".into());
    }
    let mut j = Job::new(format!("Welded frame {title}").trim_end().to_string());
    let (mut mass, mut welds) = (0., 0.);
    // Profile, sawn length and the two angles, in hundredths, and how the ends lean, so that equal pieces are one line.
    let mut pieces: BTreeMap<(String, i64, i64, i64, String), Vec<String>> = BTreeMap::new();
    for m in &all {
        let (a, z) = (cut(&all, &profiles, m, 0)?, cut(&all, &profiles, m, 1)?);
        let d = sub(m.at[1], m.at[0]);
        let centre = dot(d, d).sqrt() + a.centre + z.centre;
        if centre <= 0. {
            return Err(format!("line {}: nothing of {} is left between the members at its ends.", m.line, m.name));
        }
        let long = centre + a.long + z.long;
        mass += profiles[&m.profile].area * (centre + a.more + z.more) * 1e-9 * density;
        welds += a.weld + z.weld;
        let h = |v: f64| (v * 100.).round() as i64;
        let (x, y) = (h(a.angle), h(z.angle));
        let mut bent = String::new();
        if x > 0 && y > 0 && a.cope.is_empty() && z.cope.is_empty() {
            let k = dot(a.lean, z.lean);
            bent += if k > 1. - 1e-6 { ", long on one side" } else if k < 1e-6 - 1. { ", long on opposite sides" } else { ", turned against each other" };
        }
        // The same angle over the other side of a flat profile is another piece.
        let p = &profiles[&m.profile];
        if (p.width - p.height).abs() > 1e-9 {
            for c in [&a, &z].iter().filter(|c| c.angle > 0.005) {
                bent += if dot(c.lean, m.up).abs() > 0.5 { ", over the height" } else { ", over the width" };
            }
        }
        // On which side of an open profile the long side lies.
        if matches!(p.form, Form::Angle | Form::Channel) {
            for c in [&a, &z].iter().filter(|c| c.angle > 0.005 && dot(c.lean, c.lean) > 0.5) {
                let k = m.flat(c.lean);
                let says = match (k[0].abs() > 0.5, p.form) {
                    (true, _) => if k[0] < 0. { ", long at the back" } else { ", long at the open side" },
                    (false, Form::Angle) => if k[1] < 0. { ", long at the foot" } else { ", long at the top" },
                    _ => "",
                };
                if !bent.contains(says) {
                    bent += says;
                }
            }
            // Turned end for end an angle is its own mirror image, so it counts which end is which.
            if p.form == Form::Angle && x != y {
                bent += &format!(", {} deg at its start", number(x as f64 / 100.));
            }
        }
        bent += &a.cope;
        bent += &z.cope;
        pieces.entry((m.profile.clone(), h(long), x.min(y), x.max(y), bent)).or_default().push(m.name.clone());
        j.value(format!("{}, sawn length", m.name), long, "mm");
    }
    for ((p, l, x, y, bent), who) in &pieces {
        j.lines.push(format!("[cut] {} x {p}, {} mm, ends {} and {} deg off square{bent}: {}", who.len(), number(*l as f64 / 100.), number(*x as f64 / 100.), number(*y as f64 / 100.), who.join(", ")));
    }
    j.value("pieces", all.len() as f64, "");
    j.value("mass", mass, "kg");
    j.value("length of the welds", welds, "mm");
    // The longest piece first, each into the first bar that still has room.
    let mut over = vec![];
    for name in profiles.keys() {
        let mut long: Vec<f64> = pieces.iter().filter(|p| p.0.0 == *name).flat_map(|p| vec![p.0.1 as f64 / 100.; p.1.len()]).collect();
        long.sort_by(|a, b| b.total_cmp(a));
        let mut bars: Vec<(f64, Vec<String>)> = vec![];
        for l in long {
            if l > stock + 1e-9 {
                over.push(format!("{name} {} mm", number(l)));
                continue;
            }
            // The last piece of a bar needs no cut after it.
            match bars.iter_mut().find(|b| b.0 + saw + l <= stock + 1e-9) {
                Some(b) => {
                    b.0 += saw + l;
                    b.1.push(number(l));
                }
                None => bars.push((l, vec![number(l)])),
            }
        }
        if !bars.is_empty() {
            j.value(format!("{name}, bars of {} mm", number(stock)), bars.len() as f64, "");
            bars.iter().enumerate().for_each(|(n, b)| j.lines.push(format!("[bar] {name} {}: {} mm, {} mm left", n + 1, b.1.join(" + "), number(stock - b.0))));
        }
    }
    j.checks.push(if over.is_empty() { pass("every piece comes out of a bar", "none is longer than the stock") } else { fail("every piece comes out of a bar", format!("longer than {} mm: {}", number(stock), over.join(", "))) });
    j.checks.push(pass("every end meets what it is welded to", "each miter, butt and through has its mate; a free end meets nothing"));
    j.notes.push("Sizes for the saw. A profile has sharp corners here, so a rolled one weighs a little more. Strength, the welds themselves, gaps for the weld and how the frame draws when it cools are not looked at: work the welds in a sheet and the frame with `statics fe` or by hand. The bars are filled the longest first, which can take a bar more than the best way.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("frame", argv, run)
}
