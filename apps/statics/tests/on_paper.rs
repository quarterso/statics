//! What the tests of a sheet from a file to the words share.
#![allow(dead_code)]

use quarter_report::limits::{Answer, Verdict};
use statics::sheet::{Judged, Now, Sheet};
use std::path::PathBuf;
use std::process::Command;

/// A folder of its own under the temporary one, that goes when it is dropped.
pub struct Room(pub PathBuf);

impl Room {
    pub fn new(name: &str) -> Room {
        let p = std::env::temp_dir().join(format!("statics-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Room(p)
    }
    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The command as a person starts it: its exit code and all that it writes.
pub fn statics(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

pub fn check(room: &str, text: &str) -> (i32, String) {
    let d = Room::new(room);
    statics(&["check", &d.write("a.check", text)])
}

#[track_caller]
pub fn line<'a>(text: &'a str, what: &str) -> &'a str {
    text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no \"{what}\" in {text}"))
}

/// A sheet with other values, by the names in the brackets or at the start of a line. What is not in it is added.
pub fn with(text: &str, changes: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    for (k, v) in changes {
        let key = format!("[{k}] =");
        match lines.iter().position(|l| l.contains(&key)).or_else(|| lines.iter().position(|l| l.starts_with(&format!("{k} =")))) {
            Some(n) if lines[n].contains(&key) => lines[n] = format!("x {key} {v}"),
            Some(n) => lines[n] = format!("{k} = {v}"),
            None => {
                let end = lines.iter().position(|l| l.starts_with("end of")).unwrap();
                lines.insert(end, format!("x {key} {v}"));
            }
        }
    }
    lines.join("\n") + "\n"
}

pub fn judge(text: &str, changes: &[(&str, &str)]) -> Judged {
    Sheet::read(with(text, changes).as_bytes()).unwrap().judge(0)
}

pub fn page(text: &str) -> String {
    quarter_report::page::page(&Sheet::read(text.as_bytes()).unwrap().report(&Now::None, None))
}

#[track_caller]
pub fn value(j: &Judged, id: &str) -> f64 {
    j.outs.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}: {j:?}")).value
}

/// Within a part of it: 1e-3 is a thousandth.
#[track_caller]
pub fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} and not {b}");
}

#[track_caller]
pub fn of<'a>(j: &'a Judged, what: &str) -> &'a Verdict {
    j.verdicts.iter().find(|v| v.what.starts_with(what)).unwrap_or_else(|| panic!("no {what}: {:?}", j.verdicts))
}

#[track_caller]
pub fn not(j: &Judged, what: &str, why: &str) {
    let v = of(j, what);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{v:?} does not say \"{why}\"");
}

/// No value at all, every limit Not checked, and this reason.
#[track_caller]
pub fn refused(j: &Judged, why: &str) {
    assert!(j.outs.is_empty() && j.verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))), "{:?}", j.verdicts);
    assert!(j.refused.as_deref().is_some_and(|r| r.contains(why)), "{:?} does not say \"{why}\"", j.refused);
}
