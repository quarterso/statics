//! Job 83: a person's own formulas, with units, held against limits: `statics formula FILE`. The sample is made up:
//!   stress = 6·F·a / (w·t²) = 6 · 300 N · 0.040 m / (0.012 m · 0.005 m · 0.005 m) = 72 / 3e-7 = 2.4e8 Pa = 240 MPa, limit 250: PASS.
//!   shear = F / (w·t) = 300 / 6e-5 m² = 5e6 Pa = 5 MPa, limit 4: FAIL. So the exit code is 3.

use std::process::Command;

mod common;
use common::TempDir;

const SAMPLE: &str = include_str!("../samples/bracket.formula");
const HEAD: &str = "Statics formulas 1\ntitle = T\ninput: width = 12 mm\ninput: thick = 5 mm\ninput: force = 300 N\ninput: arm = 40 mm\n";
const END: &str = "end of the formulas\n";

fn go(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("formula").args(args).output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

fn run(d: &TempDir, text: &str) -> (Option<i32>, String, serde_json::Value) {
    let f = d.write("a.formula", text);
    let (code, out, err) = go(&[f.to_str().unwrap()]);
    let j = serde_json::from_str(&go(&[f.to_str().unwrap(), "--json"]).1).unwrap_or(serde_json::Value::Null);
    assert!(err.is_empty(), "{err}");
    (code, out, j)
}

fn refused(d: &TempDir, text: &str, want: &str) {
    let f = d.write("r.formula", text);
    let (code, out, err) = go(&[f.to_str().unwrap()]);
    assert!(code == Some(2) && out.is_empty() && err.starts_with("refused: ") && err.contains(want), "{want}: {code:?} {out}{err}");
}

fn formula<'a>(j: &'a serde_json::Value, n: &str) -> &'a serde_json::Value {
    j["formulas"].as_array().unwrap().iter().find(|f| f["name"] == n).unwrap_or_else(|| panic!("no {n} in {j}"))
}

#[track_caller]
fn near(ours: f64, want: f64, part: f64) {
    assert!((ours - want).abs() <= want.abs() * part, "{ours} and not {want}");
}

#[test]
fn the_sample_formulas_are_worked_and_held_against_their_limits() {
    let d = TempDir::new("formula-sample");
    let (code, text, j) = run(&d, SAMPLE);
    assert_eq!(code, Some(3), "{text}");
    near(formula(&j, "stress")["value"].as_f64().unwrap(), 240., 1e-12);
    near(formula(&j, "shear")["value"].as_f64().unwrap(), 5., 1e-12);
    assert_eq!(formula(&j, "stress")["limits"][0]["verdict"], "PASS");
    assert_eq!(formula(&j, "shear")["limits"][0]["verdict"], "FAIL");
    assert!(text.contains("  stress = 240 MPa\n    PASS         at most 250 MPa\n") && text.contains("  shear = 5 MPa\n    FAIL         at most 4 MPa\n"), "{text}");
    assert!(text.contains("It does not check that a formula is the right one"), "{text}");
    // At least, and the other way round.
    let (code, _, j) = run(&d, &format!("{HEAD}formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress >= 200 MPa\nlimit: stress >= 250 MPa\n{END}"));
    assert_eq!(code, Some(3));
    assert_eq!(formula(&j, "stress")["limits"][0]["verdict"], "PASS");
    assert_eq!(formula(&j, "stress")["limits"][1]["verdict"], "FAIL");
    // All pass: 0.
    let (code, _, _) = run(&d, &format!("{HEAD}formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= 250 MPa\nlimit: stress >= 200 MPa\n{END}"));
    assert_eq!(code, Some(0));
}

/// 240 MPa against a limit that is 0.1 %, 0.41 % and 0.83 % away: only the last is told. At the limit it is not told either.
#[test]
fn a_value_at_or_near_its_limit_is_not_told() {
    let d = TempDir::new("formula-near");
    for (lim, want) in [("240 MPa", "NOT CHECKED"), ("240.2 MPa", "NOT CHECKED"), ("241 MPa", "NOT CHECKED"), ("242 MPa", "PASS"), ("238 MPa", "FAIL")] {
        let (_, _, j) = run(&d, &format!("{HEAD}formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= {lim}\n{END}"));
        assert_eq!(formula(&j, "stress")["limits"][0]["verdict"], want, "{lim}");
    }
}

/// The same part with its sizes written in other units gives the same answer, from large to small.
#[test]
fn the_same_numbers_in_other_units_give_the_same_answer() {
    let d = TempDir::new("formula-units");
    let body = "formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= 250 MPa\n";
    for inputs in [
        "input: width = 0.012 m\ninput: thick = 0.5 cm\ninput: force = 0.3 kN\ninput: arm = 4 cm\n",
        "input: width = 12000 µm\ninput: thick = 5e3 µm\ninput: force = 3e-1 kN\ninput: arm = 40 mm\n",
        "input: width = 0.4724409448818898 in\ninput: thick = 5 mm\ninput: force = 300 N\ninput: arm = 40 mm\n",
    ] {
        let (code, text, j) = run(&d, &format!("Statics formulas 1\n{inputs}{body}{END}"));
        assert_eq!(code, Some(0), "{inputs}: {text}");
        near(formula(&j, "stress")["value"].as_f64().unwrap(), 240., 1e-9);
    }
    // Large: a 100 m bar of 1 m. Small: the same shape in micrometres. 6·F·a / (w·t²) goes with the force over the length squared.
    let (_, _, big) = run(&d, "Statics formulas 1\ninput: width = 1 m\ninput: thick = 1 m\ninput: force = 1 MN\ninput: arm = 100 m\nformula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= 1000 MPa\nend of the formulas\n");
    near(formula(&big, "stress")["value"].as_f64().unwrap(), 600., 1e-12);
    let (_, _, small) = run(&d, "Statics formulas 1\ninput: width = 1 µm\ninput: thick = 1 µm\ninput: force = 1 µN\ninput: arm = 100 µm\nformula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= 1000 MPa\nend of the formulas\n");
    near(formula(&small, "stress")["value"].as_f64().unwrap(), 6e8 / 1e6, 1e-9);
}

/// In a person's own formula 1/s is a rate of anything: 2 pulses in 40 ms are 50 in a second.
#[test]
fn a_limit_in_one_over_seconds_is_read() {
    let d = TempDir::new("formula-rate");
    let (code, text, _) = run(&d, &format!("Statics formulas 1\ninput: pulses = 2\ninput: time = 40 ms\nformula: rate [1/s] = pulses / time\nlimit: rate <= 60 1/s\nlimit: rate >= 40\n{END}"));
    assert_eq!(code, Some(0), "{text}");
}

#[test]
fn units_that_do_not_fit_and_numbers_that_cannot_be_formed_are_not_told() {
    let d = TempDir::new("formula-refuse");
    let ok = "formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: stress <= 250 MPa\n";
    let one = |formula: &str, limit: &str| {
        let (code, text, j) = run(&d, &format!("{HEAD}{ok}formula: x [mm] = {formula}\nlimit: x <= {limit}\n{END}"));
        // The formula next to it keeps its own answer.
        assert_eq!(formula_of(&j, "stress")["limits"][0]["verdict"], "PASS", "{formula}: {text}");
        let x = formula_of(&j, "x").clone();
        (code, text, x)
    };
    // mm + N, a bare number added to a length, an answer in another unit than its brackets.
    for (f, why) in [("width + force", "A length and a force cannot be added."), ("width + 5", "cannot be added"), ("width * thick", "This has to be a length"), ("force", "This has to be a length"), ("width / 0", "has no answer"), ("width / (thick / thick - 1)", "has no answer"), ("(width - width) / 0", "has no answer"), ("height + 1 mm", "There is no value called height."), ("width + ", "Something is missing"), ("(width", "A bracket is not closed."), ("system(width)", "is not known here"), ("width ** 2", "was not understood"), ("1e308 N * 1e308 N / 1 N", "has no answer")] {
        let (code, text, x) = one(f, "5 mm");
        assert!(x["value"].is_null(), "{f}: {x}");
        assert!(x["limits"][0]["verdict"] == "NOT CHECKED" && x["limits"][0]["why"].as_str().unwrap().contains(why), "{f}: {x}");
        assert_eq!(code, Some(5), "{f}: {text}");
    }
    // A limit in the wrong unit, or of the wrong kind, is not read.
    for lim in ["5 N", "five", "5 mm2"] {
        let (_, _, x) = one("width", lim);
        assert_eq!(x["limits"][0]["verdict"], "NOT CHECKED", "{lim}: {x}");
    }
    // A formula that rests on one that has no answer says why, and the formulas apart from it are still told.
    let (code, text, j) = run(&d, &format!("{HEAD}formula: ratio [mm] = width / (thick / thick - 1)\nformula: twice [mm] = 2 * ratio\nformula: stress [MPa] = 6 * force * arm / (width * thick * thick)\nlimit: twice <= 1 mm\nlimit: stress <= 250 MPa\n{END}"));
    let twice = formula(&j, "twice");
    assert!(twice["not_checked"].as_str().unwrap().contains("\"ratio\" on line 7 has no answer"), "{twice}");
    assert_eq!(twice["limits"][0]["verdict"], "NOT CHECKED");
    assert_eq!(formula(&j, "stress")["limits"][0]["verdict"], "PASS");
    assert_eq!(code, Some(5), "{text}");
    // An input that cannot be read is named, and what rests on it is not told.
    for bad in ["12 foo", "twelve", "1e999 m", "12 mm mm", "--5 mm"] {
        let (code, _, j) = run(&d, &format!("Statics formulas 1\ninput: width = {bad}\nformula: w [mm] = width\nlimit: w <= 20 mm\nformula: k [mm] = 3 mm\nlimit: k <= 20 mm\n{END}"));
        assert_eq!(formula(&j, "w")["limits"][0]["verdict"], "NOT CHECKED", "{bad}");
        assert!(formula(&j, "w")["not_checked"].as_str().unwrap().contains("the input \"width\" on line 2"), "{bad}: {j}");
        assert_eq!(formula(&j, "k")["limits"][0]["verdict"], "PASS", "{bad}");
        assert_eq!(code, Some(5));
    }
    // No limit at all is not a pass.
    let (code, text, _) = run(&d, &format!("{HEAD}formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\n{END}"));
    assert!(code == Some(5) && text.contains("no limit was set for it"), "{text}");
}

fn formula_of<'a>(j: &'a serde_json::Value, n: &str) -> &'a serde_json::Value {
    formula(j, n)
}

/// Subtracting two nearly equal numbers: 1e12 m minus (1e12 m - 1 mm) is 1 mm only on paper. Told for 100 mm against 99 mm, and not for
/// the huge ones.
#[test]
fn a_difference_of_nearly_equal_numbers_is_not_told() {
    let d = TempDir::new("formula-lossy");
    let body = |a: &str, b: &str| format!("Statics formulas 1\ninput: a = {a}\ninput: b = {b}\nformula: gap [mm] = a - b\nlimit: gap <= 2 mm\nlimit: gap >= 0.5 mm\nformula: twice [mm] = 2 * gap\nlimit: twice <= 3 mm\n{END}");
    // 100 mm - 99 mm = 1 mm: a thousandth of digits lost, and told.
    let (code, text, j) = run(&d, &body("100 mm", "99 mm"));
    assert_eq!(code, Some(0), "{text}");
    near(formula(&j, "gap")["value"].as_f64().unwrap(), 1., 1e-12);
    assert_eq!(formula(&j, "twice")["limits"][0]["verdict"], "PASS");
    // The same 1 mm from two numbers of 1e12 m: the double has no digit left for it.
    let (code, text, j) = run(&d, &body("1e12 m", "999999999999.999 m"));
    assert_eq!(code, Some(5), "{text}");
    for n in ["gap", "twice"] {
        for l in formula(&j, n)["limits"].as_array().unwrap() { assert_eq!(l["verdict"], "NOT CHECKED", "{n}: {j}") }
        assert!(formula(&j, n)["not_checked"].as_str().unwrap().contains("difference of nearly equal numbers"), "{n}: {j}");
    }
    // In other units it is the same: 1e15 mm and 1e15 mm - 1 mm.
    let (_, _, j) = run(&d, &body("1e15 mm", "999999999999999 mm"));
    assert_eq!(formula(&j, "gap")["limits"][0]["verdict"], "NOT CHECKED");
}

/// The file is read and nothing in it is run.
#[test]
fn nothing_in_the_file_is_run() {
    let d = TempDir::new("formula-nothing");
    let made = d.0.join("made-by-the-file");
    let cmds = [format!("system(\"touch {}\")", made.display()), format!("$(touch {})", made.display()), format!("`touch {}`", made.display()), format!("width; touch {}", made.display()), "__import__('os')".into(), "exec(width)".into()];
    for c in &cmds {
        let (code, _, j) = run(&d, &format!("{HEAD}formula: x [mm] = {c}\nlimit: x <= 5 mm\n{END}"));
        assert!(code == Some(5) || code == Some(2), "{c}: {code:?}");
        if code == Some(5) { assert_eq!(formula(&j, "x")["limits"][0]["verdict"], "NOT CHECKED", "{c}") }
        let (code, _, _) = run(&d, &format!("Statics formulas 1\ninput: width = {c}\nformula: x [mm] = width\nlimit: x <= 5 mm\n{END}"));
        assert!(code == Some(5) || code == Some(2), "{c}: {code:?}");
    }
    assert!(!made.exists());
}

#[test]
fn a_file_that_cannot_be_read_is_refused_and_says_where() {
    let d = TempDir::new("formula-bad");
    let f = "formula: stress [MPa] = 6 * force * arm / (width * thick * thick)\n";
    refused(&d, "", "the file is empty");
    refused(&d, "\n\n", "the file is empty");
    refused(&d, &format!("{HEAD}{f}"), "may be cut");
    refused(&d, &format!("{HEAD}{f}end of the form"), "may be cut");
    refused(&d, &format!("title = T\n{f}{END}"), "begins with");
    refused(&d, &format!("Statics formulas 1\n{END}"), "no formula");
    refused(&d, &format!("{HEAD}title = U\n{f}{END}"), "line 7: \"title\" is there twice");
    refused(&d, &format!("{HEAD}{f}{f}{END}"), "line 8: \"stress\" is there already, on line 7");
    refused(&d, &format!("{HEAD}input: width = 3 mm\n{f}{END}"), "\"width\" is there already, on line 3");
    refused(&d, &format!("{HEAD}formula: pi [mm] = 1 mm\n{END}"), "\"pi\" is not a name");
    refused(&d, &format!("{HEAD}formula: 2x [mm] = 1 mm\n{END}"), "is not a name");
    refused(&d, &format!("{HEAD}formula: sqrt [mm] = 1 mm\n{END}"), "is not a name");
    refused(&d, &format!("{HEAD}formula: x = 1 mm\n{END}"), "unit of the answer in brackets");
    refused(&d, &format!("{HEAD}formula: x [] = 1 mm\n{END}"), "is not a unit");
    refused(&d, &format!("{HEAD}formula: x [furlong] = 1 mm\n{END}"), "\"furlong\" is not a unit");
    refused(&d, &format!("{HEAD}formula: x [mm] =\n{END}"), "no expression");
    refused(&d, &format!("{HEAD}input: x\nformula: y [mm] = 1 mm\n{END}"), "the form is \"input");
    refused(&d, &format!("{HEAD}input: x =\nformula: y [mm] = 1 mm\n{END}"), "has no value");
    refused(&d, &format!("{HEAD}{f}limit: nothing <= 5 MPa\n{END}"), "no formula called \"nothing\"");
    refused(&d, &format!("{HEAD}{f}limit: stress < 5 MPa\n{END}"), "the form is \"limit");
    refused(&d, &format!("{HEAD}{f}limit: stress <=\n{END}"), "has no value");
    refused(&d, &format!("{HEAD}{f}note: here\n{END}"), "\"note\" is not known");
    refused(&d, &format!("{HEAD}{f}just words\n{END}"), "line 8: not understood");
    refused(&d, "ISO-10303-21;\nHEADER;\nENDSEC;\nend of the formulas\n", "begins with");
    std::fs::write(d.0.join("b.formula"), [0xffu8, 0xfe, 0]).unwrap();
    assert_eq!(go(&[d.0.join("b.formula").to_str().unwrap()]).0, Some(2));
    assert_eq!(go(&[d.0.join("none.formula").to_str().unwrap()]).0, Some(2));
    assert_eq!(go(&[]).0, Some(2));
    assert_eq!(go(&["--nope"]).0, Some(2));
}

#[test]
fn the_text_may_come_from_another_editor() {
    let d = TempDir::new("formula-forms");
    let text = SAMPLE.replace('\n', "\r\n").replace("end of the formulas", "END OF THE FORMULAS");
    let (code, _, j) = run(&d, &format!("\u{feff}{text}"));
    assert_eq!(code, Some(3));
    near(formula(&j, "stress")["value"].as_f64().unwrap(), 240., 1e-12);
}

/// The pressure of a gas, p = n·R·T / V with n·R = 8 J/K, T = 25 °C = 298.15 K and V = 0.001 m³: 8·298.15/0.001 = 2.385 MPa, over a
/// limit of 1 MPa. Read as a difference, 25 °C is 25 K and 0.2 MPa, which would PASS. So °C is refused, and K is taken.
#[test]
fn a_temperature_in_degrees_is_refused_and_not_read_as_a_difference() {
    let d = TempDir::new("formula-warm");
    let with = |t: &str, more: &str| format!("Statics formulas 1\ninput: nr = 8 J/K\ninput: temp = {t}\ninput: size = 0.001 m^3\nformula: p [MPa] = nr * temp / size\nlimit: p <= 1 MPa\n{more}{END}");
    let (code, text, j) = run(&d, &with("298.15 K", ""));
    assert_eq!(code, Some(3), "{text}");
    near(formula(&j, "p")["value"].as_f64().unwrap(), 2.3852, 1e-9);
    for t in ["25 °C", "25°C", "25 C", "77 °F", "-5e1 °C"] { refused(&d, &with(t, ""), "read as a difference") }
    for more in ["formula: q [K] = temp + 25 °C\n", "formula: q [K] = temp + 25 C\n", "formula: q [°C] = temp + temp\n", "formula: q [K] = temp + temp\nlimit: q <= 80 °C\n"] {
        refused(&d, &with("298.15 K", more), "read as a difference");
    }
    // A name that ends in C is a name, and a unit with °C in it is one of differences.
    let (code, text, _) = run(&d, &format!("Statics formulas 1\ninput: k1C = 2 mm\ninput: more = 1.2e-5 1/K\ninput: warmer = 50 K\nformula: grown [mm] = k1C * more * warmer\nlimit: grown <= 1 mm\n{END}"));
    assert_eq!(code, Some(0), "{text}");
}

/// round() works in the unit of the answer, not in kg, m² or s.
///   4 · 12.6 g = 50.4 g, so 50 g, which is over 40 g: FAIL.
///   12.4 mm · 8 mm = 99.2 mm², so 99 mm².
///   100 s = 1.667 min, so 2 min, which is over 1.5 min: FAIL.
#[test]
fn round_works_in_the_unit_of_the_answer() {
    let d = TempDir::new("formula-round");
    let (code, text, j) = run(&d, "Statics formulas 1\ninput: part = 12.6 g\nformula: total [g] = round(4 * part)\nlimit: total <= 40 g\nend of the formulas\n");
    near(formula(&j, "total")["value"].as_f64().unwrap(), 50., 1e-12);
    assert_eq!(formula(&j, "total")["limits"][0]["verdict"], "FAIL", "{text}");
    assert_eq!(code, Some(3), "{text}");
    let (code, text, j) = run(&d, "Statics formulas 1\ninput: wide = 12.4 mm\ninput: high = 8 mm\ninput: held = 100 s\nformula: face [mm2] = round(wide * high)\nlimit: face >= 50 mm2\nformula: wait [min] = round(held)\nlimit: wait <= 1.5 min\nend of the formulas\n");
    near(formula(&j, "face")["value"].as_f64().unwrap(), 99., 1e-12);
    assert_eq!(formula(&j, "face")["limits"][0]["verdict"], "PASS", "{text}");
    near(formula(&j, "wait")["value"].as_f64().unwrap(), 2., 1e-12);
    assert_eq!(formula(&j, "wait")["limits"][0]["verdict"], "FAIL", "{text}");
    assert_eq!(code, Some(3), "{text}");
    // A length still goes to whole millimetres, and a plain number to a whole number.
    let (_, text, j) = run(&d, "Statics formulas 1\nformula: long [mm] = round(2.6 mm)\nformula: many [1] = round(2.6)\nend of the formulas\n");
    near(formula(&j, "long")["value"].as_f64().unwrap(), 3., 1e-12);
    near(formula(&j, "many")["value"].as_f64().unwrap(), 3., 1e-12);
    assert!(text.contains("long = 3 mm"), "{text}");
    // A mass inside a formula for a length has no unit to be rounded in.
    let (code, text, j) = run(&d, "Statics formulas 1\ninput: part = 12.6 g\nformula: x [mm] = round(part) / 1 g * 1 mm\nlimit: x <= 5 mm\nend of the formulas\n");
    assert!(formula(&j, "x")["value"].is_null(), "{text}");
    assert_eq!(formula(&j, "x")["limits"][0]["verdict"], "NOT CHECKED", "{text}");
    assert_eq!(code, Some(5), "{text}");
}

/// min and max do not hide a sum that has no answer. length / (n − 2) with n = 2 has none, whatever stands beside it.
#[test]
fn min_and_max_do_not_hide_a_division_by_zero() {
    let d = TempDir::new("formula-hidden");
    for f in ["min(length / (n - 2), 5 mm)", "max(length / (n - 2), 5 mm)", "min(5 mm, length / (n - 2))", "max((length - length) / (n - 2), 1 mm)", "min(sqrt(0 mm2 - length * length), 5 mm)", "min(1e999 mm, 5 mm)", "min(1e308 m + 1e308 m, 5 mm)"] {
        let (code, text, j) = run(&d, &format!("Statics formulas 1\ninput: length = 10 mm\ninput: n = 2\nformula: spacing [mm] = {f}\nlimit: spacing >= 2 mm\nend of the formulas\n"));
        let s = formula(&j, "spacing");
        assert!(s["value"].is_null(), "{f}: {text}");
        assert!(s["limits"][0]["verdict"] == "NOT CHECKED" && s["not_checked"].as_str().unwrap().contains("has no answer"), "{f}: {text}");
        assert_eq!(code, Some(5), "{f}: {text}");
    }
}

/// In a formula for a percent, round() of a plain number may mean a share (12.6 g of 100 g, 13 %) or a count (3.4, 3). Both
/// guesses can turn a FAIL into a PASS, so it is Not checked. A count rounded in its own formula still works.
#[test]
fn round_of_a_plain_number_in_a_percent_is_not_guessed() {
    let d = TempDir::new("formula-percent");
    for f in ["round(part / whole)", "part / (round(3.4) * each)"] {
        let (code, text, j) = run(&d, &format!("Statics formulas 1\ninput: part = 3.2 kN\ninput: whole = 3.4 kN\ninput: each = 1 kN\nformula: share [%] = {f}\nlimit: share <= 99 %\nend of the formulas\n"));
        assert_eq!(formula(&j, "share")["limits"][0]["verdict"], "NOT CHECKED", "{f}: {text}");
        assert_eq!(code, Some(5), "{f}: {text}");
    }
    let (code, text, _) = run(&d, "Statics formulas 1\ninput: part = 3.2 kN\ninput: each = 1 kN\nformula: count [1] = round(3.4)\nformula: use [%] = part / (count * each)\nlimit: use <= 99 %\nend of the formulas\n");
    assert_eq!(code, Some(3), "{text}");
}
