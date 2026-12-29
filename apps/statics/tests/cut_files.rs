//! Every kind of file that Statics reads, cut off at every byte, or at 400 places when it is longer than 20 KB, and opened by the
//! same command as a person uses. No panic, no hang, and nothing that passes or is "same" on what is no longer there.
//! A cut that takes only the end of the last line leaves the file whole, and may pass.

mod common;

use std::path::Path;
use std::process::Command;

use common::TempDir;

/// The places to cut at.
fn cuts(len: usize) -> Vec<usize> {
    if len <= 20_000 { (0..len).collect() } else { (0..400).map(|n| n * len / 400).chain([len - 1, len - 2]).collect() }
}

fn statics(args: &[&std::ffi::OsStr]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert!(!text.contains("panicked"), "{args:?}: {text}");
    (o.status.code().unwrap_or_else(|| panic!("{args:?} was ended by a signal")), text)
}

/// Nothing is lost but blanks at the end.
fn whole(all: &[u8], cut: usize) -> bool {
    all[cut..].iter().all(u8::is_ascii_whitespace)
}

/// Runs `look` on every cut. Those that end with 0 must tell what the whole file tells, but for its hash.
fn look(name: &str, all: &[u8]) {
    let d = TempDir::new(&format!("cut-{}", name.replace('.', "-")));
    let f = d.0.join(name);
    let tell = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        let (code, text) = statics(&["look".as_ref(), f.as_os_str()]);
        (code, text.lines().filter(|l| !l.starts_with("SHA-256")).collect::<Vec<_>>().join("\n"))
    };
    let full = tell(all);
    assert_eq!(full.0, 0, "{name}: {}", full.1);
    for cut in cuts(all.len()) {
        let (code, text) = tell(&all[..cut]);
        assert!([0, 2, 5].contains(&code), "{name} cut at {cut}: exit {code}, {text}");
        assert!(code != 0 || text == full.1, "{name} cut at {cut} of {} is told as whole:\n{text}\nand the whole file is\n{}", all.len(), full.1);
    }
}

/// A box, as four kinds of file.
const CORNERS: [[u8; 3]; 8] = [[0, 0, 0], [30, 0, 0], [30, 20, 0], [0, 20, 0], [0, 0, 10], [30, 0, 10], [30, 20, 10], [0, 20, 10]];
const SIDES: [[usize; 3]; 12] = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];

#[test]
fn a_cut_stl_is_never_told_as_whole() {
    let mut binary = vec![0u8; 80];
    binary.extend(12u32.to_le_bytes());
    let mut text = String::from("solid box\n");
    for s in SIDES {
        binary.extend([0u8; 12]);
        text += "facet normal 0 0 0\nouter loop\n";
        for p in s.map(|c| CORNERS[c]) {
            p.iter().for_each(|v| binary.extend(f32::from(*v).to_le_bytes()));
            text += &format!("vertex {} {} {}\n", p[0], p[1], p[2]);
        }
        binary.extend([0u8; 2]);
        text += "endloop\nendfacet\n";
    }
    look("binary.stl", &binary);
    look("text.stl", (text + "endsolid box\n").as_bytes());
}

#[test]
fn a_cut_obj_is_never_told_as_whole() {
    let mut t = String::from("o box\n");
    CORNERS.iter().for_each(|p| t += &format!("v {} {} {}\n", p[0], p[1], p[2]));
    SIDES.iter().for_each(|s| t += &format!("f {} {} {}\n", s[0] + 1, s[1] + 1, s[2] + 1));
    look("box.obj", t.as_bytes());
}

#[test]
fn a_cut_3mf_is_never_told_as_whole() {
    use std::io::Write;
    let v: String = CORNERS.iter().map(|p| format!("<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", p[0], p[1], p[2])).collect();
    let f: String = SIDES.iter().map(|s| format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", s[0], s[1], s[2])).collect();
    let model = format!("<model unit=\"millimeter\"><resources><object id=\"1\"><mesh><vertices>{v}</vertices><triangles>{f}</triangles></mesh></object></resources><build><item objectid=\"1\"/></build></model>");
    let pack = |m: &[u8]| {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m).unwrap();
        z.finish().unwrap().into_inner()
    };
    look("box.3mf", &pack(model.as_bytes()));
    // A whole archive around a model that was cut before it was packed.
    let d = TempDir::new("cut-3mf-inside");
    let file = d.0.join("box.3mf");
    for cut in cuts(model.len()) {
        std::fs::write(&file, pack(&model.as_bytes()[..cut])).unwrap();
        let (code, text) = statics(&["look".as_ref(), file.as_os_str()]);
        assert!(code == 2 || code == 5, "model cut at {cut} of {}: exit {code}, {text}", model.len());
    }
}

#[test]
fn a_cut_step_file_is_never_told_as_whole() {
    look("bracket.step", statics::sample::BRACKET);
}

/// `statics step` holds a cut file against the whole one, and `step-info` reads it alone.
#[test]
fn a_cut_step_file_is_never_the_same_as_the_whole_one() {
    let d = TempDir::new("cut-step");
    let (all, cut_file) = (d.0.join("whole.step"), d.0.join("cut.step"));
    let b = statics::sample::BRACKET;
    std::fs::write(&all, b).unwrap();
    for cut in cuts(b.len()).into_iter().filter(|c| !whole(b, *c)) {
        std::fs::write(&cut_file, &b[..cut]).unwrap();
        for (x, y) in [(&all, &cut_file), (&cut_file, &all)] {
            let (code, text) = statics(&["step".as_ref(), x.as_os_str(), y.as_os_str()]);
            assert_eq!(code, 2, "cut at {cut} of {}: {text}", b.len());
        }
        let (code, text) = statics(&["step-info".as_ref(), cut_file.as_os_str()]);
        assert_eq!(code, 2, "cut at {cut} of {}: {text}", b.len());
    }
}

#[test]
fn a_cut_bom_is_never_the_same_as_the_whole_one() {
    let d = TempDir::new("cut-bom");
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    for name in ["bom-drone-flat.csv", "bom-drone-indented.csv"] {
        let b = std::fs::read(files.join(name)).unwrap();
        let (all, cut_file) = (d.0.join("whole.csv"), d.0.join("cut.csv"));
        std::fs::write(&all, &b).unwrap();
        assert_eq!(statics(&["bom".as_ref(), all.as_os_str(), all.as_os_str()]).0, statics(&["bom".as_ref(), files.join(name).as_os_str(), all.as_os_str()]).0);
        for cut in cuts(b.len()).into_iter().filter(|c| !whole(&b, *c)) {
            std::fs::write(&cut_file, &b[..cut]).unwrap();
            for (x, y) in [(&all, &cut_file), (&cut_file, &all)] {
                let (code, text) = statics(&["bom".as_ref(), x.as_os_str(), y.as_os_str(), "--format".as_ref(), "text".as_ref()]);
                assert!([1, 2, 5].contains(&code), "{name} cut at {cut} of {}: exit {code}, {text}", b.len());
            }
        }
    }
}

/// Every sample sheet, and one sheet with every calculation. Read here by the function that the command and the window both use,
/// as there are thousands of cuts, and 40 of each by the command.
#[test]
fn a_cut_sheet_is_never_checked() {
    use statics::sample as s;
    use statics::sheet::{Check, Sheet, KINDS};
    let every = Sheet { title: "Every kind".into(), checks: KINDS.into_iter().map(Check::new).collect(), ..Sheet::default() }.to_text();
    let d = TempDir::new("cut-sheet");
    let f = d.0.join("cut.check");
    for (n, t) in [s::SHEET, s::STACK, s::STRESS, s::WELD, s::WALL, s::PRESS, s::TAP, s::SPRING, s::BEARING, s::GAP, s::LINE, s::TIRED, s::CASES, s::PULL, s::WIND, &every].into_iter().enumerate() {
        let b = t.as_bytes();
        assert!(Sheet::read(b).is_ok(), "sheet {n}");
        for cut in cuts(b.len()).into_iter().filter(|c| !whole(b, *c)) {
            assert!(Sheet::read(&b[..cut]).is_err(), "sheet {n} cut at {cut} of {}", b.len());
        }
        for cut in (0..40).map(|k| k * b.len() / 40) {
            std::fs::write(&f, &b[..cut]).unwrap();
            let (code, text) = statics(&["check".as_ref(), f.as_os_str()]);
            assert!(code == 2 && !text.contains("[pass]"), "sheet {n} cut at {cut}: exit {code}, {text}");
        }
    }
}

/// A drawing. It has no mark for its end, so a cut can leave a smaller drawing that is whole. It must then never hold as fully
/// drawn what the whole file holds: exit 0 only comes with the same answer or with fewer sizes and lines, which it lists.
#[test]
fn a_cut_drawing_does_not_panic_and_is_not_the_whole_one() {
    let d = TempDir::new("cut-part");
    let f = d.0.join("plate.part");
    let draw = ["Plate", "new by 5 mm", "add point a 60 0", "add point b 60 40", "add point c 0 40", "add line front origin a", "add line right a b", "add line rear b c", "add line left c origin", "add level front", "add upright right", "add level rear", "add upright left", "add distance front = 60 mm", "add distance right = 40 mm"];
    let args: Vec<&std::ffi::OsStr> = [std::ffi::OsStr::new("sketch"), f.as_os_str()].into_iter().chain(draw.iter().map(|s| std::ffi::OsStr::new(*s))).collect();
    let (code, text) = statics(&args);
    assert_eq!(code, 0, "{text}");
    let b = std::fs::read(&f).unwrap();
    let full = statics(&["sketch".as_ref(), f.as_os_str(), "Plate".as_ref()]).1;
    for cut in cuts(b.len()).into_iter().filter(|c| !whole(&b, *c)) {
        std::fs::write(&f, &b[..cut]).unwrap();
        let (code, text) = statics(&["sketch".as_ref(), f.as_os_str(), "Plate".as_ref()]);
        assert!([0, 1, 2].contains(&code), "cut at {cut}: exit {code}, {text}");
        assert!(code != 0 || text != full, "cut at {cut} of {} is told as whole:\n{text}\nfile:\n{}", b.len(), String::from_utf8_lossy(&b));
    }
}

/// The list of bearings that a person gives to `statics bearing --list`, cut at every byte. A cut that loses any line, or part of
/// the end line, is refused. Only a cut that loses blanks and the end of the last line's line end may answer, and then as the whole.
#[test]
fn a_cut_bearing_list_is_refused_and_never_answers() {
    let all = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bearing-list.csv")).unwrap();
    let d = TempDir::new("cut-bearing-list");
    let f = d.0.join("list.csv");
    let need = ["bearing", "--radial", "3500", "--axial", "1000", "--speed", "800", "--life", "20000", "--static", "2", "--json", "--list"];
    let tell = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        let args: Vec<&std::ffi::OsStr> = need.iter().map(|s| s.as_ref()).chain([f.as_os_str()]).collect();
        statics(&args)
    };
    let full = tell(&all);
    assert_eq!(full.0, 5, "{}", full.1);
    for cut in cuts(all.len()) {
        let (code, text) = tell(&all[..cut]);
        assert!([2, 5].contains(&code), "cut at {cut}: exit {code}, {text}");
        if whole(&all, cut) {
            assert!(code == 5 && text == full.1, "cut at {cut} loses only blanks, and answers differently: {text}");
        } else {
            assert_eq!(code, 2, "cut at {cut} of {} is answered:\n{text}", all.len());
        }
    }
}

/// A design review, cut at every byte. Only a cut that loses blanks may be read, and then as the whole. A cut that ends a line
/// early could leave "met" without who, or half a date: the end line is what says that nothing is missing.
#[test]
fn a_cut_design_review_is_refused_and_never_called_finished() {
    let all = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bracket.review")).unwrap();
    let finished = String::from_utf8(all.clone()).unwrap().replace("exit: open | The stress check of the bracket is held | |", "exit: met | The stress check of the bracket is held | Anna K | 2026-12-12").replace("point: open | Ask", "point: closed | Ask");
    let d = TempDir::new("cut-review");
    let f = d.0.join("a.review");
    let tell = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        statics(&["review".as_ref(), f.as_os_str(), "--json".as_ref()])
    };
    for (name, bytes, code) in [("sample", all, 5), ("finished", finished.into_bytes(), 0)] {
        let full = tell(&bytes);
        assert_eq!(full.0, code, "{name}: {}", full.1);
        for cut in cuts(bytes.len()) {
            let (c, text) = tell(&bytes[..cut]);
            assert!([0, 2, 5].contains(&c), "{name} cut at {cut}: exit {c}, {text}");
            if whole(&bytes, cut) {
                assert!(c == code && text == full.1, "{name} cut at {cut} loses only blanks: {text}");
            } else {
                assert_eq!(c, 2, "{name} cut at {cut} of {} is read:\n{text}", bytes.len());
            }
        }
    }
}

/// Own formulas, cut at every byte. A cut file loses an input, a formula or a limit, and a limit that is gone would turn a FAIL
/// into silence: only the end line says that nothing is missing.
#[test]
fn a_cut_file_of_formulas_is_refused_and_never_passes() {
    let all = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bracket.formula")).unwrap();
    let passing = String::from_utf8(all.clone()).unwrap().replace("limit: shear <= 4 MPa", "limit: shear <= 40 MPa");
    let d = TempDir::new("cut-formula");
    let f = d.0.join("a.formula");
    let tell = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        statics(&["formula".as_ref(), f.as_os_str(), "--json".as_ref()])
    };
    for (name, bytes, code) in [("sample", all, 3), ("passing", passing.into_bytes(), 0)] {
        let full = tell(&bytes);
        assert_eq!(full.0, code, "{name}: {}", full.1);
        for cut in cuts(bytes.len()) {
            let (c, text) = tell(&bytes[..cut]);
            assert!([0, 2, 3, 5].contains(&c), "{name} cut at {cut}: exit {c}, {text}");
            if whole(&bytes, cut) {
                assert!(c == code && text == full.1, "{name} cut at {cut} loses only blanks: {text}");
            } else {
                assert_eq!(c, 2, "{name} cut at {cut} of {} is read:\n{text}", bytes.len());
            }
        }
    }
}
