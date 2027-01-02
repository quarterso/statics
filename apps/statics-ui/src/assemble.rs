//! The page where parts are put together: parts from their files at the left, the assembly in the middle, and what it holds
//! at the right. A mate is two clicks: a face of the part that moves, then the face it goes on. Every change solves all
//! mates again, away from the window's thread. A part that is saved again in Draw, or by another program, is followed.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{AnyElement, Context, Div, Entity, FontWeight, Role, SharedString, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::disk::Watch;
use quarter_kit::drafts::{Work, said, unfiled};
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::solid::{Over, SolidEvent, SolidView};
use quarter_kit::work::{self, Signal};
use quarter_kit::{Kind, button, c, icon_button, palette, scale, small_title};
use quarter_model::assembly::{Shelf, Stand, beside, csv, fits, moved, part_at, rows, stand, step, weight};
use quarter_model::doc::assembly::{Assembly, ENDS, HOWS, How, Mate, Part, Spot};
use quarter_model::doc::mates::Pose;
use quarter_solid::{Layer, Shape};
use quarter_units::number;
use statics::margins::Say;
use statics::stock::{FAMILIES, Pick, lengths};

use crate::state::{Behind, Next, Page, Statics, name_of};

/// The example, with its parts, as they lie in `samples/support`.
const SAMPLE: &str = include_str!("../samples/support/shaft-support.assy");
const SAMPLE_PARTS: [(&str, &str); 4] = [
    ("base.part", include_str!("../samples/support/base.part")),
    ("block.part", include_str!("../samples/support/block.part")),
    ("shaft.part", include_str!("../samples/support/shaft.part")),
    ("screw.part", include_str!("../samples/support/screw.part")),
];

const HINT: &str = "Click a part to select it. Drag to turn the view.";

type Lines = Vec<(Option<Say>, String)>;

pub struct Assembling {
    pub path: Option<PathBuf>,
    pub doc: Assembly,
    /// Each with its parts that had no name and no place yet, so that they get them when it comes back.
    undo: Vec<(Assembly, Vec<String>)>,
    redo: Vec<(Assembly, Vec<String>)>,
    pub dirty: bool,
    /// The assembly as it was opened or saved last, as a file holds it.
    base: String,
    watch: Watch,
    pub behind: Behind,
    /// The files of its parts that are on the disk, as they were when they were read.
    parts: Behind,
    watched: Vec<PathBuf>,
    /// Parts that are in no file yet: those of the example. A save writes them beside the assembly.
    inline: HashMap<String, Vec<u8>>,
    pub shelf: Shelf,
    pub stand: Stand,
    /// Whether `stand` is of the assembly and its parts as they are now.
    solved: bool,
    /// Each part where it stands.
    looks: Vec<Option<Arc<Shape>>>,
    pub view: Entity<SolidView>,
    at: Option<usize>,
    mate: Option<usize>,
    tool: Option<How>,
    /// The first face of a mate, and where it was clicked.
    pick: Option<(Spot, [f32; 3])>,
    boxes: Vec<(&'static str, Entity<Input>)>,
    /// Parts that were just added and have no place yet, and the one that was just mated.
    fresh: Vec<String>,
    last: Option<String>,
    hidden: BTreeSet<String>,
    apart: bool,
    clash: Option<Result<Lines, String>>,
}

/// The standard part of this name, as it is written into a file.
fn stock_part(name: &str) -> Option<String> {
    FAMILIES.iter().flat_map(|f| (0..f.rows().len()).flat_map(move |row| {
        let all = lengths(*f, row);
        if all.is_empty() { vec![Pick::new(*f, row)] } else { all.into_iter().map(|long| Pick { family: *f, row, long }).collect() }
    })).find(|p| p.name() == name).map(|p| p.part())
}

/// The file of a part: one that is only here, one on the disk, or a standard part, which is known by its name.
fn bytes_of(file: &str, folder: Option<&Path>, inline: &HashMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    if let Some(b) = inline.get(file) {
        return Ok(b.clone());
    }
    let place = place_of(file, folder);
    if let Some(p) = place.as_ref().filter(|p| p.is_file()) {
        return quarter_kit::disk::read_whole(p, quarter_kit::disk::LARGEST_PART);
    }
    file.strip_suffix(".part").and_then(stock_part).map(String::into_bytes).ok_or_else(|| place.map_or("it has no folder yet".into(), |p| format!("it is not at {}", p.display())))
}

fn place_of(file: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let p = Path::new(file);
    if p.is_absolute() { Some(p.to_path_buf()) } else { folder.map(|d| d.join(p)) }
}

/// A file as an assembly in this folder names it: from the folder when it lies in it, else by its whole path.
fn file_from(p: &Path, folder: Option<&Path>) -> String {
    match folder.and_then(|d| p.strip_prefix(d).ok()) {
        Some(r) => r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
        None => p.display().to_string(),
    }
}

fn title(how: How) -> &'static str {
    match how {
        How::Against => "Against",
        How::Flush => "Flush",
        How::Concentric => "Concentric",
        How::Angle => "Angle",
    }
}

fn bytes(h: gpui::Hsla) -> [u8; 3] {
    let r = h.to_rgb();
    [r.r, r.g, r.b].map(|x| (x * 255. + 0.5) as u8)
}

/// Colours of the parts, then the selected part and a face that is picked.
const COLOURS: usize = 8;

impl Assembling {
    fn folder(&self) -> Option<PathBuf> {
        self.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf)
    }

    /// Which parts are drawn, in the order of the layers.
    fn shown(&self) -> Vec<usize> {
        (0..self.doc.parts.len()).filter(|i| self.looks.get(*i).is_some_and(Option::is_some) && !self.hidden.contains(&self.doc.parts[*i].name)).collect()
    }

    /// One colour for each file, so that two uses of a part look alike.
    fn colour(&self, i: usize) -> usize {
        let mut files: Vec<&str> = vec![];
        for p in &self.doc.parts[..=i] {
            if !files.contains(&p.file.as_str()) {
                files.push(&p.file);
            }
        }
        files.iter().position(|f| *f == self.doc.parts[i].file).unwrap_or(0) % COLOURS
    }

    pub fn dress(&self, cx: &mut Context<Statics>) {
        let theme = self.view.read(cx).theme.clone();
        let paper = bytes(c(theme.surface));
        let soft = |h: gpui::Hsla, k: f32| { let b = bytes(h); [0, 1, 2].map(|i| (f32::from(b[i]) * k + f32::from(paper[i]) * (1. - k)) as u8) };
        let mut inks: Vec<[u8; 3]> = (0..COLOURS).map(|i| soft(palette::series(i), 0.5)).collect();
        inks.extend([soft(c(theme.accent), 0.85), bytes(c(theme.changed_edge))]);
        let shown = self.shown();
        let mid = |s: &Shape| [0, 1, 2].map(|k| (s.low[k] + s.high[k]) / 2.);
        let all: Vec<[f32; 3]> = shown.iter().filter_map(|i| self.looks[*i].as_deref().map(mid)).collect();
        let centre = [0, 1, 2].map(|k| all.iter().map(|m| m[k]).sum::<f32>() / all.len().max(1) as f32);
        // The faces of the mate that is selected, and the one that was picked.
        let mate = self.mate.and_then(|m| self.doc.mates.get(m));
        let lit: Vec<&Spot> = self.pick.iter().map(|p| &p.0).chain(mate.into_iter().flat_map(|m| [&m.part, &m.to])).collect();
        let layers: Vec<Layer> = shown.iter().filter_map(|i| {
            let (shape, p) = (self.looks[*i].clone()?, &self.doc.parts[*i]);
            let plain = if self.at == Some(*i) { COLOURS } else { self.colour(*i) } as u8;
            let mut tint = vec![plain; shape.model.faces.len()];
            if let Ok(l) = self.shelf.get(&p.file) {
                lit.iter().filter(|s| s.part == p.name).flat_map(|s| l.triangles(&s.face)).for_each(|t| if let Some(x) = tint.get_mut(t) { *x = COLOURS as u8 + 1 });
            }
            let m = mid(&shape);
            let shift = if self.apart { [0, 1, 2].map(|k| (m[k] - centre[k]) * 1.2) } else { [0.; 3] };
            Some(Layer { tint: Arc::new(tint), shift, ..Layer::of(shape) })
        }).collect();
        let over: Vec<Over> = self.pick.iter().filter(|_| !self.apart).map(|p| Over::Dot { at: p.1, ink: c(theme.ink), full: false }).collect();
        let hint = match (self.tool, &self.pick) {
            (None, _) => HINT.to_string(),
            (Some(h), None) => format!("{}: click a {} face of the part that moves.", title(h), match h { How::Concentric => "round", How::Angle => "flat or round", _ => "flat" }),
            (Some(_), Some((s, _))) => format!("{}, {}. Now click the face it goes on, of another part.", s.part, s.face),
        };
        self.view.update(cx, |v, cx| {
            (v.inks, v.over, v.hint) = (inks, over, hint.into());
            v.show(layers, cx);
        });
    }

    /// Light or dark.
    pub fn theme(&self, t: &quarter_shell::theme::Theme, cx: &mut Context<Statics>) {
        self.boxes.iter().for_each(|b| b.1.update(cx, |i, _| i.theme = t.clone()));
        self.view.update(cx, |v, _| v.theme = t.clone());
        self.dress(cx);
    }

    /// What a crash would lose. The parts of the example are in no file, so an example that was changed is not kept.
    pub fn work(&self) -> Option<Work> {
        (self.dirty && self.inline.is_empty()).then(|| Work { file: self.path.clone().unwrap_or_else(|| unfiled("assembly")), text: self.doc.write(), was: self.base.clone() })
    }

    /// Whether it stands as a whole, in a few words.
    fn verdict(&self) -> (String, Say) {
        let lost = self.stand.mates.iter().filter(|m| m.is_err()).count();
        let many = |n: usize, one: &str, more: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {more}") };
        if self.stand.missing > 0 {
            (many(self.stand.missing, "part could not be read", "parts could not be read"), Say::Fail)
        } else if lost > 0 {
            (many(lost, "mate does not hold", "mates do not hold"), Say::Fail)
        } else if self.stand.total == 0 {
            ("Everything is fully placed".into(), Say::Pass)
        } else {
            (format!("Every mate holds, {} left to move", many(self.stand.total, "way", "ways")), Say::Pass)
        }
    }
}

impl Statics {
    // ---------- opening

    pub fn asm_new(&mut self, cx: &mut Context<Self>) {
        self.asm_leave(cx, |s, cx| s.asm_put(Assembly { name: "New assembly".into(), ..Assembly::default() }, None, HashMap::new(), cx));
    }

    pub fn asm_sample(&mut self, cx: &mut Context<Self>) {
        self.asm_leave(cx, |s, cx| match Assembly::read(SAMPLE) {
            Ok(d) => s.asm_put(d, None, SAMPLE_PARTS.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect(), cx),
            Err(e) => s.say(e, false, cx),
        });
    }

    pub fn asm_open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Read first: the assembly on screen is let go only for a file that opens.
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Assembly::read(&t)) {
            Ok(d) => self.asm_leave(cx, move |s, cx| {
                s.remember(&path);
                s.asm_put(d, Some(path), HashMap::new(), cx);
            }),
            Err(e) => self.say(format!("{} could not be opened. {e}", name_of(&path)), false, cx),
        }
    }

    fn asm_put(&mut self, doc: Assembly, path: Option<PathBuf>, inline: HashMap<String, Vec<u8>>, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let view = cx.new(|_| {
            let mut v = SolidView::new(theme, vec![]);
            // The page picks.
            v.wires = Some(Arc::new(vec![]));
            v
        });
        cx.subscribe(&view, |s: &mut Self, _, e: &SolidEvent, cx| {
            if let SolidEvent::Pressed { layer, face, spot, .. } = e {
                s.asm_press(face.map(|f| (*layer, f as usize)), *spot, cx);
            }
        })
        .detach();
        let (mut doc, mut undo, mut watch, base) = (doc.clone(), vec![], path.as_deref().map(Watch::of).unwrap_or_default(), doc.write());
        let mut back = None;
        if let Some(p) = &path && let Some(found) = self.drafts.find(p, &base) {
            match Assembly::read(&found.text) {
                Ok(d) => {
                    undo.push((std::mem::replace(&mut doc, d), vec![]));
                    if found.moved_on {
                        watch.behind();
                    }
                    back = Some(said(&name_of(p), found.moved_on));
                }
                Err(_) => back = Some((self.draft_unread(p, &name_of(p)), false)),
            }
        }
        let behind = Behind::of(path.iter());
        let dirty = !undo.is_empty();
        self.assembly = Some(Assembling { path, doc, undo, redo: vec![], dirty, base, watch, behind, parts: Behind::default(), watched: vec![], inline, shelf: Shelf::default(), stand: Stand::default(), solved: false, looks: vec![], view, at: None, mate: None, tool: None, pick: None, boxes: vec![], fresh: vec![], last: None, hidden: BTreeSet::new(), apart: false, clash: None });
        // A check that still runs is of the assembly before, which may say the same and have other parts.
        (self.page, self.notice, self.crossing) = (Page::Assembly, None, None);
        if let Some((told, good)) = back {
            self.say(told, good, cx);
        }
        self.asm_work(cx);
    }

    /// New work of last time that is in no file yet. True when it is back.
    pub fn asm_left(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(d) = self.drafts.find(&unfiled("assembly"), "").and_then(|d| Assembly::read(&d.text).ok()) else { return false };
        let page = self.page;
        self.asm_put(d, None, HashMap::new(), cx);
        if let Some(a) = &mut self.assembly {
            a.dirty = true;
        }
        if page != Page::Home {
            self.page = page;
        }
        true
    }

    /// An assembly with changes asks first. `then` runs when it may go.
    fn asm_leave(&mut self, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        if self.assembly.as_ref().is_none_or(|a| !a.dirty) {
            return then(self, cx);
        }
        let me = cx.entity().downgrade();
        cx.defer(move |cx| {
            let Some(h) = cx.active_window().or_else(|| cx.windows().first().copied()) else { return };
            _ = h.update(cx, move |_, w, _| {
                quarter_kit::ask::unsaved(w, "this assembly", move |answer, _, cx| {
                    _ = me.update(cx, |s, cx| match answer {
                        0 => s.asm_save(cx),
                        1 => {
                            if let Some(a) = &mut s.assembly {
                                a.dirty = false;
                                s.drafts.done(&a.path.clone().unwrap_or_else(|| unfiled("assembly")));
                            }
                            then(s, cx)
                        }
                        _ => {}
                    });
                });
            });
        });
    }

    // ---------- working it out

    /// Reads the parts that are not read yet and solves the mates. A newer wish takes the place of one that runs.
    pub fn asm_work(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assembly else { return };
        a.solved = false;
        let folder = a.folder();
        // What lies on the disk is watched. When other files come in, the ones before are looked at once more first.
        let mut files: Vec<PathBuf> = a.doc.parts.iter().filter(|p| !a.inline.contains_key(&p.file)).filter_map(|p| place_of(&p.file, folder.as_deref())).collect();
        files.sort();
        files.dedup();
        if files != a.watched {
            if a.parts.look(true) != Next::Same {
                (a.clash, self.crossing) = (None, None);
                a.forget_disk();
            }
            a.parts = Behind::of(&files);
            a.watched = files;
        }
        let (mut doc, mut shelf, inline) = (a.doc.clone(), a.shelf.clone(), a.inline.clone());
        let (fresh, last) = (a.fresh.clone(), a.last.clone());
        work::run(self, |s| &mut s.fitting, "Working out the assembly", cx, move |_: &Signal| {
            shelf.fill(&doc, &|f| bytes_of(f, folder.as_deref(), &inline));
            let mut refused = None;
            let mut called = None;
            for n in fresh {
                let Some(i) = doc.parts.iter().position(|p| p.name == n) else { continue };
                match shelf.get(&doc.parts[i].file).cloned() {
                    Ok(l) => {
                        let mut others = doc.clone();
                        others.parts.remove(i);
                        doc.parts[i].at = beside(&others, &shelf, &l);
                        doc.parts[i].fixed = others.parts.is_empty();
                        let name = others.free_name(&l.name);
                        doc.rename(i, &name);
                        called = Some(name);
                    }
                    Err(e) => {
                        shelf.forget(&doc.parts[i].file);
                        doc.remove(i);
                        refused = Some(e);
                    }
                }
            }
            let last = last.and_then(|n| doc.parts.iter().position(|p| p.name == n));
            let stand = stand(&mut doc, &shelf, last);
            let looks = doc.parts.iter().zip(&stand.poses).map(|(p, at)| shelf.get(&p.file).ok().map(|l| Arc::new(moved(&l.look, at)))).collect::<Vec<_>>();
            (doc, shelf, stand, looks, called, refused)
        }, |s, (doc, shelf, stand, looks, called, refused), cx| {
            let Some(a) = &mut s.assembly else { return };
            // A new part has its name and its place only now, and no file has them.
            a.dirty |= !a.fresh.is_empty();
            (a.doc, a.shelf, a.stand, a.solved, a.looks, a.fresh, a.last) = (doc, shelf, stand, true, looks, vec![], None);
            if let Some(n) = called {
                (a.at, a.mate) = (a.doc.parts.iter().position(|p| p.name == n), None);
            }
            a.at = a.at.filter(|i| *i < a.doc.parts.len());
            a.dress(cx);
            s.asm_boxes(cx);
            if let Some(e) = refused {
                s.say(format!("Not added. {e}"), false, cx);
            }
            cx.notify();
        });
        cx.notify();
    }

    /// How the parts stand is not known now: it was never worked out, or takes long enough to say so, or was stopped.
    fn asm_waits(&self, a: &Assembling) -> bool {
        !a.solved && (a.stand.poses.is_empty() || self.fitting.as_ref().is_none_or(|j| j.words().is_some()))
    }

    /// Looks at the files of the parts, and reads them again when one changed. True when one did.
    fn asm_parts(&mut self, now: bool, cx: &mut Context<Self>) -> bool {
        let Some(a) = &mut self.assembly else { return false };
        let next = a.parts.look(now);
        if next != Next::Same {
            // What a clash check found, or is about to find, is of the parts as they were.
            (a.clash, self.crossing) = (None, None);
            cx.notify();
        }
        if next == Next::Read {
            a.parts = Behind::of(&a.watched);
            a.forget_disk();
            self.asm_work(cx);
        }
        next != Next::Same
    }

    /// Looks at the files behind the assembly. One that changed is read again as soon as nobody is writing it.
    pub fn asm_files(&mut self, now: bool, cx: &mut Context<Self>) {
        let front = self.page == Page::Assembly;
        self.asm_parts(now, cx);
        let Some(a) = &mut self.assembly else { return };
        let Some(path) = a.path.clone() else { return };
        if a.behind.look(now) != Next::Read {
            return;
        }
        let name = name_of(&path);
        if a.dirty {
            a.behind.held = None;
            return self.say(format!("{name} changed on disk. The assembly here has changes that are not saved, and they stay. Save asks before it writes over the file."), false, cx);
        }
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Assembly::read(&t)) {
            Ok(d) if d.write() == a.base => (a.behind, a.watch) = (Behind::of([&path]), Watch::of(&path)),
            Ok(d) => {
                let page = self.page;
                self.asm_put(d, Some(path), HashMap::new(), cx);
                self.page = page;
                if front {
                    self.say(format!("{name} changed on disk and was read again."), true, cx);
                }
            }
            Err(e) => a.behind.held = Some(format!("{name} changed on disk and cannot be read now: {}. The assembly here is the one that was read before.", e.trim_end_matches('.'))),
        }
        cx.notify();
    }

    // ---------- changing it

    pub fn asm_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Assembling)) {
        let Some(a) = &mut self.assembly else { return };
        let was = (a.doc.clone(), a.fresh.clone());
        f(a);
        if a.doc == was.0 {
            return cx.notify();
        }
        a.undo.push(was);
        if a.undo.len() > 200 {
            a.undo.remove(0);
        }
        (a.dirty, a.clash) = (true, None);
        a.redo.clear();
        self.asm_work(cx);
    }

    pub fn asm_undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assembly else { return };
        let Some((doc, fresh)) = (if back { a.undo.pop() } else { a.redo.pop() }) else {
            return self.say(if back { "Nothing to undo on this assembly." } else { "Nothing to redo on this assembly." }, true, cx);
        };
        let now = (std::mem::replace(&mut a.doc, doc), std::mem::replace(&mut a.fresh, fresh));
        if back { a.redo.push(now) } else { a.undo.push(now) }
        (a.dirty, a.clash, a.at, a.mate, a.pick, a.last) = (true, None, None, None, None, None);
        self.asm_work(cx);
    }

    pub fn ask_assembly(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| s.open(f, cx)));
    }

    fn asm_ask_part(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| s.asm_add(&f, cx)));
    }

    /// A part from its file.
    pub fn asm_add(&mut self, f: &Path, cx: &mut Context<Self>) {
        let Some(a) = &self.assembly else { return };
        let file = file_from(f, a.folder().as_deref());
        let low = file.to_ascii_lowercase();
        if ![".part", ".step", ".stp", ".p21"].iter().any(|e| low.ends_with(e)) {
            return self.say(format!("{} was not added. An assembly takes parts that were drawn in Statics (.part) and STEP files.", name_of(f)), false, cx);
        }
        self.asm_add_file(file, cx);
    }

    /// A standard part from the shelf. Without an assembly a new one begins with it.
    pub fn asm_add_stock(&mut self, p: Pick, cx: &mut Context<Self>) {
        if self.assembly.is_none() {
            self.asm_new(cx);
        }
        self.page = Page::Assembly;
        self.asm_add_file(format!("{}.part", p.name()), cx);
    }

    fn asm_add_file(&mut self, file: String, cx: &mut Context<Self>) {
        self.notice = None;
        self.asm_change(cx, |a| {
            let name = a.doc.free_name("New part");
            a.fresh.push(name.clone());
            a.doc.parts.push(Part { name, file, ..Part::default() });
        });
    }

    /// The same part once more, beside the others.
    fn asm_again(&mut self, i: usize, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| {
            let Some(p) = a.doc.parts.get(i).cloned() else { return };
            let name = a.doc.free_name("New part");
            a.fresh.push(name.clone());
            a.doc.parts.push(Part { name, fixed: false, ..p });
        });
    }

    fn asm_drop(&mut self, i: usize, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| {
            a.doc.remove(i);
            (a.at, a.mate, a.pick) = (None, None, None);
        });
    }

    fn asm_fix(&mut self, i: usize, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| if let Some(p) = a.doc.parts.get_mut(i) { p.fixed = !p.fixed });
    }

    fn asm_hide(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(a) = &mut self.assembly
            && let Some(n) = a.doc.parts.get(i).map(|p| p.name.clone())
        {
            if !a.hidden.remove(&n) {
                a.hidden.insert(n);
            }
            a.dress(cx);
        }
        cx.notify();
    }

    /// Opens a part on the Draw page, or on Inspect when it is a STEP file. Saved there, the assembly follows.
    fn asm_edit(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some((a, p)) = self.assembly.as_ref().and_then(|a| Some((a, a.doc.parts.get(i)?))) else { return };
        match place_of(&p.file, a.folder().as_deref()).filter(|f| f.is_file()) {
            Some(f) => self.open(f, cx),
            None => self.say("This part is in no file yet. Save the assembly first: that writes its parts beside it.", false, cx),
        }
    }

    pub fn asm_tool(&mut self, tool: Option<How>, cx: &mut Context<Self>) {
        if let Some(a) = &mut self.assembly {
            (a.tool, a.pick) = (tool, None);
            // Faces are clicked where they stand.
            a.apart = a.apart && tool.is_none();
            if tool.is_some() {
                (a.at, a.mate) = (None, None);
            }
            a.dress(cx);
        }
        self.asm_boxes(cx);
        cx.notify();
    }

    fn asm_select(&mut self, part: Option<usize>, mate: Option<usize>, cx: &mut Context<Self>) {
        if let Some(a) = &mut self.assembly {
            (a.at, a.mate, a.tool, a.pick) = (part, mate, None, None);
            a.dress(cx);
        }
        self.asm_boxes(cx);
        cx.notify();
    }

    /// A press on a triangle of a layer, or beside everything.
    pub fn asm_press(&mut self, on: Option<(usize, usize)>, spot: [f32; 3], cx: &mut Context<Self>) {
        let Some(a) = &mut self.assembly else { return };
        let Some((i, t)) = on.and_then(|(l, t)| Some((*a.shown().get(l)?, t))) else {
            return if a.tool.is_none() { self.asm_select(None, None, cx) };
        };
        let Some(how) = a.tool else { return self.asm_select(Some(i), None, cx) };
        let part = a.doc.parts[i].name.clone();
        let Some((face, form)) = a.shelf.get(&a.doc.parts[i].file).ok().and_then(|l| l.faces.get(*l.face_of.get(t)? as usize)).cloned() else { return };
        let first = a.pick.as_ref().and_then(|(s, _)| {
            let p = a.doc.parts.iter().find(|p| p.name == s.part)?;
            Some((s.clone(), *a.shelf.get(&p.file).ok()?.face(&s.face)?))
        });
        // The first face is held against itself: that tells whether it is of the kind that is needed.
        let Some(form) = form else { return self.say("That face is neither flat nor round, so nothing can be mated to it. Click another one.", false, cx) };
        if let Err(e) = fits(how, first.as_ref().map_or(&form, |f| &f.1), &form) {
            return self.say(e, false, cx);
        }
        self.notice = None;
        match first {
            Some((s, _)) if s.part == part => self.say("Both faces are on one part. Click a face of another part.", false, cx),
            None => {
                a.pick = Some((Spot { part, face }, spot));
                a.dress(cx);
                cx.notify();
            }
            Some((s, _)) => {
                let to = Spot { part, face };
                self.asm_mate(how, s, to, cx);
            }
        }
    }

    /// Puts `part` on `to`.
    pub fn asm_mate(&mut self, how: How, part: Spot, to: Spot, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| {
            // The one that is fixed cannot be the one that moves.
            let fixed = |s: &Spot| a.doc.parts.iter().any(|p| p.name == s.part && p.fixed);
            let (part, to) = if fixed(&part) && !fixed(&to) { (to, part) } else { (part, to) };
            a.last = Some(part.part.clone());
            a.doc.mates.push(Mate { name: a.doc.free_mate(), how, part, to, by: String::new(), off: false });
            (a.tool, a.pick, a.at, a.mate) = (None, None, None, Some(a.doc.mates.len() - 1));
        });
    }

    /// Against becomes flush and back. A part on an axis is turned round on it.
    fn asm_flip(&mut self, m: usize, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| {
            let Some(mate) = a.doc.mates.get_mut(m) else { return };
            a.last = Some(mate.part.part.clone());
            match mate.how {
                How::Against => mate.how = How::Flush,
                How::Flush => mate.how = How::Against,
                _ => {
                    let spot = mate.part.clone();
                    let Some(p) = a.doc.parts.iter_mut().find(|p| p.name == spot.part) else { return };
                    let Some(quarter_model::doc::mates::Form::Axis { at, along }) = a.shelf.get(&p.file).ok().and_then(|l| l.face(&spot.face).copied()) else { return };
                    let pose = Pose::new(p.at, p.turn);
                    let (way, on) = (pose.way(along), pose.put(at));
                    // Half a turn around a line across the axis, through the middle of the face.
                    let k = (0..3).min_by(|a, b| way[*a].abs().total_cmp(&way[*b].abs())).unwrap_or(0);
                    let mut across = [0.; 3];
                    across[k] = 1.;
                    let lean = way[k];
                    let across = [0, 1, 2].map(|i| across[i] - way[i] * lean);
                    let l = across.iter().map(|v| v * v).sum::<f64>().sqrt();
                    let new = pose.turned(across.map(|v| v / l * std::f64::consts::PI));
                    let now = new.put(at);
                    (p.at, p.turn) = ([0, 1, 2].map(|i| new.at[i] + on[i] - now[i]), new.turn());
                }
            }
        });
    }

    fn asm_unmate(&mut self, m: usize, cx: &mut Context<Self>) {
        self.asm_change(cx, |a| {
            if m < a.doc.mates.len() {
                a.doc.mates.remove(m);
            }
            a.mate = None;
        });
    }

    fn asm_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &self.assembly else { return };
        let mut want: Vec<(&'static str, String, &str)> = vec![];
        if let Some(p) = a.at.and_then(|i| a.doc.parts.get(i)) {
            want.extend([("name", p.name.clone(), ""), ("number", p.number.clone(), "the name of its file")]);
        } else if let Some(m) = a.mate.and_then(|m| a.doc.mates.get(m)) {
            if m.how != How::Concentric {
                want.push(("by", m.by.clone(), if m.how == How::Angle { "0 deg" } else { "0 mm" }));
            }
        } else {
            want.push(("assembly", a.doc.name.clone(), ""));
        }
        // The same boxes stay, so that somebody who types goes on typing.
        if a.boxes.len() == want.len() && a.boxes.iter().zip(&want).all(|(b, w)| b.0 == w.0 && b.1.read(cx).text().trim() == w.1.trim()) {
            return;
        }
        let theme = self.theme.clone();
        let boxes = want.into_iter().map(|(key, text, hint)| {
            let input = cx.new(|cx| {
                let mut i = Input::new(hint, theme.clone(), cx);
                i.set(&text, cx);
                i
            });
            cx.subscribe(&input, move |s: &mut Self, i, e, cx| if matches!(e, InputEvent::Changed) { let v = i.read(cx).text().trim().to_string(); s.asm_typed(key, &v, cx) }).detach();
            (key, input)
        }).collect();
        if let Some(a) = &mut self.assembly {
            a.boxes = boxes;
        }
    }

    fn asm_typed(&mut self, key: &'static str, v: &str, cx: &mut Context<Self>) {
        let v = v.to_string();
        self.asm_change(cx, |a| match key {
            "assembly" => a.doc.name = v,
            "by" => if let Some(m) = a.mate.and_then(|m| a.doc.mates.get_mut(m)) { a.last = Some(m.part.part.clone()); m.by = v },
            "number" => if let Some(p) = a.at.and_then(|i| a.doc.parts.get_mut(i)) { p.number = v },
            // A name that another part has, or none at all, waits until it is whole.
            _ => if let Some(i) = a.at.filter(|_| !v.is_empty() && !a.doc.parts.iter().any(|p| p.name == v)) {
                let old = a.doc.parts[i].name.clone();
                if a.hidden.remove(&old) {
                    a.hidden.insert(v.clone());
                }
                a.doc.rename(i, &v);
            },
        });
    }

    // ---------- saving

    pub fn asm_save(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Assembly;
        let Some(a) = &self.assembly else { return self.say("There is no assembly on this page yet.", false, cx) };
        if let Some(p) = a.path.clone() {
            return self.asm_save_to(&p, cx);
        }
        let name = a.doc.name.trim().to_lowercase().replace(|c: char| !c.is_alphanumeric(), "-");
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(None), Some(&format!("{}.{ENDS}", if name.is_empty() { "assembly" } else { &name })));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, ENDS);
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| {
                    if let Some(a) = &mut s.assembly {
                        // The dialog asked before it writes over a file that is there.
                        a.watch = Watch::of(&f);
                    }
                    s.asm_save_to(&f, cx);
                }).ok();
            }
        })
        .detach();
    }

    /// Writes the assembly, and beside it the parts that are in no file yet.
    pub fn asm_save_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assembly else { return };
        if self.fitting.is_some() && !a.fresh.is_empty() {
            return self.say("Not saved: a part is still being added, try again in a moment.", false, cx);
        }
        if !a.watch.may_write(path) {
            return self.say(quarter_kit::disk::CHANGED, false, cx);
        }
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let old = a.folder();
        let mut new: Vec<(PathBuf, Vec<u8>)> = vec![];
        for p in &a.doc.parts {
            let to = place_of(&p.file, Some(&folder));
            // It lies where the assembly says, and is the one that is meant.
            let on_disk = to.as_ref().is_some_and(|t| t.is_file());
            let mine = a.inline.get(&p.file);
            if Path::new(&p.file).is_absolute() || on_disk && mine.is_none() {
                continue;
            }
            let (Some(to), Ok(b)) = (to, bytes_of(&p.file, old.as_deref(), &a.inline)) else { continue };
            if on_disk && std::fs::read(&to).ok().as_ref() != Some(&b) {
                let told = format!("Not saved: {} is in that folder already and is another part. Choose another folder.", p.file);
                return self.say(told, false, cx);
            }
            if !on_disk && !new.iter().any(|n| n.0 == to) {
                new.push((to, b));
            }
        }
        // Parts that lie in the folder of the assembly are named from there, so the folder can be moved as a whole.
        for p in &mut a.doc.parts {
            let short = file_from(Path::new(&p.file), Some(&folder));
            if short != p.file && Path::new(&p.file).is_absolute() {
                a.shelf.rename(&p.file, &short);
                p.file = short;
            }
        }
        let text = a.doc.write();
        let wrote = new.iter().try_for_each(|(f, b)| statics::shop::replace(f, b).map_err(|e| format!("{}: {e}", name_of(f)))).and_then(|()| statics::shop::replace(path, text.as_bytes()).map_err(|e| e.to_string()));
        if let Err(e) = wrote {
            return self.say(format!("Not saved: {}. Save it in another folder or under another name.", e.trim_end_matches('.')), false, cx);
        }
        a.watch.set(Some(path));
        let before = a.path.replace(path.to_path_buf());
        // A new part whose adding was stopped gets its name and its place after this, and they are to be saved too.
        (a.base, a.dirty, a.behind) = (text, !a.fresh.is_empty(), Behind::of([path]));
        a.inline.clear();
        self.drafts.done(&before.unwrap_or_else(|| unfiled("assembly")));
        self.drafts.done(path);
        self.remember(path);
        let more = match new.len() { 0 => String::new(), 1 => " Its part that was in no file is beside it.".into(), n => format!(" Its {n} parts that were in no file are beside it.") };
        self.say(format!("Saved {}.{more}", name_of(path)), true, cx);
        self.asm_work(cx);
    }

    /// The assembly as one STEP file, or its parts list for a spreadsheet.
    pub fn asm_export(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        if let Some(why) = self.asm_no_export(cx) {
            return self.say(why, false, cx);
        }
        let Some(a) = &self.assembly else { return };
        let stem = a.path.as_deref().and_then(Path::file_stem).map_or_else(|| a.doc.name.clone(), |s| s.to_string_lossy().into_owned()).replace(['/', '\\', ':'], "-");
        let name = if kind == "csv" { format!("{stem} parts list.csv") } else { format!("{stem}.{kind}") };
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(a.folder().as_deref()), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, kind);
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| s.asm_export_to(&f, kind, cx)).ok();
            }
        })
        .detach();
    }

    fn asm_no_export(&mut self, cx: &mut Context<Self>) -> Option<&'static str> {
        // What was stopped is worked out first.
        if self.fitting.is_none() && self.assembly.as_ref().is_some_and(|a| !a.solved) {
            self.asm_work(cx);
        }
        let Some(a) = &self.assembly else { return Some("There is no assembly on this page yet.") };
        if a.doc.parts.is_empty() {
            Some("Not saved: there is no part in the assembly yet.")
        } else if self.fitting.is_some() {
            Some("Not saved: the assembly is still being worked out. Try again in a moment.")
        } else if a.stand.missing > 0 {
            Some("Not saved: a part could not be read, so the file would leave it out. See the list of parts.")
        } else {
            None
        }
    }

    pub fn asm_export_to(&mut self, f: &Path, kind: &str, cx: &mut Context<Self>) {
        // The parts may have been written again while the dialog was open.
        self.asm_files(true, cx);
        if let Some(why) = self.asm_no_export(cx) {
            return self.say(why, false, cx);
        }
        let Some(a) = &self.assembly else { return };
        if let Some(p) = part_at(&a.doc, &a.folder().unwrap_or_default(), f) {
            let told = format!("Not saved: {p} is a part of this assembly, and this would write over it. Choose another name.");
            return self.say(told, false, cx);
        }
        let text = if kind == "csv" { Ok(csv(&rows(&a.doc, &a.shelf))) } else { step(&a.doc, &a.shelf) };
        let lost = a.stand.mates.iter().any(Result::is_err);
        match text.and_then(|t| statics::shop::replace(f, t.as_bytes()).map_err(|e| e.to_string())) {
            Ok(()) if lost && kind != "csv" => self.say(format!("Saved {}, but a mate does not hold, so a part may not stand where it should.", name_of(f)), false, cx),
            Ok(()) => {
                let told = format!("Saved {}.", f.display());
                quarter_kit::report::saved_as(&told, f);
                self.say(told, true, cx);
            }
            Err(e) => self.say(format!("Not saved: {}.", e.trim_end_matches('.')), false, cx),
        }
    }

    /// Whether two parts are in each other, by the same check as for an assembly from another program.
    pub fn asm_clash(&mut self, cx: &mut Context<Self>) {
        // A part may have been written again since the last look of the clock.
        self.asm_files(true, cx);
        if let Some(why) = self.asm_no_export(cx) {
            return self.say(why.replacen("Not saved", "Not checked", 1), false, cx);
        }
        let Some(a) = &self.assembly else { return };
        let (doc, shelf) = (a.doc.clone(), a.shelf.clone());
        let of = doc.clone();
        work::run(self, |s| &mut s.crossing, "Checking for clashes", cx, move |_: &Signal| {
            let job = statics::clash::run("assembly.step", step(&doc, &shelf)?.as_bytes())?;
            let mut lines: Lines = job.checks.iter().map(|c| (Some(c.say), format!("{}: {}", c.name, c.detail))).collect();
            lines.extend(job.notes.iter().map(|n| (None, n.clone())));
            Ok::<_, String>(lines)
        }, move |s, found, cx| {
            if s.asm_parts(true, cx) {
                return s.say("No clash result: a part changed while it was checked. Check it again.", false, cx);
            }
            if let Some(a) = s.assembly.as_mut().filter(|a| a.doc == of) {
                a.clash = Some(found);
            }
            cx.notify();
        });
        cx.notify();
    }

    // ---------- how it looks

    pub fn asm_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some(a) = &self.assembly else {
            return quarter_kit::dock::region(t).flex().flex_1().child(quarter_kit::message(t, "layers", "Assembly", &["Put parts together: add parts that you drew, STEP files and standard parts, and mate their faces. You see what can still move, what it weighs and what is in it, and save it as one STEP file with a parts list.".into()], Some(div().debug_selector(|| "assembly-none".into()).flex().flex_wrap().justify_center().gap_2()
                .child(button(t, "assembly-new", "New assembly", Some("plus"), Kind::Primary, cx.listener(|s, _, _, cx| s.asm_new(cx))))
                .child(button(t, "assembly-open", "Open assembly…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_assembly(cx))))
                .child(button(t, "assembly-example", "Try the shaft support", Some("box"), Kind::Quiet, cx.listener(|s, _, _, cx| s.asm_sample(cx))))
                .into_any_element())));
        };
        let line = self.fitting.as_ref().and_then(|j| j.line(t, "statics", "assembly-stop", cx, cx.listener(|s, _, _, cx| {
            s.fitting = None;
            s.say("Stopped, so the assembly was not worked out.", true, cx);
        })));
        let middle = quarter_kit::dock::region(t).relative().flex_1().min_w_0().min_h_0().overflow_hidden().child(a.view.clone())
            .children(self.held_note("assembly-held", a.behind.held.as_ref()))
            .children(line.map(|l| div().absolute().top_12().left_0().right_0().flex().justify_center().child(div().px_4().rounded_full().bg(c(quarter_kit::tokens::colour(t, "pill"))).shadow(quarter_kit::look::float_shadow(t)).child(l))))
            .when(a.doc.parts.is_empty() && self.fitting.is_none(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().text_color(c(t.ink_3)).child("Add the first part. It is fixed, and the others are mated to it.")));
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(self.asm_left_panel(a, cx)).child(middle).child(self.asm_right_panel(a, cx))
    }

    fn asm_left_panel(&self, a: &Assembling, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let note = |w: String| div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).line_height(relative(1.4)).child(w);
        let cell = |i: &Entity<Input>| div().flex().flex_1().min_w_0().items_center().h(px(28.)).px_2().rounded(px(8.)).bg(c(t.field)).child(i.clone());
        let named = |key: &str, name: &str| a.boxes.iter().find(|b| b.0 == key).map(|b| div().flex().items_center().gap_2().child(div().flex_none().w(px(84.)).text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name.to_string())).child(cell(&b.1)));
        let small = |b: gpui::Stateful<Div>| b.h(px(26.)).px(px(10.)).text_size(px(scale::LABEL));
        let waits = self.asm_waits(a);
        let parts = a.doc.parts.iter().enumerate().map(|(i, p)| {
            let on = a.at == Some(i);
            let wrong = a.shelf.get(&p.file).err().filter(|_| self.fitting.is_none());
            let state = wrong.clone().unwrap_or_else(|| if waits { "not worked out yet".into() } else { a.stand.words(i, p.fixed) });
            let dot = if on { c(t.accent) } else { palette::series(a.colour(i)) };
            let row = quarter_kit::reach(t, div().id(SharedString::from(format!("assembly-part {i}")))).debug_selector(move || format!("assembly-part {i}")).role(Role::ListItem).aria_label(SharedString::from(p.name.clone())).aria_selected(on)
                .flex().items_center().gap_2().px_2().py_1().rounded(px(8.)).cursor_pointer()
                .when(on, |d| d.bg(c(t.surface_selected))).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().flex_none().size(px(9.)).rounded_sm().bg(dot))
                .child(div().flex_1().min_w_0().child(div().truncate().when(on, |d| d.font_weight(FontWeight::MEDIUM)).child(p.name.clone())).child(div().text_size(px(scale::NOTE)).text_color(c(if wrong.is_some() { t.removed_ink } else { t.ink_3 })).child(state)))
                .child(icon_button(t, SharedString::from(format!("assembly-hide {i}")), if a.hidden.contains(&p.name) { "eye-off" } else { "eye" }, if a.hidden.contains(&p.name) { "Show" } else { "Hide" }, false, cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    s.asm_hide(i, cx)
                })))
                .on_click(cx.listener(move |s, _, _, cx| s.asm_select(Some(i), None, cx)));
            let more = on.then(|| {
                let lacks = a.shelf.get(&p.file).is_ok() && (!p.material.is_empty() || rows(&Assembly { parts: vec![p.clone()], ..Assembly::default() }, &a.shelf).first().is_none_or(|r| r.each.is_none()));
                div().flex().flex_col().gap_1p5().px_2().pb_2()
                    .children(named("name", "Name")).children(named("number", "Part number"))
                    .when(lacks, |d| d.child(note("No density is known. What is it made of?".into())).child(div().flex().flex_wrap().gap_1().children(quarter_solid::MATERIALS.iter().map(|m| {
                        let name = m.0;
                        quarter_kit::pieces::chip(t, SharedString::from(format!("assembly-material {name}")), name, p.material == name).h(px(24.)).text_size(px(scale::NOTE)).on_click(cx.listener(move |s, _, _, cx| s.asm_change(cx, |a| if let Some(p) = a.doc.parts.get_mut(i) { p.material = name.into() })))
                    }))))
                    .child(div().flex().flex_wrap().gap_1()
                        .child(small(button(t, "assembly-fix", if p.fixed { "Let go" } else { "Fix" }, None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_fix(i, cx)))))
                        .child(small(button(t, "assembly-edit", "Open part", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_edit(i, cx)))))
                        .child(small(button(t, "assembly-again", "Add again", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_again(i, cx)))))
                        .child(small(button(t, "assembly-drop", "Remove", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_drop(i, cx))))))
            });
            div().child(row).children(more).into_any_element()
        }).collect::<Vec<AnyElement>>();
        let mates = a.doc.mates.iter().enumerate().map(|(i, m)| {
            let on = a.mate == Some(i);
            let why = a.stand.mates.get(i).and_then(|r| r.as_ref().err()).filter(|_| self.fitting.is_none());
            let by = if m.by.trim().is_empty() || m.how == How::Concentric { String::new() } else { format!(", {}", m.by) };
            let row = quarter_kit::reach(t, div().id(SharedString::from(format!("assembly-mate {i}")))).debug_selector(move || format!("assembly-mate {i}")).role(Role::ListItem).aria_label(SharedString::from(m.name.clone())).aria_selected(on)
                .flex().flex_col().px_2().py_1().rounded(px(8.)).cursor_pointer().when(m.off, |d| d.opacity(0.5))
                .when(on, |d| d.bg(c(t.surface_selected))).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().truncate().when(on, |d| d.font_weight(FontWeight::MEDIUM)).child(format!("{}: {} on {}{by}", title(m.how), m.part.part, m.to.part)))
                .child(div().truncate().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(format!("{} on {}", m.part.face, m.to.face)))
                .children(why.map(|w| div().text_size(px(scale::NOTE)).line_height(relative(1.4)).text_color(c(t.removed_ink)).child(w.clone())))
                .on_click(cx.listener(move |s, _, _, cx| s.asm_select(None, Some(i), cx)));
            let more = on.then(|| div().flex().flex_col().gap_1p5().px_2().pb_2()
                .children(named("by", if m.how == How::Angle { "Angle" } else { "Distance" }))
                .child(div().flex().flex_wrap().gap_1()
                    .when(m.how != How::Angle, |d| d.child(small(button(t, "assembly-flip", "Turn over", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_flip(i, cx))))))
                    .child(small(button(t, "assembly-off", if m.off { "Turn on" } else { "Turn off" }, None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_change(cx, |a| if let Some(m) = a.doc.mates.get_mut(i) { m.off = !m.off })))))
                    .child(small(button(t, "assembly-unmate", "Remove", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_unmate(i, cx)))))));
            div().child(row).children(more).into_any_element()
        }).collect::<Vec<AnyElement>>();
        let tools = div().flex().flex_wrap().gap_1().children(HOWS.map(|h| {
            let on = a.tool == Some(h);
            quarter_kit::pieces::chip(t, SharedString::from(format!("assembly-tool {}", h.word())), title(h), on).debug_selector(move || format!("assembly-tool {}", h.word())).on_click(cx.listener(move |s, _, _, cx| s.asm_tool((!on).then_some(h), cx)))
        }));
        let about = match a.tool {
            None => "Choose a mate, then click two faces.",
            Some(How::Against) => "Two flat faces look at each other, as when one part lies on another.",
            Some(How::Flush) => "Two flat faces look the same way and lie in one plane.",
            Some(How::Concentric) => "Two round faces get one axis, as a screw in its hole.",
            Some(How::Angle) => "The angle between the ways that two faces look.",
        };
        let loose = !a.doc.parts.is_empty() && !a.doc.parts.iter().any(|p| p.fixed);
        quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(300.)).min_h_0()
            .child(div().id("assembly-form").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_2().p_3()
                .child(div().flex().items_center().gap_2().child(div().flex_1().min_w_0().truncate().text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(if a.doc.name.is_empty() { "Assembly".to_string() } else { a.doc.name.clone() }))
                    .child(icon_button(t, "assembly-open", "folder-open", "Open assembly…", false, cx.listener(|s, _, _, cx| s.ask_assembly(cx))))
                    .child(icon_button(t, "assembly-new", "plus", "New assembly", false, cx.listener(|s, _, _, cx| s.asm_new(cx)))))
                .children(named("assembly", "Name"))
                .child(small_title(t, "Parts")).child(div().flex().flex_col().children(parts))
                .child(div().flex().flex_wrap().gap_1p5()
                    .child(small(button(t, "assembly-add", "Add part…", Some("plus"), Kind::Quiet, cx.listener(|s, _, _, cx| s.asm_ask_part(cx)))))
                    .child(small(button(t, "assembly-stock", "Standard part", Some("grid-3x3"), Kind::Quiet, cx.listener(|s, _, _, cx| s.open_stock(cx))))))
                .when(loose, |d| d.child(note("No part is fixed, so the whole can move. Select one and press Fix.".into())))
                .child(small_title(t, "Mates")).child(tools).child(note(about.into())).child(div().flex().flex_col().children(mates)))
            .child(div().flex().flex_none().p_3().child(button(t, "assembly-save", "Save", Some("save"), Kind::Primary, cx.listener(|s, _, _, cx| s.asm_save(cx))).debug_selector(|| "assembly-save".into())))
    }

    fn asm_right_panel(&self, a: &Assembling, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let words = |w: String| div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).line_height(relative(1.45)).child(w);
        let tint = |say: Say| match say { Say::Pass => (t.added_ink, t.added_bg), Say::Fail => (t.removed_ink, t.removed_bg), Say::NotChecked => (t.changed_ink, t.changed_bg) };
        let waits = self.asm_waits(a);
        let (head, say) = if waits { ("Not checked: not worked out yet".to_string(), Say::NotChecked) } else { a.verdict() };
        let (ink, bg) = tint(say);
        let list = rows(&a.doc, &a.shelf);
        let w = weight(&a.doc, &a.shelf);
        let gram = |v: f64| quarter_units::write(v / 1000., quarter_units::Kind::MASS);
        let table = list.iter().map(|r| div().flex().gap_2().py_1().text_size(px(scale::LABEL))
            .child(div().flex_none().w(px(22.)).text_color(c(t.ink_3)).child(r.count.to_string()))
            .child(div().flex_1().min_w_0().child(div().truncate().child(r.name.clone())).child(div().truncate().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(if r.material.is_empty() { r.number.clone() } else { format!("{}, {}", r.number, r.material) })))
            .child(div().flex_none().text_color(c(if r.each.is_some() { t.ink_2 } else { t.changed_ink })).child(r.each.map_or("no density".to_string(), |m| gram(m * r.count as f64)))));
        let big = |name: &str, value: String, open: bool| div().flex().items_baseline().gap_2().child(div().flex_1().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name.to_string())).child(div().text_size(px(if open { scale::LABEL } else { scale::TITLE })).font_weight(FontWeight::SEMIBOLD).text_color(c(if open { t.changed_ink } else { t.ink })).child(value));
        let apart = usize::from(a.apart);
        let me = cx.entity().downgrade();
        let track = quarter_kit::pieces::text_segments(t, "assembly-apart", &["Together", "Apart"], apart, apart as f32, 92., move |i, _, cx| _ = me.update(cx, |s, cx| {
            if let Some(a) = &mut s.assembly {
                (a.apart, a.tool, a.pick) = (i == 1, None, None);
                a.dress(cx);
            }
            cx.notify();
        }));
        let clash = a.clash.as_ref().filter(|_| self.crossing.is_none()).map(|found| div().debug_selector(|| "assembly-clashes".into()).flex().flex_col().gap_1p5().children(match found {
            Err(e) => vec![div().p_2().rounded(px(10.)).bg(c(t.changed_bg)).text_color(c(t.changed_ink)).text_size(px(scale::LABEL)).child(format!("Not checked: {e}"))],
            Ok(l) => l.iter().take(60).map(|(say, l)| match say {
                Some(s) => { let (ink, bg) = tint(*s); div().p_2().rounded(px(10.)).bg(c(bg)).text_color(c(ink)).text_size(px(scale::LABEL)).line_height(relative(1.45)).child(match s { Say::Pass => format!("Pass: {l}"), Say::Fail => format!("Clash: {l}"), Say::NotChecked => format!("Not checked: {l}") }) }
                None => words(l.clone()),
            }).collect(),
        }));
        let body = if a.doc.parts.is_empty() { div().child(words("The parts list, the mass and the balance point stand here once there are parts.".into())) } else {
            div().flex().flex_col().gap_2()
                .child(div().id("assembly-verdict").debug_selector(|| "assembly-verdict".into()).role(Role::Alert).aria_label(SharedString::from(head.clone())).p_3().rounded(px(16.)).bg(c(bg)).text_color(c(ink)).font_weight(FontWeight::SEMIBOLD).child(head))
                .child(track)
                .child(small_title(t, "Parts list")).child(div().debug_selector(|| "assembly-list".into()).flex().flex_col().children(table))
                .child(match w.total { Some(m) => big("Mass", gram(m), false), None => big("Mass", format!("not known: {}", w.open.join(", ")), true) })
                .children(w.centre.filter(|_| !waits).map(|p| big("Balance point, mm", p.map(|v| number((v * 100.).round() / 100.)).join(", "), false)))
                .child(small_title(t, "Clashes"))
                .when(self.crossing.is_some(), |d| d.child(words("Checking for clashes…".into())))
                .children(clash)
                .when(self.crossing.is_none(), |d| d.child(div().flex().child(button(t, "assembly-clash", "Check for clashes", Some("layers"), Kind::Quiet, cx.listener(|s, _, _, cx| s.asm_clash(cx))))))
        };
        quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(300.)).min_h_0()
            .child(div().id("assembly-results").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_2().p_3().child(body))
            .child(div().flex().flex_none().flex_wrap().gap_2().p_3()
                .child(button(t, "assembly-step", "Export STEP…", Some("download"), Kind::Quiet, cx.listener(|s, _, _, cx| s.asm_export("step", cx))))
                .child(button(t, "assembly-csv", "Save parts list…", Some("list-todo"), Kind::Quiet, cx.listener(|s, _, _, cx| s.asm_export("csv", cx)))))
    }
}

impl Assembling {
    /// The parts that are read from the disk are read again the next time.
    fn forget_disk(&mut self) {
        let gone: Vec<String> = self.doc.parts.iter().map(|p| p.file.clone()).filter(|f| !self.inline.contains_key(f)).collect();
        gone.iter().for_each(|f| self.shelf.forget(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quarter_kit::inputs::EVERY;

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-assembly-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn of<T>(s: &Entity<Statics>, cx: &gpui::VisualTestContext, f: impl FnOnce(&Assembling) -> T) -> T {
        s.read_with(cx, |s, _| f(s.assembly.as_ref().expect("an assembly")))
    }

    /// Presses the face of this name on this part, as a click in the view does.
    fn press(s: &Entity<Statics>, cx: &mut gpui::VisualTestContext, part: &str, face: &str) {
        s.update(cx, |s, cx| {
            let a = s.assembly.as_ref().unwrap();
            let i = a.doc.parts.iter().position(|p| p.name == part).unwrap_or_else(|| panic!("no {part}"));
            let layer = a.shown().iter().position(|x| *x == i).unwrap();
            let t = a.shelf.get(&a.doc.parts[i].file).unwrap().triangles(face).next().unwrap_or_else(|| panic!("no {face}"));
            s.asm_press(Some((layer, t)), [0.; 3], cx);
        });
        cx.run_until_parked();
    }

    /// The way of a designer: a new assembly, two parts from files and a screw from the shelf, mates by clicks, the parts
    /// list, a STEP file, saved, opened again, and a part that is changed in its own file.
    #[gpui::test]
    fn parts_are_added_mated_listed_saved_and_followed(cx: &mut gpui::TestAppContext) {
        let dir = folder("way");
        for (n, t) in SAMPLE_PARTS {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.go_to(Page::Assembly, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("assembly-none").is_some());
        s.update(cx, |s, cx| s.asm_new(cx));
        for f in ["base.part", "block.part"] {
            s.update(cx, |s, cx| s.asm_add(&dir.join(f), cx));
            cx.run_until_parked();
        }
        // The first one is fixed. The second stands beside it, free.
        of(&s, cx, |a| {
            assert_eq!(a.doc.parts.iter().map(|p| (p.name.as_str(), p.fixed)).collect::<Vec<_>>(), [("Base", true), ("Block", false)]);
            assert!(a.doc.parts[1].at[0] > 80. && a.stand.total == 6, "{:?} {}", a.doc.parts[1].at, a.stand.total);
        });
        let mates = [(How::Against, "Body.bottom", "Plate.top"), (How::Concentric, "Insert holes.wall 1", "Screw holes.wall 1"), (How::Concentric, "Insert holes.wall 2", "Screw holes.wall 2")];
        for (how, part, to) in mates {
            s.update(cx, |s, cx| s.asm_tool(Some(how), cx));
            press(&s, cx, "Block", part);
            press(&s, cx, "Base", to);
        }
        of(&s, cx, |a| {
            assert!(a.stand.whole() && a.stand.total == 0, "{:?}", a.stand);
            let at = a.doc.parts[1].at;
            assert!((0..3).all(|k| (at[k] - [0., 0., 8.][k]).abs() < 1e-3), "{at:?}");
        });
        // A round face cannot lie against a flat one, and that is said.
        s.update(cx, |s, cx| s.asm_tool(Some(How::Against), cx));
        press(&s, cx, "Block", "Bore.wall");
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.contains("two flat faces"))));
        // A screw from the shelf, from below, first the wrong way: turned over it goes in.
        let screw = Pick { family: FAMILIES[0], row: FAMILIES[0].rows().iter().position(|r| r.name == "M5").unwrap(), long: 16. };
        s.update(cx, |s, cx| s.asm_add_stock(screw, cx));
        cx.run_until_parked();
        let name = "M5 x 16 ISO 4762";
        s.update(cx, |s, cx| s.asm_mate(How::Concentric, Spot { part: name.into(), face: "Shank.wall".into() }, Spot { part: "Base".into(), face: "Screw holes.wall 1".into() }, cx));
        cx.run_until_parked();
        let up = |a: &Assembling| a.stand.poses[2].way([0., 0., 1.])[2];
        let before = of(&s, cx, up);
        s.update(cx, |s, cx| s.asm_flip(3, cx));
        cx.run_until_parked();
        assert!(before * of(&s, cx, up) < -0.99, "turned round on its axis");
        s.update(cx, |s, cx| s.asm_mate(How::Against, Spot { part: name.into(), face: "Head.bottom".into() }, Spot { part: "Base".into(), face: "Plate.bottom".into() }, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("assembly-verdict").is_some() && cx.debug_bounds("assembly-list").is_some());
        of(&s, cx, |a| {
            assert!(a.stand.whole() && a.stand.total == 1 && a.stand.words(2, false) == "can turn around z", "{:?}", a.stand);
            let list = rows(&a.doc, &a.shelf);
            assert_eq!(list.iter().map(|r| (r.name.as_str(), r.count)).collect::<Vec<_>>(), [("Base", 1), ("Block", 1), (name, 1)]);
            // 68.094 + 230.925 + 4.42 g, by hand in crates/model/tests/assembly.rs.
            assert!((weight(&a.doc, &a.shelf).total.unwrap() - 303.44).abs() < 0.05, "{:?}", weight(&a.doc, &a.shelf));
        });
        // Saved, the screw lies beside the others as a file, and all are named from the folder.
        let file = dir.join("support.assy");
        s.update(cx, |s, cx| s.asm_save_to(&file, cx));
        cx.run_until_parked();
        assert!(dir.join(format!("{name}.part")).is_file(), "{:?}", s.read_with(cx, |s, _| s.notice.clone()));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("file = \"base.part\"") && !text.contains(&dir.display().to_string()), "{text}");
        assert!(of(&s, cx, |a| !a.dirty));
        let (list, out) = (dir.join("list.csv"), dir.join("support.step"));
        s.update(cx, |s, cx| {
            s.asm_export_to(&list, "csv", cx);
            s.asm_export_to(&out, "step", cx);
        });
        cx.run_until_parked();
        let bom = std::fs::read_to_string(&list).unwrap();
        let same = statics::bom::compare("a.csv", &bom, "b.csv", &bom, statics::bom::Options { sum_duplicates: false });
        assert!(same.report.error.is_none() && same.report.changed.is_empty(), "the list is read by Compare BOMs");
        assert_eq!(quarter_solid::read("support.step", &std::fs::read(&out).unwrap()).unwrap().bodies.len(), 3);
        // Opened again by its file, it stands as it did.
        s.update(cx, |s, cx| s.open(file.clone(), cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.path.as_deref() == Some(file.as_path()) && a.stand.whole() && a.stand.total == 1));
        // Another program saves the base with 12 mm: the block goes up with it, without a click.
        let thick = SAMPLE_PARTS[0].1.replace("thick = \"8 mm\"", "thick = \"12 mm\"");
        std::fs::write(dir.join("base.part"), thick).unwrap();
        for _ in 0..3 {
            cx.executor().advance_clock(EVERY);
            cx.run_until_parked();
        }
        of(&s, cx, |a| assert!((a.doc.parts[1].at[2] - 12.).abs() < 1e-3 && !a.dirty, "{:?}", a.doc.parts[1].at));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn the_example_holds_has_no_clash_and_goes_back_step_by_step(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_sample(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.stand.whole() && a.stand.total == 3 && !a.dirty, "{:?}", a.stand));
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("assembly-clashes").is_some());
        of(&s, cx, |a| {
            let l = a.clash.as_ref().unwrap().as_ref().unwrap();
            assert!(l.iter().any(|x| x.0 == Some(Say::Pass)) && !l.iter().any(|x| matches!(x.0, Some(Say::Fail | Say::NotChecked))), "{l:?}");
        });
        // The shaft 20 mm further in: a distance is typed, and undo takes it back.
        s.update(cx, |s, cx| {
            s.asm_select(None, Some(4), cx);
            s.asm_typed("by", "15 mm", cx);
        });
        cx.run_until_parked();
        let end = |a: &Assembling| a.stand.poses[2].put([0., 0., 100.])[1];
        assert!((of(&s, cx, end) - 30.).abs() < 0.01, "15 + 15 mm, {}", of(&s, cx, end));
        assert!(of(&s, cx, |a| a.clash.is_none()), "the answer was of the assembly before");
        s.update(cx, |s, cx| s.asm_undo(true, cx));
        cx.run_until_parked();
        assert!((of(&s, cx, end) - 50.).abs() < 0.01);
        // The screws 3 mm too deep are in the base: that is a clash.
        s.update(cx, |s, cx| {
            s.asm_select(None, Some(6), cx);
            s.asm_typed("by", "-3 mm", cx);
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.as_ref().unwrap().as_ref().unwrap().iter().any(|x| x.0 == Some(Say::Fail)), "{:?}", a.clash));
        // Without the block its mates are gone too, and the shaft is loose.
        s.update(cx, |s, cx| s.asm_drop(1, cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert_eq!((a.doc.parts.len(), a.doc.mates.len(), a.stand.free[1]), (4, 4, 6)));
        assert!(s.read_with(cx, |s, cx| s.close_question(cx)).is_some_and(|q| q == "this assembly"));
    }

    /// An export does not write over a STEP file that the assembly is made of.
    #[gpui::test]
    fn an_export_over_one_of_its_own_parts_is_refused(cx: &mut gpui::TestAppContext) {
        let dir = folder("own-part");
        let (own, other) = (dir.join("base.step"), dir.join("whole.step"));
        let base = quarter_model::Doc::read(SAMPLE_PARTS[0].1).unwrap();
        let text = quarter_model::Engine::default().build(base, true).1.step_file.unwrap();
        std::fs::write(&own, &text).unwrap();
        std::fs::write(&other, "old").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_new(cx));
        s.update(cx, |s, cx| s.asm_add(&own, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.asm_export_to(&dir.join(".").join("base.step"), "step", cx));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("is a part of this assembly"))));
        assert_eq!(std::fs::read_to_string(&own).unwrap(), text);
        // Another file is written over, as the dialog asked.
        s.update(cx, |s, cx| s.asm_export_to(&other, "step", cx));
        assert!(std::fs::read_to_string(&other).unwrap().starts_with("ISO-10303-21"), "{:?}", s.read_with(cx, |s, _| s.notice.clone()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A part that is still being added has no name and no place yet. Nothing writes it down so, and the window stays.
    #[gpui::test]
    fn a_part_that_is_still_being_added_is_not_saved_without_its_place(cx: &mut gpui::TestAppContext) {
        let dir = folder("adding");
        for (n, t) in &SAMPLE_PARTS[..2] {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let (file, block) = (dir.join("two.assy"), dir.join("block.part"));
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_new(cx));
        s.update(cx, |s, cx| s.asm_add(&dir.join("base.part"), cx));
        cx.run_until_parked();
        let refused = |s: &Statics| s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("a part is still being added, try again in a moment"));
        s.update(cx, |s, cx| {
            s.asm_add(&block, cx);
            s.asm_save_to(&file, cx);
            assert!(refused(s), "{:?}", s.notice);
        });
        assert!(!file.exists());
        cx.run_until_parked();
        s.update(cx, |s, cx| s.asm_save_to(&file, cx));
        cx.run_until_parked();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("name = \"Block\"") && !text.contains("New part") && of(&s, cx, |a| !a.dirty), "{text}");
        // The same on the way out of the window: it does not close.
        s.update(cx, |s, cx| {
            s.asm_add(&block, cx);
            s.save_unsaved(cx);
            assert!(refused(s) && s.close_question(cx).is_some(), "{:?}", s.notice);
        });
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        // Stopped and then saved, the part gets its name and its place after the save, and that is still to be saved.
        s.update(cx, |s, cx| {
            s.asm_add(&block, cx);
            s.fitting = None;
            s.asm_save_to(&file, cx);
            assert!(s.close_question(cx).is_some());
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.dirty && a.doc.parts.len() == 4 && a.doc.parts[3].name.starts_with("Block") && a.doc.parts[3].at[0] > 0., "{:?}", a.doc.parts));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Undo and redo go back to a part that had no name and no place yet: it gets them then, and is not saved without.
    #[gpui::test]
    fn undo_gives_a_part_that_was_being_added_its_name_and_place(cx: &mut gpui::TestAppContext) {
        let dir = folder("undo-adding");
        for (n, t) in &SAMPLE_PARTS[..2] {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let file = dir.join("two.assy");
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_new(cx));
        s.update(cx, |s, cx| s.asm_add(&dir.join("base.part"), cx));
        cx.run_until_parked();
        let names = |a: &Assembling| a.doc.parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        // The second press comes while the first part is still being added.
        s.update(cx, |s, cx| {
            s.asm_again(0, cx);
            s.asm_again(0, cx);
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert_eq!(names(a), ["Base", "Base 2", "Base 3"]));
        s.update(cx, |s, cx| {
            s.asm_undo(true, cx);
            s.asm_save_to(&file, cx);
        });
        assert!(!file.exists(), "it is being added again");
        cx.run_until_parked();
        of(&s, cx, |a| assert!(names(a) == ["Base", "Base 2"] && a.doc.parts[1].at[0] > 80., "{:?}", a.doc.parts));
        // Undone while it is being added, and then done again.
        s.update(cx, |s, cx| {
            s.asm_add(&dir.join("block.part"), cx);
            s.asm_undo(true, cx);
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert_eq!(names(a), ["Base", "Base 2"]));
        s.update(cx, |s, cx| s.asm_undo(false, cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(names(a) == ["Base", "Base 2", "Block"] && a.doc.parts[2].at[0] > a.doc.parts[1].at[0], "{:?}", a.doc.parts));
        s.update(cx, |s, cx| s.asm_save_to(&file, cx));
        cx.run_until_parked();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("name = \"Block\"") && !text.contains("New part") && of(&s, cx, |a| !a.dirty), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A change whose working out was stopped: what was found before it is not told of it, and a check works it out first.
    #[gpui::test]
    fn what_was_stopped_has_no_verdict_and_no_clash_result(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_sample(cx));
        cx.run_until_parked();
        let waits = |s: &Statics| s.asm_waits(s.assembly.as_ref().unwrap());
        assert!(!s.read_with(cx, |s, _| waits(s)));
        s.update(cx, |s, cx| {
            s.asm_select(None, Some(6), cx);
            s.asm_typed("by", "-3 mm", cx);
            s.fitting = None;
        });
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| waits(s)));
        s.update(cx, |s, cx| s.asm_clash(cx));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.starts_with("Not checked: the assembly is still being worked out"))));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.is_none() && a.stand.whole(), "{:?}", a.clash));
        assert!(!s.read_with(cx, |s, _| waits(s)));
    }

    /// A clash check that runs while a part is saved again, or another assembly is opened, shows nothing: its Pass would be
    /// of the parts before.
    #[gpui::test]
    fn a_clash_check_of_the_parts_before_is_dropped(cx: &mut gpui::TestAppContext) {
        let dir = folder("crossing");
        for (n, t) in &SAMPLE_PARTS[..2] {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_new(cx));
        for f in ["base.part", "block.part"] {
            s.update(cx, |s, cx| s.asm_add(&dir.join(f), cx));
            cx.run_until_parked();
        }
        let file = dir.join("two.assy");
        s.update(cx, |s, cx| s.asm_save_to(&file, cx));
        cx.run_until_parked();
        let found = |a: &Assembling, say: Say| a.clash.as_ref().is_some_and(|c| c.as_ref().is_ok_and(|l| l.iter().any(|x| x.0 == Some(say))));
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(found(a, Say::Pass) && !found(a, Say::Fail), "{:?}", a.clash));
        // The base gets so long that it reaches into the block beside it. No part is moved by that, so the assembly says the same.
        s.update(cx, |s, cx| {
            s.asm_clash(cx);
            std::fs::write(dir.join("base.part"), SAMPLE_PARTS[0].1.replace("long = \"80 mm\"", "long = \"300 mm\"")).unwrap();
            s.asm_files(true, cx);
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.is_none(), "the answer is of the base before: {:?}", a.clash));
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(found(a, Say::Fail), "{:?}", a.clash));
        // Written again just before a check, with no look of the clock in between: it is read first.
        let long = std::fs::read_to_string(dir.join("base.part")).unwrap();
        std::fs::write(dir.join("base.part"), SAMPLE_PARTS[0].1).unwrap();
        s.update(cx, |s, cx| s.asm_files(true, cx));
        cx.run_until_parked();
        std::fs::write(dir.join("base.part"), &long).unwrap();
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.is_none(), "the answer is of the base before: {:?}", a.clash));
        s.update(cx, |s, cx| s.asm_clash(cx));
        cx.run_until_parked();
        of(&s, cx, |a| assert!(found(a, Say::Fail), "{:?}", a.clash));
        // And while a check runs that ends before the next look.
        std::fs::write(dir.join("base.part"), SAMPLE_PARTS[0].1).unwrap();
        s.update(cx, |s, cx| s.asm_files(true, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            s.asm_clash(cx);
            assert!(s.crossing.is_some());
            std::fs::write(dir.join("base.part"), &long).unwrap();
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.is_none(), "the answer is of the base before: {:?}", a.clash));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| !n.1 && n.0.starts_with("No clash result"))));
        // The same text, opened again while a check runs.
        s.update(cx, |s, cx| {
            s.asm_clash(cx);
            s.asm_open(file.clone(), cx);
        });
        cx.run_until_parked();
        of(&s, cx, |a| assert!(a.clash.is_none(), "{:?}", a.clash));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn what_cannot_be_added_is_said(cx: &mut gpui::TestAppContext) {
        let dir = folder("refused");
        std::fs::write(dir.join("bad.part"), "name = \"Bad\"\n[[step]]\nname = \"A\"\ndo = \"cut\"\nby = \"5 mm\"\nshape = [{ circle = \"5 mm\" }]\n").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.asm_new(cx));
        for (f, why) in [("mesh.stl", "STEP files"), ("bad.part", "Not added. ")] {
            s.update(cx, |s, cx| s.asm_add(&dir.join(f), cx));
            cx.run_until_parked();
            assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains(why))), "{f}: {:?}", s.read_with(cx, |s, _| s.notice.clone()));
            assert!(of(&s, cx, |a| a.doc.parts.is_empty()));
        }
        s.update(cx, |s, cx| s.asm_export("step", cx));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.contains("no part in the assembly"))));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
