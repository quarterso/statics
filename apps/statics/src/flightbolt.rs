//! Row 226: a preloaded fastener of spaceflight hardware by NASA-STD-5020B (6 August 2021, opened): preload by torque
//! control with its variation, separation, ultimate, yield, shear with tension, slip and the locking feature.
//! Every load, allowable and factor is typed. The numbers that this file holds are of the standard itself: the 25 and
//! 35 percent variation (Table 3), 5 percent relaxation (Table 1), the friction ceilings (4.4.6) and Table 5.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{margin, need_factor, need_ratio_in, need_ratio_pos, need_yes, need_zero_up, ratio_in, whole};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics flight bolt 1";
pub const END: &str = "end of the bolt";
const KNOWN: &str = "title, fasteners in joint, bolt diameter, torque, torque tolerance, torque above running torque, breakaway torque min, locking torque max, lubricated, separation critical, preload test, test sets, test torque, tested lot, nut factor, preload variation, relaxation, all metal joint, creep loss, thermal increase, thermal loss, limit tension, limit shear, shear plane, bending stress, ultimate tension allowable, yield tension allowable, ultimate shear allowable, tensile strength, ultimate factor, yield factor, separation factor, slip factor, fitting factor, load introduction factor, stiffness factor, friction coefficient, friction from test, clean uncoated metal, locking feature, bolt rotates";

/// Table 5: two-sided 90/95 factors of a normal distribution, by the number of tests.
const TABLE_5: [(usize, f64); 40] = [
    (2, 31.092), (3, 8.306), (4, 5.368), (5, 4.291), (6, 3.733), (7, 3.390), (8, 3.156), (9, 2.986), (10, 2.856), (11, 2.754),
    (12, 2.670), (13, 2.601), (14, 2.542), (15, 2.492), (16, 2.449), (17, 2.410), (18, 2.376), (19, 2.346), (20, 2.319), (21, 2.294),
    (22, 2.272), (23, 2.251), (24, 2.232), (25, 2.215), (26, 2.199), (27, 2.184), (28, 2.170), (29, 2.157), (30, 2.145), (35, 2.094),
    (40, 2.055), (45, 2.024), (50, 1.999), (55, 1.978), (60, 1.960), (65, 1.944), (70, 1.931), (80, 1.908), (90, 1.890), (100, 1.875),
];

/// The factor of the next smaller number of tests in the table, which is the larger factor.
fn spread_factor(tests: usize) -> Option<f64> {
    TABLE_5.iter().rev().find(|t| t.0 <= tests).map(|t| t.1)
}

/// The mean, and the variation up, down and at 90/95 (Eqs. 31 and 33 to 36).
pub fn from_tests(p: &[f64]) -> Option<(f64, f64, f64, f64)> {
    let s = spread_factor(p.len())?;
    let n = p.len() as f64;
    let mean = p.iter().sum::<f64>() / n;
    let sd = (p.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
    let (lo, hi) = p.iter().fold((f64::INFINITY, 0f64), |m, x| (m.0.min(*x), m.1.max(*x)));
    Some((mean, hi / mean - 1., 1. - lo / mean, s * sd / mean))
}

/// The applied load at which the fastening system reaches `allow` (Eqs. 6, 7, 10, 11 and 15 to 17), and whether the joint opens first.
pub fn capacity(allow: f64, most: f64, nphi: f64) -> (f64, bool) {
    if most >= allow {
        return (allow - most, false);
    }
    let reach = if nphi > 0. { (allow - most) / nphi } else { f64::INFINITY };
    let opens = most / (1. - nphi);
    if opens < reach { (allow, true) } else { (reach.min(allow), false) }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "flight bolt")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("fasteners in joint", "Enter how many share the joint.")?;
    let nf = whole("fasteners in joint", &g, 1, 10_000)?;
    let d = need_pos(&mut b, "bolt diameter", Kind::LENGTH)?;
    let torque = need_pos(&mut b, "torque", Kind::MOMENT)?;
    let tol = need_zero_up(&mut b, "torque tolerance", Kind::MOMENT)?;
    let above = need_yes(&mut b, "torque above running torque", "yes if the torque is specified above the running torque, or the locking feature has none.")?;
    let running = if above {
        (0., 0.)
    } else {
        (need_zero_up(&mut b, "breakaway torque min", Kind::MOMENT)?, need_pos(&mut b, "locking torque max", Kind::MOMENT)?)
    };
    let (t_max, t_min) = (torque + tol - running.0, torque - tol - running.1);
    if t_min <= 0. || t_max <= 0. {
        return Err("the least effective torque is 0 or less: the tolerance and the locking torque use up the torque.".into());
    }
    if running.0 > running.1 {
        return Err("the breakaway torque min is more than the locking torque max.".into());
    }
    let lubricated = need_yes(&mut b, "lubricated", "Table 3 needs it: 25 percent variation if yes, 35 if no.")?;
    let critical = need_yes(&mut b, "separation critical", "yes if the joint fails to function when it separates.")?;
    let floor = if lubricated { 0.25 } else { 0.35 };

    let mut tests = vec![];
    for g in b.many("preload test") {
        for w in g.1.split(',') {
            tests.push(field::pos("preload test", &(g.0, w.trim().to_string()), Kind::FORCE)?);
        }
    }
    let mut j = Job::new(format!("Flight fastener, NASA-STD-5020B {title}"));
    let k;
    let up;
    let down;
    if tests.is_empty() {
        k = need_ratio_pos(&mut b, "nut factor", "Enter it, or the measured preloads as preload test = ... lines.")?;
        let v = need_ratio_in(&mut b, "preload variation", 0., 0.95, "Enter it, as in 25 %.")?;
        up = v;
        down = v;
        j.checks.push(Check::not_checked("nominal preload by test", "the nut factor is a typed number. TFSR 6 needs tests of at least six sets of the flight hardware: enter them as preload test lines."));
        if critical {
            j.checks.push(Check::not_checked("preload variation", "a separation-critical joint needs the 90/95 variation from tests (Table 3)."));
        } else if v < floor {
            j.checks.push(fail("preload variation", format!("{} % typed, and Table 3 gives at least {} % without a statistical basis", number(v * 100.), number(floor * 100.))));
        } else {
            j.checks.push(pass("preload variation", format!("{} % typed, at least {} % needed (Table 3)", number(v * 100.), number(floor * 100.))));
        }
    } else {
        let g = b.need("test sets", "Enter how many sets of hardware were tested.")?;
        let sets = whole("test sets", &g, 1, 10_000)?;
        if sets > tests.len() {
            return Err(format!("line {}: {sets} test sets and only {} measured preloads.", g.0, tests.len()));
        }
        let lot = b.once("tested lot")?;
        if critical {
            j.checks.push(match lot.as_ref().map(|g| g.1.to_lowercase()).as_deref() {
                Some("flight lot" | "three lots") => pass("tested lot", "the flight lot, or equal numbers from three lots or more (Table 3)"),
                Some(_) => return Err("the tested lot is flight lot or three lots.".into()),
                None => Check::not_checked("tested lot", "a separation-critical joint needs tests of the flight lot, or equal numbers from three lots (Table 3). Enter tested lot = flight lot, or three lots."),
            });
        }
        let at = need_pos(&mut b, "test torque", Kind::MOMENT)?;
        let Some((mean, a_max, a_min, stat)) = from_tests(&tests) else { return Err("one measured preload has no variation. Enter at least two.".into()) };
        k = at / (d * mean);
        j.value("measured mean preload", mean / 1e3, "kN");
        j.value("nut factor from the tests", k, "");
        j.value("measured variation, up", a_max * 100., "%");
        j.value("measured variation, down", a_min * 100., "%");
        j.value("variation at 90/95", stat * 100., "%");
        up = a_max.max(floor);
        // Table 3: a separation-critical joint takes the larger of the statistical and the measured variation.
        down = if critical { stat.max(a_min) } else { a_min.max(floor) };
        if down >= 1. {
            return Err(format!("the preload variation from the tests is {} %: no least preload is left. Test more pieces or control the preload better.", number(down * 100.)));
        }
        let name = "nominal preload by test";
        // Table 2, note 1: three tests on each of six sets, unless reuse is prohibited.
        j.checks.push(if sets < 6 {
            fail(name, format!("{sets} sets tested, at least 6 needed (TFSR 6)"))
        } else if tests.len() < 3 * sets {
            Check::not_checked(name, format!("{} preloads on {sets} sets. Table 2 asks for three on each set unless reuse is prohibited.", tests.len()))
        } else {
            pass(name, format!("{} preloads on {sets} sets, at least 6 sets needed (TFSR 6)", tests.len()))
        });
    }
    let metal = need_yes(&mut b, "all metal joint", "Table 1 takes 5 percent relaxation only for joints with all-metallic clamped parts and no coating.")?;
    let relax = match b.once("relaxation")? {
        Some(g) => ratio_in("relaxation", &g, 0., 0.95)?,
        None if metal => 0.05,
        None => return Err("the line \"relaxation\" is missing. A joint with a non-metallic part or coating needs its tested value (Table 1).".into()),
    };
    if metal && relax < 0.05 {
        return Err("the relaxation is under the 5 percent of Table 1 for an all-metallic joint.".into());
    }
    let creep = need_zero_up(&mut b, "creep loss", Kind::FORCE)?;
    let hot = need_zero_up(&mut b, "thermal increase", Kind::FORCE)?;
    let cold = need_zero_up(&mut b, "thermal loss", Kind::FORCE)?;
    let pt = need_zero_up(&mut b, "limit tension", Kind::FORCE)?;
    let ps = need_zero_up(&mut b, "limit shear", Kind::FORCE)?;
    let tu = need_pos(&mut b, "ultimate tension allowable", Kind::FORCE)?;
    let ty = need_pos(&mut b, "yield tension allowable", Kind::FORCE)?;
    if ty > tu {
        return Err("the yield tension allowable is more than the ultimate one.".into());
    }
    let (fsu, fsy, fsep, ff) = (need_factor(&mut b, "ultimate factor")?, need_factor(&mut b, "yield factor")?, need_factor(&mut b, "separation factor")?, need_factor(&mut b, "fitting factor")?);
    let n = need_ratio_in(&mut b, "load introduction factor", 0., 1., "Appendix A.4. 1 is the conservative end.")?;
    let phi = need_ratio_in(&mut b, "stiffness factor", 0., 0.99, "Bolt stiffness over that of bolt and clamped parts.")?;

    let nom = torque / (k * d);
    let most = (1. + up) * t_max / (k * d) + hot;
    let share = if critical { down } else { down / (nf as f64).sqrt() };
    let first = (1. - share) * t_min / (k * d);
    let least = first * (1. - relax) - creep - cold;
    j.value("nominal initial preload", nom / 1e3, "kN");
    j.value("greatest preload", most / 1e3, "kN");
    j.value("least preload", least / 1e3, "kN");
    if least <= 0. {
        j.checks.push(fail("least preload", "relaxation, creep and temperature use up the preload"));
    }
    margin(&mut j, "greatest preload under yield", most, Some(ty), 1., 1e3, "kN", "");
    if pt > 0. {
        margin(&mut j, "separation", pt, Some(least.max(0.)), ff * fsep, 1e3, "kN", "");
        for (name, allow, fs) in [("ultimate tension", tu, fsu), ("yield tension", ty, fsy)] {
            let (can, opens) = capacity(allow, most, n * phi);
            j.lines.push(format!("  {name}: {}", if opens { "the joint opens first, so the bolt carries the applied load alone" } else { "the bolt reaches its allowable before the joint opens, so preload counts" }));
            margin(&mut j, name, pt, Some(can), ff * fs, 1e3, "kN", "");
        }
    }
    let plane = b.once("shear plane")?;
    let shear_allow = opt_pos(&mut b, "ultimate shear allowable", Kind::FORCE)?;
    let bend = b.once("bending stress")?.map(|g| field::qty("bending stress", &g, Kind::PRESSURE).and_then(|v| if v < 0. { Err(format!("line {}: the bending stress is 0 or more.", g.0)) } else { Ok(v) })).transpose()?;
    let ftu = opt_pos(&mut b, "tensile strength", Kind::PRESSURE)?;
    let mu = b.once("friction coefficient")?.map(|g| ratio_in("friction coefficient", &g, 0.001, 1.)).transpose()?;
    let tested = b.once("friction from test")?.map(|g| crate::hold::yes("friction from test", &g)).transpose()?.unwrap_or(false);
    let clean = b.once("clean uncoated metal")?.map(|g| crate::hold::yes("clean uncoated metal", &g)).transpose()?.unwrap_or(false);
    let slip = b.once("slip factor")?.map(|g| crate::roundout::factor("slip factor", &g)).transpose()?;
    let threads = match plane {
        Some(g) => match g.1.as_str() {
            "threads" => Some(true),
            "body" => Some(false),
            o => return Err(format!("line {}: the shear plane is threads or body, not \"{o}\".", g.0)),
        },
        None => None,
    };
    if ps > 0. {
        margin(&mut j, "ultimate shear", ps, shear_allow, ff * fsu, 1e3, "kN", "the ultimate shear allowable of one shear plane");
    }
    // Bending counts with tension alone too. With no shear and a typed 0 the tension checks say it all.
    if ps > 0. || bend != Some(0.) {
        let name = if ps > 0. { "shear with tension" } else { "bending with tension" };
        let both = match bend {
            None => Check::not_checked(name, "Enter the bending stress of the bolt at limit load, 0 MPa if there is none (4.4.4)."),
            Some(_) if ps > 0. && threads.is_none() => Check::not_checked(name, "Enter shear plane = threads, or shear plane = body."),
            Some(_) if ps > 0. && shear_allow.is_none() => Check::not_checked(name, "no ultimate shear allowable was entered."),
            Some(f) if f > 0. && ftu.is_none() => Check::not_checked(name, "the bending stress needs the tensile strength of the bolt."),
            Some(f) => {
                // Eq. 22 with the threads in the shear plane, Eq. 20 with the full body. Without shear both come to the same limit.
                let (a, c, how) = match threads {
                    _ if ps == 0. => (1., 1., "Eqs. 20 and 22 without shear"),
                    Some(false) => (2.5, 1.5, "Eq. 20, full body in the shear plane"),
                    _ => (1.2, 2., "Eq. 22, threads in the shear plane"),
                };
                let u = ff * fsu;
                let sum = |s: f64| shear_allow.map_or(0f64, |x| s * u * ps / x).powf(a) + (s * u * pt / tu + ftu.map_or(0., |x| s * u * f / x)).powf(c);
                j.value("interaction at ultimate load", sum(1.), "");
                // How far all loads can grow together before the criterion reaches 1.
                let (mut lo, mut hi) = (0f64, 1f64);
                while sum(hi) < 1. && hi < 1e12 {
                    hi *= 2.;
                }
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    if sum(m) <= 1. { lo = m } else { hi = m }
                }
                Check::with_margin(name, lo - 1., 1., "MS", format!("{} at ultimate load, limit 1 ({how})", number(sum(1.))))
            }
        };
        j.checks.push(both);
    }
    if bend.is_some_and(|f| f > 0.) {
        j.checks.push(Check::not_checked("yield with bending", "the yield check above is for tension alone, and the standard gives no criterion for yield with bending."));
    }
    if ps > 0. {
        let name = "joint slip";
        match (mu, slip) {
            (Some(m), Some(fs)) => {
                let top = if clean { 0.2 } else { 0.1 };
                if m > top + 1e-12 && !tested {
                    j.checks.push(fail(name, format!("a friction coefficient of {} without a test: at most {} (4.4.6)", number(m), number(top))));
                } else {
                    // Slip takes the least preload of a joint that is not separation-critical (Eq. 26b); the lower one here is on the near side.
                    let can = m * least.max(0.);
                    j.checks.push(Check::with_margin(name, can / (ff * fs * (ps + m * pt)) - 1., 1., "MS", format!("friction of the least preload {} kN, load {} kN x factors {}", number(can / 1e3), number((ps + m * pt) / 1e3), number(ff * fs))));
                }
            }
            // Half of it typed means that slip was meant to be checked.
            (Some(_), None) => j.checks.push(Check::not_checked(name, "a friction coefficient was entered and no slip factor. Enter slip factor = ..., or take the friction out.")),
            (None, Some(_)) => j.checks.push(Check::not_checked(name, "a slip factor was entered and no friction coefficient. Enter friction coefficient = ..., or take the factor out.")),
            _ => j.notes.push("Slip is not in this calculation: no friction coefficient and slip factor were entered. Friction is not counted as a load path.".into()),
        }
    }
    let g = b.need("locking feature", "none, mechanical, prevailing torque or adhesive.")?;
    let feature = g.1.to_lowercase();
    if !["none", "mechanical", "prevailing torque", "adhesive"].contains(&feature.as_str()) {
        return Err(format!("line {}: the locking feature is none, mechanical, prevailing torque or adhesive.", g.0));
    }
    let rotates = need_yes(&mut b, "bolt rotates", "yes if the bolt is an axis of rotation in operation.")?;
    j.checks.push(match feature.as_str() {
        "none" => fail("locking feature", "each fastening system needs one that does not depend on preload (TFSR 16)"),
        f if rotates && f != "mechanical" => fail("locking feature", format!("{f} on a bolt that rotates in operation: a mechanical one is needed (TFSR 17)")),
        f => pass("locking feature", format!("{f} (TFSR 16 and 17)")),
    });
    b.finish(KNOWN)?;
    if pt == 0. && ps == 0. {
        return Err("the limit tension and the limit shear are both 0: there is no load to check.".into());
    }
    let area = PI * d * d / 4.;
    if tu / area > 3e9 {
        return Err(format!("the ultimate tension allowable is {} MPa on the full diameter, over that of any bolt. Check the units.", number(tu / area / 1e6)));
    }
    j.notes.push("NASA-STD-5020B, Eqs. 1 to 30, 33 to 36 and 86. Linear theory decides whether the joint opens before rupture (Eq. 11); the ductility and edge distance conditions of Figure 8 are not checked.".into());
    j.notes.push("The allowables are of the whole fastening system: the lowest of bolt, nut, insert and pull-out. Not in this calculation: bearing of the clamped parts, fatigue, seals, prying, and the check of the locking torque at installation.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("flight-bolt", argv, run)
}
