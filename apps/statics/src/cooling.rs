//! Row 82: the parts of a liquid cooling loop sized together: hose, cooler and pump: `statics cooling FILE.cooling [--json]`.
//!
//! ```text
//! statics cooling 1
//! heat = 2 kW
//! coolant density = 1050 kg/m3
//! coolant heat = 3500 J/kg/K
//! coolant viscosity = 0.002 Pa*s
//! air = 30 C                                into the cooler
//! air flow = 0.2 kg/s
//! air heat = 1005 J/kg/K
//! hottest coolant = 60 C                    where it leaves what it cools
//! pipe length = 6 m
//! pipe roughness = 0.0015 mm
//! losses = 8                                bends and fittings, the sum of their K
//! part loss = 20 kPa at 10 l/min            what is cooled, growing with the square of the flow
//! pipes = 8 10 12 16 mm                     inside widths that you can get
//! fastest = 2 m/s
//! cooler = C1: UA 90 W/K, loss 15 kPa at 10 l/min
//! pump = P1: 0 l/min 80 kPa, 10 l/min 60 kPa, 20 l/min 20 kPa
//! end of the cooling
//! ```
//! For each pipe, cooler and pump the flow is found where the pump gives what the loop takes; then the temperatures from the heat, the flows and the cooler as a counterflow one,
//! e = (1 - exp(-N (1 - c))) / (1 - c exp(-N (1 - c))). The first set that holds the temperature and the speed is taken, in the order of the lists: list them the smallest or the cheapest first.
//! Friction: 64 / Re up to 2300 and Swamee and Jain from 4000 on; between them nobody can say, and the larger of the two is taken.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::job::{self, need_pos, q, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::{fail, pass};

pub const HEADER: &str = "statics cooling 1";
pub const END: &str = "end of the cooling";
const KNOWN: &str = "title, heat, coolant density, coolant heat, coolant viscosity, air, air flow, air heat, hottest coolant, pipe length, pipe roughness, losses, part loss, pipes, fastest, cooler, pump";

struct Loop {
    heat: f64,
    rho: f64,
    cp: f64,
    mu: f64,
    air: f64,
    air_side: f64,
    long: f64,
    rough: f64,
    k: f64,
    /// Pa for each (m3/s)^2.
    part: f64,
}

struct Pump {
    name: String,
    points: Vec<(f64, f64)>,
}

struct Point {
    flow: f64,
    pressure: f64,
    fast: f64,
    reynolds: f64,
    hot: f64,
    cold: f64,
    air_out: f64,
}

fn celsius(g: &Got, name: &str) -> Result<f64, String> {
    let n = g.1.trim().strip_suffix('C').ok_or_else(|| format!("line {}: {name} is in degrees C, as in 30 C.", g.0))?;
    bare(name, g.0, n)
}

fn flow_kind() -> Kind {
    Kind::VOLUME.times(Kind::TIME, -1)
}

/// "20 kPa at 10 l/min": the loss for each square of the flow.
fn square(line: usize, s: &str) -> Result<f64, String> {
    let (p, f) = s.split_once(" at ").ok_or_else(|| format!("line {line}: a loss is a pressure at a flow, as in 20 kPa at 10 l/min."))?;
    let (p, f) = (q("loss", line, p, Kind::PRESSURE)?, q("flow", line, f, flow_kind())?);
    if p < 0. || f <= 0. { Err(format!("line {line}: the loss is 0 or more, and its flow more than 0.")) } else { Ok(p / f / f) }
}

pub fn friction(re: f64, rough: f64) -> f64 {
    let smooth = 64. / re;
    let wild = |re: f64| 0.25 / (rough / 3.7 + 5.74 / re.powf(0.9)).log10().powi(2);
    if re <= 2300. { smooth } else if re >= 4000. { wild(re) } else { smooth.max(wild(re)) }
}

impl Loop {
    fn takes(&self, flow: f64, d: f64, cooler: f64) -> f64 {
        if flow <= 0. {
            return 0.;
        }
        let v = flow / (PI * d * d / 4.);
        let f = friction(self.rho * v * d / self.mu, self.rough / d);
        (f * self.long / d + self.k) * self.rho * v * v / 2. + (self.part + cooler) * flow * flow
    }

    /// Where the pump gives what the loop takes. None when that is past the last point of its curve.
    fn meet(&self, d: f64, cooler: f64, pump: &Pump) -> Option<(f64, f64)> {
        let gives = |x: f64| pump.points.windows(2).find(|w| w[0].0 <= x && x <= w[1].0).map(|w| w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0));
        let last = pump.points[pump.points.len() - 1];
        if last.1 > self.takes(last.0, d, cooler) {
            return None;
        }
        // The pump falls and the loop rises, so there is one place.
        let (mut lo, mut hi) = (0., last.0);
        for _ in 0..200 {
            let mid = (lo + hi) / 2.;
            if gives(mid)? > self.takes(mid, d, cooler) { lo = mid } else { hi = mid }
        }
        Some((lo, self.takes(lo, d, cooler)))
    }

    fn at(&self, flow: f64, pressure: f64, d: f64, ua: f64) -> Point {
        let v = flow / (PI * d * d / 4.);
        let wet = flow * self.rho * self.cp;
        let (small, large) = (wet.min(self.air_side), wet.max(self.air_side));
        let (n, c) = (ua / small, small / large);
        let e = if (1. - c).abs() < 1e-9 { n / (1. + n) } else { let x = (-n * (1. - c)).exp(); (1. - x) / (1. - c * x) };
        // All of the heat goes through the cooler: e x the smaller side x (hot - air) = heat.
        let hot = self.air + self.heat / (e * small);
        Point { flow, pressure, fast: v, reynolds: self.rho * v * d / self.mu, hot, cold: hot - self.heat / wet, air_out: self.air + self.heat / self.air_side }
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "cooling")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let per_kg = Kind::MOMENT.times(Kind::MASS, -1).times(Kind::HEAT, -1);
    let heat = need_pos(&mut b, "heat", Kind::POWER)?;
    let (rho, cp) = (need_pos(&mut b, "coolant density", Kind::DENSITY)?, need_pos(&mut b, "coolant heat", per_kg)?);
    let mu = need_pos(&mut b, "coolant viscosity", Kind::PRESSURE.times(Kind::TIME, 1))?;
    let air = celsius(&b.need("air", "The temperature of the air into the cooler, in C.")?, "air")?;
    let air_side = need_pos(&mut b, "air flow", Kind::MASS.times(Kind::TIME, -1))? * need_pos(&mut b, "air heat", per_kg)?;
    let most = celsius(&b.need("hottest coolant", "The most that it may have, in C.")?, "hottest coolant")?;
    if most <= air {
        return Err("the hottest coolant has to be warmer than the air: nothing cools below its air.".into());
    }
    let long = need_pos(&mut b, "pipe length", Kind::LENGTH)?;
    let rough = crate::hold::need_zero_up(&mut b, "pipe roughness", Kind::LENGTH)?;
    let g = b.need("losses", "The sum of the K of bends and fittings, 0 if there are none.")?;
    let k = bare("losses", g.0, &g.1)?;
    if k < 0. {
        return Err(format!("line {}: losses are 0 or more.", g.0));
    }
    let g = b.need("part loss", "As in 20 kPa at 10 l/min.")?;
    let part = square(g.0, &g.1)?;
    let g = b.need("pipes", "The inside widths, as in 8 10 12 mm.")?;
    let (list, unit) = g.1.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: pipes are widths and one unit, as in 8 10 12 mm.", g.0))?;
    let one = q("pipes", g.0, &format!("1 {unit}"), Kind::LENGTH)?;
    let pipes = list.split_whitespace().map(|n| bare("pipes", g.0, n).and_then(|v| if v > 0. { Ok(v * one) } else { Err(format!("line {}: a width is more than 0.", g.0)) })).collect::<Result<Vec<_>, _>>()?;
    let fastest = need_pos(&mut b, "fastest", Kind::SPEED)?;
    let mut coolers = vec![];
    for g in b.many("cooler") {
        let (n, m) = named(&g, &["ua", "loss"])?;
        let l = need(&m, "loss", &g)?;
        coolers.push((n, get_pos(&m, "ua", &g, Kind::POWER.times(Kind::HEAT, -1))?, square(l.0, &l.1)?));
    }
    let mut pumps = vec![];
    for g in b.many("pump") {
        let (n, c) = g.1.split_once(':').ok_or_else(|| format!("line {}: a pump is its name, a colon, and points as 10 l/min 60 kPa.", g.0))?;
        let mut points: Vec<(f64, f64)> = vec![];
        for p in c.split(',') {
            let w: Vec<&str> = p.split_whitespace().collect();
            let [a, u, h, w] = w[..] else { return Err(format!("line {}: \"{}\" is not a flow and a pressure with their units.", g.0, p.trim())) };
            points.push((q("flow", g.0, &format!("{a} {u}"), flow_kind())?, q("pressure", g.0, &format!("{h} {w}"), Kind::PRESSURE)?));
        }
        if points.len() < 2 || points[0].0 != 0. || points.windows(2).any(|w| w[1].0 <= w[0].0 || w[1].1 > w[0].1) || points[0].1 <= 0. {
            return Err(format!("line {}: a pump curve starts at a flow of 0, its flows go up and its pressures down.", g.0));
        }
        pumps.push(Pump { name: n.trim().to_string(), points });
    }
    b.finish(KNOWN)?;
    if pipes.is_empty() || coolers.is_empty() || pumps.is_empty() {
        return Err("at least one pipe, one cooler and one pump have to be listed.".into());
    }
    let l = Loop { heat, rho, cp, mu, air, air_side, long, rough, k, part };
    let mut j = Job::new(format!("Cooling loop {title}").trim_end().to_string());
    // The first that holds: pumps change last, as they cost the most.
    let mut chosen = None;
    let mut why = vec![];
    'all: for p in &pumps {
        for c in &coolers {
            for d in &pipes {
                let label = format!("pipe {} mm, {}, {}", number(d * 1e3), c.0, p.name);
                let Some((flow, pressure)) = l.meet(*d, c.2, p) else {
                    why.push(format!("[no] {label}: the loop takes less than the pump gives at the end of its curve, and past it nothing is known"));
                    continue;
                };
                let x = l.at(flow, pressure, *d, c.1);
                let mut no = vec![];
                if x.fast > fastest * (1. + 1e-9) {
                    no.push(format!("{} m/s in the pipe", number(x.fast)));
                }
                if x.hot > most * (1. + 1e-12) {
                    no.push(format!("the coolant gets {} C", number(x.hot)));
                }
                if no.is_empty() {
                    chosen = Some((label, x));
                    break 'all;
                }
                why.push(format!("[no] {label}: {}", no.join(", ")));
            }
        }
    }
    j.lines = why;
    let name = "a pipe, a cooler and a pump that hold together";
    let Some((label, x)) = chosen else {
        j.checks.push(fail(name, "no set of the lists does. Add a larger pipe, cooler or pump."));
        return Ok(j);
    };
    j.lines.push(format!("[holds] {label}"));
    j.checks.push(pass(name, label));
    j.value("flow", x.flow * 6e4, "l/min");
    j.value("pressure of the pump", x.pressure / 1e3, "kPa");
    j.value("speed in the pipe", x.fast, "m/s");
    j.value("Reynolds number", x.reynolds, "");
    j.value("hottest coolant", x.hot, "C");
    j.value("coldest coolant", x.cold, "C");
    j.value("air out of the cooler", x.air_out, "C");
    j.at_most("temperature of the coolant", x.hot, Some(most), "C");
    j.at_most("speed in the pipe", x.fast, Some(fastest), "m/s");
    if (2300. ..4000.).contains(&x.reynolds) {
        j.notes.push("The flow in the pipe is between smooth and wild, where its friction is not known well: the larger of the two was taken.".into());
    }
    j.notes.push("Steady heat, all of it through the cooler. UA is taken as it is typed: the maker tells it for one pair of flows, so hold these flows against his. Cavitation, air in the loop, the temperature of what is cooled above its coolant, and hoses that age are not in it.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("cooling", argv, run)
}
