//! Rows 131, 134 and 135 of the job list, each through the command itself. The drawing samples/r5b/plate.dxf is made up; what it asks for was
//! typed into it by a script, so every limit here is known without reading it with the program.

mod r5b;
use r5b::*;

/// The files of the plate in a folder of the test's own, with words of one of them changed.
fn plate(d: &Dir, file: &str, changes: &[(&str, &str)]) {
    for name in ["plate.dxf", "plate.fai", "plate-results.csv", "plate.inspection"] {
        d.file(name, &if name == file { changed(name, changes) } else { sample(name) });
    }
}

/// Ten requirements from the top down: 50 +0.1 -0.05 from its style; 4x a hole of 6.6 +0.1 0; R5 and the general 0.2; 45 deg +-0.5;
/// (120) for reference; 9.9 to 10.1; a basic 25; a thread; a position of 0.2; a note.
#[test]
fn row_134_first_article_with_a_ballooned_drawing() {
    let d = Dir::new();
    plate(&d, "", &[]);
    let out = d.path("out");
    let (code, v, err) = run(&["first-article", &d.path("plate.fai"), "--to", &out]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("requirements on the drawing", 10.), ("results", 12.)]);
    let read = |n: &str| std::fs::read_to_string(std::path::Path::new(&out).join(n)).expect("a file of the package");
    let third = read("3-characteristics.csv");
    let row = |n: usize| third.lines().nth(n).unwrap_or_else(|| panic!("no row {n}")).to_string();
    for (n, words) in [(1, "49.95 to 50.1 mm"), (2, "4x "), (2, "6.6 to 6.7 mm"), (6, "4.8 to 5.2 mm"), (7, "44.5 to 45.5 deg"), (8, "reference only"), (9, "9.9 to 10.1 mm"), (10, "basic, held by its frame"), (11, "M6x1-6H"), (13, "position"), (13, "0 to 0.2 mm"), (14, "Break edges 0.2 max. no burrs")] {
        assert!(row(n).contains(words), "row {n}: {} has no {words}", row(n));
    }
    // Room to the nearer limit: 50.1 - 50.03, 6.7 - 6.7, 10.1 - 10.033.
    close(margin(&v, "1 50"), 0.07, 1e-6);
    let hole = v["checks"].as_array().expect("checks").iter().find(|c| c["check"].as_str().is_some_and(|t| t.starts_with("2 4x"))).expect("the holes");
    assert_eq!((hole["result"].as_str(), hole["margin"].as_f64().map(|m| m < 1e-9)), (Some("PASS"), Some(true)));
    close(margin(&v, "6 10.1 / 9.9"), 0.067, 1e-6);
    // The balloons: ten circles and the numbers 1 to 10 on their layer, and the drawing reads as before.
    let dxf = read("ballooned.dxf");
    let balloons = statics::dxf::read(&dxf, &["BALLOONS".to_string()], None).expect("the balloons");
    assert_eq!(balloons.circles.len(), 10);
    assert_eq!(statics::dxf::read(&dxf, &["0".to_string()], None).expect("the plate").loops.len(), 1);
    let again = statics::dxfneeds::read(&dxf, &["NOTES".to_string()], None).expect("the drawing");
    assert_eq!(again.items.len(), 10);
    for n in 1..=10 {
        assert!(dxf.contains(&format!("\n40\n2.500000\n1\n{n}\n")), "no balloon {n}");
    }
    // No number of an entity stands twice.
    let pairs = statics::dxfneeds::pairs(&dxf).expect("pairs");
    let mut handles: Vec<&str> = pairs.iter().filter(|p| p.1 == 5 || p.1 == 105).map(|p| p.2.as_str()).collect();
    let all = handles.len();
    handles.sort_unstable();
    handles.dedup();
    assert_eq!(handles.len(), all);
    assert!(read("2-materials.csv").contains("anodise,A-1,Shop 3,C-90") && read("1-part.csv").contains("serial number,001"));
    assert!(read("first-article.html").contains("Signed: Ann Poe, 2026-12-20"));
    assert_eq!(run(&["first-article", &d.path("plate.fai"), "--to", &out]).0, 2, "never written over");

    let work = |file: &str, changes: &[(&str, &str)]| { plate(&d, file, changes); run(&["first-article", &d.path("plate.fai")]) };
    let bad = |v: &serde_json::Value, word: &str| v["checks"].as_array().expect("checks").iter().filter(|c| c["result"] == word).map(|c| c["check"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>();
    // 50.11 is past 50.1, one hole of four too, and a wrong judgement of words.
    for (old, new, start) in [("1,50.03", "1,50.11", "1 "), ("2,6.61", "2,6.71", "2 "), ("10,pass", "10,fail", "10 "), ("6,0.3950,in", "6,0.4,in", "6 "), ("9,0.12", "9,0.21", "9 ")] {
        let (code, v, _) = work("plate-results.csv", &[(old, new)]);
        assert!(code == 3 && bad(&v, "FAIL").len() == 1 && bad(&v, "FAIL")[0].starts_with(start), "{v}");
    }
    for (file, old, new, start) in [
        ("plate-results.csv", "4,45.2,deg,protractor 1,\n", "", "4 "),
        ("plate-results.csv", "2,6.61,mm,pins,\n", "", "2 "),
        ("plate.dxf", "\nR<>\n", "\nR<> H7\n", "3 "),
        ("plate.fai", "general length = 0.2 mm\n", "", "every size has a tolerance"),
        ("plate.fai", ": certificate C-88", "", "material 7075-T6"),
        ("plate.fai", ": certificate C-88", ": certificate pending", "material 7075-T6"),
        ("plate.fai", ": certificate C-88", ": certificate -", "material 7075-T6"),
        ("plate.fai", "specification A-1, ", "", "process anodise"),
        ("plate.fai", "specification A-1", "specification TBD", "process anodise"),
        ("plate.fai", "signed = Ann Poe, 2026-12-20\n", "", "signed"),
        ("plate.dxf", "0\nMTEXT\n", "0\nINSERT\n2\nFRAME\n0\nMTEXT\n", "the drawing is read whole"),
    ] {
        let (code, v, _) = work(file, &[(old, new)]);
        assert!(code == 5 && bad(&v, "Not checked").iter().any(|c| c.starts_with(start)), "{start}: {v}");
    }
    for (file, old, new, word) in [("plate-results.csv", "9,0.12,mm", "11,0.12,mm", "no number of the drawing"), ("plate-results.csv", "1,50.03,mm", "1,50.03,", "is none"), ("plate-results.csv", "1,50.03", "1,50;03", "is not a number"), ("plate.dxf", "0\nEOF\n", "", "may be cut")] {
        let (code, _, err) = work(file, &[(old, new)]);
        assert!(code == 2 && err.contains(word), "{word}: {err}");
    }
}

/// Samples by the hypergeometric distribution, worked with whole numbers in python3: out of 200, 126 good ones show with 95 % that at most
/// 1 % is bad, and 20 with 90 % that at most 10 % is. Half of the tolerance over the uncertainty: 0.075 / 0.015 = 5 for the 50, but
/// 0.05 / 0.015 = 3.3 for the holes, which need the micrometer.
#[test]
fn row_135_an_inspection_plan_from_the_drawing() {
    for (lot, c, r, want) in [(200, 0.95, 0.99, 126), (200, 0.9, 0.9, 20), (20, 0.9, 0.9, 11), (5, 0.95, 0.99, 5)] {
        assert_eq!(statics::fai::samples(lot, c, r), want);
    }
    let d = Dir::new();
    plate(&d, "", &[]);
    let to = d.path("plan.csv");
    let (code, v, err) = run(&["inspection-plan", &d.path("plate.inspection"), "--to", &to]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("samples, critical", 126.), ("samples, the rest", 20.), ("requirements on the drawing", 10.)]);
    let plan = std::fs::read_to_string(&to).expect("the plan");
    let row = |n: usize| plan.lines().nth(n).unwrap_or_else(|| panic!("no row {n}"));
    for (n, tool, class) in [(1, "caliper", "the rest,20"), (2, "micrometer", "critical,126"), (3, "radius gauge", "the rest,20"), (4, "protractor", "the rest,20"), (6, "caliper", "the rest,20"), (8, "go gauge M6", "the rest,20"), (9, "CMM", "critical,126"), (10, "by eye", "the rest,20")] {
        assert!(row(n).starts_with(&format!("{n},")) && row(n).ends_with(&format!(",{tool},{class}")), "{}", row(n));
    }
    assert!(row(5).contains("not inspected") && row(7).contains("not inspected"));
    let work = |changes: &[(&str, &str)]| { plate(&d, "plate.inspection", changes); run(&["inspection-plan", &d.path("plate.inspection")]) };
    let has = |v: &serde_json::Value, word: &str, start: &str| v["checks"].as_array().expect("checks").iter().any(|c| c["result"] == word && c["check"].as_str().is_some_and(|t| t.starts_with(start)));
    // No instrument is fine enough, or reaches far enough; a kind that nothing measures; a number in no class.
    for (old, new, word, start, want) in [
        ("uncertainty 0.004 mm", "uncertainty 0.02 mm", "FAIL", "2 4x", 3),
        ("range 1 mm to 25 mm", "range 1 mm to 5 mm", "FAIL", "3 R5", 3),
        ("accuracy ratio = 4", "accuracy ratio = 6", "FAIL", "4 45", 3),
        ("instrument = go gauge M6: measures thread\n", "", "Not checked", "8 2x M6", 5),
        ("class = the rest: confidence 90 %, reliability 90 %\n", "", "Not checked", "1 50", 5),
        ("general length = 0.2 mm\n", "", "Not checked", "3 R5", 5),
    ] {
        let (code, v, _) = work(&[(old, new)]);
        assert!(code == want && has(&v, word, start), "{new}: {v}");
    }
    let (_, v, _) = work(&[("class = the rest: confidence 90 %, reliability 90 %", "class = the rest: every piece yes")]);
    values(&v, &[("samples, the rest", 200.)]);
    for (old, new, word) in [("numbers 2 + 9", "numbers 2 + 19", "no number of the drawing"), ("class = the rest: confidence", "class = more: numbers 2, confidence", "in two classes"), ("lot = 200\n", "", "delivered at once")] {
        let (code, _, err) = work(&[(old, new)]);
        assert!(code == 2 && err.contains(word), "{word}: {err}");
    }
}

/// By hand, in the places of the housing: the USB part turned by 90 degrees stands at x 95 to 103, y 22.5 to 31.5 and z 6.6 to 9.8 mm, 1 mm
/// inside the right wall; the processor ends at 6.6 + 0.1 + 1.4 = 8.1 mm under the display at 12 mm; the capacitor at 17.6 of 20 mm.
#[test]
fn row_131_a_board_handed_over_from_electrical_design() {
    let d = Dir::new();
    let put = |file: &str, changes: &[(&str, &str)]| {
        for name in ["main.emn", "main.emp", "main.boardfit"] {
            d.file(name, &if name == file { changed(name, changes) } else { sample(name) });
        }
    };
    let work = |file: &str, changes: &[(&str, &str)]| { put(file, changes); run(&["board-fit", &d.path("main.boardfit")]) };
    put("", &[]);
    let out = d.path("board.dxf");
    let (code, v, err) = run(&["board-fit", &d.path("main.boardfit"), "--outline", &out]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("board, x", 100.), ("board, y", 60.), ("board, thickness", 1.6), ("least room up and down", 2.4)]);
    for (name, want) in [("board to the right wall", 1.5), ("part U1, up and down", 3.4), ("part C5, up and down", 1.9), ("part U9, up and down", 2.75), ("post P1, its hole", 0.2), ("opening USB, the plug reaches it", 1.), ("opening USB, room round the connector", 0.1)] {
        assert!((margin(&v, name) - want).abs() < 1e-6, "{name}: {} is not {want}", margin(&v, name));
    }
    // What goes to the mechanical design: the outline with its round corner, and the holes in the places of the housing.
    let dxf = std::fs::read_to_string(&out).expect("the drawing");
    let holes = statics::dxf::read(&dxf, &["HOLES".to_string()], None).expect("the holes").circles;
    assert_eq!((holes.len(), holes[0]), (3, ((6., 6.), 3.4)));
    let edge = statics::dxf::read(&dxf, &["BOARD".to_string()], None).expect("the outline").loops;
    assert_eq!(edge.len(), 1);
    // The corner is an arc of 5 mm about (97, 57).
    assert!(edge[0].iter().any(|p| p.0 > 97.1 && p.1 > 57.1 && ((p.0 - 97.).hypot(p.1 - 57.) - 5.).abs() < 1e-5));
    for (old, new, name) in [
        ("height 20 mm", "height 18 mm", "part C5, up and down"),
        ("height 12 mm", "height 8.4 mm", "part U1, up and down"),
        ("to 33 mm", "to 31.7 mm", "opening USB, room round the connector"),
        ("reach 2 mm", "reach 0.5 mm", "opening USB, the plug reaches it"),
        ("P1: x 6 mm", "P1: x 6.3 mm", "post P1, its hole"),
        // A rib over a place without parts: 6 mm, and the board ends at 6.6 mm.
        ("low roof =", "low roof = rib: x 82 mm to 92 mm, y 46 mm to 56 mm, height 6 mm\nlow roof =", "board, up and down"),
        ("z 5 mm", "z 2 mm", "part U9, up and down"),
        ("x 0 mm to 104 mm", "x 0 mm to 102.2 mm", "board to the right wall"),
    ] {
        let (code, v, _) = work("main.boardfit", &[(old, new)]);
        assert_eq!((result(&v, name), code), ("FAIL", 3), "{new}");
    }
    // Which way a part on the underside is turned differs between programs: near a post it is not called good or bad.
    let (_, v, _) = work("main.boardfit", &[("low roof", "post = P3: x 72 mm, y 38.5 mm, screw 3 mm, outside 6 mm\nlow roof")]);
    assert_eq!((result(&v, "part U9 to post P3"), result(&v, "post P3, its hole")), ("Not checked", "FAIL"));
    for (file, old, new, name) in [("main.emp", "SO8 MEM-4", "SO8 MEM-5", "part U9"), ("main.emp", "CAP C-22 MM 11", "CAP C-22 MM 0", "part C5"), ("main.emn", "BOTTOM PLACED", "BOTTOM UNPLACED", "part U9"), ("main.boardfit", "part J1", "part J2", "opening USB")] {
        let (code, v, _) = work(file, &[(old, new)]);
        assert_eq!((result(&v, name), code), ("Not checked", 5), "{new}");
    }
    for (file, old, new, word) in [("main.emn", ".END_PLACEMENT\n", "", "may be cut"), ("main.emn", "main MM", "main FURLONG", "is not MM or THOU"), ("main.emn", "0 0 60 0\n0 0 0 0\n", "0 0 60 0\n", "does not close"), ("main.emn", "BOARD_FILE 3.0", "LIBRARY_FILE 3.0", "no board file")] {
        let (code, _, err) = work(file, &[(old, new)]);
        assert!(code == 2 && err.contains(word), "{word}: {err}");
    }
}
