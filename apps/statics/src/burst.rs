//! Row 215: the zones that the pieces of a burst rotor reach, the chance of a catastrophe, and containment: `statics burst FILE.burst [--json]`.
//!
//! The pieces and the limits are those of AMC 20-128A (EASA decision 2003/12/RM), paragraphs 9 and 10 and its appendix 1:
//! a third of the disc within ±3°, a piece of 1/30 of the mass within ±5°, small pieces within ±15°; at most 1 in 20 for the third and
//! 1 in 40 for the piece as a mean over the stages and engines, and twice that for any one stage.
//!
//! ```text
//! x is along the shaft, y and z across it. The rotor turns from y towards z (+) or the other way (-).
//! stage = fan: x 0 m, y 0 m, z 0 m, speed 5000 rpm, turns +, tip radius 0.9 m, rim radius 0.3 m, mass 120 kg, third centroid 0.35 m, third sweep 0.45 m
//! item = line A: from 0 m, to 1 m, y 3 m, z 0 m, radius 0.05 m, shield 50 kJ
//! catastrophe = line A + line B: risk 1
//! ```
//! A piece leaves along a tangent of the circle on which its centroid ran, with every direction as likely. It sweeps its own width and is
//! not stopped, unless a shield of an item carries more energy than the piece has. An item that is touched is lost.

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::hold::need_yes;
use crate::job::{self, Job};
use crate::roundout::{get, get_pos, named, need};
use crate::shop::{fail, pass, says_nothing};
use crate::verdict::Check;

pub const HEADER: &str = "statics burst 1";
pub const END: &str = "end of the burst";
const STAGE: [&str; 11] = ["x", "y", "z", "speed", "turns", "tip radius", "rim radius", "mass", "third centroid", "third sweep", "engine"];
const ITEM: [&str; 6] = ["from", "to", "y", "z", "radius", "shield"];
const CASE: [&str; 5] = ["blade mass", "blade centroid", "speed", "stops", "source"];

#[derive(Debug, Clone)]
pub struct Stage {
    pub name: String,
    pub engine: String,
    pub at: [f64; 3],
    /// Radians in a second, and +1 from y towards z.
    pub speed: f64,
    pub turns: f64,
    pub tip: f64,
    pub rim: f64,
    pub mass: f64,
    pub centroid: f64,
    pub sweep: f64,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub from: f64,
    pub to: f64,
    pub y: f64,
    pub z: f64,
    pub radius: f64,
    pub shield: f64,
}

/// One kind of piece: where its centroid ran, how far it reaches to each side, its spread to each side in degrees, its energy.
#[derive(Clone, Copy)]
pub struct Piece {
    pub run: f64,
    pub half: f64,
    pub spread: f64,
    pub energy: f64,
}

/// What a piece can do to an item: the directions in the plane of the rotor (from, how far, in degrees) and the part of the spread
/// (from, to, in degrees). None when it is out of reach or shielded.
pub type Window = Option<([f64; 2], [f64; 2])>;

impl Stage {
    pub fn third(&self) -> Piece {
        Piece { run: self.centroid, half: self.sweep, spread: 3., energy: 0.5 * self.mass / 3. * (self.speed * self.centroid).powi(2) }
    }
    /// Its largest size is a third of the bladed radius, so it reaches half of that to each side.
    pub fn middle(&self) -> Piece {
        Piece { run: self.rim, half: self.tip / 6., spread: 5., energy: 0.5 * self.mass / 30. * (self.speed * self.rim).powi(2) }
    }

    /// The angle fore and aft of the plane of the rotor under which an item is seen from the shaft.
    fn fore_aft(&self, i: &Item) -> [f64; 2] {
        let far = (i.y - self.at[1]).hypot(i.z - self.at[2]);
        // Seen from the near side of the item its ends stand at the larger angle.
        let near = (far - i.radius).max(1e-9);
        [((i.from - self.at[0]) / near).atan().to_degrees().min(((i.from - self.at[0]) / (far + i.radius)).atan().to_degrees()),
            ((i.to - self.at[0]) / near).atan().to_degrees().max(((i.to - self.at[0]) / (far + i.radius)).atan().to_degrees())]
    }

    pub fn window(&self, p: &Piece, i: &Item) -> Result<Window, String> {
        let (y, z) = (i.y - self.at[1], i.z - self.at[2]);
        let far = y.hypot(z);
        if far <= p.run + p.half + i.radius {
            return Err(format!("{} stands inside the sweep of the rotor pieces of {}: no direction is safe, and the angles are not worked.", i.name, self.name));
        }
        if i.shield >= p.energy {
            return Ok(None);
        }
        let f = self.fore_aft(i);
        let (a, b) = (f[0].max(-p.spread), f[1].min(p.spread));
        if a >= b {
            return Ok(None);
        }
        // The centre of the item stands run - half - radius to run + half + radius beside the line through the shaft along the path.
        let wide = p.half + i.radius;
        let (lo, hi) = (((p.run - wide) / far).asin().to_degrees(), ((p.run + wide) / far).asin().to_degrees());
        // Turning from y to z, a piece that flies along the direction d came from the side d - 90°, so an item at the angle b is met at b + (lo to hi).
        let to = z.atan2(y).to_degrees();
        let start = if self.turns > 0. { to + lo } else { to - hi };
        Ok(Some(([start.rem_euclid(360.), hi - lo], [a, b])))
    }
}

/// What several windows have in common, as a chance: the directions over 360° and the spread over its whole.
pub fn chance(all: &[([f64; 2], [f64; 2])], spread: f64) -> f64 {
    let Some(first) = all.first() else { return 0. };
    // The directions from the start of the first one on: each other one may stand in it, or reach into it over the full turn.
    let mut parts = vec![(0., first.0[1])];
    for w in &all[1..] {
        let s = (w.0[0] - first.0[0]).rem_euclid(360.);
        let mut next = vec![];
        for (lo, hi) in &parts {
            for turn in [0., -360.] {
                let (a, b) = (f64::max(*lo, s + turn), f64::min(*hi, s + turn + w.0[1]));
                if b > a {
                    next.push((a, b));
                }
            }
        }
        parts = next;
    }
    let (lo, hi) = all.iter().fold((-spread, spread), |m, w| (f64::max(m.0, w.1[0]), f64::min(m.1, w.1[1])));
    parts.iter().map(|p| p.1 - p.0).sum::<f64>() / 360. * ((hi - lo).max(0.) / (2. * spread))
}

fn stage(g: &Got) -> Result<Stage, String> {
    let (name, v) = named(g, &STAGE)?;
    let turns = match need(&v, "turns", g)?.1.as_str() {
        "+" => 1.,
        "-" => -1.,
        o => return Err(format!("line {}: turns is + (from y towards z) or -, not \"{o}\".", g.0)),
    };
    let s = Stage {
        engine: v.get("engine").map_or("the engine".into(), |e| e.1.clone()),
        at: [get(&v, "x", g, Kind::LENGTH)?, get(&v, "y", g, Kind::LENGTH)?, get(&v, "z", g, Kind::LENGTH)?],
        speed: get_pos(&v, "speed", g, Kind::RATE)? * 2. * std::f64::consts::PI,
        turns,
        tip: get_pos(&v, "tip radius", g, Kind::LENGTH)?,
        rim: get_pos(&v, "rim radius", g, Kind::LENGTH)?,
        mass: get_pos(&v, "mass", g, Kind::MASS)?,
        centroid: get_pos(&v, "third centroid", g, Kind::LENGTH)?,
        sweep: get_pos(&v, "third sweep", g, Kind::LENGTH)?,
        name,
    };
    if s.rim >= s.tip || s.centroid >= s.tip {
        return Err(format!("line {}: the rim and the centroid of the third have to be inside the tip radius.", g.0));
    }
    // From the centroid of a third to the corner of its rim is the least that it sweeps.
    let corner = (s.rim * 0.5 - s.centroid).hypot(s.rim * 0.75f64.sqrt());
    if s.sweep < corner * (1. - 1e-9) {
        return Err(format!("line {}: the third sweep is under {} m, which is the way from its centroid to the corner of its rim.", g.0, number(corner)));
    }
    Ok(s)
}

fn item(g: &Got) -> Result<Item, String> {
    let (name, v) = named(g, &ITEM)?;
    let i = Item {
        name,
        from: get(&v, "from", g, Kind::LENGTH)?,
        to: get(&v, "to", g, Kind::LENGTH)?,
        y: get(&v, "y", g, Kind::LENGTH)?,
        z: get(&v, "z", g, Kind::LENGTH)?,
        radius: get_pos(&v, "radius", g, Kind::LENGTH)?,
        shield: v.get("shield").map(|s| field::pos("shield", s, Kind::MOMENT)).transpose()?.unwrap_or(0.),
    };
    if i.to <= i.from {
        return Err(format!("line {}: the item has to end behind its start: from is less than to.", g.0));
    }
    Ok(i)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "rotor burst")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let stages: Vec<Stage> = b.many("stage").iter().map(stage).collect::<Result<_, _>>()?;
    let items: Vec<Item> = b.many("item").iter().map(item).collect::<Result<_, _>>()?;
    let mut losses: Vec<(String, Vec<usize>, f64)> = vec![];
    for g in b.many("catastrophe") {
        let Some((names, risk)) = g.1.rsplit_once(':') else { return Err(format!("line {}: a catastrophe is ITEM + ITEM: risk 1.", g.0)) };
        let risk = risk.trim().strip_prefix("risk ").ok_or_else(|| format!("line {}: after the colon stands risk and a number from 0 to 1.", g.0)).and_then(|r| bare("risk", g.0, r))?;
        if !(risk > 0. && risk <= 1.) {
            return Err(format!("line {}: the risk is more than 0 and at most 1.", g.0));
        }
        let mut set = vec![];
        for n in names.split(" + ").map(str::trim) {
            let at = items.iter().position(|i| i.name == n).ok_or_else(|| format!("line {}: \"{n}\" is not an item.", g.0))?;
            if set.contains(&at) {
                return Err(format!("line {}: \"{n}\" is there twice.", g.0));
            }
            set.push(at);
        }
        losses.push((names.trim().to_string(), set, risk));
    }
    let complete = need_yes(&mut b, "items complete", "Say yes when every item whose loss counts is in the list, or no.")?;
    let thirds = b.once("three thirds shown in")?;
    let cases = b.many("containment");
    b.finish("title, stage, item, catastrophe, items complete, three thirds shown in, containment")?;
    if stages.is_empty() || items.is_empty() {
        return Err("a stage and an item are needed.".into());
    }
    for (k, i) in items.iter().enumerate() {
        if items[..k].iter().any(|o| o.name == i.name) {
            return Err(format!("the item \"{}\" is there twice.", i.name));
        }
    }
    for (k, s) in stages.iter().enumerate() {
        if stages[..k].iter().any(|o| o.name == s.name && o.engine == s.engine) {
            return Err(format!("the stage \"{}\" is there twice.", s.name));
        }
    }
    let mut j = Job::new(format!("Rotor burst {title}"));
    let mut engines: Vec<&str> = vec![];
    for s in &stages {
        if !engines.contains(&s.engine.as_str()) {
            engines.push(&s.engine);
        }
    }
    for (what, limit, piece) in [("third of the disc", 1. / 20., Stage::third as fn(&Stage) -> Piece), ("intermediate piece", 1. / 40., Stage::middle as fn(&Stage) -> Piece)] {
        // A chance for each stage; None when an item stands too near.
        let mut each: Vec<(&Stage, Option<f64>)> = vec![];
        for s in &stages {
            let p = piece(s);
            let label = if engines.len() > 1 { format!("{}, {}, {what}", s.engine, s.name) } else { format!("{}, {what}", s.name) };
            j.value(format!("{label}, energy"), p.energy / 1e3, "kJ");
            let mut sum = Some(0.);
            for (names, set, risk) in &losses {
                let found: Result<Vec<Window>, String> = set.iter().map(|i| s.window(&p, &items[*i])).collect();
                match found {
                    Err(e) => {
                        j.checks.push(Check::not_checked(format!("{label}, {names}"), e));
                        sum = None;
                    }
                    Ok(w) => {
                        let all: Option<Vec<_>> = w.into_iter().collect();
                        let c = all.map_or(0., |a| chance(&a, p.spread));
                        j.value(format!("{label}, hits {names}"), c, "");
                        sum = sum.map(|x| x + c * risk);
                    }
                }
            }
            for i in &items {
                if let Ok(Some((d, a))) = s.window(&p, i) {
                    j.lines.push(format!("{label} reaches {}: {} deg of direction, {} to {} deg fore and aft", i.name, number(d[1]), number(a[0]), number(a[1])));
                }
            }
            match sum {
                Some(c) => {
                    j.value(format!("{label}, chance of a catastrophe"), c, "");
                    j.checks.push(Check::at_most(format!("{label}, alone"), c, 2. * limit, "", format!("{} against 1 in {}", number(c), number(0.5 / limit))));
                }
                None => j.checks.push(Check::not_checked(format!("{label}, alone"), "an item stands in the sweep of the rotor pieces.")),
            }
            each.push((s, sum));
        }
        // The mean over the stages of each engine, and then over the engines.
        let mean: Option<f64> = engines.iter().map(|e| {
            let of: Vec<Option<f64>> = each.iter().filter(|x| x.0.engine == *e).map(|x| x.1).collect();
            let n = of.len() as f64;
            of.into_iter().sum::<Option<f64>>().map(|s| s / n)
        }).sum::<Option<f64>>().map(|s| s / engines.len() as f64);
        let name = format!("{what}, mean of all stages");
        match mean {
            Some(c) => {
                j.value(name.clone(), c, "");
                j.checks.push(Check::at_most(name, c, limit, "", format!("{} against 1 in {}", number(c), number(1. / limit))));
            }
            None => j.checks.push(Check::not_checked(name, "a stage has no chance worked out.")),
        }
    }
    for s in &stages {
        let small = Piece { run: 0., half: 0., spread: 15., energy: f64::INFINITY };
        let near: Vec<&str> = items.iter().filter(|i| { let f = s.fore_aft(i); f[0] < small.spread && f[1] > -small.spread }).map(|i| i.name.as_str()).collect();
        j.lines.push(format!("within 15 deg of {}, where small pieces fly: {}", s.name, if near.is_empty() { "none of the items".into() } else { near.join(", ") }));
    }
    for g in &cases {
        let (name, v) = named(g, &CASE)?;
        let w = get_pos(&v, "speed", g, Kind::RATE)? * 2. * std::f64::consts::PI;
        let e = 0.5 * get_pos(&v, "blade mass", g, Kind::MASS)? * (w * get_pos(&v, "blade centroid", g, Kind::LENGTH)?).powi(2);
        let label = format!("containment, {name}");
        j.value(format!("{label}, energy of the blade"), e / 1e3, "kJ");
        j.checks.push(match (v.get("stops"), v.get("source")) {
            (Some(s), Some(from)) if !says_nothing(&from.1) => {
                let stops = field::pos("stops", s, Kind::MOMENT)?;
                Check::at_most(label, e / 1e3, stops / 1e3, "kJ", format!("{} kJ against {} kJ that the case stopped, from {}", number(e / 1e3), number(stops / 1e3), from.1))
            }
            _ => Check::not_checked(label, "enter stops, the energy that the case is shown to stop, and source, the test that shows it."),
        });
    }
    if losses.is_empty() {
        j.checks.push(fail("a loss is named", "no line says which items together are a catastrophe, so every chance above is 0 for want of a line"));
    }
    j.checks.push(if complete { pass("items complete", "typed as yes; it is not compared with the aircraft here") } else { Check::not_checked("items complete", "an item that is missing may be the one that counts.") });
    j.checks.push(match thirds {
        Some(g) if !says_nothing(&g.1) => pass("three thirds at once", format!("typed as shown in {}, which is not opened here", g.1)),
        _ => Check::not_checked("three thirds at once", "three thirds that fly in three directions can take systems that stand in for each other. That is not worked here: name the report with three thirds shown in."),
    });
    if cases.is_empty() {
        j.notes.push("No containment line was typed, so containment is not looked at.".into());
    }
    j.notes.push(format!("Limits and pieces of AMC 20-128A as of 2003: hold them against the edition in your certification basis. Items are round bars along the shaft. Losses that share a trajectory are counted twice, which is on the safe side. Not worked: fire, debris that bounces, phase of flight ({} items).", items.len()));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("burst", argv, run)
}
