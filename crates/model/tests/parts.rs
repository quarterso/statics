//! Parts drawn in steps, held against what the sums say of them.

use std::f64::consts::PI;

use quarter_model::{Built, Doc, Engine, Make};

fn build(text: &str) -> Built {
    let d = Doc::read(text).unwrap_or_else(|e| panic!("{e}"));
    // What is written is read as the same part.
    assert_eq!(Doc::read(&d.write()).unwrap(), d, "{}", d.write());
    Engine::default().build(d, true).1
}

#[track_caller]
fn volume(b: &Built, want: f64) {
    assert_eq!(b.wrong, [], "no step went wrong");
    let v = b.volume.unwrap();
    assert!((v - want).abs() < want * 1e-6, "{v} is not {want}");
    assert_eq!(b.look.loose, 0);
    assert_eq!(b.face_of.len(), b.look.model.faces.len());
}

const PLATE: &str = r#"
name = "Plate"
[values]
wide = "60 mm"
high = "wide * 2 / 3"
thick = 10
[[step]]
name = "Plate"
do = "pull"
by = "thick * 1 mm"
shape = [{ rect = ["wide", "high"] }]
"#;

#[test]
fn a_plate_with_names_for_its_sizes() {
    let b = build(PLATE);
    volume(&b, 24_000.);
    let mut f = b.faces.clone();
    f.sort();
    assert_eq!(f, ["Plate.bottom", "Plate.side 1", "Plate.side 2", "Plate.side 3", "Plate.side 4", "Plate.top"]);
    assert_eq!(b.wires.len(), 12);
    assert!(b.wires.iter().any(|w| w.name == "Plate.side 1 & Plate.top" && w.points.len() == 2));
    assert!(b.step_file.as_ref().is_some_and(|s| s.contains("MANIFOLD_SOLID_BREP")));
    // The middle of a side is 0, 0 on it.
    assert_eq!(b.planes["Plate.side 2"].at, [30., 0., 5.]);
    assert_eq!(b.planes["Plate.side 2"].out, [1., 0., 0.]);
    assert_eq!(b.planes["Plate.top"].at, [0., 0., 10.]);
}

#[test]
fn holes_rounds_and_bevels_keep_their_edges_when_a_size_changes() {
    let more = r#"
[[step]]
name = "Screws"
do = "holes"
on = "Plate.top"
size = "M3"
at = [["wide/2 - 6 mm", "high/2 - 6 mm"], ["6 mm - wide/2", "high/2 - 6 mm"]]
[[step]]
name = "Corners"
do = "round"
by = "5 mm"
edges = ["Plate.side 1 & Plate.side 2", "Plate.side 2 & Plate.side 3", "Plate.side 3 & Plate.side 4", "Plate.side 1 & Plate.side 4"]
"#;
    let want = |w: f64, h: f64| (w * h - 25. * (4. - PI) - 2. * PI * 1.7 * 1.7) * 10.;
    let text = format!("{PLATE}{more}");
    volume(&build(&text), want(60., 40.));
    volume(&build(&text.replace("60 mm", "90 mm")), want(90., 60.));
    // The edge of the top goes all the way round with the corners.
    let b = build(&format!("{text}\n[[step]]\nname = \"Rim\"\ndo = \"bevel\"\nby = \"1 mm\"\nedges = [\"Plate.side 1 & Plate.top\"]\n"));
    assert_eq!(b.wrong, []);
    let w = want(60., 40.) - b.volume.unwrap();
    // Half a square along 160 + 10π, a little less where it bends.
    let around = 2. * (50. + 30.) + 2. * PI * (5. - 1. / 3.);
    assert!((w - around / 2.).abs() < 1e-3, "{w} {}", around / 2.);
}

#[test]
fn heads_of_screws_and_threads() {
    let hole = |more: &str| build(&format!("{PLATE}\n[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = \"M4\"\nat = [[\"0\", \"0\"]]\n{more}\n"));
    volume(&hole(""), 24_000. - PI * 2.25f64.powi(2) * 10.);
    volume(&hole("fit = \"thread\"\ndepth = \"8 mm\""), 24_000. - PI * 1.65f64.powi(2) * 8.);
    volume(&hole("head = \"cap\""), 24_000. - PI * (2.25f64.powi(2) * 6. + 3.8f64.powi(2) * 4.));
    // A flat head: a cone of 45 degrees from 4.5 to the width of the hole, and the hole below it.
    let (r, h) = (4.5, 2.25);
    volume(&hole("head = \"flat\""), 24_000. - PI * (2.25f64.powi(2) * (10. - h) + h / 3. * (r * r + r * 2.25 + 2.25 * 2.25)));
}

#[test]
fn a_box_is_hollowed_out_and_cut_on_its_side() {
    let b = build(&format!("{PLATE}\n[[step]]\nname = \"Inside\"\ndo = \"hollow\"\nwall = \"2 mm\"\nopen = [\"Plate.top\"]\n"));
    volume(&b, 24_000. - 56. * 36. * 8.);
    let b = build(&format!("{PLATE}\n[[step]]\nname = \"Window\"\ndo = \"cut\"\non = \"Plate.side 2\"\nby = \"5 mm\"\nshape = [{{ slot = [\"20 mm\", \"4 mm\"] }}]\n"));
    volume(&b, 24_000. - 5. * (16. * 4. + PI * 4.));
    assert!(b.faces.contains(&"Window.end 1".to_string()) && b.faces.contains(&"Window.top".to_string()), "{:?}", b.faces);
}

#[test]
fn a_shaft_is_turned_and_its_step_rounded() {
    let shaft = r#"
name = "Shaft"
[[step]]
name = "Shaft"
do = "turn"
on = "front"
around = "y"
shape = [{ points = [["0", "0"], ["10", "0"], ["10", "20"], ["6", "20"], ["6", "50"], ["0", "50"]] }]
"#;
    volume(&build(shaft), PI * (100. * 20. + 36. * 30.));
    let b = build(&format!("{shaft}\n[[step]]\nname = \"Foot\"\ndo = \"round\"\nby = \"2 mm\"\nedges = [\"Shaft.side 3 & Shaft.side 4\"]\n"));
    assert_eq!(b.wrong, [], "{:?}", b.wires.iter().map(|w| &w.name).collect::<Vec<_>>());
    // The round adds (1 − π/4)·2² of area, with its middle a little outside of the thin part.
    let more = b.volume.unwrap() - PI * 3080.;
    assert!(more > 0.8584 * 2. * PI * 6. && more < 0.8584 * 2. * PI * 7., "{more}");
}

#[test]
fn repeated_and_mirrored() {
    let ring = format!("{}\n[[step]]\nname = \"Hole\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nshape = [{{ circle = \"4 mm\", at = [\"15 mm\", \"0\"] }}]\n[[step]]\nname = \"Six\"\ndo = \"repeat\"\nsteps = [\"Hole\"]\naround = \"z\"\ncount = 6\n", PLATE.replace("rect = [\"wide\", \"high\"]", "circle = \"wide\""));
    let b = build(&ring);
    volume(&b, PI * 10. * (900. - 6. * 4.));
    assert!(b.faces.iter().any(|f| f == "Hole.wall #6"), "{:?}", b.faces);
    let half = r#"
name = "Half"
[[step]]
name = "Bar"
do = "pull"
by = "5 mm"
shape = [{ rect = ["20 mm", "10 mm"], at = ["10 mm", "0"] }, { circle = "4 mm", at = ["14 mm", "0"], hole = true }]
[[step]]
name = "Other side"
do = "mirror"
across = "x"
"#;
    volume(&build(half), 2. * (200. - PI * 4.) * 5.);
}

const DRAWN: &str = include_str!("../../../apps/statics-ui/samples/sketched-plate.part");

#[test]
fn a_sketch_is_pulled_into_a_solid() {
    let area = |w: f64, h: f64, r: f64| w * h - PI * r * r;
    let b = build(DRAWN);
    volume(&b, area(60., 36., 8.) * 6.);
    let mut f = b.faces.clone();
    f.sort();
    assert_eq!(f, ["Plate.base", "Plate.bottom", "Plate.left", "Plate.opening", "Plate.right", "Plate.roof", "Plate.top"]);
    // A foot with four holes of 6.6 mm, and on its back a wall with a round end and an eye.
    let bracket = include_str!("../../../apps/statics-ui/samples/sketched-bracket.part");
    volume(&build(bracket), 8. * (area(80., 50., 2. * 3.3) + area(48., 60., 8.) + PI * 24. * 24. / 2.));
    // Another size in the list of values, and all follow. The faces keep their names.
    let c = build(&DRAWN.replace("wide = \"60 mm\"", "wide = \"95 mm\""));
    volume(&c, area(95., 36., 8.) * 6.);
    let mut g = c.faces.clone();
    g.sort();
    assert_eq!(f, g);
    // Drawn on a side of it, whose 0, 0 is its middle, and cut in.
    let c = build(&format!("{DRAWN}\n[[step]]\nname = \"Slit\"\ndo = \"cut\"\non = \"Plate.right\"\nby = \"10 mm\"\nsketch = \"\"\"\npoint a 5 -1\npoint b 5 1\npoint c -5 1\npoint d -5 -1\nline low d a\nline east a b\nline high b c\nline west c d\n\"\"\"\n"));
    volume(&c, area(60., 36., 8.) * 6. - 200.);
    // Turned around a line too.
    volume(&build("[[step]]\nname = \"Ring\"\ndo = \"turn\"\non = \"front\"\naround = \"y\"\nsketch = \"\"\"\npoint m 20 0\ncircle c m 4\nlevel origin m\ndistance origin m = 20\nradius c = 5\n\"\"\"\n"), 2. * PI * 20. * PI * 25.);
}

#[test]
fn a_sketch_that_is_no_area_or_contradicts_itself_makes_no_solid() {
    let why = |sketch: &str| {
        let b = build(&format!("[[step]]\nname = \"A\"\ndo = \"pull\"\nby = \"5 mm\"\nsketch = \"\"\"\n{sketch}\"\"\"\n"));
        assert_eq!(b.volume, None);
        b.wrong[0].1.clone()
    };
    let square = "point a 10 0\npoint b 10 10\npoint c 0 10\nline l origin a\nline k a b\nline j b c\n";
    assert_eq!(why(""), "Nothing is drawn yet.");
    assert_eq!(why(square), "The outline is open at c, origin.");
    assert_eq!(why(&format!("{square}point d 0 10\nline i d origin\n")), "The outline is open: c and d are at the same position but not constrained. Add coincident c d.");
    assert_eq!(why(&format!("{square}line i c origin\nline x origin b\n")), "3 lines meet at b. An outline goes on from each point once. Make the others construction lines.");
    let whole = format!("{square}line i c origin\npoint m 5 5\n");
    assert_eq!(why(&format!("{whole}circle o m 5\n")), "o and l cross or touch each other, so they do not bound one area.");
    assert_eq!(why(&format!("{whole}circle o m 4\ncircle q m 2\n")), "q lies in a hole of the same sketch. Draw it in a step of its own.");
    assert_eq!(why(&format!("{whole}distance l = 10\nradius l = 4\n").replace("\nradius l = 4", "\ndistance a c = 5\ndistance c origin = 10\nsquare l i")), "Conflicting constraints: distance a c = 5; distance c origin = 10; perpendicular l i. Remove or change one.");
    // Two that share an end and cross once more further on.
    assert_eq!(why("point a 20 0\npoint m 14 0\npoint b 14 -6\nline l origin a\narc r m a b\nline k b origin\n"), "l and r cross or touch each other, so they do not bound one area.");
    assert_eq!(why("point a 10 0\npoint b 0 10\npoint c 10 10\nline l origin c\nline k c a\nline j a b\nline i b origin\n"), "l and j cross or touch each other, so they do not bound one area.");
}

#[test]
fn a_wrong_step_says_why_and_the_others_go_on() {
    let b = build(&format!("{PLATE}\n[[step]]\nname = \"Corners\"\ndo = \"round\"\nby = \"30 mm\"\nedges = [\"Plate.top\", \"Plate.bottom\"]\n[[step]]\nname = \"Lost\"\ndo = \"bevel\"\nby = \"1 mm\"\nedges = [\"Gone.top & Plate.top\"]\n[[step]]\nname = \"Units\"\ndo = \"cut\"\non = \"Plate.top\"\nby = \"3 N\"\nshape = [{{ circle = \"4 mm\" }}]\n[[step]]\nname = \"Good\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nshape = [{{ circle = \"4 mm\" }}]\n"));
    assert_eq!(b.wrong.iter().map(|w| w.0).collect::<Vec<_>>(), [1, 2, 3], "{:?}", b.wrong);
    assert_eq!(b.wrong[1].1, "Edge not found: \"Gone.top & Plate.top\". An earlier step changed it.");
    assert_eq!(b.wrong[2].1, "Depth: This has to be a length, and \"3 N\" is a force.");
    assert!((b.volume.unwrap() - 24_000. + PI * 40.).abs() < 1e-3);
}

#[test]
fn a_change_at_the_end_does_not_make_the_beginning_again() {
    let mut d = Doc::read(&format!("{PLATE}\n[[step]]\nname = \"Cut\"\ndo = \"cut\"\non = \"Plate.top\"\nby = \"3 mm\"\nshape = [{{ circle = \"4 mm\" }}]\n")).unwrap();
    let (e, a) = Engine::default().build(d.clone(), false);
    if let Make::Pull { by, .. } = &mut d.steps[1].make {
        *by = "5 mm".into();
    }
    let (e, b) = e.build(d.clone(), false);
    assert!((a.volume.unwrap() - b.volume.unwrap() - PI * 4. * 2.).abs() < 1e-6);
    // A value changes every step that could use it.
    d.values[0].1 = "30 mm".into();
    let (_, c) = e.build(d, false);
    assert!((c.volume.unwrap() - (30. * 20. * 10. - PI * 4. * 5.)).abs() < 1e-6);
}

#[test]
fn a_file_with_a_mistake_says_where() {
    let bad = |t: &str| Doc::read(t).unwrap_err();
    assert_eq!(bad("[[step]]\nname = \"A\"\ndo = \"fly\""), "A: \"fly\" is not something a step can do. It is extrude, cut, revolve, revolved cut, sweep, swept cut, loft, lofted cut, holes, fillet, chamfer, shell, pattern or mirror.");
    assert_eq!(bad("[[step]]\nname = \"A\"\ndo = \"pull\""), "A: it has no shape.");
    assert!(bad("[[step]]\nname = \"A\"\ndo = \"round\"\nbay = 1").starts_with("A: \"bay\" is not known here."));
    assert!(bad("[[step]]\nname = \"A\"\ndo = \"round\"\n[[step]]\nname = \"A\"\ndo = \"round\"").starts_with("Two steps are called A."));
    assert!(bad("what = [").starts_with("The file could not be read:"));
}

#[test]
fn the_samples_of_statics_are_made_without_a_mistake() {
    for (text, grams) in [(include_str!("../../../apps/statics-ui/samples/motor-mount.part"), 18.0), (include_str!("../../../apps/statics-ui/samples/board-box.part"), 18.0), (include_str!("../../../apps/statics-ui/samples/belt-wheel.part"), 70.0)] {
        let b = build(text);
        assert_eq!(b.wrong, []);
        let v = b.volume.unwrap();
        let density = if text.contains("PETG") { 1.27 } else { 2.7 };
        println!("{} g", v / 1000. * density);
        assert!((v / 1000. * density - grams).abs() < grams * 0.5, "{} g", v / 1000. * density);
    }
}

fn one(step: &str) -> Built {
    build(&format!("name = \"One\"\n[[step]]\nname = \"It\"\n{step}\n"))
}

/// A tube of 20 mm outside and 16 mm inside: 36 pi mm2. Its path goes 40 mm up, turns with a radius of 15 mm and goes on to x 50. The two straight pieces have
/// 25 and 35 mm, and the round a quarter of a turn: 15 pi / 2 mm.
#[test]
fn a_sweep_has_its_area_times_the_length_of_its_path() {
    let tube = "do = \"sweep\"\npath = [[0, 0, \"40 mm\"], [\"50 mm\", 0, \"40 mm\"]]\nbend = \"15 mm\"\nshape = [{ circle = \"20 mm\" }, { circle = \"16 mm\", hole = true }]";
    let b = one(tube);
    volume(&b, 36. * PI * (60. + 7.5 * PI));
    let end = b.planes["It.end"];
    assert!((0..3).all(|k| (end.at[k] - [50., 0., 40.][k]).abs() < 1e-9 && (end.out[k] - [1., 0., 0.][k]).abs() < 1e-9), "{:?} {:?}", end.at, end.out);
    assert_eq!(b.planes["It.start"].out, [0., 0., -1.]);
    assert!(b.faces.contains(&"It.start".to_string()) && b.faces.contains(&"It.end".to_string()), "{:?}", b.faces);
    // Straight, it is an extrude.
    volume(&one("do = \"sweep\"\npath = [[0, 0, \"30 mm\"]]\nshape = [{ rect = [\"10 mm\", \"4 mm\"] }]"), 1200.);
}

#[test]
fn a_path_that_cannot_be_followed_says_why() {
    for (path, bend, why) in [
        ("[]", "", "The path has no point yet"),
        ("[[\"5 mm\", 0, \"30 mm\"]]", "", "at a right angle"),
        ("[[0, 0, \"30 mm\"], [\"30 mm\", 0, \"30 mm\"]]", "", "Enter a bend radius"),
        ("[[0, 0, \"30 mm\"], [\"30 mm\", 0, \"30 mm\"]]", "40 mm", "does not fit at path point 1"),
        ("[[0, 0, \"30 mm\"], [0, 0, \"10 mm\"]]", "2 mm", "turns back on itself"),
        ("[[0, 0, \"30 mm\"], [\"30 mm\", 0, \"30 mm\"]]", "4 mm", "is too small"),
    ] {
        let b = one(&format!("do = \"sweep\"\npath = {path}\nbend = \"{bend}\"\nshape = [{{ circle = \"10 mm\" }}]"));
        assert!(b.wrong.iter().any(|w| w.1.contains(why)), "{why}: {:?}", b.wrong);
    }
}

/// From a square of 30 mm to one of 10 mm, 30 mm apart: 30 / 3 x (900 + 100 + 300) = 13 000 mm3.
#[test]
fn a_loft_between_two_squares_is_a_cut_pyramid() {
    let squares = "by = \"30 mm\"\nshape = [{ rect = [\"30 mm\", \"30 mm\"] }, { rect = [\"10 mm\", \"10 mm\"] }]";
    let b = one(&format!("do = \"loft\"\n{squares}"));
    volume(&b, 13_000.);
    assert_eq!((b.planes["It.top"].at, b.planes["It.top"].out), ([0., 0., 30.], [0., 0., 1.]));
    let mut f = b.faces.clone();
    f.sort();
    assert_eq!(f, ["It.bottom", "It.side 1", "It.side 2", "It.side 3", "It.side 4", "It.top"]);
    let b = one("do = \"loft\"\nby = \"30 mm\"\nshape = [{ rect = [\"30 mm\", \"30 mm\"] }]");
    assert!(b.wrong[0].1.contains("It needs two shapes"), "{:?}", b.wrong);
    // As a cut into the top of a block of 40 x 40 x 40 mm.
    let b = build(&format!("name = \"Block\"\n[[step]]\nname = \"Block\"\ndo = \"extrude\"\nby = \"40 mm\"\nshape = [{{ rect = [\"40 mm\", \"40 mm\"] }}]\n[[step]]\nname = \"It\"\ndo = \"lofted cut\"\non = \"Block.top\"\n{squares}\n"));
    volume(&b, 64_000. - 13_000.);
}

/// A circle to a square has no short formula. It lies between the two, and its surface is closed.
#[test]
fn a_loft_from_a_square_to_a_circle_is_closed() {
    let b = one("do = \"loft\"\nby = \"60 mm\"\nshape = [{ rect = [\"60 mm\", \"60 mm\"] }, { circle = \"40 mm\" }]");
    assert_eq!((b.wrong.len(), b.look.loose, b.pieces), (0, 0, 1), "{:?}", b.wrong);
    assert!(b.volume.is_some_and(|v| v > PI * 400. * 60. && v < 3600. * 60.), "{:?}", b.volume);
}
