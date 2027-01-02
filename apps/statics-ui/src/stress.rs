//! The stress in a part, on the part: a STEP file is opened, the faces and holes that are held and loaded are pressed in the view, a material is chosen,
//! and Solve colors the part with its stress or with how far it bends. The engine is that of `statics part-stress`, and what is asked of it is the text of its page:
//! the same text stands in the report and can be saved.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{AnyElement, Context, Div, Entity, FontWeight, Role, SharedString, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::solid::{Over, SolidEvent, SolidView};
use quarter_kit::work::{self, Signal};
use quarter_kit::{Kind, button, c, icon, icon_button, scale, small_title};
use quarter_solid::{Layer, Shape};
use quarter_units::number;
use statics::margins::Say;
use statics::partstress::{self, BANDS, BENDS, END, FACTOR, HEADER, Looked, STRESS, Show, Solved};
use statics::sums::MATERIALS;

use crate::state::{Page, Statics, name_of};

/// The part of the example, by the name that the engine knows it by.
const EXAMPLE: &str = "example L bracket";
const HINT: &str = "Click a face or a hole. Drag to turn the part.";

/// What is done to a face.
struct Put {
    face: usize,
    /// The words that name it on the page of the engine. They find it again when the file changed.
    words: String,
    called: String,
    how: How,
}

enum How {
    /// Which of x, y and z are held.
    Hold([bool; 3]),
    Force([Entity<Input>; 3]),
    Pressure(Entity<Input>),
}

/// What a press on a face does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Hold,
    Force,
    Pressure,
}

/// What the view shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Setup,
    Colors(Show),
}

/// What came of the last run, and the page that it was asked with.
struct Answer {
    text: String,
    done: Result<Arc<Solved>, String>,
}

pub struct Strain {
    /// As the page of the engine names the part: the whole path of a file, or the example.
    part: String,
    pub title: String,
    file: Option<PathBuf>,
    stamp: crate::mass::Stamp,
    /// The file was written again since: the answer is of the part before.
    moved: bool,
    looked: Option<Arc<Looked>>,
    wrong: Option<String>,
    pub view: Entity<SolidView>,
    tool: Tool,
    puts: Vec<Put>,
    /// Its place among the materials. The one after the last: typed.
    material: usize,
    /// E, nu, yield, the safety factor, the most deflection and the size of the elements.
    boxes: Vec<(&'static str, Entity<Input>)>,
    look: Look,
    bent: bool,
    answer: Option<Answer>,
    /// What was read at a place that was pressed on the colored part.
    read: Option<String>,
}

/// The boxes, their hints and what they begin with.
const BOXES: [(&str, &str, &str); 6] = [("E", "210 GPa", ""), ("nu", "0.3", ""), ("yield", "235 MPa", ""), ("safety factor", "1.5", "1.5"), ("most deflection", "0.5 mm", ""), ("size", "chosen for you, such as 6 mm", "")];

impl Strain {
    fn typed(&self, name: &str, cx: &gpui::App) -> String {
        self.boxes.iter().find(|b| b.0 == name).map(|b| b.1.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// The page for the engine, as it stands now.
    fn text(&self, cx: &gpui::App) -> String {
        let mut t = format!("{HEADER}\npart = {}\n", self.part);
        match MATERIALS.get(self.material) {
            Some(m) => t += &format!("material = {}\n", m.name),
            None => ["E", "nu", "yield"].iter().for_each(|k| { let v = self.typed(k, cx); if !v.is_empty() { t += &format!("{k} = {v}\n") } }),
        }
        // A unit that is left out is the one that stands behind the box.
        let with = |i: &Entity<Input>, unit: &str| { let v = i.read(cx).text().trim().to_string(); if v.parse::<f64>().is_ok() { format!("{v} {unit}") } else { v } };
        for p in &self.puts {
            t += &match &p.how {
                How::Hold([true, true, true]) => format!("hold = {}\n", p.words),
                How::Hold(h) => format!("hold = {}: {}\n", p.words, ["x", "y", "z"].iter().zip(h).filter(|x| *x.1).map(|x| *x.0).collect::<Vec<_>>().join(" ")),
                How::Force(v) => {
                    let v = v.each_ref().map(|i| { let v = i.read(cx).text().trim().to_string(); if v.is_empty() { "0".to_string() } else { v } });
                    format!("load = {}: force {} {} {} N\n", p.words, v[0], v[1], v[2])
                }
                How::Pressure(v) => format!("load = {}: pressure {}\n", p.words, with(v, "MPa")),
            };
        }
        for (k, unit) in [("safety factor", ""), ("most deflection", "mm"), ("size", "mm")] {
            let v = self.typed(k, cx);
            if !v.is_empty() {
                t += &format!("{k} = {}\n", if !unit.is_empty() && v.parse::<f64>().is_ok() { format!("{v} {unit}") } else { v });
            }
        }
        t + END + "\n"
    }

    /// Light or dark.
    pub fn theme(&self, t: &quarter_shell::theme::Theme, cx: &mut Context<Statics>) {
        let of = self.puts.iter().flat_map(|p| match &p.how { How::Hold(_) => vec![], How::Force(v) => v.to_vec(), How::Pressure(v) => vec![v.clone()] });
        for i in self.boxes.iter().map(|b| b.1.clone()).chain(of) {
            i.update(cx, |i, _| i.theme = t.clone());
        }
        self.view.update(cx, |v, _| v.theme = t.clone());
        self.dress(cx);
    }

    fn solved(&self) -> Option<&Arc<Solved>> {
        self.answer.as_ref().and_then(|a| a.done.as_ref().ok())
    }

    /// Something was changed since the answer.
    fn late(&self, cx: &gpui::App) -> bool {
        self.answer.as_ref().is_some_and(|a| self.moved || a.text != self.text(cx))
    }

    /// Puts into the view what `look` says.
    fn dress(&self, cx: &mut Context<Statics>) {
        let dark = self.view.read(cx).theme.mode == quarter_shell::theme::Mode::Dark;
        let theme = &self.view.read(cx).theme;
        let (back, front) = (c(theme.ink), c(theme.surface));
        let (layers, inks, over, hint): (Vec<Layer>, Vec<[u8; 3]>, Vec<Over>, &str) = match (self.look, self.solved(), &self.looked) {
            (Look::Colors(show), Some(s), _) => {
                let bent = if self.bent { s.enlarged() } else { 0. };
                let (model, tint) = s.picture(show, bent);
                let shape = Arc::new(Shape::new(model));
                let at = s.marked(show, bent);
                let said = match show { Show::Stress => format!("{} MPa", three(s.top(show))), Show::Bends => format!("{} mm", three(s.top(show))) };
                let over = vec![Over::Dot { at, ink: back, full: false }, Over::Text { at, off: [0., 0., 22.], text: said.into(), ink: front, back }];
                (vec![Layer { tint: Arc::new(tint), ..Layer::of(shape) }], partstress::inks(), over, "Click a place to read its value.")
            }
            (_, _, Some(l)) => {
                let mut tint = vec![0u8; l.part.tri.len()];
                for p in &self.puts {
                    l.found[p.face].tri.iter().for_each(|t| tint[*t] = if matches!(p.how, How::Hold(_)) { 1 } else { 2 });
                }
                let shape = Arc::new(Shape::new(l.part.shape.model.clone()));
                (vec![Layer { tint: Arc::new(tint), ..Layer::of(shape) }], vec![if dark { [142, 158, 184] } else { [176, 190, 212] }, HELD, LOADED], vec![], HINT)
            }
            _ => (vec![], vec![], vec![], ""),
        };
        self.view.update(cx, |v, cx| {
            (v.inks, v.over, v.hint) = (inks, over, hint.into());
            v.show(layers, cx);
            v.again(cx);
        });
    }
}

const HELD: [u8; 3] = [70, 125, 215];
const LOADED: [u8; 3] = [226, 128, 54];

/// Three digits: more than that a mesh does not know.
fn three(v: f64) -> String {
    if v == 0. || !v.is_finite() {
        return number(v);
    }
    let by = 10f64.powi(2 - v.abs().log10().floor() as i32);
    number((v * by).round() / by)
}

fn solid(ink: [u8; 3]) -> gpui::Hsla {
    gpui::rgb(u32::from(ink[0]) << 16 | u32::from(ink[1]) << 8 | u32::from(ink[2])).into()
}

impl Statics {
    /// The page, with the STEP file of the Inspect page when nothing is on it yet.
    pub fn stress_front(&mut self, cx: &mut Context<Self>) {
        if self.stress.is_none() && let Some(f) = self.part_step() {
            return self.stress_open(&f, cx);
        }
        self.stress_files(cx);
        self.page = Page::Stress;
        cx.notify();
    }

    pub fn ask_stress(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| s.stress_open(&f, cx)));
    }

    pub fn stress_open(&mut self, f: &Path, cx: &mut Context<Self>) {
        if !crate::mass::is_step(&name_of(f)) {
            return self.say(format!("{} is not a STEP file. The stress of a part is worked out from a STEP file, since the others do not say their unit.", name_of(f)), false, cx);
        }
        // Read already, with its faces: it comes to the front as it is.
        if self.stress.as_ref().is_some_and(|s| s.file.as_deref() == Some(f) && s.stamp == crate::mass::stamp(f) && s.wrong.is_none()) {
            self.page = Page::Stress;
            return cx.notify();
        }
        self.remember(f);
        self.stress_put(f.display().to_string(), name_of(f), Some(f.to_path_buf()), vec![], cx);
    }

    /// The example, with what holds it and loads it filled in, and solved.
    pub fn stress_sample(&mut self, cx: &mut Context<Self>) {
        let holds = ["hole x 38 68", "hole x 12 68", "hole x 38 32", "hole x 12 32"].map(|w| (w.to_string(), Given::Hold([true; 3])));
        let load = ("hole z 52 25".to_string(), Given::Force(["0".into(), "0".into(), "-700".into()]));
        self.stress_put(EXAMPLE.into(), "L bracket, example".into(), None, holds.into_iter().chain([load]).collect(), cx);
    }

    fn stress_put(&mut self, part: String, title: String, file: Option<PathBuf>, given: Vec<(String, Given)>, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let view = cx.new(|_| {
            let mut v = SolidView::new(theme.clone(), vec![]);
            // The page picks: a press says which triangle is under the pointer.
            v.wires = Some(Arc::new(vec![]));
            v
        });
        cx.subscribe(&view, |s: &mut Self, _, e: &SolidEvent, cx| {
            if let SolidEvent::Pressed { face, spot, .. } = e {
                s.stress_press(face.map(|f| f as usize), *spot, cx);
            }
        })
        .detach();
        let boxes = BOXES.map(|(name, hint, start)| (name, self.stress_box(hint, start, cx))).to_vec();
        let steel = MATERIALS.iter().position(|m| m.name == "Steel S235").unwrap_or(0);
        let stamp = file.as_deref().and_then(crate::mass::stamp);
        self.stress = Some(Strain { part, title, file, stamp, moved: false, looked: None, wrong: None, view, tool: Tool::Hold, puts: vec![], material: steel, boxes, look: Look::Setup, bent: true, answer: None, read: None });
        (self.page, self.notice) = (Page::Stress, None);
        self.stress_read(given, cx);
    }

    fn stress_box(&self, hint: &str, start: &str, cx: &mut Context<Self>) -> Entity<Input> {
        let theme = self.theme.clone();
        let input = cx.new(|cx| {
            let mut i = Input::new(hint, theme, cx);
            i.set(start, cx);
            i
        });
        cx.subscribe(&input, |s: &mut Self, _, e, cx| match e {
            InputEvent::Changed => cx.notify(),
            InputEvent::Enter { .. } => s.stress_solve(cx),
            _ => {}
        })
        .detach();
        input
    }

    /// Reads the part and finds its faces, away from the window. What was picked before is found again by its words.
    fn stress_read(&mut self, given: Vec<(String, Given)>, cx: &mut Context<Self>) {
        let Some(s) = &mut self.stress else { return };
        (s.looked, s.answer, s.look, s.read) = (None, None, Look::Setup, None);
        (s.stamp, s.moved) = (s.file.as_deref().and_then(crate::mass::stamp), false);
        let part = s.part.clone();
        work::run(self, |s| &mut s.straining, "Reading the part", cx, move |_: &Signal| partstress::part_of(&part, Path::new("")).and_then(|(n, b)| Looked::read(&n, &b)), move |s, out, cx| {
            let looked = match out {
                Ok(l) => Arc::new(l),
                Err(e) => {
                    if let Some(s) = &mut s.stress {
                        s.wrong = Some(e);
                    }
                    return;
                }
            };
            let mut lost = vec![];
            let mut puts = vec![];
            for (words, how) in given {
                let Some(face) = looked.named(0, &words).ok().and_then(|f| f.first().copied()) else { lost.push(words); continue };
                let how = match how {
                    Given::Hold(h) => How::Hold(h),
                    Given::Force(v) => How::Force(v.map(|v| s.stress_box("0", &v, cx))),
                    Given::Pressure(v) => How::Pressure(s.stress_box("0.1 MPa", &v, cx)),
                };
                puts.push(Put { face, called: looked.called(face), words, how });
            }
            if let Some(x) = &mut s.stress {
                (x.looked, x.wrong, x.puts) = (Some(looked), None, puts);
                let sample = x.file.is_none();
                x.dress(cx);
                if !lost.is_empty() {
                    s.say(format!("These places are no longer on the part, so nothing holds or loads them now: {}.", lost.join("; ")), false, cx);
                } else if sample {
                    s.stress_solve(cx);
                }
            }
        });
    }

    fn stress_press(&mut self, triangle: Option<usize>, spot: [f32; 3], cx: &mut Context<Self>) {
        let Some(s) = &mut self.stress else { return };
        let Some(t) = triangle else {
            s.read = None;
            return cx.notify();
        };
        if let (Look::Colors(show), Some(done)) = (s.look, s.solved().cloned()) {
            let bent = if s.bent { done.enlarged() } else { 0. };
            s.read = done.read(t, spot, bent).map(|(stress, moved, at, judged)| match show {
                Show::Stress => format!("{} MPa at {}{}", three(stress), at.map(|v| three(v)).join(", "), if judged { "" } else { ". Too near to what is held or to a sharp inner corner, so not judged" }),
                Show::Bends => format!("{} mm at {}", three(moved), at.map(|v| three(v)).join(", ")),
            });
            return cx.notify();
        }
        let Some(l) = s.looked.clone() else { return };
        let Some(face) = l.face(t) else { return };
        let tool = s.tool;
        // Pressed again with the same tool it is let go.
        let same = |p: &Put| p.face == face && match p.how { How::Hold(_) => tool == Tool::Hold, How::Force(_) => tool == Tool::Force, How::Pressure(_) => tool == Tool::Pressure };
        if s.puts.iter().any(same) {
            s.puts.retain(|p| !same(p));
        } else {
            s.puts.retain(|p| p.face != face);
            let how = match tool {
                Tool::Hold => How::Hold([true; 3]),
                Tool::Force => How::Force([0, 1, 2].map(|_| self.stress_box("0", "", cx))),
                Tool::Pressure => How::Pressure(self.stress_box("0.1 MPa", "", cx)),
            };
            if let Some(s) = &mut self.stress {
                s.puts.push(Put { face, words: l.words(face), called: l.called(face), how });
            }
        }
        if let Some(s) = &self.stress {
            s.dress(cx);
        }
        cx.notify();
    }

    fn stress_drop(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(s) = &mut self.stress {
            if i < s.puts.len() {
                s.puts.remove(i);
            }
            if s.look != Look::Setup {
                s.look = Look::Setup;
            }
            s.dress(cx);
        }
        cx.notify();
    }

    /// Looks whether the file of the part was written again. A file that is gone has changed nothing.
    pub fn stress_files(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &mut self.stress else { return };
        let now = s.file.as_deref().and_then(crate::mass::stamp);
        let moved = now.is_some() && now != s.stamp;
        if moved != s.moved {
            s.moved = moved;
            cx.notify();
        }
    }

    pub fn stress_solve(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.stress else { return };
        if s.looked.is_none() {
            return;
        }
        // The file was saved again since its faces were pressed: they are looked for again first.
        if s.file.as_deref().is_some_and(|f| crate::mass::stamp(f) != s.stamp) {
            let given = s.puts.iter().map(|p| (p.words.clone(), match &p.how {
                How::Hold(h) => Given::Hold(*h),
                How::Force(v) => Given::Force(v.each_ref().map(|i| i.read(cx).text().to_string())),
                How::Pressure(v) => Given::Pressure(v.read(cx).text().to_string()),
            })).collect();
            let name = s.title.clone();
            self.stress_read(given, cx);
            return self.say(format!("{name} changed on disk and was read again. Look at what is held and loaded, and press Solve."), true, cx);
        }
        let has = |hold: bool| s.puts.iter().any(|p| matches!(p.how, How::Hold(_)) == hold);
        let needs = if !has(true) { Some("Nothing holds the part. Choose Hold and click a face or a hole that does not move.") } else if !has(false) { Some("Nothing loads the part. Choose Force or Pressure and click the face or the hole where it goes.") } else { None };
        if let Some(why) = needs {
            return self.say(why, false, cx);
        }
        let text = s.text(cx);
        let given = text.clone();
        self.notice = None;
        work::run(self, |s| &mut s.straining, "Meshing and solving", cx, move |signal: &Signal| {
            partstress::work(&given, Path::new(""), signal.flag(), &|far| signal.far((far * 100.) as u64, 100)).map(Arc::new)
        }, move |s, done, cx| {
            if let Some(x) = &mut s.stress {
                x.look = if done.is_ok() { Look::Colors(match x.look { Look::Colors(k) => k, Look::Setup => Show::Stress }) } else { Look::Setup };
                x.read = None;
                x.answer = Some(Answer { text, done });
                x.dress(cx);
            }
            cx.notify();
        });
        cx.notify();
    }

    fn stress_stop(&mut self, cx: &mut Context<Self>) {
        if self.straining.as_ref().is_some_and(|j| j.stop()) {
            self.straining = None;
            self.say("Stopped, so nothing was worked out.", true, cx);
        }
    }

    pub fn stress_look(&mut self, look: Look, cx: &mut Context<Self>) {
        if let Some(s) = &mut self.stress {
            (s.look, s.read) = (look, None);
            s.dress(cx);
        }
        cx.notify();
    }

    /// The report with both pictures, or the page of text that makes them again. Only of what is on screen.
    pub fn stress_save(&mut self, report: bool, cx: &mut Context<Self>) {
        let Some(s) = &self.stress else { return self.say("There is no part on this page yet. Open a STEP file first.", false, cx) };
        if report && let Some(why) = self.stress_no_report(cx) {
            return self.say(why, false, cx);
        }
        let stem = Path::new(&s.title).file_stem().unwrap_or_default().to_string_lossy().replace(['/', '\\', ':', ','], "-");
        let ending = if report { "html" } else { "partstress" };
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(s.file.as_deref().and_then(Path::parent)), Some(&format!("{stem}-stress.{ending}")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, ending);
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| s.stress_save_to(report, f, cx)).ok();
            }
        })
        .detach();
    }

    fn stress_no_report(&self, cx: &gpui::App) -> Option<&'static str> {
        let s = self.stress.as_ref()?;
        if s.solved().is_none() { Some("Not saved: there is no result yet. Press Solve first.") } else if s.late(cx) { Some("Not saved: something was changed since this result. Press Solve first.") } else { None }
    }

    pub fn stress_save_to(&mut self, report: bool, f: PathBuf, cx: &mut Context<Self>) {
        self.stress_files(cx);
        if report && let Some(why) = self.stress_no_report(cx) {
            return self.say(why, false, cx);
        }
        let Some(s) = &self.stress else { return };
        let (text, name, solved) = (s.text(cx), s.title.clone(), s.solved().cloned());
        let to = f.clone();
        let task = cx.background_spawn(async move {
            let bytes = match solved.filter(|_| report) { Some(s) => partstress::html(&s, &name, &text)?, None => text };
            statics::shop::replace(&to, bytes.as_bytes()).map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let said: Result<(), String> = task.await;
            this.update(cx, |s, cx| match said {
                Ok(()) => {
                    let told = format!("Saved {}.", f.display());
                    if report {
                        quarter_kit::report::saved_as(&told, &f);
                    }
                    s.say(told, true, cx);
                }
                Err(e) => s.say(format!("Not saved: {}.", e.trim_end_matches('.')), false, cx),
            })
            .ok();
        })
        .detach();
    }

    // ---------- how it looks

    pub fn stress_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let line = self.straining.as_ref().and_then(|j| j.line(t, "statics", "stress-stop", cx, cx.listener(|s, _, _, cx| s.stress_stop(cx))));
        let Some(s) = &self.stress else {
            return quarter_kit::dock::region(t).flex().flex_1().child(quarter_kit::message(t, "weight", "Stress in a part", &["Open a STEP file, click what is held and what is loaded, choose a material, and see the stress and the deflection in color on the part. The mesh is made for you.".into()], Some(div().debug_selector(|| "stress-none".into()).flex().flex_wrap().justify_center().gap_2()
                .child(button(t, "stress-open", "Open a STEP file…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_stress(cx))))
                .child(button(t, "stress-example", "Try the L bracket", Some("box"), Kind::Quiet, cx.listener(|s, _, _, cx| s.stress_sample(cx))))
                .into_any_element())));
        };
        if let Some(why) = &s.wrong {
            return quarter_kit::dock::region(t).flex().flex_1().child(quarter_kit::message(t, "alert", "This part cannot be worked", std::slice::from_ref(why), Some(button(t, "stress-open", "Open another STEP file…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_stress(cx))).into_any_element())));
        }
        let middle = quarter_kit::dock::region(t).relative().flex_1().min_w_0().min_h_0().overflow_hidden().child(s.view.clone())
            .when(s.looked.is_none() || self.straining.is_some(), |d| d.child(div().absolute().top_12().left_0().right_0().flex().justify_center().children(line.map(|l| div().px_4().rounded_full().bg(c(quarter_kit::tokens::colour(t, "pill"))).shadow(quarter_kit::look::float_shadow(t)).child(l)))))
            .children(self.stress_scale(s));
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(self.stress_form(s, cx)).child(middle).child(self.stress_results(s, cx))
    }

    /// The colors with their numbers, over the part.
    fn stress_scale(&self, s: &Strain) -> Option<Div> {
        let t = &self.theme;
        let (Look::Colors(show), Some(done)) = (s.look, s.solved()) else { return None };
        let (top, unit) = (done.top(show), match show { Show::Stress => "MPa", Show::Bends => "mm" });
        let inks = partstress::inks();
        let label = |v: String| div().text_size(px(scale::NOTE)).text_color(c(t.ink_2)).child(v);
        let grey = show == Show::Stress && done.field.out.contains(&true);
        Some(div().debug_selector(|| "stress-scale".into()).absolute().right_3().top_12().p_2().rounded(px(10.)).bg(c(t.surface).opacity(0.94)).flex().gap_2()
            .child(div().flex().flex_col().w(px(14.)).rounded(px(3.)).overflow_hidden().children(inks[..BANDS].iter().rev().map(|i| div().w_full().h(px(8.)).bg(solid(*i)))))
            .child(div().flex().flex_col().justify_between().h(px(8. * BANDS as f32))
                .child(label(format!("{} {unit}", three(top)))).child(label(three(top * 0.75))).child(label(three(top * 0.5))).child(label(three(top * 0.25))).child(label("0".into())))
            .when(grey, |d| d.child(div().flex().flex_col().justify_end().max_w(px(90.)).child(div().flex().items_center().gap_1().child(div().flex_none().size(px(9.)).rounded_sm().bg(solid(inks[BANDS]))).child(label("not judged".into())))))) 
    }

    fn stress_form(&self, s: &Strain, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let cell = |i: &Entity<Input>| div().flex().flex_1().min_w_0().items_center().h(px(28.)).px_2().rounded(px(8.)).bg(c(t.field)).child(i.clone());
        let note = |w: String| div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).line_height(relative(1.4)).child(w);
        let named = |name: &str, i: &Entity<Input>| div().flex().items_center().gap_2().child(div().flex_none().w(px(112.)).text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name.to_string())).child(cell(i));
        let of = |name: &str| s.boxes.iter().find(|b| b.0 == name).map(|b| &b.1);
        const TOOLS: [(Tool, &str); 3] = [(Tool::Hold, "Hold"), (Tool::Force, "Force"), (Tool::Pressure, "Pressure")];
        let on = TOOLS.iter().position(|x| x.0 == s.tool).unwrap_or(0);
        let me = cx.entity().downgrade();
        let tools = quarter_kit::pieces::text_segments(t, "stress-tool", &["Hold", "Force", "Pressure"], on, on as f32, 82., move |i, _, cx| _ = me.update(cx, |s, cx| {
            if let Some(x) = &mut s.stress {
                x.tool = TOOLS[i].0;
            }
            // To press on the part it has to be the plain one.
            if s.stress.as_ref().is_some_and(|x| x.look != Look::Setup) { s.stress_look(Look::Setup, cx) }
            cx.notify();
        }));
        let puts = |hold: bool| s.puts.iter().enumerate().filter(move |(_, p)| matches!(p.how, How::Hold(_)) == hold).map(|(i, p)| {
            let head = div().flex().items_center().gap_2().child(div().flex_none().size(px(9.)).rounded_sm().bg(solid(if hold { HELD } else { LOADED })))
                .child(div().flex_1().min_w_0().child(div().truncate().child(p.called.clone())).child(div().truncate().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(p.words.clone())))
                .child(icon_button(t, SharedString::from(format!("stress-drop {i}")), "x", "Remove", false, cx.listener(move |s, _, _, cx| s.stress_drop(i, cx))));
            let body: AnyElement = match &p.how {
                How::Hold(h) => div().flex().items_center().gap_1().child(div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).pr_1().child("Cannot move along")).children(["x", "y", "z"].into_iter().enumerate().map(|(k, name)| {
                    let held = h[k];
                    quarter_kit::reach(t, div().id(SharedString::from(format!("stress-axis {i} {name}")))).role(Role::CheckBox).aria_label(name).aria_selected(held).flex().items_center().justify_center().size(px(22.)).rounded(px(6.)).cursor_pointer().text_size(px(scale::LABEL)).child(name)
                        .when(held, |d| d.bg(solid(HELD)).text_color(quarter_kit::palette::on_accent())).when(!held, |d| d.bg(c(t.field)).text_color(c(t.ink_3)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if let Some(Put { how: How::Hold(h), .. }) = s.stress.as_mut().and_then(|s| s.puts.get_mut(i)) {
                                h[k] = !h[k];
                            }
                            cx.notify();
                        }))
                })).into_any_element(),
                How::Force(v) => div().flex().items_center().gap_1().children(["x", "y", "z"].into_iter().zip(v).map(|(name, i)| div().flex().flex_1().min_w_0().items_center().gap_1().child(div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(name)).child(cell(i)))).child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_3)).child("N")).into_any_element(),
                How::Pressure(v) => div().flex().items_center().gap_2().child(cell(v)).child(div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child("onto the face")).into_any_element(),
            };
            div().flex().flex_col().gap_1p5().p_2().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(head).child(body)
        }).collect::<Vec<_>>();
        let (held, loaded) = (puts(true), puts(false));
        let empty = |w: &str| div().p_2().rounded(px(10.)).text_size(px(scale::LABEL)).text_color(c(t.ink_3)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(w.to_string());
        let material = MATERIALS.iter().map(|m| m.name).chain(["Other, enter its values"]).enumerate().map(|(i, name)| {
            let on = i == s.material;
            quarter_kit::reach(t, div().id(SharedString::from(format!("stress-material {i}")))).role(Role::RadioButton).aria_label(name).aria_selected(on).flex().items_center().gap_2().h(px(26.)).px_2().rounded(px(8.)).cursor_pointer().text_size(px(scale::LABEL))
                .when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().flex_1().min_w_0().truncate().child(name)).children(MATERIALS.get(i).map(|m| div().flex_none().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(format!("yield {} MPa", number(m.yields / 1e6)))))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(x) = &mut s.stress {
                        x.material = i;
                    }
                    cx.notify();
                }))
        }).collect::<Vec<_>>();
        let running = self.straining.is_some();
        let words = if running { "Working…" } else if s.answer.is_some() { "Solve again" } else { "Solve" };
        quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(300.)).min_h_0()
            .child(div().id("stress-form").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_2().p_3()
                .child(div().flex().items_center().gap_2().child(div().flex_1().min_w_0().truncate().text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(s.title.clone())).child(icon_button(t, "stress-open", "folder-open", "Open a STEP file…", false, cx.listener(|s, _, _, cx| s.ask_stress(cx)))))
                .child(tools).child(note(match s.tool { Tool::Hold => "Click the faces and holes that do not move.", Tool::Force => "Click where a force goes. In a hole it pushes like a pin.", Tool::Pressure => "Click the faces that are pressed on." }.into()))
                .child(small_title(t, "Held")).children(if held.is_empty() { vec![empty("Nothing holds the part yet.")] } else { held })
                .child(small_title(t, "Loaded")).children(if loaded.is_empty() { vec![empty("Nothing loads the part yet.")] } else { loaded })
                .child(small_title(t, "Material")).child(div().flex().flex_col().children(material))
                .children(MATERIALS.get(s.material).map(|m| note(m.source.to_string())))
                .when(s.material >= MATERIALS.len(), |d| d.children(of("E").map(|i| named("E", i))).children(of("nu").map(|i| named("Poisson's ratio", i))).children(of("yield").map(|i| named("Yield strength", i))))
                .child(small_title(t, "Limits"))
                .children(of("safety factor").map(|i| named("Safety factor", i))).children(of("most deflection").map(|i| named("Most deflection", i)))
                .child(small_title(t, "Mesh")).children(of("size").map(|i| named("Element size", i))))
            .child(div().flex().flex_none().p_3().child(button(t, "stress-solve", words, Some("play"), Kind::Primary, cx.listener(|s, _, _, cx| if s.straining.is_none() { s.stress_solve(cx) })).debug_selector(|| "stress-solve".into())))
    }

    fn stress_results(&self, s: &Strain, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let shell = quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(320.)).min_h_0();
        let words = |w: String| div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).line_height(relative(1.45)).child(w);
        let Some(a) = &s.answer else {
            return shell.p_4().gap_2().child(small_title(t, "Results")).child(words("Hold the part, load it, and press Solve. Three meshes are made, each finer than the one before, so that you see whether the numbers hold.".into()));
        };
        let late = s.late(cx);
        let done = match &a.done {
            Ok(d) => d,
            Err(e) => return shell.p_4().gap_2().child(small_title(t, "Results")).child(div().debug_selector(|| "stress-refused".into()).p_3().rounded(px(16.)).bg(c(t.changed_bg)).text_color(c(t.changed_ink)).child(format!("Not checked: {e}"))),
        };
        let j = &done.job;
        let tint = |say: Say| match say { Say::Pass => (t.added_ink, t.added_bg), Say::Fail => (t.removed_ink, t.removed_bg), Say::NotChecked => (t.changed_ink, t.changed_bg) };
        let worst = if j.checks.iter().any(|c| c.say == Say::Fail) { Say::Fail } else if j.checks.iter().any(|c| c.say == Say::NotChecked) { Say::NotChecked } else { Say::Pass };
        let head = if late { "Changed since this result. Press Solve again.".to_string() } else { match worst { Say::Pass => "Every limit holds".into(), Say::Fail => "A limit is crossed".into(), Say::NotChecked => "Not everything could be checked".to_string() } };
        let (ink, bg) = if late { (t.changed_ink, t.changed_bg) } else { tint(worst) };
        let settled = j.check("the stress has come to rest").is_some_and(|c| c.say == Say::Pass);
        let big = |name: &str, value: String, open: bool| div().flex().items_baseline().gap_2().child(div().flex_1().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name.to_string())).child(div().text_size(px(scale::HEAD)).font_weight(FontWeight::SEMIBOLD).text_color(c(if open { t.changed_ink } else { t.ink })).child(value));
        let value = |n: &str| j.value_of(n);
        let looks = [Look::Setup, Look::Colors(Show::Stress), Look::Colors(Show::Bends)];
        let on = looks.iter().position(|l| *l == s.look).unwrap_or(0);
        let me = cx.entity().downgrade();
        let track = quarter_kit::pieces::text_segments(t, "stress-look", &["Setup", "Stress", "Deflection"], on, on as f32, 92., move |i, _, cx| _ = me.update(cx, |s, cx| s.stress_look(looks[i], cx)));
        let bent = s.bent;
        let rows = j.checks.iter().map(|k| {
            let (ink, bg) = tint(k.say);
            let word = match k.say { Say::Pass => "Pass", Say::Fail => "Fail", Say::NotChecked => "Not checked" };
            div().p_2().rounded(px(10.)).bg(c(bg)).text_color(c(ink)).text_size(px(scale::LABEL)).line_height(relative(1.45)).child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{word}: {}", k.name))).child(k.detail.clone())
        });
        shell
            .child(div().id("stress-results").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_2().p_3()
                .child(div().id("stress-verdict").debug_selector(|| "stress-verdict".into()).role(Role::Alert).aria_label(SharedString::from(head.clone())).p_3().rounded(px(16.)).bg(c(bg)).text_color(c(ink)).font_weight(FontWeight::SEMIBOLD).child(head))
                .child(track)
                .child(quarter_kit::reach(t, div().id("stress-bent")).role(Role::CheckBox).aria_label("Show it bent").aria_selected(bent).flex().items_center().gap_1p5().h(px(24.)).cursor_pointer().text_size(px(scale::LABEL)).text_color(c(t.ink_2))
                    .child(icon(if bent { "eye" } else { "eye-off" }, 13., c(if bent { t.action } else { t.ink_3 }))).child(if bent { format!("Shown bent, {} times as far as it is", number(done.enlarged())) } else { "Shown as it is without the load".to_string() })
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(x) = &mut s.stress {
                            x.bent = !x.bent;
                            x.dress(cx);
                        }
                        cx.notify();
                    })))
                .children(s.read.clone().map(|r| div().debug_selector(|| "stress-read".into()).p_2().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).text_size(px(scale::LABEL)).child(r)))
                .child(div().flex().flex_col().gap_1().when(late, |d| d.opacity(0.4))
                    .children(value(STRESS).map(|v| big("Largest von Mises stress", format!("{} MPa", three(v)), !settled)))
                    .children(value(FACTOR).map(|v| big("Safety factor against yield", three(v), !settled)))
                    .children(value(BENDS).map(|v| big("Largest deflection", format!("{} mm", three(v)), false))))
                .child(div().flex().flex_col().gap_1p5().when(late, |d| d.opacity(0.4)).children(rows))
                .child(small_title(t, "Three meshes")).children(done.levels.iter().map(|l| div().flex().gap_2().text_size(px(scale::LABEL)).child(div().flex_1().text_color(c(t.ink_3)).child(format!("{} elements", l.elements))).child(format!("{} MPa", three(l.stress))).child(div().text_color(c(t.ink_2)).child(format!("{} mm", three(l.bends))))))
                .child(small_title(t, "What to know")).children(j.lines.iter().skip(s.puts.len()).chain(&j.notes).map(|l| words(l.clone())))
                .child(words(format!("Worked out in {} s.", three(done.took)))))
            .child(div().flex().flex_none().flex_wrap().gap_2().p_3()
                .child(button(t, "stress-report", "Save report…", Some("download"), Kind::Primary, cx.listener(|s, _, _, cx| s.stress_save(true, cx))))
                .child(button(t, "stress-setup", "Save setup…", Some("save"), Kind::Quiet, cx.listener(|s, _, _, cx| s.stress_save(false, cx))))
                .child(button(t, "stress-text", "Open as text", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| if let Some(text) = s.stress.as_ref().map(|x| x.text(cx)) { s.written_stress(text, cx) }))))
    }
}

/// What is done to a face, before it has its boxes.
enum Given {
    Hold([bool; 3]),
    Force([String; 3]),
    Pressure(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    /// The way of an engineer with a file: open it, press the four screw holes and the hole of the arm, type the force, solve, look at both colors, read a place, save the report.
    #[gpui::test]
    fn a_step_file_goes_from_faces_to_colors_to_a_report(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-stress-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bracket.step");
        std::fs::write(&file, statics::sample::L_BRACKET).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.stress_open(&file, cx));
        cx.run_until_parked();
        let press = |words: &str, tool: Tool, cx: &mut gpui::VisualTestContext| s.update(cx, |s, cx| {
            let l = s.stress.as_ref().unwrap().looked.clone().expect("the part was read");
            let face = l.named(0, words).unwrap()[0];
            s.stress.as_mut().unwrap().tool = tool;
            s.stress_press(Some(l.found[face].tri[0]), [0.; 3], cx);
        });
        // Nothing holds it yet, and that is said.
        s.update(cx, |s, cx| s.stress_solve(cx));
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.contains("Nothing holds the part"))));
        for w in ["hole x 38 68", "hole x 12 68", "hole x 38 32", "hole x 12 32"] {
            press(w, Tool::Hold, cx);
        }
        // Pressed twice it is let go again.
        press("face z 80", Tool::Hold, cx);
        press("face z 80", Tool::Hold, cx);
        press("hole z 52 25", Tool::Force, cx);
        s.update(cx, |s, cx| {
            assert_eq!(s.stress.as_ref().unwrap().puts.len(), 5);
            let How::Force(v) = &s.stress.as_ref().unwrap().puts[4].how else { panic!("a force") };
            v[2].clone().update(cx, |i, cx| i.set("-1000", cx));
            s.stress_solve(cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("stress-verdict").is_some() && cx.debug_bounds("stress-scale").is_some(), "{:?}", s.read_with(cx, |s, _| s.stress.as_ref().unwrap().answer.as_ref().map(|a| a.done.as_ref().err().cloned())));
        s.update(cx, |s, cx| {
            let x = s.stress.as_ref().unwrap();
            assert!(x.look == Look::Colors(Show::Stress) && !x.late(cx));
            s.stress_look(Look::Colors(Show::Bends), cx);
            s.stress_press(Some(40), [0.; 3], cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("stress-read").is_some());
        let out = dir.join("report.html");
        s.update(cx, |s, cx| s.stress_save_to(true, out.clone(), cx));
        cx.run_until_parked();
        let page = std::fs::read_to_string(&out).expect("the report was written");
        assert!(page.contains("hold = hole x 38 68") && page.contains("force 0 0 -1000 N") && page.contains("image/png"));
        // The file is written again: the result is of the part before, and no report is made of it.
        std::fs::write(&file, [statics::sample::L_BRACKET, &b"\n"[..]].concat()).unwrap();
        s.update(cx, |s, cx| s.stress_save_to(true, dir.join("before.html"), cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, cx| s.stress.as_ref().unwrap().late(cx) && s.notice.as_ref().is_some_and(|n| n.0.contains("Press Solve first"))));
        assert!(!dir.join("before.html").exists());
        // The setup is a page that Statics opens again.
        let setup = dir.join("setup.partstress");
        s.update(cx, |s, cx| s.stress_save_to(false, setup.clone(), cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| assert!(s.written_open(&setup, cx)));
        // A changed number makes the result old, and an old result is not saved.
        s.update(cx, |s, cx| {
            s.stress.as_mut().unwrap().material = 0;
            assert!(s.stress.as_ref().unwrap().late(cx));
            s.stress_save_to(true, dir.join("late.html"), cx);
            assert!(s.notice.as_ref().is_some_and(|n| n.0.contains("Press Solve first")));
        });
        assert!(!dir.join("late.html").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[gpui::test]
    fn the_example_is_solved_with_one_press_and_a_file_that_is_no_step_is_refused(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.go_to(Page::Stress, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("stress-none").is_some());
        s.update(cx, |s, cx| s.stress_open(Path::new("part.stl"), cx));
        assert!(s.read_with(cx, |s, _| s.stress.is_none() && s.notice.as_ref().is_some_and(|n| n.0.contains("not a STEP file"))));
        s.update(cx, |s, cx| s.stress_sample(cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.stress.as_ref().unwrap().solved().is_some()), "the example has an answer");
        assert!(cx.debug_bounds("stress-verdict").is_some());
    }
}
