//! Row 99: a part made ready for 3D printing: `statics print PART.stl --build "220 220 250 mm" --wall "1.2 mm"
//! --overhang 45`. Whether the surface is closed, whether it fits the printer, how much of it hangs in each of the six
//! ways of setting it down (and about how much support that takes), and where its walls are thinner than you allow.
//! The limits are yours, from your printer and material. STL, OBJ, 3MF or STEP.

use std::collections::{HashMap, HashSet};

use quarter_units::{number, Kind};

use crate::job::Job;
use crate::verdict::{self, Check};

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How far along the ray the triangle is met, if it is.
fn hit(o: V, d: V, t: [V; 3]) -> Option<f64> {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = sub(o, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    (u >= -1e-9 && v >= -1e-9 && u + v <= 1. + 1e-9).then(|| dot(e2, q) / det).filter(|x| *x > 1e-6)
}

struct Way {
    up: &'static str,
    height: f64,
    fits: bool,
    area: f64,
    support: f64,
}

pub fn run(name: &str, bytes: &[u8], build: V, wall: Option<f64>, overhang: f64) -> Result<Job, String> {
    let mut m = quarter_solid::read(name, bytes)?;
    m.weld();
    if m.missing > 0 {
        return Err(format!("{} face(s) of the file could not be read, so the part is not whole.", m.missing));
    }
    let pts: Vec<V> = m.points.iter().map(|p| p.map(f64::from)).collect();
    let mut tri: Vec<[V; 3]> = m.faces.iter().map(|f| f.map(|i| pts[i as usize])).collect();
    // Closed: every edge is used once in each direction.
    let mut edges: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
    for f in &m.faces {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            let e = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
            e.0 += 1;
            e.1 += if a < b { 1 } else { -1 };
        }
    }
    let open = edges.values().filter(|e| **e != (2, 0)).count();
    let volume: f64 = tri.iter().map(|t| dot(t[0], cross(t[1], t[2])) / 6.).sum();
    if volume < 0. {
        tri.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let normal: Vec<(V, f64)> = tri.iter().map(|t| {
        let c = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let l = dot(c, c).sqrt();
        (if l > 0. { c.map(|x| x / l) } else { [0.; 3] }, l / 2.)
    }).collect();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for t in &tri {
        for p in t {
            (0..3).for_each(|k| {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            });
        }
    }
    let size = sub(hi, lo);
    let mut j = Job::new(format!("Print check {name}"));
    // Parts of a STEP file that were not read, or a unit that it does not say: what is here may not be the part.
    let gaps = if crate::clash::is_step(name) { quarter_solid::step::left_out(&String::from_utf8_lossy(bytes))? } else { vec![] };
    j.value("size x", size[0], "mm");
    j.value("size y", size[1], "mm");
    j.value("size z", size[2], "mm");
    j.value("volume", volume.abs() / 1000., "cm³");
    j.checks.push(Check::with_margin("closed surface", -(open as f64), 1., "edges", if open == 0 { "every edge joins two faces".into() } else { format!("{open} edge(s) are open or shared wrongly: repair the mesh") }));
    let lean = -(overhang.to_radians().sin());
    let mut ways = vec![];
    for (up, axis, s) in [("+z", 2, 1.), ("-z", 2, -1.), ("+x", 0, 1.), ("-x", 0, -1.), ("+y", 1, 1.), ("-y", 1, -1.)] {
        let base = if s > 0. { lo[axis] } else { -hi[axis] };
        let (mut area, mut support) = (0., 0.);
        for (t, (n, a)) in tri.iter().zip(&normal) {
            let down = n[axis] * s;
            let h = t.map(|p| p[axis] * s - base);
            let flat_on_bed = h.iter().all(|x| *x < 0.05);
            if down < lean - 1e-6 && !flat_on_bed {
                area += a;
                support += a * -down * (h[0] + h[1] + h[2]) / 3.;
            }
        }
        let others: Vec<f64> = (0..3).filter(|k| *k != axis).map(|k| size[k]).collect();
        let height = size[axis];
        let on = |a: f64, b: f64| a <= build[0] + 1e-6 && b <= build[1] + 1e-6;
        let fits = height <= build[2] + 1e-6 && (on(others[0], others[1]) || on(others[1], others[0]));
        ways.push(Way { up, height, fits, area, support });
    }
    for w in &ways {
        j.lines.push(format!("  {} up: height {} mm, overhang {} mm², support about {} cm³{}", w.up, number(w.height), number(w.area), number(w.support / 1000.), if w.fits { "" } else { ", does not fit the printer" }));
    }
    // The way to set it down: of those that fit, the least support, then the lowest.
    let best = ways.iter().filter(|w| w.fits).min_by(|a, b| (a.support, a.height).partial_cmp(&(b.support, b.height)).unwrap_or(std::cmp::Ordering::Equal));
    match best {
        Some(w) => {
            j.lines.push(format!("Set it down with {} up.", w.up));
            j.value("overhang area in that way", w.area, "mm²");
            j.value("support in that way (at most about)", w.support / 1000., "cm³");
            j.checks.push(Check::with_margin("fits the printer", 0., 1., "", format!("it fits with {} up", w.up)));
        }
        None => j.checks.push(Check::with_margin("fits the printer", -1., 1., "", "it fits in none of the six ways along its axes; a turn at a slant is not tried")),
    }
    // Walls: from the middle of a face straight inward to the next face.
    match wall {
        None => j.checks.push(Check::not_checked("walls", "no smallest wall was typed.")),
        Some(_) if open > 0 => j.checks.push(Check::not_checked("walls", "the surface is not closed, so inside is not known.")),
        Some(w) => {
            // Each face is tried near its corners, at its middle and on a grid as fine as the wall, as far as the work
            // allows. Between two flat faces the thickness changes evenly, so its least is at a corner.
            const WORK: usize = 100_000_000;
            // Triangles that lie in one plane and share an edge are one flat face; and which flat faces touch.
            let mut flat: Vec<usize> = (0..tri.len()).collect();
            fn root(f: &mut [usize], mut i: usize) -> usize {
                while f[i] != i {
                    f[i] = f[f[i]];
                    i = f[i];
                }
                i
            }
            let mut sides: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
            for (i, f) in m.faces.iter().enumerate() {
                for k in 0..3 {
                    let (a, b) = (f[k], f[(k + 1) % 3]);
                    sides.entry((a.min(b), a.max(b))).or_default().push(i);
                }
            }
            for s in sides.values() {
                if let [a, b] = s[..] {
                    if dot(normal[a].0, normal[b].0) > 0.99999 {
                        let (x, y) = (root(&mut flat, a), root(&mut flat, b));
                        flat[x] = y;
                    }
                }
            }
            let group: Vec<usize> = (0..tri.len()).map(|i| root(&mut flat, i)).collect();
            let mut around: HashMap<u32, Vec<usize>> = HashMap::new();
            for (i, f) in m.faces.iter().enumerate() {
                for v in f {
                    let a = around.entry(*v).or_default();
                    if !a.contains(&group[i]) {
                        a.push(group[i]);
                    }
                }
            }
            let mut touch: HashSet<(usize, usize)> = HashSet::new();
            for a in around.values() {
                for x in a {
                    for y in a {
                        touch.insert((*x, *y));
                    }
                }
            }
            let rays = WORK / tri.len().max(1);
            let step = (tri.len() * 4).div_ceil(rays.max(1)).max(1);
            let finest = (1..=40usize).take_while(|n| tri.len().div_ceil(step) * ((n + 1) * (n + 2) / 2 + 1) <= rays).last().unwrap_or(1);
            let (mut least, mut thin, mut tried, mut lost) = (f64::MAX, 0, 0, 0);
            for (i, (t, (n, a))) in tri.iter().zip(&normal).enumerate().step_by(step) {
                if *a <= 0. {
                    continue;
                }
                let longest = (0..3).map(|k| dot(sub(t[(k + 1) % 3], t[k]), sub(t[(k + 1) % 3], t[k])).sqrt()).fold(0., f64::max);
                let parts = ((longest / w).ceil() as usize).clamp(1, finest);
                let middle = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.);
                let mut places = vec![middle];
                for u in 0..=parts {
                    for v in 0..=parts - u {
                        let (u, v) = (u as f64 / parts as f64, v as f64 / parts as f64);
                        // Pulled a little inward, off the edges.
                        places.push([0, 1, 2].map(|k| middle[k] + 0.999 * (t[0][k] + u * (t[1][k] - t[0][k]) + v * (t[2][k] - t[0][k]) - middle[k])));
                    }
                }
                let d = n.map(|x| -x);
                for o in places {
                    let mut found = (f64::MAX, 0);
                    for (k, u) in tri.iter().enumerate() {
                        if k != i {
                            if let Some(x) = hit(o, d, *u) {
                                if x < found.0 {
                                    found = (x, k);
                                }
                            }
                        }
                    }
                    if found.0 == f64::MAX {
                        lost += 1;
                        continue;
                    }
                    // A wall is between two faces that stand against each other, within 45 degrees. Others meet in a corner,
                    // also one with its tip cut off. What a sharp notch leaves is measured from its edge, below.
                    if dot(*n, normal[found.1].0) > -0.7 {
                        continue;
                    }
                    tried += 1;
                    least = least.min(found.0);
                    if found.0 < w - 1e-4 {
                        thin += 1;
                    }
                }
            }
            // The bottom of a notch or an inner corner: from along each such edge straight in, between its two faces.
            let mut inner: Vec<((u32, u32), usize, usize)> = sides.iter().filter_map(|(e, s)| {
                let [a, b] = s[..] else { return None };
                let far = *m.faces[b].iter().find(|v| **v != e.0 && **v != e.1)?;
                (group[a] != group[b] && dot(normal[a].0, sub(pts[far as usize], pts[e.0 as usize])) > 1e-6).then_some((*e, a, b))
            }).collect();
            inner.sort_unstable();
            let skip = (inner.len() * 3).div_ceil(rays.max(1)).max(1);
            if skip > 1 {
                lost += 1;
            }
            for &(e, a, b) in inner.iter().step_by(skip) {
                let sum = [0, 1, 2].map(|k| normal[a].0[k] + normal[b].0[k]);
                let l = dot(sum, sum).sqrt();
                if l < 1e-6 {
                    continue;
                }
                let d = sum.map(|x| -x / l);
                let (p, q) = (pts[e.0 as usize], pts[e.1 as usize]);
                for t in [0.001, 0.5, 0.999] {
                    let o = [0, 1, 2].map(|k| p[k] + t * (q[k] - p[k]));
                    let mut found = (f64::MAX, 0);
                    for (k, u) in tri.iter().enumerate() {
                        if group[k] != group[a] && group[k] != group[b] {
                            if let Some(x) = hit(o, d, *u) {
                                if x < found.0 {
                                    found = (x, k);
                                }
                            }
                        }
                    }
                    if found.0 == f64::MAX {
                        continue;
                    }
                    // It is a wall where the ray leaves through a face that stands square to it, within 45 degrees. A thin
                    // place that leaves aslant, through a face that does not touch the edge's two, is not judged: no PASS.
                    if dot(d, normal[found.1].0) < 0.7 {
                        if found.0 < w - 1e-4 && !touch.contains(&(group[a], group[found.1])) && !touch.contains(&(group[b], group[found.1])) {
                            lost += 1;
                        }
                        continue;
                    }
                    tried += 1;
                    least = least.min(found.0);
                    if found.0 < w - 1e-4 {
                        thin += 1;
                    }
                }
            }
            if tried == 0 {
                j.checks.push(Check::not_checked("walls", "no two faces stand against each other."));
            } else {
                j.value("thinnest wall found", least, "mm");
                j.value("places tried", tried as f64, "");
                j.value("places too thin", thin as f64, "");
                if thin == 0 && (step > 1 || lost > 0) {
                    j.checks.push(Check::not_checked("walls", format!("none of the {tried} places tried is under {} mm, but not every face or ray could be judged.", number(w))));
                } else {
                    j.checks.push(Check::with_margin("walls", least - w, w, "mm", format!("thinnest {} mm against at least {} mm, {thin} of {tried} places under it", number(least), number(w))));
                }
            }
        }
    }
    if !gaps.is_empty() {
        for n in ["closed surface", "fits the printer", "walls"] {
            crate::hold::no_pass(&mut j, n, "The file was not read whole (see below).");
        }
        for g in gaps {
            j.checks.push(Check::not_checked("every part read", g));
        }
    } else if m.size == quarter_solid::Size::Assumed {
        j.notes.push("The file gives no unit. Millimeters assumed.".into());
    }
    j.notes.push("Walls are measured along the normal from points near the corners, the middle and a grid of each face, to a face that stands against it within 45 degrees, and from each inner edge to a face square to it; faces that lean more are taken to meet in a corner. A thin spot between those points can be missed. Support is the volume under every hanging face down to the bed, also where the part itself is in the way. Only the six ways along the axes are tried.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics print PART.stl --build \"220 220 250 mm\" --overhang 45 [--wall \"1.2 mm\"] [--json]";
    let (mut file, mut build, mut wall, mut over, mut js) = (None, None, None, None, false);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--build" | "--wall" | "--overhang" => {
                let Some(v) = it.next() else { return verdict::bad(format!("{a} needs a value.\n{usage}")) };
                *match a.as_str() { "--build" => &mut build, "--wall" => &mut wall, _ => &mut over } = Some(v);
            }
            f if !f.starts_with("--") && file.is_none() => file = Some(a),
            _ => return verdict::bad(usage.into()),
        }
    }
    let (Some(file), Some(build), Some(over)) = (file, build, over) else { return verdict::bad(usage.into()) };
    let done = (|| -> Result<Job, String> {
        let v: Vec<&str> = build.split_whitespace().collect();
        let [x, y, z, u] = v[..] else { return Err("--build is three sizes and a unit, as in \"220 220 250 mm\".".to_string()) };
        let f = quarter_units::units(u).filter(|x| x.1 == Kind::LENGTH).ok_or("--build needs a length unit.")?.0 * 1e3;
        let n = |s: &str| crate::verdict::plain_number("--build", s).map(|v| v * f);
        let wall = wall.map(|w| quarter_units::read(w, Kind::LENGTH, "").map(|v| v * 1e3).map_err(|e| format!("--wall: {e}"))).transpose()?;
        if wall.is_some_and(|w| !(w > 0.)) {
            return Err("--wall is more than 0.".into());
        }
        let over = crate::verdict::plain_number("--overhang", over)?;
        if !(0. ..90.).contains(&over) {
            return Err("--overhang is the angle from upright, 0 to under 90 degrees, that prints without support.".into());
        }
        let bytes = quarter_report::read_file(file, crate::LARGEST_FILE).map_err(|e| format!("{file}: {e}"))?;
        let name = std::path::Path::new(file).file_name().unwrap_or_default().to_string_lossy().into_owned();
        run(&name, &bytes, [n(x)?, n(y)?, n(z)?], wall, over).map_err(|e| format!("{name}: {e}"))
    })();
    match done {
        Ok(j) => j.out(js),
        Err(e) => verdict::bad(e),
    }
}
