//! Rows 120, 126 and 132 of the job list, each through the command itself. The inputs are made up, the numbers worked by hand.

mod r5b;
use r5b::*;

/// Cost: (4000 + 12.5 x 200) x 1.15 = 7475 to (6000 + 14 x 200) x 1.15 = 10120 of 16000. Time: 3 + 4 + 2 = 9 to 4 + 6 + 3 = 13 weeks.
#[test]
fn row_120_judging_a_customer_proposal() {
    let f = "bracket.proposal";
    let (code, v, _) = with("proposal", f, &[]);
    assert_eq!(code, 0, "{v}");
    values(&v, &[("cost of the order, low", 7475.), ("cost of the order, high", 10120.), ("cost of a piece, high", 50.6), ("profit, worst", 36.75), ("ready at the latest", 13.)]);
    // 4600 / (80 - 14.375) = 70.1 and 6900 / (80 - 16.1) = 107.98.
    values(&v, &[("pieces to earn back what is spent once, low cost", 71.), ("pieces to earn back what is spent once, high cost", 108.)]);
    // 1.2 - 1.155 and 5.4 - 5.
    close(margin(&v, "mass"), 0.045, 1e-9);
    close(margin(&v, "load"), 0.4, 1e-9);
    assert!(v["lines"][0].as_str().is_some_and(|l| l.contains("it can be done")));
    assert!(v["lines"].as_array().is_some_and(|l| l.iter().any(|x| x == "the steps that set the date: design, tooling, first parts")), "{v}");
    // Between the best and the worst nobody can say; past the best it fails.
    for (old, new, name, want) in [
        ("ours 1.1 kg, within 5 %", "ours 1.18 kg, within 5 %", "mass", ("Not checked", 5)),
        ("ours 1.1 kg, within 5 %", "ours 1.3 kg, within 5 %", "mass", ("FAIL", 3)),
        ("needed in = 14", "needed in = 11", "delivery", ("Not checked", 5)),
        ("needed in = 14", "needed in = 8", "delivery", ("FAIL", 3)),
        ("price each = 80", "price each = 60", "profit", ("Not checked", 5)),
        ("price each = 80", "price each = 40", "profit", ("FAIL", 3)),
        ("hours free = 400", "hours free = 350", "people", ("Not checked", 5)),
        (", from CALC-3", "", "mass", ("Not checked", 5)),
        ("overhead = 15 %\n", "", "overhead", ("Not checked", 5)),
        ("needed in = 14 weeks\n", "", "delivery", ("Not checked", 5)),
    ] {
        let (code, v, _) = with("proposal", f, &[(old, new)]);
        assert_eq!((result(&v, name), code), want, "{new}");
    }
    refuses("proposal", f, &[("after tooling and trial", "after painting")], "no step before this one");
    refuses("proposal", f, &[("hours free = 400 h", "hours free = 400 days")], "both in h");
    refuses("proposal", f, &[("ours 1.1 kg", "ours 1.1 kN")], "not of the kind");
    refuses("proposal", f, &[("needed in = 14 weeks", "needed in = 90 days")], "one number in weeks");
}

/// The room to the limit over the uncertainty: 0.6 mm / 0.02 mm = 30 and 150 N / 5 N = 30. No failure in n samples shows 90 % reliability
/// with 90 % confidence from ln 0.1 / ln 0.9 = 21.85, so 22 samples.
#[test]
fn row_126_a_test_procedure() {
    let f = "arm.procedure";
    let d = Dir::new();
    let to = d.path("arm.html");
    let (code, v, err) = run(&["test-procedure", &d.file(f, &sample(f)), "--to", &to]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("break, samples needed with no failure", 22.)]);
    close(margin(&v, "tip, instrument"), 26., 1e-9);
    close(margin(&v, "break, instrument"), 26., 1e-9);
    let page = std::fs::read_to_string(&to).expect("the page");
    for word in ["arm 4711 revision C", "screen in place", "a crack is seen", "Hang 500 N on the tip and wait a minute Write down: tip.", "at most 3 mm", "calibrated until 2027-03-01", "<td>22</td>"] {
        assert!(page.contains(word), "{word}");
    }
    assert!(!page.contains("Not finished"));
    for (old, new, name, want) in [
        ("samples 22", "samples 21", "break, samples", ("FAIL", 3)),
        ("until 2027-03-01", "until 2027-01-31", "tip, instrument", ("FAIL", 3)),
        ("range 0 mm to 10 mm", "range 0 mm to 2.5 mm", "tip, instrument", ("FAIL", 3)),
        ("uncertainty 0.02 mm", "uncertainty 0.2 mm", "tip, instrument", ("FAIL", 3)),
        ("expected 2.4 mm", "expected 3.1 mm", "tip, expected to pass", ("FAIL", 3)),
        ("; record tip", "", "tip is recorded", ("FAIL", 3)),
        ("requirement = R2", "requirement = R3: it is not noisy\nrequirement = R2", "R3 is tested", ("FAIL", 3)),
        ("accuracy ratio = 4\n", "", "tip, instrument", ("Not checked", 5)),
        ("stop = a crack is seen\n", "", "when to stop", ("Not checked", 5)),
        ("hazard = the arm may break: screen in place, glasses on\n", "", "hazards", ("Not checked", 5)),
    ] {
        let (code, v, _) = with("test-procedure", f, &[(old, new)]);
        assert_eq!((result(&v, name), code), want, "{new}");
    }
    refuses("test-procedure", f, &[("with dial 1", "with cell 2")], "does not measure this kind");
    refuses("test-procedure", f, &[("for R1", "for R9")], "is no requirement");
    refuses("test-procedure", f, &[("2027-02-01", "2027-02-30")], "calendar");
}

/// Filter: 1500 / 1.5 = 1000 h, every second visit. Seal: 3500 h, every seventh. Bearing: 2000 h, every fourth. Twelve visits to 6000 h:
/// the filter 6 times, the seal once (3500 h) and the grease 3 times: 60 + 35 + 15 = 110 min in 3 years.
#[test]
fn row_132_maintenance_procedures_and_the_schedule() {
    let f = "pump.service";
    let d = Dir::new();
    let to = d.path("pump.html");
    let (code, v, err) = run(&["service-plan", &d.file(f, &sample(f)), "--to", &to]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("visits", 12.), ("filter, every", 1000.), ("seal, every", 3500.), ("bearing, every", 2000.), ("spare P-101, in the plan", 6.), ("spare P-204, in the plan", 1.), ("longest visit", 35.), ("service time in a year", 110. / 3.)]);
    let lines = v["lines"].as_array().expect("lines");
    assert!(lines.iter().any(|l| l == "2000 h: replace filter, grease bearing (15 min)") && lines.iter().any(|l| l == "500 h: nothing is due (0 min)"), "{v}");
    let page = std::fs::read_to_string(&to).expect("the page");
    // The guards come before the first step, both of them for the seal.
    let seal = page.split("<h3>replace seal</h3>").nth(1).and_then(|s| s.split("<h3>").next()).expect("the seal");
    let at = |w: &str| seal.find(w).unwrap_or_else(|| panic!("no {w}"));
    assert!(at("WARNING, pressure: close valve V1") < at("WARNING, turning shaft: switch off") && at("WARNING, turning shaft") < at("Take off the cover"));
    for (old, new, name, want) in [
        ("life 1500 h, factor 1.5", "life 700 h, factor 1.5", "filter, in time", ("FAIL", 3)),
        ("time for a visit = 60 min", "time for a visit = 30 min", "longest visit", ("FAIL", 3)),
        ("step = bearing: Two strokes of grease G2.\n", "", "bearing, steps", ("FAIL", 3)),
        (", spare P-101", "", "filter, spare", ("Not checked", 5)),
        (", life from test 12", "", "seal, its life", ("Not checked", 5)),
        (", hazards turning shaft, life from bearing", ", life from bearing", "bearing, hazards", ("Not checked", 5)),
        ("item = filter", "hazard = hot oil: wait until it is cold\nitem = filter", "hazard hot oil", ("Not checked", 5)),
    ] {
        let (code, v, _) = with("service-plan", f, &[(old, new)]);
        assert_eq!((result(&v, name), code), want, "{new}");
    }
    refuses("service-plan", f, &[("hazards pressure + turning", "hazards presure + turning")], "is no hazard line");
    refuses("service-plan", f, &[("step = bearing", "step = beering")], "is no item");
}
