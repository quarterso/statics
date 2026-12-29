//! A table file that ends with its own line: comma, semicolon or tab, a heading line, one record in each row.
//! A line that begins with # is a note. A row with another number of cells than the heading is refused (a decimal comma makes one),
//! a heading that is not known is said, and a file without its last line is refused as cut.
//! A heading may carry the unit of its cells in brackets, "mass (kg)", where the caller takes one.

use quarter_units::{units, Kind};

use crate::csv;

pub struct Table {
    /// The columns of the heading, by the names that the caller gave them: None when the file has no such column.
    pub at: Vec<Option<usize>>,
    /// The unit that a heading carries, by column.
    pub units: Vec<Option<String>>,
    pub heads: Vec<String>,
    pub rows: Vec<csv::Record>,
}

impl Table {
    /// The text of a cell of a column, trimmed: empty when the column or the cell is not there.
    pub fn cell<'a>(&self, r: &'a csv::Record, column: usize) -> &'a str {
        self.at.get(column).copied().flatten().and_then(|i| r.fields.get(i)).map_or("", |s| s.trim())
    }
}

/// The name of a heading as it is compared: letters and digits only, in small letters.
pub fn key(h: &str) -> String {
    h.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// "mass (kg)" or "mass [kg]": the name and the unit. None when the heading has no brackets at its end, or nothing in them.
pub fn split(h: &str) -> Option<(&str, &str)> {
    let h = h.trim();
    let open = if h.ends_with(')') { '(' } else if h.ends_with(']') { '[' } else { return None };
    let (name, unit) = h[..h.len() - 1].rsplit_once(open)?;
    let (name, unit) = (name.trim(), unit.trim());
    (!name.is_empty() && !unit.is_empty()).then_some((name, unit))
}

/// The unit of a heading has to be of one of the kinds that its column can have. Pieces are no unit.
pub fn unit_of(h: &str, unit: &str, kinds: &[Kind]) -> Result<Option<String>, String> {
    if ["pcs", "pc", "ea", "each", "-", "no."].contains(&unit.to_lowercase().as_str()) { return Ok(None) }
    match units(unit) {
        Some((_, k)) if kinds.contains(&k) => Ok(Some(unit.to_string())),
        Some(_) => Err(format!("the heading \"{h}\" has a unit that does not go with its column.")),
        None => Err(format!("the unit \"{unit}\" in the heading \"{h}\" is not known here.")),
    }
}

/// `columns`: for each column its name and the headings that stand for it. `what` is the word for the file in the messages.
pub fn read(text: &str, end: &str, what: &str, columns: &[(&str, &[&str])]) -> Result<Table, String> {
    read_with(text, end, what, columns, |_| &[])
}

/// The same, with the kinds of unit that the heading of each column may carry.
pub fn read_with(text: &str, end: &str, what: &str, columns: &[(&str, &[&str])], kinds: impl Fn(&str) -> &'static [Kind]) -> Result<Table, String> {
    let clean: String = text.strip_prefix('\u{feff}').unwrap_or(text).lines().map(|l| if l.trim_start().starts_with('#') { "" } else { l }).collect::<Vec<_>>().join("\n");
    if clean.trim().is_empty() { return Err(format!("the {what} is empty.")) }
    let mut rows = csv::parse(&clean).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let Some(last) = rows.pop() else { return Err(format!("the {what} is empty.")) };
    if last.fields.len() != 1 || !last.fields[0].trim().eq_ignore_ascii_case(end) {
        return Err(format!("the {what} does not end with the line \"{end}\", so it may be cut. Add that line when the {what} is whole."));
    }
    if rows.is_empty() { return Err(format!("the {what} has no heading line.")) }
    let head = rows.remove(0);
    let heads: Vec<String> = head.fields.iter().map(|h| h.trim().to_string()).collect();
    let mut at: Vec<Option<usize>> = vec![None; columns.len()];
    let mut has: Vec<Option<String>> = vec![None; columns.len()];
    for (n, h) in heads.iter().enumerate() {
        let find = |h: &str| columns.iter().position(|c| c.1.contains(&key(h).as_str()));
        // A caller that takes no unit for a column does not know the heading with one.
        let with = || split(h).and_then(|(name, unit)| find(name).filter(|c| !kinds(columns[*c].0).is_empty()).map(|c| (c, unit)));
        let Some((c, unit)) = find(h).map(|c| (c, "")).or_else(with) else {
            let known: Vec<&str> = columns.iter().map(|c| c.0).collect();
            return Err(format!("the column \"{h}\" is not known. Known: {}.", known.join(", ")));
        };
        if at[c].is_some() { return Err(format!("the column \"{}\" is there twice.", columns[c].0)) }
        at[c] = Some(n);
        if !unit.is_empty() { has[c] = unit_of(h, unit, kinds(columns[c].0))? }
    }
    for r in &rows {
        if r.fields.len() != heads.len() {
            return Err(format!("line {}: {} cells where the heading has {} (a decimal comma?). Nothing is guessed.", r.line, r.fields.len(), heads.len()));
        }
    }
    Ok(Table { at, units: has, heads, rows })
}
