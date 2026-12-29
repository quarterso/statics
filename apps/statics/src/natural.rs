//! Row 203: the natural frequencies of a simple beam, a plate or a mass on a spring, held against a limit: `statics natural FILE.natural [--json]`.
//!
//! ```text
//! Statics natural 1
//! title = invented bracket
//! type = beam                       beam | plate | spring
//! supports = cantilever             beam: simply supported | cantilever | fixed-fixed | fixed-pinned
//! length = 0.40 m
//! modulus = 70 GPa
//! second moment = 6.667e-9 m4       about the axis of bending
//! density = 2700 kg/m3
//! area = 2.0e-4 m2
//! depth = 20 mm                     the size of the section in the direction of bending
//! modes = 3                         how many modes are worked out and judged (1 when it is not given)
//! above = 30 Hz                     the lowest mode has to be at or above this
//! below = 200 Hz                    optional: the lowest mode has to be at or below this
//! forcing frequency = 50 Hz         optional, as many lines as you need (Hz or rpm)
//! separation = 20 percent           needed with a forcing frequency
//! end of the natural
//! ```
//! A plate (`type = plate`) has `edges = simply supported`, `length`, `width`, `thickness`, `modulus`, `poisson ratio`, `density`, and a
//! spring (`type = spring`) has `mass`, `stiffness` and, if you want it counted, `spring mass`. Every number has its unit; `modes`, `separation`
//! and the limits are as above. Nothing is taken for a missing line.
//! Beam (Euler-Bernoulli, uniform): f_n = lambda_n^2 / (2 pi L^2) sqrt(E I / mu), mu = density x area. lambda for simply supported is n pi; for the
//! other three it is the n-th positive root of cos(l) cosh(l) + 1 = 0 (cantilever), cos(l) cosh(l) - 1 = 0 (fixed-fixed) and tan(l) = tanh(l)
//! (fixed-pinned), found here by bisection (1.8751, 4.6941, 7.8548 for the cantilever). Plate (thin, rectangular, simply supported on all four edges):
//! f_mn = (pi / 2) ((m / a)^2 + (n / b)^2) sqrt(D / (rho h)), D = E h^3 / (12 (1 - nu^2)). Spring: f = sqrt(k / (m + ms / 3)) / (2 pi), the
//! one-third of the spring's own mass being the usual Rayleigh share.
//! Where the theory holds: the beam and the plate theories leave out shear and the turning of the section, which matter when the half wavelength (L / n for a
//! beam, the smaller of a / m and b / n for a plate) is under 10 times the depth or thickness: such a mode is worked out, printed and Not checked.
//! A spring that is heavier than the mass is Not checked too: the one-third share is too rough. Not in this sum: damping, a mass on a beam, a plate with
//! other edges, mounts that give, and anything with a hole or a step.
//! Limits: `above` and `below` judge the lowest mode. A forcing frequency is judged against every mode that was counted: the mode has to be at or
//! below forcing x (1 - separation) or at or above forcing x (1 + separation); the margin is the distance beyond the nearest edge of that band.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, Book, Got};
use crate::verdict::{self, bad, percent, pretty, read_file, Check};

pub const HEADER: &str = "Statics natural 1";
pub const END: &str = "end of the natural";
const TWO_PI: f64 = 2. * std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Support {
    Simple,
    Cantilever,
    FixedFixed,
    FixedPinned,
}

#[derive(Debug, Clone)]
pub enum Body {
    Spring { m: f64, k: f64, ms: Option<f64> },
    Beam { support: Support, l: f64, e: f64, i: f64, rho: f64, a: f64, depth: f64 },
    Plate { a: f64, b: f64, h: f64, e: f64, nu: f64, rho: f64 },
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub title: String,
    pub body: Body,
    pub modes: usize,
    pub above: Option<f64>,
    pub below: Option<f64>,
    pub forcing: Vec<f64>,
    pub separation: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Mode {
    pub name: String,
    pub hz: f64,
    pub valid: bool,
    pub why: String,
}

fn freq(name: &str, g: &Got) -> Result<f64, String> {
    pos(name, g, Kind::RATE)
}

pub fn parse(text: &str) -> Result<Spec, String> {
    let mut b = Book::new(items(text, HEADER, END, "natural frequency")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("type", "Say beam, plate or spring.")?;
    let kind = g.1.to_lowercase();
    let need = |b: &mut Book, key: &str, hint: &str, k: Kind| -> Result<f64, String> {
        let g = b.need(key, hint)?;
        pos(key, &g, k)
    };
    let body = match kind.as_str() {
        "spring" => {
            let m = need(&mut b, "mass", "The mass that hangs on the spring.", Kind::MASS)?;
            let k = need(&mut b, "stiffness", "The stiffness of the spring, as in 50000 N/m.", Kind::LINE_LOAD)?;
            let ms = match b.once("spring mass")? {
                Some(g) => Some(pos("spring mass", &g, Kind::MASS)?),
                None => None,
            };
            Body::Spring { m, k, ms }
        }
        "beam" => {
            let s = b.need("supports", "Say simply supported, cantilever, fixed-fixed or fixed-pinned.")?;
            let support = match s.1.to_lowercase().as_str() {
                "simply supported" | "pinned-pinned" => Support::Simple,
                "cantilever" | "fixed-free" => Support::Cantilever,
                "fixed-fixed" | "clamped-clamped" => Support::FixedFixed,
                "fixed-pinned" | "clamped-pinned" => Support::FixedPinned,
                o => return Err(format!("line {}: the supports \"{o}\" are not known. Known: simply supported, cantilever, fixed-fixed, fixed-pinned.", s.0)),
            };
            Body::Beam {
                support,
                l: need(&mut b, "length", "The length between the supports (or the free length of a cantilever).", Kind::LENGTH)?,
                e: need(&mut b, "modulus", "Young's modulus.", Kind::PRESSURE)?,
                i: need(&mut b, "second moment", "The second moment of area about the axis of bending, as in 6e-9 m4.", Kind::INERTIA)?,
                rho: need(&mut b, "density", "The density of the material.", Kind::DENSITY)?,
                a: need(&mut b, "area", "The area of the section: the mass per length is density x area.", Kind::AREA)?,
                depth: need(&mut b, "depth", "The size of the section in the direction of bending: it decides whether the theory holds.", Kind::LENGTH)?,
            }
        }
        "plate" => {
            let e = b.need("edges", "Only simply supported edges are worked out. Say simply supported.")?;
            if e.1.to_lowercase() != "simply supported" {
                return Err(format!("line {}: the edges \"{}\" are not worked out. Only simply supported edges are.", e.0, e.1));
            }
            let nu = {
                let g = b.need("poisson ratio", "Poisson's ratio of the material.")?;
                let v = plain("poisson ratio", &g)?;
                if !(0. ..=0.5).contains(&v) || v == 0. {
                    return Err(format!("line {}: Poisson's ratio {} is not above 0 and not above 0.5.", g.0, number(v)));
                }
                v
            };
            Body::Plate {
                a: need(&mut b, "length", "The length of the plate.", Kind::LENGTH)?,
                b: need(&mut b, "width", "The width of the plate.", Kind::LENGTH)?,
                h: need(&mut b, "thickness", "The thickness of the plate.", Kind::LENGTH)?,
                e: need(&mut b, "modulus", "Young's modulus.", Kind::PRESSURE)?,
                nu,
                rho: need(&mut b, "density", "The density of the material.", Kind::DENSITY)?,
            }
        }
        o => return Err(format!("line {}: the type \"{o}\" is not known. Known: beam, plate, spring.", g.0)),
    };
    let modes = match b.once("modes")? {
        None => 1usize,
        Some(g) => {
            let v = plain("modes", &g)?;
            let top = match body { Body::Spring { .. } => 1., Body::Beam { .. } => 10., Body::Plate { .. } => 20. };
            if v.fract() != 0. || v < 1. || v > top {
                return Err(format!("line {}: modes has to be a whole number from 1 to {}.", g.0, top));
            }
            v as usize
        }
    };
    let limit = |b: &mut Book, key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) => Ok(Some(freq(key, &g)?)),
            None => Ok(None),
        }
    };
    let (above, below) = (limit(&mut b, "above")?, limit(&mut b, "below")?);
    if let (Some(a), Some(z)) = (above, below) {
        if a > z {
            return Err("\"above\" is higher than \"below\": nothing can meet both.".into());
        }
    }
    let mut forcing = vec![];
    for g in b.many("forcing frequency") {
        forcing.push(freq("forcing frequency", &g)?);
    }
    let separation = match b.once("separation")? {
        Some(g) => {
            let p = percent("separation", g.0, &g.1)?;
            if !(p > 0. && p < 100.) {
                return Err(format!("line {}: the separation is a percent above 0 and below 100.", g.0));
            }
            Some(p / 100.)
        }
        None => None,
    };
    if !forcing.is_empty() && separation.is_none() {
        return Err("the line \"separation\" is missing. Say how far from a forcing frequency the natural frequency has to stay, as in 20 percent.".into());
    }
    if forcing.is_empty() && separation.is_some() {
        return Err("\"separation\" is given and no \"forcing frequency\". Nothing to keep away from.".into());
    }
    b.finish("title, type, supports, length, width, thickness, edges, modulus, second moment, density, area, depth, poisson ratio, mass, stiffness, spring mass, modes, above, below, forcing frequency, separation")?;
    Ok(Spec { title, body, modes, above, below, forcing, separation })
}

/// The first `n` positive roots of the equation of a beam with these supports.
pub fn lambdas(s: Support, n: usize) -> Vec<f64> {
    if s == Support::Simple {
        return (1..=n).map(|i| i as f64 * std::f64::consts::PI).collect();
    }
    let f = |l: f64| -> f64 {
        match s {
            Support::Cantilever => l.cos() + 1. / l.cosh(),
            Support::FixedFixed => l.cos() - 1. / l.cosh(),
            _ => l.sin() - l.cos() * l.tanh(),
        }
    };
    let mut out = vec![];
    let step = 0.002;
    let mut x = 0.5;
    let mut fx = f(x);
    while out.len() < n {
        let y = x + step;
        let fy = f(y);
        if fx == 0. {
            out.push(x);
        } else if fx * fy < 0. {
            let (mut lo, mut hi, mut flo) = (x, y, fx);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let fm = f(mid);
                if flo * fm <= 0. {
                    hi = mid;
                } else {
                    lo = mid;
                    flo = fm;
                }
            }
            out.push(0.5 * (lo + hi));
        }
        x = y;
        fx = fy;
    }
    out
}

pub fn modes(spec: &Spec, count: usize) -> Vec<Mode> {
    match &spec.body {
        Body::Spring { m, k, ms } => {
            let eff = m + ms.unwrap_or(0.) / 3.;
            let hz = (k / eff).sqrt() / TWO_PI;
            let heavy = ms.is_some_and(|x| x > *m);
            vec![Mode { name: "mode 1".into(), hz, valid: !heavy, why: if heavy { "the spring is heavier than the mass: the one-third share is too rough.".into() } else { String::new() } }]
        }
        Body::Beam { support, l, e, i, rho, a, depth } => {
            let mu = rho * a;
            lambdas(*support, count)
                .iter()
                .enumerate()
                .map(|(k, lam)| {
                    let hz = lam * lam / (TWO_PI * l * l) * (e * i / mu).sqrt();
                    let half = l / (k + 1) as f64;
                    let valid = half >= 10. * depth * (1. - 1e-12);
                    Mode { name: format!("mode {}", k + 1), hz, valid, why: if valid { String::new() } else { format!("the half wavelength {} mm is under 10 times the depth {} mm: the beam theory leaves out shear and the turning of the section.", number(half * 1e3), number(depth * 1e3)) } }
                })
                .collect()
        }
        Body::Plate { a, b, h, e, nu, rho } => {
            let d = e * h * h * h / (12. * (1. - nu * nu));
            let c = (d / (rho * h)).sqrt();
            let mut all = vec![];
            for m in 1..=40usize {
                for n in 1..=40usize {
                    let hz = 0.5 * std::f64::consts::PI * ((m as f64 / a).powi(2) + (n as f64 / b).powi(2)) * c;
                    all.push((hz, m, n));
                }
            }
            all.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
            all.iter()
                .take(count)
                .map(|(hz, m, n)| {
                    let half = (a / *m as f64).min(b / *n as f64);
                    let valid = half >= 10. * h * (1. - 1e-12);
                    Mode { name: format!("mode ({m}, {n})"), hz: *hz, valid, why: if valid { String::new() } else { format!("the half wavelength {} mm is under 10 times the thickness {} mm: the thin plate theory leaves out shear.", number(half * 1e3), number(h * 1e3)) } }
                })
                .collect()
        }
    }
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics natural FILE.natural [--json]\n";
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
    let spec = match parse(&text) {
        Ok(s) => s,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let ms = modes(&spec, spec.modes);
    // The first mode that is not counted. A mass on a spring has only one.
    let next = modes(&spec, spec.modes + 1).into_iter().nth(spec.modes);
    let first = &ms[0];
    let mut checks: Vec<Check> = vec![];
    let hz = |v: f64| format!("{} Hz", number(v));
    for (lim, name, upper) in [(spec.above, "lowest mode above", false), (spec.below, "lowest mode below", true)] {
        let Some(x) = lim else { continue };
        if !first.valid {
            checks.push(Check::not_checked(name, format!("{} is {}: {}", first.name, hz(first.hz), first.why)));
        } else if upper {
            checks.push(Check::at_most(name, first.hz, x, "Hz", format!("{} at {} against at most {}", first.name, hz(first.hz), hz(x))));
        } else {
            checks.push(Check::at_least(name, first.hz, x, "Hz", format!("{} at {} against at least {}", first.name, hz(first.hz), hz(x))));
        }
    }
    if let Some(s) = spec.separation {
        for ff in &spec.forcing {
            // A mode that nobody counted can lie on this frequency: that is no pass.
            if let (Some(n), Some(last)) = (next.as_ref().filter(|n| n.hz < ff * (1. + s)), ms.last()) {
                checks.push(Check::not_checked(format!("modes above {} against forcing {}", last.name, hz(*ff)), format!("{} is at {}, below the upper edge {} of the band, and was not counted. Type modes = {} or more.", n.name, hz(n.hz), hz(ff * (1. + s)), spec.modes + 1)));
            }
            for m in &ms {
                let name = format!("{} against forcing {}", m.name, hz(*ff));
                if !m.valid {
                    checks.push(Check::not_checked(name, format!("{} is {}: {}", m.name, hz(m.hz), m.why)));
                    continue;
                }
                let (below, above) = (ff * (1. - s), ff * (1. + s));
                let margin = (m.hz - above).max(below - m.hz);
                checks.push(Check::with_margin(name, margin, *ff, "Hz", format!("{} at {} against the band {} to {} (forcing {} and {} percent)", m.name, hz(m.hz), hz(below), hz(above), hz(*ff), number(s * 100.))));
            }
        }
    }
    if checks.is_empty() {
        checks.push(Check::not_checked("limit", "no limit was typed (above, below or a forcing frequency with its separation): the frequencies are told and nothing is judged."));
    }
    let code = verdict::code(&checks);
    let notes = vec![
        match &spec.body {
            Body::Spring { .. } => "Method: f = sqrt(k / (m + ms / 3)) / (2 pi), a mass on a spring with one third of the spring's own mass.".to_string(),
            Body::Beam { .. } => "Method: Euler-Bernoulli beam of uniform section; shear and the turning of the section are left out (modes with a half wavelength under 10 depths are Not checked).".to_string(),
            Body::Plate { .. } => "Method: thin rectangular plate, simply supported on four edges (Kirchhoff); modes with a half wavelength under 10 thicknesses are Not checked.".to_string(),
        },
        format!("Modes worked out: {}. Damping, added mass and the mounting are not in this sum.", spec.modes),
    ];
    if js {
        let mj: Vec<_> = ms.iter().map(|m| json!({"mode": m.name, "frequency_hz": m.hz, "theory_holds": m.valid, "not_checked": if m.valid { None } else { Some(m.why.clone()) }})).collect();
        let v = json!({"result": verdict::result_word(code), "exit": code, "title": spec.title, "modes": mj, "checks": verdict::checks_json(&checks), "notes": notes});
        return pretty(&v, code);
    }
    let mut t = format!("Natural frequencies{}\n", if spec.title.is_empty() { String::new() } else { format!(" of {}", spec.title) });
    for m in &ms {
        t += &format!("  {}: {}{}\n", m.name, hz(m.hz), if m.valid { String::new() } else { format!(" (Not checked: {})", m.why) });
    }
    t += &verdict::checks_text(&checks);
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
