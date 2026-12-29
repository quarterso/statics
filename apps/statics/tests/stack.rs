//! The tolerance stack in the calculation sheet: the sample, the sheet file, the report, the workbook, the command line.
mod common;

use common::TempDir;
use quarter_report::Answer;
use statics::sheet::{Check, Sheet, STACK};
use statics::stack::Row;

fn row(name: &str, nominal: &str, plus: &str, minus: &str, dir: &str) -> Row {
    Row { name: name.into(), nominal: nominal.into(), plus: plus.into(), minus: minus.into(), dir: dir.into(), ..Row::default() }
}

fn sheet(rows: Vec<Row>, least: &str, most: &str) -> Sheet {
    let mut c = Check::new(STACK);
    c.chain = rows;
    c.given.insert("gap", "Gap".into());
    c.limits.insert("least", least.into());
    c.limits.insert("most", most.into());
    Sheet { checks: vec![c], ..Sheet::default() }
}

fn value(s: &Sheet, id: &str) -> f64 {
    s.judge(0).outs.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no result {id}")).value * 1e3
}

/// Worked by hand, nothing else. Simplexity's article (https://www.simplexitypd.com/the-three-steps-of-tolerance-analysis/)
/// prints a worst case of +-0.486 mm and +-0.236 mm and an RSS of +-0.147 mm, but its chain rows are pictures and not text,
/// so those numbers cannot be reproduced from it, and no test pretends they are.
///
/// 30 +0.2/-0 takes 10 +0/-0.12, 9.5 +-0.05 and 10 +0/-0.12. The gap is 0.5. Each size has a middle and a half range:
/// 30.1 +-0.1, 9.94 +-0.06, 9.5 +-0.05, 9.94 +-0.06. The middle of the gap is 30.1 - 9.94 - 9.5 - 9.94 = 0.72.
/// Worst case: half range 0.1 + 0.06 + 0.05 + 0.06 = 0.27, so 0.45 to 0.99.
/// RSS: sqrt(0.01 + 0.0036 + 0.0025 + 0.0036) = sqrt(0.0197) = 0.140357, so 0.579643 to 0.860357.
fn end_play() -> Sheet {
    sheet(vec![row("Housing", "30", "0.2", "0", "+1"), row("Bearing A", "10", "0", "0.12", "-1"), row("Spacer", "9.5", "0.05", "0.05", "-1"), row("Bearing B", "10", "0", "0.12", "-1")], "0.1", "0.9")
}

#[test]
fn the_numbers_of_the_hand_calculation() {
    let s = end_play();
    let near = |id: &str, v: f64| assert!((value(&s, id) - v).abs() < 1e-9, "{id}: {} not {v}", value(&s, id));
    near("nominal", 0.5);
    near("worst_least", 0.45);
    near("worst_most", 0.99);
    near("rss_least", 0.72 - 0.0197f64.sqrt());
    near("rss_most", 0.72 + 0.0197f64.sqrt());
}

#[test]
fn the_worst_case_is_held_against_the_limits_and_rss_is_never_a_pass() {
    let v = end_play().judge(0).verdicts;
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].answer, Answer::Held, "0.45 is above 0.1: {v:?}");
    assert_eq!(v[1].answer, Answer::Crossed, "0.99 is above 0.9, though RSS 0.86 is below it: {v:?}");
    assert_eq!(v[1].answer.word(), "FAIL");
    assert!(end_play().judge(0).notes.said.iter().any(|w| w.contains("independent")), "RSS says what it assumes");
    // A limit that the worst case meets exactly is held, and not called a miss because of rounding.
    assert_eq!(end_play().checks.len(), 1);
    let exact = sheet(vec![row("A", "10", "0.1", "0.1", "+1"), row("B", "9", "0.1", "0.1", "-1")], "0.8", "");
    assert_eq!(exact.judge(0).verdicts[0].answer, Answer::Held);
    let under = sheet(vec![row("A", "10", "0.1", "0.1", "+1"), row("B", "9", "0.1", "0.1", "-1")], "0.801", "");
    assert_eq!(under.judge(0).verdicts[0].answer, Answer::Crossed);
}

#[test]
fn no_limit_is_not_checked_and_a_bad_row_says_which() {
    let none = sheet(end_play().checks[0].chain.clone(), "", "");
    let v = none.judge(0).verdicts;
    assert_eq!((v.len(), v[0].answer.word()), (1, "Not checked"));
    assert!(v[0].answer.why().contains("No limit"), "{:?}", v[0].answer);
    assert_eq!(none.judge(0).outs.len(), 5, "the numbers are still worked out");

    for (rows, said) in [
        (vec![row("A", "10", "0.1", "0.1", "2")], "Size 1 (A): the direction is \"2\""),
        (vec![row("A", "10", "0.1", "", "+1")], "enter the minus tolerance"),
        (vec![row("A", "ten", "0.1", "0.1", "+1")], "the nominal size"),
        (vec![row("A", "10", "-0.1", "0.1", "+1")], "0 or more"),
        (vec![row("", "", "", "", "")], "Enter at least one size"),
    ] {
        let j = sheet(rows, "0.1", "").judge(0);
        assert!(j.outs.is_empty() && j.verdicts[0].answer.why().contains(said), "{said}: {:?}", j.verdicts);
        assert_eq!(j.verdicts[0].answer.word(), "Not checked");
    }
    // A limit that cannot be read is not checked either, and the other limit still is.
    let v = sheet(end_play().checks[0].chain.clone(), "soon", "0.9").judge(0).verdicts;
    assert!(v[0].answer.why().contains("cannot be read") && v[1].answer == Answer::Crossed, "{v:?}");
}

#[test]
fn the_sample_opens_says_it_is_an_example_and_keeps_its_text() {
    let s = Sheet::read(statics::sample::STACK.as_bytes()).unwrap();
    assert_eq!(s.to_text(), statics::sample::STACK);
    assert!(s.title.starts_with("Example") && s.checks[0].why.contains("made up by Quarter"));
    // The same as the hand calculation above.
    let words: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.answer.word()).collect();
    assert_eq!(words, ["PASS", "FAIL"]);
    assert_eq!(s.report(&statics::sheet::Now::None, None).exit_code(), 3);
}

#[test]
fn a_stack_is_saved_and_read_back_and_a_bad_file_is_refused() {
    let s = end_play();
    let back = Sheet::read(s.to_text().as_bytes()).unwrap();
    assert_eq!(back.checks[0].chain, s.checks[0].chain);
    assert_eq!((back.checks[0].limits.get("least").map(String::as_str), back.checks[0].limits.get("most").map(String::as_str)), (Some("0.1 mm"), Some("0.9 mm")));
    assert_eq!(Sheet::read(back.to_text().as_bytes()).unwrap().to_text(), back.to_text());
    let t = s.to_text();
    for (bad, why) in [(t.replace("[size 2]", "[size 5]"), "numbered"), (t.replace("0.12 | -1 [", "0.12 [").replace("| 0.12 | -1", "| 0.12"), "five parts"), (t.replace("[limit most]", "[limit more]"), "no such input")] {
        let e = Sheet::read(bad.as_bytes()).unwrap_err();
        assert!(e.contains(why), "{why}: {e}");
    }
}

#[test]
fn the_report_the_workbook_and_the_json_carry_the_chain() {
    let s = end_play();
    let r = s.report(&statics::sheet::Now::None, None);
    let page = quarter_report::page::page(&r);
    for want in ["Chain of sizes", "Housing", "Bearing B", "Gap, smallest gap, worst case", "FAIL", "PASS", "statistical (RSS), smallest", "RSS is shown and never called a pass"] {
        assert!(page.contains(want), "the page lacks {want}");
    }
    assert!(!page.contains("Elastic modulus"), "a stack has no material table");
    let book = quarter_report::book::book(&r).unwrap();
    assert!(book.starts_with(b"PK"), "an xlsx file");
    let j = s.json(&r);
    assert_eq!(j["checks"][0]["kind"], "stack");
    assert_eq!(j["checks"][0]["chain"].as_array().unwrap().len(), 4);
    assert_eq!(j["checks"][0]["chain"][2]["name"], "Spacer");
    let ids: Vec<_> = j["checks"][0]["results"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["nominal", "worst_least", "worst_most", "rss_least", "rss_most"]);
    assert_eq!(j["limits"][1]["verdict"], "FAIL");
}

#[test]
fn the_command_line_works_out_a_stack_and_exits_with_the_limit() {
    let d = TempDir::new("stack-cli");
    let f = d.write("endplay.check", statics::sample::STACK);
    let run = |args: &[&std::ffi::OsStr]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").args(args).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let (code, out) = run(&[f.as_os_str()]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("[fail]") && out.contains("[pass]") && out.contains("end play, largest gap, worst case"), "{out}");
    let (_, json) = run(&[f.as_os_str(), "--json".as_ref()]);
    let j: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(j["checks"][0]["results"][1]["id"], "worst_least");
    let to = d.0.join("endplay.xlsx");
    let (_, _) = run(&[f.as_os_str(), "--to".as_ref(), to.as_os_str()]);
    assert!(std::fs::read(&to).unwrap().starts_with(b"PK"));
}

/// Which size contributes most. By hand from the half ranges 0.1, 0.06, 0.05 and 0.06: they are 0.27 in all, so 37.04, 22.22, 18.52 and 22.22 % of
/// the worst case. The squares are 0.0197 in all, so 50.76, 18.27, 12.69 and 18.27 % of the variance.
#[test]
fn the_size_that_contributes_most_stands_first_in_the_sheet_the_report_and_the_command() {
    let j = end_play().judge(0);
    let rows = j.notes.rows.as_ref().expect("the shares of the sizes");
    assert!(rows.of_sizes() && !rows.of_bolts());
    let want = [["Housing", "37.0 %", "50.8 %"], ["Bearing A", "22.2 %", "18.3 %"], ["Bearing B", "22.2 %", "18.3 %"], ["Spacer", "18.5 %", "12.7 %"]];
    assert_eq!(rows.rows.iter().map(|r| [r[0].as_str(), r[1].as_str(), r[2].as_str()]).collect::<Vec<_>>(), want);
    let s = end_play();
    let r = s.report(&statics::sheet::Now::None, None);
    let v = s.json(&r);
    let c = v["checks"][0]["contributors"].as_array().unwrap();
    assert!(c.len() == 4 && c[0]["name"] == "Housing" && (c[0]["worst_case_share"].as_f64().unwrap() - 0.1 / 0.27).abs() < 1e-9 && (c[3]["variance_share"].as_f64().unwrap() - 25. / 197.).abs() < 1e-9, "{c:?}");
    assert!(v["checks"][0].get("load_cases").is_none(), "the sizes are no load cases");
    let page = quarter_report::page::page(&r);
    assert!(page.contains("What contributes most") && page.contains("50.8 %"));
    let d = TempDir::new("stack-shares");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(d.write("endplay.check", statics::sample::STACK)).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let first = out.lines().find(|l| l.starts_with("[contribution]")).unwrap_or_else(|| panic!("{out}"));
    assert!(first.contains("Housing, depth between the shoulders") && first.contains("37.0 %"), "{first}");
    // Nothing contributes where nothing has a tolerance, and a row that cannot be read gives no shares.
    assert!(sheet(vec![row("A", "10", "0", "0", "+1")], "1", "").judge(0).notes.rows.is_none());
    assert!(sheet(vec![row("A", "10", "0.1", "0.1", "+1"), row("B", "9", "", "0.1", "-1")], "1", "").judge(0).notes.rows.is_none());
}
