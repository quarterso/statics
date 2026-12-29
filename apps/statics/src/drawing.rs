//! Rows 28 and 42: a PDF drawing read, marked up, and its words checked:
//!
//! ```text
//! statics drawing FILE.pdf [--must "BREAK SHARP EDGES + RoHS"] [--expect "ASME Y14.5-2018 + third angle"] [--json]
//! statics drawing FILE.pdf --mark "TEXT" --page 1 --box "0.10 0.20 0.30 0.25" --by NAME
//! statics drawing FILE.pdf --done ID --by NAME
//! ```
//! It tells the notes, the standard with its edition, the angle of projection, the unit, and the open marks. A mark stands in a file beside the drawing (its name with .marks), which the drawing
//! itself is not changed by; its box is told in parts of the page, from the upper left. `--must` and `--expect` take several things, divided by " + ".
//!
//! An edition is told only when the words say it: a drawing that names ASME Y14.5 with no year is Not checked, and so is a projection that is drawn as a sign and not written.

use std::path::Path;

use quarter_markup::{Marks, Shape, Standing};

use crate::job::Job;
use crate::pdf::{self, Page};
use crate::shop::{fail, pass};
use crate::verdict::{bad, parse_args, Args, Check};

const USAGE: &str = "usage: statics drawing FILE.pdf [--must \"WORDS + WORDS\"] [--expect \"ASME Y14.5-2018 + third angle\"] [--json]\n       statics drawing FILE.pdf --mark \"TEXT\" --page N --box \"X Y X Y\" --by NAME\n       statics drawing FILE.pdf --done ID --by NAME";

/// Small letters, one space between words, and one sign for each kind of line and quote.
fn plain(s: &str) -> String {
    s.replace(['\u{2013}', '\u{2014}', '\u{2010}', '\u{2212}'], "-").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The year behind a name of a standard, "-2018", "M-1994", ":2011", within a few letters of it.
fn year(rest: &str) -> Option<String> {
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>();
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('m').unwrap_or(rest).trim_start();
    let rest = rest.strip_prefix(['-', ':', '(']).unwrap_or(rest).trim_start();
    Some(digits(rest)).filter(|y| y.len() == 4 && (y.starts_with("19") || y.starts_with("20")))
}

/// The standards for reading a drawing that are named in the words, each with its edition where that is told.
pub fn standards(all: &str) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = vec![];
    for (sign, name) in [("y14.5", "ASME Y14.5"), ("iso 8015", "ISO 8015"), ("iso 1101", "ISO 1101"), ("iso 5459", "ISO 5459"), ("iso 128", "ISO 128"), ("iso 2768", "ISO 2768")] {
        for (at, _) in all.match_indices(sign) {
            let rest = &all[at + sign.len()..];
            // "Y14.5.1" and "ISO 12800" are others. "ISO 2768-1" and "ISO 2768-mK" have a part or a class, and no year.
            if rest.starts_with(|c: char| c.is_ascii_digit()) || rest.starts_with(".") && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let y = year(rest).or_else(|| rest.strip_prefix("-1").and_then(year));
            if !out.iter().any(|o| o.0 == name && o.1 == y) {
                out.push((name.to_string(), y));
            }
        }
        // Once with its year and once without is one standard.
        if out.iter().any(|o| o.0 == name && o.1.is_some()) {
            out.retain(|o| o.0 != name || o.1.is_some());
        }
    }
    out
}

fn read(path: &str) -> Result<Vec<Page>, String> {
    quarter_report::read_file(path, crate::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|b| pdf::read(&b)).map_err(|e| format!("{path}: {e}"))
}

fn check(a: &Args) -> Result<Job, String> {
    let pages = read(&a.file)?;
    let mut j = Job::new(format!("Drawing {}", crate::more_a::file_name(&a.file)));
    let mut all = String::new();
    for (n, p) in pages.iter().enumerate() {
        for c in &p.cells {
            j.lines.push(format!("[page {}, {:.2} {:.2}] {}", n + 1, c.x / p.size.0.max(1.), 1. - c.y / p.size.1.max(1.), c.text));
            all += &plain(&c.text);
            all.push('\n');
        }
    }
    let mut holes = vec![];
    for (n, p) in pages.iter().enumerate() {
        if p.cells.is_empty() {
            holes.push(format!("page {} has no text that can be read: a scan, or words drawn as lines", n + 1));
        } else {
            if p.unread > 0 {
                holes.push(format!("page {}: {} pieces of text are not read: letters that the file does not tell, stamps, typed boxes or fields", n + 1, p.unread));
            }
            if p.pictures > 0 {
                holes.push(format!("page {}: {} pictures, whose words are not read", n + 1, p.pictures));
            }
        }
    }
    let whole = holes.is_empty();
    j.checks.push(if whole { pass("the words of the drawing were read", format!("{} pieces of text on {} pages", pages.iter().map(|p| p.cells.len()).sum::<usize>(), pages.len())) } else { Check::not_checked("the words of the drawing were read", holes.join("; ")) });
    // A word that is not found is missing only when all of the drawing was read.
    let absent = |name: String, why: String| if whole { fail(name, why) } else { Check::not_checked(name, format!("{why} Not all of the drawing was read.")) };
    // Words over a line break count: a note goes on in the next line.
    let run = all.replace('\n', " ");
    let has = |w: &str| all.contains(w) || run.contains(w);

    let found = standards(&run);
    let told = |s: &(String, Option<String>)| format!("{}{}", s.0, s.1.as_ref().map_or(String::new(), |y| format!("-{y}")));
    let name = "standard and its edition";
    let rules: Vec<&(String, Option<String>)> = found.iter().filter(|s| s.0 == "ASME Y14.5" || ["ISO 8015", "ISO 1101", "ISO 5459"].contains(&s.0.as_str())).collect();
    let asme: Vec<&&(String, Option<String>)> = rules.iter().filter(|s| s.0 == "ASME Y14.5").collect();
    let twice: Vec<String> = rules.iter().filter(|s| rules.iter().any(|o| o.0 == s.0 && o.1 != s.1)).map(|s| told(s)).collect();
    j.checks.push(if !twice.is_empty() {
        fail(name, format!("two editions are named: {}", twice.join(" and ")))
    } else if !asme.is_empty() && asme.len() < rules.len() {
        fail(name, format!("ASME and ISO rules are both named, and they read a size in other ways: {}", rules.iter().map(|s| told(s)).collect::<Vec<_>>().join(", ")))
    } else if rules.is_empty() {
        Check::not_checked(name, "the words name no standard for dimensions and tolerances (ASME Y14.5, ISO 8015, ISO 1101, ISO 5459), so nobody can say which rules hold.")
    } else if let Some(s) = rules.iter().find(|s| s.1.is_none()) {
        Check::not_checked(name, format!("{} is named without its year. The editions differ, so ask which one holds.", s.0))
    } else {
        pass(name, rules.iter().map(|s| told(s)).collect::<Vec<_>>().join(", "))
    });
    let any = |list: &[&str]| list.iter().any(|w| has(w));
    let (third, first) = (any(&["third angle", "3rd angle", "third-angle"]), any(&["first angle", "1st angle", "first-angle"]));
    let name = "angle of projection";
    j.checks.push(match (third, first) {
        (true, true) => fail(name, "both the first and the third angle are named"),
        (true, false) => pass(name, "third angle"),
        (false, true) => pass(name, "first angle"),
        _ => Check::not_checked(name, "it is not written. Look for the sign of the cone: a sign is not read here."),
    });
    let (mm, inch) = (any(&["millimeter", "millimetre", "in mm", "units: mm", "unit: mm"]), any(&["inches", "in inch", "units: in"]));
    let name = "unit of the sizes";
    j.checks.push(match (mm, inch) {
        (true, true) => Check::not_checked(name, "both mm and inch are named: see which holds where."),
        (true, false) => pass(name, "mm"),
        (false, true) => pass(name, "inch"),
        _ => Check::not_checked(name, "it is not written."),
    });
    for w in a.get("--must").map(|m| m.split(" + ").map(plain).filter(|w| !w.is_empty()).collect::<Vec<_>>()).unwrap_or_default() {
        let name = format!("it says \"{w}\"");
        j.checks.push(if has(&w) { pass(name, "found") } else { absent(name, "it is not in the words that were read.".into()) });
    }
    for w in a.get("--expect").map(|m| m.split(" + ").map(plain).filter(|w| !w.is_empty()).collect::<Vec<_>>()).unwrap_or_default() {
        let name = format!("it follows {w}");
        j.checks.push(if w == "third angle" || w == "first angle" {
            match (third, first) {
                (false, false) => Check::not_checked(name, "the angle of projection is not written."),
                (t, f) if t != f && t == (w == "third angle") => pass(name, "as written"),
                _ => fail(name, "the drawing says another one."),
            }
        } else {
            let want = standards(&w);
            let [want] = &want[..] else { return Err(format!("--expect \"{w}\" is not known: first angle, third angle, ASME Y14.5, ISO 8015, ISO 1101, ISO 5459, ISO 128 or ISO 2768, with a year.")) };
            let same: Vec<&(String, Option<String>)> = found.iter().filter(|s| s.0 == want.0).collect();
            if same.is_empty() {
                absent(name, "it is not named.".into())
            } else if want.1.is_none() || same.iter().all(|s| s.1 == want.1) {
                pass(name, same.iter().map(|s| told(s)).collect::<Vec<_>>().join(", "))
            } else if same.iter().any(|s| s.1.is_none()) {
                Check::not_checked(name, "it is named without its year.")
            } else {
                fail(name, format!("the drawing says {}", same.iter().map(|s| told(s)).collect::<Vec<_>>().join(", ")))
            }
        });
    }
    let marks = Marks::open(Path::new(&a.file)).map_err(|e| e.to_string())?;
    let mut open = 0;
    for m in &marks.marks {
        let state = m.done.as_ref().map_or("open".to_string(), |d| format!("done by {} on {}", d.by, d.date));
        open += m.done.is_none() as usize;
        let place = m.shape.places().iter().map(|p| format!("{} {}", p[0], p[1])).collect::<Vec<_>>().join(" ");
        j.lines.push(format!("[mark {}, page {}, {place}] {}: {} ({state}){}", m.id, m.page, m.by, m.text, if marks.standing(m) == Standing::Same { "" } else { ", put on another version of the drawing" }));
    }
    if !marks.marks.is_empty() || !marks.damaged.is_empty() {
        let name = "every mark is done";
        j.checks.push(if open > 0 { fail(name, format!("{open} of {} are open", marks.marks.len())) } else if marks.warnings().is_empty() { pass(name, format!("{} marks", marks.marks.len())) } else { Check::not_checked(name, marks.warnings().join(" ")) });
    }
    j.notes.push("Words are found, not understood: that a note is right for the part is for a person to judge. Words that a CAD program drew as lines cannot be told from the drawing, so a word that is missing here may still stand on it.".into());
    Ok(j)
}

fn mark(a: &Args) -> Result<Job, String> {
    let by = a.get("--by").map(str::trim).filter(|b| !b.is_empty()).ok_or_else(|| format!("--by NAME says who.\n{USAGE}"))?;
    let mut marks = Marks::open(Path::new(&a.file)).map_err(|e| e.to_string())?;
    let mut j = Job::new(format!("Marks on {}", crate::more_a::file_name(&a.file)));
    let now = quarter_markup::now();
    if let Some(id) = a.get("--done") {
        marks.done(id, by, &now).map_err(|e| e.to_string())?;
        j.lines.push(format!("mark {id} is done"));
    } else if let Some(text) = a.get("--mark") {
        let pages = read(&a.file)?.len();
        let page = a.number("--page")?.filter(|p| p.fract() == 0. && *p >= 1. && *p <= pages as f64).ok_or_else(|| format!("--page is from 1 to {pages}."))?;
        let place = a.get("--box").ok_or_else(|| format!("--box is needed.\n{USAGE}"))?;
        let v = place.split_whitespace().map(|n| crate::verdict::plain_number("--box", n)).collect::<Result<Vec<f64>, String>>()?;
        let [x, y, u, w] = v[..] else { return Err("--box is four numbers from 0 to 1: the upper left corner and the lower right one.".into()) };
        let id = marks.add(page as u32, Shape::Cloud { from: [x, y], to: [u, w] }, text, by, &now).map_err(|e| e.to_string())?;
        j.lines.push(format!("mark {id} is on page {page}"));
    }
    marks.save().map_err(|e| e.to_string())?;
    j.checks.push(pass("the marks are saved", marks.file().to_string_lossy()));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--must", "--expect", "--mark", "--page", "--box", "--done", "--by"])?;
        let (writes, reads) = (a.get("--mark").is_some() as u8 + a.get("--done").is_some() as u8, a.get("--must").is_some() || a.get("--expect").is_some());
        if writes > 1 || writes == 1 && reads || writes == 0 && a.get("--by").is_some() {
            return Err(USAGE.into());
        }
        Ok(if writes == 1 { mark(&a)? } else { check(&a)? }.out(a.json))
    };
    done().unwrap_or_else(bad)
}
