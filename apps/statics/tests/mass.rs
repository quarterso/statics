//! Job 21: the mass, centre of mass and inertia of an assembly from its STEP file, `statics mass`. The two boxes are made
//! up, and what they weigh, where their centre is and how they turn is worked out by hand below, from the formulas for a box
//! and the parallel axes, not from the program.

use std::process::Command;

use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
use statics::mass::{densities, roll};

const UP: [f64; 3] = [0., 0., 1.];
const X: [f64; 3] = [1., 0., 0.];
const LIST: &str = "part,density\nA,7.85 g/cm3\nB,2700 kg/m3\nend of the densities\n";

/// Box A, 100 × 50 × 20 mm, at the origin. Box B, 40 × 40 × 40 mm, its corner at (200, 0, 0), turned 90° about z.
fn two(a: Option<(f64, &str)>, b: Option<(f64, &str)>) -> String {
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density: a }, Piece { name: "B", size: [40., 40., 40.], density: b }];
    boxes(&pieces, &[Group { name: "two boxes", puts: vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 1, at: [200., 0., 0.], z: UP, x: [0., 1., 0.] }] }])
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * b.abs().max(1e-9), "{a} is not {b}");
}

/// By hand. A: 100·50·20 = 100 000 mm³ of steel, 7850 kg/m³ = 7.85e-6 kg/mm³: 0.785 kg, its centre at (50, 25, 10).
/// B: 40³ = 64 000 mm³ of aluminium, 2700 kg/m³: 0.1728 kg. Its own centre (20, 20, 20), turned (x to y, y to -x) and moved
/// to (200, 0, 0): (180, 20, 20). Together 0.9578 kg.
/// x = (0.785·50 + 0.1728·180) / 0.9578 = 70.354 / 0.9578, y = (0.785·25 + 0.1728·20) / 0.9578 = 23.081 / 0.9578,
/// z = (0.785·10 + 0.1728·20) / 0.9578 = 11.306 / 0.9578.
/// About its own centre a box has m(b² + c²)/12 about x, and so on. A: 0.785·(50² + 20²)/12, 0.785·(100² + 20²)/12,
/// 0.785·(100² + 50²)/12. B, a cube: 0.1728·2·40²/12 about every axis, however it is turned. Then each moves to the centre
/// of the whole: + m·(dy² + dz²) about x, and the products -m·dx·dy.
fn by_hand() -> (f64, [f64; 3], [[f64; 3]; 3]) {
    let (ma, mb) = (0.785, 0.1728);
    let m = ma + mb;
    let c = [70.354 / m, 23.081 / m, 11.306 / m];
    let own_a = [ma * (2500. + 400.) / 12., ma * (10000. + 400.) / 12., ma * (10000. + 2500.) / 12.];
    let own_b = mb * 2. * 1600. / 12.;
    let (da, db) = ([50. - c[0], 25. - c[1], 10. - c[2]], [180. - c[0], 20. - c[1], 20. - c[2]]);
    let mut i = [[0.; 3]; 3];
    for k in 0..3 {
        let (p, q) = ((k + 1) % 3, (k + 2) % 3);
        i[k][k] = own_a[k] + own_b + ma * (da[p] * da[p] + da[q] * da[q]) + mb * (db[p] * db[p] + db[q] * db[q]);
        i[k][p] = -(ma * da[k] * da[p] + mb * db[k] * db[p]);
        i[p][k] = i[k][p];
    }
    (m, c, i)
}

#[test]
fn two_boxes_weigh_what_the_hand_sum_says() {
    let r = roll("two.step", &two(None, None), Some(("densities.csv", LIST))).unwrap();
    assert!(r.whole(), "{}", r.text());
    assert_eq!((r.rows.len(), r.parts, r.counted(), r.exit_code()), (2, 2, 2, 0));
    let (m, c, i) = by_hand();
    near(r.mass, m, 1e-9);
    let rc = r.centre.unwrap();
    (0..3).for_each(|k| near(rc[k], c[k], 1e-9));
    let ri = r.inertia.unwrap();
    for a in 0..3 {
        for b in 0..3 {
            assert!((ri[a][b] - i[a][b]).abs() <= 1e-6 * i[0][0], "I[{a}][{b}] = {} and by hand {}", ri[a][b], i[a][b]);
        }
    }
    // The masses one by one, and where each density came from.
    near(r.rows[0].mass.unwrap(), 0.785, 1e-9);
    near(r.rows[1].mass.unwrap(), 0.1728, 1e-9);
    assert_eq!(r.rows[0].from, "densities.csv line 2");
    let t = r.text();
    assert!(t.contains("Total mass: 0.9578 kg"), "{t}");
    assert!(t.contains(&format!("Centre of mass: x = {:.3} mm, y = {:.3} mm, z = {:.3} mm", c[0], c[1], c[2])), "{t}");
}

#[test]
fn a_density_in_the_file_comes_first_and_the_list_fills_in() {
    // A has steel in the file, B nothing: the list gives B.
    let r = roll("two.step", &two(Some((7.85, "Steel")), None), Some(("d.csv", "part,density\nB,2.7 g/cm3\nend of the densities\n"))).unwrap();
    assert!(r.whole(), "{}", r.text());
    assert!(r.rows[0].from.contains("the file") && r.rows[0].from.contains("Steel"), "{}", r.rows[0].from);
    near(r.mass, by_hand().0, 1e-9);
    // Both in the file, no list.
    let r = roll("two.step", &two(Some((7.85, "Steel")), Some((2.7, "Aluminium"))), None).unwrap();
    assert!(r.whole());
    near(r.mass, by_hand().0, 1e-9);
    // The list says another density for A than the file: the file's is used, and that is said.
    let r = roll("two.step", &two(Some((7.85, "Steel")), None), Some(("d.csv", "part,density\nA,7.9 g/cm3\nB,2.7 g/cm3\nend of the densities\n"))).unwrap();
    near(r.mass, by_hand().0, 1e-9);
    assert!(r.notes.iter().any(|n| n.contains("d.csv line 2") && n.contains("The file's is used")), "{:?}", r.notes);
}

#[test]
fn a_part_used_twice_counts_twice_at_its_places() {
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density: None }, Piece { name: "B", size: [40., 40., 40.], density: None }];
    let puts = vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 1, at: [200., 0., 0.], z: UP, x: [0., 1., 0.] }, Put { piece: 1, at: [0., 0., 100.], z: UP, x: X }];
    let r = roll("three.step", &boxes(&pieces, &[Group { name: "three", puts }]), Some(("d.csv", LIST))).unwrap();
    assert_eq!((r.rows.len(), r.parts), (3, 2));
    // The second B: its centre at (20, 20, 120). 0.785 + 2·0.1728 = 1.1306 kg; x = (39.25 + 31.104 + 3.456) / 1.1306.
    near(r.mass, 1.1306, 1e-9);
    near(r.centre.unwrap()[0], (39.25 + 31.104 + 3.456) / 1.1306, 1e-9);
    near(r.centre.unwrap()[2], (7.85 + 3.456 + 0.1728 * 120.) / 1.1306, 1e-9);
}

#[test]
fn without_a_density_there_is_no_total() {
    for (list, word) in [
        (None, "no densities list was given"),
        (Some("part,density\nA,7.85 g/cm3\nend of the densities\n"), "does not name it"),
        (Some("part,density\nA,7.85 g/cm3\nB,0 g/cm3\nend of the densities\n"), "0 or less"),
        (Some("part,density\nA,7.85 g/cm3\nB,-2.7 g/cm3\nend of the densities\n"), "0 or less"),
        (Some("part,density\nA,7.85 g/cm3\nB,2.7\nend of the densities\n"), "no unit"),
        // A planted mistake: 2700 in g/cm³ is a hundred times osmium.
        (Some("part,density\nA,7.85 g/cm3\nB,2700 g/cm3\nend of the densities\n"), "Check the unit"),
        (Some("part,density\nA,7.85 g/cm3\nB,2.7 kg/m3\nend of the densities\n"), "Check the unit"),
        (Some("part,density\nA,7.85 g/cm3\nB,\nend of the densities\n"), "blank"),
    ] {
        let r = roll("two.step", &two(None, None), list.map(|l| ("d.csv", l))).unwrap();
        assert!(!r.whole() && r.exit_code() == 5, "{list:?}");
        assert!(r.rows[1].why.iter().any(|w| w.contains(word)), "{list:?}: {:?}", r.rows[1].why);
        let t = r.text();
        assert!(t.contains("Total mass: Not checked") && t.contains("Centre of mass: Not checked") && !t.contains("Total mass: 0"), "{t}");
        let j = r.json();
        assert!(j["total_mass"].is_null() && j["centre_of_mass"].is_null() && j["result"] == "not checked", "{j}");
    }
}

#[test]
fn a_densities_list_that_is_cut_or_names_a_part_twice_is_refused() {
    assert!(densities("part,density\nA,7.85 g/cm3\n").unwrap_err().contains("may be cut"));
    assert!(densities("part,density\nA,7.85 g/cm3\na,7.9 g/cm3\nend of the densities\n").unwrap_err().contains("line 2 and in line 3"));
    assert!(densities("part\nA\nend of the densities\n").is_err());
    assert!(roll("two.step", &two(None, None), Some(("d.csv", "part,density\nA,7.85 g/cm3\n"))).is_err());
    // A unit in the heading is the unit of the cells.
    let g = densities("part,density (g/cm3)\nA,7.85\nend of the densities\n").unwrap();
    near(g[0].density.clone().unwrap(), 7850., 1e-12);
    // A name that is no part of the assembly is said.
    let r = roll("two.step", &two(None, None), Some(("d.csv", "part,density\nA,7.85 g/cm3\nB,2.7 g/cm3\nBB,1 g/cm3\nend of the densities\n"))).unwrap();
    assert!(r.whole() && r.notes.iter().any(|n| n.contains("\"BB\", which is no part")), "{:?}", r.notes);
}

#[test]
fn a_wrong_or_cut_file_never_gives_a_total_that_looks_fine() {
    let t = two(None, None);
    // Cut: refused.
    for at in [t.len() / 2, t.len() - 25] {
        assert!(roll("two.step", &t[..at], Some(("d.csv", LIST))).unwrap_err().contains("ends early"));
    }
    // B scaled by 2 in the assembly.
    let place = t.lines().find(|l| l.contains("AXIS2_PLACEMENT_3D('use 2 in two boxes'")).unwrap();
    let id = place.split('=').next().unwrap();
    let r: Vec<&str> = place.split('#').skip(2).map(|r| r.trim_end_matches([')', ';', ','])).collect();
    let scaled = t.replace(place, &format!("{id}=CARTESIAN_TRANSFORMATION_OPERATOR_3D('use 2',$,#{},$,#{},2.,#{});", r[2], r[0], r[1]));
    let out = roll("two.step", &scaled, Some(("d.csv", LIST))).unwrap();
    assert!(!out.whole() && out.rows[1].why.iter().any(|w| w.contains("scales")), "{}", out.text());
    assert!(out.text().contains("Total mass: Not checked"));
    // B with no shape.
    let rep = t.lines().find(|l| l.contains("ADVANCED_BREP_SHAPE_REPRESENTATION('B'")).unwrap().split('=').next().unwrap().to_string();
    let sdr = t.lines().find(|l| l.contains("SHAPE_DEFINITION_REPRESENTATION") && l.ends_with(&format!(",{rep});"))).unwrap();
    let out = roll("two.step", &t.replace(&format!("{sdr}\n"), ""), Some(("d.csv", LIST))).unwrap();
    assert!(!out.whole() && out.rows[1].why.iter().any(|w| w.contains("no shape")), "{}", out.text());
    // A file that is no STEP file.
    assert!(roll("two.step", "solid a\nendsolid a\n", None).is_err());
}

#[test]
fn the_command_line_says_it_and_its_exit_code() {
    let dir = std::env::temp_dir().join(format!("statics-mass-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (step, list) = (dir.join("two.step"), dir.join("densities.csv"));
    std::fs::write(&step, two(None, None)).unwrap();
    std::fs::write(&list, LIST).unwrap();
    let run = |args: &[&std::ffi::OsStr]| Command::new(env!("CARGO_BIN_EXE_statics")).arg("mass").args(args).output().unwrap();
    let o = run(&[step.as_os_str(), "--densities".as_ref(), list.as_os_str()]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("Total mass: 0.9578 kg") && out.contains("2 uses of 2 parts, 2 counted."), "{out}");
    let o = run(&[step.as_os_str(), "--densities".as_ref(), list.as_os_str(), "--json".as_ref()]);
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!((j["total_mass"].as_f64().unwrap() - 0.9578).abs() < 1e-9 && j["result"] == "complete", "{j}");
    // No list: Not checked, 5.
    let o = run(&[step.as_os_str()]);
    assert_eq!(o.status.code(), Some(5));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Total mass: Not checked"));
    // Cut: refused, 2, and nothing on stdout.
    let t = two(None, None);
    std::fs::write(&step, &t[..t.len() / 2]).unwrap();
    let o = run(&[step.as_os_str(), "--densities".as_ref(), list.as_os_str()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty() && String::from_utf8_lossy(&o.stderr).contains("ends early"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A density that the file gives passes the same rule as one in the list: no solid part is lighter than 10 or heavier than
/// 25 000 kg/m³. Such a number is mostly a wrong unit in the file, and it never gives a total that looks fine.
#[test]
fn a_density_in_the_file_that_no_solid_part_has_is_not_used() {
    // In the file in g/cm³: 7850 g/cm³ is 7 850 000 kg/m³, and 0.00785 g/cm³ is 7.85 kg/m³.
    for d in [7850., 0.00785] {
        let r = roll("two.step", &two(Some((d, "Steel")), None), Some(("d.csv", "part,density\nB,2.7 g/cm3\nend of the densities\n"))).unwrap();
        assert!(!r.whole() && r.exit_code() == 5, "{d}: {}", r.text());
        assert!(r.rows[0].why.iter().any(|w| w.contains("the file") && w.contains("Check the unit")), "{d}: {:?}", r.rows[0].why);
        assert!(r.text().contains("Total mass: Not checked"));
        // When the list names the part, the list is used, and that is said.
        let r = roll("two.step", &two(Some((d, "Steel")), None), Some(("d.csv", LIST))).unwrap();
        assert!(r.whole(), "{d}: {}", r.text());
        near(r.mass, by_hand().0, 1e-9);
        assert_eq!(r.rows[0].from, "d.csv line 2");
        assert!(r.notes.iter().any(|n| n.starts_with("For A:") && n.contains("Check the unit") && n.contains("the densities list is used")), "{d}: {:?}", r.notes);
    }
}

/// A long densities list is read at once: names are matched in one pass, not each against all.
#[test]
fn a_long_densities_list_is_read_quickly() {
    let mut t = String::from("part,density\n");
    for k in 0..20_000 {
        t += &format!("part {k},2.7 g/cm3\n");
    }
    t += "end of the densities\n";
    assert!(t.len() < 1 << 20);
    let started = std::time::Instant::now();
    assert_eq!(densities(&t).unwrap().len(), 20_000);
    assert!(started.elapsed().as_secs_f64() < 10., "{:?}", started.elapsed());
    // A name twice is still found, in any case of letters.
    let twice = t.replace("part 19999,", "PART 7,");
    assert!(densities(&twice).unwrap_err().contains("line 9 and in line 20001"), "{}", densities(&twice).unwrap_err());
}

/// Two different products with the same name are two parts, each use with its own path, and the list that names them by
/// name gives both the same density: that is said.
#[test]
fn two_products_with_one_name_are_two_parts_and_it_is_said() {
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density: None }, Piece { name: "B", size: [40., 40., 40.], density: None }, Piece { name: "B", size: [10., 10., 10.], density: None }];
    let puts = vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 1, at: [200., 0., 0.], z: UP, x: X }, Put { piece: 2, at: [0., 0., 100.], z: UP, x: X }];
    let r = roll("three.step", &boxes(&pieces, &[Group { name: "three", puts }]), Some(("d.csv", LIST))).unwrap();
    assert_eq!((r.rows.len(), r.parts), (3, 3), "{}", r.text());
    assert_ne!(r.rows[1].path, r.rows[2].path);
    assert!(r.notes.iter().any(|n| n.contains("Two different products are named B")), "{:?}", r.notes);
}
