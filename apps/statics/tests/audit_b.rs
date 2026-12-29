//! Findings of the audit of 16 December 2026.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};

fn one(kind: &'static str, given: &[(&'static str, &str)], limit: (&'static str, &str), made: Made) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert(limit.0, limit.1.into());
    Sheet { title: "Part".into(), made, checks: vec![c], ..Sheet::default() }
}

/// M9: S275 up to 16 mm with its density cleared is still S275 up to 16 mm. On a plate 70 mm thick its 275 MPa does not
/// apply (245 MPa does), so the yield check is not called.
#[test]
fn a_listed_steel_with_another_value_typed_over_keeps_its_thickness_range() {
    let made = Made { density: String::new(), ..Made::known(3) };
    assert!(made.name.starts_with("Steel S275, up to 16"), "{}", made.name);
    let s = one("plate", &[("d", "2000"), ("t", "70"), ("p", "1 bar"), ("change", "1")], ("yield", "1"), made);
    let j = s.judge(0);
    let v = j.verdicts.iter().find(|v| v.what.starts_with("Safety factor, yield")).unwrap();
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("thick")), "{:?} {:?}", v.answer, j.refused);
}

/// L3: the preload limit is a ratio. 75 typed for 75 % would let any preload pass.
#[test]
fn a_preload_limit_of_75_is_not_read_as_a_ratio() {
    let bolt = [("thread", "6"), ("class", "0"), ("n", "4"), ("torque", "10"), ("pull", "400"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "1")];
    let s = one("bolt", &bolt, ("use", "75"), Made::default());
    let v = s.judge(0).verdicts.into_iter().find(|v| v.what.starts_with("Nominal preload")).unwrap();
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("ratio")), "{:?}", v.answer);
    let s = one("bolt", &bolt, ("use", "75 %"), Made::default());
    let v = s.judge(0).verdicts.into_iter().find(|v| v.what.starts_with("Nominal preload")).unwrap();
    assert!(!matches!(&v.answer, Answer::NotChecked(w) if w.contains("ratio")), "{:?}", v.answer);
}
