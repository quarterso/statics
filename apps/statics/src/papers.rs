//! Rows 153 and 233: two documents that are worked out anew from their calculations each time they are written.
//!
//! `statics thermal-statement FILE.statement [--to OUT.html] [--json]`: a thermal pass or fail statement with its cases, sources, roles and
//! dates, which says what it does not say. `statics stress-report FILE.report [--to OUT.html] [--json]`: method, loads, materials, margins and
//! references in one document.
//!
//! ```text
//! statics thermal statement 1                              statics stress report 1
//! product = pump controller                                title = bracket 4711
//! revision = C                                             revision = B
//! requirement = SPEC-12 rev 3, clause 4.2                  method = hand calculation by plate theory, elastic
//! conditions = 40 C ambient, 20 W, from TEST-7             load = LC1: pull up, 2.5 g, from LOADS-3 rev A
//! case = hot day: thermal | hot.thermal                    material = 7075-T6: Ftu 510 MPa, from table M-1
//! not covered = start-up, a blocked fan                    check = lug: loads LC1; material 7075-T6; reference 1; run lug | lug.lug
//! prepared = Ann Poe, thermal engineer, 2026-12-20         reference = 1: handbook, page 12
//! checked = Bo Lee, lead engineer, 2026-12-21              assumption = no temperature over 80 C
//! approved = Cy Dahl, head of design, 2026-12-22           prepared, checked, approved as beside
//! end of the statement                                     end of the report
//! ```
//! After `run` or the name of a case stands a command of Statics with its words, divided by |, as they would be typed.

use std::path::Path;

use quarter_units::number;
use serde_json::Value;

use crate::field::{self, Book, Got};
use crate::job::{read_text, segs, Job};
use crate::margins::Say;
use crate::rerun::Run;
use crate::shared::date;
use crate::shop::{fail, pass, write_new};
use crate::verdict::{bad, parse_args, word, Check};

pub const STATEMENT: &str = "statics thermal statement 1";
pub const STATEMENT_END: &str = "end of the statement";
pub const REPORT: &str = "statics stress report 1";
pub const REPORT_END: &str = "end of the report";
/// Commands whose answer is about heat.
const HEAT: [&str; 6] = ["temps", "thermal", "surface", "airflow", "insulation", "heat-solve"];
/// Words that promise more than a comparison with limits can.
const PROMISES: [&str; 8] = ["safe", "safely", "safety", "guaranteed", "guarantee", "certified", "failsafe", "harmless"];

struct Done {
    name: String,
    command: String,
    code: i32,
    checks: Vec<One>,
    values: Vec<(String, f64, String)>,
    notes: Vec<String>,
    /// File name and SHA-256.
    files: Vec<(String, String)>,
}

pub(crate) type One = (String, Say, Option<f64>, String, String);

/// The checks of an answer. The older commands list parts or nodes, or say one result for the whole.
pub(crate) fn taken(v: &Value, code: i32) -> Option<Vec<One>> {
    let say = |w: &Value| match w.as_str().map(str::to_lowercase).as_deref() { Some("pass") => Some(Say::Pass), Some("fail") => Some(Say::Fail), Some("not checked") => Some(Say::NotChecked), _ => None };
    let text = |x: &Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
    let list = ["checks", "parts", "nodes"].iter().find_map(|k| v[*k].as_array());
    let Some(list) = list else {
        // One result, that has to say the same as the exit code.
        let s = say(&v["result"])?;
        let fits = matches!((s, code), (Say::Pass, 0) | (Say::Fail, 3) | (Say::NotChecked, 5));
        let mut out = vec![("the whole".to_string(), s, v["margin"].as_f64(), "MS".to_string(), text(v, "critical_mode"))];
        // A lug tells the margins of its pin beside its own.
        for (key, name) in [("shear_margin", "pin in shear"), ("bending_margin", "pin in bending")] {
            if let Some(m) = v["pin"][key].as_f64() {
                out.push((name.into(), if m < 0. { Say::Fail } else { Say::Pass }, Some(m), "MS".into(), String::new()));
            }
        }
        return fits.then_some(out);
    };
    let mut out = vec![];
    for c in list {
        // A node without a limit has no result.
        if c["result"].is_null() {
            continue;
        }
        let name = ["check", "part", "node"].iter().map(|k| text(c, k)).find(|n| !n.is_empty())?;
        let name = if c["load_case"].is_string() { format!("{name}, {}", text(c, "load_case")) } else { name };
        let t = c["peak_c"].as_f64().or(c["temperature_c"].as_f64());
        let detail = if c["detail"].is_string() { text(c, "detail") } else if c["not_checked"].is_string() { text(c, "not_checked") } else {
            match (t, c["limit_c"].as_f64()) { (Some(t), Some(l)) => format!("{} C against {} C", number(t), number(l)), _ => String::new() }
        };
        let (margin, unit) = if c["margin_k"].is_number() { (c["margin_k"].as_f64(), "K".to_string()) } else { (c["margin"].as_f64(), text(c, "margin_unit")) };
        out.push((name, say(&c["result"])?, margin, unit, detail));
    }
    Some(out)
}

/// Runs "command | word | word" in the folder of the document.
fn work(name: &str, line: usize, text: &str, dir: &Path, run: Run) -> Result<Done, String> {
    let words: Vec<&str> = text.split('|').map(str::trim).collect();
    let [cmd, rest @ ..] = &words[..] else { return Err(format!("line {line}: a command is needed.")) };
    if cmd.is_empty() || rest.is_empty() || rest.iter().any(|w| w.is_empty()) {
        return Err(format!("line {line}: \"{text}\" is a command and its words, divided by |, as in lug | lug.lug."));
    }
    // `branch` makes and merges folders, `versions` puts files back, and `release` makes keys and signs a release with one.
    // Whoever sent the document must not do that by the hand of the one who opens it.
    if ["branch", "release", "versions"].contains(cmd) {
        return Err(format!("line {line}: {cmd} has no place here: a calculation in a document writes no file."));
    }
    let mut files = vec![];
    let mut args: Vec<String> = vec![];
    for w in rest {
        if ["--to", "--svg", "--dxf", "--outline", "--mark", "--done", "--json"].contains(w) {
            return Err(format!("line {line}: {w} has no place here: a calculation in a document writes no file."));
        }
        // A word that names a file beside the document is that file.
        let p = quarter_engine::reach::beside(dir, w);
        if !w.starts_with("--") && p.is_file() {
            let bytes = quarter_report::read_file(&p, crate::LARGEST_FILE).map_err(|e| format!("line {line}: {w}: {e}"))?;
            files.push((w.to_string(), quarter_report::sha256(&bytes)));
            args.push(p.to_string_lossy().into_owned());
        } else {
            args.push(w.to_string());
        }
    }
    if files.is_empty() {
        return Err(format!("line {line}: none of the words of \"{text}\" is a file beside this document."));
    }
    args.push("--json".into());
    let (out, err, code) = run(cmd, &args).ok_or_else(|| format!("line {line}: \"{cmd}\" is not a command that can be run in a document."))?;
    if ![0, 3, 5].contains(&code) {
        return Err(format!("line {line}: {name} was refused by {cmd}: {}", err.trim()));
    }
    let v: Value = serde_json::from_str(&out).map_err(|_| format!("line {line}: {cmd} gives no answer that can be written down."))?;
    let checks = taken(&v, code).ok_or_else(|| format!("line {line}: {cmd} gives no checks that can be written down."))?;
    let values = v["values"].as_array().map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_string(), x["value"].as_f64()?, x["unit"].as_str().unwrap_or_default().to_string()))).collect()).unwrap_or_default();
    let notes = v["notes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    Ok(Done { name: name.into(), command: words.join(" "), code, checks, values, notes, files })
}

struct Hand {
    role: &'static str,
    name: String,
    job: String,
    date: String,
}

/// The three who sign. A line may be missing: then the document is not finished.
fn hands(b: &mut Book, j: &mut Job) -> Result<Vec<Hand>, String> {
    let mut out: Vec<Hand> = vec![];
    let mut last: Option<(i64, &str)> = None;
    for role in ["prepared", "checked", "approved"] {
        let Some(g) = b.once(role)? else {
            j.checks.push(Check::not_checked(role, format!("nobody has {role} it yet: {role} = NAME, ROLE, 2026-12-22.")));
            continue;
        };
        let w: Vec<&str> = g.1.split(',').map(str::trim).collect();
        let [name, job, day] = w[..] else { return Err(format!("line {}: {role} = NAME, ROLE, 2026-12-22.", g.0)) };
        if name.is_empty() || job.is_empty() {
            return Err(format!("line {}: {role} needs a name and a role.", g.0));
        }
        let at = date(role, day).map_err(|e| format!("line {}: {e}", g.0))?;
        let same = out.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.role);
        let early = last.filter(|l| at < l.0).map(|l| l.1);
        j.checks.push(match (same, early) {
            (Some(r), _) => fail(role, format!("{name} has {r} it too: another person has to do this")),
            (_, Some(r)) => fail(role, format!("{day} is before it was {r}")),
            _ => pass(role, format!("{name}, {job}, {day}")),
        });
        last = Some((at, role));
        out.push(Hand { role, name: name.into(), job: job.into(), date: day.into() });
    }
    Ok(out)
}

/// The worst of the checks of a calculation, into the checks of the document.
fn carry(j: &mut Job, d: &Done) {
    let count = |s: Say| d.checks.iter().filter(|c| c.1 == s).count();
    let (bad, open) = (count(Say::Fail), count(Say::NotChecked));
    let names = |s: Say| d.checks.iter().filter(|c| c.1 == s).map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ");
    j.checks.push(if bad > 0 {
        fail(d.name.clone(), format!("over its limit: {}", names(Say::Fail)))
    } else if open > 0 {
        Check::not_checked(d.name.clone(), format!("open: {}", names(Say::NotChecked)))
    } else if d.checks.is_empty() || d.code != 0 {
        Check::not_checked(d.name.clone(), "the calculation holds nothing against a limit, or does not pass as a whole.")
    } else {
        pass(d.name.clone(), format!("{} checks inside their limits", d.checks.len()))
    });
}

pub(crate) fn clean(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub(crate) fn page(title: &str, body: &str) -> String {
    format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{0}</title><style>body{{font:14px/1.5 sans-serif;max-width:60em;margin:2em auto;padding:0 1em}}table{{border-collapse:collapse;width:100%;margin:1em 0}}td,th{{border:1px solid #bbb;padding:4px 8px;text-align:left;vertical-align:top}}.FAIL{{color:#a00;font-weight:bold}}.open{{color:#850}}</style></head><body>\n<h1>{0}</h1>\n{body}</body></html>\n", clean(title))
}

pub(crate) fn table(head: &[&str], rows: &[Vec<String>]) -> String {
    let mut t = format!("<table><tr>{}</tr>\n", head.iter().map(|h| format!("<th>{}</th>", clean(h))).collect::<String>());
    for r in rows {
        let class = if r.iter().any(|c| c == "FAIL") { " class=\"FAIL\"" } else if r.iter().any(|c| c == "Not checked") { " class=\"open\"" } else { "" };
        t += &format!("<tr{class}>{}</tr>\n", r.iter().map(|c| format!("<td>{}</td>", clean(c))).collect::<String>());
    }
    t + "</table>\n"
}

fn told(m: Option<f64>, unit: &str) -> String {
    m.map_or(String::new(), |m| format!("{} {unit}", number(m)).trim_end().to_string())
}

fn check_rows(d: &Done) -> Vec<Vec<String>> {
    d.checks.iter().map(|c| vec![c.0.clone(), word(c.1).to_string(), told(c.2, &c.3), c.4.clone()]).collect()
}

fn signs(h: &[Hand]) -> String {
    let rows: Vec<Vec<String>> = ["prepared", "checked", "approved"].iter().map(|r| {
        let x = h.iter().find(|h| h.role == *r);
        vec![r.to_string(), x.map_or(String::new(), |h| h.name.clone()), x.map_or(String::new(), |h| h.job.clone()), x.map_or(String::new(), |h| h.date.clone()), String::new()]
    }).collect();
    format!("<h2>Signatures</h2>\n{}<p>Names and dates are typed. They prove no identity: the hand that signs does.</p>\n", table(&["", "Name", "Role", "Date", "Signature"], &rows))
}

fn line(b: &mut Book, key: &str, hint: &str) -> Result<String, String> {
    let g = b.need(key, hint)?;
    if g.1.is_empty() { Err(format!("line {}: the {key} is blank.", g.0)) } else { Ok(g.1) }
}

/// Refuses a word that a comparison with limits does not carry.
fn promise(what: &str, g: &Got) -> Result<(), String> {
    let hit = g.1.to_lowercase().split(|c: char| !c.is_alphanumeric()).find(|w| PROMISES.contains(w)).map(String::from);
    hit.map_or(Ok(()), |w| Err(format!("line {}: the {what} says \"{w}\". A statement about temperatures against limits does not show that: say what was compared.", g.0)))
}

pub fn statement(text: &str, dir: &Path, run: Run) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, STATEMENT, STATEMENT_END, "thermal statement")?);
    // The words of the writer. A product may be called a safety valve.
    for i in b.items.iter().filter(|i| ["conditions", "not covered", "remark"].contains(&i.key.as_str())) {
        promise(&i.key, &(i.line, i.val.clone()))?;
    }
    let remarks: Vec<String> = b.many("remark").into_iter().map(|g| g.1).collect();
    let product = line(&mut b, "product", "What the statement is about.")?;
    let revision = line(&mut b, "revision", "The revision of the product that was worked.")?;
    let requirement = line(&mut b, "requirement", "Where the limits are from: document, revision and clause.")?;
    let conditions = line(&mut b, "conditions", "Ambient, power and how it is cooled, with their source.")?;
    let not: Vec<String> = b.many("not covered").into_iter().map(|g| g.1).filter(|s| !s.is_empty()).collect();
    let cases = b.many("case");
    let mut j = Job::new(format!("Thermal statement, {product} revision {revision}"));
    if cases.is_empty() {
        return Err("there is no case: case = hot day: thermal | hot.thermal.".into());
    }
    let mut done: Vec<Done> = vec![];
    for g in &cases {
        let (name, what) = g.1.split_once(':').ok_or_else(|| format!("line {}: a case is NAME: COMMAND | FILE.", g.0))?;
        let name = name.trim();
        if done.iter().any(|d| d.name == name) {
            return Err(format!("line {}: the case \"{name}\" is there twice.", g.0));
        }
        let d = work(name, g.0, what, dir, run)?;
        let cmd = what.split('|').next().unwrap_or("").trim();
        if !HEAT.contains(&cmd) {
            return Err(format!("line {}: {cmd} says nothing about temperatures. Known: {}.", g.0, HEAT.join(", ")));
        }
        carry(&mut j, &d);
        done.push(d);
    }
    let people = hands(&mut b, &mut j)?;
    b.finish("product, revision, requirement, conditions, case, not covered, remark, prepared, checked, approved")?;
    if not.is_empty() {
        j.checks.push(Check::not_checked("not covered", "name what was not looked at, or write not covered = nothing known."));
    }
    let code = j.code();
    let held = j.checks.iter().take(done.len());
    let verdict = if held.clone().any(|c| c.say == Say::Fail) { "FAIL: a temperature is over its limit in the cases below." } else if held.clone().any(|c| c.say == Say::NotChecked) { "NOT COMPLETE: not every temperature could be held against its limit." } else { "PASS: in the cases below every temperature that has a limit is inside it." };
    let says = "This statement compares calculated temperatures with the limits named above, in the cases named above. It does not say that the design is safe, that it meets any other requirement, or how it behaves in a case that is not listed.";
    j.lines.push(format!("Thermal result: {verdict}"));
    j.lines.push(format!("Requirement: {requirement}"));
    j.lines.push(format!("Conditions: {conditions}"));
    not.iter().for_each(|n| j.lines.push(format!("Not covered: {n}")));
    remarks.iter().for_each(|n| j.lines.push(format!("Remark: {n}")));
    done.iter().flat_map(|d| &d.files).for_each(|f| j.lines.push(format!("File: {} SHA-256 {}", f.0, f.1)));
    j.lines.push(says.into());
    let mut h = format!("<p><strong>{}</strong></p>\n", clean(verdict));
    if code != 0 && !verdict.starts_with("FAIL") {
        h += "<p>This document is not finished: see the open points at its end.</p>\n";
    }
    h += &table(&["", ""], &[vec!["Requirement".into(), requirement], vec!["Conditions".into(), conditions], vec!["Not covered".into(), not.join("; ")], vec!["Remarks".into(), remarks.join("; ")]]);
    for d in &done {
        h += &format!("<h2>Case: {}</h2>\n<p>Worked with: {}</p>\n{}", clean(&d.name), clean(&d.command), table(&["Check", "Result", "Margin", "Detail"], &check_rows(d)));
        for n in &d.notes {
            h += &format!("<p>{}</p>\n", clean(n));
        }
    }
    h += &format!("<h2>Files</h2>\n{}", table(&["File", "SHA-256"], &done.iter().flat_map(|d| &d.files).map(|f| vec![f.0.clone(), f.1.clone()]).collect::<Vec<_>>()));
    h += &format!("<h2>What this statement does not say</h2>\n<p>{says}</p>\n");
    h += &open_points(&j);
    h += &signs(&people);
    Ok((j, h))
}

fn open_points(j: &Job) -> String {
    let rows: Vec<Vec<String>> = j.checks.iter().filter(|c| c.say != Say::Pass).map(|c| vec![c.name.clone(), word(c.say).to_string(), c.detail.clone()]).collect();
    if rows.is_empty() { String::new() } else { format!("<h2>Open points</h2>\n{}", table(&["Point", "Result", "Why"], &rows)) }
}

/// "NAME: text" lines, each name once.
fn listed(b: &mut Book, key: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = vec![];
    for g in b.many(key) {
        let (name, rest) = g.1.split_once(':').ok_or_else(|| format!("line {}: {key} = NAME: text.", g.0))?;
        let (name, rest) = (name.trim().to_string(), rest.trim().to_string());
        if name.is_empty() || rest.is_empty() {
            return Err(format!("line {}: the {key} needs a name and a text.", g.0));
        }
        if out.iter().any(|o| o.0 == name) {
            return Err(format!("line {}: the {key} \"{name}\" is there twice.", g.0));
        }
        out.push((name, rest));
    }
    Ok(out)
}

pub fn report(text: &str, dir: &Path, run: Run) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, REPORT, REPORT_END, "stress report")?);
    let title = line(&mut b, "title", "What the report is about.")?;
    let revision = line(&mut b, "revision", "The revision of the drawing that was worked.")?;
    let texts = |b: &mut Book, k: &str| -> Vec<String> { b.many(k).into_iter().map(|g| g.1).filter(|s| !s.is_empty()).collect() };
    let (method, assumed) = (texts(&mut b, "method"), texts(&mut b, "assumption"));
    let (loads, mats, refs) = (listed(&mut b, "load")?, listed(&mut b, "material")?, listed(&mut b, "reference")?);
    let mut j = Job::new(format!("Stress report, {title} revision {revision}"));
    for (what, none) in [("method", method.is_empty()), ("assumption", assumed.is_empty()), ("load", loads.is_empty()), ("material", mats.is_empty()), ("reference", refs.is_empty())] {
        if none {
            j.checks.push(Check::not_checked(format!("{what} section"), format!("the report has no {what} line.")));
        }
    }
    // Loads and materials without a source cannot be followed.
    for (what, list) in [("load", &loads), ("material", &mats)] {
        for (n, t) in list {
            if !t.to_lowercase().split_whitespace().any(|w| w == "from") {
                j.checks.push(Check::not_checked(format!("{what} {n}, source"), "say where it is from: ..., from DOCUMENT."));
            }
        }
    }
    let lines = b.many("check");
    if lines.is_empty() {
        return Err("there is no check: check = lug: loads LC1; material 7075-T6; reference 1; run lug | lug.lug.".into());
    }
    let mut used: Vec<(&str, String)> = vec![];
    let mut done: Vec<(Done, Vec<String>)> = vec![];
    for g in &lines {
        let (name, rest) = g.1.split_once(':').ok_or_else(|| format!("line {}: a check is NAME: loads ...; material ...; reference ...; run COMMAND | FILE.", g.0))?;
        let name = name.trim();
        if done.iter().any(|d| d.0.name == name) {
            return Err(format!("line {}: the check \"{name}\" is there twice.", g.0));
        }
        let (mut what, mut basis) = (None, vec![]);
        let mut has = [false; 3];
        for s in segs(rest) {
            let (key, v) = s.split_once(' ').unwrap_or((s, ""));
            let (k, list, word) = match key {
                "run" => {
                    if what.replace(v).is_some() {
                        return Err(format!("line {}: run is there twice.", g.0));
                    }
                    continue;
                }
                "loads" | "load" => (0, &loads, "load"),
                "material" | "materials" => (1, &mats, "material"),
                "reference" | "references" => (2, &refs, "reference"),
                _ => return Err(format!("line {}: \"{s}\" begins with none of loads, material, reference, run.", g.0)),
            };
            for n in v.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                if !list.iter().any(|l| l.0 == n) {
                    return Err(format!("line {}: the {word} \"{n}\" is not listed in the report.", g.0));
                }
                has[k] = true;
                used.push((word, n.to_string()));
                basis.push(format!("{word} {n}"));
            }
        }
        for (k, w) in ["load", "material", "reference"].iter().enumerate() {
            if !has[k] {
                j.checks.push(Check::not_checked(format!("{name}, its {w}"), format!("the check names no {w}, so it cannot be followed.")));
            }
        }
        let d = work(name, g.0, what.ok_or_else(|| format!("line {}: run is missing.", g.0))?, dir, run)?;
        carry(&mut j, &d);
        done.push((d, basis));
    }
    for (word, list) in [("load", &loads), ("material", &mats)] {
        for (n, _) in list.iter().filter(|l| !used.iter().any(|u| u.0 == word && u.1 == l.0)) {
            j.checks.push(Check::not_checked(format!("{word} {n}, used"), format!("no check is worked for this {word}.")));
        }
    }
    let people = hands(&mut b, &mut j)?;
    b.finish("title, revision, method, assumption, load, material, reference, check, prepared, checked, approved")?;
    // Every margin of every check, the worst first: a fail, then what is open, then by its margin.
    let mut all: Vec<(&str, &One)> = done.iter().flat_map(|d| d.0.checks.iter().map(move |c| (d.0.name.as_str(), c))).collect();
    let rank = |s: Say| match s { Say::Fail => 0, Say::NotChecked => 1, Say::Pass => 2 };
    all.sort_by(|a, b| rank(a.1 .1).cmp(&rank(b.1 .1)).then(a.1 .2.unwrap_or(f64::MAX).total_cmp(&b.1 .2.unwrap_or(f64::MAX))));
    // Margins of safety alone are one kind of number and can be put in one order.
    if let Some((n, c)) = all.iter().filter(|x| x.1 .3 == "MS").min_by(|a, b| a.1 .2.unwrap_or(f64::MAX).total_cmp(&b.1 .2.unwrap_or(f64::MAX))) {
        j.value("lowest margin of safety", c.2.unwrap_or(f64::NAN), "MS");
        j.lines.push(format!("lowest margin of safety: {n}, {}", c.0));
    }
    for (n, c) in &all {
        j.lines.push(format!("{n}, {}: {} {}", c.0, word(c.1), told(c.2, &c.3)).trim_end().to_string());
    }
    done.iter().flat_map(|d| &d.0.files).for_each(|f| j.lines.push(format!("File: {} SHA-256 {}", f.0, f.1)));
    let mut h = format!("<p>Revision {}</p>\n<h2>1 Summary of margins</h2>\n", clean(&revision));
    h += &table(&["Where", "Check", "Result", "Margin"], &all.iter().map(|(n, c)| vec![n.to_string(), c.0.clone(), word(c.1).to_string(), told(c.2, &c.3)]).collect::<Vec<_>>());
    let list = |v: &[String]| if v.is_empty() { "<p class=\"open\">None is given.</p>\n".to_string() } else { format!("<ul>{}</ul>\n", v.iter().map(|s| format!("<li>{}</li>", clean(s))).collect::<String>()) };
    let pairs = |v: &[(String, String)]| v.iter().map(|p| vec![p.0.clone(), p.1.clone()]).collect::<Vec<_>>();
    h += &format!("<h2>2 Method and assumptions</h2>\n{}{}", list(&method), list(&assumed));
    h += &format!("<h2>3 Loads</h2>\n{}<h2>4 Materials</h2>\n{}<h2>5 Calculations</h2>\n", table(&["Case", "Load"], &pairs(&loads)), table(&["Material", "Properties"], &pairs(&mats)));
    for (n, (d, basis)) in done.iter().enumerate() {
        h += &format!("<h3>5.{} {}</h3>\n<p>Based on: {}. Worked with: {}</p>\n", n + 1, clean(&d.name), clean(&basis.join(", ")), clean(&d.command));
        for f in &d.files {
            // What went in, word for word, where it is text.
            if let Ok(t) = read_text(&dir.join(&f.0).to_string_lossy()) {
                if t.len() < 20_000 && !t.contains('\u{fffd}') {
                    h += &format!("<p>{}</p><pre>{}</pre>\n", clean(&f.0), clean(&t));
                }
            }
        }
        if !d.values.is_empty() {
            h += &table(&["Value", "", ""], &d.values.iter().map(|v| vec![v.0.clone(), number(v.1), v.2.clone()]).collect::<Vec<_>>());
        }
        h += &table(&["Check", "Result", "Margin", "Detail"], &check_rows(d));
        for n in &d.notes {
            h += &format!("<p>{}</p>\n", clean(n));
        }
    }
    h += &format!("<h2>6 References</h2>\n{}<h2>7 Files</h2>\n{}", table(&["", "Reference"], &pairs(&refs)), table(&["File", "SHA-256"], &done.iter().flat_map(|d| &d.0.files).map(|f| vec![f.0.clone(), f.1.clone()]).collect::<Vec<_>>()));
    h += &open_points(&j);
    h += &signs(&people);
    j.notes.push("The calculations were run now, with the files as they are. Texts, loads and properties are as typed: they are not compared with the documents that they name.".into());
    Ok((j, h))
}

/// `statics thermal-statement` or `statics stress-report`.
pub fn cli(name: &str, args: &[String], run: Run) -> (String, String, i32) {
    let usage = format!("usage: statics {name} FILE [--to OUT.html] [--json]");
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(args, &usage, &["--to"])?;
        let text = read_text(&a.file)?;
        let dir = Path::new(&a.file).parent().unwrap_or(Path::new(""));
        let (mut j, body) = if name == "stress-report" { report(&text, dir, run) } else { statement(&text, dir, run) }.map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--to") {
            write_new(Path::new(to), page(&j.title, &body).as_bytes())?;
            j.lines.push(format!("written: {to}"));
        }
        Ok(j.out(a.json))
    };
    go().unwrap_or_else(bad)
}
