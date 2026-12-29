//! What a second critic found on 16 December 2026 in the repaired sums, each with the case that showed it.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet, KNOWN};

fn sheet(kind: &'static str, given: &[(&'static str, &str)], limit: (&'static str, &str)) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert(limit.0, limit.1.into());
    Sheet { title: "Critic".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn steel(s: &mut Sheet, name: &str) {
    s.made = Made::known(KNOWN.iter().position(|k| k.0 == name).unwrap_or_else(|| panic!("no {name}")));
}

fn answer(s: &Sheet) -> Answer {
    s.judge(0).verdicts[0].answer.clone()
}

fn page(s: &Sheet) -> String {
    quarter_report::page::page(&s.report(&Now::None, None))
}

#[track_caller]
fn not(a: &Answer, why: &str) {
    assert!(matches!(a, Answer::NotChecked(w) if w.contains(why)), "{a:?} does not say \"{why}\"");
}

/// Polycarbonate, 200 x 20 x 5 mm, 57 N in the middle: 19.83 mm and 1.754 on paper. Bent as far as it is, 22.5 mm and 1.63.
#[test]
fn two_01_a_bar_on_two_supports_bends_more_the_further_it_is_bent() {
    let bar = |how: &str, f: &str, limit| {
        let mut s = sheet("beam", &[("how", how), ("section", "0"), ("b", "20"), ("h", "5"), ("l", "200"), ("f", f), ("weight", "1")], limit);
        (s.made.name, s.made.e, s.made.yields, s.made.density) = ("PC".into(), "2.3 GPa".into(), "60 MPa".into(), "1.2".into());
        s
    };
    not(&answer(&bar("2", "57", ("bend", "21"))), "large deflection");
    not(&answer(&bar("2", "57", ("yield", "1.7"))), "large deflection");
    assert_eq!(answer(&bar("2", "57", ("bend", "23"))), Answer::Held);
    assert_eq!(answer(&bar("2", "57", ("yield", "1.6"))), Answer::Held);
    // All along, 25 % and 20 % at 0.098 of the length: 90 N give 19.57 mm and 27 MPa, so 24.5 mm and 1.85.
    let all = bar("3", "90", ("bend", "24"));
    let j = all.judge(0);
    let (bend, stress) = (j.notes.doubt("bend").unwrap().0, j.notes.doubt("stress").unwrap().0);
    assert!((0.25..0.30).contains(&bend) && (0.20..0.24).contains(&stress), "{bend} {stress}");
    not(&answer(&all), "large deflection");
    // An arm bends less than the sum says.
    assert!(bar("0", "3.5", ("bend", "23")).judge(0).notes.doubt("bend").unwrap().0 < 0.01);
}

/// Round 30 mm, 225 MPa, 704 mm long, 100 kN: 1.21 for a perfectly straight bar, 0.88 by curve c of EN 1993-1-1.
#[test]
fn two_02_a_column_is_never_perfectly_straight() {
    let bar = |limit: &str, f: &str| {
        let mut s = sheet("column", &[("section", "1"), ("d", "30"), ("l", "704"), ("ends", "0"), ("f", f)], ("buckle", limit));
        steel(&mut s, "Steel S235, over 16 to 40 mm thick");
        s
    };
    not(&answer(&bar("1.1", "100 kN")), "buckling curve");
    not(&answer(&bar("1", "100 kN")), "buckling curve");
    assert_eq!(answer(&bar("1.5", "100 kN")), Answer::Crossed);
    assert_eq!(answer(&bar("2", "30 kN")), Answer::Held);
    // Curve d at a slenderness of 0.978: 0.478 of 159 kN is 76.1 kN, and the sum says 121.0.
    let part = bar("1", "100 kN").judge(0).notes.doubt("buckle").unwrap().0;
    assert!((part - (1. - 76.1 / 121.0)).abs() < 5e-3, "{part}");
    // For another material the same room is taken, and it is said that its curve is not known.
    let mut s = bar("1.1", "100 kN");
    (s.made.e, s.made.yields, s.made.source) = ("70 GPa".into(), "225 MPa".into(), "mine".into());
    s.checks[0].given.insert("f", "40 kN".into());
    assert!(s.judge(0).notes.doubt("buckle").unwrap().1.contains("for steel"), "{:?}", s.judge(0).notes.doubts);
    assert!(bar("1", "1").judge(0).verdicts[0].what.contains("straight column"));
}

/// 50 x 50 mm, 3 m, 100 N in the middle: 0.514 mm, and 1.856 mm more by its own 58.9 kg.
#[test]
fn two_03_a_beam_carries_itself_too() {
    let bar = |weight: &str, limit: &str| {
        let mut s = sheet("beam", &[("how", "2"), ("section", "0"), ("b", "50"), ("h", "50"), ("l", "3 m"), ("f", "100"), ("weight", weight)], ("bend", limit));
        steel(&mut s, "Steel S235, over 40 to 100 mm thick");
        s
    };
    not(&answer(&bar("0", "1")), "self-weight");
    assert_eq!(answer(&bar("0", "2.4")), Answer::Held);
    let (part, _) = bar("0", "1").judge(0).notes.doubt("bend").unwrap();
    assert!((part - 1.856 / 0.514).abs() < 0.02, "{part}");
    // It is in the load already.
    assert_eq!(answer(&bar("1", "1")), Answer::Held);
    // An older sheet does not say, so there is room for it.
    let mut s = bar("0", "1");
    s.checks[0].given.remove("weight");
    not(&answer(&s), "self-weight");
    s.made.density.clear();
    assert!(page(&s).contains("The self-weight is neglected. Without a density its size cannot be determined"), "{}", page(&s));
}

#[test]
fn two_04_the_room_stands_on_the_page_when_a_limit_is_held() {
    let s = sheet("plate", &[("d", "100"), ("t", "10"), ("p", "100 bar"), ("edge", "0")], ("bulge", "0.07"));
    assert_eq!(answer(&s), Answer::Held);
    let p = page(&s);
    assert!(p.contains("Shear is neglected. It adds about 18.29 %") && p.contains("0.06007 mm"), "{p}");
    // Other things that are left out, such as a pulley, can make it worse still.
    assert!(p.contains("with this effect included") && !p.contains("at its worst,"));
    // In the table of limits too.
    assert!(s.judge(0).verdicts[0].found.contains("up to 0.06007 mm"), "{}", s.judge(0).verdicts[0].found);
    let s = sheet("shaft", &[("d", "3.99"), ("inner", "0"), ("torque", "0.278"), ("bend", "0.464"), ("turns", "4000"), ("l", "20"), ("over", "20")], ("whirl", "1.5"));
    assert!(s.judge(0).verdicts[0].found.contains("down to") && page(&s).contains("lower the critical speed by up to"), "{}", page(&s));
}

/// S355 "up to 16 mm thick" for a shaft of 70 mm: 355 MPa and 1.55, where its source has 325 MPa and 1.42.
#[test]
fn two_05_a_yield_stress_goes_with_a_thickness() {
    let shaft = |name: &str| {
        let mut s = sheet("shaft", &[("d", "70"), ("inner", "0"), ("torque", "0"), ("bend", "7.7 kN·m"), ("turns", "100"), ("l", "1 m"), ("over", "1 m")], ("yield", "1.5"));
        steel(&mut s, name);
        s
    };
    not(&answer(&shaft("Steel S355, up to 16 mm thick")), "Steel S355, over 63 to 80 mm thick");
    assert_eq!(answer(&shaft("Steel S355, over 63 to 80 mm thick")), Answer::Crossed);
    assert!((shaft("Steel S355, over 63 to 80 mm thick").judge(0).verdicts[0].value.unwrap() - 1.421).abs() < 2e-3);
    let mut thick = shaft("Steel S355, over 63 to 80 mm thick");
    thick.checks[0].given.insert("d", "120".into());
    not(&answer(&thick), "no value for that");
    // What counts is the wall, the thicker one of web and flange, and the thinner side of a flat bar.
    for (given, holds) in [(&[("section", "0"), ("b", "60"), ("h", "15")][..], true), (&[("section", "0"), ("b", "60"), ("h", "17")], false), (&[("section", "3"), ("b", "60"), ("h", "60"), ("t", "5")], true), (&[("section", "4"), ("b", "60"), ("h", "90"), ("t", "10"), ("w", "18")], false)] {
        let s = sheet("beam", &[&[("how", "0"), ("l", "600"), ("f", "10")][..], given].concat(), ("yield", "1.5"));
        assert_eq!(answer(&s) == Answer::Held, holds, "{given:?} {:?}", answer(&s));
    }
    // A typed material has no range. Then it is said.
    let mut s = shaft("Steel S355, up to 16 mm thick");
    s.made.source = "Certificate 1".into();
    assert!(page(&s).contains("drops with thickness"), "{}", page(&s));
}

/// 10 mm, 20 N·m: 0.578° over the 40 mm between its bearings, 1.73° over the 120 mm to its pulley.
#[test]
fn two_06_a_shaft_twists_over_the_way_of_its_torque() {
    let shaft = |over: &str| sheet("shaft", &[("d", "10"), ("inner", "0"), ("torque", "20"), ("bend", "0"), ("turns", "100"), ("l", "60"), ("over", over)], ("twist", "1"));
    assert_eq!(answer(&shaft("120")), Answer::Crossed);
    assert!((shaft("120").judge(0).verdicts[0].value.unwrap() - 1.734).abs() < 2e-3);
    assert_eq!(answer(&shaft("40")), Answer::Held);
    not(&answer(&shaft("")), "length under torque");
    let mut old = shaft("");
    old.checks[0].given.remove("over");
    not(&answer(&old), "length under torque");
}

#[test]
fn two_07_the_use_of_the_proof_load_says_which_tension_it_means() {
    let s = sheet("bolt", &[("thread", "7"), ("class", "0"), ("n", "1"), ("torque", "25"), ("pull", "0"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25")], ("use", "0.75"));
    let j = s.judge(0);
    assert!(j.verdicts[0].answer == Answer::Held && j.verdicts[0].what.contains("Nominal preload"), "{:?}", j.verdicts);
    let high = j.outs.iter().find(|o| o.id == "use_high").unwrap().value;
    assert!((high - 0.920).abs() < 1e-3, "{high}");
    assert!(page(&s).contains("The ratio of preload to proof load uses the nominal preload"));
}

#[test]
fn two_08_a_limit_stands_there_as_it_was_typed() {
    // 50 N on 20 x 10 mm, 600.6 mm long: 10.32 mm, and a limit of 10.26 mm.
    let s = sheet("beam", &[("how", "0"), ("section", "0"), ("b", "20"), ("h", "10"), ("l", "600.6"), ("f", "50"), ("weight", "1")], ("bend", "10.26"));
    let j = s.judge(0);
    assert_eq!((j.verdicts[0].answer.clone(), j.verdicts[0].range()), (Answer::Crossed, "≤ 10.26 mm".into()));
    assert!(j.verdicts[0].found.starts_with("10.32 mm"), "{}", j.verdicts[0].found);
    let p = page(&s);
    assert!(p.contains("Limit: Deflection (max)") && p.contains("10.26 mm"), "{p}");
}

#[test]
fn two_09_metal_settles_too() {
    let s = sheet("bolt", &[], ("slip", "1"));
    assert!(s.checks[0].sum().leaves_out.iter().any(|l| l.contains("Embedding") && l.contains("also in metal") && l.contains("short")));
}

#[test]
fn two_10_a_shaft_is_told_in_turns_a_minute() {
    let s = sheet("shaft", &[("d", "3.99"), ("inner", "0"), ("torque", "0.278"), ("bend", "0.464"), ("turns", "4000"), ("l", "20"), ("over", "20")], ("whirl", "1.5"));
    let p = page(&s);
    assert!(p.contains("/ 4000 rpm") && !p.contains("Hz"), "{p}");
    let b = page(&sheet("bearing", &[("type", "0"), ("c", "50.9 kN"), ("p", "3780"), ("turns", "800")], ("life", "50000")));
    assert!(b.contains("/ 800 rpm") && !b.contains("Hz"), "{b}");
    // A beam that shakes stays in Hz.
    assert!(page(&sheet("beam", &[("how", "0"), ("section", "0"), ("b", "20"), ("h", "10"), ("l", "200"), ("f", "50")], ("yield", "2"))).contains(" Hz"));
}
