//! What the round-ten commands (`cg`, `growth`, `comply`, `requirements`, `quotes`, `vn`, `separate`, `airflow`, `gap`, `surface`) share:
//! a unit of an option or of a heading, a cell with a quantity, a date written 2026-12-22, a number for an option and the words of a list.
//! Nothing is guessed: a cell without a unit has no unit unless its heading or the command says one.

use quarter_units::{read, units, Kind};

use crate::tab;

/// The unit that an option names: it has to be a unit of the kind that the option is for.
pub fn option_unit(name: &str, u: Option<&str>, kind: Kind) -> Result<Option<String>, String> {
    match u {
        None => Ok(None),
        Some(u) => match units(u) {
            Some((_, k)) if k == kind => Ok(Some(u.to_string())),
            _ => Err(format!("{name} {u} is not a unit of {}.", kind.word().trim_start_matches("a ").trim_start_matches("an "))),
        },
    }
}

/// The unit of a column: the one in its heading, or the one that the command says. If both are there they have to be the same unit.
pub fn col_unit(t: &tab::Table, k: usize, given: &Option<String>) -> Result<Option<String>, String> {
    match (&t.units[k], given) {
        (Some(h), Some(g)) if units(h) != units(g) => {
            let head = t.at[k].and_then(|i| t.heads.get(i)).cloned().unwrap_or_default();
            Err(format!("the heading \"{head}\" says {h}, and the command says {g}."))
        }
        (h, g) => Ok(h.clone().or_else(|| g.clone())),
    }
}

/// One cell with a quantity. A bare number takes the unit of its heading or option, and without one it is refused.
pub fn cell(text: &str, kind: Kind, unit: &Option<String>, what: &str, opt: &str) -> Result<f64, String> {
    if text.contains(',') {
        return Err(format!("the {what} \"{text}\" has a comma. A comma may mean two numbers: write a point."));
    }
    let bare = read(text, Kind::NUMBER, "").is_ok();
    let plain = match (bare, unit) {
        (true, None) => return Err(format!("the {what} \"{text}\" has no unit. Write it in the cell or in the heading, or say {opt} for the whole table. No unit is assumed.")),
        (true, Some(u)) => u.as_str(),
        (false, _) => "",
    };
    let v = read(text, kind, plain).map_err(|e| format!("the {what} \"{text}\": {e}"))?;
    if !v.is_finite() {
        return Err(format!("the {what} \"{text}\" is not a finite number."));
    }
    Ok(v)
}

/// Whether the cell of a unit column counts pieces, which is no unit.
pub fn pieces(u: &str) -> bool {
    ["", "-", "ea", "ea.", "each", "pc", "pc.", "pcs", "pcs.", "piece", "pieces", "stk", "no", "no.", "nos", "unit", "units", "off", "x"].contains(&u.trim().to_lowercase().as_str())
}

/// A unit as the unit column of a parts list has it: "LB", "lbs" and "pound" are lb. None when it is not known.
pub fn unit_word(u: &str) -> Option<(f64, Kind)> {
    let w = u.trim().trim_end_matches('.');
    if w.is_empty() {
        return None;
    }
    units(match w.to_lowercase().as_str() {
        "lb" | "lbs" | "pound" | "pounds" => "lb",
        "oz" | "ounce" | "ounces" => "oz",
        "kg" | "kgs" | "kilogram" | "kilograms" => "kg",
        "g" | "gram" | "grams" => "g",
        "ft" | "foot" | "feet" => "ft",
        "in" | "inch" | "inches" => "in",
        // "Mm" is a thousand kilometres.
        "mm" if w != "Mm" => "mm",
        "cm" => "cm",
        _ => w,
    })
}

/// Headings of a column that says the unit of the mass of its row.
pub const UNIT_COLUMN: &[&str] = &["unit", "units", "uom", "massunit", "weightunit"];

/// Whether the unit column is that of the mass: by its name, because it stands right after the mass, or because the table has no quantity that it
/// can belong to.
pub fn unit_is_of_mass(t: &tab::Table, unit: usize, mass: usize, qty: Option<usize>) -> bool {
    let Some(u) = t.at[unit] else { return false };
    ["massunit", "weightunit"].contains(&tab::key(&t.heads[u]).as_str()) || t.at[mass].is_some_and(|m| u == m + 1) || qty.is_none_or(|q| t.at[q].is_none())
}

/// The mass of a row whose table has a unit column: `said` is the cell of that column, `known` the unit of the heading or the command. Two units
/// that differ are not chosen between, and a unit that can be that of the quantity (2 with lb is two pounds, not two pieces) is not used.
pub fn mass_said(text: &str, said: &str, of_mass: bool, known: &Option<String>, opt: &str) -> Result<f64, String> {
    if pieces(said) {
        return cell(text, Kind::MASS, known, "mass", opt);
    }
    if !of_mass {
        return Err(format!("the unit \"{said}\" can be that of the quantity, which is then not a number of pieces. Put the unit of the mass in its heading or its cell, or name the column mass unit."));
    }
    let Some((f, k)) = unit_word(said) else { return Err(format!("the unit \"{said}\" is not recognized. Write kg, g, lb or oz.")) };
    if k != Kind::MASS {
        return Err(format!("the unit \"{said}\" is not a unit of mass."));
    }
    // A heading can hold a unit that is not known, or a word such as "each", which is no unit.
    if known.as_deref().filter(|h| !pieces(h)).is_some_and(|h| unit_word(h) != Some((f, k))) {
        return Err(format!("the unit \"{said}\" is not the unit of the heading or the command, {}.", known.as_deref().unwrap_or("")));
    }
    // A cell that carries a unit itself has to say the same one.
    if read(text, Kind::NUMBER, "").is_err() {
        let own = text.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace() || ".+-".contains(c));
        if units(own) != Some((f, k)) {
            return Err(format!("the mass \"{text}\" and the unit \"{said}\" do not agree."));
        }
        return cell(text, Kind::MASS, &None, "mass", opt);
    }
    Ok(cell(text, Kind::NUMBER, &Some(String::new()), "mass", opt)? * f)
}

/// A plain number in a cell: no unit, no comma, finite.
pub fn plain(text: &str, what: &str) -> Result<f64, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err(format!("the {what} is blank."));
    }
    if t.contains(',') {
        return Err(format!("the {what} \"{t}\" has a comma. Write it with a point."));
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("the {what} \"{t}\" is not a number."))
}

/// A whole number of 1 or more, for an option.
pub fn count(name: &str, s: &str, most: usize) -> Result<usize, String> {
    s.trim().parse::<usize>().ok().filter(|n| *n >= 1 && *n <= most).ok_or_else(|| format!("{name} \"{s}\" has to be a whole number from 1 to {most}."))
}

fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// A date written 2026-12-22 as a number of days (counted from 1970-01-01). A date that does not exist is refused.
pub fn date(what: &str, s: &str) -> Result<i64, String> {
    let t = s.trim();
    let bad = || format!("the {what} \"{t}\" is not a date. Write it as year-month-day, as in 2026-12-22.");
    let p: Vec<&str> = t.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return Err(bad());
    }
    let (y, m, d) = (p[0].parse::<i64>().map_err(|_| bad())?, p[1].parse::<i64>().map_err(|_| bad())?, p[2].parse::<i64>().map_err(|_| bad())?);
    let dim = [31, if leap(y) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d < 1 || d > dim[(m - 1) as usize] {
        return Err(format!("the {what} \"{t}\" is not a day of the calendar."));
    }
    // Days from the civil date (the usual algorithm of Howard Hinnant).
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok(era * 146_097 + doe - 719_468)
}

/// A list of words divided by `|`, trimmed, blanks left out.
pub fn words(s: &str) -> Vec<String> {
    s.split('|').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect()
}
