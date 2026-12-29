//! What a person who opens Statics for the first time meets: each test is one thing that stopped or misled them.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext, px, size};
use quarter_kit::drafts::{find, keep, unfiled};

use crate::state::{Here, Page, Statics, offered};

fn window(cx: &mut TestAppContext) -> (gpui::Entity<Statics>, &mut VisualTestContext) {
    cx.update(|cx| quarter_kit::settings::init("Statics", &[], cx));
    cx.add_window_view(|window, cx| Statics::new(None, window, cx))
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("statics-first-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
}

fn there(cx: &mut VisualTestContext, name: String) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(Box::leak(name.into_boxed_str()))
}

fn notice(s: &gpui::Entity<Statics>, cx: &mut VisualTestContext) -> (String, bool) {
    s.read_with(cx, |s, _| s.notice.clone().unwrap_or_default())
}

#[gpui::test]
fn first_an_empty_part_is_not_exported(cx: &mut TestAppContext) {
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.draw_new(cx));
    cx.run_until_parked();
    for kind in ["stl", "step"] {
        s.update(cx, |s, cx| s.draw_save(kind, cx));
        assert!(!cx.did_prompt_for_new_path(), "{kind}: a name is asked for, though there is nothing to export");
        let (text, good) = notice(&s, cx);
        assert!(!good && text.contains("no solid"), "{kind}: {text}");
    }
}

/// A plate with a cut whose diameter is a name that nobody gave.
const HALF: &str = "name = \"Plate\"\n\n[[step]]\nname = \"Plate\"\ndo = \"extrude\"\non = \"ground\"\nby = \"5 mm\"\nshape = [{ rect = [\"40 mm\", \"30 mm\"] }]\n\n[[step]]\nname = \"Hole\"\ndo = \"cut\"\non = \"Plate.top\"\nthrough = true\nshape = [{ circle = \"nowhere\" }]\n";

#[gpui::test]
fn first_an_export_with_a_failed_step_says_so(cx: &mut TestAppContext) {
    let d = folder("export");
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.draw_open(quarter_model::Doc::read(HALF).unwrap(), None, cx));
    cx.run_until_parked();
    assert_eq!(s.read_with(cx, |s, _| s.drawing.as_ref().unwrap().built.wrong.len()), 1, "the cut fails");
    for kind in ["stl", "step"] {
        let to = d.join(format!("plate.{kind}"));
        s.update(cx, |s, cx| s.draw_save(kind, cx));
        let at = to.clone();
        cx.simulate_new_path_selection(move |_| Some(at));
        cx.run_until_parked();
        assert!(!to.exists(), "{kind}: a file without the hole was written");
        let (text, good) = notice(&s, cx);
        assert!(!good && text.contains("Hole did not work") && text.contains("not be the whole part"), "{kind}: {text}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[gpui::test]
fn first_compare_on_an_example_says_why(cx: &mut TestAppContext) {
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.sample("bracket", cx));
    cx.run_until_parked();
    s.update_in(cx, |s, w, cx| s.command("file.compare", w, cx));
    cx.run_until_parked();
    let (text, _) = notice(&s, cx);
    assert!(text.contains("no file"), "Compare with older version on an example says nothing: {text:?}");
}

#[gpui::test]
fn first_the_view_commands_work_on_the_part_of_a_check(cx: &mut TestAppContext) {
    let d = folder("check-view");
    let step = d.join("bracket.step");
    std::fs::write(&step, statics::sample::BRACKET).unwrap();
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.check_part(&step, cx));
    redraw(cx);
    let view = s.read_with(cx, |s, cx| s.check.as_ref().unwrap().look().expect("the part is shown").read(cx).view.clone());
    for id in ["view.cut", "look.top", "view.fit"] {
        let seen = Rc::new(Cell::new(0));
        let count = seen.clone();
        let _watch = cx.update(|_, cx| cx.observe(&view, move |_, _| count.set(count.get() + 1)));
        s.update_in(cx, |s, w, cx| s.command(id, w, cx));
        cx.run_until_parked();
        assert!(seen.get() > 0, "{id} does nothing on the part of a check");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn first_a_menu_offers_only_what_does_something_here() {
    let none = Here { page: Page::Home, sheet: false, drawing: false, paper: false, view: false, file: false };
    for id in ["file.compare", "edit.undo", "edit.redo", "view.fit", "view.cut", "look.top"] {
        assert!(!offered(id, &none), "{id} on the start page");
    }
    for id in ["file.open", "file.new", "view.sums", "app.settings", "help.about"] {
        assert!(offered(id, &none), "{id} on the start page");
    }
    let example = Here { page: Page::Part, view: true, ..none };
    assert!(offered("view.fit", &example) && offered("look.top", &example));
    assert!(!offered("file.compare", &example) && !offered("edit.undo", &example), "an example has no file and no undo");
    assert!(offered("file.compare", &Here { file: true, ..example }));
    let sheet = Here { page: Page::Check, sheet: true, ..none };
    assert!(offered("edit.undo", &sheet) && offered("file.report", &sheet) && !offered("view.cut", &sheet));
    assert!(offered("view.cut", &Here { view: true, ..sheet }));
    let draw = Here { page: Page::Draw, drawing: true, view: true, ..none };
    assert!(offered("edit.redo", &draw) && offered("view.cut", &draw) && !offered("file.compare", &draw));
    // The drawing of a part has an undo and a Zoom to fit of its own, and nothing in 3D to cut or to turn.
    let paper = Here { page: Page::Paper, paper: true, ..none };
    assert!(offered("edit.undo", &paper) && offered("edit.redo", &paper) && offered("view.fit", &paper));
    assert!(!offered("view.cut", &paper) && !offered("look.top", &paper) && !offered("edit.undo", &Here { page: Page::Paper, ..none }));
}

#[gpui::test]
fn first_an_empty_file_is_said_to_be_empty(cx: &mut TestAppContext) {
    let d = folder("empty");
    let (s, cx) = window(cx);
    for name in ["empty.step", "empty.stl", "empty.obj", "empty.3mf", "empty.part"] {
        let f = d.join(name);
        std::fs::write(&f, "").unwrap();
        s.update(cx, |s, cx| s.open(f.clone(), cx));
        cx.run_until_parked();
        assert!(s.read_with(cx, |s, _| s.part.is_none() && s.drawing.is_none() && !s.recent.contains(&f)), "{name} was opened");
        let (text, good) = notice(&s, cx);
        assert!(!good && text.contains(name) && text.contains("is empty"), "{name}: {text:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[gpui::test]
fn first_a_search_that_finds_no_part_says_so(cx: &mut TestAppContext) {
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| s.open_stock(cx));
    let type_in = |s: &gpui::Entity<Statics>, cx: &mut VisualTestContext, text: &str| {
        s.update(cx, |s, cx| s.stock.as_ref().unwrap().find.update(cx, |i, cx| i.set(text, cx)));
        redraw(cx);
    };
    type_in(&s, cx, "M99 x 7");
    assert!(cx.debug_bounds("stock-none").is_some(), "nothing says that no part matches");
    type_in(&s, cx, "608");
    assert!(cx.debug_bounds("stock-none").is_none(), "608 is a part");
}

/// At the smallest window the numbers of a calculation were past the right edge of their page.
#[gpui::test]
fn first_the_results_are_whole_at_the_smallest_window(cx: &mut TestAppContext) {
    let (s, cx) = window(cx);
    cx.simulate_resize(size(px(960.), px(600.)));
    for n in 0..statics::sums::SUMS.len() {
        let id = statics::sums::SUMS[n].id;
        s.update(cx, |s, cx| {
            (s.page, s.sum, s.vn_on) = (Page::Sums, n, false);
            s.sum_boxes(cx);
            cx.notify();
        });
        redraw(cx);
        let page = cx.debug_bounds("sum-results").expect("the results are laid out");
        let mut i = 0;
        while let Some(v) = there(cx, format!("sum-value-{i}")) {
            assert!(v.right() <= page.right(), "{id}: value {i} {v:?} is cut off by the page {page:?}");
            i += 1;
        }
    }
    s.update(cx, |s, cx| s.sample_check(cx));
    redraw(cx);
    let results = cx.debug_bounds("check-results").expect("the results of the sheet are laid out");
    assert!(results.size.width >= px(300.), "the results of a sheet have {:?}", results.size.width);
}

#[gpui::test]
fn first_every_bearing_that_holds_can_be_reached(cx: &mut TestAppContext) {
    let d = folder("bearings");
    let f = d.join("mine.csv");
    let rows: String = (1..=8).map(|i| format!("B-{i},40 mm,60 kN,30 kN,10000,0.30,0.56,2.0,0.6,0.5,ball,,\n")).collect();
    std::fs::write(&f, format!("name,bore,C,C0,limiting speed,e,X,Y,X0,Y0,type,Fa/C0 from,Fa/C0 to\n{rows}end of the list\n")).unwrap();
    let (s, cx) = window(cx);
    cx.simulate_resize(size(px(1360.), px(4000.)));
    s.update(cx, |s, cx| s.sample_bearing(cx));
    cx.run_until_parked();
    s.update(cx, |s, cx| s.open_bearings(&f, cx));
    redraw(cx);
    assert!(cx.debug_bounds("bearing-row-5").is_some() && cx.debug_bounds("bearing-row-6").is_none(), "six are listed at first");
    let all = cx.debug_bounds("bearing-all").expect("no button shows the other two");
    cx.simulate_click(all.center(), gpui::Modifiers::none());
    redraw(cx);
    assert!(cx.debug_bounds("bearing-row-7").is_some(), "the eighth is not reached");
    let _ = std::fs::remove_dir_all(&d);
}

/// A new part was never saved and the app crashed. The next start is by a double-click on another part.
#[gpui::test]
fn first_a_start_with_a_file_keeps_the_new_part_of_last_time_and_says_so(cx: &mut TestAppContext) {
    let d = folder("waits");
    let (part, kept) = (d.join("plate.part"), d.join("kept"));
    std::fs::write(&part, HALF).unwrap();
    let new = HALF.replacen("\"Plate\"", "\"Never saved\"", 1);
    keep(&kept, &unfiled("part"), &new, "").unwrap();
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| {
        s.drafts.dir = Some(kept.clone());
        s.start_with(part.clone(), cx);
    });
    cx.run_until_parked();
    let (text, good) = notice(&s, cx);
    assert!(!good && text.contains("Start Statics without a file"), "nothing is said of the new part: {text:?}");
    s.update(cx, |s, cx| {
        assert_eq!(s.drawing.as_ref().unwrap().path.as_ref(), Some(&part));
        s.draw_change(cx, |d| d.doc.name = "Lid".into());
        s.draw_save("part", cx);
    });
    assert!(find(&kept, &unfiled("part"), "").is_some(), "the save of another part removed it");
    // The start after that is without a file.
    s.update(cx, |s, cx| {
        s.drafts = Default::default();
        s.drafts.dir = Some(kept.clone());
        s.restore_left(cx);
        assert!(s.drawing.as_ref().is_some_and(|d| d.dirty && d.path.is_none() && d.doc.name == "Never saved"));
        s.draw_to(&d.join("saved.part"), "part", cx);
        assert!(s.drafts.left().is_empty(), "it is saved now");
    });
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&d);
}

/// A sheet of a part was typed and never saved, so there is no file with its name that could be opened.
#[gpui::test]
fn first_a_sheet_that_was_never_saved_is_named_by_its_part(cx: &mut TestAppContext) {
    let d = folder("never");
    let (part, kept) = (d.join("arm.stl"), d.join("kept"));
    std::fs::write(&part, statics::sample::arm(125.)).unwrap();
    keep(&kept, &d.join("arm.stl.check"), statics::sample::SHEET, "").unwrap();
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| {
        (s.drafts.dir, s.notice) = (Some(kept), None);
        s.restore_left(cx);
    });
    let (text, _) = notice(&s, cx);
    assert!(text.contains("arm.stl.") && !text.contains("arm.stl.check") && text.contains("Check page"), "{text:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[gpui::test]
fn first_new_work_that_cannot_be_read_any_more_is_kept_as_text(cx: &mut TestAppContext) {
    let d = folder("unread");
    let kept = d.join("kept");
    keep(&kept, &unfiled("sheet"), "an hour of work", "").unwrap();
    let (s, cx) = window(cx);
    s.update(cx, |s, cx| {
        (s.drafts.dir, s.notice) = (Some(kept.clone()), None);
        s.restore_left(cx);
        s.drafts.put(vec![]);
    });
    let (text, good) = notice(&s, cx);
    assert!(!good && text.contains("the new sheet cannot be read"), "{text:?}");
    let texts: Vec<String> = std::fs::read_dir(kept.join("drafts")).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "txt")).map(|f| std::fs::read_to_string(f.path()).unwrap()).collect();
    assert_eq!(texts, ["an hour of work"]);
    let _ = std::fs::remove_dir_all(&d);
}

/// Kept work that cannot be read, and no room to put its text aside: nothing was said, and the page looked as if nothing was lost.
#[cfg(unix)]
#[gpui::test]
fn first_kept_work_with_no_room_for_its_text_is_said_to_be_so(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let d = folder("no-room");
    let (part, kept) = (d.join("plate.part"), d.join("kept"));
    std::fs::write(&part, HALF).unwrap();
    keep(&kept, &part, "an hour of work", "").unwrap();
    let rights = |m| std::fs::set_permissions(kept.join("drafts"), std::fs::Permissions::from_mode(m)).unwrap();
    let (s, cx) = window(cx);
    rights(0o500);
    s.update(cx, |s, cx| {
        s.drafts.dir = Some(kept.clone());
        s.draw_open(quarter_model::Doc::read(HALF).unwrap(), Some(part.clone()), cx);
    });
    rights(0o700);
    let (text, good) = notice(&s, cx);
    assert!(!good && text.contains("Its text is still kept") && text.contains("Make room on the disk, then open it again."), "{text:?}");
    // With room again, opening the part puts the text aside.
    s.update(cx, |s, cx| s.draw_open(quarter_model::Doc::read(HALF).unwrap(), Some(part.clone()), cx));
    let (text, _) = notice(&s, cx);
    assert!(text.contains("Its text is in ") && !text.contains("Make room"), "{text:?}");
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&d);
}

/// The Inspect page went on with the sizes and the mass of the file before.
#[gpui::test]
fn first_the_inspect_page_follows_a_part_that_was_exported_again(cx: &mut TestAppContext) {
    let d = folder("inspect");
    let step = d.join("two.step");
    std::fs::write(&step, crate::mass::boxes()).unwrap();
    let (s, cx) = window(cx);
    let mass = |s: &gpui::Entity<Statics>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().text()).expect("it is added up")
    };
    s.update(cx, |s, cx| s.open(step.clone(), cx));
    let before = mass(&s, cx);
    std::fs::write(&step, statics::sample::STANDS).unwrap();
    std::fs::File::options().write(true).open(&step).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
    s.update(cx, |s, cx| s.part_wake(cx));
    assert_ne!(mass(&s, cx), before, "the mass is that of the file before");
    let _ = std::fs::remove_dir_all(&d);
}

/// The file was written again while the window stayed in front, so nothing but the press on the page can tell.
#[gpui::test]
fn first_going_to_inspect_shows_the_part_as_it_is_now(cx: &mut TestAppContext) {
    let d = folder("go-inspect");
    let step = d.join("two.step");
    std::fs::write(&step, crate::mass::boxes()).unwrap();
    let (s, cx) = window(cx);
    let mass = |s: &gpui::Entity<Statics>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        s.read_with(cx, |s, _| s.part.as_ref().unwrap().mass.as_ref().unwrap().text()).expect("it is added up")
    };
    s.update(cx, |s, cx| s.open(step.clone(), cx));
    let before = mass(&s, cx);
    std::fs::write(&step, statics::sample::STANDS).unwrap();
    s.update_in(cx, |s, w, cx| {
        s.page = Page::Draw;
        s.command("view.parts", w, cx);
    });
    let other = mass(&s, cx);
    assert_ne!(other, before, "the mass is that of the file before");
    // An export of the Draw page over the same file, which is done only when the page is in front already.
    let plate = HALF.split("[[step]]\nname = \"Hole\"").next().unwrap();
    s.update(cx, |s, cx| {
        s.draw_open(quarter_model::Doc::read(plate).unwrap(), None, cx);
        s.draw_to(&step, "step", cx);
        s.go_to(Page::Part, cx);
    });
    let last = mass(&s, cx);
    let (text, good) = notice(&s, cx);
    assert!(good && text == "Saved two.step.", "{text}");
    assert_ne!(last, other, "the mass is that of the file before the export");
    let _ = std::fs::remove_dir_all(&d);
}
