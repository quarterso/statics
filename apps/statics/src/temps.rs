//! Rows 140 and 141: the peak temperature of each part in a solver export, against the limit of that part with a margin that is typed:
//! `statics temps EXPORT --margin "10 K" (--limits LIMITS.csv | --limit "125 C" | --limit "NAME=125 C" ...) [--unit U] [--rows N] [--json]`.
//!
//! The export is a table (comma, semicolon, tab or plain columns; a line that begins with # is a note) with the columns `part` (also name,
//! region, body, set, component, item; it may be left out when the export is of one part), `temperature` (also temp, value; the unit in the
//! heading as "Temperature (C)", in each cell as "85 C", or `--unit`, never two of them) and, if the solver writes them, `node` and `time`
//! (also step, increment, case). It ends with the line `end of the export`, or the person says `--rows N`, the number of rows that the
//! solver reported: a file without either is refused, because a cut file would show a lower peak and pass. A blank, a word, NaN, a decimal
//! comma or a temperature below absolute zero in the temperature column refuses the file with its line; the same node of a part at the same
//! time twice is refused with both lines. Units are K, C and F, each with its zero: 0 C is 273.15 K, 32 F is 273.15 K.
//! The limits are a table of `part` and `limit` ending with the line `end of the limits`, or typed with --limit (once without a name for an
//! export with no part column, or as NAME=value). The margin is typed too, in K, C or F as a step of temperature (5 C is 5 K), and 0 is a
//! value that has to be typed: a part passes when peak + margin <= limit, exactly at that value it passes, and the margin that is shown is
//! limit - peak - margin, in K. A part of the export with no limit, and a limit with no part in the export, are Not checked, never fine.
//! Other columns (coordinates, flux) are left out and told. An export with one and the same value everywhere is Not checked: a solve that did
//! not run looks like that.
//! The peak is the largest value that the file holds for the part. A peak between nodes, or at a time the export does not have, is not seen.

use std::collections::BTreeMap;

use serde_json::json;

use crate::heat::{self, c, read_table, rows_option};
use crate::margins::Say;
use crate::verdict::{self, bad, pretty, Check};

pub const END: &str = "end of the export";
pub const END_LIMITS: &str = "end of the limits";
const MOST_SHOWN: usize = 200;
const USAGE: &str = "usage: statics temps EXPORT --margin \"10 K\" (--limits LIMITS.csv | --limit \"125 C\" | --limit \"NAME=125 C\" ...) [--unit U] [--rows N] [--json]\n";

#[derive(Debug, Clone)]
pub struct Peak {
    pub name: String,
    pub peak: f64,
    pub line: usize,
    pub node: String,
    pub time: String,
    pub values: usize,
}

const EXPORT_COLUMNS: [(&str, &[&str]); 4] = [
    ("part", &["part", "name", "region", "body", "set", "component", "item", "partname"]),
    ("temperature", &["temperature", "temp", "value"]),
    ("node", &["node", "nodeid", "id", "nodenumber"]),
    ("time", &["time", "step", "loadstep", "increment", "case"]),
];
const LIMIT_COLUMNS: [(&str, &[&str]); 2] = [("part", &["part", "name", "region", "body", "set", "component", "item", "partname"]), ("limit", &["limit", "max", "maximum", "allowable", "tmax", "maxtemp", "maxtemperature", "upperlimit"])];

/// What the export holds: the peaks, the columns that were left out, and if every one of two or more values is the same.
pub struct Export {
    pub peaks: Vec<Peak>,
    pub not_used: Vec<String>,
    pub flat: bool,
}

/// The peak of each part of the export, in kelvin, by the order of first appearance. `single` names the part of an export with no part column.
pub fn peaks(text: &str, unit: Option<&str>, rows: Option<usize>, single: Option<&str>) -> Result<Export, String> {
    let t = read_table(text, END, "export", &EXPORT_COLUMNS, rows, true)?;
    if t.at[1].is_none() {
        return Err("the column \"temperature\" is missing.".into());
    }
    let plain = match (t.units[1].as_deref(), unit) {
        (Some(_), Some(_)) => return Err("the heading of the temperature has a unit and --unit is given too. Which one counts is not known.".into()),
        (Some(u), None) | (None, Some(u)) => {
            if !heat::is_temperature_unit(u) {
                return Err(format!("the unit \"{u}\" is not K, C or F."));
            }
            Some(u)
        }
        (None, None) => None,
    };
    if t.at[0].is_none() && single.is_none() {
        return Err("the export has no column \"part\". Name the part with --limit \"NAME=125 C\", or add the column.".into());
    }
    let mut order: Vec<String> = vec![];
    let mut map: BTreeMap<String, Peak> = BTreeMap::new();
    let mut seen: BTreeMap<(String, String, String), usize> = BTreeMap::new();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for r in &t.rows {
        let part = if t.at[0].is_some() { t.cell(r, 0).to_string() } else { single.unwrap_or("").to_string() };
        if part.is_empty() {
            return Err(format!("line {}: the part is blank.", r.line));
        }
        let (node, time) = (t.cell(r, 2).to_string(), t.cell(r, 3).to_string());
        let cell = t.cell(r, 1);
        if cell.is_empty() {
            return Err(format!("line {}: the temperature of {part} is blank. A blank is not 0 and is not dropped.", r.line));
        }
        let k = heat::temperature(cell, plain).map_err(|e| format!("line {}: {e}", r.line))?;
        low = low.min(k);
        high = high.max(k);
        if t.at[2].is_some() {
            if node.is_empty() {
                return Err(format!("line {}: the node is blank.", r.line));
            }
            if let Some(first) = seen.insert((part.to_lowercase(), node.to_lowercase(), time.to_lowercase()), r.line) {
                return Err(format!("line {}: node {node} of {part}{} is there twice (line {first} and line {}).", r.line, if time.is_empty() { String::new() } else { format!(" at {time}") }, r.line));
            }
        }
        let key = part.to_lowercase();
        let e = map.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            Peak { name: part.clone(), peak: f64::NEG_INFINITY, line: r.line, node: String::new(), time: String::new(), values: 0 }
        });
        e.values += 1;
        if k > e.peak {
            e.peak = k;
            e.line = r.line;
            e.node = node;
            e.time = time;
        }
    }
    let peaks = order.into_iter().filter_map(|k| map.remove(&k)).collect();
    Ok(Export { peaks, not_used: t.not_used, flat: t.rows.len() > 1 && low == high })
}

/// The limits of a table, in kelvin, by part, with the line of each.
pub fn limits_of(text: &str) -> Result<Vec<(String, f64, usize)>, String> {
    let t = read_table(text, END_LIMITS, "limits", &LIMIT_COLUMNS, None, false)?;
    for (k, c) in LIMIT_COLUMNS.iter().enumerate() {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing in the limits.", c.0));
        }
    }
    if let Some(u) = t.units[1].as_deref() {
        if !heat::is_temperature_unit(u) {
            return Err(format!("the unit \"{u}\" of the limits is not K, C or F."));
        }
    }
    let mut out: Vec<(String, f64, usize)> = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0);
        if name.is_empty() {
            return Err(format!("line {}: the part of the limit is blank.", r.line));
        }
        let cell = t.cell(r, 1);
        if cell.is_empty() {
            return Err(format!("line {}: the limit of {name} is blank. A blank is not \"no limit\": leave the part out of the table for that.", r.line));
        }
        let k = heat::temperature(cell, t.units[1].as_deref()).map_err(|e| format!("line {}: {e}", r.line))?;
        if let Some(first) = out.iter().find(|o| o.0.to_lowercase() == name.to_lowercase()) {
            return Err(format!("line {}: {name} has two limits (line {} and line {}).", r.line, first.2, r.line));
        }
        out.push((name.to_string(), k, r.line));
    }
    Ok(out)
}

/// One limit typed on the command line: "125 C" or "NAME=125 C".
fn typed_limit(s: &str) -> Result<(Option<String>, f64), String> {
    match s.split_once('=') {
        Some((n, v)) => {
            let n = n.trim();
            if n.is_empty() {
                return Err(format!("--limit \"{s}\" has no part before the =."));
            }
            Ok((Some(n.to_string()), heat::temperature(v, None).map_err(|e| format!("--limit: {e}"))?))
        }
        None => Ok((None, heat::temperature(s, None).map_err(|e| format!("--limit: {e}"))?)),
    }
}

pub struct Row {
    pub name: String,
    pub peak: Option<Peak>,
    pub limit: Option<f64>,
    pub check: Check,
}

pub fn judge(peaks: &[Peak], limits: &[(String, f64, usize)], margin: f64) -> Vec<Row> {
    let mut rows = vec![];
    for p in peaks {
        let lim = limits.iter().find(|l| l.0.to_lowercase() == p.name.to_lowercase()).map(|l| l.1);
        let place = format!("peak {} C{}{}", quarter_units::number(c(p.peak)), if p.node.is_empty() { String::new() } else { format!(" at node {}", p.node) }, if p.time.is_empty() { String::new() } else { format!(", {}", p.time) });
        let check = match lim {
            None => Check::not_checked(&p.name, format!("{place}. The part has no limit, so nothing was held against it.")),
            Some(l) => Check::at_most(&p.name, p.peak + margin, l, "K", format!("{place}; limit {} C; margin wanted {} K; {} values", quarter_units::number(c(l)), quarter_units::number(margin), p.values)),
        };
        rows.push(Row { name: p.name.clone(), peak: Some(p.clone()), limit: lim, check });
    }
    for l in limits {
        if !peaks.iter().any(|p| p.name.to_lowercase() == l.0.to_lowercase()) {
            rows.push(Row { name: l.0.clone(), peak: None, limit: Some(l.1), check: Check::not_checked(&l.0, format!("limit {} C (line {}) is for a part that the export does not have. No temperature of it was seen.", quarter_units::number(c(l.1)), l.2)) });
        }
    }
    rows
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let (mut js, mut file, mut limit_args, mut others) = (false, None::<String>, Vec::<String>::new(), Vec::<(String, String)>::new());
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--limit" | "--limits" | "--margin" | "--unit" | "--rows" => {
                let Some(v) = it.next() else { return bad(format!("{a} needs a value.\n{USAGE}")) };
                if a == "--limit" {
                    limit_args.push(v.clone());
                } else if others.iter().any(|o| &o.0 == a) {
                    return bad(format!("{a} is there twice.\n{USAGE}"));
                } else {
                    others.push((a.clone(), v.clone()));
                }
            }
            f if f.starts_with("--") => return bad(format!("{f} is not known.\n{USAGE}")),
            f => {
                if file.replace(f.to_string()).is_some() {
                    return bad(format!("one file is needed.\n{USAGE}"));
                }
            }
        }
    }
    let get = |k: &str| others.iter().find(|o| o.0 == k).map(|o| o.1.as_str());
    let Some(file) = file else { return bad(format!("one export file is needed.\n{USAGE}")) };
    let Some(m) = get("--margin") else { return bad(format!("the margin is not given. Say --margin \"10 K\" (0 K is a margin that has to be typed). Nothing is taken for it.\n{USAGE}")) };
    let margin = match heat::difference("--margin", m) {
        Ok(v) => v,
        Err(e) => return bad(e),
    };
    if get("--limits").is_some() && !limit_args.is_empty() {
        return bad(format!("--limits and --limit are both given. Give one kind.\n{USAGE}"));
    }
    if get("--limits").is_none() && limit_args.is_empty() {
        return bad(format!("no limit is given. Say --limits LIMITS.csv or --limit \"125 C\".\n{USAGE}"));
    }
    let rows = match rows_option(get("--rows")) {
        Ok(r) => r,
        Err(e) => return bad(e),
    };
    let mut limits: Vec<(String, f64, usize)> = vec![];
    let mut single: Option<String> = None;
    if let Some(lf) = get("--limits") {
        let text = match verdict::read_file(lf) {
            Ok(t) => t,
            Err(e) => return bad(e),
        };
        limits = match limits_of(&text) {
            Ok(l) => l,
            Err(e) => return bad(format!("{lf}: {e}")),
        };
    } else {
        for (n, s) in limit_args.iter().enumerate() {
            match typed_limit(s) {
                Ok((Some(name), k)) => {
                    if limits.iter().any(|l| l.0.to_lowercase() == name.to_lowercase()) {
                        return bad(format!("--limit names {name} twice."));
                    }
                    limits.push((name, k, n + 1));
                }
                Ok((None, k)) => {
                    if limit_args.len() > 1 {
                        return bad("a --limit without a part name is for an export of one part, and it is the only --limit.".to_string());
                    }
                    single = Some("(the whole export)".to_string());
                    limits.push(("(the whole export)".to_string(), k, 1));
                }
                Err(e) => return bad(e),
            }
        }
    }
    let text = match verdict::read_file(&file) {
        Ok(t) => t,
        Err(e) => return bad(e),
    };
    let export = match peaks(&text, get("--unit"), rows, single.as_deref()) {
        Ok(p) => p,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let pk = export.peaks;
    if single.is_some() && pk.len() > 1 {
        return bad(format!("{file}: --limit without a part name is for an export of one part, and the export has {} parts. Name each one: --limit \"NAME=125 C\" or --limits FILE.", pk.len()));
    }
    let mut rows = judge(&pk, &limits, margin);
    if export.flat {
        for r in rows.iter_mut().filter(|r| r.check.say == Say::Pass) {
            r.check = Check::not_checked(&r.name, "every value of the export is the same, as when a solve did not run and left its start temperature. No PASS is given on that.");
        }
    }
    let checks: Vec<Check> = rows.iter().map(|r| r.check.clone()).collect();
    let code = verdict::code(&checks);
    let rank = |c: &Check| match c.say {
        Say::Fail => 0,
        Say::NotChecked => 1,
        Say::Pass => 2,
    };
    let mut order: Vec<&Row> = rows.iter().collect();
    order.sort_by(|x, y| rank(&x.check).cmp(&rank(&y.check)).then(x.check.margin.unwrap_or(f64::INFINITY).total_cmp(&y.check.margin.unwrap_or(f64::INFINITY))));
    let notes = [
        "Method: the largest temperature that the export holds for each part, plus the margin, held against the limit of that part. Each temperature is changed to kelvin with its own zero.",
        "Only the values in the file are seen: a peak between nodes, or at a time that the export does not have, is not. A part with no limit and a limit with no part are Not checked.",
    ];
    if js {
        let parts: Vec<_> = order
            .iter()
            .map(|r| {
                json!({"part": r.name, "result": verdict::word(r.check.say), "peak_c": r.peak.as_ref().map(|p| c(p.peak)), "peak_node": r.peak.as_ref().map(|p| p.node.clone()), "peak_time": r.peak.as_ref().map(|p| p.time.clone()), "peak_line": r.peak.as_ref().map(|p| p.line),
                    "values": r.peak.as_ref().map(|p| p.values), "limit_c": r.limit.map(c), "margin_k": r.check.margin, "not_checked": if r.check.say == Say::NotChecked { Some(r.check.detail.clone()) } else { None }})
            })
            .collect();
        let v = json!({"result": verdict::result_word(code), "exit": code, "margin_wanted_k": margin, "columns_not_used": export.not_used, "parts": parts, "notes": notes});
        return pretty(&v, code);
    }
    let (fails, open) = (checks.iter().filter(|c| c.say == Say::Fail).count(), checks.iter().filter(|c| c.say == Say::NotChecked).count());
    let mut t = format!("Peak temperature of {} parts, margin wanted {} K: {fails} fail, {open} not checked, {} pass\n", rows.len(), quarter_units::number(margin), checks.len() - fails - open);
    for r in order.iter().take(MOST_SHOWN) {
        t += &verdict::check_line(&r.check);
    }
    if order.len() > MOST_SHOWN {
        t += &format!("and {} more: use --json for all of them\n", order.len() - MOST_SHOWN);
    }
    if !export.not_used.is_empty() {
        t += &format!("Columns not used: {}\n", export.not_used.join(", "));
    }
    notes.iter().for_each(|n| t += &format!("{n}\n"));
    (t, String::new(), code)
}
