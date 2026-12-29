//! Row 145: heating and cooling of a lump over time. Every number is worked out by hand here, then held against the sum, the sheet and
//! the command that a person types (`statics check FILE.check`). The usual lumped-capacitance sum (Incropera, ch. 5; book not opened).
//!   C = m·c    τ = C / (h·A)    T_end = T_air + P / (h·A)    T(t) = T_end + (T_0 − T_end)·e^(−t/τ)    t = τ·ln((T_0 − T_end) / (T_lim − T_end))
//!   Bi = h·(V / A) / k, one temperature for the body when Bi <= 0.1.
//! Example: 0.5 kg of steel (490 J/kg·K), h = 25 W/m²·K, A = 0.05 m², from 80 °C in air of 20 °C, no heat in, for 600 s, held against 40 °C,
//!   k = 45 W/m·K, V = 6.4e-5 m³.
//!   C = 245 J/K. h·A = 1.25 W/K. τ = 196 s. T_end = 20 °C. e^(−600/196) = 0.046830. T(600) = 20 + 60·0.046830 = 22.810 °C.
//!   Time to 40 °C: 196·ln(60 / 20) = 196·1.098612 = 215.33 s. Bi = 25·6.4e-5 / (0.05·45) = 7.111e-4.
//! The same body from 20 °C with 10 W put in: T_end = 20 + 10 / 1.25 = 28 °C. T(600) = 28 − 8·0.046830 = 27.625 °C. Time to 25 °C:
//!   196·ln(8 / 3) = 192.24 s.

use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{full, start, Field, Notes, Out, SUMS};

mod common;
use common::TempDir;

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "cool").expect("the sum Heating and cooling of a lump")
}

fn try_full(more: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = sum();
    let given = |f: &str| more.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    full(s, &given, None)
}

fn try_of(more: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    try_full(more).map(|r| r.0)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.), "Statics has {got}, by hand {want}");
}

#[test]
fn the_time_constant_the_temperature_at_a_time_and_the_time_to_the_limit_are_the_ones_worked_out_by_hand() {
    let v = try_of(&[]).unwrap();
    near(get(&v, "cap"), 245.);
    near(get(&v, "tau"), 196.);
    near(get(&v, "end"), 20.);
    let x = (-600f64 / 196.).exp();
    assert!((x - 0.046830).abs() < 1e-6);
    near(get(&v, "temp"), 20. + 60. * x);
    assert!((get(&v, "temp") - 22.810).abs() < 1e-3);
    near(get(&v, "down"), 196. * 3f64.ln());
    assert!((get(&v, "down") - 215.33).abs() < 0.01);
    near(get(&v, "bi"), 25. * 6.4e-5 / (0.05 * 45.));
    assert!(v.iter().all(|o| o.id != "up"), "it cools, it does not warm");
}

#[test]
fn heat_put_in_gives_a_higher_end_temperature_and_a_time_to_warm_up() {
    let v = try_of(&[("p", "10 W"), ("t0", "20"), ("tlim", "25")]).unwrap();
    near(get(&v, "end"), 28.);
    near(get(&v, "temp"), 28. - 8. * (-600f64 / 196.).exp());
    near(get(&v, "up"), 196. * (8f64 / 3.).ln());
    assert!((get(&v, "up") - 192.24).abs() < 0.01);
    assert!(v.iter().all(|o| o.id != "down"));
    // The same in other units: 0.5 kg is 500 g, 10 minutes is 600 s, 0.05 m² is 500 cm².
    let w = try_of(&[("m", "500 g"), ("t", "10 min"), ("a", "500 cm²"), ("p", "10 W"), ("t0", "20"), ("tlim", "25")]).unwrap();
    near(get(&w, "temp"), get(&v, "temp"));
}

#[test]
fn a_limit_that_is_never_reached_is_said_and_gives_no_time() {
    for (limit, start_t, p) in [("15", "20", "10 W"), ("30", "20", "10 W"), ("28", "20", "10 W"), ("10", "80", "0"), ("20", "80", "0"), ("90", "80", "0")] {
        let (outs, notes) = try_full(&[("tlim", limit), ("t0", start_t), ("p", p)]).unwrap();
        assert!(outs.iter().all(|o| o.id != "up" && o.id != "down"), "{limit} {start_t}: {:?}", outs.iter().map(|o| o.id).collect::<Vec<_>>());
        assert!(notes.stop("up").is_some() && notes.stop("down").is_some(), "{limit} {start_t}");
    }
    // A body that starts at its steady temperature does not change.
    let (_, notes) = try_full(&[("t0", "20"), ("tair", "20"), ("tlim", "30")]).unwrap();
    assert!(notes.stop("up").unwrap().contains("does not change"));
    // At the limit already: no time at all.
    near(get(&try_of(&[("tlim", "80")]).unwrap(), "down"), 0.);
}

#[test]
fn the_biot_number_of_a_tenth_holds_exactly_over_it_stops_everything_and_without_its_inputs_it_stays_open() {
    // Bi = 25 · 6.4e-5 / (0.05 · k): k = 0.32 gives 0.1, which holds. k = 0.2 gives 0.16: not valid.
    let (outs, notes) = try_full(&[("cond", "0.32")]).unwrap();
    near(get(&outs, "bi"), 0.1);
    assert!(notes.stop("temp").is_none() && notes.stops.is_empty());
    let (_, notes) = try_full(&[("cond", "0.2")]).unwrap();
    assert!(notes.stop("temp").unwrap().contains("Biot number is 0.16") && notes.stop("end").is_some() && notes.stop("down").is_some());
    // No conductivity or no volume: not worked out, and the point is open.
    for (id, blank) in [("cond", ""), ("vol", "")] {
        let (outs, notes) = try_full(&[(id, blank)]).unwrap();
        assert!(outs.iter().all(|o| o.id != "bi") && notes.missed.iter().any(|m| m.id == "inside"), "{id}");
    }
    let (outs, notes) = try_full(&[]).unwrap();
    assert!(outs.iter().any(|o| o.id == "bi") && notes.missed.iter().all(|m| m.id != "inside"));
    // One of the two typed wrongly is refused and not left out.
    assert!(try_of(&[("cond", "abc")]).is_err() && try_of(&[("vol", "5 N")]).is_err() && try_of(&[("cond", "0")]).is_err());
}

#[test]
fn a_blank_or_a_zero_is_never_a_stand_in_and_temperatures_are_read_in_celsius_only() {
    for id in ["m", "c", "h", "a", "t0", "tair", "p", "t", "tlim"] {
        for blank in ["", "abc", "5 parsecs"] {
            assert!(try_of(&[(id, blank)]).is_err(), "{id} {blank}");
        }
    }
    for id in ["m", "c", "h", "a", "t"] {
        for zero in ["0", "-1"] {
            assert!(try_of(&[(id, zero)]).unwrap_err().contains("greater than 0"), "{id} {zero}");
        }
    }
    assert!(try_of(&[("p", "-5 W")]).unwrap_err().contains("less than 0"));
    for bad in ["176 °F", "353 K"] {
        assert!(try_of(&[("t0", bad)]).unwrap_err().contains("°C"), "{bad}");
    }
    assert!(try_of(&[("tair", "-300")]).unwrap_err().contains("-273.15"));
    assert!(try_of(&[("m", "1e308 kg"), ("c", "1e308")]).is_err());
}

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("cool");
    for (k, v) in [("m", "0.5 kg"), ("c", "490"), ("h", "25 W/m²·K"), ("a", "0.05 m²"), ("t0", "80"), ("tair", "20"), ("p", "0 W"), ("t", "600 s"), ("tlim", "40"), ("cond", "45 W/m·K"), ("vol", "6.4e-5 m³")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Cooling".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const TEMP: &str = "Temperature at the time";
const DOWN: &str = "Time until it cools down to the limit";
const UP: &str = "Time until it warms up to the limit";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // T(600) = 22.81 °C: at most 30 holds, at most 20 does not.
    assert_eq!(first(&sheet(&[], &[("temp", "30")]), TEMP).answer, Answer::Held);
    let v = first(&sheet(&[], &[("temp", "20")]), TEMP);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (20. - 22.8098190111)).abs() < 1e-6);
    // 215.3 s to 40 °C: at most 300 s holds, at most 200 s does not.
    assert_eq!(first(&sheet(&[], &[("down", "300 s")]), DOWN).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("down", "200")]), DOWN).answer, Answer::Crossed);
    // Heating: 192.2 s to 25 °C, and at least 150 s holds, 250 s does not.
    let heat = [("p", "10 W"), ("t0", "20"), ("tlim", "25")];
    assert_eq!(first(&sheet(&heat, &[("up", "150")]), UP).answer, Answer::Held);
    assert_eq!(first(&sheet(&heat, &[("up", "250")]), UP).answer, Answer::Crossed);
    // A limit on the time it warms, where it cools: not worked out, and not a pass.
    assert!(matches!(first(&sheet(&[], &[("up", "150")]), UP).answer, Answer::NotChecked(w) if w.contains("other way")));
    // A limit that is never reached.
    assert!(matches!(first(&sheet(&[("tlim", "10")], &[("down", "300")]), DOWN).answer, Answer::NotChecked(w) if w.contains("never gets there")));
    // Over a Biot number of 0.1 nothing holds, and a blank box passes nothing.
    assert!(matches!(first(&sheet(&[("cond", "0.2")], &[("temp", "30")]), TEMP).answer, Answer::NotChecked(w) if w.contains("Biot number")));
    for id in ["m", "c", "h", "a", "t0", "tair", "p", "t", "tlim"] {
        let s = sheet(&[(id, "")], &[("temp", "30"), ("end", "30")]);
        assert!(s.judge(0).verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))) && s.judge(0).outs.is_empty(), "{id}");
    }
    // Exactly at the limit: 22.8098 against 22.8098 is too close to call.
    assert!(matches!(first(&sheet(&[], &[("temp", "22.81")]), TEMP).answer, Answer::NotChecked(w) if w.contains("Too close")));
}

#[test]
fn what_stays_open_is_the_film_the_biot_number_without_its_boxes_and_the_other_heat() {
    let names = |s: &Sheet| s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect::<Vec<_>>();
    let a = names(&sheet(&[], &[("temp", "30")]));
    for n in ["Heat transfer coefficient at these conditions", "Heat that leaves another way, a power that changes"] {
        assert!(a.contains(&n.to_string()), "{n} is not in {a:?}");
    }
    assert!(!a.contains(&"Temperature differences inside the body (Biot number)".to_string()), "Bi was worked out and holds");
    let b = names(&sheet(&[("cond", "")], &[("temp", "30")]));
    assert!(b.contains(&"Temperature differences inside the body (Biot number)".to_string()), "{b:?}");
}

fn check(text: &str, t: &TempDir) -> (Option<i32>, String) {
    let f = t.write("cool.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn the_command_reads_a_sheet_of_the_body_and_says_pass_fail_or_not_checked() {
    let t = TempDir::new("cool-cli");
    let closed = |given: &[(&'static str, &str)], limits: &[(&'static str, &str)]| {
        let mut s = sheet(given, limits);
        for id in ["film", "other"] {
            s.checks[0].seen.insert(id, "Test report TR-3, a 0.5 kg block in still air".into());
        }
        s.to_text()
    };
    // The points are closed by a document, which is a person's word: exit 5 with a pass, 3 with a fail.
    let (code, text) = check(&closed(&[], &[("temp", "30"), ("down", "300")]), &t);
    assert!(code == Some(5) && text.matches("[pass]").count() == 2 && text.contains("temperature at the time"), "{code:?} {text}");
    let (code, text) = check(&closed(&[], &[("down", "200")]), &t);
    assert!(code == Some(3) && text.contains("[fail]"), "{code:?} {text}");
    // Points that are open: not checked.
    let (code, text) = check(&sheet(&[], &[("temp", "30")]).to_text(), &t);
    assert!(code == Some(5) && text.contains("[not checked]"), "{code:?} {text}");
    // A box that was left blank passes nothing.
    let (code, text) = check(&closed(&[], &[("temp", "30")]).replace("[c] = 490", "[c] ="), &t);
    assert!(code != Some(0) && !text.contains("[pass]"), "{code:?} {text}");
    let again = Sheet::read(sheet(&[], &[("temp", "30")]).to_text().as_bytes()).unwrap();
    assert_eq!(again.checks[0].given.get("tlim").map(String::as_str), Some("40 °C"));
}
