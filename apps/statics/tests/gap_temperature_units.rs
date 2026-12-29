//! `statics gap`: a temperature in F is not held against one in C as if both were on one scale.

mod common;
use common::TempDir;
use std::process::Command;

fn run(row: &str) -> (i32, String) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let t = TempDir::new(&format!("gap-temp-{}", CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let f = t.write("gap.csv", &format!("name,solver,hand,abs limit\n{row}\nend of the table\n"));
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).arg("gap").arg(f).args(["--tolerance", "5 percent"]).output().expect("statics runs");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    println!("{row}\n{text}");
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn a_temperature_is_compared_only_on_one_scale() {
    // 176 °F is 80 C, and the hand sum says 97.8 C: not the same temperature.
    for row in ["tip,176 °F,97.8 C,1 C", "tip,80 °F,44.4 °C,1 °C", "tip,373 K,373 C,1 K"] {
        let (code, text) = run(row);
        assert!(code != 0 && !text.contains("[PASS]"), "{row}: {code} {text}");
    }
    // One scale, also when it is written in two ways, and a limit that is a difference in another unit.
    for row in ["tip,80 C,80.5 °C,1 C", "tip,353 K,353.5 K,1 K", "tip,176 °F,177 °F,3 °F", "tip,80 C,80.5 C,2 °F"] {
        let (code, text) = run(row);
        assert_eq!(code, 0, "{row}: {text}");
    }
}
