//! Rows 178 to 181: `statics laminate FILE.laminate`, classical laminate theory. Every number was worked out a second way, by a small
//! Python script of plain lists and `math` (no numpy), with the rotated stiffness made by matrix products and not by the closed formulas.
//! Invented ply: E1 140 GPa, E2 10 GPa, G12 5 GPa, nu12 0.3, 0.125 mm thick, Xt 2000, Xc 1200, Yt 50, Yc 200, S 80 MPa, F12 star -0.5.
//!   [0/90/90/0], Nx = 100 N/mm, nothing else: A11 = 37 742 631.2006 N/m, A12 = 1 509 705.2480, A66 = 2 500 000, B = 0,
//!   D11 = 1.29740295, D12 = 0.03145219, D22 = 0.27520669, D66 = 0.05208333 N·m. Mid plane strain ex = 0.00265376984, ey = -0.00010615079.
//!   Ex = Ey = 75.3644860 GPa, Gxy = 5 GPa, nuxy = 0.04. Ply 1 (0 deg): s1 = 373.611111 MPa, s2 = 6.944444 MPa; ply 2 (90 deg): s1 = -6.944444,
//!   s2 = 26.388889 MPa. Max stress factor 50 / 26.388889 = 1.894736842 (ply 2 or 3, s2 against Yt), Tsai-Wu factor 1.88166009.
//!   Same laminate under Mx = 2 N per width (N·m/m): ply 1 bottom s1 = -54.3205418 MPa, max stress factor 22.0910904 there; Tsai-Wu 25.6868310 at ply 3 top.
//!   [45/-45/-45/45], Nxy = 50 N/mm: max stress 5.142857143, Tsai-Wu 3.10168249. [0/90] with Nx = 100 N/mm: B11 = -1022.19626, B22 = +1022.19626;
//!   ply 2 top s2 = 280.478088 MPa, factor 0.178267045 (FAIL), Tsai-Wu 0.17853289.
//!   Isotropic ply (70 GPa, nu 0.33) in any layup: A11 = E h / (1 - nu²) = 314 218 381.775 N/m for h = 4 mm, D11 = E h³ / (12 (1 - nu²)) = 418.957842 N·m.

use std::process::Command;

mod common;
use common::TempDir;

const MAT: &str = "E1 = 140 GPa\nE2 = 10 GPa\nG12 = 5 GPa\nnu12 = 0.3\nthickness = 0.125 mm\nXt = 2000 MPa\nXc = 1200 MPa\nYt = 50 MPa\nYc = 200 MPa\nS = 80 MPa\nF12 star = -0.5\n";

fn file(extra: &str, layup: &str, loads: &str) -> String {
    format!("Statics laminate 1\ntitle = invented test laminate\n{MAT}layup = {layup}\n{loads}{extra}end of the laminate\n")
}

fn nx(v: &str) -> String {
    format!("Nx = {v}\nNy = 0 N/mm\nNxy = 0 N/mm\nMx = 0 N\nMy = 0 N\nMxy = 0 N\n")
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("l.laminate", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("laminate").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, text, &["--json"]);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}");
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

#[test]
fn a_symmetric_cross_ply_gives_abd_the_effective_constants_and_the_ply_stresses_by_hand() {
    let t = TempDir::new("lam-cross");
    let (code, j) = json(&t, &file("", "0 / 90 / 90 / 0", &nx("100 N/mm")));
    assert_eq!(code, 0, "{j}");
    near(f(&j["A_n_per_m"][0][0]), 37_742_631.200_575_13);
    near(f(&j["A_n_per_m"][0][1]), 1_509_705.248_023_005);
    near(f(&j["A_n_per_m"][2][2]), 2_500_000.);
    near(f(&j["D_nm"][0][0]), 1.297_402_947_519_77);
    near(f(&j["D_nm"][0][1]), 0.031_452_192_667_145_94);
    near(f(&j["D_nm"][1][1]), 0.275_206_685_837_527);
    near(f(&j["D_nm"][2][2]), 0.052_083_333_333_333_33);
    for r in 0..3 {
        for c in 0..3 {
            assert!(f(&j["B_n"][r][c]).abs() < 1e-9, "B is not 0: {j}");
        }
    }
    near(f(&j["mid_plane_strain"][0]), 0.002_653_769_841_269_841);
    near(f(&j["mid_plane_strain"][1]), -0.000_106_150_793_650_793_64);
    near(f(&j["effective"]["ex_pa"]), 75_364_485_981.308_41);
    near(f(&j["effective"]["ey_pa"]), 75_364_485_981.308_41);
    near(f(&j["effective"]["gxy_pa"]), 5e9);
    near(f(&j["effective"]["nuxy"]), 0.04);
    near(f(&j["effective"]["flexural_ex_pa"]), 124_205_607_476.635_54);
    near(f(&j["effective"]["flexural_ey_pa"]), 26_346_644_010.195_415);
    let p = &j["plies_detail"];
    near(f(&p[0]["bottom"]["stress_ply_pa"][0]), 373_611_111.111_111_1);
    near(f(&p[0]["bottom"]["stress_ply_pa"][1]), 6_944_444.444_444_444);
    near(f(&p[1]["top"]["stress_ply_pa"][0]), -6_944_444.444_444_444);
    near(f(&p[1]["top"]["stress_ply_pa"][1]), 26_388_888.888_888_884);
    // The same at the bottom and the top of a ply: a pure in-plane load.
    near(f(&p[1]["bottom"]["stress_ply_pa"][1]), f(&p[1]["top"]["stress_ply_pa"][1]));
    let ms = &j["first_ply_failure"]["max_stress"];
    near(f(&ms["load_factor"]), 1.894_736_842_105_263_5);
    near(f(&ms["margin"]), 0.894_736_842_105_263_5);
    assert!([2, 3].contains(&ms["ply"].as_u64().unwrap()), "{ms}");
    assert!(ms["mode"].as_str().unwrap().contains("s2 against Yt"), "{ms}");
    let tw = &j["first_ply_failure"]["tsai_wu"];
    near(f(&tw["load_factor"]), 1.881_660_089_238_940_6);
    assert!([2, 3].contains(&tw["ply"].as_u64().unwrap()), "{tw}");
    assert_eq!(j["result"], "pass");
    let (code, text, _) = run(&t, &file("", "0 / 90 / 90 / 0", &nx("100 N/mm")), &[]);
    assert!(code == 0 && text.contains("maximum stress: PASS, load factor 1.895") && text.contains("Tsai-Wu: PASS, load factor 1.882") && text.contains("F12star = -0.5 (typed)"), "{text}");
}

#[test]
fn one_isotropic_ply_material_in_any_layup_is_plate_theory() {
    let t = TempDir::new("lam-iso");
    let text = "Statics laminate 1\nE1 = 70 GPa\nE2 = 70 GPa\nG12 = 26.31578947368421 GPa\nnu12 = 0.33\nthickness = 1 mm\nXt = 300 MPa\nXc = 300 MPa\nYt = 300 MPa\nYc = 300 MPa\nS = 170 MPa\nF12 star = 0\nlayup = 0 / 30 / 90 / -45\nNx = 50 N/mm\nNy = 0 N/mm\nNxy = 0 N/mm\nMx = 0 N\nMy = 0 N\nMxy = 0 N\nend of the laminate\n";
    let (code, j) = json(&t, text);
    assert_eq!(code, 0, "{j}");
    near(f(&j["A_n_per_m"][0][0]), 70e9 * 4e-3 / (1. - 0.33 * 0.33));
    near(f(&j["A_n_per_m"][0][1]), 70e9 * 4e-3 * 0.33 / (1. - 0.33 * 0.33));
    near(f(&j["D_nm"][0][0]), 70e9 * 64e-9 / (12. * (1. - 0.33 * 0.33)));
    near(f(&j["effective"]["ex_pa"]), 70e9);
    near(f(&j["effective"]["nuxy"]), 0.33);
    near(f(&j["effective"]["gxy_pa"]), 70e9 / (2. * 1.33));
    near(f(&j["effective"]["flexural_ex_pa"]), 70e9);
    assert!(f(&j["B_n"][0][0]).abs() < 1e-6 && f(&j["B_n"][0][2]).abs() < 1e-6, "{j}");
    // Plane stress in every ply: s1 of a ply is the stress of the plate rotated; the plate's sigma is 50 N/mm / 4 mm = 12.5 MPa along x.
    let s: Vec<f64> = j["plies_detail"].as_array().unwrap().iter().map(|p| f(&p["bottom"]["stress_ply_pa"][0])).collect();
    near(s[0], 12.5e6);
    near(s[1], 12.5e6 * 0.75);
    assert!(s[2].abs() < 1.0, "{s:?}");
    near(s[3], 12.5e6 * 0.5);
}

#[test]
fn a_moment_gives_different_stresses_at_the_bottom_and_the_top_and_names_ply_and_face() {
    let t = TempDir::new("lam-moment");
    let loads = "Nx = 0 N/mm\nNy = 0 N/mm\nNxy = 0 N/mm\nMx = 2 N\nMy = 0 N·m/m\nMxy = 0 N\n";
    let (code, j) = json(&t, &file("", "0 / 90 / 90 / 0", loads));
    assert_eq!(code, 0, "{j}");
    let p = &j["plies_detail"];
    near(f(&p[0]["bottom"]["stress_ply_pa"][0]), -54_320_541.760_722_34);
    near(f(&p[0]["top"]["stress_ply_pa"][0]), -27_160_270.880_361_17);
    near(f(&p[3]["top"]["stress_ply_pa"][0]), 54_320_541.760_722_34);
    let ms = &j["first_ply_failure"]["max_stress"];
    near(f(&ms["load_factor"]), 22.091_090_425_531_917);
    assert_eq!((ms["ply"].as_u64(), ms["face"].as_str()), (Some(1), Some("bottom")), "{ms}");
    assert!(ms["mode"].as_str().unwrap().contains("compression"), "{ms}");
    let tw = &j["first_ply_failure"]["tsai_wu"];
    near(f(&tw["load_factor"]), 25.686_830_981_785_796);
    assert_eq!((tw["ply"].as_u64(), tw["face"].as_str()), (Some(3), Some("top")), "{tw}");
}

#[test]
fn shear_load_on_a_balanced_angle_ply_laminate() {
    let t = TempDir::new("lam-shear");
    let loads = "Nx = 0 N/mm\nNy = 0 N/mm\nNxy = 50 N/mm\nMx = 0 N\nMy = 0 N\nMxy = 0 N\n";
    let (code, j) = json(&t, &file("rule = symmetric\nrule = balanced\n", "45 / -45 / -45 / 45", loads));
    assert_eq!(code, 0, "{j}");
    near(f(&j["A_n_per_m"][0][0]), 22_126_168.224_299_077);
    near(f(&j["A_n_per_m"][0][1]), 17_126_168.224_299_07);
    near(f(&j["A_n_per_m"][2][2]), 18_116_462.976_276_062);
    near(f(&j["first_ply_failure"]["max_stress"]["load_factor"]), 5.142_857_142_857_143);
    near(f(&j["first_ply_failure"]["tsai_wu"]["load_factor"]), 3.101_682_489_902_245);
    let r = j["layup_rules"].as_array().unwrap();
    assert!(r.iter().filter(|x| x["asked"] == true).all(|x| x["result"] == "pass"), "{j}");
}

#[test]
fn an_unsymmetric_cross_ply_couples_and_fails_with_its_margin() {
    let t = TempDir::new("lam-unsym");
    let (code, j) = json(&t, &file("", "0 / 90", &nx("100 N/mm")));
    assert_eq!(code, 3, "{j}");
    near(f(&j["B_n"][0][0]), -1022.196_261_682_243);
    near(f(&j["B_n"][1][1]), 1022.196_261_682_243);
    let ms = &j["first_ply_failure"]["max_stress"];
    near(f(&ms["load_factor"]), 0.178_267_045_454_545_53);
    near(f(&ms["margin"]), 0.178_267_045_454_545_53 - 1.);
    assert_eq!((ms["ply"].as_u64(), ms["face"].as_str(), ms["result"].as_str()), (Some(2), Some("top"), Some("fail")), "{ms}");
    near(f(&j["first_ply_failure"]["tsai_wu"]["load_factor"]), 0.178_532_890_001_688_73);
    let (c, text, _) = run(&t, &file("", "0 / 90", &nx("100 N/mm")), &[]);
    assert!(c == 3 && text.contains("maximum stress: FAIL") && text.contains("critical ply 2 (90 deg) top") && text.contains("is not symmetric"), "{text}");
}

#[test]
fn exactly_at_the_strength_passes_and_just_past_it_fails() {
    let t = TempDir::new("lam-edge");
    let one = |x: &str| format!("Statics laminate 1\nE1 = 70 GPa\nE2 = 70 GPa\nG12 = 26.31578947368421 GPa\nnu12 = 0.33\nthickness = 1 mm\nXt = {x} MPa\nXc = {x} MPa\nYt = 100 MPa\nYc = 100 MPa\nS = 100 MPa\nF12 star = 0\nlayup = 0\nNx = 100 N/mm\nNy = 0 N/mm\nNxy = 0 N/mm\nMx = 0 N\nMy = 0 N\nMxy = 0 N\nend of the laminate\n");
    let (c, j) = json(&t, &one("100"));
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["first_ply_failure"]["max_stress"]["margin"]).abs() < 1e-9 && f(&j["first_ply_failure"]["tsai_wu"]["margin"]).abs() < 1e-9, "{j}");
    let (c, j) = json(&t, &one("99.99"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(j["first_ply_failure"]["max_stress"]["result"], "fail");
    assert_eq!(j["first_ply_failure"]["tsai_wu"]["result"], "fail");
    let (c, j) = json(&t, &one("100.01"));
    assert_eq!(c, 0, "{j}");
}

#[test]
fn layup_rules_only_count_when_asked_and_say_why_they_fail() {
    let t = TempDir::new("lam-rules");
    let l = nx("1 N/mm");
    // Not asked: reported, never a verdict.
    let (c, j) = json(&t, &file("", "0 / 45 / 45", &l));
    assert_eq!(c, 0, "{j}");
    assert!(j["layup_rules"].as_array().unwrap().iter().all(|r| r["result"] == "not asked" || r["name"] == "x"), "{j}");
    let rule = |layup: &str, r: &str| json(&t, &file(&format!("rule = {r}\n"), layup, &l));
    let (c, j) = rule("0 / 45 / 45", "symmetric");
    assert_eq!(c, 3, "{j}");
    assert_eq!(rule("45 / 0 / 45", "symmetric").0, 0);
    assert_eq!(rule("45 / 45 / -45", "balanced").0, 3);
    assert_eq!(rule("45 / -45 / 0 / 90", "balanced").0, 0);
    assert_eq!(rule("30 / -30 / 60 / -60", "balanced").0, 0);
    assert_eq!(rule("30 / -30 / 60 / 120", "balanced").0, 0, "120 is -60");
    // Ten percent: 12 plies need 2 in each of 0, 90, +45, -45; 10 plies need 1.
    assert_eq!(rule("0 / 0 / 0 / 0 / 0 / 0 / 0 / 0 / 0 / 45 / -45 / 90", "ten percent").0, 3);
    assert_eq!(rule("0 / 0 / 0 / 0 / 0 / 45 / -45 / 90 / 90 / 0", "ten percent").0, 0);
    let (c, j) = rule("0 / 0 / 0 / 0 / 0 / 45 / 45 / 90 / 90 / 0", "ten percent");
    assert_eq!(c, 3, "{j}");
    assert!(j["layup_rules"][2]["detail"].as_str().unwrap().contains("-45 deg: 0"), "{j}");
    // Most equal plies stacked: 3 together.
    let st = "0 / 0 / 0 / 90 / 90 / 0 / 0 / 0";
    assert_eq!(rule(st, "stack 3").0, 0);
    let (c, j) = rule(st, "stack 2");
    assert_eq!(c, 3, "{j}");
    assert!(j["layup_rules"][3]["detail"].as_str().unwrap().contains("most equal plies together: 3"), "{j}");
}

#[test]
fn a_ply_drop_is_judged_by_its_taper_ratio_or_not_checked() {
    let t = TempDir::new("lam-drop");
    let l = nx("1 N/mm");
    let go = |extra: &str| json(&t, &file(extra, "0 / 90 / 90 / 0", &l));
    // 2 plies of 0.125 mm = 0.25 mm in a step of 12 mm: ratio 48.
    let (c, j) = go("drop = 1 | 12 mm\ntaper ratio min = 20\n");
    assert_eq!(c, 0, "{j}");
    near(f(&j["ply_drops"][0]["taper_ratio"]), 96.);
    let (c, j) = go("drop = 2 | 12 mm\ntaper ratio min = 48\n");
    assert_eq!(c, 0, "{j}");
    near(f(&j["ply_drops"][0]["taper_ratio"]), 48.);
    let (c, j) = go("drop = 2 | 12 mm\ntaper ratio min = 48.5\n");
    assert_eq!(c, 3, "{j}");
    assert_eq!(j["ply_drops"][0]["result"], "fail");
    let (c, j) = go("drop = 2 | 12 mm\n");
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["ply_drops"][0]["result"], "not checked");
    let (c, text, _) = run(&t, &file("drop = 2 | 12 mm\n", "0 / 90 / 90 / 0", &l), &[]);
    assert!(c == 5 && text.contains("Not checked, no taper ratio min was typed"), "{text}");
    // A failed check beats one that is not checked.
    let (c, _) = go("drop = 2 | 12 mm\ndrop = 1 | 1 mm\ntaper ratio min = 20\n");
    assert_eq!(c, 3);
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("lam-bad");
    let good = file("", "0 / 90 / 90 / 0", &nx("100 N/mm"));
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, &str)> = vec![
        (String::new(), "empty"),
        (good.replace("Statics laminate 1", "Statics plate 1"), "not a laminate file"),
        (good.replace("end of the laminate\n", ""), "may be cut"),
        (good.replace("E1 = 140 GPa\n", ""), "\"e1\" is missing"),
        (good.replace("E1 = 140 GPa", "E1 = 140"), "has no unit"),
        (good.replace("nu12 = 0.3", "nu12 = 0,3"), "comma"),
        (good.replace("E2 = 10 GPa", "E2 = nan GPa"), "number"),
        (good.replace("thickness = 0.125 mm", "thickness = -0.125 mm"), "more than 0"),
        (good.replace("Xt = 2000 MPa", "Xt = 0 MPa"), "more than 0"),
        (good.replace("Xt = 2000 MPa", "Xt = abc MPa"), "line 8"),
        (good.replace("E1 = 140 GPa", "E1 = 140 GPa\nE1 = 150 GPa"), "twice"),
        (good.replace("title =", "colour = red\ntitle ="), "not known"),
        (good.replace("F12 star = -0.5\n", ""), "\"f12 star\" is missing"),
        (good.replace("F12 star = -0.5", "F12 star = 1"), "between -1 and 1"),
        (good.replace("0 / 90 / 90 / 0", "0 / x / 90"), "not a number"),
        (good.replace("0 / 90 / 90 / 0", "0 / / 90"), "not a number"),
        (good.replace("0 / 90 / 90 / 0", "0 / 400"), "beyond 360"),
        (good.replace("Mxy = 0 N\n", ""), "\"mxy\" is missing"),
        (good.replace("E1 = 140 GPa", "E1 = 140 mm"), "pressure"),
        (good.replace("nu12 = 0.3", "nu12 = 5"), "cannot be"),
        (good.replace("end of the laminate", "rule = round\nend of the laminate"), "not known"),
        (good.replace("end of the laminate", "rule = balanced\nrule = balanced\nend of the laminate"), "twice"),
        (good.replace("end of the laminate", "drop = 4 | 5 mm\nend of the laminate"), "leaves nothing"),
        (good.replace("end of the laminate", "taper ratio min = 0\nend of the laminate"), "more than 0"),
        (good.replace("Nx = 100 N/mm", "Nx = 0 N/mm"), "all six loads are 0"),
        (good.replace("Mx = 0 N", "Mx = 1 mm"), "force"),
    ];
    for (text, why) in cases {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["laminate", "/nonexistent/x.laminate"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["laminate"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
