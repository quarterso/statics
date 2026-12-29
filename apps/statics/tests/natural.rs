//! Row 203: `statics natural FILE.natural`, natural frequencies of a beam, a plate and a mass on a spring. Worked a second way by a small Python script
//! that finds the roots of the TEXTBOOK equations (cos l cosh l + 1 = 0, cos l cosh l - 1 = 0, sin l cosh l - cos l sinh l = 0) by stepping and bisection, where
//! the program uses scaled forms of them:
//!   lambda, cantilever 1.87510407, 4.69409113, 7.85475744; fixed-fixed 4.73004074, 7.85320462, 10.99560784; fixed-pinned 3.92660231, 7.06858275, 10.21017612.
//!   Beam: E 70 GPa, I 6.667e-9 m4, rho 2700, A 2e-4 m2 (mu 0.54 kg/m), L 0.40 m: sqrt(E I / mu) / (2 pi L^2) = 29.2418; f = lambda^2 times that:
//!     cantilever 102.817791004, 644.348097365, 1804.19333042 Hz; simply supported 288.613912371, 1154.45564948, 2597.52521134;
//!     fixed-fixed 654.255346399, 1803.48005569, 3535.54200229; fixed-pinned 450.870013975, 1461.10763167, 3048.48444865.
//!   Plate 0.30 m by 0.20 m by 2 mm, E 70 GPa, nu 0.33, rho 2700 (D = 52.36973 N m): (1,1) 176.646085275, (2,1) 339.704010145, (1,2) 543.526416232, (3,1) 611.467218260.
//!   Spring: 2 kg on 50 000 N/m: 25.1646060522 Hz; with a spring of 0.3 kg (one third counted): 24.5581408821 Hz.

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

fn beam(supports: &str, extra: &str) -> String {
    format!("Statics natural 1\ntitle = invented bracket\ntype = beam\nsupports = {supports}\nlength = 0.40 m\nmodulus = 70 GPa\nsecond moment = 6.667e-9 m4\ndensity = 2700 kg/m3\narea = 2.0e-4 m2\ndepth = 20 mm\n{extra}end of the natural\n")
}

fn plate(extra: &str) -> String {
    format!("Statics natural 1\ntype = plate\nedges = simply supported\nlength = 0.30 m\nwidth = 0.20 m\nthickness = 2 mm\nmodulus = 70 GPa\npoisson ratio = 0.33\ndensity = 2700 kg/m3\n{extra}end of the natural\n")
}

fn spring(extra: &str) -> String {
    format!("Statics natural 1\ntype = spring\nmass = 2 kg\nstiffness = 50000 N/m\n{extra}end of the natural\n")
}

fn run(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    cmd_json(t, "natural", "n.natural", text, &[])
}

fn hz(j: &serde_json::Value, k: usize) -> f64 {
    num(&j["modes"][k]["frequency_hz"])
}

#[test]
fn a_beam_by_its_supports_and_its_modes() {
    let t = TempDir::new("nat-beam");
    for (supports, want) in [
        ("cantilever", [102.817_791_003_530_02, 644.348_097_365_167_9, 1804.193_330_416_988_8]),
        ("simply supported", [288.613_912_371_206_14, 1154.455_649_484_824_6, 2597.525_211_340_855_5]),
        ("fixed-fixed", [654.255_346_349_042_5, 1803.480_055_687_158, 3535.542_002_216_648_6]),
        ("fixed-pinned", [450.870_013_921_789_5, 1461.107_631_679_11, 3048.484_448_612_450_3]),
    ] {
        let (_, j) = run(&t, &beam(supports, "modes = 3\n"));
        for k in 0..3 {
            near(hz(&j, k), want[k], 1e-8);
        }
        // The half wavelength of the third mode is 6.7 depths: the theory is not trusted there.
        assert_eq!(j["modes"][0]["theory_holds"], true, "{supports}");
        assert_eq!(j["modes"][1]["theory_holds"], true, "{supports}");
        assert_eq!(j["modes"][2]["theory_holds"], false, "{supports}");
        assert!(j["modes"][2]["not_checked"].as_str().unwrap().contains("10 times the depth"), "{j}");
    }
    // Only the first mode when `modes` is not given, and it is said so.
    let (c, j) = run(&t, &beam("cantilever", "above = 100 Hz\n"));
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["modes"].as_array().unwrap().len(), 1);
    assert!(j["notes"][1].as_str().unwrap().contains("Modes worked out: 1"), "{j}");
}

#[test]
fn above_and_below_judge_the_lowest_mode_and_the_edge_passes() {
    let t = TempDir::new("nat-limits");
    let f1 = 102.817_791_003_530_02;
    let (c, j) = run(&t, &beam("cantilever", "above = 100 Hz\nbelow = 110 Hz\n"));
    assert_eq!(c, 0, "{j}");
    near(num(&check_of(&j, "above")["margin"]), f1 - 100., 1e-8);
    near(num(&check_of(&j, "below")["margin"]), 110. - f1, 1e-8);
    let (c, j) = run(&t, &beam("cantilever", "above = 105 Hz\n"));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "above")["margin"]), f1 - 105., 1e-8);
    // The limit equal to the program's own number passes; a hair above it fails.
    let own = hz(&j, 0);
    let (c, j) = run(&t, &beam("cantilever", &format!("above = {own:?} Hz\n")));
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &beam("cantilever", &format!("above = {:?} Hz\n", own * 1.000_001)));
    assert_eq!(c, 3, "{j}");
    let (c, j) = run(&t, &beam("cantilever", &format!("below = {:?} Hz\n", own * 0.999_999)));
    assert_eq!(c, 3, "{j}");
    // Without any limit nothing is judged and the answer is 5.
    let (c, j) = run(&t, &beam("cantilever", ""));
    assert_eq!(c, 5, "{j}");
    assert!(check_of(&j, "limit")["detail"].as_str().unwrap().contains("no limit was typed"), "{j}");
}

#[test]
fn keeping_away_from_a_forcing_frequency_by_a_percent() {
    let t = TempDir::new("nat-forcing");
    let (_, base) = run(&t, &beam("cantilever", "above = 1 Hz\n"));
    let f1 = hz(&base, 0);
    // 100 Hz forcing, 20 percent: the band is 80 to 120 Hz and the mode is at 102.8 inside it.
    let (c, j) = run(&t, &beam("cantilever", "forcing frequency = 100 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "forcing")["margin"]), (f1 - 120.).max(80. - f1), 1e-8);
    // 50 Hz: the mode is far above the band 40 to 60 Hz.
    let (c, j) = run(&t, &beam("cantilever", "forcing frequency = 50 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 0, "{j}");
    near(num(&check_of(&j, "forcing")["margin"]), f1 - 60., 1e-8);
    // 3000 rpm is 50 Hz. Two forcing frequencies: the one that fails decides.
    let (c, j) = run(&t, &beam("cantilever", "forcing frequency = 3000 rpm\nforcing frequency = 100 Hz\nseparation = 20 %\n"));
    assert_eq!(c, 3, "{j}");
    let all = j["checks"].as_array().unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0]["result"], "PASS");
    assert_eq!(all[1]["result"], "FAIL");
    // The mode exactly at the edge of the band (forcing = f1 / 1.2 puts f1 at the upper edge) passes; a forcing frequency 0.1 percent higher fails.
    let (c, j) = run(&t, &beam("cantilever", &format!("forcing frequency = {:?} Hz\nseparation = 20 percent\n", f1 / 1.2)));
    assert_eq!(c, 0, "{j}");
    assert!(num(&check_of(&j, "forcing")["margin"]) < 1e-9);
    let (c, j) = run(&t, &beam("cantilever", &format!("forcing frequency = {:?} Hz\nseparation = 20 percent\n", f1 / 1.2 * 1.001)));
    assert_eq!(c, 3, "{j}");
    // Below the band, too: forcing at 1.2 f1 puts f1 at the lower edge.
    let (c, _) = run(&t, &beam("cantilever", &format!("forcing frequency = {:?} Hz\nseparation = 20 percent\n", f1 / 0.8)));
    assert_eq!(c, 0);
    let (c, _) = run(&t, &beam("cantilever", &format!("forcing frequency = {:?} Hz\nseparation = 20 percent\n", f1 / 0.8 * 0.999)));
    assert_eq!(c, 3);
    // All counted modes are judged: mode 2 of the cantilever (644 Hz) against a forcing at 650 Hz fails; mode 3 is Not checked (theory), so the answer is 3.
    let (c, j) = run(&t, &beam("cantilever", "modes = 3\nforcing frequency = 650 Hz\nseparation = 10 percent\n"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "mode 2")["result"], "FAIL");
    assert_eq!(check_of(&j, "mode 3")["result"], "Not checked");
    let (c, j) = run(&t, &beam("cantilever", "modes = 3\nforcing frequency = 400 Hz\nseparation = 10 percent\n"));
    assert_eq!(c, 5, "{j}");
}

#[test]
fn a_thin_plate_simply_supported() {
    let t = TempDir::new("nat-plate");
    let (c, j) = run(&t, &plate("modes = 4\nabove = 100 Hz\n"));
    assert_eq!(c, 0, "{j}");
    for (k, (name, f)) in [("mode (1, 1)", 176.646_085_275_351_9), ("mode (2, 1)", 339.704_010_144_909), ("mode (1, 2)", 543.526_416_231_854_3), ("mode (3, 1)", 611.467_218_260_836)].iter().enumerate() {
        assert_eq!(j["modes"][k]["mode"], *name);
        near(hz(&j, k), *f, 1e-9);
    }
    // A thick plate: 25 mm on a 0.2 m width, the half wavelength is 8 thicknesses: Not checked.
    let thick = plate("above = 100 Hz\n").replace("thickness = 2 mm", "thickness = 25 mm");
    let (c, j) = run(&t, &thick);
    assert_eq!(c, 5, "{j}");
    assert!(check_of(&j, "above")["detail"].as_str().unwrap().contains("10 times the thickness"), "{j}");
}

#[test]
fn a_mass_on_a_spring_with_a_third_of_the_spring() {
    let t = TempDir::new("nat-spring");
    let (c, j) = run(&t, &spring("above = 25 Hz\n"));
    assert_eq!(c, 0, "{j}");
    near(hz(&j, 0), 25.164_606_052_241_24, 1e-12);
    let (c, j) = run(&t, &spring("spring mass = 0.3 kg\nabove = 25 Hz\n"));
    assert_eq!(c, 3, "{j}");
    near(hz(&j, 0), 24.558_140_882_105_5, 1e-9);
    // A spring heavier than the mass: worked out, told, Not checked.
    let (c, j) = run(&t, &spring("spring mass = 2.5 kg\nabove = 1 Hz\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["modes"][0]["theory_holds"], false);
    let (_, text, _) = cmd_run(&t, "natural", "n.natural", &spring("above = 25 Hz\n"), &[]);
    assert!(text.contains("mode 1: 25.16 Hz") && text.contains("[PASS] lowest mode above"), "{text}");
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("nat-bad");
    let go = |text: &str, words: &[&str]| refused(&t, "natural", text, &[], words);
    go("", &["empty"]);
    go("Statics natural 1\ntype = spring\nmass = 2 kg\nstiffness = 50000 N/m\n", &["cut"]);
    go("Statics natural 9\nend of the natural\n", &["not a natural"]);
    go("Statics natural 1\nend of the natural\n", &["type", "missing"]);
    go(&spring("").replace("spring", "bridge"), &["line 2", "not known"]);
    go(&spring("").replace("mass = 2 kg", "mass = 2"), &["no unit"]);
    go(&spring("").replace("mass = 2 kg", "mass = 2 m"), &["mass"]);
    go(&spring("").replace("mass = 2 kg", "mass = 0 kg"), &["more than 0"]);
    go(&spring("").replace("mass = 2 kg", "mass = -2 kg"), &["more than 0"]);
    go(&spring("").replace("mass = 2 kg", "mass = NaN kg"), &["mass"]);
    go(&spring("").replace("50000 N/m", "50,5 N/m"), &["comma"]);
    go(&spring("").replace("stiffness = 50000 N/m\n", ""), &["stiffness", "missing"]);
    go(&spring("mass = 3 kg\n"), &["twice"]);
    go(&spring("colour = red\n"), &["colour", "not known"]);
    go(&spring("modes = 2\n"), &["modes", "1 to 1"]);
    go(&spring("above = 30 Hz\nbelow = 20 Hz\n"), &["higher"]);
    go(&spring("above = 30\n"), &["no unit"]);
    go(&spring("forcing frequency = 30 Hz\n"), &["separation", "missing"]);
    go(&spring("separation = 20 percent\n"), &["no \"forcing frequency\""]);
    go(&spring("forcing frequency = 30 Hz\nseparation = 20\n"), &["percent"]);
    go(&spring("forcing frequency = 30 Hz\nseparation = 120 percent\n"), &["above 0 and below 100"]);
    go(&spring("forcing frequency = 30 kg\nseparation = 20 percent\n"), &["forcing frequency"]);
    go(&beam("fixed-free-ish", ""), &["supports", "not known"]);
    go(&beam("cantilever", "modes = 0\n"), &["modes"]);
    go(&beam("cantilever", "modes = 2.5\n"), &["modes"]);
    go(&beam("cantilever", "modes = 11\n"), &["1 to 10"]);
    go(&beam("cantilever", "").replace("depth = 20 mm\n", ""), &["depth", "missing"]);
    go(&beam("cantilever", "").replace("area = 2.0e-4 m2", "area = 2.0e-4 m"), &["area"]);
    go(&beam("cantilever", "").replace("second moment = 6.667e-9 m4", "second moment = 6.667e-9 m2"), &["second moment"]);
    go(&plate("").replace("simply supported", "clamped"), &["Only simply supported"]);
    go(&plate("").replace("poisson ratio = 0.33", "poisson ratio = 0.6"), &["Poisson"]);
    go(&plate("").replace("poisson ratio = 0.33\n", ""), &["poisson ratio", "missing"]);
    go(&plate("modes = 21\n"), &["1 to 20"]);
}

/// 640 Hz lies on the second mode (644.3 Hz). With one mode counted that must not pass, and it is said what to do.
#[test]
fn a_forcing_frequency_above_the_counted_modes_is_not_passed() {
    let t = TempDir::new("nat-beyond");
    let (c, j) = run(&t, &beam("cantilever", "forcing frequency = 640 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 5, "{j}");
    let open = check_of(&j, "modes above mode 1");
    assert_eq!(open["result"], "Not checked");
    assert!(open.to_string().contains("644.3") && open.to_string().contains("modes = "), "{j}");
    let (c, j) = run(&t, &beam("cantilever", "modes = 2\nforcing frequency = 640 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 3, "{j}");
    // The band ends under the next mode: nothing is left open. A mass on a spring has no other mode.
    let (c, j) = run(&t, &beam("cantilever", "forcing frequency = 500 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &spring("forcing frequency = 1000 Hz\nseparation = 20 percent\n"));
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &plate("forcing frequency = 340 Hz\nseparation = 5 percent\n"));
    assert_eq!(c, 5, "{j}");
}
