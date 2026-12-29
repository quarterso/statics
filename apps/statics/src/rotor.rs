//! Row 211: hoop and radial stress in a flat rotating disc or ring of constant thickness: `statics rotor FILE.rotor [--json]`.
//!
//! ```text
//! Statics rotor 1
//! title = invented test disc
//! density = 7800 kg/m3
//! nu = 0.3                       the Poisson ratio of the material
//! bore = 20 mm                   or: solid
//! outer radius = 200 mm
//! thickness = 20 mm              constant over the radius
//! thickness at rim = 20 mm       optional: a thickness that differs from the one above is a shaped disc, which is Not checked
//! speed = 10000 rpm
//! strength = 900 MPa             the strength that the largest principal stress is held to: yours
//! factor of safety = 1.5         the stress may reach the strength over this
//! at radius = 100 mm             optional, any number of them, between the bore and the rim
//! end of the rotor
//! ```
//! Plane stress, constant thickness, linear elastic, free edges, no rim load (blades). With rho the density and w the speed in rad/s:
//! a solid disc of radius R: sigma_r = (3 + nu)/8 · rho w² (R² - r²), sigma_t = rho w² ((3 + nu)/8 · R² - (1 + 3 nu)/8 · r²).
//! A ring from a to b: sigma_r = (3 + nu)/8 · rho w² (a² + b² - a² b² / r² - r²),
//! sigma_t = (3 + nu)/8 · rho w² (a² + b² + a² b² / r² - (1 + 3 nu)/(3 + nu) · r²) (the classical solution, from memory, not opened).
//! The largest stress is the hoop stress at the bore of a ring, and at the centre of a solid disc (where sigma_r = sigma_t). The margin is
//! strength / (factor of safety · largest stress) - 1. Not in this sum: a thickness that varies (Not checked), blades or a rim load, heat,
//! creep, and yield (the stress is elastic as typed). A disc thicker than a fifth of its outer radius is not a plane stress disc: Not checked.

use quarter_units::Kind;
use serde_json::json;

use crate::field::{items, n, plain, pos, qty, Book};
use crate::margins::Say;

pub const HEADER: &str = "Statics rotor 1";
pub const END: &str = "end of the rotor";
const TOL: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct Rotor {
    pub title: String,
    pub rho: f64,
    pub nu: f64,
    pub bore: Option<f64>,
    pub outer: f64,
    pub t: f64,
    pub t_rim: Option<f64>,
    /// rad/s
    pub w: f64,
    pub strength: f64,
    pub fs: f64,
    pub at: Vec<(usize, f64)>,
}

pub fn parse(text: &str) -> Result<Rotor, String> {
    let mut b = Book::new(items(text, HEADER, END, "rotor")?);
    let known = "title, density, nu, bore, outer radius, thickness, thickness at rim, speed, strength, factor of safety, at radius";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("density", "Nothing is taken for the density.")?;
    let rho = pos("density", &g, Kind::DENSITY)?;
    let g = b.need("nu", "Nothing is taken for the Poisson ratio.")?;
    let nu = plain("nu", &g)?;
    if !(0. ..0.5).contains(&nu) {
        return Err(format!("line {}: nu {} is not between 0 and 0.5.", g.0, n(nu)));
    }
    let g = b.need("outer radius", "Nothing is taken for the size.")?;
    let outer = pos("outer radius", &g, Kind::LENGTH)?;
    let g = b.need("bore", "Say \"bore = solid\", or give the radius of the bore.")?;
    let bore = if g.1.eq_ignore_ascii_case("solid") {
        None
    } else {
        let a = pos("bore", &g, Kind::LENGTH)?;
        if a >= outer {
            return Err(format!("line {}: the bore radius is not under the outer radius.", g.0));
        }
        Some(a)
    };
    let g = b.need("thickness", "Nothing is taken for the thickness.")?;
    let t = pos("thickness", &g, Kind::LENGTH)?;
    let t_rim = match b.once("thickness at rim")? {
        Some(g) => Some(pos("thickness at rim", &g, Kind::LENGTH)?),
        None => None,
    };
    let g = b.need("speed", "Nothing is taken for the speed.")?;
    let w = pos("speed", &g, Kind::RATE)? * std::f64::consts::TAU;
    let g = b.need("strength", "Nothing is taken for the strength.")?;
    let strength = pos("strength", &g, Kind::PRESSURE)?;
    let g = b.need("factor of safety", "Nothing is taken for the factor of safety: type 1 if there is none.")?;
    let fs = crate::roundout::factor("factor of safety", &g)?;
    let mut at = vec![];
    for g in b.many("at radius") {
        let r = qty("at radius", &g, Kind::LENGTH)?;
        let lo = bore.unwrap_or(0.);
        if r < lo || r > outer {
            return Err(format!("line {}: the radius {} mm is not between the {} ({} mm) and the rim ({} mm).", g.0, n(r * 1e3), if bore.is_some() { "bore" } else { "centre" }, n(lo * 1e3), n(outer * 1e3)));
        }
        if bore.is_some() && r == 0. {
            return Err(format!("line {}: the radius is 0, and the ring has a bore.", g.0));
        }
        at.push((g.0, r));
    }
    b.finish(known)?;
    Ok(Rotor { title, rho, nu, bore, outer, t, t_rim, w, strength, fs, at })
}

/// Radial and hoop stress at radius r, in Pa.
pub fn stress(k: &Rotor, r: f64) -> (f64, f64) {
    let c = k.rho * k.w * k.w;
    let nu = k.nu;
    let b = k.outer;
    match k.bore {
        None => ((3. + nu) / 8. * c * (b * b - r * r), c * ((3. + nu) / 8. * b * b - (1. + 3. * nu) / 8. * r * r)),
        Some(a) => (
            (3. + nu) / 8. * c * (a * a + b * b - a * a * b * b / (r * r) - r * r),
            (3. + nu) / 8. * c * (a * a + b * b + a * a * b * b / (r * r) - (1. + 3. * nu) / (3. + nu) * r * r),
        ),
    }
}

pub struct Answer {
    /// The place of the largest stress, in m, and its radial and hoop stress.
    pub worst_at: f64,
    pub worst: (f64, f64),
    pub rim: (f64, f64),
    pub points: Vec<(usize, f64, f64, f64)>,
    pub allowed: f64,
    pub margin: f64,
    pub open: Vec<String>,
    pub say: Say,
}

pub fn work(k: &Rotor) -> Result<Answer, String> {
    let worst_at = k.bore.unwrap_or(0.);
    let worst = stress(k, worst_at);
    let rim = stress(k, k.outer);
    let points: Vec<(usize, f64, f64, f64)> = k.at.iter().map(|(l, r)| { let s = stress(k, *r); (*l, *r, s.0, s.1) }).collect();
    let big = worst.0.max(worst.1);
    let allowed = k.strength / k.fs;
    let margin = allowed / big - 1.;
    if ![big, margin, rim.1].iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    let mut open = vec![];
    if let Some(tr) = k.t_rim {
        if (tr - k.t).abs() > 1e-9 * k.t {
            open.push(format!("the thickness at the rim ({} mm) differs from the thickness ({} mm): a disc of varying thickness is not worked out by this method.", n(tr * 1e3), n(k.t * 1e3)));
        }
    }
    if k.t > k.outer / 5. {
        open.push(format!("the thickness {} mm is more than a fifth of the outer radius {} mm: this is not a thin disc, and plane stress does not hold.", n(k.t * 1e3), n(k.outer * 1e3)));
    }
    let say = if margin < -TOL { Say::Fail } else if !open.is_empty() { Say::NotChecked } else { Say::Pass };
    Ok(Answer { worst_at, worst, rim, points, allowed, margin, open, say })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics rotor FILE.rotor [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let k = match parse(&text) { Ok(k) => k, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&k) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let code = match a.say { Say::Pass => 0, Say::Fail => 3, Say::NotChecked => 5 };
    let word = match a.say { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" };
    let rpm = k.w * 60. / std::f64::consts::TAU;
    let notes = vec![
        "Method: plane stress, constant thickness, linear elastic, free edges, no rim load (no blades). The classical solution for a solid disc and for a ring.".to_string(),
        "Not in this sum: a thickness that varies, blades or a rim load, heat, creep and yield. The strength and the factor of safety were used as typed.".to_string(),
    ];
    if js {
        let pts: Vec<_> = a.points.iter().map(|p| json!({"line": p.0, "radius_m": p.1, "radial_stress_pa": p.2, "hoop_stress_pa": p.3})).collect();
        let v = json!({
            "result": match a.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "not checked" }, "exit": code, "title": k.title,
            "solid": k.bore.is_none(), "speed_rpm": rpm, "largest_at_radius_m": a.worst_at, "largest_radial_stress_pa": a.worst.0, "largest_hoop_stress_pa": a.worst.1,
            "rim_radial_stress_pa": a.rim.0, "rim_hoop_stress_pa": a.rim.1, "points": pts, "allowed_stress_pa": a.allowed, "margin": a.margin, "not_checked": a.open, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mpa = |v: f64| format!("{} MPa", n(v / 1e6));
    let mut t = format!("Rotor{}: {} disc, outer radius {} mm, {} mm thick, {} rpm\n", if k.title.is_empty() { String::new() } else { format!(" {}", k.title) }, if k.bore.is_none() { "solid".to_string() } else { format!("ring with a bore of {} mm radius,", n(k.bore.unwrap_or(0.) * 1e3)) }, n(k.outer * 1e3), n(k.t * 1e3), n(rpm));
    t += &format!("At the {} ({} mm): hoop stress {}, radial stress {}\n", if k.bore.is_some() { "bore" } else { "centre" }, n(a.worst_at * 1e3), mpa(a.worst.1), mpa(a.worst.0));
    t += &format!("At the rim ({} mm): hoop stress {}, radial stress {}\n", n(k.outer * 1e3), mpa(a.rim.1), mpa(a.rim.0));
    for p in &a.points {
        t += &format!("At {} mm (line {}): hoop stress {}, radial stress {}\n", n(p.1 * 1e3), p.0, mpa(p.3), mpa(p.2));
    }
    t += &format!("Largest stress {} against the allowed {} (strength {} / factor {}): {word}, margin {}\n", mpa(a.worst.0.max(a.worst.1)), mpa(a.allowed), mpa(k.strength), n(k.fs), n(a.margin));
    for o in &a.open {
        t += &format!("Not checked: {o}\n");
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
