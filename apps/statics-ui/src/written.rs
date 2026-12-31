//! The calculations that are kept as a page of text, on the Calculations page: an example of each opens, a person changes its lines, and
//! Calculate shows the results beside it. The engines are those of the command line (`statics::worksheets`). Each kind keeps its own page while
//! the app runs, so another one can be looked at in between.

use std::path::{Path, PathBuf};

use gpui::{Context, Div, Entity, FontWeight, Role, SharedString, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::area::{Area, AreaEvent, Tongue};
use quarter_kit::disk::Watch;
use quarter_kit::drafts::{Work, unfiled};
use quarter_kit::work::{self, Signal};
use quarter_kit::{Kind, button, c, icon, small_title};
use statics::margins::Say;
use statics::worksheets::{self, Answer, PAGES};

use crate::state::{Page, Statics, name_of};

/// A page of text that is open.
pub struct Written {
    /// Its place in [`PAGES`].
    kind: usize,
    path: Option<PathBuf>,
    watch: Watch,
    pub area: Entity<Area>,
    /// The text as it was opened or saved, and the one that the answer is of.
    base: String,
    of: String,
    answer: Option<Answer>,
}

/// The name under which a page in no file is kept for a crash.
fn kept(kind: usize) -> PathBuf {
    unfiled(&format!("calculation {}", PAGES[kind].id))
}

impl Statics {
    fn written_at(&self, kind: usize) -> Option<&Written> {
        self.written.iter().find(|w| w.kind == kind)
    }

    fn written_mut(&mut self, kind: usize) -> Option<&mut Written> {
        self.written.iter_mut().find(|w| w.kind == kind)
    }

    /// The page of this kind: the one that is open already, else its example.
    pub fn written_show(&mut self, kind: usize, cx: &mut Context<Self>) {
        (self.page, self.vn_on, self.written_on, self.open_choice) = (Page::Sums, false, Some(kind), None);
        if self.written_at(kind).is_none() {
            self.written_put(kind, None, PAGES[kind].example.to_string(), None, cx);
        }
        cx.notify();
    }

    /// `was`: the text on disk, when `text` is one that was not saved.
    fn written_put(&mut self, kind: usize, path: Option<PathBuf>, text: String, was: Option<String>, cx: &mut Context<Self>) {
        // As the box holds it.
        let text = text.replace("\r\n", "\n");
        let theme = self.theme.clone();
        let area = cx.new(|cx| Area::new(&text, "", Tongue::Plain, theme, cx));
        cx.subscribe(&area, move |s: &mut Self, _, e, cx| match e {
            AreaEvent::Changed => cx.notify(),
            AreaEvent::Run => s.written_run(kind, cx),
        })
        .detach();
        self.written.retain(|w| w.kind != kind);
        let watch = path.as_deref().map(Watch::of).unwrap_or_default();
        self.written.push(Written { kind, path, watch, area, base: was.unwrap_or(text), of: String::new(), answer: None });
        self.written_run(kind, cx);
    }

    /// The page of text of the stress of a part, as the Stress page would ask for it.
    pub fn written_stress(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(kind) = PAGES.iter().position(|p| p.id == "part-stress") else { return };
        if self.written_dirty(kind, cx) {
            (self.page, self.vn_on, self.written_on) = (Page::Sums, false, Some(kind));
            return self.say(format!("The page \"{}\" has changes that are not saved. Save it or go back first.", PAGES[kind].name), false, cx);
        }
        self.written_put(kind, None, text, Some(PAGES[kind].example.replace("\r\n", "\n")), cx);
        (self.page, self.vn_on, self.written_on, self.notice) = (Page::Sums, false, Some(kind), None);
        cx.notify();
    }

    /// Opens a file that begins with the first line of one of the pages. False: it is none of them, and nothing was said.
    pub fn written_open(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        const MOST: u64 = 1 << 20;
        let Ok(bytes) = quarter_kit::disk::read_whole(path, MOST) else { return false };
        let Ok(text) = String::from_utf8(bytes) else { return false };
        let text = text.trim_start_matches('\u{feff}').to_string();
        let Some(kind) = worksheets::of_text(&text, self.written_on) else { return false };
        if self.written_dirty(kind, cx) {
            (self.page, self.vn_on, self.written_on) = (Page::Sums, false, Some(kind));
            self.say(format!("{} was not opened: the page \"{}\" has changes that are not saved. Save it or press Back to the example first.", name_of(path), PAGES[kind].name), false, cx);
            return true;
        }
        self.remember(path);
        self.written_put(kind, Some(path.to_path_buf()), text, None, cx);
        (self.page, self.vn_on, self.written_on, self.notice) = (Page::Sums, false, Some(kind), None);
        cx.notify();
        true
    }

    fn written_dirty(&self, kind: usize, cx: &gpui::App) -> bool {
        self.written_at(kind).is_some_and(|w| w.area.read(cx).text() != w.base)
    }

    /// The first page with changes that are in no file.
    pub fn written_unsaved(&self, cx: &gpui::App) -> Option<usize> {
        self.written.iter().map(|w| w.kind).find(|k| self.written_dirty(*k, cx))
    }

    pub fn written_work(&self, cx: &gpui::App) -> Vec<Work> {
        self.written.iter().filter(|w| w.area.read(cx).text() != w.base).map(|w| Work { file: w.path.clone().unwrap_or_else(|| kept(w.kind)), text: w.area.read(cx).text().to_string(), was: if w.path.is_some() { w.base.clone() } else { String::new() } }).collect()
    }

    /// After a crash: the pages that were in no file come back. Their names, for the word on it.
    pub fn written_left(&mut self, cx: &mut Context<Self>) -> Vec<&'static str> {
        let mut back = vec![];
        for (kind, page) in PAGES.iter().enumerate() {
            if self.drafts.look(&kept(kind), "").is_none() {
                continue;
            }
            let Some(d) = self.drafts.find(&kept(kind), "") else { continue };
            self.written_put(kind, None, d.text, Some(page.example.replace("\r\n", "\n")), cx);
            back.push(page.name);
        }
        back
    }

    fn written_run(&mut self, kind: usize, cx: &mut Context<Self>) {
        let Some(w) = self.written_at(kind) else { return };
        let (text, path) = (w.area.read(cx).text().to_string(), w.path.clone());
        let given = text.clone();
        work::run(self, |s| &mut s.writing, "Calculating", cx, move |_: &Signal| worksheets::work(&PAGES[kind], &given, path.as_deref()), move |s, answer, cx| {
            if let Some(w) = s.written_mut(kind) {
                (w.of, w.answer) = (text, Some(answer));
            }
            cx.notify();
        });
        cx.notify();
    }

    /// The example again, or the file as it was saved. What was typed is one step back in the box.
    fn written_back(&mut self, kind: usize, cx: &mut Context<Self>) {
        let Some(w) = self.written_mut(kind) else { return };
        let (area, base) = (w.area.clone(), w.base.clone());
        area.update(cx, |a, cx| a.set(&base, cx));
        self.written_run(kind, cx);
    }

    pub fn written_save(&mut self, kind: usize, cx: &mut Context<Self>) {
        let Some(w) = self.written_at(kind) else { return };
        if let Some(f) = w.path.clone() {
            return self.written_save_to(kind, &f, cx);
        }
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(None), Some(&format!("{}.{}", PAGES[kind].id, ending(kind))));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, ending(kind));
                quarter_kit::save::used(&f);
                this.update(cx, |s, cx| {
                    if let Some(w) = s.written_mut(kind) {
                        // The dialog asked before it writes over a file that is there.
                        w.watch = Watch::of(&f);
                    }
                    s.written_save_to(kind, &f, cx);
                }).ok();
            }
        })
        .detach();
    }

    pub fn written_save_to(&mut self, kind: usize, f: &Path, cx: &mut Context<Self>) {
        let Some(w) = self.written_mut(kind) else { return };
        let text = w.area.read(cx).text().to_string();
        if !w.watch.may_write(f) {
            return self.say(quarter_kit::disk::CHANGED, false, cx);
        }
        if let Err(e) = statics::shop::replace(f, text.as_bytes()) {
            return self.say(format!("Not saved: {}: {e}.", name_of(f)), false, cx);
        }
        w.watch.set(Some(f));
        let before = w.path.replace(f.to_path_buf());
        w.base = text;
        self.drafts.done(&before.unwrap_or_else(|| kept(kind)));
        self.remember(f);
        self.say(format!("Saved {}.", name_of(f)), true, cx);
    }

    /// The results as a page to print, or the drawing that the calculation makes. Only of what is on screen: results of an older text are not saved.
    fn written_export(&mut self, kind: usize, drawing: bool, cx: &mut Context<Self>) {
        let Some(w) = self.written_at(kind) else { return };
        let text = w.area.read(cx).text().to_string();
        let Some(answer) = w.answer.clone().filter(|_| w.of == text) else { return self.say("Not saved: the page has changed since these results. Press Calculate first.", false, cx) };
        let page = &PAGES[kind];
        let ending = if drawing { worksheets::drawing(page).map_or("dxf", |d| d.1) } else { "html" };
        let path = w.path.clone();
        let name = path.as_deref().map_or_else(|| page.name.to_string(), name_of);
        let stem = path.as_deref().and_then(Path::file_stem).map_or_else(|| page.id.to_string(), |s| s.to_string_lossy().into_owned());
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(path.as_deref().and_then(Path::parent)), Some(&format!("{stem}.{ending}")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, ending);
                quarter_kit::save::used(&f);
                let bytes = if drawing { worksheets::draw(page, &text, path.as_deref()) } else { Ok(worksheets::html(page, &name, &text, &answer).into_bytes()) };
                let said = bytes.and_then(|b| statics::shop::replace(&f, &b).map_err(|e| e.to_string()));
                this.update(cx, |s, cx| match said {
                    Ok(()) => {
                        let told = format!("Saved {}.", f.display());
                        quarter_kit::report::saved_as(&told, &f);
                        s.say(told, true, cx);
                    }
                    Err(e) => s.say(format!("Not saved: {}.", e.trim_end_matches('.')), false, cx),
                }).ok();
            }
        })
        .detach();
    }

    // ---------- how it looks

    /// The pages under the list of calculations, by their groups.
    pub fn written_list(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let mut list = div().flex().flex_col().flex_none();
        let mut group = "";
        for (i, p) in PAGES.iter().enumerate() {
            if p.group != group {
                group = p.group;
                list = list.child(div().px_1p5().pt_3().pb_1p5().child(small_title(t, group)));
            }
            let on = self.written_on == Some(i);
            list = list.child(quarter_kit::reach(t, div().id(("written", i))).role(Role::Button).aria_label(p.name).aria_selected(on).flex().flex_none().items_center().gap_2().min_h(px(30.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(icon("file-text", 14., c(if on { t.ink } else { t.ink_3 }))).child(div().flex_1().min_w_0().child(p.name))
                .on_click(cx.listener(move |s, _, _, cx| s.written_show(i, cx))));
        }
        list
    }

    pub fn written_page(&self, kind: usize, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let page = &PAGES[kind];
        let Some(w) = self.written_at(kind) else { return div() };
        let text = w.area.read(cx).text();
        let (dirty, late) = (text != w.base, w.answer.is_some() && w.of != text);
        let place = match &w.path { Some(f) => name_of(f), None => "The example, in no file yet".to_string() };
        let head = div().flex().flex_col().flex_none().gap_2().p_4()
            .child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(page.name))
            .child(div().text_color(c(t.ink_2)).line_height(relative(1.4)).child(page.about))
            .child(div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(format!("{place}{}. Change a line and press Calculate or Ctrl+Enter.", if dirty { ", changed" } else { "" })))
            .child(div().flex().flex_wrap().gap_2()
                .child(button(t, "written-run", "Calculate", Some("play"), Kind::Primary, cx.listener(move |s, _, _, cx| s.written_run(kind, cx))))
                .child(button(t, "written-open", "Open…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_open(cx))))
                .child(button(t, "written-save", "Save", Some("save"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.written_save(kind, cx))))
                .when(dirty, |d| d.child(button(t, "written-back", if w.path.is_some() { "Back to the saved one" } else { "Back to the example" }, Some("undo-2"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.written_back(kind, cx))))));
        let left = quarter_kit::dock::region(t).flex().flex_col().flex_1().min_w_0().min_h_0().child(head)
            .child(div().id("written-text").flex_1().min_h_0().mx_4().mb_4().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).overflow_scroll().child(w.area.clone()));
        let tint = |s: Option<Say>| match s {
            Some(Say::Pass) => Some((t.added_ink, t.added_bg)),
            Some(Say::Fail) => Some((t.removed_ink, t.removed_bg)),
            Some(Say::NotChecked) => Some((t.changed_ink, t.changed_bg)),
            None => None,
        };
        let running = self.writing.is_some();
        let body = match &w.answer {
            None => div().p_4().text_color(c(t.ink_2)).child(if running { "Calculating" } else { "Press Calculate." }),
            Some(a) => {
                let (ink, bg) = tint(Some(a.worst())).unwrap_or((t.ink, t.surface));
                let result = if late { "Changed since these results. Press Calculate.".to_string() } else { a.result() };
                div().flex().flex_col().gap_2().p_4()
                    .child(div().id("written-result").debug_selector(|| "written-result".into()).role(Role::Alert).aria_label(SharedString::from(result.clone())).p_3().rounded(px(16.)).font_weight(FontWeight::SEMIBOLD).map(|d| if late { d.bg(c(t.changed_bg)).text_color(c(t.changed_ink)) } else { d.bg(c(bg)).text_color(c(ink)) }).child(result))
                    .children(a.refused.as_ref().map(|why| div().child(why.clone())))
                    .child(div().flex().flex_col().when(late, |d| d.opacity(0.4)).children(a.lines.iter().enumerate().map(|(i, (say, l))| {
                        let look = tint(*say);
                        div().id(("written-row", i)).role(Role::ListItem).aria_label(SharedString::from(l.clone())).px_2().py_1().rounded(px(8.)).text_size(px(quarter_kit::scale::LABEL)).line_height(relative(1.4))
                            .when_some(look, |d, (ink, bg)| d.bg(c(bg)).text_color(c(ink))).when(look.is_none(), |d| d.text_color(c(t.ink_2))).child(l.trim().to_string())
                    })))
            }
        };
        let results = quarter_kit::dock::region(t).flex().flex_col().flex_1().min_w_0().min_h_0()
            .child(div().flex().flex_none().flex_wrap().items_center().gap_2().px_4().pt_4().child(div().flex_1().child(small_title(t, "Results")))
                .children(worksheets::drawing(page).map(|d| button(t, "written-draw", format!("Save {}…", d.1.to_uppercase()), None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.written_export(kind, true, cx)))))
                .child(button(t, "written-report", "Save report…", Some("download"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.written_export(kind, false, cx)))))
            .child(div().id("written-results").flex_1().min_h_0().overflow_y_scroll().follows_focus().child(body));
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(left).child(results)
    }
}

/// The ending that a page is saved with. Any other one opens too.
fn ending(kind: usize) -> &'static str {
    match PAGES[kind].id {
        "structure" | "structure-modes" | "wing-structure" => "structure",
        "mill-certificate" => "mill",
        "shaft-details" => "shaftdetails",
        "part-stress" => "partstress",
        id => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    fn kind(id: &str) -> usize {
        PAGES.iter().position(|p| p.id == id).unwrap()
    }

    /// The worksheet opens with its example worked out. A changed line makes the results old until Calculate, and then the failed limit holds.
    #[gpui::test]
    fn a_worksheet_is_changed_and_calculated(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let k = kind("formula");
        s.update(cx, |s, cx| s.written_show(k, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("written-result").is_some());
        let result = |s: &Entity<Statics>, cx: &mut gpui::VisualTestContext| s.read_with(cx, |s, _| s.written_at(k).unwrap().answer.as_ref().unwrap().result());
        assert_eq!(result(&s, cx), "1 passed, 1 failed, 0 not checked");
        s.update(cx, |s, cx| {
            let area = s.written_at(k).unwrap().area.clone();
            let text = area.read(cx).text().replace("shear <= 4 MPa", "shear <= 6 MPa");
            area.update(cx, |a, cx| a.set(&text, cx));
            assert_eq!(s.written_unsaved(cx), Some(k));
            assert_eq!(s.written_work(cx).len(), 1);
            s.written_export(k, false, cx);
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("Press Calculate first")));
            s.written_run(k, cx);
        });
        cx.run_until_parked();
        assert_eq!(result(&s, cx), "2 passed, 0 failed, 0 not checked");
    }

    #[gpui::test]
    fn a_page_is_saved_and_opened_again_by_its_first_line(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("statics-written-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (k, f) = (kind("flat"), dir.join("tray.txt"));
        s.update(cx, |s, cx| {
            s.written_show(k, cx);
            s.written_mut(k).unwrap().watch = Watch::of(&f);
            s.written_save_to(k, &f, cx);
            assert!(s.notice.as_ref().is_some_and(|n| n.1), "{:?}", s.notice);
            s.written.clear();
            (s.written_on, s.page) = (None, Page::Home);
            s.open(f.clone(), cx);
            assert!(s.page == Page::Sums && s.written_on == Some(k) && s.written_unsaved(cx).is_none());
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
