//! Row 239: technical data marked for export control: `statics export-mark FILE.marking [--to FOLDER] [--json]`.
//!
//! ```text
//! statics export marking 1
//! folder = package                         every file in it has to be listed
//! decided = Ann Poe, export officer, 2026-12-20, from CLASS-7
//! statement = S1: This document contains technical data. Export needs a licence.
//! file = bracket.step: class 9E610.a; statement S1
//! file = readme.txt: class none
//! end of the marking
//! ```
//! A person decides the class; it is never worked out or guessed here. Without `--to` each file is looked through for its class and its
//! statement. With `--to` marked copies are written to a new folder: the marking stands in the file, in the way that its kind allows, and a
//! list holds every file with its class and its SHA-256. A PDF gets the marking across every page, in a band without words, and its copy is
//! read again; a binary STL has room for 80 letters. A kind that cannot be marked from here (Excel, pictures) is copied as it is and is Not
//! checked.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::field::{self, Book, Got};
use crate::job::{read_text, segs, Job};
use crate::shared::date;
use crate::shop::{fail, pass, write_new};
use crate::verdict::{bad, parse_args, Check};

pub const HEADER: &str = "statics export marking 1";
pub const END: &str = "end of the marking";
const USAGE: &str = "usage: statics export-mark FILE.marking [--to FOLDER] [--json]";
const LIST: &str = "marking-list.csv";

struct Entry {
    name: String,
    /// None: a person has decided that it is not controlled.
    class: Option<String>,
    statement: Option<String>,
}

/// The text with the marking in it, where the kind of the file has a place for one that its readers leave alone.
fn marked(name: &str, text: &str, class: &str, statement: &str) -> Option<String> {
    let mark = format!("EXPORT CONTROLLED: {class}. {statement}");
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let xml = mark.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "txt" | "md" => Some(format!("{mark}{end}{end}{text}")),
        // Note lines of Statics' own files, and of Python.
        "check" | "formula" | "lug" | "solid" | "frame" | "py" => Some(format!("# {mark}{end}{text}")),
        "inp" => Some(format!("** {mark}{end}{text}")),
        // Group code 999 is a comment.
        "dxf" => Some(format!("999{end}{mark}{end}{text}")),
        "step" | "stp" | "p21" => {
            let at = text.find("ISO-10303-21;")? + "ISO-10303-21;".len();
            Some(format!("{}{end}/* {} */{}", &text[..at], mark.replace("*/", "* /"), &text[at..]))
        }
        "html" | "htm" => {
            let low = text.to_ascii_lowercase();
            let body = low.find("<body")?;
            let at = body + low[body..].find('>')? + 1;
            Some(format!("{}<p style=\"border:2px solid;padding:8px\"><strong>{xml}</strong></p>{}", &text[..at], &text[at..]))
        }
        "svg" => {
            let start = text.find("<svg")?;
            let at = start + text[start..].find('>')? + 1;
            let last = text.rfind("</svg>")?;
            if last < at {
                return None;
            }
            // At the corner of what is shown, and drawn last, so that nothing covers it.
            let shown: Vec<&str> = text[start..at].split("viewBox=\"").nth(1).and_then(|v| v.split('"').next()).map(|v| v.split([' ', ',']).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
            let number = |k: usize| shown.get(k).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.);
            let (x, y) = (number(0), number(1));
            Some(format!("{}<text x=\"{x}\" y=\"{y}\" dy=\"1em\" font-size=\"12\" fill=\"#a00000\">{xml}</text>{}", &text[..last], &text[last..]))
        }
        _ => None,
    }
}

/// The text of a file without tags' escapes and with every run of white space made one.
fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A marked copy of the file, or why there is none.
fn copy(name: &str, bytes: &[u8], class: &str, statement: &str) -> Result<Vec<u8>, String> {
    let mark = format!("EXPORT CONTROLLED: {class}. {statement}");
    if is_pdf(name) {
        return crate::pdf::banner(bytes, &mark);
    }
    // The length of a binary STL follows from its count of triangles.
    let count = bytes.get(80..84).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    if name.to_lowercase().ends_with(".stl") && count.is_some_and(|n| bytes.len() == 84 + 50 * n) {
        if mark.len() > 80 || !mark.is_ascii() {
            return Err("the head of a binary STL has room for 80 plain letters, and the marking is longer. Save it as STEP, or shorten the statement".into());
        }
        let mut out = bytes.to_vec();
        out[..80].fill(b' ');
        out[..mark.len()].copy_from_slice(mark.as_bytes());
        return Ok(out);
    }
    std::str::from_utf8(bytes).ok().and_then(|t| marked(name, t, class, statement)).map(String::into_bytes).ok_or_else(|| "this kind of file is not marked from here. Mark it in the program that made it".to_string())
}

fn is_pdf(name: &str) -> bool {
    name.to_lowercase().ends_with(".pdf")
}

/// The words of a file, page by page for a PDF. None when a PDF cannot be read.
fn words(name: &str, bytes: &[u8]) -> Option<Vec<String>> {
    if is_pdf(name) {
        return crate::pdf::read(bytes).ok().map(|p| p.iter().map(|p| plain(&crate::pdf::words(p))).collect());
    }
    Some(vec![plain(&String::from_utf8_lossy(bytes))])
}

fn entry(g: &Got, statements: &[(String, String)]) -> Result<Entry, String> {
    let Some((name, rest)) = g.1.split_once(':') else { return Err(format!("line {}: file = NAME: class 9E610.a; statement S1.", g.0)) };
    let (mut class, mut statement) = (None, None);
    for s in segs(rest) {
        let (key, v) = s.split_once(' ').unwrap_or((s, ""));
        let into = match key { "class" => &mut class, "statement" => &mut statement, _ => return Err(format!("line {}: \"{s}\" begins with neither class nor statement.", g.0)) };
        if v.trim().is_empty() || into.replace(v.trim().to_string()).is_some() {
            return Err(format!("line {}: {key} is blank, or there twice.", g.0));
        }
    }
    let class = class.ok_or_else(|| format!("line {}: the class is missing. A person decides it; write class none where the file is not controlled.", g.0))?;
    let statement = statement.map(|n| statements.iter().find(|s| s.0 == n).map(|s| s.1.clone()).ok_or_else(|| format!("line {}: there is no statement \"{n}\".", g.0))).transpose()?;
    let class = (!class.eq_ignore_ascii_case("none")).then_some(class);
    if class.is_some() != statement.is_some() {
        return Err(format!("line {}: a controlled file needs its statement, and one that is not controlled has none.", g.0));
    }
    Ok(Entry { name: name.trim().into(), class, statement })
}

/// Every file under a folder, by its way down from it. A link is named and not followed.
fn files(dir: &Path, under: &str, out: &mut Vec<(String, bool)>) -> Result<(), String> {
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = e.file_name().into_string().map_err(|_| format!("a file in {} has a name that is no text.", dir.display()))?;
        let way = if under.is_empty() { name } else { format!("{under}/{name}") };
        let kind = e.file_type().map_err(|x| format!("{way}: {x}"))?;
        if kind.is_dir() { files(&e.path(), &way, out)? } else { out.push((way, kind.is_file())) }
    }
    Ok(())
}

pub struct Package {
    pub job: Job,
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn run(text: &str, dir: &Path, write: bool) -> Result<Package, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "export marking")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let folder = b.need("folder", "The folder of the files, beside this one.")?;
    let base: PathBuf = quarter_engine::reach::beside(dir, &folder.1);
    let decided = b.once("decided")?;
    let mut statements: Vec<(String, String)> = vec![];
    for g in b.many("statement") {
        let (name, t) = g.1.split_once(':').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).filter(|x| !x.0.is_empty() && !x.1.is_empty()).ok_or_else(|| format!("line {}: statement = S1: TEXT.", g.0))?;
        if statements.iter().any(|s| s.0 == name) {
            return Err(format!("line {}: the statement \"{name}\" is there twice.", g.0));
        }
        statements.push((name, t));
    }
    let entries: Vec<Entry> = b.many("file").iter().map(|g| entry(g, &statements)).collect::<Result<_, _>>()?;
    b.finish("title, folder, decided, statement, file")?;
    if entries.is_empty() {
        return Err("there is no file line, so nothing is marked: file = NAME: class 9E610.a; statement S1.".into());
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    if let Some(e) = entries.iter().find(|e| !seen.insert(e.name.clone())) {
        return Err(format!("the file \"{}\" is there twice.", e.name));
    }
    let mut j = Job::new(format!("Export marking {title}"));
    j.checks.push(match decided {
        None => Check::not_checked("who decided", "nobody is named who decided the classes: decided = NAME, ROLE, 2026-12-20, from DOCUMENT."),
        Some(g) => {
            let w: Vec<&str> = g.1.split(',').map(str::trim).collect();
            let [name, role, day, from] = w[..] else { return Err(format!("line {}: decided = NAME, ROLE, 2026-12-20, from DOCUMENT.", g.0)) };
            date("day", day).map_err(|e| format!("line {}: {e}", g.0))?;
            if name.is_empty() || role.is_empty() || !from.starts_with("from ") {
                return Err(format!("line {}: decided needs a name, a role, a day and from DOCUMENT.", g.0));
            }
            pass("who decided", format!("{name}, {role}, {day}, {from}"))
        }
    });
    let mut here = vec![];
    files(&base, "", &mut here)?;
    here.sort();
    let known: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    let loose: Vec<&str> = here.iter().filter(|h| !known.contains(&h.0.as_str())).map(|h| h.0.as_str()).collect();
    j.checks.push(if loose.is_empty() { pass("every file has a class", format!("{} files", here.len())) } else { fail("every file has a class", format!("nobody has decided on: {}", loose.join(", "))) });
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    let mut list = String::from("file,class,sha256\n");
    for e in &entries {
        let label = e.name.clone();
        match here.iter().find(|h| h.0 == e.name) {
            None => {
                j.checks.push(fail(label, "it is listed and is not in the folder"));
                continue;
            }
            Some((_, false)) => {
                j.checks.push(Check::not_checked(label, "it is a link or no plain file, and is not followed."));
                continue;
            }
            _ => {}
        }
        let mut bytes = quarter_report::read_file(&base.join(&e.name), crate::LARGEST_FILE).map_err(|x| format!("{}: {x}", e.name))?;
        let (class, statement) = match (&e.class, &e.statement) {
            (Some(c), Some(s)) => (c, s),
            _ => {
                // Another marking in a file that is said to be free is a contradiction.
                let marked = words(&e.name, &bytes).unwrap_or_default().iter().any(|t| t.to_uppercase().contains("EXPORT CONTROLLED"));
                j.checks.push(if marked { fail(label, "it is listed as not controlled, and its text says EXPORT CONTROLLED") } else { pass(label, "not controlled, as decided") });
                list += &format!("\"{}\",none,{}\n", e.name.replace('"', "\"\""), quarter_report::sha256(&bytes));
                out.push((e.name.clone(), bytes));
                continue;
            }
        };
        // On every page of a PDF, since pages are copied one by one.
        let carries = |b: &[u8]| words(&e.name, b).is_some_and(|w| !w.is_empty() && w.iter().all(|t| t.contains(&plain(class)) && t.contains(&plain(statement))));
        let had = carries(&bytes);
        let made = if had { Ok(bytes.clone()) } else { copy(&e.name, &bytes, class, statement) };
        j.checks.push(match made {
            Ok(_) if had => pass(label, format!("{class}: the marking stands in it")),
            Ok(m) if carries(&m) => {
                if write {
                    bytes = m;
                    pass(label, format!("{class}: marked in the copy"))
                } else {
                    fail(label, format!("{class}: its class and its statement do not stand in it. Write marked copies with --to FOLDER."))
                }
            }
            Ok(_) => Check::not_checked(label, format!("{class}: the marking could not be read back from a copy.")),
            Err(why) => Check::not_checked(label, format!("{class}: no marking was found, and {why}.")),
        });
        list += &format!("\"{}\",\"{}\",{}\n", e.name.replace('"', "\"\""), class.replace('"', "\"\""), quarter_report::sha256(&bytes));
        out.push((e.name.clone(), bytes));
    }
    if entries.iter().any(|e| e.name == LIST) {
        return Err(format!("a file of the package may not be called {LIST}."));
    }
    out.push((LIST.into(), (list + "end of the list\n").into_bytes()));
    j.notes.push("The classes are those of the person who is named. Nothing here says that a class is right, that a licence is not needed, or who may receive a file.".into());
    Ok(Package { job: j, files: out })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(argv, USAGE, &["--to"])?;
        let dir = Path::new(&a.file).parent().unwrap_or(Path::new(""));
        let to = a.get("--to");
        let mut p = run(&read_text(&a.file)?, dir, to.is_some()).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = to {
            // Nothing goes out while a file has no class or is not there.
            if p.job.checks.iter().any(|c| c.say == crate::margins::Say::Fail) {
                p.job.lines.push("nothing was written: see what fails.".into());
            } else {
                let base = Path::new(to);
                std::fs::create_dir(base).map_err(|e| format!("{to} was not made: {e}. It has to be a new folder."))?;
                for (name, bytes) in &p.files {
                    let path = base.join(name);
                    if let Some(up) = path.parent() {
                        std::fs::create_dir_all(up).map_err(|e| format!("{}: {e}", up.display()))?;
                    }
                    write_new(&path, bytes)?;
                }
                p.job.lines.push(format!("written: {} files to {to}", p.files.len()));
            }
        }
        Ok(p.job.out(a.json))
    };
    go().unwrap_or_else(bad)
}
