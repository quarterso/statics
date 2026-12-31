//! Standard parts: pick a screw, a nut, a washer or a bearing, see its sizes and the holes that it needs, and open it as
//! a part.

use gpui::{Context, Div, Entity, FontWeight, Role, SharedString, Stateful, div, prelude::*, px, relative};
use quarter_kit::FollowsFocus;
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::{Kind, button, c, icon, small_title};
use statics::stock::{FAMILIES, Family, HOLES, Pick, find, lengths};

use crate::state::{Page, Statics};

pub struct Shelf {
    pub find: Entity<Input>,
    pick: Pick,
}

impl Statics {
    pub fn open_stock(&mut self, cx: &mut Context<Self>) {
        if self.stock.is_none() {
            let theme = self.theme.clone();
            let input = cx.new(|cx| Input::new("M3 x 12, M5 washer, 608", theme, cx));
            cx.subscribe(&input, |s: &mut Self, i, e, cx| if matches!(e, InputEvent::Changed) {
                let found = find(i.read(cx).text());
                if let (Some(k), Some(p)) = (&mut s.stock, found.first()) {
                    k.pick = *p;
                }
                cx.notify();
            })
            .detach();
            self.stock = Some(Shelf { find: input, pick: Pick::new(FAMILIES[0], 2) });
        }
        self.page = Page::Stock;
        cx.notify();
    }

    fn take_stock(&mut self, p: Pick, cx: &mut Context<Self>) {
        if let Some(k) = &mut self.stock {
            k.pick = p;
        }
        cx.notify();
    }

    pub fn stock_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some(k) = &self.stock else { return div() };
        let p = k.pick;
        let typed = k.find.read(cx).text().trim().to_string();
        let found = find(&typed);
        // The list then shows the families, and the part at the right is the one from before: it has to be said.
        let none = (found.is_empty() && !typed.is_empty()).then(|| format!("No part matches \"{}\". Type a size and a kind, such as M5 washer, or choose a kind below.", typed.chars().take(30).collect::<String>()));
        let row = |id: SharedString, name: String, about: &'static str, on: bool, to: Pick| -> Stateful<Div> {
            quarter_kit::reach(t, div().id(id)).role(Role::ListItem).aria_label(SharedString::from(name.clone())).aria_selected(on).flex().flex_none().items_center().gap_2().h(px(32.)).px_2().mx_1().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(t.surface_selected)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().flex_1().min_w_0().truncate().child(name)).child(div().flex_none().text_size(px(quarter_kit::scale::NOTE)).text_color(c(t.ink_3)).child(about)).on_click(cx.listener(move |s, _, _, cx| s.take_stock(to, cx)))
        };
        let list = if found.is_empty() {
            FAMILIES.iter().enumerate().map(|(i, f)| row(format!("family {i}").into(), f.title().into(), f.standard(), p.family == *f, Pick::new(*f, if p.family.rows().len() == f.rows().len() { p.row } else { 2.min(f.rows().len() - 1) }))).collect::<Vec<_>>()
        } else {
            found.iter().take(60).enumerate().map(|(i, x)| row(format!("found {i}").into(), x.name(), x.family.title(), *x == p, *x)).collect()
        };
        let left = quarter_kit::dock::region(t).flex().flex_col().flex_none().w(px(290.)).min_h_0()
            .child(div().flex().flex_none().items_center().gap_1p5().m_2().h(px(30.)).px_2().rounded(px(10.)).bg(c(t.surface_hover)).child(icon("search", 13., c(t.ink_3))).child(div().flex_1().min_w_0().child(k.find.clone())))
            .children(none.map(|words| div().debug_selector(|| "stock-none".into()).flex_none().px_3().pb_2().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.changed_ink)).child(words)))
            .child(div().id("stock-list").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().pb_2().children(list));
        let chip = |id: SharedString, name: String, on: bool, to: Pick| {
            quarter_kit::reach(t, div().id(id)).role(Role::RadioButton).aria_label(SharedString::from(name.clone())).aria_selected(on).flex().items_center().justify_center().min_w(px(44.)).h(px(28.)).px_2().rounded(px(10.)).cursor_pointer().when(on, |d| d.bg(c(quarter_kit::tokens::colour(&t, "fill_hover"))).text_color(c(t.ink)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover)))).child(name).on_click(cx.listener(move |s, _, _, cx| s.take_stock(to, cx)))
        };
        let sizes = p.family.rows().iter().enumerate().map(|(i, r)| {
            let mut to = Pick::new(p.family, i);
            // The length stays when the other size is made in it.
            if lengths(p.family, i).contains(&p.long) {
                to.long = p.long;
            }
            chip(format!("size {i}").into(), r.name.into(), i == p.row, to)
        });
        let long = lengths(p.family, p.row);
        let longs = long.iter().map(|l| chip(format!("long {l}").into(), format!("{l}"), *l == p.long, Pick { long: *l, ..p })).collect::<Vec<_>>();
        let name = p.name();
        let right = quarter_kit::dock::region(t).flex_1().min_w_0().min_h_0().child(div().id("stock").size_full().overflow_y_scroll().follows_focus().child(div().flex().flex_col().gap_3().max_w(px(820.)).p_6()
            .child(div().child(div().text_size(px(quarter_kit::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(name.clone())).child(div().text_color(c(t.ink_3)).child(p.family.title())))
            .child(small_title(t, "Size")).child(div().flex().flex_wrap().gap_1p5().children(sizes))
            .when(!longs.is_empty(), |d| d.child(small_title(t, "Length, mm")).child(div().flex().flex_wrap().gap_1p5().children(longs)))
            .child(div().flex().gap_2().pt_2()
                .child(button(t, "stock-draw", "Open as part", Some("box"), Kind::Primary, cx.listener(move |s, _, _, cx| s.leave(cx, move |s, cx| {
                    match quarter_model::Doc::read(&p.part()) {
                        Ok(d) => s.draw_open(d, None, cx),
                        Err(e) => s.say(format!("Could not be displayed: {e}"), false, cx),
                    }
                }))))
                .child(button(t, "stock-assembly", "Add to assembly", Some("layers"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.asm_add_stock(p, cx))).debug_selector(|| "stock-assembly".into()))
                .child(button(t, "stock-name", "Copy name", Some("copy"), Kind::Quiet, cx.listener(move |s, _, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(p.name()));
                    s.say("Copied as a BOM line.", true, cx);
                }))))
            .child(div().flex().flex_col().pt_2().children(p.facts().into_iter().map(|(a, b)| div().flex().items_start().gap_3().py_1p5().child(div().flex_none().w(px(240.)).text_color(c(t.ink_2)).child(a)).child(div().flex_1().font_weight(FontWeight::MEDIUM).child(b)))))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).line_height(relative(1.45)).child(format!("Dimensions: {}, from {}. {}.", p.family.standard(), p.family.source(), if p.family == Family::Bearing { "The names are those of ISO 15" } else { HOLES })))
            .child(div().text_size(px(quarter_kit::scale::LABEL)).text_color(c(t.ink_3)).line_height(relative(1.45)).child("Nominal dimensions of the standard. Real parts vary within its tolerances, so measure before you machine an expensive part. Threads are modeled as plain cylinders, so the mass is slightly higher than that of a real screw."))));
        quarter_kit::dock::split(t).flex_1().min_h_0().min_w_0().child(left).child(right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part on the shelf can be drawn, and weighs what its sizes say.
    #[test]
    fn every_standard_part_can_be_made() {
        for f in FAMILIES {
            for row in 0..f.rows().len() {
                let p = Pick::new(f, row);
                let doc = quarter_model::Doc::read(&p.part()).unwrap_or_else(|e| panic!("{}: {e}", p.name()));
                let (_, b) = quarter_model::Engine::default().build(doc, false);
                assert!(b.wrong.is_empty(), "{}: {:?}", p.name(), b.wrong);
                assert!(b.volume.is_some_and(|v| v > 1.), "{}", p.name());
            }
        }
        // An M8 x 30 cap screw: a shank of 1508, a head of 1062 and a key of 125 cubic millimetres.
        let p = Pick { family: FAMILIES[0], row: 6, long: 30. };
        let (_, b) = quarter_model::Engine::default().build(quarter_model::Doc::read(&p.part()).unwrap(), false);
        assert!((b.volume.unwrap() - 2445.).abs() < 5., "{:?}", b.volume);
    }
}
