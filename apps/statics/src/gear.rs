//! Row 73: a pair of spur or helical gears: the size, the contact ratio, undercut and interference, and the bending and contact stress against
//! allowables that you type: `statics gear FILE.gear [--json]`.
//!
//! ```text
//! Statics gear 1
//! title = invented spur pair, made-up numbers
//! module = 3 mm                          the normal module
//! pressure angle = 20 deg                the normal pressure angle (the unit word deg is needed)
//! helix angle = 0 deg                    0 deg for a spur gear
//! addendum coefficient = 1.0             the tip is this many modules above the pitch circle
//! pinion teeth = 20
//! gear teeth = 60
//! face width = 30 mm
//! torque = 150 N*m                       on the pinion; or `power = 5 kW` and `speed = 1450 rpm` (the speed of the pinion)
//! minimum contact ratio = 1.2            optional; the contact ratio has to be 1 or more in any case
//! application factor = 1.25              the factors of your standard or your own, each typed (1 if it is 1)
//! dynamic factor = 1.15
//! load distribution factor = 1.3
//! size factor = 1.0
//! rim thickness factor = 1.0             bending only
//! pinion geometry factor = 0.34          J of the pinion, bending only (from your standard)
//! gear geometry factor = 0.41
//! pinion modulus = 206 GPa               Young's modulus and Poisson's ratio of both gears, for the contact stress
//! pinion poisson ratio = 0.30
//! gear modulus = 206 GPa
//! gear poisson ratio = 0.30
//! pinion allowable bending stress = 300 MPa     the allowables are yours, with life, reliability and temperature in them
//! gear allowable bending stress = 280 MPa
//! pinion allowable contact stress = 1100 MPa
//! gear allowable contact stress = 1000 MPa
//! end of the gear
//! ```
//! Nothing that comes from a paid standard is supplied: not the geometry factors, the load factors nor the allowables. A line that is missing makes the
//! check that needs it Not checked, and the line is named. The geometry (sizes, contact ratio, undercut, interference) needs only the first lines.
//! Size, without profile shift: pitch diameter d = z m_n / cos(beta); alpha_t = atan(tan(alpha_n) / cos(beta)); base diameter db = d cos(alpha_t);
//! tip diameter da = d + 2 ha m_n; centre distance a = (d1 + d2) / 2.
//! Contact ratio: eps_alpha = (sqrt(ra1^2 - rb1^2) + sqrt(ra2^2 - rb2^2) - a sin(alpha_t)) / (pi m_t cos(alpha_t)), m_t = m_n / cos(beta); the overlap ratio
//! eps_beta = b sin(beta) / (pi m_n); the total eps_gamma = eps_alpha + eps_beta is judged: it has to be at least 1 (and the minimum that you type, if more).
//! Undercut: a gear cut by a rack is undercut when z < 2 ha cos(beta) / sin^2(alpha_t) (17.1 for 20 degrees, a spur gear and ha = 1): a gear with fewer teeth fails.
//! Interference: the tip of one gear may not reach the line of action beyond the point where it leaves the base circle of the other: sqrt(ra^2 - rb^2) of each
//! gear against a sin(alpha_t); one that is longer fails.
//! Bending (the form of AGMA for the pinion and the gear, with your factors): sigma = Wt Ka Kv Ks Km Kb / (b m_t J), Wt = 2 T / d1.
//! Contact (Hertz at the pitch point, the same for both gears): sigma_H = Z_E Z_H sqrt(Wt Ka Kv Ks Km / (b d1) (u + 1) / u), u = z2 / z1,
//! Z_E = sqrt(1 / (pi ((1 - nu1^2) / E1 + (1 - nu2^2) / E2))), Z_H = sqrt(2 cos(beta_b) / (cos(alpha_t) sin(alpha_t))), beta_b the base helix angle, sin(beta_b) = sin(beta) cos(alpha_n).
//! The whole load is taken on one line of contact at the pitch point with the full face width: the load sharing of a contact ratio above 1 and the narrower
//! length of contact of a helical gear belong in the factors that you type. Not in this sum: profile shift, tip relief, scuffing, root fillet details, a
//! gear that is not rigid, and gears that are not a pair of external gears.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, plain, pos, Book, Got};
use crate::verdict::{self, bad, pretty, read_file, Check};

pub const HEADER: &str = "Statics gear 1";
pub const END: &str = "end of the gear";
const PI: f64 = std::f64::consts::PI;

#[derive(Debug, Clone, Default)]
pub struct Gear {
    pub title: String,
    pub module: f64,
    pub alpha_n: f64,
    pub beta: f64,
    pub ha: f64,
    pub z1: f64,
    pub z2: f64,
    pub width: f64,
    pub torque: Option<f64>,
    pub min_epsilon: Option<f64>,
    pub ka: Option<f64>,
    pub kv: Option<f64>,
    pub km: Option<f64>,
    pub ks: Option<f64>,
    pub kb: Option<f64>,
    pub j1: Option<f64>,
    pub j2: Option<f64>,
    pub e1: Option<f64>,
    pub nu1: Option<f64>,
    pub e2: Option<f64>,
    pub nu2: Option<f64>,
    pub bend1: Option<f64>,
    pub bend2: Option<f64>,
    pub contact1: Option<f64>,
    pub contact2: Option<f64>,
}

/// An angle in degrees; the unit word is needed. Returns radians.
fn angle(name: &str, g: &Got) -> Result<f64, String> {
    let t = g.1.trim();
    let num = t.strip_suffix("deg").or_else(|| t.strip_suffix('°')).ok_or_else(|| format!("line {}: {name} \"{t}\" needs its unit word deg, as in 20 deg. Nothing is taken for a missing unit.", g.0))?;
    Ok(bare(name, g.0, num)?.to_radians())
}

fn teeth(name: &str, g: &Got) -> Result<f64, String> {
    let v = plain(name, g)?;
    if v.fract() != 0. || v < 3. || v > 1000. {
        return Err(format!("line {}: the {name} has to be a whole number from 3 to 1000.", g.0));
    }
    Ok(v)
}

pub fn parse(text: &str) -> Result<Gear, String> {
    let mut b = Book::new(items(text, HEADER, END, "gear")?);
    let mut g = Gear { title: b.once("title")?.map(|x| x.1).unwrap_or_default(), ..Gear::default() };
    let got = b.need("module", "The normal module, as in 3 mm.")?;
    g.module = pos("module", &got, Kind::LENGTH)?;
    let got = b.need("pressure angle", "The normal pressure angle, as in 20 deg.")?;
    g.alpha_n = angle("pressure angle", &got)?;
    if !(g.alpha_n > 0. && g.alpha_n < 45f64.to_radians()) {
        return Err(format!("line {}: the pressure angle has to be above 0 and below 45 deg.", got.0));
    }
    let got = b.need("helix angle", "Say 0 deg for a spur gear.")?;
    g.beta = angle("helix angle", &got)?;
    if !(0. ..45f64.to_radians()).contains(&g.beta) {
        return Err(format!("line {}: the helix angle has to be from 0 deg up to, not including, 45 deg.", got.0));
    }
    let got = b.need("addendum coefficient", "The height of the tooth above the pitch circle in modules, 1 for the usual tooth.")?;
    g.ha = plain("addendum coefficient", &got)?;
    if !(g.ha > 0. && g.ha <= 2.) {
        return Err(format!("line {}: the addendum coefficient has to be above 0 and at most 2.", got.0));
    }
    let got = b.need("pinion teeth", "The number of teeth of the pinion.")?;
    g.z1 = teeth("pinion teeth", &got)?;
    let got = b.need("gear teeth", "The number of teeth of the gear.")?;
    g.z2 = teeth("gear teeth", &got)?;
    let got = b.need("face width", "The face width of the gears.")?;
    g.width = pos("face width", &got, Kind::LENGTH)?;
    let (torque, power, speed) = (b.once("torque")?, b.once("power")?, b.once("speed")?);
    g.torque = match (torque, power, speed) {
        (Some(t), None, None) => Some(pos("torque", &t, Kind::MOMENT)?),
        (None, Some(p), Some(s)) => {
            let (p, s) = (pos("power", &p, Kind::POWER)?, pos("speed", &s, Kind::RATE)?);
            Some(p / (2. * PI * s))
        }
        (None, None, None) => None,
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => return Err("the load is given as a torque and as a power or a speed. Use one way.".into()),
        (None, Some(_), None) => return Err("a power is given and no speed. Say the speed of the pinion, as in 1450 rpm.".into()),
        (None, None, Some(_)) => return Err("a speed is given and no power or torque.".into()),
    };
    if let Some(m) = b.once("minimum contact ratio")? {
        let v = plain("minimum contact ratio", &m)?;
        if v < 1. {
            return Err(format!("line {}: the minimum contact ratio is 1 or more: a contact ratio under 1 always fails.", m.0));
        }
        g.min_epsilon = Some(v);
    }
    let opt = |b: &mut Book, key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(x) => Ok(Some(pos(key, &x, Kind::NUMBER)?)),
            None => Ok(None),
        }
    };
    g.ka = opt(&mut b, "application factor")?;
    g.kv = opt(&mut b, "dynamic factor")?;
    g.km = opt(&mut b, "load distribution factor")?;
    g.ks = opt(&mut b, "size factor")?;
    g.kb = opt(&mut b, "rim thickness factor")?;
    // They multiply the load here. An older form divides by a dynamic factor of 1 or less: such a number typed here makes the stress too low.
    for (name, v) in [("application factor", g.ka), ("dynamic factor", g.kv), ("load distribution factor", g.km), ("rim thickness factor", g.kb)] {
        if let Some(v) = v.filter(|v| *v < 1.) {
            return Err(format!("the {name} is {}. It multiplies the load here, so it is 1 or more. If your formula divides by it, type 1 over it.", number(v)));
        }
    }
    g.j1 = opt(&mut b, "pinion geometry factor")?;
    g.j2 = opt(&mut b, "gear geometry factor")?;
    for (name, v) in [("pinion geometry factor", g.j1), ("gear geometry factor", g.j2)] {
        if let Some(v) = v.filter(|v| *v > 1.) {
            return Err(format!("the {name} is {}. J is a share under 1, near 0.2 to 0.6: the stress is divided by it.", number(v)));
        }
    }
    let press = |b: &mut Book, key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(x) => Ok(Some(pos(key, &x, Kind::PRESSURE)?)),
            None => Ok(None),
        }
    };
    g.e1 = press(&mut b, "pinion modulus")?;
    g.e2 = press(&mut b, "gear modulus")?;
    g.bend1 = press(&mut b, "pinion allowable bending stress")?;
    g.bend2 = press(&mut b, "gear allowable bending stress")?;
    g.contact1 = press(&mut b, "pinion allowable contact stress")?;
    g.contact2 = press(&mut b, "gear allowable contact stress")?;
    for (key, slot) in [("pinion poisson ratio", 1), ("gear poisson ratio", 2)] {
        if let Some(x) = b.once(key)? {
            let v = plain(key, &x)?;
            if !(v > 0. && v <= 0.5) {
                return Err(format!("line {}: Poisson's ratio {} is above 0 and at most 0.5.", x.0, number(v)));
            }
            if slot == 1 { g.nu1 = Some(v) } else { g.nu2 = Some(v) }
        }
    }
    b.finish("title, module, pressure angle, helix angle, addendum coefficient, pinion teeth, gear teeth, face width, torque, power, speed, minimum contact ratio, application factor, dynamic factor, load distribution factor, size factor, rim thickness factor, pinion geometry factor, gear geometry factor, pinion modulus, pinion poisson ratio, gear modulus, gear poisson ratio, pinion allowable bending stress, gear allowable bending stress, pinion allowable contact stress, gear allowable contact stress")?;
    Ok(g)
}

#[derive(Debug, Clone)]
pub struct Geometry {
    pub alpha_t: f64,
    pub beta_b: f64,
    pub m_t: f64,
    pub d1: f64,
    pub d2: f64,
    pub db1: f64,
    pub db2: f64,
    pub da1: f64,
    pub da2: f64,
    pub a: f64,
    pub eps_alpha: f64,
    pub eps_beta: f64,
    pub z_min: f64,
    /// sqrt(ra^2 - rb^2) of each gear, and a sin(alpha_t).
    pub tip_path: (f64, f64),
    pub line: f64,
    pub z_h: f64,
}

pub fn geometry(g: &Gear) -> Result<Geometry, String> {
    let (cb, sb) = (g.beta.cos(), g.beta.sin());
    let alpha_t = (g.alpha_n.tan() / cb).atan();
    let m_t = g.module / cb;
    let (d1, d2) = (g.z1 * m_t, g.z2 * m_t);
    let (db1, db2) = (d1 * alpha_t.cos(), d2 * alpha_t.cos());
    let (da1, da2) = (d1 + 2. * g.ha * g.module, d2 + 2. * g.ha * g.module);
    let a = 0.5 * (d1 + d2);
    let (rb1, rb2, ra1, ra2) = (0.5 * db1, 0.5 * db2, 0.5 * da1, 0.5 * da2);
    if ra1 <= rb1 || ra2 <= rb2 {
        return Err("the tip circle of a gear is inside its base circle: there is no involute tooth.".into());
    }
    let (p1, p2) = ((ra1 * ra1 - rb1 * rb1).sqrt(), (ra2 * ra2 - rb2 * rb2).sqrt());
    let line = a * alpha_t.sin();
    let eps_alpha = (p1 + p2 - line) / (PI * m_t * alpha_t.cos());
    let eps_beta = g.width * sb / (PI * g.module);
    let beta_b = (sb * g.alpha_n.cos()).asin();
    let z_min = 2. * g.ha * cb / (alpha_t.sin() * alpha_t.sin());
    let z_h = (2. * beta_b.cos() / (alpha_t.cos() * alpha_t.sin())).sqrt();
    Ok(Geometry { alpha_t, beta_b, m_t, d1, d2, db1, db2, da1, da2, a, eps_alpha, eps_beta, z_min, tip_path: (p1, p2), line, z_h })
}

pub struct Stresses {
    pub wt: Option<f64>,
    pub bending: (Option<f64>, Option<f64>),
    pub contact: Option<f64>,
    pub z_e: Option<f64>,
}

fn missing(names: &[(&str, bool)]) -> Vec<String> {
    names.iter().filter(|n| !n.1).map(|n| n.0.to_string()).collect()
}

pub fn stresses(g: &Gear, geo: &Geometry) -> Stresses {
    let wt = g.torque.map(|t| 2. * t / geo.d1);
    let bend = |j: Option<f64>| -> Option<f64> { Some(wt? * g.ka? * g.kv? * g.ks? * g.km? * g.kb? / (g.width * geo.m_t * j?)) };
    let z_e = match (g.e1, g.nu1, g.e2, g.nu2) {
        (Some(e1), Some(n1), Some(e2), Some(n2)) => Some((1. / (PI * ((1. - n1 * n1) / e1 + (1. - n2 * n2) / e2))).sqrt()),
        _ => None,
    };
    let contact = (|| -> Option<f64> {
        let u = g.z2 / g.z1;
        Some(z_e? * geo.z_h * (wt? * g.ka? * g.kv? * g.ks? * g.km? / (g.width * geo.d1) * (u + 1.) / u).sqrt())
    })();
    Stresses { wt, bending: (bend(g.j1), bend(g.j2)), contact, z_e }
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics gear FILE.gear [--json]\n";
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match read_file(file) {
        Ok(t) => t,
        Err(e) => return bad(e),
    };
    let g = match parse(&text) {
        Ok(g) => g,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let geo = match geometry(&g) {
        Ok(x) => x,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let s = stresses(&g, &geo);
    let mm = |v: f64| number(v * 1e3);
    let mpa = |v: f64| number(v / 1e6);
    let mut checks: Vec<Check> = vec![];
    // Contact ratio.
    let total = geo.eps_alpha + geo.eps_beta;
    let need = g.min_epsilon.unwrap_or(1.).max(1.);
    checks.push(Check::at_least("contact ratio", total, need, "", format!("total contact ratio {} (transverse {} plus overlap {}) against at least {}{}", number(total), number(geo.eps_alpha), number(geo.eps_beta), number(need), if need == 1. { " (a contact ratio under 1 always fails)" } else { "" })));
    // Undercut and interference.
    for (name, z) in [("pinion", g.z1), ("gear", g.z2)] {
        checks.push(Check::at_least(format!("undercut of the {name}"), z, geo.z_min, "teeth", format!("{} teeth against the {} that a rack cuts without undercut", number(z), number(geo.z_min))));
    }
    checks.push(Check::at_most("interference of the pinion", geo.tip_path.1 * 1e3, geo.line * 1e3, "mm", format!("the tip circle of the gear meets the line of action {} mm from the gear's base circle; the point where the pinion's base circle leaves it is {} mm away", mm(geo.tip_path.1), mm(geo.line))));
    checks.push(Check::at_most("interference of the gear", geo.tip_path.0 * 1e3, geo.line * 1e3, "mm", format!("the tip circle of the pinion meets the line of action {} mm from the pinion's base circle; the point where the gear's base circle leaves it is {} mm away", mm(geo.tip_path.0), mm(geo.line))));
    // Stresses.
    let load_missing = if g.torque.is_none() { vec!["torque (or power and speed)".to_string()] } else { vec![] };
    let common = |extra: &[(&str, bool)]| -> Vec<String> {
        let mut v = load_missing.clone();
        v.extend(missing(&[("application factor", g.ka.is_some()), ("dynamic factor", g.kv.is_some()), ("load distribution factor", g.km.is_some()), ("size factor", g.ks.is_some())]));
        v.extend(missing(extra));
        v
    };
    for (name, j, allow, stress, jname, aname) in [
        ("pinion", g.j1, g.bend1, s.bending.0, "pinion geometry factor", "pinion allowable bending stress"),
        ("gear", g.j2, g.bend2, s.bending.1, "gear geometry factor", "gear allowable bending stress"),
    ] {
        let label = format!("bending stress of the {name}");
        let lack = common(&[("rim thickness factor", g.kb.is_some()), (jname, j.is_some()), (aname, allow.is_some())]);
        match (stress, allow) {
            (Some(sv), Some(al)) => checks.push(Check::at_most(label, sv / 1e6, al / 1e6, "MPa", format!("stress {} MPa against the allowable {} MPa", mpa(sv), mpa(al)))),
            _ => checks.push(Check::not_checked(label, format!("these lines are missing: {}.", lack.join(", ")))),
        }
    }
    for (name, allow, aname) in [("pinion", g.contact1, "pinion allowable contact stress"), ("gear", g.contact2, "gear allowable contact stress")] {
        let label = format!("contact stress of the {name}");
        let lack = common(&[("pinion modulus", g.e1.is_some()), ("pinion poisson ratio", g.nu1.is_some()), ("gear modulus", g.e2.is_some()), ("gear poisson ratio", g.nu2.is_some()), (aname, allow.is_some())]);
        match (s.contact, allow) {
            (Some(sv), Some(al)) => checks.push(Check::at_most(label, sv / 1e6, al / 1e6, "MPa", format!("stress {} MPa against the allowable {} MPa", mpa(sv), mpa(al)))),
            _ => checks.push(Check::not_checked(label, format!("these lines are missing: {}.", lack.join(", ")))),
        }
    }
    let code = verdict::code(&checks);
    let mut notes = vec![
        "Method: external gears without profile shift. Contact ratio, undercut and interference from the involute geometry; bending from your J and load factors; contact stress by Hertz at the pitch point.".to_string(),
        "Every factor and every allowable is the one that you typed. Statics supplies none from a standard.".to_string(),
        "The whole load is taken on one line of contact with the full face width: load sharing and the shorter line of contact of helical teeth belong in your factors.".to_string(),
    ];
    if g.beta > 0. && geo.eps_alpha < 1. {
        notes.push("The transverse contact ratio is under 1: the helical overlap carries the continuity, which your standard may not allow.".into());
    }
    if js {
        let v = json!({
            "result": verdict::result_word(code), "exit": code, "title": g.title,
            "geometry": {"transverse_pressure_angle_deg": geo.alpha_t.to_degrees(), "base_helix_angle_deg": geo.beta_b.to_degrees(), "transverse_module_mm": geo.m_t * 1e3,
                "pitch_diameter_pinion_mm": geo.d1 * 1e3, "pitch_diameter_gear_mm": geo.d2 * 1e3, "base_diameter_pinion_mm": geo.db1 * 1e3, "base_diameter_gear_mm": geo.db2 * 1e3,
                "tip_diameter_pinion_mm": geo.da1 * 1e3, "tip_diameter_gear_mm": geo.da2 * 1e3, "centre_distance_mm": geo.a * 1e3, "ratio": g.z2 / g.z1,
                "transverse_contact_ratio": geo.eps_alpha, "overlap_ratio": geo.eps_beta, "total_contact_ratio": total, "least_teeth_without_undercut": geo.z_min},
            "load": {"tangential_force_n": s.wt, "z_h": geo.z_h, "z_e_sqrt_mpa": s.z_e.map(|z| z / 1e3)},
            "stress_mpa": {"bending_pinion": s.bending.0.map(|v| v / 1e6), "bending_gear": s.bending.1.map(|v| v / 1e6), "contact": s.contact.map(|v| v / 1e6)},
            "checks": verdict::checks_json(&checks), "notes": notes,
        });
        return pretty(&v, code);
    }
    let mut t = format!("Gear pair{}: {} and {} teeth, module {} mm, ratio {}\n", if g.title.is_empty() { String::new() } else { format!(" {}", g.title) }, number(g.z1), number(g.z2), mm(g.module), number(g.z2 / g.z1));
    t += &format!("Pitch diameters {} and {} mm, base {} and {} mm, tip {} and {} mm, centre distance {} mm\n", mm(geo.d1), mm(geo.d2), mm(geo.db1), mm(geo.db2), mm(geo.da1), mm(geo.da2), mm(geo.a));
    t += &format!("Transverse pressure angle {} deg, contact ratio {} (overlap {}), total {}, least teeth without undercut {}\n", number(geo.alpha_t.to_degrees()), number(geo.eps_alpha), number(geo.eps_beta), number(total), number(geo.z_min));
    if let Some(w) = s.wt {
        t += &format!("Tangential force {} N; Z_H {}{}\n", number(w), number(geo.z_h), s.z_e.map_or(String::new(), |z| format!(", Z_E {} sqrt(MPa)", number(z / 1e3))));
    }
    t += &verdict::checks_text(&checks);
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
