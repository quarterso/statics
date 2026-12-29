//! Rows 34, 40, 45, 72, 181, 182, 195 and 224 of the job list, each through the command itself.
//! The inputs are made up. Every expected number was worked out apart from the program with python3: a second solver on another grid for
//! the journal bearing, a random search for the best place of a pattern, rigid frames tried densely for the loop, and the tolerance factor
//! 1.9738 of 18 coupons by its own integral (tables print 1.974).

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
    let t = TempDir::new(&format!("r4-{command}-{count}"));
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

/// Within a share of the number.
fn close(a: f64, b: f64, by: f64) {
    assert!((a / b - 1.).abs() <= by, "{a} is not {b}");
}

/// A file of these words in a folder of its own, through the command.
fn typed(command: &str, name: &str, text: &str) -> (i32, Value, String) {
    let count = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = TempDir::new(&format!("r4-typed-{count}"));
    let f = t.write(name, text).to_string_lossy().into_owned();
    run(&[command, &f])
}

#[test]
fn row_72_a_journal_bearing_with_its_heat_balance() {
    let f = "warm.journal";
    let (code, v, _) = with("journal", f, &[], &[]);
    // The second solver: eccentricity 0.505, 14.56 mPa s at 58.75 C, outlet 72.50 C, 991.6 W, 20.6 cm3/s.
    for (name, want, by) in [("eccentricity ratio", 0.505, 0.02), ("viscosity in the film", 14.56, 0.03), ("film temperature", 58.75, 0.01), ("oil outlet temperature", 72.50, 0.015), ("friction power", 991.6, 0.03), ("side flow", 20.61, 0.03), ("least film", 24.75, 0.02)] {
        close(value(&v, name), want, by);
    }
    // The heat that is made is the heat that leaves: P = cv x Q x rise.
    let rise = value(&v, "temperature rise of the oil (all heat in the side flow)");
    close(value(&v, "friction power"), 1.75 * value(&v, "side flow") * rise, 1e-9);
    close(value(&v, "oil outlet temperature") - 45., rise, 1e-6);
    assert_eq!((result(&v, "least film"), result(&v, "oil outlet temperature"), code), ("PASS", "PASS", 0));
    assert_eq!(with("journal", f, &[("limit = 80 C", "limit = 70 C")], &[]).0, 3);
    // Points that are far apart, or that end below the film temperature, give no answer.
    let (code, v, _) = with("journal", f, &[("viscosity at = 55 C; 16.5 mPa*s\n", "")], &[]);
    assert_eq!((result(&v, "heat balance"), code), ("Not checked", 5));
    let (code, v, _) = with("journal", f, &[("oil inlet = 45 C", "oil inlet = 84 C")], &[]);
    assert_eq!((result(&v, "heat balance"), code), ("Not checked", 5));
    refuses("journal", f, &[("oil inlet = 45 C", "oil inlet = 20 C")], &[], "colder than the first point");
    refuses("journal", f, &[("oil inlet = 45 C", "oil inlet = 45 C\nviscosity = 10 mPa*s")], &[], "not both");
    // One viscosity has no heat balance: an outlet limit beside it is refused, not dropped.
    let one = [("viscosity at = 40 C; 30 mPa*s\n", "viscosity = 14 mPa*s\n"), ("viscosity at = 55 C; 16.5 mPa*s\n", ""), ("viscosity at = 70 C; 10 mPa*s\n", ""), ("viscosity at = 85 C; 6.5 mPa*s\n", "")];
    refuses("journal", f, &one, &[], "would be passed over");
    refuses("journal", f, &[("oil heat capacity = 1.75 MJ/m3/K\n", "")], &[], "heat balance needs");
    refuses("journal", f, &[("70 C; 10 mPa*s", "70 C; 20 mPa*s")], &[], "thinner");
    refuses("journal", f, &[("end of the bearing\n", "")], &[], "may be cut");
}

#[test]
fn row_45_tilt_and_roll_carry_to_the_pieces_after() {
    // Two pieces of 100 mm in a line, the first turned and tilted by up to 1 degree: y and z reach 200 sin 1 = 3.490481 mm, and x is
    // 200 cos 1 cos 1 = 199.939083 mm or more.
    let t = "statics loop 1\npart = a; 100 mm +0 -0; turn 0 1; tilt 0 1\npart = b; 100 mm +0 -0; turn 0 0\nlimit x = 199.9 mm; 200.1 mm\nlimit y = -3.5 mm; 3.5 mm\nlimit z = -3.5 mm; 3.5 mm\nend of the loop\n";
    let (code, v, _) = typed("loop", "a.loop", t);
    values(&v, &[("z worst case most", 3.4904812874), ("z worst case least", -3.4904812874), ("y worst case most", 3.4904812874), ("x worst case least", 199.9390827)]);
    assert_eq!(code, 0);
    let (code, v, _) = typed("loop", "a.loop", &t.replace("limit z = -3.5 mm; 3.5 mm", "limit z = -3 mm; 3 mm"));
    assert_eq!((result(&v, "z worst case"), code), ("FAIL", 3));
    // A quarter roll turns the next bend out of the plane: the second piece goes up. Tried densely: x to 100.874366, y to 1.748465, z
    // from 49.862007 to 50.1 mm.
    let t = "statics loop 1\npart = a; 100 mm +0 -0; angle 0 0; roll 90 2\npart = b; 50 mm +0.1 -0.1; turn 90 1\nlimit x = 99 mm; 101 mm\nlimit y = -2 mm; 2 mm\nlimit z = 49.8 mm; 50.2 mm\nend of the loop\n";
    let (code, v, _) = typed("loop", "b.loop", t);
    values(&v, &[("x worst case most", 100.8743655625), ("x worst case least", 99.1256344375), ("y worst case most", 1.7484647848), ("z worst case least", 49.8620068863), ("z worst case most", 50.1), ("z nominal (middle sizes)", 50.)]);
    assert_eq!(code, 0);
    assert_eq!(typed("loop", "b.loop", &t.replace("49.8 mm; 50.2", "49.9 mm; 50.2")).0, 3);
    let (code, _, err) = typed("loop", "b.loop", &t.replace("roll 90 2", "roll 90 2; roll 0 1"));
    assert!(code == 2 && err.contains("there twice"), "{err}");
}

/// The sample drawing with each first text put in place of the second, beside an edges file with its own changes.
fn drawing(dxf: &[(&str, &str)], edges: &[(&str, &str)]) -> (i32, Value, String) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows");
    let change = |name: &str, all: &[(&str, &str)]| all.iter().fold(std::fs::read_to_string(dir.join(name)).expect("the sample"), |t, (old, new)| {
        assert!(t.contains(old), "{name} has no \"{old}\"");
        t.replace(old, new)
    });
    let count = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = TempDir::new(&format!("r4-dxf-{count}"));
    t.write("splice.dxf", &change("splice.dxf", dxf));
    let f = t.write("splice.edges", &change("splice.edges", edges)).to_string_lossy().into_owned();
    run(&["edge-rules", &f])
}

#[test]
fn row_224_edge_distance_and_pitch_from_a_drawing() {
    let (code, v, _) = drawing(&[], &[]);
    // The plate is 200 x 100 mm with one corner of radius 20 mm. H3 is at (185, 85), and the centre of the corner at (180, 80):
    // 20 - sqrt(50) = 12.928932 mm, where a square corner would give 15. The straight pieces of the arc are off by 20 (1 - cos 0.5) = 0.000762.
    let holes = v["holes"].as_array().expect("holes");
    assert_eq!(holes.len(), 3, "{v}");
    // Beside the corner of two pieces the nearest straight piece is closer than the corner by the factor cos 0.5.
    near(holes[2]["edge_distance_mm"].as_f64().expect("a number"), 12.928932 * 0.999_961_923 - 0.000762);
    near(holes[0]["edge_distance_mm"].as_f64().expect("a number"), 15. - 0.000762);
    assert_eq!((holes[1]["x_mm"].as_f64(), holes[2]["diameter_mm"].as_f64()), (Some(45.), Some(6.)));
    assert_eq!((result(&v, "H3 edge distance"), result(&v, "smallest pitch of all pairs"), code), ("PASS", "PASS", 0));
    // 10 mm to the edge is 1.67 D; 20 mm between two holes is 3.33 D.
    let (code, v, _) = drawing(&[("10\n15\n20\n15\n40", "10\n10\n20\n15\n40")], &[]);
    assert_eq!((result(&v, "H1 edge distance"), code), ("FAIL", 3));
    let (code, v, _) = drawing(&[("10\n45\n20\n15\n40", "10\n35\n20\n15\n40")], &[]);
    near(check(&v, "H1 to H2 pitch")["margin"].as_f64().expect("a margin"), 20. / 6. - 4.);
    assert_eq!(code, 3);
    // 82 mm is 8 mm from the cut-out, which is drawn as four lines: 1.33 D.
    let (code, v, _) = drawing(&[("10\n45\n20\n15\n40", "10\n82\n20\n50\n40")], &[]);
    assert_eq!((result(&v, "H2 edge distance"), code), ("FAIL", 3));
    // A round plate of 240 mm with the same square cut-out: the circle is the part. H1 is sqrt(85^2 + 35^2) = 91.923882 mm from its centre.
    let plate = "0\nLWPOLYLINE\n8\nCUT\n90\n5\n70\n1\n10\n0\n20\n0\n10\n200\n20\n0\n10\n200\n20\n80\n42\n0.414213562\n10\n180\n20\n100\n10\n0\n20\n100\n";
    let (code, v, _) = drawing(&[(plate, "0\nCIRCLE\n8\nCUT\n10\n100\n20\n50\n40\n120\n")], &[]);
    let holes = v["holes"].as_array().expect("holes");
    assert_eq!((holes.len(), code), (3, 0), "{v}");
    assert!((holes[0]["edge_distance_mm"].as_f64().expect("a number") - 28.076118).abs() < 0.01, "{v}");
    // Nothing is taken for what the drawing does not say, and no edge is passed over.
    let refused = |dxf: &[(&str, &str)], edges: &[(&str, &str)], word: &str| {
        let (code, v, err) = drawing(dxf, edges);
        assert!(code == 2 && v.is_null() && err.contains(word), "{dxf:?} {edges:?}: exit {code}, {err}");
    };
    refused(&[("0\nEOF\n", "")], &[], "may be cut");
    refused(&[("70\n4\n", "70\n0\n")], &[], "does not say its unit");
    assert_eq!(drawing(&[("70\n4\n", "70\n0\n")], &[("layer = CUT", "layer = CUT\ndrawing unit = mm")]).0, 0);
    refused(&[], &[("layer = CUT", "layer = CUT\ndrawing unit = in")], "not the drawing unit");
    refused(&[], &[("layer = CUT\n", "")], "has to be closed");
    refused(&[], &[("layer = CUT", "layer = CUTS")], "nothing is on the layer");
    refused(&[("0\nCIRCLE\n8\nCUT\n10\n45", "0\nELLIPSE\n8\nCUT\n10\n45")], &[], "ELLIPSE");
    refused(&[], &[("splice.dxf", "../splice.dxf")], "no ..");
}

#[test]
fn row_34_a_position_tolerance_on_a_pattern() {
    let f = "bolts.pattern";
    let (code, v, _) = with("pattern", f, &[], &[]);
    values(&v, &[("virtual condition", 9.8), ("largest position tolerance for the fastener", 0.3)]);
    // C is off by 2 sqrt(0.01^2 + 0.05^2) = 0.101980 mm and has 0.2 + 0.08 mm. Within the pattern a random search finds 0.0319779 mm to spare.
    let spare = |v: &Value, n: &str| check(v, n)["margin"].as_f64().expect("a margin");
    for (n, want) in [("A position", 0.25 - 0.04472136), ("C position", 0.28 - 0.10198039), ("within the pattern", 0.03197788)] {
        assert!((spare(&v, n) - want).abs() < 1e-6, "{n}: {}", spare(&v, n));
    }
    assert_eq!(code, 0);
    // With no bonus 0.0012465 mm is left, and with a smaller zone nothing is.
    let (code, v, _) = with("pattern", f, &[("0.05 mm MMC", "0.05 mm RFS")], &[]);
    assert!((spare(&v, "within the pattern") - 0.00124652).abs() < 1e-6 && code == 0);
    let (code, v, _) = with("pattern", f, &[("0.05 mm MMC", "0.04 mm RFS")], &[]);
    assert_eq!((result(&v, "within the pattern"), result(&v, "C position"), code), ("FAIL", "PASS", 3));
    // The whole pattern moved by 0.3 mm: wrong to the datums, and still right within itself.
    let (code, v, _) = with("pattern", f, &[("x 10.02 mm", "x 10.32 mm"), ("x 60.03 mm", "x 60.33 mm"), ("x 60.01 mm", "x 60.31 mm"), ("x 9.98 mm", "x 10.28 mm")], &[]);
    assert_eq!((result(&v, "A position"), result(&v, "within the pattern"), code), ("FAIL", "PASS", 3));
    // A hole over its size fails and earns no bonus.
    let (code, v, _) = with("pattern", f, &[("size 10.08 mm", "size 10.12 mm")], &[]);
    assert_eq!((result(&v, "C size"), code), ("FAIL", 3));
    assert!((spare(&v, "C position") - (0.2 - 0.10198039)).abs() < 1e-6);
    let (code, v, _) = with("pattern", f, &[("measured = D: x 9.98 mm, y 40.02 mm, size 10.04 mm\n", "")], &[]);
    assert_eq!((result(&v, "every feature measured"), result(&v, "within the pattern"), code), ("Not checked", "Not checked", 5));
    // Half of 10 - 9.7 for a fixed fastener is under 0.2.
    let (code, v, _) = with("pattern", f, &[("mm floating", "mm fixed")], &[]);
    assert!(code == 3 && v["notes"].to_string().contains("projected"), "{v}");
    refuses("pattern", f, &[("0.05 mm MMC", "0.3 mm MMC")], &[], "smaller than");
    refuses("pattern", f, &[("0.2 mm MMC", "0.2 mm")], &[], "MMC, LMC or RFS");
    refuses("pattern", f, &[("end of the pattern\n", "")], &[], "may be cut");
}

#[test]
fn row_40_the_class_of_a_general_tolerance_note() {
    let (c, f) = ("general-tolerance", "general.csv");
    let class = |v: &Value| v["title"].as_str().expect("a title").to_string();
    // Coarse gives 50 mm a deviation of 0.8 mm, over the 0.35 mm allowed; medium gives 0.3 mm.
    let (code, v, _) = with(c, f, &[], &[]);
    assert!(class(&v).contains("ISO 2768-m"), "{v}");
    margins(&v, &[("overall length", 0.05), ("step", 0.4), ("corner", 0.5), ("ramp", 0.5)]);
    assert_eq!(code, 0);
    // With 0.8 mm allowed the others are the ones that decide: 10 mm has 0.5 of 0.6, 4 mm of radius 1 of 1, 30 mm of side 1 of 1 degree.
    let (code, v, _) = with(c, f, &[("0.35 mm", "0.8 mm")], &[]);
    assert!(class(&v).contains("ISO 2768-c") && code == 0, "{v}");
    // A shop that holds coarse: the length needs a tolerance of its own.
    let (code, v, _) = with(c, f, &[], &["--shop", "c"]);
    assert_eq!((result(&v, "overall length"), result(&v, "step"), code), ("FAIL", "PASS", 3));
    let (code, v, _) = with(c, f, &[], &["--shop", "m", "--class", "f"]);
    assert_eq!((result(&v, "class against the shop"), code), ("FAIL", 3));
    // A size belongs to the step that ends with it: 30 mm has 0.2 mm in medium, 30.1 mm has 0.3 mm.
    for (size, want) in [("6 mm", 0.1), ("30 mm", 0.2), ("30.1 mm", 0.3), ("120 mm", 0.3), ("400 mm", 0.5), ("1 m", 0.8), ("2 m", 1.2), ("4 m", 2.)] {
        let line = format!("{size},,5 mm");
        let (_, v, _) = with(c, f, &[("50 mm,,0.35 mm", line.as_str())], &["--class", "m"]);
        margins(&v, &[("overall length", 5. - want)]);
    }
    // Every angle of table 3, in minutes of arc, by the shorter side.
    for (side, want) in [("10 mm", [60., 60., 90., 180.]), ("50 mm", [30., 30., 60., 120.]), ("120 mm", [20., 20., 30., 60.]), ("400 mm", [10., 10., 15., 30.]), ("401 mm", [5., 5., 10., 20.])] {
        let line = format!("30 deg,{side},5 deg");
        for (class, minutes) in ["f", "m", "c", "v"].into_iter().zip(want) {
            let (_, v, _) = with(c, f, &[("30 deg,30 mm,1 deg", line.as_str())], &["--class", class]);
            margins(&v, &[("ramp", 5. - minutes / 60.)]);
        }
    }
    // Outside the tables, or where a class has no limit, nothing is passed.
    for (size, class) in [("0.4 mm", "m"), ("5 m", "m"), ("2 mm", "v"), ("3 m", "f")] {
        let line = format!("{size},,9 mm");
        let (code, v, _) = with(c, f, &[("50 mm,,0.35 mm", line.as_str())], &["--class", class]);
        assert_eq!(result(&v, "overall length"), "Not checked");
        assert_ne!(code, 0);
    }
    refuses(c, f, &[("50 mm,,0.35 mm", "50,,0.35 mm")], &[], "no unit");
    refuses(c, f, &[("30 deg,30 mm", "30 deg,")], &[], "shorter side");
    refuses(c, f, &[], &["--class", "x"], "not a class");
    refuses(c, f, &[("end of the dimensions\n", "")], &[], "may be cut");
}

#[test]
fn row_181_layup_rules_and_ply_drops() {
    let f = "skin.layup";
    let (code, v, _) = with("layup", f, &[], &[]);
    values(&v, &[("zone 1 thickness", 2.), ("zone 2 thickness", 1.6)]);
    // Two of ten plies at 45 is 20 %, two of eight is 25 %. The step is 10 mm over 2 x 0.2 mm: 1 in 25. Two plies on each side run through.
    margins(&v, &[("zone 1 least family", 10.), ("zone 2 least family", 15.), ("drop 1 taper ratio", 5.), ("cover plies", 1.), ("zone 2 plies of one angle together", 1.)]);
    assert_eq!(code, 0);
    // One ply dropped alone leaves the second zone lopsided, and only that one.
    let (code, v, _) = with("layup", f, &[("drop = 3 8;", "drop = 3;")], &[]);
    assert_eq!((result(&v, "zone 1 symmetric"), result(&v, "zone 2 symmetric"), code), ("PASS", "FAIL", 3));
    // The outer plies dropped: -45 has two plies and 45 none.
    let (code, v, _) = with("layup", f, &[("drop = 3 8;", "drop = 1 10;")], &[]);
    assert_eq!((result(&v, "zone 2 balanced"), result(&v, "zone 2 least family"), result(&v, "cover plies"), code), ("FAIL", "FAIL", "FAIL", 3));
    assert_eq!(result(&with("layup", f, &[("ratio min = 20", "ratio min = 26")], &[]).1, "drop 1 taper ratio"), "FAIL");
    assert_eq!(result(&with("layup", f, &[("at once max = 2", "at once max = 1")], &[]).1, "drop 1 plies at once"), "FAIL");
    assert_eq!(result(&with("layup", f, &[("outer angles = 45 -45", "outer angles = -45")], &[]).1, "zone 1 outer plies"), "FAIL");
    // A rule that nobody typed is told; one that is not asked is not.
    let (code, v, _) = with("layup", f, &[("same angle max = 3\n", "")], &[]);
    assert_eq!((result(&v, "same angle max"), code), ("Not checked", 5));
    assert_eq!(with("layup", f, &[("same angle max = 3", "same angle max = not asked")], &[]).0, 0);
    // 30 degrees is in none of the four families. -90 is 90.
    let (code, v, _) = with("layup", f, &[("0/90/0/0/90/0", "0/30/0/0/30/0")], &[]);
    assert_eq!((result(&v, "zone 1 balanced"), result(&v, "zone 1 least family"), code), ("FAIL", "Not checked", 3));
    assert_eq!(with("layup", f, &[("0/90/0/0/90/0", "0/90/0/0/-90/0")], &[]).0, 0);
    refuses("layup", f, &[("drop = 3 8;", "drop = 3 11;")], &[], "from 1 to 10");
    refuses("layup", f, &[("drop = 3 8;", "drop = 3 3;")], &[], "ended already");
    refuses("layup", f, &[("end of the layup\n", "")], &[], "may be cut");
}

#[test]
fn row_182_composite_allowables_after_hot_wet_open_hole_and_impact() {
    let (c, f) = ("composite-basis", "laminate-coupons.csv");
    let all = ["--environments", "cold dry, hot wet", "--states", "open hole, impact", "--applied", "compression=100 MPa", "--factor", "1.5"];
    let (code, v, _) = with(c, f, &[], &all);
    // Mean less 1.973795 standard deviations of 18 coupons.
    values(&v, &[("compression, open hole, cold dry, B-basis", 306.471237), ("compression, open hole, hot wet, B-basis", 230.416143), ("compression, impact, cold dry, B-basis", 218.427288), ("compression, impact, hot wet, B-basis", 182.358047), ("compression allowable", 182.358047)]);
    margins(&v, &[("compression allowable", 182.3580468 / 150. - 1.)]);
    assert_eq!(code, 0);
    // A state that the part has to stand and that nobody tested keeps the pass away.
    let more = ["--environments", "hot wet", "--states", "impact, delamination", "--applied", "compression=100 MPa", "--factor", "1.5"];
    let (code, v, _) = with(c, f, &[], &more);
    assert_eq!((result(&v, "compression, delamination, hot wet"), result(&v, "compression allowable"), code), ("Not checked", "Not checked", 5));
    // Too weak in one group is a fail, whatever is missing.
    let weak = ["--environments", "hot wet", "--states", "impact, delamination", "--applied", "compression=130 MPa", "--factor", "1.5"];
    assert_eq!(with(c, f, &[], &weak).0, 3);
    // Seventeen coupons are too few.
    let one = ["--environments", "hot wet", "--states", "impact", "--applied", "compression=100 MPa", "--factor", "1.5"];
    let few = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows").join(f)).expect("the sample");
    let last = few.lines().rfind(|l| l.starts_with("compression,impact,hot wet")).expect("a coupon").to_string() + "\n";
    assert_eq!(with(c, f, &[(last.as_str(), "")], &one).0, 5);
    refuses(c, f, &[], &["--states", "impact"], "--environments is missing");
    refuses(c, f, &[], &["--states", "impact", "--environments", "hot wet", "--applied", "compression=100 MPa"], "needs --factor");
    refuses(c, f, &[("strength (MPa)", "strength")], &one, "no unit");
    refuses(c, f, &[("end of the coupons\n", "")], &one, "may be cut");
}

#[test]
fn row_195_widespread_fatigue_damage_and_the_limit_of_validity() {
    let f = "fleet.wfd";
    let (code, v, _) = with("wfd", f, &[], &[]);
    // 150000 / 3 and / 2, 100000 / 3 and / 2. Repeats: 20000 / 3 - 5000 and 9000 / 2 - 4000.
    values(&v, &[("lap joint, inspections start", 50000.), ("lap joint, modification at the latest", 75000.), ("frame, inspections start", 33333.333333), ("largest limit of validity with no modification", 50000.)]);
    margins(&v, &[("lap joint, repeat interval", 1666.666667), ("frame, repeat interval", 500.), ("frame, modification", 5000.), ("frame, inspection start", 3333.333333)]);
    assert_eq!((result(&v, "frame, after the modification"), code), ("PASS", 0));
    // Past 75000 flights the lap joint needs a modification too.
    let (code, v, _) = with("wfd", f, &[("validity = 60000", "validity = 76000")], &[]);
    assert_eq!((result(&v, "lap joint, modification"), code), ("FAIL", 3));
    // Up to 50000 nothing is asked of the lap joint.
    let (code, v, _) = with("wfd", f, &[("validity = 60000", "validity = 50000"), ("average 150000, inspect from 45000, repeat 5000, crack growth 20000, growth divisor 3, found by inspection yes", "average 150000")], &[]);
    assert_eq!((result(&v, "lap joint, inspection start"), code), ("PASS", 0));
    assert_eq!(with("wfd", f, &[("inspect from 45000", "inspect from 51000")], &[]).0, 3);
    assert_eq!(with("wfd", f, &[("repeat 5000", "repeat 7000")], &[]).0, 3);
    assert_eq!(with("wfd", f, &[("modified at 45000", "modified at 55000")], &[]).0, 3);
    // Damage that no inspection finds has to be modified before inspections would start.
    assert_eq!(with("wfd", f, &[("growth divisor 3, found by inspection yes", "growth divisor 3, found by inspection no")], &[]).0, 3);
    let (_, v, _) = with("wfd", f, &[("growth divisor 2, found by inspection yes", "growth divisor 2, found by inspection no")], &[]);
    // The frame then has to be modified by 100000 / 3 and not by 100000 / 2, and 45000 is too late.
    values(&v, &[("frame, modification at the latest", 33333.333333), ("largest limit of validity with no modification", 33333.333333)]);
    assert_eq!(result(&v, "frame, modification"), "FAIL");
    for (old, new, name) in [("areas complete = yes", "areas complete = no", "areas complete"), (", crack growth 20000", "", "lap joint, repeat interval"), ("growth divisor 3, found by inspection yes", "growth divisor 3", "lap joint, found by inspection"), (", modified average 200000", "", "frame, after the modification")] {
        let (code, v, _) = with("wfd", f, &[(old, new)], &[]);
        assert_eq!((result(&v, name), code), ("Not checked", 5), "{name}");
    }
    refuses("wfd", f, &[("inspection divisor = 3\n", "")], &[], "No divisor is taken for you");
    refuses("wfd", f, &[("average 150000", "average 150,000")], &[], "not understood");
    refuses("wfd", f, &[("end of the wfd\n", "")], &[], "may be cut");
}
