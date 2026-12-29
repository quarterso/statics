//! Row 154: the steady temperature of a solid part from its STEP file, solved here: `statics heat-solve FILE.heat [--json]`.
//!
//! ```text
//! statics heat 1
//! model = bracket.step
//! conductivity = 167 W/m/K
//! face = base: at z 0 mm, temperature 40 C             faces that lie in a plane x, y or z (in the axes of the file)
//! face = chip: at z 10 mm, x 20 mm to 40 mm, y 10 mm to 30 mm, heat 15 W      the same, inside a window, with heat that is let in
//! face = pipe: round z 0 mm; 0 mm; 5 mm, film 900 W/m2/K, air 20 C      faces round an axis along z: its x, its y and the radius
//! face = air: rest, film 25 W/m2/K, air 30 C           every face that no line above took
//! limit = 90 C
//! cells = 40                                            along the longest side; the second grid has half as many again
//! end of the heat
//! ```
//! The part is filled with cells, each a small block of the material. Heat flows between cells that touch, and through the true area of the
//! faces into the nearest cell. A face that no line takes lets nothing through, and that is said. Two grids are worked: the change between
//! them is counted against a PASS.

use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, Book, Got};
use crate::heat::{c, temperature};
use crate::hold::whole;
use crate::job::{need_pos, Job};
use crate::shop::pass;
use crate::verdict::Check;

pub const HEADER: &str = "statics heat 1";
pub const END: &str = "end of the heat";
const MOST: usize = 2_000_000;

type P = [f64; 3];
fn sub(a: P, b: P) -> P {
    crate::beams::sub(a, b)
}
fn cross(a: P, b: P) -> P {
    crate::beams::cross(a, b)
}
fn dot(a: P, b: P) -> f64 {
    crate::beams::dot3(a, b)
}

#[derive(Clone, Copy, Debug)]
pub enum Does {
    /// Held at a temperature, in K.
    Held(f64),
    /// Watts, spread evenly.
    Heat(f64),
    /// W/m²K, and K of what flows past.
    Film(f64, f64),
}

#[derive(Clone, Debug)]
pub struct Face {
    pub name: String,
    /// Axis and place in metres. None for the rest.
    pub at: Option<(usize, f64)>,
    /// Axis along x, y or z, its two other places and its radius.
    pub round: Option<(usize, [f64; 3])>,
    pub window: [Option<(f64, f64)>; 3],
    pub does: Does,
}

fn face(g: &Got) -> Result<Face, String> {
    let no = |what: &str| format!("line {}: {what}", g.0);
    let Some((name, rest)) = g.1.split_once(':') else { return Err(no("face = NAME: at z 0 mm, temperature 40 C.")) };
    let mut f = Face { name: name.trim().into(), at: None, round: None, window: [None; 3], does: Does::Heat(f64::NAN) };
    let (mut all, mut held, mut heat, mut film, mut air) = (false, None, None, None, None);
    let axis = |w: &str| ["x", "y", "z"].iter().position(|a| *a == w);
    for part in rest.split(',').map(str::trim) {
        let (word, more) = part.split_once(' ').unwrap_or((part, ""));
        let more = more.trim();
        let q = |k: Kind| field::qty(word, &(g.0, more.into()), k);
        let twice = match word {
            "rest" => std::mem::replace(&mut all, true),
            "at" => {
                let (a, v) = more.split_once(' ').ok_or_else(|| no("at needs an axis and a place, as in at z 0 mm."))?;
                let a = axis(a).ok_or_else(|| no("at needs x, y or z."))?;
                f.at.replace((a, field::qty("at", &(g.0, v.into()), Kind::LENGTH)?)).is_some()
            }
            "round" => {
                let (a, v) = more.split_once(' ').ok_or_else(|| no("round needs an axis, as in round z 0 mm; 0 mm; 5 mm."))?;
                let a = axis(a).ok_or_else(|| no("round needs x, y or z."))?;
                let v: Vec<f64> = v.split(';').map(|s| field::qty("round", &(g.0, s.trim().into()), Kind::LENGTH)).collect::<Result<_, _>>()?;
                let [p, q, radius] = v[..] else { return Err(no("round needs two places and a radius, with ; between them.")) };
                if radius <= 0. {
                    return Err(no("the radius is more than 0."));
                }
                f.round.replace((a, [p, q, radius])).is_some()
            }
            "x" | "y" | "z" => {
                let (a, b) = more.split_once(" to ").ok_or_else(|| no("a window is x 10 mm to 20 mm."))?;
                let (a, b) = (field::qty(word, &(g.0, a.into()), Kind::LENGTH)?, field::qty(word, &(g.0, b.into()), Kind::LENGTH)?);
                if a >= b {
                    return Err(no("a window goes from the smaller place to the larger one."));
                }
                f.window[axis(word).unwrap_or(0)].replace((a, b)).is_some()
            }
            "temperature" => held.replace(temperature(more, None).map_err(|e| no(&e))?).is_some(),
            "air" => air.replace(temperature(more, None).map_err(|e| no(&e))?).is_some(),
            "heat" => heat.replace(q(Kind::POWER)?).is_some(),
            "film" => film.replace(q(Kind::TRANSFER)?).is_some(),
            _ => return Err(no(&format!("\"{part}\" is not understood. It begins with at, round, rest, x, y, z, temperature, heat, film or air."))),
        };
        if twice {
            return Err(no(&format!("{word} is there twice.")));
        }
    }
    if usize::from(all) + usize::from(f.at.is_some()) + usize::from(f.round.is_some()) != 1 {
        return Err(no("a face line says one of at, round and rest."));
    }
    if all && f.window.iter().any(Option::is_some) {
        return Err(no("rest takes no window."));
    }
    f.does = match (held, heat, film, air) {
        (Some(t), None, None, None) => Does::Held(t),
        (None, Some(q), None, None) => Does::Heat(q),
        (None, None, Some(h), Some(t)) if h > 0. => Does::Film(h, t),
        _ => return Err(no("a face has a temperature, or heat, or a film of more than 0 together with air.")),
    };
    Ok(f)
}

/// One small piece of the outside: its place, the way into the part, its area, and the line that took it.
struct Patch {
    at: P,
    into: P,
    area: f64,
    of: Option<usize>,
}

pub struct Solved {
    /// Coldest and hottest on the outside and inside, in K, and where it is hottest.
    pub least: f64,
    pub most: f64,
    pub place: P,
    /// For each face line: its area, the heat that it lets in, and its mean and its largest temperature.
    pub faces: Vec<[f64; 4]>,
    /// Area that no line took.
    pub closed: f64,
    pub cells: usize,
    /// Of the volume of the cells over that of the part.
    pub volume: f64,
}

/// The temperature of a closed body of triangles (metres). `n`: cells along its longest side.
pub fn solve(tris: &[[P; 3]], k: f64, faces: &[Face], n: usize) -> Result<Solved, String> {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in tris.iter().flatten() {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    let side = sub(hi, lo);
    let long = side.iter().copied().fold(0.0f64, f64::max);
    let count = side.map(|s| ((s / long * n as f64).round() as usize).max(3));
    let h = [0, 1, 2].map(|a| side[a] / count[a] as f64);
    let all = count[0] * count[1] * count[2];
    if all > MOST {
        return Err(format!("{all} cells are more than the {MOST} that are worked. Write fewer cells."));
    }
    let at = |i: usize, j: usize, l: usize| (i * count[1] + j) * count[2] + l;
    // Along each row of cells the crossings with the faces say where the material is. The row is a hair off the middle, so that it meets no edge.
    let mut number_of = vec![u32::MAX; all];
    let mut rows: Vec<Vec<f64>> = vec![vec![]; count[1] * count[2]];
    let off = [0.013_71 * h[1], 0.008_93 * h[2]];
    let mid = |a: usize, i: usize| lo[a] + (i as f64 + 0.5) * h[a];
    for t in tris {
        let range = |a: usize| -> (usize, usize) {
            let (l, m) = t.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p[a]), r.1.max(p[a])));
            ((((l - lo[a]) / h[a] - 1.).floor().max(0.)) as usize, ((((m - lo[a]) / h[a]).ceil().max(0.)) as usize).min(count[a] - 1))
        };
        let (ry, rz) = (range(1), range(2));
        for j in ry.0..=ry.1 {
            for l in rz.0..=rz.1 {
                let (y, z) = (mid(1, j) + off[0], mid(2, l) + off[1]);
                let edge = |a: P, b: P| (b[1] - a[1]) * (z - a[2]) - (b[2] - a[2]) * (y - a[1]);
                let w = [edge(t[1], t[2]), edge(t[2], t[0]), edge(t[0], t[1])];
                if (w.iter().all(|v| *v > 0.)) || (w.iter().all(|v| *v < 0.)) {
                    let s = w[0] + w[1] + w[2];
                    rows[j * count[2] + l].push((0..3).map(|i| w[i] / s * t[i][0]).sum());
                }
            }
        }
    }
    let mut cells: Vec<[usize; 3]> = vec![];
    for i in 0..count[0] {
        for j in 0..count[1] {
            for l in 0..count[2] {
                let row = &rows[j * count[2] + l];
                if row.iter().filter(|x| **x < mid(0, i)).count() % 2 == 1 {
                    number_of[at(i, j, l)] = cells.len() as u32;
                    cells.push([i, j, l]);
                }
            }
        }
    }
    if rows.iter().any(|r| r.len() % 2 == 1) {
        return Err("the faces of the part do not close: a line through it comes in and does not go out.".into());
    }
    // Which faces a line takes: all three corners lie in its plane or on its cylinder.
    let near = 1e-5 * long;
    let takes = |f: &Face, t: &[P; 3]| {
        // The corners of a flat end stand on the circle too: a round face looks square to its axis.
        let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        f.round.is_none_or(|(x, _)| n[x].abs() <= 0.02 * dot(n, n).sqrt()) && t.iter().all(|q| {
            f.at.is_none_or(|(x, v)| (q[x] - v).abs() <= near) && f.round.is_none_or(|(x, [a, b, r])| {
                // The two other axes in the order x, y, z.
                let (u, w) = ([1, 0, 0][x], [2, 2, 1][x]);
                ((q[u] - a).hypot(q[w] - b) - r).abs() <= 10. * near
            })
        })
    };
    let rest = |f: &Face| f.at.is_none() && f.round.is_none();
    if cells.is_empty() {
        return Err("the part is thinner than a cell everywhere. Write more cells.".into());
    }
    let m = cells.len();
    let mut diagonal = vec![0.; m];
    let mut right = vec![0.; m];
    let mut links: Vec<(u32, u32, f64)> = vec![];
    for (c, p) in cells.iter().enumerate() {
        for a in 0..3 {
            let mut q = *p;
            q[a] += 1;
            if q[a] < count[a] {
                let o = number_of[at(q[0], q[1], q[2])];
                if o != u32::MAX {
                    let g = k * h[(a + 1) % 3] * h[(a + 2) % 3] / h[a];
                    links.push((c as u32, o, g));
                    diagonal[c] += g;
                    diagonal[o as usize] += g;
                }
            }
        }
    }
    let least = h.iter().copied().fold(f64::MAX, f64::min);
    // The outside in pieces of at most a quarter of a cell.
    let mut patches: Vec<Patch> = vec![];
    let mut volume = 0.;
    for t in tris {
        let normal = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let twice = dot(normal, normal).sqrt();
        if twice <= 0. {
            continue;
        }
        volume += dot(t[0], normal) / 6.;
        let longest = (0..3).map(|i| { let e = sub(t[(i + 1) % 3], t[i]); dot(e, e).sqrt() }).fold(0.0f64, f64::max);
        let parts = ((longest / (0.25 * least)).ceil() as usize).clamp(1, 2000);
        let inward = normal.map(|v| -v / twice);
        for i in 0..parts {
            for j in 0..parts - i {
                let ways = if i + j + 1 < parts { 2 } else { 1 };
                for up in 0..ways {
                    let (a, b) = if up == 0 { (i as f64 + 1. / 3., j as f64 + 1. / 3.) } else { (i as f64 + 2. / 3., j as f64 + 2. / 3.) };
                    let (a, b) = (a / parts as f64, b / parts as f64);
                    let p = [0, 1, 2].map(|x| t[0][x] + a * (t[1][x] - t[0][x]) + b * (t[2][x] - t[0][x]));
                    let inside = |f: &Face| f.window.iter().enumerate().all(|(x, w)| w.is_none_or(|w| p[x] >= w.0 && p[x] <= w.1));
                    let of = faces.iter().position(|f| !rest(f) && takes(f, t) && inside(f)).or_else(|| faces.iter().position(rest));
                    patches.push(Patch { at: p, into: inward, area: twice / 2. / (parts * parts) as f64, of });
                }
            }
        }
    }
    if volume <= 0. {
        return Err("the faces of the part look inwards. Export it again.".into());
    }
    let area: Vec<f64> = (0..faces.len()).map(|f| patches.iter().filter(|p| p.of == Some(f)).map(|p| p.area).sum()).collect();
    for (f, a) in faces.iter().zip(&area) {
        if *a <= 0. {
            return Err(format!("the face \"{}\" was not found: no face of the part lies there, or lines above it took it all.", f.name));
        }
    }
    let closed: f64 = patches.iter().filter(|p| p.of.is_none()).map(|p| p.area).sum();
    // Each piece belongs to the cell nearest to the point half a cell under it.
    let mut meets: Vec<(usize, usize, f64)> = vec![];
    for (i, p) in patches.iter().enumerate() {
        let Some(f) = p.of else { continue };
        let deep = 0.5 * (0..3).map(|a| (p.into[a] * h[a]).abs()).sum::<f64>();
        let q = [0, 1, 2].map(|a| p.at[a] + p.into[a] * deep);
        let o = [0, 1, 2].map(|a| ((q[a] - lo[a]) / h[a]).floor() as i64);
        let mut best: Option<(f64, usize, P)> = None;
        for reach in 1..=3i64 {
            for x in -reach..=reach {
                for y in -reach..=reach {
                    for z in -reach..=reach {
                        let g = [o[0] + x, o[1] + y, o[2] + z];
                        if (0..3).any(|a| g[a] < 0 || g[a] >= count[a] as i64) {
                            continue;
                        }
                        let u = g.map(|v| v as usize);
                        let c = number_of[at(u[0], u[1], u[2])];
                        if c != u32::MAX {
                            let m = [mid(0, u[0]), mid(1, u[1]), mid(2, u[2])];
                            let e = sub(m, q);
                            let d = dot(e, e);
                            if best.is_none_or(|b| d < b.0) {
                                best = Some((d, c as usize, m));
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        let Some((_, c, m)) = best else { return Err("a part of the outside is thinner than a cell. Write more cells.".into()) };
        let way = dot(sub(m, p.at), p.into).max(0.25 * least);
        let under = k * p.area / way;
        match faces[f].does {
            Does::Held(t) => { diagonal[c] += under; right[c] += under * t; }
            Does::Heat(q) => right[c] += q * p.area / area[f],
            Does::Film(s, t) => {
                let g = 1. / (1. / (s * p.area) + 1. / under);
                diagonal[c] += g;
                right[c] += g * t;
            }
        }
        meets.push((i, c, under));
    }
    if !faces.iter().any(|f| !matches!(f.does, Does::Heat(_))) {
        return Err("no face lets the heat out: give one a temperature or a film.".into());
    }
    // Conjugate gradients, each cell on its own scale.
    let start = faces.iter().find_map(|f| match f.does { Does::Held(t) | Does::Film(_, t) => Some(t), Does::Heat(_) => None }).unwrap_or(0.);
    let times = |x: &[f64]| -> Vec<f64> {
        let mut y: Vec<f64> = x.iter().zip(&diagonal).map(|(a, b)| a * b).collect();
        for (a, b, g) in &links {
            y[*a as usize] -= g * x[*b as usize];
            y[*b as usize] -= g * x[*a as usize];
        }
        y
    };
    if diagonal.iter().any(|d| *d <= 0.) {
        return Err("a cell of the part touches no other. Write more cells.".into());
    }
    let mut x = vec![start; m];
    let mut r: Vec<f64> = right.iter().zip(times(&x)).map(|(a, b)| a - b).collect();
    let mut z: Vec<f64> = r.iter().zip(&diagonal).map(|(a, b)| a / b).collect();
    let mut p = z.clone();
    let mut rz = crate::sky::dot(&r, &z);
    let goal = 1e-24 * rz;
    let mut turns = 0;
    while rz > goal && rz > 0. {
        turns += 1;
        if turns > 20_000 {
            return Err("the temperatures did not settle: a piece of the part may touch nothing that holds it.".into());
        }
        let q = times(&p);
        let a = rz / crate::sky::dot(&p, &q);
        x.iter_mut().zip(&p).for_each(|(v, w)| *v += a * w);
        r.iter_mut().zip(&q).for_each(|(v, w)| *v -= a * w);
        z = r.iter().zip(&diagonal).map(|(a, b)| a / b).collect();
        let next = crate::sky::dot(&r, &z);
        let b = next / rz;
        p.iter_mut().zip(&z).for_each(|(v, w)| *v = w + b * *v);
        rz = next;
    }
    let mut s = Solved { least: f64::MAX, most: f64::MIN, place: [0.; 3], faces: vec![[0., 0., 0., f64::MIN]; faces.len()], closed, cells: m, volume: m as f64 * h[0] * h[1] * h[2] / volume };
    let see = |t: f64, p: P, s: &mut Solved| {
        s.least = s.least.min(t);
        if t > s.most {
            (s.most, s.place) = (t, p);
        }
    };
    for (t, c) in x.iter().zip(&cells) {
        see(*t, [mid(0, c[0]), mid(1, c[1]), mid(2, c[2])], &mut s);
    }
    for (i, c, under) in meets {
        let (p, inner) = (&patches[i], x[c]);
        let Some(f) = p.of else { continue };
        let (t, q) = match faces[f].does {
            Does::Held(t) => (t, under * (t - inner)),
            Does::Heat(w) => { let q = w * p.area / area[f]; (inner + q / under, q) }
            Does::Film(g, t) => { let g = g * p.area; let skin = (under * inner + g * t) / (under + g); (skin, g * (t - skin)) }
        };
        see(t, p.at, &mut s);
        let o = &mut s.faces[f];
        o[0] += p.area;
        o[1] += q;
        o[2] += t * p.area / area[f];
        o[3] = o[3].max(t);
    }
    Ok(s)
}

pub fn run(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "heat")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let file = b.need("model", "The STEP file of the part.")?;
    let unit = b.once("model unit")?;
    let k = need_pos(&mut b, "conductivity", Kind::CONDUCTIVITY)?;
    let faces: Vec<Face> = b.many("face").iter().map(face).collect::<Result<_, _>>()?;
    let limit = b.once("limit")?.map(|g| temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    let n = b.once("cells")?.map_or(Ok(30), |g| whole("cells", &g, 6, 200))?;
    b.finish("title, model, model unit, conductivity, face, limit, cells")?;
    if faces.iter().filter(|f| f.at.is_none() && f.round.is_none()).count() > 1 {
        return Err("two lines take the rest of the faces.".into());
    }
    let path = quarter_engine::reach::beside(dir, &file.1);
    let bytes = quarter_report::read_file(&path, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", file.1))?;
    let model = quarter_solid::read(&file.1, &bytes).map_err(|e| format!("{}: {e}", file.1))?;
    let step = crate::clash::is_step(&file.1);
    let mm = match (model.size, unit.as_ref().map(|u| u.1.as_str())) {
        (quarter_solid::Size::Said, None) => 1.,
        (quarter_solid::Size::Said, Some(_)) => return Err("the file says its own unit, so model unit has no place.".into()),
        (quarter_solid::Size::Assumed, Some("mm")) if !step => 1.,
        (quarter_solid::Size::Assumed, Some("in")) if !step => 25.4,
        _ => return Err("the file does not say its unit of length. For an STL write model unit = mm or in; export a STEP file again with its unit.".into()),
    };
    if model.bodies.len() != 1 {
        return Err(format!("the file has {} bodies, and one part of one material is worked.", model.bodies.len()));
    }
    let gaps = if step { quarter_solid::step::left_out(&String::from_utf8_lossy(&bytes))? } else { vec![] };
    if model.missing > 0 || !gaps.is_empty() {
        return Err(format!("the part was not read whole, so it cannot be solved: {} face(s) could not be drawn{}.", model.missing, gaps.first().map_or(String::new(), |g| format!("; {g}"))));
    }
    let tris: Vec<[P; 3]> = (0..model.faces.len()).map(|f| model.corners(f).map(|p| p.map(|v| f64::from(v) * mm / 1000.))).collect();
    let (coarse, fine) = (solve(&tris, k, &faces, n)?, solve(&tris, k, &faces, n + n / 2)?);
    let mut j = Job::new(format!("Steady temperature of a part {title}"));
    j.value("hottest", c(fine.most), "C");
    j.value("coldest", c(fine.least), "C");
    j.value("cells", fine.cells as f64, "");
    j.lines.push(format!("hottest at x {} mm, y {} mm, z {} mm", number(fine.place[0] * 1e3), number(fine.place[1] * 1e3), number(fine.place[2] * 1e3)));
    let (mut sum, mut size) = (0.0f64, 0.0f64);
    for (f, v) in faces.iter().zip(&fine.faces) {
        j.value(format!("{}, area", f.name), v[0] * 1e6, "mm²");
        j.value(format!("{}, heat let in", f.name), v[1], "W");
        j.value(format!("{}, mean temperature", f.name), c(v[2]), "C");
        j.value(format!("{}, hottest", f.name), c(v[3]), "C");
        sum += v[1];
        size += v[1].abs();
    }
    j.checks.push(if sum.abs() <= 1e-6 * size.max(1e-12) { pass("what comes in goes out", format!("{} W are left of {} W", number(sum), number(size / 2.))) } else { Check::not_checked("what comes in goes out", format!("{} W are left of {} W, so the numbers are not settled.", number(sum), number(size / 2.))) });
    // The change of the hottest place, against how far the temperatures reach.
    let (change, reach) = ((fine.most - coarse.most).abs(), fine.most - fine.least);
    j.value("change of the hottest between two grids", change, "K");
    j.checks.push(if change <= 0.03 * reach.max(1e-9) { pass("fine enough", format!("{} K between two grids, of {} K in the part", number(change), number(reach))) } else { Check::not_checked("fine enough", format!("{} K between two grids, of {} K in the part. Write more cells.", number(change), number(reach))) });
    j.checks.push(if (fine.volume - 1.).abs() <= 0.05 { pass("the cells fill the part", format!("{} % of its volume", number(fine.volume * 100.))) } else { Check::not_checked("the cells fill the part", format!("{} % of its volume: walls are thinner than the cells can show. Write more cells.", number(fine.volume * 100.))) });
    match limit {
        // A first order grid may still go on by about twice the last change.
        Some(l) if fine.most <= l && fine.most + 2. * change > l => j.checks.push(Check::not_checked("hottest place", format!("{} C with {} K of change between the grids is too near to the limit {} C. Write more cells.", number(c(fine.most)), number(change), number(c(l))))),
        Some(l) => j.checks.push(Check::at_most("hottest place", c(fine.most), c(l), "K", format!("{} C against {} C", number(c(fine.most)), number(c(l))))),
        None => j.checks.push(Check::not_checked("hottest place", format!("{} C. No limit was typed.", number(c(fine.most))))),
    }
    if fine.closed > 0. {
        j.notes.push(format!("{} mm² of the outside were taken by no line and let nothing through.", number(fine.closed * 1e6)));
    }
    j.notes.push("Steady heat in one solid of one conductivity that does not change with temperature. The films are typed: no flow of air or water is worked, no radiation, no contact between parts, no time.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::rowsb::one_file_in("heat-solve", argv, run)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A solid bar of 24 sides, 10 mm in radius and 20 mm long: its round face is 24 x 2 r sin(7.5 deg) x 20 mm, without the two ends,
    /// whose triangles have all their corners on the same circle.
    #[test]
    fn a_round_face_does_not_take_the_flat_ends() {
        let at = |i: usize, z: f64| -> P { let a = (i % 24) as f64 * std::f64::consts::PI / 12.; [0.01 * a.cos(), 0.01 * a.sin(), z] };
        let mut tris: Vec<[P; 3]> = vec![];
        for i in 0..24 {
            tris.push([at(i, 0.), at(i + 1, 0.), at(i + 1, 0.02)]);
            tris.push([at(i, 0.), at(i + 1, 0.02), at(i, 0.02)]);
        }
        for i in 1..23 {
            tris.push([at(0, 0.), at(i + 1, 0.), at(i, 0.)]);
            tris.push([at(0, 0.02), at(i, 0.02), at(i + 1, 0.02)]);
        }
        let face = |name: &str, at, round, does| Face { name: name.into(), at, round, window: [None; 3], does };
        let faces = [face("side", None, Some((2, [0., 0., 0.01])), Does::Film(100., 300.)), face("end", Some((2, 0.)), None, Does::Heat(5.))];
        let s = solve(&tris, 167., &faces, 12).expect("solved");
        let side = 24. * 0.02 * (7.5f64).to_radians().sin() * 0.02;
        assert!((s.faces[0][0] / side - 1.).abs() < 1e-6, "{} is not {side}", s.faces[0][0]);
        assert!((s.faces[0][1] + 5.).abs() < 1e-6 && s.closed > 0.);
    }
}
