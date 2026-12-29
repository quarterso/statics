//! Row 90: the quality of a finite element mesh in the .inp form of Abaqus and CalculiX, and the convergence of a result
//! over three meshes by Richardson extrapolation with the grid convergence index (Roache).

use std::collections::{BTreeMap, HashMap};

use quarter_units::number;

use crate::field::{self, Book};
use crate::job::{segs, Job};
use crate::shop::{fail, pass};
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics mesh quality FILE.inp [--max-aspect N] [--min-jacobian N] [--json]\n       statics mesh converge FILE.converge [--json]";
pub const HEADER: &str = "statics convergence 1";
pub const END: &str = "end of the results";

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

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Tri,
    Quad,
    Tet,
    Hex,
}

/// The element types that are read: shape, nodes in the line, corner nodes, whether it lies in the xy plane.
fn kind(t: &str) -> Option<(Shape, usize, bool)> {
    Some(match t {
        "C3D4" => (Shape::Tet, 4, false),
        "C3D10" => (Shape::Tet, 10, false),
        "C3D8" | "C3D8R" | "C3D8I" => (Shape::Hex, 8, false),
        "C3D20" | "C3D20R" => (Shape::Hex, 20, false),
        "CPS3" | "CPE3" | "CAX3" => (Shape::Tri, 3, true),
        "CPS4" | "CPS4R" | "CPE4" | "CPE4R" | "CAX4" | "CAX4R" => (Shape::Quad, 4, true),
        "CPS6" | "CPE6" => (Shape::Tri, 6, true),
        "CPS8" | "CPS8R" | "CPE8" | "CPE8R" => (Shape::Quad, 8, true),
        "S3" | "S3R" => (Shape::Tri, 3, false),
        "S4" | "S4R" => (Shape::Quad, 4, false),
        _ => return None,
    })
}

fn corners(s: Shape) -> usize {
    match s {
        Shape::Tri => 3,
        Shape::Quad | Shape::Tet => 4,
        Shape::Hex => 8,
    }
}

/// The mid-side node of each edge, in the order of Abaqus.
fn mid_edges(s: Shape) -> &'static [(usize, usize)] {
    match s {
        Shape::Tri => &[(0, 1), (1, 2), (2, 0)],
        Shape::Quad => &[(0, 1), (1, 2), (2, 3), (3, 0)],
        Shape::Tet => &[(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)],
        Shape::Hex => &[(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7)],
    }
}

fn edges(s: Shape) -> &'static [(usize, usize)] {
    mid_edges(s)
}

/// The least scaled Jacobian over the corners: 1 for the ideal shape, 0 flat, below 0 inside out.
fn jacobian(s: Shape, p: &[V], plane: bool) -> f64 {
    let unit_triple = |a: V, b: V, c: V| {
        let d = len(a) * len(b) * len(c);
        if d > 0. { dot(a, cross(b, c)) / d } else { 0. }
    };
    match s {
        Shape::Tet => {
            let six = dot(sub(p[1], p[0]), cross(sub(p[2], p[0]), sub(p[3], p[0])));
            let longest = (0..4)
                .map(|i| (0..4).filter(|&j| j != i).map(|j| len(sub(p[j], p[i]))).product::<f64>())
                .fold(0.0f64, f64::max);
            if longest > 0. { six * 2f64.sqrt() / longest } else { 0. }
        }
        Shape::Hex => {
            const N: [[usize; 3]; 8] = [[1, 3, 4], [2, 0, 5], [3, 1, 6], [0, 2, 7], [7, 5, 0], [4, 6, 1], [5, 7, 2], [6, 4, 3]];
            (0..8).map(|i| unit_triple(sub(p[N[i][0]], p[i]), sub(p[N[i][1]], p[i]), sub(p[N[i][2]], p[i]))).fold(f64::INFINITY, f64::min)
        }
        Shape::Tri | Shape::Quad => {
            let n = corners(s);
            // The normal that the element is taken to face: +z in a plane analysis, else the mean of its corners.
            let mut normal = [0., 0., 1.];
            if !plane {
                let mut sum = [0.; 3];
                for i in 0..n {
                    let c = cross(sub(p[(i + 1) % n], p[i]), sub(p[(i + n - 1) % n], p[i]));
                    (0..3).for_each(|k| sum[k] += c[k]);
                }
                let l = len(sum);
                if l == 0. {
                    return 0.;
                }
                normal = [sum[0] / l, sum[1] / l, sum[2] / l];
            }
            let least = (0..n)
                .map(|i| {
                    let (a, b) = (sub(p[(i + 1) % n], p[i]), sub(p[(i + n - 1) % n], p[i]));
                    let d = len(a) * len(b);
                    if d > 0. { dot(cross(a, b), normal) / d } else { 0. }
                })
                .fold(f64::INFINITY, f64::min);
            if s == Shape::Tri { least * 2. / 3f64.sqrt() } else { least }
        }
    }
}

struct Element {
    id: u64,
    scope: usize,
    kind: (Shape, usize, bool),
    nodes: Vec<u64>,
}

pub fn quality(text: &str, max_aspect: Option<f64>, min_jacobian: Option<f64>) -> Result<Job, String> {
    let mut nodes: HashMap<(usize, u64), V> = HashMap::new();
    let mut elements: Vec<Element> = vec![];
    let mut not_read: BTreeMap<String, usize> = BTreeMap::new();
    let mut scope = 0;
    let mut scopes = 0;
    #[derive(PartialEq)]
    enum At {
        Other,
        Node,
        Element,
    }
    let mut at = At::Other;
    let mut current: Option<(Shape, usize, bool)> = None;
    let mut pending: Vec<u64> = vec![];
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let ln = n + 1;
        if line.is_empty() || line.starts_with("**") {
            continue;
        }
        if let Some(k) = line.strip_prefix('*') {
            if !pending.is_empty() {
                return Err(format!("line {ln}: the element before this line has too few nodes."));
            }
            let parts: Vec<String> = k.split(',').map(|s| s.trim().to_uppercase()).collect();
            let option = |name: &str| parts.iter().skip(1).find_map(|p| p.split_once('=').filter(|x| x.0.trim() == name).map(|x| x.1.trim().to_string()));
            at = At::Other;
            match parts[0].as_str() {
                "NODE" => {
                    if option("SYSTEM").is_some_and(|s| s != "R") || option("INPUT").is_some() {
                        *not_read.entry("*NODE in another coordinate system or from another file".into()).or_default() += 1;
                    } else {
                        at = At::Node;
                    }
                }
                "ELEMENT" => {
                    let t = option("TYPE").ok_or_else(|| format!("line {ln}: *ELEMENT without TYPE."))?;
                    current = kind(&t);
                    if option("INPUT").is_some() || current.is_none() {
                        *not_read.entry(format!("elements of type {t}")).or_default() += 1;
                    } else {
                        at = At::Element;
                    }
                }
                "PART" | "INSTANCE" if parts[0] == "PART" => {
                    scopes += 1;
                    scope = scopes;
                }
                "END PART" => scope = 0,
                "INCLUDE" | "NGEN" | "NFILL" | "ELGEN" | "ELCOPY" | "NCOPY" | "NMAP" | "SYSTEM" | "TRANSFORM" => {
                    // A TRANSFORM turns the directions of a node's loads only; the others make or move mesh.
                    if parts[0] != "TRANSFORM" {
                        *not_read.entry(format!("*{}", parts[0])).or_default() += 1;
                    }
                }
                _ => {}
            }
            continue;
        }
        match at {
            At::Node => {
                let f: Vec<&str> = line.split(',').map(str::trim).collect();
                let id: u64 = f[0].parse().map_err(|_| format!("line {ln}: \"{}\" is not a node number.", f[0]))?;
                if f.len() < 3 {
                    return Err(format!("line {ln}: a node needs a number and two or three places."));
                }
                let mut p = [0.; 3];
                for (i, v) in f[1..].iter().take(3).enumerate() {
                    if !v.is_empty() {
                        p[i] = v.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("line {ln}: \"{v}\" is not a number."))?;
                    }
                }
                if nodes.insert((scope, id), p).is_some() {
                    return Err(format!("line {ln}: node {id} is there twice."));
                }
            }
            At::Element => {
                let Some(k) = current else { continue };
                for v in line.split(',').map(str::trim).filter(|v| !v.is_empty()) {
                    pending.push(v.parse().map_err(|_| format!("line {ln}: \"{v}\" is not a whole number."))?);
                }
                if pending.len() > k.1 + 1 {
                    return Err(format!("line {ln}: the element has more than {} nodes.", k.1));
                }
                if pending.len() == k.1 + 1 {
                    let mut v = std::mem::take(&mut pending);
                    let id = v.remove(0);
                    elements.push(Element { id, scope, kind: k, nodes: v });
                } else if !line.ends_with(',') {
                    return Err(format!("line {ln}: the element has fewer than {} nodes and the line does not go on.", k.1));
                }
            }
            At::Other => {}
        }
    }
    if !pending.is_empty() {
        return Err("the file ends inside an element: it may be cut.".into());
    }
    if elements.is_empty() {
        return Err("no element of a type that is read was found.".into());
    }
    let mut worst_j = (f64::INFINITY, 0u64);
    let mut worst_a = (0.0f64, 0u64);
    let (mut inside_out, mut poor_j, mut poor_a, mut bad_mid) = (vec![], vec![], vec![], vec![]);
    let mut used: HashMap<(usize, u64), ()> = HashMap::new();
    for e in &elements {
        let p: Vec<V> = e.nodes.iter().map(|i| nodes.get(&(e.scope, *i)).copied().ok_or_else(|| format!("element {} uses node {i}, which is not listed.", e.id))).collect::<Result<_, _>>()?;
        e.nodes.iter().for_each(|i| _ = used.insert((e.scope, *i), ()));
        let shape = e.kind.0;
        let c = &p[..corners(shape)];
        let lengths: Vec<f64> = edges(shape).iter().map(|&(a, b)| len(sub(c[a], c[b]))).collect();
        let (lo, hi) = lengths.iter().fold((f64::INFINITY, 0.0f64), |a, &l| (a.0.min(l), a.1.max(l)));
        let aspect = if lo > 0. { hi / lo } else { f64::INFINITY };
        let jac = jacobian(shape, c, e.kind.2);
        if aspect > worst_a.0 {
            worst_a = (aspect, e.id);
        }
        if jac < worst_j.0 {
            worst_j = (jac, e.id);
        }
        if jac <= 1e-9 {
            inside_out.push(e.id);
        } else if min_jacobian.is_some_and(|m| jac < m) {
            poor_j.push(e.id);
        }
        if max_aspect.is_some_and(|m| aspect > m) || !aspect.is_finite() {
            poor_a.push(e.id);
        }
        if p.len() > c.len() {
            // A mid-side node away from the middle of its edge bends the element; at a quarter it is a crack tip.
            for (k, &(a, b)) in mid_edges(shape).iter().enumerate() {
                let m = p[c.len() + k];
                let mid = [(c[a][0] + c[b][0]) / 2., (c[a][1] + c[b][1]) / 2., (c[a][2] + c[b][2]) / 2.];
                if len(sub(m, mid)) > 0.2 * len(sub(c[a], c[b])) {
                    bad_mid.push(e.id);
                    break;
                }
            }
        }
    }
    // Nodes of the same part that stand on each other and are both used: the elements are not joined there.
    let mut places: Vec<(usize, V, u64)> = used.keys().map(|k| (k.0, nodes[k], k.1)).collect();
    places.sort_by(|a, b| a.0.cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
    let extent = places.iter().flat_map(|p| p.1).fold(0.0f64, |a, v| a.max(v.abs()));
    let tol = 1e-7 * extent.max(1e-9);
    let mut unmerged = vec![];
    for i in 0..places.len() {
        let mut k = i + 1;
        while k < places.len() && places[k].0 == places[i].0 && places[k].1[0] - places[i].1[0] <= tol {
            if len(sub(places[k].1, places[i].1)) <= tol {
                unmerged.push((places[i].2.min(places[k].2), places[i].2.max(places[k].2)));
            }
            k += 1;
        }
    }
    let mut j = Job::new("Mesh quality");
    j.value("elements judged", elements.len() as f64, "");
    j.value("nodes used", used.len() as f64, "");
    j.value("least scaled Jacobian", worst_j.0, "");
    j.value("at element", worst_j.1 as f64, "");
    j.value("greatest edge ratio", worst_a.0, "");
    j.value("at element ", worst_a.1 as f64, "");
    let ids = |v: &[u64]| v.iter().take(8).map(u64::to_string).collect::<Vec<_>>().join(", ") + if v.len() > 8 { " and more" } else { "" };
    let mut all = |name: &str, bad: &[u64], limit: Option<String>, what: &str| match (bad.is_empty(), limit) {
        (false, _) => j.checks.push(fail(name, format!("{} element(s) {what}: {}", bad.len(), ids(bad)))),
        (true, Some(l)) => j.checks.push(pass(name, format!("every element judged {l}"))),
        (true, None) => j.checks.push(Check::not_checked(name, "no limit was typed.")),
    };
    all("no element is flat or inside out", &inside_out, Some("has a volume or area the right way round at its corners".into()), "are flat or inside out");
    all("scaled Jacobian", &poor_j, min_jacobian.map(|m| format!("is at least {}", number(m))), "are below the limit");
    all("edge ratio", &poor_a, max_aspect.map(|m| format!("is at most {}", number(m))), "are above the limit");
    if elements.iter().any(|e| e.nodes.len() > corners(e.kind.0)) {
        all("mid-side nodes", &bad_mid, Some("has them within a fifth of the edge from the middle".into()), "have a mid-side node far from the middle of its edge");
    }
    if unmerged.is_empty() {
        j.checks.push(pass("no doubled nodes", "no two nodes in use stand on each other"));
    } else {
        let t: Vec<String> = unmerged.iter().take(6).map(|p| format!("{} and {}", p.0, p.1)).collect();
        j.checks.push(fail("no doubled nodes", format!("{} pair(s) stand on each other, so the elements are not joined there (unless it is a contact or a crack): {}", unmerged.len(), t.join(", "))));
    }
    for (what, n) in &not_read {
        j.checks.push(Check::not_checked(what.to_string(), format!("{n} block(s) not read, so that part of the mesh is not judged.")));
    }
    j.notes.push("Judged at the corners: the inside of curved second order elements is not. Good shape does not say the mesh is fine enough: that is what mesh converge is for.".into());
    Ok(j)
}

/// The observed order and the extrapolated value of three results, finest first, with sizes finest first.
fn richardson(h: [f64; 3], f: [f64; 3]) -> Result<(f64, f64, f64), &'static str> {
    let (r21, r32) = (h[1] / h[0], h[2] / h[1]);
    let (e32, e21) = (f[2] - f[1], f[1] - f[0]);
    if e21 == 0. || e32 == 0. {
        return Err("two of the three results are the same, so no rate can be told. Use meshes that differ more, or more digits.");
    }
    let s = (e32 / e21).signum();
    if s < 0. {
        return Err("the results go up and down with refinement, so no rate can be told. Refine further.");
    }
    // Solve  ln|e32/e21| = p ln r21 + ln((r32^p - 1)/(r21^p - 1))  for p, by bisection.
    let g = |p: f64| ((r21.powf(p)) * (r32.powf(p) - 1.) / (r21.powf(p) - 1.)).ln() - (e32 / e21).abs().ln();
    let (mut lo, mut hi) = (1e-6, 20.);
    if g(lo) > 0. {
        return Err("diverges");
    }
    if g(hi) < 0. {
        return Err("the rate comes out above 20, which no element gives. The coarse mesh is likely far from the answer: refine all three.");
    }
    for _ in 0..200 {
        let m = (lo + hi) / 2.;
        if g(m) < 0. { lo = m } else { hi = m }
    }
    let p = (lo + hi) / 2.;
    let rp = r21.powf(p);
    let ext = (rp * f[0] - f[1]) / (rp - 1.);
    Ok((p, ext, rp))
}

pub fn converge(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "convergence")?);
    let limit = b.once("gci limit")?.map(|g| verdict::percent("gci limit", g.0, &g.1).and_then(|v| if v > 0. { Ok(v) } else { Err(format!("line {}: the limit has to be above 0 percent.", g.0)) })).transpose()?;
    let what = b.once("quantity")?.map_or("result".to_string(), |g| g.1);
    let mut pts: Vec<(f64, f64)> = vec![];
    for g in b.many("mesh") {
        let s = segs(&g.1);
        if s.len() != 2 {
            return Err(format!("line {}: a mesh is ELEMENT SIZE; RESULT, both plain numbers in one unit each.", g.0));
        }
        let h = field::bare("element size", g.0, s[0])?;
        if h <= 0. {
            return Err(format!("line {}: an element size is above 0.", g.0));
        }
        pts.push((h, field::bare("result", g.0, s[1])?));
    }
    b.finish("gci limit, quantity, mesh")?;
    pts.sort_by(|a, c| a.0.total_cmp(&c.0));
    if pts.len() < 3 {
        return Err("three meshes or more are needed: with two, no rate can be told.".into());
    }
    let pts = &pts[..3];
    let h = [pts[0].0, pts[1].0, pts[2].0];
    let f = [pts[0].1, pts[1].1, pts[2].1];
    let mut j = Job::new(format!("Mesh convergence of {what}"));
    if h[1] / h[0] < 1.3 || h[2] / h[1] < 1.3 {
        j.checks.push(Check::not_checked("converged", "the element sizes are less than 1.3 times apart, so their difference may be noise."));
        return Ok(j);
    }
    match richardson(h, f) {
        Err("diverges") => j.checks.push(fail("converged", format!("the change grows or does not shrink as the mesh is refined ({} then {}), as at a sharp corner or a point load", number(f[1] - f[2]), number(f[0] - f[1])))),
        Err(e) => j.checks.push(Check::not_checked("converged", e)),
        Ok((p, ext, rp)) => {
            j.value("observed order", p, "");
            j.value("extrapolated value", ext, "");
            if f[0] == 0. {
                j.checks.push(Check::not_checked("converged", "the finest result is 0, so no relative index can be told."));
                return Ok(j);
            }
            let gci = 1.25 * ((f[0] - f[1]) / f[0]).abs() / (rp - 1.) * 100.;
            j.value("grid convergence index of the finest", gci, "percent");
            if p > 5. {
                j.checks.push(Check::not_checked("converged", format!("the observed order {} is above 5, so the meshes are not yet in the range where the extrapolation holds.", number(p))));
            } else {
                match limit {
                    Some(l) => j.at_most("converged", gci, Some(l), "percent"),
                    None => j.checks.push(Check::not_checked("converged", "no gci limit was typed.")),
                }
            }
        }
    }
    j.notes.push("The three finest meshes are used. The index says how far the result of the finest one may be from the value of an endlessly fine mesh of the same model; it says nothing about whether the model is right.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<(String, String, i32), String> {
        let Some(what) = argv.first() else { return Err(USAGE.into()) };
        match what.as_str() {
            "quality" => {
                let a = verdict::parse_args(&argv[1..], USAGE, &["--max-aspect", "--min-jacobian"])?;
                let aspect = a.number("--max-aspect")?;
                let jac = a.number("--min-jacobian")?;
                if aspect.is_some_and(|v| v < 1.) || jac.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                    return Err("an edge ratio limit is at least 1, and a Jacobian limit lies from 0 to 1.".into());
                }
                Ok(quality(&verdict::read_file(&a.file)?, aspect, jac).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
            }
            "converge" => {
                let a = verdict::parse_args(&argv[1..], USAGE, &[])?;
                Ok(converge(&verdict::read_file(&a.file)?).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
            }
            _ => Err(USAGE.into()),
        }
    };
    done().unwrap_or_else(verdict::bad)
}
