//! Reading of the small text files of `laminate`, `crack`, `plate`, `lug` and `rotor`: one header line, lines of the form `name = value`
//! (or `name: value`), one end line. A line that begins with # is a note. Nothing is taken for a missing value, a name that is not known
//! is refused with its line, and a name that stands twice is refused.

use quarter_units::{number, read, Kind};

pub struct Item {
    pub line: usize,
    pub key: String,
    pub val: String,
}

/// The first line that says something: the header, which names the format.
pub fn first_line(text: &str) -> Option<&str> {
    text.strip_prefix('\u{feff}').unwrap_or(text).lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))
}

/// The lines between the header and the end line.
pub fn items(text: &str, header: &str, end: &str, what: &str) -> Result<Vec<Item>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
    let Some(first) = lines.first() else { return Err("the file is empty.".into()) };
    if first.1 != header {
        return Err(format!("line {}: this is not a {what} file. It has to begin with the line \"{header}\".", first.0));
    }
    if lines.len() < 2 || lines[lines.len() - 1].1 != end {
        return Err(format!("the file does not end with the line \"{end}\", so it may be cut."));
    }
    let mut out = vec![];
    for (n, l) in &lines[1..lines.len() - 1] {
        let Some(at) = l.find([':', '=']) else { return Err(format!("line {n}: \"{l}\" is not understood. A line is a name, then = or :, then a value.")) };
        let key = l[..at].split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        if key.is_empty() {
            return Err(format!("line {n}: \"{l}\" has no name before the = sign."));
        }
        out.push(Item { line: *n, key, val: l[at + 1..].trim().to_string() });
    }
    Ok(out)
}

pub struct Book {
    pub items: Vec<Item>,
    used: Vec<bool>,
}

pub type Got = (usize, String);

impl Book {
    pub fn new(items: Vec<Item>) -> Book {
        let used = vec![false; items.len()];
        Book { items, used }
    }

    /// The one line of this name, if there is one. Twice is refused.
    pub fn once(&mut self, key: &str) -> Result<Option<Got>, String> {
        let mut found: Option<Got> = None;
        for (i, it) in self.items.iter().enumerate() {
            if it.key == key {
                self.used[i] = true;
                if found.is_some() {
                    return Err(format!("line {}: \"{key}\" is there twice.", it.line));
                }
                found = Some((it.line, it.val.clone()));
            }
        }
        Ok(found)
    }

    /// The line of this name, which has to be there.
    pub fn need(&mut self, key: &str, hint: &str) -> Result<Got, String> {
        self.once(key)?.ok_or_else(|| format!("the line \"{key}\" is missing. {hint}"))
    }

    /// Every line of this name.
    pub fn many(&mut self, key: &str) -> Vec<Got> {
        let mut v = vec![];
        for (i, it) in self.items.iter().enumerate() {
            if it.key == key {
                self.used[i] = true;
                v.push((it.line, it.val.clone()));
            }
        }
        v
    }

    /// Every line whose name is not one of the known ones, as `finish` says it of the first.
    pub fn strays(&self, known: &str) -> Vec<String> {
        self.items.iter().filter(|it| !known.split(", ").any(|k| k == it.key)).map(|it| format!("line {}: \"{}\" is not known. Known lines: {known}.", it.line, it.key)).collect()
    }

    /// Whether a line of this name is there.
    pub fn has(&self, key: &str) -> bool {
        self.items.iter().any(|it| it.key == key)
    }

    /// A name that nobody asked for is refused: a misspelt limit must not be dropped quietly.
    pub fn finish(&self, known: &str) -> Result<(), String> {
        for (i, it) in self.items.iter().enumerate() {
            if !self.used[i] {
                return Err(format!("line {}: \"{}\" is not known. Known lines: {known}.", it.line, it.key));
            }
        }
        Ok(())
    }
}

/// A quantity with its unit written. A value that has no unit is not taken for one.
pub fn qty(name: &str, g: &Got, kind: Kind) -> Result<f64, String> {
    if g.1.contains(',') {
        return Err(format!("line {}: {name} \"{}\" has a comma. Write it without a comma: it can mean two numbers.", g.0, g.1));
    }
    let v = read(&g.1, kind, "").map_err(|e| {
        if e.starts_with("This has to be") && g.1.trim_end().ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            format!("line {}: {name} \"{}\" has no unit. Write the unit: nothing is taken for a missing one.", g.0, g.1)
        } else {
            format!("line {}: {name} \"{}\": {e}", g.0, g.1)
        }
    })?;
    if !v.is_finite() {
        return Err(format!("line {}: {name} \"{}\" is not a finite number.", g.0, g.1));
    }
    Ok(v)
}

/// A quantity that has to be more than 0.
pub fn pos(name: &str, g: &Got, kind: Kind) -> Result<f64, String> {
    let v = qty(name, g, kind)?;
    if v <= 0. {
        return Err(format!("line {}: the {name} has to be more than 0.", g.0));
    }
    Ok(v)
}

/// A plain number, such as a ratio.
pub fn plain(name: &str, g: &Got) -> Result<f64, String> {
    qty(name, g, Kind::NUMBER)
}

/// A plain number with no unit word at all (an angle in degrees, an exponent).
pub fn bare(name: &str, line: usize, s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s.contains(',') {
        return Err(format!("line {line}: the {name} \"{s}\" has a comma. Write it without a comma."));
    }
    s.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("line {line}: the {name} \"{s}\" is not a number."))
}

pub fn n(v: f64) -> String {
    number(v)
}

/// The text of a margin: a load factor less one, or "none" when nothing can fail.
pub fn margin(v: f64) -> String {
    if v.is_finite() { number(v) } else { "no limit reached".into() }
}

/// A plain number in a cell of a table.
pub fn plain_cell(name: &str, line: usize, s: &str) -> Result<f64, String> {
    bare(name, line, s)
}
