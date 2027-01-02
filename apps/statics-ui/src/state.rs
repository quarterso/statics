//! What Statics' window has open, and what its commands do.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{Context, Entity, FocusHandle, KeyDownEvent, PathPromptOptions, Subscription, Window, prelude::*};
use quarter_kit::c;
use quarter_kit::drafts::{Work, is_unfiled, said, unfiled, unfiled_waits, waiting};
use quarter_kit::input::Input;
use quarter_kit::inputs::{self, Inputs, Look, Moved};
use quarter_kit::part::PartPage;
use quarter_kit::report::As;
use quarter_shell::theme::{AppId, Theme};
use statics::bom::{self, BomReport};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Part,
    Draw,
    Check,
    Sums,
    Stock,
    Lists,
    Paper,
    Stress,
    Assembly,
}

pub struct Part {
    pub title: String,
    pub path: Option<PathBuf>,
    pub older: Option<String>,
    pub page: Entity<PartPage>,
    /// The mass of the assembly, for a STEP file.
    pub mass: Option<crate::mass::Mass>,
    /// The file as it was when it was read, and with it the older one that it is compared with.
    pub behind: Behind,
}

pub struct Statics {
    pub focus: FocusHandle,
    pub menu: gpui::Entity<quarter_kit::menu::MenuBar>,
    pub theme: Theme,
    pub page: Page,
    /// How wide the middle of the drawing page is, so that a bar can leave out what it has no room for.
    pub room: f32,
    /// How wide the window is.
    pub wide: f32,
    pub part: Option<Part>,
    pub drawing: Option<crate::draw::Drawing>,
    /// The assembly, the job that works it out, and the one that looks for parts in each other.
    pub assembly: Option<crate::assemble::Assembling>,
    pub fitting: Option<quarter_kit::work::Job>,
    pub crossing: Option<quarter_kit::work::Job>,
    pub check: Option<crate::check::Checked>,
    /// The drawing of a part with its title block, and the job that makes its sheet.
    pub paper: Option<crate::drawing::Paper>,
    pub papering: Option<quarter_kit::work::Job>,
    /// The part whose stress is worked out, and the job that reads it or solves it.
    pub stress: Option<crate::stress::Strain>,
    pub straining: Option<quarter_kit::work::Job>,
    /// Which sum, and for each the choices and boxes, kept while the app runs.
    pub sum: usize,
    pub picks: HashMap<(usize, &'static str), usize>,
    pub boxes: HashMap<(usize, &'static str), Entity<Input>>,
    pub open_choice: Option<&'static str>,
    pub stock: Option<crate::stock::Shelf>,
    pub lists: Option<(String, String, Box<BomReport>)>,
    /// The two files of that comparison, so that it is made again when one of them is saved again.
    pub lists_of: Option<Compared>,
    /// How many lines of each part of that comparison are drawn.
    pub lists_shown: usize,
    /// The comparison that runs.
    pub comparing: Option<quarter_kit::work::Job>,
    /// The list of bearings that the person opened: its name and its text.
    pub bearings: Option<(String, String)>,
    /// The file of that list, as it was when it was read.
    bearings_of: Option<(PathBuf, Behind)>,
    /// What was last said of the bearing list and of the densities list. A newer word on the same list takes its place.
    bearings_told: String,
    pub(crate) mass_told: String,
    /// All the bearings that hold are listed, not only the first few.
    pub bearings_all: bool,
    /// The V-n file that is open on the Calculations page, and whether that page shows it.
    pub vn: Option<crate::vn::Shown>,
    pub vn_on: bool,
    /// The calculations that are kept as text and are open, which one is shown on the Calculations page, and the one that is worked out.
    pub written: Vec<crate::written::Written>,
    pub written_on: Option<usize>,
    pub writing: Option<quarter_kit::work::Job>,
    /// The clash check that runs.
    pub clashing: Option<quarter_kit::work::Job>,
    pub recent: Vec<PathBuf>,
    pub notice: Option<(String, bool)>,
    /// Which group of examples is shown on the Examples page.
    pub group: usize,
    /// The docked panel at the left, and its width, as the kit remembers them.
    pub dock: quarter_kit::dock::Dock,
    /// The mass panel beside a STEP part is hidden.
    pub mass_hidden: bool,
    /// What is not saved, kept beside the settings until it is.
    pub drafts: quarter_kit::drafts::Keeper,
    _seen: Vec<Subscription>,
}

/// What has to happen before two BOMs are compared again by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waits {
    /// One of them changes. A file that opened and cannot be understood is not read again before that.
    Change,
    /// One of them could not be opened, or its comparison made room for another one. It is tried at each look.
    Open,
    /// The person pressed Stop, so a press or a further change.
    Press,
}

/// The two files of the comparison on the page.
pub struct Compared {
    a: PathBuf,
    b: PathBuf,
    /// The files as they were when they were read.
    files: Inputs,
    /// Why the comparison is not shown: a file changed, and it is not compared again yet.
    pub held: Option<String>,
    /// What happened to the files, which `held` begins with.
    moved: String,
    pub waits: Waits,
    /// A comparison of these two runs that nobody asked for. A further change stops it.
    again: bool,
}

/// Why two BOMs were not compared, and whether that is only a file that could not be opened.
struct Unmade {
    why: String,
    shut: bool,
}

impl From<String> for Unmade {
    fn from(why: String) -> Unmade {
        Unmade { why, shut: false }
    }
}

/// Whether a file is there and could not be opened, as one that Excel, a sync program or an antivirus program holds. Nothing
/// about the file changes when it is let go, so it is tried again at the next look. One that is gone, or too large
/// (`quarter_report::read_file` calls that InvalidData), is seen when it changes.
pub fn shut(e: &std::io::Error) -> bool {
    !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData)
}

/// Whether the file can be opened now.
pub fn opens(file: &Path) -> bool {
    std::fs::File::open(file).is_ok()
}

/// Whether the whole file can be read now. One with a locked range opens, and so does a folder in its place. For small files.
pub fn can_read(file: &Path) -> bool {
    std::fs::read(file).is_ok()
}

/// What is said of files that changed, in the kit's words. One that was away for a moment and is back as it was leaves none,
/// and then what was said before stays.
pub fn moved_words(moved: &[(PathBuf, Moved)], before: Option<&str>) -> String {
    let said = inputs::say(moved);
    if said.is_empty() { before.unwrap_or("A file changed on disk.").into() } else { said }
}

/// What a look at the files behind a page asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Same,
    /// Somebody may still be writing them.
    Wait,
    /// Read them again.
    Read,
}

/// The files behind what a page shows. The clock looks at them, the page does when it comes back, and so does everything that
/// writes: before it asks for a place, and once more when it has one.
#[derive(Debug, Clone, Default)]
pub struct Behind {
    pub files: Inputs,
    /// What happened to them, as long as the page may show what was in them before.
    pub held: Option<String>,
    /// They are still to be read again, as soon as they can be and nothing here would be lost.
    pub retry: bool,
    pub moving: bool,
    /// Somebody wanted to write what is shown, and `held` was said instead.
    told: bool,
}

impl Behind {
    /// Of files that are about to be read.
    pub fn of<P: AsRef<Path>>(files: impl IntoIterator<Item = P>) -> Behind {
        Behind { files: Inputs::of(files), ..Behind::default() }
    }

    /// `now` does not wait for a second look.
    pub fn look(&mut self, now: bool) -> Next {
        let look = if now { self.files.look_now() } else { self.files.look() };
        let (next, moved) = match look {
            Look::Same => return Next::Same,
            Look::Moving(m) => (Next::Wait, m),
            Look::Settled(m) => (Next::Read, m),
        };
        self.held = Some(moved_words(&moved, self.held.as_deref()));
        (self.moving, self.retry, self.told) = (next == Next::Wait, false, false);
        next
    }

    /// Why what is shown is not written now. With `once` that is said one time, and then the person may write it all the same.
    pub fn refuses(&mut self, once: bool) -> Option<String> {
        let held = self.held.clone()?;
        let before = std::mem::replace(&mut self.told, true);
        (!(once && before)).then_some(held)
    }
}

/// Whether a menu has Save report… and Export to Excel… on this page: only on the Check page, with a sheet.
pub fn report_offered(id: &str, on_check: bool, has_sheet: bool) -> bool {
    !matches!(id, "file.report" | "file.excel" | "file.copy-result") || on_check && has_sheet
}

/// A comparison of BOMs draws this many lines, and as many more at each press: a picture of a hundred thousand would hold
/// the window up.
pub const LISTS_STEP: usize = 500;

/// What is in front of the person: the page, and what it holds.
#[derive(Clone, Copy)]
pub struct Here {
    pub page: Page,
    pub sheet: bool,
    pub drawing: bool,
    /// The drawing of a part, on the Drawing page: it has its own undo and its own Zoom to fit.
    pub paper: bool,
    /// A part in 3D that the view commands move.
    pub view: bool,
    /// The part on the Inspect page has a file, so an older version can be compared with it.
    pub file: bool,
}

/// Whether a menu has this command here.
pub fn offered(id: &str, here: &Here) -> bool {
    match id {
        "file.compare" => here.page == Page::Part && here.file,
        "edit.undo" | "edit.redo" => here.page == Page::Check && here.sheet || here.page == Page::Draw && here.drawing || here.page == Page::Paper && here.paper || here.page == Page::Assembly && here.view,
        "view.fit" => here.view || here.page == Page::Paper && here.paper,
        "view.cut" => here.view,
        "file.report" if here.page == Page::Stress => here.view,
        _ if id.starts_with("look.") => here.view,
        _ => report_offered(id, here.page == Page::Check, here.sheet),
    }
}

/// The panel with the parts: recent ones and the examples.
pub const PARTS: &str = "parts";

/// The dock as it starts the first time: closed, so the drawing has the room.
pub fn first_dock(file: Option<PathBuf>) -> quarter_kit::dock::Dock {
    quarter_kit::dock::Dock::load(file, [None, None, None], [240., 320., 220.])
}

/// Commands, their words and their keys.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("file.new", "Draw a new part", ""),
    ("file.assembly", "New assembly", ""),
    ("file.open", "Open part…", "ctrl-o"),
    ("file.compare", "Compare with older version…", "ctrl-shift-o"),
    ("file.save", "Save the part, its drawing, the assembly or the calculation sheet", "ctrl-s"),
    ("file.report", "Save report…", "ctrl-e"),
    ("file.excel", "Export to Excel…", ""),
    ("file.copy-result", "Copy the result as text", "ctrl-shift-c"),
    ("file.step", "Export STEP…", ""),
    ("file.stl", "Export STL…", ""),
    ("file.drawing", "Make drawing…", ""),
    ("file.pdf", "Save drawing as PDF…", ""),
    ("file.dxf", "Save drawing as DXF…", ""),
    ("file.svg", "Save drawing as SVG…", ""),
    ("file.versions", "Versions of this project…", "ctrl-alt-s"),
    ("edit.undo", "Undo", "ctrl-z"),
    ("edit.redo", "Redo", "ctrl-y"),
    ("view.parts", "Inspect part", "ctrl-1"),
    ("view.draw", "Draw a part", "ctrl-2"),
    ("view.sums", "Calculations", "ctrl-3"),
    ("view.stock", "Standard parts", "ctrl-4"),
    ("view.lists", "Compare BOMs", "ctrl-5"),
    ("view.check", "Check part", "ctrl-6"),
    ("view.paper", "Drawing", "ctrl-7"),
    ("view.stress", "Stress in a part", "ctrl-8"),
    ("view.assembly", "Assembly", "ctrl-9"),
    ("view.fit", "Zoom to fit", "f"),
    ("view.cut", "Section view", "x"),
    ("look.corner", "Corner view", "1"),
    ("look.front", "Front view", "2"),
    ("look.right", "Right view", "3"),
    ("look.top", "Top view", "4"),
    ("look.back", "Back view", "5"),
    ("look.left", "Left view", "6"),
    ("look.bottom", "Bottom view", "7"),
    ("app.settings", "Settings", "ctrl-,"),
    ("help.about", "About Statics", ""),
];

fn recent_file() -> Option<PathBuf> {
    Some(quarter_kit::settings::quarter_dir()?.join("Statics").join("recent.json"))
}

pub fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl Statics {
    pub fn new(file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = quarter_kit::theme_for(window, cx);
        let menu = cx.new(|_| quarter_kit::menu::MenuBar::new(theme.clone(), vec![]));
        cx.subscribe_in(&menu, window, |s: &mut Self, _, e: &quarter_kit::menu::Pick, w, cx| s.command(&e.0, w, cx)).detach();
        let seen = vec![
            cx.observe_global_in::<quarter_kit::Prefs>(window, |s, w, cx| s.look(w, cx)),
            cx.observe_window_appearance(window, |s, w, cx| s.look(w, cx)),
            cx.observe_window_activation(window, |s: &mut Self, w, cx| {
                if w.is_window_active() {
                    quarter_kit::settings::reload(cx);
                    s.draw_wake(cx);
                    s.asm_files(true, cx);
                    s.check_wake(cx);
                    s.part_wake(cx);
                    s.mass_files(true, cx);
                    s.bearing_files(true, cx);
                    s.vn_wake(cx);
                    s.lists_wake(cx);
                    if s.page == Page::Paper {
                        s.paper_fresh(cx);
                    }
                }
            }),
        ];
        let recent = recent_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Vec<PathBuf>>(&t).ok()).unwrap_or_default().into_iter().filter(|p| p.is_file()).collect();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        quarter_kit::keep_focus(&focus, window, cx);
        let mut s = Statics { focus, menu, theme, page: Page::Home, room: 1000., wide: 1360., part: None, drawing: None, assembly: None, fitting: None, crossing: None, check: None, paper: None, papering: None, stress: None, straining: None, sum: 0, picks: HashMap::new(), boxes: HashMap::new(), open_choice: None, stock: None, lists: None, lists_of: None, lists_shown: LISTS_STEP, comparing: None, bearings: None, bearings_of: None, bearings_told: String::new(), mass_told: String::new(), bearings_all: false, vn: None, vn_on: false, written: vec![], written_on: None, writing: None, clashing: None, recent, notice: None, group: 0, dock: first_dock(quarter_kit::settings::quarter_dir().map(|d| d.join("Statics").join("dock.json"))), mass_hidden: false,
            // A test keeps nothing unless it says where.
            drafts: if cfg!(test) { Default::default() } else { quarter_kit::drafts::Keeper::new("Statics") }, _seen: seen };
        quarter_kit::drafts::follow(cx, |s| &mut s.drafts, Statics::unsaved_work);
        // The other Quarter apps find this one by its card.
        cx.background_spawn(async {
            if let (Some(dir), Ok(me)) = (quarter_link::cards_dir(), std::env::current_exe()) {
                let _ = quarter_link::announce_answering(&dir, AppId::Statics, env!("CARGO_PKG_VERSION"), &me, &["explain"]);
            }
        })
        .detach();
        if let Some(r) = quarter_kit::settings::quarter_dir().and_then(|d| quarter_kit::crash::last(&d.join("Statics"))) {
            s.notice = Some((format!("Statics closed because of an internal error last time. Details are in {}. Nothing was sent.", r.display()), false));
        }
        s.sum_boxes(cx);
        match file {
            Some(f) => s.start_with(f, cx),
            None => s.restore_left(cx),
        }
        let weak = cx.entity().downgrade();
        let (ask, save, gone) = (weak.clone(), weak.clone(), weak.clone());
        quarter_kit::titlebar::before_close_ask_then(
            window,
            cx,
            move |cx| ask.update(cx, |s, cx| s.close_question(cx)).ok().flatten(),
            // Saved at once when the part or the sheet has a place of its own, else the dialog asks for one and the window stays.
            move |_, cx| save.update(cx, |s, cx| { s.save_unsaved(cx); s.close_question(cx).is_none() }).unwrap_or(false),
            move |_, cx| _ = gone.update(cx, |s, _| s.drafts.forget()),
        );
        // The files behind the answers are looked at, so that a change needs no click. Also while another window is in front: the
        // person works in an editor or in the CAD program beside this one, and sees the answer here.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(inputs::EVERY).await;
                let looked = this.update_in(cx, |s, _, cx| {
                    s.draw_files(false, cx);
                    s.asm_files(false, cx);
                    s.stress_files(cx);
                    s.check_files(false, cx);
                    s.part_files(false, cx);
                    s.mass_files(false, cx);
                    s.bearing_files(false, cx);
                    s.vn_files(false, cx);
                    s.lists_files(false, cx);
                    // Elsewhere the sheet is looked at when its page comes to the front, or when it is saved.
                    if s.page == Page::Paper {
                        s.paper_files(false, cx);
                    }
                });
                // The window is gone.
                if looked.is_err() {
                    break;
                }
            }
        })
        .detach();
        s
    }

    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = quarter_kit::theme_for(window, cx);
        if t != self.theme {
            self.theme = t.clone();
            for i in self.boxes.values().chain(self.stock.iter().map(|s| &s.find)).chain(self.check.iter().flat_map(|k| k.inputs())).chain(self.paper.iter().flat_map(|p| p.boxes.values())) {
                i.update(cx, |i, _| i.theme = t.clone());
            }
            if let Some(d) = &self.drawing {
                let t = t.clone();
                d.view.update(cx, |v, cx| {
                    v.theme = t;
                    v.again(cx);
                });
            }
            if let Some(p) = &self.paper {
                let t = t.clone();
                p.view.update(cx, |v, cx| {
                    v.theme = t;
                    v.again(cx);
                });
            }
            if let Some(s) = &self.stress {
                s.theme(&t, cx);
            }
            if let Some(a) = &self.assembly {
                a.theme(&t, cx);
            }
            for w in &self.written {
                w.area.update(cx, |a, _| a.theme = t.clone());
            }
            // Its boxes are made again, in the new colors.
            self.draw_boxes(cx);
            for p in self.part.iter().map(|p| &p.page).chain(self.check.iter().filter_map(|k| k.look())) {
                p.update(cx, |p, cx| p.dress(t.clone(), cx));
            }
            cx.notify();
        }
    }

    /// A window too narrow for the columns of Check and Calculations at their whole width.
    pub fn narrow(&self) -> bool {
        self.wide < 1150.
    }

    pub fn say(&mut self, text: impl Into<String>, good: bool, cx: &mut Context<Self>) {
        self.notice = Some((text.into(), good));
        // A good word goes by itself after a while; one about a problem stays until it is closed.
        if good {
            let said = self.notice.clone();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_secs(12)).await;
                this.update(cx, |s, cx| {
                    if s.notice == said {
                        s.notice = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    // ---------- parts

    /// Asks for files: one, or with `two` the older one and then the newer one.
    pub(crate) fn ask(&mut self, two: bool, cx: &mut Context<Self>, done: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Context<Self>) + 'static) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: two, prompt: Some("Open".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                this.update(cx, |s, cx| done(s, p, cx)).ok();
            }
        })
        .detach();
    }

    pub fn ask_open(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| s.open(f, cx)));
    }

    /// A part or a sheet, to be checked.
    pub fn ask_check(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| {
            let Some(f) = p.into_iter().next() else { return };
            let name = name_of(&f).to_lowercase();
            if name.ends_with(".check") {
                s.open_check(&f, cx)
            } else if name.ends_with(".part") || quarter_solid::reads(&name) {
                s.check_part(&f, cx)
            } else {
                s.say(format!("{} is neither a part nor a calculation sheet. Choose a STEP, STL, 3MF, OBJ or .part file, or a sheet that ends in .check.", name_of(&f)), false, cx)
            }
        });
    }

    /// The person's own list of bearings, for the bearing calculation.
    pub fn ask_bearings(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| _ = s.open_bearings(&f, cx)));
    }

    /// Opens a list of bearings. One that cannot be read is refused and the one before stays. True when it was [`shut`].
    pub fn open_bearings(&mut self, f: &Path, cx: &mut Context<Self>) -> bool {
        const MOST: u64 = 1 << 20;
        // Looked at before it is read: a change in between is then seen as one.
        let (name, of, mut locked) = (name_of(f), Behind::of([f]), false);
        let text = match std::fs::metadata(f) {
            Ok(m) if m.len() > MOST => Err("it is over 1 MB, too large for a list of bearings".to_string()),
            _ => std::fs::read_to_string(f).map_err(|e| {
                locked = shut(&e);
                e.to_string()
            }).and_then(|t| statics::bearing_list::parse(&t).map(|_| t)),
        };
        match text {
            Ok(t) => (self.bearings, self.bearings_of, self.bearings_all, self.notice) = (Some((name, t)), Some((f.to_path_buf(), of)), false, None),
            Err(e) => {
                self.say(format!("{name} was not opened: {}.", e.trim_end_matches('.')), false, cx);
                return locked;
            }
        }
        cx.notify();
        false
    }

    /// Looks at the file of the bearing list. When it changed, no row of the list before is shown or taken any more, and the file is
    /// read again as soon as nobody is writing it. One that cannot be read then is closed, and its file is still looked at. `now`
    /// does not wait for that. False when the list is not the one that was on the page.
    pub fn bearing_files(&mut self, now: bool, cx: &mut Context<Self>) -> bool {
        let Some((f, behind)) = &mut self.bearings_of else { return true };
        let next = behind.look(now);
        if next == Next::Same && !(behind.retry && can_read(f)) {
            return true;
        }
        let (f, moved) = (f.clone(), behind.held.clone().unwrap_or_default());
        self.bearings = None;
        if next == Next::Wait {
            cx.notify();
            return false;
        }
        let before = self.notice.take();
        let locked = self.open_bearings(&f, cx);
        let stay = "Numbers that you filled in from it before stay in your sheet as they were.";
        let told = match self.notice.take() {
            Some((why, _)) => {
                if let Some((_, behind)) = &mut self.bearings_of {
                    behind.retry = locked;
                }
                format!("{moved} {why} The bearing list is closed. {stay} Statics opens it again when its file can be read.")
            }
            None => format!("{moved} The bearing list was read again. {stay}"),
        };
        let last = std::mem::replace(&mut self.bearings_told, told.clone());
        self.say_behind(before, &last, told, cx);
        false
    }

    /// The earlier run of the sheet that is open.
    pub fn ask_earlier(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, p, cx| p.into_iter().next().into_iter().for_each(|f| s.check_against(&f, cx)));
    }

    pub fn ask_older(&mut self, cx: &mut Context<Self>) {
        if self.part.as_ref().is_none_or(|p| p.path.is_none()) {
            return self.say("This example has no file, so there is no older version of it. Open a part of your own first.", false, cx);
        }
        self.ask(false, cx, |s, p, cx| {
            let (Some(old), Some(now)) = (p.into_iter().next(), s.part.as_ref().and_then(|p| p.path.clone())) else { return };
            let older = name_of(&old);
            if let Some(why) = older_refused(&older, &name_of(&now)) {
                return s.say(why, false, cx);
            }
            let name = older.clone();
            let behind = Behind::of([&now, &old]);
            s.show(name_of(&now), Some(now.clone()), Some(older), move || {
                let before = quarter_kit::disk::read_whole(&old, quarter_kit::disk::LARGEST_PART).map_err(|e| format!("{name} could not be read, so nothing was compared. {e}."))?;
                // Read here by its own name: one that cannot be read is said, and never shown as a part without changes.
                quarter_solid::read(&name, &before).map_err(|e| format!("{name} could not be read, so nothing was compared. {e}"))?;
                Ok((quarter_kit::disk::read_whole(&now, quarter_kit::disk::LARGEST_PART)?, Some(before)))
            }, cx);
            if let Some(p) = &mut s.part {
                p.behind = behind;
            }
        });
    }

    pub fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        // Said before any reader: an empty part opened as a new one, and the others gave reasons about their format.
        // An empty title block or callouts file still leads to its part.
        if ext != "title" && ext != "callouts" && std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == 0) {
            return self.say(format!("{} is empty, so it was not opened.", name_of(&path)), false, cx);
        }
        if ext == "csv" || ext == "tsv" {
            self.page = Page::Lists;
            return self.say("To compare BOMs, select the older and the newer file here.", true, cx);
        }
        if ext == statics::sheet::ENDS {
            return self.open_check(&path, cx);
        }
        if ext == quarter_model::doc::assembly::ENDS {
            return self.asm_open(path, cx);
        }
        if ext == statics::vn::ENDS {
            return self.open_vn(&path, cx);
        }
        if ext == "title" || ext == "callouts" {
            // They belong to the part beside them, whose name they have before their ending.
            let part = path.with_extension("");
            if !part.is_file() {
                return self.say(format!("{} belongs to the drawing of {}, and that part is not beside it.", name_of(&path), name_of(&part)), false, cx);
            }
            if !part.extension().is_some_and(|e| e.eq_ignore_ascii_case("part")) {
                return self.paper_open(Some(part), cx);
            }
            return self.leave(cx, move |s, cx| {
                s.open(part.clone(), cx);
                if s.drawing.as_ref().is_some_and(|d| d.path.as_ref() == Some(&part)) {
                    s.paper_open(None, cx);
                }
            });
        }
        if ext == "part" {
            // Read first: the part on screen is let go only for a file that opens.
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| quarter_model::Doc::read(&t)) {
                Ok(d) => {
                    if self.part_unsaved().is_some() {
                        return self.leave(cx, move |s, cx| s.open(path, cx));
                    }
                    self.remember(&path);
                    self.draw_open(d, Some(path), cx);
                }
                Err(e) => self.say(format!("{} could not be opened. {e}", name_of(&path)), false, cx),
            }
            return;
        }
        if !quarter_solid::reads(&name_of(&path)) {
            if self.written_open(&path, cx) {
                return;
            }
            return self.say(format!("{} is not a supported file type. Supported: Statics parts, assemblies and calculation sheets, V-n files (.vn), the pages of Calculations, STEP, STL, 3MF and OBJ, and BOMs as CSV.", name_of(&path)), false, cx);
        }
        self.remember(&path);
        self.show(name_of(&path), Some(path.clone()), None, move || quarter_kit::disk::read_whole(&path, quarter_kit::disk::LARGEST_PART).map(|b| (b, None)), cx);
    }

}

/// Why an older version cannot be compared with the part on screen: a file that Statics does not read, or one of another
/// kind, which the part page would read with the reader of the newer one.
pub fn older_refused(older: &str, now: &str) -> Option<String> {
    let kind = |n: &str| match n.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() { "step" | "stp" | "p21" => "step".to_string(), e => e.to_string() };
    if !quarter_solid::reads(older) {
        return Some(format!("{older} is not a part that Statics can read, so nothing was compared. Supported: STEP, STL, 3MF and OBJ."));
    }
    (kind(older) != kind(now)).then(|| format!("{older} and {now} are different file types, so nothing was compared. Choose an older version of the same type."))
}

impl Statics {
    /// Saves what is changed, whatever page is in front: the part, then the sheet. A page that is not in front is brought
    /// forward, so a dialog that asks for a name is asked beside it.
    pub fn save_unsaved(&mut self, cx: &mut Context<Self>) {
        let (part, sheet) = (self.drawing.as_ref().is_some_and(|d| d.dirty), self.check.as_ref().is_some_and(|k| k.is_dirty()));
        if part {
            self.page = Page::Draw;
            self.draw_save("part", cx);
        }
        if sheet {
            if !part {
                self.page = Page::Check;
            }
            self.check_save(cx);
        }
        // Beside its part, so the part has to have a file by now. One that is asked for its name first is still not saved.
        let paper = self.paper.as_ref().is_some_and(|p| p.is_dirty());
        if paper && !self.drawing.as_ref().is_some_and(|d| d.dirty) {
            if !part && !sheet {
                self.page = Page::Paper;
            }
            self.paper_ask_save(cx);
        } else if let Some(p) = self.paper.as_mut().filter(|p| p.is_dirty()) {
            p.save_next = true;
        }
        let assembly = self.assembly.as_ref().is_some_and(|a| a.dirty) && !part && !sheet && !paper;
        if assembly {
            self.asm_save(cx);
        }
        let page = self.written_unsaved(cx).filter(|_| !part && !sheet && !paper && !assembly);
        if let Some(kind) = page {
            (self.page, self.vn_on, self.written_on) = (Page::Sums, false, Some(kind));
            self.written_save(kind, cx);
        }
        if !part && !sheet && !paper && !assembly && page.is_none() {
            self.say("Nothing to save: no part or sheet has changes.", true, cx);
        }
        cx.notify();
    }

    /// All that is in no file yet.
    pub fn unsaved_work(&self, cx: &gpui::App) -> Vec<Work> {
        // The drawing of a new part comes back only with its part, so that is kept too, also when nothing was changed on it.
        let drawn = self.paper.as_ref().is_some_and(|p| p.of_drawn() && p.is_dirty());
        let part = self.drawing.as_ref().filter(|d| d.dirty || drawn && d.path.is_none()).map(|d| Work { file: d.path.clone().unwrap_or_else(|| unfiled("part")), text: d.doc.write(), was: d.base.clone() });
        part.into_iter().chain(self.check.as_ref().and_then(|k| k.work())).chain(self.paper_work()).chain(self.assembly.as_ref().and_then(|a| a.work())).chain(self.written_work(cx)).collect()
    }

    /// At a start with no file: a new sheet or part that was never saved is opened again, and work in files is named.
    pub fn restore_left(&mut self, cx: &mut Context<Self>) {
        let mut lost = vec![];
        let pages = self.written_left(cx);
        if !pages.is_empty() {
            lost.push(format!("What you had not saved is back on the Calculations page: {}.", pages.join(", ")));
        }
        if self.asm_left(cx) {
            lost.push("What you had not saved is back on the Assembly page.".into());
        }
        let sheet = self.bring_back_new_sheet(&mut lost, cx);
        if let Some(d) = self.drafts.find(&unfiled("part"), "") {
            match quarter_model::Doc::read(&d.text) {
                Ok(doc) => {
                    self.draw_open(doc, None, cx);
                    if let Some(d) = &mut self.drawing {
                        d.dirty = true;
                    }
                    let (told, good) = said(if self.paper_left(cx) { "the new part and its drawing" } else { "the new part" }, false);
                    let good = good && lost.is_empty();
                    lost.insert(0, told);
                    return self.say(lost.join(" "), good, cx);
                }
                Err(_) => lost.push(self.draft_unread(&unfiled("part"), "the new part")),
            }
        }
        if sheet {
            let (told, good) = said("the new sheet", false);
            let good = good && lost.is_empty();
            lost.insert(0, told);
            return self.say(lost.join(" "), good, cx);
        }
        // A new sheet of a part has a place and no file yet, so nobody could open that. It comes back by its part.
        let (never, mut left): (Vec<PathBuf>, Vec<PathBuf>) = self.drafts.left().into_iter().partition(|f| f.extension().is_some_and(|e| e == statics::sheet::ENDS) && !f.is_file() && f.with_extension("").is_file());
        if !never.is_empty() {
            let names: Vec<String> = never.iter().map(|f| f.with_extension("").display().to_string()).collect();
            lost.push(format!("Not saved last time: the sheet of {}. To get it back, go to the Check page, press Open part or sheet… and choose that part.", names.join(", ")));
        }
        // A title block is opened by its part. It may be in no file yet, and then nobody could open that.
        let mut drawings = false;
        for f in left.iter_mut().filter(|f| f.extension().is_some_and(|e| e == "title")) {
            *f = f.with_extension("");
            drawings = true;
        }
        left.sort();
        left.dedup();
        if let Some(mut t) = waiting(&left) {
            if drawings {
                t += " A title block comes back on the Drawing page of its part.";
            }
            lost.push(t);
        }
        if !lost.is_empty() {
            self.say_more(lost.join(" "), cx);
        }
    }

    /// Said behind what stands there already.
    pub(crate) fn say_more(&mut self, text: String, cx: &mut Context<Self>) {
        let text = match &self.notice {
            Some((before, _)) => format!("{before} {text}"),
            None => text,
        };
        self.say(text, false, cx);
    }

    /// Said behind the word on a problem that stood there `before`, without the `last` word on the same file. A good word makes room.
    pub(crate) fn say_behind(&mut self, before: Option<(String, bool)>, last: &str, told: String, cx: &mut Context<Self>) {
        let text = match before {
            Some((b, false)) => {
                let (front, back) = b.split_once(last).unwrap_or((b.as_str(), ""));
                [front.trim(), back.trim(), told.as_str()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
            }
            _ => told,
        };
        self.say(text, false, cx);
    }

    /// A start with a file, as by a double-click on it. New work of last time that is in no file yet stays where it is, and that is said.
    pub fn start_with(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.open(file, cx);
        if let Some(waits) = unfiled_waits("Statics", &self.drafts.left()) {
            self.say_more(waits, cx);
        }
    }

    /// What was kept of this work cannot be read any more. Its text goes into a file of its own, and this is what to say of it. With no
    /// room for that file the text stays where it is kept, and that is said.
    pub(crate) fn draft_unread(&mut self, work: &Path, what: &str) -> String {
        let place = match self.drafts.unread(work) {
            Some(to) => format!("Its text is in {}. Open that in a text editor.", to.display()),
            None => format!("Its text is still kept, but it could not be written to a file of its own. Make room on the disk, then {}.", if is_unfiled(work) { "start Statics again" } else { "open it again" }),
        };
        format!("What you had not saved in {what} cannot be read by this version of Statics. {place}")
    }

    /// Shows the part on the Inspect page as it is now, when its file was written again since it was read. Its density and its
    /// densities list stay.
    pub fn part_wake(&mut self, cx: &mut Context<Self>) {
        self.part_files(true, cx);
    }

    /// Looks at the file of the part on the Inspect page. When it changed, the page says so at once, and the file is read again as
    /// soon as nobody is writing it. `now` does not wait for that.
    pub fn part_files(&mut self, now: bool, cx: &mut Context<Self>) {
        let front = self.page == Page::Part;
        let Some(p) = &mut self.part else { return };
        let Some(path) = p.path.clone() else { return };
        match p.behind.look(now) {
            Next::Same if !(p.behind.retry && opens(&path)) => return,
            Next::Wait => return cx.notify(),
            _ => {}
        }
        let name = p.title.clone();
        if p.older.is_some() {
            let told = format!("{name} or its older version has changed since it was compared. Choose Compare with older version… again to see it as it is now.");
            p.behind.held = Some(told.clone());
            // What is said of another page would only be in the way there.
            if now || front {
                self.say(told, false, cx);
            }
            return cx.notify();
        }
        // The part that was read stays on the page, with a word on it, until there is one to take its place.
        if !opens(&path) {
            p.behind.retry = path.exists();
            let why = if p.behind.retry { format!("{name} changed on disk and cannot be opened now. It is read again when it can be.") } else { format!("{name} is no longer there.") };
            p.behind.held = Some(format!("{why} The part here is the one that was read before."));
            return cx.notify();
        }
        p.behind = Behind::of([&path]);
        p.page.update(cx, |page, cx| page.load(name.clone(), move || quarter_kit::disk::read_whole(&path, quarter_kit::disk::LARGEST_PART).map(|b| (b, None)), cx));
        if let Some(m) = &mut p.mass {
            (m.once, m.waiting, m.clash) = (None, false, None);
        }
        self.mass_run(cx);
        if front && !now {
            self.say(format!("{name} changed on disk and was read again."), true, cx);
        }
    }

    /// The STEP file on the Inspect page, which a drawing can be made from.
    pub fn part_step(&self) -> Option<PathBuf> {
        self.part.as_ref().and_then(|p| p.path.clone()).filter(|p| crate::mass::is_step(&name_of(p)))
    }

    /// What of the drawn part is not saved: the part itself, or its drawing.
    pub fn part_unsaved(&self) -> Option<&'static str> {
        if self.drawing.as_ref().is_some_and(|d| d.dirty) {
            return Some("this part");
        }
        self.paper.as_ref().is_some_and(|p| p.of_drawn() && p.is_dirty()).then_some("the drawing of this part")
    }

    /// What is not saved, for the question when the window closes: None when nothing would be lost.
    pub fn close_question(&self, cx: &gpui::App) -> Option<String> {
        if self.drawing.as_ref().is_some_and(|d| d.dirty) {
            return Some("this part".into());
        }
        if self.paper.as_ref().is_some_and(|p| p.is_dirty()) {
            return Some("this drawing".into());
        }
        if self.check.as_ref().is_some_and(|k| k.is_dirty()) {
            return Some("this sheet".into());
        }
        if self.assembly.as_ref().is_some_and(|a| a.dirty) {
            return Some("this assembly".into());
        }
        self.written_unsaved(cx).map(|_| "this calculation".to_string())
    }

    /// Saves what has changed, whichever page is in front: the drawn part, then the calculation sheet. What is saved is
    /// brought to the front, so that its dialog or its sentence is seen. Both changed: the part first, and the next press
    /// saves the sheet.
    pub fn save_dirty(&mut self, cx: &mut Context<Self>) {
        if self.drawing.as_ref().is_some_and(|d| d.dirty) {
            self.page = Page::Draw;
            self.draw_save("part", cx);
        } else if self.paper.as_ref().is_some_and(|p| p.is_dirty()) {
            self.page = Page::Paper;
            self.paper_ask_save(cx);
        } else if self.check.as_ref().is_some_and(|k| k.is_dirty()) {
            self.page = Page::Check;
            self.check_save(cx);
        } else if self.assembly.as_ref().is_some_and(|a| a.dirty) {
            self.asm_save(cx);
        } else {
            self.say("Nothing has changed since the last save.", true, cx);
        }
        cx.notify();
    }

    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(24);
        if let Some(file) = recent_file() {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, serde_json::json!(self.recent).to_string());
        }
    }

    pub(crate) fn show(&mut self, title: String, path: Option<PathBuf>, older: Option<String>, files: impl FnOnce() -> Result<(Vec<u8>, Option<Vec<u8>>), String> + Send + 'static, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let name = title.clone();
        let behind = Behind::of(path.iter());
        // A STEP file that is added up too is parsed once: what the picture reads of its uses is handed to the sum.
        let once: Option<(PathBuf, crate::mass::Parsed)> = path.clone().filter(|_| crate::mass::is_step(&title)).map(|p| (p, Default::default()));
        let parsed = once.as_ref().map(|o| o.1.clone());
        let page = cx.new(|cx| {
            let mut p = PartPage::new(theme, "statics", cx);
            match once {
                Some((path, slot)) => {
                    let seen = crate::mass::stamp(&path);
                    p.load_by(name, files, move |name, bytes| {
                        let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
                        // The newer file is read first. The older one of a comparison is only drawn.
                        if slot.is_some() {
                            return quarter_solid::read(name, bytes);
                        }
                        let (picture, uses) = quarter_solid::read_step(bytes);
                        *slot = Some((seen, uses));
                        picture
                    }, cx);
                }
                None => p.load(name, files, cx),
            }
            p
        });
        cx.observe(&page, |s, page, cx| {
            let ready = !page.read(cx).reading() && s.part.as_mut().filter(|p| p.page == page).and_then(|p| p.mass.as_mut()).is_some_and(|m| std::mem::take(&mut m.waiting));
            if ready {
                s.mass_run(cx);
            }
        })
        .detach();
        // The densities list that the person opened for this file stays with it, also for Compare with older version. So does
        // what the last sum found: an assembly keeps its panel while it is added up again.
        let kept = self.part.as_ref().filter(|p| p.path.is_some() && p.path == path).and_then(|p| p.mass.as_ref()).map(|m| (m.list.clone(), m.list_of.clone(), m.assembly));
        let mass = path.clone().filter(|_| crate::mass::is_step(&title)).map(|p| {
            let mut m = crate::mass::Mass::new(title.clone(), crate::mass::Source::File(p));
            (m.list, m.list_of, m.assembly) = kept.unwrap_or_default();
            (m.once, m.waiting) = (parsed, true);
            m
        });
        let beside = mass.as_ref().is_some_and(|m| m.assembly);
        page.update(cx, |p, _| p.mass_beside = beside);
        self.part = Some(Part { title, path, older, page, mass, behind });
        // A clash check that still runs is of the file before.
        (self.page, self.notice, self.clashing) = (Page::Part, None, None);
        self.mass_run(cx);
        cx.notify();
    }

    /// An example that is an assembly gets its mass beside it, with the densities list that comes with it.
    fn sample_mass(&mut self, text: String, list: Option<(&str, &str)>, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.part {
            let mut m = crate::mass::Mass::new(p.title.clone(), crate::mass::Source::Text(std::sync::Arc::new(text)));
            m.list = list.map(|(n, t)| (n.to_string(), t.to_string()));
            p.mass = Some(m);
        }
        self.mass_run(cx);
    }

    pub fn sample(&mut self, which: &str, cx: &mut Context<Self>) {
        match which {
            "arm" => self.show("arm.stl".into(), None, Some("old arm".into()), || Ok((statics::sample::arm(125.), Some(statics::sample::arm(110.)))), cx),
            "stands" => {
                self.show("stands.step".into(), None, None, || Ok((statics::sample::STANDS.to_vec(), None)), cx);
                self.sample_mass(String::from_utf8_lossy(statics::sample::STANDS).into_owned(), None, cx);
            }
            "boxes" => {
                let text = crate::mass::boxes();
                let bytes = text.clone().into_bytes();
                self.show("two boxes.step".into(), None, None, move || Ok((bytes, None)), cx);
                self.sample_mass(text, Some(("densities.csv (example)", crate::mass::BOXES_LIST)), cx);
            }
            _ => {
                self.show("bracket.step".into(), None, None, || Ok((statics::sample::BRACKET.to_vec(), None)), cx);
                self.sample_mass(String::from_utf8_lossy(statics::sample::BRACKET).into_owned(), None, cx);
            }
        }
    }

    // ---------- parts lists

    pub fn ask_lists(&mut self, cx: &mut Context<Self>) {
        self.ask(false, cx, |s, a, cx| {
            let Some(a) = a.into_iter().next() else { return };
            if let Some(e) = bom::not_text(&name_of(&a)) {
                return s.say(e, false, cx);
            }
            s.say(format!("Older BOM: {}. Now select the newer one.", name_of(&a)), true, cx);
            s.ask(false, cx, move |s, b, cx| {
                let Some(b) = b.into_iter().next() else { return };
                if let Some(e) = bom::not_text(&name_of(&b)) {
                    return s.say(e, false, cx);
                }
                s.compare_lists(&a, &b, cx);
            });
        });
    }

    /// Compares two BOMs given as CSV, away from the window, and then shows what changed. Until then the page keeps what it had.
    pub fn compare_lists(&mut self, a: &Path, b: &Path, cx: &mut Context<Self>) {
        self.notice = None;
        self.compare_files(a, b, false, cx);
    }

    /// The window or the page came back: the two files of the comparison are looked at.
    pub fn lists_wake(&mut self, cx: &mut Context<Self>) {
        self.lists_files(true, cx);
    }

    /// Looks at the two files of the comparison on the page. When one changed, what was compared is not shown any more, and
    /// they are compared again once nobody is writing them. `now` does not wait for that.
    pub fn lists_files(&mut self, now: bool, cx: &mut Context<Self>) {
        let running = self.comparing.is_some();
        let Some(l) = &mut self.lists_of else { return };
        // A comparison that the person asked for runs. What it shows takes the place of this one.
        if running && !l.again {
            return;
        }
        let look = if now { l.files.look_now() } else { l.files.look() };
        let words = |m: &[(PathBuf, Moved)], before: &str| moved_words(m, Some(before).filter(|b| !b.is_empty()));
        match look {
            // Another program held a file. That file is as it was, and is open to us now.
            Look::Same if l.waits == Waits::Open && opens(&l.a) && opens(&l.b) => {
                let (a, b) = (l.a.clone(), l.b.clone());
                self.compare_files(&a, &b, true, cx);
            }
            Look::Same => {}
            Look::Moving(m) => {
                if std::mem::take(&mut l.again) {
                    self.comparing = None;
                }
                l.moved = words(&m, &l.moved);
                (l.held, l.waits) = (Some(l.moved.clone()), Waits::Change);
                cx.notify();
            }
            Look::Settled(m) => {
                l.moved = words(&m, &l.moved);
                l.held = Some(l.moved.clone());
                let (a, b) = (l.a.clone(), l.b.clone());
                self.compare_files(&a, &b, true, cx);
            }
        }
    }

    /// `again` is a comparison that nobody asked for, of files that changed on disk: the old answer is gone meanwhile, and one
    /// that cannot be made leaves it gone.
    fn compare_files(&mut self, a: &Path, b: &Path, again: bool, cx: &mut Context<Self>) {
        let (a, b, names) = (a.to_path_buf(), b.to_path_buf(), (name_of(a), name_of(b)));
        let (older, newer) = names.clone();
        // Looked at before they are read: a change in between is then seen as one.
        let files = Inputs::of([&a, &b]);
        let running = self.comparing.is_some();
        if let Some(l) = &mut self.lists_of {
            if again {
                (l.files, l.waits) = (files.clone(), Waits::Change);
            } else if running && l.again {
                // The one that nobody asked for makes room. It is made after all when this one gives no answer.
                l.waits = Waits::Open;
            }
            l.again = again;
        }
        let (x_file, y_file) = (a.clone(), b.clone());
        quarter_kit::work::run(self, |s| &mut s.comparing, format!("Comparing {older} with {newer}"), cx, move |signal| -> Result<Box<BomReport>, Unmade> {
            let read = |p: &Path| quarter_report::read_file(p, quarter_kit::disk::LARGEST_SHEET).map_err(|e| Unmade { shut: shut(&e), why: format!("{}: {e}", name_of(p)) }).and_then(|b| statics::csv::text_of(&name_of(p), b).map_err(Unmade::from)).map(|t| t.trim_start_matches('\u{feff}').to_string());
            let (x, y) = (read(&x_file)?, read(&y_file)?);
            // Nobody waits for it any more, and what is returned here is not shown.
            if signal.stopped() {
                return Err(String::new().into());
            }
            let r = bom::compare(&older, &x, &newer, &y, bom::Options { sum_duplicates: true });
            if let Some(e) = &r.report.error {
                return Err(format!("These BOMs could not be compared: {}", e.message).into());
            }
            Ok(Box::new(r))
        }, move |s, r, cx| match r {
            Ok(r) => {
                let changed = s.lists_of.take().filter(|_| again).map(|l| l.moved);
                if !again {
                    s.lists_shown = LISTS_STEP;
                }
                s.lists = Some((names.0, names.1, r));
                s.lists_of = Some(Compared { a, b, files, held: None, moved: String::new(), waits: Waits::Change, again: false });
                match changed {
                    Some(c) => s.say(format!("{c} Compared again."), true, cx),
                    None => s.notice = None,
                }
            }
            Err(e) if again => {
                if let Some(l) = &mut s.lists_of {
                    l.again = false;
                    l.waits = if e.shut { Waits::Open } else { Waits::Change };
                    l.held = Some(format!("{} {}", l.moved, e.why).trim_start().to_string());
                }
            }
            Err(e) => s.say(e.why, false, cx),
        });
    }

    /// The person wants the comparison on the page after all, which they had stopped.
    pub fn compare_again(&mut self, cx: &mut Context<Self>) {
        let Some(l) = &mut self.lists_of else { return };
        l.held = Some(l.moved.clone());
        let (a, b) = (l.a.clone(), l.b.clone());
        self.compare_files(&a, &b, true, cx);
    }

    pub fn stop_lists(&mut self, cx: &mut Context<Self>) {
        if self.comparing.take().is_some() {
            // One that ran by itself leaves the page without an answer, so the page says why and offers it again.
            if let Some(l) = self.lists_of.as_mut().filter(|l| l.again) {
                (l.again, l.waits) = (false, Waits::Press);
                l.held = Some(format!("{} You stopped the comparison.", l.moved).trim_start().to_string());
            }
            self.say("Stopped, so these BOMs were not compared.", true, cx);
        }
    }

    // ---------- commands

    pub fn key_of(&self, id: &str, cx: &gpui::App) -> String {
        let own = quarter_kit::prefs(cx).own_keys().into_iter().find(|k| k.0 == id).map(|k| k.1);
        own.unwrap_or_else(|| COMMANDS.iter().find(|c| c.0 == id).map(|c| c.2.to_string()).unwrap_or_default())
    }

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if quarter_kit::tab_moves(e, window, cx) {
            return;
        }
        let k = &e.keystroke;
        let (typing, held) = (!self.focus.is_focused(window), k.modifiers.control || k.modifiers.platform);
        if self.page == Page::Draw && (!typing || k.key == "escape") && self.sketch_key(e, cx) {
            return cx.stop_propagation();
        }
        if self.page == Page::Paper && !typing && !held && matches!(k.key.as_str(), "up" | "down") {
            self.paper_step(k.key == "down", cx);
            return cx.stop_propagation();
        }
        if k.key == "escape" {
            window.focus(&self.focus, cx);
            self.paper_close_tolerance(cx);
            (self.notice, self.open_choice) = (None, None);
            return cx.notify();
        }
        if typing && !held {
            return;
        }
        let mut name = String::new();
        for (on, n) in [(held, "ctrl-"), (k.modifiers.alt, "alt-"), (k.modifiers.shift, "shift-")] {
            if on {
                name += n;
            }
        }
        name += &k.key;
        // Redo has two keys, as in every program.
        let id = COMMANDS.iter().map(|c| c.0).find(|id| self.key_of(id, cx) == name).or_else(|| (name == "ctrl-shift-z").then_some("edit.redo"));
        if let Some(id) = id {
            self.command(id, window, cx);
            cx.stop_propagation();
        }
    }

    pub fn command(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let view = match self.page {
            Page::Part => self.part.as_ref().map(|p| p.page.read(cx).view.clone()),
            Page::Draw => self.drawing.as_ref().map(|d| d.view.clone()),
            Page::Check => self.check.as_ref().and_then(|k| k.look()).map(|p| p.read(cx).view.clone()),
            Page::Stress => self.stress.as_ref().map(|s| s.view.clone()),
            Page::Assembly => self.assembly.as_ref().map(|a| a.view.clone()),
            _ => None,
        };
        match (id, view) {
            ("file.open", _) => self.ask_open(cx),
            // A part without a file, such as an example, is told so there.
            ("file.compare", _) if self.page == Page::Part && self.part.is_some() => self.ask_older(cx),
            ("file.compare", _) => self.say("Open the newer version from a file first, with Open part…. Then this command asks for the older one.", false, cx),
            ("file.versions", _) => {
                let file = self.drawing.as_ref().filter(|_| self.page == Page::Draw).and_then(|d| d.path.clone()).or_else(|| self.part.as_ref().and_then(|p| p.path.clone())).or_else(|| self.recent.first().cloned());
                let unsaved = self.drawing.as_ref().is_some_and(|d| d.dirty);
                if let Err(e) = quarter_kit::versions::show(file.as_deref(), unsaved, "quarter.statics", cx) {
                    self.say(e, false, cx);
                }
            }
            ("view.parts", _) => self.go_to(Page::Part, cx),
            ("view.draw", _) => self.page = Page::Draw,
            ("file.save", _) if self.page == Page::Draw && self.drawing.is_some() => self.draw_save("part", cx),
            ("file.save", _) if self.page == Page::Check && self.check.is_some() => self.check_save(cx),
            ("file.save", _) if self.page == Page::Paper && self.paper.is_some() => self.paper_ask_save(cx),
            ("file.save", _) if self.page == Page::Sums && self.written_on.is_some() => {
                if let Some(kind) = self.written_on {
                    self.written_save(kind, cx);
                }
            }
            ("file.save", _) if self.page == Page::Stress && self.stress.is_some() => self.stress_save(false, cx),
            ("file.save", _) if self.page == Page::Assembly && self.assembly.is_some() => self.asm_save(cx),
            ("file.step", _) if self.page == Page::Assembly && self.assembly.is_some() => self.asm_export("step", cx),
            ("file.assembly", _) => self.asm_new(cx),
            ("view.assembly", _) => self.go_to(Page::Assembly, cx),
            ("edit.undo" | "edit.redo", _) if self.page == Page::Assembly && self.assembly.is_some() => self.asm_undo(id == "edit.undo", cx),
            ("file.save", _) => self.save_unsaved(cx),
            ("file.drawing", _) if self.page == Page::Part && self.part_step().is_some() => {
                let step = self.part_step();
                self.paper_open(step, cx)
            }
            ("file.drawing", _) if self.page == Page::Part && self.part.is_some() => self.say("A drawing is made from a STEP file or from a part that was drawn here. An example of this page has no file.", false, cx),
            ("file.drawing", _) => self.paper_open(None, cx),
            ("file.report", _) if self.page == Page::Paper && self.paper.is_some() => self.paper_export("pdf", cx),
            ("file.pdf", _) => self.paper_export("pdf", cx),
            ("file.dxf", _) => self.paper_export("dxf", cx),
            ("file.svg", _) => self.paper_export("svg", cx),
            ("edit.undo" | "edit.redo", _) if self.page == Page::Paper && self.paper.is_some() => self.paper_undo(id == "edit.undo", cx),
            ("view.paper", _) => self.paper_front(cx),
            ("view.stress", _) => self.stress_front(cx),
            ("file.report", _) if self.page == Page::Stress => self.stress_save(true, cx),
            ("view.fit", _) if self.page == Page::Paper && self.paper.is_some() => {
                if let Some(p) = &self.paper {
                    p.view.update(cx, |v, cx| v.fit(cx));
                }
            }
            ("file.step" | "file.stl", _) if self.page == Page::Draw && self.drawing.is_some() => self.draw_save(if id == "file.step" { "step" } else { "stl" }, cx),
            ("file.step" | "file.stl", _) => self.say("Export works on the Draw page, for a part that was drawn in Statics, and on the Assembly page. Open or draw one there first.", false, cx),
            ("file.new", _) => self.leave(cx, |s, cx| s.draw_new(cx)),
            ("file.report" | "file.excel", _) if self.page == Page::Check && self.check.is_some() => self.check_report(if id == "file.report" { As::Page } else { As::Excel }, cx),
            ("file.copy-result", _) if self.page == Page::Check && self.check.is_some() => self.check_report(As::Text, cx),
            ("file.copy-result", _) if self.page == Page::Sums && !self.vn_on && self.written_on.is_none() => self.copy_sum(cx),
            ("file.copy-result", _) if self.page == Page::Part && self.part.as_ref().and_then(|p| p.mass.as_ref()).is_some_and(|m| m.assembly) => self.mass_copy(cx),
            ("file.copy-result", _) => self.say("Only the result of a calculation sheet or the mass of an assembly is copied. Open a sheet on the Check page first.", false, cx),
            ("file.report" | "file.excel", _) => self.say("Reports are saved from a calculation sheet. Open or start one on the Check page first.", false, cx),
            ("edit.undo" | "edit.redo", _) if self.page == Page::Check && self.check.is_some() => self.check_undo(id == "edit.undo", cx),
            ("edit.undo", _) if self.page == Page::Draw && self.drawing.is_some() => self.draw_undo(true, cx),
            ("edit.redo", _) if self.page == Page::Draw && self.drawing.is_some() => self.draw_undo(false, cx),
            ("edit.undo" | "edit.redo", _) => self.say("Undo and Redo work on a part on the Draw page, on an assembly, on a drawing and on a sheet on the Check page. Nothing is open to change here.", true, cx),
            ("view.check", _) => self.tab(Page::Check, cx),
            ("view.sums", _) => self.go_to(Page::Sums, cx),
            ("view.stock", _) => self.open_stock(cx),
            ("view.lists", _) => self.go_to(Page::Lists, cx),
            ("view.fit", Some(v)) => v.update(cx, |v, cx| v.fit(cx)),
            ("view.cut", Some(v)) => v.update(cx, |v, cx| v.next_cut(cx)),
            (look, Some(v)) if look.starts_with("look.") => {
                // Where each side looks from is the kit's, as are the words over the view.
                let (turn, tilt) = quarter_kit::solid::side(look).unwrap_or((quarter_kit::solid::SIDES[0].1, quarter_kit::solid::SIDES[0].2));
                v.update(cx, |v, cx| v.look_from(turn, tilt, cx));
            }
            ("app.settings", _) => self.settings("look", cx),
            ("help.about", _) => self.settings("about", cx),
            // The menu has these only with a part in front. Their keys work on every page, and there may be nothing to turn.
            (look, None) if matches!(look, "view.fit" | "view.cut") || look.starts_with("look.") => self.say("No 3D part is on this page. Open one on the Inspect, Draw or Assembly page first.", true, cx),
            _ => {}
        }
        cx.notify();
    }

    pub fn settings(&mut self, page: &str, cx: &mut Context<Self>) {
        use quarter_kit::settings::{About, Command, Extra};
        let me = cx.entity();
        let about = About {
            name: "Statics",
            app_id: "quarter.statics",
            extras: vec![Extra {
                page: "about",
                title: "Statics",
                about: "version about licence",
                draw: Rc::new(|t, _, _| {
                    let pair = |a: &str, b: String| gpui::div().flex().gap_4().px_4().py_2().child(gpui::div().w(gpui::px(150.)).text_color(c(t.ink_2)).child(a.to_string())).child(b);
                    gpui::div()
                        .child(pair("Made by", "Quarter".into()))
                        .children(quarter_kit::settings::company(t))
                        .child(pair("Version", env!("CARGO_PKG_VERSION").to_string()))
                        .child(pair("Files", "Parts drawn in Statics (.part), assemblies (.assy), their drawings (.title, .callouts; saved as PDF, DXF and SVG), calculation sheets (.check), V-n diagrams (.vn), STEP (.step, .stp), STL, 3MF, OBJ, and BOMs (.csv)".into()))
                        .child(pair("Drawn with", format!("solidcore by the SolidCraft project, from NVIDIA's SMLib (Apache-2.0), Spade (MIT, Apache-2.0), {}", quarter_kit::settings::drawn_with())))
                        .into_any_element()
                }),
            }],
            commands: Rc::new(move |cx| COMMANDS.iter().map(|(id, title, _)| Command { id, title, keys: me.read(cx).key_of(id, cx) }).collect()),
            act: Rc::new(|_, _, _| {}),
        };
        let page = page.to_string();
        cx.defer(move |cx| quarter_kit::settings::open(about, &page, cx));
    }
}

#[cfg(test)]
mod report_tests {
    use super::report_offered;

    #[test]
    fn a_report_is_offered_only_on_the_check_page_with_a_sheet() {
        assert!(report_offered("file.report", true, true) && report_offered("file.excel", true, true));
        assert!(!report_offered("file.report", false, true), "another page");
        assert!(!report_offered("file.excel", true, false), "no sheet");
        assert!(report_offered("file.save", false, false));
    }
}

#[cfg(test)]
mod silent_tests {
    use super::{Page, Statics};

    /// The keys of these commands work on every page. Where one has nothing to work on it says so, and does not do nothing.
    #[gpui::test]
    fn a_command_with_nothing_to_work_on_says_why(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        for page in [Page::Home, Page::Part, Page::Draw, Page::Check, Page::Sums, Page::Lists, Page::Paper, Page::Stress, Page::Assembly] {
            for id in ["file.compare", "file.save", "file.report", "file.excel", "file.copy-result", "file.step", "file.stl", "file.drawing", "file.pdf", "file.dxf", "file.svg", "edit.undo", "edit.redo", "view.fit", "view.cut", "look.front"] {
                s.update_in(cx, |s, w, cx| {
                    (s.page, s.notice) = (page, None);
                    s.command(id, w, cx);
                });
                assert!(s.read_with(cx, |s, _| s.notice.is_some()), "{id} does nothing and says nothing");
            }
        }
    }
}

#[cfg(test)]
mod broken_part_tests {
    use super::Statics;

    #[gpui::test]
    fn a_broken_part_file_leaves_the_changed_part_as_it_is(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        let file = std::env::temp_dir().join(format!("statics-broken-{}.part", std::process::id()));
        std::fs::write(&file, "not a part [").unwrap();
        s.update(cx, |s, cx| {
            s.draw_new(cx);
            s.draw_change(cx, |d| d.doc.name = "Lid".into());
            s.open(file.clone(), cx);
        });
        std::fs::remove_file(&file).unwrap();
        assert!(!cx.update(|w, _| quarter_kit::ask::is_open(w)), "nothing is asked");
        s.read_with(cx, |s, _| {
            assert!(s.drawing.as_ref().is_some_and(|d| d.dirty && d.doc.name == "Lid"));
            assert!(s.notice.as_ref().is_some_and(|n| !n.1 && n.0.contains("could not be opened")));
        });
    }
}

#[cfg(test)]
mod copy_sum_tests {
    use super::{Page, Statics};

    #[gpui::test]
    fn the_copy_key_copies_the_calculation_on_screen(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
        let (s, cx) = cx.add_window_view(|window, cx| Statics::new(None, window, cx));
        s.update_in(cx, |s, w, cx| {
            s.page = Page::Sums;
            s.command("file.copy-result", w, cx);
        });
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        assert!(text.starts_with(&format!("# {}", statics::sums::SUMS[0].name)), "{text}");
    }
}

#[cfg(test)]
mod older_tests {
    use super::older_refused;

    /// An older STL against a newer STEP would be read by the STEP reader, fail, and show the part as if nothing changed.
    #[test]
    fn an_older_file_of_another_kind_is_refused_with_a_sentence() {
        assert!(older_refused("arm.stl", "arm.step").is_some_and(|w| w.contains("nothing was compared")));
        assert!(older_refused("arm.txt", "arm.step").is_some_and(|w| w.contains("nothing was compared")));
        // Two files of a kind that Statics does not read are not compared either, though their endings are alike.
        assert!(older_refused("old.txt", "new.txt").is_some_and(|w| w.contains("not a part that Statics can read")));
        assert_eq!(older_refused("arm-old.stp", "arm.STEP"), None);
        assert_eq!(older_refused("a.stl", "b.stl"), None);
    }
}

#[cfg(test)]
mod side_tests {
    /// The view words and where each side looks from are the kit's: Statics' "look.*" commands are exactly the kit's
    /// sides, in name and title, and Statics keeps no table of angles of its own.
    #[test]
    fn the_sides_of_the_view_are_the_kits() {
        let mine: Vec<(String, String)> = super::COMMANDS.iter().filter(|c| c.0.starts_with("look.")).map(|c| (c.0.to_string(), c.1.to_string())).collect();
        let mut kit: Vec<(String, String)> = quarter_kit::solid::side_commands().collect();
        let mut sorted = mine.clone();
        (sorted.sort(), kit.sort());
        assert_eq!(sorted, kit, "the look commands follow the kit's sides");
        for (id, _) in &mine {
            assert!(quarter_kit::solid::side(id).is_some(), "{id} has a place in the kit");
        }
        assert_eq!(quarter_kit::solid::side("look.front"), Some((0., 0.)));
        let src = include_str!("state.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!src.contains("(0., -90.)") && !src.contains("(270., 0.)"), "no copy of the angles");
        let ui: String = ["view.rs", "draw.rs", "check.rs"].iter().map(|f| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(f)).unwrap_or_default()).collect();
        assert!(!ui.contains("\"Corner\", \"Front\""), "no copy of the words");
    }
}
