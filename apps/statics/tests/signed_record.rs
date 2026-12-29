//! The calculation record names who prepared, checked and approved it, with dates, and ends with the result and what was not
//! checked. Nothing is made up: an empty name is a line to sign by hand, a date is only what was typed, and no sum changes.

use std::io::Read;

use quarter_report::Report;
use statics::sheet::{Now, Sheet};

mod common;
use common::TempDir;

fn sample() -> Sheet {
    Sheet::read(statics::sample::SHEET.as_bytes()).unwrap()
}

fn failing() -> Sheet {
    Sheet::read(statics::sample::STACK.as_bytes()).unwrap()
}

fn named(mut s: Sheet) -> Sheet {
    s.prepared = "Ana Ruiz".into();
    s.by = "Ben Lee".into();
    s.approved = "Cy Doe".into();
    s.dates = ["2026-12-17".into(), "2026-12-18".into(), String::new()];
    s
}

fn report(s: &Sheet) -> Report {
    s.report(&Now::None, None)
}

/// The block at the foot of the page.
fn foot(r: &Report) -> String {
    let page = quarter_report::page::page(r);
    let at = page.rfind("<section class=\"sign\">").expect("the page ends with a sign-off block");
    page[at..].split("</section>").next().unwrap().to_string()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}

/// One sheet of a workbook, by its name.
fn xlsx_sheet(book: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let mut read = |n: &str| {
        let mut s = String::new();
        z.by_name(n).unwrap_or_else(|_| panic!("no {n}")).read_to_string(&mut s).unwrap();
        s
    };
    let wb = read("xl/workbook.xml");
    let names: Vec<&str> = wb.split("<sheet name=\"").skip(1).filter_map(|p| p.split('"').next()).collect();
    let at = names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no sheet {name} in {names:?}"));
    read(&format!("xl/worksheets/sheet{}.xml", at + 1))
}

/// The rows of a sheet as text: the cells of a row joined with " | ", empty cells left out.
fn rows(xml: &str) -> Vec<String> {
    xml.split("<row ").skip(1).map(|r| r.split("<t xml:space=\"preserve\">").skip(1).filter_map(|c| c.split("</t>").next()).map(unescape).collect::<Vec<_>>().join(" | ")).collect()
}

#[test]
fn names_and_dates_survive_a_save_and_a_reopen() {
    let s = named(sample());
    let text = s.to_text();
    for line in ["prepared by = Ana Ruiz", "prepared on = 2026-12-17", "by = Ben Lee", "checked on = 2026-12-18", "approved by = Cy Doe"] {
        assert!(text.contains(line), "the file lacks {line}:\n{text}");
    }
    assert!(!text.contains("approved on"), "a date that nobody typed is not written");
    let again = Sheet::read(text.as_bytes()).unwrap();
    assert_eq!((again.prepared.as_str(), again.by.as_str(), again.approved.as_str()), ("Ana Ruiz", "Ben Lee", "Cy Doe"));
    assert_eq!(again.dates, ["2026-12-17".to_string(), "2026-12-18".into(), String::new()]);
    assert_eq!(again.to_text(), text);
    // A sheet without any of them is written as it always was.
    assert!(!sample().to_text().contains("prepared"));
}

#[test]
fn an_old_file_with_only_checked_by_opens_and_the_name_is_the_checker() {
    let old = statics::sample::SHEET.replacen("\nby =\n", "\nby = Dee Old\n", 1);
    let s = Sheet::read(old.as_bytes()).unwrap();
    assert_eq!(s.by, "Dee Old");
    assert!(s.prepared.is_empty() && s.approved.is_empty() && s.dates.iter().all(String::is_empty));
    let sign = s.sign();
    assert_eq!(sign.signers.iter().map(|x| (x.role.as_str(), x.name.as_str())).collect::<Vec<_>>(), [("Prepared by", ""), ("Checked by", "Dee Old"), ("Approved by", "")]);
}

#[test]
fn the_report_ends_with_the_result_the_not_checked_list_and_three_sign_lines() {
    let r = report(&named(sample()));
    let open = r.not_checked();
    assert!(!open.is_empty(), "the sample has things that nobody checked");
    let foot = foot(&r);
    let (result, list, names) = (foot.find("Result of the checks").unwrap(), foot.find("Not checked:").unwrap(), foot.find("Prepared by").unwrap());
    assert!(result < list && list < names, "the order is: result, not checked, signers\n{foot}");
    assert!(foot.contains(&esc(&r.result())));
    // The result line names some of them already, so each one is held by its reason, which only the list has.
    assert_eq!(foot.matches("<li>").count(), open.len(), "{foot}");
    for o in &open {
        assert!(foot.contains(&esc(&format!("{}: {}, {}", o.kind, o.what, o.why))), "the block lacks what was not checked: {}", o.what);
    }
    for w in ["Prepared by", "Checked by", "Approved by", "Ana Ruiz", "Ben Lee", "Cy Doe", "2026-12-17", "2026-12-18", "Signature"] {
        assert!(foot.contains(w), "the block lacks {w}");
    }
    let t = r.sign_text();
    assert!(t[0].starts_with("Result of the checks: ") && t[0].ends_with(&r.result()), "{t:?}");
    assert!(t.iter().any(|l| l == "Not checked:"));
    let last: Vec<&String> = t.iter().rev().take(3).rev().collect();
    assert!(last[0].starts_with("Prepared by: Ana Ruiz") && last[1].starts_with("Checked by: Ben Lee") && last[2].starts_with("Approved by: Cy Doe"), "{last:?}");
    assert!(last[0].ends_with("Date: 2026-12-17") && last[2].contains("Date: ____"), "an untyped date stays a line: {last:?}");
}

#[test]
fn an_empty_name_is_an_empty_line_and_never_a_made_up_one() {
    let r = report(&sample());
    let foot = foot(&r);
    // Three rows, and in each the name, the signature and the date are cells to write in.
    assert_eq!(foot.matches("<td class=\"fill\"></td>").count(), 9, "{foot}");
    let t = r.sign_text();
    for role in ["Prepared by", "Checked by", "Approved by"] {
        let line = t.iter().find(|l| l.starts_with(&format!("{role}: "))).unwrap();
        assert_eq!(line, &format!("{role}: ____________________  Signature: ____________________  Date: ____________________"));
    }
    // Only one name typed: the other two stay empty, and the date is not filled in.
    let mut s = sample();
    s.approved = "  Cy Doe ".into();
    let t = report(&s).sign_text();
    assert!(t.iter().any(|l| l.starts_with("Approved by: Cy Doe  ") && l.ends_with("Date: ____________________")));
    assert!(t.iter().any(|l| l.starts_with("Prepared by: ____")) && t.iter().any(|l| l.starts_with("Checked by: ____")));
    assert!(s.to_text().contains("approved by = Cy Doe") && !s.to_text().contains("approved on"));
    let book = quarter_report::book::book(&report(&sample())).unwrap();
    let rows = rows(&xlsx_sheet(&book, "Sign-off"));
    for role in ["Prepared by", "Checked by", "Approved by"] {
        assert!(rows.iter().any(|r| r == role), "{role} has no name, so its row has nothing else: {rows:?}");
    }
}

#[test]
fn a_failed_sum_is_named_in_the_result_and_never_a_pass() {
    let r = report(&named(failing()));
    let result = r.result();
    assert!(result.contains("FAILED"), "{result}");
    assert!(!result.starts_with("All "), "{result}");
    assert!(foot(&r).contains("FAILED") && r.sign_text()[0].contains("FAILED"));
    let failed = r.verdicts.iter().find(|v| v.answer == quarter_report::limits::Answer::Crossed).expect("the stack has a limit that fails");
    assert!(result.to_lowercase().contains(&failed.what.to_lowercase()), "{result}");
    let rows = rows(&xlsx_sheet(&quarter_report::book::book(&r).unwrap(), "Sign-off"));
    assert!(rows[1].contains("FAILED"), "{rows:?}");
}

#[test]
fn the_workbook_has_the_same_block() {
    let r = report(&named(sample()));
    let rows = rows(&xlsx_sheet(&quarter_report::book::book(&r).unwrap(), "Sign-off"));
    assert!(rows.iter().any(|x| x == &format!("Result of the checks | {}", r.result())), "{rows:?}");
    for o in r.not_checked() {
        assert!(rows.iter().any(|x| x.starts_with("Not checked | ") && x.contains(&o.what)), "the workbook lacks {}: {rows:?}", o.what);
    }
    assert!(rows.iter().any(|x| x == "Prepared by | Ana Ruiz | 2026-12-17"), "{rows:?}");
    assert!(rows.iter().any(|x| x == "Checked by | Ben Lee | 2026-12-18"), "{rows:?}");
    assert!(rows.iter().any(|x| x == "Approved by | Cy Doe"), "no date was typed: {rows:?}");
}

#[test]
fn names_and_dates_change_no_sum() {
    let (a, b) = (report(&sample()), report(&named(sample())));
    // The checker's name is quoted in the words of a statement, so the result is compared without it.
    assert_eq!((a.result().replace("the author of the sheet", "Ben Lee"), a.verdicts.len(), a.exit_code()), (b.result(), b.verdicts.len(), b.exit_code()));
    for (x, y) in a.verdicts.iter().zip(&b.verdicts) {
        assert_eq!((&x.found, &x.answer), (&y.found, &y.answer));
    }
    assert_eq!(a.not_checked().len(), b.not_checked().len());
}

#[test]
fn the_command_prints_the_same_block() {
    let d = TempDir::new("signed-cli");
    let f = d.write("arm.check", &named(sample()).to_text());
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let r = report(&named(sample()));
    let lines: Vec<&str> = out.lines().collect();
    let at = lines.iter().position(|l| l.starts_with("Result of the checks: ")).unwrap_or_else(|| panic!("no block in\n{out}"));
    assert_eq!(lines[at..].iter().map(|l| l.to_string()).collect::<Vec<_>>(), r.sign_text());
    assert!(lines.last().unwrap().starts_with("Approved by: Cy Doe"));
}

/// All three names with their dates, given for the result that the sheet has.
fn signed(s: Sheet) -> Sheet {
    let mut s = named(s);
    s.sign_again(0, "2026-12-18");
    s.sign_again(1, "2026-12-19");
    s
}

fn heavier(s: &mut Sheet) {
    s.checks[0].given.insert("f", "700 N".into());
}

const NOT_NOW: &str = "Not approved as it is now. Cy Doe approved an earlier result on 2026-12-19, and it changed after that.";

/// The report ended with "Approved by: Cy Doe, 2026-12-19" under a load that Cy Doe never saw.
#[test]
fn a_name_does_not_approve_a_result_that_changed_after_it() {
    let mut s = signed(sample());
    let good = report(&s).sign_text();
    assert!(good.iter().any(|l| l.starts_with("Approved by: Cy Doe  ") && l.ends_with("Date: 2026-12-19")), "{good:?}");
    heavier(&mut s);
    let r = report(&s);
    let t = r.sign_text();
    assert!(t.iter().any(|l| l.starts_with(&format!("Approved by: {NOT_NOW}")) && l.ends_with("Date: ____________________")), "{t:?}");
    assert!(t.iter().any(|l| l.starts_with("Checked by: Not checked as it is now. Ben Lee checked an earlier result on 2026-12-18")), "{t:?}");
    assert!(t.iter().any(|l| l.starts_with("Prepared by: Ana Ruiz  ")), "{t:?}");
    assert!(foot(&r).contains(&esc(NOT_NOW)));
    let rows = rows(&xlsx_sheet(&quarter_report::book::book(&r).unwrap(), "Sign-off"));
    assert!(rows.iter().any(|x| x == &format!("Approved by | {NOT_NOW}")), "{rows:?}");
    // What was typed stays in the file, and the file says the same when it is opened again.
    let text = s.to_text();
    assert!(text.contains("approved by = Cy Doe\n") && text.contains("approved on = 2026-12-19\n"), "{text}");
    let again = Sheet::read(text.as_bytes()).unwrap();
    assert_eq!((again.to_text(), report(&again).sign_text()), (text, t));
    // Back to what was approved, by an undo or by hand.
    s.checks[0].given.insert("f", "590 N".into());
    assert_eq!(report(&s).sign_text(), good);
}

#[test]
fn a_file_that_another_program_changed_does_not_stay_approved() {
    let text = signed(sample()).to_text();
    let other = text.replacen("[f] = 590 N", "[f] = 700 N", 1);
    assert_ne!(text, other);
    assert_eq!(Sheet::read(text.as_bytes()).unwrap().stale(&Now::None), [false, false]);
    assert_eq!(Sheet::read(other.as_bytes()).unwrap().stale(&Now::None), [true, true]);
}

#[test]
fn saving_and_new_titles_leave_the_approval_as_it_is() {
    use statics::sample::{BEARING, PRESS, SHEET, SPRING, STACK, STRESS, TAP, WALL, WELD};
    for text in [SHEET, STACK, STRESS, WELD, PRESS, TAP, WALL, SPRING, BEARING] {
        let s = signed(Sheet::read(text.as_bytes()).unwrap());
        let mut again = Sheet::read(s.to_text().as_bytes()).unwrap();
        assert_eq!(again.result_mark(), s.result_mark(), "{}", s.title);
        (again.title, again.company, again.prepared) = ("Another".into(), "Quarter".into(), "Dee".into());
        assert_eq!(again.stale(&Now::None), [false, false], "{}", s.title);
    }
}

/// A file from an older Statics does not say what its names were given for. They count as they are until something changes.
#[test]
fn a_name_from_an_older_file_is_for_the_result_before_the_first_change() {
    let mut s = Sheet::read(named(sample()).to_text().as_bytes()).unwrap();
    assert!(s.unmarked() && !s.to_text().contains("approved for") && s.stale(&Now::None) == [false, false]);
    let before = s.result_mark();
    s.names_were_for(&before);
    assert!(s.unmarked(), "nothing changed");
    heavier(&mut s);
    s.names_were_for(&before);
    assert_eq!(s.stale(&Now::None), [true, true]);
}

/// A part that is gone or is another file now has no result that anybody approved, also in an older file.
#[test]
fn nobody_approved_a_part_that_is_gone() {
    for s in [named(sample()), signed(sample())] {
        assert_eq!(s.stale(&Now::Not("Could not read arm.stl.".into())), [true, true]);
    }
    assert_eq!(sample().stale(&Now::Not("Could not read arm.stl.".into())), [false, false], "no name, so nothing to say");
}

#[test]
fn the_person_approves_again_in_one_step_and_each_name_stands_for_itself() {
    let mut s = signed(sample());
    heavier(&mut s);
    // A slip that is mended in the name approves nothing.
    s.role_typed(1, false, "Cy Doey".into());
    assert_eq!(s.stale(&Now::None), [true, true]);
    s.role_typed(1, false, "Cy Doe".into());
    assert_eq!(s.stale(&Now::None), [true, true]);
    s.sign_again(1, "2026-12-26");
    assert_eq!(s.stale(&Now::None), [true, false]);
    let t = report(&s).sign_text();
    assert!(t.iter().any(|l| l.starts_with("Approved by: Cy Doe  ") && l.ends_with("Date: 2026-12-26")), "{t:?}");
    assert!(t.iter().any(|l| l.starts_with("Checked by: Not checked as it is now.")), "{t:?}");
    // A box that is emptied says nothing any more, and the file still knows that the date beside it is of before. Another person in it checks the result of now with one press, and not by typing:
    // the date of the person before still stands beside the name.
    s.role_typed(0, false, String::new());
    assert!(s.to_text().contains("checked for = entered after a change\n"));
    s.role_typed(0, false, "D".into());
    assert_eq!(s.stale(&Now::None), [true, false]);
    s.sign_again(0, "2026-12-26");
    assert_eq!(s.stale(&Now::None), [false, false]);
}

/// The box was emptied to type the name again, and the sheet saved and opened in between. The old date then stood beside the name on a
/// load that nobody had approved.
#[test]
fn a_box_that_was_emptied_and_saved_still_approves_nothing_by_typing() {
    let mut s = signed(sample());
    heavier(&mut s);
    s.role_typed(1, false, String::new());
    let mut again = Sheet::read(s.to_text().as_bytes()).unwrap();
    for name in ["C", "Cy Doe"] {
        again.role_typed(1, false, name.into());
        assert_eq!(again.stale(&Now::None), [true, true], "{name}");
    }
    again.sign_again(1, "2026-12-26");
    assert_eq!(again.stale(&Now::None), [true, false]);
    // With the date gone too there is nothing left of the old approval.
    s.role_typed(1, true, String::new());
    assert!(!s.to_text().contains("approved for"));
}

/// Ben Lee checked the sheet, somebody typed on, and the report still said that he had stated the words in it.
#[test]
fn a_statement_has_the_name_of_the_checker_only_while_the_check_counts() {
    let said = |s: &Sheet, name: &str, by: &str| {
        let r = report(s);
        assert!(!r.by_word.is_empty(), "the sample has statements");
        assert!(r.by_word.iter().all(|w| w.ends_with(&format!("Stated by {name}."))), "{:?}", r.by_word);
        let j = s.json(&r);
        let words: Vec<_> = j["checks"].as_array().unwrap().iter().flat_map(|c| c["elsewhere"].as_array().unwrap()).collect();
        assert!(words.len() == r.by_word.len() && words.iter().all(|w| w["by"] == by), "{words:?}");
    };
    let mut s = signed(sample());
    said(&s, "Ben Lee", "Ben Lee");
    s.checks[0].seen.insert("held", "Drawing 12-7".into());
    said(&s, "the author of the sheet", "");
    s.sign_again(0, "2026-12-26");
    said(&s, "Ben Lee", "Ben Lee");
}

/// An older Statics does not know the lines `checked for` and `approved for`. By the first line it says that a newer version saved the
/// file, and not that a key is wrong. A sheet without such a line has the first line that it always had.
#[test]
fn only_a_sheet_that_says_what_a_name_is_for_has_the_newer_first_line() {
    let first = |s: &Sheet| s.to_text().lines().next().unwrap().to_string();
    assert_eq!((first(&sample()), first(&named(sample()))), ("Statics check sheet 1".into(), "Statics check sheet 1".into()));
    let s = signed(sample());
    assert_eq!(first(&s), "Statics check sheet 1.1");
    let again = Sheet::read(s.to_text().as_bytes()).unwrap();
    assert_eq!((again.to_text(), again.stale(&Now::None)), (s.to_text(), [false, false]));
    // One that was saved between the two versions.
    let between = s.to_text().replacen("sheet 1.1\n", "sheet 1\n", 1);
    assert_eq!(Sheet::read(between.as_bytes()).unwrap().to_text(), s.to_text());
}

/// The first name in an empty box is for the result that is there, and a new letter or date before anything changed is too.
#[test]
fn the_first_name_that_is_typed_is_for_the_result_of_now() {
    let mut s = sample();
    for name in ["C", "Cy", "", "Cy Doe"] {
        s.role_typed(1, false, name.into());
    }
    s.role_typed(1, true, "2026-12-19".into());
    s.role_typed(1, true, "2026-12-20".into());
    assert_eq!(s.stale(&Now::None), [false, false]);
    heavier(&mut s);
    assert_eq!(s.stale(&Now::None), [false, true]);
}

/// Dee Roe typed her name over the one of Cy Doe, and the report said that she had approved an earlier result on his day.
#[test]
fn a_name_typed_over_an_old_approval_is_not_said_to_have_approved() {
    let line = |s: &Sheet| report(s).sign_text().into_iter().find(|l| l.starts_with("Approved by: ")).unwrap();
    let mut s = signed(sample());
    heavier(&mut s);
    let old = line(&s);
    s.role_typed(1, false, "Dee Roe".into());
    let new = line(&s);
    assert!(new.starts_with("Approved by: Not approved as it is now. The name or the date was entered after the result had changed, and it was not approved again since. The sheet has the name Dee Roe and the date 2026-12-19."), "{new}");
    assert!(!new.contains("Dee Roe approved"), "{new}");
    // The file says the same when it is opened again.
    let again = Sheet::read(s.to_text().as_bytes()).unwrap();
    assert_eq!(line(&again), new);
    // Nor does she approve the result of before when the load is put back. He did, when his name is.
    s.checks[0].given.insert("f", "590 N".into());
    assert_eq!(s.stale(&Now::None), [false, true]);
    s.role_typed(1, false, "Cy Doe".into());
    assert_eq!(s.stale(&Now::None), [false, false]);
    heavier(&mut s);
    assert_eq!(line(&s), old);
}

/// The result did not change when only the part cannot be read.
#[test]
fn a_part_that_cannot_be_read_is_not_called_a_change() {
    let now = Now::Not("Could not read arm.stl.".into());
    let s = signed(sample());
    let why = s.not_signed(&now);
    assert_eq!(why[1].as_deref(), Some("The part cannot be read, so the approval of Cy Doe on 2026-12-19 cannot be held against it."));
    assert_eq!(why[0].as_deref(), Some("The part cannot be read, so the check of Ben Lee on 2026-12-18 cannot be held against it."));
    assert!(s.sign_for(&now).signers[2].name.starts_with("Not approved as it is now. The part cannot be read"));
}

/// Another program changed a file whose names do not say what they were given for, and the window had seen the one before.
#[test]
fn a_name_that_stood_there_before_the_file_changed_is_for_the_result_before() {
    let old = Sheet::read(named(sample()).to_text().as_bytes()).unwrap();
    let mut same = old.clone();
    same.title = "Another".into();
    assert!(!same.follows(&old) && same.unmarked(), "nothing changed");
    let mut new = old.clone();
    heavier(&mut new);
    new.approved = "Dee Roe".into();
    let mut next = new.clone();
    assert!(new.follows(&old));
    assert_eq!(new.stale(&Now::None), [true, false], "a name that came with the change is for it");
    assert!(next.follows(&new), "and once more");
    assert_eq!(next.marks[0], old.result_mark());
}

/// A name that was typed while a new part was still being read, also after an undo.
#[test]
fn reading_a_new_part_is_no_change_of_the_result() {
    let mut s = sample();
    s.part = Some(statics::sheet::About { file: "arm.stl".into(), sha256: String::new() });
    s.role_typed(0, false, "Ben Lee".into());
    let (mut at, mut steps) = (None, statics::steps::Steps::default());
    steps.before(&s, at);
    heavier(&mut s);
    steps.part_read("bb");
    s.part_read("bb");
    assert_eq!((s.part.as_ref().unwrap().sha256.as_str(), s.stale(&Now::None)), ("bb", [true, false]), "the load did change");
    assert!(steps.undo(&mut s, &mut at));
    assert_eq!((s.part.as_ref().unwrap().sha256.as_str(), s.stale(&Now::None)), ("bb", [false, false]));
    s.part_read("cc");
    assert_eq!(s.part.as_ref().unwrap().sha256, "bb", "only a part that was not read yet");
}
