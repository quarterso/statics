//! Drawing a sketch with the pointer. All that happens here ends as commands on the text of the part
//! (`quarter_part::sketch`), and what the pointer means is worked out in `quarter_part::pen`. This page only shows it.

use gpui::{AnyElement, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, Role, SharedString, Window, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::solid::{Act, Over, Pen};
use quarter_kit::{Kind, button, c, icon, icon_button, small_title};
use quarter_model::doc::outline::{look, turned_solid};
use quarter_model::doc::pen::{self, Caught, Tool};
use quarter_model::doc::sketch::{Item, Rule, Sketch, run};
use quarter_model::doc::solve::{Solved, Wrong};
use quarter_model::doc::{length, worked};
use quarter_model::draw::Frame;
use quarter_model::{Doc, Make, Outline, Place, Shape, Step};

use statics::bar;

use crate::draw::Drawing;
use crate::state::Statics;

/// What the left button does: pick and drag, give a size, or draw.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Pick,
    Size,
    Draw(Tool),
}

const HANDS: [(Hand, &str, &str, &str); 7] = [
    (Hand::Pick, "Select", "s", "dot"),
    (Hand::Draw(Tool::Line), "Line", "l", "minus"),
    (Hand::Draw(Tool::Rectangle), "Rectangle", "r", "square"),
    (Hand::Draw(Tool::Circle), "Circle", "c", "circle-dot"),
    (Hand::Draw(Tool::Arc), "Arc", "a", "round-edge"),
    (Hand::Draw(Tool::Slot), "Slot", "o", "pill"),
    (Hand::Size, "Dimension", "d", "ruler"),
];

/// A size that is being typed: the command that takes it, such as "set distance line1".
struct Edit {
    command: String,
    input: Entity<Input>,
}

pub struct Sketching {
    pub step: String,
    hand: Hand,
    /// The presses of what is being drawn, and where the pointer is.
    clicks: Vec<Caught>,
    now: Caught,
    seen: bool,
    typed: String,
    /// X or Y is pressed: what is drawn or dragged goes level or upright only.
    held: Option<Rule>,
    picked: Vec<String>,
    /// What is picked was pressed with the size tool, so a second thing can go with it.
    sizing: bool,
    hot: Option<String>,
    /// What is dragged, and the part as it is meanwhile.
    drag: Option<(String, Option<Doc>)>,
    edit: Option<Edit>,
    focus: Option<FocusHandle>,
    state: Result<Solved, Wrong>,
    /// Where everything stands on the screen: worked out, or as it was drawn when it cannot be.
    at: Solved,
    labels: Vec<(String, [f32; 3], [f32; 3])>,
}

fn sketch_of<'a>(d: &'a Doc, step: &str) -> Option<&'a Sketch> {
    d.steps.iter().find(|s| s.name == step)?.make.sketch()
}

fn place_of<'a>(d: &'a Doc, step: &str) -> Option<&'a Place> {
    match &d.steps.iter().find(|s| s.name == step)?.make { Make::Pull { place, .. } | Make::Turn { place, .. } => Some(place), _ => None }
}

/// Whether what is drawn is taken away. Then each outline is a hole, and one inside another is left standing.
fn cuts(d: &Doc, step: &str) -> bool {
    d.steps.iter().any(|s| s.name == step && matches!(s.make, Make::Pull { cut: true, .. } | Make::Turn { cut: true, .. }))
}

/// The step that a sketch begins as: pulled up by 5 mm.
pub fn fresh(on: String) -> Make {
    Make::Pull { place: Place { on, lift: String::new() }, shapes: vec![Shape { kind: Outline::Sketch(Sketch::default()), ..Shape::default() }], by: "5 mm".into(), through: false, both: false, draft: String::new(), cut: false }
}

impl Drawing {
    /// The part as far as it is made while a step is drawn: all before that step.
    pub fn so_far(&self) -> Doc {
        let mut d = self.doc.clone();
        if let Some(i) = self.sketch.as_ref().and_then(|k| d.steps.iter().position(|s| s.name == k.step)) {
            d.steps.truncate(i);
        }
        d
    }
}

impl Statics {
    /// Begins to draw in a step that has a sketch.
    pub fn sketch_open(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(d) = &mut self.drawing else { return };
        let Some(s) = d.doc.steps.get(i).filter(|s| s.make.sketch().is_some()) else { return };
        let empty = s.make.sketch().is_some_and(|s| s.items.is_empty());
        d.at = Some(i);
        d.edges.clear();
        d.face = None;
        d.sketch = Some(Sketching { step: s.name.clone(), hand: if empty { Hand::Draw(Tool::Line) } else { Hand::Pick }, clicks: vec![], now: Caught::default(), seen: false, typed: String::new(), held: None, picked: vec![], sizing: false, hot: None, drag: None, edit: None, focus: Some(self.focus.clone()), state: Ok(Solved::default()), at: Solved::default(), labels: vec![] });
        self.draw_make(cx);
        self.sketch_look(cx);
        self.draw_light(cx);
        cx.notify();
    }

    /// Done with it: the part is made with what was drawn.
    pub fn sketch_close(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.drawing else { return };
        if d.sketch.take().is_none() {
            return;
        }
        d.view.update(cx, |v, cx| {
            (v.pen, v.over, v.hint) = (false, vec![], crate::draw::HINT.into());
            v.look_from(-35., 28., cx);
        });
        self.draw_boxes(cx);
        self.draw_make(cx);
        self.draw_light(cx);
        cx.notify();
    }

    fn sketch_frame(&self) -> Option<Frame> {
        let d = self.drawing.as_ref()?;
        d.built.frame(place_of(&d.doc, &d.sketch.as_ref()?.step)?)
    }

    /// Straight at the drawing, all of it in the picture.
    pub fn sketch_look(&mut self, cx: &mut Context<Self>) {
        let (Some(f), Some(d)) = (self.sketch_frame(), &self.drawing) else { return };
        let Some(k) = &d.sketch else { return };
        let all: Vec<[f64; 2]> = sketch_of(&d.doc, &k.step).into_iter().flat_map(|s| s.items.iter().flat_map(|i| pen::trace(s, &k.at, &i.id())).collect::<Vec<_>>()).collect();
        let (lo, hi) = all.iter().fold(([0f64; 2], [0f64; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
        let s = d.built.look.sides();
        let part = if d.built.look.model.faces.is_empty() { 0. } else { (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt() };
        let drawn = ((hi[0] - lo[0]).hypot(hi[1] - lo[1]) * 1.35) as f32;
        let high = if drawn.max(part) < 1. { 100. } else { drawn.max(part) };
        let [x, y, z] = f.out;
        let turn = if z.abs() > 0.999 { 0. } else { x.atan2(-y).to_degrees() };
        let at = f.put([(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.]).map(|v| v as f32);
        d.view.update(cx, |v, cx| {
            v.pen = true;
            v.hint = "".into();
            v.look_at(turn as f32, z.clamp(-1., 1.).asin().to_degrees() as f32, at, high, cx);
        });
    }

    /// Works the sketch out again after any change of the part, also one that was taken back.
    pub fn sketch_again(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.drawing else { return };
        let Some(k) = &mut d.sketch else { return };
        let doc = k.drag.as_ref().and_then(|x| x.1.as_ref()).unwrap_or(&d.doc);
        let Some(s) = sketch_of(doc, &k.step) else { return self.sketch_close(cx) };
        // No command, so nothing is changed: only what holds, and where.
        k.state = run(doc, &k.step, &[]).map_or_else(|why| Err(Wrong { why, rules: vec![] }), |x| x.state);
        k.at = k.state.clone().unwrap_or_else(|_| pen::drawn(s));
        k.picked.retain(|p| s.find(p).is_some());
        k.hot = k.hot.take().filter(|p| s.find(p).is_some());
        if k.clicks.iter().any(|c| c.point.as_ref().is_some_and(|p| s.kind(p).is_none())) {
            k.clicks.clear();
        }
        self.sketch_show(cx);
    }

    /// Commands from the window, all as one step back. Says whether they were taken.
    fn sketch_do(&mut self, commands: &[String], cx: &mut Context<Self>) -> bool {
        let Some((d, step)) = self.drawing.as_ref().and_then(|d| Some((d, d.sketch.as_ref()?.step.clone()))) else { return false };
        if commands.is_empty() {
            return false;
        }
        match run(&d.doc, &step, commands) {
            Ok(said) => {
                self.notice = None;
                // A hole that is solid now is a mistake more often than not, so it is said at once.
                let turned = d.sketch.as_ref().filter(|k| k.state.is_ok()).and_then(|k| { let (a, b) = (sketch_of(&d.doc, &step)?, sketch_of(&said.doc, &step)?); Some(turned_solid(&look(a, &k.at, cuts(&d.doc, &step)), &look(b, said.state.as_ref().ok()?, cuts(&d.doc, &step)), cuts(&d.doc, &step))) }).unwrap_or_default();
                self.draw_change(cx, |d| d.doc = said.doc);
                if !turned.is_empty() {
                    self.say(turned.join(" "), false, cx);
                }
                true
            }
            Err(e) => {
                self.say(e, false, cx);
                false
            }
        }
    }

    // ---------- the pointer

    pub fn sketch_pen(&mut self, p: Pen, cx: &mut Context<Self>) {
        let Some(f) = self.sketch_frame() else { return };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (from, way) = (p.from.map(f64::from), p.way.map(f64::from));
        let slope = dot(way, f.out);
        if slope.abs() < 0.08 {
            if p.act == Act::Down {
                self.say("The drawing is seen from its edge here. Click Look at sketch.", false, cx);
            }
            return;
        }
        let t = dot([0, 1, 2].map(|k| f.at[k] - from[k]), f.out) / slope;
        let q = f.of([0, 1, 2].map(|k| from[k] + way[k] * t));
        let (mut at, reach) = ([q[0], q[1]], (p.mm as f64 / slope.abs()) * 8.);
        let Some(d) = &mut self.drawing else { return };
        let spot = |v: [f32; 3], off: [f32; 3]| d.view.read(cx).on_screen(v, off);
        let Some(k) = &mut d.sketch else { return };
        let Some(s) = sketch_of(&d.doc, &k.step).cloned() else { return };
        k.seen = true;
        k.now = if p.loose { Caught { at, ..Caught::default() } } else { pen::catch(&s, &k.at, k.clicks.last(), at, reach) };
        if let Some(w) = k.held {
            let i = (w == Rule::Level) as usize;
            if let Some(a) = k.clicks.last().map(|c| c.at) {
                at[i] = a[i];
                k.now = Caught { at, way: Some(w), point: k.now.point.take().filter(|_| (k.now.at[i] - a[i]).abs() < 1e-9), on: None };
            } else if let Some(Item::Point { at: a, .. }) = k.drag.as_ref().and_then(|x| s.get(&x.0)) {
                at[i] = a[i];
            }
        }
        // Let go outside of the picture.
        let act = if p.act == Act::Move && k.drag.is_some() && !p.held { Act::Up } else { p.act };
        match (act, k.hand) {
            (Act::Down, Hand::Draw(_)) if p.twice => {
                // The second press of a double one ends a row of lines.
                k.clicks.clear();
                k.typed.clear();
            }
            (Act::Down, Hand::Draw(_)) => return self.sketch_press(cx),
            (Act::Down, hand) => {
                let here = spot(f.put(at).map(|v| v as f32), [0.; 3]);
                let label = k.labels.iter().find(|l| { let q = spot(l.1, l.2); (q.0 - here.0).abs() < 30. && (q.1 - here.1).abs() < 11. }).map(|l| l.0.clone());
                if let Some(id) = label {
                    return self.sketch_size(&id, cx);
                }
                let hit = pen::under(&s, &k.at, at, reach);
                if hand == Hand::Size {
                    k.picked = pen::size_press(&s, &k.at, &k.picked, k.sizing, hit.as_deref());
                    (k.sizing, k.edit, k.focus) = (true, None, Some(self.focus.clone()));
                    return self.sketch_measure(cx);
                }
                let more = p.more;
                match &hit {
                    Some(n) if more && k.picked.contains(n) => k.picked.retain(|x| x != n),
                    Some(n) if more => k.picked.push(n.clone()),
                    Some(n) => k.picked = vec![n.clone()],
                    None => k.picked.clear(),
                }
                k.edit = None;
                k.focus = Some(self.focus.clone());
                k.typed.clear();
                k.drag = hit.filter(|n| matches!(s.get(n), Some(Item::Point { .. } | Item::Circle { .. }))).map(|n| (n, None));
            }
            (Act::Move, _) => {
                k.hot = if matches!(k.hand, Hand::Draw(_)) { None } else { pen::under(&s, &k.at, at, reach) };
                if let Some((n, meanwhile)) = &mut k.drag {
                    let rest = match s.get(n) {
                        Some(Item::Circle { middle, .. }) => { let m = k.at.points.get(middle).copied().unwrap_or_default(); format!("{n} {}", (at[0] - m[0]).hypot(at[1] - m[1]).max(1e-3)) }
                        _ => format!("{n} {} {}", at[0], at[1]),
                    };
                    if k.state.is_err() {
                        // Nothing follows while the rules do not hold, but a point can be brought closer to where they do.
                        let mut doc = d.doc.clone();
                        if let Some(s) = doc.steps.iter_mut().find(|s| s.name == k.step).and_then(|s| s.make.sketch_mut()) && s.act(&format!("place {rest}")).is_ok() {
                            k.at = pen::drawn(s);
                            *meanwhile = Some(doc);
                        }
                    } else
                    // Each time from where it was before the drag, so that the way there leaves no trace.
                    if let Ok(said) = run(&d.doc, &k.step, &[format!("move {rest}")]) && let Ok(now) = said.state {
                        (k.at, *meanwhile) = (now, Some(said.doc));
                    }
                }
            }
            (Act::Up, _) => {
                k.held = None;
                if let Some((_, Some(doc))) = k.drag.take() {
                    k.typed.clear();
                    return self.draw_change(cx, |d| d.doc = doc);
                }
            }
        }
        self.sketch_show(cx);
        cx.notify();
    }

    /// One more press of what is being drawn, and at the last one its commands.
    fn sketch_press(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.drawing else { return };
        let Some(k) = &mut d.sketch else { return };
        let Hand::Draw(tool) = k.hand else { return };
        k.clicks.push(k.now.clone());
        if k.clicks.len() < tool.presses() {
            self.sketch_show(cx);
            return cx.notify();
        }
        let Some(s) = sketch_of(&d.doc, &k.step).cloned() else { return };
        // Only a rectangle has two sizes, parted by a comma. For the others a comma parts nothing, so "12,5" is refused
        // and never cut to 12.
        let text = k.typed.trim_start_matches('=');
        let typed: Vec<String> = if tool == Tool::Rectangle { text.split([',', ';']).map(|t| t.trim().to_string()).collect() } else { vec![text.trim().to_string()] };
        let mut clicks = std::mem::take(&mut k.clicks);
        // A typed size moves the last press to where it belongs, and then it catches no point any more.
        let known = worked(&d.doc.values);
        let sizes: Vec<Option<f64>> = typed.iter().map(|t| length(t, &known).ok().filter(|v| *v > 0.)).collect();
        let wrong = typed.iter().zip(&sizes).find(|(t, v)| !t.is_empty() && v.is_none()).map(|(t, _)| {
            let why = length(t, &known).err().unwrap_or_else(|| "It must be greater than 0.".into());
            if t.contains(',') { format!("{why} A decimal is written with a point, such as 12.5.") } else { why }
        });
        if let Some(why) = wrong.or_else(|| (typed.len() > 2).then(|| "A rectangle takes two sizes, its width and its height. A decimal is written with a point, such as 12.5.".into())) {
            clicks.pop();
            k.clicks = clicks;
            return self.say(why, false, cx);
        }
        if let [first, .., last] = clicks.as_mut_slice() && sizes.iter().any(Option::is_some) && matches!(tool, Tool::Line | Tool::Circle | Tool::Rectangle) {
            let w = [last.at[0] - first.at[0], last.at[1] - first.at[1]];
            let l = w[0].hypot(w[1]).max(1e-9);
            last.at = match tool {
                Tool::Rectangle => [0, 1].map(|i| first.at[i] + sizes.get(i).copied().flatten().map_or(w[i], |v| v.copysign(w[i]))),
                _ => [0, 1].map(|i| first.at[i] + w[i] / l * sizes[0].unwrap_or(l)),
            };
            (last.point, last.on) = (None, None);
        }
        let mut commands = pen::draw(&s, tool, &clicks, &typed);
        // A line that ends at a point that was there may not be level after all. Then it stays a plain line.
        if let Some(l) = clicks.last_mut() && l.point.is_some() && l.way.is_some() && run(&d.doc, &k.step, &commands).is_ok_and(|x| x.state.is_err()) {
            l.way = None;
            commands = pen::draw(&s, tool, &clicks, &typed);
        }
        k.typed.clear();
        k.held = None;
        let closed = clicks.last().is_some_and(|c| c.point.is_some());
        if !self.sketch_do(&commands, cx) {
            return cx.notify();
        }
        // What was drawn last stays picked, so its size and its rules are at hand without a step more.
        if let Some(d) = &mut self.drawing && let Some(k) = &mut d.sketch {
            k.picked = sketch_of(&d.doc, &k.step).and_then(|s| s.items.iter().rev().find(|i| matches!(i, Item::Line { .. } | Item::Circle { .. } | Item::Arc { .. })).map(Item::id)).into_iter().collect();
        }
        // Lines go on from the end of the last one, until one ends where something was already.
        if let Some(k) = self.drawing.as_mut().filter(|_| tool == Tool::Line && !closed).and_then(|d| { let k = d.sketch.as_mut()?; Some((sketch_of(&d.doc, &k.step)?.items.iter().rev().find_map(|i| if let Item::Line { ends, .. } = i { Some(ends[1].clone()) } else { None })?, k)) }) {
            let (end, k) = k;
            k.clicks = vec![Caught { at: k.at.points.get(&end).copied().unwrap_or_default(), point: Some(end), ..Caught::default() }];
        }
        self.sketch_show(cx);
    }

    // ---------- sizes

    /// Opens the box for a size that is there.
    fn sketch_size(&mut self, id: &str, cx: &mut Context<Self>) {
        let now = self.drawing.as_ref().and_then(|d| sketch_of(&d.doc, &d.sketch.as_ref()?.step)).and_then(|s| s.get(id)).and_then(|i| if let Item::Rule { size, .. } = i { Some(size.clone()) } else { None });
        if let Some(size) = now {
            self.sketch_ask(format!("set {id}"), &size, cx);
        }
    }

    /// Opens the box for the size of what is picked: the one it has, or a new one.
    fn sketch_measure(&mut self, cx: &mut Context<Self>) {
        let asked = self.drawing.as_ref().and_then(|d| { let k = d.sketch.as_ref()?; pen::size_of(sketch_of(&d.doc, &k.step)?, &k.at, &k.picked) });
        match asked {
            Some((command, size)) => self.sketch_ask(command, &size, cx),
            None => { self.sketch_show(cx); cx.notify() }
        }
    }

    fn sketch_ask(&mut self, command: String, size: &str, cx: &mut Context<Self>) {
        let t = self.theme.clone();
        let input = cx.new(|cx| { let mut i = Input::new("40 mm", t, cx); i.set(size, cx); i });
        cx.subscribe(&input, |s: &mut Self, i, e, cx| match e {
            InputEvent::Enter { .. } => {
                let text = i.read(cx).text().trim().to_string();
                let Some(c) = s.drawing.as_ref().and_then(|d| Some(format!("{} = {text}", d.sketch.as_ref()?.edit.as_ref()?.command))) else { return };
                if s.sketch_do(&[c], cx) {
                    s.sketch_rest(cx);
                }
            }
            InputEvent::Escape => s.sketch_rest(cx),
            _ => {}
        })
        .detach();
        if let Some(k) = self.drawing.as_mut().and_then(|d| d.sketch.as_mut()) {
            k.focus = Some(input.read(cx).focus.clone());
            k.edit = Some(Edit { command, input });
        }
        self.sketch_show(cx);
        cx.notify();
    }

    /// Closes the box, and the keys are the drawing's again.
    fn sketch_rest(&mut self, cx: &mut Context<Self>) {
        if let Some(k) = self.drawing.as_mut().and_then(|d| d.sketch.as_mut()) {
            (k.edit, k.focus) = (None, Some(self.focus.clone()));
        }
        self.sketch_show(cx);
        cx.notify();
    }

    /// Puts the keys where they were wanted, once the window is there to ask.
    pub fn sketch_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The panels at both sides and the gaps take the rest.
        self.room = bar::middle(f32::from(window.viewport_size().width));
        if let Some(f) = self.drawing.as_mut().and_then(|d| d.sketch.as_mut()).and_then(|k| k.focus.take()) {
            window.focus(&f, cx);
        }
    }

    // ---------- the keys

    /// A key while a sketch is drawn. Says whether it was one of the drawing's.
    pub fn sketch_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let m = e.keystroke.modifiers;
        let Some(d) = self.drawing.as_mut() else { return false };
        let Some(k) = d.sketch.as_mut().filter(|_| !m.control && !m.platform && !m.alt) else { return false };
        let key = e.keystroke.key.as_str();
        let busy = !k.clicks.is_empty() || k.drag.is_some();
        match key {
            "escape" => {
                if k.edit.is_some() {
                    self.sketch_rest(cx);
                    return true;
                }
                let back = !k.typed.is_empty() || busy;
                k.held = None;
                if std::mem::take(&mut k.typed).is_empty() {
                    k.clicks.clear();
                }
                if k.drag.take().is_some() {
                    k.clicks.clear();
                    self.sketch_again(cx);
                } else if !back {
                    if k.hand == Hand::Pick { k.picked.clear() } else { k.hand = Hand::Pick }
                }
            }
            "enter" if k.drag.is_some() => {
                let (n, typed) = (k.drag.take().map(|x| x.0).unwrap_or_default(), std::mem::take(&mut k.typed));
                let id = sketch_of(&d.doc, &k.step).and_then(|s| dragged(s, &n));
                if let Some(id) = id.filter(|_| !typed.is_empty()) {
                    let verb = if sketch_of(&d.doc, &k.step).is_some_and(|s| s.find(&id).is_some()) { "set" } else { "add" };
                    self.sketch_do(&[format!("{verb} {id} = {}", typed.trim_start_matches('='))], cx);
                }
                self.sketch_again(cx);
            }
            "enter" if !k.clicks.is_empty() => self.sketch_press(cx),
            "enter" => self.sketch_close(cx),
            "backspace" | "delete" if !k.typed.is_empty() => _ = k.typed.pop(),
            "backspace" | "delete" => {
                let c: Vec<String> = k.picked.iter().map(|p| format!("delete {p}")).collect();
                // One may go with another, so each that is left is asked for on its own.
                let mut s = sketch_of(&d.doc, &k.step).cloned().unwrap_or_default();
                let c: Vec<String> = c.into_iter().filter(|c| s.act(c).is_ok()).collect();
                self.sketch_do(&c, cx);
            }
            _ => {
                let ch = e.keystroke.key_char.clone().unwrap_or_else(|| key.to_string());
                let one = ch.chars().next().unwrap_or(' ');
                if busy && ch.chars().count() == 1 && (!k.typed.is_empty() || one.is_ascii_digit() || "=.(".contains(one)) {
                    k.typed.push(one);
                } else if busy && (key == "x" || key == "y") {
                    let w = if key == "x" { Rule::Level } else { Rule::Upright };
                    k.held = if k.held == Some(w) { None } else { Some(w) };
                } else if key == "d" && !k.picked.is_empty() {
                    // The size of what is picked, as of the line that was just drawn. A press elsewhere is about that.
                    k.clicks.clear();
                    (k.hand, k.sizing) = (Hand::Size, false);
                    self.sketch_measure(cx);
                    return true;
                } else if let Some(h) = HANDS.iter().find(|h| h.2 == key) {
                    (k.hand, k.clicks, k.picked, k.sizing) = (h.0, vec![], vec![], false);
                } else if let Some(w) = [("h", Rule::Level), ("v", Rule::Upright)].iter().find(|w| w.0 == key).map(|w| w.1) {
                    let Some(s) = sketch_of(&d.doc, &k.step) else { return true };
                    let c: Vec<String> = pen::offers(s, &k.at, &k.picked).into_iter().filter(|o| o.0 == w).map(|o| o.1).collect();
                    self.sketch_do(&c, cx);
                } else if key == "f" {
                    self.sketch_look(cx);
                } else {
                    // Nothing else of the window is meant while somebody draws.
                    return key.chars().count() == 1;
                }
            }
        }
        self.sketch_show(cx);
        cx.notify();
        true
    }

    // ---------- what is seen

    fn sketch_show(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.sketch_frame() else { return };
        let t = self.theme.clone();
        let Some(d) = &mut self.drawing else { return };
        let Some(k) = &mut d.sketch else { return };
        let doc = k.drag.as_ref().and_then(|x| x.1.as_ref()).unwrap_or(&d.doc);
        let Some(s) = sketch_of(doc, &k.step) else { return };
        let put = |p: [f64; 2]| f.put(p).map(|v| v as f32);
        // So many pixels along the plane, as a way in space.
        let off = |x: f64, y: f64| { let (a, b) = (f.put([x, y]), f.at); [0, 1, 2].map(|i| (a[i] - b[i]) as f32) };
        let (free, fixed, wrong, lit) = (c(t.accent), c(t.ink), c(t.removed_ink), c(t.changed_edge));
        let loose = |n: &str| k.at.loose.iter().any(|l| l == n);
        let blamed: Vec<&str> = k.state.as_ref().err().into_iter().flat_map(|w| &w.rules).flat_map(|r| r.split_whitespace().skip(1)).collect();
        let ink = |n: &str, loose: bool| if k.picked.iter().any(|p| p == n) || k.hot.as_deref() == Some(n) { lit } else if blamed.contains(&n) || k.state.is_err() && blamed.is_empty() { wrong } else if loose || k.state.is_err() { free } else { fixed };
        let long = 2000.;
        let axis = c(t.ink_3).opacity(0.45);
        let mut over = vec![Over::Line { at: vec![put([-long, 0.]), put([long, 0.])], ink: axis, wide: 1., dashed: false }, Over::Line { at: vec![put([0., -long]), put([0., long])], ink: axis, wide: 1., dashed: false }];
        // How many mm a pixel is, for marks that keep their distance.
        let mm = { let v = d.view.read(cx); let (a, b) = (v.on_screen(put([0., 0.]), [0.; 3]), v.on_screen(put([1., 0.]), [0.; 3])); 1. / ((b.0 - a.0).hypot(b.1 - a.1) as f64).max(1e-6) };
        // Each with the rule it stands for when it is a size: its place, how many pixels from there, its text and colours.
        let mut marks_at: Vec<(Option<String>, [f64; 2], [f64; 2], SharedString, gpui::Hsla, gpui::Hsla)> = vec![];
        let (mut dots, mut texts) = (vec![Over::Dot { at: put([0., 0.]), ink: fixed, full: true }], vec![]);
        k.labels.clear();
        let middle = |n: &str| { let l = pen::trace(s, &k.at, n); match l.as_slice() { [a, b] => [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.], l if !l.is_empty() => l[l.len() / 8], _ => k.at.points.get(n).copied().unwrap_or_default() } };
        // Beside a line and not on it, with each mark a little further along.
        let beside = |n: &str, away: f64, along: f64| match pen::trace(s, &k.at, n).as_slice() {
            [a, b] => { let (u, l) = ([b[0] - a[0], b[1] - a[1]], (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9)); let along = if u[0] < -1e-9 || u[0].abs() <= 1e-9 && u[1] < 0. { -along } else { along }; [(u[1] * away + u[0] * along) / l, (-u[0] * away + u[1] * along) / l] }
            _ => [away, away * 0.6 + along],
        };
        let mut marks: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
        for i in &s.items {
            match i {
                Item::Point { name, at } => dots.push(Over::Dot { at: put(k.at.points.get(name).copied().unwrap_or(*at)), ink: ink(name, loose(name)), full: !loose(name) && k.state.is_ok() }),
                Item::Line { name, help, .. } | Item::Circle { name, help, .. } | Item::Arc { name, help, .. } => {
                    let moves = loose(name) || i.uses().iter().any(|u| loose(u));
                    // Thicker when it cannot move any more, for whoever does not tell the colours apart.
                    over.push(Over::Line { at: pen::trace(s, &k.at, name).into_iter().map(put).collect(), ink: ink(name, moves), wide: if moves { 1.75 } else { 3. }, dashed: *help });
                }
                Item::Rule { rule: Rule::Hole, .. } => {}
                Item::Rule { rule, of, size } => {
                    let bad = k.state.as_ref().is_err_and(|w| w.rules.contains(&i.id()));
                    let ink = if bad { wrong } else { c(t.ink_2) };
                    let Some(first) = of.first() else { continue };
                    let (at, way) = match (rule, of.as_slice()) {
                        (Rule::Distance, [l]) | (Rule::Radius, [l]) => (middle(l), beside(l, 22., 0.)),
                        (Rule::Angle, [l, _]) => (middle(l), beside(l, 22., 44.)),
                        (Rule::Across | Rule::Up, [l]) => (middle(l), beside(l, 22., if *rule == Rule::Up { 44. } else { -44. })),
                        (Rule::Across, [a, b]) => { let (a, b) = (middle(a), middle(b)); ([(a[0] + b[0]) / 2., a[1].min(b[1])], [0., -16.]) }
                        (Rule::Up, [a, b]) => { let (a, b) = (middle(a), middle(b)); ([a[0].max(b[0]), (a[1] + b[1]) / 2.], [24., 0.]) }
                        (Rule::Distance, [a, b]) => { let (a, b) = (middle(a), middle(b)); ([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.], [10., 12.]) }
                        _ => { let k = marks.entry(first).or_insert(0.); *k += 18.; (middle(first), beside(first, -12., *k - 18.)) }
                    };
                    if rule.sized() {
                        marks_at.push((Some(i.id()), at, way, format!("{}{}{}", match rule { Rule::Radius => "R ", Rule::Across => "↔ ", Rule::Up => "↕ ", _ => "" }, size, if *rule == Rule::Angle { "°" } else { "" }).into(), ink, c(t.surface).opacity(0.94)));
                    } else {
                        marks_at.push((None, at, way, pen::sign(*rule).into(), if bad { c(t.surface) } else { c(t.ink) }, if bad { wrong } else { c(quarter_kit::tokens::colour(&t, "fill_hover")) }));
                    }
                }
            }
        }
        // Sizes keep their place first, and the signs of the rules make room for them.
        marks_at.sort_by_key(|m| m.0.is_none());
        // In pixels, as the marks are: every line, and each point as a small cross.
        let px2 = |p: &[f64; 2]| [p[0] / mm, p[1] / mm];
        let lines: Vec<[[f64; 2]; 2]> = s.items.iter().flat_map(|i| pen::trace(s, &k.at, &i.id()).windows(2).map(|w| [px2(&w[0]), px2(&w[1])]).collect::<Vec<_>>()).chain(k.at.points.values().flat_map(|p| { let p = px2(p); [[[p[0] - 5., p[1]], [p[0] + 5., p[1]]], [[p[0], p[1] - 5.], [p[0], p[1] + 5.]]] })).collect();
        let boxes: Vec<([f64; 2], [f64; 2])> = marks_at.iter().map(|(_, at, way, text, ..)| ([at[0] / mm + way[0], at[1] / mm + way[1]], [text.chars().count() as f64 * 7.5 + 12., 20.])).collect();
        for ((id, at, way, text, ink, back), by) in marks_at.into_iter().zip(pen::spread(&boxes, &lines)) {
            let (at, off) = (put(at), off(way[0] + by[0], way[1] + by[1]));
            if let Some(id) = id {
                k.labels.push((id, at, off));
            }
            texts.push(Over::Text { at, off, text, ink, back });
        }
        over.append(&mut dots);
        over.append(&mut texts);
        if let (Hand::Draw(tool), true) = (k.hand, k.seen) {
            // What it will be, drawn with the same commands that the last press gives.
            let mut c2 = k.clicks.clone();
            c2.extend(Some(k.now.clone()).filter(|n| k.clicks.last().is_none_or(|c| (c.at[0] - n.at[0]).hypot(c.at[1] - n.at[1]) > 1e-6)));
            let mut next = s.clone();
            let whole = match (tool, c2.as_slice()) { (Tool::Arc | Tool::Slot, [a, b]) => pen::draw(s, Tool::Line, &[a.clone(), b.clone()], &[]), _ => pen::draw(s, tool, &c2, &[]) };
            whole.iter().for_each(|x| _ = next.act(x));
            let drawn = pen::drawn(&next);
            for i in next.items.iter().filter(|i| s.find(&i.id()).is_none()) {
                let l = pen::trace(&next, &drawn, &i.id());
                if !l.is_empty() {
                    over.push(Over::Line { at: l.into_iter().map(put).collect(), ink: free.opacity(0.75), wide: 2., dashed: false });
                }
            }
            over.push(Over::Dot { at: put(k.now.at), ink: if k.now.says().is_empty() { free } else { lit }, full: true });
        }
        // At the pointer: what it catches, how long it is, or what is typed.
        let far = k.clicks.last().map(|a| (k.now.at[0] - a.at[0]).hypot(k.now.at[1] - a.at[1]));
        let size = if !k.typed.is_empty() { format!("{}|", k.typed) } else { far.filter(|v| *v > 1e-6).map(|v| format!("{} mm", (v * 100.).round() / 100.)).unwrap_or_default() };
        let says = if matches!(k.hand, Hand::Draw(_)) && k.seen { k.now.says() } else { String::new() };
        let text = [size, says].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("   ");
        if !text.is_empty() {
            over.push(Over::Text { at: put(k.now.at), off: off(0., 24.), text: text.into(), ink: c(t.on_accent), back: free });
        }
        d.view.update(cx, |v, cx| { v.over = over; cx.notify() });
    }

    /// What to do next, and the keys for it.
    fn sketch_next(k: &Sketching, empty: bool) -> (&'static str, &'static str) {
        let n = k.clicks.len().min(if matches!(k.hand, Hand::Draw(t) if t.presses() == 3) { 2 } else { 1 });
        bar::hint(match k.hand {
            Hand::Size if k.edit.is_some() && k.picked.len() == 1 && k.sizing => "second size",
            _ if k.edit.is_some() => "size",
            Hand::Pick if k.drag.is_some() => "drag",
            Hand::Pick if !k.picked.is_empty() => "selected",
            Hand::Pick if empty => "empty",
            Hand::Pick => "select",
            Hand::Size if !k.picked.is_empty() => "dimension second",
            Hand::Size => "dimension",
            Hand::Draw(Tool::Line) => ["line 0", "line 1"][n],
            Hand::Draw(Tool::Rectangle) => ["rectangle 0", "rectangle 1"][n],
            Hand::Draw(Tool::Circle) => ["circle 0", "circle 1"][n],
            Hand::Draw(Tool::Arc) => ["arc 0", "arc 1", "arc 2"][n],
            Hand::Draw(Tool::Slot) => ["slot 0", "slot 1", "slot 2"][n],
        })
    }

    /// The tools over the drawing.
    pub fn sketch_tools(&self, k: &Sketching, room: f32, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let mut bar = div().flex().flex_none().items_center().flex_wrap().gap_0p5().px_2().py_1();
        for (hand, name, key, glyph) in HANDS {
            let on = k.hand == hand;
            let mark = if glyph == "pill" { div().w(px(16.)).h(px(8.)).rounded_full().bg(c(t.action).opacity(0.3)).into_any_element() } else { icon(glyph, 15., c(t.action)).into_any_element() };
            bar = bar.child(
                quarter_kit::reach(t, div().id(name)).role(Role::Button).aria_label(SharedString::from(format!("{name}, key {}", key.to_uppercase()))).aria_selected(on).flex().flex_none().items_center().gap_1p5().h(px(30.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |x| x.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |x| x.hover(|h| h.bg(c(t.surface_hover)))).child(mark).child(name).when(room > 880., |x| x.child(div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(key.to_uppercase())))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(k) = s.drawing.as_mut().and_then(|d| d.sketch.as_mut()) {
                            (k.hand, k.clicks, k.picked, k.typed, k.edit, k.focus, k.sizing) = (hand, vec![], vec![], String::new(), None, Some(s.focus.clone()), false);
                        }
                        s.sketch_show(cx);
                        cx.notify();
                    })),
            );
        }
        bar.child(div().flex_1()).child(if room > 900. { button(t, "sketch-look", "Look at sketch", Some("eye"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sketch_look(cx))).into_any_element() } else { icon_button(t, "sketch-look", "eye", "Look at sketch   F", false, cx.listener(|s, _, _, cx| s.sketch_look(cx))).into_any_element() }).child(button(t, "sketch-done", "Finish sketch", Some("check"), Kind::Primary, cx.listener(|s, _, _, cx| s.sketch_close(cx))))
    }

    /// The line at the foot.
    pub fn sketch_foot(&self, d: &Drawing, k: &Sketching) -> Div {
        let t = &self.theme;
        let (next, keys) = Self::sketch_next(k, sketch_of(&d.doc, &k.step).is_none_or(|s| s.items.is_empty()));
        let free = match &k.state { _ if sketch_of(&d.doc, &k.step).is_none_or(|s| s.items.is_empty()) => "Empty sketch".to_string(), Err(_) => "Not solved".into(), Ok(s) if s.free == 0 => "Fully constrained".to_string(), Ok(s) if s.free == 1 => "1 degree of freedom".into(), Ok(s) => format!("{} degrees of freedom", s.free) };
        // The keys are there whole or not at all.
        let keys = if bar::keys_fit(self.room, next, keys, &free) { keys } else { "" };
        div().flex().flex_none().items_center().gap_3().px_3().h(px(32.))
            .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(next)).child(div().flex_1().min_w_0().whitespace_nowrap().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(keys))
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(c(if k.state.is_err() { t.removed_ink } else { t.ink_2 })).child(free))
    }

    /// The box for a size, where the size stands.
    pub fn sketch_box(&self, d: &Drawing, k: &Sketching, cx: &Context<Self>) -> Option<Div> {
        let (t, e) = (&self.theme, k.edit.as_ref()?);
        let id = e.command.split_once(' ').map_or("", |x| x.1);
        let (at, off) = k.labels.iter().find(|l| l.0 == id).map(|l| (l.1, l.2)).or_else(|| Some((self.sketch_frame()?.put(k.now.at).map(|v| v as f32), [0.; 3])))?;
        let (x, y) = d.view.read(cx).on_screen(at, off);
        Some(div().absolute().left(px((x - 75.).max(8.))).top(px((y - 15.).max(8.))).w(px(150.)).h(px(30.)).px_2().flex().items_center().rounded(px(10.)).shadow_md().bg(c(t.field)).child(e.input.clone()))
    }

    /// At the right: what holds, what is free, and what can be given to what is picked.
    pub fn sketch_side(&self, d: &Drawing, k: &Sketching, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        let Some(s) = sketch_of(&d.doc, &k.step) else { return div().into_any_element() };
        let note = |text: String, bad: bool| div().p_2().rounded(px(10.)).bg(c(if bad { t.removed_bg } else { t.surface_sunken })).text_color(c(if bad { t.removed_ink } else { t.ink_2 })).text_size(px(quarter_kit::scale::LABEL)).line_height(relative(1.4)).child(text);
        let said = match &k.state {
            _ if s.items.is_empty() => note("Empty sketch.".into(), false),
            Err(w) => note(w.why.clone(), true),
            Ok(a) if a.free == 0 => note("Fully constrained.".into(), false),
            Ok(a) => note(format!("Underconstrained, {} of freedom. Can still move: {}.", if a.free == 1 { "1 degree".into() } else { format!("{} degrees", a.free) }, a.loose.join(", ")), false),
        };
        let small = |id: SharedString, text: String| quarter_kit::reach(t, div().id(id.clone())).role(Role::Button).aria_label(id).flex().flex_none().items_center().h(px(26.)).px_2().rounded_full().cursor_pointer().text_size(px(quarter_kit::scale::LABEL)).hover(|h| h.bg(c(t.surface_hover))).child(text);
        let mut side = div().id("sketch-side").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().p_3().gap_2()
            .child(div().flex().items_center().gap_2().child(div().flex_1().text_size(px(quarter_kit::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(format!("Sketch of {}", k.step)))).child(said);
        if let Ok(a) = &k.state {
            let seen = look(s, a, cuts(&d.doc, &k.step));
            side = side.children(seen.told.into_iter().map(|n| note(n, true))).children(seen.open.filter(|_| !s.items.is_empty() && k.clicks.is_empty()).map(|n| note(n, false))).children(a.notes.iter().map(|n| note(n.clone(), false))).when(!a.extra.is_empty(), |x| x.child(note(format!("Redundant constraints: {}.", a.extra.join(", ")), false)));
        }
        if !k.picked.is_empty() {
            let offers = pen::offers(s, &k.at, &k.picked);
            side = side.child(div().pt_1().child(small_title(t, format!("Selected: {}", k.picked.join(", "))))).child(
                div().flex().flex_wrap().gap_1()
                    .children(offers.into_iter().map(|(r, cmd)| small(format!("give {}", r.word()).into(), if r.sized() { format!("{}…", r.word()) } else { r.word().into() }).on_click(cx.listener(move |s, _, _, cx| match cmd.split_once(" = ") {
                        Some((c, size)) => s.sketch_ask(c.to_string(), size, cx),
                        None => _ = s.sketch_do(std::slice::from_ref(&cmd), cx),
                    }))))
                    .children(match k.picked.as_slice() {
                        [n] if matches!(s.kind(n), Some('l' | 'o')) => {
                            let help = matches!(s.get(n), Some(Item::Line { help: true, .. } | Item::Circle { help: true, .. } | Item::Arc { help: true, .. }));
                            let cmd = format!("{} {n}", if help { "normal" } else { "construction" });
                            Some(small("helping".into(), if help { "normal" } else { "construction" }.into()).on_click(cx.listener(move |s, _, _, cx| _ = s.sketch_do(std::slice::from_ref(&cmd), cx))))
                        }
                        _ => None,
                    }),
            );
        }
        let bad = |id: &str| k.state.as_ref().is_err_and(|w| w.rules.iter().any(|r| r == id));
        let rules = s.items.iter().filter(|i| matches!(i, Item::Rule { .. })).enumerate().map(|(n, i)| {
            let (id, text) = (i.id(), i.write());
            let sized = text.contains('=');
            let (open, cmd) = (id.clone(), format!("delete {id}"));
            let touches = k.hot.iter().chain(&k.picked).any(|p| i.uses().contains(&p.as_str()));
            div().id(("rule", n)).role(Role::ListItem).aria_label(SharedString::from(text.clone())).flex().flex_none().items_center().gap_1().pl_2().pr_1().h(px(26.)).rounded(px(10.)).bg(c(if bad(&id) { t.removed_bg } else if touches { t.surface_selected } else { t.surface_sunken })).text_size(px(quarter_kit::scale::LABEL)).when(sized, |x| quarter_kit::reach(t, x).cursor_pointer().on_click(cx.listener(move |s, _, _, cx| s.sketch_size(&open, cx))))
                .children(match i { Item::Rule { rule, .. } if !pen::sign(*rule).is_empty() => Some(div().flex().flex_none().items_center().justify_center().w(px(20.)).h(px(18.)).rounded(px(5.)).bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).text_size(px(quarter_kit::scale::LABEL)).child(pen::sign(*rule))), _ => None })
                .child(div().flex_1().min_w_0().truncate().when(bad(&id), |x| x.text_color(c(t.removed_ink))).child(text))
                .child(icon_button(t, ("rule-x", n), "x", "Delete this constraint", false, cx.listener(move |s, _, _, cx| { cx.stop_propagation(); s.sketch_do(std::slice::from_ref(&cmd), cx); })).size(px(20.)))
        });
        side.child(div().pt_1().child(small_title(t, "Constraints"))).children(rules).child(div().pt_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).line_height(relative(1.4)).child("Geometry with thin blue lines can still move. Geometry with thick lines is fully constrained. A dimension can be a number, a formula, or a name from Values, such as wide / 2.")).into_any_element()
    }
}

/// The size that a drag changes: the radius of a circle, or the length of the one line that ends at a point.
fn dragged(s: &Sketch, n: &str) -> Option<String> {
    if s.kind(n) == Some('o') {
        return Some(format!("radius {n}"));
    }
    let mut lines = s.items.iter().filter(|i| matches!(i, Item::Line { .. }) && i.uses().contains(&n));
    let only = lines.next()?;
    lines.next().is_none().then(|| format!("distance {}", only.id()))
}

/// The step of a sketch that a name in the command line means.
pub fn step_called(d: &Doc, name: &str) -> Option<usize> {
    d.steps.iter().position(|s: &Step| s.name == name && s.make.sketch().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One shape drawn with `text` typed while the pointer stands at `to`, from the origin. Gives the sizes it got, and
    /// what was said.
    fn drawn(tool: Tool, to: [f64; 2], text: &str, cx: &mut gpui::TestAppContext) -> (Vec<String>, usize, String) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        let doc = Doc { rules: quarter_model::doc::RULES_NOW, name: "Plate".into(), steps: vec![Step { name: "Sketch".into(), off: false, make: fresh("ground".into()) }], ..Doc::default() };
        s.update(cx, |s, cx| {
            s.draw_open(doc, None, cx);
            s.sketch_open(0, cx);
        });
        cx.run_until_parked();
        s.update(cx, |s, cx| {
            let k = s.drawing.as_mut().unwrap().sketch.as_mut().unwrap();
            k.hand = Hand::Draw(tool);
            k.clicks = vec![Caught::default()];
            k.now = Caught { at: to, ..Caught::default() };
            k.typed = text.into();
            s.sketch_press(cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let sketch = s.drawing.as_ref().unwrap().doc.steps[0].make.sketch().unwrap();
            let sizes = sketch.items.iter().filter_map(|i| if let Item::Rule { size, .. } = i { (!size.is_empty()).then(|| size.clone()) } else { None }).collect();
            (sizes, sketch.items.len(), s.notice.clone().map(|n| n.0).unwrap_or_default())
        })
    }

    /// "12,5" is twelve and a half to the one who types it. It is refused, as in the other boxes, and never cut to 12.
    #[gpui::test]
    fn a_line_with_a_decimal_comma_is_not_cut_to_12(cx: &mut gpui::TestAppContext) {
        let (sizes, items, said) = drawn(Tool::Line, [30., 0.], "12,5", cx);
        assert_eq!((sizes, items), (vec![], 0), "{said}");
        assert!(said.contains("point"), "{said}");
    }

    #[gpui::test]
    fn a_circle_with_a_decimal_comma_is_not_cut_to_2(cx: &mut gpui::TestAppContext) {
        let (sizes, items, said) = drawn(Tool::Circle, [10., 0.], "2,5", cx);
        assert_eq!((sizes, items), (vec![], 0), "{said}");
    }

    #[gpui::test]
    fn a_line_with_a_decimal_point_has_its_length(cx: &mut gpui::TestAppContext) {
        let (sizes, _, said) = drawn(Tool::Line, [30., 0.], "12.5", cx);
        assert_eq!(sizes, ["12.5"], "{said}");
    }

    /// A rectangle has two sizes, so its comma parts them, and a third size is not dropped without a word.
    #[gpui::test]
    fn a_rectangle_takes_two_sizes(cx: &mut gpui::TestAppContext) {
        let (sizes, _, said) = drawn(Tool::Rectangle, [30., 20.], "40,25", cx);
        assert_eq!(sizes, ["40", "25"], "{said}");
    }

    #[gpui::test]
    fn a_rectangle_refuses_a_third_size(cx: &mut gpui::TestAppContext) {
        let (sizes, items, said) = drawn(Tool::Rectangle, [30., 20.], "1,2,3", cx);
        assert_eq!((sizes, items), (vec![], 0), "{said}");
    }

    /// Job row 4: a plate with a hole drawn with the pointer alone, held by constraints, and changed by its dimensions. Every press goes the way of a press in the window.
    #[gpui::test]
    fn row_4_a_sketch_drawn_with_the_pointer_and_driven_by_its_dimensions(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        let doc = Doc { rules: quarter_model::doc::RULES_NOW, name: "Plate".into(), steps: vec![Step { name: "Sketch".into(), off: false, make: fresh("ground".into()) }], ..Doc::default() };
        s.update(cx, |s, cx| {
            s.draw_open(doc, None, cx);
            s.sketch_open(0, cx);
        });
        cx.run_until_parked();
        // The pointer straight above a spot of the drawing, 0.1 mm to a pixel.
        let pen = |act: Act, at: [f32; 2]| Pen { act, from: [at[0], at[1], 50.], way: [0., 0., -1.], mm: 0.1, held: act != Act::Up, twice: false, loose: false, more: false };
        let sketching = |s: &mut Statics, f: &mut dyn FnMut(&mut Sketching)| f(s.drawing.as_mut().unwrap().sketch.as_mut().unwrap());
        // A rectangle from the origin with 40,25 typed, and a circle with its radius typed.
        for (tool, from, typed, to) in [(Tool::Rectangle, [0., 0.], "40,25", [30., 20.]), (Tool::Circle, [12., 11.], "4", [15., 11.])] {
            s.update(cx, |s, cx| {
                sketching(s, &mut |k| k.hand = Hand::Draw(tool));
                s.sketch_pen(pen(Act::Down, from), cx);
                sketching(s, &mut |k| k.typed = typed.into());
                s.sketch_pen(pen(Act::Down, to), cx);
            });
            cx.run_until_parked();
        }
        let state = |s: &Statics| { let k = s.drawing.as_ref().unwrap().sketch.as_ref().unwrap(); (k.state.as_ref().map(|a| a.free).map_err(|w| w.why.clone()), k.at.points.get("p4").copied()) };
        s.read_with(cx, |s, _| {
            let (free, middle) = state(s);
            assert_eq!(free, Ok(2), "only the middle of the hole can still move: {}", s.notice.clone().map(|n| n.0).unwrap_or_default());
            assert!(middle.is_some_and(|p| (p[0] - 12.).hypot(p[1] - 11.) < 1e-3), "{middle:?}");
        });
        // The hole is dragged by its middle.
        s.update(cx, |s, cx| {
            // A size that stands under the pointer would be opened instead.
            sketching(s, &mut |k| { k.hand = Hand::Pick; k.labels.clear() });
            s.sketch_pen(pen(Act::Down, [12., 11.]), cx);
            s.sketch_pen(pen(Act::Move, [14., 12.]), cx);
            s.sketch_pen(pen(Act::Up, [14., 12.]), cx);
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| assert!(state(s).1.is_some_and(|p| (p[0] - 14.).hypot(p[1] - 12.) < 1e-3)));
        // With the size tool: its middle and the left side are 15 mm apart, its middle and the lower side 10 mm.
        for (middle, side, size) in [([14., 12.], [0., 20.], "15 mm"), ([15., 12.], [30., 0.], "10 mm")] {
            s.update(cx, |s, cx| {
                for at in [middle, side] {
                    sketching(s, &mut |k| { k.hand = Hand::Size; k.labels.clear() });
                    s.sketch_pen(pen(Act::Down, at), cx);
                }
                let asked = s.drawing.as_ref().unwrap().sketch.as_ref().unwrap().edit.as_ref().map(|e| e.command.clone()).expect("the box for the size is open");
                assert!(asked.contains("p4") && asked.contains("line"), "{asked}");
                assert!(s.sketch_do(&[format!("{asked} = {size}")], cx));
                s.sketch_rest(cx);
            });
            cx.run_until_parked();
        }
        s.read_with(cx, |s, _| {
            let (free, middle) = state(s);
            assert_eq!(free, Ok(0), "fully constrained");
            assert!(middle.is_some_and(|p| (p[0] - 15.).hypot(p[1] - 10.) < 1e-6), "{middle:?}");
        });
        // What holds cannot be dragged away.
        s.update(cx, |s, cx| {
            sketching(s, &mut |k| { k.hand = Hand::Pick; k.labels.clear() });
            for (act, at) in [(Act::Down, [15., 10.]), (Act::Move, [22., 14.]), (Act::Up, [22., 14.])] {
                s.sketch_pen(pen(act, at), cx);
            }
        });
        cx.run_until_parked();
        s.read_with(cx, |s, _| assert!(state(s).1.is_some_and(|p| (p[0] - 15.).hypot(p[1] - 10.) < 1e-6)));
        // The solid is 5 mm thick: (40 x 25 - 16 pi) x 5, and with the width set to 60 mm (60 x 25 - 16 pi) x 5.
        let made = |s: &Entity<Statics>, cx: &mut gpui::VisualTestContext, want: f64| {
            s.update(cx, |s, cx| s.sketch_close(cx));
            cx.run_until_parked();
            s.read_with(cx, |s, _| {
                let b = &s.drawing.as_ref().unwrap().built;
                assert_eq!(b.wrong, []);
                assert!((b.volume.unwrap() - want).abs() < 1e-3, "{:?} is not {want}", b.volume);
            });
        };
        let hole = 16. * std::f64::consts::PI;
        made(&s, cx, (1000. - hole) * 5.);
        s.update(cx, |s, cx| s.sketch_open(0, cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| assert!(s.sketch_do(&["set distance line1 = 60 mm".into()], cx)));
        cx.run_until_parked();
        made(&s, cx, (1500. - hole) * 5.);
    }
}
