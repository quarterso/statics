//! How steps stand on faces, what a step really did, and what is said when it did nothing. The cases of a second designer,
//! with the sums that were done by hand.

use std::f64::consts::PI;

use quarter_model::{Built, Doc, Engine};

/// A part that is drawn with the rules of now.
fn build(text: &str) -> Built {
    raw(&format!("rules = 2\n{text}"))
}

fn raw(text: &str) -> Built {
    Engine::default().build(Doc::read(text).unwrap_or_else(|e| panic!("{e}\n{text}")), false).1
}

#[track_caller]
fn is(b: &Built, want: f64) {
    assert_eq!(b.wrong, []);
    let v = b.volume.unwrap();
    assert!((v - want).abs() < want * 1e-6, "{v} is not {want}; {:?}", b.notes);
}

fn said(b: &Built) -> String {
    b.notes.iter().map(|n| format!("{}: {}", n.0, n.1)).collect::<Vec<_>>().join(" | ")
}

/// A step that pulls or cuts shapes.
fn step(name: &str, what: &str, on: &str, more: &str, shape: &str) -> String {
    format!("[[step]]\nname = \"{name}\"\ndo = \"{what}\"\non = \"{on}\"\n{more}\nshape = [{shape}]\n")
}

const R: f64 = 20.;

/// A disc with the seat of a bearing in it.
fn seat() -> String {
    step("Block", "extrude", "ground", "by = 20", "{ circle = 40 }") + &step("Seat", "cut", "Block.top", "by = 7", "{ circle = 22 }")
}

#[test]
fn a_bore_on_the_floor_of_a_cut_goes_into_the_part() {
    let pocket = PI * (R * R * 20. - 121. * 7.);
    is(&build(&(seat() + &step("Bore", "cut", "Seat.top", "through = true", "{ circle = 14 }"))), pocket - PI * 49. * 13.);
    is(&build(&(seat() + &step("Bore", "cut", "Seat.top", "by = 5", "{ circle = 14 }"))), pocket - PI * 49. * 5.);
    is(&build(&(seat() + &step("Stud", "extrude", "Seat.top", "by = 5", "{ circle = 6 }"))), pocket + PI * 9. * 5.);
    // Off the middle, x and y are those of the sketch below, also for a cut that begins on the ground.
    for (seat, up) in [(seat(), 1.), (step("Block", "extrude", "ground", "by = 20", "{ circle = 40 }") + &step("Seat", "cut", "ground", "by = 7", "{ circle = 22 }"), -1.)] {
        let b = build(&(seat.clone() + &step("Bore", "cut", "Seat.top", "by = 5", "{ circle = 4, at = [3, 6] }")));
        is(&b, pocket - PI * 4. * 5.);
        let f = b.planes["Seat.top"];
        assert_eq!((f.x, f.y(), f.out), ([up, 0., 0.], [0., 1., 0.], [0., 0., up]));
        let h = build(&(seat + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Seat.top\"\nsize = 4\ndepth = 5\nat = [[3, 6]]\n"));
        is(&h, pocket - PI * 4. * 5.);
        assert_eq!(h.notes, []);
    }
    // The floor of a hole is a face too.
    let b = build(&(step("Block", "extrude", "ground", "by = 20", "{ circle = 40 }") + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Block.top\"\nsize = 10\ndepth = 8\nat = [[3, 6]]\n" + &step("Deeper", "cut", "H.end", "by = 4", "{ circle = 4, at = [1, 2] }")));
    is(&b, PI * (8000. - 200. - 16.));
}

#[test]
fn a_cut_to_both_sides_has_two_floors() {
    // From the middle of a block, 6 to each side, so both ends are faces that look at each other.
    let b = |on: &str, what: &str| build(&(step("Block", "extrude", "ground", "by = 40", "{ rect = [40, 40] }") + &step("Slot", "cut", "front", "by = 12\nboth = true", "{ rect = [10, 10], at = [0, 20] }") + &step("X", what, on, "by = 3", "{ circle = 4, at = [1, 22] }")));
    let hollow = 64000. - 1200.;
    for on in ["Slot.top", "Slot.bottom"] {
        is(&b(on, "cut"), hollow - PI * 4. * 3.);
        is(&b(on, "extrude"), hollow + PI * 4. * 3.);
    }
}

#[test]
fn flat_faces_of_a_revolve_can_be_drawn_on() {
    let shaft = "[[step]]\nname = \"Shaft\"\ndo = \"revolve\"\non = \"front\"\naround = \"y\"\nshape = [{ points = [[0, 0], [20, 0], [20, 10], [8, 10], [8, 30], [0, 30]] }]\n";
    // Each face has a name of its own. In files of before the end has that of the wall beside it, and is still found.
    let b = build(shaft);
    let mut names = b.faces.clone();
    names.sort();
    assert_eq!(names, ["Shaft.side 1", "Shaft.side 2", "Shaft.side 3", "Shaft.side 4", "Shaft.side 5"]);
    let rim = |edge: &str| build(&format!("{shaft}[[step]]\nname = \"Rim\"\ndo = \"chamfer\"\nby = 1\nedges = [\"{edge}\"]\n"));
    let (old, new) = (rim("Shaft.side 4 & Shaft.side 4"), rim("Shaft.side 4 & Shaft.side 5"));
    assert_eq!((&old.wrong, old.volume), (&vec![], new.volume));
    let v = PI * (4000. + 64. * 20.);
    // The end of the shaft, its shoulder, and its foot.
    for (on, z, up) in [("Shaft.side 5", 30., 1.), ("Shaft.side 3", 10., 1.), ("Shaft.side 1", 0., -1.)] {
        let b = build(shaft);
        let f = b.planes.get(on).unwrap_or_else(|| panic!("{on}: {:?}", b.planes.keys()));
        assert!((f.at[2] - z).abs() < 1e-9 && (f.out[2] - up).abs() < 1e-9 && (f.y()[1] - 1.).abs() < 1e-9, "{on} {f:?}");
        let at = if on == "Shaft.side 5" { "[3, 2]" } else { "[12, 5]" };
        is(&build(&(shaft.to_string() + &step("C", "cut", on, "by = 4", &format!("{{ circle = 4, at = {at} }}")))), v - PI * 16.);
        is(&build(&(shaft.to_string() + &step("C", "extrude", on, "by = 4", &format!("{{ circle = 4, at = {at} }}")))), v + PI * 16.);
    }
}

#[test]
fn a_through_cut_begins_on_its_plane() {
    let plate = |h: f64| step("Plate", "extrude", "ground", &format!("by = {h}"), "{ rect = [60, 40], at = [30, 20] }");
    // A roof of 3 mm stays.
    let b = build(&(plate(10.) + &step("S", "cut", "Plate.top", "through = true\nlift = -3", "{ circle = 10, at = [30, 20] }")));
    is(&b, 24000. - PI * 25. * 7.);
    // Beside a wall that stands on the face: what reaches under the wall is cut, and the wall is not.
    let wall = plate(6.) + &step("Wall", "extrude", "Plate.top", "by = 20", "{ rect = [10, 40], at = [5, 20] }");
    let whole = 60. * 40. * 6. + 10. * 40. * 20. - PI * 16. * 6.;
    let b = build(&(wall.clone() + &step("S", "cut", "Plate.top", "through = true", "{ circle = 8, at = [12, 20] }")));
    is(&b, whole);
    let b = build(&(wall.clone() + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = 8\nat = [[12, 20]]\n"));
    is(&b, whole);
    // A countersink for M3: 6.7 wide at the face, 45 degrees, down to the hole of 3.4.
    let cone = |r: f64, s: f64| PI * (r - s) / 3. * (r * r + r * s + s * s);
    let b = build(&(plate(10.) + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = \"M3\"\nhead = \"flat\"\nat = [[30, 20]]\n"));
    is(&b, 24000. - cone(3.35, 1.7) - PI * 1.7 * 1.7 * (10. - 1.65));
    let b = build(&(plate(10.) + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = \"M3\"\nhead = \"cap\"\nat = [[30, 20]]\n"));
    is(&b, 24000. - PI * (3.05 * 3.05 * 3. + 1.7 * 1.7 * 7.));
    // With a draft it is as wide as drawn on the plane where it was drawn, from a face and from the ground.
    let t = 10f64.to_radians().tan();
    let taper = |r: f64, h: f64| { let s = r - h * t; PI * h / 3. * (r * r + r * s + s * s) };
    let b = build(&(plate(10.) + &step("S", "cut", "Plate.top", "through = true\ndraft = 10", "{ circle = 10, at = [30, 20] }")));
    is(&b, 24000. - taper(5., 10.));
    let b = build(&(plate(10.) + &step("S", "cut", "ground", "through = true\ndraft = 10", "{ circle = 10, at = [30, 20] }")));
    is(&b, 24000. - taper(5., 10.));
    // Everything in one plane: the face, its cut, and a second one beside it that shares an edge.
    let b = build(&(plate(6.) + &step("A", "cut", "Plate.top", "through = true", "{ rect = [10, 10], at = [20, 20] }") + &step("B", "cut", "Plate.top", "through = true", "{ rect = [10, 10], at = [30, 20] }")));
    is(&b, 14400. - 1200.);
}

#[test]
fn the_plane_of_a_drafted_side_lies_on_it() {
    for draft in [2f64, 10., -2., -10.] {
        let t = draft.to_radians().tan();
        let side = |h: f64| 40. - 2. * h * t;
        let block = step("Bl", "extrude", "ground", &format!("by = 40\ndraft = {draft}"), "{ rect = [40, 40] }");
        let whole = 40. / 6. * (side(0.).powi(2) + 4. * side(20.).powi(2) + side(40.).powi(2));
        let b = build(&block);
        is(&b, whole);
        let f = b.planes["Bl.side 1"];
        let long = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        assert!((long(f.x) - 1.).abs() < 1e-12 && (long(f.y()) - 1.).abs() < 1e-12 && (f.at[1] + side(20.) / 2.).abs() < 1e-9 && (f.at[2] - 20.).abs() < 1e-9, "{draft}: {f:?}");
        is(&build(&(block.clone() + &step("P", "cut", "Bl.side 1", "by = 5", "{ rect = [10, 10], at = [1, 2] }"))), whole - 500.);
        is(&build(&(block.clone() + &step("P", "extrude", "Bl.side 1", "by = 5", "{ rect = [10, 10], at = [1, 2] }"))), whole + 500.);
    }
    // The side of a drafted pocket, with a pocket and a boss on it.
    let t = 5f64.to_radians().tan();
    let block = step("Bl", "extrude", "ground", "by = 40", "{ rect = [80, 80] }") + &step("H", "cut", "Bl.top", "by = 30\ndraft = 5", "{ rect = [40, 40] }");
    let side = |h: f64| 40. - 2. * h * t;
    let whole = 256000. - 30. / 6. * (side(0.).powi(2) + 4. * side(15.).powi(2) + side(30.).powi(2));
    is(&build(&(block.clone() + &step("P", "cut", "H.side 1", "by = 5", "{ rect = [10, 10] }"))), whole - 500.);
    is(&build(&(block + &step("P", "extrude", "H.side 1", "by = 5", "{ rect = [10, 10] }"))), whole + 500.);
}

#[test]
fn what_a_step_did_not_do_is_said() {
    let plate = step("Plate", "extrude", "ground", "by = 6", "{ rect = [40, 40], at = [20, 20] }");
    let b = build(&(plate.clone() + &step("H", "cut", "Plate.top", "through = true", "{ circle = 6, at = [50, 20] }")));
    assert_eq!(said(&b), "1: This cut removes no material.");
    // Three holes in one sketch, and one of them has lost its plate. The two that are there are not talked of.
    let three = |x: f64| format!("[[step]]\nname = \"H\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nsketch = \"\"\"\npoint a 10 10\npoint b 10 30\npoint c {x} 20\ncircle ha a 3\ncircle hb b 3\ncircle hc c 3\n\"\"\"\n");
    let b = build(&(plate.clone() + &three(30.)));
    is(&b, 9600. - 3. * PI * 54.);
    assert_eq!(said(&b), "");
    let b = build(&(plate.clone() + &three(60.)));
    is(&b, 9600. - 2. * PI * 54.);
    assert_eq!(said(&b), "1: hc removes no material.");
    // Away from the part.
    let block = step("Block", "extrude", "ground", "by = 20", "{ rect = [60, 40], at = [30, 20] }");
    let b = build(&(block.clone() + &step("H", "cut", "front", "by = 4", "{ circle = 6, at = [30, 10] }")));
    assert_eq!(said(&b), "1: This cut removes no material. The part is on the other side of the sketch plane.");
    // A boss inside the part, holes beside it, and a pattern that runs off its plate.
    let b = build(&(block.clone() + &step("Boss", "extrude", "ground", "by = 10", "{ circle = 6, at = [30, 20] }")));
    assert_eq!(said(&b), "1: This step adds no material. It is inside the part.");
    let b = build(&(block.clone() + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Block.top\"\nsize = 4\nat = [[10, 10], [80, 10], [20, 10]]\n"));
    assert_eq!(said(&b), "1: hole 2 removes no material.");
    let b = build(&(block.clone() + &step("H", "cut", "Block.top", "through = true", "{ circle = 4, at = [10, 20] }") + "[[step]]\nname = \"Row\"\ndo = \"pattern\"\nsteps = [\"H\"]\nalong = [30, 0, 0]\ncount = 5\n"));
    assert_eq!(said(&b), "2: Copies 3, 4, 5 of H remove no material.");
    // Mirrored onto itself.
    let b = build(&(step("Block", "extrude", "ground", "by = 20", "{ rect = [60, 40] }") + "[[step]]\nname = \"M\"\ndo = \"mirror\"\nacross = \"x\"\n"));
    assert_eq!(said(&b), "1: This step adds no material. The part is already symmetric.");
    // And a step that does what it should says nothing.
    let b = build(&(block + &step("H", "cut", "Block.top", "through = true", "{ circle = 4, at = [10, 20] }") + "[[step]]\nname = \"Row\"\ndo = \"pattern\"\nsteps = [\"H\"]\nalong = [10, 0, 0]\ncount = 5\n"));
    assert_eq!(said(&b), "");
    is(&b, 48000. - 5. * PI * 80.);
}

#[test]
fn a_part_of_before_that_comes_out_different_says_so() {
    let (old, now) = (raw, build);
    let bore = seat() + &step("Bore", "cut", "Seat.top", "by = 5", "{ circle = 14 }");
    assert_eq!(said(&old(&bore)), "2: This part was saved by an earlier version, and this step comes out different now: the floor of a cut now faces out of the part. Check it, and save the part to confirm.");
    assert_eq!(said(&now(&bore)), "");
    assert_eq!(old(&bore).volume, now(&bore).volume);
    let plate = step("Plate", "extrude", "ground", "by = 6", "{ rect = [60, 40], at = [30, 20] }") + &step("Wall", "extrude", "Plate.top", "by = 20", "{ rect = [10, 40], at = [5, 20] }");
    let cut = |x: i32| plate.clone() + &step("S", "cut", "Plate.top", "through = true", &format!("{{ circle = 8, at = [{x}, 20] }}"));
    let holes = plate.clone() + "[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"Plate.top\"\nsize = 8\nat = [[12, 20]]\n";
    for text in [cut(12), holes] {
        assert!(said(&old(&text)).contains("this cut no longer begins 1 mm in front of its plane"), "{}", said(&old(&text)));
        assert_eq!(said(&now(&text)), "");
    }
    let leans = plate.clone() + &step("S", "cut", "Plate.top", "through = true\ndraft = 5", "{ circle = 8, at = [40, 20] }");
    assert!(said(&old(&leans)).contains("it is now as wide as drawn on its own plane"));
    // Far from the wall nothing is different, so nothing is said.
    assert_eq!(said(&old(&cut(40))), "");
    let side = step("Bl", "extrude", "ground", "by = 40\ndraft = 2", "{ rect = [40, 40] }") + &step("P", "cut", "Bl.side 1", "by = 5", "{ rect = [10, 10] }");
    assert!(said(&old(&side)).contains("the plane of a drafted side now lies on that side"));
    assert!(Doc::read("rules = 3\n").unwrap_err().contains("newer version"));
    let d = Doc::read("name = \"P\"\nrules = 2\n").unwrap();
    assert_eq!(d.write(), "name = \"P\"\nrules = 2\n");
}

#[test]
fn the_size_is_that_of_the_solid() {
    let size = |text: &str| { let b = build(text); let (lo, hi, exact) = b.sides.unwrap(); (([0, 1, 2].map(|k| hi[k] - lo[k])), exact) };
    let near = |got: ([f64; 3], bool), want: [f64; 3]| assert!(got.1 && (0..3).all(|k| (got.0[k] - want[k]).abs() < 1e-9), "{got:?} is not {want:?}");
    // A hinge: a barrel of radius 5 round 0, 5, and a leaf that begins in it. Its outermost points are no corners.
    let hinge = "[[step]]\nname = \"B\"\ndo = \"extrude\"\non = \"front\"\nby = 60\nshape = [{ circle = 10, at = [0, 5] }, { rect = [40, 3], at = [20, 1.5] }]\n";
    near(size(hinge), [45., 60., 10.]);
    // A disc that stands askew, a cone, and a ring and a ball by a fillet and a revolve.
    near(size(&step("D", "extrude", "ground", "by = 7", "{ circle = 33.3, at = [1, 2] }")), [33.3, 33.3, 7.]);
    near(size("[[step]]\nname = \"C\"\ndo = \"revolve\"\non = \"front\"\naround = \"y\"\nshape = [{ points = [[0, 0], [13, 0], [5, 9], [0, 9]] }]\n"), [26., 26., 9.]);
    near(size("[[step]]\nname = \"R\"\ndo = \"revolve\"\non = \"front\"\naround = \"y\"\nshape = [{ circle = 4, at = [10, 0] }]\n"), [24., 24., 4.]);
    near(size("[[step]]\nname = \"O\"\ndo = \"revolve\"\non = \"front\"\naround = \"y\"\nsketch = \"\"\"\npoint a 0 -6\npoint b 0 6\narc s origin a b\nline l b a\nradius s = 6\nvertical l\n\"\"\"\n"), [12., 12., 12.]);
}

#[test]
fn what_the_solver_says_reaches_the_part() {
    // b is drawn above the base, and its constraint puts it below.
    let part = |b: i32| format!("[[step]]\nname = \"P\"\ndo = \"extrude\"\nby = \"5 mm\"\nsketch = \"\"\"\npoint x 40 0\npoint a 30 10\npoint b 30 {b}\nline base origin x\nline l x b\nline r b origin\nhorizontal base\ndistance base = 40\nhorizontal distance origin a = 30\nvertical distance origin a = 10\nsymmetric a b base\n\"\"\"\n");
    let b = build(&part(3));
    is(&b, 40. * 10. / 2. * 5.);
    assert!(said(&b).contains("The corner at b now bends the other way."), "{}", said(&b));
    let b = build(&part(-10));
    is(&b, 1000.);
    assert_eq!(said(&b), "");
}

/// Holes for a screw, at some places.
fn screws(on: &str, size: &str, head: &str, at: &str) -> String {
    format!("[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"{on}\"\nsize = \"{size}\"\nhead = \"{head}\"\nat = [{at}]\n")
}

#[test]
fn a_counterbore_in_the_air_is_told() {
    let block = step("B", "extrude", "ground", "by = 20", "{ rect = [60, 40] }");
    let pocket = |deep: f64| block.clone() + &step("P", "cut", "B.top", &format!("by = {deep}"), "{ rect = [30, 30] }");
    let b = build(&(pocket(10.) + &screws("B.top", "M5", "cap", "[0, 0]")));
    is(&b, 48000. - 9000. - PI * 2.75 * 2.75 * 10.);
    assert_eq!(said(&b), "2: The counterbore removes no material. Place the step on the floor of the pocket.");
    // Only the one that lies in the pocket, and a hole that cuts nothing at all is told once.
    let b = build(&(pocket(10.) + &screws("B.top", "M5", "cap", "[0, 0], [22, 0], [90, 0]")));
    assert_eq!(said(&b), "2: The counterbore of hole 1 removes no material. Place the step on the floor of the pocket. | 2: hole 3 removes no material.");
    // The tip of a countersink still reaches the part here, but only where the hole is anyway.
    let b = build(&(pocket(2.) + &screws("B.top", "M3", "flat", "[0, 0]")));
    assert_eq!(said(&b), "2: The countersink removes no material. Place the step on the floor of the pocket.");
    assert_eq!(said(&build(&(pocket(10.) + &screws("P.top", "M5", "cap", "[0, 0]")))), "");
    assert_eq!(said(&build(&(block.clone() + &screws("B.top", "M3", "flat", "[0, 0]")))), "");
    // A counterbore over a hole that is there already does its work, though its bore has none.
    let b = build(&(block.clone() + &step("O", "cut", "B.top", "through = true", "{ circle = 5.5 }") + &screws("B.top", "M5", "cap", "[0, 0]")));
    assert_eq!(said(&b), "");
    // A copy that comes to lie in the pocket has lost its counterbore too.
    let row = "[[step]]\nname = \"Row\"\ndo = \"pattern\"\nsteps = [\"H\"]\nalong = [22, 0, 0]\ncount = 2\n";
    assert_eq!(said(&build(&(pocket(10.) + &screws("B.top", "M5", "cap", "[-22, 0]") + row))), "3: In H, the counterbore of copy 2 remove no material.".replace("remove", "removes"));
}

#[test]
fn a_closed_cavity_is_told_and_marked() {
    let block = step("B", "extrude", "ground", "by = 20", "{ circle = 60 }");
    let inside = block.clone() + &step("C", "cut", "B.top", "by = 5\nlift = -3", "{ circle = 10 }");
    let b = build(&inside);
    is(&b, PI * (18000. - 125.));
    assert_eq!((b.pieces, said(&b).as_str()), (1, "1: There is a closed cavity inside the part since this step."));
    let marked = |b: &Built| quarter_solid::each_hole(&b.look).iter().map(|h| (h.across.round() as i32, b.closed(h))).collect::<Vec<_>>();
    assert_eq!(marked(&b), [(10, true)]);
    // A hole beside it is open, and one that reaches into it opens it.
    let b = build(&(inside.clone() + &step("D", "cut", "B.top", "through = true", "{ circle = 4, at = [20, 0] }")));
    let mut all = marked(&b);
    all.sort();
    assert_eq!(all, [(4, false), (10, true)]);
    let b = build(&(inside + &step("D", "cut", "B.top", "by = 5", "{ circle = 4 }")));
    assert_eq!(said(&b), "");
    assert!(marked(&b).iter().all(|h| !h.1));
    // A shell without an open face is closed because somebody wants it so.
    assert_eq!(said(&build(&(block + "[[step]]\nname = \"S\"\ndo = \"shell\"\nwall = 2\nopen = []\n"))), "");
}

#[test]
fn a_wall_that_cannot_be_made_is_told() {
    let block = step("B", "extrude", "ground", "by = 20", "{ rect = [60, 40] }");
    let hole = |x: f64| block.clone() + &step("H", "cut", "B.top", "through = true", &format!("{{ circle = 10, at = [{x}, 0] }}"));
    for x in [25., 24.9999, 24.991] {
        let b = build(&hole(x));
        is(&b, 48000. - PI * 500.);
        assert!(said(&b).starts_with("1: The wall between ") && said(&b).ends_with(" is thinner than 0.01 mm."), "{x}: {}", said(&b));
        assert!(said(&b).contains("B.side") && said(&b).contains("H."), "{}", said(&b));
    }
    // 0.02 mm is thin as well, but we promise no more than we say. And a hole that breaks out of the side has no wall there.
    for x in [24.98, 20., 25.01, 27.] {
        assert_eq!(said(&build(&hole(x))), "", "{x}");
    }
    let two = |dist: f64| build(&(block.clone() + &step("H", "cut", "B.top", "through = true", "{ circle = 10 }") + &step("G", "cut", "B.top", "by = 9", &format!("{{ circle = 6, at = [{dist}, 0] }}"))));
    assert_eq!((said(&two(8.005)).is_empty(), said(&two(8.02)).is_empty(), said(&two(7.)).is_empty()), (false, true, true));
    // The floor of a blind hole, and a bore that is a little off the middle of its round.
    assert_eq!(said(&build(&(block.clone() + &step("H", "cut", "B.top", "by = 19.995", "{ circle = 10 }")))).matches("thinner").count(), 1);
    let tube = |off: f64| said(&build(&(step("R", "extrude", "ground", "by = 9", "{ circle = 20 }") + &step("H", "cut", "R.top", "through = true", &format!("{{ circle = 12, at = [{off}, 0] }}")))));
    assert_eq!((tube(3.995).is_empty(), tube(3.).is_empty(), tube(0.).is_empty()), (false, true, true));
    // Round ends that run into flat sides meet as they are meant to.
    assert_eq!(said(&build(&(block + &step("S", "cut", "B.top", "by = 5", "{ slot = [30, 10], corner = 0 }").replace(", corner = 0", "")))), "");
}

#[test]
fn old_parts_tell_the_rest_too() {
    let pocket = step("Block", "extrude", "ground", "by = 20", "{ rect = [60, 40] }") + &step("Seat", "cut", "Block.top", "by = 8", "{ rect = [40, 30] }");
    let dome = pocket + "[[step]]\nname = \"Dome\"\ndo = \"revolve\"\non = \"Seat.top\"\naround = \"y\"\nshape = [{ points = [[0, 2], [4, 2], [4, 12], [0, 12]] }]\n";
    assert!(said(&raw(&dome)).contains("2: This part was saved by an earlier version"), "{}", said(&raw(&dome)));
    let slot = step("Block", "extrude", "ground", "by = 20", "{ rect = [60, 40] }") + &step("Slot", "cut", "front", "by = 10\nboth = true", "{ rect = [20, 10], at = [0, 15] }") + &step("Dr", "cut", "Slot.bottom", "by = 5", "{ circle = 4, at = [5, 15] }");
    assert!(said(&raw(&slot)).contains("2: This part was saved by an earlier version"), "{}", said(&raw(&slot)));
    let shaft = |edge: &str| format!("[[step]]\nname = \"Shaft\"\ndo = \"revolve\"\non = \"front\"\naround = \"x\"\nshape = [{{ points = [[0, 0], [0, 10], [40, 10], [40, 0]] }}]\n{}[[step]]\nname = \"C\"\ndo = \"chamfer\"\nby = 1\nedges = [\"{edge}\"]\n", step("Bore", "cut", "right", "through = true", "{ circle = 8 }"));
    let names: Vec<String> = ["Shaft.side 1", "Shaft.side 2", "Shaft.side 3"].into_iter().filter(|n| said(&raw(&shaft(n))).contains("2: This part was saved by an earlier version")).map(String::from).collect();
    assert_eq!(names, ["Shaft.side 2"], "the wall, whose name the ends had");
    for text in [dome, slot, shaft("Shaft.side 2")] {
        assert_eq!((said(&build(&text)).as_str(), build(&text).volume), ("", raw(&text).volume));
    }
}
