//! Row 137: a Weibull fit of failure data with suspended items, the shape, the scale, the B life and confidence bounds:
//! `statics weibull DATA.csv [--unit U] [--min-failures N] [--confidence P] [--life P] [--require-life X] [--json]`.
//!
//! ```text
//! time (h),status
//! 120,failed
//! 300,suspended
//! ...
//! end of the data
//! ```
//! One row for each item: the time it ran (the unit stands in the heading, "time (h)", or is given with `--unit`; any word such as cycles or km
//! is taken as it is and nothing is converted) and what became of it: `failed`, or `suspended` (still running when the test or the observation
//! stopped, or taken out for another reason). A time of 0 or less, a status that is not known, a blank, a word where a number should be, a
//! decimal comma and a missing end line are refused with their line.
//! Method: the two-parameter Weibull distribution F(t) = 1 - exp(-(t / eta)^beta) fitted by maximum likelihood with right censoring (the
//! suspended items add only their survival to the likelihood). beta comes from the root of
//! sum(t^b ln t) / sum(t^b) - 1/b - (sum of ln t over the failures) / r = 0 (r failures; all items in the sums), found by bisection; eta = (sum(t^beta) / r)^(1/beta).
//! Bounds: the observed information matrix of the log-likelihood in (beta, ln eta), worked out in closed form; bounds are normal on the logarithm of
//! each quantity (beta, eta and the B life), two-sided at `--confidence` percent (default 90). With a confidence of 90 the lower bound is also a
//! one-sided bound at 95 percent. This is a large-sample method: with few failures the bounds are too narrow, so the fit is Not checked below
//! `--min-failures` (default 5, the rule of thumb of Statics: set yours; 2 at least). Not in this sum: other failure modes mixed in one set, a
//! three-parameter Weibull, and suspensions that are not independent of the failure (a suspension that is chosen because the item looked bad).
//! The B life is the time by which `--life` percent (default 10) of the items have failed: t = eta (-ln(1 - P/100))^(1/beta).
//! With `--require-life X` (in the unit of the times) the B life has to be at least X: it PASSES when the lower bound is at least X, FAILS when the
//! estimate itself is below X, and is Not checked in between (the estimate meets it but the data do not show it at this confidence).

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::bare;
use crate::tab;
use crate::verdict::{self, bad, parse_args, phi_inv, plain_number, pretty, read_file, Check};

pub const END: &str = "end of the data";
const MOST_ITEMS: usize = 100_000;
static TIME: [Kind; 1] = [Kind::TIME];
const COLUMNS: [(&str, &[&str]); 2] = [("time", &["time", "t", "life", "age", "runtime", "hours", "cycles"]), ("status", &["status", "state", "result", "outcome"])];

#[derive(Debug, Clone)]
pub struct Item {
    pub line: usize,
    pub t: f64,
    pub failed: bool,
}

pub fn parse(text: &str, unit_opt: Option<&str>) -> Result<(Vec<Item>, String), String> {
    let t = tab::read_with(text, END, "data", &COLUMNS, |c| if c == "time" { &TIME } else { &[] })?;
    for (k, c) in COLUMNS.iter().enumerate() {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing.", c.0));
        }
    }
    if t.rows.is_empty() {
        return Err("the data have a heading and no row.".into());
    }
    if t.rows.len() > MOST_ITEMS {
        return Err(format!("the data have more than {MOST_ITEMS} rows."));
    }
    let unit = match (t.units[0].as_deref(), unit_opt) {
        (Some(_), Some(_)) => return Err("the time has a unit in its heading and --unit is given too. Which one counts is not known.".into()),
        (Some(u), None) | (None, Some(u)) => u.trim().to_string(),
        (None, None) => return Err("the unit of the time is not said. Write it in the heading, as in \"time (h)\", or give --unit (cycles, km, h). Nothing is taken for a missing unit.".into()),
    };
    if unit.is_empty() || unit.chars().count() > 20 || unit.chars().any(|c| c.is_control()) {
        return Err("the unit of the time has to be a short word.".into());
    }
    let mut items = vec![];
    for r in &t.rows {
        let (cell, status) = (t.cell(r, 0), t.cell(r, 1));
        if cell.is_empty() {
            return Err(format!("line {}: the time is blank.", r.line));
        }
        let time = bare("time", r.line, cell)?;
        if time <= 0. {
            return Err(format!("line {}: the time {cell} is 0 or less. An item that has not run has no place in the data.", r.line));
        }
        let failed = match status.to_lowercase().as_str() {
            "failed" | "fail" | "f" => true,
            "suspended" | "suspension" | "susp" | "s" | "censored" => false,
            "" => return Err(format!("line {}: the status is blank. Say failed or suspended.", r.line)),
            o => return Err(format!("line {}: the status \"{o}\" is not known. Say failed or suspended.", r.line)),
        };
        items.push(Item { line: r.line, t: time, failed });
    }
    Ok((items, unit))
}

#[derive(Debug, Clone)]
pub struct Fit {
    pub n: usize,
    pub failures: usize,
    pub beta: f64,
    pub eta: f64,
    pub beta_bounds: (f64, f64),
    pub eta_bounds: (f64, f64),
    pub life: f64,
    pub life_bounds: (f64, f64),
    pub log_likelihood: f64,
}

/// beta and eta by maximum likelihood, or why not.
pub fn mle(items: &[Item]) -> Result<(f64, f64), String> {
    let r = items.iter().filter(|i| i.failed).count() as f64;
    let tm = items.iter().map(|i| i.t).fold(0., f64::max);
    let mean_ln_f = items.iter().filter(|i| i.failed).map(|i| i.t.ln()).sum::<f64>() / r;
    let g = |b: f64| -> f64 {
        let (mut sw, mut swl) = (0., 0.);
        for i in items {
            let w = (b * (i.t / tm).ln()).exp();
            sw += w;
            swl += w * i.t.ln();
        }
        swl / sw - 1. / b - mean_ln_f
    };
    let (mut lo, mut hi) = (0.01_f64, 1000.0_f64);
    if g(lo) >= 0. {
        return Err("the shape is below 0.01: the data have no sensible Weibull fit.".into());
    }
    if g(hi) <= 0. {
        return Err("the failure times are all the same, or nearly: the shape would be above 1000 and is not a number worth giving.".into());
    }
    for _ in 0..300 {
        let mid = 0.5 * (lo + hi);
        if g(mid) < 0. {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let beta = 0.5 * (lo + hi);
    let sw: f64 = items.iter().map(|i| (beta * (i.t / tm).ln()).exp()).sum();
    let eta = tm * (sw / r).powf(1. / beta);
    Ok((beta, eta))
}

pub fn fit(items: &[Item], confidence: f64, life_percent: f64) -> Result<Fit, String> {
    let (beta, eta) = mle(items)?;
    let r = items.iter().filter(|i| i.failed).count() as f64;
    let u = eta.ln();
    let (mut sw, mut szw, mut szzw) = (0., 0., 0.);
    let mut ll = r * beta.ln() - r * beta * u;
    for i in items {
        let z = i.t.ln() - u;
        let w = (beta * z).exp();
        sw += w;
        szw += z * w;
        szzw += z * z * w;
        if i.failed {
            ll += (beta - 1.) * i.t.ln();
        }
    }
    ll -= sw;
    // The observed information in (beta, ln eta).
    let i_uu = beta * beta * sw;
    let i_ub = r - sw - beta * szw;
    let i_bb = r / (beta * beta) + szzw;
    let det = i_uu * i_bb - i_ub * i_ub;
    if !(det.is_finite() && det > 0.) {
        return Err("the information matrix of the fit is not positive: the bounds cannot be worked out.".into());
    }
    let (var_u, var_b, cov) = (i_bb / det, i_uu / det, -i_ub / det);
    let z = phi_inv(1. - (1. - confidence / 100.) / 2.);
    let c = (-(1. - life_percent / 100.).ln()).ln();
    let life = (u + c / beta).exp();
    let g_b = -c / (beta * beta);
    let var_life = var_u + g_b * g_b * var_b + 2. * g_b * cov;
    if !(var_life.is_finite() && var_life > 0. && var_b > 0. && var_u > 0.) {
        return Err("the variance of the fit is not positive: the bounds cannot be worked out.".into());
    }
    let bounds = |x: f64, var: f64, scale: f64| -> (f64, f64) {
        let h = z * var.sqrt() / scale;
        (x * (-h).exp(), x * h.exp())
    };
    Ok(Fit {
        n: items.len(),
        failures: r as usize,
        beta,
        eta,
        beta_bounds: bounds(beta, var_b, beta),
        eta_bounds: (eta * (-z * var_u.sqrt()).exp(), eta * (z * var_u.sqrt()).exp()),
        life,
        life_bounds: bounds(life, var_life, 1.),
        log_likelihood: ll,
    })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics weibull DATA.csv [--unit U] [--min-failures N] [--confidence P] [--life P] [--require-life X] [--json]\n";
    let a = match parse_args(argv, usage, &["--unit", "--min-failures", "--confidence", "--life", "--require-life"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let go = || -> Result<(String, String, i32), String> {
        let text = read_file(&a.file)?;
        let (items, unit) = parse(&text, a.get("--unit")).map_err(|e| format!("{}: {e}", a.file))?;
        let min_failures = match a.get("--min-failures") {
            None => 5usize,
            Some(s) => {
                let v = plain_number("--min-failures", s)?;
                if v < 2. || v.fract() != 0. {
                    return Err("--min-failures has to be a whole number, 2 or more.".into());
                }
                v as usize
            }
        };
        let confidence = a.number("--confidence")?.unwrap_or(90.);
        if !(50. ..=99.9).contains(&confidence) {
            return Err("--confidence is a percent from 50 to 99.9.".into());
        }
        let life_p = a.number("--life")?.unwrap_or(10.);
        if !(0. ..100.).contains(&life_p) || life_p == 0. {
            return Err("--life is a percent above 0 and below 100.".into());
        }
        let require = a.number("--require-life")?;
        if require.is_some_and(|x| x <= 0.) {
            return Err("--require-life has to be more than 0.".into());
        }
        let r = items.iter().filter(|i| i.failed).count();
        let (n, s) = (items.len(), items.len() - r);
        let mut checks: Vec<Check> = vec![];
        let mut fit_out: Option<Fit> = None;
        let mut why: Option<String> = None;
        if r < min_failures {
            let m = format!("{r} failures where {min_failures} are needed. With so few the shape, the scale and the bounds mean too little to give.");
            checks.push(Check::not_checked("enough failures", m.clone()));
            why = Some(m);
        } else {
            checks.push(Check::at_least("enough failures", r as f64, min_failures as f64, "failures", format!("{r} failures, {min_failures} needed")));
            match fit(&items, confidence, life_p) {
                Ok(f) => fit_out = Some(f),
                Err(e) => {
                    checks.push(Check::not_checked("Weibull fit", e.clone()));
                    why = Some(e);
                }
            }
        }
        let bl = format!("B{} life", number(life_p));
        if let (Some(f), Some(x)) = (&fit_out, require) {
            let what = format!("estimate {} {unit}, lower bound {} {unit}, upper bound {} {unit} ({} percent two-sided), required {} {unit}", number(f.life), number(f.life_bounds.0), number(f.life_bounds.1), number(confidence), number(x));
            if f.life_bounds.0 >= x * (1. - 1e-12) {
                checks.push(Check::at_least(&bl, f.life_bounds.0, x, &unit, what));
            } else if f.life < x {
                checks.push(Check::at_least(&bl, f.life, x, &unit, what));
            } else {
                checks.push(Check::not_checked(&bl, format!("{what}. The estimate meets the requirement, but the lower bound does not: the data do not show it at this confidence.")));
            }
        } else if fit_out.is_none() && require.is_some() {
            checks.push(Check::not_checked(&bl, why.clone().unwrap_or_default()));
        }
        let code = verdict::code(&checks);
        let notes = vec![
            "Method: Weibull with two parameters by maximum likelihood, right-censored; bounds from the observed information matrix, normal on the logarithm. A large-sample method: it is too narrow with few failures.".to_string(),
            "The suspended items are taken as independent of the failures and as having had no failure mode of their own.".to_string(),
        ];
        let shape_word = |f: &Fit| {
            if f.beta_bounds.1 < 1. {
                "below 1: failures come early and fall off (infant mortality)"
            } else if f.beta_bounds.0 > 1. {
                "above 1: wear-out, the failure rate rises with age"
            } else {
                "not different from 1 at this confidence: the failures look random, not tied to age"
            }
        };
        if a.json {
            let fv = fit_out.as_ref().map(|f| json!({"shape": f.beta, "shape_lower": f.beta_bounds.0, "shape_upper": f.beta_bounds.1, "scale": f.eta, "scale_lower": f.eta_bounds.0, "scale_upper": f.eta_bounds.1, "life": f.life, "life_lower": f.life_bounds.0, "life_upper": f.life_bounds.1, "log_likelihood": f.log_likelihood, "shape_reading": shape_word(f)}));
            let v = json!({
                "result": verdict::result_word(code), "exit": code, "unit": unit, "items": n, "failures": r, "suspended": s, "confidence_percent": confidence, "life_percent": life_p,
                "min_failures": min_failures, "fit": fv, "not_checked": why, "checks": verdict::checks_json(&checks), "notes": notes,
            });
            return Ok(pretty(&v, code));
        }
        let mut t = format!("Weibull fit of {n} items, {r} failures and {s} suspended, times in {unit}\n");
        if let Some(f) = &fit_out {
            t += &format!("Shape (beta) {}, {} percent bounds {} to {}: {}\n", number(f.beta), number(confidence), number(f.beta_bounds.0), number(f.beta_bounds.1), shape_word(f));
            t += &format!("Scale (eta) {} {unit}, bounds {} to {}\n", number(f.eta), number(f.eta_bounds.0), number(f.eta_bounds.1));
            t += &format!("{bl}: {} {unit}, bounds {} to {}\n", number(f.life), number(f.life_bounds.0), number(f.life_bounds.1));
        } else if let Some(w) = &why {
            t += &format!("Not checked: {w}\n");
        }
        t += &verdict::checks_text(&checks);
        notes.iter().for_each(|x| t += &format!("{x}\n"));
        Ok((t, String::new(), code))
    };
    match go() {
        Ok(x) => x,
        Err(e) => bad(e),
    }
}
