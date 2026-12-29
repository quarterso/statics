//! What the commands of round eight share: a check that is PASS, FAIL with its margin, or Not checked with its reason, the exit code
//! that goes with a list of them, and the reading of the command line (one file, options that take a value, `--json`).
//!
//! Exit codes are the suite's: 0 every check passes, 3 a limit fails, 5 something was not checked, 2 the input is refused.
//! FAIL beats Not checked, and Not checked beats PASS. A value exactly at its limit passes (to 12 digits); just past it fails.

use serde_json::{json, Value};

use crate::margins::Say;

const TOL: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct Check {
    pub name: String,
    pub say: Say,
    /// How far inside the limit, in `unit`: 0 or more passes, below 0 fails.
    pub margin: Option<f64>,
    pub unit: String,
    pub detail: String,
}

impl Check {
    pub fn not_checked(name: impl Into<String>, why: impl Into<String>) -> Check {
        Check { name: name.into(), say: Say::NotChecked, margin: None, unit: String::new(), detail: why.into() }
    }

    /// The value has to be at most the limit (both in `unit`).
    pub fn at_most(name: impl Into<String>, value: f64, limit: f64, unit: &str, detail: impl Into<String>) -> Check {
        Check::judged(name.into(), value, limit, true, unit, detail.into())
    }

    /// The value has to be at least the limit (both in `unit`).
    pub fn at_least(name: impl Into<String>, value: f64, limit: f64, unit: &str, detail: impl Into<String>) -> Check {
        Check::judged(name.into(), value, limit, false, unit, detail.into())
    }

    /// A result that is already a margin: it passes at 0 or more (to 12 digits of `scale`).
    pub fn with_margin(name: impl Into<String>, margin: f64, scale: f64, unit: &str, detail: impl Into<String>) -> Check {
        let name = name.into();
        if !margin.is_finite() || !scale.is_finite() {
            return Check::not_checked(name, "the numbers are too large or too small: the result is not a number.");
        }
        let pass = margin >= -TOL * scale.abs();
        Check { name, say: if pass { Say::Pass } else { Say::Fail }, margin: Some(if pass { margin.max(0.) } else { margin }), unit: unit.to_string(), detail: detail.into() }
    }

    fn judged(name: String, value: f64, limit: f64, upper: bool, unit: &str, detail: String) -> Check {
        if !value.is_finite() || !limit.is_finite() {
            return Check::not_checked(name, "the numbers are too large or too small: the result is not a number.");
        }
        let margin = if upper { limit - value } else { value - limit };
        let pass = margin >= -TOL * value.abs().max(limit.abs());
        Check { name, say: if pass { Say::Pass } else { Say::Fail }, margin: Some(if pass { margin.max(0.) } else { margin }), unit: unit.to_string(), detail }
    }
}

pub fn word(s: Say) -> &'static str {
    match s {
        Say::Pass => "PASS",
        Say::Fail => "FAIL",
        Say::NotChecked => "Not checked",
    }
}

/// 3 when a limit fails, 5 when something was not checked, else 0.
pub fn code(checks: &[Check]) -> i32 {
    if checks.iter().any(|c| c.say == Say::Fail) {
        3
    } else if checks.iter().any(|c| c.say == Say::NotChecked) {
        5
    } else {
        0
    }
}

pub fn result_word(code: i32) -> &'static str {
    match code {
        0 => "pass",
        3 => "fail",
        _ => "not checked",
    }
}

pub fn checks_json(checks: &[Check]) -> Vec<Value> {
    checks
        .iter()
        .map(|c| json!({"check": c.name, "result": word(c.say), "margin": c.margin, "margin_unit": c.unit, "detail": c.detail, "not_checked": if c.say == Say::NotChecked { Some(c.detail.clone()) } else { None }}))
        .collect()
}

pub fn check_line(c: &Check) -> String {
    match c.say {
        Say::NotChecked => format!("[Not checked] {}: {}\n", c.name, c.detail),
        _ => {
            let m = c.margin.map_or(String::new(), |m| format!(" (margin {}{})", quarter_units::number(m), if c.unit.is_empty() { String::new() } else { format!(" {}", c.unit) }));
            format!("[{}] {}: {}{m}\n", word(c.say), c.name, c.detail)
        }
    }
}

pub fn checks_text(checks: &[Check]) -> String {
    checks.iter().map(check_line).collect()
}

pub fn bad(m: String) -> (String, String, i32) {
    (String::new(), format!("refused: {m}\n"), 2)
}

pub fn pretty(v: &Value, code: i32) -> (String, String, i32) {
    (format!("{}\n", serde_json::to_string_pretty(v).unwrap_or_default()), String::new(), code)
}

/// The command line: one file, options that take a value (each at most once), and `--json`.
pub struct Args {
    pub json: bool,
    pub file: String,
    opts: Vec<(String, String)>,
}

impl Args {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.opts.iter().find(|o| o.0 == key).map(|o| o.1.as_str())
    }

    /// A plain finite number given with an option.
    pub fn number(&self, key: &str) -> Result<Option<f64>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => plain_number(key, v).map(Some),
        }
    }
}

pub fn plain_number(what: &str, s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s.contains(',') {
        return Err(format!("{what} \"{s}\" has a comma. Write it without a comma."));
    }
    s.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{what} \"{s}\" is not a number."))
}

pub fn parse_args(argv: &[String], usage: &str, valued: &[&str]) -> Result<Args, String> {
    let (mut js, mut file, mut opts) = (false, None::<String>, Vec::<(String, String)>::new());
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--json" {
            if js {
                return Err(format!("--json is there twice.\n{usage}"));
            }
            js = true;
        } else if valued.contains(&a.as_str()) {
            let Some(v) = argv.get(i + 1) else { return Err(format!("{a} needs a value.\n{usage}")) };
            if opts.iter().any(|o| &o.0 == a) {
                return Err(format!("{a} is there twice.\n{usage}"));
            }
            opts.push((a.clone(), v.clone()));
            i += 1;
        } else if a.starts_with("--") {
            return Err(format!("{a} is not known.\n{usage}"));
        } else if file.replace(a.clone()).is_some() {
            return Err(format!("one file is needed.\n{usage}"));
        }
        i += 1;
    }
    let Some(file) = file else { return Err(format!("one file is needed.\n{usage}")) };
    Ok(Args { json: js, file, opts })
}

/// The command line of a command that takes no file: options that take a value (each at most once) and `--json`. A word that is no option is refused.
pub fn parse_options(argv: &[String], usage: &str, valued: &[&str]) -> Result<Args, String> {
    let (mut js, mut opts) = (false, Vec::<(String, String)>::new());
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--json" {
            if js {
                return Err(format!("--json is there twice.\n{usage}"));
            }
            js = true;
        } else if valued.contains(&a.as_str()) {
            let Some(v) = argv.get(i + 1) else { return Err(format!("{a} needs a value.\n{usage}")) };
            if opts.iter().any(|o| &o.0 == a) {
                return Err(format!("{a} is there twice.\n{usage}"));
            }
            opts.push((a.clone(), v.clone()));
            i += 1;
        } else if a.starts_with("--") {
            return Err(format!("{a} is not known.\n{usage}"));
        } else {
            return Err(format!("\"{a}\" is not understood: this command takes options only.\n{usage}"));
        }
        i += 1;
    }
    Ok(Args { json: js, file: String::new(), opts })
}

pub fn read_file(file: &str) -> Result<String, String> {
    quarter_report::read_file(file, crate::LARGEST_FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| format!("{file}: {e}"))
}

/// A number in percent: "15 percent" or "15 %". Nothing else is taken.
pub fn percent(name: &str, line: usize, s: &str) -> Result<f64, String> {
    let t = s.trim();
    let num = t.strip_suffix("percent").or_else(|| t.strip_suffix('%')).ok_or_else(|| format!("line {line}: {name} \"{t}\" has to be a number and the word percent, as in 15 percent."))?;
    crate::field::bare(name, line, num)
}

/// The standard normal distribution function and its inverse.
pub fn phi(z: f64) -> f64 {
    crate::basis::phi(z)
}

pub fn phi_inv(p: f64) -> f64 {
    let (mut lo, mut hi) = (-40.0_f64, 40.0_f64);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if phi(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// A quantity with its unit written, for an option of the command line. A value without a unit is not taken for one.
pub fn quantity(name: &str, s: &str, kind: quarter_units::Kind) -> Result<f64, String> {
    let t = s.trim();
    if t.contains(',') {
        return Err(format!("{name} \"{t}\" has a comma. Write it without a comma: it can mean two numbers."));
    }
    let v = quarter_units::read(t, kind, "").map_err(|e| {
        if e.starts_with("This has to be") && t.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            format!("{name} \"{t}\" has no unit. Write the unit: nothing is taken for a missing one.")
        } else {
            format!("{name} \"{t}\": {e}")
        }
    })?;
    if !v.is_finite() {
        return Err(format!("{name} \"{t}\" is not a finite number."));
    }
    Ok(v)
}
