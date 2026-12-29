//! Row 175: a B-basis and an A-basis value from your own coupon tests: `statics basis COUPONS.csv [options] [--json]`.
//!
//! ```text
//! batch,strength (MPa)
//! B1,493.6
//! B1,484.9
//! ...
//! end of the coupons
//! ```
//! One row for each coupon: the batch it came from (said, never guessed) and the value. The unit stands in the heading ("strength (MPa)"), or
//! is given with `--unit MPa`; a cell has no unit of its own. A heading may call the value column value, strength, result or x.
//! Options: `--unit U`, `--min-coupons N` (default 18), `--min-batches N` (default 3), `--require-b X`, `--require-a X` (X in the unit of the
//! values: the basis value has to be at least X), `--json`. The two minimums are a rule of thumb of Statics, printed in the answer: set them to what
//! your rules say.
//! The basis value is mean - k · s with s the sample standard deviation (n - 1) and k the one-sided tolerance factor of the normal distribution
//! for a content of 90 percent (B) or 99 percent (A) with 95 percent confidence: k = t'(0.95; n - 1, z_p · sqrt(n)) / sqrt(n), t' the quantile
//! of the noncentral t distribution, worked out here (the integral over the chi distribution by Simpson's rule, the quantile by bisection).
//! It matches the well-known values (n = 10: B 2.355, A 3.981; n = 30: B 1.777, A 3.064).
//! Checks that have to hold before a value is given, each by name; if one fails the value is Not checked and nothing is dropped:
//!   - enough coupons and batches;
//!   - normality: the Anderson-Darling statistic A*² = A² (1 + 0.75/n + 2.25/n²) at most 0.752 (the 5 percent point when the mean and the
//!     standard deviation come from the data, D'Agostino and Stephens);
//!   - no outlier: the largest |x - mean| / s at most the critical value of the maximum normed residual test at the 5 percent level
//!     ((n-1)/sqrt(n) · sqrt(t² / (n - 2 + t²)), t the Student quantile at 1 - 0.05/(2n) with n - 2 degrees of freedom). An outlier is not removed:
//!     look into it, and run the file again without it if you have a reason;
//!   - the batches belong together: a one-way analysis of variance between batches, p at least 0.05.
//! Not in this sum: other distributions (Weibull, lognormal), non-parametric bases, and the effect of the test conditions: pool only coupons of
//! one material, one condition and one test.

use quarter_units::{number, read, Kind};
use serde_json::json;

use crate::margins::Say;
use crate::tab;

pub const END: &str = "end of the coupons";
const MOST_COUPONS: usize = 5000;
const KINDS: [Kind; 5] = [Kind::PRESSURE, Kind::FORCE, Kind::MOMENT, Kind::LENGTH, Kind::NUMBER];
const COLUMNS: [(&str, &[&str]); 2] = [("batch", &["batch", "lot", "batchid", "batchnumber"]), ("value", &["value", "strength", "result", "x"])];
const Z90: f64 = 1.281_551_565_544_600_4;
const Z99: f64 = 2.326_347_874_040_840_8;
const AD_CRITICAL: f64 = 0.752;
const ALPHA: f64 = 0.05;

// ---- special functions ----

fn lgamma(z: f64) -> f64 {
    const C: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    let z = z - 1.;
    let mut x = C[0];
    for (i, c) in C.iter().enumerate().skip(1) {
        x += c / (z + i as f64);
    }
    let t = z + 7.5;
    0.5 * (2. * std::f64::consts::PI).ln() + (z + 0.5) * t.ln() - t + x.ln()
}

fn erfc_pos(x: f64) -> f64 {
    let sqrt_pi = std::f64::consts::PI.sqrt();
    if x == 0. {
        return 1.;
    }
    if x < 2.5 {
        let x2 = x * x;
        let (mut term, mut sum, mut k) = (x, x, 0.);
        loop {
            k += 1.;
            term *= 2. * x2 / (2. * k + 1.);
            sum += term;
            if term <= 1e-17 * sum {
                break;
            }
        }
        1. - 2. / sqrt_pi * (-x2).exp() * sum
    } else {
        let mut f = x;
        for k in (1..=120).rev() {
            f = x + (k as f64 / 2.) / f;
        }
        (-x * x).exp() / (sqrt_pi * f)
    }
}

/// The standard normal distribution function.
pub fn phi(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let tail = 0.5 * erfc_pos(x);
    if z >= 0. { 1. - tail } else { tail }
}

fn betacf(a: f64, b: f64, x: f64) -> f64 {
    let (qab, qap, qam) = (a + b, a + 1., a - 1.);
    let tiny = 1e-300;
    let mut c = 1.;
    let mut d = 1. - qab * x / qap;
    if d.abs() < tiny { d = tiny }
    d = 1. / d;
    let mut h = d;
    for m in 1..=400 {
        let m = m as f64;
        let m2 = 2. * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1. + aa * d;
        if d.abs() < tiny { d = tiny }
        c = 1. + aa / c;
        if c.abs() < tiny { c = tiny }
        d = 1. / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1. + aa * d;
        if d.abs() < tiny { d = tiny }
        c = 1. + aa / c;
        if c.abs() < tiny { c = tiny }
        d = 1. / d;
        let del = d * c;
        h *= del;
        if (del - 1.).abs() < 3e-16 {
            break;
        }
    }
    h
}

/// The regularised incomplete beta function.
fn betai(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0. { return 0. }
    if x >= 1. { return 1. }
    let bt = (lgamma(a + b) - lgamma(a) - lgamma(b) + a * x.ln() + b * (1. - x).ln()).exp();
    if x < (a + 1.) / (a + b + 2.) { bt * betacf(a, b, x) / a } else { 1. - bt * betacf(b, a, 1. - x) / b }
}

fn t_cdf(t: f64, nu: f64) -> f64 {
    let tail = 0.5 * betai(nu / 2., 0.5, nu / (nu + t * t));
    if t >= 0. { 1. - tail } else { tail }
}

fn t_quantile(q: f64, nu: f64) -> f64 {
    let (mut lo, mut hi) = (0., 1.);
    while t_cdf(hi, nu) < q && hi < 1e12 {
        hi *= 2.;
    }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.;
        if t_cdf(mid, nu) < q { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.
}

/// P(T' <= t) for the noncentral t distribution with nu degrees of freedom and noncentrality delta.
fn nct_cdf(t: f64, nu: f64, delta: f64) -> f64 {
    let panels = 12000usize;
    let c = std::f64::consts::LN_2 + nu / 2. * (nu / 2.).ln() - lgamma(nu / 2.);
    let hi = 3. + 16. / nu.sqrt();
    let h = hi / panels as f64;
    let mut sum = 0.;
    for i in 0..=panels {
        let s = i as f64 * h;
        let dens = if s == 0. { if nu > 1. { 0. } else { c.exp() } } else { (c + (nu - 1.) * s.ln() - nu * s * s / 2.).exp() };
        let w = if i == 0 || i == panels { 1. } else if i % 2 == 1 { 4. } else { 2. };
        sum += w * phi(t * s - delta) * dens;
    }
    sum * h / 3.
}

/// The one-sided tolerance factor of the normal distribution: content p (as z_p), confidence 0.95, n values.
pub fn tolerance_factor(n: usize, z_p: f64) -> f64 {
    let nu = (n - 1) as f64;
    let delta = z_p * (n as f64).sqrt();
    let (mut lo, mut hi) = (0., delta + 10.);
    while nct_cdf(hi, nu, delta) < 0.95 && hi < 1e9 {
        hi *= 2.;
    }
    for _ in 0..70 {
        let mid = (lo + hi) / 2.;
        if nct_cdf(mid, nu, delta) < 0.95 { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2. / (n as f64).sqrt()
}

// ---- the file ----

#[derive(Debug, Clone)]
pub struct Coupon {
    pub line: usize,
    pub batch: String,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub unit: Option<String>,
    pub min_coupons: usize,
    pub min_batches: usize,
    pub require_b: Option<f64>,
    pub require_a: Option<f64>,
}

pub fn parse(text: &str, opt: &Options) -> Result<(Vec<Coupon>, String), String> {
    let t = tab::read_with(text, END, "coupon list", &COLUMNS, |c| if c == "value" { &KINDS } else { &[] })?;
    for (k, c) in COLUMNS.iter().enumerate() {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing. Known headings: {}.", c.0, c.1.join(", ")));
        }
    }
    let unit = match (&t.units[1], &opt.unit) {
        (Some(_), Some(_)) => return Err("the heading of the values has a unit and --unit is given too. Which one counts is not known.".into()),
        (Some(u), None) => u.clone(),
        (None, Some(u)) => {
            match quarter_units::units(u) {
                Some((_, k)) if KINDS.contains(&k) => u.clone(),
                _ => return Err(format!("--unit \"{u}\" is not a unit of stress, force, moment, length or a plain number.")),
            }
        }
        (None, None) => return Err("the unit of the values is missing. Write it in the heading, as in \"strength (MPa)\", or give --unit MPa. Nothing is taken for a unit.".into()),
    };
    if t.rows.is_empty() {
        return Err("the list has a heading and no coupon.".into());
    }
    if t.rows.len() > MOST_COUPONS {
        return Err(format!("more than {MOST_COUPONS} coupons."));
    }
    let mut out: Vec<Coupon> = vec![];
    for r in &t.rows {
        // "b1" and "B1" are one batch: as two they would make up a batch that was never made.
        let named = t.cell(r, 0);
        let batch = out.iter().find(|c| c.batch.eq_ignore_ascii_case(named)).map_or_else(|| named.to_string(), |c| c.batch.clone());
        let cell = t.cell(r, 1);
        if batch.is_empty() {
            return Err(format!("line {}: the batch is blank. Every coupon says which batch it came from.", r.line));
        }
        if cell.is_empty() {
            return Err(format!("line {}: the value is blank. A blank is not 0, and the coupon is not dropped.", r.line));
        }
        if cell.contains(',') {
            return Err(format!("line {}: the value \"{cell}\" has a comma. Write it without a comma.", r.line));
        }
        let v = read(cell, Kind::NUMBER, "").map_err(|e| format!("line {}: the value \"{cell}\": {e} (the unit stands in the heading, not in the cell)", r.line))?;
        if v <= 0. {
            return Err(format!("line {}: the value {} is not more than 0.", r.line, number(v)));
        }
        out.push(Coupon { line: r.line, batch, value: v });
    }
    Ok((out, unit))
}

#[derive(Debug, Clone)]
pub struct BatchStat {
    pub batch: String,
    pub n: usize,
    pub mean: f64,
}

pub struct Answer {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub batches: Vec<BatchStat>,
    pub k_b: Option<f64>,
    pub k_a: Option<f64>,
    pub a_star: Option<f64>,
    pub normal: Option<bool>,
    pub mnr: Option<(f64, f64, usize)>,
    pub anova: Option<(f64, f64)>,
    pub why: Vec<String>,
    pub b: Option<f64>,
    pub a: Option<f64>,
    pub req: Vec<(String, f64, Say, f64)>,
    pub say: Say,
}

pub fn work(c: &[Coupon], opt: &Options) -> Result<Answer, String> {
    let n = c.len();
    let xs: Vec<f64> = c.iter().map(|k| k.value).collect();
    let mean = xs.iter().sum::<f64>() / n as f64;
    let mut batches: Vec<BatchStat> = vec![];
    for k in c {
        match batches.iter_mut().find(|b| b.batch == k.batch) {
            Some(b) => { b.mean += k.value; b.n += 1 }
            None => batches.push(BatchStat { batch: k.batch.clone(), n: 1, mean: k.value }),
        }
    }
    batches.iter_mut().for_each(|b| b.mean /= b.n as f64);
    batches.sort_by(|a, b| a.batch.cmp(&b.batch));
    let mut why: Vec<String> = vec![];
    if n < opt.min_coupons {
        why.push(format!("there are {n} coupons and {} are asked for: too few for a basis value.", opt.min_coupons));
    }
    if batches.len() < opt.min_batches {
        why.push(format!("there are {} batches and {} are asked for: a basis value needs the scatter between batches to show.", batches.len(), opt.min_batches));
    }
    let var = if n > 1 { xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64 } else { 0. };
    let sd = var.sqrt();
    if n < 3 || sd == 0. || !sd.is_finite() {
        why.push(if sd == 0. { "every coupon has the same value: the standard deviation is 0, and nothing can be said about scatter.".into() } else { "fewer than 3 coupons: no test can be made.".to_string() });
        return Ok(Answer { n, mean, sd, batches, k_b: None, k_a: None, a_star: None, normal: None, mnr: None, anova: None, why, b: None, a: None, req: vec![], say: Say::NotChecked });
    }
    // Normality.
    let mut z: Vec<f64> = xs.iter().map(|x| (x - mean) / sd).collect();
    z.sort_by(f64::total_cmp);
    let f: Vec<f64> = z.iter().map(|v| phi(*v).clamp(1e-16, 1. - 1e-16)).collect();
    let nf = n as f64;
    let a2 = -nf - (0..n).map(|i| (2 * i + 1) as f64 * (f[i].ln() + (1. - f[n - 1 - i]).ln())).sum::<f64>() / nf;
    let a_star = a2 * (1. + 0.75 / nf + 2.25 / (nf * nf));
    let normal = a_star <= AD_CRITICAL;
    if !normal {
        why.push(format!("the values are not normal: the Anderson-Darling statistic {} is above {AD_CRITICAL} (5 percent level). A normal basis value would be wrong.", number(a_star)));
    }
    // Outlier.
    let mnr = if n >= 3 {
        let (i, dev) = xs.iter().enumerate().map(|(i, x)| (i, (x - mean).abs())).fold((0, 0.), |m, v| if v.1 > m.1 { v } else { m });
        let tq = t_quantile(1. - ALPHA / (2. * nf), nf - 2.);
        let crit = (nf - 1.) / nf.sqrt() * (tq * tq / (nf - 2. + tq * tq)).sqrt();
        Some((dev / sd, crit, c[i].line))
    } else {
        None
    };
    if let Some((g, crit, line)) = mnr {
        if g > crit {
            why.push(format!("line {line} is an outlier: its distance from the mean is {} standard deviations, above the critical {} of the maximum normed residual test (5 percent level). It is not removed: look into it.", number(g), number(crit)));
        }
    }
    // Batches.
    let k = batches.len();
    let anova = if k >= 2 && n > k {
        let ssb: f64 = batches.iter().map(|b| b.n as f64 * (b.mean - mean).powi(2)).sum();
        let ssw: f64 = c.iter().map(|x| { let bm = batches.iter().find(|b| b.batch == x.batch).map_or(0., |b| b.mean); (x.value - bm).powi(2) }).sum();
        let (d1, d2) = ((k - 1) as f64, (n - k) as f64);
        if ssw <= 0. {
            Some((f64::INFINITY, if ssb > 0. { 0. } else { 1. }))
        } else {
            let fv = (ssb / d1) / (ssw / d2);
            Some((fv, betai(d2 / 2., d1 / 2., d2 / (d2 + d1 * fv))))
        }
    } else {
        None
    };
    match anova {
        Some((fv, p)) if p < ALPHA => why.push(format!("the batches differ: the analysis of variance gives F = {} and p = {} (below {ALPHA}). The coupons of different batches cannot be pooled into one basis value.", number(fv), number(p))),
        None => why.push("the batches cannot be compared: there is no coupon beyond one for each batch.".into()),
        _ => {}
    }
    let (k_b, k_a) = (tolerance_factor(n, Z90), tolerance_factor(n, Z99));
    let (b, a, say_base) = if why.is_empty() { (Some(mean - k_b * sd), Some(mean - k_a * sd), Say::Pass) } else { (None, None, Say::NotChecked) };
    let mut req = vec![];
    let mut say = say_base;
    for (name, need, got) in [("B-basis", opt.require_b, b), ("A-basis", opt.require_a, a)] {
        if let Some(x) = need {
            match got {
                Some(g) => {
                    let s = if g >= x * (1. - 1e-12) { Say::Pass } else { Say::Fail };
                    if s == Say::Fail { say = Say::Fail }
                    req.push((name.to_string(), x, s, g / x - 1.));
                }
                None => req.push((name.to_string(), x, Say::NotChecked, f64::NAN)),
            }
        }
    }
    if ![mean, sd, a_star, k_b, k_a].iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    Ok(Answer { n, mean, sd, batches, k_b: Some(k_b), k_a: Some(k_a), a_star: Some(a_star), normal: Some(normal), mnr, anova, why, b, a, req, say })
}

fn word(s: Say) -> &'static str {
    match s { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics basis COUPONS.csv [--unit U] [--min-coupons N] [--min-batches N] [--require-b X] [--require-a X] [--json]\n";
    let (mut js, mut file) = (false, None::<String>);
    let mut opt = Options { unit: None, min_coupons: 18, min_batches: 3, require_b: None, require_a: None };
    let mut seen: Vec<String> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--json" {
            js = true;
        } else if ["--unit", "--min-coupons", "--min-batches", "--require-b", "--require-a"].contains(&a.as_str()) {
            let Some(v) = args.get(i + 1) else { return bad(format!("{a} needs a value.\n{usage}")) };
            if seen.contains(a) {
                return bad(format!("{a} is there twice.\n{usage}"));
            }
            seen.push(a.clone());
            let num = |what: &str| -> Result<f64, String> { v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{a} \"{v}\" is not a number ({what}).")) };
            let res: Result<(), String> = (|| {
                match a.as_str() {
                    "--unit" => opt.unit = Some(v.clone()),
                    "--min-coupons" | "--min-batches" => {
                        let x = num("a whole number")?;
                        if x < 3. && a == "--min-coupons" { return Err(format!("{a} has to be 3 or more: the tests need that many.")) }
                        if x < 1. || x.fract() != 0. { return Err(format!("{a} has to be a whole number from 1.")) }
                        if a == "--min-coupons" { opt.min_coupons = x as usize } else { opt.min_batches = x as usize }
                    }
                    _ => {
                        let x = num("in the unit of the values")?;
                        if x <= 0. { return Err(format!("{a} has to be more than 0.")) }
                        if a == "--require-b" { opt.require_b = Some(x) } else { opt.require_a = Some(x) }
                    }
                }
                Ok(())
            })();
            if let Err(e) = res { return bad(format!("{e}\n{usage}")) }
            i += 1;
        } else if a.starts_with("--") {
            return bad(format!("{a} is not known.\n{usage}"));
        } else if file.replace(a.clone()).is_some() {
            return bad(format!("one coupon file is needed.\n{usage}"));
        }
        i += 1;
    }
    let Some(file) = file else { return bad(format!("one coupon file is needed.\n{usage}")) };
    let text = match quarter_report::read_file(&file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let (coupons, unit) = match parse(&text, &opt) { Ok(x) => x, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&coupons, &opt) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let code = if a.say == Say::Fail { 3 } else if !a.why.is_empty() { 5 } else { 0 };
    let notes = vec![
        "Method: one-sided tolerance limit of the normal distribution, mean - k s, with k from the noncentral t distribution (95 percent confidence; content 90 percent for B, 99 percent for A).".to_string(),
        format!("The minimums of {} coupons and {} batches are Statics' own rule of thumb unless you set them; set them to your rules.", opt.min_coupons, opt.min_batches),
        "Other distributions, non-parametric bases, and the effect of the test conditions are not in this sum: pool only coupons of one material, one condition and one test.".to_string(),
    ];
    if js {
        let reqs: Vec<_> = a.req.iter().map(|r| json!({"basis": r.0, "required": r.1, "result": word(r.2), "margin": if r.3.is_finite() { Some(r.3) } else { None }})).collect();
        let bs: Vec<_> = a.batches.iter().map(|b| json!({"batch": b.batch, "coupons": b.n, "mean": b.mean})).collect();
        let v = json!({
            "result": match a.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "not checked" }, "exit": code, "unit": unit, "coupons": a.n, "batches": bs, "mean": a.mean, "sd": a.sd,
            "cv": a.sd / a.mean, "k_b": a.k_b, "k_a": a.k_a, "b_basis": a.b, "a_basis": a.a,
            "normality": {"anderson_darling_modified": a.a_star, "critical": AD_CRITICAL, "normal": a.normal},
            "outlier": a.mnr.map(|m| json!({"max_normed_residual": m.0, "critical": m.1, "line": m.2, "outlier": m.0 > m.1})),
            "batch_anova": a.anova.map(|m| json!({"f": if m.0.is_finite() { Some(m.0) } else { None }, "p": m.1, "differ": m.1 < ALPHA})),
            "not_checked": a.why, "requirements": reqs, "min_coupons": opt.min_coupons, "min_batches": opt.min_batches, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mut t = format!("Basis values from {} coupons in {} batches, in {unit}\n", a.n, a.batches.len());
    t += &format!("Mean {} {unit}, standard deviation {} {unit} (coefficient of variation {})\n", number(a.mean), number(a.sd), number(a.sd / a.mean));
    if let (Some(kb), Some(ka)) = (a.k_b, a.k_a) {
        t += &format!("Tolerance factors for {} coupons: kB = {}, kA = {}\n", a.n, number(kb), number(ka));
    }
    if let Some(s) = a.a_star {
        t += &format!("Normality (Anderson-Darling, modified): {} against {AD_CRITICAL}: {}\n", number(s), if a.normal == Some(true) { "normal" } else { "not normal" });
    }
    if let Some((g, crit, line)) = a.mnr {
        t += &format!("Outlier (maximum normed residual): {} against {}: {}{}\n", number(g), number(crit), if g > crit { "outlier at line " } else { "none" }, if g > crit { line.to_string() } else { String::new() });
    }
    if let Some((fv, p)) = a.anova {
        t += &format!("Batches (analysis of variance): F = {}, p = {}: {}\n", number(fv), number(p), if p < ALPHA { "they differ" } else { "they belong together" });
    }
    match (a.b, a.a) {
        (Some(b), Some(av)) => t += &format!("B-basis value {} {unit}, A-basis value {} {unit}\n", number(b), number(av)),
        _ => t += "B-basis and A-basis values: Not checked\n",
    }
    for r in &a.req {
        t += &format!("{} against the required {} {unit}: {}{}\n", r.0, r.1, word(r.2), if r.3.is_finite() { format!(", margin {}", number(r.3)) } else { String::new() });
    }
    for w in &a.why {
        t += &format!("Not checked: {w}\n");
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
