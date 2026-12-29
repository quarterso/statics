//! A bearing with a radial and an axial load. The dynamic side is held against JTEKT, bearing knowledge 5-7000, examples 2, 3
//! and 6 (jtekt.co.jp/products/bearing/en/support/bearing-knowledge/5-7000.html). The static side is after NSK, Technical Report
//! E728, page 60, which has the formulas and X0 = 0.6, Y0 = 0.5 for a deep groove ball bearing, and no example: those numbers are
//! worked out by hand here.

use quarter_report::limits::{Answer, Verdict};
use statics::sheet::{Check, Now, Sheet};
use statics::sums::{full, put_in, start, Notes, Out, SUMS};

/// A 6308: C 50.9 kN, C0 24.0 kN, at 800 rpm.
const BEARING: [(&str, &str); 5] = [("type", "0"), ("c", "50.9 kN"), ("c0", "24 kN"), ("turns", "800 rpm"), ("by", "1")];
/// The loads and factors of example 2, with the static factors of NSK.
const LOADS: [(&str, &str); 6] = [("fr", "3500"), ("fa", "1000"), ("x", "0.56"), ("y", "1.82"), ("x0", "0.6"), ("y0", "0.5")];

fn work(given: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = SUMS.iter().find(|s| s.id == "bearing").unwrap();
    // The last word on a box counts.
    full(s, &|f| given.iter().rev().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()), None)
}

fn with(more: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    [&BEARING[..], &LOADS[..], more].concat()
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

fn sheet(given: &[(&'static str, &'static str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("bearing");
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { checks: vec![c], ..Sheet::default() }
}

fn first(given: &[(&'static str, &'static str)], limit: (&'static str, &str)) -> Verdict {
    sheet(given, &[limit]).judge(0).verdicts[0].clone()
}

#[track_caller]
fn not(v: &Verdict, why: &str) {
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{v:?} does not say \"{why}\"");
}

#[track_caller]
fn near(ours: f64, want: f64, off: f64) {
    println!("{ours} against {want}, {:+.4} %", (ours / want - 1.) * 100.);
    assert!((ours - want).abs() <= off, "{ours} and not {want}");
}

/// Example 2: P = 0.56·3500 + 1.82·1000 = 3780 N. Example 3 goes on with its life, 50 900 h.
#[test]
fn two_loads_as_the_maker_prints_them() {
    let (v, notes) = work(&with(&[])).unwrap();
    near(get(&v, "p"), 3780., 0.5);
    near(get(&v, "life") / 3600., 50_900., 50.);
    let line = put_in("P = X·F_r + Y·F_a", &notes.marks);
    assert_eq!(line, "0.56 · 3.5 kN + 1.82 · 1 kN");
    assert!(notes.said.iter().any(|s| s.contains("X = 0.56 and Y = 1.82, as entered")), "{:?}", notes.said);
    // Example 6, its first step: 4000 and 2400 N with X 0.56 and Y 1.6 are 6080 N, and 15 000 h at 1000 rpm need C = 58 700 N.
    let (v, _) = work(&with(&[("fr", "4000"), ("fa", "2400"), ("y", "1.6"), ("turns", "1000 rpm"), ("hours", "15000 h")])).unwrap();
    near(get(&v, "p"), 6080., 0.5);
    near(get(&v, "rating"), 58_700., 50.);
}

/// By hand. 0.6·3500 + 0.5·1000 = 2600 N is less than Fr, so P0 = 3500 N and C0 / P0 = 6.857. With 1000 N and 4000 N it is 2600 N, and 9.231.
#[test]
fn the_static_load_is_never_less_than_the_radial_one() {
    let (v, _) = work(&with(&[])).unwrap();
    near(get(&v, "p0"), 3500., 1e-6);
    near(get(&v, "static"), 24. / 3.5, 1e-9);
    let (v, _) = work(&with(&[("fr", "1000"), ("fa", "4000")])).unwrap();
    near(get(&v, "p0"), 2600., 1e-6);
    near(get(&v, "static"), 24. / 2.6, 1e-9);
    // The same for P: a catalog has X = 1 and Y = 0 under its e, and 0.56·3500 + 1.82·100 = 2142 N would be too little.
    let (v, _) = work(&with(&[("fa", "100")])).unwrap();
    near(get(&v, "p"), 3500., 1e-6);
}

#[test]
fn a_static_limit_holds_or_fails_by_how_much() {
    let v = first(&with(&[]), ("life", "50000 h"));
    assert_eq!(v.answer, Answer::Held, "{v:?}");
    let s = sheet(&with(&[]), &[("static", "2")]).judge(0);
    assert!(s.verdicts[0].answer == Answer::Held && !s.verdicts.iter().any(|v| v.what == "Static load"), "{:?}", s.verdicts);
    let v = first(&with(&[]), ("static", "8"));
    assert_eq!(v.answer, Answer::Crossed);
    near(v.margin().unwrap().amount, 24. / 3.5 - 8., 1e-9);
    // 30 kN on a C0 of 24 kN: 0.8. It fails, the life is not valid there, and a limit below 1 does not make it a pass.
    let hard = with(&[("fr", "30 kN"), ("fa", "0")]);
    assert_eq!(first(&hard, ("static", "1")).answer, Answer::Crossed);
    not(&first(&hard, ("static", "0.5")), "below 1");
    not(&first(&hard, ("life", "1 h")), "not valid there");
    // Only P0 is over C0: 1 kN and 6 kN with Y0 5.
    not(&first(&with(&[("fr", "1000"), ("fa", "6000"), ("y", "1"), ("y0", "5")]), ("life", "1 h")), "P0 is above the static load rating");
}

#[test]
fn what_was_not_entered_is_not_checked() {
    let open = |g: &[(&'static str, &'static str)], what: &str| sheet(g, &[("life", "10 h")]).judge(0).verdicts.iter().find(|v| v.what == what).cloned();
    // The point on the axial load goes only with X and Y.
    assert!(open(&with(&[]), "Axial load").is_none());
    assert!(open(&with(&[("fa", "")]), "Axial load").is_some());
    assert!(open(&with(&[("fa", "0"), ("x", ""), ("y", "")]), "Axial load").is_some());
    for g in [with(&[("x", "")]), with(&[("y", "")])] {
        not(&first(&g, ("life", "10 h")), "Enter X and Y from the catalog");
        not(&first(&g, ("static", "1")), "Enter X and Y from the catalog");
    }
    for g in [with(&[("x0", "")]), with(&[("y0", "")])] {
        assert_eq!(first(&g, ("life", "10 h")).answer, Answer::Held);
        not(&first(&g, ("static", "1")), "X0 and Y0");
        not(&open(&g, "Static load").unwrap(), "Enter X0 and Y0");
    }
    not(&first(&with(&[("c0", "")]), ("static", "1")), "Enter C0");
    not(&open(&with(&[("c0", "")]), "Static load").unwrap(), "No static load rating C0 was entered");
    // Worked out and without a limit it is said with its number, and no document closes it.
    let mut s = sheet(&with(&[]), &[("life", "10 h")]);
    s.checks[0].seen.insert("static", "drawing 12, sheet 2".into());
    let j = s.judge(0);
    not(j.verdicts.iter().find(|v| v.what == "Static load").unwrap(), "6.857");
    assert!(!quarter_report::page::page(&s.report(&Now::None, None)).contains("Fatigue of a shaft"));
    // The load as P has no static factor of its own.
    not(&first(&[("type", "0"), ("c", "50.9 kN"), ("c0", "24 kN"), ("p", "3780"), ("turns", "800")], ("static", "1")), "radial and axial load");
}

/// P typed, as before 21 December 2026: the same numbers to the last digit as with these loads alone, and a sheet of then has no line for the choice.
#[test]
fn an_older_sheet_with_p_gives_what_it_gave() {
    let old = "Statics check sheet 1\n\ntitle = Old\n\n[Ball or roller bearing]\nname = One\nfrom = Test\nType [type] = Ball\nC [c] = 50.9 kN\nC0 [c0] =\nP [p] = 3780 N\nSpeed [turns] = 800 rpm\nLife [limit life] = 50000 h\n\nend of the sheet\n";
    let j = Sheet::read(old.as_bytes()).unwrap().judge(0);
    assert!(j.refused.is_none() && j.verdicts[0].answer == Answer::Held, "{j:?}");
    // The formula as the program had it.
    use quarter_units::{read, Kind};
    let (c, p, n) = (read("50.9 kN", Kind::FORCE, "N").unwrap(), read("3780 N", Kind::FORCE, "N").unwrap(), read("800 rpm", Kind::RATE, "rpm").unwrap());
    assert_eq!(get(&j.outs, "life"), (c / p).powf(3.) * 1e6 / n);
    assert_eq!(j.outs.len(), 1, "{:?}", j.outs);
    assert!(j.verdicts.iter().any(|v| v.what == "Axial load") && j.verdicts.iter().any(|v| v.what == "Static load"));
    // A radial load alone is the same as that P.
    let (a, _) = work(&with(&[("fr", "3780"), ("fa", "")])).unwrap();
    assert_eq!(get(&a, "life"), get(&j.outs, "life"));
}

#[test]
fn nonsense_is_refused_with_a_reason() {
    for (k, bad) in [("fr", ""), ("fr", "-1"), ("fr", "abc"), ("fr", "nan"), ("fr", "inf"), ("fa", "-1"), ("fa", "5 mm"), ("x", "-0.5"), ("y", "nan"), ("x0", "x"), ("y0", "-1"), ("c0", "0"), ("c0", "-1"), ("c", ""), ("want", "0"), ("turns", "0")] {
        assert!(work(&with(&[(k, bad)])).is_err(), "{k} = {bad}");
    }
    assert!(work(&with(&[("fr", "0"), ("fa", "0")])).unwrap_err().contains("both zero"));
    // Only an axial load, and factors that make nothing of it.
    assert!(work(&with(&[("fr", "0"), ("y", "0")])).unwrap_err().contains("comes to zero"));
    assert!(work(&with(&[("fr", "0"), ("y0", "0")])).unwrap_err().contains("comes to zero"));
    near(get(&work(&with(&[("fr", "0")])).unwrap().0, "p"), 1820., 1e-6);
}

/// The example that ships: 50 867 h fail 60 000, and 6.857 holds 2.
#[test]
fn the_example_reads_as_it_should_and_opens_again() {
    let s = Sheet::read(statics::sample::BEARING.as_bytes()).unwrap();
    assert_eq!(s.to_text(), statics::sample::BEARING);
    let j = s.judge(0);
    assert_eq!((&j.verdicts[0].answer, &j.verdicts[1].answer), (&Answer::Crossed, &Answer::Held), "{:?}", j.verdicts);
    // Nothing else is open: the grease has a document, the static load a limit, the axial load its factors.
    assert_eq!(j.verdicts.len(), 2, "{:?}", j.verdicts);
    let page = quarter_report::page::page(&s.report(&Now::None, None));
    assert!(page.contains("X = 0.56 and Y = 2"), "{page}");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["check", concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bearing.check")]).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", String::from_utf8_lossy(&out.stderr));
}
