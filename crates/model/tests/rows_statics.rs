//! Job rows of Statics that need the geometry engine: 3 (a parametric part), 10 (one part in many sizes) and 11 (a layout that drives several parts).
//! Every volume was worked out by hand from the drawing, as the lines beside it say.

use std::f64::consts::PI;
use std::path::PathBuf;
use std::process::Command;

use quarter_model::{Built, Doc, Engine};

fn build(text: &str) -> Built {
    let d = Doc::read(text).unwrap_or_else(|e| panic!("{e}"));
    Engine::default().build(d, true).1
}

#[track_caller]
fn volume(b: &Built, want: f64) {
    assert_eq!(b.wrong, [], "no step went wrong");
    assert_eq!((b.pieces, b.look.loose), (1, 0));
    let v = b.volume.expect("a volume");
    assert!((v - want).abs() < want * 1e-6, "{v} is not {want}");
}

/// A folder of its own for one test, empty at the start.
fn folder(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("statics-rows-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a folder");
    p
}

fn part(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics-part")).args(args).output().expect("statics-part runs");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

/// Half of a plate with a row of holes and two round corners, and the other half as its mirror.
const PLATE: &str = r#"
name = "Plate"
[values]
wide = "60 mm"
deep = "wide * 2 / 3"
thick = "10 mm"
bore = "6 mm"
[[step]]
name = "Half"
do = "extrude"
by = "thick"
shape = [{ rect = ["wide", "deep / 2"], at = ["0", "deep / 4"] }]
[[step]]
name = "Hole"
do = "holes"
on = "Half.top"
size = "bore"
at = [["wide / 2 - 10 mm", "deep / 4"]]
[[step]]
name = "Row"
do = "pattern"
steps = ["Hole"]
along = ["10 mm - wide / 2", "0", "0"]
count = 3
[[step]]
name = "Corners"
do = "fillet"
by = "5 mm"
edges = ["Half.side 2 & Half.side 3", "Half.side 3 & Half.side 4"]
[[step]]
name = "Other half"
do = "mirror"
across = "y"
"#;

#[test]
fn row_3_a_parametric_part_from_steps_and_named_sizes() {
    // w x d less four corners of (1 - pi/4) 5^2 and six holes of 6 mm, 10 mm thick.
    let want = |w: f64, bore: f64| (w * w * 2. / 3. - (4. - PI) * 25. - 6. * PI * bore * bore / 4.) * 10.;
    let b = build(PLATE);
    volume(&b, want(60., 6.));
    assert_eq!(quarter_solid::each_hole(&b.look).len(), 6);
    // The same row on the plane of the mirror: half of each hole is in the half, and the two halves of its wall become one. Three holes.
    let b = build(&PLATE.replace("\"deep / 4\"]]", "\"0\"]]"));
    volume(&b, want(60., 6.) + 3. * PI * 9. * 10.);
    assert_eq!(quarter_solid::each_hole(&b.look).len(), 3);
    // One name changed, and the plate, its holes, their places and its corners follow.
    volume(&build(&PLATE.replace("wide = \"60 mm\"", "wide = \"90 mm\"")), want(90., 6.));
    volume(&build(&PLATE.replace("bore = \"6 mm\"", "bore = \"8 mm\"")), want(60., 8.));

    // A shaft that is turned, with a step and a keyway. 20 mm across for 20 mm and 12 mm across for 30 mm.
    let shaft = r#"
name = "Shaft"
[values]
key = "4 mm"
[[step]]
name = "Shaft"
do = "revolve"
on = "front"
around = "y"
shape = [{ points = [["0", "0"], ["10", "0"], ["10", "20"], ["6", "20"], ["6", "50"], ["0", "50"]] }]
"#;
    let whole = PI * (100. * 20. + 36. * 30.);
    volume(&build(shaft), whole);
    // The keyway, 4 mm wide and 10 long, down to 4 mm from the axis: 10 x (2 sqrt(96) + 100 asin 0.2 - 16) = 237.317 mm3 are gone.
    let keyway = "[[step]]\nname = \"Keyway\"\ndo = \"cut\"\non = \"front\"\nlift = \"4 mm\"\nby = \"10 mm\"\nshape = [{ rect = [\"key\", \"10 mm\"], at = [\"0\", \"10 mm\"] }]\n";
    let gone = 10. * (2. * 96f64.sqrt() + 100. * 0.2f64.asin() - 16.);
    assert!((gone - 237.317).abs() < 1e-3);
    volume(&build(&format!("{shaft}{keyway}")), whole - gone);

    // A size that cannot be is said at its step, and is no part that looks right.
    let bad = build(&PLATE.replace("by = \"5 mm\"", "by = \"50 mm\""));
    assert_eq!(bad.wrong.iter().map(|w| w.0).collect::<Vec<_>>(), [3], "{:?}", bad.wrong);
}

const SIZED: &str = "name = \"Link\"\n[values]\nwide = \"60 mm\"\nbore = \"5 mm\"\nthick = \"10 mm\"\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\nby = \"thick\"\nshape = [{ rect = [\"wide\", \"40 mm\"] }]\n[[step]]\nname = \"Hole\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = \"bore\"\nat = [[\"0\", \"0\"]]\n";

#[test]
fn row_10_one_part_in_many_sizes() {
    let f = folder("family");
    let at = |n: &str| f.join(n).to_string_lossy().into_owned();
    std::fs::write(f.join("link.part"), SIZED).expect("written");
    let table = |s: &str| std::fs::write(f.join("sizes.csv"), s).expect("written");
    let out = |n: &str| { std::fs::create_dir_all(f.join(n)).expect("a folder"); at(n) };
    // (40 x 40 - 4 pi) x 10 = 15874.3 mm3 and (80 x 40 - 9 pi) x 10 = 31717.3 mm3.
    table("configuration,wide,bore\nsmall,40 mm,4 mm\nlarge,80 mm,6 mm\nend of the sizes\n");
    let (code, said, err) = part(&[&at("link.part"), "--sizes", &at("sizes.csv"), "--to", &out("one")]);
    assert_eq!(code, 0, "{said}{err}");
    assert!(said.contains("small: made, 40 x 40 x 10 mm, 15.874 cm3") && said.contains("large: made, 80 x 40 x 10 mm, 31.717 cm3"), "{said}");
    // Each file read by itself: the model, and the part that can be changed further.
    for (n, wide, bore) in [("small", 40., 4.), ("large", 80., 6f64)] {
        let want = (wide * 40. - PI * bore * bore / 4.) * 10.;
        let s = quarter_solid::Shape::new(quarter_solid::read("a.step", &std::fs::read(f.join(format!("one/{n}.step"))).expect("the model")).expect("reads"));
        let v = quarter_solid::measure::Whole::of(&s).volume.expect("a volume");
        assert!((v - want).abs() < want * 1e-3, "{n}: {v} is not {want}");
        volume(&build(&std::fs::read_to_string(f.join(format!("one/{n}.part"))).expect("the part")), want);
    }
    // Nothing is written over.
    assert_eq!(part(&[&at("link.part"), "--sizes", &at("sizes.csv"), "--to", &at("one")]).0, 2);
    // A size at which the part cannot be made is named, gives no file, and the others are made.
    table("configuration;thick\nflat;0 mm\ngood;5 mm\nend of the sizes\n");
    let (code, said, _) = part(&[&at("link.part"), "--sizes", &at("sizes.csv"), "--to", &out("two"), "--json"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("{\"configuration\":\"flat\"") && said.contains("\"volume_mm3\":null") && !f.join("two/flat.step").exists() && f.join("two/good.step").exists(), "{said}");
    // A name that the part does not have, a blank cell, a decimal comma, a name twice, and a table that is cut.
    for (t, word) in [
        ("configuration,width\na,40 mm\nend of the sizes\n", "no value called width"),
        ("configuration,wide,bore\na,40 mm,\nend of the sizes\n", "may be blank"),
        ("configuration,wide\na,40,5 mm\nend of the sizes\n", "cells are needed"),
        ("configuration,wide\na,40 mm\nA,50 mm\nend of the sizes\n", "there twice"),
        ("configuration,wide\na,40 mm\n", "may be cut"),
        ("configuration,wide\n../a,40 mm\nend of the sizes\n", "a file cannot have"),
    ] {
        table(t);
        let (code, _, err) = part(&[&at("link.part"), "--sizes", &at("sizes.csv"), "--to", &out("three")]);
        assert!(code == 2 && err.contains(word), "{word}: {code} {err}");
    }
    assert_eq!(std::fs::read_dir(f.join("three")).expect("the folder").count(), 0);
    std::fs::remove_dir_all(&f).expect("removed");
}

/// Two axles, the second at some distance to the right and 10 mm up, and the hole for both.
const LAYOUT: &str = "name = \"Layout\"\n[values]\ncentres = \"50 mm\"\nbore = \"8 mm\"\n[[step]]\nname = \"Axles\"\ndo = \"extrude\"\nby = \"1 mm\"\nsketch = \"\"\"\npoint foot 50 0\npoint axle 50 10\nline along origin foot\nline rise foot axle\nhorizontal along\nvertical rise\ndistance along = centres\ndistance rise = 10 mm\n\"\"\"\n";
/// The plate under both axles, 20 mm further on every side.
const UNDER: &str = "name = \"Under\"\n[values]\naxle_x = \"layout\"\naxle_y = \"layout\"\nbore = \"layout\"\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\nby = \"10 mm\"\nshape = [{ rect = [\"axle_x + 40 mm\", \"axle_y + 40 mm\"], at = [\"axle_x / 2\", \"axle_y / 2\"] }]\n[[step]]\nname = \"Holes\"\ndo = \"cut\"\non = \"ground\"\nthrough = true\nshape = [{ circle = \"bore\" }, { circle = \"bore\", at = [\"axle_x\", \"axle_y\"] }]\n";
/// A link of round ends between them.
const LINK: &str = "name = \"Link\"\n[values]\naxle_x = \"layout\"\naxle_y = \"layout\"\nbore = \"layout\"\n[[step]]\nname = \"Eye\"\ndo = \"extrude\"\nby = \"4 mm\"\nshape = [{ circle = \"30 mm\", at = [\"axle_x\", \"axle_y\"] }, { circle = \"bore\", at = [\"axle_x\", \"axle_y\"], hole = true }]\n";

#[test]
fn row_11_a_layout_that_drives_several_parts() {
    let f = folder("layout");
    let at = |n: &str| f.join(n).to_string_lossy().into_owned();
    let put = |n: &str, s: &str| std::fs::write(f.join(n), s).expect("written");
    put("under.part", UNDER);
    put("link.part", LINK);
    let ask = |n: &str| part(&[&at(n), "--layout", &at("layout.part"), "--json"]);
    let number = |said: &str, key: &str| -> f64 { said.split_once(&format!("\"{key}\":")).and_then(|x| x.1.split([',', '}']).next()).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("no {key} in {said}")) };
    // The centres at 50 and then at 70 mm, the bore at 8 and then at 10: both parts follow, and their holes stay in line.
    for (centres, bore) in [(50., 8.), (70., 10f64)] {
        put("layout.part", &LAYOUT.replace("\"50 mm\"", &format!("\"{centres} mm\"")).replace("\"8 mm\"", &format!("\"{bore} mm\"")));
        let (code, under, err) = ask("under.part");
        assert_eq!(code, 0, "{under}{err}");
        let want = ((centres + 40.) * 50. - 2. * PI * bore * bore / 4.) * 10.;
        assert!((number(&under, "volume_mm3") - want).abs() < want * 1e-6, "{under}");
        let (code, link, err) = ask("link.part");
        assert_eq!(code, 0, "{link}{err}");
        let want = PI * (225. - bore * bore / 4.) * 4.;
        assert!((number(&link, "volume_mm3") - want).abs() < want * 1e-6, "{link}");
        assert!(under.contains(&format!("{{\"diameter_mm\":{bore},\"depth_mm\":10,\"at_mm\":[{centres},10,5]")), "{under}");
        assert!(link.contains(&format!("{{\"diameter_mm\":{bore},\"depth_mm\":4,\"at_mm\":[{centres},10,2]")), "{link}");
    }
    // A layout that can still move, one that contradicts itself, a name that it does not give, a part that takes nothing from it, and none at all.
    for (layout, piece, word) in [
        (LAYOUT.replace("distance rise = 10 mm\n", ""), LINK.to_string(), "still free"),
        (LAYOUT.replace("distance rise = 10 mm\n", "distance rise = 10 mm\ndistance origin axle = 20 mm\n"), LINK.to_string(), "Axles"),
        (LAYOUT.to_string(), LINK.replace("bore", "borehole"), "has no borehole"),
        (LAYOUT.to_string(), SIZED.to_string(), "drives nothing"),
    ] {
        put("layout.part", &layout);
        put("piece.part", &piece);
        let (code, said, err) = ask("piece.part");
        assert!(code == 2 && said.is_empty() && err.contains(word), "{word}: {code} {err}");
    }
    // Without its layout the part says which sizes are open, and is not made.
    assert_eq!(part(&[&at("link.part")]).0, 1);
    std::fs::remove_dir_all(&f).expect("removed");
}
