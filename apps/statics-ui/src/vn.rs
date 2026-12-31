//! The V-n diagram in the window (row 197): a .vn file is opened from the Calculations page, drawn from the engine's one layout
//! (the same that the SVG draws), with every check of the command line under it. A file that is refused draws nothing.

use std::path::{Path, PathBuf};

use gpui::{AnyElement, Bounds, Context, FontWeight, PathBuilder, Pixels, Role, Window, canvas, div, point, prelude::*, px};
use quarter_kit::FollowsFocus;
use quarter_kit::{Kind, button, c, icon, scale, small_title};
use quarter_report::sha256;
use quarter_shell::theme::Theme;
use statics::vn::{self, Diagram, Ink, Plot, Side};

use crate::state::{Behind, Next, Page, Statics, name_of, opens, shut};

/// What is open on the V-n page: the file, and its diagram or the reason it was not drawn.
pub struct Shown {
    pub name: String,
    pub path: Option<PathBuf>,
    pub got: Result<Diagram, String>,
    /// The file as it was when it was read, and the sum of what was read.
    pub behind: Behind,
    sum: String,
}

/// Which diagram it is: its file, and the sum of what was read from that.
type Which = Option<(Option<PathBuf>, String)>;

/// The size of the drawing in the window, in points, when there is room for it.
pub const WIDE: f32 = 760.;
pub const HIGH: f32 = 440.;
/// What the window holds beside the drawing: the rail 44, the page's room 16, the list of calculations 224, the gap 8, the
/// drawing's margins 32, and 16 for a scroll bar.
const BESIDE: f32 = 340.;
/// The drawing is never narrower than this.
const NARROWEST: f32 = 480.;

/// How wide the drawing is in a window this wide: all of its room, up to its whole size.
pub fn drawing_wide(window: f32) -> f32 {
    (window - BESIDE).clamp(NARROWEST, WIDE)
}

/// The name of the example: it is made up.
pub const EXAMPLE: &str = "made-up light aircraft.vn";

fn ink(t: &Theme, i: Ink) -> gpui::Hsla {
    c(match i {
        Ink::Axis => t.ink_2,
        Ink::Grid => t.line,
        Ink::Edge => t.action,
        Ink::Speed => t.ink_3,
        Ink::Gust => t.changed_edge,
        Ink::Pass => t.added_edge,
        Ink::Fail => t.removed_edge,
        Ink::Open => t.changed_ink,
    })
}

impl Statics {
    pub fn ask_vn(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                this.update(cx, |s, cx| p.into_iter().next().into_iter().for_each(|f| s.open_vn(&f, cx))).ok();
            }
        })
        .detach();
    }

    /// Opens a V-n file. One that is cut, wrong or too large is not drawn: the page says why, and no earlier diagram stays.
    pub fn open_vn(&mut self, f: &Path, cx: &mut Context<Self>) {
        const MOST: u64 = 1 << 20;
        // Looked at before it is read: a change in between is then seen as one.
        let (name, mut behind) = (name_of(f), Behind::of([f]));
        let read = match std::fs::metadata(f) {
            Ok(m) if m.len() > MOST => Err(format!("{name}: it is over 1 MB, too large for a V-n file.")),
            _ => std::fs::read(f).map_err(|e| {
                behind.retry = shut(&e);
                format!("{name}: {e}")
            }),
        };
        let sum = read.as_ref().map(|b| sha256(b)).unwrap_or_default();
        let got = read.and_then(|b| vn::read(&name, &String::from_utf8_lossy(&b), None));
        self.show_vn(name, Some(f.to_path_buf()), got, behind, sum, cx);
    }

    /// Draws the file as it is now, when it was written again since it was read. The page that is in front stays.
    pub fn vn_wake(&mut self, cx: &mut Context<Self>) {
        self.vn_files(true, cx);
    }

    /// Looks at the file of the diagram. When it changed, the diagram is not shown any more, and it is drawn again as soon as
    /// nobody is writing the file. `now` does not wait for that.
    pub fn vn_files(&mut self, now: bool, cx: &mut Context<Self>) {
        let Some(v) = &mut self.vn else { return };
        let Some(f) = v.path.clone() else { return };
        match v.behind.look(now) {
            Next::Same if !(v.behind.retry && opens(&f)) => return,
            Next::Wait => return cx.notify(),
            _ => {}
        }
        let (name, page, on, choice, said) = (v.name.clone(), self.page, self.vn_on, self.open_choice, self.notice.take());
        let written = self.written_on;
        self.open_vn(&f, cx);
        (self.page, self.vn_on, self.open_choice, self.written_on) = (page, on, choice, written);
        // Nothing is said of it on another page: the diagram, or why there is none, is there when this one comes to the front.
        if page != Page::Sums || !on {
            self.notice = said;
        } else if self.vn.as_ref().is_some_and(|v| v.got.is_ok()) {
            self.say(format!("{name} changed on disk. Its diagram was drawn again."), true, cx);
        }
        cx.notify();
    }

    /// The example of the Calculations page.
    pub fn sample_vn(&mut self, cx: &mut Context<Self>) {
        self.show_vn(EXAMPLE.into(), None, vn::read(EXAMPLE, vn::EXAMPLE, None), Behind::default(), String::new(), cx);
    }

    fn show_vn(&mut self, name: String, path: Option<PathBuf>, got: Result<Diagram, String>, behind: Behind, sum: String, cx: &mut Context<Self>) {
        let refused = got.as_ref().err().map(|e| e.strip_prefix(&format!("{name}: ")).unwrap_or(e).to_string());
        if let (None, Some(p)) = (&refused, &path) {
            self.remember(p);
        }
        self.vn = Some(Shown { name: name.clone(), path, got, behind, sum });
        (self.page, self.vn_on, self.written_on, self.open_choice) = (Page::Sums, true, None, None);
        match refused {
            Some(why) => self.say(format!("{name} was not drawn. {why}"), false, cx),
            None => {
                self.notice = None;
                cx.notify();
            }
        }
    }

    fn vn_which(&self) -> Which {
        self.vn.as_ref().map(|v| (v.path.clone(), v.sum.clone()))
    }

    /// The last look before the diagram is written. When it is another one than that which was seen, that is said, and nothing is
    /// to be written.
    fn vn_moved(&mut self, seen: &Which, cx: &mut Context<Self>) -> bool {
        self.vn_files(true, cx);
        if self.vn_which() == *seen {
            return false;
        }
        let Some(v) = &self.vn else { return false };
        let why = match &v.got {
            _ if seen.as_ref().is_none_or(|s| s.0 != v.path) => "Not saved: another V-n diagram is open now. Look at it, then save again.".to_string(),
            Ok(_) => format!("Not saved: {} changed on disk since this diagram. It was drawn again. Look at it now, then save again.", v.name),
            Err(e) => format!("Not saved: {} changed on disk since this diagram, and it cannot be drawn now. {e}", v.name),
        };
        self.say(why, false, cx);
        true
    }

    /// Saves the drawing as an SVG, next to the V-n file.
    pub fn vn_save(&mut self, cx: &mut Context<Self>) {
        let seen = self.vn_which();
        if self.vn_moved(&seen, cx) {
            return;
        }
        let Some(Shown { got: Ok(_), path, name, .. }) = &self.vn else { return self.say("Nothing to save: no V-n diagram is drawn.", false, cx) };
        let folder = quarter_kit::save::dir(path.as_deref().and_then(Path::parent));
        let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let rx = cx.prompt_for_new_path(&folder, Some(&format!("{stem} V-n.svg")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                this.update(cx, |s, cx| {
                    quarter_kit::save::used(&p);
                    // The file may have been written again while the dialog was open.
                    if !s.vn_moved(&seen, cx) {
                        s.vn_save_to(&quarter_kit::save::with_extension(p, "svg"), cx)
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    pub fn vn_save_to(&mut self, f: &Path, cx: &mut Context<Self>) {
        let seen = self.vn_which();
        if self.vn_moved(&seen, cx) {
            return;
        }
        let Some(Shown { got: Ok(d), .. }) = &self.vn else { return self.say("Nothing to save: no V-n diagram is drawn.", false, cx) };
        match std::fs::write(f, vn::svg(d)) {
            Ok(()) => self.say(format!("Saved as {}.", f.display()), true, cx),
            Err(e) => self.say(format!("{} was not written: {e}", f.display()), false, cx),
        }
    }

    /// The page at the right of the list of calculations, when V-n diagram is chosen there.
    pub fn vn_page(&self, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        let region = quarter_kit::dock::region(t).id("vn").debug_selector(|| "vn".into()).flex().flex_col().flex_1().min_w_0().min_h_0().overflow_y_scroll().follows_focus();
        let open = || button(t, "vn-open", "Open V-n file…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_vn(cx)));
        let example = || button(t, "vn-example", "Open the example", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample_vn(cx)));
        let Some(shown) = &self.vn else {
            return region.child(quarter_kit::message(t, "equal", "V-n diagram", &["Open a .vn file: the wing loading, CLmax up and down, the limit load factors, VA, VC and VD, and if you like the gust group and flight points. The diagram is drawn from it, and each point is marked PASS or FAIL with its margin.".into(), vn::NOTE.into()], Some(div().flex().gap_2().child(open()).child(example()).into_any_element()))).into_any_element();
        };
        // The diagram of a file that changed is not shown: its words would pass for those of now.
        let got = match &shown.behind.held { Some(w) => Err(w), None => shown.got.as_ref() };
        let drawn = got.is_ok();
        let head = div().flex().flex_none().items_center().gap_2().p_4()
            .child(div().flex_1().min_w_0().child(div().text_size(px(scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child("V-n diagram")).child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).truncate().child(shown.name.clone())))
            .child(open())
            .child(example())
            .when(drawn, |d| d.child(button(t, "vn-save", "Save drawing (SVG)…", Some("download"), Kind::Quiet, cx.listener(|s, _, _, cx| s.vn_save(cx)))));
        match got {
            Err(e) => region.child(head).child(
                div().id("vn-refused").role(Role::Alert).aria_label(format!("Not drawn. {e}")).flex().items_start().gap_2().mx_4().p_3().rounded(px(16.)).bg(c(t.changed_bg))
                    .child(icon("alert", 16., c(t.changed_edge)))
                    .child(div().flex_1().child(div().font_weight(FontWeight::SEMIBOLD).text_color(c(t.changed_ink)).child("Not drawn")).child(e.clone())),
            ).into_any_element(),
            Ok(d) => {
                let words: Vec<String> = d.text().lines().map(String::from).collect();
                region.child(head).child(self.vn_drawing(d, &shown.name)).child(
                    div().flex().flex_col().flex_none().p_4().gap_1().child(small_title(t, "What was checked")).children(words.into_iter().enumerate().map(|(i, l)| {
                        let tint = if l.starts_with("[PASS]") { Some(Ink::Pass) } else if l.starts_with("[FAIL]") { Some(Ink::Fail) } else if l.starts_with("[Not checked]") { Some(Ink::Open) } else { None };
                        div().id(("vn-row", i)).role(Role::ListItem).aria_label(l.clone()).flex().items_start().gap_2().px_2().py_1().rounded(px(8.)).when(i % 2 == 1, |d| d.bg(c(t.surface_sunken)))
                            .text_size(px(scale::LABEL)).when_some(tint, |d, k| d.text_color(ink(t, k))).when(tint.is_none(), |d| d.text_color(c(t.ink_2))).child(l)
                    })),
                ).into_any_element()
            }
        }
    }

    fn vn_drawing(&self, d: &Diagram, name: &str) -> AnyElement {
        let t = self.theme.clone();
        // The drawing is laid out for the room the window has, so its right side is never cut off.
        let wide = drawing_wide(self.wide);
        let plot = vn::plot(d, wide as f64, HIGH as f64);
        let words: Vec<AnyElement> = plot.labels.iter().enumerate().map(|(i, l)| {
            let w = div().id(("vn-label", i)).debug_selector(move || format!("vn-word-{i}")).role(Role::ListItem).aria_label(l.text.clone()).absolute().top(px(l.y as f32 - 12.)).whitespace_nowrap().text_size(px(scale::NOTE)).text_color(ink(&t, l.ink)).child(l.text.clone());
            let w = match l.side {
                Side::Start => w.left(px(l.x as f32)),
                Side::End => w.right(px(wide - l.x as f32)),
                Side::Middle => w.left(px(l.x as f32 - 110.)).w(px(220.)).text_center(),
            };
            w.into_any_element()
        }).collect();
        let theme = t.clone();
        div().id("vn-drawing").debug_selector(|| "vn-drawing".into()).role(Role::Image).aria_label(format!("V-n diagram of {name}")).relative().flex_none().mx_4().w(px(wide)).h(px(HIGH)).rounded(px(16.)).overflow_hidden().bg(c(t.surface_sunken))
            .child(canvas(|_, _, _| (), move |b, (), w, _| paint(&plot, &theme, b, w)).absolute().size_full())
            .children(words)
            .into_any_element()
    }
}

fn paint(p: &Plot, t: &Theme, b: Bounds<Pixels>, w: &mut Window) {
    let at = |x: f64, y: f64| b.origin + point(px(x as f32), px(y as f32));
    let soft = c(t.action).opacity(0.08);
    let mut fill = PathBuilder::fill();
    p.outline.iter().enumerate().for_each(|(i, q)| if i == 0 { fill.move_to(at(q.0, q.1)) } else { fill.line_to(at(q.0, q.1)) });
    fill.close();
    if let Ok(f) = fill.build() {
        w.paint_path(f, soft);
    }
    for l in &p.lines {
        let mut q = PathBuilder::stroke(px(if l.ink == Ink::Edge { 2. } else { 1. }));
        if l.dashed {
            q = q.dash_array(&[px(5.), px(4.)]);
        }
        l.at.iter().enumerate().for_each(|(i, s)| if i == 0 { q.move_to(at(s.0, s.1)) } else { q.line_to(at(s.0, s.1)) });
        if let Ok(q) = q.build() {
            w.paint_path(q, ink(t, l.ink));
        }
    }
    for s in &p.spots {
        let r = s.r as f32;
        w.paint_quad(gpui::fill(Bounds::centered_at(at(s.x, s.y), gpui::size(px(2. * r), px(2. * r))), ink(t, s.ink)).corner_radii(px(r)));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::state::{Page, Statics};

    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    /// The labels of the window with this name of id, in their order, read from its accessibility tree (a test cannot read pixels).
    fn labels(cx: &mut gpui::VisualTestContext, name: &str) -> Vec<String> {
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let json = cx.update(|w, _| w.debug_a11y_tree_json()).expect("an accessibility tree");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let mut rows: Vec<(usize, String)> = v["nodes"].as_object().expect("nodes").values().filter_map(|n| {
            let id = n["element_id"].as_str()?;
            Some((id.strip_prefix(&format!("NamedInteger(\"{name}\", "))?.trim_end_matches(')').parse().ok()?, n["aria"]["label"].as_str()?.to_string()))
        }).collect();
        rows.sort();
        rows.into_iter().map(|r| r.1).collect()
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statics-ui-vn-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The made-up light aircraft of the engine's tests, opened from a file as a person does (File, Open; the dialog is not driven).
    /// By hand (python3 apart from the app): Vs = sqrt(2 x 700 / (1.225 x 1.6)) = 26.73 m/s; the stall line meets 3.8 at 52.1 m/s and
    /// -1.5 at 41.4 m/s; the gust at cruise gives n 3.53 up and -1.53 down. The drawing labels each corner with its numbers, and each
    /// point with its word and margin: (60 m/s, 2.5) inside by 1.3 g, (30 m/s, 2) 0.74 g over the stall line.
    #[gpui::test]
    fn a_vn_file_is_drawn_with_its_corners_and_its_points_marked(cx: &mut gpui::TestAppContext) {
        let d = dir("draw");
        let f = d.join("light.vn");
        std::fs::write(&f, statics::vn::EXAMPLE).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(f.clone(), cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.page == Page::Sums && s.vn_on), "the Calculations page shows the V-n diagram");
        let drawn = labels(cx, "vn-label");
        for want in ["Vs 26.73 m/s, n 1", "A 52.1 m/s, n 3.8", "D 90 m/s, n 3.8", "E 90 m/s, n -1.5", "G 41.4 m/s, n -1.5", "Vs down 33.81 m/s, n -1", "VA 55 m/s", "VC 70 m/s", "VD 90 m/s",
            "point 1: PASS, margin 1.3 g", "point 2: FAIL, margin -0.74 g", "gust n 3.53 at VC: PASS, margin 0.2704 g", "gust n -1.53 at VC: FAIL, margin -0.02965 g", "gust n 2.626 at VD: PASS, margin 1.174 g", "gust n -0.6262 at VD: PASS, margin 0.8738 g"] {
            assert!(drawn.iter().any(|l| l == want), "{want} is not drawn: {drawn:#?}");
        }
        // Under it, every line that the command line prints, in its order.
        let (out, _, code) = statics::vn::cli(&[f.to_string_lossy().into_owned()]);
        assert_eq!(code, 3);
        assert_eq!(labels(cx, "vn-row"), out.lines().map(String::from).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The file was changed in a text editor while its diagram is open. The page that is in front stays.
    #[gpui::test]
    fn a_vn_file_that_was_changed_is_drawn_again(cx: &mut gpui::TestAppContext) {
        let d = dir("again");
        let f = d.join("light.vn");
        std::fs::write(&f, statics::vn::EXAMPLE).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(f.clone(), cx));
        std::fs::write(&f, statics::vn::EXAMPLE.replace("dive speed = 90 m/s", "dive speed = 90 m")).unwrap();
        s.update(cx, |s, cx| {
            s.page = Page::Home;
            s.vn_wake(cx);
            assert!(s.page == Page::Home && s.vn.as_ref().is_some_and(|v| v.got.is_err()), "the diagram is of the file before");
        });
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The file was changed while the window stayed in front. Going to the page is enough to see it as it is now.
    #[gpui::test]
    fn going_to_the_diagram_draws_a_changed_file_again(cx: &mut gpui::TestAppContext) {
        let d = dir("go");
        let f = d.join("light.vn");
        std::fs::write(&f, statics::vn::EXAMPLE).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(f.clone(), cx));
        std::fs::write(&f, statics::vn::EXAMPLE.replace("dive speed = 90 m/s", "dive speed = 90 m")).unwrap();
        s.update_in(cx, |s, w, cx| {
            s.page = Page::Home;
            s.command("view.sums", w, cx);
            assert!(s.page == Page::Sums && s.vn.as_ref().is_some_and(|v| v.got.is_err()), "the diagram is of the file before");
        });
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Without the gust group and points: no gust line is drawn, and the rows say Not checked with the reason.
    #[gpui::test]
    fn without_gusts_or_points_the_window_says_not_checked(cx: &mut gpui::TestAppContext) {
        let d = dir("open");
        let f = d.join("bare.vn");
        let bare: String = statics::vn::EXAMPLE.lines().filter(|l| !l.starts_with("density") && !l.starts_with("mean chord") && !l.starts_with("lift curve") && !l.starts_with("gust") && !l.starts_with("point")).map(|l| format!("{l}\n")).collect();
        std::fs::write(&f, bare).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(f.clone(), cx));
        let drawn = labels(cx, "vn-label");
        assert!(drawn.iter().any(|l| l == "A 52.1 m/s, n 3.8") && !drawn.iter().any(|l| l.starts_with("gust") || l.starts_with("point")), "{drawn:#?}");
        let rows = labels(cx, "vn-row");
        assert!(rows.iter().any(|r| r == "[Not checked] gust at the cruise speed, up: no gust group was typed (density, mean chord, lift curve slope, the two gust speeds)."), "{rows:#?}");
        assert!(rows.iter().any(|r| r.starts_with("[Not checked] flight points: none were typed")), "{rows:#?}");
        assert_eq!(rows.last().map(String::as_str), Some("Result: not checked"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A cut file and a wrong one draw nothing: no corner, no PASS, and the earlier diagram is gone. The page and the message say why.
    #[gpui::test]
    fn a_cut_or_wrong_file_draws_no_diagram(cx: &mut gpui::TestAppContext) {
        let d = dir("cut");
        let (good, cut, wrong) = (d.join("good.vn"), d.join("cut.vn"), d.join("wrong.vn"));
        std::fs::write(&good, statics::vn::EXAMPLE).unwrap();
        std::fs::write(&cut, &statics::vn::EXAMPLE[..statics::vn::EXAMPLE.len() - 20]).unwrap();
        std::fs::write(&wrong, statics::vn::EXAMPLE.replace("dive speed = 90 m/s", "dive speed = 90 m")).unwrap();
        let (s, cx) = window(cx);
        for (bad, says) in [(cut, "may be cut"), (wrong, "dive speed")] {
            s.update(cx, |s, cx| s.open(good.clone(), cx));
            assert!(!labels(cx, "vn-label").is_empty(), "the good file is drawn first");
            s.update(cx, |s, cx| s.open(bad.clone(), cx));
            assert_eq!(labels(cx, "vn-label"), Vec::<String>::new(), "{}: nothing is drawn", bad.display());
            assert_eq!(labels(cx, "vn-row"), Vec::<String>::new(), "{}: no row of checks", bad.display());
            let (notice, refused) = s.read_with(cx, |s, _| (s.notice.clone(), s.vn.as_ref().and_then(|v| v.got.as_ref().err().cloned())));
            assert!(notice.as_ref().is_some_and(|n| n.0.contains("was not drawn") && n.0.contains(says) && !n.1), "{notice:?}");
            assert!(refused.is_some_and(|e| e.contains(says)));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The review: at the smallest window (960 wide) the drawing stayed 760 wide in a page of about 668, so its right side, with
    /// VD and the corners there, was cut off. The layout is read (a test cannot read pixels): the drawing is inside its page.
    #[gpui::test]
    fn at_the_smallest_window_the_whole_drawing_is_in_its_page(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        for wide in [960., 1100., 1360.] {
            cx.simulate_resize(gpui::size(gpui::px(wide), gpui::px(600.)));
            s.update(cx, |s, cx| s.sample_vn(cx));
            cx.run_until_parked();
            cx.update(|w, _| w.refresh());
            cx.run_until_parked();
            let (page, drawing) = (cx.debug_bounds("vn").expect("the page is laid out"), cx.debug_bounds("vn-drawing").expect("the drawing is laid out"));
            assert!(drawing.left() >= page.left() && drawing.right() <= page.right(), "{wide}: the drawing {drawing:?} is not inside the page {page:?}");
        }
        // In a wide window it has its whole size.
        assert_eq!(cx.debug_bounds("vn-drawing").unwrap().size.width, gpui::px(super::WIDE));
    }

    /// The second review: words of the drawing lay on each other. Here the box of each word is read from the window's layout,
    /// for the example and the Niu file, at the smallest window (960 wide) and a wide one. The test's font is a stand-in that
    /// is not the real letters, so this shows where the window puts each word, not how the real letters measure.
    #[gpui::test]
    fn no_two_words_lie_on_each_other_in_the_window(cx: &mut gpui::TestAppContext) {
        let d = dir("words");
        let niu = d.join("niu.vn");
        std::fs::write(&niu, "Statics vn 1\nwing loading = 73.333333333333 lbf/ft2\nsea level density = 1.225 kg/m3\nclmax up = 1.3\nclmax down = 1.0\nlimit load factor up = 2.5\nlimit load factor down = -1\nmanoeuvre speed = 212 kt\ncruise speed = 325 kt\ndive speed = 400 kt\ndensity = 0.9044898 kg/m3\nmean chord = 13 ft\nlift curve slope = 5.25\ngust speed at cruise = 50 ft/s\ngust speed at dive = 25 ft/s\nend of the vn\n").unwrap();
        let (s, cx) = window(cx);
        let mut out = vec![];
        for wide in [960., 1360.] {
            cx.simulate_resize(gpui::size(gpui::px(wide), gpui::px(600.)));
            for file in [None, Some(&niu)] {
                s.update(cx, |s, cx| match file {
                    Some(f) => s.open(f.clone(), cx),
                    None => s.sample_vn(cx),
                });
                cx.run_until_parked();
                let words = labels(cx, "vn-label");
                assert!(words.len() > 15, "{wide}: {words:#?}");
                let page = cx.debug_bounds("vn-drawing").expect("the drawing is laid out");
                // Left, right and top of each word.
                let boxes: Vec<(f32, f32, f32)> = words.iter().enumerate().map(|(i, text)| {
                    let b = cx.debug_bounds(Box::leak(format!("vn-word-{i}").into_boxed_str())).unwrap_or_else(|| panic!("{text} is not laid out"));
                    let (mut left, mut right) = (f32::from(b.left()), f32::from(b.right()));
                    // A word centred on its point stands in a box of 220: its own width is taken from its middle.
                    if right - left == 220. {
                        let half = statics::vn::wide(text) as f32 / 2.;
                        (left, right) = ((left + right) / 2. - half, (left + right) / 2. + half);
                    }
                    assert!(right - left > 3. * text.chars().count() as f32, "{text}: a box of {}", right - left);
                    (left, right, f32::from(b.top()))
                }).collect();
                for (i, a) in boxes.iter().enumerate() {
                    if a.0 < f32::from(page.left()) || a.1 > f32::from(page.right()) {
                        out.push(format!("{wide}: \"{}\" leaves the drawing", words[i]));
                    }
                    for (j, b) in boxes.iter().enumerate().skip(i + 1) {
                        // The line box is taller than the letters: two words meet when their tops are under 12 apart.
                        if (a.2 - b.2).abs() < 11.5 && a.0 < b.1 && b.0 < a.1 {
                            out.push(format!("{wide}: \"{}\" and \"{}\"", words[i], words[j]));
                        }
                    }
                }
            }
        }
        assert!(out.is_empty(), "{out:#?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The drawing is saved as the engine's SVG (the dialog is not driven: the place it would answer is given).
    #[gpui::test]
    fn the_drawing_is_saved_as_the_svg_of_the_command_line(cx: &mut gpui::TestAppContext) {
        let d = dir("save");
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample_vn(cx));
        let to = d.join("example V-n.svg");
        s.update(cx, |s, cx| s.vn_save_to(&to, cx));
        let svg = std::fs::read_to_string(&to).expect("the drawing is written");
        let want = statics::vn::svg(&statics::vn::read(super::EXAMPLE, statics::vn::EXAMPLE, None).unwrap());
        assert_eq!(svg, want);
        assert!(svg.contains(">A 52.1 m/s, n 3.8</text>") && svg.contains(">point 2: FAIL, margin -0.74 g</text>"));
        // Nothing drawn, nothing saved.
        let cut = d.join("cut.vn");
        std::fs::write(&cut, "Statics vn 1\nwing loading = 700 Pa\n").unwrap();
        s.update(cx, |s, cx| s.open(cut.clone(), cx));
        let again = d.join("again.svg");
        s.update(cx, |s, cx| s.vn_save_to(&again, cx));
        assert!(!again.exists());
        assert!(s.read_with(cx, |s, _| s.notice.as_ref().is_some_and(|n| n.0.starts_with("Nothing to save"))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
