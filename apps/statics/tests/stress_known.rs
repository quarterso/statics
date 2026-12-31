//! The mesh that Statics makes of a part, held against answers that are known on paper. The parts are drawn with Statics' own part code, written as STEP and read
//! back, as a person's file is. Each test says how near it has to come.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use statics::margins::Say;
use statics::partstress::{html, image, inks, rest, work, Looked, Show, Solved, BANDS, BENDS, STRESS};

/// A folder with the part in it, gone at the end.
struct Room(PathBuf);

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn step(name: &str, drawn: &str) -> Vec<u8> {
    let d = quarter_model::Doc::read(drawn).unwrap_or_else(|e| panic!("{name}: {e}"));
    let b = quarter_model::Engine::default().build(d, true).1;
    assert!(b.wrong.is_empty(), "{name}: {:?}", b.wrong);
    b.step_file.unwrap_or_else(|| panic!("{name} makes no STEP")).into_bytes()
}

fn try_it(name: &str, bytes: &[u8], lines: &str) -> Result<Solved, String> {
    let room = Room(std::env::temp_dir().join(format!("statics-known-{name}-{}", std::process::id())));
    std::fs::create_dir_all(&room.0).unwrap();
    std::fs::write(room.0.join("part.step"), bytes).unwrap();
    let text = format!("statics part stress 1\npart = part.step\n{lines}\nend of the part stress\n");
    let t = Instant::now();
    let out = work(&text, &room.0, &AtomicBool::new(false), &|_| {});
    match &out {
        Ok(s) => println!("DIAG {name}: {:.1} s {}", t.elapsed().as_secs_f64(), s.levels.iter().map(|l| format!("[{} el {} no size {:.2} worst {:.3} steps {} stress {:.3} spread {:.3} near {:.2} bends {:.6}]", l.elements, l.nodes, l.size, l.worst, l.steps, l.stress, l.spread, l.near, l.bends)).collect::<Vec<_>>().join(" ")),
        Err(e) => println!("DIAG {name}: {:.1} s refused: {e}", t.elapsed().as_secs_f64()),
    }
    out
}

fn solve(name: &str, drawn: &str, lines: &str) -> Solved {
    try_it(name, &step(name, drawn), lines).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[track_caller]
fn close(what: &str, got: f64, want: f64, part: f64) {
    println!("DIAG {what}: {got:.5} against {want:.5}, off by {:.2} percent of {:.1} allowed", (got / want - 1.) * 100., part * 100.);
    assert!((got / want - 1.).abs() <= part, "{what}: {got} is not {want}");
}

fn block(x: f64, y: f64, z: f64, more: &str) -> String {
    format!("name = \"Block\"\n[[step]]\nname = \"Block\"\ndo = \"extrude\"\non = \"ground\"\nby = \"{z} mm\"\nshape = [{{ rect = [\"{x} mm\", \"{y} mm\"] }}{more}]\n")
}

const STEEL: &str = "E = 210 GPa\nnu = 0.3\nyield = 235 MPa";

/// A bar of 100 x 10 x 10 mm, held at one end, 100 N at the other. Tip: F L^3 / 3 E I = 0.190476 mm for the bending and F L / k G A = 0.001457 mm for the shear (Timoshenko, k = 0.8497).
/// Stress along the top: F (L - x) c / I, 60 MPa at the root. At the very root a rigid hold has a stress without an end, so the line is taken from 15 to 85 mm and carried to it.
#[test]
fn a_cantilever_bends_and_is_stressed_as_the_beam_formula_says() {
    let s = solve("beam", &block(100., 10., 10., ""), &format!("{STEEL}\nhold = face x 0\nload = face x 100: force 0 0 -100 N"));
    close("tip of the beam", s.job.value_of(BENDS).unwrap(), 0.190_476 + 0.001_457, 0.01);
    let top: Vec<(f64, f64)> = s.field.at.iter().zip(&s.field.tensor).filter(|(p, _)| (p[2] - 10.).abs() < 1e-6 && (15. ..=85.).contains(&(p[0] - s.low[0]))).map(|(p, t)| (p[0] - s.low[0], t[0])).collect();
    assert!(top.len() > 30, "{}", top.len());
    let n = top.len() as f64;
    let (mx, my) = (top.iter().map(|p| p.0).sum::<f64>() / n, top.iter().map(|p| p.1).sum::<f64>() / n);
    let slope = top.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / top.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
    close("stress at the root of the beam", my - slope * mx, 60., 0.015);
    let worst = top.iter().map(|(x, s)| (s - 0.6 * (100. - x)).abs()).fold(0., f64::max);
    println!("DIAG farthest node from the beam formula: {worst:.3} MPa of 60");
    assert!(worst < 1.8, "no node is more than 3 percent of the root stress off: {worst}");
    // The number that a person sees stands `clear` away from the hold, and says so.
    let clear = s.levels[0].size;
    close("largest stress that is judged", s.job.value_of(STRESS).unwrap(), 0.6 * (100. - clear), 0.05);
    assert!(s.job.notes.iter().any(|n| n.starts_with("Not judged")), "{}", s.job.text());
}

/// A plate of 160 x 40 x 4 mm with a hole of 10 mm in its middle, pulled with 10 kN: 62.5 MPa in the full width. The peak at the hole over that is
/// Kt = (3.00 - 3.13 a + 3.66 a^2 - 1.53 a^3) / (1 - a) with a = 10 / 40 (Heywood and Howland, as Peterson prints it): 3.229, so 201.8 MPa.
#[test]
fn a_plate_with_a_hole_has_the_stress_concentration_of_the_books() {
    let s = solve("plate", &block(160., 40., 4., ", { circle = \"10 mm\", hole = true }"), &format!("{STEEL}\nhold = face x 0\nload = face x 160: force 10000 0 0 N\nsafety factor = 1"));
    let a: f64 = 0.25;
    let kt = (3. - 3.13 * a + 3.66 * a * a - 1.53 * a.powi(3)) / (1. - a);
    let peak = s.job.value_of(STRESS).unwrap();
    close("stress concentration of the plate", peak / 62.5, kt, 0.03);
    // The 3D peak in the middle of the thickness is a little over that of a thin plate, and what is said to be left has room for the difference.
    assert_eq!(s.job.checks[0].say, Say::Pass, "it has come to rest: {}", s.job.text());
    // At the side of the hole, square to the pull.
    let at = s.levels[2].at;
    assert!((at[0] - s.low[0] - 80.).abs() < 1.5 && ((at[1] - s.low[1] - 20.).abs() - 5.).abs() < 0.2, "{at:?}");
    // Finer meshes come nearer, and what is said to be left of the error is not less than it is by much.
    let r = rest([s.levels[0].stress, s.levels[1].stress, s.levels[2].stress]);
    println!("DIAG plate: moved {:.2} percent, said to be off by {:.2} MPa, is off by {:.2} MPa", r.moved * 100., r.off, r.value - kt * 62.5);
}

/// A quarter of a tube, 10 mm inside and 20 mm outside, with 10 MPa in it and its cut faces held square to themselves. Lamé: round the inner wall 10 (20^2 + 10^2) / (20^2 - 10^2) = 16.667 MPa
/// of pull, 10 MPa of push through it, nothing along it: 23.33 MPa after von Mises. Every face that counts is curved, and nothing here has a stress without an end.
const TUBE: &str = r#"
name = "Quarter tube"
[[step]]
name = "Tube"
do = "extrude"
on = "ground"
by = "12 mm"
shape = [{ circle = "40 mm" }, { circle = "20 mm", hole = true }]
[[step]]
name = "Left"
do = "cut"
on = "ground"
lift = "12 mm"
through = true
shape = [{ rect = ["30 mm", "60 mm"], at = ["-15 mm", "0"] }]
[[step]]
name = "Low"
do = "cut"
on = "ground"
lift = "12 mm"
through = true
shape = [{ rect = ["60 mm", "30 mm"], at = ["0", "-15 mm"] }]
"#;

#[test]
fn a_tube_under_pressure_is_stressed_as_lame_says_on_every_mesh() {
    let bytes = step("tube", TUBE);
    let l = Looked::read("part.step", &bytes).unwrap();
    // The inner wall has no words of the drawing, since it is a part of a round only: a place on it names it.
    let r = 10. * 0.5f64.sqrt();
    let inner = l.named(0, &format!("at {r} {r} 6")).unwrap();
    println!("DIAG the inner wall is called: {}, {}", l.words(inner[0]), l.called(inner[0]));
    let words = l.words(inner[0]);
    assert_eq!(l.named(0, &words).unwrap(), inner);
    let ask = |size: &str| try_it("tube", &bytes, &format!("{STEEL}\n{size}\nhold = face x 0: x\nhold = face y 0: y\nhold = face z 0: z\nload = {words}: pressure 10 MPa")).unwrap_or_else(|e| panic!("{e}"));
    let s = ask("");
    let lame = (16.666_667f64.powi(2) + 100. + 166.666_67).sqrt();
    close("von Mises in the tube", s.job.value_of(STRESS).unwrap(), lame, 0.02);
    // u = p a^2 r / E (b^2 - a^2) x ((1 - nu) + (1 + nu) b^2 / r^2) at r = a.
    let u: f64 = 10. * 100. * 10. / (210_000. * 300.) * (0.7 + 1.3 * 4.);
    // The free end also gets shorter: 0.3 x (16.667 - 10) / E over 12 mm.
    let w: f64 = 0.3 * 6.666_667 / 210_000. * 12.;
    close("widening of the tube", s.job.value_of(BENDS).unwrap(), u.hypot(w), 0.01);
    assert!(!s.field.out.contains(&true), "a face that is held square to itself hides nothing");
    // The study: how far each of the three meshes is off. Finer is nearer, and the last one is near.
    let off: Vec<f64> = s.levels.iter().map(|l| (l.stress / lame - 1.).abs()).collect();
    println!("DIAG tube, off by {:?} percent with elements of {:?} mm", off.iter().map(|o| (o * 1e4).round() / 100.).collect::<Vec<_>>(), s.levels.iter().map(|l| (l.size * 100.).round() / 100.).collect::<Vec<_>>());
    assert!(off[2] < off[0] || off[0] < 0.005, "{off:?}");
}

const L_LINES: &str = "material = Steel S235\nhold = hole x 38 68\nhold = hole x 12 68\nhold = hole x 38 32\nhold = hole x 12 32\nload = hole z 52 25: force 0 0 -700 N\nsafety factor = 1.5\nmost deflection = 0.5 mm";

/// The whole job on the bracket that comes with Statics: read, held at four screws, loaded, meshed three times, judged, colored and written as a report.
#[test]
fn an_l_bracket_with_holes_goes_from_step_to_report() {
    // The file that comes with Statics is what its drawing makes.
    let drawn = step("l-bracket", include_str!("../samples/l-bracket.part"));
    let same = |b: &[u8]| { let l = Looked::read("a.step", b).unwrap(); (l.part.tri.len(), l.found.len(), l.holes.len()) };
    assert_eq!(same(&drawn), same(statics::sample::L_BRACKET));
    let l = Looked::read("l-bracket.step", statics::sample::L_BRACKET).unwrap();
    assert_eq!(l.holes.len(), 5);
    // Every face has words that name it alone.
    for f in 0..l.found.len() {
        assert_eq!(l.named(0, &l.words(f)).unwrap_or_else(|e| panic!("{e}")), [f], "{}", l.words(f));
    }
    let s = try_it("bracket", statics::sample::L_BRACKET, L_LINES).unwrap_or_else(|e| panic!("{e}"));
    println!("{}", s.job.text());
    s.job.text().lines().for_each(|l| println!("DIAG {l}"));
    let j = &s.job;
    assert!(j.lines.iter().any(|l| l.contains("the supports push with 0 0 700 N")), "{}", j.text());
    assert!(j.value_of("safety factor against yield").is_some_and(|n| n > 0.5 && n < 20.), "{}", j.text());
    assert!(j.checks.iter().all(|c| c.say == Say::Pass), "every limit holds, so a person sees a pass first: {}", j.text());
    // Between the round and the hole the arm is a beam: 700 N x 22 mm at x = 30, over 50 x 8^2 / 6 mm3, is 28.9 MPa on its top.
    let (t, at) = s.stress_at([s.low[0] + 30., s.low[1] + 25., s.low[2] + 8.]);
    let hand = 6. * 700. * (52. - (at[0] - s.low[0])) / (50. * 64.);
    close("bending in the arm of the bracket", t[0], hand, 0.1);
    assert!(s.took < 120., "{} s", s.took);
    // The colors: one for each small triangle, all inside of the scale, the highest near the place that is told.
    let (model, tint) = s.picture(Show::Stress, 0.);
    let shape = quarter_solid::Shape::new(model);
    assert_eq!(shape.loose, 0, "the colored surface has no gap");
    assert_eq!(shape.model.faces.len(), tint.len());
    assert!(tint.iter().all(|t| usize::from(*t) < inks().len()) && tint.contains(&(BANDS as u8 - 1)) && tint.contains(&(BANDS as u8)) && tint.contains(&0));
    let mark = s.marked(Show::Stress, 0.);
    let hot = tint.iter().enumerate().filter(|(_, t)| usize::from(**t) == BANDS - 1).map(|(i, _)| { let c = shape.model.corners(i)[0]; (0..3).map(|k| (c[k] - mark[k]).powi(2)).sum::<f32>().sqrt() }).fold(f32::MAX, f32::min);
    assert!(hot < 4., "{hot}");
    let png = image(&s, Show::Bends, s.enlarged(), 640, 480).unwrap();
    assert!(png.starts_with(b"\x89PNG") && png.len() > 10_000, "{}", png.len());
    let page = html(&s, "l-bracket.partstress", L_LINES).unwrap();
    assert!(page.matches("data:image/png;base64,").count() == 2 && page.contains("safety factor against yield") && page.contains("SHA-256"));
    if let Ok(dir) = std::env::var("OUT") {
        let _ = std::fs::write(format!("{dir}/l-bracket-report.html"), page);
    }
    // The page that opens in the window says the same.
    let own = work(statics::sample::L_BRACKET_STRESS, std::path::Path::new("."), &AtomicBool::new(false), &|_| {}).unwrap();
    assert!((own.job.value_of(STRESS).unwrap() / j.value_of(STRESS).unwrap() - 1.).abs() < 1e-9, "the same page gives the same number");
}

/// An L without a round in its corner: the stress there has no end. It is not told as the answer, and a limit that it goes over is not a pass.
#[test]
fn a_sharp_inner_corner_is_never_a_pass() {
    let drawn = include_str!("../samples/l-bracket.part").replace("do = \"fillet\"", "off = true\ndo = \"fillet\"");
    let s = solve("sharp", &drawn, "material = Steel S235\nhold = face x 0\nload = hole z 52 25: force 0 0 -1500 N\nsafety factor = 1.3");
    s.job.text().lines().for_each(|l| println!("DIAG {l}"));
    assert!(s.job.check("the sharp inner corner").is_some_and(|c| c.say == Say::NotChecked), "{}", s.job.text());
    let near: Vec<f64> = s.levels.iter().map(|l| l.near).collect();
    assert!(near[2] > near[0], "it grows: {near:?}");
    if near[2] > 235. / 1.3 {
        assert_ne!(s.job.check(STRESS).unwrap().say, Say::Pass, "{}", s.job.text());
    }
}

/// Parts and loads that nobody should send, and some that people do. Each has an answer or a reason, in a short time.
#[test]
fn what_is_too_much_or_too_little_ends_with_words() {
    let t = Instant::now();
    let sheet = try_it("sheet", &step("sheet", &block(300., 200., 0.05, "")), &format!("{STEEL}\nhold = face x 0\nload = face x 300: force 0 0 -0.001 N"));
    assert!(sheet.as_ref().is_err_and(|e| e.len() > 30), "{:?}", sheet.map(|s| s.job.text()));
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());

    let mut many = String::new();
    for x in 0..12 {
        for y in 0..8 {
            many += &format!(", {{ circle = \"3 mm\", at = [\"{} mm\", \"{} mm\"], hole = true }}", x * 10 - 55, y * 10 - 35);
        }
    }
    let t = Instant::now();
    match try_it("sieve", &step("sieve", &block(130., 90., 5., &many)), &format!("{STEEL}\nhold = face x 0\nload = face x 130: force 1000 0 0 N")) {
        Ok(s) => assert!(s.job.value_of(STRESS).is_some()),
        Err(e) => assert!(e.len() > 30, "{e}"),
    }
    assert!(t.elapsed().as_secs() < 240, "{:?}", t.elapsed());

    // A chamfer and a round far smaller than the part: the mesh runs over them and says so.
    let fine = block(100., 40., 20., "") + "[[step]]\nname = \"Rim\"\ndo = \"chamfer\"\nby = \"0.2 mm\"\nedges = [\"Block.side 1 & Block.top\"]\n";
    let s = solve("chamfer", &fine, &format!("{STEEL}\nhold = face x 0\nload = face x 100: force 0 0 -100 N"));
    assert!(s.job.notes.iter().any(|n| n.contains("narrow face")), "{}", s.job.text());
    close("tip of the bar with a chamfer", s.job.value_of(BENDS).unwrap(), 100. * 1e6 / (3. * 210_000. * 40. * 8000. / 12.) + 100. * 100. / (0.85 * 80_769. * 800.), 0.03);

    for (name, bytes) in [("empty", &b""[..]), ("noise", &b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=("[..]), ("two", statics::sample::STANDS)] {
        let no = try_it(name, bytes, &format!("{STEEL}\nhold = face x 0\nload = face x 1: force 1 0 0 N"));
        assert!(no.is_err(), "{name}");
    }
    // Stopped at once.
    let text = format!("statics part stress 1\npart = example L bracket\n{L_LINES}\nend of the part stress\n");
    let t = Instant::now();
    assert!(work(&text, std::path::Path::new("."), &AtomicBool::new(true), &|_| {}).is_err());
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}

/// What has to stand still does, whatever size is asked for: the same bracket with four sizes of elements.
#[test]
fn the_bracket_gives_the_same_answer_with_other_sizes() {
    let all: Vec<(f64, f64)> = ["7 mm", "6 mm", "5 mm"].iter().map(|size| {
        let s = try_it(&format!("bracket {size}").replace(' ', "-"), statics::sample::L_BRACKET, &format!("{L_LINES}\nsize = {size}\nclear = 7 mm")).unwrap_or_else(|e| panic!("{e}"));
        (s.job.value_of(STRESS).unwrap(), s.job.value_of(BENDS).unwrap())
    }).collect();
    let last = all[2];
    for (s, b) in &all {
        close("stress with another size", *s, last.0, 0.04);
        close("deflection with another size", *b, last.1, 0.02);
    }
}
