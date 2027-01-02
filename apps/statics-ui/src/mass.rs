//! Job 21 in the window: beside a STEP file with more than one use, the mass of the assembly. Every use of every part at
//! its own place, the density of each from the file or from a densities list that the person opens, and the total only
//! when every use is counted. Copy as text gives the same words as `statics mass`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gpui::{AnyElement, ClipboardItem, Context, FontWeight, div, prelude::*, px};
use quarter_kit::FollowsFocus;
use quarter_kit::{Kind, button, c, small_title};
use quarter_solid::step::Assembly;
use statics::margins::Say;
use statics::mass::Rollup;

use crate::state::{Behind, Next, Statics, can_read, name_of, shut};

/// Where the STEP text comes from: a file, read again for the sum, or an example.
#[derive(Clone)]
pub enum Source {
    File(PathBuf),
    Text(Arc<String>),
}

/// The size and the time of a file, to tell whether it changed since it was read.
pub type Stamp = Option<(u64, SystemTime)>;

pub fn stamp(p: &Path) -> Stamp {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// The uses of the parts, as the reading of the picture found them, so that the file is parsed once. With the stamp of the
/// file before it was read.
pub type Parsed = Arc<Mutex<Option<(Stamp, Result<Assembly, String>)>>>;

pub struct Mass {
    pub title: String,
    pub source: Source,
    /// The densities list that the person opened: its name and its text.
    pub list: Option<(String, String)>,
    /// The file of that list, as it was when it was read.
    pub list_of: Option<(PathBuf, Behind)>,
    /// None while it is added up.
    pub result: Option<Result<Rollup, String>>,
    /// The last sum found more than one use. Only then is the panel shown, and only then does the part page leave the mass
    /// to it. A file of one part keeps the mass of the part page, with its material.
    pub assembly: bool,
    /// What the clash check of this assembly found: each line with its result.
    pub clash: Option<Result<Vec<(Option<Say>, String)>, String>>,
    ticket: u64,
    pub once: Option<Parsed>,
    /// The page is still reading the file, and the sum waits for what it finds.
    pub waiting: bool,
}

/// The tickets of the sums, for every panel the window has had.
static TICKETS: AtomicU64 = AtomicU64::new(0);

impl Mass {
    pub fn new(title: String, source: Source) -> Mass {
        Mass { title, source, list: None, list_of: None, result: None, assembly: false, clash: None, ticket: 0, once: None, waiting: false }
    }

    /// The words that Copy as text puts on the clipboard.
    pub fn text(&self) -> Option<String> {
        match &self.result {
            Some(Ok(r)) => Some(r.text()),
            Some(Err(e)) => Some(format!("Mass of the assembly {}: not added up. {e}\n", self.title)),
            None => None,
        }
    }
}

/// Whether a part is read as STEP, and so as an assembly.
pub fn is_step(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".step") || n.ends_with(".stp") || n.ends_with(".p21")
}

/// The example: two boxes, A with its steel in the file and B from a densities list. Worked out by hand in
/// apps/statics/tests/mass.rs: 0.9578 kg.
pub const BOXES_LIST: &str = "part,density\nB,2.7 g/cm3\nend of the densities\n";

pub fn boxes() -> String {
    use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density: Some((7.85, "Steel")) }, Piece { name: "B", size: [40., 40., 40.], density: None }];
    boxes(&pieces, &[Group { name: "two boxes", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }, Put { piece: 1, at: [200., 0., 0.], z: [0., 0., 1.], x: [0., 1., 0.] }] }])
}

impl Statics {
    /// Adds up the assembly that is open, again: after it opens, and after a densities list is opened.
    pub fn mass_run(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.part.as_mut().and_then(|p| p.mass.as_mut()) else { return };
        // One counter for every sum the window starts, for every file: a slow sum for a file that is no longer open has a
        // ticket that no panel has, so it never lands in another one.
        m.ticket = TICKETS.fetch_add(1, Ordering::Relaxed) + 1;
        m.result = None;
        if m.waiting {
            return cx.notify();
        }
        let (ticket, source, list, title, once) = (m.ticket, m.source.clone(), m.list.clone(), m.title.clone(), m.once.clone());
        let work = cx.background_executor().spawn(async move {
            let list = list.as_ref().map(|(n, t)| (n.as_str(), t.as_str()));
            match source {
                Source::Text(t) => statics::mass::roll(&title, &t, list),
                Source::File(p) => {
                    let kept = once.as_ref().map(|o| o.lock().unwrap_or_else(|e| e.into_inner()));
                    match kept.as_ref().and_then(|k| k.as_ref()) {
                        Some((seen, found)) if seen.is_some() && *seen == stamp(&p) => statics::mass::roll_of(&title, found.as_ref().map_err(Clone::clone), list),
                        // It changed since the picture was read, or there is none: it is read now.
                        _ => quarter_kit::disk::read_whole(&p, quarter_kit::disk::LARGEST_PART).map_err(|e| format!("{} could not be read: {e}", name_of(&p))).and_then(|b| statics::mass::roll(&title, &String::from_utf8_lossy(&b), list)),
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let r = work.await;
            this.update(cx, |s, cx| s.mass_done(ticket, r, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// A sum that is done goes into the panel that asked for it, and only that one.
    pub fn mass_done(&mut self, ticket: u64, r: Result<Rollup, String>, cx: &mut Context<Self>) {
        if let Some(m) = self.part.as_mut().and_then(|p| p.mass.as_mut())
            && m.ticket == ticket
        {
            // A sum that fails says nothing new about the file, so what the last one found stays.
            if let Ok(x) = &r {
                m.assembly = x.rows.len() > 1;
            }
            m.result = Some(r);
            let beside = m.assembly;
            let page = self.part.as_ref().map(|p| p.page.clone());
            if let Some(page) = page {
                page.update(cx, |p, cx| {
                    p.mass_beside = beside;
                    cx.notify();
                });
            }
            cx.notify();
        }
    }

    /// Hides the mass panel, or shows it again. It stays so for the next part.
    pub fn mass_toggle(&mut self, cx: &mut Context<Self>) {
        self.mass_hidden = !self.mass_hidden;
        cx.notify();
    }

    /// Looks whether two bodies of the assembly are in each other. The answer goes into the panel only when the same file is still open.
    pub fn mass_clash(&mut self, cx: &mut Context<Self>) {
        self.part_files(true, cx);
        let Some(m) = self.part.as_ref().and_then(|p| p.mass.as_ref()) else { return };
        let (title, source) = (m.title.clone(), m.source.clone());
        // The file as it is before it is read.
        let of = |s: &Source| match s { Source::File(p) => stamp(p), Source::Text(_) => None };
        let (seen, name, from) = (of(&source), title.clone(), source.clone());
        quarter_kit::work::run(self, |s| &mut s.clashing, "Checking for clashes", cx, move |_: &quarter_kit::work::Signal| {
            let bytes = match &from {
                Source::File(p) => quarter_kit::disk::read_whole(p, quarter_kit::disk::LARGEST_PART).map_err(|e| format!("{} could not be read: {e}", name_of(p)))?,
                Source::Text(t) => t.as_bytes().to_vec(),
            };
            // An example has a name without the ending that says what it is.
            let name = match &from { Source::File(p) => name_of(p), Source::Text(_) => "example.step".to_string() };
            let job = statics::clash::run(&name, &bytes)?;
            let mut lines: Vec<(Option<Say>, String)> = job.checks.iter().map(|c| (Some(c.say), format!("{}: {}", c.name, c.detail))).collect();
            lines.extend(job.values.iter().map(|(n, v, u)| (None, format!("{n}: {} {u}", quarter_units::number(*v)).trim_end().to_string())));
            lines.extend(job.notes.iter().map(|n| (None, n.clone())));
            Ok::<_, String>(lines)
        }, move |s, found: Result<Vec<(Option<Say>, String)>, String>, cx| {
            if of(&source) != seen {
                return s.say("No clash result: the file changed while it was checked. Check it again.", false, cx);
            }
            if let Some(m) = s.part.as_mut().and_then(|p| p.mass.as_mut()).filter(|m| m.title == name) {
                m.clash = Some(found);
            }
            cx.notify();
        });
        cx.notify();
    }

    /// The parts of the assembly with their levels, quantities and masses, as a table.
    pub fn mass_bom(&mut self, cx: &mut Context<Self>) {
        // A last look: the numbers may be of the file before.
        self.part_files(true, cx);
        if let Some(w) = self.part.as_ref().and_then(|p| p.behind.held.clone()) {
            return self.say(format!("Not saved. {w}"), false, cx);
        }
        let Some(m) = self.part.as_ref().and_then(|p| p.mass.as_ref()) else { return };
        let Some(Ok(r)) = &m.result else { return self.say("Not saved: the parts are not added up.", false, cx) };
        let (csv, open) = (statics::bomfrom::csv(&r.rows), r.rows.len() - r.counted());
        let next = match &m.source { Source::File(p) => p.parent().map(Path::to_path_buf), Source::Text(_) => None };
        let stem = Path::new(&m.title).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(next.as_deref()), Some(&format!("{stem} BOM.csv")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(f))) = rx.await {
                let f = quarter_kit::save::with_extension(f, "csv");
                quarter_kit::save::used(&f);
                let wrote = statics::shop::replace(&f, csv.as_bytes());
                this.update(cx, |s, cx| match wrote {
                    Ok(()) => {
                        let told = format!("Saved {}.{}", f.display(), if open > 0 { format!(" {open} uses have no known mass, and it is blank there.") } else { String::new() });
                        quarter_kit::report::saved_as(&told, &f);
                        s.say(told, open == 0, cx);
                    }
                    Err(e) => s.say(format!("Not saved: {}: {e}.", name_of(&f)), false, cx),
                }).ok();
            }
        })
        .detach();
    }

    pub fn ask_densities(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open densities list".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await
                && let Some(f) = p.into_iter().next()
            {
                this.update(cx, |s, cx| _ = s.mass_densities(&f, cx)).ok();
            }
        })
        .detach();
    }

    /// Opens a densities list for the assembly that is open. One that cannot be read, or is cut, is refused and the one
    /// before stays. True when it was [`shut`].
    pub fn mass_densities(&mut self, f: &Path, cx: &mut Context<Self>) -> bool {
        const MOST: u64 = 1 << 20;
        // Looked at before it is read: a change in between is then seen as one.
        let (name, of, mut locked) = (name_of(f), Behind::of([f]), false);
        let text = match std::fs::metadata(f) {
            Ok(m) if m.len() > MOST => Err("it is over 1 MB, too large for a densities list".to_string()),
            _ => std::fs::read(f).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| {
                locked = shut(&e);
                e.to_string()
            }).and_then(|t| statics::mass::densities(&t).map(|_| t)),
        };
        let t = match text {
            Ok(t) => t,
            Err(e) => {
                self.say(format!("{name} was not opened: {}", e.trim_end_matches('.')), false, cx);
                return locked;
            }
        };
        let Some(m) = self.part.as_mut().and_then(|p| p.mass.as_mut()) else { return false };
        (m.list, m.list_of) = (Some((name, t)), Some((f.to_path_buf(), of)));
        self.notice = None;
        self.mass_run(cx);
        false
    }

    /// Looks at the file of the densities list. When it changed, no mass that was added up with the list before is shown any more, and
    /// the file is read again as soon as nobody is writing it. One that cannot be read then is closed, and its file is
    /// still looked at. `now` does not wait for that. False when the list is not the one that the mass on the page was added up with.
    pub fn mass_files(&mut self, now: bool, cx: &mut Context<Self>) -> bool {
        let Some(m) = self.part.as_mut().and_then(|p| p.mass.as_mut()) else { return true };
        let Some((f, behind)) = &mut m.list_of else { return true };
        let next = behind.look(now);
        if next == Next::Same && !(behind.retry && can_read(f)) {
            return true;
        }
        let (f, moved) = (f.clone(), behind.held.clone().unwrap_or_default());
        // No sum has the ticket 0, so one that is on its way with the list before does not land either.
        (m.list, m.result, m.ticket) = (None, None, 0);
        if next == Next::Wait {
            cx.notify();
            return false;
        }
        let before = self.notice.take();
        let locked = self.mass_densities(&f, cx);
        let told = match self.notice.take() {
            Some((why, _)) => {
                if let Some((_, behind)) = self.part.as_mut().and_then(|p| p.mass.as_mut()).and_then(|m| m.list_of.as_mut()) {
                    behind.retry = locked;
                }
                self.mass_run(cx);
                format!("{moved} {why}. The densities list is closed. Statics opens it again when its file can be read.")
            }
            None => format!("{moved} The densities list was read again, and the mass is added up with it."),
        };
        let last = std::mem::replace(&mut self.mass_told, told.clone());
        self.say_behind(before, &last, told, cx);
        false
    }

    pub fn mass_copy(&mut self, cx: &mut Context<Self>) {
        // A last look: the numbers may be of the file before.
        self.part_files(true, cx);
        if let Some(w) = self.part.as_ref().and_then(|p| p.behind.held.clone()) {
            return self.say(format!("Not copied. {w}"), false, cx);
        }
        if !self.mass_files(true, cx) {
            return self.say_more("Nothing was copied. Look at the mass, then copy it again.".into(), cx);
        }
        match self.part.as_ref().and_then(|p| p.mass.as_ref()).and_then(Mass::text) {
            Some(t) => {
                cx.write_to_clipboard(ClipboardItem::new_string(t));
                self.say("The mass of the assembly is copied as text.", true, cx);
            }
            None => self.say("The mass is still being added up.", false, cx),
        }
    }

    /// The panel beside the part.
    pub fn mass_panel(&self, m: &Mass, cx: &mut Context<Self>) -> AnyElement {
        let t = &self.theme;
        let line = |a: &str, b: String| div().flex().items_start().gap_2().py(px(2.)).text_size(px(12.5)).child(div().flex_none().w(px(104.)).text_color(c(t.ink_3)).child(a.to_string())).child(div().flex_1().min_w_0().font_weight(FontWeight::MEDIUM).child(b));
        let quiet = |s: String| div().pt_1().text_size(px(12.)).text_color(c(t.ink_3)).child(s);
        let warn = |s: String| div().pt_1().text_size(px(12.)).text_color(c(t.changed_ink)).child(s);
        let mut body = div().flex().flex_col().gap_1();
        match &m.result {
            None => body = body.child(quiet("Adding up the parts…".into())),
            Some(Err(e)) => body = body.child(warn(format!("Not added up. {e}"))),
            Some(Ok(r)) => {
                body = body.child(quiet(format!("{} uses of {} parts, {} counted.", r.rows.len(), r.parts, r.counted())));
                if r.whole() {
                    body = body.child(line("Total mass", format!("{} kg", short(r.mass))));
                    if let Some(p) = r.centre {
                        body = body.child(line("Center of mass", format!("{:.1}, {:.1}, {:.1} mm", p[0] + 0., p[1] + 0., p[2] + 0.)));
                    }
                    if let Some(i) = r.inertia {
                        body = body.child(line("Inertia, kg·mm²", format!("Ixx {}, Iyy {}, Izz {}", short(i[0][0]), short(i[1][1]), short(i[2][2]))));
                    }
                } else {
                    let open = r.rows.len() - r.counted();
                    body = body.child(warn(format!("Total mass: Not checked. {open} of the {} uses {} not counted, so there is no total.", r.rows.len(), if open == 1 { "is" } else { "are" })));
                    for x in r.rows.iter().filter(|x| !x.counted()).take(12) {
                        body = body.child(quiet(format!("{}: {}", x.path, x.why.join("; "))));
                    }
                    if open > 12 {
                        body = body.child(quiet(format!("And {} more. Copy as text has them all.", open - 12)));
                    }
                }
                for x in r.rows.iter().filter(|x| x.counted()).take(40) {
                    body = body.child(div().flex().gap_2().text_size(px(12.)).child(div().flex_1().min_w_0().truncate().child(x.path.clone())).child(div().flex_none().text_color(c(t.ink_3)).child(format!("{} kg", short(x.mass.unwrap_or(0.))))));
                }
                if r.counted() > 40 {
                    body = body.child(quiet(format!("And {} more counted uses. Copy as text has them all.", r.counted() - 40)));
                }
                for n in r.notes.iter().take(12) {
                    body = body.child(quiet(n.clone()));
                }
                if r.notes.len() > 12 {
                    body = body.child(quiet(format!("And {} more notes. Copy as text has them all.", r.notes.len() - 12)));
                }
            }
        }
        let list = m.list.as_ref().map_or_else(|| "Densities: from the file. Open a list for the parts it gives none for.".to_string(), |(n, _)| format!("Densities: from the file, then {n}."));
        if self.mass_hidden {
            // Hidden: a narrow strip, so the part has the room, and one button to show it again.
            return div().id("mass-panel").debug_selector(|| "mass-strip".into()).flex().flex_col().flex_none().h_full().bg(c(t.surface)).px_1().py_2p5()
                .child(button(t, "mass-show", "Mass", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.mass_toggle(cx))))
                .into_any_element();
        }
        div().id("mass-panel").debug_selector(|| "mass-panel".into()).flex().flex_col().flex_none().w(px(300.)).h_full().min_h_0().overflow_y_scroll().follows_focus().bg(c(t.surface)).px_3().py_2p5().gap_2()
            .child(div().flex().items_center().gap_2().child(div().flex_1().child(small_title(t, "Mass of the assembly"))).child(button(t, "mass-hide", "Hide", Some("chevron-right"), Kind::Quiet, cx.listener(|s, _, _, cx| s.mass_toggle(cx)))))
            // The file that was added up, so a sum is never read as that of another file.
            .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).truncate().child(m.title.clone()))
            .child(body)
            .child(quiet(list))
            .child(div().flex().flex_wrap().gap_2().pt_1()
                .child(button(t, "mass-bom", "Save BOM…", Some("list-todo"), Kind::Quiet, cx.listener(|s, _, _, cx| s.mass_bom(cx))))
                .child(button(t, "mass-clash", "Check for clashes", Some("layers"), Kind::Quiet, cx.listener(|s, _, _, cx| s.mass_clash(cx))))
                .child(button(t, "mass-densities", "Densities…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_densities(cx))))
                .child(button(t, "mass-copy", "Copy as text", Some("copy"), Kind::Quiet, cx.listener(|s, _, _, cx| s.mass_copy(cx)))))
            .when(self.clashing.is_some(), |d| d.child(quiet("Checking for clashes…".into())))
            .children(m.clash.as_ref().filter(|_| self.clashing.is_none()).map(|found| div().debug_selector(|| "mass-clashes".into()).flex().flex_col().gap_1().pt_2().child(small_title(t, "Clashes")).children(match found {
                Err(e) => vec![warn(format!("Not checked: {e}"))],
                Ok(lines) => lines.iter().take(60).map(|(say, l)| match say {
                    Some(Say::Pass) => div().text_size(px(12.)).text_color(c(t.added_ink)).child(format!("PASS. {l}")),
                    Some(Say::Fail) => div().text_size(px(12.)).text_color(c(t.removed_ink)).child(format!("FAIL. {l}")),
                    Some(Say::NotChecked) => warn(format!("Not checked. {l}")),
                    None => quiet(l.clone()),
                }).collect(),
            })))
            .into_any_element()
    }
}

/// Four figures, as the window shows a mass.
fn short(v: f64) -> String {
    quarter_units::number(v)
}

#[cfg(test)]
mod tests {
    use crate::state::{Page, Statics};

    fn window(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Statics>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        cx.add_window_view(|window, cx| Statics::new(None, window, cx))
    }

    /// The example of two boxes opens with its mass beside it: A from the file, B from the list that comes with it, and the
    /// same text on the clipboard as on the command line.
    #[gpui::test]
    fn the_two_boxes_open_with_their_mass_and_copy_it_as_text(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample("boxes", cx));
        cx.run_until_parked();
        let text = s.read_with(cx, |s, _| {
            assert!(s.page == Page::Part);
            let m = s.part.as_ref().unwrap().mass.as_ref().expect("a mass panel");
            let r = m.result.as_ref().unwrap().as_ref().unwrap();
            assert!(r.whole(), "{}", r.text());
            assert!((r.mass - 0.9578).abs() < 1e-9);
            r.text()
        });
        let by_hand = statics::mass::roll("two boxes.step", &super::boxes(), Some(("densities.csv (example)", super::BOXES_LIST))).unwrap().text();
        assert_eq!(text, by_hand);
        s.update(cx, |s, cx| s.mass_copy(cx));
        assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()), Some(text));
    }

    /// An assembly with no densities says Not checked, a list that is opened fills them in, and a list that is cut is
    /// refused and changes nothing.
    #[gpui::test]
    fn a_densities_list_opened_in_the_window_fills_in_the_mass(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (step, list) = (dir.join("two.step"), dir.join("densities.csv"));
        let pieces = [quarter_solid::step::boxes::Piece { name: "A", size: [100., 50., 20.], density: None }, quarter_solid::step::boxes::Piece { name: "B", size: [40., 40., 40.], density: None }];
        let puts = vec![quarter_solid::step::boxes::Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }, quarter_solid::step::boxes::Put { piece: 1, at: [200., 0., 0.], z: [0., 0., 1.], x: [0., 1., 0.] }];
        std::fs::write(&step, quarter_solid::step::boxes::boxes(&pieces, &[quarter_solid::step::boxes::Group { name: "two boxes", puts }])).unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(step.clone(), cx));
        cx.run_until_parked();
        let whole = |s: &Statics| s.part.as_ref().unwrap().mass.as_ref().unwrap().result.as_ref().unwrap().as_ref().unwrap().whole();
        assert!(!s.read_with(cx, |s, _| whole(s)));
        assert!(s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().text().unwrap().contains("Total mass: Not checked")));
        std::fs::write(&list, "part,density\nA,7.85 g/cm3\nB,2.7 g/cm3\n").unwrap();
        s.update(cx, |s, cx| s.mass_densities(&list, cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().list.is_none() && s.notice.as_ref().is_some_and(|n| n.0.contains("may be cut"))));
        std::fs::write(&list, "part,density\nA,7.85 g/cm3\nB,2.7 g/cm3\nend of the densities\n").unwrap();
        s.update(cx, |s, cx| s.mass_densities(&list, cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| whole(s)));
        let text = s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().text().unwrap());
        assert!(text.contains("Total mass: 0.9578 kg") && text.contains("densities.csv line 2"), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn two_unweighed(dir: &std::path::Path) -> (std::path::PathBuf, String) {
        use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
        std::fs::create_dir_all(dir).unwrap();
        let pieces = [Piece { name: "A", size: [100., 50., 20.], density: None }, Piece { name: "B", size: [40., 40., 40.], density: None }];
        let puts = vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }, Put { piece: 1, at: [200., 0., 0.], z: [0., 0., 1.], x: [0., 1., 0.] }];
        let text = boxes(&pieces, &[Group { name: "two boxes", puts }]);
        let step = dir.join("two.step");
        std::fs::write(&step, &text).unwrap();
        (step, text)
    }

    /// A slow sum for a file that is no longer open never lands in the panel of the file that is open now.
    #[gpui::test]
    fn a_slow_sum_for_another_file_never_lands_in_this_panel(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-late-{}", std::process::id()));
        let (step, text) = two_unweighed(&dir);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(step.clone(), cx));
        let first = s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().ticket);
        s.update(cx, |s, cx| s.sample("boxes", cx));
        cx.run_until_parked();
        // The sum for two.step comes in last, as a slow one would.
        let late = statics::mass::roll("two.step", &text, None);
        s.update(cx, |s, cx| s.mass_done(first, late, cx));
        s.read_with(cx, |s, _| {
            let m = s.part.as_ref().unwrap().mass.as_ref().unwrap();
            assert_eq!(m.title, "two boxes.step");
            let r = m.result.as_ref().unwrap().as_ref().unwrap();
            assert!(r.file == "two boxes.step" && r.whole(), "{}", r.text());
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Compare with an older version keeps the densities list that the person opened for the same file.
    #[gpui::test]
    fn an_older_version_keeps_the_densities_list(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-older-{}", std::process::id()));
        let (step, _) = two_unweighed(&dir);
        let list = dir.join("densities.csv");
        std::fs::write(&list, "part,density\nA,7.85 g/cm3\nB,2.7 g/cm3\nend of the densities\n").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(step.clone(), cx));
        s.update(cx, |s, cx| s.mass_densities(&list, cx));
        cx.run_until_parked();
        let now = step.clone();
        s.update(cx, |s, cx| s.show("two.step".into(), Some(step.clone()), Some("older two.step".into()), move || Ok((std::fs::read(&now).unwrap(), Some(std::fs::read(&now).unwrap()))), cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let m = s.part.as_ref().unwrap().mass.as_ref().unwrap();
            assert!(m.list.as_ref().is_some_and(|l| l.0 == "densities.csv"), "the list is gone");
            assert!(m.result.as_ref().unwrap().as_ref().unwrap().whole());
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The densities list was saved again: the mass of the list before is neither shown nor copied, and a list that is cut is closed.
    #[gpui::test]
    fn no_mass_is_copied_from_a_densities_list_that_changed(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-changed-{}", std::process::id()));
        let (step, _) = two_unweighed(&dir);
        let list = dir.join("densities.csv");
        std::fs::write(&list, "part,density\nA,7.85 g/cm3\nB,2.7 g/cm3\nend of the densities\n").unwrap();
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(step.clone(), cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.mass_densities(&list, cx));
        cx.run_until_parked();
        let text = |s: &Statics| s.part.as_ref().unwrap().mass.as_ref().unwrap().text();
        assert!(s.read_with(cx, |s, _| text(s)).unwrap().contains("Total mass: 0.9578 kg"));
        // Both of aluminium now: 100 and 64 cm3 of 2.7 g/cm3.
        std::fs::write(&list, "part,density\nA,2.7 g/cm3\nB,2.7 g/cm3\nend of the densities\n").unwrap();
        s.update(cx, |s, cx| s.mass_copy(cx));
        assert!(cx.read_from_clipboard().is_none(), "the mass of the list before was copied");
        let (told, good) = s.read_with(cx, |s, _| s.notice.clone().unwrap());
        assert!(!good && told.contains("densities.csv changed on disk.") && told.contains("Nothing was copied."), "{told}");
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| text(s)).unwrap().contains("Total mass: 0.4428 kg"));
        s.update(cx, |s, cx| s.mass_copy(cx));
        assert!(cx.read_from_clipboard().and_then(|c| c.text()).unwrap().contains("Total mass: 0.4428 kg"));
        // Nobody presses anything: the clock sees it too.
        std::fs::write(&list, "part,density\nA,7.85 g/cm3\n").unwrap();
        cx.executor().advance_clock(quarter_kit::inputs::EVERY);
        cx.run_until_parked();
        assert_eq!(s.read_with(cx, |s, _| text(s)), None, "the mass of the list before is still shown");
        cx.executor().advance_clock(quarter_kit::inputs::EVERY);
        cx.run_until_parked();
        let (now, told) = s.read_with(cx, |s, _| (text(s).unwrap(), s.notice.clone().unwrap().0));
        assert!(now.contains("Total mass: Not checked"), "{now}");
        assert!(told.contains("may be cut") && told.contains("The densities list is closed."), "{told}");
        // The mistake is corrected and the list is saved again.
        std::fs::write(&list, "part,density\nA,2.7 g/cm3\nB,2.7 g/cm3\nend of the densities\n").unwrap();
        for _ in 0..2 {
            cx.executor().advance_clock(quarter_kit::inputs::EVERY);
            cx.run_until_parked();
        }
        assert!(s.read_with(cx, |s, _| text(s)).unwrap().contains("Total mass: 0.4428 kg"), "the corrected list is not read");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A STEP file of one box: one use of one part.
    fn one_box(dir: &std::path::Path, name: &str, side: f64) -> std::path::PathBuf {
        use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
        std::fs::create_dir_all(dir).unwrap();
        let pieces = [Piece { name: "A", size: [side, 50., 20.], density: None }];
        let puts = vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }];
        let step = dir.join(name);
        std::fs::write(&step, boxes(&pieces, &[Group { name: "one box", puts }])).unwrap();
        step
    }

    /// A STEP file of one part keeps the mass of the part page, as before: the material to choose, the Other density box,
    /// the mass and the mass it was in Compare with older version. No assembly panel stands beside it.
    #[gpui::test]
    fn a_step_file_of_one_part_keeps_its_material_and_its_mass(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-one-{}", std::process::id()));
        let (now, old) = (one_box(&dir, "box.step", 100.), one_box(&dir, "old box.step", 120.));
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample("bracket", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("material").is_some(), "the bracket has no material to choose");
        assert!(cx.debug_bounds("part-mass").is_some(), "the bracket has no mass");
        assert!(cx.debug_bounds("mass-panel").is_none() && cx.debug_bounds("mass-strip").is_none(), "one part has the panel of an assembly");
        let (a, b) = (now.clone(), old.clone());
        s.update(cx, |s, cx| s.show("box.step".into(), Some(now.clone()), Some("old box.step".into()), move || Ok((std::fs::read(&a).unwrap(), Some(std::fs::read(&b).unwrap()))), cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("material").is_some() && cx.debug_bounds("part-mass").is_some(), "Compare with older version of one part has no mass");
        assert!(cx.debug_bounds("mass-panel").is_none(), "one part has the panel of an assembly");
        // An STL is no assembly either.
        s.update(cx, |s, cx| s.sample("arm", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("material").is_some() && cx.debug_bounds("mass-panel").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An assembly has its mass in the panel beside it, and only there: the part page gives no material that nobody chose,
    /// and the list of parts gives no grams. The panel can be hidden and shown again, and it stays hidden for the next one.
    #[gpui::test]
    fn an_assembly_has_one_mass_and_its_panel_can_be_hidden(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample("boxes", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("mass-panel").is_some(), "the two boxes have no mass panel");
        assert!(cx.debug_bounds("material").is_none() && cx.debug_bounds("part-mass").is_none(), "the part page gives a second mass");
        assert!(cx.debug_bounds("body 0").is_some() && cx.debug_bounds("body 1").is_some(), "no list of parts");
        assert!(cx.debug_bounds("body grams 0").is_none() && cx.debug_bounds("body grams 1").is_none(), "the list of parts gives grams");
        s.update(cx, |s, cx| s.mass_toggle(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("mass-strip").is_some() && cx.debug_bounds("mass-panel").is_none(), "Hide leaves the panel");
        assert!(cx.debug_bounds("material").is_none(), "a hidden panel brings back the second mass");
        s.update(cx, |s, cx| s.sample("stands", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("mass-strip").is_some(), "the panel is not hidden for the next assembly");
        s.update(cx, |s, cx| s.mass_toggle(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("mass-panel").is_some() && cx.debug_bounds("material").is_none());
    }

    /// Two boxes, 100 and 40 mm long, 200 mm apart: no clash, and a BOM of two lines.
    #[gpui::test]
    fn an_assembly_is_checked_for_clashes(cx: &mut gpui::TestAppContext) {
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.sample("boxes", cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.mass_clash(cx));
        cx.run_until_parked();
        s.read_with(cx, |s, _| {
            let m = s.part.as_ref().unwrap().mass.as_ref().unwrap();
            let lines = m.clash.as_ref().expect("an answer").as_ref().unwrap();
            assert!(lines.iter().any(|l| l.0 == Some(statics::margins::Say::Pass) && l.1.contains("no clash")), "{lines:?}");
            let csv = statics::bomfrom::csv(&m.result.as_ref().unwrap().as_ref().unwrap().rows);
            assert!(csv.starts_with("level,part,quantity") && csv.lines().any(|l| l.starts_with("1,A,1,1,0.785")) && csv.lines().any(|l| l.starts_with("1,B,1,1,0.1728")), "{csv}");
        });
    }

    /// The file was saved again: what the clash check found in the one before goes with it.
    #[gpui::test]
    fn a_clash_result_goes_when_its_file_changes(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!("statics-mass-clash-{}", std::process::id()));
        let (step, text) = two_unweighed(&dir);
        let (s, cx) = window(cx);
        s.update(cx, |s, cx| s.open(step.clone(), cx));
        cx.run_until_parked();
        s.update(cx, |s, cx| s.mass_clash(cx));
        cx.run_until_parked();
        let none = |s: &Statics| s.part.as_ref().unwrap().mass.as_ref().unwrap().clash.is_none();
        assert!(!s.read_with(cx, |s, _| none(s)));
        std::fs::write(&step, format!("{text}\n")).unwrap();
        s.update(cx, |s, cx| s.part_files(true, cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| none(s)), "the answer is of the file before");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
