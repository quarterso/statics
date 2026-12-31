//! The page where a part is drawn: its steps at the left, the part in the middle, and the sizes of one step at the
//! right. Every change makes the part again, away from the window's thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{AnyElement, ClipboardItem, Context, Div, Entity, FontWeight, Role, SharedString, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::disk::Watch;
use quarter_kit::drafts::{said, unfiled};
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::inputs::{self, Look};
use quarter_kit::solid::{SolidEvent, SolidView};
use quarter_kit::{Kind, button, c, icon, icon_button, small_title};
use quarter_model::{Built, Doc, Engine, Make, Outline, Place, SCREWS, Shape, Step};
use quarter_solid::compare::{cm3, mm};
use quarter_solid::Layer;
use statics::sums::{MATERIALS, material_called};

use crate::sketch::Sketching;
use crate::state::{Behind, Next, Page, Statics, name_of, opens, shut};

pub struct Drawing {
    pub path: Option<PathBuf>,
    pub doc: Doc,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    pub dirty: bool,
    closing: bool,
    engine: Option<Engine>,
    again: bool,
    pub built: Built,
    pub view: Entity<SolidView>,
    pub at: Option<usize>,
    /// Edges and flat faces that are pressed and not used yet.
    pub edges: Vec<String>,
    pub face: Option<String>,
    boxes: Vec<(String, Entity<Input>)>,
    materials: bool,
    /// The table of sizes that is open: its name and its configurations.
    sizes: Option<(String, Vec<(String, quarter_model::doc::family::Sizes)>)>,
    /// Asks before a save writes over the file. `behind` is for what is shown and exported.
    watch: Watch,
    pub behind: Behind,
    /// The part as it was opened or saved last, as a file holds it.
    pub base: String,
    /// The sketch that is drawn right now, and the step whose sketch opens once the part is made.
    pub sketch: Option<Sketching>,
    pub sketch_of: Option<String>,
}

/// What a box is: its key, its name, its text, and the unit of a bare number.
type Row = (String, &'static str, String, &'static str);

pub const SAMPLES: [(&str, &str, &str); 7] = [
    ("Sketched plate", "A plate with a hole, sketched with constraints. Edit a dimension and the shape follows.", include_str!("../samples/sketched-plate.part")),
    ("Sketched bracket", "A base with four bolt holes and a wall with an eye, in two sketches. The wall is sketched on a side face of the base.", include_str!("../samples/sketched-bracket.part")),
    ("Motor mount", "A plate for a small motor: extruded, drilled, with filleted corners. Change one dimension and the rest follows.", include_str!("../samples/motor-mount.part")),
    ("Box for a board", "A shelled enclosure with rounded corners, a cutout for a plug, and screw bosses.", include_str!("../samples/board-box.part")),
    ("Belt wheel", "Revolved around its axis, with six openings and a tapped hole for a set screw.", include_str!("../samples/belt-wheel.part")),
    ("Bent pipe", "A pipe swept along a path with two bends, on a flange with four screws. Move a path point or change the bend radius.", include_str!("../samples/bent-pipe.part")),
    ("Round to square", "A duct lofted from a square to a circle, with a wall of 2 mm. Change the height, the wall or either outline.", include_str!("../samples/round-to-square.part")),
];

pub const HINT: &str = "Click an edge to fillet or chamfer it, or a face to sketch on it.";

fn rows(m: &Make) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    let mut add = |k: &str, n: &'static str, v: &str, u: &'static str| out.push((k.into(), n, v.into(), u));
    let shape_rows = |add: &mut dyn FnMut(&str, &'static str, &str, &'static str), shapes: &[Shape]| {
        for (i, s) in shapes.iter().enumerate().filter(|s| !matches!(s.1.kind, Outline::Sketch(_))) {
            let k = |x: &str| format!("shape.{i}.{x}");
            match &s.kind {
                Outline::Rect { size, corner } => {
                    add(&k("a"), "Width, x", &size[0], "mm");
                    add(&k("b"), "Height, y", &size[1], "mm");
                    add(&k("corner"), "Corner radius", corner, "mm");
                }
                Outline::Circle(d) => add(&k("a"), "Diameter", d, "mm"),
                Outline::Slot(p) => {
                    add(&k("a"), "Length", &p[0], "mm");
                    add(&k("b"), "Width", &p[1], "mm");
                }
                Outline::Polygon(p) => {
                    add(&k("a"), "Sides", &p[0], "");
                    add(&k("b"), "Width across flats", &p[1], "mm");
                }
                Outline::Points { at, corner } => {
                    for (j, p) in at.iter().enumerate() {
                        add(&k(&format!("p.{j}.0")), "x", &p[0], "mm");
                        add(&k(&format!("p.{j}.1")), "y", &p[1], "mm");
                    }
                    add(&k("corner"), "Corner radius", corner, "mm");
                }
                Outline::Sketch(_) => {}
            }
            add(&k("x"), "Position, x", &s.at[0], "mm");
            add(&k("y"), "Position, y", &s.at[1], "mm");
            if !matches!(s.kind, Outline::Circle(_)) {
                add(&k("turn"), "Rotation", &s.turn, "°");
            }
        }
    };
    match m {
        Make::Pull { place, shapes, by, through, draft, cut, .. } => {
            if !through {
                add("by", if *cut { "Depth" } else { "Height" }, by, "mm");
            }
            add("lift", "Offset from face", &place.lift, "mm");
            add("draft", "Draft angle", draft, "°");
            shape_rows(&mut add, shapes);
        }
        Make::Turn { place, shapes, angle, .. } => {
            add("angle", "Angle, empty for 360°", angle, "°");
            add("lift", "Offset from face", &place.lift, "mm");
            shape_rows(&mut add, shapes);
        }
        Make::Sweep { place, shapes, path, bend, .. } => {
            for (i, p) in path.iter().enumerate() {
                for (k, n) in ["x", "y", "Away from the plane"].into_iter().enumerate() {
                    add(&format!("path.{i}.{k}"), n, &p[k], "mm");
                }
            }
            add("bend", "Bend radius", bend, "mm");
            add("lift", "Offset from face", &place.lift, "mm");
            shape_rows(&mut add, shapes);
        }
        Make::Loft { place, shapes, by, .. } => {
            add("by", "Distance between the shapes", by, "mm");
            add("lift", "Offset from face", &place.lift, "mm");
            shape_rows(&mut add, shapes);
        }
        Make::Hole { at, size, depth, .. } => {
            if !SCREWS.iter().any(|s| s.0.eq_ignore_ascii_case(size)) {
                add("size", "Diameter", size, "mm");
            }
            add("depth", "Depth, empty for through all", if depth == "through" { "" } else { depth }, "mm");
            for (i, p) in at.iter().enumerate() {
                add(&format!("at.{i}.0"), "x", &p[0], "mm");
                add(&format!("at.{i}.1"), "y", &p[1], "mm");
            }
        }
        Make::Round { by, .. } => add("by", "Radius", by, "mm"),
        Make::Bevel { by, .. } => add("by", "Width", by, "mm"),
        Make::Hollow { wall, .. } => add("wall", "Wall thickness", wall, "mm"),
        Make::Repeat { along, around, count, angle, .. } => {
            add("count", "Number, including the first", count, "");
            if around.is_empty() {
                for (k, n) in ["Spacing, x", "Spacing, y", "Spacing, z"].into_iter().enumerate() {
                    add(&format!("along.{k}"), n, &along[k], "mm");
                }
            } else {
                add("angle", "Total angle, empty for 360°", angle, "°");
            }
        }
        Make::Mirror { .. } => {}
    }
    out
}

/// Puts a text where its key says.
fn set(m: &mut Make, key: &str, v: &str) {
    let parts: Vec<&str> = key.split('.').collect();
    let n = |i: usize| parts.get(i).and_then(|p| p.parse::<usize>().ok()).unwrap_or(0);
    let v = v.to_string();
    if parts[0] == "shape" {
        let (Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. }) = m else { return };
        let Some(s) = shapes.get_mut(n(1)) else { return };
        match (parts[2], &mut s.kind) {
            ("x", _) => s.at[0] = v,
            ("y", _) => s.at[1] = v,
            ("turn", _) => s.turn = v,
            ("corner", Outline::Rect { corner, .. } | Outline::Points { corner, .. }) => *corner = v,
            ("a", Outline::Circle(d)) => *d = v,
            (k, Outline::Rect { size: p, .. } | Outline::Slot(p) | Outline::Polygon(p)) => p[(k == "b") as usize] = v,
            ("p", Outline::Points { at, .. }) => if let Some(p) = at.get_mut(n(3)) { p[n(4).min(1)] = v },
            _ => {}
        }
        return;
    }
    match (parts[0], m) {
        ("path", Make::Sweep { path, .. }) => if let Some(p) = path.get_mut(n(1)) { p[n(2).min(2)] = v },
        ("bend", Make::Sweep { bend, .. }) => *bend = v,
        ("by", Make::Pull { by, .. } | Make::Loft { by, .. } | Make::Round { by, .. } | Make::Bevel { by, .. }) => *by = v,
        ("lift", Make::Pull { place, .. } | Make::Turn { place, .. } | Make::Sweep { place, .. } | Make::Loft { place, .. }) => place.lift = v,
        ("draft", Make::Pull { draft, .. }) => *draft = v,
        ("angle", Make::Turn { angle, .. } | Make::Repeat { angle, .. }) => *angle = v,
        ("size", Make::Hole { size, .. }) => *size = v,
        ("depth", Make::Hole { depth, .. }) => *depth = v,
        ("at", Make::Hole { at, .. }) => if let Some(p) = at.get_mut(n(1)) { p[n(2).min(1)] = v },
        ("wall", Make::Hollow { wall, .. }) => *wall = v,
        ("count", Make::Repeat { count, .. }) => *count = v,
        ("along", Make::Repeat { along, .. }) => along[n(1).min(2)] = v,
        _ => {}
    }
}

/// Whether the part file at this place holds something that a save of it would not keep.
fn remarks_in(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|t| statics::sketch::loses(&t))
}

fn glyph(m: &Make) -> &'static str {
    match m {
        Make::Pull { cut: false, .. } => "box",
        Make::Pull { .. } => "slice",
        Make::Turn { .. } => "rotate-3d",
        Make::Sweep { .. } => "wire",
        Make::Loft { .. } => "layers",
        Make::Hole { .. } => "circle-dot",
        Make::Round { .. } => "round-edge",
        Make::Bevel { .. } => "bevel-edge",
        Make::Hollow { .. } => "square",
        Make::Repeat { .. } => "grid-3x3",
        Make::Mirror { .. } => "columns-2",
    }
}

impl Statics {
    pub fn draw_open(&mut self, doc: Doc, path: Option<PathBuf>, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let view = cx.new(|_| {
            let mut v = SolidView::new(theme, vec![]);
            v.wires = Some(Arc::default());
            v.hint = HINT.into();
            v
        });
        cx.subscribe(&view, |s, _, e: &SolidEvent, cx| {
            if let SolidEvent::Pressed { face, wire, spot, .. } = e {
                s.draw_pressed(*face, *wire, *spot, cx);
            }
            if let SolidEvent::Pen(p) = e {
                s.sketch_pen(*p, cx);
            }
        })
        .detach();
        // A drawing of the part before goes with it. The same file, read again after a change on disk, keeps its drawing.
        if self.paper.as_ref().is_some_and(|p| p.of_drawn()) && (path.is_none() || self.drawing.as_ref().and_then(|d| d.path.as_ref()) != path.as_ref()) {
            (self.paper, self.papering) = (None, None);
        }
        let at = None;
        let mut watch = path.as_deref().map(Watch::of).unwrap_or_default();
        // What was drawn here last time and not saved is drawn again, one step after the file as it is.
        let (mut doc, mut undo, mut back, mut unread) = (doc, vec![], None, None);
        let base = doc.write();
        if let Some(p) = &path
            && let Some(found) = self.drafts.find(p, &base)
        {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match Doc::read(&found.text) {
                Ok(drawn) => {
                    undo.push(std::mem::replace(&mut doc, drawn));
                    if found.moved_on {
                        watch.behind();
                    }
                    back = Some((name, found.moved_on));
                }
                Err(_) => unread = Some(self.draft_unread(p, &name)),
            }
        }
        let behind = Behind::of(path.iter());
        self.drawing = Some(Drawing { watch, behind, base, path, doc, undo, redo: vec![], dirty: back.is_some(), closing: false, engine: Some(Engine::default()), again: false, built: Built::default(), view, at, edges: vec![], face: None, boxes: vec![], materials: false, sizes: None, sketch: None, sketch_of: None });
        (self.page, self.notice) = (Page::Draw, None);
        // A file that somebody wrote by hand is written anew by a save. That is said now, while nothing is lost.
        if self.drawing.as_ref().and_then(|d| d.path.as_deref()).is_some_and(remarks_in) {
            self.say("This file has remarks or a layout of its own. A save writes it in the layout of Statics, without them.", false, cx);
        }
        if let Some((name, moved_on)) = back {
            let (told, good) = said(&name, moved_on);
            self.say(told, good, cx);
        }
        if let Some(told) = unread {
            self.say(told, false, cx);
        }
        self.draw_boxes(cx);
        self.draw_make(cx);
    }

    pub fn draw_new(&mut self, cx: &mut Context<Self>) {
        self.draw_open(Doc { rules: quarter_model::doc::RULES_NOW, name: "New part".into(), material: "Aluminum 6061-T6".into(), ..Doc::default() }, None, cx);
    }

    /// Shows the file as it is now, when somebody else changed it and nothing here would be lost.
    pub fn draw_wake(&mut self, cx: &mut Context<Self>) {
        self.draw_files(true, cx);
    }

    /// Looks at the file of the part. When it changed, the page says so at once, and the part is read again as soon as nobody is
    /// writing the file and nothing drawn here would be lost. `now` does not wait for a second look. True when the part was read
    /// again just now and is another one.
    pub fn draw_files(&mut self, now: bool, cx: &mut Context<Self>) -> bool {
        // The sheet of the Drawing page may be of this part.
        let front = self.page == Page::Draw || self.page == Page::Paper && self.paper.as_ref().is_some_and(|p| p.of_drawn());
        let Some(d) = &mut self.drawing else { return false };
        let Some(p) = d.path.clone() else { return false };
        match d.behind.look(now) {
            Next::Same if d.dirty || !(d.behind.retry && opens(&p)) => return false,
            Next::Wait => {
                cx.notify();
                return false;
            }
            _ => {}
        }
        let name = name_of(&p);
        let words = d.behind.held.clone().unwrap_or_default();
        if d.dirty {
            let told = format!("{words} The part here has changes that are not saved, and they stay. Save asks before it writes over the file.");
            // Read after all when the person lets those changes go.
            (d.behind.retry, d.behind.held) = (true, Some(told.clone()));
            if front {
                self.say(told, false, cx);
            }
            cx.notify();
            return false;
        }
        // Looked at before it is read: a change in between is then seen as one.
        let (watch, behind) = (Watch::of(&p), Behind::of([&p]));
        let doc = match std::fs::read_to_string(&p).map_err(|e| (shut(&e), e.to_string())).and_then(|t| Doc::read(&t).map_err(|e| (false, e))) {
            Ok(doc) => doc,
            // What is on screen may be all that is left of the part, so it stays.
            Err((retry, why)) => {
                let told = format!("{name} changed on disk and cannot be read now: {}. The part here is the one that was read before.", why.trim_end_matches('.'));
                (d.behind.retry, d.behind.held) = (retry, Some(told.clone()));
                if front {
                    self.say(told, false, cx);
                }
                cx.notify();
                return false;
            }
        };
        // Written again with the same steps: nothing on the page changes, and Undo stays.
        if doc == d.doc {
            (d.watch, d.behind) = (watch, behind);
            cx.notify();
            return false;
        }
        let sketch = d.sketch.as_ref().map(|k| k.step.clone());
        let (page, said) = (self.page, self.notice.take());
        self.draw_open(doc, Some(p), cx);
        if let Some(d) = &mut self.drawing {
            (d.watch, d.behind) = (watch, behind);
            // Who was drawing goes on drawing, also when an agent changed the same sketch meanwhile.
            d.sketch_of = sketch;
        }
        self.page = page;
        if front {
            let more = self.notice.take().map_or_else(String::new, |n| format!(" {}", n.0));
            self.say(format!("{name} changed on disk and was read again.{more}"), more.is_empty(), cx);
        } else {
            self.notice = said;
        }
        true
    }

    /// The last look before the part is exported, as it is or as a drawing: why nothing is written now. `seen` is the part that the
    /// person saw when they asked for it, which may have been read again while a dialog was open. A part with changes, or one whose
    /// file cannot be read any more, is written at the second press: the person knows by then.
    pub fn draw_moved(&mut self, seen: Option<&Doc>, cx: &mut Context<Self>) -> Option<String> {
        let seen = match seen { Some(d) => d.clone(), None => self.drawing.as_ref()?.doc.clone() };
        self.draw_files(true, cx);
        let d = self.drawing.as_mut()?;
        if let Some(w) = d.behind.refuses(true) {
            return Some(format!("Not saved. {w} Export again to use the part as it is here."));
        }
        let name = d.path.as_deref().map_or_else(|| d.doc.name.clone(), name_of);
        match d.doc == seen {
            true => None,
            false if d.dirty => Some(format!("Not saved: {name} was changed here meanwhile. Look at it, then save again.")),
            false => Some(format!("Not saved: {name} changed on disk since it was shown. It was read again. Look at it now, then save again.")),
        }
    }

    /// A part with changes asks first, in the kit's question: Save, Don't save, Cancel. `then` runs when it may go. Save
    /// keeps the part and the person presses again; Don't save lets the changes go and `then` runs at once.
    pub fn leave(&mut self, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        let Some(what) = self.part_unsaved() else { return then(self, cx) };
        let me = cx.entity().downgrade();
        // Later: a press comes from the window itself, which cannot be asked while it is busy with that press.
        cx.defer(move |cx| {
            let Some(h) = cx.active_window().or_else(|| cx.windows().first().copied()) else { return };
            _ = h.update(cx, move |_, w, _| {
                quarter_kit::ask::unsaved(w, what, move |answer, _, cx| {
                    _ = me.update(cx, |s, cx| match answer {
                        0 if s.drawing.as_ref().is_some_and(|d| d.dirty) => s.draw_save("part", cx),
                        0 => s.paper_ask_save(cx),
                        1 => {
                            if s.paper.as_ref().is_some_and(|p| p.of_drawn()) {
                                s.paper_drop();
                            }
                            if let Some(d) = &mut s.drawing {
                                d.dirty = false;
                                s.drafts.done(&d.path.clone().unwrap_or_else(|| unfiled("part")));
                            }
                            then(s, cx)
                        }
                        _ => {}
                    });
                });
            });
        });
    }

    /// Makes the part again. While it works on one, a newer wish waits, and only the last one counts.
    pub fn draw_make(&mut self, cx: &mut Context<Self>) {
        self.sketch_again(cx);
        self.paper_old();
        let Some(d) = &mut self.drawing else { return };
        let Some(engine) = d.engine.take() else {
            d.again = true;
            return;
        };
        let doc = d.so_far();
        let view = d.view.entity_id();
        let work = cx.background_executor().spawn(async move { engine.build(doc, false) });
        cx.spawn(async move |this, cx| {
            let (engine, built) = work.await;
            this.update(cx, |s, cx| {
                let Some(d) = s.drawing.as_mut().filter(|d| d.view.entity_id() == view) else { return };
                let first = d.built.look.model.faces.is_empty() && d.sketch.is_none();
                (d.engine, d.built) = (Some(engine), built);
                let wires = Arc::new(d.built.wires.iter().filter(|w| !w.seam).map(|w| w.points.clone()).collect::<Vec<_>>());
                let layers = if d.built.look.model.faces.is_empty() { vec![] } else { vec![Layer::of(d.built.look.clone())] };
                d.view.update(cx, |v, cx| {
                    v.wires = Some(wires);
                    v.show(layers, cx);
                    if first {
                        v.look_from(-35., 28., cx);
                    }
                });
                if std::mem::take(&mut d.again) {
                    s.draw_make(cx);
                } else if let Some(i) = d.sketch_of.take().and_then(|n| crate::sketch::step_called(&d.doc, &n)) {
                    s.sketch_open(i, cx);
                }
                s.draw_light(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Lights what is picked, and the drawing of the step at hand.
    pub fn draw_light(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        let seen: Vec<&quarter_model::Wire> = d.built.wires.iter().filter(|w| !w.seam).collect();
        let lit = seen.iter().enumerate().filter(|(_, w)| d.edges.contains(&w.name)).map(|(i, _)| i).collect();
        let step = d.at.and_then(|i| d.doc.steps.get(i)).filter(|_| d.sketch.is_none());
        let sketch = step.map(|s| d.built.sketch(s)).unwrap_or_default();
        // The faces of the step at hand, or the one that is pressed.
        let mine = step.map(|s| format!("{}.", s.name));
        let faces: Vec<u32> = d.built.face_of.iter().enumerate().filter(|(_, f)| {
            let n = &d.built.faces[**f as usize];
            match (&d.face, &mine) { (Some(p), _) => n == p, (None, Some(m)) if d.doc.steps.len() > 1 && d.edges.is_empty() => n.starts_with(m.as_str()), _ => false }
        }).map(|(i, _)| i as u32).collect();
        d.view.update(cx, |v, cx| {
            (v.lit_wires, v.sketch) = (lit, sketch);
            v.mark(faces, cx);
        });
    }

    pub fn draw_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Drawing)) {
        let Some(d) = &mut self.drawing else { return };
        let was = d.doc.clone();
        f(d);
        // Such as Move down on the last step, or the choice that is chosen already: nothing to save, nothing to undo.
        if d.doc == was {
            self.sketch_again(cx);
            return cx.notify();
        }
        d.undo.push(was);
        if d.undo.len() > 200 {
            d.undo.remove(0);
        }
        (d.dirty, d.closing) = (true, false);
        d.redo.clear();
        self.draw_make(cx);
        cx.notify();
    }

    /// Opens a table with a row of sizes for each configuration of the part.
    fn draw_ask_sizes(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open table of sizes".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await
                && let Some(f) = p.into_iter().next()
            {
                this.update(cx, |s, cx| s.draw_sizes(&f, cx)).ok();
            }
        })
        .detach();
    }

    pub fn draw_sizes(&mut self, f: &Path, cx: &mut Context<Self>) {
        let read = quarter_kit::disk::read_whole(f, 1 << 20).and_then(|b| String::from_utf8(b).map_err(|_| "it is not saved as UTF-8 text".to_string())).and_then(|t| quarter_model::doc::family::table(&t));
        let Some(d) = &mut self.drawing else { return };
        // Each row has to fit this part, also the ones that nobody has chosen yet.
        let read = read.and_then(|all| {
            for (n, sizes) in &all {
                quarter_model::doc::family::with(&d.doc, sizes).map_err(|e| format!("{n}: {e}"))?;
            }
            Ok(all)
        });
        match read {
            Ok(all) => {
                let told = format!("{} configurations. Choose one under Values.", all.len());
                d.sizes = Some((name_of(f), all));
                self.say(told, true, cx);
            }
            Err(e) => self.say(format!("{} was not opened. {}", name_of(f), e.trim_end_matches('.').to_string() + "."), false, cx),
        }
    }

    /// The sizes of a configuration go into the values of the part, as one step back.
    fn draw_configure(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some((name, sizes)) = self.drawing.as_ref().and_then(|d| d.sizes.as_ref()).and_then(|s| s.1.get(i)).cloned() else { return };
        let Some(made) = self.drawing.as_ref().map(|d| quarter_model::doc::family::with(&d.doc, &sizes)) else { return };
        match made {
            Ok(doc) => {
                self.draw_change(cx, |d| d.doc = doc);
                self.draw_boxes(cx);
            }
            Err(e) => self.say(format!("{name} does not fit this part any more. {e}"), false, cx),
        }
    }

    /// A table with the sizes as they are now as its first configuration, to be filled in with a spreadsheet or a text editor.
    fn draw_new_sizes(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        if d.doc.values.is_empty() {
            return self.say("A configuration changes named values, and this part has none. Add one under Values and use its name in a dimension.", false, cx);
        }
        if let Some(v) = d.doc.values.iter().find(|v| v.0.contains([',', ';', '"']) || v.1.contains([',', ';', '"']) || v.1.trim().is_empty()) {
            return self.say(format!("Not saved: the value {} is empty, or has a comma, a semicolon or a quote, which a table cannot hold.", v.0), false, cx);
        }
        let row = |first: &str, of: fn(&(String, String)) -> &String| std::iter::once(first.to_string()).chain(d.doc.values.iter().map(|v| of(v).trim().to_string())).collect::<Vec<_>>().join(",");
        let text = format!("{}\n{}\nend of the sizes\n", row("configuration", |v| &v.0), row("as drawn", |v| &v.1));
        let name = format!("{} sizes.csv", d.doc.name.replace(['/', '\\', ':'], "-"));
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(d.path.as_deref().and_then(Path::parent)), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, "csv");
                quarter_kit::save::used(&f);
                let wrote = statics::shop::replace(&f, text.as_bytes());
                this.update(cx, |s, cx| match wrote {
                    Ok(()) => {
                        s.draw_sizes(&f, cx);
                        let told = format!("Saved {}. Add a row for each configuration above its last line, then open it again.", f.display());
                        quarter_kit::report::saved_as(&told, &f);
                        s.say(told, true, cx);
                    }
                    Err(e) => s.say(format!("Not saved: {}: {e}.", name_of(&f)), false, cx),
                }).ok();
            }
        })
        .detach();
    }

    pub fn draw_undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(d) = &mut self.drawing else { return };
        let Some(doc) = (if back { d.undo.pop() } else { d.redo.pop() }) else {
            return self.say(if back { "Nothing to undo on this part." } else { "Nothing to redo on this part." }, true, cx);
        };
        let now = std::mem::replace(&mut d.doc, doc);
        if back { d.redo.push(now) } else { d.undo.push(now) }
        d.at = d.at.filter(|i| *i < d.doc.steps.len());
        d.dirty = true;
        self.draw_boxes(cx);
        self.draw_make(cx);
        cx.notify();
    }

    /// The boxes of the step at hand and of the values.
    pub fn draw_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        let mut want: Vec<(String, String)> = d.at.and_then(|i| d.doc.steps.get(i)).map(|s| {
            std::iter::once(("name".to_string(), s.name.clone())).chain(rows(&s.make).into_iter().map(|r| (r.0, r.2))).collect()
        }).unwrap_or_default();
        for (i, (n, v)) in d.doc.values.iter().enumerate() {
            want.push((format!("value.{i}.name"), n.clone()));
            want.push((format!("value.{i}.text"), v.clone()));
        }
        if d.at.is_none() {
            want.push(("part".into(), d.doc.name.clone()));
        }
        let t = self.theme.clone();
        let boxes = want.into_iter().map(|(k, v)| {
            let input = cx.new(|cx| {
                let mut i = Input::new(if k.ends_with("corner") || k == "draft" || k == "lift" || k.ends_with("turn") || k.ends_with(".x") || k.ends_with(".y") { "0" } else { "" }, t.clone(), cx);
                i.set(&v, cx);
                i
            });
            let key = k.clone();
            cx.subscribe(&input, move |s: &mut Self, i, e, cx| if matches!(e, InputEvent::Changed) { let v = i.read(cx).text().trim().to_string(); s.draw_typed(&key, &v, cx) }).detach();
            (k, input)
        }).collect();
        if let Some(d) = &mut self.drawing {
            d.boxes = boxes;
        }
    }

    fn draw_typed(&mut self, key: &str, v: &str, cx: &mut Context<Self>) {
        let (key, v) = (key.to_string(), v.to_string());
        let Some(d) = &self.drawing else { return };
        // A name that another step has, or none at all, waits until it is whole.
        let taken = |n: &str| n.is_empty() || n.contains(" & ") || d.doc.steps.iter().enumerate().any(|(i, s)| s.name == n && Some(i) != d.at);
        if key == "name" && taken(&v) {
            return cx.notify();
        }
        self.draw_change(cx, |d| {
            if key == "part" {
                d.doc.name = v;
            } else if let Some(k) = key.strip_prefix("value.") {
                let (i, what) = k.split_once('.').unwrap_or((k, ""));
                if let Some(x) = i.parse::<usize>().ok().and_then(|i| d.doc.values.get_mut(i)) {
                    if what == "name" { x.0 = v.replace([' ', '-'], "_") } else { x.1 = v }
                }
            } else if let Some(i) = d.at {
                if key == "name" {
                    rename(&mut d.doc, i, &v);
                } else if let Some(s) = d.doc.steps.get_mut(i) {
                    set(&mut s.make, &key, &v);
                }
            }
        });
    }

    fn draw_pick(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        self.sketch_close(cx);
        if let Some(d) = &mut self.drawing {
            (d.at, d.face, d.materials) = (at, None, false);
            d.edges.clear();
        }
        self.draw_boxes(cx);
        self.draw_light(cx);
        cx.notify();
    }

    fn draw_pressed(&mut self, face: Option<u32>, wire: Option<usize>, spot: [f32; 3], cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        let edge = wire.and_then(|w| d.built.wires.iter().filter(|w| !w.seam).nth(w)).map(|w| w.name.clone());
        let face = face.and_then(|f| d.built.faces.get(*d.built.face_of.get(f as usize)? as usize)).cloned();
        let step = d.at.and_then(|i| d.doc.steps.get(i)).map(|s| s.make.clone());
        match (edge, face, step) {
            // A step that wants edges or faces takes what is pressed.
            (Some(e), _, Some(Make::Round { edges, .. } | Make::Bevel { edges, .. })) => {
                if !edges.contains(&e) {
                    self.draw_change(cx, |d| if let Some(Make::Round { edges, .. } | Make::Bevel { edges, .. }) = d.at.and_then(|i| d.doc.steps.get_mut(i)).map(|s| &mut s.make) { edges.push(e) });
                }
            }
            (None, Some(f), Some(Make::Hollow { open, .. })) => {
                if !open.contains(&f) {
                    self.draw_change(cx, |d| if let Some(Make::Hollow { open, .. }) = d.at.and_then(|i| d.doc.steps.get_mut(i)).map(|s| &mut s.make) { open.push(f) });
                }
            }
            (None, Some(f), Some(Make::Hole { on, at, .. })) if d.built.planes.contains_key(&f) && (on == f || at.is_empty()) => {
                let p = d.built.planes[&f].of(spot.map(f64::from));
                let whole = |v: f64| format!("{} mm", quarter_units::number(v.round() + 0.));
                let p = [whole(p[0]), whole(p[1])];
                self.draw_change(cx, |d| if let Some(Make::Hole { on, at, .. }) = d.at.and_then(|i| d.doc.steps.get_mut(i)).map(|s| &mut s.make) { *on = f; at.push(p) });
                self.draw_boxes(cx);
            }
            (Some(e), ..) => {
                if let Some(d) = &mut self.drawing {
                    d.face = None;
                    match d.edges.iter().position(|x| *x == e) { Some(i) => _ = d.edges.remove(i), None => d.edges.push(e) }
                }
            }
            (None, f, _) => if let Some(d) = &mut self.drawing {
                d.edges.clear();
                d.face = f;
            },
        }
        self.draw_light(cx);
        cx.notify();
    }

    /// Adds a step that uses what is pressed.
    fn draw_add(&mut self, word: &'static str, cx: &mut Context<Self>) {
        let Some(d) = &self.drawing else { return };
        let flat = d.face.clone().filter(|f| d.built.planes.contains_key(f));
        let place = Place { on: flat.clone().unwrap_or_else(|| "ground".into()), lift: String::new() };
        let solid = d.built.volume.is_some();
        let circle = |w: &str| vec![Shape { kind: Outline::Circle(w.into()), ..Shape::default() }];
        let make = match word {
            "Sketch" => crate::sketch::fresh(place.on),
            "Extrude" => Make::Pull { place, shapes: if solid { circle("10 mm") } else { vec![Shape { kind: Outline::Rect { size: ["40 mm".into(), "30 mm".into()], corner: String::new() }, ..Shape::default() }] }, by: "5 mm".into(), through: false, both: false, draft: String::new(), cut: false },
            "Cut" => Make::Pull { place, shapes: circle("6 mm"), by: "3 mm".into(), through: true, both: false, draft: String::new(), cut: true },
            "Holes" => Make::Hole { on: flat.unwrap_or_default(), at: vec![], size: "M3".into(), fit: "normal".into(), depth: "through".into(), head: String::new() },
            "Fillet" => Make::Round { edges: d.edges.clone(), by: "1 mm".into() },
            "Chamfer" => Make::Bevel { edges: d.edges.clone(), by: "0.5 mm".into() },
            "Shell" => Make::Hollow { open: d.face.clone().into_iter().collect(), wall: "2 mm".into() },
            "Revolve" => Make::Turn { place: Place { on: if place.on == "ground" { "front".into() } else { place.on }, lift: String::new() }, shapes: vec![Shape { kind: Outline::Points { at: [["0", "0"], ["10 mm", "0"], ["10 mm", "5 mm"], ["4 mm", "5 mm"], ["4 mm", "20 mm"], ["0", "20 mm"]].map(|p| p.map(String::from)).to_vec(), corner: String::new() }, ..Shape::default() }], around: "y".into(), angle: String::new(), cut: false },
            "Sweep" => Make::Sweep { place, shapes: circle("10 mm"), path: [["0", "0", "40 mm"], ["40 mm", "0", "40 mm"]].map(|p| p.map(String::from)).to_vec(), bend: "15 mm".into(), cut: false },
            "Loft" => Make::Loft { place, shapes: vec![fresh("Rectangle"), fresh("Circle")], by: "20 mm".into(), cut: false },
            "Pattern" => {
                let last = d.at.and_then(|i| d.doc.steps.get(i)).or(d.doc.steps.iter().rev().find(|s| matches!(s.make, Make::Pull { .. } | Make::Hole { .. } | Make::Turn { .. } | Make::Sweep { .. } | Make::Loft { .. }))).filter(|s| matches!(s.make, Make::Pull { .. } | Make::Hole { .. } | Make::Turn { .. } | Make::Sweep { .. } | Make::Loft { .. })).map(|s| s.name.clone());
                Make::Repeat { steps: last.into_iter().collect(), along: ["10 mm".into(), String::new(), String::new()], around: String::new(), count: "3".into(), angle: String::new() }
            }
            _ => Make::Mirror { across: "x".into() },
        };
        let sketch = make.sketch().is_some();
        let mut name = make.word().to_string();
        let mut n = 2;
        while d.doc.steps.iter().any(|s| s.name == name) {
            name = format!("{} {n}", make.word());
            n += 1;
        }
        self.draw_change(cx, |d| {
            d.doc.steps.push(Step { name, off: false, make });
            (d.at, d.face) = (Some(d.doc.steps.len() - 1), None);
            d.edges.clear();
        });
        self.draw_boxes(cx);
        self.draw_light(cx);
        if let Some(i) = self.drawing.as_ref().and_then(|d| d.at).filter(|_| sketch) {
            self.sketch_open(i, cx);
        }
    }

    fn draw_with(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Make)) {
        self.draw_change(cx, |d| if let Some(s) = d.at.and_then(|i| d.doc.steps.get_mut(i)) { f(&mut s.make) });
        self.draw_boxes(cx);
        self.draw_light(cx);
    }

    pub fn draw_save(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        // A place that cannot be written, such as a read-only folder: another one is asked for.
        let place = self.drawing.as_ref().and_then(|d| d.path.clone()).filter(|_| kind == "part");
        if let Some(p) = &place
            && self.draw_to(p, kind, cx)
        {
            return;
        }
        if kind != "part" && let Some(no) = self.draw_moved(None, cx) {
            return self.say(no, false, cx);
        }
        let Some(d) = &self.drawing else { return };
        // The export makes the whole part again. What is on screen shows that there is nothing to export only when it is the
        // whole part too: not while the engine builds, and not while a sketch hides the steps after it.
        if kind != "part" && d.engine.is_some() && d.sketch.is_none() && d.built.look.model.faces.is_empty() {
            return self.say("Nothing to export: the part has no solid yet.", false, cx);
        }
        let dir = quarter_kit::save::dir(d.path.as_ref().and_then(|p| p.parent()));
        let name = d.doc.name.trim().to_lowercase().replace(|c: char| !c.is_alphanumeric(), "-");
        let name = if name.is_empty() { "part".to_string() } else { name };
        let name = place.as_deref().map_or_else(|| format!("{name}.{kind}"), name_of);
        let seen = d.doc.clone();
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                let p = quarter_kit::save::with_extension(p, kind);
                quarter_kit::save::used(&p);
                this.update(cx, |s, cx| {
                    // The file may have been written again while the dialog was open.
                    if kind != "part" && let Some(no) = s.draw_moved(Some(&seen), cx) {
                        return s.say(no, false, cx);
                    }
                    s.draw_to(&p, kind, cx);
                }).ok();
            }
        })
        .detach();
    }

    /// Leaves the weight of the part beside its file, with its balance and how hard it is to turn, for an aircraft in Pilot
    /// and for whatever moves it. Only for a part that is saved and whole. The saved part is made again for this: what is
    /// on screen may be only the steps before an open sketch, or a build behind.
    fn draw_tell(&self, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.as_ref().filter(|d| !d.dirty) else { return };
        let (Some(path), Some(m)) = (d.path.clone(), material_called(&d.doc.material)) else { return };
        let (doc, text, density) = (d.doc.clone(), d.doc.write(), m.density);
        cx.background_spawn(async move {
            let (_, built) = Engine::default().build(doc, false);
            let Some(v) = built.volume.filter(|_| built.wrong.is_empty()) else { return };
            // Saved again meanwhile: that save tells for itself.
            if std::fs::read_to_string(&path).ok() != Some(text) {
                return;
            }
            let whole = quarter_solid::measure::Whole::of(&built.look);
            let (mass, size) = (v * 1e-9 * density * 1000., built.look.sides().map(f64::from));
            let turns = whole.turns(density);
            use quarter_link::told::{CENTRE, INERTIA, MASS, SIZE, tell};
            let mut v: Vec<(&str, &[f64])> = vec![(MASS, std::slice::from_ref(&mass)), (SIZE, &size)];
            if let Some(c) = &whole.centre {
                v.push((CENTRE, c));
            }
            if let Some(t) = &turns {
                v.push((INERTIA, t));
            }
            if let Err(e) = tell(&path, "Statics", &v) {
                eprintln!("statics: the weight was not left beside the part: {e}");
            }
        })
        .detach();
    }

    /// Writes the part, or an export of it. False when the part could not be written at this place, which is said.
    pub fn draw_to(&mut self, path: &Path, kind: &'static str, cx: &mut Context<Self>) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // Nothing was changed here and somebody else wrote the file: theirs is the part of now, and no older one goes over it.
        if kind == "part" && self.drawing.as_ref().is_some_and(|d| !d.dirty && d.path.as_deref() == Some(path)) && self.draw_files(true, cx) {
            self.say(format!("Not saved: {name} changed on disk, and nothing was changed here. It was read again, so this is the part of now."), false, cx);
            return true;
        }
        let Some(d) = &mut self.drawing else { return true };
        let put = |path: &Path, b: &[u8]| statics::shop::replace(path, b).map_err(|e| e.to_string());
        if kind == "part" && !d.watch.may_write(path) {
            self.say(quarter_kit::disk::CHANGED, false, cx);
            return true;
        }
        match kind {
            // Saved by somebody who has seen it, and what its steps had to say.
            "part" => {
                // Looked at before it is written over.
                let lost = remarks_in(path);
                d.doc.rules = quarter_model::doc::RULES_NOW;
                match put(path, d.doc.write().as_bytes()) {
                    Ok(()) => {
                        let old = d.path.clone().filter(|o| o != path);
                        (d.path, d.dirty, d.closing) = (Some(path.to_path_buf()), false, false);
                        d.base = d.doc.write();
                        self.drafts.done(path);
                        if let Some(o) = &old {
                            self.drafts.done(o);
                        }
                        self.drafts.done(&unfiled("part"));
                        d.watch.set(Some(path));
                        d.behind = Behind::of([path]);
                        self.draw_tell(cx);
                        self.remember(path);
                        let stay = old.map_or("", |o| self.paper_moved(&o));
                        let more = if lost { " Its remarks and its own layout were not kept." } else { "" };
                        self.say(format!("Saved {name}.{more}{stay}"), !lost && stay.is_empty(), cx);
                        // The sheet that is open may be of this part.
                        self.check_wake(cx);
                        // Save was pressed on its drawing, which waited for this file.
                        if self.paper.as_ref().is_some_and(|p| p.of_drawn() && p.save_next) {
                            self.paper_save(cx);
                            // That has a sentence of its own. What this save left behind is said after it.
                            if lost || !stay.is_empty() {
                                self.say_more(format!("Saved {name}.{more}{stay}"), cx);
                            }
                        }
                        // The part has another name now, and an export says which one it was made from.
                        if self.page == Page::Paper && self.paper.as_ref().is_some_and(|p| p.of_drawn()) {
                            self.paper_make(cx);
                        }
                    }
                    Err(e) => {
                        self.say(format!("Not saved: {e}. Save it in another folder or under another name."), false, cx);
                        return false;
                    }
                }
            }
            // An STL or a STEP file is of the whole part, which is made for it. What is on screen may be only the steps
            // before an open sketch, or nothing yet.
            _ => {
                let (doc, path, mut files) = (d.doc.clone(), path.to_path_buf(), d.behind.files.clone());
                let work = cx.background_executor().spawn(async move {
                    let (steps, title) = (doc.steps.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), doc.name.clone());
                    let (_, b) = Engine::default().build(doc, kind == "step");
                    if !b.wrong.is_empty() {
                        let failed: Vec<&str> = b.wrong.iter().filter_map(|w| steps.get(w.0).map(String::as_str)).collect();
                        return Err(format!("{} did not work, so the file would not be the whole part. Repair or suppress {}", failed.join(" and "), if failed.len() > 1 { "them" } else { "it" }));
                    }
                    let bytes = match kind {
                        _ if b.look.model.faces.is_empty() => Err("there is no solid to export".to_string()),
                        "stl" => Ok(quarter_solid::make::stl(&b.look, &title)),
                        _ => b.step_file.map(String::into_bytes).ok_or_else(|| "the part could not be exported as STEP".to_string()),
                    }?;
                    // Making it took a while.
                    if let Look::Settled(m) = files.look_now() {
                        return Err(format!("{} That was while this was made. Look at the part now, then export again", inputs::say(&m)));
                    }
                    put(&path, &bytes)
                });
                let unit = if kind == "stl" { ", in millimeters" } else { "" };
                cx.spawn(async move |this, cx| {
                    let out = work.await;
                    this.update(cx, |s, cx| match out {
                        Ok(()) => {
                            s.notice = None;
                            // The sheet or the Inspect page may be of this very file. What is said of that stands behind the save.
                            s.check_wake(cx);
                            s.part_wake(cx);
                            let more = s.notice.take().map_or_else(String::new, |n| format!(" {}", n.0));
                            s.say(format!("Saved {name}{unit}.{more}"), more.is_empty(), cx);
                        }
                        Err(e) => {
                            s.draw_files(true, cx);
                            s.say(format!("Not saved: {e}."), false, cx);
                        }
                    }).ok();
                })
                .detach();
            }
        }
        true
    }

    // ---------- how it looks

    pub fn draw_tools(&self, exports: bool, undo: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(d) = &self.drawing else { return vec![] };
        let t = &self.theme;
        // What is not shown for want of room is in the menus File and Edit.
        let mut all = vec![];
        if undo {
            all.extend([
                icon_button(t, "draw-undo", "undo-2", format!("Undo   {}", quarter_kit::key_text("ctrl-z")), false, cx.listener(|s, _, _, cx| s.draw_undo(true, cx))).into_any_element(),
                icon_button(t, "draw-redo", "redo-2", format!("Redo   {}", quarter_kit::key_text("ctrl-y")), false, cx.listener(|s, _, _, cx| s.draw_undo(false, cx))).into_any_element(),
            ]);
        }
        if exports {
            all.extend([
                button(t, "draw-step", "STEP", Some("download"), Kind::Quiet, cx.listener(|s, _, _, cx| s.draw_save("step", cx))).into_any_element(),
                button(t, "draw-stl", "STL", Some("download"), Kind::Quiet, cx.listener(|s, _, _, cx| s.draw_save("stl", cx))).into_any_element(),
                button(t, "draw-paper", crate::view::DRAWING, Some("ruler"), Kind::Quiet, cx.listener(|s, _, _, cx| s.paper_open(None, cx))).into_any_element(),
            ]);
        }
        all.push(button(t, "draw-save", "Save", Some("save"), if d.dirty { Kind::Primary } else { Kind::Quiet }, cx.listener(|s, _, _, cx| s.draw_save("part", cx))).into_any_element());
        all
    }

    fn draw_box(&self, d: &Drawing, key: &str, wide: f32) -> Div {
        let t = &self.theme;
        div().flex_none().w(px(wide)).h(px(36.)).px_3().flex().items_center().rounded(px(10.)).bg(c(t.surface_hover)).children(d.boxes.iter().find(|b| b.0 == key).map(|b| b.1.clone()))
    }

    pub fn draw_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some(d) = &self.drawing else { return self.draw_first(cx) };
        let tool = |name: &'static str, glyph: &'static str, tip: &'static str| {
            let words = self.room > 1100.;
            quarter_kit::reach(t, div().id(name)).role(Role::Button).aria_label(tip).flex().flex_none().items_center().h(px(32.)).px(px(10.)).gap(px(6.)).rounded_full().cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).child(icon(glyph, 16., c(t.ink_2))).when(words, |x| x.child(name)).tooltip({ let theme = t.clone(); move |_, cx| quarter_kit::tip(tip, &theme, cx) }).on_click(cx.listener(move |s, _, _, cx| s.draw_add(name, cx)))
        };
        if let Some(k) = &d.sketch {
            return quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0()
                .child(self.draw_left(d, cx))
                .child(quarter_kit::dock::region(t).flex().flex_col().flex_1().min_w_0().min_h_0().child(self.sketch_tools(k, self.room, cx)).child(div().relative().flex_1().min_h_0().child(d.view.clone()).children(self.sketch_box(d, k, cx)).children(self.held_note("draw-held", d.behind.held.as_ref()))).child(self.sketch_foot(d, k)))
                .child(quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(316.)).min_h_0().child(self.sketch_side(d, k, cx)));
        }
        let bar = div().flex().flex_none().items_center().gap_1().h(px(44.)).px_3()
            .child(tool("Sketch", "pin", "Sketch on the ground or on the selected flat face, and extrude it")).child(div().w(px(16.)))
            .child(tool("Extrude", "box", "Extrude a profile into a solid")).child(tool("Cut", "slice", "Cut a profile out of the part")).child(tool("Revolve", "rotate-3d", "Revolve a profile around an axis")).child(tool("Sweep", "wire", "Sweep a profile along a path: pipes, handles, rails")).child(tool("Loft", "layers", "Loft from one outline to a second one"))
            .child(div().w(px(16.)))
            .child(tool("Holes", "circle-dot", "Drill holes for screws")).child(tool("Fillet", "round-edge", "Round edges")).child(tool("Chamfer", "bevel-edge", "Chamfer edges")).child(tool("Shell", "square", "Hollow out the part, with a wall"))
            .child(div().w(px(16.)))
            .child(tool("Pattern", "grid-3x3", "Linear or circular pattern of a step")).child(tool("Mirror", "columns-2", "Mirror the part across a plane"))
            .child(div().flex_1());
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0()
            .child(self.draw_left(d, cx))
            .child(quarter_kit::dock::region(t).flex().flex_col().flex_1().min_w_0().min_h_0().child(bar).child(div().relative().flex_1().min_h_0().child(d.view.clone()).children(self.held_note("draw-held", d.behind.held.as_ref())).when(d.engine.is_none(), |x| x.child(div().absolute().inset_0().flex().items_center().justify_center().child(div().flex().items_center().h(px(36.)).px_4().rounded_full().bg(c(quarter_kit::tokens::colour(t, "pill"))).shadow(quarter_kit::look::float_shadow(t)).text_color(c(t.ink_2)).child("Building the part")))).when(d.doc.steps.is_empty(), |x| x.child(div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap_2().child(div().text_size(px(quarter_kit::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child("Empty part")).child(div().text_color(c(t.ink_2)).child("Start with Sketch, with Extrude for a plate or a block, or with Revolve for a round part."))))))
            .child(self.draw_right(d, cx))
    }

    fn draw_first(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        quarter_kit::dock::region(t).flex().flex_1().flex_col().items_center().justify_center().gap_4()
            .child(icon("box", 34., c(t.ink_3)))
            .child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child("Draw a part"))
            .child(div().max_w(px(520.)).text_center().text_color(c(t.ink_2)).line_height(relative(1.45)).child("A part is a list of steps: extrude, cut, drill, fillet. Every dimension can be changed later, and can be a formula such as wide / 2 − 3 mm. The file is plain text, so Git shows what changed."))
            .child(button(t, "draw-new", "New part", Some("plus"), Kind::Primary, cx.listener(|s, _, _, cx| s.draw_new(cx))))
            .child(div().flex().flex_wrap().justify_center().gap_3().children(SAMPLES.iter().map(|(n, about, text)| self.tile(format!("part {n}").into(), n.to_string(), about.to_string(), "box").on_click(cx.listener(move |s, _, _, cx| if let Ok(d) = Doc::read(text) { s.draw_open(d, None, cx) })))))
    }

    fn draw_left(&self, d: &Drawing, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let wrong = |i: usize| d.built.wrong.iter().chain(&d.built.notes).any(|w| w.0 == i);
        quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(250.)).min_h_0()
            .child(
                quarter_kit::reach(t, div().id("the-part")).role(Role::Button).aria_label("The part").flex().flex_none().items_center().gap_2().m_1p5().h(px(34.)).px_2().rounded(px(10.)).cursor_pointer().when(d.at.is_none(), |x| x.bg(c(t.surface_selected))).when(d.at.is_some(), |x| x.hover(|h| h.bg(c(t.surface_hover))))
                    .child(icon("box", 16., c(t.ink_2))).child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(d.doc.name.clone()))
                    .on_click(cx.listener(|s, _, _, cx| s.draw_pick(None, cx))),
            )
            .child(div().px_3().pb_1().child(small_title(t, "Steps")))
            .child(div().id("steps").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().px_1p5().pb_2().children(d.doc.steps.iter().enumerate().map(|(i, s)| {
                let on = d.at == Some(i);
                quarter_kit::reach(t, div().id(("step", i))).role(Role::Button).aria_label(SharedString::from(s.name.clone())).aria_selected(on).flex().flex_none().items_center().gap_2().h(px(30.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |x| x.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |x| x.hover(|h| h.bg(c(t.surface_hover))))
                    .child(icon(glyph(&s.make), 16., c(if s.off { t.ink_3 } else { t.ink_2 })))
                    .child(div().flex_1().min_w_0().truncate().when(s.off, |x| x.text_color(c(t.ink_3)).line_through()).child(s.name.clone()))
                    .when(wrong(i), |x| x.child(icon("alert", 14., c(t.changed_edge))))
                    .on_click(cx.listener(move |s, _, _, cx| s.draw_pick(Some(i), cx)))
            })))
            .child(
                div().flex().flex_col().flex_none().max_h(relative(0.42)).p_2().gap_1()
                    .child(div().flex().items_center().px_1().child(div().flex_1().child(small_title(t, "Values"))).child(icon_button(t, "value-add", "plus", "Add a named value, for use in any dimension", false, cx.listener(|s, _, _, cx| {
                        s.draw_change(cx, |d| {
                            let mut n = 1;
                            while d.doc.values.iter().any(|v| v.0 == format!("size_{n}")) { n += 1 }
                            d.doc.values.push((format!("size_{n}"), "10 mm".into()));
                        });
                        s.draw_boxes(cx);
                    })).size(px(24.))))
                    .child(div().id("values").flex().flex_col().min_h_0().overflow_y_scroll().follows_focus().gap_1().children(d.doc.values.iter().enumerate().map(|(i, v)| {
                        let bad = d.built.values.iter().find(|x| x.0 == v.0).and_then(|x| x.1.as_ref().err());
                        // The cross shows only while the pointer is on the row; no "=" between name and value.
                        let group = SharedString::from(format!("value row {i}"));
                        div().flex().flex_col().flex_none()
                            .child(div().flex().items_center().gap_1().group(group.clone()).child(self.draw_box(d, &format!("value.{i}.name"), 88.)).child(self.draw_box(d, &format!("value.{i}.text"), 98.)).child(div().invisible().group_hover(group, |s| s.visible()).child(icon_button(t, ("value-x", i), "x", "Remove", false, cx.listener(move |s, _, _, cx| {
                                s.draw_change(cx, |d| _ = d.doc.values.remove(i));
                                s.draw_boxes(cx);
                            })).size(px(20.)))))
                            .children(bad.map(|e| div().px_1().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.removed_ink)).child(e.clone())))
                    })))
                    .child(div().flex().flex_none().items_center().px_1().pt_1().child(div().flex_1().min_w_0().child(small_title(t, "Configurations")))
                        .child(icon_button(t, "sizes-new", "file-text", "Save the sizes as a table, to add configurations to", false, cx.listener(|s, _, _, cx| s.draw_new_sizes(cx))).size(px(24.)))
                        .child(icon_button(t, "sizes-open", "folder-open", "Open a table of sizes", false, cx.listener(|s, _, _, cx| s.draw_ask_sizes(cx))).size(px(24.))))
                    .children(d.sizes.as_ref().map(|(name, all)| div().flex().flex_col().flex_none().gap_1().px_1()
                        .child(div().truncate().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(name.clone()))
                        .child(div().id("configurations").flex().flex_wrap().gap_1().max_h(px(90.)).overflow_y_scroll().children(all.iter().enumerate().map(|(i, (n, sizes))| {
                            // The one that the part has now.
                            let on = sizes.iter().all(|(k, v)| d.doc.values.iter().any(|x| x.0 == *k && x.1.trim() == v.trim()));
                            quarter_kit::reach(t, div().id(("configuration", i))).role(Role::RadioButton).aria_label(SharedString::from(n.clone())).aria_selected(on).flex().items_center().h(px(26.)).px_2().rounded_full().cursor_pointer().text_size(px(quarter_kit::scale::LABEL)).when(on, |x| x.bg(c(quarter_kit::tokens::colour(t, "fill_hover"))).font_weight(FontWeight::MEDIUM)).when(!on, |x| x.hover(|h| h.bg(c(t.surface_hover)))).child(n.clone())
                                .on_click(cx.listener(move |s, _, _, cx| s.draw_configure(i, cx)))
                        }))))),
            )
    }

    fn draw_right(&self, d: &Drawing, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let body = match d.at.and_then(|i| Some((i, d.doc.steps.get(i)?))) {
            Some((i, s)) => self.draw_step(d, i, s, cx).into_any_element(),
            None => self.draw_part(d, cx).into_any_element(),
        };
        quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(316.)).min_h_0().child(body)
    }

    fn draw_part(&self, d: &Drawing, cx: &Context<Self>) -> quarter_kit::follow::Follow {
        let t = &self.theme;
        let m = material_called(&d.doc.material);
        let line = |a: &str, b: String| div().flex().items_start().gap_2().child(div().flex_none().w(px(96.)).text_color(c(t.ink_3)).child(a.to_string())).child(div().flex_1().font_family(t.font_mono).child(b));
        let s = d.built.sides.map_or(d.built.look.sides(), |(lo, hi, _)| [0, 1, 2].map(|k| (hi[k] - lo[k]) as f32));
        let whole = quarter_solid::measure::Whole::of(&d.built.look);
        div().id("draw-part").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().p_4().gap_3()
            .child(div().flex().items_center().child(div().flex_1().text_size(px(quarter_kit::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child("Part")).child(icon_button(t, "draw-text", "copy", "Copy as text", false, cx.listener(|s, _, _, cx| if let Some(d) = &s.drawing {
                cx.write_to_clipboard(ClipboardItem::new_string(d.doc.write()));
                s.say("Copied. The text is the same as in the part file.", true, cx);
            }))))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Name")).child(self.draw_box(d, "part", 284.))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child("Material"))
            .child(quarter_kit::reach(t, div().id("draw-material")).role(Role::Button).aria_label("Material").flex().flex_none().items_center().h(px(36.)).px_3().rounded(px(10.)).bg(c(t.surface_hover)).cursor_pointer().child(div().flex_1().truncate().child(if d.doc.material.is_empty() { "Select a material".to_string() } else { d.doc.material.clone() })).child(icon(if d.materials { "chevron-up" } else { "chevron-down" }, 14., c(t.ink_3))).on_click(cx.listener(|s, _, _, cx| {
                if let Some(d) = &mut s.drawing { d.materials = !d.materials }
                cx.notify();
            })))
            .when(d.materials, |x| x.children(MATERIALS.iter().map(|m| quarter_kit::reach(t, div().id(m.name)).role(Role::ListItem).aria_label(m.name).flex().flex_none().items_center().h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).child(m.name).on_click(cx.listener(move |s, _, _, cx| {
                s.draw_change(cx, |d| (d.doc.material, d.materials) = (m.name.into(), false));
            })))))
            .when_some(d.built.volume, |x, v| {
                x.child(div().pt_2().child(small_title(t, "Mass properties"))).child(quarter_kit::look::card(t).flex().flex_col().p_4().gap_2()
                    .child(line("Overall dimensions", format!("{} × {} × {}", mm(s[0] as f64).trim_end_matches(" mm"), mm(s[1] as f64).trim_end_matches(" mm"), mm(s[2] as f64))))
                    .child(line("Volume", cm3(v)))
                    .when(d.built.pieces > 1, |x| x.child(line("Bodies", format!("{} separate pieces", d.built.pieces))))
                    .child(line("Mass", m.map_or_else(|| if d.doc.material.is_empty() { "Not available. Select a material." } else { "Not available. There is no density with a source for this material." }.into(), |m| quarter_units::write(v * 1e-9 * m.density, quarter_units::Kind::MASS))))
                    .children(whole.centre.map(|p| line("Center of mass", format!("{} mm", p.map(|x| format!("{:.1}", (x * 10.).round() / 10. + 0.)).join(", "))))))
            })
    }

    fn draw_step(&self, d: &Drawing, i: usize, s: &Step, cx: &Context<Self>) -> quarter_kit::follow::Follow {
        let t = &self.theme;
        let wrong = d.built.wrong.iter().find(|w| w.0 == i).map(|w| w.1.clone());
        let chips = |id: &'static str, all: Vec<(&'static str, String, bool)>, pick: fn(&mut Make, &str)| {
            div().flex().flex_wrap().gap_1().children(all.into_iter().map(|(n, v, on)| {
                quarter_kit::reach(t, div().id(SharedString::from(format!("{id} {n}")))).role(Role::RadioButton).aria_label(n).aria_selected(on).flex().items_center().h(px(26.)).px_2().rounded_full().cursor_pointer().text_size(px(quarter_kit::scale::LABEL)).when(on, |x| x.bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).font_weight(FontWeight::MEDIUM)).when(!on, |x| x.hover(|h| h.bg(c(t.surface_hover)))).child(n)
                    .on_click(cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| pick(m, &v))))
            }))
        };
        let say = |x: &str| div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(x.to_string());
        let named = |all: &[String], empty: &str| {
            div().flex().flex_col().gap_1().when(all.is_empty(), |x| x.child(div().p_2().rounded(px(10.)).bg(c(t.surface_sunken)).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(empty.to_string()))).children(all.iter().enumerate().map(|(k, n)| {
                div().flex().items_center().gap_1().pl_2().pr_1().h(px(26.)).rounded(px(10.)).bg(c(t.surface_sunken)).text_size(px(quarter_kit::scale::LABEL)).child(div().flex_1().min_w_0().truncate().child(n.clone())).child(icon_button(t, ("named-x", k), "x", "Remove", false, cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| match m {
                    Make::Round { edges: v, .. } | Make::Bevel { edges: v, .. } | Make::Hollow { open: v, .. } | Make::Repeat { steps: v, .. } => _ = v.remove(k),
                    _ => {}
                }))).size(px(20.)))
            }))
        };
        let on = |p: &str| {
            let first = [("ground", "Ground"), ("front", "Front"), ("right", "Right")];
            div().flex().flex_col().gap_1().child(say("Sketch plane")).child(chips("on", first.iter().map(|(k, n)| (*n, k.to_string(), p == *k || p.is_empty() && *k == "ground")).collect(), |m, v| if let Make::Pull { place, .. } | Make::Turn { place, .. } | Make::Sweep { place, .. } | Make::Loft { place, .. } = m { place.on = v.into() })).when(!first.iter().any(|f| f.0 == p) && !p.is_empty(), |x| x.child(div().px_2().py_1().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).text_size(px(quarter_kit::scale::LABEL)).child(p.to_string())))
        };
        let kinds = |title: &'static str, go: fn(&mut Make, &'static str)| {
            div().flex().flex_wrap().items_center().gap_1().child(say(title)).children(["Rectangle", "Circle", "Slot", "Polygon", "Points"].map(|n| {
                quarter_kit::reach(t, div().id(SharedString::from(format!("{title} {n}")))).role(Role::Button).aria_label(n).flex().items_center().h(px(22.)).px_1p5().rounded(px(10.)).cursor_pointer().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink)).hover(|h| h.bg(c(t.surface_hover))).child(n)
                    .on_click(cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| go(m, n))))
            }))
        };
        let shapes = |shapes: &[Shape]| {
            if matches!(shapes, [Shape { kind: Outline::Sketch(_), .. }]) {
                return div().flex().child(button(t, "sketch-open", "Edit sketch", Some("pin"), Kind::Primary, cx.listener(move |s, _, _, cx| s.sketch_open(i, cx))));
            }
            div().flex().flex_col().gap_1().children(shapes.iter().enumerate().map(|(k, s)| {
                let now = match &s.kind { Outline::Rect { .. } => "Rectangle", Outline::Circle(_) => "Circle", Outline::Slot(_) => "Slot", Outline::Polygon(_) => "Polygon", Outline::Points { .. } => "Points", Outline::Sketch(_) => "Sketch" };
                div().flex().items_center().gap_1().pl_2().pr_1().h(px(28.)).rounded(px(10.)).bg(c(t.surface_sunken)).child(div().flex_1().text_size(px(quarter_kit::scale::LABEL)).font_weight(FontWeight::MEDIUM).child(if shapes.len() > 1 { format!("{}: {now}{}", k + 1, if s.hole { ", hole" } else { "" }) } else { now.to_string() }))
                    .when(shapes.len() > 1, |x| x.child(quarter_kit::reach(t, div().id(("hole", k))).role(Role::CheckBox).aria_label("Cut out of the other shapes").px_1p5().h(px(20.)).rounded(px(10.)).cursor_pointer().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink)).child(if s.hole { "solid" } else { "hole" }).on_click(cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| if let Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } = m { shapes[k].hole = !shapes[k].hole })))).child(icon_button(t, ("shape-x", k), "x", "Remove this shape", false, cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| if let Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } = m { _ = shapes.remove(k) }))).size(px(20.))))
            }))
            .child(kinds("Add", |m, n| {
                if let Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } = m {
                    shapes.push(fresh(n));
                }
            }))
            .when(shapes.len() == 1, |x| {
                x.child(kinds("Change to", |m, n| {
                    if let Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } = m {
                        // The kind it has already keeps its sizes.
                        let kind = fresh(n).kind;
                        if std::mem::discriminant(&shapes[0].kind) != std::mem::discriminant(&kind) {
                            shapes[0].kind = kind;
                        }
                    }
                }))
            })
        };
        let flag = |id: &'static str, text: &'static str, on: bool, turn: fn(&mut Make)| {
            quarter_kit::reach(t, div().id(id)).role(Role::CheckBox).aria_label(text).flex().items_center().gap_2().h(px(26.)).cursor_pointer().child(quarter_kit::pieces::check(t, on)).child(text).on_click(cx.listener(move |s, _, _, cx| s.draw_with(cx, turn)))
        };
        let mut head = div().flex().flex_col().gap_2();
        head = match &s.make {
            Make::Pull { place, shapes: sh, through, both, cut, .. } => head.child(on(&place.on)).child(shapes(sh)).when(s.make.sketch().is_some(), |x| x.child(flag("sketch-cut", "Cut from the part", *cut, |m| if let Make::Pull { cut, through, .. } = m { (*cut, *through) = (!*cut, *through && !*cut) }))).when(*cut, |x| x.child(flag("through", "Through all", *through, |m| if let Make::Pull { through, .. } = m { *through = !*through }))).child(flag("both", "Symmetric, to both sides", *both, |m| if let Make::Pull { both, .. } = m { *both = !*both })),
            Make::Turn { place, shapes: sh, around, cut, .. } => head.child(on(&place.on)).child(shapes(sh)).child(say("Axis")).child(chips("around", vec![("x", "x".into(), around != "y"), ("y", "y".into(), around == "y")], |m, v| if let Make::Turn { around, .. } = m { *around = v.into() })).child(flag("turn-cut", "Cut from the part", *cut, |m| if let Make::Turn { cut, .. } = m { *cut = !*cut })),
            Make::Sweep { place, shapes: sh, path, cut, .. } => {
                let points = path.len();
                head.child(on(&place.on)).child(shapes(sh)).child(say("The path begins at 0, 0 of the plane. Its first point has x 0 and y 0."))
                    .child(div().flex().flex_wrap().gap_2()
                        .child(button(t, "path-add", "Add path point", Some("plus"), Kind::Quiet, cx.listener(|s, _, _, cx| s.draw_with(cx, |m| if let Make::Sweep { path, .. } = m { let p = path.last().cloned().unwrap_or_else(|| ["0", "0", "0"].map(String::from)); path.push(p) }))))
                        .when(points > 1, |x| x.child(button(t, "path-x", "Remove last point", Some("minus"), Kind::Quiet, cx.listener(|s, _, _, cx| s.draw_with(cx, |m| if let Make::Sweep { path, .. } = m { _ = path.pop() }))))))
                    .child(flag("sweep-cut", "Cut from the part", *cut, |m| if let Make::Sweep { cut, .. } = m { *cut = !*cut }))
            }
            Make::Loft { place, cut, .. } => head.child(on(&place.on))
                .child(kinds("Shape 1, on the plane", |m, n| if let Make::Loft { shapes, .. } = m && let Some(s) = shapes.first_mut() { s.kind = fresh(n).kind }))
                .child(kinds("Shape 2, over it", |m, n| if let Make::Loft { shapes, .. } = m && let Some(s) = shapes.get_mut(1) { s.kind = fresh(n).kind }))
                .child(flag("loft-cut", "Cut from the part", *cut, |m| if let Make::Loft { cut, .. } = m { *cut = !*cut })),
            Make::Hole { on, at, size, fit, head: h, .. } => {
                let screw = SCREWS.iter().any(|x| x.0.eq_ignore_ascii_case(size));
                let mut sizes: Vec<(&'static str, String, bool)> = SCREWS.iter().map(|x| (x.0, x.0.to_string(), size.eq_ignore_ascii_case(x.0))).collect();
                // A diameter that was typed stays when Other is pressed again.
                sizes.push(("Other", if screw { "5 mm".into() } else { size.clone() }, !screw));
                head.child(if on.is_empty() { div().p_2().rounded(px(10.)).bg(c(t.surface_sunken)).text_size(px(quarter_kit::scale::LABEL)).child("Click a flat face to place the hole.") } else { div().flex().flex_col().gap_1().child(say("On face")).child(div().px_2().py_1().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).text_size(px(quarter_kit::scale::LABEL)).child(on.clone())).child(say(&format!("{} {}. Click the face to add one.", at.len(), if at.len() == 1 { "hole" } else { "holes" }))) })
                    .child(say("Screw size")).child(chips("size", sizes, |m, v| if let Make::Hole { size, .. } = m { *size = v.into() }))
                    .when(screw, |x| x.child(say("Fit")).child(chips("fit", [("Close", "close"), ("Normal", "normal"), ("Thread", "thread")].map(|(n, v)| (n, v.to_string(), fit == v || fit.is_empty() && v == "normal")).to_vec(), |m, v| if let Make::Hole { fit, .. } = m { *fit = v.into() })).child(say("Head")).child(chips("head", [("None", ""), ("Counterbore", "cap"), ("Countersink", "flat")].map(|(n, v)| (n, v.to_string(), h == v)).to_vec(), |m, v| if let Make::Hole { head, .. } = m { *head = v.into() })))
            }
            Make::Round { edges, .. } | Make::Bevel { edges, .. } => head.child(say("Edges")).child(named(edges, "Click edges of the part. They light up under the pointer.")),
            Make::Hollow { open, .. } => head.child(say("Open faces")).child(named(open, "Click the faces to leave open. With none, the shell is closed.")),
            Make::Repeat { steps, around, .. } => {
                let can: Vec<(String, bool)> = d.doc.steps[..i].iter().filter(|s| matches!(s.make, Make::Pull { .. } | Make::Turn { .. } | Make::Sweep { .. } | Make::Loft { .. } | Make::Hole { .. })).map(|s| (s.name.clone(), steps.contains(&s.name))).collect();
                head.child(say("Steps to repeat")).child(div().flex().flex_wrap().gap_1().children(can.into_iter().map(|(n, on)| quarter_kit::reach(t, div().id(SharedString::from(format!("again {n}")))).role(Role::CheckBox).aria_label(SharedString::from(n.clone())).flex().items_center().h(px(26.)).px_2().rounded_full().cursor_pointer().text_size(px(quarter_kit::scale::LABEL)).when(on, |x| x.bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink))).child(n.clone()).on_click(cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| if let Make::Repeat { steps, .. } = m { match steps.iter().position(|x| *x == n) { Some(k) => _ = steps.remove(k), None => steps.push(n.clone()) } }))))))
                    .child(say("Linear or circular")).child(chips("rep", [("Linear", ""), ("Around x", "x"), ("Around y", "y"), ("Around z", "z")].map(|(n, v)| (n, v.to_string(), around == v)).to_vec(), |m, v| if let Make::Repeat { around, .. } = m { *around = v.into() }))
            }
            Make::Mirror { across } => head.child(say("Mirror plane")).child(chips("across", [("x = 0", "x"), ("y = 0", "y"), ("z = 0", "z")].map(|(n, v)| (n, v.to_string(), across == v || across.is_empty() && v == "x")).to_vec(), |m, v| if let Make::Mirror { across } = m { *across = v.into() })),
        };
        let many = match &s.make { Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } => shapes.len() > 1, _ => false };
        // The x and the y of a point or a hole stand on one line.
        let (mut last, mut fields, mut skip) = (String::new(), vec![], false);
        let all = rows(&s.make);
        for (n, (k, name, _, u)) in all.iter().enumerate() {
            if std::mem::take(&mut skip) {
                continue;
            }
            let group = k.split('.').take(2).collect::<Vec<_>>().join(".");
            let nth = group.rsplit('.').next().and_then(|i| i.parse::<usize>().ok()).unwrap_or(0);
            let title = (group != last && many && k.starts_with("shape.")).then(|| format!("Shape {}", nth + 1)).or_else(|| (group != last && k.starts_with("path.")).then(|| format!("Path point {}", nth + 1)));
            last = group;
            let point = k.starts_with("at.") || k.contains(".p.");
            let row = if point && let Some(next) = all.get(n + 1) {
                skip = true;
                let i = if k.starts_with("at.") { nth } else { k.split('.').nth(3).and_then(|i| i.parse::<usize>().ok()).unwrap_or(0) };
                let hole = k.starts_with("at.");
                let corners = match &s.make {
                    Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } => shapes.get(nth).and_then(|s| if let Outline::Points { at, .. } = &s.kind { Some(at.len()) } else { None }),
                    _ => None,
                };
                div().flex().items_center().gap_1p5()
                    .child(div().flex_1().min_w_0().child(format!("{} {}", if hole { "Hole" } else { "Point" }, i + 1)))
                    .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("x")).child(self.draw_box(d, k, 84.))
                    .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("y")).child(self.draw_box(d, &next.0, 84.))
                    .child(icon_button(t, ("point-x", n), "x", "Remove", false, cx.listener(move |s, _, _, cx| {
                        if !hole && corners.is_some_and(|c| c <= 3) {
                            return s.say("An outline keeps at least three points.", false, cx);
                        }
                        s.draw_with(cx, |m| match m {
                            Make::Hole { at, .. } => _ = at.remove(i),
                            Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } => if let Some(Outline::Points { at, .. }) = shapes.get_mut(nth).map(|s| &mut s.kind) { at.remove(i); },
                            _ => {}
                        })
                    })).size(px(20.)))
            } else {
                div().flex().items_center().gap_2().child(div().flex_1().min_w_0().child(*name)).child(self.draw_box(d, k, 128.)).child(div().flex_none().w(px(22.)).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(*u))
            };
            fields.push(div().flex().flex_col().flex_none().gap_1().children(title.map(|x| div().pt_1().child(small_title(t, x)))).child(row));
        }
        let points = match &s.make {
            Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } => shapes.iter().position(|s| matches!(s.kind, Outline::Points { .. })),
            _ => None,
        };
        div().id("draw-step").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().p_3().gap_2()
            .child(div().flex().items_center().gap_1().child(icon(glyph(&s.make), 16., c(t.ink_2))).child(div().flex_1().pl_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(s.make.word()))
                .child(icon_button(t, "step-up", "chevron-up", "Move up", false, cx.listener(move |s, _, _, cx| if i > 0 { s.draw_change(cx, |d| { d.doc.steps.swap(i, i - 1); d.at = Some(i - 1) }) })).size(px(24.)))
                .child(icon_button(t, "step-down", "chevron-down", "Move down", false, cx.listener(move |s, _, _, cx| s.draw_change(cx, |d| if i + 1 < d.doc.steps.len() { d.doc.steps.swap(i, i + 1); d.at = Some(i + 1) }))).size(px(24.)))
                .child(icon_button(t, "step-off", if s.off { "eye-off" } else { "eye" }, if s.off { "Include this step" } else { "Suppress this step" }, false, cx.listener(move |s, _, _, cx| s.draw_change(cx, |d| d.doc.steps[i].off = !d.doc.steps[i].off))).size(px(24.)))
                .child(icon_button(t, "step-x", "trash", "Remove this step", false, cx.listener(move |s, _, _, cx| {
                    s.draw_change(cx, |d| {
                        d.doc.steps.remove(i);
                        d.at = if d.doc.steps.is_empty() { None } else { Some(i.min(d.doc.steps.len() - 1)) };
                    });
                    s.draw_boxes(cx);
                    s.draw_light(cx);
                })).size(px(24.))))
            .child(self.draw_box(d, "name", 288.))
            .children(d.boxes.iter().find(|b| b.0 == "name").filter(|b| b.1.read(cx).text().trim() != s.name.trim()).map(|_| say(&format!("A step needs a name of its own, without \" & \". This one is still called {}.", s.name))))
            .children(d.built.notes.iter().filter(|n| n.0 == i).map(|n| div().p_2().rounded(px(10.)).bg(c(t.changed_bg)).text_size(px(quarter_kit::scale::LABEL)).child(n.1.clone())))
            .children(wrong.map(|e| div().flex().items_start().gap_2().p_2().rounded(px(10.)).bg(c(t.changed_bg)).child(div().pt(px(2.)).child(icon("alert", 14., c(t.changed_edge)))).child(div().flex_1().text_size(px(quarter_kit::scale::LABEL)).child(e))))
            .child(head)
            .child(div().pt_1().flex().flex_col().gap_1().children(fields))
            .when_some(points, |x, k| x.child(button(t, "point-add", "Add point", Some("plus"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.draw_with(cx, |m| if let Make::Pull { shapes, .. } | Make::Turn { shapes, .. } | Make::Sweep { shapes, .. } | Make::Loft { shapes, .. } = m && let Some(Outline::Points { at, .. }) = shapes.get_mut(k).map(|s| &mut s.kind) {
                let p = at.last().cloned().unwrap_or_default();
                at.push(p);
            })))))
            .child(div().pt_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).line_height(relative(1.4)).child("A dimension can be a number, a number with a unit such as 1/4 in, a name from Values, or a formula."))
    }
}

fn fresh(n: &str) -> Shape {
    let two = |a: &str, b: &str| [a.to_string(), b.to_string()];
    Shape { kind: match n { "Circle" => Outline::Circle("10 mm".into()), "Slot" => Outline::Slot(two("20 mm", "6 mm")), "Polygon" => Outline::Polygon(two("6", "10 mm")), "Points" => Outline::Points { at: vec![two("0", "0"), two("20 mm", "0"), two("20 mm", "10 mm"), two("10 mm", "20 mm"), two("0", "20 mm")], corner: String::new() }, _ => Outline::Rect { size: two("20 mm", "10 mm"), corner: String::new() } }, ..Shape::default() }
}

/// Gives a step another name, and tells all that point at it.
fn rename(d: &mut Doc, i: usize, new: &str) {
    let old = std::mem::replace(&mut d.steps[i].name, new.to_string());
    let face = |s: &mut String| if let Some(r) = s.strip_prefix(&format!("{old}.")) { *s = format!("{new}.{r}") };
    for s in &mut d.steps {
        match &mut s.make {
            Make::Pull { place, .. } | Make::Turn { place, .. } | Make::Sweep { place, .. } | Make::Loft { place, .. } => face(&mut place.on),
            Make::Hole { on, .. } => face(on),
            Make::Round { edges, .. } | Make::Bevel { edges, .. } => edges.iter_mut().for_each(|e| {
                let mut two: Vec<String> = e.split(" & ").map(String::from).collect();
                two.iter_mut().for_each(face);
                two.sort();
                *e = two.join(" & ");
            }),
            Make::Hollow { open, .. } => open.iter_mut().for_each(face),
            Make::Repeat { steps, .. } => steps.iter_mut().for_each(|s| if *s == old { *s = new.to_string() }),
            Make::Mirror { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quarter_link::told::{CENTRE, MASS, SIZE, ask};

    /// A plate of 100 x 50 x 10 mm and on it a sketched square post of 40 mm, 20 mm high.
    /// By hand: 50 000 + 32 000 = 82 000 mm3. In Aluminum 6061-T6 (2.70 g/cm3): 135 + 86.4 = 221.4 g.
    const POST: &str = r#"name = "Post"
material = "Aluminum 6061-T6"

[[step]]
name = "Plate"
do = "extrude"
on = "ground"
by = "10 mm"
shape = [{ rect = ["100 mm", "50 mm"] }]

[[step]]
name = "Boss"
do = "extrude"
on = "Plate.top"
by = "20 mm"
sketch = '''
point a -20 -20
point b 20 -20
point c 20 20
point d -20 20
line l1 a b
line l2 b c
line l3 c d
line l4 d a
'''
"#;

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-draw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The volume inside the triangles of a binary STL: the sum of a . (b x c) / 6 over all of them.
    fn inside(file: &Path) -> f64 {
        let b = std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let n = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
        (0..n).map(|i| {
            let v = |k: usize| [0, 1, 2].map(|x| { let at = 84 + i * 50 + 12 + k * 12 + x * 4; f32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as f64 });
            let (a, p, q) = (v(0), v(1), v(2));
            (a[0] * (p[1] * q[2] - p[2] * q[1]) + a[1] * (p[2] * q[0] - p[0] * q[2]) + a[2] * (p[0] * q[1] - p[1] * q[0])) / 6.
        }).sum()
    }

    /// Ctrl+S while the sketch of the second step is open: the file holds the whole part, so its weight has to as well.
    #[gpui::test]
    fn a_part_saved_while_a_sketch_is_open_is_weighed_whole(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let file = folder("told").join("post.part");
        std::fs::write(&file, POST).unwrap();
        s.update(cx, |s, cx| s.draw_open(Doc::read(POST).unwrap(), Some(file.clone()), cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.sketch_open(1, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.draw_save("part", cx));
        cx.run_until_parked();
        let whole = || {
            let told = ask(&file).expect("a note beside the part");
            assert!(told.fresh);
            let mass = told.one(MASS).unwrap();
            assert!((mass - 221.4).abs() < 0.01, "221.4 g by hand, {mass} g told");
            let size = &told.values[SIZE];
            assert!(size.iter().zip([100., 50., 30.]).all(|(a, b)| (a - b).abs() < 0.01), "{size:?}");
            // The balance: (135 g x 5 mm + 86.4 g x 20 mm) / 221.4 g = 10.854 mm above the ground.
            assert!((told.values[CENTRE][2] - 10.854).abs() < 0.01, "{:?}", told.values[CENTRE]);
        };
        whole();
        s.update(cx, |s, cx| s.sketch_close(cx));
        cx.run_until_parked();
        whole();
    }

    /// An STL is of the whole part: also before the first build is done, and while a sketch hides a step.
    #[gpui::test]
    fn an_stl_is_of_the_whole_part(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("stl");
        let (early, sketching) = (dir.join("early.stl"), dir.join("sketching.stl"));
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(POST).unwrap(), None, cx);
            s.draw_to(&early, "stl", cx);
        });
        cx.run_until_parked();
        assert!((inside(&early) - 82_000.).abs() < 1., "82 000 mm3 by hand, {} in the file", inside(&early));
        s.update(cx, |s, cx| s.sketch_open(1, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.draw_to(&sketching, "stl", cx));
        cx.run_until_parked();
        assert!((inside(&sketching) - 82_000.).abs() < 1., "82 000 mm3 by hand, {} in the file", inside(&sketching));
    }

    /// A step that did not work is not in the solid. No file is written then, and the step is named.
    #[gpui::test]
    fn a_part_with_a_failed_step_is_not_exported(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("failed");
        let part = format!("{POST}\n[[step]]\nname = \"Rim\"\ndo = \"chamfer\"\nby = \"1 mm\"\nedges = [\"Gone.top & Plate.top\"]\n");
        s.update(cx, |s, cx| s.draw_open(Doc::read(&part).unwrap(), None, cx));
        cx.run_until_parked();
        for kind in ["stl", "step"] {
            let out = dir.join(format!("post.{kind}"));
            s.update(cx, |s, cx| s.draw_to(&out, kind, cx));
            cx.run_until_parked();
            assert!(!out.exists(), "a {kind} file without the chamfer was written");
            let (said, good) = s.read_with(cx, |s, _| s.notice.clone()).unwrap();
            assert!(!good && said.starts_with("Not saved") && said.contains("Rim"), "{said}");
        }
    }

    #[gpui::test]
    fn a_press_that_changes_nothing_is_no_change(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(POST).unwrap(), None, cx);
            s.draw_change(cx, |d| d.doc.material = "Aluminum 6061-T6".into());
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let d = s.drawing.as_ref().unwrap();
            assert!(!d.dirty && d.undo.is_empty());
        });
    }

    /// A file written by hand is written anew by a save, without its remarks. That is said at open and at save.
    #[gpui::test]
    fn remarks_that_a_save_drops_are_said_at_open_and_at_save(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = folder("remarks");
        let file = dir.join("wall.part");
        let text = "name = \"Wall\"\n\n# wall is 4 mm because of the insert, see drawing 12\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\non = \"ground\"\nby = \"4 mm\"\nshape = [{ rect = [\"40 mm\", \"30 mm\"] }]\n";
        let said = |s: &Entity<Statics>, cx: &mut gpui::VisualTestContext| s.read_with(cx, |s, _| s.notice.clone().map(|n| n.0).unwrap_or_default());
        std::fs::write(&file, text).unwrap();
        s.update(cx, |s, cx| s.open(file.clone(), cx));
        cx.run_until_parked();
        assert!(said(&s, cx).contains("remarks"), "at open: {:?}", said(&s, cx));
        s.update(cx, |s, cx| s.draw_save("part", cx));
        cx.run_until_parked();
        assert!(said(&s, cx).starts_with("Saved wall.part.") && said(&s, cx).contains("remarks"), "at save: {:?}", said(&s, cx));
        // What Statics wrote itself loses nothing, and nothing is said about it.
        s.update(cx, |s, cx| s.open(file.clone(), cx));
        cx.run_until_parked();
        assert_eq!(said(&s, cx), "");
        s.update(cx, |s, cx| s.draw_save("part", cx));
        assert_eq!(said(&s, cx), "Saved wall.part.");
    }

    /// A table with two widths for the plate. One press changes the part, one step back takes it back, and a row that names no value of the part is refused.
    #[gpui::test]
    fn a_configuration_changes_the_values_of_the_part(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        let dir = std::env::temp_dir().join(format!("statics-sizes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("sizes.csv");
        std::fs::write(&f, "configuration,wide\nsmall,50 mm\nlarge,80 mm\nend of the sizes\n").unwrap();
        let plate = "name = \"Plate\"\n[values]\nwide = \"60 mm\"\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\nby = \"5 mm\"\nshape = [{ rect = [\"wide\", \"40 mm\"] }]\n";
        s.update(cx, |s, cx| {
            s.draw_open(Doc::read(plate).unwrap(), None, cx);
            s.draw_sizes(&f, cx);
            s.draw_configure(1, cx);
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            let d = s.drawing.as_ref().unwrap();
            assert_eq!(d.doc.values, [("wide".to_string(), "80 mm".to_string())]);
            assert!(d.built.volume.is_some_and(|v| (v - 16_000.).abs() < 0.1), "{:?}", d.built.volume);
            s.draw_undo(true, cx);
            assert_eq!(s.drawing.as_ref().unwrap().doc.values[0].1, "60 mm");
            std::fs::write(&f, "configuration,long\nsmall,50 mm\nend of the sizes\n").unwrap();
            s.draw_sizes(&f, cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("no value called long")), "{:?}", s.notice);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
