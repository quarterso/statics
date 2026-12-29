//! `statics tolerance`, `statics mill-certificate` and `statics first-article`: a file that lacks several things hears of all of them at once,
//! the help has an example that the command itself takes, and a worst case asks for no sigma. No published number belongs to words: the gap of
//! the example is 30 - 12 - 17 = 1 mm, at least 29.9 - 12.05 - 17 = 0.85 mm and at most 30.1 - 11.95 - 16.88 = 1.27 mm, worked out by hand.

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, st, TempDir};

const GUIDE: &str = include_str!("../../../docs/guide/commands-statics.md");

/// The words a program prints and those of the guide, whatever the ends of the lines are.
fn holds(text: &str, part: &str) -> bool {
    text.replace('\r', "").contains(part)
}

/// The things that a refusal lists, each on a line of its own.
fn listed(t: &TempDir, cmd: &str, text: &str) -> Vec<String> {
    let (code, out, err) = cmd_run(t, cmd, "in.txt", text, &[]);
    assert!(code == 2 && out.is_empty(), "{cmd}: exit {code}, {out}{err}");
    assert!(err.contains(&format!("statics {cmd} --help")), "{err}");
    err.lines().filter(|l| l.starts_with("  ")).map(|l| l.trim().to_string()).collect()
}

#[test]
fn the_help_is_answered_and_its_example_works() {
    let t = TempDir::new("one-go-help");
    for (cmd, example) in [("tolerance", statics::tolerance::EXAMPLE), ("mill-certificate", statics::mill::EXAMPLE), ("first-article", statics::fai::EXAMPLE)] {
        for h in ["--help", "-h"] {
            let (code, out, err) = st(&t, &[cmd, h]);
            assert_eq!((code, err.as_str()), (0, ""), "{cmd} {h}");
            assert!(out.contains(&format!("usage: statics {cmd}")) && holds(&out, example), "{out}");
        }
        assert!(holds(GUIDE, example), "the guide lacks the example of {cmd}");
    }
    let (code, out, err) = cmd_run(&t, "mill-certificate", "a.mill", statics::mill::EXAMPLE, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let more = statics::mill::EXAMPLE.replace("certificate = C: 0.17 %", "certificate = C: 0.21 %");
    assert_eq!(cmd_run(&t, "mill-certificate", "a.mill", &more, &[]).0, 3);
    // The example of a first article has two results of ten requirements: it is taken, and it does not pass.
    t.write("plate.dxf", &std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/r5b/plate.dxf")).expect("the drawing"));
    t.write("plate-results.csv", statics::fai::EXAMPLE_RESULTS);
    let (code, out, err) = cmd_run(&t, "first-article", "a.fai", statics::fai::EXAMPLE, &[]);
    assert_eq!(code, 5, "{out}{err}");
    assert!(holds(GUIDE, statics::fai::EXAMPLE_RESULTS));
}

#[test]
fn a_worst_case_asks_for_no_sigma() {
    let t = TempDir::new("one-go-worst");
    let sizes = "name,nominal (mm),plus (mm),minus (mm),direction\nhousing,30,0.10,0.10,adds\nshoulder,12,0.05,0.05,subtracts\nbearing,17,0,0.12,subtracts\nend of the sizes\n";
    let (code, v) = cmd_json(&t, "tolerance", "s.csv", sizes, &["--min", "0.5 mm", "--max", "1.5 mm"]);
    assert_eq!(code, 0, "{v}");
    near(num(&v["worst_case"]["smallest"]), 0.85, 1e-9);
    near(num(&v["worst_case"]["largest"]), 1.27, 1e-9);
    // Nothing is told of a spread that nobody typed.
    assert!(v["statistical"]["sigma"].is_null() && v["statistical"]["yield_exact"].is_null() && v["sizes"][0]["sigma"].is_null(), "{v}");
    let (_, out, _) = cmd_run(&t, "tolerance", "s.csv", sizes, &["--min", "0.5 mm"]);
    assert!(out.contains("Worst case only") && !out.contains("sigma of the gap") && !out.contains("yield for"), "{out}");
    // A gap that can be too small fails.
    assert_eq!(cmd_json(&t, "tolerance", "s.csv", sizes, &["--min", "0.9 mm"]).0, 3);
    // A target that needs the spread stays open, with the reason, and a simulation is refused.
    for (key, value, name) in [("--cpk-target", "1.33", "Cpk of housing"), ("--sigma-target", "3", "sigma level"), ("--yield-target", "99", "yield")] {
        let (code, v) = cmd_json(&t, "tolerance", "s.csv", sizes, &["--min", "0.5 mm", key, value]);
        let c = check_of(&v, name);
        assert!(code == 5 && c["result"] == "Not checked", "{key}: {v}");
    }
    refused(&t, "tolerance", sizes, &["--min", "0.5 mm", "--simulate", "100000"], &["distribution of every size", "housing, shoulder, bearing"]);
    // One blank cell among known ones does the same, and a sigma without its distribution is not passed over.
    let one = "name,nominal (mm),plus (mm),minus (mm),direction,distribution,sigma (mm)\na,10,0.1,0.1,adds,normal,0.03\nb,8,0.1,0.1,subtracts,,\nend of the sizes\n";
    let (code, v) = cmd_json(&t, "tolerance", "s.csv", one, &["--min", "1 mm", "--yield-target", "99"]);
    assert!(code == 5 && v["statistical"]["yield_exact"].is_null(), "{v}");
    refused(&t, "tolerance", &one.replace("subtracts,,", "subtracts,,0.03"), &["--min", "1 mm"], &["line 3", "no distribution"]);
}

#[test]
fn all_that_a_file_lacks_is_said_at_once() {
    let t = TempDir::new("one-go-lacks");
    // Two columns, a blank plus, a word for a number and the limit.
    let said = listed(&t, "tolerance", "name,nominal (mm),plus (mm)\nhousing,30,\nshoulder,twelve,0.05\nend of the sizes\n");
    assert_eq!(said.len(), 4, "{said:?}");
    for (at, words) in [(0, ["minus", "direction"]), (1, ["line 2", "blank"]), (2, ["line 3", "not a number"]), (3, ["--min", "--max"])] {
        assert!(words.iter().all(|w| said[at].contains(w)), "{at}: {said:?}");
    }
    // Two limits that cannot be read, a value with no unit, and four lines that are not there.
    let said = listed(&t, "mill-certificate", "statics mill certificate 1\norder = C: 0.20 %\norder = yield strength: at least 355\ncertificate = C: 0.17\nordered grade = S355J2\ncertificate grade = S355J2\nend of the certificate\n");
    assert_eq!(said.len(), 7, "{said:?}");
    for w in ["line 4", "line 2", "line 3", "ordered document", "certificate document", "heat on the certificate", "heat on the piece"] {
        assert!(said.iter().any(|s| s.contains(w)), "{w}: {said:?}");
    }
    // A line that is there twice is not missing.
    let twice = statics::mill::EXAMPLE.replace("ordered grade = S355J2\n", "ordered grade = S355J2\nordered grade = S355J2\n").replace("heat on the piece = 48213\n", "");
    let said = listed(&t, "mill-certificate", &twice);
    assert!(said.len() == 2 && said[0].contains("there twice") && said[1].contains("heat on the piece"), "{said:?}");
    // Only a header, a name and a blank revision.
    let said = listed(&t, "first-article", "statics first article 1\npart name = plate\nrevision =\nend of the first article\n");
    for w in ["part number", "revision", "serial number", "report number", "drawing", "material", "results", "signed"] {
        assert!(said.iter().any(|s| s.contains(w)), "{w}: {said:?}");
    }
    assert!(!said.iter().any(|s| s.contains("\"part name\"")), "{said:?}");
}
