//! A metric screw in a tapped hole of metal: does the thread strip before the screw breaks? Each number is held against one
//! that was worked out by hand in the comment above it.
//!
//! Formulas (FED-STD-H28/2B, also in Machinery's Handbook), with n = 1/p and L the engaged length:
//!   A   = π/4·(d − 0.9382·p)²                                  stress area of the screw, ISO 898-1
//!   A_s = π·L·K_n·(0.5 + 0.57735·(E_s − K_n)/p)                thread of the screw, cut at the widest bore of the hole
//!   A_n = π·L·D_s·(0.5 + 0.57735·(D_s − E_n)/p)                thread of the hole, cut at the thinnest screw
//!   F_t = S_u·A,  F_s = 0.577·S_u·A_s,  F_h = 0.577·S_h·A_n    what each of the three carries before it breaks

use quarter_report::limits::{Answer, Verdict};
use statics::sheet::{bounds, Check, Made, Now, Sheet};
use statics::sums::{full, limits_of_size, start, Notes, Out, SUMS, THREADS};

type Given<'a> = &'a [(&'static str, &'a str)];

fn work(given: Given) -> Result<(Vec<Out>, Notes), String> {
    let s = SUMS.iter().find(|s| s.id == "tap").expect("the sum Tapped hole");
    full(s, &|id| given.iter().rev().find(|g| g.0 == id).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|f| f.id == id).map(start).unwrap_or_default()), None)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn near(got: f64, want: f64, part: f64) {
    assert!((got - want).abs() <= want.abs() * part, "Statics has {got}, by hand {want}");
}

fn thread(name: &str) -> String {
    THREADS.iter().position(|t| t.0 == name).unwrap().to_string()
}

/// M8, class 8.8, in aluminum 6061-T6 (yield 276 MPa of the list, tensile strength 310 MPa), 8 mm engaged, 8 kN.
const SOFT: Given = &[("thread", "7"), ("class", "0"), ("le", "8"), ("material", "0"), ("su", "310"), ("ductile", "1"), ("load", "8 kN"), ("ls", ""), ("change", "1")];
/// M10, class 8.8, in steel with E 210 GPa, yield 355 MPa and tensile strength 470 MPa, 15 mm engaged, 20 kN.
const HARD: Given = &[("thread", "8"), ("class", "0"), ("le", "15"), ("material", "6"), ("material_e", "210"), ("material_s", "355"), ("su", "470"), ("ductile", "1"), ("load", "20 kN"), ("ls", ""), ("change", "1")];

fn with<'a>(base: &[(&'static str, &'a str)], more: &[(&'static str, &'a str)]) -> Vec<(&'static str, &'a str)> {
    [base, more].concat()
}

#[test]
fn steel_into_aluminum_the_hole_strips_first() {
    // Limits, M8 x 1.25. es = 15 + 11·1.25 = 28.75 µm. T_d = 180·1.25^(2/3) − 3.15/√1.25 = 206.0, up to 212.
    // T_d2 = 90·1.25^0.4·√(5.6·11.2)^0.1 = 121.0, up to 125. T_D2 = 1.32·121.0 = 159.8, up to 160. T_D1 = 230·1.25^0.7 = 268.9, up to 280.
    //   D_s = 8 − 0.02875 − 0.212 = 7.75925       E_s = 8 − 0.811899 − 0.02875 − 0.125 = 7.03435
    //   K_n = 8 − 1.353165 + 0.280 = 6.92684      E_n = 8 − 0.811899 + 0.160 = 7.34810
    // A   = π/4·(8 − 1.17275)² = 0.785398·46.6113 = 36.6085 mm²            F_t = 800·36.6085 = 29 286.8 N
    // A_s = π·8·6.92684·(0.5 + 0.57735·0.10752/1.25) = 174.0905·0.549659 = 95.690 mm²    F_s = 0.577·800·95.690 = 44 170.7 N
    // A_n = π·8·7.75925·(0.5 + 0.57735·0.41115/1.25) = 195.0112·0.689902 = 134.538 mm²   F_h = 0.577·310·134.538 = 24 064.9 N
    // The hole is the weakest: 24 064.9/29 286.8 = 0.82170, and 24 064.9/8000 = 3.00811 against the load.
    // Needed: 8·29 286.8/24 064.9 = 9.7359 mm. A class 8.8 screw may be 320/250 = 1.28 times as strong: 12.4620 mm.
    let (v, notes) = work(SOFT).unwrap();
    for (id, want) in [("area", 36.6085e-6), ("area_s", 95.6904e-6), ("area_n", 134.5385e-6), ("tension", 29_286.8), ("screw", 44_170.7), ("hole", 24_064.9), ("least", 24_064.9), ("first", 0.821699), ("holds", 3.008113), ("need", 9.735927e-3), ("need_most", 12.461987e-3)] {
        near(get(&v, id), want, 3e-6);
    }
    assert!(notes.said.iter().any(|s| s.contains("thread of the hole strips first")), "{:?}", notes.said);
    assert!(notes.stops.is_empty() && notes.unknown.is_empty(), "{:?} {:?}", notes.stops, notes.unknown);
}

#[test]
fn a_long_thread_in_strong_steel_breaks_the_screw() {
    // Limits, M10 x 1.5. es = 31.5. T_d = 233.3, up to 236. T_d2 = 130.2, up to 132. T_D2 = 171.9, up to 180. T_D1 = 305.5, up to 315.
    //   D_s = 10 − 0.0315 − 0.236 = 9.7325        E_s = 10 − 0.974279 − 0.0315 − 0.132 = 8.86222
    //   K_n = 10 − 1.623798 + 0.315 = 8.69120     E_n = 10 − 0.974279 + 0.180 = 9.20572
    // A   = π/4·(10 − 1.4073)² = 0.785398·73.8345 = 57.9895 mm²            F_t = 800·57.9895 = 46 391.6 N
    // A_s = π·15·8.69120·(0.5 + 0.57735·0.17102/1.5) = 409.563·0.565825 = 231.741 mm²    F_s = 0.577·800·231.741 = 106 971.8 N
    // A_n = π·15·9.73250·(0.5 + 0.57735·0.52678/1.5) = 458.633·0.702757 = 322.308 mm²    F_h = 0.577·470·322.308 = 87 406.6 N
    // The screw breaks first: 87 406.6/46 391.6 = 1.88411, and 1.88411/1.28 = 1.47196 with the strongest screw of its class.
    // 46 391.6/20 000 = 2.31958. Needed: 15·46 391.6/87 406.6 = 7.96134 mm, and 10.19051 mm for the strongest screw.
    let (v, notes) = work(HARD).unwrap();
    for (id, want) in [("area", 57.98948e-6), ("area_s", 231.74123e-6), ("area_n", 322.30777e-6), ("tension", 46_391.58), ("screw", 106_971.75), ("hole", 87_406.64), ("least", 46_391.58), ("first", 1.8841057), ("holds", 2.319579), ("need", 7.961337e-3), ("need_most", 10.190511e-3)] {
        near(get(&v, id), want, 3e-6);
    }
    near(notes.worst(v.iter().find(|o| o.id == "first").unwrap()).unwrap().0, 1.471958, 3e-6);
    assert!(notes.said.iter().any(|s| s.contains("screw breaks first")), "{:?}", notes.said);
}

/// ISO 965-2:1998, tables 1 and 2, read in the sample of the standard: least major and pitch diameter of the 6g screw, most
/// minor and pitch diameter of the 6H hole.
const ISO_965_2: [(&str, [f64; 4]); 13] = [
    ("M1.6", [1.496, 1.291, 1.321, 1.458]), ("M2", [1.886, 1.654, 1.679, 1.830]), ("M2.5", [2.380, 2.117, 2.138, 2.303]), ("M3", [2.874, 2.580, 2.599, 2.775]),
    ("M4", [3.838, 3.433, 3.422, 3.663]), ("M5", [4.826, 4.361, 4.334, 4.605]), ("M6", [5.794, 5.212, 5.153, 5.500]), ("M8", [7.760, 7.042, 6.912, 7.348]),
    ("M10", [9.732, 8.862, 8.676, 9.206]), ("M12", [11.701, 10.679, 10.441, 11.063]), ("M16", [15.682, 14.503, 14.210, 14.913]), ("M20", [19.623, 18.164, 17.744, 18.600]), ("M24", [23.577, 21.803, 21.252, 22.316]),
];

#[test]
fn the_limits_of_size_are_those_of_the_standard_or_a_little_worse() {
    // M6 x 1 by hand: es = 26, T_d = 176.9 up to 180, T_d2 = 110.7 up to 112, T_D1 = 230 up to 236, T_D2 = 146.1 up to 150 µm.
    // 6 − 0.026 − 0.180 = 5.794. 6 − 0.6495 − 0.026 − 0.112 = 5.2125. 6 − 1.0825 + 0.236 = 5.1535. 6 − 0.6495 + 0.150 = 5.5005.
    // These are the numbers of the table, which has three decimals.
    let m6 = limits_of_size(6e-3, 1e-3);
    for (got, want) in m6.iter().zip([5.794, 5.2125, 5.1535, 5.5005]) {
        assert!((got * 1e3 - want).abs() < 1e-4, "{m6:?}");
    }
    let areas = |[ds, es, kn, en]: [f64; 4], p: f64| [kn * (0.5 + 0.57735 * (es - kn) / p), ds * (0.5 + 0.57735 * (ds - en) / p)];
    for (name, table) in ISO_965_2 {
        let (_, d, p) = *THREADS.iter().find(|t| t.0 == name).unwrap();
        let ours = limits_of_size(d * 1e-3, p * 1e-3).map(|v| v * 1e3);
        for (a, b) in ours.iter().zip(table) {
            assert!((a - b).abs() < 0.021, "{name}: {ours:?} against {table:?}");
        }
        // The area that shears is never more than 0.2 % above that of the table, and not far below it. The table is rounded to
        // 1 µm, which alone moves the area of an M1.6 thread by up to 0.4 %.
        for (a, b) in areas(ours, p).iter().zip(areas(table, p)) {
            assert!((0.96..1.002).contains(&(a / b)), "{name}: {}", a / b);
        }
    }
}

#[test]
fn strength_goes_by_the_class_and_the_size() {
    // ISO 898-1, table 3: 8.8 has 800 MPa up to 16 mm and 830 above. 10.9 has 1040, 12.9 has 1220, 4.6 has 400.
    let s = |t: &str, class: &str| { let t = thread(t); let v = work(&with(HARD, &[("thread", &t), ("class", class), ("le", "17"), ("load", "")])).unwrap().0; get(&v, "tension") / get(&v, "area") / 1e6 };
    for (t, class, want) in [("M16", "0", 800.), ("M20", "0", 830.), ("M10", "1", 1040.), ("M10", "2", 1220.), ("M10", "3", 400.), ("M10", "4", 700.), ("M10", "5", 800.)] {
        near(s(t, class), want, 1e-9);
    }
    let m20 = thread("M20");
    assert!(work(&with(HARD, &[("thread", &m20), ("class", "4")])).unwrap_err().contains("under M20"));
}

#[test]
fn length_beyond_one_and_a_half_diameters_is_not_counted() {
    let at = |le: &'static str| work(&with(SOFT, &[("le", le)])).unwrap();
    let (a, b) = (at("12"), at("20 mm"));
    assert_eq!(get(&a.0, "hole"), get(&b.0, "hole"));
    near(get(&a.0, "hole"), 24_064.9 * 1.5, 3e-6);
    assert!(b.1.said.iter().any(|s| s.contains("not counted")) && !a.1.said.iter().any(|s| s.contains("not counted")));
    // In soft aluminum of 150 MPa no counted length holds an 8.8 screw: 8·29 286.8/(24 064.9·150/310) = 20.1 mm, over 12.
    let soft = work(&with(SOFT, &[("material", "6"), ("material_e", "69"), ("material_s", "100"), ("su", "150"), ("load", "")])).unwrap();
    near(get(&soft.0, "need"), 20.1209e-3, 1e-5);
    assert!(soft.1.said.iter().any(|s| s.contains("No engagement that is counted")), "{:?}", soft.1.said);
}

#[test]
fn a_fine_thread_is_typed_with_its_pitch() {
    // M8 x 1 typed: A = π/4·(8 − 0.9382)² = 39.167 mm².
    let g = with(SOFT, &[("thread", "13"), ("own_d", "8"), ("own_p", "1")]);
    near(get(&work(&g).unwrap().0, "area"), 39.1674e-6, 2e-5);
    // The same thread typed is the same as picked.
    let g = with(SOFT, &[("thread", "13"), ("own_d", "8"), ("own_p", "1.25")]);
    near(get(&work(&g).unwrap().0, "hole"), get(&work(SOFT).unwrap().0, "hole"), 1e-12);
}

#[test]
fn what_a_tired_person_types_wrong_is_refused() {
    for id in ["le", "su", "load", "ls"] {
        for bad in ["0", "-3", "abc", "nan", "inf", "1e400", "5 parsecs"] {
            assert!(work(&with(SOFT, &[(id, bad)])).is_err(), "{id} {bad}");
        }
    }
    for id in ["le", "su"] {
        assert!(work(&with(SOFT, &[(id, "")])).is_err(), "{id} empty");
    }
    let no = |more: Given, says: &str| { let e = work(&with(SOFT, more)).map(|_| ()).unwrap_err(); assert!(e.contains(says), "{more:?}: {e}") };
    no(&[("le", "80")], "3 times");
    no(&[("le", "1")], "pitch");
    no(&[("le", "8 in")], "3 times");
    no(&[("le", "8 N")], "length");
    no(&[("ls", "7")], "longer than the screw");
    no(&[("su", "200")], "yield strength");
    no(&[("su", "3100")], "too high");
    no(&[("su", "310 GPa")], "too high");
    // A plastic has a sum of its own.
    no(&[("material", "6"), ("material_e", "2.4"), ("material_s", "40"), ("su", "45")], "plastic");
    no(&[("material", "6"), ("material_e", "70"), ("material_s", "200"), ("material_same", "1")], "isotropic");
    // A class that was typed: strength and proof strength in each other's box, and a class name for a strength.
    let own = |su: &'static str, proof: &'static str| with(SOFT, &[("class", "6"), ("own_su", su), ("own_proof", proof)]);
    assert!(work(&own("800", "580")).is_ok());
    assert!(work(&own("580", "800")).unwrap_err().contains("proof strength"));
    assert!(work(&own("8.8", "5")).is_err() && work(&own("8000", "580")).is_err() && work(&own("", "580")).is_err());
    let size = |d: &'static str, p: &'static str| with(SOFT, &[("thread", "13"), ("own_d", d), ("own_p", p)]);
    for (d, p) in [("8", "0"), ("8", ""), ("8", "12.5"), ("8", "-1"), ("8", "0.1"), ("1", "0.25"), ("80", "6"), ("1.25", "8")] {
        assert!(work(&size(d, p)).is_err(), "{d} {p}");
    }
}

// ---------- the sheet

fn sheet(base: Given, more: Given, limits: Given) -> Sheet {
    let mut c = Check::new("tap");
    base.iter().chain(more).filter(|g| !g.0.starts_with("material")).for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    let soft = base.iter().any(|g| *g == ("material", "0"));
    let made = if soft { Made { name: "Aluminum 6061-T6".into(), source: "ASM data sheet MA6061T6".into(), e: "68.9 GPa".into(), yields: "276 MPa".into(), density: String::new(), nu: "0.33".into(), same: Some(true) } } else { Made::known(7) };
    Sheet { title: "Cover".into(), made, checks: vec![c], ..Sheet::default() }
}

#[track_caller]
fn verdict(s: &Sheet, id: &str) -> Verdict {
    let b = bounds("tap").iter().find(|b| b.id == id).unwrap();
    s.judge(0).verdicts.into_iter().find(|v| v.what == b.name).unwrap_or_else(|| panic!("no verdict on {id}"))
}

#[track_caller]
fn not(v: &Verdict, why: &str) {
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{:?} does not say \"{why}\"", v.answer);
}

#[test]
fn a_limit_passes_fails_with_its_margin_or_is_not_checked() {
    // 3.00811 against the load of 8 kN.
    let v = verdict(&sheet(SOFT, &[], &[("holds", "2.5")]), "holds");
    assert_eq!(v.answer, Answer::Held);
    assert!((v.margin().unwrap().amount - 0.508113).abs() < 1e-5);
    let v = verdict(&sheet(SOFT, &[], &[("holds", "4")]), "holds");
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount + 0.991887).abs() < 1e-5);
    // The hole strips first, 0.82 against 1.
    assert_eq!(verdict(&sheet(SOFT, &[], &[("first", "1")]), "first").answer, Answer::Crossed);
    // 1.884, and 1.472 when the screw is as strong as its class allows: 1.4 holds, 1.6 cannot be said, 2 is crossed.
    assert_eq!(verdict(&sheet(HARD, &[], &[("first", "1.4")]), "first").answer, Answer::Held);
    not(&verdict(&sheet(HARD, &[], &[("first", "1.6")]), "first"), "stronger");
    assert_eq!(verdict(&sheet(HARD, &[], &[("first", "2")]), "first").answer, Answer::Crossed);
}

#[test]
fn nothing_passes_without_what_it_needs() {
    not(&verdict(&sheet(SOFT, &[("load", "")], &[("holds", "1")]), "holds"), "Enter the tensile load");
    for (id, bad) in [("le", ""), ("le", "-8"), ("su", ""), ("load", "0"), ("load", "-8 kN"), ("load", "nan"), ("le", "80"), ("ductile", "")] {
        let s = sheet(SOFT, &[(id, bad)], &[("holds", "1"), ("first", "0.5")]);
        assert!(["holds", "first"].iter().all(|b| matches!(verdict(&s, b).answer, Answer::NotChecked(_))), "{id} {bad}");
    }
    // Nobody said that the metal is ductile, or it is brittle.
    for d in ["0", "2"] {
        let s = sheet(HARD, &[("ductile", d)], &[("holds", "1"), ("first", "1")]);
        not(&verdict(&s, "holds"), "ductile");
        not(&verdict(&s, "first"), "ductile");
        assert!(!s.judge(0).notes.said.iter().any(|t| t.contains("breaks first") || t.contains("strips first")));
    }
    // A screw of a typed strength may be stronger than typed, and nobody knows by how much. So may a stainless one.
    not(&verdict(&sheet(HARD, &[("class", "6"), ("own_su", "800"), ("own_proof", "580")], &[("first", "1")]), "first"), "stronger");
    not(&verdict(&sheet(HARD, &[("class", "4")], &[("first", "1")]), "first"), "stronger");
    // A limit under 1 lets the thread strip first. That is no pass, and a hole that strips first is said without a limit too.
    not(&verdict(&sheet(SOFT, &[], &[("first", "0.5")]), "first"), "strips before the screw breaks");
    not(&verdict(&sheet(SOFT, &[], &[("holds", "2")]), "first"), "No limit was set");
}

#[test]
fn a_load_that_stretches_the_screw_for_good_does_not_pass() {
    // Proof load of M8 8.8: 580·36.6085 = 21 232.9 N. The thread of the hole yields at 0.577·276·134.538 = 21 425.5 N.
    // 24 064.9/22 000 = 1.0939 against breaking holds a limit of 1.05, and the screw is stretched already.
    not(&verdict(&sheet(SOFT, &[("load", "22 kN")], &[("holds", "1.05")]), "holds"), "proof load");
    assert_eq!(verdict(&sheet(SOFT, &[("load", "22 kN")], &[("holds", "1.5")]), "holds").answer, Answer::Crossed);
    // In a weaker hole the thread yields first: with 6 mm engaged 16 069.1 N, and it strips at 18 048.7 N.
    not(&verdict(&sheet(SOFT, &[("le", "6"), ("load", "17 kN")], &[("holds", "1.05")]), "holds"), "thread of the hole yields");
    // A load exactly at that bound still counts as below it.
    let (v, _) = work(SOFT).unwrap();
    let at = format!("{} N", 580e6 * get(&v, "area"));
    assert!(work(&with(SOFT, &[("load", &at)])).unwrap().1.unknown.is_empty());
}

#[test]
fn what_was_not_looked_at_is_named() {
    let names = |s: &Sheet| s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect::<Vec<_>>();
    let s = sheet(HARD, &[("change", "0")], &[("holds", "2")]);
    for n in ["Countersink, incomplete threads", "Thin wall", "Cyclic load"] {
        assert!(names(&s).iter().any(|v| v.starts_with(n)), "{n}: {:?}", names(&s));
    }
    assert!(!names(&sheet(HARD, &[], &[("holds", "2")])).iter().any(|v| v.starts_with("Cyclic")));
    assert!(!s.report(&Now::None, None).result().starts_with("All"));
    let page = quarter_report::page::page(&s.report(&Now::None, None));
    for w in ["0.577", "choice of Statics", "insert"] {
        assert!(page.contains(w), "{w}");
    }
}

// ---------- the example and the command line

/// The example that ships is the first one above: 3.008 holds a limit of 2, and the hole strips first, 0.8217 against 1.
#[test]
fn the_command_line_reads_the_example_and_saves_its_page() {
    let s = Sheet::read(statics::sample::TAP.as_bytes()).unwrap();
    assert_eq!(s.to_text(), statics::sample::TAP);
    assert_eq!((verdict(&s, "holds").answer, verdict(&s, "first").answer), (Answer::Held, Answer::Crossed));
    let dir = std::env::temp_dir().join(format!("statics-tap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |name: &str, text: &str| {
        let (file, page) = (dir.join(format!("{name}.check")), dir.join(format!("{name}.html")));
        std::fs::write(&file, text).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&file).arg("--to").arg(&page).arg("--json").output().unwrap();
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
        (out.status.code(), json, std::fs::read_to_string(&page).unwrap())
    };
    let shipped = run("shipped", statics::sample::TAP);
    // Length enough and stronger metal: nothing fails, and what nobody looked at keeps it from a plain pass.
    let longer = run("longer", &sheet(HARD, &[], &[("holds", "2"), ("first", "1.4")]).to_text());
    // The load forgotten: no limit fails, and none is passed.
    let forgot = run("forgot", &sheet(SOFT, &[("load", "")], &[("holds", "2")]).to_text());
    std::fs::remove_file(dir.join("shipped.check")).unwrap();
    assert_eq!((shipped.0, longer.0, forgot.0), (Some(3), Some(5), Some(5)));
    assert_eq!(shipped.1["checks"][0]["kind"], "tap");
    let limit = |j: &serde_json::Value, name: &str| j["limits"].as_array().unwrap().iter().find(|l| l["what"].as_str().unwrap().starts_with(name)).unwrap().clone();
    let (a, b) = (limit(&shipped.1, "Safety factor"), limit(&shipped.1, "Stripping load"));
    assert_eq!((a["verdict"].as_str(), b["verdict"].as_str()), (Some("PASS"), Some("FAIL")), "{a} {b}");
    near(a["value"].as_f64().unwrap(), 3.008113, 3e-6);
    near(b["value"].as_f64().unwrap(), 0.821699, 3e-6);
    assert!(shipped.2.contains("FAIL") && shipped.2.contains("3.008") && shipped.2.contains("0.8217") && shipped.2.contains("thread of the hole strips first"));
    assert!(longer.2.contains("screw breaks first") && !longer.2.contains("strips first"));
    assert_eq!(limit(&forgot.1, "Safety factor")["verdict"], "Not checked");
}

// ---------- harsh inputs

/// Every thread, class, length, metal and load of a wide grid. What passes is held against the table of ISO 965-2 and not
/// against the limits of the program: nothing may pass that breaks, strips or stretches for good by it.
#[test]
fn nothing_passes_that_the_table_of_the_standard_does_not_carry() {
    // Tensile and proof strength, ISO 898-1 table 3 in MPa, and for stainless steel as in the program.
    let class = |c: usize, d: f64| [if d > 16. { (830., 600.) } else { (800., 580.) }, (1040., 830.), (1220., 970.), (400., 225.), (700., 450.), (800., 600.)][c];
    let (mut passed, mut failed, mut open) = (0, 0, 0);
    for (t, (name, [ds, es, kn, en])) in ISO_965_2.iter().enumerate() {
        let (_, d, p) = THREADS[t];
        assert_eq!(THREADS[t].0, *name);
        for c in 0..6 {
            let (su, proof) = class(c, d);
            for part in [0.4, 1., 1.5, 2.5] {
                for (metal, yields, strong) in [("0", 276., 310.), ("6", 355., 470.), ("6", 60., 130.)] {
                    let area = std::f64::consts::PI / 4. * (d - 0.9382 * p).powi(2);
                    let l = (part * d).min(1.5 * d) * std::f64::consts::PI;
                    let (a_s, a_n) = (l * kn * (0.5 + 0.57735 * (es - kn) / p), l * ds * (0.5 + 0.57735 * (ds - en) / p));
                    let breaks = (su * area).min(0.577 * su * a_s).min(0.577 * strong * a_n);
                    let gives = (proof * area).min(0.577 * proof * a_s).min(0.577 * yields * a_n);
                    for share in [0.2, 0.6, 0.95, 1.05, 3.] {
                        let (le, load) = (format!("{} mm", part * d), format!("{} N", breaks * share));
                        let (y, s) = (yields.to_string(), strong.to_string());
                        let g = with(HARD, &[("material", metal), ("le", &le), ("load", &load), ("su", &s)]);
                        let class = c.to_string();
                        let mut sheet = sheet(&g, &[("class", &class), ("thread", &t.to_string())], &[("holds", "1.5")]);
                        sheet.made = Made { name: "Metal".into(), source: "Certificate 1".into(), e: "70 GPa".into(), yields: format!("{y} MPa"), density: String::new(), nu: String::new(), same: Some(true) };
                        match verdict(&sheet, "holds").answer {
                            Answer::Held => {
                                passed += 1;
                                assert!(breaks * share * 1.5 <= breaks * 1.002 && breaks * share <= gives * 1.002, "{name} class {c} {le} {load}");
                                assert!(!(c > 3 && d >= 20.), "{name}: nobody read a value for stainless steel of that size");
                            }
                            Answer::Crossed => failed += 1,
                            Answer::NotChecked(_) => open += 1,
                        }
                    }
                }
            }
        }
    }
    println!("{passed} passed, {failed} failed, {open} not checked");
    assert!(passed > 1000 && failed > 1000 && open > 100, "{passed} {failed} {open}");
}

#[test]
fn a_value_at_its_limit_holds_in_the_sum_and_is_too_close_on_a_sheet() {
    use statics::sums::Grade;
    // 24 064.9 N strip the hole. With a load of exactly that, the factor is 1, and a factor of 1 is no failure.
    let exact = get(&work(SOFT).unwrap().0, "holds");
    let grade = |want: f64| { let w = format!("{want}"); work(&with(SOFT, &[("want", &w)])).unwrap().0.into_iter().find(|o| o.id == "holds").unwrap().grade };
    assert_eq!((grade(exact), grade(exact * 1.0001)), (Grade::Good, Grade::Near));
    // A sheet does not call what is within half a percent, as for every other calculation.
    let at = format!("{exact}");
    not(&verdict(&sheet(SOFT, &[], &[("holds", &at)]), "holds"), "Too close");
}

#[test]
fn odd_ways_to_write_a_number_never_turn_into_a_pass() {
    for (id, odd) in [("le", "1e-300"), ("le", "1e308"), ("le", "8 mm 8"), ("le", "8..5"), ("le", "--8"), ("load", "1e-400"), ("load", "8 kg"), ("load", "8 MPa"), ("load", "about 8 kN"), ("su", "310 N"), ("su", "1,310.5"), ("ls", "20 kN"), ("own_p", "x")] {
        let s = sheet(SOFT, &[("thread", if id == "own_p" { "13" } else { "7" }), ("own_d", "8"), (id, odd)], &[("holds", "1")]);
        assert!(matches!(verdict(&s, "holds").answer, Answer::NotChecked(_)), "{id} = {odd}: {:?}", verdict(&s, "holds").answer);
    }
    // A limit that cannot be read, and one that is nothing.
    for bad in ["0", "-1", "nan", "inf", "2 N", "x"] {
        assert!(matches!(verdict(&sheet(SOFT, &[], &[("holds", bad)]), "holds").answer, Answer::NotChecked(_)), "{bad}");
    }
}
