//! Independent re-check of qa/close-statics. Each test tries to break one claim of the branch.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet};
use std::process::Command;

fn deep(n: usize) -> String {
    format!("{}{}", "(".repeat(n), ")".repeat(n))
}

/// A typed parameter chain: A(A(A(...))). Every level is a Typed param and a list.
fn typed(n: usize) -> String {
    format!("{}{}", "A(".repeat(n), ")".repeat(n))
}

fn run(cmd: &[&str], name: &str, texts: &[&str]) -> (Option<i32>, String, String) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("statics-rcs-{}-{name}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    let mut args: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    for (i, t) in texts.iter().enumerate() {
        let f = dir.join(format!("f{i}.step"));
        std::fs::write(&f, t).unwrap();
        args.push(f.to_string_lossy().into());
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(&args).output().expect("runs");
    let _ = std::fs::remove_dir_all(dir.as_path());
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

fn file(header: &str, data: &str) -> String {
    format!("ISO-10303-21;HEADER;{header}ENDSEC;DATA;{data}ENDSEC;END-ISO-10303-21;")
}

/// Every place a hostile list can stand, at 300 and at 200 000 deep: an exit code and a reason, never a signal.
#[test]
fn deep_brackets_everywhere_get_a_reason() {
    let mut bad = vec![];
    for n in [257usize, 300, 5_000, 200_000] {
        let d = deep(n);
        let t = typed(n);
        let cases: Vec<(&str, String)> = vec![
            ("product", file("", &format!("#1=PRODUCT({d});"))),
            ("product_typed", file("", &format!("#1=PRODUCT({t});"))),
            ("product_in_list", file("", &format!("#1=PRODUCT('a',('b',{d}));"))),
            ("complex", file("", &format!("#1=(A({d}));"))),
            ("complex_typed", file("", &format!("#1=(A({t}) B());"))),
            ("header_desc", file(&format!("FILE_DESCRIPTION({d});"), "")),
            ("header_name_typed", file(&format!("FILE_NAME({t});"), "")),
            ("header_other", file(&format!("MYTHING({d});"), "")),
            ("data_edition3", format!("ISO-10303-21;HEADER;ENDSEC;DATA({d});ENDSEC;END-ISO-10303-21;")),
            ("formation", file("", &format!("#1=PRODUCT_DEFINITION_FORMATION({d});"))),
            ("unknown_entity", file("", &format!("#1=ADVANCED_FACE({d});"))),
            ("anchor", format!("ISO-10303-21;HEADER;ENDSEC;ANCHOR;<a>=({d});ENDSEC;DATA;ENDSEC;END-ISO-10303-21;")),
            ("reference", format!("ISO-10303-21;HEADER;ENDSEC;REFERENCE;#1=<x>({d});ENDSEC;DATA;ENDSEC;END-ISO-10303-21;")),
        ];
        for (name, text) in &cases {
            for cmd in [vec!["step-info"], vec!["look"]] {
                let (code, out, err) = run(&cmd, name, &[text]);
                let said = format!("{out}{err}");
                if code.is_none() || said.contains("overflow") || (code == Some(0) && n > 256 && *name != "unknown_entity" && *name != "anchor" && *name != "reference") {
                    bad.push(format!("{name} n={n} {cmd:?}: exit {code:?}: {}", said.lines().next().unwrap_or("")));
                }
                if code.is_some() && code != Some(0) && said.trim().is_empty() {
                    bad.push(format!("{name} n={n} {cmd:?}: exit {code:?} with no reason"));
                }
            }
            let (code, out, err) = run(&["step"], name, &[text, text]);
            if code.is_none() || format!("{out}{err}").contains("overflow") {
                bad.push(format!("step compare {name} n={n}: exit {code:?}"));
            }
            let (code, _, _) = run(&["step"], name, &[text, &file("", "#1=PRODUCT('a','b','c',());")]);
            if code.is_none() {
                bad.push(format!("step compare (one deep) {name} n={n}: killed"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The limit is 256 and its edges hold in every place, and brackets inside strings and comments do not count.
#[test]
fn the_edge_of_256_and_brackets_in_strings() {
    for (name, mk) in [
        ("product", (|d: String| file("", &format!("#1=PRODUCT('a','b','c',{d});"))) as fn(String) -> String),
        ("header", |d| file(&format!("FILE_DESCRIPTION({d});"), "")),
    ] {
        // `PRODUCT(` is one list; a nested list of n levels inside makes n + 1.
        let (ok, _, e1) = run(&["step-info"], name, &[&mk(deep(254))]);
        assert_eq!(ok, Some(0), "{name} 254: {e1}");
        let (c, o, e) = run(&["step-info"], name, &[&mk(deep(300))]);
        assert!(c.is_some() && c != Some(0) && format!("{o}{e}").contains("nested more than 256"), "{name} 300: {c:?} {o}{e}");
    }
    let s = file("", &format!("#1=PRODUCT('{}', 'b', 'c', ());", "(".repeat(100_000)));
    let (c, o, e) = run(&["step-info"], "string", &[&s]);
    assert_eq!(c, Some(0), "{o}{e}");
    let s = file("", &format!("/* {} */ #1=PRODUCT('a','b','c',());", "(".repeat(100_000)));
    let (c, o, e) = run(&["step-info"], "comment", &[&s]);
    assert_eq!(c, Some(0), "{o}{e}");
}

// ---- column ----

fn column(ends: &str) -> Sheet {
    let mut c = Check::new("column");
    for (k, v) in [("ends", ends), ("l", "2 m"), ("f", "500 N"), ("section", "1"), ("d", "20 mm"), ("material", "3")] {
        c.given.insert(k, v.to_string());
    }
    c.limits.insert("buckle", "1".into());
    Sheet { made: Made::known(1), checks: vec![c], ..Sheet::default() }
}

#[test]
fn the_column_says_which_k_it_used() {
    for (ends, k) in [("2", "0.8"), ("3", "0.65")] {
        let s = column(ends);
        let j = s.judge(0);
        assert!(j.notes.said.iter().any(|w| w.contains(&format!("K = {k} is the design value"))), "{ends}: {:?}", j.notes.said);
        let r = s.report(&Now::None, None);
        let text = format!("{r:?}");
        assert!(text.contains(&format!("K = {k}")), "{ends}: the report does not name K = {k}");
    }
}

// ---- spring ----

fn spring(dm: &str, extra: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("spring");
    for (k, v) in [("d", "1"), ("dm", dm), ("n", "8"), ("g", "80"), ("f", "1"), ("su", "2000"), ("share", "0.45"), ("free", "400")].iter().chain(extra) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { checks: vec![c], ..Sheet::default() }
}

/// An index under 4: no limit of the spring can come out as held, in the sheet, in the window text and in the report.
#[test]
fn a_spring_index_under_4_is_never_a_pass_anywhere() {
    let mut bad = vec![];
    let limits = [("strength", "0.5"), ("solid", "0.001"), ("move", "100000")];
    for dm in ["3", "3.5", "3.999", "2", "1.01", "3.9999999"] {
        for extra in [vec![], vec![("by", "1"), ("x", "0.5")], vec![("coils", "1")], vec![("free", "")], vec![("su", ""), ("share", "")], vec![("share", "0.5")], vec![("f", "0.001")]] {
            let s = spring(dm, &extra, &limits);
            let j = s.judge(0);
            for v in &j.verdicts {
                if v.answer == Answer::Held {
                    bad.push(format!("dm {dm} {extra:?}: HELD {} (value {:?})", v.what, v.value));
                }
            }
            // "Window text": the notes the window prints for the calculation say why, and the result column says not valid.
            if extra.is_empty() {
                if !j.notes.stops.iter().any(|s| s.1.contains("Under 4")) {
                    bad.push(format!("dm {dm}: the window does not give the reason"));
                }
                for o in &j.outs {
                    if ["strength", "stiff", "stress", "energy", "move", "force"].contains(&o.id) && j.notes.shown(o) != "not valid" {
                        bad.push(format!("dm {dm}: the window shows {} as {}", o.id, j.notes.shown(o)));
                    }
                }
            }
            let r = s.report(&Now::None, None);
            let text = format!("{r:?}");
            if extra.is_empty() && !(text.contains("NotChecked") && text.contains("Under 4")) {
                bad.push(format!("dm {dm}: the report does not carry the reason"));
            }
            if extra.is_empty() && r.score().to_lowercase().contains("pass") && !r.score().to_lowercase().contains("not") {
                bad.push(format!("dm {dm}: score {:?}", r.score()));
            }
            // The numbers of a stopped result do not stand in the table of results.
            if extra.is_empty() && text.contains("Safety factor, shear in the wire") && text.contains("All results") {
                let table_has = r.parts.iter().any(|p| format!("{p:?}").contains("All results") && format!("{p:?}").contains("Spring rate"));
                if table_has {
                    bad.push(format!("dm {dm}: the table of all results still shows the spring rate"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The outputs that the sum leaves standing at index 3 (index, Wahl factor, solid length) are not limits of the sheet. A float
/// that is a hair under 4 is still under 4 only by more than 1e-9.
#[test]
fn the_index_edge_at_4() {
    // 4.0000000000000004 by float division must be an index of 4, and held.
    for (d, dm) in [("0.1", "0.4"), ("0.3", "1.2"), ("0.7", "2.8"), ("0.0254", "0.1016")] {
        let s = spring(dm, &[("d", d)], &[("move", "100000")]);
        let j = s.judge(0);
        assert!(j.notes.stops.is_empty(), "d {d} dm {dm}: {:?}", j.notes.stops);
    }
}
