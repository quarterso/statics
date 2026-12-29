//! Rows 234 and 235: `statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER`. All paragraph numbers, names and dates are made up.
//! By hand (the days again with python3's date arithmetic):
//!   P-1 issued 2026-01-15, analysis allowed, report dated 2026-03-01 in the folder: closed, 45 days after the issue date.
//!   P-2 similarity to "bracket A of the older kit", report 2026-02-01: closed, 17 days.
//!   P-3 test only is allowed and the matrix says analysis: FAIL. P-4 inspection, report 2026-01-20 against issue 2026-02-01: 12 days older, margin -12.
//!   P-5 report rep-missing.txt is not in the folder: FAIL. P-6 is not in the matrix: FAIL (no means, no report).
//!   P-9 is in the matrix and not in the requirements table: Not checked.

mod common;
use common::{check, js, st, TempDir};

const REQ: &str = "paragraph,issue,allowed means\nP-1,2026-01-15,analysis|test\nP-2,2026-01-15,similarity|analysis\nP-3,2026-02-01,test\nP-4,2026-02-01,inspection\nP-5,2026-02-01,analysis\nP-6,2026-02-01,analysis|test\nend of the requirements\n";
const MAT: &str = "paragraph,means,report,report date,status,earlier item\nP-1,analysis,rep-001.txt,2026-03-01,closed,\nP-2,similarity,rep-002.txt,2026-02-01,closed,bracket A of the older kit\nP-3,analysis,rep-003.txt,2026-03-01,closed,\nP-4,inspection,rep-004.txt,2026-01-20,closed,\nP-5,analysis,rep-missing.txt,2026-03-01,closed,\nP-9,test,rep-001.txt,2026-03-01,closed,\nend of the matrix\n";

fn setup(t: &TempDir, req: &str, mat: &str) -> Vec<String> {
    let reports = t.0.join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    for n in ["rep-001.txt", "rep-002.txt", "rep-003.txt", "rep-004.txt"] {
        std::fs::write(reports.join(n), "a made-up report\n").unwrap();
    }
    std::fs::write(reports.join("rep-empty.txt"), "").unwrap();
    let (m, r) = (t.write("m.csv", mat), t.write("r.csv", req));
    vec!["comply".into(), m.to_str().unwrap().into(), "--requirements".into(), r.to_str().unwrap().into(), "--reports".into(), reports.to_str().unwrap().into()]
}

fn go(t: &TempDir, req: &str, mat: &str) -> (i32, serde_json::Value) {
    let a = setup(t, req, mat);
    js(t, &a.iter().map(String::as_str).collect::<Vec<_>>())
}

static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn one(req_row: &str, mat_row: &str) -> (i32, serde_json::Value) {
    let t = TempDir::new(&format!("cm-one-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    go(&t, &format!("paragraph,issue,allowed means\n{req_row}\nend of the requirements\n"), &format!("paragraph,means,report,report date,status,earlier item\n{mat_row}\nend of the matrix\n"))
}

#[test]
fn each_paragraph_is_closed_or_fails_with_its_reason_by_hand() {
    let t = TempDir::new("cm-hand");
    let (code, j) = go(&t, REQ, MAT);
    assert_eq!(code, 3, "{j}");
    let p1 = check(&j, "paragraph P-1");
    assert_eq!(p1["result"], "PASS");
    assert_eq!(p1["margin"].as_f64().unwrap(), 45.);
    assert_eq!(p1["margin_unit"], "days");
    assert_eq!(check(&j, "paragraph P-2")["margin"].as_f64().unwrap(), 17.);
    assert!(check(&j, "paragraph P-2")["detail"].as_str().unwrap().contains("similar to bracket A of the older kit"));
    let p3 = check(&j, "paragraph P-3");
    assert_eq!(p3["result"], "FAIL");
    assert!(p3["detail"].as_str().unwrap().contains("the means analysis is not allowed for this paragraph (allowed: test)"), "{p3}");
    let p4 = check(&j, "paragraph P-4");
    assert_eq!(p4["result"], "FAIL");
    assert_eq!(p4["margin"].as_f64().unwrap(), -12.);
    assert!(p4["detail"].as_str().unwrap().contains("12 days before the issue date 2026-02-01"), "{p4}");
    assert!(check(&j, "paragraph P-5")["detail"].as_str().unwrap().contains("rep-missing.txt is not in the folder"));
    assert_eq!(check(&j, "paragraph P-6")["result"], "FAIL");
    assert!(check(&j, "paragraph P-6")["detail"].as_str().unwrap().contains("not in the matrix"));
    assert_eq!(check(&j, "paragraph P-9 (not in the requirements table)")["result"], "Not checked");
    assert_eq!(j["closed"], 2);
}

#[test]
fn the_result_is_pass_only_when_every_paragraph_is_closed() {
    let t = TempDir::new("cm-pass");
    let req = "paragraph,issue,allowed means\nP-1,2026-01-15,analysis|test\nP-2,2026-01-15,similarity|analysis\nend of the requirements\n";
    let mat = "paragraph,means,report,report date,status,earlier item\nP-1,analysis,rep-001.txt,2026-03-01,closed,\nP-1,test,rep-002.txt,2026-03-02,CLOSED,\nP-2,similarity,rep-002.txt,2026-02-01,closed,bracket A\nend of the matrix\n";
    let a = setup(&t, req, mat);
    let (code, out, _) = st(&t, &a.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Result: pass, every paragraph is closed") && out.contains("Nothing of a regulation is read here"), "{out}");
    // One open row, in the same paragraph, spoils it.
    let mat = mat.replace("2026-03-02,CLOSED", "2026-03-02,open");
    let (code, j) = go(&t, req, &mat);
    assert_eq!(code, 3, "{j}");
    assert!(check(&j, "paragraph P-1")["detail"].as_str().unwrap().contains("the status is open, not closed"));
}

#[test]
fn a_report_dated_on_the_issue_date_passes_and_a_day_before_fails() {
    let (code, j) = one("P-1,2026-01-15,analysis", "P-1,analysis,rep-001.txt,2026-01-15,closed,");
    assert_eq!(code, 0, "{j}");
    assert_eq!(check(&j, "paragraph P-1")["margin"].as_f64().unwrap(), 0.);
    let (code, j) = one("P-1,2026-01-15,analysis", "P-1,analysis,rep-001.txt,2026-01-14,closed,");
    assert_eq!(code, 3, "{j}");
    assert_eq!(check(&j, "paragraph P-1")["margin"].as_f64().unwrap(), -1.);
    // Over a change of year and in a leap year: 2027-03-01 is 365 days after 2026-03-01, and 2028-03-01 is 366 after 2027-03-01.
    let (_, j) = one("P-1,2026-03-01,analysis", "P-1,analysis,rep-001.txt,2027-03-01,closed,");
    assert_eq!(check(&j, "paragraph P-1")["margin"].as_f64().unwrap(), 365.);
    let (_, j) = one("P-1,2027-03-01,analysis", "P-1,analysis,rep-001.txt,2028-03-01,closed,");
    assert_eq!(check(&j, "paragraph P-1")["margin"].as_f64().unwrap(), 366.);
}

#[test]
fn a_missing_means_a_missing_report_an_empty_report_and_a_similarity_with_no_earlier_item_fail() {
    for (what, row, needle) in [
        ("no means", "P-1,,rep-001.txt,2026-03-01,closed,", "no means"),
        ("no report", "P-1,analysis,,2026-03-01,closed,", "no report"),
        ("an empty report", "P-1,analysis,rep-empty.txt,2026-03-01,closed,", "is empty"),
        ("similarity without an earlier item", "P-1,similarity,rep-001.txt,2026-03-01,closed,", "similarity needs a named earlier item"),
        ("similarity to nothing", "P-1,similarity,rep-001.txt,2026-03-01,closed,TBD", "similarity needs a named earlier item"),
        ("status in work", "P-1,analysis,rep-001.txt,2026-03-01,in-work,", "the status is in-work"),
        ("a blank status", "P-1,analysis,rep-001.txt,2026-03-01,,", "the status is blank"),
    ] {
        let (code, j) = one("P-1,2026-01-15,analysis|similarity", row);
        assert_eq!(code, 3, "{what}: {j}");
        assert!(check(&j, "paragraph P-1")["detail"].as_str().unwrap().contains(needle), "{what}: {j}");
    }
}

#[test]
fn a_report_with_no_date_is_not_checked_and_a_failure_still_wins_over_it() {
    let (code, j) = one("P-1,2026-01-15,analysis", "P-1,analysis,rep-001.txt,,closed,");
    assert_eq!(code, 5, "{j}");
    assert!(check(&j, "paragraph P-1")["detail"].as_str().unwrap().contains("its age against the issue date 2026-01-15 is not known"));
    let (code, _) = one("P-1,2026-01-15,test", "P-1,analysis,rep-001.txt,,closed,");
    assert_eq!(code, 3);
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("cm-bad");
    let req = "paragraph,issue,allowed means\nP-1,2026-01-15,analysis\nend of the requirements\n";
    let mat = "paragraph,means,report,report date,status,earlier item\nP-1,analysis,rep-001.txt,2026-03-01,closed,\nend of the matrix\n";
    for (what, r, m, needle) in [
        ("a means that is not one of the four", req.to_string(), mat.replace("analysis,rep", "guess,rep"), "guess"),
        ("an allowed means that is not known", req.replace("analysis", "magic"), mat.to_string(), "magic"),
        ("no allowed means", req.replace("analysis\n", "\n"), mat.to_string(), "no allowed means"),
        ("a report with a path", req.to_string(), mat.replace("rep-001.txt", "../rep-001.txt"), "no path"),
        ("a report date that is no date", req.to_string(), mat.replace("2026-03-01", "March"), "not a date"),
        ("an issue date of a day that is not there", req.replace("2026-01-15", "2026-02-29"), mat.to_string(), "calendar"),
        ("a status that is not known", req.to_string(), mat.replace("closed", "done"), "done"),
        ("the same paragraph twice in the requirements", req.replace("end of", "P-1,2026-01-15,test\nend of"), mat.to_string(), "is in line"),
        ("the same means twice in a paragraph", req.to_string(), mat.replace("end of", "P-1,analysis,rep-002.txt,2026-03-01,closed,\nend of"), "already"),
        ("a cut matrix", req.to_string(), mat.replace("end of the matrix\n", ""), "may be cut"),
        ("a cut requirements table", req.replace("end of the requirements\n", ""), mat.to_string(), "may be cut"),
        ("a matrix without the status column", req.to_string(), "paragraph,means,report,report date\nP-1,analysis,rep-001.txt,2026-03-01\nend of the matrix\n".to_string(), "needs the columns"),
        ("an empty matrix", req.to_string(), String::new(), "empty"),
        ("a blank paragraph", req.to_string(), mat.replace("P-1,analysis", ",analysis"), "blank"),
        ("a column that is not known", req.to_string(), mat.replace("earlier item", "regulation text"), "regulation text"),
    ] {
        let a = setup(&t, &r, &m);
        let (code, out, err) = st(&t, &a.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    let a = setup(&t, req, mat);
    let m = a[1].clone();
    let (c, _, e) = st(&t, &["comply", m.as_str(), "--reports", a[5].as_str()]);
    assert!(c == 2 && e.contains("--requirements"), "{e}");
    let (c, _, e) = st(&t, &["comply", m.as_str(), "--requirements", a[3].as_str()]);
    assert!(c == 2 && e.contains("--reports"), "{e}");
    let (c, _, e) = st(&t, &["comply", m.as_str(), "--requirements", a[3].as_str(), "--reports", a[1].as_str()]);
    assert!(c == 2 && e.contains("is not a folder"), "{e}");
}
