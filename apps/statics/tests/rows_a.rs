//! Rows 37, 45, 57, 67, 72, 75, 76, 99, 104, 106, 114, 117 and 119 of the job list, each through the command itself.
//! The inputs in samples/rows are made up. Every expected number was worked out apart from the program, by a separate
//! python3 script (statics equilibrium by hand, areas and moments by numeric integration, angles by brute force) or by
//! hand as said at each test.

use std::path::{Path, PathBuf};
use std::process::Command;

use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
use serde_json::Value;

fn sample(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows").join(name).to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).arg("--json").output().expect("statics runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    println!("$ statics {}\n{text}{err}exit {:?}", args.join(" "), out.status.code());
    (out.status.code().unwrap_or(-1), serde_json::from_str(&text).unwrap_or(Value::Null), err)
}

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).unwrap_or_else(|| panic!("no value {name}"))["value"].as_f64().expect("a number")
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name}"))["result"].as_str().expect("a word")
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 2e-3 * b.abs().max(1e-3), "{a} is not {b}");
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("statics-rows-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}

fn write(d: &Path, name: &str, text: &str) -> String {
    std::fs::write(d.join(name), text).expect("written");
    d.join(name).to_string_lossy().into_owned()
}

/// A file that is cut, or empty, is refused and never a pass.
fn refused_when_cut(command: &str, file: &str) {
    let d = temp(command);
    let text = std::fs::read_to_string(sample(file)).expect("read");
    let cut: String = text.lines().take(text.lines().count() - 2).map(|l| format!("{l}\n")).collect();
    for bad in [cut.as_str(), ""] {
        let f = write(&d, file, bad);
        assert_eq!(run(&[command, &f]).0, 2);
    }
}

/// Moments about A by hand: with Mz, 3 By = -Mz; My and Mx give Bz and Cz; then the force sums give A.
#[test]
fn row_57_reactions_and_principal_stresses() {
    let (code, v, _) = run(&["body", &sample("beam.body")]);
    for (n, want) in [("A Fx", -2000.), ("A Fy", -666.667), ("A Fz", 4166.667), ("B Fy", 666.667), ("B Fz", 3333.333), ("C Fz", 2500.)] {
        near(value(&v, n), want);
    }
    // Mohr: centre 50, radius sqrt(30² + 30²) = 42.426; on the plane at 45°: sigma = 50 + 30, tau = (80 - 20)/2.
    near(value(&v, "principal stress 1"), 92.4264);
    near(value(&v, "principal stress 2"), 7.5736);
    near(value(&v, "largest shear stress"), 46.2132);
    near(value(&v, "normal stress on the plane"), 80.);
    near(value(&v, "shear stress on the plane"), 30.);
    assert_eq!((result(&v, "A force"), result(&v, "largest shear stress"), code), ("PASS", "FAIL", 3));
    refused_when_cut("body", "beam.body");
}

#[test]
fn row_57_a_body_that_statics_cannot_solve_is_not_a_pass() {
    let d = temp("indet");
    let two = "statics body 1\nforce = P; 1 kN; at 1 0 0 m; along 0 -1 0\nplane = xy\nsupport = A; at 0 0 0 m; holds x y mz\nsupport = B; at 2 0 0 m; holds y\nend of the body\n";
    let (code, v, _) = run(&["body", &write(&d, "i.body", two)]);
    assert_eq!((result(&v, "equilibrium"), code), ("Not checked", 5));
    let loose = "statics body 1\nforce = P; 1 kN; at 1 0 0 m; along 1 0 0\nplane = xy\nsupport = A; at 0 0 0 m; holds y\nsupport = B; at 2 0 0 m; holds y\nend of the body\n";
    let (code, v, _) = run(&["body", &write(&d, "l.body", loose)]);
    assert_eq!((result(&v, "equilibrium"), code), ("FAIL", 3));
}

/// si = 25000/58, sa = 0.25 x 10000 / 116, sm = si + 0.25 x 14000 / 116; the Goodman meeting point found by bisection.
#[test]
fn row_67_bolt_fatigue() {
    let (code, v, _) = run(&["bolt-fatigue", &sample("flange.boltfatigue")]);
    near(value(&v, "alternating stress"), 21.5517);
    near(value(&v, "mean stress"), 461.207);
    near(value(&v, "fatigue factor (Goodman)"), 2.3630);
    near(value(&v, "factor against separation"), 2.7778);
    near(value(&v, "factor against proof load"), 1.2429);
    assert_eq!((result(&v, "fatigue factor"), result(&v, "proof factor"), code), ("PASS", "FAIL", 3));
    refused_when_cut("bolt-fatigue", "flange.boltfatigue");
}

/// Clutch and drum: pressures integrated numerically. Band: P1 = (T/r) / (1 - e^-f theta). Flywheel: I = E / (Cs w²).
#[test]
fn row_75_clutch_brakes_flywheel_and_coupling() {
    let (code, v, _) = run(&["drive", &sample("clutch.drive")]);
    near(value(&v, "torque it holds with the actuating force"), 420.);
    near(value(&v, "force needed for the torque"), 6666.67);
    near(value(&v, "greatest face pressure"), 0.297089);
    assert_eq!(code, 0);
    let (code, v, _) = run(&["drive", &sample("band.drive")]);
    near(value(&v, "tight side tension"), 4816.01);
    near(value(&v, "slack side tension (the force that holds the band)"), 1482.68);
    assert_eq!((result(&v, "band pressure"), result(&v, "band tension"), code), ("FAIL", "FAIL", 3));
    let (code, v, _) = run(&["drive", &sample("shoe.drive")]);
    near(value(&v, "greatest lining pressure"), 0.87698);
    near(value(&v, "braking torque of the shoe"), 320.82);
    assert_eq!(code, 0);
    let (code, v, _) = run(&["drive", &sample("press.drive")]);
    near(value(&v, "inertia needed"), 121.585);
    near(value(&v, "rim hoop stress"), 1.5118);
    assert_eq!((result(&v, "inertia"), code), ("FAIL", 3));
    let (code, v, _) = run(&["drive", &sample("flange.drive")]);
    near(value(&v, "shear force on each bolt"), 2857.14);
    assert_eq!((result(&v, "bolt shear stress"), result(&v, "bearing stress on the flange"), code), ("PASS", "PASS", 0));
    refused_when_cut("drive", "clutch.drive");
}

#[test]
fn row_76_belt_chain_and_rope() {
    let (code, v, _) = run(&["belt", &sample("fan.belt")]);
    near(value(&v, "belt speed"), 9.4902);
    near(value(&v, "wrap angle on the small pulley"), 161.78);
    near(value(&v, "belt length"), 1.90622);
    near(value(&v, "tight side tension per belt"), 442.995);
    near(value(&v, "standing tension needed per belt"), 229.212);
    assert_eq!(code, 0);
    let (code, v, _) = run(&["belt", &sample("conveyor.belt")]);
    near(value(&v, "chain length"), 102.153);
    near(value(&v, "chain tension"), 1495.96);
    near(value(&v, "speed ripple from the small sprocket"), 1.37010);
    assert_eq!(value(&v, "chain length to fit (next even number)"), 104.);
    // The wear rating is the maker's table: without it the whole is Not checked at best.
    assert_eq!((result(&v, "strength factor"), code), ("PASS", 5));
    let (code, v, _) = run(&["belt", &sample("hoist.belt")]);
    near(value(&v, "rope tension"), 10509.9);
    near(value(&v, "force that bending adds"), 8964.);
    near(value(&v, "factor of safety with bending"), 7.2347);
    near(value(&v, "bearing pressure on the drum"), 4.3791);
    assert_eq!(code, 0);
    refused_when_cut("belt", "fan.belt");
}

/// Each part's x and y tried at 2001 angles and both lengths, and added up.
#[test]
fn row_45_a_stack_with_angles() {
    let (code, v, _) = run(&["loop", &sample("arm.loop")]);
    near(value(&v, "x worst case least"), 29.0430);
    near(value(&v, "x worst case most"), 32.2368);
    near(value(&v, "y worst case least"), 98.2842);
    near(value(&v, "y worst case most"), 101.8073);
    near(value(&v, "x nominal (middle sizes)"), 30.6314);
    near(value(&v, "y RSS give or take"), 1.26788);
    assert_eq!((result(&v, "x worst case"), result(&v, "y worst case"), code), ("PASS", "FAIL", 3));
    // A turn carries the error on: two pieces of 100 mm in a line, the first turned by up to 1 degree, the second with no
    // error of its own. y = 200 sin 1° = 3.4905 mm.
    let d = temp("chain");
    let c = "statics loop 1\npart = a; 100 mm +0 -0; turn 0 1\npart = b; 100 mm +0 -0; turn 0 0\nlimit y = -3 mm; 3 mm\nend of the loop\n";
    let (code, v, _) = run(&["loop", &write(&d, "c.loop", c)]);
    near(value(&v, "y worst case most"), 3.4905);
    assert_eq!((result(&v, "y worst case"), code), ("FAIL", 3));
    refused_when_cut("loop", "arm.loop");
}

/// H1 at MMC 10: virtual 9.75; bonus 0.12 and 0.02; found 2 sqrt(.15² + .1²) = 0.3606, 0.30. T1: the axis carried to 15 mm
/// above the face: dx = .02 - 1.5 x .03 = -0.025, dy = .03 + 1.5 x .02 = 0.06, diameter 0.13.
#[test]
fn row_37_material_condition_and_projected_zone() {
    let (code, v, _) = run(&["gdt", &sample("cover.gdt")]);
    near(value(&v, "H1 virtual condition"), 9.75);
    near(value(&v, "H1 resultant condition"), 10.65);
    near(value(&v, "H1 bonus"), 0.12);
    near(value(&v, "H1 position found (diameter)"), 0.36056);
    near(value(&v, "H1 no. 2 position found (diameter)"), 0.30);
    near(value(&v, "P1 bonus"), 0.05);
    near(value(&v, "T1 position found (diameter)"), 0.13);
    assert_eq!((result(&v, "H1 position"), result(&v, "H1 no. 2 position"), result(&v, "H1 floating fastener"), code), ("PASS", "FAIL", "PASS", 3));
    refused_when_cut("gdt", "cover.gdt");
}

/// Raimondi and Boyd's table for a full bearing with L/D = 1 (as Shigley prints it, from memory): at a Sommerfeld number
/// of 0.121 the least film is 0.4 of the clearance, so the eccentricity is 0.6 and the friction variable (r/c) f is 3.22.
/// The side flow comes from a second solver in python3, by the flow that enters the pressed film less what leaves it where
/// it breaks: Qs / (r c N L) = 3.13 at S = 0.1214 (the book's table says about 2.94). The load for S = 0.121 is (R/c)² mu N / S x L D = 24.79 kN.
#[test]
fn row_72_journal_bearing_against_the_classic_table() {
    let (code, v, _) = run(&["journal", &sample("shaft.journal")]);
    let near3 = |a: f64, b: f64, by: f64| assert!((a / b - 1.).abs() < by, "{a} is not {b}");
    near(value(&v, "Sommerfeld number"), 0.121);
    near3(value(&v, "eccentricity ratio"), 0.6, 0.02);
    near3(value(&v, "friction coefficient") * 1000., 3.22, 0.05);
    near3(value(&v, "side flow") / (5. * 0.005 * 30. * 10.), 3.13, 0.07);
    assert_eq!((result(&v, "least film"), result(&v, "greatest pressure"), code), ("PASS", "PASS", 0));
    refused_when_cut("journal", "shaft.journal");
}

#[test]
fn row_106_engineering_against_manufacturing_bom() {
    // EU: LABEL is missing, MOTOR-B is extra. US: LABEL is missing. The screws are 6 + 2 = 8 on both sides.
    let (code, v, _) = run(&["ebom-mbom", &sample("gadget-ebom.csv"), &sample("gadget-mbom.csv")]);
    assert_eq!((value(&v, "variant EU: differences"), value(&v, "variant US: differences"), code), (2., 1., 3));
    let (code, v, _) = run(&["ebom-mbom", &sample("old.csv"), &sample("old.csv")]);
    assert_eq!((value(&v, "differences"), code), (0., 0));
}

#[test]
fn row_114_engineering_change_with_where_used_redline_and_notice() {
    let d = temp("change");
    let notice = d.join("ecn.txt").to_string_lossy().into_owned();
    let (change, mixer, crusher, old, new) = (sample("shaft.change"), sample("mixer.csv"), sample("crusher.csv"), sample("old.csv"), sample("new.csv"));
    let (code, v, _) = run(&["change", &change, "--bom", &mixer, "--bom", &crusher, "--redline", &old, &new, "--to", &notice]);
    // SHAFT-12 is in both products. The new BOM also doubles SEAL-20, which the request does not say: FAIL.
    assert_eq!(value(&v, "SHAFT-12 products that use it"), 2.);
    assert_eq!((result(&v, "redline"), result(&v, "SHAFT-12 stock decided"), code), ("FAIL", "PASS", 3));
    let text = std::fs::read_to_string(&notice).expect("the notice");
    for part in ["ECN-0042", "Where used: mixer / GEARBOX / SHAFT-12 (2 in one mixer)", "Where used: crusher / DRIVE / SHAFT-12 (1 in one crusher)", "35 on hand, scrap", "Redline: + GEARBOX / SHAFT-12B (2)", "Redline: - GEARBOX / SHAFT-12 (2)", "SEAL-20 quantity 1 -> 2"] {
        assert!(text.contains(part), "{part}");
    }
    // A notice that is there is not written over.
    assert_eq!(run(&["change", &change, "--bom", &mixer, "--to", &notice]).0, 2);
}

const UP: [f64; 3] = [0., 0., 1.];
const X: [f64; 3] = [1., 0., 0.];
fn put(piece: usize, at: [f64; 3]) -> Put {
    Put { piece, at, z: UP, x: X }
}

/// A plate 100 x 50 x 10 mm of steel 7.85 (0.3925 kg), and two arms each with two pins 10 x 10 x 20 (0.0157 kg each).
fn machine() -> String {
    let pieces = [Piece { name: "PLATE", size: [100., 50., 10.], density: Some((7.85, "steel")) }, Piece { name: "PIN", size: [10., 10., 20.], density: Some((7.85, "steel")) }];
    let arm = Group { name: "ARM", puts: vec![put(1, [0.; 3]), put(1, [50., 0., 0.])] };
    let top = Group { name: "MACHINE", puts: vec![put(0, [0.; 3]), put(2, [0., 0., 10.]), put(2, [0., 30., 10.])] };
    boxes(&pieces, &[arm, top])
}

#[test]
fn row_104_a_bom_from_the_model() {
    let d = temp("bomfrom");
    let step = write(&d, "machine.step", &machine());
    let prices = write(&d, "prices.csv", "part,price\nPLATE,4.5\nPIN,0.2\nend of the prices\n");
    let out = d.join("bom.csv").to_string_lossy().into_owned();
    let (code, v, _) = run(&["bom-from", &step, "--prices", &prices, "--to", &out]);
    near(value(&v, "mass of the product"), 0.3925 + 4. * 0.0157);
    near(value(&v, "cost of the bought parts"), 4.5 + 4. * 0.2);
    assert_eq!(code, 0);
    let text = std::fs::read_to_string(&out).expect("the BOM");
    println!("{text}");
    assert!(text.contains("\n1,ARM,2,2,0.0314,0.0628,,\n2,PIN,2,4,0.0157,0.0628,0.2,0.8\n"), "{text}");
    // The file it wrote is read by the other BOM command.
    assert_eq!(run(&["ebom-mbom", &out, &out]).0, 0);
    let (code, v, _) = run(&["bom-from", &step]);
    assert_eq!((result(&v, "every part has a price"), code), ("Not checked", 5));
}

#[test]
fn row_117_a_request_for_quotation_as_a_folder() {
    let d = temp("rfq");
    for f in ["bracket.rfq", "bracket.pdf", "finish.txt"] {
        std::fs::copy(sample(f), d.join(f)).expect("copied");
    }
    let step = boxes(&[Piece { name: "BR", size: [40., 20., 5.], density: None }], &[Group { name: "BR-100", puts: vec![put(0, [0.; 3])] }]);
    let rfq = d.join("bracket.rfq").to_string_lossy().into_owned();
    let to = d.join("send").to_string_lossy().into_owned();
    // A cut model: FAIL, and no folder.
    write(&d, "bracket.step", &step[..step.len() - 40]);
    let (code, _, _) = run(&["rfq", &rfq, "--to", &to]);
    assert!(code == 3 && !Path::new(&to).exists());
    write(&d, "bracket.step", &step);
    let (code, _, _) = run(&["rfq", &rfq, "--to", &to]);
    assert_eq!(code, 0);
    let read = |f: &str| std::fs::read_to_string(Path::new(&to).join(f)).expect("in the folder");
    assert!(read("cover.txt").contains("Quantities: 10, 100, 1000"));
    assert!(read("manifest.csv").contains(&format!("specification,finish.txt,27,{}", quarter_report::sha256(read("finish.txt").as_bytes()))), "{}", read("manifest.csv"));
    assert_eq!(read("bracket.step"), step);
    // The quote form, filled in, is read by `statics quotes`.
    let filled = read("quote.csv").replace("BR-100,10,,,", "BR-100,10,3.5,100,10").replace("BR-100,100,,,", "BR-100,100,3,100,10").replace("BR-100,1000,,,", "BR-100,1000,2,100,10");
    let quote = write(&d, "acme.csv", &filled);
    let scope = Path::new(&to).join("scope.csv").to_string_lossy().into_owned();
    let (code, _, err) = run(&["quotes", &scope, &quote, "--quantities", "10,100,1000"]);
    assert!(code != 2, "{err}");
}

/// Cost each = (0.4 x 2.5 x 4 + 7 + 4/3 + 1.2 + (105 + 600)/q) / 0.96 x 1.15 x 1.10.
#[test]
fn row_119_should_cost() {
    let (code, v, _) = run(&["cost", &sample("bracket.cost")]);
    near(value(&v, "should cost each at 10"), 110.731);
    near(value(&v, "should cost each at 100"), 27.1228);
    near(value(&v, "should cost each at 1000"), 18.7620);
    assert_eq!((result(&v, "quote at 100"), result(&v, "quote at 1000"), code), ("PASS", "PASS", 0));
    // From a model: 40 x 20 x 5 mm = 4 cm³ of 2700 kg/m3 = 10.8 g.
    let d = temp("cost");
    write(&d, "p.step", &boxes(&[Piece { name: "BR", size: [40., 20., 5.], density: None }], &[Group { name: "top", puts: vec![put(0, [0.; 3])] }]));
    let text = std::fs::read_to_string(sample("bracket.cost")).expect("read").replace("mass = 0.4 kg", "model = p.step\ndensity = 2700 kg/m3");
    let (_, v, err) = run(&["cost", &write(&d, "m.cost", &text)]);
    assert!(err.is_empty(), "{err}");
    near(value(&v, "weight of the part"), 0.0108);
    refused_when_cut("cost", "bracket.cost");
}

/// A T in the x-z plane, 10 mm deep in y: a stem 10 wide and 20 high, a cap 30 wide and 5 thick on top. As text STL.
fn tee() -> String {
    let p = [(10., 0.), (20., 0.), (20., 20.), (30., 20.), (30., 25.), (0., 25.), (0., 20.), (10., 20.)];
    // The face of the profile cut into triangles, turning left seen from -y.
    let ends: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 7], [6, 7, 5], [7, 2, 5], [2, 4, 5], [2, 3, 4]];
    let at = |i: usize, y: f64| format!("vertex {} {y} {}\n", p[i].0, p[i].1);
    let mut s = "solid tee\n".to_string();
    let mut tri = |a: String, b: String, c: String| s += &format!("facet normal 0 0 0\nouter loop\n{a}{b}{c}endloop\nendfacet\n");
    for t in ends {
        tri(at(t[0], 0.), at(t[1], 0.), at(t[2], 0.));
        tri(at(t[0], 10.), at(t[2], 10.), at(t[1], 10.));
    }
    for i in 0..8 {
        let j = (i + 1) % 8;
        tri(at(i, 0.), at(i, 10.), at(j, 10.));
        tri(at(i, 0.), at(j, 10.), at(j, 0.));
    }
    s + "endsolid tee\n"
}

/// Volume: (10 x 20 + 30 x 5) x 10 = 3.5 cm³. Standing on the stem, the two wings of 10 x 10 mm hang 20 mm up: 200 mm²
/// and 4 cm³ of support. Upside down nothing hangs. The thinnest wall is the 5 mm cap.
#[test]
fn row_99_a_part_for_printing() {
    let d = temp("print");
    let f = write(&d, "tee.stl", &tee());
    let (code, v, _) = run(&["print", &f, "--build", "220 220 250 mm", "--overhang", "45", "--wall", "4 mm"]);
    near(value(&v, "volume"), 3.5);
    near(value(&v, "overhang area in that way"), 0.);
    near(value(&v, "thinnest wall found"), 5.);
    assert_eq!((result(&v, "closed surface"), result(&v, "walls"), code), ("PASS", "PASS", 0));
    let lines = v["lines"].to_string();
    assert!(lines.contains("+z up: height 25 mm, overhang 200 mm², support about 4 cm³"), "{lines}");
    assert!(lines.contains("Set it down with +y up") && lines.contains("-z up: height 25 mm, overhang 0 mm²"), "{lines}");
    let (code, v, _) = run(&["print", &f, "--build", "20 20 20 mm", "--overhang", "45", "--wall", "6 mm"]);
    assert_eq!((result(&v, "fits the printer"), result(&v, "walls"), code), ("FAIL", "FAIL", 3));
    // One triangle taken away: the surface is open, and the walls are not judged.
    let open = tee().replacen("facet normal", "facet_gone", 1);
    let open = format!("solid tee\n{}", &open[open.find("endfacet\n").expect("one") + 9..]);
    let (code, v, _) = run(&["print", &write(&d, "open.stl", &open), "--build", "220 220 250 mm", "--overhang", "45", "--wall", "4 mm"]);
    assert_eq!((result(&v, "closed surface"), result(&v, "walls"), code), ("FAIL", "Not checked", 3));
}

fn sample_with(name: &str, a: &str, b: &str) -> String {
    let s = std::fs::read_to_string(sample(name)).expect("read");
    assert!(s.contains(a), "{a}");
    s.replace(a, b)
}

/// The axis at z = +10 above the face: 0.02 + (0.08 - 0.02) x 15 / 10 = 0.11, so 0.22 across, over 0.2. A 9.90 hole
/// is under 10: no bonus, 2 x 0.17 = 0.34 over 0.25.
#[test]
fn row_37_above_the_face_and_no_bonus_out_of_size() {
    let d = temp("gdt-fix");
    let t = "statics gdt 1\nfeature = T; hole; 6 mm +0.1 -0; position 0.2 mm RFS; projected 15 mm\nfeature = H; hole; 10 mm +0.2 -0; position 0.25 mm MMC\nmeasured = T; 6.05 mm; 0.02 0 mm; second 0.08 0 mm at 10 mm\nmeasured = H; 9.90 mm; 0.17 0 mm\nend of the features\n";
    let (code, v, _) = run(&["gdt", &write(&d, "a.gdt", t)]);
    near(value(&v, "T position found (diameter)"), 0.22);
    near(value(&v, "H bonus"), 0.);
    assert_eq!((result(&v, "T position"), result(&v, "H position"), code), ("FAIL", "FAIL", 3));
}

/// The axis leans: 2 x 0.05 = 0.1 across at the face and 2 x 0.5 = 1 at a depth of 10 mm, over the 0.2 mm of a zone that goes through the
/// whole hole. The second point has to count also when the zone is not projected.
#[test]
fn row_37_the_second_point_of_an_axis_counts_without_a_projected_zone() {
    let d = temp("gdt-lean");
    let t = |second: &str| format!("statics gdt 1\nfeature = H1; hole; 10 mm +0.1 -0; position 0.2 mm RFS\nmeasured = H1; 10.05 mm; 0.05 0 mm{second}\nend of the features\n");
    let (code, v, _) = run(&["gdt", &write(&d, "a.gdt", &t("; second 0.5 0 mm at -10 mm"))]);
    near(value(&v, "H1 position found (diameter)"), 1.);
    assert_eq!((result(&v, "H1 position"), code), ("FAIL", 3));
    // Straight enough, 2 x 0.08 = 0.16, and one point alone as before: both hold.
    let (code, v, _) = run(&["gdt", &write(&d, "b.gdt", &t("; second 0.08 0 mm at -10 mm"))]);
    near(value(&v, "H1 position found (diameter)"), 0.16);
    assert_eq!((result(&v, "H1 position"), code), ("PASS", 0));
    assert_eq!(run(&["gdt", &write(&d, "c.gdt", &t(""))]).0, 0);
    // A piece that is not understood is not left out in silence.
    assert_eq!(run(&["gdt", &write(&d, "d.gdt", &t("; 0.5 0 mm at -10 mm"))]).0, 2);
}

/// 27 kN opens the joint, so the bolt carries 36 kN: 600 x 58 / 36000 = 0.9667.
#[test]
fn row_67_an_open_joint_puts_the_whole_load_on_the_bolt() {
    let d = temp("bolt-fix");
    let t = sample_with("flange.boltfatigue", "preload = 25 kN", "preload = 20 kN").replace("load max = 12 kN", "load max = 36 kN").replace("required factor = 1.5", "required factor = 1.1");
    let (code, v, _) = run(&["bolt-fatigue", &write(&d, "a.boltfatigue", &t)]);
    near(value(&v, "factor against proof load"), 0.96667);
    assert_eq!((result(&v, "proof factor"), code), ("FAIL", 3));
}

/// Class 8.8 with the two strengths changed round: 830 x 58 / 28000 = 1.7193 against proof load where 600 MPa gives 1.2429. A factor of 1.5
/// is asked, so the wrong way round would hold.
#[test]
fn row_67_a_proof_strength_over_the_ultimate_strength_is_refused() {
    let d = temp("bolt-swap");
    let t = sample_with("flange.boltfatigue", "ultimate strength = 830 MPa", "ultimate strength = 600 MPa").replace("proof strength = 600 MPa", "proof strength = 830 MPa");
    let (code, _, err) = run(&["bolt-fatigue", &write(&d, "a.boltfatigue", &t)]);
    assert!(code == 2 && err.contains("changed round"), "{err}");
    let (code, _, err) = run(&["bolt-fatigue", &write(&d, "b.boltfatigue", &sample_with("flange.boltfatigue", "endurance strength = 129 MPa", "endurance strength = 1290 MPa"))]);
    assert!(code == 2 && err.contains("endurance"), "{err}");
    // As the bolt is: every factor is over 1.2.
    assert_eq!(run(&["bolt-fatigue", &write(&d, "c.boltfatigue", &sample_with("flange.boltfatigue", "required factor = 1.5", "required factor = 1.2"))]).0, 0);
}

/// Ripple for 19 teeth: (pi/19) (1/sin(pi/19) - 1/tan(pi/19)) = 1.3701 percent, over a limit of 1 %. Power 3 kW.
#[test]
fn row_76_ripple_percent_and_the_makers_rating() {
    let d = temp("chain-fix");
    let (code, v, _) = run(&["belt", &write(&d, "a.belt", &sample_with("conveyor.belt", "ripple limit = 2 %", "ripple limit = 1 %"))]);
    assert_eq!((result(&v, "speed ripple"), code), ("FAIL", 3));
    assert_eq!(run(&["belt", &write(&d, "b.belt", &sample_with("conveyor.belt", "ripple limit = 2 %", "ripple limit = 1"))]).0, 2);
    let (code, v, _) = run(&["belt", &write(&d, "c.belt", &sample_with("conveyor.belt", "required factor = 9", "required factor = 9\npower rating = 4 kW"))]);
    assert_eq!((result(&v, "wear rating"), code), ("PASS", 0));
    let (code, v, _) = run(&["belt", &write(&d, "d.belt", &sample_with("conveyor.belt", "required factor = 9", "required factor = 9\npower rating = 2 kW"))]);
    assert_eq!((result(&v, "wear rating"), code), ("FAIL", 3));
}

/// Friction of 30 for 30 percent held a hundred times the torque: 42 000 N m in place of 420.
#[test]
fn row_75_a_friction_over_1_is_a_percent_without_its_sign() {
    let d = temp("friction");
    let (code, _, err) = run(&["drive", &write(&d, "a.drive", &sample_with("clutch.drive", "friction = 0.3", "friction = 30"))]);
    assert!(code == 2 && err.contains("friction"), "{err}");
    assert_eq!(run(&["drive", &write(&d, "b.drive", &sample_with("clutch.drive", "friction = 0.3", "friction = 30 %"))]).0, 0);
    assert_eq!(run(&["belt", &write(&d, "c.belt", &sample_with("fan.belt", "friction = 0.3", "friction = 30"))]).0, 2);
}

/// 30 kW at 20.108 m/s is 1491.9 N. A chain of 1 kg/m adds 404.3 N of its own: 22 200 / 1896.2 = 11.7 against 12. Without its mass it was
/// 14.9. At 400 rpm the same pull leaves room for any chain.
#[test]
fn row_76_a_fast_chain_needs_its_mass() {
    let d = temp("chain-mass");
    let fast = sample_with("conveyor.belt", "speed = 400 rpm", "speed = 4000 rpm").replace("power = 3 kW", "power = 30 kW").replace("required factor = 9", "required factor = 12");
    let (code, v, _) = run(&["belt", &write(&d, "a.belt", &fast)]);
    assert_eq!((result(&v, "strength factor"), code), ("FAIL", 3));
    let (code, v, _) = run(&["belt", &write(&d, "b.belt", &fast.replace("mass per length = 1 kg/m\n", ""))]);
    assert_eq!((result(&v, "strength factor"), code), ("Not checked", 5));
    let (_, v, _) = run(&["belt", &write(&d, "c.belt", &sample_with("conveyor.belt", "mass per length = 1 kg/m\n", ""))]);
    assert_eq!(result(&v, "strength factor"), "PASS");
}

/// A fin 20 long and 10 deep, 1 mm thick at one end and 5 at the other, two triangles a face. Across it at the thin end
/// it is 1 mm along y, or cos(11.31 deg) = 0.98 mm square to the slanted face.
#[test]
fn row_99_a_thin_taper_and_a_wall_of_nothing() {
    let p = [[0., 0.], [20., 0.], [20., 5.], [0., 1.]];
    let at = |i: usize, z: f64| format!("vertex {} {} {z}\n", p[i][0], p[i][1]);
    let mut s = "solid fin\n".to_string();
    let mut tri = |a: String, b: String, c: String| s += &format!("facet normal 0 0 0\nouter loop\n{a}{b}{c}endloop\nendfacet\n");
    for (a, b, c) in [(0, 1, 2), (0, 2, 3)] {
        tri(at(a, 0.), at(c, 0.), at(b, 0.));
        tri(at(a, 10.), at(b, 10.), at(c, 10.));
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        tri(at(i, 0.), at(j, 0.), at(j, 10.));
        tri(at(i, 0.), at(j, 10.), at(i, 10.));
    }
    s += "endsolid fin\n";
    let d = temp("fin");
    let f = write(&d, "fin.stl", &s);
    let go = |w: &str| run(&["print", &f, "--build", "220 220 250 mm", "--overhang", "45", "--wall", w]);
    let (code, v, _) = go("2 mm");
    let thin = value(&v, "thinnest wall found");
    assert!(thin > 0.97 && thin < 1.01, "{thin}");
    assert_eq!((result(&v, "walls"), code), ("FAIL", 3));
    assert_eq!(go("0.9 mm").0, 0);
    assert_eq!((go("0 mm").0, go("-1 mm").0), (2, 2));
}

/// Two products named SPACER, 10 x 10 x 10 mm at 10 and 20 g/cm3: 10 g and 20 g. Two assemblies PANEL 1 and PANEL 2.
#[test]
fn row_104_products_of_one_name_and_numbered_names_stay_apart() {
    let cube = |name, density| Piece { name, size: [10., 10., 10.], density: Some((density, "made up")) };
    let pieces = [cube("SPACER", 10.), cube("SPACER", 20.)];
    let one = Group { name: "PANEL 1", puts: vec![put(0, [0.; 3])] };
    let two = Group { name: "PANEL 2", puts: vec![put(0, [0.; 3])] };
    let top = Group { name: "TOP", puts: vec![put(0, [0.; 3]), put(1, [20., 0., 0.]), put(2, [40., 0., 0.]), put(3, [60., 0., 0.])] };
    let d = temp("spacer");
    let step = write(&d, "s.step", &boxes(&pieces, &[one, two, top]));
    let prices = write(&d, "p.csv", "part,price\nSPACER,1\nend of the prices\n");
    let (code, v, _) = run(&["bom-from", &step, "--prices", &prices]);
    let lines = v["lines"].to_string();
    near(value(&v, "mass of the product"), 0.05);
    assert!(lines.contains("0.01 kg each") && lines.contains("0.02 kg each"), "{lines}");
    assert!(lines.contains("PANEL 1 x 1") && lines.contains("PANEL 2 x 1"), "{lines}");
    assert!(v["notes"].to_string().contains("different products are named SPACER"), "{}", v["notes"]);
    assert_eq!((result(&v, "every part has a price"), code), ("Not checked", 5));
}

/// MOTOR-B moves from the US to the EU variant and the request does not name it.
#[test]
fn row_114_a_variant_change_is_in_the_redline() {
    let d = temp("variant");
    let old = write(&d, "old.csv", "level,part,quantity,variant\n1,SHAFT-12,1,\n1,MOTOR-B,1,US\n1,MOTOR-A,1,EU\nend of the BOM\n");
    let new = write(&d, "new.csv", "level,part,quantity,variant\n1,SHAFT-12B,1,\n1,MOTOR-B,1,EU\n1,MOTOR-A,1,EU\nend of the BOM\n");
    let (code, v, _) = run(&["change", &sample("shaft.change"), "--bom", &old, "--redline", &old, &new]);
    let lines = v["lines"].to_string();
    assert!(lines.contains("- MOTOR-B (1) [variant US]") && lines.contains("+ MOTOR-B (1) [variant EU]"), "{lines}");
    assert_eq!((result(&v, "redline"), code), ("FAIL", 3));
}

#[test]
fn row_117_names_that_differ_in_capitals_and_cut_files() {
    let d = temp("rfq-fix");
    std::fs::create_dir_all(d.join("specs")).expect("a folder");
    for f in ["Bracket.pdf", "specs/bracket.pdf", "specs/Cover.txt", "d.pdf"] {
        write(&d, f, "%PDF-1.4\n%%EOF\n");
    }
    write(&d, "m.stl", "solid m\nendsolid m\n");
    let head = "statics rfq 1\npart number = A\nrevision = 1\ndescription = x\nmaterial = y\nreply by = z\ncurrency = EUR\nquantities = 1\n";
    let go = |files: &str, out: &str| {
        let f = write(&d, "a.rfq", &format!("{head}{files}end of the request\n"));
        run(&["rfq", &f, "--to", &d.join(out).to_string_lossy()]).0
    };
    assert_eq!(go("model = m.stl\ndrawing = Bracket.pdf\nspecification = specs/bracket.pdf\n", "one"), 2);
    assert_eq!(go("model = m.stl\ndrawing = d.pdf\nspecification = specs/Cover.txt\n", "two"), 2);
    write(&d, "cut.stl", "solid m\nfacet normal 0 0 0\nouter loop\nvertex 0 0");
    write(&d, "cut.dxf", "0\nSECTION\n2\nENTITIES\n0\nLINE\n");
    assert_eq!(go("model = cut.stl\ndrawing = d.pdf\n", "three"), 3);
    assert_eq!(go("model = m.stl\ndrawing = cut.dxf\n", "four"), 3);
    assert_eq!(go("model = m.stl\ndrawing = d.pdf\n", "five"), 0);
}

#[test]
fn row_119_a_quote_of_nothing_is_refused() {
    let d = temp("quote-fix");
    for q in ["quote = 100; 0", "quote = 100; -5"] {
        assert_eq!(run(&["cost", &write(&d, "a.cost", &sample_with("bracket.cost", "quote = 100; 19.5", q))]).0, 2);
    }
}

/// A plate 20 x 10 x 5 with a 60 degree V notch from the top that leaves 5 - 4.8 = 0.2 mm under its tip.
#[test]
fn row_99_the_web_under_a_notch_is_a_thin_wall() {
    let w = 4.8 * (30f64.to_radians()).tan();
    let p = [(0., 0.), (20., 0.), (20., 5.), (10. + w, 5.), (10., 0.2), (10. - w, 5.), (0., 5.)];
    let at = |i: usize, y: f64| format!("vertex {} {y} {}\n", p[i].0, p[i].1);
    let mut s = "solid notch\n".to_string();
    let mut tri = |a: String, b: String, c: String| s += &format!("facet normal 0 0 0\nouter loop\n{a}{b}{c}endloop\nendfacet\n");
    for t in [[0, 1, 4], [1, 2, 3], [1, 3, 4], [0, 4, 5], [0, 5, 6]] {
        tri(at(t[0], 0.), at(t[1], 0.), at(t[2], 0.));
        tri(at(t[0], 10.), at(t[2], 10.), at(t[1], 10.));
    }
    for i in 0..7 {
        let j = (i + 1) % 7;
        tri(at(i, 0.), at(i, 10.), at(j, 10.));
        tri(at(i, 0.), at(j, 10.), at(j, 0.));
    }
    s += "endsolid notch\n";
    let d = temp("notch");
    let f = write(&d, "notch.stl", &s);
    for wall in ["0.3 mm", "1 mm", "4 mm"] {
        let (code, v, _) = run(&["print", &f, "--build", "220 220 250 mm", "--overhang", "45", "--wall", wall]);
        near(value(&v, "thinnest wall found"), 0.2);
        assert_eq!((result(&v, "closed surface"), result(&v, "walls"), code), ("PASS", "FAIL", 3));
    }
}

/// MOTOR-B was in every build and is now only in the US one: the build without a variant loses it.
#[test]
fn row_114_the_build_without_a_variant_is_compared() {
    let d = temp("base");
    let old = write(&d, "old.csv", "level,part,quantity,variant\n1,SHAFT-12,1,\n1,MOTOR-B,1,\n1,MOTOR-A,1,US\nend of the BOM\n");
    let new = write(&d, "new.csv", "level,part,quantity,variant\n1,SHAFT-12,1,\n1,MOTOR-B,1,US\n1,MOTOR-A,1,US\nend of the BOM\n");
    let (code, v, _) = run(&["change", &sample("shaft.change"), "--bom", &old, "--redline", &old, &new]);
    assert!(v["lines"].to_string().contains("- MOTOR-B (1) [variant none]"), "{}", v["lines"]);
    assert_eq!((result(&v, "redline"), code), ("FAIL", 3));
    assert_eq!(run(&["ebom-mbom", &old, &new]).0, 3);
}

/// Two uses of the product PANEL are labelled "PANEL 1" and "PANEL 2"; another product is named "PANEL 1".
#[test]
fn row_104_a_label_and_a_product_name_alike_stay_apart() {
    let cube = |name| Piece { name, size: [10., 10., 10.], density: Some((10., "made up")) };
    let pieces = [cube("A"), cube("B")];
    let one = Group { name: "PANEL", puts: vec![put(0, [0.; 3])] };
    let other = Group { name: "PANEL 1", puts: vec![put(1, [0.; 3])] };
    let top = Group { name: "TOP", puts: vec![put(2, [0.; 3]), put(2, [20., 0., 0.]), put(3, [40., 0., 0.])] };
    let d = temp("label");
    let step = write(&d, "l.step", &boxes(&pieces, &[one, other, top]));
    let (_, v, _) = run(&["bom-from", &step]);
    let lines = v["lines"].to_string();
    assert!(lines.contains("PANEL x 2") && lines.contains("PANEL 1 x 1"), "{lines}");
}

/// A profile in x-z pushed out along y: from y = 0 to the y that `far` gives for each x. Its ends are cut into `ends`.
fn prism(p: &[(f64, f64)], ends: &[[usize; 3]], far: impl Fn(f64) -> f64) -> String {
    let at = |i: usize, end: bool| format!("vertex {} {} {}\n", p[i].0, if end { far(p[i].0) } else { 0. }, p[i].1);
    let mut s = "solid prism\n".to_string();
    let mut tri = |a: String, b: String, c: String| s += &format!("facet normal 0 0 0\nouter loop\n{a}{b}{c}endloop\nendfacet\n");
    for t in ends {
        tri(at(t[0], false), at(t[1], false), at(t[2], false));
        tri(at(t[0], true), at(t[2], true), at(t[1], true));
    }
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        tri(at(i, false), at(i, true), at(j, true));
        tri(at(i, false), at(j, true), at(j, false));
    }
    s + "endsolid prism\n"
}

/// An L with 5 mm legs and 20 mm flanges, its end cut aslant along y = 20 + 0.577 x; and a 60 degree corner with its tip
/// cut off 1.5 mm wide. Neither has a thin wall: 5 mm is the least of the first.
#[test]
fn row_99_corners_are_not_thin_walls() {
    let d = temp("corners");
    let l = prism(&[(0., 0.), (20., 0.), (20., 5.), (5., 5.), (5., 20.), (0., 20.)], &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]], |x| 20. + 0.57735 * x);
    let go = |f: &str, w: &str| run(&["print", f, "--build", "220 220 250 mm", "--overhang", "45", "--wall", w]);
    let (code, v, _) = go(&write(&d, "l.stl", &l), "1 mm");
    near(value(&v, "thinnest wall found"), 5.);
    assert_eq!((result(&v, "walls"), code), ("PASS", 0));
    let t = prism(&[(0., 0.), (20., 0.), (10.7698, 16.), (9.2302, 16.)], &[[0, 1, 2], [0, 2, 3]], |_| 30.);
    let (code, v, _) = go(&write(&d, "t.stl", &t), "2 mm");
    assert_eq!((result(&v, "walls"), code), ("PASS", 0));
}

#[test]
fn row_106_and_114_two_variants_are_every_build() {
    let d = temp("both");
    let old = write(&d, "e.csv", "level,part,quantity,variant\n1,BOLT,1,\nend of the BOM\n");
    let new = write(&d, "m.csv", "level,part,quantity,variant\n1,BOLT,1,US\n1,BOLT,1,EU\nend of the BOM\n");
    assert_eq!(run(&["ebom-mbom", &old, &new]).0, 0);
    let (_, v, _) = run(&["change", &sample("shaft.change"), "--bom", &old, "--redline", &old, &new]);
    assert_eq!((value(&v, "redline lines"), result(&v, "redline")), (0., "Not checked"));
}

/// QA 23 December: one face of the plate cannot be read, so the roll-up does not count it, and no mass of it is written. The
/// pin is 10 x 10 x 10 mm at 10 g/cm3: 0.01 kg.
#[test]
fn row_104_a_part_that_is_not_counted_has_no_mass_in_the_bom() {
    let cube = |name, density| Piece { name, size: [10., 10., 10.], density: Some((density, "made up")) };
    let pieces = [cube("PLATE", 8.), cube("PIN", 10.)];
    let top = Group { name: "TOP", puts: vec![put(0, [0.; 3]), put(1, [20., 0., 0.])] };
    let step = boxes(&pieces, &[top]).replacen("=PLANE(", "=UNKNOWN_SURFACE(", 1);
    let d = temp("uncounted");
    let step = write(&d, "s.step", &step);
    let out = d.join("bom.csv").to_string_lossy().into_owned();
    let (code, v, _) = run(&["bom-from", &step, "--to", &out]);
    assert_eq!((result(&v, "every part has a mass"), code), ("Not checked", 5), "{v}");
    let text = std::fs::read_to_string(&out).expect("the BOM");
    assert!(text.contains("\n1,PLATE,1,1,,,,\n"), "{text}");
    assert!(text.contains("\n1,PIN,1,1,0.01,0.01,,\n"), "{text}");
}

/// QA 23 December: a request from somebody else could name any file, and it was copied into the folder that is sent back.
#[test]
fn row_117_a_file_outside_the_folder_of_the_request_is_not_taken() {
    let d = temp("rfq-out");
    std::fs::create_dir_all(d.join("here")).expect("a folder");
    let secret = write(&d, "secret.pdf", "%PDF-1.4\n%%EOF\n");
    write(&d, "here/m.stl", "solid m\nendsolid m\n");
    write(&d, "here/d.pdf", "%PDF-1.4\n%%EOF\n");
    let head = "statics rfq 1\npart number = A\nrevision = 1\ndescription = x\nmaterial = y\nreply by = z\ncurrency = EUR\nquantities = 1\nmodel = m.stl\n";
    let go = |drawing: &str, out: &str| {
        let f = write(&d, "here/a.rfq", &format!("{head}drawing = {drawing}\nend of the request\n"));
        run(&["rfq", &f, "--to", &d.join(out).to_string_lossy()]).0
    };
    for (i, drawing) in ["../secret.pdf", secret.as_str()].into_iter().enumerate() {
        let out = format!("out{i}");
        assert_eq!(go(drawing, &out), 2, "{drawing}");
        assert!(!d.join(&out).exists(), "{drawing}");
    }
    assert_eq!(go("./d.pdf", "ok"), 0);
}
