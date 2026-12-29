//! Growth with temperature in the tolerance stack, by hand from α·L·ΔT (Sandia SAND2008-0371, equation 29) and the expansions in the list
//! of materials: steel S235 12.0 and aluminum 6061-T6 23.6 µm/m/K. The sizes hold at 20 °C.
mod common;

use common::TempDir;
use quarter_report::Answer;
use statics::sheet::{Check, Judged, Now, Sheet, STACK};
use statics::stack::Row;

const STEEL: &str = "Steel S235";
const ALU: &str = "Aluminum 6061-T6";

fn row(name: &str, nominal: &str, dir: &str, grows: &str, at: &str) -> Row {
    Row { name: name.into(), nominal: nominal.into(), plus: "0.1".into(), minus: "0.1".into(), dir: dir.into(), grows: grows.into(), at: at.into() }
}

/// A housing of 65 mm opens the gap and a part of 60 mm closes it, both ± 0.1: 5 mm, 4.8 to 5.2 at worst.
fn sheet(rows: Vec<Row>, cold: &str, hot: &str, least: &str, most: &str) -> Sheet {
    let mut c = Check::new(STACK);
    c.chain = rows;
    [("gap", "Gap"), ("cold", cold), ("hot", hot)].into_iter().for_each(|(k, v)| { c.given.insert(k, v.into()); });
    [("least", least), ("most", most)].into_iter().for_each(|(k, v)| { c.limits.insert(k, v.into()); });
    Sheet { checks: vec![c], ..Sheet::default() }
}

fn two(housing: &str, part: &str) -> Vec<Row> {
    vec![row("Housing", "65", "+1", housing, ""), row("Part", "60", "-1", part, "")]
}

#[track_caller]
fn near(j: &Judged, id: &str, want: f64) {
    let got = j.outs.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no result {id}")).value * 1e3;
    assert!((got - want).abs() < 1e-9, "{id}: {got} not {want}");
}

/// From 0 to 70 °C. Cold, -20 K: the housing 12e-6·65·20 = 0.0156 shorter and the part 23.6e-6·60·20 = 0.02832, so the gap is 0.01272 larger.
/// Hot, +50 K: 0.039 and 0.0708 longer, so the gap is 0.0318 smaller.
#[test]
fn the_gap_moves_by_what_the_parts_grow() {
    let of = |least: &str, most: &str| sheet(two(STEEL, ALU), "0", "70 °C", least, most).judge(0);
    let j = of("4.75", "5.23");
    for (id, want) in [("nominal", 5.), ("worst_least", 4.8), ("worst_most", 5.2), ("cold_moves", 0.01272), ("cold_least", 4.81272), ("cold_most", 5.21272), ("hot_moves", -0.0318), ("hot_least", 4.7682), ("hot_most", 5.1682)] {
        near(&j, id, want);
    }
    assert!(j.verdicts.len() == 2 && j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // Each limit is held against the state that is worst for it, and it is said which.
    assert!(j.verdicts[0].found.ends_with("at the highest temperature") && j.verdicts[1].found.ends_with("at the lowest temperature"), "{:?}", j.verdicts);
    // 4.78 and 5.20 hold at 20 °C, and not at 70 and at 0 °C.
    let j = of("4.78", "5.2");
    assert!(j.verdicts.iter().all(|v| v.answer == Answer::Crossed), "{:?}", j.verdicts);
    assert!((j.verdicts[0].value.unwrap() - 4.7682).abs() < 1e-9 && (j.verdicts[1].value.unwrap() - 5.21272).abs() < 1e-9);
    let plain = sheet(two("", ""), "", "", "4.78", "5.2").judge(0);
    assert!(plain.verdicts.iter().all(|v| v.answer == Answer::Held) && plain.outs.len() == 5 && plain.verdicts[0].found == "4.8 mm", "{:?}", plain.verdicts);
    // A gap that is too small at 20 °C is too small, also when it is larger at the temperatures that were entered.
    assert_eq!(sheet(two(STEEL, ALU), "0", "10", "4.803", "").judge(0).verdicts[0].answer, Answer::Crossed);
}

/// The listed expansions are typical values. 5 % of 0.039 and of 0.0708 are 0.00549 mm: nearer to the limit than that nothing is called, on either side. A
/// value that a person enters is taken as it is, and what two parts of one material take from each other is no doubt.
#[test]
fn a_result_within_the_doubt_of_a_listed_expansion_is_not_called() {
    let of = |rows: Vec<Row>, least: &str| sheet(rows, "20", "70", least, "").judge(0).verdicts[0].answer.clone();
    for (least, want) in [("4.762", "PASS"), ("4.7645", "Not checked"), ("4.7682", "Not checked"), ("4.7720", "Not checked"), ("4.775", "FAIL")] {
        let a = of(two(STEEL, ALU), least);
        assert_eq!(a.word(), want, "{least}: {a:?}");
        assert!(want != "Not checked" || a.why().contains("typical values") && a.why().contains("5 %"), "{a:?}");
    }
    assert_eq!(of(two("12 µm/m/K", "23.6 ppm/K"), "4.7681"), Answer::Held);
    assert_eq!(of(two("12 µm/m/K", "23.6 ppm/K"), "4.7683"), Answer::Crossed);
    // All of steel: 12e-6·5·50 = 0.003 more gap, with 0.00015 of doubt. The 20 °C is the worst then, and has none.
    assert_eq!(of(two(STEEL, STEEL), "4.8"), Answer::Held);
}

/// A part that is warmer than the rest: 20 to 90 °C, while the housing goes from 0 to 70. Hot the part has 23.6e-6·60·70 = 0.09912, so 5 + 0.039 - 0.09912.
/// The part goes by itself: it can be at 90 °C while the housing is still at 0, and at 20 °C while the housing is at 70.
#[test]
fn a_part_with_temperatures_of_its_own() {
    let mut rows = two(STEEL, ALU);
    rows[1].at = "20..90 °C".into();
    let j = sheet(rows.clone(), "0", "70", "4", "").judge(0);
    near(&j, "hot_least", 4.93988 - 0.2);
    near(&j, "cold_least", 5. - 0.0156 - 0.09912 - 0.2);
    near(&j, "cold_most", 5. - 0.0156 + 0.2);
    near(&j, "hot_most", 5. + 0.039 + 0.2);
    near(&j, "hot_moves", 0.039 - 0.09912);
    near(&j, "hot_moves_most", 0.039);
    // Each with its own needs none for the stack. There are no two ends then, only the worst mix for each limit.
    rows[0].at = "0..70".into();
    let j = sheet(rows, "", "", "4", "").judge(0);
    near(&j, "own_least", 5. - 0.0156 - 0.09912 - 0.2);
    near(&j, "own_most", 5.239);
    assert!(j.outs.iter().all(|o| !o.id.starts_with("cold") && !o.id.starts_with("hot")), "{:?}", j.outs);
}

/// The worst gap can lie where one part is hot and the other cold. With all at their lowest it is 5.1844 mm and with all at their highest 5.13988, at 20 °C
/// 5.2, and with the housing at 70 and the part at 20 °C 5.2 + 12e-6·65·50 = 5.239 mm.
#[test]
fn the_worst_gap_of_parts_that_heat_differently_is_a_mix() {
    let mut rows = two(STEEL, "23.6 µm/m/K");
    rows[1].at = "20..90 °C".into();
    let most = |rows: &[Row], limit: &str| sheet(rows.to_vec(), "0", "70", "", limit).judge(0).verdicts[0].clone();
    let v = most(&rows, "5.22");
    assert!(v.answer == Answer::Crossed && (v.value.unwrap() - 5.239).abs() < 1e-9 && v.found.contains("own temperatures at their worst"), "{v:?}");
    assert_eq!(most(&rows, "5.25").answer, Answer::Held);
    // The other end: the housing at 0 and the part at 90 °C, 4.8 - 0.0156 - 0.09912 = 4.68528.
    let least = |limit: &str| sheet(rows.clone(), "0", "70", limit, "").judge(0).verdicts[0].answer.clone();
    assert_eq!((least("4.7"), least("4.67")), (Answer::Crossed, Answer::Held));
    // Both at the temperatures of the stack go together, and never come to more than 5.21272.
    let together = most(&two(STEEL, "23.6 µm/m/K"), "5.22");
    assert!(together.answer == Answer::Held && (together.value.unwrap() - 5.21272).abs() < 1e-9, "{together:?}");
}

/// Two parts of 100 and 99.5 mm, ± 0.05, both from 20 to 90 °C while the stack goes from 0 to 70. The gap is 0.5, 0.6 at worst. One hot and one cold, it
/// grows by 23.6e-6·100·70 = 0.1652 to 0.7652. Always equally warm, by 23.6e-6·0.5·70 = 0.000826 to 0.600826.
#[test]
fn sizes_of_one_group_are_warm_together() {
    let of = |at: [&str; 2], least: &str, most: &str| {
        let mut rows = vec![row("Shaft", "100", "+1", "23.6 µm/m/K", at[0]), row("Sleeve", "99.5", "-1", "23.6 µm/m/K", at[1])];
        rows.iter_mut().for_each(|r| (r.plus, r.minus) = ("0.05".into(), "0.05".into()));
        sheet(rows, "0", "70", least, most).judge(0)
    };
    let said = |j: &Judged, what: &str| j.notes.said.iter().any(|s| s.contains(what));
    // Without a mark they are taken apart, and it is said, with the way to change it.
    let j = of(["20..90 °C", "20..90 °C"], "", "0.61");
    near(&j, "own_most", 0.7652);
    assert_eq!(j.verdicts[0].answer, Answer::Crossed);
    assert!(said(&j, "with the same temperatures of their own are taken apart") && said(&j, "group A") && !said(&j, "Shaft, Sleeve"), "{:?}", j.notes.said);
    // Two groups are apart too.
    assert_eq!(of(["20..90 °C, group A", "20..90 °C, group B"], "", "0.61").verdicts[0].answer, Answer::Crossed);
    for at in [["20..90 °C, group A", "20..90 °C, group A"], ["20..90 °C group hot end", "20 .. 90, Group Hot End"]] {
        let j = of(at, "", "0.61");
        near(&j, "own_most", 0.600826);
        near(&j, "own_least", 0.4);
        assert!(j.verdicts[0].answer == Answer::Held && said(&j, "Shaft, Sleeve"), "{:?} {:?}", j.verdicts, j.notes.said);
        // The growth of the difference still counts, on both sides.
        assert_eq!(of(at, "", "0.6005").verdicts[0].answer, Answer::Crossed);
    }
    for (at, why) in [(["20..90 °C, group A", "20..80 °C, group A"], "have different temperatures"), (["20..90 °C, group", "20..90 °C"], "a name for its group"), (["group A", "20..90 °C, group A"], "as in 20..90")] {
        let j = of(at, "", "9");
        assert!(j.outs.is_empty() && j.verdicts[0].answer.why().contains(why), "{why}: {:?}", j.verdicts);
    }
}

/// A group of steel and aluminum that takes nearly all of its growth from itself: 12e-6·117·100 = 0.1404 and 23.6e-6·60·100 = 0.1416. The largest gap is
/// at 20 °C, 57.2 mm with no doubt. At 120 °C it is 0.0012 less, but 5 % of both parts is 0.0141, so it may be 57.2129.
#[test]
fn a_group_keeps_the_doubt_of_both_its_materials() {
    let of = |most: &str| {
        let rows = vec![row("Housing", "117", "+1", STEEL, "20..120 °C, group A"), row("Part", "60", "-1", ALU, "20..120 °C, group A")];
        sheet(rows, "", "", "", most).judge(0).verdicts[0].answer.clone()
    };
    for (most, want) in [("57.205", "Not checked"), ("57.22", "PASS"), ("57.18", "FAIL")] {
        assert_eq!(of(most).word(), want, "{most}: {:?}", of(most));
    }
}

/// Nothing is guessed: a size without its expansion would stand still, and the gap would be wrong in silence.
#[test]
fn what_is_missing_or_wrong_is_not_checked_with_the_reason() {
    let own = |at: &str| { let mut r = two(STEEL, ALU); r[1].at = at.into(); r };
    for (rows, cold, hot, why) in [
        (two(STEEL, ""), "0", "70", "Size 2 (Part): enter its material"),
        (two(STEEL, ALU), "", "", "enter the lowest and the highest temperature"),
        (two(STEEL, ALU), "0", "", "Enter the lowest and the highest temperature"),
        (two(STEEL, ALU), "70", "0", "above the highest"),
        (two(STEEL, ALU), "32 °F", "158 °F", "not read here"),
        (two(STEEL, ALU), "-300", "70", "-273.15"),
        (two(STEEL, ALU), "cold", "70", "does not begin with a number"),
        (two(STEEL, "Unobtainium"), "0", "70", "not in the list"),
        (two(STEEL, "23.6e-6"), "0", "70", "does not fit a solid"),
        (two(STEEL, "12 MPa"), "0", "70", "expansion with heat"),
        (two(STEEL, ALU), "0", "400", "used from -60 to 150"),
        (own("60"), "0", "70", "as in 20..90"),
        (own("20...90"), "0", "70", "as in 20..90"),
        (own("90..20"), "0", "70", "above the highest"),
    ] {
        let j = sheet(rows, cold, hot, "1", "9").judge(0);
        assert!(j.outs.is_empty() && j.verdicts.len() == 1 && j.verdicts[0].answer.why().contains(why), "{why}: {:?}", j.verdicts);
        assert_eq!(j.verdicts[0].answer.word(), "Not checked");
    }
    // A size that says it does not grow, and one of no length, are fine. Beyond the list a value of the person counts.
    let mut rows = two(STEEL, "0");
    rows.push(row("Position", "0", "+1", "", ""));
    near(&sheet(rows, "0", "70", "1", "9").judge(0), "hot_moves", 0.039);
    near(&sheet(two("13.5 µm/m/K", "0"), "20", "420", "1", "9").judge(0), "hot_moves", 0.351);
}

#[test]
fn the_file_the_report_and_the_json_carry_the_temperatures() {
    let mut rows = two(STEEL, "23.6 µm/m/K");
    rows[1].at = "20..90 °C, group A".into();
    let grouped = sheet(rows.clone(), "0", "70", "4", "4.9");
    assert_eq!(Sheet::read(grouped.to_text().as_bytes()).unwrap().checks[0].chain, grouped.checks[0].chain);
    rows[1].at = "20..90 °C".into();
    let s = sheet(rows, "0", "70", "4", "4.9");
    let text = s.to_text();
    assert!(text.contains("[cold] = 0 °C") && text.contains("| 23.6 µm/m/K | 20..90 °C"), "{text}");
    let back = Sheet::read(text.as_bytes()).unwrap();
    assert!(back.checks[0].chain == s.checks[0].chain && back.to_text() == text, "{}", back.to_text());
    assert!(!sheet(two("", ""), "", "", "1", "9").to_text().contains("emperature"));
    let e = Sheet::read(text.replace(" | 20..90 °C", "").as_bytes()).unwrap_err();
    assert!(e.contains("two more"), "{e}");
    let r = s.report(&Now::None, None);
    let page = quarter_report::page::page(&r);
    for want in ["Highest temperature", "70 °C", "Material or expansion", "as the stack", "Change of the gap at the lowest temperature", "Growth with temperature from 20 °C"] {
        assert!(page.contains(want), "the page lacks {want}");
    }
    // The limit is of the state that was worst. The part has temperatures of its own, so the smallest gap is with a cold housing and a hot part, 4.68528,
    // and the largest with a hot housing and a cold part, 5.239.
    let v = s.json(&r);
    assert!(v["limits"][0]["id"] == "cold_least" && v["limits"][1]["id"] == "hot_most", "{}", v["limits"]);
}

/// The sample by hand: the aluminum grows 23.6e-6·100·60 = 0.1416 and the steel 12e-6·99.6·60 = 0.071712, so 0.5 becomes 0.569888 mm, over 0.55. At -20 °C
/// the 0.3 becomes 0.253408, over 0.2.
#[test]
fn the_sample_holds_at_20_degrees_and_fails_when_warm() {
    let text = include_str!("../samples/stack-temperature.check");
    let s = Sheet::read(text.as_bytes()).unwrap();
    let j = s.judge(0);
    near(&j, "worst_most", 0.5);
    near(&j, "hot_most", 0.569888);
    near(&j, "cold_least", 0.253408);
    assert_eq!(j.verdicts.iter().map(|v| v.answer.word()).collect::<Vec<_>>(), ["PASS", "FAIL"]);
    let d = TempDir::new("stack-heat");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(d.write("warm.check", text)).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.code() == Some(3) && out.contains("at the highest temperature") && out.contains("[contribution]"), "{out}");
}
