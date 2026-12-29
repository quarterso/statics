//! Job 71, the choice from a list of bearings that the person gives as a file: `statics bearing --list FILE`. Radial 3500 N,
//! axial 1000 N, 800 rpm, 20 000 h, static factor 2. The sample list is made up, and every number below is worked by hand.
//!
//! Fa/Fr = 1000/3500 = 0.2857. L10h = (C/P)^a · 10^6 / (800·60) = (C/P)^a / 0.048 hours. P0 = max(Fr, X0·Fr + Y0·Fa).
//!  1  e 0.30: 0.2857 is not over it, P = Fr = 3500. (60000/3500)³ = 1 728 000 / 343 = 5037.90 → 104 956 h. C0/P0 = 30000/3500 = 8.571.
//!  2  e 0.19: over it, P = 0.56·3500 + 2.3·1000 = 4260. (60000/4260)³ = 2794.0 → 58 208 h. C0/P0 = 8.571.
//!  3  P = 3500, C 30 kN: (60/7)³ = 629.74 → 13 120 h, under 20 000. Does not hold. C0/P0 = 12000/3500 = 3.43.
//!  4  limiting speed 500 rpm, under 800. Does not hold. Its life is 104 955 h.
//!  5  C0 6 kN: 6000/3500 = 1.714, under 2. Does not hold.
//!  6  Fa/C0 = 1000/30000 = 0.0333, and the row holds for 0.05 to 0.2: not checked.
//!  7  Y is blank: not checked.
//!  8  P = 3500, C 70 kN: 20³ = 8000 → 166 667 h. C0/P0 = 35000/3500 = 10. Holds, bore 50.
//!  9  C 6 kN: P = 3500 is over C/2 = 3000, the life of ISO 281 is not valid: not checked. C0/P0 = 8000/3500 = 2.29 is fine.
//! 10  a roller: a = 10/3, 0.2857 is under e 0.4, P = 3500. (40000/3500)^(10/3) = e^(10/3·ln 11.4286) = e^8.1204 = 3362.3 →
//!     70 048 h. P0 = max(3500, 1·3500 + 0.5·1000) = 4000, C0/P0 = 10. Holds. With a = 3 it would be 31 098 h.

use std::process::Command;

mod common;
use common::TempDir;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bearing-list.csv");
const NEED: [&str; 10] = ["--radial", "3500", "--axial", "1000", "--speed", "800", "--life", "20000", "--static", "2"];
const HEAD: &str = "name,bore,C,C0,limiting speed,e,X,Y,X0,Y0,type,Fa/C0 from,Fa/C0 to\n";

fn go(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("bearing").args(args).output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

fn with(file: &str, need: &[&str], more: &[&str]) -> (Option<i32>, String, String) {
    go(&[need, &["--list", file], more].concat())
}

/// A list in a fresh file, with its header and its end line.
fn list(d: &TempDir, rows: &[&str]) -> String {
    d.write("list.csv", &format!("{HEAD}{}\nend of the list\n", rows.join("\n"))).to_str().unwrap().to_string()
}

fn json(file: &str, need: &[&str]) -> serde_json::Value {
    let (_, text, side) = with(file, need, &["--json"]);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}{side}"))
}

fn row(j: &serde_json::Value, name: &str) -> serde_json::Value {
    j["bearings"].as_array().unwrap().iter().find(|b| b["bearing"] == name).unwrap_or_else(|| panic!("no {name} in {j}")).clone()
}

#[track_caller]
fn near(ours: f64, want: f64, part: f64) {
    assert!((ours - want).abs() <= want.abs() * part, "{ours} and not {want}");
}

fn text_of(v: &serde_json::Value, k: &str) -> String {
    v[k].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect::<Vec<_>>().join(" | ")
}

#[test]
fn each_bearing_of_the_sample_list_is_judged_by_its_own_numbers() {
    let (code, text, side) = with(SAMPLE, &NEED, &[]);
    assert_eq!(code, Some(5), "{text}{side}");
    assert!(text.starts_with("4 of 10 bearings in ") && text.lines().next().unwrap().ends_with("hold, 3 could not be judged."), "{text}");
    let j = json(SAMPLE, &NEED);
    assert_eq!(j["exit"], 5);
    let answers: Vec<(String, String)> = j["bearings"].as_array().unwrap().iter().map(|b| (b["bearing"].as_str().unwrap().to_string(), b["answer"].as_str().unwrap().to_string())).collect();
    let said = |n: &str| answers.iter().find(|a| a.0 == n).unwrap().1.clone();
    for n in ["MADE-UP-1", "MADE-UP-2", "MADE-UP-8", "MADE-UP-10"] { assert_eq!(said(n), "holds", "{n}") }
    for n in ["MADE-UP-3", "MADE-UP-4", "MADE-UP-5"] { assert_eq!(said(n), "does not hold", "{n}") }
    for n in ["MADE-UP-6", "MADE-UP-7", "MADE-UP-9"] { assert_eq!(said(n), "not checked", "{n}") }
    let (b1, b2) = (row(&j, "MADE-UP-1"), row(&j, "MADE-UP-2"));
    near(b1["fa_over_fr"].as_f64().unwrap(), 1000. / 3500., 1e-12);
    near(b1["p_n"].as_f64().unwrap(), 3500., 1e-12);
    near(b1["life_h"].as_f64().unwrap(), 104_956.268, 1e-6);
    near(b1["static"].as_f64().unwrap(), 30_000. / 3500., 1e-12);
    // Over its e, the same bearing takes X and Y: the line that the ratio decides.
    near(b2["p_n"].as_f64().unwrap(), 4260., 1e-12);
    near(b2["life_h"].as_f64().unwrap(), 58_208.14, 1e-6);
    near(row(&j, "MADE-UP-3")["life_h"].as_f64().unwrap(), 13_119.5, 1e-4);
    assert!(text_of(&row(&j, "MADE-UP-3"), "why").contains("its life is 13"), "{}", row(&j, "MADE-UP-3"));
    assert!(text_of(&row(&j, "MADE-UP-4"), "why").contains("limiting speed is 500 rpm"));
    near(row(&j, "MADE-UP-5")["static"].as_f64().unwrap(), 6000. / 3500., 1e-12);
    assert!(text_of(&row(&j, "MADE-UP-5"), "why").contains("static safety factor is 1.714"), "{}", row(&j, "MADE-UP-5"));
    assert!(text_of(&row(&j, "MADE-UP-6"), "not_checked").contains("Fa/C0 is 0.03333 here, and the factors of the row are for 0.05 to 0.2"), "{}", row(&j, "MADE-UP-6"));
    assert!(row(&j, "MADE-UP-6")["life_h"].is_null() && row(&j, "MADE-UP-6")["p_n"].is_null());
    assert!(text_of(&row(&j, "MADE-UP-7"), "not_checked").contains("Y is blank"));
    near(row(&j, "MADE-UP-8")["life_h"].as_f64().unwrap(), 166_666.7, 1e-6);
    let nine = row(&j, "MADE-UP-9");
    assert!(text_of(&nine, "not_checked").contains("above half of C") && nine["life_h"].is_null(), "{nine}");
    near(nine["static"].as_f64().unwrap(), 8000. / 3500., 1e-12);
    let ten = row(&j, "MADE-UP-10");
    near(ten["life_h"].as_f64().unwrap(), (10. / 3. * (40_000_f64 / 3500.).ln()).exp() / 0.048, 1e-9);
    near(ten["life_h"].as_f64().unwrap(), 70_048., 1e-3);
    near(ten["static"].as_f64().unwrap(), 10., 1e-12);
    // The words of the page: the order, the ratio against e, and what is not covered.
    assert!(text.contains("holds       MADE-UP-1 ") && text.contains("Fa/Fr 0.2857 against e 0.3, "), "{text}");
    assert!(text.contains("not checked MADE-UP-7") && text.contains("does not    MADE-UP-4"), "{text}");
    assert!(text.find("holds").unwrap() < text.find("not checked").unwrap() && text.find("not checked").unwrap() < text.find("does not").unwrap());
    for w in ["L10 at 90 %", "lubrication", "dirt", "misalignment"] { assert!(text.contains(w) && j["not_checked"].as_str().unwrap().contains(w), "{w}") }
    // A bore that is asked for leaves the others out, and says which.
    let (code, text, _) = with(SAMPLE, &NEED, &["--bore", "50"]);
    assert!(code == Some(5) && text.starts_with("1 of 1 bearings") && text.contains("left out, other bore: MADE-UP-1, "), "{text}");
    // The same need with every load in other units is the same answer.
    let kn = ["--radial", "3.5 kN", "--axial", "1000 N", "--speed", "800 rpm", "--life", "20000 h", "--static", "2"];
    near(json(SAMPLE, &kn)["bearings"][0]["life_h"].as_f64().unwrap(), 104_956.268, 1e-6);
}

/// The ratio against e is what decides, not which of the two numbers is larger: with Y = 2 the sum 0.56·3500 + 2·1000 = 3960 is over
/// Fr, and a catalog still says P = Fr at 0.2857 under e = 0.30. At exactly e it is still Fr (ISO 281 takes X, Y over e).
#[test]
fn the_ratio_against_e_decides_and_at_e_it_is_the_radial_load() {
    let d = TempDir::new("list-e");
    let at = |fr: &str, fa: &str, e: &str| {
        let f = list(&d, &[&format!("A,40,60 kN,30 kN,10000,{e},0.56,2.0,0.6,0.5,ball,,")]);
        let (_, t, s) = with(&f, &["--radial", fr, "--axial", fa, "--speed", "800", "--life", "100", "--static", "2"], &["--json"]);
        serde_json::from_str::<serde_json::Value>(&t).unwrap_or_else(|e| panic!("{e}{t}{s}"))["bearings"][0]["p_n"].as_f64().unwrap()
    };
    near(at("3500", "1000", "0.30"), 3500., 1e-12);
    near(at("3500", "1000", "0.28"), 3960., 1e-12);
    // Exactly at e: 300 / 1000 = 0.3, and e = 0.3.
    near(at("1000", "300", "0.3"), 1000., 1e-12);
    near(at("1000", "301", "0.3"), 560. + 602., 1e-12);
    // No radial load at all: the ratio is not a number, and X·0 + Y·Fa is the load.
    near(at("0", "1000", "0.3"), 2000., 1e-12);
}

#[test]
fn a_limit_that_is_met_exactly_or_nearly_is_not_said_to_hold() {
    let d = TempDir::new("list-limit");
    let at = |speed: &str, c: &str, c0: &str| {
        let f = list(&d, &[&format!("A,40,{c},{c0},{speed},0.3,0.56,2.0,0.6,0.5,ball,,")]);
        row(&json(&f, &["--radial", "3500", "--axial", "1000", "--speed", "800", "--life", "20000", "--static", "2"]), "A")
    };
    // The speed of the list is the speed of the job, and that is allowed.
    assert_eq!(at("800", "60 kN", "30 kN")["answer"], "holds");
    assert_eq!(at("799.9", "60 kN", "30 kN")["answer"], "does not hold");
    // Life 2 % over what is asked holds. Life 0.5 % over, and exactly what is asked, are too near. P = 3500, L10h = (C/P)³ / 0.048.
    let c_for = |hours: f64| format!("{} N", 3500. * (hours * 0.048).powf(1. / 3.));
    assert_eq!(at("10000", &c_for(20_400.), "30 kN")["answer"], "holds");
    let near_one = at("10000", &c_for(20_100.), "30 kN");
    assert_eq!(near_one["answer"], "does not hold", "{near_one}");
    assert!(text_of(&near_one, "why").contains("too near"), "{near_one}");
    // Exactly what is asked is at the limit: it does not hold, whichever way the last digit of the division falls.
    assert_eq!(at("10000", &c_for(20_000.), "30 kN")["answer"], "does not hold");
    assert!(text_of(&at("10000", &c_for(19_000.), "30 kN"), "why").contains("is asked"));
    // The same for the static factor: P0 = 3500, so C0 = 7140 N is 2.04 and 7000 N is exactly 2.
    assert_eq!(at("10000", "60 kN", "7140 N")["answer"], "holds");
    assert!(text_of(&at("10000", "60 kN", "7000 N"), "why").contains("too near"));
    // Without an axial load the factors are not needed, and a blank e does not stop the answer.
    let f = list(&d, &["A,40,60 kN,30 kN,10000,,,,,,,,"]);
    let j = json(&f, &["--radial", "3500", "--axial", "0", "--speed", "800", "--life", "20000"]);
    assert_eq!(row(&j, "A")["answer"], "holds");
    near(row(&j, "A")["p_n"].as_f64().unwrap(), 3500., 1e-12);
    // With an axial load the same row cannot be judged.
    let j = json(&f, &NEED);
    assert_eq!(row(&j, "A")["answer"], "not checked");
    assert!(text_of(&row(&j, "A"), "not_checked").contains("e is blank"));
}

/// Large and small loads, in two units: the same ratios give the same life, and an absurd load is not passed.
#[test]
fn large_and_small_loads_in_two_units() {
    let d = TempDir::new("list-size");
    let f = list(&d, &["A,40,60 kN,30 kN,10000,0.30,0.56,2.0,0.6,0.5,ball,,"]);
    // 35 N and 10 N, 350 000 N and 100 000 N: P is 35 and 350 000, so C/P is 1714.3 and 0.1714. The second is over half of C.
    let small = row(&json(&f, &["--radial", "35", "--axial", "10", "--speed", "800", "--life", "20000", "--static", "2"]), "A");
    near(small["life_h"].as_f64().unwrap(), (60_000_f64 / 35.).powi(3) / 0.048, 1e-9);
    assert_eq!(small["answer"], "holds");
    let milli = row(&json(&f, &["--radial", "0.035 kN", "--axial", "0.01 kN", "--speed", "800", "--life", "20000", "--static", "2"]), "A");
    near(milli["life_h"].as_f64().unwrap(), small["life_h"].as_f64().unwrap(), 1e-12);
    let big = row(&json(&f, &["--radial", "350 kN", "--axial", "100 kN", "--speed", "800", "--life", "20000", "--static", "2"]), "A");
    assert_eq!(big["answer"], "does not hold", "{big}");
    assert!(big["life_h"].is_null());
    let (code, text, side) = with(&f, &["--radial", "100000000 kN", "--axial", "100000000 kN", "--speed", "800", "--life", "20000"], &[]);
    assert!(code == Some(3) && text.contains("does not") && !text.contains("holds   "), "{code:?} {text}{side}");
}

#[test]
fn a_list_that_cannot_be_read_is_refused_and_a_bad_row_is_said() {
    let d = TempDir::new("list-bad");
    let refused = |file: &str, want: &str| {
        let (code, text, side) = with(file, &NEED, &[]);
        assert!(code == Some(2) && text.is_empty() && side.starts_with("refused: ") && side.contains(want), "{want}: {code:?} {text}{side}");
    };
    let row1 = "A,40,60 kN,30 kN,10000,0.30,0.56,2.0,0.6,0.5,ball,,";
    refused(d.0.join("missing.csv").to_str().unwrap(), "missing.csv");
    refused(d.write("empty.csv", "").to_str().unwrap(), "the list is empty");
    refused(d.write("blank.csv", "\n\n  \n").to_str().unwrap(), "the list is empty");
    refused(d.write("noend.csv", &format!("{HEAD}{row1}\n")).to_str().unwrap(), "does not end with the line \"end of the list\"");
    refused(d.write("cut.csv", &format!("{HEAD}{row1}\nend of the li")).to_str().unwrap(), "may be cut");
    refused(d.write("head.csv", &format!("{HEAD}end of the list\n")).to_str().unwrap(), "no bearing");
    refused(d.write("only.csv", "end of the list\n").to_str().unwrap(), "no header");
    refused(d.write("col.csv", &format!("{}\n{row1}\nend of the list\n", HEAD.replace("limiting speed", "limit,price"))).to_str().unwrap(), "\"price\" is not known");
    refused(d.write("lost.csv", &format!("{}\n{row1}\nend of the list\n", HEAD.replace("C0,", ""))).to_str().unwrap(), "\"c0\" is missing");
    refused(d.write("twice.csv", &format!("{}\n{row1}\nend of the list\n", HEAD.replace(",Y,", ",X,"))).to_str().unwrap(), "there twice");
    refused(&list(&d, &[row1, &row1.replace("A,", "a,")]), "is on line 2 and on line 3");
    // Not a table at all, and a file of another kind, and bytes that are not text.
    refused(d.write("step.csv", "ISO-10303-21;\nHEADER;\nENDSEC;\nend of the list\n").to_str().unwrap(), "is not known");
    std::fs::write(d.0.join("bytes.csv"), [0xffu8, 0xfe, 0x00, 0x41]).unwrap();
    refused(d.0.join("bytes.csv").to_str().unwrap(), "bytes.csv");
    // --to saves the sheet of the first one that holds.
    let ok = list(&d, &[row1]);
    let (code, _, side) = with(&ok, &NEED, &["--to", d.0.join("x.check").to_str().unwrap()]);
    assert!(code == Some(5) && side.contains("The sheet of A, the first of the list that holds"), "{side}");
    assert!(std::fs::read_to_string(d.0.join("x.check")).unwrap().contains("[c] = 60000 N"));
    // A bad row is said for that bearing alone and the others keep their answers.
    let bad: Vec<String> = [
        "B,40,,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,nan,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,0 N,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,-60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 mm,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,fast,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball",
        "B,40,60 kN,30 kN,10000,0.3,0.56,2.0",
        "B,forty,60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball bearing,,",
        "B,40,60 kN,30 kN,10000,0,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,3,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,0.56,-2,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,0.56,2.0,,0.5,ball,,",
        ",40,60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,",
        "B,40,60 kN,30 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,0.2,0.05",
    ].iter().map(|s| s.to_string()).collect();
    let alone = row(&json(&list(&d, &[row1]), &NEED), "A");
    for b in &bad {
        let f = list(&d, &[row1, b]);
        let (code, text, _) = with(&f, &NEED, &[]);
        let j = json(&f, &NEED);
        let this = &j["bearings"][1];
        assert_eq!(this["answer"], "not checked", "{b}: {this}");
        assert!(!this["not_checked"].as_array().unwrap().is_empty(), "{b}: {this}");
        assert_eq!(code, Some(5), "{b}: {text}");
        // The good row rests on its own part: it says the same as when it is alone.
        assert_eq!(j["bearings"][0], alone, "{b}");
    }
    // Every row bad: nothing holds, none was judged, and that is 5 and not 3.
    let (code, text, _) = with(&list(&d, &[&bad[0]]), &NEED, &[]);
    assert_eq!(code, Some(5), "{text}");
    // Every row judged and none holds: 3.
    let (code, _, _) = with(&list(&d, &["C,40,30 kN,12 kN,10000,0.3,0.56,2.0,0.6,0.5,ball,,"]), &NEED, &[]);
    assert_eq!(code, Some(3));
}

/// Semicolons, tabs, a byte order mark, CRLF, quotes, notes and capital letters in the header are all read.
#[test]
fn the_file_may_be_written_as_a_spreadsheet_writes_it() {
    let d = TempDir::new("list-forms");
    let rows = "MADE-UP-1;40;60 kN;30 kN;10000;0,30;0.56;2.0;0.6;0.5;ball;;";
    // A decimal comma in a file with semicolons is a decimal sign: 0,30 is 0.30.
    let f = d.write("semi.csv", &format!("\u{feff}# made up\r\n{}\r\n{rows}\r\nEND OF THE LIST\r\n", HEAD.trim().replace(',', ";")));
    let j = json(f.to_str().unwrap(), &NEED);
    assert_eq!(j["bearings"][0]["answer"], "holds", "{j}");
    near(j["bearings"][0]["e"].as_f64().unwrap(), 0.30, 1e-12);
    // A number that can be read two ways, 1,234 for e, is refused by the number reader and the row is not checked.
    let g = d.write("two.csv", &format!("{}\r\n{}\r\nend of the list\r\n", HEAD.trim().replace(',', ";"), rows.replace("0,30", "1,234")));
    let j = json(g.to_str().unwrap(), &NEED);
    assert_eq!(j["bearings"][0]["answer"], "not checked", "{j}");
    let tab = d.write("tab.csv", &format!("# made up\n{}\n\"MADE-UP-1\"\t40\t60 kN\t30 kN\t10000\t0.30\t0.56\t2.0\t0.6\t0.5\tball\t\t\nend of the list", HEAD.trim().replace(',', "\t")));
    let j = json(tab.to_str().unwrap(), &NEED);
    assert_eq!(j["bearings"][0]["answer"], "holds", "{j}");
    // The line is that of the file, notes included.
    assert_eq!(j["bearings"][0]["line"], 3);
}

/// Radial 3500 N and axial 1400 N: Fa/Fr = 0.4, over e = 0.3. With Y = 0 the sum is 0.4·3500 = 1400 N, 40 % of the radial load, and
/// a bearing of C 30 kN would last (30000/1400)³/0.048 = 205 000 h where 0.4·3500 + 2·1400 = 4200 N gives 7592 h. A 0 is a factor
/// that nobody entered. Factors that do not meet at e (X 0.1, Y 1: 350 + 1400 = 1750 N) are wrong as well. Neither holds.
#[test]
fn a_factor_of_nought_or_factors_that_do_not_belong_together_never_hold() {
    let d = TempDir::new("list-nought");
    let need = ["--radial", "3500", "--axial", "1400", "--speed", "800", "--life", "20000", "--static", "2"];
    let of = |x: &str, y: &str, y0: &str| row(&json(&list(&d, &[&format!("A,40,30 kN,30 kN,10000,0.3,{x},{y},0.6,{y0},ball,,")]), &need), "A");
    let right = of("0.4", "2.0", "0.5");
    near(right["p_n"].as_f64().unwrap(), 4200., 1e-12);
    near(right["life_h"].as_f64().unwrap(), 7592., 1e-3);
    assert_eq!(right["answer"], "does not hold");
    for (x, y, y0, want) in [("0.4", "0", "0.5", "Y is 0"), ("0.4", "2.0", "0", "Y0 is 0"), ("0.1", "1", "0.5", "do not belong together")] {
        let b = of(x, y, y0);
        assert_ne!(b["answer"], "holds", "{b}");
        assert!(text_of(&b, "not_checked").contains(want), "{want}: {b}");
    }
    // A hair over e the sum may be a little under Fr (0.56·1000 + 1.4·301 = 981.4): the radial load is taken.
    let hair = ["--radial", "1000", "--axial", "301", "--speed", "800", "--life", "100", "--static", "2"];
    near(row(&json(&list(&d, &["A,40,60 kN,30 kN,10000,0.3,0.56,1.4,0.6,0.5,ball,,"]), &hair), "A")["p_n"].as_f64().unwrap(), 1000., 1e-12);
}

/// The headings of a maker's page: C (kN). The same bearing with the units in the cells and in the headings.
#[test]
fn a_unit_in_the_heading_counts_for_its_cells() {
    let d = TempDir::new("list-heads");
    let row = |head: &str, row: &str| {
        let f = d.write("heads.csv", &format!("{head}\n{row}\nend of the list\n"));
        with(f.to_str().unwrap(), &NEED, &["--json"])
    };
    let a = row(HEAD.trim(), "A,40 mm,60 kN,30 kN,10000,0.30,0.56,2.0,0.6,0.5,ball,,");
    let b = row("name,bore (cm),C (kN),C0 [kN],limiting speed (rpm),e,X,Y,X0,Y0,type,Fa/C0 from,Fa/C0 to", "A,4,60,30000 N,10000,0.30,0.56,2.0,0.6,0.5,ball,,");
    assert!(a.0 == Some(5) && a.1 == b.1, "{}{}", b.1, b.2);
    for (head, why) in [("C (kg)", "does not go with its column"), ("C (kNewton)", "\"kNewton\" in the heading"), ("e (mm)", "is not known")] {
        let all = "name,bore,C,C0,limiting speed,e,X,Y,X0,Y0,type";
        let (code, out, side) = row(&if head.starts_with('e') { all.replace(",e,", &format!(",{head},")) } else { all.replace(",C,", &format!(",{head},")) }, "A,40,60,30,10000,0.30,0.56,2.0,0.6,0.5,ball");
        assert!(code == Some(2) && out.is_empty() && side.contains(why), "{head}: {out}{side}");
    }
}

/// A spherical roller bearing: e 0.28, X 0.67, Y 3.6, Y1 2.4 under e. Fr = 10 kN and Fa = 2.5 kN, so Fa/Fr = 0.25 is under e and
/// P = Fr + Y1·Fa = 10 + 2.4·2.5 = 16 kN, not 10 kN. C = 200 kN at 800 rpm: L10h = (200/16)^(10/3) / 0.048.
#[test]
fn a_spherical_bearing_under_its_e_takes_x1_and_y1_or_is_not_checked() {
    let d = TempDir::new("list-spherical");
    let need = ["--radial", "10 kN", "--axial", "2.5 kN", "--speed", "800", "--life", "20000", "--static", "1"];
    let bare = list(&d, &["S,50,200 kN,200 kN,5000,0.28,0.67,3.6,1,2.5,roller,,"]);
    let j = json(&bare, &need);
    let s = row(&j, "S");
    assert_eq!(s["answer"], "not checked", "{s}");
    assert!(s["life_h"].is_null() && s["p_n"].is_null(), "{s}");
    assert!(text_of(&s, "not_checked").contains("X1 and Y1"), "{s}");

    let head = "name,bore,C,C0,limiting speed,e,X,Y,X0,Y0,type,Fa/C0 from,Fa/C0 to,X1,Y1";
    let full = d.write("full.csv", &format!("{head}\nS,50,200 kN,200 kN,5000,0.28,0.67,3.6,1,2.5,roller,,,1,2.4\nend of the list\n"));
    let s = row(&json(full.to_str().unwrap(), &need), "S");
    assert_eq!(s["answer"], "holds", "{s}");
    near(s["p_n"].as_f64().unwrap(), 16_000., 1e-12);
    near(s["life_h"].as_f64().unwrap(), (200_f64 / 16.).powf(10. / 3.) / 0.048, 1e-9);
    // The sheet that is saved of it has the factors that count, and comes to the same life.
    let file = d.0.join("s.check");
    let (_, _, side) = with(full.to_str().unwrap(), &need, &["--to", file.to_str().unwrap()]);
    assert!(side.contains("The sheet of S"), "{side}");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("[x] = 1\n") && saved.contains("[y] = 2.4\n"), "{saved}");
    // Over its e it is X and Y as before: 0.67·10 + 3.6·5 = 24.7 kN.
    let s = row(&json(full.to_str().unwrap(), &["--radial", "10 kN", "--axial", "5 kN", "--speed", "800", "--life", "100", "--static", "1"]), "S");
    near(s["p_n"].as_f64().unwrap(), 24_700., 1e-12);
    // A self-aligning ball bearing is the same case.
    let ball = list(&d, &["B,50,200 kN,200 kN,5000,0.3,0.65,3.2,1,2.0,ball,,"]);
    assert_eq!(row(&json(&ball, &need), "B")["answer"], "not checked");
}

/// A pair of 40 degree angular contact bearings: e 1.14, X 0.57, Y 0.93. Under e, P = Fr + 0.55·Fa, not Fr: without X1 and Y1 it is not told.
#[test]
fn a_paired_angular_contact_bearing_under_its_e_takes_y1_or_is_not_checked() {
    let d = TempDir::new("list-paired");
    let file = list(&d, &["P,50,200 kN,200 kN,5000,1.14,0.57,0.93,0.5,0.52,ball,,"]);
    let s = row(&json(&file, &["--radial", "10 kN", "--axial", "10 kN", "--speed", "800", "--life", "100", "--static", "1"]), "P");
    assert_eq!(s["answer"], "not checked", "{s}");
    assert!(text_of(&s, "not_checked").contains("X1 and Y1"), "{s}");
}
