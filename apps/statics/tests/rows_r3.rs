//! Rows 136, 191, 201, 202, 207, 218, 222, 237 and 238 of the job list, each through the command itself.
//! The inputs are made up. Every expected number was worked out apart from the program with python3: a closed form and a bisection for
//! the residual strength, a 6 x 6 stiffness matrix for the attachments, a matrix exponential on 150 cells for the insulation.

mod common;
use common::TempDir;
use serde_json::Value;
use std::process::Command;

fn run(args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).arg("--json").output().expect("statics runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    println!("$ statics {}\n{text}{err}", args.join(" "));
    (out.status.code().unwrap_or(-1), serde_json::from_str(&text).unwrap_or(Value::Null), err)
}

/// The sample with each first text put in place of the second, through the command.
fn with(command: &str, file: &str, changes: &[(&str, &str)], more: &[&str]) -> (i32, Value, String) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows").join(file);
    let mut text = std::fs::read_to_string(path).expect("the sample");
    for (old, new) in changes {
        assert!(text.contains(old), "the sample has no \"{old}\"");
        text = text.replace(old, new);
    }
    let count = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = TempDir::new(&format!("r3-{command}-{count}"));
    let f = t.write(file, &text);
    let f = f.to_string_lossy().into_owned();
    let mut args = vec![command, f.as_str()];
    args.extend(more);
    run(&args)
}

static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).unwrap_or_else(|| panic!("no value {name} in {v}"))["value"].as_f64().expect("a number")
}

fn check<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name} in {v}"))
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    check(v, name)["result"].as_str().expect("a word")
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-5 * b.abs(), "{a} is not {b}");
}

fn values(v: &Value, want: &[(&str, f64)]) {
    want.iter().for_each(|(n, x)| near(value(v, n), *x));
}

fn margins(v: &Value, want: &[(&str, f64)]) {
    want.iter().for_each(|(n, x)| near(check(v, n)["margin"].as_f64().expect("a margin"), *x));
}

/// Refused with exit 2, no answer, and these words.
fn refuses(command: &str, file: &str, changes: &[(&str, &str)], more: &[&str], word: &str) {
    let (code, v, err) = with(command, file, changes, more);
    assert!(code == 2 && v.is_null() && err.contains(word), "{command} {changes:?}: exit {code}, {err}");
}

#[test]
fn row_191_residual_strength_against_limit_load() {
    let f = "skin.residual";
    let (code, v, _) = with("residual", f, &[], &[]);
    values(&v, &[("strength by toughness alone", 330.1258077), ("strength by yielding alone", 320.), ("residual strength", 264.5145697), ("largest crack that carries the limit load", 17.3410962)]);
    margins(&v, &[("residual strength at limit load", 0.3225728486)]);
    assert_eq!(code, 0);
    // 280 MPa is under both of the plain strengths, and the plate does not carry it.
    let (code, v, _) = with("residual", f, &[("limit stress = 200 MPa", "limit stress = 280 MPa")], &[]);
    assert_eq!((result(&v, "residual strength at limit load"), code), ("FAIL", 3));
    // A wide plate has the closed form s = 2 Y / pi acos(exp(-pi K^2 / (8 Y^2 a))), and a = pi K^2 / (8 Y^2 ln sec(pi s / 2 Y)).
    let (_, v, _) = with("residual", f, &[("case = centre crack", "case = wide plate"), ("width = 100 mm\n", "")], &[]);
    values(&v, &[("residual strength", 291.4998703), ("largest crack that carries the limit load", 25.4945258)]);
    // The ligament of an edge crack bends: r = 1 / 9, 0.9 (sqrt(1 + r^2) - r) x 400 = 322.2154 MPa.
    let (_, v, _) = with("residual", f, &[("case = centre crack", "case = edge crack")], &[]);
    values(&v, &[("strength by toughness alone", 285.9747543), ("strength by yielding alone", 322.2154055), ("residual strength", 242.6105910)]);
    // Past the range of the stress intensity there is no answer.
    let (code, v, _) = with("residual", f, &[("crack size = 10 mm", "crack size = 31 mm")], &[]);
    assert_eq!((result(&v, "residual strength at limit load"), code), ("Not checked", 5));
    // Over the yield strength nothing is carried, however small the crack.
    assert_eq!(with("residual", f, &[("limit stress = 200 MPa", "limit stress = 401 MPa"), ("crack size = 10 mm", "crack size = 0.001 mm")], &[]).0, 3);
    refuses("residual", f, &[("yield strength = 400 MPa\n", "")], &[], "yield strength");
    refuses("residual", f, &[("end of the residual strength\n", "")], &[], "may be cut");
}

#[test]
fn row_202_emergency_landing_loads_on_a_mass_item() {
    let f = "seat.crash";
    let (code, v, _) = with("crash-loads", f, &[], &[]);
    // 100 kg with its centre at (60 x 200 + 40 x 450) / 100 = 300 mm. Forward F = 8825.985 N: shear F / 4 = 2206.496 N, and F x 300 over
    // four mounts at 200 mm pulls the two aft ones with 3309.744 N. 1.33 (3309.744 / 8000 + 2206.496 / 10000) = 0.843709.
    values(&v, &[("mass", 100.), ("centre of mass, z", 300.)]);
    margins(&v, &[("forward", 1. - 0.84370900359), ("left", 1. - 0.342374668125), ("right", 1. - 0.342374668125), ("up", 1. - 0.12227666719), ("down", 1.)]);
    assert!(check(&v, "forward")["detail"].as_str().expect("text").contains("attachment C"));
    assert_eq!((result(&v, "all six directions"), code), ("PASS", 0));
    // More mass, or a weaker mount, fails.
    assert_eq!(with("crash-loads", f, &[("mass 60 kg", "mass 100 kg")], &[]).0, 3);
    // On the ceiling (structure at +z) the upward load presses the item on and the downward one pulls: twice 0.122277.
    let (_, v, _) = with("crash-loads", f, &[("structure side = -z", "structure side = +z")], &[]);
    margins(&v, &[("up", 1.), ("down", 1. - 2. * 0.12227666719)]);
    // A direction that nobody typed is told.
    let (code, v, _) = with("crash-loads", f, &[("load case = right: 0 -3 0\n", "")], &[]);
    assert_eq!((result(&v, "all six directions"), code), ("Not checked", 5));
    assert!(check(&v, "all six directions")["detail"].as_str().expect("text").contains("goes mainly -y"));
    // A small part to one side in the forward case is no side case.
    let (code, v, _) = with("crash-loads", f, &[("load case = right: 0 -3 0\n", ""), ("9 0 0", "9 -0.1 0")], &[]);
    assert_eq!((result(&v, "all six directions"), code), ("Not checked", 5));
    // Four mounts in one line do not hold it.
    refuses("crash-loads", f, &[("y 150 mm", "y 0 mm"), ("y -150 mm", "y 0 mm")], &[], "one line");
    refuses("crash-loads", f, &[("mass 60 kg", "mass 60")], &[], "no unit");
    refuses("crash-loads", f, &[("load case = up: 0 0 3", "load case = up: 0 3")], &[], "three numbers");
}

#[test]
fn row_201_launch_loads_quasi_static_and_random() {
    let f = "box.launch";
    let (code, v, _) = with("launch-loads", f, &[], &[]);
    // Miles: 3 sqrt(pi / 2 x 100 x 10 x 0.04) = 23.779964 g on x, with 8 g away from the structure.
    values(&v, &[("random vibration on x, three sigma", 23.7799638), ("random vibration on y, three sigma", 0.)]);
    // Tension 779.1375 N and shear 583.0045 N: 1.61 (779.1375 / 5000 + 583.0045 / 4000) and 1.265 (779.1375 / 4000 + 583.0045 / 3000).
    margins(&v, &[("lift-off, ultimate", 1. - 0.48554155339), ("lift-off, yield", 1. - 0.49223576507)]);
    assert_eq!(code, 0);
    assert_eq!(with("launch-loads", f, &[("mass 10 kg", "mass 30 kg")], &[]).0, 3);
    // Three mounts that are not alike, against the stiffness matrix: 0.2753693 at 50 kg and (2, -1, 4) g.
    let three = [
        ("mass 10 kg, x 0 mm, y 0 mm, z 100 mm", "mass 50 kg, x 100 mm, y 100 mm, z 200 mm"), ("A: x 100 mm, y 100 mm, z 0 mm", "A: x 0 mm, y 0 mm, z 0 mm"),
        ("B: x 100 mm, y -100 mm, z 0 mm", "B: x 400 mm, y 0 mm, z 50 mm"), ("C: x -100 mm, y 100 mm, z 0 mm", "C: x 0 mm, y 300 mm, z 0 mm"),
        ("attachment = D: x -100 mm, y -100 mm, z 0 mm, tension 5 kN, shear 4 kN, yield tension 4 kN, yield shear 3 kN\n", ""), ("0 0 8", "2 -1 4"),
        ("asd x = 20 0.04, 2000 0.04\nfrequency x = 100 Hz\nq x = 10\n", "asd x = none\n"), ("fitting factor = 1.15", "fitting factor = 1"), ("ultimate factor = 1.4", "ultimate factor = 1"),
    ];
    margins(&with("launch-loads", f, &three, &[]).1, &[("lift-off, ultimate", 1. - 0.27536932042)]);
    // A spectrum that is not flat, or that does not reach the frequency, takes the pass away.
    for asd in ["20 0.01, 100 0.04, 200 0.001", "200 0.04, 2000 0.04"] {
        let line = format!("asd x = {asd}");
        let (code, v, _) = with("launch-loads", f, &[("asd x = 20 0.04, 2000 0.04", line.as_str())], &[]);
        assert_eq!((result(&v, "lift-off, ultimate"), result(&v, "lift-off, yield"), code), ("Not checked", "Not checked", 5));
    }
    refuses("launch-loads", f, &[("asd y = none\n", "")], &[], "asd y");
    refuses("launch-loads", f, &[("q x = 10\n", "")], &[], "never assumed");
}

#[test]
fn row_218_insulation_through_a_heat_pulse() {
    let f = "bay.insulation";
    let close = |v: &Value, name: &str, want: f64, by: f64| assert!((value(v, name) - want).abs() <= by, "{name}: {} is not {want}", value(v, name));
    let (code, v, _) = with("insulation", f, &[], &[]);
    // The matrix exponential gives 169.4235 C, and 14.128 mm as the thickness that just holds 180 C.
    close(&v, "structure, greatest temperature", 169.4235, 1.);
    close(&v, "insulation, greatest temperature", 600., 1e-6);
    let least = value(&v, "least thickness");
    assert!(least > 14.128 && least < 14.128 * 1.03, "{least}");
    assert_eq!(code, 0);
    // The change between the grids is larger than the error, so the margin is on the safe side.
    let off = value(&v, "change between the two grids");
    assert!((value(&v, "structure, greatest temperature") - 169.4235).abs() < off && off < 2., "{off}");
    let (code, v, _) = with("insulation", f, &[("\nthickness = 15 mm", "\nthickness = 10 mm")], &[]);
    close(&v, "structure, greatest temperature", 247.5721, 1.);
    assert_eq!((result(&v, "structure under its limit"), code), ("FAIL", 3));
    // A film of gas between: 126.4715 C and 440.9379 C on the outside.
    let (_, v, _) = with("insulation", f, &[("watch until", "film coefficient = 20 W/m2/K\nwatch until")], &[]);
    close(&v, "structure, greatest temperature", 126.4715, 1.);
    close(&v, "insulation, greatest temperature", 440.9379, 2.);
    // Nearer to the limit than the grids are sure of.
    let (code, v, _) = with("insulation", f, &[("structure limit = 180 C", "structure limit = 169.5 C")], &[]);
    assert_eq!((result(&v, "structure under its limit"), code), ("Not checked", 5));
    // The series for a slab with one side held at 100 C and nothing behind: at k t / (rho c L^2) = 1 the far side is at
    // 1 - 4 / pi (e^(-pi^2 / 4) - ...) = 0.892023. It still warms to 100 C, so a limit of 95 C is no pass, and one of 180 C is.
    let slab = [
        ("\ndensity = 300", "\ndensity = 1000"), ("\nthickness = 15 mm", "\nthickness = 10 mm"), ("structure thickness = 2 mm", "structure thickness = 0.0001 mm"), ("start temperature = 20 C", "start temperature = 0 C"),
        ("outside = 0 s, 20 C\noutside = 60 s, 600 C\noutside = 300 s, 600 C\noutside = 400 s, 20 C\noutside = 3600 s, 20 C\nwatch until = 3600 s", "outside = 0 s, 100 C\noutside = 1000 s, 100 C\nwatch until = 1000 s"),
    ];
    assert_eq!(with("insulation", f, &slab, &[]).0, 0);
    let mut low = slab.to_vec();
    low.push(("structure limit = 180 C", "structure limit = 95 C"));
    let (code, v, _) = with("insulation", f, &low, &[]);
    close(&v, "structure, greatest temperature", 89.2023, 0.1);
    assert_eq!((result(&v, "structure under its limit"), code), ("Not checked", 5));
    // A watch that ends in the pulse, before any heat is through a thick insulation: the structure is cold and nothing is shown.
    let short = [("\nthickness = 15 mm", "\nthickness = 300 mm"), ("outside = 400 s, 20 C\noutside = 3600 s, 20 C\nwatch until = 3600 s", "watch until = 300 s")];
    let (code, v, _) = with("insulation", f, &short, &[]);
    close(&v, "structure, greatest temperature", 20., 0.01);
    assert_eq!((result(&v, "structure under its limit"), code), ("Not checked", 5));
    // Gas of 900 C that is still there at the end: the insulation has not reached its 700 C yet, and that is no pass.
    let gas = [("outside = 60 s, 600 C\noutside = 300 s, 600 C\noutside = 400 s, 20 C\noutside = 3600 s, 20 C\nwatch until = 3600 s", "outside = 60 s, 900 C\nfilm coefficient = 5 W/m2/K\nwatch until = 60 s")];
    assert_eq!(result(&with("insulation", f, &gas, &[]).1, "insulation under its limit"), "Not checked");
    // With no film the outside of the insulation has the typed peak, also when it falls between two steps.
    let peak = [("outside = 60 s, 600 C\noutside = 300 s, 600 C", "outside = 61 s, 720 C\noutside = 300 s, 20 C")];
    let (_, v, _) = with("insulation", f, &peak, &[]);
    close(&v, "insulation, greatest temperature", 720., 1e-6);
    assert_eq!(result(&v, "insulation under its limit"), "FAIL");
    refuses("insulation", f, &[("watch until = 3600 s", "watch until = 300 s")], &[], "before the last");
    refuses("insulation", f, &[("structure limit = 180 C", "structure limit = 180")], &[], "no unit");
}

#[test]
fn row_207_flutter_screening() {
    let f = "aileron.flutter";
    let (code, v, _) = with("flutter-screen", f, &[], &[]);
    // S = 2 x 0.06 - 3 x 0.05, I = 2 x 0.0036 + 3 x 0.0025, K = 2 x 0.06 x 1 - 3 x 0.05 x 1.2; 40 / 25 - 1 = 60 %.
    values(&v, &[("static moment about the hinge", -0.03), ("inertia about the hinge", 0.0147), ("product of inertia", -0.06), ("balance ratio K / I", -4.0816326531)]);
    margins(&v, &[("torsion over bending", 0.5), ("control surface apart from bending", 280.), ("control surface apart from torsion", 40.), ("static balance", 0.03), ("dynamic balance", 5.0816326531)]);
    assert_eq!(code, 0);
    // With 1 kg of balance S = 0.07 kg m, and 0.07 / 0.05 = 1.4 kg more are needed.
    let (code, v, _) = with("flutter-screen", f, &[("mass 3 kg", "mass 1 kg")], &[]);
    values(&v, &[("static moment about the hinge", 0.07), ("balance weight for the static balance", 1.4), ("balance ratio K / I", 6.1855670103)]);
    assert_eq!((result(&v, "static balance"), result(&v, "dynamic balance"), code), ("FAIL", "FAIL", 3));
    // A control surface that moves at the frequency of torsion.
    assert_eq!(result(&with("flutter-screen", f, &[("control frequency = 40 Hz", "control frequency = 27 Hz")], &[]).1, "control surface apart from torsion"), "FAIL");
    assert_eq!(result(&with("flutter-screen", f, &[("torsion frequency = 25 Hz", "torsion frequency = 15 Hz")], &[]).1, "torsion over bending"), "FAIL");
    refuses("flutter-screen", f, &[("aft 60 mm", "aft 60")], &[], "no unit");
    refuses("flutter-screen", f, &[("static moment max = 0 kg*m\n", "")], &[], "static moment max");
}

#[test]
fn row_222_rivets_against_a_table_of_allowables() {
    let rows = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows");
    let (loads, table) = (std::fs::read_to_string(rows.join("rivets-loads.csv")).expect("loads"), std::fs::read_to_string(rows.join("rivets-table.csv")).expect("table"));
    let t = TempDir::new("r3-rivets");
    let go = |loads: &str, table: &str, basis: &str| {
        let (l, a) = (t.write("l.csv", loads), t.write("t.csv", table));
        run(&["rivets", &l.to_string_lossy(), "--table", &a.to_string_lossy(), "--basis", basis, "--ultimate", "1.5", "--yield", "1", "--fitting", "1.15"])
    };
    let (code, v, _) = go(&loads, &table, "B");
    // 1.5 mm is halfway: 2500 and 2100 N. 1.725 x 1000 / 2500 = 0.69, 1.15 x 1000 / 2100 = 0.547619.
    values(&v, &[("J1, ultimate shear allowable", 2500.), ("J1, yield shear allowable", 2100.)]);
    // 1.725 (800 / 3000 + 400 / 2000) = 0.805, 1.15 (800 / 2600 + 400 / 1500) = 0.660513.
    margins(&v, &[("J1, ultimate", 0.31), ("J1, yield", 1. - 0.5476190476), ("J2, ultimate", 0.195), ("J2, yield", 1. - 0.6605128205)]);
    assert_eq!(code, 0);
    assert_eq!(go(&loads.replace("1.5,1000,0", "1.5,1500,0"), &table, "B").0, 3);
    // A thinner sheet than the table has, a poorer basis, and an unknown tension are never a pass.
    for (loads, basis, word) in [(loads.replace("1.5,1000,0", "0.8,100,0"), "B", "outside the table"), (loads.replace("4,1.5,1000,0", "5,2,100,0"), "B", "S basis"), (loads.replace("4,1.5,1000,0", "5,2,100,10"), "S", "no ultimate tension")] {
        let (code, v, _) = go(&loads, &table, basis);
        assert!(code == 5 && result(&v, "J1, ultimate") == "Not checked" && check(&v, "J1, ultimate")["detail"].as_str().expect("text").contains(word), "{v}");
    }
    let (code, _, err) = go(&loads, &table.replace("end of the table\n", ""), "B");
    assert!(code == 2 && err.contains("may be cut"), "{err}");
    let (code, _, err) = go(&loads, &table.replace("shear (N),yield", "shear,yield"), "B");
    assert!(code == 2 && err.contains("no unit"), "{err}");
}

#[test]
fn row_237_calculations_tied_to_drawing_and_loads() {
    let t = TempDir::new("r3-ties");
    t.write("spar.txt", "margin 0.2\n");
    let register = t.write("register.csv", "document,kind,revision\nDWG-1,drawing,C\nLR-7,loads,B\nend of the register\n").to_string_lossy().into_owned();
    let go = |sha: &str, rows: &str| {
        let ties = t.write("ties.csv", &format!("calculation,file,sha256,document,revision\n{}end of the ties\n", rows.replace("SHA", sha)));
        run(&["ties", &ties.to_string_lossy(), "--register", &register])
    };
    let both = "spar,spar.txt,SHA,DWG-1,C\nspar,spar.txt,SHA,LR-7,B\n";
    // Not tied yet: the answer gives the sum to write down.
    let (code, v, _) = go("", both);
    assert_eq!((result(&v, "spar: the file"), code), ("Not checked", 5));
    let sha = check(&v, "spar: the file")["detail"].as_str().expect("text").rsplit(' ').next().expect("a sum").to_string();
    assert_eq!(sha.len(), 64);
    let (code, v, _) = go(&sha, both);
    assert_eq!((result(&v, "spar: DWG-1"), result(&v, "spar: LR-7"), code), ("PASS", "PASS", 0));
    // The loads went from A to B since.
    let (code, v, _) = go(&sha, &both.replace("LR-7,B", "LR-7,A"));
    assert_eq!((result(&v, "spar: LR-7"), code), ("FAIL", 3));
    // No loads at all, and a document that the register does not know.
    let (code, v, _) = go(&sha, "spar,spar.txt,SHA,DWG-1,C\nspar,spar.txt,SHA,DWG-9,A\n");
    assert_eq!((result(&v, "spar: DWG-9"), result(&v, "spar: its documents"), code), ("Not checked", "Not checked", 5));
    // The calculation was changed after it was tied.
    t.write("spar.txt", "margin 0.3\n");
    let (code, v, _) = go(&sha, both);
    assert_eq!((result(&v, "spar: the file"), code), ("FAIL", 3));
    let (code, _, err) = go(&sha, &both.replace("spar.txt,SHA,LR", "other.txt,SHA,LR"));
    assert!(code == 2 && err.contains("another file"), "{err}");
}

#[test]
fn row_238_margins_again_after_a_change() {
    let old = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows/skin.residual")).expect("the sample");
    let t = TempDir::new("r3-rerun");
    let go = |command: &str, new: &str| {
        let (a, b) = (t.write("old.residual", &old), t.write("new.residual", new));
        run(&["rerun", command, &a.to_string_lossy(), &b.to_string_lossy()])
    };
    let name = "residual strength at limit load";
    // 264.51457 / 200 - 1 = 0.3225728 before and 264.51457 / 280 - 1 = -0.0553051 now.
    let (code, v, _) = go("residual", &old.replace("limit stress = 200 MPa", "limit stress = 280 MPa"));
    margins(&v, &[(name, -0.0553051081)]);
    values(&v, &[("residual strength at limit load, change of the margin", -0.3778779567)]);
    assert_eq!((result(&v, name), code), ("FAIL", 3));
    assert!(check(&v, name)["detail"].as_str().expect("text").starts_with("before: PASS, margin 0.3226 MS; now: FAIL"));
    let lines: Vec<&str> = v["lines"].as_array().expect("lines").iter().filter_map(Value::as_str).collect();
    assert_eq!(lines, ["[before] limit stress = 200 MPa", "[now] limit stress = 280 MPa"]);
    // Nothing changed, a file that the command refuses, and a command that is not there.
    let (code, v, _) = go("residual", &old);
    assert_eq!((v["lines"][0].as_str(), code), (Some("Nothing changed in the input."), 0));
    let (code, _, err) = go("residual", &old.replace("limit stress = 200 MPa\n", ""));
    assert!(code == 2 && err.contains("limit stress"), "{err}");
    let (code, _, err) = go("nothing", &old);
    assert!(code == 2 && err.contains("not a command"), "{err}");
}

#[test]
fn row_136_a_failure_from_finding_to_proof() {
    let f = "wing.problem";
    let (code, v, _) = with("problem", f, &[], &[]);
    for name in ["containment", "cause", "escape cause", "fix", "proof", "prevention", "closed"] {
        assert_eq!(result(&v, name), "PASS", "{name}");
    }
    assert_eq!(code, 0);
    // An open fix: not due is Not checked, overdue fails. The proof does not count, and it was closed too early.
    let (code, v, _) = with("problem", f, &[("2026-12-10 | 2026-12-08", "2026-12-10 | open")], &[]);
    assert_eq!((result(&v, "fix"), result(&v, "proof"), result(&v, "closed"), code), ("FAIL", "Not checked", "FAIL", 3));
    let (code, v, _) = with("problem", f, &[("2026-12-10 | 2026-12-08", "2026-12-30 | open"), ("closed by = M. Ray | 2026-12-16\n", "")], &[]);
    assert_eq!((result(&v, "fix"), result(&v, "closed"), code), ("Not checked", "Not checked", 5));
    // A proof from before the fix, a cause without evidence, and a proof that failed.
    assert_eq!(result(&with("problem", f, &[("pass | 2026-12-12", "pass | 2026-12-07")], &[]).1, "proof"), "Not checked");
    assert_eq!(result(&with("problem", f, &[("reamer measured 12.07 mm", "none")], &[]).1, "cause"), "Not checked");
    assert_eq!(with("problem", f, &[("| pass |", "| fail |")], &[]).0, 3);
    // Closed before the last action was done.
    assert_eq!(result(&with("problem", f, &[("M. Ray | 2026-12-16", "M. Ray | 2026-12-13")], &[]).1, "closed"), "FAIL");
    refuses("problem", f, &[("2026-12-02 | 2026-12-01", "2026-12-02 | 2026-12-31")], &[], "not between");
    refuses("problem", f, &[(" | R. Vale | 2026-12-10", " | 2026-12-10")], &[], "ACTION | OWNER");
}
