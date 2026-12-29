//! Section properties of a thin-walled section, open or closed, from a file of walls: `statics section FILE.section`.
//!
//! ```text
//! Statics section 1
//! title = Rectangular tube
//! unit = mm
//! wall: 0 | 0 | 100 | 0 | 4        x1 | y1 | x2 | y2 | thickness, of the middle line of the wall
//! end of the section
//! ```
//! Each wall is a rectangle: its length along the middle line and its thickness across. Area, centroid and second moments are the
//! sums over the walls (parallel axis), about the centroid, Ixy = ∫x·y dA. Torsion: an open section is (1/3)·Σ L·t³, one closed
//! cell is 4·Am² / Σ(L/t) (Bredt). A wall is thin when its thickness is at most a tenth of its length (a choice of Statics).

use serde_json::json;

pub const HEADER: &str = "Statics section 1";
pub const END: &str = "end of the section";
const MOST_WALLS: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub line: usize,
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub t: f64,
}

impl Wall {
    fn length(&self) -> f64 {
        (self.b.0 - self.a.0).hypot(self.b.1 - self.a.1)
    }
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: String,
    pub unit: String,
    pub walls: Vec<Wall>,
}

pub fn parse(text: &str) -> Result<Section, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
    let Some(first) = lines.first() else { return Err("the file is empty.".into()) };
    if first.1 != HEADER { return Err(format!("line {}: this is not a section file. It has to begin with the line \"{HEADER}\".", first.0)) }
    let Some(last) = lines.last().filter(|l| l.1 == END) else { return Err(format!("the file does not end with the line \"{END}\", so it may be cut.")) };
    let (mut title, mut unit, mut walls) = (None, None, vec![]);
    for (n, l) in &lines[1..lines.len() - 1] {
        if let Some(rest) = l.strip_prefix("wall:") {
            let f: Vec<&str> = rest.split('|').map(str::trim).collect();
            if f.len() != 5 { return Err(format!("line {n}: a wall has five fields: x1 | y1 | x2 | y2 | thickness.")) }
            let mut v = [0.; 5];
            for (k, name) in ["x1", "y1", "x2", "y2", "thickness"].iter().enumerate() {
                if f[k].is_empty() { return Err(format!("line {n}: the {name} is blank. A blank is not 0.")) }
                v[k] = f[k].parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("line {n}: the {name} \"{}\" is not a number.", f[k]))?;
            }
            if v[4] <= 0. { return Err(format!("line {n}: the thickness has to be more than 0.")) }
            let w = Wall { line: *n, a: (v[0], v[1]), b: (v[2], v[3]), t: v[4] };
            let len = w.length();
            if !len.is_finite() || len <= 0. { return Err(format!("line {n}: the wall has no length.")) }
            walls.push(w);
        } else if let Some(v) = l.strip_prefix("title =") {
            if title.replace(v.trim().to_string()).is_some() { return Err(format!("line {n}: the title is there twice.")) }
        } else if let Some(v) = l.strip_prefix("unit =") {
            if unit.replace(v.trim().to_string()).is_some() { return Err(format!("line {n}: the unit is there twice.")) }
        } else {
            return Err(format!("line {n}: \"{l}\" is not understood. Known lines: title =, unit =, wall:."));
        }
    }
    let _ = last;
    let unit = unit.ok_or("the line \"unit = mm\" (mm, cm, m or in) is missing. Nothing is taken for a unit.")?;
    if !["mm", "cm", "m", "in"].contains(&unit.as_str()) { return Err(format!("the unit \"{unit}\" is not known. Use mm, cm, m or in.")) }
    if walls.is_empty() { return Err("the file has no wall.".into()) }
    if walls.len() > MOST_WALLS { return Err(format!("more than {MOST_WALLS} walls.")) }
    check_geometry(&walls)?;
    Ok(Section { title: title.unwrap_or_default(), unit, walls })
}

fn dist_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let u = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    ((p.0 - a.0 - u * dx).powi(2) + (p.1 - a.1 - u * dy).powi(2)).sqrt()
}

/// Walls that repeat, cross, or end in the middle of another one are refused: they would be counted twice or joined wrongly.
fn check_geometry(w: &[Wall]) -> Result<(), String> {
    let scale = w.iter().flat_map(|w| [w.a.0, w.a.1, w.b.0, w.b.1]).fold(1., |m: f64, v| m.max(v.abs()));
    let tol = 1e-9 * scale;
    let same = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() <= tol && (p.1 - q.1).abs() <= tol;
    let cross = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    for i in 0..w.len() {
        for j in i + 1..w.len() {
            let (x, y) = (&w[i], &w[j]);
            if (same(x.a, y.a) && same(x.b, y.b)) || (same(x.a, y.b) && same(x.b, y.a)) { return Err(format!("line {} repeats the wall of line {}. It would be counted twice.", y.line, x.line)) }
            for (p, own, other) in [(y.a, x, y), (y.b, x, y), (x.a, y, x), (x.b, y, x)] {
                let _ = other;
                let ends = same(p, own.a) || same(p, own.b);
                if !ends && dist_to_segment(p, own.a, own.b) <= tol { return Err(format!("a wall ends in the middle of the wall of line {}. Split that wall at the joint, so that walls meet at their ends.", own.line)) }
            }
            let (d1, d2, d3, d4) = (cross(x.a, x.b, y.a), cross(x.a, x.b, y.b), cross(y.a, y.b, x.a), cross(y.a, y.b, x.b));
            if d1 * d2 < 0. && d3 * d4 < 0. { return Err(format!("the walls of lines {} and {} cross each other. Split them at the crossing.", x.line, y.line)) }
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Props {
    pub area: f64,
    pub cx: f64,
    pub cy: f64,
    pub ixx: f64,
    pub iyy: f64,
    pub ixy: f64,
    pub j: Option<f64>,
    pub j_how: String,
    /// Walls that are not thin: line and thickness over length.
    pub thick: Vec<(usize, f64)>,
    pub parts: usize,
    /// Ends of walls that nearly meet: closer than a wall is thick, and not joined.
    pub near: Vec<((f64, f64), f64)>,
}

pub fn work(s: &Section) -> Result<Props, String> {
    let scale = s.walls.iter().flat_map(|w| [w.a.0, w.a.1, w.b.0, w.b.1]).fold(1., |m: f64, v| m.max(v.abs()));
    let area: f64 = s.walls.iter().map(|w| w.t * w.length()).sum();
    let cx = s.walls.iter().map(|w| w.t * w.length() * (w.a.0 + w.b.0) / 2.).sum::<f64>() / area;
    let cy = s.walls.iter().map(|w| w.t * w.length() * (w.a.1 + w.b.1) / 2.).sum::<f64>() / area;
    let (mut ixx, mut iyy, mut ixy, mut ixy_abs) = (0., 0., 0., 0.);
    for w in &s.walls {
        let (l, t) = (w.length(), w.t);
        let (c, sn) = ((w.b.0 - w.a.0) / l, (w.b.1 - w.a.1) / l);
        let (along, across) = (l.powi(3) * t / 12., l * t.powi(3) / 12.);
        let a = l * t;
        let (dx, dy) = ((w.a.0 + w.b.0) / 2. - cx, (w.a.1 + w.b.1) / 2. - cy);
        ixx += along * sn * sn + across * c * c + a * dy * dy;
        iyy += along * c * c + across * sn * sn + a * dx * dx;
        let term = (along - across) * sn * c + a * dx * dy;
        ixy += term;
        ixy_abs += term.abs();
    }
    // Opposite terms of a symmetric section leave a speck: it is 0, to the digits that the terms have.
    if ixy.abs() <= 1e-9 * ixy_abs { ixy = 0. }
    // The graph of the walls: joints are ends that meet.
    let tol = 1e-9 * scale;
    let mut nodes: Vec<(f64, f64)> = vec![];
    let mut at = |p: (f64, f64)| -> usize {
        match nodes.iter().position(|q| (q.0 - p.0).abs() <= tol && (q.1 - p.1).abs() <= tol) { Some(i) => i, None => { nodes.push(p); nodes.len() - 1 } }
    };
    let edges: Vec<(usize, usize)> = s.walls.iter().map(|w| (at(w.a), at(w.b))).collect();
    let mut comp: Vec<usize> = (0..nodes.len()).collect();
    fn root(c: &mut Vec<usize>, i: usize) -> usize { let mut i = i; while c[i] != i { c[i] = c[c[i]]; i = c[i]; } i }
    for (a, b) in &edges { let (ra, rb) = (root(&mut comp, *a), root(&mut comp, *b)); comp[ra] = rb; }
    let mut roots: Vec<usize> = (0..nodes.len()).map(|i| root(&mut comp, i)).collect();
    roots.sort();
    roots.dedup();
    let (mut j, mut why, mut how) = (Some(0.), String::new(), vec![]);
    for r in &roots {
        let ids: Vec<usize> = (0..edges.len()).filter(|k| root(&mut comp, edges[*k].0) == *r).collect();
        let n_nodes = (0..nodes.len()).filter(|i| root(&mut comp, *i) == *r).count();
        let degree = |i: usize| edges.iter().filter(|e| e.0 == i || e.1 == i).count();
        let all_two = (0..nodes.len()).filter(|i| root(&mut comp, *i) == *r).all(|i| degree(i) == 2);
        if ids.len() + 1 == n_nodes {
            let sum: f64 = ids.iter().map(|k| s.walls[*k].length() * s.walls[*k].t.powi(3)).sum();
            j = j.map(|v| v + sum / 3.);
            how.push("open: J = (1/3)·Σ L·t³");
        } else if ids.len() == n_nodes && all_two {
            // Walk the loop to get its enclosed area by the shoelace sum.
            let mut order = vec![edges[ids[0]].0];
            let mut prev = order[0];
            let mut cur = edges[ids[0]].1;
            while cur != order[0] {
                order.push(cur);
                let next = edges.iter().filter(|e| e.0 == cur || e.1 == cur).map(|e| if e.0 == cur { e.1 } else { e.0 }).find(|n| *n != prev).unwrap_or(order[0]);
                prev = cur;
                cur = next;
                if order.len() > nodes.len() { break }
            }
            let am = (0..order.len()).map(|i| { let (p, q) = (nodes[order[i]], nodes[order[(i + 1) % order.len()]]); p.0 * q.1 - q.0 * p.1 }).sum::<f64>().abs() / 2.;
            let flex: f64 = ids.iter().map(|k| s.walls[*k].length() / s.walls[*k].t).sum();
            j = j.map(|v| v + 4. * am * am / flex);
            how.push("one closed cell: J = 4·Am² / Σ(L/t)");
        } else {
            j = None;
            why = "a part of the section has branches inside a closed cell, or more than one cell. Its torsion constant is not worked out here.".into();
        }
    }
    how.dedup();
    // A corner that misses by a hair makes an open section of a tube, and its torsion constant hundreds of times too small.
    let mut near = vec![];
    for (i, p) in nodes.iter().enumerate() {
        let own: Vec<usize> = (0..edges.len()).filter(|k| edges[*k].0 == i || edges[*k].1 == i).collect();
        if own.len() != 1 { continue }
        let gap = (0..edges.len()).filter(|k| *k != own[0]).map(|k| (dist_to_segment(*p, s.walls[k].a, s.walls[k].b), s.walls[k].t.max(s.walls[own[0]].t))).filter(|(d, t)| d < t).map(|x| x.0).fold(f64::INFINITY, f64::min);
        if gap.is_finite() { near.push((*p, gap)) }
    }
    if !near.is_empty() {
        j = None;
        why = "walls that nearly meet are not joined, so it is not known whether the section is open or closed.".into();
    }
    let thick = s.walls.iter().filter(|w| w.t > w.length() / 10.).map(|w| (w.line, w.t / w.length())).collect();
    let props = Props { area, cx, cy, ixx, iyy, ixy, j, j_how: if j.is_some() { how.join("; ") } else { why }, thick, parts: roots.len(), near };
    if ![area, cx, cy, ixx, iyy, ixy, j.unwrap_or(0.)].iter().all(|v| v.is_finite()) { return Err("the numbers are too large: the result is not a number.".into()) }
    Ok(props)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics section FILE.section [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") { return bad(format!("{file} is not known.\n{usage}")) }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let s = match parse(&text) { Ok(s) => s, Err(e) => return bad(format!("{file}: {e}")) };
    let p = match work(&s) { Ok(p) => p, Err(e) => return bad(format!("{file}: {e}")) };
    let mut open: Vec<String> = p.thick.iter().map(|(l, r)| format!("The wall of line {l} is not thin: its thickness is {} of its length, and the thin-wall sums need at most 0.1. Overlaps at the joints and the shape of the corners count here, and the numbers may be far off.", quarter_units::number(*r))).collect();
    for ((x, y), gap) in &p.near { open.push(format!("The end at {}, {} is {} {} from another wall and does not touch it. Give both the same point if they are joined; a slit has to be wider than the wall is thick.", quarter_units::number(*x), quarter_units::number(*y), quarter_units::number(*gap), s.unit)) }
    if p.parts > 1 { open.push(format!("The section is in {} parts that do not touch. The second moments hold only when something makes the parts bend as one, and the torsion constant is the sum of parts that twist each on its own.", p.parts)) }
    if p.j.is_none() { open.push(format!("Torsion constant: {}", p.j_how)) }
    let code = if open.is_empty() { 0 } else { 5 };
    let u = &s.unit;
    if js {
        let v = json!({"title": s.title, "unit": u, "walls": s.walls.len(), "area": p.area, "cx": p.cx, "cy": p.cy, "ixx": p.ixx, "iyy": p.iyy, "ixy": p.ixy, "j": p.j, "j_how": p.j_how, "thin": p.thick.is_empty(), "not_checked": open, "exit": code});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let n = quarter_units::number;
    let mut t = format!("Section {} in {u}: {} walls, {} part{}\n", if s.title.is_empty() { "(no title)" } else { &s.title }, s.walls.len(), p.parts, if p.parts == 1 { "" } else { "s" });
    t += &format!("Area A = {} {u}²\nCentroid: x = {} {u}, y = {} {u}\nSecond moment about the centroid: Ixx = {} {u}⁴, Iyy = {} {u}⁴\nProduct of inertia Ixy = {} {u}⁴ (∫x·y dA)\n", n(p.area), n(p.cx), n(p.cy), n(p.ixx), n(p.iyy), n(p.ixy));
    match p.j { Some(j) => t += &format!("Torsion constant J = {} {u}⁴ ({})\n", n(j), p.j_how), None => t += "Torsion constant J: not checked\n" }
    for o in &open { t += &format!("Not checked: {o}\n") }
    if open.is_empty() { t += "All walls are thin.\n" }
    (t, String::new(), code)
}
