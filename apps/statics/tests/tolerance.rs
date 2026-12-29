//! Row 46: `statics tolerance SIZES.csv`, a statistical stack. Worked a second way by a small Python script of plain `math` and `statistics`:
//!   Sizes (mm), gap = housing - shoulder - bearing - spacer: housing 30 +0.10/-0.10 normal sigma 0.03 mean 30.01; shoulder 12 +0.05/-0.05 normal
//!   sigma 0.015 (centred); bearing 17 +0/-0.12 normal sigma 0.03 mean 16.95; spacer 0.5 +0.02/-0.02 uniform (sigma 0.02 · 2 / sqrt(12) = 0.0115470054).
//!   Gap nominal 0.5. Worst case 29.9 - 12.05 - 17.0 - 0.52 = 0.33 to 30.1 - 11.95 - 16.88 - 0.48 = 0.79. RSS: middle 0.56 -/+ sqrt(0.1² + 0.05² + 0.06² + 0.02²) =
//!   0.4315476742 to 0.6884523258. Cpk: housing min(0.09, 0.09) / 0.09 = 1.0; shoulder 0.05 / 0.045 = 1.1111111; bearing (17 - 16.95) / 0.09 = 0.5555556 (the
//!   limits are 16.88 and 17.0; the mean is 0.07 from the lower one and 0.05 from the upper one).
//!   Statistical, mean gap 30.01 - 12 - 16.95 - 0.5 = 0.56, sigma of the gap sqrt(0.03² + 0.015² + 0.03² + 0.0115470054²) = 0.04645786621.
//!   Spacer made normal (sigma 0.007, centred): sigma 0.04554119015. Limits 0.47 to 0.65: yield Phi(1.976233) - Phi(-1.976233 ... ) = 0.9518715990,
//!   nearest limit 1.9762329379 sigma, Cpk of the gap 0.6587443. Limits 0.05 to 1: nearest limit 9.66158 sigma, yield 1.
//!   The stack with the uniform spacer and limits 0.47 to 0.65, simulated with python's own generator, 4 000 000 stacks: 0.94743 (standard error 0.00011).

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

const HEAD: &str = "name,nominal (mm),plus (mm),minus (mm),direction,distribution,sigma (mm),mean (mm)\n";

fn sizes(spacer: &str) -> String {
    format!("{HEAD}housing,30,0.10,0.10,adds,normal,0.03,30.01\nshoulder,12,0.05,0.05,subtracts,normal,0.015,\nbearing,17,0,0.12,subtracts,normal,0.03,16.95\n{spacer}\nend of the sizes\n")
}

fn uniform() -> String {
    sizes("spacer,0.5,0.02,0.02,subtracts,uniform,,")
}

fn normal() -> String {
    sizes("spacer,0.5,0.02,0.02,subtracts,normal,0.007,")
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    cmd_json(t, "tolerance", "s.csv", text, more)
}

#[test]
fn worst_case_rss_and_the_distribution_of_each_size() {
    let t = TempDir::new("tol-basic");
    let (c, j) = run(&t, &uniform(), &["--min", "0.05 mm", "--max", "1 mm"]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["gap_nominal"]), 0.5, 1e-12);
    near(num(&j["worst_case"]["smallest"]), 0.33, 1e-9);
    near(num(&j["worst_case"]["largest"]), 0.79, 1e-9);
    near(num(&j["rss"]["smallest"]), 0.431_547_674_213_349_4, 1e-9);
    near(num(&j["rss"]["largest"]), 0.688_452_325_786_655_2, 1e-9);
    assert_eq!(j["rss"]["judged"], false);
    near(num(&j["statistical"]["mean"]), 0.56, 1e-9);
    near(num(&j["statistical"]["sigma"]), 0.046_457_866_215_887_85, 1e-9);
    assert_eq!(j["statistical"]["all_normal"], false);
    let s = j["sizes"].as_array().unwrap();
    near(num(&s[0]["cpk"]), 1.0, 1e-9);
    near(num(&s[1]["cpk"]), 1.111_111_111_111_127, 1e-9);
    near(num(&s[2]["cpk"]), 0.555_555_555_555_563_5, 1e-9);
    assert!(s[3]["cpk"].is_null());
    near(num(&s[3]["sigma"]), 0.011_547_005_383_792_526, 1e-9);
    // The spacer's mean is the middle and is told so.
    assert_eq!(s[3]["mean_typed"], false);
    let (c, text, _) = cmd_run(&t, "tolerance", "s.csv", &uniform(), &["--min", "0.05 mm", "--max", "1 mm"]);
    assert_eq!(c, 0);
    assert!(text.contains("RSS (told, not judged): 0.4315 to 0.6885 mm") && text.contains("Worst case: smallest gap 0.33 mm, largest 0.79 mm"), "{text}");
}

#[test]
fn the_worst_case_is_held_to_the_limits_exactly() {
    let t = TempDir::new("tol-worst");
    // Exactly at the limits: pass. A hair inside the worst case: fail.
    let (c, j) = run(&t, &uniform(), &["--min", "0.33 mm", "--max", "0.79 mm"]);
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &uniform(), &["--min", "0.330001 mm", "--max", "0.79 mm"]);
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "smallest")["margin"]), -1e-6, 1e-3);
    let (c, j) = run(&t, &uniform(), &["--min", "0.33 mm", "--max", "0.789999 mm"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "largest")["result"], "FAIL");
    // One limit is enough, and a limit in other units is converted: 0.33 mm is 330 um.
    let (c, j) = run(&t, &uniform(), &["--max", "0.00079 m"]);
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &uniform(), &["--min", "330 um"]);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn cpk_of_each_normal_size_against_a_target() {
    let t = TempDir::new("tol-cpk");
    // 1.0 is met by the housing to the last digit, the bearing's 0.5556 is not, and the uniform spacer has no Cpk.
    let (c, j) = run(&t, &uniform(), &["--min", "0.05 mm", "--cpk-target", "1.0"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "Cpk of housing")["result"], "PASS");
    assert_eq!(check_of(&j, "Cpk of shoulder")["result"], "PASS");
    assert_eq!(check_of(&j, "Cpk of bearing")["result"], "FAIL");
    near(num(&check_of(&j, "Cpk of bearing")["margin"]), 0.555_555_555_555_563_5 - 1., 1e-9);
    assert_eq!(check_of(&j, "Cpk of spacer")["result"], "Not checked");
    // Just past the housing's Cpk fails it.
    let (c, j) = run(&t, &uniform(), &["--min", "0.05 mm", "--cpk-target", "1.0000001"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "Cpk of housing")["result"], "FAIL");
    // A lower target: the three normal sizes pass, the spacer is Not checked, so the answer is 5.
    let (c, j) = run(&t, &uniform(), &["--min", "0.05 mm", "--cpk-target", "0.5"]);
    assert_eq!(c, 5, "{j}");
    // All normal and a target that all reach: 0.
    let (c, j) = run(&t, &normal(), &["--min", "0.05 mm", "--cpk-target", "0.5"]);
    assert_eq!(c, 0, "{j}");
    // A normal size without a mean is centred; the Cpk of a centred size is its half range over 3 sigma: spacer 0.02 / 0.021 = 0.952381.
    let s = j["sizes"].as_array().unwrap();
    near(num(&s[3]["cpk"]), 0.952_380_952_380_952_4, 1e-9);
}

#[test]
fn yield_and_sigma_level_are_exact_when_every_size_is_normal() {
    let t = TempDir::new("tol-yield");
    // Limits 0.47 to 0.65 are inside the worst case (0.33 to 0.79): the worst case fails, which is why one looks at the statistics, so the exit code is 3
    // and the statistical checks are read by name.
    let lim = ["--min", "0.47 mm", "--max", "0.65 mm"];
    let go = |extra: &[&str]| run(&t, &normal(), &[&lim[..], extra].concat());
    let (c, j) = go(&["--yield-target", "95", "--sigma-target", "1.9"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "worst case, smallest")["result"], "FAIL");
    assert_eq!(check_of(&j, "yield")["result"], "PASS");
    assert_eq!(check_of(&j, "sigma")["result"], "PASS");
    near(num(&j["statistical"]["sigma"]), 0.045_541_190_146_942_8, 1e-9);
    near(num(&j["statistical"]["yield_exact"]), 0.951_871_599_006_618_9, 1e-9);
    near(num(&j["statistical"]["sigma_level"]), 1.976_232_937_909_715_7, 1e-9);
    near(num(&j["statistical"]["cpk_of_gap"]), 1.976_232_937_909_715_7 / 3., 1e-9);
    near(num(&check_of(&j, "yield")["margin"]), 95.187_159_900_661_89 - 95., 1e-6);
    near(num(&check_of(&j, "sigma")["margin"]), 1.976_232_937_909_715_7 - 1.9, 1e-6);
    let (_, j) = go(&["--yield-target", "96"]);
    assert_eq!(check_of(&j, "yield")["result"], "FAIL");
    let (_, j) = go(&["--sigma-target", "2.0"]);
    assert_eq!(check_of(&j, "sigma")["result"], "FAIL");
    // Wide limits: the worst case holds, the yield is 100 percent, the sigma level above 9.
    let (c, j) = run(&t, &normal(), &["--min", "0.05 mm", "--max", "1 mm", "--yield-target", "100", "--sigma-target", "9"]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["statistical"]["sigma_level"]), 9.661_583_252_003_243, 1e-6);
}

#[test]
fn a_size_that_is_not_normal_needs_a_simulation_for_the_yield_and_has_no_sigma_level() {
    let t = TempDir::new("tol-nonnormal");
    let lim = ["--min", "0.05 mm", "--max", "1 mm"];
    let go = |extra: &[&str]| run(&t, &uniform(), &[&lim[..], extra].concat());
    let (c, j) = go(&["--yield-target", "90"]);
    assert_eq!(c, 5, "{j}");
    assert!(check_of(&j, "yield")["detail"].as_str().unwrap().contains("--simulate"), "{j}");
    let (c, j) = go(&["--sigma-target", "2"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(check_of(&j, "sigma")["result"], "Not checked");
    assert!(j["statistical"]["sigma_level"].is_null() && j["statistical"]["yield_exact"].is_null());
}

#[test]
fn a_simulation_has_a_fixed_printed_seed_and_its_sampling_error_is_in_the_verdict() {
    let t = TempDir::new("tol-sim");
    // Limits inside the worst case again: the exit code is 3 from the worst case, the yield check is read by name.
    let lim = ["--min", "0.47 mm", "--max", "0.65 mm", "--simulate", "1000000"];
    let go = |extra: &[&str]| run(&t, &uniform(), &[&lim[..], extra].concat());
    let (c, j) = go(&["--yield-target", "94"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "yield")["result"], "PASS");
    assert_eq!(j["simulation"]["seed"], 1);
    assert_eq!(j["simulation"]["stacks"], 1_000_000);
    // Python's own generator, 4 000 000 stacks: 0.94743 with a standard error of 0.00011; this run has one of 0.00022.
    let p = num(&j["simulation"]["yield"]);
    assert!((p - 0.947_433).abs() < 0.001, "{p}");
    let (lo, hi) = (num(&j["simulation"]["interval_95_low"]), num(&j["simulation"]["interval_95_high"]));
    assert!(lo < p && p < hi && hi - lo > 0.0005 && hi - lo < 0.001, "{lo} {p} {hi}");
    // The margin of a pass is from the lower end of the interval.
    near(num(&check_of(&j, "yield")["margin"]), lo * 100. - 94., 1e-9);
    // The same seed gives the same run, another seed another.
    let (_, again) = go(&["--yield-target", "94"]);
    assert_eq!(again["simulation"]["inside"], j["simulation"]["inside"]);
    let (_, other) = go(&["--seed", "7", "--yield-target", "94"]);
    assert_eq!(other["simulation"]["seed"], 7);
    assert_ne!(other["simulation"]["inside"], j["simulation"]["inside"]);
    let (_, text, _) = cmd_run(&t, "tolerance", "s.csv", &uniform(), &[&lim[..], &["--seed", "7"]].concat());
    assert!(text.contains("Simulation: 1000000 stacks, seed 7: yield 94."), "{text}");
    // The whole interval below the target: fail. The target inside the interval: Not checked, whatever the estimate says.
    let (_, j) = go(&["--yield-target", "96"]);
    assert_eq!(check_of(&j, "yield")["result"], "FAIL");
    assert!(num(&check_of(&j, "yield")["margin"]) < 0.);
    let (_, j) = go(&["--yield-target", "94.74"]);
    assert_eq!(check_of(&j, "yield")["result"], "Not checked");
    assert!(check_of(&j, "yield")["detail"].as_str().unwrap().contains("sampling error"), "{j}");
    // When every size is normal the exact value decides and the run is told beside it.
    let (_, j) = run(&t, &normal(), &[&lim[..], &["--yield-target", "95"]].concat());
    assert_eq!(check_of(&j, "yield")["result"], "PASS");
    assert!(check_of(&j, "yield")["detail"].as_str().unwrap().contains("exact"), "{j}");
    assert!((num(&j["simulation"]["yield"]) - 0.951_872).abs() < 0.001, "{j}");
}

#[test]
fn triangular_and_fixed_sizes() {
    let t = TempDir::new("tol-tri");
    // Triangular spacer: sigma 0.04 / sqrt(24) = 0.0081649658; fixed gasket 0.3 with no spread.
    let text = format!("{HEAD}housing,30,0.10,0.10,adds,normal,0.03,30.01\nshoulder,12,0.05,0.05,subtracts,normal,0.015,\nspacer,0.5,0.02,0.02,subtracts,triangular,,\ngasket,0.3,0,0,subtracts,fixed,,\nend of the sizes\n");
    let (c, j) = run(&t, &text, &["--min", "0.05 mm", "--max", "30 mm"]);
    assert_eq!(c, 0, "{j}");
    let s = j["sizes"].as_array().unwrap();
    near(num(&s[2]["sigma"]), 0.040 / 24f64.sqrt(), 1e-9);
    assert_eq!(s[3]["sigma"], 0.0);
    // The gap: mean 30.01 - 12 - 0.5 - 0.3 = 17.21, sigma sqrt(0.03² + 0.015² + 0.0081649658²).
    near(num(&j["statistical"]["mean"]), 17.21, 1e-9);
    near(num(&j["statistical"]["sigma"]), (0.03f64.powi(2) + 0.015f64.powi(2) + 0.040f64.powi(2) / 24.).sqrt(), 1e-9);
    // Only fixed sizes: no spread, and the sigma level is Not checked.
    let only = format!("{HEAD}a,10,0,0,adds,fixed,,\nb,4,0,0,subtracts,fixed,,\nend of the sizes\n");
    let (c, j) = run(&t, &only, &["--min", "5 mm", "--max", "7 mm", "--yield-target", "100", "--sigma-target", "3"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(check_of(&j, "yield")["result"], "PASS");
    assert_eq!(check_of(&j, "sigma")["result"], "Not checked");
}

/// Housings of 30 mm +/- 0.1 mm that are made at 29.5 mm: the gap is 29.5 - 12 - 16.95 - 0.5 = 0.05 mm in the mean and not 0.33 mm at the
/// least, as the limits say.
#[test]
fn a_mean_outside_the_limits_of_its_size_leaves_no_worst_case() {
    let t = TempDir::new("tol-mean");
    let lim = ["--min", "0.05 mm", "--max", "1 mm"];
    let (c, j) = run(&t, &normal().replace("30.01", "29.5"), &lim);
    assert_eq!(c, 5, "{j}");
    let least = check_of(&j, "smallest gap");
    assert_eq!(least["result"], "Not checked");
    assert!(least.to_string().contains("housing"), "{least}");
    // A mean inside its limits, and one on the limit, are judged as before. What fails still fails.
    assert_eq!(run(&t, &normal(), &lim).0, 0);
    assert_eq!(run(&t, &normal().replace("30.01", "30.1"), &lim).0, 0);
    assert_eq!(run(&t, &normal().replace("30.01", "29.5"), &["--min", "0.4 mm"]).0, 3);
}

/// Made at 30.01 the stack holds 0.47 to 0.65 mm in 95.2 percent. A target of 0.9973 is 99.73 percent written as a share, and not one percent.
#[test]
fn a_yield_target_written_as_a_share_is_refused() {
    let t = TempDir::new("tol-share");
    refused(&t, "tolerance", &normal(), &["--min", "0.47 mm", "--max", "0.65 mm", "--yield-target", "0.9973"], &["percent"]);
    let (_, j) = run(&t, &normal(), &["--min", "0.47 mm", "--max", "0.65 mm", "--yield-target", "99.73"]);
    assert_eq!(check_of(&j, "yield")["result"], "FAIL");
}

#[test]
fn units_may_come_from_the_option_and_are_never_guessed() {
    let t = TempDir::new("tol-units");
    let plain = "name,nominal,plus,minus,direction,distribution,sigma,mean\nhousing,30,0.10,0.10,adds,normal,0.03,30.01\nshoulder,12,0.05,0.05,subtracts,normal,0.015,\nend of the sizes\n";
    let (c, j) = run(&t, plain, &["--unit", "mm", "--min", "17 mm"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["unit"], "mm");
    near(num(&j["gap_nominal"]), 18., 1e-12);
    // The same sizes in inches are converted: 1 in = 25.4 mm.
    let inch = "name,nominal (in),plus (in),minus (in),direction,distribution,sigma (in)\nA,2,0.01,0.01,adds,normal,0.003\nend of the sizes\n";
    let (c, j) = run(&t, inch, &["--min", "50 mm"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["unit"], "in");
    near(num(&j["worst_case"]["smallest"]), 1.99, 1e-9);
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("tol-bad");
    let lim = ["--min", "0.05 mm"];
    let one = |row: &str| format!("{HEAD}{row}\nend of the sizes\n");
    let go = |text: &str, words: &[&str]| refused(&t, "tolerance", text, &lim, words);
    go("", &["empty"]);
    go(&format!("{HEAD}a,10,0.1,0.1,adds,normal,0.03,\n"), &["cut"]);
    go(&format!("{HEAD}end of the sizes\n"), &["no row"]);
    go(&one("a,10,,0.1,adds,normal,0.03,"), &["line 2", "plus", "blank"]);
    go(&one("a,10,0.1,,adds,normal,0.03,"), &["line 2", "minus", "blank"]);
    go(&one("a,ten,0.1,0.1,adds,normal,0.03,"), &["line 2", "not a number"]);
    go(&one("a,10,NaN,0.1,adds,normal,0.03,"), &["line 2", "not a number"]);
    go(&one("a,10,-0.1,0.1,adds,normal,0.03,"), &["line 2", "0 or more"]);
    go(&one("a,10,0.1,0.1,sideways,normal,0.03,"), &["line 2", "direction"]);
    go(&one("a,10,0.1,0.1,adds,bell,0.03,"), &["line 2", "distribution"]);
    go(&one("a,10,0.1,0.1,adds,normal,,"), &["line 2", "sigma", "blank"]);
    go(&one("a,10,0.1,0.1,adds,normal,0,"), &["line 2", "sigma", "more than 0"]);
    go(&one("a,10,0.1,0.1,adds,uniform,0.03,"), &["line 2", "not normal"]);
    go(&one("a,10,0.1,0.1,adds,fixed,,"), &["line 2", "fixed"]);
    go(&one("a,10,0,0,adds,normal,0.03,"), &["line 2", "fixed"]);
    go(&format!("{HEAD}a,10,0.1,0.1,adds,normal,0.03,\nA,5,0.1,0.1,adds,normal,0.03,\nend of the sizes\n"), &["line 3", "twice"]);
    go("name,nominal (mm),plus (mm)\na,10,0.1\nend of the sizes\n", &["minus", "missing"]);
    go("name,nominal,plus,minus,direction,distribution,sigma\na,10,0.1,0.1,adds,normal,0.03\nend of the sizes\n", &["unit", "not said"]);
    go("name;nominal (mm);plus (mm);minus (mm);direction;distribution;sigma (mm)\na;10;0,1;0.1;adds;normal;0.03\nend of the sizes\n", &["line 2", "comma"]);
    // The options.
    let ok = one("a,10,0.1,0.1,adds,normal,0.03,");
    refused(&t, "tolerance", &ok, &[], &["no limit"]);
    refused(&t, "tolerance", &ok, &["--min", "0.05"], &["no unit"]);
    refused(&t, "tolerance", &ok, &["--min", "2 mm", "--max", "1 mm"], &["above"]);
    refused(&t, "tolerance", &ok, &["--min", "1 kg"], &["length"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--yield-target", "101"], &["percent"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--cpk-target", "0"], &["more than 0"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--simulate", "10"], &["whole number"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--seed", "3"], &["--simulate"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--simulate", "5000", "--seed", "x"], &["whole number"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--colour", "x"], &["not known"]);
    refused(&t, "tolerance", &ok, &["--min", "1 mm", "--unit", "mm"], &["unit in its heading"]);
}

/// A stack that is exactly line to line: 20.1 − 17.55 − 2.55 = 0.000 mm, which passes a smallest gap of 0. The same sum in
/// doubles is −3.5e-15 mm. With the housing 0.001 mm longer the gap is 0.001 mm exactly.
#[test]
fn a_stack_that_is_line_to_line_passes_a_smallest_gap_of_zero() {
    let t = TempDir::new("tol-line");
    let file = |housing: &str| format!("name,nominal (mm),plus (mm),minus (mm),direction,distribution\nhousing,{housing},0.1,0.1,adds,uniform\na,17.5,0.05,0.05,subtracts,uniform\nb,2.5,0.05,0.05,subtracts,uniform\nend of the sizes\n");
    let (c, j) = run(&t, &file("20.2"), &["--min", "0 mm"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(check_of(&j, "smallest")["result"], "PASS", "{j}");
    assert_eq!(num(&j["worst_case"]["smallest"]), 0., "{j}");
    let (_, text, _) = cmd_run(&t, "tolerance", "s.csv", &file("20.2"), &["--min", "0 mm"]);
    assert!(text.contains("Worst case: smallest gap 0 mm,"), "{text}");
    // A gap of 0 is short of the least bit more.
    let (c, j) = run(&t, &file("20.2"), &["--min", "0.000001 mm"]);
    assert_eq!(c, 3, "{j}");
    let (c, j) = run(&t, &file("20.201"), &["--min", "0.001 mm"]);
    assert_eq!(c, 0, "{j}");
}

/// Fixed sizes that are line to line: every stack has a gap of 0, so the yield against a smallest gap of 0 is all of them.
#[test]
fn a_fixed_stack_that_is_line_to_line_yields_all_of_them_against_zero() {
    let t = TempDir::new("tol-line-yield");
    let file = "name,nominal (mm),plus (mm),minus (mm),direction,distribution\nhousing,40.3,0,0,adds,fixed\na,37.8,0,0,subtracts,fixed\nb,2.5,0,0,subtracts,fixed\nend of the sizes\n";
    let (c, j) = run(&t, file, &["--min", "0 mm", "--yield-target", "99", "--simulate", "1000"]);
    assert_eq!(c, 0, "{j}");
}

/// One fixed size that is at its limit: every stack holds it, whatever the rounding of the sum.
#[test]
fn a_fixed_gap_at_its_limit_yields_all() {
    let t = TempDir::new("tol-at-limit");
    let file = "name,nominal (mm),plus (mm),minus (mm),direction,distribution\nhousing,0.017,0,0,adds,fixed\nend of the sizes\n";
    let (c, j) = run(&t, file, &["--min", "0.017 mm", "--yield-target", "99", "--simulate", "1000"]);
    assert_eq!(c, 0, "{j}");
}

/// Which size contributes most. By hand: half ranges 0.1, 0.05, 0.06 and 0.02 are 0.23 in all. The variances are 0.03², 0.015², 0.03² and, for the
/// uniform spacer, 0.04² / 12: 2.158333e-3 in all. So the housing has 43.48 % of the worst case and 41.70 % of the variance, and the bearing
/// 26.09 % and the same 41.70 %. By its tolerance alone the housing would have 0.01 / 0.0165 = 60.61 %.
#[test]
fn the_size_that_contributes_most_comes_first() {
    let t = TempDir::new("tol-shares");
    let args = ["--min", "0.05 mm", "--max", "1 mm"];
    let (_, j) = run(&t, &uniform(), &args);
    let c = j["contributors"].as_array().unwrap();
    assert_eq!(c.iter().map(|c| c["name"].as_str().unwrap()).collect::<Vec<_>>(), ["housing", "bearing", "shoulder", "spacer"]);
    for (n, worst, variance) in [(0, 0.434_783, 0.416_988), (1, 0.260_870, 0.416_988), (2, 0.217_391, 0.104_247), (3, 0.086_957, 0.061_776)] {
        near(num(&c[n]["worst_case_share"]), worst, 1e-5);
        near(num(&c[n]["variance_share"]), variance, 1e-5);
    }
    assert_eq!(j["variance_share_from"], "sigma");
    // Without a distribution the variance goes by the tolerances.
    let (_, j) = run(&t, "name,nominal (mm),plus (mm),minus (mm),direction\nhousing,30,0.10,0.10,adds\nshoulder,12,0.05,0.05,subtracts\nbearing,17,0,0.12,subtracts\nspacer,0.5,0.02,0.02,subtracts\nend of the sizes\n", &args);
    near(num(&j["contributors"][0]["variance_share"]), 0.01 / 0.0165, 1e-9);
    assert_eq!(j["variance_share_from"], "half_range");
    let (_, text, _) = cmd_run(&t, "tolerance", "s.csv", &uniform(), &args);
    assert!(text.contains("  housing: 43.5 % of the worst case, 41.7 % of the variance\n"), "{text}");
}
