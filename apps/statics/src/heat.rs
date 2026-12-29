//! What the heat commands (`temps`, `thermal`, `heatsink`) share: a temperature that carries its unit (K, C or F, with the zero of each),
//! a difference of temperature (K, C or F, where C and K are the same step), and the reading of a table that may be a solver export:
//! comma, semicolon, tab or plain columns, a heading with the unit of a column in brackets, a line that begins with # is a note.
//! A table ends with its own line, or the person says how many rows it has (`--rows N`), so that a cut file is known as cut.

use crate::csv;
use crate::tab;

/// The text of a unit with "deg", the degree sign and capital letters taken out: "°C", "degC", "C" are all "c".
fn unit_key(u: &str) -> String {
    u.trim().to_lowercase().replace("deg", "").replace(['°', 'º', ' '], "")
}

/// The number at the front of a text and what comes after it.
fn split_number(text: &str) -> (&str, &str) {
    let t = text.trim();
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | 'e' | 'E'))).unwrap_or(t.len());
    (t[..end].trim(), t[end..].trim())
}

fn number(what: &str, s: &str) -> Result<f64, String> {
    if s.is_empty() {
        return Err(format!("{what}: a number is needed."));
    }
    if s.contains(',') {
        return Err(format!("{what} \"{s}\" has a comma. A comma may mean two numbers: write a point."));
    }
    quarter_units::typed::number(s).ok_or_else(|| format!("{what} \"{s}\" is not a number."))
}

/// A temperature in kelvin. The unit is in the text or is `plain`; with neither it is refused, and below 0 K it does not exist.
pub fn temperature(text: &str, plain: Option<&str>) -> Result<f64, String> {
    let (n, u) = split_number(text);
    let v = number("the temperature", n).map_err(|e| format!("\"{}\": {e}", text.trim()))?;
    let unit = if u.is_empty() { plain.unwrap_or("") } else { u };
    let k = match unit_key(unit).as_str() {
        "" => return Err(format!("the temperature \"{}\" has no unit. Say K, C or F: nothing is taken for a missing unit.", text.trim())),
        "k" => v,
        "c" => v + 273.15,
        "f" => (v - 32.) * 5. / 9. + 273.15,
        _ => return Err(format!("the unit \"{unit}\" of the temperature \"{}\" is not K, C or F.", text.trim())),
    };
    if k < 0. {
        return Err(format!("the temperature \"{}\" is below absolute zero.", text.trim()));
    }
    Ok(k)
}

/// A temperature in the unit of a heading or option: the word is checked here, once.
pub fn is_temperature_unit(u: &str) -> bool {
    matches!(unit_key(u).as_str(), "k" | "c" | "f")
}

/// A difference of temperature in kelvin: "5 K" and "5 C" are the same step, "9 F" is 5 K. A unit is needed, 0 or more.
pub fn difference(what: &str, text: &str) -> Result<f64, String> {
    let (n, u) = split_number(text);
    let v = number(what, n).map_err(|e| format!("{e} (\"{}\")", text.trim()))?;
    let k = match unit_key(u).as_str() {
        "" => return Err(format!("{what} \"{}\" has no unit. Say K, C or F: nothing is taken for a missing unit.", text.trim())),
        "k" | "c" => v,
        "f" => v * 5. / 9.,
        _ => return Err(format!("the unit \"{u}\" of {what} is not K, C or F.")),
    };
    if k < 0. {
        return Err(format!("{what} \"{}\" is below 0. A margin is a step of temperature and is not negative.", text.trim()));
    }
    Ok(k)
}

pub struct Table {
    /// Index of each wanted column in a row, by the order of the `columns` given.
    pub at: Vec<Option<usize>>,
    /// The unit that the heading of each wanted column carries.
    pub units: Vec<Option<String>>,
    pub rows: Vec<csv::Record>,
    /// The headings that no wanted column stands for, when they are allowed.
    pub not_used: Vec<String>,
}

impl Table {
    pub fn cell<'a>(&self, r: &'a csv::Record, column: usize) -> &'a str {
        self.at.get(column).copied().flatten().and_then(|i| r.fields.get(i)).map_or("", |s| s.trim())
    }
}

/// Plain columns (spaces) are made into tab-separated ones when no line of the first ten has a comma, a semicolon or a tab.
fn whitespace_to_tabs(text: &str, end: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).take(10).collect();
    let (head, body) = (lines.first().copied().unwrap_or(""), &lines[lines.len().min(1)..]);
    // The heading and the end line do not count: a heading can hold a comma, and a table of one column is not a plain table.
    if body.iter().any(|l| l.contains([',', ';', '\t'])) || head.contains([',', ';', '\t']) {
        return text.to_string();
    }
    let mut seen_head = false;
    text.lines()
        .map(|l| {
            let t = l.trim();
            if t.is_empty() || t.starts_with('#') || t.eq_ignore_ascii_case(end) {
                return l.to_string();
            }
            if !seen_head {
                seen_head = true;
                // A heading such as "Temperature (C)" holds a space: two spaces or more divide it when it has them.
                if t.contains("  ") {
                    return t.split("  ").map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\t");
                }
                // With single spaces, a unit in brackets belongs to the name before it.
                let mut v: Vec<String> = vec![];
                for w in t.split_whitespace() {
                    match v.last_mut() {
                        Some(last) if w.starts_with('(') || w.starts_with('[') => *last = format!("{last} {w}"),
                        _ => v.push(w.to_string()),
                    }
                }
                return v.join("\t");
            }
            t.split_whitespace().collect::<Vec<_>>().join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Read a table. `columns`: for each its name and the headings that stand for it. `rows`: the number of rows that the person says the
/// file has; with it a missing end line is allowed, and the count has to be right. `others`: columns that are not known are left out and told
/// (a solver writes coordinates and more); without it they refuse the file.
pub fn read_table(text: &str, end: &str, what: &str, columns: &[(&str, &[&str])], rows: Option<usize>, others: bool) -> Result<Table, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = whitespace_to_tabs(text, end);
    let clean: String = text.lines().map(|l| if l.trim_start().starts_with('#') { "" } else { l }).collect::<Vec<_>>().join("\n");
    if clean.trim().is_empty() {
        return Err(format!("the {what} is empty."));
    }
    let mut all = csv::parse(&clean).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let ends = all.last().is_some_and(|l| l.fields.len() == 1 && l.fields[0].trim().eq_ignore_ascii_case(end));
    if ends {
        all.pop();
    } else if rows.is_none() {
        return Err(format!("the {what} does not end with the line \"{end}\", so it may be cut. Add that line when the {what} is whole, or say how many rows it has with --rows N."));
    }
    if all.is_empty() {
        return Err(format!("the {what} has no heading line."));
    }
    let head = all.remove(0);
    let mut at: Vec<Option<usize>> = vec![None; columns.len()];
    let mut has: Vec<Option<String>> = vec![None; columns.len()];
    let mut not_used: Vec<String> = vec![];
    for (n, h) in head.fields.iter().enumerate() {
        let h = h.trim();
        let find = |h: &str| columns.iter().position(|c| c.1.contains(&tab::key(h).as_str()));
        let hit = find(h).map(|c| (c, None)).or_else(|| tab::split(h).and_then(|(name, unit)| find(name).map(|c| (c, Some(unit.to_string())))));
        let Some((c, unit)) = hit else {
            if others && !h.is_empty() {
                not_used.push(h.to_string());
                continue;
            }
            let known: Vec<&str> = columns.iter().map(|c| c.0).collect();
            return Err(format!("the column \"{h}\" is not known. Known: {}.", known.join(", ")));
        };
        if at[c].is_some() {
            return Err(format!("the column \"{}\" is there twice.", columns[c].0));
        }
        at[c] = Some(n);
        has[c] = unit;
    }
    for r in &all {
        if r.fields.len() != head.fields.len() {
            return Err(format!("line {}: {} cells where the heading has {} (a decimal comma, or a name with a space?). Nothing is guessed.", r.line, r.fields.len(), head.fields.len()));
        }
    }
    if let Some(n) = rows {
        if all.len() != n {
            return Err(format!("{n} rows were said (--rows) and the {what} has {}: it may be cut, or the count is wrong.", all.len()));
        }
    }
    if all.is_empty() {
        return Err(format!("the {what} has a heading and no row."));
    }
    Ok(Table { at, units: has, rows: all, not_used })
}

/// The number of rows said with `--rows`: a whole number of 1 or more.
pub fn rows_option(s: Option<&str>) -> Result<Option<usize>, String> {
    match s {
        None => Ok(None),
        Some(v) => v.trim().parse::<usize>().ok().filter(|n| *n > 0).map(Some).ok_or_else(|| format!("--rows \"{v}\" has to be a whole number of 1 or more.")),
    }
}

/// Celsius for the answer.
pub fn c(k: f64) -> f64 {
    k - 273.15
}
