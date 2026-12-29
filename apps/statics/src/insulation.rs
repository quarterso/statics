//! Row 218: the thickness of an insulation that keeps the structure behind it under its limit through a heat pulse.
//!
//! Heat flows through the insulation alone (one direction, constant properties) into a structure that has one temperature and loses
//! nothing. The outside has the temperature that you type over time, or a gas has it and a film coefficient stands between.
//! Cells of equal width, implicit steps in time. Each answer is worked on two grids, the second with half the width and a quarter of the
//! step; the change between them is counted against a PASS.

use quarter_units::{number, Kind};

use crate::field::{self, pos, qty, Book};
use crate::heat::{c, temperature};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics insulation 1";
pub const END: &str = "end of the insulation";
/// J/(kg K).
const HEAT_CAPACITY: Kind = Kind([0, 2, -2, -1, 0]);
const KNOWN: &str = "title, conductivity, density, heat capacity, thickness, structure thickness, structure density, structure heat capacity, start temperature, outside, film coefficient, watch until, structure limit, insulation limit, property source";

pub struct Wall {
    pub k: f64,
    /// Density times heat capacity.
    pub rc: f64,
    /// Heat capacity of the structure for each area.
    pub back: f64,
    pub film: Option<f64>,
    pub start: f64,
    pub outside: Vec<(f64, f64)>,
    pub until: f64,
}

/// The greatest temperature of the structure and of the insulation, and the hottest place there is at the end.
#[derive(Clone, Copy)]
pub struct Heat {
    pub structure: f64,
    pub face: f64,
    /// No later temperature of the structure is over this one, as long as the outside stays as it is at the end.
    pub ahead: f64,
}

impl Wall {
    fn out(&self, t: f64) -> f64 {
        let p = &self.outside;
        match p.windows(2).find(|w| t <= w[1].0) {
            Some(w) => w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0),
            None => p[p.len() - 1].1,
        }
    }

    pub fn grid(&self, thick: f64, cells: usize, steps: usize) -> Heat {
        let (dx, dt) = (thick / cells as f64, self.until / steps as f64);
        let (between, half) = (self.k / dx, 2. * self.k / dx);
        let front = self.film.map_or(half, |h| 1. / (1. / h + 1. / half));
        // The unknowns are the cells and then the structure.
        let n = cells + 1;
        let cap = |i: usize| (if i == cells { self.back } else { self.rc * dx }) / dt;
        let link = |i: usize| if i + 1 == cells { half } else { between };
        let mut t = vec![self.start; n];
        // With no film the outside of the insulation has the typed temperature, whose peak can fall between two steps.
        let peak = if self.film.is_none() { self.outside.iter().fold(self.start, |m, p| m.max(p.1)) } else { self.start };
        let mut h = Heat { structure: self.start, face: peak, ahead: self.start };
        let (mut up, mut rhs) = (vec![0.; n], vec![0.; n]);
        for s in 1..=steps {
            let hot = self.out(s as f64 * dt);
            for i in 0..n {
                let left = if i == 0 { front } else { link(i - 1) };
                let right = if i == cells { 0. } else { link(i) };
                let from = if i == 0 { 0. } else { left };
                let mut d = cap(i) + left + right;
                let mut r = cap(i) * t[i] + if i == 0 { front * hot } else { 0. };
                if i > 0 {
                    d -= from * up[i - 1];
                    r += from * rhs[i - 1];
                }
                up[i] = right / d;
                rhs[i] = r / d;
            }
            t[cells] = rhs[cells];
            for i in (0..cells).rev() {
                t[i] = rhs[i] + up[i] * t[i + 1];
            }
            h.structure = h.structure.max(t[cells]);
            h.face = h.face.max(t[0] + front * (hot - t[0]) / half);
        }
        h.ahead = t.iter().fold(self.out(self.until), |m, x| m.max(*x));
        h
    }

    /// The answer of the finer grid, and how far the structure and the outside of the insulation moved from the coarser one.
    pub fn work(&self, thick: f64) -> (Heat, f64, f64) {
        let (a, b) = (self.grid(thick, 20, 500), self.grid(thick, 40, 2000));
        (b, (b.structure - a.structure).abs(), (b.face - a.face).abs())
    }
}

/// Heat that is still outside or in the insulation at the end can take the structure over its limit later.
fn open(h: &Heat, limit: f64) -> bool {
    h.ahead > limit && h.ahead > h.structure
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "insulation")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let k = need_pos(&mut b, "conductivity", Kind::CONDUCTIVITY)?;
    let rc = need_pos(&mut b, "density", Kind::DENSITY)? * need_pos(&mut b, "heat capacity", HEAT_CAPACITY)?;
    let thick = need_pos(&mut b, "thickness", Kind::LENGTH)?;
    let back = need_pos(&mut b, "structure thickness", Kind::LENGTH)? * need_pos(&mut b, "structure density", Kind::DENSITY)? * need_pos(&mut b, "structure heat capacity", HEAT_CAPACITY)?;
    let mut warm = |key: &str| -> Result<f64, String> {
        let g = b.need(key, "Write it with K, C or F.")?;
        temperature(&g.1, None).map_err(|e| format!("line {}: {key}: {e}", g.0))
    };
    let (start, limit, own) = (warm("start temperature")?, warm("structure limit")?, warm("insulation limit")?);
    let source = b.need("property source", "Name where the properties are from, and at which temperature.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the property source is empty or names nothing.", source.0));
    }
    let mut outside: Vec<(f64, f64)> = vec![];
    for g in b.many("outside") {
        let Some((t, v)) = g.1.split_once(',') else { return Err(format!("line {}: outside is a time, a comma, and a temperature, as in 60 s, 600 C.", g.0)) };
        let t = qty("time", &(g.0, t.trim().to_string()), Kind::TIME)?;
        let v = temperature(v, None).map_err(|e| format!("line {}: outside: {e}", g.0))?;
        if outside.last().map_or(t != 0., |l| t <= l.0) {
            return Err(format!("line {}: the times begin at 0 s and go up.", g.0));
        }
        outside.push((t, v));
    }
    if outside.len() < 2 {
        return Err("two lines \"outside\" or more are needed: a time, a comma, and a temperature.".into());
    }
    let film = opt_pos(&mut b, "film coefficient", Kind::TRANSFER)?;
    let g = b.need("watch until", "How long the structure is watched: the heat goes on inward after the pulse.")?;
    let until = pos("watch until", &g, Kind::TIME)?;
    b.finish(KNOWN)?;
    if until < outside[outside.len() - 1].0 {
        return Err(format!("line {}: the watch ends before the last outside temperature.", g.0));
    }
    if outside.windows(2).any(|w| w[1].0 - w[0].0 < until / 100.) {
        return Err("two outside times are nearer than a hundredth of the watch, which the steps in time do not follow. Watch for less time.".into());
    }
    let w = Wall { k, rc, back, film, start, outside, until };
    let mut j = Job::new(format!("Insulation through a heat pulse {title}"));
    let (h, off, skin) = w.work(thick);
    j.value("structure, greatest temperature", c(h.structure), "C");
    j.value("change between the two grids", off, "K");
    j.value("insulation, greatest temperature", c(h.face), "C");
    let name = "structure under its limit";
    let detail = format!("{} C and {} K for the grid, limit {} C", number(c(h.structure)), number(off), number(c(limit)));
    j.checks.push(if h.structure - off > limit {
        Check::with_margin(name, limit - h.structure, 1., "K", detail)
    } else if h.structure + off > limit {
        Check::not_checked(name, format!("{detail}: nearer to the limit than the calculation is sure of."))
    } else if open(&h, limit) {
        Check::not_checked(name, format!("{detail}: at the end there is still {} C outside or in the insulation, so the structure can go over its limit later. Watch for longer.", number(c(h.ahead))))
    } else {
        Check::with_margin(name, limit - h.structure - off, 1., "K", detail)
    });
    j.at_most("insulation under its limit", c(h.face + skin), Some(c(own)), "C");
    if h.ahead > own {
        crate::hold::no_pass(&mut j, "insulation under its limit", "At the end the gas outside is still over the limit. Watch for longer.");
    }
    // More insulation means a cooler structure.
    let holds = |t: f64| { let (h, off, _) = w.work(t); h.structure + off <= limit };
    if start < limit {
        let (mut lo, mut hi) = (thick / 20., thick * 20.);
        if holds(lo) {
            let later = if open(&w.work(lo).0, limit) { " up to the end of the watch, and there is still heat then that can take it over" } else { "" };
            j.notes.push(format!("Even {} mm keep the structure under its limit{later}.", number(lo * 1e3)));
        } else if !holds(hi) {
            j.notes.push(format!("Even {} mm do not keep the structure under its limit.", number(hi * 1e3)));
        } else {
            for _ in 0..24 {
                let m = (lo * hi).sqrt();
                if holds(m) { hi = m } else { lo = m }
            }
            if open(&w.work(hi).0, limit) {
                j.notes.push("The least thickness is not given: at it there is still heat at the end of the watch that can take the structure over its limit.".into());
            } else {
                j.value("least thickness", hi * 1e3, "mm");
            }
        }
    }
    j.notes.push(format!("Properties typed from: {}. They are constant here: take them at the hottest, where most insulations conduct best.", source.1));
    j.notes.push("The structure loses no heat behind, which is on the safe side. Heat past the edges, through fasteners and gaps, charring, moisture, and radiation from the outside are not in this calculation.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("insulation", argv, run)
}
