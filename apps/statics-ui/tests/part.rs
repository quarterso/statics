//! The window's program is also `statics-part`: `statics-app --part ...` answers as `statics-part ...` does, and no
//! window opens. So the geometry engine is shipped once, and `statics-part.exe` is only a launcher (crates/launch).

use std::process::Command;

#[test]
fn the_window_program_answers_as_statics_part_does() {
    let app = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_statics-app")).arg("--part").args(args).output().unwrap();
    let v = app(&["--version"]);
    assert!(String::from_utf8_lossy(&v.stdout).starts_with("statics-part "), "{}", String::from_utf8_lossy(&v.stdout));
    assert_eq!(v.status.code(), Some(0));
    // No file: the usage of statics-part, and 2.
    let none = app(&[]);
    assert_eq!(none.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&none.stderr).contains("usage: statics-part FILE.part"), "{}", String::from_utf8_lossy(&none.stderr));
    // A file that is not there cannot be read: 2, with a word.
    let gone = app(&["/no/such/part.part"]);
    assert_eq!(gone.status.code(), Some(2));
    assert!(!gone.stderr.is_empty());
}
