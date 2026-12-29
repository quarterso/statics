mod common;

use common::{step_file, StepPart};
use quarter_engine::ExitCode;
use statics::step::{compare, parse, GEOMETRY_NOT_CHECKED};

fn parts_rev_a() -> Vec<StepPart<'static>> {
    vec![
        StepPart { id: "GB-1000", name: "Gearbox housing", version: "C" },
        StepPart { id: "GB-1010", name: "Input shaft", version: "B" },
        StepPart { id: "GB-3000", name: "Gasket", version: "A" },
    ]
}

fn parts_rev_b() -> Vec<StepPart<'static>> {
    vec![
        StepPart { id: "GB-1000", name: "Gearbox housing", version: "C" },
        StepPart { id: "GB-1010", name: "Input shaft", version: "C" },
        StepPart { id: "GB-3100", name: "Breather plug", version: "A" },
    ]
}

#[test]
fn parses_header_counts_and_parts() {
    let t = step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 5);
    let f = parse(&t).unwrap();
    assert_eq!(f.header.description, vec!["Gearbox assembly", "CAD model"]);
    assert_eq!(f.header.implementation_level.as_deref(), Some("2;1"));
    assert_eq!(f.header.name.as_deref(), Some("gearbox.step"));
    assert_eq!(f.header.time_stamp.as_deref(), Some("2026-11-02T09:15:00"));
    assert_eq!(f.header.author, vec!["J. Example"]);
    assert_eq!(f.header.organization, vec!["Example Mechanical Ltd"]);
    assert_eq!(f.header.preprocessor_version.as_deref(), Some("ExampleKernel 4.2"));
    assert_eq!(f.header.originating_system.as_deref(), Some("ExampleCAD 12.1"));
    assert_eq!(f.header.authorization.as_deref(), Some(""));
    assert_eq!(f.protocol, Some("AP214"));
    assert_eq!(f.entity_counts["CARTESIAN_POINT"], 5);
    assert_eq!(f.entity_counts["PRODUCT"], 3);
    assert_eq!(f.entity_counts["(LENGTH_UNIT NAMED_UNIT SI_UNIT)"], 1);
    assert_eq!(f.total_entities, 2 + 3 * 3 + 5 + 1);
    assert_eq!(f.parts.len(), 3);
    assert_eq!(f.parts[1].id, "GB-1010");
    assert_eq!(f.parts[1].versions, vec!["B"]);
}

#[test]
fn two_revisions_report_what_changed() {
    let a = step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 40);
    let b = step_file("2026-12-01T16:40:00", "K. Sample", "ExampleCAD 12.2", &parts_rev_b(), 52);
    let r = compare("gearbox-a.step", &a, "gearbox-b.step", &b);
    assert!(r.error.is_none(), "{:?}", r.error);
    assert!(!r.identical_bytes);

    let fields: Vec<&str> = r.header.iter().map(|c| c.field.as_str()).collect();
    assert_eq!(fields, vec!["time_stamp", "author", "originating_system"]);
    assert_eq!(r.header[1].a, serde_json::json!(["J. Example"]));
    assert_eq!(r.header[1].b, serde_json::json!(["K. Sample"]));

    assert_eq!(r.entities.changed.len(), 1);
    assert_eq!(r.entities.changed[0].entity, "CARTESIAN_POINT");
    assert_eq!(r.entities.changed[0].delta, 12);
    assert_eq!(r.entities.total_b - r.entities.total_a, 12);

    assert_eq!(r.parts.added.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["GB-3100"]);
    assert_eq!(r.parts.removed.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["GB-3000"]);
    assert_eq!(r.parts.changed.len(), 1);
    assert_eq!(r.parts.changed[0].field, "versions");
    assert_eq!(r.parts.changed[0].b, serde_json::json!(["C"]));

    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.not_checked, vec![GEOMETRY_NOT_CHECKED]);
    assert_eq!(r.exit_code(), ExitCode::Different);
    assert!(r.verdict().starts_with("differs: 3 header field(s), 1 entity type count(s) (52 -> 64 instances)"), "{}", r.verdict());

    let t = r.to_text();
    assert!(t.contains("header originating_system: ExampleCAD 12.1 -> ExampleCAD 12.2"), "{t}");
    assert!(t.contains("count CARTESIAN_POINT: 40 -> 52 (+12)"), "{t}");
}

#[test]
fn identical_is_0_and_a_geometry_only_change_is_5() {
    let a = step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 10);
    let r = compare("a", &a, "b", &a);
    assert_eq!(r.exit_code(), ExitCode::Fine);

    // Move one point: same header, counts and parts, different bytes.
    let moved = a.replacen("(3.,6.5,", "(3.,6.75,", 1);
    assert_ne!(moved, a);
    let r = compare("a", &a, "b", &moved);
    assert!(!r.has_differences());
    assert_eq!(r.exit_code(), ExitCode::Unchecked);
    assert!(r.verdict().starts_with("not checked"));
}

#[test]
fn swapped_revisions_and_schema_changes_warn() {
    let newer = step_file("2026-12-01T16:40:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 3);
    let older = step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 3);
    let r = compare("a", &newer, "b", &older);
    assert!(r.warnings.iter().any(|w| w.contains("right way round")), "{:?}", r.warnings);

    let ap242 = older.replace(
        "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }",
        "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }",
    );
    let r = compare("a", &older, "b", &ap242);
    assert_eq!(r.protocol_b, Some("AP242"));
    assert!(r.header.iter().any(|c| c.field == "schema"));
    assert!(r.warnings.iter().any(|w| w.contains("AP214 -> AP242")), "{:?}", r.warnings);
}

#[test]
fn encoded_strings_comments_and_edition_3_sections() {
    let t = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('Halter \\X2\\00FC\\X0\\berarbeitet','2026-12-01T08:00:00',('Ana M\\X\\FCller'),(''),'','','');\n\
FILE_SCHEMA(('CONFIG_CONTROL_DESIGN'));\nENDSEC;\n\
ANCHOR;\n<bracket>=#1;\nENDSEC;\n\
DATA;\n/* a comment with ; and ' inside */\n#1=PRODUCT('BR-7','Bracket ''L''','',());\n\
#2=PRODUCT_DEFINITION_FORMATION('02','',#1);\n#3=DIRECTION('',(0.,0.,1.));\nENDSEC;\nEND-ISO-10303-21;\n";
    let f = parse(t).unwrap();
    assert_eq!(f.header.name.as_deref(), Some("Halter überarbeitet"));
    assert_eq!(f.header.author, vec!["Ana Müller"]);
    assert_eq!(f.protocol, Some("AP203"));
    assert_eq!(f.parts[0].name, "Bracket 'L'");
    assert_eq!(f.parts[0].versions, vec!["02"]);
    assert_eq!(f.total_entities, 3);
}

#[test]
fn broken_files_are_refused_with_a_line() {
    let good = step_file("2026-11-02T09:15:00", "J. Example", "ExampleCAD 12.1", &parts_rev_a(), 2);
    let r = compare("a", "solid cube\nendsolid\n", "b", &good);
    let e = r.error.as_ref().unwrap();
    assert_eq!(e.kind, "read_error");
    assert!(e.message.contains("not a STEP file"), "{}", e.message);
    assert_eq!(r.exit_code(), ExitCode::Error);

    let cut = &good[..good.find("#5=").unwrap() + 12];
    let r = compare("a", &good, "b", cut);
    assert!(r.error.as_ref().unwrap().message.starts_with("file b: line"), "{:?}", r.error);

    let unclosed = good.replacen("'Gasket'", "'Gasket", 1);
    let r = compare("a", &good, "b", &unclosed);
    assert!(r.error.is_some());
}
