//! How Statics' window looks: its first page, a part, the sums, and what changed between two parts lists.

use gpui::{AnyElement, Context, Div, FontWeight, Render, Role, SharedString, Stateful, Window, div, prelude::*, px};
use quarter_kit::FollowsFocus;
use quarter_kit::dock;
use quarter_kit::{Kind, button, c, control, icon_button, key_text, scale, small_title, status};

use statics::bar::{self, Tool};

use crate::state::{Page, Statics, Waits};

/// Said when Check is pressed and the drawn part is in no file yet, or has changes that are not in it.
const SAVE_FIRST: &str = "Save the part first, then press Check part to make its sheet. For a sheet without a part, press Start without a part on the Check page.";

/// The pages after the start, on the rail: which, its id, its sign, its name. The names are the bar's. Every sign is
/// a different shape, and all of them are always there, so the rail does not move when a part opens.
pub const PAGES: [(Page, &str, &str, &str); 9] = [
    (Page::Part, "tab-parts", "rotate-3d", bar::PAGES[0]),
    (Page::Draw, "tab-draw", "box", bar::PAGES[1]),
    (Page::Assembly, "tab-assembly", "layers", bar::PAGES[2]),
    (Page::Check, "tab-check", "file-text", bar::PAGES[3]),
    (Page::Sums, "tab-sums", "equal", bar::PAGES[4]),
    (Page::Stock, "tab-stock", "grid-3x3", bar::PAGES[5]),
    (Page::Lists, "tab-lists", "list-todo", bar::PAGES[6]),
    (Page::Paper, "tab-paper", "ruler", bar::PAGES[7]),
    (Page::Stress, "tab-stress", "weight", bar::PAGES[8]),
];

/// Three buttons of the bar, which has to know how wide they are.
pub const DRAWING: &str = "Make drawing…";
const OLDER: &str = "Compare with older version…";
const CHECK: &str = "Check this part…";
const STRESS: &str = "Stress…";

impl Statics {
    fn bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme.clone();
        quarter_kit::menu::keep(&self.menu, &t, quarter_kit::menu::menus(crate::state::COMMANDS.iter().filter(|(id, _, _)| crate::state::offered(id, &self.here())).map(|(id, title, _)| (*id, *title, self.key_of(id, cx)))), cx);
        let me = cx.entity().downgrade();
        let _ = &me;
        // What stands at the right, so that it is known what has room. All that can go is in a menu too.
        let part = matches!(self.page, Page::Part);
        let file = part && self.part.as_ref().is_some_and(|p| p.path.is_some());
        let step = part && self.part_step().is_some();
        let older = self.part.as_ref().and_then(|p| p.older.clone()).filter(|_| part);
        let mut right = vec![];
        if self.page == Page::Draw && self.drawing.is_some() {
            right.extend([Tool { wide: bar::ICON, goes: 2 }, Tool { wide: bar::ICON, goes: 2 }, bar::button("STEP", 1), bar::button("STL", 1), bar::button(DRAWING, 1), bar::button("Save", 0)]);
        }
        if older.is_some() {
            right.push(Tool { wide: 150., goes: 2 });
        }
        if file {
            right.extend([bar::button(OLDER, 1), bar::button(CHECK, 2)]);
        }
        if step {
            right.extend([bar::button(DRAWING, 1), bar::button(STRESS, 1)]);
        }
        if part {
            right.push(Tool { wide: bar::ICON, goes: 1 });
        }
        let title = match (&self.part, self.page) {
            (Some(p), Page::Part) => p.title.clone(),
            (_, Page::Draw) if self.drawing.is_some() => self.drawing.as_ref().map(|d| d.doc.name.clone()).unwrap_or_default(),
            (_, Page::Assembly) if self.assembly.is_some() => self.assembly.as_ref().map(|a| a.doc.name.clone()).unwrap_or_default(),
            _ => "Statics".into(),
        };
        // The pages are on the rail, so the bar has all its room for its tools.
        let here = if self.page == Page::Home { Page::Part } else { self.page };
        let fits = bar::bar(self.wide + bar::pages_wide(), &title, PAGES.iter().position(|p| p.0 == here).unwrap_or(0), &right);
        let stays = |goes: u8| goes > fits.gone;
        div().flex().flex_1().min_w_0().items_center().gap_1()
            .child(quarter_kit::titlebar::lead(&t, "statics", if fits.name > 0. { title } else { String::new() }, self.menu.clone()))
            .child(div().flex_1())
            .when_some(older.filter(|_| stays(2)), |d, o| d.child(div().flex_none().max_w(px(150.)).truncate().px_2p5().py(px(3.)).rounded_full().bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).text_size(px(scale::LABEL)).child(format!("vs. {o}"))))
            .when(self.page == Page::Draw, |d| d.children(self.draw_tools(stays(1), stays(2), cx).into_iter().map(|x| control(div().child(x), cx))))
            .when(file && stays(1), |d| d.child(control(button(&t, "older", OLDER, Some("columns-2"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_older(cx))), cx)))
            .when(file && stays(2), |d| d.child(control(button(&t, "check-it", CHECK, Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| if let Some(f) = s.part.as_ref().and_then(|p| p.path.clone()) { s.check_part(&f, cx) })), cx)))
            .when(step && stays(1), |d| d.child(control(button(&t, "part-paper", DRAWING, Some("ruler"), Kind::Quiet, cx.listener(|s, _, _, cx| {
                let step = s.part_step();
                s.paper_open(step, cx)
            })), cx)))
            .when(step && stays(1), |d| d.child(control(button(&t, "part-stress", STRESS, Some("weight"), Kind::Quiet, cx.listener(|s, _, _, cx| if let Some(f) = s.part_step() { s.stress_open(&f, cx) })), cx)))
            .when(part && stays(1), |d| d.child(control(icon_button(&t, "open-part", "folder-open", format!("Open part…   {}", key_text(&self.key_of("file.open", cx))), false, cx.listener(|s, _, _, cx| s.ask_open(cx))), cx)))
            // The gear is at the foot of the rail, on every screen: once.
            .child(div().w(px(6.)))
            .into_any_element()
    }

    /// What is in front of the person, for the menus.
    fn here(&self) -> crate::state::Here {
        let file = self.part.as_ref().is_some_and(|p| p.path.is_some());
        let view = match self.page {
            Page::Part => self.part.is_some(),
            Page::Draw => self.drawing.is_some(),
            Page::Check => self.check.as_ref().is_some_and(|k| k.look().is_some()),
            Page::Stress => self.stress.is_some(),
            Page::Assembly => self.assembly.is_some(),
            _ => false,
        };
        crate::state::Here { page: self.page, sheet: self.check.is_some(), drawing: self.drawing.is_some(), paper: self.paper.is_some(), view, file }
    }

    /// The one rail at the left of every screen, the kit's as in every app: the start, the examples, each kind of work,
    /// and Settings at the foot.
    fn rail(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let tools = PAGES.iter().map(|(to, id, glyph, name)| {
            let to = *to;
            quarter_kit::pieces::rail_item(t, *id, glyph, *name, self.page == to, cx.listener(move |s, _, _, cx| s.tab(to, cx))).into_any_element()
        }).collect();
        let (me, gear) = (cx.entity().downgrade(), cx.entity().downgrade());
        quarter_kit::pieces::app_rail(t, window, self.page == Page::Home, tools, None, move |_, _, cx| _ = me.update(cx, |s, cx| {
            s.page = Page::Home;
            cx.notify();
        }), move |_, cx| _ = gear.update(cx, |s, cx| s.settings("look", cx)))
    }

    /// A press on a page's tab, or on its key. Check opens also when the drawn part is in no file yet: a sheet without a part is
    /// started there. What the drawing needs first is said on it, and no sheet of the part on Inspect is opened in its place.
    pub fn tab(&mut self, to: Page, cx: &mut Context<Self>) {
        if to == Page::Check && self.page == Page::Check && self.check.is_none() && self.drawing.as_ref().is_some_and(|d| d.dirty || d.path.is_none()) {
            return self.say(SAVE_FIRST, false, cx);
        }
        self.go_to(to, cx);
        if to == Page::Check && self.page == Page::Draw {
            self.page = Page::Check;
            cx.notify();
        }
    }

    /// Goes to a page with what belongs on it. Without a file of the drawn part it stays on Draw and says so.
    pub fn go_to(&mut self, to: Page, cx: &mut Context<Self>) {
        if to == Page::Stock {
            return self.open_stock(cx);
        }
        if to == Page::Paper {
            return self.paper_front(cx);
        }
        if to == Page::Stress {
            return self.stress_front(cx);
        }
        // From the Draw page it is the part that is drawn there, and not the one on Inspect.
        if to == Page::Check && self.page == Page::Draw && self.check.is_none()
            && let Some(d) = &self.drawing
        {
            return match d.path.clone().filter(|_| !d.dirty) {
                Some(f) => self.check_part(&f, cx),
                None => self.say(SAVE_FIRST, false, cx),
            };
        }
        // A part that is open is the one to check.
        match part_for_check(to, self.check.is_some(), self.part.as_ref().map(|p| (p.title.as_str(), p.path.as_deref()))) {
            Some(ToCheck::File(f)) => return self.check_part(&f, cx),
            Some(ToCheck::Named(n)) => return self.check_named(&n, cx),
            None => {}
        }
        self.page = to;
        // Its file may have been written again while the window was in front.
        match to {
            Page::Check => self.check_wake(cx),
            Page::Part => self.part_wake(cx),
            Page::Sums if self.vn_on => self.vn_wake(cx),
            Page::Lists => self.lists_wake(cx),
            Page::Assembly => self.asm_files(true, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The bar at the bottom: the build at the left, from the kit, then where the window is.
    fn status(&self) -> Div {
        let t = &self.theme;
        let page = PAGES.iter().find(|p| p.0 == self.page).map_or("Start", |p| p.3);
        let file = match self.page {
            Page::Part => self.part.as_ref().and_then(|p| p.path.as_ref()).map(|p| p.display().to_string()),
            Page::Draw => self.drawing.as_ref().map(|d| d.doc.name.clone()),
            Page::Paper => self.paper_part().map(|p| p.display().to_string()),
            Page::Stress => self.stress.as_ref().map(|s| s.title.clone()),
            Page::Assembly => self.assembly.as_ref().map(|a| a.path.as_ref().map_or_else(|| a.doc.name.clone(), |p| p.display().to_string())),
            _ => None,
        };
        status::status_bar(t, [div().flex_none().child(page).into_any_element()], file.map(|f| div().flex_none().max_w(px(600.)).truncate().child(f).into_any_element()))
    }

    /// Over a part that may be the one of before: what happened to its file. It goes when the part of now is shown.
    pub fn held_note(&self, id: &'static str, held: Option<&String>) -> Option<Div> {
        let t = &self.theme;
        held.map(|w| div().debug_selector(move || id.into()).absolute().top_3().left_0().right_0().px_4().flex().justify_center()
            .child(div().flex().items_center().gap_2().max_w(px(560.)).px_4().py_2().rounded(px(16.)).bg(c(t.changed_bg)).shadow(quarter_kit::look::float_shadow(t))
                .child(quarter_kit::icon("alert", 16., c(t.changed_edge))).child(div().min_w_0().text_color(c(t.changed_ink)).child(w.clone()))))
    }

    pub fn tile(&self, id: SharedString, title: String, about: String, glyph: &'static str) -> Stateful<Div> {
        quarter_kit::pieces::tile_card(&self.theme, id, title, about, glyph)
    }

    fn first_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        use quarter_kit::pieces::{examples_page, examples_shown, recent_by_day};
        let t = &self.theme;
        // Cards in rows of three (two or one when the window is narrow), all of one width: the last row is not wider.
        let room = (self.wide - 65. - 80.).max(280.);
        let cols = if room >= 900. { 3. } else if room >= 600. { 2. } else { 1. };
        let across = ((room - (cols - 1.) * scale::S4) / cols).floor().min(420.);
        let grid = |cards: Vec<Stateful<Div>>| div().flex().flex_wrap().gap(px(scale::S4)).children(cards.into_iter().map(|c| c.flex_none().min_w(px(0.)).max_w(px(across)).w(px(across))));
        let opener = cx.entity().downgrade();
        // The same start as every app: what was opened, by day, or one quiet line.
        let recent = recent_by_day(t, &self.recent, kind_of, move |f, _, cx| _ = opener.update(cx, |s, cx| s.open(f, cx)));
        let start = quarter_kit::pieces::welcome_with(t, "Draw a part, open a STEP file, and check it against its limits.", [
            button(t, "new-part", "Draw a new part", Some("plus"), Kind::Primary, cx.listener(|s, _, _, cx| s.leave(cx, |s, cx| s.draw_new(cx)))).into_any_element(),
            button(t, "open", "Open part…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_open(cx))).into_any_element(),
            // The job of the app on a part that comes with it, for a person without a STEP file at hand.
            button(t, "start-bracket", "Check the example bracket", Some("box"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample_bracket(cx))).debug_selector(|| "start-bracket".into()).into_any_element(),
            // One press to something that works: the first thing a person without a file of their own can do.
            button(t, "start-example", "Try the worked example", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample_check(cx))).debug_selector(|| "start-example".into()).into_any_element(),
        ], recent);
        let words = ["Parts", "Sheets", "Draw", "Calculations"];
        let group = self.group.min(3);
        let pick = cx.entity().downgrade();
        let track = quarter_kit::pieces::text_segments(t, "examples-group", &words, group, group as f32, 112., move |i, _, cx| _ = pick.update(cx, |s, cx| {
            s.group = i;
            cx.notify();
        }));
        let examples = examples_page(t, "Open one and change it. Nothing leaves this computer.", div().child(div().pb(px(scale::S4)).flex().child(track))
            .when(group == 0, |d| d.child(grid(vec![
                self.tile("s-arm".into(), "Arm, two versions".into(), "The arm of a small drone got longer. See where, and the new mass.".into(), "columns-2").on_click(cx.listener(|s, _, _, cx| s.sample("arm", cx))),
                self.tile("s-stands".into(), "Assembly".into(), "Two stands from a STEP file. Explode it, hide parts, section it.".into(), "layers").on_click(cx.listener(|s, _, _, cx| s.sample("stands", cx))),
                self.tile("s-support".into(), "Shaft support, with mates".into(), "Five parts, made up: a base, a block, a shaft and two screws. Change a mate or a part and the rest follows. Its parts list, its mass and one STEP file.".into(), "layers").on_click(cx.listener(|s, _, _, cx| s.asm_sample(cx))),
                self.tile("s-boxes".into(), "Mass of an assembly".into(), "Two boxes, made up: one with its steel in the file, one from a densities list. The total, its center and its inertia.".into(), "layers").on_click(cx.listener(|s, _, _, cx| s.sample("boxes", cx))),
                self.tile("s-bracket".into(), "Bracket".into(), "A drilled hole, rounded corners and a ball. Click its faces to measure them.".into(), "ruler").on_click(cx.listener(|s, _, _, cx| s.sample("bracket", cx))),]))
            )
            .when(group == 1, |d| d.child(grid(vec![
                self.tile("c-l-bracket".into(), "Stress in an L bracket".into(), "A made-up bracket on four screws, from its STEP file: stress and deflection in color on the part, with a safety factor. Change the load and solve again.".into(), "weight").on_click(cx.listener(|s, _, _, cx| s.stress_sample(cx))),
                self.tile("c-bracket".into(), "Bracket from a STEP file".into(), "A made-up bracket on a wall. Set its load and its material, see FAIL turn to PASS, and save the report.".into(), "box").on_click(cx.listener(|s, _, _, cx| s.sample_bracket(cx))),
                self.tile("c-sample".into(), "Worked example: crane arm".into(), "A crane arm and its base bolts, made up. It says what to try, step by step.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_check(cx))),
                self.tile("c-stack".into(), "Tolerance stack, one limit failed".into(), "Two bearings in a housing, made up. Change a size and see the gap, the worst case and RSS.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_stack(cx))),
                self.tile("c-stress".into(), "Stress at a point, one limit failed".into(), "A lug of a bracket, made up. Change a stress and see the principal stresses and both safety factors.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_stress(cx))),
                self.tile("c-weld".into(), "Fillet welds, one limit failed".into(), "Two welds that hold a bracket with a load off to one side, made up. Change a size and see the throat shear and the safety factor.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_weld(cx))),
                self.tile("c-wall".into(), "Heat through a wall, one limit failed".into(), "A wall of three layers in winter, made up. Change a layer and see the heat loss, the U-value and the surface temperatures.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_wall(cx))),
                self.tile("c-press".into(), "Press fit, one limit failed".into(), "A gear hub pressed onto a motor shaft, made up. Change the interference and see the pressure, the stress and the torque at which it slips.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_press(cx))),
                self.tile("c-tap".into(), "Screw in a tapped hole, one limit failed".into(), "A steel screw in an aluminum cover, made up. Change the engaged length or the class and see whether the screw or the thread breaks first.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_tap(cx))),
                self.tile("c-spring".into(), "Spring, one limit failed".into(), "The return spring of a latch, made up. Change the wire or the coils and see the rate, the force and the stress.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_spring(cx))),
                self.tile("c-bearing".into(), "Bearing, one limit failed".into(), "A made-up bearing with a radial and an axial load. Change the least life, or open your own bearing list and choose one that reaches it.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_bearing(cx))),
                self.tile("c-gap".into(), "Gap with heat, one limit failed".into(), "A steel shaft in an aluminum housing, made up. Change a temperature and see the gap close or open.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_gap(cx))),
                self.tile("c-line".into(), "Shaft on two bearings, one limit failed".into(), "A drive shaft with a gear and a pulley, made up. Move a bearing or a load and see bending, twist, fatigue and critical speed.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::LINE, cx))),
                self.tile("c-tired".into(), "Fatigue of a part, one limit failed".into(), "An arm at its hole, made up. Change the surface, the size or the reliability and see each factor of the endurance limit.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::TIRED, cx))),
                self.tile("c-cases".into(), "Load cases, one limit failed".into(), "A shelf beam with three load cases and one support too many, made up. Change a load and see which case is the worst.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::CASES, cx))),
                self.tile("c-pull".into(), "Extension spring, one limit failed".into(), "The return spring of a brake lever, made up. Its body holds and its hook does not.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::PULL, cx))),
                self.tile("c-wind".into(), "Torsion spring".into(), "The closing spring of a flap on a pin, made up. Change the moment and see the angle, the stress and the clearance.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::WIND, cx))),
                self.tile("c-bolts".into(), "Bracket on four bolts".into(), "The base plate of an arm on a column, made up. Change the force or the plate and see the worst bolt, prying and each safety factor.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.sample_sheet(statics::sample::BOLTS, cx))),
                self.tile("c-part".into(), "Start from a part".into(), "Open a STEP file or a sheet, enter loads and limits, and save a report.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.ask_check(cx))),
                self.tile("c-new".into(), "Start without a part".into(), "For a beam, shaft, column, bolted joint, bearing, tube, round plate, stressed point, fillet welds, heat through a wall, press fit, screw in a tapped hole, spring, gap with heat or tolerance stack. Enter the dimensions yourself.".into(), "file-text").on_click(cx.listener(|s, _, _, cx| s.new_check(cx)))])))
            .when(group == 2, |d| d.child(grid(crate::draw::SAMPLES.iter().map(|(n, about, text)| self.tile(format!("draw {n}").into(), n.to_string(), about.to_string(), "box").on_click(cx.listener(move |s, _, _, cx| { let text: &'static str = *text; s.leave(cx, move |s, cx| if let Ok(d) = quarter_model::Doc::read(text) { s.draw_open(d, None, cx) }) }))).chain([self.tile("draw paper".into(), "Drawing of the motor mount".into(), "Three views with sizes, three datums and a position tolerance. Fill in the title block and save it as PDF.".into(), "ruler").on_click(cx.listener(|s, _, _, cx| s.paper_sample(cx)))]).collect())))
            .when(group == 3, |d| d.child(grid(statics::sums::SUMS.iter().enumerate().map(|(i, x)| self.tile(format!("sum {}", x.id).into(), x.name.into(), x.about.into(), "equal").on_click(cx.listener(move |s, _, _, cx| {
                (s.page, s.sum, s.vn_on, s.written_on) = (Page::Sums, i, false, None);
                s.sum_boxes(cx);
                cx.notify();
            }))).chain([self.tile("sum vn".into(), "V-n diagram".into(), "A made-up light aircraft: stall lines, limit load factors, gust lines, and two flight points, one of them outside. Or open your own .vn file.".into(), "equal").on_click(cx.listener(|s, _, _, cx| s.sample_vn(cx)))]).chain(statics::worksheets::PAGES.iter().enumerate().map(|(i, p)| self.tile(format!("written {}", p.id).into(), p.name.into(), p.about.into(), "file-text").on_click(cx.listener(move |s, _, _, cx| s.written_show(i, cx))))).collect()))));
        div().flex().flex_1().min_w_0().min_h_0().child(if examples_shown(window) { examples.into_any_element() } else { start.into_any_element() })
    }

    /// Inspect with nothing open: what it is for, and two ways on.
    fn no_part(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        dock::region(t).flex().flex_1().child(quarter_kit::message(t, "rotate-3d", "Inspect a part", &["Open a STEP, STL, 3MF or OBJ file to turn it, cut it open and measure its faces. No file at hand? The example is a small bracket.".into()], Some(div().debug_selector(|| "no-part".into()).flex().flex_wrap().justify_center().gap_2()
            .child(button(t, "part-open", "Open part…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_open(cx))))
            .child(button(t, "part-example", "Open the example bracket", Some("box"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample("bracket", cx))))
            .into_any_element())))
    }

    fn lists_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        // Nothing for a moment, then what is compared, and Stop when it takes long.
        let running = self.comparing.as_ref().and_then(|j| j.line(t, "statics", "lists-stop", cx, cx.listener(|s, _, _, cx| s.stop_lists(cx))));
        // A file of the comparison changed on disk: what was compared before is not shown as what the files say.
        if let Some((why, stopped)) = self.lists_of.as_ref().and_then(|l| Some((l.held.clone()?, l.waits == Waits::Press))) {
            let again = stopped.then(|| button(t, "lists-again", "Compare again", None, Kind::Primary, cx.listener(|s, _, _, cx| s.compare_again(cx))));
            let next = if stopped { "Press Compare again, or save one of the two files again." } else { "The BOMs are compared again when both files can be read." };
            let pick = button(t, "pick-lists", "Change files…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_lists(cx)));
            let buttons = div().flex().flex_wrap().justify_center().gap_2().children(again).child(pick).into_any_element();
            return quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0()
                .children(running.map(|l| div().flex_none().p_4().child(l)))
                .child(div().debug_selector(|| "lists-held".into()).flex().flex_col().flex_1().min_h_0().child(quarter_kit::message(t, "alert", "Not checked", &[why, next.into()], Some(buttons))));
        }
        let Some((a, b, r)) = &self.lists else {
            if let Some(line) = running {
                return quarter_kit::dock::region(t).flex().flex_1().items_center().justify_center().child(line);
            }
            return quarter_kit::dock::region(t).flex().flex_1().child(quarter_kit::message(t, "list-todo", "What changed in the BOM?", &["Select the older BOM and then the newer one, as CSV with a part number or reference designator column. Parts are matched by it, so the order of the rows does not matter. Indented BOMs are compared flattened, values such as 100nF and 0.1uF are read as values, and parts not fitted (DNP) are shown apart.".into(), statics::bom::ELSEWHERE.into()], Some(button(t, "pick-lists", "Select files…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_lists(cx))).into_any_element())));
        };
        let plain = |v: &serde_json::Value| match v { serde_json::Value::String(s) => s.clone(), serde_json::Value::Null => String::new(), v => v.to_string() };
        let row = |v: &serde_json::Value| ["value", "description", "revision", "quantity", "material"].iter().map(|f| plain(&v["row"][*f])).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        // One row of the table: a dot in the colour of the change, the part, what changed, then was and now.
        let line = |i: usize, ink: &'static str, part: String, what: String, was: String, now: String| {
            quarter_kit::pieces::table_row(t, i, [
                (190., div().flex().items_center().gap_2().child(div().flex_none().size(px(8.)).rounded_full().bg(c(ink))).child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(part)).into_any_element()),
                (130., div().text_color(c(t.ink_2)).child(what).into_any_element()),
                (0., div().truncate().text_color(c(t.removed_ink)).child(was).into_any_element()),
                (0., div().truncate().text_color(c(t.added_ink)).child(now).into_any_element()),
            ]).min_h(px(34.))
        };
        let x = &r.report;
        let chip = |n: usize, word: &str, tint: &'static str, ink: &'static str| div().flex().flex_none().items_center().gap_1p5().h(px(28.)).px_3().rounded_full().bg(c(tint)).text_size(px(scale::LABEL)).text_color(c(ink)).font_weight(FontWeight::MEDIUM).child(format!("{n} {word}"));
        let shown = self.lists_shown;
        let longest = [x.changed.len(), x.added.len(), x.removed.len(), r.not_fitted.len(), r.read_as.len(), r.warnings.len(), r.not_checked.len()].into_iter().max().unwrap_or(0);
        let left = |n: usize, what: &str| (n > shown).then(|| div().px_3().py_1().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(format!("{} more {what} not shown.", n - shown)));
        let mut i = 0;
        let mut rows: Vec<Div> = vec![];
        for v in x.changed.iter().take(shown) { rows.push(line(i, t.changed_edge, plain(&v["key"][0]), plain(&v["column"]).replace('_', " "), plain(&v["a"]), plain(&v["b"]))); i += 1; }
        rows.extend(left(x.changed.len(), "changed cells are"));
        for v in x.added.iter().take(shown) { rows.push(line(i, t.added_edge, plain(&v["key"][0]), "added".into(), String::new(), row(v))); i += 1; }
        rows.extend(left(x.added.len(), "added parts are"));
        for v in x.removed.iter().take(shown) { rows.push(line(i, t.removed_edge, plain(&v["key"][0]), "removed".into(), row(v), String::new())); i += 1; }
        rows.extend(left(x.removed.len(), "removed parts are"));
        // Parts not fitted, apart: never added or removed. A grey dot, and what each side says.
        let fit_rows: Vec<Div> = r.not_fitted.iter().take(shown).enumerate().map(|(k, n)| {
            let what = if n.changed() { if n.b == statics::bom::FITTED { "now fitted" } else { "now not fitted" } } else { "not fitted" };
            line(i + k, t.ink_3, n.key.clone(), what.into(), n.a.into(), n.b.into())
        }).chain(left(r.not_fitted.len(), "parts are")).collect();
        quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0()
            .child(div().flex().flex_none().items_center().gap_3().p_4()
                .child(div().flex_1().min_w_0().child(div().text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(r.headline())).child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(format!("{a} vs. {b}. CSV only. {}", statics::bom::ELSEWHERE))))
                .child(chip(x.changed.len(), "changed", t.changed_bg, t.changed_ink))
                .child(chip(x.added.len(), "added", t.added_bg, t.added_ink))
                .child(chip(x.removed.len(), "removed", t.removed_bg, t.removed_ink))
                .when(!r.not_fitted.is_empty(), |d| d.child(chip(r.not_fitted.len(), "not fitted", quarter_kit::tokens::colour(t, "fill"), t.ink_2)))
                .child(button(t, "pick-lists", "Change files…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_lists(cx)))))
            .children(running.map(|l| div().flex_none().px_4().child(l)))
            .child(div().flex().flex_col().flex_1().min_h_0().px_4().pb_4().gap_1()
                .child(quarter_kit::pieces::table_head(t, [(190., div().child("Part").into_any_element()), (130., div().child("Change").into_any_element()), (0., div().child("Was").into_any_element()), (0., div().child("Now").into_any_element())]))
                .child(div().id("rows").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().children(rows)
                    .when(!fit_rows.is_empty(), |d| d.child(div().px_3().pt_4().pb_1().child(small_title(t, "Not fitted (DNP), not counted as added or removed"))).children(fit_rows))
                    .when(!r.read_as.is_empty(), |d| d.child(div().px_3().pt_4().pb_1().child(small_title(t, "How the files were read"))).children(r.read_as.iter().take(shown).map(|w| div().px_3().py_1().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(w.clone()))))
                    .when(!r.warnings.is_empty(), |d| d.child(div().px_3().pt_4().pb_1().child(small_title(t, "Warnings"))).children(r.warnings.iter().take(shown).map(|w| div().px_3().py_1().text_color(c(t.changed_ink)).child(format!("{}{}", w.part_number.as_ref().map(|p| format!("{p}: ")).unwrap_or_default(), w.message)))))
                    .when(!r.not_checked.is_empty(), |d| d.child(div().px_3().pt_4().pb_1().child(small_title(t, "Not checked"))).children(r.not_checked.iter().take(shown).map(|w| div().px_3().py_1().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(w.clone()))))
                    .when(longest > shown, |d| d.child(div().flex().flex_none().px_3().pt_4().child(button(t, "lists-more", format!("Show {} more of each", crate::state::LISTS_STEP), None, Kind::Quiet, cx.listener(|s, _, _, cx| {
                        s.lists_shown += crate::state::LISTS_STEP;
                        cx.notify();
                    }))).debug_selector(|| "lists-more".into())))))
    }
}

impl Render for Statics {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.wide = f32::from(window.viewport_size().width);
        self.sketch_focus(window, cx);
        let t = self.theme.clone();
        let bar = self.bar(cx);
        // A toast, from the kit: good news goes by itself (state::say), a problem stays until it is closed.
        let me = cx.entity().downgrade();
        let notice = self.notice.clone().map(|(text, good)| {
            let back = self.page == Page::Check && self.check.as_ref().and_then(|k| k.removed()) == Some(text.as_str());
            // A report that was saved is not opened for the person: a button on the sentence opens it.
            let saved = quarter_kit::report::saved_for(&text);
            let (undo, close) = (me.clone(), me.clone());
            let action: Option<(&'static str, Box<dyn Fn(&mut Window, &mut gpui::App)>)> = match saved {
                Some(p) => Some(("Open", Box::new(move |_, cx| cx.open_with_system(&p)))),
                None if back => Some(("Undo", Box::new(move |_, cx| _ = undo.update(cx, |s, cx| s.check_undo(true, cx))))),
                None => None,
            };
            quarter_kit::pieces::toast(&t, SharedString::from(format!("toast {text}")), if good { "circle-check" } else { "alert" }, text, action, Some(Box::new(move |_, cx| {
                _ = close.update(cx, |s, cx| {
                    s.notice = None;
                    cx.notify();
                })
            })))
        });
        let body = match (self.page, &self.part) {
            (Page::Part, Some(p)) => {
                // Only an assembly has the panel. A file of one part keeps the mass of the part page.
                let mass = p.mass.as_ref().filter(|m| m.assembly).map(|m| self.mass_panel(m, cx));
                dock::region(&t).flex().flex_1().min_h_0().child(div().relative().flex_1().min_w_0().h_full().child(p.page.clone()).children(self.held_note("part-held", p.behind.held.as_ref()))).children(mass).into_any_element()
            }
            (Page::Part, None) => self.no_part(cx).into_any_element(),
            (Page::Draw, _) => self.draw_page(cx).into_any_element(),
            (Page::Check, _) => self.check_page(cx).into_any_element(),
            (Page::Sums, _) => self.sums_page(cx).into_any_element(),
            (Page::Stock, _) => self.stock_page(cx).into_any_element(),
            (Page::Lists, _) => self.lists_page(cx).into_any_element(),
            (Page::Paper, _) => self.paper_page(cx).into_any_element(),
            (Page::Stress, _) => self.stress_page(cx).into_any_element(),
            (Page::Assembly, _) => self.asm_page(cx).into_any_element(),
            _ => self.first_page(window, cx).into_any_element(),
        };
        // One window: the white bar, one rail at the left, the side panel of parts when it is open, the page, and the quiet
        // status line. Room of the window's grey between them; no lines, no second row of tabs.
        let home = self.page == Page::Home;
        let inside = div()
            .size_full()
            .flex()
            .flex_col()
            .child(quarter_kit::title_bar(&t, window, bar))
            .child(
                // The rail sits right against the page: room between them read as a stripe.
                div().flex().flex_1().min_h_0()
                    .child(self.rail(window, cx))
                    .child(div().relative().flex().flex_1().min_w_0().min_h_0().bg(c(if home { t.bg } else { quarter_kit::tokens::colour(&t, "canvas") })).when(!home, |d| d.p(px(scale::GAP))).child(body).children(notice)),
            )
            .child(self.status());
        quarter_kit::frame(
            &t,
            window,
            div().id("statics").role(Role::Application).aria_label("Statics").key_context("Statics").track_focus(&self.focus).on_key_down(cx.listener(|s, e, w, cx| s.key(e, w, cx))).on_drop(cx.listener(|s, p: &gpui::ExternalPaths, _, cx| if let Some(f) = p.paths().first() { s.open(f.clone(), cx) })).size_full().text_color(c(t.ink)).font_family(t.font_ui).text_size(px(scale::BODY)).child(inside),
        )
    }
}

/// What a recent file is, for its row: its sign and its kind.
fn kind_of(f: &std::path::Path) -> (&'static str, String) {
    match f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().as_str() {
        "part" => ("box", "Drawn part".into()),
        "assy" => ("layers", "Assembly".into()),
        "check" => ("file-text", "Calculation sheet".into()),
        "vn" => ("equal", "V-n diagram".into()),
        "csv" | "tsv" => ("list-todo", "BOM".into()),
        "step" | "stp" => ("box", "STEP model".into()),
        "stl" => ("box", "STL model".into()),
        "3mf" => ("box", "3MF model".into()),
        "obj" => ("box", "OBJ model".into()),
        _ => ("file", "File".into()),
    }
}

/// What the Check tab is pressed on: the part that is open, whatever page it is pressed from, and whether it has a file. An
/// example such as the bracket has a name and no file.
#[derive(Debug, PartialEq)]
enum ToCheck {
    File(std::path::PathBuf),
    Named(String),
}

fn part_for_check(to: Page, has_check: bool, part: Option<(&str, Option<&std::path::Path>)>) -> Option<ToCheck> {
    if to != Page::Check || has_check {
        return None;
    }
    part.map(|(title, path)| path.map_or_else(|| ToCheck::Named(title.to_string()), |p| ToCheck::File(p.to_path_buf())))
}

/// A file size as a person reads it: bytes below 1 KB, KB below 1 MB, else MB.
#[cfg(test)]
fn size_text(len: u64) -> String {
    quarter_kit::size::text(len)
}

#[cfg(test)]
mod size_tests {
    use super::{ToCheck, part_for_check, size_text};
    use crate::state::Page;
    use std::path::Path;

    #[test]
    fn the_open_part_is_carried_into_check_from_any_page() {
        let file = Path::new("bracket.step");
        assert_eq!(part_for_check(Page::Check, false, Some(("bracket.step", Some(file)))), Some(ToCheck::File(file.into())));
        // An example has a name and no file: it is carried by its name, and the page is not left empty.
        assert_eq!(part_for_check(Page::Check, false, Some(("bracket.step", None))), Some(ToCheck::Named("bracket.step".into())));
        assert_eq!(part_for_check(Page::Check, true, Some(("bracket.step", None))), None, "a sheet that is open stays");
        assert_eq!(part_for_check(Page::Check, false, None), None, "no part, no carrying");
        assert_eq!(part_for_check(Page::Part, false, Some(("bracket.step", None))), None);
    }

    #[test]
    fn a_small_file_is_not_0_0_mb() {
        assert_eq!(size_text(44_000), "44 KB");
        assert_eq!(size_text(44_600), "45 KB");
        assert_eq!(size_text(900), "900 B");
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(999_600), "1.0 MB", "not 1000 KB");
        assert_eq!(size_text(2_450_000), "2.5 MB");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use quarter_kit::dock::Place;

    use crate::state::{PARTS, first_dock};

    const SOURCES: [(&str, &str); 12] = [
        ("assemble.rs", include_str!("assemble.rs")),
        ("view.rs", include_str!("view.rs")),
        ("check.rs", include_str!("check.rs")),
        ("draw.rs", include_str!("draw.rs")),
        ("drawing.rs", include_str!("drawing.rs")),
        ("sketch.rs", include_str!("sketch.rs")),
        ("state.rs", include_str!("state.rs")),
        ("stock.rs", include_str!("stock.rs")),
        ("sums.rs", include_str!("sums.rs")),
        ("main.rs", include_str!("main.rs")),
        ("vn.rs", include_str!("vn.rs")),
        ("stress.rs", include_str!("stress.rs")),
    ];

    /// One window from the kit: the pages are on the rail, the build is at the bottom left, the regions are split by room, and
    /// every text is a size of the one scale.
    #[test]
    fn the_window_is_one_layout_from_the_kit() {
        let view = include_str!("view.rs").split("#[cfg(test)]").next().unwrap();
        assert!(view.contains("pieces::app_rail(") && !view.contains("tabs::row("), "one rail, the kit's, no second row of tabs");
        let signs: Vec<&str> = super::PAGES.iter().map(|p| p.2).collect();
        assert_eq!(signs.iter().collect::<std::collections::BTreeSet<_>>().len(), signs.len(), "every page has a sign of its own: {signs:?}");
        assert!(!signs.contains(&"package") && !signs.contains(&"eye"), "no second cube, no eye: {signs:?}");
        assert!(!view.contains("filter(|p| p.0 != Page::Part"), "the rail does not change when a part opens");
        assert!(view.contains("status::status_bar("), "the status bar, with the version");
        assert!(!view.contains("dock::strip("), "no second strip");
        for (name, src) in SOURCES {
            let src = src.split("#[cfg(test)]").next().unwrap();
            assert_eq!(quarter_kit::scale::off_scale(src), Vec::<String>::new(), "{name}");
            assert!(!src.contains("In development"), "{name}: the version is said, not a word for it");
        }
    }

    /// The panel of parts is closed the first time. Opened, it is open after a restart; closed again, closed.
    #[test]
    fn the_parts_panel_is_remembered() {
        let dir = std::env::temp_dir().join(format!("statics-dock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file: Option<PathBuf> = Some(dir.join("dock.json"));
        let mut d = first_dock(file.clone());
        assert_eq!(d.shown(Place::Left), None);
        assert!(d.toggle(Place::Left, PARTS));
        let mut again = first_dock(file.clone());
        assert!(again.is_open(Place::Left, PARTS));
        again.toggle(Place::Left, PARTS);
        assert_eq!(first_dock(file).shown(Place::Left), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod click_tests {
    use crate::state::{Page, Statics};

    /// The path a person takes: the Bracket of the examples is opened from the start page, and then the Check tab is
    /// pressed. The sheet is there, and the page is not the empty "Check a part" one.
    #[gpui::test]
    fn the_bracket_of_the_examples_is_carried_into_check(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| s.sample("bracket", cx));
        s.update(cx, |s, cx| s.go_to(Page::Check, cx));
        let (on_check, has_sheet) = s.read_with(cx, |s, _| (s.page == Page::Check, s.check.is_some()));
        assert!(on_check && has_sheet, "the Check tab is open: {on_check}, with a sheet: {has_sheet}");
    }

    /// Inspect with nothing open is a page that says what to do, not a file dialog out of nowhere.
    #[gpui::test]
    fn inspect_without_a_part_says_what_to_open(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update(cx, |s, cx| s.go_to(Page::Part, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("no-part").is_some(), "the page has its two buttons");
        s.update(cx, |s, cx| s.sample("bracket", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("no-part").is_none() && s.read_with(cx, |s, _| s.part.is_some()));
    }
}
