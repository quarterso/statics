//! Job 116: a design review kept as plain text beside the part, read by `statics review`. The count of what is met and open is
//! done by hand from the sample: entry 2 of 2, exit 1 of 2, decisions 2, points 1 open of 2. So it is not finished, and the exit
//! code is 5. Close the second exit criterion and it is still not finished, for the open point. Close that and it is, with 0.

use std::process::Command;

mod common;
use common::TempDir;

const SAMPLE: &str = include_str!("../samples/bracket.review");

fn go(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("review").args(args).output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

fn read(d: &TempDir, text: &str) -> (Option<i32>, String, String) {
    go(&[d.write("a.review", text).to_str().unwrap()])
}

fn refused(d: &TempDir, text: &str, want: &str) {
    let (code, out, err) = read(d, text);
    assert!(code == Some(2) && out.is_empty() && err.starts_with("refused: ") && err.contains(want), "{want}: {code:?} {out}{err}");
}

#[test]
fn the_sample_review_is_not_finished_until_every_exit_criterion_and_point_is_closed() {
    let d = TempDir::new("review-sample");
    let (code, text, _) = read(&d, SAMPLE);
    assert_eq!(code, Some(5), "{text}");
    for want in ["Preliminary design review of the bracket (Bracket B-12, revision C)", "Entry criteria: 2 of 2 met", "Exit criteria: 1 of 2 met", "Decisions: 2", "  2026-12-03, Anna K: Use 6061-T6 and not 7075", "Open points: 1 of 2", "NOT FINISHED:", "  exit criterion open: The stress check of the bracket is held", "  open point: Ask the supplier for the anodizing thickness (to be closed by Ben R)"] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    assert!(!text.contains("FINISHED: every"), "{text}");
    let f = d.0.join("a.review");
    let j: serde_json::Value = serde_json::from_str(&go(&[f.to_str().unwrap(), "--json"]).1).unwrap();
    assert_eq!(j["finished"], false);
    assert_eq!(j["exit_code"], 5);
    assert_eq!(j["decisions"][1]["who"], "Ben R");
    assert_eq!(j["decisions"][1]["when"], "2026-12-04");
    assert_eq!(j["why_not"].as_array().unwrap().len(), 2);
    // The second exit criterion is met, and the open point is still there: not finished.
    let met = SAMPLE.replace("exit: open | The stress check of the bracket is held | |", "exit: met | The stress check of the bracket is held | Anna K | 2026-12-12");
    let (code, text, _) = read(&d, &met);
    assert!(code == Some(5) && text.contains("Exit criteria: 2 of 2 met") && text.contains("NOT FINISHED") && text.contains("open point:"), "{text}");
    // And with the point closed it is finished, and only then.
    let done = met.replace("point: open | Ask the supplier for the anodizing thickness | Ben R | 2026-12-20", "point: closed | Ask the supplier for the anodizing thickness | Ben R | 2026-12-15");
    let (code, text, _) = read(&d, &done);
    assert!(code == Some(0) && text.contains("FINISHED: every entry and exit criterion is met") && !text.contains("NOT FINISHED"), "{text}");
    // An entry criterion that is open stops it as well.
    let (code, text, _) = read(&d, &done.replace("entry: met | The load cases are written down | Ben R | 2026-12-02", "entry: open | The load cases are written down | |"));
    assert!(code == Some(5) && text.contains("entry criterion open: The load cases are written down"), "{text}");
}

/// Nothing asked of a review is not the same as everything met.
#[test]
fn a_review_with_no_exit_criterion_or_no_entry_criterion_is_not_finished() {
    let d = TempDir::new("review-none");
    let head = "Statics review 1\ntitle = T\npart = P\n";
    let (code, text, _) = read(&d, &format!("{head}entry: met | E | A | 2026-01-02\nend of the review\n"));
    assert!(code == Some(5) && text.contains("there is no exit criterion") && text.contains("NOT FINISHED"), "{text}");
    let (code, text, _) = read(&d, &format!("{head}exit: met | X | A | 2026-01-02\nend of the review\n"));
    assert!(code == Some(5) && text.contains("there is no entry criterion"), "{text}");
    let (code, text, _) = read(&d, &format!("{head}entry: met | E | A | 2026-01-02\nexit: met | X | A | 2026-01-03\nend of the review\n"));
    assert!(code == Some(0) && text.contains("Open points: 0 of 0") && text.contains("FINISHED"), "{text}");
}

#[test]
fn a_review_that_cannot_be_read_is_refused_and_says_where() {
    let d = TempDir::new("review-bad");
    let ok = "Statics review 1\ntitle = T\npart = P\nentry: met | E | A | 2026-01-02\nexit: met | X | A | 2026-01-03\n";
    let fin = "end of the review\n";
    refused(&d, "", "the review is empty");
    refused(&d, "\n  \n", "the review is empty");
    refused(&d, &format!("{ok}"), "may be cut");
    refused(&d, &format!("{ok}end of the rev"), "may be cut");
    refused(&d, "title = T\nend of the review\n", "a review begins with");
    refused(&d, &format!("Statics review 1\ntitle = T\n{fin}"), "no part");
    refused(&d, &format!("Statics review 1\npart = P\n{fin}"), "no title");
    refused(&d, &format!("Statics review 1\n{fin}"), "title and part");
    refused(&d, &format!("{ok}title = U\n{fin}"), "line 6: \"title\" is there twice");
    refused(&d, &format!("{ok}colour = red\n{fin}"), "\"colour\" is not known");
    refused(&d, &format!("{ok}mark: met | E2 | A | 2026-01-02\n{fin}"), "\"mark\" is not known");
    refused(&d, &format!("{ok}just words\n{fin}"), "line 6: not understood");
    // A criterion that says met without who or when, with a date that is none, or that is the same as another.
    refused(&d, &format!("{ok}exit: met | X2 | | 2026-01-02\n{fin}"), "does not say who and when");
    refused(&d, &format!("{ok}exit: met | X2 | A |\n{fin}"), "does not say who and when");
    refused(&d, &format!("{ok}exit: met | X2 | A | 2026-02-30\n{fin}"), "\"2026-02-30\" is not a date");
    refused(&d, &format!("{ok}exit: met | X2 | A | 2026-13-01\n{fin}"), "is not a date");
    refused(&d, &format!("{ok}exit: met | X2 | A | 01.02.2026\n{fin}"), "is not a date");
    refused(&d, &format!("{ok}exit: met | X2 | A | 2026-1-2\n{fin}"), "is not a date");
    refused(&d, &format!("{ok}exit: open | X2 | | 2026-02-30\n{fin}"), "is not a date");
    refused(&d, &format!("{ok}exit: done | X2 | A | 2026-01-02\n{fin}"), "\"done\" is not met or open");
    refused(&d, &format!("{ok}exit: open | x | |\n{fin}"), "there already, on line 5");
    refused(&d, &format!("{ok}exit: open | | |\n{fin}"), "say what");
    refused(&d, &format!("{ok}exit: open | X2 |\n{fin}"), "has 3 parts");
    // A decision names who and when. A date on a leap day is a date only in a leap year.
    refused(&d, &format!("{ok}decision: Use steel | | 2026-01-02\n{fin}"), "no one who decided it");
    refused(&d, &format!("{ok}decision: Use steel | A |\n{fin}"), "no date");
    refused(&d, &format!("{ok}decision: Use steel | A | yesterday\n{fin}"), "\"yesterday\" is not one");
    refused(&d, &format!("{ok}decision: Use steel | A | 2026-02-29\n{fin}"), "is not one");
    let (code, text, _) = read(&d, &format!("{ok}decision: Use steel | A | 2028-02-29\n{fin}"));
    assert!(code == Some(0) && text.contains("2028-02-29, A: Use steel"), "{text}");
    // An open point has someone to close it, a closed one says who and when.
    refused(&d, &format!("{ok}point: open | P1 | |\n{fin}"), "no one who is to close it");
    refused(&d, &format!("{ok}point: closed | P1 | A |\n{fin}"), "does not say who and when");
    refused(&d, &format!("{ok}point: later | P1 | A | 2026-01-02\n{fin}"), "\"later\" is not open or closed");
    // Not a text file, and not there.
    std::fs::write(d.0.join("b.review"), [0xffu8, 0xfe, 0]).unwrap();
    let (code, _, err) = go(&[d.0.join("b.review").to_str().unwrap()]);
    assert!(code == Some(2) && err.contains("b.review"), "{err}");
    assert_eq!(go(&[d.0.join("none.review").to_str().unwrap()]).0, Some(2));
    assert_eq!(go(&[]).0, Some(2));
    assert_eq!(go(&["--nope"]).0, Some(2));
}

/// A note, a byte order mark, CRLF and a capital end line are read, and an item that is open is still open in the JSON.
#[test]
fn the_text_may_come_from_another_editor() {
    let d = TempDir::new("review-forms");
    let text = "\u{feff}Statics review 1\r\n# a note\r\ntitle = T\r\npart = P\r\nentry: met | E | A | 2026-01-02\r\nexit: open | X | |\r\nEND OF THE REVIEW\r\n";
    let (code, out, _) = read(&d, text);
    assert!(code == Some(5) && out.contains("Exit criteria: 0 of 1 met") && out.contains("exit criterion open: X"), "{out}");
}

#[test]
fn a_new_review_is_written_once_and_is_not_finished() {
    let d = TempDir::new("review-new");
    let f = d.0.join("part-a.review");
    let (code, out, err) = go(&["new", f.to_str().unwrap()]);
    assert!(code == Some(0) && out.contains("not finished"), "{out}{err}");
    let (code, out, _) = go(&[f.to_str().unwrap()]);
    assert!(code == Some(5) && out.contains("Entry criteria: 0 of 1 met") && out.contains("Exit criteria: 0 of 1 met") && out.contains("NOT FINISHED"), "{out}");
    let before = std::fs::read(&f).unwrap();
    let (code, _, err) = go(&["new", f.to_str().unwrap()]);
    assert!(code == Some(2) && err.contains("is there already"), "{err}");
    assert_eq!(std::fs::read(&f).unwrap(), before);
    assert_eq!(go(&["new", d.0.join("x.txt").to_str().unwrap()]).0, Some(2));
    assert_eq!(go(&["new"]).0, Some(2));
}

/// Engineers write "=" in a criterion, a decision and a point. Only a line with no colon before the sign is a title or a part.
#[test]
fn an_equals_sign_in_the_words_of_a_line_is_a_part_of_the_words() {
    let d = TempDir::new("review-equals");
    let text = "Statics review 1\ntitle = Bracket: load case A = 3 kN\npart = P\nentry: met | Safety factor = 2 is agreed | A | 2026-01-02\nexit: met | FS >= 2 holds | A | 2026-01-03\ndecision: t = 5 mm | A | 2026-01-03\npoint: open | Is F = 3 kN right? | B | \nend of the review\n";
    let (code, out, err) = read(&d, text);
    assert_eq!(code, Some(5), "{out}{err}");
    for want in ["Bracket: load case A = 3 kN (P)", "Entry criteria: 1 of 1 met", "A: t = 5 mm", "open point: Is F = 3 kN right? (to be closed by B)"] {
        assert!(out.contains(want), "{want}: {out}");
    }
    refused(&d, "Statics review 1\ntitel = T\npart = P\nend of the review\n", "\"titel\" is not known");
}
