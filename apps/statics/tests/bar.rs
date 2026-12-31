//! That nothing in the bars lies on anything else, at every width that a window can have. And that a file of before still
//! finds its material.

use statics::bar::{Bar, HINTS, ICON, PAGES, Tool, bar, button, keys_fit, middle, pages_wide, width};

const LONG: &str = "Mounting bracket for the left rear motor, revision seven, b";

fn icon(goes: u8) -> Tool {
    Tool { wide: ICON, goes }
}

/// What stands at the right on each page, as the window gives it. The pages themselves are on the rail, so the window gives
/// their room back to the bar.
fn pages() -> Vec<(usize, Vec<Tool>)> {
    vec![
        (0, vec![Tool { wide: 150., goes: 2 }, button("Compare with older version…", 1), button("Check this part…", 2), button("Make drawing…", 1), button("Stress…", 1), icon(1)]),
        (1, vec![icon(2), icon(2), button("STEP", 1), button("STL", 1), button("Make drawing…", 1), button("Save", 0)]),
        (2, vec![]), (3, vec![]), (4, vec![]), (5, vec![]), (6, vec![]), (7, vec![]), (8, vec![]),
    ]
}

#[test]
fn nothing_is_ever_covered() {
    assert_eq!(LONG.chars().count(), 59);
    for wide in (960..=2600).step_by(10) {
        for (page, tools) in pages() {
            for name in ["", "Sketched bracket", LONG, &"W".repeat(60), "機械部品の取り付け金具"] {
                let b = bar(wide as f32 + pages_wide(), name, page, &tools);
                assert!(b.left >= 0., "{wide} {name} {page}: {b:?}");
                // A name is left to read, unless there is none.
                assert!(b.name >= width(name, 14.).min(80.) - 1., "{wide} {name} {page}: {b:?}");
            }
        }
    }
}

#[test]
fn the_name_gives_way_first_and_then_what_is_in_a_menu_too() {
    let (page, tools) = pages().remove(1);
    let at = |w: f32, name: &str| bar(w + pages_wide(), name, page, &tools);
    // With room for all, all is there, and the name is whole.
    let b = at(2000., "Sketched bracket");
    assert!((b.gone, b.short) == (0, false) && b.name > width("Sketched bracket", 14.), "{b:?}");
    // A long name makes nothing else go, as long as it can be shorter itself.
    for w in [1600., 1700., 1800.] {
        let (short, long) = (at(w, "Sketched bracket"), at(w, LONG));
        assert_eq!((short.gone, short.short), (long.gone, long.short), "{w}");
    }
    // At the usual size all of it is there. In the narrowest window export and drawing are in File, and undo stays.
    let b = at(1360., LONG);
    assert!(!b.short && b.gone == 0, "{b:?}");
    let b = at(960., LONG);
    assert!(!b.short && b.gone == 1, "{b:?}");
    // It gets wider, and nothing that was there goes.
    let mut last = Bar { name: 0., gone: 2, short: true, left: 0. };
    for w in 960..2400 {
        let b = at(w as f32, LONG);
        assert!(b.gone <= last.gone && b.short <= last.short, "{w}: {b:?} after {last:?}");
        last = b;
    }
}

#[test]
fn the_foot_of_a_sketch_fits() {
    let states = ["Fully constrained", "1 degree of freedom", "12 degrees of freedom", "Empty sketch", "Not solved"];
    for (id, what, keys) in HINTS {
        for state in states {
            // At 1360 all of it is there, and at 1040 at least what to do and the state.
            assert!(keys_fit(middle(1360.), what, keys, state), "{id}, {state}: {}", width(what, 13.) + width(keys, 12.) + width(state, 13.));
        }
        assert!(24. + width(what, 13.) + 12. + width("Fully constrained", 13.) <= middle(1040.) || ["size", "edges", "measure"].contains(&id), "{id}");
    }
    assert!(!keys_fit(middle(1040.), "Drag a point, or select geometry.", "L line, C circle, D dimension, Enter to finish", "Fully constrained"));
    assert_eq!(PAGES.len(), 9);
}

#[test]
fn a_part_of_before_still_has_its_material() {
    // Every name that was ever offered and still has values. The spelling became American.
    for (old, now) in [("Aluminium 6061-T6", "Aluminum 6061-T6"), ("Aluminium 7075-T6", "Aluminum 7075-T6"), ("Aluminium 5052-H32", "Aluminum 5052-H32"), ("Steel S235", "Steel S235"), ("Steel 4140, hardened", "Steel 4140, normalized"), ("Stainless steel 304", "Stainless steel 304")] {
        assert_eq!(statics::sums::material_called(old).map(|m| m.name), (old != "Steel 4140, hardened").then_some(now), "{old}");
        assert_eq!(statics::sums::material_called(now).map(|m| m.name), Some(now));
    }
    assert!(statics::sums::material_called("PETG, printed, in its layers").is_none());
}

/// The pages are tabs below the bar now. With their room given back, the bar never has to cut the pages short, so
/// nothing lies on anything from a window of 900 up, and a window of 1360 keeps every tool of the drawing page.
#[test]
fn without_the_pages_the_bar_has_their_room() {
    for wide in (900..=2600).step_by(10) {
        for (page, tools) in pages() {
            for name in ["", "Sketched bracket", LONG] {
                let b = bar(wide as f32 + pages_wide(), name, page, &tools);
                assert!(!b.short && b.left >= 0., "{wide} {name} {page}: {b:?}");
            }
        }
    }
    let draw = &pages()[1].1;
    assert_eq!(bar(1360. + pages_wide(), "Sketched bracket", 1, draw).gone, 0);
    assert!(pages_wide() > 0., "the pages took room before");
}
