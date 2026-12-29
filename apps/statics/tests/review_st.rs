//! Review of Stress at a point and Fillet weld on the sheet (6d52c9cd). Each test states what the sheet should do and fails today.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};

fn sheet(id: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(id);
    for (k, v) in given {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Bracket".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn answer(s: &Sheet, what: &str) -> Answer {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\"")).answer
}

const STRESS: [(&str, &str); 4] = [("sx", "300"), ("sy", "0"), ("txy", "0"), ("t", "10")];

/// Control: 300 MPa on S235 gives n = 0.783 by von Mises. A limit of 0.5 on the von Mises factor is Not checked
/// ("below 1 ... the limit that was set allows it"). This one passes today.
#[test]
fn control_von_mises_factor_below_one_is_not_a_pass() {
    let s = sheet("stress", &STRESS, &[("yield", "0.5")]);
    assert!(matches!(answer(&s, "Safety factor, yield (von Mises)"), Answer::NotChecked(_)));
}

/// The same point by maximum shear: n = 235/300 = 0.783, the part yields, yet a limit of 0.5 is a PASS because "tresca" is
/// missing from the below-1 list in sheet.rs.
#[test]
fn tresca_factor_below_one_is_not_a_pass() {
    let s = sheet("stress", &STRESS, &[("tresca", "0.5")]);
    let a = answer(&s, "Safety factor, yield (maximum shear, Tresca)");
    assert_ne!(a, Answer::Held, "a yielding point passed by Tresca");
}

/// A 3 mm leg on a 20 mm plate: the least leg by AWS D1.1 (Shigley table 9-6) is 1/4 in = 6.35 mm, n = 0.47. A limit of 0.4
/// passes an undersized weld; "size" is not in the below-1 list either.
#[test]
fn weld_leg_below_the_least_size_is_not_a_pass() {
    let given = [("h", "3"), ("d", "80"), ("b", "60"), ("f", "2000"), ("a", "10"), ("plate", "20"), ("su", "482")];
    let s = sheet("weld", &given, &[("size", "0.4")]);
    assert_ne!(answer(&s, "Weld leg against the least size"), Answer::Held, "an undersized weld leg passed");
}
