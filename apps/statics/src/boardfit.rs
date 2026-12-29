//! Row 131: a circuit board handed over from electrical to mechanical design: `statics board-fit FILE.boardfit [--outline OUT.dxf] [--json]`.
//!
//! The board comes as IDF 3.0 or 2.0, the pair of text files that board programs export: the board (.emn, .brd) with its outline, holes and
//! places, and the library (.emp, .lib) with the outline and height of every part. The housing is typed:
//! ```text
//! statics board fit 1
//! board = main.emn
//! library = main.emp
//! gap = 0.5 mm                                the least room between anything of the board and the housing
//! room = x 0 mm to 104 mm, y 0 mm to 64 mm, height 20 mm      the inside of the housing, its floor at 0
//! board at = x 2 mm, y 2 mm, z 5 mm           where the board's own origin goes, and the height of its underside
//! post = P1: x 6 mm, y 6 mm, screw 3 mm, outside 6 mm         reaches from the floor to the board
//! low roof = display: x 20 mm to 60 mm, y 10 mm to 40 mm, height 12 mm
//! opening = USB: part J1, wall right, from 20 mm, to 30 mm, bottom 5 mm, top 11 mm, reach 2 mm
//! end of the board fit
//! ```
//! `reach`: how far the face of the connector may stand from the wall. Walls are left, right (x), front, back (y).

use std::collections::BTreeMap;
use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::job::{read_text, Job};
use crate::roundout::{get, get_pos, named, need};
use crate::shop::{fail, pass, write_new};
use crate::verdict::{bad, parse_args, Check};

type P = (f64, f64);

/// The words of a line, where "two words" in quotes are one.
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut now, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
            any = true;
        } else if c.is_whitespace() && !quoted {
            if any || !now.is_empty() {
                out.push(std::mem::take(&mut now));
            }
            any = false;
        } else {
            now.push(c);
        }
    }
    if any || !now.is_empty() {
        out.push(now);
    }
    out
}

/// The sections of an IDF file: name with its words, and its lines.
type Section = (Vec<String>, Vec<(usize, Vec<String>)>);

fn sections(text: &str) -> Result<Vec<Section>, String> {
    let mut out: Vec<Section> = vec![];
    let mut open: Option<Section> = None;
    for (n, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(name) = l.strip_prefix(".END_") {
            let s = open.take().ok_or_else(|| format!("line {}: .END_{name} ends nothing.", n + 1))?;
            if !s.0[0].eq_ignore_ascii_case(name.trim()) {
                return Err(format!("line {}: .{} ends with .END_{name}.", n + 1, s.0[0]));
            }
            out.push(s);
        } else if let Some(name) = l.strip_prefix('.') {
            if open.is_some() {
                return Err(format!("line {}: a section begins inside another one.", n + 1));
            }
            let mut w = cells(name);
            if w.is_empty() {
                return Err(format!("line {}: a section without a name.", n + 1));
            }
            w[0] = w[0].to_uppercase();
            open = Some((w, vec![]));
        } else if let Some(s) = open.as_mut() {
            s.1.push((n + 1, cells(l)));
        } else {
            return Err(format!("line {}: \"{l}\" stands in no section. Only IDF files are read.", n + 1));
        }
    }
    if let Some(s) = open {
        return Err(format!("the section .{} does not end, so the file may be cut.", s.0[0]));
    }
    Ok(out)
}

fn num(line: usize, w: &[String], k: usize) -> Result<f64, String> {
    bare("value", line, w.get(k).ok_or_else(|| format!("line {line}: a value is missing."))?)
}

/// Loops of "label x y angle": straight for 0, a full circle for 360 (centre, then a point on it), an arc with this angle in between.
fn loops(rows: &[(usize, Vec<String>)], mm: f64) -> Result<Vec<Vec<P>>, String> {
    let mut all: BTreeMap<String, Vec<(P, f64)>> = BTreeMap::new();
    for (n, w) in rows {
        if w.len() != 4 {
            return Err(format!("line {n}: a point of an outline is a label, x, y and an angle."));
        }
        all.entry(w[0].clone()).or_default().push(((num(*n, w, 1)? * mm, num(*n, w, 2)? * mm), num(*n, w, 3)?));
    }
    let mut out = vec![];
    // The label 0 is the outline itself and comes first.
    for (label, v) in all {
        let mut p: Vec<P> = vec![];
        if v.len() == 2 && v[1].1.abs() == 360. {
            let (c, on) = (v[0].0, v[1].0);
            let r = (on.0 - c.0).hypot(on.1 - c.1);
            // A little outside, so that no part of the circle is lost.
            let r = r / (std::f64::consts::PI / 72.).cos();
            p.extend((0..72).map(|i| { let a = i as f64 * std::f64::consts::PI / 36.; (c.0 + r * a.cos(), c.1 + r * a.sin()) }));
        } else {
            if v.len() < 4 {
                return Err(format!("the loop {label} of an outline has fewer than three sides."));
            }
            for w in v.windows(2) {
                let (a, b, turn) = (w[0].0, w[1].0, w[1].1.to_radians());
                p.push(a);
                if turn != 0. {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let up = 0.5 / (turn / 2.).tan();
                    let c = ((a.0 + b.0) / 2. - dy * up, (a.1 + b.1) / 2. + dx * up);
                    let n = (turn.abs().to_degrees() / 5.).ceil() as usize;
                    let from = (a.1 - c.1).atan2(a.0 - c.0);
                    let r = (a.0 - c.0).hypot(a.1 - c.1);
                    p.extend((1..n).map(|i| { let t = from + turn * i as f64 / n as f64; (c.0 + r * t.cos(), c.1 + r * t.sin()) }));
                }
            }
            let (first, last) = (v[0].0, v[v.len() - 1].0);
            if (first.0 - last.0).hypot(first.1 - last.1) > 0.01 {
                return Err(format!("the loop {label} of an outline does not close."));
            }
        }
        out.push(p);
    }
    Ok(out)
}

#[derive(Debug)]
pub struct Hole {
    pub at: P,
    pub across: f64,
}

#[derive(Debug)]
pub struct Part {
    pub name: String,
    /// Package and part number: the key in the library.
    pub kind: (String, String),
    pub at: P,
    pub lift: f64,
    pub turn: f64,
    pub top: bool,
    pub placed: bool,
}

pub struct Board {
    pub thick: f64,
    pub outline: Vec<Vec<P>>,
    pub holes: Vec<Hole>,
    pub parts: Vec<Part>,
}

fn millimetres(s: &str, line: usize) -> Result<f64, String> {
    match s.to_uppercase().as_str() {
        "MM" => Ok(1.),
        "THOU" => Ok(0.0254),
        "TNM" => Ok(1e-5),
        o => Err(format!("line {line}: the unit {o} is not MM or THOU.")),
    }
}

/// The board file. All in millimetres.
pub fn board(text: &str) -> Result<Board, String> {
    let all = sections(text)?;
    let head = all.iter().find(|s| s.0[0] == "HEADER").ok_or("there is no .HEADER: this is no IDF file.")?;
    let [(_, first), (line, second), ..] = &head.1[..] else { return Err("the .HEADER has two lines.".into()) };
    if !first.first().is_some_and(|w| w.eq_ignore_ascii_case("BOARD_FILE") || w.eq_ignore_ascii_case("PANEL_FILE")) {
        return Err("this is no board file of IDF: its header does not say BOARD_FILE.".into());
    }
    let mm = millimetres(second.last().map_or("", String::as_str), *line)?;
    let o = all.iter().find(|s| ["BOARD_OUTLINE", "PANEL_OUTLINE"].contains(&s.0[0].as_str())).ok_or("the file has no .BOARD_OUTLINE.")?;
    let Some(((n, t), rest)) = o.1.split_first() else { return Err("the .BOARD_OUTLINE is empty.".into()) };
    let thick = num(*n, t, 0)? * mm;
    if thick <= 0. {
        return Err(format!("line {n}: the board has no thickness."));
    }
    let mut holes = vec![];
    for (n, w) in all.iter().filter(|s| s.0[0] == "DRILLED_HOLES").flat_map(|s| &s.1) {
        holes.push(Hole { across: num(*n, w, 0)? * mm, at: (num(*n, w, 1)? * mm, num(*n, w, 2)? * mm) });
    }
    let mut parts = vec![];
    for s in all.iter().filter(|s| s.0[0] == "PLACEMENT") {
        for pair in s.1.chunks(2) {
            let [(a, w), (b, v)] = pair else { return Err("the .PLACEMENT ends inside a part: the file may be cut.".into()) };
            if w.len() < 3 {
                return Err(format!("line {a}: a part is its package, its number and its name."));
            }
            // Version 2 has no mounting offset: x, y, rotation, side, status.
            let old = v.len() == 5;
            let k = usize::from(!old);
            let side = v.get(3 + k).ok_or_else(|| format!("line {b}: a place is x, y, offset, rotation, side and status."))?;
            let top = match side.to_uppercase().as_str() { "TOP" => true, "BOTTOM" => false, o => return Err(format!("line {b}: the side {o} is not TOP or BOTTOM.")) };
            parts.push(Part {
                name: w[2].clone(),
                kind: (w[0].clone(), w[1].clone()),
                at: (num(*b, v, 0)? * mm, num(*b, v, 1)? * mm),
                lift: if old { 0. } else { num(*b, v, 2)? * mm },
                turn: num(*b, v, 2 + k)?.to_radians(),
                top,
                placed: !v.get(4 + k).is_some_and(|s| s.eq_ignore_ascii_case("UNPLACED")),
            });
        }
    }
    Ok(Board { thick, outline: loops(rest, mm)?, holes, parts })
}

/// The library: for each package and part number its outline and its height.
pub fn library(text: &str) -> Result<BTreeMap<(String, String), (Vec<P>, f64)>, String> {
    let mut out = BTreeMap::new();
    for s in sections(text)?.iter().filter(|s| ["ELECTRICAL", "MECHANICAL"].contains(&s.0[0].as_str())) {
        let Some(((n, w), rest)) = s.1.split_first() else { return Err("a part of the library is empty.".into()) };
        if w.len() < 4 {
            return Err(format!("line {n}: a part of the library is its package, its number, its unit and its height."));
        }
        let mm = millimetres(&w[2], *n)?;
        // Lines of PROP follow the outline in some files.
        let points: Vec<(usize, Vec<String>)> = rest.iter().filter(|r| !r.1.first().is_some_and(|w| w.eq_ignore_ascii_case("PROP"))).cloned().collect();
        let outline = loops(&points, mm)?.into_iter().next().ok_or_else(|| format!("line {n}: the part has no outline."))?;
        out.insert((w[0].clone(), w[1].clone()), (outline, num(*n, w, 3)? * mm));
    }
    Ok(out)
}

fn to_side(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l > 0. { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0., 1.) } else { 0. };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn sides(v: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()]))
}

fn inside(p: P, v: &[P]) -> bool {
    sides(v).filter(|(a, b)| (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)).count() % 2 == 1
}

/// The least way between two shapes: 0 when they meet.
fn apart(a: &[P], b: &[P]) -> f64 {
    let cross = |p: P, q: P, r: P| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    if inside(a[0], b) || inside(b[0], a) {
        return 0.;
    }
    let mut least = f64::INFINITY;
    for (p, q) in sides(a) {
        for (r, s) in sides(b) {
            if cross(p, q, r) * cross(p, q, s) < 0. && cross(r, s, p) * cross(r, s, q) < 0. {
                return 0.;
            }
            least = least.min(to_side(p, r, s)).min(to_side(r, p, q));
        }
    }
    least
}

fn reach(v: &[P]) -> (P, P) {
    v.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |m, p| ((m.0 .0.min(p.0), m.0 .1.min(p.1)), (m.1 .0.max(p.0), m.1 .1.max(p.1))))
}

fn span(v: &BTreeMap<String, Got>, k: &str, g: &Got) -> Result<(f64, f64), String> {
    let s = need(v, k, g)?;
    let (a, b) = s.1.split_once(" to ").ok_or_else(|| format!("line {}: {k} is 0 mm to 100 mm.", g.0))?;
    let q = |t: &str| field::qty(k, &(g.0, t.into()), Kind::LENGTH).map(|x| x * 1e3);
    let (a, b) = (q(a)?, q(b)?);
    if a >= b { Err(format!("line {}: {k} goes from the smaller to the larger place.", g.0)) } else { Ok((a, b)) }
}

/// A body on the board, in the housing: its shape from above, from which height to which, and whether its shape is only its largest reach.
struct Thing {
    name: String,
    shape: Vec<P>,
    low: f64,
    high: f64,
    rough: bool,
}

pub fn run(text: &str, dir: &Path) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, "statics board fit 1", "end of the board fit", "board fit")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let open = |name: &str| read_text(&quarter_engine::reach::beside(dir, name).to_string_lossy());
    let file = b.need("board", "The IDF board file, .emn or .brd.")?.1;
    let brd = board(&open(&file)?).map_err(|e| format!("{file}: {e}"))?;
    let file = b.need("library", "The IDF library file, .emp or .lib.")?.1;
    let lib = library(&open(&file)?).map_err(|e| format!("{file}: {e}"))?;
    let g = b.need("gap", "The least room between the board and the housing.")?;
    let gap = field::pos("gap", &g, Kind::LENGTH)? * 1e3;
    let mm = |v: &BTreeMap<String, Got>, k: &str, g: &Got| get(v, k, g, Kind::LENGTH).map(|x| x * 1e3);
    // These lines have no name before a colon: one is put there.
    let plain = |g: Got| (g.0, format!("it: {}", g.1));
    let g = plain(b.need("room", "room = x 0 mm to 104 mm, y 0 mm to 64 mm, height 20 mm.")?);
    let (_, v) = named(&g, &["x", "y", "height"])?;
    let (rx, ry, tall) = (span(&v, "x", &g)?, span(&v, "y", &g)?, get_pos(&v, "height", &g, Kind::LENGTH)? * 1e3);
    let g = plain(b.need("board at", "board at = x 2 mm, y 2 mm, z 5 mm.")?);
    let (_, v) = named(&g, &["x", "y", "z"])?;
    let (ox, oy, oz) = (mm(&v, "x", &g)?, mm(&v, "y", &g)?, mm(&v, "z", &g)?);
    let put = |p: &P| (p.0 + ox, p.1 + oy);
    let mut j = Job::new(format!("Board in its housing {title}"));
    let outline: Vec<P> = brd.outline.first().ok_or("the board has no outline.")?.iter().map(put).collect();
    let (lo, hi) = reach(&outline);
    j.value("board, x", hi.0 - lo.0, "mm");
    j.value("board, y", hi.1 - lo.1, "mm");
    j.value("board, thickness", brd.thick, "mm");
    let walls = |lo: P, hi: P| [("left", lo.0 - rx.0), ("right", rx.1 - hi.0), ("front", lo.1 - ry.0), ("back", ry.1 - hi.1)];
    let mut openings = vec![];
    for g in b.many("opening") {
        let (name, v) = named(&g, &["part", "wall", "from", "to", "bottom", "top", "reach"])?;
        openings.push((g, name, v));
    }
    let through: Vec<(String, String)> = openings.iter().filter_map(|o| Some((o.2.get("part")?.1.clone(), o.2.get("wall")?.1.clone()))).collect();
    for (w, room) in walls(lo, hi) {
        j.checks.push(Check::at_least(format!("board to the {w} wall"), room, gap, "mm", format!("{} mm, at least {} mm", number(room), number(gap))));
    }
    // Every part as a body in the housing.
    let mut things: Vec<Thing> = vec![];
    let (under, over) = (oz, oz + brd.thick);
    for p in &brd.parts {
        let label = format!("part {}", p.name);
        if !p.placed {
            j.checks.push(Check::not_checked(label, "it is not placed yet."));
            continue;
        }
        let Some((shape, high)) = lib.get(&p.kind) else {
            j.checks.push(Check::not_checked(label, format!("the library has no {} {}, so its size is not known.", p.kind.0, p.kind.1)));
            continue;
        };
        if *high <= 0. {
            j.checks.push(Check::not_checked(label, "the library gives it no height."));
            continue;
        }
        let (s, c) = p.turn.sin_cos();
        let shape: Vec<P> = if p.top {
            shape.iter().map(|q| put(&(p.at.0 + c * q.0 - s * q.1, p.at.1 + s * q.0 + c * q.1))).collect()
        } else {
            // Programs turn a part on the underside in more than one way: the circle that holds all of them is taken.
            let r = shape.iter().map(|q| q.0.hypot(q.1)).fold(0.0f64, f64::max) / (std::f64::consts::PI / 36.).cos();
            (0..36).map(|i| { let a = i as f64 * std::f64::consts::PI / 18.; put(&(p.at.0 + r * a.cos(), p.at.1 + r * a.sin())) }).collect()
        };
        let (low, high) = if p.top { (over + p.lift, over + p.lift + high) } else { (under - p.lift - high, under - p.lift) };
        things.push(Thing { name: p.name.clone(), shape, low, high, rough: !p.top });
    }
    // A shape that is only the largest reach can pass, and never fails.
    let held = |name: String, room: f64, want: f64, rough: bool, told: String| {
        if rough && room < want { Check::not_checked(name, format!("{told}. That is for the largest reach of a part on the underside: look at it in CAD.")) } else { Check::at_least(name, room, want, "mm", told) }
    };
    let roof = {
        let mut out: Vec<(String, Vec<P>, f64)> = vec![];
        for g in b.many("low roof") {
            let (name, v) = named(&g, &["x", "y", "height"])?;
            let (x, y) = (span(&v, "x", &g)?, span(&v, "y", &g)?);
            out.push((name, vec![(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)], get_pos(&v, "height", &g, Kind::LENGTH)? * 1e3));
        }
        out
    };
    // The bare board, where no part stands on it.
    let mut room = (tall - over, "the roof");
    if under < room.0 {
        room = (under, "the floor");
    }
    for (name, shape, high) in &roof {
        if *high - over < room.0 && apart(&outline, shape) < gap {
            room = (*high - over, name.as_str());
        }
    }
    j.checks.push(Check::at_least("board, up and down", room.0, gap, "mm", format!("{} mm to {}, at least {} mm", number(room.0), room.1, number(gap))));
    let mut least: Option<(f64, String)> = None;
    for t in &things {
        // The lowest of the roof and of every low part that it stands under, or within the gap of.
        let mut above = (tall, "the roof".to_string());
        for (name, shape, high) in &roof {
            if *high < above.0 && apart(&t.shape, shape) < gap {
                above = (*high, name.clone());
            }
        }
        let room = above.0 - t.high;
        let floor = t.low;
        let name = format!("part {}, up and down", t.name);
        let (worst, to) = if room < floor { (room, above.1) } else { (floor, "the floor".to_string()) };
        j.checks.push(held(name, worst, gap, t.rough && to != "the floor" && to != "the roof", format!("{} mm to {to}, at least {} mm", number(worst), number(gap))));
        if least.as_ref().is_none_or(|l| worst < l.0) {
            least = Some((worst, format!("{} to {to}", t.name)));
        }
        let (a, z) = reach(&t.shape);
        for (w, side) in walls(a, z) {
            // A connector goes through its own wall.
            if side < gap && !through.iter().any(|x| x.0 == t.name && x.1 == w) {
                j.checks.push(held(format!("part {} to the {w} wall", t.name), side, gap, t.rough, format!("{} mm, at least {} mm", number(side), number(gap))));
            }
        }
    }
    if let Some((v, at)) = least {
        j.value("least room up and down", v, "mm");
        j.lines.push(format!("least room up and down: {} mm, {at}", number(v)));
    }
    let mut taken: Vec<usize> = vec![];
    for g in b.many("post") {
        let (name, v) = named(&g, &["x", "y", "screw", "outside"])?;
        let (at, screw, outside) = ((mm(&v, "x", &g)?, mm(&v, "y", &g)?), get_pos(&v, "screw", &g, Kind::LENGTH)? * 1e3, get_pos(&v, "outside", &g, Kind::LENGTH)? * 1e3);
        let near = brd.holes.iter().enumerate().map(|(k, h)| { let p = put(&h.at); (k, (p.0 - at.0).hypot(p.1 - at.1), h.across) }).min_by(|a, b| a.1.total_cmp(&b.1));
        let label = format!("post {name}, its hole");
        j.checks.push(match near {
            Some((k, off, across)) if off < outside / 2. => {
                taken.push(k);
                // The screw goes through when its edge stays inside the hole.
                let room = (across - screw) / 2. - off;
                Check::at_least(label, room, 0., "mm", format!("a hole of {} mm, {} mm off, for a screw of {} mm", number(across), number(off), number(screw)))
            }
            Some((_, off, _)) => fail(label, format!("the nearest hole is {} mm away", number(off))),
            None => fail(label, "the board has no hole"),
        });
        let ring: Vec<P> = (0..72).map(|i| { let (r, a) = (outside / 2. / (std::f64::consts::PI / 72.).cos(), i as f64 * std::f64::consts::PI / 36.); (at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect();
        // It stands under the board, so parts on the underside meet it.
        for t in things.iter().filter(|t| t.low < under) {
            let room = apart(&t.shape, &ring);
            if room < gap {
                j.checks.push(held(format!("part {} to post {name}", t.name), room, gap, t.rough, format!("{} mm, at least {} mm", number(room), number(gap))));
            }
        }
    }
    if taken.is_empty() {
        j.checks.push(Check::not_checked("posts", "no post holds the board: post = P1: x 6 mm, y 6 mm, screw 3 mm, outside 6 mm."));
    }
    for (g, name, v) in &openings {
        let part = &need(v, "part", g)?.1;
        let wall = need(v, "wall", g)?.1.as_str();
        let label = format!("opening {name}");
        let (from, to, bottom, top, far) = (mm(v, "from", g)?, mm(v, "to", g)?, mm(v, "bottom", g)?, mm(v, "top", g)?, mm(v, "reach", g)?);
        let Some(t) = things.iter().find(|t| t.name == *part) else {
            j.checks.push(Check::not_checked(label, format!("{part} is not on the board, or its size is not known.")));
            continue;
        };
        let (a, z) = reach(&t.shape);
        let (side, along) = match wall { "left" => (a.0 - rx.0, (a.1, z.1)), "right" => (rx.1 - z.0, (a.1, z.1)), "front" => (a.1 - ry.0, (a.0, z.0)), "back" => (ry.1 - z.1, (a.0, z.0)), o => return Err(format!("line {}: the wall is left, right, front or back, not \"{o}\".", g.0)) };
        j.checks.push(held(format!("{label}, the plug reaches it"), far - side, 0., t.rough, format!("the face stands {} mm inside the wall, at most {} mm", number(side), number(far))));
        let room = (along.0 - from).min(to - along.1).min(t.low - bottom).min(top - t.high);
        j.checks.push(held(format!("{label}, room round the connector"), room, gap, t.rough, format!("{} mm on its narrowest side, at least {} mm; it stands from {} to {} mm along the wall and {} to {} mm high", number(room), number(gap), number(along.0), number(along.1), number(t.low), number(t.high))));
    }
    b.finish("title, board, library, gap, room, board at, post, low roof, opening")?;
    j.checks.push(if brd.parts.is_empty() { Check::not_checked("parts", "the board file has no part: export it with its parts.") } else { pass("parts", format!("{} read, {} with their size", brd.parts.len(), things.len())) });
    j.notes.push("Parts are straight up from their outline to their height, as IDF has them. Tolerances of the board, the housing and the parts are not added: the gap has to hold them. Cables, heat and the way of putting it together are not looked at.".into());
    // For the mechanical design: outline and holes, and every part, in the places of the housing.
    let mut dxf = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let mut draw = |layer: &str, v: &[P]| {
        dxf += &format!("0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n1\n", v.len());
        v.iter().for_each(|p| dxf += &format!("10\n{:.6}\n20\n{:.6}\n", p.0, p.1));
    };
    for l in &brd.outline {
        draw("BOARD", &l.iter().map(put).collect::<Vec<_>>());
    }
    things.iter().for_each(|t| draw(if t.rough { "PARTS_BELOW" } else { "PARTS" }, &t.shape));
    for h in &brd.holes {
        let p = put(&h.at);
        dxf += &format!("0\nCIRCLE\n8\nHOLES\n10\n{:.6}\n20\n{:.6}\n40\n{:.6}\n", p.0, p.1, h.across / 2.);
    }
    Ok((j, dxf + "0\nENDSEC\n0\nEOF\n"))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(argv, "usage: statics board-fit FILE.boardfit [--outline OUT.dxf] [--json]", &["--outline"])?;
        let (mut j, dxf) = run(&read_text(&a.file)?, Path::new(&a.file).parent().unwrap_or(Path::new(""))).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--outline") {
            write_new(Path::new(to), dxf.as_bytes())?;
            j.lines.push(format!("written: {to}"));
        }
        Ok(j.out(a.json))
    };
    go().unwrap_or_else(bad)
}
