//! What can break a part before the thing that was checked does. It stands beside the verdicts as "Not checked", so that a
//! green sign never hides it, and only a person can close it, by writing where it was checked.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Judged, KNOWN, Made, Now, Sheet, Word, places_it};
use statics::sums::{POINTS, SUMS};

fn check(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    // Typed, so that it goes with every thickness.
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "First missed".into(), by: "A. Person".into(), made, checks: vec![c], ..Sheet::default() }
}

fn rows(j: &Judged) -> Vec<(&str, &str)> {
    j.verdicts.iter().filter(|v| POINTS.iter().any(|p| p.2 == v.what)).map(|v| (v.what.as_str(), v.answer.why())).collect()
}

#[track_caller]
fn row<'a>(j: &'a Judged, name: &str) -> &'a str {
    rows(j).into_iter().find(|r| r.0 == name).unwrap_or_else(|| panic!("no \"{name}\" in {:?}", rows(j))).1
}

fn names(j: &Judged) -> Vec<&str> {
    rows(j).into_iter().map(|r| r.0).collect()
}

/// The shaft of the picture: 14 mm, 4000 rpm, with a bending moment.
const SHAFT: [(&str, &str); 7] = [("at", "1"), ("d", "14"), ("inner", "0"), ("torque", "2.5"), ("bend", "6"), ("turns", "4000 rpm"), ("l", "100")];
const FATIGUE: &str = "Fatigue, notches, keyways";

fn with(more: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    SHAFT.into_iter().filter(|a| !more.iter().any(|m| m.0 == a.0)).chain(more.iter().copied()).collect()
}

#[test]
fn a_shaft_that_turns_under_a_bending_moment_is_not_green() {
    let s = check("shaft", &SHAFT, &[("yield", "2")]);
    let j = s.judge(0);
    assert_eq!(j.verdicts[0].answer, Answer::Held, "yield itself holds");
    let why = row(&j, FATIGUE);
    assert!(why.contains("240\u{a0}000 full cycles an hour") && why.contains("4000 rpm"), "{why}");
    let r = s.report(&Now::None, None);
    assert_eq!(r.exit_code(), 5);
    assert_eq!(r.sorted()[0].what, FATIGUE, "before the green one");
    let page = quarter_report::page::page(&r);
    assert!(page.find(FATIGUE).unwrap() < page.find("Safety factor, yield").unwrap() && page.contains("Not everything was checked"));
    // A shaft that nothing bends, and whose torque is steady, has nothing that comes and goes.
    assert!(names(&check("shaft", &with(&[("bend", "0"), ("change", "1")]), &[("yield", "2")]).judge(0)).is_empty());
    // A steady torque does not help a shaft that is bent.
    row(&check("shaft", &with(&[("change", "1")]), &[("yield", "2")]).judge(0), FATIGUE);
    // Nobody said that the torque is steady, so it may change.
    assert!(row(&check("shaft", &with(&[("bend", "0")]), &[("yield", "2")]).judge(0), FATIGUE).contains("torque"));
    assert!(row(&check("shaft", &with(&[("bend", "0"), ("change", "3")]), &[("yield", "2")]).judge(0), FATIGUE).contains("torque"));
}

#[test]
fn only_a_persons_word_closes_it_and_it_stays_their_word() {
    let mut s = check("shaft", &SHAFT, &[("yield", "2")]);
    for no in ["", "  ", "ok", "yes", "-", "done", "n/a", "tbd", "to be done later", "not checked yet", "???", "I don't know"] {
        assert!(!places_it(no), "{no}");
        s.checks[0].seen.insert("fatigue", no.into());
        assert_eq!(s.report(&Now::None, None).exit_code(), 5, "\"{no}\" says nowhere");
        row(&s.judge(0), FATIGUE);
    }
    assert!(row(&{ s.checks[0].seen.insert("fatigue", "ok".into()); s.judge(0) }, FATIGUE).contains("\"ok\" does not name a document"));
    s.checks[0].seen.insert("fatigue", "see fatigue calculation 12-3".into());
    let (j, r) = (s.judge(0), s.report(&Now::None, None));
    assert!(names(&j).is_empty() && j.elsewhere == [Word { what: FATIGUE, waived: false, words: "see fatigue calculation 12-3".into() }], "{:?}", j.elsewhere);
    assert_eq!((r.exit_code(), r.count(|a| *a == Answer::Held)), (5, 1), "it is closed, and it is not one of ours that held");
    let page = quarter_report::page::page(&r);
    for say in ["see fatigue calculation 12-3", "A. Person", "a person's statement", FATIGUE, "1 point relies on"] {
        assert!(page.contains(say), "the page lacks \"{say}\"");
    }
    let v = s.json(&r);
    assert_eq!(v["checks"][0]["elsewhere"][0]["words"], "see fatigue calculation 12-3");
    // It is kept in the file, beside the numbers, and an older file without it stays open.
    let text = s.to_text();
    assert!(text.contains("[seen fatigue] = see fatigue calculation 12-3"), "{text}");
    let again = Sheet::read(text.as_bytes()).unwrap();
    assert!(again.to_text() == text && again.checks[0].seen == s.checks[0].seen);
    let old: String = text.lines().filter(|l| !["[seen", "[na ", "[change]", "[surface]", "[su]", "[kf]", "[kfs]", "[limit fatigue]"].iter().any(|k| l.contains(k))).map(|l| format!("{l}\n")).collect();
    let old = Sheet::read(old.as_bytes()).unwrap();
    assert_eq!(old.report(&Now::None, None).exit_code(), 5);
    row(&old.judge(0), FATIGUE);
    // A name that the sum does not have is refused, and so is the same one twice.
    assert!(Sheet::read(text.replace("[seen fatigue]", "[seen rust]").as_bytes()).unwrap_err().contains("no such input"));
}

const TIRED: [(&str, &str); 5] = [("su", "600"), ("kf", "1.6"), ("kfs", "1.4"), ("surface", "2"), ("change", "1")];

#[test]
fn fatigue_is_worked_out_when_all_of_it_is_given_and_says_what_is_missing_when_not() {
    let s = check("shaft", &with(&TIRED), &[("yield", "2"), ("fatigue", "1.5")]);
    let j = s.judge(0);
    let v = j.verdicts.iter().find(|v| v.what == "Safety factor, fatigue").unwrap();
    assert!(v.value.is_some() && names(&j).is_empty(), "{:?}", j.verdicts);
    // By hand: σ = 22.27 MPa·1.6 = 35.64; τ = 4.64 MPa·1.4·√3 = 11.25; S_e = 300·3.04·600^−0.217·1.24·14^−0.107·0.814.
    let (a, m) = (32. * 6. / (std::f64::consts::PI * 0.014f64.powi(3)) * 1.6, 3f64.sqrt() * 16. * 2.5 / (std::f64::consts::PI * 0.014f64.powi(3)) * 1.4);
    let se = 300e6 * 3.04 * 600f64.powf(-0.217) * 1.24 * 14f64.powf(-0.107) * 0.814;
    assert!((v.value.unwrap() * (a / se + m / 600e6) - 1.).abs() < 1e-3, "{v:?}");
    // Worked out and no limit: the number stands in the reason, and no word of a person replaces the limit.
    let mut open = check("shaft", &with(&TIRED), &[("yield", "2")]);
    assert!(row(&open.judge(0), FATIGUE).contains("No limit was set"));
    open.checks[0].seen.insert("fatigue", "see fatigue calculation 12-3".into());
    assert!(row(&open.judge(0), FATIGUE).contains("No limit was set"));
    // One thing missing: each is named, and nothing is taken for it.
    for (gone, says) in [("su", "tensile strength"), ("kf", "notch factor for bending"), ("kfs", "notch factor for torsion"), ("surface", "surface finish"), ("change", "torque type")] {
        let s = check("shaft", &with(&TIRED.into_iter().map(|t| if t.0 == gone { (t.0, if matches!(gone, "surface" | "change") { "0" } else { "" }) } else { t }).collect::<Vec<_>>()), &[("fatigue", "1.5")]);
        let j = s.judge(0);
        assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains(says)), "{gone}: {:?}", j.verdicts);
    }
    for (what, say) in [(("inner", "6"), "solid shaft"), (("d", "2.5"), "2.79"), (("d", "260"), "254")] {
        let s = check("shaft", &with(&[&TIRED[..], &[what, ("l", "9000"), ("turns", "20 rpm")]].concat()), &[("fatigue", "1.5")]);
        assert!(matches!(&s.judge(0).verdicts[0].answer, Answer::NotChecked(w) if w.contains(say)), "{what:?}: {:?}", s.judge(0).verdicts);
    }
    // Only steel has the rule, and a notch factor below 1 or a tensile strength below the yield stress is a mistake.
    let mut metal = check("shaft", &with(&TIRED), &[("fatigue", "1.5")]);
    (metal.made.name, metal.made.e) = ("EN AW-6082 T6".into(), "70 GPa".into());
    assert!(matches!(&metal.judge(0).verdicts[0].answer, Answer::NotChecked(w) if w.contains("steel")), "{:?}", metal.judge(0).verdicts);
    assert!(check("shaft", &with(&[("su", "600"), ("kf", "0.9"), ("kfs", "1"), ("surface", "2"), ("change", "1")]), &[]).judge(0).refused.unwrap().contains("1 or more"));
    assert!(check("shaft", &with(&[("su", "200"), ("kf", "1"), ("kfs", "1"), ("surface", "2"), ("change", "1")]), &[]).judge(0).refused.unwrap().contains("yield"));
    for id in ["su", "kf", "kfs"] {
        assert!(check("shaft", &with(&[(id, "much")]), &[]).judge(0).refused.is_some() && check("shaft", &with(&[(id, "-1")]), &[]).judge(0).refused.is_some(), "{id}");
    }
    // A torque that comes and goes is worse than a steady one, and one that turns about is worse still.
    let n = |change: &'static str| check("shaft", &with(&[&TIRED[..4], &[("change", change), ("torque", "12")]].concat()), &[("fatigue", "1.5")]).judge(0).verdicts[0].value.unwrap();
    assert!(n("1") > n("2") && n("2") > n("3"), "{} {} {}", n("1"), n("2"), n("3"));
}

fn fatigue(d: &'static str, bend: &'static str, torque: &'static str, su: &'static str, kf: &'static str, kfs: &'static str) -> (f64, f64, f64, f64) {
    let s = check("shaft", &[("d", d), ("inner", "0"), ("torque", torque), ("bend", bend), ("turns", "1000 rpm"), ("l", "400"), ("su", su), ("kf", kf), ("kfs", kfs), ("surface", "2"), ("change", "1")], &[("fatigue", "1")]);
    let j = s.judge(0);
    let of = |n: &str| j.outs.iter().find(|o| o.id == n).unwrap_or_else(|| panic!("no {n}: {:?}", j.verdicts)).value;
    (of("fatigue"), of("limit"), of("goes"), of("stays"))
}

/// Shigley, example 7-1, at philadelphia.edu.jo/academics/mgogazeh/uploads/DESIGN 1 CH7.pdf, pages 23 to 27: d 1.1 in,
/// 1260 and 1100 lbf·in, Sut 105 kpsi, Kf 1.58, Kfs 1.37. Printed: Se 29.3 kpsi, 15 235 and 9988 psi, n 1.63.
/// Its edition has 0.787 for the surface, and the 11th has 0.7285: with that the same example comes to 1.52.
#[test]
fn fatigue_comes_out_as_in_shigleys_example() {
    let (n, se, a, m) = fatigue("1.1 in", "142.3599", "124.2824", "723.949", "1.58", "1.37");
    const PSI: f64 = 6894.757;
    let newer = 29_300. * 2. * 105f64.powf(-0.217) / 0.787;
    assert!((1. / (a / PSI / 29_300. + m / PSI / 105_000.) / 1.63 - 1.).abs() < 0.005, "the printed example itself");
    for (what, ours, printed, off) in [("n", n, 1. / (15_235. / newer + 9988. / 105_000.), 0.004), ("Se", se, newer * PSI, 0.004), ("σa", a, 15_235. * PSI, 0.001), ("σm", m, 9988. * PSI, 0.001)] {
        assert!((ours / printed - 1.).abs() < off, "{what}: {ours} against the printed {printed}");
    }
}

/// The endurance limit of example 3-6 at uoanbar.edu.iq/eStoreImages/Bank/3249.pdf: 32 mm, Sut 690 MPa, machined. Printed
/// 236 MPa for half of all shafts and with 0.798 for the surface. Statics takes 99 of 100, which is 0.814 of it by its
/// table 3-3, and the surface of the 11th edition of Shigley.
#[test]
fn the_fatigue_limit_comes_out_as_in_a_second_example() {
    let (_, se, ..) = fatigue("32", "100", "50", "690", "1.55", "1");
    assert!((se / (236e6 * 0.814 * 3.04 * 690f64.powf(-0.217) / 0.798) - 1.).abs() < 0.003, "{se} against the printed 236 MPa");
}

/// Penn State, me.psu.edu/sommer/me360/n05_static.pdf, after Norton: the same method with other factors for surface and
/// size. Printed: 20.62 and 16.23 ksi, Se 26.16 ksi, n 1.03. With the surface of the 11th edition Statics comes to the same.
#[test]
fn the_other_textbook_has_the_same_and_the_room_is_kept() {
    let (n, se, a, m) = fatigue("0.5 in", "18.6425", "17.8064", "627.423", "1.533", "1.459");
    const KSI: f64 = 6894757.;
    assert!((a / (20.62 * KSI) - 1.).abs() < 0.002 && (m / (16.23 * KSI) - 1.).abs() < 0.002, "{a} {m} against the printed");
    assert!((n / 1.03 - 1.).abs() < 0.01 && (se / (26.16 * KSI) - 1.).abs() < 0.01, "{n} {se}");
    let s = check("shaft", &[("d", "0.5 in"), ("inner", "0"), ("torque", "17.8064"), ("bend", "18.6425"), ("turns", "1000 rpm"), ("l", "400"), ("su", "627.423"), ("kf", "1.533"), ("kfs", "1.459"), ("surface", "2"), ("change", "1")], &[("fatigue", "1.02")]);
    assert!(matches!(&s.judge(0).verdicts[0].answer, Answer::NotChecked(w) if w.contains("The allowance is 8 %")), "too close to 1.03: {:?}", s.judge(0).verdicts);
    let room = s.judge(0).notes.doubt("fatigue").unwrap().0;
    assert!((room - 0.08).abs() < 1e-9, "{room}");
}

const BAR: [(&str, &str); 6] = [("section", "0"), ("b", "40"), ("h", "40"), ("l", "400"), ("f", "400"), ("weight", "0")];
const BOLT: [(&str, &str); 10] = [("thread", "7"), ("class", "0"), ("n", "2"), ("torque", "22"), ("pull", "2950"), ("push", "100"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")];

/// What stands beside the verdicts of each sum, and when. Never more than three, or nobody reads them.
#[test]
fn each_sum_names_what_an_engineer_would_miss_first() {
    let of = |kind, given: &[(&'static str, &str)]| check(kind, given, &[]).judge(0);
    let beam = |how: &'static str, more: &[(&'static str, &'static str)]| of("beam", &[&BAR[..], more, &[("how", how)]].concat());
    let (notch, held, thin) = ("Fatigue, welds, notches", "Supports and attachment", "Local load on a thin wall");
    assert_eq!(names(&beam("0", &[]))[..2], [notch, held]);
    assert!(row(&beam("0", &[]), held).contains("160 N·m"), "{}", row(&beam("0", &[]), held));
    assert_eq!(names(&beam("2", &[])).iter().filter(|n| [notch, held, thin].contains(n)).count(), 1);
    assert_eq!(names(&beam("4", &[("section", "4"), ("t", "5"), ("w", "4")])).iter().filter(|n| [notch, held, thin].contains(n)).count(), 3);

    let j = of("bolt", &BOLT);
    // C·P / 2 over the stress area: 0.2·1475 / 2 / 36.61 mm² = 4.03 MPa up and down.
    assert!(row(&j, "Cyclic load (fatigue)").contains("4.0"), "{}", row(&j, "Cyclic load (fatigue)"));
    assert!(row(&j, "Thread stripping").contains("soft") && row(&j, "Bearing under the head, prying").contains("Prying"));

    let column = |ends: &'static str, more: &[(&'static str, &'static str)]| of("column", &[&[("section", "0"), ("b", "20"), ("h", "20"), ("l", "1000"), ("f", "500"), ("ends", ends)], more].concat());
    assert!(names(&column("0", &[])).contains(&"Eccentric load") && !names(&column("0", &[])).contains(&"End fixity"));
    // Both ends fast, K 0.65. When both give K is 1: π²·210 GPa·13 333 mm⁴ / (1 m)² = 27.6 kN.
    assert!(row(&column("3", &[]), "End fixity").contains("27.6"), "{}", row(&column("3", &[]), "End fixity"));
    assert!(names(&column("0", &[("section", "5"), ("sa", "400"), ("si", "13333"), ("sw", "13333"), ("sc", "10")])).contains(&"Torsional buckling"));

    let tube = |d: &'static str, t: &'static str| of("tube", &[("d", d), ("t", t), ("p", "5"), ("ends", "0")]);
    let (ports, cycles, vacuum) = ("Ends, ports, welds", "Cyclic pressure (fatigue)", "Vacuum or external pressure");
    assert!([ports, cycles].iter().all(|n| names(&tube("40", "4")).contains(n)) && !names(&tube("40", "4")).contains(&vacuum));
    // 300 x 1 mm: E / (4·(1 − ν²))·(t / r)³ = 210 GPa / 3.64·(1 / 149.5)³ = 0.173 bar, so a vacuum folds it.
    assert!(row(&tube("300", "1"), vacuum).contains("17.2"), "{}", row(&tube("300", "1"), vacuum));

    let plate = |edge: &'static str| of("plate", &[("d", "100"), ("t", "3"), ("p", "1"), ("edge", edge)]);
    // Held fast 3·p·r² / (4·t²) = 20.8 MPa. Resting 3·(3 + ν)·p·r² / (8·t²) = 34.4 MPa.
    assert!(row(&plate("0"), "Edge support, bolts, seal").contains("34.38 MPa") && row(&plate("0"), "Edge support, bolts, seal").contains("20.83 MPa"), "{}", row(&plate("0"), "Edge support, bolts, seal"));
    assert!(names(&plate("1")).contains(&"Edge support, bolts, seal") && names(&plate("1")).contains(&"Holes, cyclic pressure (fatigue)"));

    let bearing = |c0: &'static str| of("bearing", &[("type", "0"), ("c", "3250"), ("c0", c0), ("p", "200"), ("turns", "3000 rpm")]);
    assert!(names(&bearing("")).contains(&"Static load") && !names(&bearing("1370")).contains(&"Static load"));
    assert!(["Lubrication, contamination, speed limit", "Axial load"].iter().all(|n| names(&bearing("1370")).contains(n)));
}

#[test]
fn none_has_more_than_three_and_each_can_be_kept_in_the_file() {
    for s in SUMS {
        let mine: Vec<_> = POINTS.iter().filter(|p| p.0 == s.id).collect();
        assert!((1..=3).contains(&mine.len()), "{} has {}", s.id, mine.len());
    }
    let mut s = check("tube", &[("d", "300"), ("t", "1"), ("p", "5"), ("ends", "0")], &[("yield", "1")]);
    assert_eq!(names(&s.judge(0)).len(), 3);
    for (n, (_, id, _)) in POINTS.iter().filter(|p| p.0 == "tube").enumerate() {
        s.checks[0].seen.insert(id, format!("drawing {n}, sheet 2"));
    }
    let j = s.judge(0);
    assert!(names(&j).is_empty() && j.elsewhere.len() == 3);
    assert_eq!(Sheet::read(s.to_text().as_bytes()).unwrap().judge(0).elsewhere, j.elsewhere);
    assert!(quarter_report::page::page(&s.report(&Now::None, None)).contains("3 points rely on"));
    // What nothing is known of has its own reason, and no list below it.
    assert!(names(&check("tube", &[("d", "300")], &[("yield", "1")]).judge(0)).is_empty());
    assert!(!KNOWN.is_empty());
}

/// Metal settles too: 2 to 10 % of the tension, by NASA. What is close to opening or slipping is not held.
#[test]
fn a_joint_keeps_room_for_settling() {
    let s = |limit: (&'static str, &'static str)| check("bolt", &BOLT, &[limit]).judge(0).verdicts[0].clone();
    let (open, slip) = (s(("open", "1")).value.unwrap(), s(("slip", "1")).value.unwrap());
    let near = |v: f64, part: f64| Box::leak(format!("{}", v * part).into_boxed_str()) as &'static str;
    assert!(matches!(s(("open", near(open, 0.95))).answer, Answer::NotChecked(w) if w.contains("Embedding")));
    // 10 % of the nominal preload with a scatter of 30 %: 0.6 of it is left of 0.7, which is 85.7 %.
    assert!(matches!(s(("open", near(open, 0.87))).answer, Answer::NotChecked(w) if w.contains("Embedding")));
    assert_eq!(s(("open", near(open, 0.85))).answer, Answer::Held);
    // (F_low − 0.1·F_pre − (1 − C)·P)·µ / Q, with F_pre = 22 / (0.2·8 mm) = 13 750 N, F_low = 0.7·F_pre = 9625 N and P = 1475 N.
    let least = (9625. - 1375. - 0.8 * 1475.) * 0.15 / 50.;
    assert!(matches!(s(("slip", near(least, 1.02))).answer, Answer::NotChecked(w) if w.contains("Embedding")), "{slip} {least}");
    assert_eq!(s(("slip", near(least, 0.99))).answer, Answer::Held);
}

/// Each sum with a limit that holds. Before 16 December 2026 all seven were green, and said nothing of what breaks first.
#[test]
fn a_limit_that_holds_is_not_the_whole_answer() {
    let all: [(&'static str, &[(&'static str, &str)], (&'static str, &str)); 7] = [
        ("beam", &[("how", "0"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "400"), ("f", "400"), ("weight", "0")], ("yield", "2")),
        ("bolt", &[("thread", "7"), ("class", "0"), ("n", "2"), ("torque", "22"), ("pull", "2950"), ("push", "100"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")], ("open", "2")),
        ("shaft", &[("d", "14"), ("inner", "0"), ("torque", "2.5"), ("bend", "6"), ("turns", "4000 rpm"), ("l", "160")], ("yield", "2")),
        ("column", &[("ends", "0"), ("section", "0"), ("b", "20"), ("h", "20"), ("l", "1000"), ("f", "500")], ("buckle", "3")),
        ("tube", &[("d", "40"), ("t", "4"), ("p", "5"), ("ends", "0")], ("yield", "2")),
        ("plate", &[("d", "100"), ("t", "3"), ("p", "1"), ("edge", "0")], ("yield", "2")),
        ("bearing", &[("type", "0"), ("c", "3250"), ("c0", "1370"), ("p", "200"), ("turns", "3000 rpm")], ("life", "5000 h")),
    ];
    let green: Vec<&str> = all.into_iter().filter(|(kind, given, limit)| {
        let mut c = Check::new(kind);
        given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
        c.limits.insert(limit.0, limit.1.into());
        let s = Sheet { made: Made { source: "Certificate 1".into(), ..Made::known(0) }, checks: vec![c], ..Sheet::default() };
        let r = s.report(&Now::None, None);
        assert_eq!(r.verdicts[0].answer, Answer::Held, "{kind}: {:?}", r.verdicts);
        r.exit_code() == 0
    }).map(|a| a.0).collect();
    assert!(green.is_empty(), "green as a whole: {green:?}");
}

/// A joint that slips at once, where only the bolt was asked about, and a shaft past its critical speed, where only yield
/// was. Statics has the number, so it has to say it beside the green one, also when the other points are closed.
#[test]
fn a_factor_below_one_is_said_although_nobody_asked() {
    let closed = |mut s: Sheet| {
        let kind = s.checks[0].kind;
        for (_, id, _) in POINTS.iter().filter(|p| p.0 == kind) {
            s.checks[0].seen.insert(id, "see calculation 12-3".into());
        }
        s
    };
    let of = |s: &Sheet, what: &str| s.judge(0).verdicts.iter().find(|v| v.what == what).map(|v| v.answer.clone());
    let slips: Vec<_> = BOLT.into_iter().map(|b| match b.0 { "push" => ("push", "4000"), "torque" => ("torque", "16"), _ => b }).collect();
    let s = closed(check("bolt", &slips, &[("proof", "1.2")]));
    assert_eq!(s.judge(0).verdicts[0].answer, Answer::Held);
    assert!(matches!(of(&s, "Safety factor, joint slip"), Some(Answer::NotChecked(w)) if w.contains("below 1") && w.contains("No limit")), "{:?}", s.judge(0).verdicts);
    assert_eq!(s.report(&Now::None, None).exit_code(), 5);
    let s = closed(check("shaft", &with(&[("turns", "90000 rpm"), ("l", "400")]), &[("yield", "2")]));
    assert!(matches!(of(&s, "Critical speed ratio, bare shaft (critical / running)"), Some(Answer::NotChecked(_))), "{:?}", s.judge(0).verdicts);
    // What is far enough is not said, and what has a limit is said once.
    let s = closed(check("bolt", &BOLT.map(|b| if b.0 == "torque" { ("torque", "16") } else { b }), &[("proof", "1.2")]));
    assert!(s.judge(0).verdicts.len() == 1 && s.report(&Now::None, None).exit_code() == 5, "{:?}", s.judge(0).verdicts);
    // The third one is bolt shear: a joint that slips has it as a point of its own since 25 December 2026, whatever limit is set for slip.
    let s = closed(check("bolt", &slips, &[("proof", "1.2"), ("slip", "1.5")]));
    assert!(s.judge(0).verdicts.len() == 3 && matches!(of(&s, "Bolt shear and hole bearing"), Some(Answer::NotChecked(_))) && of(&s, "Safety factor, joint slip") == Some(Answer::Crossed));
}

/// What the command line prints: no "no value (limit none)" in front of the reason, and the words of a person as theirs.
#[test]
fn the_command_line_says_both_too() {
    let mut s = check("shaft", &SHAFT, &[("yield", "2")]);
    let file = std::env::temp_dir().join(format!("statics-first-missed-{}.check", std::process::id()));
    let run = |s: &Sheet| {
        std::fs::write(&file, s.to_text()).unwrap();
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&file).output().unwrap();
        (o.status.code(), String::from_utf8(o.stdout).unwrap())
    };
    let (code, text) = run(&s);
    assert!(code == Some(5) && text.contains("[not checked] 1 Shaft, fatigue, notches, keyways: At 4000 rpm"), "{code:?} {text}");
    s.checks[0].seen.insert("fatigue", "see fatigue calculation 12-3".into());
    let (code, text) = run(&s);
    std::fs::remove_file(&file).ok();
    assert!(code == Some(5) && text.contains("[statement, not checked here] 1 Shaft, Fatigue, notches, keyways: document given: see fatigue calculation 12-3. Stated by A. Person."), "{code:?} {text}");
}
