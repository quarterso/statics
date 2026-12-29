//! Row 237: each calculation tied to the revision of the drawing and of the loads that it was made for:
//! `statics ties TIES.csv --register REGISTER.csv [--json]`.
//!
//! TIES has a row for each calculation and document: the file of the calculation, its SHA-256 when it was tied, the document and its
//! revision. REGISTER has the revision of each document that is in force, and whether it is a drawing or loads. A calculation passes when
//! its file did not change, each of its documents is still at that revision, and it has a drawing and loads.

use std::path::Path;

use crate::job::{read_text, Job};
use crate::release::file_under;
use crate::shop::{fail, pass};
use crate::tab;
use crate::verdict::{bad, parse_args, Check};

const USAGE: &str = "usage: statics ties TIES.csv --register REGISTER.csv [--json]\n";
const TIES: [(&str, &[&str]); 5] = [("calculation", &["calculation"]), ("file", &["file"]), ("sha256", &["sha256"]), ("document", &["document"]), ("revision", &["revision", "rev"])];
const REGISTER: [(&str, &[&str]); 3] = [("document", &["document"]), ("kind", &["kind"]), ("revision", &["revision", "rev"])];

fn read(text: &str, end: &str, what: &str, columns: &[(&str, &[&str])], blank: Option<usize>) -> Result<Vec<(usize, Vec<String>)>, String> {
    let t = tab::read(text, end, what, columns)?;
    if let Some(k) = t.at.iter().position(Option::is_none) {
        return Err(format!("the {what}: the column \"{}\" is missing.", columns[k].0));
    }
    if t.rows.is_empty() {
        return Err(format!("the {what} has no row."));
    }
    t.rows.iter().map(|r| {
        let v: Vec<String> = (0..columns.len()).map(|k| t.cell(r, k).to_string()).collect();
        let empty = (0..v.len()).find(|k| v[*k].is_empty() && Some(*k) != blank);
        match empty {
            Some(k) => Err(format!("the {what}, line {}: the {} is blank.", r.line, columns[k].0)),
            None => Ok((r.line, v)),
        }
    }).collect()
}

struct Calc {
    name: String,
    file: String,
    sha: String,
    /// Document and revision.
    on: Vec<(String, String)>,
}

pub fn run(ties: &str, register: &str, dir: &Path) -> Result<Job, String> {
    let mut now: Vec<(String, String, String)> = vec![];
    for (line, v) in read(register, "end of the register", "register", &REGISTER, None)? {
        if !["drawing", "loads", "other"].contains(&v[1].as_str()) {
            return Err(format!("the register, line {line}: the kind is drawing, loads or other, not \"{}\".", v[1]));
        }
        if now.iter().any(|n| n.0 == v[0]) {
            return Err(format!("the register, line {line}: \"{}\" is there twice. Only the revision in force stands in it.", v[0]));
        }
        now.push((v[0].clone(), v[1].clone(), v[2].clone()));
    }
    let mut all: Vec<Calc> = vec![];
    for (line, v) in read(ties, "end of the ties", "table of ties", &TIES, Some(2))? {
        let at = match all.iter().position(|c| c.name == v[0]) {
            Some(at) if all[at].file != v[1] || !all[at].sha.eq_ignore_ascii_case(&v[2]) => return Err(format!("line {line}: \"{}\" has another file or SHA-256 than in the row before.", v[0])),
            Some(at) => at,
            None => {
                all.push(Calc { name: v[0].clone(), file: v[1].clone(), sha: v[2].clone(), on: vec![] });
                all.len() - 1
            }
        };
        if all[at].on.iter().any(|o| o.0 == v[3]) {
            return Err(format!("line {line}: \"{}\" is tied to \"{}\" twice.", v[0], v[3]));
        }
        all[at].on.push((v[3].clone(), v[4].clone()));
    }
    let mut j = Job::new("Calculations and the revisions that they were made for");
    for c in &all {
        let name = format!("{}: the file", c.name);
        let sum = file_under(dir, &c.file).and_then(|p| quarter_report::read_file(&p, crate::LARGEST_FILE).map(|b| quarter_report::sha256(&b)).map_err(|e| format!("{}: {e}", c.file)));
        j.checks.push(match sum {
            Err(e) => Check::not_checked(name, format!("it was not read: {e}")),
            Ok(s) if c.sha.is_empty() => Check::not_checked(name, format!("it is not tied yet. Its SHA-256 now is {s}")),
            Ok(s) if s.eq_ignore_ascii_case(&c.sha) => pass(name, format!("{} is as it was tied", c.file)),
            Ok(s) => fail(name, format!("{} changed since it was tied. Its SHA-256 now is {s}", c.file)),
        });
        for (doc, rev) in &c.on {
            let name = format!("{}: {doc}", c.name);
            j.checks.push(match now.iter().find(|n| n.0 == *doc) {
                None => Check::not_checked(name, format!("{doc} is not in the register, so the revision in force is not known.")),
                Some(n) if n.2 == *rev => pass(name, format!("made for revision {rev}, which is in force")),
                Some(n) => fail(name, format!("made for revision {rev}, and revision {} is in force: work it again", n.2)),
            });
        }
        let missing: Vec<&str> = ["drawing", "loads"].into_iter().filter(|k| !c.on.iter().any(|o| now.iter().any(|n| n.0 == o.0 && n.1 == *k))).collect();
        if !missing.is_empty() {
            j.checks.push(Check::not_checked(format!("{}: its documents", c.name), format!("it is tied to no {} of the register.", missing.join(" and no "))));
        }
    }
    for n in now.iter().filter(|n| !all.iter().any(|c| c.on.iter().any(|o| o.0 == n.0))) {
        j.notes.push(format!("No calculation is tied to {} revision {}.", n.0, n.2));
    }
    j.notes.push("The register is taken as typed. Whether a calculation used the right numbers of its documents is not looked at here.".into());
    Ok(j)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--register"]) { Ok(a) => a, Err(e) => return bad(e) };
    let work = || -> Result<Job, String> {
        let register = a.get("--register").ok_or_else(|| format!("--register is missing. {USAGE}"))?;
        run(&read_text(&a.file)?, &read_text(register)?, Path::new(&a.file).parent().unwrap_or(Path::new("")))
    };
    match work() { Ok(j) => j.out(a.json), Err(e) => bad(e) }
}
