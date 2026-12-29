//! Job rows of 1 to 119 that came last, each through the command itself. The inputs are made up, and every expected number was
//! worked out by hand or with a sum of its own, as the lines beside it say.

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

static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn folder() -> TempDir {
    TempDir::new(&format!("r5a-{}", CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

/// A file of these words in a folder of its own, through the command.
fn typed(command: &str, name: &str, text: &str, more: &[&str]) -> (i32, Value, String) {
    let t = folder();
    let f = t.write(name, text).to_string_lossy().into_owned();
    let mut args = vec![command, f.as_str()];
    args.extend(more);
    run(&args)
}

/// Refused with exit 2, no answer, and these words.
fn refuses(command: &str, name: &str, text: &str, more: &[&str], word: &str) {
    let (code, v, err) = typed(command, name, text, more);
    assert!(code == 2 && v.is_null() && err.contains(word), "{command}: exit {code}, {err}");
}

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).and_then(|x| x["value"].as_f64()).unwrap_or_else(|| panic!("no value {name} in {v}"))
}

fn check<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name} in {v}"))
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    check(v, name)["result"].as_str().expect("a word")
}

/// The text of the lines of an answer.
fn told(v: &Value) -> String {
    v["lines"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

/// Within this share of the number, or this much where the number is 0.
#[track_caller]
fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * if b == 0. { 1. } else { b.abs() }, "{a} is not {b}");
}

fn swap(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "there is no \"{old}\"");
    text.replace(old, new)
}

const HOLE: &str = "statics kt 1\nshape = hole in a plate\nwidth = 50 mm\nhole diameter = 10 mm\nnominal stress = 100 MPa\nnominal section = net\nallowable stress = 240 MPa\nsafety factor = 1\nend of the notch\n";

#[test]
fn row_94_alternate_designs_beside_each_other() {
    // Net factor 2 + (1 - d/W)^3: 10 of 50 mm gives 2.512, 20 of 50 gives 2.216, 25 of 50 gives 2.125; times 100 MPa.
    let t = folder();
    let file = |n: &str, text: &str| t.write(n, text).to_string_lossy().into_owned();
    let (a, b) = (file("a.kt", HOLE), file("b.kt", &swap(HOLE, "diameter = 10", "diameter = 20")));
    let c = file("c.kt", &swap(HOLE, "diameter = 10", "diameter = 25"));
    let open = file("open.kt", &swap(HOLE, "nominal section = net\n", ""));
    let (code, v, _) = run(&["designs", "kt", &a, &b, &c, "--value", "peak stress", "--goal", "least"]);
    assert_eq!((code, value(&v, "designs that hold")), (0, 2.));
    assert!(told(&v).contains("[does not hold] a.kt: peak stress") && told(&v).contains("1. c.kt: peak stress 212.5 MPa") && told(&v).contains("2. b.kt: peak stress 221.6 MPa"), "{v}");
    // One that is not checked whole may be the best: no best is named, and alone beside a failed one nothing is feasible for sure.
    let (code, v, _) = run(&["designs", "kt", &b, &open, "--value", "peak stress", "--goal", "least"]);
    assert_eq!((result(&v, "a design is feasible"), result(&v, "best of the designs that hold"), code), ("PASS", "Not checked", 5));
    let (code, v, _) = run(&["designs", "kt", &a, &open]);
    assert_eq!((result(&v, "a design is feasible"), code), ("Not checked", 5));
    assert_eq!(run(&["designs", "kt", &a, &a]).0, 3);
    assert_eq!(run(&["designs", "kt", &a]).0, 2);
    assert_eq!(run(&["designs", "no-such", &a, &b]).0, 2);
}

#[test]
fn row_115_a_change_that_removes_the_failure() {
    // An elliptical hole: 1 + 2 x across / along = 3, so 80 MPa gives 240 MPa against 200. It holds from a factor of 2.5 on: along 13.33 mm
    // or more (+33.3 %), across 7.5 mm or less (-25 %), or 66.67 MPa or less (-16.7 %).
    let text = "statics kt 1\nshape = elliptical hole\nhole across load = 10 mm\nhole along load = 10 mm\nnominal stress = 80 MPa\nnominal section = gross\nallowable stress = 200 MPa\nsafety factor = 1\nend of the notch\n";
    let t = folder();
    let f = t.write("hole.kt", text).to_string_lossy().into_owned();
    let (code, v, _) = run(&["advise", "kt", &f, "--change", "hole along load", "--change", "hole across load"]);
    assert_eq!(value(&v, "new hole along load"), 13.4);
    let across = value(&v, "new hole across load");
    assert!((7.48..=7.5).contains(&across), "{across}");
    assert_eq!((result(&v, "a change that makes every check pass"), code), ("PASS", 0));
    assert!(check(&v, "a change that makes every check pass")["detail"].as_str().is_some_and(|d| d.starts_with("hole across load")), "{v}");
    // The told value put into the file passes, and the one before it does not.
    for (along, want) in [("13.4", 0), ("13.3", 3)] {
        assert_eq!(typed("kt", "new.kt", &swap(text, "along load = 10", &format!("along load = {along}")), &[]).0, want);
    }
    assert_eq!(std::fs::read_to_string(&f).expect("the file"), text);
    // Within 1.2 times only the stress is enough.
    assert_eq!(run(&["advise", "kt", &f, "--change", "hole along load", "--within", "1.2"]).0, 3);
    let (code, v, _) = run(&["advise", "kt", &f, "--change", "nominal stress", "--within", "1.25"]);
    assert_eq!((value(&v, "new nominal stress"), code), (66.6, 0));
    assert_eq!(typed("advise", "x.kt", text, &["--change", "hole along load"]).0, 2, "the command has to be named");
    let power = t.write("power.kt", &swap(text, "along load = 10 mm", "along load = 1e1 mm")).to_string_lossy().into_owned();
    let (code, _, err) = run(&["advise", "kt", &power, "--change", "hole along load"]);
    assert!(code == 2 && err.contains("one number that can be scaled"), "{err}");
    let (code, _, err) = run(&["advise", "kt", &f, "--change", "title"]);
    assert!(code == 2 && err.contains("no line"), "{err}");
    let open = t.write("open.kt", &swap(text, "allowable stress = 200 MPa\n", "")).to_string_lossy().into_owned();
    assert_eq!(run(&["advise", "kt", &open, "--change", "hole along load"]).0, 5);
}

const PARTS: &str = "part,quantity,handling (s),insertion (s),moves,other material,separate,after,blocked by\ncover,1,2,4,no,no,no,base,\nbase,1,2,1,no,no,yes,,\nshaft,1,1.5,3.5,yes,no,no,base,cover\nscrew,4,1.5,6,no,no,no,cover,\nend of the parts\n";

#[test]
fn row_97_can_it_be_assembled() {
    // Time: 6 + 3 + 5 + 4 x 7.5 = 44 s. Base and shaft have to be there: 2 parts x 3 s / 44 s = 13.636 %.
    let (code, v, _) = typed("assembly-review", "p.csv", PARTS, &["--min-index", "10 percent"]);
    close(value(&v, "assembly time"), 44., 1e-12);
    close(value(&v, "assembly index"), 600. / 44., 1e-12);
    assert_eq!((value(&v, "parts"), value(&v, "least number of parts"), code), (7., 2., 0));
    // The shaft goes in before the cover that would close its way, and the screws come last.
    let lines = told(&v);
    assert!(lines.starts_with("1. base x 1\n2. shaft x 1\n3. cover x 1\n4. screw x 4") && lines.contains("[could go] screw") && !lines.contains("[could go] shaft"), "{lines}");
    assert_eq!(typed("assembly-review", "p.csv", PARTS, &["--min-index", "20 percent"]).0, 3);
    // The cover needs the shaft, and the shaft the cover: no order.
    let (code, v, _) = typed("assembly-review", "p.csv", &swap(PARTS, "yes,no,no,base,cover", "yes,no,no,cover,cover"), &["--min-index", "10 percent"]);
    assert_eq!((result(&v, "an order of assembly exists"), code), ("FAIL", 3));
    let (code, v, _) = typed("assembly-review", "p.csv", &swap(PARTS, "cover,1,2,4", "cover,1,,4"), &["--min-index", "10 percent"]);
    assert_eq!((result(&v, "assembly index"), code), ("Not checked", 5));
    refuses("assembly-review", "p.csv", &swap(PARTS, "base,cover", "base,lid"), &[], "no part of the list");
    refuses("assembly-review", "p.csv", &swap(PARTS, "end of the parts\n", ""), &[], "may be cut");
}

const PROCESSES: &str = "process,tooling cost,cost each,materials,least wall (mm),largest size (mm),tolerance (mm),source\nmilling,200,18,6061 + PA66,0.8,600,0.05,quote 12\nmoulding,9000,0.6,PA66 + ABS,1,400,0.1,quote 14\nprinting,0,25,PA66,0.7,300,0.2,quote 15\ncasting,3000,4,6061,3,800,0.5,quote 16\nend of the processes\n";

#[test]
fn row_98_a_process_for_the_part_and_the_volume() {
    let ask = |table: &str, count: &str, tolerance: &str| typed("process", "p.csv", table, &["--quantity", count, "--material", "PA66", "--wall", "2 mm", "--size", "120 mm", "--tolerance", tolerance]);
    // 100 parts: milling 200 + 1800 = 2000, moulding 9000 + 60 = 9060. They meet at 8800 / 17.4 = 505.747 parts.
    let (code, v, _) = ask(PROCESSES, "100", "0.1 mm");
    assert_eq!((value(&v, "milling, cost of all"), value(&v, "moulding, cost of all"), code), (2000., 9060., 0));
    close(value(&v, "quantity where milling and moulding cost the same"), 8800. / 17.4, 1e-12);
    assert!(told(&v).contains("[does not fit] printing: it holds 0.2 mm") && told(&v).contains("[does not fit] casting: it does not take PA66"), "{v}");
    let best = |v: &Value| check(v, "the cheapest at this quantity")["detail"].as_str().unwrap_or_default().to_string();
    assert!(best(&v).starts_with("milling: 2000"));
    assert!(best(&ask(PROCESSES, "505", "0.1 mm").1).starts_with("milling") && best(&ask(PROCESSES, "506", "0.1 mm").1).starts_with("moulding"));
    // With 0.2 mm printing joins, and is the cheapest for 10: 250 against 380.
    assert!(best(&ask(PROCESSES, "10", "0.2 mm").1).starts_with("printing: 250"));
    let (code, v, _) = ask(PROCESSES, "10", "0.01 mm");
    assert_eq!((result(&v, "a process that fits"), code), ("FAIL", 3));
    // A blank wall of the cheapest leaves the answer open; of a dearer one it does not.
    let (code, v, _) = ask(&swap(PROCESSES, "PA66,0.8,", "PA66,,"), "100", "0.1 mm");
    assert_eq!((result(&v, "the cheapest at this quantity"), code), ("Not checked", 5));
    assert_eq!(ask(&swap(PROCESSES, "ABS,1,", "ABS,,"), "100", "0.1 mm").0, 0);
    assert_eq!(ask(&swap(PROCESSES, "end of the processes\n", ""), "100", "0.1 mm").0, 2);
}

const COATING: &str = "statics coating 1\nbase = steel\nsalt spray = 200 h\nservice temperature = 80 C\nmate potential = -0.75 V\nlargest potential difference = 0.25 V\nstrength of the part = 900 MPa\nhydrogen risk from = 1000 MPa\noutside size = 19.960 mm to 19.970 mm\nlimits = 19.970 mm to 20.000 mm\ncoating = zinc nickel: base steel, salt spray 720 h, temperature 200 C, thickness 8 um to 12 um, potential -0.80 V, hydrogen yes, source sheet 7\ncoating = nickel: base steel + brass, salt spray 240 h, temperature 300 C, thickness 8 um to 12 um, potential -0.15 V, hydrogen no, source sheet 8\ncoating = thin zinc: base steel, salt spray 96 h, temperature 100 C, thickness 4 um to 6 um, potential -1.00 V, hydrogen yes, source sheet 9\nend of the coating\n";

#[test]
fn row_87_a_coating_for_the_part() {
    // 19.960 + 2 x 0.008 = 19.976 and 19.970 + 2 x 0.012 = 19.994 mm. Nickel is 0.60 V from the mate. Thin zinc gives 19.968 mm at least.
    let (code, v, _) = typed("coating", "a.coating", COATING, &[]);
    let t = told(&v);
    assert!(t.contains("zinc nickel: 19.9760 to 19.9940 mm") && t.contains("[fits] zinc nickel") && t.contains("[does not fit] nickel: 0.6 V"), "{t}");
    assert!(t.contains("[does not fit] thin zinc: 96 h of salt spray against 200 h; the coated size leaves"), "{t}");
    assert_eq!((check(&v, "a coating that fits")["detail"].as_str(), code), (Some("zinc nickel"), 0));
    // A stronger part takes no hydrogen, and then nothing fits.
    assert_eq!(typed("coating", "a.coating", &swap(COATING, "part = 900", "part = 1100"), &[]).0, 3);
    // A hole gets smaller: 20.020 - 0.024 = 19.996, 20.030 - 0.016 = 20.014.
    let hole = swap(&swap(COATING, "outside size = 19.960 mm to 19.970 mm", "hole size = 20.020 mm to 20.030 mm"), "limits = 19.970 mm to 20.000 mm", "limits = 19.996 mm to 20.014 mm");
    let (code, v, _) = typed("coating", "a.coating", &hole, &[]);
    assert!(told(&v).contains("zinc nickel: 19.9960 to 20.0140 mm") && code == 0, "{v}");
    let (code, v, _) = typed("coating", "a.coating", &swap(COATING, "temperature 200 C, ", ""), &[]);
    assert_eq!((result(&v, "a coating that fits"), code), ("Not checked", 5));
    assert_eq!(typed("coating", "a.coating", &swap(&swap(COATING, "mate potential = -0.75 V\n", ""), "largest potential difference = 0.25 V\n", ""), &[]).0, 5);
    refuses("coating", "a.coating", &swap(COATING, "temperature = 80 C", "temperature = 176 F"), &[], "degrees C");
    refuses("coating", "a.coating", &swap(COATING, "end of the coating\n", ""), &[], "may be cut");
}

const MILL: &str = "statics mill certificate 1\nordered grade = S355 J2\ncertificate grade = S355J2\nordered document = 3.1\ncertificate document = 3.1\nheat on the certificate = 48213\nheat on the piece = 48213\norder = C: at most 0.20 %\norder = yield strength: at least 355 MPa\norder = elongation: 22 % to 35 %\ncertificate = C: 0.17 %\ncertificate = Mn: 1.32 %\ncertificate = Cr: 0.05 %\ncertificate = Mo: 0.02 %\ncertificate = V: 0.03 %\ncertificate = Ni: 0.10 %\ncertificate = Cu: 0.20 %\ncertificate = yield strength: 55 ksi\ncertificate = elongation: 26 %\nmost carbon equivalent = 0.45\nend of the certificate\n";

#[test]
fn row_88_a_mill_certificate_against_the_order() {
    // 55 ksi x 6.894757293 = 379.211651 MPa. 0.17 + 1.32/6 + 0.10/5 + 0.30/15 = 0.43 %.
    let (code, v, _) = typed("mill-certificate", "a.mill", MILL, &[]);
    close(check(&v, "yield strength, at least 355 MPa")["margin"].as_f64().expect("a margin"), 379.211651 - 355., 1e-6);
    close(value(&v, "carbon equivalent"), 0.43, 1e-12);
    assert_eq!((result(&v, "elongation, at most 35 %"), result(&v, "heat number"), result(&v, "grade"), code), ("PASS", "PASS", "PASS", 0));
    let with = |a: &str, z: &str| typed("mill-certificate", "a.mill", &swap(MILL, a, z), &[]);
    for (a, z, name) in [("certificate = C: 0.17", "certificate = C: 0.21", "C, at most 0.2 %"), ("piece = 48213", "piece = 48231", "heat number"), ("certificate document = 3.1", "certificate document = 2.2", "kind of document"), ("Mn: 1.32", "Mn: 1.50", "carbon equivalent")] {
        let (code, v, _) = with(a, z);
        assert_eq!((result(&v, name), code), ("FAIL", 3), "{z}");
    }
    // What is not on the paper is not passed.
    for (a, z, name) in [("certificate = elongation: 26 %\n", "", "elongation"), ("certificate = V: 0.03 %\n", "", "carbon equivalent"), ("yield strength: 55 ksi", "yield strength: 55 %", "yield strength, at least 355 MPa"), ("heat on the piece = 48213\n", "", "heat number")] {
        let (code, v, _) = with(a, z);
        assert_eq!((result(&v, name), code), ("Not checked", 5), "{z}");
    }
    // The same sign for "not there" on both papers is no equal heat, grade or document.
    for sign in ["-", "unknown", "TBD", "n/a"] {
        let both = swap(&swap(MILL, "heat on the certificate = 48213", &format!("heat on the certificate = {sign}")), "heat on the piece = 48213", &format!("heat on the piece = {sign}"));
        let (code, v, _) = typed("mill-certificate", "a.mill", &both, &[]);
        assert_eq!((result(&v, "heat number"), code), ("Not checked", 5), "{sign}");
    }
    refuses("mill-certificate", "a.mill", &swap(MILL, "355 MPa", "355"), &[], "no unit");
    refuses("mill-certificate", "a.mill", &swap(MILL, "certificate = C: 0.17", "certificate = C: -0.17"), &[], "under 0 %");
    refuses("mill-certificate", "a.mill", &swap(MILL, "end of the certificate\n", ""), &[], "may be cut");
}

const NOTES: &str = "statics notes 1\nmaterial = 6061 plate, AMS 4027\nfeature = bore: hole, tolerance 0.021 mm\nfeature = pilot: shaft, tolerance 0.006 mm\nfinish = all over: Ra 3.2 um\nfinish = bore: Ra 0.8 um\nheat treatment = age: standard AMS 2770, hardness 95 HBW to 110 HBW, when before finish machining\ncoating = anodize: standard MIL-A-8625 type II class 2, thickness 8 um to 12 um, sizes after coating, bare pilot\nnote = break sharp edges 0.1 mm to 0.3 mm\nend of the notes\n";

#[test]
fn row_43_finish_coating_heat_treatment_and_notes() {
    let (code, v, _) = typed("notes", "a.notes", NOTES, &[]);
    assert_eq!(told(&v), "1. MATERIAL: 6061 plate, AMS 4027.\n2. SURFACE FINISH Ra 3.2 um ALL OVER UNLESS NOTED.\n3. SURFACE FINISH OF BORE: Ra 0.8 um.\n4. HEAT TREAT: AGE PER AMS 2770, 95 TO 110 HBW, BEFORE FINISH MACHINING.\n5. COATING: ANODIZE PER MIL-A-8625 type II class 2, 8 TO 12 um THICK. SIZES APPLY AFTER COATING. NO COATING ON PILOT.\n6. BREAK SHARP EDGES 0.1 MM TO 0.3 MM.");
    assert_eq!(code, 0);
    // The coating spreads a size by 2 x (12 - 8) = 8 um: within 21 um of the bore, over the 6 um of the pilot.
    for (a, z, name) in [
        (", bare pilot", "", "coating"),
        (", sizes after coating", "", "coating"),
        (", bare pilot", ", bare pilots", "coating"),
        ("standard MIL-A-8625 type II class 2, ", "", "coating"),
        ("95 HBW to 110 HBW", "95 to 110", "heat treatment"),
        (", when before finish machining", "", "heat treatment"),
        ("finish = all over: Ra 3.2 um\n", "", "finish"),
        ("finish = bore", "finish = boss", "finish"),
        ("material = 6061 plate, AMS 4027", "material = aluminium", "material"),
        ("material = 6061 plate, AMS 4027", "material = 6061 plate, TBD", "material"),
        ("standard AMS 2770", "standard TBD", "heat treatment"),
    ] {
        let (code, v, _) = typed("notes", "a.notes", &swap(NOTES, a, z), &[]);
        assert_eq!((result(&v, name), code), ("FAIL", 3), "{a} to {z}");
    }
    // Nothing said is not the same as none.
    let coat = NOTES.lines().find(|l| l.starts_with("coating")).expect("a coating");
    let (code, v, _) = typed("notes", "a.notes", &swap(NOTES, &format!("{coat}\n"), ""), &[]);
    assert_eq!((result(&v, "coating"), code), ("Not checked", 5));
    let (code, v, _) = typed("notes", "a.notes", &swap(NOTES, coat, "coating = none"), &[]);
    assert_eq!((result(&v, "coating"), told(&v).contains("COATING"), code), ("PASS", false, 0));
    refuses("notes", "a.notes", &swap(NOTES, coat, &format!("{coat}\ncoating = none")), &[], "is none, and");
    assert_eq!(result(&typed("notes", "a.notes", &swap(NOTES, "6061 plate, AMS 4027", "6061 plate,"), &[]).1, "material"), "FAIL");
    refuses("notes", "a.notes", &swap(NOTES, "Ra 0.8 um", "Ra 0.8"), &[], "no unit");
    refuses("notes", "a.notes", &swap(NOTES, "end of the notes\n", ""), &[], "may be cut");
}

#[test]
fn row_86_hardness_strength_and_tempering() {
    let (code, v, _) = run(&["hardness", "--from", "40 HRC"]);
    assert_eq!((value(&v, "HV"), value(&v, "HBW"), value(&v, "tensile strength, about"), code), (392., 371., 1255., 0));
    // 520 HV is 7 of 15 on the way from 513 to 528: 50.4667 HRC, and 481 + 7 = 488 HBW.
    let v = run(&["hardness", "--from", "520 HV"]).1;
    close(value(&v, "HRC"), 50. + 7. / 15., 1e-12);
    close(value(&v, "HBW"), 488., 1e-12);
    // 965 MPa is HRC 30. The table ends at both sides.
    assert_eq!(value(&run(&["hardness", "--from", "965 MPa"]).1, "HRC"), 30.);
    for out in ["20 HRC", "61 HRC"] {
        let (code, v, _) = run(&["hardness", "--from", out]);
        assert_eq!((result(&v, "conversion"), code), ("Not checked", 5));
    }
    // 1255 less 10 % is 1129.5, and 10 % more 1380.5.
    let limits = |least: &str, most: &str| run(&["hardness", "--from", "40 HRC", "--doubt", "10 percent", "--least-strength", least, "--most-strength", most]).0;
    assert_eq!((limits("1129 MPa", "1381 MPa"), limits("1130 MPa", "1381 MPa"), limits("1129 MPa", "1380 MPa")), (0, 3, 3));
    assert_eq!(run(&["hardness", "--from", "40 HRC", "--least-strength", "1000 MPa"]).0, 5);
    // 600 C for 1 h: 873.15 x 20 = 17463. For 2 h: 17463 / 20.30103 = 860.2026 K. At 620 C: 10^(17463 / 893.15 - 20) = 0.35658 h.
    let (code, v, _) = run(&["hardness", "--tempered", "600 C", "--for", "1 h", "--now-for", "2 h"]);
    close(value(&v, "temperature for the same hardness"), 17463. / 20.301_029_995_664 - 273.15, 1e-9);
    assert_eq!(code, 5);
    let v = run(&["hardness", "--tempered", "600 C", "--for", "1 h", "--now-at", "620 C"]).1;
    close(value(&v, "time for the same hardness"), 0.3566, 2e-3);
    assert_eq!(run(&["hardness", "--from", "40 HRX"]).0, 2);
}

#[test]
fn row_63_the_factor_of_a_stepped_shaft_is_built_in() {
    // 42 to 28 mm with a radius of 2.8 mm: h / r = 2.5, x = 2 h / D = 1/3. The fits worked by themselves: bending 1.7430085, torsion
    // 1.4125761, tension 1.8603446. Shigley reads 1.68 and 1.42 off the charts for the first two (example 7-1), within 4 %.
    let text = "statics kt 1\nshape = stepped shaft\nload = bending\nlarge size = 42 mm\nsmall size = 28 mm\nradius = 2.8 mm\nnominal stress = 100 MPa\nnominal section = net\nallowable stress = 200 MPa\nsafety factor = 1\nnotch sensitivity = 0.85\nend of the notch\n";
    let k = |v: &Value| value(v, "stress concentration factor, net section");
    let (code, v, _) = typed("kt", "a.kt", text, &[]);
    close(k(&v), 1.743008477796802, 1e-9);
    close(value(&v, "peak stress"), 174.3008477796802, 1e-9);
    close(value(&v, "fatigue factor"), 1. + 0.85 * 0.743008477796802, 1e-9);
    assert_eq!((result(&v, "peak stress"), code), ("PASS", 0));
    close(k(&v), 1.68, 0.04);
    let v = typed("kt", "a.kt", &swap(text, "bending", "torsion"), &[]).1;
    close(k(&v), 1.4125761271434571, 1e-9);
    close(k(&v), 1.42, 0.01);
    close(k(&typed("kt", "a.kt", &swap(text, "bending", "tension"), &[]).1), 1.8603446302284297, 1e-9);
    // A radius of 7 mm: h / r = 1, the other half of the fit: 1.4076667.
    close(k(&typed("kt", "a.kt", &swap(text, "radius = 2.8", "radius = 7"), &[]).1), 1.4076666666666668, 1e-9);
    // h / r = 5 is past the fit for torsion, and 0.3 mm (23.3) past the one for bending: nothing is made up.
    for off in [swap(&swap(text, "bending", "torsion"), "radius = 2.8", "radius = 1.4"), swap(text, "radius = 2.8", "radius = 0.3")] {
        let (code, v, _) = typed("kt", "a.kt", &off, &[]);
        assert_eq!((result(&v, "peak stress"), code), ("Not checked", 5));
    }
    refuses("kt", "a.kt", &swap(text, "load = bending\n", ""), &[], "\"load\" is missing");
    refuses("kt", "a.kt", &swap(text, "load = bending", "load = shear"), &[], "tension, bending or torsion");
}

/// A file of these lines about tolerances.
fn geometric(lines: &str) -> (i32, Value, String) {
    typed("geometric", "a.geometric", &format!("statics geometric 1\n{lines}\nend of the tolerances\n"), &[])
}

const LOBES: &str = "points = T: 10 0 0, 7.09228 7.09228 0, 0 10 0, -7.09228 7.09228 0, -10 0 0, -7.09228 -7.09228 0, 0 -10 0, 7.09228 -7.09228 0, 10.1 0 40, 7.19228 7.09228 40, 0.1 10 40, -6.99228 7.09228 40, -9.9 0 40, -6.99228 -7.09228 40, 0.1 -10 40, 7.19228 -7.09228 40";

#[test]
fn row_32_form_tolerances() {
    // Straightness: the line through (10, 0.03) and (30, 0.05) leaves (20, 0.01) 0.03 under it, the least of the six lines; end to end gives 0.0367.
    let line = "tolerance = T: kind straightness, zone 0.035 mm, size tolerance 0.1 mm\npoints = T: 0 0, 10 0.03, 20 0.01, 30 0.05";
    let (code, v, _) = geometric(line);
    close(value(&v, "T, actual zone"), 0.03, 1e-5);
    assert_eq!((result(&v, "T, callout"), result(&v, "T, measured"), code), ("PASS", "PASS", 0));
    assert_eq!(geometric(&swap(line, "zone 0.035", "zone 0.029")).0, 3);
    // Flatness: a saddle of 0.04 mm lies between two planes that hold two corners each. A tilted plane is flat: only its middle, 0.01 high, counts.
    let flat = "tolerance = T: kind flatness, zone 0.04 mm\npoints = T: 0 0 0, 50 0 0.04, 0 50 0.04, 50 50 0";
    let (code, v, _) = geometric(flat);
    close(value(&v, "T, actual zone"), 0.04, 1e-9);
    assert_eq!(code, 0);
    let v = geometric("tolerance = T: kind flatness, zone 0.02 mm\npoints = T: 0 0 0, 50 0 0.5, 0 50 1, 50 50 1.5, 25 25 0.76").1;
    close(value(&v, "T, actual zone"), 0.01 / 1.0005f64.sqrt(), 1e-6);
    // Circularity: eight lobes from 10 to 10.03 mm, wherever the centre is.
    let round = "tolerance = T: kind circularity, zone 0.03001 mm\npoints = T: 13 -2, 10.09228 5.09228, 3 8, -4.09228 5.09228, -7 -2, -4.09228 -9.09228, 3 -12, 10.09228 -9.09228";
    let (code, v, _) = geometric(round);
    close(value(&v, "T, actual zone"), 0.03, 1e-3);
    assert_eq!(code, 0);
    assert_eq!(geometric(&swap(round, "0.03001", "0.029")).0, 3);
    // Cylindricity: the same lobes at two heights on an axis that leans.
    let (code, v, _) = geometric(&format!("tolerance = T: kind cylindricity, zone 0.04 mm\n{LOBES}"));
    close(value(&v, "T, actual zone"), 0.03, 0.01);
    assert_eq!(code, 0);
    assert_eq!(geometric(&format!("tolerance = T: kind cylindricity, zone 0.02 mm\n{LOBES}")).0, 3);
    // All at one height an oval would pass as a leaning cylinder.
    let (code, _, err) = geometric("tolerance = T: kind cylindricity, zone 0.04 mm\npoints = T: 10 0 0, 7 7 0, 0 10.2 0, -7 7 0, -10 0 0, -7 -7 0, 0 -10.2 0, 7 -7 0");
    assert!(code == 2 && err.contains("one height"), "{err}");
    let (code, v, _) = geometric("tolerance = T: kind flatness, zone 0.02 mm\npoints = T: 0 0 0, 10 0.01 0.1, 20 0 0.2, 30 0.01 0.3");
    assert_eq!((result(&v, "T, measured"), code), ("Not checked", 5));
    // Form takes no datum, and has to be under the tolerance of the size. A wrong callout is not measured against.
    for (a, z) in [("size tolerance 0.1 mm", "datum A"), ("size tolerance 0.1 mm", "size tolerance 0.03 mm")] {
        let (code, v, _) = geometric(&swap(line, a, z));
        assert_eq!((result(&v, "T, callout"), result(&v, "T, measured"), code), ("FAIL", "Not checked", 3));
    }
    assert_eq!(geometric("tolerance = T: kind flatness, zone 0.04 mm").0, 5);
    let (code, _, err) = geometric("tolerance = T: kind flatness, zone 0.04 mm\npoints = U: 0 0 0, 1 0 0, 0 1 0, 1 1 0");
    assert!(code == 2 && err.contains("no tolerance named"), "{err}");
    refuses("geometric", "a.geometric", &format!("statics geometric 1\n{line}\n"), &[], "may be cut");
}

/// Three points always lie in a plane and on a circle, so a fourth that repeats one of them shows nothing.
#[test]
fn row_32_a_point_that_is_there_twice_is_one_point() {
    let measured = |lines: &str| { let (code, v, _) = geometric(lines); (result(&v, "T, measured").to_string(), code) };
    let open = ("Not checked".to_string(), 5);
    let holds = ("PASS".to_string(), 0);
    assert_eq!(measured("tolerance = T: kind flatness, zone 0.02 mm\npoints = T: 0 0 0, 50 0 0.5, 0 50 1, 0 50 1"), open);
    assert_eq!(measured("tolerance = T: kind circularity, zone 0.02 mm\npoints = T: 10 0, 0 11, -10 0, 10 0"), open);
    let level = "tolerance = T: kind parallelism, zone 0.02 mm, datum A\ndirection = T: 0 0 1\npoints = T: 10 10 5";
    assert_eq!(measured(&format!("{level}, 10 10 5, 10 10 5, 10 10 5")), open);
    // The machine never gives the same spot twice to the last digit: 0.001 mm beside it is no other place.
    assert_eq!(measured(&format!("{level}, 10.001 10 5, 10 10.001 5.001, 10.001 10.001 5")), open);
    assert_eq!(measured("tolerance = T: kind circularity, zone 0.02 mm\npoints = T: 10 0, 0 11, -10 0, 10 0.001"), open);
    // Five points on 40 degrees of a circle of 10 mm say nothing of the rest of it. An arc that is out of the zone by itself still fails.
    let arc = "tolerance = T: kind circularity, zone 0.02 mm\npoints = T: 10 0, 9.84808 1.73648, 9.39693 3.42020, 8.66025 5, 7.66044 6.42788";
    assert_eq!(measured(arc), open);
    // 0.5 mm of height between two places is over the zone, however few they are.
    assert_eq!(measured(&format!("{level}, 40 10 5.5, 10 10 5, 10 10 5")), ("FAIL".to_string(), 3));
    // A closed round of a good circle, and four places on a level face.
    assert_eq!(measured("tolerance = T: kind circularity, zone 0.02 mm\npoints = T: 10 0, 0 10, -10 0, 0 -10, 10 0"), holds);
    assert_eq!(measured(&format!("{level}, 40 10 5.01, 10 40 5, 40 40 5.01")), holds);
}

#[test]
fn row_33_orientation_tolerances() {
    let to = |kind: &str, zone: &str, points: &str| geometric(&format!("tolerance = T: kind {kind}, zone {zone} mm, datum A\ndirection = T: 0 0 1\npoints = T: {points}"));
    // Parallel to z = 0: from 0.01 to 0.05 mm, though the face itself is flatter than that.
    let (code, v, _) = to("parallelism", "0.04", "0 0 0.01, 50 0 0.03, 0 50 0.03, 50 50 0.05");
    close(value(&v, "T, actual zone"), 0.04, 1e-9);
    assert_eq!(code, 0);
    assert_eq!(to("parallelism", "0.039", "0 0 0.01, 50 0 0.03, 0 50 0.03, 50 50 0.05").0, 3);
    // Square to z = 0: seen from above (0, 0), (50, 0.02), (0, 0.04), (50, 0.06), so 0.04 mm between two upright planes that may turn.
    let (code, v, _) = to("perpendicularity", "0.05", "0 0 0, 50 0.02 0, 0 0.04 30, 50 0.06 30");
    close(value(&v, "T, actual zone"), 0.04, 1e-6);
    assert_eq!(code, 0);
    // One sweep up a face that leans by 0.3 mm in 30: the zone could turn along with it, so nothing is passed.
    let (code, v, _) = to("perpendicularity", "0.05", "0 0 0, 0.1 0 10, 0.2 0 20, 0.3 0 30");
    assert_eq!((result(&v, "T, measured"), code), ("Not checked", 5));
    // An axis: (0, 0), (0.03, 0), (0, 0.04) lie in a circle of 0.05 mm.
    let (code, v, _) = to("perpendicularity, of axis", "0.049", "0 0 0, 0.03 0 10, 0 0.04 20");
    close(value(&v, "T, actual zone"), 0.05, 1e-6);
    assert_eq!(code, 3);
    // A datum along x: the same points with their places changed round.
    let v = geometric("tolerance = T: kind parallelism, zone 0.1 mm, datum A\ndirection = T: 2 0 0\npoints = T: 0.01 0 0, 0.03 50 0, 0.03 0 50, 0.05 50 50").1;
    close(value(&v, "T, actual zone"), 0.04, 1e-9);
    // A face at 30 deg to the datum, 50 x 50 mm. 0.03 mm that rises along its slope stays; 0.03 mm across it goes, as the zone may turn about the datum.
    let slope = |zone: &str, points: &str| geometric(&format!("tolerance = T: kind angularity, zone {zone} mm, datum A, angle 30 deg\ndirection = T: 0 0 1\npoints = T: {points}"));
    let along = "0 0 0, 43.3162702 0 -24.9740192, 0 50 0, 43.3162702 50 -24.9740192";
    let (code, v, _) = slope("0.031", along);
    close(value(&v, "T, actual zone"), 0.03, 1e-3);
    assert_eq!((code, slope("0.02", along).0), (0, 3));
    let (code, v, _) = slope("0.01", "0 0 0, 43.3012702 0 -25, 0.015 50 0.0259808, 43.3162702 50 -24.9740192");
    assert!(value(&v, "T, actual zone") < 1e-3 && code == 0, "{v}");
    // Orientation without a datum is no callout, and without the direction of the datum nothing is measured.
    let (code, v, _) = geometric("tolerance = T: kind parallelism, zone 0.1 mm\npoints = T: 0 0 0, 1 0 0, 0 1 0, 1 1 0");
    assert_eq!((result(&v, "T, callout"), code), ("FAIL", 3));
    let (code, _, err) = geometric("tolerance = T: kind parallelism, zone 0.1 mm, datum A\npoints = T: 0 0 0, 1 0 0, 0 1 0, 1 1 0");
    assert!(code == 2 && err.contains("enter direction"), "{err}");
}

#[test]
fn row_35_profile_of_a_line_and_of_a_surface() {
    // Zone 0.2 mm, half outside: 0.08 out uses 0.8 of its side and 0.05 in uses 0.5, so a zone of 0.16 mm would just do.
    let text = "tolerance = T: kind profile of a surface, zone 0.2 mm, datum A+B+C\ndeviations = T: 0.02, -0.05, 0.08, 0.00";
    let (code, v, _) = geometric(text);
    close(value(&v, "T, actual zone"), 0.16, 1e-12);
    assert_eq!((result(&v, "T, measured"), code), ("PASS", 0));
    // 0.05 mm of it outside: 0.08 is too far out. All of it inside: every point has to be in.
    for outside in ["0.05 mm", "0 mm"] {
        assert_eq!(geometric(&swap(text, "zone 0.2 mm,", &format!("zone 0.2 mm, outside {outside},"))).0, 3);
    }
    // 0.16 mm outside and 0.04 inside: now 0.05 in is too far.
    assert_eq!(geometric(&swap(text, "zone 0.2 mm,", "zone 0.2 mm, outside 0.16 mm,")).0, 3);
    let line = swap(text, "profile of a surface", "profile of a line");
    assert_eq!(geometric(&line).0, 0);
    // With no datum the zone may be moved onto the points, so points outside are not yet a failure.
    let free = swap(&line, ", datum A+B+C", "");
    assert_eq!((geometric(&free).0, geometric(&swap(&free, "0.08", "0.18")).0, geometric(&swap(&line, "0.08", "0.18")).0), (0, 5, 3));
    let (code, v, _) = geometric(&swap(text, "zone 0.2 mm,", "zone 0.2 mm, outside 0.3 mm,"));
    assert_eq!((result(&v, "T, callout"), code), ("FAIL", 3));
    assert_eq!(geometric("tolerance = T: kind profile of a line, zone 0.2 mm, datum A").0, 5);
}

#[test]
fn row_36_circular_and_total_runout() {
    // Three circles that move 0.02, 0.03 and 0.01 mm. All together the needle goes from 0.00 to 0.06 mm: a taper that circular runout does not see.
    let text = "tolerance = T: kind circular runout, zone 0.03 mm, datum A\nreadings = T: 0.00 0.01 0.02 0.01, 0.02 0.05 0.03 0.04, 0.05 0.06 0.06 0.05";
    let (code, v, _) = geometric(text);
    close(value(&v, "T, actual zone"), 0.03, 1e-9);
    assert_eq!((result(&v, "T, measured"), code), ("PASS", 0));
    assert!(told(&v).contains("0.02, 0.03, 0.01 mm"));
    let total = swap(text, "circular runout", "total runout");
    let (code, v, _) = geometric(&total);
    close(value(&v, "T, actual zone"), 0.06, 1e-9);
    assert_eq!((result(&v, "T, measured"), code), ("FAIL", 3));
    assert_eq!(geometric(&swap(&total, "zone 0.03", "zone 0.06")).0, 0);
    let (code, v, _) = geometric(&swap(text, ", datum A", ""));
    assert_eq!((result(&v, "T, callout"), code), ("FAIL", 3));
    let (code, _, err) = geometric("tolerance = T: kind total runout, zone 0.03 mm, datum A\nreadings = T: 0.00 0.01 0.02 0.01");
    assert!(code == 2 && err.contains("two circles"), "{err}");
    let (code, _, err) = geometric("tolerance = T: kind circular runout, zone 0.03 mm, datum A\nreadings = T: 0.00 0.01 0.02");
    assert!(code == 2 && err.contains("fewer than four"), "{err}");
}

const DATUMS: &str = "statics datums 1\nfeature = base: kind plane, direction 0 0 1, at 0 0 0, span 60 mm, mates yes, tolerance 0.05 mm\nfeature = top: kind plane, direction 0 0 1, at 0 0 30, span 80 mm, mates no, tolerance 0.05 mm\nfeature = bore: kind hole, direction 0 0 1, at 20 20 0, span 12 mm, mates yes, tolerance 0.05 mm\nfeature = pin: kind pin, direction 0 0 1, at 80 20 0, span 10 mm, mates yes, tolerance 0.05 mm\nfeature = side: kind plane, direction 1 0 0, at 0 0 0, span 30 mm, mates no\nfeature = small: kind hole, direction 0 0 1, at 50 50 0, span 8 mm, mates no\nfeature = journal: kind pin, direction 0 0 1, at 20 20 40, span 9 mm, mates no\n";

#[test]
fn row_30_datums_chosen_for_a_part() {
    let ask = |more: &str| typed("datums", "a.datums", &format!("{DATUMS}{more}end of the datums\n"), &[]);
    // The base holds z, rx, ry; the bore then x and y; the pin beside it the last turn. The top is wider, but does not mate.
    let (code, v, _) = ask("locks = x y z rx ry rz\n");
    let name = "a datum frame that holds what is asked";
    assert!(told(&v).starts_with("1. base (plane): adds 3, it mates; give it a flatness\n2. bore (hole): adds 2, it mates; give it a position to the datums before it\n3. pin (pin): adds 1,"), "{v}");
    assert!(check(&v, name)["detail"].as_str().is_some_and(|d| d == "base | bore | pin; nothing is free"), "{v}");
    assert_eq!((value(&v, "movements held"), code), (6., 0));
    // With no need for the turn about z two are enough, and for z alone the base.
    assert!(check(&ask("locks = x y z\n").1, name)["detail"].as_str().is_some_and(|d| d.starts_with("base | bore;")));
    assert!(check(&ask("locks = z rx ry\n").1, name)["detail"].as_str().is_some_and(|d| d == "base; free or held only in part: x y rz"));
    // Without the pin only the side can stop the turn, and it does not mate: that is said and not passed.
    let less = |text: &str, gone: &str| text.lines().filter(|l| !l.starts_with(&format!("feature = {gone}:"))).map(|l| format!("{l}\n")).collect::<String>();
    let (code, v, _) = typed("datums", "a.datums", &format!("{}locks = x y z rx ry rz\nend of the datums\n", less(DATUMS, "pin")), &[]);
    assert_eq!((result(&v, name), code), ("Not checked", 5));
    // Planes with one normal can never hold x.
    let two: String = DATUMS.lines().take(3).map(|l| format!("{l}\n")).collect();
    assert_eq!(typed("datums", "a.datums", &format!("{two}locks = x\nend of the datums\n"), &[]).0, 3);
    let (code, _, err) = ask("locks = x q\n");
    assert!(code == 2 && err.contains("not \"q\""), "{err}");
}

#[test]
fn row_31_datum_scheme_and_feature_control_frames_reviewed() {
    let name = "T, datums and callout";
    let ask = |callout: &str| {
        let (code, v, _) = typed("datums", "a.datums", &format!("{DATUMS}callout = T: {callout}\nend of the datums\n"), &[]);
        (result(&v, name).to_string(), check(&v, name)["detail"].as_str().unwrap_or_default().to_string(), code)
    };
    for good in ["kind position, zone 0.2 mm, modifier MMC, of small, datums base+bore+pin", "kind perpendicularity, zone 0.1 mm, of bore, datums base", "kind flatness, zone 0.05 mm, of base", "kind total runout, zone 0.05 mm, of journal, datums bore", "kind circular runout, zone 0.05 mm, of top, datums bore", "kind perpendicularity, zone 0.1 mm, of side, datums base", "kind parallelism, zone 0.1 mm, of top, datums base", "kind profile, zone 0.2 mm, of side"] {
        assert_eq!((ask(good).0.as_str(), ask(good).2), ("PASS", 0), "{good}: {}", ask(good).1);
    }
    for (bad, word) in [
        // The base alone leaves x and y open; base and bore leave the turn, which moves a hole that is not on the axis.
        ("kind position, zone 0.2 mm, of small, datums base", "do not fix the place"),
        ("kind position, zone 0.2 mm, of small, datums base+bore", "do not fix the place"),
        ("kind position, zone 0.2 mm, of small, datums base+top+bore", "top adds nothing"),
        ("kind position, zone 0.2 mm, of small", "names no datum"),
        ("kind position, zone 0.2 mm, of side, datums base+bore+pin", "feature of size"),
        ("kind position, zone 0.02 mm, of small, datums base+bore+pin", "looser than"),
        ("kind position, zone 0.2 mm, of small, datums base+bore+Q", "on no feature"),
        ("kind flatness, zone 0.05 mm, of base, datums bore", "takes no datum"),
        ("kind flatness, zone 0.05 mm, of bore", "does not go with"),
        ("kind parallelism, zone 0.1 mm, modifier MMC, of top, datums base", "material modifier"),
        ("kind circular runout, zone 0.1 mm, of pin, datums base", "about an axis"),
        ("kind perpendicularity, zone 0.1 mm, of base, datums base", "to itself"),
        // The pin stands 60 mm beside the bore; the side is square to the base and the small hole too.
        ("kind total runout, zone 0.05 mm, of pin, datums bore", "neither goes round"),
        ("kind parallelism, zone 0.1 mm, of side, datums base", "does not stand parallel"),
        ("kind parallelism, zone 0.1 mm, of small, datums base", "does not stand parallel"),
        ("kind perpendicularity, zone 0.1 mm, of small, datums bore", "does not stand square"),
    ] {
        let (say, why, code) = ask(bad);
        assert!(say == "FAIL" && code == 3 && why.contains(word), "{bad}: {say}, {why}");
    }
    // A datum with no tolerance of its own is not passed.
    assert_eq!(ask("kind position, zone 0.2 mm, of small, datums base+bore+side").2, 5);
    let (code, _, err) = typed("datums", "a.datums", &format!("{DATUMS}callout = T: kind position, zone 0.2 mm, of nothing, datums base\nend of the datums\n"), &[]);
    assert!(code == 2 && err.contains("no feature \"nothing\""), "{err}");
}

/// A PDF of one page of 800 x 600 points with these words (from the left, from the bottom, size 10), its text packed as CAD programs do.
fn pdf(words: &[(f64, f64, &str)], font: &str, more: &str) -> Vec<u8> {
    use std::io::Write;
    let text: String = words.iter().map(|(x, y, t)| format!("BT /F1 10 Tf {x} {y} Td {t} Tj ET\n")).collect::<String>() + more;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(text.as_bytes()).expect("packs");
    let packed = z.finish().expect("packs");
    let mut out = format!("%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 800 600] >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 4 0 R >> /XObject << /Im 6 0 R >> >> /Contents 5 0 R >>\nendobj\n4 0 obj\n{font}\nendobj\n5 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n", packed.len()).into_bytes();
    out.extend(packed);
    out.extend(b"\nendstream\nendobj\n6 0 obj\n<< /Subtype /Image /Length 1 >>\nstream\n0\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
    out
}

const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const WORDS: [(f64, f64, &str); 6] = [
    (80., 540., "(INTERPRET PER ASME Y14.5-2018)"),
    (80., 520., "(ALL SIZES IN MM. THIRD ANGLE PROJECTION)"),
    (80., 500., "(BREAK SHARP)"),
    (80., 488., "(EDGES 0.2 MAX)"),
    (400., 300., "(\\330 12 \\261 0.05)"),
    (600., 60., "<424B542D313030>"),
];

/// How many pieces of text the first page has, and how many are not read.
fn quarter_pages(b: &[u8]) -> (usize, usize) {
    let p = statics::pdf::read(b).expect("a PDF");
    (p[0].cells.len(), p[0].unread)
}

#[test]
fn row_28_a_pdf_drawing_read_marked_up_and_checked() {
    let t = folder();
    let f = t.0.join("a.pdf");
    std::fs::write(&f, pdf(&WORDS, HELVETICA, "")).expect("written");
    let f = f.to_string_lossy().into_owned();
    // 80 of 800 points from the left is 0.10; 540 of 600 from the bottom is 0.10 from the top. \330 and \261 are the signs for diameter and plus or minus.
    let (code, v, _) = run(&["drawing", &f, "--must", "break sharp edges + bkt-100"]);
    let words = told(&v);
    assert!(words.contains("[page 1, 0.10 0.10] INTERPRET PER ASME Y14.5-2018") && words.contains("[page 1, 0.50 0.50] Ø 12 ± 0.05") && words.contains("BKT-100"), "{words}");
    assert_eq!((result(&v, "it says \"break sharp edges\""), result(&v, "the words of the drawing were read"), code), ("PASS", "PASS", 0));
    let (code, v, _) = run(&["drawing", &f, "--must", "RoHS"]);
    assert_eq!((result(&v, "it says \"rohs\""), code), ("FAIL", 3));
    // A mark, seen as open, then done. The drawing itself stays as it was.
    let before = std::fs::read(&f).expect("read");
    let (code, v, _) = run(&["drawing", &f, "--mark", "Tolerance too tight?", "--page", "1", "--box", "0.48 0.48 0.60 0.52", "--by", "Checker"]);
    assert_eq!(code, 0, "{v}");
    let id = told(&v).split_whitespace().nth(1).expect("an id").to_string();
    let (code, v, _) = run(&["drawing", &f]);
    assert_eq!((result(&v, "every mark is done"), code), ("FAIL", 3));
    assert!(told(&v).contains(&format!("[mark {id}, page 1, 0.48 0.48 0.6 0.52] Checker: Tolerance too tight? (open)")), "{v}");
    assert_eq!(run(&["drawing", &f, "--done", &id, "--by", "Designer"]).0, 0);
    let (code, v, _) = run(&["drawing", &f]);
    assert_eq!((result(&v, "every mark is done"), code), ("PASS", 0));
    assert_eq!(std::fs::read(&f).expect("read"), before);
    assert_eq!(run(&["drawing", &f, "--mark", "x", "--page", "2", "--box", "0 0 1 1", "--by", "C"]).0, 2);
    // A picture on the page, or letters that the file does not tell: a word that is not found is not called missing.
    let own = "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Own /FontDescriptor << /Flags 4 /FontFile2 6 0 R >> >>";
    for (n, bytes) in [pdf(&WORDS, HELVETICA, "/Im Do\n"), pdf(&WORDS, own, ""), pdf(&[], HELVETICA, "")].iter().enumerate() {
        let g = t.0.join(format!("open{n}.pdf"));
        std::fs::write(&g, bytes).expect("written");
        let (code, v, _) = run(&["drawing", &g.to_string_lossy(), "--must", "RoHS"]);
        assert_eq!((result(&v, "it says \"rohs\""), result(&v, "the words of the drawing were read"), code), ("Not checked", "Not checked", 5), "{n}");
    }
    // Another table of letters has another sign at 261, and a stamp that lies on the page is not read.
    let mac = HELVETICA.replace("WinAnsi", "MacRoman");
    let mut stamped = pdf(&WORDS, HELVETICA, "");
    let at = stamped.windows(9).position(|w| w == b"/Contents").expect("the page");
    stamped.splice(at..at, b"/Annots [<< /Type /Annot /Subtype /FreeText >>] ".iter().copied());
    assert_eq!(quarter_pages(&pdf(&WORDS, &mac, "")), (6, 1));
    assert_eq!(quarter_pages(&pdf(&WORDS, HELVETICA, "")), (6, 0));
    assert_eq!(quarter_pages(&stamped), (6, 1));
    // A font set between q and Q is gone after it: the words behind are read with the one from before.
    assert_eq!(quarter_pages(&pdf(&WORDS, HELVETICA, "q /None 10 Tf Q BT 80 200 Td (KEPT) Tj ET\n")), (7, 0));
    // A cut file, a locked one, and one that is no PDF.
    let whole = pdf(&WORDS, HELVETICA, "");
    let locked = String::from_utf8_lossy(&pdf(&[], HELVETICA, "")).replace("/Root 1 0 R", "/Root 1 0 R /Encrypt 9 0 R").into_bytes();
    for (bytes, word) in [(whole[..whole.len() - 40].to_vec(), "may be cut"), (locked, "locked"), (b"hello".to_vec(), "not a PDF")] {
        let g = t.0.join("bad.pdf");
        std::fs::write(&g, bytes).expect("written");
        let (code, _, err) = run(&["drawing", &g.to_string_lossy()]);
        assert!(code == 2 && err.contains(word), "{word}: {code} {err}");
    }
}

#[test]
fn row_42_the_edition_of_the_standard_and_the_angle_of_projection() {
    let t = folder();
    let ask = |line: &str, more: &[&str]| {
        let f = t.0.join("a.pdf");
        std::fs::write(&f, pdf(&[(80., 540., &format!("({line})"))], HELVETICA, "")).expect("written");
        let f = f.to_string_lossy().into_owned();
        let mut args = vec!["drawing", f.as_str()];
        args.extend(more);
        let v = run(&args);
        (v.0, v.1)
    };
    let (name, angle) = ("standard and its edition", "angle of projection");
    for (line, says) in [("DIM AND TOL PER ASME Y14.5M-1994", "ASME Y14.5-1994"), ("ASME Y14.5 - 2009", "ASME Y14.5-2009"), ("ASME Y14.5-2018 APPLIES", "ASME Y14.5-2018"), ("TOLERANCING ISO 8015:2011", "ISO 8015-2011")] {
        let v = ask(line, &[]).1;
        assert_eq!((result(&v, name), check(&v, name)["detail"].as_str()), ("PASS", Some(says)), "{line}");
    }
    // No year, another standard of the same family, or none: not told. Two editions, or both worlds: wrong.
    for (line, say) in [("ASME Y14.5", "Not checked"), ("ASME Y14.5.1M-1994", "Not checked"), ("SEE NOTES 2018", "Not checked"), ("Y14.5M-1994 AND Y14.5-2018", "FAIL"), ("ASME Y14.5-2018, ISO 1101:2017", "FAIL"), ("ISO 1101:2012 AND ISO 1101:2017", "FAIL")] {
        assert_eq!(result(&ask(line, &[]).1, name), say, "{line}");
    }
    for (line, say) in [("THIRD ANGLE PROJECTION", "PASS"), ("1ST ANGLE", "PASS"), ("FIRST ANGLE, THIRD ANGLE", "FAIL"), ("ANGLE 30", "Not checked")] {
        assert_eq!(result(&ask(line, &[]).1, angle), say, "{line}");
    }
    let whole = "ASME Y14.5-2018, THIRD ANGLE, ALL SIZES IN MM";
    assert_eq!(ask(whole, &["--expect", "ASME Y14.5-2018 + third angle"]).0, 0);
    let (code, v) = ask(whole, &["--expect", "ASME Y14.5-2009 + first angle"]);
    assert_eq!((result(&v, "it follows asme y14.5-2009"), result(&v, "it follows first angle"), code), ("FAIL", "FAIL", 3));
    assert_eq!(ask(whole, &["--expect", "DIN 7168"]).0, 2);
}

/// Two plates and one post in an assembly, as a STEP file.
fn small_assembly(plates: usize) -> String {
    use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
    let pieces = [Piece { name: "PL-10", size: [100., 50., 10.], density: None }, Piece { name: "PO-20", size: [10., 10., 40.], density: None }];
    let mut puts = vec![Put { piece: 1, at: [45., 20., 10.], z: [0., 0., 1.], x: [1., 0., 0.] }];
    puts.extend((0..plates).map(|i| Put { piece: 0, at: [0., 0., 50. * i as f64], z: [0., 0., 1.], x: [1., 0., 0.] }));
    boxes(&pieces, &[Group { name: "FR-1", puts }])
}

const TABLE: [(f64, f64, &str); 14] = [
    (80., 540., "(FRAME FR-1)"),
    (500., 120., "(ITEM)"), (540., 120., "(PART NO.)"), (640., 120., "(REV)"), (700., 120., "(QTY)"),
    (500., 100., "(1)"), (540., 100., "(PL-10)"), (640., 100., "(B)"), (700., 100., "(2)"),
    (500., 80., "(2)"), (540., 80., "(PO-20)"), (640., 80., "(A)"), (700., 80., "(1)"),
    (540., 40., "(SHEET 1 OF 1)"),
];

#[test]
fn row_105_drawing_model_and_parts_list_agree() {
    let t = folder();
    let ask = |words: &[(f64, f64, &str)], step: &str, parts: &str| {
        std::fs::write(t.0.join("a.pdf"), pdf(words, HELVETICA, "")).expect("written");
        t.write("a.step", step);
        t.write("a.csv", parts);
        let f = |n: &str| t.0.join(n).to_string_lossy().into_owned();
        let v = run(&["agree", &f("a.pdf"), &f("a.step"), &f("a.csv")]);
        assert!(v.0 != 2, "{}", v.2);
        (v.0, v.1)
    };
    let list = "Part Number,Rev,Qty\nPL-10,B,2\nPO-20,A,1\n";
    let (code, v) = ask(&TABLE, &small_assembly(2), list);
    assert_eq!((result(&v, "PL-10"), result(&v, "PO-20"), value(&v, "parts named in any of the three"), code), ("PASS", "PASS", 2., 0));
    // One side after the other says something else.
    let changed = |i: usize, to: &'static str| { let mut w = TABLE; w[i].2 = to; w };
    for (words, plates, parts, part, why) in [
        (TABLE, 3, list, "PL-10", "model 3"),
        (TABLE, 2, "Part Number,Rev,Qty\nPL-10,B,4\nPO-20,A,1\n", "PL-10", "parts list 4"),
        // The item number 2 is not taken for a quantity of 2.
        (changed(12, "(3)"), 2, list, "PO-20", "drawing 3"),
        (changed(7, "(C)"), 2, list, "PL-10", "other revisions: parts list B, model nothing, drawing C"),
        (TABLE, 2, "Part Number,Rev,Qty\nPL-10,B,2\n", "PO-20", "not in the parts list"),
        (TABLE, 2, "Part Number,Rev,Qty\nPL-10,B,2\nPO-20,A,1\nHW-1,A,8\n", "HW-1", "not in the model and the drawing"),
        (changed(10, "(PO-21)"), 2, list, "PO-21", "not in the parts list and the model"),
    ] {
        let (code, v) = ask(&words, &small_assembly(plates), parts);
        assert_eq!((result(&v, part), code), ("FAIL", 3), "{why}");
        assert!(check(&v, part)["detail"].as_str().is_some_and(|d| d.contains(why)), "{why}: {v}");
    }
    // A quantity as required is a line without a number: not passed, and no part is called missing.
    let (code, v) = ask(&changed(8, "(AR)"), &small_assembly(2), list);
    assert_eq!((result(&v, "PL-10"), result(&v, "PO-20"), code), ("Not checked", "PASS", 5));
    // Two pounds of a plate are not two plates. Before, the unit column was not looked at and this passed.
    for parts in ["Part Number,Rev,Qty,Unit\nPL-10,B,2,LB\nPO-20,A,1,EA\n", "Part Number,Rev,Qty\nPL-10,B,2 lb\nPO-20,A,1 EA\n"] {
        let (code, v) = ask(&TABLE, &small_assembly(2), parts);
        assert_eq!((result(&v, "PL-10"), result(&v, "PO-20"), code), ("Not checked", "PASS", 5), "{v}");
        assert!(check(&v, "PL-10")["detail"].as_str().is_some_and(|d| d.contains("in LB, not in pieces")), "{v}");
    }
    // A plate on two lines, 1 EA and 1 PCS, or 1 EA and 1 with a blank, is two pieces. Another count is still told, and a pound is still no piece.
    for (other, say, code) in [("1,PCS", "PASS", 0), ("1,", "PASS", 0), ("1,ea", "PASS", 0), ("2,PCS", "FAIL", 3), ("1,LB", "Not checked", 5)] {
        let parts = format!("Level,Part Number,Rev,Qty,Unit\n1,FR-1,,1,EA\n2,PL-10,B,1,EA\n2,PO-20,A,1,EA\n2,PL-10,B,{other}\n");
        let (got, v) = ask(&TABLE, &small_assembly(2), &parts);
        assert_eq!((result(&v, "PL-10"), result(&v, "PO-20"), got), (say, "PASS", code), "{other}: {v}");
    }
    // Right after the mass, the unit is that of the mass. A unit that no mass has can only be that of the quantity.
    for (head, unit, say, code) in [("Mass", "kg", "PASS", 0), ("Weight (lb)", "LB", "PASS", 0), ("Mass", "ft", "Not checked", 5)] {
        let parts = format!("Part Number,Rev,Qty,{head},Unit\nPL-10,B,2,0.39,{unit}\nPO-20,A,1,0.01,{unit}\n");
        let (got, v) = ask(&TABLE, &small_assembly(2), &parts);
        assert_eq!((result(&v, "PL-10"), got), (say, code), "{head} {unit}: {v}");
    }
    // No table on the drawing: the other two are still held against each other, and the whole is not passed.
    let (code, v) = ask(&TABLE[..1], &small_assembly(2), list);
    assert_eq!((result(&v, "a table of parts on the drawing"), result(&v, "PL-10"), code), ("Not checked", "PASS", 5));
}

#[test]
fn row_9_standard_parts_picked_with_their_order_numbers() {
    let t = folder();
    let list = t.write("s.csv", "part,supplier,order number,price\nM6 x 25 ISO 4762,Bolt House,BH-1,0.12\nM6 x 25 ISO 4762,Fast Co,F-9,0.10\nM6 ISO 4032,Bolt House,BH-2,0.03\nM6 ISO 7089,Bolt House,BH-3,0.02\nBearing 608,Ball Co,B-608,1.50\nend of the suppliers\n").to_string_lossy().into_owned();
    // 10 mm of grip, two washers of 1.6, a nut of 5.2 and two pitches of 1 mm: 20.4 mm, and the next length sold is 25.
    let (code, v, _) = run(&["pick", "m6 socket", "--grip", "10 mm", "--suppliers", &list]);
    close(value(&v, "least length"), 20.4, 1e-12);
    assert_eq!((value(&v, "length"), code), (25., 0));
    // 0.10 + 0.03 + 2 x 0.02, with the cheaper offer for the screw.
    close(value(&v, "price of the set"), 0.17, 1e-12);
    assert!(check(&v, "order number of M6 x 25 ISO 4762")["detail"].as_str().is_some_and(|d| d == "Fast Co F-9, 0.1 each"));
    assert!(told(&v).contains("1 x M6 x 25 ISO 4762 (Socket head screw): Thread 6 mm") && told(&v).contains("2 x M6 ISO 7089"), "{v}");
    // 9.6 mm less grip is 20 mm to the last digit; a hair more is not.
    assert_eq!(value(&run(&["pick", "m6 socket", "--grip", "9.6 mm"]).1, "length"), 20.);
    assert_eq!(value(&run(&["pick", "m6 socket", "--grip", "9.7 mm"]).1, "length"), 25.);
    // A ball bearing: 8 x 22 x 7 mm.
    let (code, v, _) = run(&["pick", "608", "--suppliers", &list]);
    assert!(told(&v).contains("Shaft 8 mm, Outside 22 mm, Width 7 mm") && code == 0, "{v}");
    // Not on the list, no list, no length said, several that fit, none that does, and a grip that is too long for the lengths sold.
    assert_eq!(run(&["pick", "m8 washer", "--suppliers", &list]).0, 5);
    assert_eq!(run(&["pick", "m6 washer"]).0, 5);
    assert_eq!(result(&run(&["pick", "m6 socket", "--suppliers", &list]).1, "length"), "Not checked");
    assert_eq!(result(&run(&["pick", "m6"]).1, "one part fits the words"), "Not checked");
    assert_eq!(run(&["pick", "m7 socket"]).0, 3);
    assert_eq!(run(&["pick", "m6 socket", "--grip", "60 mm"]).0, 3);
    assert_eq!(run(&["pick", "m6 washer", "--grip", "10 mm"]).0, 2);
}

#[test]
fn row_21_mass_and_centre_of_an_assembly() {
    // Two plates of 100 x 50 x 10 mm (steel, 7.85 g/cm3: 0.3925 kg) at z 0 and 50, and a post of 10 x 10 x 40 mm (aluminium, 2.7: 0.0108 kg)
    // with its corner at (45, 20, 10). Total 0.7958 kg; z = (0.3925 x 5 + 0.3925 x 55 + 0.0108 x 30) / 0.7958 = 23.874 / 0.7958.
    let t = folder();
    let f = t.write("a.step", &small_assembly(2)).to_string_lossy().into_owned();
    let d = t.write("d.csv", "part,density\nPL-10,7.85 g/cm3\nPO-20,2.7 g/cm3\nend of the densities\n").to_string_lossy().into_owned();
    let (code, v, _) = run(&["mass", &f, "--densities", &d]);
    let n = |v: &Value| v.as_f64().expect("a number");
    close(n(&v["total_mass"]), 0.7958, 1e-9);
    close(n(&v["centre_of_mass"]["x"]), 50., 1e-9);
    close(n(&v["centre_of_mass"]["y"]), 25., 1e-9);
    close(n(&v["centre_of_mass"]["z"]), 23.874 / 0.7958, 1e-9);
    assert_eq!((v["uses"].as_u64(), v["parts"].as_u64(), code), (Some(3), Some(2), 0));
    // One density is missing: no total, not a smaller one.
    let short = t.write("s.csv", "part,density\nPL-10,7.85 g/cm3\nend of the densities\n").to_string_lossy().into_owned();
    let (code, v, _) = run(&["mass", &f, "--densities", &short]);
    assert!(v["total_mass"].is_null() && code == 5, "{v}");
}

#[test]
fn row_27_a_drawing_released_by_signature_with_its_record() {
    let t = folder();
    std::fs::write(t.0.join("frame.pdf"), pdf(&WORDS, HELVETICA, "")).expect("written");
    let r = t.0.join("frame-B.release").to_string_lossy().into_owned();
    // `release` answers in words, so only its exit code and its words are looked at.
    let go = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("release").args(args).output().expect("statics runs");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    assert_eq!(go(&["new", &r, "--revision", "B", "--by", "Ann Poe", "frame.pdf"]).0, 0);
    // Not released before someone else has checked it and a third one approved it.
    assert_eq!((go(&["status", &r]).0, go(&["approve", &r, "--by", "Cy Dent"]).0, go(&["check-off", &r, "--by", "Ann Poe"]).0), (5, 2, 2));
    assert_eq!((go(&["check-off", &r, "--by", "Bo Lund"]).0, go(&["approve", &r, "--by", "Bo Lund"]).0, go(&["approve", &r, "--by", "Cy Dent"]).0), (0, 2, 0));
    let (code, said) = go(&["status", &r]);
    assert!(code == 0 && said.contains("revision B: released") && said.contains("made by Ann Poe on") && said.contains("checked by Bo Lund on") && said.contains("approved by Cy Dent on"), "{said}");
    // The record keeps the drawing that was signed: another one under its name does not pass for it.
    std::fs::write(t.0.join("frame.pdf"), pdf(&WORDS[..3], HELVETICA, "")).expect("written");
    let (code, said) = go(&["status", &r]);
    assert!(code == 3 && said.contains("frame.pdf was changed"), "{said}");
    // A name in the record that was changed by hand is seen.
    let body = std::fs::read_to_string(&r).expect("read");
    std::fs::write(&r, body.replace("Cy Dent", "Di Moss")).expect("written");
    assert_eq!(go(&["status", &r]).0, 2);
}

#[test]
fn row_39_a_dimension_scheme_is_complete_and_nothing_is_doubled() {
    let text = "statics dimensions 1\nfeatures = x; left; hole; right\ndimension = a; x; left; hole; 20 mm +/- 0.1 mm\ndimension = b; x; left; right; 80 mm +/- 0.2 mm\ndimension = c; x; hole; right; 60 mm reference\nsize = bore; 6 mm to 6.1 mm\nend of the scheme\n";
    let ask = |old: &str, new: &str| typed("dimensions", "a.dims", &swap(text, old, new), &[]);
    let (code, v, _) = typed("dimensions", "a.dims", text, &[]);
    assert_eq!((result(&v, "x: nothing is dimensioned twice"), result(&v, "x: every feature is located"), code), ("PASS", "PASS", 0));
    // The third dimension of a chain of three as a toleranced one says the same place twice.
    let (code, v, _) = ask("60 mm reference", "60 mm +/- 0.1 mm");
    assert_eq!((result(&v, "x: nothing is dimensioned twice"), code), ("FAIL", 3));
    // Without a the hole is not located, a size without a tolerance is found, and a reference that does not add up too.
    let (code, v, _) = ask("dimension = a; x; left; hole; 20 mm +/- 0.1 mm\n", "");
    assert_eq!((result(&v, "x: every feature is located"), code), ("FAIL", 3));
    let (code, v, _) = ask("6 mm to 6.1 mm", "6 mm");
    assert_eq!((result(&v, "bore has a tolerance"), code), ("FAIL", 3));
    let (code, v, _) = ask("60 mm reference", "61 mm reference");
    assert_eq!((result(&v, "c agrees with its chain"), code), ("FAIL", 3));
}

#[test]
fn row_84_a_material_and_its_allowable_by_temper() {
    // Made-up values. For a light stiff plate E^(1/3) / rho: 70^(1/3) / 2700 against 193^(1/3) / 8000, so the aluminium.
    let t = folder();
    let m = t.write("m.csv", "material,modulus (GPa),strength (MPa),density (kg/m3)\n6061-T6,70,240,2700\n304 annealed,193,205,8000\nend of the materials\n").to_string_lossy().into_owned();
    let (code, v, _) = run(&["materials", &m, "--shape", "plate", "--limited-by", "stiffness"]);
    let first = v["materials"].as_array().and_then(|a| a.iter().find(|x| x["rank"] == 1)).unwrap_or_else(|| panic!("no first in {v}"));
    assert_eq!((first["material"].as_str(), code), (Some("6061-T6"), 0));
    let other = v["materials"].as_array().and_then(|a| a.iter().find(|x| x["rank"] == 2)).unwrap_or_else(|| panic!("no second in {v}"));
    close(other["relative_mass"].as_f64().expect("a number"), 8000. / 2700. * (70f64 / 193.).cbrt(), 1e-9);
    // Its allowable by temper, form, thickness, grain and basis.
    let a = t.write("a.csv", "material,temper,form,thickness from (mm),thickness to (mm),grain,property,basis,value (MPa),source\n6061,T6,plate,6,25,L,Fty,A,240,made-up p1\n6061,T6,plate,6,25,L,Fty,B,255,made-up p1\n6061,T4,plate,6,25,L,Fty,A,110,made-up p2\n304,annealed,plate,1,25,L,Fty,A,205,made-up p3\nend of the allowables\n").to_string_lossy().into_owned();
    let ask = |material: &str, temper: &str, thick: &str, path: &str, applied: &str| {
        let (code, v, _) = run(&["allowable", &a, "--material", material, "--temper", temper, "--form", "plate", "--thickness", thick, "--grain", "L", "--property", "Fty", "--path", path, "--applied", applied, "--factor", "1.5"]);
        (v["value_mpa"].as_f64(), code)
    };
    let near = |v: Option<f64>, want: f64| assert!(v.is_some_and(|v| (v - want).abs() < 1e-9), "{v:?} is not {want}");
    for (material, temper, path, applied, want, code) in [
        ("6061", "T6", "single", "160 MPa", 240., 0),
        ("6061", "T6", "single", "161 MPa", 240., 3),
        ("6061", "T6", "redundant", "170 MPa", 255., 0),
        ("6061", "T4", "single", "100 MPa", 110., 3),
        ("304", "annealed", "single", "130 MPa", 205., 0),
    ] {
        let got = ask(material, temper, "12 mm", path, applied);
        near(got.0, want);
        assert_eq!(got.1, code, "{material} {temper} {path} {applied}");
    }
    // Thicker than the table goes, or a basis that it lacks: no value.
    assert_eq!((ask("6061", "T6", "30 mm", "single", "100 MPa"), ask("304", "annealed", "12 mm", "redundant", "100 MPa")), ((None, 5), (None, 5)));
}

/// A plate of these sizes as a STEP file of one part, with a round hole through it along z when one is given: its middle and its radius.
fn plate(size: [f64; 3], hole: Option<(f64, f64, f64)>) -> String {
    use quarter_solid::step::boxes::{boxes, Piece};
    let mut s = boxes(&[Piece { name: "plate", size, density: None }], &[]);
    let Some((x, y, r)) = hole else { return s };
    // The first two faces are the bottom and the top. Each gets a second loop, and the wall of the hole is a face of its own with a seam.
    for (n, inner) in [(0, "#90020"), (1, "#90021")] {
        let at = s.match_indices("ADVANCED_FACE('',(").nth(n).expect("a face").0;
        let close = at + s[at..].find("),#").expect("the end of its loops");
        s.insert_str(close, &format!(",{inner}"));
    }
    let at = s.find("CLOSED_SHELL('',(").expect("a shell");
    let close = at + s[at..].find("))").expect("its end");
    s.insert_str(close, ",#90030");
    let h = size[2];
    let more = format!(
        "#90001=CARTESIAN_POINT('',({x:?},{y:?},0.));\n#90002=CARTESIAN_POINT('',({x:?},{y:?},{h:?}));\n#90003=DIRECTION('',(0.,0.,1.));\n#90004=DIRECTION('',(1.,0.,0.));\n\
         #90005=AXIS2_PLACEMENT_3D('',#90001,#90003,#90004);\n#90006=AXIS2_PLACEMENT_3D('',#90002,#90003,#90004);\n#90007=CIRCLE('',#90005,{r:?});\n#90008=CIRCLE('',#90006,{r:?});\n\
         #90009=CARTESIAN_POINT('',({e:?},{y:?},0.));\n#90010=CARTESIAN_POINT('',({e:?},{y:?},{h:?}));\n#90011=VERTEX_POINT('',#90009);\n#90012=VERTEX_POINT('',#90010);\n\
         #90013=EDGE_CURVE('',#90011,#90011,#90007,.T.);\n#90014=EDGE_CURVE('',#90012,#90012,#90008,.T.);\n#90015=VECTOR('',#90003,1.);\n#90016=LINE('',#90009,#90015);\n#90017=EDGE_CURVE('',#90011,#90012,#90016,.T.);\n\
         #90018=ORIENTED_EDGE('',*,*,#90013,.T.);\n#90019=ORIENTED_EDGE('',*,*,#90014,.F.);\n#90022=EDGE_LOOP('',(#90018));\n#90023=EDGE_LOOP('',(#90019));\n#90020=FACE_BOUND('',#90022,.T.);\n#90021=FACE_BOUND('',#90023,.T.);\n\
         #90024=ORIENTED_EDGE('',*,*,#90017,.T.);\n#90025=ORIENTED_EDGE('',*,*,#90014,.T.);\n#90026=ORIENTED_EDGE('',*,*,#90017,.F.);\n#90027=ORIENTED_EDGE('',*,*,#90013,.F.);\n#90028=EDGE_LOOP('',(#90024,#90025,#90026,#90027));\n#90029=FACE_OUTER_BOUND('',#90028,.T.);\n\
         #90031=CYLINDRICAL_SURFACE('',#90005,{r:?});\n#90030=ADVANCED_FACE('',(#90029),#90031,.F.);\n",
        e = x + r
    );
    let end = s.rfind("ENDSEC;").expect("the end of the data");
    s.insert_str(end, &more);
    s
}

const PI: f64 = std::f64::consts::PI;

#[test]
fn row_6_an_imported_part_is_edited() {
    // 60 x 40 x 10 mm with a hole of 6 mm: 24000 - 90 pi mm3. Round walls are measured by flat pieces, so within 0.1 %.
    let t = folder();
    let f = t.write("in.step", &plate([60., 40., 10.], Some((20., 20., 3.)))).to_string_lossy().into_owned();
    let out = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    let wide = out("wide.step");
    let (code, v, err) = run(&["step-edit", &f, "--hole", "20 20 5", "--diameter", "10 mm", "--to", &wide]);
    assert_eq!(code, 0, "{err}");
    close(value(&v, "volume before"), 24000. - 90. * PI, 1e-4);
    close(value(&v, "volume after"), 24000. - 250. * PI, 1e-4);
    // The new file, read by itself, has a hole of 10 mm at the same place.
    let bytes = std::fs::read(&wide).expect("written");
    let shape = quarter_solid::Shape::new(quarter_solid::read("wide.step", &bytes).expect("reads"));
    let holes = quarter_solid::each_hole(&shape);
    assert_eq!((holes.len(), shape.loose), (1, 0));
    close(holes[0].across, 10., 1e-3);
    close(holes[0].at[0], 20., 1e-3);
    // The top moved out by 5 mm, and then in by 12, hole and all: 15 and 3 mm thick.
    let (thick, thin) = (out("thick.step"), out("thin.step"));
    let (code, v, err) = run(&["step-edit", &wide, "--face", "0 0 1", "--at", "10 mm", "--by", "5 mm", "--to", &thick]);
    assert_eq!(code, 0, "{err}");
    close(value(&v, "volume after"), (2400. - 25. * PI) * 15., 1e-4);
    let (code, v, err) = run(&["step-edit", &thick, "--face", "0 0 1", "--at", "15 mm", "--by", "-12 mm", "--to", &thin]);
    assert_eq!(code, 0, "{err}");
    close(value(&v, "volume after"), (2400. - 25. * PI) * 3., 1e-4);
    // A side: 60 mm long becomes 65.
    let long = out("long.step");
    let v = run(&["step-edit", &wide, "--face", "1 0 0", "--at", "60 mm", "--by", "5 mm", "--to", &long]).1;
    close(value(&v, "volume after"), (2600. - 25. * PI) * 10., 1e-4);
    // Refused, and nothing written: a hole that runs into the side, a face past the other one, a side into the hole, no hole there, and a file that is there.
    let no = out("no.step");
    for (args, word) in [
        (vec!["--hole", "20 20 0", "--diameter", "41 mm"], "runs into an edge"),
        (vec!["--face", "0 0 1", "--at", "10 mm", "--by", "-10 mm"], "would reach"),
        (vec!["--face", "-1 0 0", "--at", "0 mm", "--by", "-18 mm"], "would reach"),
        (vec!["--hole", "30 20 0", "--diameter", "8 mm"], "no round hole"),
        (vec!["--face", "0 0 1", "--at", "9 mm", "--by", "1 mm"], "0 flat faces"),
    ] {
        let mut a = vec!["step-edit", f.as_str()];
        a.extend(args);
        a.extend(["--to", no.as_str()]);
        let (code, _, err) = run(&a);
        assert!(code == 2 && err.contains(word) && !std::path::Path::new(&no).exists(), "{word}: {code} {err}");
    }
    assert_eq!(run(&["step-edit", &f, "--hole", "20 20 0", "--diameter", "8 mm", "--to", &wide]).0, 2);
    // A file made by OpenCASCADE, whose edges carry their picture on each face: its hole of 5 mm ends in a countersink, and that is said.
    let bracket = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/solid/tests/step/bracket.step").to_string_lossy().into_owned();
    let (code, _, err) = run(&["step-edit", &bracket, "--hole", "10 12 0", "--diameter", "6 mm", "--to", &no]);
    assert!(code == 2 && err.contains("countersink") && !std::path::Path::new(&no).exists(), "{err}");
}

/// A box of 30 x 20 x 10 (in the numbers of the file) as six surfaces, each with corners and edges of its own: what a surface export gives. `gap` moves the top away,
/// `left` leaves the last surface out, and `unit` is what the file says of its unit.
fn surfaces(gap: f64, left: bool, unit: &str, inward: bool) -> String {
    let mut n = 100;
    let mut out = String::new();
    let mut add = |e: String| { n += 1; out += &format!("#{n}={e};\n"); n };
    let corner = |i: usize| [if i & 1 > 0 { 30. } else { 0. }, if i & 2 > 0 { 20. } else { 0. }, if i & 4 > 0 { 10. } else { 0. }];
    let sides: [([usize; 4], [f64; 3]); 6] = [([0, 2, 3, 1], [0., 0., -1.]), ([4, 5, 7, 6], [0., 0., 1.]), ([0, 1, 5, 4], [0., -1., 0.]), ([2, 6, 7, 3], [0., 1., 0.]), ([0, 4, 6, 2], [-1., 0., 0.]), ([1, 3, 7, 5], [1., 0., 0.])];
    let mut shells = vec![];
    for (k, (corners, look)) in sides.into_iter().enumerate() {
        if left && k == 5 {
            continue;
        }
        let at: Vec<[f64; 3]> = corners.iter().map(|c| { let mut p: [f64; 3] = corner(*c); if k == 1 { p[2] += gap; } p }).collect();
        let points: Vec<u32> = at.iter().map(|p| add(format!("CARTESIAN_POINT('',({:?},{:?},{:?}))", p[0], p[1], p[2]))).collect();
        let vertices: Vec<u32> = points.iter().map(|p| add(format!("VERTEX_POINT('',#{p})"))).collect();
        let mut edges = vec![];
        for i in 0..4 {
            let (a, b) = (at[i], at[(i + 1) % 4]);
            let d = add(format!("DIRECTION('',({:?},{:?},{:?}))", b[0] - a[0], b[1] - a[1], b[2] - a[2]));
            let v = add(format!("VECTOR('',#{d},1.)"));
            let l = add(format!("LINE('',#{},#{v})", points[i]));
            let e = add(format!("EDGE_CURVE('',#{},#{},#{l},.T.)", vertices[i], vertices[(i + 1) % 4]));
            edges.push(add(format!("ORIENTED_EDGE('',*,*,#{e},.T.)")));
        }
        let l = add(format!("EDGE_LOOP('',({}))", edges.iter().map(|e| format!("#{e}")).collect::<Vec<_>>().join(",")));
        // Turned inward: the loop runs the other way, and the face looks the other way.
        let sense = if inward { ".F." } else { ".T." };
        let b = add(format!("FACE_OUTER_BOUND('',#{l},{sense})"));
        let z = add(format!("DIRECTION('',({:?},{:?},{:?}))", look[0], look[1], look[2]));
        let x = add(if look[0] == 0. { "DIRECTION('',(1.,0.,0.))".into() } else { "DIRECTION('',(0.,1.,0.))".into() });
        let p = add(format!("AXIS2_PLACEMENT_3D('',#{},#{z},#{x})", points[0]));
        let s = add(format!("PLANE('',#{p})"));
        let f = add(format!("ADVANCED_FACE('',(#{b}),#{s},{sense})"));
        shells.push(add(format!("OPEN_SHELL('',(#{f}))")));
    }
    let shells = shells.iter().map(|s| format!("#{s}")).collect::<Vec<_>>().join(",");
    format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a.step','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n\
        #1=APPLICATION_CONTEXT('automotive design');\n#2=PRODUCT_CONTEXT('',#1,'mechanical');\n#3=PRODUCT('B','B','',(#2));\n#4=PRODUCT_DEFINITION_FORMATION('','',#3);\n#5=PRODUCT_DEFINITION_CONTEXT('part definition',#1,'design');\n#6=PRODUCT_DEFINITION('design','',#4,#5);\n#7=PRODUCT_DEFINITION_SHAPE('','',#6);\n\
        {unit}#20=SHELL_BASED_SURFACE_MODEL('skin',({shells}));\n#21=MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#20),#12);\n#22=SHAPE_DEFINITION_REPRESENTATION(#7,#21);\n{out}ENDSEC;\nEND-ISO-10303-21;\n")
}

const IN_MM: &str = "#9=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n#10=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));\n#11=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());\n#12=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#9,#10,#11))REPRESENTATION_CONTEXT('3D','3D'));\n";
const NO_UNIT: &str = "#12=(GEOMETRIC_REPRESENTATION_CONTEXT(3)REPRESENTATION_CONTEXT('3D','3D'));\n";

#[test]
fn row_7_a_step_file_of_someone_else_is_read_and_repaired() {
    let t = folder();
    let count = std::cell::Cell::new(0);
    let ask = |text: &str, more: &[&str]| {
        count.set(count.get() + 1);
        let f = t.write(&format!("in{}.step", count.get()), text).to_string_lossy().into_owned();
        let out = t.0.join(format!("out{}.step", count.get()));
        let to = out.to_string_lossy().into_owned();
        let mut args = vec!["step-clean", f.as_str(), "--to", to.as_str()];
        args.extend(more);
        let (code, v, err) = run(&args);
        (code, v, err, std::fs::read(&out).ok())
    };
    // The file that is written, read by itself: its volume, closed.
    let inside = |b: &Option<Vec<u8>>| {
        let s = quarter_solid::Shape::new(quarter_solid::read("a.step", b.as_ref().expect("written")).expect("reads"));
        assert_eq!((s.loose, s.model.bodies.len()), (0, 1));
        quarter_solid::measure::Whole::of(&s).volume.expect("a volume")
    };
    let (solid, pmi, unit) = ("every body is a solid", "tolerances and notes in the model", "unit of length");
    // Six surfaces that only lie beside each other: 30 x 20 x 10 mm. The tolerances that a sender may have had are not there, and that is not passed.
    let (code, v, err, out) = ask(&surfaces(0., false, IN_MM, false), &[]);
    assert_eq!(code, 5, "{err}");
    close(value(&v, "volume"), 6000., 1e-6);
    close(inside(&out), 6000., 1e-6);
    assert_eq!((result(&v, solid), result(&v, unit), result(&v, pmi)), ("PASS", "PASS", "Not checked"));
    // Drawn inside out: turned round.
    let (_, v, err, out) = ask(&surfaces(0., false, IN_MM, true), &[]);
    assert!(told(&v).contains("turned round"), "{v} {err}");
    close(inside(&out), 6000., 1e-6);
    // A gap of 0.005 mm is sewn as it is; one of 0.05 mm only when it is allowed.
    assert_eq!(result(&ask(&surfaces(0.005, false, IN_MM, false), &[]).1, solid), "PASS");
    let wide = surfaces(0.05, false, IN_MM, false);
    let (code, v, ..) = ask(&wide, &[]);
    assert_eq!((result(&v, solid), code), ("FAIL", 3));
    assert_eq!(result(&ask(&wide, &["--sew", "0.1 mm"]).1, solid), "PASS");
    // A surface that is missing is no solid.
    let (code, v, ..) = ask(&surfaces(0., true, IN_MM, false), &[]);
    assert_eq!((result(&v, solid), code), ("FAIL", 3));
    assert!(check(&v, solid)["detail"].as_str().is_some_and(|d| d.starts_with("4 edges have no face beside them")), "{v}");
    // No unit: said, and put in. 30 x 20 x 10 inches are 6000 x 25.4^3 mm3.
    let (code, v, ..) = ask(&surfaces(0., false, NO_UNIT, false), &[]);
    assert_eq!((result(&v, unit), result(&v, solid), code), ("FAIL", "Not checked", 3));
    let (_, v, err, out) = ask(&surfaces(0., false, NO_UNIT, false), &["--unit", "in"]);
    assert_eq!(result(&v, unit), "PASS", "{err}");
    close(inside(&out), 6000. * 25.4f64.powi(3), 1e-6);
    // A wrong unit is changed, and only on request.
    let (_, _, _, out) = ask(&surfaces(0., false, IN_MM, false), &["--unit", "cm"]);
    close(inside(&out), 6e6, 1e-6);
    // Tolerances that are there are counted.
    let with = swap(&surfaces(0., false, IN_MM, false), "#20=SHELL", "#30=FLATNESS_TOLERANCE('f1','',#31,#7);\n#31=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.05),#9);\n#20=SHELL");
    let (code, v, ..) = ask(&with, &[]);
    assert_eq!((check(&v, pmi)["detail"].as_str(), code), (Some("1 flatness tolerance"), 0));
    let (code, _, err, _) = ask(&swap(&with, "ENDSEC;\nEND-ISO-10303-21;\n", ""), &[]);
    assert!(code == 2 && err.contains("may be cut"), "{err}");
}

/// A PNG as this command writes it: its width, its height, and the red, green and blue of each picture in it.
fn png(path: &std::path::Path) -> (usize, usize, Vec<Vec<[u8; 3]>>) {
    use std::io::Read;
    let b = std::fs::read(path).expect("the picture");
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
    let (mut at, mut w, mut h, mut out) = (8, 0, 0, vec![]);
    while at < b.len() {
        let n = u32::from_be_bytes(b[at..at + 4].try_into().expect("four")) as usize;
        let (name, data) = (&b[at + 4..at + 8], &b[at + 8..at + 8 + n]);
        let mut crc = flate2::Crc::new();
        crc.update(&b[at + 4..at + 8 + n]);
        assert_eq!(crc.sum().to_be_bytes(), b[at + 8 + n..at + 12 + n]);
        let side = |i: usize| u32::from_be_bytes(data[i..i + 4].try_into().expect("four")) as usize;
        match name {
            b"IHDR" => (w, h) = (side(0), side(4)),
            b"IDAT" | b"fdAT" => {
                let mut raw = vec![];
                flate2::read::ZlibDecoder::new(if name == b"IDAT" { data } else { &data[4..] }).read_to_end(&mut raw).expect("unpacks");
                assert_eq!(raw.len(), h * (1 + 3 * w));
                out.push(raw.chunks(1 + 3 * w).flat_map(|r| r[1..].chunks(3).map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>()).collect());
            }
            _ => {}
        }
        at += 12 + n;
    }
    (w, h, out)
}

/// How many pixels are not the white of the paper.
fn inked(p: &[[u8; 3]]) -> f64 {
    p.iter().filter(|p| **p != [255; 3]).count() as f64
}

#[test]
fn row_17_pictures_and_a_turning_part_for_a_review() {
    let t = folder();
    let f = t.write("in.step", &plate([60., 40., 10.], Some((20., 20., 5.)))).to_string_lossy().into_owned();
    let shot = |name: &str, more: &[&str]| {
        let to = t.0.join(name);
        let to_ = to.to_string_lossy().into_owned();
        let mut args = vec!["picture", f.as_str(), "--to", to_.as_str(), "--edges", "no"];
        args.extend(more);
        let (code, v, err) = run(&args);
        assert_eq!(code, 0, "{v} {err}");
        png(&to)
    };
    // 100 mm are 400 pixels, so 16 pixels to a mm2. From above 60 x 40 less the hole of 10 mm; from the front 60 x 10; from the right 40 x 10.
    for (view, area) in [("top", 2400. - 25. * PI), ("front", 600.), ("right", 400.)] {
        let (w, h, p) = shot(&format!("{view}.png"), &["--view", view, "--size", "400 400", "--high", "100 mm"]);
        assert_eq!((w, h, p.len()), (400, 400, 1));
        close(inked(&p[0]), area * 16., 0.02);
    }
    // From above, x runs to the right: the middle of the hole, 10 mm left of the middle of the plate, is paper, and as far to the right is the part.
    let p = shot("again.png", &["--view", "top", "--size", "400 400", "--high", "100 mm"]).2.remove(0);
    assert_eq!(p[200 * 400 + 160], [255; 3]);
    assert_ne!(p[200 * 400 + 240], [255; 3]);
    // A turn in four pictures: front, right, back, left.
    let (_, _, p) = shot("spin.png", &["--view", "front", "--size", "400 400", "--high", "100 mm", "--spin", "4"]);
    assert_eq!(p.len(), 4);
    for (p, area) in p.iter().zip([600., 400., 600., 400.]) {
        close(inked(p), area * 16., 0.02);
    }
    // With its edges drawn it is another picture, and a file that is there is not written over.
    let first = t.0.join("top.png").to_string_lossy().into_owned();
    assert_eq!(run(&["picture", &f, "--to", &first]).0, 2);
    assert_eq!(run(&["picture", &f, "--to", "part.jpg"]).0, 2);
}

#[test]
fn row_19_an_assembly_with_parts_hidden_cut_and_taken_apart() {
    // Two plates of 100 x 50 x 10 at z 0 and 50, and a post of 10 x 10 x 40 between them, at x 45 to 55.
    let t = folder();
    let f = t.write("in.step", &small_assembly(2)).to_string_lossy().into_owned();
    let shot = |name: &str, more: &[&str]| {
        let to = t.0.join(name);
        let to_ = to.to_string_lossy().into_owned();
        let mut args = vec!["picture", f.as_str(), "--to", to_.as_str(), "--edges", "no", "--view", "front", "--size", "400 400", "--high", "200 mm"];
        args.extend(more);
        let (code, v, err) = run(&args);
        assert_eq!(code, 0, "{v} {err}");
        (png(&to).2.remove(0), told(&v))
    };
    // 2 pixels to a mm. From the front: 2 x 1000 + 400 mm2.
    let (all, words) = shot("all.png", &[]);
    close(inked(&all), 2400. * 4., 0.01);
    assert_eq!(words.matches("PL-10").count(), 2);
    let (hidden, words) = shot("hidden.png", &["--hide", "PL-10"]);
    close(inked(&hidden), 400. * 4., 0.02);
    assert!(!words.contains("PL-10"));
    close(inked(&shot("only.png", &["--only", "PL-10"]).0), 2000. * 4., 0.01);
    // Cut at x = 50: the left half stays, 2 x 500 + 200 mm2. Cut the other way the same is left at the right.
    for (name, cut) in [("x.png", "x 50 mm"), ("minus.png", "-x 50 mm")] {
        close(inked(&shot(name, &["--section", cut]).0), 1200. * 4., 0.02);
    }
    // With the far half taken away the plates look the same from the front.
    close(inked(&shot("y.png", &["--only", "PL-10", "--section", "y 25 mm"]).0), 2000. * 4., 0.01);
    // Taken apart to twice the distance: the plates are at z -25 and 75 from 0 and 50, so 90 mm of paper lie between them, less the 40 of the post, which now touches neither.
    let (apart, _) = shot("apart.png", &["--explode", "2"]);
    close(inked(&apart), 2400. * 4., 0.01);
    let column = |p: &[[u8; 3]]| (0..400).filter(|y| p[y * 400 + 200] != [255; 3]).count();
    let rows = |p: &[[u8; 3]]| { let r: Vec<usize> = (0..400).filter(|y| p[y * 400 + 200] != [255; 3]).collect(); r[r.len() - 1] - r[0] + 1 };
    // At the middle: 60 mm in one piece before, and 60 mm of 110 after.
    assert!((column(&all) as i64 - 120).abs() <= 2 && (rows(&all) as i64 - 120).abs() <= 2);
    assert!((column(&apart) as i64 - 120).abs() <= 3 && (rows(&apart) as i64 - 220).abs() <= 3);
    let (code, _, err) = run(&["picture", &f, "--to", &t.0.join("no.png").to_string_lossy(), "--hide", "XX-1"]);
    assert!(code == 2 && err.contains("PL-10, PO-20"), "{err}");
}

/// A part turned about the x axis from an outline of places along it and from it, as an STL file.
fn turned(outline: &[(f32, f32)]) -> Vec<u8> {
    use quarter_solid::make::{one, stl, turn};
    stl(&one("part", turn(outline, 72)), "part")
}

#[test]
fn row_14_a_moulded_part_against_its_rules() {
    // A cup, 30 mm deep along x, open at x = 30. Both walls lean by 2 deg: 30 tan 2 = 1.0476 mm. Walls of 2 mm across, 2 mm at the bottom.
    let lean = 2f32.to_radians().tan();
    let cup = [(0., 0.), (0., 10.), (30., 10. + 30. * lean), (30., 8. + 30. * lean), (2., 8. + 2. * lean), (2., 0.)];
    let t = folder();
    let ask = |outline: &[(f32, f32)], more: &[&str]| {
        let f = t.0.join("a.stl");
        std::fs::write(&f, turned(outline)).expect("written");
        let f = f.to_string_lossy().into_owned();
        let mut args = vec!["mould", f.as_str(), "--pull", "1 0 0", "--wall", "1.9 mm to 2.5 mm"];
        args.extend(more);
        let (code, v, err) = run(&args);
        assert!(code != 2, "{err}");
        (code, v)
    };
    let ribs = ["--rib", "1.1 mm high 5 mm", "--rib-rule", "0.6 thick 3 high", "--nominal", "2 mm"];
    let with = |more: &[&'static str]| { let mut a = more.to_vec(); a.extend(ribs); a };
    let (code, v) = ask(&cup, &with(&["--draft", "1.9 deg"]));
    // Seventy-two flat pieces of a cone lean by atan(tan 2 deg x cos 2.5 deg) = 1.998 deg.
    close(value(&v, "least draft"), 1.998, 2e-3);
    assert_eq!((result(&v, "draft of every face"), result(&v, "no undercut"), result(&v, "walls"), code), ("PASS", "PASS", "PASS", 0));
    // The halves part at the rim.
    close(value(&v, "parting line, highest along the pull"), 30., 1e-6);
    close(value(&v, "parting line, lowest along the pull"), 30., 1e-6);
    close(value(&v, "thinnest wall"), 2. * 2f64.to_radians().cos(), 5e-3);
    // Where the wall meets the bottom a ball of 2 x 2.8284 / 2.4142 = 2.343 mm fits, for walls that meet square.
    assert!((1.99..2.4).contains(&value(&v, "thickest wall")), "{v}");
    let (code, v) = ask(&cup, &with(&["--draft", "2.5 deg"]));
    assert_eq!((result(&v, "draft of every face"), code), ("FAIL", 3));
    // A groove round the outside is held by the rim under it.
    let groove = [(0., 0.), (0., 10.), (10., 10. + 10. * lean), (12., 9.6), (14., 10. + 14. * lean), (30., 10. + 30. * lean), (30., 8. + 30. * lean), (2., 8. + 2. * lean), (2., 0.)];
    let (code, v) = ask(&groove, &with(&["--draft", "1.9 deg"]));
    assert_eq!((result(&v, "no undercut"), code), ("FAIL", 3));
    // Straight walls have no draft, and what lies between the halves is not known then.
    let (code, v) = ask(&[(0., 0.), (0., 10.), (30., 10.), (30., 8.), (2., 8.), (2., 0.)], &with(&["--draft", "1 deg"]));
    assert_eq!((result(&v, "draft of every face"), result(&v, "no undercut"), code), ("FAIL", "Not checked", 3));
    close(value(&v, "least draft"), 0., 1e-3);
    // A bottom of 4 mm is too thick.
    let thick = [(0., 0.), (0., 10.), (30., 10. + 30. * lean), (30., 8. + 30. * lean), (4., 8. + 4. * lean), (4., 0.)];
    let (code, v) = ask(&thick, &with(&["--draft", "1.9 deg"]));
    close(value(&v, "thickest wall"), 4., 1e-3);
    assert_eq!((result(&v, "walls"), code), ("FAIL", 3));
    // Ribs: 0.6 x 2 = 1.2 mm thick and 3 x 2 = 6 mm high at most.
    for (rib, code) in [("1.2 mm high 6 mm", 0), ("1.3 mm high 5 mm", 3), ("1 mm high 7 mm", 3), ("none", 0)] {
        assert_eq!(ask(&cup, &["--draft", "1.9 deg", "--rib", rib, "--rib-rule", "0.6 thick 3 high", "--nominal", "2 mm"]).0, code, "{rib}");
    }
    assert_eq!(ask(&cup, &["--draft", "1.9 deg"]).0, 5);
}

/// The STL of the cells of a grid that are filled. Each open side of a cell is two triangles.
fn cells(at: [&[f32]; 3], filled: &dyn Fn([usize; 3]) -> bool) -> Vec<u8> {
    let (mut points, mut faces): (Vec<[f32; 3]>, Vec<[u32; 3]>) = (vec![], vec![]);
    let many = at.map(|a| a.len() - 1);
    for x in 0..many[0] {
        for y in 0..many[1] {
            for z in 0..many[2] {
                let c = [x, y, z];
                if !filled(c) {
                    continue;
                }
                for k in 0..3 {
                    for high in [false, true] {
                        let mut n = c;
                        let edge = if high { c[k] + 1 == many[k] } else { c[k] == 0 };
                        if !edge {
                            n[k] = if high { c[k] + 1 } else { c[k] - 1 };
                            if filled(n) {
                                continue;
                            }
                        }
                        // The corners go round the way out of the cell: k, then the two axes after it.
                        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
                        let corner = |du: usize, dv: usize| {
                            let mut i = c;
                            i[k] += usize::from(high);
                            i[u] += du;
                            i[v] += dv;
                            [at[0][i[0]], at[1][i[1]], at[2][i[2]]]
                        };
                        let n = points.len() as u32;
                        points.extend([corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)]);
                        faces.extend(if high { [[n, n + 1, n + 2], [n, n + 2, n + 3]] } else { [[n, n + 2, n + 1], [n, n + 3, n + 2]] });
                    }
                }
            }
        }
    }
    quarter_solid::make::stl(&quarter_solid::make::one("part", (points, faces)), "part")
}

/// The names of the checks of ribs that were found, each once, and its place.
fn found_ribs(v: &Value) -> Vec<String> {
    v["values"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str()?.strip_suffix(", thickness").map(String::from)).filter(|n| n.starts_with("rib at")).collect()
}

/// Row 14: the ribs are found in the part and not typed. A plate of 60 x 2 mm with two webs on it, drawn as an outline that is 40 mm deep. The one at x 20 is
/// 1.2 mm at the foot, 1 mm at the top and 6 mm high. The one at x 40 is 1.6, 1.3 and 8 mm. The walls of 2 mm at both ends are no ribs: their outer
/// sides stand on nothing.
#[test]
fn row_14_ribs_are_found_in_the_part_and_held_against_the_rule() {
    use quarter_solid::make::{one, sheet, stl};
    let t = folder();
    let ask = |bytes: Vec<u8>, more: &[&str]| {
        let f = t.0.join("a.stl");
        std::fs::write(&f, bytes).expect("written");
        let f = f.to_string_lossy().into_owned();
        let mut args = vec!["mould", f.as_str(), "--wall", "0.5 mm to 5 mm", "--draft", "0 deg", "--rib", "find"];
        args.extend(more);
        let (code, v, err) = run(&args);
        assert!(code != 2, "{err}");
        v
    };
    let drawn = |outline: &[(f32, f32)]| stl(&one("part", sheet(outline, &[], [0.; 3], [1., 0., 0.], [0., 1., 0.], 40.)), "part");
    let two = [(0., 0.), (60., 0.), (60., 12.), (58., 12.), (58., 2.), (40.8, 2.), (40.65, 10.), (39.35, 10.), (39.2, 2.), (20.6, 2.), (20.5, 8.), (19.5, 8.), (19.4, 2.), (2., 2.), (2., 12.), (0., 12.)];
    let rule = |n: &'static str| ["--pull", "0 1 0", "--rib-rule", "0.6 thick 3 high", "--nominal", n];
    // 0.6 x 2.5 = 1.5 mm thick and 3 x 2.5 = 7.5 mm high at most: the first is inside of it and the second is not.
    let v = ask(drawn(&two), &rule("2.5 mm"));
    let mut ribs = found_ribs(&v);
    ribs.sort_by(|a, b| value(&v, &format!("{a}, thickness")).total_cmp(&value(&v, &format!("{b}, thickness"))));
    assert_eq!(ribs.len(), 2, "{v}");
    for (rib, thick, high, word) in [(&ribs[0], 1.2, 6., "PASS"), (&ribs[1], 1.6, 8., "FAIL")] {
        close(value(&v, &format!("{rib}, thickness")), thick, 1e-3);
        close(value(&v, &format!("{rib}, height")), high, 1e-3);
        assert_eq!((result(&v, &format!("{rib}, thickness")), result(&v, &format!("{rib}, height"))), (word, word), "{v}");
    }
    // Two were found. That these are all of them is for the person to say, since a curved one is not seen.
    assert_eq!(result(&v, "ribs in the part"), "Not checked", "{v}");
    let mut typed = rule("2.8 mm").to_vec();
    for (say, word) in [("find 2", "PASS"), ("find 3", "Not checked")] {
        typed.extend(["--rib", say]);
        let f = t.0.join("b.stl");
        std::fs::write(&f, drawn(&two)).expect("written");
        let f = f.to_string_lossy().into_owned();
        let mut args = vec!["mould", f.as_str(), "--wall", "0.5 mm to 5 mm", "--draft", "0 deg"];
        args.extend(&typed);
        let (code, v, err) = run(&args);
        assert!(code != 2, "{err}");
        assert_eq!(result(&v, "ribs in the part"), word, "{v}");
        typed.truncate(typed.len() - 2);
    }
    // 0.6 x 2.8 = 1.68 and 3 x 2.8 = 8.4 let both pass. Without a rule nothing is said of them.
    let v = ask(drawn(&two), &rule("2.8 mm"));
    assert!(found_ribs(&v).iter().all(|r| result(&v, &format!("{r}, thickness")) == "PASS" && result(&v, &format!("{r}, height")) == "PASS"), "{v}");
    let v = ask(drawn(&two), &["--pull", "0 1 0"]);
    assert!(found_ribs(&v).len() == 2 && found_ribs(&v).iter().all(|r| result(&v, r) == "Not checked"), "{v}");
    // A round of 0.4 mm on both sides of the foot is not counted: 1.2 mm thick and 6 mm high.
    let arc = |x: f32, from: f32| (0..=6).map(move |i| { let a = (from - 15. * i as f32).to_radians(); (x + 0.4 * a.cos(), 2.4 + 0.4 * a.sin()) });
    let mut soft = vec![(0., 0.), (60., 0.), (60., 2.)];
    soft.extend(arc(21., 270.));
    soft.extend([(20.6, 8.), (19.4, 8.)]);
    soft.extend(arc(19., 0.));
    soft.push((0., 2.));
    let v = ask(drawn(&soft), &rule("2.5 mm"));
    let ribs = found_ribs(&v);
    assert_eq!(ribs.len(), 1, "{v}");
    close(value(&v, &format!("{}, thickness", ribs[0])), 1.2, 1e-3);
    close(value(&v, &format!("{}, height", ribs[0])), 6., 1e-3);
    // A web of 3 mm that is 2 mm high is told and not judged, and a bare plate has none: Not checked, never a PASS.
    let v = ask(drawn(&[(0., 0.), (60., 0.), (60., 2.), (31.5, 2.), (31.5, 4.), (28.5, 4.), (28.5, 2.), (0., 2.)]), &rule("2.5 mm"));
    assert!(result(&v, "ribs in the part") == "Not checked" && told(&v).contains("3 mm thick and 2 mm high"), "{v}");
    assert_eq!(result(&ask(drawn(&[(0., 0.), (60., 0.), (60., 2.), (0., 2.)]), &rule("2.5 mm")), "ribs in the part"), "Not checked");
}

/// Row 14: a gusset of 1.5 mm in the corner of a floor and a wall, both 2 mm: 10 mm out from the wall and 15 mm up from the floor. It is a rib of either,
/// so between 10 and 15 mm the rule decides nothing. The same web from wall to wall stands on the floor only.
#[test]
fn row_14_a_rib_in_a_corner_and_one_from_wall_to_wall() {
    let t = folder();
    let (xs, ys, zs) = ([0f32, 2., 12., 38., 40.], [0f32, 19., 20.5, 40.], [0f32, 2., 17., 22.]);
    // The last x that the web reaches, and whether there is a second wall.
    let ask = |last: usize, wall: bool, rule: &str| {
        let f = t.0.join("a.stl");
        std::fs::write(&f, cells([&xs, &ys, &zs], &|[x, y, z]| z == 0 || x == 0 || (wall && x == 3) || (y == 1 && z == 1 && x <= last))).expect("written");
        let (code, v, err) = run(&["mould", &f.to_string_lossy(), "--pull", "0 0 1", "--draft", "0 deg", "--wall", "0.5 mm to 5 mm", "--rib", "find", "--rib-rule", rule, "--nominal", "2.5 mm"]);
        assert!(code != 2, "{err}");
        let ribs = found_ribs(&v);
        assert_eq!(ribs.len(), 1, "{v}");
        close(value(&v, &format!("{}, thickness", ribs[0])), 1.5, 1e-3);
        close(value(&v, &format!("{}, height", ribs[0])), 15., 1e-3);
        result(&v, &format!("{}, height", ribs[0])).to_string()
    };
    // At most 7.5, 12.5 and 17.5 mm.
    for (rule, word) in [("0.6 thick 3 high", "FAIL"), ("0.6 thick 5 high", "Not checked"), ("0.6 thick 7 high", "PASS")] {
        assert_eq!(ask(1, false, rule), word, "{rule}");
    }
    assert_eq!(ask(2, true, "0.6 thick 5 high"), "FAIL");
}

/// Row 14: a box of 100 x 30 mm on a flange that is 10 mm wide all round. Floor, flange and walls are 2.5 mm, and the walls are 35 mm high. Its walls stand on the
/// floor at one side and on the flange at the other, so they look like ribs of 2.5 mm, against 0.6 x 2.5 = 1.5 mm. They are not judged as such.
#[test]
fn row_14_the_walls_of_a_box_with_a_flange_are_not_judged_as_ribs() {
    let t = folder();
    // With a rib of this thickness from wall to wall, 6 mm high, or without one.
    let ask = |rib: Option<f32>, find: &str| {
        let (xs, ys, zs) = ([0f32, 10., 12.5, 20., 20. + rib.unwrap_or(1.), 107.5, 110., 120.], [0f32, 10., 12.5, 37.5, 40., 50.], [0f32, 2.5, 8.5, 37.5]);
        let f = t.0.join("a.stl");
        let wall = |x: usize, y: usize| (1..=5).contains(&x) && (1..=3).contains(&y) && (x == 1 || x == 5 || y != 2);
        std::fs::write(&f, cells([&xs, &ys, &zs], &|[x, y, z]| z == 0 || wall(x, y) || (rib.is_some() && z == 1 && x == 3 && y == 2))).expect("written");
        let (code, v, err) = run(&["mould", &f.to_string_lossy(), "--pull", "0 0 1", "--draft", "0 deg", "--wall", "0.5 mm to 5 mm", "--rib", find, "--rib-rule", "0.6 thick 3 high", "--nominal", "2.5 mm"]);
        assert!(code != 2, "{err}");
        v
    };
    let webs = |v: &Value| v["checks"].as_array().into_iter().flatten().filter(|c| c["check"].as_str().is_some_and(|n| n.starts_with("web at"))).map(|c| c["result"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    // Four webs are there, and yet "find 4" is no PASS: none of them is known to be a rib.
    let v = ask(None, "find 4");
    assert!(found_ribs(&v).is_empty() && result(&v, "ribs in the part") == "Not checked", "{v}");
    assert_eq!(webs(&v), ["Not checked"; 4], "{v}");
    // One real rib of 1.2 mm. Straight through it the box is 30 mm of material from outside to outside, which is no web. The person says that there is one, so the four others are walls. Another number leaves them open.
    let v = ask(Some(1.2), "find 1");
    let ribs = found_ribs(&v);
    assert_eq!((ribs.len(), result(&v, "ribs in the part")), (1, "PASS"), "{v}");
    assert_eq!((result(&v, &format!("{}, thickness", ribs[0])), result(&v, &format!("{}, height", ribs[0]))), ("PASS", "PASS"), "{v}");
    assert!(webs(&v).is_empty() && told(&v).matches("Not counted as a rib").count() == 4, "{v}");
    let v = ask(Some(1.2), "find 5");
    assert_eq!((result(&v, "ribs in the part"), webs(&v).len()), ("Not checked", 4), "{v}");
    // A rib that is thicker than the wall, between the walls of the box, still fails.
    let v = ask(Some(2.6), "find 1");
    let ribs = found_ribs(&v);
    assert_eq!(ribs.len(), 1, "{v}");
    assert_eq!(result(&v, &format!("{}, thickness", ribs[0])), "FAIL", "{v}");
}

#[test]
fn row_96_a_part_reviewed_for_milling_and_drilling() {
    use quarter_solid::make::{circle, one, sheet, stl};
    // A plate of 60 x 40 mm, 10 mm thick, with a window of 30 x 20 mm in it, its corners sharp or with a round of 4 mm, and a hole.
    let window = |r: f32| -> Vec<(f32, f32)> {
        if r == 0. {
            return vec![(10., 10.), (40., 10.), (40., 30.), (10., 30.)];
        }
        [(36., 26., 0.), (14., 26., 90.), (14., 14., 180.), (36., 14., 270f32)].iter().flat_map(|&(x, y, from)| (0..=12).map(move |i| { let a = (from + 7.5 * i as f32).to_radians(); (x + r * a.cos(), y + r * a.sin()) })).collect()
    };
    let edge = [(0., 0.), (60., 0.), (60., 40.), (0., 40.)];
    let t = folder();
    let ask = |outline: &[(f32, f32)], holes: &[Vec<(f32, f32)>], thick: f32, tool: &str, setups: &str| {
        let f = t.0.join("a.stl");
        std::fs::write(&f, stl(&one("part", sheet(outline, holes, [0., 0., thick / 2.], [1., 0., 0.], [0., 1., 0.], thick)), "part")).expect("written");
        let (code, v, err) = run(&["machining", &f.to_string_lossy(), "--tool", tool, "--reach", "4", "--hole-depth", "5", "--wall", "3 mm", "--setups", setups]);
        assert!(code != 2, "{err}");
        (code, v)
    };
    let (sharp, round) = ("inner corners have a round", "smallest round of an inner corner, across");
    // Rounds of 8 mm across and 10 mm deep: 1.25 diameters. The hole of 4 mm is 2.5 diameters deep. The top is cut from above and the bottom from below. Between hole and side 5 - 2 = 3 mm.
    let hole = circle(5., 20., 4., 48);
    let (code, v) = ask(&edge, &[window(4.), hole.clone()], 10., "6 mm", "2");
    assert_eq!((result(&v, sharp), result(&v, round), result(&v, "every face is reached"), value(&v, "setups"), value(&v, "holes")), ("PASS", "PASS", "PASS", 2., 1.));
    close(value(&v, "thinnest wall"), 3., 0.01);
    close(check(&v, "deepest hole, in diameters")["margin"].as_f64().expect("a margin"), 5. - 2.5, 2e-3);
    close(check(&v, "deepest inner corner, in diameters of the tool that fits")["margin"].as_f64().expect("a margin"), 4. - 1.25, 2e-3);
    assert_eq!(code, 0, "{v}");
    // A tool of 10 mm does not fit; sharp corners fail for every tool; a plate of 25 mm makes the hole 6.25 diameters deep.
    assert_eq!(result(&ask(&edge, &[window(4.), hole.clone()], 10., "10 mm", "2").1, round), "FAIL");
    let (code, v) = ask(&edge, &[window(0.), hole.clone()], 10., "6 mm", "2");
    assert_eq!((result(&v, sharp), code), ("FAIL", 3));
    assert!(check(&v, sharp)["detail"].as_str().is_some_and(|d| d.starts_with("4 edge(s)")), "{v}");
    assert_eq!(result(&ask(&edge, &[window(4.), hole], 25., "6 mm", "2").1, "deepest hole, in diameters"), "FAIL");
    // An open step in the side is a floor and a wall for a tool from there, so its corner may be sharp. Two ways do: from +z the top and every side, and from +x the
    // bottom with the side of the tool, the floor at x = 30 and the corner. One way never does, as it does not see the face that looks away from it.
    let step = [(0., 0.), (60., 0.), (60., 20.), (30., 20.), (30., 40.), (0., 40.)];
    let (code, v) = ask(&step, &[], 10., "6 mm", "2");
    assert_eq!((result(&v, sharp), result(&v, "number of setups"), value(&v, "setups"), code), ("PASS", "PASS", 2., 0));
    assert_eq!(check(&v, "every face is reached")["detail"], "from +z, +x");
    let (code, v) = ask(&step, &[], 10., "6 mm", "1");
    assert_eq!((result(&v, "number of setups"), code), ("FAIL", 3));
    // The groove of the turned part is seen from no axis at its lower side when it goes all the way round inside.
    let inside = [(0., 4.), (0., 10.), (30., 10.), (30., 4.), (20., 4.), (20., 7.), (10., 7.), (10., 4.)];
    let f = t.write("x.txt", "").with_file_name("ring.stl");
    std::fs::write(&f, turned(&inside)).expect("written");
    let (code, v, _) = run(&["machining", &f.to_string_lossy(), "--tool", "2 mm", "--reach", "4", "--hole-depth", "5", "--wall", "1 mm"]);
    assert_eq!((result(&v, "every face is reached"), code), ("FAIL", 3));
}

const TITLE: &str = "statics title block 1\npart number = BR-10\ntitle = Plate\nrevision = B\nmaterial = 6061-T6, AMS 4027\nscale = 1:1\nprojection = third\nsheet = A3\ngeneral tolerance = ISO 2768-m\ndrafter = Ann Poe, 2026-12-20\nchecker = Bo Lund, 2026-12-21\napprover = Cy Dent, 2026-12-22\nchange = A: first issue, 2026-12-01, Ann Poe\nchange = B: hole 8 to 6 mm, 2026-12-20, Ann Poe\nend of the title block\n";

#[test]
fn row_25_a_drawing_with_views_hidden_lines_and_sizes_from_the_model() {
    // 60 x 40 x 10 mm with a hole of 6 mm through it at 20, 20.
    let t = folder();
    let part = t.write("part.step", &plate([60., 40., 10.], Some((20., 20., 3.)))).to_string_lossy().into_owned();
    let title = t.write("a.title", TITLE).to_string_lossy().into_owned();
    let out = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    let (svg, dxf, pdf_) = (out("a.svg"), out("a.dxf"), out("a.pdf"));
    let (code, v, err) = run(&["part-drawing", &part, "--title", &title, "--to", &svg, "--to", &dxf, "--to", &pdf_]);
    assert_eq!(code, 0, "{v} {err}");
    let words = told(&v);
    for size in ["front view, x 60", "front view, z 10", "top view, y 40", "top view, x 20", "top view, y 20", "top view, Ø6 THRU"] {
        assert!(words.contains(&format!("[size] {size}")), "{size}: {words}");
    }
    // The lines of the DXF, by layer: the front view stands at (40, 88), the top at (40, 128), the right one at (130, 88).
    let lines = |file: &str| -> Vec<(String, [f64; 4])> {
        let text = std::fs::read_to_string(file).expect("the drawing");
        assert!(text.ends_with("0\nEOF\n"));
        let l: Vec<&str> = text.lines().collect();
        l.windows(12).step_by(2).filter(|w| w[0] == "0" && w[1] == "LINE").map(|w| (w[3].to_string(), [5, 7, 9, 11].map(|i| w[i].parse().expect("a number")))).collect()
    };
    let all = lines(&dxf);
    // How long the upright lines of a layer are at this place across, between two heights.
    let upright = |all: &[(String, [f64; 4])], layer: &str, x: f64, lo: f64, hi: f64| all.iter().filter(|l| l.0 == layer && (l.1[0] - x).abs() < 0.02 && (l.1[2] - x).abs() < 0.02 && l.1[1].min(l.1[3]) > lo - 0.02 && l.1[1].max(l.1[3]) < hi + 0.02).map(|l| (l.1[1] - l.1[3]).abs()).sum::<f64>();
    // The walls of the hole, 17 and 23 mm from the corner, are hidden in the front and in the right view, over the whole 10 mm.
    for x in [57., 63., 147., 153.] {
        close(upright(&all, "HIDDEN", x, 88., 98.), 10., 0.01);
        assert_eq!(upright(&all, "VISIBLE", x, 88., 98.), 0.);
    }
    // The outlines are seen, and nothing hidden is drawn over them.
    for (x, lo, hi, long) in [(40., 88., 98., 10.), (100., 88., 98., 10.), (40., 128., 168., 40.), (100., 128., 168., 40.), (130., 88., 98., 10.), (170., 88., 98., 10.)] {
        close(upright(&all, "VISIBLE", x, lo, hi), long, 0.01);
        assert_eq!(upright(&all, "HIDDEN", x, lo, hi), 0., "{x}");
    }
    // The hole is a seen circle of 3 mm about (60, 148).
    let round: f64 = all.iter().filter(|l| l.0 == "VISIBLE" && [0, 2].iter().all(|k| ((l.1[*k] - 60.).hypot(l.1[k + 1] - 148.) - 3.).abs() < 0.01)).map(|l| (l.1[0] - l.1[2]).hypot(l.1[1] - l.1[3])).sum();
    close(round, 6. * PI, 0.005);
    // The PDF is read by the reader of drawings: its words, the angle and the unit.
    let (_, v, _) = run(&["drawing", &pdf_, "--must", "part no. br-10 + ø6 thru + tolerances iso 2768-m", "--expect", "third angle"]);
    assert_eq!((result(&v, "it says \"part no. br-10\""), result(&v, "it says \"ø6 thru\""), result(&v, "it says \"tolerances iso 2768-m\""), result(&v, "angle of projection"), result(&v, "unit of the sizes")), ("PASS", "PASS", "PASS", "PASS", "PASS"));
    let s = std::fs::read_to_string(&svg).expect("the drawing");
    assert!(s.starts_with("<svg") && s.ends_with("</svg>\n") && s.contains("class=\"hidden\"") && s.contains("Ø6 THRU"));
    // First angle at half the size: the top view stands below. Its corner is at (40 + 20 + 30, 88), and the front view 20 + 30 higher.
    let first = t.write("b.title", &swap(&swap(TITLE, "= third", "= first"), "1:1", "1:2")).to_string_lossy().into_owned();
    let b = out("b.dxf");
    assert_eq!(run(&["part-drawing", &part, "--title", &first, "--to", &b]).0, 0);
    let all = lines(&b);
    close(upright(&all, "VISIBLE", 90., 88., 108.), 20., 0.01);
    close(upright(&all, "HIDDEN", 90. + 8.5, 138., 143.), 5., 0.01);
    // A sheet that is too small, and a file that is there.
    let small = t.write("c.title", &swap(&swap(TITLE, "sheet = A3", "sheet = A4"), "scale = 1:1", "scale = 2:1")).to_string_lossy().into_owned();
    let (code, _, err) = run(&["part-drawing", &part, "--title", &small, "--to", &out("c.svg")]);
    assert!(code == 2 && err.contains("larger sheet"), "{err}");
    assert_eq!(run(&["part-drawing", &part, "--title", &title, "--to", &svg]).0, 2);
    // A cone from 20 to 28 mm has both widths and the places of its ends.
    let cone = t.0.join("cone.stl");
    std::fs::write(&cone, turned(&[(0., 0.), (0., 10.), (30., 14.), (30., 0.)])).expect("written");
    let (code, v, _) = run(&["part-drawing", &cone.to_string_lossy(), "--title", &title, "--to", &out("cone.svg")]);
    assert_eq!((result(&v, "every face has its size"), code), ("PASS", 0));
    assert!(told(&v).contains("[size] right view, CONE Ø28 TO Ø20") && told(&v).contains("[size] front view, x 30"), "{v}");
    // A ball has no face that is named here: drawn, and said to be without a size.
    let ball = t.0.join("ball.stl");
    let half: Vec<(f32, f32)> = (0..=12).map(|k| { let a = k as f32 * std::f32::consts::PI / 12.; (20. - 20. * a.cos(), if k % 12 == 0 { 0. } else { 20. * a.sin() }) }).collect();
    std::fs::write(&ball, turned(&half)).expect("written");
    let (code, v, _) = run(&["part-drawing", &ball.to_string_lossy(), "--title", &title, "--to", &out("ball.svg")]);
    assert_eq!((result(&v, "every face has its size"), code), ("Not checked", 5));
}

#[test]
fn row_26_title_block_revision_block_and_who_signed() {
    let (signed, revision) = ("drawn, checked and approved", "revision and its list of changes");
    let ask = |old: &str, new: &str| { let (code, v, _) = typed("title-block", "a.title", &swap(TITLE, old, new), &[]); (code, v) };
    let (code, v, _) = typed("title-block", "a.title", TITLE, &[]);
    assert_eq!((result(&v, signed), result(&v, revision), code), ("PASS", "PASS", 0));
    assert!(told(&v).contains("[change B] hole 8 to 6 mm, 2026-12-20 by Ann Poe"));
    // One person twice, a signature before the one that it rests on, and none yet.
    for (old, new, say, code) in [
        ("checker = Bo Lund", "checker = ann  poe", "FAIL", 3),
        ("Cy Dent, 2026-12-22", "Cy Dent, 2026-12-20", "FAIL", 3),
        ("approver = Cy Dent, 2026-12-22\n", "", "Not checked", 5),
        ("checker = Bo Lund", "checker = TBD", "Not checked", 5),
    ] {
        let (got, v) = ask(old, new);
        assert_eq!((result(&v, signed), got), (say, code), "{new}");
    }
    // A word that holds the place is no material and no tolerance.
    for (old, new) in [("6061-T6, AMS 4027", "TBD"), ("ISO 2768-m", "-")] {
        let (code, v) = ask(old, new);
        assert_eq!((result(&v, "the title block is filled in"), code), ("Not checked", 5), "{new}");
    }
    // The title and the last change differ, a change goes backwards, or none is listed.
    for (old, new) in [("revision = B", "revision = C"), ("change = A:", "change = C:"), ("first issue, 2026-12-01", "first issue, 2026-12-21")] {
        let (code, v) = ask(old, new);
        assert_eq!((result(&v, revision), code), ("FAIL", 3), "{new}");
    }
    // Approved before the last change was made.
    let late = swap(&swap(TITLE, "hole 8 to 6 mm, 2026-12-20", "hole 8 to 6 mm, 2026-12-23"), "ISO 2768-m", "ISO 2768-m");
    assert_eq!(result(&typed("title-block", "a.title", &late, &[]).1, revision), "FAIL");
    let unseen = swap(&swap(TITLE, "hole 8 to 6 mm, 2026-12-20", "hole 8 to 6 mm, 2026-12-22"), "ISO 2768-m", "ISO 2768-f");
    assert_eq!(result(&typed("title-block", "a.title", &unseen, &[]).1, revision), "FAIL", "checked a day before the change");
    refuses("title-block", "a.title", &swap(TITLE, "part number = BR-10\n", ""), &[], "part number");
    refuses("title-block", "a.title", &swap(TITLE, "Bo Lund, 2026-12-21", "Bo Lund, 21.12.2026"), &[], "a date such as");
    refuses("title-block", "a.title", &swap(TITLE, "end of the title block\n", ""), &[], "may be cut");
    // It stands on the sheet that is drawn: each word of it, in the PDF.
    let t = folder();
    let part = t.write("part.step", &plate([60., 40., 10.], None)).to_string_lossy().into_owned();
    let title = t.write("a.title", TITLE).to_string_lossy().into_owned();
    let to = t.0.join("a.pdf").to_string_lossy().into_owned();
    assert_eq!(run(&["part-drawing", &part, "--title", &title, "--to", &to]).0, 0);
    let words = told(&run(&["drawing", &to]).1);
    for w in ["PART NO. BR-10", "REV B", "TITLE Plate", "MATERIAL 6061-T6, AMS 4027", "SCALE 1:1", "DRAWN Ann Poe 2026-12-20", "CHECKED Bo Lund 2026-12-21", "APPROVED Cy Dent 2026-12-22", "hole 8 to 6 mm"] {
        assert!(words.contains(w), "{w}: {words}");
    }
}

/// An .inp file of these nodes and elements.
fn inp(at: &[[f64; 3]], kind: &str, elements: &[Vec<usize>]) -> String {
    let mut s = String::from("*HEADING\nmade by a test\n*NODE, NSET=ALL\n");
    at.iter().enumerate().for_each(|(i, p)| s += &format!("{}, {:?}, {:?}, {:?}\n", i + 1, p[0], p[1], p[2]));
    s += &format!("*ELEMENT, TYPE={kind}, ELSET=PART\n");
    elements.iter().enumerate().for_each(|(i, e)| s += &format!("{}, {}\n", i + 1, e.iter().map(|n| (n + 1).to_string()).collect::<Vec<_>>().join(", ")));
    s
}

/// A bar of 100 x 10 x 10 mm along x: bricks of 8 nodes, or six tetrahedra of 10 nodes in each cell.
fn bar(nx: usize, ny: usize, nz: usize, bricks: bool) -> String {
    let mut at: Vec<[f64; 3]> = vec![];
    let mut known: std::collections::HashMap<[i64; 3], usize> = Default::default();
    let mut node = |p: [f64; 3]| *known.entry(p.map(|v| (v * 1e6).round() as i64)).or_insert_with(|| { at.push(p); at.len() - 1 });
    let mut elements = vec![];
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                let c = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]].map(|d: [usize; 3]| [(i + d[0]) as f64 * 100. / nx as f64, (j + d[1]) as f64 * 10. / ny as f64, (k + d[2]) as f64 * 10. / nz as f64]);
                if bricks {
                    elements.push(c.iter().map(|p| node(*p)).collect::<Vec<_>>());
                    continue;
                }
                for t in [[0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6], [0, 5, 1, 6usize]] {
                    let q = t.map(|m| c[m]);
                    let mut e: Vec<usize> = q.iter().map(|p| node(*p)).collect();
                    e.extend([(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3usize)].map(|(a, b): (usize, usize)| node([0, 1, 2].map(|k| (q[a][k] + q[b][k]) / 2.))));
                    elements.push(e);
                }
            }
        }
    }
    inp(&at, if bricks { "C3D8I" } else { "C3D10" }, &elements)
}

/// A quarter of a plate of 100 x 100 x 2 mm with a hole of 10 mm in its middle: `n` bricks round the quarter and as many outward, smaller at the hole.
fn holed(n: usize) -> String {
    let mut at = vec![];
    for k in 0..2 {
        for i in 0..=n {
            let t = PI / 2. * i as f64 / n as f64;
            let (c, s) = (if i == n { 0. } else { t.cos() }, if i == 0 { 0. } else { t.sin() });
            let far = 50. / c.max(s);
            for j in 0..=n {
                let f = (27f64.powf(j as f64 / n as f64) - 1.) / 26.;
                at.push([5. * c + (far - 5.) * c * f, 5. * s + (far - 5.) * s * f, 2. * k as f64]);
            }
        }
    }
    let id = |i: usize, j: usize, k: usize| k * (n + 1) * (n + 1) + i * (n + 1) + j;
    let elements: Vec<Vec<usize>> = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| (0..2).flat_map(|k| [id(i, j, k), id(i, j + 1, k), id(i + 1, j + 1, k), id(i + 1, j, k)]).collect()).collect();
    inp(&at, "C3D8", &elements)
}

/// The answer to a model beside these meshes.
fn fe(meshes: &[(&str, String)], text: &str) -> (i32, Value, String) {
    let t = folder();
    meshes.iter().for_each(|(n, m)| { t.write(n, m); });
    let f = t.write("a.fe", &format!("statics fe 1\nmesh unit = mm\n{text}\nend of the model\n")).to_string_lossy().into_owned();
    run(&["fe", &f])
}

const STRESS: &str = "largest von Mises stress";
const MOVE: &str = "largest deflection";

#[test]
fn row_89_stress_and_stiffness_of_a_real_part() {
    let steel = "job = static\nE = 200 GPa\nnu = 0.3\n";
    // Pulled evenly, 100 MPa: every element gives 100 MPa, 0.05 mm along and 0.0015 mm each way across.
    let pull = format!("{steel}mesh = a.inp\nfix = plane x 0 mm: x\nfix = plane y 0 mm: y\nfix = plane z 0 mm: z\nload = plane x 100 mm: pressure -100 MPa\nallowable stress = 90 MPa\nsafety factor = 1");
    for bricks in [true, false] {
        let (code, v, err) = fe(&[("a.inp", bar(3, 2, 2, bricks))], &pull);
        assert_eq!(code, 3, "{err}");
        close(value(&v, STRESS), 100., 1e-5);
        close(value(&v, MOVE), (0.05f64.powi(2) + 2. * 0.0015f64.powi(2)).sqrt(), 1e-5);
        assert!(told(&v).contains("the supports push with -10000 "), "{v}");
    }
    // A beam held at one end with 100 N at the other: 100 x 100^3 / (3 E I) and the part of the shear give 0.2016 mm, a little less with the end held whole, and at
    // 25 mm from the support 100 x 75 x 5 / 833.33 = 45 MPa. A second program with the same elements gives 0.19826 and 0.19807 mm.
    let beam = |more: &str| format!("{steel}mesh = a.inp\n{more}fix = plane x 0 mm: x y z\nload = plane x 100 mm: force 0 0 -100 N\nstress away from = plane x 0 mm, 24.9 mm\nallowable stress = 100 MPa\nsafety factor = 2\nmost deflection = 0.25 mm");
    for (first, second, moved) in [(bar(8, 2, 2, true), bar(16, 3, 3, true), 0.198260), (bar(4, 1, 1, false), bar(8, 2, 2, false), 0.198)] {
        let (code, v, err) = fe(&[("a.inp", first), ("b.inp", second)], &beam("finer mesh = b.inp\n"));
        close(value(&v, MOVE), moved, 6e-3);
        close(value(&v, STRESS), 45., 0.04);
        assert_eq!((result(&v, STRESS), result(&v, MOVE), code), ("PASS", "PASS", 0), "{v} {err}");
    }
    // One mesh alone does not show that the number holds.
    let (code, v, _) = fe(&[("a.inp", bar(8, 2, 2, true))], &beam(""));
    assert_eq!((result(&v, STRESS), result(&v, MOVE), code), ("Not checked", "Not checked", 5));
    // A plate with a hole, pulled with 100 MPa. Its curves give 3.03 times that for a long plate, and this one is as long as it is wide. The second program gives 309.69 MPa.
    let plate = format!("{steel}mesh = a.inp\nfiner mesh = b.inp\nfix = plane x 0 mm: x\nfix = plane y 0 mm: y\nfix = plane z 0 mm: z\nload = plane x 50 mm: pressure -100 MPa\nallowable stress = 330 MPa\nsafety factor = 1");
    let (code, v, err) = fe(&[("a.inp", holed(8)), ("b.inp", holed(16))], &plate);
    close(value(&v, STRESS), 309.6945, 1e-4);
    close(value(&v, STRESS), 303.2, 0.03);
    assert!(told(&v).contains("largest stress at 0 5 "), "{v} {err}");
    assert_eq!((result(&v, STRESS), code), ("PASS", 5), "no limit for the deflection was typed");
    // 1 percent of change is not reached yet: 301.78 to 309.69 are 2.6.
    let (_, v, _) = fe(&[("a.inp", holed(8)), ("b.inp", holed(16))], &format!("{plate}\nchange allowed = 1 percent"));
    assert_eq!(result(&v, STRESS), "Not checked");
    // The finer mesh moved it by about 8 MPa: 312 MPa is nearer than that, though both meshes are under it.
    let (_, v, _) = fe(&[("a.inp", holed(8)), ("b.inp", holed(16))], &swap(&plate, "= 330 MPa", "= 312 MPa"));
    assert_eq!(result(&v, STRESS), "Not checked", "{v}");
    // A distance that leaves out the whole part leaves no stress to pass.
    let (code, _, err) = fe(&[("a.inp", bar(3, 1, 1, true))], &swap(&beam(""), "24.9 mm", "500 mm"));
    assert!(code == 2 && err.contains("leaves nothing"), "{err}");
    // Its own weight: 7850 kg/m3 x 1e-5 m3 x 9.81 = 0.77009 N.
    let own = format!("{steel}mesh = a.inp\ndensity = 7850 kg/m3\nfix = plane x 0 mm: x y z\ngravity = 0 0 -9.81 m/s2");
    assert!(told(&fe(&[("a.inp", bar(4, 1, 1, false))], &own).1).contains(" 0.7701 N"));
    // Free to turn, a place with no face, a mesh that is no finer, a mesh of an unknown kind and a cut file.
    let a = || ("a.inp", bar(3, 1, 1, true));
    for (meshes, text, word) in [
        (vec![a()], swap(&beam(""), "plane x 0 mm: x y z", "plane x 0 mm: x"), "a.inp"),
        (vec![a()], swap(&beam(""), "plane x 100 mm: force", "plane x 90 mm: force"), "no face there"),
        (vec![a(), ("b.inp", bar(3, 1, 1, true))], beam("finer mesh = b.inp\n"), "not finer"),
        (vec![("a.inp", swap(&bar(3, 1, 1, true), "C3D8I", "C3D6"))], beam(""), "not worked here"),
        (vec![a()], swap(&beam(""), "force 0 0 -100 N", "force 0 0 -100"), "force"),
    ] {
        let (code, v, err) = fe(&meshes, &text);
        assert!(code == 2 && v.is_null() && err.contains(word), "{word}: {code} {err}");
    }
}

#[test]
fn row_92_steady_temperature_of_a_part() {
    // 100 C at one end, air of 20 C at the other with 50 W/m2K, and 50 W/mK between: 80 / (0.1 / 50 + 1 / 50) = 3636.36 W/m2 over 1 cm2 is 0.363636 W, and the
    // far end is at 20 + 3636.36 / 50 = 92.7273 C. The temperature runs straight, so every mesh gives it.
    let (hot, cold, through) = ("highest temperature", "lowest temperature", "heat that comes in at set temperatures");
    let text = "job = heat\nmesh = a.inp\nfiner mesh = b.inp\nconductivity = 50 W/m/K\ntemperature = plane x 0 mm: 100 C\nconvection = plane x 100 mm: 50 W/m2/K, 20 C\nmost temperature = 110 C";
    for bricks in [true, false] {
        let (code, v, err) = fe(&[("a.inp", bar(4, 1, 1, bricks)), ("b.inp", bar(8, 2, 2, bricks))], text);
        close(value(&v, hot), 100., 1e-9);
        close(value(&v, cold), 20. + 80. / 0.022 / 50., 1e-7);
        close(value(&v, through), 80. / 0.022 * 1e-4, 1e-6);
        assert_eq!((result(&v, hot), code), ("PASS", 0), "{err}");
    }
    // 0.5 W into the far end: 100 + 0.5 x 0.1 / (50 x 1e-4) = 110 C, and 0.5 W leave at the near one.
    let flow = swap(text, "convection = plane x 100 mm: 50 W/m2/K, 20 C", "flow = plane x 100 mm: 0.5 W");
    let meshes = || [("a.inp", bar(4, 1, 1, false)), ("b.inp", bar(8, 2, 2, false))];
    let (_, v, _) = fe(&meshes(), &flow);
    close(value(&v, hot), 110., 1e-7);
    close(value(&v, through), -0.5, 1e-6);
    assert_eq!(fe(&meshes(), &swap(&flow, "= 110 C", "= 109 C")).0, 3);
    // Nothing that says how warm it is, two temperatures at one place, and one mesh only.
    let (code, _, err) = fe(&meshes(), &swap(&flow, "temperature = plane x 0 mm: 100 C\n", ""));
    assert!(code == 2 && err.contains("how warm"), "{err}");
    let (code, _, err) = fe(&meshes(), &swap(text, "most temperature", "temperature = plane y 0 mm: 50 C\nmost temperature"));
    assert!(code == 2 && err.contains("two temperatures"), "{err}");
    assert_eq!(fe(&meshes(), &swap(text, "finer mesh = b.inp\n", "")).0, 5);
}

#[test]
fn row_93_natural_frequencies_of_a_part() {
    // A bar of 100 x 10 x 10 mm of steel held at one end: 1.8751^2 / (2 pi) sqrt(E I / (rho A L^4)) = 815.38 Hz, the same each way across. The second program with the
    // same elements gives 817.72 Hz, twice, and the next ones only from 4955.7 on.
    let text = "job = modes\nmesh = a.inp\nfiner mesh = b.inp\nE = 200 GPa\nnu = 0.3\ndensity = 7850 kg/m3\nfix = plane x 0 mm: x y z\nmodes = 3\nleast frequency = 800 Hz";
    let meshes = || [("a.inp", bar(8, 2, 2, true)), ("b.inp", bar(16, 3, 3, true))];
    let (code, v, err) = fe(&meshes(), text);
    close(value(&v, "frequency 1"), 817.723, 1e-4);
    close(value(&v, "frequency 2"), 817.723, 1e-4);
    close(value(&v, "frequency 1"), 815.3807, 5e-3);
    assert!(value(&v, "frequency 3") > 4000., "{v}");
    assert_eq!((result(&v, "frequency 1"), code), ("PASS", 0), "{err}");
    assert_eq!(fe(&meshes(), &swap(text, "= 800 Hz", "= 830 Hz")).0, 3);
    // Tetrahedra of ten nodes: 827.83 and 818.10 Hz with six and ten along the bar.
    let (_, v, _) = fe(&[("a.inp", bar(6, 1, 1, false)), ("b.inp", bar(10, 2, 2, false))], text);
    close(value(&v, "frequency 1"), 818.101, 1e-4);
    // One mesh is not enough, and a part that nothing holds has no answer here.
    assert_eq!(fe(&meshes(), &swap(text, "finer mesh = b.inp\n", "")).0, 5);
    let (code, _, err) = fe(&meshes(), &swap(text, "fix = plane x 0 mm: x y z\n", ""));
    assert!(code == 2 && err.contains("nothing holds"), "{err}");
}

#[test]
fn row_16_a_shape_from_loads_and_limits() {
    // Half of a beam on two supports, 30 x 10 cells, half of the material. A second program of the same method gives a load times way of 225.4886 for a stiffness of 1
    // (and 203.17 for 60 x 20 cells, as the published programs do), so 0.2254886 N mm with 1 GPa and 1 N; spread evenly the same material gives 0.9845548.
    let text = "statics topology 1\ncells = 30 10\ncell size = 1 mm\nthickness = 1 mm\nE = 1 GPa\nnu = 0.3\nfix = 0 0 to 0 10: x\nfix = 30 0 to 30 0: y\nload = 0 10 to 0 10: 0 -1 N\nkeep = 50 percent\nmost deflection = 0.23 mm\nend of the topology\n";
    let t = folder();
    let f = t.write("a.topology", text).to_string_lossy().into_owned();
    let svg = t.0.join("a.svg").to_string_lossy().into_owned();
    let (code, v, err) = run(&["topology", &f, "--svg", &svg]);
    assert_eq!(code, 0, "{v} {err}");
    close(value(&v, "load times its way"), 0.2254886, 2e-3);
    close(value(&v, "deflection at the load"), 0.2254886, 2e-3);
    close(value(&v, "the same with the material spread evenly"), 0.9845548, 1e-5);
    assert_eq!((value(&v, "material kept"), value(&v, "volume")), (50., 150.));
    // The two flanges are full, and the middle of the upper right is empty.
    let rows: Vec<Vec<char>> = v["lines"].as_array().expect("lines").iter().map(|l| l.as_str().expect("a row").chars().collect()).collect();
    assert_eq!((rows.len(), rows[0].len()), (10, 30));
    assert!((0..18).all(|x| rows[0][x] == '#') && (0..30).all(|x| rows[9][x] == '#') && (26..30).all(|x| rows[0][x] == ' '), "{v}");
    assert!(std::fs::read_to_string(&svg).expect("the picture").matches("<rect").count() > 100);
    // A small one: the least material for a limit holds it, and three percent less does not.
    let small = "statics topology 1\ncells = 12 4\ncell size = 1 mm\nthickness = 1 mm\nE = 1 GPa\nnu = 0.3\nfix = 0 0 to 0 4: x y\nload = 12 0 to 12 0: 0 -1 N\nLIMIT\nend of the topology\n";
    let ask = |limit: &str| typed("topology", "a.topology", &small.replace("LIMIT", limit), &[]);
    let whole = value(&ask("keep = 100 percent").1, "deflection at the load");
    let most = format!("most deflection = {:.5} mm", 1.8 * whole);
    let (code, v, _) = ask(&most);
    assert_eq!(code, 0, "{v}");
    let kept = value(&v, "material kept");
    assert!(value(&v, "deflection at the load") <= 1.8 * whole + 1e-5 && kept < 80. && kept > 30., "{v}");
    assert_eq!(ask(&format!("keep = {:.3} percent\n{most}", kept - 3.)).0, 3);
    // Less than the whole part can do, and a place that has to stay empty.
    assert_eq!(ask(&format!("most deflection = {:.5} mm", 0.9 * whole)).0, 3);
    let v = ask("empty = 4 1 to 8 3\nkeep = 60 percent").1;
    let rows: Vec<Vec<char>> = v["lines"].as_array().expect("lines").iter().map(|l| l.as_str().expect("a row").chars().collect()).collect();
    assert!((1..3).all(|y| (4..8).all(|x| rows[y][x] == ' ')), "{v}");
    for (limit, word) in [("keep = 0 percent", "more than 0"), ("", "enter keep"), ("empty = 0 0 to 12 4\nkeep = 50 percent", "cannot be kept"), ("load = 13 0 to 13 0: 0 -1 N\nkeep = 50 percent", "inside of")] {
        let (code, _, err) = ask(limit);
        assert!(code == 2 && err.contains(word), "{limit}: {err}");
    }
}

const FRAME: &str = "statics frame 1\ndensity = 7850 kg/m3\nstock length = 2 m\nsaw cut = 3 mm\nprofile = SQ40: width 40 mm, height 40 mm, wall 3 mm\nnode = A: 0 0 0\nnode = B: 1000 0 0\nnode = C: 1000 600 0\nnode = D: 0 600 0\nnode = E: 500 0 0\nnode = F: 500 600 0\nmember = bottom: from A miter, to B miter, profile SQ40, up 0 0 1\nmember = right: from B miter, to C miter, profile SQ40, up 0 0 1\nmember = top: from C miter, to D miter, profile SQ40, up 0 0 1\nmember = left: from D miter, to A miter, profile SQ40, up 0 0 1\nmember = middle: from E butt, to F butt, profile SQ40, up 0 0 1\nend of the frame\n";

#[test]
fn row_13_a_welded_frame_with_its_cut_list() {
    // 1000 x 600 mm between centre lines: mitered at 45 deg the outsides are 1040 and 640. The middle bar stops at the two faces: 600 - 40 = 560.
    let (code, v, err) = typed("frame", "a.frame", FRAME, &[]);
    assert_eq!(code, 0, "{err}");
    for (m, long) in [("bottom", 1040.), ("top", 1040.), ("left", 640.), ("right", 640.), ("middle", 560.)] {
        close(value(&v, &format!("{m}, sawn length")), long, 1e-12);
    }
    assert!(told(&v).contains("[cut] 2 x SQ40, 1040 mm, ends 45 and 45 deg off square, long on one side: bottom, top") && told(&v).contains("[cut] 1 x SQ40, 560 mm, ends 0 and 0 deg off square: middle"), "{v}");
    // 40^2 - 34^2 = 444 mm2 along 2 x 1000 + 2 x 600 + 560 = 3760 mm, 7850 kg/m3.
    close(value(&v, "mass"), 444. * 3760. * 7.85e-6, 1e-12);
    // Each miter: 2 sides of 40 and 2 slants of 40 sqrt 2. Each end of the middle: 160.
    close(value(&v, "length of the welds"), 4. * (80. + 80. * 2f64.sqrt()) + 320., 1e-9);
    // Bars of 2 m: 1040 + 640 (+3) leave 317, twice, and the 560 needs a third.
    assert_eq!(value(&v, "SQ40, bars of 2000 mm"), 3.);
    assert!(told(&v).contains("[bar] SQ40 1: 1040 + 640 mm, 317 mm left"), "{v}");
    // A brace at 45 deg from side to side: 300 sqrt 2 less 20 sqrt 2 at each end, and its long side 20 more at each.
    let brace = swap(FRAME, "node = E: 500 0 0\nnode = F: 500 600 0", "node = E: 300 0 0\nnode = F: 0 300 0");
    let (code, v, _) = typed("frame", "a.frame", &brace, &[]);
    close(value(&v, "middle, sawn length"), 260. * 2f64.sqrt() + 40., 1e-9);
    assert!(told(&v).contains("ends 45 and 45 deg off square, long on one side: middle") && code == 0, "{v}");
    // The same brace from the lower to the upper bar: its ends are parallel, so it is another piece.
    let across = swap(FRAME, "node = E: 500 0 0\nnode = F: 500 600 0", "node = E: 200 0 0\nnode = F: 800 600 0");
    let (_, v, err) = typed("frame", "a.frame", &across, &[]);
    assert!(told(&v).contains("ends 45 and 45 deg off square, long on opposite sides: middle"), "{v} {err}");
    // Two through and two butted instead of the miters: 1040 square, and 560 between them.
    let square = FRAME.replace("miter, to B miter", "through, to B through").replace("from C miter, to D miter", "from C through, to D through").replace("from B miter, to C miter", "from B butt, to C butt").replace("from D miter, to A miter", "from D butt, to A butt");
    let (_, v, err) = typed("frame", "a.frame", &square, &[]);
    close(value(&v, "bottom, sawn length"), 1040., 1e-12);
    close(value(&v, "left, sawn length"), 560., 1e-12);
    assert!(told(&v).contains("[cut] 3 x SQ40, 560 mm, ends 0 and 0"), "{v} {err}");
    // A piece that is longer than the stock.
    assert_eq!(typed("frame", "a.frame", &swap(FRAME, "= 2 m", "= 1 m"), &[]).0, 3);
    refuses("frame", "a.frame", &swap(FRAME, "from E butt", "from E miter"), &[], "one other member that is mitered");
    refuses("frame", "a.frame", &swap(FRAME, "node = E: 500 0 0", "node = E: 500 30 0"), &[], "no member goes through");
    let flat = FRAME.replace("wall 3 mm\n", "wall 3 mm\nprofile = FL: width 60 mm, height 40 mm, wall 3 mm\n").replace("to C miter, profile SQ40", "to C miter, profile FL");
    refuses("frame", "a.frame", &flat, &[], "does not meet");
}

/// A crank of 30 mm, a rod of 100 mm and a piston on a rail along x.
const CRANK: &str = "statics assembly 1\nground = base\nplace = base.pin: at 0 0 0, z 0 0 1, x 1 0 0\nplace = base.rail: at 0 0 0, z 1 0 0, x 0 1 0\nplace = crank.big: at 0 0 0, z 0 0 1, x 1 0 0\nplace = crank.small: at 30 0 0, z 0 0 1, x 1 0 0\nplace = rod.big: at 0 0 0, z 0 0 1, x 1 0 0\nplace = rod.small: at 100 0 0, z 0 0 1, x 1 0 0\nplace = piston.pin: at 0 0 0, z 0 0 1, x 1 0 0\nplace = piston.rail: at 0 0 0, z 1 0 0, x 0 1 0\njoint = J1: kind hinge, on base.pin, part crank.big\njoint = J2: kind hinge, on crank.small, part rod.big\njoint = J3: kind hinge, on rod.small, part piston.pin\njoint = J4: kind slider, on base.rail, part piston.rail, from 60 mm, to 140 mm\ndrive = J1: 0 deg to 180 deg in 6\ntrack = piston.pin\nbox = crank: 0 -5 0 to 30 5 4\nbox = rod: 0 -4 5 to 100 4 9\nbox = piston: -20 -15 0 to 20 15 9\nend of the assembly\n";

#[test]
fn row_18_an_assembly_with_joints_and_their_range() {
    let (code, v, err) = typed("assembly", "a.assembly", CRANK, &[]);
    assert_eq!(code, 0, "{v} {err}");
    // The piston is at 30 cos t + sqrt(100^2 - (30 sin t)^2): 130 at 0, 95.3939 at 90 and 70 at 180 deg.
    assert_eq!((value(&v, "parts"), value(&v, "free movements left")), (4., 0.));
    close(value(&v, "J4, most"), 130., 1e-8);
    close(value(&v, "J4, least"), 70., 1e-8);
    let line = told(&v).lines().find(|l| l.starts_with("[J1 at 90 deg]")).expect("that step").to_string();
    assert!(line.contains("J4 95.39 mm") && line.contains("piston.pin at 95.39 0 0"), "{line}");
    // The rod leans by asin(0.3) = 17.4576 deg at 90 deg: against the crank -90 - 17.4576.
    assert!(line.contains("J2 -107.5 deg"), "{line}");
    assert_eq!((result(&v, "J4, range of motion"), result(&v, "every joint closes over the whole drive"), result(&v, "parts keep clear of each other")), ("PASS", "PASS", "PASS"));
    let with = |a: &str, z: &str| typed("assembly", "a.assembly", &swap(CRANK, a, z), &[]);
    // The rail ends too soon.
    let (code, v, _) = with("from 60 mm", "from 80 mm");
    close(check(&v, "J4, range of motion")["margin"].as_f64().expect("a margin"), -10., 1e-6);
    assert_eq!((result(&v, "J4, range of motion"), code), ("FAIL", 3));
    // A rod of 25 mm does not reach round the crank of 30.
    let (code, v, _) = with("rod.small: at 100 0 0", "rod.small: at 25 0 0");
    assert_eq!((result(&v, "every joint closes over the whole drive"), code), ("FAIL", 3));
    // A rail that runs the other way on the piston leaves no gap either, and is not closed.
    let (code, v, _) = with("place = piston.rail: at 0 0 0, z 1 0 0", "place = piston.rail: at 0 0 0, z -1 0 0");
    assert_eq!((result(&v, "every joint closes over the whole drive"), code), ("FAIL", 3));
    // A crank as high as the piston runs into it when the piston comes near: at 180 deg the crank lies from 0 to -30, at 0 deg from 0 to 30, and the piston from 50 on.
    // With a piston of 90 mm to the crank side they meet at once.
    let (code, v, _) = with("piston: -20", "piston: -110");
    assert_eq!((result(&v, "parts keep clear of each other"), code), ("FAIL", 3));
    // Without its rail the piston hangs loose: the rod and the piston can still turn.
    let (code, v, _) = with("joint = J4: kind slider, on base.rail, part piston.rail, from 60 mm, to 140 mm\n", "");
    assert_eq!((result(&v, "nothing is left loose"), value(&v, "free movements left"), code), ("Not checked", 2., 5));
    // Fixed one on the other, turned and moved: (10, 0, 0) on a part that is turned by 90 deg about z at (5, 5, 5) is at (5, 15, 5).
    let fixed = "statics assembly 1\nground = base\nplace = base.top: at 5 5 5, z 0 0 1, x 0 1 0\nplace = lid.under: at 0 0 0, z 0 0 1, x 1 0 0\nplace = lid.tip: at 10 0 0, z 0 0 1, x 1 0 0\njoint = J: kind fixed, on base.top, part lid.under\ntrack = lid.tip\nend of the assembly\n";
    let (_, v, _) = typed("assembly", "a.assembly", fixed, &[]);
    assert!(told(&v).contains("lid.tip at 5 15 5"), "{v}");
    refuses("assembly", "a.assembly", &swap(CRANK, "on base.pin", "on base.pim"), &[], "no place base.pim");
    refuses("assembly", "a.assembly", &swap(CRANK, "ground = base", "ground = frame"), &[], "no joint leads");
    refuses("assembly", "a.assembly", &swap(CRANK, "end of the assembly\n", ""), &[], "may be cut");
}

const GEARS: &str = "statics transmission 1\npower = 5 kW\nspeed = 1450 rpm\nefficiency = 98 percent\nlife = 20000 h\nmodules = 2 2.5 3 4 5 6\nshaft sizes = 20 25 30 35 40 45 50 60\nbearing = A: bore 20 mm, C 12.7 kN\nbearing = B: bore 25 mm, C 14 kN\nbearing = C: bore 25 mm, C 17.8 kN\nbearing = D: bore 30 mm, C 19.5 kN\nbearing = E: bore 30 mm, C 28.1 kN\nbearing = F: bore 40 mm, C 29.6 kN\nstage = 1: pinion teeth 20, gear teeth 60, width 10, load factor 1.8, pinion J 0.34, gear J 0.41\nstage = 2: pinion teeth 20, gear teeth 50, width 12, load factor 1.8, pinion J 0.34, gear J 0.41\ngear modulus = 206 GPa\ngear poisson ratio = 0.3\nallowable bending stress = 300 MPa\nallowable contact stress = 1100 MPa\nshaft = 1: span 120 mm, pinion at 40 mm\nshaft = 2: span 120 mm, gear at 40 mm, pinion at 80 mm\nshaft = 3: span 120 mm, gear at 80 mm\nallowable shaft stress = 60 MPa\nbending notch factor = 2\ntorsion notch factor = 1.6\nend of the transmission\n";

#[test]
fn row_77_a_power_transmission_from_end_to_end() {
    // Every number from a sum of its own in python: 5 kW at 1450 rpm is 32.9286 N m; the second shaft carries that x 3 x 0.98, the third x 2.5 x 0.98 again.
    let (code, v, err) = typed("transmission", "a.transmission", GEARS, &[]);
    assert_eq!(code, 0, "{v} {err}");
    for (name, want) in [
        ("stage 1, module", 2.), ("stage 1, centre distance", 80.), ("stage 2, module", 3.), ("stage 2, centre distance", 105.),
        ("shaft 1, torque", 32.92860891556455), ("shaft 2, torque", 96.81011021175978), ("shaft 3, torque", 237.18477001881146),
        ("shaft 1, largest bending moment", 46.722524915327924), ("shaft 2, largest bending moment", 110.4970142142828), ("shaft 3, largest bending moment", 91.57614883404271),
        ("shaft 1, least diameter", 26.03831105380004), ("shaft 2, least diameter", 35.273462199486346), ("shaft 3, least diameter", 39.97346061324809),
        ("shaft 1, diameter", 30.), ("shaft 2, diameter", 40.), ("shaft 3, diameter", 40.),
        ("shaft 1, bearing 1, C needed", 14.049128853946474), ("shaft 2, bearing 2, C needed", 23.037386900999433), ("shaft 3, bearing 2, C needed", 14.067547144717043),
        ("ratio", 7.5), ("torque out", 237.18477001881146), ("speed out", 1450. / 7.5),
    ] {
        close(value(&v, name), want, 1e-9);
    }
    close(check(&v, "stage 1, contact of the teeth")["margin"].as_f64().expect("a margin"), 1100. / 1052.329024006169 - 1., 1e-7);
    // B with 14 kN is just too weak for the first bearing, and A is too thin for the ends of shaft 2.
    let brg = |v: &Value, n: &str| check(v, n)["detail"].as_str().unwrap_or_default().chars().next();
    for (n, b) in [("shaft 1, bearing 1", 'C'), ("shaft 1, bearing 2", 'A'), ("shaft 2, bearing 1", 'D'), ("shaft 2, bearing 2", 'E'), ("shaft 3, bearing 1", 'F')] {
        assert_eq!(brg(&v, n), Some(b), "{n}");
    }
    // The gear of stage 1 (62 mm to its tip) and shaft 3 (20 mm) in the 105 mm of stage 2.
    close(check(&v, "stage 1, room between its gear and shaft 3")["margin"].as_f64().expect("a margin"), 23., 1e-9);
    let with = |a: &str, z: &str| typed("transmission", "a.transmission", &swap(GEARS, a, z), &[]);
    // Teeth that no module holds, shafts and bearings that the lists do not have, a pinion thinner than its shaft.
    for (a, z, name) in [
        ("modules = 2 2.5 3 4 5 6", "modules = 2 2.5", "stage 2, contact of the teeth"),
        ("30 35 40 45 50 60", "30 35", "shaft 2, diameter"),
        ("bearing = F: bore 40 mm, C 29.6 kN\n", "", "shaft 3, bearing 1"),
        ("pinion teeth 20, gear teeth 60", "pinion teeth 14, gear teeth 42", "stage 1, teeth of the pinion against undercut"),
        ("allowable shaft stress = 60 MPa", "allowable shaft stress = 20 MPa", "stage 1, root of the pinion against its shaft"),
    ] {
        let (code, v, _) = with(a, z);
        assert_eq!((result(&v, name), code), ("FAIL", 3), "{name}");
    }
    let (code, _, err) = with("shaft = 3: span 120 mm, gear at 80 mm\n", "");
    assert!(code == 2 && err.contains("need 3 shafts"), "{err}");
    refuses("transmission", "a.transmission", &swap(GEARS, "end of the transmission\n", ""), &[], "may be cut");
}

const COOLING: &str = "statics cooling 1\nheat = 2 kW\ncoolant density = 1050 kg/m3\ncoolant heat = 3500 J/kg/K\ncoolant viscosity = 0.002 Pa*s\nair = 30 C\nair flow = 0.2 kg/s\nair heat = 1005 J/kg/K\nhottest coolant = 60 C\npipe length = 6 m\npipe roughness = 0.0015 mm\nlosses = 8\npart loss = 20 kPa at 10 l/min\npipes = 8 10 12 16 mm\nfastest = 1.5 m/s\ncooler = C1: UA 70 W/K, loss 12 kPa at 10 l/min\ncooler = C2: UA 110 W/K, loss 15 kPa at 10 l/min\npump = P1: 0 l/min 80 kPa, 10 l/min 60 kPa, 20 l/min 20 kPa\nend of the cooling\n";

#[test]
fn row_82_the_parts_of_a_cooling_system() {
    // Worked by a sum of its own in python. C1 leaves the coolant at 65 C with every pipe; with C2 pipes of 8 and 10 mm run at 1.83 and 1.70 m/s; 12 mm holds.
    let (code, v, err) = typed("cooling", "a.cooling", COOLING, &[]);
    assert_eq!(code, 0, "{v} {err}");
    assert_eq!(check(&v, "a pipe, a cooler and a pump that hold together")["detail"].as_str(), Some("pipe 12 mm, C2, P1"));
    for (name, want) in [("flow", 9.836669630843415), ("pressure of the pump", 60.326660738313166), ("speed in the pipe", 1.44958758825061), ("Reynolds number", 9132.401805978843), ("hottest coolant", 55.01777247465491), ("coldest coolant", 51.69824844366536)] {
        close(value(&v, name), want, 1e-9);
    }
    // 2000 W into 0.2 x 1005 W/K of air.
    close(value(&v, "air out of the cooler"), 30. + 2000. / 201., 1e-12);
    // What the coolant takes up is the heat: 9.83667 l/min x 1050 x 3500 x 3.31952 K = 2000 W.
    close(value(&v, "flow") / 6e4 * 1050. * 3500. * (value(&v, "hottest coolant") - value(&v, "coldest coolant")), 2000., 1e-9);
    assert!(told(&v).contains("[no] pipe 8 mm, C1, P1: 1.841 m/s in the pipe, the coolant gets 66.54 C") && told(&v).contains("[no] pipe 10 mm, C2, P1: 1.701 m/s"), "{v}");
    let with = |a: &str, z: &str| typed("cooling", "a.cooling", &swap(COOLING, a, z), &[]);
    // Faster is allowed: the first pipe does. No cooler is large enough. A pump whose curve ends too soon.
    assert_eq!(check(&with("= 1.5 m/s", "= 2 m/s").1, "a pipe, a cooler and a pump that hold together")["detail"].as_str(), Some("pipe 8 mm, C2, P1"));
    assert_eq!(with("hottest coolant = 60 C", "hottest coolant = 50 C").0, 3);
    let (code, v, _) = with(", 20 l/min 20 kPa", "");
    assert_eq!((check(&v, "a pipe, a cooler and a pump that hold together")["detail"].as_str(), code), (Some("pipe 12 mm, C2, P1"), 0));
    let (code, v, _) = with("10 l/min 60 kPa, 20 l/min 20 kPa", "5 l/min 75 kPa");
    assert!(code == 3 && told(&v).contains("past it nothing is known"), "{v}");
    refuses("cooling", "a.cooling", &swap(COOLING, "hottest coolant = 60 C", "hottest coolant = 30 C"), &[], "warmer than the air");
    refuses("cooling", "a.cooling", &swap(COOLING, "10 l/min 60 kPa, 20", "10 l/min 90 kPa, 20"), &[], "pressures down");
    refuses("cooling", "a.cooling", &swap(COOLING, "end of the cooling\n", ""), &[], "may be cut");
}

#[test]
fn row_109_a_branch_to_try_an_idea_and_its_merge() {
    let part = |wide: &str, thick: &str, more: &str| format!("name = \"Plate\"\nmaterial = \"Steel\"\n\n[values]\nwide = \"{wide}\"\nhigh = \"40 mm\"\ndeep = \"5 mm\"\nthick = \"{thick}\"\n{more}\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\nby = \"thick\"\nshape = [{{ rect = [\"wide\", \"high\"] }}]\n");
    let t = folder();
    let at = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    std::fs::create_dir(t.0.join("main")).expect("a folder");
    let put = |n: &str, s: &str| std::fs::write(t.0.join(n), s).expect("written");
    let get = |n: &str| std::fs::read_to_string(t.0.join(n)).expect("read");
    put("main/plate.part", &part("60 mm", "10 mm", ""));
    put("main/notes.txt", "one\ntwo\n");
    put("main/old.txt", "goes\n");
    put("main/model.step", "ISO-10303-21; first");
    let (main, idea) = (at("main"), at("idea"));
    // `new` answers in words.
    let new = |to: &str| Command::new(env!("CARGO_BIN_EXE_statics")).args(["branch", "new", &main, to]).output().expect("statics runs").status.code();
    assert_eq!((new(&idea), new(&idea), new(&at("main/inside"))), (Some(0), Some(2), Some(2)));
    // The branch makes the plate wider, adds a file and removes one; meanwhile the folder makes it thinner and changes its notes.
    put("idea/plate.part", &part("80 mm", "10 mm", ""));
    put("idea/rib.txt", "a rib\n");
    std::fs::remove_file(t.0.join("idea/old.txt")).expect("removed");
    put("main/plate.part", &part("60 mm", "8 mm", ""));
    put("main/notes.txt", "one\ntwo\nthree\n");
    let (code, v, err) = run(&["branch", "status", &idea, &main]);
    assert_eq!((value(&v, "files that the branch changes"), code), (3., 0), "{err}");
    assert!(get("main/plate.part").contains("60 mm"), "status writes nothing");
    assert_eq!(run(&["branch", "merge", &idea, &main]).0, 2, "nobody is named");
    let (code, v, err) = run(&["branch", "merge", &idea, &main, "--who", "Ann"]);
    assert_eq!(code, 0, "{v} {err}");
    // Both changes stand in one part, the notes of the folder stay, and the rest came over.
    assert_eq!((get("main/plate.part"), get("main/notes.txt"), get("main/rib.txt")), (part("80 mm", "8 mm", ""), "one\ntwo\nthree\n".to_string(), "a rib\n".to_string()));
    assert!(!t.0.join("main/old.txt").exists());
    // Again there is nothing to take over, and nothing goes back to what the branch had.
    assert_eq!(run(&["branch", "merge", &idea, &main, "--who", "Ann"]).0, 0);
    assert_eq!((get("main/plate.part"), get("main/notes.txt")), (part("80 mm", "8 mm", ""), "one\ntwo\nthree\n".to_string()));
    // The folder of before the merge is a version that comes back.
    let id = told(&v).lines().find_map(|l| l.strip_prefix("the folder as it was is version ").map(str::to_string)).expect("a version");
    let back = Command::new(env!("CARGO_BIN_EXE_statics")).args(["versions", "back", &main, &id, "--who", "Ann"]).output().expect("statics runs");
    assert_eq!(back.status.code(), Some(0));
    assert_eq!((get("main/plate.part"), t.0.join("main/old.txt").exists()), (part("60 mm", "8 mm", ""), true));

    // Clashes: the same line, a model on both sides, one side removes what the other changes, and a name that both add in two places. Nothing is written then.
    let clash = |n: &str, theirs: &dyn Fn(), ours: &dyn Fn(), file: &str| {
        for d in ["main", "idea"] {
            let _ = std::fs::remove_dir_all(t.0.join(d));
        }
        std::fs::create_dir(t.0.join("main")).expect("a folder");
        put("main/plate.part", &part("60 mm", "10 mm", ""));
        put("main/model.step", "ISO-10303-21; first");
        assert_eq!(new(&idea), Some(0));
        theirs();
        ours();
        put("idea/also.txt", "fine\n");
        let (code, v, err) = run(&["branch", "merge", &idea, &main, "--who", "Ann"]);
        assert_eq!((result(&v, file), code), ("FAIL", 3), "{n}: {err}");
        assert!(!t.0.join("main/also.txt").exists(), "{n}: something was written");
    };
    clash("one line", &|| put("idea/plate.part", &part("80 mm", "10 mm", "")), &|| put("main/plate.part", &part("70 mm", "10 mm", "")), "plate.part");
    clash("a model", &|| put("idea/model.step", "ISO-10303-21; second"), &|| put("main/model.step", "ISO-10303-21; third"), "model.step");
    clash("gone", &|| std::fs::remove_file(t.0.join("idea/plate.part")).expect("removed"), &|| put("main/plate.part", &part("70 mm", "10 mm", "")), "plate.part");
    let early = part("60 mm", "10 mm", "").replace("[values]\n", "[values]\nrib = \"3 mm\"\n");
    clash("one name twice", &|| put("idea/plate.part", &early), &|| put("main/plate.part", &part("60 mm", "10 mm", "rib = \"4 mm\"")), "plate.part");
}

#[test]
fn row_29_drawing_and_model_revised_from_a_redline() {
    // Revision B: a plate of 60 x 40 x 10 mm with a hole of 6 mm. The customer marks the hole on the drawing: 8 mm.
    let t = folder();
    let at = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    t.write("plate-B.step", &plate([60., 40., 10.], Some((20., 20., 3.))));
    t.write("b.title", TITLE);
    assert_eq!(run(&["part-drawing", &at("plate-B.step"), "--title", &at("b.title"), "--to", &at("plate-B.pdf")]).0, 0);
    let (code, v, _) = run(&["drawing", &at("plate-B.pdf"), "--mark", "Hole to 8 mm", "--page", "1", "--box", "0.10 0.40 0.30 0.60", "--by", "Customer"]);
    let id = told(&v).split_whitespace().nth(1).expect("an id").to_string();
    assert_eq!(code, 0);
    let open = run(&["drawing", &at("plate-B.pdf")]).1;
    assert!(told(&open).contains("Customer: Hole to 8 mm (open)") && result(&open, "every mark is done") == "FAIL");
    // The model first, then the drawing from it, with the change in its list.
    let (code, v, err) = run(&["step-edit", &at("plate-B.step"), "--hole", "20 20 0", "--diameter", "8 mm", "--to", &at("plate-C.step")]);
    assert_eq!(code, 0, "{err}");
    close(value(&v, "volume after"), 24000. - 160. * PI, 1e-4);
    let title = swap(&swap(TITLE, "revision = B", "revision = C"), "end of the title block", "change = C: hole 6 to 8 mm as marked by the customer, 2026-12-23, Ann Poe\nend of the title block");
    t.write("c.title", &swap(&swap(&swap(&title, "Ann Poe, 2026-12-20\nchecker", "Ann Poe, 2026-12-23\nchecker"), "Bo Lund, 2026-12-21", "Bo Lund, 2026-12-23"), "Cy Dent, 2026-12-22", "Cy Dent, 2026-12-24"));
    let (code, v, err) = run(&["part-drawing", &at("plate-C.step"), "--title", &at("c.title"), "--to", &at("plate-C.pdf")]);
    assert_eq!((result(&v, "revision and its list of changes"), code), ("PASS", 0), "{err}");
    // The new drawing says the new size and revision and no more the old one; the old one is as it was, and its mark is closed.
    let words = told(&run(&["drawing", &at("plate-C.pdf"), "--must", "ø8 thru + rev c + hole 6 to 8 mm as marked"]).1);
    assert!(words.contains("Ø8 THRU") && words.contains("REV C") && !words.contains("Ø6"), "{words}");
    assert_eq!(run(&["drawing", &at("plate-B.pdf"), "--done", &id, "--by", "Ann Poe"]).0, 0);
    let closed = run(&["drawing", &at("plate-B.pdf")]).1;
    assert!(told(&closed).contains("Ø6 THRU") && result(&closed, "every mark is done") == "PASS", "{closed}");
}
