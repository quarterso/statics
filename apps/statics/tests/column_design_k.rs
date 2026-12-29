//! A column is designed with the effective length of the AISC Commentary, and not with the one of theory. The table was read in
//! Hooper, "Design of Beam-Columns", AISC Engineering Journal, April 1967, page 43, figure 6 (table C1.8.2 of the
//! Commentary): ej.aisc.org/index.php/engj/article/download/72/71. Theory 0.5, 0.7, 1.0, 2.0; to design with 0.65, 0.80, 1.0, 2.10.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet};
use statics::sums::{full, put_in, start, Notes, Out, SUMS};

/// The choice, its words, the K of the table to design with, and the K of theory.
const TABLE: [(&str, &str, f64, f64); 4] = [("0", "Pinned-pinned", 1., 1.), ("1", "Fixed-free", 2.1, 2.), ("2", "Fixed-pinned", 0.8, 0.7), ("3", "Fixed-fixed", 0.65, 0.5)];

/// A round bar of S235, 20 mm.
fn bar(ends: &str, l: &str) -> (Vec<Out>, Notes) {
    let s = SUMS.iter().find(|s| s.id == "column").unwrap();
    let given = [("ends", ends), ("l", l), ("f", "500 N"), ("section", "1"), ("d", "20 mm"), ("material", "3")];
    full(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()), None).unwrap()
}

fn get<'a>(v: &'a [Out], id: &str) -> &'a Out {
    v.iter().find(|o| o.id == id).unwrap()
}

#[track_caller]
fn near(ours: f64, want: f64, part: f64) {
    assert!((ours - want).abs() <= want.abs() * part, "{ours} and not {want}");
}

/// By hand: I = π·20⁴/64 = 7853.98 mm⁴ and π²·E·I = 9.8696·210 000·7853.98 = 1.627 83e10 N·mm². Over (2 m)² that is 4069.6 N
/// with K = 1. Over 2.1², 0.8² and 0.65² it is 922.8, 6358.7 and 9632.1 N.
#[test]
fn each_end_condition_has_the_load_of_its_design_factor() {
    for ((ends, words, k, _), want) in TABLE.into_iter().zip([4069.6, 922.8, 6358.7, 9632.1]) {
        let (v, notes) = bar(ends, "2 m");
        assert_eq!(notes.marks.iter().find(|m| m.sign == "K").unwrap().value, k, "{words}");
        near(get(&v, "load").value, want, 1e-4);
        near(get(&v, "slender").value, k * 2000. / 5., 1e-9);
        // The factor stands in the line that a person checks by hand.
        let line = put_in(get(&v, "slender").how, &notes.marks);
        assert!(line.starts_with(&format!("{} · ", quarter_units::number(k))), "{words}: {line}");
    }
}

/// Long by Euler, short by Johnson: the design factor never gives more than the one of theory. Steel S235: E 210 GPa, S 225 MPa at 20 mm.
#[test]
fn no_end_condition_holds_more_than_theory_says() {
    let (e, s, r, a) = (210e9_f64, 225e6_f64, 0.005_f64, std::f64::consts::PI * 1e-4);
    let pi2 = std::f64::consts::PI.powi(2);
    for l in [0.05, 0.3, 0.6, 1., 2., 5.] {
        for (ends, words, _, theory) in TABLE {
            let slender = theory * l / r;
            let holds = a * if slender > (2. * pi2 * e / s).sqrt() { pi2 * e / slender.powi(2) } else { s - s * s * slender.powi(2) / (4. * pi2 * e) };
            let ours = get(&bar(ends, &format!("{l} m")).0, "load").value;
            assert!(ours <= holds * (1. + 1e-9), "{words}, {l} m: {ours} N is more than the {holds} N of theory");
            assert!(ends == "0" || ours < holds, "{words}, {l} m: still the load of theory");
        }
    }
}

#[test]
fn the_factor_of_theory_is_only_named() {
    for (ends, words, k, theory) in TABLE {
        let said = bar(ends, "2 m").1.said.join(" ");
        if ends == "0" {
            assert!(!said.contains("K = "), "{said}");
        } else {
            assert!(said.contains(&format!("K = {k} ")) && said.contains(&format!("theoretical {theory} is not used")), "{words}: {said}");
        }
    }
}

/// The verdict of a sheet moves with it. Fixed at both ends, 2 m, 9632 N against 2 kN: 4.82 before the bow is taken off. Theory
/// has 8.14, and a limit of 6 passed with it.
#[test]
fn a_sheet_that_passed_only_by_theory_fails_now() {
    let answer = |ends: &str, limit: &str| {
        let mut c = Check::new("column");
        for (k, v) in [("ends", ends), ("section", "1"), ("d", "20"), ("l", "2000"), ("f", "2000")] {
            c.given.insert(k, v.into());
        }
        c.limits.insert("buckle", limit.into());
        let s = Sheet { made: Made::known(1), checks: vec![c], ..Sheet::default() };
        let page = quarter_report::page::page(&s.report(&Now::None, None));
        assert!(page.contains("is the design value of the AISC Commentary"), "{page}");
        s.judge(0).verdicts[0].clone()
    };
    let v = answer("3", "6");
    assert_eq!(v.answer, Answer::Crossed, "{v:?}");
    near(v.value.unwrap(), 4.816, 1e-3);
    assert_eq!(answer("3", "3").answer, Answer::Held);
    // Between the straight column and the one with its bow nothing is called.
    assert!(matches!(answer("3", "4.7").answer, Answer::NotChecked(_)));
}
