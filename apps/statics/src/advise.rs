//! Row 115: a change of a design that removes a failure: `statics advise COMMAND FILE --change "LINE" [--change "LINE" ...] [--within 3] [--json]`.
//!
//! FILE fails a check of COMMAND. Each line that you allow to change is made larger and smaller in steps, by itself, up to `--within` times,
//! and the smallest change found with which every check passes is told. The new value is rounded to three digits and worked again as it is told.

use quarter_units::number;

use crate::job::{read_text, Job};
use crate::rerun::Run;
use crate::shop::{fail, pass};
use crate::verdict::{bad, plain_number, Check};

const USAGE: &str = "usage: statics advise COMMAND FILE --change \"LINE\" [--change \"LINE\" ...] [--within 3] [--json]";
const STEPS: i32 = 60;

struct Place {
    /// Where the number stands in the text.
    from: usize,
    to: usize,
    value: f64,
    unit: String,
}

/// The number of the one line of this name. The rest of the line is its unit.
fn place(text: &str, key: &str) -> Result<Place, String> {
    let same = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let mut found = None;
    let mut at = 0;
    for raw in text.split_inclusive('\n') {
        if let Some(p) = raw.find([':', '=']) {
            if !raw.trim_start().starts_with('#') && same(&raw[..p]) == same(key) {
                if found.is_some() {
                    return Err(format!("the line \"{key}\" is there twice, so it is not clear which to change."));
                }
                found = Some((at + p + 1, raw[p + 1..].trim_end().to_string()));
            }
        }
        at += raw.len();
    }
    let (start, val) = found.ok_or_else(|| format!("the file has no line \"{key}\"."))?;
    let lead = val.len() - val.trim_start().len();
    let body = val.trim_start();
    let end = body.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(body.len());
    let unit = body[end..].trim().to_string();
    let value: f64 = body[..end].parse().map_err(|_| format!("the line \"{key}\" does not hold one plain number."))?;
    // "1e3 mm": the power of ten would be left behind as a unit.
    let power = unit.strip_prefix(['e', 'E']).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+'));
    if power || unit.starts_with(|c: char| c.is_ascii_digit()) || unit.contains([',', ';', ':', '+']) || value == 0. || !value.is_finite() {
        return Err(format!("the line \"{key}\" does not hold one number that can be scaled."));
    }
    Ok(Place { from: start + lead, to: start + lead + end, value, unit })
}

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Three digits, away from the old value, so that the rounding does not undo the change.
fn rounded(v: f64, up: bool) -> f64 {
    let size = 10f64.powf(v.abs().log10().floor() - 2.);
    let n = v / size;
    let n = if (n - n.round()).abs() < 1e-6 { n.round() } else if up { n.ceil() } else { n.floor() };
    n * size
}

fn work(cmd: &str, file: &str, keys: &[&String], within: f64, run: Run) -> Result<Job, String> {
    let text = read_text(file)?;
    let first = run(cmd, &[file.to_string(), "--json".into()]).ok_or_else(|| format!("\"{cmd}\" is not a command that can be worked here."))?;
    let mut j = Job::new(format!("{cmd}: a change that removes the failure of {}", crate::more_a::file_name(file)));
    let name = "a change that makes every check pass";
    match first.2 {
        0 => {
            j.checks.push(pass(name, "none is needed: every check passes as it is."));
            return Ok(j);
        }
        3 => {}
        5 => {
            j.checks.push(Check::not_checked(name, "nothing fails, but something is not checked. Enter what is missing first."));
            return Ok(j);
        }
        _ => return Err(format!("{file} was refused by {cmd}: {}", first.1.trim())),
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let folder = Folder(std::env::temp_dir().join(format!("statics-advise-{}-{nanos}", std::process::id())));
    std::fs::create_dir(&folder.0).map_err(|e| format!("no folder for the trials: {e}"))?;
    let trial = folder.0.join(crate::more_a::file_name(file));
    let mut wrong = None;
    let mut holds = |p: &Place, v: &str| -> bool {
        let now = format!("{}{v}{}", &text[..p.from], &text[p.to..]);
        if let Err(e) = std::fs::write(&trial, now) {
            wrong = Some(format!("a trial was not written: {e}"));
            return false;
        }
        run(cmd, &[trial.to_string_lossy().into_owned(), "--json".into()]).is_some_and(|r| r.2 == 0)
    };
    let mut found: Vec<(f64, String)> = vec![];
    for key in keys {
        let p = place(&text, key)?;
        let mut best: Option<(f64, String)> = None;
        for way in [1., -1.] {
            let f = |n: f64| within.powf(way * n / STEPS as f64);
            let Some(n) = (1..=STEPS).find(|n| holds(&p, &format!("{:e}", p.value * f(*n as f64)))) else { continue };
            let (mut no, mut ok) = (n as f64 - 1., n as f64);
            for _ in 0..40 {
                let mid = (no + ok) / 2.;
                if holds(&p, &format!("{:e}", p.value * f(mid))) { ok = mid } else { no = mid }
            }
            // Further away from the old value: larger when the number itself goes up.
            let v = p.value * f(ok);
            let told = [rounded(v, v > p.value), p.value * f(n as f64)].into_iter().map(number).find(|t| holds(&p, t));
            let Some(told) = told else { continue };
            let change = told.parse::<f64>().map_or(f64::MAX, |t| t / p.value - 1.);
            if best.as_ref().is_none_or(|b| change.abs() < b.0.abs()) {
                best = Some((change, told));
            }
        }
        match best {
            Some((change, told)) => {
                j.lines.push(format!("{key}: {} {u} to {told} {u} ({}{} %): every check passes", number(p.value), if change > 0. { "+" } else { "" }, number(change * 100.), u = p.unit));
                j.value(format!("new {key}"), told.parse().unwrap_or(f64::NAN), &p.unit);
                found.push((change, format!("{key} = {told} {}", p.unit).trim_end().to_string()));
            }
            None => j.lines.push(format!("{key}: no value within {} times removes the failure by itself", number(within))),
        }
    }
    if let Some(w) = wrong {
        return Err(w);
    }
    found.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    j.checks.push(match found.first() {
        Some(f) => pass(name, format!("{} is the smallest change found, {} %", f.1, number(f.0 * 100.))),
        None => fail(name, "none of the lines does it alone. Allow a larger change, or name other lines."),
    });
    j.notes.push(format!("Only what {cmd} checks is known: hold the changed design against its other calculations, cost and fit too. One line is changed at a time, in {STEPS} steps each way, so a small window between two steps can be missed. The file itself was not changed."));
    Ok(j)
}

pub fn cli(args: &[String], run: Run) -> (String, String, i32) {
    let (mut js, mut within, mut keys, mut words) = (false, 3., vec![], vec![]);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--change" | "--within" => {
                let Some(v) = it.next() else { return bad(format!("{a} needs a value.\n{USAGE}")) };
                if a == "--change" {
                    keys.push(v);
                } else {
                    match plain_number("--within", v) {
                        Ok(n) if n > 1. && n <= 100. => within = n,
                        Ok(_) => return bad("--within is more than 1 and up to 100.".into()),
                        Err(e) => return bad(e),
                    }
                }
            }
            f if f.starts_with("--") => return bad(USAGE.into()),
            _ => words.push(a),
        }
    }
    let [cmd, file] = words[..] else { return bad(USAGE.into()) };
    if keys.is_empty() {
        return bad(format!("name a line that may change.\n{USAGE}"));
    }
    match work(cmd, file, &keys, within, run) { Ok(j) => j.out(js), Err(e) => bad(e) }
}
