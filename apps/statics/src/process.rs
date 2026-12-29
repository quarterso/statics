//! Row 98: a process for the part and the volume: `statics process PROCESSES.csv --quantity 500 --material "PA66" --wall "2 mm" --size "120 mm"
//! --tolerance "0.1 mm" [--json]`.
//!
//! ```text
//! process,tooling cost,cost each,materials,least wall (mm),largest size (mm),tolerance (mm),source
//! milling,200,18,6061 + PA66,0.8,600,0.05,quote 12
//! end of the processes
//! ```
//! A process fits when it takes the material, makes the thinnest wall and the largest size, and holds the closest tolerance. The cost is the tooling
//! and the cost each times the quantity. The quantities at which another process gets cheaper are told. The table is yours: no cost is built in.

use quarter_units::{number, Kind};

use crate::job::Job;
use crate::more_a::{names_cell, number_cell};
use crate::shop::{fail, pass, says_nothing};
use crate::tab;
use crate::verdict::{bad, parse_args, quantity, read_file, Args, Check};

pub const END: &str = "end of the processes";
const USAGE: &str = "usage: statics process PROCESSES.csv --quantity N --material M --wall \"2 mm\" --size \"120 mm\" --tolerance \"0.1 mm\" [--json]";
const COLUMNS: [(&str, &[&str]); 8] = [
    ("process", &["process", "name"]),
    ("tooling cost", &["toolingcost", "tooling"]),
    ("cost each", &["costeach", "each"]),
    ("materials", &["materials", "material"]),
    ("least wall", &["leastwallmm"]),
    ("largest size", &["largestsizemm"]),
    ("tolerance", &["tolerancemm"]),
    ("source", &["source"]),
];

struct Line {
    name: String,
    tooling: f64,
    each: f64,
}

fn work(text: &str, a: &Args) -> Result<Job, String> {
    let need = |k: &str| a.get(k).ok_or_else(|| format!("{k} is needed.\n{USAGE}"));
    let count = a.number("--quantity")?.filter(|n| *n >= 1. && n.fract() == 0.).ok_or_else(|| format!("--quantity is a whole number of 1 or more.\n{USAGE}"))?;
    let material = need("--material")?.trim().to_string();
    let mm = |k: &str| -> Result<f64, String> {
        let v = quantity(k, need(k)?, Kind::LENGTH)? * 1e3;
        if v > 0. { Ok(v) } else { Err(format!("{k} has to be more than 0.")) }
    };
    let (wall, size, tolerance) = (mm("--wall")?, mm("--size")?, mm("--tolerance")?);
    let t = tab::read(text, END, "process table", &COLUMNS)?;
    if t.at.iter().any(Option::is_none) {
        return Err(format!("the process table needs the columns {}.", COLUMNS.map(|c| c.0).join(", ")));
    }
    let mut j = Job::new(format!("A process for {} parts of {material}", number(count)));
    let (mut fits, mut open): (Vec<Line>, Vec<(String, Option<f64>)>) = (vec![], vec![]);
    let mut names: Vec<String> = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0).to_string();
        if name.is_empty() || names.contains(&name.to_lowercase()) {
            return Err(format!("line {}: the process \"{name}\" has no name or is there twice.", r.line));
        }
        names.push(name.to_lowercase());
        let cell = |c: usize| number_cell(COLUMNS[c].0, r.line, t.cell(r, c));
        let (tooling, each, w, s, tol) = (cell(1)?, cell(2)?, cell(4)?, cell(5)?, cell(6)?);
        let materials = names_cell(t.cell(r, 3));
        let mut no = vec![];
        let mut blank = vec![];
        if materials.is_empty() { blank.push("materials") } else if !materials.iter().any(|m| m.eq_ignore_ascii_case(&material)) { no.push(format!("it does not take {material}")) }
        // Sizes come out of units, so the last digit is let go.
        let near = 1e-9;
        match w { None => blank.push("least wall"), Some(w) if wall < w * (1. - near) => no.push(format!("a wall of {} mm is under its {} mm", number(wall), number(w))), _ => {} }
        match s { None => blank.push("largest size"), Some(s) if size > s * (1. + near) => no.push(format!("{} mm is over its {} mm", number(size), number(s))), _ => {} }
        match tol { None => blank.push("tolerance"), Some(l) if tolerance < l * (1. - near) => no.push(format!("it holds {} mm and {} mm is asked", number(l), number(tolerance))), _ => {} }
        let cost = tooling.zip(each).map(|(t, e)| t + e * count);
        if tooling.is_none() || each.is_none() { blank.push("cost") }
        if says_nothing(t.cell(r, 7)) { blank.push("source") }
        if !no.is_empty() {
            j.lines.push(format!("[does not fit] {name}: {}", no.join("; ")));
        } else if !blank.is_empty() {
            j.lines.push(format!("[not known] {name}: blank: {}", blank.join(", ")));
            open.push((name, cost));
        } else if let (Some(tooling), Some(each)) = (tooling, each) {
            fits.push(Line { name, tooling, each });
        }
    }
    let total = |l: &Line| l.tooling + l.each * count;
    fits.sort_by(|a, b| total(a).total_cmp(&total(b)));
    for l in &fits {
        j.value(format!("{}, cost of all", l.name), total(l), "");
        j.value(format!("{}, cost of one with its tooling", l.name), total(l) / count, "");
    }
    let name = "a process that fits";
    let Some(best) = fits.first() else {
        j.checks.push(if open.is_empty() { fail(name, "none of the table fits the part.") } else { Check::not_checked(name, "none is known to fit: a cell is blank.") });
        return Ok(j);
    };
    j.checks.push(pass(name, fits.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", ")));
    // An open one whose cost is known to be higher cannot take the place of the best.
    let rival: Vec<&str> = open.iter().filter(|o| o.1.is_none_or(|c| c <= total(best))).map(|o| o.0.as_str()).collect();
    let name = "the cheapest at this quantity";
    j.checks.push(if !rival.is_empty() {
        Check::not_checked(name, format!("{} may fit and be cheaper: a cell is blank.", rival.join(", ")))
    } else if fits.get(1).is_some_and(|l| total(l) == total(best)) {
        Check::not_checked(name, format!("{} and {} cost the same.", best.name, fits[1].name))
    } else {
        pass(name, format!("{}: {} for all", best.name, number(total(best))))
    });
    for l in &fits[1..] {
        // From this many parts on the one with the lower cost each is the cheaper one.
        if (l.each - best.each) * (l.tooling - best.tooling) < 0. {
            let at = (l.tooling - best.tooling) / (best.each - l.each);
            j.value(format!("quantity where {} and {} cost the same", best.name, l.name), at, "");
        }
    }
    j.notes.push("Cost is tooling and cost each only. Lead time, finish, strength of the made part, and tooling that wears out are not in it.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--quantity", "--material", "--wall", "--size", "--tolerance"])?;
        Ok(work(&read_file(&a.file)?, &a).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(bad)
}
