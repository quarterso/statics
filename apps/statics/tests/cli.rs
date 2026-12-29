mod common;

use std::process::Command;

use common::{step_file, StepPart, TempDir, BOM_REV_C, BOM_REV_D};

fn statics(args: &[&std::ffi::OsStr]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().expect("runs");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn bom_json_and_exit_code() {
    let d = TempDir::new("cli-bom");
    let a = d.write("rev-c.csv", BOM_REV_C);
    let b = d.write("rev-d.csv", BOM_REV_D);
    let (code, out, _) = statics(&["bom".as_ref(), a.as_os_str(), b.as_os_str()]);
    assert_eq!(code, 1);
    let j: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON line");
    assert_eq!(j["added"][0]["key"][0], "GB-3100");
    // The engine's own parser reads the Statics report.
    let r = quarter_engine::Report::from_json_line(&out).expect("engine-shaped");
    assert_eq!(r.changed_total(), 3);

    let (code, _, _) = statics(&["bom".as_ref(), a.as_os_str(), a.as_os_str()]);
    assert_eq!(code, 5, "same, but ITEM NO. is not read");

    let (code, out, _) = statics(&["bom".as_ref(), a.as_os_str(), b.as_os_str(), "--format".as_ref(), "text".as_ref()]);
    assert_eq!(code, 1);
    assert!(out.contains("~ GB-1010  revision: B -> C"), "{out}");
}

#[test]
fn step_compare_and_info() {
    let d = TempDir::new("cli-step");
    let parts = [StepPart { id: "SH-1", name: "Shaft", version: "A" }];
    let a = d.write("a.step", &step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts, 4));
    let b = d.write("b.stp", &step_file("2026-11-03T09:15:00", "J. Example", "ExampleCAD 12.1", &parts, 4));
    let (code, out, _) = statics(&["step".as_ref(), a.as_os_str(), b.as_os_str()]);
    assert_eq!(code, 1);
    let j: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(j["header"][0]["field"], "time_stamp");

    let (code, out, _) = statics(&["step-info".as_ref(), a.as_os_str()]);
    assert_eq!(code, 0);
    assert!(out.contains("\"CARTESIAN_POINT\": 4"), "{out}");

    let missing = d.0.join("nope.step");
    let (code, _, err) = statics(&["step".as_ref(), a.as_os_str(), missing.as_os_str()]);
    assert_eq!(code, 2);
    assert!(err.starts_with("refused:"));

    let (code, _, err) = statics(&["frobnicate".as_ref()]);
    assert_eq!(code, 2);
    assert!(err.contains("usage"));
}
