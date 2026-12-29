//! Job rows that were done in part and are done in full now, each through the command itself. The inputs are made up, and every
//! expected number was worked out by hand or with a sum of its own, as the lines beside it say.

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
    TempDir::new(&format!("p2-{}", CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

fn check<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name} in {v}"))
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    check(v, name)["result"].as_str().expect("a word")
}

fn told(v: &Value) -> String {
    v["lines"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

fn swap(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "there is no \"{old}\"");
    text.replace(old, new)
}

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).and_then(|x| x["value"].as_f64()).unwrap_or_else(|| panic!("no value {name} in {v}"))
}

/// Within this share of the number, or this much where the number is 0.
#[track_caller]
fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * if b == 0. { 1. } else { b.abs() }, "{a} is not {b}");
}

/// A file of these words in a folder of its own, through the command.
fn typed(command: &str, text: &str) -> (i32, Value, String) {
    let t = folder();
    let f = t.write("a.txt", text).to_string_lossy().into_owned();
    run(&[command, &f])
}

const TITLE: &str = "statics title block 1\npart number = WG-20\ntitle = Wedge\nrevision = A\nmaterial = 6061-T6, AMS 4027\nscale = 1:1\nprojection = third\nsheet = A2\ngeneral tolerance = ISO 2768-m\ndrafter = Ann Poe, 2026-12-20\nchecker = Bo Lund, 2026-12-21\napprover = Cy Dent, 2026-12-22\nchange = A: first issue, 2026-12-01, Ann Poe\nend of the title block\n";

fn round(x: f32, y: f32, r: f32, from: f32, to: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|k| { let a = (from + (to - from) * k as f32 / n as f32).to_radians(); (x + r * a.cos(), y + r * a.sin()) }).collect()
}

/// 60 x 40 x 20 mm: a slope of 30 deg from x 20, z 20 down to x 37.32, z 10, a corner of 5 mm at x 0, z 20, and a hole of 6 mm along y at x 10, z 8.
fn wedge() -> Vec<u8> {
    use quarter_solid::make::{one, sheet, stl};
    let mut outline: Vec<(f32, f32)> = vec![(0., 0.), (60., 0.), (60., 10.), (37.320_507, 10.), (20., 20.)];
    outline.extend(round(5., 15., 5., 90., 180., 8));
    let mut hole = round(10., 8., 3., 0., 360., 48);
    hole.pop();
    stl(&one("part", sheet(&outline, &[hole], [0., 20., 0.], [1., 0., 0.], [0., 0., 1.], 40.)), "part")
}

/// 20 mm wide for 30 mm, and then 30 mm wide for 20 mm, about x.
fn shaft() -> Vec<u8> {
    use quarter_solid::make::{one, stl, turn};
    stl(&one("part", turn(&[(0., 0.), (0., 10.), (30., 10.), (30., 15.), (50., 15.), (50., 0.)], 72)), "part")
}

/// The answer, and the DXF as lines of a layer and words with their places.
type Drawn = (i32, Value, String, Vec<(String, [f64; 4])>, Vec<String>);

fn drawn(part: &[u8], calls: Option<&str>) -> Drawn {
    let t = folder();
    let file = t.0.join("part.stl");
    std::fs::write(&file, part).expect("written");
    let title = t.write("a.title", TITLE).to_string_lossy().into_owned();
    let to = t.0.join("a.dxf").to_string_lossy().into_owned();
    let file = file.to_string_lossy().into_owned();
    let mut args = vec!["part-drawing", file.as_str(), "--title", title.as_str(), "--to", to.as_str()];
    let calls = calls.map(|c| t.write("a.callouts", &format!("statics callouts 1\n{c}\nend of the callouts\n")).to_string_lossy().into_owned());
    if let Some(c) = &calls {
        args.extend(["--callouts", c.as_str()]);
    }
    let (code, v, err) = run(&args);
    let text = std::fs::read_to_string(&to).unwrap_or_default();
    let l: Vec<&str> = text.lines().collect();
    let lines = l.windows(12).step_by(2).filter(|w| w[0] == "0" && w[1] == "LINE").map(|w| (w[3].to_string(), [5, 7, 9, 11].map(|i: usize| w[i].parse::<f64>().expect("a number")))).collect();
    let words = l.windows(12).step_by(2).filter(|w| w[0] == "0" && w[1] == "TEXT").map(|w| w[11].to_string()).collect();
    (code, v, err, lines, words)
}

/// Whether a line of the callouts ends at this place of the sheet.
fn ends_at(lines: &[(String, [f64; 4])], x: f64, y: f64) -> bool {
    lines.iter().any(|l| l.0 == "CALLOUTS" && (l.1[2] - x).hypot(l.1[3] - y) < 0.02)
}

const DATUMS: &str = "datum = A: on face z 0\ndatum = B: on face x 0\ndatum = C: on face y 0\n";

/// One tolerance on the wedge, with the three datums.
fn wedge_with(line: &str) -> Drawn {
    drawn(&wedge(), Some(&format!("{DATUMS}tolerance = T: {line}")))
}

/// It is drawn: a PASS, its line among those told, and each of these words on the sheet.
fn stands(d: &Drawn, says: &str, words: &[&str]) {
    assert_eq!((result(&d.1, "T, callout"), d.0), ("PASS", 0), "{}", d.1);
    assert!(told(&d.1).contains(&format!("[callout] T: {says}")), "{says}: {}", told(&d.1));
    for w in words {
        assert!(d.4.iter().any(|x| x == w), "{w}: {:?}", d.4);
    }
}

/// It does not belong to its feature: a FAIL with this reason, and nothing of it on the sheet.
fn wrong(d: &Drawn, zone: &str, why: &str) {
    assert_eq!((result(&d.1, "T, callout"), d.0), ("FAIL", 3), "{}", d.1);
    assert!(check(&d.1, "T, callout")["detail"].as_str().is_some_and(|x| x.contains(why)), "{}", d.1);
    assert!(!d.4.iter().any(|x| x.contains(zone)), "{:?}", d.4);
}

#[test]
fn row_25_leaning_faces_and_rounds_have_their_sizes() {
    let (code, v, err, _, words) = drawn(&wedge(), None);
    assert_eq!((result(&v, "every face has its size"), code), ("PASS", 0), "{err}");
    let all = told(&v);
    // 10 mm down over 10 / tan 30 = 17.32 mm: from 20 to 37.32.
    for size in ["front view, x 0", "front view, x 10", "front view, x 20", "front view, x 37.32", "front view, x 60", "front view, z 8", "front view, z 10", "front view, z 20", "top view, y 40", "front view, slant 30°", "front view, R5", "front view, Ø6 THRU"] {
        assert!(all.lines().any(|l| l == format!("[size] {size}")), "{size}: {all}");
    }
    // A corner that runs into two flat faces is placed by its radius: no size for its middle at 5 and 15 mm.
    assert!(!all.contains("x 5\n") && !all.contains("z 15\n"), "{all}");
    assert!(words.iter().any(|w| w == "30%%d") && words.iter().any(|w| w == "R5") && words.iter().any(|w| w == "%%c6 THRU"), "{words:?}");
    let (code, v, _, _, _) = drawn(&shaft(), None);
    assert_eq!((result(&v, "every face has its size"), code), ("PASS", 0));
    let all = told(&v);
    for size in ["right view, Ø20", "right view, Ø30", "front view, x 30", "front view, x 50", "right view, y 15", "right view, z 15"] {
        assert!(all.lines().any(|l| l == format!("[size] {size}")), "{size}: {all}");
    }
}

/// A slope of 14 degrees, from z 20 at x 20 down to z 10 at x 60: the edge at which it begins is a line of the top view, though the faces bend little there.
#[test]
fn row_25_the_edge_of_a_gentle_slope_is_drawn() {
    use quarter_solid::make::{one, sheet, stl};
    let part = stl(&one("part", sheet(&[(0., 0.), (60., 0.), (60., 10.), (20., 20.), (0., 20.)], &[], [0., 20., 0.], [1., 0., 0.], [0., 0., 1.], 40.)), "part");
    let (_, v, err, lines, _) = drawn(&part, None);
    assert!(told(&v).contains("front view, slant 14.04"), "{v}{err}");
    // Third angle, scale 1:1: the top view stands at (40, 138), and the edge at x 20 runs over all of its 40 mm.
    assert!(lines.iter().any(|(ink, l)| ink == "VISIBLE" && (l[0] - 60.).abs() < 0.02 && (l[2] - 60.).abs() < 0.02 && ((l[1] - l[3]).abs() - 40.).abs() < 0.02), "{lines:?}");
    assert!(v["notes"].to_string().contains("says no unit"), "{v}");
}

#[test]
fn row_32_form_tolerances_on_the_drawing() {
    let d = wedge_with("kind flatness, zone 0.05 mm, on face z 20");
    stands(&d, "flatness 0.05 on face z 20", &["0.05", "A", "B", "C"]);
    stands(&wedge_with("kind straightness, zone 0.02 mm, on face z 20"), "straightness 0.02 on face z 20", &["0.02"]);
    // Third angle, scale 1:1: the front view stands at (40, 88), so the middle of the hole is at (50, 96). The arrow touches it 3 mm away at 135 deg.
    for kind in ["circularity", "cylindricity"] {
        let d = wedge_with(&format!("kind {kind}, zone 0.01 mm, on hole y 10 8"));
        stands(&d, &format!("{kind} 0.01 on hole y 10 8"), &["0.01", "%%c6 THRU"]);
        assert!(ends_at(&d.3, 50. - 3. * 0.5f64.sqrt(), 96. + 3. * 0.5f64.sqrt()), "{:?}", d.3);
        // The size is over the frame, and not a second time beside the hole.
        assert_eq!(d.4.iter().filter(|w| *w == "%%c6 THRU").count(), 1);
    }
    // Form takes no datum, and belongs to its own sort of face.
    wrong(&wedge_with("kind flatness, zone 0.05 mm, datum A, on face z 20"), "0.05", "takes no datum");
    wrong(&wedge_with("kind circularity, zone 0.05 mm, on face z 20"), "0.05", "a hole or a round");
    wrong(&wedge_with("kind flatness, zone 0.05 mm, on hole y 10 8"), "0.05", "a flat face");
    // A face or a hole that the model does not have: nothing is written.
    for on in ["face z 19", "hole y 10 9", "holes y 7", "round y 6", "slant y 45"] {
        let d = wedge_with(&format!("kind flatness, zone 0.05 mm, on {on}"));
        assert!(d.0 == 2 && d.2.contains("the model has no") && d.4.is_empty(), "{on}: {}", d.2);
    }
}

#[test]
fn row_33_orientation_tolerances_on_the_drawing() {
    stands(&wedge_with("kind parallelism, zone 0.1 mm, datum A, on face z 20"), "parallelism 0.1 | A on face z 20", &["0.1"]);
    stands(&wedge_with("kind perpendicularity, zone 0.08 mm, datum A, on face x 60"), "perpendicularity 0.08 | A on face x 60", &["0.08"]);
    let d = wedge_with("kind angularity, zone 0.12 mm, angle 30 deg, datum A, on slant y 30");
    stands(&d, "angularity 0.12 | A on slant y 30", &["0.12", "30%%d"]);
    assert!(told(&d.1).contains("front view, slant 30° basic"), "{}", told(&d.1));
    // An axis square to its datum plane has a round zone, and may have a material condition; along a plane it has two planes.
    stands(&wedge_with("kind perpendicularity, zone 0.07 mm, at MMC, datum C, on hole y 10 8"), "perpendicularity Ø0.07 (M) | C on hole y 10 8", &["%%c0.07", "M"]);
    stands(&wedge_with("kind parallelism, zone 0.07 mm, datum A, on hole y 10 8"), "parallelism 0.07 | A on hole y 10 8", &["0.07"]);
    // The model has another angle than the callout says.
    wrong(&wedge_with("kind perpendicularity, zone 0.08 mm, datum A, on slant y 30"), "0.08", "the model has 30 deg");
    wrong(&wedge_with("kind angularity, zone 0.08 mm, angle 45 deg, datum A, on slant y 30"), "0.08", "the callout says 45");
    wrong(&wedge_with("kind parallelism, zone 0.08 mm, datum A, on face x 60"), "0.08", "parallelism is 0");
    wrong(&wedge_with("kind parallelism, zone 0.08 mm, on face z 20"), "0.08", "has to name a datum");
    wrong(&wedge_with("kind parallelism, zone 0.08 mm, datum A, on face z 0"), "0.08", "its own datum");
}

/// 60 x 40 x 10 mm with four holes of 6 mm along z, at 10 and 50 by 10 and 30.
fn plate() -> Vec<u8> {
    use quarter_solid::make::{one, sheet, stl};
    let holes: Vec<Vec<(f32, f32)>> = [(10., 10.), (50., 10.), (50., 30.), (10., 30.)].iter().map(|c| { let mut h = round(c.0, c.1, 3., 0., 360., 48); h.pop(); h }).collect();
    stl(&one("part", sheet(&[(0., 0.), (60., 0.), (60., 40.), (0., 40.)], &holes, [0., 0., 5.], [1., 0., 0.], [0., 1., 0.], 10.)), "part")
}

#[test]
fn row_34_a_position_tolerance_on_holes_and_a_pattern_on_the_drawing() {
    let start = "T, basic sizes start at its datums";
    let line = "tolerance = T: kind position, zone 0.2 mm, at MMC, datum A+B+C, on holes z 6";
    let d = drawn(&plate(), Some(&format!("{DATUMS}{line}")));
    stands(&d, "position Ø0.2 (M) | A | B | C on holes z 6", &["%%c0.2", "M", "4X %%c6 THRU", "A", "B", "C"]);
    assert_eq!(result(&d.1, start), "PASS");
    let all = told(&d.1);
    for size in ["top view, x 10 basic", "top view, x 50 basic", "top view, y 10 basic", "top view, y 30 basic", "front view, x 60", "top view, y 40"] {
        assert!(all.lines().any(|l| l == format!("[size] {size}")), "{size}: {all}");
    }
    // One hole by itself: only its own places are basic.
    let d = drawn(&plate(), Some(&format!("{DATUMS}{}", swap(line, "holes z 6", "hole z 10 30"))));
    stands(&d, "position Ø0.2 (M) | A | B | C on hole z 10 30", &["%%c6 THRU"]);
    let all = told(&d.1);
    assert!(all.lines().any(|l| l == "[size] top view, x 50") && all.lines().any(|l| l == "[size] top view, y 30 basic") && all.lines().any(|l| l == "[size] top view, y 30"), "{all}");
    // B on the far side: the sizes of the sheet do not start there.
    let d = drawn(&plate(), Some(&swap(&format!("{DATUMS}{line}"), "face x 0", "face x 60")));
    assert_eq!((result(&d.1, start), d.0), ("Not checked", 5));
    assert!(check(&d.1, start)["detail"].as_str().is_some_and(|x| x.contains("along x.")), "{}", d.1);
    wrong(&drawn(&plate(), Some(&format!("{DATUMS}{}", swap(line, "datum A+B+C, ", "")))), "0.2", "has to name a datum");
    wrong(&drawn(&plate(), Some(&format!("{DATUMS}{}", swap(line, "holes z 6", "face z 10")))), "0.2", "a hole or a round");
    let d = drawn(&plate(), Some(&format!("{DATUMS}{}", swap(line, "A+B+C", "A+D"))));
    assert!(d.0 == 2 && d.2.contains("no datum D"), "{}", d.2);
}

#[test]
fn row_35_profile_tolerances_on_the_drawing() {
    // Half outside and half inside unless it is said. The place x 37.32 is of the slope alone; its ends at z 20 and 10 lie on other faces, which keep their sizes.
    let d = wedge_with("kind profile of a surface, zone 0.3 mm, datum A+B+C, on slant y 30");
    stands(&d, "profile of a surface 0.3 | A | B | C on slant y 30", &["0.3"]);
    let all = told(&d.1);
    assert!(all.contains("slant 30° basic") && all.contains("front view, x 37.32 basic") && !all.contains("front view, z 10 basic"), "{all}");
    stands(&wedge_with("kind profile of a surface, zone 0.3 mm, outside 0.1 mm, datum A, on face z 20"), "profile of a surface 0.3 | A on face z 20", &["0.3", "U", "0.1"]);
    let d = wedge_with("kind profile of a line, zone 0.15 mm, on slant y 30");
    stands(&d, "profile of a line 0.15 on slant y 30", &["0.15"]);
    wrong(&wedge_with("kind profile of a surface, zone 0.3 mm, outside 0.4 mm, datum A, on face z 20"), "0.3", "to the whole zone");
    wrong(&wedge_with("kind flatness, zone 0.3 mm, outside 0.1 mm, on face z 20"), "0.3", "only a profile divides");
}

#[test]
fn row_36_runout_on_the_drawing() {
    let on = |line: &str| drawn(&shaft(), Some(&format!("datum = A: on round x 20\ndatum = B: on face x 0\ntolerance = T: {line}")));
    let d = on("kind total runout, zone 0.03 mm, datum A, on round x 30");
    stands(&d, "total runout 0.03 | A on round x 30", &["0.03", "%%c30", "A"]);
    // The right view: the front one is 50 mm wide from 40, and 30 mm of room is between them. The axis is 15 mm in and up; the rim of 15 mm at 135 deg.
    assert!(ends_at(&d.3, 120. + 15. - 15. * 0.5f64.sqrt(), 88. + 15. + 15. * 0.5f64.sqrt()), "{:?}", d.3);
    stands(&on("kind circular runout, zone 0.02 mm, datum A, on face x 50"), "circular runout 0.02 | A on face x 50", &["0.02"]);
    wrong(&on("kind circular runout, zone 0.02 mm, datum B, on round x 30"), "0.02", "about a datum axis");
    wrong(&on("kind circular runout, zone 0.02 mm, on round x 30"), "0.02", "has to name a datum");
    // The hole of the wedge does not turn about anything there.
    let d = drawn(&plate(), Some("datum = A: on hole z 10 10\ntolerance = T: kind circular runout, zone 0.02 mm, datum A, on hole z 50 30"));
    wrong(&d, "0.02", "does not turn about");
}

#[test]
fn row_27_a_drawing_released_by_signatures_of_named_people() {
    let t = folder();
    let at = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    // `release` answers in words.
    let go = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("release").args(args).output().expect("statics runs");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    t.write("frame.pdf", "a drawing");
    let mut list = String::from("statics signers 1\n");
    for (name, file, may) in [("Ann Poe", "ann.key", "make"), ("Bo Lund", "bo.key", "check"), ("Cy Dent", "cy.key", "check + approve")] {
        let (code, said) = go(&["new-key", &at(file), "--by", name]);
        assert_eq!(code, 0, "{said}");
        let line = said.lines().find(|l| l.starts_with("signer = ")).expect("the line for the list");
        list += &(swap(line, "make + check + approve", may) + "\n");
    }
    let (ann, bo, cy) = (at("ann.key"), at("bo.key"), at("cy.key"));
    assert_eq!(go(&["new-key", &ann, "--by", "Ann Poe"]).0, 2, "a key is never written over");
    let signers = t.write("team.signers", &format!("{list}end of the signers\n")).to_string_lossy().into_owned();
    let r = at("frame-B.release");
    assert_eq!(go(&["new", &r, "--revision", "B", "--key", &ann, "frame.pdf"]).0, 0);
    assert_eq!(go(&["check-off", &r, "--key", &ann]).0, 2, "the author");
    assert_eq!(go(&["check-off", &r, "--key", &bo, "--by", "Cy Dent"]).0, 2, "the key of another");
    assert_eq!(go(&["check-off", &r, "--key", &bo]).0, 0);
    assert_eq!(go(&["status", &r, "--signers", &signers]).0, 5, "signed so far, and not released");
    let half = std::fs::read_to_string(&r).expect("read");
    assert_eq!(go(&["approve", &r, "--key", &cy]).0, 0);
    let (code, said) = go(&["status", &r, "--signers", &signers]);
    assert!(code == 0 && said.contains("approved by Cy Dent on") && said.matches("(signed)").count() == 3 && said.contains("[PASS] every step is signed by one who may take it"), "{said}");
    let whole = std::fs::read_to_string(&r).expect("read");
    // A step that is typed under the name of Cy, in the right order and with a right seal, passes for a typed record and not for a signed one.
    let line = "approved\tCy Dent\t2026-12-24";
    let typed = |body: &str, line: &str| format!("{body}{line}\t{}\n", quarter_report::sha256(format!("{body}{line}").as_bytes()));
    let forged = t.write("forged.release", &typed(&half, line)).to_string_lossy().into_owned();
    assert_eq!(go(&["status", &forged]).0, 0);
    let (code, said) = go(&["status", &forged, "--signers", &signers]);
    assert!(code == 3 && said.contains("[FAIL] approved by Cy Dent is not signed"), "{said}");
    // The signature of Bo put under the approval of Cy: it is over other words.
    let stolen = half.lines().last().and_then(|l| l.split('\t').find(|f| f.starts_with("signed "))).expect("a signature").to_string();
    let forged = t.write("stolen.release", &typed(&half, &format!("{line}\t{stolen}"))).to_string_lossy().into_owned();
    let (code, said) = go(&["status", &forged]);
    assert!(code == 2 && said.contains("the signature does not fit"), "{said}");
    // Every seal made anew after the sum of the drawing was changed: the first signature no longer fits.
    let sum = quarter_report::sha256(b"a drawing");
    let mut body = String::from("statics release 1\n");
    for l in whole.lines().skip(1) {
        let said = l.rsplit_once('\t').expect("a seal").0.replace(&sum, &quarter_report::sha256(b"another"));
        body = typed(&body, &said);
    }
    let other = t.write("other.release", &body).to_string_lossy().into_owned();
    let (code, said) = go(&["status", &other]);
    assert!(code == 2 && said.contains("the signature does not fit"), "{said}");
    // Someone who may not approve, one whose key is on no list, and one key under another name.
    for (old, new, why) in [("may check + approve", "may check", "may not do this step: approved"), ("Cy Dent", "Di Moss", "signed with the key of Di Moss")] {
        let few = t.write("few.signers", &std::fs::read_to_string(&signers).expect("read").replace(old, new)).to_string_lossy().into_owned();
        let (code, said) = go(&["status", &r, "--signers", &few]);
        assert!(code == 3 && said.contains(why), "{why}: {said}");
    }
    let two: String = list.lines().filter(|l| !l.contains("Cy Dent")).map(|l| format!("{l}\n")).collect();
    let few = t.write("two.signers", &format!("{two}end of the signers\n")).to_string_lossy().into_owned();
    let (code, said) = go(&["status", &r, "--signers", &few]);
    assert!(code == 3 && said.contains("a key that is not on the list"), "{said}");
    // The drawing itself changed after the release.
    t.write("frame.pdf", "another");
    let (code, said) = go(&["status", &r, "--signers", &signers]);
    assert!(code == 3 && said.contains("frame.pdf was changed"), "{said}");
}

/// The wedge as a PDF drawing made here, on a sheet of 594 x 420 mm.
fn drawing_pdf(t: &TempDir, name: &str) -> Vec<u8> {
    let part = t.0.join("part.stl");
    std::fs::write(&part, wedge()).expect("written");
    let title = t.write("a.title", TITLE).to_string_lossy().into_owned();
    let to = t.0.join(name);
    assert_eq!(run(&["part-drawing", &part.to_string_lossy(), "--title", &title, "--to", &to.to_string_lossy()]).0, 0);
    std::fs::read(&to).expect("the drawing")
}

/// A PDF of two pages whose table of places is a stream and whose second page is turned by 90 degrees, with a word on each.
fn streamed_pdf() -> Vec<u8> {
    let mut out = b"%PDF-1.5\n".to_vec();
    let mut places: Vec<usize> = vec![];
    let page = |more: &str, text: usize| format!("<< /Type /Page /Parent 2 0 R /MediaBox [10 20 810 620] {more} /Resources << /Font << /F1 5 0 R >> >> /Contents {text} 0 R >>");
    let words = |t: &str| format!("<< /Length {} >>\nstream\n{t}\nendstream", t.len());
    for body in ["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(), page("", 6), page("/Rotate 90", 7), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(), words("BT /F1 10 Tf 110 120 Td (ONE) Tj ET"), words("BT /F1 10 Tf 0 1 -1 0 110 120 Tm (TWO) Tj ET")] {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", places.len()).bytes());
    }
    let start = out.len();
    let rows: String = places.iter().chain([&start]).map(|p| format!("01{p:08x}00")).collect();
    out.extend(format!("8 0 obj\n<< /Type /XRef /Size 9 /W [1 4 1] /Index [1 8] /Root 1 0 R /Filter /ASCIIHexDecode /Length {} >>\nstream\n{rows}\nendstream\nendobj\nstartxref\n{start}\n%%EOF\n", rows.len()).bytes());
    out
}

#[test]
fn row_239_pdf_drawings_carry_the_marking_on_every_page() {
    let t = folder();
    let package = t.0.join("package");
    std::fs::create_dir_all(&package).expect("a folder");
    let drawing = drawing_pdf(&t, "wedge.pdf");
    std::fs::write(package.join("wedge.pdf"), &drawing).expect("written");
    std::fs::write(package.join("two.pdf"), streamed_pdf()).expect("written");
    std::fs::write(package.join("wedge.stl"), wedge()).expect("written");
    let deck = "statics export marking 1\nfolder = package\ndecided = Ann Poe, export officer, 2026-12-20, from CLASS-7\nstatement = S1: Export needs a licence (see CLASS-7).\nfile = wedge.pdf: class 9E610.a; statement S1\nfile = two.pdf: class 9E610.a; statement S1\nfile = wedge.stl: class 9E610.a; statement S1\nend of the marking\n";
    let f = t.write("a.marking", deck).to_string_lossy().into_owned();
    let (code, v, _) = run(&["export-mark", &f]);
    assert_eq!((result(&v, "wedge.pdf"), result(&v, "two.pdf"), result(&v, "wedge.stl"), code), ("FAIL", "FAIL", "FAIL", 3));
    let out = t.0.join("out");
    let (code, v, err) = run(&["export-mark", &f, "--to", &out.to_string_lossy()]);
    assert_eq!(code, 0, "{v}{err}");
    let mark = "EXPORT CONTROLLED: 9E610.a. Export needs a licence (see CLASS-7).";
    let read = |name: &str| std::fs::read(out.join(name)).expect("a marked copy");
    // What was in the file is still there, byte for byte, and every word that was read before is read again.
    let marked = read("wedge.pdf");
    assert!(marked.starts_with(&drawing) && marked.len() > drawing.len());
    let (before, after) = (statics::pdf::read(&drawing).expect("a PDF"), statics::pdf::read(&marked).expect("a PDF"));
    assert_eq!((after.len(), after[0].cells.len(), after[0].unread), (1, before[0].cells.len() + 1, 0));
    assert!(before[0].cells.iter().all(|c| after[0].cells.iter().any(|d| d.text == c.text && (d.x - c.x).abs() < 1e-6 && (d.y - c.y).abs() < 1e-6)));
    // Half an inch from the left, and from the top: 420 mm are 1190.551 points, less 36, less the line of 10 and 2 up from its foot.
    let c = after[0].cells.iter().find(|c| c.text == mark).expect("the marking");
    assert!((c.x - 36.).abs() < 1e-3 && (c.y - (1190.551 - 36. - 10. + 2.)).abs() < 0.01, "{c:?}");
    let two = statics::pdf::read(&read("two.pdf")).expect("a PDF");
    assert_eq!(two.len(), 2);
    // The second page is turned, so it is read 600 wide and 800 high: its marking is as upright there as on the first.
    for (page, word, high) in [(0, "ONE", 600.), (1, "TWO", 800.)] {
        let p: &statics::pdf::Page = &two[page];
        assert!(p.cells.iter().any(|c| c.text == word), "{p:?}");
        let c = p.cells.iter().find(|c| c.text == mark).expect("the marking");
        assert!((c.x - 36.).abs() < 1e-3 && (c.y - (high - 44.)).abs() < 1e-3 && c.end > c.x + 100., "{c:?}");
    }
    // The numbers of the new table point at the objects.
    let text = String::from_utf8_lossy(&marked).into_owned();
    let start: usize = text.rsplit("startxref\n").next().and_then(|s| s.lines().next()).and_then(|s| s.parse().ok()).expect("a place");
    assert!(marked[start..].starts_with(b"xref\n"));
    let table = String::from_utf8_lossy(&marked[start + 5..]).into_owned();
    let rows: Vec<&str> = table.split("trailer").next().expect("the table").lines().collect();
    assert_eq!(rows.len(), 8, "the font, the start, the words and the page");
    for r in rows.chunks(2) {
        let id = r[0].split(' ').next().expect("a number");
        let at: usize = r[1][..10].parse().expect("a place");
        assert!(marked[at..].starts_with(format!("{id} 0 obj").as_bytes()), "{r:?}");
    }
    // The STL has the same part in it.
    let part = |b: &[u8]| quarter_solid::read("wedge.stl", b).expect("a part");
    assert_eq!((part(&read("wedge.stl")).points, read("wedge.stl").len()), (part(&wedge()).points, wedge().len()));
    assert!(read("wedge.stl").starts_with(mark.as_bytes()));
    // The copies need nothing more, and one of them listed as free is a contradiction.
    std::fs::remove_file(out.join("marking-list.csv")).expect("removed");
    let again = t.write("b.marking", &swap(deck, "folder = package", "folder = out")).to_string_lossy().into_owned();
    assert_eq!(run(&["export-mark", &again]).0, 0);
    let free = t.write("c.marking", &swap(&swap(deck, "folder = package", "folder = out"), "two.pdf: class 9E610.a; statement S1", "two.pdf: class none")).to_string_lossy().into_owned();
    let (code, v, _) = run(&["export-mark", &free]);
    assert_eq!((result(&v, "two.pdf"), code), ("FAIL", 3));
    // A PDF without a table of places, and a picture, are not called marked.
    std::fs::write(package.join("two.pdf"), String::from_utf8_lossy(&streamed_pdf()).replace("startxref", "startxxxx")).expect("written");
    let (code, v, _) = run(&["export-mark", &f, "--to", &t.0.join("out2").to_string_lossy()]);
    assert_eq!((result(&v, "two.pdf"), result(&v, "wedge.pdf"), code), ("Not checked", "PASS", 5));
}

/// One page of 800 x 600 points with these words, size 10, and a table of places as most programs write it.
fn paper(words: &[(f64, f64, &str)]) -> Vec<u8> {
    let text: String = words.iter().map(|(x, y, t)| format!("BT /F1 10 Tf {x} {y} Td ({t}) Tj ET\n")).collect();
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places: Vec<usize> = vec![];
    for body in ["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 800 600] >>".into(), "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(), format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len())] {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", places.len()).bytes());
    }
    let start = out.len();
    out.extend(b"xref\n0 6\n0000000000 65535 f \n");
    places.iter().for_each(|p| out.extend(format!("{p:010} 00000 n \n").bytes()));
    out.extend(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").bytes());
    out
}

#[test]
fn row_134_first_article_from_a_pdf_drawing() {
    // \261, \330 and \260 are plus or minus, the diameter and the degree.
    let words = [(100., 500., "50 \\2610.1"), (300., 450., "4X \\3306.6"), (100., 400., "30\\260"), (300., 350., "0.05"), (345., 350., "A"), (100., 300., "BREAK EDGES"), (500., 50., "SCALE 1:1")];
    let deck = "statics first article 1\npart number = 4711-20\npart name = invented plate\nrevision = C\nserial number = 001\nreport number = FAI-9\ndrawing = plate.pdf\ndrawing unit = mm\nleave out = title block: page 1, box 0.55 0.85 1 1\nread = 4: kind flatness, from 0 mm, to 0.05 mm\ncounted by eye = 5\ngeneral length = 0.2 mm\ngeneral angle = 0.5 deg\nmaterial = 7075-T6: certificate C-88\nresults = results.csv\nsigned = Ann Poe, 2026-12-20\nend of the first article\n";
    let results = "number,value,unit,instrument,nonconformance\n1,50.04,mm,caliper 7,\n2,6.63,mm,pins,\n2,6.64,mm,pins,\n2,6.61,mm,pins,\n2,6.70,mm,pins,\n3,30.2,deg,protractor 1,\n4,0.04,mm,CMM,\n5,pass,,by eye,\nend of the results\n";
    let t = folder();
    std::fs::write(t.0.join("plate.pdf"), paper(&words)).expect("written");
    let ask = |deck: &str, results: &str, more: &[&str]| {
        t.write("results.csv", results);
        let f = t.write("a.fai", deck).to_string_lossy().into_owned();
        let mut args = vec!["first-article", f.as_str()];
        args.extend(more);
        run(&args)
    };
    let out = t.0.join("out");
    let (code, v, err) = ask(deck, results, &["--to", &out.to_string_lossy()]);
    assert_eq!(code, 0, "{v}{err}");
    let spare = |v: &Value, name: &str| check(v, name)["margin"].as_f64().expect("a margin");
    // 50.1 - 50.04; 6.8 - 6.70 with the general 0.2; 30.5 - 30.2 with the general 0.5; 0.05 - 0.04.
    for (name, want) in [("1 50 ±0.1", 0.06), ("2 4X ⌀6.6", 0.1), ("3 30°", 0.3), ("4 0.05", 0.01)] {
        assert!((spare(&v, name) - want).abs() < 1e-9, "{name}: {}", spare(&v, name));
    }
    let third = std::fs::read_to_string(out.join("3-characteristics.csv")).expect("the table");
    // 100 of 600 points from the top.
    assert!(third.contains("0.17\",length,") && third.contains("flatness") && third.contains("6.4 to 6.8 mm"), "{third}");
    // The seven words are where they were, and five numbers are beside them. The first one stands left of its size: 20 points before it.
    let pages = statics::pdf::read(&std::fs::read(out.join("ballooned.pdf")).expect("the drawing")).expect("a PDF");
    assert_eq!((pages.len(), pages[0].cells.len()), (1, 12));
    let one = pages[0].cells.iter().find(|c| c.text == "1").expect("the first balloon");
    assert!((one.x - (80. - 2.78)).abs() < 0.01 && (one.y - 500.).abs() < 0.01, "{one:?}");
    assert!((1..=5).all(|n| pages[0].cells.iter().filter(|c| c.text == n.to_string()).count() == 1));
    // Too large, and it needs a nonconformance.
    assert_eq!(ask(deck, &swap(results, "4,0.04", "4,0.06"), &[]).0, 3);
    // Nobody said what the 0.05 with its datum letter is: it is not taken for a length of 0.05 +- 0.2.
    let (code, v, _) = ask(&swap(deck, "read = 4: kind flatness, from 0 mm, to 0.05 mm\n", ""), results, &[]);
    assert_eq!((result(&v, "4 0.05"), code), ("Not checked", 5));
    // A person counts one more than is read, or does not count.
    let count = "as many as a person counts";
    let (code, v, _) = ask(&swap(deck, "by eye = 5", "by eye = 6"), results, &[]);
    assert_eq!((result(&v, count), code), ("FAIL", 3));
    let (code, v, _) = ask(&swap(deck, "counted by eye = 5\n", ""), results, &[]);
    assert_eq!((result(&v, count), code), ("Not checked", 5));
    // A basic size is not inspected, and the title block counts when it is not left out.
    let (_, v, _) = ask(&swap(deck, "counted by eye", "read = 3: kind basic\ncounted by eye"), results, &[]);
    assert!(told(&v).contains("3 30°: 30° [basic, held by its frame]"), "{v}");
    let (code, v, _) = ask(&swap(deck, "leave out = title block: page 1, box 0.55 0.85 1 1\n", ""), results, &[]);
    assert_eq!((result(&v, "6 SCALE 1:1"), code), ("Not checked", 3));
    let (code, _, err) = ask(&swap(deck, "drawing unit = mm\n", ""), results, &[]);
    assert!(code == 2 && err.contains("does not say its unit"), "{err}");
}

/// 1000 x 600 mm between centre lines, mitered round, with a bar in the middle that butts.
fn frame(profiles: &str, round: &str, middle: &str) -> String {
    format!("statics frame 1\ndensity = 7850 kg/m3\nstock length = 2 m\nsaw cut = 3 mm\n{profiles}\nnode = A: 0 0 0\nnode = B: 1000 0 0\nnode = C: 1000 600 0\nnode = D: 0 600 0\nnode = E: 500 0 0\nnode = F: 500 600 0\nmember = bottom: from A miter, to B miter, profile {round}, up 0 0 1\nmember = right: from B miter, to C miter, profile {round}, up 0 0 1\nmember = top: from C miter, to D miter, profile {round}, up 0 0 1\nmember = left: from D miter, to A miter, profile {round}, up 0 0 1\nmember = middle: from E butt, to F butt, profile {middle}, up 0 0 1\nend of the frame\n")
}

/// The lengths and the welds of round tubes come from the crossing of two cylinders, worked by a sum of its own over the wall.
#[test]
fn row_13_welded_frames_of_round_tube_angle_channel_and_i_sections() {
    use std::f64::consts::{PI, SQRT_2};
    let tubes = "profile = T40: shape round tube, width 40 mm, wall 3 mm\nprofile = T30: shape round tube, width 30 mm, wall 2 mm";
    let (code, v, err) = typed("frame", &frame(tubes, "T40", "T30"));
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "bottom, sawn length"), 1040., 1e-12);
    // The longest points of the cope stand sqrt(20^2 - 15^2) = 13.2288 mm from the axis of the other tube, at both ends.
    close(value(&v, "middle, sawn length"), 600. - 2. * 175f64.sqrt(), 1e-9);
    assert!(told(&v).contains("coped to 40 mm round"), "{v}");
    // Pi (20^2 - 17^2) along 3200 mm; pi (15^2 - 13^2) along 600 less twice the mean of 17.24136 over the wall.
    close(value(&v, "mass"), (PI * 111. * 3200. + PI * 56. * (600. - 2. * 17.241_363_7)) * 7.85e-6, 1e-5);
    // A wider tube on a narrower one, a flat bar on a round tube, and a miter of the two are not cut from here.
    let wide = frame(tubes, "T30", "T40");
    assert!(typed("frame", &wide).2.contains("no wider"));
    let flat = format!("{tubes}\nprofile = SQ30: width 30 mm, height 30 mm, wall 2 mm");
    assert!(typed("frame", &frame(&flat, "T40", "SQ30")).2.contains("only a round one"));

    // An angle of 50 x 50 x 5 with its open side outwards: 475 mm2, and the middle of the material (250 x 25 + 225 x 2.5) / 475 = 14.3421 mm from its back,
    // so 10.6579 inside of the line, where the miters at 45 deg make it shorter by as much at each end.
    let angle = "profile = L50: shape angle, width 50 mm, height 50 mm, wall 5 mm";
    let text = frame(angle, "L50", "L50");
    let (code, v, err) = typed("frame", &text);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "bottom, sawn length"), 1050., 1e-12);
    close(value(&v, "middle, sawn length"), 550., 1e-12);
    let off = 25. - (250. * 25. + 225. * 2.5) / 475.;
    close(value(&v, "mass"), 475. * (3200. - 8. * off + 550.) * 7.85e-6, 1e-9);
    // Round the outline of 200 mm: 100 of it runs along the slant and is longer by sqrt 2; two members share each weld. The middle has 200 at each end.
    close(value(&v, "length of the welds"), 4. * (100. + 100. * SQRT_2) + 400., 1e-9);
    assert!(told(&v).contains("long on one side, long at the open side"), "{v}");
    // With its open side inwards nothing can be butted against it, and one that is turned over does not meet its neighbour.
    let inwards = text.replace("up 0 0 1", "up 0 0 -1");
    let (code, _, err) = typed("frame", &inwards);
    assert!(code == 2 && err.contains("an open side"), "{err}");
    let (code, _, err) = typed("frame", &swap(&text, "from B miter, to C miter, profile L50, up 0 0 1", "from B miter, to C miter, profile L50, up 0 0 -1"));
    assert!(code == 2 && err.contains("mirror image"), "{err}");

    // By themselves: U 80 x 45 with 6 and 8 mm has 2 x 45 x 8 + 64 x 6 = 1104 mm2, I 100 x 55 with 4.1 and 5.7 mm has 2 x 55 x 5.7 + 88.6 x 4.1 = 990.26 mm2, and a round bar of 20 mm 100 pi.
    for (shape, area) in [("channel, width 45 mm, height 80 mm, web 6 mm, flange 8 mm", 1104.), ("I, width 55 mm, height 100 mm, web 4.1 mm, flange 5.7 mm", 990.26), ("round bar, width 20 mm", 100. * PI)] {
        let one = format!("statics frame 1\ndensity = 7850 kg/m3\nstock length = 2 m\nsaw cut = 3 mm\nprofile = P: shape {shape}\nnode = A: 0 0 0\nnode = B: 1000 0 0\nmember = bar: from A free, to B free, profile P, up 0 0 1\nend of the frame\n");
        let (code, v, err) = typed("frame", &one);
        assert_eq!(code, 0, "{err}");
        close(value(&v, "mass"), area * 1000. * 7.85e-6, 1e-9);
    }
    // An I section may be butted against its flange, 100 mm high: 600 - 100 = 500, and not against the hollow beside its web.
    let i = "profile = I100: shape I, width 55 mm, height 100 mm, web 4.1 mm, flange 5.7 mm";
    let lying = frame(i, "I100", "I100").replace("profile I100, up 0 0 1\nmember = right", "profile I100, up 0 1 0\nmember = right").replace("bottom: from A miter, to B miter", "bottom: from A free, to B free").replace("top: from C miter, to D miter, profile I100, up 0 0 1", "top: from C free, to D free, profile I100, up 0 1 0").replace("member = right: from B miter, to C miter, profile I100, up 0 0 1\n", "").replace("member = left: from D miter, to A miter, profile I100, up 0 0 1\n", "");
    let (code, v, err) = typed("frame", &lying);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "middle, sawn length"), 500., 1e-12);
    let (code, _, err) = typed("frame", &lying.replace("up 0 1 0", "up 0 0 1"));
    assert!(code == 2 && err.contains("an open side"), "{err}");
    // A size that the shape does not have, and one that is missing.
    let (code, _, err) = typed("frame", &frame("profile = X: shape round tube, width 40 mm, height 30 mm, wall 3 mm", "X", "X"));
    assert!(code == 2 && err.contains("has no height"), "{err}");
    let (code, _, err) = typed("frame", &frame("profile = X: shape channel, width 45 mm, height 80 mm, web 6 mm", "X", "X"));
    assert!(code == 2 && err.contains("\"flange\" is missing"), "{err}");
}

/// The hand sums: with h = r the roots are 1, so C1 to C4 are the plain sums of their three numbers; x = 2 h / D = 0.2.
#[test]
fn row_63_factors_of_grooves_flat_bars_cross_holes_and_keyseats() {
    let ask = |shape: &str, load: &str, sizes: &str| typed("kt", &format!("statics kt 1\nshape = {shape}\nload = {load}\n{sizes}\nnominal stress = 100 MPa\nnominal section = {}\nallowable stress = 400 MPa\nsafety factor = 1\nend of the notch\n", if shape.starts_with("hole") || shape == "keyseat" { "gross" } else { "net" }));
    let factor = |v: &Value| value(v, "peak stress") / 100.;
    // 50 to 40 mm: h = 5 mm. A radius of 5 mm gives h / r = 1, one of 1.25 mm gives 4.
    let one = "large size = 50 mm\nsmall size = 40 mm\nradius = 5 mm";
    // Tension: 3.004 - 5.963 x 0.2 + 6.825 x 0.04 - 2.893 x 0.008.
    let (code, v, err) = ask("grooved shaft", "tension", one);
    assert_eq!((result(&v, "peak stress"), code), ("PASS", 0), "{err}");
    close(factor(&v), 2.061256, 1e-9);
    // Bending at h / r = 4, the root is 2: 4.817 - 11.669 x 0.2 + 14.531 x 0.04 - 6.773 x 0.008.
    close(factor(&ask("grooved shaft", "bending", &swap(one, "radius = 5", "radius = 1.25")).1), 3.010256, 1e-9);
    // Torsion: 2 - 3.555 x 0.2 + 4.898 x 0.04 - 2.365 x 0.008.
    close(factor(&ask("grooved shaft", "torsion", one).1), 1.466, 1e-9);
    // A flat bar: 1.97 - 0.384 x 0.2 - 1.018 x 0.04 + 0.43 x 0.008, and in bending 1.986 - 1.934 x 0.2 + 0.911 x 0.04 + 0.044 x 0.008.
    close(factor(&ask("stepped flat bar", "tension", one).1), 1.85592, 1e-9);
    close(factor(&ask("stepped flat bar", "bending", one).1), 1.635992, 1e-9);
    // With hardly any wide part left out, at x near 1, every fit comes back to 1: that is how the sign of the last number was found.
    let deep = "large size = 100 mm\nsmall size = 0.2 mm\nradius = 49.9 mm";
    for (shape, load) in [("grooved shaft", "tension"), ("grooved shaft", "bending"), ("grooved shaft", "torsion"), ("stepped flat bar", "tension"), ("stepped flat bar", "bending")] {
        close(factor(&ask(shape, load, deep).1), 1., 0.04);
    }
    // A hole of 5 mm across a bar of 50: 3 + 0.427 x 0.1 + 11.357 x 0.01, and in bending 3 - 0.625 + 0.41 - 0.045. A tiny one has the 3 of a wide plate.
    let hole = "large size = 50 mm\nhole diameter = 5 mm";
    close(factor(&ask("hole across a shaft", "tension", hole).1), 3.15627, 1e-9);
    close(factor(&ask("hole across a shaft", "bending", hole).1), 2.74, 1e-9);
    close(factor(&ask("hole across a shaft", "bending", &swap(hole, "= 5 mm", "= 0.01 mm")).1), 3., 1e-3);
    // With a bore of half the outside: 3 + (0.427 - 3.385 + 5.6745 - 2.08375) x 0.1 + (11.357 + 7.8325 - 15.23225 + 5.187625) x 0.01.
    close(factor(&ask("hole across a shaft", "tension", &format!("{hole}\nbore = 25 mm")).1), 3. + 0.063275 + 0.09144875, 1e-9);
    let key = "large size = 50 mm\nradius = 1 mm";
    close(factor(&ask("keyseat", "bending", key).1), 2.14, 1e-12);
    close(factor(&ask("keyseat", "torsion", key).1), 3., 1e-12);
    // Outside of the fits nothing is made up.
    for (shape, load, sizes) in [("grooved shaft", "tension", swap(one, "radius = 5", "radius = 0.05")), ("stepped flat bar", "bending", swap(one, "radius = 5", "radius = 0.2")), ("hole across a shaft", "bending", swap(hole, "= 5 mm", "= 21 mm")), ("keyseat", "bending", swap(key, "radius = 1", "radius = 0.5"))] {
        let (code, v, err) = ask(shape, load, &sizes);
        assert_eq!((result(&v, "peak stress"), code), ("Not checked", 5), "{shape}: {err}");
    }
    let (code, _, err) = ask("stepped flat bar", "torsion", one);
    assert!(code == 2 && err.contains("tension or bending"), "{err}");
}

/// The reaction of a main gear, 372.605775 kN, is the one that row 200 works by hand in rows_r5b_a.rs. The rest is by hand from it and the sizes of the sample:
/// 15 m of wheel base, 7 m of track, the cg 3 m high and 2 to 1 m ahead of the main wheels, 72500 kg (710.982125 kN) at the ramp.
#[test]
fn row_200_landing_and_ground_loads_with_nothing_left_to_another_report() {
    let sample = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/r5b/jet.ground")).expect("the sample");
    let text = swap(&sample, "other cases shown in = invented report 7\n", "rolling mass of a main gear = 120 kg\nradius of gyration = 0.35 m\nrolling radius = 0.55 m\ntouchdown speed = 75 m/s\ntime to the largest load = 0.12 s\ntail down angle = 12 deg\nsteering torque = 20 kNm\nnose gear torque limit = 25 kNm\n");
    let (code, v, err) = typed("ground-loads", &text);
    assert_eq!(code, 0, "{v}{err}");
    let checks = v["checks"].as_array().expect("checks");
    assert!(!checks.iter().any(|c| c["check"] == "cases not worked here"), "{v}");
    for (name, want) in [
        // 745.21155 x (2 + 0.75) / 15, and a quarter of it.
        ("nose gear, three point landing, 25.479(c)(2), vertical", 136.622118),
        ("nose gear, three point landing, 25.479(c)(2), drag", 34.1555294),
        // 710.982125 x (2 + 1.2) / (15 + 1.2); half of the rest; 0.8 of that; times 3.5 / 15.
        ("nose gear, one-sided braking, cg forward, 25.499(b), vertical", 140.440914),
        ("main gear, one-sided braking, cg forward, 25.499(b), vertical", 285.270606),
        ("main gear, one-sided braking, cg forward, 25.499(b), drag", 228.216485),
        ("nose gear, one-sided braking, cg forward, 25.499(b), side", 53.2505131),
        // The same with 1 m: 710.982125 x 2.2 / 16.2.
        ("nose gear, one-sided braking, cg aft, 25.499(b), vertical", 96.5531281),
        // sqrt(2 x 120 x 0.35^2 x 75 x 0.8 x 372605.775 / 0.12) / 0.55, under 0.8 x 372.6 = 298.1.
        ("spin-up drag of a main gear", 134.561484),
        // cos 12 = 0.9781476, sin 12 = 0.2079117.
        ("main gear, tail-down landing, no drag, 25.481, vertical", 364.463445),
        ("main gear, tail-down landing, no drag, 25.481, drag", 77.4690968),
        ("main gear, tail-down landing, spin-up, 25.481, vertical", 392.440351),
        ("main gear, tail-down landing, spin-up, 25.481, drag", 54.1518962),
        ("main gear, tail-down landing, spring-back, 25.481, vertical", 336.486540),
        ("main gear, tail-down landing, spring-back, 25.481, drag", 209.090090),
        ("nose gear, steering, 25.499(e), torque", 20.),
    ] {
        close(value(&v, name), want, 1e-7);
    }
    // Heavy wheels: the drag stops at 0.8 of the vertical load.
    close(value(&typed("ground-loads", &swap(&text, "= 120 kg", "= 1200 kg")).1, "spin-up drag of a main gear"), 298.084621, 1e-7);
    // A limit of each new case that is passed, and one that is not there.
    let (code, v, _) = typed("ground-loads", &swap(&text, "nose gear torque limit = 25 kNm", "nose gear torque limit = 19 kNm"));
    assert_eq!((result(&v, "nose gear, torque"), code), ("FAIL", 3));
    // Without what a case needs it is named, and nothing passes for it.
    for (old, says) in [("tail down angle = 12 deg\n", "tail-down landing"), ("steering torque = 20 kNm\n", "steering torque")] {
        let (code, v, _) = typed("ground-loads", &swap(&text, old, ""));
        assert_eq!((result(&v, "cases not worked here"), code), ("Not checked", 5));
        assert!(check(&v, "cases not worked here")["detail"].as_str().is_some_and(|d| d.contains(says)), "{v}");
    }
    let (code, _, err) = typed("ground-loads", &swap(&text, "rolling radius = 0.55 m\n", ""));
    assert!(code == 2 && err.contains("spin-up needs all of"), "{err}");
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

/// The answer to a model on two meshes of the bar, in bricks.
fn fe(coarse: [usize; 3], fine: [usize; 3], text: &str) -> (i32, Value, String) {
    let t = folder();
    t.write("a.inp", &bar(coarse[0], coarse[1], coarse[2], true));
    t.write("b.inp", &bar(fine[0], fine[1], fine[2], true));
    let f = t.write("a.fe", &format!("statics fe 1\nmesh unit = mm\nmesh = a.inp\nfiner mesh = b.inp\n{text}\nend of the model\n")).to_string_lossy().into_owned();
    run(&["fe", &f])
}

#[test]
fn row_92_heat_through_time_and_radiation() {
    let (hot, end) = ("highest temperature", "lowest temperature at the end");
    // Steel at 20 C whose one end is at 100 C from the start: after 300 s, a t / L^2 = 0.382166, the series of the slab gives 60.3354 C at the far end.
    let warm = "job = heat\nconductivity = 50 W/m/K\ndensity = 7850 kg/m3\nheat capacity = 500 J/kg/K\ntime = 300 s\nstart = 20 C\nsteps = 60\ntemperature = plane x 0 mm: 100 C\nmost temperature = 110 C";
    let (code, v, err) = fe([8, 1, 1], [16, 1, 1], warm);
    assert_eq!((result(&v, hot), code), ("PASS", 0), "{v}{err}");
    assert!((value(&v, end) - 60.3354).abs() < 0.3, "{}", value(&v, end));
    close(value(&v, hot), 100., 1e-3);
    assert!(told(&v).contains("[after 300 s]"), "{v}");
    // The highest temperature is that of all the time: a hot part that cools has it at the start, and the limit holds for it.
    let cools = swap(&swap(&swap(warm, "start = 20 C", "start = 150 C"), "plane x 0 mm: 100 C", "plane x 0 mm: 20 C"), "= 110 C", "= 140 C");
    let (code, v, _) = fe([8, 1, 1], [16, 1, 1], &cools);
    assert_eq!((result(&v, hot), code), ("FAIL", 3));
    close(value(&v, hot), 150., 1e-3);
    assert!(value(&v, "highest temperature at the end") < 100., "{v}");
    // A bar that conducts so well that it is of one temperature, 500 C, radiates to the cold of space from its 42 cm2: 1 / T^3 = 1 / 773.15^3 + 3 e s A t / (rho V c), 177.849 C after 600 s.
    let space = "job = heat\nconductivity = 4000 W/m/K\ndensity = 7850 kg/m3\nheat capacity = 500 J/kg/K\ntime = 600 s\nstart = 500 C\nsteps = 60\nradiation = plane x 0 mm: emissivity 0.8, -273.15 C\nradiation = plane x 100 mm: emissivity 0.8, -273.15 C\nradiation = plane y 0 mm: emissivity 0.8, -273.15 C\nradiation = plane y 10 mm: emissivity 0.8, -273.15 C\nradiation = plane z 0 mm: emissivity 0.8, -273.15 C\nradiation = plane z 10 mm: emissivity 0.8, -273.15 C\nmost temperature = 510 C";
    let (code, v, err) = fe([3, 1, 1], [6, 2, 2], space);
    assert_eq!(code, 0, "{v}{err}");
    assert!((value(&v, "highest temperature at the end") - 177.849).abs() < 0.5, "{v}");
    // Steady: 500 C at one end, and the other end radiates to 20 C: 50 (773.15 - T) / 0.1 = 0.8 s (T^4 - 293.15^4) at T = 472.6078 C, with 1.369612 W through 1 cm2.
    let steady = "job = heat\nconductivity = 50 W/m/K\ntemperature = plane x 0 mm: 500 C\nradiation = plane x 100 mm: emissivity 0.8, 20 C\nmost temperature = 510 C";
    let (code, v, err) = fe([4, 1, 1], [8, 2, 2], steady);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "lowest temperature"), 472.607_754, 1e-6);
    close(value(&v, "heat that comes in at set temperatures"), 1.369_612_3, 1e-5);
    // Few steps for a fast change do not pass, whatever the number says.
    let (code, v, _) = fe([8, 1, 1], [16, 1, 1], &swap(&swap(warm, "steps = 60", "steps = 5"), "most temperature", "change allowed = 0.1 percent\nmost temperature"));
    assert_eq!((result(&v, hot), code), ("Not checked", 5));
    for (old, new, word) in [("start = 20 C\n", "", "start"), ("heat capacity = 500 J/kg/K\n", "", "heat capacity"), ("steps = 60", "steps = 2", "steps")] {
        let (code, _, err) = fe([8, 1, 1], [16, 1, 1], &swap(warm, old, new));
        assert!(code == 2 && err.contains(word), "{word}: {err}");
    }
    let (code, _, err) = fe([4, 1, 1], [8, 2, 2], &swap(steady, "emissivity 0.8", "emissivity 1.8"));
    assert!(code == 2 && err.contains("at most 1"), "{err}");
}

/// The bar of row 93, held at one end, whose first mode is at 817.7 Hz. The tip has 1.566 times the push of that mode, and a damping of 2 percent makes it 25 times as large.
#[test]
fn row_93_the_answer_to_shaking() {
    let base = "job = response\nE = 200 GPa\nnu = 0.3\ndensity = 7850 kg/m3\nfix = plane x 0 mm: x y z\ndamping = 2 percent\nmodes = 6\nstress away from = plane x 0 mm, 25 mm\nallowable stress = 100 MPa\nsafety factor = 1.5\nmost deflection = 1 mm\nmost acceleration = 200 G\nchange allowed = 10 percent";
    let ask = |more: &str| fe([8, 2, 2], [16, 3, 3], &format!("{base}\n{more}"));
    let (stress, far, fast) = ("largest von Mises stress", "largest deflection", "largest acceleration");
    let (code, v, err) = ask("shake = z 1 G from 20 Hz to 2000 Hz");
    assert_eq!(code, 0, "{v}{err}");
    // 1.566 x 9806.65 / (2 x 0.02 x (2 pi 817.72)^2) = 0.014544 mm, and 1.566 x 25 = 39.1 G beside the 1 G of the support, a quarter turn off.
    close(value(&v, far), 0.014_544, 0.02);
    close(value(&v, fast), 39.16, 0.02);
    // 25 mm from the support the bending is 0.6578 of that at it, where it is E h / 2 x 351.6 / m2 x the deflection: 3.36 MPa.
    close(value(&v, stress), 3.363, 0.05);
    assert!(told(&v).contains("817.7 Hz"), "{v}");
    // Far under the first mode it stands still: rho A a L^4 / (8 E I) = 5.774e-4 mm, 1 percent more for shear, and 1 G.
    let (_, v, _) = ask("shake = z 1 G from 5 Hz to 10 Hz");
    close(value(&v, far), 5.83e-4, 0.02);
    close(value(&v, fast), 1., 0.01);
    // Even noise of 0.01 G2/Hz: Miles' rule sqrt(pi / 2 x 817.72 x 25 x 0.01) = 17.92 G, times 1.566 is 28.06 G against the support, 0.010425 mm, three times that is told.
    let noise = "random = z: 20 0.01, 2000 0.01";
    let (code, v, err) = ask(noise);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, far), 3. * 0.010_425, 0.03);
    // The stress goes with the deflection, as in the one mode: 3.363 / 0.014544 MPa for each mm.
    close(value(&v, stress), 3. * 0.010_425 * 3.363 / 0.014_544, 0.06);
    // Four times the noise is twice the answer.
    close(value(&ask("random = z: 20 0.04, 2000 0.04").1, far), 2. * value(&v, far), 1e-6);
    let tight = |old: &str, new: &str| fe([8, 2, 2], [16, 3, 3], &format!("{}\n{noise}", swap(base, old, new)));
    assert_eq!(tight("acceleration = 200 G", "acceleration = 50 G").0, 3);
    assert_eq!(tight("= 100 MPa", "= 5 MPa").0, 3);
    assert_eq!(tight("= 1 mm", "= 0.02 mm").0, 3);
    // Modes that do not reach over the shaking, both sorts at once, and no damping.
    let (code, _, err) = tight("modes = 6", "modes = 2");
    assert!(code == 2 && err.contains("more modes"), "{err}");
    let (code, _, err) = ask(&format!("{noise}\nshake = z 1 G from 20 Hz to 2000 Hz"));
    assert!(code == 2 && err.contains("one of shake and random"), "{err}");
    let (code, _, err) = tight("damping = 2 percent\n", "");
    assert!(code == 2 && err.contains("damping"), "{err}");
}

/// Two bodies of an engine in one STEP file: a bracket of 50 x 60 x 40 mm from (120, 30, -20), and a tank of 20 mm whose top is at z 100.
fn engine() -> String {
    use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
    let put = |piece: usize, at: [f64; 3]| Put { piece, at, z: [0., 0., 1.], x: [1., 0., 0.] };
    boxes(&[Piece { name: "bracket", size: [50., 60., 40.], density: None }, Piece { name: "tank", size: [20., 20., 20.], density: None }], &[Group { name: "engine", puts: vec![put(0, [120., 30., -20.]), put(1, [190., 140., 100.])] }])
}

#[test]
fn row_23_a_tube_routed_clear_of_the_model() {
    // From (0, 0, 0) along x to 200, up y to 150, and up z to the tank at 100. The tube of 10 mm passes the bracket, which ends at x 170, with 200 - 5 - 170 = 25 mm.
    let route = "statics route 1\noutside diameter = 10 mm\nbend radius = 25 mm\nmin bend radius = 20 mm\nmin straight = 15 mm\nmin clearance = 5 mm\npoint = 0 mm; 0 mm; 0 mm\npoint = 200 mm; 0 mm; 0 mm\npoint = 200 mm; 150 mm; 0 mm\npoint = 200 mm; 150 mm; 100 mm\nmodel = engine.step\nends in = tank\nend of the route\n";
    let ask = |text: &str| {
        let t = folder();
        t.write("engine.step", &engine());
        let f = t.write("a.route", text).to_string_lossy().into_owned();
        run(&["route", &f])
    };
    let (code, v, err) = ask(route);
    assert_eq!((result(&v, "clearance to bracket"), code), ("PASS", 0), "{v}{err}");
    assert!((check(&v, "clearance to bracket")["margin"].as_f64().expect("a margin") - 20.).abs() < 1e-6, "{v}");
    assert!(told(&v).contains("tank: the tube is fastened to it"), "{v}");
    // Nobody said that it ends there: it touches the tank.
    let (code, v, _) = ask(&swap(route, "ends in = tank\n", ""));
    assert_eq!((result(&v, "clearance to tank"), result(&v, "clearance to bracket"), code), ("FAIL", "PASS", 3));
    // 26 mm are asked for, and a route through the bracket.
    assert_eq!(result(&ask(&swap(route, "min clearance = 5 mm", "min clearance = 26 mm")).1, "clearance to bracket"), "FAIL");
    assert_eq!(result(&ask(&route.replace("point = 200 mm;", "point = 150 mm;")).1, "clearance to bracket"), "FAIL");
    // All of it inside of the material touches no face.
    let within = "point = 130 mm; 40 mm; 0 mm\npoint = 160 mm; 40 mm; 0 mm\n";
    let from = route.find("point").expect("a point");
    let to = route.find("model").expect("the model");
    let (code, v, _) = ask(&format!("{}{within}{}", &route[..from], &route[to..]));
    assert_eq!((result(&v, "clearance to bracket"), code), ("FAIL", 3), "{v}");
    assert_eq!(result(&ask(&swap(route, "min clearance = 5 mm\n", "")).1, "clearance to bracket"), "Not checked");
    let (code, _, err) = ask(&swap(route, "ends in = tank", "ends in = tanks"));
    assert!(code == 2 && err.contains("no body \"tanks\""), "{err}");
}

#[test]
fn row_18_an_assembly_of_real_parts() {
    use quarter_solid::make::{one, sheet, stl};
    let flat = |outline: &[(f32, f32)], holes: &[Vec<(f32, f32)>], thick: f32| stl(&one("part", sheet(outline, holes, [0., 0., 0.], [1., 0., 0.], [0., 1., 0.], thick)), "part");
    let circle = |r: f32| { let mut c = round(0., 0., r, 0., 360., 64); c.pop(); c };
    let arm = |long: f32| flat(&[(-5., -5.), (long, -5.), (long, 5.), (-5., 5.)], &[circle(4.)], 4.);
    // A frame of 100 x 100 mm with a window of 90 x 90, in which an arm of 35 mm turns about a pin of 7.9 mm in its hole of 8.
    let window = vec![(-45f32, -45f32), (45., -45.), (45., 45.), (-45., 45.)];
    let ring = flat(&[(-50., -50.), (50., -50.), (50., 50.), (-50., 50.)], &[window], 4.);
    let text = "statics assembly 1\nground = base\nplace = base.mid: at 0 0 0, z 0 0 1, x 1 0 0\nplace = pin.axis: at 0 0 0, z 0 0 1, x 1 0 0, width 7.9 mm\nplace = arm.hub: at 0 0 0, z 0 0 1, x 1 0 0, width 8 mm\nplace = ring.mid: at 0 0 0, z 0 0 1, x 1 0 0\njoint = J0: kind fixed, on base.mid, part pin.axis\njoint = J1: kind hinge, on pin.axis, part arm.hub\njoint = J2: kind fixed, on base.mid, part ring.mid\ndrive = J1: 0 deg to 360 deg in 24\nmodel = pin: pin.stl\nmodel = arm: arm.stl\nmodel = ring: ring.stl\nend of the assembly\n";
    let ask = |text: &str, long: f32, wide: f32| {
        let t = folder();
        for (name, bytes) in [("pin.stl", flat(&circle(wide / 2.), &[], 10.)), ("arm.stl", arm(long)), ("ring.stl", ring.clone())] {
            std::fs::write(t.0.join(name), bytes).expect("written");
        }
        let f = t.write("a.assembly", text).to_string_lossy().into_owned();
        let to = t.0.join("all.stl");
        let (code, v, err) = run(&["assembly", &f, "--to", &to.to_string_lossy()]);
        (code, v, err, std::fs::read(&to).unwrap_or_default())
    };
    let clear = "parts keep clear of each other";
    let (code, v, err, all) = ask(text, 35., 7.9);
    // The box of the ring holds the arm and the pin whole: only their faces show that they are clear.
    assert_eq!((result(&v, clear), code), ("PASS", 0), "{v}{err}");
    assert_eq!((result(&v, "arm.hub is on a round face of its model"), result(&v, "pin.axis is on a round face of its model")), ("PASS", "PASS"));
    assert!((check(&v, "J1, pin in its hole")["margin"].as_f64().expect("a margin") - 0.1).abs() < 1e-9, "{v}");
    // The assembly as one file: all triangles of the three parts, 100 mm across.
    let count = |b: &[u8]| (b.len() - 84) / 50;
    assert_eq!(count(&all), count(&flat(&circle(3.95), &[], 10.)) + count(&arm(35.)) + count(&ring));
    let m = quarter_solid::read("all.stl", &all).expect("a model");
    assert_eq!(m.points.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p[0]), r.1.max(p[0]))), (-50., 50.));
    // An arm of 47 mm runs into the frame where it starts.
    let (code, v, _, _) = ask(text, 47., 7.9);
    assert_eq!((result(&v, clear), code), ("FAIL", 3));
    assert!(check(&v, clear)["detail"].as_str().is_some_and(|d| d.contains("arm and ring (J1 at 0 deg)")), "{v}");
    // A pin of 8.2 mm does not go in, and a place that is not where its hole is, or not of its width, is seen.
    let (code, v, _, _) = ask(&swap(text, "width 7.9 mm", "width 8.2 mm"), 35., 8.2);
    assert_eq!((result(&v, "J1, pin in its hole"), code), ("FAIL", 3));
    for (old, new) in [("width 8 mm", "width 9 mm"), ("arm.hub: at 0 0 0", "arm.hub: at 1 0 0")] {
        let (code, v, _, _) = ask(&swap(text, old, new), 35., 7.9);
        assert_eq!((result(&v, "arm.hub is on a round face of its model"), code), ("FAIL", 3), "{new}");
    }
    let (code, _, err, _) = ask(&swap(text, "model = arm: arm.stl\n", ""), 35., 7.9);
    assert!(code == 2 && err.contains("no model to look it up in"), "{err}");
}
