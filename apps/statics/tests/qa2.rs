//! Second hostile QA of 24 December 2026: inputs that gave a wrong answer. Every number was worked by hand, or with python3 apart from the program.

mod common;
use common::TempDir;
use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
use serde_json::Value;
use statics::sums::{self, SUMS};
use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).arg("--json").output().expect("statics runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code().unwrap_or(-1), serde_json::from_str(&text).unwrap_or(Value::Null), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// One command on a text.
fn on(d: &TempDir, command: &str, text: &str) -> (i32, Value, String) {
    let f = d.write("a.txt", text).to_string_lossy().into_owned();
    run(&[command, &f])
}

/// A sample with one line changed.
fn sample(name: &str, old: &str, new: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples").join(name);
    let t = std::fs::read_to_string(p).expect("the sample");
    assert!(t.contains(old), "{name} has no \"{old}\"");
    t.replace(old, new)
}

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).unwrap_or_else(|| panic!("no value {name} in {v}"))["value"].as_f64().expect("a number")
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name} in {v}"))["result"].as_str().expect("a word")
}

/// A cube of 10 mm fits a bed of 220 mm. The same file without its unit of length can be 10 inches or 10 m: no PASS.
#[test]
fn print_does_not_pass_a_step_file_that_was_not_read_whole() {
    let pieces = [Piece { name: "CUBE", size: [10., 10., 10.], density: Some((7.85, "steel")) }];
    let top = Group { name: "TOP", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] };
    let whole = boxes(&pieces, &[top]);
    let bare = whole.replacen("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))", "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())", 1);
    assert_ne!(whole, bare);
    let d = TempDir::new("qa2-print");
    let go = |name: &str, text: &str| {
        let f = d.write(name, text).to_string_lossy().into_owned();
        run(&["print", &f, "--build", "220 220 250 mm", "--overhang", "45", "--wall", "4 mm"])
    };
    let (code, v, err) = go("whole.step", &whole);
    assert_eq!((result(&v, "fits the printer"), code), ("PASS", 0), "{v}{err}");
    let (code, v, err) = go("bare.step", &bare);
    assert_eq!((result(&v, "fits the printer"), result(&v, "walls"), code), ("Not checked", "Not checked", 5), "{v}{err}");
}

/// The axis is at 0.02 at the face, 0.04 across, inside 0.2. At 15 mm it can be anywhere: a height typed as -15 was passed over, and the
/// feature passed. A fastener of -9.5 mm made the largest tolerance 10 + 9.5 = 19.5 mm.
#[test]
fn gdt_refuses_a_projected_height_and_a_fastener_of_less_than_0() {
    let d = TempDir::new("qa2-gdt");
    let t = |more: &str| format!("statics gdt 1\nfeature = T; hole; 10 mm +0.1 -0; position 0.2 mm MMC; {more}\nmeasured = T; 10 mm; 0.02 0 mm\nend of the features\n");
    for (more, why) in [("projected -15 mm", "projected height"), ("projected 0 mm", "projected height"), ("fastener -9.5 mm floating", "fastener diameter")] {
        let (code, _, err) = on(&d, "gdt", &t(more));
        assert!(code == 2 && err.contains("line 2") && err.contains(why), "{more}: {code} {err}");
    }
    // Fixed: (10 - 9.5) / 2 = 0.25, over the 0.2 of the drawing. The zone that the rule needs is named.
    let (code, v, err) = on(&d, "gdt", &t("fastener 9.5 mm fixed"));
    assert_eq!((result(&v, "T fixed fastener"), code), ("PASS", 0), "{v}{err}");
    assert!((value(&v, "T largest position tolerance for the fastener") - 0.25).abs() < 1e-9, "{v}");
    assert!(v["notes"].to_string().contains("projected tolerance zone"), "{v}");
}

/// A factor under 1 turns a check round. Margins: 8 MPa allowed, 10 applied, factor 0.5: 8 / 5 - 1 = +0.6 was a PASS. Crack: a scatter
/// factor of 0.5 gives an inspection interval of twice the life. A bolt, a chain and a rope passed at 0.9 of their strength.
#[test]
fn a_factor_under_1_is_no_factor() {
    let d = TempDir::new("qa2-factor");
    let (code, v, err) = on(&d, "margins", "part,load case,applied,allowable,unit,factor\nlug,pull,10,8,MPa,0.5\nend of the table\n");
    assert!(code == 5 && v["checks"][0]["result"] == "Not checked" && v["checks"][0]["margin"].is_null(), "{code} {v}{err}");
    let crack = "Statics crack 1\ncase = wide plate\ninitial size = 1 mm\nstress range = 100 MPa\nR = 0.1\nC = 1e-11\nC units = m/cycle, MPa*sqrt(m)\nparis exponent = 3\ntoughness = 60 MPa*sqrt(m)\nlimit stress = 200 MPa\nyield strength = 400 MPa\ndetectable size = 2 mm\nscatter factor = 0.5\nend of the crack\n";
    let files = [
        ("crack", crack.to_string()),
        ("bolt-fatigue", sample("rows/flange.boltfatigue", "required factor = 1.5", "required factor = 0.9")),
        ("belt", sample("rows/conveyor.belt", "required factor = 9", "required factor = 0.9")),
        ("belt", sample("rows/hoist.belt", "required factor = 5", "required factor = 0.9")),
    ];
    for (command, text) in files {
        let (code, _, err) = on(&d, command, &text);
        assert!(code == 2 && err.contains("1 or more"), "{command}: {code} {err}");
    }
}

/// The older AGMA form divides by a dynamic factor such as 0.8, which is 1.25 here. Taken as a multiplier the bending stress came out at
/// 0.8 / 1.25 = 0.64 of the true one, and passed.
#[test]
fn gear_refuses_a_load_factor_under_1() {
    let d = TempDir::new("qa2-gear");
    for (old, new) in [("dynamic factor = 1.15", "dynamic factor = 0.8"), ("load distribution factor = 1.3", "load distribution factor = 0.77"), ("application factor = 1.25", "application factor = 0.8"), ("rim thickness factor = 1.0", "rim thickness factor = 0.9")] {
        let (code, _, err) = on(&d, "gear", &sample("spur-pair.gear", old, new));
        assert!(code == 2 && err.contains("1 or more") && err.contains("1 over it"), "{new}: {code} {err}");
    }
}

/// The arm of 125 x 20 x 10 mm has 282.7 Hz over its height (worked in tests/sums.rs). Over its width I is (20 / 10)² = 4 times as large, so
/// it has 565.5 Hz there. At 34 000 rpm = 566.7 Hz the ratio 0.499 read as good, with the arm in resonance sideways: 0.998.
#[test]
fn an_arm_that_resonates_sideways_is_not_called_good() {
    let sum = SUMS.iter().find(|s| s.id == "arm").expect("the arm");
    let go = |given: &[(&str, &str)]| {
        let of = |f: &str| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| sum.fields.iter().find(|x| x.id == f).map(sums::start).unwrap_or_default());
        sums::full(sum, &of, None)
    };
    let (outs, notes) = go(&[("turns", "34000 rpm")]).expect("an answer");
    assert!((outs[0].value - 0.499).abs() < 1e-3, "{}", outs[0].value);
    assert!(notes.open("ratio").is_some_and(|w| w.contains("sideways")), "{:?}", notes.unknown);
    // Its second mode is at 15.418 / (2 pi 0.125²) x sqrt(68.9e9 x 1.6667e-9 / 0.54) = 2290 Hz at least. 200 000 rpm = 3333 Hz is past it.
    assert!(go(&[("turns", "200000 rpm")]).expect("an answer").1.open("ratio").is_some_and(|w| w.contains("second mode")));
    // At 6000 rpm = 100 Hz both are far off.
    assert_eq!(go(&[("turns", "6000 rpm")]).expect("an answer").1.open("ratio"), None);
    // 40 mm long and 10 mm high is no slender beam.
    assert!(go(&[("turns", "6000 rpm"), ("l", "40 mm")]).expect("an answer").1.open("ratio").is_some_and(|w| w.contains("only 4 times")));
    // A mass below 0 made the arm lighter and its frequency higher.
    assert!(go(&[("tip", "-20 g")]).is_err());
}

/// A shoe from 100 to 160 degrees never reaches 90: its greatest pressure is at 100 degrees. Pressures integrated numerically in python3:
/// 1.63902 MPa and 344.231 N m. With the 90 degrees that it does not have the pressure was 1.63902 / sin 100 = 1.6643 MPa, over the limit.
#[test]
fn a_drum_shoe_past_90_degrees_has_its_greatest_pressure_at_its_start() {
    let d = TempDir::new("qa2-drum");
    let t = "statics drive 1\nkind = drum\ndrum radius = 150 mm\nface width = 40 mm\npivot distance = 120 mm\nforce arm = 220 mm\nstart angle = 100\nend angle = 160\nfriction = 0.3\nactuating force = 1 kN\nshoe = self-energizing\ntorque = 300 N*m\npressure limit = 1.65 MPa\nend of the drive\n";
    let (code, v, err) = on(&d, "drive", t);
    assert!((value(&v, "greatest lining pressure") / 1.63902 - 1.).abs() < 1e-4, "{v}{err}");
    assert!((value(&v, "braking torque of the shoe") / 344.231 - 1.).abs() < 1e-4, "{v}");
    assert_eq!((result(&v, "lining pressure"), code), ("PASS", 0));
}
