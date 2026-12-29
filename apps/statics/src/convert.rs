//! Row 113: a BOM export from one tool rewritten in the column layout of another, so that nothing is typed again. The
//! layout is the header line of the target's own import file. Every source column is placed, or left out by name; every
//! value goes over as the text it was, and the file that was written is read back and compared cell by cell. One thing is
//! rewritten: a quantity such as "1,500" from a file split by semicolons, where the comma is a decimal one, gets a point.

use std::path::Path;

use serde_json::json;

use crate::csv;
use crate::shop;
use crate::verdict;

pub const USAGE: &str = "usage: statics bom-convert SOURCE.csv --like TARGET-HEADER.csv --to OUT.csv [--map \"Target=Source\"]... [--fixed \"Target=text\"]... [--drop \"Source\"]... [--json]";

/// Names that mean the same column in CAD, PLM and spreadsheet exports.
const SAME: &[&[&str]] = &[
    &["part number", "partnumber", "part no", "part no.", "pn", "p/n", "item number", "number", "part"],
    &["quantity", "qty", "qty."],
    &["revision", "rev", "rev.", "version", "item revision"],
    &["description", "desc", "title"],
    &["material"],
    &["unit", "units", "uom", "unit of measure"],
    &["level", "bom level"],
    &["manufacturer part number", "mfr part number", "mpn"],
    &["manufacturer", "mfr", "mfg"],
    &["item no", "item no.", "find number", "balloon"],
    &["reference", "reference designators", "designator", "refdes"],
];

fn norm(s: &str) -> String {
    s.trim().replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn means_the_same(a: &str, b: &str) -> bool {
    a == b || SAME.iter().any(|g| g.contains(&a) && g.contains(&b))
}

fn quote(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r', ';', '\t']) || cell != cell.trim() {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

struct Out {
    csv: String,
    rows: Vec<Vec<String>>,
    used: Vec<String>,
    empty: Vec<String>,
    formulas: usize,
    above: usize,
    /// Quantities written with a point, and cells whose comma the two layouts can read differently.
    points: usize,
    unclear: usize,
}

fn convert(source: &str, like: &str, map: &[(String, String)], fixed: &[(String, String)], drop: &[String]) -> Result<Out, String> {
    let src = csv::parse(source).map_err(|e| format!("source line {}: {}", e.line, e.message))?;
    let target = csv::parse(like).map_err(|e| format!("target header line {}: {}", e.line, e.message))?;
    let target = target.first().ok_or("the target header file is empty.")?;
    let target: Vec<String> = target.fields.iter().map(|f| f.trim().to_string()).collect();
    // The header is the first of the first ten lines that has a part number column; what stands above it is not data.
    let head = src.iter().take(10).position(|r| r.fields.iter().any(|f| SAME[0].contains(&norm(f).as_str()))).ok_or("no part number column in the first ten lines of the source.")?;
    let names: Vec<String> = src[head].fields.iter().map(|f| f.trim().to_string()).collect();
    let keys: Vec<String> = names.iter().map(|n| norm(n)).collect();
    for (i, k) in keys.iter().enumerate() {
        if !k.is_empty() && keys[..i].contains(k) {
            return Err(format!("the source has two columns called \"{}\".", names[i]));
        }
    }
    let column = |name: &str| keys.iter().position(|k| *k == norm(name)).ok_or_else(|| format!("the source has no column \"{name}\"."));
    for (t, _) in map.iter().chain(fixed) {
        if !target.iter().any(|x| norm(x) == norm(t)) {
            return Err(format!("the target has no column \"{t}\"."));
        }
    }
    let mut dropped = vec![false; names.len()];
    for d in drop {
        dropped[column(d)?] = true;
    }
    let mut taken = vec![false; names.len()];
    let mut from: Vec<Result<usize, String>> = vec![];
    let mut used = vec![];
    let mut empty = vec![];
    for t in &target {
        let key = norm(t);
        let explicit: Vec<&String> = map.iter().filter(|m| norm(&m.0) == key).map(|m| &m.1).collect();
        let text: Vec<&String> = fixed.iter().filter(|m| norm(&m.0) == key).map(|m| &m.1).collect();
        if explicit.len() + text.len() > 1 {
            return Err(format!("the target column \"{t}\" is filled twice."));
        }
        let pick = if let Some(v) = text.first() {
            used.push(format!("{t} = \"{v}\" on every line"));
            Err((*v).clone())
        } else {
            let found: Vec<usize> = match explicit.first() {
                Some(s) => vec![column(s)?],
                None => (0..names.len()).filter(|&i| !dropped[i] && means_the_same(&keys[i], &key)).collect(),
            };
            match found[..] {
                [i] => {
                    taken[i] = true;
                    used.push(format!("{t} <- {}", names[i]));
                    Ok(i)
                }
                [] => {
                    empty.push(t.clone());
                    Err(String::new())
                }
                _ => return Err(format!("more than one source column could be \"{t}\": {}. Say which with --map.", found.iter().map(|&i| names[i].as_str()).collect::<Vec<_>>().join(", "))),
            }
        };
        from.push(pick);
    }
    let lost: Vec<&str> = (0..names.len()).filter(|&i| !taken[i] && !dropped[i] && !keys[i].is_empty()).map(|i| names[i].as_str()).collect();
    if !lost.is_empty() {
        return Err(format!("these source columns have no place in the target: {}. Place each with --map \"Target=Source\", or leave it out with --drop \"Source\".", lost.join(", ")));
    }
    let mut rows = vec![];
    for r in &src[head + 1..] {
        if r.fields.len() != names.len() && !(r.fields.len() > names.len() && r.fields[names.len()..].iter().all(|f| f.trim().is_empty())) {
            return Err(format!("source line {}: it has {} cells and the header {}. A cut or shifted line is not carried over.", r.line, r.fields.len(), names.len()));
        }
        // A column with no name must hold nothing, or its values would be lost.
        if let Some(i) = (0..names.len()).find(|&i| keys[i].is_empty() && !r.fields[i].trim().is_empty()) {
            return Err(format!("source line {}: cell {} has a value and its column has no name.", r.line, i + 1));
        }
        rows.push(from.iter().map(|f| match f { Ok(i) => r.fields[*i].clone(), Err(t) => t.clone() }).collect::<Vec<_>>());
    }
    if rows.is_empty() {
        return Err("the source has a header and no line under it.".into());
    }
    // "1,500" is one and a half in a file split by semicolons, fifteen hundred in one split by commas, and unsure with tabs.
    let (of, to) = (csv::sniff_delimiter(source), csv::sniff_delimiter(like));
    let (mut points, mut unclear) = (0, 0);
    if of != to {
        for row in &mut rows {
            for ((cell, pick), name) in row.iter_mut().zip(&from).zip(&target) {
                if pick.is_err() || !crate::bom::unclear_comma(cell) {
                    continue;
                }
                if of == ';' && means_the_same(&norm(name), "quantity") {
                    *cell = cell.replacen(',', ".", 1);
                    points += 1;
                } else {
                    unclear += 1;
                }
            }
        }
    }
    let formulas = rows.iter().flatten().filter(|c| c.starts_with(['=', '@']) || (c.starts_with(['+', '-']) && c.trim_start_matches(['+', '-']).parse::<f64>().is_err() && c.len() > 1)).count();
    // The layout's own separator: a target that reads ";" or tabs gets those.
    let between = csv::sniff_delimiter(like).to_string();
    let line = |cells: &[String]| cells.iter().map(|c| quote(c)).collect::<Vec<_>>().join(&between) + "\r\n";
    let mut out = line(&target);
    rows.iter().for_each(|r| out += &line(r));
    // Read back what will be written.
    let back = csv::parse(&out).map_err(|e| format!("the result does not read back: {}", e.message))?;
    let kept: Vec<&Vec<String>> = rows.iter().filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect();
    if back.len() != kept.len() + 1 || back[1..].iter().zip(&kept).any(|(b, r)| b.fields != **r) {
        return Err("the result does not read back as the same cells, so nothing was written.".into());
    }
    Ok(Out { csv: out, rows, used, empty, formulas, above: head, points, unclear })
}

fn run(argv: &[String]) -> Result<(String, i32), String> {
    let (mut js, mut source, mut like, mut to) = (false, None, None, None);
    let (mut map, mut fixed, mut drop) = (vec![], vec![], vec![]);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value.\n{USAGE}"));
        match a.as_str() {
            "--json" => js = true,
            "--like" => if like.replace(value()?).is_some() { return Err("--like is there twice.".into()) },
            "--to" => if to.replace(value()?).is_some() { return Err("--to is there twice.".into()) },
            "--map" | "--fixed" => {
                let v = value()?;
                let (t, s) = v.split_once('=').ok_or_else(|| format!("{a} \"{v}\" has to be Target=Source."))?;
                if a == "--map" { &mut map } else { &mut fixed }.push((t.to_string(), s.to_string()));
            }
            "--drop" => drop.push(value()?.to_string()),
            x if x.starts_with("--") => return Err(format!("{x} is not known.\n{USAGE}")),
            _ => if source.replace(a).is_some() { return Err(USAGE.into()) },
        }
    }
    let (Some(source), Some(like), Some(to)) = (source, like, to) else { return Err(USAGE.into()) };
    let read = |p: &str| quarter_report::read_file(p, crate::LARGEST_FILE).map_err(|e| format!("{p}: {e}")).and_then(|b| String::from_utf8(b).map_err(|_| format!("{p}: it is not UTF-8 text. Save it as CSV in UTF-8, so that no letter is changed on the way.")));
    let o = convert(&read(source)?, &read(like)?, &map, &fixed, &drop)?;
    shop::write_new(Path::new(to), o.csv.as_bytes())?;
    let mut notes = vec![];
    if o.above > 0 {
        notes.push(format!("{} line(s) above the header were left out", o.above));
    }
    if !drop.is_empty() {
        notes.push(format!("left out as asked: {}", drop.join(", ")));
    }
    if o.points > 0 {
        notes.push(format!("{} quantities with a decimal comma were written with a point, so that they read the same", o.points));
    }
    let mut open = vec![];
    if o.unclear > 0 {
        open.push(format!("{} cell(s) hold a number such as \"1,500\", which the two layouts can read differently. They are written as they are.", o.unclear));
    }
    if !o.empty.is_empty() {
        open.push(format!("nothing in the source fills: {}. These cells are empty.", o.empty.join(", ")));
    }
    if o.formulas > 0 {
        open.push(format!("{} cell(s) begin like a formula. They are written as they are; a spreadsheet may run them.", o.formulas));
    }
    let code = if open.is_empty() { 0 } else { 5 };
    let out = if js {
        format!("{}\n", serde_json::to_string_pretty(&json!({"rows": o.rows.len(), "columns": o.used, "notes": notes, "not_checked": open})).unwrap_or_default())
    } else {
        let mut t = format!("{} line(s) written to {to}\n", o.rows.len());
        o.used.iter().for_each(|u| t += &format!("  {u}\n"));
        notes.iter().for_each(|n| t += &format!("{n}\n"));
        open.iter().for_each(|n| t += &format!("[Not checked] {n}\n"));
        t
    };
    Ok((out, code))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    match run(argv) {
        Ok((o, c)) => (o, String::new(), c),
        Err(e) => verdict::bad(e),
    }
}
