//! Row 205: frequency separation of the modes of parts from an excitation:
//! `statics separate MODES.csv --excitation EXCITATION.csv --separation "15 percent" --complete-to "2000 Hz" [--json]`.
//! This is the table form of the forcing-frequency rule that `statics natural` applies to the modes it works out itself (a mode has to be at or below
//! forcing x (1 - separation) or at or above forcing x (1 + separation)); here the modes are typed or come from a solver, and the forcing is a band.
//!
//! ```text
//! part,mode,frequency (Hz)               the modes of the parts (typed, or from a solver); mode may be left out
//! bracket,1,150
//! end of the modes
//!
//! name,from,to,orders                    the excitation: a band of frequencies or a speed range, with the orders that act (1x, 2x, blade pass)
//! engine,3000 rpm,6000 rpm,1x|2x|5x      5x is the blade pass of a rotor of 5 blades: the person types the number
//! launch,20 Hz,40 Hz,1                   a band of frequencies is a range with order 1
//! end of the excitation
//! ```
//! `from` and `to` are frequencies or speeds (Hz, kHz or rpm, each with its unit); the band of an order is from x order to x order, in Hz. A speed range is
//! swept over: a mode anywhere in the band of any order is hit. The separation is typed in percent (0 percent too when it is 0): the forbidden zone of a band
//! is from (1 - s) x its lower edge to (1 + s) x its upper edge. A mode passes outside the zone and exactly on its edge; the margin is the distance beyond the
//! nearest edge of the zone in Hz. Inside the zone it fails, with the margin as a negative depth, and says whether the mode is in the band itself or only in its
//! separation margin. One check for each mode and excitation row, with the worst order named.
//! `--complete-to` is the frequency up to which the modes of every part are all in the list. A zone that reaches above it cannot be judged: modes that nobody
//! listed may lie in it. That check is Not checked (and a mode that is in the zone already fails all the same). Nothing is read from a standard: every
//! number is typed.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, quantity, read_file, Check};

pub const END_MODES: &str = "end of the modes";
pub const END_EXCITATION: &str = "end of the excitation";
const USAGE: &str = "usage: statics separate MODES.csv --excitation EXCITATION.csv --separation \"15 percent\" --complete-to \"2000 Hz\" [--json]\n";
const MODE_COLS: [(&str, &[&str]); 3] = [("part", &["part", "name", "body"]), ("mode", &["mode", "modenumber", "no"]), ("freq", &["frequency", "freq", "f", "naturalfrequency"])];
const EX_COLS: [(&str, &[&str]); 4] = [("name", &["name", "source", "excitation"]), ("from", &["from", "low", "lower", "min"]), ("to", &["to", "high", "upper", "max"]), ("orders", &["orders", "order", "harmonics"])];

struct Mode {
    part: String,
    mode: String,
    f: f64,
}

struct Band {
    name: String,
    lo: f64,
    hi: f64,
    orders: Vec<f64>,
}

fn orders(s: &str) -> Result<Vec<f64>, String> {
    let w = shared::words(s);
    if w.is_empty() { return Err("the orders are blank. A blank is not order 1: write 1.".into()) }
    let mut out = vec![];
    for t in w {
        let n = t.trim_end_matches(['x', 'X']);
        let v = shared::plain(n, "order").map_err(|e| format!("{e} (orders are numbers divided by |, as in 1x|2x|5x)"))?;
        if v <= 0. { return Err(format!("the order \"{t}\" is 0 or negative.")) }
        out.push(v);
    }
    Ok(out)
}

fn percent(s: &str) -> Result<f64, String> {
    let t = s.trim();
    let n = t.strip_suffix("percent").or_else(|| t.strip_suffix('%')).ok_or_else(|| format!("--separation \"{t}\" has to be a number and the word percent, as in 15 percent."))?;
    let v = shared::plain(n, "--separation")?;
    if !(0. ..100.).contains(&v) { return Err(format!("--separation \"{t}\" has to be from 0 up to 100 percent.")) }
    Ok(v / 100.)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--excitation", "--separation", "--complete-to"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let Some(ef) = a.get("--excitation") else { return Err(format!("--excitation EXCITATION.csv is needed.\n{USAGE}")) };
        let Some(ss) = a.get("--separation") else { return Err(format!("--separation is needed: the separation in percent is typed, nothing is assumed.\n{USAGE}")) };
        let Some(cs) = a.get("--complete-to") else { return Err(format!("--complete-to is needed: the frequency up to which the list holds every mode of every part.\n{USAGE}")) };
        let s = percent(ss)?;
        let complete = quantity("--complete-to", cs, Kind::RATE)?;
        if complete <= 0. { return Err("--complete-to has to be more than 0.".into()) }
        let mt = tab::read_with(&read_file(&a.file)?, END_MODES, "modes file", &MODE_COLS, |c| match c { "freq" => &[Kind::RATE], _ => &[] }).map_err(|e| format!("{}: {e}", a.file))?;
        if mt.at[0].is_none() || mt.at[2].is_none() { return Err(format!("{}: the modes file needs the columns part and frequency.", a.file)) }
        let unit = shared::col_unit(&mt, 2, &None).map_err(|e| format!("{}: {e}", a.file))?;
        let mut modes: Vec<Mode> = vec![];
        for r in mt.rows.iter() {
            let at = |m: String| format!("{}: line {}: {m}", a.file, r.line);
            let part = mt.cell(r, 0);
            if part.is_empty() { return Err(at("the part name is blank.".into())) }
            let mode = if mt.cell(r, 1).is_empty() { format!("{}", modes.iter().filter(|m| m.part.eq_ignore_ascii_case(part)).count() + 1) } else { mt.cell(r, 1).to_string() };
            if modes.iter().any(|m| m.part.eq_ignore_ascii_case(part) && m.mode.eq_ignore_ascii_case(&mode)) { return Err(at(format!("mode {mode} of {part} is there twice."))) }
            if mt.cell(r, 2).is_empty() { return Err(at("the frequency is blank. A blank is not 0.".into())) }
            let f = shared::cell(mt.cell(r, 2), Kind::RATE, &unit, "frequency", "a unit in the heading").map_err(&at)?;
            if f <= 0. { return Err(at("the frequency is 0 or negative.".into())) }
            modes.push(Mode { part: part.to_string(), mode, f });
        }
        let et = tab::read_with(&read_file(ef)?, END_EXCITATION, "excitation file", &EX_COLS, |_| &[]).map_err(|e| format!("{ef}: {e}"))?;
        if et.at.iter().any(|x| x.is_none()) { return Err(format!("{ef}: the excitation file needs the columns name, from, to and orders.")) }
        let mut bands: Vec<Band> = vec![];
        for r in &et.rows {
            let at = |m: String| format!("{ef}: line {}: {m}", r.line);
            let name = et.cell(r, 0);
            if name.is_empty() { return Err(at("the name is blank.".into())) }
            if bands.iter().any(|b| b.name.eq_ignore_ascii_case(name)) { return Err(at(format!("\"{name}\" is there twice."))) }
            let (lo, hi) = (shared::cell(et.cell(r, 1), Kind::RATE, &None, "from", "a unit in the cell").map_err(&at)?, shared::cell(et.cell(r, 2), Kind::RATE, &None, "to", "a unit in the cell").map_err(&at)?);
            if lo <= 0. || hi <= 0. { return Err(at("the speeds and frequencies have to be more than 0.".into())) }
            if lo > hi { return Err(at("from is above to.".into())) }
            bands.push(Band { name: name.to_string(), lo, hi, orders: orders(et.cell(r, 3)).map_err(&at)? });
        }
        // With nothing on one side nothing is held apart, and that is no pass.
        if modes.is_empty() { return Err(format!("{}: the modes file has a heading and no mode.", a.file)) }
        if bands.is_empty() { return Err(format!("{ef}: the excitation file has a heading and no excitation.")) }
        let mut checks: Vec<Check> = vec![];
        let hz = |v: f64| format!("{} Hz", number(v));
        for b in &bands {
            // The zone of each order: a mode in it is too near.
            for m in &modes {
                let (mut worst, mut why, mut worst_order) = (f64::INFINITY, String::new(), 0.);
                for &o in &b.orders {
                    let (lo, hi) = (b.lo * o, b.hi * o);
                    let (zlo, zhi) = (lo * (1. - s), hi * (1. + s));
                    let (margin, text) = if m.f >= zhi { (m.f - zhi, format!("above the zone {}..{}", hz(zlo), hz(zhi))) }
                        else if m.f <= zlo { (zlo - m.f, format!("below the zone {}..{}", hz(zlo), hz(zhi))) }
                        else if m.f > lo && m.f < hi { (-(m.f - zlo).min(zhi - m.f), format!("inside the band {}..{} itself", hz(lo), hz(hi))) }
                        else { (-(m.f - zlo).min(zhi - m.f), format!("outside the band {}..{} but inside its separation margin (zone {}..{})", hz(lo), hz(hi), hz(zlo), hz(zhi))) };
                    if margin < worst { worst = margin; why = text; worst_order = o }
                }
                let name = format!("{} mode {} ({}) against {}", m.part, m.mode, hz(m.f), b.name);
                checks.push(Check::with_margin(name, worst, hz_scale(m.f), "Hz", format!("worst at order {}: {}; separation {} percent", number(worst_order), why, number(s * 100.))));
            }
            let top = b.hi * b.orders.iter().cloned().fold(0., f64::max) * (1. + s);
            if top > complete * (1. + 1e-12) {
                checks.push(Check::not_checked(format!("modes above {} against {}", hz(complete), b.name), format!("the zone of {} reaches {}, above the {} up to which the list holds every mode: a mode that was not listed may lie in it", b.name, hz(top), hz(complete))));
            }
        }
        let code = verdict::code(&checks);
        let mut o = format!("Frequency separation: {} modes of {} parts against {} excitations, separation {} percent, modes listed up to {}\n", modes.len(), { let mut p: Vec<String> = modes.iter().map(|m| m.part.to_lowercase()).collect(); p.sort(); p.dedup(); p.len() }, bands.len(), number(s * 100.), hz(complete));
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "frequency_unit": "Hz", "separation": s, "complete_to": complete, "modes": modes.len(), "excitations": bands.len(), "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}

/// A scale for the 12-digit tolerance of a margin: the frequency of the mode.
fn hz_scale(f: f64) -> f64 {
    f
}
