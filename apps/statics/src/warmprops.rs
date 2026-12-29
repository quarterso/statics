//! Row 217: material properties at temperature, in any calculation:
//! `statics at-temperature COMMAND FILE --properties TABLE.csv --temperature "120 C" [--exposure "1000 h"] [--fixed "line, line"] [--json]`.
//!
//! In the file of the calculation a property stands as `{7075-T6 Fty}`, or as `{7075-T6 Fty @ 150 C}` where a part has a temperature of its
//! own. It is read from the table straight between the two temperatures round it, never outside them, and the command works the file with it.
//! ```text
//! material,property,temperature (C),value,unit,exposure,source
//! 7075-T6,Fty,24,470,MPa,1000 h,table M-1
//! 7075-T6,Fty,149,250,MPa,1000 h,table M-1
//! end of the properties
//! ```
//! A line of the file that still has a stress typed in it is named: it may be a strength or a modulus that nobody brought to temperature.
//! `--fixed` says which of those lines are loads and the like that do not change.

use std::path::{Path, PathBuf};

use quarter_units::{number, units, Kind};
use serde_json::Value;

use crate::heat::{c, temperature};
use crate::job::{read_text, Job};
use crate::rerun::Run;
use crate::shop::pass;
use crate::tab;
use crate::verdict::{bad, Check};

const USAGE: &str = "usage: statics at-temperature COMMAND FILE --properties TABLE.csv --temperature \"120 C\" [--exposure \"1000 h\"] [--fixed \"line, line\"] [--json]";
const COLUMNS: [(&str, &[&str]); 7] = [("material", &["material"]), ("property", &["property"]), ("temperature", &["temperature", "temp"]), ("value", &["value"]), ("unit", &["unit"]), ("exposure", &["exposure", "time"]), ("source", &["source"])];

pub struct Row {
    material: String,
    property: String,
    /// K.
    at: f64,
    value: f64,
    unit: String,
    exposure: String,
    source: String,
    line: usize,
}

pub fn table(text: &str) -> Result<Vec<Row>, String> {
    let t = tab::read_with(text, "end of the properties", "table of properties", &COLUMNS, |k| if k == "temperature" { &[Kind::HEAT] } else { &[] })?;
    if let Some(k) = (0..5).find(|k| t.at[*k].is_none()) {
        return Err(format!("the table of properties has no column {}.", COLUMNS[k].0));
    }
    let mut out: Vec<Row> = vec![];
    for r in &t.rows {
        let no = |e: String| format!("the table of properties, line {}: {e}", r.line);
        let cell = |k: usize| t.cell(r, k).to_string();
        let row = Row {
            material: cell(0),
            property: cell(1),
            at: temperature(t.cell(r, 2), t.units[2].as_deref()).map_err(no)?,
            value: crate::shared::plain(t.cell(r, 3), "value").map_err(no)?,
            unit: cell(4),
            exposure: cell(5),
            source: cell(6),
            line: r.line,
        };
        if row.material.is_empty() || row.property.is_empty() {
            return Err(no("the material or the property is blank.".into()));
        }
        if !row.unit.is_empty() && row.unit != "-" && units(&row.unit).is_none() {
            return Err(no(format!("the unit \"{}\" is not known here.", row.unit)));
        }
        if out.iter().any(|o| o.material == row.material && o.property == row.property && o.exposure == row.exposure && o.at == row.at) {
            return Err(no("this property is there twice at one temperature.".into()));
        }
        out.push(row);
    }
    Ok(out)
}

/// A property at a temperature (K): its value, its unit, and where it came from.
pub fn at(rows: &[Row], material: &str, property: &str, t: f64, exposure: Option<&str>) -> Result<(f64, String, String), String> {
    let name = format!("{material} {property}");
    let mut of: Vec<&Row> = rows.iter().filter(|r| r.material == material && r.property == property).collect();
    if of.is_empty() {
        return Err(format!("the table has no {name}."));
    }
    if let Some(e) = exposure {
        of.retain(|r| r.exposure == e);
        if of.is_empty() {
            return Err(format!("the table has no {name} after {e}."));
        }
    }
    if of.iter().any(|r| r.exposure != of[0].exposure) {
        return Err(format!("the table has {name} after more than one exposure. Say which with --exposure."));
    }
    if of.iter().any(|r| r.unit != of[0].unit) {
        return Err(format!("the table has {name} in more than one unit."));
    }
    of.sort_by(|a, b| a.at.total_cmp(&b.at));
    let unit = if of[0].unit == "-" { String::new() } else { of[0].unit.clone() };
    let told = |a: &Row, b: &Row| {
        let from = if a.source == b.source { a.source.clone() } else { format!("{} and {}", a.source, b.source) };
        format!("lines {} and {} of the table{}", a.line, b.line, if from.trim().is_empty() { String::new() } else { format!(", {from}") })
    };
    // A temperature that is typed in F or C meets its row in the last digit only.
    if let Some(r) = of.iter().find(|r| (r.at - t).abs() <= 1e-9 * t.abs()) {
        return Ok((r.value, unit, told(r, r)));
    }
    let Some(w) = of.windows(2).find(|w| w[0].at < t && t < w[1].at) else {
        return Err(format!("{name} is known from {} C to {} C, and {} C is outside. Nothing is taken beyond the table.", number(c(of[0].at)), number(c(of[of.len() - 1].at)), number(c(t))));
    };
    let s = (t - w[0].at) / (w[1].at - w[0].at);
    Ok((w[0].value + (w[1].value - w[0].value) * s, unit, told(w[0], w[1])))
}

/// A file that goes away again.
struct Short(PathBuf);

impl Drop for Short {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn work(cmd: &str, file: &str, table_file: &str, all: f64, exposure: Option<&str>, fixed: &str, run: Run) -> Result<Job, String> {
    let (text, rows) = (read_text(file)?, table(&read_text(table_file)?)?);
    let mut j = Job::new(format!("{cmd} with properties at {} C", number(c(all))));
    let fixed: Vec<String> = fixed.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    let (mut new, mut used, mut open) = (String::new(), 0, vec![]);
    let mut met: Vec<String> = vec![];
    for (n, line) in text.lines().enumerate() {
        let no = |e: String| format!("{file}, line {}: {e}", n + 1);
        if line.trim_start().starts_with('#') {
            new += &format!("{line}\n");
            continue;
        }
        let mut rest = line;
        let mut out = String::new();
        // What stands outside the braces.
        let mut typed = String::new();
        while let Some(a) = rest.find('{') {
            let b = rest[a..].find('}').map(|b| a + b).ok_or_else(|| no("a { is not closed.".into()))?;
            let inner = rest[a + 1..b].trim();
            let (name, t) = match inner.split_once('@') { Some((n, t)) => (n.trim(), temperature(t, None).map_err(no)?), None => (inner, all) };
            // The property is the last word: a material may have a name of several.
            let (material, property) = name.rsplit_once(' ').ok_or_else(|| no(format!("{{{inner}}} has to be a material and a property, as in {{7075-T6 Fty}}.")))?;
            let (v, unit, from) = at(&rows, material.trim(), property, t, exposure).map_err(no)?;
            out += &rest[..a];
            typed += &rest[..a];
            typed.push(' ');
            out += format!("{v} {unit}").trim_end();
            j.value(format!("{} {property} at {} C", material.trim(), number(c(t))), v, &unit);
            j.lines.push(format!("line {}: {} {property} = {} {unit} at {} C, {from}", n + 1, material.trim(), number(v), number(c(t))));
            used += 1;
            rest = &rest[b + 1..];
        }
        out += rest;
        typed += rest;
        // Does a stress stand in the line that nobody brought to temperature?
        let key = line.split(['=', ':']).next().unwrap_or("").trim().to_lowercase();
        let stress = typed.split(|c: char| c.is_whitespace() || [',', ';', '|', '=', ':'].contains(&c)).any(|w| units(w.trim_start_matches(|c: char| c.is_ascii_digit() || ['.', '-', '+'].contains(&c))).is_some_and(|u| u.1 == Kind::PRESSURE));
        if stress {
            if fixed.contains(&key) { met.push(key) } else { open.push(format!("line {} ({key})", n + 1)) }
        }
        new += &format!("{out}\n");
    }
    if used == 0 {
        return Err(format!("{file} has no property from the table: write it as {{7075-T6 Fty}}."));
    }
    if let Some(f) = fixed.iter().find(|f| !met.contains(f)) {
        return Err(format!("--fixed: no line \"{f}\" with a typed stress is in {file}."));
    }
    // Beside the file, so that names of other files in it still lead there.
    let path = Path::new(file);
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let short = Short(path.with_file_name(format!(".{}-{name}", std::process::id())));
    crate::shop::write_new(&short.0, new.as_bytes())?;
    let (out, err, code) = run(cmd, &[short.0.to_string_lossy().into_owned(), "--json".into()]).ok_or_else(|| format!("\"{cmd}\" is not a command that can be run here."))?;
    drop(short);
    if ![0, 3, 5].contains(&code) {
        return Err(format!("with its properties at temperature {file} was refused by {cmd}: {}", err.trim()));
    }
    let v: Value = serde_json::from_str(&out).map_err(|_| format!("{cmd} gives no answer that can be read."))?;
    for (name, say, margin, unit, detail) in crate::papers::taken(&v, code).ok_or_else(|| format!("{cmd} gives no checks that can be read."))? {
        j.checks.push(Check { name, say, margin, unit, detail });
    }
    if code != 0 && j.code() == 0 {
        j.checks.push(Check::not_checked("the calculation as a whole", format!("{cmd} does not pass it.")));
    }
    j.checks.push(if open.is_empty() { pass("every property is at temperature", format!("{used} from the table; typed as they are: {}", if met.is_empty() { "none".into() } else { met.join(", ") })) } else { Check::not_checked("every property is at temperature", format!("a stress is typed in {}. Take it from the table, or name the line with --fixed when it does not change.", open.join(", "))) });
    j.notes.push("The table is taken as typed. Between two temperatures a straight line is used. Expansion, creep and time at other temperatures before this one are not in it.".into());
    Ok(j)
}

pub fn cli(argv: &[String], run: Run) -> (String, String, i32) {
    let go = || -> Result<(String, String, i32), String> {
        let (mut words, mut js) = (vec![], false);
        let mut opts: Vec<(&str, &str)> = vec![];
        let mut i = 0;
        while i < argv.len() {
            let a = argv[i].as_str();
            if a == "--json" {
                js = true;
            } else if ["--properties", "--temperature", "--exposure", "--fixed"].contains(&a) {
                let v = argv.get(i + 1).ok_or_else(|| format!("{a} needs a value. {USAGE}"))?;
                if opts.iter().any(|o| o.0 == a) {
                    return Err(format!("{a} is there twice. {USAGE}"));
                }
                opts.push((a, v.as_str()));
                i += 1;
            } else if a.starts_with("--") {
                return Err(format!("{a} is not known. {USAGE}"));
            } else {
                words.push(a);
            }
            i += 1;
        }
        let [cmd, file] = words[..] else { return Err(USAGE.into()) };
        let get = |k: &str| opts.iter().find(|o| o.0 == k).map(|o| o.1);
        let table = get("--properties").ok_or_else(|| format!("--properties is missing. {USAGE}"))?;
        let t = temperature(get("--temperature").ok_or_else(|| format!("--temperature is missing. {USAGE}"))?, None)?;
        Ok(work(cmd, file, table, t, get("--exposure"), get("--fixed").unwrap_or(""), run)?.out(js))
    };
    go().unwrap_or_else(bad)
}
