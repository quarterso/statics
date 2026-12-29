//! Row 72: a full journal bearing with its lubricating film. Reynolds' equation is solved numerically for the bearing's
//! own width over diameter, with the film breaking where the pressure would go under 0 (the Reynolds condition), so no
//! chart of Raimondi and Boyd is used. Viscosity is what you type, at the temperature of the film; or it follows from the
//! heat balance: with `oil inlet = 45 C` and points of the oil's data sheet (`viscosity at = 50 C; 20 mPa*s`, any number) the
//! film warms until all its friction leaves with the side flow. The film has the mean of the inlet and the outlet temperature.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::heat::temperature;
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics journal 1";
pub const END: &str = "end of the bearing";

const NT: usize = 120;
const NZ: usize = 20;

/// The film at one eccentricity ratio, in pure numbers: load, friction torque, side flow, greatest pressure.
pub struct Film {
    pub load: f64,
    pub torque: f64,
    pub flow: f64,
    pub peak: f64,
    /// Degrees between the load line and the thinnest film.
    pub attitude: f64,
}

/// p = 6 mu w R^2 / c^2 * P, theta from the widest film, z from the middle (0) to an end (1); `dl` is diameter over length.
pub fn solve(e: f64, dl: f64) -> Film {
    let dt = 2. * PI / NT as f64;
    let dz = 1. / NZ as f64;
    let h = |t: f64| 1. + e * t.cos();
    let mut p = vec![[0.0f64; NZ + 1]; NT];
    let k = (dl / dz).powi(2) * dt * dt;
    for _ in 0..20_000 {
        let (mut change, mut most) = (0.0f64, 0.0f64);
        for i in 0..NT {
            let t = i as f64 * dt;
            let (he, hw, hc) = (h(t + dt / 2.).powi(3), h(t - dt / 2.).powi(3), h(t).powi(3));
            let rhs = (h(t + dt / 2.) - h(t - dt / 2.)) * dt;
            for z in 0..NZ {
                // The middle is a line of symmetry; the end is at no pressure.
                let back = if z == 0 { p[i][1] } else { p[i][z - 1] };
                let new = (he * p[(i + 1) % NT][z] + hw * p[(i + NT - 1) % NT][z] + k * hc * (p[i][z + 1] + back) - rhs) / (he + hw + 2. * k * hc);
                let new = (p[i][z] + 1.75 * (new - p[i][z])).max(0.);
                change = change.max((new - p[i][z]).abs());
                most = most.max(new);
                p[i][z] = new;
            }
        }
        if change <= 1e-7 * most {
            break;
        }
    }
    // Simpson's rule along the width, a plain sum round the circle.
    let along = |z: usize| dz / 3. * if z == 0 || z == NZ { 1. } else if z % 2 == 1 { 4. } else { 2. };
    let (mut wx, mut wy, mut torque, mut flow, mut peak) = (0., 0., 0., 0., 0.0f64);
    for i in 0..NT {
        let t = i as f64 * dt;
        let (ip, im) = ((i + 1) % NT, (i + NT - 1) % NT);
        for z in 0..=NZ {
            let w = along(z) * dt;
            wx += p[i][z] * t.cos() * w;
            wy += p[i][z] * t.sin() * w;
            torque += (1. / h(t) + 3. * h(t) * (p[ip][z] - p[im][z]) / (2. * dt)) * w;
            peak = peak.max(p[i][z]);
        }
        let slope = (p[i][NZ - 2] - 4. * p[i][NZ - 1]) / (2. * dz);
        flow += h(t).powi(3) * slope.abs() * dt;
    }
    Film { load: (wx * wx + wy * wy).sqrt(), torque, flow, peak, attitude: wy.atan2(-wx).to_degrees() }
}

/// Viscosity against temperature (K): straight in the logarithm between two points. Past the ends the value of the end is given.
fn thin(points: &[(f64, f64)], t: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    match points.windows(2).find(|w| w[0].0 <= t && t <= w[1].0) {
        Some(w) => w[0].1 * (w[1].1 / w[0].1).powf((t - w[0].0) / (w[1].0 - w[0].0)),
        None => if t < first.0 { first.1 } else { last.1 },
    }
}

/// The points of the oil, the coldest first.
fn oil(b: &mut Book) -> Result<Vec<(f64, f64)>, String> {
    let mut v: Vec<(f64, f64)> = vec![];
    for g in b.many("viscosity at") {
        let s = job::segs(&g.1);
        let [t, m] = s[..] else { return Err(format!("line {}: a point is a temperature; a viscosity, as in 50 C; 20 mPa*s.", g.0)) };
        let t = temperature(t, None).map_err(|e| format!("line {}: {e}", g.0))?;
        let m = field::pos("viscosity", &(g.0, m.to_string()), Kind::PRESSURE.times(Kind::TIME, 1))?;
        if v.last().is_some_and(|l| t <= l.0 || m >= l.1) {
            return Err(format!("line {}: the points go from cold to hot, and an oil gets thinner as it warms.", g.0));
        }
        v.push((t, m));
    }
    Ok(v)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "journal bearing")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let d = need_pos(&mut b, "diameter", Kind::LENGTH)?;
    let l = need_pos(&mut b, "length", Kind::LENGTH)?;
    let c = need_pos(&mut b, "radial clearance", Kind::LENGTH)?;
    let n = need_pos(&mut b, "speed", Kind::RATE)?;
    let w = need_pos(&mut b, "load", Kind::FORCE)?;
    let points = oil(&mut b)?;
    let inlet = b.once("oil inlet")?.map(|g| temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    let outlet = b.once("oil outlet limit")?.map(|g| temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    let fixed = opt_pos(&mut b, "viscosity", Kind::PRESSURE.times(Kind::TIME, 1))?;
    let hmin = opt_pos(&mut b, "film minimum", Kind::LENGTH)?;
    let pmax = opt_pos(&mut b, "pressure limit", Kind::PRESSURE)?;
    let cv = opt_pos(&mut b, "oil heat capacity", Kind::PRESSURE.times(Kind::HEAT, -1))?;
    let rise = opt_pos(&mut b, "temperature rise limit", Kind::HEAT)?;
    b.finish("title, diameter, length, radial clearance, speed, load, viscosity, viscosity at, oil inlet, oil outlet limit, film minimum, pressure limit, oil heat capacity, temperature rise limit")?;
    if outlet.is_some() && inlet.is_none() {
        return Err("an oil outlet limit needs the oil inlet.".into());
    }
    if fixed.is_some() && points.is_empty() && inlet.is_some() {
        return Err("the oil inlet goes with the points of the oil, viscosity at. With one viscosity typed the heat balance is not worked, and an outlet limit would be passed over.".into());
    }
    let heat = match (fixed, points.len(), inlet, cv) {
        (Some(_), 0, _, _) => None,
        (None, 2.., Some(t), Some(_)) if t < points[0].0 => return Err("the oil inlet is colder than the first point of the oil. Nothing is extrapolated: add a point.".into()),
        (None, 2.., Some(t), Some(cv)) => Some((t, cv)),
        (Some(_), ..) => return Err("give one viscosity at the temperature of the film, or the points of the oil, not both.".into()),
        (None, 0, ..) => return Err("the line \"viscosity\" is missing. Write it with its unit, or give oil inlet and two or more lines viscosity at.".into()),
        _ => return Err("the heat balance needs oil inlet, oil heat capacity and two or more lines viscosity at.".into()),
    };
    if !(0.2..=2.).contains(&(l / d)) {
        return Err("the length over the diameter is from 0.2 to 2 here: outside that the grid is not tried.".into());
    }
    if c / (d / 2.) > 0.01 {
        return Err("the clearance is more than 1 percent of the radius: that is not a film bearing.".into());
    }
    let r = d / 2.;
    let om = 2. * PI * n;
    // The viscosity with which the film at this eccentricity carries just this load.
    let needs = |f: &Film| w * c * c / (6. * om * r.powi(3) * l * f.load);
    let power_of = |f: &Film, mu: f64| mu * om * om * r.powi(3) * l / c * f.torque;
    // Both ends.
    let flow_of = |f: &Film| 2. * c * om * r.powi(3) / l * f.flow;
    // Below 0 when the oil is thicker than the film needs, so that the journal runs nearer to the middle.
    let over = |f: &Film| {
        let mu = needs(f);
        mu - match heat {
            None => fixed.unwrap_or(mu),
            Some((t, cv)) => thin(&points, t + power_of(f, mu) / (cv * flow_of(f)) / 2.),
        }
    };
    let mut j = Job::new(format!("Journal bearing {title}"));
    j.value("unit load W / (L D)", w / (l * d) / 1e6, "MPa");
    let (mut lo, mut hi) = (0.0, 0.97);
    if over(&solve(hi, d / l)) > 0. {
        j.checks.push(Check::with_margin("film carries the load", -1., 1., "", "the load is more than the film carries even with the journal all but touching (eccentricity 0.97)"));
        return Ok(j);
    }
    for _ in 0..22 {
        let m = (lo + hi) / 2.;
        if over(&solve(m, d / l)) > 0. {
            lo = m;
        } else {
            hi = m;
        }
    }
    let e = (lo + hi) / 2.;
    if e < 0.02 {
        return Err("the load is too light for this sum: the journal runs all but in the middle.".into());
    }
    let f = solve(e, d / l);
    let mu = fixed.unwrap_or(needs(&f));
    if let Some((t, cv)) = heat {
        let rise = power_of(&f, mu) / (cv * flow_of(&f));
        let mean = t + rise / 2.;
        let Some(near) = points.windows(2).find(|p| p[0].0 <= mean && mean <= p[1].0) else {
            j.checks.push(Check::not_checked("heat balance", format!("the film settles near {} °C, and the points of the oil run from {} to {} °C. Nothing is extrapolated: add a point.", number(mean - 273.15), number(points[0].0 - 273.15), number(points[points.len() - 1].0 - 273.15))));
            return Ok(j);
        };
        // A straight line in the logarithm runs above the true curve of an oil, by up to 3 percent over 15 K.
        if near[1].0 - near[0].0 > 15. + 1e-9 {
            j.checks.push(Check::not_checked("heat balance", format!("the film settles near {} °C between two points of the oil that are {} K apart. Enter points at most 15 K apart there.", number(mean - 273.15), number(near[1].0 - near[0].0))));
            return Ok(j);
        }
        j.value("film temperature", mean - 273.15, "°C");
        j.value("viscosity in the film", mu * 1e3, "mPa·s");
        j.value("oil outlet temperature", t + rise - 273.15, "°C");
        if outlet.is_some() {
            j.at_most("oil outlet temperature", t + rise - 273.15, outlet.map(|x| x - 273.15), "°C");
        }
    }
    let s = (r / c).powi(2) * mu * n / (w / (l * d));
    j.value("Sommerfeld number", s, "");
    let film = c * (1. - e);
    let torque = mu * om * r.powi(3) * l / c * f.torque;
    let power = power_of(&f, mu);
    let flow = flow_of(&f);
    let peak = 6. * mu * om * r * r / (c * c) * f.peak;
    j.value("eccentricity ratio", e, "");
    j.value("attitude angle", f.attitude, "deg");
    j.value("least film", film * 1e6, "µm");
    j.value("greatest pressure", peak / 1e6, "MPa");
    j.value("friction torque", torque, "N·m");
    j.value("friction power", power, "W");
    j.value("friction coefficient", torque / (r * w), "");
    j.value("side flow", flow * 1e6, "cm³/s");
    j.at_least("least film", film * 1e6, hmin.map(|x| x * 1e6), "µm");
    j.at_most("greatest pressure", peak / 1e6, pmax.map(|x| x / 1e6), "MPa");
    match cv {
        Some(cv) => {
            let dt = power / (cv * flow);
            j.value("temperature rise of the oil (all heat in the side flow)", dt, "K");
            // An outlet limit is a limit on the same heat.
            if rise.is_some() || outlet.is_none() {
                j.at_most("temperature rise", dt, rise, "K");
            }
        }
        None => j.checks.push(Check::not_checked("temperature rise", "no oil heat capacity was typed (as in 1.75 MJ/m3/K).")),
    }
    if heat.is_some() {
        j.notes.push("Heat balance: all friction heat leaves with the side flow and none through the housing, and the film has the mean of the inlet and the outlet temperature. Oil that is carried round again is not taken in: the inlet is the temperature of the oil that enters the film.".into());
    }
    j.notes.push("Reynolds' equation by finite differences, steady load, one viscosity for the whole film, rigid and aligned. Friction takes the full film all round. Whirl and the start and stop wear are not checked.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("journal", argv, run)
}
