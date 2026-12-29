//! Row 110: the right file and revision of a part in folders. A file is of the part when its name is the part number,
//! followed by nothing, by a description in words, or by "rev X". The newest revision of each kind of file is named;
//! a name that says nothing clear is listed and never chosen.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::bom::revision_order;
use crate::job::Job;
use crate::shop::{fail, pass};
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics find FOLDER PARTNUMBER [--json]";
const MOST: usize = 200_000;

#[derive(Debug, PartialEq)]
pub enum Name {
    /// Of the part, with its revision if the name says one.
    Part(Option<String>),
    /// It begins with the number but may be another part, or its revision is not clear.
    Unclear(String),
    Other,
}

/// What a file name (without its ending) says about this part number.
pub fn read_name(stem: &str, pn: &str) -> Name {
    let (s, p) = (stem.to_lowercase(), pn.to_lowercase());
    let Some(rest) = s.strip_prefix(&p) else { return Name::Other };
    if rest.is_empty() {
        return Name::Part(None);
    }
    if let Some(first) = rest.chars().next().filter(|c| c.is_alphanumeric()) {
        // "AB-100revC" is this part. "AB-100C" may be revision C or another part, and "AB-1000" is another part.
        if !rest.starts_with("rev") {
            return if first.is_alphabetic() { Name::Unclear("letters stand right after the part number, without the word rev".into()) } else { Name::Other };
        }
    }
    let words: Vec<&str> = rest.split([' ', '_', '-', '.', '(', ')', '[', ']', '+', ',']).filter(|w| !w.is_empty()).collect();
    if let Some(w) = words.iter().find(|w| marked(w)) {
        return Name::Unclear(format!("it is marked \"{w}\""));
    }
    let mut rev = None;
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let value = if w == "rev" || w == "revision" {
            i += 1;
            words.get(i).copied()
        } else {
            w.strip_prefix("rev").filter(|v| v.len() <= 3 && !v.is_empty() && (v.len() == 1 || v.chars().all(|c| c.is_ascii_digit())))
        };
        match value {
            Some(v) if v.len() <= 3 && v.chars().all(|c| c.is_ascii_alphanumeric()) => {
                if rev.replace(v.to_uppercase()).is_some() {
                    return Name::Unclear("it names two revisions".into());
                }
            }
            Some(v) => return Name::Unclear(format!("\"{v}\" after rev is no revision")),
            None if w == "rev" || w == "revision" => return Name::Unclear("rev with nothing after it".into()),
            // A description stands before the revision. A word after it may say that the file is not to be used.
            None if w.len() >= 3 && w.chars().all(char::is_alphabetic) && !w.starts_with("rev") => {
                if rev.is_some() {
                    return Name::Unclear(format!("\"{w}\" stands after the revision"));
                }
            }
            None => return Name::Unclear(format!("\"{w}\" may be part of another part number or a revision without the word rev")),
        }
        i += 1;
    }
    Name::Part(rev)
}

/// A word that says a file is not the one to use.
fn marked(word: &str) -> bool {
    ["old", "copy", "obsolete", "superseded", "draft", "new", "final", "void", "voided", "cancelled", "canceled", "rejected", "scrap", "scrapped", "hold", "wip", "prelim", "preliminary", "not", "dont", "withdrawn", "deleted", "replaced", "bak", "backup", "temp", "tmp", "invalid", "wrong", "archive", "archived"].contains(&word.to_lowercase().as_str())
}

struct Found {
    path: PathBuf,
    ext: String,
    rev: Option<String>,
    sum: String,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, unread: &mut Vec<String>) -> Result<(), String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            unread.push(format!("{}: {e}", dir.display()));
            return Ok(());
        }
    };
    for e in entries {
        let Ok(e) = e else {
            unread.push(format!("an entry of {}", dir.display()));
            continue;
        };
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_symlink() => unread.push(format!("{} is a link and was not followed", p.display())),
            Ok(t) if t.is_dir() => {
                if !e.file_name().to_string_lossy().starts_with('.') {
                    walk(&p, out, unread)?;
                }
            }
            Ok(_) => out.push(p),
            Err(x) => unread.push(format!("{}: {x}", p.display())),
        }
        if out.len() > MOST {
            return Err(format!("there are more than {MOST} files. Name a narrower folder."));
        }
    }
    Ok(())
}

pub fn search(folder: &Path, pn: &str) -> Result<Job, String> {
    if pn.trim().is_empty() || pn.contains(['/', '\\']) {
        return Err("a part number is needed.".into());
    }
    if !folder.is_dir() {
        return Err(format!("{} is not a folder.", folder.display()));
    }
    let (mut all, mut unread) = (vec![], vec![]);
    walk(folder, &mut all, &mut unread)?;
    all.sort();
    let mut j = Job::new(format!("Files of part {pn}"));
    let mut found: Vec<Found> = vec![];
    let mut unclear = vec![];
    for p in &all {
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let shown = quarter_report::place::within(p, folder);
        match read_name(&stem, pn) {
            Name::Other => {}
            Name::Unclear(why) => unclear.push((ext, format!("{shown}: {why}"))),
            Name::Part(rev) => {
                let bytes = match quarter_report::read_file(p, crate::LARGEST_FILE) {
                    Ok(b) => b,
                    Err(e) => {
                        unread.push(format!("{shown}: {e}"));
                        continue;
                    }
                };
                if ext == "step" || ext == "stp" {
                    // What the file itself says, where it says something.
                    if let Ok(s) = crate::step::parse(&String::from_utf8_lossy(&bytes)) {
                        let inside: Vec<&String> = s.parts.iter().filter(|x| x.id.eq_ignore_ascii_case(pn) || x.name.eq_ignore_ascii_case(pn)).flat_map(|x| &x.versions).filter(|v| !v.trim().is_empty()).collect();
                        if let [v] = inside[..] {
                            match &rev {
                                Some(r) if revision_order(r, v) != Some(Ordering::Equal) => j.checks.push(fail(format!("{shown}: name and contents agree"), format!("the name says revision {r}, the file says {v}"))),
                                Some(_) => {}
                                None => j.lines.push(format!("[inside] {shown} says revision {v} in the file; its name says none, so it is not ranked by it")),
                            }
                        }
                    }
                }
                found.push(Found { path: PathBuf::from(shown), ext, rev, sum: quarter_report::sha256(&bytes) });
            }
        }
    }
    j.value("files looked at", all.len() as f64, "");
    j.value("files of the part", found.len() as f64, "");
    let mut by_kind: BTreeMap<String, Vec<&Found>> = BTreeMap::new();
    found.iter().for_each(|f| by_kind.entry(f.ext.clone()).or_default().push(f));
    for (ext, files) in &by_kind {
        let name = format!(".{ext} file");
        let ranked: Vec<&&Found> = files.iter().filter(|f| f.rev.is_some()).collect();
        for f in files {
            j.lines.push(format!("[{}] {}: {}", if f.ext.is_empty() { "file" } else { &f.ext }, f.path.display(), f.rev.as_ref().map_or("no revision in the name".into(), |r| format!("revision {r}"))));
        }
        if ranked.is_empty() {
            if files.len() == 1 {
                j.checks.push(Check::not_checked(name, format!("{}: it has no revision in its name, so it cannot be told whether it is current.", files[0].path.display())));
            } else {
                j.checks.push(Check::not_checked(name, format!("{} files without a revision in their names: none can be chosen.", files.len())));
            }
            continue;
        }
        let mut top: &Found = ranked[0];
        let mut orderable = true;
        for f in &ranked[1..] {
            match revision_order(f.rev.as_deref().unwrap_or(""), top.rev.as_deref().unwrap_or("")) {
                Some(Ordering::Greater) => top = f,
                Some(_) => {}
                None => orderable = false,
            }
        }
        if unclear.iter().any(|u| u.0 == *ext) {
            j.checks.push(Check::not_checked(name, "a file of this kind has a name that is not clear (listed below) and may be newer, so none is chosen."));
            continue;
        }
        if orderable && ranked.iter().filter(|f| revision_order(f.rev.as_deref().unwrap_or(""), top.rev.as_deref().unwrap_or("")) == Some(Ordering::Equal)).all(|f| f.path.parent().is_some_and(|d| d.components().any(|c| c.as_os_str().to_string_lossy().split([' ', '_', '-', '.']).any(marked)))) {
            j.checks.push(Check::not_checked(name, format!("the newest named, {}, lies in a folder marked as not current.", top.path.display())));
            continue;
        }
        if !orderable {
            j.checks.push(Check::not_checked(name, "the revisions are of different schemes (letters and numbers), so the newest cannot be told."));
            continue;
        }
        let same: Vec<&&&Found> = ranked.iter().filter(|f| revision_order(f.rev.as_deref().unwrap_or(""), top.rev.as_deref().unwrap_or("")) == Some(Ordering::Equal)).collect();
        if same.iter().any(|f| f.sum != top.sum) {
            let which: Vec<String> = same.iter().map(|f| f.path.display().to_string()).collect();
            j.checks.push(fail(name, format!("different files say revision {}: {}", top.rev.as_deref().unwrap_or(""), which.join(" and "))));
        } else if files.len() > ranked.len() {
            j.checks.push(Check::not_checked(name, format!("revision {} is the newest named ({}), but {} more file(s) name no revision and may be newer.", top.rev.as_deref().unwrap_or(""), top.path.display(), files.len() - ranked.len())));
        } else {
            let copies = if same.len() > 1 { format!(" ({} identical copies)", same.len()) } else { String::new() };
            j.checks.push(pass(name, format!("take {}: revision {}{copies}", top.path.display(), top.rev.as_deref().unwrap_or(""))));
        }
    }
    if found.is_empty() {
        j.checks.push(Check::not_checked("the part's files", "no file is named after this part number."));
    }
    for u in &unclear {
        j.checks.push(Check::not_checked("unclear name", u.1.clone()));
    }
    for u in &unread {
        j.checks.push(Check::not_checked("not searched", u.clone()));
    }
    j.notes.push("Files are found by their names (and STEP files are read for their own revision). Folders that begin with a dot are left out. A PDM system's own database is not asked.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let js = argv.iter().any(|a| a == "--json");
    let words: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [folder, pn] = words[..] else { return verdict::bad(USAGE.into()) };
    match search(Path::new(folder), pn) {
        Ok(j) => j.out(js),
        Err(e) => verdict::bad(e),
    }
}
