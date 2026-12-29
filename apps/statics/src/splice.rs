//! Row 227: how a large splice shares its load among many rows of fasteners and many plates: `statics splice FILE.splice [--json]`.
//!
//! ```text
//! statics splice 1
//! rows = 8
//! columns = 5                       fasteners beside each other in every row; they are taken to share alike
//! row pitch = 25 mm
//! plate = skin A: first 1, last 4, width 125 mm, thickness 3 mm, modulus 72 GPa, load first -60 kN, bearing 500 MPa, net 300 MPa
//! step = skin A: from 3, to 4, thickness 2 mm          another thickness between these rows
//! fastener = 1 to 8: stiffness 40 kN/mm, diameter 5 mm, shear 9 kN      for one fastener and one shear plane
//! end of the splice
//! ```
//! Plates lie on each other in the order of the file. At each row the plates that are there are joined, each to the next one.
//! A plate is a row of springs E w t / pitch between its rows, a shear plane is a spring between two plates, and all of them are solved
//! together. A load is + towards the last row, and the loads have to balance.

use std::collections::BTreeMap;

use quarter_units::{number, Kind};

use crate::field::{self, Book, Got};
use crate::hold::{margin, whole};
use crate::job::{self, need_pos, Job};
use crate::roundout::{get, get_pos, named, need, solve};

pub const HEADER: &str = "statics splice 1";
pub const END: &str = "end of the splice";
const MOST: usize = 600;

struct Plate {
    name: String,
    first: usize,
    last: usize,
    width: f64,
    modulus: f64,
    /// The thickness of each bay, from its first row on.
    bays: Vec<f64>,
    ends: [f64; 2],
    bearing: Option<f64>,
    net: Option<f64>,
}

#[derive(Clone, Copy)]
struct Fastener {
    stiffness: f64,
    diameter: f64,
    shear: Option<f64>,
}

fn row(name: &str, v: &BTreeMap<String, Got>, g: &Got, most: usize) -> Result<usize, String> {
    whole(name, need(v, name, g)?, 1, most)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "splice")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let rows = whole("rows", &b.need("rows", "How many rows of fasteners.")?, 1, 200)?;
    let columns = whole("columns", &b.need("columns", "How many fasteners stand beside each other in a row.")?, 1, 1000)? as f64;
    let pitch = need_pos(&mut b, "row pitch", Kind::LENGTH)?;
    let factor = crate::hold::need_factor(&mut b, "fitting factor")?;
    let mut plates: Vec<Plate> = vec![];
    for g in b.many("plate") {
        let (name, v) = named(&g, &["first", "last", "width", "thickness", "modulus", "load first", "load last", "bearing", "net"])?;
        let (first, last) = (row("first", &v, &g, rows)?, row("last", &v, &g, rows)?);
        if last < first {
            return Err(format!("line {}: the plate ends before it begins.", g.0));
        }
        if plates.iter().any(|p| p.name == name) {
            return Err(format!("line {}: the plate \"{name}\" is there twice.", g.0));
        }
        let end = |k: &str| v.get(k).map(|x| field::qty(k, x, Kind::FORCE)).transpose().map(|x| x.unwrap_or(0.));
        let limit = |k: &str| v.get(k).map(|x| field::pos(k, x, Kind::PRESSURE)).transpose();
        plates.push(Plate {
            first,
            last,
            width: get_pos(&v, "width", &g, Kind::LENGTH)?,
            modulus: get_pos(&v, "modulus", &g, Kind::PRESSURE)?,
            // One more than the bays, so that a plate at one row alone has a thickness too.
            bays: vec![get_pos(&v, "thickness", &g, Kind::LENGTH)?; last - first + 1],
            ends: [end("load first")?, end("load last")?],
            bearing: limit("bearing")?,
            net: limit("net")?,
            name,
        });
    }
    for g in b.many("step") {
        let (name, v) = named(&g, &["from", "to", "thickness"])?;
        let (from, to, t) = (row("from", &v, &g, rows)?, row("to", &v, &g, rows)?, get_pos(&v, "thickness", &g, Kind::LENGTH)?);
        let p = plates.iter_mut().find(|p| p.name == name).ok_or_else(|| format!("line {}: \"{name}\" is no plate.", g.0))?;
        if from < p.first || to > p.last || from >= to {
            return Err(format!("line {}: a step goes from one row of the plate to a later one.", g.0));
        }
        (from..to).for_each(|r| p.bays[r - p.first] = t);
        if to == p.last {
            let n = p.bays.len();
            p.bays[n - 1] = t;
        }
    }
    let mut fasteners: Vec<Option<Fastener>> = vec![None; rows];
    for g in b.many("fastener") {
        let (name, v) = named(&g, &["stiffness", "diameter", "shear"])?;
        let span = name.split_once(" to ").unwrap_or((name.as_str(), name.as_str()));
        let (from, to) = (whole("the first row", &(g.0, span.0.into()), 1, rows)?, whole("the last row", &(g.0, span.1.into()), 1, rows)?);
        let f = Fastener {
            stiffness: get_pos(&v, "stiffness", &g, Kind::LINE_LOAD)?,
            diameter: get_pos(&v, "diameter", &g, Kind::LENGTH)?,
            shear: v.get("shear").map(|x| field::pos("shear", x, Kind::FORCE)).transpose()?,
        };
        for r in from..=to {
            if fasteners[r - 1].replace(f).is_some() {
                return Err(format!("line {}: the row {r} has its fastener already.", g.0));
            }
        }
    }
    b.finish("title, rows, columns, row pitch, fitting factor, plate, step, fastener")?;
    if plates.len() < 2 {
        return Err("a splice has two plates or more.".into());
    }
    let sum: f64 = plates.iter().flat_map(|p| p.ends).sum();
    let largest = plates.iter().flat_map(|p| p.ends).fold(0.0f64, |a, v| a.max(v.abs()));
    if largest == 0. {
        return Err("no plate has a load.".into());
    }
    if sum.abs() > 1e-6 * largest {
        return Err(format!("the loads do not balance: {} N is left. + is towards the last row.", number(sum)));
    }
    // The unknowns: how far each plate moves at each of its rows.
    let mut at: Vec<usize> = vec![];
    let mut n = 0;
    for p in &plates {
        at.push(n);
        n += p.last - p.first + 1;
    }
    if n > MOST {
        return Err(format!("{n} places of plates at rows are more than the {MOST} that are worked."));
    }
    let node = |p: usize, r: usize| at[p] + r - plates[p].first;
    let mut k = vec![vec![0.; n]; n];
    let mut join = |a: usize, c: usize, s: f64| {
        k[a][a] += s;
        k[c][c] += s;
        k[a][c] -= s;
        k[c][a] -= s;
    };
    for (p, plate) in plates.iter().enumerate() {
        for r in plate.first..plate.last {
            join(node(p, r), node(p, r + 1), plate.modulus * plate.width * plate.bays[r - plate.first] / pitch);
        }
    }
    // Row, upper plate, lower plate, stiffness of the whole row.
    let mut planes: Vec<(usize, usize, usize, f64)> = vec![];
    for r in 1..=rows {
        let here: Vec<usize> = (0..plates.len()).filter(|p| plates[*p].first <= r && r <= plates[*p].last).collect();
        if here.len() < 2 {
            return Err(format!("at the row {r} there are fewer than two plates to join."));
        }
        let Some(f) = fasteners[r - 1] else { return Err(format!("the row {r} has no fastener line.")) };
        for w in here.windows(2) {
            join(node(w[0], r), node(w[1], r), f.stiffness * columns);
            planes.push((r, w[0], w[1], f.stiffness * columns));
        }
    }
    let mut load = vec![0.; n];
    for (p, plate) in plates.iter().enumerate() {
        load[node(p, plate.first)] += plate.ends[0];
        load[node(p, plate.last)] += plate.ends[1];
    }
    // The first place is held: the loads balance, so it takes nothing.
    k[0] = vec![0.; n];
    k[0][0] = 1.;
    load[0] = 0.;
    let u = solve(k, load).ok_or("the plates are not all joined to each other, so the loads have no way through.")?;

    let mut j = Job::new(format!("Load share in a splice {title}"));
    let mut worst: BTreeMap<String, f64> = BTreeMap::new();
    for (r, a, c, s) in &planes {
        let q = (u[node(*a, *r)] - u[node(*c, *r)]) * s / columns;
        let name = format!("row {r}, {} to {}, each fastener", plates[*a].name, plates[*c].name);
        j.value(name.clone(), q / 1e3, "kN");
        let f = fasteners[*r - 1].ok_or("a row has no fastener.")?;
        margin(&mut j, &format!("{name}, shear"), q, f.shear, factor, 1e3, "kN", "shear, the allowable load of one fastener in one plane");
    }
    for (p, plate) in plates.iter().enumerate() {
        // The pull in the plate before its first row, and then in each bay.
        let mut before = -plate.ends[0];
        for r in plate.first..=plate.last {
            let bay = r - plate.first;
            let after = if r < plate.last { (u[node(p, r + 1)] - u[node(p, r)]) * plate.modulus * plate.width * plate.bays[bay] / pitch } else { plate.ends[1] };
            let f = fasteners[r - 1].ok_or("a row has no fastener.")?;
            // The thinner of the two bays that meet at the row.
            let t = if bay > 0 { plate.bays[bay].min(plate.bays[bay - 1]) } else { plate.bays[bay] };
            let bearing = (after - before).abs() / columns / (f.diameter * t);
            let clear = plate.width - columns * f.diameter;
            if clear <= 0. {
                return Err(format!("the holes of the row {r} are wider than the plate {}.", plate.name));
            }
            let pull = before.max(after);
            let label = format!("{}, row {r}", plate.name);
            j.lines.push(format!("{label}: {} kN before it, {} kN after it", number(before / 1e3), number(after / 1e3)));
            let e = worst.entry(format!("{}, bearing", plate.name)).or_insert(0.);
            *e = e.max(bearing);
            let e = worst.entry(format!("{}, net tension", plate.name)).or_insert(0.);
            *e = e.max(pull / (clear * t));
            before = after;
        }
        for (what, allow) in [("bearing", plate.bearing), ("net tension", plate.net)] {
            let name = format!("{}, {what}", plate.name);
            let v = worst.get(&name).copied().unwrap_or(0.);
            j.value(name.clone(), v / 1e6, "MPa");
            if what == "bearing" || v > 0. {
                margin(&mut j, &name, v, allow, factor, 1e6, "MPa", if what == "bearing" { "bearing" } else { "net" });
            }
        }
    }
    j.notes.push("Elastic share along the rows. Fasteners beside each other in a row are taken to share alike. Hole gaps, yielding that evens the share out, bending of a joint that is not symmetric, friction, temperature and buckling between fasteners are not worked. The stiffness of a fastener is the one that you type.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("splice", argv, run)
}

#[cfg(test)]
mod tests {
    /// Two plates alike and fasteners alike: the first and the last row carry alike.
    #[test]
    fn a_symmetric_splice_shares_symmetrically() {
        let t = "statics splice 1\nrows = 3\ncolumns = 1\nrow pitch = 20 mm\nfitting factor = 1\nplate = a: first 1, last 3, width 20 mm, thickness 2 mm, modulus 70 GPa, load first -6 kN\nplate = b: first 1, last 3, width 20 mm, thickness 2 mm, modulus 70 GPa, load last 6 kN\nfastener = 1 to 3: stiffness 40 kN/mm, diameter 4 mm\nend of the splice\n";
        let j = super::run(t).expect("worked");
        let q = |r: usize| j.value_of(&format!("row {r}, a to b, each fastener")).expect("a load");
        assert!((q(1) - q(3)).abs() < 1e-9 && (q(1) + q(2) + q(3) + 6.).abs() < 1e-9 && q(1).abs() > q(2).abs());
        assert_eq!(j.code(), 5);
    }
}
