//! Row 231: weight growth tracking against a target and a reserve:
//! `statics growth ESTIMATES.csv --growth "estimated=10 percent,calculated=5 percent,weighed=1 percent" --target "1500 kg" --reserve "20 kg" [--mass-unit kg] [--json]`.
//!
//! ```text
//! date,item,maturity,mass (kg)          one estimate of one item on one date, the date as 2026-01-10
//! 2026-01-10,wing,estimated,400         maturity: estimated, calculated or weighed
//! end of the estimates
//! ```
//! The growth allowance is typed for each class of maturity (all three, 0 percent too when it is 0): a weight that is only estimated is expected to
//! grow more than one that was weighed. An item counts with its mass times (1 + the allowance of its maturity). On each date the weight of an item is its
//! estimate of that date; an item that has estimates on an earlier date and none on this one is told as missing, and is not counted as 0:
//! the total of the date is shown with and without its last estimate carried. The result is held against the latest date: the total with growth has to be
//! at most the target (margin target minus total), and at most the target less the reserve (the reserve is held back, margin target minus reserve minus total).
//! If items are missing on the latest date the total of those that are there is a lower bound: it fails if it is over a limit already, and otherwise the
//! check is Not checked. A mass of 0 has to be typed. Two estimates of one item on one date, a maturity that goes back (weighed, then estimated) is told.
//! A column `unit` says the unit of the mass of its row, so pounds and ounces can stand in one table.
//! The trend lists each date with its total and its change. Everything is told in kilograms.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, quantity, read_file, Check};

pub const END: &str = "end of the estimates";
const USAGE: &str = "usage: statics growth ESTIMATES.csv --growth \"estimated=10 percent,calculated=5 percent,weighed=1 percent\" --target \"1500 kg\" --reserve \"20 kg\" [--mass-unit kg] [--json]\n";
const COLS: [(&str, &[&str]); 5] = [("date", &["date", "estimatedate"]), ("item", &["item", "part", "name", "system"]), ("maturity", &["maturity", "status", "basis", "class"]), ("mass", &["mass", "weight"]), ("unit", shared::UNIT_COLUMN)];
const MATURITY: [&str; 3] = ["estimated", "calculated", "weighed"];

struct Est {
    line: usize,
    day: i64,
    date: String,
    item: String,
    maturity: usize,
    mass: f64,
}

fn allowances(s: &str) -> Result<[f64; 3], String> {
    let mut g: [Option<f64>; 3] = [None; 3];
    for part in s.split(',') {
        let Some((k, v)) = part.split_once('=') else { return Err(format!("--growth \"{}\" is not name=value. Write estimated=10 percent,calculated=5 percent,weighed=1 percent (a comma inside a number is not allowed).", part.trim())) };
        let k = k.trim().to_lowercase();
        let Some(i) = MATURITY.iter().position(|m| *m == k) else { return Err(format!("--growth names \"{k}\", which is not a maturity. The classes are estimated, calculated and weighed.")) };
        if g[i].is_some() { return Err(format!("--growth has {k} twice.")) }
        let v = v.trim();
        let num = v.strip_suffix("percent").or_else(|| v.strip_suffix('%')).ok_or_else(|| format!("--growth {k} \"{v}\" has to be a number and the word percent, as in 10 percent."))?;
        let x = shared::plain(num, &format!("--growth {k}"))?;
        if x < 0. || x > 1000. { return Err(format!("--growth {k} \"{v}\" has to be from 0 to 1000 percent.")) }
        g[i] = Some(x / 100.);
    }
    let mut out = [0.; 3];
    for i in 0..3 {
        out[i] = g[i].ok_or_else(|| format!("--growth has no allowance for {}. Type all three; 0 percent if it is 0: nothing is assumed.", MATURITY[i]))?;
    }
    Ok(out)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--growth", "--target", "--reserve", "--mass-unit"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let mu = shared::option_unit("--mass-unit", a.get("--mass-unit"), Kind::MASS)?;
        let Some(gs) = a.get("--growth") else { return Err(format!("--growth is needed: the allowance of each maturity is typed.\n{USAGE}")) };
        let g = allowances(gs)?;
        let Some(ts) = a.get("--target") else { return Err(format!("--target is needed.\n{USAGE}")) };
        let Some(rs) = a.get("--reserve") else { return Err(format!("--reserve is needed (0 kg if there is none): nothing is assumed.\n{USAGE}")) };
        let target = quantity("--target", ts, Kind::MASS)?;
        let reserve = quantity("--reserve", rs, Kind::MASS)?;
        if target <= 0. { return Err("--target has to be more than 0.".into()) }
        if reserve < 0. { return Err("--reserve is below 0.".into()) }
        if reserve >= target { return Err("--reserve is as large as the target or larger: nothing is left for the design.".into()) }
        let text = read_file(&a.file)?;
        let name = a.file.clone();
        let t = tab::read_with(&text, END, "estimates", &COLS, |c| match c { "mass" => &[Kind::MASS], _ => &[] }).map_err(|e| format!("{name}: {e}"))?;
        for (k, c) in COLS.iter().enumerate() {
            if t.at[k].is_none() && c.0 != "unit" { return Err(format!("{name}: the column \"{}\" is missing.", c.0)) }
        }
        let unit = shared::col_unit(&t, 3, &mu).map_err(|e| format!("{name}: {e}"))?;
        let mut rows: Vec<Est> = vec![];
        for r in &t.rows {
            let at = |m: String| format!("{name}: line {}: {m}", r.line);
            let (ds, item, ms, mass_s) = (t.cell(r, 0), t.cell(r, 1), t.cell(r, 2).to_lowercase(), t.cell(r, 3));
            let day = shared::date("date", ds).map_err(&at)?;
            if item.is_empty() { return Err(at("the item name is blank.".into())) }
            let Some(maturity) = MATURITY.iter().position(|m| *m == ms) else { return Err(at(format!("the maturity \"{ms}\" is not estimated, calculated or weighed."))) };
            if mass_s.is_empty() { return Err(at("the mass is blank. A blank is not 0: type 0 if the item is gone.".into())) }
            let mass = shared::mass_said(mass_s, t.cell(r, 4), true, &unit, "--mass-unit kg").map_err(&at)?;
            if mass < 0. { return Err(at(format!("the mass \"{mass_s}\" is negative."))) }
            if let Some(p) = rows.iter().find(|p| p.day == day && p.item.eq_ignore_ascii_case(item)) { return Err(at(format!("\"{item}\" has an estimate for {ds} in line {} already.", p.line))) }
            rows.push(Est { line: r.line, day, date: ds.to_string(), item: item.to_string(), maturity, mass });
        }
        let mut days: Vec<i64> = rows.iter().map(|r| r.day).collect();
        days.sort();
        days.dedup();
        let mut items: Vec<String> = vec![];
        for r in &rows { if !items.iter().any(|i| i.eq_ignore_ascii_case(&r.item)) { items.push(r.item.clone()) } }
        let mut notes: Vec<String> = vec![];
        for it in &items {
            let mut mine: Vec<&Est> = rows.iter().filter(|r| r.item.eq_ignore_ascii_case(it)).collect();
            mine.sort_by_key(|r| r.day);
            for w in mine.windows(2) {
                if w[1].maturity < w[0].maturity { notes.push(format!("{it}: the maturity goes back from {} ({}) to {} ({}).", MATURITY[w[0].maturity], w[0].date, MATURITY[w[1].maturity], w[1].date)) }
            }
        }
        // The trend: on each date the estimate of each item, and the items that have none on that date.
        struct Point { date: String, present: usize, missing: Vec<String>, base: f64, total: f64, carried: f64 }
        let mut trend: Vec<Point> = vec![];
        for &d in &days {
            let (mut present, mut missing, mut base, mut total, mut carried) = (0usize, vec![], 0., 0., 0.);
            for it in &items {
                let latest = rows.iter().filter(|r| r.item.eq_ignore_ascii_case(it) && r.day <= d).max_by_key(|r| r.day);
                let Some(e) = latest else { continue };
                if e.day == d {
                    present += 1;
                    base += e.mass;
                    total += e.mass * (1. + g[e.maturity]);
                } else {
                    missing.push(format!("{} (last estimate {}, {} kg)", it, e.date, number(e.mass)));
                    carried += e.mass * (1. + g[e.maturity]);
                }
            }
            let date = rows.iter().find(|r| r.day == d).map(|r| r.date.clone()).unwrap_or_default();
            trend.push(Point { date, present, missing, base, total, carried });
        }
        let last = trend.last().ok_or_else(|| "there is no estimate.".to_string())?;
        let mut checks: Vec<Check> = vec![];
        for (label, limit) in [("against the target", target), ("with the reserve held back", target - reserve)] {
            if last.missing.is_empty() {
                checks.push(Check::at_most(format!("{label}, on {}", last.date), last.total, limit, "kg", format!("the total with growth is {} kg, the limit {} kg", number(last.total), number(limit))));
            } else if last.total > limit {
                checks.push(Check::at_most(format!("{label}, on {}", last.date), last.total, limit, "kg", format!("the items that have an estimate on {} already weigh {} kg with growth, over the limit of {} kg; {} item{} missing on that date and are not counted", last.date, number(last.total), number(limit), last.missing.len(), if last.missing.len() == 1 { " is" } else { "s are" })));
            } else {
                checks.push(Check::not_checked(format!("{label}, on {}", last.date), format!("{} item{} no estimate on {}: {}. The items that are there weigh {} kg with growth; with the last estimate of the missing ones the total would be {} kg. A missing item is not 0 and is not assumed.", last.missing.len(), if last.missing.len() == 1 { " has" } else { "s have" }, last.date, last.missing.join(", "), number(last.total), number(last.total + last.carried))));
            }
        }
        let code = verdict::code(&checks);
        let mut o = format!("Weight growth: {} dates, {} items; growth allowance (typed) estimated {} percent, calculated {} percent, weighed {} percent; target {} kg, reserve {} kg\n", trend.len(), items.len(), number(g[0] * 100.), number(g[1] * 100.), number(g[2] * 100.), number(target), number(reserve));
        let mut prev: Option<f64> = None;
        for p in &trend {
            let all = p.total + p.carried;
            let change = prev.map_or(String::new(), |q| format!(", change {}{} kg", if all - q >= 0. { "+" } else { "" }, number(all - q)));
            o += &format!("{}: {} items, {} kg without growth, {} kg with growth{}{}\n", p.date, p.present, number(p.base), number(p.total), if p.missing.is_empty() { String::new() } else { format!(" ({} kg with the last estimate of the missing items carried)", number(all)) }, change);
            if !p.missing.is_empty() { o += &format!("  missing on {}: {}\n", p.date, p.missing.join(", ")) }
            prev = Some(all);
        }
        notes.iter().for_each(|n| o += &format!("Note: {n}\n"));
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "mass_unit": "kg", "target": target, "reserve": reserve,
            "allowance": {"estimated": g[0], "calculated": g[1], "weighed": g[2]},
            "trend": trend.iter().map(|p| json!({"date": p.date, "items_with_an_estimate": p.present, "missing": p.missing, "mass_without_growth": p.base, "total_with_growth": p.total, "total_with_missing_carried": p.total + p.carried})).collect::<Vec<_>>(),
            "notes": notes, "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
