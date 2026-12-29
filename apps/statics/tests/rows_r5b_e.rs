//! Rows 153, 233, 217 and 239 of the job list, each through the command itself. The inputs are made up.

mod r5b;
use r5b::*;

const CHAIN: &str = "Statics thermal 1\ntitle: made-up power part\nambient: 40 C\npower: junction | 5 W\nlink: junction | case | 1.5 K/W\nlink: case | sink | 0.5 K/W\nlink: sink | ambient | 2.0 K/W\nlimit: junction | 125 C\nlimit: case | 100 C\nlimit: sink | 90 C\nend of the thermal\n";
const HANDS: &str = "prepared = Ann Poe, thermal engineer, 2026-12-20\nchecked = Bo Lee, lead engineer, 2026-12-21\napproved = Cy Dahl, head of design, 2026-12-22\n";

fn lines(v: &serde_json::Value) -> String {
    v["lines"].as_array().expect("lines").iter().map(|l| l.as_str().unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

/// The chain by hand: junction 40 + 5 x 4 = 60 C of 125 C, case 52.5 C of 100 C, sink 50 C of 90 C.
#[test]
fn row_153_a_thermal_statement_with_roles_and_dates() {
    let d = Dir::new();
    d.file("hot.thermal", CHAIN);
    d.file("bay.insulation", &std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows/bay.insulation")).expect("the sample"));
    let deck = format!("statics thermal statement 1\nproduct = pump controller\nrevision = C\nrequirement = SPEC-12 rev 3, clause 4.2\nconditions = 40 C ambient, 5 W, from TEST-7\ncase = hot day: thermal | hot.thermal\ncase = fire: insulation | bay.insulation\nnot covered = start-up and a blocked fan\n{HANDS}end of the statement\n");
    let work = |text: &str| run(&["thermal-statement", &d.file("pump.statement", text)]);
    let to = d.path("pump.html");
    let (code, v, err) = run(&["thermal-statement", &d.file("pump.statement", &deck), "--to", &to]);
    assert_eq!(code, 0, "{v}{err}");
    let said = lines(&v);
    assert!(said.contains("Thermal result: PASS") && said.contains("does not say that the design is safe") && said.contains("Not covered: start-up"), "{said}");
    let page = std::fs::read_to_string(&to).expect("the page");
    for word in ["junction", "60 C against 125 C", "65 K", "Ann Poe", "lead engineer", "2026-12-22", "SPEC-12 rev 3", "SHA-256", "does not say that the design is safe", "structure under its limit"] {
        assert!(page.contains(word), "{word}");
    }
    assert_eq!(run(&["thermal-statement", &d.path("pump.statement"), "--to", &to]).0, 2, "never written over");
    // A temperature over its limit: 60 C against 55 C.
    d.file("hot.thermal", &CHAIN.replace("junction | 125 C", "junction | 55 C"));
    let (code, v, _) = work(&deck);
    assert_eq!((result(&v, "hot day"), code), ("FAIL", 3));
    assert!(lines(&v).contains("Thermal result: FAIL"));
    d.file("hot.thermal", CHAIN);
    // The roles: one person twice, dates that run backwards, a missing one.
    for (old, new, name, want) in [("checked = Bo Lee", "checked = Ann Poe", "checked", ("FAIL", 3)), ("2026-12-21", "2026-12-19", "checked", ("FAIL", 3)), ("approved = Cy Dahl, head of design, 2026-12-22\n", "", "approved", ("Not checked", 5)), ("not covered = start-up and a blocked fan\n", "", "not covered", ("Not checked", 5))] {
        let (code, v, _) = work(&deck.replace(old, new));
        assert_eq!((result(&v, name), code), want, "{name}");
    }
    // A document that was sent signs no release, makes no key and puts no file back.
    d.file("a.release", "the record\n");
    for run in ["release | approve | a.release | --by | Ann Poe", "release | new-key | mine.key | --by | Ann Poe", "versions | save | . | hot.thermal | --who | Ann Poe", "branch | make | . | hot.thermal"] {
        let (code, _, err) = work(&deck.replace("thermal | hot.thermal", run));
        assert!(code == 2 && err.contains("has no place here"), "{run}: {err}");
    }
    assert_eq!(std::fs::read_to_string(d.path("a.release")).expect("the record"), "the record\n");
    assert!(!std::path::Path::new(&d.path("mine.key")).exists());
    // It may not promise what was not shown.
    for (old, new, word) in [("not covered = start-up", "remark = the unit is safe\nnot covered = start-up", "says \"safe\""), ("from TEST-7", "guaranteed", "says \"guaranteed\""), ("thermal | hot.thermal", "thermal | cold.thermal", "is a file beside"), ("thermal | hot.thermal", "diagonal | hot.thermal", "refused by diagonal"), ("2026-12-22", "2026-13-22", "calendar"), ("requirement = SPEC-12 rev 3, clause 4.2\n", "", "Where the limits are from")] {
        let (code, _, err) = work(&deck.replace(old, new));
        assert!(code == 2 && err.contains(word), "{word}: {err}");
    }
}

/// Every margin comes from the calculation as it is run now: the lug of tests/lug.rs (0.210248, worked there by hand), and the web in
/// diagonal tension of row 162, whose lowest margin of safety is 0.448814.
#[test]
fn row_233_a_stress_report_in_one_document() {
    let d = Dir::new();
    let lug = "Statics lug 1\ntitle = invented lug\nwidth = 40 mm\nhole diameter = 10 mm\nedge distance = 20 mm\nthickness = 6 mm\ntensile strength = 300 MPa\nbearing strength = 500 MPa\nshear strength = 180 MPa\nefficiency net tension = 0.9\nefficiency shear-out = 0.8\nefficiency transverse = 0.5\naxial load = 10 kN\ntransverse load = 2 kN\nfactor of safety = 1.5\nfitting factor = 1.15\nend of the lug\n";
    d.file("end.lug", lug);
    d.file("spar.diagonal", &sample("spar.diagonal"));
    let deck = format!("statics stress report 1\ntitle = invented spar with its lug\nrevision = B\nmethod = lug by net section, bearing and shear-out; web in incomplete diagonal tension\nassumption = room temperature & no corrosion\nload = LC1: pull up, 40 kN of shear, from LOADS-3 rev A\nload = LC2: 10 kN and 2 kN on the lug, from LOADS-3 rev A\nmaterial = 7075-T6: Ftu 430 MPa, from table M-1\nreference = 1: NASA contractor report SID 66-135\nreference = 2: handbook of the house, page 12\ncheck = web of the spar: loads LC1; material 7075-T6; reference 1; run diagonal | spar.diagonal\ncheck = end lug: loads LC2; material 7075-T6; reference 2; run lug | end.lug\n{HANDS}end of the report\n");
    let work = |text: &str| run(&["stress-report", &d.file("spar.report", text)]);
    let to = d.path("spar.html");
    let (code, v, err) = run(&["stress-report", &d.file("spar.report", &deck), "--to", &to]);
    assert_eq!(code, 0, "{v}{err}");
    close(value(&v, "lowest margin of safety"), 0.210248, 1e-5);
    let page = std::fs::read_to_string(&to).expect("the page");
    let at = |w: &str| page.find(w).unwrap_or_else(|| panic!("no {w}"));
    // Its sections in their order, and the lug before the web in the summary, because its margin is lower.
    let order: Vec<usize> = ["1 Summary of margins", "2 Method and assumptions", "3 Loads", "4 Materials", "5 Calculations", "6 References", "7 Files", "Signatures"].iter().map(|w| at(w)).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]));
    assert!(at("<td>end lug</td>") < at("<td>web of the spar</td>"));
    for word in ["room temperature &amp; no corrosion", "LOADS-3 rev A", "0.4488", "hole diameter = 10 mm", "upright, forced crippling", "load LC2, material 7075-T6, reference 2"] {
        assert!(page.contains(word), "{word}");
    }
    // What does not hang together is said.
    for (old, new, name) in [("material 7075-T6; reference 2", "reference 2", "end lug, its material"), ("load = LC1:", "load = LC3: down, from LOADS-3\nload = LC1:", "load LC3, used"), ("40 kN of shear, from LOADS-3 rev A", "40 kN of shear", "load LC1, source"), ("assumption = room temperature & no corrosion\n", "", "assumption section")] {
        let (code, v, _) = work(&deck.replace(old, new));
        assert_eq!((result(&v, name), code), ("Not checked", 5), "{name}");
    }
    let (code, _, err) = work(&deck.replace("loads LC2", "loads LC9"));
    assert!(code == 2 && err.contains("not listed in the report"), "{err}");
    // A calculation that fails makes a report that fails, with that check on top.
    d.file("end.lug", &lug.replace("axial load = 10 kN", "axial load = 20 kN"));
    let bad = d.path("bad.html");
    let (code, v, _) = run(&["stress-report", &d.file("spar.report", &deck), "--to", &bad]);
    assert_eq!((result(&v, "end lug"), code), ("FAIL", 3));
    assert!(std::fs::read_to_string(&bad).expect("the page").contains("<tr class=\"FAIL\">"));
}

/// By hand, between 24 C and 149 C: at 120 C the share is 96 / 125 = 0.768, so Ftu falls from 540 by 0.768 x 240 to 355.68 MPa and Fsu from
/// 330 by 0.768 x 130 to 230.16 MPa. With the bearing strength typed as a line that does not change, the lug passes by its shear-out.
#[test]
fn row_217_properties_at_temperature_in_a_calculation() {
    let d = Dir::new();
    let table = "material,property,temperature (C),value,unit,exposure,source\n7075-T6,Ftu,24,540,MPa,1000 h,table M-1\n7075-T6,Ftu,149,300,MPa,1000 h,table M-1\n7075-T6,Ftu,204,130,MPa,1000 h,table M-1\n7075-T6,Fsu,24,330,MPa,1000 h,table M-1\n7075-T6,Fsu,149,200,MPa,1000 h,table M-1\nend of the properties\n";
    let props = d.file("props.csv", table);
    let lug = "Statics lug 1\ntitle = invented lug\nwidth = 40 mm\nhole diameter = 10 mm\nedge distance = 20 mm\nthickness = 6 mm\ntensile strength = {7075-T6 Ftu}\nbearing strength = 900 MPa\nshear strength = {7075-T6 Fsu}\nefficiency net tension = 0.9\nefficiency shear-out = 0.8\nefficiency transverse = 0.5\naxial load = 10 kN\ntransverse load = 0 kN\nfactor of safety = 1.5\nfitting factor = 1.15\nend of the lug\n";
    let f = d.file("hot.lug", lug);
    let work = |more: &[&str]| { let mut a = vec!["at-temperature", "lug", f.as_str(), "--properties", props.as_str(), "--temperature"]; a.extend(more); run(&a) };
    let (code, v, err) = work(&["120 C", "--fixed", "bearing strength"]);
    assert_eq!(code, 0, "{v}{err}");
    values(&v, &[("7075-T6 Ftu at 120 C", 355.68), ("7075-T6 Fsu at 120 C", 230.16)]);
    // Shear-out 0.8 x 2 x 230.16 x 6 x 15 = 33143.04 N against 17250 N.
    close(margin(&v, "the whole"), 0.9213357, 1e-5);
    // Nothing is left beside the file.
    assert_eq!(std::fs::read_dir(&d.0).expect("the folder").count(), 2);
    // A strength that is still typed is named, and that is no PASS.
    let (code, v, _) = work(&["120 C"]);
    assert_eq!((result(&v, "every property is at temperature"), code), ("Not checked", 5));
    assert!(check(&v, "every property is at temperature")["detail"].as_str().is_some_and(|t| t.contains("bearing strength")), "{v}");
    // A modulus that stands typed in the same line as a property, and a unit that stands close to its number.
    let warm = d.file("al.csv", "material,property,temperature (C),value,unit,exposure,source\nal,net,24,400,MPa,,made up\nal,net,124,300,MPa,,made up\nend of the properties\n");
    let mixed = d.file("wing.splice", &changed("wing.splice", &[("net 350 MPa", "net {al net}"), ("modulus 72 GPa", "modulus 72GPa"), ("bearing 700 MPa, ", "")]));
    let (_, v, err) = run(&["at-temperature", "splice", &mixed, "--properties", &warm, "--temperature", "74 C"]);
    assert!(!v.is_null(), "{err}");
    assert_eq!(result(&v, "every property is at temperature"), "Not checked");
    std::fs::remove_file(&mixed).expect("removed");
    std::fs::remove_file(&warm).expect("removed");
    // Hotter, one line with a temperature of its own, and 248 F, which is 120 C.
    let (_, v, _) = work(&["248 F", "--fixed", "bearing strength"]);
    values(&v, &[("7075-T6 Ftu at 120 C", 355.68)]);
    d.file("hot.lug", &lug.replace("{7075-T6 Ftu}", "{7075-T6 Ftu @ 176.5 C}"));
    let (_, v, _) = work(&["24 C", "--fixed", "bearing strength"]);
    values(&v, &[("7075-T6 Ftu at 176.5 C", 215.), ("7075-T6 Fsu at 24 C", 330.)]);
    d.file("hot.lug", lug);
    // Outside the table there is no answer.
    for (t, word) in [("160 C", "is outside"), ("10 C", "is outside"), ("120", "no unit")] {
        let (code, _, err) = work(&[t]);
        assert!(code == 2 && err.contains(word), "{t}: {err}");
    }
    d.file("props.csv", &table.replace("7075-T6,Ftu,204,130,MPa,1000 h", "7075-T6,Ftu,120,400,MPa,1 h"));
    let (code, _, err) = work(&["120 C"]);
    assert!(code == 2 && err.contains("more than one exposure"), "{err}");
    let (_, v, _) = work(&["120 C", "--exposure", "1000 h", "--fixed", "bearing strength"]);
    values(&v, &[("7075-T6 Ftu at 120 C", 355.68)]);
    d.file("hot.lug", &lug.replace("{7075-T6 Ftu}", "400 MPa").replace("{7075-T6 Fsu}", "200 MPa"));
    let (code, _, err) = work(&["120 C"]);
    assert!(code == 2 && err.contains("no property from the table"), "{err}");
}

/// The class is typed by a person. The marked copies are held against what each kind of file allows, and a STEP and a DXF file still read.
#[test]
fn row_239_technical_data_marked_for_export_control() {
    let d = Dir::new();
    let package = d.0.join("package");
    std::fs::create_dir_all(package.join("cad")).expect("a folder");
    let put = |name: &str, text: &str| std::fs::write(package.join(name), text).expect("written");
    let step = quarter_solid::step::boxes::boxes(&[quarter_solid::step::boxes::Piece { name: "bracket", size: [30., 20., 10.], density: None }], &[quarter_solid::step::boxes::Group { name: "top", puts: vec![quarter_solid::step::boxes::Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] }]);
    put("cad/bracket.step", &step);
    put("cad/plate.dxf", "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\n0\n10\n5\n20\n5\n40\n2\n0\nENDSEC\n0\nEOF\n");
    put("view.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10 -20 100 50\"><rect width=\"5\" height=\"5\"/></svg>");
    put("report.html", "<!DOCTYPE html>\n<html><body class=\"a\"><h1>Loads</h1></body></html>\n");
    put("readme.txt", "Open bracket.step first.\n");
    let deck = "statics export marking 1\nfolder = package\ndecided = Ann Poe, export officer, 2026-12-20, from CLASS-7\nstatement = S1: Contains technical data & drawings. Export needs a licence.\nfile = cad/bracket.step: class 9E610.a; statement S1\nfile = cad/plate.dxf: class 9E610.a; statement S1\nfile = view.svg: class 9E610.a; statement S1\nfile = report.html: class 9E610.a; statement S1\nfile = readme.txt: class none\nend of the marking\n";
    let f = d.file("bracket.marking", deck);
    // As they are, the four files carry nothing.
    let (code, v, _) = run(&["export-mark", &f]);
    assert_eq!((result(&v, "cad/bracket.step"), result(&v, "readme.txt"), code), ("FAIL", "PASS", 3));
    let out = d.path("out");
    let (code, v, err) = run(&["export-mark", &f, "--to", &out]);
    assert_eq!(code, 0, "{v}{err}");
    let read = |name: &str| std::fs::read_to_string(std::path::Path::new(&out).join(name)).expect("a marked copy");
    for name in ["cad/bracket.step", "cad/plate.dxf"] {
        assert!(read(name).contains("EXPORT CONTROLLED: 9E610.a. Contains technical data & drawings. Export needs a licence."), "{name}");
    }
    assert!(read("view.svg").contains("<text x=\"-10\" y=\"-20\"") && read("view.svg").contains("data &amp; drawings") && read("view.svg").ends_with("</text></svg>"));
    assert!(read("report.html").contains("<body class=\"a\"><p style") && read("report.html").contains("<h1>Loads</h1>"));
    assert_eq!(read("readme.txt"), "Open bracket.step first.\n");
    let list = read("marking-list.csv");
    assert!(list.contains("\"cad/bracket.step\",\"9E610.a\",") && list.contains("\"readme.txt\",none,") && list.ends_with("end of the list\n"));
    assert!(list.contains(&quarter_report::sha256(read("cad/plate.dxf").as_bytes())));
    // The marked files are still files of their kind, with the same shape in them.
    let shape = |b: &[u8]| quarter_solid::read("bracket.step", b).expect("a part");
    assert_eq!(shape(read("cad/bracket.step").as_bytes()).points, shape(step.as_bytes()).points);
    assert_eq!(statics::dxf::read(&read("cad/plate.dxf"), &[], None).expect("a drawing").circles, vec![((5., 5.), 4.)]);
    // The marked package needs nothing more, and a folder is not written over.
    let again = d.file("again.marking", &deck.replace("folder = package", "folder = out").replace("file = readme.txt", "file = marking-list.csv: class none\nfile = readme.txt"));
    let (code, _, err) = run(&["export-mark", &again]);
    assert!(code == 2 && err.contains("may not be called"), "{err}");
    std::fs::remove_file(std::path::Path::new(&out).join("marking-list.csv")).expect("removed");
    let again = d.file("again.marking", &deck.replace("folder = package", "folder = out"));
    assert_eq!(run(&["export-mark", &again]).0, 0);
    assert_eq!(run(&["export-mark", &f, "--to", &out]).0, 2);
    // A file that nobody decided on stops the package.
    put("note.pdf", "%PDF-1.4 not marked %%EOF");
    let (code, v, _) = run(&["export-mark", &f, "--to", &d.path("out2")]);
    assert_eq!((result(&v, "every file has a class"), code), ("FAIL", 3));
    assert!(!std::path::Path::new(&d.path("out2")).exists());
    // One that cannot be marked from here is not called marked.
    let pdf = d.file("pdf.marking", &deck.replace("file = readme.txt", "file = note.pdf: class 9E610.a; statement S1\nfile = readme.txt"));
    let (code, v, _) = run(&["export-mark", &pdf, "--to", &d.path("out3")]);
    assert_eq!((result(&v, "note.pdf"), code), ("Not checked", 5));
    std::fs::remove_file(package.join("note.pdf")).expect("removed");
    let (code, v, _) = run(&["export-mark", &d.file("who.marking", &deck.replace("decided = Ann Poe, export officer, 2026-12-20, from CLASS-7\n", ""))]);
    assert_eq!((result(&v, "who decided"), code), ("Not checked", 3));
    for (old, new, word) in [("class 9E610.a; statement S1\nfile = cad/plate", "statement S1\nfile = cad/plate", "A person decides it"), ("class none", "class none; statement S1", "not controlled has none"), ("statement S1\nfile = view", "statement S2\nfile = view", "no statement")] {
        let (code, _, err) = run(&["export-mark", &d.file("bad.marking", &deck.replace(old, new))]);
        assert!(code == 2 && err.contains(word), "{err}");
    }
}
