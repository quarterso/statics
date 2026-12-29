//! The sums against answers worked out by hand from the formulas of a textbook, with every step written down.

use statics::sums::{Field, Grade, MATERIALS, Out, SUMS, Sum, run, shown, start};

fn sum(id: &str) -> &'static Sum {
    SUMS.iter().find(|s| s.id == id).unwrap()
}

fn of(id: &str, given: &[(&str, &str)]) -> Vec<Out> {
    let s = sum(id);
    run(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default())).unwrap()
}

#[track_caller]
fn is(v: &[Out], name: &str, want: f64) {
    let o = v.iter().find(|o| o.id == name).unwrap_or_else(|| panic!("{name} is not in {:?}", v.iter().map(|o| &o.id).collect::<Vec<_>>()));
    assert!((o.value - want).abs() <= want.abs() * 2e-3, "{name}: {} is not {want}", o.value);
}

fn material(name: &str) -> String {
    MATERIALS.iter().position(|m| m.name.starts_with(name)).unwrap().to_string()
}

#[test]
fn a_beam_held_at_one_end() {
    // 20 x 10 mm, I = 20·10³/12 = 1666.7 mm⁴. M = 50·200 = 10 000 N·mm. σ = 10 000·5/1666.7 = 30 MPa.
    // δ = 50·200³/(3·68 900·1666.7) = 1.1611 mm. m = 2.7e-6·200·200 = 108 g.
    let v = of("beam", &[]);
    is(&v, "stress", 30e6);
    is(&v, "bend", 1.1611e-3);
    is(&v, "yield", 9.2);
    is(&v, "mass", 0.108);
    // f = 3.516/(2π·0.2²)·√(68.9e9·1.6667e-9/(2700·2e-4)) = 13.99·14.583 = 204.0 Hz
    is(&v, "freq", 204.0);
}

#[test]
fn a_beam_on_two_supports_and_one_held_at_both_ends() {
    let tube = [("section", "2"), ("d", "25 mm"), ("t", "2 mm"), ("l", "1 m"), ("f", "300 N")];
    let with = |how: &'static str| { let mut g = tube.to_vec(); g.push(("how", how)); of("beam", &g) };
    // I = π(25⁴ − 21⁴)/64 = 9628.2 mm⁴. In the middle: M = 75 N·m, σ = 75 000·12.5/9628.2 = 97.37 MPa, δ = 300e9/(48·68900·9628.2) = 9.421 mm
    let v = with("2");
    is(&v, "inertia", 9628.2e-12);
    is(&v, "stress", 97.37e6);
    is(&v, "bend", 9.421e-3);
    // All along: half the moment, 5/8 of the bend. Held fast: a quarter of the bend.
    is(&with("3"), "bend", 9.421e-3 * 0.625);
    is(&with("4"), "bend", 9.421e-3 * 0.25);
}

#[test]
fn an_arm_near_the_speed_of_its_motor_is_said() {
    // k = 3·68.9e9·1.6667e-9/0.125³ = 176 384 N/m. m = 0.04 + 0.2357·0.0675 = 0.05591. f = √(k/m)/2π = 282.7 Hz
    let v = of("arm", &[]);
    is(&v, "stiff", 176_384.);
    is(&v, "freq", 282.7);
    is(&v, "speed", 14_000. / 60.);
    // 21 % away, and 30 % were asked for.
    assert_eq!(v[0].grade, Grade::Over);
    assert_eq!(of("arm", &[("turns", "17000 rpm")])[0].grade, Grade::Over);
    assert_eq!(of("arm", &[("turns", "6000 rpm")])[0].grade, Grade::Good);
}

#[test]
fn an_m8_bolt() {
    // A = π/4·(8 − 0.9382·1.25)² = 36.61 mm². F = 25/(0.2·0.008) = 15 625 N, which is 0.7358 of 580·36.61.
    let v = of("bolt", &[("thread", "7"), ("torque", "25"), ("n", "1"), ("pull", "4000"), ("push", "0"), ("scatter", "0")]);
    is(&v, "area", 36.61e-6);
    is(&v, "preload", 15_625.);
    is(&v, "use", 0.7358);
    // Opens at 15 625/(0.8·4000) = 4.883. Proof at 21 234/(15 625 + 800) = 1.2928.
    is(&v, "open", 4.883);
    is(&v, "proof", 1.2928);
}

#[test]
fn a_shaft_with_torque_and_bending() {
    // J = π·20⁴/32 = 15 708 mm⁴. τ = 100 000·10/15 708 = 63.66 MPa. σ = 60 000·10/7854 = 76.39. σ_v = √(76.39² + 3·63.66²) = 134.2
    let v = of("shaft", &[("d", "20"), ("torque", "100"), ("bend", "60"), ("l", "500"), ("over", "500"), ("material", &material("Steel S235")), ("turns", "1500 rpm")]);
    is(&v, "shear", 63.66e6);
    is(&v, "bending", 76.39e6);
    is(&v, "all", 134.2e6);
    // θ = 100·0.5/(80.77e9·1.5708e-8) = 0.03941 rad = 2.258°. P = 100·157.08 = 15.71 kW.
    is(&v, "twist", 2.258);
    is(&v, "power", 15_708.);
    // f = π/(2·0.25)·√(210e9·7.854e-9/(7850·3.1416e-4)) = 6.2832·25.86 = 162.5 Hz
    is(&v, "critical", 162.5);
}

#[test]
fn a_long_column_and_a_short_one() {
    // Round, 10 mm, 1 m, both ends turn: I = 490.87 mm⁴, F = π²·210e9·490.87e-12/1² = 1017.4 N
    let steel = material("Steel S235");
    let g = [("section", "1"), ("d", "10"), ("f", "100"), ("material", steel.as_str())];
    let with = |l: &'static str| { let mut g = g.to_vec(); g.push(("l", l)); of("column", &g) };
    is(&with("1000"), "load", 1017.4);
    // 100 mm: slenderness 100/2.5 = 40. σ = 235·(1 − 235·1600/(4π²·210 000)) = 224.3 MPa, on 78.54 mm² = 17 619 N
    is(&with("100"), "load", 17_619.);
}

#[test]
fn a_thick_tube_and_a_round_plate() {
    // b = 20, a = 10, p = 10 MPa: hoop = 10·(400 + 100)/(400 − 100) = 16.667, along 3.333
    let v = of("tube", &[("d", "40"), ("t", "10"), ("p", "100 bar")]);
    is(&v, "hoop", 16.667e6);
    is(&v, "along", 3.3333e6);
    // σ_v = √(½·(13.333² + 13.333² + 26.667²)) = 23.094
    is(&v, "all", 23.094e6);
    // r = 50, t = 3, 1 bar: σ = 0.75·0.1·2500/9 = 20.83 MPa. D = 68.9e9·2.7e-8/(12·0.91) = 170.36. δ = 1e5·0.05⁴/(64·170.36) = 0.05732 mm
    let like = [("material", "6"), ("material_e", "68.9 GPa"), ("material_s", "276 MPa"), ("material_nu", "0.3")];
    let v = of("plate", &like);
    is(&v, "stress", 20.833e6);
    is(&v, "bulge", 5.732e-5);
    // Resting on its edge: σ = 3·3.3·0.1·2500/(8·9) = 34.375, δ is (5.3/1.3) times as much.
    let v = of("plate", &[&like[..], &[("edge", "1")]].concat());
    is(&v, "stress", 34.375e6);
    is(&v, "bulge", 5.732e-5 * 5.3 / 1.3);
}

#[test]
fn heat_a_spring_a_bearing_and_a_thread() {
    // 200 mm of aluminium and steel, 40 K: 0.1888 and 0.096 mm
    let v = of("heat", &[("b", &material("Steel S235"))]);
    is(&v, "first", 1.888e-4);
    is(&v, "differ", 9.28e-5);
    // k = 79.3e3·1/(8·512·8) = 2.420 N/mm. C = 8: K_W = 31/28 + 0.0769 = 1.184. τ = 8·10·8/π·1.184 = 241.2 MPa
    let v = of("spring", &[("g", "79.3 GPa")]);
    is(&v, "stiff", 2420.);
    is(&v, "stress", 241.2e6);
    // (3250/200)³ = 4291 million turns, at 50 a second: 85.8e6 s = 23 839 h
    is(&of("bearing", &[]), "life", 23_839. * 3600.);
    // π·4·6·0.75·0.577·45 = 1468 N for a plastic that yields at 45 MPa, with three quarters of the thread.
    is(&of("screw", &[("material", "6"), ("material_s", "45"), ("part", "0.75")]), "holds", 1468.);
}

#[test]
fn every_sum_begins_with_an_answer_and_refuses_nonsense() {
    for s in SUMS {
        let v = of(s.id, &[]);
        assert!(v.len() >= 3 && !s.leaves_out.is_empty(), "{}", s.id);
        assert!(v.iter().all(|o| !o.how.is_empty() && !o.text().contains("no number")), "{}", s.id);
        let first = |f: &str| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default();
        // The static rating of a bearing may stay empty, and the way of the torque. So may the second and third layer of a wall
        // (what is typed in them but is no number is still refused: tests/wall.rs). So may the bore, torque and force of a press fit, and the free length
        // and the strength of a spring (tests/spring.rs), and the load and the length of a screw in a tapped hole (tests/tapped_hole.rs), and the second material of a contact (E and Poisson's ratio, both or neither: tests/hertz.rs).
        for f in s.fields.iter().filter(|f| !(matches!(s.id, "line" | "tired" | "cases" | "pull" | "wind") && f.name.contains("(optional)")) && !matches!(f.id, "m1" | "a1" | "m2" | "a2" | "kg" | "to2" | "ti2" | "c0" | "over" | "su" | "kf" | "kfs") && !(s.id == "wall" && matches!(f.id, "t2" | "k2" | "t3" | "k3")) && !(s.id == "press" && matches!(f.id, "di" | "tq" | "ax" | "dx" | "mup")) && !(s.id == "spring" && matches!(f.id, "free" | "share")) && !(s.id == "tap" && matches!(f.id, "ls" | "load")) && !(s.id == "hertz" && matches!(f.id, "e2" | "nu2")) && !(s.id == "cool" && matches!(f.id, "cond" | "vol")) && !(s.id == "pipe" && matches!(f.id, "fit" | "dz")) && shown(s, f, &first) && matches!(f.ask, statics::sums::Ask::Number { .. })) {
            for bad in ["", "abc", "5 parsecs"] {
                assert!(run(s, &|id| if id == f.id { bad.into() } else { first(id) }).is_err(), "{} {} {bad}", s.id, f.id);
            }
        }
    }
    let b = sum("beam");
    let first = |f: &str| b.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default();
    assert_eq!(run(b, &|id| if id == "l" { "5 N".into() } else { first(id) }).unwrap_err(), "Length: This has to be a length. N is a force.");
}

#[test]
fn a_column_gives_way_about_its_weak_side() {
    // Euler: F = π²·E·I / (K·L)², and I is the least second moment of the cross section, since the bar is free to
    // bend either way (https://en.wikipedia.org/wiki/Euler%27s_critical_load). Steel S235, E = 210 000 MPa, K = 1.
    let steel = material("Steel S235");
    // I beam 50 wide, 100 high, flanges and web 5, 3 m long. A = 50·100 − 45·90 = 950 mm².
    // About the web: I = (2·5·50³ + 90·5³)/12 = 105 104 mm⁴. The strong way is (50·100³ − 45·90³)/12 = 1 432 917 mm⁴.
    // r = √(105 104/950) = 10.518 mm, slenderness 3000/10.518 = 285.2, far above the bound of 132.8, so Euler holds.
    // F = π²·210 000·105 104/3000² = 24 204 N.
    let v = of("column", &[("section", "4"), ("b", "50"), ("h", "100"), ("t", "5"), ("w", "5"), ("l", "3 m"), ("f", "1000"), ("material", steel.as_str())]);
    is(&v, "slender", 285.2);
    is(&v, "load", 24_204.);
    // Box 20 wide, 40 high, wall 2, 2 m long. A = 800 − 16·36 = 224 mm². Across its width: I = (40·20³ − 36·16³)/12 = 14 379 mm⁴.
    // F = π²·210 000·14 379/2000² = 7450 N.
    let v = of("column", &[("section", "3"), ("b", "20"), ("h", "40"), ("t", "2"), ("l", "2 m"), ("f", "1000"), ("material", steel.as_str())]);
    is(&v, "load", 7450.);
    // Turned by a quarter it is the same bar.
    let v = of("column", &[("section", "3"), ("b", "40"), ("h", "20"), ("t", "2"), ("l", "2 m"), ("f", "1000"), ("material", steel.as_str())]);
    is(&v, "load", 7450.);
}
