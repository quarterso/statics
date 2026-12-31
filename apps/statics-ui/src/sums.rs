//! The page of the sums: the list at the left, what goes in, and beside it what comes out, worked out at every key.

use gpui::{AnyElement, Bounds, ClipboardItem, Context, Div, FontWeight, PathBuilder, Pixels, Role, SharedString, Window, canvas, div, fill, point, prelude::*, px, relative, size};
use quarter_kit::FollowsFocus;
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::{Kind, button, c, icon, small_title};
use quarter_shell::theme::Theme;
use statics::sheet::{KINDS, listed_words, said, words};
use statics::sums::{Ask, Field, Grade, MATERIALS, Notes, Out, SUMS, full, shown, start};

use crate::state::Statics;

/// Where the values of the material stand that is picked in this box.
fn source(f: &Field, v: &str) -> Option<&'static str> {
    matches!(f.ask, Ask::Material).then(|| MATERIALS.get(v.parse::<usize>().ok()?).map(|m| m.source))?
}

/// The results as the page grades them. A green sign only for what holds its required factor also with all that the sum
/// leaves out and can tell, and never for what may not be used or cannot be called. `want` is the required safety factor.
pub fn graded(v: &[Out], notes: &Notes, want: Option<f64>) -> Vec<Out> {
    v.iter().map(|o| {
        if o.grade == Grade::Plain || o.grade == Grade::Over {
            return o.clone();
        }
        // A margin with what the sum leaves out: below 1 it fails already.
        let worst = notes.worst(o).map(|w| w.0);
        if worst.is_some_and(|w| w < 1.) && notes.stop(o.id).is_none() {
            return Out { grade: Grade::Over, ..o.clone() };
        }
        let unsure = notes.stop(o.id).is_some() || notes.open(o.id).is_some() || worst.is_some_and(|w| want.is_none_or(|n| w < n));
        if unsure && o.grade == Grade::Good { Out { grade: Grade::Near, ..o.clone() } } else { o.clone() }
    }).collect()
}

/// What the copied text says before the reason of a stop. An empty box holds back the results that need it, and the others stay valid.
fn unused(notes: &Notes, why: &str) -> &'static str {
    if notes.lacks.iter().any(|l| l == why) { "Not all results were checked." } else { "This calculation is not valid here." }
}

/// A result with the other end of what it can be: "2.08 (down to 1.28)".
pub fn with_worst(o: &Out, notes: &Notes) -> String {
    let worst = notes.worst(o).map(|(w, _)| format!(" ({} to {})", if w < o.value { "down" } else { "up" }, Out { value: w, ..o.clone() }.text())).unwrap_or_default();
    format!("{}{worst}", o.text())
}

impl Statics {
    /// A box for each number of the sum on screen. They stay, so a person finds the numbers again.
    pub fn sum_boxes(&mut self, cx: &mut Context<Self>) {
        let n = self.sum;
        for f in SUMS[n].fields.iter().filter(|f| matches!(f.ask, Ask::Number { .. })) {
            if self.boxes.contains_key(&(n, f.id)) {
                continue;
            }
            let t = self.theme.clone();
            let input = cx.new(|cx| {
                let mut i = Input::new("", t, cx);
                i.set(&start(f), cx);
                i
            });
            cx.subscribe(&input, |_, _, e, cx| {
                if matches!(e, InputEvent::Changed) {
                    cx.notify();
                }
            })
            .detach();
            self.boxes.insert((n, f.id), input);
        }
    }

    pub fn given(&self, id: &str, cx: &gpui::App) -> String {
        let n = self.sum;
        let Some(f) = SUMS[n].fields.iter().find(|f| f.id == id) else { return String::new() };
        match (&f.ask, self.boxes.get(&(n, f.id))) {
            (Ask::Number { .. }, Some(b)) => b.read(cx).text().to_string(),
            _ => self.picks.get(&(n, f.id)).map_or_else(|| start(f), |p| p.to_string()),
        }
    }

    pub(crate) fn copy_sum(&mut self, cx: &mut Context<Self>) {
        let s = &SUMS[self.sum];
        let given = |f: &str| self.given(f, cx);
        let mut t = format!("# {}\n\n## Inputs\n", s.name);
        for f in s.fields.iter().filter(|f| shown(s, f, &given)) {
            let v = given(f.id);
            t += &format!("- {}: {}\n", f.name, said(f, &v));
            if let Some(m) = source(f, &v) {
                t += &format!("  Source of its values: {m}\n");
            }
        }
        t += "\n## Results\n";
        match full(s, &given, None) {
            Ok((v, notes)) => {
                notes.stops.iter().for_each(|(_, why)| t += &format!("{} {why}\n", unused(&notes, why)));
                notes.taken.iter().for_each(|x| t += &format!("{x}\n"));
                v.iter().for_each(|o| t += &format!("- {}: {} ({})\n", o.name, with_worst(o, &notes), o.how));
                let open: Vec<_> = notes.missed.iter().filter(|m| !m.worked).collect();
                if !open.is_empty() {
                    t += "\n## Not checked, and it can govern\n";
                    open.iter().for_each(|m| t += &format!("- {}: {}\n", m.name, m.why));
                }
            }
            Err(e) => t += &format!("{e}\n"),
        }
        t += "\n## Not included\n";
        s.leaves_out.iter().for_each(|l| t += &format!("- {l}\n"));
        t += "\nCalculated by Statics. Whether the part is acceptable is for the engineer to decide.\n";
        cx.write_to_clipboard(ClipboardItem::new_string(t));
        self.say("Copied: inputs, formulas and results.", true, cx);
    }

    pub fn sums_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let s = &SUMS[self.sum];
        let given = |f: &str| self.given(f, cx);
        let out = full(s, &given, None);
        let list = quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(224.)).min_h_0().child(div().px_3().pt_2p5().pb_1p5().child(small_title(t, "Calculations"))).child(
            div().id("sums").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().px_1p5().pb_2().children(SUMS.iter().enumerate().map(|(i, x)| {
                let on = i == self.sum && !self.vn_on && self.written_on.is_none();
                quarter_kit::reach(t, div().id(x.id)).role(Role::Button).aria_label(x.name).aria_selected(on).flex().flex_none().items_center().gap_2().h(px(30.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                    .child(icon("equal", 14., c(if on { t.ink } else { t.ink_3 }))).child(x.name)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        (s.sum, s.open_choice, s.vn_on, s.written_on) = (i, None, false, None);
                        s.sum_boxes(cx);
                        cx.notify();
                    }))
            }))
            // The V-n diagram is read from a file, so it has a page of its own beside the sums.
            .child({
                let on = self.vn_on;
                quarter_kit::reach(t, div().id("sum-vn")).role(Role::Button).aria_label("V-n diagram").aria_selected(on).flex().flex_none().items_center().gap_2().h(px(30.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                    .child(icon("equal", 14., c(if on { t.ink } else { t.ink_3 }))).child("V-n diagram")
                    .on_click(cx.listener(|s, _, _, cx| {
                        (s.vn_on, s.open_choice, s.written_on) = (true, None, None);
                        s.vn_wake(cx);
                        cx.notify();
                    }))
            })
            .child(self.written_list(cx)),
        );
        if let Some(kind) = self.written_on {
            return quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(list).child(self.written_page(kind, cx));
        }
        if self.vn_on {
            return quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(list).child(self.vn_page(cx));
        }
        let fields = quarter_kit::dock::region(t).id("fields").flex().flex_col().flex_none().w(px(if self.narrow() { 320. } else { 392. })).min_h_0().overflow_y_scroll().follows_focus().p_4().gap_2()
            .child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(s.name))
            .child(div().pb_1().text_color(c(t.ink_2)).line_height(relative(1.4)).child(s.about))
            .children(s.fields.iter().filter(|f| shown(s, f, &given)).map(|f| self.field(f, cx)));
        let results = match &out {
            Err(e) => div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().child(e.clone())).into_any_element(),
            Ok((v, notes)) => {
                // What may not be used, or is not safe from what the sum leaves out, keeps its number here, and loses its green sign.
                let want = quarter_units::read(&given("want"), quarter_units::Kind::NUMBER, "").ok();
                let v = graded(v, notes, want);
                div().flex().flex_col().gap_3().children(notes.stops.iter().map(|(_, why)| div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().child(why.clone()))))
                    .children(notes.missed.iter().filter(|m| !m.worked).map(|m| div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge)))
                        .child(div().flex_1().min_w_0().child(div().flex().gap_2().child(div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(c(t.changed_ink)).child("Not checked")).child(div().flex_1().min_w_0().child(m.name))).child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(m.why.clone())))))
                    .children(notes.taken.iter().map(|x| div().flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_edge))).child(div().flex_1().child(x.clone()))))
                    .child(self.results(&v, notes)).into_any_element()
            }
        };
        quarter_kit::dock::split(t).flex_1().min_w_0().min_h_0().child(list).child(fields).child(
            quarter_kit::dock::region(t).id("results").debug_selector(|| "sum-results".into()).flex().flex_col().flex_1().min_w_0().min_h_0().overflow_y_scroll().follows_focus()
                .children(self.drawing(&given))
                .child(
                    div().flex().flex_col().flex_none().p_4().gap_3()
                        .child(div().flex().items_center().gap_2().child(div().flex_1().child(small_title(t, "Results")))
                            .when(KINDS.contains(&s.id), |d| d.child(button(t, "sum-sheet", "Add to a sheet", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sum_to_sheet(cx)))))
                            .child(button(t, "copy-sum", "Copy calculation", Some("copy"), Kind::Quiet, cx.listener(|s, _, _, cx| s.copy_sum(cx)))))
                        .child(results)
                        .child(div().pt_1().child(small_title(t, "Not included in this calculation")))
                        .children(s.leaves_out.iter().map(|l| div().flex().items_start().gap_2().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(div().pt(px(6.)).child(icon("dot", 8., c(t.ink_3)))).child(div().flex_1().child(*l))))
                        .child(div().pt_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child("A green sign needs a result that holds even with what is left out. Where an allowance is named, its worst value stands beside the number, and the sign is not green."))
                        .child(div().pt_1().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(if KINDS.contains(&s.id) { "For a report, press Add to a sheet: there you enter your material, its source and your limits. Material values come from the sources listed below them, not from your supplier. Statics compares values with limits. Whether the part is acceptable is your decision." } else { "This calculation is not on calculation sheets, so it has no report. Copy calculation takes it along as text. Material values come from the sources listed below them, not from your supplier. Statics compares values with limits. Whether the part is acceptable is your decision." })),
                ),
        )
    }

    fn field(&self, f: &'static Field, cx: &Context<Self>) -> AnyElement {
        let (t, n) = (&self.theme, self.sum);
        if let Ask::Number { unit, .. } = &f.ask {
            let input = self.boxes.get(&(n, f.id)).cloned();
            return div().flex().flex_none().items_center().gap_2()
                .child(div().flex_1().min_w_0().child(f.name))
                .child(div().flex_none().w(px(126.)).h(px(30.)).px_2().flex().items_center().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).children(input))
                .child(div().flex_none().w(px(34.)).text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).child(*unit))
                .into_any_element();
        }
        let (all, at) = (words(&f.ask), self.given(f.id, cx).parse::<usize>().unwrap_or(0));
        let open = self.open_choice == Some(f.id);
        div().flex().flex_col().flex_none().gap_1()
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(f.name))
            .child(
                quarter_kit::reach(t, div().id(f.id)).role(Role::Button).aria_label(f.name).aria_expanded(open).flex().items_center().h(px(30.)).px_2p5().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).cursor_pointer().hover(|h| h.bg(c(quarter_kit::tokens::colour(t, "fill_hover"))))
                    .child(div().flex_1().min_w_0().truncate().child(all.get(at).copied().unwrap_or_default())).child(icon(if open { "chevron-up" } else { "chevron-down" }, 14., c(t.ink_3)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.open_choice = if s.open_choice == Some(f.id) { None } else { Some(f.id) };
                        cx.notify();
                    })),
            )
            .children(source(f, &at.to_string()).map(|s| div().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(s)))
            .when(open, |d| {
                d.child(div().flex().flex_col().rounded(px(10.)).p_1().children(listed_words(&f.ask).into_iter().map(|(i, w)| {
                    quarter_kit::reach(t, div().id(SharedString::from(format!("{} {i}", f.id)))).role(Role::ListItem).aria_label(w).flex().items_center().min_h(px(26.)).px_2().rounded(px(10.)).cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).when(i == at, |d| d.text_color(c(t.ink)).font_weight(FontWeight::MEDIUM)).child(w)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.picks.insert((s.sum, f.id), i);
                            s.open_choice = None;
                            cx.notify();
                        }))
                })))
            })
            .into_any_element()
    }

    fn results(&self, v: &[Out], notes: &Notes) -> Div {
        let t = &self.theme;
        let look = |g: Grade| match g {
            Grade::Over => ("circle-x", t.removed_edge, t.removed_bg),
            Grade::Near => ("alert", t.changed_edge, t.changed_bg),
            Grade::Good => ("circle-check", t.added_edge, t.added_bg),
            Grade::Plain => ("equal", t.ink_3, t.surface),
        };
        let (big, rest): (Vec<&Out>, Vec<&Out>) = v.iter().partition(|o| o.grade != Grade::Plain);
        div().flex().flex_col().gap_3()
            .child(div().flex().flex_wrap().gap_2().children(big.into_iter().map(|o| {
                let (name, ink, bg) = look(o.grade);
                div().flex().flex_col().flex_1().min_w(px(210.)).p_3().rounded(px(16.)).bg(c(bg))
                    .child(div().flex().items_center().gap_1p5().child(icon(name, 15., c(ink))).child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(o.name.clone())))
                    .child(div().pt_1().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(if o.kind == quarter_units::Kind::NUMBER { format!("{} ×", o.text()) } else { o.text() }))
                    .when(notes.worst(o).is_some(), |d| d.child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_2)).child(with_worst(o, notes))))
                    .child(div().text_size(px(quarter_kit::scale::NOTE)).font_family(t.font_mono).text_color(c(t.ink_3)).child(o.how))
            })))
            .child(div().flex().flex_col().rounded(px(16.)).overflow_hidden().children(rest.into_iter().enumerate().map(|(i, o)| {
                div().flex().items_center().gap_3().px_3().py_1p5().rounded(px(8.)).when(i % 2 == 1, |d| d.bg(c(t.surface_sunken)))
                    // With no room for both beside the number, the formula goes under the name.
                    .child(div().flex().flex_wrap().flex_1().min_w_0().items_center().gap_x_3()
                        .child(div().flex_1().min_w(px(120.)).child(o.name.clone()))
                        .child(div().flex_1().min_w(px(80.)).text_size(px(quarter_kit::scale::NOTE)).font_family(t.font_mono).text_color(c(t.ink_3)).child(o.how)))
                    .child(div().debug_selector(move || format!("sum-value-{i}")).flex_none().w(px(110.)).text_right().font_weight(FontWeight::SEMIBOLD).child(o.text()))
            })))
    }

    /// The case as a small drawing: what holds it, what pushes it, and its cross section.
    fn drawing(&self, given: &dyn Fn(&str) -> String) -> Option<Div> {
        let s = &SUMS[self.sum];
        let how = match s.id {
            "beam" => given("how").parse::<usize>().ok()?,
            "arm" => 10,
            "column" => 20 + given("ends").parse::<usize>().ok()?,
            _ => return None,
        };
        let mm = |id: &str| quarter_units::read(&given(id), quarter_units::Kind::LENGTH, "mm").unwrap_or(0.) as f32 * 1e3;
        let cut = (given("section").parse::<usize>().unwrap_or(0), mm("b"), mm("h"), mm("d"), mm("t"), mm("w"));
        let t = self.theme.clone();
        Some(div().flex_none().mx_4().mt_4().h(px(190.)).rounded(px(16.)).overflow_hidden().bg(c(quarter_kit::tokens::colour(&t, "fill"))).child(canvas(|_, _, _| (), move |b, (), w, _| draw(how, cut, &t, b, w)).size_full()))
    }
}

type Cut = (usize, f32, f32, f32, f32, f32);

fn draw(how: usize, cut: Cut, t: &Theme, b: Bounds<Pixels>, w: &mut Window) {
    let (ink, blue, soft) = (c(t.ink_2), c(t.action), c(quarter_kit::tokens::colour(&t, "fill_hover")));
    let at = |x: f32, y: f32| b.origin + point(px(x), px(y));
    let wide = f32::from(b.size.width) - 190.;
    let line = |w: &mut Window, p: &[(f32, f32)], thick: f32, ink: gpui::Hsla| {
        let mut q = PathBuilder::stroke(px(thick));
        p.iter().enumerate().for_each(|(i, p)| if i == 0 { q.move_to(at(p.0, p.1)) } else { q.line_to(at(p.0, p.1)) });
        if let Ok(q) = q.build() {
            w.paint_path(q, ink);
        }
    };
    let push = |w: &mut Window, x: f32, y: f32, long: f32| {
        line(w, &[(x, y - long), (x, y - 3.)], 2., blue);
        line(w, &[(x - 5., y - 10.), (x, y - 2.), (x + 5., y - 10.)], 2., blue);
    };
    let wall = |w: &mut Window, x: f32, y: f32, left: bool| {
        line(w, &[(x, y - 30.), (x, y + 30.)], 2., ink);
        for i in 0..7 {
            let y = y - 28. + i as f32 * 9.;
            line(w, &[(x, y), (x + if left { -8. } else { 8. }, y + 7.)], 1., ink);
        }
    };
    let foot = |w: &mut Window, x: f32, y: f32| line(w, &[(x, y), (x - 9., y + 15.), (x + 9., y + 15.), (x, y)], 1.5, ink);
    let (l, r, y) = (40., (wide - 30.).max(120.), 98.);
    let bend = |w: &mut Window, f: &dyn Fn(f32) -> f32| {
        let p: Vec<(f32, f32)> = (0..=40).map(|i| { let k = i as f32 / 40.; (l + (r - l) * k, y + f(k) * 22.) }).collect();
        for pair in p.windows(2).step_by(2) {
            line(w, pair, 1.5, c(t.ink_3));
        }
    };
    w.paint_quad(fill(Bounds::new(at(l, y - 5.), size(px(r - l), px(10.))), soft).corner_radii(px(2.)));
    w.paint_quad(gpui::outline(Bounds::new(at(l, y - 5.), size(px(r - l), px(10.))), ink, gpui::BorderStyle::Solid));
    let spread = |w: &mut Window| {
        line(w, &[(l + 4., y - 34.), (r - 4., y - 34.)], 2., blue);
        (0..9).for_each(|i| push(w, l + 4. + (r - l - 8.) * i as f32 / 8., y - 5., 29.));
    };
    let held = |k: f32| k * k * (3. - k) / 2.;
    match how {
        0 | 1 | 10 => {
            bend(w, &|k| held(k) * 1.6);
            wall(w, l, y, true);
            match how {
                1 => spread(w),
                10 => {
                    w.paint_quad(fill(Bounds::centered_at(at(r - 8., y - 17.), size(px(26.), px(22.))), blue).corner_radii(px(4.)));
                    line(w, &[(r - 42., y - 34.), (r + 26., y - 34.)], 2.5, blue);
                }
                _ => push(w, r - 4., y - 5., 44.),
            }
        }
        2 | 3 => {
            bend(w, &|k| (k * std::f32::consts::PI).sin() * 1.3);
            foot(w, l + 6., y + 5.);
            foot(w, r - 6., y + 5.);
            if how == 2 { push(w, (l + r) / 2., y - 5., 44.) } else { spread(w) }
        }
        4 => {
            bend(w, &|k| (1. - (k * std::f32::consts::TAU).cos()) / 2. * 1.1);
            wall(w, l, y, true);
            wall(w, r, y, false);
            push(w, (l + r) / 2., y - 5., 44.);
        }
        _ => {
            // A column, lying on its side.
            let ends = how - 20;
            bend(w, &|k| match ends { 0 => (k * std::f32::consts::PI).sin() * 1.5, 1 => held(k) * 1.6, _ => (1. - (k * std::f32::consts::TAU).cos()) / 2. * 1.3 });
            if ends == 0 { foot(w, l + 2., y + 5.) } else { wall(w, l, y, true) }
            if ends == 3 { wall(w, r, y, false) }
            line(w, &[(r + 34., y), (r + 5., y)], 2., blue);
            line(w, &[(r + 12., y - 5.), (r + 4., y), (r + 12., y + 5.)], 2., blue);
        }
    }
    // The cross section, to its own scale.
    let (kind, bw, h, d, th, web) = cut;
    let (sx, sy) = (f32::from(b.size.width) - 84., 95.);
    let big = if kind == 1 || kind == 2 { d } else { bw.max(h) };
    if !(big > 0.) || !big.is_finite() {
        return;
    }
    let k = 96. / big;
    let quad = |w: &mut Window, bw: f32, h: f32, bg: gpui::Hsla, round: f32| {
        let q = Bounds::centered_at(at(sx, sy), size(px(bw * k), px(h * k)));
        w.paint_quad(fill(q, bg).corner_radii(px(round * k)));
        w.paint_quad(gpui::outline(q, ink, gpui::BorderStyle::Solid).corner_radii(px(round * k)));
    };
    let back = c(quarter_kit::tokens::colour(t, "fill"));
    match kind {
        0 => quad(w, bw, h, soft, 0.),
        1 => quad(w, d, d, soft, d / 2.),
        2 => {
            quad(w, d, d, soft, d / 2.);
            let i = (d - 2. * th).max(0.);
            quad(w, i, i, back, i / 2.);
        }
        3 => {
            quad(w, bw, h, soft, 0.);
            quad(w, (bw - 2. * th).max(0.), (h - 2. * th).max(0.), back, 0.);
        }
        _ => {
            let (a, v, f, g) = (bw * k / 2., h * k / 2., th * k, web * k / 2.);
            let p = [(-a, -v), (a, -v), (a, -v + f), (g, -v + f), (g, v - f), (a, v - f), (a, v), (-a, v), (-a, v - f), (-g, v - f), (-g, -v + f), (-a, -v + f), (-a, -v)].map(|(x, y)| (sx + x, sy + y));
            let mut q = PathBuilder::fill();
            p.iter().enumerate().for_each(|(i, p)| if i == 0 { q.move_to(at(p.0, p.1)) } else { q.line_to(at(p.0, p.1)) });
            if let Ok(q) = q.build() {
                w.paint_path(q, soft);
            }
            line(w, &p, 1., ink);
        }
    }
}

#[cfg(test)]
mod grade_tests {
    use statics::sums::{Grade, SUMS, full};

    /// S235 bar 20 x 10 mm, 400 mm, pinned, 10.4 kN: 2.08 bare against a required 2, about 1.28 with the bow of curve d. No
    /// green sign for it.
    #[test]
    fn a_column_that_holds_only_without_its_bow_has_no_green_sign() {
        let s = SUMS.iter().find(|s| s.id == "column").unwrap();
        let given = |id: &str| match id { "ends" => "0", "l" => "400", "f" => "10.4 kN", "section" => "0", "b" => "20", "h" => "10", "material" => "3", "want" => "2", _ => "" }.to_string();
        let (v, notes) = full(s, &given, None).unwrap();
        let bare = v.iter().find(|o| o.id == "buckle").unwrap();
        assert_eq!(bare.grade, Grade::Good, "the bare value is over 2: {}", bare.value);
        let shown = super::graded(&v, &notes, Some(2.));
        let o = shown.iter().find(|o| o.id == "buckle").unwrap();
        assert_ne!(o.grade, Grade::Good, "{} is shown green, and is {:?} with the bow", o.value, notes.worst(o));
        assert!(super::with_worst(o, &notes).contains("down to"), "{}", super::with_worst(o, &notes));
    }

    /// A bolted joint with a shear load and an empty friction: the copied text says that slip was not checked, and the proof load keeps its number.
    #[test]
    fn an_empty_box_is_no_calculation_that_is_not_valid() {
        let s = SUMS.iter().find(|s| s.id == "bolt").unwrap();
        let given = |id: &str| if id == "mu" { String::new() } else { s.fields.iter().find(|f| f.id == id).map(statics::sums::start).unwrap_or_default() };
        let (v, notes) = full(s, &given, None).unwrap();
        assert!(v.iter().any(|o| o.id == "proof") && v.iter().all(|o| o.id != "slip"));
        let why = &notes.stops.iter().find(|x| x.0.contains(&"slip")).unwrap().1;
        assert_eq!(super::unused(&notes, why), "Not all results were checked.");
        assert_eq!(super::unused(&notes, "The stress is above yield."), "This calculation is not valid here.");
    }

    /// A 6 m steel bar held at one end with 1 N at its tip: its own weight takes it past yield. Not green, but failed.
    #[test]
    fn a_beam_that_its_own_weight_breaks_is_shown_failed() {
        let s = SUMS.iter().find(|s| s.id == "beam").unwrap();
        let given = |id: &str| match id { "how" => "0", "l" => "6000", "f" => "1", "section" => "0", "b" => "20", "h" => "10", "material" => "3", "weight" => "0", "want" => "2", "change" => "1", _ => "" }.to_string();
        let (v, notes) = full(s, &given, None).unwrap();
        let shown = super::graded(&v, &notes, Some(2.));
        let o = shown.iter().find(|o| o.id == "yield").unwrap();
        assert_eq!(o.grade, Grade::Over, "{} with {:?}", o.value, notes.worst(o));
    }
}
