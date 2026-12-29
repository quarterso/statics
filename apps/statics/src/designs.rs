//! Row 94: alternate designs beside each other: `statics designs COMMAND A B [C ...] [--value NAME --goal least|most] [--json]`.
//!
//! COMMAND is a command of Statics that takes one file and answers with checks. Every design is worked by it now. A design holds when each
//! of its checks passes, and when it was held to every check that another design was held to. With `--value` the designs that hold are ranked by that number.

use quarter_units::number;
use serde_json::Value;

use crate::job::Job;
use crate::margins::Say;
use crate::more_a::file_name;
use crate::rerun::{checks, One, Run};
use crate::shop::{fail, pass};
use crate::verdict::{bad, Check};

const USAGE: &str = "usage: statics designs COMMAND A B [C ...] [--value NAME --goal least|most] [--json]";

struct Design {
    name: String,
    checks: Vec<One>,
    code: i32,
    value: Option<(f64, String)>,
}

fn work(cmd: &str, files: &[&String], want: Option<(&str, bool)>, run: Run) -> Result<Job, String> {
    let mut all: Vec<Design> = vec![];
    for f in files {
        let (out, err, code) = run(cmd, &[f.to_string(), "--json".into()]).ok_or_else(|| format!("\"{cmd}\" is not a command that works one file with checks."))?;
        if ![0, 3, 5].contains(&code) {
            return Err(format!("{f} was refused by {cmd}: {}", err.trim()));
        }
        let v: Value = serde_json::from_str(&out).map_err(|_| format!("{cmd} gives no answer that can be compared."))?;
        let list = checks(&v).filter(|c| !c.is_empty()).ok_or_else(|| format!("{cmd} gives no checks that can be compared."))?;
        let value = want.and_then(|(name, _)| v["values"].as_array()?.iter().find(|x| x["name"] == name).and_then(|x| Some((x["value"].as_f64()?, x["unit"].as_str()?.to_string()))));
        all.push(Design { name: file_name(f), checks: list, code, value });
    }
    let mut names: Vec<String> = vec![];
    for c in all.iter().flat_map(|d| &d.checks) {
        if !names.contains(&c.name) {
            names.push(c.name.clone());
        }
    }
    let mut j = Job::new(format!("{cmd}: {} designs beside each other", all.len()));
    for n in &names {
        let cells: Vec<String> = all.iter().map(|d| {
            let c = d.checks.iter().find(|c| c.name == *n);
            format!("{}: {}", d.name, c.map_or("not there".into(), |c| format!("{}{}", crate::verdict::word(c.say), c.margin.map_or(String::new(), |m| format!(", margin {} {}", number(m), c.unit).trim_end().to_string()))))
        }).collect();
        j.lines.push(format!("{n}: {}", cells.join("; ")));
    }
    let (mut hold, mut open) = (vec![], vec![]);
    for d in &all {
        let failed: Vec<&str> = d.checks.iter().filter(|c| c.say == Say::Fail).map(|c| c.name.as_str()).collect();
        let missing: Vec<&str> = names.iter().filter(|n| !d.checks.iter().any(|c| c.name == **n && c.say != Say::NotChecked)).map(String::as_str).collect();
        if d.code == 3 || !failed.is_empty() {
            j.lines.push(format!("[does not hold] {}: {}", d.name, failed.join(", ")));
        } else if d.code != 0 || !missing.is_empty() {
            j.lines.push(format!("[not known] {}: not checked: {}", d.name, missing.join(", ")));
            open.push(d.name.as_str());
        } else {
            j.lines.push(format!("[holds] {}", d.name));
            hold.push(d);
        }
    }
    j.value("designs that hold", hold.len() as f64, "");
    let name = "a design is feasible";
    j.checks.push(if !hold.is_empty() {
        pass(name, hold.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", "))
    } else if open.is_empty() {
        fail(name, "every design fails a check.")
    } else {
        Check::not_checked(name, format!("no design passes, and {} was not checked whole.", open.join(", ")))
    });
    if let Some((what, least)) = want {
        let name = "best of the designs that hold";
        let mut ranked: Vec<(&str, f64, &str)> = hold.iter().filter_map(|d| d.value.as_ref().map(|v| (d.name.as_str(), v.0, v.1.as_str()))).collect();
        ranked.sort_by(|a, b| if least { a.1.total_cmp(&b.1) } else { b.1.total_cmp(&a.1) });
        ranked.iter().enumerate().for_each(|(i, r)| j.lines.push(format!("{}. {}: {what} {} {}", i + 1, r.0, number(r.1), r.2).trim_end().to_string()));
        j.checks.push(match ranked.first() {
            None => Check::not_checked(name, format!("no design that holds gives the value \"{what}\".")),
            Some(_) if ranked.len() < hold.len() => Check::not_checked(name, format!("a design that holds does not give the value \"{what}\".")),
            Some(_) if ranked.iter().any(|r| r.2 != ranked[0].2) => Check::not_checked(name, "the designs give it in other units."),
            Some(_) if !open.is_empty() => Check::not_checked(name, format!("{} is not known to hold or not, and may be better.", open.join(", "))),
            Some(b) if ranked.iter().filter(|r| r.1 == b.1).count() > 1 => Check::not_checked(name, format!("two designs or more share {what} {}.", number(b.1))),
            Some(b) => pass(name, format!("{}: {what} {} {}", b.0, number(b.1), b.2).trim_end().to_string()),
        });
    }
    j.notes.push(format!("Feasible here means that every check of {cmd} passes. What {cmd} does not work out is not judged for any design."));
    Ok(j)
}

pub fn cli(args: &[String], run: Run) -> (String, String, i32) {
    let (mut js, mut value, mut goal, mut words) = (false, None::<&String>, None::<&String>, vec![]);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--value" if value.is_none() => value = it.next(),
            "--goal" if goal.is_none() => goal = it.next(),
            f if f.starts_with("--") => return bad(USAGE.into()),
            _ => words.push(a),
        }
    }
    let Some((cmd, files)) = words.split_first() else { return bad(USAGE.into()) };
    let want = match (value, goal.map(|g| g.as_str())) {
        (None, None) => None,
        (Some(v), Some("least")) => Some((v.as_str(), true)),
        (Some(v), Some("most")) => Some((v.as_str(), false)),
        _ => return bad(format!("--value NAME and --goal least or most go together.\n{USAGE}")),
    };
    if files.len() < 2 {
        return bad(format!("two designs or more are needed.\n{USAGE}"));
    }
    match work(cmd, files, want, run) { Ok(j) => j.out(js), Err(e) => bad(e) }
}
