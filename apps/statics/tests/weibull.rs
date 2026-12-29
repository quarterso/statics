//! Row 137: `statics weibull DATA.csv`, a Weibull fit with suspended items. Worked a second way by a small Python script of plain `math` and `statistics`
//! (no numpy): the shape by bisection on the likelihood equation, and the covariance by the inverse of the NUMERICAL second derivatives (central differences of
//! the log-likelihood itself, steps of 1e-4), not by the closed form that the program uses.
//!   Failures at 120, 190, 245, 310, 360, 430, 520 h and suspended at 300, 450, 500, 600, 600 h (r = 7, n = 12):
//!     beta 1.97944069770, eta 542.533813347, B10 174.056527743, log-likelihood -50.7972158262;
//!     90 percent bounds: beta 1.15594866 to 3.38958433, eta 392.194497 to 750.502469, B10 94.0045675 to 322.278754.
//!   The same data with the suspended items left out (complete data, r = 7): beta 2.65714383428, eta 350.683524900, B10 150.350923944;
//!     bounds beta 1.61258263 to 4.37832655, eta 274.046681 to 448.751775, B10 86.5044621 to 261.320628.
//!   95 percent bounds and B1 of the first set: B1 53.1058057293, bounds 12.5601152 to 224.538275, beta 1.04276446 to 3.75749809.
//! The bounds of the program and the numerical ones agree to 1e-4 (the central differences are good to about 1e-6).

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

fn data(failed: &[f64], suspended: &[f64]) -> String {
    let mut s = String::from("time (h),status\n");
    failed.iter().for_each(|t| s += &format!("{t},failed\n"));
    suspended.iter().for_each(|t| s += &format!("{t},suspended\n"));
    s + "end of the data\n"
}

const F: [f64; 7] = [120., 190., 245., 310., 360., 430., 520.];
const S: [f64; 5] = [300., 450., 500., 600., 600.];

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    cmd_json(t, "weibull", "d.csv", text, more)
}

#[test]
fn shape_scale_b10_and_the_bounds_with_suspended_items() {
    let t = TempDir::new("wb-basic");
    let (c, j) = run(&t, &data(&F, &S), &[]);
    assert_eq!(c, 0, "{j}");
    let f = &j["fit"];
    near(num(&f["shape"]), 1.979_440_697_695_756, 1e-9);
    near(num(&f["scale"]), 542.533_813_347_310_3, 1e-9);
    near(num(&f["life"]), 174.056_527_743_238_3, 1e-9);
    near(num(&f["log_likelihood"]), -50.797_215_826_208_62, 1e-9);
    near(num(&f["shape_lower"]), 1.155_948_663_359_019, 1e-4);
    near(num(&f["shape_upper"]), 3.389_584_330_076_276, 1e-4);
    near(num(&f["scale_lower"]), 392.194_497_255_808_6, 1e-4);
    near(num(&f["scale_upper"]), 750.502_469_214_588_6, 1e-4);
    near(num(&f["life_lower"]), 94.004_567_515_337_14, 1e-4);
    near(num(&f["life_upper"]), 322.278_753_583_858_8, 1e-4);
    assert_eq!((j["items"].as_u64(), j["failures"].as_u64(), j["suspended"].as_u64()), (Some(12), Some(7), Some(5)));
    assert_eq!(j["unit"], "h");
    // The lower bound of the shape is above 1: wear-out, told in words.
    assert!(f["shape_reading"].as_str().unwrap().contains("wear-out"), "{f}");
    let (c, text, _) = cmd_run(&t, "weibull", "d.csv", &data(&F, &S), &[]);
    assert_eq!(c, 0);
    assert!(text.contains("Shape (beta) 1.979") && text.contains("B10 life: 174.1 h") && text.contains("7 failures and 5 suspended"), "{text}");
}

#[test]
fn the_suspended_items_matter() {
    let t = TempDir::new("wb-susp");
    let (c, j) = run(&t, &data(&F, &[]), &[]);
    assert_eq!(c, 0, "{j}");
    let f = &j["fit"];
    near(num(&f["shape"]), 2.657_143_834_278_415, 1e-9);
    near(num(&f["scale"]), 350.683_524_900_468_4, 1e-9);
    near(num(&f["life"]), 150.350_923_943_822_75, 1e-9);
    near(num(&f["shape_lower"]), 1.612_582_634_059_074, 1e-4);
    near(num(&f["life_upper"]), 261.320_627_561_805_3, 1e-4);
}

#[test]
fn confidence_and_the_life_percent_are_chosen_by_the_person() {
    let t = TempDir::new("wb-options");
    let (c, j) = run(&t, &data(&F, &S), &["--confidence", "95", "--life", "1"]);
    assert_eq!(c, 0, "{j}");
    let f = &j["fit"];
    near(num(&f["life"]), 53.105_805_729_310_58, 1e-9);
    near(num(&f["life_lower"]), 12.560_115_211_448_565, 1e-4);
    near(num(&f["life_upper"]), 224.538_274_902_814_38, 1e-4);
    near(num(&f["shape_lower"]), 1.042_764_463_628_379_5, 1e-4);
    near(num(&f["shape_upper"]), 3.757_498_085_483_881, 1e-4);
    let (_, text, _) = cmd_run(&t, "weibull", "d.csv", &data(&F, &S), &["--confidence", "95", "--life", "1"]);
    assert!(text.contains("B1 life: 53.11 h"), "{text}");
}

#[test]
fn too_few_failures_is_not_checked_and_no_fit_is_given() {
    let t = TempDir::new("wb-few");
    let (c, j) = run(&t, &data(&F[..4], &S), &[]);
    assert_eq!(c, 5, "{j}");
    assert!(j["fit"].is_null(), "{j}");
    assert!(check_of(&j, "enough failures")["detail"].as_str().unwrap().contains("4 failures where 5 are needed"), "{j}");
    let (_, text, _) = cmd_run(&t, "weibull", "d.csv", &data(&F[..4], &S), &[]);
    assert!(text.contains("Not checked") && !text.contains("Shape (beta)"), "{text}");
    // Exactly the minimum passes, and the person's own minimum is used (and 2 at least).
    let (c, j) = run(&t, &data(&F[..5], &S), &[]);
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &data(&F[..4], &S), &["--min-failures", "4"]);
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &data(&F, &S), &["--min-failures", "8"]);
    assert_eq!(c, 5, "{j}");
    // No failure at all, only suspended items.
    let (c, j) = run(&t, &data(&[], &S), &["--min-failures", "2"]);
    assert_eq!(c, 5, "{j}");
    assert!(j["fit"].is_null());
    // Failure times that are all the same have no shape.
    let (c, j) = run(&t, &data(&[100., 100., 100., 100., 100.], &[50.]), &[]);
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"].as_str().unwrap().contains("the same"), "{j}");
}

#[test]
fn a_required_life_is_judged_on_the_lower_bound() {
    let t = TempDir::new("wb-require");
    // B10 94.0 (lower), 174.1 (estimate), 322.3 (upper): 90 is shown, 150 is met by the estimate only, 400 is not met.
    let (c, j) = run(&t, &data(&F, &S), &["--require-life", "90"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(check_of(&j, "B10")["result"], "PASS");
    near(num(&check_of(&j, "B10")["margin"]), 94.004_567_515_337_14 - 90., 1e-3);
    let (c, j) = run(&t, &data(&F, &S), &["--require-life", "150"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(check_of(&j, "B10")["result"], "Not checked");
    assert!(check_of(&j, "B10")["detail"].as_str().unwrap().contains("do not show it"), "{j}");
    let (c, j) = run(&t, &data(&F, &S), &["--require-life", "400"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "B10")["result"], "FAIL");
    near(num(&check_of(&j, "B10")["margin"]), 174.056_527_743_238_3 - 400., 1e-9);
    // A requirement a little above the lower bound is not shown; one a little below it is; one equal to it is (the number is the program's own).
    let (_, base) = run(&t, &data(&F, &S), &[]);
    let lower = num(&base["fit"]["life_lower"]);
    for (x, code) in [(lower * 1.000_001, 5), (lower, 0), (lower * 0.999_999, 0)] {
        let (c, j) = run(&t, &data(&F, &S), &["--require-life", &format!("{x:?}")]);
        assert_eq!(c, code, "{x}: {j}");
    }
    // Too few failures and a requirement: Not checked, never a pass.
    let (c, j) = run(&t, &data(&F[..3], &S), &["--require-life", "1"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(check_of(&j, "B10")["result"], "Not checked");
}

#[test]
fn the_time_unit_is_a_word_and_is_never_guessed() {
    let t = TempDir::new("wb-unit");
    let plain = "time,status\n120,failed\n190,failed\n245,failed\n310,failed\n360,failed\n300,suspended\nend of the data\n";
    let (c, j) = run(&t, plain, &["--unit", "cycles"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["unit"], "cycles");
    refused(&t, "weibull", plain, &[], &["unit", "not said"]);
    refused(&t, "weibull", &plain.replace("time", "time (h)"), &["--unit", "h"], &["unit in its heading"]);
    // Status words: f and s, any capital letters.
    let short = "time (h),status\n120,F\n190,f\n245,Failed\n310,fail\n360,FAILED\n300,s\n500,Suspended\nend of the data\n";
    let (c, j) = run(&t, short, &[]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["failures"], 5);
    assert_eq!(j["suspended"], 2);
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("wb-bad");
    let rows = |extra: &str| format!("time (h),status\n120,failed\n190,failed\n{extra}\nend of the data\n");
    let go = |text: &str, words: &[&str]| refused(&t, "weibull", text, &[], words);
    go("", &["empty"]);
    go("time (h),status\n120,failed\n190,failed\n", &["cut"]);
    go("time (h),status\nend of the data\n", &["no row"]);
    go(&rows("0,failed"), &["line 4", "0 or less"]);
    go(&rows("-5,failed"), &["line 4", "0 or less"]);
    go(&rows(",failed"), &["line 4", "blank"]);
    go(&rows("abc,failed"), &["line 4", "not a number"]);
    go(&rows("NaN,failed"), &["line 4", "not a number"]);
    go(&rows("inf,failed"), &["line 4", "not a number"]);
    go(&rows("100,"), &["line 4", "status is blank"]);
    go(&rows("100,broken"), &["line 4", "status", "not known"]);
    go("time (h);status\n120;failed\n1,5;failed\nend of the data\n", &["line 3", "comma"]);
    go("time (h),status,colour\n120,failed,red\nend of the data\n", &["colour", "not known"]);
    go("time (h)\n120\nend of the data\n", &["status", "missing"]);
    go("time (h),status\n120,failed,x\nend of the data\n", &["cells"]);
    go("time (parsec),status\n120,failed\nend of the data\n", &["unit"]);
    let ok = rows("300,failed");
    refused(&t, "weibull", &ok, &["--min-failures", "1"], &["whole number"]);
    refused(&t, "weibull", &ok, &["--min-failures", "2.5"], &["whole number"]);
    refused(&t, "weibull", &ok, &["--confidence", "40"], &["50 to 99.9"]);
    refused(&t, "weibull", &ok, &["--confidence", "abc"], &["not a number"]);
    refused(&t, "weibull", &ok, &["--life", "0"], &["above 0"]);
    refused(&t, "weibull", &ok, &["--life", "100"], &["below 100"]);
    refused(&t, "weibull", &ok, &["--require-life", "-3"], &["more than 0"]);
    refused(&t, "weibull", &ok, &["--min-failures"], &["needs a value"]);
    refused(&t, "weibull", &ok, &["--confidence", "90", "--confidence", "95"], &["twice"]);
    refused(&t, "weibull", &ok, &["--colour"], &["not known"]);
}
