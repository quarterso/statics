//! What a mechanical engineer found in the pictures of the window, on 16 December 2026: sentences that the numbers on the
//! same page did not bear out.

use quarter_report::Worst;
use quarter_report::limits::Answer;
use statics::sheet::{Check, Judged, Made, Now, Sheet, allowance, room};
use statics::sums::{POINTS, put_in};

fn check(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "Pictures".into(), made, checks: vec![c], ..Sheet::default() }
}

/// The motor shaft of the picture: 1.4301, 3.99 mm, a belt pull of 58 N on a lever of 8 mm, 20 mm between the bearings.
fn motor(more: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut s = check("shaft", &[&[("d", "3.99"), ("inner", "0"), ("torque", "0.278"), ("bend", "0.464"), ("turns", "4000 rpm"), ("l", "20")], more].concat(), limits);
    (s.made.name, s.made.e, s.made.yields, s.made.density, s.made.nu) = ("Stainless steel 1.4301".into(), "193 GPa".into(), "215 MPa".into(), "8".into(), "0.29".into());
    s
}

fn why<'a>(j: &'a Judged, id: &str) -> Option<&'a str> {
    j.notes.missed.iter().find(|m| m.id == id).map(|m| m.why.as_str())
}

fn out(j: &Judged, id: &str) -> Option<f64> {
    j.outs.iter().find(|o| o.id == id).map(|o| o.value)
}

/// Beam table of Missouri S&T, web.mst.edu/jthomas/classes/2210/formulas/mst_beam_table.pdf: P·L² / (16·E·I) for a load in
/// the middle (1), M·L / (3·E·I) at the end with a moment (7). With both ends at M that is M·L / (2·E·I).
#[test]
fn picture_0_the_slope_follows_from_where_the_load_acts() {
    let ei = 193e9 * std::f64::consts::PI * 0.00399f64.powi(4) / 64.;
    let unsaid = motor(&[], &[]).judge(0);
    let w = why(&unsaid, "bend").unwrap();
    assert!(out(&unsaid, "slope").is_none() && w.contains("Radial load") && !w.contains("0.00096") && !w.contains("0.00128"), "no number without the arrangement: {w}");
    // P = 4·M / L in the middle, and 58 N on 8 mm outside of the bearings.
    for (at, real, says) in [("1", 4. * 0.464 / 0.02 * 0.02f64.powi(2) / (16. * ei), "0.0009662"), ("2", 58. * 0.008 * 0.02 / (3. * ei), "0.001288")] {
        let j = motor(&[("at", at)], &[]).judge(0);
        assert!((out(&j, "slope").unwrap() / real - 1.).abs() < 1e-9, "{:?} against {real}", out(&j, "slope"));
        assert!(why(&j, "bend").unwrap().contains(says), "{:?}", why(&j, "bend"));
    }
    // It is named from M·L / (2·E·I) = 0.0005 rad on, the most that this moment can do. At 5.2 mm that is 0.000501.
    let listed = |l: &str, at: &str| why(&motor(&[("l", l), ("at", at)], &[]).judge(0), "bend").is_some();
    assert!(listed("5.3", "0") && !listed("5.1", "0"));
    assert!(!listed("5.3", "2") && listed("8", "2") && !listed("8", "1"), "known, it goes by what it is");
    let sum = motor(&[], &[]).checks[0].sum();
    assert!(sum.leaves_out.iter().any(|l| l.contains("constant diameter")));
}

#[test]
fn picture_1_fatigue_can_break_it_and_the_method_is_named_only_where_it_applies() {
    let w = |s: &Sheet| why(&s.judge(0), "fatigue").unwrap().to_string();
    let plain = w(&motor(&[], &[]));
    assert!(plain.contains("can break") && plain.contains("To calculate it, enter the tensile strength, both notch factors, the surface finish and the torque type."), "{plain}");
    // What cannot be calculated asks for nothing.
    for (more, says) in [([("inner", "1"), ("d", "3.99")], "solid shaft"), ([("inner", "0"), ("d", "2")], "2.79 to 254 mm")] {
        let t = w(&motor(&more, &[]));
        assert!(t.contains(says) && !t.contains("enter"), "{t}");
    }
    let mut soft = motor(&[], &[]);
    soft.made.e = "70 GPa".into();
    assert!(w(&soft).contains("only for steel") && !w(&soft).contains("enter"), "{}", w(&soft));
    // Fatigue is a danger and no fact, in every sum.
    let all: [(&'static str, &[(&'static str, &str)]); 5] = [
        ("beam", &[("how", "0"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "400"), ("f", "400"), ("weight", "0")]),
        ("bolt", &[("thread", "7"), ("class", "0"), ("n", "2"), ("torque", "22"), ("pull", "2950"), ("push", "100"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")]),
        ("shaft", &[("d", "14"), ("inner", "0"), ("torque", "2"), ("bend", "0"), ("turns", "100"), ("l", "100")]),
        ("tube", &[("d", "40"), ("t", "4"), ("p", "5"), ("ends", "0")]),
        ("plate", &[("d", "100"), ("t", "3"), ("p", "1"), ("edge", "0")]),
    ];
    for (kind, given) in all {
        for m in check(kind, given, &[]).judge(0).notes.missed {
            assert!(![" breaks", " fails", " strips"].iter().any(|b| m.why.contains(b)), "{kind}: {}", m.why);
        }
    }
}

#[test]
fn picture_2_the_critical_speed_is_that_of_the_bare_shaft() {
    let s = motor(&[("at", "2")], &[("whirl", "1.5")]);
    let j = s.judge(0);
    assert!(j.verdicts[0].what == "Critical speed ratio, bare shaft (critical / running)" && j.verdicts[0].answer == Answer::Held, "{:?}", j.verdicts[0]);
    assert!(["whirl", "critical"].iter().all(|id| j.outs.iter().find(|o| o.id == *id).unwrap().name.contains("bare shaft")));
    assert!(j.verdicts.iter().any(|v| v.what == "Mass on the shaft" && v.answer.why().contains("pulley")));
    // Where nobody asked for the critical speed, it passed nothing.
    assert!(why(&motor(&[], &[("yield", "2")]).judge(0), "mass").is_none());
    assert!(POINTS.iter().filter(|p| p.0 == "shaft").count() <= 3);
}

#[test]
fn picture_3_an_allowance_is_no_neglected_effect_and_no_lower_bound() {
    let s = check("shaft", &[("d", "1.1 in"), ("inner", "0"), ("torque", "124.28"), ("bend", "142.36"), ("turns", "1800 rpm"), ("l", "300"), ("su", "723.9"), ("kf", "1.58"), ("kfs", "1.37"), ("surface", "2"), ("change", "1")], &[("fatigue", "1.3")]);
    let j = s.judge(0);
    assert!(!room(&j).iter().any(|l| l.contains("fatigue")) && !room(&j).is_empty(), "{:?}", room(&j));
    let [line] = &allowance(&j)[..] else { panic!("{:?}", allowance(&j)) };
    for say in ["1.396", "1.518", "8 %", "one example", "not included", "can be lower"] {
        assert!(line.contains(say), "{line}");
    }
    assert!(j.verdicts[0].found.contains("with an allowance of 8 %") && !j.verdicts[0].found.contains("down to"), "{}", j.verdicts[0].found);
    let page = quarter_report::page::page(&s.report(&Now::None, None));
    assert!(page.contains("Allowance used in the check") && !page.contains("Fatigue data scatters"));
}

/// 1 154 404 rpm was shown as 1154404, below a sentence that promised four figures.
#[test]
fn picture_4_figures_are_grouped_and_what_is_said_of_them_is_true() {
    let s = motor(&[], &[("whirl", "1.5")]);
    let j = s.judge(0);
    let o = j.outs.iter().find(|o| o.id == "critical").unwrap();
    assert_eq!(o.text(), "1\u{a0}154\u{a0}404 rpm");
    assert!(put_in("n_c / n", &j.notes.marks).starts_with("1\u{a0}154\u{a0}404 rpm / 4000 rpm"), "{}", put_in("n_c / n", &j.notes.marks));
    let r = s.report(&Now::None, None);
    let how = r.how.join(" ");
    assert!(how.contains("10\u{a0}000") && how.contains("whole numbers") && how.contains("four significant figures"), "{how}");
    // What a person typed stays as it was typed, also when it is long.
    let s = motor(&[("turns", "12345 rpm")], &[]);
    assert!(quarter_report::page::page(&s.report(&Now::None, None)).contains("12345 rpm") && s.to_text().contains("12345 rpm"));
}

/// Three green cards in front, and the second calculation had failed. The whole sheet comes first, in the words of the
/// report, and it opens where it failed.
#[test]
fn picture_5_a_failed_calculation_is_not_behind_a_mark() {
    let mut s = motor(&[("at", "2")], &[("yield", "2"), ("whirl", "1.5")]);
    let mut three = motor(&[("torque", "0.834"), ("bend", "1.392")], &[("yield", "1.5")]).checks.remove(0);
    three.name = "Three times the torque".into();
    s.checks.push(three);
    let judged: Vec<Judged> = (0..2).map(|n| s.judge(n)).collect();
    let (first, report) = (s.result(&judged, &Now::None), s.report(&Now::None, None));
    assert_eq!((first.headline(), first.worst()), (report.headline(), Worst::Crossed));
    assert!(first.headline().starts_with("1 of ") && first.headline().contains("calculation 2 (Three times the torque), safety factor, yield: 0.855"), "{}", first.headline());
    assert_eq!(s.opens_at(), Some(1));
    s.checks.remove(1);
    assert_eq!(s.opens_at(), Some(0));
    assert_eq!(Sheet::default().opens_at(), None);
    // A part that is gone or changed is in it too.
    let gone = Now::Not("Could not read a.step. It is not a file.".into());
    assert_eq!(s.result(&judged[..1], &gone).headline(), s.report(&gone, None).headline());
}
