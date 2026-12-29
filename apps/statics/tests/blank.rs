//! Not checked is never a pass. A sheet of several calculations where one has a blank or unreadable value, or no limit,
//! could not run: that one is Not checked and named, and the whole sheet never says that all passed.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet};

fn beam(name: &str, f: &str) -> Check {
    let mut c = Check::new("beam");
    c.name = name.into();
    [("how", "0"), ("l", "200"), ("f", f), ("section", "0"), ("b", "20"), ("h", "10")].iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert("yield", "2".into());
    c
}

fn sheet(checks: Vec<Check>) -> Sheet {
    Sheet { title: "Bracket".into(), made: Made::known(0), checks, ..Sheet::default() }
}

#[test]
fn a_calculation_that_could_not_run_is_never_a_pass() {
    let good = sheet(vec![beam("Left arm", "50")]);
    let r = good.report(&Now::None, None);
    assert_eq!(r.verdicts[0].answer, Answer::Held, "{:?}", r.verdicts);
    for blank in ["", "abc", "  "] {
        let s = sheet(vec![beam("Left arm", "50"), beam("Right arm", blank)]);
        let j = s.judge(1);
        assert!(j.verdicts.iter().all(|v| v.answer != Answer::Held), "{blank:?}: {:?}", j.verdicts);
        let r = s.report(&Now::None, None);
        assert_eq!(r.exit_code(), 5, "{blank:?}");
        let head = s.headline(&r);
        assert!(head.starts_with("Not everything was checked") && !head.contains("All "), "{blank:?}: {head}");
        assert!(r.verdicts.iter().any(|v| v.place.iter().any(|p| p.contains("Right arm")) && matches!(v.answer, Answer::NotChecked(_))), "{blank:?}: the calculation is named: {:?}", r.verdicts);
    }
    // A limit left blank is no limit: that calculation is Not checked, and the sheet too.
    let mut c = beam("Right arm", "50");
    c.limits.insert("yield", String::new());
    let s = sheet(vec![beam("Left arm", "50"), c]);
    assert_eq!(s.report(&Now::None, None).exit_code(), 5);
}
