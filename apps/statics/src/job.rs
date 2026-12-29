//! What the commands for rows 37 to 119 share: values told, checks with PASS / FAIL / Not checked, notes, and one way out
//! (text or `--json`) with the exit code of the suite: 0 pass, 3 a limit fails, 5 something not checked, 2 refused.

use quarter_units::{number, Kind};
use serde_json::{json, Value};

use crate::field::{self, Got};
use crate::verdict::{self, Check};

#[derive(Default)]
pub struct Job {
    pub title: String,
    pub values: Vec<(String, f64, String)>,
    pub lines: Vec<String>,
    pub checks: Vec<Check>,
    pub notes: Vec<String>,
}

impl Job {
    pub fn new(title: impl Into<String>) -> Job {
        Job { title: title.into(), ..Job::default() }
    }
    pub fn value(&mut self, name: impl Into<String>, v: f64, unit: &str) {
        self.values.push((name.into(), v, unit.into()));
    }
    pub fn value_of(&self, name: &str) -> Option<f64> {
        self.values.iter().find(|v| v.0 == name).map(|v| v.1)
    }
    pub fn check(&self, name: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.name == name)
    }
    /// The value is at most the limit; with no limit typed it is Not checked.
    pub fn at_most(&mut self, name: &str, v: f64, limit: Option<f64>, unit: &str) {
        self.checks.push(match limit {
            Some(l) => Check::at_most(name, v, l, unit, format!("{} {unit} against at most {} {unit}", number(v), number(l))),
            None => Check::not_checked(name, format!("{} {unit}. No limit was typed.", number(v))),
        });
    }
    pub fn at_least(&mut self, name: &str, v: f64, limit: Option<f64>, unit: &str) {
        self.checks.push(match limit {
            Some(l) => Check::at_least(name, v, l, unit, format!("{} {unit} against at least {} {unit}", number(v), number(l))),
            None => Check::not_checked(name, format!("{} {unit}. No limit was typed.", number(v))),
        });
    }
    pub fn code(&self) -> i32 {
        if self.checks.is_empty() {
            5
        } else {
            verdict::code(&self.checks)
        }
    }
    pub fn json(&self) -> Value {
        let c = self.code();
        json!({"result": verdict::result_word(c), "exit": c, "title": self.title,
            "values": self.values.iter().map(|(n, v, u)| json!({"name": n, "value": v, "unit": u})).collect::<Vec<_>>(),
            "lines": self.lines, "checks": verdict::checks_json(&self.checks), "notes": self.notes})
    }
    pub fn text(&self) -> String {
        let mut t = format!("{}\n", self.title);
        for (n, v, u) in &self.values {
            t += format!("  {n}: {} {u}", number(*v)).trim_end();
            t.push('\n');
        }
        self.lines.iter().for_each(|l| t += &format!("{l}\n"));
        t += &verdict::checks_text(&self.checks);
        self.notes.iter().for_each(|l| t += &format!("{l}\n"));
        t
    }
    pub fn out(&self, js: bool) -> (String, String, i32) {
        if js {
            verdict::pretty(&self.json(), self.code())
        } else {
            (self.text(), String::new(), self.code())
        }
    }
}

/// `statics NAME FILE [--json]`: the file is read and worked out.
pub fn one_file(name: &str, argv: &[String], work: impl Fn(&str) -> Result<Job, String>) -> (String, String, i32) {
    let usage = format!("usage: statics {name} FILE [--json]");
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [file] = files[..] else { return verdict::bad(format!("one file is needed. {usage}")) };
    if file.starts_with("--") {
        return verdict::bad(format!("{file} is not known. {usage}"));
    }
    match read_text(file).and_then(|t| work(&t).map_err(|e| format!("{file}: {e}"))) {
        Ok(j) => j.out(js),
        Err(e) => verdict::bad(e),
    }
}

pub fn read_text(path: &str) -> Result<String, String> {
    quarter_report::read_file(path, crate::LARGEST_FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| format!("{path}: {e}"))
}

/// The pieces of a line that are divided by ";".
pub fn segs(s: &str) -> Vec<&str> {
    s.split(';').map(str::trim).filter(|s| !s.is_empty()).collect()
}

/// Three plain numbers, divided by spaces.
pub fn three(name: &str, line: usize, s: &str) -> Result<[f64; 3], String> {
    let v: Vec<&str> = s.split_whitespace().collect();
    if v.len() != 3 {
        return Err(format!("line {line}: {name} \"{s}\" has to be three numbers."));
    }
    Ok([field::bare(name, line, v[0])?, field::bare(name, line, v[1])?, field::bare(name, line, v[2])?])
}

/// A quantity in one piece of a line.
pub fn q(name: &str, line: usize, s: &str, kind: Kind) -> Result<f64, String> {
    field::qty(name, &(line, s.to_string()), kind)
}

/// A line that has to be there, as a quantity of more than 0.
pub fn need_pos(b: &mut field::Book, key: &str, kind: Kind) -> Result<f64, String> {
    let g: Got = b.need(key, "Write it with its unit.")?;
    field::pos(key, &g, kind)
}

/// A line that may be there, as a quantity of more than 0.
pub fn opt_pos(b: &mut field::Book, key: &str, kind: Kind) -> Result<Option<f64>, String> {
    b.once(key)?.map(|g| field::pos(key, &g, kind)).transpose()
}

/// Whether the help of a command is asked for.
pub fn asks_help(argv: &[String]) -> bool {
    argv.iter().any(|a| matches!(a.as_str(), "--help" | "-h"))
}

/// All that is missing or wrong in a file, in one answer. One thing reads as it always did.
pub fn all_of(errs: Vec<String>, command: &str) -> String {
    let more = format!("A short example of the file: statics {command} --help");
    match &errs[..] {
        [one] => format!("{one}\n{more}"),
        _ => format!("{} things are missing or wrong:\n{}\n{more}", errs.len(), errs.iter().map(|e| format!("  {e}")).collect::<Vec<_>>().join("\n")),
    }
}

/// The names in quotes, as they are listed in a message: "minus", "direction".
pub fn quoted(names: &[&str]) -> String {
    names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")
}
