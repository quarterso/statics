//! A parts table whose column is named only "unit": the unit of each row is read and converted, or the row is Not checked.
//! By hand, with 1 lb = 16 oz = 0.45359237 kg (exact by definition).

mod common;
use common::{js, near, num, st, TempDir};
use quarter_engine::ExitCode;
use statics::bom::{compare, Options};

/// P stands under two parents. A has 5 lb and 3 oz, which is 5.1875 lb; B has 3 lb and 5 oz, which is 3.3125 lb. Before, both were
/// added up to 8 and the two lists were "same".
#[test]
fn pounds_and_ounces_of_one_part_are_not_added_as_if_equal() {
    let list = |one: &str, two: &str| format!("Level,Part Number,Qty,Unit\n1,A1,1,EA\n2,P,{one}\n1,A2,1,EA\n2,P,{two}\n");
    let cells = |a: &str, b: &str| -> (Vec<(String, String, String)>, ExitCode) {
        let r = compare("a", a, "b", b, Options::default());
        assert!(r.report.error.is_none(), "{:?}", r.report.error);
        let c = r.report.changed.iter().map(|c| (c["column"].as_str().unwrap().into(), c["a"].as_str().unwrap().into(), c["b"].as_str().unwrap().into())).collect();
        (c, r.exit_code())
    };
    let cell = |c: &str, a: &str, b: &str| (c.to_string(), a.to_string(), b.to_string());
    let (a, b) = (list("5,lb", "3,oz"), list("3,lb", "5,oz"));
    assert_eq!(cells(&a, &b), (vec![cell("quantity", "5.1875 LB", "3.3125 LB")], ExitCode::Different));
    assert_eq!(cells(&a, &a), (vec![], ExitCode::Fine));
    // Pieces and pounds have no sum: every quantity is kept with its unit.
    let (a, b) = (list("5,lb", "3,EA"), list("3,lb", "5,EA"));
    assert_eq!(cells(&a, &b), (vec![cell("quantity", "3 EA + 5 lb", "3 lb + 5 EA")], ExitCode::Different));
    // In one unit, 5 and 3 are 8.
    assert_eq!(cells(&list("5,lb", "3,lb"), &list("4,lb", "4,lb")), (vec![], ExitCode::Fine));
}

/// 5 lb at 0 mm and 2 pieces of 8 oz at 60 mm: 6 lb = 2.72155422 kg, centre 1 / 6 x 60 = 10 mm.
#[test]
fn the_mass_roll_up_reads_the_unit_of_each_row() {
    let t = TempDir::new("unit-balance");
    let ask = |text: &str, more: &[&str]| {
        t.write("p.csv", &format!("{text}end of the parts\n"));
        let mut a = vec!["balance", "p.csv"];
        a.extend_from_slice(more);
        js(&t, &a)
    };
    let (c, j) = ask("part,qty,mass,unit,x (mm),y (mm),z (mm)\na,1,5,LB,0,0,0\nb,2,8,oz,60,0,0\n", &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["total_mass_kg"]), 2.72155422, 1e-12);
    near(num(&j["centre_m"]["x"]), 0.01, 1e-12);
    // Each of these is Not checked with its reason, and the good row a is all that is counted.
    for (row, why) in [
        ("b,2,8,,60,0,0", "has no unit"),
        ("b,2,8,furlong,60,0,0", "is not recognized"),
        ("b,2,8,mm,60,0,0", "is not a unit of mass"),
        ("b,2,8 oz,lb,60,0,0", "do not agree"),
    ] {
        let (c, j) = ask(&format!("part,qty,mass,unit,x (mm),y (mm),z (mm)\na,1,5,lb,0,0,0\n{row}\n"), &[]);
        assert_eq!(c, 5, "{row}: {j}");
        assert!(j["not_checked"][0]["reason"].as_str().is_some_and(|r| r.contains(why)), "{row}: {j}");
        near(num(&j["total_mass_kg"]), 2.26796185, 1e-12);
    }
    // A cell with its own unit, and the same in the column.
    assert_eq!(ask("part,qty,mass,unit,x (mm),y (mm),z (mm)\nb,2,8 oz,oz,60,0,0\n", &[]).0, 0);
    // The command says kilograms for the whole table, and the row says pounds.
    assert_eq!(ask("part,qty,mass,unit,x (mm),y (mm),z (mm)\na,1,5,lb,0,0,0\n", &["--mass-unit", "kg"]).0, 5);
    // After the quantity the unit can be that of the quantity. Pieces are fine there.
    let (c, j) = ask("part,qty,unit,mass (kg),x (mm),y (mm),z (mm)\na,1,EA,5,0,0,0\nb,2,lb,8,60,0,0\n", &[]);
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0]["reason"].as_str().is_some_and(|r| r.contains("can be that of the quantity")), "{j}");
    near(num(&j["total_mass_kg"]), 5., 1e-12);
    // Without a quantity there is nothing else that the unit can belong to.
    near(num(&ask("part,unit,mass,x (mm),y (mm),z (mm)\na,oz,32,0,0,0\n", &[]).1["total_mass_kg"]), 0.90718474, 1e-12);
}

/// 1000 lb and 160 oz (10 lb), both weighed, with 1 percent of growth: 1020.1 lb = 462.709576637 kg. Added as 1160 of one unit it would
/// be 531 kg, or 1171.6 kg.
#[test]
fn a_mass_budget_in_pounds_and_ounces_is_held_against_its_target() {
    let t = TempDir::new("unit-growth");
    t.write("g.csv", "date,item,maturity,mass,unit\n2026-02-01,box,weighed,1000,lb\n2026-02-01,lid,weighed,160,oz\nend of the estimates\n");
    let ask = |target: &str| js(&t, &["growth", "g.csv", "--growth", "estimated=10 percent,calculated=5 percent,weighed=1 percent", "--target", target, "--reserve", "0 kg"]);
    let (c, j) = ask("462.8 kg");
    assert_eq!(c, 0, "{j}");
    near(num(&j["trend"][0]["total_with_growth"]), 462.709576637, 1e-11);
    assert_eq!(ask("462.6 kg").0, 3);
    t.write("g.csv", "date,item,maturity,mass,unit\n2026-02-01,box,weighed,1000,lb\n2026-02-01,lid,weighed,160,\nend of the estimates\n");
    let (c, _, err) = st(&t, &["growth", "g.csv", "--growth", "estimated=10 percent,calculated=5 percent,weighed=1 percent", "--target", "2000 kg", "--reserve", "0 kg"]);
    assert!(c == 2 && err.contains("line 3") && err.contains("has no unit"), "{err}");
}

/// The estimate 2 lb was weighed as 40 oz (2.5 lb): 25 percent more. The new list says kg in its unit column too, and goes into balance.
#[test]
fn a_weighed_mass_in_ounces_takes_the_place_of_an_estimate_in_pounds() {
    let t = TempDir::new("unit-weighed");
    t.write("p.csv", "part,qty,mass,unit,x (mm),y (mm),z (mm)\narm,1,2,lb,0,0,0\nlid,1,16,oz,0,0,0\nend of the parts\n");
    t.write("w.csv", "part,mass,unit,date\narm,40,oz,2026-12-20\nend of the weighed\n");
    let (c, j) = js(&t, &["weighed", "p.csv", "--weighed", "w.csv", "--to", "n.csv"]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["parts"][0]["gap_percent"]), 25., 1e-9);
    // 3.5 lb.
    near(num(&j["total_kg"]), 1.587573295, 1e-12);
    let (c, b) = js(&t, &["balance", "n.csv"]);
    assert_eq!(c, 0, "{b}");
    near(num(&b["total_mass_kg"]), 1.587573295, 1e-12);
    // 2 lb of rope with no estimate is not two pieces of 40 oz.
    t.write("p.csv", "part,qty,unit,mass,x (mm),y (mm),z (mm)\narm,2,lb,,0,0,0\nend of the parts\n");
    let (c, _, err) = st(&t, &["weighed", "p.csv", "--weighed", "w.csv"]);
    assert!(c == 2 && err.contains("can be that of the quantity"), "{err}");
}
