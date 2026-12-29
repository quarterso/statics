//! The page of Statics says what was not checked, at the top, with the reasons.

use statics::sheet::{Check, Made, Now, Sheet};

#[test]
fn the_page_says_what_was_not_checked_and_which_readers_no_real_file_has_proven() {
    let mut c = Check::new("beam");
    [("how", "2"), ("section", "0"), ("b", "40"), ("h", "40"), ("l", "3000"), ("f", "1000"), ("weight", "0")].iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert("bend", "14".into());
    let s = Sheet { title: "Open".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() };
    let page = quarter_report::page::page(&s.report(&Now::None, None));
    let at = page.find("<h2>Not checked</h2>").expect("the section stands on the page");
    assert!(page[at..].contains("keyways"), "{page}");
}
