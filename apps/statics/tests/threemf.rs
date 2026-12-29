//! QA 23 December: `within` and `clash` took a 3MF and then said "It is not a STEP file."

use std::io::Write;

use statics::margins::Say;

/// Cubes of 10 mm, one object, placed once for each x.
fn cubes(at: &[f32]) -> Vec<u8> {
    let corners = [[0, 0, 0], [10, 0, 0], [10, 10, 0], [0, 10, 0], [0, 0, 10], [10, 0, 10], [10, 10, 10], [0, 10, 10]];
    let sides = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
    let v: String = corners.iter().map(|p| format!("<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", p[0], p[1], p[2])).collect();
    let f: String = sides.iter().map(|s| format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", s[0], s[1], s[2])).collect();
    let items: String = at.iter().map(|x| format!("<item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 {x} 0 0\"/>")).collect();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
    write!(z, "<model unit=\"millimeter\"><resources><object id=\"1\"><mesh><vertices>{v}</vertices><triangles>{f}</triangles></mesh></object></resources><build>{items}</build></model>").unwrap();
    z.finish().unwrap().into_inner()
}

#[test]
fn within_and_clash_read_a_3mf() {
    // Two cubes, 0 to 10 and 20 to 30 along x: 30 x 10 x 10 mm.
    let apart = cubes(&[0., 20.]);
    let j = statics::within::run("two.3mf", &apart, [40., 20., 20.], None, None).unwrap();
    assert!(j.checks.iter().all(|c| c.say == Say::Pass), "{:?}", j.checks);
    let j = statics::clash::run("two.3mf", &apart).unwrap();
    assert!(j.checks.iter().all(|c| c.say == Say::Pass), "{:?}", j.checks);
    // The same cube twice at one place is not passed.
    let j = statics::clash::run("two.3mf", &cubes(&[0., 0.])).unwrap();
    assert!(j.checks.iter().any(|c| c.name == "no two parts at one place" && c.say == Say::NotChecked), "{:?}", j.checks);
}

/// QA 23 December: `--to` with no file after it wrote nothing and said nothing; `--wall` with no value left the walls out.
#[test]
fn an_option_with_nothing_after_it_is_refused() {
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for (out, what) in [
        (statics::bomfrom::cli(&words(&["a.step", "--to"])), "--to needs"),
        (statics::bomfrom::cli(&words(&["a.step", "--prices"])), "--prices needs"),
        (statics::change::cli(&words(&["a.change", "--bom", "b.csv", "--to"])), "--to needs"),
        (statics::print::cli(&words(&["a.stl", "--build", "200 200 200 mm", "--overhang", "45", "--wall"])), "--wall needs"),
    ] {
        assert_eq!(out.2, 2, "{what}: {}", out.0);
        assert!(out.1.contains(what), "{what}: {}", out.1);
    }
}

/// QA 23 December: saving bracket.part wrote bracket.new and moved it over the part, so a bracket.new of the person was lost.
#[test]
fn a_save_leaves_every_other_file_as_it_was() {
    let dir = std::env::temp_dir().join(format!("statics-replace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bracket.part");
    let others = ["bracket.new".to_string(), "bracket.part.new".to_string(), format!("bracket.part.{}-0.new", std::process::id())];
    others.iter().for_each(|n| std::fs::write(dir.join(n), "mine").unwrap());
    std::fs::write(&file, "old").unwrap();
    statics::shop::replace(&file, b"new").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
    others.iter().for_each(|n| assert_eq!(std::fs::read_to_string(dir.join(n)).unwrap(), "mine", "{n}"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// QA 23 December: a file name that is not UTF-8 ended the program with a panic.
#[cfg(unix)]
#[test]
fn a_file_name_that_is_not_utf_8_is_refused() {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.stl");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("look").arg(name).output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("is not UTF-8 text"));
}

/// QA 23 December: `statics look X.part` told no size and ended with 0.
#[test]
fn look_at_a_drawing_is_not_checked() {
    let seen = statics::sheet::look("bracket.part", b"name = \"x\"\n").unwrap();
    assert!(seen.partial && seen.facts.is_empty(), "{:?}", seen.facts);
}
