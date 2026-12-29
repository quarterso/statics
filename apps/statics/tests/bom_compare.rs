mod common;

use common::{BOM_REV_C, BOM_REV_D};
use quarter_engine::ExitCode;
use statics::bom::{compare, Options};

#[test]
fn rev_c_to_rev_d_finds_every_change() {
    let r = compare("rev-c.csv", BOM_REV_C, "rev-d.csv", BOM_REV_D, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert_eq!(r.report.key, vec!["part_number"]);

    let pns = |rows: &Vec<serde_json::Value>| -> Vec<String> {
        rows.iter().map(|v| v["key"][0].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(pns(&r.report.added), vec!["GB-3100"]);
    assert_eq!(pns(&r.report.removed), vec!["GB-3000"]);
    assert_eq!(r.report.added[0]["row"]["material"], "PA66");

    let changes: Vec<(String, String, String, String)> = r
        .report
        .changed
        .iter()
        .map(|c| {
            (
                c["key"][0].as_str().unwrap().into(),
                c["column"].as_str().unwrap().into(),
                c["a"].as_str().unwrap().into(),
                c["b"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        changes,
        vec![
            ("GB-1010".into(), "revision".into(), "B".into(), "C".into()),
            ("GB-2001".into(), "material".into(), "16MnCr5".into(), "18CrNiMo7-6".into()),
            ("HW-0412".into(), "quantity".into(), "12".into(), "14".into()),
        ],
        "1 -> 1.0 on GB-1000 is the same quantity"
    );

    assert_eq!(r.warnings.len(), 1);
    assert_eq!(r.warnings[0].kind, "material_changed_same_revision");
    assert_eq!(r.warnings[0].part_number.as_deref(), Some("GB-2001"));

    // ITEM NO. is the balloon number, not read; that is said, not hidden.
    assert_eq!(r.not_checked, vec!["columns Statics does not read: ITEM NO."]);
    assert_eq!(r.exit_code(), ExitCode::Different);
    assert_eq!(r.verdict(), "differs: 1 added, 1 removed, 3 changed; 1 warning(s); 1 not checked");

    // The JSON keeps the engine's field names, flat.
    let j = serde_json::to_value(&r).unwrap();
    for k in ["a", "b", "key", "added", "removed", "changed", "schema", "error", "warnings", "not_checked"] {
        assert!(j.get(k).is_some(), "missing {k}");
    }
}

#[test]
fn same_bom_in_another_layout_is_same() {
    // A Windchill-style export of rev C: other headers, other order, semicolons, decimal commas.
    let windchill = "Structure export\nNumber;Name;Version;Quantity;Unit;Material\n\
GB-1000;Gearbox housing;C;1,0;EA;AlSi10Mg\n\
GB-1010;Input shaft;B;1;EA;42CrMo4\n\
GB-1020;Output shaft;A;1;EA;42CrMo4\n\
GB-2001;Spur gear, 32T;A;2;EA;16MnCr5\n\
HW-0412;M6x20 socket head cap screw;-;12;EA;A2-70\n\
HW-0610;Deep groove ball bearing 6204;-;4;EA;52100\n\
GB-3000;Gasket;A;1;EA;NBR 70\n";
    let r = compare("rev-c.csv", BOM_REV_C, "windchill.csv", windchill, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(r.report.added.is_empty() && r.report.removed.is_empty() && r.report.changed.is_empty(), "{:?}", r.report);
    assert!(r.warnings.is_empty());
    // Same in what was read, but ITEM NO. was not read: 5, not 0.
    assert_eq!(r.exit_code(), ExitCode::Unchecked);

    let plain = "Part Number,Revision,Quantity,Material,Description,Unit\nGB-1000,C,1,AlSi10Mg,Gearbox housing,EA\n";
    let r = compare("x.csv", plain, "y.csv", plain, Options::default());
    assert_eq!(r.exit_code(), ExitCode::Fine);
    assert_eq!(r.verdict(), "same");
}

#[test]
fn a_column_on_one_side_only_is_a_schema_change() {
    let a = "PN,Rev,Qty\nP-1,A,2\n";
    let b = "PN,Rev,Qty,Material\nP-1,A,2,6061-T6\n";
    let r = compare("a", a, "b", b, Options::default());
    assert_eq!(r.report.schema.added_columns, vec![serde_json::json!("material")]);
    assert!(r.report.changed.is_empty());
    assert!(r.not_checked.iter().any(|n| n.starts_with("material")));
    assert_eq!(r.exit_code(), ExitCode::Different);
}

#[test]
fn duplicates_refuse_unless_summed() {
    let indented = "Level,Part Number,Rev,Qty,Material\n\
1,SUB-10,A,1,\n\
2,HW-0412,-,4,A2-70\n\
1,SUB-20,A,1,\n\
2,HW-0412,-,6,A2-70\n";
    // An indented BOM is never refused: its repeats are summed down the levels.
    let r = compare("a", indented, "b", indented, Options::default());
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(r.read_as.iter().any(|x| x.contains("indented BOM with 2 levels")), "{:?}", r.read_as);

    // A flat list that repeats a part is still refused without --sum-duplicates.
    let repeated = "Part Number,Rev,Qty\nHW-0412,-,4\nHW-0412,-,6\n";
    let e = compare("a", repeated, "b", repeated, Options::default()).report.error.expect("refused");
    assert_eq!(e.kind, "duplicate_key");
    assert!(e.message.contains("HW-0412") && e.message.contains("lines 2, 3"), "{}", e.message);

    let flat = "Part Number,Rev,Qty,Material\nSUB-10,A,1,\nSUB-20,A,1,\nHW-0412,-,10,A2-70\n";
    let r = compare("indented", indented, "flat", flat, Options { sum_duplicates: true });
    assert!(r.report.error.is_none(), "{:?}", r.report.error);
    assert!(r.report.changed.is_empty(), "4 + 6 is 10: {:?}", r.report.changed);
    assert!(r.read_as.iter().any(|x| x.contains("indented BOM")), "{:?}", r.read_as);

    let clash = "Part Number,Rev,Qty\nP-1,A,1\nP-1,B,1\n";
    let r = compare("a", clash, "b", clash, Options { sum_duplicates: true });
    assert!(r.report.error.as_ref().unwrap().message.contains("different revision"));
}

#[test]
fn refusals_and_odd_rows() {
    let r = compare("a", "Item,Qty\n1,2\n", "b", "Item,Qty\n1,2\n", Options::default());
    assert_eq!(r.report.error.as_ref().unwrap().kind, "no_key");

    let r = compare("a", "PN,Qty\nP-1,\"2\n", "b", "PN,Qty\nP-1,2\n", Options::default());
    assert_eq!(r.report.error.as_ref().unwrap().kind, "read_error");

    let a = "PN,Rev,Qty\nP-1,B,1\n,,\n,A,3\n";
    let b = "PN,Rev,Qty\nP-1,A,1\n";
    let r = compare("a", a, "b", b, Options::default());
    assert!(r.not_checked.iter().any(|n| n.contains("no part number (lines 4)")), "{:?}", r.not_checked);
    assert!(r.warnings.iter().any(|w| w.kind == "revision_went_back"));
}

/// A column with data and no header, or data past the last header, is read by nobody. Two files that differ only there
/// are not "same": the column is named in not_checked, and the exit is 5.
#[test]
fn data_in_a_column_without_a_header_is_not_checked() {
    let r = compare("a", "PN,Rev,Qty,\nP-1,A,2,S235\n", "b", "PN,Rev,Qty,\nP-1,A,2,6061-T6\n", Options::default());
    assert!(r.report.error.is_none() && r.report.changed.is_empty(), "{:?}", r.report);
    assert!(r.not_checked.iter().any(|n| n.contains("column 4 (no header)")), "{:?}", r.not_checked);
    assert_eq!(r.exit_code(), ExitCode::Unchecked);

    let r = compare("a", "PN,Rev,Qty\nP-1,A,2,S235\n", "b", "PN,Rev,Qty\nP-1,A,2,6061-T6\n", Options::default());
    assert!(r.not_checked.iter().any(|n| n.contains("column 4 (no header)")), "{:?}", r.not_checked);
    assert_eq!(r.exit_code(), ExitCode::Unchecked);

    // An empty column at the end, as spreadsheets write it, holds nothing to read.
    let plain = "PN,Rev,Qty,\nP-1,A,2,\n";
    let r = compare("a", plain, "b", plain, Options::default());
    assert_eq!(r.exit_code(), ExitCode::Fine, "{:?}", r.not_checked);
}

/// A row with more fields than the header (an unquoted comma in a description) has moved columns: it is named (audit M10).
#[test]
fn a_row_wider_than_its_header_is_named() {
    let a = "PN,Description,Qty\nP-1,Bolt M6,2\n";
    let b = "PN,Description,Qty\nP-1,Bolt, M6,3\n";
    let r = compare("a", a, "b", b, Options::default());
    assert!(r.not_checked.iter().any(|n| n.contains("more fields than the header (lines 2)")), "{:?}", r.not_checked);
    assert_ne!(r.exit_code(), ExitCode::Fine);
}

#[test]
fn text_output_lists_findings() {
    let r = compare("rev-c.csv", BOM_REV_C, "rev-d.csv", BOM_REV_D, Options::default());
    let t = r.to_text();
    assert!(t.contains("+ GB-3100"));
    assert!(t.contains("- GB-3000"));
    assert!(t.contains("~ HW-0412  quantity: 12 -> 14"));
    assert!(t.contains("! GB-2001: material changed"));
}

#[test]
fn half_a_kilogram_is_not_five_hundred() {
    // A number of thousands never begins with a lone 0, so the comma in "0,500" can only be a decimal one:
    // 0,500 kg = 0.5 kg, a thousandth of 500 kg.
    let list = |qty: &str| format!("Part Number;Description;Qty\nGL-1;Glue;{qty}\n");
    let differs = |a: &str, b: &str| {
        let r = compare("a.csv", &list(a), "b.csv", &list(b), Options::default());
        assert!(r.report.error.is_none(), "{:?}", r.report.error);
        r.report.changed.len()
    };
    assert_eq!(differs("0,500 kg", "500 kg"), 1, "0.5 kg and 500 kg were said to be the same");
    assert_eq!(differs("0,500 kg", "0.5 kg"), 0);
    assert_eq!(differs("-0,250", "-0.25"), 0);
    // What was read before is read as before.
    // In a file split by semicolons the comma is a decimal one: "1,000" is one, not a thousand (audit L4).
    assert_eq!(differs("1,000", "1000"), 1);
    assert_eq!(differs("1,500", "1500"), 1, "1.5 and 1500 were said to be the same");
    assert_eq!(differs("1,000", "1"), 0);
    assert_eq!(differs("2,5", "2.5"), 0);
    // Twice half a kilogram is one kilogram, not a tonne.
    let twice = "Part Number;Description;Qty\nGL-1;Glue;0,500 kg\nGL-1;Glue;0,500 kg\n";
    let r = compare("a.csv", twice, "b.csv", &list("1 kg"), Options { sum_duplicates: true });
    assert!(r.report.error.is_none() && r.report.changed.is_empty(), "{:?}", r.report.changed);
}

/// QA 23 December: the lines of one part are summed, and what the second line says is compared too. By hand: a has P1 at R1 and
/// R2, b at R1 and R9, so R2 became R9. The part numbers of the maker are X and Y in a, X twice in b.
#[test]
fn what_a_repeated_line_says_is_compared_too() {
    let sum = Options { sum_duplicates: true };
    let cells = |r: &statics::bom::BomReport| -> Vec<(String, String, String)> {
        r.report.changed.iter().map(|c| (c["column"].as_str().unwrap().into(), c["a"].as_str().unwrap().into(), c["b"].as_str().unwrap().into())).collect()
    };
    let one = |x: &str, y: &str, z: &str| vec![(x.to_string(), y.to_string(), z.to_string())];

    let r = compare("a", "Part Number,Reference\nP1,R1\nP1,R2\n", "b", "Part Number,Reference\nP1,R1\nP1,R9\n", sum);
    assert_eq!(cells(&r), one("designator", "R1, R2", "R1, R9"));
    assert_eq!(r.exit_code(), ExitCode::Different);

    for (head, field) in [("MPN", "mpn"), ("Footprint", "footprint"), ("Description", "description"), ("Manufacturer", "manufacturer")] {
        let a = format!("Part Number,Qty,{head}\nP1,1,X\nP1,1,Y\n");
        let r = compare("a", &a, "b", &format!("Part Number,Qty,{head}\nP1,1,X\nP1,1,X\n"), sum);
        assert_eq!(cells(&r), one(field, "X | Y", "X"), "{head}");
        let r = compare("a", &a, "b", &a, sum);
        assert_eq!(r.exit_code(), ExitCode::Fine, "{head}: {:?}", r.not_checked);
        // The same two values on the other lines: what is where was not compared.
        let r = compare("a", &a, "b", &format!("Part Number,Qty,{head}\nP1,1,Y\nP1,1,X\n"), sum);
        assert!(r.report.changed.is_empty(), "{head}: {:?}", r.report.changed);
        assert_eq!(r.exit_code(), ExitCode::Unchecked, "{head}");
    }
}

/// QA 23 December: in a tab file "1,500" is 1500 in a US export and 1.5 in a German one. It is neither here.
#[test]
fn a_comma_before_three_digits_in_a_tab_file_is_not_checked() {
    let list = |qty: &str| format!("Part Number\tQty\nGL-1\t{qty}\n");
    for (a, b) in [("1,500", "1.5"), ("1,000", "1"), ("1,500", "1500")] {
        let r = compare("a.tsv", &list(a), "b.tsv", &list(b), Options::default());
        assert!(r.report.error.is_none() && r.report.changed.is_empty(), "{a} {b}: {:?}", r.report);
        assert_eq!(r.exit_code(), ExitCode::Unchecked, "{a} {b}");
        assert!(r.not_checked.iter().any(|n| n.contains(&format!("GL-1 ({a} and {b})"))), "{a} {b}: {:?}", r.not_checked);
    }
    // The same text on both sides is the same, and 2,5 can only be a decimal one.
    for (a, b) in [("1,500", "1,500"), ("2,5", "2.5"), ("0,500", "0.5")] {
        let r = compare("a.tsv", &list(a), "b.tsv", &list(b), Options::default());
        assert_eq!(r.exit_code(), ExitCode::Fine, "{a} {b}: {:?} {:?}", r.report.changed, r.not_checked);
    }
}

/// QA 23 December: 1,500 in a file split by semicolons is one and a half. In a file split by commas, "1,500" is 1500.
#[test]
fn a_converted_bom_keeps_what_a_decimal_comma_means() {
    let t = common::TempDir::new("convert-comma");
    let like = t.write("like.csv", "Part Number,Qty,Description\n");
    let convert = |name: &str, source: &str| {
        let src = t.write(&format!("{name}.csv"), source);
        let out = t.0.join(format!("{name}-out.csv"));
        let args: Vec<String> = [src.to_str().unwrap(), "--like", like.to_str().unwrap(), "--to", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let (said, err, code) = statics::convert::cli(&args);
        (said, code, std::fs::read_to_string(&out).unwrap_or(err))
    };
    let (said, code, out) = convert("semi", "Part Number;Qty;Description\nP1;1,500;Wire\nP2;2,5;Tube\n");
    assert_eq!(code, 0, "{said}{out}");
    assert!(out.contains("P1,1.500,Wire") && out.contains("P2,\"2,5\",Tube"), "{out}");
    let r = compare("a", &out, "b", "Part Number,Qty,Description\nP1,1.5,Wire\nP2,2.5,Tube\n", Options::default());
    assert!(r.report.changed.is_empty(), "{:?}", r.report.changed);
    // With tabs nobody can say what 1,500 is, and outside the quantity it is not rewritten.
    for (name, source) in [("tab", "Part Number\tQty\tDescription\nP1\t1,500\tWire\n"), ("text", "Part Number;Qty;Description\nP1;1;1,500 mm\n")] {
        let (said, code, out) = convert(name, source);
        assert_eq!(code, 5, "{name}: {said}{out}");
        assert!(said.contains("can read differently"), "{name}: {said}");
    }
}

/// Excel's "Unicode Text" is UTF-16 with its mark, in tabs and with CRLF. Such a good BOM was refused.
#[test]
fn a_bom_saved_as_utf_16_is_read() {
    let t = common::TempDir::new("utf16");
    let text = "Part Number\tQty\r\nA1\t2\r\nB2\t3\r\n";
    let le: Vec<u8> = [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let be: Vec<u8> = [0xfe, 0xff].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect();
    std::fs::write(t.0.join("le.txt"), &le).unwrap();
    std::fs::write(t.0.join("be.txt"), be).unwrap();
    let (code, out, err) = common::st(&t, &["bom", "le.txt", "be.txt"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("duplicate_key"), "{out}");
    // A file that ends inside a character may be cut off, so it is not compared.
    std::fs::write(t.0.join("cut.txt"), &le[..le.len() - 1]).unwrap();
    let (code, _, err) = common::st(&t, &["bom", "le.txt", "cut.txt"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("may be cut off"), "{err}");
}


/// QA 23 December: a Windows-1252 file is read with every Ø and ° as the same mark, so two such cells are not shown the same.
#[test]
fn a_file_that_is_not_utf_8_is_not_passed() {
    let text = String::from_utf8_lossy(b"Part Number,Description,Qty\nP1,\xd8 8,1\n").into_owned();
    let r = compare("a", &text, "b", &text, Options::default());
    assert!(r.report.changed.is_empty(), "{:?}", r.report.changed);
    assert_eq!(r.exit_code(), ExitCode::Unchecked);
    assert!(r.not_checked.iter().any(|n| n.contains("not UTF-8")), "{:?}", r.not_checked);
}
