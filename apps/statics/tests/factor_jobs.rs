//! Rows 169, 170, 173 and 174 through `statics factors` and `statics allowable`. Every factor and allowable here is made up.
//! By hand: 10 kN x 1.4 x 1.15 = 16.1 kN against 20: MS 0.2422; yield 12.5 against 15: 0.2; proof 11 against 15: 0.3636; test 14
//! against 20: 0.4286. Allowable: 470 / (1.5 x 300) - 1 = 0.0444 on A-basis; 490 on B-basis.

mod common;
use common::{close, js, st, TempDir};

const FACTORS: &str = "class,kind,factor,source\nflight,ultimate,1.4,made-up manual 3.2\nflight,yield,1.25,made-up manual 3.2\nflight,proof,1.1,made-up manual 3.3\nflight,test,1.4,made-up manual 3.3\nflight,fitting,1.15,made-up manual 3.5\nflight,bearing,1.1,made-up manual 3.6\nground,ultimate,2.0,made-up manual 4\nend of the factors\n";

#[test]
fn design_proof_and_test_loads_by_class_with_the_largest_special_factor() {
    let t = TempDir::new("factors");
    let parts = t.write("p.csv", "part,limit (kN),ultimate (kN),yield (kN),special\nbracket,10,20,15,fitting+bearing\npanel,10,20,15,none\nend of the parts\n");
    let fac = t.write("f.csv", FACTORS);
    let (code, j) = js(&t, &["factors", parts.to_str().unwrap(), "--factors", fac.to_str().unwrap(), "--class", "flight"]);
    assert_eq!(code, 0, "{j}");
    let margin = |k: usize| j["checks"][k]["margin"].as_f64().unwrap();
    close(margin(0), 20. / 16.1 - 1.);
    close(margin(1), 0.2);
    close(margin(2), 15. / 11. - 1.);
    close(margin(3), 20. / 14. - 1.);
    close(margin(4), 20. / 14. - 1.);
    assert_eq!(j["parts"][0]["special_used"], "fitting");
    assert!(j["factors"][0]["source"].as_str().unwrap().contains("made-up manual"));
    // A class without a yield factor: not checked, never passed.
    let (code, j) = js(&t, &["factors", parts.to_str().unwrap(), "--factors", fac.to_str().unwrap(), "--class", "ground"]);
    assert_eq!(code, 5, "{j}");
    let bare = t.write("b.csv", &FACTORS.replace("made-up manual 3.2\nflight,yield", "\nflight,yield"));
    let (code, _, err) = st(&t, &["factors", parts.to_str().unwrap(), "--factors", bare.to_str().unwrap(), "--class", "flight"]);
    assert_eq!(code, 2);
    assert!(err.contains("no source"), "{err}");
}

const ALLOW: &str = "material,temper,form,thickness from (mm),thickness to (mm),grain,property,basis,value (MPa),source\n7075,T7351,plate,6,25,L,Ftu,A,470,made-up book p1\n7075,T7351,plate,6,25,L,Ftu,B,490,made-up book p1\n7075,T7351,plate,26,50,L,Ftu,B,480,made-up book p2\nend of the allowables\n";

#[test]
fn single_load_path_takes_a_basis_redundant_takes_b_and_neither_takes_the_other() {
    let t = TempDir::new("allowable");
    let f = t.write("a.csv", ALLOW);
    let run = |thick: &str, path: &str| js(&t, &["allowable", f.to_str().unwrap(), "--material", "7075", "--temper", "T7351", "--form", "plate", "--thickness", thick, "--grain", "L", "--property", "Ftu", "--path", path, "--applied", "300 MPa", "--factor", "1.5"]);
    let (code, j) = run("20 mm", "single");
    assert_eq!(code, 0, "{j}");
    close(j["value_mpa"].as_f64().unwrap(), 470.);
    close(j["checks"][0]["margin"].as_f64().unwrap(), 470. / 450. - 1.);
    close(run("20 mm", "redundant").1["value_mpa"].as_f64().unwrap(), 490.);
    // Only B for this thickness: a single load path is not checked.
    let (code, j) = run("30 mm", "single");
    assert_eq!(code, 5, "{j}");
    assert!(j["checks"][0]["not_checked"].as_str().unwrap().contains("B basis only"), "{j}");
    assert_eq!(run("90 mm", "single").0, 5);
}
