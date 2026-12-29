//! Review: the von Mises stress of a hollow shaft is largest at its bore, not at its outside (Lame, Shigley ch. 3,
//! thick-walled cylinder under outside pressure p: at r_i, sigma_t = -2 p r^2 / (r^2 - r_i^2), sigma_r = 0).
//! d = 50, d_i = 30, D = 100, delta = 0.05 mm, steel: p = 720/13 MPa, bore sigma_v = 3.125 p = 173.08 MPa > hub 129.23 MPa.

use statics::sums::{run, start, Field, SUMS};

fn get(given: &[(&str, &str)], id: &str) -> f64 {
    let s = SUMS.iter().find(|s| s.id == "press").unwrap();
    let g = |f: &str| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    run(s, &g).unwrap().iter().find(|o| o.id == id).unwrap().value
}

#[test]
fn a_hollow_shaft_is_checked_at_its_bore() {
    let given = [("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.05"), ("di", "30"), ("material", "3")];
    let p = 720. / 13.;
    let bore = 2. * p * 2500. / (2500. - 900.);
    let shaft = get(&given, "shaft") / 1e6;
    assert!((shaft - bore).abs() < 1e-6, "shaft von Mises {shaft} MPa, at the bore it is {bore} MPa");
    let n = get(&given, "yield");
    // S235 has 225 MPa in the hub wall of 25 mm.
    assert!((n - 225. / bore).abs() < 1e-9, "yield factor {n}, should be {}", 225. / bore);
}
