//! Row 148, the height that the fluid is lifted (optional, up is positive): Δp_h = ρ·g·Δz with g = 9.80665 m/s², added to the friction and the
//! fittings in "Pressure drop, all of it". The pipe is that of tests/pipe.rs (water, 50 mm, 10 m, 2 L/s: 2452.82 Pa by friction).
//!   5 m up: 998 · 9.80665 · 5 = 48 935.2 Pa, all of it 51 388.0 Pa. 2 m down: 998 · 9.80665 · (-2) = -19 574.1 Pa, all of it -17 121.3 Pa.
//!   16.404 ft is 5 m: the same height in another unit. Not entered: the height is told as missing; entered as 0 it is not.

use statics::sums::{full, start, Field, Notes, Out, SUMS};

fn try_full(more: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = SUMS.iter().find(|s| s.id == "pipe").expect("the sum Pressure drop in a pipe or duct");
    let given = |f: &str| more.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    full(s, &given, None)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn near(got: f64, want: f64, part: f64) {
    assert!((got - want).abs() <= part * want.abs().max(1e-12), "Statics has {got}, by hand {want}");
}

#[test]
fn the_height_is_rho_g_dz_and_is_part_of_all_of_it() {
    let (v, notes) = try_full(&[("dz", "5 m")]).unwrap();
    near(get(&v, "height"), 48_935.18, 1e-5);
    near(get(&v, "drop"), 51_388.0, 1e-5);
    assert!(notes.missed.iter().all(|m| !(m.id == "other" && m.why.contains("No height"))));
    let (w, _) = try_full(&[("dz", "-2 m")]).unwrap();
    near(get(&w, "height"), -19_574.07, 1e-5);
    near(get(&w, "drop"), -17_121.25, 1e-5);
    let (x, _) = try_full(&[("dz", "16.404199 ft")]).unwrap();
    near(get(&x, "height"), 48_935.18, 1e-5);
}

#[test]
fn no_height_is_told_as_missing_and_a_height_of_zero_is_not() {
    let (v, notes) = try_full(&[]).unwrap();
    assert!(v.iter().all(|o| o.id != "height"));
    near(get(&v, "drop"), 2452.82, 1e-5);
    assert!(notes.missed.iter().any(|m| m.id == "other" && m.why.contains("No height")));
    let (z, notes) = try_full(&[("dz", "0 m")]).unwrap();
    near(get(&z, "drop"), 2452.82, 1e-5);
    assert!(notes.missed.iter().all(|m| !(m.id == "other" && m.why.contains("No height"))));
}

#[test]
fn a_height_that_is_not_a_length_is_refused() {
    for bad in ["abc", "5 parsecs", "5 kg", "nan m"] {
        assert!(try_full(&[("dz", bad)]).is_err(), "{bad}");
    }
}
