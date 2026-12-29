//! Marks on a drawing: notes, arrows, clouds, sizes and stamps on a page of a PDF or on a picture.
//!
//! They live in a small text file beside the drawing, `bracket.pdf` has `bracket.pdf.marks`, one mark on a line. The
//! drawing is only ever read. A mark has its place as a part of the page, so it is in the same spot at every zoom, and
//! it remembers the drawing it was put on by that file's SHA-256. When the drawing is replaced, its marks say so. They
//! are never moved and never taken as right for the new one until a person says they are.
//!
//! A line that cannot be read is kept as it is, named with its number, and written back when the file is saved.

mod list;
mod shape;
mod when;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub use list::{csv, text};
pub use shape::{paper_length, strokes, svg, words_at};
pub use when::{good as good_date, now};

/// The newest form of the file that this reads. A newer one is not opened, so that nothing in it is lost.
pub const FORM: u64 = 1;
/// A file of marks is small. One above this is something else.
const LARGEST: u64 = 16 << 20;
const LONGEST: usize = 4000;

/// A place on a page: 0 to 1 from its left edge, and 0 to 1 from its top.
pub type At = [f64; 2];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Note { at: At },
    /// `to` is its tip.
    Arrow { from: At, to: At },
    /// Two corners of what it goes around.
    Cloud { from: At, to: At },
    /// A line with two ends. Its text is the size that a person wrote: nothing here measures a drawing.
    Size { from: At, to: At },
    Stamp { at: At },
}

impl Shape {
    pub fn word(&self) -> &'static str {
        match self {
            Shape::Note { .. } => "note",
            Shape::Arrow { .. } => "arrow",
            Shape::Cloud { .. } => "cloud",
            Shape::Size { .. } => "size",
            Shape::Stamp { .. } => "stamp",
        }
    }
    /// Its places: one, or two.
    pub fn places(&self) -> Vec<At> {
        match *self {
            Shape::Note { at } | Shape::Stamp { at } => vec![at],
            Shape::Arrow { from, to } | Shape::Cloud { from, to } | Shape::Size { from, to } => vec![from, to],
        }
    }
    /// A millionth of a page is a thousandth of a millimetre on the largest sheet.
    fn rounded(mut self) -> Shape {
        let all = match &mut self {
            Shape::Note { at } | Shape::Stamp { at } => vec![at],
            Shape::Arrow { from, to } | Shape::Cloud { from, to } | Shape::Size { from, to } => vec![from, to],
        };
        all.into_iter().flatten().for_each(|v| *v = (*v * 1e6).round() / 1e6);
        self
    }
    fn check(&self) -> Result<(), String> {
        let p = self.places();
        if p.iter().flatten().any(|v| !(0. ..=1.).contains(v)) {
            return Err("its place is not on the page".into());
        }
        if p.len() == 2 && p[0] == p[1] {
            return Err(format!("the two ends of this {} are the same place", self.word()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Closed {
    pub by: String,
    pub date: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub id: String,
    /// The first page is 1. A picture has one page.
    pub page: u32,
    #[serde(flatten)]
    pub shape: Shape,
    pub text: String,
    pub by: String,
    pub date: String,
    /// Who said it is done, and when. An open one has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<Closed>,
    /// The SHA-256 of the drawing it was put on.
    pub on: String,
    /// What a newer program wrote here, kept as it is.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Mark {
    fn check(&self) -> Result<(), String> {
        self.shape.check()?;
        if self.page == 0 {
            return Err("the first page is 1".into());
        }
        if self.id.is_empty() || self.id.len() > 64 || !self.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err("its id has to be letters and digits".into());
        }
        if self.by.trim().is_empty() || self.done.as_ref().is_some_and(|d| d.by.trim().is_empty()) {
            return Err("it has to say who".into());
        }
        if self.text.trim().is_empty() && matches!(self.shape, Shape::Note { .. } | Shape::Size { .. } | Shape::Stamp { .. }) {
            return Err(format!("a {} has to say something", self.shape.word()));
        }
        if self.text.chars().count() > LONGEST || self.by.chars().count() > 200 {
            return Err("its text is too long".into());
        }
        for d in std::iter::once(&self.date).chain(self.done.as_ref().map(|d| &d.date)) {
            if !good_date(d) {
                return Err(format!("{d:?} is not a date such as 2026-12-14 or 2026-12-14T09:30:00Z"));
            }
        }
        if self.on.len() != 64 || !self.on.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err("it does not say which drawing it was put on".into());
        }
        Ok(())
    }
}

/// Whether a mark is where its writer put it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The drawing beside it is the one it was put on.
    Same,
    /// The drawing is another version now. The place may show something else.
    OtherVersion,
    /// There is no drawing beside the marks.
    NoDrawing,
}

impl Standing {
    pub fn words(self) -> &'static str {
        match self {
            Standing::Same => "this version",
            Standing::OtherVersion => "another version",
            Standing::NoDrawing => "no drawing",
        }
    }
}

/// A line that could not be read. It stays in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Damaged {
    /// Counted from 1, in the file as it was opened.
    pub line: usize,
    pub why: String,
    raw: Vec<u8>,
}

#[derive(Debug)]
pub enum Error {
    /// The drawing is not there, so a mark cannot be put on it.
    NoDrawing(PathBuf),
    /// The file beside the drawing is something else, or damaged from its first to its last line.
    NotMarks(PathBuf),
    /// Written by a newer program.
    Newer(u64),
    /// Somebody else saved these marks since they were opened. Open them again.
    ChangedMeanwhile(PathBuf),
    /// The drawing was replaced since these marks were opened.
    DrawingChangedMeanwhile(PathBuf),
    NoSuchMark(String),
    /// A mark that does not make sense, with the reason.
    Wrong(String),
    Io(PathBuf, io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::NoDrawing(p) => write!(f, "{} is not there, so nothing can be marked on it.", p.display()),
            Error::NotMarks(p) => write!(f, "{} has no marks that can be read. It is left as it is.", p.display()),
            Error::Newer(n) => write!(f, "These marks are in form {n}, from a newer program. This one reads form {FORM}."),
            Error::ChangedMeanwhile(p) => write!(f, "Somebody else saved {} in the meantime. Open it again, so that their marks are not lost.", p.display()),
            Error::DrawingChangedMeanwhile(p) => write!(f, "{} was replaced in the meantime. Open it again before you mark it.", p.display()),
            Error::NoSuchMark(id) => write!(f, "There is no mark {id}."),
            Error::Wrong(why) => write!(f, "This mark cannot be kept: {why}."),
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Serialize, Deserialize)]
struct Head {
    marks: u64,
    drawing: String,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// The marks of one drawing.
#[derive(Debug)]
pub struct Marks {
    drawing: PathBuf,
    /// The SHA-256 of the drawing when the marks were opened, or none when it was not there.
    pub version: Option<String>,
    pub marks: Vec<Mark>,
    pub damaged: Vec<Damaged>,
    head: Map<String, Value>,
    /// The file of marks as it was when it was read, to see whether somebody else wrote to it.
    seen: Option<String>,
}

/// Where the marks of a drawing are: its whole name with `.marks` behind it.
pub fn beside(drawing: &Path) -> PathBuf {
    let mut n = drawing.as_os_str().to_owned();
    n.push(".marks");
    n.into()
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_bytes(b: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b);
    hex(h)
}

fn hash_file(p: &Path) -> io::Result<Option<String>> {
    let mut f = match File::open(p) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let (mut h, mut part) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match f.read(&mut part)? {
            0 => return Ok(Some(hex(h))),
            n => h.update(&part[..n]),
        }
    }
}

fn read_marks(p: &Path) -> Result<Option<Vec<u8>>, Error> {
    let f = match File::open(p) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io(p.into(), e)),
    };
    let mut b = vec![];
    f.take(LARGEST + 1).read_to_end(&mut b).map_err(|e| Error::Io(p.into(), e))?;
    if b.len() as u64 > LARGEST { Err(Error::NotMarks(p.into())) } else { Ok(Some(b)) }
}

impl Marks {
    /// The marks beside a drawing. One without any has none yet, and nothing is written until `save`.
    pub fn open(drawing: &Path) -> Result<Marks, Error> {
        let version = hash_file(drawing).map_err(|e| Error::Io(drawing.into(), e))?;
        let file = beside(drawing);
        let bytes = read_marks(&file)?;
        let mut m = Marks { drawing: drawing.into(), version, marks: vec![], damaged: vec![], head: Map::new(), seen: bytes.as_deref().map(hash_bytes) };
        let Some(bytes) = bytes else { return Ok(m) };
        let mut head = false;
        for (i, raw) in bytes.split(|b| *b == b'\n').enumerate() {
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let raw = if i == 0 { raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw) } else { raw };
            if raw.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            if !head {
                if let Ok(h) = serde_json::from_slice::<Head>(raw) {
                    if h.marks > FORM {
                        return Err(Error::Newer(h.marks));
                    }
                    (head, m.head) = (true, h.rest);
                    continue;
                }
            }
            let read = read_mark(raw).and_then(|k| if m.marks.iter().any(|o| o.id == k.id) { Err(format!("there is a mark {} already", k.id)) } else { Ok(k) });
            match read {
                Ok(k) => m.marks.push(k),
                Err(why) => m.damaged.push(Damaged { line: i + 1, why, raw: raw.to_vec() }),
            }
        }
        if !head && m.marks.is_empty() && !m.damaged.is_empty() {
            return Err(Error::NotMarks(file));
        }
        if !head && !m.marks.is_empty() && m.damaged.is_empty() {
            m.damaged.push(Damaged { line: 1, why: "the first line, which names the drawing, is missing".into(), raw: vec![] });
        }
        Ok(m)
    }

    pub fn drawing(&self) -> &Path {
        &self.drawing
    }

    pub fn file(&self) -> PathBuf {
        beside(&self.drawing)
    }

    pub fn standing(&self, m: &Mark) -> Standing {
        match &self.version {
            None => Standing::NoDrawing,
            Some(v) if *v == m.on => Standing::Same,
            _ => Standing::OtherVersion,
        }
    }

    /// What a person has to know before the marks are trusted. Nothing when all is well.
    pub fn warnings(&self) -> Vec<String> {
        let name = self.drawing.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut w = vec![];
        let old = self.marks.iter().filter(|m| self.standing(m) == Standing::OtherVersion).count();
        if self.version.is_none() {
            w.push(format!("{name} is not there. These are its marks only."));
        } else if old > 0 {
            w.push(format!("{old} of {} marks were put on another version of {name}. Their places were not moved: look at each before you trust it.", self.marks.len()));
        }
        w.extend(self.damaged.iter().map(|d| format!("Line {} of the marks cannot be read: {}.{}", d.line, d.why, if d.raw.is_empty() { "" } else { " It is kept in the file." })));
        w
    }

    /// Puts a new mark on the drawing as it is now.
    pub fn add(&mut self, page: u32, shape: Shape, text: &str, by: &str, date: &str) -> Result<String, Error> {
        let on = self.version.clone().ok_or_else(|| Error::NoDrawing(self.drawing.clone()))?;
        let shape = shape.rounded();
        let base = format!("{on}{page}{shape:?}{text}\n{by}\n{date}");
        let id = (0..).map(|n| hash_bytes(format!("{base}{n}").as_bytes())[..8].to_string()).find(|id| self.marks.iter().all(|m| m.id != *id)).unwrap();
        let m = Mark { id: id.clone(), page, shape, text: text.into(), by: by.into(), date: date.into(), done: None, on, rest: Map::new() };
        m.check().map_err(Error::Wrong)?;
        self.marks.push(m);
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.id == id)
    }

    /// Changes one mark, or leaves it as it was when the change makes no sense.
    fn change(&mut self, id: &str, f: impl FnOnce(&mut Mark)) -> Result<(), Error> {
        let m = self.marks.iter_mut().find(|m| m.id == id).ok_or_else(|| Error::NoSuchMark(id.into()))?;
        let mut new = m.clone();
        f(&mut new);
        new.check().map_err(Error::Wrong)?;
        *m = new;
        Ok(())
    }

    pub fn done(&mut self, id: &str, by: &str, date: &str) -> Result<(), Error> {
        self.change(id, |m| m.done = Some(Closed { by: by.into(), date: date.into() }))
    }

    pub fn reopen(&mut self, id: &str) -> Result<(), Error> {
        self.change(id, |m| m.done = None)
    }

    pub fn write(&mut self, id: &str, text: &str) -> Result<(), Error> {
        self.change(id, |m| m.text = text.into())
    }

    /// A person looked at a mark on the drawing as it is now, and says that this is its place. The only way a mark is
    /// taken over to another version.
    pub fn place(&mut self, id: &str, page: u32, shape: Shape) -> Result<(), Error> {
        let on = self.version.clone().ok_or_else(|| Error::NoDrawing(self.drawing.clone()))?;
        self.change(id, |m| (m.page, m.shape, m.on) = (page, shape.rounded(), on))
    }

    pub fn remove(&mut self, id: &str) -> Result<Mark, Error> {
        let i = self.marks.iter().position(|m| m.id == id).ok_or_else(|| Error::NoSuchMark(id.into()))?;
        Ok(self.marks.remove(i))
    }

    /// Writes the file beside the drawing, whole or not at all. Refuses when somebody else wrote to it since it was
    /// opened, or when the drawing was replaced since then.
    pub fn save(&mut self) -> Result<(), Error> {
        let file = self.file();
        if read_marks(&file)?.as_deref().map(hash_bytes) != self.seen {
            return Err(Error::ChangedMeanwhile(file));
        }
        if hash_file(&self.drawing).map_err(|e| Error::Io(self.drawing.clone(), e))? != self.version {
            return Err(Error::DrawingChangedMeanwhile(self.drawing.clone()));
        }
        let name = self.drawing.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut b = serde_json::to_vec(&Head { marks: FORM, drawing: name, rest: self.head.clone() }).unwrap();
        b.push(b'\n');
        for m in &self.marks {
            serde_json::to_writer(&mut b, m).unwrap();
            b.push(b'\n');
        }
        for d in self.damaged.iter().filter(|d| !d.raw.is_empty()) {
            b.extend(&d.raw);
            b.push(b'\n');
        }
        let mut part = file.as_os_str().to_owned();
        part.push(format!(".{}.part", std::process::id()));
        let part = PathBuf::from(part);
        let io = |e| Error::Io(file.clone(), e);
        let wrote = OpenOptions::new().write(true).create_new(true).open(&part).and_then(|mut f| f.write_all(&b).and_then(|_| f.sync_all())).and_then(|_| fs::rename(&part, &file));
        if let Err(e) = wrote {
            let _ = fs::remove_file(&part);
            return Err(io(e));
        }
        self.seen = Some(hash_bytes(&b));
        Ok(())
    }
}

fn read_mark(raw: &[u8]) -> Result<Mark, String> {
    let mut m: Mark = serde_json::from_slice(raw).map_err(|e| why(&e))?;
    // The reader gives the fields of the shape to `rest` too.
    for k in ["kind", "at", "from", "to"] {
        m.rest.shift_remove(k);
    }
    m.check()?;
    Ok(m)
}

/// What a JSON reader found, without its line and column: every mark is one line.
fn why(e: &serde_json::Error) -> String {
    let t = e.to_string();
    if e.is_eof() { "it stops in the middle".into() } else { t.split(" at line ").next().unwrap_or(&t).to_string() }
}
