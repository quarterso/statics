//! What a bearing has to carry, and `statics bearing`, which chooses from a list that the person gives.
//!
//! No bearing is built in. The numbers of a bearing are its maker's, and the person brings them from the maker's page.

use quarter_units::{read, Kind};

use crate::bearing_list::{self, Say};
use crate::sheet::{Check, Sheet};
use crate::sums::number;

/// Said where a list is asked for, in the window and on the command line.
pub const NONE: &str = "No bearing list is built in. Use your own: a CSV file with the numbers from the maker's page.";
/// The form of a list, with made-up bearings.
pub const EXAMPLE: &str = include_str!("../samples/bearing-list.csv");

/// What a bearing has to do. Loads in N, turns in 1/s, life in s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Need {
    pub fr: f64,
    pub fa: f64,
    pub turns: f64,
    pub life: f64,
    pub still: f64,
    /// The bore in mm, when it is fixed.
    pub bore: Option<f64>,
}

fn one(text: &str, name: &str, kind: Kind, unit: &str) -> Result<f64, String> {
    if text.trim().is_empty() { return Err(format!("{name}: enter it.")) }
    read(text, kind, unit).map_err(|e| format!("{name}: {e}")).and_then(|v| if v.is_finite() { Ok(v) } else { Err(format!("{name}: enter a number.")) })
}

impl Need {
    /// Radial load, axial load, speed, life, static safety factor and bore, as a person writes them.
    pub fn read(fr: &str, fa: &str, turns: &str, life: &str, still: &str, bore: &str) -> Result<Need, String> {
        let above = |v: f64, name: &str| if v > 0. { Ok(v) } else { Err(format!("{name} must be greater than 0.")) };
        let (fr, fa) = (one(fr, "Radial load", Kind::FORCE, "N")?, one(fa, "Axial load, or 0 when there is none", Kind::FORCE, "N")?);
        if fr < 0. || fa < 0. { return Err("A load cannot be less than 0.".into()) }
        if fr == 0. && fa == 0. { return Err("The radial and the axial load are both zero, so there is nothing to choose for.".into()) }
        Ok(Need {
            fr,
            fa,
            turns: above(one(turns, "Speed", Kind::RATE, "rpm")?, "Speed")?,
            life: above(one(life, "Required life", Kind::TIME, "h")?, "Required life")?,
            still: if still.trim().is_empty() { 1. } else { above(one(still, "Static safety factor", Kind::NUMBER, "")?, "Static safety factor")? },
            bore: if bore.trim().is_empty() { None } else { Some(above(one(bore, "Bore", Kind::LENGTH, "mm")?, "Bore")? * 1e3) },
        })
    }

    /// What a sheet asks of its bearing: the loads and the speed of its boxes, and the two limits.
    pub fn of(c: &Check) -> Result<Need, String> {
        let limit = |id: &str| c.limits.get(id).cloned().unwrap_or_default();
        if limit("life").trim().is_empty() { return Err("Enter the least life under Limits, and a list of yours shows what reaches it.".into()) }
        Need::read(&c.value("fr"), &c.value("fa"), &c.value("turns"), &limit("life"), &limit("static"), "")
    }
}

const USAGE: &str = "usage: statics bearing --list BEARINGS.csv --radial N --axial N --speed RPM --life HOURS [--static FACTOR] [--bore MM] [--to SHEET.check] [--json]\n       statics bearing new BEARINGS.csv\nA load without a unit is in N, and the bore in mm. When one load is in pounds, each load needs its unit.\n";

/// `statics bearing`: what it prints, what it says on the side, and the exit code: 5 when some fit, as not all of a bearing can be
/// checked here, 3 when none does, 2 for what cannot be read.
pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    if args.first().is_some_and(|a| a == "new") {
        let [_, file] = args else { return bad(format!("new needs one file name.\n{USAGE}")) };
        if !file.to_lowercase().ends_with(".csv") { return bad(format!("{file}: the file must end in .csv.")) }
        if std::path::Path::new(file).exists() { return bad(format!("{file} is there already, and was left as it is.")) }
        return match std::fs::write(file, EXAMPLE) {
            Ok(()) => (format!("Saved {file}. Its bearings are made up and show the form. Replace every row with the numbers from the maker's page.\n"), String::new(), 0),
            Err(e) => bad(format!("{file}: {e}")),
        };
    }
    let names = ["--radial", "--axial", "--speed", "--life", "--static", "--bore", "--to", "--list"];
    let mut given: [Option<&String>; 8] = [None; 8];
    let (mut js, mut rest) = (false, args.iter());
    while let Some(a) = rest.next() {
        if a == "--json" {
            js = true;
            continue;
        }
        let Some(n) = names.iter().position(|x| x == a) else { return bad(format!("{a} is not known.\n{USAGE}")) };
        if given[n].is_some() { return bad(format!("{a} is there twice.")) }
        let Some(v) = rest.next().filter(|v| !v.trim().is_empty() && !v.starts_with("--")) else { return bad(format!("{a} needs a value.")) };
        given[n] = Some(v);
    }
    if let Some(n) = (0..4).find(|n| given[*n].is_none()) { return bad(format!("{} is missing.\n{USAGE}", names[n])) }
    let text = |n: usize| given[n].map_or("", |v| v.as_str());
    // 800 lbf beside a 250 that was meant as lbf too. A bore is in mm, as the usage says, also beside loads in pounds.
    if let Err(e) = crate::nounit::mixed(&[("--radial", text(0)), ("--axial", text(1))]) { return bad(e) }
    let need = match Need::read(text(0), text(1), text(2), text(3), text(4), text(5)) {
        Ok(n) => n,
        Err(e) => return bad(e),
    };
    let Some(list) = given[7] else { return bad(format!("{NONE} Give it with --list. `statics bearing new BEARINGS.csv` writes one to fill in.")) };
    let t = match quarter_report::read_text(list, crate::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|t| bearing_list::table(&need, &t)) {
        Ok(t) => t,
        Err(e) => return bad(format!("{list}: {e}")),
    };
    if t.rows.is_empty() { return bad(format!("{list}: no bearing of the list has a bore of {} mm.", number(need.bore.unwrap_or(0.)))) }
    let (out, code) = bearing_list::told(&t, js, list);
    let Some(file) = given[6] else { return (out, String::new(), code) };
    if !file.to_lowercase().ends_with(".check") { return bad(format!("{file}: the sheet must end in .check.")) }
    if std::path::Path::new(file).exists() { return bad(format!("{file} is there already, and was left as it is.")) }
    let Some(first) = t.rows.iter().find(|l| l.say == Say::Holds) else { return (out, "No sheet was saved, as no bearing holds.\n".into(), code) };
    let mut c = Check::new("bearing");
    first.fill(&mut c, list);
    c.given.extend([("fr", format!("{} N", need.fr)), ("fa", format!("{} N", need.fa)), ("turns", text(2).to_string())]);
    c.limits.extend([("life", text(3).to_string()), ("static", need.still.to_string())]);
    let sheet = Sheet { title: format!("Bearing {}", first.name), checks: vec![c], ..Sheet::default() };
    if let Err(e) = std::fs::write(file, sheet.to_text()) { return bad(format!("{file}: {e}")) }
    (out, format!("The sheet of {}, the first of the list that holds, was saved as {file}.\n", first.name), code)
}
