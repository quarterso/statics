//! Row 77: a gear reducer sized from end to end, gears, shafts and bearings together: `statics transmission FILE.transmission [--json]`.
//!
//! ```text
//! statics transmission 1
//! power = 5 kW
//! speed = 1450 rpm                          of the first shaft
//! efficiency = 98 percent                   of each mesh
//! life = 20000 h
//! modules = 2 2.5 3 4 5                     in mm, the ones that you can get
//! shaft sizes = 20 25 30 35 40 50           in mm
//! bearing = 6205: bore 25 mm, C 14 kN       ball bearings, C from the maker
//! stage = 1: pinion teeth 20, gear teeth 60, width 10, load factor 1.8, pinion J 0.34, gear J 0.41      width in modules
//! gear modulus = 206 GPa
//! gear poisson ratio = 0.3
//! allowable bending stress = 300 MPa        of the teeth
//! allowable contact stress = 1100 MPa
//! shaft = 1: span 120 mm, pinion at 60 mm   between its bearings
//! shaft = 2: span 120 mm, gear at 60 mm
//! allowable shaft stress = 60 MPa           with fatigue in it
//! bending notch factor = 2
//! torsion notch factor = 1.6
//! end of the transmission
//! ```
//! Straight teeth at 20 deg, all shafts in one plane. Each number goes on into the next sum: the least module of each stage by bending and contact (the sums of `statics gear`), its forces onto the shafts,
//! the least shaft from its worst section, sqrt((kt M)^2 + 3/4 (kts T)^2) = pi d^3 s / 32, and for each end the smallest bearing of your list that lives long enough,
//! C = P (life in millions of turns)^(1/3), and goes over the end of the shaft. Then what goes wrong between the parts is looked at: a shaft thicker than the root of its pinion, a gear that runs into the shaft of the next stage.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::gear::{geometry, stresses, Gear};
use crate::hold::{need_factor, need_ratio_in, whole};
use crate::job::{self, need_pos, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::fail;
use crate::verdict::Check;

pub const HEADER: &str = "statics transmission 1";
pub const END: &str = "end of the transmission";
const KNOWN: &str = "title, power, speed, efficiency, life, modules, shaft sizes, bearing, stage, gear modulus, gear poisson ratio, allowable bending stress, allowable contact stress, shaft, allowable shaft stress, bending notch factor, torsion notch factor";

/// Numbers with spaces between them, each larger than the one before.
fn sizes(b: &mut Book, key: &str) -> Result<Vec<f64>, String> {
    let g = b.need(key, "Numbers in mm, the smallest first.")?;
    let v = g.1.split_whitespace().map(|n| bare(key, g.0, n)).collect::<Result<Vec<_>, _>>()?;
    if v.is_empty() || v[0] <= 0. || v.windows(2).any(|w| w[1] <= w[0]) {
        return Err(format!("line {}: {key} are numbers over 0, the smallest first.", g.0));
    }
    Ok(v)
}

struct Shaft {
    span: f64,
    gear: Option<f64>,
    pinion: Option<f64>,
}

/// Forces on a shaft: where, across the plane of the shafts, and in it.
type Push = (f64, f64, f64);

/// What the two bearings carry, and the bending moment at each place.
fn beam(span: f64, all: &[Push]) -> ([f64; 2], Vec<(f64, f64)>) {
    let at = |k: usize| -> [f64; 2] {
        let f = |p: &Push| if k == 0 { p.1 } else { p.2 };
        let far: f64 = all.iter().map(|p| f(p) * p.0 / span).sum();
        [all.iter().map(f).sum::<f64>() - far, far]
    };
    let (u, v) = (at(0), at(1));
    let moment = |x: f64, r: [f64; 2], k: usize| r[0] * x - all.iter().filter(|p| p.0 < x).map(|p| (if k == 0 { p.1 } else { p.2 }) * (x - p.0)).sum::<f64>();
    ([u[0].hypot(v[0]), u[1].hypot(v[1])], all.iter().map(|p| (p.0, moment(p.0, u, 0).hypot(moment(p.0, v, 1)))).collect())
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "transmission")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (power, speed) = (need_pos(&mut b, "power", Kind::POWER)?, need_pos(&mut b, "speed", Kind::RATE)?);
    let good = need_ratio_in(&mut b, "efficiency", 0.5, 1., "Of one mesh, as in 98 %.").or_else(|e| b.once("efficiency").ok().flatten().filter(|g| g.1.ends_with("percent")).map(|g| crate::verdict::percent("efficiency", g.0, &g.1).map(|p| p / 100.)).unwrap_or(Err(e)))?;
    if !(0.5..=1.).contains(&good) {
        return Err("the efficiency of a mesh is from 50 to 100 percent.".into());
    }
    let life = need_pos(&mut b, "life", Kind::TIME)?;
    let (modules, dias) = (sizes(&mut b, "modules")?, sizes(&mut b, "shaft sizes")?);
    let (e, nu) = (need_pos(&mut b, "gear modulus", Kind::PRESSURE)?, need_ratio_in(&mut b, "gear poisson ratio", 0.01, 0.5, "0.3 for steel.")?);
    let (bend, touch) = (need_pos(&mut b, "allowable bending stress", Kind::PRESSURE)?, need_pos(&mut b, "allowable contact stress", Kind::PRESSURE)?);
    let allow = need_pos(&mut b, "allowable shaft stress", Kind::PRESSURE)?;
    let (kt, kts) = (need_factor(&mut b, "bending notch factor")?, need_factor(&mut b, "torsion notch factor")?);
    let mut bearings: Vec<(String, f64, f64)> = vec![];
    for g in b.many("bearing") {
        let (n, m) = named(&g, &["bore", "c"])?;
        bearings.push((n, get_pos(&m, "bore", &g, Kind::LENGTH)?, get_pos(&m, "c", &g, Kind::FORCE)?));
    }
    // The smallest bore first, and of one bore the lightest.
    bearings.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
    let number_of = |n: &str, g: &Got, k: usize| if n == (k + 1).to_string() { Ok(()) } else { Err(format!("line {}: {} is expected here. Stages and shafts are listed in their order, 1, 2 and so on.", g.0, k + 1)) };
    let stages = b.many("stage");
    let shafts = b.many("shaft");
    b.finish(KNOWN)?;
    if stages.is_empty() || shafts.len() != stages.len() + 1 {
        return Err(format!("{} stages need {} shafts, and {} are listed.", stages.len(), stages.len() + 1, shafts.len()));
    }
    let mut lay = vec![];
    for (k, g) in shafts.iter().enumerate() {
        let (n, m) = named(g, &["span", "gear at", "pinion at"])?;
        number_of(&n, g, k)?;
        let span = get_pos(&m, "span", g, Kind::LENGTH)?;
        let at = |key: &str| -> Result<Option<f64>, String> { m.contains_key(key).then(|| get_pos(&m, key, g, Kind::LENGTH)).transpose() };
        let (gear, pinion) = (at("gear at")?, at("pinion at")?);
        if gear.is_some() != (k > 0) || pinion.is_some() != (k < stages.len()) || [gear, pinion].iter().flatten().any(|x| *x >= span) {
            return Err(format!("line {}: the first shaft has a pinion, the last a gear and one between them both, each between the bearings.", g.0));
        }
        lay.push(Shaft { span, gear, pinion });
    }
    let mut j = Job::new(format!("Transmission {title}").trim_end().to_string());
    let (mut torque, mut turns) = (power / (2. * PI * speed), speed);
    let mut shaft_load: Vec<(f64, f64)> = vec![(torque, turns)];
    let mut pushes: Vec<Vec<Push>> = vec![vec![]; lay.len()];
    let mut gears = vec![];
    let mut ratio = 1.;
    for (k, g) in stages.iter().enumerate() {
        let (n, m) = named(g, &["pinion teeth", "gear teeth", "width", "load factor", "pinion j", "gear j"])?;
        number_of(&n, g, k)?;
        let teeth = |key: &str| whole(key, need(&m, key, g)?, 5, 1000).map(|v| v as f64);
        let plain = |key: &str| -> Result<f64, String> { let v = need(&m, key, g)?; bare(key, v.0, &v.1).and_then(|x| if x > 0. { Ok(x) } else { Err(format!("line {}: {key} is more than 0.", v.0)) }) };
        let (z1, z2, wide, load) = (teeth("pinion teeth")?, teeth("gear teeth")?, plain("width")?, plain("load factor")?);
        if load < 1. {
            return Err(format!("line {}: the load factor is {}. It multiplies the load, so it is 1 or more.", g.0, number(load)));
        }
        let (j1, j2) = (plain("pinion j")?, plain("gear j")?);
        let make = |module: f64| Gear {
            module: module / 1e3, alpha_n: 20f64.to_radians(), beta: 0., ha: 1., z1, z2, width: wide * module / 1e3, torque: Some(torque),
            ka: Some(load), kv: Some(1.), km: Some(1.), ks: Some(1.), kb: Some(1.), j1: Some(j1), j2: Some(j2), e1: Some(e), nu1: Some(nu), e2: Some(e), nu2: Some(nu), ..Gear::default()
        };
        let work = |module: f64| -> Result<_, String> {
            let gear = make(module);
            let geo = geometry(&gear)?;
            let s = stresses(&gear, &geo);
            let (Some(p), Some(q), Some(c)) = (s.bending.0, s.bending.1, s.contact) else { return Err("the gears cannot be worked out.".into()) };
            Ok((geo, p.max(q), c))
        };
        let label = format!("stage {}", k + 1);
        // The least module that holds; the largest is told when none does.
        let mut pick = work(modules[modules.len() - 1]).map(|w| (modules[modules.len() - 1], w))?;
        for m in &modules {
            let w = work(*m)?;
            if w.1 <= bend * (1. + 1e-12) && w.2 <= touch * (1. + 1e-12) {
                pick = (*m, w);
                break;
            }
        }
        let (module, (geo, s, c)) = pick;
        j.value(format!("{label}, module"), module, "mm");
        j.value(format!("{label}, centre distance"), geo.a * 1e3, "mm");
        j.checks.push(Check::with_margin(format!("{label}, bending of the teeth"), bend / s - 1., 1., "MS", format!("{} MPa against {} MPa with module {}", number(s / 1e6), number(bend / 1e6), number(module))));
        j.checks.push(Check::with_margin(format!("{label}, contact of the teeth"), touch / c - 1., 1., "MS", format!("{} MPa against {} MPa with module {}", number(c / 1e6), number(touch / 1e6), number(module))));
        j.at_least(&format!("{label}, teeth of the pinion against undercut"), z1.min(z2), Some(geo.z_min.floor()), "");
        j.at_least(&format!("{label}, contact ratio"), geo.eps_alpha, Some(1.2), "");
        let force = 2. * torque / geo.d1;
        let radial = force * 20f64.to_radians().tan();
        // Both pinion and gear of one shaft are pushed the same way across the plane of the shafts, and away from their mates in it.
        if let Some(x) = lay[k].pinion {
            pushes[k].push((x, if k % 2 == 0 { force } else { -force }, -radial));
        }
        if let Some(x) = lay[k + 1].gear {
            pushes[k + 1].push((x, if k % 2 == 0 { -force } else { force }, radial));
        }
        let i = z2 / z1;
        ratio *= i;
        turns /= i;
        torque *= i * good;
        shaft_load.push((torque, turns));
        gears.push((geo, module));
    }
    let mut dia = vec![];
    for (k, s) in lay.iter().enumerate() {
        let (t, n) = shaft_load[k];
        let label = format!("shaft {}", k + 1);
        let (ends, moments) = beam(s.span, &pushes[k]);
        let worst = moments.iter().map(|m| m.1).fold(0., f64::max);
        let least = |m: f64| (32. / (PI * allow) * ((kt * m).powi(2) + 0.75 * (kts * t).powi(2)).sqrt()).cbrt();
        let need_d = least(worst);
        j.value(format!("{label}, torque"), t, "N m");
        j.value(format!("{label}, speed"), n * 60., "rpm");
        j.value(format!("{label}, largest bending moment"), worst, "N m");
        j.value(format!("{label}, least diameter"), need_d * 1e3, "mm");
        let Some(d) = dias.iter().map(|d| d / 1e3).find(|d| *d >= need_d * (1. - 1e-12)) else {
            j.checks.push(fail(format!("{label}, diameter"), format!("{} mm is needed, more than the largest of the sizes.", number(need_d * 1e3))));
            dia.push(need_d);
            continue;
        };
        j.value(format!("{label}, diameter"), d * 1e3, "mm");
        j.checks.push(Check::with_margin(format!("{label}, diameter"), (d - need_d) * 1e3, d * 1e3, "mm", format!("{} mm against at least {} mm", number(d * 1e3), number(need_d * 1e3))));
        dia.push(d);
        // The end of the shaft carries the whole torque and no bending: a bearing may sit on a thinner end, but not on a thicker one.
        let end = least(0.);
        for (e, p) in ends.iter().enumerate() {
            let want = p * (life * n / 1e6).cbrt();
            let name = format!("{label}, bearing {}", e + 1);
            j.value(format!("{name}, load"), *p, "N");
            j.value(format!("{name}, C needed"), want / 1e3, "kN");
            match bearings.iter().find(|b| b.1 >= end * (1. - 1e-12) && b.1 <= d * (1. + 1e-12) && b.2 >= want * (1. - 1e-12)) {
                Some(b) => j.checks.push(Check::with_margin(name, b.2 / want - 1., 1., "MS", format!("{}: bore {} mm, C {} kN against {} kN", b.0, number(b.1 * 1e3), number(b.2 / 1e3), number(want / 1e3)))),
                None if bearings.is_empty() => j.checks.push(Check::not_checked(name, "no bearing was listed.")),
                None => j.checks.push(fail(name, format!("none of the list has a bore from {} to {} mm and C of {} kN or more.", number(end * 1e3), number(d * 1e3), number(want / 1e3)))),
            }
        }
    }
    for (k, (geo, module)) in gears.iter().enumerate() {
        // The foot of the tooth is 1.25 modules under the pitch circle.
        j.at_least(&format!("stage {}, root of the pinion against its shaft", k + 1), geo.d1 * 1e3 - 2.5 * module, Some(dia[k] * 1e3), "mm");
        if let Some((next, _)) = gears.get(k + 1) {
            j.at_least(&format!("stage {}, room between its gear and shaft {}", k + 1, k + 3), (next.a - geo.da2 / 2. - dia[k + 2] / 2.) * 1e3, Some(0.), "mm");
        }
    }
    j.value("ratio", ratio, "");
    j.value("torque out", torque, "N m");
    j.value("speed out", turns * 60., "rpm");
    j.notes.push("The load factor holds application, speed, spread and size in one number of yours, and it is on the teeth alone: shafts and bearings are worked with the plain torque, so take it into the allowable shaft stress and the C that you list. The torque runs from the gear to the pinion, and to the end of the first and the last shaft: a pulley or an overhung load there is not in it. Keys, bending and critical speed of the shafts, static load of the bearings, oil, heat and the housing need their own calculations.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("transmission", argv, run)
}
