//! Indented BOMs, component values and parts not fitted (17 December).

use quarter_engine::ExitCode;
use statics::bom::{compare, designators, level_of, value_equal, value_of, Options, FITTED, NOT_FITTED};

fn keys(rows: &[serde_json::Value]) -> Vec<String> {
    rows.iter().map(|v| v["key"][0].as_str().unwrap().to_string()).collect()
}

/// A Level column: each quantity is multiplied by the ones above it, repeats under different parents are added up,
/// and the indented BOM matches the flat one with the same totals.
#[test]
fn an_indented_bom_is_compared_flattened_with_quantities_multiplied() {
    let indented = "Level,Part Number,Description,Qty\n\
0,TOP-1,Drone,1\n\
1,ARM-1,Arm assembly,4\n\
2,M3X8,Screw,3\n\
2,MOT-1,Motor,1\n\
1,FC-1,Flight controller,1\n\
2,M3X8,Screw,4\n";
    let flat = "Part Number,Description,Qty\nTOP-1,Drone,1\nARM-1,Arm assembly,4\nM3X8,Screw,16\nMOT-1,Motor,4\nFC-1,Flight controller,1\n";
    let r = compare("indented.csv", indented, "flat.csv", flat, Options::default());
    assert!(r.report.error.is_none(), "never refused: {:?}", r.report.error);
    assert!(r.report.changed.is_empty() && r.report.added.is_empty() && r.report.removed.is_empty(), "4 x 3 + 4 = 16 screws, 4 motors: {:?}", r.report);
    assert!(r.read_as.iter().any(|x| x.contains("indented BOM with 3 levels, read from the Level column")), "{:?}", r.read_as);
    // "How the files were read" names the file, with no folder in front, never "a" or "b".
    assert!(r.read_as.iter().any(|x| x.starts_with("indented.csv is an indented BOM")), "{:?}", r.read_as);
    let named = compare("C:\\work\\boms/bom-drone-indented.csv", indented, "flat.csv", flat, Options::default());
    assert!(named.read_as.iter().any(|x| x.starts_with("bom-drone-indented.csv is an indented BOM")), "{:?}", named.read_as);
    let none = compare("", indented, "flat.csv", flat, Options::default());
    assert!(none.read_as.iter().any(|x| x.starts_with("a is an indented BOM")), "a file with no name keeps its side: {:?}", none.read_as);

    // One more screw per arm is 4 more in all.
    let more = indented.replace("2,M3X8,Screw,3", "2,M3X8,Screw,4");
    let r = compare("before", indented, "after", &more, Options::default());
    assert_eq!(r.report.changed.len(), 1, "{:?}", r.report.changed);
    assert_eq!((r.report.changed[0]["a"].as_str(), r.report.changed[0]["b"].as_str()), (Some("16"), Some("20")));
}

/// SolidWorks writes the levels as item numbers, other exports as dots before the part number.
#[test]
fn levels_come_from_item_numbers_or_dots() {
    let items = "ITEM NO.,PART NUMBER,QTY.\n1,SUB-1,2\n1.1,P-1,3\n1.2,P-2,1\n2,P-1,1\n";
    let dots = "Part Number,Qty\nSUB-1,2\n.P-1,3\n.P-2,1\nP-1,1\n";
    let r = compare("items.csv", items, "dots.csv", dots, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(r.report.changed.is_empty() && r.report.added.is_empty() && r.report.removed.is_empty(), "P-1 is 2 x 3 + 1 = 7 in both: {:?}", r.report);
    assert!(r.read_as.iter().any(|x| x.contains("the item numbers")) && r.read_as.iter().any(|x| x.contains("the dots")), "{:?}", r.read_as);
    assert_eq!(level_of(Some("..3"), None), Some(3));
    assert_eq!(level_of(Some(".."), None), Some(2));
    assert_eq!(level_of(None, Some("1.2.1")), Some(3));
    assert_eq!(level_of(None, Some("12")), Some(1));
    assert_eq!(level_of(None, Some("A")), None);
}

/// An indented BOM is never refused, even when a repeat has another revision or a quantity that is no number.
#[test]
fn an_indented_bom_is_never_refused() {
    let odd = "Level,Part Number,Rev,Qty\n1,SUB-1,A,AR\n2,P-1,A,2\n1,SUB-2,A,1\n2,P-1,B,2\n";
    let r = compare("a", odd, "b", odd, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(r.read_as.iter().any(|x| x.contains("different revision")), "{:?}", r.read_as);
    assert!(r.read_as.iter().any(|x| x.contains("could not be multiplied")), "{:?}", r.read_as);
}

/// Values are read as values: SI prefixes, the letter in place of the point, units and ratings.
#[test]
fn component_values_are_read_as_values() {
    for (a, b) in [("100nF", "0.1uF"), ("100n", "0.1µF"), ("4k7", "4.7k"), ("4K7", "4700"), ("2R2", "2.2"), ("R47", "0.47Ω"), ("1M5", "1.5M"), ("10 kΩ", "10k"), ("100nF/50V", "100 nF"), ("10k 1%", "10000"), ("1meg", "1M"), ("4u7", "4.7uF"), ("22pF", "0.022nF")] {
        assert!(value_equal(a, b), "{a} = {b}");
    }
    for (a, b) in [("10k", "4k7"), ("1m", "1M"), ("100nF", "100nH"), ("BAT54", "BAT54C")] {
        assert!(!value_equal(a, b), "{a} != {b}");
    }
    assert!(value_equal("BAT54", "bat54"), "a part name is compared as text");
    assert_eq!(value_of("4k7"), Some((4700., String::new())));
    assert_eq!(value_of("BAT54"), None);

    let a = "Part Number,Value,Qty\nC-1,100nF,4\nR-1,4k7,2\nR-2,10k,1\n";
    let b = "Part Number,Value,Qty\nC-1,0.1uF,4\nR-1,4.7k,2\nR-2,4k7,1\n";
    let r = compare("a", a, "b", b, Options::default());
    assert_eq!(keys(&r.report.changed), vec!["R-2"], "only 10k to 4k7 is a change: {:?}", r.report.changed);
    assert_eq!(r.report.changed[0]["column"], "value");
}

/// A part that became fitted or not fitted is listed apart. A part not fitted on both sides is compared like any other,
/// and a new or gone part that is not fitted is added or removed, marked not fitted.
#[test]
fn parts_not_fitted_are_listed_only_when_they_changed() {
    let a = "Reference,Value,Footprint,DNP\nR1,10k,0603,\nR2,4k7,0603,\nC1,100nF,0402,\nC2,1uF,0402,DNP\nC4,1uF,0402,DNP\n";
    let b = "Reference,Value,Footprint,DNP\nR1,10k,0603,\nR2,4k7,0603,yes\nC1,0.1uF,0402,\nC3,10uF,0603,1\nC4,2uF,0402,DNP\n";
    let r = compare("a.csv", a, "b.csv", b, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert_eq!(r.report.key, vec!["designator"], "keyed by reference designator without a part number");
    assert_eq!(keys(&r.report.added), vec!["C3"]);
    assert_eq!(r.report.added[0]["row"]["not_fitted"], true);
    assert_eq!(keys(&r.report.removed), vec!["C2"]);
    assert_eq!(keys(&r.report.changed), vec!["C4"], "a part not fitted on both sides is still compared: {:?}", r.report.changed);
    let state = |k: &str| r.not_fitted.iter().find(|n| n.key == k).map(|n| (n.a, n.b));
    assert_eq!(state("R2"), Some((FITTED, NOT_FITTED)));
    assert_eq!(r.not_fitted.len(), 1, "only real changes: {:?}", r.not_fitted);
    assert_eq!(r.exit_code(), ExitCode::Different);
    assert!(r.verdict().contains("1 fitted changed"), "{}", r.verdict());
}

/// The usual ways of saying it: a Fitted column that says no, a value of DNP, a description that says not fitted.
#[test]
fn the_usual_not_fitted_marks_are_read() {
    let a = "Part Number,Value,Description,Fitted,Qty\nP-1,10k,Resistor,Yes,1\nP-2,10k,Resistor,No,1\nP-3,DNP,Resistor,,1\nP-4,1uF,Capacitor (not fitted),,1\nP-5,1uF,Capacitor,,1\n";
    let r = compare("a", a, "b", a, Options::default());
    assert!(r.not_fitted.is_empty(), "the same marks on both sides are no change: {:?}", r.not_fitted);
    assert_eq!(r.exit_code(), ExitCode::Fine, "the same parts not fitted on both sides is no change");
}

/// Grouped designators are one part each, in any order and with ranges.
#[test]
fn grouped_designators_are_one_each() {
    assert_eq!(designators("C1, C2 C5-C7"), vec!["C1", "C2", "C5", "C6", "C7"]);
    assert_eq!(designators("R10-R8"), vec!["R10-R8"]);
    let a = "Reference,Value,Qty\n\"C1,C2,C3\",100nF,3\n";
    let b = "Reference,Value,Qty\nC1-C3,0.1uF,3\n";
    let r = compare("a", a, "b", b, Options::default());
    assert!(r.report.error.is_none() && r.report.added.is_empty() && r.report.removed.is_empty() && r.report.changed.is_empty(), "{:?}", r.report);
}

/// The example pair for the picture: an indented BOM of the drone against a flat export of its next version.
#[test]
fn the_drone_example_reads_both_kinds() {
    let a = include_str!("files/bom-drone-indented.csv");
    let b = include_str!("files/bom-drone-flat.csv");
    let r = compare("bom-drone-indented.csv", a, "bom-drone-flat.csv", b, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    let changed: Vec<(String, String)> = r.report.changed.iter().map(|c| (c["key"][0].as_str().unwrap().into(), c["column"].as_str().unwrap().into())).collect();
    // 4 x 3 + 4 = 16 screws became 20; 10k became 22k. 100nF = 0.1uF and 4k7 = 4.7k are no change.
    assert_eq!(changed, vec![("HW-M3X8".into(), "quantity".into()), ("R-0402-10K".into(), "value".into())]);
    assert_eq!(keys(&r.report.added), vec!["BUZ-12"]);
    assert!(r.report.removed.is_empty(), "{:?}", r.report.removed);
    let fit: Vec<(&str, &str, &str)> = r.not_fitted.iter().map(|n| (n.key.as_str(), n.a, n.b)).collect();
    assert_eq!(fit, vec![("J-SWD", FITTED, NOT_FITTED), ("LED-0603", NOT_FITTED, FITTED)]);
}

/// A cut list with a depth of 10 and 20: that is a size, not a level. P2 stays at 3 pieces, and a depth that changed is not "same".
#[test]
fn a_depth_column_is_no_indent_level() {
    let a = "Part Number,Qty,Depth\nP1,2,10\nP2,3,20\n";
    let b = "Part Number,Qty,Depth\nP1,2,10\nP2,3,25\n";
    let r = compare("a.csv", a, "b.csv", b, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(!r.read_as.iter().any(|x| x.contains("indented")), "{:?}", r.read_as);
    assert!(r.not_checked.iter().any(|n| n.contains("Depth")), "{:?}", r.not_checked);
    assert_eq!(r.exit_code(), ExitCode::Unchecked);
    // The quantity of P2 is the 3 that is written, not 2 x 3.
    let c = compare("a.csv", a, "c.csv", "Part Number,Qty,Depth\nP1,2,10\nP2,4,20\n", Options::default());
    assert_eq!((c.report.changed[0]["a"].as_str(), c.report.changed[0]["b"].as_str()), (Some("3"), Some("4")), "{:?}", c.report.changed);
}

/// A column that is named like a fitted mark and holds something else is not read as one: it is named as not read.
#[test]
fn a_fit_or_mount_column_that_is_not_yes_or_no_is_named_as_not_read() {
    for (head, a, b) in [("Fit", "H7/g6", "H7/p6"), ("Mount", "SMD", "THT"), ("Place", "Top", "Bottom"), ("Install", "M6 insert", "M8 insert")] {
        let (a, b) = (format!("Part Number,Qty,{head}\nPIN-1,1,{a}\n"), format!("Part Number,Qty,{head}\nPIN-1,1,{b}\n"));
        let r = compare("a.csv", &a, "b.csv", &b, Options::default());
        assert!(r.not_checked.iter().any(|n| n.contains(head)), "{head}: {:?}", r.not_checked);
        assert_eq!(r.exit_code(), ExitCode::Unchecked, "{head}");
    }
    // Beside a "Fit" of tolerances, a "Mounted" of yes and no is still the fitted mark.
    let a = "Part Number,Qty,Fit,Mounted\nPIN-1,1,H7/g6,yes\n";
    let b = "Part Number,Qty,Fit,Mounted\nPIN-1,1,H7/g6,no\n";
    let r = compare("a.csv", a, "b.csv", b, Options::default());
    assert_eq!(r.not_fitted.len(), 1, "{:?}", r.not_fitted);
    assert!(r.not_checked.iter().any(|n| n.ends_with(": Fit")), "{:?}", r.not_checked);
}

/// With no quantity column each line is one piece: SCREW is used twice in the first list and once in the second.
#[test]
fn without_a_quantity_column_the_lines_of_a_part_are_counted() {
    let a = "Level,Part Number\n1,ASSY1\n2,SCREW\n1,ASSY2\n2,SCREW\n";
    let b = "Level,Part Number\n1,ASSY1\n2,SCREW\n1,ASSY2\n";
    let r = compare("a.csv", a, "b.csv", b, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert_eq!(keys(&r.report.changed), vec!["SCREW"], "{:?}", r.report);
    assert_eq!((r.report.changed[0]["column"].as_str(), r.report.changed[0]["a"].as_str(), r.report.changed[0]["b"].as_str()), (Some("quantity"), Some("2"), Some("1")));
    assert_eq!(r.exit_code(), ExitCode::Different);
    let same = compare("a.csv", a, "a.csv", a, Options::default());
    assert_eq!(same.exit_code(), ExitCode::Fine, "{:?} {:?}", same.report, same.not_checked);

    // The same for a flat list that is summed: nothing says that quantities were summed, as there are none.
    let a = "Part Number\nSCREW\nSCREW\nNUT\n";
    let b = "Part Number\nSCREW\nNUT\n";
    let r = compare("a.csv", a, "b.csv", b, Options { sum_duplicates: true });
    assert_eq!(keys(&r.report.changed), vec!["SCREW"], "{:?}", r.report);
    assert_eq!((r.report.changed[0]["a"].as_str(), r.report.changed[0]["b"].as_str()), (Some("2"), Some("1")));
    assert!(!r.warnings.iter().any(|w| w.message.contains("quantities were summed")), "{:?}", r.warnings);
}

/// One open cell in a Mounted column does not turn the other marks off. The column is named, as that cell says nothing.
#[test]
fn an_open_cell_leaves_the_fitted_marks_of_the_other_lines() {
    let a = "Part Number,Qty,Mounted\nR1,1,yes\nR2,1,TBD\n";
    let b = "Part Number,Qty,Mounted\nR1,1,no\nR2,1,-\n";
    let r = compare("a.csv", a, "b.csv", b, Options::default());
    assert_eq!(r.not_fitted.len(), 1, "{:?}", r.not_fitted);
    assert!(r.not_checked.iter().any(|n| n.contains("Mounted")), "{:?}", r.not_checked);
}

/// QA 23 December: P stands under two parents. A new revision, material, unit, value or quantity on its second place is a
/// change. Before, the first place alone was compared and the files were "same".
#[test]
fn a_change_under_the_second_parent_is_a_change() {
    let cells = |r: &statics::bom::BomReport| -> Vec<(String, String, String)> {
        r.report.changed.iter().map(|c| (c["column"].as_str().unwrap().into(), c["a"].as_str().unwrap().into(), c["b"].as_str().unwrap().into())).collect()
    };
    let list = |head: &str, one: &str, two: &str| format!("Level,Part Number,{head}\n1,A1,{one}\n2,P,{one}\n1,A2,{one}\n2,P,{two}\n");
    for (head, field, x, y) in [("Rev", "revision", "A", "B"), ("Material", "material", "S235", "S355"), ("Unit", "unit", "EA", "M"), ("Value", "value", "10k", "4k7")] {
        let (a, b) = (list(head, x, x), list(head, x, y));
        let r = compare("a", &a, "b", &b, Options::default());
        assert_eq!(cells(&r), vec![(field.to_string(), x.to_string(), format!("{x} | {y}"))], "{head}");
        assert_eq!(r.exit_code(), ExitCode::Different, "{head}");
        let r = compare("b", &b, "b", &b, Options::default());
        assert!(r.report.changed.is_empty(), "{head}: {:?}", r.report.changed);
        // The two places the other way round: what is where was not compared.
        let swapped = format!("Level,Part Number,{head}\n1,A1,{x}\n2,P,{y}\n1,A2,{x}\n2,P,{x}\n");
        let r = compare("b", &b, "c", &swapped, Options::default());
        assert!(r.report.changed.is_empty(), "{head}: {:?}", r.report.changed);
        assert!(r.not_checked.iter().any(|n| n.contains(&format!("P ({field})"))), "{head}: {:?}", r.not_checked);
    }

    // A quantity that is no number cannot be added: the quantities of both places are compared.
    let list = |two: &str| format!("Level,Part Number,Qty\n1,A1,1\n2,P,AR\n1,A2,1\n2,P,{two}\n");
    let r = compare("a", &list("2"), "b", &list("3"), Options::default());
    assert_eq!(cells(&r), vec![("quantity".to_string(), "2 + AR".to_string(), "3 + AR".to_string())]);
}

/// QA 23 December: P1 is at R1 and R2, and in b the one at R2 is marked DNP. By hand: 2 fitted before, 1 fitted and 1 not
/// fitted after. Before, the two were added and the files were "same".
#[test]
fn one_place_of_a_part_marked_not_fitted_is_a_change() {
    let sum = Options { sum_duplicates: true };
    let a = "Part Number,Reference,DNP\nP1,R1,\nP1,R2,\n";
    let b = "Part Number,Reference,DNP\nP1,R1,\nP1,R2,yes\n";
    let cells = |r: &statics::bom::BomReport| -> Vec<(String, String, String)> {
        r.report.changed.iter().map(|c| (c["column"].as_str().unwrap().into(), c["a"].as_str().unwrap().into(), c["b"].as_str().unwrap().into())).collect()
    };
    let r = compare("a", a, "b", b, sum);
    let cell = |x: &str, y: &str, z: &str| (x.to_string(), y.to_string(), z.to_string());
    assert_eq!(cells(&r), vec![cell("quantity", "2", "1"), cell("not_fitted", "0", "1 (R2)")]);
    assert_eq!(r.exit_code(), ExitCode::Different);
    assert!(r.read_as.iter().any(|x| x.contains("1 not fitted (R2)")), "{:?}", r.read_as);
    let r = compare("b", b, "b", b, sum);
    assert_eq!(r.exit_code(), ExitCode::Fine, "{:?} {:?}", r.report.changed, r.not_checked);
    // The mark moves from R2 to R1: the same numbers, at another place.
    let r = compare("b", b, "c", "Part Number,Reference,DNP\nP1,R1,yes\nP1,R2,\n", sum);
    assert_eq!(cells(&r), vec![cell("not_fitted", "1 (R2)", "1 (R1)")]);
}

/// QA 23 December: two references and a written quantity of 4 is no 1 each. By hand: a says 2 for two references, so 1 each; b
/// says 4, which is compared as written. Before, both were written over with 1 and the files were "same".
#[test]
fn a_grouped_quantity_that_is_not_the_number_of_references_is_kept() {
    let a = "Reference,Value,Qty\n\"R1, R2\",10k,2\n";
    let b = "Reference,Value,Qty\n\"R1, R2\",10k,4\n";
    let r = compare("a", a, "b", b, Options::default());
    let cells: Vec<(&str, &str, &str)> = r.report.changed.iter().map(|c| (c["key"][0].as_str().unwrap(), c["a"].as_str().unwrap(), c["b"].as_str().unwrap())).collect();
    assert_eq!(cells, vec![("R1", "1", "4"), ("R2", "1", "4")]);
    assert_eq!(r.exit_code(), ExitCode::Different);
    assert!(r.read_as.iter().any(|x| x.contains("does not match the 2 references")), "{:?}", r.read_as);
}

/// QA 23 December: one blank item number does not make a flat list indented. By hand: C is 4 pieces in both files, and only B
/// is gone. Before, C was read as 3 x 4 = 12 in the file with the blank.
#[test]
fn a_blank_item_number_is_no_level() {
    let a = "Item,Part Number,Qty\n1,A,2\n,B,3\n2,C,4\n";
    let b = "Item,Part Number,Qty\n1,A,2\n2,C,4\n";
    let r = compare("a", a, "b", b, Options::default());
    assert!(r.report.error.is_none() && r.report.changed.is_empty(), "{:?}", r.report);
    assert_eq!(keys(&r.report.removed), vec!["B"]);
    assert!(!r.read_as.iter().any(|x| x.contains("indented")), "{:?}", r.read_as);
}
