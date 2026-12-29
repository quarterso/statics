//! The sample files of round eight, run as a person would run them: `statics CMD samples/FILE ...`. The exit code and one line of the text of each are held,
//! so that a sample that is shown to a person always does what it is said to do. The numbers are the ones that the tests of each command work by hand.

use std::process::Command;

fn sample(name: &str) -> String {
    format!("{}/samples/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn go(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn show(what: &str, out: &str) {
    println!("---- {what}\n{out}");
}

#[test]
fn envelope_sample() {
    let (c, t, e) = go(&["envelope", &sample("envelope-cases.csv"), "--limits", &sample("envelope-limits.csv")]);
    show("envelope", &t);
    assert_eq!(c, 3, "{e}");
    assert!(t.contains("[FAIL] location beam 2") && t.contains("[PASS] location beam 1") && t.contains("[Not checked] location beam 3"), "{t}");
}

#[test]
fn tolerance_sample() {
    let (c, t, e) = go(&["tolerance", &sample("stack-statistical.csv"), "--min", "0.47 mm", "--max", "0.65 mm", "--cpk-target", "0.5", "--yield-target", "94", "--simulate", "1000000"]);
    show("tolerance", &t);
    assert_eq!(c, 3, "{e}");
    assert!(t.contains("[FAIL] worst case, smallest gap") && t.contains("[PASS] yield of the gap") && t.contains("seed 1"), "{t}");
    // The same stack against limits that the worst case meets.
    let (c, t, e) = go(&["tolerance", &sample("stack-statistical.csv"), "--min", "0.05 mm", "--max", "1 mm"]);
    show("tolerance, wide limits", &t);
    assert_eq!(c, 0, "{e}");
}

#[test]
fn weibull_sample() {
    let (c, t, e) = go(&["weibull", &sample("failures.csv"), "--require-life", "90"]);
    show("weibull", &t);
    assert_eq!(c, 0, "{e}");
    assert!(t.contains("Shape (beta) 1.979") && t.contains("[PASS] B10 life"), "{t}");
    let (c, t, _) = go(&["weibull", &sample("failures.csv"), "--require-life", "150"]);
    assert_eq!(c, 5, "{t}");
}

#[test]
fn operating_sample() {
    let (c, t, e) = go(&["operating", &sample("pump.duty")]);
    show("operating", &t);
    assert_eq!(c, 0, "{e}");
    assert!(t.contains("crossing: flow 30.94 m3/h, head 29.15 m, stable") && t.contains("[PASS] suction margin"), "{t}");
}

#[test]
fn natural_sample() {
    let (c, t, e) = go(&["natural", &sample("bracket.natural")]);
    show("natural", &t);
    assert_eq!(c, 5, "{e}");
    assert!(t.contains("mode 1: 102.8 Hz") && t.contains("[Not checked] mode 3 against forcing 50 Hz"), "{t}");
}

#[test]
fn oring_sample() {
    let (c, t, e) = go(&["oring", &sample("piston-seal.oring")]);
    show("oring", &t);
    assert_eq!(c, 3, "{e}");
    assert!(t.contains("[FAIL] stretch minimum") && t.contains("[PASS] squeeze minimum"), "{t}");
}

#[test]
fn materials_sample() {
    let (c, t, e) = go(&["materials", &sample("materials.csv"), "--shape", "beam", "--limited-by", "stiffness", "--min-strength", "300 MPa", "--max-density", "5000 kg/m3", "--cost-unit", "EUR/kg"]);
    show("materials", &t);
    assert_eq!(c, 0, "{e}");
    assert!(t.contains("[PASS] alloy C") && t.contains("[FAIL] alloy A"), "{t}");
}

#[test]
fn gear_sample() {
    let (c, t, e) = go(&["gear", &sample("spur-pair.gear")]);
    show("gear", &t);
    assert_eq!(c, 0, "{e}");
    assert!(t.contains("[PASS] contact stress of the gear") && t.contains("Transverse pressure angle 20 deg, contact ratio 1.671"), "{t}");
}
