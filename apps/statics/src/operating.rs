//! Row 149: the operating point of a pump or a fan, where the device curve meets the system curve: `statics operating FILE.duty [--json]`.
//!
//! ```text
//! Statics operating 1
//! title = invented pump on an invented loop
//! device point = 0 m3/h, 42 m          the measured curve, from low flow to high; heads in m (a pump) or Pa, mbar and the like (a fan)
//! device point = 10 m3/h, 40 m
//! device point = 20 m3/h, 36 m
//! system static head = 10 m            the system curve is static + loss (Q / Q_ref)^2 ...
//! system loss = 8 m at 20 m3/h         ... with the loss that is typed at one flow
//! flow at least = 25 m3/h              optional: the flow that the duty needs
//! flow at most = 40 m3/h               optional
//! npsh available = 6 m                 optional: with npsh required point (two or more) and npsh margin
//! npsh required point = 20 m3/h, 2.5 m
//! npsh margin = 0.5 m
//! end of the duty
//! ```
//! Instead of the static head and the loss, the system curve may be points, `system point = 10 m3/h, 12 m` (two or more; both ways in one file are
//! refused). Every flow and head carries its unit. Flows go up from one point to the next, and every number is refused when it is not a number.
//! The device curve is the straight lines between its points (and so is a system curve of points); the system curve of static + loss is
//! a parabola. Crossings are found exactly in each interval (a linear or quadratic equation), so none is missed between points.
//! What is told: how many crossings there are; each with its flow and head and whether it is stable (the device curve falls faster than the system
//! curve there; one on a rising part of the device curve is not stable and the machine will not hold it); a crossing outside the measured
//! curve, found by continuing the first and last line of the device curve (until its head reaches 0 on the right, and down to a flow of 0 on the
//! left). Only a crossing inside the measured curve is an operating point.
//! Exactly one stable crossing inside the measured curve: the operating point, judged against `flow at least` and `flow at most`, and the suction
//! margin npsh available - npsh required (at that flow, by lines between its points, inside its own range) against `npsh margin`.
//! No crossing, more than one, only one outside the measured curve, or one that is not stable: Not checked, with all that was found. The system is taken
//! as one fixed curve and the speed of the machine as the one of the measured curve: a changed valve, speed or fouling is another file.

use quarter_units::{number, read, units, Kind};
use serde_json::json;

use crate::field::{items, qty, Book, Got};
use crate::margins::Say;
use crate::verdict::{self, bad, pretty, read_file, Check};

pub const HEADER: &str = "Statics operating 1";
pub const END: &str = "end of the duty";

#[derive(Debug, Clone)]
pub struct Curve {
    pub q: Vec<f64>,
    pub h: Vec<f64>,
}

#[derive(Debug, Clone)]
pub enum Sys {
    Quad { h0: f64, c: f64 },
    Points(Curve),
}

#[derive(Debug, Clone)]
pub struct Duty {
    pub title: String,
    pub device: Curve,
    pub sys: Sys,
    pub flow_unit: String,
    pub head_unit: String,
    pub flow_at_least: Option<f64>,
    pub flow_at_most: Option<f64>,
    pub npsh: Option<(f64, Curve, f64)>,
}

#[derive(Debug, Clone)]
pub struct Crossing {
    pub q: f64,
    pub h: f64,
    pub inside: bool,
    pub stable: bool,
}

fn flow_kind() -> Kind {
    Kind::VOLUME.times(Kind::TIME, -1)
}

/// The words after the number of "40 m": the unit as it was typed.
pub fn label(s: &str) -> String {
    let t = s.trim();
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | ' ' | 'e' | 'E' | '/'))).unwrap_or(t.len());
    // "1e-3 m" has an e in its number, and "5 m3/h" has no e: a letter starts the unit unless it is an exponent.
    let t2 = &t[end..];
    t2.trim().to_string()
}

fn head_kind(s: &str) -> Result<Kind, String> {
    [Kind::LENGTH, Kind::PRESSURE].into_iter().find(|k| read(s, *k, "").is_ok()).ok_or_else(|| format!("the head \"{s}\" has to be a length (a pump, as in 40 m) or a pressure (a fan, as in 400 Pa), with its unit."))
}

fn point(g: &Got, hk: &mut Option<Kind>, fl: &mut String, hl: &mut String) -> Result<(f64, f64), String> {
    let parts: Vec<&str> = g.1.split(',').collect();
    if parts.len() != 2 {
        return Err(format!("line {}: \"{}\" has to be a flow and a head with a comma between them, as in 10 m3/h, 40 m. A decimal comma is not read.", g.0, g.1));
    }
    let (f, h) = (parts[0].trim(), parts[1].trim());
    let kind = match *hk {
        Some(k) => k,
        None => {
            let k = head_kind(h).map_err(|e| format!("line {}: {e}", g.0))?;
            *hk = Some(k);
            *hl = label(h);
            *fl = label(f);
            k
        }
    };
    let q = qty("flow", &(g.0, f.to_string()), flow_kind())?;
    let hv = qty("head", &(g.0, h.to_string()), kind)?;
    if q < 0. || hv < 0. {
        return Err(format!("line {}: a flow and a head are 0 or more.", g.0));
    }
    Ok((q, hv))
}

fn curve(gs: Vec<Got>, name: &str, hk: &mut Option<Kind>, fl: &mut String, hl: &mut String) -> Result<Curve, String> {
    let mut c = Curve { q: vec![], h: vec![] };
    for g in &gs {
        let (q, h) = point(g, hk, fl, hl)?;
        if let Some(last) = c.q.last() {
            if q <= *last {
                return Err(format!("line {}: the flows of the {name} have to go up from one point to the next (this one is not above the one before).", g.0));
            }
        }
        c.q.push(q);
        c.h.push(h);
    }
    Ok(c)
}

pub fn parse(text: &str) -> Result<Duty, String> {
    let mut b = Book::new(items(text, HEADER, END, "duty")?);
    let known = "title, device point, system static head, system loss, system point, flow at least, flow at most, npsh available, npsh required point, npsh margin";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (mut hk, mut fl, mut hl) = (None::<Kind>, String::new(), String::new());
    let device_pts = b.many("device point");
    if device_pts.len() < 2 {
        return Err("the file needs at least two lines \"device point\": the measured curve of the pump or fan.".into());
    }
    let device = curve(device_pts, "device curve", &mut hk, &mut fl, &mut hl)?;
    let hk_kind = hk.ok_or("the head of the device curve is not given.")?;
    let sys_pts = b.many("system point");
    let static_head = b.once("system static head")?;
    let loss = b.once("system loss")?;
    let sys = if !sys_pts.is_empty() {
        if static_head.is_some() || loss.is_some() {
            return Err("the system curve is given both as points and as a static head with a loss. Use one way.".into());
        }
        if sys_pts.len() < 2 {
            return Err("the system curve needs two points at least.".into());
        }
        let mut fl2 = String::new();
        let mut hl2 = String::new();
        let mut hk2 = Some(hk_kind);
        Sys::Points(curve(sys_pts, "system curve", &mut hk2, &mut fl2, &mut hl2)?)
    } else {
        let Some(sh) = static_head else { return Err("the system curve is missing: give \"system static head\" and \"system loss\", or lines \"system point\". Nothing is taken for a missing curve.".into()) };
        let Some(lo) = loss else { return Err("the line \"system loss\" is missing. Say how much head the system loses at one flow, as in 8 m at 20 m3/h (0 m at 20 m3/h if it loses none).".into()) };
        let h0 = qty("system static head", &sh, hk_kind)?;
        if h0 < 0. {
            return Err(format!("line {}: the static head is 0 or more.", sh.0));
        }
        let Some((lh, lq)) = lo.1.split_once(" at ") else { return Err(format!("line {}: the system loss \"{}\" has to be a head, the word at and a flow, as in 8 m at 20 m3/h.", lo.0, lo.1)) };
        let lossh = qty("system loss", &(lo.0, lh.trim().to_string()), hk_kind)?;
        let lossq = qty("flow of the system loss", &(lo.0, lq.trim().to_string()), flow_kind())?;
        if lossh < 0. {
            return Err(format!("line {}: the loss is 0 or more.", lo.0));
        }
        if lossq <= 0. {
            return Err(format!("line {}: the flow of the system loss has to be more than 0.", lo.0));
        }
        Sys::Quad { h0, c: lossh / (lossq * lossq) }
    };
    let flow_limit = |b: &mut Book, key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) => {
                let v = qty(key, &g, flow_kind())?;
                if v <= 0. {
                    return Err(format!("line {}: the {key} has to be more than 0.", g.0));
                }
                Ok(Some(v))
            }
            None => Ok(None),
        }
    };
    let (flow_at_least, flow_at_most) = (flow_limit(&mut b, "flow at least")?, flow_limit(&mut b, "flow at most")?);
    if let (Some(a), Some(z)) = (flow_at_least, flow_at_most) {
        if a > z {
            return Err("\"flow at least\" is above \"flow at most\".".into());
        }
    }
    let avail = b.once("npsh available")?;
    let req = b.many("npsh required point");
    let margin = b.once("npsh margin")?;
    let npsh = match (avail, req.is_empty(), margin) {
        (None, true, None) => None,
        (Some(a), false, Some(m)) => {
            let av = qty("npsh available", &a, hk_kind)?;
            let mg = qty("npsh margin", &m, hk_kind)?;
            if req.len() < 2 {
                return Err("the NPSH required curve needs two points at least.".into());
            }
            let (mut hk3, mut f3, mut h3) = (Some(hk_kind), String::new(), String::new());
            let c = curve(req, "NPSH required curve", &mut hk3, &mut f3, &mut h3)?;
            if av < 0. || mg < 0. {
                return Err(format!("line {}: the NPSH available and the margin are 0 or more.", a.0));
            }
            Some((av, c, mg))
        }
        _ => return Err("the suction check needs all three: \"npsh available\", two or more lines \"npsh required point\" and \"npsh margin\". Nothing is taken for a missing one.".into()),
    };
    b.finish(known)?;
    Ok(Duty { title, device, sys, flow_unit: fl, head_unit: hl, flow_at_least, flow_at_most, npsh })
}

/// The line of the curve that holds the flow `m` (the first or last line continues past the ends): the start, its head and its slope.
fn seg(c: &Curve, m: f64) -> (f64, f64, f64) {
    let n = c.q.len();
    let mut i = 0;
    while i + 2 < n && c.q[i + 1] <= m {
        i += 1;
    }
    (c.q[i], c.h[i], (c.h[i + 1] - c.h[i]) / (c.q[i + 1] - c.q[i]))
}

fn at(c: &Curve, q: f64) -> f64 {
    let (q0, h0, s) = seg(c, q);
    h0 + s * (q - q0)
}

fn sys_at(s: &Sys, q: f64) -> f64 {
    match s {
        Sys::Quad { h0, c } => h0 + c * q * q,
        Sys::Points(p) => at(p, q),
    }
}

pub struct Found {
    pub crossings: Vec<Crossing>,
    pub range: (f64, f64),
    /// The sign of device - system at the two ends of the measured curve.
    pub ends: (f64, f64),
    pub coincide: bool,
}

pub fn find(d: &Duty) -> Result<Found, String> {
    let dq = &d.device.q;
    let (dlo, dhi) = (dq[0], dq[dq.len() - 1]);
    let (lo, hi) = match &d.sys {
        Sys::Quad { .. } => (dlo, dhi),
        Sys::Points(p) => (dlo.max(p.q[0]), dhi.min(p.q[p.q.len() - 1])),
    };
    if lo > hi {
        return Err("the device curve and the system curve have no flow in common.".into());
    }
    let (_, hn, sl) = seg(&d.device, dhi + 1.0);
    let _ = hn;
    let last_h = d.device.h[dq.len() - 1];
    let right = if sl < 0. && last_h > 0. { dhi + last_h / -sl } else { dhi };
    let mut bp: Vec<f64> = dq.clone();
    if let Sys::Points(p) = &d.sys {
        bp.extend(p.q.iter().copied());
    }
    bp.push(0.);
    bp.push(right);
    bp.push(lo);
    bp.push(hi);
    bp.retain(|v| *v >= 0. && *v <= right.max(hi) * (1. + 1e-12));
    bp.sort_by(|a, b| a.total_cmp(b));
    bp.dedup_by(|a, b| (*a - *b).abs() <= 1e-12 * a.abs().max(b.abs()));
    let mut raw: Vec<(f64, f64, f64)> = vec![]; // flow, device slope, system slope
    let mut coincide = false;
    for w in bp.windows(2) {
        let (a, b) = (w[0], w[1]);
        let m = 0.5 * (a + b);
        let (dq0, dh0, ds) = seg(&d.device, m);
        let dc = dh0 - ds * dq0;
        let (qa, qb, qc, ss_lin) = match &d.sys {
            Sys::Quad { h0, c } => (-c, ds, dc - h0, None),
            Sys::Points(p) => {
                let (sq, sh, ss) = seg(p, m);
                (0., ds - ss, dc - (sh - ss * sq), Some(ss))
            }
        };
        let eps = 1e-9 * a.abs().max(b.abs());
        let mut roots: Vec<f64> = vec![];
        if qa == 0. {
            let scale = ds.abs() + ss_lin.map_or(0., f64::abs);
            if qb.abs() <= 1e-12 * scale {
                if qc.abs() <= 1e-9 * (dh0.abs() + 1.) {
                    coincide = true;
                }
            } else {
                roots.push(-qc / qb);
            }
        } else {
            let disc = qb * qb - 4. * qa * qc;
            if disc == 0. {
                roots.push(-qb / (2. * qa));
            } else if disc > 0. {
                let s = -0.5 * (qb + qb.signum() * disc.sqrt());
                roots.push(s / qa);
                if s != 0. {
                    roots.push(qc / s);
                }
            }
        }
        for r in roots {
            if r >= a - eps && r <= b + eps {
                let q = r.clamp(a, b);
                let sslope = match &d.sys {
                    Sys::Quad { c, .. } => 2. * c * q,
                    Sys::Points(_) => ss_lin.unwrap_or(0.),
                };
                raw.push((q, ds, sslope));
            }
        }
    }
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));
    raw.dedup_by(|a, b| (a.0 - b.0).abs() <= 1e-9 * a.0.abs().max(b.0.abs()).max(1e-12));
    let tol = 1e-9 * hi.abs().max(1e-12);
    let crossings = raw
        .iter()
        .map(|(q, ds, ss)| Crossing { q: *q, h: at(&d.device, *q), inside: *q >= lo - tol && *q <= hi + tol, stable: ds < ss })
        .collect();
    let ends = (at(&d.device, lo) - sys_at(&d.sys, lo), at(&d.device, hi) - sys_at(&d.sys, hi));
    Ok(Found { crossings, range: (lo, hi), ends, coincide })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics operating FILE.duty [--json]\n";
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
    let d = match parse(&text) {
        Ok(d) => d,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let found = match find(&d) {
        Ok(f) => f,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let qf = units(&d.flow_unit).map_or(1., |u| u.0);
    let hf = units(&d.head_unit).map_or(1., |u| u.0);
    let (fu, hu) = (d.flow_unit.clone(), d.head_unit.clone());
    let sq = |q: f64| number(q / qf);
    let sh = |h: f64| number(h / hf);
    let inside: Vec<&Crossing> = found.crossings.iter().filter(|c| c.inside).collect();
    let outside: Vec<&Crossing> = found.crossings.iter().filter(|c| !c.inside).collect();
    let describe = |c: &Crossing| format!("flow {} {fu}, head {} {hu}, {}", sq(c.q), sh(c.h), if c.stable { "stable" } else { "not stable (on a rising part of the device curve)" });
    let list = |v: &[&Crossing]| v.iter().map(|c| describe(c)).collect::<Vec<_>>().join("; ");
    let told = if outside.is_empty() { String::new() } else { format!(" A crossing outside the measured curve (told, not used): {}.", list(&outside)) };
    let mut checks: Vec<Check> = vec![];
    let mut point: Option<&Crossing> = None;
    if found.coincide {
        checks.push(Check::not_checked("operating point", "the device curve and the system curve lie on each other over a range of flow: there is no single crossing."));
    } else {
        match inside.len() {
            0 => {
                let (a, z) = found.ends;
                let which = if a > 0. && z > 0. {
                    "The device curve is above the system curve over the whole measured curve: the machine gives more head than the system takes at every measured flow."
                } else if a < 0. && z < 0. {
                    "The system curve is above the device curve over the whole measured curve: the machine cannot give the head that the system needs at any measured flow."
                } else {
                    "The curves touch the same range without a crossing that was found."
                };
                checks.push(Check::not_checked("operating point", format!("no crossing inside the measured curve ({} to {} {fu}). {which}{told}", sq(found.range.0), sq(found.range.1))));
            }
            1 => {
                let c = inside[0];
                if c.stable {
                    point = Some(c);
                    checks.push(Check { name: "operating point".into(), say: Say::Pass, margin: None, unit: String::new(), detail: format!("one crossing, stable: {}.{told}", describe(c)) });
                } else {
                    checks.push(Check::not_checked("operating point", format!("the only crossing inside the measured curve is not stable: {}. The machine will not hold it.{told}", describe(c))));
                }
            }
            k => checks.push(Check::not_checked("operating point", format!("{k} crossings inside the measured curve: {}. Which one the machine runs at depends on how it is started and loaded; only a stable one can be held.{told}", list(&inside)))),
        }
    }
    if let Some(c) = point {
        if let Some(lim) = d.flow_at_least {
            checks.push(Check::at_least("flow at least", c.q / qf, lim / qf, &fu, format!("operating flow {} {fu} against at least {} {fu}", sq(c.q), sq(lim))));
        }
        if let Some(lim) = d.flow_at_most {
            checks.push(Check::at_most("flow at most", c.q / qf, lim / qf, &fu, format!("operating flow {} {fu} against at most {} {fu}", sq(c.q), sq(lim))));
        }
        if let Some((av, req, mg)) = &d.npsh {
            let r = &req.q;
            if c.q < r[0] * (1. - 1e-12) || c.q > r[r.len() - 1] * (1. + 1e-12) {
                checks.push(Check::not_checked("suction margin", format!("the operating flow {} {fu} is outside the NPSH required curve ({} to {} {fu}). It is not continued.", sq(c.q), sq(r[0]), sq(r[r.len() - 1]))));
            } else {
                let need = at(req, c.q);
                checks.push(Check::at_least("suction margin", (av - need) / hf, mg / hf, &hu, format!("NPSH available {} {hu} less NPSH required {} {hu} at the operating flow is {} {hu}, against the margin {} {hu}", sh(*av), sh(need), sh(av - need), sh(*mg))));
            }
        }
    } else if d.flow_at_least.is_some() || d.flow_at_most.is_some() || d.npsh.is_some() {
        checks.push(Check::not_checked("limits of the duty", "there is no single stable operating point, so the flow limits and the suction margin cannot be judged."));
    }
    let code = verdict::code(&checks);
    let notes = vec![
        "Method: the lines between the measured points; crossings found exactly in each interval. The system is one fixed curve, and the machine one speed.".to_string(),
        "A crossing outside the measured curve comes only from continuing the first or last line of the device curve: it is told and never used.".to_string(),
    ];
    if js {
        let cj = |v: &[&Crossing]| -> Vec<serde_json::Value> { v.iter().map(|c| json!({"flow": c.q / qf, "head": c.h / hf, "stable": c.stable})).collect() };
        let v = json!({
            "result": verdict::result_word(code), "exit": code, "title": d.title, "flow_unit": fu, "head_unit": hu,
            "measured_range": {"from": found.range.0 / qf, "to": found.range.1 / qf},
            "crossings_inside": cj(&inside), "crossings_outside": cj(&outside),
            "operating_point": point.map(|c| json!({"flow": c.q / qf, "head": c.h / hf})),
            "checks": verdict::checks_json(&checks), "notes": notes,
        });
        return pretty(&v, code);
    }
    let mut t = format!("Operating point{}: device curve {} to {} {fu}, {} crossing{} inside it\n", if d.title.is_empty() { String::new() } else { format!(" of {}", d.title) }, sq(found.range.0), sq(found.range.1), inside.len(), if inside.len() == 1 { "" } else { "s" });
    inside.iter().for_each(|c| t += &format!("  crossing: {}\n", describe(c)));
    outside.iter().for_each(|c| t += &format!("  crossing outside the measured curve (not used): {}\n", describe(c)));
    t += &verdict::checks_text(&checks);
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
