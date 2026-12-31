//! The page of a check sheet: what it is made of at the left, the boxes of the one that is picked, and beside them the
//! part, the verdicts and the formulas with their numbers. `statics::sheet` does the work, and the file is its text.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{AnyElement, Context, Div, Entity, FontWeight, Role, SharedString, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::drafts::{Draft, Work, is_unfiled, said as said_back, unfiled};
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::inputs::{Inputs, Look};
use quarter_kit::part::PartPage;
use quarter_kit::report::As;
use quarter_kit::{Kind, button, c, icon, icon_button, message, small_title};
use quarter_report::{Answer, Report, Verdict, Worst, sha256, sha256_file, today};
use quarter_shell::theme::Theme;
use quarter_solid::Form;
use statics::bearing_list::{Listed, Say};
use statics::sheet::{About, Check, ENDS, Judged, KINDS, STACK, KNOWN, MADE, Made, Now, ROLES, Sheet, allowance, bounds, fields, find, kind, listed_words, not_passed, points, room, said, with_end};
use statics::stack::Row;
use statics::steps::Steps;
use statics::sums::{Ask, Field, put_in};

use crate::state::{Page, Statics, moved_words, name_of, opens, shut};

pub struct Checked {
    folder: PathBuf,
    /// Where it is kept, once it is.
    file: Option<PathBuf>,
    /// The SHA-256 of the file when it was read or written last.
    disk: Option<String>,
    sheet: Sheet,
    /// Its text when it was opened or saved.
    saved: String,
    /// The text as the page began with it, when that is more than the file has: it says for which result a name was given, and the file
    /// does not. That is asked for before it goes, and a newer file is still read, as nothing was typed. See [`NAMES_BEFORE`].
    marked: Option<String>,
    /// Nothing while the part is read.
    now: Option<Now>,
    /// The file of the part as it was when it was read, and which reading of it counts: a slow one of an older file does not.
    part: Inputs,
    reading: u64,
    /// The .check file as it was when it was read or written: the sheet on the page rests on it.
    own: Inputs,
    /// Why the page has no answer: the .check file changed on disk and the sheet on the page is not of it.
    held: Option<Held>,
    /// The file of the part is being written: what is said of it until it is read again.
    part_moving: Option<String>,
    /// The file of the part when another program held it, so that it could not be opened. It is tried again at each look.
    part_shut: Option<PathBuf>,
    /// It was made here just now, so it takes the part as it is the first time that it is read. Not at a later reading, also when
    /// the first one failed: dimensions were typed since then, and nobody has said that they are of this file.
    new: bool,
    look: Option<Entity<PartPage>>,
    /// The part and its material, or one of the sums.
    at: Option<usize>,
    boxes: HashMap<String, Entity<Input>>,
    /// "Repeat the command to discard": the sheet as it was when that was said, and when. It holds only for that very
    /// text and for a short while, so a later command can never drop changes made since (audit H11).
    closing: Option<(String, std::time::Instant)>,
    steps: Steps,
    /// What the notice says of a calculation that was just removed. Its button brings it back.
    removed: Option<String>,
    /// The run before a change, with its name, to say what the change did.
    before: Option<(String, Sheet, Now)>,
    /// The sheet came back from an older file than the one on disk: the next save says so first.
    behind: bool,
    /// The worked example says what to try on it. Every other sheet has no such card.
    guided: Option<&'static [&'static str]>,
    /// The report that was saved last from this sheet, for a button that opens it after the notice is gone.
    reported: Option<PathBuf>,
}

/// What to do with the worked example, in order. The numbers are those of `samples/arm.check`: the arm bends 1.42 mm with a height
/// of 50 mm and 0.90 mm with 60 mm, against a limit of 1 mm (F·L³ / (3·E·I) by hand).
const GUIDE: &[&str] = &[
    "1. The arm of a small crane, made up. It bends more than its limit of 1 mm, so Deflection says FAIL.",
    "2. Under Inputs, change \"Height, in the bending direction\" from 50 mm to 60 mm. Deflection changes to PASS.",
    "3. Press Save report… at the lower left. Checks that nobody made stay \"Not checked\" in the report.",
];

/// What to do with the bracket of `samples/wall-bracket.check`, in order. By hand: M = 1500 N · 65 mm = 97.5 N·m, W = 60 · 8² / 6 =
/// 640 mm³, so σ = 152.3 MPa. 235 / 152.3 = 1.54 and 355 / 152.3 = 2.33.
const BRACKET_GUIDE: &[&str] = &[
    "1. A made-up bracket on a wall, read from a STEP file. The dimensions of its arm are filled in. The load and the material are not, so nothing is checked yet.",
    "2. Click \"1 Arm of the bracket\" at the left. Under Inputs, enter 1500 N as Total load.",
    "3. Click Part and material at the left, then Select a structural steel, then \"Steel S235, up to 16 mm thick\". The safety factor is 1.54 and the limit is 2: FAIL.",
    "4. Select \"Steel S355, up to 16 mm thick\" instead: 2.33, PASS.",
    "5. Press Save report… at the lower left, then Open the last report. It shows each formula with its values and its sources. What nobody checked, such as the screws in the wall, stays \"Not checked\".",
];

/// Where the parts of the examples are put, so that a sheet has a file to rest on.
fn examples_dir() -> Option<PathBuf> {
    // Tests run side by side, and none of them writes into the settings of the person.
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("statics-examples-{}-{:?}", std::process::id(), std::thread::current().id())));
    }
    Some(quarter_kit::settings::quarter_dir()?.join("Statics").join("examples"))
}

/// The file of an example part. One of that name that holds something else is the person's, and stays: the example gets a number.
fn example_part(dir: Option<PathBuf>, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = dir.ok_or("There is no folder for settings on this computer.")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "step"));
    for n in 1..100 {
        let file = dir.join(if n == 1 { name.to_string() } else { format!("{stem} {n}.{ending}") });
        match std::fs::read(&file) {
            Ok(b) if b == bytes => return Ok(file),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return std::fs::write(&file, bytes).map(|()| file.clone()).map_err(|e| format!("{}: {e}", file.display())),
            _ => {}
        }
    }
    Err(format!("{} is full of other files with this name.", dir.display()))
}

/// What the pressed faces measure, in mm: the distance between two of them first, then each round one.
fn measured(view: &quarter_kit::solid::SolidView) -> Vec<(String, f64)> {
    let mut out = vec![];
    // Two faces in one plane are 0 apart, and that is no dimension.
    if let Some((far, what)) = view.apart().and_then(|b| b.apart).filter(|a| a.0 >= 0.0005) {
        out.push((format!("Between {what}"), far));
    }
    for p in &view.picked {
        match p.surface.form {
            Form::Round { across, long, hole, all: true, .. } => {
                out.push(((if hole { "Hole, diameter" } else { "Cylinder, diameter" }).to_string(), across));
                out.push(((if hole { "Hole, length" } else { "Cylinder, length" }).to_string(), long));
            }
            Form::Round { across, .. } => out.push(("Radius".to_string(), across / 2.)),
            _ => {}
        }
    }
    out
}

/// A measured length as it goes into a box, to a thousandth of a millimeter.
fn in_mm(v: f64) -> String {
    let s = format!("{v:.3}");
    format!("{} mm", s.trim_end_matches('0').trim_end_matches('.'))
}

/// The readings of a part, for every sheet that the window has had.
static READINGS: AtomicU64 = AtomicU64::new(0);

/// Where a sheet is kept: its own file, else beside its part. A sheet with neither has no file yet.
fn sheet_place(file: Option<&Path>, sheet: &Sheet, folder: &Path) -> PathBuf {
    file.map(Path::to_path_buf).or_else(|| sheet.part.as_ref().map(|p| folder.join(format!("{}.{ENDS}", p.file)))).unwrap_or_else(|| unfiled("sheet"))
}

/// Whether "repeat the command to discard" still holds: the same text, said less than 20 seconds ago.
fn armed(closing: &Option<(String, std::time::Instant)>, now_text: &str, now: std::time::Instant) -> bool {
    closing.as_ref().is_some_and(|(text, at)| text == now_text && now.duration_since(*at) < std::time::Duration::from_secs(20))
}

/// Why the sheet on the page gives no answer.
#[derive(Debug, PartialEq)]
struct Held {
    /// What happened to the file.
    changed: String,
    why: Why,
}

#[derive(Debug, PartialEq)]
enum Why {
    /// The file is still being written.
    Moving,
    /// It is another file now, and what was typed here is not saved, so it is not read over that.
    Unsaved,
    /// It is gone, or what it holds now cannot be read.
    Unread(String),
    /// It is there and could not be opened, as while Excel or a sync program holds it. It is tried again at each look.
    Shut(String),
}

/// Said when the file changed under a sheet that has changes of its own.
const UNSAVED: &str = "Your changes here are not saved, so nothing was read over them. Press Save sheet to keep them, or open the sheet's file again to discard them.";

impl Held {
    fn words(&self) -> String {
        match &self.why {
            Why::Moving => self.changed.clone(),
            Why::Unsaved => format!("{} {UNSAVED}", self.changed),
            Why::Unread(why) | Why::Shut(why) => format!("{} {why}", self.changed).trim_end().to_string(),
        }
    }
}

/// What the page does about its .check file after a look at it.
#[derive(Debug, PartialEq)]
enum OwnFile {
    /// Nothing happens, and nothing is drawn again.
    Leave,
    /// The answer goes, and nothing is read yet.
    Hold(String),
    /// The file is read again.
    Read(String),
}

fn own_file(look: &Look, held: Option<&Held>, dirty: bool) -> OwnFile {
    let before = held.map(|h| h.changed.as_str());
    match look {
        Look::Moving(m) => OwnFile::Hold(moved_words(m, before)),
        Look::Settled(m) => OwnFile::Read(moved_words(m, before)),
        Look::Same => match held {
            // Nothing about the file changes when the other program lets it go, so it is tried.
            Some(Held { changed, why: Why::Shut(_) }) => OwnFile::Read(changed.clone()),
            // What was typed is gone, by Undo, so the file can be read now.
            Some(Held { changed, why: Why::Unsaved }) if !dirty => OwnFile::Read(changed.clone()),
            _ => OwnFile::Leave,
        },
    }
}

/// What the .check file holds now, for a page that is of the file with the SHA-256 `known`.
#[derive(Debug)]
enum Fresh {
    /// The file that the page is of: the answer on the page is of it.
    AsBefore,
    /// Another one, and the page has changes of its own.
    Unsaved,
    /// With what to say of it, or nothing when it is simply gone.
    Unread(String),
    /// It could not be opened, so nobody knows whether it is another one.
    Shut(String),
    /// The sheet as it is now, with the SHA-256 of its file.
    New(Box<Sheet>, String),
}

fn fresh_file(read: std::io::Result<Vec<u8>>, known: Option<&str>, dirty: bool) -> Fresh {
    let not = |why: String| Fresh::Unread(format!("It could not be read. {}.", why.trim_end_matches('.')));
    match read {
        Err(e) if shut(&e) => Fresh::Shut(format!("It could not be opened. {}. Statics tries again by itself.", e.to_string().trim_end_matches('.'))),
        Err(_) if dirty => Fresh::Unsaved,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Fresh::Unread(String::new()),
        Err(e) => not(e.to_string()),
        Ok(b) => {
            let now = sha256(&b);
            if known == Some(now.as_str()) {
                Fresh::AsBefore
            } else if dirty {
                Fresh::Unsaved
            } else {
                match Sheet::read(&b) {
                    Ok(sheet) => Fresh::New(Box::new(sheet), now),
                    Err(e) => not(e),
                }
            }
        }
    }
}

/// The roles whose name says that the sheet was checked or approved, although it changed since: such a name stands there with the
/// date that it had at the last save, and something else than the record is different. Each name counts by itself, so a new date
/// beside one of them says nothing for the other.
fn names_left(was: &Sheet, now: &Sheet) -> Vec<&'static str> {
    let signed = |s: &Sheet| [(s.by.clone(), s.dates[1].clone()), (s.approved.clone(), s.dates[2].clone())];
    let rest = |s: &Sheet| {
        let mut s = s.clone();
        for t in [&mut s.title, &mut s.company, &mut s.prepared, &mut s.by, &mut s.approved] {
            t.clear();
        }
        s.dates = Default::default();
        s.to_text()
    };
    let left: Vec<&'static str> = ROLES[1..].iter().copied().zip(signed(was)).zip(signed(now)).filter(|((_, a), b)| !b.0.trim().is_empty() && a == b).map(|((role, _), _)| role).collect();
    if left.is_empty() || rest(was) == rest(now) { vec![] } else { left }
}

/// Why a report is not written: a file that it is made of is another one now. A dialog can stand open for a long time, and the
/// report was made before it. Each file has the SHA-256 that the report has of it, or none when it could not be read, and then
/// `seen` tells whether it moved.
fn moved_since(files: &[(PathBuf, Option<String>)], mut seen: Inputs) -> Option<String> {
    let moved = match seen.look_now() { Look::Same => vec![], Look::Moving(m) | Look::Settled(m) => m };
    let (mut changed, mut unread) = (vec![], vec![]);
    for (path, sum) in files {
        match sum {
            Some(sum) => match sha256_file(path) {
                Ok(is) if is == *sum => {}
                Ok(_) => changed.push(name_of(path)),
                Err(_) => unread.push(name_of(path)),
            },
            None if moved.iter().any(|m| m.0 == *path) => changed.push(name_of(path)),
            None => {}
        }
    }
    let said: Vec<String> = [(changed, "changed on disk since this result"), (unread, "could not be read again")].into_iter().filter(|s| !s.0.is_empty()).map(|(names, what)| format!("{} {what}", names.join(", "))).collect();
    (!said.is_empty()).then(|| format!("{}. Look at the result now, then ask for the report again", said.join(". ")))
}

/// The part of the sheet as it is now, and its file when that could not be opened. Looked at before and after the reading: another
/// program may take it or let it go in between.
fn find_part(sheet: &Sheet, folder: &Path) -> (Now, Option<PathBuf>) {
    let file = sheet.part_file(folder);
    let is_shut = || file.as_ref().is_some_and(|f| f.is_file() && std::fs::File::open(f).is_err_and(|e| shut(&e)));
    let before = is_shut();
    let now = find(sheet, folder);
    let again = matches!(now, Now::Not(_)) && (before || is_shut());
    (now, file.filter(|_| again))
}

impl Checked {
    /// Why the page has no answer, when a file under the sheet changed on disk and the sheet is not of it yet.
    fn held(&self) -> Option<String> {
        self.held.as_ref().map(Held::words).or_else(|| self.part_moving.clone())
    }

    /// What each calculation comes to. While the answer is held back, each one is Not checked and has no number. On a part that is
    /// gone, changed or still being read, none passes: the headline says Not checked then, and a card must not say more.
    fn judged(&self) -> Vec<Judged> {
        let held = self.held();
        let open = match (&self.now, &self.sheet.part) {
            (Some(now), _) => self.sheet.unconfirmed(now),
            (None, Some(_)) => Some("The part is still being read.".to_string()),
            (None, None) => None,
        };
        (0..self.sheet.checks.len()).map(|n| {
            let mut j = self.sheet.judge(n);
            if let Some(why) = &held {
                j.verdicts = vec![Verdict { place: vec![self.sheet.label(n)], what: "Result".into(), value: None, found: String::new(), least: None, most: None, unit: String::new(), answer: Answer::NotChecked(why.clone()) }];
                j.outs.clear();
                j.elsewhere.clear();
            } else if let Some(why) = &open {
                not_passed(&mut j.verdicts, why);
            }
            j
        }).collect()
    }

    fn dirty(&self) -> bool {
        self.sheet.to_text() != self.saved
    }

    /// The text that the page began with.
    fn begun(&self) -> &str {
        self.marked.as_deref().unwrap_or(&self.saved)
    }

    /// Whether the person changed something. A sheet can have more than its file without that: see `marked`.
    fn typed(&self) -> bool {
        self.sheet.to_text() != self.begun()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty()
    }

    /// "I checked: the dimensions are still correct": the sheet is of the part as it is now, and keeps its sizes.
    fn confirm(&mut self) {
        let Some(Now::Changed(seen)) = self.now.clone() else { return };
        let Some(p) = &mut self.sheet.part else { return };
        p.sha256 = seen.sha256.clone();
        // A part whose sizes are not read here leaves none: those of the old file would say nothing of this one.
        self.sheet.measures = seen.measures.clone();
        self.now = Some(Now::Same(seen));
    }

    /// Whether there is a result on the page that a person can check or approve: its files are read and are the ones it is of.
    fn may_sign(&self) -> bool {
        self.held().is_none() && match &self.now { Some(now) => !matches!(now, Now::Changed(_) | Now::Not(_)), None => self.sheet.part.is_none() }
    }

    fn place(&self) -> PathBuf {
        sheet_place(self.file.as_deref(), &self.sheet, &self.folder)
    }

    /// The sheet when it is not saved.
    pub fn work(&self) -> Option<Work> {
        self.dirty().then(|| Work { file: self.place(), text: self.sheet.to_text(), was: self.saved.clone() })
    }

    pub fn inputs(&self) -> impl Iterator<Item = &Entity<Input>> {
        self.boxes.values()
    }

    pub fn removed(&self) -> Option<&str> {
        self.removed.as_deref()
    }

    pub fn look(&self) -> Option<&Entity<PartPage>> {
        self.look.as_ref()
    }
}

/// Where the text of a box goes in the sheet.
fn place<'a>(s: &'a mut Sheet, key: &str) -> Option<&'a mut String> {
    if let Some(k) = key.strip_prefix("made ") {
        return Some((MADE.iter().find(|m| m.0 == k)?.2)(&mut s.made));
    }
    let Some((n, rest)) = key.split_once(' ').and_then(|(n, r)| Some((n.parse::<usize>().ok()?, r))) else {
        return match key { "title" => Some(&mut s.title), "company" => Some(&mut s.company), "by" => Some(&mut s.by), "prepared" => Some(&mut s.prepared), "approved" => Some(&mut s.approved), "date prepared" => Some(&mut s.dates[0]), "date checked" => Some(&mut s.dates[1]), "date approved" => Some(&mut s.dates[2]), _ => None };
    };
    let c = s.checks.get_mut(n)?;
    match rest {
        "name" => Some(&mut c.name),
        "why" => Some(&mut c.why),
        "gap" if c.is_stack() => Some(c.given.entry("gap").or_default()),
        "cold" if c.is_stack() => Some(c.given.entry("cold").or_default()),
        "hot" if c.is_stack() => Some(c.given.entry("hot").or_default()),
        r if c.is_stack() => {
            if let Some(id) = r.strip_prefix("limit ") {
                return Some(c.limits.entry(["least", "most"].into_iter().find(|i| *i == id)?).or_default());
            }
            let (i, field) = r.strip_prefix("row ")?.split_once(' ')?;
            let row = c.chain.get_mut(i.parse::<usize>().ok()?)?;
            match field { "name" => Some(&mut row.name), "nominal" => Some(&mut row.nominal), "plus" => Some(&mut row.plus), "minus" => Some(&mut row.minus), "dir" => Some(&mut row.dir), "grows" => Some(&mut row.grows), "at" => Some(&mut row.at), _ => None }
        }
        r => {
            if let Some(id) = r.strip_prefix("limit ") {
                return Some(c.limits.entry(bounds(c.kind).iter().find(|b| b.id == id)?.id).or_default());
            }
            if let Some(id) = r.strip_prefix("seen ") {
                return Some(c.seen.entry(points(c.kind).find(|p| p.0 == id)?.0).or_default());
            }
            if let Some(id) = r.strip_prefix("na ") {
                return Some(c.waived.entry(points(c.kind).find(|p| p.0 == id)?.0).or_default());
            }
            let f = c.sum().fields.iter().find(|f| f.id == r)?;
            Some(c.given.entry(f.id).or_default())
        }
    }
}

/// Puts what was typed into a box into the sheet. After any change but those of the record, a name of who checked or approved that
/// stood there is of the result before it.
fn put_text(s: &mut Sheet, key: &str, text: String) {
    let role = match key { "by" | "date checked" => Some(0), "approved" | "date approved" => Some(1), _ => None };
    if let Some(n) = role {
        return s.role_typed(n, key.starts_with("date"), text);
    }
    let before = s.unmarked().then(|| s.result_mark());
    let Some(p) = place(s, key) else { return };
    *p = text;
    if let Some(b) = before {
        s.names_were_for(&b);
    }
}

/// Said when another program changed a sheet under a name that does not say what it was given for. The page knows it, the file not.
const NAMES_BEFORE: &str = "A name under Checked by or Approved by is for the result before that, and the file does not say so. Press Save sheet to keep that in the file.";

/// Whether a sheet was kept only for what the page had added to its names: without that it is what its file held then, and nobody typed
/// anything. See [`Checked::marked`]. The file can have had the word for one of the two names itself. The page adds only that a name is
/// for an earlier result. A word that it is for the result of the sheet itself can be the person's, such as from "Approve again", so it
/// comes back over the file that it was given for. It can also be left from a value that was typed and set back. So a newer file is shown
/// either way: no value of the kept sheet is the person's, and [`Sheet::follows`] takes the word along.
fn only_marked(found: &Draft, kept: &Sheet) -> bool {
    let is = kept.result_mark();
    [[0_usize, 0], [1, 1], [0, 1]].iter().any(|which| {
        if !found.moved_on && which.iter().any(|n| kept.marks[*n] == is) {
            return false;
        }
        let mut s = kept.clone();
        for n in which {
            s.marks[*n].clear();
        }
        found.made_from(&s.to_text())
    })
}

/// The report of a sheet, from the part as it is on disk now. It may have been exported anew since the sheet was opened, and a
/// report attests its hash (audit M8).
fn fresh_report(sheet: &Sheet, folder: &Path, file: Option<(&str, &str)>) -> Report {
    let now = find(sheet, folder);
    sheet.report(&now, file)
}

impl Statics {
    /// The sheet of a part: the one that lies beside it, or a new one.
    pub fn check_part(&mut self, part: &Path, cx: &mut Context<Self>) {
        // The sheet of this part is open with changes: it is shown, not left for the one on disk or for a new one.
        let here = part.parent().unwrap_or(Path::new(""));
        if self.check.as_ref().is_some_and(|k| k.dirty() && k.folder == here && k.sheet.part.as_ref().is_some_and(|p| p.file == name_of(part))) {
            self.page = Page::Check;
            self.check_wake(cx);
            return cx.notify();
        }
        let file = part.with_file_name(format!("{}.{ENDS}", name_of(part)));
        if file.is_file() {
            return self.open_check(&file, cx);
        }
        if !self.check_may_leave(cx) {
            return;
        }
        let sheet = Sheet { title: format!("Check of {}", part.file_stem().unwrap_or_default().to_string_lossy()), part: Some(About { file: name_of(part), sha256: String::new() }), ..Sheet::default() };
        self.show_check(sheet, part.parent().unwrap_or(Path::new("")).into(), None, None, cx);
    }

    /// The sheet for a part that has a name and no file, such as the bracket of the examples.
    pub fn check_named(&mut self, name: &str, cx: &mut Context<Self>) {
        // The examples that are parts of their own get a file, so that the sheet has a part to measure and to name.
        let bytes = match name { "bracket.step" => Some(statics::sample::BRACKET), "stands.step" => Some(statics::sample::STANDS), _ => None };
        if let Some(Ok(file)) = bytes.map(|b| example_part(examples_dir(), name, b)) {
            return self.check_part(&file, cx);
        }
        if !self.check_may_leave(cx) {
            return;
        }
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
        let stem = Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // There is no file to read: such an example is held by its name. The sheet does not point at a part that cannot be found.
        let sheet = Sheet { title: format!("Check of {stem}"), ..Sheet::default() };
        self.show_check(sheet, home, None, None, cx);
    }

    /// A sheet without a part: a bolted joint, a bearing.
    pub fn new_check(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
        self.show_check(Sheet { title: "Calculation sheet".into(), ..Sheet::default() }, home, None, None, cx);
    }

    /// The calculation that is on the page of sums, with its inputs, on the sheet that is open or on a new one. The material and the
    /// limits are not taken along: a sheet asks for their source, and that is the person's to enter.
    pub fn sum_to_sheet(&mut self, cx: &mut Context<Self>) {
        let sum = &statics::sums::SUMS[self.sum];
        if kind(sum.id).is_none() {
            return;
        }
        let mut ch = Check::new(sum.id);
        {
            let given = |id: &str| self.given(id, cx);
            // The boxes of a material that was typed on the page of sums stay there: a sheet has its own.
            let of_material = |f: &Field| f.when.is_some_and(|w| sum.fields.iter().any(|m| m.id == w.0 && matches!(m.ask, Ask::Material)));
            for f in fields(sum, &given).filter(|f| !of_material(f)) {
                ch.given.insert(f.id, given(f.id));
            }
        }
        if self.check.is_none() {
            self.new_check(cx);
        }
        self.check_change(cx, |k| {
            k.sheet.checks.push(ch);
            k.at = Some(k.sheet.checks.len() - 1);
        });
        self.page = Page::Check;
        self.say("Added to the sheet with its inputs. Next: enter your limits here, and the material and its source under Part and material.", false, cx);
    }

    /// The sheet with a tolerance stack, made up by us.
    pub fn sample_stack(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::STACK.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a stressed point, made up by us.
    pub fn sample_stress(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::STRESS.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with two fillet welds, made up by us.
    pub fn sample_weld(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::WELD.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a gear hub pressed onto a shaft, made up by us.
    pub fn sample_press(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::PRESS.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a steel screw in a tapped hole of aluminum, made up by us.
    pub fn sample_tap(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::TAP.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a wall of three layers, made up by us.
    pub fn sample_wall(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::WALL.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with the return spring of a latch, made up by us.
    pub fn sample_spring(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::SPRING.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a made-up bearing under a radial and an axial load.
    pub fn sample_bearing(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::BEARING.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The sheet with a shaft in a housing, warm and cold, made up by us.
    pub fn sample_gap(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::GAP.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// The worked example: a crane arm and its bolts, made up by us, with a card that says what to try.
    pub fn sample_check(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(statics::sample::SHEET.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
            if let Some(k) = &mut self.check {
                k.guided = Some(GUIDE);
            }
        }
    }

    /// The job of the app on a part that comes with it: a bracket from a STEP file, with its load and its material still to be set.
    pub fn sample_bracket(&mut self, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        let file = match example_part(examples_dir(), "wall-bracket.step", statics::sample::WALL_BRACKET) {
            Ok(f) => f,
            Err(e) => return self.say(format!("The example could not be written. {e}"), false, cx),
        };
        if let Ok(s) = Sheet::read(statics::sample::WALL_BRACKET_SHEET.as_bytes()) {
            let sheet = Sheet { part: Some(About { file: name_of(&file), sha256: String::new() }), ..s };
            self.show_check(sheet, file.parent().unwrap_or(Path::new("")).into(), None, None, cx);
            if let Some(k) = &mut self.check {
                k.guided = Some(BRACKET_GUIDE);
            }
        }
    }

    /// A calculation at the end of the sheet, and its page.
    fn check_add(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.check_change(cx, |k| {
            k.sheet.checks.push(Check::new(id));
            k.at = Some(k.sheet.checks.len() - 1);
        });
    }

    /// A measured length goes into a box, as if it was typed there.
    fn check_put(&mut self, n: usize, id: &'static str, text: String, cx: &mut Context<Self>) {
        self.check_change(cx, |k| if let Some(ch) = k.sheet.checks.get_mut(n) { ch.given.insert(id, text); });
    }

    pub fn open_check(&mut self, file: &Path, cx: &mut Context<Self>) {
        // The open sheet once more, with nothing typed: what the page knows of its names is taken along below, so nothing is lost.
        let again = self.check.as_ref().is_some_and(|k| k.file.as_deref() == Some(file) && !k.typed());
        if !again && !self.check_may_leave(cx) {
            return;
        }
        // Looked at before it is read: a change in between is then seen as one.
        let own = Inputs::of([file]);
        match std::fs::read(file).map_err(|e| e.to_string()).and_then(|b| Ok((Sheet::read(&b)?, b))) {
            Ok((mut s, b)) => {
                self.remember(file);
                // The sheet that is open now, opened once more after another program changed it.
                let was = self.check.as_ref().filter(|k| k.file.as_deref() == Some(file)).and_then(|k| Sheet::read(k.begun().as_bytes()).ok());
                let in_file = s.to_text();
                let before = was.is_some_and(|was| s.follows(&was));
                let marked = before.then(|| s.to_text());
                // What was kept of the page is of the file as it was, and would come back over the one that is there now.
                if again && self.drafts.holds(file) {
                    self.drafts.done(file);
                }
                self.show_check(s, file.parent().unwrap_or(Path::new("")).into(), Some(file.into()), Some(sha256(&b)), cx);
                if let Some(k) = &mut self.check {
                    k.own = own;
                    if marked.is_some() {
                        // With what a kept sheet added to the names.
                        (k.saved, k.marked) = (in_file, k.marked.take().or(marked));
                    }
                }
                if before {
                    self.say(NAMES_BEFORE, false, cx);
                }
            }
            Err(e) => self.say(format!("Could not open {}. {e}", name_of(file)), false, cx),
        }
    }

    /// One of the examples that come with the app.
    pub fn sample_sheet(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.check_may_leave(cx) {
            return;
        }
        if let Ok(s) = Sheet::read(text.as_bytes()) {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
            self.show_check(s, home, None, None, cx);
        }
    }

    /// Holds the open sheet against an earlier one from a file.
    pub fn check_against(&mut self, file: &Path, cx: &mut Context<Self>) {
        let read = std::fs::read(file).map_err(|e| e.to_string()).and_then(|b| Sheet::read(&b));
        match (read, &mut self.check) {
            (Ok(s), Some(k)) => {
                let now = find(&s, file.parent().unwrap_or(Path::new("")));
                (k.before, k.at) = (Some((name_of(file), s, now)), None);
            }
            (Err(e), _) => return self.say(format!("Could not open {}. {e}", name_of(file)), false, cx),
            _ => return,
        }
        // The page goes to Part and material, whose boxes may not be made yet.
        self.check_boxes(cx);
    }

    /// Keeps the sheet as it is now, so that the next change is held against it.
    pub fn check_mark(&mut self, cx: &mut Context<Self>) {
        if let Some(k) = &mut self.check {
            (k.before, k.at) = (Some(("this sheet as it was".into(), k.sheet.clone(), k.now.clone().unwrap_or(Now::None))), None);
        }
        self.check_boxes(cx);
    }

    /// What was changed since the earlier run, and what that did to each verdict.
    fn check_again(&self, k: &Checked) -> Option<Div> {
        let t = &self.theme;
        let (name, old, was) = k.before.as_ref()?;
        // While the part is read there is no result of this run to compare.
        if k.now.is_none() && k.sheet.part.is_some() {
            return None;
        }
        let r = statics::again::compare(old, was, &k.sheet, k.now.as_ref().unwrap_or(&Now::None));
        Some(div().flex().flex_col().gap_1().p_3().rounded(px(16.)).bg(c(t.changed_bg))
            .child(small_title(t, "Compared with the earlier run"))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(name.clone()))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(r.headline()))
            .children(r.changed.iter().cloned().chain(r.lines()).map(|l| div().text_size(px(quarter_kit::scale::LABEL)).child(l))))
    }

    /// The new sheet of last time that was never saved. False when there is none. One that cannot be read is told in `lost`.
    pub(crate) fn bring_back_new_sheet(&mut self, lost: &mut Vec<String>, cx: &mut Context<Self>) -> bool {
        let Some(found) = self.drafts.find(&unfiled("sheet"), "") else { return false };
        let Ok(sheet) = Sheet::read(found.text.as_bytes()) else {
            lost.push(self.draft_unread(&unfiled("sheet"), "the new sheet"));
            return false;
        };
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
        self.show_check(sheet, home, None, None, cx);
        if let Some(k) = &mut self.check {
            // No file holds any of it.
            k.saved = String::new();
        }
        true
    }

    fn show_check(&mut self, sheet: Sheet, folder: PathBuf, file: Option<PathBuf>, disk: Option<String>, cx: &mut Context<Self>) {
        // What was typed into this sheet last time and not saved stands in it again.
        let saved = sheet.to_text();
        let at_file = sheet_place(file.as_deref(), &sheet, &folder);
        let (mut sheet, mut back, mut unread, mut names, mut marked) = (sheet, None, None, false, None);
        if !is_unfiled(&at_file)
            && let Some(found) = self.drafts.find(&at_file, &saved)
        {
            match Sheet::read(found.text.as_bytes()) {
                // The sheet of the file is shown, also when it is another one by now, and the names are held against the kept one.
                Ok(kept) if file.is_some() && only_marked(&found, &kept) => {
                    names = sheet.follows(&kept);
                    marked = names.then(|| sheet.to_text());
                }
                Ok(mut typed) => {
                    // An older Statics kept what was typed without a word on the names that stood there before it.
                    names = typed.follows(&sheet);
                    sheet = typed;
                    // A sheet that is in no file yet has no older one to lose.
                    back = Some((name_of(&at_file), found.moved_on && file.is_some()));
                }
                Err(_) => unread = Some(self.draft_unread(&at_file, &name_of(&at_file))),
            }
        }
        // A calculation that failed is what opens, and not the first one that passed.
        let at = sheet.opens_at();
        let behind = back.as_ref().is_some_and(|b| b.1);
        // One that comes back with what was typed is not new: it may be of a part that was never read.
        let new = file.is_none() && back.is_none();
        self.check = Some(Checked { folder, file, disk, saved, marked, sheet, now: None, part: Inputs::default(), reading: 0, own: Inputs::default(), held: None, part_moving: None, part_shut: None, new, look: None, at, boxes: HashMap::new(), closing: None, steps: Steps::default(), removed: None, before: None, behind, guided: None, reported: None });
        (self.page, self.notice, self.open_choice) = (Page::Check, None, None);
        if let Some((name, moved_on)) = back {
            let (told, good) = said_back(&name, moved_on);
            if names {
                self.say(format!("{told} {NAMES_BEFORE}"), false, cx);
            } else {
                self.say(told, good, cx);
            }
        } else if names {
            self.say(NAMES_BEFORE, false, cx);
        }
        if let Some(told) = unread {
            self.say(told, false, cx);
        }
        self.check_boxes(cx);
        self.check_read(cx);
    }

    /// The part beside the sheet, to look at and to measure.
    fn check_look(theme: Theme, cx: &mut Context<Self>) -> Entity<PartPage> {
        let page = cx.new(|cx| {
            let mut p = PartPage::new(theme, "statics", cx);
            p.bare = true;
            p
        });
        // The hint has done its work once a face was pressed, and it stands in front of the part.
        let view = page.read(cx).view.clone();
        cx.subscribe(&view, |_, view, e, cx| if matches!(e, quarter_kit::solid::SolidEvent::Picked) {
            view.update(cx, |v, cx| {
                v.hint = "".into();
                cx.notify();
            });
            // What was measured is offered beside the boxes.
            cx.notify();
        })
        .detach();
        page
    }

    /// The window came back, or the page did, or something is about to be written from the sheet: its files are looked at.
    pub fn check_wake(&mut self, cx: &mut Context<Self>) {
        self.check_files(true, cx);
    }

    /// Looks at the sheet's file and at its part. One that changed takes the answer off the page at once and is read again, so
    /// that the page never says PASS for a file that is another one now. `now` does not wait for one that is still being written.
    pub fn check_files(&mut self, now: bool, cx: &mut Context<Self>) {
        let Some(k) = &mut self.check else { return };
        let look = |i: &mut Inputs| if now { i.look_now() } else { i.look() };
        let (part, own) = (look(&mut k.part), look(&mut k.own));
        let step = own_file(&own, k.held.as_ref(), k.typed());
        // Another program held the part. The file is as it was, and is open to us now.
        let part_free = k.part_shut.as_deref().is_some_and(opens);
        match part {
            Look::Same if part_free => self.check_read(cx),
            Look::Same => {}
            Look::Moving(m) => {
                k.part_moving = Some(moved_words(&m, k.part_moving.as_deref()));
                cx.notify();
            }
            Look::Settled(_) => self.check_read(cx),
        }
        match step {
            OwnFile::Leave => {}
            OwnFile::Hold(changed) => {
                if let Some(k) = &mut self.check {
                    k.held = Some(Held { changed, why: Why::Moving });
                    cx.notify();
                }
            }
            OwnFile::Read(changed) => self.check_reread(changed, cx),
        }
    }

    /// The sheet's file is read again, after it changed. What was typed and not saved is never read over.
    fn check_reread(&mut self, changed: String, cx: &mut Context<Self>) {
        let Some(k) = &mut self.check else { return };
        let Some(file) = k.file.clone() else { return };
        k.own = Inputs::of([&file]);
        let why = match fresh_file(std::fs::read(&file), k.disk.as_deref(), k.typed()) {
            Fresh::AsBefore => {
                let told = k.held.take().map(|h| h.words());
                // What was said of the file is over.
                if told.is_some() && self.notice.as_ref().map(|n| &n.0) == told.as_ref() {
                    self.notice = None;
                }
                return cx.notify();
            }
            Fresh::New(sheet, disk) => return self.check_take(*sheet, disk, changed, cx),
            Fresh::Unsaved => Why::Unsaved,
            Fresh::Unread(why) => Why::Unread(why),
            Fresh::Shut(why) => Why::Shut(why),
        };
        let held = Held { changed, why };
        // Tried again, and still held by the other program: that was said, and the person may have closed it.
        if matches!(held.why, Why::Shut(_)) && k.held.as_ref() == Some(&held) {
            return;
        }
        let words = held.words();
        k.held = Some(held);
        self.say(words, false, cx);
    }

    /// The sheet as its file has it now, in place of the one on the page, which had nothing of its own.
    fn check_take(&mut self, mut sheet: Sheet, disk: String, changed: String, cx: &mut Context<Self>) {
        let Some(k) = &mut self.check else { return };
        let saved = sheet.to_text();
        let before = sheet.follows(&k.sheet);
        // The person stays where they were, when the sheet still has it.
        let at = k.at.and_then(|n| if n < sheet.checks.len() { Some(n) } else { sheet.opens_at() });
        // What the page adds to the names is not in the file, so it is not saved yet.
        k.marked = before.then(|| sheet.to_text());
        (k.saved, k.disk, k.sheet, k.at) = (saved, Some(disk), sheet, at);
        (k.held, k.closing, k.removed, k.behind, k.new) = (None, None, None, false, false);
        k.steps = Steps::default();
        k.boxes.clear();
        self.open_choice = None;
        self.check_boxes(cx);
        self.check_read(cx);
        let names = if before { format!(" {NAMES_BEFORE}") } else { String::new() };
        self.say(format!("{changed} It was read again.{names}"), !before, cx);
    }

    /// Reads the part of the sheet, away from the window. Until that is done the page says so and gives no result.
    fn check_read(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let Some(k) = &mut self.check else { return };
        let (asked, dir) = (k.sheet.clone(), k.folder.clone());
        let reading = READINGS.fetch_add(1, Ordering::Relaxed) + 1;
        (k.now, k.reading, k.part_moving, k.part_shut) = (None, reading, None, None);
        // Looked at before it is read: a change in between is then seen as one.
        k.part = asked.part.as_ref().map(|p| Inputs::of([dir.join(&p.file)])).unwrap_or_default();
        let old = k.look.take();
        k.look = asked.part.as_ref().map(|p| p.file.clone()).filter(|f| quarter_solid::reads(f) && dir.join(f).is_file()).map(|f| {
            let path = dir.join(&f);
            let page = old.unwrap_or_else(|| Self::check_look(theme, cx));
            page.update(cx, |p, cx| p.load(f, move || quarter_kit::disk::read_whole(&path, quarter_kit::disk::LARGEST_PART).map(|b| (b, None)), cx));
            page
        });
        let read = cx.background_executor().spawn(async move { find_part(&asked, &dir) });
        cx.spawn(async move |this, cx| {
            let (now, part_shut) = read.await;
            this.update(cx, |s, cx| {
                // Another sheet may have been opened since, or the part exported once more.
                let Some(k) = s.check.as_mut().filter(|k| k.reading == reading) else { return };
                k.part_shut = part_shut;
                let (clean, new) = (!k.dirty(), std::mem::take(&mut k.new));
                // Held against the sheet as it is now: an undo may have come in between.
                k.now = Some(match now.again(&k.sheet) {
                    // A new sheet takes the part as it is.
                    Now::Changed(seen) if new && k.sheet.part.as_ref().is_some_and(|p| p.sha256.is_empty()) => {
                        k.sheet.part_read(&seen.sha256);
                        k.steps.part_read(&seen.sha256);
                        // With its sizes, so that a later change of the part can be named. `statics check --keep-sizes` does the same.
                        if let Some(m) = &seen.measures {
                            k.sheet.measures = Some(m.clone());
                            k.steps.sizes_read(m);
                        }
                        Now::Same(seen)
                    }
                    n => n,
                });
                // A file that was written meanwhile does not have the part in it yet, so the sheet stays changed.
                if clean && k.file.is_none() {
                    k.saved = k.sheet.to_text();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn check_may_leave(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(k) = &mut self.check else { return true };
        if !k.dirty() {
            return true;
        }
        if armed(&k.closing, &k.sheet.to_text(), std::time::Instant::now()) {
            self.drafts.done(&k.place());
            return true;
        }
        k.closing = Some((k.sheet.to_text(), std::time::Instant::now()));
        self.page = Page::Check;
        self.say("This sheet has unsaved changes. Save it, or repeat the command to discard them.", false, cx);
        false
    }

    /// A box for each text of what is picked.
    fn check_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(k) = &mut self.check else { return };
        let mut want = vec![("company".to_string(), "Company name on the report".to_string())];
        match k.at.filter(|n| *n < k.sheet.checks.len()) {
            None => {
                want.extend([("title", "Name of the sheet"), ("prepared", "Name"), ("by", "Name"), ("approved", "Name"), ("date prepared", "Date, as you type it"), ("date checked", "Date, as you type it"), ("date approved", "Date, as you type it")].map(|(a, b)| (a.to_string(), b.to_string())));
                want.extend(MADE.iter().map(|m| (format!("made {}", m.0), match m.0 { "material" => "As on the certificate", "source" => "Certificate, data sheet, standard", _ => "" }.to_string())));
            }
            Some(n) => {
                let ch = &k.sheet.checks[n];
                want.extend([(format!("{n} name"), "Such as: long arm".to_string()), (format!("{n} why"), "Drawing, test, requirement".to_string())]);
                if ch.is_stack() {
                    want.extend([(format!("{n} gap"), "Such as: end play".to_string()), (format!("{n} limit least"), "no limit".to_string()), (format!("{n} limit most"), "no limit".to_string()), (format!("{n} cold"), "optional".to_string()), (format!("{n} hot"), "optional".to_string())]);
                    for i in 0..ch.chain.len() {
                        want.extend([("name", "Part and dimension"), ("nominal", "mm"), ("plus", "mm, 0 for none"), ("minus", "mm, 0 for none"), ("dir", "+1 or -1"), ("grows", "Steel S235, or 12 µm/m/K"), ("at", "20..90 °C, if not as the stack")].map(|(f, h)| (format!("{n} row {i} {f}"), h.to_string())));
                    }
                } else {
                want.extend(ch.sum().fields.iter().filter_map(|f| if let Ask::Number { start, .. } = f.ask { Some((format!("{n} {}", f.id), if start.is_empty() { "optional".into() } else { format!("e.g. {start}") })) } else { None }));
                want.extend(bounds(ch.kind).iter().map(|b| (format!("{n} limit {}", b.id), "no limit".to_string())));
                want.extend(points(ch.kind).flat_map(|(id, _)| [(format!("{n} seen {id}"), "Document or drawing no., such as FEA-112".to_string()), (format!("{n} na {id}"), "Or: does not apply, because …".to_string())]));
                }
            }
        }
        for (key, hint) in want {
            if k.boxes.contains_key(&key) {
                continue;
            }
            let text = place(&mut k.sheet, &key).cloned().unwrap_or_default();
            let theme = self.theme.clone();
            let input = cx.new(|cx| {
                let mut i = Input::new(&hint, theme, cx);
                i.set(&text, cx);
                i
            });
            let at = key.clone();
            cx.subscribe(&input, move |s: &mut Self, i, e, cx| {
                if let (InputEvent::Changed, Some(k)) = (e, &mut s.check) {
                    let text = i.read(cx).text().to_string();
                    // Filling a box from the sheet is no change of it.
                    if place(&mut k.sheet, &at).is_none_or(|p| *p == text) {
                        return;
                    }
                    k.steps.typed(&k.sheet, k.at, &at);
                    put_text(&mut k.sheet, &at, text);
                    (k.closing, k.removed) = (None, None);
                    cx.notify();
                }
            })
            .detach();
            k.boxes.insert(key, input);
        }
        cx.notify();
    }

    /// Changes the sheet from a button, and fills the boxes again.
    fn check_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Checked)) {
        if let Some(k) = &mut self.check {
            k.steps.before(&k.sheet, k.at);
            k.removed = None;
            let before = k.sheet.unmarked().then(|| k.sheet.result_mark());
            f(k);
            // The names of the record that stood there are of the result before this change.
            if let Some(b) = before {
                k.sheet.names_were_for(&b);
            }
            k.boxes.clear();
            k.closing = None;
        }
        self.open_choice = None;
        self.check_boxes(cx);
    }

    /// "Check again" (0) and "Approve again" (1): the person whose name stands there does so for the result of now, with the date of
    /// today. The files are looked at first, so that it is not given for a result that is no longer true.
    fn check_sign(&mut self, n: usize, cx: &mut Context<Self>) {
        self.check_wake(cx);
        if !self.check.as_ref().is_some_and(Checked::may_sign) {
            return self.say("Nothing was entered. A file of this sheet has changed or is being read again. Look at the result, then try again.", false, cx);
        }
        self.check_change(cx, |k| k.sheet.sign_again(n, &today()));
    }

    /// Takes a calculation out. It is in the steps, and the notice has a button that brings it back.
    fn check_remove(&mut self, n: usize, cx: &mut Context<Self>) {
        let mut said = String::new();
        self.check_change(cx, |k| if n < k.sheet.checks.len() {
            said = format!("Removed: {}.", k.sheet.label(n).split_once(' ').map_or("", |l| l.1));
            k.sheet.checks.remove(n);
            k.at = None;
            k.removed = Some(said.clone());
        });
        self.say(said, true, cx);
    }

    /// Undo and redo for every change of the sheet: what was typed, chosen, added and removed.
    pub fn check_undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(k) = &mut self.check else { return };
        if !if back { k.steps.undo(&mut k.sheet, &mut k.at) } else { k.steps.redo(&mut k.sheet, &mut k.at) } {
            return self.say(if back { "Nothing to undo on this sheet." } else { "Nothing to redo on this sheet." }, true, cx);
        }
        k.now = k.now.take().map(|n| n.again(&k.sheet));
        k.boxes.clear();
        (k.closing, k.removed) = (None, None);
        (self.open_choice, self.notice) = (None, None);
        self.check_boxes(cx);
    }

    pub fn check_save(&mut self, cx: &mut Context<Self>) {
        let Some(k) = &self.check else { return };
        let to = k.file.clone().or_else(|| k.sheet.part.as_ref().map(|p| k.folder.join(format!("{}.{ENDS}", p.file))));
        let (known, folder) = (k.disk.clone(), k.folder.clone());
        // A place that cannot be written, such as a read-only folder, or that another file has: another one is asked for.
        if let Some(f) = &to
            && self.check_to(f, known, cx)
        {
            return;
        }
        let name = to.as_deref().map_or_else(|| format!("calculation sheet.{ENDS}"), name_of);
        let folder = quarter_kit::save::dir(Some(&folder));
        let rx = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                this.update(cx, |s, cx| {
                    quarter_kit::save::used(&p);
                    let (p, added) = with_end(&p);
                    // The system has asked about the name that was typed, and not about the one with its ending.
                    let known = if added { None } else { std::fs::read(&p).ok().map(|b| sha256(&b)) };
                    s.check_to(&p, known, cx);
                }).ok();
            }
        })
        .detach();
    }

    /// Writes the sheet. `known` is the SHA-256 of the file that the person knows to be there. False when it could not be written
    /// at this place, which is said.
    fn check_to(&mut self, file: &Path, known: Option<String>, cx: &mut Context<Self>) -> bool {
        let Some(k) = &mut self.check else { return true };
        if std::mem::take(&mut k.behind) {
            self.say(quarter_kit::disk::CHANGED, false, cx);
            return true;
        }
        let was = Sheet::read(k.saved.as_bytes()).ok();
        if let Some(was) = was.as_ref().filter(|_| k.sheet.unmarked()) {
            k.sheet.names_were_for(&was.result_mark());
        }
        let text = k.sheet.to_text();
        match statics::sheet::keep(file, &text, known.as_deref()) {
            Ok(()) => {
                // One that was given again for the result of now, on the same day, is not left over.
                let stale = k.sheet.stale(k.now.as_ref().unwrap_or(&Now::None));
                let mut left = was.map(|was| names_left(&was, &k.sheet)).unwrap_or_default();
                left.retain(|r| ROLES[1..].iter().position(|x| x == r).is_none_or(|n| stale[n]));
                let again = if left.is_empty() { String::new() } else { format!(" The sheet changed after the names and dates under {} were entered. The report says that they are for an earlier result. Under Part and material, press Check again or Approve again if they still hold.", left.join(" and ")) };
                // The page is of this file from here on.
                (k.own, k.held) = (Inputs::of([file]), None);
                for d in [file, k.place().as_path(), unfiled("sheet").as_path()] {
                    self.drafts.done(d);
                }
                (k.disk, k.file, k.closing) = (Some(sha256(text.as_bytes())), Some(file.into()), None);
                let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
                // The part of a sheet is the one beside it, so in another folder it is looked for there.
                let part = k.sheet.part.as_ref().map(|p| p.file.clone()).filter(|_| k.folder != folder);
                let alone = part.clone().filter(|p| !folder.join(p).is_file());
                (k.folder, k.saved, k.marked) = (folder, text, None);
                self.remember(file);
                match alone {
                    Some(p) => self.say(format!("Saved as {}. Its part is not in that folder: put {p} beside the sheet, or the sheet is Not checked.{again}", file.display()), false, cx),
                    None => self.say(format!("Saved as {}.{again}", file.display()), left.is_empty(), cx),
                }
                if part.is_some() {
                    self.check_read(cx);
                }
                true
            }
            Err(e) => {
                let why = e.split(" Nothing was saved.").next().unwrap_or(&e);
                self.say(format!("{why} Nothing was saved. Save it in another folder or under another name."), false, cx);
                false
            }
        }
    }

    pub fn check_report(&mut self, how: As, cx: &mut Context<Self>) {
        // The files are looked at before anything is written from them.
        let was = self.check.as_ref().and_then(|k| k.disk.clone());
        self.check_wake(cx);
        let Some(k) = &self.check else { return };
        if let Some(why) = k.held() {
            return self.say(format!("No report was written. {why}"), false, cx);
        }
        if k.disk != was {
            return self.say("The sheet's file changed on disk, so it was read again. No report was written. Look at the result, then ask for the report again.", false, cx);
        }
        if k.now.is_none() {
            return self.say("The part is still being read. Try again in a moment.", false, cx);
        }
        let name = k.file.as_deref().filter(|_| !k.dirty()).map(name_of);
        let part = k.sheet.part_file(&k.folder);
        let seen = Inputs::of(part.iter().chain(&k.file));
        let report = fresh_report(&k.sheet, &k.folder, name.as_deref().zip(k.disk.as_deref()));
        // Named by the part that was checked, and with the time: an edited sheet never takes the name of an earlier report.
        let name = k.sheet.part.as_ref().map(|p| Path::new(&p.file).file_stem().unwrap_or_default().to_string_lossy().into_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| report.title.clone());
        let in_report = k.sheet.part.as_ref().and_then(|p| report.sources.iter().find(|s| s.name == p.file)).map(|s| s.sha256.clone());
        // The files are looked at once more when the dialog has closed: the report is of them as they were before it.
        let made_of: Vec<(PathBuf, Option<String>)> = part.map(|p| (p, in_report.clone())).into_iter().chain(k.file.clone().map(|f| (f, k.disk.clone()))).collect();
        // The parts of the examples lie in the settings folder, where nobody would look for a report.
        let beside = if examples_dir().is_some_and(|d| d == k.folder) { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default() } else { k.folder.clone() };
        quarter_kit::report::keep_at(&report, how, &beside, &name, true, move |_: &mut Self, _: &Path| moved_since(&made_of, seen), cx, |s, text, good, cx| {
            // Not saved because a file changed: the page follows the file, and what was said of the report stays.
            if !good {
                s.check_wake(cx);
            } else if let (Some(p), Some(k)) = (quarter_kit::report::saved_for(&text), &mut s.check) {
                k.reported = Some(p);
            }
            s.say(text, good, cx);
        });
        // The report read the part again. When that is another file than the one on the page, the page follows.
        let on_page = k.now.as_ref().and_then(|n| n.seen()).map(|s| &s.sha256);
        if on_page != in_report.as_ref() {
            self.check_read(cx);
        }
    }

    pub fn check_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some(k) = &self.check else {
            return quarter_kit::dock::region(t).flex().flex_1().child(message(t, "file-text", "Check a part, and hand in the sheet", &["Open a part, enter the loads and your limits, and get a report with every formula, its values and the result of each check. The sheet is saved next to the part and can be reopened.".into()], Some(div().flex().flex_wrap().justify_center().gap_2()
                .child(button(t, "check-open", "Open part or sheet…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_check(cx))))
                .child(button(t, "check-new", "Start without a part", Some("plus"), Kind::Quiet, cx.listener(|s, _, _, cx| s.new_check(cx))))
                .child(button(t, "check-bracket", "Check the example bracket", Some("box"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample_bracket(cx))))
                .child(button(t, "check-example", "Try the worked example", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample_check(cx))))
                .into_any_element())));
        };
        let at = k.at.filter(|n| *n < k.sheet.checks.len());
        let held = k.held();
        let judged = k.judged();
        let sign = |j: &statics::sheet::Judged| { let v = &j.verdicts; if v.iter().any(|v| v.answer == Answer::Crossed) { ("x", t.removed_ink, Answer::Crossed.word()) } else if v.iter().any(|v| matches!(v.answer, Answer::NotChecked(_))) { ("alert", t.changed_ink, "Not checked") } else if !j.elsewhere.is_empty() { ("message-square", t.ink_3, "Statement, not checked here") } else { ("check", t.added_ink, Answer::Held.word()) } };
        let line = |id: String, on: bool| quarter_kit::reach(t, div().id(SharedString::from(id.clone()))).role(Role::Button).aria_label(SharedString::from(id)).aria_selected(on).flex().flex_none().items_center().gap_2().min_h(px(32.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))));
        let go = |to: Option<usize>| cx.listener(move |s: &mut Self, _: &gpui::ClickEvent, _, cx| {
            if let Some(k) = &mut s.check {
                k.at = to;
            }
            s.open_choice = None;
            s.check_boxes(cx);
        });
        let made = k.sheet.made.name.trim();
        let list = quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(if self.narrow() { 220. } else { 252. })).min_h_0()
            .child(div().px_3().pt_2p5().pb_1().child(small_title(t, "Calculation sheet")).child(div().truncate().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(match (&k.file, k.dirty()) { (Some(f), false) => format!("{}, saved", name_of(f)), (Some(f), true) => format!("{}, changed", name_of(f)), _ => "not saved yet".into() })))
            .child(div().id("check-list").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().px_1p5().gap_0p5()
                .child(line("Part and material".into(), at.is_none()).child(icon("box", 15., c(t.ink_2))).child(div().flex_1().min_w_0().child("Part and material").child(div().truncate().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(if made.is_empty() { "no material yet".to_string() } else { made.to_string() }))).on_click(go(None)))
                .children(judged.iter().enumerate().map(|(n, j)| {
                    let (glyph, ink, word) = sign(j);
                    line(k.sheet.label(n), at == Some(n)).py_1().child(icon(glyph, 15., c(ink))).child(div().flex_1().min_w_0().child(div().line_clamp(2).child(k.sheet.label(n))).child(div().text_size(px(quarter_kit::scale::NOTE)).font_weight(FontWeight::SEMIBOLD).text_color(c(ink)).child(word)))
                        .child(icon_button(t, SharedString::from(format!("check-drop {n}")), "x", "Remove this calculation".to_string(), false, cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.check_remove(n, cx)
                        })))
                        .on_click(go(Some(n)))
                }))
                .child(div().pt_3().px_2().pb_1().child(small_title(t, "Add a calculation")))
                .children(KINDS.into_iter().filter_map(|id| Some((id, kind(id)?))).map(|(id, s)| line(format!("Add {}", s.name), false).min_h(px(28.)).text_color(c(t.ink_2)).child(icon("plus", 14., c(t.ink_3))).child(s.name).on_click(cx.listener(move |s, _, _, cx| s.check_add(id, cx)))))
                .child(line("Add Tolerance stack".into(), false).min_h(px(28.)).text_color(c(t.ink_2)).child(icon("plus", 14., c(t.ink_3))).child("Tolerance stack").on_click(cx.listener(|s, _, _, cx| s.check_change(cx, |k| {
                    let mut stack = Check::new(STACK);
                    stack.chain.push(Row { dir: "+1".into(), ..Row::default() });
                    k.sheet.checks.push(stack);
                    k.at = Some(k.sheet.checks.len() - 1);
                })))))
            .child(div().flex().flex_col().flex_none().gap_2().p_3()
                .child(button(t, "check-save", "Save sheet", Some("save"), Kind::Quiet, cx.listener(|s, _, _, cx| s.check_save(cx))))
                .child(button(t, "check-mark", "Compare from here on", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.check_mark(cx))))
                .child(button(t, "check-against", "Compare with an earlier sheet…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_earlier(cx))))
                .child(self.check_box(k, "company"))
                .child(button(t, "check-report", "Save report…", Some("file-text"), Kind::Primary, cx.listener(|s, _, _, cx| s.check_report(As::Page, cx))))
                .children(k.reported.clone().map(|p| button(t, "check-last-report", "Open the last report", None, Kind::Quiet, move |_, _, cx| cx.open_with_system(&p)).debug_selector(|| "check-last-report".into())))
                .child(button(t, "check-excel", "Export to Excel…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.check_report(As::Excel, cx)))));

        let form = quarter_kit::dock::region(t).id("check-form").flex().flex_col().flex_none().w(px(if self.narrow() { 340. } else { 400. })).min_h_0().overflow_y_scroll().follows_focus().p_4().gap_2();
        let form = match at {
            None => self.check_about(k, cx).into_iter().fold(form, |f, x| f.child(x)),
            Some(n) if k.sheet.checks[n].is_stack() => self.check_stack_form(form, k, n, cx),
            Some(n) => {
                let ch = &k.sheet.checks[n];
                let given = |id: &str| ch.value(id);
                form.child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(ch.sum().name))
                    .child(div().pb_1().text_color(c(t.ink_2)).line_height(relative(1.4)).child(ch.sum().about))
                    .child(self.check_text(k, "Description", format!("{n} name")))
                    .child(self.check_text(k, "Source of loads and dimensions", format!("{n} why")))
                    // The boxes of the material are on another page, and nothing here led there.
                    .children(k.sheet.material_lacks(n).map(|why| div().flex().flex_col().gap_1().p_2().rounded(px(10.)).bg(c(t.changed_bg)).text_size(px(quarter_kit::scale::LABEL))
                        .child(format!("This calculation uses the material on the page Part and material. {why}"))
                        .child(div().flex().child(button(t, "to-material", "Go to Part and material", Some("box"), Kind::Quiet, go(None)).debug_selector(|| "to-material".into())))))
                    .children(if held.is_none() { self.check_measured(k, n, cx) } else { None })
                    .child(div().pt_2().child(small_title(t, "Inputs")))
                    .children(fields(ch.sum(), &given).map(|f| self.check_field(k, n, f, cx)))
                    .children(k.now.as_ref().map(|now| k.sheet.too_long(n, now)).unwrap_or_default().into_iter().map(|w| div().p_2().rounded(px(10.)).bg(c(t.changed_bg)).text_size(px(quarter_kit::scale::LABEL)).child(w)))
                    .when(ch.kind == "bearing" && ch.value("by") == "1" && held.is_none(), |d| d.child(self.bearing_list(ch, n, cx)))
                    .child(div().pt_2().child(small_title(t, "Limits")))
                    .children(bounds(ch.kind).iter().map(|b| self.check_number(k, format!("{} ({})", b.name, if b.most { "max" } else { "min" }), format!("{n} limit {}", b.id), b.unit)))
                    .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("Only limits that you enter are checked. You choose the limits and the safety factors."))
                    .when(judged[n].notes.missed.iter().any(|m| !m.worked), |d| d.child(div().pt_2().child(small_title(t, "Not checked here")))
                        .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("These can fail first. Enter the document that covers each one, or the reason why it does not apply. The report lists that as your statement, and the sheet does not pass as a whole.")))
                    .children(judged[n].notes.missed.iter().filter(|m| !m.worked).map(|m| self.check_text(k, m.name, format!("{n} seen {}", m.id)).child(self.check_box(k, &format!("{n} na {}", m.id)))))
            }
        };

        let mut right = quarter_kit::dock::region(t).id("check-results").debug_selector(|| "check-results".into()).flex().flex_col().flex_1().min_w_0().min_h_0().overflow_y_scroll().follows_focus();
        if let Some(p) = &k.look {
            right = right.child(div().flex_none().h(px(270.)).child(p.clone()));
        }
        let mut body = div().flex().flex_col().flex_none().p_4().gap_3();
        if let Some(guide) = k.guided {
            body = body.child(div().debug_selector(|| "guide".into()).flex().flex_col().gap_1().p_3().rounded(px(16.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(small_title(t, "Worked example")).children(guide.iter().map(|l| div().child(*l))));
        }
        if let Some(why) = k.now.as_ref().and_then(|n| k.sheet.against(n)).filter(|_| held.is_none()) {
            body = body.child(div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().min_w_0().child(why)
                .when(matches!(k.now, Some(Now::Changed(_))), |d| d.child(div().pt_2().flex().child(button(t, "check-still", "I checked: the dimensions are still correct", Some("check"), Kind::Quiet, cx.listener(|s, _, _, cx| s.check_change(cx, Checked::confirm))))))));
        }
        if k.sheet.checks.is_empty() {
            body = body.child(div().text_size(px(quarter_kit::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child("No calculation on this sheet yet"))
                .children(["1. Enter the material and its source, or press Select a structural steel.", "2. Add a calculation. These three are the usual ones for a bracket, and all of them are at the left.", "3. Enter its inputs and at least one limit. The results appear here."].map(|l| div().text_color(c(t.ink_2)).child(l)))
                .child(div().flex().flex_wrap().gap_2().children([("first-beam", "The arm that bends: Beam", "beam"), ("first-bolt", "What holds it: Bolted joint", "bolt"), ("first-weld", "What holds it: Fillet welds", "weld")].map(|(id, name, kind)| {
                    button(t, id, name, Some("plus"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.check_add(kind, cx))).debug_selector(move || id.into())
                })));
        }
        let stated = k.sheet.statements(&judged, k.now.as_ref().unwrap_or(&Now::None));
        body = match at {
            // Nothing that was worked out before the file changed is shown.
            _ if held.is_some() => body.child(self.check_verdicts(judged.iter().flat_map(|j| &j.verdicts), at.is_none())),
            None => body.children(self.check_again(k)).children(self.check_seen(k)).child(self.check_verdicts(judged.iter().flat_map(|j| &j.verdicts), true)).children(stated.into_iter().map(|(_, w)| self.check_word(w))),
            Some(n) => {
                let j = &judged[n];
                let leaves = k.sheet.checks[n].leaves_out();
                body.child(self.check_verdicts(j.verdicts.iter(), false)).children(stated.into_iter().filter(|w| w.0 == n).map(|(_, w)| self.check_word(w)))
                    .children(j.notes.stops.iter().map(|s| &s.1).chain(&j.notes.said).map(|s| div().text_color(c(t.changed_ink)).child(s.clone())))
                    .children(k.sheet.units_taken(n).into_iter().filter(|_| !k.sheet.checks[n].is_stack()).map(|s| div().text_color(c(t.changed_ink)).child(s)))
                    .when(j.notes.rows.as_ref().is_some_and(|r| r.of_sizes()), |d| d.child(div().pt_1().child(small_title(t, statics::sums::Rows::SIZES))))
                    .children(j.notes.rows.iter().flat_map(|r| r.lines()).map(|l| div().child(l)))
                    .when(!j.outs.is_empty(), |d| d.child(div().pt_1().child(small_title(t, "Results"))).child(div().flex().flex_col().rounded(px(16.)).overflow_hidden().children(j.outs.iter().enumerate().map(|(i, o)| {
                        div().flex().items_start().gap_3().px_3().py_1p5().when(i > 0, |d| d)
                            .child(div().flex_1().min_w_0().child(o.name.clone()).child(div().text_size(px(quarter_kit::scale::NOTE)).font_family(t.font_mono).text_color(c(t.ink_2)).child(o.how)).child(div().text_size(px(quarter_kit::scale::NOTE)).font_family(t.font_mono).text_color(c(t.ink_3)).child(put_in(o.how, &j.notes.marks))))
                            .child(div().flex_none().w(px(110.)).text_right().font_weight(FontWeight::SEMIBOLD).child(j.notes.shown(o)))
                    }))))
                    .when(!room(j).is_empty(), |d| d.child(div().pt_1().child(small_title(t, "Estimated effect of what was neglected"))).children(room(j).into_iter().map(|l| div().text_size(px(quarter_kit::scale::LABEL)).child(l))))
                    .when(!allowance(j).is_empty(), |d| d.child(div().pt_1().child(small_title(t, "Allowance used in the check"))).children(allowance(j).into_iter().map(|l| div().text_size(px(quarter_kit::scale::LABEL)).child(l))))
                    .child(div().pt_1().child(small_title(t, "Not included in this calculation")))
                    .children(leaves.iter().map(|l| div().flex().items_start().gap_2().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(div().pt(px(6.)).child(icon("dot", 8., c(t.ink_3)))).child(div().flex_1().child(*l))))
                    .child(div().pt_1().child(small_title(t, "Source of the method")))
                    .children(statics::sources::of(k.sheet.checks[n].kind).iter().map(|l| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(*l)))
            }
        };
        // The whole sheet first, in the words of the report. A click goes to what failed, or to what is open.
        let whole = k.sheet.result(&judged, k.now.as_ref().unwrap_or(&Now::None));
        let reading = held.is_none() && k.now.is_none() && k.sheet.part.is_some() && whole.worst() != Worst::Crossed;
        let (glyph, ink) = match whole.worst() {
            _ if reading => ("", t.ink_2),
            Worst::Crossed => ("x", t.removed_ink),
            Worst::Open => ("alert", t.changed_ink),
            Worst::Held => ("check", t.added_ink),
            Worst::Word | Worst::NoLimits => ("message-square", t.ink_2),
        };
        let to = k.sheet.opens_at().filter(|_| whole.worst() == Worst::Crossed).or_else(|| judged.iter().position(|j| j.verdicts.iter().any(|v| matches!(v.answer, Answer::NotChecked(_))))).or(at);
        let says: SharedString = match &held {
            Some(why) => format!("Not checked. {why}").into(),
            None if reading => "The part is still being read.".into(),
            None => k.sheet.headline(&whole).into(),
        };
        let tint = match whole.worst() {
            _ if reading => quarter_kit::tokens::colour(t, "fill"),
            Worst::Crossed => t.removed_bg,
            Worst::Open => t.changed_bg,
            Worst::Held => t.added_bg,
            Worst::Word | Worst::NoLimits => quarter_kit::tokens::colour(t, "fill"),
        };
        // The verdict as a calm card: a round tile that carries the colour, then the sentence in plain ink.
        let head = quarter_kit::dock::region(t).id("sheet-result").role(Role::Button).aria_label(says.clone()).flex().flex_none().items_center().gap_3().px_4().min_h(px(64.)).py_3().cursor_pointer()
            .child(div().flex().flex_none().items_center().justify_center().size(px(36.)).rounded_full().bg(c(tint)).when(!glyph.is_empty(), |d| d.child(icon(glyph, 18., c(ink)))))
            .child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).line_height(relative(1.35)).child(says)).child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(whole.score()))).on_click(go(to));
        let pages = quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(form).child(right.child(body.child(div().pt_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("Statics compares values with limits. Whether the part is acceptable is your decision."))));
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(list).child(quarter_kit::dock::split(t).flex_col().flex_1().min_w_0().min_h_0().when(!judged.is_empty() || held.is_some(), |d| d.child(head)).child(pages))
    }

    /// The tolerance stack: the gap, its limits, and one block of boxes for each size, with buttons to add and take out.
    fn check_stack_form(&self, form: quarter_kit::follow::Follow, k: &Checked, n: usize, cx: &Context<Self>) -> quarter_kit::follow::Follow {
        let t = &self.theme;
        let ch = &k.sheet.checks[n];
        let one = |i: usize| {
            let cell = |f: &'static str, name: &'static str| div().flex().flex_col().flex_1().min_w_0().gap_1().child(div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(name)).child(self.check_box(k, &format!("{n} row {i} {f}")));
            div().flex().flex_col().flex_none().gap_1().p_2().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill")))
                .child(div().flex().items_center().gap_2().child(div().flex_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(format!("Size {}", i + 1)))
                    .child(icon_button(t, SharedString::from(format!("stack-drop {i}")), "x", "Remove this size".to_string(), false, cx.listener(move |s, _, _, cx| s.check_change(cx, |k| if let Some(c) = k.sheet.checks.get_mut(n).filter(|c| i < c.chain.len()) { c.chain.remove(i); })))))
                .child(self.check_box(k, &format!("{n} row {i} name")))
                .child(div().flex().gap_2().child(cell("nominal", "Nominal, mm")).child(cell("plus", "Plus, mm")).child(cell("minus", "Minus, mm")).child(cell("dir", "+1 or -1")))
                .child(div().flex().gap_2().child(cell("grows", "Material or expansion, with temperatures")).child(cell("at", "Its own temperatures, optional")))
        };
        form.child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child("Tolerance stack"))
            .child(div().pb_1().text_color(c(t.ink_2)).line_height(relative(1.4)).child("The sizes in one line that add up to a gap. Enter each size with its plus and minus tolerance. Enter +1 if it makes the gap larger, -1 if it makes it smaller. You get the worst case and the statistical (RSS) result."))
            .child(self.check_text(k, "Description", format!("{n} name")))
            .child(self.check_text(k, "Source of the sizes", format!("{n} why")))
            .child(self.check_text(k, "Name of the gap", format!("{n} gap")))
            .child(div().pt_2().child(small_title(t, "Chain")))
            .children((0..ch.chain.len()).map(one))
            .child(div().flex().child(button(t, "stack-add", "Add a size", Some("plus"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.check_change(cx, |k| if let Some(c) = k.sheet.checks.get_mut(n) { c.chain.push(Row { dir: "+1".into(), ..Row::default() }); })))))
            .child(div().pt_2().child(small_title(t, "Limits")))
            .child(self.check_number(k, "Smallest gap allowed (min)".into(), format!("{n} limit least"), "mm"))
            .child(self.check_number(k, "Largest gap allowed (max)".into(), format!("{n} limit most"), "mm"))
            .child(div().pt_2().child(small_title(t, "Temperatures")))
            .child(self.check_number(k, "Lowest temperature".into(), format!("{n} cold"), "°C"))
            .child(self.check_number(k, "Highest temperature".into(), format!("{n} hot"), "°C"))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("Leave both empty for a stack at 20 °C, which is where the sizes of a drawing hold. With temperatures each size needs its material or its expansion."))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("Sizes with temperatures of their own are taken apart, one hot and one cold. Write the same group behind those that are always equally warm: 20..90 °C, group A."))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("Only the worst case is held against a limit. RSS is shown, and never called a pass."))
    }

    /// The part and its material.
    fn check_about(&self, k: &Checked, cx: &Context<Self>) -> Vec<AnyElement> {
        let t = &self.theme;
        let mut v: Vec<AnyElement> = vec![
            div().pb_1().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child("Part and material").into_any_element(),
            self.check_text(k, "Name of the sheet", "title".into()).into_any_element(),
        ];
        // Asked for at the end of the page: who comes to check a part has nothing to sign yet.
        let record: Vec<AnyElement> = vec![
            div().pt_4().child(small_title(t, "Record")).into_any_element(),
            div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).line_height(relative(1.4)).child("Who prepared, checked and approved this calculation, and when. The report ends with these names and a line to sign. A name left empty stays a line to sign by hand. A name under Checked by or Approved by is for the result that was there when it was entered. When that result changes, the report says so in place of the name, and a button here takes the name for the new result. Typing it again does not. Statics signs nothing by itself.").into_any_element(),
            div().flex().gap_2().children(["Prepared by", "Checked by", "Approved by"].into_iter().zip(["prepared", "by", "approved"]).zip(["date prepared", "date checked", "date approved"]).map(|((name, who), when)| {
                div().flex().flex_col().flex_1().min_w_0().gap_1().child(self.check_text(k, name, who.into())).child(self.check_text(k, "Date", when.into()))
            })).into_any_element(),
        ];
        let why = k.sheet.not_signed(k.now.as_ref().unwrap_or(&Now::None));
        for (n, ((id, again), why)) in [("check-sign-checked", "Check again, dated today"), ("check-sign-approved", "Approve again, dated today")].into_iter().zip(why).enumerate() {
            let Some(why) = why else { continue };
            v.push(div().debug_selector(move || id.into()).flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().min_w_0()
                .child(format!("{why} The report says so in place of the name.{}", if k.may_sign() { "" } else { " First settle what is said about its files." }))
                .when(k.may_sign(), |d| d.child(div().pt_2().flex().child(button(t, id, again, Some("check"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.check_sign(n, cx)))))))
                .into_any_element());
        }
        v.extend([
            div().pt_2().child(small_title(t, "Material")).into_any_element(),
            div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).line_height(relative(1.4)).child("Enter the values from your material certificate or data sheet, and name the document. Or start from a structural steel with minimum values from EN 10025-2. Its yield strength applies to one thickness range.").into_any_element(),
        ]);
        let open = self.open_choice == Some("known");
        v.push(div().flex().child(button(t, "known", "Select a structural steel", Some(if open { "chevron-up" } else { "chevron-down" }), Kind::Quiet, cx.listener(|s, _, _, cx| {
            s.open_choice = if s.open_choice == Some("known") { None } else { Some("known") };
            cx.notify();
        }))).into_any_element());
        if open {
            v.push(div().flex().flex_col().rounded(px(10.)).p_1().children(KNOWN.iter().enumerate().map(|(i, m)| quarter_kit::reach(t, div().id(m.0)).role(Role::ListItem).aria_label(m.0).flex().items_center().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).child(m.0).on_click(cx.listener(move |s, _, _, cx| s.check_change(cx, |k| k.sheet.made = Made::known(i)))))).into_any_element());
        }
        v.extend(MADE.iter().map(|m| if matches!(m.0, "material" | "source") { self.check_text(k, m.1, format!("made {}", m.0)).into_any_element() } else { self.check_number(k, m.1.into(), format!("made {}", m.0), "").into_any_element() }));
        let yes = |id: &'static str, name: &'static str, is: bool| {
            let on = k.sheet.made.same == Some(is);
            quarter_kit::reach(t, div().id(id)).role(Role::RadioButton).aria_label(name).aria_selected(on).flex().flex_1().items_center().justify_center().h(px(30.)).rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).child(name).on_click(cx.listener(move |s, _, _, cx| s.check_change(cx, |k| k.sheet.made.same = Some(is))))
        };
        v.push(div().flex().flex_col().flex_none().gap_1().child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Is it isotropic? Rolled and machined metal is. Fibers, weaves and printed layers are not.")).child(div().flex().gap_2().child(yes("same-yes", "Yes", true)).child(yes("same-no", "No", false))).into_any_element());
        v.extend(record);
        v
    }

    /// What the faces that were clicked measure, each with a button that puts it into a box of this calculation. Nothing without a
    /// part to click, or without a box for a length.
    fn check_measured(&self, k: &Checked, n: usize, cx: &Context<Self>) -> Option<Div> {
        const IDS: [&str; 5] = ["measured 0", "measured 1", "measured 2", "measured 3", "measured 4"];
        let t = &self.theme;
        let page = k.look.as_ref()?.read(cx);
        let ch = &k.sheet.checks[n];
        let given = |id: &str| ch.value(id);
        let boxes: Vec<&'static Field> = fields(ch.sum(), &given).filter(|f| matches!(f.ask, Ask::Number { kind: quarter_units::Kind::LENGTH, .. })).collect();
        if boxes.is_empty() || page.reading() {
            return None;
        }
        let all = measured(page.view.read(cx));
        let card = div().debug_selector(|| "measured".into()).flex().flex_col().flex_none().gap_1().p_2().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(small_title(t, "Measured on the part"));
        if all.is_empty() {
            return Some(card.child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Click a round face of the part, or two flat ones, to measure it. The value can then go into a box below.")));
        }
        Some(card.children(all.into_iter().zip(IDS).map(|((name, v), id)| {
            let (text, open) = (in_mm(v), self.open_choice == Some(id));
            div().flex().flex_col().flex_none()
                .child(div().flex().items_center().gap_2().child(div().flex_1().min_w_0().child(name)).child(div().flex_none().font_weight(FontWeight::MEDIUM).child(text.clone()))
                    .child(button(t, id, "Use as…", Some(if open { "chevron-up" } else { "chevron-down" }), Kind::Quiet, cx.listener(move |s, _, _, cx| {
                        s.open_choice = if s.open_choice == Some(id) { None } else { Some(id) };
                        cx.notify();
                    })).debug_selector(move || id.into())))
                .when(open, |d| d.child(div().flex().flex_col().p_1().children(boxes.iter().map(|f| {
                    let (to, name, text) = (f.id, f.name, text.clone());
                    quarter_kit::reach(t, div().id(SharedString::from(format!("{id} as {to}")))).debug_selector(move || format!("{id} as {to}")).role(Role::ListItem).aria_label(name).flex().items_center().gap_2().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover)))
                        .child(div().flex_1().min_w_0().child(name)).child(div().flex_none().text_color(c(t.ink_3)).child(ch.value(to)))
                        .on_click(cx.listener(move |s, _, _, cx| s.check_put(n, to, text.clone(), cx)))
                }))))
        })))
    }

    fn check_seen(&self, k: &Checked) -> Vec<Div> {
        let t = &self.theme;
        let Some(p) = &k.sheet.part else { return vec![] };
        let mut v = vec![div().text_size(px(quarter_kit::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(p.file.clone())];
        match k.now.as_ref() {
            None => v.push(div().text_color(c(t.ink_3)).child("Reading the part…")),
            Some(now) => if let Some(s) = now.seen() {
                v.extend(s.facts.iter().map(|(a, b)| div().flex().gap_2().child(div().flex_none().w(px(110.)).text_color(c(t.ink_3)).child(a.clone())).child(div().flex_1().min_w_0().child(b.clone()))));
                v.extend(s.notes.iter().map(|n| div().text_color(c(t.changed_ink)).child(n.clone())));
                v.push(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Click a face above to measure it. In a calculation the value can go into one of its boxes. The dimensions that you enter are not compared with the part."));
            },
        }
        v
    }

    fn check_verdicts<'a>(&self, all: impl Iterator<Item = &'a Verdict>, places: bool) -> Div {
        let t = &self.theme;
        // What is crossed first, then what nobody checked, and the green ones last: as on the page of the report.
        let mut all: Vec<&Verdict> = all.collect();
        all.sort_by_key(|v| match v.answer { Answer::Crossed => 0, Answer::NotChecked(_) => 1, Answer::Held => 2 });
        div().flex().flex_col().flex_none().gap_2().children(all.into_iter().map(|v| {
            let (glyph, ink, edge, bg) = match v.answer { Answer::Held => ("circle-check", t.added_ink, t.added_edge, t.added_bg), Answer::Crossed => ("circle-x", t.removed_ink, t.removed_edge, t.removed_bg), Answer::NotChecked(_) => ("alert", t.changed_ink, t.changed_edge, t.changed_bg) };
            let what = if places { format!("{}: {}", v.place.join(" "), v.what) } else { v.what.clone() };
            let numbers = [v.found.clone(), if v.range().is_empty() { String::new() } else { format!("limit: {}", v.range()) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(bg)).child(icon(glyph, 17., c(edge)))
                .child(div().flex_1().min_w_0().child(div().flex().gap_2().child(div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(c(ink)).child(v.answer.word())).child(div().flex_1().min_w_0().child(what)))
                    .when(!numbers.is_empty(), |d| d.child(div().font_family(t.font_mono).child(numbers)))
                    .when(!v.answer.why().is_empty(), |d| d.child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(v.answer.why().to_string()))))
        }))
    }

    /// What a person says about a point. It has no green sign: Statics did not check it.
    fn check_word(&self, says: String) -> Div {
        let t = &self.theme;
        div().flex().flex_none().items_start().gap_2().p_3().rounded(px(16.)).child(icon("message-square", 17., c(t.ink_3)))
            .child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).text_color(c(t.ink_2)).child("Statement, not checked here")).child(div().child(says)))
    }

    fn check_text(&self, k: &Checked, name: &'static str, key: String) -> Div {
        let t = &self.theme;
        div().flex().flex_col().flex_none().gap_1().child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(name)).child(self.check_box(k, &key))
    }

    fn check_box(&self, k: &Checked, key: &str) -> Div {
        let t = &self.theme;
        div().h(px(30.)).px_2().flex().items_center().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(div().flex_1().min_w_0().children(k.boxes.get(key).cloned()))
    }

    fn check_number(&self, k: &Checked, name: String, key: String, unit: &'static str) -> Div {
        let t = &self.theme;
        div().flex().flex_none().items_center().gap_2().child(div().flex_1().min_w_0().child(name))
            .child(div().flex_none().w(px(126.)).h(px(30.)).px_2().flex().items_center().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).children(k.boxes.get(&key).cloned()))
            .child(div().flex_none().w(px(34.)).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(unit))
    }

    /// The bearings of the person's own list that carry these loads for the least life of the sheet. A click fills in one.
    fn bearing_list(&self, ch: &Check, n: usize, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let note = |s: String| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(s);
        let line = |id: SharedString, words: SharedString| quarter_kit::reach(t, div().id(id)).role(Role::Button).aria_label(words.clone()).flex().flex_col().px_2().py_1().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).child(div().font_weight(FontWeight::MEDIUM).child(words));
        let d = div().flex().flex_col().flex_none().gap_1().pt_2().child(small_title(t, "Choose a bearing"));
        let ask = |words: &'static str| line("bearing list".into(), words.into()).on_click(cx.listener(|s, _, _, cx| s.ask_bearings(cx)));
        let Some((name, text)) = &self.bearings else { return d.child(note(statics::bearings::NONE.into())).child(ask("Open your bearing list…")) };
        let d = d.child(ask("Open another bearing list…"));
        // A load that is not clear in the sheet is not clear here.
        if let Some(why) = self.check.as_ref().filter(|k| n < k.sheet.checks.len()).and_then(|k| k.sheet.without_unit(n)) { return d.child(note(why)) }
        let found = match statics::bearings::Need::of(ch).and_then(|need| statics::bearing_list::table(&need, text)) {
            Ok(t) => t.rows,
            Err(why) => return d.child(note(why)),
        };
        let count = |say: Say| found.iter().filter(|l| l.say == say).count();
        let (holds, shown) = (count(Say::Holds), if self.bearings_all { 200 } else { 6 });
        d.child(note(format!("{} of {} bearings in {name} hold, {} could not be judged. Select one that holds to fill in its numbers.", count(Say::Holds), found.len(), count(Say::NotChecked))))
            .children(found.iter().filter(|l| l.say == Say::Holds).take(shown).enumerate().map(|(i, l)| {
                let l = l.clone();
                line(format!("bearing {}", l.name).into(), l.name.clone().into()).debug_selector(move || format!("bearing-row-{i}")).child(note(l.says())).on_click(cx.listener(move |s, _, _, cx| s.take_bearing(n, &l, cx)))
            }))
            .when(holds > shown && !self.bearings_all, |d| d.child(note(format!("The first {shown} are shown."))).child(div().flex().child(button(t, "bearing-all", format!("Show all {holds}"), None, Kind::Quiet, cx.listener(|s, _, _, cx| {
                s.bearings_all = true;
                cx.notify();
            })).debug_selector(|| "bearing-all".into()))))
            .when(holds > shown && self.bearings_all, |d| d.child(note(format!("The first {shown} of {holds} are shown. Narrow the list to see others."))))
            .child(note(statics::bearing_list::OPEN.into()))
    }

    pub fn take_bearing(&mut self, n: usize, l: &Listed, cx: &mut Context<Self>) {
        // A last look: the row that was pressed may be of the list before.
        if !self.bearing_files(true, cx) {
            return self.say_more("Nothing was filled in. Look at the list, then select a bearing again.".into(), cx);
        }
        let Some(name) = self.bearings.as_ref().map(|b| b.0.clone()) else { return };
        let mut filled = false;
        self.check_change(cx, |k| if let Some(ch) = k.sheet.checks.get_mut(n) {
            l.fill(ch, &name);
            filled = true;
        });
        // In place of the word that nothing was filled in.
        if filled {
            self.say(format!("The numbers of {} are filled in from {name}.", l.name), true, cx);
        }
    }

    fn check_field(&self, k: &Checked, n: usize, f: &'static Field, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        if let Ask::Number { unit, .. } = &f.ask {
            return self.check_number(k, f.name.into(), format!("{n} {}", f.id), unit).into_any_element();
        }
        let (is, open) = (k.sheet.checks[n].value(f.id), self.open_choice == Some(f.id));
        let now = said(f, &is);
        div().flex().flex_col().flex_none().gap_1().child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(f.name))
            .child(quarter_kit::reach(t, div().id(f.id)).role(Role::Button).aria_label(f.name).aria_expanded(open).flex().items_center().h(px(30.)).px_2p5().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).cursor_pointer().hover(|h| h.bg(c(quarter_kit::tokens::colour(t, "fill_hover"))))
                .child(div().flex_1().min_w_0().truncate().child(if now.is_empty() { "Choose one".into() } else { now })).child(icon(if open { "chevron-up" } else { "chevron-down" }, 14., c(t.ink_3)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.open_choice = if s.open_choice == Some(f.id) { None } else { Some(f.id) };
                    cx.notify();
                })))
            .when(open, |d| d.child(div().flex().flex_col().rounded(px(10.)).p_1().children(listed_words(&f.ask).into_iter().map(|(i, w)| {
                quarter_kit::reach(t, div().id(SharedString::from(format!("check {} {i}", f.id)))).role(Role::ListItem).aria_label(w).flex().items_center().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).when(is == i.to_string(), |d| d.text_color(c(t.ink)).font_weight(FontWeight::MEDIUM)).child(w)
                    .on_click(cx.listener(move |s, _, _, cx| s.check_change(cx, |k| if let Some(ch) = k.sheet.checks.get_mut(n) { ch.given.insert(f.id, i.to_string()); })))
            }))))
            .into_any_element()
    }
}

#[cfg(test)]
mod close_tests {
    use crate::state::{Page, Statics};

    /// "Repeat the command to discard" holds only for the text it was said about, and only for a short while (audit H11).
    #[test]
    fn the_discard_warning_holds_only_for_the_same_text_and_a_short_while() {
        let t0 = std::time::Instant::now();
        let warned = Some(("a = 1".to_string(), t0));
        assert!(super::armed(&warned, "a = 1", t0 + std::time::Duration::from_secs(5)));
        assert!(!super::armed(&warned, "a = 2", t0 + std::time::Duration::from_secs(5)), "a change since the warning disarms it");
        assert!(!super::armed(&warned, "a = 1", t0 + std::time::Duration::from_secs(60)), "a warning long ago does not count");
        assert!(!super::armed(&None, "a = 1", t0));
    }

    /// A sheet that was changed and is not saved is not thrown away by the close button: the window asks, and Cancel keeps
    /// it, Don't save lets it go.
    #[gpui::test]
    fn closing_a_sheet_with_changes_asks_save_dont_save_or_cancel(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| s.new_check(cx));
        // Nothing typed yet: nothing to lose, and the window goes at once.
        assert_eq!(s.read_with(cx, |s, cx| s.close_question(cx)), None);
        s.update(cx, |s, _| s.check.as_mut().unwrap().sheet.title = "Bracket, 40 kN".into());
        assert!(s.read_with(cx, |s, cx| s.close_question(cx).is_some()), "the change is something to lose");
        // The question is the kit's own, over the window: Cancel, Don't save, Save.
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)), "the window asks before it closes");
        cx.update(|w, cx| quarter_kit::ask::answer(0, w, cx)); // Cancel, in the kit's own question
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1, "Cancel keeps the window");
        assert!(s.read_with(cx, |s, _| s.page == Page::Home || s.check.is_some()));
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)));
        cx.update(|w, cx| quarter_kit::ask::answer(1, w, cx)); // Don't save, in the kit's own question
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 0, "Don't save lets it go");
    }

    /// Save in the close question saves the sheet also when another page is in front, and the window then goes.
    #[gpui::test]
    fn save_on_close_saves_the_sheet_from_any_page(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let dir = std::env::temp_dir().join(format!("statics-close-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bracket.check");
        let first = statics::sheet::Sheet { title: "Bracket".into(), ..Default::default() };
        std::fs::write(&file, first.to_text()).unwrap();
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        s.update(cx, |s, _| {
            s.check.as_mut().unwrap().sheet.title = "Bracket, 40 kN".into();
            s.page = Page::Home;
        });
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)));
        cx.update(|w, cx| quarter_kit::ask::answer(2, w, cx)); // Save, in the kit's own question
        cx.run_until_parked();
        let on_disk = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(on_disk.contains("title = Bracket, 40 kN"), "the change was not saved: {on_disk}");
        assert_eq!(cx.windows().len(), 0, "saved, so the window goes");
    }
}

#[cfg(test)]
mod tapped_hole_tests {
    use crate::state::{Page, Statics};

    /// The sample of the tapped hole opens on its sheet with both verdicts, and the calculation is on the page of sums, where
    /// a typed length changes what comes out.
    #[gpui::test]
    fn the_tapped_hole_is_in_the_examples_and_in_the_calculations(cx: &mut gpui::TestAppContext) {
        use quarter_report::limits::Answer;
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| s.sample_tap(cx));
        cx.run_until_parked();
        let answers = s.read_with(cx, |s, _| {
            assert!(s.page == Page::Check);
            s.check.as_ref().unwrap().sheet.judge(0).verdicts.into_iter().take(2).map(|v| v.answer).collect::<Vec<_>>()
        });
        assert_eq!(answers, [Answer::Held, Answer::Crossed]);
        let n = statics::sums::SUMS.iter().position(|x| x.id == "tap").unwrap();
        s.update(cx, |s, cx| {
            (s.page, s.sum) = (Page::Sums, n);
            s.sum_boxes(cx);
            s.boxes[&(n, "le")].update(cx, |b, cx| b.set("", cx));
            cx.notify();
        });
        cx.run_until_parked();
        // An empty length gives no result, and a typed one does.
        let result = |s: &Statics, cx: &gpui::App| {
            let given = |id: &str| s.boxes.get(&(n, statics::sums::SUMS[n].fields.iter().find(|f| f.id == id).unwrap().id)).map_or_else(|| if id == "ductile" { "1".into() } else { "0".to_string() }, |b| b.read(cx).text().to_string());
            statics::sums::run(&statics::sums::SUMS[n], &given).map(|v| v.len())
        };
        assert!(s.read_with(cx, |s, cx| result(s, cx)).is_err());
        s.update(cx, |s, cx| s.boxes[&(n, "le")].update(cx, |b, cx| b.set("2 mm", cx)));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, cx| result(s, cx)).is_ok_and(|n| n > 8));
    }
}

#[cfg(test)]
mod stale_part_tests {
    use statics::sheet::{About, Sheet};

    /// Audit M8: a report attests the part as it is on disk when it is made, not as it was when the sheet was opened.
    #[test]
    fn a_report_reads_its_part_again_before_it_attests_it() {
        let dir = std::env::temp_dir().join(format!("statics-stale-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (first, second) = (statics::sample::arm(125.), statics::sample::arm(110.));
        std::fs::write(dir.join("arm.stl"), &first).unwrap();
        let sheet = Sheet { part: Some(About { file: "arm.stl".into(), sha256: quarter_report::sha256(&first) }), ..Sheet::default() };
        std::fs::write(dir.join("arm.stl"), &second).unwrap(); // exported anew since the sheet was opened
        let report = super::fresh_report(&sheet, &dir, None);
        std::fs::remove_dir_all(&dir).unwrap();
        let attested = report.sources.iter().find(|s| s.name == "arm.stl").map(|s| s.sha256.clone());
        assert_eq!(attested, Some(quarter_report::sha256(&second)), "the report attests the file as it is now");
    }
}

#[cfg(test)]
mod close_two_tests {
    use statics::bearing_list::Say;
    use crate::state::{Page, Statics};
    use quarter_report::limits::Answer;

    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn answers(s: &Statics) -> Vec<Answer> {
        s.check.as_ref().unwrap().sheet.judge(0).verdicts.into_iter().take(2).map(|v| v.answer).collect()
    }

    /// The examples of the spring, the gap and the press fit open with one limit held and one crossed.
    #[gpui::test]
    fn the_examples_open_with_their_answers(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_spring(cx));
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| answers(s)), [Answer::Crossed, Answer::Held]);
        s.update(cx, |s, cx| s.sample_gap(cx));
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| answers(s)), [Answer::Crossed, Answer::Held]);
        s.update(cx, |s, cx| s.sample_press(cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.page == Page::Check && answers(s).contains(&Answer::Crossed)));
    }

    /// No bearing is built in. With the made-up list open, one that holds is chosen by a click, and the sheet comes to the same
    /// life: (60 000 / 3500)³ / 0.048 = 104 956 h.
    #[gpui::test]
    fn a_bearing_is_chosen_from_the_persons_own_list(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_bearing(cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.bearings.is_none()));
        assert_eq!(s.read_with(cx, |s, _| answers(s)), [Answer::Crossed, Answer::Held]);
        let dir = std::env::temp_dir().join(format!("statics-bearings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A list that is cut is refused with its reason, and none is open then.
        let f = dir.join("mine.csv");
        std::fs::write(&f, &statics::bearings::EXAMPLE[..statics::bearings::EXAMPLE.len() / 2]).unwrap();
        s.update(cx, |s, cx| s.open_bearings(&f, cx));
        assert!(s.read_with(cx, |s, _| s.bearings.is_none() && s.notice.as_ref().unwrap().0.contains("may be cut")));
        std::fs::write(&f, statics::bearings::EXAMPLE).unwrap();
        s.update(cx, |s, cx| s.open_bearings(&f, cx));
        let holds = |s: &Statics| {
            let need = statics::bearings::Need::of(&s.check.as_ref().unwrap().sheet.checks[0]).unwrap();
            statics::bearing_list::table(&need, &s.bearings.as_ref().unwrap().1).unwrap().rows.into_iter().filter(|l| l.say == Say::Holds).collect::<Vec<_>>()
        };
        let first = s.read_with(cx, |s, _| holds(s))[0].clone();
        assert_eq!(first.name, "MADE-UP-1");
        s.update(cx, |s, cx| {
            s.check.as_mut().unwrap().at = Some(0);
            s.take_bearing(0, &first, cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert_eq!(k.sheet.checks[0].given["c"], "60000 N");
            assert!(k.sheet.checks[0].why.contains("mine.csv, line 6"), "{}", k.sheet.checks[0].why);
            let life = k.sheet.judge(0).outs.iter().find(|o| o.id == "life").unwrap().value / 3600.;
            assert!((life - 104956.).abs() < 2., "{life}");
            assert_eq!(answers(s), [Answer::Held, Answer::Held]);
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The list was saved again after it was opened: no number of the list before goes into the sheet, and one that is cut is closed.
    #[gpui::test]
    fn nothing_is_filled_in_from_a_bearing_list_that_changed(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_bearing(cx));
        cx.run_until_parked();
        let dir = std::env::temp_dir().join(format!("statics-bearings-changed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("mine.csv");
        std::fs::write(&f, statics::bearings::EXAMPLE).unwrap();
        s.update(cx, |s, cx| s.open_bearings(&f, cx));
        let first = |s: &Statics| {
            let need = statics::bearings::Need::of(&s.check.as_ref().unwrap().sheet.checks[0]).unwrap();
            statics::bearing_list::table(&need, &s.bearings.as_ref().unwrap().1).unwrap().rows.into_iter().find(|l| l.say == Say::Holds).unwrap()
        };
        let sheet = |s: &Statics| s.check.as_ref().unwrap().sheet.to_text();
        let (old, before) = s.read_with(cx, |s, _| (first(s), sheet(s)));
        // Another length, as the clock of a disk may not tell two writes apart.
        std::fs::write(&f, statics::bearings::EXAMPLE.replace("MADE-UP-1,", "MADE-UP-ONE,")).unwrap();
        s.update(cx, |s, cx| s.take_bearing(0, &old, cx));
        s.read_with(cx, |s, _| {
            assert_eq!(sheet(s), before, "a row of the list before went into the sheet");
            let (text, good) = s.notice.clone().unwrap();
            assert!(!good && text.contains("mine.csv changed on disk.") && text.contains("Nothing was filled in."), "{text}");
        });
        let new = s.read_with(cx, |s, _| first(s));
        assert_eq!(new.name, "MADE-UP-ONE");
        s.update(cx, |s, cx| s.take_bearing(0, &new, cx));
        assert_eq!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().sheet.checks[0].given["c"].clone()), "60000 N");
        assert_eq!(s.read_with(cx, |s, _| s.notice.clone()), Some(("The numbers of MADE-UP-ONE are filled in from mine.csv.".into(), true)));
        // Nobody presses anything: the clock sees it too.
        std::fs::write(&f, &statics::bearings::EXAMPLE[..statics::bearings::EXAMPLE.len() / 2]).unwrap();
        for _ in 0..2 {
            cx.executor().advance_clock(quarter_kit::inputs::EVERY);
            cx.run_until_parked();
            assert!(s.read_with(cx, |s, _| s.bearings.is_none()), "the list before is still offered");
        }
        let text = s.read_with(cx, |s, _| s.notice.clone().unwrap().0);
        assert!(text.contains("may be cut") && text.contains("The bearing list is closed. Numbers that you filled in from it before stay in your sheet as they were."), "{text}");
        // The mistake is corrected and the list is saved again.
        std::fs::write(&f, statics::bearings::EXAMPLE).unwrap();
        for _ in 0..2 {
            cx.executor().advance_clock(quarter_kit::inputs::EVERY);
            cx.run_until_parked();
        }
        assert!(s.read_with(cx, |s, _| s.bearings.as_ref().is_some_and(|b| b.1 == statics::bearings::EXAMPLE)), "the corrected list is not read");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The boxes of the material are not on the page of a calculation. It says where they are, and a press goes there.
    #[gpui::test]
    fn a_calculation_without_a_material_leads_to_its_page(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        cx.simulate_resize(gpui::size(gpui::px(1360.), gpui::px(900.)));
        let beam = |s: &gpui::Entity<Statics>, cx: &mut gpui::VisualTestContext, made: statics::sheet::Made| {
            s.update(cx, |s, cx| s.check_change(cx, |k| {
                k.sheet.made = made;
                k.sheet.checks = vec![statics::sheet::Check::new("beam")];
                k.at = Some(0);
            }));
            cx.run_until_parked();
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
        };
        s.update(cx, |s, cx| s.new_check(cx));
        beam(&s, cx, statics::sheet::Made::default());
        let go = cx.debug_bounds("to-material").expect("nothing leads to the material");
        cx.simulate_click(go.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(k.at.is_none() && k.sheet.checks.len() == 1, "the press did not go to Part and material");
            assert_eq!(k.sheet.material_lacks(0).as_deref(), Some("Enter a material."));
        });
        beam(&s, cx, statics::sheet::Made::known(0));
        assert!(cx.debug_bounds("to-material").is_none(), "the material is there");
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().sheet.material_lacks(0).is_none()));
    }

    /// A part number and a revision that went back are told on the page of BOMs.
    #[gpui::test]
    fn a_number_that_went_back_is_told_in_the_window(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("old.csv"), dir.join("new.csv"));
        std::fs::write(&a, "Part Number,Rev\nBRK-100-03,A\nP1,A.2\n").unwrap();
        std::fs::write(&b, "Part Number,Rev\nBRK-100-02,A\nP1,A.1\n").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.page = Page::Lists;
            s.compare_lists(&a, &b, cx);
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
        let kinds = s.read_with(cx, |s, _| s.lists.as_ref().unwrap().2.warnings.iter().map(|w| w.kind.clone()).collect::<Vec<_>>());
        assert_eq!(kinds, ["part_number_went_back", "revision_went_back"]);
    }

    /// BOMs are compared away from the window: it stays free meanwhile, a second pair takes the place of the first, and a
    /// comparison that was stopped shows nothing. Of a long answer a part is drawn, with a button for more.
    #[gpui::test]
    fn boms_are_compared_away_from_the_window(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-bom-job-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let put = |name: &str, qty: usize, n: usize| {
            let f = dir.join(name);
            std::fs::write(&f, (0..n).fold("Part Number,Qty\n".to_string(), |t, i| t + &format!("P{i},{qty}\n"))).unwrap();
            f
        };
        let (a, b, other) = (put("old.csv", 1, 700), put("new.csv", 2, 700), put("other.csv", 3, 1));
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.page = Page::Lists;
            s.compare_lists(&a, &b, cx);
            assert!(s.comparing.is_some() && s.lists.is_none(), "it is not done in the call");
            s.stop_lists(cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(s.lists.is_none() && s.comparing.is_none());
            assert!(s.notice.as_ref().unwrap().0.contains("not compared"));
        });
        s.update(cx, |s, cx| {
            s.compare_lists(&a, &other, cx);
            s.compare_lists(&a, &b, cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let (_, newer, r) = s.lists.as_ref().expect("compared");
            assert_eq!((newer.as_str(), r.report.changed.len(), s.lists_shown), ("new.csv", 700, 500));
            assert!(s.comparing.is_none() && s.notice.is_none());
        });
        assert!(cx.debug_bounds("lists-more").is_some(), "the rest is a press away");
        s.update(cx, |s, cx| s.compare_lists(&a, &dir.join("gone.csv"), cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("gone.csv")), "{:?}", s.notice);
            assert_eq!(s.lists.as_ref().unwrap().1, "new.csv", "what was there stays");
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Every calculation that the window can add stands in its report with its source and what it leaves out.
    #[gpui::test]
    fn the_report_of_the_window_names_every_source(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.new_check(cx));
        for kind in statics::sheet::KINDS {
            s.update(cx, |s, cx| s.check_change(cx, |k| {
                k.sheet.checks.push(statics::sheet::Check::new(kind));
                k.at = Some(k.sheet.checks.len() - 1);
            }));
            cx.run_until_parked();
        }
        let page = s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            quarter_report::page::page(&super::fresh_report(&k.sheet, &k.folder, None))
        });
        assert_eq!(page.matches("Source of the method:").count(), statics::sheet::KINDS.len());
    }

    /// Job 48 in the window: the sheet is kept as the earlier run, the bearings become those of another maker, and the page says
    /// that the largest gap went from FAIL to PASS (0.99 and 0.85 mm, by hand in statics/tests/again.rs). Then against a file.
    #[gpui::test(iterations = 10)]
    fn a_sheet_is_held_against_its_earlier_run(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_sheet(statics::sample::STACK, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.check_mark(cx));
        s.update(cx, |s, cx| s.check_change(cx, |k| [1, 3].into_iter().for_each(|n| k.sheet.checks[0].chain[n].minus = "0.05".into())));
        cx.run_until_parked();
        let seen = |s: &Statics| {
            let k = s.check.as_ref().unwrap();
            assert!(s.check_again(k).is_some());
            let (_, old, was) = k.before.as_ref().unwrap();
            let r = statics::again::compare(old, was, &k.sheet, k.now.as_ref().unwrap());
            (r.headline(), r.lines()[0].clone())
        };
        let (head, first) = s.read_with(cx, |s, _| seen(s));
        assert_eq!(head, "2 changes between the two runs. 1 verdict changed with it.");
        assert!(first.contains("largest gap") && first.contains("before: FAIL, 0.99 mm") && first.contains("now: PASS, 0.85 mm"), "{first}");
        let file = std::env::temp_dir().join(format!("statics-earlier-{}-{:?}.check", std::process::id(), std::thread::current().id()));
        std::fs::write(&file, statics::sample::STACK.replace("[limit most] = 0.9 mm", "[limit most] = 0.8 mm")).unwrap();
        s.update(cx, |s, cx| s.check_against(&file, cx));
        cx.run_until_parked();
        std::fs::remove_file(&file).unwrap();
        let (head, first) = s.read_with(cx, |s, _| seen(s));
        assert!(head.starts_with("3 changes") && first.ends_with("The limit asks for less than before."), "{head} {first}");
        // A file that is not there changes nothing, and says so.
        s.update(cx, |s, cx| s.check_against(&file, cx));
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().before.is_some() && s.notice.is_some()));
    }

    /// Both kinds of Compare go to Part and material, also from a calculation, and its boxes are there to type in.
    #[gpui::test]
    fn compare_shows_part_and_material_with_its_boxes(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let titled = |s: &Statics| s.check.as_ref().unwrap().boxes.contains_key("title");
        s.update(cx, |s, cx| s.sample_sheet(statics::sample::STACK, cx));
        cx.run_until_parked();
        assert!(!s.read_with(cx, |s, _| titled(s)), "it opens on the calculation");
        s.update(cx, |s, cx| s.check_mark(cx));
        assert!(s.read_with(cx, |s, _| titled(s)));
        let file = std::env::temp_dir().join(format!("statics-boxes-{}.check", std::process::id()));
        std::fs::write(&file, statics::sample::STACK).unwrap();
        s.update(cx, |s, cx| s.sample_sheet(statics::sample::STACK, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.check_against(&file, cx));
        std::fs::remove_file(&file).unwrap();
        assert!(s.read_with(cx, |s, _| titled(s)));
    }

    /// "Check this part…" pressed again, after something was typed, goes back to that sheet with what was typed.
    #[gpui::test]
    fn check_this_part_keeps_the_changed_sheet_of_the_part(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-same-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("arm.stl");
        std::fs::write(&part, statics::sample::arm(125.)).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            s.check.as_mut().unwrap().sheet.title = "Arm, 40 kN".into();
            s.page = Page::Home;
            s.check_part(&part, cx);
            s.check_part(&part, cx);
        });
        std::fs::remove_dir_all(&dir).unwrap();
        s.read_with(cx, |s, _| assert!(s.page == Page::Check && s.check.as_ref().unwrap().sheet.title == "Arm, 40 kN"));
    }

    /// Save pressed before the part was read: it is not said to have changed, and the sheet is to be saved once more.
    #[gpui::test]
    fn a_new_sheet_saved_while_its_part_is_read_takes_the_part(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-early-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (part, bytes) = (dir.join("arm.stl"), statics::sample::arm(125.));
        std::fs::write(&part, &bytes).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.check_part(&part, cx);
            s.check_save(cx);
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(matches!(k.now, Some(statics::sheet::Now::Same(_))), "not said to have changed");
            assert_eq!(k.sheet.part.as_ref().unwrap().sha256, quarter_report::sha256(&bytes));
            assert!(k.is_dirty(), "the file does not have it yet");
        });
    }

    /// A sheet that the window makes has the sizes of its part, as `statics check --keep-sizes` writes them. So when the part is
    /// another one later, it is said what moved. The arm is 125 mm long and then 110 mm.
    #[gpui::test]
    fn the_window_keeps_the_sizes_of_the_part_and_names_what_moved(cx: &mut gpui::TestAppContext) {
        use statics::sheet::{Now, Sheet};
        let dir = std::env::temp_dir().join(format!("statics-keeps-sizes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (part, bytes, shorter) = (dir.join("arm.stl"), statics::sample::arm(125.), statics::sample::arm(110.));
        std::fs::write(&part, &bytes).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.check_save(cx));
        cx.run_until_parked();
        let text = std::fs::read(dir.join("arm.stl.check")).unwrap();
        let kept = Sheet::read(&text).unwrap();
        assert_eq!(kept.sizes().map(|m| m.of.clone()), Some(quarter_report::sha256(&bytes)), "the saved file has the sizes");
        // Another part under the same name: what moved is told, and nothing is confirmed by itself.
        std::fs::write(&part, &shorter).unwrap();
        s.update(cx, |s, cx| s.open_check(&dir.join("arm.stl.check"), cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(matches!(k.now, Some(Now::Changed(_))));
            assert!(k.sheet.part_change(k.now.as_ref().unwrap()).is_some_and(|c| !c.moved.is_empty()), "what moved is named");
        });
        // The person says that the dimensions still hold: the sheet is of the new file, and has the sizes of the new one.
        s.update(cx, |s, cx| s.check_change(cx, super::Checked::confirm));
        std::fs::remove_dir_all(&dir).unwrap();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(matches!(k.now, Some(Now::Same(_))));
            assert_eq!(k.sheet.sizes().map(|m| m.of.clone()), Some(quarter_report::sha256(&shorter)));
        });
    }

    /// A stack with temperatures has its boxes in the window, and a material that is taken out leaves nothing that passes.
    #[gpui::test(iterations = 10)]
    fn a_stack_with_temperatures_opens_with_its_boxes(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_sheet(include_str!("../../statics/samples/stack-temperature.check"), cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(["0 cold", "0 hot", "0 row 0 grows", "0 row 1 at"].iter().all(|b| k.boxes.contains_key(*b)));
            let j = k.sheet.judge(0);
            assert!(j.verdicts[1].answer == Answer::Crossed && j.notes.rows.is_some_and(|r| r.of_sizes()));
        });
        s.update(cx, |s, cx| s.check_change(cx, |k| k.sheet.checks[0].chain[1].grows.clear()));
        cx.run_until_parked();
        s.read_with(cx, |s, _| assert!(s.check.as_ref().unwrap().sheet.judge(0).verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_)))));
    }

    /// The examples of round 3 open on what failed, and each load case stands under its results.
    #[gpui::test(iterations = 10)]
    fn the_new_calculations_open_with_their_answers(cx: &mut gpui::TestAppContext) {
        use statics::sample::*;
        let (s, cx) = window(cx);
        for (text, crossed) in [(LINE, 1), (TIRED, 1), (CASES, 1), (PULL, 1), (WIND, 0), (BOLTS, 0)] {
            s.update(cx, |s, cx| s.sample_sheet(text, cx));
            cx.run_until_parked();
            s.read_with(cx, |s, _| {
                let k = s.check.as_ref().unwrap();
                let j = k.sheet.judge(0);
                assert_eq!(j.verdicts.iter().filter(|v| v.answer == Answer::Crossed).count(), crossed, "{}", k.sheet.title);
                assert!(j.verdicts.iter().any(|v| v.answer == Answer::Held));
                assert_eq!(j.notes.rows.map_or(0, |r| r.lines().len()), if text == CASES { 3 } else if text == BOLTS { 4 } else { 0 });
            });
        }
    }

    /// The wall of a bracket and a joint that slips are chosen in the window like in the file, and the new boxes are there.
    #[gpui::test]
    fn the_wall_and_the_joint_that_slips_are_in_the_form(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_sheet(statics::sample::BOLTS, cx));
        cx.run_until_parked();
        let of = |s: &Statics, what: &str| s.check.as_ref().unwrap().sheet.judge(0).verdicts.into_iter().find(|v| v.what.starts_with(what)).unwrap().answer;
        let plate = |s: &Statics| of(s, "Safety factor, bending of the plate");
        s.read_with(cx, |s, _| assert_eq!(plate(s), Answer::Held));
        s.update(cx, |s, cx| s.check_change(cx, |k| {
            k.sheet.checks[0].given.insert("slip_by", "1".into());
            k.sheet.checks[0].limits.insert("bear", "1".into());
        }));
        cx.run_until_parked();
        // The boxes of the hole are empty. They hold back the hole, and not the bolt or the bending of the plate.
        s.read_with(cx, |s, _| {
            assert!(matches!(of(s, "Safety factor, bearing and tear-out at the hole"), Answer::NotChecked(w) if w.contains("Thinnest plate")));
            assert_eq!((of(s, "Safety factor, bolt proof load"), plate(s)), (Answer::Held, Answer::Held));
        });
        s.update(cx, |s, cx| s.check_change(cx, |k| _ = k.sheet.checks[0].given.insert("pry_wall", "0".into())));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(["0 cut_t", "0 cut_su", "0 cut_h", "0 cut_e", "0 limit cut", "0 limit both", "0 limit bear"].iter().all(|b| s.check.as_ref().unwrap().boxes.contains_key(*b)));
            // Without the wall the prying is not known. It bends the plate and pulls on the bolt, so both name the wall, and the hole still names its own box.
            assert!(matches!(of(s, "Safety factor, bearing and tear-out at the hole"), Answer::NotChecked(w) if w.contains("Thinnest plate")));
            assert!(matches!(plate(s), Answer::NotChecked(w) if w.contains("Plate: which way the wall runs") && !w.contains("Thinnest plate")));
            assert!(matches!(of(s, "Safety factor, bolt proof load"), Answer::NotChecked(w) if w.contains("Plate: which way the wall runs")));
        });
        s.update(cx, |s, cx| s.check_change(cx, |k| _ = k.sheet.checks[0].given.insert("slip_by", "0".into())));
        cx.run_until_parked();
        s.read_with(cx, |s, _| assert!(matches!(plate(s), Answer::NotChecked(w) if w.contains("Plate: which way the wall runs"))));
    }
}

#[cfg(test)]
mod draft_tests {
    use std::path::Path;

    use crate::state::Statics;

    fn keeping<'a>(cx: &'a mut gpui::TestAppContext, drafts: &Path, file: &Path) -> (gpui::Entity<Statics>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| {
            s.drafts.dir = Some(drafts.into());
            s.open_check(file, cx);
        });
        cx.run_until_parked();
        (s, cx)
    }

    fn title(s: &gpui::Entity<Statics>, cx: &mut gpui::VisualTestContext) -> (String, String) {
        s.read_with(cx, |s, _| (s.check.as_ref().unwrap().sheet.title.clone(), s.notice.clone().map(|n| n.0).unwrap_or_default()))
    }

    /// A title typed into a sheet and not saved comes back after a window that went without a question. The file is not
    /// touched, and when it changed meanwhile that is said and the first Save does not write over it.
    #[gpui::test]
    fn a_typed_sheet_comes_back_after_a_crash(cx0: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (file, drafts) = (dir.join("bracket.check"), dir.join("kept"));
        let was = statics::sheet::Sheet { title: "Bracket".into(), ..Default::default() }.to_text();
        std::fs::write(&file, &was).unwrap();
        {
            let (s, cx) = keeping(cx0, &drafts, &file);
            // The box for the name of the sheet, typed into as a person does.
            let name = s.read_with(cx, |s, cx| s.check.as_ref().unwrap().inputs().find(|i| i.read(cx).text() == "Bracket").cloned().expect("the box of the title"));
            name.update(cx, |i, cx| i.set_by_automation("Bracket, 40 kN", cx));
            cx.run_until_parked();
            cx.executor().advance_clock(std::time::Duration::from_millis(1500));
            cx.run_until_parked();
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        {
            let (s, cx) = keeping(cx0, &drafts, &file);
            let (t, said) = title(&s, cx);
            assert_eq!(t, "Bracket, 40 kN");
            assert!(said.contains("is back") && !said.contains("changed on disk"), "{said}");
            assert!(s.read_with(cx, |s, cx| s.close_question(cx).is_some()), "it is still not saved");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), was, "nothing was written to the file");
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        let other = statics::sheet::Sheet { title: "Another".into(), ..Default::default() }.to_text();
        std::fs::write(&file, &other).unwrap();
        let (s, cx) = keeping(cx0, &drafts, &file);
        let (t, said) = title(&s, cx);
        assert_eq!(t, "Bracket, 40 kN");
        assert!(said.contains("changed on disk"), "{said}");
        s.update(cx, |s, cx| s.check_save(cx));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), other, "the first Save asks");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod first_run_tests {
    use quarter_report::limits::Answer;

    use crate::state::{Page, Statics};

    /// A calculation goes onto a sheet with what was typed into it, and brings no material and no limit that nobody entered.
    #[gpui::test]
    fn a_calculation_is_added_to_a_sheet_with_its_inputs(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        assert_eq!(statics::sums::SUMS[0].id, "beam");
        s.update(cx, |s, cx| s.boxes[&(0, "l")].update(cx, |b, cx| b.set_by_automation("321 mm", cx)));
        for n in 1..=2 {
            s.update(cx, |s, cx| s.sum_to_sheet(cx));
            cx.run_until_parked();
            s.read_with(cx, |s, _| {
                let k = s.check.as_ref().unwrap();
                assert!(s.page == Page::Check && k.sheet.checks.len() == n && k.at == Some(n - 1), "the second one joins the first");
                let ch = &k.sheet.checks[n - 1];
                assert!(ch.kind == "beam" && ch.given["l"] == "321 mm" && k.sheet.made.name.is_empty());
                // Each limit has a box, and an empty box is no limit.
                assert!(ch.limits.values().all(|l| l.is_empty()), "{:?}", ch.limits);
            });
        }
    }

    /// The first ten minutes of a new person: one press on the start page opens the worked example with its FAIL, one number
    /// makes it hold, and Save report writes a page that still says what nobody checked.
    #[gpui::test]
    fn the_worked_example_goes_from_the_start_page_to_a_saved_report(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        cx.run_until_parked();
        let press = cx.debug_bounds("start-example").expect("the start page offers the worked example");
        cx.simulate_click(press.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("guide").is_some(), "the example says what to try");
        let bend = |s: &Statics| s.check.as_ref().unwrap().sheet.judge(0).verdicts.into_iter().find(|v| v.what == "Deflection").unwrap();
        s.read_with(cx, |s, _| {
            assert!(s.page == Page::Check && s.check.as_ref().unwrap().at == Some(0), "it opens on what failed");
            assert_eq!(bend(s).answer, Answer::Crossed);
            assert!((bend(s).value.unwrap() - 1.423).abs() < 0.001, "{:?}", bend(s).value);
        });
        let height = s.read_with(cx, |s, _| s.check.as_ref().unwrap().boxes["0 h"].clone());
        height.update(cx, |i, cx| i.set_by_automation("60 mm", cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert_eq!(bend(s).answer, Answer::Held);
            assert!((bend(s).value.unwrap() - 0.899).abs() < 0.001, "{:?}", bend(s).value);
        });
        let dir = std::env::temp_dir().join(format!("statics-first-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join("arm.html");
        s.update(cx, |s, cx| s.check_report(super::As::Page, cx));
        cx.run_until_parked();
        let name = to.clone();
        cx.simulate_new_path_selection(move |_| Some(name));
        cx.run_until_parked();
        let page = std::fs::read_to_string(&to).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(page.contains("Arm of a small crane") && page.contains("Not checked"));
        let said = s.read_with(cx, |s, _| s.notice.clone().unwrap());
        assert!(said.1 && said.0.starts_with("Saved ") && quarter_kit::report::saved_for(&said.0).is_some(), "the notice has the Open button: {said:?}");
    }
}

#[cfg(test)]
mod part_again_tests {
    use std::path::{Path, PathBuf};

    use quarter_kit::report::As;
    use statics::sheet::Now;

    use crate::state::{Page, Statics};

    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-again-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes a file with this time, whatever the clock of the disk can tell apart.
    fn put(file: &Path, bytes: &[u8], at: std::time::SystemTime) {
        std::fs::write(file, bytes).unwrap();
        std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
    }

    fn now(s: &gpui::Entity<Statics>, cx: &mut gpui::VisualTestContext) -> Option<Now> {
        cx.run_until_parked();
        s.read_with(cx, |s, _| s.check.as_ref().unwrap().now.clone())
    }

    /// The CAD program writes the part again while its sheet is open. The page kept its PASS, and only the report said that the
    /// part had changed.
    #[gpui::test]
    fn the_page_follows_a_part_that_was_exported_again(cx: &mut gpui::TestAppContext) {
        let dir = folder("export");
        let part = dir.join("arm.stl");
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::write(&part, statics::sample::arm(125.)).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        assert!(matches!(now(&s, cx), Some(Now::Same(_))));
        put(&part, &statics::sample::arm(110.), later);
        s.update(cx, |s, cx| s.go_to(Page::Check, cx));
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().now.is_none()), "nothing is said of it until it is read");
        let is = now(&s, cx).unwrap();
        assert!(matches!(is, Now::Changed(_)));
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().sheet.against(&is).is_some()));
        // With the time of before only the report can see it, and the page follows the report.
        put(&part, &statics::sample::arm(125.), later);
        s.update(cx, |s, cx| s.check_report(As::Text, cx));
        assert!(matches!(now(&s, cx), Some(Now::Same(_))), "the page says something else than the report");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The part was half written when its sheet was made. The report found it whole, said that nobody has confirmed the
    /// dimensions for it, and then the page took it by itself and said PASS.
    #[gpui::test]
    fn a_part_that_could_not_be_read_at_first_waits_for_a_word(cx: &mut gpui::TestAppContext) {
        let dir = folder("half");
        let (part, whole) = (dir.join("arm.stl"), statics::sample::arm(125.));
        std::fs::write(&part, &whole[..whole.len() / 2]).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        assert!(matches!(now(&s, cx), Some(Now::Not(_))), "half a file is no part");
        put(&part, &whole, std::time::SystemTime::now() + std::time::Duration::from_secs(5));
        s.update(cx, |s, cx| s.check_report(As::Text, cx));
        assert!(matches!(now(&s, cx), Some(Now::Changed(_))), "the page took a part that the report had not");
        s.update(cx, |s, cx| s.check_change(cx, super::Checked::confirm));
        assert!(matches!(now(&s, cx), Some(Now::Same(_))), "one press is enough");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The same sheet comes back after a crash, and by then its part is whole.
    #[gpui::test]
    fn a_sheet_that_comes_back_does_not_take_a_part_that_it_never_read(cx: &mut gpui::TestAppContext) {
        use statics::sheet::{About, Sheet};
        let dir = folder("back");
        let (part, kept) = (dir.join("arm.stl"), dir.join("kept"));
        std::fs::write(&part, statics::sample::arm(125.)).unwrap();
        let typed = Sheet { title: "Arm, 40 kN".into(), part: Some(About { file: "arm.stl".into(), sha256: String::new() }), ..Sheet::default() };
        quarter_kit::drafts::keep(&kept, &dir.join("arm.stl.check"), &typed.to_text(), "").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.drafts.dir = Some(kept);
            s.check_part(&part, cx);
        });
        assert!(matches!(now(&s, cx), Some(Now::Changed(_))), "nobody has confirmed the dimensions");
        assert_eq!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().sheet.title.clone()), "Arm, 40 kN");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The place beside the part cannot be written. Another one is asked for, and there the sheet looks for its part.
    #[gpui::test]
    fn a_sheet_that_cannot_be_written_beside_its_part_asks_for_another_place(cx: &mut gpui::TestAppContext) {
        let dir = folder("place");
        let closed = dir.join("closed");
        std::fs::create_dir_all(&closed).unwrap();
        let (part, to) = (closed.join("arm.stl"), dir.join("arm.stl.check"));
        std::fs::write(&part, statics::sample::arm(125.)).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        cx.run_until_parked();
        std::fs::remove_dir_all(&closed).unwrap();
        s.update(cx, |s, cx| {
            s.check.as_mut().unwrap().sheet.title = "Arm, 40 kN".into();
            s.check_save(cx);
        });
        assert!(cx.did_prompt_for_new_path(), "the sheet cannot be saved anywhere");
        let at = to.clone();
        cx.simulate_new_path_selection(move |_| Some(at));
        assert!(matches!(now(&s, cx), Some(Now::Not(_))), "its part is not there");
        assert!(std::fs::read_to_string(&to).unwrap().contains("Arm, 40 kN"));
        s.read_with(cx, |s, _| {
            assert!(!s.check.as_ref().unwrap().is_dirty());
            assert!(s.notice.as_ref().is_some_and(|n| n.0.contains("put arm.stl beside the sheet")), "{:?}", s.notice);
        });
        std::fs::write(dir.join("arm.stl"), statics::sample::arm(125.)).unwrap();
        s.update(cx, |s, cx| s.go_to(Page::Check, cx));
        assert!(matches!(now(&s, cx), Some(Now::Same(_))), "the part was put beside it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Somebody else made the sheet of this part meanwhile. It is not written over, and another name can be given.
    #[gpui::test]
    fn a_sheet_whose_name_is_taken_asks_for_another_one(cx: &mut gpui::TestAppContext) {
        let dir = folder("taken");
        let (part, taken) = (dir.join("arm.stl"), dir.join("arm.stl.check"));
        std::fs::write(&part, statics::sample::arm(125.)).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        cx.run_until_parked();
        std::fs::write(&taken, "theirs").unwrap();
        s.update(cx, |s, cx| s.check_save(cx));
        assert!(cx.did_prompt_for_new_path(), "no other name can be given");
        let mine = dir.join("mine.check");
        let at = mine.clone();
        cx.simulate_new_path_selection(move |_| Some(at));
        cx.run_until_parked();
        assert!(mine.is_file());
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "theirs");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod files_tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use quarter_kit::inputs::{EVERY, Inputs, Look, Moved};
    use quarter_kit::report::As;
    use quarter_report::limits::Answer;
    use statics::sample::SHEET;
    use statics::sheet::{About, Now, Sheet};

    use super::{Fresh, Held, OwnFile, Why, fresh_file, moved_since, names_left, own_file, put_text, sha256};
    use crate::state::{Page, Statics, Waits, shut};

    fn changed_under_names(was: &Sheet, now: &Sheet) -> bool {
        !names_left(was, now).is_empty()
    }

    /// The worked example with a height of 60 mm: its arm bends within the limit, and with 50 mm it does not.
    fn holds() -> String {
        SHEET.replace("[h] = 50 mm", "[h] = 60 mm")
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes a file with a time of its own, whatever the clock of the disk can tell apart.
    fn put(file: &Path, bytes: &[u8], later: u64) {
        std::fs::write(file, bytes).unwrap();
        std::fs::File::options().write(true).open(file).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + later)).unwrap();
    }

    /// A window in front.
    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        (s, cx)
    }

    /// One look of the clock.
    fn tick(cx: &mut gpui::VisualTestContext) {
        cx.executor().advance_clock(EVERY);
        cx.run_until_parked();
    }

    /// What the page says of the deflection of the arm, or why it says nothing.
    fn bend(s: &Statics) -> Answer {
        s.check.as_ref().unwrap().judged()[0].verdicts.iter().find(|v| v.what == "Deflection" || v.what == "Result").unwrap().answer.clone()
    }

    fn passes(s: &Statics) -> usize {
        s.check.as_ref().unwrap().judged().iter().flat_map(|j| &j.verdicts).filter(|v| v.answer == Answer::Held).count()
    }

    #[test]
    fn what_a_page_does_after_a_look_at_its_sheet_file() {
        let line = "arm.check changed on disk.";
        let moved = vec![(PathBuf::from("arm.check"), Moved::Changed)];
        let held = |why| Held { changed: line.into(), why };
        assert_eq!(own_file(&Look::Same, None, false), OwnFile::Leave);
        assert_eq!(own_file(&Look::Moving(moved.clone()), None, false), OwnFile::Hold(line.into()));
        // Back as it was after a moment: the answer is gone, so it is asked for again.
        assert_eq!(own_file(&Look::Settled(vec![]), Some(&held(Why::Moving)), false), OwnFile::Read(line.into()));
        assert_eq!(own_file(&Look::Same, Some(&held(Why::Unsaved)), true), OwnFile::Leave);
        assert_eq!(own_file(&Look::Same, Some(&held(Why::Unsaved)), false), OwnFile::Read(line.into()), "what was typed was undone");
        assert_eq!(own_file(&Look::Same, Some(&held(Why::Unread(String::new()))), false), OwnFile::Leave, "not read again and again");
    }

    #[test]
    fn a_sheet_file_is_never_read_over_what_was_typed() {
        let (old, new) = (SHEET.as_bytes().to_vec(), holds().into_bytes());
        let known = sha256(&old);
        let gone = || Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(matches!(fresh_file(Ok(old.clone()), Some(&known), true), Fresh::AsBefore));
        assert!(matches!(fresh_file(Ok(new.clone()), Some(&known), true), Fresh::Unsaved));
        assert!(matches!(fresh_file(Ok(new.clone()), Some(&known), false), Fresh::New(..)));
        assert!(matches!(fresh_file(Ok(new[..new.len() / 2].to_vec()), Some(&known), false), Fresh::Unread(why) if why.starts_with("It could not be read.")));
        assert!(matches!(fresh_file(gone(), Some(&known), false), Fresh::Unread(why) if why.is_empty()));
        assert!(matches!(fresh_file(gone(), Some(&known), true), Fresh::Unsaved));
    }

    #[test]
    fn a_change_under_the_names_of_the_record_is_told() {
        let plain = Sheet::read(SHEET.as_bytes()).unwrap();
        let force = |s: &mut Sheet| _ = s.checks[0].given.insert("f", "700 N".into());
        let mut was = plain.clone();
        (was.by, was.dates[1]) = ("Ben".into(), "2026-12-18".into());
        let mut now = was.clone();
        (now.title, now.prepared) = ("Another".into(), "Ana".into());
        assert!(!changed_under_names(&was, &now), "no input and no limit changed");
        force(&mut now);
        assert!(changed_under_names(&was, &now));
        now.dates[1] = "2026-12-26".into();
        assert!(!changed_under_names(&was, &now), "the date was entered again");
        let mut unsigned = plain.clone();
        force(&mut unsigned);
        assert!(!changed_under_names(&plain, &unsigned), "nobody says that they checked it");
    }

    /// One new date took the warning away for the other name too, which still stood over a load that its person never saw.
    #[test]
    fn each_name_of_the_record_stands_for_itself() {
        let mut was = Sheet::read(SHEET.as_bytes()).unwrap();
        (was.by, was.dates[1]) = ("Ben".into(), "2026-12-18".into());
        (was.approved, was.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        let mut now = was.clone();
        assert!(names_left(&was, &now).is_empty(), "nothing changed");
        _ = now.checks[0].given.insert("f", "700 N".into());
        assert_eq!(names_left(&was, &now), ["Checked by", "Approved by"]);
        now.dates[2] = "2026-12-26".into();
        assert_eq!(names_left(&was, &now), ["Checked by"]);
        now.by = "Dora".into();
        assert!(names_left(&was, &now).is_empty(), "another person stands for it now");
        (now.by, now.approved) = (String::new(), "Cleo".into());
        assert!(names_left(&was, &now).is_empty(), "a name that was taken out says nothing");
        now.dates[2] = was.dates[2].clone();
        assert_eq!(names_left(&was, &now), ["Approved by"]);
    }

    /// A file that another program holds is tried again at each look. One that opened and is no sheet is not.
    #[test]
    fn a_file_that_could_not_be_opened_is_tried_again() {
        use std::io::{Error, ErrorKind};
        let line = "arm.check changed on disk.";
        let held = |why| Held { changed: line.into(), why };
        for dirty in [false, true] {
            assert_eq!(own_file(&Look::Same, Some(&held(Why::Shut("x".into()))), dirty), OwnFile::Read(line.into()));
            assert_eq!(own_file(&Look::Same, Some(&held(Why::Unread("x".into()))), dirty), OwnFile::Leave);
            // Nobody knows whether it is another one, so it is not said to be one, whatever was typed.
            let kept = fresh_file(Err(Error::from(ErrorKind::PermissionDenied)), Some("aa"), dirty);
            assert!(matches!(&kept, Fresh::Shut(why) if why.starts_with("It could not be opened.") && why.ends_with("Statics tries again by itself.")), "{kept:?}");
        }
        assert!(matches!(fresh_file(Ok(b"no sheet".to_vec()), Some("aa"), false), Fresh::Unread(_)));
        // The number that Windows gives for a file that Excel holds has no kind of its own in every version of Rust.
        assert!(shut(&Error::other("held")) && shut(&Error::from(ErrorKind::PermissionDenied)));
        assert!(!shut(&Error::from(ErrorKind::NotFound)) && !shut(&Error::from(ErrorKind::InvalidData)));
    }

    #[test]
    fn a_report_names_the_file_that_changed_since_it_was_made() {
        let dir = folder("made-of");
        let (sheet, part) = (dir.join("arm.check"), dir.join("arm.stl"));
        put(&sheet, b"one", 0);
        let of = [(sheet.clone(), Some(sha256(b"one"))), (part.clone(), None)];
        let seen = Inputs::of([&sheet, &part]);
        assert_eq!(moved_since(&of, seen.clone()), None);
        put(&sheet, b"one", 5);
        assert_eq!(moved_since(&of, seen.clone()), None, "another time and the same bytes");
        // The same time and the same size as at first: only the bytes tell.
        put(&sheet, b"two", 0);
        assert!(moved_since(&of, seen.clone()).is_some_and(|w| w.starts_with("arm.check changed on disk since this result. ")));
        put(&sheet, b"one", 0);
        put(&part, b"back", 0);
        assert!(moved_since(&of, seen.clone()).is_some_and(|w| w.starts_with("arm.stl changed on disk since this result. ")), "a part that was not there at first");
        std::fs::remove_file(&sheet).unwrap();
        assert!(moved_since(&of, seen).is_some_and(|w| w.contains("arm.check could not be read again")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The worked example that holds, as the sheet of a part beside it. Returns the sheet and the part.
    fn with_part(dir: &Path) -> (PathBuf, PathBuf) {
        let (file, part, bytes) = (dir.join("arm.stl.check"), dir.join("arm.stl"), statics::sample::arm(125.));
        let mut sheet = Sheet::read(holds().as_bytes()).unwrap();
        sheet.part = Some(About { file: "arm.stl".into(), sha256: sha256(&bytes) });
        put(&part, &bytes, 0);
        put(&file, sheet.to_text().as_bytes(), 0);
        (file, part)
    }

    /// Under a headline that said Not checked, each calculation still said PASS. The person works in the CAD program, so the
    /// window of Statics is not in front.
    #[gpui::test]
    fn no_card_passes_on_a_part_that_changed_or_is_gone(cx: &mut gpui::TestAppContext) {
        let dir = folder("cards");
        let (file, part) = with_part(&dir);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        assert_eq!(s.read_with(cx, |s, _| passes(s)), 0, "the part is still being read");
        cx.run_until_parked();
        let all = s.read_with(cx, |s, _| passes(s));
        assert!(all > 0 && s.read_with(cx, |s, _| bend(s)) == Answer::Held);
        cx.deactivate_window();
        assert!(!cx.update(|w, _| w.is_window_active()));
        put(&part, &statics::sample::arm(110.), 5);
        tick(cx);
        assert_eq!(s.read_with(cx, |s, _| passes(s)), 0, "it may still be written");
        tick(cx);
        s.read_with(cx, |s, _| {
            assert!(matches!(s.check.as_ref().unwrap().now, Some(Now::Changed(_))));
            assert!(matches!(bend(s), Answer::NotChecked(w) if w == "arm.stl has changed since the dimensions were taken."));
            assert_eq!(passes(s), 0);
        });
        std::fs::remove_file(&part).unwrap();
        tick(cx);
        tick(cx);
        s.read_with(cx, |s, _| {
            assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("Could not read arm.stl")));
            assert_eq!(passes(s), 0);
        });
        put(&part, &statics::sample::arm(125.), 10);
        tick(cx);
        tick(cx);
        assert_eq!(s.read_with(cx, |s, _| passes(s)), all, "the part is back as it was");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The CAD program exported the part while the save dialog stood open. The report was written with the old PASS.
    #[gpui::test]
    fn a_report_is_not_written_when_a_file_changed_behind_the_dialog(cx: &mut gpui::TestAppContext) {
        let dir = folder("dialog");
        let ((file, part), to) = (with_part(&dir), dir.join("report.html"));
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        let save = |cx: &mut gpui::VisualTestContext, meanwhile: &dyn Fn()| {
            s.update(cx, |s, cx| s.check_report(As::Page, cx));
            cx.run_until_parked();
            meanwhile();
            let at = to.clone();
            cx.simulate_new_path_selection(move |_| Some(at));
            cx.run_until_parked();
            s.read_with(cx, |s, _| s.notice.clone().unwrap())
        };
        let (text, good) = save(cx, &|| put(&part, &statics::sample::arm(110.), 5));
        assert!(!good && text.starts_with("Not saved: arm.stl changed on disk since this result."), "{text}");
        assert!(!to.exists());
        assert_eq!(s.read_with(cx, |s, _| passes(s)), 0, "the page follows the part");
        put(&part, &statics::sample::arm(125.), 10);
        s.update(cx, |s, cx| s.check_wake(cx));
        cx.run_until_parked();
        let theirs = std::fs::read_to_string(&file).unwrap().replace("[h] = 60 mm", "[h] = 50 mm");
        let (text, good) = save(cx, &|| put(&file, theirs.as_bytes(), 15));
        assert!(!good && text.starts_with("Not saved: arm.stl.check changed on disk since this result."), "{text}");
        assert!(!to.exists());
        assert_eq!(s.read_with(cx, |s, _| bend(s)), Answer::Crossed);
        let (text, good) = save(cx, &|| ());
        assert!(good && text.starts_with("Saved ") && to.is_file(), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Another program holds a file for a while and lets it go without changing it, which no look at its time and size can tell.
    #[cfg(unix)]
    #[gpui::test]
    fn a_file_that_was_held_is_read_when_it_is_let_go(cx: &mut gpui::TestAppContext) {
        use std::os::unix::fs::PermissionsExt;
        let lock = |f: &Path, to: u32| std::fs::set_permissions(f, std::fs::Permissions::from_mode(to)).unwrap();
        let dir = folder("held");
        let (file, part) = with_part(&dir);
        let (a, b) = (dir.join("old.csv"), dir.join("new.csv"));
        put(&a, b"Part Number,Qty\nP1,1\n", 0);
        put(&b, b"Part Number,Qty\nP1,2\n", 0);
        lock(&a, 0);
        let may = std::fs::File::open(&a).is_ok();
        lock(&a, 0o644);
        if may {
            // The administrator opens every file.
            return std::fs::remove_dir_all(&dir).unwrap();
        }
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.compare_lists(&a, &b, cx);
            s.open_check(&file, cx);
        });
        cx.run_until_parked();
        let all = s.read_with(cx, |s, _| passes(s));
        assert!(all > 0);
        // The sheet and one BOM.
        put(&file, std::fs::read_to_string(&file).unwrap().replace("[h] = 60 mm", "[h] = 50 mm").as_bytes(), 5);
        put(&b, b"Part Number,Qty\nP1,1\n", 5);
        lock(&file, 0);
        lock(&b, 0);
        tick(cx);
        tick(cx);
        let lists = |s: &Statics| s.lists_of.as_ref().unwrap().held.clone();
        let first = s.read_with(cx, |s, _| lists(s)).unwrap();
        s.read_with(cx, |s, _| assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("It could not be opened."))));
        assert!(first.starts_with("new.csv changed on disk. new.csv: "), "{first}");
        s.update(cx, |s, _| s.notice = None);
        tick(cx);
        tick(cx);
        s.read_with(cx, |s, _| {
            assert_eq!(lists(s).as_ref(), Some(&first), "it is not said over and over");
            assert!(s.notice.is_none(), "{:?}", s.notice);
        });
        lock(&file, 0o644);
        lock(&b, 0o644);
        tick(cx);
        s.read_with(cx, |s, _| {
            assert_eq!((bend(s), lists(s)), (Answer::Crossed, None));
            assert_eq!(s.lists.as_ref().unwrap().2.report.changed.len(), 0);
        });
        // The part, with the bytes that it had.
        put(&part, &statics::sample::arm(125.), 5);
        lock(&part, 0);
        tick(cx);
        tick(cx);
        assert!(s.read_with(cx, |s, _| matches!(s.check.as_ref().unwrap().now, Some(Now::Not(_)))));
        lock(&part, 0o644);
        tick(cx);
        assert!(s.read_with(cx, |s, _| matches!(s.check.as_ref().unwrap().now, Some(Now::Same(_)))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// After Stop the page said that the BOMs are compared again by themselves, and they were not.
    #[gpui::test]
    fn a_comparison_that_was_stopped_is_offered_again(cx: &mut gpui::TestAppContext) {
        let dir = folder("stopped");
        let (a, b) = (dir.join("old.csv"), dir.join("new.csv"));
        put(&a, b"Part Number,Qty\nP1,1\n", 0);
        put(&b, b"Part Number,Qty\nP1,1\n", 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.page = Page::Lists;
            s.compare_lists(&a, &b, cx);
        });
        cx.run_until_parked();
        put(&b, b"Part Number,Qty\nP1,2\n", 5);
        s.update(cx, |s, cx| {
            s.lists_wake(cx);
            assert!(s.comparing.is_some(), "it runs by itself");
            s.stop_lists(cx);
        });
        tick(cx);
        s.read_with(cx, |s, _| {
            let l = s.lists_of.as_ref().unwrap();
            assert!(l.waits == Waits::Press && s.comparing.is_none());
            assert_eq!(l.held.as_deref(), Some("new.csv changed on disk. You stopped the comparison."));
        });
        s.update(cx, |s, cx| s.compare_again(cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(s.lists_of.as_ref().unwrap().held.is_none());
            assert_eq!(s.lists.as_ref().unwrap().2.report.changed.len(), 1);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// From an unsaved drawing the Check page could not be reached, and a sheet without a part is started there.
    #[gpui::test]
    fn the_check_tab_opens_from_an_unsaved_drawing(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.sample("bracket", cx);
            s.draw_new(cx);
            s.page = Page::Draw;
        });
        // The second press is no way to the sheet of the part on Inspect either.
        for _ in 0..2 {
            s.update(cx, |s, _| s.notice = None);
            s.update_in(cx, |s, w, cx| s.command("view.check", w, cx));
            s.read_with(cx, |s, _| {
                assert!(s.page == Page::Check && s.check.is_none());
                assert!(s.notice.as_ref().is_some_and(|n| n.0.starts_with("Save the part first") && n.0.contains("Start without a part")), "{:?}", s.notice);
            });
        }
        s.update(cx, |s, cx| s.new_check(cx));
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().sheet.part.is_none()));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_sheet_that_somebody_else_saved_is_read_again_by_itself(cx: &mut gpui::TestAppContext) {
        let dir = folder("sheet");
        let file = dir.join("arm.check");
        put(&file, holds().as_bytes(), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.open_check(&file, cx);
            s.page = Page::Home;
        });
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| bend(s)), Answer::Held);
        put(&file, SHEET.as_bytes(), 5);
        tick(cx);
        // The first look: it may still be written. No answer at all, and nothing is read yet.
        s.read_with(cx, |s, _| {
            assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("arm.check changed on disk")));
            assert_eq!(passes(s), 0);
        });
        tick(cx);
        s.read_with(cx, |s, _| {
            assert_eq!(bend(s), Answer::Crossed);
            assert!(s.page == Page::Home, "the person stays where they are");
        });
        std::fs::remove_file(&file).unwrap();
        tick(cx);
        tick(cx);
        s.read_with(cx, |s, _| {
            assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("arm.check is no longer there")));
            assert_eq!(passes(s), 0);
        });
        put(&file, &holds().as_bytes()[..holds().len() / 2], 10);
        tick(cx);
        tick(cx);
        s.read_with(cx, |s, _| assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("arm.check") && w.contains("could not be read"))));
        put(&file, holds().as_bytes(), 15);
        tick(cx);
        tick(cx);
        assert_eq!(s.read_with(cx, |s, _| bend(s)), Answer::Held);
        // A report that is asked for before the clock has looked is not written of the old sheet.
        put(&file, SHEET.as_bytes(), 20);
        s.update(cx, |s, cx| s.check_report(As::Text, cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("No report was written")), "{:?}", s.notice);
            assert_eq!(bend(s), Answer::Crossed);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn what_was_typed_is_kept_when_the_sheet_file_changes(cx: &mut gpui::TestAppContext) {
        let dir = folder("typed");
        let (file, mine) = (dir.join("arm.check"), dir.join("mine.check"));
        put(&file, holds().as_bytes(), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        s.update(cx, |s, _| s.check.as_mut().unwrap().sheet.title = "Arm, 40 kg".into());
        put(&file, SHEET.as_bytes(), 5);
        s.update(cx, |s, cx| s.check_wake(cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert_eq!(s.check.as_ref().unwrap().sheet.title, "Arm, 40 kg");
            assert!(matches!(bend(s), Answer::NotChecked(w) if w.contains("arm.check changed on disk") && w.contains("not saved")));
            assert_eq!(passes(s), 0);
        });
        s.update(cx, |s, cx| s.check_report(As::Text, cx));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.starts_with("No report was written."))));
        // Save does not write over the other one. Under another name the typed sheet has its answer again.
        s.update(cx, |s, cx| s.check_save(cx));
        assert!(cx.did_prompt_for_new_path());
        let at = mine.clone();
        cx.simulate_new_path_selection(move |_| Some(at));
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SHEET);
        assert!(std::fs::read_to_string(&mine).unwrap().contains("Arm, 40 kg"));
        tick(cx);
        assert_eq!(s.read_with(cx, |s, _| bend(s)), Answer::Held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The names and dates of the record stay, and the save says that the sheet is another one than they stand under.
    #[gpui::test]
    fn a_save_that_changes_a_signed_sheet_says_so(cx: &mut gpui::TestAppContext) {
        let dir = folder("signed");
        let file = dir.join("arm.check");
        let mut signed = Sheet::read(SHEET.as_bytes()).unwrap();
        (signed.by, signed.dates[1]) = ("Ben".into(), "2026-12-18".into());
        put(&file, signed.to_text().as_bytes(), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        let said = |s: &Statics| s.notice.clone().unwrap();
        s.update(cx, |s, cx| {
            _ = s.check.as_mut().unwrap().sheet.checks[0].given.insert("f", "700 N".into());
            s.check_save(cx);
        });
        let (text, good) = s.read_with(cx, |s, _| said(s));
        assert!(!good && text.contains("changed after the names and dates"), "{text}");
        s.update(cx, |s, cx| {
            s.check.as_mut().unwrap().sheet.title = "Arm, again".into();
            s.check_save(cx);
        });
        let (text, good) = s.read_with(cx, |s, _| said(s));
        assert!(good && !text.contains("names and dates"), "{text}");
        assert!(std::fs::read_to_string(&file).unwrap().contains("by = Ben"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The names stay as typed. After a change of an input they are for an earlier result, and one press gives one of them again.
    #[gpui::test]
    fn an_approval_is_given_again_in_one_press_and_only_for_the_result_of_now(cx: &mut gpui::TestAppContext) {
        let dir = folder("approve");
        let (file, part) = with_part(&dir);
        let mut signed = Sheet::read(&std::fs::read(&file).unwrap()).unwrap();
        (signed.by, signed.dates[1]) = ("Ben".into(), "2026-12-18".into());
        (signed.approved, signed.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        put(&file, signed.to_text().as_bytes(), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        let stale = |s: &Statics| {
            let k = s.check.as_ref().unwrap();
            k.sheet.stale(k.now.as_ref().unwrap())
        };
        let about = |s: &mut Statics, cx: &mut gpui::Context<Statics>| {
            s.check.as_mut().unwrap().at = None;
            s.check_boxes(cx);
        };
        s.update(cx, about);
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| stale(s)), [false, false]);
        assert!(cx.debug_bounds("check-sign-approved").is_none());
        // The load is typed on the page of the calculation.
        s.update(cx, |s, cx| {
            s.check.as_mut().unwrap().at = Some(0);
            s.check_boxes(cx);
        });
        let load = s.read_with(cx, |s, _| s.check.as_ref().unwrap().boxes["0 f"].clone());
        load.update(cx, |i, cx| i.set_by_automation("500 N", cx));
        cx.run_until_parked();
        s.update(cx, about);
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| stale(s)), [true, true]);
        assert!(cx.debug_bounds("check-sign-approved").is_some() && cx.debug_bounds("check-sign-checked").is_some(), "the page says so");
        s.update(cx, |s, cx| s.check_sign(1, cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert_eq!(stale(s), [true, false]);
            let k = &s.check.as_ref().unwrap().sheet;
            assert_eq!((k.by.as_str(), k.dates[1].as_str(), k.approved.as_str(), k.dates[2].clone()), ("Ben", "2026-12-18", "Cleo", quarter_report::today()));
        });
        // It is one step.
        s.update(cx, |s, cx| s.check_undo(true, cx));
        assert_eq!(s.read_with(cx, |s, _| (stale(s), s.check.as_ref().unwrap().sheet.dates[2].clone())), ([true, true], "2026-12-19".to_string()));
        // The part is another file now, and the page has not looked at it yet.
        put(&part, &statics::sample::arm(110.), 5);
        s.update(cx, |s, cx| s.check_sign(1, cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("Nothing was entered.")), "{:?}", s.notice);
            assert_eq!((stale(s), s.check.as_ref().unwrap().sheet.dates[2].as_str()), ([true, true], "2026-12-19"));
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// One letter in the date, and Ctrl+Z, gave the old approval to a load that nobody had approved.
    #[test]
    fn a_letter_typed_and_taken_back_approves_nothing() {
        let mut s = Sheet::read(SHEET.as_bytes()).unwrap();
        put_text(&mut s, "approved", "Cleo".into());
        put_text(&mut s, "date approved", "2026-12-19".into());
        assert_eq!(s.stale(&Now::None), [false, false]);
        put_text(&mut s, "0 f", "700 N".into());
        assert_eq!(s.stale(&Now::None), [false, true]);
        for (key, typed, before) in [("date approved", "2026-12-1", "2026-12-19"), ("date approved", "", "2026-12-19"), ("approved", "", "Cleo"), ("approved", "D", "Cleo")] {
            put_text(&mut s, key, typed.into());
            assert_eq!(s.stale(&Now::None), [false, !s.approved.is_empty()], "{key}: {typed}");
            put_text(&mut s, key, before.into());
            assert_eq!(s.stale(&Now::None), [false, true], "{key}: {typed}, and back");
        }
        put_text(&mut s, "0 f", "590 N".into());
        assert_eq!(s.stale(&Now::None), [false, false], "the load that was approved is back");
    }

    /// A sheet from an older Statics does not say what its names were given for. The window saw both results.
    #[gpui::test]
    fn an_older_sheet_that_another_program_changed_does_not_stay_approved(cx: &mut gpui::TestAppContext) {
        let dir = folder("older");
        let file = dir.join("arm.check");
        let mut old = Sheet::read(SHEET.as_bytes()).unwrap();
        (old.approved, old.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        let at = |load: &str| {
            let text = old.to_text();
            assert!(text.contains("[f] = 590 N") && !text.contains("approved for"));
            text.replacen("[f] = 590 N", &format!("[f] = {load}"), 1)
        };
        put(&file, at("590 N").as_bytes(), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open_check(&file, cx));
        cx.run_until_parked();
        let stale = |s: &Statics| s.check.as_ref().unwrap().sheet.stale(&Now::None);
        assert_eq!(s.read_with(cx, |s, _| stale(s)), [false, false]);
        s.update(cx, |s, _| s.drafts.dir = Some(dir.join("kept")));
        // By the clock, and by hand before the clock has looked. Nothing was typed, so the file is read each time. What the page knows
        // of the name is not in the file, so it counts as not saved.
        for (load, later, by_hand) in [("700 N", 5, false), ("710 N", 10, true)] {
            put(&file, at(load).as_bytes(), later);
            if by_hand {
                // Kept for a crash by now, and that does not come back over the new file.
                s.update(cx, |s, _| {
                    let work: Vec<_> = s.check.as_ref().unwrap().work().into_iter().collect();
                    assert_eq!(work.len(), 1);
                    s.drafts.put(work);
                });
                s.update(cx, |s, cx| s.open_check(&file, cx));
                cx.run_until_parked();
            } else {
                tick(cx);
                tick(cx);
            }
            s.read_with(cx, |s, cx| {
                let k = s.check.as_ref().unwrap();
                assert_eq!((k.sheet.checks[0].given["f"].as_str(), stale(s), k.typed(), k.dirty()), (load, [false, true], false, true));
                assert!(s.close_question(cx).is_some(), "the window asks before it closes");
                assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("is for the result before that")), "{:?}", s.notice);
            });
        }
        // Another sheet does not take its place without a question. The next look at the file would have shown the old approval as good.
        s.update(cx, |s, cx| s.new_check(cx));
        assert!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().file.as_deref() == Some(file.as_path()) && stale(s) == [false, true]));
        s.update(cx, |s, cx| s.check_save(cx));
        let kept = Sheet::read(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(kept.stale(&Now::None), [false, true], "the file says it now");
        assert!(s.read_with(cx, |s, cx| s.close_question(cx).is_none()), "and nothing is left to save");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The page knew that a name was for an earlier result, and nobody typed anything. After a crash that page came back over a newer
    /// file, and its PASS was shown for a load that fails.
    #[gpui::test]
    fn a_sheet_kept_only_for_its_names_does_not_come_back_over_its_file(cx0: &mut gpui::TestAppContext) {
        let dir = folder("marked-crash");
        let (file, kept) = (dir.join("arm.check"), dir.join("kept"));
        let mut old = Sheet::read(holds().as_bytes()).unwrap();
        (old.approved, old.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        let at = |load: &str| {
            let text = old.to_text();
            assert!(text.contains("[f] = 590 N") && !text.contains("approved for"));
            text.replacen("[f] = 590 N", &format!("[f] = {load}"), 1)
        };
        let seen = |s: &Statics| {
            let k = s.check.as_ref().unwrap();
            (k.sheet.checks[0].given["f"].clone(), bend(s), k.sheet.stale(&Now::None), k.typed(), k.dirty())
        };
        put(&file, at("590 N").as_bytes(), 0);
        {
            let (s, cx) = window(cx0);
            s.update(cx, |s, cx| {
                s.drafts.dir = Some(kept.clone());
                s.open_check(&file, cx);
            });
            cx.run_until_parked();
            put(&file, at("591 N").as_bytes(), 5);
            for _ in 0..3 {
                tick(cx);
            }
            assert_eq!(s.read_with(cx, |s, _| seen(s)), ("591 N".to_string(), Answer::Held, [false, true], false, true));
            assert_eq!(s.read_with(cx, |s, _| s.drafts.left()), [file.clone()], "kept for a crash");
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        // First the file is as it was at the crash, then a newer one is there.
        for (load, answer, later) in [("591 N", Answer::Held, 5), ("800 N", Answer::Crossed, 10)] {
            put(&file, at(load).as_bytes(), later);
            {
                let (s, cx) = window(cx0);
                s.update(cx, |s, cx| {
                    s.drafts.dir = Some(kept.clone());
                    s.open_check(&file, cx);
                });
                cx.run_until_parked();
                assert_eq!(s.read_with(cx, |s, _| seen(s)), (load.to_string(), answer, [false, true], false, true));
                let told = s.read_with(cx, |s, _| s.notice.clone().unwrap());
                assert!(!told.1 && told.0.contains("is for the result before that") && !told.0.contains("is back"), "{}", told.0);
                // What is kept from here on is of the file that is there now.
                tick(cx);
                cx.update(|w, _| w.remove_window());
            }
            cx0.run_until_parked();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// "Approve again" on the day that stands there already changes only what the name is for. A crash after it took that press for
    /// something the page had added by itself, and dropped it without a word.
    #[gpui::test]
    fn an_approval_given_again_on_the_same_day_comes_back_after_a_crash(cx0: &mut gpui::TestAppContext) {
        let dir = folder("signed-crash");
        let (file, kept) = (dir.join("arm.check"), dir.join("kept"));
        let mut old = Sheet::read(SHEET.as_bytes()).unwrap();
        (old.approved, old.dates[2]) = ("Cleo".into(), quarter_report::today());
        let text = old.to_text();
        let newer = text.replacen("[f] = 590 N", "[f] = 591 N", 1);
        assert!(newer != text && !text.contains("approved for"));
        put(&file, text.as_bytes(), 0);
        let seen = |s: &Statics| {
            let k = s.check.as_ref().unwrap();
            (k.sheet.checks[0].given["f"].clone(), k.sheet.stale(&Now::None), k.sheet.marks[1].is_empty(), k.typed(), k.dirty())
        };
        {
            let (s, cx) = window(cx0);
            s.update(cx, |s, cx| {
                s.drafts.dir = Some(kept.clone());
                s.open_check(&file, cx);
            });
            cx.run_until_parked();
            put(&file, newer.as_bytes(), 5);
            for _ in 0..3 {
                tick(cx);
            }
            assert_eq!(s.read_with(cx, |s, _| seen(s)), ("591 N".to_string(), [false, true], false, false, true));
            s.update(cx, |s, cx| s.check_sign(1, cx));
            cx.run_until_parked();
            tick(cx);
            assert_eq!(s.read_with(cx, |s, _| seen(s)), ("591 N".to_string(), [false, false], false, true, true));
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        {
            let (s, cx) = window(cx0);
            s.update(cx, |s, cx| {
                s.drafts.dir = Some(kept.clone());
                s.open_check(&file, cx);
            });
            cx.run_until_parked();
            assert_eq!(s.read_with(cx, |s, _| seen(s)), ("591 N".to_string(), [false, false], false, true, true));
            assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.contains("is back"))), "it is said");
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        // Another program wrote the file since: that one is shown, and the press was for the result before it.
        put(&file, text.replacen("[f] = 590 N", "[f] = 592 N", 1).as_bytes(), 10);
        let (s, cx) = window(cx0);
        s.update(cx, |s, cx| {
            s.drafts.dir = Some(kept.clone());
            s.open_check(&file, cx);
        });
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| seen(s)), ("592 N".to_string(), [false, true], false, false, true));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.contains("is for the result before that") && !n.0.contains("is back"))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A load that is typed and set back leaves only the word on what the name is for. That sheet came back over a newer file, and its
    /// PASS was shown for a load that fails.
    #[gpui::test]
    fn a_load_that_was_set_back_does_not_come_back_over_a_newer_file(cx0: &mut gpui::TestAppContext) {
        let dir = folder("set-back-crash");
        let (file, kept) = (dir.join("arm.check"), dir.join("kept"));
        let mut old = Sheet::read(holds().as_bytes()).unwrap();
        (old.approved, old.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        let text = old.to_text();
        let newer = text.replacen("[f] = 590 N", "[f] = 800 N", 1);
        assert!(newer != text && !text.contains("approved for"));
        put(&file, text.as_bytes(), 0);
        let seen = |s: &Statics| {
            let k = s.check.as_ref().unwrap();
            (k.sheet.checks[0].given["f"].clone(), bend(s), k.sheet.stale(&Now::None), k.sheet.marks[1].is_empty(), k.dirty())
        };
        {
            let (s, cx) = window(cx0);
            s.update(cx, |s, cx| {
                s.drafts.dir = Some(kept.clone());
                s.open_check(&file, cx);
                s.check.as_mut().unwrap().at = Some(0);
                s.check_boxes(cx);
            });
            cx.run_until_parked();
            let load = s.read_with(cx, |s, _| s.check.as_ref().unwrap().boxes["0 f"].clone());
            for typed in ["591 N", "590 N"] {
                load.update(cx, |i, cx| i.set_by_automation(typed, cx));
                cx.run_until_parked();
            }
            tick(cx);
            assert_eq!(s.read_with(cx, |s, _| seen(s)), ("590 N".to_string(), Answer::Held, [false, false], false, true));
            assert_eq!(s.read_with(cx, |s, _| s.drafts.left()), [file.clone()], "kept for a crash");
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        put(&file, newer.as_bytes(), 5);
        let (s, cx) = window(cx0);
        s.update(cx, |s, cx| {
            s.drafts.dir = Some(kept.clone());
            s.open_check(&file, cx);
        });
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| seen(s)), ("800 N".to_string(), Answer::Crossed, [false, true], false, true));
        let told = s.read_with(cx, |s, _| s.notice.clone().unwrap());
        assert!(!told.1 && told.0.contains("is for the result before that") && !told.0.contains("is back"), "{}", told.0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The version before kept a typed load for a crash, and no word on the approval that stood there. It came back as approved.
    #[gpui::test]
    fn what_an_older_version_kept_for_a_crash_does_not_come_back_as_approved(cx: &mut gpui::TestAppContext) {
        let dir = folder("older-draft");
        let (file, kept) = (dir.join("arm.check"), dir.join("kept"));
        let mut old = Sheet::read(SHEET.as_bytes()).unwrap();
        (old.approved, old.dates[2]) = ("Cleo".into(), "2026-12-19".into());
        let text = old.to_text();
        let typed = text.replacen("[f] = 590 N", "[f] = 700 N", 1);
        assert!(typed != text && !typed.contains("approved for"));
        put(&file, text.as_bytes(), 0);
        quarter_kit::drafts::keep(&kept, &file, &typed, &text).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.drafts.dir = Some(kept.clone());
            s.open_check(&file, cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert_eq!((k.sheet.checks[0].given["f"].as_str(), k.sheet.stale(&Now::None)), ("700 N", [false, true]));
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("is back") && n.0.contains("is for the result before that")), "{:?}", s.notice);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The name was typed while the part was still being read. When that ended, the page said that the result had changed.
    #[gpui::test]
    fn a_name_typed_while_a_new_part_is_read_is_for_that_part(cx: &mut gpui::TestAppContext) {
        let dir = folder("reading");
        let part = dir.join("arm.stl");
        put(&part, &statics::sample::arm(125.), 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.check_part(&part, cx));
        s.update(cx, |s, cx| {
            let k = s.check.as_mut().unwrap();
            assert!(k.now.is_none(), "it is still being read");
            put_text(&mut k.sheet, "by", "Ben".into());
            cx.notify();
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(!k.sheet.part.as_ref().unwrap().sha256.is_empty() && matches!(k.now, Some(Now::Same(_))));
            assert_eq!(k.sheet.stale(k.now.as_ref().unwrap()), [false, false]);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn boms_that_were_saved_again_are_compared_again_by_themselves(cx: &mut gpui::TestAppContext) {
        let dir = folder("boms");
        let (a, b) = (dir.join("old.csv"), dir.join("new.csv"));
        put(&a, b"Part Number,Qty\nP1,1\nP2,1\n", 0);
        put(&b, b"Part Number,Qty\nP1,2\nP2,1\n", 0);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.page = Page::Lists;
            s.compare_lists(&a, &b, cx);
        });
        cx.run_until_parked();
        let seen = |s: &Statics| (s.lists.as_ref().unwrap().2.report.changed.len(), s.lists_of.as_ref().unwrap().held.clone());
        assert_eq!(s.read_with(cx, |s, _| seen(s)), (1, None));
        put(&b, b"Part Number,Qty\nP1,2\nP2,5\n", 5);
        tick(cx);
        assert!(s.read_with(cx, |s, _| seen(s).1.is_some_and(|w| w.contains("new.csv changed on disk"))));
        assert!(cx.debug_bounds("lists-held").is_some(), "the old counts are not shown");
        tick(cx);
        assert_eq!(s.read_with(cx, |s, _| seen(s)), (2, None));
        assert!(cx.debug_bounds("lists-held").is_none());
        std::fs::remove_file(&b).unwrap();
        tick(cx);
        tick(cx);
        assert!(s.read_with(cx, |s, _| seen(s).1.is_some_and(|w| w.contains("new.csv"))));
        assert!(cx.debug_bounds("lists-held").is_some());
        // The window came back: no second look is waited for.
        put(&b, b"Part Number,Qty\nP1,1\nP2,1\n", 10);
        s.update(cx, |s, cx| s.lists_wake(cx));
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| seen(s)), (0, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn check_on_the_draw_page_takes_the_drawn_part(cx: &mut gpui::TestAppContext) {
        let dir = folder("drawn");
        let file = dir.join("new.part");
        std::fs::write(&file, crate::draw::SAMPLES[0].2).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.sample("bracket", cx);
            s.open(file.clone(), cx);
            s.page = Page::Draw;
            s.draw_change(cx, |d| d.doc.name = "Lid".into());
            s.go_to(Page::Check, cx);
        });
        s.read_with(cx, |s, _| {
            assert!(s.page == Page::Draw && s.check.is_none(), "no sheet of the other part");
            assert!(s.notice.as_ref().is_some_and(|n| n.0.starts_with("Save the part first")), "{:?}", s.notice);
        });
        s.update(cx, |s, cx| {
            s.drawing.as_mut().unwrap().dirty = false;
            s.go_to(Page::Check, cx);
        });
        s.read_with(cx, |s, _| assert_eq!(s.check.as_ref().unwrap().sheet.part.as_ref().unwrap().file, "new.part"));
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod bracket_tests {
    use quarter_kit::solid::Pressed;
    use statics::sheet::{Made, Now};

    use super::{As, Checked, example_part, in_mm};
    use crate::state::{Page, Statics};
    use quarter_report::limits::Answer;

    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn margin(k: &Checked) -> Answer {
        k.judged()[0].verdicts.iter().find(|v| v.what == "Safety factor, yield").unwrap().answer.clone()
    }

    /// The job of the app without a file of one's own: a part from the start page, its load, its material, a report that is opened
    /// from the page.
    #[gpui::test]
    fn the_example_bracket_goes_from_the_start_page_to_a_report(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        cx.run_until_parked();
        let press = cx.debug_bounds("start-bracket").expect("the start page offers a bracket");
        cx.simulate_click(press.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("guide").is_some(), "the example says what to do");
        let folder = s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert!(s.page == Page::Check && k.look().is_some(), "the part is shown");
            assert!(matches!(k.now, Some(Now::Same(_))), "{:?}", k.now);
            assert!(!k.is_dirty() && matches!(margin(k), Answer::NotChecked(_)));
            k.folder.clone()
        });
        let load = s.read_with(cx, |s, _| s.check.as_ref().unwrap().boxes["0 f"].clone());
        load.update(cx, |i, cx| i.set_by_automation("1500 N", cx));
        cx.run_until_parked();
        for (steel, want) in [(0, Answer::Crossed), (7, Answer::Held)] {
            s.update(cx, |s, cx| s.check_change(cx, |k| k.sheet.made = Made::known(steel)));
            assert_eq!(s.read_with(cx, |s, _| margin(s.check.as_ref().unwrap())), want);
        }
        assert!(cx.debug_bounds("check-last-report").is_none(), "there is no report yet");
        let to = folder.join("bracket.html");
        s.update(cx, |s, cx| s.check_report(As::Page, cx));
        cx.run_until_parked();
        let name = to.clone();
        cx.simulate_new_path_selection(move |_| Some(name));
        cx.run_until_parked();
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let page = std::fs::read_to_string(&to).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(page.contains("wall-bracket.step") && page.contains("σ = M·c / I") && page.contains("Not checked"));
        assert_eq!(s.read_with(cx, |s, _| s.check.as_ref().unwrap().reported.clone()), Some(to));
        assert!(cx.debug_bounds("check-last-report").is_some(), "the report can be opened after the notice is gone");
    }

    /// The small bracket of Inspect has a file on the Check page, so its faces can be measured there.
    #[gpui::test]
    fn an_example_of_inspect_is_checked_as_a_part(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.sample("bracket", cx);
            s.go_to(Page::Check, cx);
        });
        cx.run_until_parked();
        let folder = s.read_with(cx, |s, _| {
            let k = s.check.as_ref().unwrap();
            assert_eq!(k.sheet.part.as_ref().unwrap().file, "bracket.step");
            assert!(k.look().is_some() && matches!(k.now, Some(Now::Same(_))));
            k.folder.clone()
        });
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Two faces of the arm are pressed: their distance is offered, goes into the box, and Undo takes it out again.
    #[gpui::test]
    fn a_measured_distance_goes_into_a_box(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_bracket(cx));
        cx.run_until_parked();
        let (folder, view) = s.read_with(cx, |s, cx| {
            let k = s.check.as_ref().unwrap();
            (k.folder.clone(), k.look().unwrap().read(cx).view.clone())
        });
        assert!(cx.debug_bounds("measured").is_some() && cx.debug_bounds("measured 0").is_none(), "nothing is pressed yet");
        // The two sides of the bracket, 60 mm apart.
        view.update(cx, |v, cx| {
            let shape = v.layers[0].shape.clone();
            for x in [0_f32, 60.] {
                let face = (0..shape.model.faces.len()).find(|f| shape.model.corners(*f).iter().all(|p| (p[0] - x).abs() < 1e-3)).expect("a side");
                let spot = shape.model.corners(face)[0];
                v.picked.push(Pressed { layer: 0, face: face as u32, spot, surface: quarter_solid::surface(&shape, face) });
            }
            cx.notify();
        });
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let all = view.read_with(cx, |v, _| super::measured(v));
        assert!(all.len() == 1 && in_mm(all[0].1) == "60 mm", "{all:?}");
        assert!(cx.debug_bounds("measured 0").is_some(), "the distance is offered");
        let width = |s: &gpui::Entity<Statics>, cx: &mut gpui::VisualTestContext| s.read_with(cx, |s, cx| {
            let k = s.check.as_ref().unwrap();
            (k.sheet.checks[0].value("b"), k.boxes["0 b"].read(cx).text().to_string())
        });
        s.update(cx, |s, cx| s.check_change(cx, |k| _ = k.sheet.checks[0].given.insert("b", String::new())));
        s.update(cx, |s, cx| s.check_put(0, "b", in_mm(all[0].1), cx));
        assert_eq!(width(&s, cx), ("60 mm".into(), "60 mm".into()));
        s.update(cx, |s, cx| s.check_undo(true, cx));
        assert_eq!(width(&s, cx), (String::new(), String::new()));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_measured_length_is_written_without_empty_digits() {
        for (v, want) in [(60., "60 mm"), (100., "100 mm"), (3.175, "3.175 mm"), (8.999_999_5, "9 mm"), (0.5, "0.5 mm")] {
            assert_eq!(in_mm(v), want);
        }
    }

    /// A file of the person with the name of an example is never written over.
    #[test]
    fn an_example_leaves_a_file_of_the_same_name_alone() {
        let dir = std::env::temp_dir().join(format!("statics-example-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |bytes: &[u8]| example_part(Some(dir.clone()), "wall.step", bytes).unwrap();
        let first = put(b"one");
        assert_eq!(first, dir.join("wall.step"));
        assert_eq!(put(b"one"), first, "it is used again");
        std::fs::write(&first, "mine").unwrap();
        assert_eq!(put(b"one"), dir.join("wall 2.step"));
        assert_eq!(std::fs::read(&first).unwrap(), b"mine");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(example_part(None, "wall.step", b"one").is_err());
    }
}
