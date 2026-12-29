//! An agent draws a plate with a hole through the command line, makes a mistake, and takes it back.

mod common;

use std::path::Path;
use std::process::Command;

use common::TempDir;

fn sketch(file: &Path, args: &[&str]) -> (i32, serde_json::Value, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("sketch").arg(file).args(args).output().expect("runs");
    (o.status.code().unwrap_or(-1), serde_json::from_slice(&o.stdout).unwrap_or_default(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn an_agent_draws_from_nothing() {
    let d = TempDir::new("cli-sketch");
    let f = d.0.join("arm.part");
    let (code, v, e) = sketch(&f, &["Plate", "new by 4 mm", "add point a 41 1", "add point b 39 22", "add point c 1 20", "add line low origin a", "add line right a b", "add line high b c", "add line left c origin", "add level low", "add upright right", "add level high", "add upright left"]);
    assert_eq!((code, &v["free_sizes"], &v["can_move"]), (0, &2.into(), &serde_json::json!(["a", "b", "c"])), "{e}");
    let (_, v, _) = sketch(&f, &["Plate", "add distance low = 40 mm", "add distance right = 20 mm", "add circle hole origin 3", "add radius hole = 3"]);
    assert_eq!((&v["free_sizes"], &v["points_mm"]["b"]), (&0.into(), &serde_json::json!([40., 20.])));
    let good = std::fs::read_to_string(&f).unwrap();
    assert!(good.contains("by = \"4 mm\"\nsketch = '''\npoint a 40 0\n"), "{good}");

    // A contradiction is written down, named, and ends with 1. What came back as commands undoes it to the letter.
    let (code, v, _) = sketch(&f, &["Plate", "add distance high = 45 mm"]);
    assert_eq!((code, &v["holds"]), (1, &false.into()));
    assert!(v["why"].as_str().unwrap().starts_with("Conflicting constraints: ") && v["points_mm"].is_null(), "{v}");
    assert!(v["to_blame"].as_array().unwrap().contains(&"distance high".into()));
    let back: Vec<&str> = std::iter::once("Plate").chain(v["take_back"].as_array().unwrap().iter().map(|c| c.as_str().unwrap())).collect();
    assert_eq!(sketch(&f, &back).0, 0);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), good);

    // One bad command, and none of them is done.
    let (code, _, e) = sketch(&f, &["Plate", "delete hole", "add level nothing"]);
    assert_eq!((code, e.as_str()), (2, "refused: add level nothing: horizontal nothing: there is no nothing.\n"));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), good);
    // To look changes nothing, also not the layout of somebody else.
    let other = good.replace("by = \"4 mm\"", "by='4 mm' # thin");
    std::fs::write(&f, &other).unwrap();
    assert_eq!(sketch(&f, &["Plate"]).0, 0);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), other);
    assert!(sketch(&f, &["Plate", "set radius hole = 4"]).1["notes"][0].as_str().unwrap().starts_with("The file had remarks"));
    assert_eq!(sketch(&f, &["Lid"]).2, "refused: There is no step called Lid.\n");
    assert_eq!(sketch(&d.0.join("no.part"), &["Plate"]).0, 2);
}

/// A plate of 60 x 40 with a hole, as a designer drew it.
const PLATE: [&str; 18] = ["Plate", "new by 5 mm", "add point a 60 0", "add point b 60 40", "add point c 0 40", "add line front origin a", "add line right a b", "add line rear b c", "add line left c origin", "add level front", "add upright right", "add level rear", "add upright left", "add distance front = 60 mm", "add distance right = 40 mm", "add point m 45 20", "add circle hole m 4", "add radius hole = 4 mm"];

fn notes(v: &serde_json::Value) -> String {
    v["notes"].as_array().map(|a| a.iter().filter_map(|n| n.as_str()).collect::<Vec<_>>().join(" | ")).unwrap_or_default()
}

#[test]
fn a_hole_that_becomes_solid_is_told_at_once() {
    let d = TempDir::new("cli-pin");
    let f = d.0.join("p.part");
    let (code, v, e) = sketch(&f, &PLATE);
    assert_eq!((code, v["outline"].as_str(), notes(&v).as_str()), (0, Some("closed"), ""), "{e}");
    sketch(&f, &["Plate", "add across origin m = 45 mm", "add up origin m = 20 mm"]);
    let (_, v, _) = sketch(&f, &["Plate", "set distance front = 40 mm"]);
    assert_eq!(notes(&v), "hole was a hole and is solid now. | hole lies outside the rest of the sketch and is solid, not a hole.");
    // Seen again without a change, what was before is not known, but where it lies is.
    assert_eq!(notes(&sketch(&f, &["Plate"]).1), "hole lies outside the rest of the sketch and is solid, not a hole.");
}

#[test]
fn level_and_upright_sizes_between_two_points() {
    let d = TempDir::new("cli-across");
    let f = d.0.join("p.part");
    sketch(&f, &PLATE);
    let (code, v, e) = sketch(&f, &["Plate", "add across origin m = 12 mm", "add up m b = 15 mm"]);
    assert_eq!((code, &v["free_sizes"], &v["points_mm"]["m"]), (0, &0.into(), &serde_json::json!([12., 25.])), "{e}{v}");
    // They keep the side on which it was drawn, and a line that leans has them too.
    let (_, v, _) = sketch(&f, &["Plate", "set up m b = 5 mm", "add line lean a m", "help lean"]);
    assert_eq!(v["points_mm"]["m"], serde_json::json!([12., 35.]));
    let (code, v, _) = sketch(&f, &["Plate", "add across lean = 40 mm"]);
    assert_eq!((code, v["to_blame"].as_array().map(|a| a.iter().any(|r| r == "horizontal distance lean"))), (1, Some(true)), "{v}");
    assert_eq!(sketch(&f, &["Plate", "delete across lean", "set across origin m = 0 mm"]).1["why"], "horizontal distance origin m must be greater than 0. For points in a vertical line use vertical.");
}

#[test]
fn the_way_back_is_whole_also_when_a_name_is_drawn_again() {
    let d = TempDir::new("cli-back");
    let f = d.0.join("p.part");
    let draw = ["D", "new by 5 mm", "add point a 6 -8", "add point b 6 8", "add line chord b a", "add arc bow origin a b", "add radius bow = 10 mm", "add distance chord = 16 mm", "add upright chord"];
    assert_eq!(sketch(&f, &draw).0, 0);
    let first = std::fs::read_to_string(&f).unwrap();
    for change in [vec!["delete bow", "add arc bow origin b a", "add radius bow = 10 mm"], vec!["delete chord", "add circle chord origin 9"], vec!["delete b", "add point b 7 7"]] {
        let (_, v, e) = sketch(&f, &[&["D"][..], &change].concat());
        let back: Vec<&str> = std::iter::once("D").chain(v["take_back"].as_array().unwrap_or_else(|| panic!("{change:?}: {e}")).iter().map(|c| c.as_str().unwrap())).collect();
        // Only what was changed, and not the whole sketch once more.
        assert!((2..8).contains(&back.len()), "{change:?} {v}");
        assert_eq!(sketch(&f, &back).2, "");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), first, "{change:?} {back:?}");
    }
}

#[test]
fn what_did_not_move_is_told() {
    let d = TempDir::new("cli-move");
    let f = d.0.join("p.part");
    sketch(&f, &PLATE);
    sketch(&f, &["Plate", "add across origin m = 45 mm", "add up origin m = 20 mm", "set radius hole = 4.1 mm"]);
    let before = std::fs::read_to_string(&f).unwrap();
    let (code, v, _) = sketch(&f, &["Plate", "move m 20 20"]);
    assert_eq!((code, notes(&v).as_str()), (0, "m stayed at 45, 20. Its constraints hold it there."));
    let (_, v, _) = sketch(&f, &["Plate", "move hole 20"]);
    assert_eq!(notes(&v), "hole stayed at 4.1. Its constraints hold it there.");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), before);
    sketch(&f, &["Plate", "delete up origin m"]);
    let (_, v, _) = sketch(&f, &["Plate", "move m 20 30"]);
    assert_eq!((notes(&v).as_str(), &v["points_mm"]["m"]), ("m moved to 45, 30, not 20, 30. Its constraints limit it.", &serde_json::json!([45., 30.])));
    assert_eq!(notes(&sketch(&f, &["Plate", "move m 45 25"]).1), "");
}

#[test]
fn the_step_itself_is_changed_by_commands_too() {
    let d = TempDir::new("cli-step");
    let f = d.0.join("p.part");
    sketch(&f, &PLATE);
    let first = std::fs::read_to_string(&f).unwrap();
    let (code, v, e) = sketch(&f, &["Plate", "value thick = 8 mm", "by thick / 2", "lift 1 mm"]);
    assert_eq!(code, 0, "{e}");
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("thick = \"8 mm\"") && text.contains("by = \"thick / 2\"") && text.contains("lift = \"1 mm\""), "{text}");
    let back: Vec<&str> = std::iter::once("Plate").chain(v["take_back"].as_array().unwrap().iter().map(|c| c.as_str().unwrap())).collect();
    assert_eq!((sketch(&f, &back).2.as_str(), std::fs::read_to_string(&f).unwrap()), ("", first));
    let (code, _, e) = sketch(&f, &["Slit", "new cut on Plate.top by through lift 2 mm", "add point p 10 10", "add circle o p 2"]);
    let text = std::fs::read_to_string(&f).unwrap();
    assert_eq!(code, 0, "{e}");
    assert!(text.contains("name = \"Slit\"\ndo = \"cut\"\non = \"Plate.top\"\nlift = \"2 mm\"\nthrough = true\n"), "{text}");
    for (c, why) in [("new by through", "Only a cut goes through. Give the height as a size."), ("new by thick = 3 mm", "\"thick = 3 mm\" was not understood as a size:"), ("new under Plate", "\"under\" was not understood. It is new [cut] [on PLACE] [by SIZE|through] [lift SIZE]."), ("new by -3 mm", "has to be more than 0")] {
        let (code, _, e) = sketch(&f, &["X", c]);
        assert!(code == 2 && e.contains(why), "{c}: {e}");
    }
    assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
}

#[test]
fn the_program_tells_the_order_of_words_and_the_way_of_an_arc() {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("sketch").output().unwrap();
    let usage = String::from_utf8(o.stderr).unwrap();
    for say in ["arc NAME MIDDLE FROM TO", "counter-clockwise", "midpoint POINT LINE", "symmetric POINT POINT LINE", "horizontal distance", "value NAME = SIZE", "by SIZE", "docs/guide/statics.md"] {
        assert!(usage.contains(say), "{say} is not in:\n{usage}");
    }
    let d = TempDir::new("cli-words");
    let f = d.0.join("p.part");
    sketch(&f, &PLATE);
    assert_eq!(sketch(&f, &["Plate", "add middle front origin"]).2, "refused: add middle front origin: \"midpoint front origin\" does not fit: midpoint goes with a point and a line.\n");
    assert_eq!(sketch(&f, &["Plate", "add equal front hole"]).2, "refused: add equal front hole: \"equal front hole\" does not fit: equal goes with two lines, or two circles or arcs.\n");
    let g = d.0.join("a.part");
    let arc = |ends: &str| sketch(&g, &[ends, "new", "add point a 6 -8", "add point b 6 8", &format!("add arc bow origin {ends}"), "add line chord a b"]).1["arc_degrees"]["bow"].as_f64().unwrap();
    assert!((arc("a b") - 106.26).abs() < 0.01 && (arc("b a") - 253.74).abs() < 0.01);
}

#[test]
fn an_outline_that_folds_or_a_line_that_is_gone_is_named() {
    let d = TempDir::new("cli-gone");
    let f = d.0.join("p.part");
    // A plate with two round corners at its right end.
    let (code, v, e) = sketch(&f, &["P", "new", "add point a 50 0", "add point m 50 10", "add point b 60 10", "add point c 60 30", "add point n 50 30", "add point d 50 40", "add point e 0 40", "add line low origin a", "add arc r1 m a b", "add line right b c", "add arc r2 n c d", "add line high d e", "add line left e origin", "add level low", "add upright right", "add level high", "add upright left", "add touch low r1", "add touch r1 right", "add touch right r2", "add touch r2 high", "add equal r1 r2", "add radius r1 = 10 mm", "add distance left = 40 mm", "add across origin b = 60 mm"]);
    assert_eq!((code, &v["free_sizes"], v["outline"].as_str()), (0, &0.into(), Some("closed")), "{e}{v}");
    let (code, v, _) = sketch(&f, &["P", "set radius r1 = 20 mm"]);
    assert_eq!((code, v["why"].as_str().unwrap()), (1, "right would have zero length. Remove it and join its neighbors, or use a dimension that leaves some length."));
    let (_, v, _) = sketch(&f, &["P", "set radius r1 = 21 mm"]);
    assert!(v["holds"] == false || v["outline"].as_str().unwrap().contains("cross"), "{v}");
}

#[test]
fn old_words_in_a_file_are_no_lost_remarks() {
    let d = TempDir::new("cli-old");
    let old = "name = \"p\"\n\n[[step]]\nname = \"Pull\"\ndo = \"pull\"\nby = \"5 mm\"\nsketch = '''\npoint a 40 0\nline l origin a\nlevel l\ndistance l = 40 mm\n'''\n";
    let f = d.write("p.part", old);
    let (_, v, e) = sketch(&f, &["Pull", "set distance l = 41 mm"]);
    assert_eq!(notes(&v), "The file used words of an earlier version. It was saved with the current ones, such as extrude and horizontal.", "{e}");
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("name = \"Pull\"\ndo = \"extrude\"") && text.contains("\nhorizontal l\n"), "{text}");
    // From then on there is nothing to say.
    assert_eq!(notes(&sketch(&f, &["Pull", "set distance l = 42 mm"]).1), "");
    // A remark that really goes is told, also when there are old words too.
    let f = d.write("q.part", &old.replace("by = \"5 mm\"", "by = \"5 mm\" # thin"));
    assert!(notes(&sketch(&f, &["Pull", "set distance l = 41 mm"]).1).starts_with("The file had remarks or another layout."));
}

#[test]
fn bolt_holes_in_one_sketch_are_no_fault() {
    let d = TempDir::new("cli-bolts");
    let f = d.0.join("p.part");
    sketch(&f, &PLATE[..15]);
    let (code, v, e) = sketch(&f, &["Bolts", "new cut on Plate.top by through", "add point a 10 10", "add point b 50 10", "add point c 30 30", "add circle ha a 2", "add circle hb b 2", "add circle hc c 2"]);
    assert_eq!((code, notes(&v).as_str()), (0, ""), "{e}");
    // In a cut what is inside another outline is left standing, and it is said when that is cut away.
    let (_, v, _) = sketch(&f, &["Groove", "new cut on Plate.top by 2", "add point m 30 20", "add circle o m 9", "add circle i m 5", "add radius o = 9", "add radius i = 5"]);
    assert_eq!((notes(&v).as_str(), v["sketch"].as_array().unwrap().last().unwrap().as_str()), ("", Some("hole i")));
    let (_, v, _) = sketch(&f, &["Groove", "set radius i = 12"]);
    assert_eq!(notes(&v), "i was left standing and is cut away now.");
    assert_eq!(notes(&sketch(&f, &["Groove"]).1), "i is marked as a hole, but it is not inside another outline. It is an outline of its own now.");
}

#[test]
fn a_value_is_followed_into_every_sketch() {
    let d = TempDir::new("cli-value");
    let f = d.0.join("p.part");
    sketch(&f, &["Hub", "new by 20 mm", "value od = 20 mm", "value bore = 11 mm", "add circle rim origin 20", "add radius rim = od", "add circle hole origin 11", "add radius hole = bore"]);
    sketch(&f, &["Other", "new on Hub.top by 3", "add circle x origin 2"]);
    // Set through another step, it is told for the one that it changes.
    let (_, v, _) = sketch(&f, &["Other", "value bore = 22 mm"]);
    assert!(notes(&v).contains("Hub: hole was a hole and is solid now."), "{v}");
    // And written into the file by hand it is told at every look, since the file says that it is a hole.
    assert!(notes(&sketch(&f, &["Hub"]).1).contains("hole is marked as a hole"));
    assert_eq!(notes(&sketch(&f, &["Hub", "value bore = 11 mm"]).1), "");
}

#[test]
fn values_stand_in_any_order() {
    let d = TempDir::new("cli-order");
    let f = d.0.join("p.part");
    sketch(&f, &["P", "new by 5 mm", "value w = 40 mm", "value half = w / 2", "add circle o origin 20", "add radius o = half"]);
    let first = std::fs::read_to_string(&f).unwrap();
    let (code, v, _) = sketch(&f, &["P", "delete value w"]);
    assert_eq!((code, v["why"].as_str()), (1, Some("radius o: The value half is not valid: There is no value called w.")));
    let back: Vec<&str> = std::iter::once("P").chain(v["take_back"].as_array().unwrap().iter().map(|c| c.as_str().unwrap())).collect();
    assert_eq!((sketch(&f, &back).0, std::fs::read_to_string(&f).unwrap()), (0, first.clone()));
    // Written by hand the other way round it is the same part.
    std::fs::write(&f, first.replace("w = \"40 mm\"\nhalf = \"w / 2\"", "half = \"w / 2\"\nw = \"40 mm\"")).unwrap();
    assert_eq!(sketch(&f, &["P"]).1["radius_mm"]["o"], 20.);
    // A ring of them has no answer, and is named.
    let (code, _, e) = sketch(&f, &["P", "value w = half * 2"]);
    assert_eq!((code, e.as_str()), (2, "refused: value w = half * 2: Circular reference: half, w depend on each other.\n"));
}

#[test]
fn small_words() {
    let d = TempDir::new("cli-small");
    let f = d.0.join("p.part");
    let (code, _, e) = sketch(&f, &["A", "new", "add point a 1 1", "add line up origin a"]);
    assert_eq!((code, e.as_str()), (2, "refused: add line up origin a: \"up\" is a word of the sketch language (vertical distance). Use a different name.\n"));
    // Three sides of which one is as long as the other two are no area.
    let (_, v, _) = sketch(&f, &["A", "new", "value s = 50 mm", "add point a 50 0", "add point b 32 24", "add line base origin a", "add line l a b", "add line r b origin", "add horizontal base", "add distance base = s", "add distance l = 30", "add distance r = 40"]);
    assert_eq!(v["outline"], "closed");
    let (_, v, _) = sketch(&f, &["A", "value s = 70 mm"]);
    assert!(v["outline"].as_str().is_some_and(|o| o.contains("enclose no area")) || v["why"].is_string(), "{v}");
    // A new file has the rules of now. An old one in which something could be different keeps telling it.
    assert!(std::fs::read_to_string(&f).unwrap().contains("rules = 2\n"));
    let old = "name = \"q\"\n\n[[step]]\nname = \"B\"\ndo = \"extrude\"\nby = \"20 mm\"\nshape = [{ circle = \"40 mm\" }]\n\n[[step]]\nname = \"S\"\ndo = \"cut\"\non = \"B.top\"\nby = \"7 mm\"\nshape = [{ circle = \"22 mm\" }]\n";
    let q = d.write("q.part", old);
    sketch(&q, &["C", "new cut on S.top by 2", "add circle c origin 3"]);
    assert!(std::fs::read_to_string(&q).unwrap().contains("rules = 2\n"), "nothing in it was different, so the new step is drawn with the rules of now");
    let q = d.write("r.part", &format!("{old}\n[[step]]\nname = \"C\"\ndo = \"cut\"\non = \"S.top\"\nby = \"2 mm\"\nsketch = '''\ncircle c origin 3\n'''\n"));
    sketch(&q, &["C", "move c 4"]);
    assert!(!std::fs::read_to_string(&q).unwrap().contains("rules = "));
}

/// Found by tools/check/sketch.py with seed 11. The smooth way moves only p5 and p2, and where they go was worked out by hand
/// from the two circles and the one line. Before, the first size was refused, and the last one leapt 85 mm without a word.
#[test]
fn a_steep_change_goes_where_small_steps_lead() {
    let d = TempDir::new("cli-leap");
    let drawn = "name = \"S\"\n\n[[step]]\nname = \"P\"\ndo = \"extrude\"\nby = \"5 mm\"\nsketch = '''\npoint p0 -52.0227 77.4682\npoint p1 0.0000 -70.4242\npoint p2 -52.0227 33.0661\npoint p3 -8.1594 -10.6369\npoint p4 -22.8489 -23.2931\npoint p5 -48.8506 49.4882\nline l0 origin p0\nline l1 p0 p1\nline l2 p1 p2\nline l3 p1 p3\nline l4 p3 p4\nline l5 p3 p5\ncircle c0 p0 25.6704\ncircle c2 p2 16.7256\non p5 c2\ndistance l0 = 93.314962621\nangle l3 l0 = 26.111452433\nup p4 p5 = 72.781211993\ndistance p5 p0 = 28.159264149\ndistance p4 l1 = 5.914782928\ndistance p0 p4 = 104.899648852\ndistance p3 p0 = 98.420024161\ndistance l3 = 60.341458473\nacross p1 p3 = 8.159381670\nangle l3 l4 = 57.024011699\ndistance p3 l2 = 19.562100237\nacross p2 p5 = 3.172149038\nradius c0 = 25.670359501\n'''\n";
    for (size, p2) in [("73.8", [-47.07, 23.21]), ("80", [-36.17, 1.53]), ("93.624354537", [-27.96, -14.81])] {
        let f = d.write("p.part", drawn);
        assert_eq!(sketch(&f, &["P"]).1["free_sizes"], 0);
        let (code, v, _) = sketch(&f, &["P", &format!("set vertical distance p4 p5 = {size}")]);
        let at = |p: &str, k: usize| v["points_mm"][p][k].as_f64().unwrap_or(f64::NAN);
        assert!(code == 0 && (0..2).all(|k| (at("p2", k) - p2[k]).abs() < 0.011) && at("p1", 0).abs() < 1e-3, "{size}: {v}");
    }
}

/// Whoever changes something else in an old part has not seen yet what comes out different in it.
#[test]
fn a_command_does_not_wipe_the_warning_of_an_old_part() {
    let d = TempDir::new("cli-unseen");
    let bracket = "name = \"L\"\n\n[[step]]\nname = \"L\"\ndo = \"extrude\"\non = \"front\"\nby = \"40\"\nshape = [{ points = [[0, 0], [50, 0], [50, 8], [8, 8], [8, 50], [0, 50]] }]\n\n[[step]]\nname = \"H\"\ndo = \"cut\"\non = \"L.side 3\"\nthrough = true\nsketch = '''\npoint m 17 0\ncircle h m 5\n'''\n";
    let rib = "name = \"R\"\n\n[[step]]\nname = \"P\"\ndo = \"extrude\"\nby = \"6\"\nshape = [{ rect = [\"60\", \"40\"] }]\n\n[[step]]\nname = \"Rib\"\ndo = \"extrude\"\non = \"front\"\nby = \"4\"\nshape = [{ rect = [\"60\", \"20\"], at = [0, 10] }]\n\n[[step]]\nname = \"H\"\ndo = \"holes\"\non = \"P.top\"\nsize = \"5\"\nat = [[10, 6]]\n\n[[step]]\nname = \"C\"\ndo = \"cut\"\nby = \"1\"\nsketch = '''\npoint m 17 0\ncircle h m 5\n'''\n";
    for (step, text) in [("H", bracket), ("C", rib)] {
        let f = d.write("p.part", text);
        assert_eq!(sketch(&f, &[step, "add radius h = 5"]).0, 0);
        let now = std::fs::read_to_string(&f).unwrap();
        assert!(now.contains("radius h = 5") && !now.contains("rules = "), "{now}");
    }
}
