//! The calculations that are kept as a page of text, as the window has them. Every example has to work, or a person meets a refusal first.

use statics::field::first_line;
use statics::margins::Say;
use statics::worksheets::{draw, drawing, html, of_text, work, Page, PAGES};

fn page(id: &str) -> &'static Page {
    PAGES.iter().find(|p| p.id == id).expect("a page")
}

#[test]
fn every_example_is_worked_out() {
    let mut bad = vec![];
    for p in PAGES {
        let a = work(p, p.example, None);
        if a.refused.is_some() || a.lines.is_empty() {
            bad.push(format!("{}: {:?}", p.id, a.refused));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn every_page_is_known_by_its_first_line_and_stands_with_its_group() {
    let mut groups: Vec<&str> = vec![];
    for (i, p) in PAGES.iter().enumerate() {
        assert_eq!(of_text(p.example, Some(i)), Some(i), "{}", p.id);
        assert!(first_line(p.example).is_some());
        if groups.last() != Some(&p.group) {
            assert!(!groups.contains(&p.group), "{} stands apart from its group", p.id);
            groups.push(p.group);
        }
        assert_eq!(PAGES.iter().filter(|o| o.id == p.id).count(), 1, "{}", p.id);
    }
    assert_eq!(of_text("a letter to nobody\n", None), None);
    assert_eq!(of_text("", None), None);
}

/// 6 F L / (b h^2) = 6 x 300 x 40 / (12 x 25) = 240 MPa, and F / (b h) = 300 / 60 = 5 MPa.
#[test]
fn a_worksheet_shows_its_numbers_and_its_checks() {
    let p = page("formula");
    let a = work(p, p.example, None);
    assert!(a.lines.iter().any(|l| l.1.contains("stress = 240") ) && a.lines.iter().any(|l| l.1.contains("shear = 5")), "{:?}", a.lines);
    assert_eq!(a.worst(), Say::Fail);
    assert_eq!(a.result(), "1 passed, 1 failed, 0 not checked");
    let one = p.example.replace("limit: shear <= 4 MPa", "limit: shear <= 6 MPa");
    assert_eq!(work(p, &one, None).worst(), Say::Pass);
    // Units that do not fit are no result.
    let wrong = work(p, &p.example.replace("force = 300 N", "force = 300 mm"), None);
    assert_ne!(wrong.worst(), Say::Pass);
}

#[test]
fn a_refusal_names_the_line_and_not_the_file_that_nobody_made() {
    let p = page("lug");
    let a = work(p, &p.example.replace("thickness = 6 mm", "thickness = 6"), None);
    let why = a.refused.as_ref().expect("refused");
    assert!(why.contains("line") && why.contains("unit") && !why.contains("page.txt"), "{why}");
    assert_eq!((a.worst(), a.result().as_str()), (Say::NotChecked, "Not checked"));
}

#[test]
fn a_flat_pattern_is_drawn() {
    let p = page("flat");
    let dxf = String::from_utf8(draw(p, p.example, None).expect("a drawing")).expect("text");
    assert!(dxf.contains("BEND_UP") || dxf.contains("BEND_DOWN"));
    assert!(drawing(page("lug")).is_none() && draw(page("lug"), page("lug").example, None).is_err());
}

#[test]
fn a_report_has_what_went_in_and_what_came_out() {
    let p = page("formula");
    let r = html(p, "bracket <1>", p.example, &work(p, p.example, None));
    assert!(r.contains("bracket &lt;1&gt;") && r.contains("1 passed, 1 failed, 0 not checked") && r.contains("force = 300 N") && r.contains("SHA-256"));
}
