//! A small bad file must give an answer, a sentence or a result, in a short time. It must never hang or end the program.
//! Each input here is a few megabytes at most. A reader that takes longer than the limit is a hang to a person.

use std::sync::mpsc;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(10);

/// Runs `f` on its own thread and fails when it has not finished in the limit.
fn answers<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(LIMIT) {
        Ok(_) => None,
        Err(mpsc::RecvTimeoutError::Timeout) => Some(format!("{what}: no answer in {LIMIT:?}, a hang")),
        Err(_) => Some(format!("{what}: the reader panicked after {:?}", start.elapsed())),
    }
}

/// Every case is tried, and all that failed are said together.
fn all(cases: Vec<Option<String>>) {
    let bad: Vec<String> = cases.into_iter().flatten().collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

const BRACKET: &str = include_str!("../../../crates/solid/tests/step/bracket.step");

#[test]
fn a_step_file_cut_anywhere_gets_an_answer() {
    let mut seen = vec![];
    let cuts: Vec<usize> = (0..BRACKET.len()).step_by(997).collect();
    seen.push(answers("truncated STEP", move || {
        for n in cuts {
            let mut at = n;
            while !BRACKET.is_char_boundary(at) {
                at -= 1;
            }
            let _ = quarter_solid::read("a.step", BRACKET[..at].as_bytes());
            let _ = statics::step::parse(&BRACKET[..at]);
        }
    }));
    all(seen);
}

#[test]
fn a_step_file_of_one_huge_line_or_deep_brackets_gets_an_answer() {
    let mut seen = vec![];
    seen.push(answers("STEP huge line", || {
        let one_line = format!("ISO-10303-21;DATA;{}ENDSEC;END-ISO-10303-21;", "#1=CARTESIAN_POINT('',(1.,2.,3.));".repeat(60_000));
        let _ = quarter_solid::read("a.step", one_line.as_bytes());
        let _ = statics::step::parse(&one_line);
    }));
    seen.push(answers("STEP deep brackets", || {
        let deep = format!("ISO-10303-21;DATA;#1=X({}{});ENDSEC;END-ISO-10303-21;", "(".repeat(200_000), ")".repeat(200_000));
        let _ = quarter_solid::read("a.step", deep.as_bytes());
        let _ = statics::step::parse(&deep);
    }));
    seen.push(answers("STEP open string and comment", || {
        let s = format!("ISO-10303-21;DATA;#1=X('{}", "ab''".repeat(500_000));
        let _ = quarter_solid::read("a.step", s.as_bytes());
        let _ = statics::step::parse(&s);
        let c = format!("ISO-10303-21;DATA;{}", "/*".repeat(500_000));
        let _ = quarter_solid::read("a.step", c.as_bytes());
        let _ = statics::step::parse(&c);
    }));
    seen.push(answers("STEP many references to each other", || {
        let mut s = String::from("ISO-10303-21;DATA;");
        for i in 1..30_000 {
            s += &format!("#{i}=X(#{},#{});", i + 1, i + 1);
        }
        s += "ENDSEC;END-ISO-10303-21;";
        let _ = quarter_solid::read("a.step", s.as_bytes());
        let _ = statics::step::parse(&s);
    }));
    all(seen);
}

#[test]
fn a_step_file_that_loops_or_asks_for_too_much_gets_an_answer() {
    let mut seen = vec![];
    let step = |body: String| format!("ISO-10303-21;HEADER;ENDSEC;DATA;{body}ENDSEC;END-ISO-10303-21;");
    let cases: Vec<(&str, String)> = vec![
        ("an entity that names itself", step("#1=ADVANCED_FACE('',(#1),#1,.T.);#2=FACE_BOUND('',#2,.T.);#3=EDGE_LOOP('',(#3));#4=MANIFOLD_SOLID_BREP('',#4);#5=CLOSED_SHELL('',(#5));".into())),
        ("a ring of entities", step((1..3000).map(|i| format!("#{i}=ADVANCED_FACE('',(#{n}),#{n},.T.);#{n}=FACE_BOUND('',#{i},.T.);", n = i + 3000)).collect())),
        ("a degree of a billion", step("#1=B_SPLINE_CURVE_WITH_KNOTS('',1000000000,(#2,#2),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,1.),.UNSPECIFIED.);#2=CARTESIAN_POINT('',(0.,0.,0.));".into())),
        ("a knot multiplicity of a billion", step("#1=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#2),.UNSPECIFIED.,.F.,.F.,(1000000000,1000000000),(0.,1.),.UNSPECIFIED.);#2=CARTESIAN_POINT('',(0.,0.,0.));".into())),
        ("a surface of a billion poles", step("#1=B_SPLINE_SURFACE_WITH_KNOTS('',3,3,((#2)),.UNSPECIFIED.,.F.,.F.,.F.,(4,4),(4,4),(0.,1.),(0.,1.),.UNSPECIFIED.);#2=CARTESIAN_POINT('',(0.,0.,0.));".into())),
        ("a radius of 1e308 and a nan", step("#1=CIRCLE('',#2,1.0E308);#2=AXIS2_PLACEMENT_3D('',#3,#4,#4);#3=CARTESIAN_POINT('',(1.E308,-1.E308,0.));#4=DIRECTION('',(0.,0.,0.));#5=CYLINDRICAL_SURFACE('',#2,1.0E308);#6=SPHERICAL_SURFACE('',#2,0.);".into())),
        ("a million points in one list", step(format!("#1=POLY_LOOP('',({}));#2=CARTESIAN_POINT('',(0.,0.,0.));", vec!["#2"; 1_000_000].join(",")))),
        ("a million faces of nothing", step((1..400_000).map(|i| format!("#{i}=ADVANCED_FACE('',(),$,.T.);")).collect())),
    ];
    for (what, text) in cases {
        seen.push(answers(what, move || {
            let _ = quarter_solid::read("a.step", text.as_bytes());
            let _ = statics::step::parse(&text);
        }));
    }
    all(seen);
}

#[test]
fn an_stl_that_lies_about_its_triangles_gets_an_answer() {
    let mut seen = vec![];
    seen.push(answers("binary STL lying count", || {
        for n in [0u32, 1, 5, 11_999_999, 12_000_000, 12_000_001, u32::MAX] {
            let mut b = vec![0u8; 84 + 50 * 3];
            b[80..84].copy_from_slice(&n.to_le_bytes());
            let _ = quarter_solid::read("a.stl", &b);
            b[..5].copy_from_slice(b"solid");
            let _ = quarter_solid::read("a.stl", &b);
        }
        let _ = quarter_solid::read("a.stl", &[0u8; 83]);
        let _ = quarter_solid::read("a.stl", b"solid");
    }));
    seen.push(answers("text STL one line", || {
        let one = format!("solid a {}endsolid a", "facet normal 0 0 1 outer loop vertex 1 2 3 ".repeat(200_000));
        let _ = quarter_solid::read("a.stl", one.as_bytes());
        let many = format!("solid a\n{}endsolid a\n", "vertex 1 2 3\n".repeat(400_000));
        let _ = quarter_solid::read("a.stl", many.as_bytes());
        let big = format!("solid a\nvertex {}\nendsolid", "1".repeat(3_000_000));
        let _ = quarter_solid::read("a.stl", big.as_bytes());
    }));
    seen.push(answers("OBJ and 3MF", || {
        let obj = format!("v 0 0 0\n{}", "f 1 1 1 1 1 1 1 1 1 1\n".repeat(200_000));
        let _ = quarter_solid::read("a.obj", obj.as_bytes());
        let one = format!("v 0 0 0 {}", "f 1 1 1 ".repeat(300_000));
        let _ = quarter_solid::read("a.obj", one.as_bytes());
        let tags = "<".repeat(2_000_000);
        let _ = quarter_solid::read("a.3mf", tags.as_bytes());
        let _ = quarter_solid::read("a.3mf", b"PK\x03\x04 not a zip at all");
    }));
    all(seen);
}

const HEAD: &str = "PART NUMBER,REV,DESCRIPTION,QTY\n";

#[test]
fn a_bom_with_a_giant_row_or_line_gets_an_answer() {
    let mut seen = vec![];
    for (what, text) in [
        ("one row of 200000 columns", format!("{HEAD}1,A,x,1{}\n2,A,y,1\n", ",z".repeat(200_000))),
        ("one cell of 5 MB", format!("{HEAD}1,A,{},1\n", "x".repeat(5_000_000))),
        ("a header of 200000 columns", format!("PART NUMBER{}\n1\n", ",h".repeat(200_000))),
        ("a quote never closed", format!("{HEAD}1,A,\"{}\n", "x,\n".repeat(500_000))),
        ("100000 rows", format!("{HEAD}{}", (0..100_000).map(|i| format!("P{i},A,d,1\n")).collect::<String>())),
        ("one part number 100000 times", format!("{HEAD}{}", "P1,A,d,1\n".repeat(100_000))),
        ("a quantity of a million digits", format!("{HEAD}1,A,d,{}\n", "9".repeat(1_000_000))),
        ("designators 1-100000", format!("REFERENCE,VALUE\n\"R1-R100000\",10k\n")),
        ("a value of a million digits", format!("REFERENCE,VALUE\nR1,{}k\n", "9".repeat(1_000_000))),
        ("100000 part numbers, each twice", format!("{HEAD}{}", (0..200_000).map(|i| format!("P{},A,d,1\n", i / 2)).collect::<String>())),
        ("100000 parts that are not fitted", format!("PART NUMBER,REV,DESCRIPTION,QTY,DNP\n{}", (0..100_000).map(|i| format!("P{i},A,d,1,yes\n")).collect::<String>())),
        ("only a BOM", "\u{feff}".into()),
    ] {
        let a = text.clone();
        seen.push(answers(what, move || {
            let o = statics::bom::Options::default();
            let _ = statics::bom::compare("a.csv", &a, "b.csv", &a, o);
            let _ = statics::bom::compare("a.csv", &a, "b.csv", HEAD, o);
            let sum = statics::bom::Options { sum_duplicates: true };
            let _ = statics::bom::compare("a.csv", &a, "b.csv", &a, sum);
        }));
    }
    all(seen);
}

#[test]
fn part_and_sheet_text_that_is_deep_or_huge_gets_an_answer() {
    let mut seen = vec![];
    seen.push(answers("part text deep", || {
        let _ = quarter_part::Doc::read(&format!("a = {}{}", "[".repeat(100_000), "]".repeat(100_000)));
        let _ = quarter_part::Doc::read(&format!("a = {}", "{a=".repeat(50_000)));
        let _ = quarter_part::Doc::read(&"[[step]]\n".repeat(200_000));
        let _ = quarter_part::Doc::read(&format!("name = \"{}\"", "x".repeat(5_000_000)));
    }));
    seen.push(answers("sheet text huge", || {
        let _ = statics::sheet::Sheet::read(&vec![b'a'; 5_000_000]);
        let _ = statics::sheet::Sheet::read("[[".repeat(1_000_000).as_bytes());
        let _ = statics::sheet::Sheet::read("calc = 1\n".repeat(300_000).as_bytes());
        let _ = statics::sheet::Sheet::read(&vec![0xff; 1_000_000]);
    }));
    all(seen);
}
