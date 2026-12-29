//! Row 224: edge distance and pitch rules on the holes of a drawing: `statics edge-rules FILE.edges [--json]`.
//!
//! ```text
//! Statics edges 1
//! title = invented splice plate
//! outline = 0 mm, 0 mm; 200 mm, 0 mm; 200 mm, 100 mm; 0 mm, 100 mm     the corners in order, straight sides
//! cutout = 90 mm, 40 mm; 110 mm, 40 mm; 110 mm, 60 mm; 90 mm, 60 mm    optional, any number
//! hole = H1: 15 mm, 15 mm, 6 mm                                        x, y, diameter
//! edge distance min = 2                                                centre to the nearest edge, in diameters
//! pitch min = 4                                                        centre to centre, in diameters (the larger hole of the two)
//! pitch max = 120 mm                                                   optional: holes that follow each other in a row
//! row = H1 H2 H3                                                       with pitch max: the holes of each row in order (close a ring by repeating the first)
//! end of the edges
//! ```
//! In place of the lines outline, cutout and hole the shape can come from a drawing:
//! ```text
//! drawing = splice.dxf                                                 a text DXF beside this file or in a folder under it
//! layer = CUT                                                          optional, any number: only these layers are read
//! drawing unit = mm                                                    only when the DXF does not say its unit
//! ```
//! The largest closed outline, or a circle that is larger, is the part, the closed ones in it are cut-outs, and every circle is a hole. The holes get the names H1, H2
//! and so on from left to right, and from the bottom up where they are at one x.

use std::path::Path;

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, qty, Book, Got};
use crate::margins::Say;
use crate::dxf;
use crate::roundout::{answer, Out};
use crate::verdict::{bad, parse_args, read_file, Check};

const USAGE: &str = "usage: statics edge-rules FILE.edges [--json]\n";
type P = (f64, f64);

fn length(g: &Got, s: &str) -> Result<f64, String> {
    qty("coordinate", &(g.0, s.trim().into()), Kind::LENGTH)
}

fn cross(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn sides(p: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]))
}

fn polygon(g: &Got) -> Result<Vec<P>, String> {
    let mut out = vec![];
    for c in g.1.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let Some((x, y)) = c.split_once(',') else { return Err(format!("line {}: a corner is x, y.", g.0)) };
        out.push((length(g, x)?, length(g, y)?));
    }
    if out.len() > 2 && out.first() == out.last() {
        out.pop();
    }
    let n = out.len();
    let area: f64 = sides(&out).map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum();
    if n < 3 || area == 0. {
        return Err(format!("line {}: an outline needs three or more corners with an area.", g.0));
    }
    let s: Vec<(P, P)> = sides(&out).collect();
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = s[i];
            let (c, d) = s[j];
            if cross(a, b, c) * cross(a, b, d) < 0. && cross(c, d, a) * cross(c, d, b) < 0. {
                return Err(format!("line {}: two sides cross. Give the corners in order.", g.0));
            }
        }
    }
    Ok(out)
}

fn distance(p: P, (a, b): (P, P)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0. { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0., 1.) } else { 0. };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn inside(p: P, poly: &[P]) -> bool {
    sides(poly).filter(|(a, b)| (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)).count() % 2 == 1
}

struct Part {
    outline: Vec<P>,
    cutouts: Vec<Vec<P>>,
    holes: Vec<(String, P, f64)>,
    /// How far the straight pieces of a round edge can be off it, in m.
    sag: f64,
    told: Vec<String>,
}

/// The part of a drawing, in m.
fn drawn(g: &Got, dir: &Path, layers: &[String], unit: Option<f64>) -> Result<Part, String> {
    let file = crate::release::file_under(dir, &g.1).map_err(|e| format!("line {}: {e}", g.0))?;
    let text = read_file(&file.to_string_lossy())?;
    let mut d = dxf::read(&text, layers, unit).map_err(|e| format!("{}: {e}", g.1))?;
    let area = |p: &[P]| sides(p).map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum::<f64>().abs() / 2.;
    let mut told = vec![];
    // A round part has a circle for its outline, also when it has a cut-out that is not round.
    let largest = d.loops.iter().map(|l| area(l)).fold(0., f64::max);
    let round = (0..d.circles.len()).max_by(|a, b| d.circles[*a].1.total_cmp(&d.circles[*b].1)).filter(|k| std::f64::consts::PI / 4. * d.circles[*k].1.powi(2) > largest);
    if round.is_none() && d.loops.is_empty() {
        return Err(format!("{}: there is no closed outline.", g.1));
    }
    if let Some(k) = round {
        let (c, dia) = d.circles.remove(k);
        let (p, sag) = dxf::circle(c, dia);
        d.loops.push(p);
        d.sag = d.sag.max(sag);
        told.push(format!("The largest circle, {} mm, is taken for the outline.", number(dia)));
    }
    let k = (0..d.loops.len()).max_by(|a, b| area(&d.loops[*a]).total_cmp(&area(&d.loops[*b]))).unwrap_or(0);
    let outline = d.loops.remove(k);
    if area(&outline) <= 0. {
        return Err(format!("{}: the outline has no area.", g.1));
    }
    for (i, c) in d.loops.iter().enumerate() {
        if !c.iter().all(|p| inside(*p, &outline)) || d.loops.iter().enumerate().any(|(j, o)| i != j && inside(c[0], o)) {
            return Err(format!("{}: an outline at x {} mm, y {} mm is not a cut-out of the part. One part goes in one drawing: name its layer.", g.1, number(c[0].0), number(c[0].1)));
        }
    }
    // A hole can be drawn as a closed row of arcs too.
    let mut cutouts: Vec<Vec<P>> = vec![];
    for c in std::mem::take(&mut d.loops) {
        let n = c.len() as f64;
        let mid = (c.iter().map(|p| p.0).sum::<f64>() / n, c.iter().map(|p| p.1).sum::<f64>() / n);
        let far = c.iter().map(|p| (p.0 - mid.0).hypot(p.1 - mid.1)).fold((f64::INFINITY, 0.0f64), |m, r| (m.0.min(r), m.1.max(r)));
        if c.len() >= 90 && far.1 - far.0 <= 1e-3 * far.1 {
            d.circles.push((mid, 2. * far.1));
        } else {
            cutouts.push(c);
        }
    }
    // Circles about one centre are one hole with its countersink or counterbore: the largest counts.
    let mut holes: Vec<(P, f64)> = vec![];
    for (c, dia) in d.circles {
        match holes.iter_mut().find(|h| (h.0 .0 - c.0).hypot(h.0 .1 - c.1) <= 1e-3) {
            Some(h) => {
                told.push(format!("Two circles are at x {} mm, y {} mm: the larger one is used.", number(c.0), number(c.1)));
                h.1 = h.1.max(dia);
            }
            None => holes.push((c, dia)),
        }
    }
    holes.sort_by(|a, b| a.0 .0.total_cmp(&b.0 .0).then(a.0 .1.total_cmp(&b.0 .1)));
    if !d.left.is_empty() {
        told.push(format!("Layers of the drawing that were not read: {}.", d.left.join(", ")));
    }
    let m = |p: &P| (p.0 / 1e3, p.1 / 1e3);
    Ok(Part {
        outline: outline.iter().map(m).collect(),
        cutouts: cutouts.iter().map(|l| l.iter().map(m).collect()).collect(),
        holes: holes.iter().enumerate().map(|(i, h)| (format!("H{}", i + 1), m(&h.0), h.1 / 1e3)).collect(),
        sag: d.sag / 1e3,
        told,
    })
}

fn run(text: &str, dir: &Path) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics edges 1", "end of the edges", "edges")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let layers: Vec<String> = b.many("layer").into_iter().map(|g| g.1).collect();
    let unit = b.once("drawing unit")?.map(|g| match g.1.as_str() {
        "mm" => Ok(1.),
        "cm" => Ok(10.),
        "m" => Ok(1000.),
        "in" => Ok(25.4),
        "ft" => Ok(304.8),
        o => Err(format!("line {}: the drawing unit \"{o}\" is not mm, cm, m, in or ft.", g.0)),
    }).transpose()?;
    let drawing = b.once("drawing")?;
    if drawing.is_none() && (!layers.is_empty() || unit.is_some()) {
        return Err("a layer or a drawing unit needs a drawing line.".into());
    }
    let Part { outline, cutouts, holes, sag, told } = if let Some(g) = &drawing {
        drawn(g, dir, &layers, unit)?
    } else {
        let outline = polygon(&b.need("outline", "Give the corners of the part, or drawing = FILE.dxf.")?)?;
        let cutouts = b.many("cutout").iter().map(polygon).collect::<Result<Vec<_>, _>>()?;
        let mut holes: Vec<(String, P, f64)> = vec![];
        for g in b.many("hole") {
            let parsed = g.1.split_once(':').map(|(n, r)| (n.trim().to_string(), r.split(',').collect::<Vec<_>>()));
            let Some((name, v)) = parsed.filter(|p| p.1.len() == 3) else { return Err(format!("line {}: a hole is name: x, y, diameter.", g.0)) };
            if name.is_empty() || holes.iter().any(|h| h.0 == name) {
                return Err(format!("line {}: every hole needs its own name.", g.0));
            }
            let d = pos("diameter", &(g.0, v[2].trim().into()), Kind::LENGTH)?;
            holes.push((name, (length(&g, v[0])?, length(&g, v[1])?), d));
        }
        Part { outline, cutouts, holes, sag: 0., told: vec![] }
    };
    let ratio = |b: &mut Book, k: &str| -> Result<f64, String> {
        let g = b.need(k, "Write your rule in diameters. No rule is taken for you.")?;
        let v = plain(k, &g)?;
        if v <= 0. {
            return Err(format!("line {}: the {k} has to be more than 0.", g.0));
        }
        Ok(v)
    };
    let (emin, pmin) = (ratio(&mut b, "edge distance min")?, ratio(&mut b, "pitch min")?);
    let pmax = b.once("pitch max")?.map(|g| pos("pitch max", &g, Kind::LENGTH)).transpose()?;
    let mut rows: Vec<Vec<usize>> = vec![];
    for g in b.many("row") {
        let row = g.1.split_whitespace().map(|n| holes.iter().position(|h| h.0 == n).ok_or_else(|| format!("line {}: there is no hole \"{n}\".", g.0))).collect::<Result<Vec<_>, _>>()?;
        if row.len() < 2 || row.windows(2).any(|w| w[0] == w[1]) {
            return Err(format!("line {}: a row is two or more holes in order.", g.0));
        }
        rows.push(row);
    }
    if pmax.is_none() && !rows.is_empty() {
        return Err("a row is for the largest pitch: write pitch max, or remove the rows.".into());
    }
    b.finish("title, outline, cutout, hole, drawing, layer, drawing unit, edge distance min, pitch min, pitch max, row")?;
    if holes.is_empty() {
        return Err("there is no hole.".into());
    }
    let mm = |v: f64| number(v * 1e3);
    let mut o = Out { title: format!("Edge distance and pitch {title}"), ..Out::default() };
    let mut list = vec![];
    for (name, p, d) in &holes {
        let e = sides(&outline).chain(cutouts.iter().flat_map(|c| sides(c))).map(|s| distance(*p, s)).fold(f64::INFINITY, f64::min) - sag;
        let label = format!("{name} edge distance");
        if !inside(*p, &outline) || cutouts.iter().any(|c| inside(*p, c)) {
            o.checks.push(Check { name: label, say: Say::Fail, margin: None, unit: String::new(), detail: "the centre of the hole is not in the material".into() });
        } else {
            o.checks.push(Check::at_least(label, e / d, emin, "D", format!("{} mm = {} D, at least {} D", mm(e), number(e / d), number(emin))));
        }
        list.push(json!({"hole": name, "x_mm": p.0 * 1e3, "y_mm": p.1 * 1e3, "diameter_mm": d * 1e3, "edge_distance_mm": e * 1e3, "edge_distance_d": e / d}));
    }
    for (i, a) in holes.iter().enumerate() {
        for (j, c) in holes.iter().enumerate() {
            if i == j {
                continue;
            }
            let dist = (a.1 .0 - c.1 .0).hypot(a.1 .1 - c.1 .1);
            let d = a.2.max(c.2);
            if j > i && dist / d < pmin * (1. - 1e-12) {
                o.checks.push(Check::at_least(format!("{} to {} pitch", a.0, c.0), dist / d, pmin, "D", format!("{} mm = {} D, at least {} D", mm(dist), number(dist / d), number(pmin))));
            }
        }
    }
    if let Some(max) = pmax {
        for row in &rows {
            for w in row.windows(2) {
                let (a, c) = (&holes[w[0]], &holes[w[1]]);
                let dist = (a.1 .0 - c.1 .0).hypot(a.1 .1 - c.1 .1);
                o.checks.push(Check::at_most(format!("{} to {} largest pitch", a.0, c.0), dist * 1e3, max * 1e3, "mm", format!("{} mm apart in a row, at most {} mm", mm(dist), mm(max))));
            }
        }
        for (i, h) in holes.iter().enumerate() {
            if !rows.iter().any(|r| r.contains(&i)) {
                o.checks.push(Check::not_checked(format!("{} largest pitch", h.0), "it is in no \"row\" line, so its largest pitch was not judged."));
            }
        }
    }
    if !o.checks.iter().any(|c| c.name.ends_with(" pitch") && c.say == Say::Fail) && holes.len() > 1 {
        o.checks.push(Check { name: "smallest pitch of all pairs".into(), say: Say::Pass, margin: None, unit: String::new(), detail: format!("no two holes are nearer than {} D", number(pmin)) });
    }
    o.put("holes", json!(list));
    if let Some(g) = &drawing {
        o.lines.push(format!("From {}: {} holes, {} cut-outs", g.1, holes.len(), cutouts.len()));
        for (name, p, d) in &holes {
            o.lines.push(format!("{name}: x {} mm, y {} mm, diameter {} mm", mm(p.0), mm(p.1), mm(*d)));
        }
        o.notes.extend(told);
        o.notes.push("Sizes are measured in the drawing, as drawn. Hole tolerances are not added. A dimension whose text was typed over is not seen. A closed shape that is not round is a cut-out, and a slot is one too: its own edge distance is not checked.".into());
    } else {
        o.notes.push("Coordinates are typed from the drawing; round corners are the straight sides you give. Hole tolerances are not added: type the worst positions.".into());
    }
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &[]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let dir = Path::new(&a.file).parent().unwrap_or(Path::new("")).to_path_buf();
    answer(read_file(&a.file).and_then(|t| run(&t, &dir)), a.json)
}
