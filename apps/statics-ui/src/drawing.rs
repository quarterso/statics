//! The page of a drawing: the sheet of the part in the middle, and beside it its title block, the faces that a datum or a
//! tolerance can stand on, and what the engine says of it. The engine is `statics::partdrawing`, the one of the command
//! `statics part-drawing`, and what is typed here is kept beside the part in the two files that the command reads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Context, Div, Entity, FontWeight, KeyDownEvent, Role, SharedString, Window, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::disk::Watch;
use quarter_kit::drafts::{Work, said, unfiled};
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::plan::{PlanEvent, PlanView};
use quarter_kit::work::{self, Signal};
use quarter_kit::{Kind, button, c, choice, icon, icon_button, message, small_title};
use quarter_model::{Doc, Engine};
use quarter_plan::Plan;
use quarter_report::sha256;
use statics::callouts;
use statics::margins::Say;
use statics::partdrawing::{Feature, Ink, Made, Model, SCALES};
use statics::titleblock::{self, Exported, GAP, Title, is_who};

use crate::state::{Behind, Next, Page, Statics, name_of, opens};

/// The boxes of the title block: the name in the file, the name on the page, and what an empty box says.
const FIELDS: [(&str, &str, &str); 11] = [
    ("part number", "Part number", "Such as BR-10"),
    ("title", "Title", "Such as Bracket"),
    ("revision", "Revision", "A"),
    ("material", "Material", "As on the drawing"),
    ("general tolerance", "General tolerance", "Such as ISO 2768-m"),
    ("drafter", "Drawn by", "Name"),
    ("drafter date", "Date", "2026-12-20"),
    ("checker", "Checked by", "Name"),
    ("checker date", "Date", "2026-12-21"),
    ("approver", "Approved by", "Name"),
    ("approver date", "Date", "2026-12-22"),
];
const REVISION: usize = 2;
const MATERIAL: usize = 3;
/// The three names, each with its date behind it.
const PEOPLE: [usize; 3] = [5, 7, 9];
const SHEETS: [(&str, &str); 5] = [("A4", "A4"), ("A3", "A3"), ("A2", "A2"), ("A1", "A1"), ("A0", "A0")];
const ANGLES: [(&str, &str); 2] = [("third", "Third angle"), ("first", "First angle")];
const CONDITIONS: [(&str, &str); 3] = [("RFS", "None"), ("MMC", "MMC"), ("LMC", "LMC")];
const KINDS: [&str; 12] = ["position", "flatness", "straightness", "perpendicularity", "parallelism", "angularity", "circularity", "cylindricity", "profile of a surface", "profile of a line", "circular runout", "total runout"];

/// What is typed and chosen on the page. A change is one step back.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// By the places of [`FIELDS`].
    pub text: [String; 11],
    /// Empty: the largest standard one that has room.
    pub scale: String,
    pub third: bool,
    pub sheet: String,
    /// Revision, what changed, date, name.
    pub changes: Vec<[String; 4]>,
    /// Its letter, and the feature as a callout names it.
    pub datums: Vec<[String; 2]>,
    /// Its name, and the rest of its line.
    pub tolerances: Vec<[String; 2]>,
    /// The sizes that a person placed: name, and the rest of the line.
    pub sizes: Vec<[String; 2]>,
    /// The section in place of the right view, as its letter and the rest of its line. One at most.
    pub section: Vec<[String; 2]>,
}

impl Default for Form {
    fn default() -> Form {
        Form { text: Default::default(), scale: String::new(), third: true, sheet: "A3".into(), changes: vec![], datums: vec![], tolerances: vec![], sizes: vec![], section: vec![] }
    }
}

/// A change that the file of the title block can hold.
fn is_change(x: &[String; 4]) -> bool {
    let rev = x[0].trim();
    !rev.is_empty() && !rev.contains(':') && !x[1].trim().is_empty() && !x[3].contains(',') && is_who(&x[3], &x[2])
}

impl Form {
    /// What the two files beside the part hold.
    fn read(title: &Title, calls: Option<&str>) -> Result<Form, String> {
        let has = |t: &str| if t == GAP { String::new() } else { t.to_string() };
        let mut text: [String; 11] = Default::default();
        for (to, from) in text.iter_mut().zip([&title.number, &title.title, &title.revision, &title.material, &title.tolerance]) {
            *to = has(from);
        }
        for (at, who) in PEOPLE.into_iter().zip([&title.drafter, &title.checker, &title.approver]) {
            if let Some((name, date)) = who {
                (text[at], text[at + 1]) = (name.clone(), date.clone());
            }
        }
        let mut f = Form { text, scale: title.scale_text.clone(), third: title.third, sheet: title.sheet.clone(), changes: title.changes.iter().map(|x| [x.revision.clone(), x.what.clone(), x.who.1.clone(), x.who.0.clone()]).collect(), ..Form::default() };
        for i in calls.map_or(Ok(vec![]), |t| statics::field::items(t, callouts::HEADER, callouts::END, "callouts"))? {
            let Some((name, rest)) = i.val.split_once(':') else { return Err(format!("line {}: \"{}\" has no name with a colon behind it.", i.line, i.val)) };
            let (name, rest) = (name.trim().to_string(), rest.trim().to_string());
            match i.key.as_str() {
                "datum" => f.datums.push([name, rest.strip_prefix("on ").unwrap_or(&rest).trim().to_string()]),
                "tolerance" => f.tolerances.push([name, rest]),
                "size" => f.sizes.push([name, rest]),
                "section" => f.section.push([name, rest]),
                o => return Err(format!("line {}: \"{o}\" is not known. Known lines: datum, tolerance, size, section.", i.line)),
            }
        }
        Ok(f)
    }

    /// The file of the title block, at this scale. A line that nobody filled in says so.
    pub fn title_text(&self, scale: &str, exported: Option<&Exported>) -> String {
        let line = |i: usize| { let t = self.text[i].trim(); if t.is_empty() { GAP.to_string() } else { t.to_string() } };
        let mut out = format!("{}\npart number = {}\ntitle = {}\nrevision = {}\nmaterial = {}\nscale = {scale}\nprojection = {}\nsheet = {}\ngeneral tolerance = {}\n", titleblock::HEADER, line(0), line(1), line(2), line(3), if self.third { "third" } else { "first" }, self.sheet, line(4));
        for at in PEOPLE.into_iter().filter(|at| is_who(&self.text[*at], &self.text[*at + 1])) {
            out += &format!("{} = {}, {}\n", FIELDS[at].0, self.text[at].trim(), self.text[at + 1].trim());
        }
        for x in self.changes.iter().filter(|x| is_change(x)) {
            out += &format!("change = {}: {}, {}, {}\n", x[0].trim(), x[1].trim(), x[2].trim(), x[3].trim());
        }
        if let Some(e) = exported {
            out += &format!("exported = {}: {}, {}\n", e.revision, e.file, e.sha256);
        }
        out + titleblock::END + "\n"
    }

    /// The file of the callouts. None when there is none.
    pub fn calls_text(&self) -> Option<String> {
        (!self.datums.is_empty() || !self.tolerances.is_empty() || !self.sizes.is_empty() || !self.section.is_empty()).then(|| self.calls())
    }

    fn calls(&self) -> String {
        let mut out = format!("{}\n", callouts::HEADER);
        self.datums.iter().for_each(|d| out += &format!("datum = {}: on {}\n", d[0], d[1]));
        self.tolerances.iter().for_each(|t| out += &format!("tolerance = {}: {}\n", t[0], t[1]));
        self.sizes.iter().for_each(|s| out += &format!("size = {}: {}\n", s[0], s[1]));
        self.section.iter().for_each(|s| out += &format!("section = {}: {}\n", s[0], s[1]));
        out + callouts::END + "\n"
    }

    /// What was begun and is not whole. The file cannot hold it, so it is not saved like that.
    pub fn halves(&self) -> Vec<String> {
        let mut out = vec![];
        for at in PEOPLE {
            let (name, date) = (self.text[at].trim(), self.text[at + 1].trim());
            if (!name.is_empty() || !date.is_empty()) && !is_who(name, date) {
                out.push(format!("{}: a name and a date such as 2026-12-20", FIELDS[at].1));
            }
        }
        for (i, x) in self.changes.iter().enumerate().filter(|x| !is_change(x.1)) {
            let no = if x[3].contains(',') { "the name without a comma" } else { "revision, what changed, a date such as 2026-12-20, and the name" };
            out.push(format!("Change {}: {no}", i + 1));
        }
        out
    }

    /// The lines that say NOT ENTERED on the sheet.
    pub fn gaps(&self) -> Vec<&'static str> {
        (0..5).filter(|i| { let t = self.text[*i].trim(); t.is_empty() || t == GAP }).map(|i| FIELDS[i].1).collect()
    }

    /// The text of a box, by its key: `t.3` a line of the title block, `c.0.2` a word of a change.
    fn slot(&mut self, key: &str) -> Option<&mut String> {
        let mut parts = key.split('.');
        let (what, i) = (parts.next()?, parts.next()?.parse::<usize>().ok()?);
        match what {
            "t" => self.text.get_mut(i),
            "c" => self.changes.get_mut(i)?.get_mut(parts.next()?.parse::<usize>().ok()?),
            _ => None,
        }
    }

    /// Whether a tolerance names this datum.
    fn uses(&self, letter: &str) -> Option<&str> {
        self.tolerances.iter().find(|t| t[1].split(',').filter_map(|p| p.trim().strip_prefix("datum ")).any(|d| d.split(['+', '-']).any(|x| x.trim() == letter))).map(|t| t[0].as_str())
    }

    fn to_json(&self, exported: Option<&Exported>, of: &str) -> String {
        serde_json::json!({"of": of, "text": self.text.to_vec(), "scale": self.scale, "third": self.third, "sheet": self.sheet, "changes": self.changes, "datums": self.datums, "tolerances": self.tolerances, "sizes": self.sizes, "section": self.section, "exported": exported.map(|e| vec![e.revision.clone(), e.file.clone(), e.sha256.clone()])}).to_string()
    }

    /// What was typed last time and not saved: the form, what was exported, and the part it was of.
    fn from_json(text: &str) -> Option<(Form, Option<Exported>, String)> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let words = |k: &str| v[k].as_str().map(str::to_string);
        let all: Vec<String> = serde_json::from_value(v["text"].clone()).ok()?;
        let exported = serde_json::from_value::<Option<[String; 3]>>(v["exported"].clone()).ok()?.map(|[revision, file, sha256]| Exported { revision, file, sha256 });
        // Work that an older version kept has no placed sizes and no section.
        let newer = |k: &str| -> Option<Vec<[String; 2]>> { if v[k].is_null() { Some(vec![]) } else { serde_json::from_value(v[k].clone()).ok() } };
        let (sizes, section) = (newer("sizes")?, newer("section")?);
        let form = Form { text: all.try_into().ok()?, scale: words("scale")?, third: v["third"].as_bool()?, sheet: words("sheet")?, changes: serde_json::from_value(v["changes"].clone()).ok()?, datums: serde_json::from_value(v["datums"].clone()).ok()?, tolerances: serde_json::from_value(v["tolerances"].clone()).ok()?, sizes, section };
        Some((form, exported, words("of")?))
    }
}

/// A callout whose place the part does not have any more, and the one place of the new part that can be meant.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    name: String,
    was: String,
    now: Option<String>,
}

/// The feature that a tolerance stands on, out of its line.
fn stands_on(line: &str) -> Option<&str> {
    line.split(',').find_map(|p| p.trim().strip_prefix("on ")).map(str::trim)
}

fn put_on(line: &str, words: &str) -> String {
    line.split(',').map(|p| if p.trim().starts_with("on ") { format!("on {words}") } else { p.trim().to_string() }).collect::<Vec<_>>().join(", ")
}

/// What stands behind this word in the line of a placed size: "hole z 8 8" behind "from".
fn behind<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    line.split(',').find_map(|p| p.trim().strip_prefix(word)?.strip_prefix(' ')).map(str::trim)
}

/// The words behind which a placed size or a section names a feature.
const ENDS: [&str; 4] = ["from", "to", "of", "through"];

/// The line of a size, with the feature `was` changed for `now`.
fn put_ends(line: &str, was: &str, now: &str) -> String {
    let part = |p: &str| ENDS.iter().find(|w| behind(p, w) == Some(was)).map_or_else(|| p.trim().to_string(), |w| format!("{w} {now}"));
    line.split(',').map(part).collect::<Vec<_>>().join(", ")
}

/// The line of a size between two features. `off`: from the view to the line, in mm on the paper.
fn size_line(from: &str, to: &str, axis: usize, side: &str, off: f64, limit: &str) -> String {
    let limit = limit.trim();
    let more = if limit.is_empty() { String::new() } else { format!(", tolerance {limit}") };
    format!("from {from}, to {to}, along {}, {side} {} mm{more}", ["x", "y", "z"][axis], statics::partdrawing::size(off))
}

/// The kind of a feature and its axis: "hole z" of "hole z 22 22".
fn sort_of(words: &str) -> String {
    words.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
}

fn called<'a>(all: &'a [Feature], words: &str) -> Option<&'a Feature> {
    all.iter().find(|f| f.words.as_deref() == Some(words))
}

/// The callouts whose place is gone. A new place is named only when one feature went and one of the same kind, the same axis and,
/// for a hole, the same width came. It is never taken by itself: a tolerance on the wrong hole is worse than none.
/// `before` is of the part on which all callouts stood last, and empty when that was not seen here.
fn lost(form: &Form, before: &[Feature], now: &[Feature], lacks: impl Fn(&str) -> bool) -> Vec<Lost> {
    let named: Vec<(&str, &str)> = form.datums.iter().map(|d| (d[0].as_str(), d[1].as_str())).chain(form.tolerances.iter().filter_map(|t| Some((t[0].as_str(), stands_on(&t[1])?)))).chain(form.sizes.iter().chain(&form.section).flat_map(|s| ENDS.iter().filter_map(move |w| Some((s[0].as_str(), behind(&s[1], w)?))))).collect();
    let wide = |f: &Feature| f.marks.first().map_or(0., |m| m.1);
    let same = |f: &Feature, g: &Feature| (wide(f) - wide(g)).abs() < 0.005;
    // Another hole at the very place: its width is another one, and a hole of the old width came elsewhere, or one of the new width went
    // from elsewhere. A hole that was only made wider where it is keeps its callout.
    let other = |was: &str| -> bool {
        let (Some(o), Some(n)) = (called(before, was), called(now, was)) else { return false };
        // A hole as wide as `like` that is in `a`, and not at that place in `b`.
        let only = |a: &[Feature], b: &[Feature], like: &Feature| a.iter().any(|f| f.words.as_deref().is_some_and(|w| sort_of(w) == sort_of(was) && same(f, like) && called(b, w).is_none_or(|x| !same(x, f))));
        was.starts_with("hole ") && !same(o, n) && (only(now, before, o) || only(before, now, n))
    };
    let mut out = vec![];
    for (name, was) in named.iter().filter(|n| lacks(n.1) || other(n.1)) {
        let old = called(before, was);
        let alike = |f: &&Feature| f.words.as_deref().is_some_and(|w| sort_of(w) == sort_of(was)) && old.is_none_or(|o| !was.starts_with("hole ") || same(o, f));
        let came: Vec<&str> = now.iter().filter(alike).filter_map(|f| f.words.as_deref()).filter(|w| !named.iter().any(|n| n.1 == *w) && (old.is_none() || called(before, w).is_none())).collect();
        // Two went and one came: it could be the other one that moved there.
        let went = before.iter().filter(alike).filter_map(|f| f.words.as_deref()).filter(|w| called(now, w).is_none_or(|n| !alike(&n))).count();
        let one = came.len() == 1 && (old.is_none() || went == 1);
        out.push(Lost { name: name.to_string(), was: was.to_string(), now: came.first().filter(|_| one).map(|w| w.to_string()) });
    }
    out
}

/// What is said of them, in place of the sheet.
fn astray(gone: &[Lost]) -> String {
    let each: Vec<String> = gone.iter().map(|l| match &l.now {
        Some(n) => format!("{} is on {}, which is gone. The part has {n} now.", l.name, l.was),
        None => format!("{} is on {}, which is gone, and it is not clear what took its place. Remove {} at the right and put it on again.", l.name, l.was, l.name),
    }).collect();
    format!("The part has changed under its callouts. {} No callout is moved without your yes.", each.join(" "))
}

/// The small form of a new tolerance.
pub struct Tol {
    kind: usize,
    zone: String,
    angle: String,
    at: &'static str,
    /// In the order in which they were pressed.
    datums: Vec<String>,
    /// Why the engine did not take it.
    wrong: Option<String>,
}

/// The small form of a new size: first one feature, then the one that it goes to, then where its line stands.
pub struct Sizing {
    from: String,
    to: Option<String>,
    /// The axes along which the two have a distance, each with its length in mm.
    far: Vec<(usize, f64)>,
    /// The axis along which the view of it looks.
    look: usize,
    /// The tolerance as it was typed. Empty: the general one of the title block.
    limit: String,
    wrong: Option<String>,
}

pub struct Paper {
    /// The file of the part. None: it is the part of the Draw page.
    file: Option<PathBuf>,
    pub form: Form,
    exported: Option<Exported>,
    undo: Vec<Form>,
    redo: Vec<Form>,
    /// The box that was typed into last: letters one after the other are one step back.
    last: Option<String>,
    /// As it was read or saved, and whether there is a file of it at all.
    base: String,
    unwritten: bool,
    watch: [Watch; 2],
    /// Those two files for what is shown and saved as a sheet, and the file of the part when it is not the one on Draw.
    kept: Behind,
    of: Behind,
    /// The part whose files `watch` is about. A new part gets its place only when it is saved.
    beside: Option<PathBuf>,
    /// Saved as soon as the part has a file.
    pub save_next: bool,
    /// The material that the part had when it was looked at last.
    material: String,
    /// The part that a sheet was asked for last, and the part that was read last, each with what it was then.
    wants: Option<String>,
    model: Option<(String, Arc<Model>)>,
    pub features: Vec<Feature>,
    /// Those of the last part on which every callout had its place, and the callouts that have none on this one.
    before: Vec<Feature>,
    gone: Vec<Lost>,
    pub made: Option<Arc<Made>>,
    /// The sheet is of the part and of the page as they are now.
    pub current: bool,
    pub wrong: Option<String>,
    /// The scale that was taken.
    scale: String,
    shown: Option<(f64, f64)>,
    pub view: Entity<PlanView>,
    pub at: Option<usize>,
    tol: Option<Tol>,
    sizing: Option<Sizing>,
    /// The placed size whose line goes to the next place that is clicked.
    moving: Option<usize>,
    pub boxes: HashMap<String, Entity<Input>>,
}

impl Paper {
    pub fn is_dirty(&self) -> bool {
        self.json("") != self.base
    }

    /// Of the part on the Draw page.
    pub fn of_drawn(&self) -> bool {
        self.file.is_none()
    }

    fn json(&self, of: &str) -> String {
        self.form.to_json(self.exported.as_ref(), of)
    }

    /// The part has this name now. That is no change that a person made.
    fn stand_by(&mut self, name: &str) {
        let clean = !self.is_dirty();
        same_part(&mut self.exported, name);
        if clean {
            self.base = self.json("");
        }
    }
}

/// The file of a part gets another name, by its first save or when it is moved with its title block. What was exported was of
/// this part, so the name goes along. With the old one nobody would be told any more that the part changed under its revision.
/// The STEP file of a drawn part is another source and stays: its content is never that of the part.
fn same_part(exported: &mut Option<Exported>, name: &str) {
    let ending = |n: &str| Path::new(n).extension().map(|e| e.to_string_lossy().to_lowercase());
    if let Some(e) = exported.as_mut().filter(|e| e.file != name && ending(&e.file) == ending(name)) {
        e.file = name.to_string();
    }
}

/// The file beside a part: `bracket.part.title`.
fn beside(part: &Path, ending: &str) -> PathBuf {
    part.with_file_name(format!("{}.{ending}", name_of(part)))
}

/// The engine's reason without the number of a line that nobody typed, as a sentence.
fn plain(why: &str) -> String {
    let why = match why.strip_prefix("line ").and_then(|r| r.split_once(": ")) {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => why,
    };
    let mut all = why.chars();
    let first = all.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{}", all.as_str())
}

/// A bare number is in this unit. Everything else stays as it was typed.
fn with_unit(typed: &str, unit: &str) -> String {
    let t = typed.trim();
    if t.parse::<f64>().is_ok() { format!("{t} {unit}") } else { t.to_string() }
}

/// A drawn part by its content. A save writes the newest rules of the file into it, and that changes nothing of its shape.
fn mark(doc: &Doc) -> String {
    let mut same = doc.clone();
    same.rules = quarter_model::doc::RULES_NOW;
    sha256(same.write().as_bytes())
}

/// What the drawing is made from.
enum Source {
    File(PathBuf),
    Doc(Box<Doc>, String),
}

/// A drawn part goes the way that its export goes: as STEP. So the command makes the same drawing from the exported file.
fn read(from: Source) -> Result<Model, String> {
    match from {
        Source::File(f) => Model::read(&name_of(&f), &quarter_kit::disk::read_whole(&f, quarter_kit::disk::LARGEST_PART)?),
        Source::Doc(doc, name) => {
            let (steps, sha) = (doc.steps.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), mark(&doc));
            let (_, b) = Engine::default().build(*doc, true);
            if !b.wrong.is_empty() {
                let failed: Vec<&str> = b.wrong.iter().filter_map(|w| steps.get(w.0).map(String::as_str)).collect();
                return Err(if failed.is_empty() { b.wrong[0].1.clone() } else { format!("{} did not work, so this would not be a drawing of the whole part. Repair or suppress {} on the Draw page.", failed.join(" and "), if failed.len() > 1 { "them" } else { "it" }) });
            }
            if b.look.model.faces.is_empty() {
                return Err("the part is empty. Draw its first step on the Draw page.".into());
            }
            if b.pieces > 1 {
                return Err(format!("the part is in {} separate pieces. A drawing is of one body.", b.pieces));
            }
            let step = b.step_file.ok_or("the part could not be exported as STEP, and the drawing is made from that.")?;
            let mut m = Model::read("part.step", step.as_bytes())?;
            m.source = (name, sha);
            Ok(m)
        }
    }
}

/// The sheet of a model with this form, and its scale.
fn lay(model: &Model, form: &Form, exported: Option<&Exported>) -> Result<(Arc<Made>, String), String> {
    let calls = form.calls_text();
    let placed = model.place(calls.as_deref()).map_err(|e| format!("a callout does not fit this part. {} Remove it at the right, or change the part back.", plain(&e)))?;
    let size = titleblock::paper(&form.sheet).ok_or("the sheet has to be A4 to A0.")?;
    let scale = if form.scale.is_empty() { model.fitting(size, form.third, &placed).map(str::to_string).ok_or_else(|| format!("the part and its callouts have no room on {} at any scale from {} to {}. Take a larger sheet.", form.sheet, SCALES[0], SCALES[SCALES.len() - 1]))? } else { form.scale.clone() };
    let title = titleblock::read(&form.title_text(&scale, exported))?;
    Ok((Arc::new(model.sheet(&title, &placed)?), scale))
}

/// A hidden line as short strokes, 2 mm on and 1.5 mm off, as in the files.
fn dashes([a, b, x, y]: [f64; 4]) -> Vec<[f64; 4]> {
    let long = (x - a).hypot(y - b);
    if long < 2. {
        return vec![[a, b, x, y]];
    }
    let at = |k: f64| (a + (x - a) * k / long, b + (y - b) * k / long);
    (0..(long / 3.5).ceil() as usize).map(|i| { let from = i as f64 * 3.5; let (s, e) = (at(from), at((from + 2.).min(long))); [s.0, s.1, e.0, e.1] }).collect()
}

/// The sheet as the window shows it: white paper, a layer for each ink, and a ring around what is chosen. Its y runs down.
fn plan_of(made: &Made, chosen: &[&Feature]) -> Plan {
    let layer = |name: &str, ink: [u8; 3]| quarter_plan::Layer { name: name.into(), ink, cover: 1., on: true };
    let mut p = Plan::new(vec![layer("Paper", [255, 255, 255]), layer("Frame", [30, 30, 30]), layer("Sizes", [70, 70, 70]), layer("Hidden", [100, 100, 100]), layer("Visible", [0, 0, 0]), layer("Callouts", [0, 60, 170]), layer("Chosen", [0, 110, 255])]);
    let (w, h) = (made.size.0 as f32, made.size.1 as f32);
    let at = |x: f64, y: f64| (x as f32, h - y as f32);
    p.add(quarter_plan::Shape::Area(vec![vec![(0., 0.), (w, 0.), (w, h), (0., h)]]), 0, 0, 0);
    for (l, ink) in &made.sheet.lines {
        let n: u16 = match ink { Ink::Frame => 1, Ink::Size => 2, Ink::Hidden => 3, Ink::Visible => 4, Ink::Callout => 5 };
        let strokes = if *ink == Ink::Hidden { dashes(*l) } else { vec![*l] };
        for d in strokes {
            p.add(quarter_plan::Shape::Line { points: vec![at(d[0], d[1]), at(d[2], d[3])], wide: ink.wide() as f32 }, n, 0, 0);
        }
    }
    for (x, y, high, text) in &made.sheet.words {
        p.add(quarter_plan::Shape::Text { at: at(*x, *y), text: text.clone(), high: *high as f32, turn: 0., across: quarter_plan::Side::Start, up: quarter_plan::Side::End }, 2, 0, 0);
    }
    for (x, y, r) in chosen.iter().flat_map(|f| rings(made, Some(*f))) {
        let mut points = quarter_plan::circle(at(x, y), r as f32);
        let first = points.first().copied();
        points.extend(first);
        p.add(quarter_plan::Shape::Line { points, wide: 0.7 }, 6, 0, 0);
    }
    p
}

/// Around each place of a feature, a little wider than it is, in mm on the sheet.
fn rings(made: &Made, f: Option<&Feature>) -> Vec<(f64, f64, f64)> {
    f.map(|f| f.marks.iter().map(|(at, r)| { let (x, y) = made.on(f.look, *at); (x, y, (r * made.scale() + 1.6).max(3.)) }).collect()).unwrap_or_default()
}

/// The feature that a press on the sheet means: the one whose rim or middle is nearest, within 3 mm.
fn pressed(made: &Made, all: &[Feature], (x, y): (f64, f64)) -> Option<usize> {
    let far = |f: &Feature| f.marks.iter().map(|(at, r)| { let p = made.on(f.look, *at); let d = (p.0 - x).hypot(p.1 - y); if d <= r * made.scale() { d * 1e-3 } else { d - r * made.scale() } }).fold(f64::MAX, f64::min);
    all.iter().enumerate().map(|(i, f)| (i, far(f), f.marks.len())).filter(|o| o.1 < 3.).min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2))).map(|o| o.0)
}

impl Statics {
    /// The file of the part that the drawing is of, once it has one. The title block and the callouts are kept beside it.
    pub fn paper_part(&self) -> Option<PathBuf> {
        let p = self.paper.as_ref()?;
        p.file.clone().or_else(|| self.drawing.as_ref()?.path.clone())
    }

    /// Where unsaved work of the page is kept.
    fn paper_place(&self) -> PathBuf {
        self.paper_part().map_or_else(|| unfiled("drawing"), |p| beside(&p, "title"))
    }

    pub fn paper_work(&self) -> Option<Work> {
        let p = self.paper.as_ref().filter(|p| p.is_dirty())?;
        Some(match self.paper_part() {
            Some(f) => Work { file: beside(&f, "title"), text: p.json(""), was: p.base.clone() },
            None => Work { file: unfiled("drawing"), text: p.json(&self.drawing.as_ref()?.doc.name), was: String::new() },
        })
    }

    /// "Make drawing…": of the part on the Draw page, or of a file.
    pub fn paper_open(&mut self, file: Option<PathBuf>, cx: &mut Context<Self>) {
        if file.is_none() && self.drawing.is_none() {
            return self.say("A drawing is made of a part. Draw or open one first.", false, cx);
        }
        if self.paper.as_ref().is_some_and(|p| p.file == file) {
            (self.page, self.notice) = (Page::Paper, None);
            return self.paper_fresh(cx);
        }
        self.paper_leave(cx, move |s, cx| s.paper_show(file, false, cx));
    }

    /// The Drawing page from the rail: the drawing that is open, else the one of the part that is open.
    pub fn paper_front(&mut self, cx: &mut Context<Self>) {
        let step = self.part_step();
        if self.paper.is_none() {
            if self.drawing.is_some() && !(self.page == Page::Part && step.is_some()) {
                return self.paper_open(None, cx);
            }
            if step.is_some() {
                return self.paper_open(step, cx);
            }
        }
        self.page = Page::Paper;
        self.paper_fresh(cx);
    }

    /// The motor mount with three datums and one tolerance, and an empty title block.
    pub fn paper_sample(&mut self, cx: &mut Context<Self>) {
        self.leave(cx, |s, cx| {
            let Some(doc) = crate::draw::SAMPLES.iter().find(|x| x.0 == "Motor mount").and_then(|x| Doc::read(x.2).ok()) else { return };
            s.draw_open(doc, None, cx);
            s.paper_leave(cx, |s, cx| {
                s.paper_show(None, false, cx);
                if let Some(p) = s.paper.as_mut().filter(|p| p.of_drawn() && !p.is_dirty()) {
                    p.form.datums = [["A", "face z 0"], ["B", "face x 0"], ["C", "face y 0"]].map(|d| d.map(String::from)).to_vec();
                    p.form.tolerances = vec![["T1".into(), "kind position, zone 0.2 mm, at MMC, datum A+B+C, on hole z 22 22".into()]];
                    p.form.sizes = vec![["S1".into(), size_line("face z 0", "face z 4", 2, "right", 10., "±0.1")]];
                    p.base = p.json("");
                }
                s.paper_make(cx);
            });
        });
    }

    /// `restored`: the new part on the Draw page is the one of last time, so the drawing in no file is of it.
    fn paper_show(&mut self, file: Option<PathBuf>, restored: bool, cx: &mut Context<Self>) {
        let doc = self.drawing.as_ref().filter(|_| file.is_none()).map(|d| (d.doc.name.clone(), d.doc.material.clone(), d.path.clone()));
        let part = file.clone().or_else(|| doc.as_ref().and_then(|d| d.2.clone()));
        let (name, material) = match (&doc, &file) {
            (Some(d), _) => (d.0.clone(), d.1.clone()),
            (None, Some(f)) => (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), String::new()),
            _ => return,
        };
        let mut form = Form::default();
        (form.text[1], form.text[MATERIAL]) = (name.clone(), material.clone());
        let (mut exported, mut unwritten, mut watch, mut remarks) = (None, true, [Watch::default(), Watch::default()], false);
        let (mut kept, of) = (Behind::default(), Behind::of(file.iter()));
        if let Some(part) = &part {
            let (title, calls) = (beside(part, "title"), beside(part, "callouts"));
            watch = [Watch::of(&title), Watch::of(&calls)];
            kept = Behind::of([&title, &calls]);
            let text = |f: &Path| -> Result<Option<String>, String> { if f.exists() { quarter_kit::disk::read_whole(f, 1 << 20).map(|b| Some(String::from_utf8_lossy(&b).into_owned())).map_err(|e| format!("{}: {e}", name_of(f))) } else { Ok(None) } };
            let both = text(&title).and_then(|a| Ok((a, text(&calls)?)));
            let was = both.and_then(|(a, b)| {
                remarks = a.iter().chain(&b).any(|t| t.lines().any(|l| l.trim_start().starts_with('#')));
                let Some(a) = a else {
                    // Callouts alone, such as from the command line, are taken along.
                    let only = match &b { Some(b) => Form::read(&titleblock::read(&form.title_text("1:1", None))?, Some(b)).map_err(|e| format!("{}: {e}", name_of(&calls)))?, None => form.clone() };
                    return Ok((Form { datums: only.datums, tolerances: only.tolerances, sizes: only.sizes, section: only.section, ..form.clone() }, None, true));
                };
                let t = titleblock::read(&a).map_err(|e| format!("{}: {e}", name_of(&title)))?;
                Ok((Form::read(&t, b.as_deref()).map_err(|e| format!("{}: {e}", name_of(&calls)))?, t.exported, false))
            });
            match was {
                Ok(w) => (form, exported, unwritten) = w,
                // Nothing is opened over a file that cannot be read: a save would write over it.
                Err(e) => return self.say(format!("The drawing was not opened. {e} Repair or move that file first."), false, cx),
            }
        }
        if let Some(part) = &part {
            same_part(&mut exported, &name_of(part));
        }
        let base = form.to_json(exported.as_ref(), "");
        let theme = self.theme.clone();
        let view = cx.new(|_| PlanView::new(theme, Arc::new(Plan::default())));
        cx.subscribe(&view, |s: &mut Self, view, _: &PlanEvent, cx| {
            let at = view.read(cx).pointer;
            if let (Some((x, y)), Some(p)) = (at, &mut s.paper)
                && let Some(made) = p.made.clone().filter(|_| p.current)
            {
                let place = (f64::from(x), made.size.1 - f64::from(y));
                if p.moving.is_some() || p.sizing.as_ref().is_some_and(|z| z.to.is_some()) {
                    return s.paper_place_line(place, cx);
                }
                let hit = pressed(&made, &p.features, place);
                // A click beside everything does not end a size that was begun.
                if hit.is_some() || p.sizing.is_none() {
                    s.paper_pick(hit, cx);
                }
            }
        })
        .detach();
        let mut paper = Paper { file, form, exported, undo: vec![], redo: vec![], last: None, base, unwritten, watch, kept, of, beside: part.clone(), save_next: false, material, wants: None, model: None, features: vec![], before: vec![], gone: vec![], made: None, current: false, wrong: None, scale: String::new(), shown: None, view, at: None, tol: None, sizing: None, moving: None, boxes: HashMap::new() };
        // What was typed here last time and not saved stands on the page again, one step after what the file holds.
        let (place, disk) = match &part { Some(f) => (beside(f, "title"), paper.base.clone()), None => (unfiled("drawing"), String::new()) };
        let (mut back, mut unread) = (None, None);
        // One in no file is taken only when it is of this part. While a new part waits it is of that one, and comes back with it.
        let mine = part.is_some() || restored || self.paper_kept(&name) && !self.drafts.left().contains(&unfiled("part"));
        if mine && let Some(d) = self.drafts.find(&place, &disk) {
            let what = part.as_ref().map_or_else(|| "the drawing".to_string(), |f| name_of(&beside(f, "title")));
            if let Some((form, exported, _)) = Form::from_json(&d.text) {
                paper.undo.push(std::mem::replace(&mut paper.form, form));
                paper.exported = exported;
                if d.moved_on && part.is_some() {
                    paper.watch[0].behind();
                }
                back = Some((what, d.moved_on && part.is_some()));
            } else {
                unread = Some(self.draft_unread(&place, &what));
            }
        }
        self.paper = Some(paper);
        (self.page, self.notice, self.open_choice) = (Page::Paper, None, None);
        if remarks {
            self.say("The files of the title block or the callouts have remarks. A save writes them without those.", false, cx);
        }
        if let Some((what, moved_on)) = back {
            let (told, good) = said(&what, moved_on);
            self.say(told, good, cx);
        }
        if let Some(told) = unread {
            self.say(told, false, cx);
        }
        self.paper_boxes(cx);
        self.paper_make(cx);
    }

    /// Lets the drawing go, with what was typed on it.
    pub fn paper_drop(&mut self) {
        let place = self.paper_place();
        if self.paper.take().is_some() {
            self.drafts.done(&place);
        }
        self.papering = None;
    }

    /// A drawing with changes asks first. Save keeps them and the person presses again.
    fn paper_leave(&mut self, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        if !self.paper.as_ref().is_some_and(|p| p.is_dirty()) {
            (self.paper, self.papering) = (None, None);
            return then(self, cx);
        }
        let me = cx.entity().downgrade();
        // Later: a press comes from the window itself, which cannot be asked while it is busy with that press.
        cx.defer(move |cx| {
            let Some(h) = cx.active_window().or_else(|| cx.windows().first().copied()) else { return };
            _ = h.update(cx, move |_, w, _| {
                quarter_kit::ask::unsaved(w, "the drawing that is open", move |answer, _, cx| {
                    _ = me.update(cx, |s, cx| match answer {
                        0 => s.paper_ask_save(cx),
                        1 => {
                            s.paper_drop();
                            then(s, cx)
                        }
                        _ => {}
                    });
                });
            });
        });
    }

    /// The part on the Draw page, and the name of its file, or the one that it would have.
    fn paper_drawn(&self) -> Option<(Doc, String)> {
        self.drawing.as_ref().map(|d| (d.doc.clone(), d.path.as_deref().map_or_else(|| format!("{}.part", d.doc.name), name_of)))
    }

    /// What the part is now, so that a sheet of an older one is known.
    fn paper_key(&self) -> Option<String> {
        match &self.paper.as_ref()?.file {
            Some(f) => Some(format!("{} {:?}", f.display(), std::fs::metadata(f).ok().map(|m| (m.len(), m.modified().ok())))),
            None => self.paper_drawn().map(|(doc, name)| format!("{name} {}", mark(&doc))),
        }
    }

    /// Draws it again when the part is another one than that of the sheet.
    pub fn paper_fresh(&mut self, cx: &mut Context<Self>) {
        self.paper_files(true, cx);
        cx.notify();
    }

    /// Looks at the files of the drawing: the part, its title block and its callouts. When one changed, the sheet is not the
    /// current one any more, and it is drawn again as soon as nobody is writing them. What was typed here and is not saved is never
    /// read over. `now` does not wait for a second look. True when a sheet of other files is on its way because of this look.
    pub fn paper_files(&mut self, now: bool, cx: &mut Context<Self>) -> bool {
        let front = self.page == Page::Paper;
        let free = |f: &Path| !f.exists() || opens(f);
        let own = self.paper_part().is_none_or(|part| ["title", "callouts"].iter().all(|e| free(&beside(&part, e))));
        let Some(p) = &mut self.paper else { return false };
        let dirty = p.is_dirty();
        let (of, kept) = (p.of.look(now), p.kept.look(now));
        // Both looks count, also when the other file is still being written.
        p.of.retry |= of == Next::Read;
        p.kept.retry |= kept == Next::Read;
        if p.of.moving || p.kept.moving {
            p.current = false;
            // What is on its way is a sheet of the files before.
            self.papering = None;
            cx.notify();
            return false;
        }
        // Such as the CAD program that is still open with it.
        if p.of.retry && !p.file.as_deref().is_none_or(free) {
            let name = p.file.as_deref().map(name_of).unwrap_or_default();
            let why = format!("{name} changed on disk and cannot be opened now. It is drawn again when it can be.");
            if p.wrong.as_ref() != Some(&why) {
                (p.made, p.current, p.wrong) = (None, false, Some(why));
                self.papering = None;
                self.paper_paint(cx);
            }
            return false;
        }
        let part = std::mem::take(&mut p.of.retry);
        if part {
            p.of.held = None;
        }
        let name = p.file.as_deref().map(name_of).unwrap_or_default();
        if dirty && kept == Next::Read {
            let told = format!("{} The title block and the callouts here have changes that are not saved, and they stay. Save asks before it writes over the files.", p.kept.held.take().unwrap_or_default());
            p.kept.held = Some(told.clone());
            if front {
                self.say(told, false, cx);
            }
        } else if !dirty && p.kept.retry && own {
            let file = p.file.clone();
            let (page, choice, said) = (self.page, self.open_choice, self.notice.take());
            self.paper_show(file, false, cx);
            (self.page, self.open_choice) = (page, choice);
            let more = self.notice.take().map(|n| n.0);
            // It was not opened: the drawing from before is still there. Its sheet is not that of the files of now.
            if let Some(p) = self.paper.as_mut().filter(|p| p.kept.held.is_some()) {
                (p.kept.retry, p.kept.held) = (false, more.clone().or(p.kept.held.take()));
                (p.made, p.current, p.wrong) = (None, false, more.clone());
                self.papering = None;
                self.paper_paint(cx);
            }
            match more {
                Some(more) if front => self.say(more, false, cx),
                None if front => self.say("The title block or the callouts changed on disk. The drawing was read again.", true, cx),
                _ => self.notice = said,
            }
            return true;
        }
        if part || self.paper_behind() {
            self.paper_make(cx);
        }
        if part && front && !now {
            self.say(format!("{name} changed on disk. It is drawn again."), true, cx);
        }
        part
    }

    /// The last look before a sheet is written: why nothing is written now. `seen` is the sheet that the person saw when they asked
    /// for it, which may have been drawn again while the dialog was open.
    fn paper_last_look(&mut self, seen: Option<&Arc<Made>>, cx: &mut Context<Self>) -> Option<String> {
        let drawn = if self.paper.as_ref()?.of_drawn() { self.draw_moved(None, cx) } else { None };
        let again = self.paper_files(true, cx);
        if drawn.is_some() {
            return drawn;
        }
        let p = self.paper.as_mut()?;
        let dirty = p.is_dirty();
        if let Some(w) = p.kept.refuses(dirty) {
            let next = if dirty { " Save again to use what is typed here." } else { "" };
            return Some(format!("Not saved. {w}{next}"));
        }
        if again {
            return Some("Not saved: the part, its title block or its callouts changed on disk since this sheet was drawn. It is drawn again. Look at it now, then save again.".into());
        }
        let other = seen.is_some_and(|m| !p.current || p.made.as_ref().is_none_or(|n| !Arc::ptr_eq(m, n)));
        other.then(|| "Not saved: the sheet was drawn again since you asked for it, because something on it changed. Look at it now, then save again.".into())
    }

    /// What happened to a file behind the sheet, while the sheet may be of the one before.
    fn paper_held(&self) -> Option<&String> {
        let p = self.paper.as_ref()?;
        let part = self.drawing.as_ref().filter(|_| p.of_drawn()).and_then(|d| d.behind.held.as_ref());
        p.kept.held.as_ref().or(p.of.held.as_ref()).or(part)
    }

    /// Whether the sheet is of another part than the one of now, and nothing is on its way that would change that.
    fn paper_behind(&self) -> bool {
        let (now, idle) = (self.paper_key(), self.papering.is_none());
        self.paper.as_ref().is_some_and(|p| p.wants != now || (idle && !p.current && p.wrong.is_none()))
    }

    /// The part on the Draw page was made again. When it is another one, the sheet is of the one before, and one of the part
    /// before that is still on its way is not wanted any more: it would come as the current one.
    pub fn paper_old(&mut self) {
        let now = self.paper_key();
        if let Some(p) = self.paper.as_mut().filter(|p| p.of_drawn() && p.wants != now) {
            p.current = false;
            self.papering = None;
        }
    }

    /// Makes the sheet, away from the window. A part that was read already is only laid out again. A newer wish stops the older one.
    pub fn paper_make(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.paper_key() else { return };
        let doc = self.paper_drawn();
        let Some(p) = &mut self.paper else { return };
        let name = p.file.as_deref().map(name_of).or_else(|| doc.as_ref().map(|d| d.1.clone()));
        if let Some(name) = &name {
            p.stand_by(name);
        }
        let from = match (&p.file, doc) {
            (Some(f), _) => Source::File(f.clone()),
            (None, Some((doc, name))) => {
                // The title block goes along with the material of the part, as long as nobody typed another one.
                if doc.material != p.material {
                    let clean = p.unwritten && !p.is_dirty();
                    if p.form.text[MATERIAL] == p.material {
                        p.form.text[MATERIAL] = doc.material.clone();
                        if let Some(b) = p.boxes.get(&format!("t.{MATERIAL}")) {
                            b.update(cx, |b, cx| b.set(&doc.material, cx));
                        }
                    }
                    p.material = doc.material.clone();
                    if clean {
                        p.base = p.json("");
                    }
                }
                Source::Doc(Box::new(doc), name)
            }
            _ => return,
        };
        let have = p.model.as_ref().filter(|m| m.0 == key).map(|m| m.1.clone());
        (p.current, p.wrong, p.wants) = (false, None, Some(key.clone()));
        p.gone.clear();
        if have.is_none() {
            // A sheet of another part is not left standing while the new one is made.
            (p.model, p.made, p.at, p.tol) = (None, None, None, None);
            (p.sizing, p.moving) = (None, None);
            p.features.clear();
        }
        let (form, exported) = (p.form.clone(), p.exported.clone());
        let (known, before) = (p.features.clone(), p.before.clone());
        let name = if have.is_none() { "Drawing the views" } else { "Drawing the sheet" };
        work::run(self, |s| &mut s.papering, name, cx, move |signal: &Signal| {
            let fresh = have.is_none();
            let model = match have {
                Some(m) => m,
                None => match read(from) {
                    Ok(m) => Arc::new(m),
                    Err(e) => return (None, vec![], Err(e)),
                },
            };
            if !model.look(&|| signal.stopped()) {
                return (None, vec![], Err(String::new()));
            }
            let features = if fresh { Some(model.features()) } else { None };
            let gone = lost(&form, &before, features.as_ref().unwrap_or(&known), |w| model.lacks(w));
            let out = if gone.is_empty() { lay(&model, &form, exported.as_ref()) } else { Err(astray(&gone)) };
            (Some((model, features)), gone, out)
        }, move |s, (model, gone, out): (Option<(Arc<Model>, Option<Vec<Feature>>)>, Vec<Lost>, Result<(Arc<Made>, String), String>), cx| {
            let Some(p) = &mut s.paper else { return };
            if let Some((m, features)) = model {
                p.model = Some((key, m));
                if let Some(f) = features {
                    p.features = f;
                }
            }
            match out {
                Ok((made, scale)) => {
                    (p.made, p.scale, p.current, p.wrong) = (Some(made), scale, true, None);
                    p.before = p.features.clone();
                }
                Err(e) => (p.made, p.current, p.wrong) = (None, false, Some(plain(&e))),
            }
            p.gone = gone;
            s.paper_paint(cx);
        });
    }

    pub fn paper_stop(&mut self, cx: &mut Context<Self>) {
        if self.papering.take().is_some() {
            if let Some(p) = &mut self.paper {
                (p.made, p.current, p.wrong) = (None, false, Some("Stopped. Press Draw again to go on.".into()));
            }
            cx.notify();
        }
    }

    /// The picture of the sheet, with its ring. Where the person looks stays, unless the paper is another one.
    fn paper_paint(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let (Some(made), old) = (p.made.clone(), p.shown) else {
            p.shown = None;
            return cx.notify();
        };
        // The first feature of a size keeps its ring while the second one is chosen.
        let first = p.sizing.as_ref().and_then(|z| called(&p.features, &z.from));
        let chosen: Vec<&Feature> = p.at.and_then(|i| p.features.get(i)).into_iter().chain(first).collect();
        let plan = Arc::new(plan_of(&made, &chosen));
        p.shown = Some(made.size);
        p.view.update(cx, |v, cx| {
            if old == Some(made.size) {
                v.plan = plan;
                v.again(cx);
            } else {
                v.show(plan, cx);
            }
        });
        cx.notify();
    }

    // ---------- what is typed and pressed

    fn paper_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let mut want: Vec<(String, &'static str, String)> = FIELDS.iter().enumerate().map(|(i, f)| (format!("t.{i}"), f.2, p.form.text[i].clone())).collect();
        for (i, x) in p.form.changes.iter().enumerate() {
            want.extend(["A", "What changed", "2026-12-20", "Name"].into_iter().enumerate().map(|(k, hint)| (format!("c.{i}.{k}"), hint, x[k].clone())));
        }
        if let Some(t) = &p.tol {
            want.extend([("zone".to_string(), "0.2 mm", t.zone.clone()), ("angle".to_string(), "45 deg", t.angle.clone())]);
        }
        if let Some(z) = &p.sizing {
            want.push(("limit".to_string(), "±0.1 or +0.02/0", z.limit.clone()));
        }
        for (key, hint, text) in want.into_iter().filter(|w| !p.boxes.contains_key(&w.0)).collect::<Vec<_>>() {
            let theme = self.theme.clone();
            let input = cx.new(|cx| {
                let mut i = Input::new(hint, theme, cx);
                i.set(&text, cx);
                i
            });
            let at = key.clone();
            cx.subscribe(&input, move |s: &mut Self, i, e, cx| match e {
                InputEvent::Changed => {
                    let v = i.read(cx).text().to_string();
                    s.paper_typed(&at, v, cx)
                }
                InputEvent::Enter { .. } if matches!(at.as_str(), "zone" | "angle") => s.paper_take_tolerance(cx),
                InputEvent::Enter { .. } if at == "limit" => s.paper_enter_size(cx),
                InputEvent::Escape if matches!(at.as_str(), "zone" | "angle" | "limit") => s.paper_close_tolerance(cx),
                _ => {}
            })
            .detach();
            p.boxes.insert(key, input);
        }
        cx.notify();
    }

    fn paper_typed(&mut self, key: &str, v: String, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        if let Some(t) = p.tol.as_mut().filter(|_| matches!(key, "zone" | "angle")) {
            if key == "zone" { t.zone = v } else { t.angle = v }
            t.wrong = None;
            return cx.notify();
        }
        if let Some(z) = p.sizing.as_mut().filter(|_| key == "limit") {
            (z.limit, z.wrong) = (v, None);
            return cx.notify();
        }
        let was = p.form.clone();
        match p.form.slot(key) {
            Some(s) if *s != v => *s = v,
            _ => return,
        }
        if p.last.as_deref() != Some(key) {
            p.undo.push(was);
            if p.undo.len() > 200 {
                p.undo.remove(0);
            }
        }
        p.redo.clear();
        p.last = Some(key.to_string());
        self.paper_make(cx);
    }

    /// A change by a button. The boxes are filled anew.
    pub fn paper_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Form)) {
        let Some(p) = &mut self.paper else { return };
        let was = p.form.clone();
        f(&mut p.form);
        self.open_choice = None;
        if p.form == was {
            return cx.notify();
        }
        p.undo.push(was);
        p.redo.clear();
        (p.last, p.moving) = (None, None);
        p.boxes.clear();
        self.paper_boxes(cx);
        self.paper_make(cx);
    }

    /// Moves the callouts whose place is gone to the place that was named for each. One step back.
    pub fn paper_follow(&mut self, cx: &mut Context<Self>) {
        let Some(gone) = self.paper.as_ref().map(|p| p.gone.clone()) else { return };
        self.paper_change(cx, |f| {
            for l in &gone {
                let Some(now) = &l.now else { continue };
                for d in f.datums.iter_mut().filter(|d| d[0] == l.name && d[1] == l.was) {
                    d[1] = now.clone();
                }
                for t in f.tolerances.iter_mut().filter(|t| t[0] == l.name && stands_on(&t[1]) == Some(l.was.as_str())) {
                    t[1] = put_on(&t[1], now);
                }
                for s in f.sizes.iter_mut().chain(&mut f.section).filter(|s| s[0] == l.name) {
                    s[1] = put_ends(&s[1], &l.was, now);
                }
            }
        });
    }

    pub fn paper_undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let Some(form) = (if back { p.undo.pop() } else { p.redo.pop() }) else {
            return self.say(if back { "Nothing to undo on this drawing." } else { "Nothing to redo on this drawing." }, true, cx);
        };
        let now = std::mem::replace(&mut p.form, form);
        if back { p.redo.push(now) } else { p.undo.push(now) }
        (p.last, p.moving) = (None, None);
        p.boxes.clear();
        self.paper_boxes(cx);
        self.paper_make(cx);
    }

    pub fn paper_pick(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        if let Some(z) = &mut p.sizing {
            // This is the second feature of the size.
            let words = at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone());
            (z.to, z.wrong) = (None, None);
            z.far.clear();
            match (words, &p.model) {
                (Some(w), Some((_, m))) if w != z.from => match m.spans(&z.from, &w) {
                    Ok((look, far)) => (z.look, z.far, z.to) = (look, far, Some(w)),
                    Err(e) => z.wrong = Some(plain(&e)),
                },
                (None, _) if at.is_some() => z.wrong = Some("No size can go to this one here. Choose a flat face, a hole or a round outside.".into()),
                _ => {}
            }
            p.at = at.filter(|i| *i < p.features.len());
            return self.paper_paint(cx);
        }
        p.moving = None;
        if p.at != at {
            (p.at, p.tol) = (at.filter(|i| *i < p.features.len()), None);
            p.boxes.retain(|k, _| k != "zone" && k != "angle");
        }
        self.paper_paint(cx);
    }

    /// Up and Down in the list of faces.
    pub fn paper_step(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(p) = self.paper.as_ref().filter(|p| !p.features.is_empty()) else { return };
        let last = p.features.len() - 1;
        let to = match p.at { None => 0, Some(i) if down => (i + 1).min(last), Some(i) => i.saturating_sub(1) };
        self.paper_pick(Some(to), cx);
    }

    /// Gives what is chosen the next free letter, or takes its letter away.
    fn paper_datum(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.paper else { return };
        let Some(words) = p.at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone()) else { return };
        if let Some(i) = p.form.datums.iter().position(|d| d[1] == words) {
            return self.paper_remove_datum(i, cx);
        }
        let mut letters = ('A'..='Z').filter(|l| !"IOQ".contains(*l)).map(String::from);
        let Some(letter) = letters.find(|l| !p.form.datums.iter().any(|d| d[0] == *l)) else { return self.say("All letters are given to datums.", false, cx) };
        let mut to = p.form.clone();
        to.datums.push([letter, words]);
        // A pattern of holes, or a face that the model has twice: the engine says why.
        if let Some(why) = p.model.as_ref().and_then(|m| m.1.refuses(&to.calls(), None)) {
            return self.say(format!("Not a datum. {}", plain(&why)), false, cx);
        }
        self.paper_change(cx, |f| *f = to);
    }

    fn paper_remove_datum(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(d) = self.paper.as_ref().and_then(|p| p.form.datums.get(i)).cloned() else { return };
        if let Some(user) = self.paper.as_ref().and_then(|p| p.form.uses(&d[0])).map(str::to_string) {
            return self.say(format!("{user} refers to the datum {}. Remove {user} first.", d[0]), false, cx);
        }
        self.paper_change(cx, |f| _ = f.datums.remove(i));
    }

    /// Opens the small form for what is chosen, with the keyboard in its zone.
    fn paper_open_tolerance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let Some(words) = p.at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone()) else { return };
        let hole = words.starts_with("hole") || words.starts_with("round");
        let kind = if hole { "position" } else { "flatness" };
        p.boxes.retain(|k, _| k != "zone" && k != "angle");
        (p.sizing, p.moving) = (None, None);
        p.tol = Some(Tol { kind: KINDS.iter().position(|k| *k == kind).unwrap_or(0), zone: String::new(), angle: String::new(), at: "RFS", datums: vec![], wrong: None });
        self.paper_boxes(cx);
        if let Some(b) = self.paper.as_ref().and_then(|p| p.boxes.get("zone")) {
            let focus = b.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
    }

    pub fn paper_close_tolerance(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return cx.notify() };
        let sized = p.sizing.is_some();
        (p.tol, p.sizing, p.moving) = (None, None, None);
        p.boxes.retain(|k, _| k != "zone" && k != "angle" && k != "limit");
        if sized {
            // The ring of its first feature goes.
            return self.paper_paint(cx);
        }
        cx.notify();
    }

    /// Begins a size at what is chosen. The next one that is chosen is where it goes to.
    fn paper_open_size(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let Some(from) = p.at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone()) else { return };
        p.boxes.retain(|k, _| k != "zone" && k != "angle" && k != "limit");
        (p.tol, p.moving) = (None, None);
        p.sizing = Some(Sizing { from, to: None, far: vec![], look: 1, limit: String::new(), wrong: None });
        self.paper_boxes(cx);
    }

    /// The right view cut open through the hole that is chosen.
    fn paper_section(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.paper else { return };
        let Some(words) = p.at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone()) else { return };
        let mut to = p.form.clone();
        // A letter that no datum has.
        let letter = ('A'..='Z').filter(|l| !"IOQ".contains(*l)).map(String::from).find(|l| !to.datums.iter().any(|d| d[0] == *l)).unwrap_or_else(|| "AA".into());
        to.section = vec![[letter, format!("through {words}")]];
        if let Some(why) = p.model.as_ref().and_then(|m| m.1.refuses(&to.calls(), None)) {
            return self.say(format!("No section. {}", plain(&why)), false, cx);
        }
        self.paper_change(cx, |f| *f = to);
    }

    /// Enter in the box of the tolerance: the size between the two, or the width of the one that is chosen.
    fn paper_enter_size(&mut self, cx: &mut Context<Self>) {
        let Some(z) = self.paper.as_ref().and_then(|p| p.sizing.as_ref()) else { return };
        match (z.to.is_some(), z.far.first().map(|f| f.0)) {
            (true, Some(axis)) => self.paper_size_along(axis, cx),
            _ => self.paper_size_width(cx),
        }
    }

    /// The size along this axis, with its line at a free place beside the view.
    fn paper_size_along(&mut self, axis: usize, cx: &mut Context<Self>) {
        let Some(p) = &self.paper else { return };
        let (Some(made), Some((_, model)), Some(z)) = (&p.made, &p.model, &p.sizing) else { return };
        let Some(to) = &z.to else { return };
        let side = made.line_free(z.look, axis, 0).0;
        let there = p.form.sizes.iter().filter(|s| behind(&s[1], side).is_some() && behind(&s[1], "from").zip(behind(&s[1], "to")).is_some_and(|(a, b)| model.spans(a, b).is_ok_and(|v| v.0 == z.look))).count();
        let line = size_line(&z.from, to, axis, side, made.line_free(z.look, axis, there).1, &z.limit);
        self.paper_take_size(line, cx);
    }

    /// A tolerance on the width of the hole or the round that the size was begun at.
    fn paper_size_width(&mut self, cx: &mut Context<Self>) {
        let Some(z) = self.paper.as_mut().and_then(|p| p.sizing.as_mut()) else { return };
        if z.limit.trim().is_empty() {
            z.wrong = Some("Enter the tolerance, such as ±0.1 or +0.02/0, or choose the second hole or face.".into());
            return cx.notify();
        }
        let line = format!("of {}, tolerance {}", z.from, z.limit.trim());
        self.paper_take_size(line, cx);
    }

    /// The line of the size that is being put on, or moved, goes through this place of the sheet.
    fn paper_place_line(&mut self, at: (f64, f64), cx: &mut Context<Self>) {
        let Some(p) = &self.paper else { return };
        let (Some(made), Some((_, model))) = (&p.made, &p.model) else { return };
        if at.0 < 0. || at.1 < 0. || at.0 > made.size.0 || at.1 > made.size.1 {
            return;
        }
        let ends = match (p.moving, &p.sizing) {
            (Some(i), _) => p.form.sizes.get(i).and_then(|s| Some((behind(&s[1], "from")?, behind(&s[1], "to")?, behind(&s[1], "tolerance").unwrap_or_default()))),
            (None, Some(z)) => z.to.as_deref().map(|to| (z.from.as_str(), to, z.limit.as_str())),
            _ => None,
        };
        let Some((from, to, limit)) = ends else { return };
        let Ok((look, far)) = model.spans(from, to) else { return };
        let axes: Vec<usize> = far.iter().map(|f| f.0).collect();
        let Some((axis, side, off)) = made.line_at(look, &axes, at) else { return };
        let line = size_line(from, to, axis, side, off, limit);
        self.paper_take_size(line, cx);
    }

    /// Puts a size on the drawing, or changes the one that is being moved. One that the engine does not take is not put on, and it says why.
    fn paper_take_size(&mut self, line: String, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let Some((_, model)) = &p.model else { return };
        let mut to = p.form.clone();
        match p.moving {
            Some(i) => match to.sizes.get_mut(i) {
                Some(s) => s[1] = line,
                None => return,
            },
            None => {
                let name = (1..).map(|n| format!("S{n}")).find(|n| !to.sizes.iter().chain(&to.tolerances).any(|x| x[0] == *n)).unwrap_or_default();
                to.sizes.push([name, line]);
            }
        }
        // A comma ends a word of the line, so it is looked at here.
        let comma = p.moving.is_none() && p.sizing.as_ref().is_some_and(|z| z.limit.contains(','));
        let why = if comma { Some("Write the tolerance with a point, such as ±0.1.".to_string()) } else { model.refuses(&to.calls(), None).map(|w| plain(&w)) };
        if let Some(why) = why {
            if p.moving.is_none() && let Some(z) = &mut p.sizing {
                z.wrong = Some(why);
                return cx.notify();
            }
            return self.say(format!("Not changed. {why}"), false, cx);
        }
        (p.sizing, p.moving) = (None, None);
        self.paper_change(cx, |f| *f = to);
    }

    /// Puts it on the drawing. One that does not belong to its feature is not taken, and the engine says why.
    fn paper_take_tolerance(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.paper else { return };
        let Some(words) = p.at.and_then(|i| p.features.get(i)).and_then(|f| f.words.clone()) else { return };
        let (Some(t), Some((_, model))) = (&mut p.tol, &p.model) else { return };
        let zone = with_unit(&t.zone, "mm");
        let kind = KINDS[t.kind];
        t.wrong = if zone.is_empty() {
            Some("Enter the zone, such as 0.2 mm.".into())
        } else if zone.contains([',', ':', ';']) || t.angle.contains([',', ':', ';']) {
            Some("Write the number with a point, such as 0.2 mm.".into())
        } else {
            None
        };
        if t.wrong.is_some() {
            return cx.notify();
        }
        let mut line = format!("kind {kind}, zone {zone}");
        if t.at != "RFS" {
            line += &format!(", at {}", t.at);
        }
        if kind == "angularity" && !t.angle.trim().is_empty() {
            line += &format!(", angle {}", with_unit(&t.angle, "deg"));
        }
        if !t.datums.is_empty() {
            line += &format!(", datum {}", t.datums.join("+"));
        }
        line += &format!(", on {words}");
        let name = (1..).map(|n| format!("T{n}")).find(|n| !p.form.tolerances.iter().any(|x| x[0] == *n)).unwrap_or_default();
        let mut to = p.form.clone();
        to.tolerances.push([name.clone(), line]);
        if let Some(why) = model.refuses(&to.calls(), Some(&name)) {
            t.wrong = Some(plain(&why));
            return cx.notify();
        }
        p.tol = None;
        self.paper_change(cx, |f| *f = to);
    }

    // ---------- files

    /// Save on this page. A part that is in no file yet is saved first, since the title block is kept beside it.
    pub fn paper_ask_save(&mut self, cx: &mut Context<Self>) {
        if self.paper.is_some() && self.paper_part().is_none() {
            if let Some(p) = &mut self.paper {
                p.save_next = true;
            }
            self.say("The part has no file yet. Save it first: the title block and the callouts are kept beside it.", true, cx);
            return self.draw_save("part", cx);
        }
        self.paper_save(cx);
    }

    pub fn paper_save(&mut self, cx: &mut Context<Self>) {
        match self.paper_put() {
            // Only what belongs to the drawing. The part has a Save of its own, and nobody should think that it was this one.
            Ok(names) if self.paper.as_ref().is_some_and(|p| p.of_drawn()) && self.drawing.as_ref().is_some_and(|d| d.dirty) => self.say(format!("Saved {names}. The part itself has changes that are not saved: save it on the Draw page."), false, cx),
            Ok(names) => self.say(format!("Saved {names}."), true, cx),
            Err(e) => self.say(e, false, cx),
        }
    }

    /// After a crash: the drawing of a new part that is back on the Draw page. Whether there was one.
    pub fn paper_left(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(name) = self.drawing.as_ref().map(|d| d.doc.name.clone()) else { return false };
        let mine = self.paper_kept(&name);
        if mine {
            self.paper_show(None, true, cx);
        }
        mine
    }

    /// Whether a drawing in no file is kept of a part with this name. Looked at without taking it: one of another part is not
    /// this window's to drop.
    fn paper_kept(&self, name: &str) -> bool {
        let kept = self.drafts.look(&unfiled("drawing"), "");
        kept.and_then(|d| Form::from_json(&d.text)).is_some_and(|f| f.2 == name)
    }

    /// The part was saved in another place than before. The title block and the callouts that are open go along with it, by the
    /// save that follows. What else lies beside the old file stays there, and that is what to say.
    pub fn paper_moved(&mut self, old: &Path) -> &'static str {
        let mut along = false;
        if let Some(p) = self.paper.as_mut().filter(|p| p.of_drawn() && !p.unwritten) {
            p.base.clear();
            (p.save_next, along) = (true, true);
        }
        let stays = ["title", "callouts", "check"].into_iter().any(|e| (e == "check" || !along) && beside(old, e).is_file());
        match (stays, along) {
            (false, _) => "",
            (true, true) => " The calculation sheet beside the old one was not copied.",
            (true, false) => " The files beside the old one, such as its title block or its sheet, were not copied.",
        }
    }

    /// Writes the title block and the callouts beside the part, and says their names.
    fn paper_put(&mut self) -> Result<String, String> {
        let part = self.paper_part().ok_or("Not saved: the part has no file yet. Save it on the Draw page first.")?;
        let Some(p) = &mut self.paper else { return Err("Not saved: no drawing is open.".into()) };
        p.stand_by(&name_of(&part));
        if let Some(first) = p.form.halves().into_iter().next() {
            return Err(format!("Not saved. Still missing: {first}."));
        }
        let scale = if p.form.scale.is_empty() { p.scale.clone() } else { p.form.scale.clone() };
        if scale.is_empty() {
            return Err("Not saved: no scale is known before the sheet was drawn. Choose one, or wait for the sheet.".into());
        }
        let title = (beside(&part, "title"), p.form.title_text(&scale, p.exported.as_ref()));
        // With the last callout gone the file says so. It is not deleted.
        let calls = beside(&part, "callouts");
        let calls = (p.form.calls_text().is_some() || calls.exists()).then(|| (calls, p.form.calls()));
        // A new part that was saved in a place where the files of another drawing are.
        if p.beside.as_ref() != Some(&part) {
            p.beside = Some(part.clone());
            let mut there = vec![];
            for (i, f) in [Some(&title), calls.as_ref()].into_iter().enumerate().filter_map(|(i, f)| Some((i, f?))).filter(|f| f.1.0.exists()) {
                p.watch[i] = Watch::of(&f.0);
                there.push(name_of(&f.0));
            }
            if !there.is_empty() {
                return Err(format!("Not saved: {} is there already. Save again to write over it.", there.join(" and ")));
            }
        }
        // Both are looked at before one is written.
        let mut free = true;
        for (i, f) in [Some(&title), calls.as_ref()].into_iter().enumerate().filter_map(|(i, f)| Some((i, f?))) {
            free &= p.watch[i].may_write(&f.0);
        }
        if !free {
            return Err(quarter_kit::disk::CHANGED.into());
        }
        let mut names = vec![];
        for (i, f) in [Some(&title), calls.as_ref()].into_iter().enumerate().filter_map(|(i, f)| Some((i, f?))) {
            if let Err(e) = statics::shop::replace(&f.0, f.1.as_bytes()) {
                // It is always beside its part, so the part is what gets another place.
                let next = if p.of_drawn() { "Save the part on the Draw page. If its folder cannot be written, another one is asked for, and the drawing goes along." } else { "Copy the part to a folder that you can write to, and make the drawing there." };
                p.save_next = p.of_drawn();
                // What was written until here is no change that somebody else made.
                p.kept = Behind::of([beside(&part, "title"), beside(&part, "callouts")]);
                return Err(format!("Not saved: {}: {e}. {next}", name_of(&f.0)));
            }
            p.watch[i].set(Some(&f.0));
            names.push(name_of(&f.0));
        }
        (p.base, p.unwritten, p.save_next) = (p.json(""), false, false);
        p.kept = Behind::of([beside(&part, "title"), beside(&part, "callouts")]);
        let drawn = p.of_drawn();
        self.drafts.done(&title.0);
        if drawn {
            self.drafts.done(&unfiled("drawing"));
        }
        Ok(names.join(" and "))
    }

    /// Asks where, and writes the sheet that is on screen now.
    pub fn paper_export(&mut self, ending: &'static str, cx: &mut Context<Self>) {
        // From the menu on another page, or after a file changed: never the sheet of the part before.
        if let Some(no) = self.paper_last_look(None, cx) {
            return self.say(no, false, cx);
        }
        let Some(p) = &self.paper else { return self.say("No drawing is open. Make one from a part on the Draw or Inspect page.", false, cx) };
        let (Some(made), Some((_, model))) = (p.made.clone().filter(|_| p.current), &p.model) else {
            let why = p.wrong.clone().unwrap_or_else(|| "The sheet is still being drawn. Try again in a moment.".into());
            return self.say(format!("Not saved. {why}"), false, cx);
        };
        let (source, revision) = (model.source.clone(), p.form.text[REVISION].trim().to_string());
        let part = self.paper_part();
        let stem = Path::new(&source.0).file_stem().unwrap_or_default().to_string_lossy().replace(['/', '\\', ':'], "-");
        let name = if revision.is_empty() { format!("{stem}.{ending}") } else { format!("{stem}-{}.{ending}", revision.replace(['/', '\\', ':'], "-")) };
        let dir = quarter_kit::save::dir(part.as_ref().and_then(|f| f.parent()));
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, ending);
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| {
                    // The files may have been written again while the dialog was open.
                    if let Some(no) = s.paper_last_look(Some(&made), cx) {
                        return s.say(no, false, cx);
                    }
                    s.paper_write(&f, ending, &made, source, revision, cx);
                }).ok();
            }
        })
        .detach();
    }

    /// How far the part bends under a load, on a page of Calculations that begins with this part.
    pub fn paper_stress(&mut self, cx: &mut Context<Self>) {
        match self.paper.as_ref().and_then(|p| p.file.clone()) {
            Some(f) if crate::mass::is_step(&name_of(&f)) => self.stress_open(&f, cx),
            _ => self.say("This is worked out from a STEP file. Export the part as STEP on the Draw page, open that file, and press Make drawing… and then this button again.", false, cx),
        }
    }

    /// The outline of a flat part at 1:1, for a laser or a water jet. It is of the part, so it needs no sheet and no title block.
    pub fn paper_cut(&mut self, cx: &mut Context<Self>) {
        if let Some(no) = self.paper_last_look(None, cx) {
            return self.say(no, false, cx);
        }
        let Some((_, model)) = self.paper.as_ref().and_then(|p| p.model.clone()).filter(|m| Some(&m.0) == self.paper_key().as_ref()) else { return self.say("Not saved. The part is still being read. Try again in a moment.", false, cx) };
        let outline = match model.outline() {
            Ok(o) => o,
            Err(e) => return self.say(format!("No cut file: {} Save the sheet as DXF for a drawing of this part.", plain(&e)), false, cx),
        };
        let part = self.paper_part();
        let stem = Path::new(&model.source.0).file_stem().unwrap_or_default().to_string_lossy().replace(['/', '\\', ':'], "-");
        let dir = quarter_kit::save::dir(part.as_ref().and_then(|f| f.parent()));
        let name = format!("{stem}-cut-{}mm.dxf", statics::partdrawing::size(outline.thick));
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, "dxf");
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| {
                    // The part may have been changed while the dialog was open.
                    if let Some(no) = s.paper_last_look(None, cx) {
                        return s.say(no, false, cx);
                    }
                    if s.paper.as_ref().and_then(|p| p.model.as_ref()).is_none_or(|m| !Arc::ptr_eq(&m.1, &model)) {
                        return s.say("Not saved: the part has changed since you asked for it. Save it again.", false, cx);
                    }
                    match statics::shop::replace(&f, outline.dxf().as_bytes()) {
                        Ok(()) => {
                            let said = format!("Saved {}: {}.", f.display(), outline.about());
                            quarter_kit::report::saved_as(&said, &f);
                            s.say(said, true, cx);
                        }
                        Err(e) => s.say(format!("Not saved: {e}."), false, cx),
                    }
                }).ok();
            }
        })
        .detach();
    }

    pub fn paper_write(&mut self, file: &Path, ending: &str, made: &Made, source: (String, String), revision: String, cx: &mut Context<Self>) {
        if let Err(e) = made.bytes(ending).and_then(|b| statics::shop::replace(file, &b).map_err(|e| e.to_string())) {
            return self.say(format!("Not saved: {}.", e.trim_end_matches('.')), false, cx);
        }
        let mut more = String::new();
        if let Some(p) = &mut self.paper {
            // The first export of a revision says which part it is of. A later one does not change that, or a part that moved on
            // under the same revision would no longer be told.
            if !revision.is_empty() && p.exported.as_ref().is_none_or(|e| e.revision != revision || e.file != source.0) {
                p.exported = Some(Exported { revision, file: source.0, sha256: source.1 });
            }
        }
        if self.paper.is_some() && self.paper_part().is_none() {
            let said = format!("Saved {}. The title block is kept with the part, once you save that.", file.display());
            quarter_kit::report::saved_as(&said, file);
            return self.say(said, true, cx);
        }
        let good = match self.paper.as_ref().is_some_and(|p| p.is_dirty() || p.unwritten).then(|| self.paper_put()) {
            None => true,
            Some(Ok(names)) => {
                more = format!(" Its title block is kept in {names}.");
                true
            }
            Some(Err(e)) => {
                more = format!(" Its title block is not kept yet. {e}");
                false
            }
        };
        let said = format!("Saved {}.{more}", file.display());
        quarter_kit::report::saved_as(&said, file);
        self.say(said, good, cx);
    }

    // ---------- how it looks

    pub fn paper_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some(p) = &self.paper else {
            let drawn = self.drawing.is_some();
            return quarter_kit::dock::region(t).flex().flex_1().child(message(t, "ruler", "Make a drawing", &["A sheet with three views, the sizes measured on the part, a title block, datums and tolerances. It is drawn again when you change the part, and is saved as PDF, DXF or SVG.".into()], Some(div().debug_selector(|| "no-drawing".into()).flex().flex_wrap().justify_center().gap_2()
                .when(drawn, |d| d.child(button(t, "paper-of-drawn", "Of the part on Draw", Some("box"), Kind::Primary, cx.listener(|s, _, _, cx| s.paper_open(None, cx)))))
                .child(button(t, "paper-file", "Open part…", Some("folder-open"), if drawn { Kind::Quiet } else { Kind::Primary }, cx.listener(|s, _, _, cx| s.ask_open(cx))))
                .child(button(t, "paper-example", "Try the example", Some("ruler"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_sample(cx))))
                .into_any_element())));
        };
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(self.paper_sheet(p, cx)).child(
            quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(368.)).min_h_0().child(
                div().id("paper-form").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().p_4().gap_2()
                    .child(self.paper_title(p, cx)).child(self.paper_features(p, cx)).child(self.paper_checks(p)),
            ),
        )
    }

    fn paper_sheet(&self, p: &Paper, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let name = self.paper_part().map_or_else(|| "Part without a file yet".to_string(), |f| name_of(&f));
        let bar = div().flex().flex_none().flex_wrap().items_center().gap_2().px_3().py_2()
            .child(div().flex_1().min_w_0().child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(name)).child(div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(if p.is_dirty() { "Title block and callouts: changed" } else if p.unwritten { "Title block and callouts: not saved yet" } else { "Title block and callouts: saved" })))
            .child(icon_button(t, "paper-undo", "undo-2", format!("Undo   {}", quarter_kit::key_text("ctrl-z")), false, cx.listener(|s, _, _, cx| s.paper_undo(true, cx))))
            .child(icon_button(t, "paper-redo", "redo-2", format!("Redo   {}", quarter_kit::key_text("ctrl-y")), false, cx.listener(|s, _, _, cx| s.paper_undo(false, cx))))
            .child(button(t, "paper-save", "Save", Some("save"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_ask_save(cx))))
            .child(button(t, "paper-stress", "Stress…", Some("weight"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_stress(cx))))
            .child(button(t, "paper-cut", "Cut file 1:1…", Some("slice"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_cut(cx))))
            .child(button(t, "paper-svg", "SVG…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_export("svg", cx))))
            .child(button(t, "paper-dxf", "DXF…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_export("dxf", cx))))
            .child(button(t, "paper-pdf", "Save PDF…", Some("download"), Kind::Primary, cx.listener(|s, _, _, cx| s.paper_export("pdf", cx))));
        // The part is another one than the one that this revision was exported from.
        let moved = p.made.as_ref().filter(|_| !self.paper_late(p)).and_then(|m| m.checks.iter().find(|x| x.name == "the revision and the part")).map(|x| plain(&x.detail));
        let line = self.papering.as_ref().and_then(|j| j.line(t, "statics", "paper-stop", cx, cx.listener(|s, _, _, cx| s.paper_stop(cx))));
        // The callouts that have one place to go to go there with one press.
        let moves: Vec<(&str, &str)> = p.gone.iter().filter_map(|l| Some((l.name.as_str(), l.now.as_deref()?))).collect();
        let follow = match moves.as_slice() {
            [] => None,
            [(name, to)] => Some(format!("Put {name} on {to}")),
            all => Some(format!("Put these {} on their new places", all.len())),
        };
        let body = match (&p.wrong, &p.made) {
            (Some(why), _) => div().size_full().flex().child(message(t, "alert", "There is no drawing", std::slice::from_ref(why), Some(div().flex().flex_wrap().justify_center().gap_2()
                .children(follow.map(|words| div().debug_selector(|| "paper-follow".into()).child(button(t, "paper-follow", words, None, Kind::Primary, cx.listener(|s, _, _, cx| s.paper_follow(cx))))))
                .child(button(t, "paper-again", "Draw again", Some("refresh-cw"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_make(cx))))
                .into_any_element())).debug_selector(|| "paper-wrong".into())),
            (None, None) => div().size_full().flex().items_center().justify_center().children(line),
            (None, Some(_)) => div().relative().size_full().child(div().size_full().when(self.paper_late(p), |d| d.opacity(0.35)).child(p.view.clone()))
                .when(self.paper_late(p), |d| d.child(div().absolute().top_3().left_0().right_0().flex().justify_center().child(div().flex().items_center().min_h(px(32.)).px_4().rounded_full().bg(c(quarter_kit::tokens::colour(t, "pill"))).shadow(quarter_kit::look::float_shadow(t)).text_color(c(t.ink_2)).map(|d| match line { Some(l) => d.child(l), None => d.child("Being drawn again") })))),
        };
        quarter_kit::dock::region(t).flex().flex_col().flex_1().min_w_0().min_h_0()
            .child(bar)
            .children(moved.map(|w| div().debug_selector(|| "paper-moved".into()).flex().flex_none().items_center().gap_2().mx_3().mb_2().p_2().rounded(px(10.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().min_w_0().child(w))))
            .children(self.paper_held().map(|w| div().debug_selector(|| "paper-held".into()).flex().flex_none().items_center().gap_2().mx_3().mb_2().p_2().rounded(px(10.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().min_w_0().child(w.clone()))))
            .child(div().flex_1().min_h_0().child(body))
    }

    /// The sheet is not the one of now, and that takes long enough to be seen. Every letter in the title block lays the sheet out
    /// again: the page does not blink for that. A sheet of another part is gone at once, and nothing is saved from either.
    fn paper_late(&self, p: &Paper) -> bool {
        !p.current && self.papering.as_ref().is_none_or(|j| j.words().is_some())
    }

    fn paper_box(&self, p: &Paper, key: &str) -> Div {
        div().h(px(30.)).px_2().flex().items_center().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(&self.theme, "fill"))).child(div().flex_1().min_w_0().children(p.boxes.get(key).cloned()))
    }

    fn paper_field(&self, p: &Paper, name: &'static str, key: String) -> Div {
        div().flex().flex_col().flex_1().min_w_0().gap_1().child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(self.theme.ink_2)).child(name)).child(self.paper_box(p, &key))
    }

    /// A box that opens a list to choose from.
    fn paper_list(&self, id: &'static str, name: &'static str, now: String, all: Vec<String>, pick: fn(&mut Statics, usize, &mut Context<Statics>), cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let open = self.open_choice == Some(id);
        div().flex().flex_col().flex_none().gap_1().child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(name))
            .child(quarter_kit::reach(t, div().id(id)).role(Role::Button).aria_label(name).aria_expanded(open).flex().items_center().h(px(30.)).px_2p5().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).cursor_pointer().hover(|h| h.bg(c(quarter_kit::tokens::colour(t, "fill_hover"))))
                .child(div().flex_1().min_w_0().truncate().child(now.clone())).child(icon(if open { "chevron-up" } else { "chevron-down" }, 14., c(t.ink_3)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.open_choice = if s.open_choice == Some(id) { None } else { Some(id) };
                    cx.notify();
                })))
            .when(open, |d| d.child(div().flex().flex_col().rounded(px(10.)).p_1().children(all.into_iter().enumerate().map(|(i, w)| {
                let words = SharedString::from(w.clone());
                quarter_kit::reach(t, div().id(SharedString::from(format!("{id} {i}")))).role(Role::ListItem).aria_label(words.clone()).flex().items_center().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).when(w == now, |d| d.font_weight(FontWeight::MEDIUM)).child(words)
                    .on_click(cx.listener(move |s, _, _, cx| pick(s, i, cx)))
            }))))
    }

    fn paper_title(&self, p: &Paper, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let (a, b) = (cx.entity().downgrade(), cx.entity().downgrade());
        let field = |i: usize| self.paper_field(p, FIELDS[i].1, format!("t.{i}"));
        let scales: Vec<String> = std::iter::once("Largest that has room".to_string()).chain(SCALES.iter().map(|s| s.to_string())).collect();
        let now = if p.form.scale.is_empty() { if p.scale.is_empty() { scales[0].clone() } else { format!("{}, {}", scales[0], p.scale) } } else { p.form.scale.clone() };
        // A line for each thing that is missing, in red: the sheet says NOT ENTERED there.
        let gaps = p.form.gaps();
        let halves = p.form.halves();
        let red = |s: String| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.removed_ink)).child(s);
        div().flex().flex_col().flex_none().gap_2()
            .child(small_title(t, "Title block"))
            .child(div().flex().gap_2().child(field(0)).child(div().flex().flex_col().flex_none().w(px(84.)).child(field(REVISION))))
            .child(field(1)).child(field(MATERIAL))
            .when(p.of_drawn() && !p.material.is_empty() && p.material != p.form.text[MATERIAL], |d| d.child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.changed_ink)).child(format!("The part on the Draw page says {}.", p.material))))
            .child(field(4))
            .child(div().flex().child(choice(t, "paper-size", &SHEETS, &p.form.sheet, move |v, _, cx| _ = a.update(cx, |s, cx| s.paper_change(cx, |f| f.sheet = v.into())))))
            .child(div().flex().child(choice(t, "paper-angle", &ANGLES, if p.form.third { "third" } else { "first" }, move |v, _, cx| _ = b.update(cx, |s, cx| s.paper_change(cx, |f| f.third = v == "third")))))
            .child(self.paper_list("paper-scale", "Scale", now, scales, |s, i, cx| s.paper_change(cx, |f| f.scale = i.checked_sub(1).and_then(|i| SCALES.get(i)).map(|x| x.to_string()).unwrap_or_default()), cx))
            .children(PEOPLE.map(|i| div().flex().gap_2().child(field(i)).child(div().flex().flex_col().flex_none().w(px(110.)).child(field(i + 1)))))
            .child(div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child("A typed name is no signature."))
            .child(div().flex().items_center().pt_1().child(div().flex_1().child(small_title(t, "Changes"))).child(icon_button(t, "paper-change-add", "plus", "Add a line to the list of changes", false, cx.listener(|s, _, _, cx| s.paper_change(cx, |f| {
                let rev = f.text[REVISION].trim().to_string();
                let rev = if f.changes.iter().any(|x| x[0].trim() == rev) { String::new() } else { rev };
                f.changes.push([rev, String::new(), String::new(), String::new()]);
            }))).size(px(24.))))
            .children((0..p.form.changes.len()).map(|i| {
                let cell = |k: usize| self.paper_box(p, &format!("c.{i}.{k}"));
                div().flex().flex_col().gap_1().p_2().rounded(px(10.)).bg(c(t.surface_sunken))
                    .child(div().flex().items_center().gap_1().child(cell(0).w(px(56.)).flex_none()).child(cell(1).flex_1().min_w_0()).child(icon_button(t, ("paper-change-x", i), "x", "Remove this line", false, cx.listener(move |s, _, _, cx| s.paper_change(cx, |f| if i < f.changes.len() { f.changes.remove(i); }))).size(px(20.))))
                    .child(div().flex().gap_1().child(cell(2).w(px(110.)).flex_none()).child(cell(3).flex_1().min_w_0()))
            }))
            .when(!gaps.is_empty() || !halves.is_empty(), |d| d.child(div().debug_selector(|| "paper-gaps".into()).flex().flex_col().gap_1().pt_1()
                .when(!gaps.is_empty(), |d| d.child(red(format!("Not entered: {}.", gaps.join(", ")))))
                .children(halves.into_iter().map(|h| red(format!("{h}."))))))
    }

    fn paper_features(&self, p: &Paper, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let note = |s: String| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(s);
        let chosen = p.at.and_then(|i| p.features.get(i));
        let list = p.features.iter().enumerate().map(|(i, f)| {
            let on = p.at == Some(i);
            let letter = f.words.as_ref().and_then(|w| p.form.datums.iter().find(|d| d[1] == *w)).map(|d| d[0].clone());
            quarter_kit::reach(t, div().id(("paper-feature", i))).role(Role::ListItem).aria_label(SharedString::from(f.label.clone())).aria_selected(on).flex().flex_none().items_center().gap_2().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover)))).when(f.words.is_none(), |d| d.text_color(c(t.ink_2)))
                .child(div().flex_1().min_w_0().child(f.label.clone()))
                .children(letter.map(|l| div().flex_none().px_2().rounded_full().bg(c(quarter_kit::tokens::colour(t, "fill"))).text_size(px(quarter_kit::scale::LABEL)).child(l)))
                // The keyboard goes to the next row by itself, and what is chosen goes along.
                .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| if !e.keystroke.modifiers.modified() {
                    match e.keystroke.key.as_str() {
                        "down" => s.paper_pick(Some((i + 1).min(s.paper.as_ref().map_or(0, |p| p.features.len().saturating_sub(1)))), cx),
                        "up" => s.paper_pick(Some(i.saturating_sub(1)), cx),
                        _ => {}
                    }
                }))
                .on_click(cx.listener(move |s, _, _, cx| s.paper_pick(Some(i), cx)))
        });
        let says = match chosen {
            None => Some("Choose one here or on the sheet, then give it a size, a datum or a tolerance.".to_string()),
            Some(f) if f.words.is_none() => Some("No size, datum or tolerance can stand on this one here.".to_string()),
            _ => None,
        };
        let is = chosen.and_then(|f| f.words.as_ref()).and_then(|w| p.form.datums.iter().find(|d| d[1] == *w)).map(|d| d[0].clone());
        let can = chosen.is_some_and(|f| f.words.is_some());
        let called = |id: SharedString, name: String, words: String, on: Box<dyn Fn(&mut Statics, &mut Context<Statics>)>| div().flex().items_center().gap_2().pl_2().pr_1().min_h(px(28.)).rounded(px(10.)).bg(c(t.surface_sunken)).child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(name)).child(div().flex_1().min_w_0().text_size(px(quarter_kit::scale::LABEL)).child(words)).child(icon_button(t, id, "x", "Remove", false, cx.listener(move |s, _, _, cx| on(s, cx))).size(px(20.)));
        div().flex().flex_col().flex_none().gap_2().pt_3()
            .child(small_title(t, "Faces, holes and rounds"))
            .child(div().id("paper-features").flex().flex_col().flex_none().max_h(px(230.)).overflow_y_scroll().follows_focus().children(list))
            .children(says.map(note))
            .when(can && p.sizing.is_none(), |d| d.child(div().flex().flex_wrap().gap_2()
                .when(chosen.is_some_and(|f| f.look != 0 && f.marks.len() == 1 && f.words.as_ref().is_some_and(|w| w.starts_with("hole") || w.starts_with("round"))), |d| d.child(button(t, "paper-section", "Section through it", Some("slice"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_section(cx)))))
                .child(button(t, "paper-size-open", "Size…", Some("ruler"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_open_size(cx))))
                .child(button(t, "paper-datum", is.as_ref().map_or_else(|| "Datum".to_string(), |l| format!("Remove datum {l}")), None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_datum(cx))))
                .child(button(t, "paper-tolerance", "Tolerance…", None, Kind::Quiet, cx.listener(|s, _, w, cx| s.paper_open_tolerance(w, cx))))))
            .children(p.tol.as_ref().map(|x| self.paper_tolerance(p, x, cx)))
            .children(p.sizing.as_ref().map(|z| self.paper_sizing(p, z, cx)))
            .when(p.moving.is_some(), |d| d.child(note("Click on the sheet where the line has to stand. Esc cancels.".to_string())))
            .children(p.form.datums.iter().enumerate().map(|(i, d)| called(SharedString::from(format!("paper-datum-x {i}")), d[0].clone(), format!("datum on {}", d[1]), Box::new(move |s, cx| s.paper_remove_datum(i, cx)))))
            .children(p.form.tolerances.iter().enumerate().map(|(i, x)| called(SharedString::from(format!("paper-tolerance-x {i}")), x[0].clone(), x[1].clone(), Box::new(move |s, cx| s.paper_change(cx, |f| if i < f.tolerances.len() { f.tolerances.remove(i); })))))
            .children(p.form.section.iter().map(|x| called(SharedString::from("paper-section-x"), format!("{0}-{0}", x[0]), format!("section {}", x[1]), Box::new(|s, cx| s.paper_change(cx, |f| f.section.clear())))))
            .children(p.form.sizes.iter().enumerate().map(|(i, x)| {
                let row = called(SharedString::from(format!("paper-size-x {i}")), x[0].clone(), x[1].clone(), Box::new(move |s, cx| s.paper_change(cx, |f| if i < f.sizes.len() { f.sizes.remove(i); })));
                // The tolerance of a width has no line to move.
                row.when(behind(&x[1], "to").is_some(), |d| d.child(icon_button(t, ("paper-size-move", i), "ruler", "Move its line", p.moving == Some(i), cx.listener(move |s, _, _, cx| {
                    s.paper_close_tolerance(cx);
                    if let Some(p) = &mut s.paper {
                        p.moving = Some(i);
                    }
                    cx.notify();
                })).size(px(20.))))
            }))
    }

    fn paper_sizing(&self, p: &Paper, z: &Sizing, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let round = z.to.is_none() && ["hole", "round"].iter().any(|w| z.from.starts_with(w));
        let says = match &z.to {
            None if round => format!("From {}. Choose the second hole or face, on the sheet or in the list. Or enter a tolerance for its diameter.", z.from),
            None => format!("From {}. Choose the second hole or face, on the sheet or in the list.", z.from),
            Some(to) => format!("From {} to {to}. Click on the sheet where the line has to stand, or press a button.", z.from),
        };
        div().debug_selector(|| "paper-size-form".into()).flex().flex_col().gap_2().p_3().rounded(px(16.)).bg(c(t.surface_sunken))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(says))
            .child(self.paper_field(p, "Tolerance, mm. Empty: the general one", "limit".into()))
            .children(z.wrong.as_ref().map(|w| div().debug_selector(|| "paper-size-refused".into()).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.removed_ink)).child(w.clone())))
            .child(div().flex().flex_wrap().gap_2()
                .children(z.far.iter().map(|(axis, far)| {
                    let axis = *axis;
                    button(t, ("paper-size-along", axis), format!("{} mm along {}", statics::partdrawing::size(*far), ["x", "y", "z"][axis]), None, Kind::Primary, cx.listener(move |s, _, _, cx| s.paper_size_along(axis, cx)))
                }))
                .when(round, |d| d.child(button(t, "paper-size-width", "Put on the diameter", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_size_width(cx)))))
                .child(button(t, "paper-size-cancel", "Cancel", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_close_tolerance(cx)))))
    }

    fn paper_tolerance(&self, p: &Paper, x: &Tol, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let me = cx.entity().downgrade();
        let kind = KINDS[x.kind];
        div().debug_selector(|| "paper-tolerance-form".into()).flex().flex_col().gap_2().p_3().rounded(px(16.)).bg(c(t.surface_sunken))
            .child(self.paper_list("paper-kind", "Kind", kind.to_string(), KINDS.iter().map(|k| k.to_string()).collect(), |s, i, cx| {
                s.open_choice = None;
                if let Some(x) = s.paper.as_mut().and_then(|p| p.tol.as_mut()) {
                    (x.kind, x.wrong) = (i.min(KINDS.len() - 1), None);
                }
                cx.notify();
            }, cx))
            .child(div().flex().gap_2().child(self.paper_field(p, "Zone, mm", "zone".into())).when(kind == "angularity", |d| d.child(self.paper_field(p, "Angle, deg", "angle".into()))))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Material condition"))
            .child(div().flex().child(choice(t, "paper-at", &CONDITIONS, x.at, move |v, _, cx| _ = me.update(cx, |s, cx| {
                if let Some(x) = s.paper.as_mut().and_then(|p| p.tol.as_mut()) {
                    (x.at, x.wrong) = (v, None);
                }
                cx.notify();
            }))))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(if p.form.datums.is_empty() { "Datums: none yet. Choose a face above and press Datum.".to_string() } else if x.datums.is_empty() { "Datums, in their order".to_string() } else { format!("Datums: {}", x.datums.join(", then ")) }))
            .child(div().flex().flex_wrap().gap_1().children(p.form.datums.iter().map(|d| {
                let (letter, on) = (d[0].clone(), x.datums.contains(&d[0]));
                quarter_kit::reach(t, div().id(SharedString::from(format!("paper-to {letter}")))).role(Role::CheckBox).aria_label(SharedString::from(format!("Datum {letter}"))).aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False }).flex().items_center().h(px(26.)).px_3().rounded_full().cursor_pointer().when(on, |d| d.bg(c(quarter_kit::tokens::colour(t, "fill_hover"))).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.bg(c(quarter_kit::tokens::colour(t, "fill")))).child(letter.clone())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(x) = s.paper.as_mut().and_then(|p| p.tol.as_mut()) {
                            match x.datums.iter().position(|d| *d == letter) { Some(i) => _ = x.datums.remove(i), None => x.datums.push(letter.clone()) }
                            x.wrong = None;
                        }
                        cx.notify();
                    }))
            })))
            .children(x.wrong.as_ref().map(|w| div().debug_selector(|| "paper-refused".into()).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.removed_ink)).child(w.clone())))
            .child(div().flex().gap_2()
                .child(button(t, "paper-take", "Put on the drawing", None, Kind::Primary, cx.listener(|s, _, _, cx| s.paper_take_tolerance(cx))))
                .child(button(t, "paper-cancel", "Cancel", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_close_tolerance(cx)))))
    }

    /// What the engine says of the drawing, the worst first. Nothing stands here once the sheet is seen to be drawn again.
    fn paper_checks(&self, p: &Paper) -> Div {
        let t = &self.theme;
        let Some(made) = p.made.as_ref().filter(|_| !self.paper_late(p)) else { return div() };
        let mut all: Vec<&statics::verdict::Check> = made.checks.iter().collect();
        all.sort_by_key(|x| match x.say { Say::Fail => 0, Say::NotChecked => 1, Say::Pass => 2 });
        div().flex().flex_col().flex_none().gap_2().pt_3().child(small_title(t, "Checks"))
            .children(all.into_iter().map(|x| {
                let (glyph, ink, edge, bg) = match x.say { Say::Pass => ("circle-check", t.added_ink, t.added_edge, t.added_bg), Say::Fail => ("circle-x", t.removed_ink, t.removed_edge, t.removed_bg), Say::NotChecked => ("alert", t.changed_ink, t.changed_edge, t.changed_bg) };
                div().flex().items_start().gap_2().p_2().rounded(px(10.)).bg(c(bg)).child(icon(glyph, 16., c(edge)))
                    .child(div().flex_1().min_w_0().child(div().child(x.name.clone())).child(div().text_size(px(quarter_kit::scale::LABEL)).font_weight(FontWeight::SEMIBOLD).text_color(c(ink)).child(statics::verdict::word(x.say))).child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(plain(&x.detail))))
            }))
            .children(made.notes.iter().map(|n| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).line_height(relative(1.4)).child(n.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 x 40 x 6 mm with one hole of 8 mm in its middle.
    const PLATE: &str = "name = \"Plate\"\nmaterial = \"Aluminum 6061-T6\"\n\n[values]\nwide = \"60 mm\"\n\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\non = \"ground\"\nby = \"6 mm\"\nshape = [{ rect = [\"wide\", \"40 mm\"] }]\n\n[[step]]\nname = \"Bore\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nshape = [{ circle = \"8 mm\" }]\n";
    /// What a person types into the title block, by the places of the boxes.
    const TYPED: [(usize, &str); 10] = [(0, "BR-10"), (REVISION, "A"), (4, "ISO 2768-m"), (5, "Ann Poe"), (6, "2026-12-20"), (7, "Bo Lund"), (8, "2026-12-21"), (9, "Cy Dent"), (10, "2026-12-22"), (1, "Plate")];

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-paper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Opens the drawing of a part of the Draw page.
    fn drawn(s: &Entity<Statics>, text: &str, path: Option<PathBuf>, cx: &mut gpui::VisualTestContext) {
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(text).unwrap(), path, cx);
            s.paper_open(None, cx);
        });
        cx.run_until_parked();
    }

    fn sheet(s: &Entity<Statics>, cx: &mut gpui::VisualTestContext) -> Arc<Made> {
        s.read_with(cx, |s, _| {
            let p = s.paper.as_ref().expect("a drawing");
            assert!(p.current && s.papering.is_none(), "no sheet: {:?}", p.wrong);
            p.made.clone().expect("a sheet")
        })
    }

    fn typed(s: &Entity<Statics>, all: &[(usize, &str)], cx: &mut gpui::VisualTestContext) {
        s.update(cx, |s, cx| all.iter().for_each(|(i, t)| s.paper_typed(&format!("t.{i}"), t.to_string(), cx)));
        cx.run_until_parked();
    }

    fn has(m: &Made, words: &str) -> bool {
        m.sheet.words.iter().any(|w| w.3 == words)
    }

    fn check(m: &Made, name: &str) -> Option<Say> {
        m.checks.iter().find(|c| c.name == name).map(|c| c.say)
    }

    /// Chooses the feature with these words.
    fn choose(s: &Entity<Statics>, words: &str, cx: &mut gpui::VisualTestContext) {
        s.update(cx, |s, cx| {
            let at = s.paper.as_ref().unwrap().features.iter().position(|f| f.words.as_deref() == Some(words));
            assert!(at.is_some(), "no {words}");
            s.paper_pick(at, cx);
        });
    }

    #[gpui::test]
    fn the_example_opens_with_datums_and_a_position_tolerance_in_one_press(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.paper_sample(cx));
        cx.run_until_parked();
        let m = sheet(&s, cx);
        assert!(["A", "B", "C"].iter().all(|d| has(&m, d)) && m.sheet.lines.iter().any(|l| l.1 == Ink::Callout));
        assert_eq!(check(&m, "T1, callout"), Some(Say::Pass));
        assert!(has(&m, "44") && has(&m, "SCALE 2:1"), "the width of the plate, at the largest scale with room: {:?}", m.sheet.words);
        // What nobody typed is said on the page and stands on the sheet.
        assert!(cx.debug_bounds("paper-gaps").is_some());
        assert!(has(&m, "PART NO. NOT ENTERED") && has(&m, "DRAFT"));
        assert_eq!((check(&m, "the title block is filled in"), check(&m, "drawn, checked and approved")), (Some(Say::NotChecked), Some(Say::NotChecked)));
        assert_eq!(check(&m, "every face has its size") == Some(Say::NotChecked), has(&m, "NOT EVERY FACE HAS ITS SIZE"));
        assert!(!s.read_with(cx, |s, _| s.paper.as_ref().unwrap().is_dirty()), "an example is nothing to lose");
        typed(&s, &TYPED, cx);
        let m = sheet(&s, cx);
        assert!(has(&m, "PART NO. BR-10") && !has(&m, "DRAFT") && cx.debug_bounds("paper-gaps").is_none());
    }

    /// The drawing of the window, and the one that the command makes from the exported STEP and the two files beside the part.
    #[gpui::test]
    fn the_command_draws_the_same_dxf_from_the_exported_step(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("same");
        s.update(cx, |s, cx| s.paper_sample(cx));
        cx.run_until_parked();
        typed(&s, &TYPED, cx);
        let (part, step, mine, theirs) = (dir.join("mount.part"), dir.join("mount.step"), dir.join("mine.dxf"), dir.join("theirs.dxf"));
        s.update(cx, |s, cx| {
            s.draw_to(&part, "part", cx);
            s.paper_save(cx);
            s.draw_to(&step, "step", cx);
            s.paper_make(cx);
        });
        cx.run_until_parked();
        let m = sheet(&s, cx);
        s.update(cx, |s, cx| {
            let source = s.paper.as_ref().unwrap().model.as_ref().unwrap().1.source.clone();
            assert_eq!(source.0, "mount.part");
            s.paper_write(&mine, "dxf", &m, source, "A".into(), cx);
        });
        let said = s.read_with(cx, |s, _| s.notice.clone()).unwrap();
        assert!(said.1 && quarter_kit::report::saved_for(&said.0).as_ref() == Some(&mine), "the notice has the Open button: {said:?}");
        let word = |p: &Path| p.to_string_lossy().into_owned();
        let (_, err, code) = statics::partdrawing::cli(&[word(&step), "--title".into(), word(&beside(&part, "title")), "--callouts".into(), word(&beside(&part, "callouts")), "--to".into(), word(&theirs)]);
        assert_ne!(code, 2, "{err}");
        let (a, b) = (std::fs::read(&mine).unwrap(), std::fs::read(&theirs).unwrap());
        assert!(!a.is_empty() && a == b, "the window and the command draw two things");
        assert!(!s.read_with(cx, |s, _| s.paper.as_ref().unwrap().is_dirty()), "the export keeps its title block");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn a_changed_dimension_changes_the_sheet_and_the_old_one_is_never_current(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        let m = sheet(&s, cx);
        assert!(has(&m, "60") && !has(&m, "70"));
        s.update(cx, |s, cx| {
            s.paper_write(Path::new("nowhere/at/all.pdf"), "pdf", &m, ("Plate.part".into(), String::new()), String::new(), cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("Not saved")), "a file that cannot be written is said");
            s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
            assert!(!s.paper.as_ref().unwrap().current, "the sheet is of the part before");
            s.go_to(Page::Paper, cx);
            let p = s.paper.as_ref().unwrap();
            assert!(!p.current && p.made.is_none(), "no old sheet while the new one is made");
            s.paper_export("pdf", cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("Not saved. The sheet is still being drawn")));
        });
        cx.run_until_parked();
        let m = sheet(&s, cx);
        assert!(has(&m, "70") && !has(&m, "60"));
    }

    /// The part is changed while its first sheet is still being made. That sheet never becomes the current one, and a save from
    /// the menu on the Draw page draws the part of now instead of keeping the old one.
    #[gpui::test]
    fn a_sheet_of_the_part_before_never_arrives_as_the_current_one(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(PLATE).unwrap(), None, cx);
            s.paper_open(None, cx);
            assert!(s.papering.is_some(), "the sheet of 60 mm is on its way");
            s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
            s.page = Page::Draw;
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            assert!(!s.paper.as_ref().unwrap().current, "that was a sheet of 60 mm");
            s.paper_export("pdf", cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("Not saved")), "{:?}", s.notice);
            assert!(s.papering.is_some(), "a moment later there is one");
        });
        cx.run_until_parked();
        let m = sheet(&s, cx);
        assert!(has(&m, "70") && !has(&m, "60"));
    }

    /// Two changes, one right after the other, and then the Drawing page: the Draw page makes its part once more meanwhile, and
    /// the sheet still arrives.
    #[gpui::test]
    fn the_sheet_arrives_while_the_draw_page_is_still_busy(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        s.update(cx, |s, cx| {
            s.draw_change(cx, |d| d.doc.values[0].1 = "65 mm".into());
            s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
            s.go_to(Page::Paper, cx);
        });
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "70"));
        // The part is made again and is the same: its sheet stays.
        s.update(cx, |s, cx| s.draw_make(cx));
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "70"));
    }

    /// The plate gets wider, so its hole is at another place. The tolerance on it does not go along by itself, and it does not
    /// stand on the sheet as if nothing had happened. One press moves it, and one step back takes that back.
    #[gpui::test]
    fn a_callout_whose_hole_moved_is_moved_only_on_a_yes(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.paper_sample(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("paper-follow").is_none());
        s.update(cx, |s, cx| {
            s.draw_change(cx, |d| d.doc.values.iter_mut().filter(|v| v.0 == "wide").for_each(|v| v.1 = "50 mm".into()));
            s.go_to(Page::Paper, cx);
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            let p = s.paper.as_ref().unwrap();
            assert_eq!(p.gone, [Lost { name: "T1".into(), was: "hole z 22 22".into(), now: Some("hole z 25 25".into()) }]);
            assert!(p.made.is_none() && !p.current && p.wrong.as_ref().is_some_and(|w| w.contains("hole z 25 25")), "{:?}", p.wrong);
            assert!(p.form.tolerances[0][1].ends_with("on hole z 22 22"), "not moved unasked");
            s.paper_export("pdf", cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("Not saved")));
        });
        assert!(cx.debug_bounds("paper-follow").is_some());
        s.update(cx, |s, cx| s.paper_follow(cx));
        cx.run_until_parked();
        let m = sheet(&s, cx);
        assert!(has(&m, "50") && !has(&m, "44") && check(&m, "T1, callout") == Some(Say::Pass));
        s.update(cx, |s, cx| {
            let p = s.paper.as_ref().unwrap();
            assert_eq!(p.form.tolerances[0][1], "kind position, zone 0.2 mm, at MMC, datum A+B+C, on hole z 25 25");
            assert!(p.is_dirty() && p.gone.is_empty());
            s.paper_undo(true, cx);
            assert!(s.paper.as_ref().unwrap().form.tolerances[0][1].ends_with("on hole z 22 22"));
        });
    }

    #[test]
    fn a_new_place_is_named_only_when_it_can_be_no_other() {
        let hole = |x: f64, y: f64, across: f64| Feature { label: String::new(), words: Some(format!("hole z {x} {y}")), look: 2, marks: vec![([x, y, 0.], across / 2.)] };
        let face = |z: f64| Feature { label: String::new(), words: Some(format!("face z {z}")), look: 1, marks: vec![([0., 0., z], 0.)] };
        let form = Form { datums: vec![["A".into(), "face z 6".into()]], tolerances: vec![["T1".into(), "kind position, zone 0.2 mm, datum A, on hole z 10 10".into()]], ..Form::default() };
        let find = |before: &[Feature], now: &[Feature]| -> Vec<(String, Option<String>)> { lost(&form, before, now, |w| called(now, w).is_none()).into_iter().map(|l| (l.name, l.now)).collect() };
        let old = [face(0.), face(6.), hole(10., 10., 8.), hole(50., 10., 8.), hole(30., 10., 3.)];
        assert!(find(&old, &old).is_empty());
        // The plate is thicker: its upper face. The hole of 8 mm moved, and the one that is new beside it has 5 mm.
        assert_eq!(find(&old, &[face(0.), face(8.), hole(12., 10., 8.), hole(50., 10., 8.), hole(30., 10., 3.), hole(20., 10., 5.)]), [("A".to_string(), Some("face z 8".to_string())), ("T1".to_string(), Some("hole z 12 10".to_string()))]);
        // Both holes of 8 mm went and one came. It can be either.
        assert_eq!(find(&old, &[face(0.), face(6.), hole(60., 10., 8.), hole(30., 10., 3.)]), [("T1".to_string(), None)]);
        // Two came, or none, or one of another width.
        assert_eq!(find(&old, &[face(6.), hole(12., 10., 8.), hole(14., 10., 8.), hole(50., 10., 8.)]), [("T1".to_string(), None)]);
        assert_eq!(find(&old, &[face(6.), hole(50., 10., 8.), hole(12., 10., 9.)]), [("T1".to_string(), None)]);
        // The part before was not seen: one hole along z is that one, two are a question.
        assert_eq!(find(&[], &[face(6.), hole(12., 10., 8.)]), [("T1".to_string(), Some("hole z 12 10".to_string()))]);
        assert_eq!(find(&[], &[face(6.), hole(12., 10., 8.), hole(50., 10., 8.)]), [("T1".to_string(), None)]);
        // The hole of 8 mm moved to x 12, and the one of 3 mm to the very place where it was: the callout is not left on that one.
        assert_eq!(find(&old, &[face(0.), face(6.), hole(10., 10., 3.), hole(12., 10., 8.), hole(50., 10., 8.)]), [("T1".to_string(), Some("hole z 12 10".to_string()))]);
        // It went, and the one of 3 mm took its place: nothing is named.
        assert_eq!(find(&old, &[face(0.), face(6.), hole(10., 10., 3.), hole(50., 10., 8.)]), [("T1".to_string(), None)]);
        // The two changed places: a place that was there before is not named, or the callout would go to and fro.
        assert_eq!(find(&old, &[face(0.), face(6.), hole(10., 10., 3.), hole(50., 10., 8.), hole(30., 10., 8.)]), [("T1".to_string(), None)]);
        // Made wider where it is, it is the same hole.
        assert!(find(&old, &[face(0.), face(6.), hole(10., 10., 9.), hole(50., 10., 8.), hole(30., 10., 3.)]).is_empty());
        assert_eq!(put_on("kind position,zone 0.2 mm , datum A, on hole z 10 10", "hole z 12 10"), "kind position, zone 0.2 mm, datum A, on hole z 12 10");
    }

    #[gpui::test]
    fn a_part_that_cannot_be_drawn_gets_a_sentence_and_no_sheet(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let two = PLATE.to_string() + "\n[[step]]\nname = \"Peg\"\ndo = \"extrude\"\non = \"ground\"\nby = \"8 mm\"\nshape = [{ circle = \"6 mm\", at = [\"100 mm\", \"10 mm\"] }]\n";
        let failed = format!("{PLATE}\n[[step]]\nname = \"Rim\"\ndo = \"chamfer\"\nby = \"1 mm\"\nedges = [\"Gone.top & Plate.top\"]\n");
        for (text, why) in [(two.as_str(), "2 separate pieces"), (failed.as_str(), "Rim did not work")] {
            drawn(&s, text, None, cx);
            s.read_with(cx, |s, _| {
                let p = s.paper.as_ref().unwrap();
                assert!(p.made.is_none() && !p.current && p.wrong.as_ref().is_some_and(|w| w.contains(why)), "{why}: {:?}", p.wrong);
            });
            assert!(cx.debug_bounds("paper-wrong").is_some());
            s.update(cx, |s, cx| {
                s.paper_export("pdf", cx);
                assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains(why)), "{:?}", s.notice);
            });
        }
    }

    /// 48 round holes of 128 sides are more triangles than the engine looks at.
    #[gpui::test]
    fn a_file_with_too_many_triangles_gets_a_sentence_and_no_sheet(cx: &mut gpui::TestAppContext) {
        use quarter_solid::make::{one, sheet, stl};
        let (s, cx) = window(cx);
        let dir = folder("many");
        let file = dir.join("sieve.stl");
        let hole = |x: f32, y: f32| -> Vec<(f32, f32)> { (0..128).map(|k| { let a = k as f32 / 128. * std::f32::consts::TAU; (x + 3. * a.cos(), y + 3. * a.sin()) }).collect() };
        let holes: Vec<Vec<(f32, f32)>> = (0..48).map(|i| hole((i % 8) as f32 * 10. + 10., (i / 8) as f32 * 10. + 10.)).collect();
        std::fs::write(&file, stl(&one("sieve", sheet(&[(0., 0.), (90., 0.), (90., 70.), (0., 70.)], &holes, [0., 0., 2.], [1., 0., 0.], [0., 1., 0.], 4.)), "sieve")).unwrap();
        s.update(cx, |s, cx| s.paper_open(Some(file.clone()), cx));
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
        s.read_with(cx, |s, _| {
            let p = s.paper.as_ref().unwrap();
            assert!(p.made.is_none() && p.wrong.as_ref().is_some_and(|w| w.contains("triangles, more than")), "{:?}", p.wrong);
        });
    }

    #[gpui::test]
    fn a_wrong_tolerance_is_refused_with_the_reason_and_a_right_one_can_be_undone(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        choose(&s, "face z 0", cx);
        s.update(cx, |s, cx| s.paper_datum(cx));
        cx.run_until_parked();
        choose(&s, "hole z 30 20", cx);
        s.update_in(cx, |s, w, cx| {
            s.paper_open_tolerance(w, cx);
            s.paper_typed("zone", "0.1".into(), cx);
            s.paper.as_mut().unwrap().tol.as_mut().unwrap().kind = KINDS.iter().position(|k| *k == "flatness").unwrap();
            s.paper_take_tolerance(cx);
            let p = s.paper.as_ref().unwrap();
            assert!(p.tol.as_ref().unwrap().wrong.as_ref().is_some_and(|w| w.contains("latness stands on a flat face")), "the reason of the engine");
            assert!(p.form.tolerances.is_empty(), "and it is not on the drawing");
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("paper-refused").is_some());
        s.update(cx, |s, cx| {
            let t = s.paper.as_mut().unwrap().tol.as_mut().unwrap();
            (t.kind, t.at, t.datums) = (0, "MMC", vec!["A".into()]);
            s.paper_take_tolerance(cx);
            let p = s.paper.as_ref().unwrap();
            assert_eq!(p.form.tolerances, [["T1".to_string(), "kind position, zone 0.1 mm, at MMC, datum A, on hole z 30 20".to_string()]]);
            assert!(p.tol.is_none() && p.is_dirty());
        });
        cx.run_until_parked();
        assert_eq!(check(&sheet(&s, cx), "T1, callout"), Some(Say::Pass));
        // The datum is in use, so it stays, and that is said.
        s.update(cx, |s, cx| {
            s.paper_remove_datum(0, cx);
            assert!(s.notice.as_ref().is_some_and(|n| n.0.starts_with("T1 refers to the datum A")) && s.paper.as_ref().unwrap().form.datums.len() == 1);
            s.paper_undo(true, cx);
            assert!(s.paper.as_ref().unwrap().form.tolerances.is_empty());
            s.paper_undo(false, cx);
            assert_eq!(s.paper.as_ref().unwrap().form.tolerances.len(), 1);
            s.paper_undo(true, cx);
            s.paper_undo(true, cx);
            assert!(!s.paper.as_ref().unwrap().is_dirty(), "back at the start");
        });
    }

    #[gpui::test]
    fn a_part_that_changed_after_its_export_asks_for_a_new_revision(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("revision");
        let part = dir.join("plate.part");
        std::fs::write(&part, PLATE).unwrap();
        drawn(&s, PLATE, Some(part.clone()), cx);
        typed(&s, &TYPED, cx);
        let m = sheet(&s, cx);
        s.update(cx, |s, cx| {
            let source = s.paper.as_ref().unwrap().model.as_ref().unwrap().1.source.clone();
            s.paper_write(&dir.join("plate-A.pdf"), "pdf", &m, source, "A".into(), cx);
        });
        assert!(std::fs::read(dir.join("plate-A.pdf")).unwrap().starts_with(b"%PDF"));
        assert!(std::fs::read_to_string(beside(&part, "title")).unwrap().contains("exported = A: plate.part, "), "kept beside the part");
        cx.run_until_parked();
        assert!(cx.debug_bounds("paper-moved").is_none());
        s.update(cx, |s, cx| {
            s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
            s.go_to(Page::Paper, cx);
        });
        cx.run_until_parked();
        assert_eq!(check(&sheet(&s, cx), "the revision and the part"), Some(Say::NotChecked));
        assert!(cx.debug_bounds("paper-moved").is_some());
        typed(&s, &[(REVISION, "B")], cx);
        assert_eq!(check(&sheet(&s, cx), "the revision and the part"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The way of the example: a new part is exported, saved under a name of its own, and changed. The page still knows that
    /// revision A was of this part, also when it is opened again.
    #[gpui::test]
    fn the_first_save_of_a_part_does_not_forget_what_was_exported(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("first-save");
        let part = dir.join("my-plate.part");
        drawn(&s, PLATE, None, cx);
        typed(&s, &TYPED, cx);
        let m = sheet(&s, cx);
        s.update(cx, |s, cx| {
            let source = s.paper.as_ref().unwrap().model.as_ref().unwrap().1.source.clone();
            assert_eq!(source.0, "Plate.part");
            s.paper_write(&dir.join("plate-A.pdf"), "pdf", &m, source, "A".into(), cx);
            s.paper.as_mut().unwrap().save_next = true;
            s.draw_to(&part, "part", cx);
        });
        cx.run_until_parked();
        assert_eq!(check(&sheet(&s, cx), "the revision and the part"), None, "a save changes nothing of the part");
        let kept = std::fs::read_to_string(beside(&part, "title")).unwrap();
        assert!(kept.contains("exported = A: my-plate.part, "), "{kept}");
        for again in [false, true] {
            s.update(cx, |s, cx| {
                if again {
                    s.paper_drop();
                    s.draw_open(Doc::read(PLATE).unwrap(), Some(part.clone()), cx);
                    s.paper_open(None, cx);
                }
                s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
                s.go_to(Page::Paper, cx);
            });
            cx.run_until_parked();
            assert_eq!(check(&sheet(&s, cx), "the revision and the part"), Some(Say::NotChecked), "opened again: {again}");
            assert!(cx.debug_bounds("paper-moved").is_some());
        }
        // Save on this page is of the title block alone while the part has changes, and that is said.
        s.update(cx, |s, cx| {
            s.paper_save(cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("The part itself has changes that are not saved")), "{:?}", s.notice);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_step_file_is_not_taken_for_the_part_that_it_came_from() {
        let mut e = Some(Exported { revision: "A".into(), file: "Plate.part".into(), sha256: "0".repeat(64) });
        same_part(&mut e, "plate-2.PART");
        assert_eq!(e.as_ref().unwrap().file, "plate-2.PART");
        same_part(&mut e, "plate.step");
        assert_eq!(e.as_ref().unwrap().file, "plate-2.PART");
        same_part(&mut None, "plate.step");
    }

    /// A new part and its drawing, neither in a file, and the window goes without a word.
    #[gpui::test]
    fn the_drawing_of_a_new_part_comes_back_with_it(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("back");
        s.update(cx, |s, _| s.drafts.dir = Some(dir.join("kept")));
        drawn(&s, PLATE, None, cx);
        s.update(cx, |s, cx| s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into()));
        typed(&s, &TYPED, cx);
        s.update(cx, |s, cx| {
            let work = s.unsaved_work(cx);
            assert_eq!(work.len(), 2);
            s.drafts.put(work);
            (s.paper, s.papering, s.drawing) = (None, None, None);
            s.restore_left(cx);
            assert!(s.notice.as_ref().is_some_and(|n| n.0.contains("the new part and its drawing")), "{:?}", s.notice);
        });
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "PART NO. BR-10") && has(&sheet(&s, cx), "70"));
        assert_eq!(s.read_with(cx, |s, cx| s.unsaved_work(cx).len()), 2, "both are still to be saved");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A new part on which nothing was changed, and its drawing. After a crash another new part of that name does not take the
    /// drawing. It comes back with its own part, and both are gone from the drafts once they are saved.
    #[gpui::test]
    fn the_drawing_of_a_new_part_stays_with_that_part_until_it_is_saved(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("stays");
        let kept = dir.join("kept");
        s.update(cx, |s, _| s.drafts.dir = Some(kept.clone()));
        drawn(&s, PLATE, None, cx);
        typed(&s, &TYPED, cx);
        s.update(cx, |s, cx| {
            let work = s.unsaved_work(cx);
            assert_eq!(work.len(), 2, "the part is kept with its drawing");
            s.drafts.put(work);
            s.drafts = Default::default();
            s.drafts.dir = Some(kept.clone());
            (s.paper, s.papering, s.drawing) = (None, None, None);
        });
        drawn(&s, PLATE, None, cx);
        s.update(cx, |s, cx| {
            assert!(s.paper.as_ref().unwrap().form.text[0].is_empty(), "it has the title block of another part");
            assert_eq!(s.drafts.left().len(), 2);
            (s.paper, s.papering, s.drawing) = (None, None, None);
            s.restore_left(cx);
            assert_eq!(s.paper.as_ref().map(|p| p.form.text[0].as_str()), Some("BR-10"));
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            s.paper.as_mut().unwrap().save_next = true;
            s.draw_to(&dir.join("plate.part"), "part", cx);
            assert!(dir.join("plate.part.title").is_file(), "{:?}", s.notice);
            assert_eq!(s.drafts.left(), Vec::<PathBuf>::new(), "saved, so it does not come back");
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The folder of a part cannot be written any more. Save asks for another place, and the title block goes along.
    #[gpui::test]
    fn a_part_that_cannot_be_written_in_its_place_asks_for_another_one(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("closed");
        let closed = dir.join("closed");
        std::fs::create_dir_all(&closed).unwrap();
        drawn(&s, PLATE, None, cx);
        typed(&s, &TYPED, cx);
        s.update(cx, |s, cx| {
            s.paper.as_mut().unwrap().save_next = true;
            s.draw_to(&closed.join("plate.part"), "part", cx);
        });
        cx.run_until_parked();
        assert!(closed.join("plate.part.title").is_file());
        std::fs::remove_dir_all(&closed).unwrap();
        s.update(cx, |s, cx| {
            s.draw_change(cx, |d| d.doc.values[0].1 = "70 mm".into());
            // The first Save says that the file is not as it was. The second one writes.
            s.draw_save("part", cx);
            s.draw_save("part", cx);
        });
        assert!(cx.did_prompt_for_new_path(), "the part cannot be saved anywhere");
        let to = dir.join("plate.part");
        let at = to.clone();
        cx.simulate_new_path_selection(move |_| Some(at));
        cx.run_until_parked();
        assert!(std::fs::read_to_string(&to).unwrap().contains("70 mm"));
        assert!(std::fs::read_to_string(beside(&to, "title")).unwrap().contains("part number = BR-10"));
        assert_eq!(s.read_with(cx, |s, cx| s.close_question(cx)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The part goes to another folder and its title block with it. The calculation sheet stays, and the word on that was
    /// written over by the one on the title block.
    #[gpui::test]
    fn a_sheet_that_stays_beside_the_old_part_is_said(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("sheet-stays");
        let (old, new) = (dir.join("old"), dir.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        drawn(&s, PLATE, None, cx);
        typed(&s, &TYPED, cx);
        s.update(cx, |s, cx| {
            s.paper.as_mut().unwrap().save_next = true;
            s.draw_to(&old.join("plate.part"), "part", cx);
        });
        cx.run_until_parked();
        std::fs::write(old.join("plate.part.check"), "a sheet").unwrap();
        s.update(cx, |s, cx| {
            s.draw_to(&new.join("plate.part"), "part", cx);
            let (text, good) = s.notice.clone().unwrap();
            assert!(new.join("plate.part.title").is_file(), "{text}");
            assert!(!good && text.contains("Saved plate.part.title") && text.contains("The calculation sheet beside the old one was not copied."), "{text}");
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The title block of a part was typed and is in no file yet. The start names the part, which can be opened.
    #[gpui::test]
    fn a_title_block_that_was_never_saved_is_named_by_its_part(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("named");
        let part = dir.join("plate.part");
        std::fs::write(&part, PLATE).unwrap();
        s.update(cx, |s, _| s.drafts.dir = Some(dir.join("kept")));
        drawn(&s, PLATE, Some(part.clone()), cx);
        typed(&s, &TYPED, cx);
        s.update(cx, |s, cx| {
            let work = s.unsaved_work(cx);
            s.drafts.put(work);
            (s.paper, s.papering, s.drawing, s.notice) = (None, None, None, None);
            s.restore_left(cx);
            assert!(s.notice.as_ref().is_some_and(|n| n.0.contains("plate.part.") && !n.0.contains("plate.part.title") && n.0.contains("on the Drawing page")), "{:?}", s.notice);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Closing asks, and Save keeps the title block beside the part. What was not saved is there again after a crash.
    #[gpui::test]
    fn closing_asks_and_a_crash_loses_nothing(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("close");
        let part = dir.join("plate.part");
        std::fs::write(&part, PLATE).unwrap();
        s.update(cx, |s, _| s.drafts.dir = Some(dir.join("kept")));
        drawn(&s, PLATE, Some(part.clone()), cx);
        assert_eq!(s.read_with(cx, |s, cx| s.close_question(cx)), None);
        typed(&s, &TYPED, cx);
        assert_eq!(s.read_with(cx, |s, cx| s.close_question(cx)).as_deref(), Some("this drawing"));
        s.update(cx, |s, cx| {
            let work = s.unsaved_work(cx);
            s.drafts.put(work);
            // The window goes without a word, and the part is opened again.
            (s.paper, s.papering) = (None, None);
            s.paper_open(None, cx);
            let p = s.paper.as_ref().unwrap();
            assert!(p.form.text[0] == "BR-10" && p.is_dirty() && s.notice.as_ref().is_some_and(|n| n.0.contains("plate.part.title is back")), "{:?}", s.notice);
        });
        cx.run_until_parked();
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)));
        cx.update(|w, cx| quarter_kit::ask::answer(2, w, cx)); // Save, in the kit's own question
        cx.run_until_parked();
        let on_disk = std::fs::read_to_string(beside(&part, "title")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(on_disk.contains("part number = BR-10") && on_disk.contains("checker = Bo Lund, 2026-12-21"), "{on_disk}");
        assert_eq!(cx.windows().len(), 0, "saved, so the window goes");
    }

    /// A press comes out of the window itself. The question has to come then too, and Don't save goes on.
    #[gpui::test]
    fn another_part_asks_for_the_drawing_first(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        typed(&s, &TYPED, cx);
        s.update_in(cx, |s, _, cx| s.leave(cx, |s, cx| s.draw_new(cx)));
        cx.run_until_parked();
        assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)), "it asks");
        assert!(s.read_with(cx, |s, _| s.paper.is_some() && s.drawing.as_ref().unwrap().doc.name == "Plate"), "nothing is gone yet");
        cx.update(|w, cx| quarter_kit::ask::answer(1, w, cx)); // Don't save
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.paper.is_none() && s.drawing.as_ref().unwrap().doc.name == "New part"));
    }

    #[gpui::test]
    fn the_page_without_a_drawing_says_what_to_do_and_a_broken_title_is_not_written_over(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.go_to(Page::Paper, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("no-drawing").is_some());
        let dir = folder("broken");
        let part = dir.join("plate.part");
        std::fs::write(&part, PLATE).unwrap();
        std::fs::write(beside(&part, "title"), "statics title block 1\npart number = BR-10\n").unwrap();
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(PLATE).unwrap(), Some(part.clone()), cx);
            s.paper_open(None, cx);
            assert!(s.paper.is_none() && s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("plate.part.title")), "{:?}", s.notice);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A size from a face to the hole: two choices and a click over the view. It is moved, taken back, and refused when it is wrong.
    #[gpui::test]
    fn a_size_is_put_where_a_person_clicks(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        choose(&s, "face x 0", cx);
        s.update(cx, |s, cx| s.paper_open_size(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("paper-size-form").is_some());
        choose(&s, "face y 0", cx);
        s.update(cx, |s, _| assert!(s.paper.as_ref().unwrap().sizing.as_ref().unwrap().wrong.as_ref().is_some_and(|w| w.contains("square to each other"))));
        choose(&s, "hole z 30 20", cx);
        let m = sheet(&s, cx);
        assert!(!has(&m, "30 ±0.2"));
        s.update(cx, |s, cx| {
            s.paper_typed("limit", "0,2".into(), cx);
            s.paper_size_along(0, cx);
            assert!(s.paper.as_ref().unwrap().sizing.as_ref().unwrap().wrong.as_ref().is_some_and(|w| w.contains("with a point")));
            s.paper_typed("limit", "0.2".into(), cx);
            // 12 mm over the top view, which looks along z.
            let (x, y) = m.on(2, [0., 20., 0.]);
            s.paper_place_line((x, y + 12.), cx);
            let p = s.paper.as_ref().unwrap();
            assert!(p.sizing.is_none() && p.is_dirty());
            assert_eq!(p.form.sizes.len(), 1);
            assert!(p.form.sizes[0][1].starts_with("from face x 0, to hole z 30 20, along x, above ") && p.form.sizes[0][1].ends_with(", tolerance 0.2"), "{:?}", p.form.sizes);
        });
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "30 ±0.2"));
        s.update(cx, |s, cx| {
            s.paper.as_mut().unwrap().moving = Some(0);
            let (x, y) = m.on(2, [0., -20., 0.]);
            s.paper_place_line((x, y - 20.), cx);
            assert!(s.paper.as_ref().unwrap().form.sizes[0][1].contains(", below "));
            s.paper_undo(true, cx);
            s.paper_undo(true, cx);
            assert!(s.paper.as_ref().unwrap().form.sizes.is_empty());
        });
        // The tolerance of a diameter needs no second feature.
        choose(&s, "hole z 30 20", cx);
        s.update(cx, |s, cx| {
            s.paper_open_size(cx);
            s.paper_enter_size(cx);
            assert!(s.paper.as_ref().unwrap().sizing.as_ref().unwrap().wrong.is_some(), "nothing was entered");
            s.paper_typed("limit", "+0.15/0".into(), cx);
            s.paper_enter_size(cx);
        });
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "Ø8 +0.15/0 THRU"));
    }

    #[gpui::test]
    fn the_right_view_is_cut_open_through_a_hole(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        drawn(&s, PLATE, None, cx);
        choose(&s, "hole z 30 20", cx);
        s.update(cx, |s, cx| s.paper_section(cx));
        cx.run_until_parked();
        assert!(has(&sheet(&s, cx), "SECTION A-A"));
        s.update(cx, |s, cx| {
            assert_eq!(s.paper.as_ref().unwrap().form.section, [["A".to_string(), "through hole z 30 20".to_string()]]);
            s.paper_undo(true, cx);
        });
        cx.run_until_parked();
        assert!(!has(&sheet(&s, cx), "SECTION A-A"));
    }

    #[test]
    fn a_size_goes_along_with_its_feature_word_for_word() {
        let line = size_line("hole z 8 8", "hole z 52 8", 0, "above", 8., " ±0.1 ");
        assert_eq!(line, "from hole z 8 8, to hole z 52 8, along x, above 8 mm, tolerance ±0.1");
        assert_eq!((behind(&line, "to"), behind(&line, "tolerance"), behind(&line, "of")), (Some("hole z 52 8"), Some("±0.1"), None));
        assert_eq!(put_ends(&line, "hole z 52 8", "hole z 62 8"), "from hole z 8 8, to hole z 62 8, along x, above 8 mm, tolerance ±0.1");
    }

    #[test]
    fn a_form_goes_through_its_two_files_unchanged() {
        let mut f = Form { scale: "1:2".into(), third: false, sheet: "A2".into(), changes: vec![["A".into(), "first issue, made from plate".into(), "2026-12-01".into(), "Ann Poe".into()]], datums: vec![["A".into(), "face z 0".into()]], tolerances: vec![["T1".into(), "kind flatness, zone 0.1 mm, on face z 6".into()]], sizes: vec![["S1".into(), size_line("face z 0", "face z 6", 2, "right", 8., "±0.1")]], section: vec![["B".into(), "through hole z 8 8".into()]], ..Form::default() };
        TYPED.iter().for_each(|(i, t)| f.text[*i] = t.to_string());
        f.text[MATERIAL] = "6061-T6".into();
        let again = Form::read(&titleblock::read(&f.title_text("1:2", None)).unwrap(), f.calls_text().as_deref()).unwrap();
        assert_eq!(again, f);
        assert_eq!((f.halves(), f.gaps()), (vec![], vec![]));
        assert_eq!(Form::from_json(&f.to_json(None, "Plate")).map(|x| (x.0, x.2)), Some((f.clone(), "Plate".to_string())));
        // A name without its day cannot be kept, and that is said.
        f.text[6].clear();
        assert!(f.halves().len() == 1 && f.halves()[0].starts_with("Drawn by"));
        assert!(!f.title_text("1:2", None).contains("drafter"));
    }
}
