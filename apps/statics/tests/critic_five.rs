//! What a stress engineer found in the fatigue of a shaft and in the points that a person closes, on 16 December 2026.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Judged, Made, Now, Sheet};

fn check(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "Critic".into(), by: "A. Person".into(), made, checks: vec![c], ..Sheet::default() }
}

fn exit(s: &Sheet) -> i32 {
    s.report(&Now::None, None).exit_code()
}

fn out(j: &Judged, sign: &str) -> f64 {
    j.notes.marks.iter().find(|m| m.sign == sign).unwrap_or_else(|| panic!("no {sign}")).value
}

/// The limit with this id, or the point: what stands in the report for it.
fn of<'a>(j: &'a Judged, what: &str) -> Vec<&'a Answer> {
    j.verdicts.iter().filter(|v| v.what.contains(what)).map(|v| &v.answer).collect()
}

const SHAFT: [(&str, &str); 6] = [("d", "14"), ("inner", "0"), ("torque", "2.5"), ("bend", "6"), ("turns", "4000 rpm"), ("l", "60")];

#[test]
fn five_1_a_persons_word_is_never_green_and_a_confession_closes_nothing() {
    let mut s = check("shaft", &SHAFT, &[("yield", "2")]);
    for no in ["I don't know", "nobody looked at it", "we did not check this", "never calculated", "skipped, no time", "unchecked so far", "ok 1", "not applicable", "done", "??"] {
        s.checks[0].seen.insert("fatigue", no.into());
        let j = s.judge(0);
        assert!(j.elsewhere.is_empty() && exit(&s) == 5 && j.verdicts.len() == 2, "\"{no}\" closed it");
    }
    for yes in ["FEA-112", "Eurocode 3", "FEA", "see fatigue calculation 12-3"] {
        s.checks[0].seen.insert("fatigue", yes.into());
        assert_eq!(s.judge(0).elsewhere.len(), 1, "\"{yes}\" is a document");
        let r = s.report(&Now::None, None);
        assert_eq!(r.exit_code(), 5, "a statement is never green");
        assert_eq!(r.headline(), "1 check passed. 1 point relies on a person's statement and was not checked here");
        assert!(r.by_word.len() == 1 && r.by_word[0].contains(yes) && r.by_word[0].contains("A. Person"), "{:?}", r.by_word);
        assert!(quarter_report::page::page(&r).contains("Not checked here: a person's statement"));
    }
}

/// Every point has a second answer, and its words are not said to be a place where it was checked.
#[test]
fn five_8_a_point_may_not_apply_and_a_load_may_be_static() {
    let mut s = check("beam", &[("how", "2"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "400"), ("f", "400"), ("weight", "0")], &[("yield", "2")]);
    s.checks[0].waived.insert("notch", "the bar has no weld and no hole".into());
    let r = s.report(&Now::None, None);
    assert!(r.by_word.len() == 1 && r.by_word[0].contains("does not apply") && !r.by_word[0].contains("document"), "{:?}", r.by_word);
    assert_eq!(r.exit_code(), 5);
    let again = Sheet::read(s.to_text().as_bytes()).unwrap();
    assert!(again.checks[0].waived == s.checks[0].waived && again.judge(0).elsewhere.len() == 1);
    s.checks[0].waived.insert("notch", "not applicable".into());
    assert!(s.judge(0).elsewhere.is_empty(), "that says no reason");
    // A static load takes the fatigue out, and nothing else.
    let cases: [(&'static str, &[(&'static str, &str)], &str); 4] = [
        ("beam", &[("how", "2"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "400"), ("f", "400"), ("weight", "0")], "notch"),
        ("bolt", &[("thread", "7"), ("class", "0"), ("n", "2"), ("torque", "22"), ("pull", "2950"), ("push", "100"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")], "cycles"),
        ("tube", &[("d", "40"), ("t", "4"), ("p", "5"), ("ends", "0")], "cycles"),
        ("plate", &[("d", "100"), ("t", "3"), ("p", "1"), ("edge", "0")], "holes"),
    ];
    for (kind, given, id) in cases {
        let with = |change: &str| check(kind, &[given, &[("change", change)]].concat(), &[]).judge(0).notes.missed;
        let (unsaid, still) = (with("0"), with("1"));
        assert!(unsaid.iter().any(|m| m.id == id && (m.name.contains("atigue") || m.name.contains("yclic"))), "{kind}: {unsaid:?}");
        assert!(!still.iter().any(|m| format!("{} {}", m.name, m.why).to_lowercase().contains("atigue") || m.name.contains("yclic")), "{kind}: {still:?}");
        assert_eq!(unsaid.len() - still.len(), usize::from(id == "cycles"), "{kind}: a weld, a hole or an edge is still named");
        assert!(with("2").iter().any(|m| m.id == id), "{kind}");
    }
}

struct Printed {
    of: &'static str,
    d: f64,
    torque: f64,
    bend: f64,
    su: f64,
    k: (f64, f64),
    /// What the book has for the surface, its fatigue limit for half of all shafts, and its safety factor.
    ka: f64,
    se: f64,
    n: f64,
}

const IN: f64 = 25.4;
const LB: f64 = 0.112_984_83;
const KSI: f64 = 6.894_757;

/// Shigley, 11th edition, solutions at secs.oakland.edu/~latcha/ME4300/SM_PDF/CH6.pdf: 6-16, 6-17, 6-37, 6-38. The 8th,
/// example 7-2, at highered.mheducation.com/sites/dl/free/0070668612/365766/chapter07.pdf: shoulder, keyway, and 100 kpsi.
#[test]
fn five_2_the_surface_is_the_lower_one_of_two_editions() {
    let p = |of, d, torque, bend, su, k, ka, se, n| Printed { of, d, torque, bend, su, k, ka, se, n };
    let pi = std::f64::consts::PI;
    let (d37, d38): (f64, f64) = (1.25 * IN, 30.);
    let new = |su: f64| 2. * (su / KSI).powf(-0.217);
    let all = [
        p("6-16", 35., 0., 420., 470., (1.55, 1.), 0.80, 160., 1.03),
        p("6-17", 1.625 * IN, 0., 14750. * LB, 85. * KSI, (1.72, 1.), 0.76, 27. * KSI, 0.45),
        p("6-37", d37, 4.43 * KSI * pi * d37.powi(3) / 16e3, 15.3 * KSI * pi * d37.powi(3) / 32e3, 64. * KSI, (1., 1.), 0.81, 22.3 * KSI, 1.24),
        p("6-38", d38, 57.7 * pi * d38.powi(3) / 16e3, 263. * pi * d38.powi(3) / 32e3, 440., (1., 1.), 0.81, 153., 0.51),
        p("7-2 shoulder", 1.625 * IN, 3240. * LB, 3651. * LB, 68. * KSI, (1.49, 1.33), 0.883, 25.1 * KSI, 1.55),
        p("7-2 keyway", 1.625 * IN, 3240. * LB, 3750. * LB, 68. * KSI, (1.74, 2.8), 0.883, 25.1 * KSI, 1.12),
        p("7-2 keyway, 100 kpsi", 1.625 * IN, 3240. * LB, 3750. * LB, 100. * KSI, (1.82, 2.8), 0.797, 33.3 * KSI, 1.49),
    ];
    for e in all {
        let t = |v: f64| format!("{v}");
        let s = check("shaft", &[("d", &t(e.d)), ("inner", "0"), ("torque", &t(e.torque)), ("bend", &t(e.bend)), ("turns", "1000 rpm"), ("l", "400"), ("su", &t(e.su)), ("kf", &t(e.k.0)), ("kfs", &t(e.k.1)), ("surface", "2"), ("change", "1")], &[("fatigue", "1")]);
        let j = s.judge(0);
        let (sa, sm, se) = (out(&j, "σ_a") / 1e6, out(&j, "σ_m") / 1e6, out(&j, "S_e") / 1e6);
        // With the fatigue limit of the book the stresses of Statics give the factor of the book.
        assert!((1. / (sa / e.se + sm / e.su) / e.n - 1.).abs() < 0.015, "{}: {} against the printed {}", e.of, 1. / (sa / e.se + sm / e.su), e.n);
        // Its own limit is that of the 11th edition for 99 of 100, which is the lower one for a machined surface.
        assert!((se / (e.se * 0.814 * new(e.su) / e.ka) - 1.).abs() < 0.012, "{}: {se} against {}", e.of, e.se * 0.814 * new(e.su) / e.ka);
    }
    // Forged and hot-rolled: the 11th is lower for soft steel and higher for hard one. Nothing of it is ever more than either.
    let limit = |su: f64, surface: &str| out(&check("shaft", &[&SHAFT[..], &[("su", &format!("{su}")), ("kf", "1"), ("kfs", "1"), ("surface", surface), ("change", "1")]].concat(), &[]).judge(0), "k_a");
    for su in [360., 470., 600., 870., 1000., 1380.] {
        for (surface, old, new) in [("1", (1.58, -0.085), (1.38, -0.067)), ("2", (4.51, -0.265), (3.04, -0.217)), ("3", (57.7, -0.718), (38.6, -0.650)), ("4", (272., -0.995), (54.9, -0.758))] {
            let of = |t: (f64, f64)| t.0 * f64::powf(su, t.1);
            assert!((limit(su, surface) / of(old).min(of(new)).min(1.) - 1.).abs() < 1e-9, "{su} {surface}");
        }
    }
    let r = check("shaft", &[&SHAFT[..], &[("su", "600"), ("kf", "1.5"), ("kfs", "1.2"), ("surface", "2"), ("change", "1")]].concat(), &[("fatigue", "1.5")]).report(&Now::None, None);
    assert!(r.how.iter().any(|h| h.contains("11th edition") && h.contains("older editions")), "{:?}", r.how);
}

#[test]
fn five_4_fatigue_alone_is_not_green_at_the_yield_point() {
    let mut s = check("shaft", &[("d", "20"), ("inner", "0"), ("torque", "262"), ("bend", "5"), ("turns", "1500 rpm"), ("l", "90"), ("su", "600"), ("kf", "1"), ("kfs", "1"), ("surface", "2"), ("change", "1")], &[("fatigue", "1.5")]);
    (s.made.name, s.made.yields) = ("Steel".into(), "300 MPa".into());
    let j = s.judge(0);
    assert_eq!(*of(&j, "atigue")[0], Answer::Held);
    assert!(matches!(of(&j, "yield")[..], [Answer::NotChecked(w)] if w.contains("1.038") && w.contains("No limit")), "{:?}", j.verdicts);
    assert_eq!(exit(&s), 5);
    s.checks[0].limits.insert("yield", "1.02".into());
    assert!(of(&s.judge(0), "yield") == [&Answer::Held] && exit(&s) == 0);
}

#[test]
fn five_5_a_wanted_factor_below_one_is_not_green() {
    let s = check("shaft", &[("d", "20"), ("inner", "0"), ("torque", "50"), ("bend", "150"), ("turns", "1500 rpm"), ("l", "90"), ("su", "600"), ("kf", "1.5"), ("kfs", "1.2"), ("surface", "2"), ("change", "1")], &[("fatigue", "0.4"), ("yield", "0.9")]);
    let j = s.judge(0);
    assert!(matches!(of(&j, "atigue")[..], [Answer::NotChecked(w)] if w.contains("below 1")), "{:?}", j.verdicts);
    assert_eq!(exit(&s), 5);
    // A shaft may run above its critical speed on purpose, and a joint may be allowed to slip.
    let s = check("shaft", &[("d", "14"), ("inner", "0"), ("torque", "2.5"), ("bend", "0"), ("turns", "90000 rpm"), ("l", "400"), ("change", "1")], &[("whirl", "0.1"), ("yield", "2")]);
    assert_eq!(s.judge(0).verdicts[1].answer, Answer::Held);
}

/// 20 mm, 600 mm between its bearings, 60 N·m: F·L² / (16·E·I) = 0.00546 rad with the load in the middle, which the person says. Shigley's table
/// 7-2 has 0.001 to 0.003 rad for a ball bearing.
#[test]
fn five_6_a_long_shaft_names_its_slope_in_the_bearings() {
    let j = |l: &str| check("shaft", &[("d", "20"), ("inner", "0"), ("torque", "10"), ("bend", "60"), ("turns", "1500 rpm"), ("at", "1"), ("l", l)], &[("yield", "1")]).judge(0);
    let long = j("600");
    let m = long.notes.missed.iter().find(|m| m.id == "bend").expect("no point for the bend");
    assert!(m.why.contains("0.005457") && m.why.contains("0.001 to 0.003 rad"), "{}", m.why);
    // M·L / (4·E·I) is under 0.0005 rad from 55 mm down.
    assert!(!j("50").notes.missed.iter().any(|m| m.id == "bend"));
}

#[test]
fn five_7_a_smooth_shaft_is_said_to_be_one() {
    let said = |kf: &str| check("shaft", &[&SHAFT[..], &[("su", "600"), ("kf", kf), ("kfs", "1"), ("surface", "2"), ("change", "1")]].concat(), &[("fatigue", "1")]).judge(0).notes.said.iter().any(|s| s.contains("press fit"));
    assert!(said("1") && !said("1.5"));
}
