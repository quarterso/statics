//! Heat through a wall: layers in series with a film of air on each side, steady and one way. Each number is compared with a
//! closed-form answer worked out in the comment above it, then the sheet is held to PASS, FAIL with its margin, and Not checked.
//!
//! Formulas (Incropera, Fundamentals of Heat and Mass Transfer, ch. 3, composite walls; ISO 6946, surface resistances):
//!   Fourier's law, one layer   q = k·ΔT / t                         heat flux through a flat layer, W/m²
//!   R_layer = t / k,  R_film = 1 / h                                resistances in m²·K/W, in series
//!   R_t     = 1/h_i + Σ t_n/k_n + 1/h_o
//!   U       = 1 / R_t,  q = U·(T_i − T_o),  Q = q·A
//!   T_si    = T_i − q/h_i,  T_so = T_o + q/h_o,  T after layer n = T_si − q·Σ t/k
//! ISO 6946 for a wall, heat flowing horizontally: R_si = 0.13 and R_se = 0.04 m²·K/W, so h_i = 1/0.13 = 7.6923 and h_o = 25.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{run, start, Field, Out, SUMS};

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "wall").expect("the sum Heat through a wall")
}

fn try_of(given: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    let s = sum();
    run(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default()))
}

/// A in m², the air temperatures in °C, h_i and h_o in W/m²·K, the first layer in mm and W/m·K, and more layers if given.
fn of(a: &str, ti: &str, to: &str, hi: &str, ho: &str, layers: &[(&str, &str)]) -> Vec<Out> {
    let mut g = vec![("area", a), ("ti", ti), ("to", to), ("hi", hi), ("ho", ho)];
    let ids = [("t1", "k1"), ("t2", "k2"), ("t3", "k3")];
    for (n, (t, k)) in layers.iter().enumerate() {
        g.push((ids[n].0, t));
        g.push((ids[n].1, k));
    }
    try_of(&g).unwrap()
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn is(v: &[Out], id: &str, want: f64) {
    let got = get(v, id);
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.), "{id}: Statics has {got}, the reference {want}");
}

#[test]
fn one_brick_layer_and_two_films() {
    // A = 10 m², 20 °C inside, −10 °C outside, h_i = 8, h_o = 25, one layer 200 mm of k = 0.8.
    // R_t = 1/8 + 0.2/0.8 + 1/25 = 0.125 + 0.25 + 0.04 = 0.415. U = 2.409639. q = 30/0.415 = 72.289157 W/m². Q = 722.89157 W.
    // T_si = 20 − 72.289157/8 = 10.963855. T_so = −10 + 72.289157/25 = −7.108434.
    let v = of("10", "20", "-10", "8", "25", &[("200", "0.8")]);
    is(&v, "rtot", 0.415);
    is(&v, "u", 1. / 0.415);
    is(&v, "flux", 30. / 0.415);
    is(&v, "loss", 300. / 0.415);
    is(&v, "inside", 20. - 30. / 0.415 / 8.);
    is(&v, "outside", -10. + 30. / 0.415 / 25.);
    assert!(v.iter().all(|o| o.id != "face1"), "one layer has no face between layers");
}

#[test]
fn three_layers_in_series() {
    // Plaster 15 mm k 0.7, mineral wool 100 mm k 0.04, brick 200 mm k 0.8. h_i = 8, h_o = 25, ΔT = 30 K, A = 10.
    // R_t = 0.125 + 0.0214286 + 2.5 + 0.25 + 0.04 = 2.9364286. U = 0.3405497. q = 10.2164923. Q = 102.164923 W.
    // T_si = 20 − 10.2164923/8 = 18.7229385. After the plaster: 18.7229385 − 10.2164923·0.0214286 = 18.5040136.
    // After the wool: 18.5040136 − 10.2164923·2.5 = −7.0372172. T_so = −10 + 10.2164923/25 = −9.5913403.
    let v = of("10", "20", "-10", "8", "25", &[("15", "0.7"), ("100", "0.04"), ("200", "0.8")]);
    is(&v, "rtot", 2.9364285714285714);
    is(&v, "u", 0.34054974458769155);
    is(&v, "loss", 102.16492337630747);
    is(&v, "inside", 18.722938457796158);
    is(&v, "face1", 18.504013621989785);
    is(&v, "face2", -7.037217222087083);
    is(&v, "outside", -9.59134030649477);
}

#[test]
fn a_wall_by_the_iso_6946_surface_resistances() {
    // 100 mm of insulation, k = 0.04: R = 2.5. With R_si = 0.13 and R_se = 0.04: R_t = 2.67, U = 0.374532 W/m²·K.
    // ΔT = 30: q = 11.235955 W/m², A = 10 m²: Q = 112.35955 W. T_si = 20 − 11.235955·0.13 = 18.539326.
    let v = of("10", "20", "-10", "7.692307692307692", "25", &[("100", "0.04")]);
    is(&v, "rtot", 2.67);
    is(&v, "u", 1. / 2.67);
    is(&v, "loss", 300. / 2.67);
    is(&v, "inside", 20. - 30. / 2.67 * 0.13);
    is(&v, "outside", -10. + 30. / 2.67 * 0.04);
}

#[test]
fn films_that_do_not_resist_leave_fourier_s_law() {
    // With h = 10^9 the films are nothing. One layer, t = 0.1 m, k = 0.5, A = 2 m², 20 K across it: Fourier's law
    // Q = k·A·ΔT / t = 0.5·2·20 / 0.1 = 200 W. The surfaces are at the air temperatures.
    let v = of("2", "20", "0", "1e9", "1e9", &[("100", "0.5")]);
    assert!((get(&v, "loss") / 200. - 1.).abs() < 1e-6, "{}", get(&v, "loss"));
    assert!((get(&v, "inside") - 20.).abs() < 1e-6 && get(&v, "outside").abs() < 1e-6);
}

#[test]
fn the_same_flux_goes_through_every_layer() {
    // k·ΔT/t of each layer is q: the drop over a layer is q·t/k, and the drops with those of the two films add up to ΔT.
    let v = of("10", "20", "-10", "8", "25", &[("15", "0.7"), ("100", "0.04"), ("200", "0.8")]);
    let q = get(&v, "flux");
    let (si, f1, f2, so) = (get(&v, "inside"), get(&v, "face1"), get(&v, "face2"), get(&v, "outside"));
    assert!((0.7 * (si - f1) / 0.015 / q - 1.).abs() < 1e-9);
    assert!((0.04 * (f1 - f2) / 0.1 / q - 1.).abs() < 1e-9);
    assert!((0.8 * (f2 - so) / 0.2 / q - 1.).abs() < 1e-9);
    assert!((8. * (20. - si) / q - 1.).abs() < 1e-9 && (25. * (so + 10.) / q - 1.).abs() < 1e-9);
}

#[test]
fn the_order_of_the_layers_changes_the_surfaces_and_not_the_loss() {
    // Series resistances commute: Q and U are the same, the inner surface is not.
    let a = of("10", "20", "-10", "8", "25", &[("100", "0.04"), ("200", "0.8")]);
    let b = of("10", "20", "-10", "8", "25", &[("200", "0.8"), ("100", "0.04")]);
    assert!((get(&a, "loss") / get(&b, "loss") - 1.).abs() < 1e-12 && (get(&a, "u") / get(&b, "u") - 1.).abs() < 1e-12);
    // The air film sets the surface: T_si = 20 − q/8 with the same q, so the surface does not move with the order either.
    assert!((get(&a, "inside") - get(&b, "inside")).abs() < 1e-12, "the films decide the surface, not the order");
    assert!(get(&a, "face1") != get(&b, "face1"));
    // One layer cut in two of the same material changes nothing: 0.3 m of k 0.8 is 0.1 m and 0.2 m of it.
    let c = of("10", "20", "-10", "8", "25", &[("300", "0.8")]);
    let d = of("10", "20", "-10", "8", "25", &[("100", "0.8"), ("200", "0.8")]);
    assert!((get(&c, "loss") / get(&d, "loss") - 1.).abs() < 1e-12);
}

#[test]
fn the_other_way_round_and_no_difference_at_all() {
    // Outside warmer: the flux changes sign, Q is the same size. Surfaces: T_si = −10 + 72.289157/8 = −0.963855,
    // T_so = 20 − 72.289157/25 = 17.108434.
    let a = of("10", "20", "-10", "8", "25", &[("200", "0.8")]);
    let b = of("10", "-10", "20", "8", "25", &[("200", "0.8")]);
    assert!((get(&a, "loss") - get(&b, "loss")).abs() < 1e-9);
    is(&b, "inside", -10. + 30. / 0.415 / 8.);
    is(&b, "outside", 20. - 30. / 0.415 / 25.);
    // Same air on both sides: nothing flows and both surfaces are at that temperature.
    let c = of("10", "15", "15", "8", "25", &[("200", "0.8")]);
    is(&c, "loss", 0.);
    is(&c, "inside", 15.);
    is(&c, "outside", 15.);
}

#[test]
fn it_goes_by_area_the_difference_and_each_resistance() {
    let a = of("10", "20", "-10", "8", "25", &[("200", "0.8")]);
    // Twice the area, twice the loss and the same U. Half the difference, half the loss.
    let b = of("20", "20", "-10", "8", "25", &[("200", "0.8")]);
    assert!((get(&b, "loss") / get(&a, "loss") - 2.).abs() < 1e-12 && get(&b, "u") == get(&a, "u"));
    let c = of("10", "5", "-10", "8", "25", &[("200", "0.8")]);
    assert!((get(&c, "loss") * 2. / get(&a, "loss") - 1.).abs() < 1e-12);
    // More wall always loses less: a thicker layer, a better conductivity, never more.
    let d = of("10", "20", "-10", "8", "25", &[("400", "0.8")]);
    assert!(get(&d, "loss") < get(&a, "loss"));
}

#[test]
fn units_are_read_and_nonsense_is_refused() {
    // 200 mm is 0.2 m and 7.874015748 in. 10 m² is 107.639104 ft². A conductivity in W/m·K is the same as in W/(m·K).
    let a = of("10", "20", "-10", "8", "25", &[("200", "0.8")]);
    let b = of("10 m²", "20 °C", "-10 °C", "8 W/m²·K", "25 W/m²·K", &[("0.2 m", "0.8 W/m·K")]);
    let c = of("107.639104 ft²", "20", "-10", "8", "25", &[("7.874015748 in", "0.8")]);
    assert!((get(&a, "loss") / get(&b, "loss") - 1.).abs() < 1e-12);
    assert!((get(&a, "loss") / get(&c, "loss") - 1.).abs() < 1e-6);
    for id in ["area", "hi", "ho", "t1", "k1"] {
        for bad in ["", "0", "-3", "abc", "5 parsecs"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad:?}");
        }
    }
    for id in ["ti", "to"] {
        for bad in ["", "abc", "5 N"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad:?}");
        }
        // A temperature in °F or K would be read as a difference and be wrong.
        for bad in ["68 °F", "293 K", "68F"] {
            assert!(try_of(&[(id, bad)]).unwrap_err().contains("°C"), "{id} {bad:?}");
        }
    }
    // A film coefficient is not a conductivity.
    assert!(try_of(&[("k1", "8 W/m²·K")]).is_err());
}

#[test]
fn layers_come_in_order_and_whole() {
    assert!(try_of(&[("t2", "10")]).unwrap_err().contains("Layer 2"));
    assert!(try_of(&[("k2", "0.5")]).unwrap_err().contains("Layer 2"));
    assert!(try_of(&[("t3", "10"), ("k3", "0.5")]).unwrap_err().contains("layer 2"));
    assert!(try_of(&[("t2", "10"), ("k2", "0.5"), ("t3", "10")]).unwrap_err().contains("Layer 3"));
    assert!(try_of(&[("t2", "10"), ("k2", "0")]).is_err());
    assert_eq!(try_of(&[("t2", "10"), ("k2", "0.5"), ("t3", "10"), ("k3", "0.5")]).unwrap().iter().filter(|o| o.id.starts_with("face")).count(), 2);
}

// ---------- the sheet and the report

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("wall");
    for (k, v) in [("area", "10"), ("ti", "20"), ("to", "-10"), ("hi", "8"), ("ho", "25"), ("t1", "200"), ("k1", "0.8")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Wall".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const Q: &str = "Heat flow through the wall";
const U: &str = "U-value of the wall";
const IN: &str = "Inside surface temperature";
const OUT: &str = "Outside surface temperature";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // The brick wall: Q = 722.8916 W. At most 800 W holds with 77.1084 W to spare. At most 600 W fails by 122.8916 W.
    let v = first(&sheet(&[], &[("loss", "800")]), Q);
    assert_eq!(v.answer, Answer::Held);
    assert!((v.margin().unwrap().amount - (800. - 300. / 0.415 * 1.)).abs() < 1e-9, "{:?}", v.margin());
    let s = sheet(&[], &[("loss", "600 W")]);
    let v = first(&s, Q);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (600. - 300. / 0.415)).abs() < 1e-9 && v.margin().unwrap().amount < 0.);
    let page = quarter_report::page::page(&s.report(&statics::sheet::Now::None, None));
    assert!(page.contains("FAIL"), "{page}");
    assert!(s.report(&statics::sheet::Now::None, None).result().contains("FAILED"));
    // 0.8 kW is the same as 800 W.
    assert_eq!(first(&sheet(&[], &[("loss", "0.8 kW")]), Q).answer, Answer::Held);
    // U = 2.4096 W/m²·K: at most 3 holds, at most 2 fails.
    assert_eq!(first(&sheet(&[], &[("u", "3")]), U).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("u", "2 W/m²·K")]), U).answer, Answer::Crossed);
    // The inside surface is at 10.9639 °C: at least 8 holds, at least 12.6 (a dew point) fails, with 1.6361 below.
    assert_eq!(first(&sheet(&[], &[("inside", "8")]), IN).answer, Answer::Held);
    let v = first(&sheet(&[], &[("inside", "12.6 °C")]), IN);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (20. - 30. / 0.415 / 8. - 12.6)).abs() < 1e-9);
    // The outside surface is at −7.1084 °C: at most 5 holds. (A limit has to be above 0, so a frost limit is not set here.)
    assert_eq!(first(&sheet(&[], &[("outside", "5")]), OUT).answer, Answer::Held);
    // A hot wall: 200 °C inside, 20 outside, 100 mm of k 0.1, h_i = 20, h_o = 10. R_t = 0.05 + 1 + 0.1 = 1.15, q = 156.5217,
    // T_so = 20 + 15.65217 = 35.65217 °C. At most 60 °C holds, at most 30 does not.
    let hot = [("ti", "200"), ("to", "20"), ("hi", "20"), ("ho", "10"), ("t1", "100"), ("k1", "0.1")];
    assert_eq!(first(&sheet(&hot, &[("outside", "60")]), OUT).answer, Answer::Held);
    assert_eq!(first(&sheet(&hot, &[("outside", "30")]), OUT).answer, Answer::Crossed);
}

#[test]
fn a_result_on_the_limit_or_without_its_inputs_is_never_a_pass() {
    let limit = format!("{}", 300. / 0.415);
    let v = first(&sheet(&[], &[("loss", &limit)]), Q);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("Too close")), "{:?}", v.answer);
    for (id, bad, says) in [("area", "", "Area"), ("hi", "5 m", "Film"), ("t1", "0", "Thickness"), ("k1", "", "conductivity"), ("ti", "", "temperature"), ("t2", "5", "Layer 2")] {
        let v = first(&sheet(&[(id, bad)], &[("loss", "1000")]), Q);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(says)), "{id}: {:?}", v.answer);
    }
    // A limit in °F is refused, a limit of 0 or less is refused, a limit of the wrong kind is refused.
    for bad in ["54 °F", "290 K", "0", "-5"] {
        let v = first(&sheet(&[], &[("inside", bad)]), IN);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("limit")), "{bad}: {:?}", v.answer);
    }
    assert!(matches!(&first(&sheet(&[], &[("loss", "5 N")]), Q).answer, Answer::NotChecked(_)));
    // No limit at all.
    assert!(matches!(&first(&sheet(&[], &[]), "Heat through a wall").answer, Answer::NotChecked(w) if w.contains("No limit")));
}

#[test]
fn what_can_break_first_stays_not_checked_until_a_person_closes_it() {
    let s = sheet(&[], &[("loss", "1000")]);
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    for n in ["Thermal bridges, studs, fixings, gaps", "Moisture, air leakage and condensation in the wall", "Heating up, sun, wind and rain"] {
        assert!(names.contains(&n.to_string()), "{n} is not in {names:?}");
    }
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("Not checked") && !result.starts_with("All"), "{result}");
    // A document closes one, a reason closes the other two.
    let mut s = sheet(&[], &[("loss", "1000")]);
    s.checks[0].seen.insert("bridges", "Wall build-up drawing A-201, sheet 3".into());
    s.checks[0].waived.insert("wet", "The wall is dry, and the vapour check is in the report of 3 May, section 4.".into());
    s.checks[0].waived.insert("time", "Only the steady winter loss is asked for. The warm-up is not part of this job.".into());
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("Thermal bridges") || n.starts_with("Moisture") || n.starts_with("Heating up")), "{names:?}");
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("PASS"), "{result}");
}

#[test]
fn the_sheet_is_saved_and_read_again() {
    let s = sheet(&[("t2", "100"), ("k2", "0.04")], &[("u", "0.5"), ("inside", "17")]);
    let t = s.to_text();
    assert!(t.contains("[Heat through a wall]") && t.contains("Thermal conductivity of layer 2"), "{t}");
    let again = Sheet::read(t.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{t}"));
    assert_eq!(again.to_text(), t);
    assert_eq!(again.judge(0).verdicts, s.judge(0).verdicts);
    // R_t = 0.125 + 0.25 + 2.5 + 0.04 = 2.915, U = 0.343053: holds 0.5. T_si = 20 − 30/2.915/8 = 18.713551: holds 17.
    assert_eq!(first(&again, U).answer, Answer::Held);
    assert_eq!(first(&again, IN).answer, Answer::Held);
}

/// The example that ships with the app is this sheet. By hand: plasterboard 12.5 mm k 0.25, mineral wool 100 mm k 0.04, brick
/// 100 mm k 0.8, h_i = 7.69, h_o = 25, 12 m², ΔT = 30. R_t = 0.130039 + 0.05 + 2.5 + 0.125 + 0.04 = 2.845039, U = 0.351489 fails a
/// limit of 0.30 by 0.051489, and the inside surface 20 − 10.54467/7.69 = 18.62878 °C holds a limit of 17.
#[test]
fn the_example_sheet_is_the_one_that_ships_and_reads_as_it_should() {
    let mut s = sheet(&[], &[("u", "0.3"), ("inside", "17")]);
    s.title = "Outer wall of a room".into();
    s.by = String::new();
    s.checks[0].name = "Outer wall, three layers".into();
    s.checks[0].why = "Made up for this sample. Typical conductivities of plasterboard, mineral wool and brick".into();
    for (k, v) in [("area", "12 m²"), ("ti", "20 °C"), ("to", "-10 °C"), ("hi", "7.69 W/m²·K"), ("ho", "25 W/m²·K"), ("t1", "12.5 mm"), ("k1", "0.25 W/m·K"), ("t2", "100 mm"), ("k2", "0.04 W/m·K"), ("t3", "100 mm"), ("k3", "0.8 W/m·K")] {
        s.checks[0].given.insert(k, v.into());
    }
    s.checks[0].seen.insert("bridges", "Wall build-up drawing A-201, sheet 3 (example, not a real document)".into());
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(std::path::Path::new(&out).join("wall.check"), s.to_text()).unwrap();
    }
    assert_eq!(s.to_text(), statics::sample::WALL, "the example in samples/wall.check is not this sheet");
    let again = Sheet::read(statics::sample::WALL.as_bytes()).unwrap();
    let (a, b) = (first(&again, U), first(&again, IN));
    assert_eq!(a.answer, Answer::Crossed);
    assert!((a.value.unwrap() - 0.35148902910868507).abs() < 1e-9);
    assert!((a.margin().unwrap().amount - (0.3 - 0.35148902910868507)).abs() < 1e-9);
    assert_eq!(b.answer, Answer::Held);
    let rep = again.report(&statics::sheet::Now::None, None).result();
    assert!(rep.contains("FAILED") && rep.contains("Not checked") && rep.contains("PASS"), "{rep}");
}
