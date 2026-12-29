//! A load or a length without a unit in a file. In a sheet with inch or pound units, or with no unit at all, nothing is taken for it. A
//! metric sheet with one value without a unit stays as it is, and says what was taken.
//!
//! By hand. The joint: 1/2-13 UNC, four bolts, T = 75 lbf·ft = 900 lbf·in, K = 0.2, d = 0.5 in, so Fi = 900 / (0.2 · 0.5) = 9000 lbf.
//! P = 4000 / 4 = 1000 lbf, C = 0.25, mu = 0.15, scatter 0.25. With 3000 lbf across it, Q = 750 lbf for each bolt and
//!   n_slip = 0.15 · (9000 · 0.75 - 0.75 · 1000) / 750 = 0.15 · 6000 / 750 = 1.2, under the limit of 1.5: FAIL.
//! Read as 3000 N it is 3000 / 4.44822 = 674.4 lbf, Q = 168.6 lbf, n = 900 / 168.6 = 5.338: a pass that is none.
//!
//! The press fit: d = 2 in, D = 4 in, solid shaft, E = 29000 ksi, interference 0.0015 in. r = 1, r_o = 2: (4 + 1) / (4 - 1) = 5/3, and 1
//! for the shaft. p = 29e6 · 0.00075 / (1 · 8/3) = 8156.25 psi. Hub bore: 5/3·p and -p, von Mises = p·√(25/9 + 5/3 + 1) = 7/3·p =
//! 19031.25 psi. n = 36000 / 19031.25 = 1.8916, under 2: FAIL. Read as 0.0015 mm it is 25.4 times as much: 48.05.
//!
//! The same fit in mm: d = 50, D = 100, 0.05 mm, E = 210 GPa: p = 210000 · 0.025 / (25 · 8/3) = 78.75 MPa, von Mises 183.75 MPa,
//! n = 235 / 183.75 = 1.2789.
//!
//! The stack: 2.56 - 2.36 = 0.2 in ± 0.008 in = 4.8768 to 5.2832 mm, over the most of 0.02 in = 0.508 mm: FAIL. Read as mm it is 0.192 to
//! 0.208 mm, which lies between 0.002 in = 0.0508 mm and 0.508 mm.

use quarter_report::limits::Answer;
use statics::nounit::inch;
use statics::sheet::{Judged, Made, Sheet};

mod on_paper;
use on_paper::*;

const JOINT: &str = "Statics check sheet 1

title = flange
company = QA
by = me
material = A36
source = cert 1
E = 29000 ksi
yield = 36 ksi
density = 0.284 lb/in^3
poisson = 0.29
the same every way = yes

[Bolted joint]
name = Flange
from = drawing 20
Thread [thread] = 1/2-13 UNC
Property class or grade [class] = SAE J429 grade 5
How the load goes to the bolts [layout] = Equally: the load goes through the middle of the bolts
Number of bolts [n] = 4
Tightened [tight] = By a torque
Tightening torque [torque] = 75 lbf*ft
Total tensile load on the joint [pull] = 4000 lbf
Total shear load on the joint [push] = 3000
Number of load cases [cases] = 1
Nut factor K [k] = 0.2
Coefficient of friction between the parts [mu] = 0.15
Joint constant [parts] = Enter C
Joint constant C [share] = 0.25
Preload scatter [scatter] = 0.25
Load type [change] = Steady
Safety factor, joint slip (min) [limit slip] = 1.5

end of the sheet
";

const FIT: &str = "Statics check sheet 1

title = hub
by = me
material = A steel
source = cert 2
E = 210 GPa
yield = 235 MPa
density =
poisson = 0.3
the same every way = yes

[Press fit]
name = Hub
from = drawing 21
Diameter of the fit [d] = 50 mm
Length of the fit [l] = 60 mm
Outside diameter of the hub [od] = 100 mm
Bore of a hollow shaft [di] =
Interference on the diameter [dd] = 0.05 mm
Coefficient of friction [mu] = 0.12
Load type [change] = Steady
Safety factor, yield (min) [limit yield] = 1.1

end of the sheet
";

const STACK: &str = "Statics check sheet 1

title = gap

[Tolerance stack]
name = Gap
from = drawing 22
Name of the gap [gap] = Gap
Smallest gap allowed (min) [limit least] = 0.002 in
Largest gap allowed (max) [limit most] = 0.02 in
Size 1 [size 1] = Housing | 2.56 | 0.004 | 0.004 | +1
Size 2 [size 2] = Part | 2.36 | 0.004 | 0.004 | -1

end of the sheet
";

const SLIP: &str = "Safety factor, joint slip";
const YIELD: &str = "Safety factor, yield";
const INCH_FIT: &[(&str, &str)] = &[("E", "29000 ksi"), ("yield", "36 ksi"), ("d", "2 in"), ("l", "2 in"), ("od", "4 in"), ("dd", "0.0015 in"), ("limit yield", "2")];

fn inch_fit(more: &[(&str, &str)]) -> String {
    with(&with(FIT, INCH_FIT), more)
}

fn json(room: &str, text: &str) -> (i32, serde_json::Value) {
    let d = Room::new(room);
    let (code, out) = statics(&["check", &d.write("a.check", text), "--json"]);
    (code, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}")))
}

#[test]
fn an_inch_joint_with_a_load_without_a_unit_is_not_checked_and_names_it() {
    let j = judge(JOINT, &[]);
    refused(&j, "Total shear load on the joint");
    refused(&j, "\"3000\" has no unit");
    not(&j, SLIP, "Write the unit");
    let (code, text) = check("nounit-joint", JOINT);
    assert!(code == 5 && line(&text, "1 Flange, safety factor, joint slip").starts_with("[not checked]") && !text.contains("5.338"), "{code} {text}");
    let (code, v) = json("nounit-joint-json", JOINT);
    assert!(code == 5 && v["checks"][0]["taken"]["push"] == "3000, no unit" && v["checks"][0]["results"].as_array().unwrap().is_empty(), "{v}");
    assert!(!page(JOINT).contains("3000 N"));
    // With its unit it is what the hand says.
    let j = judge(JOINT, &[("push", "3000 lbf")]);
    near(value(&j, "slip"), 1.2, 1e-6);
    assert_eq!(of(&j, SLIP).answer, Answer::Crossed);
    let (code, text) = check("nounit-joint-lbf", &with(JOINT, &[("push", "3000 lbf")]));
    assert!(code == 3 && line(&text, "1 Flange, safety factor, joint slip").starts_with("[fail]"), "{code} {text}");
}

#[test]
fn an_inch_press_fit_with_a_size_without_a_unit_is_not_checked() {
    let j = judge(&inch_fit(&[]), &[]);
    near(value(&j, "yield"), 36000. / 19031.25, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Crossed);
    let bare = judge(&inch_fit(&[("dd", "0.0015")]), &[]);
    refused(&bare, "Interference on the diameter");
    // Every one of them is named, not the first alone.
    let two = judge(&inch_fit(&[("dd", "0.0015"), ("l", "2")]), &[]);
    refused(&two, "Interference on the diameter");
    refused(&two, "Length of the fit");
    // A pound in another place of the sheet is enough, and so is a material without a unit in an inch sheet.
    refused(&judge(&with(FIT, &[("dd", "0.05"), ("ax", "40 lbf")]), &[]), "Interference on the diameter");
    refused(&judge(&inch_fit(&[("yield", "36")]), &[]), "Yield strength");
}

/// The limit alone has no unit: the results stay, and only that limit is not checked.
#[test]
fn a_limit_without_a_unit_in_an_inch_sheet_is_not_checked_alone() {
    let j = judge(&inch_fit(&[("limit yield", "1.5"), ("limit pressure", "20")]), &[]);
    not(&j, "Contact pressure", "\"20\" has no unit");
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
    let j = judge(&inch_fit(&[("limit yield", "1.5"), ("limit pressure", "20 ksi")]), &[]);
    assert_eq!(of(&j, "Contact pressure").answer, Answer::Held);
}

#[test]
fn a_tolerance_stack_with_inch_limits_takes_nothing_for_its_sizes() {
    let j = judge(STACK, &[]);
    refused(&j, "Housing");
    refused(&j, "has no unit");
    let (code, text) = check("nounit-stack", STACK);
    assert!(code == 5 && !text.contains("[pass]"), "{code} {text}");
    let inch = STACK.replace("| 2.56 | 0.004 | 0.004 |", "| 2.56 in | 0.004 in | 0.004 in |").replace("| 2.36 | 0.004 | 0.004 |", "| 2.36 in | 0.004 in | 0.004 in |");
    let (code, text) = check("nounit-stack-in", &inch);
    assert!(code == 3 && line(&text, "gap, largest gap, worst case").starts_with("[fail]"), "{code} {text}");
    // The other way round: the sizes in inches, and a limit without a unit.
    let j = judge(&inch, &[("limit most", "0.5")]);
    not(&j, "Gap, largest gap", "has no unit");
}

#[test]
fn a_sheet_that_states_no_unit_at_all_is_not_checked() {
    let none = with(FIT, &[("E", "210"), ("yield", "235"), ("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.05")]);
    refused(&judge(&none, &[]), "Diameter of the fit");
    assert_eq!(check("nounit-none", &none).0, 5);
    // A speed in rpm or a temperature says nothing about mm or inches.
    refused(&judge(&STACK.replace(" in\n", "\n"), &[("cold", "0 °C"), ("hot", "70 °C")]), "has no unit");
    // Saved again, the sheet states no more than before.
    let text = Sheet::read(none.as_bytes()).unwrap().to_text();
    assert!(text.contains("[dd] = 0.05\n") && text.contains("\nyield = 235\n"), "{text}");
    refused(&judge(&text, &[]), "Diameter of the fit");
}

/// A sheet that states its units once stays as it is. What was taken for the value without one is said.
#[test]
fn a_metric_sheet_with_one_value_without_a_unit_is_judged_and_says_what_was_taken() {
    let one = with(FIT, &[("dd", "0.05"), ("E", "210")]);
    let j = judge(&one, &[]);
    near(value(&j, "yield"), 235. / 183.75, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
    let (_, text) = check("nounit-metric", &one);
    assert!(line(&text, "[unit]").contains("Interference") && text.contains("taken as 0.05 mm") && text.contains("taken as 210 GPa"), "{text}");
    assert!(page(&one).contains("taken as 0.05 mm"));
    let (_, v) = json("nounit-metric-json", &one);
    assert!(v["checks"][0]["units_taken"].to_string().contains("0.05 mm"), "{v}");
    // Nothing is said of a sheet that has all its units, and of a 0.
    let (_, text) = check("nounit-all", &with(FIT, &[("ax", "0")]));
    assert!(!text.contains("[unit]"), "{text}");
}

/// Files that people have: a 0 without a unit in an inch sheet, the metric sample whose sizes have none, and a sheet of the window.
#[test]
fn good_files_stay_as_they_are() {
    // No load along the bolts, typed as 0: n_slip = 0.15 · 9000 · 0.75 / 750 = 1.35, and 0.15 · 9000 · 0.65 / 750 = 1.17 once
    // the metal has settled. That holds over 1.1 and is too close to call over 1.2. A press fit refuses a 0 (tests/press.rs).
    let j = judge(JOINT, &[("push", "3000 lbf"), ("pull", "0"), ("limit slip", "1.1")]);
    near(value(&j, "slip"), 1.35, 1e-6);
    assert_eq!(of(&j, SLIP).answer, Answer::Held);
    let j = judge(JOINT, &[("push", "3000 lbf"), ("pull", "0"), ("limit slip", "1.2")]);
    assert!(matches!(&of(&j, SLIP).answer, Answer::NotChecked(why) if why.contains("Embedding")), "{:?}", of(&j, SLIP).answer);
    let sample = include_str!("../samples/stack.check");
    let s = Sheet::read(sample.as_bytes()).unwrap();
    assert!(s.judge(0).refused.is_none() && s.judge(0).verdicts[0].answer == Answer::Held && s.to_text() == sample, "{}", s.to_text());
    // Typed in the window, where the unit stands beside the box: saved with it, also in a sheet with inches.
    let mut s = Sheet::read(inch_fit(&[]).as_bytes()).unwrap();
    s.checks[0].given.insert("dd", "0.03".into());
    s.made.density = "7.85".into();
    assert!(s.judge(0).refused.is_none());
    let text = s.to_text();
    assert!(text.contains("[dd] = 0.03 mm\n") && text.contains("\ndensity = 7.85 g/cm³\n"), "{text}");
    assert!(judge(&text, &[]).refused.is_none());
}

#[test]
fn a_value_without_a_unit_gets_none_when_the_sheet_is_saved_and_is_answered_by_typing_it() {
    let mut s = Sheet::read(JOINT.as_bytes()).unwrap();
    let text = s.to_text();
    assert!(text.contains("[push] = 3000\n"), "{text}");
    refused(&judge(&text, &[]), "has no unit");
    s.checks[0].given.insert("push", "3000 lbf".into());
    assert_eq!(of(&s.judge(0), SLIP).answer, Answer::Crossed);
}

#[test]
fn two_sheets_are_not_told_apart_by_a_unit_that_nobody_wrote() {
    let d = Room::new("nounit-again");
    let (a, b) = (d.write("a.check", JOINT), d.write("b.check", with(JOINT, &[("push", "3000 lbf")])));
    let (code, text) = statics(&["again", &a, &b]);
    assert!(code == 3 && text.contains("from \"3000, no unit\" to \"3000 lbf\"") && !text.contains("3000 N"), "{code} {text}");
    let (code, text) = statics(&["again", &b, &a]);
    assert!(code == 5, "{code} {text}");
}

/// The commands that take a load, a stress or a length as a word. One with an inch or a pound unit and one without any is a slip.
#[test]
fn a_command_with_an_inch_unit_takes_nothing_for_the_other_value() {
    let d = Room::new("nounit-words");
    // 50.8 mm H7/g6 has at least 0.010 mm. 0.001 in is 0.0254 mm, so read as 0.001 mm it passes and as inches it does not.
    let (code, text) = statics(&["fit", "2 in", "H7/g6", "--least", "0.001"]);
    assert!(code == 2 && text.contains("has no unit"), "{code} {text}");
    assert_eq!(statics(&["fit", "2 in", "H7/g6", "--least", "0.001 in"]).0, 3);
    assert_eq!(statics(&["fit", "2 in", "H7/g6", "--least", "0"]).0, 0);
    assert_eq!(statics(&["fit", "50", "H7/g6", "--least", "0.001"]).0, 0);

    // grms = 7.9266 g (tests/random.rs). At 2 ksi per g three sigma is 47.56 ksi, over 36 ksi. With 2 read as 2 MPa it is 47.56 MPa, under
    // 36 ksi = 248 MPa: a pass that is none.
    let s = d.write("s.csv", "frequency,asd\n20,0.04\n2000,0.04\nend of the spectrum\n");
    let random = |spg: &str, allow: &str| statics(&["random", &s, "--fn", "100", "--q", "10", "--stress-per-g", spg, "--allowable", allow]);
    let (code, text) = random("0.2 ksi", "36");
    assert!(code == 2 && text.contains("--allowable") && text.contains("has no unit"), "{code} {text}");
    let (code, text) = random("2", "36 ksi");
    assert!(code == 2 && text.contains("--stress-per-g"), "{code} {text}");
    assert_eq!(random("2", "60").0, 0);
    assert_eq!(random("2 MPa", "60").0, 0);

    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bearing-list.csv");
    let bearing = |fr: &str, fa: &str| statics(&["bearing", "--list", list, "--radial", fr, "--axial", fa, "--speed", "800", "--life", "20000"]);
    let (code, text) = bearing("800 lbf", "250");
    assert!(code == 2 && text.contains("--axial") && text.contains("has no unit"), "{code} {text}");
    assert_ne!(bearing("800 lbf", "0").0, 2);
    assert_ne!(bearing("3500", "1 kN").0, 2);

    let disc = |unit: &str, strength: &str| {
        let f = d.write("a.disc", format!("Statics disc 1\ntitle = test disc\nunit = {unit}\ndensity = 7800 kg/m3\nbore = solid\nspeed = 10000 rpm\noverspeed = 12000 rpm\nstrength = {strength}\nutilisation = 0.85\nprofile: 0 | 1\nprofile: 8 | 1\nend of the disc\n"));
        statics(&["disc", &f])
    };
    let (code, text) = disc("in", "130");
    assert!(code == 2 && text.contains("strength") && text.contains("has no unit"), "{code} {text}");
    assert_ne!(disc("in", "130 ksi").0, 2);
    assert_ne!(disc("mm", "900").0, 2);
}

/// The fit in mm with no unit in the file at all.
fn no_units() -> String {
    with(FIT, &[("E", "210"), ("yield", "235"), ("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.05")])
}

fn how_often(text: &str, what: &str) -> usize {
    text.matches(what).count()
}

/// The window: one box typed, or a steel picked from the list, says nothing about the numbers that the file left without a unit. What is saved then
/// says no more than the file did.
#[test]
fn a_value_that_is_typed_or_picked_in_the_window_settles_no_other() {
    let read = |t: &str| Sheet::read(t.as_bytes()).unwrap();
    let mut s = read(&no_units());
    s.checks[0].given.insert("ax", "10".into());
    refused(&s.judge(0), "Diameter of the fit");
    s.made = Made::known(0);
    refused(&s.judge(0), "Diameter of the fit");
    let text = s.to_text();
    assert!(text.contains("[dd] = 0.05\n") && text.contains("[d] = 50\n") && text.contains("[ax] = 10 N\n") && text.contains("\nE = 210 GPa\n"), "{text}");
    // Opened again, the 10 N and the 210 GPa of the window stand in the file, and still they settle nothing. Also after one more round.
    refused(&judge(&text, &[]), "Diameter of the fit");
    refused(&judge(&read(&text).to_text(), &[]), "Interference on the diameter");
    let mut s = read(&text);
    s.checks[0].given.insert("l", "60 mm".into());
    refused(&judge(&s.to_text(), &[]), "Interference on the diameter");
    // With a unit behind each of them, and the steel of the hand calculation, it is a sheet like any other: 1.2789 over 1.1.
    s.made = read(FIT).made;
    for (k, v) in [("d", "50 mm"), ("od", "100 mm"), ("dd", "0.05 mm"), ("ax", "")] {
        s.checks[0].given.insert(k, v.into());
    }
    let text = s.to_text();
    assert!(!text.contains("\nunits ="), "{text}");
    let j = judge(&text, &[]);
    near(value(&j, "yield"), 235. / 183.75, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
}

/// The same for a stack without limits, whose sizes the window saves as they were typed.
#[test]
fn a_stack_of_unknown_units_is_not_settled_by_opening_and_saving_it() {
    let bare: String = STACK.lines().filter(|l| !l.contains("[limit ")).map(|l| format!("{l}\n")).collect();
    refused(&judge(&bare, &[]), "Housing");
    let mut s = Sheet::read(bare.as_bytes()).unwrap();
    s.checks[0].limits.insert("most", "0.5 mm".into());
    refused(&s.judge(0), "Housing");
    refused(&judge(&s.to_text(), &[]), "Housing");
}

/// One line for the whole sheet says that every number without a unit is in the metric unit of its box.
#[test]
fn a_line_for_the_whole_sheet_states_its_units() {
    let of_it = |v: &str| no_units().replace("\nmaterial =", &format!("\nunits = {v}\nmaterial ="));
    let metric = of_it("metric");
    let j = judge(&metric, &[]);
    near(value(&j, "yield"), 235. / 183.75, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
    // It is said once, and not for each of the six values.
    let (_, text) = check("nounit-line", &metric);
    assert!(how_often(&text, "[unit]") == 1 && line(&text, "[unit]").contains("units = metric"), "{text}");
    assert!(Sheet::read(metric.as_bytes()).unwrap().to_text().contains("\nunits = metric\n"));
    // The answer names the line, and another word in it is no answer.
    refused(&judge(&no_units(), &[]), "units = metric");
    assert!(Sheet::read(of_it("inch").as_bytes()).unwrap_err().contains("enter metric"));
}

/// A metric unit speaks for the values of its own kind. A listed steel in GPa and a load in kN say nothing about a length.
#[test]
fn a_metric_unit_of_another_kind_settles_nothing() {
    let sizes = [("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.05")];
    let j = judge(FIT, &sizes);
    refused(&j, "Interference on the diameter");
    refused(&judge(FIT, &[&sizes[..], &[("ax", "1 kN"), ("density", "7.85 g/cm³")]].concat()), "Interference on the diameter");
    // And the lengths say nothing about a load.
    refused(&judge(FIT, &[("ax", "3000")]), "\"3000\" has no unit");
    // Beside another load with a unit it is clear: a torque box in N·m is none, a force in kN is one.
    assert!(judge(FIT, &[("ax", "3000"), ("limit push", "15 kN")]).refused.is_none());
}

/// Sheets that Statics saved itself. Before 0.1.10 it wrote a unit behind each number of a box, and the material and the sizes of a stack as they were
/// typed, beside the words GPa, MPa, g/cm³ and mm. They are read as they were meant, and it is said once.
///
/// The sample by hand: d = 12, D = 30 mm, 0.012 mm, E = 210 GPa. (6.25 + 1) / (6.25 - 1) = 1.380952, p = 210000 · 0.006 / (6 · 2.380952) = 88.2 MPa,
/// von Mises 88.2 · √(1.380952² + 1.380952 + 1) = 182.640 MPa, n = 235 / 182.640 = 1.28669, over the limit of 1.2.
#[test]
fn an_older_sheet_of_the_window_is_read_as_it_was_meant() {
    let old = with(include_str!("../samples/press.check"), &[("E", "210"), ("yield", "235"), ("density", "7.85")]);
    let j = judge(&old, &[]);
    near(value(&j, "yield"), 1.286_687, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
    let (_, text) = check("nounit-old", &old);
    assert!(how_often(&text, "[unit]") == 1 && line(&text, "[unit]").contains("saved by Statics"), "{text}");
    // One number of a box without its unit was written by a hand, and the sheet is then not one of the window.
    refused(&judge(&old, &[("dd", "0.012")]), "Interference on the diameter");
    // One limit in pounds, and nobody can say what the material beside it was meant in.
    refused(&judge(&old, &[("limit push", "3000 lbf")]), "Yield strength");
    // 30 - 10 - 9.5 - 10 = 0.5 mm, without a limit and without a temperature.
    let stack = with(include_str!("../samples/stack.check"), &[("limit least", ""), ("limit most", "")]);
    let j = judge(&stack, &[]);
    near(value(&j, "nominal"), 0.5e-3, 1e-9);
    let s = Sheet::read(stack.as_bytes()).unwrap();
    assert!(s.to_text().contains("| 9.5 | 0.05 | 0.05 |") && s.units_taken(0).len() == 1, "{}", s.to_text());
    // With limits in inches nobody can say what the sizes beside them were meant in.
    refused(&judge(&stack, &[("limit most", "0.02 in")]), "Housing");
}

/// A shelf in inches in the form of the window: every line that it writes, and a unit behind each number of a box.
const SHELF: &str = "Statics check sheet 1

title = shelf
company =
by = me
material = A36
source = cert 1
E = 29000 ksi
yield = 36 ksi
density = 0.284 lb/in^3
poisson = 0.29
the same every way = yes

[Beam]
name = Shelf
from = drawing 3
Supports and load [how] = Simply supported, load at midspan
Length [l] = 40 in
Total load [f] = 2 lbf
Cross section [section] = Rectangular bar
Width [b] = 1.5 in
Height, in the bending direction [h] = 0.25 in
Self-weight [weight] = Do not allow for it: already in the load, or the beam is vertical
Mass that it carries [kg] = 0 kg
Load type [change] = Steady
Safety factor, yield (min) [limit yield] =
Deflection (max) [limit bend] =
Max bending stress (max) [limit stress] =
Natural frequency with the mass that it carries (min) [limit shakes] = 10 Hz

end of the sheet
";

/// The form of the window alone does not make a sheet metric. With one value in inches or pounds in it, its numbers without a unit are not taken.
///
/// The shelf by hand: I = 1.5 · 0.25³ / 12 = 0.001953125 in⁴, E·I = 56640.6 lbf·in², A = 0.375 in², and a density of 0.284 lb/in³:
/// f = π / (2 · 40²) · √(56640.6 · 386.089 / (0.284 · 0.375)) = 14.068 Hz, under 40 Hz. Read as 0.284 g/cm³ it is 74.01 Hz: a pass that is none.
#[test]
fn an_inch_sheet_in_the_form_of_the_window_takes_nothing_for_its_material() {
    const F: &str = "Natural frequency";
    let bare = with(SHELF, &[("density", "0.284"), ("limit shakes", "40 Hz")]);
    not(&judge(&bare, &[]), F, "density of the material");
    let (code, text) = check("nounit-shelf", &bare);
    assert!(code == 5 && line(&text, "[unit]").contains("Density: \"0.284\" has no unit"), "{code} {text}");
    // Saved again, no unit stands behind it that nobody wrote.
    let saved = Sheet::read(bare.as_bytes()).unwrap().to_text();
    assert!(saved.contains("\ndensity = 0.284\n") && saved.contains("\nunits = not stated\n"), "{saved}");
    refused(&judge(SHELF, &[("yield", "36")]), "Yield strength");
    // Boxes in mm and N beside a material in ksi are no better.
    let mm = [("l", "1016 mm"), ("f", "9 N"), ("b", "38.1 mm"), ("h", "6.35 mm"), ("limit shakes", "40 Hz"), ("density", "0.284")];
    not(&judge(SHELF, &mm), F, "density of the material");
    // The good file has each of its units.
    let j = judge(SHELF, &[]);
    near(value(&j, "shakes"), 14.068, 1e-3);
    assert_eq!(of(&j, F).answer, Answer::Held);
    assert_eq!(of(&judge(SHELF, &[("limit shakes", "40 Hz")]), F).answer, Answer::Crossed);
}

/// The sizes of a stack are the same: one of them in inches, and the others beside it say nothing. By hand: 1.1811 in = 30 mm, so the gap is
/// 30 - 10 - 9.5 - 10 = 0.5 mm. Its largest is 0.5 + 0.01 + 0.12 + 0.05 + 0.12 = 0.8 mm with ±0.01 read as mm, under the 0.9 mm allowed, and
/// 0.5 + 0.254 + 0.29 = 1.044 mm with ±0.01 in: a pass that is none.
#[test]
fn a_stack_with_one_size_in_inches_takes_nothing_for_the_others() {
    let sample = include_str!("../samples/stack.check");
    let mixed = sample.replace("| 30 | 0.2 | 0 |", "| 1.1811 in | 0.01 | 0.01 |");
    assert_ne!(mixed, sample);
    let j = judge(&mixed, &[]);
    refused(&j, "Housing");
    refused(&j, "Spacer");
    // A stack in mm beside a material in ksi that it does not need: the window saves its sizes with their unit, so it opens as it was.
    let mut s = Sheet::read(sample.as_bytes()).unwrap();
    s.made.e = "29000 ksi".into();
    let text = s.to_text();
    assert!(text.contains("| 9.5 mm | 0.05 mm | 0.05 mm |"), "{text}");
    let (j, before) = (judge(&text, &[]), judge(sample, &[]));
    let answers = |j: &Judged| j.verdicts.iter().map(|v| v.answer.clone()).collect::<Vec<_>>();
    assert!(j.refused.is_none() && answers(&j) == answers(&before) && answers(&j)[0] == Answer::Held, "{:?}", j.verdicts);
}

/// A thread such as 5/16-18 UNC is a name and no value in inches. An older sheet with its loads and sizes in N and mm stays as it was meant.
///
/// The arm by hand: M = 590 · 600 = 354000 N·mm, I = (30 · 50³ - 24 · 44³) / 12 = 142132 mm⁴, stress 354000 · 25 / 142132 = 62.266 MPa and
/// n = 235 / 62.266 = 3.7741, over the limit of 2.
#[test]
fn an_older_metric_sheet_with_an_inch_thread_is_read_as_it_was_meant() {
    let old = with(include_str!("../samples/arm.check"), &[("E", "210"), ("yield", "235"), ("density", "7.85"), ("thread", "5/16-18 UNC"), ("class", "SAE J429 grade 5")]);
    let j = judge(&old, &[]);
    near(value(&j, "yield"), 3.7741, 1e-3);
    assert_eq!(of(&j, YIELD).answer, Answer::Held);
    // The same sheet with one load in pounds is not clear.
    refused(&judge(&old, &[("pull", "660 lbf")]), "Yield strength");
}

#[test]
fn an_inch_unit_in_another_spelling_is_one_too() {
    for v in ["40 lbs", "40 LBF", "40 pounds", "2 inches", "2 inch"] {
        assert!(inch(v), "{v}");
        refused(&judge(FIT, &[("dd", "0.05"), ("ax", v)]), "Interference on the diameter");
    }
    assert!(inch("36 KSI") && inch("0.5 In") && inch("70 °F"));
    for v in ["5 kN", "3 min", "70 °C", "210 GPa", "12 µm/m/K", "1450 rpm"] {
        assert!(!inch(v), "{v}");
    }
}

/// A stack with temperatures states a unit, but none of a length.
#[test]
fn a_sheet_with_only_temperatures_is_not_told_that_it_has_no_unit() {
    let warm = STACK.replace(" in\n", "\n").replace("Size 1 [", "x [cold] = -20 °C\nx [hot] = 80 °C\nSize 1 [");
    let j = judge(&warm, &[]);
    refused(&j, "no other value of the sheet has a metric unit that goes with");
    assert!(!j.refused.unwrap().contains("states no unit"));
}

/// The density of a press fit is only for its mass, which it does not have. One without a unit holds back what needs it, and no more.
#[test]
fn a_density_without_a_unit_holds_back_only_what_needs_it() {
    let text = inch_fit(&[("density", "0.284")]);
    let j = judge(&text, &[]);
    near(value(&j, "yield"), 36000. / 19031.25, 1e-6);
    assert_eq!(of(&j, YIELD).answer, Answer::Crossed);
    let (code, out) = check("nounit-density", &text);
    assert!(code == 3 && line(&out, "[unit]").contains("Density: \"0.284\" has no unit"), "{code} {out}");
    // A beam has its mass from it: no mass, and the rest stays. Without the line for the company it is not a sheet that the window saved.
    let beam = with(&include_str!("../samples/arm.check").replace("\ncompany =\n", "\n"), &[("density", "7.85"), ("weight", "Do not allow for it: already in the load, or the beam is vertical")]);
    let j = judge(&with(&beam, &[("b", "1.25 in")]), &[]);
    assert!(j.refused.is_none() && j.outs.iter().any(|o| o.id == "yield") && j.outs.iter().all(|o| o.id != "mass"), "{j:?}");
}

/// The bore is asked for in mm, also beside loads in pounds: a bearing with an inch load and a metric bore is the usual one.
#[test]
fn a_bearing_takes_its_bore_in_mm_as_its_usage_says() {
    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/bearing-list.csv");
    let run = |fa: &str| statics(&["bearing", "--list", list, "--radial", "800 lbf", "--axial", fa, "--speed", "800", "--life", "20000", "--bore", "40"]);
    assert_ne!(run("0").0, 2, "{}", run("0").1);
    assert_eq!(run("250").0, 2);
    let (_, usage) = statics(&["bearing", "--list", list]);
    assert!(usage.contains("the bore in mm") && usage.contains("each load needs its unit"), "{usage}");
    // The fit reads a clearance beside a size in inches only with its unit, and says so.
    assert!(statics::fit::USAGE.contains("When one of them is in inches, each needs its unit."), "{}", statics::fit::USAGE);
    let (_, usage) = statics(&["fit", "--help"]);
    assert!(usage.contains("--least CLEARANCE") && !usage.contains("MM"), "{usage}");
}
