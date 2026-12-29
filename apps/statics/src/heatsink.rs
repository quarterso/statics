//! Row 144: the choice of a heat sink from the power, the air and the allowed temperature:
//! `statics heatsink SINKS.csv --power "20 W" --ambient "40 C" --limit "125 C" --other "1.5 K/W" --airflow "2 m/s" [--rows N] [--json]`.
//!
//! The largest total resistance from the part to the air is (limit - ambient) / power. What is left for the sink is that minus `--other`,
//! the resistances in the row with the sink (junction to case, case to sink: typed, 0 K/W when there are none). Each sink of the table is
//! then held against it: the part is at ambient + power · (other + R_sink), it passes when that is at most the limit (exactly at the limit
//! passes), and the margin is the limit minus that temperature, in K. Every quantity is typed with its unit (W, K or C or F, K/W or C/W,
//! and the air flow in m/s or m3/s or the like): nothing is taken for a missing unit.
//! The table has the columns `name` (also sink, model, part, item), `resistance` (also rth, rsa; K/W or C/W in the heading or in each cell)
//! and `airflow` (also flow, speed, velocity; with its unit in the heading or in each cell), ending with `end of the sinks` or with --rows N.
//! The resistance of a sink holds at one air flow, and it is much larger at a lower one: a sink whose air flow is not the one that was
//! asked for (--airflow), or that has none, or no resistance, is Not checked, never passed and never scaled. A name twice, a word or a
//! decimal comma in a number, or a resistance of 0 or less refuses the file with its line. Natural convection is written as 0 m/s.
//! The resistance of a sink also depends on its position and on the temperature; the value of the table is used as it was typed.

use std::collections::BTreeMap;

use quarter_units::{number, read, units, Kind};
use serde_json::json;

use crate::heat::{self, c, read_table, rows_option};
use crate::margins::Say;
use crate::verdict::{self, bad, parse_args, pretty, quantity, Check};

pub const END: &str = "end of the sinks";
const MOST_SHOWN: usize = 200;
const USAGE: &str = "usage: statics heatsink SINKS.csv --power \"20 W\" --ambient \"40 C\" --limit \"125 C\" --other \"1.5 K/W\" --airflow \"2 m/s\" [--rows N] [--json]\n";
const COLUMNS: [(&str, &[&str]); 3] = [("name", &["name", "sink", "model", "part", "item", "partname"]), ("resistance", &["resistance", "rth", "rsa", "thermalresistance", "rthsa", "rthermal"]), ("airflow", &["airflow", "flow", "speed", "velocity", "airspeed"])];

fn flow_kinds() -> [Kind; 2] {
    [Kind::SPEED, units("m3/s").map_or(Kind::SPEED, |u| u.1)]
}

/// An air flow in SI, as speed or as volume flow: the kind is the one that parses.
fn airflow(text: &str, plain: &str) -> Result<(f64, Kind), String> {
    let mut first = None;
    for k in flow_kinds() {
        match read(text, k, plain) {
            Ok(v) => return Ok((v, k)),
            Err(e) => {
                if first.is_none() {
                    first = Some(e);
                }
            }
        }
    }
    Err(first.unwrap_or_default())
}

pub struct Sink {
    pub name: String,
    pub line: usize,
    pub check: Check,
    pub resistance: Option<f64>,
    pub temp: Option<f64>,
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let a = match parse_args(argv, USAGE, &["--power", "--ambient", "--limit", "--other", "--airflow", "--rows"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let need = |k: &str| a.get(k).ok_or_else(|| format!("{k} is not given. Nothing is taken for it.\n{USAGE}"));
    let go = || -> Result<(String, i32), String> {
        let power = quantity("--power", need("--power")?, Kind::POWER)?;
        if power <= 0. {
            return Err("--power has to be more than 0. A 0 may mean that nobody entered it.".into());
        }
        let ambient = heat::temperature(need("--ambient")?, None).map_err(|e| format!("--ambient: {e}"))?;
        let limit = heat::temperature(need("--limit")?, None).map_err(|e| format!("--limit: {e}"))?;
        if limit <= ambient {
            return Err("the limit of the part is not above the air around it, so it cannot carry any power.".into());
        }
        let (_, rk) = units("K/W").ok_or("internal: K/W")?;
        let other = quantity("--other", need("--other")?, rk)?;
        if other < 0. {
            return Err("--other is below 0.".into());
        }
        let (want_flow, want_kind) = {
            let t = need("--airflow")?;
            let has_unit = t.chars().any(|ch| ch.is_alphabetic());
            if !has_unit {
                return Err(format!("--airflow \"{t}\" has no unit. Say m/s or m3/s: nothing is taken for a missing one."));
            }
            airflow(t, "").map_err(|e| format!("--airflow \"{t}\": {e}"))?
        };
        if want_flow < 0. {
            return Err("--airflow is below 0.".into());
        }
        let rows = rows_option(a.get("--rows"))?;
        let text = verdict::read_file(&a.file)?;
        let t = read_table(&text, END, "table of sinks", &COLUMNS, rows, false).map_err(|e| format!("{}: {e}", a.file))?;
        for (k, col) in COLUMNS.iter().enumerate() {
            if t.at[k].is_none() {
                return Err(format!("{}: the column \"{}\" is missing.", a.file, col.0));
            }
        }
        let rise = limit - ambient;
        let allowed_total = rise / power;
        let allowed_sink = allowed_total - other;
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut sinks: Vec<Sink> = vec![];
        for r in &t.rows {
            let name = t.cell(r, 0).to_string();
            if name.is_empty() {
                return Err(format!("{}: line {}: the name of the sink is blank.", a.file, r.line));
            }
            if let Some(first) = seen.insert(name.to_lowercase(), r.line) {
                return Err(format!("{}: line {}: the sink {name} is there twice (line {first} and line {}).", a.file, r.line, r.line));
            }
            let (rc, fc) = (t.cell(r, 1), t.cell(r, 2));
            let not = |why: String| Sink { name: name.clone(), line: r.line, check: Check::not_checked(&name, why), resistance: None, temp: None };
            if rc.is_empty() {
                sinks.push(not("its resistance is blank. A blank is not 0 and no value is made up.".into()));
                continue;
            }
            let res = match t.units[1].as_deref() {
                Some(u) => read(rc, rk, u),
                None => quantity("the resistance", rc, rk),
            }
            .map_err(|e| format!("{}: line {}: the resistance of {name}: {e}", a.file, r.line))?;
            if res <= 0. {
                return Err(format!("{}: line {}: the resistance of {name} has to be more than 0.", a.file, r.line));
            }
            if fc.is_empty() {
                sinks.push(not(format!("its air flow is blank, so it is not known at which air flow its {} K/W holds.", number(res))));
                continue;
            }
            let (f, k) = airflow(fc, t.units[2].as_deref().unwrap_or("")).map_err(|e| format!("{}: line {}: the air flow of {name} \"{fc}\": {e}", a.file, r.line))?;
            if f < 0. {
                return Err(format!("{}: line {}: the air flow of {name} is below 0.", a.file, r.line));
            }
            if k != want_kind {
                sinks.push(not(format!("its air flow \"{fc}\" is of another kind than the one asked for (speed or volume flow): the two cannot be compared without the size of the duct.")));
                continue;
            }
            if (f - want_flow).abs() > 1e-9 * f.abs().max(want_flow.abs()) {
                sinks.push(not(format!("its {} K/W is for an air flow of {fc}, not for the {} that was asked for. A resistance is not carried over to another air flow.", number(res), a.get("--airflow").unwrap_or(""))));
                continue;
            }
            let tj = ambient + power * (other + res);
            let detail = format!("{} K/W (needs at most {} K/W); the part at {} C", number(res), number(allowed_sink), number(c(tj)));
            sinks.push(Sink { name: name.clone(), line: r.line, check: Check::at_most(&name, tj, limit, "K", detail), resistance: Some(res), temp: Some(tj) });
        }
        let checks: Vec<Check> = sinks.iter().map(|s| s.check.clone()).collect();
        let code = verdict::code(&checks);
        let rank = |s: &Sink| match s.check.say {
            Say::Fail => 2,
            Say::NotChecked => 1,
            Say::Pass => 0,
        };
        let mut order: Vec<&Sink> = sinks.iter().collect();
        // The sinks that pass come first, the best margin at the top: this is a choice, so what can be chosen is shown first.
        order.sort_by(|x, y| rank(x).cmp(&rank(y)).then(y.check.margin.unwrap_or(f64::NEG_INFINITY).total_cmp(&x.check.margin.unwrap_or(f64::NEG_INFINITY))));
        let notes = ["Method: the part is at ambient + power · (other resistances + sink resistance). The sink resistances are those of the table, each at its own air flow; a sink at another air flow is Not checked.", "A resistance also depends on the position and the temperature of the sink, and the heat of other parts on it is not here (use `statics thermal` for that)."];
        let pass = checks.iter().filter(|c| c.say == Say::Pass).count();
        if a.json {
            let list: Vec<_> = order
                .iter()
                .map(|s| json!({"sink": s.name, "line": s.line, "result": verdict::word(s.check.say), "resistance_k_per_w": s.resistance, "part_temperature_c": s.temp.map(c), "margin_k": s.check.margin, "not_checked": if s.check.say == Say::NotChecked { Some(s.check.detail.clone()) } else { None }}))
                .collect();
            let v = json!({"result": verdict::result_word(code), "exit": code, "power_w": power, "ambient_c": c(ambient), "limit_c": c(limit), "allowed_rise_k": rise, "largest_total_resistance_k_per_w": allowed_total, "other_resistance_k_per_w": other,
                "largest_sink_resistance_k_per_w": allowed_sink, "sinks": list, "sinks_that_pass": pass, "notes": notes});
            let (o, _, _) = pretty(&v, code);
            return Ok((o, code));
        }
        let mut s = format!("Heat sink for {} W, air {} C, limit {} C (allowed rise {} K)\nLargest resistance from the part to the air: {} K/W; other resistances in the row {} K/W; so the sink may have at most {} K/W{}\n", number(power), number(c(ambient)), number(c(limit)), number(rise), number(allowed_total), number(other), number(allowed_sink), if allowed_sink <= 0. { " (no sink can do it)" } else { "" });
        s += &format!("{} sinks: {pass} pass, {} fail, {} not checked\n", sinks.len(), checks.iter().filter(|c| c.say == Say::Fail).count(), checks.iter().filter(|c| c.say == Say::NotChecked).count());
        for x in order.iter().take(MOST_SHOWN) {
            s += &verdict::check_line(&x.check);
        }
        if order.len() > MOST_SHOWN {
            s += &format!("and {} more: use --json for all of them\n", order.len() - MOST_SHOWN);
        }
        notes.iter().for_each(|n| s += &format!("{n}\n"));
        Ok((s, code))
    };
    match go() {
        Ok((o, code)) => (o, String::new(), code),
        Err(e) => bad(e),
    }
}
