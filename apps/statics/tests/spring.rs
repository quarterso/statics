//! A coil spring on the check sheet. The examples are those of Shigley, Mechanical Engineering Design, chapter 10, as the notes
//! of the University of Anbar print them: uoanbar.edu.iq/eStoreImages/Bank/3260.pdf, pages 14, 15 and 20. They take the
//! factor of Bergsträsser for the stress and Statics takes the one of Wahl, and the notes say that the two are less than 1 % apart.

use quarter_report::limits::{Answer, Verdict};
use statics::sheet::{bounds, Check, Now, Sheet};
use statics::sums::{full, start, Notes, Out, SUMS};

const IN: f64 = 0.0254;
const LBF: f64 = 4.448_221_615_260_5;
const KSI: f64 = 1000. * LBF / IN / IN;

fn work(given: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = SUMS.iter().find(|s| s.id == "spring").unwrap();
    full(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()), None)
}

#[track_caller]
fn near(v: &[Out], id: &str, want: f64, off: f64) {
    let o = v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value;
    println!("{id}: {o} against {want}, {:+.3} %", (o / want - 1.) * 100.);
    assert!((o - want).abs() <= off, "{id}: {o} and not {want}");
}

/// 1 mm wire, 8 mm coils, 8 active ones, G 80 GPa: k = 80 000·1 / (8·512·8) = 2.441 406 N/mm, C = 8.
fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("spring");
    for (k, v) in [("d", "1"), ("dm", "8"), ("n", "8"), ("g", "80")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { checks: vec![c], ..Sheet::default() }
}

fn first(given: &[(&'static str, &str)], limit: (&'static str, &str)) -> Verdict {
    sheet(given, &[limit]).judge(0).verdicts[0].clone()
}

#[track_caller]
fn not(v: &Verdict, why: &str) {
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{v:?} does not say \"{why}\"");
}

/// Example 7-1 of the notes: no. 16 music wire, 0.037 in, 0.4 in mean, 12.5 turns of which 10.5 are active, closed ends, G 11.85 Mpsi,
/// S_ut 324 kpsi. Printed: allowed 146 kpsi, 6.46 lbf to reach it, 4.13 lbf/in, 1.56 in, 0.5 in when solid.
#[test]
fn a_music_wire_spring_as_it_is_printed() {
    let (v, _) = work(&[("d", "0.037 in"), ("dm", "0.4 in"), ("n", "10.5"), ("coils", "0"), ("g", "11850 ksi"), ("f", "6.46 lbf"), ("su", "324 ksi"), ("share", "0.45")]).unwrap();
    near(&v, "stiff", 4.13 * LBF / IN, 0.005 * LBF / IN);
    near(&v, "move", 1.56 * IN, 0.005 * IN);
    near(&v, "shortest", 0.5 * IN, 0.005 * IN);
    near(&v, "allow", 146. * KSI, 0.5 * KSI);
    near(&v, "ratio", 10.8, 0.05);
    // At that load the stress is the allowed one, so the factor is 1, and up to 1 % less by Wahl.
    near(&v, "strength", 1., 0.0101);
}

/// The indexing fixture, page 20 of the notes: 0.051 in wire, 0.429 in mean, 11.5 turns, plain ends, 1.75 in free. Printed: 11.0 lbf/in, solid at
/// 0.638 in, 12.2 lbf and 116 850 psi there, and a factor of 1.19 with S_sy = 139.3 kpsi.
#[test]
fn a_spring_pressed_flat_as_it_is_printed() {
    let (v, notes) = work(&[("d", "0.051 in"), ("dm", "0.429 in"), ("n", "11.5"), ("coils", "2"), ("g", "11850 ksi"), ("by", "1"), ("x", "1.112 in"), ("free", "1.75 in"), ("su", "309.5556 ksi"), ("share", "0.45")]).unwrap();
    near(&v, "stiff", 11.0 * LBF / IN, 0.05 * LBF / IN);
    near(&v, "shortest", 0.638 * IN, 0.0006 * IN);
    near(&v, "allow", 139.3 * KSI, 0.05 * KSI);
    // The book goes on with 11.0 for 11.04 lbf/in, and with the other factor.
    near(&v, "force", 12.2 * LBF, 12.2 * LBF * 0.007);
    near(&v, "stress", 116.85 * KSI, 116.85 * KSI * 0.017);
    near(&v, "strength", 1.19, 1.19 * 0.017);
    near(&v, "solid", 0.0005 * IN, 1e-6 * IN);
    assert!(notes.stops.is_empty(), "{:?}", notes.stops);
}

/// Three kinds of ends, by table 7-1 of the notes: closed (N + 3)·d, closed and ground (N + 2)·d, plain (N + 1)·d.
#[test]
fn the_ends_make_the_solid_length() {
    for (coils, mm) in [("0", 11.), ("1", 10.), ("2", 9.)] {
        near(&work(&[("coils", coils)]).unwrap().0, "shortest", mm * 1e-3, 1e-12);
    }
}

#[test]
fn an_index_under_4_is_not_checked_and_one_over_12_gets_a_note() {
    let wire = |dm: &'static str| [("dm", dm), ("f", "1"), ("su", "2000"), ("share", "0.45"), ("free", "400")];
    let at = |dm: &'static str| [first(&wire(dm), ("strength", "1.2")), first(&wire(dm), ("solid", "1")), first(&wire(dm), ("move", "300"))];
    for dm in ["3", "3.99"] {
        at(dm).iter().for_each(|v| not(v, "Under 4 the wire is hard to wind"));
    }
    let tangles = |dm: &'static str| sheet(&wire(dm), &[]).judge(0).notes.said.iter().any(|s| s.contains("tend to tangle"));
    for dm in ["4", "8", "12"] {
        at(dm).iter().for_each(|v| assert_eq!(v.answer, Answer::Held, "{dm}: {v:?}"));
        assert!(!tangles(dm), "{dm}");
    }
    assert!(tangles("13") && at("13").iter().all(|v| v.answer == Answer::Held));
    // One that closes solid fails by that all the same.
    assert_eq!(first(&[("dm", "3"), ("by", "1"), ("x", "10"), ("free", "20")], ("solid", "0.5")).answer, Answer::Crossed);
}

/// 20 mm free, 11 mm when its coils touch, so it can move 9 mm.
#[test]
fn a_spring_that_closes_before_its_deflection_fails_by_millimetres() {
    let moved = |x: &'static str| [("by", "1"), ("x", x), ("free", "20"), ("su", "2000"), ("share", "0.45")];
    let v = first(&moved("10"), ("solid", "0.5"));
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.value.unwrap() + 1.).abs() < 1e-9 && (v.margin().unwrap().amount + 1.5).abs() < 1e-9, "{v:?}");
    not(&first(&moved("10"), ("strength", "1")), "The coils touch after 9 mm");
    let v = first(&moved("5"), ("solid", "0.5"));
    assert!(v.answer == Answer::Held && (v.value.unwrap() - 4.).abs() < 1e-9, "{v:?}");
    // Ground ends give one wire more: 10 mm, and nothing left.
    let ground = [&moved("10")[..], &[("coils", "1")]].concat();
    let j = sheet(&ground, &[("solid", "0.5")]).judge(0);
    assert!(j.verdicts[0].answer == Answer::Crossed && j.notes.stops.is_empty(), "{j:?}");
    // By its load: 25 N move it 10.24 mm.
    let v = first(&[("by", "0"), ("f", "25"), ("free", "20")], ("solid", "0.5"));
    assert!(v.answer == Answer::Crossed && (v.value.unwrap() + 1.24).abs() < 1e-6, "{v:?}");
    // 8 mm of 9 leave 12.5 % and not the 15 % that the source advises. 7 mm leave 28.6 %.
    let said = |x: &'static str| sheet(&moved(x), &[]).judge(0).notes.said.join(" ");
    assert!(said("8").contains("12.5 % more") && !said("7").contains("At least 15 %"), "{}", said("8"));
}

/// 10 N move it 4.096 mm, and the shear that the rate leaves away 1 / (2·8²) of that more: 0.032 mm. Of 9 mm are left 4.904, or 4.872.
#[test]
fn what_the_rate_leaves_away_counts_against_the_limit() {
    let g = [("by", "0"), ("f", "10"), ("free", "20")];
    assert_eq!(first(&g, ("solid", "4.85")).answer, Answer::Held);
    not(&first(&g, ("solid", "4.89")), "direct shear");
    assert_eq!(first(&g, ("solid", "5")).answer, Answer::Crossed);
    assert_eq!(first(&g, ("move", "4.15")).answer, Answer::Held);
    not(&first(&g, ("move", "4.12")), "direct shear");
    assert_eq!(first(&g, ("move", "4")).answer, Answer::Crossed);
}

/// τ = 8·10·8 / π·(31/28 + 0.615/8) = 241.2 MPa. Of 2000 MPa 0.45 are allowed: 900 / 241.2 = 3.731.
#[test]
fn the_stress_is_held_against_the_strength_that_was_typed() {
    let g = |su: &'static str, share: &'static str| [("f", "10"), ("su", su), ("share", share)];
    let v = first(&g("2000", "0.45"), ("strength", "3"));
    assert!(v.answer == Answer::Held && (v.value.unwrap() - 3.731).abs() < 1e-3, "{v:?}");
    assert_eq!(first(&g("2000", "0.45"), ("strength", "4")).answer, Answer::Crossed);
    assert_eq!(first(&g("2000", "45 %"), ("strength", "3")).answer, Answer::Held);
    // Without a strength, or without its part, there is no answer, and the sheet says so also when nobody asked.
    not(&first(&g("", "0.45"), ("strength", "1")), "Enter the tensile strength of the wire");
    not(&first(&g("2000", ""), ("strength", "1")), "Enter the tensile strength of the wire");
    assert!(sheet(&g("", ""), &[]).judge(0).notes.said.iter().any(|s| s.contains("not held against anything")));
    // More than the table has, and a strength that is no strength of a wire.
    assert_eq!(first(&g("2000", "0.5"), ("strength", "3")).answer, Answer::Held);
    not(&first(&g("2000", "0.56"), ("strength", "1")), "more than the 0.5");
    not(&first(&g("2000 GPa", "0.45"), ("strength", "1")), "Check both units");
    // 40 N: 964.8 MPa against 900. A limit below 1 does not make that a pass, and it is said without a limit.
    let weak = [("f", "40"), ("su", "2000"), ("share", "0.45")];
    not(&first(&weak, ("strength", "0.8")), "below 1");
    assert!(sheet(&weak, &[("move", "30")]).judge(0).verdicts.iter().any(|v| v.what == "Safety factor, shear in the wire" && matches!(v.answer, Answer::NotChecked(_))));
}

#[test]
fn the_solid_length_is_open_until_it_has_a_limit() {
    let open = |s: &Sheet| s.judge(0).verdicts.iter().any(|v| v.what == "Coils closing solid");
    // Nobody typed a free length: a drawing may cover it.
    let mut s = sheet(&[("f", "10")], &[("move", "10")]);
    assert!(open(&s));
    s.checks[0].seen.insert("solid", "drawing 12, sheet 2".into());
    assert!(!open(&s));
    // Worked out, only a limit closes it.
    s.checks[0].given.insert("free", "20".into());
    assert!(open(&s));
    s.checks[0].limits.insert("solid", "1".into());
    assert!(!open(&s));
    not(&first(&[("f", "10")], ("solid", "1")), "Enter the free length");
    // The report does not take a spring for a shaft.
    assert!(!quarter_report::page::page(&s.report(&Now::None, None)).contains("Fatigue of a shaft"));
}

#[test]
fn nonsense_is_refused_with_a_reason() {
    for (k, bad) in [("free", "abc"), ("free", "-1"), ("free", "0"), ("free", "11"), ("free", "nan"), ("free", "inf"), ("su", "5 mm"), ("su", "-1"), ("share", "x"), ("share", "0"), ("share", "nan"), ("d", "0"), ("dm", "1"), ("dm", "0.5"), ("n", ""), ("n", "-3"), ("g", ""), ("want", "0"), ("f", "nan"), ("f", "1e400"), ("d", "1e-300"), ("n", "1e308")] {
        let g = [&[("su", "2000"), ("free", "20")][..], &[(k, bad)]].concat();
        let g: Vec<_> = g.into_iter().rev().collect();
        assert!(work(&g).is_err(), "{k} = {bad}: {:?}", work(&g));
    }
    for bad in ["", "0", "-1", "inf", "x"] {
        assert!(work(&[("by", "1"), ("x", bad)]).is_err(), "x = {bad}");
    }
    // Nothing chosen is nothing checked.
    not(&first(&[("by", ""), ("f", "10")], ("move", "10")), "Select: ");
    not(&first(&[("coils", ""), ("f", "10")], ("move", "10")), "Select: ");
}

/// The example that ships: k = 80 000·1.2⁴ / (8·9.6³·8) = 2.929 69 N/mm, 15 mm make 43.945 N, τ = 8·43.945·9.6 / (π·1.728)·1.18402 = 736.1 MPa,
/// and 900 / 736.1 = 1.2227 fails 1.5. 30 − 12 − 15 = 3 mm are left, and 2 were asked for.
#[test]
fn the_sheet_opens_again_and_the_example_reads_as_it_should() {
    let s = Sheet::read(statics::sample::SPRING.as_bytes()).unwrap();
    assert_eq!(s.to_text(), statics::sample::SPRING);
    let j = s.judge(0);
    let v = |id: &str| { let b = bounds("spring").iter().find(|b| b.id == id).unwrap(); j.verdicts.iter().find(|v| v.what == b.name).unwrap() };
    assert!(v("strength").answer == Answer::Crossed && (v("strength").value.unwrap() - 1.2227).abs() < 2e-4, "{:?}", v("strength"));
    assert!(v("solid").answer == Answer::Held && (v("solid").value.unwrap() - 3.).abs() < 1e-9, "{:?}", v("solid"));
    let again = Sheet::read(s.to_text().as_bytes()).unwrap().judge(0);
    assert_eq!((again.verdicts, again.outs), (j.verdicts.clone(), j.outs.clone()));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["check", concat!(env!("CARGO_MANIFEST_DIR"), "/samples/spring.check"), "--json"]).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", String::from_utf8_lossy(&out.stderr));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["checks"][0]["kind"], "spring");
}
