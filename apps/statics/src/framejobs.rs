//! Rows 166, 204 and 219: what a structure of beams, rods and panels (`frame`) is asked for.
//!
//! `statics internal-loads FILE.frame`: the loads inside every member of a whole airframe, for every load case, in balance.
//! `statics assembly-modes FILE.frame`: the natural frequencies and modes of a whole assembly.
//! `statics distortion FILE.frame`: how far heat and loads move and turn one place against another.

use quarter_units::{number, Kind};

use crate::field::{self, plain, Book, Got};
use crate::beams::{self, cross, dot3, sub, Answer, Held, Loads, Model, Piece, Sort, G};
use crate::job::{self, Job};
use crate::roundout::{named, need};
use crate::shop::{fail, pass};
use crate::sky;
use crate::verdict::{percent, Check};

fn open(text: &str) -> Result<(Book, String), String> {
    if field::first_line(text) == Some(crate::frame::HEADER) {
        return Err(format!("this is a welded frame, which `statics frame` reads (\"{}\"). A structure of beams, rods and panels begins with \"{}\" and ends with \"{}\".", crate::frame::HEADER, beams::HEADER, beams::END));
    }
    let mut b = Book::new(field::items(text, beams::HEADER, beams::END, "structure")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    Ok((b, title))
}

struct Limit {
    line: usize,
    member: String,
    /// Tension, compression, shear, moment, twist, shear flow.
    of: [Option<f64>; 6],
}

const HELD: [&str; 6] = ["tension", "compression", "shear", "moment", "twist", "flow"];
const KINDS: [Kind; 6] = [Kind::FORCE, Kind::FORCE, Kind::FORCE, Kind::MOMENT, Kind::MOMENT, Kind::LINE_LOAD];
const UNITS: [(&str, f64); 6] = [("kN", 1e3), ("kN", 1e3), ("kN", 1e3), ("kNm", 1e3), ("kNm", 1e3), ("N/mm", 1e3)];

/// The largest shear and moment between the ends of a beam that its own mass loads along its way. That load runs straight from one end to
/// the other, and is had back from its two end forces: 20 F1 = l (7 q1 + 3 q2) and 20 F2 = l (3 q1 + 7 q2).
fn between(p: &Piece, e: &[f64], along: &[f64]) -> (f64, f64) {
    let (own, l) = (p.to_own(along), p.length);
    let line = |a: f64, b: f64| ((7. * a - 3. * b) / (2. * l), (7. * b - 3. * a) / (2. * l));
    let (y, z) = (line(own[1], own[7]), line(own[2], own[8]));
    let force = |q: (f64, f64), x: f64| q.0 * x + (q.1 - q.0) * x * x / (2. * l);
    let turn = |q: (f64, f64), x: f64| q.0 * x * x / 2. + (q.1 - q.0) * x.powi(3) / (6. * l);
    (1..200).map(|i| l * i as f64 / 200.).fold((0.0f64, 0.0f64), |m, x| {
        let shear = (e[1] + force(y, x)).hypot(e[2] + force(z, x));
        let moment = (x * e[1] - e[5] + turn(y, x)).hypot(x * e[2] + e[4] + turn(z, x));
        (m.0.max(shear), m.1.max(moment))
    })
}

/// The six numbers of a member that a limit is held against, the largest over its pieces and their ends.
fn sizes(m: &Model, a: &Answer, member: &str) -> [f64; 6] {
    let mut out = [0.0f64; 6];
    for (p, along) in m.pieces.iter().zip(&a.along).filter(|x| x.0.member == member) {
        if p.sort == Sort::Panel {
            out[5] = out[5].max(p.flow(&a.u).abs());
            continue;
        }
        let e = p.ends(&a.u, along);
        for (pull, at) in [(-e[0], 0), (e[6], 6)] {
            out[0] = out[0].max(pull);
            out[1] = out[1].max(-pull);
            out[2] = out[2].max(e[at + 1].hypot(e[at + 2]));
            out[3] = out[3].max(e[at + 4].hypot(e[at + 5]));
            out[4] = out[4].max(e[at + 3].abs());
        }
        if p.sort == Sort::Beam {
            let (shear, moment) = between(p, &e, along);
            out[2] = out[2].max(shear);
            out[3] = out[3].max(moment);
        }
    }
    out
}

fn members(m: &Model) -> Vec<(String, Sort)> {
    let mut out: Vec<(String, Sort)> = vec![];
    for p in &m.pieces {
        if !out.iter().any(|o| o.0 == p.member) {
            out.push((p.member.clone(), p.sort));
        }
    }
    out
}

/// The sum of all forces and moments about the origin, held against their own size. Loads, inertia and supports have to cancel.
fn balance(m: &Model, a: &Answer) -> (f64, f64) {
    let (mut f, mut t, mut size, mut arm) = ([0.0f64; 3], [0.0f64; 3], 0.0f64, 0.0f64);
    for (n, (_, at)) in m.nodes.iter().enumerate() {
        let v: Vec<f64> = (0..6).map(|i| a.load[6 * n + i] + a.support[6 * n + i]).collect();
        let push = [v[0], v[1], v[2]];
        let c = cross(*at, push);
        for i in 0..3 {
            f[i] += push[i];
            t[i] += c[i] + v[3 + i];
        }
        size += (0..3).map(|i| a.load[6 * n + i].abs() + a.support[6 * n + i].abs()).sum::<f64>();
        arm = arm.max(dot3(*at, *at).sqrt());
        size += (3..6).map(|i| a.load[6 * n + i].abs()).sum::<f64>() / arm.max(1e-3);
    }
    let size = size.max(1e-300);
    (dot3(f, f).sqrt() / size, dot3(t, t).sqrt() / (size * arm.max(1e-3)))
}

pub fn loads(text: &str) -> Result<Job, String> {
    let (mut b, title) = open(text)?;
    let m = beams::read(&mut b, 1)?;
    let list = members(&m);
    let mut limits: Vec<Limit> = vec![];
    for g in b.many("limit") {
        let (member, v) = named(&g, &HELD)?;
        if !list.iter().any(|l| l.0 == member) || limits.iter().any(|l| l.member == member) {
            return Err(format!("line {}: \"{member}\" is no member, or has its limits already.", g.0));
        }
        let mut of = [None; 6];
        for k in 0..6 {
            of[k] = v.get(HELD[k]).map(|x| field::pos(HELD[k], x, KINDS[k])).transpose()?;
        }
        limits.push(Limit { line: g.0, member, of });
    }
    let factor = b.once("limit factor")?.map(|g| crate::roundout::factor("limit factor", &g)).transpose()?;
    b.finish(&format!("{}, limit, limit factor", beams::COMMON))?;
    if m.cases.is_empty() {
        return Err("there is no load case: load = CASE: node B, fz 10 kN.".into());
    }
    let held = m.held();
    let f = m.factor(&held)?;
    let mut j = Job::new(format!("Internal loads {title}"));
    // The worst of each limit over all cases.
    let mut worst: Vec<[(f64, String); 6]> = limits.iter().map(|_| std::array::from_fn(|_| (0., String::new()))).collect();
    for c in &m.cases {
        let a = m.work(c, &held, &f)?;
        let (force, turn) = balance(&m, &a);
        let name = format!("{}, everything balances", c.name);
        j.checks.push(if force < 1e-6 && turn < 1e-6 { pass(name, "loads, inertia and supports cancel in all six ways") } else { fail(name, "loads, inertia and supports do not cancel: the numbers of this case are not to be used") });
        if let Some(v) = a.moves {
            for (k, w) in ["x", "y", "z"].iter().enumerate() {
                j.value(format!("{}, acceleration {w}", c.name), v[k] / G, "g");
                j.value(format!("{}, turning {w}", c.name), v[3 + k], "rad/s²");
            }
            let left = a.support.iter().fold(0.0f64, |x, y| x.max(y.abs()));
            let size = a.load.iter().fold(0.0f64, |x, y| x.max(y.abs()));
            let name = format!("{}, the supports carry nothing", c.name);
            j.checks.push(if left <= 1e-6 * size {
                pass(name, "the case is held by its own inertia")
            } else {
                Check::not_checked(name, "a case in flight is held by inertia alone, and here the supports push too. Fix just enough: six ways that let the structure stretch.")
            });
        } else {
            for (n, s) in a.support.chunks(6).enumerate() {
                for k in 0..6 {
                    if m.fixed[n][k] {
                        j.value(format!("{}, support {} {}", c.name, m.nodes[n].0, beams::WAYS[k]), s[k] / 1e3, if k < 3 { "kN" } else { "kNm" });
                    }
                }
            }
        }
        for (name, sort) in &list {
            if *sort == Sort::Panel {
                for p in m.pieces.iter().filter(|p| p.member == *name) {
                    j.value(format!("{}, {name}, shear flow", c.name), p.flow(&a.u) / 1e3, "N/mm");
                }
                continue;
            }
            let Some((p, along)) = m.pieces.iter().zip(&a.along).find(|x| x.0.member == *name) else { continue };
            let e = p.ends(&a.u, along);
            j.value(format!("{}, {name}, pull", c.name), e[6] / 1e3, "kN");
            if *sort == Sort::Beam {
                for (word, k) in [("shear y", 7), ("shear z", 8), ("twist", 9)] {
                    j.value(format!("{}, {name}, {word}", c.name), e[k] / 1e3, if k < 9 { "kN" } else { "kNm" });
                }
                for (word, k, s) in [("moment y at its start", 4, -1.), ("moment y at its end", 10, 1.), ("moment z at its start", 5, -1.), ("moment z at its end", 11, 1.)] {
                    j.value(format!("{}, {name}, {word}", c.name), s * e[k] / 1e3, "kNm");
                }
            }
        }
        for (l, w) in limits.iter().zip(worst.iter_mut()) {
            let s = sizes(&m, &a, &l.member);
            for k in 0..6 {
                if s[k] > w[k].0 {
                    w[k] = (s[k], c.name.clone());
                }
            }
        }
    }
    let by = factor.unwrap_or(1.);
    for (l, w) in limits.iter().zip(&worst) {
        for k in 0..6 {
            let (unit, scale) = UNITS[k];
            let label = format!("{}, {}", l.member, HELD[k]);
            match l.of[k] {
                Some(limit) => j.checks.push(Check::at_most(label, w[k].0 * by / scale, limit / scale, unit, format!("{} {unit} x {} against {} {unit}{}", number(w[k].0 / scale), number(by), number(limit / scale), if w[k].1.is_empty() { String::new() } else { format!(", in {}", w[k].1) }))),
                // A part of the load that nobody gave a limit for, and that is there.
                None if w[k].0 > 1e-6 * w.iter().zip(UNITS).fold(0.0f64, |x, y| x.max(y.0 .0)) => j.checks.push(Check::not_checked(label, format!("{} {unit} in {}. Line {} gives no limit for it.", number(w[k].0 / scale), w[k].1, l.line))),
                None => {}
            }
        }
    }
    let bare: Vec<&str> = list.iter().filter(|x| !limits.iter().any(|l| l.member == x.0)).map(|x| x.0.as_str()).collect();
    if !bare.is_empty() {
        j.checks.push(Check::not_checked("members without a limit", format!("their loads are told and held against nothing: {}.", bare.join(", "))));
    }
    let light: Vec<&str> = list.iter().filter(|x| m.pieces.iter().any(|p| p.member == x.0 && p.m[0][0] == 0.)).map(|x| x.0.as_str()).collect();
    if !light.is_empty() && m.cases.iter().any(|c| c.factor.is_some() || c.balance) {
        j.notes.push(format!("Without a density, so with no weight of their own: {}. Their mass has to be in the mass lines.", light.join(", ")));
    }
    if factor.is_none() && !limits.is_empty() {
        j.notes.push("No limit factor was typed: the loads are held against the limits as they are.".into());
    }
    j.notes.push("Straight elastic members and small movements: no buckling, no shear flexibility of beams, no skin that wrinkles. A limit holds each kind of load alone: a member is checked for all of them together with its own stress sum. Moments are + in the member's own axes, and a pull is +.".into());
    Ok(j)
}

pub fn loads_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("internal-loads", argv, loads)
}

struct Modes {
    model: Model,
    held: Held,
    /// w2 and the shape at the free places.
    found: Vec<(f64, Vec<f64>)>,
    shift: f64,
}

fn modes_of(text: &str, parts: usize, count: usize) -> Result<Modes, String> {
    let (mut b, _) = open(text)?;
    let model = beams::read(&mut b, parts)?;
    let held = model.held();
    let n = held.k.len();
    let supported = model.fixed.iter().flatten().any(|f| *f);
    // Free in space: a little of the mass is added as a spring, and taken off again.
    let least = (0..n).filter(|i| held.m.diagonal(*i) > 0.).map(|i| held.k.diagonal(i) / held.m.diagonal(i)).fold(f64::INFINITY, f64::min);
    if !least.is_finite() {
        return Err("nothing in the structure has a mass. Type densities or masses.".into());
    }
    let shift = if supported { 0. } else { 1e-5 * least };
    if supported {
        model.factor(&held)?;
    }
    let found = sky::lowest(&held.k, &held.m, count, shift).map_err(|r| if r == usize::MAX { "the modes did not settle.".to_string() } else { format!("nothing holds the structure at {}.", model.name(&held, r)) })?;
    Ok(Modes { model, held, found, shift })
}

pub fn modes(text: &str) -> Result<Job, String> {
    let (mut b, title) = open(text)?;
    let whole = |b: &mut Book, k: &str, lo: usize, hi: usize, none: usize| -> Result<usize, String> { b.once(k)?.map_or(Ok(none), |g| crate::hold::whole(k, &g, lo, hi)) };
    let count = whole(&mut b, "modes", 1, 40, 6)?;
    let parts = whole(&mut b, "divide beams", 1, 20, 4)?;
    let least = b.once("least frequency")?.map(|g| field::pos("least frequency", &g, Kind::RATE)).transpose()?;
    let mut apart: Vec<(String, f64, f64)> = vec![];
    for g in b.many("keep from") {
        let (name, v) = named(&g, &["at", "by"])?;
        let by = need(&v, "by", &g)?;
        let part = percent("by", by.0, &by.1)? / 100.;
        if part <= 0. {
            return Err(format!("line {}: by is more than 0 percent: every mode would be far enough away.", g.0));
        }
        apart.push((name, field::pos("at", need(&v, "at", &g)?, Kind::RATE)?, part));
    }
    let up_to = b.once("complete to")?.map(|g| field::pos("complete to", &g, Kind::RATE)).transpose()?;
    // The rest of the file is read by modes_of, which leaves these lines alone.
    let typed = beams::read(&mut b, 1)?;
    b.finish(&format!("{}, modes, divide beams, least frequency, keep from, complete to", beams::COMMON))?;
    if !typed.cases.is_empty() {
        return Err("a load case has no place here: the modes are those of the structure without loads.".into());
    }
    let coarse = modes_of(text, parts, count)?;
    let fine = modes_of(text, 2 * parts, count)?;
    let hz = |w2: f64| w2.max(0.).sqrt() / (2. * std::f64::consts::PI);
    let mut j = Job::new(format!("Modes of an assembly {title}"));
    let all = 6 * fine.model.nodes.len();
    let ways = fine.model.rigid([0.; 3]);
    let total = sky::dot(&ways[0], &fine.model.mass_all(&ways[0]));
    j.value("mass", total, "kg");
    let mut freq: Vec<f64> = vec![];
    let mut sums = [0.0f64; 3];
    for (i, (w2, x)) in fine.found.iter().enumerate() {
        if fine.shift > 0. && *w2 < 1e-2 * fine.shift {
            continue;
        }
        freq.push(hz(*w2));
        let n = freq.len();
        j.value(format!("mode {n}"), hz(*w2), "Hz");
        let v: Vec<f64> = fine.held.free.iter().map(|f| f.map_or(0., |k| x[k])).collect();
        let mv = fine.model.mass_all(&v);
        let mut words = vec![];
        for (k, w) in ["x", "y", "z"].iter().enumerate() {
            // The part of the mass that moves with the base in this mode.
            let part = sky::dot(&ways[k], &mv).powi(2);
            sums[k] += part;
            words.push(format!("{w} {} kg", number(if part < 1e-9 * total { 0. } else { part })));
        }
        let most = (0..all).filter(|d| d % 6 < 3).max_by(|p, q| v[*p].abs().total_cmp(&v[*q].abs())).unwrap_or(0);
        j.lines.push(format!("mode {n}: {} Hz, moves most at {} along {}; mass that goes with it: {}", number(hz(*w2)), fine.model.nodes[most / 6].0, beams::WAYS[most % 6], words.join(", ")));
        let before = coarse.found.get(i).map_or(0., |c| hz(c.0));
        let off = (before / hz(*w2) - 1.).abs();
        let name = format!("mode {n}, fine enough");
        j.checks.push(if off <= 0.01 { pass(name, format!("{} % between {parts} and {} pieces for each beam", number(off * 100.), 2 * parts)) } else { Check::not_checked(name, format!("{} % between {parts} and {} pieces for each beam. Write a larger divide beams.", number(off * 100.), 2 * parts)) });
    }
    let rigid = fine.found.len() - freq.len();
    if fine.shift > 0. {
        j.value("ways to move as one piece", rigid as f64, "");
        j.checks.push(if rigid == 6 { pass("a free body moves in six ways", "six modes at 0 Hz") } else { Check::not_checked("a free body moves in six ways", format!("{rigid} modes at 0 Hz were found. Ask for more modes, or look for a part that hangs loose.")) });
    }
    let Some(last) = freq.last().copied() else { return Err("only the modes at 0 Hz were found. Ask for more with modes = 12.".into()) };
    // Between the last mode and just over it no other may hide.
    let line = (2. * std::f64::consts::PI * last * 1.000_01).powi(2);
    let alike = fine.found.len();
    j.checks.push(match sky::under(&fine.held.k, &fine.held.m, line) {
        Some(n) if n == alike => pass("no mode was missed", format!("{n} modes up to {} Hz, counted a second way", number(last))),
        Some(n) => Check::not_checked("no mode was missed", format!("{n} modes stand up to {} Hz and {alike} were found: some may be alike. Ask for more modes.", number(last))),
        None => Check::not_checked("no mode was missed", "the second count did not work out."),
    });
    for (k, w) in ["x", "y", "z"].iter().enumerate() {
        j.value(format!("mass in these modes along {w}"), sums[k] / total, "of the whole");
    }
    if let Some(f) = least {
        j.at_least("lowest frequency", freq[0], Some(f), "Hz");
    }
    for (name, at, by) in &apart {
        let near = freq.iter().copied().min_by(|p, q| (p - at).abs().total_cmp(&(q - at).abs())).unwrap_or(last);
        let label = format!("away from {name}");
        j.checks.push(if at * (1. + by) > last && (near / at - 1.).abs() >= *by {
            Check::not_checked(label, format!("the modes were worked up to {} Hz only. Ask for more.", number(last)))
        } else {
            Check::at_least(label, (near / at - 1.).abs() * 100., by * 100., "%", format!("the nearest mode is {} Hz, {} % from {} Hz", number(near), number((near / at - 1.).abs() * 100.), number(*at)))
        });
    }
    if let Some(f) = up_to {
        j.at_least("modes worked up to", last, Some(f), "Hz");
    }
    if least.is_none() && apart.is_empty() {
        j.checks.push(Check::not_checked("a limit", "type least frequency, or keep from = NAME: at 25 Hz, by 15 percent."));
    }
    j.notes.push("Slender elastic members with their mass along them, without shear flexibility, prestress, damping or play in the joints. Real joints are softer, so a tested structure usually sings lower. Mass along x, y and z that goes with a mode counts for a structure that is held at its base.".into());
    Ok(j)
}

pub fn modes_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("assembly-modes", argv, modes)
}

/// An angle with arcsec, µrad, mrad or deg behind it, in radians.
fn turned(name: &str, g: &Got) -> Result<f64, String> {
    let t = g.1.trim();
    for (word, by) in [("arcsec", std::f64::consts::PI / 648_000.), ("µrad", 1e-6), ("urad", 1e-6), ("mrad", 1e-3), ("deg", std::f64::consts::PI / 180.)] {
        if let Some(n) = t.strip_suffix(word) {
            let v = plain(name, &(g.0, n.trim().to_string()))?;
            return if v > 0. { Ok(v * by) } else { Err(format!("line {}: the {name} is more than 0.", g.0)) };
        }
    }
    Err(format!("line {}: the {name} \"{t}\" needs arcsec, urad, mrad or deg.", g.0))
}

pub fn distortion(text: &str) -> Result<Job, String> {
    let (mut b, title) = open(text)?;
    let m = beams::read(&mut b, 1)?;
    struct Watch {
        name: String,
        node: usize,
        from: Option<usize>,
        shift: Option<f64>,
        tilt: Option<f64>,
    }
    let mut watch: Vec<Watch> = vec![];
    for g in b.many("watch") {
        let (name, v) = named(&g, &["node", "against", "shift", "tilt"])?;
        let at = |k: &str| v.get(k).map(|n| m.nodes.iter().position(|x| x.0 == n.1).ok_or_else(|| format!("line {}: \"{}\" is no node.", g.0, n.1))).transpose();
        let node = at("node")?.ok_or_else(|| format!("line {}: node is missing.", g.0))?;
        watch.push(Watch { node, from: at("against")?, shift: v.get("shift").map(|x| field::pos("shift", x, Kind::LENGTH)).transpose()?, tilt: v.get("tilt").map(|x| turned("tilt", x)).transpose()?, name });
    }
    b.finish(&format!("{}, watch", beams::COMMON))?;
    if watch.is_empty() || m.cases.is_empty() {
        return Err("a watch line and a case are needed: watch = mirror: node M, against D, shift 0.01 mm, tilt 5 arcsec.".into());
    }
    let held = m.held();
    let f = m.factor(&held)?;
    let mut j = Job::new(format!("Distortion of a structure {title}"));
    let heat = |c: &Loads| !c.warm.is_empty();
    if !m.cases.iter().any(heat) {
        j.checks.push(Check::not_checked("heat", "no case has a warm line."));
    }
    for c in &m.cases {
        let a = m.work(c, &held, &f)?;
        for w in &watch {
            let at = |n: usize, k: usize| [a.u[6 * n + k], a.u[6 * n + k + 1], a.u[6 * n + k + 2]];
            // A node of rods alone has no turn of its own.
            let turns = |n: usize| (3..6).all(|k| held.free[6 * n + k].is_some() || m.fixed[n][k]);
            let (mut s, mut t) = (at(w.node, 0), at(w.node, 3));
            let known = turns(w.node);
            if let Some(o) = w.from {
                // As seen from the other node, which moves and turns itself.
                let r = at(o, 3);
                s = sub(sub(s, at(o, 0)), cross(r, sub(m.nodes[w.node].1, m.nodes[o].1)));
                t = sub(t, r);
                if !turns(o) {
                    return Err(format!("the node {} joins rods only, so it has no turn to look from. Look against a node of beams.", m.nodes[o].0));
                }
            }
            let label = format!("{}, {}", c.name, w.name);
            for (k, way) in ["x", "y", "z"].iter().enumerate() {
                j.value(format!("{label}, shift {way}"), s[k] * 1e6, "µm");
                if turns(w.node) {
                    j.value(format!("{label}, turn {way}"), t[k] * 1e6, "µrad");
                }
            }
            let (far, angle) = (dot3(s, s).sqrt() * 1e6, dot3(t, t).sqrt() * 1e6);
            if w.shift.is_some() || w.tilt.is_none() {
                j.at_most(&format!("{label}, shift"), far, w.shift.map(|x| x * 1e6), "µm");
            }
            if let Some(x) = w.tilt {
                j.checks.push(if known { Check::at_most(format!("{label}, tilt"), angle, x * 1e6, "µrad", format!("{} µrad against {} µrad", number(angle), number(x * 1e6))) } else { Check::not_checked(format!("{label}, tilt"), "the node joins rods only, so nothing here turns with it.") });
            }
        }
    }
    j.notes.push("Elastic members, small movements, one temperature and one straight slope of it along each member. Temperatures are typed: they come from a thermal analysis or a test. Creep, moisture, play in the joints and the optics themselves are not worked.".into());
    Ok(j)
}

pub fn distortion_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("distortion", argv, distortion)
}
