//! Adversarial review of the main line (audit-b). Each test names a bug that was found by trying to break the app.

use std::process::Command;

/// Runs `statics step-info` on a file in its own process, so a stack overflow ends that process and not this test.
fn step_info(name: &str, text: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("statics-review-main-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("deep.step");
    std::fs::write(&file, text).expect("writes");
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("step-info").arg(&file).output().expect("runs");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&dir);
    (o.status.code(), String::from_utf8_lossy(&o.stderr).into())
}

fn deep(n: usize) -> String {
    format!("{}{}", "(".repeat(n), ")".repeat(n))
}

/// src/step.rs: `Lexer::param` and `Lexer::list` call each other once per bracket with no depth limit. hangs.rs only nests
/// brackets inside an entity that is skipped (X), so it never reaches them. Inside PRODUCT, a complex instance or a header
/// line they are parsed, and a small hostile file overflows the stack: the process is killed by a signal, with no answer.
#[test]
fn deep_brackets_in_a_parsed_step_entity_get_an_answer_not_a_crash() {
    let n = 200_000;
    let cases = [
        ("product", format!("ISO-10303-21;HEADER;ENDSEC;DATA;#1=PRODUCT({});ENDSEC;END-ISO-10303-21;", deep(n))),
        ("complex", format!("ISO-10303-21;HEADER;ENDSEC;DATA;#1=(A({}));ENDSEC;END-ISO-10303-21;", deep(n))),
        ("header", format!("ISO-10303-21;HEADER;FILE_DESCRIPTION({});ENDSEC;DATA;ENDSEC;END-ISO-10303-21;", deep(n))),
    ];
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|(name, text)| {
            let (code, err) = step_info(name, text);
            (code.is_none() || err.contains("overflow")).then(|| format!("{name}: killed (exit {code:?}): {}", err.lines().next().unwrap_or("")))
        })
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}
