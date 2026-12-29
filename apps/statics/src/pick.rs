//! Row 9: standard parts picked by size: `statics pick "m6 socket" [--grip "10 mm"] [--suppliers LIST.csv] [--json]`.
//!
//! Screws, nuts, washers and ball bearings, by what people type. With `--grip`, the thickness that a screw goes through, its length is chosen for a nut and a washer on each side:
//! the shortest one sold that leaves two pitches of thread beyond the nut, and the nut and the washers go on the list. With a supplier list each part gets its order number:
//!
//! ```text
//! part,supplier,order number,price
//! M6 x 25 ISO 4762,Bolt House,BH-1234,0.12
//! end of the suppliers
//! ```
//! The part is named as this command names it. No order number is built in. A bearing is chosen for its load with `statics bearing --list`.

use quarter_units::{number, Kind};

use crate::job::Job;
use crate::more_a::number_cell;
use crate::shop::{fail, pass};
use crate::stock::{find, lengths, pitch, Family, Pick};
use crate::tab;
use crate::verdict::{bad, parse_args, quantity, read_file, Check};

pub const END: &str = "end of the suppliers";
const USAGE: &str = "usage: statics pick \"m6 socket\" [--grip \"10 mm\"] [--suppliers LIST.csv] [--json]";

fn work(text: &str, grip: Option<f64>, suppliers: Option<&str>) -> Result<Job, String> {
    let mut j = Job::new(format!("Standard parts for \"{text}\""));
    let found = find(text);
    let one = "one part fits the words";
    let [p] = found[..] else {
        j.checks.push(if found.is_empty() {
            fail(one, "nothing in the tables has this size and name.")
        } else {
            Check::not_checked(one, format!("{} fit: {}. Say more.", found.len(), found.iter().map(|p| format!("{} {}", p.family.title(), p.family.rows()[p.row].name)).collect::<Vec<_>>().join(", ")))
        });
        return Ok(j);
    };
    let mut p = p;
    let thread = p.family.rows()[p.row].name;
    let mut parts: Vec<(Pick, f64)> = vec![];
    if let Some(grip) = grip {
        if !p.family.is_screw() {
            return Err("--grip is for a screw.".into());
        }
        let row = |f: Family| f.rows().iter().position(|r| r.name == thread).ok_or_else(|| format!("there is no {} of size {thread} in the tables.", f.title().to_lowercase()));
        let (nut, washer) = (row(Family::Nut)?, row(Family::Washer)?);
        let thick = Family::Washer.rows()[washer].v[2];
        // The head of a countersunk screw lies in the part and takes no washer.
        let washers = if p.family == Family::Countersunk { 1. } else { 2. };
        let least = grip + washers * thick + Family::Nut.rows()[nut].v[2] + 2. * pitch(thread).ok_or("the pitch of this thread is not in the tables.")?;
        j.value("least length", least, "mm");
        let name = "a length that is sold";
        match lengths(p.family, p.row).into_iter().find(|l| *l >= least - 1e-9) {
            None => {
                j.checks.push(fail(name, format!("{} mm is longer than the lengths listed for {thread}.", number(least))));
                return Ok(j);
            }
            Some(l) => {
                p.long = l;
                j.value("length", l, "mm");
                j.checks.push(pass(name, format!("{} mm against at least {} mm", number(l), number(least))));
            }
        }
        parts = vec![(p, 1.), (Pick::new(Family::Nut, nut), 1.), (Pick::new(Family::Washer, washer), washers)];
    }
    if parts.is_empty() {
        parts.push((p, 1.));
        // Without a grip the length is the one in the words, and a word may have left it out.
        if p.family.is_screw() && !text.to_lowercase().split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|w| w.parse::<f64>().is_ok_and(|v| v == p.long)) {
            j.checks.push(Check::not_checked("length", format!("none was said. {} mm is only a usual one: say it, or give --grip.", number(p.long))));
        }
    }
    j.checks.insert(0, pass(one, p.name()));
    for (p, n) in &parts {
        j.lines.push(format!("{} x {} ({}): {}. Sizes from {}", number(*n), p.name(), p.family.title(), p.facts().iter().map(|f| format!("{} {}", f.0, f.1)).collect::<Vec<_>>().join(", "), p.family.source()));
    }
    let Some(list) = suppliers else {
        j.checks.push(Check::not_checked("order numbers", "no supplier list was given."));
        return Ok(j);
    };
    let t = tab::read(list, END, "supplier list", &[("part", &["part"]), ("supplier", &["supplier"]), ("order number", &["ordernumber"]), ("price", &["price"])])?;
    if t.at.iter().any(Option::is_none) {
        return Err("the supplier list needs the columns part, supplier, order number and price.".into());
    }
    let (mut sum, mut priced) = (0., true);
    for (p, n) in &parts {
        let name = p.name();
        let mut offers = vec![];
        for r in t.rows.iter().filter(|r| t.cell(r, 0).split_whitespace().collect::<Vec<_>>().join(" ").eq_ignore_ascii_case(&name)) {
            if t.cell(r, 2).is_empty() {
                return Err(format!("line {} of the supplier list has no order number.", r.line));
            }
            offers.push((number_cell("price", r.line, t.cell(r, 3))?, t.cell(r, 1), t.cell(r, 2)));
        }
        offers.sort_by(|a, b| a.0.unwrap_or(f64::MAX).total_cmp(&b.0.unwrap_or(f64::MAX)));
        let label = format!("order number of {name}");
        match offers.first() {
            None => {
                priced = false;
                j.checks.push(Check::not_checked(label, "it is not on the supplier list."));
            }
            Some((price, supplier, order)) => {
                match price { Some(v) => sum += v * n, None => priced = false }
                j.checks.push(pass(label, format!("{supplier} {order}{}", price.map_or(", no price".into(), |v| format!(", {} each", number(v))))));
            }
        }
    }
    if priced {
        j.value("price of the set", sum, "");
    }
    j.notes.push("Sizes are nominal ones. Strength class, material and coating are not chosen here: hold the bolt against its load in a sheet.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--grip", "--suppliers"])?;
        let grip = a.get("--grip").map(|g| quantity("--grip", g, Kind::LENGTH).map(|v| v * 1e3)).transpose()?;
        if grip.is_some_and(|g| g <= 0.) {
            return Err("--grip has to be more than 0.".into());
        }
        let list = a.get("--suppliers").map(read_file).transpose()?;
        Ok(work(&a.file, grip, list.as_deref())?.out(a.json))
    };
    done().unwrap_or_else(bad)
}
