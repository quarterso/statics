//! Jobs that worked half way, driven from the file to the answer as a person does: a sheet is written, `statics check` reads it,
//! and what it prints, its exit code and its page are read back. The hand sums stand beside each test.

use std::process::Command;

use statics::sheet::{Check, Made, Sheet};

mod common;
use common::TempDir;

/// Exit code, what it printed, and its JSON.
fn run(d: &TempDir, s: &Sheet) -> (Option<i32>, String, serde_json::Value) {
    let f = d.write("one.check", &s.to_text());
    let go = |more: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).args(more).output().unwrap();
        (o.status.code(), String::from_utf8(o.stdout).unwrap())
    };
    let (code, text) = go(&[]);
    (code, text, serde_json::from_str(&go(&["--json"]).1).unwrap())
}

fn sheet(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Close".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn value(j: &serde_json::Value, id: &str) -> f64 {
    j["checks"][0]["results"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("no {id} in {j}"))["value"].as_f64().unwrap()
}

#[track_caller]
fn near(ours: f64, want: f64, part: f64) {
    assert!((ours - want).abs() <= want.abs() * part, "{ours} and not {want}");
}

/// The lines of one limit.
#[track_caller]
fn says(text: &str, start: &str, more: &str) {
    assert!(text.lines().any(|l| l.starts_with(start) && l.contains(more)), "no line \"{start}\" with \"{more}\" in\n{text}");
}

/// Job 53. A 12 mm shaft, a 30 mm hub, 15 mm long, E 210 GPa, S 235 MPa, interference 0.008 to 0.012 mm, µ 0.12 that holds and
/// 0.2 at most while it is pressed. By hand: k_h = (900 + 144)/(900 − 144) = 1.380952, p at 0.012 = 210000·0.012/(12·2.380952)
/// = 88.2 MPa and at 0.008 = 58.8 MPa. Hub: hoop 88.2·1.380952 = 121.8 MPa, von Mises 88.2·√(1.907029 + 1.380952 + 1) =
/// 182.640 MPa, 235/182.640 = 1.286687. Pressed in: 0.2·88.2·π·12·15 = 9975.18 N. It slips at 0.12·58.8·π·12·15 = 3990.07 N.
#[test]
fn job_53_a_press_fit_from_its_file_to_its_verdicts() {
    let d = TempDir::new("close-press");
    let fit = [("d", "12"), ("l", "15"), ("od", "30"), ("dd", "0.008"), ("dx", "0.012"), ("mu", "0.12"), ("mup", "0.2"), ("ax", "2 kN"), ("change", "1")];
    let (code, text, j) = run(&d, &sheet("press", &fit, &[("yield", "1.2"), ("slip", "1.5"), ("push", "15 kN")]));
    assert_eq!(code, Some(5), "{text}");
    for (id, want) in [("pressure", 88.2e6), ("held", 58.8e6), ("hoop", 121.8e6), ("hub", 182.640e6), ("yield", 1.286687), ("push", 9975.18), ("axial", 3990.07), ("slip", 1.995037)] {
        near(value(&j, id), want, 1e-5);
    }
    says(&text, "[pass] 1 Press fit, largest force to press the shaft in", "9975 N (up to 13");
    // The press has less than the formula and its room need: 12 kN is over 9975 N and under 13 566 N, so it is no pass.
    let of = |given: &[(&'static str, &str)], limit: &str| run(&d, &sheet("press", given, &[("push", limit)]));
    says(&of(&fit, "12 kN").1, "[not checked] 1 Press fit, largest force", "36 %");
    let (code, text, _) = of(&fit, "9 kN");
    assert_eq!(code, Some(3), "{text}");
    // Without the friction of pressing, or with one under that which holds, nothing is passed.
    let without: Vec<_> = fit.into_iter().filter(|g| g.0 != "mup").collect();
    says(&of(&without, "100 kN").1, "[not checked] 1 Press fit, largest force", "highest coefficient of friction");
    let low: Vec<_> = without.iter().copied().chain([("mup", "0.05")]).collect();
    says(&of(&low, "100 kN").1, "[not checked] 1 Press fit, largest force", "highest friction");
    // The largest interference decides on yield: 0.008 alone would pass 1.5, and 0.012 does not.
    let (code, text, _) = run(&d, &sheet("press", &fit, &[("yield", "1.5")]));
    assert_eq!(code, Some(3), "{text}");
    for (dx, why) in [("0.001", "smaller"), ("nan", "Largest"), ("5 N", "Largest"), ("0", "Largest")] {
        let bad: Vec<_> = fit.into_iter().map(|g| if g.0 == "dx" { ("dx", dx) } else { g }).collect();
        says(&run(&d, &sheet("press", &bad, &[("yield", "1")])).1, "[not checked]", why);
    }
}

const JOINT: [(&str, &str); 10] = [("thread", "7"), ("class", "0"), ("n", "4"), ("torque", "22 N·m"), ("pull", "8 kN"), ("push", "1 kN"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25")];

fn with(base: &[(&'static str, &'static str)], more: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    base.iter().filter(|b| !more.iter().any(|m| m.0 == b.0)).chain(more).copied().collect()
}

/// Job 64. Four M8 of class 8.8 at 22 N·m, K 0.2, scatter 25 %, C 0.2, µ 0.15. By hand: F_pre = 22/(0.2·0.008) = 13 750 N, so
/// 17 187.5 N at most and 10 312.5 N at least. A = π/4·(8 − 0.9382·1.25)² = 36.608 mm², S_p·A = 21 232.9 N. For each bolt the
/// cases are 2000 N and 250 N, 5000 N and 100 N, 0 and 1250 N. Proof: 21 232.9/(17 187.5 + 0.2·5000) = 1.167445, by case 2.
/// Separation: 10 312.5/(0.8·5000) = 2.578125, by case 2. Slip: 5.2275, 9.46875 and 10 312.5·0.15/1250 = 1.2375, by case 3.
#[test]
fn job_64_a_bolted_joint_is_held_by_the_worst_of_its_load_cases() {
    let d = TempDir::new("close-cases");
    let all = with(&JOINT, &[("cases", "2"), ("pull2", "20 kN"), ("push2", "400 N"), ("pull3", "0"), ("push3", "5 kN")]);
    let (code, text, j) = run(&d, &sheet("bolt", &all, &[("proof", "1"), ("open", "2"), ("slip", "1.5")]));
    assert_eq!(code, Some(3), "{text}");
    for (id, want) in [("proof", 1.167445), ("open", 2.578125), ("slip", 1.2375), ("open_1", 6.445313), ("open_2", 2.578125), ("slip_1", 5.2275), ("slip_2", 9.46875), ("slip_3", 1.2375), ("most_2", 18187.5), ("most_3", 17187.5)] {
        near(value(&j, id), want, 1e-6);
    }
    says(&text, "[pass] 1 Bolted joint, safety factor, joint separation", "2.578");
    says(&text, "[fail] 1 Bolted joint, safety factor, joint slip", "1.238");
    // The first case alone holds the same limit for slip.
    let (_, text, j) = run(&d, &sheet("bolt", &JOINT, &[("slip", "1.5")]));
    says(&text, "[pass] 1 Bolted joint, safety factor, joint slip", "5.228");
    near(value(&j, "slip"), 5.2275, 1e-9);
    // The settled metal can move the worst case: 10 % of the nominal 13 750 N goes off. Case A (9.8 kN, 10 N) has 512.5·0.15/10 = 7.69 and
    // then nothing. Case B (0, 200 N) has 7.73 and then 6.70. A limit of 6 holds for neither to be called.
    let two = with(&JOINT, &[("n", "1"), ("cases", "1"), ("pull", "12250 N"), ("push", "10 N"), ("pull2", "0"), ("push2", "200 N")]);
    says(&run(&d, &sheet("bolt", &two, &[("slip", "6")])).1, "[not checked] 1 Bolted joint, safety factor, joint slip", "Embedding");
    // A case that is not filled in, or is no number, passes nothing.
    for bad in ["", "abc", "nan", "5 mm"] {
        let (code, text, _) = run(&d, &sheet("bolt", &with(&all, &[("push3", bad)]), &[("slip", "1")]));
        assert_eq!(code, Some(5), "{bad}: {text}");
        says(&text, "[not checked]", "Case 3: total shear load");
    }
    // One case that opens the joint is a slip factor of nothing, whatever the others do.
    let (code, _, j) = run(&d, &sheet("bolt", &with(&all, &[("pull2", "80 kN")]), &[("slip", "1")]));
    assert!(code == Some(3) && value(&j, "slip") == 0. && value(&j, "slip_2") == 0. && value(&j, "slip_1") > 5.);
}

/// Job 54, the joint. The same bolts in aluminum parts: 23.6 against 12 µm/m/K, 60 K up and 40 K down, E 205 GPa. By hand:
/// 205 000·π·4²·0.8·11.6e-6 = 95.62505 N for each K. Heat adds 5737.50 N and cold takes 3825.00 N. Proof: 21 232.9/(17 187.5 +
/// 5737.5 + 400) = 0.910307, a bolt that held 1.2 cold is over its proof load warm. Slip: (10 312.5 − 3825 − 1600)·0.15/250 = 2.9325.
#[test]
fn job_54_heat_changes_the_preload_of_a_joint() {
    let d = TempDir::new("close-warm");
    let warm = with(&JOINT, &[("heat", "1"), ("hot", "60"), ("cold", "40"), ("eb", "205"), ("ab", "12"), ("am", "23.6")]);
    let limits = [("proof", "1"), ("open", "2"), ("slip", "2")];
    let (_, text, _) = run(&d, &sheet("bolt", &JOINT, &limits));
    assert!(!text.contains("[fail]"), "{text}");
    let (code, text, j) = run(&d, &sheet("bolt", &warm, &limits));
    assert_eq!(code, Some(3), "{text}");
    for (id, want) in [("gains", 5737.503), ("loses", 3825.002), ("proof", 0.9103068), ("slip", 2.932499), ("open", 4.054686)] {
        near(value(&j, id), want, 1e-6);
    }
    says(&text, "[fail] 1 Bolted joint, safety factor, bolt proof load", "0.9103");
    // A bolt that grows more than the parts loses when it gets warm.
    let (_, _, j) = run(&d, &sheet("bolt", &with(&warm, &[("ab", "23.6"), ("am", "12")]), &limits));
    near(value(&j, "loses"), 5737.503, 1e-6);
    near(value(&j, "gains"), 3825.002, 1e-6);
    // So cold that nothing is left: the joint is loose, and no limit passes.
    let (code, text, _) = run(&d, &sheet("bolt", &with(&warm, &[("cold", "200")]), &[("open", "1")]));
    assert!(code == Some(3) && !text.contains("[pass]"), "{text}");
    for (id, bad, why) in [("hot", "", "Highest"), ("cold", "-5", "less than 0"), ("ab", "12e-6", "does not fit"), ("am", "nan", "expansion"), ("eb", "205000", "higher than")] {
        let (code, text, _) = run(&d, &sheet("bolt", &with(&warm, &[(id, bad)]), &[("open", "1")]));
        assert_eq!(code, Some(5), "{id}: {text}");
        says(&text, "[not checked]", why);
    }
}

/// Job 54, the gap. A shaft of steel in a housing of aluminum, both 200 mm, 0.05 to 0.15 mm of play at 20 °C. State 1: housing
/// 60 °C and shaft 70 °C: 200·23.6e-6·40 − 200·12e-6·50 = 0.1888 − 0.12 = +0.0688 mm. State 2: both −40 °C: −60·200·11.6e-6 =
/// −0.1392 mm. Smallest 0.05 − 0.1392 = −0.0892 mm, the shaft is clamped in the cold. Largest 0.15 + 0.0688 = 0.2188 mm.
const PLAY: [(&str, &str); 11] = [("gs", "0.05"), ("gl", "0.15"), ("lo", "200"), ("ao", "23.6"), ("li", "200 mm"), ("ai", "12 µm/m/K"), ("t0", "20"), ("to1", "60"), ("ti1", "70 °C"), ("to2", "-40"), ("ti2", "-40")];

#[test]
fn job_54_a_gap_that_closes_in_the_cold() {
    let d = TempDir::new("close-gap");
    let (code, text, j) = run(&d, &sheet("gap", &PLAY, &[("least", "0"), ("most", "0.25")]));
    assert_eq!(code, Some(3), "{text}");
    for (id, want) in [("least", -89.2e-6), ("most", 218.8e-6), ("u1", 68.8e-6), ("u2", -139.2e-6)] {
        near(value(&j, id), want, 1e-9);
    }
    says(&text, "[fail] 1 Gap with heat, smallest gap, hot or cold", "-0.0892 mm");
    says(&text, "[pass] 1 Gap with heat, largest gap, hot or cold", "0.2188 mm");
    // Warm only, the gap never gets smaller than at assembly: it is held, and the warm-up stays open with its number,
    // 0.05 − 0.12 = −0.07 mm, for a shaft that is hot in a housing that is still cold.
    let warm = with(&PLAY, &[("to2", ""), ("ti2", "")]);
    let (code, text, _) = run(&d, &sheet("gap", &warm, &[("least", "0.02")]));
    assert_eq!(code, Some(5), "{text}");
    says(&text, "[pass] 1 Gap with heat, smallest gap", "0.05 mm");
    says(&text, "[not checked] 1 Gap with heat, warming up", "-0.07 mm");
    // On the limit, also when the gap comes to nothing: no pass. 200·11.6e-6·ΔT = 0.05 mm at ΔT = 21.551724 K.
    says(&run(&d, &sheet("gap", &with(&warm, &[("to1", "-1.551724"), ("ti1", "-1.551724")]), &[("least", "0")])).1, "[not checked] 1 Gap with heat, smallest gap", "Too close");
    // Only the largest was asked for, and the closed gap is still said.
    let (code, text, _) = run(&d, &sheet("gap", &PLAY, &[("most", "0.25")]));
    assert!(code == Some(5) && text.contains("The smallest gap is -0.0892 mm"), "{text}");
    for (id, bad, why) in [("ti2", "", "State 2"), ("to1", "140 °F", "°C"), ("t0", "nan", "Temperature"), ("ao", "", "expansion"), ("ai", "12e-6", "does not fit"), ("gl", "0.01", "smaller"), ("ti1", "-300", "-273.15"), ("lo", "0", "greater than 0")] {
        let (code, text, _) = run(&d, &sheet("gap", &with(&PLAY, &[(id, bad)]), &[("least", "-1")]));
        assert_eq!(code, Some(5), "{id}: {text}");
        says(&text, "[not checked]", why);
    }
}

/// Job 78, the shaft. The second example of the class notes MER419 of Union College (slides 12 and 13): a steel shaft of 1 in,
/// 31 in between the bearings, with 35 and 55 lb. They print δ·W of 7.212e-3 and 19.44e-3 in, and 120.3 rad/s after Dunkerley,
/// which is 1148.8 rpm. Their deflections are those of 7 in and 20 in from one bearing: (7·24)²/(3·E·I·31) = 206.1e-6 in/lb. The
/// notes leave the mass of the shaft away, so it is next to nothing here (0.1 g/cm³, 0.03 %). With steel it is 1119.65 rpm by hand:
/// 1/√(1/4954.95² + 1/1149.38²).
#[test]
fn job_78_a_shaft_with_two_masses_as_it_is_printed() {
    let d = TempDir::new("close-whirl");
    let given = [("d", "1 in"), ("inner", "0"), ("torque", "0"), ("bend", "1 N·m"), ("turns", "900 rpm"), ("l", "31 in"), ("m1", "35 lb"), ("a1", "7 in"), ("m2", "55 lb"), ("a2", "20 in")];
    let of = |density: &str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]| {
        let mut s = sheet("shaft", given, limits);
        s.made = Made { name: "Steel of the example".into(), source: "Certificate 1".into(), e: "206.8427 GPa".into(), yields: "400 MPa".into(), density: density.into(), nu: "0.3".into(), same: Some(true) };
        run(&d, &s)
    };
    let (_, _, j) = of("0.1", &given, &[]);
    near(value(&j, "loaded") * std::f64::consts::TAU, 120.3, 1e-3);
    let (code, text, j) = of("7.85", &given, &[("mass", "1.2")]);
    near(value(&j, "loaded") * 60., 1119.655, 1e-5);
    near(value(&j, "mass"), 1.244061, 1e-5);
    assert_eq!(code, Some(5), "{text}");
    says(&text, "[pass] 1 Shaft, critical speed ratio with the masses", "1.244");
    // 1.3 fails, though the bare shaft has 5.5. And who asks for the bare shaft only is told of the other.
    assert_eq!(of("7.85", &given, &[("mass", "1.3")]).0, Some(3));
    let (_, text, _) = of("7.85", &given, &[("whirl", "1.3")]);
    says(&text, "[not checked] 1 Shaft, mass on the shaft", "1.244");
    says(&of("7.85", &given[..6], &[("mass", "1.3")]).1, "[not checked] 1 Shaft, critical speed ratio with the masses", "Enter the mass");
    for (id, bad, why) in [("a1", "", "distance"), ("a1", "31 in", "between the bearings"), ("m1", "-1 kg", "greater than 0"), ("m2", "nan", "mass")] {
        let bad: Vec<_> = given.iter().map(|g| if g.0 == id { (id, bad) } else { *g }).collect();
        says(&of("7.85", &bad, &[("mass", "1")]).1, "[not checked]", why);
    }
}

/// Job 78, the beam, and a column with each of its ends. A cantilever of steel, 200 x 20 x 10 mm, with 2 kg at its end. By hand:
/// I = 1666.67 mm⁴, bare 3.516/(2π·0.2²)·√(E·I/(ρ·A)) = 208.878 Hz. δ = L³/(3·E·I) = 7.619e-6 m/N, 1/(2π·√(2·δ)) = 40.7713 Hz, and
/// both together 1/√(1/208.878² + 1/40.7713²) = 40.0161 Hz. Resting on two supports with the 2 kg spread: 215.987 Hz.
#[test]
fn job_78_natural_frequency_and_buckling_beyond_one_case() {
    let d = TempDir::new("close-shake");
    let bar = [("how", "0"), ("l", "200"), ("f", "20"), ("section", "0"), ("b", "20"), ("h", "10"), ("kg", "2")];
    let (code, text, j) = run(&d, &sheet("beam", &bar, &[("shakes", "35 Hz")]));
    assert_eq!(code, Some(5), "{text}");
    near(value(&j, "freq"), 208.878, 1e-4);
    near(value(&j, "shakes"), 40.0161, 1e-4);
    says(&text, "[pass] 1 Beam, natural frequency with the mass", "40.02 Hz");
    assert_eq!(run(&d, &sheet("beam", &bar, &[("shakes", "100")])).0, Some(3), "the bare beam has 208.9 Hz");
    near(value(&run(&d, &sheet("beam", &with(&bar, &[("how", "3")]), &[])).2, "shakes"), 215.987, 1e-4);
    // Without the mass, and without a density, nothing is passed.
    says(&run(&d, &sheet("beam", &with(&bar, &[("kg", "")]), &[("shakes", "1")])).1, "[not checked] 1 Beam, natural frequency", "or 0 when it carries none");
    let mut s = sheet("beam", &bar, &[("shakes", "1")]);
    (s.made.density, s.made.source) = (String::new(), "Certificate 1".into());
    says(&run(&d, &s).1, "[not checked] 1 Beam, natural frequency", "density");
    // 20 x 20 mm, 1 m, S235: π²·E·I/L² = 27.6349 kN over K² with K = 1, 2.1 and 0.8, for 2 kN. With 0.65 the
    // slenderness is 112.6, under π·√(2·E/S) = 132.8, so it is Johnson: 235·(1 − 235·112.6²/(4·π²·210 000)) = 150.6 MPa.
    for (ends, want) in [("0", 13.81745), ("1", 13.81745 / 4.41), ("2", 13.81745 / 0.64), ("3", 30.11369)] {
        let mut s = sheet("column", &[("ends", ends), ("l", "1000"), ("f", "2 kN"), ("section", "0"), ("b", "20"), ("h", "20")], &[("buckle", "1")]);
        s.made = Made { name: "Bar".into(), source: "Certificate 2".into(), e: "210 GPa".into(), yields: "235 MPa".into(), density: "7.85".into(), nu: "0.3".into(), same: Some(true) };
        let (_, _, j) = run(&d, &s);
        near(value(&j, "buckle"), want, 1e-4);
    }
}

/// Job 107, through the command: revisions in every pattern, part numbers that hold their revision, and labels without an order.
#[test]
fn job_107_a_number_or_a_revision_that_goes_backwards() {
    let d = TempDir::new("close-back");
    let bom = |a: &str, b: &str, more: &[&str]| {
        let (x, y) = (d.0.join("old.csv"), d.0.join("new.csv"));
        std::fs::write(&x, a).unwrap();
        std::fs::write(&y, b).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("bom").args([&x, &y]).args(more).output().unwrap();
        (o.status.code(), String::from_utf8(o.stdout).unwrap())
    };
    let old = "Part Number,Rev,Qty\nBRK-100-03,A,1\nP1,A.2,1\nP2,C,1\nP3,1.10,1\nP4,A,1\nP5,B,1\nBOLT-8-20,A,4\n";
    let new = "Part Number,Rev,Qty\nBRK-100-02,A,1\nP1,A.1,1\nP2,B,1\nP3,1.9,1\nP4,B,1\nP5,2,1\nBOLT-8-25,A,4\n";
    let (code, text) = bom(old, new, &["--format", "text"]);
    assert_eq!(code, Some(1), "{text}");
    for said in ["BRK-100-03 was replaced by BRK-100-02", "P1: revision went back from A.2 to A.1", "P2: revision went back from C to B", "P3: revision went back from 1.10 to 1.9", "not checked: whether 1 revision(s) went forward or back, as the two labels have no common order: P5 (B to 2)"] {
        assert!(text.contains(said), "{said}\n{text}");
    }
    assert_eq!(text.matches("  ! ").count(), 4, "{text}");
    let j: serde_json::Value = serde_json::from_str(&bom(old, new, &["--format", "json"]).1).unwrap();
    let kinds: Vec<&str> = j["warnings"].as_array().unwrap().iter().map(|w| w["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["part_number_went_back", "revision_went_back", "revision_went_back", "revision_went_back"]);
    // The other way round only the bolt goes to a lower ending, and P4 goes from B to A.
    let (_, text) = bom(new, old, &["--format", "text"]);
    assert_eq!(text.matches("went back").count(), 2, "{text}");
    assert!(text.contains("BOLT-8-25 was replaced by BOLT-8-20") && text.contains("P4: revision went back from B to A"), "{text}");
    // Three sizes for one are a family, and no revision.
    let (_, text) = bom("PN,Qty\nX1-05,1\n", "PN,Qty\nX1-02,1\nX1-03,1\n", &["--format", "text"]);
    assert!(!text.contains("went back"), "{text}");
    // Matched by designator, the number is a cell that changed.
    let (_, text) = bom("RefDes,Part Number\nR1,77-04\n", "RefDes,Part Number\nR1,77-03\n", &["--format", "text"]);
    assert!(text.contains("77-04 was replaced by 77-03"), "{text}");
}

/// Job 70. The spring of the sample: wire 1.2 mm, coil 9.6 mm in the middle, 8 active coils, G 80 GPa, pressed 15 mm. By hand:
/// k = G·d⁴/(8·D³·N) = 80 000·2.0736/(8·884.736·8) = 2.92969 N/mm, F = 43.9453 N at 15 mm. C = 8, the Wahl factor is
/// 31/28 + 0.615/8 = 1.184018, and the stress 1.184018·8·43.9453·9.6/(π·1.728) = 736.1 MPa.
#[test]
fn job_70_a_spring_with_its_rate_deflection_and_stress() {
    let d = TempDir::new("close-spring");
    let s = Sheet::read(statics::sample::SPRING.as_bytes()).unwrap();
    let (code, text, j) = run(&d, &s);
    assert_eq!(code, Some(3), "{text}");
    let all = j["checks"][0]["results"].as_array().unwrap();
    let has = |want: f64| all.iter().any(|r| (r["value"].as_f64().unwrap() - want).abs() <= want.abs() * 2e-4);
    for (what, want) in [("rate, N/m", 2929.69), ("force, N", 43.9453), ("stress, Pa", 736.1e6)] {
        assert!(has(want), "{what} {want} in {all:?}");
    }
    // A cut or a wrong box is said, and nothing passes.
    for bad in ["", "abc", "nan", "0", "-1.2", "1.2 kg"] {
        let mut s = s.clone();
        s.checks[0].given.insert("d", bad.into());
        let (code, text, _) = run(&d, &s);
        assert!(code == Some(5) && !text.contains("[pass]"), "{bad}: {text}");
    }
}

/// Job 71, life and choice, from the list of the person: none is built in. The bearings are made up. 3500 N radial, 1000 N axial,
/// 800 rpm, 20 000 h, C0/P0 of 2. SMALL: Fa/Fr = 0.2857 is over e 0.19, P = 0.56·3500 + 1.8·1000 = 3760 N, L10h =
/// (38 000/3760)³ / 0.048 = 21 505 h. P0 = 3500 N, C0/P0 = 6.63. ROLL: P = 3500 N, (40 000/3500)^(10/3) / 0.048 = 70 048 h.
#[test]
fn job_71_a_bearing_is_chosen_and_its_sheet_agrees() {
    let d = TempDir::new("close-choose");
    let go = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("bearing").args(args).output().unwrap();
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    };
    let base = ["--radial", "3500 N", "--axial", "1 kN", "--speed", "800", "--life", "20000", "--static", "2"];
    let (code, text, side) = go(&base);
    assert!(code == Some(2) && text.is_empty() && side.contains("No bearing list is built in") && side.contains("--list"), "{text}{side}");
    let head = "name,bore,C,C0,limiting speed,e,X,Y,X0,Y0,type,Fa/C0 from,Fa/C0 to\n";
    let weak = "WEAK,50,20 kN,10 kN,9000,0.19,0.56,1.8,0.6,0.5,ball,,\n";
    let (small, roll) = ("SMALL,50,38000,23200,11700,0.19,0.56,1.8,0.6,0.5,ball,,\n", "ROLL,40,40 kN,40 kN,8000,0.40,0.67,1.5,1.0,0.5,roller,,\n");
    for (n, rows, name, hours) in [(0, [weak, small, roll], "SMALL", 21505.), (1, [weak, roll, small], "ROLL", 70048.)] {
        let list = d.write(&format!("mine-{n}.csv"), &format!("{head}{}end of the list\n", rows.concat()));
        let file = d.0.join(format!("chosen-{n}.check"));
        let all = [&base[..], &["--list", list.to_str().unwrap(), "--to", file.to_str().unwrap()]].concat();
        let (code, text, side) = go(&all);
        assert!(code == Some(5) && side.contains(&format!("The sheet of {name}, the first of the list that holds")), "{text}{side}");
        // The sheet that it saved, read back by the other command: the same life, both limits held, the rest still open.
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&file).arg("--json").output().unwrap();
        let sheet: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(5), "{sheet}");
        near(value(&sheet, "life") / 3600., hours, 1e-4);
        assert_eq!(sheet["limits"].as_array().unwrap().iter().filter(|l| l["verdict"] == "PASS").count(), 2, "{sheet}");
        // It is not written over.
        assert_eq!(go(&all).0, Some(2));
    }
    // None holds, so no sheet is saved.
    let list = d.write("weak.csv", &format!("{head}{weak}end of the list\n"));
    let file = d.0.join("none.check");
    let (code, _, side) = go(&[&base[..], &["--list", list.to_str().unwrap(), "--to", file.to_str().unwrap()]].concat());
    assert!(code == Some(3) && side.contains("No sheet was saved") && !file.exists(), "{side}");
    // The list to fill in: made up, whole, and never over a file that is there.
    let new = d.0.join("fill in.csv");
    let (code, text, _) = go(&["new", new.to_str().unwrap()]);
    assert!(code == Some(0) && text.contains("made up"), "{text}");
    let given = std::fs::read_to_string(&new).unwrap();
    assert!(given.starts_with("# MADE UP.") && given.lines().filter(|l| !l.starts_with('#')).skip(1).all(|l| l.starts_with("MADE-UP-") || l == "end of the list"));
    assert_eq!(go(&["new", new.to_str().unwrap()]).0, Some(2));
    assert_eq!(go(&[&base[..], &["--list", new.to_str().unwrap()]].concat()).0, Some(5));
    for bad in [&["--radial", "abc", "--axial", "0", "--speed", "800", "--life", "1"][..], &["--radial", "nan", "--axial", "0", "--speed", "800", "--life", "1"], &["--radial", "0", "--axial", "0", "--speed", "800", "--life", "1"], &["--radial", "-5", "--axial", "0", "--speed", "800", "--life", "1"], &["--radial", "5", "--axial", "0", "--speed", "0", "--life", "1"], &["--radial", "5 mm", "--axial", "0", "--speed", "800", "--life", "1"], &["--radial", "5", "--speed", "800", "--life", "1"], &["--radial", "5", "--axial", "0", "--speed", "800", "--life"], &["--radial", "5", "--axial", "0", "--speed", "800", "--life", "1", "--bore", "33"], &[]] {
        let (code, text, side) = go(&[bad, &["--list", new.to_str().unwrap()]].concat());
        assert!(code == Some(2) && text.is_empty() && side.starts_with("refused: "), "{bad:?}: {text}{side}");
    }
}

/// Job 128. A sheet with every kind of calculation there is, through the command: each has its source, says whether that was
/// opened, lists what is not included, and every result has a formula with its numbers. In the page, the workbook and the JSON.
#[test]
fn job_128_a_record_with_every_formula_source_and_what_is_not_checked() {
    use std::io::Read;
    let d = TempDir::new("close-record");
    let samples = [statics::sample::SHEET, statics::sample::STACK, statics::sample::STRESS, statics::sample::WELD, statics::sample::WALL, statics::sample::PRESS, statics::sample::TAP, statics::sample::SPRING, statics::sample::BEARING, statics::sample::GAP, statics::sample::LINE, statics::sample::TIRED, statics::sample::CASES, statics::sample::PULL, statics::sample::WIND];
    let mut s = Sheet { title: "Every calculation".into(), made: Made::known(0), ..Sheet::default() };
    samples.iter().for_each(|t| s.checks.extend(Sheet::read(t.as_bytes()).unwrap().checks));
    // All of them share the steel of up to 16 mm here, so the shaft is as thin as that.
    s.checks.iter_mut().filter(|c| c.kind == "line").for_each(|c| _ = c.given.insert("d", "16 mm".into()));
    // The four without a sample of their own, small and right.
    for (kind, given) in [
        ("shaft", vec![("d", "15 mm"), ("inner", "0"), ("torque", "5 N·m"), ("bend", "10 N·m"), ("turns", "900 rpm"), ("l", "150 mm")]),
        ("column", vec![("ends", "0"), ("l", "500 mm"), ("f", "2 kN"), ("section", "0"), ("b", "15 mm"), ("h", "15 mm")]),
        ("tube", vec![("d", "50 mm"), ("t", "3 mm"), ("p", "10 bar")]),
        ("plate", vec![("d", "100 mm"), ("t", "5 mm"), ("p", "1 bar")]),
        // Added with rows 142 and 79 (round 5): the two new calculations are in the record too. 1 N on a 10 mm sphere stays under yield.
        ("chain", vec![("p", "10 W"), ("ta", "40"), ("rjc", "1.5 K/W"), ("rcs", "0.5 K/W"), ("rsa", "4 K/W"), ("tmax", "125")]),
        ("hertz", vec![("shape", "0"), ("setting", "1"), ("r1", "10 mm"), ("f", "1 N")]),
        // Added with rows 145 and 148 (round 6).
        ("cool", vec![("m", "0.5 kg"), ("c", "490"), ("h", "25 W/m²·K"), ("a", "0.05 m²"), ("t0", "80"), ("tair", "20"), ("p", "0 W"), ("t", "600 s"), ("tlim", "40")]),
        ("pipe", vec![("shape", "0"), ("d", "50 mm"), ("len", "10 m"), ("q", "2 L/s"), ("rho", "998 kg/m³"), ("mu", "0.001 Pa·s"), ("eps", "0.045 mm")]),
    ] {
        s.checks.extend(sheet(kind, &given, &[]).checks);
    }
    let kinds: std::collections::BTreeSet<&str> = s.checks.iter().map(|c| c.kind).collect();
    for k in statics::sheet::KINDS.into_iter().chain(["stack"]) {
        assert!(kinds.contains(k), "{k} is not in the test");
    }
    let f = d.write("all.check", &s.to_text());
    let (page, book) = (d.0.join("all.html"), d.0.join("all.xlsx"));
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).arg("--to").arg(&page).arg("--to").arg(&book).arg("--json").output().unwrap();
    assert_eq!(o.status.code(), Some(3), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let page = std::fs::read_to_string(page).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(std::fs::read(book).unwrap())).unwrap();
    let mut cells = String::new();
    for n in 0..z.len() {
        z.by_index(n).unwrap().read_to_string(&mut cells).ok();
    }
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let checks = j["checks"].as_array().unwrap();
    assert_eq!(checks.len(), s.checks.len());
    for c in checks {
        let name = c["name"].as_str().unwrap();
        let list = |key: &str| c[key].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (from, not) = (list("sources"), list("not_included"));
        assert!(!from.is_empty() && !not.is_empty(), "{name}: {c}");
        assert!(from.iter().all(|l| c["kind"] == "stack" || l.contains("pened") || l.starts_with("Worked out here")), "{name} does not say whether its source was opened: {from:?}");
        for l in from.iter().chain(&not) {
            assert!(page.contains(&safe(l)), "{name}: the page has no \"{l}\"");
            assert!(cells.contains(&safe(l)), "{name}: the workbook has no \"{l}\"");
        }
        let results = c["results"].as_array().unwrap();
        assert!(!results.is_empty(), "{name} was not worked out: {c}");
        for r in results {
            assert!(["formula", "numbers"].iter().all(|k| !r[k].as_str().unwrap().trim().is_empty()), "{name}: {r}");
            assert!(page.contains(&safe(r["formula"].as_str().unwrap())), "{name}: the page has no formula of {r}");
        }
    }
    // What can fail first is a line of its own in the record, with its reason.
    let open: Vec<_> = j["limits"].as_array().unwrap().iter().filter(|l| l["verdict"] == "Not checked").collect();
    assert!(open.len() >= s.checks.len(), "{}", open.len());
    assert!(open.iter().all(|l| !l["why"].as_str().unwrap().is_empty()), "{open:?}");
}
