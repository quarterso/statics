//! Rows 169 and 170: design and test factors by class of hardware, with the source of each, and the fitting, bearing and casting
//! factors on top: `statics factors PARTS.csv --factors FACTORS.csv --class NAME [--json]`.
//!
//! ```text
//! FACTORS.csv                                        PARTS.csv
//! class,kind,factor,source                           part,limit (kN),ultimate (kN),yield (kN),special
//! flight,ultimate,1.4,our structures manual 3.2      bracket,10,20,15,fitting
//! flight,yield,1.25,our structures manual 3.2        panel,10,20,15,none
//! flight,proof,1.1,our structures manual 3.3         end of the parts
//! flight,test,1.4,our structures manual 3.3
//! flight,fitting,1.15,our structures manual 3.5
//! end of the factors
//! ```
//! No factor is built in: each is a row of your table with its source, and the source is printed with the answer.
//! Kinds: ultimate, yield, proof, test, fitting, bearing, casting. `limit` is the limit load or stress, `ultimate` and `yield` the
//! allowables in the same kind of unit, `special` is none or fitting, bearing, casting joined by + .
//! Ultimate: limit x ultimate factor x special against the ultimate allowable. Where several special factors apply only the largest is
//! used (as 14 CFR 25.619 does, from memory, not opened). Yield: limit x yield factor against the yield allowable. Proof: limit x proof
//! factor has to stay at or under yield. Test: the test load is given and held against the ultimate allowable. MS = allowable / load - 1.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::roundout::{answer, Out};
use crate::shared::{cell, plain};
use crate::tab;
use crate::verdict::{bad, parse_args, read_file, Check};

pub const END: &str = "end of the factors";
pub const END_PARTS: &str = "end of the parts";
const USAGE: &str = "usage: statics factors PARTS.csv --factors FACTORS.csv --class NAME [--json]\n";
const KINDS: [&str; 7] = ["ultimate", "yield", "proof", "test", "fitting", "bearing", "casting"];
const UNITS: [Kind; 3] = [Kind::FORCE, Kind::PRESSURE, Kind::MOMENT];
const FACTOR_COLUMNS: [(&str, &[&str]); 4] = [("class", &["class", "hardwareclass"]), ("kind", &["kind", "type"]), ("factor", &["factor", "value"]), ("source", &["source", "reference"])];
const PART_COLUMNS: [(&str, &[&str]); 5] = [("part", &["part", "item"]), ("limit", &["limit", "limitload", "limitstress"]), ("ultimate", &["ultimate", "ultimateallowable"]), ("yield", &["yield", "yieldallowable"]), ("special", &["special", "specialfactors"])];

type Factor = Option<(f64, String)>;

fn factors(text: &str, class: &str) -> Result<[Factor; 7], String> {
    let t = tab::read(text, END, "factor table", &FACTOR_COLUMNS)?;
    let mut out: [Factor; 7] = Default::default();
    let mut classes = vec![];
    for r in &t.rows {
        let c = t.cell(r, 0);
        if !classes.contains(&c.to_string()) {
            classes.push(c.to_string());
        }
        let kind = t.cell(r, 1).to_lowercase();
        let Some(k) = KINDS.iter().position(|k| *k == kind) else { return Err(format!("line {}: the kind \"{kind}\" is not known: {}.", r.line, KINDS.join(", "))) };
        let v = plain(t.cell(r, 2), "factor").map_err(|e| format!("line {}: {e}", r.line))?;
        if v < 1. {
            return Err(format!("line {}: a factor of {} is under 1.", r.line, number(v)));
        }
        let source = t.cell(r, 3);
        if crate::shop::says_nothing(source) {
            return Err(format!("line {}: the factor has no source. Say where it comes from.", r.line));
        }
        if c.eq_ignore_ascii_case(class) {
            if out[k].is_some() {
                return Err(format!("line {}: class {class} has two {kind} factors.", r.line));
            }
            out[k] = Some((v, source.to_string()));
        }
    }
    if out.iter().all(Option::is_none) {
        return Err(format!("the factor table has no class \"{class}\". It has: {}.", classes.join(", ")));
    }
    Ok(out)
}

fn run(parts: &str, table: &str, class: &str) -> Result<Out, String> {
    let f = factors(table, class)?;
    let t = tab::read_with(parts, END_PARTS, "parts table", &PART_COLUMNS, |c| if ["limit", "ultimate", "yield"].contains(&c) { &UNITS } else { &[] })?;
    let mut o = Out { title: format!("factors of class {class}"), ..Out::default() };
    let mut used = vec![];
    for (k, v) in KINDS.iter().zip(&f) {
        if let Some((v, s)) = v {
            o.lines.push(format!("{k} factor {}: {s}", number(*v)));
            used.push(json!({"kind": k, "factor": v, "source": s}));
        }
    }
    o.put("factors", json!(used));
    let mut list = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0).to_string();
        if name.is_empty() {
            return Err(format!("line {}: the part has no name.", r.line));
        }
        // The kind of unit of the row is that of its limit load.
        let text = t.cell(r, 1);
        let unit = t.units[1].clone();
        let kind = UNITS.iter().find(|k| cell(text, **k, &unit, "limit", "a heading unit").is_ok()).copied().ok_or_else(|| format!("line {}: {}", r.line, cell(text, Kind::FORCE, &unit, "limit", "a unit in the heading").err().unwrap_or_default()))?;
        let value = |col: usize, what: &str| -> Result<Option<f64>, String> {
            let s = t.cell(r, col);
            if s.is_empty() {
                return Ok(None);
            }
            let v = cell(s, kind, &t.units[col], what, "a unit in the heading").map_err(|e| format!("line {}: {e}", r.line))?;
            if v <= 0. {
                return Err(format!("line {}: the {what} has to be more than 0.", r.line));
            }
            Ok(Some(v))
        };
        let limit = value(1, "limit")?.ok_or_else(|| format!("line {}: the limit is blank.", r.line))?;
        let (ult, yld) = (value(2, "ultimate allowable")?, value(3, "yield allowable")?);
        let special = t.cell(r, 4).to_lowercase();
        let mut extra: Option<(f64, &str)> = Some((1., "none"));
        let mut missing = None;
        match special.as_str() {
            "" => missing = Some("the column special is blank: say none, or fitting, bearing, casting.".to_string()),
            "none" => {}
            s => {
                for word in s.split('+').map(str::trim) {
                    let Some(k) = KINDS.iter().position(|k| *k == word).filter(|k| *k >= 4) else { return Err(format!("line {}: special \"{word}\" is not known: none, fitting, bearing, casting.", r.line)) };
                    match &f[k] {
                        Some((v, _)) => if extra.is_some_and(|e| *v >= e.0) { extra = Some((*v, KINDS[k])) },
                        None => missing = Some(format!("class {class} has no {word} factor in the table.")),
                    }
                }
            }
        }
        if missing.is_some() {
            extra = None;
        }
        let mut row = serde_json::Map::new();
        row.insert("part".into(), json!(name));
        let judge = |what: &str, factor: &Factor, extra: f64, allow: Option<f64>, allow_name: &str| -> (Check, Option<f64>) {
            let label = format!("{name}: {what}");
            let Some((k, _)) = factor else { return (Check::not_checked(label, format!("class {class} has no {what} factor in the table.")), None) };
            let load = limit * k * extra;
            let Some(a) = allow else { return (Check::not_checked(label, format!("there is no {allow_name} allowable.")), Some(load)) };
            (Check::with_margin(label, a / load - 1., 1., "MS", format!("{} x {}{} = {} against {}", number(limit), number(*k), if extra == 1. { String::new() } else { format!(" x {}", number(extra)) }, number(load), number(a))), Some(load))
        };
        for (what, k, a, an, on_top) in [("ultimate", 0, ult, "ultimate", true), ("yield", 1, yld, "yield", false), ("proof", 2, yld, "yield", false), ("test", 3, ult, "ultimate", false)] {
            if on_top && missing.is_some() {
                o.checks.push(Check::not_checked(format!("{name}: {what}"), missing.clone().unwrap_or_default()));
                continue;
            }
            let (c, load) = judge(what, &f[k], if on_top { extra.map_or(1., |e| e.0) } else { 1. }, a, an);
            row.insert(format!("{what}_load_si"), json!(load));
            o.checks.push(c);
        }
        if let Some((v, what)) = extra {
            row.insert("special_factor".into(), json!(v));
            row.insert("special_used".into(), json!(what));
        }
        list.push(serde_json::Value::Object(row));
    }
    if list.is_empty() {
        return Err("the parts table has no part.".into());
    }
    o.put("parts", json!(list));
    o.notes.push("Loads are in N, N·m or Pa. The special factor goes on the ultimate load only, the largest one where several apply.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--factors", "--class"]) { Ok(a) => a, Err(e) => return bad(e) };
    let (Some(table), Some(class)) = (a.get("--factors"), a.get("--class")) else { return bad(format!("--factors and --class are needed.\n{USAGE}")) };
    answer(read_file(&a.file).and_then(|p| run(&p, &read_file(table)?, class)), a.json)
}
