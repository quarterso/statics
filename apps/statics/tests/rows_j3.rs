//! Rows 62, 63, 74, 161, 165, 176, 189, 225, 226 and 230 of the job list, each through the command itself.
//! The inputs in samples/rows are made up. Every expected number was worked out apart from the program with python3: force
//! vectors for the worm, a linear solve for the cabin, a plain iteration for the panel, numpy for the inertia. The preload
//! tests of row 226 are the worked example of NASA-STD-5020B, Appendix A.2, with the answers that the standard prints.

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
    let t = TempDir::new(&format!("j3-{command}-{count}"));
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
fn row_226_a_spaceflight_fastener() {
    let f = "deck.flightbolt";
    let (code, v, _) = with("flight-bolt", f, &[], &[]);
    values(&v, &[("nominal initial preload", 20.), ("greatest preload", 26.75), ("least preload", 15.39375), ("interaction at ultimate load", 0.1376564677)]);
    margins(&v, &[("separation", 0.8591485507), ("ultimate tension", 5.2111801242), ("yield tension", 4.7971014493), ("ultimate shear", 5.2111801242), ("shear with tension", 2.9883331512), ("joint slip", -0.6281702899)]);
    assert_eq!((result(&v, "nominal preload by test"), result(&v, "joint slip"), code), ("Not checked", "FAIL", 3));

    // The 30 preloads of Table 6 of the standard, in lbf at 450 in-lb and 0.375 in: 4721 lb, K 0.254, 0.644, 0.353 and 0.498.
    let table = "test sets = 10\ntest torque = 450 lbf*in\npreload test = 7760 lbf, 4010 lbf, 3587 lbf, 4635 lbf, 4920 lbf, 3797 lbf, 4462 lbf, 4940 lbf, 6220 lbf, 4780 lbf\npreload test = 7229 lbf, 4310 lbf, 3900 lbf, 4322 lbf, 4475 lbf, 3812 lbf, 4132 lbf, 4219 lbf, 6100 lbf, 4685 lbf\npreload test = 6080 lbf, 4291 lbf, 3054 lbf, 4804 lbf, 3910 lbf, 3303 lbf, 4090 lbf, 4550 lbf, 6062 lbf, 5180 lbf\n";
    let tested = [("nut factor = 0.2\npreload variation = 25 %\n", table), ("bolt diameter = 10 mm", "bolt diameter = 0.375 in"), ("lubricated = yes", "lubricated = no"), ("friction coefficient = 0.1\nslip factor = 1\n", "")];
    let (code, v, _) = with("flight-bolt", f, &tested, &[]);
    values(&v, &[("nut factor from the tests", 0.2542031790), ("measured variation, up", 64.38472239), ("measured variation, down", 35.30529096), ("variation at 90/95", 49.84472957)]);
    assert_eq!((result(&v, "nominal preload by test"), code), ("PASS", 0));
    // A separation-critical joint does not pass on a typed variation, nor without the lot of the tests.
    let mut critical = tested.to_vec();
    critical.push(("separation critical = no", "separation critical = yes"));
    assert_eq!(result(&with("flight-bolt", f, &critical, &[]).1, "tested lot"), "Not checked");
    let (_, v, _) = with("flight-bolt", f, &[("separation critical = no", "separation critical = yes")], &[]);
    assert_eq!(result(&v, "preload variation"), "Not checked");

    let (_, v, _) = with("flight-bolt", f, &[("variation = 25 %", "variation = 10 %"), ("prevailing torque", "none"), ("shear plane = threads\n", "")], &[]);
    assert_eq!((result(&v, "preload variation"), result(&v, "locking feature"), result(&v, "shear with tension")), ("FAIL", "FAIL", "Not checked"));
    // Bending counts with no shear: 1.61 x (6 / 60 + 300 / 1000) = 0.644, and with 800 MPa 1.449.
    for (stress, margin, word) in [("300 MPa", 1. / 0.644 - 1., "PASS"), ("800 MPa", 1. / 1.449 - 1., "FAIL")] {
        let bent = format!("bending stress = {stress}\ntensile strength = 1000 MPa");
        let (_, v, _) = with("flight-bolt", f, &[("limit shear = 3 kN", "limit shear = 0 kN"), ("bending stress = 0 MPa", bent.as_str())], &[]);
        margins(&v, &[("bending with tension", margin)]);
        assert_eq!((result(&v, "bending with tension"), result(&v, "yield with bending")), (word, "Not checked"));
    }
    let (_, v, _) = with("flight-bolt", f, &[("limit shear = 3 kN", "limit shear = 0 kN"), ("bending stress = 0 MPa\n", "")], &[]);
    assert_eq!(result(&v, "bending with tension"), "Not checked");
    // More preload than the bolt can take is a failure and never a large margin.
    let (_, v, _) = with("flight-bolt", f, &[("torque = 40 N*m", "torque = 100 N*m")], &[]);
    assert_eq!((result(&v, "ultimate tension"), result(&v, "greatest preload under yield")), ("FAIL", "FAIL"));
    refuses("flight-bolt", f, &[("end of the bolt\n", "")], &[], "may be cut");
    refuses("flight-bolt", f, &[("limit tension = 6 kN", "limit tension = 6")], &[], "no unit");
    refuses("flight-bolt", f, &[("limit tension = 6 kN", "limit tension = 6,5 kN")], &[], "comma");
    refuses("flight-bolt", f, &[("creep loss = 0 N\n", "")], &[], "creep loss");
}

#[test]
fn row_225_prying_and_gapping() {
    let f = "fitting.prying";
    let (code, v, _) = with("prying", f, &[], &[]);
    // Mp = 350 x 60 x 12^2 / 4 = 756 N·m; 34.5 kN x 24 mm = 828 N·m; the 72 N·m over it at 36 mm from the edge: Q = 2 kN.
    values(&v, &[("prying force", 2.), ("bolt tension with prying", 36.5), ("alpha", 0.1215805471), ("bolt tension, flange as a rigid lever", 57.5), ("load per bolt that opens the joint at the web", 11.25), ("load per bolt that opens the joint at the bolt line", 22.5)]);
    margins(&v, &[("flange bending", 0.6282608696), ("bolt tension with prying", 0.6438356164), ("gapping", 0.125)]);
    assert_eq!(code, 0);
    // No gap at all: 11.25 kN is under the 20 kN.
    assert_eq!(with("prying", f, &[("gapping limit = bolt line", "gapping limit = web")], &[]).0, 3);
    // The rigid flange opens at the web at 11.25 kN: 5 kN is under it and still no PASS.
    let (code, v, _) = with("prying", f, &[("gapping limit = bolt line", "gapping limit = web"), ("tension per bolt = 20 kN", "tension per bolt = 5 kN")], &[]);
    assert_eq!((result(&v, "gapping"), code), ("Not checked", 5));
    // 21 kN x 24 mm = 504 N·m is the elastic limit 350 x 60 x 12^2 / 6: over it the flange is not stiff.
    let (_, v, _) = with("prying", f, &[("tension per bolt = 20 kN", "tension per bolt = 21.5 kN")], &[]);
    assert_eq!(result(&v, "gapping"), "Not checked");
    // A strip of 500 mm does not carry more: no PASS. Nor may two bolts share a strip.
    let (code, v, _) = with("prying", f, &[("strip width = 60 mm", "strip width = 500 mm"), ("bolt spacing = 60 mm", "bolt spacing = none")], &[]);
    assert_eq!((result(&v, "flange bending"), result(&v, "bolt tension with prying"), code), ("Not checked", "Not checked", 5));
    refuses("prying", f, &[("strip width = 60 mm", "strip width = 80 mm")], &[], "bolt spacing");
    let (code, v, _) = with("prying", f, &[("least preload = 45 kN\n", "")], &[]);
    assert_eq!((result(&v, "gapping"), code), ("Not checked", 5));
    // A thin flange fails, and no bolt force is given for it.
    let (code, v, _) = with("prying", f, &[("thickness = 12 mm", "thickness = 8 mm")], &[]);
    assert_eq!((result(&v, "flange bending"), result(&v, "bolt tension with prying"), code), ("FAIL", "Not checked", 3));
    refuses("prying", f, &[("end of the fitting\n", "")], &[], "may be cut");
    refuses("prying", f, &[("safety factor = 1.5", "safety factor = 0.5")], &[], "1 or more");
}

#[test]
fn row_62_the_details_of_a_shaft() {
    let f = "gearbox.shaftdetails";
    let (code, v, _) = with("shaft-details", f, &[], &[]);
    // 200 N·m at 20 mm is 10 kN on a key that carries on 38 mm: 10000 / (12 x 38) and 10000 / (4 x 38) MPa.
    values(&v, &[("hub key, length that carries", 38.), ("shoulder, bending stress at the notch", 85.94366927), ("shoulder, torsion stress at the notch", 22.28169203)]);
    margins(&v, &[
        ("hub key, key shear", 150. / 1.5 / 21.92982456 - 1.), ("hub key, side pressure", 200. / 1.5 / 65.78947368 - 1.),
        ("drive end, side pressure", 100. / 1.5 / 35.08771930 - 1.), ("drive end, tooth shear", 100. / 1.5 / 11.69590643 - 1.),
        ("bearing ring, ring", 25. / 7.5 - 1.), ("bearing ring, groove wall pressure", 200. / 1.5 / 32.85779470 - 1.), ("bearing ring, shear of the shaft end", 100. / 1.5 / 10.61032954 - 1.),
        ("shoulder, stress at the notch", 1.1228915837), ("keyway, stress at the notch", 1.0414914312), ("spline root, stress at the notch", 1.1156155784), ("ring groove, stress at the notch", 0.9230898937),
    ]);
    assert_eq!(code, 0);
    let (code, v, _) = with("shaft-details", f, &[(", shear 150 MPa, pressure 200 MPa\nspline", ", shear 150 MPa\nspline")], &[]);
    assert_eq!((result(&v, "hub key, side pressure"), code), ("Not checked", 5));
    // The section of the shoulder does not stand for the notch of the key, the spline or the ring.
    for (at, name) in [("at hub key, ", "hub key"), ("at drive end, ", "drive end"), ("at bearing ring, ", "bearing ring")] {
        let (code, v, _) = with("shaft-details", f, &[(at, "")], &[]);
        assert_eq!((result(&v, &format!("{name}, shaft at its notch")), code), ("Not checked", 5));
    }
    // Nor does a factor of 1, or a section with less than the torque of the key.
    for no in [("kt 2.2, kts 3", "kt 1, kts 1"), ("moment 150 N*m, torque 200 N*m", "moment 150 N*m, torque 20 N*m")] {
        assert_eq!(result(&with("shaft-details", f, &[no], &[]).1, "hub key, shaft at its notch"), "Not checked");
    }
    refuses("shaft-details", f, &[("at hub key", "at pump key")], &[], "no key, spline or ring");
    refuses("shaft-details", f, &[("diameter 37.5 mm", "diameter 40 mm")], &[], "at most");
    assert_eq!(with("shaft-details", f, &[("torque = 200 N*m\nsafety", "torque = 500 N*m\nsafety")], &[]).0, 3);
    refuses("shaft-details", f, &[("length 50 mm, ends", "length 12 mm, ends")], &[], "round ends");
    refuses("shaft-details", f, &[("width 12 mm", "width 12")], &[], "no unit");
    refuses("shaft-details", f, &[("end of the shaft\n", "")], &[], "may be cut");
}

#[test]
fn row_63_a_stress_concentration_factor() {
    let f = "shoulder.kt";
    let (code, v, _) = with("kt", f, &[], &[]);
    // At 0.1, halfway from 0.05 to 0.2 in the logarithm: sqrt(1.9 x 1.35) and sqrt(2.1 x 1.45); then 0.15 / 0.4 between them.
    values(&v, &[("stress concentration factor, net section", 1.6553483999), ("peak stress", 132.42787199), ("notch sensitivity", 0.8888888889), ("fatigue factor", 1.582531911), ("largest point around it", 2.1)]);
    margins(&v, &[("peak stress", 0.2585467407)]);
    assert_eq!(code, 0);
    // The end of a curve is still on it; past the end nothing is given.
    assert_eq!(with("kt", f, &[("radius = 4 mm", "radius = 8 mm")], &[]).0, 0);
    for off in [("radius = 4 mm", "radius = 9 mm"), ("radius = 4 mm", "radius = 1 mm"), ("large size = 50 mm", "large size = 80 mm"), ("nominal section = net", "nominal section = gross")] {
        let (code, v, _) = with("kt", f, &[off], &[]);
        assert_eq!((result(&v, "peak stress"), code), ("Not checked", 5), "{off:?}");
    }
    refuses("kt", f, &[("0.05 1.9, 0.2 1.35", "0,05 1,9, 0,2 1,35")], &[], "two numbers");
    refuses("kt", f, &[("curve = 1.5", "curve = 1.1")], &[], "there twice");
    refuses("kt", f, &[("end of the notch\n", "")], &[], "may be cut");
    // Hole of 10 mm in 50 mm: net 2 + 0.8^3 = 2.512, and 80 MPa on the gross section is 100 MPa on the net one.
    let t = TempDir::new("j3-kt-hole");
    let file = t.write("hole.kt", "statics kt 1\nshape = hole in a plate\nwidth = 50 mm\nhole diameter = 10 mm\nnominal stress = 80 MPa\nnominal section = gross\nallowable stress = 250 MPa\nsafety factor = 1\nend of the notch\n");
    let (code, v, _) = run(&["kt", &file.to_string_lossy()]);
    values(&v, &[("stress concentration factor, net section", 2.512), ("peak stress", 251.2)]);
    assert_eq!(code, 3);
}

#[test]
fn row_74_bevel_gears() {
    let f = "drive.bevel";
    let (code, v, _) = with("bevel", f, &[], &[]);
    values(&v, &[("pinion pitch angle", 26.565051177), ("cone distance", 89.442719100), ("tangential force at the middle of the face", 2.906146291), ("pinion radial force = gear axial force", 0.9460810289), ("pinion axial force = gear radial force", 0.4730405145)]);
    margins(&v, &[("pinion bending stress", 250. / 1.2 / 150. - 1.), ("gear bending stress", 250. / 1.2 / 187.5 - 1.), ("contact stress", 1300. / 1006.6285539596 - 1.)]);
    assert_eq!(code, 0);
    let (code, v, _) = with("bevel", f, &[("load factor = 1.5\n", "")], &[]);
    assert_eq!((result(&v, "gear bending stress"), result(&v, "contact stress"), code), ("Not checked", "Not checked", 5));
    // 0.3 x 89.44 = 26.83 mm: a face of 30 mm is no PASS.
    let (code, v, _) = with("bevel", f, &[("face width = 25 mm", "face width = 30 mm")], &[]);
    assert_eq!((result(&v, "pinion bending stress"), result(&v, "contact stress"), code), ("Not checked", "Not checked", 5));
    refuses("bevel", f, &[("face width = 25 mm", "face width = 50 mm")], &[], "cone distance");
    refuses("bevel", f, &[("angle = 20 deg", "angle = 20")], &[], "deg");
    refuses("bevel", f, &[("end of the gears\n", "")], &[], "may be cut");
}

#[test]
fn row_74_a_worm_gear() {
    let f = "hoist.worm";
    let (code, v, _) = with("worm", f, &[], &[]);
    values(&v, &[
        ("lead angle", 11.309932474), ("gear tangential force = worm axial force", 5.), ("worm tangential force = gear axial force", 1.2796623251), ("radial force on both", 1.8758537455),
        ("worm torque", 31.991558128), ("efficiency", 78.145615476), ("input power", 5025.2221997), ("power lost", 1098.2313827), ("sliding speed", 4.0047605611),
    ]);
    margins(&v, &[("gear force", 0.2), ("gear bending stress", 120. / 1.5 / 77.907279409 - 1.), ("oil temperature", 90. - 79.911569135)]);
    // 35 mm of face on a 50 mm worm: 33.33 mm count, and a wider gear is no stronger.
    values(&v, &[("gear face width that counts", 100. / 3.)]);
    let (_, wide, _) = with("worm", f, &[("face width = 35 mm", "face width = 90 mm")], &[]);
    margins(&wide, &[("gear bending stress", 120. / 1.5 / 77.907279409 - 1.)]);
    let (_, fine, _) = with("worm", f, &[("axial module = 5 mm", "axial module = 1.25 mm"), ("gear torque = 500 N*m", "gear torque = 5 N*m")], &[]);
    assert_eq!(result(&fine, "gear bending stress"), "Not checked");
    // 0.1 is under cos 20 x tan 11.31 = 0.188: the load drives the worm back.
    assert_eq!((result(&v, "friction holds the stopped gear"), code), ("FAIL", 3));
    let (code, v, _) = with("worm", f, &[("static friction = 0.1", "static friction = 0.25")], &[]);
    assert_eq!((result(&v, "friction holds the stopped gear"), code), ("Not checked", 5));
    let (code, v, _) = with("worm", f, &[("stopped = yes", "stopped = no"), ("ambient = 25 C\n", "")], &[]);
    assert_eq!((result(&v, "oil temperature"), code), ("Not checked", 5));
    refuses("worm", f, &[("ambient = 25 C", "ambient = 25")], &[], "no unit");
    refuses("worm", f, &[("end of the gears\n", "")], &[], "may be cut");
}

#[test]
fn row_161_a_stiffened_panel() {
    let f = "wing.panel";
    let (code, v, _) = with("panel", f, &[], &[]);
    values(&v, &[("skin buckling stress", 73.838360087), ("lower, crippling stress", 303.66431560), ("upper, crippling stress", 283.42002790), ("stringer crippling stress", 293.54217175), ("stringer stress at failure", 259.09309409), ("effective skin width at failure", 64.06109365), ("slenderness", 33.71043936), ("failure line load", 622.08724155)]);
    margins(&v, &[("panel failure", 1.0736241385)]);
    assert_eq!(code, 0);
    // 73.84 MPa on 160 / 120 + 2 mm of section is 246.1 N/mm, under 1.5 x 200.
    let (code, v, _) = with("panel", f, &[("may buckle = yes", "may buckle = no")], &[]);
    margins(&v, &[("skin buckling", 73.838360087 * (160. / 120. + 2.) / 300. - 1.)]);
    assert_eq!(code, 3);
    // Rivets far apart let the skin go first: 3 pi^2 E / (12 (1 - 0.33^2)) x (2 / 60)^2.
    let (_, v, _) = with("panel", f, &[("rivet pitch = 25 mm", "rivet pitch = 60 mm")], &[]);
    values(&v, &[("stringer stress at failure", 221.51508026)]);
    let (code, v, _) = with("panel", f, &[("rivet pitch = 25 mm\n", "")], &[]);
    assert_eq!((result(&v, "skin buckling between rivets"), result(&v, "panel failure"), code), ("Not checked", "Not checked", 5));
    // An open stringer without its twisting stress is no PASS, and a low one ends the panel.
    let (code, v, _) = with("panel", f, &[("twisting stress = 290 MPa\n", "")], &[]);
    assert_eq!((result(&v, "stringer twisting"), result(&v, "panel failure"), code), ("Not checked", "Not checked", 5));
    let (_, v, _) = with("panel", f, &[("twisting stress = 290 MPa", "twisting stress = 200 MPa")], &[]);
    values(&v, &[("stringer stress at failure", 200.), ("failure line load", 509.71128823)]);
    // The formula ends at three quarters of the yield stress.
    let (_, v, _) = with("panel", f, &[("coefficient 0.28", "coefficient 0.6")], &[]);
    values(&v, &[("upper, crippling stress", 337.5)]);
    refuses("panel", f, &[("coefficient source = made-up numbers, not of any handbook\n", "")], &[], "coefficient source");
    refuses("panel", f, &[("angle = upper: leg 1 20 mm, leg 2 20 mm, thickness 2 mm, coefficient 0.28\n", "")], &[], "within 10 percent");
    refuses("panel", f, &[("end of the panel\n", "")], &[], "may be cut");
}

#[test]
fn row_165_a_pressure_cabin() {
    let f = "fuselage.cabin";
    let (code, v, _) = with("cabin", f, &[], &[]);
    values(&v, &[
        ("hoop line load", 114.), ("long line load", 107.), ("skin hoop stress between frames", 81.428571429), ("skin hoop stress, frames spread out", 62.640864080),
        ("skin long stress", 59.141196013), ("stringer stress", 36.306939905), ("stringer load", 36.306939905 * 0.15), ("frame stress", 43.837983813), ("frame hoop load", 43.837983813 * 0.3),
    ]);
    margins(&v, &[("skin hoop stress", 200. / 81.428571429 - 1.), ("frame stress", 200. / 63.837983813 - 1.)]);
    assert_eq!(code, 0);
    // Without its bending the frame has a mean stress only, and that is no PASS.
    let (code, v, _) = with("cabin", f, &[("frame bending stress = 20 MPa\n", "")], &[]);
    assert_eq!((result(&v, "frame stress"), code), ("Not checked", 5));
    // A large pull along the cabin squeezes the frames: 72 GPa x the hoop strain is -15.93625728 MPa.
    let pull = ("axial line load = 50 N/mm", "axial line load = 600 N/mm");
    let (_, v, _) = with("cabin", f, &[pull, ("frame compression allowable = 100 MPa\n", "")], &[]);
    values(&v, &[("frame stress", -15.93625728)]);
    assert_eq!(result(&v, "frame in compression"), "Not checked");
    let (_, v, _) = with("cabin", f, &[pull], &[]);
    margins(&v, &[("frame in compression", 100. / 1.5 / (20. + 15.93625728) - 1.)]);
    let (code, v, _) = with("cabin", f, &[("joined to skin = yes", "joined to skin = no")], &[]);
    values(&v, &[("stringer stress", 32.269767442)]);
    assert_eq!((result(&v, "frame stress"), code), ("Not checked", 5));
    let (code, v, _) = with("cabin", f, &[("axial line load = 50 N/mm", "axial line load = -200 N/mm")], &[]);
    assert_eq!((result(&v, "skin long stress"), code), ("Not checked", 5));
    // -30 N/mm leaves a pull of 27 N/mm of the 57 that the pressure gives. The pressure alone pulls the skin with 35.885382 MPa, and with the
    // pressure lost the 30 N/mm is compression, which was not said before.
    let (code, v, _) = with("cabin", f, &[("axial line load = 50 N/mm", "axial line load = -30 N/mm")], &[]);
    margins(&v, &[("skin long stress, pressure alone", 4.573300005), ("stringer stress, pressure alone", 13.758446886)]);
    assert_eq!((result(&v, "the load with the pressure lost"), code), ("Not checked", 5));
    assert_eq!(with("cabin", f, &[("skin allowable = 300 MPa", "skin allowable = 100 MPa")], &[]).0, 3);
    refuses("cabin", f, &[("axial line load = 50 N/mm\n", "")], &[], "axial line load");
    refuses("cabin", f, &[("end of the cabin\n", "")], &[], "may be cut");
}

#[test]
fn row_189_fatigue_at_a_fastener_hole() {
    let f = "splice.holefatigue";
    let (code, v, _) = with("hole-fatigue", f, &[], &[]);
    // 0.72 x 1.4 x 1.4 x 2000 / 18 = 156.8; 0.72 x 3.14 x 6000 / 90 = 150.72; the reference is 8000 / 90.
    values(&v, &[("bypass factor, gross", 3.14), ("peak stress from bearing", 156.8), ("peak stress from bypass", 150.72), ("stress severity factor", 3.4596), ("mean life", 189968.12499)]);
    margins(&v, &[("fatigue life", 1.1107569444)]);
    assert_eq!(code, 0);
    assert_eq!(with("hole-fatigue", f, &[("required life = 30000", "required life = 90000")], &[]).0, 3);
    // A different stress ratio is not read off this curve.
    let (code, v, _) = with("hole-fatigue", f, &[("\nstress ratio = 0.1", "\nstress ratio = -1")], &[]);
    assert_eq!((result(&v, "fatigue life"), code), ("Not checked", 5));
    // Above the curve the life is under its first point; below it, over its last.
    assert_eq!(with("hole-fatigue", f, &[("bypass load = 6 kN", "bypass load = 20 kN")], &[]).0, 3);
    let low = [("bypass load = 6 kN", "bypass load = 2 kN"), ("load transfer = 2 kN", "load transfer = 1 kN")];
    assert_eq!(with("hole-fatigue", f, &low, &[]).0, 0);
    let long = [low[0], low[1], ("required life = 30000", "required life = 1e6")];
    assert_eq!(with("hole-fatigue", f, &long, &[]).0, 5);
    refuses("hole-fatigue", f, &[("1e5, 350 MPa", "1e5, 550 MPa")], &[], "falling");
    refuses("hole-fatigue", f, &[("end of the hole\n", "")], &[], "may be cut");
}

#[test]
fn row_176_an_allowable_knocked_down() {
    let f = "skin.knockdown";
    let (code, v, _) = with("knockdown", f, &[], &[]);
    // Wet at 70 C: 0.95 - 0.2 x 47 / 57 = 0.785088, x 0.7 x 300 MPa.
    values(&v, &[("share left at 70 °C, wet", 0.7850877193), ("allowable at 70 °C, wet", 164.86842105), ("allowable at -55 °C, wet", 210.), ("lowest allowable", 164.86842105)]);
    margins(&v, &[("applied stress", 0.2212475634)]);
    assert_eq!(code, 0);
    // The end of the curve is on it, also when it is typed in F.
    assert_eq!(with("knockdown", f, &[("temperature = 70 C", "temperature = 176 F")], &[]).0, 0);
    let (code, v, _) = with("knockdown", f, &[("temperature = 70 C", "temperature = 95 C")], &[]);
    assert_eq!((result(&v, "allowable at 95 °C, wet"), code), ("Not checked", 5));
    assert_eq!(with("knockdown", f, &[("applied stress = 90 MPa", "applied stress = 120 MPa")], &[]).0, 3);
    refuses("knockdown", f, &[("condition = wet", "condition = hot wet")], &[], "no curve");
    refuses("knockdown", f, &[("impact damage: 0.7", "impact damage: 1.7")], &[], "0.001 to 1");
    refuses("knockdown", f, &[("temperature = 70 C", "temperature = 70")], &[], "no unit");
    refuses("knockdown", f, &[("end of the knockdown\n", "")], &[], "may be cut");
}

#[test]
fn row_230_the_inertia_of_a_vehicle() {
    let f = "vehicle.csv";
    let more = ["--products", "integral", "--izz-max", "80 kg*m2"];
    let (code, v, _) = with("inertia", f, &[], &more);
    values(&v, &[
        ("mass", 170.), ("centre x", 235.29411765), ("centre y", 58.823529412), ("centre z", 5.8823529412), ("Ixx", 15.105882353), ("Iyy", 70.482352941), ("Izz", 74.9),
        ("Ixy", 8.6470588235), ("Ixz", -8.2352941176), ("Iyz", -1.0588235294), ("principal inertia 1", 12.67963272), ("principal inertia 2", 71.79233779), ("principal inertia 3", 76.01626479),
    ]);
    margins(&v, &[("Izz upper limit", 5.1)]);
    assert_eq!(code, 0);
    // The other sign of the products turns the frame's Ixy: the sum is -7.647 + 1 as an element of the tensor.
    values(&with("inertia", f, &[], &["--products", "tensor"]).1, &[("Ixy", -6.6470588235)]);
    assert_eq!(with("inertia", f, &[], &["--products", "integral", "--izz-max", "70 kg*m2"]).0, 3);
    // A blank own inertia is not 0, and no limit is judged on a part of the list.
    let (code, v, _) = with("inertia", f, &[("-100,1,2,2.5", "-100,,2,2.5")], &more);
    assert_eq!((result(&v, "line 3, battery"), result(&v, "Izz upper limit"), code), ("Not checked", "Not checked", 5));
    // 1 + 2 is under 25: no real body.
    let (_, v, _) = with("inertia", f, &[("-100,1,2,2.5", "-100,1,2,25")], &more);
    assert_eq!(result(&v, "line 3, battery"), "Not checked");
    refuses("inertia", f, &[], &[], "--products");
    refuses("inertia", f, &[("mass (kg)", "mass (mm)")], &more, "unit");
    refuses("inertia", f, &[("iyz (kg*m2)", "ixz (kg*m2)")], &more, "twice");
    refuses("inertia", f, &[("end of the items\n", "")], &more, "may be cut");
}
