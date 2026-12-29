//! Row 108: versions of a part's folder, and the way back. The store is the suite's own (`.quarter/versions` in the
//! folder); what stands there now is saved before anything is put back.

use std::path::Path;

use quarter_versions::{Store, Version};

use crate::verdict;

pub const USAGE: &str = "usage: statics versions save FOLDER \"WHAT CHANGED\" --who NAME\n       statics versions list FOLDER\n       statics versions changes FOLDER ID\n       statics versions back FOLDER ID [FILE ...] --who NAME\n       statics versions verify FOLDER";

fn run(argv: &[String]) -> Result<(String, i32), String> {
    let mut words: Vec<&String> = vec![];
    let mut who: Option<&String> = None;
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        if a == "--who" {
            if who.replace(it.next().ok_or_else(|| format!("--who needs a name.\n{USAGE}"))?).is_some() {
                return Err("--who is there twice.".into());
            }
        } else if a.starts_with("--") {
            return Err(format!("{a} is not known.\n{USAGE}"));
        } else {
            words.push(a);
        }
    }
    let (Some(verb), Some(folder)) = (words.first(), words.get(1)) else { return Err(USAGE.into()) };
    let root = Path::new(folder.as_str());
    if !std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()) {
        return Err(format!("{folder} is not a folder."));
    }
    let store = Store::new(root);
    let rest = &words[2..];
    let by = || who.map(|w| w.trim()).filter(|w| !w.is_empty()).ok_or_else(|| format!("--who NAME says who saved it.\n{USAGE}"));
    let find = |id: &str| -> Result<Version, String> { store.version(id).ok_or_else(|| format!("there is no version {id}. statics versions list {folder} shows them.")) };
    let left = |v: &Version| v.left.iter().map(|l| format!("[Not saved] {l}\n")).collect::<String>();
    match (verb.as_str(), rest) {
        ("save", [what]) => match store.save(what, by()?)? {
            Some(v) => Ok((format!("saved version {} of {} files\n{}", v.id, v.files.len(), left(&v)), if v.left.is_empty() { 0 } else { 5 })),
            None => Ok(("nothing changed since the last version, so none was added\n".into(), 0)),
        },
        ("list", []) => {
            let all = store.all();
            let lost: String = store.unreadable().iter().map(|i| format!("[FAIL] version {i} cannot be read: its list is cut or damaged\n")).collect();
            if all.is_empty() {
                return Ok(if lost.is_empty() { ("there is no version yet\n".into(), 5) } else { (lost, 3) });
            }
            let code = if lost.is_empty() { 0 } else { 3 };
            Ok((lost + &all.iter().map(|v| format!("{}  {}  {}{}  ({} files)\n", v.id, v.who, v.words, if v.by_itself { " [made by itself]" } else { "" }, v.files.len())).collect::<String>(), code))
        }
        ("changes", [id]) => {
            let v = find(id)?;
            let c = store.since(&v)?;
            let mut out = format!("since version {}: {}\n", v.id, c.text());
            for (word, list) in [("changed", &c.changed), ("added", &c.added), ("removed", &c.removed)] {
                list.iter().for_each(|p| out += &format!("{word}: {p}\n"));
            }
            c.moved.iter().for_each(|(a, b)| out += &format!("moved: {a} to {b}\n"));
            Ok((out, if c.is_empty() { 0 } else { 1 }))
        }
        ("back", [id, files @ ..]) => {
            let v = find(id)?;
            let only: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            if let Some(f) = only.iter().find(|f| !v.files.contains_key(*f)) {
                return Err(format!("{f} is not in version {id}."));
            }
            let wrong = store.back(&v, (!only.is_empty()).then_some(&only[..]), by()?)?;
            let what = if only.is_empty() { "the folder".to_string() } else { only.join(", ") };
            let mut out = format!("put back {what} as in version {}; what stood there before was saved first\n", v.id);
            wrong.iter().for_each(|w| out += &format!("[Not done] {w}\n"));
            Ok((out, if wrong.is_empty() { 0 } else { 5 }))
        }
        ("verify", []) => {
            let damaged = store.check();
            if damaged.is_empty() && store.all().is_empty() {
                return Ok(("there is no version yet\n".into(), 5));
            }
            Ok(if damaged.is_empty() { ("every kept file reads back as it was saved\n".into(), 0) } else { (damaged.iter().map(|d| format!("[FAIL] damaged: {d}\n")).collect(), 3) })
        }
        _ => Err(USAGE.into()),
    }
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    match run(argv) {
        Ok((o, c)) => (o, String::new(), c),
        Err(e) => verdict::bad(e),
    }
}
