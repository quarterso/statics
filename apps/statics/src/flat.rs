//! Row 12: a sheet metal part. A base with flanges on up to four sides, each a chain of bends. The flat length comes from
//! the K factor you type: bend allowance = angle x (inside radius + K x thickness), and every dimension is taken between
//! mold lines (to the virtual sharp, outside), so the straight part of a face is its length less the outside setback
//! (R + T) x tan(angle / 2) of each of its bends. The flat pattern goes to a DXF.

use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{need_pos, opt_pos, q, segs, Job};
use crate::shop::{self, degrees, fail, pass};
use crate::verdict::{self, Check};

pub const HEADER: &str = "statics flat 1";
pub const END: &str = "end of the part";
const SIDES: [&str; 4] = ["east", "west", "north", "south"];
pub const USAGE: &str = "usage: statics flat FILE.flat [--dxf OUT.dxf] [--json]";

struct Bend {
    up: bool,
    angle: f64,
    /// The length of the face after this bend, between mold lines, mm.
    length: f64,
}

struct Hole {
    name: String,
    face: String,
    x: f64,
    y: f64,
    d: f64,
}

/// A flat face in its own frame: across is along the bend line, out is from the mold line nearest the base.
struct Face {
    name: String,
    /// The straight part, out from the base, between these two distances of the face's own length.
    lo: f64,
    hi: f64,
    /// Where `lo` lies in the flat pattern, along the direction out of the side.
    at: f64,
}

pub struct Flat {
    pub job: Job,
    pub dxf: String,
}

fn mm(v: f64) -> f64 {
    v * 1000.
}

pub fn run(text: &str) -> Result<Flat, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "sheet metal")?);
    let t = mm(need_pos(&mut b, "thickness", Kind::LENGTH)?);
    let r = mm(need_pos(&mut b, "inside radius", Kind::LENGTH)?);
    let kg = b.need("k factor", "Take it from your bend test or your shop's table. It is not assumed.")?;
    let k = field::plain("k factor", &kg)?;
    if !(0.0..=0.5).contains(&k) {
        return Err(format!("line {}: the k factor has to lie between 0 and 0.5.", kg.0));
    }
    let base = b.need("base", "Write base = X; Y, the outside sizes of the base.")?;
    let bs = segs(&base.1);
    if bs.len() != 2 {
        return Err(format!("line {}: base is X; Y.", base.0));
    }
    let (bx, by) = (mm(q("base X", base.0, bs[0], Kind::LENGTH)?), mm(q("base Y", base.0, bs[1], Kind::LENGTH)?));
    if bx <= 0. || by <= 0. {
        return Err(format!("line {}: the base has to have sizes above 0.", base.0));
    }
    let min_radius = opt_pos(&mut b, "min radius", Kind::LENGTH)?.map(mm);
    let min_flange = opt_pos(&mut b, "min flange", Kind::LENGTH)?.map(mm);
    let min_hole = opt_pos(&mut b, "min hole to bend", Kind::LENGTH)?.map(mm);
    let mut chains: Vec<Vec<Bend>> = vec![];
    for side in SIDES {
        let mut chain = vec![];
        if let Some(g) = b.once(&format!("flange {side}"))? {
            let s = segs(&g.1);
            if s.is_empty() || !s.len().is_multiple_of(2) {
                return Err(format!("line {}: a flange is pairs of \"up 90 deg; 20 mm\": the bend, then the length of the face after it.", g.0));
            }
            for pair in s.chunks(2) {
                let (dir, angle) = pair[0].split_once(' ').ok_or_else(|| format!("line {}: \"{}\" has to be up or down and an angle.", g.0, pair[0]))?;
                let up = match dir {
                    "up" => true,
                    "down" => false,
                    _ => return Err(format!("line {}: \"{dir}\" is neither up nor down.", g.0)),
                };
                let angle = degrees("bend angle", g.0, angle)?;
                if !(angle > 0. && angle <= 90.) {
                    return Err(format!("line {}: a bend of more than 0 up to 90 deg is worked. Sharper bends and hems are dimensioned in another way and are not taken.", g.0));
                }
                let length = mm(q("length", g.0, pair[1], Kind::LENGTH)?);
                chain.push(Bend { up, angle, length });
            }
        }
        chains.push(chain);
    }
    let mut holes = vec![];
    for g in b.many("hole") {
        let s = segs(&g.1);
        if s.len() != 4 {
            return Err(format!("line {}: a hole is FACE; X; Y; DIAMETER, where FACE is base or a flange such as east 1.", g.0));
        }
        let v = |i: usize, n: &str| q(n, g.0, s[i], Kind::LENGTH).map(mm);
        let d = v(3, "diameter")?;
        if d <= 0. {
            return Err(format!("line {}: the diameter has to be more than 0.", g.0));
        }
        holes.push(Hole { name: format!("hole on line {}", g.0), face: s[0].to_string(), x: v(1, "X")?, y: v(2, "Y")?, d });
    }
    b.finish("thickness, inside radius, k factor, base, flange east/west/north/south, hole, min radius, min flange, min hole to bend")?;

    let ossb = |a: f64| (r + t) * (a.to_radians() / 2.).tan();
    let ba = |a: f64| a.to_radians() * (r + k * t);
    // The base's own setbacks.
    let set = |i: usize| chains[i].first().map_or(0., |f| ossb(f.angle));
    let (se, sw, sn, ss) = (set(0), set(1), set(2), set(3));
    let (wide, high) = (bx - se - sw, by - sn - ss);
    if wide <= 0. || high <= 0. {
        return Err("the base is shorter than the setbacks of its own bends: there is no flat left in it.".into());
    }
    let mut j = Job::new("Sheet metal flat pattern");
    // Coordinates of the flat pattern: the base's flat rectangle from (0, 0) to (wide, high).
    let mut faces: Vec<Vec<Face>> = vec![vec![], vec![], vec![], vec![]];
    let mut reach = [0.0f64; 4];
    let mut bend_lines: Vec<(usize, f64, bool)> = vec![];
    for (i, chain) in chains.iter().enumerate() {
        let mut out = 0.0;
        for (n, f) in chain.iter().enumerate() {
            bend_lines.push((i, out + ba(f.angle) / 2., f.up));
            j.lines.push(format!("[bend] {} {}: {} {} deg, allowance {} mm, deduction {} mm, centre line {} mm out from the base flat", SIDES[i], n + 1, if f.up { "up" } else { "down" }, number(f.angle), number(ba(f.angle)), number(2. * ossb(f.angle) - ba(f.angle)), number(out + ba(f.angle) / 2.)));
            out += ba(f.angle);
            let near = ossb(f.angle);
            let far = chain.get(n + 1).map_or(0., |g| ossb(g.angle));
            let straight = f.length - near - far;
            if straight <= 0. {
                return Err(format!("flange {} face {}: {} mm is shorter than the setbacks of its bends, {} mm.", SIDES[i], n + 1, number(f.length), number(near + far)));
            }
            faces[i].push(Face { name: format!("{} {}", SIDES[i], n + 1), lo: near, hi: f.length - far, at: out });
            out += straight;
            if let Some(m) = min_flange {
                j.at_least(&format!("flange {} {}: flat past the bend", SIDES[i], n + 1), straight, Some(m), "mm");
            }
        }
        reach[i] = out;
    }
    if min_flange.is_none() && chains.iter().any(|c| !c.is_empty()) {
        j.checks.push(Check::not_checked("shortest flange", "no min flange was typed, so no face is held against what your press brake can hold."));
    }
    if chains.iter().all(Vec::is_empty) {
        return Err("there is no flange, so there is nothing to unfold.".into());
    }
    j.at_least("inside radius", r, min_radius, "mm");
    let (long, tall) = (wide + reach[0] + reach[1], high + reach[2] + reach[3]);
    j.value("flat pattern, X", long, "mm");
    j.value("flat pattern, Y", tall, "mm");
    j.value("bend allowance of a 90 deg bend", ba(90.), "mm");
    let area = wide * high + (reach[0] + reach[1]) * high + (reach[2] + reach[3]) * wide;
    j.value("area of the blank", area, "mm²");

    // Holes: each on the straight part of its face, clear of the bends by what was typed.
    let mut placed: Vec<(&Hole, f64, f64)> = vec![];
    for h in &holes {
        let radius = h.d / 2.;
        // Margins to the edges of the face that are bends, and to those that are cut edges.
        let (to_bend, to_edge, px, py) = if h.face == "base" {
            let (u, v) = (h.x - sw, h.y - ss);
            let sides = [(wide - u, !chains[0].is_empty()), (u, !chains[1].is_empty()), (high - v, !chains[2].is_empty()), (v, !chains[3].is_empty())];
            let bend = sides.iter().filter(|s| s.1).map(|s| s.0 - radius).fold(f64::INFINITY, f64::min);
            let edge = sides.iter().filter(|s| !s.1).map(|s| s.0 - radius).fold(f64::INFINITY, f64::min);
            (bend, edge, u, v)
        } else {
            let Some((i, n)) = faces.iter().enumerate().find_map(|(i, fs)| fs.iter().position(|f| f.name == h.face).map(|n| (i, n))) else {
                return Err(format!("{}: there is no face \"{}\".", h.name, h.face));
            };
            let f = &faces[i][n];
            // For east and west, X is out from the bend's mold line and Y the base's Y. For north and south the other way.
            let (out, across, width) = if i < 2 { (h.x, h.y - ss, high) } else { (h.y, h.x - sw, wide) };
            let last = n + 1 == faces[i].len();
            let far = f.hi - out - radius;
            let near = out - f.lo - radius;
            let bend = if last { near } else { near.min(far) };
            let side = (across - radius).min(width - across - radius);
            let edge = if last { far.min(side) } else { side };
            let along = f.at + (out - f.lo);
            let (px, py) = match i {
                0 => (wide + along, across),
                1 => (-along, across),
                2 => (across, high + along),
                _ => (across, -along),
            };
            (bend, edge, px, py)
        };
        let name = format!("{} ({} mm on {})", h.name, number(h.d), h.face);
        if to_edge <= 0. {
            j.checks.push(fail(format!("{name}: inside its face"), format!("it reaches {} mm past a cut edge of the face", number(-to_edge))));
            continue;
        }
        if to_bend.is_finite() {
            if to_bend < 0. {
                j.checks.push(fail(format!("{name}: clear of the bend"), format!("it reaches {} mm into a bend or past it", number(-to_bend))));
                continue;
            }
            j.at_least(&format!("{name}: material to the bend"), to_bend, min_hole, "mm");
        } else {
            j.checks.push(pass(format!("{name}: inside its face"), format!("{} mm of material to the nearest edge", number(to_edge))));
        }
        if let Some((o, ..)) = placed.iter().find(|(o, x, y)| (x - px).hypot(y - py) <= (o.d + h.d) / 2.) {
            j.checks.push(fail(format!("{name}: clear of other holes"), format!("it runs into the {}", o.name)));
        }
        placed.push((h, px, py));
        j.lines.push(format!("[hole] {name}: at X {} mm, Y {} mm in the flat pattern", number(px + reach[1]), number(py + reach[3])));
    }

    // The outline, counter-clockwise, with the corners left open. The origin of the drawing is its lower left.
    let (e, w, n, s) = (reach[0], reach[1], reach[2], reach[3]);
    let mut p: Vec<(f64, f64)> = vec![(0., -s), (wide, -s), (wide, 0.), (wide + e, 0.), (wide + e, high), (wide, high), (wide, high + n), (0., high + n), (0., high), (-w, high), (-w, 0.), (0., 0.)];
    p.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    // Points on a straight line between their neighbours are dropped.
    let mut i = 0;
    while p.len() > 4 && i < p.len() {
        let (a, m, c) = (p[(i + p.len() - 1) % p.len()], p[i], p[(i + 1) % p.len()]);
        if ((m.0 - a.0) * (c.1 - m.1) - (m.1 - a.1) * (c.0 - m.0)).abs() < 1e-9 {
            p.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    let mut dxf = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let line = |layer: &str, a: (f64, f64), b: (f64, f64)| format!("0\nLINE\n8\n{layer}\n10\n{:.4}\n20\n{:.4}\n11\n{:.4}\n21\n{:.4}\n", a.0 + w, a.1 + s, b.0 + w, b.1 + s);
    for i in 0..p.len() {
        dxf += &line("CUT", p[i], p[(i + 1) % p.len()]);
    }
    for (side, out, up) in bend_lines {
        let (a, b) = match side {
            0 => ((wide + out, 0.), (wide + out, high)),
            1 => ((-out, 0.), (-out, high)),
            2 => ((0., high + out), (wide, high + out)),
            _ => ((0., -out), (wide, -out)),
        };
        dxf += &line(if up { "BEND_UP" } else { "BEND_DOWN" }, a, b);
    }
    for (h, x, y) in &placed {
        dxf += &format!("0\nCIRCLE\n8\nCUT\n10\n{:.4}\n20\n{:.4}\n40\n{:.4}\n", x + w, y + s, h.d / 2.);
    }
    dxf += "0\nENDSEC\n0\nEOF\n";
    j.notes.push("Faces are dimensioned between mold lines. The corners between two flanges are left open and square, with no relief cut and no overlap.".into());
    j.notes.push("The K factor is what you typed. Springback, tooling marks, grain direction and whether the press can reach the bends are not looked at.".into());
    Ok(Flat { job: j, dxf })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<(String, String, i32), String> {
        let a = verdict::parse_args(argv, USAGE, &["--dxf"])?;
        let flat = run(&verdict::read_file(&a.file)?).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--dxf") {
            // A part with a failed check is not sent on to be cut.
            if flat.job.code() == 3 {
                return Err(format!("a check fails, so {to} was not written.\n{}", flat.job.text()));
            }
            shop::write_new(Path::new(to), flat.dxf.as_bytes())?;
        }
        Ok(flat.job.out(a.json))
    };
    done().unwrap_or_else(verdict::bad)
}
