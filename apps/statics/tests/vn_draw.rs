//! Row 197: the V-n diagram as a drawing, `statics vn FILE.vn --svg DRAWING.svg`, and the one layout that the window draws too.
//! Two worked examples, both made up here (no real aircraft data is on this machine), with the formulas of vn.rs, which are from memory.
//! Their numbers were worked apart from the app with python3 (the digits below are python's):
//!   1. The light aircraft of tests/vn.rs: 700 Pa, 1.225 kg/m3, CLmax 1.6 and 1.0, limits 3.8 and -1.5, VA 55, VC 70, VD 90 m/s.
//!      Vs = sqrt(2 x 700 / (1.225 x 1.6)) = 26.726124191242437 m/s, Vs down = 33.80617018914066 m/s,
//!      A = Vs sqrt(3.8) = 52.09880722517276 m/s, G = Vs down sqrt(1.5) = 41.40393356054124 m/s; D = (90, 3.8), E = (90, -1.5).
//!   2. In feet and knots: 15 lbf/ft2 (718.2038847050376 Pa), 1.225 kg/m3, CLmax 1.5 and 0.9, limits 4.4 and -1.76, VA 120 kt, VC 150 kt, VD 210 kt.
//!      Vs = 27.959229495189362 m/s, Vs down = 36.09521006921987 m/s, A = 58.64777456514897 m/s (114.0 kt), G = 47.88570741146418 m/s,
//!      VA = 61.733333333333334 m/s, so VA passes by 3.085558768184363 m/s; VD = 108.03333333333335 m/s.
//!      A point at 100 kt and n 3: the stall line allows (51.44 / 27.96)^2 = 3.3855292114997204 there, so it is inside by 0.3855 g.

mod common;
use common::{check, close, js, st, TempDir};

use statics::vn::{self, Ink, Side};

const KT: f64 = 1852. / 3600.;

fn two() -> String {
    "Statics vn 1\ntitle = made-up trainer in knots\nwing loading = 15 lbf/ft2\nsea level density = 1.225 kg/m3\nclmax up = 1.5\nclmax down = 0.9\nlimit load factor up = 4.4\nlimit load factor down = -1.76\nmanoeuvre speed = 120 kt\ncruise speed = 150 kt\ndive speed = 210 kt\npoint = 100 kt at 3\nend of the vn\n".into()
}

fn corner<'a>(j: &'a serde_json::Value, mark: &str) -> &'a serde_json::Value {
    j["drawn_corners"].as_array().expect("drawn corners").iter().find(|c| c["mark"] == mark).unwrap_or_else(|| panic!("no corner {mark}: {}", j["drawn_corners"]))
}

#[test]
fn the_corners_of_the_drawing_against_the_hand_sums_of_two_examples() {
    let t = TempDir::new("vn-draw-corners");
    let f = t.write("a.vn", vn::EXAMPLE);
    let (code, j) = js(&t, &["vn", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    let marks: Vec<&str> = j["drawn_corners"].as_array().unwrap().iter().map(|c| c["mark"].as_str().unwrap()).collect();
    assert_eq!(marks, ["Vs", "A", "D", "E", "G", "Vs down"]);
    for (mark, v, n, label) in [("Vs", 26.726124191242437, 1., "Vs 26.73 m/s, n 1"), ("A", 52.09880722517276, 3.8, "A 52.1 m/s, n 3.8"), ("D", 90., 3.8, "D 90 m/s, n 3.8"), ("E", 90., -1.5, "E 90 m/s, n -1.5"), ("G", 41.40393356054124, -1.5, "G 41.4 m/s, n -1.5"), ("Vs down", 33.80617018914066, -1., "Vs down 33.81 m/s, n -1")] {
        let c = corner(&j, mark);
        close(c["speed"].as_f64().unwrap(), v);
        close(c["load_factor"].as_f64().unwrap(), n);
        assert_eq!(c["label"], label);
    }
    let f = t.write("b.vn", &two());
    let (code, j) = js(&t, &["vn", f.to_str().unwrap()]);
    assert_eq!(code, 5, "no gust group: Not checked. {j}");
    close(corner(&j, "Vs")["speed"].as_f64().unwrap(), 27.959229495189362);
    close(corner(&j, "A")["speed"].as_f64().unwrap(), 58.64777456514897);
    close(corner(&j, "G")["speed"].as_f64().unwrap(), 47.88570741146418);
    close(corner(&j, "Vs down")["speed"].as_f64().unwrap(), 36.09521006921987);
    close(corner(&j, "D")["speed"].as_f64().unwrap(), 210. * KT);
    close(corner(&j, "E")["load_factor"].as_f64().unwrap(), -1.76);
    close(check(&j, "manoeuvre speed against the stall line at the limit load factor up")["margin"].as_f64().unwrap(), 3.085558768184363);
    let p = check(&j, "point 1, 51.44 m/s at n 3");
    assert_eq!(p["result"], "PASS");
    close(p["margin"].as_f64().unwrap(), 3.3855292114997204 - 3.);
}

/// Whether a dot is inside the outline (ray casting).
fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut on = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            on = !on;
        }
    }
    on
}

/// The drawing agrees with the verdicts: a point that passes is inside the drawn outline, one that fails is outside, and every
/// line is where the sums put it.
#[test]
fn the_drawn_outline_holds_the_points_that_pass_and_not_those_that_fail() {
    let pts = "point = 60 m/s at 2.5\npoint = 30 m/s at 2.0\npoint = 70 m/s at 4.0\npoint = 70 m/s at -1.6\npoint = 30 m/s at -1.0\npoint = 80 m/s at -1.2\npoint = 20 m/s at 0.3\n";
    let d = vn::read("a.vn", &vn::EXAMPLE.replace("point = 60 m/s at 2.5\npoint = 30 m/s at 2.0\n", pts), None).unwrap();
    let p = vn::plot(&d, 900., 540.);
    let words: Vec<String> = d.points.iter().map(|q| vn::said(&q.check)).collect();
    assert_eq!(words.iter().map(|w| w.split(',').next().unwrap()).collect::<Vec<_>>(), ["PASS", "FAIL", "FAIL", "FAIL", "FAIL", "PASS", "PASS"], "{words:?}");
    for q in &d.points {
        let s = p.spots.iter().find(|s| s.what == q.name).unwrap_or_else(|| panic!("{} has no dot", q.name));
        assert_eq!(inside(&p.outline, s.x, s.y), q.check.say == statics::margins::Say::Pass, "{}: {}", q.name, vn::said(&q.check));
        assert_eq!(s.ink, Ink::of(q.check.say));
        let l = p.labels.iter().find(|l| l.kind == "point" && l.text.starts_with(&format!("{}:", q.name))).unwrap();
        assert_eq!(l.text, format!("{}: {}", q.name, vn::said(&q.check)));
    }
    // The lines that make the diagram, by name.
    for name in ["positive stall line", "limit load factor up", "dive speed", "limit load factor down", "negative stall line", "VA", "VC", "n = 1", "gust line up to the cruise speed", "gust line down to the dive speed", "gust line up between cruise and dive"] {
        assert!(p.lines.iter().any(|l| l.what == name), "no line {name}");
    }
    // The stall line is n = (V / Vs)^2: its dots map back onto it. The axes are linear, so the scale is read off two ticks.
    let tick = |text: &str| p.labels.iter().find(|l| l.kind == "tick" && l.text == text).unwrap_or_else(|| panic!("no tick {text}"));
    let (x0, x1) = (tick("0").x, tick("20").x);
    let stall = &p.lines.iter().find(|l| l.what == "positive stall line").unwrap().at;
    let ys: Vec<f64> = p.labels.iter().filter(|l| l.kind == "tick" && l.side == Side::End).map(|l| l.y - 4.).collect();
    let ns: Vec<f64> = p.labels.iter().filter(|l| l.kind == "tick" && l.side == Side::End).map(|l| l.text.parse().unwrap()).collect();
    let per_n = (ys[0] - ys[1]) / (ns[1] - ns[0]);
    let y_of_0 = ys[0] + ns[0] * per_n;
    for &(x, y) in stall {
        let v = (x - x0) / (x1 - x0) * 20.;
        let n = (y_of_0 - y) / per_n;
        assert!((n - (v / d.vs_up).powi(2)).abs() < 1e-9, "at {v} m/s the line is at n {n}");
    }
    let a = p.lines.iter().find(|l| l.what == "limit load factor up").unwrap();
    assert!((a.at[0].1 - a.at[1].1).abs() < 1e-9 && ((y_of_0 - a.at[0].1) / per_n - 3.8).abs() < 1e-9, "flat at 3.8: {:?}", a.at);
    // A dot that is far off is drawn at the edge, says so, and still fails.
    let far = vn::read("f.vn", &vn::EXAMPLE.replace("point = 30 m/s at 2.0\n", "point = 900 m/s at 50\n"), None).unwrap();
    let p = vn::plot(&far, 900., 540.);
    let l = p.labels.iter().find(|l| l.text.starts_with("point 2:")).unwrap();
    assert!(l.text.contains("FAIL") && l.text.ends_with("(off the drawing)"), "{}", l.text);
    for s in &p.spots {
        assert!(s.x.is_finite() && s.y.is_finite() && (0. ..=900.).contains(&s.x) && (0. ..=540.).contains(&s.y), "{} at {} {}", s.what, s.x, s.y);
    }
}

/// The numbers of every points="..." and x="...", cx="..." of an SVG.
fn coords(svg: &str) -> Vec<f64> {
    let mut out = vec![];
    for key in [" points=\"", " x=\"", " y=\"", " cx=\"", " cy=\""] {
        for part in svg.split(key).skip(1) {
            let v = part.split('"').next().unwrap();
            out.extend(v.split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse::<f64>().unwrap_or(f64::NAN)));
        }
    }
    out
}

#[test]
fn the_command_line_saves_the_drawing_as_an_svg_and_never_over_one() {
    let t = TempDir::new("vn-draw-svg");
    let f = t.write("a.vn", vn::EXAMPLE);
    let out = t.0.join("a.svg");
    let (code, text, err) = st(&t, &["vn", f.to_str().unwrap(), "--svg", out.to_str().unwrap()]);
    assert_eq!(code, 3, "{text}{err}");
    assert!(text.contains(&format!("Drawing saved: {}", out.display())), "{text}");
    let svg = std::fs::read_to_string(&out).expect("the drawing");
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\"") && svg.trim_end().ends_with("</svg>"));
    for want in [">A 52.1 m/s, n 3.8</text>", ">D 90 m/s, n 3.8</text>", ">E 90 m/s, n -1.5</text>", ">G 41.4 m/s, n -1.5</text>", ">Vs 26.73 m/s, n 1</text>", ">VA 55 m/s</text>", ">VC 70 m/s</text>", ">VD 90 m/s</text>",
        ">point 1: PASS, margin 1.3 g</text>", ">point 2: FAIL, margin -0.74 g</text>", ">gust n -1.53 at VC: FAIL, margin -0.02965 g</text>",
        "data-what=\"positive stall line\"", "data-what=\"negative stall line\"", "data-what=\"gust line up to the cruise speed\"", "class=\"outline\"",
        ">[FAIL] gust at the cruise speed, down: n = 1 - 2.53 = -1.53 at 70 m/s against the limit load factor down -1.5 (margin -0.02965 g)</text>", ">Result: fail</text>"] {
        assert!(svg.contains(want), "{want} is not in the drawing");
    }
    // Every line of the command line is in the drawing, cut into lines that fit.
    let words: String = svg.split("class=\"words\"").skip(1).map(|p| p.split('>').nth(1).unwrap().split('<').next().unwrap().trim().to_string()).collect::<Vec<_>>().join(" ");
    let plain: String = text.lines().filter(|l| !l.starts_with("Drawing saved")).collect::<Vec<_>>().join(" ");
    assert_eq!(words.split_whitespace().collect::<Vec<_>>(), plain.split_whitespace().collect::<Vec<_>>());
    let c = coords(&svg);
    assert!(c.len() > 100 && c.iter().all(|v| v.is_finite() && *v >= 0.), "every place is a number");
    // Every x of the drawing is inside its 900 points.
    let xs: Vec<f64> = svg.split(" x=\"").skip(1).chain(svg.split(" cx=\"").skip(1)).map(|p| p.split('"').next().unwrap().parse().unwrap()).collect();
    assert!(xs.iter().all(|x| (0. ..=900.).contains(x)), "{xs:?}");
    // There already: not written over, refused.
    std::fs::write(&out, "handed in").unwrap();
    let (code, _, err) = st(&t, &["vn", f.to_str().unwrap(), "--svg", out.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(err.contains("was not written"), "{err}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "handed in");
    // Not .svg: refused before anything.
    let png = t.0.join("a.png");
    let (code, _, err) = st(&t, &["vn", f.to_str().unwrap(), "--svg", png.to_str().unwrap()]);
    assert!(code == 2 && err.contains("has to end with .svg") && !png.exists(), "{err}");
    // No gust group: no gust line, and the words say Not checked.
    let bare = t.write("b.vn", &two());
    let out = t.0.join("b.svg");
    let (code, _, _) = st(&t, &["vn", bare.to_str().unwrap(), "--svg", out.to_str().unwrap()]);
    assert_eq!(code, 5);
    let svg = std::fs::read_to_string(&out).unwrap();
    assert!(!svg.contains("gust line") && svg.contains(">[Not checked] gust at the cruise speed, up: no gust group was typed"), "{svg}");
    assert!(svg.contains(">A 58.65 m/s, n 4.4</text>") && svg.contains(">VD 108 m/s</text>") && svg.contains(">point 1: PASS, margin 0.3855 g</text>"));
    let (_, j) = js(&t, &["vn", bare.to_str().unwrap(), "--svg", t.0.join("c.svg").to_str().unwrap()]);
    assert_eq!(j["drawing"], t.0.join("c.svg").to_str().unwrap());
}

#[test]
fn a_title_of_markup_is_written_as_text() {
    let d = vn::read("a.vn", &vn::EXAMPLE.replace("made-up light aircraft", "<script>alert(1)</script> & \"x\""), None).unwrap();
    let svg = vn::svg(&d);
    assert!(!svg.contains("<script>") && svg.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;x&quot;"), "{svg}");
}

/// The published check, apart from the app: M. C. Y. Niu, Airframe Structural Design, section 3.11, example 2, as charted on
/// slide 7 ("Combined V-n Diagram") of G. Marien, V-n Diagram, AE460 Aircraft Design, San Diego State University
/// (marien.sdsu.edu/Class_Materials/2-1b-v-n-diagrams-2.pdf). Its table: 10000 ft, density 0.001755 slug/ft3, weight 88000 lb,
/// wing area 1200 ft2, mac 13 ft, CL max 1.3, CL min -1, CL alpha 5.25 per rad, VG 212, VH 325 and VL 400 KEAS. Its gusts: 66 ft/s
/// at VG, 50 at VH, 25 at VL. The chart prints no gust numbers, so they were read off the chart (300 dpi), each to about 0.02 g:
/// 50 ft/s at 325 kt gives n 2.8 up and -0.8 down, 25 ft/s at 400 kt gives 2.12 and -0.11, and 66 ft/s at 212 kt gives 2.55.
/// Here VH is the cruise speed and VL the dive speed. 0.001755 slug/ft3 is 0.9044898 kg/m3 (1 slug/ft3 = 515.3788 kg/m3).
/// Not checked against it: the stall lines. The table says Vs 81.6 KEAS and the chart's stall line meets 2.5 near 212 kt; the
/// formula Vs = sqrt(2 (W/S) / (rho0 CLmax)) gives 129 kt from the table, and neither number could be made to agree with it.
fn niu() -> String {
    "Statics vn 1\ntitle = Niu section 3.11 example 2\nwing loading = 73.333333333333 lbf/ft2\nsea level density = 1.225 kg/m3\nclmax up = 1.3\nclmax down = 1.0\nlimit load factor up = 2.5\nlimit load factor down = -1\nmanoeuvre speed = 212 kt\ncruise speed = 325 kt\ndive speed = 400 kt\ndensity = 0.9044898 kg/m3\nmean chord = 13 ft\nlift curve slope = 5.25\ngust speed at cruise = 50 ft/s\ngust speed at dive = 25 ft/s\nend of the vn\n".into()
}

/// The load factor at a y of the drawing, read off two ticks of the axis (the axis is linear).
fn n_at(p: &vn::Plot) -> impl Fn(f64) -> f64 {
    let ticks: Vec<(f64, f64)> = p.labels.iter().filter(|l| l.kind == "tick" && l.side == Side::End).map(|l| (l.y - 4., l.text.parse().unwrap())).collect();
    let per_n = (ticks[0].0 - ticks[1].0) / (ticks[1].1 - ticks[0].1);
    let y_of_0 = ticks[0].0 + ticks[0].1 * per_n;
    move |y| (y_of_0 - y) / per_n
}

#[test]
fn the_gust_lines_against_the_published_chart_of_niu_example_2() {
    let d = vn::read("niu.vn", &niu(), None).unwrap();
    let g = d.gust.clone().expect("the gust group");
    for (what, got, chart) in [("50 ft/s at 325 kt, up", 1. + g.dn_cruise, 2.8), ("50 ft/s at 325 kt, down", 1. - g.dn_cruise, -0.8), ("25 ft/s at 400 kt, up", 1. + g.dn_dive, 2.12), ("25 ft/s at 400 kt, down", 1. - g.dn_dive, -0.11)] {
        assert!((got - chart).abs() < 0.03, "{what}: the app says n {got}, the chart {chart}");
    }
    let d66 = vn::read("niu66.vn", &niu().replace("cruise speed = 325 kt", "cruise speed = 212 kt").replace("gust speed at cruise = 50 ft/s", "gust speed at cruise = 66 ft/s"), None).unwrap();
    let up = 1. + d66.gust.unwrap().dn_cruise;
    assert!((up - 2.55).abs() < 0.03, "66 ft/s at 212 kt: the app says n {up}, the chart 2.55");
    // The 50 ft/s gust is past the limit of 2.5, as on the chart: a FAIL.
    assert_eq!(check(&d.json(), "gust at the cruise speed, up")["result"], "FAIL");
    // The dots of the gust lines are drawn where the sums put them.
    for (w, h) in [(900., 540.), (620., 440.)] {
        let p = vn::plot(&d, w, h);
        let n = n_at(&p);
        for (name, want) in [("gust at the cruise speed, up", 1. + g.dn_cruise), ("gust at the cruise speed, down", 1. - g.dn_cruise), ("gust at the dive speed, up", 1. + g.dn_dive), ("gust at the dive speed, down", 1. - g.dn_dive)] {
            let s = p.spots.iter().find(|s| s.what == name).unwrap_or_else(|| panic!("no dot {name}"));
            assert!((n(s.y) - want).abs() < 1e-9, "{w}: {name} is drawn at n {}, not {want}", n(s.y));
        }
    }
}

/// How wide a word is at 11 px, from above: 0.6 of the size for each letter. Helvetica and Geist are narrower than that.
fn span(l: &vn::Label) -> (f64, f64) {
    let w = l.text.chars().count() as f64 * 0.6 * 11.;
    match l.side {
        Side::Start => (l.x, l.x + w),
        Side::Middle => (l.x - w / 2., l.x + w / 2.),
        Side::End => (l.x - w, l.x),
    }
}

/// The review: the PASS or FAIL of the gusts at the dive speed ran off the right edge, in the SVG (900 wide) and in the window
/// (760, and narrower in a small window). Every word has to be whole inside the drawing.
#[test]
fn every_word_of_the_drawing_is_inside_it_in_the_svg_and_in_the_window() {
    let files = [vn::EXAMPLE.to_string(), two(), niu(), vn::EXAMPLE.replace("manoeuvre speed = 55 m/s", "manoeuvre speed = 88 m/s"), vn::EXAMPLE.replace("limit load factor down = -1.5", "limit load factor down = -0.5")];
    let mut out = vec![];
    for (i, f) in files.iter().enumerate() {
        let d = vn::read("a.vn", f, None).unwrap();
        for (w, h) in [(900., 540.), (760., 440.), (620., 440.), (480., 440.)] {
            for l in &vn::plot(&d, w, h).labels {
                let (a, b) = span(l);
                if a < 0. || b > w || l.y < 11. || l.y > h {
                    out.push(format!("file {i}, {w} x {h}: \"{}\" from x {a:.0} to {b:.0}, foot at y {:.0}", l.text, l.y));
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
    let p = vn::plot(&vn::read("a.vn", vn::EXAMPLE, None).unwrap(), 900., 540.);
    for want in ["gust n 2.626 at VD: PASS, margin 1.174 g", "gust n -0.6262 at VD: PASS, margin 0.8738 g"] {
        assert!(p.labels.iter().any(|l| l.text == want), "{want} is not drawn");
    }
}

/// The review: VA and VD were written on one line, on top of each other when VA is near VD.
#[test]
fn the_words_of_the_speeds_do_not_lie_on_each_other() {
    let mut out = vec![];
    for va in ["88 m/s", "90 m/s", "70 m/s", "86 m/s", "55 m/s"] {
        let d = vn::read("a.vn", &vn::EXAMPLE.replace("manoeuvre speed = 55 m/s", &format!("manoeuvre speed = {va}")), None).unwrap();
        for (w, h) in [(900., 540.), (760., 440.), (620., 440.)] {
            let p = vn::plot(&d, w, h);
            let s: Vec<&vn::Label> = p.labels.iter().filter(|l| l.kind == "speed").collect();
            for (i, a) in s.iter().enumerate() {
                for b in &s[i + 1..] {
                    let ((a0, a1), (b0, b1)) = (span(a), span(b));
                    if (a.y - b.y).abs() < 12. && a0 < b1 + 2. && b0 < a1 + 2. {
                        out.push(format!("VA {va}, {w}: \"{}\" and \"{}\"", a.text, b.text));
                    }
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// The review: with a limit down above -1 the "Vs down" corner was drawn at n = -1, below the outline and on no line.
#[test]
fn every_drawn_corner_is_on_the_outline() {
    let mut out = vec![];
    for (what, f) in [("the example", vn::EXAMPLE.to_string()), ("a limit down of -0.5", vn::EXAMPLE.replace("limit load factor down = -1.5", "limit load factor down = -0.5")), ("a limit down of -1", vn::EXAMPLE.replace("limit load factor down = -1.5", "limit load factor down = -1")), ("the trainer", two()), ("Niu", niu())] {
        let d = vn::read("a.vn", &f, None).unwrap();
        for c in d.corners() {
            let on = (c.n - d.upper(c.speed)).abs() < 1e-9 || (c.n - d.lower(c.speed)).abs() < 1e-9;
            if !on || c.speed > d.vd * (1. + 1e-12) {
                out.push(format!("{what}: {} at {} m/s, n {} is not on the outline (top {}, bottom {})", c.mark, c.speed, c.n, d.upper(c.speed), d.lower(c.speed)));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
    let d = vn::read("a.vn", &vn::EXAMPLE.replace("limit load factor down = -1.5", "limit load factor down = -0.5"), None).unwrap();
    assert_eq!(d.corners().iter().map(|c| c.mark).collect::<Vec<_>>(), ["Vs", "A", "D", "E", "G"]);
    assert!(!vn::plot(&d, 900., 540.).labels.iter().any(|l| l.text.starts_with("Vs down")));
    assert!(!d.json()["drawn_corners"].as_array().unwrap().iter().any(|c| c["mark"] == "Vs down"));
}

/// The review: likely unit mistakes in the gust group turned FAILs into PASS, a huge limit load factor drew NaN, a stall speed
/// above the dive speed was drawn, and a file of thousands of points would stop the window. Each is refused now, and draws nothing.
#[test]
fn wrong_units_and_numbers_out_of_reach_are_refused_and_draw_nothing() {
    let t = TempDir::new("vn-draw-reach");
    let ok = vn::EXAMPLE.to_string();
    let many: String = (0..501).map(|i| format!("point = {} m/s at 2.5\n", 50 + i % 30)).collect();
    let cases = [
        ("a lift curve slope per degree", ok.replace("lift curve slope = 5.0", "lift curve slope = 0.0873"), "per radian"),
        ("a lift curve slope of 60", ok.replace("lift curve slope = 5.0", "lift curve slope = 60"), "per radian"),
        ("a mean chord of 1500 m, meant as mm", ok.replace("mean chord = 1.5 m", "mean chord = 1500 m"), "mean chord"),
        ("a mean chord of 1.5 mm, meant as m", ok.replace("mean chord = 1.5 m", "mean chord = 1.5 mm"), "mean chord"),
        ("a limit load factor up of 1.7e308", ok.replace("limit load factor up = 3.8", "limit load factor up = 1.7e308"), "limit load factor up"),
        ("a limit load factor up of 25", ok.replace("limit load factor up = 3.8", "limit load factor up = 25"), "limit load factor up"),
        ("a limit load factor down of -25", ok.replace("limit load factor down = -1.5", "limit load factor down = -25"), "limit load factor down"),
        ("a wing loading of 700 kPa", ok.replace("700 Pa", "700 kPa"), "stall speed"),
        ("501 points", ok.replace("point = 60 m/s at 2.5\n", &many), "points"),
    ];
    let mut out = vec![];
    for (what, text, needle) in cases {
        let f = t.write("h.vn", &text);
        let svg = t.0.join("h.svg");
        let (code, _, err) = st(&t, &["vn", f.to_str().unwrap(), "--svg", svg.to_str().unwrap()]);
        if code != 2 || !err.contains("refused:") || !err.contains(needle) || svg.exists() || vn::read("h.vn", &text, None).is_ok() {
            out.push(format!("{what}: exit {code}, {}", err.trim()));
        }
        let _ = std::fs::remove_file(&svg);
    }
    // From a points file too: a speed of a wrong unit, and too many points with those of the file.
    let rows: String = (0..500).map(|i| format!("p{i},{} m/s,2\n", 50 + i % 30)).collect();
    for (what, csv, needle) in [("a points file at 5000 km/h", "name,speed,n\na,5000 km/h,2\nend of the points\n".to_string(), "check the unit"), ("500 more points from a file", format!("name,speed,n\n{rows}end of the points\n"), "points")] {
        let f = t.write("h.vn", &ok);
        let p = t.write("p.csv", &csv);
        let svg = t.0.join("h.svg");
        let (code, _, err) = st(&t, &["vn", f.to_str().unwrap(), "--points", p.to_str().unwrap(), "--svg", svg.to_str().unwrap()]);
        if code != 2 || !err.contains(needle) || svg.exists() {
            out.push(format!("{what}: exit {code}, {}", err.trim()));
        }
        let _ = std::fs::remove_file(&svg);
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// Broken, cut, empty, hostile and wrong-unit files are refused with a reason, exit 2, and no drawing is written.
#[test]
fn harsh_inputs_are_refused_and_draw_nothing() {
    let t = TempDir::new("vn-draw-harsh");
    let ok = vn::EXAMPLE.to_string();
    for (what, text, needle) in [
        ("a wing loading of 0", ok.replace("700 Pa", "0 Pa"), "more than 0"),
        ("a negative wing loading", ok.replace("700 Pa", "-700 Pa"), "more than 0"),
        ("a wing loading as a force", ok.replace("700 Pa", "700 N"), "wing loading"),
        ("a CLmax up of 0", ok.replace("clmax up = 1.6", "clmax up = 0"), "more than 0"),
        ("a CLmax down of 0", ok.replace("clmax down = 1.0", "clmax down = 0"), "more than 0"),
        ("a CLmax of 16", ok.replace("clmax up = 1.6", "clmax up = 16"), "check the number"),
        ("VD under VC", ok.replace("dive speed = 90 m/s", "dive speed = 65 m/s"), "the cruise speed is above the dive speed"),
        ("VA above VD", ok.replace("manoeuvre speed = 55 m/s", "manoeuvre speed = 95 m/s"), "the manoeuvre speed is above the dive speed"),
        ("a huge dive speed", ok.replace("dive speed = 90 m/s", "dive speed = 1e6 m/s"), "check the unit"),
        ("a dive speed of 1e308", ok.replace("dive speed = 90 m/s", "dive speed = 1e308 m/s"), "check the unit"),
        ("a cruise speed in km/h typed as m/s", ok.replace("cruise speed = 70 m/s", "cruise speed = 1100 m/s"), "check the unit"),
        ("a huge point speed", ok.replace("point = 60 m/s at 2.5", "point = 5000 km/h at 2.5"), "check the unit"),
        ("a dive speed as a length", ok.replace("dive speed = 90 m/s", "dive speed = 90 m"), "dive speed"),
        ("a sea level density in g/l typed as kg/m3", ok.replace("1.225 kg/m3", "1225 kg/m3"), "check the unit"),
        ("a gust density of 5", ok.replace("density = 1.0 kg/m3", "density = 5 kg/m3"), "check the unit"),
        ("a wing loading too large to be a number", ok.replace("700 Pa", "1e308 Pa"), "too large"),
        ("a cut file", ok[..ok.len() - 20].to_string(), "may be cut"),
        ("an empty file", String::new(), "empty"),
        ("a calculation sheet", "Statics check 1\nend\n".into(), "begin with"),
        ("binary", "\u{0}\u{1}PK\u{3}\u{4}".into(), "begin with"),
    ] {
        let f = t.write("h.vn", &text);
        let out = t.0.join("h.svg");
        let (code, text, err) = st(&t, &["vn", f.to_str().unwrap(), "--svg", out.to_str().unwrap()]);
        assert_eq!(code, 2, "{what}: {text}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
        assert!(!out.exists(), "{what}: a drawing was written");
        assert!(vn::read("h.vn", &std::fs::read_to_string(&f).unwrap(), None).is_err(), "{what}: the window would draw it");
    }
}

/// Every pair of words that would be printed on each other. A word is taken as 12 points high (the ink of an 11 point word)
/// and 0.6 of 11 points wide for each letter: an estimate, not measured letters.
fn on_each_other(p: &vn::Plot, at: &str, out: &mut Vec<String>) {
    for (i, a) in p.labels.iter().enumerate() {
        for b in &p.labels[i + 1..] {
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            if (a.y - b.y).abs() < 12. && a0 < b1 && b0 < a1 {
                out.push(format!("{at}: \"{}\" ({a0:.0} to {a1:.0}, foot {:.0}) and \"{}\" ({b0:.0} to {b1:.0}, foot {:.0})", a.text, a.y, b.text, b.y));
            }
        }
    }
}

/// The second review: a gust word written to the left of its dot lay on a flight point's word in the example, and on a corner's
/// word on the Niu file. No two words may lie on each other, and none is left out to get there.
/// 900 x 540 is the SVG, 760 the window at 1360, 620 at its smallest (960), 480 the narrowest the drawing is laid out.
#[test]
fn no_two_words_of_the_drawing_lie_on_each_other() {
    let files = [("the example", vn::EXAMPLE.to_string()), ("Niu", niu()), ("the trainer", two()), ("VA near VD", vn::EXAMPLE.replace("manoeuvre speed = 55 m/s", "manoeuvre speed = 88 m/s")), ("a limit down of -0.5", vn::EXAMPLE.replace("limit load factor down = -1.5", "limit load factor down = -0.5"))];
    let mut out = vec![];
    for (what, f) in &files {
        let d = vn::read("a.vn", f, None).unwrap();
        for (w, h) in [(900., 540.), (760., 440.), (620., 440.), (480., 440.)] {
            let p = vn::plot(&d, w, h);
            let at = format!("{what}, {w} x {h}");
            on_each_other(&p, &at, &mut out);
            let drawn = |kind: &str| p.labels.iter().filter(|l| l.kind == kind).count();
            for (kind, all) in [("speed", 3), ("corner", d.corners().len()), ("gust", if d.gust.is_some() { 4 } else { 0 }), ("point", d.points.len())] {
                if drawn(kind) != all {
                    out.push(format!("{at}: {} of {all} {kind} words", drawn(kind)));
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// A crowded diagram has no room for every word. The words that do not fit are left out and counted, a FAIL is kept before
/// the passes, and still no word lies on another or leaves the drawing.
#[test]
fn a_crowded_drawing_leaves_words_out_and_says_how_many() {
    let many: String = (0..499).map(|i| format!("point = {} m/s at 2.5\n", 50 + i % 30)).collect();
    let d = vn::read("a.vn", &vn::EXAMPLE.replace("point = 60 m/s at 2.5\n", &many), None).unwrap();
    assert_eq!(d.points.len(), 500);
    for (w, h) in [(900., 540.), (620., 440.), (480., 440.)] {
        let p = vn::plot(&d, w, h);
        let mut out = vec![];
        on_each_other(&p, &format!("{w} x {h}"), &mut out);
        assert!(out.is_empty(), "{} pairs, the first: {:#?}", out.len(), &out[..out.len().min(5)]);
        for l in &p.labels {
            let (a, b) = span(l);
            assert!(a >= 0. && b <= w && l.y >= 11. && l.y <= h, "{w}: \"{}\" is outside", l.text);
        }
        let kept = p.labels.iter().filter(|l| l.kind == "point").count();
        assert!(kept < 500, "{w}: {kept} point words");
        let note = format!("{} left out, see below", 500 - kept);
        assert!(p.labels.iter().any(|l| l.kind == "note" && l.text == note), "{w}: no note \"{note}\"");
        // The one point that fails is the last of the file: its word is still there.
        assert!(p.labels.iter().any(|l| l.text == "point 500: FAIL, margin -0.74 g"), "{w}: the FAIL is left out");
        assert_eq!(p.spots.iter().filter(|s| s.what.starts_with("point ")).count(), 500, "{w}: every dot is drawn");
    }
}

/// Every dot that a word is printed on. The ink of an 11 point word is taken from 9 points above its foot to 1 below it:
/// an estimate, not measured letters.
fn on_dots(p: &vn::Plot, at: &str, out: &mut Vec<String>) {
    for l in &p.labels {
        let (a, b) = span(l);
        for s in &p.spots {
            if a < s.x + s.r && s.x - s.r < b && l.y - 9. < s.y + s.r && s.y - s.r < l.y + 1. {
                out.push(format!("{at}: \"{}\" is on the dot of {} at {:.0},{:.0}", l.text, s.what, s.x, s.y));
            }
        }
    }
}

/// How many FAILs have no word in the drawing, and how many of those its note says it left out.
fn fails_not_drawn(p: &vn::Plot) -> (usize, usize) {
    let words: Vec<&vn::Label> = p.labels.iter().filter(|l| l.ink == Ink::Fail && (l.kind == "point" || l.kind == "gust")).collect();
    // A point's word is found by its name. The gust words have no name of their dot, so they are counted.
    let points = p.spots.iter().filter(|s| s.ink == Ink::Fail && s.what.starts_with("point ") && !words.iter().any(|l| l.text.starts_with(&format!("{}: FAIL", s.what)))).count();
    let gust_dots = p.spots.iter().filter(|s| s.ink == Ink::Fail && s.what.starts_with("gust ")).count();
    let gust_words = words.iter().filter(|l| l.kind == "gust" && l.text.contains("FAIL")).count();
    let said = p.labels.iter().find(|l| l.kind == "note").and_then(|l| l.text.strip_suffix(" FAIL")).and_then(|t| t.rsplit(' ').next()).map_or(0, |n| n.parse().unwrap());
    (points + gust_dots.saturating_sub(gust_words), said)
}

const SIZES: [(f64, f64); 4] = [(900., 540.), (760., 440.), (620., 440.), (480., 440.)];

/// A V-n file from its numbers: the wing loading, CLmax up and down, the limits, VA, VC, VD, the gust group, the points.
fn file(ws: f64, cl: (f64, f64), n: (f64, f64), v: (f64, f64, f64), gust: (f64, f64, f64, f64, f64), points: &[(f64, f64)]) -> String {
    let mut f = format!("Statics vn 1\nwing loading = {ws:.2} Pa\nsea level density = 1.225 kg/m3\nclmax up = {:.3}\nclmax down = {:.3}\nlimit load factor up = {:.2}\nlimit load factor down = {:.2}\nmanoeuvre speed = {:.2} m/s\ncruise speed = {:.2} m/s\ndive speed = {:.2} m/s\n", cl.0, cl.1, n.0, n.1, v.0, v.1, v.2);
    f += &format!("density = {:.3} kg/m3\nmean chord = {:.3} m\nlift curve slope = {:.3}\ngust speed at cruise = {:.2} m/s\ngust speed at dive = {:.2} m/s\n", gust.0, gust.1, gust.2, gust.3, gust.4);
    for p in points {
        f += &format!("point = {:.2} m/s at {:.3}\n", p.0, p.1);
    }
    f + "end of the vn\n"
}

/// The third review: with one to three points a FAIL word was left out of the drawing, and words were printed on the dots.
/// The three files are the review's.
#[test]
fn every_fail_of_a_few_points_is_drawn_and_no_word_is_on_a_dot() {
    let files = [
        ("the example", vn::EXAMPLE.to_string()),
        ("the example and one point", vn::EXAMPLE.replace("point = 30 m/s at 2.0\n", "point = 30 m/s at 2.0\npoint = 39 m/s at -1.4\n")),
        ("one point", file(1564.45, (1.931, 1.116), (3.8, -1.52), (73.47, 95.38, 126.34), (0.869, 1.555, 5.918, 14.56, 4.64), &[(74.14, -1.67)])),
        ("two points", file(704.61, (1.66, 1.11), (2.5, -1.52), (41.86, 69.17, 83.73), (1.18, 1.823, 5.561, 9.53, 5.95), &[(62.96, -1.758), (67.31, 2.938)])),
        ("Niu", niu()),
    ];
    let mut out = vec![];
    for (what, f) in &files {
        let d = vn::read("a.vn", f, None).unwrap();
        for (w, h) in SIZES {
            let p = vn::plot(&d, w, h);
            let at = format!("{what}, {w} x {h}");
            on_dots(&p, &at, &mut out);
            on_each_other(&p, &at, &mut out);
            let (missing, _) = fails_not_drawn(&p);
            if missing > 0 {
                out.push(format!("{at}: {missing} FAIL not drawn"));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// The same for 200 made-up aircraft with one to three points each, from a fixed row of numbers.
#[test]
fn made_up_aircraft_with_a_few_points_show_every_fail_and_every_dot() {
    let mut seed = 1u64;
    let mut any = move |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let (mut out, mut read) = (vec![], 0);
    for i in 0..200 {
        let (ws, cl, n) = (any(300., 3000.), (any(1.2, 2.2), any(0.8, 1.3)), (any(2.5, 6.), any(-3., -1.)));
        let va = (2. * ws * n.0 / (1.225 * cl.0)).sqrt() * any(1., 1.2);
        let vc = va * any(1.1, 1.4);
        let vd = vc * any(1.15, 1.4);
        let gust = (any(0.7, 1.2), any(0.8, 2.5), any(4., 6.), any(8., 18.), any(4., 9.));
        let points: Vec<(f64, f64)> = (0..1 + i % 3).map(|_| (any(0.2, 1.1) * vd, any(-3., 5.))).collect();
        let Ok(d) = vn::read("a.vn", &file(ws, cl, n, (va, vc, vd), gust, &points), None) else { continue };
        read += 1;
        for (w, h) in SIZES {
            let p = vn::plot(&d, w, h);
            let at = format!("aircraft {i}, {w} x {h}");
            on_dots(&p, &at, &mut out);
            on_each_other(&p, &at, &mut out);
            let (missing, _) = fails_not_drawn(&p);
            if missing > 0 {
                out.push(format!("{at}: {missing} FAIL not drawn"));
            }
        }
    }
    assert!(read > 100, "only {read} of the files were read");
    assert!(out.is_empty(), "{} faults, the first: {:#?}", out.len(), &out[..out.len().min(20)]);
}

/// 500 points that all fail cannot all have a word. A word is cut to its name and FAIL to fit, and the FAILs that still
/// have no room are counted in the note, so none goes without a trace.
#[test]
fn a_fail_with_no_room_is_cut_short_or_counted() {
    let many: String = (0..499).map(|i| format!("point = {} m/s at 4.5\n", 50 + i % 30)).collect();
    let d = vn::read("a.vn", &vn::EXAMPLE.replace("point = 60 m/s at 2.5\n", &many), None).unwrap();
    for (w, h) in SIZES {
        let p = vn::plot(&d, w, h);
        let (missing, said) = fails_not_drawn(&p);
        assert!(missing > 0, "{w}: the file is crowded");
        assert_eq!(said, missing, "{w}: the note counts the FAILs that are not drawn: {:?}", p.labels.iter().find(|l| l.kind == "note"));
        assert!(p.labels.iter().any(|l| l.kind == "point" && l.text.ends_with(": FAIL")), "{w}: no word was cut short");
        let mut out = vec![];
        on_dots(&p, &format!("{w} x {h}"), &mut out);
        on_each_other(&p, &format!("{w} x {h}"), &mut out);
        assert!(out.is_empty(), "{} faults, the first: {:#?}", out.len(), &out[..out.len().min(5)]);
    }
}
