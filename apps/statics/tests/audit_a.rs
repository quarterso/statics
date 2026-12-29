//! Audit finding A9 (16 December 2026): a beam of a material without a density drops its self-weight and still passed.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};

fn bar(weight: &str, density: &str, limit: (&'static str, &str)) -> Sheet {
    load("1000", weight, density, limit)
}

fn load(f: &str, weight: &str, density: &str, limit: (&'static str, &str)) -> Sheet {
    let mut c = Check::new("beam");
    [("how", "2"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "3000"), ("f", f), ("weight", weight)].iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert(limit.0, limit.1.into());
    let mut s = Sheet { title: "A9".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() };
    (s.made.name, s.made.e, s.made.yields, s.made.density) = ("Own steel".into(), "210 GPa".into(), "235 MPa".into(), density.into());
    s
}

fn answer(s: &Sheet) -> Answer {
    s.judge(0).verdicts[0].answer.clone()
}

/// 12.56 mm by the load alone, about 15.5 mm with the 370 N of the bar. The limit is 14 mm.
#[test]
fn a9_no_density_with_self_weight_to_allow_for_is_not_checked() {
    let a = answer(&bar("0", "", ("bend", "14")));
    assert!(matches!(&a, Answer::NotChecked(w) if w.contains("density")), "{a:?}");
    let a = answer(&bar("0", "", ("yield", "1")));
    assert!(matches!(&a, Answer::NotChecked(w) if w.contains("density")), "{a:?}");
}

/// The two ways out still work: a density typed, or the weight said to be in the load already.
#[test]
fn a9_with_a_density_or_without_the_weight_it_is_answered() {
    assert!(matches!(answer(&bar("0", "7850 kg/m3", ("bend", "14"))), Answer::NotChecked(_)));
    assert_eq!(answer(&bar("0", "7850 kg/m3", ("bend", "16"))), Answer::Held);
    assert_eq!(answer(&bar("1", "", ("bend", "14"))), Answer::Held);
}

/// The load alone gives 12.56 mm and a safety factor of 3.4. Past a limit already, the self-weight can only make it
/// worse, so it stays Crossed without a density. Not checked is only for what passes without the weight.
#[test]
fn a9_a_load_that_is_over_its_limit_alone_stays_crossed_without_a_density() {
    assert_eq!(answer(&bar("0", "", ("bend", "10"))), Answer::Crossed);
    assert_eq!(answer(&bar("0", "", ("yield", "5"))), Answer::Crossed);
    assert!(matches!(answer(&bar("0", "", ("bend", "14"))), Answer::NotChecked(_)));
}

/// Above yield the stress is shown as an elastic one, also when the density is missing.
#[test]
fn a9_a_stress_above_yield_is_still_called_elastic_without_a_density() {
    let j = load("5000", "0", "", ("yield", "1")).judge(0);
    let o = j.outs.iter().find(|o| o.id == "stress").unwrap();
    assert!(j.notes.shown(o).ends_with("(elastic)"), "{}", j.notes.shown(o));
}
