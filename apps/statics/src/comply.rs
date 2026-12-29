//! Rows 234 and 235: a compliance matrix with a means of compliance for each paragraph:
//! `statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER [--json]`.
//! Nothing of a regulation is read or kept here: a paragraph is a number or a name that a person typed, with dates that a person typed.
//!
//! ```text
//! paragraph,issue,allowed means          the requirements table (the person's own): the date this paragraph was issued or last changed,
//! P-1,2026-01-15,analysis|test           and the means that the person allows for it (analysis, test, inspection, similarity)
//! end of the requirements
//!
//! paragraph,means,report,report date,status,earlier item      the matrix: one row for each means used for a paragraph
//! P-1,analysis,rep-001.txt,2026-03-01,closed,
//! P-2,similarity,rep-002.txt,2026-02-01,closed,bracket A of the older kit
//! end of the matrix
//! ```
//! A paragraph is closed (PASS) when it has a row, and every row of it has a means that the requirements table allows for it, a report that is a file
//! in the folder and is not empty, a report date that is not before the issue date of the paragraph (the margin is the days between them), status
//! `closed` (the others are `open` and `in-work`), and, for similarity, a named earlier item (the claim is the person's: nothing here compares the
//! two items). It is FAIL with the reasons when a paragraph is not in the matrix, has no means or no report, the report is not in the folder, is empty
//! or is older than the issue date, the means is not allowed for it, the similarity names no earlier item, or the status is not closed.
//! A paragraph whose report date is blank is Not checked (the age is not known). A paragraph of the matrix that is not in the requirements table is Not
//! checked (its issue date and allowed means are not known). The result is PASS only when every paragraph is closed. Two rows for one paragraph and
//! means, a means that is not one of the four, a report name with a folder in it and a date that is not a date are refused with the line.

use std::path::Path;

use serde_json::json;

use crate::margins::Say;
use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const END_REQ: &str = "end of the requirements";
pub const END_MATRIX: &str = "end of the matrix";
const USAGE: &str = "usage: statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER [--json]\n";
const MEANS: [&str; 4] = ["analysis", "test", "inspection", "similarity"];
const REQ_COLS: [(&str, &[&str]); 3] = [("paragraph", &["paragraph", "requirement", "para", "id"]), ("issue", &["issue", "issued", "issuedate"]), ("allowed", &["allowedmeans", "allowed", "meansallowed"])];
const MAT_COLS: [(&str, &[&str]); 6] = [("paragraph", &["paragraph", "requirement", "para", "id"]), ("means", &["means", "meansofcompliance"]), ("report", &["report", "reportfile"]), ("date", &["reportdate", "date"]), ("status", &["status"]), ("earlier", &["earlieritem", "earlier", "similarto"])];

struct Req {
    line: usize,
    para: String,
    issue: i64,
    issue_text: String,
    allowed: Vec<String>,
}

struct Row {
    line: usize,
    para: String,
    means: String,
    report: String,
    date: String,
    status: String,
    earlier: String,
}

fn means_word(s: &str) -> Option<&'static str> {
    MEANS.iter().copied().find(|m| m.eq_ignore_ascii_case(s.trim()))
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--requirements", "--reports"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let Some(rf) = a.get("--requirements") else { return Err(format!("--requirements REQUIREMENTS.csv is needed: the issue date and the allowed means of each paragraph are typed.\n{USAGE}")) };
        let Some(folder) = a.get("--reports") else { return Err(format!("--reports FOLDER is needed: the folder where the reports are.\n{USAGE}")) };
        if !Path::new(folder).is_dir() { return Err(format!("--reports \"{folder}\" is not a folder.")) }
        let rt = tab::read_with(&read_file(rf)?, END_REQ, "requirements table", &REQ_COLS, |_| &[]).map_err(|e| format!("{rf}: {e}"))?;
        if rt.at.iter().any(|x| x.is_none()) { return Err(format!("{rf}: the requirements table needs the columns paragraph, issue and allowed means.")) }
        let mut reqs: Vec<Req> = vec![];
        for r in &rt.rows {
            let at = |m: String| format!("{rf}: line {}: {m}", r.line);
            let para = rt.cell(r, 0);
            if para.is_empty() { return Err(at("the paragraph is blank.".into())) }
            if let Some(p) = reqs.iter().find(|p| p.para.eq_ignore_ascii_case(para)) { return Err(at(format!("the paragraph \"{para}\" is in line {} too.", p.line))) }
            let issue = shared::date("issue date", rt.cell(r, 1)).map_err(&at)?;
            let mut allowed = vec![];
            for w in shared::words(rt.cell(r, 2)) {
                let Some(m) = means_word(&w) else { return Err(at(format!("the means \"{w}\" is not analysis, test, inspection or similarity."))) };
                allowed.push(m.to_string());
            }
            if allowed.is_empty() { return Err(at("no allowed means. A blank is not every means.".into())) }
            reqs.push(Req { line: r.line, para: para.to_string(), issue, issue_text: rt.cell(r, 1).to_string(), allowed });
        }
        if reqs.is_empty() { return Err(format!("{rf}: the requirements table has a heading and no paragraph.")) }
        let mt = tab::read_with(&read_file(&a.file)?, END_MATRIX, "matrix", &MAT_COLS, |_| &[]).map_err(|e| format!("{}: {e}", a.file))?;
        if mt.at[0].is_none() || mt.at[1].is_none() || mt.at[2].is_none() || mt.at[3].is_none() || mt.at[4].is_none() { return Err(format!("{}: the matrix needs the columns paragraph, means, report, report date and status.", a.file)) }
        let mut rows: Vec<Row> = vec![];
        for r in &mt.rows {
            let at = |m: String| format!("{}: line {}: {m}", a.file, r.line);
            let para = mt.cell(r, 0);
            if para.is_empty() { return Err(at("the paragraph is blank.".into())) }
            let ms = mt.cell(r, 1);
            let means = if ms.is_empty() { String::new() } else { means_word(ms).ok_or_else(|| at(format!("the means \"{ms}\" is not analysis, test, inspection or similarity.")))?.to_string() };
            let report = mt.cell(r, 2);
            if report.contains(['/', '\\']) || report == ".." || report == "." { return Err(at(format!("the report \"{report}\" has to be a file name in the folder, with no path in it."))) }
            let date = mt.cell(r, 3);
            if !date.is_empty() { shared::date("report date", date).map_err(&at)?; }
            let status = mt.cell(r, 4).to_lowercase();
            if !status.is_empty() && !["open", "in-work", "closed"].contains(&status.as_str()) { return Err(at(format!("the status \"{status}\" is not open, in-work or closed."))) }
            if let Some(p) = rows.iter().find(|p| p.para.eq_ignore_ascii_case(para) && p.means == means && !means.is_empty()) { return Err(at(format!("the paragraph \"{para}\" has the means {means} in line {} already.", p.line))) }
            rows.push(Row { line: r.line, para: para.to_string(), means, report: report.to_string(), date: date.to_string(), status, earlier: mt.cell(r, 5).to_string() });
        }
        let mut checks: Vec<Check> = vec![];
        for q in &reqs {
            let mine: Vec<&Row> = rows.iter().filter(|r| r.para.eq_ignore_ascii_case(&q.para)).collect();
            let name = format!("paragraph {}", q.para);
            if mine.is_empty() {
                checks.push(Check { name, say: Say::Fail, margin: None, unit: String::new(), detail: "not in the matrix: no means and no report".into() });
                continue;
            }
            let (mut bad_, mut unknown, mut done, mut days) = (vec![], vec![], vec![], None::<i64>);
            for r in mine {
                let mut p: Vec<String> = vec![];
                if r.means.is_empty() { p.push(format!("line {}: no means", r.line)) } else if !q.allowed.contains(&r.means) { p.push(format!("line {}: the means {} is not allowed for this paragraph (allowed: {})", r.line, r.means, q.allowed.join(", "))) }
                if r.report.is_empty() {
                    p.push(format!("line {}: no report", r.line));
                } else {
                    match std::fs::metadata(quarter_engine::reach::beside(Path::new(folder), &r.report)) {
                        Ok(m) if m.is_file() && m.len() == 0 => p.push(format!("line {}: the report {} is empty", r.line, r.report)),
                        Ok(m) if m.is_file() => {}
                        _ => p.push(format!("line {}: the report {} is not in the folder", r.line, r.report)),
                    }
                    if r.date.is_empty() {
                        unknown.push(format!("line {}: the date of the report {} is blank, so its age against the issue date {} is not known", r.line, r.report, q.issue_text));
                    } else if let Ok(d) = shared::date("report date", &r.date) {
                        let gap = d - q.issue;
                        days = Some(days.map_or(gap, |x: i64| x.min(gap)));
                        if gap < 0 { p.push(format!("line {}: the report {} is dated {}, {} day{} before the issue date {}", r.line, r.report, r.date, -gap, if gap == -1 { "" } else { "s" }, q.issue_text)) }
                    }
                }
                if r.means == "similarity" && crate::shop::says_nothing(&r.earlier) { p.push(format!("line {}: similarity needs a named earlier item", r.line)) }
                if r.status != "closed" { p.push(format!("line {}: the status is {}, not closed", r.line, if r.status.is_empty() { "blank".to_string() } else { r.status.clone() })) }
                if p.is_empty() { done.push(format!("{} by {} ({})", if r.means.is_empty() { "?" } else { r.means.as_str() }, r.report, if r.means == "similarity" { format!("similar to {}", r.earlier) } else { "closed".to_string() })) }
                bad_.extend(p);
            }
            if !bad_.is_empty() {
                let margin = days.filter(|d| *d < 0).map(|d| d as f64);
                checks.push(Check { name, say: Say::Fail, margin, unit: "days".into(), detail: bad_.join("; ") });
            } else if !unknown.is_empty() {
                checks.push(Check::not_checked(name, unknown.join("; ")));
            } else {
                checks.push(Check::with_margin(name, days.unwrap_or(0) as f64, 1., "days", format!("closed: {}; issued {}", done.join(", "), q.issue_text)));
            }
        }
        for r in &rows {
            if !reqs.iter().any(|q| q.para.eq_ignore_ascii_case(&r.para)) && !checks.iter().any(|c| c.name == format!("paragraph {} (not in the requirements table)", r.para)) {
                checks.push(Check::not_checked(format!("paragraph {} (not in the requirements table)", r.para), format!("line {}: its issue date and its allowed means are not typed, so it cannot be held against them", r.line)));
            }
        }
        let code = verdict::code(&checks);
        let closed = checks.iter().filter(|c| c.say == Say::Pass).count();
        let mut o = format!("Compliance matrix: {} paragraphs in the requirements table, {} rows in the matrix, {closed} closed\n", reqs.len(), rows.len());
        o += "Nothing of a regulation is read here: paragraphs and dates are what a person typed. Similarity is a claim of the person; nothing compares the two items.\n";
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", if code == 0 { "pass, every paragraph is closed" } else { verdict::result_word(code) });
        let j = json!({"result": verdict::result_word(code), "exit": code, "paragraphs": reqs.len(), "rows": rows.len(), "closed": closed, "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
