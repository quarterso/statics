//! Rows 89, 92 and 93: stress and stiffness, temperature, natural frequencies and vibration of a real part by finite elements: `statics fe FILE.fe [--json]`.
//!
//! ```text
//! statics fe 1
//! job = static                                  or heat, modes or response
//! mesh = bracket.inp                            solid elements C3D10, C3D8 or C3D4, as Gmsh, FreeCAD and CalculiX write them
//! mesh unit = mm
//! finer mesh = bracket-fine.inp                 the same part again: without it a stress is not passed
//! E = 200 GPa
//! nu = 0.3
//! fix = plane x 0 mm: x y z                     or set NAME: x y z
//! load = plane x 100 mm: force 0 0 -100 N       the whole force, spread evenly over the faces there
//! load = cylinder z 20 20 0 radius 3 mm: pressure 2 MPa
//! gravity = 0 0 -9.81 m/s2                      needs density
//! stress away from = plane x 0 mm, 10 mm        a held edge has no end of stress
//! allowable stress = 150 MPa
//! safety factor = 1.5
//! most deflection = 0.5 mm
//! end of the model
//! ```
//! Heat: `conductivity`, `temperature = PLACE: 100 C`, `flow = PLACE: 10 W` (all of it, into the part), `convection = PLACE: 25 W/m2/K, 20 C`, `radiation = PLACE: emissivity 0.8, 20 C` (to large
//! surroundings of that temperature), `most temperature`. With `time = 600 s`, `start = 20 C`, `density`, `heat capacity = 500 J/kg/K` and `steps = 100` the part warms or cools from an even temperature: each step is worked
//! whole and in two halves, and what the halves change is taken off and told.
//! Modes: `density`, `modes = 3`, `least frequency`.
//! Response: the places of `fix` shake together. `shake = z 1 G from 20 Hz to 2000 Hz` is a slow sine sweep and its largest values; `random = z: 20 0.01, 80 0.04, 2000 0.01` is Hz and G2/Hz, straight in log-log, and three
//! times the root mean square is told, for the stress that of von Mises. `damping = 2 percent` of critical in each mode, `modes = 10`, and limits `allowable stress`, `most deflection` (against the support), `most acceleration`.
//! What the higher modes add is taken as if they stood still, so the highest mode has to lie at 1.5 times the highest frequency or over it.
//!
//! Small moves, one even material that springs back, no contact. With a finer mesh each number is worked twice, and when the two differ by more than `change allowed` (5 percent) nothing passes.

use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::hold::ratio_in;
use crate::job::{need_pos, opt_pos, q, Job};
use crate::margins::Say;
use crate::solidmesh::{cells, conduct, cross, dot, doubled, face, mass, read, shape_near, size_near, skin, stiffness, stresses, sub, Mesh, Sparse, V};
use crate::verdict::{self, bad, parse_args, Check};

pub const HEADER: &str = "statics fe 1";
pub const END: &str = "end of the model";
const USAGE: &str = "usage: statics fe FILE.fe [--json]";
const KNOWN: &str = "title, job, mesh, mesh unit, finer mesh, E, nu, density, conductivity, fix, load, gravity, temperature, flow, convection, radiation, time, start, heat capacity, steps, shake, random, damping, most acceleration, stress away from, allowable stress, safety factor, most deflection, most temperature, least frequency, modes, change allowed";

#[derive(Clone)]
enum Place {
    /// Axis and place along it, in mm.
    Plane(usize, f64),
    /// Axis, a point of it, radius.
    Cylinder(usize, V, f64),
    Set(String),
}

fn axis(line: usize, s: &str) -> Result<usize, String> {
    ["x", "y", "z"].iter().position(|a| *a == s).ok_or_else(|| format!("line {line}: the axis is x, y or z, not \"{s}\"."))
}

/// "plane x 0 mm", "cylinder z 20 20 0 radius 3 mm" (the point in mm), "set NAME".
fn place(line: usize, s: &str) -> Result<Place, String> {
    let s = s.trim();
    if let Some(n) = s.strip_prefix("set ") {
        return Ok(Place::Set(n.trim().to_uppercase()));
    }
    if let Some(r) = s.strip_prefix("plane ") {
        let (a, at) = r.trim().split_once(' ').ok_or_else(|| format!("line {line}: a plane is its axis and its place, as in plane x 0 mm."))?;
        return Ok(Place::Plane(axis(line, a)?, q("place of the plane", line, at, Kind::LENGTH)? * 1e3));
    }
    if let Some((p, r)) = s.strip_prefix("cylinder ").and_then(|r| r.split_once("radius")) {
        let (a, p) = p.trim().split_once(' ').ok_or_else(|| format!("line {line}: a cylinder is its axis, a point of it in mm, and its radius."))?;
        let r = q("radius", line, r, Kind::LENGTH)? * 1e3;
        if r <= 0. {
            return Err(format!("line {line}: the radius has to be more than 0."));
        }
        return Ok(Place::Cylinder(axis(line, a)?, crate::job::three("point of the axis", line, p)?, r));
    }
    Err(format!("line {line}: \"{s}\" is no place. Write plane x 0 mm, cylinder z 20 20 0 radius 3 mm, or set NAME."))
}

/// "PLACE: what".
fn split(g: &Got) -> Result<(Place, String), String> {
    let (p, w) = g.1.split_once(':').ok_or_else(|| format!("line {}: write a place, a colon, and what is there.", g.0))?;
    Ok((place(g.0, p)?, w.trim().to_string()))
}

fn on(p: &Place, at: V, size: f64) -> bool {
    match p {
        Place::Plane(a, d) => (at[*a] - d).abs() <= 1e-5 * size,
        Place::Cylinder(a, c, r) => {
            let mut v = sub(at, *c);
            v[*a] = 0.;
            // The middle of a straight edge of the mesh stands a little inside of the round.
            (dot(v, v).sqrt() - r).abs() <= 0.02 * r
        }
        Place::Set(_) => false,
    }
}

struct Model {
    m: Mesh,
    skin: Vec<Vec<usize>>,
    size: f64,
}

impl Model {
    fn new(m: Mesh) -> Model {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for e in m.elements.iter().flatten() {
            for k in 0..3 {
                lo[k] = lo[k].min(m.at[*e][k]);
                hi[k] = hi[k].max(m.at[*e][k]);
            }
        }
        let d = sub(hi, lo);
        Model { skin: skin(&m), size: dot(d, d).sqrt(), m }
    }
    fn nodes(&self, p: &Place, line: usize) -> Result<Vec<usize>, String> {
        let mut out: Vec<usize> = match p {
            Place::Set(n) => self.m.sets.get(n).cloned().ok_or_else(|| format!("line {line}: the mesh has no node set {n}."))?,
            Place::Cylinder(..) => self.faces(p, line)?.into_iter().flatten().copied().collect(),
            Place::Plane(..) => self.skin.iter().flatten().copied().filter(|n| on(p, self.m.at[*n], self.size)).collect(),
        };
        out.sort_unstable();
        out.dedup();
        if out.is_empty() { Err(format!("line {line}: the mesh has no node there.")) } else { Ok(out) }
    }
    fn faces(&self, p: &Place, line: usize) -> Result<Vec<&Vec<usize>>, String> {
        let set = match p { Place::Set(_) => self.nodes(p, line)?, _ => vec![] };
        let mut out: Vec<&Vec<usize>> = self.skin.iter().filter(|f| f.iter().all(|n| if set.is_empty() { on(p, self.m.at[*n], self.size) } else { set.binary_search(n).is_ok() })).collect();
        if let Place::Cylinder(a, c, r) = p {
            // The corners of the elements stand on the round itself, and its faces look to the axis or away from it: the ring at the end of a thin tube does neither.
            let from = |q: V| { let mut v = sub(q, *c); v[*a] = 0.; v };
            let mut looks = vec![];
            out.retain(|f| {
                let at = self.corners(f);
                let corners = if at.len() == 6 { 3 } else { at.len() };
                if at[..corners].iter().any(|q| { let v = from(*q); (dot(v, v).sqrt() - r).abs() > 5e-3 * r }) {
                    return false;
                }
                let n = cross(sub(at[1], at[0]), sub(at[2], at[0]));
                let v = from([0, 1, 2].map(|k| at[..corners].iter().map(|q| q[k]).sum::<f64>() / corners as f64));
                let cos = dot(n, v) / (dot(n, n) * dot(v, v)).sqrt();
                let keep = cos.abs() > 0.5;
                if keep {
                    looks.push(cos > 0.);
                }
                keep
            });
            // Pressure on both walls would push against itself and leave no stress.
            if looks.contains(&true) && looks.contains(&false) {
                return Err(format!("line {line}: the inner and the outer wall of a thin tube both lie at this radius. Name the one that is meant as a set of nodes."));
            }
        }
        if out.is_empty() { Err(format!("line {line}: the mesh has no face there.")) } else { Ok(out) }
    }
    fn corners(&self, e: &[usize]) -> Vec<V> {
        e.iter().map(|n| self.m.at[*n]).collect()
    }
    /// The nodes that an element uses.
    fn used(&self) -> Vec<bool> {
        let mut u = vec![false; self.m.at.len()];
        self.m.elements.iter().flatten().for_each(|n| u[*n] = true);
        u
    }
    /// Three unknowns for each node.
    fn stiff(&self, e: f64, nu: f64) -> Result<Sparse, String> {
        let parts = self.m.elements.iter().map(|n| Ok((three_each(n), stiffness(&self.corners(n), e, nu)?))).collect::<Result<Vec<_>, String>>()?;
        Ok(Sparse::of(self.m.at.len() * 3, &parts))
    }
}

fn three_each(n: &[usize]) -> Vec<usize> {
    n.iter().flat_map(|n| [3 * n, 3 * n + 1, 3 * n + 2]).collect()
}

struct Input {
    e: f64,
    nu: f64,
    density: f64,
    conductivity: f64,
    fix: Vec<(usize, Place, Vec<usize>)>,
    force: Vec<(usize, Place, Load)>,
    gravity: V,
    temperature: Vec<(usize, Place, f64)>,
    flow: Vec<(usize, Place, f64)>,
    convection: Vec<(usize, Place, f64, f64)>,
    away: Vec<(Place, f64)>,
    modes: usize,
    radiation: Vec<(usize, Place, f64, f64)>,
    timed: Option<Timed>,
    shake: Option<Shake>,
}

struct Timed {
    end: f64,
    start: f64,
    steps: usize,
    /// Density times heat capacity.
    holds: f64,
}

struct Shake {
    axis: usize,
    damping: f64,
    how: How,
}

enum How {
    /// Acceleration in mm/s2, from and to in Hz.
    Sine(f64, f64, f64),
    /// Hz and G2/Hz.
    Random(Vec<(f64, f64)>),
}

const STRESS: &str = "largest von Mises stress";

/// mm/s2.
const G: f64 = 9806.65;

enum Load {
    Force(V),
    Pressure(f64),
}

/// The numbers of one mesh, by name with their unit, and lines that say more.
/// The last is the place of the largest stress.
type Found = (Vec<(&'static str, f64, &'static str)>, Vec<String>, Option<V>);

fn held(x: &Model, i: &Input) -> Result<Vec<bool>, String> {
    let used = x.used();
    let mut h: Vec<bool> = (0..x.m.at.len() * 3).map(|k| !used[k / 3]).collect();
    if i.fix.is_empty() {
        return Err("nothing holds the part. Enter fix = PLACE: x y z.".into());
    }
    for (line, p, ways) in &i.fix {
        for n in x.nodes(p, *line)? {
            ways.iter().for_each(|w| h[3 * n + w] = true);
        }
    }
    Ok(h)
}

fn mises(s: &[f64; 6]) -> f64 {
    (((s[0] - s[1]).powi(2) + (s[1] - s[2]).powi(2) + (s[2] - s[0]).powi(2)) / 2. + 3. * (s[3] * s[3] + s[4] * s[4] + s[5] * s[5])).sqrt()
}

fn place_of(p: V) -> String {
    p.map(|v| number((v * 1e3).round() / 1e3 + 0.)).join(" ")
}

/// The stress at each node, the mean of the elements that meet there, and how many those are.
fn averaged(x: &Model, i: &Input, u: &[f64]) -> Result<(Vec<[f64; 6]>, Vec<f64>), String> {
    let n = x.m.at.len();
    let mut total = vec![[0.0f64; 6]; n];
    let mut count = vec![0.0f64; n];
    for e in &x.m.elements {
        let own: Vec<f64> = three_each(e).iter().map(|d| u[*d]).collect();
        for (node, s) in e.iter().zip(stresses(&x.corners(e), &own, i.e, i.nu)?) {
            (0..6).for_each(|k| total[*node][k] += s[k]);
            count[*node] += 1.;
        }
    }
    for (t, c) in total.iter_mut().zip(&count).filter(|x| *x.1 > 0.) {
        t.iter_mut().for_each(|v| *v /= c);
    }
    Ok((total, count))
}

/// The nodes whose stress is looked at.
fn looked_at(x: &Model, i: &Input, count: &[f64]) -> Result<Vec<usize>, String> {
    let clear = |p: V| i.away.iter().all(|(a, d)| match a {
        Place::Plane(k, at) => (p[*k] - at).abs() >= *d * (1. - 1e-9),
        Place::Cylinder(k, c, r) => { let mut v = sub(p, *c); v[*k] = 0.; (dot(v, v).sqrt() - r).abs() >= *d * (1. - 1e-9) }
        Place::Set(_) => true,
    });
    let looked: Vec<usize> = (0..count.len()).filter(|m| count[*m] > 0. && clear(x.m.at[*m])).collect();
    if looked.is_empty() { Err("stress away from leaves nothing of the part to look at.".into()) } else { Ok(looked) }
}

fn statics(x: &Model, i: &Input) -> Result<Found, String> {
    let n = x.m.at.len();
    let hold = held(x, i)?;
    let mut b = vec![0.; 3 * n];
    for (line, p, l) in &i.force {
        let faces = x.faces(p, *line)?;
        let one: Vec<Vec<f64>> = faces.iter().map(|f| face(&x.corners(f), false).0).collect();
        let area: f64 = one.iter().flatten().sum();
        for (f, a) in faces.iter().zip(&one) {
            let c = x.corners(f);
            // The corners go round so that this looks out of the part.
            let out = cross(sub(c[1], c[0]), sub(c[2], c[0]));
            let l0 = dot(out, out).sqrt();
            for (node, a) in f.iter().zip(a) {
                for k in 0..3 {
                    b[3 * node + k] += match l { Load::Force(v) => v[k] * a / area, Load::Pressure(p) => -p * a * out[k] / l0 };
                }
            }
        }
    }
    if i.gravity != [0.; 3] {
        for e in &x.m.elements {
            let m = mass(&x.corners(e))?;
            for (a, node) in e.iter().enumerate() {
                let own: f64 = m[a * e.len()..(a + 1) * e.len()].iter().sum();
                (0..3).for_each(|k| b[3 * node + k] += own * i.density * i.gravity[k]);
            }
        }
    }
    if b.iter().all(|v| *v == 0.) {
        return Err("no load was entered.".into());
    }
    let k = x.stiff(i.e, i.nu)?;
    let u = k.solve(&b, &hold, None, 1e-9)?;
    // What the supports carry has to be what was put on.
    let back = k.times(&u);
    let sum = |f: &dyn Fn(usize) -> f64, w: usize| (0..n).map(|n| f(3 * n + w)).sum::<f64>();
    let (on_it, held_by): (Vec<f64>, Vec<f64>) = (0..3).map(|w| (sum(&|d| b[d], w), sum(&|d| if hold[d] { back[d] - b[d] } else { 0. }, w))).unzip();
    // A load that balances itself still has a size to measure the rest against.
    let most = b.iter().map(|v| v.abs()).sum::<f64>();
    if (0..3).any(|w| (on_it[w] + held_by[w]).abs() > 1e-5 * most) {
        return Err("the supports do not carry the load: the sums are not sound.".into());
    }
    let (total, count) = averaged(x, i, &u)?;
    let looked = looked_at(x, i, &count)?;
    let left = count.iter().filter(|c| **c > 0.).count() - looked.len();
    let mut worst = (0., [0.; 3]);
    for m in looked {
        let s = mises(&total[m]);
        if s > worst.0 {
            worst = (s, x.m.at[m]);
        }
    }
    let far = (0..n).map(|m| ((u[3 * m].powi(2) + u[3 * m + 1].powi(2) + u[3 * m + 2].powi(2)).sqrt(), x.m.at[m])).fold((0., [0.; 3]), |a, b| if b.0 > a.0 { b } else { a });
    let mut lines = vec![format!("largest stress at {}, largest deflection at {}", place_of(worst.1), place_of(far.1)), format!("the supports push with {} {} {} N", number(held_by[0]), number(held_by[1]), number(held_by[2]))];
    if left > 0 {
        lines.push(format!("the stress at {left} nodes near the places of stress away from is not looked at"));
    }
    Ok((vec![("largest von Mises stress", worst.0, "MPa"), ("largest deflection", far.0, "mm")], lines, Some(worst.1)))
}

fn heat(x: &Model, i: &Input) -> Result<Found, String> {
    let n = x.m.at.len();
    let used = x.used();
    let (mut hold, mut start) = (used.iter().map(|u| !u).collect::<Vec<bool>>(), vec![0.; n]);
    let mut parts = x.m.elements.iter().map(|e| Ok((e.clone(), conduct(&x.corners(e))?.into_iter().map(|v| v * i.conductivity).collect()))).collect::<Result<Vec<(Vec<usize>, Vec<f64>)>, String>>()?;
    let mut b = vec![0.; n];
    for (line, p, w) in &i.flow {
        let faces = x.faces(p, *line)?;
        let one: Vec<Vec<f64>> = faces.iter().map(|f| face(&x.corners(f), false).0).collect();
        let area: f64 = one.iter().flatten().sum();
        faces.iter().zip(&one).for_each(|(f, a)| f.iter().zip(a).for_each(|(n, a)| b[*n] += w * a / area));
    }
    for (line, p, h, air) in &i.convection {
        for f in x.faces(p, *line)? {
            let (one, two) = face(&x.corners(f), true);
            f.iter().zip(&one).for_each(|(n, a)| b[*n] += h * air * a);
            parts.push((f.clone(), two.into_iter().map(|v| v * h).collect()));
        }
    }
    for (line, p, t) in &i.temperature {
        for m in x.nodes(p, *line)? {
            if hold[m] && start[m] != *t {
                return Err(format!("line {line}: a node there has two temperatures."));
            }
            (hold[m], start[m]) = (true, *t);
        }
    }
    if i.temperature.is_empty() && i.convection.is_empty() && i.radiation.is_empty() && i.timed.is_none() {
        return Err("nothing says how warm the part is anywhere. Enter a temperature, a convection or a radiation.".into());
    }
    let mut glow: Vec<(Vec<usize>, f64, f64)> = vec![];
    for (line, p, e, around) in &i.radiation {
        glow.extend(x.faces(p, *line)?.into_iter().map(|f| (f.clone(), *e, *around)));
    }
    let k = Sparse::of(n, &parts);
    if let Some(t) = &i.timed {
        return warming(x, t, &k, &b, &glow, &hold, &start);
    }
    // A first guess among the temperatures that were typed.
    let typed: Vec<f64> = i.temperature.iter().map(|t| t.2).chain(i.convection.iter().map(|t| t.3)).chain(i.radiation.iter().map(|t| t.3)).collect();
    let guess = vec![typed.iter().sum::<f64>() / typed.len().max(1) as f64; n];
    let (t, a, c) = settle(x, &k, &b, &glow, &hold, &start, &guess)?;
    let (hot, cold) = ends(x, &used, &t);
    // What comes in at the places of a set temperature.
    let back = a.times(&t);
    let through: f64 = (0..n).filter(|m| used[*m] && hold[*m]).map(|m| back[m] - c[m]).sum();
    Ok((vec![("highest temperature", hot.0, "C"), ("lowest temperature", cold.0, "C"), ("heat that comes in at set temperatures", through / 1e3, "W")], vec![format!("warmest at {}, coldest at {}", place_of(hot.1), place_of(cold.1))], None))
}

/// The hottest and the coldest node, with their places.
fn ends(x: &Model, used: &[bool], t: &[f64]) -> ((f64, V), (f64, V)) {
    let (mut hot, mut cold) = ((f64::MIN, [0.; 3]), (f64::MAX, [0.; 3]));
    for m in (0..t.len()).filter(|m| used[*m]) {
        if t[m] > hot.0 {
            hot = (t[m], x.m.at[m]);
        }
        if t[m] < cold.0 {
            cold = (t[m], x.m.at[m]);
        }
    }
    (hot, cold)
}

/// 0 C in K, and the constant of Stefan and Boltzmann in mW/mm2/K4.
const ZERO: f64 = 273.15;
const SIGMA: f64 = 5.670_374_419e-11;

/// The temperatures at which heat balances. `glow`: faces that radiate, each with its emissivity and the temperature around it; their flow goes with the fourth power, so it is laid straight at the
/// mean temperature of the face, again until nothing moves. Also the last matrix and the last right side.
fn settle(x: &Model, k: &Sparse, b: &[f64], glow: &[(Vec<usize>, f64, f64)], hold: &[bool], set: &[f64], guess: &[f64]) -> Result<(Vec<f64>, Sparse, Vec<f64>), String> {
    let n = b.len();
    let fixed: Vec<f64> = (0..n).map(|m| if hold[m] { set[m] } else { 0. }).collect();
    let mut t: Vec<f64> = (0..n).map(|m| if hold[m] { set[m] } else { guess[m] }).collect();
    for _ in 0..100 {
        let (mut a, mut c) = (k.clone(), b.to_vec());
        for (f, e, around) in glow {
            let (one, two) = face(&x.corners(f), true);
            let area: f64 = one.iter().sum();
            let mean = (f.iter().zip(&one).map(|(m, w)| t[*m] * w).sum::<f64>() / area + ZERO).max(1.);
            let slope = 4. * e * SIGMA * mean.powi(3);
            let flux = e * SIGMA * (mean.powi(4) - (around + ZERO).powi(4));
            f.iter().zip(&one).for_each(|(m, w)| c[*m] -= (flux - slope * (mean - ZERO)) * w);
            a.add(f, &two.into_iter().map(|v| v * slope).collect::<Vec<f64>>());
        }
        let from = a.times(&fixed);
        let rest: Vec<f64> = (0..n).map(|m| c[m] - from[m]).collect();
        let more = a.solve(&rest, hold, Some(&t), 1e-11)?;
        let now: Vec<f64> = (0..n).map(|m| fixed[m] + more[m]).collect();
        let step = now.iter().zip(&t).map(|(p, q)| (p - q).abs()).fold(0.0f64, f64::max);
        t = now;
        if glow.is_empty() || step < 1e-7 {
            return Ok((t, a, c));
        }
    }
    Err("the radiation does not come to rest.".into())
}

/// From an even temperature through time. Backward steps, whole and in halves side by side; twice the halves less the whole takes the first error off.
fn warming(x: &Model, w: &Timed, k: &Sparse, b: &[f64], glow: &[(Vec<usize>, f64, f64)], hold: &[bool], set: &[f64]) -> Result<Found, String> {
    let n = b.len();
    let used = x.used();
    let parts = x.m.elements.iter().map(|e| Ok((e.clone(), mass(&x.corners(e))?.into_iter().map(|v| v * w.holds).collect()))).collect::<Result<Vec<(Vec<usize>, Vec<f64>)>, String>>()?;
    let store = Sparse::of(n, &parts);
    let dt = w.end / w.steps as f64;
    let no = || "the sums for the time do not fit together.".to_string();
    let (whole, half) = (k.plus(&store, 1. / dt).ok_or_else(no)?, k.plus(&store, 2. / dt).ok_or_else(no)?);
    let go = |a: &Sparse, t: &[f64], dt: f64| -> Result<Vec<f64>, String> {
        let had = store.times(t);
        let c: Vec<f64> = (0..n).map(|m| b[m] + had[m] / dt).collect();
        Ok(settle(x, a, &c, glow, hold, set, t)?.0)
    };
    let mut one: Vec<f64> = (0..n).map(|m| if hold[m] { set[m] } else { w.start }).collect();
    let mut two = one.clone();
    let (hot, cold) = ends(x, &used, &one);
    let (mut hottest, mut coldest, mut when) = (hot, cold, 0.0f64);
    let mut off = 0.0f64;
    let mut lines = vec![];
    let mut last = (hot, cold);
    for s in 1..=w.steps {
        one = go(&whole, &one, dt)?;
        two = go(&half, &two, dt / 2.)?;
        two = go(&half, &two, dt / 2.)?;
        let best: Vec<f64> = two.iter().zip(&one).map(|(p, q)| 2. * p - q).collect();
        let (hot, cold) = ends(x, &used, &best);
        if hot.0 > hottest.0 {
            (hottest, when) = (hot, s as f64 * dt);
        }
        if cold.0 < coldest.0 {
            coldest = cold;
        }
        let rough = ends(x, &used, &two);
        off = (rough.0 .0 - hot.0).abs().max((rough.1 .0 - cold.0).abs());
        // Ten lines, the last one at the end.
        if (s * 10) / w.steps > ((s - 1) * 10) / w.steps {
            lines.push(format!("[after {} s] {} C to {} C", number(s as f64 * dt), number(cold.0), number(hot.0)));
        }
        last = (hot, cold);
    }
    lines.push(format!("warmest at {} after {} s", place_of(hottest.1), number(when)));
    let span = (hottest.0 - coldest.0).max(1e-9);
    Ok((vec![("highest temperature", hottest.0, "C"), ("lowest temperature", coldest.0, "C"), ("highest temperature at the end", last.0 .0, "C"), ("lowest temperature at the end", last.1 .0, "C"), (STEPS, off / span * 100., "percent")], lines, None))
}

const STEPS: &str = "change with half of the time step, at the end";

const NAMES: [&str; 10] = ["frequency 1", "frequency 2", "frequency 3", "frequency 4", "frequency 5", "frequency 6", "frequency 7", "frequency 8", "frequency 9", "frequency 10"];

/// The squares of the circular frequencies, the shapes (each with a mass of 1), and the matrices of the mass and the stiffness.
struct Shapes {
    square: Vec<f64>,
    v: Vec<Vec<f64>>,
    m: Sparse,
    k: Sparse,
    hold: Vec<bool>,
}

fn modes(x: &Model, i: &Input) -> Result<Found, String> {
    let s = shapes(x, i)?;
    let values = (0..i.modes).map(|a| (NAMES[a], s.square[a].sqrt() / (2. * std::f64::consts::PI), "Hz")).collect();
    let lines = (0..i.modes).map(|a| {
        let most = (0..s.hold.len()).max_by(|p, q| s.v[a][*p].abs().total_cmp(&s.v[a][*q].abs())).unwrap_or(0);
        format!("{}: moves most along {} at {}", NAMES[a], ["x", "y", "z"][most % 3], place_of(x.m.at[most / 3]))
    }).collect();
    Ok((values, lines, None))
}

fn shapes(x: &Model, i: &Input) -> Result<Shapes, String> {
    let n = x.m.at.len() * 3;
    let hold = held(x, i)?;
    let k = x.stiff(i.e, i.nu)?;
    let parts = x.m.elements.iter().map(|e| {
        let m = mass(&x.corners(e))?;
        let c = e.len();
        let mut full = vec![0.; 9 * c * c];
        for a in 0..c {
            for b in 0..c {
                for w in 0..3 {
                    full[(3 * a + w) * 3 * c + 3 * b + w] = m[a * c + b] * i.density;
                }
            }
        }
        Ok((three_each(e), full))
    }).collect::<Result<Vec<_>, String>>()?;
    let m = Sparse::of(n, &parts);
    let free = hold.iter().filter(|h| !**h).count();
    // A few more than are asked for, so that the ones asked for come to rest soon.
    let many = (2 * i.modes).min(i.modes + 6).min(free);
    if many < i.modes {
        return Err("the mesh has fewer free places than modes were asked for.".into());
    }
    let inner = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    // A start that favours no shape: numbers from a simple rule.
    let mut seed = 1u64;
    let mut v: Vec<Vec<f64>> = (0..many).map(|_| (0..n).map(|d| { seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); if hold[d] { 0. } else { (seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5 } }).collect()).collect();
    let mut last = vec![0.; many];
    for round in 0..200 {
        let mut y: Vec<Vec<f64>> = vec![];
        for (a, w) in v.iter().enumerate() {
            let mut b = m.times(w);
            (0..n).for_each(|d| if hold[d] { b[d] = 0. });
            let guess: Option<Vec<f64>> = (round > 0).then(|| w.iter().map(|z| z / last[a]).collect());
            let mut z = k.solve(&b, &hold, guess.as_deref(), 1e-9)?;
            // Square to the ones before, in the measure of the mass.
            for _ in 0..2 {
                for o in &y {
                    let c = inner(&m.times(o), &z);
                    (0..n).for_each(|d| z[d] -= c * o[d]);
                }
            }
            let l = inner(&m.times(&z), &z).sqrt();
            if !(l > 0.) {
                return Err("the modes could not be told apart.".into());
            }
            z.iter_mut().for_each(|x| *x /= l);
            y.push(z);
        }
        // The best mix of them: the small problem of K among these shapes.
        let ky: Vec<Vec<f64>> = y.iter().map(|y| k.times(y)).collect();
        let mut s: Vec<Vec<f64>> = (0..many).map(|a| (0..many).map(|b| inner(&ky[a], &y[b])).collect()).collect();
        let turn = own(&mut s);
        let mut order: Vec<usize> = (0..many).collect();
        order.sort_by(|a, b| s[*a][*a].total_cmp(&s[*b][*b]));
        v = order.iter().map(|o| (0..n).map(|d| (0..many).map(|a| turn[a][*o] * y[a][d]).sum()).collect()).collect();
        let now: Vec<f64> = order.iter().map(|o| s[*o][*o]).collect();
        let done = (0..i.modes).all(|a| (now[a] - last[a]).abs() <= 1e-8 * now[a]);
        last = now;
        if done {
            last.truncate(i.modes);
            v.truncate(i.modes);
            return Ok(Shapes { square: last, v, m, k, hold });
        }
    }
    Err("the modes did not come to rest.".into())
}

/// The largest size that a swinging quantity takes in a turn, from the squares of its two halves (in step and a quarter turn off) and their product.
fn swing(a: f64, b: f64, ab: f64) -> f64 {
    ((a + b + (a - b).hypot(2. * ab)) / 2.).max(0.).sqrt()
}

/// The product that gives the square of the von Mises stress for two equal stresses.
fn mises_of(s: &[f64; 6], t: &[f64; 6]) -> f64 {
    ((s[0] - s[1]) * (t[0] - t[1]) + (s[1] - s[2]) * (t[1] - t[2]) + (s[2] - s[0]) * (t[2] - t[0])) / 2. + 3. * (s[3] * t[3] + s[4] * t[4] + s[5] * t[5])
}

/// The part on supports that shake together along one axis: the sum of its modes, and of what the higher ones add standing still.
fn response(x: &Model, i: &Input, w: &Shake) -> Result<Found, String> {
    use std::f64::consts::TAU;
    let s = shapes(x, i)?;
    let n = s.hold.len();
    let used = x.used();
    let highest = s.square[i.modes - 1].sqrt() / TAU;
    let (from, to) = match &w.how { How::Sine(_, a, b) => (*a, *b), How::Random(p) => (p[0].0, p[p.len() - 1].0) };
    if highest < 1.5 * to {
        return Err(format!("the highest of the {} modes lies at {} Hz, and it has to be 1.5 times {} Hz or more. Ask for more modes, up to 10, or end the shaking lower.", i.modes, number(highest), number(to)));
    }
    let inner = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let along: Vec<f64> = (0..n).map(|d| if d % 3 == w.axis && used[d / 3] { 1. } else { 0. }).collect();
    let push = s.m.times(&along);
    let part: Vec<f64> = s.v.iter().map(|v| inner(v, &push)).collect();
    // All of the part standing still under the push, less what the modes have of it.
    let mut rest = s.k.solve(&push, &s.hold, None, 1e-10)?;
    for a in 0..i.modes {
        (0..n).for_each(|d| rest[d] -= s.v[a][d] * part[a] / s.square[a]);
    }
    let mut shapes: Vec<&Vec<f64>> = s.v.iter().collect();
    shapes.push(&rest);
    let many = shapes.len();
    let mut stress: Vec<Vec<[f64; 6]>> = vec![];
    let mut count = vec![];
    for v in &shapes {
        let (t, c) = averaged(x, i, v)?;
        stress.push(t);
        count = c;
    }
    let looked = looked_at(x, i, &count)?;
    // How much of each shape there is for a shaking of 1 at this frequency: in step, and a quarter turn off.
    let much = |f: f64| -> Vec<(f64, f64)> {
        let o = f * TAU;
        let mut c: Vec<(f64, f64)> = (0..i.modes).map(|a| {
            let (p, q) = (s.square[a] - o * o, 2. * w.damping * s.square[a].sqrt() * o);
            let d = p * p + q * q;
            (-part[a] * p / d, part[a] * q / d)
        }).collect();
        c.push((-1., 0.));
        c
    };
    let nodes: Vec<usize> = (0..n / 3).filter(|m| used[*m]).collect();
    let (mut far, mut fast, mut worst): ((f64, V, f64), (f64, V, f64), (f64, V, f64)) = ((0., [0.; 3], 0.), (0., [0.; 3], 0.), (0., [0.; 3], 0.));
    let mut lines = vec![format!("modes from {} to {} Hz", number(s.square[0].sqrt() / TAU), number(highest))];
    match &w.how {
        How::Sine(size, _, _) => {
            // The ends, an even spread, and close about each mode, where the peaks are.
            let mut list: Vec<f64> = (0..=60).map(|k| from * (to / from).powf(f64::from(k) / 60.)).collect();
            for q in &s.square {
                list.extend((-8..=8).map(|k| q.sqrt() / TAU * (1. + f64::from(k) * w.damping / 4.)));
            }
            list.retain(|f| *f >= from * (1. - 1e-12) && *f <= to * (1. + 1e-12));
            for f in list {
                let c = much(f);
                let o = (f * TAU).powi(2);
                for m in &nodes {
                    // Two halves of three ways: against the support, and in space.
                    let (mut u, mut a) = ([[0.0f64; 3]; 2], [[0.0f64; 3]; 2]);
                    for k in 0..3 {
                        for (v, c) in shapes.iter().zip(&c) {
                            u[0][k] += v[3 * m + k] * c.0 * size;
                            u[1][k] += v[3 * m + k] * c.1 * size;
                        }
                        a[0][k] = along[3 * m + k] * size - o * u[0][k];
                        a[1][k] = -o * u[1][k];
                    }
                    let big = |q: &[V; 2]| swing(dot(q[0], q[0]), dot(q[1], q[1]), dot(q[0], q[1]));
                    let (d, g) = (big(&u), big(&a) / G);
                    if d > far.0 { far = (d, x.m.at[*m], f) }
                    if g > fast.0 { fast = (g, x.m.at[*m], f) }
                }
                for m in &looked {
                    let mut t = [[0.0f64; 6]; 2];
                    for (s, c) in stress.iter().zip(&c) {
                        for k in 0..6 {
                            t[0][k] += s[*m][k] * c.0 * size;
                            t[1][k] += s[*m][k] * c.1 * size;
                        }
                    }
                    let v = swing(mises_of(&t[0], &t[0]), mises_of(&t[1], &t[1]), mises_of(&t[0], &t[1]));
                    if v > worst.0 { worst = (v, x.m.at[*m], f) }
                }
            }
            lines.push(format!("largest stress at {} and {} Hz, largest deflection at {} and {} Hz, largest acceleration at {} and {} Hz", place_of(worst.1), number(worst.2), place_of(far.1), number(far.2), place_of(fast.1), number(fast.2)));
        }
        How::Random(points) => {
            // The mean products of the shapes over all frequencies, for the deflection and, with the support as one shape more, for the acceleration in G.
            let steps = (((to / from).ln() / (w.damping / 20.)).ceil() as usize).clamp(2000, 400_000);
            let mut still = vec![vec![0.0f64; many]; many];
            let mut fast_of = vec![vec![0.0f64; many + 1]; many + 1];
            for k in 0..=steps {
                let f = if k == steps { to } else { from * (to / from).powf(k as f64 / steps as f64) };
                let level = crate::hold::between_log(points, f).ok_or("a frequency lies outside of the spectrum.")?;
                let share = level * f * (to / from).ln() / steps as f64 * if k == 0 || k == steps { 0.5 } else { 1. };
                let c = much(f);
                let o = (f * TAU).powi(2);
                let mut g: Vec<(f64, f64)> = c.iter().map(|c| (-o * c.0, -o * c.1)).collect();
                g.push((1., 0.));
                for a in 0..=many {
                    for b in 0..=many {
                        fast_of[a][b] += share * (g[a].0 * g[b].0 + g[a].1 * g[b].1);
                        if a < many && b < many {
                            still[a][b] += share * G * G * (c[a].0 * c[b].0 + c[a].1 * c[b].1);
                        }
                    }
                }
            }
            for m in &nodes {
                let (mut d, mut g) = (0.0f64, 0.0f64);
                for k in 0..3 {
                    let mut v: Vec<f64> = shapes.iter().map(|v| v[3 * m + k]).collect();
                    v.push(along[3 * m + k]);
                    for a in 0..=many {
                        for b in 0..=many {
                            g += v[a] * v[b] * fast_of[a][b];
                            if a < many && b < many {
                                d += v[a] * v[b] * still[a][b];
                            }
                        }
                    }
                }
                let (d, g) = (3. * d.max(0.).sqrt(), 3. * g.max(0.).sqrt());
                if d > far.0 { far = (d, x.m.at[*m], 0.) }
                if g > fast.0 { fast = (g, x.m.at[*m], 0.) }
            }
            for m in &looked {
                let mut q = 0.0f64;
                for a in 0..many {
                    for b in 0..many {
                        q += still[a][b] * mises_of(&stress[a][*m], &stress[b][*m]);
                    }
                }
                let v = 3. * q.max(0.).sqrt();
                if v > worst.0 { worst = (v, x.m.at[*m], 0.) }
            }
            lines.push(format!("three times the root mean square: largest stress at {}, largest deflection at {}, largest acceleration at {}", place_of(worst.1), place_of(far.1), place_of(fast.1)));
        }
    }
    Ok((vec![("largest von Mises stress", worst.0, "MPa"), ("largest deflection", far.0, "mm"), ("largest acceleration", fast.0, "G"), ("frequency 1", s.square[0].sqrt() / TAU, "Hz")], lines, Some(worst.1)))
}

/// The turns that make a small symmetric matrix straight (Jacobi). It is left with its own values on the diagonal.
fn own(s: &mut [Vec<f64>]) -> Vec<Vec<f64>> {
    let n = s.len();
    let mut v: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (i == j) as u8 as f64).collect()).collect();
    for _ in 0..60 {
        for p in 0..n {
            for q in p + 1..n {
                if s[p][q] == 0. {
                    continue;
                }
                let t = 0.5 * (2. * s[p][q]).atan2(s[q][q] - s[p][p]);
                let (si, c) = t.sin_cos();
                for k in 0..n {
                    let (a, b) = (s[k][p], s[k][q]);
                    (s[k][p], s[k][q]) = (c * a - si * b, si * a + c * b);
                }
                for k in 0..n {
                    let (a, b) = (s[p][k], s[q][k]);
                    (s[p][k], s[q][k]) = (c * a - si * b, si * a + c * b);
                    let (a, b) = (v[k][p], v[k][q]);
                    (v[k][p], v[k][q]) = (c * a - si * b, si * a + c * b);
                }
            }
        }
    }
    v
}

fn celsius(line: usize, s: &str) -> Result<f64, String> {
    let n = s.trim().strip_suffix('C').ok_or_else(|| format!("line {line}: a temperature is in degrees C, as in 20 C."))?;
    bare("temperature", line, n)
}

pub fn run(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "finite element")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let what = b.need("job", "static, heat, modes or response.")?;
    let scale = match b.need("mesh unit", "An .inp file does not say its unit: mm, m or in.")?.1.as_str() { "mm" => 1., "m" => 1e3, "in" => 25.4, o => return Err(format!("the mesh unit is mm, m or in, not \"{o}\".")) };
    let load = |g: &Got| -> Result<Model, String> {
        let p = crate::release::file_under(dir, &g.1)?;
        let t = quarter_report::read_file(&p, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", g.1))?;
        Ok(Model::new(read(&String::from_utf8_lossy(&t), scale).map_err(|e| format!("{}: {e}", g.1))?))
    };
    let mesh = b.need("mesh", "Name the .inp file.")?;
    let finer = b.once("finer mesh")?;
    let kind = what.1.to_lowercase();
    let (moves, warm) = (kind != "heat", kind == "heat");
    if !["static", "heat", "modes", "response"].contains(&kind.as_str()) {
        return Err(format!("line {}: the job is static, heat, modes or response, not \"{}\".", what.0, what.1));
    }
    let mut i = Input { e: 0., nu: 0., density: 0., conductivity: 0., fix: vec![], force: vec![], gravity: [0.; 3], temperature: vec![], flow: vec![], convection: vec![], away: vec![], modes: 1, radiation: vec![], timed: None, shake: None };
    if moves {
        i.e = need_pos(&mut b, "e", Kind::PRESSURE)? / 1e6;
        i.nu = ratio_in("nu", &b.need("nu", "Poisson's ratio, as in 0.3.")?, 0., 0.49)?;
        for g in b.many("fix") {
            let (p, w) = split(&g)?;
            let ways = w.split_whitespace().map(|a| axis(g.0, a)).collect::<Result<Vec<_>, _>>()?;
            if ways.is_empty() {
                return Err(format!("line {}: say which of x y z are held.", g.0));
            }
            i.fix.push((g.0, p, ways));
        }
    }
    if warm {
        i.conductivity = need_pos(&mut b, "conductivity", Kind::CONDUCTIVITY)?;
        for g in b.many("temperature") {
            let (p, w) = split(&g)?;
            i.temperature.push((g.0, p, celsius(g.0, &w)?));
        }
        for g in b.many("flow") {
            let (p, w) = split(&g)?;
            i.flow.push((g.0, p, q("flow", g.0, &w, Kind::POWER)? * 1e3));
        }
        for g in b.many("convection") {
            let (p, w) = split(&g)?;
            let (h, t) = w.split_once(',').ok_or_else(|| format!("line {}: a convection is its coefficient, a comma, and the temperature of the air.", g.0))?;
            let h = q("coefficient", g.0, h, Kind::TRANSFER)? / 1e3;
            if h <= 0. {
                return Err(format!("line {}: the coefficient has to be more than 0.", g.0));
            }
            i.convection.push((g.0, p, h, celsius(g.0, t)?));
        }
        for g in b.many("radiation") {
            let (p, w) = split(&g)?;
            let (e, t) = w.strip_prefix("emissivity ").and_then(|w| w.split_once(',')).ok_or_else(|| format!("line {}: a radiation is emissivity 0.8, a comma, and the temperature around.", g.0))?;
            let e = bare("emissivity", g.0, e)?;
            let around = celsius(g.0, t)?;
            if !(e > 0. && e <= 1.) || around < -ZERO {
                return Err(format!("line {}: an emissivity is over 0 and at most 1, and nothing is colder than -273.15 C.", g.0));
            }
            i.radiation.push((g.0, p, e, around));
        }
        if let Some(end) = opt_pos(&mut b, "time", Kind::TIME)? {
            let g = b.need("start", "The temperature of the whole part at the start, as in 20 C.")?;
            let start = celsius(g.0, &g.1)?;
            // J/kg/K is mJ/tonne/K times a million.
            let holds = need_pos(&mut b, "density", Kind::DENSITY)? * 1e-12 * need_pos(&mut b, "heat capacity", Kind([0, 2, -2, -1, 0]))? * 1e6;
            let steps = b.once("steps")?.map_or(Ok(100), |g| crate::hold::whole("steps", &g, 5, 10_000))?;
            i.timed = Some(Timed { end, start, steps, holds });
        }
    }
    if kind == "static" {
        for g in b.many("load") {
            let (p, w) = split(&g)?;
            let l = if let Some(f) = w.strip_prefix("force ") {
                // Three numbers and one unit.
                let (v, unit) = f.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: a force is three numbers and a unit.", g.0))?;
                let one = q("force", g.0, &format!("1 {unit}"), Kind::FORCE)?;
                Load::Force(crate::job::three("force", g.0, v)?.map(|v| v * one))
            } else if let Some(p) = w.strip_prefix("pressure ") {
                Load::Pressure(q("pressure", g.0, p, Kind::PRESSURE)? / 1e6)
            } else {
                return Err(format!("line {}: a load is force X Y Z N, or pressure P.", g.0));
            };
            i.force.push((g.0, p, l));
        }
        if let Some(g) = b.once("gravity")? {
            let (v, unit) = g.1.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: gravity is three numbers and a unit.", g.0))?;
            let one = q("gravity", g.0, &format!("1 {unit}"), Kind::ACCELERATION)? * 1e3;
            i.gravity = crate::job::three("gravity", g.0, v)?.map(|v| v * one);
        }
    }
    if kind == "static" || kind == "response" {
        for g in b.many("stress away from") {
            let (p, d) = g.1.rsplit_once(',').ok_or_else(|| format!("line {}: write a place, a comma, and a distance.", g.0))?;
            let p = place(g.0, p)?;
            if matches!(p, Place::Set(_)) {
                return Err(format!("line {}: a plane or a cylinder is needed here.", g.0));
            }
            i.away.push((p, q("distance", g.0, d, Kind::LENGTH)? * 1e3));
        }
    }
    let shakes = kind == "response";
    if kind == "modes" || shakes || i.gravity != [0.; 3] {
        i.density = need_pos(&mut b, "density", Kind::DENSITY)? * 1e-12;
    }
    if shakes {
        let g = b.need("damping", "Of critical damping in each mode, as in 2 percent.")?;
        let damping = verdict::percent("damping", g.0, &g.1)? / 100.;
        if !(0.001..=0.5).contains(&damping) {
            return Err(format!("line {}: the damping is from 0.1 to 50 percent.", g.0));
        }
        let (axis_of, how) = match (b.once("shake")?, b.once("random")?) {
            (Some(g), None) => {
                let no = || format!("line {}: a shaking is z 1 G from 20 Hz to 2000 Hz.", g.0);
                let (a, r) = g.1.split_once(' ').ok_or_else(no)?;
                let (size, r) = r.split_once(" from ").ok_or_else(no)?;
                let (f, t) = r.split_once(" to ").ok_or_else(no)?;
                let size = q("shaking", g.0, size, Kind::ACCELERATION)? * 1e3;
                let (f, t) = (q("frequency", g.0, f, Kind::RATE)?, q("frequency", g.0, t, Kind::RATE)?);
                if size <= 0. || f <= 0. || t <= f {
                    return Err(no());
                }
                (axis(g.0, a)?, How::Sine(size, f, t))
            }
            (None, Some(g)) => {
                let (a, r) = g.1.split_once(':').ok_or_else(|| format!("line {}: a spectrum is z: 20 0.01, 2000 0.01, in Hz and G2/Hz.", g.0))?;
                (axis(g.0, a.trim())?, How::Random(crate::hold::points("random", g.0, r)?))
            }
            _ => return Err("a response needs one of shake and random.".into()),
        };
        i.shake = Some(Shake { axis: axis_of, damping, how });
    }
    if kind == "modes" || shakes {
        i.modes = b.once("modes")?.map_or(Ok(if shakes { 10 } else { 3 }), |g| crate::hold::whole("modes", &g, 1, 10))?;
    }
    let allowed = b.once("change allowed")?.map_or(Ok(5.), |g| verdict::percent("change allowed", g.0, &g.1))?;
    // The limits: the name of the number, the limit, whether it is a most, and the factor on the number.
    let mut limits: Vec<(&str, Option<f64>, bool, f64)> = vec![];
    match kind.as_str() {
        "static" | "response" => {
            let s = opt_pos(&mut b, "allowable stress", Kind::PRESSURE)?.map(|v| v / 1e6);
            let f = if s.is_some() { crate::hold::need_factor(&mut b, "safety factor")? } else { 1. };
            limits.push(("largest von Mises stress", s, true, f));
            limits.push(("largest deflection", opt_pos(&mut b, "most deflection", Kind::LENGTH)?.map(|v| v * 1e3), true, 1.));
            if shakes {
                limits.push(("largest acceleration", opt_pos(&mut b, "most acceleration", Kind::ACCELERATION)?.map(|v| v * 1e3 / G), true, 1.));
            }
        }
        "heat" => limits.push(("highest temperature", b.once("most temperature")?.map(|g| celsius(g.0, &g.1)).transpose()?, true, 1.)),
        _ => limits.push(("frequency 1", opt_pos(&mut b, "least frequency", Kind::RATE)?, false, 1.)),
    }
    b.finish(KNOWN)?;
    let solve = |g: &Got| -> Result<(Found, Model), String> {
        let m = load(g)?;
        let f = match kind.as_str() { "static" => statics(&m, &i), "heat" => heat(&m, &i), _ => match &i.shake { Some(w) => response(&m, &i, w), None => modes(&m, &i) } }.map_err(|e| format!("{}: {e}", g.1))?;
        Ok((f, m))
    };
    let first = solve(&mesh)?;
    let second = finer.as_ref().map(&solve).transpose()?;
    let nodes = |s: &(Found, Model)| s.1.m.at.len();
    if let Some(s) = &second {
        if nodes(s) as f64 <= 1.5 * nodes(&first) as f64 {
            return Err(format!("the finer mesh has {} nodes and the first {}: that is not finer. Halve the size of the elements.", nodes(s), nodes(&first)));
        }
    }
    let best = second.as_ref().unwrap_or(&first);
    let mut j = Job::new(format!("Finite elements, {kind} {title}").trim_end().to_string());
    j.value("nodes", nodes(best) as f64, "");
    j.lines = best.0.1.clone();
    for (n, (name, v, unit)) in best.0.0.iter().enumerate() {
        j.value(*name, *v, unit);
        if second.is_some() {
            let was = first.0.0[n].1;
            // A temperature has no 0 of its own: its change is held against the span of the part.
            let span = if warm { (best.0.0[0].1 - best.0.0[1].1).abs() } else { v.abs() };
            if n < 2 || !warm {
                j.value(format!("{name}, change from the first mesh"), if v == &was { 0. } else { (v - was).abs() / span * 100. }, "percent");
            }
        }
    }
    let twice = doubled(&best.1.m);
    for (name, limit, most, factor) in limits {
        let Some((_, v, unit)) = best.0.0.iter().find(|f| f.0 == name).copied() else { continue };
        let before = j.checks.len();
        if most { j.at_most(name, v * factor, limit, unit) } else { j.at_least(name, v, limit, unit) }
        if j.checks[before].say != Say::Pass {
            continue;
        }
        let change = j.value_of(&format!("{name}, change from the first mesh"));
        // How far the last step of the mesh moved the number: a limit that is nearer than that may still be crossed.
        // What is left of the error shrinks with the size of the elements: after a step from h to h / r it is 1 / (r - 1) of that step, all of it when the size is halved. A stress is held to
        // the elements about its own place, since a mesh that is finer elsewhere proves nothing there.
        let place = best.0.2.filter(|_| name == STRESS);
        let finer = second.as_ref().map_or(1., |s| match place {
            Some(p) => size_near(&first.1.m, p) / size_near(&s.1.m, p),
            None => (cells(&s.1.m) / cells(&first.1.m)).cbrt(),
        });
        let left = 1. / (finer - 1.).clamp(0.1, 1.);
        let step = left * first.0.0.iter().find(|f| f.0 == name).map_or(0., |f| (f.1 - v).abs());
        let close = limit.is_some_and(|l| if most { (v + step) * factor > l + 1e-9 * l.abs() } else { v - step < l - 1e-9 * l.abs() });
        let why = match change {
            None => Some("one mesh does not show whether the number holds: enter a finer mesh.".to_string()),
            Some(_) if finer < 1.1 => Some(format!("the elements {} are {} times as fine in the finer mesh, which shows nothing. Halve their size.", if place.is_some() { "about that place" } else { "of the part" }, number((finer * 100.).round() / 100.))),
            Some(c) if c * left > allowed => Some(format!("it changes by {} percent from one mesh to the finer one, and may still be off by {}: it has not come to rest.", number(c), number(c * left))),
            _ if close => Some(format!("the limit is nearer than the {} {unit} by which it may still move with a finer mesh.", number(step))),
            _ if twice > 0 => Some(format!("{twice} nodes stand at the place of another one: the mesh is not joined there, and passes no load. Merge them.")),
            _ if moves && i.nu > 0.4 && best.1.m.elements[0].len() == 4 => Some("elements of 4 nodes lock when Poisson's ratio is over 0.4, and their stress reads low on every mesh. Use C3D10.".to_string()),
            _ if place.is_some_and(|p| shape_near(&best.1.m, p) < 0.1) => Some("an element about that place is nearly flat, and its stress is not to be trusted. Repair the mesh there.".to_string()),
            _ => None,
        };
        let coarse = j.value_of(STEPS).filter(|c| *c > allowed);
        let why = why.or_else(|| coarse.map(|c| format!("half of the time step changes it by {} percent: write more steps.", number(c))));
        if let Some(why) = why {
            j.checks[before] = Check::not_checked(name, format!("{}. {why}", j.checks[before].detail));
        }
    }
    j.notes.push("Small moves, one even material that springs back, nothing that touches or slides. At a held edge, a point load or a sharp inner corner a stress has no end, and grows with every finer mesh.".into());
    if !best.1.m.left.is_empty() {
        j.notes.push(format!("Not read from the mesh file: {}. Materials, supports, loads and joints are only those typed here.", best.1.m.left.iter().cloned().collect::<Vec<_>>().join(", ")));
    }
    if shakes {
        j.notes.push("All supports shake together along one axis, with one damping for every mode. The deflection is against the support, and the acceleration is that in space. A sweep is taken as slow enough for each peak to build up. No fatigue is counted.".into());
    }
    if warm {
        j.notes.push(format!("{}: conduction in the part, and convection and radiation from its faces where they are typed. A face with none of them, no flow and no temperature is taken as insulated. Radiation goes to large surroundings of one temperature, and not from one face of the part to another.", if i.timed.is_some() { "Heat through time" } else { "Steady heat" }));
    }
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &[])?;
        let dir = Path::new(&a.file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        Ok(run(&verdict::read_file(&a.file)?, dir).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(bad)
}
