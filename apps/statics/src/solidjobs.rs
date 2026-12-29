//! Rows 146, 185 and 194: stresses in a part whose mesh comes as an .inp file (Gmsh, FreeCAD, CalculiX, Abaqus), solved here.
//!
//! `statics solid-stress FILE.solid`: the stress of a held part from loads and from a temperature at every node, and of a curved part of
//! layers whose fibres run as they were laid. `statics crack-field FILE.solid`: the stress intensity of a crack in a flat part of any shape.
//!
//! ```text
//! statics solid 1
//! mesh = part.inp                          second order elements, and named sets of nodes and elements
//! finer mesh = part-fine.inp               the same part and the same names: without it nothing passes
//! mesh unit = mm
//! material = steel: set BODY, modulus 210 GPa, poisson 0.3, expansion 12e-6 1/K, limit 250 MPa, thickness 3 mm
//! temperatures = part-temps.csv            node,temperature (C) ... end of the temperatures
//! finer temperatures = fine-temps.csv
//! stress free at = 20 C
//! hold = FOOT: x y z
//! move = TOP: y 0.1 mm
//! traction = TOP: x 10 MPa                 on the outside of the elements whose nodes are all in the set
//! force = TOP: y 5 kN                      the same, spread evenly
//! pressure = INNER: 2 MPa
//! factor = 1.5
//! end of the solid
//! ```
//! Layers (solid elements, one or more through each ply, their first four nodes on the lower face of the ply):
//! ```text
//! lamina = tape: e1 140 GPa, e2 9 GPa, e3 9 GPa, nu12 0.3, nu23 0.4, nu13 0.3, g12 5 GPa, g23 3.2 GPa, g13 5 GPa, a1 0, a2 3e-5 1/K, a3 3e-5 1/K, xt 2000 MPa, xc 1200 MPa, yt 60 MPa, yc 200 MPa, zt 40 MPa, s12 90 MPa, s23 60 MPa, s13 80 MPa
//! ply = P1: set PLY1, of tape, angle 45 deg
//! fibre direction = 1 0 0                  0 deg for all plies, laid into each ply; or, element by element, from a draping:
//! fibres = drape.csv                       element,x,y,z ... end of the fibres
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use quarter_units::{number, Kind};

use crate::fem::{invariants, Axes, Body, Kind as Shape, Mesh, Stuff, V3};
use crate::field::{self, Book, Got};
use crate::heat::temperature;
use crate::hold::{margin, need_factor, no_pass, ratio_in};
use crate::job::{read_text, three, Job};
use crate::margins::Say;
use crate::roundout::{get_pos, named, need};
use crate::rowsb::one_file_in;
use crate::shop::pass;
use crate::tab;
use crate::verdict::Check;

pub const HEADER: &str = "statics solid 1";
pub const END: &str = "end of the solid";
const KNOWN: &str = "title, mesh, finer mesh, mesh unit, material, lamina, ply, fibre direction, fibres, finer fibres, temperatures, finer temperatures, warmer by, stress free at, hold, move, traction, force, pressure, factor";
const CHANGE: f64 = 0.03;
const SAME: &str = "the finer mesh has no more nodes than the first one, so it proves nothing.";
const STRENGTHS: [&str; 9] = ["xt", "xc", "yt", "yc", "zt", "zc", "s12", "s23", "s13"];
/// The stress along the fibres, across them, square to the layer, and the three shears, in the order of `fe`.
const PARTS: [&str; 6] = ["11", "22", "33", "12", "23", "13"];

enum Strength {
    Mises(Option<f64>),
    Layer([Option<f64>; 9]),
}

struct Zone {
    name: String,
    set: String,
    stuff: Stuff,
    thickness: Option<f64>,
    strength: Strength,
    angle: Option<f64>,
    heats: bool,
}

pub struct Deck {
    title: String,
    zones: Vec<Zone>,
    held: Vec<(usize, String, usize, f64)>,
    pushes: Vec<(usize, String, V3, f64, bool)>,
    way: Option<V3>,
    warmer: Option<f64>,
    free_at: Option<f64>,
    pub factor: f64,
    scale: f64,
    /// Mesh, temperatures, fibres: of the mesh, and of the finer one.
    files: [[Option<String>; 3]; 2],
}

fn ways(g: &Got, kind: Option<Kind>) -> Result<(String, Vec<(usize, f64)>), String> {
    let Some((set, rest)) = g.1.split_once(':') else { return Err(format!("line {}: this line is SET: x ..., with the name of a set of nodes first.", g.0)) };
    let mut out: Vec<(usize, f64)> = vec![];
    let words: Vec<&str> = if kind.is_some() { rest.split(',').map(str::trim).collect() } else { rest.split_whitespace().collect() };
    if words.is_empty() {
        return Err(format!("line {}: the line says no way that is held: x y z.", g.0));
    }
    for w in words {
        let (way, value) = w.split_once(' ').unwrap_or((w, ""));
        let k = ["x", "y", "z"].iter().position(|x| *x == way).ok_or_else(|| format!("line {}: \"{w}\" does not begin with x, y or z.", g.0))?;
        if out.iter().any(|o| o.0 == k) {
            return Err(format!("line {}: {way} is there twice.", g.0));
        }
        out.push((k, match kind { Some(q) => field::qty(way, &(g.0, value.trim().into()), q)?, None => 0. }));
    }
    Ok((set.trim().to_uppercase(), out))
}

pub fn deck(b: &mut Book) -> Result<Deck, String> {
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mesh = b.need("mesh", "The .inp file of the part.")?.1;
    let mut file = |k: &str| b.once(k).map(|g| g.map(|g| g.1));
    let files = [[Some(mesh), file("temperatures")?, file("fibres")?], [file("finer mesh")?, file("finer temperatures")?, file("finer fibres")?]];
    let unit = b.need("mesh unit", "An .inp file says no unit: write mm, m or in.")?;
    let scale = match quarter_units::units(&unit.1) {
        Some((f, Kind::LENGTH)) => f,
        _ => return Err(format!("line {}: the mesh unit \"{}\" is no unit of length.", unit.0, unit.1)),
    };
    let mut zones: Vec<Zone> = vec![];
    for g in b.many("material") {
        let (name, v) = named(&g, &["set", "modulus", "poisson", "expansion", "limit", "thickness"])?;
        let alpha = v.get("expansion").map(|x| field::qty("expansion", x, Kind::EXPANSION)).transpose()?;
        zones.push(Zone {
            set: need(&v, "set", &g)?.1.to_uppercase(),
            stuff: Stuff::even(get_pos(&v, "modulus", &g, Kind::PRESSURE)?, ratio_in("poisson", need(&v, "poisson", &g)?, 0., 0.49)?, alpha.unwrap_or(0.))?,
            thickness: v.get("thickness").map(|x| field::pos("thickness", x, Kind::LENGTH)).transpose()?,
            strength: Strength::Mises(v.get("limit").map(|x| field::pos("limit", x, Kind::PRESSURE)).transpose()?),
            angle: None,
            heats: alpha.is_some(),
            name,
        });
    }
    let mut tapes: BTreeMap<String, (Stuff, [Option<f64>; 9], bool)> = BTreeMap::new();
    for g in b.many("lamina") {
        let mut keys = vec!["e1", "e2", "e3", "nu12", "nu23", "nu13", "g12", "g23", "g13", "a1", "a2", "a3"];
        keys.extend(STRENGTHS);
        let (name, v) = named(&g, &keys)?;
        let p = |k: &str| get_pos(&v, k, &g, Kind::PRESSURE);
        let r = |k: &str| ratio_in(k, need(&v, k, &g)?, -1., 1.);
        let a = |k: &str| v.get(k).map(|x| if x.1.trim() == "0" { Ok(0.) } else { field::qty(k, x, Kind::EXPANSION) }).transpose();
        let alpha = [a("a1")?, a("a2")?, a("a3")?];
        let stuff = Stuff::new([p("e1")?, p("e2")?, p("e3")?], [r("nu12")?, r("nu23")?, r("nu13")?], [p("g12")?, p("g23")?, p("g13")?], alpha.map(|x| x.unwrap_or(0.))).map_err(|e| format!("line {}: {e}", g.0))?;
        let mut limits = [None; 9];
        for (k, s) in STRENGTHS.iter().enumerate() {
            limits[k] = v.get(*s).map(|x| field::pos(s, x, Kind::PRESSURE)).transpose()?;
        }
        if tapes.contains_key(&name) {
            return Err(format!("line {}: the lamina \"{name}\" is there twice.", g.0));
        }
        tapes.insert(name, (stuff, limits, alpha.iter().all(Option::is_some)));
    }
    for g in b.many("ply") {
        let (name, v) = named(&g, &["set", "of", "angle"])?;
        let of = need(&v, "of", &g)?;
        let t = tapes.get(&of.1).ok_or_else(|| format!("line {}: \"{}\" is no lamina.", g.0, of.1))?;
        let angle = need(&v, "angle", &g)?;
        zones.push(Zone { set: need(&v, "set", &g)?.1.to_uppercase(), stuff: t.0.clone(), thickness: None, strength: Strength::Layer(t.1), angle: Some(crate::shop::degrees("angle", angle.0, &angle.1)?.to_radians()), heats: t.2, name });
    }
    for (k, z) in zones.iter().enumerate() {
        if zones[..k].iter().any(|o| o.name == z.name) {
            return Err(format!("the material or ply \"{}\" is there twice.", z.name));
        }
    }
    let way = b.once("fibre direction")?.map(|g| three("fibre direction", g.0, &g.1)).transpose()?;
    if way.is_some_and(|w| w.iter().all(|v| *v == 0.)) {
        return Err("the fibre direction has no length.".into());
    }
    if zones.iter().any(|z| z.angle.is_some()) && way.is_some() == files[0][2].is_some() {
        return Err("plies need fibre direction = x y z, or fibres = FILE.csv, and not both.".into());
    }
    let warmer = b.once("warmer by")?.map(|g| field::qty("warmer by", &g, Kind::HEAT)).transpose()?;
    let free_at = b.once("stress free at")?.map(|g| temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    if warmer.is_some() && files[0][1].is_some() || free_at.is_some() != files[0][1].is_some() {
        return Err("heat is either warmer by = 50 K, or temperatures = FILE.csv together with stress free at = 20 C.".into());
    }
    if (warmer.is_some() || files[0][1].is_some()) && zones.iter().any(|z| !z.heats) {
        return Err("the part is warmed, and a material has no expansion.".into());
    }
    let mut held = vec![];
    for g in b.many("hold") {
        let (set, w) = ways(&g, None)?;
        w.iter().for_each(|x| held.push((g.0, set.clone(), x.0, 0.)));
    }
    for g in b.many("move") {
        let (set, w) = ways(&g, Some(Kind::LENGTH))?;
        w.iter().for_each(|x| held.push((g.0, set.clone(), x.0, x.1)));
    }
    let mut pushes = vec![];
    for (key, kind, whole) in [("traction", Kind::PRESSURE, false), ("force", Kind::FORCE, true)] {
        for g in b.many(key) {
            let (set, w) = ways(&g, Some(kind))?;
            let mut t = [0.; 3];
            w.iter().for_each(|x| t[x.0] = x.1);
            pushes.push((g.0, set, t, 0., whole));
        }
    }
    for g in b.many("pressure") {
        let Some((set, p)) = g.1.split_once(':') else { return Err(format!("line {}: pressure = SET: 2 MPa.", g.0)) };
        pushes.push((g.0, set.trim().to_uppercase(), [0.; 3], field::qty("pressure", &(g.0, p.trim().into()), Kind::PRESSURE)?, false));
    }
    let factor = need_factor(b, "factor")?;
    if zones.is_empty() {
        return Err("there is no material and no ply.".into());
    }
    Ok(Deck { title, zones, held, pushes, way, warmer, free_at, factor, scale, files })
}

/// The numbers of a table by node or element: the number of the thing, then the columns.
fn table(path: &Path, end: &str, what: &str, columns: &[(&str, &[&str])], kinds: impl Fn(&str) -> &'static [Kind]) -> Result<(tab::Table, Vec<(u64, usize)>), String> {
    let t = tab::read_with(&read_text(&path.to_string_lossy())?, end, what, columns, kinds).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(k) = t.at.iter().position(Option::is_none) {
        return Err(format!("{}: the column {} is missing.", path.display(), columns[k].0));
    }
    let mut ids = vec![];
    for (i, r) in t.rows.iter().enumerate() {
        ids.push((t.cell(r, 0).parse::<u64>().map_err(|_| format!("{}, line {}: \"{}\" is not a whole number.", path.display(), r.line, t.cell(r, 0)))?, i));
    }
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(format!("{}: a number stands there twice.", path.display()));
    }
    Ok((t, ids))
}

pub struct Solved {
    pub mesh: Mesh,
    pub stuff: Vec<Stuff>,
    pub of: Vec<usize>,
    pub axes: Vec<Axes>,
    pub thickness: Vec<f64>,
    pub warm: Option<Vec<f64>>,
    pub u: Vec<f64>,
    /// Force of all supports along x, y, z, and of all loads.
    pub support: V3,
    pub load: V3,
}

impl Solved {
    pub fn body(&self) -> Body<'_> {
        Body { mesh: &self.mesh, stuff: self.stuff.clone(), of: self.of.clone(), axes: self.axes.clone(), thickness: self.thickness.clone(), warm: self.warm.clone() }
    }
}

impl Deck {
    pub fn finer(&self) -> bool {
        self.files[1][0].is_some()
    }

    /// Reads mesh 0 or the finer one 1, and solves it. `tip`: a set with one node where a crack ends. The middle nodes beside it are moved to
    /// a quarter of their edges, so that the elements there can follow the stress of a crack.
    pub fn solve(&self, which: usize, dir: &Path, tip: Option<&Got>) -> Result<Solved, String> {
        let [Some(name), temps, fibres] = &self.files[which] else { return Err("the mesh file is missing.".into()) };
        let mut mesh = Mesh::read(&read_text(&quarter_engine::reach::beside(dir, name).to_string_lossy())?, self.scale).map_err(|e| format!("{name}: {e}"))?;
        if let Some(t) = tip {
            let at = one_node(&mesh, t)?;
            mesh.quarter(at);
        }
        let space = mesh.space();
        let count = mesh.elements.len();
        let mut of = vec![usize::MAX; count];
        for (k, z) in self.zones.iter().enumerate() {
            let set = mesh.elsets.get(&z.set).ok_or_else(|| format!("{name}: there is no set of elements {}. There are: {}.", z.set, mesh.elsets.keys().cloned().collect::<Vec<_>>().join(", ")))?;
            for e in set {
                if of[*e] != usize::MAX {
                    return Err(format!("{name}: the element {} is in the sets of two materials.", mesh.elements[*e].id));
                }
                of[*e] = k;
            }
            if space == 2 && z.angle.is_some() {
                return Err(format!("{name}: plies need solid elements."));
            }
        }
        if let Some(e) = of.iter().position(|o| *o == usize::MAX) {
            return Err(format!("{name}: the element {} has no material.", mesh.elements[e].id));
        }
        let mut thickness = vec![1.; count];
        if space == 2 {
            for (t, o) in thickness.iter_mut().zip(&of) {
                *t = self.zones[*o].thickness.ok_or_else(|| format!("the plane material {} needs its thickness.", self.zones[*o].name))?;
            }
        }
        let laid: Vec<Option<V3>> = match fibres {
            None => vec![self.way; count],
            Some(f) => {
                let (t, ids) = table(&quarter_engine::reach::beside(dir, f), "end of the fibres", "table of fibres", &[("element", &["element", "id"]), ("x", &["x"]), ("y", &["y"]), ("z", &["z"])], |_| &[])?;
                mesh.elements.iter().map(|e| {
                    let Ok(k) = ids.binary_search_by_key(&e.id, |x| x.0) else { return Ok(None) };
                    let r = &t.rows[ids[k].1];
                    let q = |c: usize| crate::shared::plain(t.cell(r, c), "fibre direction").map_err(|m| format!("{f}, line {}: {m}", r.line));
                    Ok(Some([q(1)?, q(2)?, q(3)?]))
                }).collect::<Result<_, String>>()?
            }
        };
        let mut axes = vec![];
        for (k, o) in of.iter().enumerate() {
            axes.push(match self.zones[*o].angle {
                None => Axes::Whole,
                Some(a) => Axes::Layer(laid[k].filter(|w| w.iter().any(|v| *v != 0.)).ok_or_else(|| format!("{name}: the element {} has no fibre direction.", mesh.elements[k].id))?, a),
            });
        }
        let warm = match (temps, self.warmer, self.free_at) {
            (Some(f), _, Some(at)) => {
                let (t, ids) = table(&quarter_engine::reach::beside(dir, f), "end of the temperatures", "table of temperatures", &[("node", &["node", "id"]), ("temperature", &["temperature", "temp", "value"])], |c| if c == "temperature" { &[Kind::HEAT] } else { &[] })?;
                let unit = t.units[1].clone();
                let used: std::collections::BTreeSet<usize> = mesh.elements.iter().flat_map(|e| e.nodes.iter().copied()).collect();
                let mut w = vec![0.; mesh.nodes.len()];
                for n in used {
                    let k = ids.binary_search_by_key(&mesh.ids[n], |x| x.0).map_err(|_| format!("{f}: the node {} has no temperature.", mesh.ids[n]))?;
                    let r = &t.rows[ids[k].1];
                    w[n] = temperature(t.cell(r, 1), unit.as_deref()).map_err(|m| format!("{f}, line {}: {m}", r.line))? - at;
                }
                Some(w)
            }
            (None, Some(by), _) => Some(vec![by; mesh.nodes.len()]),
            _ if which == 1 && self.free_at.is_some() => return Err("the finer mesh needs its own temperatures: finer temperatures = FILE.csv.".into()),
            _ => None,
        };
        let nodes = |line: usize, set: &str| mesh.nsets.get(set).ok_or_else(|| format!("line {line}: {name} has no set of nodes {set}. There are: {}.", mesh.nsets.keys().cloned().collect::<Vec<_>>().join(", ")));
        let mut held: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (line, set, way, by) in &self.held {
            if *way >= space {
                return Err(format!("line {line}: a plane part has no z."));
            }
            for n in nodes(*line, set)? {
                if held.insert((*n, *way), *by).is_some_and(|o| o != *by) {
                    return Err(format!("line {line}: the node {} is held at two places at once.", mesh.ids[*n]));
                }
            }
        }
        let mut loads = vec![0.; space * mesh.nodes.len()];
        let stuff: Vec<Stuff> = self.zones.iter().map(|z| z.stuff.clone()).collect();
        let body = Body { mesh: &mesh, stuff: stuff.clone(), of: of.clone(), axes: axes.clone(), thickness: thickness.clone(), warm: warm.clone() };
        // The first four nodes of a brick say which way its layer looks. A tetrahedron has no such face, and a brick that is numbered another way would
        // have its fibres turned out of the ply, with stresses that look right.
        let laid_up = |k: usize| self.zones[of[k]].angle.is_some();
        if let Some(e) = mesh.elements.iter().enumerate().find(|(k, e)| laid_up(*k) && e.kind != Shape::Hex).map(|x| x.1) {
            return Err(format!("{name}: the element {} of a ply is no brick. Mesh plies with C3D20, the first four nodes on the lower face of the ply.", e.id));
        }
        if self.zones.iter().any(|z| z.angle.is_some()) {
            for [a, b] in mesh.joined() {
                if of[a.0] != of[b.0] || !laid_up(a.0) {
                    continue;
                }
                let (p, q) = (body.spot(a.0, a.1, 1.)?.r[2], body.spot(b.0, b.1, 1.)?.r[2]);
                if p[0] * q[0] + p[1] * q[1] + p[2] * q[2] < 0.5 {
                    return Err(format!("{name}: the elements {} and {} of the ply {} are numbered in different ways, so that their layers do not look the same way. The first four nodes of each stand on the lower face of the ply.", mesh.elements[a.0].id, mesh.elements[b.0].id, self.zones[of[a.0]].name));
                }
            }
        }
        for (line, set, t, p, whole) in &self.pushes {
            let sides = mesh.sides(nodes(*line, set)?);
            if sides.is_empty() {
                return Err(format!("line {line}: no outer side of an element has all its nodes in {set}."));
            }
            if space == 2 && t[2] != 0. {
                return Err(format!("line {line}: a plane part has no z."));
            }
            // Its area first, for a force that is spread over it.
            let area = body.push(&sides, [0.; 3], 0., &mut vec![0.; loads.len()]);
            body.push(&sides, if *whole { t.map(|v| v / area) } else { *t }, *p, &mut loads);
        }
        let u = body.solve(&held, &loads)?;
        let pushes = body.pushes(&u)?;
        let (mut support, mut load) = ([0.; 3], [0.; 3]);
        for (d, v) in loads.iter().enumerate() {
            load[d % space] += v;
            if held.contains_key(&(d / space, d % space)) {
                support[d % space] += pushes[d] - v;
            }
        }
        drop(body);
        Ok(Solved { mesh, stuff, of, axes, thickness, warm, u, support, load })
    }
}

fn one_node(m: &Mesh, tip: &Got) -> Result<usize, String> {
    let set = m.nsets.get(&tip.1.to_uppercase()).ok_or_else(|| format!("line {}: the mesh has no set of nodes {}.", tip.0, tip.1))?;
    match (set.len(), set.first()) {
        (1, Some(n)) => Ok(*n),
        (n, _) => Err(format!("line {}: the crack tip is one node, and the set has {n}.", tip.0)),
    }
}

/// How much of the last change between two meshes may still be to come: all of it when the size of the elements about this place was halved, more when they shrank less.
/// None when they are hardly smaller there, so that the change says nothing.
fn to_come(first: &Mesh, last: &Mesh, place: V3) -> Option<f64> {
    let finer = first.size_near(place) / last.size_near(place);
    (finer >= 1.1).then(|| 1. / (finer - 1.).min(1.))
}

/// The worst of each kind of stress of each material: value, and the node where it stands.
type Worst = BTreeMap<(usize, String), (f64, u64)>;

fn worst(d: &Deck, s: &Solved) -> Result<Worst, String> {
    let mut out: Worst = BTreeMap::new();
    let mut put = |zone: usize, name: &str, v: f64, node: u64| {
        let e = out.entry((zone, name.to_string())).or_insert((0., node));
        if v > e.0 {
            *e = (v, node);
        }
    };
    for ((zone, n), v) in s.body().stresses(&s.u)? {
        let id = s.mesh.ids[n];
        match &d.zones[zone].strength {
            Strength::Mises(_) => {
                let (m, hi, lo) = invariants(&v);
                put(zone, "von Mises", m, id);
                put(zone, "largest pull", hi, id);
                put(zone, "largest pressure", -lo, id);
            }
            Strength::Layer(limits) => {
                for (k, part) in PARTS.iter().enumerate() {
                    if k < 3 {
                        put(zone, &format!("{part} pull"), v[k], id);
                        put(zone, &format!("{part} pressure"), -v[k], id);
                    } else {
                        put(zone, part, v[k].abs(), id);
                    }
                }
                // Between layers: the pull square to them and the two shears that slide them, together.
                if let (Some(z), Some(s13), Some(s23)) = (limits[4], limits[8], limits[7]) {
                    put(zone, "coming apart", ((v[2].max(0.) / z).powi(2) + (v[5] / s13).powi(2) + (v[4] / s23).powi(2)).sqrt(), id);
                }
            }
        }
    }
    Ok(out)
}

pub fn stress(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "solid")?);
    let d = deck(&mut b)?;
    b.finish(KNOWN)?;
    let first = d.solve(0, dir, None)?;
    let before = worst(&d, &first)?;
    let coarse = first.mesh.nodes.len();
    let second = if d.finer() { Some(d.solve(1, dir, None)?) } else { None };
    let last = second.as_ref().unwrap_or(&first);
    let now = if d.finer() { worst(&d, last)? } else { before.clone() };
    if d.finer() && last.mesh.nodes.len() <= coarse {
        return Err(SAME.into());
    }
    let mut j = Job::new(format!("Stress in a part {}", d.title));
    j.value("nodes", last.mesh.nodes.len() as f64, "");
    let size = last.load.iter().chain(&last.support).fold(0.0f64, |a, v| a.max(v.abs()));
    for (k, w) in ["x", "y", "z"].iter().enumerate().take(last.mesh.space()) {
        j.value(format!("loads along {w}"), last.load[k] / 1e3, "kN");
        j.value(format!("supports along {w}"), last.support[k] / 1e3, "kN");
    }
    let off = (0..3).map(|k| (last.load[k] + last.support[k]).abs()).fold(0.0f64, f64::max);
    // With heat alone the supports push against each other, and their sum is nothing.
    let inner = now.values().map(|v| v.0).fold(0.0f64, f64::max);
    // Rounding goes with the stresses over the size of the part: a force, whatever its load is. A stress alone is no measure for a force.
    let mut ends = [[f64::MAX; 3], [f64::MIN; 3]];
    for n in last.mesh.elements.iter().flat_map(|e| e.nodes.iter()) {
        for k in 0..3 {
            ends[0][k] = ends[0][k].min(last.mesh.nodes[*n][k]);
            ends[1][k] = ends[1][k].max(last.mesh.nodes[*n][k]);
        }
    }
    let wide = (0..3).map(|k| (ends[1][k] - ends[0][k]).powi(2)).sum::<f64>().sqrt();
    let moved = last.u.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let stiff = last.stuff.iter().map(|s| s.d[0][0]).fold(0.0f64, f64::max);
    if off > 1e-6 * size && off > 1e-9 * inner * wide * wide + 1e-11 * stiff * moved * wide {
        return Err("loads and supports do not balance: the mesh or the supports are not fit to be solved.".into());
    }
    if inner <= 0. {
        j.checks.push(Check::not_checked("stress", "nothing loads the part: no traction, force, pressure, movement or heat acts on it."));
    }
    let far = last.u.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    j.value("largest movement along an axis", far * 1e3, "mm");
    for (zone, z) in d.zones.iter().enumerate() {
        let of = |k: &str| now.get(&(zone, k.to_string())).copied().unwrap_or((0., 0));
        // The change against the coarser mesh counts for what is held against a limit.
        let held: Vec<(String, Option<f64>, &str)> = match &z.strength {
            Strength::Mises(l) => vec![("von Mises".into(), *l, "limit")],
            Strength::Layer(l) => {
                let names = ["11 pull", "11 pressure", "22 pull", "22 pressure", "33 pull", "33 pressure", "12", "23", "13"];
                names.iter().enumerate().map(|(k, n)| (n.to_string(), l[k], STRENGTHS[k])).collect()
            }
        };
        // All bricks of a ply may be numbered wrong in the same way, and only a person can see that.
        if let Some(k) = z.angle.and_then(|_| last.of.iter().position(|o| *o == zone)) {
            let r = last.body().spot(k, [0.; 3], 1.)?.r;
            let told = |v: V3| v.map(|x| number((x * 1e3).round() / 1e3 + 0.)).join(" ");
            j.lines.push(format!("{}: in the element {} the layer looks along {} and the fibres run along {}", z.name, last.mesh.elements[k].id, told(r[2]), told(r[0])));
        }
        for (k, v) in now.iter().filter(|x| x.0 .0 == zone && x.0 .1 != "coming apart") {
            j.value(format!("{}, {}", z.name, k.1), v.0 / 1e6, "MPa");
        }
        let most = held.iter().map(|h| of(&h.0).0).fold(0.0f64, f64::max);
        let check = |label: String, key: &str, v: (f64, u64), limit: Option<f64>, scale: f64, unit: &str, word: &str, j: &mut Job| {
            j.lines.push(format!("{label}: largest at node {}", v.1));
            margin(j, &label, v.0, limit, d.factor, scale, unit, word);
            let was = before.get(&(zone, key.to_string())).map_or(0., |x| x.0);
            if !d.finer() {
                no_pass(j, &label, "Give a finer mesh: one mesh alone does not show that the stress is right.");
            } else {
                let place = last.mesh.ids.iter().position(|i| *i == v.1).map_or([0.; 3], |n| last.mesh.nodes[n]);
                match to_come(&first.mesh, &last.mesh, place) {
                    None => no_pass(j, &label, "The elements about that node are hardly smaller in the finer mesh, which shows nothing. Halve their size there."),
                    Some(by) => {
                        let step = by * (v.0 - was).abs();
                        let under = |s: f64| limit.is_some_and(|l| (v.0 + s) * d.factor <= l);
                        // A stress far under its limit may still change: it passes when even twice the change leaves room.
                        if !under(if step > CHANGE * v.0 { 2. * step } else { step }) {
                            no_pass(j, &label, &format!("It was {} {unit} in the coarser mesh. Refine further there.", number(was / scale)));
                        }
                    }
                }
            }
        };
        for (key, limit, word) in &held {
            let v = of(key);
            // Rounding, and not a stress.
            if v.0 <= 1e-6 * most {
                continue;
            }
            check(format!("{}, {key}", z.name), key, v, *limit, 1e6, "MPa", *word, &mut j);
        }
        if let Some(v) = now.get(&(zone, "coming apart".to_string())) {
            j.value(format!("{}, coming apart (1 is the limit)", z.name), v.0, "");
            // Next to nothing, and not a number to hold a margin against.
            if v.0 <= 1e-6 {
                j.checks.push(pass(format!("{}, coming apart", z.name), "nothing pulls the layers apart or slides them"));
                continue;
            }
            check(format!("{}, coming apart", z.name), "coming apart", *v, Some(1.), 1., "", "zt, s13 and s23", &mut j);
        }
    }
    j.checks.push(if d.finer() { pass("two meshes", format!("{} and {} nodes; each stress above says when it still changes", coarse, last.mesh.nodes.len())) } else { Check::not_checked("two meshes", "type finer mesh = FILE.inp, the same part with smaller elements.") });
    let twice = last.mesh.doubled();
    if twice > 0 {
        for c in j.checks.iter_mut().filter(|c| c.say == Say::Pass) {
            *c = Check::not_checked(c.name.clone(), format!("{}. {twice} nodes stand at the place of another one: the mesh is not joined there, and passes no load. Merge them.", c.detail));
        }
    }
    if !last.mesh.left.is_empty() {
        j.notes.push(format!("Not read from the mesh file: {}. Materials, supports and loads are those typed here.", last.mesh.left.iter().cloned().collect::<Vec<_>>().join(", ")));
    }
    j.notes.push("Linear elastic, small movements, properties that do not change with temperature, stresses averaged at the nodes of one material. At sharp inside corners, at the edge of a support and at free edges of layers the true elastic stress has no end, and no mesh settles there.".into());
    Ok(j)
}

pub fn stress_cli(argv: &[String]) -> (String, String, i32) {
    one_file_in("solid-stress", argv, stress)
}

/// The movements beside a crack for a stress intensity of 1 in opening (or, with `slide`, in sliding), along and across the crack.
/// `mu`: shear modulus. `kappa`: 3 - 4 nu in plane strain, (3 - nu) / (1 + nu) in plane stress.
fn beside(x: f64, y: f64, slide: bool, mu: f64, kappa: f64) -> [f64; 2] {
    let (r, t) = (x.hypot(y), y.atan2(x));
    let (s, c) = ((t / 2.).sin(), (t / 2.).cos());
    let f = (r / (2. * std::f64::consts::PI)).sqrt() / (2. * mu);
    if slide {
        [f * s * (kappa + 1. + 2. * c * c), -f * c * (kappa - 1. - 2. * s * s)]
    } else {
        [f * c * (kappa - 1. + 2. * s * s), f * s * (kappa + 1. - 2. * c * c)]
    }
}

/// K1 and K2 at a tip by the interaction integral over the area within `far` of it.
pub fn intensity(s: &Solved, tip: V3, way: [f64; 2], far: f64, e: f64, nu: f64) -> Result<[f64; 2], String> {
    let body = s.body();
    let strain = s.mesh.elements[0].thick;
    let mu = e / (2. * (1. + nu));
    let kappa = if strain { 3. - 4. * nu } else { (3. - nu) / (1. + nu) };
    let stiff = if strain { e / (1. - nu * nu) } else { e };
    // Along the crack and across it.
    let turn = |v: [f64; 2]| [v[0] * way[0] + v[1] * way[1], -v[0] * way[1] + v[1] * way[0]];
    let near = |n: usize| {
        let p = s.mesh.nodes[n];
        turn([p[0] - tip[0], p[1] - tip[1]])
    };
    let mut sum = [0.; 2];
    for (k, el) in s.mesh.elements.iter().enumerate() {
        // 1 within half of the way, and down to 0 at its end.
        let q: Vec<f64> = el.nodes.iter().map(|n| { let p = near(*n); (2. * (1. - p[0].hypot(p[1]) / far)).clamp(0., 1.) }).collect();
        if q.iter().all(|v| *v == q[0]) {
            continue;
        }
        for (_, spot) in body.spots(k)? {
            let mut du = [[0.; 2]; 2];
            let mut dq = [0.; 2];
            for (i, n) in el.nodes.iter().enumerate() {
                let g = turn([spot.g[i][0], spot.g[i][1]]);
                let u = turn([s.u[2 * n], s.u[2 * n + 1]]);
                for a in 0..2 {
                    dq[a] += q[i] * g[a];
                    for b in 0..2 {
                        du[a][b] += u[a] * g[b];
                    }
                }
            }
            // Stresses from the slopes, in the directions of the crack.
            let stress = |d: &[[f64; 2]; 2]| -> [[f64; 2]; 2] {
                let sum = d[0][0] + d[1][1];
                let l = mu * (3. - kappa) / (kappa - 1.);
                let t = mu * (d[0][1] + d[1][0]);
                [[l * sum + 2. * mu * d[0][0], t], [t, l * sum + 2. * mu * d[1][1]]]
            };
            let sig = stress(&du);
            let p = turn([spot.at[0] - tip[0], spot.at[1] - tip[1]]);
            for (mode, out) in sum.iter_mut().enumerate() {
                let h = 1e-5 * p[0].hypot(p[1]);
                let at = |x: f64, y: f64| beside(x, y, mode == 1, mu, kappa);
                let (r, l, u, d) = (at(p[0] + h, p[1]), at(p[0] - h, p[1]), at(p[0], p[1] + h), at(p[0], p[1] - h));
                let da = [[(r[0] - l[0]) / (2. * h), (u[0] - d[0]) / (2. * h)], [(r[1] - l[1]) / (2. * h), (u[1] - d[1]) / (2. * h)]];
                let siga = stress(&da);
                let both: f64 = (0..2).map(|a| (0..2).map(|b| sig[a][b] * da[a][b]).sum::<f64>()).sum();
                let mut v = both * dq[0];
                for a in 0..2 {
                    for b in 0..2 {
                        v -= (sig[a][b] * da[a][0] + siga[a][b] * du[a][0]) * dq[b];
                    }
                }
                // Of a plate as thick as the unit: its thickness is in the weight.
                *out -= v * spot.w / s.thickness[k] * stiff / 2.;
            }
        }
    }
    Ok(sum)
}

pub fn crack(text: &str, dir: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "solid")?);
    let d = deck(&mut b)?;
    let tip = b.need("crack tip", "The set of nodes with the one node of the tip.")?;
    let way = b.need("crack direction", "Two numbers: the way that the crack looks from its mouth over its tip.")?;
    let ring = b.need("ring", "The radius round the tip within which the answer is summed. It holds no other tip, hole, load or material edge.")?;
    let ring = field::pos("ring", &ring, Kind::LENGTH)?;
    let tough = b.once("fracture toughness")?.map(|g| {
        let t = g.1.trim();
        let n = t.strip_suffix("MPa√m").or_else(|| t.strip_suffix("MPa m^0.5")).ok_or_else(|| format!("line {}: the fracture toughness \"{t}\" needs MPa√m or MPa m^0.5.", g.0))?;
        field::bare("fracture toughness", g.0, n).map(|v| v * 1e6)
    }).transpose()?;
    b.finish(&format!("{KNOWN}, crack tip, crack direction, ring, fracture toughness"))?;
    if tough.is_some_and(|t| t <= 0.) {
        return Err("the fracture toughness is more than 0.".into());
    }
    let w: Vec<&str> = way.1.split_whitespace().collect();
    let [x, y] = w[..] else { return Err(format!("line {}: the crack direction is two numbers, as in 1 0.", way.0)) };
    let (x, y) = (field::bare("crack direction", way.0, x)?, field::bare("crack direction", way.0, y)?);
    let l = x.hypot(y);
    if l == 0. {
        return Err(format!("line {}: the crack direction has no length.", way.0));
    }
    if d.warmer.is_some() || d.free_at.is_some() {
        return Err("a warmed part is not worked for its stress intensity.".into());
    }
    let find = |s: &Solved| -> Result<([f64; 2], f64, V3), String> {
        if s.mesh.space() != 2 {
            return Err("a crack is worked in a plane mesh: CPS6, CPS8, CPE6 or CPE8.".into());
        }
        let end = one_node(&s.mesh, &tip)?;
        let place = s.mesh.nodes[end];
        // Along the crack and across it, from its tip.
        let at = |n: usize| {
            let (p, q) = (s.mesh.nodes[n][0] - place[0], s.mesh.nodes[n][1] - place[1]);
            ((p * x + q * y) / l, (q * x - p * y) / l)
        };
        let inside = |n: usize| { let p = at(n); p.0.hypot(p.1) < ring * (1. - 1e-9) };
        // The sum holds for a whole ring that only the crack cuts. Of half a part, held along its line of symmetry, it would give half of the stress intensity.
        let mut lips = 0;
        for edge in s.mesh.outline() {
            if edge.iter().any(|n| inside(*n) && (at(*n).0 > 1e-6 * ring || at(*n).1.abs() > 0.02 * ring)) {
                return Err("an edge of the part that is no part of a straight crack stands in the ring. Mesh both sides of the crack, look along it from its mouth to its tip, or make the ring smaller.".into());
            }
            lips += usize::from(edge.contains(&end));
        }
        if lips != 2 {
            return Err("the crack does not end at the node of its tip: two free edges have to meet there, one of each lip, with nodes of their own.".into());
        }
        if d.held.iter().any(|h| s.mesh.nsets[&h.1].iter().any(|n| inside(*n))) {
            return Err("a support stands in the ring. Make it smaller.".into());
        }
        if d.pushes.iter().any(|p| s.mesh.sides(&s.mesh.nsets[&p.1]).iter().any(|side| side.1.iter().any(|n| inside(*n)))) {
            return Err("a load stands in the ring, and the faces of the crack have to be free of load there. Make it smaller.".into());
        }
        // One even material in the ring.
        let mut zone = None;
        for (k, e) in s.mesh.elements.iter().enumerate() {
            if e.nodes.iter().any(|n| { let p = s.mesh.nodes[*n]; (p[0] - place[0]).hypot(p[1] - place[1]) < ring }) && zone.replace(s.of[k]).is_some_and(|z| z != s.of[k]) {
                return Err("two materials stand in the ring. Make it smaller.".into());
            }
        }
        let stuff = &s.stuff[zone.ok_or("no element stands in the ring.")?];
        // The compliance of an even material, back from its stiffness: c11 and c12.
        let (c, m) = (stuff.d[0][0], stuff.d[0][1]);
        let (e, nu) = ((c - m) * (c + 2. * m) / (c + m), m / (c + m));
        let k: Vec<[f64; 2]> = [1., 0.75, 0.5].iter().map(|r| intensity(s, place, [x / l, y / l], ring * r, e, nu)).collect::<Result<_, _>>()?;
        let size = |v: &[f64; 2]| v[0].hypot(v[1]);
        let apart = k.iter().map(|v| (v[0] - k[0][0]).hypot(v[1] - k[0][1])).fold(0.0f64, f64::max) / size(&k[0]).max(1e-300);
        Ok((k[0], apart, place))
    };
    let first = d.solve(0, dir, Some(&tip))?;
    let (before, _, _) = find(&first)?;
    let second = if d.finer() { Some(d.solve(1, dir, Some(&tip))?) } else { None };
    let last = second.as_ref().unwrap_or(&first);
    let (now, apart, place) = find(last)?;
    let nodes = last.mesh.nodes.len();
    if d.finer() && nodes <= first.mesh.nodes.len() {
        return Err(SAME.into());
    }
    let mut j = Job::new(format!("Stress intensity of a crack {}", d.title));
    let whole = now[0].hypot(now[1]);
    j.value("nodes", nodes as f64, "");
    j.value("K1, opening", now[0] / 1e6, "MPa√m");
    j.value("K2, sliding", now[1] / 1e6, "MPa√m");
    j.value("K1 and K2 together", whole / 1e6, "MPa√m");
    let mut sure = true;
    let name = "rings agree";
    j.checks.push(if apart <= 0.01 { pass(name, format!("{} % between three rings", number(apart * 100.))) } else { sure = false; Check::not_checked(name, format!("{} % between three rings: too few elements in the ring, or something else stands in it.", number(apart * 100.))) });
    let by = to_come(&first.mesh, &last.mesh, place);
    let change = by.unwrap_or(1.) * (now[0] - before[0]).hypot(now[1] - before[1]) / whole.max(1e-300);
    let name = "two meshes";
    j.checks.push(if !d.finer() { sure = false; Check::not_checked(name, "type finer mesh = FILE.inp, the same part with smaller elements.") } else if by.is_none() { sure = false; Check::not_checked(name, "the elements at the crack tip are hardly smaller in the finer mesh, which shows nothing. Halve their size there.") } else if change <= CHANGE { pass(name, format!("{} % between them", number(change * 100.))) } else { sure = false; Check::not_checked(name, format!("{} % between them. Refine further.", number(change * 100.))) });
    let label = "stress intensity";
    if now[0] < 0. {
        j.checks.push(Check::not_checked(label, "the load closes the crack, so its faces press on each other. That is not worked here."));
    } else {
        margin(&mut j, label, whole, tough, d.factor, 1e6, "MPa√m", "fracture toughness");
        if !sure {
            no_pass(&mut j, label, "The stress intensity itself is not certain yet.");
        }
    }
    j.notes.push("A straight crack through a flat elastic part, its faces free of load inside the ring. The two ways of loading are put together by energy; under sliding a crack turns, and its toughness is not that of a test in opening. A corner crack or one part of the way through the thickness is not worked. Yielding at the tip is not looked at.".into());
    Ok(j)
}

pub fn crack_cli(argv: &[String]) -> (String, String, i32) {
    one_file_in("crack-field", argv, crack)
}
