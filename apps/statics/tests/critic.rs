//! What an independent critic found on 15 December 2026, each with the case that showed it. All of them said Held, or a
//! number, that did not stand.

use std::path::PathBuf;
use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{keep, with_end, Check, Made, Now, Sheet, KNOWN};
use statics::sums::MATERIALS;

fn sheet(kind: &'static str, given: &[(&'static str, &str)], limit: (&'static str, &str)) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert(limit.0, limit.1.into());
    // Typed, so that it goes with every thickness.
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "Critic".into(), made, checks: vec![c], ..Sheet::default() }
}

fn answer(s: &Sheet) -> Answer {
    s.judge(0).verdicts[0].answer.clone()
}

#[track_caller]
fn not(a: &Answer, why: &str) {
    assert!(matches!(a, Answer::NotChecked(w) if w.contains(why)), "{a:?} does not say \"{why}\"");
}

const M8: [(&str, &str); 10] = [("thread", "7"), ("class", "0"), ("n", "2"), ("torque", "22"), ("pull", "2950"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")];

/// M8 8.8, 22 N·m: 1.17 by tension alone. With the twist that tightening leaves, σ = 496 and τ = 184 MPa make 590 MPa and
/// a factor of 0.98.
#[test]
fn critic_01_the_twist_of_tightening_is_said_and_keeps_a_near_limit_open() {
    let s = sheet("bolt", &M8, ("proof", "1.1"));
    not(&answer(&s), "Torsion left in the bolt");
    let j = s.judge(0);
    assert!((j.verdicts[0].value.unwrap() - 1.169).abs() < 1e-3 && j.verdicts[0].what.contains("tension only"), "{:?}", j.verdicts);
    let (part, _) = j.notes.doubt("proof").unwrap();
    assert!((1.169 * (1. - part) - 0.983).abs() < 0.01, "{part}");
    assert!(s.checks[0].sum().leaves_out.iter().any(|l| l.contains("Torsion")));
    not(&answer(&sheet("bolt", &M8, ("proof", "0.95"))), "below 1 with the neglected effects");
    assert_eq!(answer(&sheet("bolt", &M8, ("proof", "1.5"))), Answer::Crossed);
}

/// A box of 200 x 40 x 8 mm, 400 mm long, 15 kN at its end: 140 MPa on paper. EN 1993-1-5 gives β = 0.59 for its wide
/// flange, so 237 MPa at the webs; an energy solution gives 190.
#[test]
fn critic_02_a_wide_flange_does_not_carry_all_over() {
    let wide = |limit: &str| answer(&sheet("beam", &[("how", "0"), ("section", "3"), ("b", "200"), ("h", "40"), ("t", "8"), ("l", "400"), ("f", "15 kN")], ("yield", limit)));
    not(&wide("1.5"), "wide flange");
    assert_eq!(wide("2"), Answer::Crossed, "what is left out only makes it worse");
    // A usual box is still judged.
    assert_eq!(answer(&sheet("beam", &[("how", "0"), ("section", "3"), ("b", "30"), ("h", "50"), ("t", "3"), ("l", "600"), ("f", "590")], ("yield", "2"))), Answer::Held);
}

/// Polycarbonate, E 2.3 GPa and yield 60 MPa, 200 x 20 x 5 mm: it bends by 0.15 of its length, and the correction of ASTM
/// D790 gives a factor of 1.04 where 1.16 was shown.
#[test]
fn critic_03_a_large_bend_leaves_no_safety_factor_either() {
    let mut s = sheet("beam", &[("how", "2"), ("section", "0"), ("b", "20"), ("h", "5"), ("l", "200"), ("f", "86")], ("yield", "1.1"));
    (s.made.e, s.made.yields) = ("2.3 GPa".into(), "60 MPa".into());
    not(&answer(&s), "a tenth of the length");
    // Past the yield point it is a sure failure, and stays one.
    s.checks[0].given.insert("f", "200".into());
    assert_eq!(answer(&s), Answer::Crossed);
}

/// 100 mm wide, 10 mm thick, 100 bar: 0.0508 mm without shear, 0.0601 mm with it.
#[test]
fn critic_04_a_thick_plate_bulges_by_shear_too() {
    let plate = |edge: &str, limit: &str| sheet("plate", &[("d", "100"), ("t", "10"), ("p", "100 bar"), ("edge", edge)], ("bulge", limit));
    not(&answer(&plate("0", "0.055")), "Shear is neglected");
    let (part, _) = plate("0", "1").judge(0).notes.doubt("bulge").unwrap();
    assert!((part - 0.1829).abs() < 1e-3, "{part}");
    assert_eq!((answer(&plate("0", "0.07")), answer(&plate("0", "0.04"))), (Answer::Held, Answer::Crossed));
    // A resting edge bends 4.08 times as much, and shears by the same: 4.5 %. 20 bar, so that it does not yield.
    let mut s = plate("1", "1");
    s.checks[0].given.insert("p", "20 bar".into());
    let (part, _) = s.judge(0).notes.doubt("bulge").unwrap();
    assert!((part - 0.0449).abs() < 1e-3, "{part}");
}

#[test]
fn critic_05_a_stiffness_or_density_in_another_unit_is_asked_about() {
    let with = |f: &dyn Fn(&mut Made)| { let mut s = sheet("beam", &[("how", "0"), ("section", "3"), ("b", "30"), ("h", "50"), ("t", "3"), ("l", "600"), ("f", "590")], ("bend", "1")); f(&mut s.made); answer(&s) };
    assert_eq!(with(&|_| ()), Answer::Crossed);
    for e in ["210000", "1600 GPa"] {
        not(&with(&|m| m.e = e.into()), "Check");
    }
    // kg/m³ and t/mm³ in the box for g/cm³.
    for d in ["7850", "7.85e-9", "30"] {
        not(&with(&|m| m.density = d.into()), "Check");
    }
    assert_eq!(with(&|m| m.e = "210000 MPa".into()), Answer::Crossed);
    assert_eq!(with(&|m| m.density = "7850 kg/m3".into()), Answer::Crossed);
}

/// A 608 with C = 3.45 and C0 = 1.37 kN under 1.5 kN: ISO 281 does not hold above C0 or C/2, whichever is less.
#[test]
fn critic_06_a_bearing_over_its_static_rating_has_no_life() {
    let given = |c0: &'static str| [("type", "0"), ("c", "3.45 kN"), ("p", "1.5 kN"), ("turns", "3000"), ("c0", c0)];
    not(&answer(&sheet("bearing", &given("1.37 kN"), ("life", "50"))), "static load rating");
    assert_eq!(answer(&sheet("bearing", &given("2 kN"), ("life", "50"))), Answer::Held);
    // Without C0 it goes on, and says what it did not look at.
    for s in [sheet("bearing", &given(""), ("life", "50")), sheet("bearing", &given("")[..4], ("life", "50"))] {
        assert_eq!(answer(&s), Answer::Held);
        let p = quarter_report::page::page(&s.report(&Now::None, None));
        assert!(p.contains("No static load rating C0 was entered"), "{p}");
    }
    assert!(matches!(answer(&sheet("bearing", &given("-1 kN"), ("life", "50"))), Answer::NotChecked(_)));
}

#[test]
fn critic_07_the_band_around_a_limit_does_not_claim_to_hold_the_tolerances() {
    let s = sheet("beam", &[("how", "0"), ("section", "1"), ("d", "10"), ("l", "200"), ("f", "50")], ("bend", "1.295"));
    let a = answer(&s);
    assert!(matches!(&a, Answer::NotChecked(w) if !w.contains("three digits")), "{a:?}");
    let r = s.report(&Now::None, None);
    assert!(r.how.iter().any(|h| h.contains("Tolerances")) && !r.how.iter().any(|h| h.contains("three digits")), "{:?}", r.how);
}

/// Steel, 40 mm with a bore of 36, 200 mm long: a beam with shear and the turning of its cuts gives 146 300 and not 163 955
/// rpm, 10.8 % less.
#[test]
fn critic_09_a_hollow_shaft_loses_more_of_its_critical_speed() {
    let part = |inner: &str| sheet("shaft", &[("d", "40"), ("inner", inner), ("torque", "1"), ("bend", "1"), ("turns", "1000"), ("l", "200")], ("whirl", "2")).judge(0).notes.doubt("whirl").unwrap().0;
    assert!((0.108..0.15).contains(&part("36")), "{}", part("36"));
    assert!((0.044..0.06).contains(&part("0")), "{}", part("0"));
    let big = sheet("shaft", &[("d", "400"), ("inner", "360"), ("torque", "1"), ("bend", "1"), ("turns", "15300"), ("l", "2000")], ("whirl", "1"));
    not(&answer(&big), "critical speed");
}

/// A new sheet, saved as "joint" where joint.check is already: the question of the system was about "joint" alone.
#[test]
fn critic_08_a_sheet_is_never_written_over_one_that_nobody_knows_of() {
    let dir = std::env::temp_dir().join(format!("statics-keep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("joint.check");
    std::fs::write(&old, "old").unwrap();
    assert_eq!(with_end(&dir.join("joint")), (old.clone(), true));
    assert_eq!(with_end(&old), (old.clone(), false));
    assert_eq!(with_end(&dir.join("joint.v2")).0, dir.join("joint.v2.check"));
    let e = keep(&old, "new", None).unwrap_err();
    assert!(e.contains("already exists") && std::fs::read_to_string(&old).unwrap() == "old", "{e}");
    // Somebody else wrote it since.
    let e = keep(&old, "new", Some(&quarter_report::sha256(b"older"))).unwrap_err();
    assert!(e.contains("outside Statics") && std::fs::read_to_string(&old).unwrap() == "old", "{e}");
    keep(&old, "new", Some(&quarter_report::sha256(b"old"))).unwrap();
    keep(&dir.join("other.check"), "first", None).unwrap();
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "nothing is left beside them");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Each value has a source with an address where somebody read it. EN 1991-1-1 gives a range for the weight of steel, and
/// no density.
#[test]
fn critic_10_every_material_names_the_page_where_its_values_stand() {
    for (name, source) in KNOWN.iter().map(|k| (k.0, k.5)).chain(MATERIALS.iter().map(|m| (m.name, m.source))) {
        assert!(source.contains(".com") || source.contains(".info"), "{name}: {source}");
        assert!(!source.contains("EN 1991-1-1"), "{name}: {source}");
    }
    assert!(statics::sample::SHEET.contains(KNOWN[0].5));
}

/// The file as Windows writes it, and with a number that was typed without its unit.
#[test]
fn critic_11_the_hash_beside_the_sheet_is_that_of_the_file() {
    let dir = std::env::temp_dir().join(format!("statics-critic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("arm.check");
    let bytes = format!("\u{feff}{}", statics::sample::SHEET.replace("590 N\n", "590\n").replace('\n', "\r\n")).into_bytes();
    std::fs::write(&file, &bytes).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["check", file.to_str().unwrap(), "--json"]).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["files"][0]["sha256"], quarter_report::sha256(&bytes), "{v}");
}
