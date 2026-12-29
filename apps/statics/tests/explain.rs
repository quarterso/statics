//! What changed between two versions of its files, as Statics tells Kernel and Hub through `--explain`.

use std::path::Path;

use quarter_explain::{Sort, Told};

fn told(name: &str, a: &str, b: &str) -> Told {
    quarter_explain::told_by(statics::explain::parts, Path::new(name), a.as_bytes(), b.as_bytes()).expect("the app knows this file")
}

#[allow(dead_code)]
fn has(t: &Told, sort: Sort, what: &str, before: &str, after: &str) -> bool {
    t.lines.iter().any(|l| l.sort == sort && l.what == what && l.before == before && l.after == after)
}

#[test]
fn statics_tells_a_parts_list_and_a_model() {
    let t = told("parts.csv", "Part Number,Revision,Qty,Material\nA-1,A,2,6061\nA-2,A,1,Steel\n", "Part Number,Revision,Qty,Material\nA-1,B,4,6061\nA-3,A,1,Steel\n");
    assert_eq!((t.by.as_str(), t.headline.as_str()), ("Statics", "2 changes to parts, 1 part added, 1 part removed"));
    let step = |name: &str, holes: usize| {
        let more: String = (0..holes).map(|i| format!("#{}=CYLINDRICAL_SURFACE('',$,2.5);\n", 20 + i)).collect();
        format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('b.step','2026-12-13',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n#1=PRODUCT('{name}','{name}','',());\n{more}ENDSEC;\nEND-ISO-10303-21;\n")
    };
    let t = told("bracket.step", &step("Bracket", 2), &step("Bracket", 4));
    assert_eq!((t.by.as_str(), t.refused.as_deref()), ("Statics", None));
    assert_eq!(t.headline, "The same parts, made of other shapes");
    assert!(has(&t, Sort::Look, "cylindrical surface", "2", "4"), "{:?}", t.lines);
    assert!(t.not_checked.iter().any(|n| n.contains("A hole that moved")), "a compare without a CAD engine says so");
}

#[test]
fn a_model_that_cannot_be_read_is_said_and_never_the_same() {
    let bracket = include_str!("../../../crates/solid/tests/step/bracket.step");
    let t = told("bracket.step", bracket, &bracket.replace("CYLINDRICAL_SURFACE('',#", "CYLINDRICAL_SURFACE(' ',#"));
    assert_eq!((t.headline.as_str(), t.lines.len()), ("The same shape. Only how it is written changed", 0));
    let t = told("model.step", "ISO-10303-21;", "not a model at all");
    assert!(t.refused.is_some());
}
