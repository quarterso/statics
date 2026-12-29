//! What the tests of rows 120 to 239 share: a sample of samples/r5b with words of it changed, run through the command itself.

#![allow(dead_code)]

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A folder of one call's own, removed when it is dropped.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        let d = std::env::temp_dir().join(format!("statics-r5b-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        Dir(d)
    }
    pub fn file(&self, name: &str, text: &str) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, text).expect("written");
        p.to_string_lossy().into_owned()
    }
    pub fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn sample(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/r5b").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// `statics` with these words: the exit code, what it printed, and what it said on the error channel.
pub fn plain(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().expect("statics runs");
    let (text, err) = (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned());
    println!("$ statics {}\n{text}{err}", args.join(" "));
    (out.status.code().unwrap_or(-1), text, err)
}

pub fn run(args: &[&str]) -> (i32, Value, String) {
    let mut a = args.to_vec();
    a.push("--json");
    let (code, text, err) = plain(&a);
    (code, serde_json::from_str(&text).unwrap_or(Value::Null), err)
}

pub fn changed(name: &str, changes: &[(&str, &str)]) -> String {
    let mut text = sample(name);
    for (old, new) in changes {
        assert!(text.contains(old), "the sample has no \"{old}\"");
        text = text.replace(old, new);
    }
    text
}

/// The sample with each first text put in place of the second, through the command.
pub fn with(command: &str, name: &str, changes: &[(&str, &str)]) -> (i32, Value, String) {
    let d = Dir::new();
    let f = d.file(name, &changed(name, changes));
    run(&[command, &f])
}

pub fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).unwrap_or_else(|| panic!("no value {name} in {v}"))["value"].as_f64().expect("a number")
}

pub fn check<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name} in {v}"))
}

pub fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    check(v, name)["result"].as_str().expect("a word")
}

pub fn margin(v: &Value, name: &str) -> f64 {
    check(v, name)["margin"].as_f64().expect("a margin")
}

/// Within a share of the number.
pub fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * b.abs(), "{a} is not {b}");
}

pub fn values(v: &Value, want: &[(&str, f64)]) {
    for (n, x) in want {
        let got = value(v, n);
        assert!((got - x).abs() <= 1e-5 * x.abs() + 1e-12, "{n}: {got} is not {x}");
    }
}

/// Refused with exit 2, no answer, and these words.
pub fn refuses(command: &str, name: &str, changes: &[(&str, &str)], word: &str) {
    let (code, v, err) = with(command, name, changes);
    assert!(code == 2 && v.is_null() && err.contains(word), "{command} {changes:?}: exit {code}, {err}");
}
