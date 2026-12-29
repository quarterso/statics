//! Inch threads, metric fine threads and the grades of inch bolts: the list against printed tables, and the bolted joint and the
//! tapped hole with them, from a sheet to the verdict.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sheet::{listed_words, words, Judged};
use statics::sums::{called, limits_of_inch, listed, Ask, Thread, CLASSES, GRADES, MORE, OWN, THREADS};

const INCH: f64 = 0.0254;
const LBF: f64 = 4.448_221_615_260_5;
const KSI: f64 = 6.894_757_293e6;

fn named(name: &str) -> Thread {
    listed(called(name).unwrap_or_else(|| panic!("no thread {name}"))).unwrap()
}

fn joint(given: &[(&str, &str)]) -> String {
    let lines: String = given.iter().map(|(k, v)| format!("x [{k}] = {v}\n")).collect();
    format!("Statics check sheet 1\n\ntitle = Inch\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\n{lines}\nend of the sheet\n")
}

#[track_caller]
fn not_checked(j: &Judged, why: &str) {
    assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains(why)), "no \"{why}\" in {:?}", j.verdicts[0]);
}

/// Tensile stress areas in in², as Machinery's Handbook and Shigley, table 8-2, print them after ASME B1.1. Four were read at an opened
/// source: 1/4-20 and 5/8-11 in Sandia SAND2008-0371, 1/2-13 and 1/2-20 in the slides MER419 of Union College. The others are from memory.
const PRINTED: [(&str, f64); 32] = [
    ("No. 4-40 UNC", 0.00604), ("No. 5-40 UNC", 0.00796), ("No. 6-32 UNC", 0.00909), ("No. 8-32 UNC", 0.0140), ("No. 10-24 UNC", 0.0175), ("No. 12-24 UNC", 0.0242), ("1/4-20 UNC", 0.0318), ("5/16-18 UNC", 0.0524), ("3/8-16 UNC", 0.0775), ("7/16-14 UNC", 0.1063), ("1/2-13 UNC", 0.1419), ("9/16-12 UNC", 0.182), ("5/8-11 UNC", 0.226), ("3/4-10 UNC", 0.334), ("7/8-9 UNC", 0.462), ("1-8 UNC", 0.606),
    ("No. 4-48 UNF", 0.00661), ("No. 5-44 UNF", 0.00830), ("No. 6-40 UNF", 0.01015), ("No. 8-36 UNF", 0.01474), ("No. 10-32 UNF", 0.0200), ("No. 12-28 UNF", 0.0258), ("1/4-28 UNF", 0.0364), ("5/16-24 UNF", 0.0580), ("3/8-24 UNF", 0.0878), ("7/16-20 UNF", 0.1187), ("1/2-20 UNF", 0.1599), ("9/16-18 UNF", 0.203), ("5/8-18 UNF", 0.256), ("3/4-16 UNF", 0.373), ("7/8-14 UNF", 0.509), ("1-12 UNF", 0.663),
];

/// The same in mm², ISO 898-1, tables 4 to 7, from memory.
const PRINTED_MM: [(&str, f64); 18] = [
    ("M14", 115.), ("M18", 192.), ("M22", 303.), ("M27", 459.), ("M30", 561.),
    ("M8x1", 39.2), ("M10x1", 64.5), ("M10x1.25", 61.2), ("M12x1.25", 92.1), ("M12x1.5", 88.1), ("M14x1.5", 125.), ("M16x1.5", 167.), ("M18x1.5", 216.), ("M20x1.5", 272.), ("M22x1.5", 333.), ("M24x2", 384.), ("M27x2", 496.), ("M30x2", 621.),
];

#[test]
fn every_stress_area_is_the_one_of_the_printed_tables() {
    assert_eq!(MORE.len(), PRINTED.len() + PRINTED_MM.len(), "a thread without a printed area");
    for (name, want) in PRINTED {
        let t = named(name);
        assert!(t.inch && t.name == name && t.fine == name.ends_with("UNF"), "{t:?}");
        near(t.area() / INCH / INCH, want, 2e-3);
    }
    for (name, want) in PRINTED_MM {
        let t = named(name);
        assert!(!t.inch && t.name == name && t.fine == name.contains('x'), "{t:?}");
        near(t.area() * 1e6, want, 4e-3);
    }
    // Ours, not the metric rule on an inch thread: with 0.9382 the area of 1/2-13 would be 0.1428 and not 0.1419 in².
    near(named("1/2-13").area() / INCH / INCH, 0.1419, 3e-4);
}

/// The places of the first 13 and of "Other" are kept: older tests and tools use them.
#[test]
fn the_older_places_stay_and_the_list_shows_the_own_values_last() {
    let all = words(&Ask::Thread);
    assert_eq!((all.len(), all[6], all[8], all[13], all[14]), (64, "M6", "M10", OWN, "M14"));
    assert!(listed(13).is_none() && listed(64).is_none() && THREADS.iter().enumerate().all(|(n, t)| listed(n).is_some_and(|l| l.name == t.0)));
    let grades = words(&Ask::Class);
    assert_eq!((grades.len(), grades[0], grades[6], grades[7]), (CLASSES.len() + 1 + GRADES.len(), "8.8", OWN, "SAE J429 grade 2"));
    for a in [Ask::Thread, Ask::Class] {
        let shown = listed_words(&a);
        assert_eq!(shown.last().unwrap().1, OWN);
        assert!(shown.len() == words(&a).len() && shown.iter().all(|(n, w)| words(&a)[*n] == *w));
    }
}

#[test]
fn a_thread_is_read_as_people_write_it_and_no_other_one_is_taken_for_it() {
    for (said, name) in [("1/4-20", "1/4-20 UNC"), ("#10-32", "No. 10-32 UNF"), ("10-24 unc", "No. 10-24 UNC"), ("1/2-20 UNF", "1/2-20 UNF"), ("M8 × 1", "M8x1"), ("m10x1.5", "M10"), ("M10x1.25", "M10x1.25"), ("1-8", "1-8 UNC")] {
        assert_eq!(called(said).and_then(listed).map(|t| t.name), Some(name), "{said}");
    }
    // The wrong series, a pitch that is not there, a class of fit and no pitch at all.
    for said in ["1/4-20 UNF", "10-32 UNC", "1/4-24", "1/4-20 UNC-3A", "1/4", "M10x2", "M7", "UNC", "", OWN] {
        assert_eq!(called(said), None, "{said}");
    }
}

/// Sandia SAND2008-0371, table C2: 5/8-11 of the classes 1A and 1B. Least pitch and major diameter of the bolt 0.5561 and 0.6052 in,
/// largest minor and pitch diameter of the hole 0.5460 and 0.5767 in. The formulas for 2A and 2B share all but their factors with it.
#[test]
fn the_limits_of_size_of_an_inch_thread() {
    let of = |name: &str, wide| { let t = named(name); limits_of_inch(t.d, t.p, wide).map(|v| v / INCH) };
    for (got, want) in of("5/8-11", true).iter().zip([0.6052, 0.5561, 0.5460, 0.5767]) {
        assert!((got - want).abs() < 1.1e-4, "{got} and not {want}");
    }
    // Classes 2A and 2B as Machinery's Handbook prints them, from memory, to a thousandth of an inch or better. The handbook rounds the minor
    // diameter of the hole to three places.
    for (name, want) in [("4-40", [0.1061, 0.0925, 0.0939, 0.0991]), ("10-32", [0.1831, 0.1658, 0.1640, 0.1736]), ("1/4-20", [0.2408, 0.2127, 0.207, 0.2224]), ("3/8-16", [0.3643, 0.3287, 0.321, 0.3401]), ("1/2-13", [0.4876, 0.4435, 0.434, 0.4565]), ("1/2-20", [0.4906, 0.4619, 0.457, 0.4731]), ("1-8", [0.9830, 0.9100, 0.890, 0.9276])] {
        for (n, (got, want)) in of(name, false).iter().zip(want).enumerate() {
            assert!((got - want).abs() < if n == 2 { 6e-4 } else { 1.5e-4 }, "{name}, {n}: {got} and not {want}");
        }
    }
}

/// 1/2-13 of grade 5: proof load 85 ksi · 0.1419 in² = 12 060 lbf, SAE J429 prints 12 100. A torque of 65 lbf·ft at K = 0.2 is a preload of
/// 780 / (0.2 · 0.5) = 7800 lbf, and a pull of 4000 lbf at C = 0.25 makes it 8800 lbf: a factor of 1.3706, and 1.0953 with the torsion
/// of tightening (worked out in another program). Separation: 7800 / (0.75 · 4000) = 2.6.
const HALF: [(&str, &str); 14] = [
    ("thread", "1/2-13 UNC"), ("class", "SAE J429 grade 5"), ("n", "1"), ("tight", "By a torque"), ("torque", "780 lbf*in"), ("pull", "4000 lbf"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.25"), ("scatter", "0"), ("limit proof", "1.05"), ("limit open", "2"), ("change", "Steady"),
];

#[test]
fn a_joint_with_an_inch_bolt_passes_and_fails_by_its_grade() {
    let j = judge(&joint(&HALF), &[]);
    near(value(&j, "area") / INCH / INCH, 0.1419, 3e-4);
    near(value(&j, "preload"), 7800. * LBF, 1e-9);
    near(value(&j, "proof"), 1.370_610_44, 1e-6);
    near(value(&j, "open"), 2.6, 1e-9);
    assert!(j.verdicts[..2].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // The strengths are not in every hand, so the page prints those that it took.
    assert!(j.notes.said.iter().any(|s| s.contains("proof strength 85 ksi") && s.contains("tensile strength 120 ksi")), "{:?}", j.notes.said);
    // Just over: the factor is 1.3706, and the limit 1.38.
    assert_eq!(judge(&joint(&HALF), &[("limit proof", "1.38")]).verdicts[0].answer, Answer::Crossed);
    // Between the two it is not called: the torsion decides.
    assert!(matches!(judge(&joint(&HALF), &[("limit proof", "1.2")]).verdicts[0].answer, Answer::NotChecked(_)));
    // Grade 2 of the same size has 55 ksi: 7804 lbf, and 8800 lbf are on the bolt.
    assert_eq!(judge(&joint(&HALF), &[("class", "SAE J429 grade 2"), ("limit proof", "1")]).verdicts[0].answer, Answer::Crossed);
    // Written short it is the same bolt, and it is saved with its whole name.
    near(value(&judge(&joint(&HALF), &[("thread", "1/2-13")]), "proof"), 1.370_610_44, 1e-6);
    // The preload as a part of the yield strength: 0.6 · 92 ksi · 0.14190 in² = 7833 lbf.
    let part = [("tight", "To a part of the yield strength of the property class"), ("part", "60 %")];
    near(value(&judge(&joint(&HALF), &part), "preload"), 0.6 * 92e3 * 0.141_898_49 * LBF, 1e-6);
}

/// Proof loads in lbf as SAE J429 prints them for its grades, from memory. They are rounded to 50 or 100 lbf.
#[test]
fn the_proof_loads_of_the_grades() {
    for (thread, class, want) in [("1/4-20", "SAE J429 grade 5", 2700.), ("3/8-16", "SAE J429 grade 5", 6600.), ("1/2-13", "SAE J429 grade 5", 12_100.), ("3/4-10", "SAE J429 grade 5", 28_400.), ("1-8", "SAE J429 grade 5", 51_500.), ("1/2-13", "SAE J429 grade 2", 7800.), ("1/2-13", "SAE J429 grade 8", 17_050.), ("3/4-10", "SAE J429 grade 8", 40_100.), ("1-8", "SAE J429 grade 8", 72_700.)] {
        let j = judge(&joint(&HALF), &[("thread", thread), ("class", class)]);
        near(value(&j, "preload") / value(&j, "use") / LBF, want, 6e-3);
    }
}

/// A bracket on four 1/2-13 bolts. Placed by hand: 800 lbf hang 10 in in front of the wall on bolts 8 in apart in height, so the upper two have
/// 8000 / (2 · 8) = 500 lbf each, and every bolt has 200 lbf across.
#[test]
fn the_bolt_pattern_takes_inch_bolts() {
    let places = [("layout", "By their places: 4 bolts"), ("x1", "0"), ("y1", "0"), ("x2", "6 in"), ("y2", "0"), ("x3", "0"), ("y3", "8 in"), ("x4", "6 in"), ("y4", "8 in"), ("fx", "0"), ("fy", "-800 lbf"), ("fz", "0"), ("px", "3 in"), ("py", "4 in"), ("pz", "10 in"), ("mx", "0"), ("my", "0"), ("mz", "0"), ("limit slip", "1")];
    let j = judge(&joint(&HALF), &places);
    near(value(&j, "pull"), 500. * LBF, 1e-9);
    near(value(&j, "push"), 200. * LBF, 1e-9);
    near(value(&j, "proof"), 85e3 * 0.141_898_49 / (7800. + 125.), 1e-6);
    assert!(j.verdicts[..3].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // 85 000 · 0.14190 / 7925 = 1.52196, so 1.53 is not held.
    assert_eq!(judge(&joint(&HALF), &[&places[..], &[("limit proof", "1.53")]].concat()).verdicts[0].answer, Answer::Crossed);
}

/// What does not belong together gets no number.
#[test]
fn a_grade_on_the_wrong_thread_passes_nothing() {
    for (thread, class, why) in [
        ("1/2-13 UNC", "8.8", "a class of metric bolts"), ("M12", "SAE J429 grade 5", "a grade of inch bolts"), ("M12x1.25", "SAE J429 grade 8", "a grade of inch bolts"),
        ("No. 10-32 UNF", "SAE J429 grade 5", "diameters from 0.25 to 1.5 in"), ("3/8-16 UNC", "ASTM F3125 grade A325", "diameters from 0.5 to 1 in"), ("1/2-20 UNF", "ASTM F3125 grade A490", "coarse threads only"),
    ] {
        let j = judge(&joint(&HALF), &[("thread", thread), ("class", class)]);
        not_checked(&j, why);
        assert!(j.outs.is_empty() && j.verdicts.iter().all(|v| v.answer != Answer::Held));
        assert_eq!(check("inch-wrong", &with(&joint(&HALF), &[("thread", thread), ("class", class)])).0, 5);
    }
    // No. 10 in socket heads is there, and a size that no list has can be typed.
    assert_eq!(judge(&joint(&HALF), &[("thread", "10-32"), ("class", "ASTM A574 socket head"), ("torque", "50 lbf*in"), ("pull", "100 lbf")]).verdicts[0].answer, Answer::Held);
    let own = [("thread", OWN), ("own_d", "1.25 in"), ("own_a", "0.969 in2"), ("torque", "9000 lbf*in")];
    // Over 1 in grade 5 has 74 ksi: 71 706 lbf for a bolt with 36 000 + 1000 lbf.
    near(value(&judge(&joint(&HALF), &own), "proof"), 74. * 969. / 37_000., 1e-9);
    // A thread that nobody has is refused with the file, and the answer names what there is.
    let (code, text) = check("inch-no-thread", &with(&joint(&HALF), &[("thread", "1/2-14 UNC")]));
    assert!(code == 2 && text.contains("1/2-13 UNC"), "{code}: {text}");
}

/// Metric fine: M10x1.25 of class 10.9 has a proof load of 830 · 61.2 = 50 800 N, ISO 898-1, table 7.
#[test]
fn a_metric_fine_thread_with_a_property_class() {
    let j = judge(&joint(&HALF), &[("thread", "M10x1.25"), ("class", "10.9"), ("torque", "50 N*m"), ("pull", "10 kN")]);
    near(value(&j, "preload") / value(&j, "use"), 50_800., 2e-3);
    near(value(&j, "proof"), 830. * 61.199 / 27_500., 1e-3);
    assert_eq!(j.verdicts[0].answer, Answer::Held);
    // M18 of class 8.8 has 600 MPa, and not 580.
    let j = judge(&joint(&HALF), &[("thread", "M18x1.5"), ("class", "8.8")]);
    near(value(&j, "preload") / value(&j, "use"), 600. * 216., 2e-3);
}

/// Thread stripping in the joint, by hand with the limits of 1/2-13: least major diameter 0.48766 in, largest pitch diameter of the hole
/// 0.45649 in. 0.5 in engaged: A_n = π · 0.5 · 0.48766 · (0.5 + 0.57735 · 0.031168 · 13) = 0.56220 in², A_s = 0.39162 in².
#[test]
fn an_inch_thread_strips_at_its_own_limits() {
    let nut = [("nut_by", "Work it out"), ("le", "0.5 in"), ("nut_s", "40 ksi"), ("nut_d", "Yes: 5 % elongation at break or more"), ("limit thread", "1.4")];
    let j = judge(&joint(&HALF), &nut);
    near(value(&j, "strip_n"), 0.577 * 40e3 * 0.562_200_5 * LBF, 1e-5);
    near(value(&j, "strip_s"), 0.577 * 85e3 * 0.391_616_7 * LBF, 1e-5);
    // 12 975.6 lbf against 8800 lbf: 1.4745.
    near(value(&j, "thread"), 1.474_50, 1e-4);
    let of = |j: &Judged| j.verdicts.iter().find(|v| v.what.contains("thread stripping")).unwrap().answer.clone();
    assert_eq!(of(&j), Answer::Held);
    assert_eq!(of(&judge(&joint(&HALF), &[&nut[..4], &[("limit thread", "1.5")]].concat())), Answer::Crossed);
    assert!(j.notes.said.iter().any(|s| s.contains("2A and the thread round it 2B")));
}

/// The same thread in a tapped hole of 6061-T6 with a tensile strength of 310 MPa, 0.75 in engaged. Worked out in another program from the
/// formulas above: the screw breaks at 120 ksi · 0.14190 in² = 17 028 lbf (SAE J429 prints 17 000), the hole strips at 21 878 lbf. That is
/// 1.28482, and 1.01715 for a screw that is 336/266 times as strong as its least strength.
#[test]
fn an_inch_screw_in_a_tapped_hole() {
    let base = with(statics::sample::TAP, &[("thread", "1/2-13 UNC"), ("class", "SAE J429 grade 5"), ("le", "0.75 in"), ("ls", "1.5 in"), ("load", "6000 lbf"), ("limit holds", "2"), ("limit first", "1")]);
    let j = judge(&base, &[]);
    near(value(&j, "tension"), 17_027.819 * LBF, 1e-6);
    near(value(&j, "hole"), 21_877.667 * LBF, 1e-6);
    near(value(&j, "screw"), 40_673.308 * LBF, 1e-6);
    near(value(&j, "first"), 1.284_819, 1e-6);
    assert!(j.verdicts[..2].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    assert!(page(&base).contains("2A") && !page(&base).contains("tolerance 6g"));
    // 0.5 in: 14 585 lbf, so the hole strips first: 0.85655.
    let j = judge(&base, &[("le", "0.5 in")]);
    near(value(&j, "first"), 0.856_546, 1e-6);
    assert_eq!(j.verdicts[1].answer, Answer::Crossed);
    // Typed as own values it would get the limits of a metric thread. It is sent to the list.
    not_checked(&judge(&base, &[("thread", OWN), ("own_d", "0.5 in"), ("own_p", "0.076923 in"), ("class", OWN), ("own_proof", "85 ksi"), ("own_su", "120 ksi")]), "an inch thread");
    not_checked(&judge(&base, &[("class", "8.8")]), "a class of metric bolts");
}

#[test]
fn the_grades_fall_with_size_and_never_yield_below_their_proof_stress() {
    for g in &GRADES {
        let all: Vec<[f64; 5]> = g.ranges().collect();
        for [a, b, proof, yields, tensile] in &all {
            assert!(a < b && proof < yields && yields < tensile, "{}", g.name);
        }
        assert!(all.windows(2).all(|w| w[0][1] == w[1][0] && w[0][2] > w[1][2]), "{}", g.name);
    }
    near(85. * KSI, 586e6, 1e-3);
}

#[test]
fn the_thread_list_on_the_command_line() {
    let (code, text) = statics(&["threads"]);
    assert!(code == 0 && line(&text, "1/4-20 UNC").contains("0.0318") && line(&text, "M10x1.25").contains("61.2"), "{code}: {text}");
    let (code, text) = statics(&["threads", "unf"]);
    assert!(code == 0 && text.contains("1/2-20 UNF") && !text.contains(" UNC") && !text.contains("M10"), "{code}: {text}");
    let (code, text) = statics(&["threads", "#10-32", "--json"]);
    assert!(code == 0 && text.contains("\"No. 10-32 UNF\""), "{code}: {text}");
    let (code, text) = statics(&["threads", "--grades"]);
    assert!(code == 0 && line(&text, "SAE J429 grade 8").contains("120"), "{code}: {text}");
    let (code, text) = statics(&["threads", "1/2-14"]);
    assert!(code == 2 && text.contains("is not a listed thread"), "{code}: {text}");
    assert_eq!(statics(&["threads", "--grade"]).0, 2);
}
