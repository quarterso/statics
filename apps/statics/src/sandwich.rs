//! Row 184: a sandwich panel or beam: face stress, face wrinkling, core shear and intracell dimpling: `statics sandwich FILE.sandwich`.
//!
//! ```text
//! Statics sandwich 1
//! title = invented floor panel
//! top face thickness = 1 mm
//! bottom face thickness = 1 mm
//! core thickness = 20 mm
//! width = 100 mm                 of the strip that carries the loads below
//! face E = 70 GPa
//! face nu = 0.33
//! core E = 300 MPa               through the thickness
//! core G = 100 MPa               the weaker of the two shear moduli through the thickness
//! core = honeycomb               or foam
//! cell size = 6 mm               honeycomb only: the circle inside a cell
//! moment = 200 N·m               largest bending moment on the strip
//! shear force = 2 kN             largest shear force on the strip
//! edge compression = 0 N         in-plane compression on the strip, shared by the faces
//! face allowable = 250 MPa
//! core shear allowable = 1.5 MPa
//! overall buckling load = 40 kN  optional, with edge compression: what the strip carries before it bows as a whole, your own number
//! safety factor = 1.5
//! end of the sandwich
//! ```
//! d = core + (top + bottom) / 2. Face stress = M / (b d t) + P / (b (t1 + t2)), judged as compression on both faces (the moment may act
//! either way). Core shear = V / (b d). Wrinkling: 0.5 (Ef Ec Gc)^(1/3) (Hoff and Mautner). Dimpling: 2 Ef / (1 - nu²) (t / s)².
//! Edge compression alone can also crimp the panel in shear: a panel with the shear stiffness S = Gc d² / c for each width, and faces that do not
//! bend by themselves, gives way at the load S whatever its length, which is a face stress of Gc d² / (c (t1 + t2)). Overall buckling needs the length
//! and the edges, comes at S or below, and is not worked out here: the edge compression is held against the load that you type, else it is Not checked.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, qty, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::Check;

const USAGE: &str = "usage: statics sandwich FILE.sandwich [--json]\n";
const KNOWN: &str = "title, top face thickness, bottom face thickness, core thickness, width, face E, face nu, core E, core G, core, cell size, moment, shear force, edge compression, face allowable, core shear allowable, overall buckling load, safety factor";

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics sandwich 1", "end of the sandwich", "sandwich")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let need = |b: &mut Book, k: &str, kind: Kind| -> Result<f64, String> { pos(k, &b.need(k, "Write it with its unit.")?, kind) };
    let load = |b: &mut Book, k: &str, kind: Kind| -> Result<f64, String> { qty(k, &b.need(k, "Write it; 0 when there is none.")?, kind).map(f64::abs) };
    let t1 = need(&mut b, "top face thickness", Kind::LENGTH)?;
    let t2 = need(&mut b, "bottom face thickness", Kind::LENGTH)?;
    let c = need(&mut b, "core thickness", Kind::LENGTH)?;
    let w = need(&mut b, "width", Kind::LENGTH)?;
    let ef = need(&mut b, "face e", Kind::PRESSURE)?;
    let g = b.need("face nu", "Write the Poisson ratio of the face.")?;
    let nu = plain("face nu", &g)?;
    if !(0. ..0.5).contains(&nu) {
        return Err(format!("line {}: nu is from 0 to under 0.5.", g.0));
    }
    let ec = need(&mut b, "core e", Kind::PRESSURE)?;
    let gc = need(&mut b, "core g", Kind::PRESSURE)?;
    let g = b.need("core", "Say honeycomb or foam.")?;
    let honey = match g.1.to_lowercase().as_str() {
        "honeycomb" => true,
        "foam" => false,
        _ => return Err(format!("line {}: the core is honeycomb or foam.", g.0)),
    };
    let cell = b.once("cell size")?.map(|g| pos("cell size", &g, Kind::LENGTH)).transpose()?;
    let m = load(&mut b, "moment", Kind::MOMENT)?;
    let v = load(&mut b, "shear force", Kind::FORCE)?;
    let g = b.need("edge compression", "Write it; 0 N when there is none.")?;
    let p = qty("edge compression", &g, Kind::FORCE)?;
    if p < 0. {
        return Err(format!("line {}: compression is written positive.", g.0));
    }
    let fa = need(&mut b, "face allowable", Kind::PRESSURE)?;
    let ca = need(&mut b, "core shear allowable", Kind::PRESSURE)?;
    let whole = b.once("overall buckling load")?.map(|g| pos("overall buckling load", &g, Kind::FORCE)).transpose()?;
    let sf = factor("safety factor", &b.need("safety factor", "A factor is not taken to be 1.")?)?;
    b.finish(KNOWN)?;
    if m == 0. && v == 0. && p == 0. {
        return Err("there is no load.".into());
    }
    let d = c + (t1 + t2) / 2.;
    let tau = v / (w * d);
    let wrinkle = 0.5 * (ef * ec * gc).cbrt();
    let mut o = Out { title: format!("Sandwich {title}"), ..Out::default() };
    o.put("face_distance_m", json!(d));
    o.put("core_shear_pa", json!(tau));
    o.put("wrinkling_stress_pa", json!(wrinkle));
    let check = |o: &mut Out, name: String, s: f64, allow: f64| o.checks.push(Check::at_most(name, s / 1e6, allow / 1e6, "MPa", format!("{} MPa with the factor against {} MPa", number(s / 1e6), number(allow / 1e6))));
    for (face, t) in [("top", t1), ("bottom", t2)] {
        let s = m / (w * d * t) + p / (w * (t1 + t2));
        o.put(&format!("{face}_face_stress_pa"), json!(s));
        check(&mut o, format!("{face} face strength"), s * sf, fa);
        check(&mut o, format!("{face} face wrinkling"), s * sf, wrinkle);
        match (honey, cell) {
            (true, Some(cell)) => {
                let dimple = 2. * ef / (1. - nu * nu) * (t / cell).powi(2);
                o.put(&format!("{face}_dimpling_stress_pa"), json!(dimple));
                check(&mut o, format!("{face} face intracell dimpling"), s * sf, dimple);
            }
            (true, None) => o.checks.push(Check::not_checked(format!("{face} face intracell dimpling"), "a honeycomb core and no \"cell size\".")),
            (false, Some(_)) => return Err("a foam core has no cells: remove the cell size.".into()),
            (false, None) => {}
        }
    }
    check(&mut o, "core shear".into(), tau * sf, ca);
    if p > 0. {
        let crimp = gc * d * d / (c * (t1 + t2));
        o.put("crimping_stress_pa", json!(crimp));
        check(&mut o, "shear crimping".into(), p / (w * (t1 + t2)) * sf, crimp);
        o.checks.push(match whole {
            Some(w) => Check::at_most("overall buckling", p * sf / 1e3, w / 1e3, "kN", format!("{} kN with the factor against the typed {} kN", number(p * sf / 1e3), number(w / 1e3))),
            None => Check::not_checked("overall buckling", "there is edge compression, and the panel can bow as a whole under it. That goes by its length and how its edges are held. Type the \"overall buckling load\" from your own calculation."),
        });
    }
    o.notes.push("Thin faces on a light core, flat panel strip. Formulas from memory. Overall buckling is not worked out. Not in this: deflection, the bond, inserts and edges.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
