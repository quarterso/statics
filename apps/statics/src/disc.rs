//! Row 210: burst margin of a spinning disc from the average hoop stress and the strength of the material: `statics disc FILE.disc [--json]`.
//!
//! ```text
//! Statics disc 1
//! unit = mm                  the length unit of the profile cells that carry none
//! density = 7800 kg/m3
//! bore = solid               or a radius such as 20 mm; it has to be the first radius of the profile
//! speed = 10000 rpm          the operating speed
//! overspeed = 12000 rpm      the speed that the margin is worked at
//! strength = 900 MPa         the tensile strength at the temperature of the disc
//! utilisation = 0.85         the part of the strength that the average hoop stress may reach at burst: yours, never assumed
//! rim load = 50 kN/m         optional: the outward pull of blades or a rim, per length of the outer circumference, at the operating speed
//! profile: 0 | 20            radius | thickness, the thickness runs in a straight line between rows
//! profile: 200 | 20
//! end of the disc
//! ```
//! The average tangential stress comes from the balance of the two halves of the disc, which needs no stress distribution:
//!   sigma_avg = (rho · w² · ∫ r² t dr + P · r_o) / ∫ t dr   (a uniform solid disc gives rho · w² · R² / 3)
//! Burst is taken when sigma_avg reaches utilisation · strength. The average is as the speed squared (the rim load is taken to grow
//! with the square of the speed, as the pull of blades does), so burst speed = speed · sqrt(utilisation · strength / sigma_avg), and the
//! margin at the overspeed is MS = utilisation · strength / sigma_avg(overspeed) - 1, which is also (burst speed / overspeed)² - 1.
//! The method is the usual average-stress burst rule for discs (Robinson's, in turbomachinery texts); no book was opened.

use quarter_units::{number, read, units, Kind};
use serde_json::json;

pub const HEADER: &str = "Statics disc 1";
pub const END: &str = "end of the disc";
const TOL: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct Disc {
    pub title: String,
    pub density: f64,
    /// The bore radius in m, or None for a solid disc.
    pub bore: Option<f64>,
    /// In rad/s.
    pub speed: f64,
    pub overspeed: f64,
    pub strength: f64,
    pub utilisation: f64,
    pub rim: f64,
    pub has_rim: bool,
    /// Radius and thickness in m.
    pub profile: Vec<(f64, f64)>,
}

fn once(slot: &mut Option<(usize, String)>, n: usize, name: &str, v: &str) -> Result<(), String> {
    if slot.replace((n, v.to_string())).is_some() { Err(format!("line {n}: {name} is there twice.")) } else { Ok(()) }
}

pub fn parse(text: &str) -> Result<Disc, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
    let Some(first) = lines.first() else { return Err("the file is empty.".into()) };
    if first.1 != HEADER { return Err(format!("line {}: this is not a disc file. It has to begin with the line \"{HEADER}\".", first.0)) }
    if lines.len() < 2 || lines[lines.len() - 1].1 != END { return Err(format!("the file does not end with the line \"{END}\", so it may be cut.")) }
    let names = ["title", "unit", "density", "bore", "speed", "overspeed", "strength", "utilisation", "rim load"];
    let mut slots: Vec<Option<(usize, String)>> = vec![None; names.len()];
    let mut rows: Vec<(usize, String)> = vec![];
    for (n, l) in &lines[1..lines.len() - 1] {
        let Some(at) = l.find([':', '=']) else { return Err(format!("line {n}: \"{l}\" is not understood. Known lines: {}, profile.", names.join(", "))) };
        let key = l[..at].split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let val = l[at + 1..].trim();
        if key == "profile" { rows.push((*n, val.to_string())); continue }
        let Some(k) = names.iter().position(|x| *x == key) else { return Err(format!("line {n}: \"{key}\" is not known. Known lines: {}, profile.", names.join(", "))) };
        once(&mut slots[k], *n, &format!("the line \"{key}\""), val)?;
    }
    let get = |k: usize, hint: &str| -> Result<(usize, String), String> { slots[k].clone().ok_or_else(|| format!("the line \"{}\" is missing. {hint}", names[k])) };
    let unit = get(1, "Nothing is taken for the length unit of the profile: say \"unit = mm\".")?.1;
    let to_m = match units(&unit) { Some((f, k)) if k == Kind::LENGTH => f, _ => return Err(format!("the unit \"{unit}\" is not a length unit.")) };
    // The unit of the profile is not the one of the other lines, which are read in kg/m3, MPa and N/m when they have none.
    let word = |k: usize| slots[k].as_ref().map_or("", |s| s.1.as_str());
    crate::nounit::mixed(&[("the line \"unit\"", unit.as_str()), ("the line \"density\"", word(2)), ("the line \"strength\"", word(6)), ("the line \"rim load\"", word(8))])?;
    let one = |k: usize, kind: Kind, plain: &str, hint: &str| -> Result<f64, String> {
        let (n, v) = get(k, hint)?;
        let x = read(&v, kind, plain).map_err(|e| format!("line {n}: {} \"{v}\": {e}", names[k]))?;
        if x <= 0. { return Err(format!("line {n}: the {} has to be more than 0.", names[k])) }
        Ok(x)
    };
    let density = one(2, Kind::DENSITY, "kg/m3", "Nothing is taken for the density.")?;
    let speed = one(4, Kind::RATE, "rpm", "")? * std::f64::consts::TAU;
    let overspeed = one(5, Kind::RATE, "rpm", "The margin is worked at a speed that you name.")? * std::f64::consts::TAU;
    let strength = one(6, Kind::PRESSURE, "MPa", "Nothing is taken for the strength of the material.")?;
    let utilisation = one(7, Kind::NUMBER, "", "The utilisation factor is never assumed: it is the part of the strength that the average hoop stress may reach at burst, from your rules or your tests.")?;
    if utilisation > 1. { return Err("the utilisation factor is at most 1: the average stress cannot be allowed to reach more than the strength.".into()) }
    if overspeed < speed { return Err("the overspeed is below the operating speed.".into()) }
    let (rim, has_rim) = match &slots[8] {
        Some((n, v)) => (read(v, Kind::LINE_LOAD, "N/m").map_err(|e| format!("line {n}: rim load \"{v}\": {e}"))?, true),
        None => (0., false),
    };
    if rim < 0. { return Err("the rim load is negative.".into()) }
    let (bn, bv) = get(3, "Say \"bore = solid\" or give the radius of the bore.")?;
    let bore = if bv.eq_ignore_ascii_case("solid") { None } else {
        let r = read(&bv, Kind::LENGTH, &unit).map_err(|e| format!("line {bn}: bore \"{bv}\": {e}"))?;
        if r <= 0. { return Err(format!("line {bn}: the bore radius has to be more than 0. Say \"solid\" for a disc without a bore.")) }
        Some(r)
    };
    if rows.len() < 2 { return Err("the profile needs at least two rows: radius | thickness.".into()) }
    let mut profile: Vec<(f64, f64)> = vec![];
    for (n, p) in &rows {
        let f: Vec<&str> = p.split('|').map(str::trim).collect();
        if f.len() != 2 { return Err(format!("line {n}: a profile row has two fields: radius | thickness.")) }
        let mut v = [0.; 2];
        for (k, name) in ["radius", "thickness"].iter().enumerate() {
            if f[k].is_empty() { return Err(format!("line {n}: the {name} is blank. A blank is not 0.")) }
            v[k] = read(f[k], Kind::LENGTH, &unit).map_err(|e| format!("line {n}: the {name} \"{}\": {e}", f[k]))?;
        }
        let _ = to_m;
        if v[0] < 0. { return Err(format!("line {n}: the radius is negative.")) }
        if v[1] <= 0. { return Err(format!("line {n}: the thickness has to be more than 0.")) }
        if let Some(last) = profile.last() { if v[0] <= last.0 { return Err(format!("line {n}: the radii have to rise from row to row.")) } }
        profile.push((v[0], v[1]));
    }
    let r0 = profile[0].0;
    match bore {
        None if r0 != 0. => return Err(format!("the disc is solid, and the profile begins at radius {} m, not at 0.", number(r0))),
        Some(b) if (r0 - b).abs() > 1e-9 * b => return Err(format!("the bore radius is {} m and the profile begins at {} m. They have to be the same.", number(b), number(r0))),
        _ => {}
    }
    let title = slots[0].as_ref().map(|s| s.1.clone()).unwrap_or_default();
    Ok(Disc { title, density, bore, speed, overspeed, strength, utilisation, rim, has_rim, profile })
}

/// The integrals of t dr and of r² t dr over the profile, with the thickness straight between rows.
pub fn integrals(p: &[(f64, f64)]) -> (f64, f64) {
    let (mut i0, mut i2) = (0., 0.);
    for w in p.windows(2) {
        let ((r1, t1), (r2, t2)) = (w[0], w[1]);
        let s = (t2 - t1) / (r2 - r1);
        i0 += (t1 + t2) / 2. * (r2 - r1);
        i2 += (t1 - s * r1) * (r2.powi(3) - r1.powi(3)) / 3. + s * (r2.powi(4) - r1.powi(4)) / 4.;
    }
    (i0, i2)
}

pub struct Answer {
    pub avg_speed: f64,
    pub avg_over: f64,
    pub allowed: f64,
    pub burst_speed: f64,
    pub margin: f64,
    pub i0: f64,
    pub i2: f64,
}

pub fn work(d: &Disc) -> Result<Answer, String> {
    let (i0, i2) = integrals(&d.profile);
    let ro = d.profile[d.profile.len() - 1].0;
    let at = |w: f64| (d.density * w * w * i2 + d.rim * (w / d.speed).powi(2) * ro) / i0;
    let (avg_speed, avg_over) = (at(d.speed), at(d.overspeed));
    let allowed = d.utilisation * d.strength;
    let a = Answer { avg_speed, avg_over, allowed, burst_speed: d.speed * (allowed / avg_speed).sqrt(), margin: allowed / avg_over - 1., i0, i2 };
    if ![a.avg_speed, a.avg_over, a.burst_speed, a.margin].iter().all(|v| v.is_finite()) { return Err("the numbers are too large: the result is not a number.".into()) }
    Ok(a)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics disc FILE.disc [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") { return bad(format!("{file} is not known.\n{usage}")) }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let d = match parse(&text) { Ok(d) => d, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&d) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let (res, code) = if a.margin < -TOL { ("fail", 3) } else { ("pass", 0) };
    let rpm = |w: f64| w * 60. / std::f64::consts::TAU;
    let mut notes: Vec<String> = vec![format!("The profile is taken as straight lines between its rows. {}", if d.has_rim { "The rim load was taken to grow with the square of the speed, as the pull of blades does." } else { "No rim load was given, so none is counted." })];
    if d.bore.is_some() { notes.push("The disc has a bore, where the hoop stress is higher than the average (about twice it, for a thin disc with a small bore). Only the average is held against the strength here, and the utilisation factor has to cover that.".into()) }
    notes.push("Not in this sum: brittle material and cracks, holes and notches off the bore, temperature that varies over the disc, and creep. The strength and the utilisation factor were used as written.".into());
    if js {
        let v = json!({"result": res, "exit": code, "title": d.title, "average_hoop_stress_at_speed_pa": a.avg_speed, "average_hoop_stress_at_overspeed_pa": a.avg_over, "allowed_average_stress_pa": a.allowed, "utilisation": d.utilisation, "burst_speed_rpm": rpm(a.burst_speed), "overspeed_rpm": rpm(d.overspeed), "speed_rpm": rpm(d.speed), "burst_over_overspeed": a.burst_speed / d.overspeed, "margin": a.margin, "bore": d.bore, "rim_load_n_per_m": d.rim, "integral_t_dr_m2": a.i0, "integral_r2_t_dr_m4": a.i2, "notes": notes});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mpa = |v: f64| format!("{} MPa", number(v / 1e6));
    let mut t = format!("Disc burst margin{}: {}, {} points in the profile, utilisation factor {}\n", if d.title.is_empty() { String::new() } else { format!(" of {}", d.title) }, if d.bore.is_some() { "with a bore" } else { "solid" }, d.profile.len(), number(d.utilisation));
    t += &format!("Average hoop stress {} at {} rpm and {} at the overspeed {} rpm\n", mpa(a.avg_speed), number(rpm(d.speed)), mpa(a.avg_over), number(rpm(d.overspeed)));
    t += &format!("Burst when the average reaches {} x {} = {}: burst speed {} rpm, {} times the overspeed\n", number(d.utilisation), mpa(d.strength), mpa(a.allowed), number(rpm(a.burst_speed)), number(a.burst_speed / d.overspeed));
    t += &format!("{}, margin at the overspeed {} (MS = allowed average stress / average stress at the overspeed - 1)\n", if code == 0 { "PASS" } else { "FAIL" }, number(a.margin));
    notes.iter().for_each(|n| t += &format!("{n}\n"));
    (t, String::new(), code)
}
