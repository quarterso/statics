//! Rows 6 and 7: a STEP file of one part changed or repaired in its own text, with every line that is not touched left as it was.
//!
//! ```text
//! statics step-edit IN.step --hole "20 20 0" --diameter "8 mm" --to OUT.step      the round hole whose axis passes this point, made another size
//! statics step-edit IN.step --face "0 0 1" --at "10 mm" --by "5 mm" --to OUT.step the flat face that looks along 0 0 1 at 10 mm, moved out (or in, with -)
//! statics step-clean IN.step [--unit mm|cm|m|in] [--sew "0.01 mm"] [--to OUT.step]
//! ```
//! A hole is changed when it goes straight from one flat face to another. A face is moved when all that stands on its edges runs along the way it moves. Everything else is refused, and
//! so is a change that would run into another edge. The new file is read again and has to close, or nothing is written.
//!
//! `step-clean` says the unit, sews the faces of a surface model that meet into a solid, and says whether the file carries tolerances and notes (PMI).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;
use std::path::Path;

use quarter_solid::measure::Whole;
use quarter_units::{number, Kind};

use crate::job::Job;
use crate::shop::{fail, pass, write_new};
use crate::verdict::{bad, parse_args, quantity, Check};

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
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn along(a: V, d: V, k: f64) -> V {
    [a[0] + d[0] * k, a[1] + d[1] * k, a[2] + d[2] * k]
}

/// The pieces between the commas of the outer level.
fn split(s: &str) -> Vec<&str> {
    let (mut out, mut deep, mut quoted, mut from) = (vec![], 0, false, 0);
    for (i, c) in s.bytes().enumerate() {
        match c {
            b'\'' => quoted = !quoted,
            _ if quoted => {}
            b'(' => deep += 1,
            b')' => deep -= 1,
            b',' if deep == 0 => {
                out.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out
}

fn id(s: &str) -> Option<u32> {
    s.trim().strip_prefix('#')?.parse().ok()
}

/// "(#1,#2)" as numbers.
fn ids(s: &str) -> Vec<u32> {
    s.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')).map(|s| split(s).into_iter().filter_map(id).collect()).unwrap_or_default()
}

fn real(v: f64) -> String {
    let s = format!("{:?}", v + 0.).replace('e', "E");
    // STEP wants a point in every real number, also before an E.
    match s.split_once('E') {
        Some((a, b)) if !a.contains('.') => format!("{a}.E{b}"),
        _ => s,
    }
}

fn triple(v: V) -> String {
    format!("({},{},{})", real(v[0]), real(v[1]), real(v[2]))
}

pub struct Step<'a> {
    text: &'a str,
    /// Where the words between "=" and ";" of each line stand.
    at: BTreeMap<u32, (usize, usize)>,
    end: usize,
}

struct Edge {
    from: u32,
    to: u32,
    /// The curve in space, without the wrapping that adds its picture on each face.
    curve: u32,
}

struct Face {
    id: u32,
    surface: u32,
    same: bool,
    /// Each edge with whether it is gone along forwards, seen along the face.
    loops: Vec<Vec<(u32, bool)>>,
}

impl<'a> Step<'a> {
    pub fn read(text: &'a str) -> Result<Step<'a>, String> {
        let b = text.as_bytes();
        let start = text.find("DATA;").ok_or("the STEP file has no data.")? + 5;
        let (mut at, mut i, mut from, mut quoted, mut end) = (BTreeMap::new(), start, start, false, None);
        while i < b.len() {
            match b[i] {
                b'\'' => quoted = !quoted,
                _ if quoted => {}
                b'/' if b.get(i + 1) == Some(&b'*') => {
                    i = text[i..].find("*/").map(|n| i + n + 1).ok_or("a note in the STEP file has no end.")?;
                    // A note before a line is not part of it.
                    if text[from..].trim_start().starts_with("/*") {
                        from = i + 1;
                    }
                }
                b';' => {
                    let line = &text[from..i];
                    let lead = line.len() - line.trim_start().len();
                    if line.trim() == "ENDSEC" {
                        end = Some(from + lead);
                        break;
                    }
                    if let Some((n, _)) = line.trim_start().strip_prefix('#').and_then(|l| l.split_once('=')) {
                        let n: u32 = n.trim().parse().map_err(|_| format!("\"#{n}\" is no number of a line."))?;
                        let eq = from + line.find('=').unwrap_or(0) + 1;
                        if at.insert(n, (eq, i)).is_some() {
                            return Err(format!("the STEP file has the line #{n} twice."));
                        }
                    }
                    from = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        Ok(Step { text, at, end: end.ok_or("the STEP file has no end of its data, so it may be cut.")? })
    }

    fn body(&self, n: u32) -> &'a str {
        self.at.get(&n).map_or("", |r| self.text[r.0..r.1].trim())
    }

    /// The name and the values of a line that is one thing.
    fn one(&self, n: u32) -> Option<(&'a str, Vec<&'a str>)> {
        let (name, rest) = self.body(n).split_once('(')?;
        let name = name.trim();
        (!name.is_empty()).then(|| (name, split(rest.trim().strip_suffix(')').unwrap_or(rest))))
    }

    fn args(&self, n: u32, name: &str) -> Option<Vec<&'a str>> {
        self.one(n).filter(|o| o.0 == name).map(|o| o.1)
    }

    fn each(&self, name: &str) -> Vec<u32> {
        self.at.keys().copied().filter(|n| self.one(*n).is_some_and(|o| o.0 == name)).collect()
    }

    fn numbers(&self, n: u32, name: &str) -> Option<V> {
        let a = self.args(n, name)?;
        let v: Vec<f64> = a.get(1)?.strip_prefix('(')?.strip_suffix(')')?.split(',').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
        <[f64; 3]>::try_from(v).ok().filter(|v| v.iter().all(|x| x.is_finite()))
    }

    fn way(&self, n: u32) -> Option<V> {
        let v = self.numbers(n, "DIRECTION")?;
        let l = len(v);
        (l > 0.).then(|| v.map(|x| x / l))
    }

    /// Where a placement stands, its z and its x.
    fn place(&self, n: u32) -> Option<(V, V, V)> {
        let a = self.args(n, "AXIS2_PLACEMENT_3D")?;
        let z = a.get(2).and_then(|x| id(x)).map_or(Some([0., 0., 1.]), |n| self.way(n))?;
        let x = a.get(3).and_then(|x| id(x)).map_or(Some(if z[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 1., 0.] }), |n| self.way(n))?;
        // The x that counts is square to z.
        let x = along(x, z, -dot(x, z));
        let l = len(x);
        if l <= 1e-9 {
            return None;
        }
        Some((self.numbers(id(a.get(1)?)?, "CARTESIAN_POINT")?, z, x.map(|v| v / l)))
    }

    fn vertex(&self, n: u32) -> Option<V> {
        self.numbers(id(self.args(n, "VERTEX_POINT")?.get(1)?)?, "CARTESIAN_POINT")
    }

    fn edge(&self, n: u32) -> Option<Edge> {
        let a = self.args(n, "EDGE_CURVE")?;
        let c = id(a.get(3)?)?;
        let curve = match self.one(c)? {
            ("SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE", v) => id(v.get(1)?)?,
            _ => c,
        };
        // An edge may run against its curve: then its ends are told the other way round here.
        let (p, q) = (id(a[1])?, id(a[2])?);
        let (from, to) = if a.get(4).is_some_and(|s| *s == ".F.") { (q, p) } else { (p, q) };
        Some(Edge { from, to, curve })
    }

    fn face(&self, n: u32) -> Option<Face> {
        let a = self.args(n, "ADVANCED_FACE")?;
        let mut loops = vec![];
        for b in ids(a.get(1)?) {
            let (name, v) = self.one(b)?;
            if name != "FACE_BOUND" && name != "FACE_OUTER_BOUND" {
                return None;
            }
            let forward = *v.get(2)? == ".T.";
            let mut l = vec![];
            for o in ids(self.args(id(v[1])?, "EDGE_LOOP")?.get(1)?) {
                let o = self.args(o, "ORIENTED_EDGE")?;
                l.push((id(o.get(3)?)?, (*o.get(4)? == ".T.") == forward));
            }
            loops.push(l);
        }
        Some(Face { id: n, surface: id(a.get(2)?)?, same: *a.get(3)? == ".T.", loops })
    }

    /// The faces of the one solid of the file.
    fn solid(&self) -> Result<Vec<Face>, String> {
        let all = self.each("MANIFOLD_SOLID_BREP");
        let [s] = all[..] else { return Err(format!("the file holds {} solids. One part with one solid is changed here.", all.len())) };
        if !self.each("NEXT_ASSEMBLY_USAGE_OCCURRENCE").is_empty() || !self.each("BREP_WITH_VOIDS").is_empty() {
            return Err("the file is an assembly, or its solid has closed hollows. One plain solid is changed here.".into());
        }
        let shell = self.args(s, "MANIFOLD_SOLID_BREP").and_then(|a| id(a.get(1)?)).ok_or("the solid names no shell.")?;
        let faces = self.args(shell, "CLOSED_SHELL").and_then(|a| Some(ids(a.get(1)?))).ok_or("the shell of the solid cannot be read.")?;
        faces.into_iter().map(|f| self.face(f).ok_or_else(|| format!("the face #{f} is written in a way that is not read here."))).collect()
    }

    /// The largest number of a line.
    fn top(&self) -> u32 {
        self.at.keys().next_back().copied().unwrap_or(0)
    }

    /// The units of length of the shapes: the line of each, and how many mm it is.
    fn lengths(&self) -> Vec<(u32, Option<f64>)> {
        let mut out: Vec<(u32, Option<f64>)> = vec![];
        for n in self.at.keys() {
            let Some((_, rest)) = self.body(*n).split_once("GLOBAL_UNIT_ASSIGNED_CONTEXT") else { continue };
            let Some(list) = rest.trim_start().strip_prefix('(').and_then(|r| r.split_once(')')).map(|r| r.0) else { continue };
            for u in list.trim_start_matches('(').split(',').filter_map(id) {
                let b: String = self.body(u).split_whitespace().collect();
                if b.contains("LENGTH_UNIT()") && !out.iter().any(|o| o.0 == u) {
                    out.push((u, self.length(&b)));
                }
            }
        }
        out
    }

    fn length(&self, b: &str) -> Option<f64> {
        if let Some((_, r)) = b.split_once("SI_UNIT(") {
            let r = r.split_once(')')?.0;
            return Some(match r { ".MILLI.,.METRE." => 1., ".CENTI.,.METRE." => 10., "$,.METRE." => 1000., ".DECI.,.METRE." => 100., ".MICRO.,.METRE." => 1e-3, _ => return None });
        }
        // CONVERSION_BASED_UNIT('INCH',#n): n is so many of another unit.
        let (_, r) = b.split_once("CONVERSION_BASED_UNIT(")?;
        let m = id(split(r.split_once(')')?.0).get(1)?)?;
        let v: String = self.body(m).split_whitespace().collect();
        let (_, v) = v.split_once("LENGTH_MEASURE(")?;
        let (n, rest) = v.split_once(')')?;
        let of = id(rest.trim_start_matches(',').trim_end_matches(')'))?;
        let of: String = self.body(of).split_whitespace().collect();
        if of.contains("CONVERSION_BASED_UNIT") {
            return None;
        }
        Some(n.parse::<f64>().ok()? * self.length(&of)?)
    }
}

/// What is to be changed: new words for lines, and new lines.
struct Change {
    lines: BTreeMap<u32, String>,
    more: Vec<String>,
    top: u32,
}

impl Change {
    fn new(s: &Step) -> Change {
        Change { lines: BTreeMap::new(), more: vec![], top: s.top() }
    }
    fn add(&mut self, body: String) -> u32 {
        self.top += 1;
        self.more.push(format!("#{}={body};\n", self.top));
        self.top
    }
    fn write(&self, s: &Step) -> String {
        let mut out = String::with_capacity(s.text.len() + 4096);
        let mut from = 0;
        let mut places: Vec<(usize, usize, &str)> = self.lines.iter().filter_map(|(n, b)| s.at.get(n).map(|r| (r.0, r.1, b.as_str()))).collect();
        places.sort_unstable();
        for (a, z, b) in places {
            out += &s.text[from..a];
            out += b;
            from = z;
        }
        out += &s.text[from..s.end];
        self.more.iter().for_each(|m| out += m);
        out + &s.text[s.end..]
    }
    /// The same line with one of its values changed.
    fn set(&mut self, s: &Step, n: u32, which: usize, to: String) -> Result<(), String> {
        let now = self.lines.get(&n).cloned().unwrap_or_else(|| s.body(n).to_string());
        let (name, rest) = now.split_once('(').ok_or("a line of the STEP file cannot be changed.")?;
        let mut a: Vec<String> = split(rest.trim().strip_suffix(')').unwrap_or(rest)).into_iter().map(str::to_string).collect();
        *a.get_mut(which).ok_or("a line of the STEP file has too few values.")? = to;
        self.lines.insert(n, format!("{}({})", name.trim(), a.join(",")));
        Ok(())
    }
}

/// Volume (mm3) of a file that has to be read whole and to close.
fn volume(text: &str) -> Result<f64, String> {
    let m = quarter_solid::read("part.step", text.as_bytes())?;
    if m.missing > 0 {
        return Err(format!("{} of its faces cannot be read", m.missing));
    }
    let s = quarter_solid::Shape::new(m);
    if s.loose > 0 {
        return Err("it does not close".into());
    }
    Whole::of(&s).volume.ok_or("it holds no volume".into())
}

/// Points along an edge, close enough that nothing of a thousandth of its size is missed.
fn samples(s: &Step, e: &Edge) -> Result<Vec<V>, String> {
    let (p, q) = s.vertex(e.from).zip(s.vertex(e.to)).ok_or("an edge has no ends.")?;
    match s.one(e.curve) {
        Some(("LINE", _)) => Ok((0..=2000).map(|i| along(p, sub(q, p), i as f64 / 2000.)).collect()),
        Some(("CIRCLE", a)) => {
            let (c, z, x) = a.get(1).and_then(|p| id(p)).and_then(|p| s.place(p)).ok_or("a circle has no place.")?;
            let r: f64 = a.get(2).and_then(|r| r.parse().ok()).ok_or("a circle has no radius.")?;
            let (from, to) = arc(p, q, c, z, x);
            let y = cross(z, x);
            Ok((0..=2000).map(|i| (from + (to - from) * i as f64 / 2000.).sin_cos()).map(|(u, v)| along(along(c, x, r * v), y, r * u)).collect())
        }
        _ => Err("an edge near it is neither straight nor round, so it is not known whether the change runs into it.".into()),
    }
}

/// From where to where an arc goes about its axis. One that ends where it begins goes all the way round.
fn arc(p: V, q: V, c: V, z: V, x: V) -> (f64, f64) {
    let y = cross(z, x);
    let turn = |p: V| dot(sub(p, c), y).atan2(dot(sub(p, c), x));
    let (from, mut to) = (turn(p), turn(q));
    while to <= from + 1e-9 {
        to += 2. * PI;
    }
    (from, to)
}

/// The nearest that an edge comes to an axis, between two heights along it.
fn near(s: &Step, e: &Edge, at: V, z: V, lo: f64, hi: f64) -> Result<f64, String> {
    Ok(samples(s, e)?.iter().filter(|p| { let h = dot(sub(**p, at), z); h > lo - 1e-7 && h < hi + 1e-7 }).map(|p| len(cross(sub(*p, at), z))).fold(f64::MAX, f64::min))
}

fn hole(s: &Step, spot: V, wide: f64, unit: f64) -> Result<(Change, Vec<String>, f64), String> {
    let faces = s.solid()?;
    let r = wide / 2. / unit;
    let spot = spot.map(|v| v / unit);
    let round = |f: &Face| -> Option<(V, V, f64)> {
        let a = s.args(f.surface, "CYLINDRICAL_SURFACE")?;
        let (p, z, _) = s.place(id(a.get(1)?)?)?;
        Some((p, z, a.get(2)?.parse().ok()?))
    };
    // The walls that look at their axis, and whose axis passes the spot.
    let mine: Vec<(&Face, V, V, f64)> = faces.iter().filter(|f| !f.same).filter_map(|f| round(f).map(|(p, z, r)| (f, p, z, r))).filter(|(_, p, z, _)| len(cross(sub(spot, *p), *z)) < 1e-3 / unit).collect();
    let Some((_, at, z, old)) = mine.first().map(|m| (m.0, m.1, m.2, m.3)) else { return Err("no round hole has its axis through that point.".into()) };
    if mine.iter().any(|m| (m.3 - old).abs() > 1e-9 * old) {
        return Err("holes of several widths have their axis through that point (a stepped hole). It is not changed here.".into());
    }
    if (r - old).abs() <= 1e-9 * old {
        return Err("the hole has that diameter already.".into());
    }
    let walls: HashSet<u32> = mine.iter().map(|m| m.0.id).collect();
    let edges: HashSet<u32> = mine.iter().flat_map(|m| m.0.loops.iter().flatten().map(|e| e.0)).collect();
    let mut c = Change::new(s);
    let mut done: HashSet<u32> = HashSet::new();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for n in &edges {
        let e = s.edge(*n).ok_or("an edge of the hole cannot be read.")?;
        let (name, a) = s.one(e.curve).ok_or("an edge of the hole has no curve.")?;
        match name {
            "CIRCLE" => {
                let (p, n, _) = a.get(1).and_then(|p| id(p)).and_then(|p| s.place(p)).ok_or("a circle of the hole has no place.")?;
                let was: f64 = a.get(2).and_then(|r| r.parse().ok()).ok_or("a circle of the hole has no radius.")?;
                if dot(n, z).abs() < 1. - 1e-9 || len(cross(sub(p, at), z)) > 1e-6 * old || (was - old).abs() > 1e-6 * old {
                    return Err("an end of the hole is not a circle square to its axis.".into());
                }
                c.set(s, e.curve, 2, real(r))?;
            }
            "LINE" => {
                let p = a.get(1).and_then(|p| id(p)).ok_or("a line of the hole has no point.")?;
                move_out(s, &mut c, &mut done, p, at, z, old, r)?;
            }
            _ => return Err("an end of the hole is neither round nor straight (it goes through a curved face). It is not changed here.".into()),
        }
        // The pictures of the curve on each face are of the old size, so the edge names the curve in space itself.
        c.set(s, *n, 3, format!("#{}", e.curve))?;
        for v in [e.from, e.to] {
            let p = s.args(v, "VERTEX_POINT").and_then(|a| id(a.get(1)?)).ok_or("a corner of the hole has no point.")?;
            move_out(s, &mut c, &mut done, p, at, z, old, r)?;
            let h = dot(sub(s.vertex(v).ok_or("a corner of the hole has no place.")?, at), z);
            (lo, hi) = (lo.min(h), hi.max(h));
        }
    }
    for f in &faces {
        if walls.contains(&f.id) {
            c.set(s, f.surface, 2, real(r))?;
            continue;
        }
        let touches = f.loops.iter().flatten().any(|e| edges.contains(&e.0));
        if touches {
            let n = s.args(f.surface, "PLANE").and_then(|a| id(a.get(1)?)).and_then(|p| s.place(p)).ok_or("the hole ends in a face that is not flat: a countersink, a round or a curved face. It is not changed here.")?.1;
            if dot(n, z).abs() < 1. - 1e-9 {
                return Err("the hole ends in a face that is not square to it.".into());
            }
        }
    }
    // Nothing else may stand in the way of a hole that gets wider.
    if r > old {
        for f in faces.iter().filter(|f| !walls.contains(&f.id)) {
            for e in f.loops.iter().flatten().filter(|e| !edges.contains(&e.0)) {
                let far = near(s, &s.edge(e.0).ok_or("an edge cannot be read.")?, at, z, lo, hi)?;
                if far <= r * (1. + 1e-3) {
                    return Err(format!("a hole of {} mm runs into an edge {} mm from its axis.", number(wide), number(far * unit)));
                }
            }
        }
    }
    // A wall of another axis can stand between two edges: the volume, worked out below, shows it.
    let depth = (hi - lo) * unit;
    let taken = PI * (wide * wide / 4. - (old * unit).powi(2)) * depth;
    Ok((c, vec![format!("the hole of {} mm, {} mm deep, is now {} mm wide", number(2. * old * unit), number(depth), number(wide))], -taken))
}

/// A point on the wall, moved straight out from the axis to the new radius. A point that other lines use too is still a point of the wall.
fn move_out(s: &Step, c: &mut Change, done: &mut HashSet<u32>, p: u32, at: V, z: V, old: f64, r: f64) -> Result<(), String> {
    if !done.insert(p) {
        return Ok(());
    }
    let q = s.numbers(p, "CARTESIAN_POINT").ok_or("a point of the hole has no place.")?;
    let on = along(at, z, dot(sub(q, at), z));
    let out = sub(q, on);
    if (len(out) - old).abs() > 1e-5 * old {
        return Err("a point of the hole does not lie on its wall.".into());
    }
    c.set(s, p, 1, triple(along(on, out, r / len(out))))
}

fn push(s: &Step, look: V, height: f64, by: f64, unit: f64) -> Result<(Change, Vec<String>, f64), String> {
    let faces = s.solid()?;
    let l = len(look);
    if l == 0. || by == 0. {
        return Err("the direction or the move is 0.".into());
    }
    let n = look.map(|v| v / l);
    let (height, d) = (height / unit, by / unit);
    let mut found = vec![];
    for f in &faces {
        let Some((p, z, _)) = s.args(f.surface, "PLANE").and_then(|a| id(a.get(1)?)).and_then(|p| s.place(p)) else { continue };
        let out = if f.same { z } else { z.map(|v| -v) };
        if dot(out, n) > 1. - 1e-9 && (dot(p, n) - height).abs() < 1e-4 / unit {
            found.push((f, p));
        }
    }
    let [(face, p)] = found[..] else { return Err(format!("{} flat faces look that way at {} mm. One is needed.", found.len(), number(height * unit))) };
    let own: HashSet<u32> = face.loops.iter().flatten().map(|e| e.0).collect();
    let mut c = Change::new(s);
    let mut corners: HashSet<u32> = HashSet::new();
    let to = |p: V| along(p, n, d);
    // A placement of its own for all that moves, since other lines may share the old one.
    let moved = |c: &mut Change, place: u32| -> Result<u32, String> {
        let a = s.args(place, "AXIS2_PLACEMENT_3D").ok_or("a placement cannot be read.")?;
        let p = s.place(place).ok_or("a placement cannot be read.")?.0;
        let q = c.add(format!("CARTESIAN_POINT('',{})", triple(to(p))));
        Ok(c.add(format!("AXIS2_PLACEMENT_3D('',#{q},{},{})", a.get(2).unwrap_or(&"$"), a.get(3).unwrap_or(&"$"))))
    };
    for e in &own {
        let edge = s.edge(*e).ok_or("an edge of the face cannot be read.")?;
        let (name, a) = s.one(edge.curve).ok_or("an edge of the face has no curve.")?;
        let new = match name {
            "LINE" => {
                let p = a.get(1).and_then(|p| id(p)).and_then(|p| s.numbers(p, "CARTESIAN_POINT")).ok_or("a line has no point.")?;
                let q = c.add(format!("CARTESIAN_POINT('',{})", triple(to(p))));
                c.add(format!("LINE('',#{q},{})", a.get(2).ok_or("a line has no direction.")?))
            }
            "CIRCLE" => {
                let q = moved(&mut c, a.get(1).and_then(|p| id(p)).ok_or("a circle has no place.")?)?;
                c.add(format!("CIRCLE('',#{q},{})", a.get(2).ok_or("a circle has no radius.")?))
            }
            _ => return Err("the face has an edge that is neither straight nor round.".into()),
        };
        c.set(s, *e, 3, format!("#{new}"))?;
        corners.extend([edge.from, edge.to]);
    }
    for v in &corners {
        let q = c.add(format!("CARTESIAN_POINT('',{})", triple(to(s.vertex(*v).ok_or("a corner has no place.")?))));
        c.set(s, *v, 1, format!("#{q}"))?;
    }
    let place = s.args(face.surface, "PLANE").and_then(|a| id(a.get(1)?)).ok_or("the plane has no place.")?;
    let q = moved(&mut c, place)?;
    let plane = c.add(format!("PLANE('',#{q})"));
    c.set(s, face.id, 2, format!("#{plane}"))?;
    let level = dot(p, n);
    let mut unwrapped: HashSet<u32> = own.clone();
    for f in faces.iter().filter(|f| f.id != face.id) {
        let all: Vec<u32> = f.loops.iter().flatten().map(|e| e.0).collect();
        if all.iter().any(|e| own.contains(e)) {
            // What stands on the face has to run along the way it moves.
            let (name, a) = s.one(f.surface).ok_or("a face has no surface.")?;
            let way = a.get(1).and_then(|p| id(p)).and_then(|p| s.place(p)).map(|p| dot(p.1, n).abs());
            let straight = match (name, way) { ("PLANE", Some(w)) => w < 1e-9, ("CYLINDRICAL_SURFACE", Some(w)) => w > 1. - 1e-9, _ => false };
            if !straight {
                return Err("a face beside it leans, or is rounded into it. Only a face whose sides run straight along the move is moved.".into());
            }
        }
        for e in all {
            let edge = s.edge(e).ok_or("an edge cannot be read.")?;
            let (a, b) = s.vertex(edge.from).zip(s.vertex(edge.to)).ok_or("an edge has no ends.")?;
            let (on_a, on_b) = (corners.contains(&edge.from), corners.contains(&edge.to));
            if own.contains(&e) {
                continue;
            }
            // Between where the face was and where it goes nothing else may be: no end of an edge that leaves it, and no other edge.
            let there = if on_a { vec![b] } else if on_b { vec![a] } else { samples(s, &edge)? };
            if let Some(h) = there.iter().map(|q| dot(*q, n) - level).find(|h| *h > d.min(0.) - 1e-7 && *h < d.max(0.) + 1e-7) {
                return Err(format!("the part has an edge {} mm from the face, which the move of {} mm would reach.", number(h.abs() * unit), number(by)));
            }
            if on_a && on_b {
                return Err("an edge that is not of the face joins two of its corners.".into());
            }
            if on_a != on_b {
                if s.one(edge.curve).is_none_or(|o| o.0 != "LINE") || len(cross(sub(b, a), n)) > 1e-7 * len(sub(b, a)) {
                    return Err("an edge that leaves the face does not run straight along the move.".into());
                }
                // Its picture on the faces beside it keeps its line, and only the ends move along it.
                if unwrapped.insert(e) {
                    c.set(s, e, 3, format!("#{}", edge.curve))?;
                }
            }
        }
    }
    Ok((c, vec![format!("the face at {} mm is now at {} mm", number(height * unit), number(height * unit + by))], by))
}

fn unit_of(s: &Step) -> Result<f64, String> {
    match s.lengths()[..] {
        [(_, Some(u))] => Ok(u),
        [] => Err("the file does not say its unit of length. Run statics step-clean with --unit first.".into()),
        _ => Err("the file has several units of length, or one that is not known here.".into()),
    }
}

pub const EDIT: &str = "usage: statics step-edit IN.step --hole \"X Y Z\" --diameter \"8 mm\" --to OUT.step\n       statics step-edit IN.step --face \"0 0 1\" --at \"10 mm\" --by \"5 mm\" --to OUT.step   [--json]";

fn three(name: &str, s: &str) -> Result<V, String> {
    crate::job::three(name, 0, s).map_err(|e| e.replace("line 0: ", ""))
}

pub fn edit_cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, EDIT, &["--hole", "--diameter", "--face", "--at", "--by", "--to"])?;
        let to = a.get("--to").ok_or(EDIT)?;
        let mm = |k: &str| a.get(k).ok_or_else(|| format!("{k} is needed.\n{EDIT}")).and_then(|v| quantity(k, v, Kind::LENGTH)).map(|v| v * 1e3);
        let text = crate::verdict::read_file(&a.file)?;
        let s = Step::read(&text)?;
        let unit = unit_of(&s)?;
        let before = volume(&text).map_err(|e| format!("{}: {e}", a.file))?;
        let mut j = Job::new(format!("Change of {}", crate::more_a::file_name(&a.file)));
        let (change, lines, more) = match (a.get("--hole"), a.get("--face")) {
            (Some(h), None) => {
                let wide = mm("--diameter")?;
                if wide <= 0. {
                    return Err("--diameter has to be more than 0.".into());
                }
                let (c, l, v) = hole(&s, three("--hole", h)?, wide, unit)?;
                (c, l, Some(v))
            }
            (None, Some(f)) => {
                let (c, l, _) = push(&s, three("--face", f)?, mm("--at")?, mm("--by")?, unit)?;
                (c, l, None)
            }
            _ => return Err(EDIT.into()),
        };
        let new = change.write(&s);
        let after = volume(&new).map_err(|e| format!("the changed part is not sound: {e}. Nothing was written."))?;
        j.lines = lines;
        j.value("volume before", before, "mm³");
        j.value("volume after", after, "mm³");
        if let Some(want) = more {
            // Round walls are measured by flat pieces, a little off the round.
            let got = after - before;
            if (got - want).abs() > 0.02 * want.abs() + 1e-6 * before {
                return Err(format!("the changed part is not sound: the hole should change the volume by {} mm³ and it changes by {}. Nothing was written.", number(want), number(got)));
            }
        }
        write_new(Path::new(to), new.as_bytes())?;
        j.checks.push(pass("the changed part closes and was written", to));
        j.notes.push("Only the shape was changed: tolerances, notes and pictures in the file that speak of the old size were not. A free face between edges that the change could cut is not looked for: view the part before it is used.".into());
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(bad)
}

/// The middle of an edge, to tell two edges between the same corners apart.
fn middle(s: &Step, e: &Edge) -> Option<V> {
    let (p, q) = (s.vertex(e.from)?, s.vertex(e.to)?);
    let (name, a) = s.one(e.curve)?;
    match name {
        "LINE" => Some([0, 1, 2].map(|k| (p[k] + q[k]) / 2.)),
        "CIRCLE" => {
            let (c, z, x) = s.place(id(a.get(1)?)?)?;
            let r: f64 = a.get(2)?.parse().ok()?;
            let (y, (from, to)) = (cross(z, x), arc(p, q, c, z, x));
            let (u, v) = ((from + to) / 2.).sin_cos();
            Some(along(along(c, x, r * v), y, r * u))
        }
        _ => None,
    }
}

/// The faces of a surface model sewn into one closed shell, or where it stays open.
fn sew(s: &Step, c: &mut Change, model: u32, within: f64) -> Result<Result<usize, Vec<V>>, String> {
    let shells = s.args(model, "SHELL_BASED_SURFACE_MODEL").and_then(|a| Some(ids(a.get(1)?))).unwrap_or_default();
    let mut faces = vec![];
    for shell in &shells {
        let (name, a) = s.one(*shell).ok_or("a shell cannot be read.")?;
        if name != "OPEN_SHELL" && name != "CLOSED_SHELL" {
            return Err(format!("a shell of the kind {name} is not read here."));
        }
        for f in ids(a.get(1).ok_or("a shell has no faces.")?) {
            faces.push(s.face(f).ok_or_else(|| format!("the face #{f} is written in a way that is not read here."))?);
        }
    }
    if faces.is_empty() {
        return Err("the surface model has no faces.".into());
    }
    // Corners at one place become the first of them, and edges between the same corners through the same middle become one.
    let mut corners: Vec<(u32, V)> = vec![];
    let mut same: HashMap<u32, u32> = HashMap::new();
    let mut edges: Vec<(u32, u32, u32, Option<V>)> = vec![];
    // For each edge of the file: the one it became, and whether it runs the same way.
    let mut became: HashMap<u32, (u32, bool)> = HashMap::new();
    let mut uses: HashMap<u32, Vec<bool>> = HashMap::new();
    for (n, forward) in faces.iter().flat_map(|f| f.loops.iter().flatten()) {
        if !became.contains_key(n) {
            let e = s.edge(*n).ok_or("an edge cannot be read.")?;
            for v in [e.from, e.to] {
                if !same.contains_key(&v) {
                    let p = s.vertex(v).ok_or("a corner has no place.")?;
                    let first = corners.iter().find(|c| len(sub(c.1, p)) <= within).map(|c| c.0);
                    if first.is_none() {
                        corners.push((v, p));
                    }
                    same.insert(v, first.unwrap_or(v));
                }
            }
            let (p, q) = (same[&e.from], same[&e.to]);
            let m = middle(s, &e);
            let twin = edges.iter().find(|x| ((x.1, x.2) == (p, q) || (x.2, x.1) == (p, q)) && x.3.zip(m).is_some_and(|(a, b)| len(sub(a, b)) <= 2. * within));
            // The ends told by `edge` are along the curve. The edge itself may run against it.
            let against = s.args(*n, "EDGE_CURVE").is_some_and(|a| a.get(4).is_some_and(|x| *x == ".F."));
            match twin {
                Some(t) => {
                    let other = s.args(t.0, "EDGE_CURVE").is_some_and(|a| a.get(4).is_some_and(|x| *x == ".F."));
                    // A whole circle has one corner only: there the way round is told by its axis.
                    let axis = |n: u32| s.edge(n).and_then(|e| s.args(e.curve, "CIRCLE")).and_then(|a| id(a.get(1)?)).and_then(|p| s.place(p)).map(|p| p.1);
                    let along_it = if p == q { axis(*n).zip(axis(t.0)).ok_or("a closed edge that is no circle cannot be sewn.").map(|(a, b)| dot(a, b) > 0.)? } else { t.1 == p };
                    became.insert(*n, (t.0, along_it == (against == other)));
                }
                None => {
                    edges.push((*n, p, q, m));
                    became.insert(*n, (*n, true));
                    let (a, z) = if against { (q, p) } else { (p, q) };
                    c.set(s, *n, 1, format!("#{a}"))?;
                    c.set(s, *n, 2, format!("#{z}"))?;
                }
            }
        }
        let (to, way) = became[n];
        uses.entry(to).or_default().push(*forward == way);
    }
    let open: Vec<V> = uses.iter().filter(|u| u.1.len() != 2).filter_map(|u| s.edge(*u.0).and_then(|e| s.vertex(e.from))).collect();
    if !open.is_empty() {
        return Ok(Err(open));
    }
    if uses.values().any(|u| u[0] == u[1]) {
        return Err("two faces beside each other look opposite ways, so inside and outside are not known. Turn them in the CAD program that made them.".into());
    }
    for f in &faces {
        for b in ids(s.args(f.id, "ADVANCED_FACE").ok_or("a face cannot be read.")?[1]) {
            let l = s.one(b).and_then(|o| id(o.1.get(1)?)).ok_or("a face has no loop.")?;
            for o in ids(s.args(l, "EDGE_LOOP").ok_or("a loop cannot be read.")?[1]) {
                let a = s.args(o, "ORIENTED_EDGE").ok_or("an edge of a loop cannot be read.")?;
                let (to, way) = became[&id(a[3]).ok_or("an edge of a loop is not named.")?];
                c.set(s, o, 3, format!("#{to}"))?;
                c.set(s, o, 4, if (a[4] == ".T.") == way { ".T." } else { ".F." }.into())?;
            }
        }
    }
    let list = faces.iter().map(|f| format!("#{}", f.id)).collect::<Vec<_>>().join(",");
    let shell = c.add(format!("CLOSED_SHELL('',({list}))"));
    let name = s.args(model, "SHELL_BASED_SURFACE_MODEL").map_or("''", |a| a[0]);
    c.lines.insert(model, format!("MANIFOLD_SOLID_BREP({name},#{shell})"));
    Ok(Ok(faces.len()))
}

/// Every face of the sewn shell turned round, when it was drawn inside out.
fn turn_round(s: &Step, c: &mut Change, model: u32) -> Result<(), String> {
    for shell in s.args(model, "SHELL_BASED_SURFACE_MODEL").and_then(|a| Some(ids(a.get(1)?))).unwrap_or_default() {
        for f in s.one(shell).and_then(|o| Some(ids(o.1.get(1)?))).unwrap_or_default() {
            let a = s.args(f, "ADVANCED_FACE").ok_or("a face cannot be read.")?;
            let other = |v: &str| if v == ".T." { ".F.".to_string() } else { ".T.".to_string() };
            c.set(s, f, 3, other(a[3]))?;
            for b in ids(a[1]) {
                let v = s.one(b).and_then(|o| o.1.get(2).map(|v| other(v))).ok_or("a loop cannot be read.")?;
                c.set(s, b, 2, v)?;
            }
        }
    }
    Ok(())
}

/// Whether the faces of a solid look inward in the file. The model that is read has them turned round already, so its volume does not tell.
fn inside_out(text: &str) -> Result<bool, String> {
    Ok(quarter_solid::step::read(text)?.turned > 0)
}

const CLEAN: &str = "usage: statics step-clean IN.step [--unit mm|cm|m|in] [--sew \"0.01 mm\"] [--to OUT.step] [--json]";
/// What a file with tolerances and notes on its shape carries.
const PMI: [&str; 12] = ["DIMENSIONAL_SIZE", "DIMENSIONAL_LOCATION", "DATUM", "GEOMETRIC_TOLERANCE", "POSITION_TOLERANCE", "FLATNESS_TOLERANCE", "SURFACE_PROFILE_TOLERANCE", "LINE_PROFILE_TOLERANCE", "PERPENDICULARITY_TOLERANCE", "PARALLELISM_TOLERANCE", "CIRCULAR_RUNOUT_TOLERANCE", "DRAUGHTING_CALLOUT"];

pub fn clean_cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, CLEAN, &["--unit", "--sew", "--to"])?;
        let text = crate::verdict::read_file(&a.file)?;
        let s = Step::read(&text)?;
        let mut c = Change::new(&s);
        let mut j = Job::new(format!("Repair of {}", crate::more_a::file_name(&a.file)));
        // The unit.
        let name = "unit of length";
        let has = s.lengths();
        let told = has.iter().map(|u| u.1.map_or("one that is not known here".to_string(), |v| format!("{} mm", number(v)))).collect::<Vec<_>>().join(", ");
        let mut unit = match has[..] { [(_, Some(u))] => Some(u), _ => None };
        match a.get("--unit") {
            Some(u) => {
                let (body, size) = match u {
                    "mm" => ("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".to_string(), 1.),
                    "cm" => ("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))".to_string(), 10.),
                    "m" => ("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.))".to_string(), 1000.),
                    "in" => {
                        let mm = c.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
                        let by = c.add(format!("LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#{mm})"));
                        let one = c.add("DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.)".into());
                        (format!("(CONVERSION_BASED_UNIT('INCH',#{by})LENGTH_UNIT()NAMED_UNIT(#{one}))"), 25.4)
                    }
                    _ => return Err(format!("--unit is mm, cm, m or in.\n{CLEAN}")),
                };
                if has.is_empty() {
                    let new = c.add(body);
                    let rad = c.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))".into());
                    let sr = c.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())".into());
                    let mut put = 0;
                    for n in s.at.keys() {
                        let b = s.body(*n);
                        if b.starts_with('(') && b.contains("GEOMETRIC_REPRESENTATION_CONTEXT") && !b.contains("GLOBAL_UNIT_ASSIGNED_CONTEXT") {
                            // The parts of such a line stand in the order of the alphabet, so it goes before the last one.
                            let at = b.find(")REPRESENTATION_CONTEXT").or_else(|| b.find(") REPRESENTATION_CONTEXT")).ok_or("the line that should say the unit is written in a way that is not known here.")? + 1;
                            c.lines.insert(*n, format!("{}GLOBAL_UNIT_ASSIGNED_CONTEXT((#{new},#{rad},#{sr})){}", &b[..at], b[at..].trim_start()));
                            put += 1;
                        }
                    }
                    if put == 0 {
                        return Err("the file has no place where its unit can be said.".into());
                    }
                } else {
                    for (n, _) in &has {
                        c.lines.insert(*n, body.clone());
                    }
                }
                unit = Some(size);
                j.lines.push(format!("the unit is now {u} (it was: {}). The numbers stay, so the part changes its size.", if told.is_empty() { "not said" } else { &told }));
                j.checks.push(pass(name, u));
            }
            None => j.checks.push(match has[..] {
                [] => fail(name, "the file does not say it. Say it with --unit."),
                [(_, Some(_))] => pass(name, told),
                _ => fail(name, format!("the shapes have several, or one that is not known: {told}. Say one with --unit if all of them mean the same.")),
            }),
        }
        // Surfaces that should be a solid.
        let name = "every body is a solid";
        let models = s.each("SHELL_BASED_SURFACE_MODEL");
        let solids = s.each("MANIFOLD_SOLID_BREP").len() + s.each("BREP_WITH_VOIDS").len();
        if models.is_empty() {
            j.checks.push(if solids > 0 { pass(name, format!("{solids} solids")) } else { fail(name, "the file holds neither a solid nor a surface model.") });
        } else if let Some(unit) = unit {
            let within = a.get("--sew").map_or(Ok(1e-5), |w| quantity("--sew", w, Kind::LENGTH))? * 1e3 / unit;
            if !(within > 0.) {
                return Err("--sew has to be more than 0.".into());
            }
            let mut open = vec![];
            for m in &models {
                match sew(&s, &mut c, *m, within)? {
                    Ok(n) => j.lines.push(format!("{n} surfaces were sewn into a solid")),
                    Err(p) => open.push(format!("{} edges have no face beside them, one at {} mm", p.len(), p[0].map(|v| number(v * unit)).join(" "))),
                }
            }
            if open.is_empty() {
                for n in s.each("MANIFOLD_SURFACE_SHAPE_REPRESENTATION") {
                    let b = s.body(n);
                    c.lines.insert(n, b.replacen("MANIFOLD_SURFACE_SHAPE_REPRESENTATION", "ADVANCED_BREP_SHAPE_REPRESENTATION", 1));
                }
                if inside_out(&c.write(&s))? {
                    if models.len() + solids > 1 {
                        return Err("a body is inside out, and the file holds several. Repair them one by one.".into());
                    }
                    turn_round(&s, &mut c, models[0])?;
                    j.lines.push("the faces looked inward and were turned round".into());
                }
                let v = volume(&c.write(&s)).map_err(|e| format!("the sewn part is not sound: {e}. Nothing was written."))?;
                j.value("volume", v, "mm³");
                j.checks.push(pass(name, format!("{} surface models closed", models.len())));
            } else {
                // Half a repair is none: the surfaces stay as they were.
                c.lines.retain(|n, _| has.iter().any(|h| h.0 == *n) || s.body(*n).contains("GEOMETRIC_REPRESENTATION_CONTEXT"));
                j.checks.push(fail(name, format!("{}. A face is missing, or the gap is wider than --sew.", open.join("; "))));
            }
        } else {
            j.checks.push(Check::not_checked(name, "the unit is not known, so it is not known what is near."));
        }
        // Tolerances and notes.
        let name = "tolerances and notes in the model";
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for n in s.at.keys() {
            let b = s.body(*n);
            for p in PMI {
                // As a word of its own: "DATUM" is not "DATUM_FEATURE", and "(" may stand after a line break.
                if b.match_indices(p).any(|(i, _)| b[i + p.len()..].trim_start().starts_with('(') && !b[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')) {
                    *count.entry(p).or_default() += 1;
                }
            }
        }
        let schema = text.split_once("FILE_SCHEMA").map(|x| x.1.chars().take(80).collect::<String>().to_uppercase()).unwrap_or_default();
        j.checks.push(if count.is_empty() {
            Check::not_checked(name, format!("the file has none{}. If the sender had them they were lost on the way: ask for AP242 with PMI, or for the drawing.", if schema.contains("AP242") { "" } else { ", and its form is not AP242" }))
        } else {
            pass(name, count.iter().map(|(n, k)| format!("{k} {}", n.replace('_', " ").to_lowercase())).collect::<Vec<_>>().join(", "))
        });
        if let Some(to) = a.get("--to") {
            if c.lines.is_empty() && c.more.is_empty() {
                j.lines.push("nothing was to be repaired, so no file was written".into());
            } else {
                write_new(Path::new(to), c.write(&s).as_bytes())?;
                j.lines.push(format!("written to {to}"));
            }
        }
        j.notes.push("The unit is what the file says, not what it means: hold one size against the drawing. Tolerances are counted here and not compared with a drawing.".into());
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(bad)
}
