//! Row 143: the heat that a surface gives off by convection and radiation, and the surface temperature that a typed power gives, held against a limit:
//! `statics surface --area "0.2 m2" --power "30 W" --ambient "25 C" --limit "60 C" [--emissivity 0.85 --surroundings "25 C"]
//! (--h "10 W/m2/K" | --plate-height "0.4 m" --air "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C") [--json]`.
//!
//! The power leaves from one surface of one temperature, Ts (kelvin inside):  P = h A (Ts - Ta) + epsilon sigma A (Ts^4 - Tsur^4), sigma = 5.670374e-8 W/(m2 K4).
//! The heat transfer coefficient h is typed (`--h`, also 0 W/m2/K), or comes from natural convection on a vertical plate of the typed height L by the
//! correlation of Churchill and Chu, from memory and not checked against a book here: Nu = (0.825 + 0.387 Ra^(1/6) / (1 + (0.492 / Pr)^(9/16))^(8/27))^2,
//! Ra = g beta dT L^3 / (nu alpha), alpha = nu / Pr, beta = 1 / T_film (an ideal gas), h = Nu k / L, with the film temperature (Ts + Ta) / 2. The range it was fitted
//! to is Ra from 0.1 to 1e12: outside it, or with the air properties typed at a temperature more than 25 K from the film temperature that came out, the
//! surface check is Not checked (the number is still told). The air properties k, nu and Pr are typed, with the temperature `at` they are for; none is taken here.
//! The emissivity (0 to 1, 0 when there is no radiation) and the temperature of the surroundings are typed; the surroundings are needed when the emissivity is
//! more than 0. The temperatures take K, C or F with the unit written; a plain number is refused. The surface temperature is found where the heat that leaves is
//! the power (the heat that leaves grows with Ts, so there is one answer, found by halving the interval), and is held against the limit: PASS with the margin in K, exactly
//! at the limit too, or FAIL. Left out: heat that leaves by conduction into a mount or the board, wind, sun, a surface that is not at one temperature, a surface that
//! sees other surfaces than the surroundings, and the heat that comes in from the surroundings by convection other than the ambient air.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::heat;
use crate::shared;
use crate::verdict::{self, bad, parse_options, pretty, quantity, Check};

const USAGE: &str = "usage: statics surface --area \"0.2 m2\" --power \"30 W\" --ambient \"25 C\" --limit \"60 C\" [--emissivity 0.85 --surroundings \"25 C\"] (--h \"10 W/m2/K\" | --plate-height \"0.4 m\" --air \"k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C\") [--json]\n";
const SIGMA: f64 = 5.670_374_419e-8;
const G: f64 = 9.80665;
const KINEMATIC: Kind = Kind([0, 2, -1, 0, 0]);

/// The correlation of Churchill and Chu for a vertical plate, all Rayleigh numbers.
fn churchill_chu(ra: f64, pr: f64) -> f64 {
    let d = (1. + (0.492 / pr).powf(9. / 16.)).powf(8. / 27.);
    let t = 0.825 + 0.387 * ra.powf(1. / 6.) / d;
    t * t
}

struct Air {
    k: f64,
    nu: f64,
    pr: f64,
    at: f64,
}

fn air(s: &str) -> Result<Air, String> {
    let (mut k, mut nu, mut pr, mut at) = (None, None, None, None);
    for part in s.split(';') {
        let Some((key, v)) = part.split_once('=') else { return Err(format!("--air \"{}\" is not name=value. Write k=..; nu=..; pr=..; at=.. divided by semicolons.", part.trim())) };
        let v = v.trim();
        let slot = match key.trim().to_lowercase().as_str() {
            "k" => &mut k,
            "nu" => &mut nu,
            "pr" => &mut pr,
            "at" => &mut at,
            o => return Err(format!("--air has \"{o}\", which is not k, nu, pr or at.")),
        };
        if slot.is_some() { return Err(format!("--air has {} twice.", key.trim())) }
        *slot = Some(match key.trim().to_lowercase().as_str() {
            "k" => quantity("--air k", v, Kind::CONDUCTIVITY)?,
            "nu" => quantity("--air nu", v, KINEMATIC)?,
            "pr" => shared::plain(v, "--air pr")?,
            _ => heat::temperature(v, None)?,
        });
    }
    let need = |x: Option<f64>, n: &str| x.ok_or_else(|| format!("--air has no {n}: type k, nu, pr and at; no property of air is taken here."));
    let a = Air { k: need(k, "k")?, nu: need(nu, "nu")?, pr: need(pr, "pr")?, at: need(at, "at")? };
    if a.k <= 0. || a.nu <= 0. || a.pr <= 0. { return Err("--air: k, nu and pr have to be more than 0.".into()) }
    Ok(a)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_options(args, USAGE, &["--area", "--power", "--ambient", "--limit", "--emissivity", "--surroundings", "--h", "--plate-height", "--air"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let need = |k: &str| a.get(k).ok_or_else(|| format!("{k} is needed.\n{USAGE}"));
        let area = quantity("--area", need("--area")?, Kind::AREA)?;
        let power = quantity("--power", need("--power")?, Kind::POWER)?;
        let ta = heat::temperature(need("--ambient")?, None).map_err(|e| format!("--ambient: {e}"))?;
        let limit = heat::temperature(need("--limit")?, None).map_err(|e| format!("--limit: {e}"))?;
        if area <= 0. { return Err("--area has to be more than 0.".into()) }
        if power <= 0. { return Err("--power has to be more than 0.".into()) }
        let Some(es) = a.get("--emissivity") else { return Err(format!("--emissivity is needed (0 when there is no radiation): nothing is assumed.\n{USAGE}")) };
        let eps = shared::plain(es, "--emissivity")?;
        if !(0. ..=1.).contains(&eps) { return Err("--emissivity has to be from 0 to 1.".into()) }
        let tsur = match (a.get("--surroundings"), eps > 0.) {
            (Some(s), _) => heat::temperature(s, None).map_err(|e| format!("--surroundings: {e}"))?,
            (None, true) => return Err("--surroundings is needed when the emissivity is more than 0: the temperature that the surface sees.".into()),
            (None, false) => ta,
        };
        let mode = match (a.get("--h"), a.get("--plate-height"), a.get("--air")) {
            (Some(h), None, None) => { let v = quantity("--h", h, Kind::TRANSFER)?; if v < 0. { return Err("--h is below 0.".into()) } (Some(v), None) }
            (None, Some(l), Some(s)) => {
                let l = quantity("--plate-height", l, Kind::LENGTH)?;
                if l <= 0. { return Err("--plate-height has to be more than 0.".into()) }
                (None, Some((l, air(s)?)))
            }
            (None, Some(_), None) => return Err("--plate-height needs --air: the properties of the air are typed.".into()),
            (None, None, Some(_)) => return Err("--air goes with --plate-height.".into()),
            (Some(_), _, _) => return Err("--h is typed, so --plate-height and --air are not needed: say one of the two ways.".into()),
            (None, None, None) => return Err(format!("--h, or --plate-height with --air, is needed: the heat transfer coefficient is not assumed.\n{USAGE}")),
        };
        // h and Nu at a surface temperature.
        let conv = |ts: f64| -> (f64, f64, f64) {
            match (&mode.0, &mode.1) {
                (Some(h), _) => (*h, 0., 0.),
                (_, Some((l, air))) => {
                    let dt = (ts - ta).abs();
                    if dt == 0. { return (0., 0., 0.) }
                    let beta = 1. / (0.5 * (ts + ta));
                    let ra = G * beta * dt * l.powi(3) / (air.nu * (air.nu / air.pr));
                    let nu = churchill_chu(ra, air.pr);
                    (nu * air.k / l, nu, ra)
                }
                _ => (0., 0., 0.),
            }
        };
        let q_of = |ts: f64| -> f64 { conv(ts).0 * area * (ts - ta) + eps * SIGMA * area * (ts.powi(4) - tsur.powi(4)) };
        let (mut lo, mut hi) = (0.5 * ta.min(tsur).max(1.), ta.max(tsur) + 1.);
        while q_of(hi) < power && hi < 1e5 {
            hi = ta.max(tsur) + 2. * (hi - ta.max(tsur));
        }
        if q_of(hi) < power || !q_of(hi).is_finite() {
            let c = vec![Check::not_checked("surface temperature", "no surface temperature below a hundred thousand kelvin gives off this power, so there is nothing to hold against the limit.")];
            return Ok((format!("Surface heat\n{}Result: not checked\n", verdict::checks_text(&c)), json!({"result": "not checked", "exit": 5, "checks": verdict::checks_json(&c)}), 5));
        }
        for _ in 0..400 {
            let mid = 0.5 * (lo + hi);
            if q_of(mid) < power { lo = mid } else { hi = mid }
        }
        let ts = 0.5 * (lo + hi);
        let (h, nu, ra) = conv(ts);
        let (qc, qr) = (h * area * (ts - ta), eps * SIGMA * area * (ts.powi(4) - tsur.powi(4)));
        let mut checks: Vec<Check> = vec![];
        let c = |k: f64| k - 273.15;
        let detail = format!("the surface is at {} K ({} C), the limit is {} K ({} C)", number(ts), number(c(ts)), number(limit), number(c(limit)));
        let mut invalid: Option<String> = None;
        if let Some((_, air)) = &mode.1 {
            let tf = 0.5 * (ts + ta);
            if !(0.1..=1e12).contains(&ra) { invalid = Some(format!("the Rayleigh number {} is outside 0.1 to 1e12, where the correlation was fitted", number(ra))) }
            else if (tf - air.at).abs() > 25. { invalid = Some(format!("the air properties are typed at {} K and the film temperature came out at {} K, more than 25 K away: type the properties for that temperature", number(air.at), number(tf))) }
        }
        match invalid {
            Some(why) => checks.push(Check::not_checked("surface temperature against the limit", format!("{why}; the surface would be at {} K ({} C)", number(ts), number(c(ts))))),
            None => checks.push(Check::at_most("surface temperature against the limit", ts, limit, "K", detail)),
        }
        let code = verdict::code(&checks);
        let mut o = format!("Surface heat: {} W from {} m2, ambient {} K, surroundings {} K, emissivity {}\n", number(power), number(area), number(ta), number(tsur), number(eps));
        o += &format!("Surface temperature {} K ({} C): convection {} W with h = {} W/(m2 K){}, radiation {} W\n", number(ts), number(c(ts)), number(qc), number(h), if mode.1.is_some() { format!(" (Nu {}, Ra {}, Churchill and Chu, from memory)", number(nu), number(ra)) } else { " (typed)".to_string() }, number(qr));
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "units": {"temperature": "K", "power": "W", "h": "W/m2/K"}, "surface_temperature": ts, "surface_temperature_c": c(ts), "convection": qc, "radiation": qr, "h": h, "nusselt": if mode.1.is_some() { json!(nu) } else { json!(null) }, "rayleigh": if mode.1.is_some() { json!(ra) } else { json!(null) },
            "limit": limit, "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
