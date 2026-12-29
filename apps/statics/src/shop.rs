//! What the commands of the desk rows share: a plain PASS or FAIL, an angle, and a file that is never written over.

use std::io::Write;
use std::path::Path;

use crate::margins::Say;
use crate::verdict::Check;

pub fn pass(name: impl Into<String>, detail: impl Into<String>) -> Check {
    Check { name: name.into(), say: Say::Pass, margin: None, unit: String::new(), detail: detail.into() }
}

pub fn fail(name: impl Into<String>, detail: impl Into<String>) -> Check {
    Check { name: name.into(), say: Say::Fail, margin: None, unit: String::new(), detail: detail.into() }
}

/// Whether an entry holds the place of one that is not there: "-", "tbd", "n/a", "unknown", "pending". Two of them are no two equal numbers.
pub fn says_nothing(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let all = words.join(" ");
    words.is_empty() || words.iter().any(|w| ["tbd", "tba", "pending"].contains(w)) || ["na", "n a", "none", "no", "unknown", "missing", "open", "nil", "null", "blank", "awaited", "not known", "not given", "not received", "not available", "not applicable", "not yet", "to follow", "to come"].contains(&all.as_str())
}

/// An angle with the word deg behind it, in degrees.
pub fn degrees(name: &str, line: usize, s: &str) -> Result<f64, String> {
    let t = s.trim();
    let Some(n) = t.strip_suffix("deg") else { return Err(format!("line {line}: {name} \"{t}\" has to be a number and deg, as in 90 deg.")) };
    crate::field::bare(name, line, n)
}

/// A new file. One that is there already, or a link, is left as it is.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("{} was not written: {e}", path.display()))
}

/// Saves over a file: written beside it first, so a full disk cannot take it along, and then moved over it. The file beside it
/// is a new one with a name of its own, so no file that is there is lost.
pub fn replace(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut tried = 0u32;
    let (beside, mut new) = loop {
        let beside = file.with_file_name(format!("{name}.{}-{tried}.new", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&beside) {
            Ok(new) => break (beside, new),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tried < 1000 => tried += 1,
            Err(e) => return Err(e),
        }
    };
    let wrote = new.write_all(bytes);
    drop(new);
    wrote.and_then(|()| std::fs::rename(&beside, file)).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}
