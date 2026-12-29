//! Row 143: `statics surface --area ... --power ... --ambient ... --limit ... --emissivity ... (--h ... | --plate-height ... --air ...)`. All numbers are made up.
//! By hand and again with python3 (a separate bisection on P = h A (Ts - Ta) + eps sigma A (Ts^4 - Tsur^4), sigma = 5.670374419e-8):
//!   0.2 m2, 30 W, ambient and surroundings 25 C (298.15 K), h = 10 W/m2K, emissivity 0.85: Ts = 307.911708266 K = 34.7617 C; convection 19.5234 W, radiation 10.4766 W.
//!   Emissivity 0: Ts = 298.15 + 30 / (10 · 0.2) = 313.15 K = 40 C exactly. With h = 0 and emissivity 0.85: Ts^4 = 298.15^4 + 30 / (0.85 · sigma · 0.2), Ts = 323.957584 K.
//!   Natural convection, vertical plate 0.4 m high, air k 0.0265 W/mK, nu 17e-6 m2/s, Pr 0.71, properties at 40 C: Ts = 314.216539 K (41.0665 C), Ra = 8.0910e7,
//!   Nu = 57.3346 (at Ra 1e8 and Pr 0.71 the correlation gives 61.0652, which was also worked by hand: 0.825 + 0.387 · 21.544 / 1.1929 = 7.814, squared), h = 3.79842 W/m2K.
//!   At 300 W the surface would be at 126.76 C, 75.9 C film temperature: more than 25 K from the 40 C of the typed properties: Not checked.

mod common;
use common::{check, close, js, st, TempDir};

const FIXED: [&str; 10] = ["surface", "--area", "0.2 m2", "--power", "30 W", "--ambient", "25 C", "--surroundings", "25 C", "--emissivity"];

fn go(more: &[&str]) -> (i32, serde_json::Value) {
    let t = TempDir::new(&format!("surf-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let mut a: Vec<&str> = FIXED.to_vec();
    a.extend_from_slice(more);
    js(&t, &a)
}

static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn without(ok: &[&'static str], k: &str) -> Vec<&'static str> {
    let (mut v, mut i) = (vec![], 0);
    while i < ok.len() {
        if ok[i] == k { i += 2 } else { v.push(ok[i]); i += 1 }
    }
    v
}

fn with(ok: &[&'static str], k: &str, val: &'static str) -> Vec<&'static str> {
    let (mut v, mut i) = (vec![], 0);
    while i < ok.len() {
        if ok[i] == k { v.push(ok[i]); v.push(val); i += 2 } else { v.push(ok[i]); i += 1 }
    }
    v
}

const AIR: &str = "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C";

#[test]
fn convection_and_radiation_with_a_typed_coefficient_by_hand() {
    let (code, j) = go(&["0.85", "--h", "10 W/m2/K", "--limit", "60 C"]);
    assert_eq!(code, 0, "{j}");
    close(j["surface_temperature"].as_f64().unwrap(), 307.91170826622147);
    close(j["surface_temperature_c"].as_f64().unwrap(), 34.76170826622149);
    close(j["convection"].as_f64().unwrap(), 19.52341653244298);
    close(j["radiation"].as_f64().unwrap(), 10.476583467556967);
    close(j["convection"].as_f64().unwrap() + j["radiation"].as_f64().unwrap(), 30.);
    let c = check(&j, "surface temperature against the limit");
    assert_eq!(c["result"], "PASS");
    close(c["margin"].as_f64().unwrap(), 333.15 - 307.91170826622147);
    assert_eq!(c["margin_unit"], "K");
    assert_eq!(j["units"]["temperature"], "K");
}

#[test]
fn without_radiation_the_surface_is_where_the_power_over_h_a_puts_it_and_the_limit_edge_is_exact() {
    let (code, j) = go(&["0", "--h", "10 W/m2/K", "--limit", "40 C"]);
    assert_eq!(code, 0, "{j}");
    close(j["surface_temperature"].as_f64().unwrap(), 313.15);
    assert!(check(&j, "surface temperature against the limit")["margin"].as_f64().unwrap().abs() < 1e-9);
    let (code, j) = go(&["0", "--h", "10 W/m2/K", "--limit", "39.99 C"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "surface temperature against the limit")["margin"].as_f64().unwrap(), -0.01);
}

#[test]
fn radiation_alone_with_h_of_zero_has_a_closed_form() {
    let (_, j) = go(&["0.85", "--h", "0 W/m2/K", "--limit", "60 C"]);
    close(j["surface_temperature"].as_f64().unwrap(), 323.95758434574714);
    close(j["convection"].as_f64().unwrap(), 0.);
    close(j["radiation"].as_f64().unwrap(), 30.);
}

#[test]
fn natural_convection_on_a_vertical_plate_by_churchill_and_chu_by_hand() {
    let (code, j) = go(&["0.85", "--plate-height", "0.4 m", "--air", AIR, "--limit", "60 C"]);
    assert_eq!(code, 0, "{j}");
    close(j["surface_temperature"].as_f64().unwrap(), 314.2165394822581);
    close(j["rayleigh"].as_f64().unwrap(), 80909970.8209429);
    close(j["nusselt"].as_f64().unwrap(), 57.33459218818809);
    close(j["h"].as_f64().unwrap(), 3.7984167324674605);
    close(check(&j, "surface temperature against the limit")["margin"].as_f64().unwrap(), 333.15 - 314.2165394822581);
    let (code, j) = go(&["0.85", "--plate-height", "0.4 m", "--air", AIR, "--limit", "41 C"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "surface temperature against the limit")["margin"].as_f64().unwrap(), 314.15 - 314.2165394822581);
}

#[test]
fn a_method_outside_its_range_is_not_checked_and_the_number_is_still_told() {
    // 300 W: the film temperature is 75.9 C and the air properties are for 40 C.
    let t = TempDir::new("surf-range");
    let (code, out, _) = st(&t, &["surface", "--area", "0.2 m2", "--power", "300 W", "--ambient", "25 C", "--surroundings", "25 C", "--emissivity", "0.85", "--plate-height", "0.4 m", "--air", AIR, "--limit", "200 C"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("more than 25 K away") && out.contains("the surface would be at 399.9 K (126.8 C)"), "{out}");
    // A plate so small that the Rayleigh number is under 0.1.
    let (code, out, _) = st(&t, &["surface", "--area", "0.2 m2", "--power", "30 W", "--ambient", "25 C", "--surroundings", "25 C", "--emissivity", "0.85", "--plate-height", "0.0001 m", "--air", AIR, "--limit", "200 C"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("outside 0.1 to 1e12"), "{out}");
    // With the surface checked against a limit it would fail, an invalid method still says Not checked and not FAIL.
    assert!(out.contains("[Not checked] surface temperature against the limit"), "{out}");
}

#[test]
fn units_of_square_centimetres_kilowatts_fahrenheit_and_a_coefficient_per_square_centimetre_give_the_same_surface() {
    let t = TempDir::new("surf-units");
    let (code, j) = js(&t, &["surface", "--area", "2000 cm2", "--power", "0.03 kW", "--ambient", "77 °F", "--surroundings", "298.15 K", "--emissivity", "0.85", "--h", "0.001 W/cm2/K", "--limit", "333.15 K"]);
    assert_eq!(code, 0, "{j}");
    close(j["surface_temperature"].as_f64().unwrap(), 307.91170826622147);
}

#[test]
fn the_text_answer_tells_the_split_of_the_heat_and_the_method() {
    let t = TempDir::new("surf-text");
    let (code, out, _) = st(&t, &["surface", "--area", "0.2 m2", "--power", "30 W", "--ambient", "25 C", "--surroundings", "25 C", "--emissivity", "0.85", "--plate-height", "0.4 m", "--air", AIR, "--limit", "60 C"]);
    assert_eq!(code, 0);
    assert!(out.contains("Surface temperature 314.2 K (41.07 C)") && out.contains("Churchill and Chu, from memory") && out.contains("[PASS] surface temperature against the limit"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("surf-bad");
    let ok: Vec<&'static str> = vec!["surface", "--area", "0.2 m2", "--power", "30 W", "--ambient", "25 C", "--surroundings", "25 C", "--emissivity", "0.85", "--h", "10 W/m2/K", "--limit", "60 C"];
    for (what, args, needle) in [
        ("no area", without(&ok, "--area"), "--area"),
        ("no power", without(&ok, "--power"), "--power"),
        ("no ambient", without(&ok, "--ambient"), "--ambient"),
        ("no limit", without(&ok, "--limit"), "--limit"),
        ("no emissivity", without(&ok, "--emissivity"), "--emissivity"),
        ("no surroundings with radiation", without(&ok, "--surroundings"), "--surroundings"),
        ("no heat transfer coefficient", without(&ok, "--h"), "--h, or --plate-height"),
        ("an emissivity above 1", with(&ok, "--emissivity", "1.5"), "from 0 to 1"),
        ("a negative emissivity", with(&ok, "--emissivity", "-0.1"), "from 0 to 1"),
        ("an emissivity that is text", with(&ok, "--emissivity", "high"), "not a number"),
        ("an ambient without a unit", with(&ok, "--ambient", "25"), "no unit"),
        ("an ambient below absolute zero", with(&ok, "--ambient", "-300 C"), "absolute zero"),
        ("a limit with a unit that is no temperature", with(&ok, "--limit", "60 mm"), "not K, C or F"),
        ("an area of 0", with(&ok, "--area", "0 m2"), "more than 0"),
        ("a power of 0", with(&ok, "--power", "0 W"), "more than 0"),
        ("an area that is a length", with(&ok, "--area", "0.2 m"), "--area"),
        ("a negative h", with(&ok, "--h", "-5 W/m2/K"), "below 0"),
        ("an h without a unit", with(&ok, "--h", "10"), "no unit"),
        ("a decimal comma", with(&ok, "--power", "30,5 W"), "comma"),
        ("NaN as the power", with(&ok, "--power", "NaN W"), "--power"),
    ] {
        let (code, out, err) = st(&t, &args);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    for (what, extra, needle) in [
        ("h and a plate together", vec!["--plate-height", "0.4 m", "--air", AIR], "say one of the two ways"),
        ("a plate with no air", vec!["--plate-height", "0.4 m"], "--air"),
        ("an air with no plate", vec!["--air", AIR], "--plate-height"),
    ] {
        let mut a = ok.clone();
        a.extend(extra);
        let (code, _, err) = st(&t, &a);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
    let base: Vec<&str> = ok[..ok.len() - 4].to_vec();
    for (what, air, needle) in [
        ("air with no pr", "k=0.0265 W/m/K; nu=17e-6 m2/s; at=40 C", "no pr"),
        ("air with a key that is not known", "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C; colour=red", "colour"),
        ("air with a pr that is text", "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=big; at=40 C", "not a number"),
        ("air with a k that has no unit", "k=0.0265; nu=17e-6 m2/s; pr=0.71; at=40 C", "no unit"),
        ("air with a temperature that has no unit", "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40", "no unit"),
        ("air with a nu that is a length", "k=0.0265 W/m/K; nu=17 m; pr=0.71; at=40 C", "nu"),
        ("air with k twice", "k=0.0265 W/m/K; k=0.03 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C", "twice"),
    ] {
        let mut a = base.clone();
        a.extend(["--plate-height", "0.4 m", "--air", air, "--limit", "60 C"]);
        let (code, _, err) = st(&t, &a);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
}
