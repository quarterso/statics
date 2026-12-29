//! Rows 166, 204 and 219 of the job list, each through the command itself. The inputs are made up.
//! The expected numbers were worked out apart from the program with python3 and no finite elements, as said at each test.

mod r5b;
use r5b::*;

/// A box 2 m long, 0.4 m wide and 0.2 m high in two bays, held at its root: caps are rods, skins, webs and ribs are panels.
/// The skins are twice as thick as the webs and the box is twice as wide as high, so that a torque does not warp it
/// where its shear flow is the same all round.
fn box_beam(load: &str) -> String {
    let mut t = String::from("statics structure 1\nmaterial = al: modulus 72 GPa, poisson 0.33\n");
    let corners = [("fu", 0.2, 0.1), ("au", -0.2, 0.1), ("al", -0.2, -0.1), ("fl", 0.2, -0.1)];
    for s in 0..3 {
        for (n, y, z) in corners {
            t += &format!("node = {n}{s}: {s} m; {y} m; {z} m\n");
        }
    }
    for (n, _, _) in corners {
        t += &format!("fix = {n}0: x y z\n");
        for s in 0..2 {
            t += &format!("rod = cap {n} {s}: from {n}{s}, to {n}{}, of al, area 500 mm2\n", s + 1);
        }
    }
    for (name, a, b, thick) in [("upper skin", "fu", "au", 2), ("aft web", "au", "al", 1), ("lower skin", "al", "fl", 2), ("front web", "fl", "fu", 1)] {
        for s in 0..2 {
            t += &format!("panel = {name} {s}: corners {a}{s} | {a}{e} | {b}{e} | {b}{s}, of al, thickness {thick} mm\n", e = s + 1);
        }
        for s in 1..3 {
            t += &format!("rod = edge {name} {s}: from {a}{s}, to {b}{s}, of al, area 200 mm2\n");
        }
    }
    for s in 1..3 {
        t += &format!("panel = rib {s}: corners fu{s} | au{s} | al{s} | fl{s}, of al, thickness 1 mm\n");
    }
    t + load + "end of the structure\n"
}

/// The aircraft: sticks and point masses, so what hangs beyond the root of a stick gives its loads by plain statics, with the
/// acceleration of the whole from its mass and inertia. The box: q = P / 2 h, q = T / 2 w h (Bredt) and N = M / 2 h in the middle of a bay.
#[test]
fn row_166_internal_loads_of_an_airframe() {
    let f = "aircraft.frame";
    let (code, v, _) = with("internal-loads", f, &[]);
    assert_eq!(code, 0, "{v}");
    let near = |name: &str, want: f64| assert!((value(&v, name) - want).abs() < 1e-5 * want.abs().max(1.), "{name}: {} is not {want}", value(&v, name));
    near("pull up, acceleration y", 0.02665925);
    near("pull up, acceleration z", 2.73257286);
    near("pull up, turning x", 1.62946749);
    near("pull up, turning y", -2.36062811);
    near("pull up, turning z", -0.28163004);
    near("pull up, left wing, shear z", 19.0523418);
    near("pull up, left wing, shear y", 0.0663028);
    near("pull up, left wing, moment y at its start", -95.7368335);
    near("pull up, right wing, moment y at its start", -96.3791757);
    near("pull up, right wing, moment y at its end", 0.);
    near("pull up, nose, moment y at its start", 29.7018652);
    near("pull up, tail, pull", -0.3524904);
    near("pull up, tail, moment z at its start", -1.5106479);
    // Standing on the jack at C: 1530 kg x g + 2 kN, and the moments about C.
    near("on the jack, support C z", 17.0041745);
    near("on the jack, support C rx", 1.4709975);
    near("on the jack, support C ry", -10.5600923);
    assert_eq!(result(&v, "pull up, the supports carry nothing"), "PASS");
    // 96.3809 kNm x 1.5 is over 140 kNm.
    let (code, v, _) = with("internal-loads", f, &[("limit = right wing: tension 50 kN, compression 50 kN, shear 40 kN, moment 150 kNm", "limit = right wing: tension 50 kN, compression 50 kN, shear 40 kN, moment 140 kNm")]);
    assert_eq!((result(&v, "right wing, moment"), code), ("FAIL", 3));
    assert_eq!(with("internal-loads", f, &[("limit = tail: tension 50 kN, compression 50 kN, shear 40 kN, moment 80 kNm, twist 20 kNm\n", "")]).0, 5);
    // Held too tightly, the supports push in a case in flight.
    let (code, v, _) = with("internal-loads", f, &[("fix = C: x y z rx ry rz", "fix = C: x y z rx ry rz\nfix = N: z")]);
    assert_eq!((result(&v, "pull up, the supports carry nothing"), code), ("Not checked", 5));
    refuses("internal-loads", f, &[("fix = C: x y z rx ry rz", "fix = C: x y rx ry rz")], "nothing holds the structure");
    refuses("internal-loads", f, &[("up z\nbeam = tail", "up x\nbeam = tail")], "up runs along the beam");

    let d = Dir::new();
    let four = |a: f64, b: f64| format!("load = c: node fu2, fz {a} kN\nload = c: node fl2, fz {a} kN\nload = c: node au2, fz {b} kN\nload = c: node al2, fz {b} kN\n");
    let (code, _, err) = run(&["internal-loads", &d.file("up.frame", &box_beam(&four(2.5, 2.5)))]);
    assert_eq!(code, 5, "{err}");
    let (_, v, _) = run(&["internal-loads", &d.file("up.frame", &box_beam(&four(2.5, 2.5)))]);
    for s in 0..2 {
        close(value(&v, &format!("c, front web {s}, shear flow")).abs(), 25., 1e-6);
        close(value(&v, &format!("c, aft web {s}, shear flow")).abs(), 25., 1e-6);
        assert!(value(&v, &format!("c, upper skin {s}, shear flow")).abs() < 1e-6);
    }
    close(value(&v, "c, cap fu 0, pull"), -37.5, 1e-6);
    close(value(&v, "c, cap al 1, pull"), 12.5, 1e-6);
    // A torque of 4 kNm that comes in as the flow of Bredt itself, 25 N/mm x half of each side at its corners: 25 N/mm all round, and nothing in caps and ribs.
    let flow = "load = c: node fu2, fy -5 kN, fz 2.5 kN\nload = c: node fl2, fy 5 kN, fz 2.5 kN\nload = c: node au2, fy -5 kN, fz -2.5 kN\nload = c: node al2, fy 5 kN, fz -2.5 kN\n";
    let (_, v, _) = run(&["internal-loads", &d.file("flow.frame", &box_beam(flow))]);
    for name in ["upper skin", "aft web", "lower skin", "front web"] {
        for s in 0..2 {
            close(value(&v, &format!("c, {name} {s}, shear flow")).abs(), 25., 1e-6);
        }
    }
    for name in ["cap fu 0, pull", "cap al 1, pull", "rib 1, shear flow", "rib 2, shear flow"] {
        assert!(value(&v, &format!("c, {name}")).abs() < 1e-6, "{name}");
    }
    // The same torque on the webs alone goes into the skins through the rib at the end, which gives way in shear, and so the box warps a little.
    // Force method: 25 + d1 and 25 + d2 in the skins of the two bays, 25 - d in the webs, d1 - d2 and 25 + d2 in the ribs, d1 + 2 d2 and d2 (kN) in the caps.
    // The least energy, times G: 800 d1 + 80 (d1 - d2) + 2 k (d1 + 2 d2) = 0 and 800 d2 - 80 (d1 - d2) + 80 (25 + d2) + 2 k d2 + 4 k (d1 + 2 d2) = 0,
    // with k = 4000 G / E = 4000 / 2.66. Solved in python3: d1 = 0.44018222, d2 = -0.28832448.
    let (_, v, _) = run(&["internal-loads", &d.file("twist.frame", &box_beam(&four(5., -5.)))]);
    for (names, bays) in [(["upper skin", "lower skin"], [25.44018222, 24.71167552]), (["aft web", "front web"], [24.55981778, 25.28832448])] {
        for name in names {
            for (s, want) in bays.into_iter().enumerate() {
                close(value(&v, &format!("c, {name} {s}, shear flow")).abs(), want, 1e-6);
            }
        }
    }
    close(value(&v, "c, cap fu 0, pull").abs(), 0.13646675, 1e-6);
    close(value(&v, "c, cap fu 1, pull").abs(), 0.28832448, 1e-6);
    close(value(&v, "c, rib 1, shear flow").abs(), 0.72850670, 1e-6);
    close(value(&v, "c, rib 2, shear flow").abs(), 24.71167552, 1e-6);
    // A beam of 2 m on two supports under its own weight: nothing at its ends, and 2.8 kg/m x g x 2² / 8 = 13.7293 Nm in its middle.
    let sill = "statics structure 1\nmaterial = al: modulus 72 GPa, poisson 0.33, density 2800 kg/m3\nnode = A: 0 m; 0 m; 0 m\nnode = B: 2 m; 0 m; 0 m\nbeam = sill: from A, to B, of al, area 1000 mm2, iy 1e6 mm4, iz 1e6 mm4, torsion 1e6 mm4, up z\nfix = A: x y z rx\nfix = B: y z\nload factor = weight: z 1\nlimit = sill: shear 1 kN, moment 0.014 kNm\nend of the structure\n";
    let (code, v, err) = run(&["internal-loads", &d.file("sill.frame", sill)]);
    assert_eq!(code, 0, "{v}{err}");
    close(margin(&v, "sill, moment"), 0.014 - 0.01372931, 1e-3);
    let (code, v, _) = run(&["internal-loads", &d.file("weak.frame", &sill.replace("0.014 kNm", "0.013 kNm"))]);
    assert_eq!((result(&v, "sill, moment"), code), ("FAIL", 3));
    // A panel that is no rectangle is not worked.
    let (code, _, err) = run(&["internal-loads", &d.file("bad.frame", &box_beam("").replace("node = fu2: 2 m", "node = fu2: 2.1 m"))]);
    assert!(code == 2 && err.contains("no rectangle"), "{err}");
}

/// The expected frequencies are roots of the closed equations of a uniform beam: free at both ends with a point mass in its middle, and
/// held at its foot with a mass at its tip (1 + cos z cosh z + r z (cos z sinh z - sin z cosh z) = 0), found by halving in python3.
#[test]
fn row_204_modes_of_a_whole_assembly() {
    let f = "wing.frame";
    let (code, v, _) = with("assembly-modes", f, &[]);
    assert_eq!(code, 0, "{v}");
    close(value(&v, "mass"), 284., 1e-9);
    // Out of its plane, in its plane, and turning about the body.
    for (n, want) in [(1, 14.4825016), (2, 21.7237524), (3, 57.4738857), (4, 85.0856316)] {
        close(value(&v, &format!("mode {n}")), want, 1e-3);
    }
    assert_eq!(value(&v, "ways to move as one piece"), 6.);
    assert_eq!(result(&v, "no mode was missed"), "PASS");
    assert_eq!(with("assembly-modes", f, &[("least frequency = 12 Hz", "least frequency = 16 Hz")]).0, 3);
    assert_eq!(with("assembly-modes", f, &[("at 40 Hz, by 20 percent", "at 60 Hz, by 20 percent")]).0, 3);
    // Beams in one piece only are too coarse for the fourth mode, and that is said.
    let (code, v, _) = with("assembly-modes", f, &[("divide beams = 4", "divide beams = 1")]);
    assert_eq!((result(&v, "mode 4, fine enough"), code), ("Not checked", 5));
    // Nothing is known over the last mode that was worked.
    let (code, v, _) = with("assembly-modes", f, &[("at 40 Hz, by 20 percent", "at 200 Hz, by 20 percent")]);
    assert_eq!((result(&v, "away from propeller"), code), ("Not checked", 5));
    refuses("assembly-modes", f, &[(", density 2800 kg/m3", ""), ("mass = body: node middle, mass 200 kg\n", "")], "has a mass");
    refuses("assembly-modes", f, &[("modes = 10", "modes = 6")], "only the modes at 0 Hz");

    // A free beam of 10 m in five parts, finely divided: 22.37329 / (2 pi) x sqrt(E I / (rho A)) / L² = 20.850 Hz.
    let mut free = String::from("statics structure 1\nmaterial = al: modulus 72 GPa, poisson 0.33, density 2800 kg/m3\n");
    for i in 0..6 {
        free += &format!("node = n{i}: {} m; 0 m; 0 m\n", 2 * i);
    }
    for i in 0..5 {
        free += &format!("beam = b{i}: from n{i}, to n{}, of al, area 3000 mm2, iy 4e7 mm4, iz 9e7 mm4, torsion 5e7 mm4, up z\n", i + 1);
    }
    free += "modes = 9\ndivide beams = 8\nleast frequency = 10 Hz\nend of the structure\n";
    let (_, v, err) = run(&["assembly-modes", &Dir::new().file("free.frame", &free)]);
    assert!(!v.is_null(), "{err}");
    assert_eq!(value(&v, "ways to move as one piece"), 6.);
    close(value(&v, "mode 1"), 20.850, 2e-3);

    let mast = "statics structure 1\nmaterial = al: modulus 72 GPa, poisson 0.33, density 2800 kg/m3\nnode = foot: 0 m; 0 m; 0 m\nnode = tip: 0 m; 0 m; 3 m\nbeam = mast: from foot, to tip, of al, area 3000 mm2, iy 4e7 mm4, iz 9e7 mm4, torsion 5e7 mm4, up x\nmass = radar: node tip, mass 30 kg\nfix = foot: x y z rx ry rz\nmodes = 3\nleast frequency = 10 Hz\nend of the structure\n";
    let d = Dir::new();
    let (code, v, _) = run(&["assembly-modes", &d.file("mast.frame", mast)]);
    assert_eq!(code, 0, "{v}");
    // The third one is the twist, sqrt(G J / (rho Ip)) / 4 L.
    for (n, want) in [(1, 15.0118304), (2, 22.5177456), (3, 160.686168)] {
        close(value(&v, &format!("mode {n}")), want, 3e-3);
    }
}

/// By hand: a slope g of the temperature across a beam bends it to a circle of curvature a g. Over the 2 m between D and M the turn is
/// 23e-6 x 5 x 2 = 230 µrad; seen from D the mirror stands 23e-6 x 5 x 2² / 2 = 230 µm off and 23e-6 x 2 x 2 m = 92 µm farther away.
#[test]
fn row_219_thermal_distortion_of_an_optical_bench() {
    let f = "bench.frame";
    let (code, v, _) = with("distortion", f, &[]);
    assert_eq!(code, 0, "{v}");
    values(&v, &[("in the sun, mirror, shift x", 92.), ("in the sun, mirror, shift z", -230.), ("in the sun, mirror, turn y", 230.)]);
    // 60 arcsec are 290.888 µrad, and hypot(92, 230) = 247.718 of 300 µm.
    close(margin(&v, "in the sun, mirror, tilt"), 60.8882, 1e-5);
    close(margin(&v, "in the sun, mirror, shift"), 52.2822, 1e-5);
    // Seen from the ground, half of the turn and a quarter of the way.
    let (_, v, _) = with("distortion", f, &[(", against D", "")]);
    values(&v, &[("in the sun, mirror, shift x", 46.), ("in the sun, mirror, shift z", -57.5), ("in the sun, mirror, turn y", 115.)]);
    // The other way across: warmer towards +y it bends towards -y. The aft bench runs backwards, so its own y looks the other way.
    let (_, v, _) = with("distortion", f, &[("front bench, change 2 K, slope z 5", "front bench, change 2 K, slope y 5"), ("aft bench, change 2 K, slope z 5", "aft bench, change 2 K, slope y -5")]);
    values(&v, &[("in the sun, mirror, shift y", -230.), ("in the sun, mirror, turn z", -230.)]);
    assert_eq!(with("distortion", f, &[("tilt 60 arcsec", "tilt 40 arcsec")]).0, 3);
    assert_eq!(with("distortion", f, &[("shift 0.3 mm", "shift 0.2 mm")]).0, 3);
    // Held at both ends it cannot grow: E a dT A = 70 GPa x 23e-6 x 2 K x 2000 mm² = 6.44 kN.
    let d = Dir::new();
    let tight = "statics structure 1\nmaterial = al: modulus 70 GPa, poisson 0.33, expansion 23e-6 1/K\nnode = A: 0 m; 0 m; 0 m\nnode = B: 1 m; 0 m; 0 m\nnode = C: 2 m; 0 m; 0 m\nbeam = one: from A, to B, of al, area 2000 mm2, iy 4e6 mm4, iz 4e6 mm4, torsion 6e6 mm4, up z\nbeam = two: from B, to C, of al, area 2000 mm2, iy 4e6 mm4, iz 4e6 mm4, torsion 6e6 mm4, up z\nfix = A: x y z rx ry rz\nfix = C: x y z rx ry rz\nwarm = day: member one, change 2 K\nwarm = day: member two, change 2 K\nend of the structure\n";
    let (_, v, _) = run(&["internal-loads", &d.file("tight.frame", tight)]);
    values(&v, &[("day, one, pull", -6.44), ("day, support A x", 6.44), ("day, support C x", -6.44)]);
    // No case with heat, no answer to a question about heat.
    let (code, v, _) = with("distortion", f, &[("warm = in the sun: member front bench, change 2 K, slope z 5 K/m\nwarm = in the sun: member aft bench, change 2 K, slope z 5 K/m\n", "load = push: node M, fz 1 N\n")]);
    assert_eq!((result(&v, "heat"), code), ("Not checked", 5));
    refuses("distortion", f, &[(", expansion 23e-6 1/K", "")], "has no expansion");
    refuses("distortion", f, &[("tilt 60 arcsec", "tilt 60")], "needs arcsec");
}

#[test]
fn a_welded_frame_and_a_structure_refuse_each_other_by_name() {
    let d = Dir::new();
    let welded = d.file("welded.frame", "# a note\nstatics frame 1\nend of the frame\n");
    for command in ["internal-loads", "assembly-modes", "distortion"] {
        let (code, _, err) = run(&[command, &welded]);
        assert!(code == 2 && err.contains("this is a welded frame"), "{command}: exit {code}, {err}");
    }
    let structure = d.file("structure.frame", &sample("aircraft.frame"));
    let (code, _, err) = run(&["frame", &structure]);
    assert!(code == 2 && err.contains("this is a structure of beams, rods and panels"), "exit {code}, {err}");
}
