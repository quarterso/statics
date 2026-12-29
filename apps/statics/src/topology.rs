//! Row 16: where a flat part needs its material, from its loads and limits: `statics topology FILE.topology [--svg OUT.svg] [--json]`.
//!
//! ```text
//! statics topology 1
//! cells = 60 20                       along x and y
//! cell size = 1 mm
//! thickness = 5 mm
//! E = 70 GPa
//! nu = 0.3
//! fix = 0 0 to 0 20: x                the corners of cells from one place to another, in cells: which ways they are held
//! fix = 60 0 to 60 0: y
//! load = 0 20 to 0 20: 0 -100 N       along x and y, over all the corners in that place together
//! empty = 10 5 to 20 15               no material here; `solid` keeps it
//! keep = 50 percent                   or: most deflection = 0.2 mm, and the least material that holds it is looked for
//! member = 1.5                        the width of the filter, in cells: bars thinner than this do not come
//! end of the topology
//! ```
//! Plane stress, one load case. Each cell is between empty and full, and cells in between are made weak for their weight (power 3), so that most end at one side: the method of
//! Bendsoe and Sigmund, as in the well-known programs of 99 and 88 lines. The answer is a proposal: draw the part from it, and check that part.

use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::hold::ratio_in;
use crate::job::{need_pos, opt_pos, q, Job};
use crate::shop::{fail, pass, write_new};
use crate::solidmesh::Sparse;
use crate::verdict::{self, bad, parse_args, Check};

pub const HEADER: &str = "statics topology 1";
pub const END: &str = "end of the topology";
const USAGE: &str = "usage: statics topology FILE.topology [--svg OUT.svg] [--json]";
const KNOWN: &str = "title, cells, cell size, thickness, E, nu, fix, load, empty, solid, keep, most deflection, member";
const POWER: f64 = 3.;
/// An empty cell keeps this much of its stiffness, so that the sums hold.
const NOTHING: f64 = 1e-9;

struct Task {
    nx: usize,
    ny: usize,
    /// Stiffness of one full cell, 8 by 8.
    cell: [[f64; 8]; 8],
    hold: Vec<bool>,
    load: Vec<f64>,
    /// None is free, or it is always empty or always full.
    set: Vec<Option<bool>>,
    reach: f64,
}

struct Shape {
    full: Vec<f64>,
    moves: Vec<f64>,
    /// Force times way, in N mm.
    work: f64,
    rounds: usize,
}

/// A square cell in plane stress, its corners at the lower left, lower right, upper right and upper left.
fn cell(e: f64, nu: f64, t: f64) -> [[f64; 8]; 8] {
    let k = [0.5 - nu / 6., 0.125 + nu / 8., -0.25 - nu / 12., -0.125 + 3. * nu / 8., -0.25 + nu / 12., -0.125 - nu / 8., nu / 6., 0.125 - 3. * nu / 8.];
    const AT: [[usize; 8]; 8] = [[0, 1, 2, 3, 4, 5, 6, 7], [1, 0, 7, 6, 5, 4, 3, 2], [2, 7, 0, 5, 6, 3, 4, 1], [3, 6, 5, 0, 7, 2, 1, 4], [4, 5, 6, 7, 0, 1, 2, 3], [5, 4, 3, 2, 1, 0, 7, 6], [6, 3, 4, 1, 2, 7, 0, 5], [7, 2, 1, 4, 3, 6, 5, 0]];
    AT.map(|r| r.map(|i| k[i] * e * t / (1. - nu * nu)))
}

impl Task {
    fn node(&self, x: usize, y: usize) -> usize {
        x * (self.ny + 1) + y
    }
    fn unknowns(&self, c: usize) -> [usize; 8] {
        let (x, y) = (c / self.ny, c % self.ny);
        let n = [self.node(x, y), self.node(x + 1, y), self.node(x + 1, y + 1), self.node(x, y + 1)];
        [2 * n[0], 2 * n[0] + 1, 2 * n[1], 2 * n[1] + 1, 2 * n[2], 2 * n[2] + 1, 2 * n[3], 2 * n[3] + 1]
    }
    fn solve(&self, full: &[f64], first: Option<&[f64]>) -> Result<Vec<f64>, String> {
        let parts: Vec<(Vec<usize>, Vec<f64>)> = full.iter().enumerate().map(|(c, r)| {
            let s = NOTHING + r.powf(POWER) * (1. - NOTHING);
            (self.unknowns(c).to_vec(), self.cell.iter().flatten().map(|k| k * s).collect())
        }).collect();
        Sparse::of(self.load.len(), &parts).solve(&self.load, &self.hold, first, 1e-8)
    }
    /// The strain energy of a cell, twice, as if it were full.
    fn energy(&self, c: usize, u: &[f64]) -> f64 {
        let v = self.unknowns(c).map(|d| u[d]);
        (0..8).map(|i| v[i] * (0..8).map(|j| self.cell[i][j] * v[j]).sum::<f64>()).sum()
    }

    fn shape(&self, keep: f64) -> Result<Shape, String> {
        let n = self.nx * self.ny;
        let want = keep * n as f64;
        let sure = self.set.iter().filter(|s| **s == Some(true)).count() as f64;
        let open = self.set.iter().filter(|s| s.is_none()).count() as f64;
        if want < sure || want > sure + open {
            return Err(format!("{} percent cannot be kept: with the cells that are set it is from {} to {} percent.", number(keep * 100.), number(sure / n as f64 * 100.), number((sure + open) / n as f64 * 100.)));
        }
        // The cells around each, with their weight in the filter.
        let r = self.reach.ceil() as i64;
        let near: Vec<Vec<(usize, f64)>> = (0..n).map(|c| {
            let (x, y) = ((c / self.ny) as i64, (c % self.ny) as i64);
            let mut l = vec![];
            for i in (x - r).max(0)..=(x + r).min(self.nx as i64 - 1) {
                for k in (y - r).max(0)..=(y + r).min(self.ny as i64 - 1) {
                    let w = self.reach - (((i - x).pow(2) + (k - y).pow(2)) as f64).sqrt();
                    if w > 0. {
                        l.push((i as usize * self.ny + k as usize, w));
                    }
                }
            }
            l
        }).collect();
        let start = if open > 0. { (want - sure) / open } else { 0. };
        let mut full: Vec<f64> = self.set.iter().map(|s| match s { Some(true) => 1., Some(false) => 0., None => start }).collect();
        let mut u: Option<Vec<f64>> = None;
        for round in 1..=200 {
            let now = self.solve(&full, u.as_deref())?;
            let gain: Vec<f64> = (0..n).map(|c| POWER * (1. - NOTHING) * full[c].powf(POWER - 1.) * self.energy(c, &now)).collect();
            let smooth: Vec<f64> = (0..n).map(|c| near[c].iter().map(|(o, w)| w * full[*o] * gain[*o]).sum::<f64>() / near[c].iter().map(|o| o.1).sum::<f64>() / full[c].max(1e-3)).collect();
            // More where it helps most, at one price for all, found so that the sum is kept.
            let (mut lo, mut hi) = (0., 1e9 * smooth.iter().fold(1e-300, |m: f64, v| m.max(*v)));
            let mut next = full.clone();
            while (hi - lo) / (hi + lo) > 1e-6 && hi > 1e-300 {
                let price = (lo + hi) / 2.;
                for c in (0..n).filter(|c| self.set[*c].is_none()) {
                    next[c] = (full[c] * (smooth[c] / price).sqrt()).min(full[c] + 0.2).min(1.).max(full[c] - 0.2).max(0.);
                }
                if next.iter().sum::<f64>() > want { lo = price } else { hi = price }
            }
            let step = next.iter().zip(&full).map(|(a, b)| (a - b).abs()).fold(0., f64::max);
            full = next;
            u = Some(now);
            if step <= 0.01 || round == 200 {
                // The numbers belong to the shape that is given, and not to the one before.
                let moves = self.solve(&full, u.as_deref())?;
                let work = moves.iter().zip(&self.load).map(|(u, f)| u * f).sum();
                return Ok(Shape { full, moves, work, rounds: round });
            }
        }
        Err("the shape did not come to rest.".into())
    }

    /// The largest way of a corner that carries a load, along that load.
    fn moved(&self, s: &Shape) -> f64 {
        (0..self.load.len() / 2).filter_map(|n| {
            let (f, u) = ([self.load[2 * n], self.load[2 * n + 1]], [s.moves[2 * n], s.moves[2 * n + 1]]);
            let l = f[0].hypot(f[1]);
            (l > 0.).then(|| (f[0] * u[0] + f[1] * u[1]) / l)
        }).fold(0., f64::max)
    }
}

/// "0 0 to 0 20" in corners of cells.
fn place(g: &Got, s: &str, nx: usize, ny: usize) -> Result<[usize; 4], String> {
    let wrong = || format!("line {}: a place is X Y to X Y, whole numbers inside of 0 0 to {nx} {ny}.", g.0);
    let (a, b) = s.split_once(" to ").ok_or_else(wrong)?;
    let v: Vec<usize> = a.split_whitespace().chain(b.split_whitespace()).map(|n| n.parse().map_err(|_| wrong())).collect::<Result<_, _>>()?;
    let [x, y, p, r] = v[..] else { return Err(wrong()) };
    if x > p || y > r || p > nx || r > ny { Err(wrong()) } else { Ok([x, y, p, r]) }
}

pub fn run(text: &str) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, HEADER, END, "topology")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("cells", "How many along x and y.")?;
    let v: Vec<f64> = g.1.split_whitespace().map(|n| bare("cells", g.0, n)).collect::<Result<_, _>>()?;
    let [nx, ny] = v[..] else { return Err(format!("line {}: cells are two whole numbers.", g.0)) };
    if [nx, ny].iter().any(|n| n.fract() != 0. || *n < 2.) || nx * ny > 40_000. {
        return Err(format!("line {}: cells are two whole numbers of 2 or more, and 40000 cells at most.", g.0));
    }
    let (nx, ny) = (nx as usize, ny as usize);
    let size = need_pos(&mut b, "cell size", Kind::LENGTH)? * 1e3;
    let thick = need_pos(&mut b, "thickness", Kind::LENGTH)? * 1e3;
    let e = need_pos(&mut b, "e", Kind::PRESSURE)? / 1e6;
    let nu = ratio_in("nu", &b.need("nu", "Poisson's ratio, as in 0.3.")?, 0., 0.49)?;
    let corners = (nx + 1) * (ny + 1);
    let mut t = Task { nx, ny, cell: cell(e, nu, thick), hold: vec![false; 2 * corners], load: vec![0.; 2 * corners], set: vec![None; nx * ny], reach: b.once("member")?.map_or(Ok(1.5), |g| bare("member", g.0, &g.1))? };
    if !(1. ..=20.).contains(&t.reach) {
        return Err("the member is from 1 to 20 cells.".into());
    }
    let split = |g: &Got| -> Result<([usize; 4], String), String> {
        let (p, w) = g.1.split_once(':').ok_or_else(|| format!("line {}: write a place, a colon, and what is there.", g.0))?;
        Ok((place(g, p, nx, ny)?, w.trim().to_string()))
    };
    for g in b.many("fix") {
        let ([x, y, p, r], w) = split(&g)?;
        if w.is_empty() {
            return Err(format!("line {}: the fix says no way that is held: x y.", g.0));
        }
        for a in w.split_whitespace() {
            let k = ["x", "y"].iter().position(|k| *k == a).ok_or_else(|| format!("line {}: the ways are x and y, not \"{a}\".", g.0))?;
            for i in x..=p {
                for j in y..=r {
                    let n = t.node(i, j);
                    t.hold[2 * n + k] = true;
                }
            }
        }
    }
    for g in b.many("load") {
        let ([x, y, p, r], w) = split(&g)?;
        let bad = || format!("line {}: a load is two numbers and a unit, as in 0 -100 N.", g.0);
        let (f, unit) = w.rsplit_once(' ').ok_or_else(bad)?;
        let one = q("load", g.0, &format!("1 {unit}"), Kind::FORCE)?;
        let f: Vec<f64> = f.split_whitespace().map(|n| bare("load", g.0, n)).collect::<Result<_, _>>()?;
        let [fx, fy] = f[..] else { return Err(bad()) };
        let many = ((p - x + 1) * (r - y + 1)) as f64;
        for i in x..=p {
            for j in y..=r {
                let n = t.node(i, j);
                t.load[2 * n] += fx * one / many;
                t.load[2 * n + 1] += fy * one / many;
            }
        }
    }
    if !t.hold.contains(&true) || t.load.iter().zip(&t.hold).all(|(f, h)| *f == 0. || *h) {
        return Err("a fix and a load that is not on it are needed.".into());
    }
    for (key, full) in [("empty", false), ("solid", true)] {
        for g in b.many(key) {
            let [x, y, p, r] = place(&g, &g.1, nx, ny)?;
            for i in x..p {
                for j in y..r {
                    t.set[i * ny + j] = Some(full);
                }
            }
        }
    }
    let keep = b.once("keep")?.map(|g| verdict::percent("keep", g.0, &g.1).map(|p| p / 100.)).transpose()?;
    let most = opt_pos(&mut b, "most deflection", Kind::LENGTH)?.map(|v| v * 1e3);
    b.finish(KNOWN)?;
    if keep.is_some_and(|k| !(k > 0. && k <= 1.)) {
        return Err("keep is more than 0 and up to 100 percent.".into());
    }
    let mut j = Job::new(format!("Topology {title}").trim_end().to_string());
    let name = "deflection at the load";
    let (shape, share) = match (keep, most) {
        (Some(k), _) => {
            let s = t.shape(k)?;
            j.at_most(name, t.moved(&s), most, "mm");
            (s, k)
        }
        (None, None) => return Err("enter keep, or most deflection.".into()),
        (None, Some(most)) => {
            // The least material that holds the limit: from the whole part down, by halves.
            let free = t.set.iter().filter(|s| **s != Some(false)).count() as f64 / (nx * ny) as f64;
            let whole = t.shape(free)?;
            if t.moved(&whole) > most {
                j.checks.push(fail(name, format!("{} mm with all of the material, over {} mm. Make the part thicker or the space larger.", number(t.moved(&whole)), number(most))));
                (whole, free)
            } else {
                let sure = t.set.iter().filter(|s| **s == Some(true)).count() as f64 / (nx * ny) as f64;
                let (mut no, mut ok, mut best) = (sure.max(0.02), free, whole);
                while ok - no > 0.01 {
                    let mid = (no + ok) / 2.;
                    let s = t.shape(mid)?;
                    if t.moved(&s) <= most { (ok, best) = (mid, s) } else { no = mid }
                }
                j.checks.push(pass(name, format!("{} mm against {} mm, with {} percent of the material, the least to one percent", number(t.moved(&best)), number(most), number(ok * 100.))));
                (best, ok)
            }
        }
    };
    let even = t.solve(&t.set.iter().map(|s| match s { Some(true) => 1., Some(false) => 0., None => share }).collect::<Vec<_>>(), None)?;
    let even: f64 = even.iter().zip(&t.load).map(|(u, f)| u * f).sum();
    j.value("material kept", share * 100., "percent");
    j.value("volume", share * (nx * ny) as f64 * size * size * thick, "mm³");
    j.value(name, t.moved(&shape), "mm");
    j.value("load times its way", shape.work, "N mm");
    j.value("the same with the material spread evenly", even, "N mm");
    j.value("rounds", shape.rounds as f64, "");
    // Cells that are neither empty nor full tell nothing that can be made.
    let grey = shape.full.iter().map(|r| 4. * r * (1. - r)).sum::<f64>() / (nx * ny) as f64 * 100.;
    j.value("cells in between", grey, "percent");
    j.checks.push(if shape.rounds >= 200 { Check::not_checked("the shape has come to rest", "it still changed after 200 rounds.") } else { pass("the shape has come to rest", format!("after {} rounds", shape.rounds)) });
    for y in (0..ny).rev() {
        j.lines.push((0..nx).map(|x| match shape.full[x * ny + y] { r if r > 0.75 => '#', r if r > 0.4 => '+', r if r > 0.1 => '.', _ => ' ' }).collect());
    }
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {nx} {ny}\" shape-rendering=\"crispEdges\">\n", nx as f64 * size, ny as f64 * size);
    for (c, r) in shape.full.iter().enumerate().filter(|c| *c.1 > 0.1) {
        svg += &format!("<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\" fill=\"#1c3f66\" fill-opacity=\"{:.2}\"/>\n", c / ny, ny - 1 - c % ny, r);
    }
    svg += "</svg>\n";
    j.notes.push("A proposal for a flat part under one load case. Stress, buckling of thin bars, other loads and how it is made are not looked at: draw the part from it and check that part, for instance with `statics fe`.".into());
    Ok((j, svg))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--svg"])?;
        let (j, svg) = run(&verdict::read_file(&a.file)?).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--svg") {
            write_new(Path::new(to), svg.as_bytes())?;
        }
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(bad)
}
