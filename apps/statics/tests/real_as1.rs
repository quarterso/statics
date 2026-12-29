//! Real use of job 21: the AS1 test assembly (a plate, two L-bracket assemblies of a bracket and three nut-bolt assemblies,
//! and a rod with two nuts), which we did not make, as two programs wrote it: as1-oc-214.stp (OpenCASCADE 6.1 through
//! Datakit, AP214) and as1_pe_203.stp (Pro/ENGINEER, AP203). The files give no material, so the densities are ours, in
//! the list below. On the test computer only, so the tests are ignored elsewhere. Run there:
//! lt.sh real-try "-p statics --test real_as1 -- --ignored --nocapture" kernel/samples/real-try
//!
//! What is held against what:
//! - each file against tests/real_as1.py, which parses the STEP text by itself, walks the uses and their places by itself,
//!   and counts each part with the volume and centroid that the writing program put in the file (its validation
//!   properties). So the places, the volumes and the sum are each worked out a second way.
//! - the two files against each other: the mass, and the principal moments, which do not change when the whole is moved.
//!   The Pro/ENGINEER file says inches and has millimetre numbers, and its bolts are not those of the other file: both are
//!   held below, each with what the files themselves say.

use std::path::Path;

use statics::mass::roll;

const AT: &str = "/home/worker/kernel/samples/real-try/statics";
const FILES: [&str; 2] = ["as1-oc-214.stp", "as1_pe_203.stp"];
/// Ours: aluminium for the plate and the brackets, steel for the bolts, nuts and the rod.
const LIST: &str = "part,density\nplate,2700 kg/m3\nl-bracket,2700 kg/m3\nbolt,7850 kg/m3\nnut,7850 kg/m3\nrod,7850 kg/m3\nend of the densities\n";
const JSON: &str = r#"{"plate": 2700, "l-bracket": 2700, "bolt": 7850, "nut": 7850, "rod": 7850}"#;

fn python(files: &[String]) -> serde_json::Value {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real_as1.py");
    let o = std::process::Command::new("python3").arg("-I").arg(&script).arg(JSON).args(files).output().expect("python3 is there");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
#[ignore = "reads the AS1 files on the test computer"]
fn the_as1_assembly_from_two_programs_adds_up_the_same() {
    let paths: Vec<String> = FILES.iter().map(|f| format!("{AT}/{f}")).collect();
    let py = python(&paths);
    let mut seen = vec![];
    for (f, p) in FILES.iter().zip(&paths) {
        let text = String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned();
        let r = roll(f, &text, Some(("as1-densities.csv", LIST))).unwrap();
        println!("== statics mass {f} --densities as1-densities.csv\n{}", r.text());
        let other = &py[p.as_str()];
        println!("== tests/real_as1.py on {f}\n{other:#}");
        assert!(r.whole(), "{}", r.text());
        assert_eq!(r.rows.len(), 18, "a plate, 2 brackets, 6 bolts, 8 nuts and a rod");
        assert_eq!(other["uses"], 18);
        assert!(other.get("missing").is_none(), "the file gives a volume and a centroid for every part");
        // Each part: our volume from its faces against the volume the program that wrote the file gives.
        for row in r.rows.iter().filter(|x| x.counted()) {
            let theirs = other["parts"][row.part.as_str()]["volume"].as_f64().unwrap();
            let ours = row.volume.unwrap();
            println!("{f}: {} volume {ours:.3} mm³, the file says {theirs:.3} mm³ ({:+.4} %)", row.part, (ours / theirs - 1.) * 100.);
            assert!((ours / theirs - 1.).abs() < 5e-3, "{}: {ours} against {theirs}", row.part);
        }
        // The whole: our mass and centre against the script's sum of the file's own volumes and centroids.
        let (m, c) = (other["mass"].as_f64().unwrap(), other["centre"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>());
        let rc = r.centre.unwrap();
        println!("{f}: mass {} kg, the script {m} kg ({:+.4} %); centre {rc:?} mm, the script {c:?} mm", r.mass, (r.mass / m - 1.) * 100.);
        assert!((r.mass / m - 1.).abs() < 5e-3);
        for k in 0..3 {
            assert!((rc[k] - c[k]).abs() < 0.5, "centre {k}: {} against {}", rc[k], c[k]);
        }
        // The file's own volume and centroid of the whole assembly, when it says them.
        if let (Some(v), Some(vc)) = (other["top"]["volume"].as_f64(), other["top"]["centroid"].as_array()) {
            println!("{f}: the file says the whole is {v} mm³ at {vc:?}; the script's sum is {} mm³ at {}", other["volume"], other["volume_centre"]);
        }
        seen.push(r);
    }
    // The two programs. Pro/ENGINEER's file says its lengths are inches (a CONVERSION_BASED_UNIT of 25.4 mm), and its numbers
    // are those of the other file in millimetres: its plate is 530 575 of its units³, OpenCASCADE's 530 575 mm³. So it is read
    // 25.4 times larger, its mass 25.4³ times, and the roll-up says which unit it took. Taken as millimetres the two agree,
    // but for the bolts, which differ in the files themselves: each file's own validation volume of its bolt says so.
    let (a, b) = (&seen[0], &seen[1]);
    let k = 25.4f64;
    assert!(b.notes.iter().any(|n| n.contains("25.4 mm")) && a.notes.is_empty(), "{:?} {:?}", a.notes, b.notes);
    let (oc, pe) = (&py[paths[0].as_str()], &py[paths[1].as_str()]);
    let (bolt_oc, bolt_pe) = (oc["parts"]["bolt"]["volume"].as_f64().unwrap(), pe["parts"]["BOLT"]["volume"].as_f64().unwrap() / k.powi(3));
    let bolts = 6. * (bolt_pe - bolt_oc) * 7850e-9;
    let pe_in_mm = b.mass / k.powi(3);
    println!("mass: OpenCASCADE {} kg; Pro/ENGINEER {} kg as it says, {} kg taken as millimetres ({:+.4} %)", a.mass, b.mass, pe_in_mm, (pe_in_mm / a.mass - 1.) * 100.);
    println!("the bolts in the files: {bolt_oc} mm³ and {bolt_pe} mm³; six of them make {bolts} kg of the difference of {} kg", pe_in_mm - a.mass);
    assert!((pe_in_mm - a.mass - bolts).abs() < 1e-3 * a.mass, "the difference is not the bolts");
    let (pa, pb) = (a.principal.unwrap(), b.principal.unwrap().map(|x| x / k.powi(5)));
    println!("principal moments: {pa:?} and, taken as millimetres, {pb:?} kg·mm²");
    for (x, y) in pa.iter().zip(pb) {
        assert!((y / x - 1.).abs() < 2e-2, "{x} against {y}");
    }
}

/// The command line on the real file, as a person runs it, with what it prints and its exit code: once with the densities,
/// and once without, which must not give a total.
#[test]
#[ignore = "reads the AS1 files on the test computer"]
fn the_command_line_on_as1() {
    let dir = std::env::temp_dir().join(format!("statics-as1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = dir.join("as1-densities.csv");
    std::fs::write(&list, LIST).unwrap();
    for f in FILES {
        let p = format!("{AT}/{f}");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["mass", &p, "--densities"]).arg(&list).output().unwrap();
        println!("== statics mass {f} --densities as1-densities.csv: exit {:?}\n{}", o.status.code(), String::from_utf8_lossy(&o.stdout));
        assert_eq!(o.status.code(), Some(0));
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["mass", &p]).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        println!("== statics mass {f}: exit {:?}\n{}", o.status.code(), out.lines().take(4).collect::<Vec<_>>().join("\n"));
        assert_eq!(o.status.code(), Some(5));
        assert!(out.contains("Total mass: Not checked"));
        // Cut in half: refused.
        let text = std::fs::read(&p).unwrap();
        let cut = dir.join(f);
        std::fs::write(&cut, &text[..text.len() / 2]).unwrap();
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["mass"]).arg(&cut).arg("--densities").arg(&list).output().unwrap();
        println!("== {f} cut in half: exit {:?}, {}", o.status.code(), String::from_utf8_lossy(&o.stderr).trim());
        assert_eq!(o.status.code(), Some(2));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
