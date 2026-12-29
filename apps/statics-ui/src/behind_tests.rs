//! A file changed behind a page: beside another window the page follows it, nothing older is written, and nothing typed is lost.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui::{Entity, TestAppContext, VisualTestContext};
use quarter_kit::inputs::EVERY;
use quarter_model::{Doc, Engine};

use crate::state::{Behind, Next, Page, Statics};

/// A plate this wide, 40 x 6 mm, with one hole in its middle.
fn plate(wide: u32) -> String {
    format!("name = \"Plate\"\nmaterial = \"Aluminum 6061-T6\"\n\n[values]\nwide = \"{wide} mm\"\n\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\non = \"ground\"\nby = \"6 mm\"\nshape = [{{ rect = [\"wide\", \"40 mm\"] }}]\n\n[[step]]\nname = \"Bore\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nshape = [{{ circle = \"8 mm\" }}]\n")
}

fn step(wide: u32) -> String {
    Engine::default().build(Doc::read(&plate(wide)).unwrap(), true).1.step_file.expect("a STEP file")
}

/// A window that is not in front: the person works in another one.
fn window(cx: &mut TestAppContext) -> (Entity<Statics>, &mut VisualTestContext) {
    cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
    cx.add_window_view(|window, cx| Statics::new(None, window, cx))
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("statics-behind-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Writes a file with a time of its own, whatever the clock of the disk can tell apart.
fn put(file: &Path, text: &str, later: u64) {
    std::fs::write(file, text).unwrap();
    std::fs::File::options().write(true).open(file).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + later)).unwrap();
}

/// One look of the clock.
fn tick(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(EVERY);
    cx.run_until_parked();
}

fn open(s: &Entity<Statics>, file: &Path, cx: &mut VisualTestContext) {
    let file = file.to_path_buf();
    s.update(cx, |s, cx| s.open(file, cx));
    cx.run_until_parked();
}

/// The person names the file in the dialog that stands open.
fn answer(to: &Path, cx: &mut VisualTestContext) {
    let at = to.to_path_buf();
    cx.simulate_new_path_selection(move |_| Some(at));
    cx.run_until_parked();
}

fn notice(s: &Entity<Statics>, cx: &mut VisualTestContext) -> (String, bool) {
    s.read_with(cx, |s, _| s.notice.clone().unwrap_or_default())
}

fn wide(s: &Entity<Statics>, cx: &mut VisualTestContext) -> String {
    s.read_with(cx, |s, _| s.drawing.as_ref().unwrap().doc.values[0].1.clone())
}

/// Whether the sheet that is the current one has this number on it.
fn sheet_has(s: &Entity<Statics>, words: &str, cx: &mut VisualTestContext) -> bool {
    s.read_with(cx, |s, _| {
        let p = s.paper.as_ref().unwrap();
        p.current && p.made.as_ref().is_some_and(|m| m.sheet.words.iter().any(|w| w.3 == words))
    })
}

#[test]
fn a_change_is_held_until_it_is_read_and_refused_once_or_always() {
    let d = folder("held");
    let f = d.join("a.part");
    put(&f, "one", 0);
    let mut b = Behind::of([&f]);
    assert_eq!((b.look(false), b.refuses(false)), (Next::Same, None));
    put(&f, "two", 5);
    assert_eq!(b.look(false), Next::Wait);
    assert!(b.moving && b.held.as_deref() == Some("a.part changed on disk."), "{b:?}");
    assert_eq!(b.look(false), Next::Read);
    assert!(!b.moving && b.held.is_some());
    assert!(b.refuses(true).is_some() && b.refuses(true).is_none(), "said one time");
    assert!(b.refuses(false).is_some(), "never written");
    // Another change is said again.
    put(&f, "three", 10);
    assert_eq!(b.look(true), Next::Read);
    assert!(b.refuses(true).is_some());
    std::fs::remove_dir_all(&d).unwrap();
}

/// The diagram that was on screen was written after its file had changed behind the dialog, and with the clock it would be one
/// that nobody has seen.
#[gpui::test]
fn a_diagram_is_not_saved_when_its_file_changed_behind_the_dialog(cx: &mut TestAppContext) {
    let d = folder("vn-dialog");
    let (f, to) = (d.join("light.vn"), d.join("light.svg"));
    let at = |n: &str| statics::vn::EXAMPLE.replace("limit load factor up = 3.8", &format!("limit load factor up = {n}"));
    put(&f, &at("3.8"), 0);
    let (s, cx) = window(cx);
    open(&s, &f, cx);
    for (looks, n, later) in [(0, "3.6", 5), (2, "3.4", 10)] {
        s.update(cx, |s, cx| s.vn_save(cx));
        cx.run_until_parked();
        put(&f, &at(n), later);
        (0..looks).for_each(|_| tick(cx));
        answer(&to, cx);
        let (text, good) = notice(&s, cx);
        assert!(!good && text.starts_with("Not saved: light.vn changed on disk since this diagram."), "{looks} looks: {text}");
        assert!(!to.exists(), "{looks} looks: a diagram that nobody has seen, or an old one, was written");
    }
    s.update(cx, |s, cx| s.vn_save(cx));
    cx.run_until_parked();
    answer(&to, cx);
    assert!(notice(&s, cx).1, "{:?}", notice(&s, cx));
    assert_eq!(std::fs::read_to_string(&to).unwrap(), statics::vn::svg(&statics::vn::read("light.vn", &at("3.4"), None).unwrap()));
    std::fs::remove_dir_all(&d).unwrap();
}

/// The three pages went on with the file from before until somebody came back to the window.
#[gpui::test]
fn beside_another_window_the_pages_follow_their_files(cx: &mut TestAppContext) {
    let d = folder("clock");
    let (vn, part, two) = (d.join("light.vn"), d.join("plate.part"), d.join("two.step"));
    put(&vn, statics::vn::EXAMPLE, 0);
    put(&part, &plate(60), 0);
    put(&two, &crate::mass::boxes(), 0);
    let (s, cx) = window(cx);
    for f in [&vn, &part, &two] {
        open(&s, f, cx);
    }
    let mass = |s: &Entity<Statics>, cx: &mut VisualTestContext| s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().text());
    let held = |s: &Entity<Statics>, cx: &mut VisualTestContext| s.read_with(cx, |s, _| [s.vn.as_ref().unwrap().behind.held.is_some(), s.drawing.as_ref().unwrap().behind.held.is_some(), s.part.as_ref().unwrap().behind.held.is_some()]);
    let before = mass(&s, cx);
    assert!(before.is_some());
    s.update(cx, |s, _| (s.page, s.notice) = (Page::Stock, None));
    put(&vn, &statics::vn::EXAMPLE.replace("dive speed = 90 m/s", "dive speed = 90 m"), 5);
    put(&part, &plate(70), 5);
    put(&two, std::str::from_utf8(statics::sample::STANDS).unwrap(), 5);
    tick(cx);
    assert_eq!(held(&s, cx), [true; 3], "each page says that its file changed, while it may still be written");
    tick(cx);
    assert_eq!(held(&s, cx), [false; 3]);
    assert!(s.read_with(cx, |s, _| s.vn.as_ref().unwrap().got.is_err()), "the diagram is of the file before");
    assert_eq!(wide(&s, cx), "70 mm");
    assert_ne!(mass(&s, cx), before, "the mass is that of the file before");
    assert!(s.read_with(cx, |s, _| s.page == Page::Stock && s.notice.is_none()), "the page in front stays, and nothing is said there");
    // On its own page the change is seen at once.
    s.update(cx, |s, _| s.page = Page::Part);
    put(&two, &crate::mass::boxes(), 10);
    tick(cx);
    assert!(cx.debug_bounds("part-held").is_some());
    tick(cx);
    assert!(cx.debug_bounds("part-held").is_none());
    assert_eq!(mass(&s, cx), before);
    // Without its file the part stays, with a word on it.
    std::fs::remove_file(&two).unwrap();
    tick(cx);
    tick(cx);
    assert!(s.read_with(cx, |s, _| s.part.as_ref().unwrap().behind.held.as_ref().is_some_and(|w| w.contains("no longer there"))));
    assert_eq!(mass(&s, cx), before);
    std::fs::remove_dir_all(&d).unwrap();
}

#[gpui::test]
fn an_export_is_not_written_when_the_part_changed_behind_the_dialog(cx: &mut TestAppContext) {
    let d = folder("draw-dialog");
    let part = d.join("plate.part");
    put(&part, &plate(60), 0);
    let (s, cx) = window(cx);
    open(&s, &part, cx);
    let mut later = 0;
    for kind in ["stl", "step"] {
        let to = d.join(format!("plate.{kind}"));
        for looks in [0, 2] {
            later += 5;
            let now = 60 + later as u32;
            s.update(cx, |s, cx| s.draw_save(kind, cx));
            cx.run_until_parked();
            put(&part, &plate(now), later);
            (0..looks).for_each(|_| tick(cx));
            answer(&to, cx);
            let (text, good) = notice(&s, cx);
            assert!(!good && text.starts_with("Not saved: plate.part changed on disk since it was shown."), "{kind}, {looks} looks: {text}");
            assert!(!to.exists(), "{kind}, {looks} looks: it was written");
            assert_eq!(wide(&s, cx), format!("{now} mm"), "read again");
        }
        s.update(cx, |s, cx| s.draw_save(kind, cx));
        cx.run_until_parked();
        answer(&to, cx);
        assert!(notice(&s, cx).1 && to.is_file(), "{kind}: {:?}", notice(&s, cx));
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// Changes of the person are never read over. They may still be exported and saved, once it is said that the file changed.
#[gpui::test]
fn a_part_with_changes_stays_and_the_change_on_disk_is_said(cx: &mut TestAppContext) {
    let d = folder("dirty");
    let (part, to) = (d.join("plate.part"), d.join("plate.stl"));
    put(&part, &plate(60), 0);
    let (s, cx) = window(cx);
    open(&s, &part, cx);
    s.update(cx, |s, cx| s.draw_change(cx, |d| d.doc.values[0].1 = "75 mm".into()));
    put(&part, &plate(70), 5);
    (0..3).for_each(|_| tick(cx));
    assert_eq!(wide(&s, cx), "75 mm", "what was drawn here is gone");
    assert!(notice(&s, cx).0.contains("changes that are not saved, and they stay"), "{:?}", notice(&s, cx));
    assert!(cx.debug_bounds("draw-held").is_some());
    s.update(cx, |s, cx| s.draw_save("stl", cx));
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path() && notice(&s, cx).0.starts_with("Not saved. plate.part changed on disk."), "{:?}", notice(&s, cx));
    s.update(cx, |s, cx| s.draw_save("stl", cx));
    cx.run_until_parked();
    answer(&to, cx);
    assert!(to.is_file(), "{:?}", notice(&s, cx));
    s.update(cx, |s, cx| s.draw_save("part", cx));
    assert_eq!(notice(&s, cx), (quarter_kit::disk::CHANGED.to_string(), false));
    assert!(std::fs::read_to_string(&part).unwrap().contains("70 mm"), "theirs is still there");
    s.update(cx, |s, cx| s.draw_save("part", cx));
    assert!(std::fs::read_to_string(&part).unwrap().contains("75 mm"));
    tick(cx);
    assert!(s.read_with(cx, |s, _| s.drawing.as_ref().unwrap().behind.held.is_none()), "the own save is no change of somebody else");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Save on a part without changes wrote the old part over a newer file at the second press.
#[gpui::test]
fn save_without_a_change_takes_the_newer_file(cx: &mut TestAppContext) {
    let d = folder("clean");
    let part = d.join("plate.part");
    put(&part, &plate(60), 0);
    let (s, cx) = window(cx);
    open(&s, &part, cx);
    put(&part, &plate(70), 5);
    s.update(cx, |s, cx| s.draw_save("part", cx));
    cx.run_until_parked();
    assert!(notice(&s, cx).0.starts_with("Not saved: plate.part changed on disk"), "{:?}", notice(&s, cx));
    assert_eq!((wide(&s, cx), std::fs::read_to_string(&part).unwrap()), ("70 mm".to_string(), plate(70)));
    // The file goes away: what is on screen is all that is left of it.
    std::fs::remove_file(&part).unwrap();
    tick(cx);
    tick(cx);
    assert_eq!(wide(&s, cx), "70 mm");
    assert!(s.read_with(cx, |s, _| s.drawing.as_ref().unwrap().behind.held.is_some()));
    std::fs::remove_dir_all(&d).unwrap();
}

#[gpui::test]
fn a_sheet_is_not_saved_when_the_part_or_the_title_block_changed_behind_the_dialog(cx: &mut TestAppContext) {
    let d = folder("paper-dialog");
    let (part, title, to) = (d.join("plate.part"), d.join("plate.part.title"), d.join("plate.pdf"));
    put(&part, &plate(60), 0);
    let (s, cx) = window(cx);
    open(&s, &part, cx);
    s.update(cx, |s, cx| s.paper_open(None, cx));
    cx.run_until_parked();
    s.update(cx, |s, cx| s.paper_change(cx, |f| f.text[0] = "BR-10".into()));
    cx.run_until_parked();
    s.update(cx, |s, cx| s.paper_save(cx));
    let kept = std::fs::read_to_string(&title).unwrap();
    assert!(sheet_has(&s, "60", cx) && kept.contains("part number = BR-10"));
    let save = |looks: usize, meanwhile: &dyn Fn(), cx: &mut VisualTestContext| {
        s.update(cx, |s, cx| s.paper_export("pdf", cx));
        cx.run_until_parked();
        meanwhile();
        (0..looks).for_each(|_| tick(cx));
        answer(&to, cx);
        notice(&s, cx)
    };
    for (looks, now, later) in [(0, 70, 5), (2, 80, 10)] {
        let (text, good) = save(looks, &|| put(&part, &plate(now), later), cx);
        assert!(!good && text.starts_with("Not saved: "), "{looks} looks: {text}");
        assert!(!to.exists(), "{looks} looks: the sheet of the part before was written");
        assert!(sheet_has(&s, &now.to_string(), cx), "{looks} looks: it is drawn again");
        assert!(s.read_with(cx, |s, _| s.page == Page::Paper));
    }
    for (looks, number, later) in [(0, "BR-11", 15), (2, "BR-12", 20)] {
        let (text, good) = save(looks, &|| put(&title, &kept.replace("BR-10", number), later), cx);
        assert!(!good && text.starts_with("Not saved: "), "{looks} looks: {text}");
        assert!(!to.exists(), "{looks} looks: the sheet with the title block before was written");
        assert_eq!(s.read_with(cx, |s, _| s.paper.as_ref().unwrap().form.text[0].clone()), number);
    }
    let (text, good) = save(0, &|| (), cx);
    assert!(good && to.is_file(), "{text}");
    std::fs::remove_dir_all(&d).unwrap();
}

/// The drawing of a STEP file, beside the CAD program that writes it.
#[gpui::test]
fn the_sheet_of_a_step_file_follows_it_and_keeps_what_was_typed(cx: &mut TestAppContext) {
    let d = folder("paper-clock");
    let (file, title, to) = (d.join("plate.step"), d.join("plate.step.title"), d.join("plate.pdf"));
    put(&file, &step(60), 0);
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.paper_open(Some(file.clone()), cx));
    cx.run_until_parked();
    s.update(cx, |s, cx| s.paper_change(cx, |f| f.text[0] = "BR-10".into()));
    cx.run_until_parked();
    s.update(cx, |s, cx| s.paper_save(cx));
    let kept = std::fs::read_to_string(&title).unwrap();
    assert!(sheet_has(&s, "60", cx));
    put(&file, &step(70), 5);
    tick(cx);
    assert!(!s.read_with(cx, |s, _| s.paper.as_ref().unwrap().current), "the sheet is of the file before");
    assert!(cx.debug_bounds("paper-held").is_some());
    tick(cx);
    assert!(sheet_has(&s, "70", cx) && cx.debug_bounds("paper-held").is_none());
    // Typed here and not saved, while somebody else writes the title block.
    s.update(cx, |s, cx| s.paper_change(cx, |f| f.text[0] = "BR-20".into()));
    cx.run_until_parked();
    put(&title, &kept.replace("BR-10", "BR-30"), 10);
    (0..3).for_each(|_| tick(cx));
    assert_eq!(s.read_with(cx, |s, _| s.paper.as_ref().unwrap().form.text[0].clone()), "BR-20", "what was typed is gone");
    assert!(notice(&s, cx).0.contains("they stay") && cx.debug_bounds("paper-held").is_some(), "{:?}", notice(&s, cx));
    s.update(cx, |s, cx| s.paper_export("pdf", cx));
    assert!(!cx.did_prompt_for_new_path() && notice(&s, cx).0.starts_with("Not saved. plate.step.title changed on disk."), "{:?}", notice(&s, cx));
    s.update(cx, |s, cx| s.paper_export("pdf", cx));
    cx.run_until_parked();
    answer(&to, cx);
    assert!(to.is_file(), "{:?}", notice(&s, cx));
    assert!(std::fs::read_to_string(&title).unwrap().contains("BR-30"), "the title block of somebody else is written over without a word");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Another program holds the two lists of the person for a while and lets them go without a change, which no time and size can tell.
#[cfg(unix)]
#[gpui::test]
fn a_list_that_was_held_is_read_when_it_is_let_go(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let d = folder("lists-held");
    let (bearings, densities) = (d.join("mine.csv"), d.join("densities.csv"));
    let lock = |to: u32| {
        for f in [&bearings, &densities] {
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(to)).unwrap();
        }
    };
    put(&bearings, statics::bearings::EXAMPLE, 0);
    put(&densities, crate::mass::BOXES_LIST, 0);
    lock(0);
    let may = std::fs::File::open(&bearings).is_ok();
    lock(0o644);
    if may {
        // The administrator opens every file.
        return std::fs::remove_dir_all(&d).unwrap();
    }
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.sample("boxes", cx));
    cx.run_until_parked();
    s.update(cx, |s, cx| {
        s.mass_densities(&densities, cx);
        s.open_bearings(&bearings, cx);
    });
    cx.run_until_parked();
    let there = |s: &Statics| {
        let m = s.part.as_ref().unwrap().mass.as_ref().unwrap();
        (s.bearings.is_some(), m.list.is_some(), m.text().is_some_and(|t| t.contains("Total mass: 0.9578 kg")))
    };
    assert_eq!(s.read_with(cx, |s, _| there(s)), (true, true, true));
    put(&bearings, statics::bearings::EXAMPLE, 5);
    put(&densities, crate::mass::BOXES_LIST, 5);
    lock(0);
    tick(cx);
    tick(cx);
    assert_eq!(s.read_with(cx, |s, _| there(s)), (false, false, false));
    let (text, good) = notice(&s, cx);
    assert!(!good && text.contains("mine.csv was not opened: ") && text.contains("densities.csv was not opened: "), "{text}");
    s.update(cx, |s, _| s.notice = None);
    tick(cx);
    assert!(s.read_with(cx, |s, _| s.notice.is_none()), "it is said over and over");
    lock(0o644);
    tick(cx);
    assert_eq!(s.read_with(cx, |s, _| there(s)), (true, true, true), "{:?}", notice(&s, cx));
    std::fs::remove_dir_all(&d).unwrap();
}

/// The two boxes with both lists of the person open.
fn with_lists<'a>(bearings: &Path, densities: &Path, cx: &'a mut TestAppContext) -> (Entity<Statics>, &'a mut VisualTestContext) {
    put(bearings, statics::bearings::EXAMPLE, 0);
    put(densities, crate::mass::BOXES_LIST, 0);
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.sample("boxes", cx));
    cx.run_until_parked();
    s.update(cx, |s, cx| {
        s.mass_densities(densities, cx);
        s.open_bearings(bearings, cx);
    });
    cx.run_until_parked();
    assert_eq!(lists_there(&s, cx), (true, true));
    (s, cx)
}

fn lists_there(s: &Entity<Statics>, cx: &mut VisualTestContext) -> (bool, bool) {
    s.read_with(cx, |s, _| (s.bearings.is_some(), s.part.as_ref().unwrap().mass.as_ref().unwrap().list.is_some()))
}

/// The word that a list was read again stood last while the list was closed a second time.
#[gpui::test]
fn only_the_newest_word_on_a_list_stays(cx: &mut TestAppContext) {
    let d = folder("lists-twice");
    let (bearings, densities) = (d.join("mine.csv"), d.join("densities.csv"));
    let (s, cx) = with_lists(&bearings, &densities, cx);
    let half = &statics::bearings::EXAMPLE[..statics::bearings::EXAMPLE.len() / 2];
    for (whole, later) in [(false, 5), (true, 10), (false, 15)] {
        put(&bearings, if whole { statics::bearings::EXAMPLE } else { half }, later);
        put(&densities, if whole { crate::mass::BOXES_LIST } else { "part,density\nB,2.7 g/cm3\n" }, later);
        tick(cx);
        tick(cx);
        assert_eq!(lists_there(&s, cx), (whole, whole), "{later}");
        let text = notice(&s, cx).0;
        let said = ["The bearing list is closed.", "The densities list is closed.", "The bearing list was read again.", "The densities list was read again"].map(|w| text.matches(w).count());
        assert_eq!(said, if whole { [0, 0, 1, 1] } else { [1, 1, 0, 0] }, "{later}: {text}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// A folder in the place of a list opens and cannot be read, as a file with a locked range on Windows.
#[cfg(unix)]
#[gpui::test]
fn a_list_that_opens_and_cannot_be_read_is_said_once_and_the_mass_is_copied(cx: &mut TestAppContext) {
    let d = folder("lists-folder");
    let (bearings, densities) = (d.join("mine.csv"), d.join("densities.csv"));
    let (s, cx) = with_lists(&bearings, &densities, cx);
    for f in [&bearings, &densities] {
        std::fs::remove_file(f).unwrap();
        std::fs::create_dir(f).unwrap();
    }
    tick(cx);
    tick(cx);
    assert_eq!(lists_there(&s, cx), (false, false));
    s.update(cx, |s, _| s.notice = None);
    tick(cx);
    assert!(s.read_with(cx, |s, _| s.notice.is_none()), "it is said over and over");
    s.update(cx, |s, cx| s.mass_copy(cx));
    assert!(cx.read_from_clipboard().and_then(|c| c.text()).is_some_and(|t| t.contains("Total mass: Not checked")), "{:?}", notice(&s, cx));
    for f in [&bearings, &densities] {
        std::fs::remove_dir(f).unwrap();
    }
    put(&bearings, statics::bearings::EXAMPLE, 5);
    put(&densities, crate::mass::BOXES_LIST, 5);
    tick(cx);
    tick(cx);
    assert_eq!(lists_there(&s, cx), (true, true), "{:?}", notice(&s, cx));
    std::fs::remove_dir_all(&d).unwrap();
}
