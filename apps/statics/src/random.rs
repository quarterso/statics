//! Row 206: random vibration response by Miles' equation: `statics random SPECTRUM.csv --fn HZ --q Q --stress-per-g S --allowable A [--json]`.
//!
//! The spectrum is a table of frequency (Hz) and ASD (g²/Hz), ending with the line `end of the spectrum`. The ASD at the natural
//! frequency is read by a straight line in log-log between the two table points around it. A natural frequency outside the table is
//! Not checked: the spectrum is not known there. Miles' equation, for a single degree of freedom lightly damped with an input that
//! is flat around it: grms = sqrt(pi/2 · fn · Q · ASD(fn)). The three-sigma stress is 3 · grms · (stress per g), held against an
//! allowable: MS = allowable / sigma_3 - 1.
//! The rule for "flat around fn" (a choice of Statics): over the band fn / (1 + 1/(2Q)) to fn · (1 + 1/(2Q)), about the half-power
//! band, the ASD may not change by more than 10 %, and the table has to cover the whole band. A spectrum that is not flat there is
//! said, its grms is shown for information only, and the answer is Not checked. The margin is also worked with the highest ASD of the
//! band: a pass that does not hold there is Not checked. Miles' equation and the three-sigma rule are in any random vibration text
//! (Steinberg, Vibration Analysis for Electronic Equipment, is one); no book was opened.

use quarter_units::{number, read, typed, Kind};
use serde_json::json;

use crate::tab;

pub const END: &str = "end of the spectrum";
/// Miles' equation leaves out 1 / Q² of the mean square: under this Q the response is over what it says by more than 2 %.
const LEAST_Q: f64 = 5.;
/// The ASD may change by this much across the band round fn.
pub const FLAT: f64 = 1.10;
const TOL: f64 = 1e-12;

pub struct Spectrum {
    pub points: Vec<(f64, f64)>,
}

pub fn parse(text: &str) -> Result<Spectrum, String> {
    let cols: [(&str, &[&str]); 2] = [("frequency", &["frequency", "freq", "f", "hz", "frequencyhz", "freqhz", "fhz"]), ("ASD", &["asd", "psd", "asdg2hz", "psdg2hz", "g2hz", "asdg²hz", "psdg²hz", "g²hz"])];
    let t = tab::read(text, END, "spectrum", &cols)?;
    for (k, c) in cols.iter().enumerate() { if t.at[k].is_none() { return Err(format!("the column \"{}\" is missing.", c.0)) } }
    if t.rows.len() < 2 { return Err("the spectrum needs at least two points.".into()) }
    let mut points: Vec<(f64, f64)> = vec![];
    for r in &t.rows {
        let mut v = [0.; 2];
        for (k, c) in cols.iter().enumerate() {
            let s = t.cell(r, k);
            if s.is_empty() { return Err(format!("line {}: the {} is blank. A blank is not 0.", r.line, c.0)) }
            v[k] = typed::number(s).ok_or_else(|| format!("line {}: the {} \"{s}\" is not a number.", r.line, c.0))?;
        }
        if v[0] <= 0. { return Err(format!("line {}: the frequency has to be more than 0.", r.line)) }
        if v[1] <= 0. { return Err(format!("line {}: the ASD has to be more than 0. A straight line in log-log cannot go through 0.", r.line)) }
        if let Some(last) = points.last() { if v[0] <= last.0 { return Err(format!("line {}: the frequencies have to rise from row to row.", r.line)) } }
        points.push((v[0], v[1]));
    }
    Ok(Spectrum { points })
}

impl Spectrum {
    pub fn covers(&self, f: f64) -> bool {
        f >= self.points[0].0 && f <= self.points[self.points.len() - 1].0
    }
    /// The ASD at f, by a straight line in log-log between the table points. Only for a frequency that the table covers.
    pub fn at(&self, f: f64) -> f64 {
        let p = &self.points;
        let k = (0..p.len() - 1).find(|k| f <= p[*k + 1].0).unwrap_or(p.len() - 2);
        let ((f1, w1), (f2, w2)) = (p[k], p[k + 1]);
        w1 * (f / f1).powf((w2 / w1).ln() / (f2 / f1).ln())
    }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics random SPECTRUM.csv --fn HZ --q Q --stress-per-g S --allowable A [--json]\nA stress without a unit is in MPa. When one of the two is in ksi or psi, each needs its unit.\n";
    let (mut file, mut fnat, mut q, mut spg, mut allow, mut js) = (None, None, None, None, None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--json" => { js = true; continue }
            "--fn" => &mut fnat,
            "--q" => &mut q,
            "--stress-per-g" => &mut spg,
            "--allowable" => &mut allow,
            f if !f.starts_with("--") && file.is_none() => { file = Some(f.to_string()); continue }
            _ => return bad(usage.to_string()),
        };
        if slot.is_some() { return bad(format!("{a} is there twice.\n{usage}")) }
        match it.next() { Some(v) => *slot = Some(v.clone()), None => return bad(format!("{a} needs a value.\n{usage}")) }
    }
    let Some(file) = file else { return bad(format!("one spectrum file is needed.\n{usage}")) };
    let need = |v: &Option<String>, name: &str, hint: &str| -> Result<String, String> { v.clone().ok_or_else(|| format!("{name} is not given. {hint}\n{usage}")) };
    let (fs, qs, ss, al) = match (need(&fnat, "--fn", "Nothing is taken for the natural frequency."), need(&q, "--q", "Q is never assumed: take it from a test or say what it is."), need(&spg, "--stress-per-g", "The stress that one g of base acceleration makes at the place that is checked."), need(&allow, "--allowable", "The stress that the material allows.")) {
        (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
        (Err(e), _, _, _) | (_, Err(e), _, _) | (_, _, Err(e), _) | (_, _, _, Err(e)) => return bad(e),
    };
    // 36 ksi beside a 2 that was meant as ksi too: read as 2 MPa it would pass.
    if let Err(e) = crate::nounit::mixed(&[("--stress-per-g", ss.as_str()), ("--allowable", al.as_str())]) { return bad(e) }
    let fnat = match read(&fs, Kind::RATE, "Hz") { Ok(v) if v > 0. => v, Ok(_) => return bad("--fn has to be more than 0.".into()), Err(e) => return bad(format!("--fn: {e}")) };
    let q = match read(&qs, Kind::NUMBER, "") { Ok(v) if v > 0. => v, Ok(_) => return bad("--q has to be more than 0.".into()), Err(e) => return bad(format!("--q: {e}")) };
    let spg = match read(&ss, Kind::PRESSURE, "MPa") { Ok(v) if v > 0. => v, Ok(_) => return bad("--stress-per-g has to be more than 0.".into()), Err(e) => return bad(format!("--stress-per-g: {e}")) };
    let allow = match read(&al, Kind::PRESSURE, "MPa") { Ok(v) if v > 0. => v, Ok(_) => return bad("--allowable has to be more than 0.".into()), Err(e) => return bad(format!("--allowable: {e}")) };
    let text = match quarter_report::read_file(&file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let sp = match parse(&text) { Ok(s) => s, Err(e) => return bad(format!("{file}: {e}")) };
    let mut open: Vec<String> = vec![];
    let band = 1. + 1. / (2. * q);
    let (lo, hi) = (fnat / band, fnat * band);
    let (first, last) = (sp.points[0].0, sp.points[sp.points.len() - 1].0);
    let mut result: Option<(f64, f64, f64, f64, f64, f64)> = None;
    if !sp.covers(fnat) {
        open.push(format!("The natural frequency {} Hz is outside the table, which runs from {} to {} Hz. The ASD there is not known, and the table is not extended.", number(fnat), number(first), number(last)));
    } else if !sp.covers(lo) || !sp.covers(hi) {
        open.push(format!("The band round the natural frequency, {} to {} Hz (fn / (1 + 1/(2Q)) to fn · (1 + 1/(2Q))), is not all in the table, which runs from {} to {} Hz. Whether the spectrum is flat there is not known.", number(lo), number(hi), number(first), number(last)));
    } else {
        let w = sp.at(fnat);
        let mut inside: Vec<f64> = vec![sp.at(lo), w, sp.at(hi)];
        inside.extend(sp.points.iter().filter(|p| p.0 > lo && p.0 < hi).map(|p| p.1));
        let (wmin, wmax) = (inside.iter().cloned().fold(f64::INFINITY, f64::min), inside.iter().cloned().fold(0., f64::max));
        let miles = |w: f64| (std::f64::consts::FRAC_PI_2 * fnat * q * w).sqrt();
        let (g, gmax) = (miles(w), miles(wmax));
        let sigma = 3. * g * spg;
        let sigma_worst = 3. * gmax * spg;
        result = Some((w, g, sigma, allow / sigma - 1., allow / sigma_worst - 1., wmax / wmin));
        if wmax / wmin > FLAT * (1. + TOL) {
            open.push(format!("The spectrum is not flat round the natural frequency: between {} and {} Hz the ASD changes by {} % (from {} to {} g²/Hz), and Miles' equation needs it flat (at most {} % here, a choice of Statics). The numbers above are for information and are not judged.", number(lo), number(hi), number((wmax / wmin - 1.) * 100.), number(wmin), number(wmax), number((FLAT - 1.) * 100.)));
        }
    }
    let flat = open.is_empty();
    let (res, code) = match result {
        Some((_, _, _, ms, _, _)) if flat && ms < -TOL => ("fail", 3),
        Some((_, _, _, _, worst, _)) if flat && worst < -TOL => {
            open.push("The margin is positive with the ASD at the natural frequency and negative with the highest ASD of the band round it. The spectrum is flat within 10 %, which is not enough to call it checked at this margin.".into());
            ("not checked", 5)
        }
        Some(_) if flat && q < LEAST_Q => {
            open.push(format!("Q is {}, and Miles' equation is for light damping: under a Q of {} the response is more than it says. A pass is not given.", number(q), number(LEAST_Q)));
            ("not checked", 5)
        }
        Some(_) if flat => ("pass", 0),
        _ => ("not checked", 5),
    };
    if js {
        let v = json!({"result": res, "exit": code, "natural_frequency_hz": fnat, "q": q, "asd_at_fn": result.map(|r| r.0), "grms": result.map(|r| r.1), "three_sigma_stress_pa": result.map(|r| r.2), "margin": result.map(|r| r.3), "margin_with_highest_asd_of_the_band": result.map(|r| r.4), "asd_change_across_the_band": result.map(|r| r.5), "band_hz": [lo, hi], "allowable_pa": allow, "stress_per_g_pa": spg, "not_checked": open});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mut t = format!("Random vibration by Miles' equation: fn {} Hz, Q {}, spectrum of {} points from {} to {} Hz\n", number(fnat), number(q), sp.points.len(), number(first), number(last));
    if let Some((w, g, sigma, ms, worst, ratio)) = result {
        t += &format!("ASD at fn = {} g²/Hz (straight line in log-log between table points)\ngrms = sqrt(pi/2 · fn · Q · ASD) = {} g\n", number(w), number(g));
        t += &format!("Three-sigma stress = 3 · grms · {} MPa per g = {} MPa; allowable {} MPa\n", number(spg / 1e6), number(sigma / 1e6), number(allow / 1e6));
        t += &format!("ASD changes by {} % across the band {} to {} Hz; margin with the highest ASD of the band {}\n", number((ratio - 1.) * 100.), number(lo), number(hi), number(worst));
        match res { "pass" => t += &format!("PASS, margin {}\n", number(ms)), "fail" => t += &format!("FAIL, margin {}\n", number(ms)), _ => t += &format!("Margin {} (not judged)\n", number(ms)) }
    }
    for o in &open { t += &format!("Not checked: {o}\n") }
    t += "Three sigma holds for 99.73 % of the time if the response is Gaussian: the stress is over it for the other 0.27 %. Not in this sum: more than one resonance, fatigue life, notches, and the Q (taken as typed).\n";
    (t, String::new(), code)
}
