//! What `edge-rules` reads of a drawing: the closed outlines and the circles of a text DXF, in mm.
//!
//! LINE, ARC, LWPOLYLINE and CIRCLE of the model space are read. Any other shape on the layers that are read refuses the file with its
//! name, because an edge that is not seen would make a PASS out of nothing. Text, hatches, dimensions and points are no edges and are left out.
//! An arc is taken as short straight pieces of at most one degree: `sag` is the most that they are off the arc.

use crate::field::bare;

pub type P = (f64, f64);

#[derive(Debug, Default)]
pub struct Drawing {
    pub loops: Vec<Vec<P>>,
    /// Centre and diameter.
    pub circles: Vec<(P, f64)>,
    pub sag: f64,
    /// Layers with something on them that was not read.
    pub left: Vec<String>,
}

const NO_EDGE: [&str; 10] = ["HATCH", "TEXT", "MTEXT", "DIMENSION", "POINT", "LEADER", "MULTILEADER", "TOLERANCE", "VIEWPORT", "ATTDEF"];

struct Entity {
    kind: String,
    line: usize,
    codes: Vec<(i32, String)>,
}

impl Entity {
    fn text(&self, code: i32) -> Option<&str> {
        self.codes.iter().find(|c| c.0 == code).map(|c| c.1.as_str())
    }
    fn num(&self, code: i32) -> Result<f64, String> {
        let s = self.text(code).ok_or_else(|| format!("the {} on line {} has no value {code}.", self.kind, self.line))?;
        bare("value", self.line, s)
    }
    fn or(&self, code: i32, none: f64) -> Result<f64, String> {
        if self.text(code).is_some() { self.num(code) } else { Ok(none) }
    }
}

/// How many mm one unit of $INSUNITS is.
fn unit(code: &str) -> Option<f64> {
    match code {
        "1" => Some(25.4),
        "2" => Some(304.8),
        "4" => Some(1.),
        "5" => Some(10.),
        "6" => Some(1000.),
        _ => None,
    }
}

/// The points of an arc from angle `a` through `sweep` radians, both ends in it; and how far the straight pieces are off it.
fn arc(c: P, r: f64, a: f64, sweep: f64) -> (Vec<P>, f64) {
    let n = (sweep.abs().to_degrees().ceil() as usize).max(1);
    let step = sweep / n as f64;
    ((0..=n).map(|i| a + step * i as f64).map(|t| (c.0 + r * t.cos(), c.1 + r * t.sin())).collect(), r * (1. - (step / 2.).cos()))
}

pub fn circle(c: P, d: f64) -> (Vec<P>, f64) {
    let (mut p, sag) = arc(c, d / 2., 0., 2. * std::f64::consts::PI);
    p.pop();
    (p, sag)
}

/// `layers`: the ones to read, or none for all of them. `typed`: mm in one unit of the drawing, where a person said it.
pub fn read(text: &str, layers: &[String], typed: Option<f64>) -> Result<Drawing, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut pairs: Vec<(usize, i32, &str)> = vec![];
    let mut i = 0;
    while i + 1 < lines.len() {
        let code = lines[i].parse::<i32>().map_err(|_| format!("line {}: \"{}\" is not a group code. Only a text DXF is read.", i + 1, lines[i].chars().take(20).collect::<String>()))?;
        pairs.push((i + 1, code, lines[i + 1]));
        i += 2;
        if code == 0 && lines[i - 1] == "EOF" {
            break;
        }
    }
    if pairs.last().is_none_or(|p| (p.1, p.2) != (0, "EOF")) {
        return Err("the drawing does not end with EOF, so it may be cut.".into());
    }
    let written = pairs.iter().position(|p| p.1 == 9 && p.2 == "$INSUNITS").and_then(|k| pairs.get(k + 1)).filter(|p| p.1 == 70).and_then(|p| unit(p.2));
    let mm = match (written, typed) {
        (Some(w), Some(t)) if w != t => return Err("the unit in the drawing is not the drawing unit that you typed.".into()),
        (Some(w), _) => w,
        (None, Some(t)) => t,
        (None, None) => return Err("the drawing does not say its unit in a way that is known here. Enter drawing unit = mm, cm, m, in or ft.".into()),
    };
    // The entities between SECTION ENTITIES and ENDSEC.
    let Some(from) = pairs.windows(2).position(|w| (w[0].1, w[0].2) == (0, "SECTION") && (w[1].1, w[1].2) == (2, "ENTITIES")) else { return Err("the drawing has no ENTITIES section.".into()) };
    let mut all: Vec<Entity> = vec![];
    for p in &pairs[from + 2..] {
        if p.1 == 0 {
            if p.2 == "ENDSEC" || p.2 == "EOF" {
                break;
            }
            all.push(Entity { kind: p.2.to_uppercase(), line: p.0, codes: vec![] });
        } else if let Some(e) = all.last_mut() {
            e.codes.push((p.1, p.2.to_string()));
        }
    }
    let mut d = Drawing::default();
    // Open pieces, each a row of points.
    let mut open: Vec<Vec<P>> = vec![];
    let wanted = |l: &str| layers.is_empty() || layers.iter().any(|x| x.eq_ignore_ascii_case(l));
    for l in layers {
        if !all.iter().any(|e| e.text(8).unwrap_or("0").eq_ignore_ascii_case(l)) {
            return Err(format!("nothing is on the layer \"{l}\"."));
        }
    }
    for e in &all {
        let layer = e.text(8).unwrap_or("0");
        // Code 67 is 1 for the paper space.
        if NO_EDGE.contains(&e.kind.as_str()) || e.text(67) == Some("1") {
            continue;
        }
        if !wanted(layer) {
            if !d.left.iter().any(|x| x == layer) {
                d.left.push(layer.to_string());
            }
            continue;
        }
        if !["LINE", "ARC", "CIRCLE", "LWPOLYLINE"].contains(&e.kind.as_str()) {
            return Err(format!("line {}: a {} on the layer {layer} is not read here. Explode it into lines and arcs, or name the layers to read.", e.line, e.kind));
        }
        if (e.or(230, 1.)? - 1.).abs() > 1e-9 {
            return Err(format!("line {}: the {} is drawn in a plane that is turned over or tilted, which is not read here.", e.line, e.kind));
        }
        let at = |x: i32, y: i32| Ok::<P, String>((e.num(x)? * mm, e.num(y)? * mm));
        match e.kind.as_str() {
            "LINE" => open.push(vec![at(10, 20)?, at(11, 21)?]),
            "LWPOLYLINE" => {
                // x opens a corner; y and the bulge belong to the last one.
                let mut v: Vec<(P, f64)> = vec![];
                for (c, s) in &e.codes {
                    if ![10, 20, 42].contains(c) {
                        continue;
                    }
                    let n = bare("value", e.line, s)?;
                    if *c == 10 {
                        v.push(((n * mm, f64::NAN), 0.));
                    } else if let Some(l) = v.last_mut() {
                        if *c == 20 { l.0 .1 = n * mm } else { l.1 = n }
                    }
                }
                if v.len() < 2 || v.iter().any(|p| p.0 .1.is_nan()) {
                    return Err(format!("line {}: the LWPOLYLINE has a corner without its y, or fewer than two.", e.line));
                }
                let closed = (e.or(70, 0.)? as i64) & 1 == 1;
                let mut row = vec![v[0].0];
                for k in 0..if closed { v.len() } else { v.len() - 1 } {
                    let ((a, bulge), b) = (v[k], v[(k + 1) % v.len()].0);
                    if bulge != 0. {
                        // The bulge is the tangent of a quarter of the angle of the arc, + to the left.
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let up = (1. - bulge * bulge) / (4. * bulge);
                        let c = ((a.0 + b.0) / 2. - dy * up, (a.1 + b.1) / 2. + dx * up);
                        let r = (a.0 - c.0).hypot(a.1 - c.1);
                        let (p, s) = arc(c, r, (a.1 - c.1).atan2(a.0 - c.0), 4. * bulge.atan());
                        d.sag = d.sag.max(s);
                        row.extend(&p[1..p.len() - 1]);
                    }
                    row.push(b);
                }
                open.push(row);
            }
            "ARC" => {
                let (c, r) = (at(10, 20)?, e.num(40)? * mm);
                let (a, b) = (e.num(50)?, e.num(51)?);
                let sweep = (b - a).rem_euclid(360.);
                if r <= 0. || sweep == 0. {
                    return Err(format!("line {}: the ARC has no length.", e.line));
                }
                let (p, s) = arc(c, r, a.to_radians(), sweep.to_radians());
                d.sag = d.sag.max(s);
                open.push(p);
            }
            _ => {
                let (c, r) = (at(10, 20)?, e.num(40)? * mm);
                if r <= 0. {
                    return Err(format!("line {}: the CIRCLE has no size.", e.line));
                }
                d.circles.push((c, 2. * r));
            }
        }
    }
    // Pieces that meet are joined until each is closed. Ends meet within a thousandth of a millimetre.
    let meet = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1) <= 1e-3;
    while let Some(mut row) = open.pop() {
        loop {
            let (first, last) = (row[0], row[row.len() - 1]);
            if row.len() > 2 && meet(first, last) {
                row.pop();
                break;
            }
            let next: Vec<usize> = (0..open.len()).filter(|k| meet(open[*k][0], last) || meet(open[*k][open[*k].len() - 1], last)).collect();
            let [k] = next[..] else {
                return Err(format!("the edges at x {:.3} mm, y {:.3} mm {}. Every outline has to be closed.", last.0, last.1, if next.is_empty() { "end there" } else { "meet more than one other edge" }));
            };
            let mut more = open.remove(k);
            if !meet(more[0], last) {
                more.reverse();
            }
            row.extend(&more[1..]);
        }
        d.loops.push(row);
    }
    Ok(d)
}
