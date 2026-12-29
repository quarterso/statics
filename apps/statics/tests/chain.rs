//! Row 142: the thermal resistance chain, junction to case to sink to ambient. Every number is worked out by hand here, then
//! held against the sum, the sheet, and the command that a person types (`statics check FILE.check`).
//!
//! The usual sum of a data sheet of a power part (book not opened, see the sources of the sum):
//!   R_t = R_jc + R_cs + R_sa      T_j = T_a + P·R_t      T_c = T_a + P·(R_cs + R_sa)      T_s = T_a + P·R_sa
//!   n   = (T_max − T_a) / (T_j − T_a)      room = T_max − T_j      P_max = (T_max − T_a) / R_t
//! Worked example: P = 10 W, T_a = 40 °C, R_jc = 1.5, R_cs = 0.5, R_sa = 4 K/W, T_max = 125 °C.
//!   R_t = 6 K/W. T_j = 40 + 60 = 100 °C. T_c = 40 + 10·4.5 = 85 °C. T_s = 40 + 10·4 = 80 °C.
//!   n = 85 / 60 = 1.416667. room = 25 K. P_max = 85 / 6 = 14.16667 W.

use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet};
use statics::sums::{full, start, Field, Out, SUMS};

mod common;
use common::TempDir;

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "chain").expect("the sum Thermal resistance chain")
}

const GOOD: [(&str, &str); 7] = [("p", "10 W"), ("ta", "40"), ("rjc", "1.5 K/W"), ("rcs", "0.5"), ("rsa", "4"), ("tmax", "125"), ("want", "1.25")];

fn try_of(more: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    let s = sum();
    let given = |f: &str| more.iter().chain(GOOD.iter()).find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    full(s, &given, None).map(|r| r.0)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.), "Statics has {got}, by hand {want}");
}

#[test]
fn each_temperature_of_the_chain_is_the_one_worked_out_by_hand() {
    let v = try_of(&[]).unwrap();
    near(get(&v, "rtot"), 6.);
    near(get(&v, "junction"), 100.);
    near(get(&v, "case"), 85.);
    near(get(&v, "sink"), 80.);
    near(get(&v, "ratio"), 85. / 60.);
    near(get(&v, "room"), 25.);
    near(get(&v, "power"), 85. / 6.);
    // Another one, with a resistance in °C/W and a power in mW: 0.25 W, R_t = 2 + 0.5 + 40 = 42.5, T_j = 20 + 10.625 = 30.625.
    let v = try_of(&[("p", "250 mW"), ("ta", "20"), ("rjc", "2 °C/W"), ("rcs", "0.5 K/W"), ("rsa", "40 K/W"), ("tmax", "150")]).unwrap();
    near(get(&v, "junction"), 30.625);
    near(get(&v, "ratio"), 130. / 10.625);
}

#[test]
fn a_blank_or_a_zero_resistance_is_never_an_ideal_one() {
    for id in ["rjc", "rcs", "rsa"] {
        let blank = try_of(&[(id, "")]).unwrap_err();
        assert!(blank.contains("A number is needed"), "{id}: {blank}");
        for zero in ["0", "0 K/W", "-1", "-0.5 K/W"] {
            let e = try_of(&[(id, zero)]).unwrap_err();
            assert!(e.contains("more than 0") && e.contains("A blank is not 0"), "{id} {zero}: {e}");
        }
        // The wrong kind of thing, and what is not a number at all.
        assert!(try_of(&[(id, "5 W")]).unwrap_err().contains("thermal resistance"));
        for bad in ["nan", "inf", "abc", "1,5,5"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad}");
        }
    }
    // Power, ambient and the limit of the part have no stand-in value either.
    for id in ["p", "ta", "tmax"] {
        assert!(try_of(&[(id, "")]).is_err(), "{id} blank");
    }
    assert!(try_of(&[("p", "0")]).unwrap_err().contains("greater than 0"));
    assert!(try_of(&[("p", "-3 W")]).unwrap_err().contains("greater than 0"));
}

#[test]
fn a_limit_that_the_air_already_exceeds_and_odd_temperatures_are_refused() {
    assert!(try_of(&[("tmax", "40")]).unwrap_err().contains("not above the air"));
    assert!(try_of(&[("tmax", "30")]).unwrap_err().contains("not above the air"));
    assert!(try_of(&[("ta", "-300")]).unwrap_err().contains("-273.15"));
    for bad in ["104 °F", "300 K", "20 k"] {
        assert!(try_of(&[("ta", bad)]).unwrap_err().contains("°C"), "{bad}");
    }
    // Far too much: the answer is not a number, and the sum says so.
    assert!(try_of(&[("p", "1e308 W"), ("rsa", "10")]).unwrap_err().contains("no valid result"));
}

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("chain");
    for (k, v) in [("p", "10 W"), ("ta", "40"), ("rjc", "1.5 K/W"), ("rcs", "0.5 K/W"), ("rsa", "4 K/W"), ("tmax", "125")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Regulator".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const N: &str = "Allowed temperature rise / actual rise";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // n = 1.416667: 1.2 holds with 0.216667 to spare, 1.5 fails by 0.083333.
    let v = first(&sheet(&[], &[("ratio", "1.2")]), N);
    assert_eq!(v.answer, Answer::Held);
    assert!((v.margin().unwrap().amount - (85. / 60. - 1.2)).abs() < 1e-9);
    let v = first(&sheet(&[], &[("ratio", "1.5")]), N);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (85. / 60. - 1.5)).abs() < 1e-9);
    // The temperatures: T_j = 100 °C against at most 110 holds and against at most 95 does not. The case is 85 and the sink 80.
    assert_eq!(first(&sheet(&[], &[("junction", "110 °C")]), "Junction temperature").answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("junction", "95")]), "Junction temperature").answer, Answer::Crossed);
    assert_eq!(first(&sheet(&[], &[("case", "90")]), "Case temperature").answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("sink", "79")]), "Sink temperature").answer, Answer::Crossed);
    // T_max = 88 gives n = 48 / 60 = 0.8: the part is calculated to be over its limit, and a limit of 0.5 allows it. Not checked.
    assert!(matches!(first(&sheet(&[("tmax", "88")], &[("ratio", "0.5")]), N).answer, Answer::NotChecked(w) if w.contains("below 1")));
    assert_eq!(first(&sheet(&[("tmax", "88")], &[("ratio", "1.1")]), N).answer, Answer::Crossed);
    // Exactly on the limit: T_max = 100 gives n = 60 / 60 = 1, and a limit of 1 is too close to call.
    let v = first(&sheet(&[("tmax", "100")], &[("ratio", "1")]), N);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("Too close")), "{:?}", v.answer);
    // A box that is blank, a resistance of 0: nothing is passed, whatever the limit.
    for (id, bad) in [("rjc", ""), ("rcs", "0"), ("rsa", ""), ("p", ""), ("tmax", "")] {
        let s = sheet(&[(id, bad)], &[("ratio", "1.1"), ("junction", "200")]);
        assert!(s.judge(0).verdicts.iter().take(2).all(|v| matches!(v.answer, Answer::NotChecked(_))), "{id}");
        assert!(s.judge(0).outs.is_empty(), "{id}");
    }
    assert!(matches!(first(&sheet(&[], &[]), "Thermal resistance chain").answer, Answer::NotChecked(w) if w.contains("No limit")));
}

#[test]
fn what_can_break_first_stays_open_until_a_person_closes_it() {
    let s = sheet(&[], &[("ratio", "1.2")]);
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    for n in ["Heating up: a pulse or a power that changes", "Resistance of the sink at this air flow and power", "Heat that leaves another way, and other heat sources"] {
        assert!(names.contains(&n.to_string()), "{n} is not in {names:?}");
    }
    assert!(s.report(&Now::None, None).result().contains("Not checked"));
    let mut s = sheet(&[("change", "1")], &[("ratio", "1.2")]);
    for (id, w) in [("time", "Test report TR-12, 10 W for an hour"), ("sink", "Data sheet HS-41, figure 3, at 10 W"), ("path", "Thermal model TM-7, page 2")] {
        s.checks[0].seen.insert(id, w.into());
    }
    assert!(s.report(&Now::None, None).result().contains("PASS"), "{}", s.report(&Now::None, None).result());
}

fn check(text: &str, t: &TempDir) -> (Option<i32>, String) {
    let f = t.write("chain.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

/// From the file of the sheet to the words that a person reads and the exit code, through the command.
#[test]
fn the_command_reads_a_sheet_of_the_chain_and_says_pass_fail_or_not_checked() {
    let t = TempDir::new("chain-cli");
    let closed = |limits: &[(&'static str, &str)]| {
        let mut s = sheet(&[("change", "1")], limits);
        for (id, w) in [("time", "Test report TR-12, 10 W for an hour"), ("sink", "Data sheet HS-41, figure 3, at 10 W"), ("path", "Thermal model TM-7, page 2")] {
            s.checks[0].seen.insert(id, w.into());
        }
        s.to_text()
    };
    // What a person closed with a document is their word, and the sheet is never green by it: exit 5, with both limits passed.
    let (code, text) = check(&closed(&[("ratio", "1.2"), ("junction", "110")]), &t);
    assert!(code == Some(5) && text.matches("[pass]").count() == 2 && text.contains("allowed temperature rise / actual rise"), "{code:?} {text}");
    let (code, text) = check(&closed(&[("ratio", "1.5")]), &t);
    assert!(code == Some(3) && text.contains("[fail]"), "{code:?} {text}");
    // The points are open: exit 5.
    let (code, text) = check(&sheet(&[], &[("ratio", "1.2")]).to_text(), &t);
    assert!(code == Some(5) && text.contains("[not checked]"), "{code:?} {text}");
    // A resistance that was left blank: not a pass, whatever the rest says.
    let (code, text) = check(&closed(&[("ratio", "1.2")]).replace("[rcs] = 0.5 K/W", "[rcs] ="), &t);
    assert!(code != Some(0) && !text.contains("[pass]"), "{code:?} {text}");
    // The file keeps what was typed.
    let again = Sheet::read(sheet(&[], &[("ratio", "1.2")]).to_text().as_bytes()).unwrap();
    assert_eq!(again.checks[0].given.get("rcs").map(String::as_str), Some("0.5 K/W"));
}
