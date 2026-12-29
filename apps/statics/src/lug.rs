//! Row 164: a lug under an axial and a transverse load: net tension, bearing and shear-out, combined by the interaction with the exponent
//! 1.6, and the pin if there is one: `statics lug FILE.lug [--json]`.
//!
//! ```text
//! Statics lug 1
//! title = invented test lug
//! width = 40 mm                    W, at the hole
//! hole diameter = 10 mm            D
//! edge distance = 20 mm            e: from the middle of the hole to the end of the lug (a round end: half the width)
//! thickness = 6 mm
//! tensile strength = 300 MPa       Ftu of the lug material
//! bearing strength = 500 MPa       Fbru: the bearing allowable that goes with this e / D, from your data
//! shear strength = 180 MPa         Fsu of the lug material
//! efficiency net tension = 0.9     Kt, from your chart, above 0 and at most 1
//! efficiency shear-out = 0.8       Ksh, the same
//! efficiency transverse = 0.5      Ktr: the transverse load that Ftu D t carries, as a part, the same. It belongs to the
//!                                  area ratio of this lug (the metal beside and beyond the hole over D t), so to its width too
//! axial load = 10 kN               0 or more: a lug is judged by the size of the loads
//! transverse load = 2 kN
//! factor of safety = 1.5
//! fitting factor = 1.15            1 or more
//! pin diameter = 10 mm             optional, and then all of the next four are needed
//! pin shear strength = 600 MPa
//! pin shear planes = 2             1 or 2
//! pin bending strength = 1000 MPa  the stress that the pin may take in bending: yours
//! pin moment arm = 5 mm            the lever of the load on the pin
//! end of the lug
//! ```
//! Instead of the three efficiency lines: `efficiency = simple conservative set`. These are low values of Statics' own (0.6 net tension,
//! 0.6 shear-out, 0.4 transverse), not from a chart or a book. They are a first look and are said in the answer; type your chart's values
//! for a real lug. A transverse load gets no PASS from this set: what it can carry falls with the metal beside the hole, down to nothing for a narrow
//! lug, and one number for every width cannot be low enough. It is Not checked, or FAIL when the load is over all that this lug could carry (below).
//! Area ratio, for the transverse load: 6 / (3/A1 + 1/A2 + 1/A3 + 1/A4) over D t, with A1 and A4 the metal beside the hole at 45 degrees, t (W/2 - D/2 cos 45°),
//! A2 beside the middle of the hole, t (W - D)/2, and A3 to the end, t (e - D/2) (the usual mean, from memory, for a square end; a round end has less).
//! The curves of the charts lie near that ratio while it is small. A typed efficiency transverse of more than 1.5 times the ratio is Not checked: it
//! belongs to another lug. The 1.5 is a choice of Statics. For the simple set the most that a lug could carry is taken with 1.5 times the ratio,
//! from 0.4 to 1: a load over that is FAIL, and between the two nothing is known.
//! Capacities (all in N): net tension Ptu = Kt · Ftu · (W - D) · t; bearing Pbr = Fbru · d · t with d the pin diameter, or D without a pin;
//! shear-out Pso = Ksh · 2 · Fsu · t · (e - D/2) (two planes from the hole to the end); transverse Ptr = Ktr · Ftu · D · t. The axial
//! capacity Pa is the smallest of the first three. The design loads are the loads times the factor of safety and the fitting factor.
//! Interaction: Ra = P / Pa, Rtr = Q / Ptr, Ra^1.6 + Rtr^1.6 <= 1; the margin is the load factor less one, (Ra^1.6 + Rtr^1.6)^(-1/1.6) - 1.
//! Pin: the resultant of the design loads over the shear planes (pi d² / 4 each), and the bending stress M / (pi d³ / 32) with M the
//! resultant times the arm; both against the pin strengths typed. Not in this sum: fatigue, a pin that does not fit, friction, a lug
//! in single shear with bending, and thermal loads. An edge distance under one hole diameter is Not checked: the bearing allowable
//! that you typed belongs to the e / D of your data.

use quarter_units::Kind;
use serde_json::json;

use crate::field::{bare, items, n, plain, pos, qty, Book};
use crate::margins::Say;

pub const HEADER: &str = "Statics lug 1";
pub const END: &str = "end of the lug";
const TOL: f64 = 1e-12;
const EXPONENT: f64 = 1.6;
const SIMPLE: (f64, f64, f64) = (0.6, 0.6, 0.4);
/// How far over the area ratio an efficiency transverse is believed.
const OVER: f64 = 1.5;

#[derive(Debug, Clone)]
pub struct Pin {
    pub d: f64,
    pub fsu: f64,
    pub planes: f64,
    pub fb: f64,
    pub arm: f64,
}

#[derive(Debug, Clone)]
pub struct Lug {
    pub title: String,
    pub w: f64,
    pub d: f64,
    pub e: f64,
    pub t: f64,
    pub ftu: f64,
    pub fbru: f64,
    pub fsu: f64,
    pub kt: f64,
    pub ksh: f64,
    pub ktr: f64,
    pub simple: bool,
    pub p: f64,
    pub q: f64,
    pub fs: f64,
    pub ff: f64,
    pub pin: Option<Pin>,
}

pub fn parse(text: &str) -> Result<Lug, String> {
    let mut b = Book::new(items(text, HEADER, END, "lug")?);
    let known = "title, width, hole diameter, edge distance, thickness, tensile strength, bearing strength, shear strength, efficiency (or the three efficiency lines), axial load, transverse load, factor of safety, fitting factor, pin diameter, pin shear strength, pin shear planes, pin bending strength, pin moment arm";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut p = |key: &str, kind: Kind, hint: &str| -> Result<f64, String> {
        let g = b.need(key, hint)?;
        pos(key, &g, kind)
    };
    let w = p("width", Kind::LENGTH, "Nothing is taken for a size.")?;
    let d = p("hole diameter", Kind::LENGTH, "Nothing is taken for a size.")?;
    let e = p("edge distance", Kind::LENGTH, "Nothing is taken for a size.")?;
    let t = p("thickness", Kind::LENGTH, "Nothing is taken for a size.")?;
    let ftu = p("tensile strength", Kind::PRESSURE, "Nothing is taken for a strength.")?;
    let fbru = p("bearing strength", Kind::PRESSURE, "Nothing is taken for a strength.")?;
    let fsu = p("shear strength", Kind::PRESSURE, "Nothing is taken for a strength.")?;
    if w <= d {
        return Err("the width is not more than the hole diameter: there is no net section.".into());
    }
    if e <= d / 2. {
        return Err("the edge distance is not more than half the hole diameter: the hole would break through the end.".into());
    }
    let simple = match b.once("efficiency")? {
        Some(g) if g.1.to_lowercase() == "simple conservative set" => true,
        Some(g) => return Err(format!("line {}: efficiency \"{}\" is not known. Say simple conservative set, or type the three efficiency lines.", g.0, g.1)),
        None => false,
    };
    let mut eff = |key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) => {
                let v = plain(key, &g)?;
                if v <= 0. || v > 1. {
                    return Err(format!("line {}: the {key} {} has to be above 0 and at most 1.", g.0, n(v)));
                }
                Ok(Some(v))
            }
            None => Ok(None),
        }
    };
    let typed = (eff("efficiency net tension")?, eff("efficiency shear-out")?, eff("efficiency transverse")?);
    let (kt, ksh, ktr) = match (simple, typed) {
        (true, (None, None, None)) => SIMPLE,
        (true, _) => return Err("the efficiency is said to be the simple conservative set, and efficiency lines are typed too. Which one counts is not known.".into()),
        (false, (Some(a), Some(c), Some(d))) => (a, c, d),
        (false, _) => return Err("the efficiencies are missing. Type all three (efficiency net tension, efficiency shear-out, efficiency transverse), or say \"efficiency = simple conservative set\".".into()),
    };
    let mut load = |key: &str| -> Result<f64, String> {
        let g = b.need(key, "Give both loads; write 0 for one that is not there.")?;
        let v = qty(key, &g, Kind::FORCE)?;
        if v < 0. {
            return Err(format!("line {}: the {key} is negative. Type its size as a positive number.", g.0));
        }
        Ok(v)
    };
    let (pl, ql) = (load("axial load")?, load("transverse load")?);
    if pl == 0. && ql == 0. {
        return Err("both loads are 0: there is nothing to check.".into());
    }
    let g = b.need("factor of safety", "Nothing is taken for the factor of safety.")?;
    let fs = crate::roundout::factor("factor of safety", &g)?;
    let g = b.need("fitting factor", "Nothing is taken for the fitting factor: type 1 if there is none.")?;
    let ff = pos("fitting factor", &g, Kind::NUMBER)?;
    if ff < 1. {
        return Err(format!("line {}: the fitting factor {} is under 1.", g.0, n(ff)));
    }
    let pin = match b.once("pin diameter")? {
        None => None,
        Some(g) => {
            let pd = pos("pin diameter", &g, Kind::LENGTH)?;
            if pd > d * (1. + 1e-9) {
                return Err(format!("line {}: the pin is thicker than the hole.", g.0));
            }
            let (fs_, fb, arm) = (
                { let h = b.need("pin shear strength", "A pin is given: its strengths and arm are needed too.")?; pos("pin shear strength", &h, Kind::PRESSURE)? },
                { let h = b.need("pin bending strength", "A pin is given: its strengths and arm are needed too.")?; pos("pin bending strength", &h, Kind::PRESSURE)? },
                { let h = b.need("pin moment arm", "A pin is given: its strengths and arm are needed too.")?; pos("pin moment arm", &h, Kind::LENGTH)? },
            );
            let h = b.need("pin shear planes", "Say 1 or 2.")?;
            let planes = bare("pin shear planes", h.0, &h.1)?;
            if planes != 1. && planes != 2. {
                return Err(format!("line {}: the pin shear planes have to be 1 or 2.", h.0));
            }
            Some(Pin { d: pd, fsu: fs_, planes, fb, arm })
        }
    };
    b.finish(known)?;
    Ok(Lug { title, w, d, e, t, ftu, fbru, fsu, kt, ksh, ktr, simple, p: pl, q: ql, fs, ff, pin })
}

#[derive(Debug, Clone)]
pub struct PinOut {
    pub resultant: f64,
    pub tau: f64,
    pub shear_margin: f64,
    pub sigma: f64,
    pub bend_margin: f64,
}

pub struct Answer {
    pub f: f64,
    pub pd: f64,
    pub qd: f64,
    /// Name and capacity of net tension, bearing and shear-out.
    pub modes: [(&'static str, f64); 3],
    pub pa: f64,
    pub critical: &'static str,
    pub ptr: f64,
    pub ra: f64,
    pub rtr: f64,
    pub r: f64,
    pub margin: f64,
    pub axial_margins: Option<[f64; 3]>,
    pub pin: Option<PinOut>,
    pub short_edge: bool,
    /// A transverse load on the built-in set, which does not know the width.
    pub side_unknown: bool,
    /// The metal around the hole over D t.
    pub area_ratio: f64,
    /// A typed efficiency transverse that is far over the area ratio.
    pub side_over: bool,
    pub say: Say,
}

pub fn work(l: &Lug) -> Result<Answer, String> {
    let f = l.fs * l.ff;
    let (pd, qd) = (l.p * f, l.q * f);
    let db = l.pin.as_ref().map_or(l.d, |p| p.d);
    let ptu = l.kt * l.ftu * (l.w - l.d) * l.t;
    let pbr = l.fbru * db * l.t;
    let pso = l.ksh * 2. * l.fsu * l.t * (l.e - l.d / 2.);
    let ptr = l.ktr * l.ftu * l.d * l.t;
    let modes = [("net tension", ptu), ("bearing", pbr), ("shear-out", pso)];
    let mut crit = modes[0];
    for m in &modes[1..] {
        if m.1 < crit.1 {
            crit = *m;
        }
    }
    let pa = crit.1;
    let (ra, rtr) = (pd / pa, qd / ptr);
    let r = ra.powf(EXPONENT) + rtr.powf(EXPONENT);
    let margin = r.powf(-1. / EXPONENT) - 1.;
    let axial_margins = if pd > 0. { Some([ptu / pd - 1., pbr / pd - 1., pso / pd - 1.]) } else { None };
    let pin = l.pin.as_ref().map(|p| {
        let res = pd.hypot(qd);
        let tau = res / (p.planes * std::f64::consts::PI * p.d * p.d / 4.);
        let sigma = res * p.arm / (std::f64::consts::PI * p.d.powi(3) / 32.);
        PinOut { resultant: res, tau, shear_margin: p.fsu / tau - 1., sigma, bend_margin: p.fb / sigma - 1. }
    });
    let short_edge = l.e < l.d;
    let side_unknown = l.simple && l.q > 0.;
    let ring = l.w / 2. - l.d / 2. * std::f64::consts::FRAC_1_SQRT_2;
    let area_ratio = 6. / (4. / ring + 2. / (l.w - l.d) + 1. / (l.e - l.d / 2.)) / l.d;
    let side_over = !l.simple && l.q > 0. && l.ktr > OVER * area_ratio;
    // The built-in 0.4 is a low value: only a load over the most that this lug could have is a FAIL.
    let most = if l.simple { (OVER * area_ratio).clamp(l.ktr, 1.) } else { l.ktr };
    let fails = ra.powf(EXPONENT) + (rtr * l.ktr / most).powf(EXPONENT);
    let fails = fails.powf(-1. / EXPONENT) - 1. < -TOL;
    let all = [pa, ptr, r, margin, area_ratio];
    if !all.iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    let pin_bad = pin.as_ref().is_some_and(|p| p.shear_margin < -TOL || p.bend_margin < -TOL);
    let say = if fails || pin_bad { Say::Fail } else if short_edge || side_unknown || side_over { Say::NotChecked } else { Say::Pass };
    Ok(Answer { f, pd, qd, modes, pa, critical: crit.0, ptr, ra, rtr, r, margin, axial_margins, pin, short_edge, side_unknown, area_ratio, side_over, say })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics lug FILE.lug [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let l = match parse(&text) { Ok(l) => l, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&l) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let code = match a.say { Say::Pass => 0, Say::Fail => 3, Say::NotChecked => 5 };
    let word = match a.say { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" };
    let mut notes = vec![
        format!("Method: net tension, bearing and shear-out capacities, combined as Ra^{EXPONENT} + Rtr^{EXPONENT} <= 1 (the usual lug interaction). The margin is the load factor less one."),
        format!("The design loads are the loads times the factor of safety {} and the fitting factor {}.", n(l.fs), n(l.ff)),
    ];
    if l.simple {
        notes.push(format!("The efficiencies are the simple conservative set of Statics (net tension {}, shear-out {}, transverse {}): low values of our own, not from a chart or a book. Type your chart's values for a real lug.", n(l.kt), n(l.ksh), n(l.ktr)));
    }
    if a.side_unknown {
        notes.push(format!("The transverse load is not checked: the {} of the simple set does not know that this lug has {} mm of metal on each side of a {} mm hole. Its area ratio is {} (a square end; a round one has less). Type the efficiency transverse for it from your chart.", n(l.ktr), n((l.w - l.d) * 1e3 / 2.), n(l.d * 1e3), n(a.area_ratio)));
    } else if l.q > 0. {
        notes.push(format!("The efficiency transverse {} that you typed has to be the one of your chart for the area ratio of this lug, {} (a square end; a round one has less).{}", n(l.ktr), n(a.area_ratio), if a.side_over { " It is far over that ratio, so it is not of this lug, and the transverse load is not checked." } else { "" }));
    }
    if a.short_edge {
        notes.push(format!("The edge distance {} mm is under the hole diameter {} mm: the bearing strength that you typed belongs to the e / D of your data, so a pass is not given.", n(l.e * 1e3), n(l.d * 1e3)));
    }
    notes.push("Not in this sum: fatigue, friction, a pin that does not fit, bending of a single shear lug, thermal loads.".into());
    if js {
        let modes: Vec<_> = a.modes.iter().enumerate().map(|(i, m)| json!({"mode": m.0, "capacity_n": m.1, "margin_axial_only": a.axial_margins.map(|x| x[i])})).collect();
        let pin = a.pin.as_ref().map(|p| json!({"resultant_n": p.resultant, "shear_stress_pa": p.tau, "shear_margin": p.shear_margin, "bending_stress_pa": p.sigma, "bending_margin": p.bend_margin}));
        let v = json!({
            "result": match a.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "not checked" }, "exit": code, "title": l.title,
            "efficiency": {"net_tension": l.kt, "shear_out": l.ksh, "transverse": l.ktr, "simple_conservative_set": l.simple},
            "load_factor_applied": a.f, "design_axial_n": a.pd, "design_transverse_n": a.qd, "modes": modes, "axial_capacity_n": a.pa, "critical_mode": a.critical,
            "transverse_capacity_n": a.ptr, "ra": a.ra, "rtr": a.rtr, "interaction": a.r, "exponent": EXPONENT, "margin": a.margin, "pin": pin, "edge_distance_under_hole_diameter": a.short_edge, "area_ratio": a.area_ratio, "transverse_not_checked": a.side_unknown || a.side_over, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let kn = |v: f64| format!("{} kN", n(v / 1e3));
    let mut t = format!("Lug{}: width {} mm, hole {} mm, edge distance {} mm, {} mm thick; design loads {} axial and {} transverse (factor {})\n", if l.title.is_empty() { String::new() } else { format!(" {}", l.title) }, n(l.w * 1e3), n(l.d * 1e3), n(l.e * 1e3), n(l.t * 1e3), kn(a.pd), kn(a.qd), n(a.f));
    for m in &a.modes {
        t += &format!("  {}: capacity {}\n", m.0, kn(m.1));
    }
    t += &format!("Axial capacity {} (by {}); transverse capacity {}\n", kn(a.pa), a.critical, kn(a.ptr));
    t += &format!("Ra = {}, Rtr = {}, Ra^{EXPONENT} + Rtr^{EXPONENT} = {}\n", n(a.ra), n(a.rtr), n(a.r));
    if let Some(p) = &a.pin {
        t += &format!("Pin: resultant {}, shear stress {} MPa (margin {}), bending stress {} MPa (margin {})\n", kn(p.resultant), n(p.tau / 1e6), n(p.shear_margin), n(p.sigma / 1e6), n(p.bend_margin));
    }
    t += &format!("{word}, margin of the lug {}{}\n", n(a.margin), a.pin.as_ref().map_or(String::new(), |p| format!(", of the pin {} in shear and {} in bending", n(p.shear_margin), n(p.bend_margin))));
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
