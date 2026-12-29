//! Rows 146, 167, 185 and 194 of the job list, each through the command itself. The inputs are made up.
//! The expected numbers are closed solutions, or come from a second finite element program written for this in python3, as said at each test.

mod r5b;
use r5b::*;

/// Hole in a strip: Howland's gross factor for a hole of a fifth of the width is 3.14. Ellipse in a wide plate: 1 + 2 x 40 / 20 = 5, a
/// little more in one of 1200 mm. The doubler: 168.9155 MPa from the second program. Joggle: in the flats P/t +- 6 (P d / 2) / t², and in
/// the bend the curved bar of Winkler, 618.94 for a mean of 100.
#[test]
fn row_167_local_stress_at_a_cut_out_a_doubler_and_a_joggle() {
    let f = "window.cutout";
    let (code, v, _) = with("cutout", f, &[]);
    assert_eq!(code, 0, "{v}");
    close(value(&v, "largest stress along the edge of the hole"), 168.91553, 1e-4);
    close(value(&v, "least stress along the edge of the hole"), -11.793494, 1e-4);
    let (code, _, _) = with("cutout", f, &[("allowable stress = 400", "allowable stress = 200")]);
    assert_eq!(code, 3);
    // A doubler on one side alone bends the plate.
    let (code, v, _) = with("cutout", f, &[("doubler sides = two", "doubler sides = one")]);
    assert_eq!((result(&v, "largest stress"), code), ("Not checked", 5));
    let bare = [("doubler width = 20 mm\ndoubler thickness = 2 mm\ndoubler sides = two\n", ""), ("stress y = 30", "stress y = 0"), ("shear = 20", "shear = 0")];
    let mut strip = bare.to_vec();
    strip.extend([("plate height = 300", "plate height = 200"), ("hole width = 60", "hole width = 40")]);
    let (_, v, _) = with("cutout", f, &strip);
    close(value(&v, "largest stress over the largest edge stress"), 3.14, 0.01);
    let mut wide = bare.to_vec();
    wide.extend([("plate width = 400", "plate width = 1200"), ("plate height = 300", "plate height = 1200"), ("hole width = 60", "hole width = 40"), ("hole height = 40 mm", "hole height = 80 mm")]);
    let (_, v, _) = with("cutout", f, &wide);
    close(value(&v, "largest stress over the largest edge stress"), 5.02, 0.01);
    // A rectangle of 80 x 60 with corners of 10 mm: the first two meshes are 6 % apart, and that is no PASS.
    let mut window = bare.to_vec();
    window.extend([("hole = ellipse", "hole = rectangle\ncorner radius = 10 mm"), ("hole width = 60", "hole width = 80"), ("hole height = 40", "hole height = 60"), ("factor = 1.5", "factor = 1")]);
    let (code, v, _) = with("cutout", f, &window);
    assert_eq!((result(&v, "hole edge, mesh fine enough"), result(&v, "largest stress"), code), ("Not checked", "Not checked", 5));
    window.push(("poisson ratio = 0.3", "fineness = 2\npoisson ratio = 0.3"));
    let (code, v, _) = with("cutout", f, &window);
    assert_eq!(code, 0, "{v}");
    close(value(&v, "largest stress along the edge of the hole"), 343.6, 0.003);
    refuses("cutout", f, &[("hole = ellipse", "hole = rectangle")], "a sharp corner");
    refuses("cutout", f, &[("doubler sides = two\n", "")], "doubler sides");

    let f = "clip.joggle";
    let (code, v, _) = with("joggle", f, &[]);
    assert_eq!(code, 0, "{v}");
    close(value(&v, "angle of the ramp"), 7.3179738, 1e-6);
    // Mean 20 MPa: 20 x (1 + 3 x 3 / 2) and 20 x (1 - 4.5).
    close(value(&v, "stress in the flat, one face").max(value(&v, "stress in the flat, other face")), 110., 1e-4);
    close(value(&v, "stress in the flat, one face").min(value(&v, "stress in the flat, other face")), -70., 1e-4);
    close(value(&v, "largest stress over the mean"), 6.0753285, 1e-3);
    close(value(&v, "largest stress over the mean"), 6.1893699, 0.025);
    assert_eq!(with("joggle", f, &[("allowable stress = 420", "allowable stress = 170")]).0, 3);
    // Bends of 5 mm to the middle and a length of 24 mm: the step is 10 (1 - cos a) + (24 - 10 sin a) tan a. That is 40 mm at 66.427 deg, and 88.5 mm at the
    // steepest ramp of 80 deg.
    let (code, v, _) = with("joggle", f, &[("depth = 3 mm", "depth = 40 mm")]);
    close(value(&v, "angle of the ramp"), 66.4274386, 1e-6);
    assert_eq!(code, 3);
    refuses("joggle", f, &[("depth = 3 mm", "depth = 89 mm")], "does not reach its depth");
}

const QUAD: [[usize; 2]; 8] = [[0, 0], [2, 0], [2, 2], [0, 2], [1, 0], [2, 1], [1, 2], [0, 1]];
const HEX: [[usize; 3]; 20] = [
    [0, 0, 0], [2, 0, 0], [2, 2, 0], [0, 2, 0], [0, 0, 2], [2, 0, 2], [2, 2, 2], [0, 2, 2], [1, 0, 0], [2, 1, 0],
    [1, 2, 0], [0, 1, 0], [1, 0, 2], [2, 1, 2], [1, 2, 2], [0, 1, 2], [0, 0, 1], [2, 0, 1], [2, 2, 1], [0, 2, 1],
];

/// A mesh of bricks (or, with `n[2]` 0, of plane rectangles of eight nodes) on a lattice of half steps that `place` lays into the part.
struct Grid {
    text: String,
    /// Half steps, place and number of each node.
    nodes: Vec<([usize; 3], [f64; 3], usize)>,
    elements: usize,
}

impl Grid {
    fn new(n: [usize; 3], kind: &str, place: &dyn Fn([f64; 3]) -> [f64; 3]) -> Grid {
        let mut nodes = vec![];
        let mut at = std::collections::HashMap::new();
        let mut text = String::from("*NODE\n");
        for k in 0..=2 * n[2] {
            for j in 0..=2 * n[1] {
                for i in 0..=2 * n[0] {
                    if i % 2 + j % 2 + k % 2 > 1 {
                        continue;
                    }
                    let share = |a: usize, b: usize| if b == 0 { 0. } else { a as f64 / (2 * b) as f64 };
                    let p = place([share(i, n[0]), share(j, n[1]), share(k, n[2])]);
                    let id = nodes.len() + 1;
                    text += &format!("{id}, {:.12}, {:.12}, {:.12}\n", p[0], p[1], p[2]);
                    at.insert([i, j, k], id);
                    nodes.push(([i, j, k], p, id));
                }
            }
        }
        text += &format!("*ELEMENT, TYPE={kind}, ELSET=ALL\n");
        let mut elements = 0;
        for k in 0..n[2].max(1) {
            for j in 0..n[1] {
                for i in 0..n[0] {
                    elements += 1;
                    let ids: Vec<String> = if n[2] == 0 { QUAD.iter().map(|q| at[&[2 * i + q[0], 2 * j + q[1], 0]].to_string()).collect() } else { HEX.iter().map(|q| at[&[2 * i + q[0], 2 * j + q[1], 2 * k + q[2]]].to_string()).collect() };
                    text += &format!("{elements}, {}\n", ids.join(", "));
                }
            }
        }
        Grid { text, nodes, elements }
    }
    fn set(&mut self, name: &str, pick: &dyn Fn([usize; 3]) -> bool) {
        self.text += &format!("*NSET, NSET={name}\n");
        for (at, _, id) in &self.nodes {
            if pick(*at) {
                self.text += &format!("{id},\n");
            }
        }
    }
}

/// The ring: Timoshenko's stresses in a free ring in plane stress whose temperature goes with r², 94.5 MPa at the inner edge and -94.5 at the
/// outer one. The block: held along x and y it is pressed by E a dT / (1 - nu) = 180 MPa.
#[test]
fn row_146_thermal_stress_from_a_temperature_field() {
    let d = Dir::new();
    let ring = |n: usize, name: &str| {
        // 20 to 40 mm, a quarter of the way round.
        let mut g = Grid::new([n, 2 * n, 0], "CPS8", &|p| { let (r, t) = (20. + 20. * p[0], p[1] * std::f64::consts::FRAC_PI_2); [r * t.cos(), r * t.sin(), 0.] });
        g.set("LOW", &|a| a[1] == 0);
        g.set("SIDE", &|a| a[1] == 4 * n);
        d.file(&format!("{name}.inp"), &g.text);
        let mut t = String::from("node,temperature (C)\n");
        for (_, p, id) in &g.nodes {
            t += &format!("{id},{:.9}\n", 20. + 100. * (p[0] * p[0] + p[1] * p[1]) / 1600.);
        }
        d.file(&format!("{name}.csv"), &(t + "end of the temperatures\n"));
    };
    ring(4, "coarse");
    ring(8, "fine");
    let deck = "statics solid 1\nmesh = coarse.inp\nfiner mesh = fine.inp\nmesh unit = mm\nmaterial = steel: set ALL, modulus 210 GPa, poisson 0.3, expansion 12e-6 1/K, limit 160 MPa, thickness 5 mm\ntemperatures = coarse.csv\nfiner temperatures = fine.csv\nstress free at = 20 C\nhold = LOW: y\nhold = SIDE: x\nfactor = 1.5\nend of the solid\n";
    let work = |text: &str| run(&["solid-stress", &d.file("ring.solid", text)]);
    let (code, v, err) = work(deck);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "steel, largest pull"), 94.5, 0.01);
    close(value(&v, "steel, largest pressure"), 94.5, 0.01);
    close(value(&v, "steel, von Mises"), 94.5, 0.01);
    assert_eq!(work(&deck.replace("limit 160", "limit 130")).0, 3);
    let (code, v, _) = work(&deck.replace("finer mesh = fine.inp\n", "").replace("finer temperatures = fine.csv\n", ""));
    assert_eq!((result(&v, "steel, von Mises"), code), ("Not checked", 5));
    let (code, _, err) = work(&deck.replace("stress free at = 20 C\n", ""));
    assert!(code == 2 && err.contains("stress free at"), "{err}");
    let (code, _, err) = work(&deck.replace("hold = SIDE: x\n", ""));
    assert!(code == 2 && err.contains("nothing holds the part"), "{err}");
    let (code, _, err) = work(&deck.replace("mesh = fine.inp", "mesh = coarse.inp").replace("= fine.csv", "= coarse.csv"));
    assert!(code == 2 && err.contains("proves nothing"), "{err}");

    for (n, name) in [(2, "block.inp"), (3, "block2.inp")] {
        let mut g = Grid::new([n, n, n], "C3D20", &|p| [30. * p[0], 20. * p[1], 10. * p[2]]);
        g.set("XS", &|a| a[0] == 0 || a[0] == 2 * n);
        g.set("YS", &|a| a[1] == 0 || a[1] == 2 * n);
        g.set("ZS", &|a| a[2] == 0);
        g.set("ONE", &|a| a[1] == 0);
        d.file(name, &g.text);
    }
    let block = "statics solid 1\nmesh = block.inp\nfiner mesh = block2.inp\nmesh unit = mm\nmaterial = steel: set ALL, modulus 210 GPa, poisson 0.3, expansion 12e-6 1/K, limit 250 MPa\nwarmer by = 50 K\nhold = XS: x\nhold = YS: y\nhold = ZS: z\nfactor = 1\nend of the solid\n";
    let (code, v, err) = work(block);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "steel, von Mises"), 180., 1e-6);
    close(value(&v, "steel, largest pressure"), 180., 1e-6);
    // Held along one way only: E a dT.
    let (_, v, _) = work(&block.replace("hold = YS: y", "hold = ONE: y"));
    close(value(&v, "steel, von Mises"), 126., 1e-6);
    assert_eq!(work(&block.replace("mesh = block.inp", "mesh = none.inp")).0, 2, "a file that is not there");
    let (code, _, err) = work(&block.replace("expansion 12e-6 1/K, ", ""));
    assert!(code == 2 && err.contains("has no expansion"), "{err}");
    // First order elements are refused, and so is a cut file.
    let whole = std::fs::read_to_string(d.path("block.inp")).expect("the mesh");
    d.file("block.inp", &whole.replace("C3D20", "C3D8"));
    assert_eq!(work(block).0, 2);
    d.file("block.inp", &whole[..whole.find("*NSET").expect("a set") - 20]);
    assert_eq!(work(block).0, 2);
}

const TAPE: &str = "xt 2000 MPa, xc 1200 MPa, yt 60 MPa, yc 200 MPa, zt 40 MPa, zc 200 MPa, s12 90 MPa, s23 60 MPa, s13 80 MPa";

/// The coupon at 45 degrees, pulled by 100 MPa: 50 along the fibres, 50 across them and 50 of shear, by turning the stress.
/// The ring: a quarter of a cylinder of two plies under 5 MPa inside, hoop fibres in the inner ply and fibres along the axis in the outer
/// one. The closed solution u = A r^k + B r^-k in each ply, k² = E hoop / E radial, was solved for its four constants with python3.
#[test]
fn row_185_a_curved_composite_with_its_real_fibre_angles() {
    let d = Dir::new();
    let work = |text: &str| run(&["solid-stress", &d.file("part.solid", text)]);
    for (n, name) in [([2, 2, 1], "flat.inp"), ([3, 3, 1], "flat2.inp")] {
        let mut g = Grid::new(n, "C3D20", &|p| [20. * p[0], 10. * p[1], 1. * p[2]]);
        g.set("PULL", &|a| a[0] == 2 * n[0]);
        g.set("BACK", &|a| a[0] == 0);
        g.set("A", &|a| a == [0, 0, 0]);
        g.set("B", &|a| a == [2 * n[0], 0, 0]);
        g.set("C", &|a| a == [0, 2 * n[1], 0]);
        d.file(name, &g.text);
    }
    let flat = format!("statics solid 1\nmesh = flat.inp\nfiner mesh = flat2.inp\nmesh unit = mm\nlamina = tape: e1 140 GPa, e2 9 GPa, e3 9 GPa, nu12 0.3, nu23 0.4, nu13 0.3, g12 5 GPa, g23 3.2 GPa, g13 5 GPa, {TAPE}\nply = P: set ALL, of tape, angle 45 deg\nfibre direction = 1 0 0\nhold = A: x y z\nhold = B: y z\nhold = C: z\ntraction = PULL: x 100 MPa\ntraction = BACK: x -100 MPa\nfactor = 1\nend of the solid\n");
    let (code, v, err) = work(&flat);
    assert_eq!(code, 0, "{v}{err}");
    for name in ["P, 11 pull", "P, 22 pull", "P, 12"] {
        close(value(&v, name), 50., 1e-6);
    }
    // Along the fibres, and straight across them, where the ply breaks at 60 MPa.
    let (_, v, _) = work(&flat.replace("angle 45", "angle 0"));
    close(value(&v, "P, 11 pull"), 100., 1e-6);
    let (code, v, _) = work(&flat.replace("angle 45", "angle 90"));
    assert_eq!((result(&v, "P, 22 pull"), code), ("FAIL", 3));
    let (code, v, _) = work(&flat.replace("yt 60 MPa, ", ""));
    assert_eq!((result(&v, "P, 22 pull"), code), ("Not checked", 5));
    let (code, v, _) = work(&flat.replace("traction = PULL: x 100 MPa\ntraction = BACK: x -100 MPa\n", ""));
    assert_eq!((result(&v, "stress"), code), ("Not checked", 5));
    let (code, _, err) = work(&flat.replace("fibre direction = 1 0 0", "fibre direction = 0 0 1"));
    assert!(code == 2 && err.contains("square to its layer"), "{err}");
    let (code, _, err) = work(&flat.replace("nu12 0.3", "nu12 1").replace("e2 9 GPa", "e2 150 GPa"));
    assert!(code == 2 && err.contains("no material could have them"), "{err}");

    for (round, deep, name) in [(8, 2, "ring"), (12, 3, "ring2")] {
        // The first direction runs round, the second along the axis and the third outwards: 10 to 14 mm, the plies meet at 12 mm.
        let mut g = Grid::new([round, 1, 2 * deep], "C3D20", &|p| { let (t, r) = (p[0] * std::f64::consts::FRAC_PI_2, 10. + 4. * p[2]); [r * t.cos(), r * t.sin(), p[1]] });
        g.set("LOW", &|a| a[0] == 0);
        g.set("SIDE", &|a| a[0] == 2 * round);
        g.set("FRONT", &|a| a[1] == 0);
        g.set("INNER", &|a| a[2] == 0);
        let inner = round * deep;
        g.text += &format!("*ELSET, ELSET=PLY1, GENERATE\n1, {inner}, 1\n*ELSET, ELSET=PLY2, GENERATE\n{}, {}, 1\n", inner + 1, g.elements);
        d.file(&format!("{name}.inp"), &g.text);
        // A draping gives each element the way of its fibres at its middle.
        let mut t = String::from("element,x,y,z\n");
        for e in 0..g.elements {
            let a = ((e % round) as f64 + 0.5) / round as f64 * std::f64::consts::FRAC_PI_2;
            t += &format!("{},{:.9},{:.9},0\n", e + 1, -a.sin(), a.cos());
        }
        d.file(&format!("{name}.csv"), &(t + "end of the fibres\n"));
    }
    let ring = format!("statics solid 1\nmesh = ring.inp\nfiner mesh = ring2.inp\nmesh unit = mm\nlamina = tape: e1 140 GPa, e2 10 GPa, e3 10 GPa, nu12 0, nu23 0, nu13 0, g12 5 GPa, g23 4 GPa, g13 5 GPa, {TAPE}\nply = P1: set PLY1, of tape, angle 0 deg\nply = P2: set PLY2, of tape, angle 90 deg\nfibres = ring.csv\nfiner fibres = ring2.csv\nhold = LOW: y\nhold = SIDE: x\nhold = FRONT: z\npressure = INNER: 5 MPa\nfactor = 1.5\nend of the solid\n");
    let (code, v, err) = work(&ring);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "P1, 11 pull"), 30.232427, 0.01);
    close(value(&v, "P2, 22 pull"), 1.4147941, 0.01);
    close(value(&v, "P1, 33 pressure"), 5., 0.03);
    close(value(&v, "P2, 33 pressure"), 0.21638, 0.05);
    // One straight direction for all is not how the fibres lie: at the far end of the quarter it stands square to the ply.
    let (code, _, _) = work(&ring.replace("fibres = ring.csv\nfiner fibres = ring2.csv", "fibre direction = 0 1 0"));
    assert_eq!(code, 2);
    // The supports carry what the pressure pushes: 5 MPa x 10 mm x 1 mm along each axis.
    close(value(&v, "loads along x"), 0.05, 1e-3);
    close(value(&v, "supports along x"), -0.05, 1e-3);
}

/// A plate meshed on n by 2 n rectangles, with a crack along its middle from the edge to its centre: the elements above the crack have
/// nodes of their own there, 100000 higher.
fn cracked(n: usize, kind: &str, place: &dyn Fn([f64; 3]) -> [f64; 3]) -> Grid {
    let mut g = Grid::new([n, 2 * n, 0], kind, place);
    let twin = |id: usize| id + 100_000;
    let on: std::collections::HashSet<usize> = g.nodes.iter().filter(|x| x.0[1] == 2 * n && x.0[0] < n).map(|x| x.2).collect();
    let more: String = g.nodes.iter().filter(|x| on.contains(&x.2)).map(|x| format!("{}, {:.12}, {:.12}\n", twin(x.2), x.1[0], x.1[1])).collect();
    let (head, body) = g.text.split_at(g.text.find("*ELEMENT").expect("elements"));
    let mut lines: Vec<String> = body.lines().map(String::from).collect();
    for l in lines.iter_mut().skip(1) {
        let v: Vec<usize> = l.split(", ").map(|x| x.parse().expect("a number")).collect();
        if v[0] > n * n {
            let ids: Vec<String> = v.iter().enumerate().map(|(i, x)| (if i > 0 && on.contains(x) { twin(*x) } else { *x }).to_string()).collect();
            *l = ids.join(", ");
        }
    }
    let text = format!("{head}{more}{}\n", lines.join("\n"));
    g.text = text;
    g
}

/// A plate of 20 x 40 mm with a crack from its edge to its middle. Tada, Paris and Irwin: K = s sqrt(pi a) (1.12 - 0.231 x + 10.55 x² - 21.72 x³
/// + 30.39 x⁴) with x = a / W, good to 0.5 %: 2.8264 sqrt(pi x 0.01) x 100 MPa = 50.097 MPa√m.
/// The integral itself is held against the exact movements round a tip that is opened and slid together, turned by 30 degrees.
#[test]
fn row_194_stress_intensity_of_a_crack_in_a_part_of_any_shape() {
    let d = Dir::new();
    for (n, name) in [(10, "crack.inp"), (20, "crack2.inp")] {
        let mut g = cracked(n, "CPS8", &|p| [20. * p[0], 40. * p[1] - 20., 0.]);
        g.set("TIP", &|a| a == [n, 2 * n, 0]);
        g.set("TOP", &|a| a[1] == 4 * n);
        g.set("BOTTOM", &|a| a[1] == 0);
        g.set("RIGHT", &|a| a == [2 * n, 2 * n, 0]);
        g.set("CORNER", &|a| a == [2 * n, 4 * n, 0]);
        d.file(name, &g.text);
    }
    let deck = "statics solid 1\nmesh = crack.inp\nfiner mesh = crack2.inp\nmesh unit = mm\nmaterial = al: set ALL, modulus 70 GPa, poisson 0.3, thickness 2 mm\nhold = RIGHT: x y\nhold = CORNER: x\ntraction = TOP: y 100 MPa\ntraction = BOTTOM: y -100 MPa\ncrack tip = TIP\ncrack direction = 1 0\nring = 8 mm\nfracture toughness = 80 MPa m^0.5\nfactor = 1.5\nend of the solid\n";
    let work = |text: &str| run(&["crack-field", &d.file("plate.solid", text)]);
    let (code, v, err) = work(deck);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "K1, opening"), 50.0965, 0.006);
    assert!(value(&v, "K2, sliding").abs() < 0.01);
    // 80 / (1.5 x 49.944) - 1.
    close(margin(&v, "stress intensity"), 0.06786, 0.02);
    assert_eq!(work(&deck.replace("= 80 MPa", "= 70 MPa")).0, 3);
    let (code, v, _) = work(&deck.replace("finer mesh = crack2.inp\n", ""));
    assert_eq!((result(&v, "stress intensity"), code), ("Not checked", 5));
    // Pressed shut.
    let (code, v, _) = work(&deck.replace("y 100 MPa", "y -99 MPa").replace("y -100 MPa", "y 99 MPa"));
    assert_eq!((result(&v, "stress intensity"), code), ("Not checked", 5));
    let (code, _, err) = work(&deck.replace("crack tip = TIP", "crack tip = TOP"));
    assert!(code == 2 && err.contains("one node"), "{err}");

    // K1 3 and K2 -2 MPa√m, in a square of 20 mm that is turned with its crack by 30 degrees.
    let (cw, sw) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let g = cracked(10, "CPE8", &|p| { let (x, y) = (20. * p[0] - 10., 20. * p[1] - 10.); [x * cw - y * sw, x * sw + y * cw, 0.] });
    let mesh = statics::fem::Mesh::read(&g.text, 1e-3).expect("a mesh");
    let (e, nu) = (70e9, 0.3);
    let (mu, kappa) = (e / 2.6, 3. - 4. * nu);
    let mut u = vec![];
    for (p, id) in mesh.nodes.iter().zip(&mesh.ids) {
        let (x, y) = (p[0] * cw + p[1] * sw, -p[0] * sw + p[1] * cw);
        // On the crack the lower face stands at -180 degrees and the upper one at 180.
        let t = if y.abs() < 1e-9 && x < -1e-9 { (if *id > 100_000 { 1. } else { -1. }) * std::f64::consts::FRAC_PI_2 } else { y.atan2(x) / 2. };
        let f = (x.hypot(y) / (2. * std::f64::consts::PI)).sqrt() / (2. * mu);
        let (s, c) = (t.sin(), t.cos());
        let along = 3e6 * f * c * (kappa - 1. + 2. * s * s) - 2e6 * f * s * (kappa + 1. + 2. * c * c);
        let across = 3e6 * f * s * (kappa + 1. - 2. * c * c) + 2e6 * f * c * (kappa - 1. - 2. * s * s);
        u.extend([along * cw - across * sw, along * sw + across * cw]);
    }
    let count = mesh.elements.len();
    let solved = statics::solidjobs::Solved { stuff: vec![statics::fem::Stuff::even(e, nu, 0.).expect("a material")], of: vec![0; count], axes: vec![statics::fem::Axes::Whole; count], thickness: vec![1.; count], warm: None, u, support: [0.; 3], load: [0.; 3], mesh };
    let k = statics::solidjobs::intensity(&solved, [0.; 3], [cw, sw], 9e-3, e, nu).expect("worked");
    close(k[0], 3e6, 0.01);
    close(k[1], -2e6, 0.01);
}
