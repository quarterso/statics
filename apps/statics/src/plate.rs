//! Row 160: buckling of a flat plate in compression, shear or both: `statics plate FILE.plate [--json]`.
//!
//! ```text
//! Statics plate 1
//! title = invented test panel
//! length = 300 mm             a: along the compression
//! width = 100 mm              b: the width of the loaded edge
//! thickness = 2 mm
//! E = 70 GPa
//! nu = 0.33
//! edges = simply supported    all four edges; or "other", and then you type the coefficients that you are sure of
//! k compression = 6.97        only with edges = other: sigma_cr = k pi² E / (12 (1 - nu²)) (t / b)²
//! k shear = 8.98              only with edges = other, taken on the shorter side: tau_cr = k pi² E / (12 (1 - nu²)) (t / s)²
//! compression = 40 MPa        optional: the stress on the loaded edges, as a positive number
//! shear = 15 MPa              optional: the shear stress, as a positive number
//! elastic limit = 250 MPa     the yield strength, or the proportional limit when the next line says so
//! elastic limit kind = yield  optional: yield (taken when the line is not there) or proportional
//! end of the plate
//! ```
//! Four simply supported edges, compression: k = the smallest over m = 1, 2, 3, ... of (m b / a + a / (m b))², for any a / b (m is the number
//! of half waves along the length). Shear, simply supported edges: k = 5.34 + 4.00 (s / l)², s the shorter and l the longer side (the usual
//! fit, from memory, not opened). Any other edge condition has no coefficient here: type one that you are sure of, or it is Not checked.
//! Interaction: Rc + Rs² <= 1, Rc = compression / sigma_cr, Rs = shear / tau_cr. The margin is the load factor less one: the factor by which
//! both loads grow together until the interaction is 1, MS = 2 / (Rc + sqrt(Rc² + 4 Rs²)) - 1.
//! Limits of the method, as Statics sets them: a thin plate needs the shorter side over the thickness at 10 or more, else Not checked. What counts
//! is the applied stress (von Mises) and not the critical one: a plate that is still elastic under its load buckles at the elastic figure or not at all,
//! also when that figure is far above the elastic limit. Over a proportional limit the result is Not checked, unless the elastic values already fail
//! (a plastic plate buckles no later), and the margin is never more than the one to that limit.
//! A metal leaves its elastic line well below the yield strength. So with a yield strength the elastic result is a proof only while the applied
//! stress (von Mises) is at most half of it. Above that Johnson's parabola, sy (1 - sy / (4 s)) for an elastic critical stress s, as in `statics
//! panel`, takes the critical stress down: FAIL when that does not hold, Not checked when it does, because the parabola is a fit and not every metal
//! keeps to it. The margin is the one with the parabola.

use quarter_units::Kind;
use serde_json::json;

use crate::field::{items, n, plain, pos, qty, Book};
use crate::margins::Say;

pub const HEADER: &str = "Statics plate 1";
pub const END: &str = "end of the plate";
const TOL: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct Plate {
    pub title: String,
    pub a: f64,
    pub b: f64,
    pub t: f64,
    pub e: f64,
    pub nu: f64,
    pub ss: bool,
    pub kc: Option<f64>,
    pub ks: Option<f64>,
    pub comp: f64,
    pub shear: f64,
    pub limit: f64,
    /// The limit is the yield strength and not the proportional limit.
    pub yields: bool,
}

pub fn parse(text: &str) -> Result<Plate, String> {
    let mut b = Book::new(items(text, HEADER, END, "plate")?);
    let known = "title, length, width, thickness, E, nu, edges, k compression, k shear, compression, shear, elastic limit, elastic limit kind";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("length", "Nothing is taken for the size of the plate.")?;
    let a = pos("length", &g, Kind::LENGTH)?;
    let g = b.need("width", "Nothing is taken for the size of the plate.")?;
    let w = pos("width", &g, Kind::LENGTH)?;
    let g = b.need("thickness", "Nothing is taken for the thickness.")?;
    let t = pos("thickness", &g, Kind::LENGTH)?;
    let g = b.need("e", "Nothing is taken for the modulus.")?;
    let e = pos("E", &g, Kind::PRESSURE)?;
    let g = b.need("nu", "Nothing is taken for the Poisson ratio.")?;
    let nu = plain("nu", &g)?;
    if !(0. ..0.5).contains(&nu) {
        return Err(format!("line {}: nu {} is not between 0 and 0.5.", g.0, n(nu)));
    }
    let ge = b.need("edges", "Say simply supported (all four edges), or other, and type the coefficients.")?;
    let ss = match ge.1.to_lowercase().as_str() {
        "simply supported" => true,
        "other" => false,
        o => return Err(format!("line {}: the edges \"{o}\" are not known. Say simply supported, or other.", ge.0)),
    };
    let mut k = |key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) if ss => Err(format!("line {}: {key} is typed, and the edges are simply supported, where it is worked out. Say edges = other if you mean to use yours.", g.0)),
            Some(g) => Ok(Some(pos(key, &g, Kind::NUMBER)?)),
            None => Ok(None),
        }
    };
    let (kc, ks) = (k("k compression")?, k("k shear")?);
    let mut load = |key: &str| -> Result<f64, String> {
        match b.once(key)? {
            Some(g) => {
                let v = qty(key, &g, Kind::PRESSURE)?;
                if v < 0. {
                    return Err(format!("line {}: the {key} is negative. Type it as a positive number: its direction is known from the word.", g.0));
                }
                Ok(v)
            }
            None => Ok(0.),
        }
    };
    let (comp, shear) = (load("compression")?, load("shear")?);
    if comp == 0. && shear == 0. {
        return Err("there is no load: give a compression, a shear, or both, more than 0.".into());
    }
    let g = b.need("elastic limit", "Nothing is taken for the proportional limit or the yield.")?;
    let limit = pos("elastic limit", &g, Kind::PRESSURE)?;
    let yields = crate::hold::limit_is_yield(&mut b)?;
    b.finish(known)?;
    Ok(Plate { title, a, b: w, t, e, nu, ss, kc, ks, comp, shear, limit, yields })
}

/// The smallest k over the number of half waves, and the m where it is.
pub fn k_ss_compression(a: f64, b: f64) -> (f64, usize) {
    let top = ((a / b).ceil() as usize + 2).min(2_000_000);
    let mut best = (f64::INFINITY, 1);
    for m in 1..=top {
        let x = m as f64 * b / a;
        let k = (x + 1. / x).powi(2);
        if k < best.0 {
            best = (k, m);
        }
    }
    best
}

pub fn k_ss_shear(a: f64, b: f64) -> f64 {
    let (s, l) = if a < b { (a, b) } else { (b, a) };
    5.34 + 4.00 * (s / l).powi(2)
}

pub struct Answer {
    pub d: f64,
    pub kc: Option<(f64, String)>,
    pub m: Option<usize>,
    pub sigma_cr: Option<f64>,
    pub ks: Option<(f64, String)>,
    pub tau_cr: Option<f64>,
    pub rc: Option<f64>,
    pub rs: Option<f64>,
    pub interaction: Option<f64>,
    pub margin: Option<f64>,
    pub say: Say,
    pub why: Vec<String>,
    pub plastic: bool,
}

pub fn work(p: &Plate) -> Result<Answer, String> {
    let d = std::f64::consts::PI.powi(2) * p.e / (12. * (1. - p.nu * p.nu));
    let (need_c, need_s) = (p.comp > 0., p.shear > 0.);
    let mut why: Vec<String> = vec![];
    let (mut kc, mut m) = (None, None);
    if need_c {
        if p.ss {
            let (k, mm) = k_ss_compression(p.a, p.b);
            kc = Some((k, format!("worked out for four simply supported edges, the smallest over the half waves (m = {mm})")));
            m = Some(mm);
        } else if let Some(k) = p.kc {
            kc = Some((k, "typed".to_string()));
        } else {
            why.push("compression is applied and the edges are not simply supported, and no \"k compression\" was typed: there is no coefficient here for those edges.".into());
        }
    }
    let mut ks = None;
    if need_s {
        if p.ss {
            ks = Some((k_ss_shear(p.a, p.b), "the fit 5.34 + 4.00 (s / l)² for four simply supported edges".to_string()));
        } else if let Some(k) = p.ks {
            ks = Some((k, "typed".to_string()));
        } else {
            why.push("shear is applied and the edges are not simply supported, and no \"k shear\" was typed: there is no coefficient here for those edges.".into());
        }
    }
    let shorter = p.a.min(p.b);
    let mut sigma_cr = None;
    if let Some((k, _)) = &kc {
        if p.b / p.t < 10. {
            why.push(format!("the width over the thickness is {}: under 10 the plate is too thick for thin-plate theory.", n(p.b / p.t)));
        } else {
            sigma_cr = Some(k * d * (p.t / p.b).powi(2));
        }
    }
    let mut tau_cr = None;
    if let Some((k, _)) = &ks {
        if shorter / p.t < 10. {
            why.push(format!("the shorter side over the thickness is {}: under 10 the plate is too thick for thin-plate theory.", n(shorter / p.t)));
        } else {
            tau_cr = Some(k * d * (p.t / shorter).powi(2));
        }
    }
    let rc = if need_c { sigma_cr.map(|s| p.comp / s) } else { Some(0.) };
    let rs = if need_s { tau_cr.map(|s| p.shear / s) } else { Some(0.) };
    let lam = |rc: f64, rs: f64| 2. / (rc + (rc * rc + 4. * rs * rs).sqrt());
    let mut plastic = false;
    let (interaction, margin, say) = match (rc, rs) {
        (Some(rc), Some(rs)) => {
            let i = rc + rs * rs;
            // Von Mises of the applied stresses, and what it may grow to: the elastic figure, taken down by the parabola for a yield strength.
            let vm = (p.comp * p.comp + 3. * p.shear * p.shear).sqrt();
            let grow = lam(rc, rs);
            let proof = if p.yields { p.limit / 2. } else { p.limit };
            let mg = if p.yields { crate::hold::knee(grow * vm, p.limit) / vm - 1. } else if vm <= p.limit { grow.min(p.limit / vm) - 1. } else { grow - 1. };
            if i > 1. + TOL {
                (Some(i), Some(mg), Say::Fail)
            } else if p.yields && mg < -TOL {
                plastic = true;
                why.push("the elastic buckling stress is over half of the yield strength, where a plate buckles earlier: by Johnson's parabola it does not hold.".into());
                (Some(i), Some(mg), Say::Fail)
            } else if vm > proof * (1. + TOL) {
                plastic = true;
                why.push(if p.yields { "the applied stress is over half of the yield strength, where metals leave the elastic line. Johnson's parabola holds, but it is a fit and no proof. Type the proportional limit, with \"elastic limit kind = proportional\"." } else { "the applied stresses together are above the proportional limit." }.into());
                (Some(i), Some(mg), Say::NotChecked)
            } else {
                (Some(i), Some(mg), Say::Pass)
            }
        }
        (rc, rs) => {
            // A load whose coefficient is unknown can only make it worse: what is already above 1 fails, and nothing else is judged.
            let (kc_, ks_) = (rc.unwrap_or(0.), rs.unwrap_or(0.));
            // The known load alone, taken down by the parabola for a yield strength.
            let one = if rc.is_some() && need_c { p.comp } else if rs.is_some() && need_s { p.shear * 3f64.sqrt() } else { 0. };
            let bent = if p.yields && one > 0. { crate::hold::knee(lam(kc_, ks_) * one, p.limit) / one - 1. } else { 0. };
            if kc_ > 1. + TOL || ks_ * ks_ > 1. + TOL || bent < -TOL {
                plastic = kc_.max(ks_) <= 1. + TOL;
                (None, Some(if p.yields { bent } else { lam(kc_, ks_) - 1. }), Say::Fail)
            } else {
                (None, None, Say::NotChecked)
            }
        }
    };
    let all = [d, interaction.unwrap_or(0.), margin.unwrap_or(0.)];
    if !all.iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    Ok(Answer { d, kc, m, sigma_cr, ks, tau_cr, rc, rs, interaction, margin, say, why, plastic })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics plate FILE.plate [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let p = match parse(&text) { Ok(p) => p, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&p) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let code = match a.say { Say::Pass => 0, Say::Fail => 3, Say::NotChecked => 5 };
    let word = match a.say { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" };
    let mut notes = vec![
        "Method: elastic buckling of a thin flat plate, sigma_cr = k pi² E / (12 (1 - nu²)) (t / b)². Interaction: Rc + Rs² <= 1. The margin is the load factor less one.".to_string(),
        format!("The elastic limit {} MPa was taken as the {}; the critical stresses above are elastic.", n(p.limit / 1e6), if p.yields { "yield strength, so the margin has Johnson's parabola in it" } else { "proportional limit" }),
    ];
    if a.margin.is_some() && a.interaction.is_none() {
        notes.push("A coefficient is missing for one load, so only the load that is known was judged: the margin is at most the one shown.".into());
        if a.plastic {
            notes.push("That load is under its elastic buckling stress, which is over half of the yield strength, where a plate buckles earlier: by Johnson's parabola it does not hold.".into());
        }
    }
    if js {
        let v = json!({
            "result": match a.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "not checked" }, "exit": code, "title": p.title,
            "plate_stiffness_constant_pa": a.d,
            "k_compression": a.kc.as_ref().map(|k| k.0), "k_compression_source": a.kc.as_ref().map(|k| k.1.clone()), "half_waves": a.m,
            "k_shear": a.ks.as_ref().map(|k| k.0), "k_shear_source": a.ks.as_ref().map(|k| k.1.clone()),
            "sigma_cr_pa": a.sigma_cr, "tau_cr_pa": a.tau_cr, "compression_pa": p.comp, "shear_pa": p.shear,
            "rc": a.rc, "rs": a.rs, "interaction": a.interaction, "margin": a.margin, "above_elastic_limit": a.plastic, "elastic_limit_is": if p.yields { "yield" } else { "proportional" }, "not_checked": a.why, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mpa = |v: f64| format!("{} MPa", n(v / 1e6));
    let mut t = format!("Plate{}: {} x {} x {} mm, {} edges\n", if p.title.is_empty() { String::new() } else { format!(" {}", p.title) }, n(p.a * 1e3), n(p.b * 1e3), n(p.t * 1e3), if p.ss { "simply supported" } else { "other" });
    if let (Some((k, how)), Some(s)) = (&a.kc, a.sigma_cr) {
        t += &format!("Compression: k = {} ({how}); critical stress {}; applied {}; Rc = {}\n", n(*k), mpa(s), mpa(p.comp), n(a.rc.unwrap_or(0.)));
    }
    if let (Some((k, how)), Some(s)) = (&a.ks, a.tau_cr) {
        t += &format!("Shear: k = {} ({how}); critical stress {}; applied {}; Rs = {}\n", n(*k), mpa(s), mpa(p.shear), n(a.rs.unwrap_or(0.)));
    }
    if let Some(i) = a.interaction {
        t += &format!("Interaction Rc + Rs² = {} (at most 1)\n", n(i));
    }
    let m = a.margin.map_or(String::new(), |m| format!(", margin {}{}", n(m), if a.interaction.is_none() { " at most" } else { "" }));
    t += &format!("{word}{m}\n");
    for w in &a.why {
        t += &format!("{}: {w}\n", if a.say == Say::Fail && a.interaction.is_some() { "Why" } else { "Not checked" });
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
