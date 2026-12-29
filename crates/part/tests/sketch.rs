//! Sketches whose answer is known beforehand, and sketches that have none.

use quarter_part::pen::{Caught, Tool, catch, draw, drawn, offers};
use quarter_part::sketch::{Rule, Sketch, run};
use quarter_part::solve::{Solved, Wrong, solve};
use quarter_part::{Doc, length, plain, worked};

fn try_it(text: &str) -> Result<Solved, Wrong> {
    let s = Sketch::read(text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Sketch::read(&s.write()).unwrap(), s);
    let w = worked(&[]);
    solve(&s, &|t| length(t, &w), &|t| plain(t, &w))
}

#[track_caller]
fn good(text: &str) -> Solved {
    try_it(text).unwrap_or_else(|w| panic!("{}", w.why))
}

#[track_caller]
fn bad(text: &str) -> String {
    match try_it(text) { Ok(s) => panic!("it was solved: {s:?}"), Err(w) => w.why }
}

fn far(s: &Solved, a: &str, b: &str) -> f64 {
    (s.points[a][0] - s.points[b][0]).hypot(s.points[a][1] - s.points[b][1])
}

#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9, "{a} is not {b}, but off by {:e}", (a - b).abs());
}

/// Four lines, drawn badly.
const BOX: &str = "point b 41 1\npoint c 39 28\npoint d 1 31\nline l1 origin b\nline l2 b c\nline l3 c d\nline l4 d origin\nlevel l1\nupright l2\nlevel l3\nupright l4\n";

#[test]
fn a_rectangle_has_two_sizes() {
    let s = good(BOX);
    assert_eq!((s.free, s.loose.join(" ")), (2, "b c d".into()));
    let s = good(&format!("{BOX}distance l1 = 40 mm\n"));
    assert_eq!((s.free, s.loose.join(" ")), (1, "c d".into()));
    let s = good(&format!("{BOX}distance l1 = 40 mm\ndistance b c = 1.2 in\n"));
    assert_eq!((s.free, s.loose.len(), s.extra.len()), (0, 0, 0));
    near(s.points["c"][0], 40.);
    near(s.points["c"][1], 30.48);
    near(s.points["d"][0], 0.);
    // A third size that agrees says nothing new. One that does not contradicts by name.
    assert_eq!(good(&format!("{BOX}distance l1 = 40 mm\ndistance l3 = 40 mm\n")).extra, ["distance l3"]);
    assert_eq!(bad(&format!("{BOX}distance l1 = 40 mm\ndistance l3 = 41 mm\n")), "Conflicting constraints: vertical l2; horizontal l3; vertical l4; distance l1 = 40 mm; distance l3 = 41 mm. Remove or change one.");
}

#[test]
fn a_regular_hexagon_from_equal_sides_and_angles() {
    let mut t = String::from("circle round origin 11\n");
    for (i, (x, y)) in [(12, 1), (5, 8), (-6, 9), (-10, 1), (-4, -8), (7, -10)].iter().enumerate() {
        t += &format!("point p{i} {x} {y}\non p{i} round\n");
    }
    (0..6).for_each(|i| t += &format!("line l{i} p{i} p{}\n", (i + 1) % 6));
    (1..6).for_each(|i| t += &format!("equal l0 l{i}\n"));
    t += "level origin p0\ndistance l0 = 10 mm\n";
    let s = good(&t);
    assert_eq!(s.free, 0, "{:?}", s.loose);
    for i in 0..6 {
        let a = i as f64 * std::f64::consts::PI / 3.;
        near(s.points[&format!("p{i}")][0], 10. * a.cos());
        near(s.points[&format!("p{i}")][1], 10. * a.sin());
    }
    near(s.radius["round"], 10.);
    // Without the circle: equal sides, and one angle after the other.
    let t: String = t.lines().filter(|l| !l.contains("round") && !l.contains("origin")).map(|l| format!("{l}\n")).collect();
    let s = good(&format!("{t}same p3 origin\nlevel p3 p0\nangle l0 l1 = 120\nangle l1 l2 = 120\nangle l2 l3 = 120\n"));
    assert_eq!(s.free, 0, "{:?}", s.loose);
    near(s.points["p0"][0], 20.);
    near(far(&s, "p1", "p4"), 20.);
}

#[test]
fn three_circles_that_touch() {
    let s = good("circle a origin 4\npoint q 11 1\ncircle b q 5\npoint r 4 9\ncircle c r 3\ntouch a b\ntouch b c\ntouch c a\nlevel origin q\nradius a = 5 mm\nradius b = 6 mm\nradius c = 4 mm\n");
    assert_eq!(s.free, 0);
    near(far(&s, "origin", "q"), 11.);
    near(far(&s, "q", "r"), 10.);
    near(far(&s, "origin", "r"), 9.);
    // The law of cosines: 10² = 11² + 9² − 2·11·9·cos.
    near(s.points["r"][0], (121. + 81. - 100.) / 22.);
    // One in another.
    let s = good("circle a origin 10\npoint q 6 0\ncircle b q 3\ntouch a b\nlevel origin q\nradius a = 12 mm\nradius b = 3 mm\n");
    near(s.points["q"][0], 9.);
}

#[test]
fn a_four_bar_link() {
    // Ground 100, crank 30, coupler 90, rocker 70. The joint is where two circles cross, worked out here by itself.
    let link = |angle: f64| format!("point d 100 0\npoint a 20 25\npoint b 85 70\nhelp line ground origin d\nline crank origin a\nline coupler a b\nline rocker d b\nlevel ground\ndistance ground = 100 mm\ndistance crank = 30 mm\ndistance coupler = 90 mm\ndistance rocker = 70 mm\nangle ground crank = {angle}\n");
    for angle in [60f64, 10., 100., 150.] {
        let s = good(&link(angle));
        assert_eq!((s.free, s.extra.len()), (0, 0));
        let a = [30. * angle.to_radians().cos(), 30. * angle.to_radians().sin()];
        let (dx, dy) = (100. - a[0], -a[1]);
        let f = dx.hypot(dy);
        let k = (f * f + 90. * 90. - 70. * 70.) / (2. * f);
        let h = (90f64 * 90. - k * k).sqrt();
        near(s.points["b"][0], a[0] + (dx * k - dy * h) / f);
        near(s.points["b"][1], a[1] + (dy * k + dx * h) / f);
    }
}

#[test]
fn arcs_slots_and_mirrors() {
    // Without the last rule its ends may differ in size, so one is still free.
    let slot = "point m1 -9 1\npoint m2 11 -1\npoint a -10 -5\npoint b 10 -4\npoint c 11 5\npoint d -9 4\nline low a b\narc right m2 b c\nline high c d\narc left m1 d a\ntouch low right\ntouch right high\ntouch high left\ntouch left low\nhelp line axis m1 m2\nlevel axis\nmiddle origin axis\ndistance axis = 20 mm\nradius right = 5 mm\n";
    assert_eq!(good(slot).free, 1);
    let s = good(&format!("{slot}equal left right\n"));
    assert_eq!(s.free, 0, "{:?}", s.loose);
    near(s.points["c"][0], 10.);
    near(s.points["c"][1], 5.);
    near(s.points["a"][0], -10.);
    near(s.points["a"][1], -5.);
    near(s.radius["left"], 5.);
    let s = good("point a 3 4\npoint b -2 5\npoint n 0 9\nhelp line axis origin n\nupright axis\nmirror a b axis\ndistance a b = 8 mm\ndistance a origin = 5 mm\n");
    near(s.points["a"][0], 4.);
    near(s.points["b"][0], -4.);
    near(s.points["b"][1], 3.);
    // Square to each other, parallel, and a point beside a line.
    let s = good("point a 10 1\npoint b 9 8\npoint c 2 9\nline l origin a\nline k a b\nline j b c\nlevel l\ndistance l = 10 mm\nsquare l k\nparallel l j\ndistance c l = 7 mm\n");
    near(s.points["b"][0], 10.);
    near(s.points["b"][1], 7.);
    assert_eq!((s.free, s.loose.join(" ")), (1, "c".into()));
}

#[test]
fn what_cannot_be_is_said_by_name() {
    let tri = "point a 10 0\npoint b 5 5\nline l origin a\nline k a b\nline j b origin\n";
    for (more, want) in [
        ("distance l = 10 mm\ndistance k = 3 mm\ndistance j = 4 mm\n", "Conflicting constraints: distance l = 10 mm; distance k = 3 mm; distance j = 4 mm. Remove or change one."),
        ("level l\nupright l\n", "Conflicting constraints: horizontal l; vertical l. Remove or change one."),
        ("level l\nequal k j\nsquare l k\n", "Conflicting constraints: equal k j; perpendicular l k. Remove or change one."),
        ("parallel l k\nangle l k = 30\nlevel l\n", "Conflicting constraints: parallel l k; angle l k = 30. Remove or change one."),
        ("same a b\n", "Cannot be satisfied: coincident a b."),
        ("distance l = 0 mm\n", "distance l must be greater than 0."),
        ("distance l = -4 mm\n", "distance l must be greater than 0."),
        ("distance l = wide\n", "distance l: There is no value called wide."),
        ("angle l k = 180\n", "angle l k must be between 0 and 180 degrees. Use parallel for parallel lines."),
        ("angle l k = 60\nangle k j = 60\nangle l j = 61\n", "Conflicting constraints: angle l k = 60; angle k j = 60; angle l j = 61. Remove or change one."),
    ] {
        assert_eq!(bad(&format!("{tri}{more}")), want);
    }
    assert_eq!(bad("circle a origin 4\npoint q 11 1\ncircle b q 5\ntouch a b\nradius a = 4 mm\nradius b = 5 mm\ndistance origin q = 12 mm\n"), "Conflicting constraints: tangent a b; radius a = 4 mm; radius b = 5 mm; distance origin q = 12 mm. Remove or change one.");
    // No contradiction, but there is no way from a line that lies to one that stands without it being gone in between.
    assert_eq!(bad(&format!("{tri}upright l\n")), "No solution found from the current position: vertical l. Move the points closer to the intended shape.");
    assert_eq!(good(&format!("{tri}angle l k = 60\nangle k j = 60\nangle l j = 60\n")).extra, ["angle l j"]);
}

#[test]
fn a_text_with_a_mistake_says_which() {
    let bad = |t: &str| Sketch::read(t).unwrap_err();
    assert_eq!(bad("line l a b"), "l: there is no a.");
    assert_eq!(bad("point a 0 0\npoint a 1 1"), "Two things are called a.");
    assert_eq!(bad("point top 0 0"), "\"top\" cannot be a name in a sketch. Take letters, digits and _, and none of origin, top, bottom, start, end.");
    assert_eq!(bad("point a nan 0"), "\"nan\" is not a number of millimetres that fits here.");
    assert_eq!(bad("point a 1 1\nline l a origin\nlevel l\nlevel l"), "\"horizontal l\" is there twice.");
    assert_eq!(bad("point a 1 1\ndistance a origin = 3\ndistance origin a = 4"), "\"distance origin a\" is there twice.");
    assert_eq!(bad("point a 1 1\nline l a origin\nradius l = 4 mm"), "\"radius l\" does not fit: radius goes with a circle or arc.");
    assert_eq!(bad("point a 1 1\nline l a origin\ndistance l"), "\"distance l\" needs a dimension, such as = 10 mm.");
    assert_eq!(bad("point a 1 1\nline l a a"), "l: a is named twice.");
    assert!(bad("spline s a b").starts_with("\"spline s a b\" is not a line that a sketch knows."));
    assert_eq!(bad("circle c origin 0"), "The radius of c has to be a number above 0.");
}

fn part(sketch: &str) -> Doc {
    Doc::read(&format!("name = \"P\"\n\n[values]\nwide = \"40 mm\"\n\n[[step]]\nname = \"Plate\"\ndo = \"pull\"\nby = \"5 mm\"\nsketch = '''\n{sketch}'''\n")).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn every_command_can_be_taken_back_to_the_same_text() {
    let mut d = part(BOX);
    let first = d.write();
    let (mut past, mut no) = (vec![], vec![]);
    for c in ["set distance l1 = 3", "add distance l1 = wide", "add point m 20 15", "add circle hole m 4", "add radius hole = wide / 10", "move c 50 44", "move m 9 9", "set distance l1 = 55 mm", "help l3", "help hole", "edge l3", "delete l2", "add point b 55 0", "add line l2 b c", "delete distance b origin", "delete hole", "insert 1 point z 1 2", "delete l1", "add level l1"] {
        let was = d.write();
        match run(&d, "Plate", &[c.to_string()]) {
            Ok(s) => {
                past.push((was, s.back));
                d = s.doc;
                assert_eq!(Doc::read(&d.write()).unwrap(), d, "{c}");
            }
            Err(_) => no.push(c),
        }
    }
    assert_eq!(no, ["set distance l1 = 3", "add point b 55 0", "delete distance b origin", "add level l1"]);
    for (was, back) in past.into_iter().rev() {
        d = run(&d, "Plate", &back).unwrap_or_else(|e| panic!("{e}")).doc;
        assert_eq!(d.write(), was);
    }
    assert_eq!(d.write(), first);
}

#[test]
fn a_dragged_point_takes_the_rest_along() {
    let d = part(&format!("{BOX}distance l1 = wide\n"));
    let s = run(&d, "Plate", &["move c 90 44".into()]).unwrap();
    let at = s.state.unwrap().points;
    // Its width is held, its height is free.
    near(at["c"][0], 40.);
    assert!((at["c"][1] - 44.).abs() < 0.01 && (at["d"][1] - 44.).abs() < 0.01, "{at:?}");
    // All or nothing.
    assert_eq!(run(&d, "Plate", &["delete l1".into(), "add level l1".into()]).err().unwrap(), "add level l1: horizontal l1: there is no l1.");
}

/// As a person does it: one press after another, each catching what it can.
fn press(d: &Doc, tool: Tool, at: &[[f64; 2]], typed: &str) -> Doc {
    let s = d.steps[0].make.sketch().unwrap();
    let now = drawn(s);
    let mut c: Vec<Caught> = vec![];
    for p in at {
        let n = catch(s, &now, c.last(), *p, 1.);
        c.push(n);
    }
    let typed: Vec<String> = typed.split(',').map(String::from).collect();
    let done = run(d, "Plate", &draw(s, tool, &c, &typed)).unwrap_or_else(|e| panic!("{e}"));
    done.state.unwrap_or_else(|w| panic!("{}", w.why));
    done.doc
}

#[test]
fn lines_and_circles_with_the_pointer() {
    let mut d = part("");
    // Nearly level, nearly upright, and closed again where it began.
    for (a, b, typed) in [([0.2, -0.3], [39., 0.8], "wide"), ([40.1, 0.1], [40.6, 24.], ""), ([40.1, 24.2], [-0.4, 24.1], ""), ([0.1, 24.], [0.3, 0.1], "")] {
        d = press(&d, Tool::Line, &[a, b], typed);
    }
    d = press(&d, Tool::Circle, &[[20., 12.], [25., 12.]], "4 mm");
    let text = d.steps[0].make.sketch().unwrap().write();
    assert_eq!(text, "point p1 40 0\nline line1 origin p1\nhorizontal line1\ndistance line1 = wide\npoint p2 40 24\nline line2 p1 p2\nvertical line2\npoint p3 0 24\nline line3 p2 p3\nhorizontal line3\nline line4 p3 origin\nvertical line4\npoint p4 20 12\ncircle circle1 p4 4\nradius circle1 = 4 mm\nhole circle1\n");
    let s = good(&text.replace("wide", "40 mm"));
    assert_eq!((s.free, s.loose.join(" ")), (3, "p2 p3 p4".into()));
}

#[test]
fn the_other_shapes_with_the_pointer() {
    let count = |d: &Doc| good(&d.steps[0].make.sketch().unwrap().write()).free;
    let d = press(&part(""), Tool::Rectangle, &[[5., 5.], [45., 35.]], "40 mm,30 mm");
    assert_eq!(count(&d), 2);
    // A slot: two middles and one radius, less the rule that it lies level.
    let d = press(&part(""), Tool::Slot, &[[5., 5.], [30., 5.4], [20., 9.]], "");
    assert_eq!(count(&d), 4);
    let d = press(&part(""), Tool::Arc, &[[5., 5.], [30., 5.4], [20., 19.]], "");
    assert_eq!(count(&d), 5);
    let s = d.steps[0].make.sketch().unwrap();
    // It goes over the top, so the left way round it begins at the right.
    assert!(s.write().contains("arc arc1 p3 p2 p1"), "{}", s.write());
}

#[test]
fn the_pointer_says_what_it_catches() {
    let s = Sketch::read("point a 40 0\npoint b 40 30\nline l a b\ncircle c b 10\n").unwrap();
    let at = drawn(&s);
    let says = |from: Option<[f64; 2]>, p: [f64; 2]| catch(&s, &at, from.map(|at| Caught { at, ..Caught::default() }).as_ref(), p, 1.).says();
    assert_eq!(says(None, [0.3, 0.2]), "at 0, 0");
    assert_eq!(says(None, [39.5, 0.2]), "same point as a");
    assert_eq!(says(None, [39.6, 8.]), "on l");
    assert_eq!(says(None, [39.6, 15.3]), "midpoint of l");
    assert_eq!(says(None, [30.2, 30.1]), "on c");
    assert_eq!(says(Some([0., 8.]), [39.6, 8.1]), "on l, horizontal");
    assert_eq!(says(Some([10., 8.]), [10.3, 20.]), "vertical");
    assert_eq!(says(Some([10., 8.]), [20., 20.]), "");
    let words = |p: &[&str]| offers(&s, &at, &p.iter().map(|x| x.to_string()).collect::<Vec<_>>()).into_iter().map(|o| o.1).collect::<Vec<_>>();
    assert_eq!(words(&["l"]), ["add horizontal l", "add vertical l", "add distance l = 30 mm"]);
    assert_eq!(words(&["l", "a"]), ["add coincident a l", "add midpoint a l"]);
    assert_eq!(words(&["c"]), ["add radius c = 10 mm"]);
    assert_eq!(catch(&s, &at, None, [39.6, 15.3], 1.).on, Some((Rule::Middle, "l".into())));
}

#[test]
fn parts_without_a_sketch_are_written_as_they_were() {
    for old in ["motor-mount", "board-box", "belt-wheel"] {
        let text = std::fs::read_to_string(format!("{}/../../apps/statics-ui/samples/{old}.part", env!("CARGO_MANIFEST_DIR"))).unwrap().replace("\r\n", "\n");
        let d = Doc::read(&text).unwrap();
        assert!(d.steps.iter().all(|s| s.make.sketch().is_none()));
        // Files with the words of before are the same part.
        let before = [("extrude", "pull"), ("revolve", "turn"), ("fillet", "round"), ("chamfer", "bevel"), ("shell", "hollow"), ("pattern", "repeat")].iter().fold(text.clone(), |t, (n, o)| t.replace(&format!("do = \"{n}\""), &format!("do = \"{o}\"")));
        assert!(before != text && Doc::read(&before).unwrap() == d, "{old}");
        // The box was written by hand, with each of its shapes on one line. What Statics wrote itself stays to the letter.
        let own = if old == "board-box" { text.replace("shape = [{ circle", "shape = [\n    { circle").replace(" }, { circle", " },\n    { circle").replace("hole = true }]", "hole = true },\n]") } else { text };
        assert_eq!(d.write(), own, "{old}");
    }
    // With a sketch it is written as it stands too, and a change of one size is a change of one line.
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/statics-ui/samples/sketched-plate.part")).unwrap().replace("\r\n", "\n");
    let d = Doc::read(&text).unwrap();
    assert_eq!(d.write(), text);
    let next = run(&d, "Plate", &["set radius opening = 9 mm".into()]).unwrap().doc;
    assert_eq!(quarter_part::changes(&d, &next).iter().map(|c| format!("{}: {} > {}", c.what, c.before, c.after)).collect::<Vec<_>>(), ["Plate, opening: mid 8 > mid 9", "Plate, radius opening: 8 mm > 9 mm"]);
    let err = |t: &str| Doc::read(t).unwrap_err();
    assert_eq!(err("[[step]]\nname = \"A\"\ndo = \"pull\"\nsketch = \"line l a b\""), "A: l: there is no a.");
    assert_eq!(err("[[step]]\nname = \"A\"\ndo = \"pull\"\nsketch = \"\"\nshape = [{ circle = 3 }]"), "A: it has a shape and a sketch. Keep one of them.");
}

#[test]
fn a_size_that_changes_does_not_turn_the_drawing_over() {
    // The tip of the triangle is above its base, and below would be just as true.
    let tri = |a: f64, b: f64, c: f64| format!("point a 60 0\npoint b 12 9\nline l origin a\nline k a b\nline j b origin\nlevel l\ndistance l = {a}\ndistance k = {b}\ndistance j = {c}\n");
    for (a, b, c) in [(60., 49., 15.), (60., 50.1, 10.), (60., 100., 45.), (200., 150., 55.), (12., 9., 4.), (60., 61., 2.)] {
        let s = good(&tri(a, b, c));
        let x = (a * a + c * c - b * b) / (2. * a);
        near(s.points["b"][0], x);
        near(s.points["b"][1], (c * c - x * x).sqrt());
        assert!(s.notes.is_empty());
    }
    assert!(bad(&tri(60., 40., 10.)).starts_with("Conflicting constraints: distance l = 60; distance k = 40; distance j = 10."));
    // The crank of the link goes on over the line of the ground and comes out below it: that is no jump, and it is told.
    let s = good("point a 30 2\npoint g 100 0\npoint b 90 60\nhelp line ground origin g\nline crank origin a\nline arm a b\nlevel ground\ndistance ground = 100\ndistance crank = 30\ndistance b g = 61\ndistance a b = 80\nangle crank arm = 170\n");
    assert_eq!(s.free, 0);
}

#[test]
fn of_two_answers_close_together_it_keeps_the_one_it_had() {
    // The distance to the line is nearly as long as the line from p0 to p2, so line1 leans a little to one side or to the
    // other, 2.7 degrees apart, and no corner tells which. Found by tools/check/sketch.py.
    let at = |size: f64| {
        let s = good(&format!("point p0 0 -15.777\npoint p1 -40.5232 -16.7413\npoint p2 0 81.1534\nline line0 origin p0\nline line1 p0 p1\nline line2 origin p2\nupright line0\nvertical line2\ndistance p0 p2 = 96.930371759\ndistance p2 line1 = 96.902937008\ndistance p2 origin = {size}\ndistance origin p1 = 43.845165717\n"));
        assert_eq!(s.free, 0);
        (s.points["p1"][1] - s.points["p0"][1]) / (s.points["p1"][0] - s.points["p0"][0])
    };
    let before = at(81.153416981);
    for size in [81., 80., 79.076464161, 75., 85.] {
        assert!((at(size) - before).abs() < 1e-6, "{size}: {} {before}", at(size));
    }
}

#[test]
fn what_only_a_jump_reaches_is_refused() {
    // The small circle fills what the large one leaves. At 48.2 mm nothing is left of it, and beyond that the only answers
    // are far away, with the points somewhere else.
    let at = |r: f64| try_it(&format!("point p0 0 20.5918\npoint p1 -20.6087 -17.4368\npoint p2 47.3834 11.9496\npoint p3 13.3874 -2.7436\nline l0 origin p0\nline l1 origin p1\nline l2 p1 p2\ncircle c0 p0 5.1778\ncircle c2 p2 42.9872\nupright l0\ntouch c2 c0\nmiddle p3 l2\ndistance p1 p0 = 43.253798115\nangle l0 l1 = 130.234245789\nangle l1 l2 = 16.860086532\ndistance l1 = 26.995531552\ndistance p3 l0 = 13.387362537\nradius c2 = {r}\n"));
    let s = at(47.).unwrap();
    assert_eq!(s.free, 0);
    assert!((s.radius["c0"] - 1.165).abs() < 0.01 && (s.points["p2"][0] - 47.3834).abs() < 1e-3, "{s:?}");
    let w = at(50.338551111).unwrap_err();
    assert!(w.why.starts_with("No solution found from the current position") && w.rules.contains(&"radius c2".to_string()), "{}", w.why);
}

#[test]
fn any_commands_are_taken_back_to_the_letter() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut pick = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 33) as usize % n };
    let (mut done, mut d) = (0, part(&format!("{BOX}distance l1 = wide\npoint m 20 15\ncircle hole m 4\narc bow m b c\n")));
    for _ in 0..1500 {
        let (p, l) = (["b", "c", "d", "m", "e", "origin"], ["l1", "l2", "l3", "l4", "hole", "bow"]);
        // Few names, so that one is often drawn again as something else.
        let commands: Vec<String> = (0..1 + pick(4)).map(|_| {
            let (a, b, c, k, j) = (p[pick(6)], p[pick(6)], p[pick(6)], l[pick(6)], l[pick(6)]);
            match pick(14) {
                0 => format!("delete {k}"),
                1 => format!("delete {a}"),
                2 => format!("add line {k} {a} {b}"),
                3 => format!("add arc {k} {a} {b} {c}"),
                4 => format!("add circle {k} {a} {}", 2 + pick(9)),
                5 => format!("add point {a} {} {}", pick(50), pick(40)),
                6 => format!("move {a} {} {}", pick(50), pick(40)),
                7 => format!("add {} {k}", ["level", "upright"][pick(2)]),
                8 => format!("add distance {a} {b} = {}", 5 + pick(40)),
                9 => format!("{} {k}", ["help", "edge"][pick(2)]),
                10 => format!("insert {} up {a} {b} = {}", 1 + pick(6), 3 + pick(30)),
                11 => format!("value wide = {} mm", 30 + pick(20)),
                12 => format!("by {} mm", 1 + pick(9)),
                _ => format!("add equal {k} {j}"),
            }
        }).collect();
        let Ok(s) = run(&d, "Plate", &commands) else { continue };
        done += 1;
        let again = run(&s.doc, "Plate", &s.back).unwrap_or_else(|e| panic!("{commands:?} and back {:?}: {e}", s.back)).doc;
        assert_eq!(again.write(), d.write(), "{commands:?} and back {:?}", s.back);
        if s.doc.steps[0].make.sketch().is_some_and(|s| s.items.len() > 8) {
            d = s.doc;
        }
    }
    assert!(done > 200, "only {done} were taken at all");
}

#[test]
fn a_side_that_a_larger_bore_swallows_is_named() {
    // A bore with a keyway. The sides of the way are 15.8 - sqrt(r² - 16) long: 0.0087 mm at 16.29, and less than nothing
    // at 16.3. So it is no matter of smaller steps.
    let at = |r: f64| try_it(&format!("point k1 -4 11.8427\npoint k2 -4 15.8\npoint k3 4 15.8\npoint k4 4 11.8427\narc bore origin k1 k4\nline w1 k1 k2\nline roof k2 k3\nline w2 k3 k4\nupright w1\nupright w2\nlevel roof\ndistance roof = 8\ndistance origin roof = 15.8\nequal w1 w2\nradius bore = {r}\n"));
    assert_eq!(at(12.5).unwrap().free, 0);
    assert!(at(16.29).is_ok());
    for r in [16.3, 17., 18.] {
        assert_eq!(at(r).unwrap_err().why, "w1 and w2 would have zero length. Remove them and join their neighbors, or use a dimension that leaves some length.", "{r}");
    }
}

/// The size tool as the window uses it: what is picked after a press, and the box that opens.
#[test]
fn a_press_with_the_size_tool_opens_the_box_for_what_is_pressed() {
    use quarter_part::pen::{size_of, size_press};
    let mut d = press(&part(""), Tool::Rectangle, &[[5., 5.], [45., 35.]], "");
    d = press(&d, Tool::Circle, &[[20., 20.], [25., 20.]], "");
    let s = d.steps[0].make.sketch().unwrap().clone();
    let at = drawn(&s);
    let go = |picked: &[&str], mine: bool, hit: &str| size_press(&s, &at, &picked.iter().map(|p| p.to_string()).collect::<Vec<_>>(), mine, Some(hit));
    let ask = |picked: &[String]| size_of(&s, &at, picked);
    let said = |c: &str, v: &str| Some((c.to_string(), v.to_string()));
    // A rectangle was drawn, so its last line is still picked. D, and then a press on another line, is about that line only.
    let picked = go(&["line4"], false, "line3");
    assert_eq!((picked.join(" ").as_str(), ask(&picked)), ("line3", said("add distance line3", "40 mm")));
    // Typed and Enter: the command that the window sends.
    let (command, _) = ask(&picked).unwrap();
    let done = run(&d, "Plate", &[format!("{command} = 60 mm")]).unwrap();
    near(done.state.as_ref().unwrap().points["p2"][0] - done.state.as_ref().unwrap().points["p4"][0], 60.);
    // Asked once more it is the same size, to be changed.
    let now = done.doc.steps[0].make.sketch().unwrap();
    assert_eq!(size_of(now, &done.state.unwrap(), &picked), said("set distance line3", "60 mm"));
    // Two things, one after the other: points, a line and the middle of the circle, lines side by side, lines at a corner.
    assert_eq!(ask(&go(&[], false, "p1")), None);
    assert_eq!(ask(&go(&["p1"], true, "p2")), said("add distance p1 p2", "50 mm"));
    assert_eq!(ask(&go(&["line1"], true, "p5")), said("add distance p5 line1", "15 mm"));
    assert_eq!(ask(&go(&["line1"], true, "line3")), said("add distance p2 line1", "30 mm"));
    assert_eq!(ask(&go(&["line1"], true, "line2")), said("add angle line1 line2", "90"));
    assert_eq!(ask(&go(&["line1"], true, "circle1")), said("add radius circle1", "5 mm"));
    // A third one begins again, and a press beside everything lets go.
    assert_eq!(go(&["p1", "p2"], true, "line2"), ["line2"]);
    assert!(size_press(&s, &at, &["p1".into()], true, None).is_empty());
}

#[test]
fn marks_lie_on_nothing() {
    use quarter_part::pen::spread;
    // How far a mark is from a line at the least, looked at in many places of both.
    let on = |at: [f64; 2], size: [f64; 2], l: &[[f64; 2]; 2]| (0..=400).any(|i| { let t = i as f64 / 400.; (0..2).all(|k| (l[0][k] + (l[1][k] - l[0][k]) * t - at[k]).abs() < size[k] / 2.) });
    let held = |boxes: &[([f64; 2], [f64; 2])], lines: &[[[f64; 2]; 2]]| {
        let by = spread(boxes, lines);
        for (i, (at, size)) in boxes.iter().enumerate() {
            let here = [at[0] + by[i][0], at[1] + by[i][1]];
            assert!(!lines.iter().any(|l| on(here, *size, l)), "{i} lies on a line: {by:?}");
            for j in 0..i {
                let gap = |k: usize| (here[k] - boxes[j].0[k] - by[j][k]).abs() - (size[k] + boxes[j].1[k]) / 2.;
                assert!(gap(0) >= 0. || gap(1) >= 0., "{i} and {j}: {by:?}");
            }
            assert!(by[i][0].hypot(by[i][1]) < 70., "{i} went too far from what it belongs to: {by:?}");
        }
        by
    };
    // Five in two places, and one that stands free and stays.
    let by = held(&[([0., 0.], [40., 18.]), ([6., 8.], [17., 18.]), ([6., 8.], [17., 18.]), ([200., 0.], [40., 18.]), ([0., 0.], [40., 18.])], &[]);
    assert_eq!((by[0], by[3]), ([0., 0.], [0., 0.]));
    // The plate of the samples: "high / 2" halfway between the middle of the hole and the edge is on the circle.
    let round = |m: [f64; 2], r: f64| -> Vec<[[f64; 2]; 2]> { (0..100).map(|i| [i, i + 1].map(|i| { let a = i as f64 * std::f64::consts::TAU / 100.; [m[0] + r * a.cos(), m[1] + r * a.sin()] })).collect() };
    let mut plate = round([229., 137.], 61.);
    plate.extend([[[0., 0.], [458., 0.]], [[458., 0.], [458., 274.]], [[458., 274.], [0., 274.]], [[0., 274.], [0., 0.]]]);
    let by = held(&[([239., 80.], [64., 20.]), ([125., 149.], [64., 20.]), ([288., 194.], [56., 20.]), ([229., -22.], [40., 20.]), ([229., 12.], [20., 20.]), ([12., 137.], [20., 20.]), ([446., 137.], [20., 20.])], &plate);
    assert_ne!(by[0], [0., 0.]);
    // The wall of the bracket: three marks at its lower line, 22 pixels above which the origin is.
    held(&[([10., 34.], [44., 20.]), ([0., 12.], [20., 20.]), ([-22., 22.], [20., 20.]), ([0., -12.], [20., 20.])], &[[[-132., 0.], [132., 0.]], [[-132., 0.], [-132., 330.]], [[132., 0.], [132., 330.]]]);
    // Where there is no room at all it stays beside what it belongs to.
    let full: Vec<[[f64; 2]; 2]> = (-60..60).map(|i| [[-300., i as f64 * 5.], [300., i as f64 * 5.]]).collect();
    assert_eq!(spread(&[([0., 0.], [40., 18.])], &full), [[0., 0.]]);
}

#[test]
fn each_constraint_has_a_sign_of_its_own() {
    use quarter_part::pen::sign;
    use quarter_part::sketch::RULES;
    let signs: Vec<&str> = RULES.iter().filter(|r| !r.1.sized() && r.1 != Rule::Hole).map(|r| sign(r.1)).collect();
    let once: std::collections::HashSet<&&str> = signs.iter().collect();
    assert_eq!((signs.len(), once.len()), (9, 9), "{signs:?}");
    // Horizontal and vertical are the letters of their keys. A dash and a bar were taken for a piece of the drawing.
    assert_eq!((sign(Rule::Level), sign(Rule::Upright)), ("H", "V"));
}

/// Rows of boxes side by side, 300 lines in all, drawn a little off. `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "a time, which only a release build on a quiet computer can tell"]
fn three_hundred_lines_in_under_fifty_milliseconds() {
    let mut t = String::new();
    let off = |i: usize| ((i * 7919) % 13) as f64 / 10. - 0.6;
    for i in 0..75 {
        let (x, y) = ((i % 15) as f64 * 30., (i / 15) as f64 * 25.);
        for (k, (a, b)) in [(0., 0.), (20., 3.), (17., 18.), (-2., 14.)].into_iter().enumerate() {
            t += &format!("point p{i}_{k} {} {}\n", x + a + off(i + k), y + b + off(i * 3 + k));
        }
        (0..4).for_each(|k| t += &format!("line l{i}_{k} p{i}_{k} p{i}_{}\n", (k + 1) % 4));
        t += &format!("distance l{i}_0 = 20\ndistance l{i}_1 = 15\nsquare l{i}_0 l{i}_1\nparallel l{i}_0 l{i}_2\nparallel l{i}_1 l{i}_3\n");
        t += &if i == 0 { "same p0_0 origin\nlevel origin p0_1\n".to_string() } else if i % 15 == 0 { format!("distance p{i}_0 p{}_3 = 11\ndistance p{i}_1 p{}_2 = 11\n", i - 15, i - 15) } else { format!("distance p{i}_0 p{}_1 = 10\ndistance p{i}_3 p{}_2 = 10\n", i - 1, i - 1) };
    }
    let s = Sketch::read(&t).unwrap();
    let w = worked(&[]);
    let from = std::time::Instant::now();
    let r = solve(&s, &|t| length(t, &w), &|t| plain(t, &w)).unwrap_or_else(|w| panic!("{}", w.why));
    let took = from.elapsed();
    println!("300 lines, {} free: {took:?}", r.free);
    let from = std::time::Instant::now();
    let w = solve(&Sketch::read(&format!("{t}distance p40_0 p40_2 = 26\n")).unwrap(), &|t| length(t, &w), &|t| plain(t, &w)).unwrap_err();
    println!("and one size that contradicts: {:?}, {}", from.elapsed(), w.why);
    assert_eq!(w.rules, ["distance l40_0", "distance l40_1", "perpendicular l40_0 l40_1", "distance p40_0 p40_2"]);
    assert!(took.as_millis() < 50, "{took:?}");
}

/// A strip of triangles: each point hangs on the two before it, so one size moves all that come after it.
#[test]
#[ignore = "a time, which only a release build on a quiet computer can tell"]
fn a_new_size_in_a_long_strip_is_worked_out_while_you_wait() {
    let strip = |n: usize| {
        let mut t = String::from("point p1 20 0\nline l1 origin p1\nhorizontal l1\ndistance l1 = 20\n");
        for i in 2..=n {
            let name = |i: usize| if i == 0 { "origin".to_string() } else { format!("p{i}") };
            t += &format!("point p{i} {} {:.9}\nline l{i} {} p{i}\ndistance l{i} = 20\ndistance p{i} {} = 20\n", i * 10, if i % 2 == 1 { 0. } else { 300f64.sqrt() }, name(i - 1), name(i - 2));
        }
        t
    };
    for n in [10, 40, 140] {
        for (what, size) in [("a fifth more", "24"), ("twice as long, which is flat", "39.9"), ("more than can be", "60")] {
            let t = strip(n).replace("distance l5 = 20\n", &format!("distance l5 = {size}\n"));
            let (s, w) = (Sketch::read(&t).unwrap(), worked(&[]));
            let from = std::time::Instant::now();
            let r = solve(&s, &|t| length(t, &w), &|t| plain(t, &w));
            let took = from.elapsed();
            println!("{n} points, {what}: {took:?}, {}", match &r { Ok(r) => format!("solved, {} free", r.free), Err(w) => w.why.chars().take(60).collect() });
            // A refusal has to find the constraints that conflict, and in a very large sketch that takes seconds. Known, not solved.
            assert!(took.as_millis() < if r.is_ok() { 1000 } else { 5000 }, "{n} points, {what}: {took:?}");
        }
    }
}
