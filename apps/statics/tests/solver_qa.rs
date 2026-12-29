//! The solvers of `fe`, `solid-stress` and `crack-field` against closed solutions, and the ways in which a mesh can make a stress that is wrong
//! and looks right. The inputs are made up, and each expected number is worked out beside its test.

mod r5b;
use r5b::*;
use statics::{fem, solidmesh};

/// A mesh in the .inp form, its numbers from 1.
fn inp(at: &[[f64; 3]], kind: &str, elements: &[Vec<usize>]) -> String {
    let mut s = String::from("*NODE\n");
    at.iter().enumerate().for_each(|(i, p)| s += &format!("{}, {:?}, {:?}, {:?}\n", i + 1, p[0], p[1], p[2]));
    s += &format!("*ELEMENT, TYPE={kind}, ELSET=ALL\n");
    elements.iter().enumerate().for_each(|(i, e)| s += &format!("{}, {}\n", i + 1, e.iter().map(|n| (n + 1).to_string()).collect::<Vec<_>>().join(", ")));
    s
}

const TET: [[f64; 3]; 4] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
const TRI: [[f64; 3]; 6] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0.5, 0., 0.], [0.5, 0.5, 0.], [0., 0.5, 0.]];

/// Twice the same element is twice the stiffness and half the stress. A plane that leans by 60 degrees would be worked as its shadow of half the width.
#[test]
fn a_mesh_that_would_be_worked_wrong_is_refused() {
    let solid = |t: &str| solidmesh::read(t, 1.).err().unwrap_or_default();
    let plane = |t: &str| fem::Mesh::read(t, 1.).err().unwrap_or_default();
    let one = inp(&TET, "C3D4", &[vec![0, 1, 2, 3]]);
    assert_eq!(solid(&one), "");
    assert!(solid(&inp(&TET, "C3D4", &[vec![0, 1, 2, 3], vec![1, 2, 0, 3]])).contains("same nodes"));
    let mut both = TET.to_vec();
    both.extend([[2., 0., 0.], [3., 0., 0.], [3., 1., 0.], [2., 1., 0.], [2., 0., 1.], [3., 0., 1.], [3., 1., 1.], [2., 1., 1.]]);
    assert!(solid(&format!("{}*ELEMENT, TYPE=C3D8\n2, 5, 6, 7, 8, 9, 10, 11, 12\n", inp(&both, "C3D4", &[vec![0, 1, 2, 3]]))).contains("different kinds"));
    // What the file joins or holds beside the mesh is not read, and that is told.
    let left = solidmesh::read(&format!("{one}*TIE, NAME=T\nA, B\n"), 1.).expect("a mesh").left;
    assert!(left.contains("*TIE"), "{left:?}");

    let nodes = vec![0, 1, 2, 3, 4, 5];
    assert_eq!(plane(&inp(&TRI, "CPS6", &[nodes.clone()])), "");
    assert!(plane(&inp(&TRI, "CPS6", &[nodes.clone(), nodes.clone()])).contains("same nodes"));
    let leans = TRI.map(|p| [p[0] * 0.5, p[1], p[0] * 0.75f64.sqrt()]);
    assert!(plane(&inp(&leans, "CPS6", &[nodes])).contains("one plane"));
}

/// The answer of `fe` to a model beside these meshes.
fn fe(meshes: &[(&str, String)], text: &str) -> (i32, serde_json::Value, String) {
    let d = Dir::new();
    meshes.iter().for_each(|(n, m)| { d.file(n, m); });
    run(&["fe", &d.file("a.fe", &format!("statics fe 1\nmesh unit = mm\n{text}\nend of the model\n"))])
}

const MISES: &str = "largest von Mises stress";

/// A quarter of a tube of 2 mm length about z, `round` bricks round the quarter and `deep` through the wall.
fn tube(inner: f64, outer: f64, round: usize, deep: usize) -> String {
    let mut at = vec![];
    for k in 0..2 {
        for i in 0..=round {
            let t = std::f64::consts::FRAC_PI_2 * i as f64 / round as f64;
            let (c, s) = (if i == round { 0. } else { t.cos() }, if i == 0 { 0. } else { t.sin() });
            for j in 0..=deep {
                let r = inner + (outer - inner) * j as f64 / deep as f64;
                at.push([r * c, r * s, 2. * k as f64]);
            }
        }
    }
    let id = |i: usize, j: usize, k: usize| k * (round + 1) * (deep + 1) + i * (deep + 1) + j;
    let mut elements: Vec<Vec<usize>> = vec![];
    for i in 0..round {
        for j in 0..deep {
            elements.push((0..2).flat_map(|k| [id(i, j, k), id(i, j + 1, k), id(i + 1, j + 1, k), id(i + 1, j, k)]).collect());
        }
    }
    inp(&at, "C3D8", &elements)
}

/// Lame's tube with open ends: at the bore the stress round it is p (b2 + a2) / (b2 - a2), and through the wall -p. With a 10, b 20 mm and 100 MPa
/// that is 166.67 and -100 MPa, von Mises 233.33. With a 49.5, b 50 mm and 1 MPa it is 99.50 and -1, von Mises 100.00: there the pressure went onto
/// both walls, which lie within 2 percent of each other, and the stress was next to nothing.
#[test]
fn pressure_in_a_tube_is_that_of_lame_also_in_a_thin_one() {
    let deck = |r: f64, p: f64| format!("job = static\nmesh = a.inp\nE = 200 GPa\nnu = 0.3\nfix = plane x 0 mm: x\nfix = plane y 0 mm: y\nfix = plane z 0 mm: z\nload = cylinder z 0 0 0 radius {r} mm: pressure {p} MPa");
    let (_, v, err) = fe(&[("a.inp", tube(10., 20., 32, 16))], &deck(10., 100.));
    assert!(err.is_empty(), "{err}");
    close(value(&v, MISES), 233.33, 0.04);
    let (_, v, err) = fe(&[("a.inp", tube(49.5, 50., 80, 1))], &deck(49.5, 1.));
    assert!(err.is_empty(), "{err}");
    close(value(&v, MISES), 100., 0.04);
    // Walls that are nearer than that cannot be told apart by a radius.
    let (code, _, err) = fe(&[("a.inp", tube(49.85, 50., 80, 1))], &deck(50., 1.));
    assert!(code == 2 && err.contains("thin tube"), "{err}");
}

/// A bar of 10 x 10 mm along x with these stations: bricks, or six tetrahedra of 4 nodes in each cell.
fn bar(along: &[f64], n: usize, bricks: bool) -> String {
    let mut at = vec![];
    for x in along {
        for j in 0..=n {
            for k in 0..=n {
                at.push([*x, 10. * j as f64 / n as f64, 10. * k as f64 / n as f64]);
            }
        }
    }
    let id = |i: usize, j: usize, k: usize| (i * (n + 1) + j) * (n + 1) + k;
    let mut elements: Vec<Vec<usize>> = vec![];
    for i in 0..along.len() - 1 {
        for j in 0..n {
            for k in 0..n {
                let c = [id(i, j, k), id(i + 1, j, k), id(i + 1, j + 1, k), id(i, j + 1, k), id(i, j, k + 1), id(i + 1, j, k + 1), id(i + 1, j + 1, k + 1), id(i, j + 1, k + 1)];
                if bricks {
                    elements.push(c.to_vec());
                } else {
                    elements.extend([[0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6], [0, 5, 1, 6usize]].map(|t| t.map(|m| c[m]).to_vec()));
                }
            }
        }
    }
    inp(&at, if bricks { "C3D8" } else { "C3D4" }, &elements)
}

fn even(n: usize) -> Vec<f64> {
    (0..=n).map(|i| 100. * i as f64 / n as f64).collect()
}

/// A beam of 100 mm under 100 N at its end: at 25 mm from the support 100 x 75 x 5 / 833.33 = 45 MPa. A second mesh that is finer only in the far half gives the
/// same number again, and says nothing about it.
#[test]
fn a_mesh_that_is_finer_somewhere_else_proves_no_stress() {
    let deck = "job = static\nmesh = a.inp\nfiner mesh = b.inp\nE = 200 GPa\nnu = 0.3\nfix = plane x 0 mm: x y z\nload = plane x 100 mm: force 0 0 -100 N\nstress away from = plane x 0 mm, 24.9 mm\nallowable stress = 200 MPa\nsafety factor = 2";
    let mut far: Vec<f64> = (0..4).map(|i| 12.5 * i as f64).collect();
    far.extend((0..=24).map(|i| 50. + 50. * i as f64 / 24.));
    let (_, v, err) = fe(&[("a.inp", bar(&even(8), 2, true)), ("b.inp", bar(&far, 2, true))], deck);
    assert!(err.is_empty(), "{err}");
    close(value(&v, MISES), 45., 0.05);
    assert_eq!(result(&v, MISES), "Not checked");
    assert!(check(&v, MISES)["detail"].as_str().is_some_and(|d| d.contains("times as fine")), "{v}");
    let (_, v, _) = fe(&[("a.inp", bar(&even(8), 2, true)), ("b.inp", bar(&even(16), 4, true))], deck);
    assert_eq!(result(&v, MISES), "PASS", "{v}");
}

/// Pulled evenly by 100 MPa every element gives 100 MPa. Near a Poisson's ratio of 0.5 a tetrahedron of 4 nodes locks as soon as the stress is not even, on every mesh.
#[test]
fn elements_that_lock_do_not_pass() {
    let deck = |nu: &str| format!("job = static\nmesh = a.inp\nfiner mesh = b.inp\nE = 200 GPa\nnu = {nu}\nfix = plane x 0 mm: x\nfix = plane y 0 mm: y\nfix = plane z 0 mm: z\nload = plane x 100 mm: pressure -100 MPa\nallowable stress = 150 MPa\nsafety factor = 1");
    for (nu, say) in [("0.3", "PASS"), ("0.45", "Not checked")] {
        let (_, v, err) = fe(&[("a.inp", bar(&even(4), 1, false)), ("b.inp", bar(&even(8), 2, false))], &deck(nu));
        assert!(err.is_empty(), "{err}");
        close(value(&v, MISES), 100., 1e-5);
        assert_eq!(result(&v, MISES), say, "{nu}: {v}");
    }
}

/// Two elements whose nodes stand at the same places without being the same ones are not joined, and a flat element has no shape.
#[test]
fn a_seam_and_a_flat_element_are_seen() {
    let mut at = TET.to_vec();
    at.extend([TET[1], TET[2], TET[3], [1., 1., 1.]]);
    let apart = solidmesh::read(&inp(&at, "C3D4", &[vec![0, 1, 2, 3], vec![4, 5, 6, 7]]), 1.).expect("a mesh");
    assert_eq!(solidmesh::doubled(&apart), 3);
    let shape = |p: &[[f64; 3]]| solidmesh::shape_near(&solidmesh::read(&inp(p, "C3D4", &[vec![0, 1, 2, 3]]), 1.).expect("a mesh"), p[0]);
    // A tetrahedron with equal edges is 1. The corner of a cube: 12 x (1 / 2)^(2/3) / 9.
    close(shape(&[[0., 0., 0.], [1., 1., 0.], [0., 1., 1.], [1., 0., 1.]]), 1., 1e-9);
    close(shape(&TET), 12. * 0.5f64.powf(2. / 3.) / 9., 1e-9);
    assert!(shape(&[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0.3, 0.3, 0.001]]) < 0.1);
}

/// Rectangles of 8 nodes on a lattice whose columns stand at `x` and rows at `y`, with sets of nodes by their half steps.
fn plate(x: &[f64], y: &[f64], sets: &[(&str, &dyn Fn(usize, usize) -> bool)]) -> String {
    let half = |v: &[f64], i: usize| if i % 2 == 0 { v[i / 2] } else { (v[i / 2] + v[i / 2 + 1]) / 2. };
    let (mut at, mut id, mut steps) = (vec![], std::collections::HashMap::new(), vec![]);
    for j in 0..2 * y.len() - 1 {
        for i in 0..2 * x.len() - 1 {
            if i % 2 + j % 2 < 2 {
                id.insert((i, j), at.len());
                at.push([half(x, i), half(y, j), 0.]);
                steps.push((i, j));
            }
        }
    }
    let mut elements: Vec<Vec<usize>> = vec![];
    for j in 0..y.len() - 1 {
        for i in 0..x.len() - 1 {
            elements.push([(0usize, 0usize), (2, 0), (2, 2), (0, 2), (1, 0), (2, 1), (1, 2), (0, 1)].iter().map(|(a, b)| id[&(2 * i + a, 2 * j + b)]).collect());
        }
    }
    let mut text = inp(&at, "CPS8", &elements);
    for (name, pick) in sets {
        text += &format!("*NSET, NSET={name}\n");
        steps.iter().enumerate().filter(|(_, s)| pick(s.0, s.1)).for_each(|(n, _)| text += &format!("{}\n", n + 1));
    }
    text
}

/// A strip of 100 x 10 x 1 mm held at one end with 10 N across the other: 10 x 100 x 5 / 83.33 = 60 MPa and more at the corner of the support. The second mesh has more nodes, and
/// none of them there.
#[test]
fn a_solid_that_is_finer_somewhere_else_proves_no_stress() {
    let d = Dir::new();
    let rows = [0., 5., 10.];
    let mesh = |x: &[f64]| { let last = 2 * x.len() - 2; plate(x, &rows, &[("LOW", &|i, _| i == 0), ("END", &move |i, _| i == last)]) };
    let mut far = vec![0., 25., 50.];
    far.extend((1..=10).map(|i| 50. + 5. * i as f64));
    d.file("a.inp", &mesh(&[0., 25., 50., 75., 100.]));
    d.file("b.inp", &mesh(&far));
    let deck = "statics solid 1\nmesh = a.inp\nfiner mesh = b.inp\nmesh unit = mm\nmaterial = steel: set ALL, modulus 210 GPa, poisson 0.3, limit 100000 MPa, thickness 1 mm\nhold = LOW: x y\nforce = END: y -10 N\nfactor = 1\nend of the solid\n";
    let (code, v, err) = run(&["solid-stress", &d.file("a.solid", deck)]);
    assert_eq!((result(&v, "steel, von Mises"), code), ("Not checked", 5), "{v}{err}");
    assert!(check(&v, "steel, von Mises")["detail"].as_str().is_some_and(|x| x.contains("hardly smaller")), "{v}");
    assert!(value(&v, "steel, von Mises") > 50., "{v}");
}

/// A coupon of two bricks of 20 nodes, 20 x 10 x 1 mm, along x. With `turned` the second one is numbered from another face.
fn coupon(turned: bool) -> String {
    const HEX: [[usize; 3]; 20] = [
        [0, 0, 0], [2, 0, 0], [2, 2, 0], [0, 2, 0], [0, 0, 2], [2, 0, 2], [2, 2, 2], [0, 2, 2], [1, 0, 0], [2, 1, 0],
        [1, 2, 0], [0, 1, 0], [1, 0, 2], [2, 1, 2], [1, 2, 2], [0, 1, 2], [0, 0, 1], [2, 0, 1], [2, 2, 1], [0, 2, 1],
    ];
    let mut at: Vec<[f64; 3]> = vec![];
    let mut elements = vec![];
    for e in 0..2 {
        let nodes: Vec<usize> = HEX.iter().map(|q| {
            let q = if turned && e == 1 { [q[1], q[2], q[0]] } else { *q };
            let p = [10. * e as f64 + 5. * q[0] as f64, 5. * q[1] as f64, 0.5 * q[2] as f64];
            at.iter().position(|x| *x == p).unwrap_or_else(|| { at.push(p); at.len() - 1 })
        }).collect();
        elements.push(nodes);
    }
    let mut text = inp(&at, "C3D20", &elements);
    let pick = |name: &str, f: &dyn Fn([f64; 3]) -> bool| format!("*NSET, NSET={name}\n{}", at.iter().enumerate().filter(|(_, p)| f(**p)).map(|(n, _)| format!("{}\n", n + 1)).collect::<String>());
    text += &pick("BACK", &|p| p[0] == 0.);
    text += &pick("PULL", &|p| p[0] == 20.);
    text += &pick("A", &|p| p == [0., 0., 0.]);
    text += &pick("B", &|p| p == [20., 0., 0.]);
    text += &pick("C", &|p| p == [0., 10., 0.]);
    text
}

/// 100 MPa along a coupon whose fibres lie at 45 degrees is 50 MPa along them, 50 across and 50 of shear. A brick that is numbered from another face lays its
/// fibres into that face: refused, as is a ply of tetrahedra.
#[test]
fn a_ply_whose_bricks_do_not_lie_one_way_is_refused() {
    let d = Dir::new();
    let work = |mesh: &str| {
        d.file("a.inp", mesh);
        run(&["solid-stress", &d.file("a.solid", "statics solid 1\nmesh = a.inp\nmesh unit = mm\nlamina = tape: e1 140 GPa, e2 9 GPa, e3 9 GPa, nu12 0.3, nu23 0.4, nu13 0.3, g12 5 GPa, g23 3.2 GPa, g13 5 GPa\nply = P: set ALL, of tape, angle 45 deg\nfibre direction = 1 0 0\nhold = A: x y z\nhold = B: y z\nhold = C: z\ntraction = PULL: x 100 MPa\ntraction = BACK: x -100 MPa\nfactor = 1\nend of the solid\n")])
    };
    let (_, v, err) = work(&coupon(false));
    assert!(err.is_empty(), "{err}");
    for name in ["P, 11 pull", "P, 22 pull", "P, 12"] {
        close(value(&v, name), 50., 1e-6);
    }
    assert!(v["lines"].to_string().contains("the layer looks along 0 0 1 and the fibres run along 0.707 0.707 0"), "{v}");
    let (code, _, err) = work(&coupon(true));
    assert!(code == 2 && err.contains("numbered in different ways"), "{err}");
    let tet = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.5, 0., 0.], [0.5, 0.5, 0.], [0., 0.5, 0.], [0., 0., 0.5], [0.5, 0., 0.5], [0., 0.5, 0.5]];
    let (code, _, err) = work(&format!("{}*NSET, NSET=A\n1\n*NSET, NSET=B\n2\n*NSET, NSET=C\n3\n", inp(&tet, "C3D10", &[(0..10).collect()])));
    assert!(code == 2 && err.contains("no brick"), "{err}");
}

/// The upper half of a plate of 20 x 40 mm with a crack of 10 mm, held along the line of symmetry before the tip. The whole plate has 50.1 MPa m^0.5 (Tada), and the ring
/// of a half one summed to half of that, which passed.
#[test]
fn a_crack_in_half_a_plate_is_not_half_a_crack() {
    let d = Dir::new();
    for (n, name) in [(10usize, "a.inp"), (20, "b.inp")] {
        let step: Vec<f64> = (0..=n).map(|i| 20. * i as f64 / n as f64).collect();
        d.file(name, &plate(&step, &step, &[("TIP", &move |i, j| i == n && j == 0), ("AHEAD", &move |i, j| i >= n && j == 0), ("CORNER", &move |i, j| i == 2 * n && j == 0), ("TOP", &move |_, j| j == 2 * n)]));
    }
    let deck = "statics solid 1\nmesh = a.inp\nfiner mesh = b.inp\nmesh unit = mm\nmaterial = al: set ALL, modulus 70 GPa, poisson 0.3, thickness 2 mm\nhold = AHEAD: y\nhold = CORNER: x\ntraction = TOP: y 100 MPa\ncrack tip = TIP\ncrack direction = 1 0\nring = 8 mm\nfracture toughness = 40 MPa m^0.5\nfactor = 1\nend of the solid\n";
    let (code, v, err) = run(&["crack-field", &d.file("a.solid", deck)]);
    assert!(code == 2 && v.is_null() && err.contains("both sides of the crack"), "{code} {err}");
}

/// A middle node at 0.78 of its edge: the edge runs back on itself at its end, 1.5 - 2 x 0.78 = -0.06 of its length, and no place where the stiffness is summed shows it.
/// At 0.7 it is still sound.
#[test]
fn an_element_that_is_folded_at_a_corner_gives_no_stress() {
    let work = |mid: f64| {
        let at = [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.], [mid, 0., 0.], [1., 0.5, 0.], [0.5, 1., 0.], [0., 0.5, 0.]];
        let mesh = fem::Mesh::read(&inp(&at, "CPS8", &[(0..8).collect()]), 1.).expect("a mesh");
        let body = fem::Body { mesh: &mesh, stuff: vec![fem::Stuff::even(1., 0.3, 0.).expect("a material")], of: vec![0], axes: vec![fem::Axes::Whole], thickness: vec![1.], warm: None };
        // Drawn evenly by 1 along x: the stress is 1 / (1 - 0.09) with nothing moving across.
        let u: Vec<f64> = mesh.nodes.iter().flat_map(|p| [p[0], 0.]).collect();
        body.stresses(&u).map(|s| s[&(0, 1)][0])
    };
    close(work(0.7).expect("sound"), 1. / 0.91, 1e-9);
    assert!(work(0.78).is_err_and(|e| e.contains("folded")));
}
