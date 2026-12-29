//! Rows 147, 150, 153 and 154 of the job list, each through the command itself. The inputs are made up; the expected numbers are closed
//! solutions or worked by hand, as said at each test.

mod r5b;
use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
use r5b::*;

/// A STEP file with one box from the origin.
fn block(size: [f64; 3]) -> String {
    boxes(&[Piece { name: "block", size, density: None }], &[Group { name: "top", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] }])
}

/// A bar of 100 x 10 x 10 mm: 20 C + 10 W x 0.1 m / (167 W/m/K x 1e-4 m²) = 79.880 C at its hot end.
/// A fin of 50 x 20 x 2 mm: the fin equation gives 13.8422 W and 38.462 C at the tip, with m L = 1.8148.
/// A pipe of 10 and 20 mm radius, 10 mm long: 80 K / (ln 2 / (2 pi k L) + 1 / (h 2 pi ro L)) = 48.2623 W.
#[test]
fn row_154_a_thermal_solve_on_a_step_part() {
    let d = Dir::new();
    d.file("bar.step", &block([100., 10., 10.]));
    let bar = "statics heat 1\nmodel = bar.step\nconductivity = 167 W/m/K\nface = cold: at x 0 mm, temperature 20 C\nface = chip: at x 100 mm, heat 10 W\nlimit = 90 C\ncells = 30\nend of the heat\n";
    let work = |text: &str| run(&["heat-solve", &d.file("part.heat", text)]);
    let (code, v, err) = work(bar);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "hottest"), 79.8802, 0.005);
    close(value(&v, "cold, heat let in"), -10., 1e-6);
    close(value(&v, "chip, area"), 100., 1e-4);
    assert_eq!(work(&bar.replace("limit = 90 C", "limit = 70 C")).0, 3);
    let (code, v, _) = work(&bar.replace("limit = 90 C\n", ""));
    assert_eq!((result(&v, "hottest place"), code), ("Not checked", 5));
    // The heat through a window of the far end is the same heat, and its spot is hotter than the even end.
    let (_, v, _) = work(&bar.replace("at x 100 mm, heat", "at x 100 mm, y 0 mm to 5 mm, z 0 mm to 5 mm, heat"));
    close(value(&v, "chip, area"), 25., 0.05);
    assert!(value(&v, "hottest") > 82.);
    for (old, new, word) in [("chip: at x 100 mm", "chip: at x 90 mm", "was not found"), ("temperature 20 C", "heat 1 W", "lets the heat out"), ("at x 0 mm, temperature 20 C", "at x 0 mm, film 0 W/m2/K, air 20 C", "film of more than 0"), ("model = bar.step", "model = bar.step\nmodel unit = mm", "says its own unit")] {
        let (code, _, err) = work(&bar.replace(old, new));
        assert!(code == 2 && err.contains(word), "{err}");
    }

    d.file("fin.step", &block([50., 20., 2.]));
    let (code, v, err) = work("statics heat 1\nmodel = fin.step\nconductivity = 167 W/m/K\nface = root: at x 0 mm, temperature 80 C\nface = air: rest, film 200 W/m2/K, air 20 C\nlimit = 81 C\ncells = 50\nend of the heat\n");
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "root, heat let in"), 13.842242, 0.015);
    close(value(&v, "coldest") - 20., 18.46214, 0.02);

    let (points, faces) = quarter_solid::make::tube(0., 10., 20., 10., 96);
    let stl = quarter_solid::make::stl(&quarter_solid::make::one("pipe", (points, faces)), "pipe");
    std::fs::write(d.path("pipe.stl"), stl).expect("written");
    let pipe = "statics heat 1\nmodel = pipe.stl\nmodel unit = mm\nconductivity = 167 W/m/K\nface = inside: round x 0 mm; 0 mm; 10 mm, temperature 100 C\nface = outside: round x 0 mm; 0 mm; 20 mm, film 500 W/m2/K, air 20 C\nlimit = 101 C\ncells = 30\nend of the heat\n";
    let (_, v, err) = work(pipe);
    assert!(!v.is_null(), "{err}");
    close(value(&v, "inside, heat let in"), 48.2623, 0.015);
    // The two ends were taken by no line: 2 pi (20² - 10²) mm² let nothing through.
    assert!(v["notes"][0].as_str().is_some_and(|n| n.contains("taken by no line")), "{v}");
    assert_eq!(work(&pipe.replace("model unit = mm\n", "")).0, 2);
}

/// A field of 20 C + 1 K for each millimetre along x on a block of 50 mm: every colour is known, 20 C at one end and 70 C at the other.
#[test]
fn row_147_a_temperature_map_on_the_part() {
    let d = Dir::new();
    let step = d.file("block.step", &block([50., 20., 10.]));
    let field = |name: &str, blank: bool| {
        let mut t = String::from("x (mm),y (mm),z (mm),temperature (C)\n");
        for x in [0., 5., 15., 25., 35., 50.] {
            for y in [0., 20.] {
                for z in [0., 10.] {
                    t += &if blank && x > 20. { format!("{x},{y},{z},\n") } else { format!("{x},{y},{z},{}\n", 20. + x) };
                }
            }
        }
        d.file(name, &(t + "end of the field\n"))
    };
    let whole = field("whole.csv", false);
    let svg = d.path("map.svg");
    let (code, v, err) = run(&["heat-map", &step, "--field", &whole, "--svg", &svg, "--limit", "80 C"]);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "hottest on the surface"), 70., 1e-4);
    close(value(&v, "coldest on the surface"), 20., 1e-4);
    close(value(&v, "surface with data"), 100., 1e-9);
    let picture = std::fs::read_to_string(&svg).expect("the picture");
    let view = picture.split("<g id=\"view1\">").nth(1).and_then(|s| s.split("</g>").next()).expect("the first view");
    // The temperature that each piece says, its colour, and how far right it stands.
    let pieces: Vec<(f64, String, f64)> = view.lines().filter(|l| l.starts_with("<polygon")).map(|l| {
        let get = |k: &str| l.split(&format!("{k}=\"")).nth(1).and_then(|s| s.split('"').next()).expect("an attribute").to_string();
        (get("data-c").parse().expect("a number"), get("fill"), get("points").split(',').next().expect("a place").parse().expect("a number"))
    }).collect();
    assert!(pieces.len() > 50, "{}", pieces.len());
    let red = |s: &str| i32::from_str_radix(&s[1..3], 16).expect("a colour");
    for (t, fill, _) in &pieces {
        assert!((20. ..=70.).contains(t));
        // The third decimal of the temperature is cut, so a colour may be one step off.
        assert!((red(fill) - red(&statics::heatmap::shade((t - 20.) / 50.))).abs() <= 1, "{t} {fill}");
    }
    let by = |a: &&(f64, String, f64), b: &&(f64, String, f64)| a.0.total_cmp(&b.0);
    let (cold, hot) = (pieces.iter().min_by(by).expect("one"), pieces.iter().max_by(by).expect("one"));
    assert!(hot.2 > cold.2 && hot.0 > 65. && cold.0 < 25.);
    assert!(picture.contains(">70 °C<") && picture.contains(">45 °C<") && picture.contains(">20 °C<") && !picture.contains("grey: no data"));
    // The picture is never written over, and the limit holds.
    assert_eq!(run(&["heat-map", &step, "--field", &whole, "--svg", &svg]).0, 2);
    assert_eq!(run(&["heat-map", &step, "--field", &whole, "--svg", &d.path("b.svg"), "--limit", "60 C"]).0, 3);
    // Half of the part has no data: it is grey, and not called fine.
    let half = field("half.csv", true);
    let (code, v, _) = run(&["heat-map", &step, "--field", &half, "--svg", &d.path("c.svg"), "--limit", "80 C"]);
    assert_eq!((result(&v, "the field covers the part"), code), ("Not checked", 5));
    assert!(std::fs::read_to_string(d.path("c.svg")).expect("the picture").contains("grey: no data"));
    // A row that is missing, and a heading without its unit.
    let text = std::fs::read_to_string(&whole).expect("the field");
    for (old, new, word) in [("0,0,0,20\n", "", "no full grid"), ("x (mm)", "x", "has no unit"), ("end of the field\n", "", "may be cut")] {
        let bad = d.file("bad.csv", &text.replacen(old, new, 1));
        let (code, _, err) = run(&["heat-map", &step, "--field", &bad, "--svg", &d.path("d.svg")]);
        assert!(code == 2 && err.contains(word), "{err}");
    }
}

/// By hand: in 1.2 x (2 x 0.001 m² x 5 m/s + 0.001 x 10) = 0.024 kg/s; out 1.2 x (0.002 x 6 + 0.001 x 7.95) = 0.02394 kg/s, 0.25 % less.
/// Pressures (2 x 100 + 130) / 3 = 110 Pa and (2 x 10 + 25) / 3 = 15 Pa: a drop of 95 Pa.
#[test]
fn row_150_flow_results_against_a_specification() {
    let d = Dir::new();
    d.file("in.csv", "area (mm2),normal velocity (m/s),pressure (Pa),wall distance (m)\n1000,-5,100,0.1\n1000,-5,100,0.1\n1000,-10,130,0.2\nend of the export\n");
    // The same kind of table from another solver: vectors, and another unit.
    d.file("out.csv", "Sf_x (m2);Sf_y (m2);Sf_z (m2);U:0 (m/s);U:1 (m/s);U:2 (m/s);p (kPa)\n0;0.002;0;1;6;0;0.01\n0.0006;0;0.0008;4.77;0;6.36;0.025\nend of the export\n");
    d.file("cells.csv", "u (m/s),v (m/s),w (m/s),pressure (Pa)\n3,4,0,90\n6,8,0,140\n1,0,0,20\nend of the export\n");
    let deck = "statics cfd 1\ndensity = 1.2 kg/m3\ninlet = intake: in.csv\noutlet = grille: out.csv\ninside = cells: cells.csv\nmass balance = 0.5 %\nflow = 0.024 kg/s within 1 %\nlargest velocity = 12 m/s\npressure drop = 100 Pa\nlargest pressure = 150 Pa\nend of the cfd\n";
    let work = |text: &str| run(&["cfd-check", &d.file("duct.cfd", text)]);
    let (code, v, err) = work(deck);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("intake, flow in", 0.024), ("grille, flow out", 0.02394), ("intake, mean pressure", 110.), ("grille, mean pressure", 15.), ("pressure drop", 95.), ("largest velocity", 10.), ("largest pressure", 140.)]);
    close(margin(&v, "mass balance"), 0.25, 1e-6);
    for (old, new, name) in [("balance = 0.5 %", "balance = 0.2 %", "mass balance"), ("0.024 kg/s within", "0.03 kg/s within", "flow"), ("velocity = 12", "velocity = 9", "largest velocity"), ("drop = 100", "drop = 90", "pressure drop"), ("pressure = 150", "pressure = 135", "largest pressure")] {
        let (code, v, _) = work(&deck.replace(old, new));
        assert_eq!((result(&v, name), code), ("FAIL", 3), "{name}");
    }
    // The openings alone do not show the largest velocity.
    let (code, v, _) = work(&deck.replace("inside = cells: cells.csv\n", ""));
    assert_eq!((result(&v, "largest velocity"), code), ("Not checked", 5));
    for (old, new, word) in [("density = 1.2 kg/m3\n", "", "density is either typed"), ("inlet = intake: in.csv", "inlet = intake: in.csv, rows 4", "4 rows were said"), ("outlet = grille: out.csv\n", "", "inlet and an outlet"), ("outlet = grille: out.csv", "outlet = grille: in.csv", "there twice")] {
        let (code, _, err) = work(&deck.replace(old, new));
        assert!(code == 2 && err.contains(word), "{err}");
    }
    d.file("in.csv", "area (mm2),normal velocity,pressure (Pa)\n1000,-5,100\nend of the export\n");
    let (code, _, err) = work(deck);
    assert!(code == 2 && err.contains("has no unit"), "{err}");
}
