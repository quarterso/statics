//! Third hostile QA of 24 December 2026: inputs that gave a wrong answer or a crash. Each goes through the command, or through the reader of its file.

mod r5b;
use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
use r5b::*;

/// A command on a text of its own.
fn on(command: &str, text: &str) -> (i32, serde_json::Value, String) {
    let d = Dir::new();
    let f = d.file("a.txt", text);
    run(&[command, &f])
}

/// Refused with exit 2 and these words.
fn no(command: &str, text: &str, word: &str) {
    let (code, _, err) = on(command, text);
    assert!(code == 2 && err.contains(word), "{command}: exit {code}, {err}");
}

/// A cube of 10 mm as a STEP file.
fn cube() -> String {
    let pieces = [Piece { name: "CUBE", size: [10., 10., 10.], density: None }];
    boxes(&pieces, &[Group { name: "TOP", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] }])
}

/// A line of commas alone was a crash.
#[test]
fn a_mesh_with_a_line_of_commas_is_refused() {
    for t in ["*NODE\n,,\n", "*NODE\n1,0,0,0\n*ELEMENT, TYPE=C3D4\n,,\n", "*NODE\n1,0,0,0\n*NSET, NSET=A\n,\n", "*NODE\n1,0,0,0\n*NSET, NSET=A, GENERATE\n,\n"] {
        assert!(statics::solidmesh::read(t, 1.).err().is_some_and(|e| e.contains("no number")), "{t}");
    }
    assert!(statics::fem::Mesh::read("*NODE\n,,\n", 1.).err().is_some_and(|e| e.contains("no number")));
}

fn pdf(kids: &str, length: &str) -> Vec<u8> {
    format!("%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /MacRomanEncoding >>\nendobj\n5 0 obj\n<< /Length {length} >>\nstream\nBT /F1 10 Tf 80 500 Td (1\\261) Tj ET\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n").into_bytes()
}

/// A quantity of 1 and a letter that the file does not tell was read as 1. A length past every number ran over; pages that are missing were left out,
/// and a list of pages that holds itself twice did not end.
#[test]
fn a_pdf_with_an_unknown_letter_or_a_broken_list_of_pages() {
    let huge = "99999999999999999999999";
    let p = statics::pdf::read(&pdf("3 0 R", huge)).expect("a PDF");
    assert_eq!((p.len(), p[0].cells.len(), p[0].unread), (1, 1, 1));
    assert_eq!(p[0].cells[0].text, "1\u{fffd}");
    assert!(statics::pdf::read(&pdf("3 0 R 9 0 R", huge)).err().is_some_and(|e| e.contains("not in it")));
    assert!(statics::pdf::read(&pdf("2 0 R 2 0 R", huge)).err().is_some_and(|e| e.contains("goes round")));
}

/// Forty lists that each name the next one twice, and no page: two to the fortieth looks, in a file of 3 KB.
#[test]
fn a_pdf_whose_lists_of_pages_hold_no_page_ends() {
    let lists: String = (10..50).map(|n| format!("{n} 0 obj\n<< /Type /Pages /Kids [{0} 0 R {0} 0 R] >>\nendobj\n", n + 1)).collect();
    let text = String::from_utf8(pdf("10 0 R", "1")).expect("text").replace("trailer\n", &format!("{lists}50 0 obj\n<< /Type /Pages /Kids [] >>\nendobj\ntrailer\n"));
    assert!(statics::pdf::read(text.as_bytes()).err().is_some_and(|e| e.contains("no page in a list")));
}

/// One packed object of 100 KB that is named 2000 times.
#[test]
fn a_pdf_that_names_one_packed_object_many_times_is_refused() {
    let head: String = (0..2000).map(|n| format!("{} 0 ", 100 + n)).collect();
    let body = format!("{head}[{}]", "0 ".repeat(50_000));
    let packed = format!("60 0 obj\n<< /Type /ObjStm /N 2000 /First {} /Length {} >>\nstream\n{body}\nendstream\nendobj\ntrailer\n", head.len(), body.len());
    let text = String::from_utf8(pdf("3 0 R", "1")).expect("text").replace("trailer\n", &packed);
    assert!(statics::pdf::read(text.as_bytes()).err().is_some_and(|e| e.contains("unpacks to more")));
}

/// One dimension of 50 mm with this text, in a style with these words, and more entities.
fn needs(post: &str, text: &str, more: &str) -> statics::dxfneeds::Drawing {
    let t = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nDIMSTYLE\n2\nFIT\n3\n{post}\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nDIMENSION\n8\n0\n3\nFIT\n70\n0\n42\n50\n1\n{text}\n10\n0\n20\n90\n{more}0\nENDSEC\n0\nEOF\n");
    statics::dxfneeds::read(&t, &["NOTES".to_string()], None).expect("a drawing")
}

/// A fit in the style, a thread in inches and a fraction were taken for sizes with the general tolerance or with limits of their own.
/// The lower line of a composite frame and texts on other layers were dropped without a word.
#[test]
fn a_drawing_does_not_lose_a_fit_a_thread_or_the_second_line_of_a_frame() {
    use statics::dxfneeds::Need;
    for (post, text, want) in [("", "", Need::Bare), ("<> H7", "", Need::Open), (" H7", "<>", Need::Open), ("", "0.25-20 UNC", Need::Open), ("", "1\\S1#2;", Need::Open), ("", "9.9-10.1", Need::Limits(9.9, 10.1)), ("", "9.9-10.1 THRU", Need::Limits(9.9, 10.1))] {
        assert_eq!(needs(post, text, "").items[0].need, want, "{post} {text}");
    }
    let frame = "0\nTOLERANCE\n8\n0\n10\n0\n20\n0\n1\n{\\Fgdt;j}%%v{\\Fgdt;n}0.2%%vA^J%%v{\\Fgdt;n}0.05%%vA\n";
    let d = needs("", "", frame);
    assert_eq!((d.items.len(), d.closed.values().sum::<usize>()), (2, 1));
    let d = needs("", "", "0\nTEXT\n8\nTITLE\n10\n0\n20\n0\n1\nDEBURR\n");
    assert_eq!((d.items.len(), d.other.get("TITLE").copied()), (1, Some(1)));
}

/// 80 C against at most 333 K was 80 against 333; an estimate within -5 % had its worst better than its best; a blank line for when to stop passed.
#[test]
fn plans_refuse_what_turned_a_check_round() {
    let f = "bracket.proposal";
    refuses("proposal", f, &[("ask = load: at least 5 kN, ours 6 kN,", "ask = coolant: at most 333 K, ours 80 C,")], "in K");
    refuses("proposal", f, &[("within 5 %", "within -5 %")], "0 % or more");
    refuses("proposal", f, &[("overhead = 15 %", "overhead = -15 %")], "0 % or more");
    refuses("test-procedure", "arm.procedure", &[("stop = a crack is seen", "stop =")], "is blank");
    // The first of two instruments of one name counted, and the second was dropped.
    let text = sample("arm.procedure");
    let line = text.lines().find(|l| l.starts_with("instrument = ")).expect("an instrument");
    no("test-procedure", &text.replace(line, &format!("{line}\n{line}")), "there twice");
    let line = text.lines().find(|l| l.starts_with("measure = ")).expect("a measure");
    no("test-procedure", &text.replace(line, &format!("{line}\n{line}")), "there twice");
}

/// A date without a name was a signature.
#[test]
fn a_first_article_is_not_signed_by_nobody() {
    let d = Dir::new();
    for name in ["plate.dxf", "plate-results.csv"] {
        d.file(name, &sample(name));
    }
    let f = d.file("plate.fai", &changed("plate.fai", &[("signed = Ann Poe, 2026-12-20", "signed = , 2026-12-20")]));
    let (code, _, err) = run(&["first-article", &f]);
    assert!(code == 2 && err.contains("needs a name"), "{code} {err}");
}

/// Each of these was passed over, and the structure passed without its load, its support or its distance.
#[test]
fn a_structure_refuses_lines_that_do_nothing() {
    refuses("assembly-modes", "wing.frame", &[("by 20 percent", "by -20 percent")], "more than 0 percent");
    refuses("distortion", "bench.frame", &[("fix = B: x y z rx ry rz", "fix = B:")], "no way that is held");
    refuses("internal-loads", "aircraft.frame", &[("balance = pull up: yes", "balance = pul up: yes")], "nothing that loads it");
    refuses("distortion", "bench.frame", &[("fix = B:", "load factor = launch: z 5\nfix = B:")], "no mass");
    let (_, v, _) = with("internal-loads", "aircraft.frame", &[]);
    assert!(v["notes"].as_array().is_some_and(|n| n.iter().any(|n| n.as_str().is_some_and(|n| n.contains("no weight of their own: left wing")))), "{v}");
}

/// A hold without its ways held nothing, and of two laminas of one name the first was dropped.
#[test]
fn a_hold_without_a_way_and_a_lamina_twice_are_refused() {
    let solid = |more: &str| format!("statics solid 1\nmesh = a.inp\nmesh unit = mm\nmaterial = steel: set BODY, modulus 210 GPa, poisson 0.3\n{more}factor = 1\nend of the solid\n");
    no("solid-stress", &solid("hold = FOOT:\n"), "no way that is held");
    let tape = "lamina = tape: e1 140 GPa, e2 9 GPa, e3 9 GPa, nu12 0.3, nu23 0.4, nu13 0.3, g12 5 GPa, g23 3.2 GPa, g13 5 GPa\n";
    no("solid-stress", &solid(&tape.repeat(2)), "there twice");
    no("topology", "statics topology 1\ncells = 4 2\ncell size = 1 mm\nthickness = 1 mm\nE = 70 GPa\nnu = 0.3\nfix = 0 0 to 0 2:\nload = 4 0 to 4 0: 0 -10 N\nkeep = 50 percent\nend of the topology\n", "no way that is held");
}

/// A load factor of 0.2 made the teeth five times as strong.
#[test]
fn a_transmission_refuses_a_load_factor_under_1() {
    let t = |by: &str| format!("statics transmission 1\npower = 5 kW\nspeed = 1450 rpm\nefficiency = 98 percent\nlife = 20000 h\nmodules = 2 3 4\nshaft sizes = 20 30 40\nstage = 1: pinion teeth 20, gear teeth 60, width 10, load factor {by}, pinion J 0.34, gear J 0.41\ngear modulus = 206 GPa\ngear poisson ratio = 0.3\nallowable bending stress = 300 MPa\nallowable contact stress = 1100 MPa\nshaft = 1: span 120 mm, pinion at 60 mm\nshaft = 2: span 120 mm, gear at 60 mm\nallowable shaft stress = 60 MPa\nbending notch factor = 2\ntorsion notch factor = 1.6\nend of the transmission\n");
    no("transmission", &t("0.2"), "1 or more");
    let (code, v, _) = on("transmission", &t("1.8"));
    assert!(code != 2 && v["notes"].to_string().contains("on the teeth alone"), "{v}");
}

/// Two points of an axis at one height lie in a circle of 0.01 mm however far the axis leans.
#[test]
fn an_axis_measured_at_one_height_does_not_pass() {
    let t = |points: &str| format!("statics geometric 1\ntolerance = T: kind perpendicularity, of axis, zone 0.05 mm, datum A\ndirection = T: 0 0 1\npoints = T: {points}\nend of the tolerances\n");
    let (code, v, _) = on("geometric", &t("0 0 5, 0.01 0 5"));
    assert_eq!((result(&v, "T, measured"), code), ("Not checked", 5));
    assert_eq!(on("geometric", &t("0 0 5, 0.01 0 25")).0, 0);
}

/// A field in one plane was taken for the whole depth of the part, and covered it.
#[test]
fn a_flat_temperature_field_does_not_cover_a_solid_part() {
    let d = Dir::new();
    let step = d.file("cube.step", &cube());
    let go = |heights: &[f64], svg: &str| {
        let mut t = String::from("x (mm),y (mm),z (mm),temperature (C)\n");
        for z in heights {
            for (x, y) in [(0, 0), (0, 10), (10, 0), (10, 10)] {
                t += &format!("{x},{y},{z},40\n");
            }
        }
        let f = d.file("field.csv", &(t + "end of the field\n"));
        run(&["heat-map", &step, "--field", &f, "--svg", &d.path(svg), "--limit", "80 C"])
    };
    let (code, v, _) = go(&[5.], "a.svg");
    assert_eq!((result(&v, "the field along z"), code), ("Not checked", 5));
    assert_eq!(go(&[0., 10.], "b.svg").0, 0);
}

/// One of two files of the inside had no velocity, and the largest passed on the other. A velocity of -20 m/s was under every limit.
#[test]
fn flow_results_that_do_not_show_all_of_the_inside_do_not_pass() {
    let d = Dir::new();
    d.file("in.csv", "area (mm2),normal velocity (m/s)\n1000,-5\nend of the export\n");
    d.file("out.csv", "area (mm2),normal velocity (m/s)\n1000,5\nend of the export\n");
    d.file("b.csv", "pressure (Pa)\n90\nend of the export\n");
    let go = |cells: &str, more: &str| {
        d.file("a.csv", &format!("velocity (m/s),pressure (Pa)\n{cells},90\nend of the export\n"));
        let (code, v, _) = run(&["cfd-check", &d.file("duct.cfd", &format!("statics cfd 1\ndensity = 1.2 kg/m3\ninlet = i: in.csv\noutlet = o: out.csv\ninside = a: a.csv\n{more}mass balance = 1 %\nlargest velocity = 12 m/s\nend of the cfd\n"))]);
        (result(&v, "largest velocity").to_string(), code)
    };
    assert_eq!(go("8", ""), ("PASS".to_string(), 0));
    assert_eq!(go("8", "inside = b: b.csv\n"), ("Not checked".to_string(), 5));
    assert_eq!(go("-20", ""), ("FAIL".to_string(), 3));
}

/// "0,20 %" was read as 0 of the unit ",20 %".
#[test]
fn a_mill_certificate_refuses_a_decimal_comma() {
    let t = |order: &str, has: &str| format!("statics mill certificate 1\norder = C: at most {order} %\ncertificate = C: {has} %\nend of the certificate\n");
    no("mill-certificate", &t("0,20", "0,20"), "has a comma");
    no("mill-certificate", &t("0.20", "0,17"), "has a comma");
    assert_eq!(result(&on("mill-certificate", &t("0.20", "0.17")).1, "C, at most 0.2 %"), "PASS");
}

/// An empty folder and no file line passed as a marked package.
#[test]
fn an_export_marking_of_nothing_does_not_pass() {
    let d = Dir::new();
    std::fs::create_dir(d.path("package")).expect("a folder");
    let f = d.file("a.marking", "statics export marking 1\nfolder = package\ndecided = Ann Poe, export officer, 2026-12-20, from CLASS-7\nend of the marking\n");
    let (code, _, err) = run(&["export-mark", &f]);
    assert!(code == 2 && err.contains("no file line"), "{code} {err}");
}

/// 120 pictures of 4000 x 4000 would take 7.7 GB at once.
#[test]
fn a_turning_picture_that_takes_too_much_memory_is_refused() {
    let d = Dir::new();
    let step = d.file("cube.step", &cube());
    let (code, _, err) = run(&["picture", &step, "--to", &d.path("a.png"), "--size", "4000 4000", "--spin", "120"]);
    assert!(code == 2 && err.contains("more memory"), "{code} {err}");
}

/// The ground may go without a box, and the answer has to say so.
#[test]
fn an_assembly_says_that_its_ground_has_no_box() {
    let t = "statics assembly 1\nground = base\nplace = base.pin: at 0 0 0, z 0 0 1, x 1 0 0\nplace = arm.low: at 0 0 0, z 0 0 1, x 1 0 0\nplace = arm.top: at 50 0 0, z 0 0 1, x 1 0 0\nplace = tip.pin: at 0 0 0, z 0 0 1, x 1 0 0\njoint = J1: kind fixed, on base.pin, part arm.low\njoint = J2: kind fixed, on arm.top, part tip.pin\nbox = arm: 0 -5 0 to 50 5 5\nbox = tip: 0 -5 0 to 20 5 5\nend of the assembly\n";
    let (code, v, _) = on("assembly", t);
    let c = check(&v, "parts keep clear of each other");
    assert!(code == 0 && c["result"] == "PASS" && c["detail"].as_str().is_some_and(|d| d.contains("base has no box")), "{v}");
}
