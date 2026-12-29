//! Row 46: a statistical tolerance stack with assumed distributions, the process capability of each size, and a sigma or yield target, beside the
//! worst case and RSS: `statics tolerance SIZES.csv --min "0.05 mm" --max "1 mm" [options] [--json]`.
//!
//! ```text
//! name,nominal (mm),plus (mm),minus (mm),direction,distribution,sigma (mm),mean (mm)
//! housing,30,0.10,0.10,adds,normal,0.03,30.01
//! shoulder,12,0.05,0.05,subtracts,normal,0.015,
//! spacer,0.5,0.02,0.02,subtracts,uniform,,
//! end of the sizes
//! ```
//! For the worst case alone the columns distribution, sigma and mean may be left out, or a cell of them stays blank. Then the smallest and the
//! largest gap are worked out and judged, and nothing is said of a yield, a Cpk or a sigma level.
//!
//! One row for each size of a one-direction stack. The gap is the sum of the sizes that add, less the sizes that subtract. A size lies between
//! nominal - minus and nominal + plus (plus and minus are 0 or more; a blank is refused, it is not 0). The units stand in the headings or are
//! given once with `--unit`; nothing is taken for a missing unit. The distribution of each size is said: `normal` (sigma is typed; the mean is
//! typed or, when blank, the middle of the limits, and it is printed), `uniform` (every value between the limits is as likely: sigma is range / sqrt(12)),
//! `triangular` (most likely in the middle: sigma is range / sqrt(24)) or `fixed` (no spread; plus and minus are 0). A sigma or a mean on a
//! size that is not normal is refused. The sizes are taken as independent of each other: that is an assumption of the method, and it is printed.
//! Options: `--min` and `--max` (the gap that is allowed; one at least, with units), `--cpk-target X` (every normal size has to reach it),
//! `--yield-target P` (percent of stacks inside the limits), `--sigma-target Z` (the nearest limit at least Z standard deviations of the gap from
//! its mean), `--simulate N` and `--seed S` (a Monte Carlo run; the seed is printed, and 1 when it is not given), `--unit U`, `--json`.
//! Worst case: every size at its limit, the sum least and most. RSS: the middle of the gap plus and minus the root of the sum of the squares of the
//! half ranges; it is told and never judged, because it holds only for sizes that are independent, centred and normal.
//! Statistical: the mean of the gap is the signed sum of the means, its variance the sum of the variances. Cpk of a normal size is
//! min(USL - mean, mean - LSL) / (3 sigma) with the limits nominal + plus and nominal - minus; a size that is not normal has no Cpk here (Not
//! checked if a target is typed). When every size is normal (or fixed) the gap is normal and its yield is Phi((max - mean) / s) - Phi((min - mean) / s)
//! exactly; the sigma level is the smaller of (mean - min) / s and (max - mean) / s. If a size is not normal the sum is not normal: the yield
//! and the sigma level then come only from `--simulate`, and a target on them is Not checked without it.
//! A simulation draws N stacks by a generator of Statics (splitmix64, Box-Muller) from the seed. The yield estimate comes with a 95 percent
//! Wilson interval: a yield target passes only when the whole interval is above it, fails only when the whole interval is below it, and
//! is Not checked when it is between: the sampling error is part of the verdict. When every size is normal the exact value decides, and the run is printed beside it.

use quarter_units::{number, units, Kind};
use serde_json::json;

use crate::field::bare;
use crate::job::{all_of, asks_help, quoted};
use crate::margins::Say;
use crate::stack;
use crate::tab;
use crate::verdict::{self, bad, parse_args, phi, pretty, quantity, read_file, Check};

pub const END: &str = "end of the sizes";
const MOST_SIMULATED: f64 = 20_000_000.;
const LEAST_SIMULATED: f64 = 1000.;
static LENGTH: [Kind; 1] = [Kind::LENGTH];
const COLUMNS: [(&str, &[&str]); 8] = [
    ("name", &["name", "size", "part", "dimension", "feature"]),
    ("nominal", &["nominal", "nom"]),
    ("plus", &["plus", "upper", "plustolerance"]),
    ("minus", &["minus", "lower", "minustolerance"]),
    ("direction", &["direction", "dir", "sign"]),
    ("distribution", &["distribution", "dist"]),
    ("sigma", &["sigma", "standarddeviation", "sd"]),
    ("mean", &["mean", "processmean", "centre", "center"]),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dist {
    Normal,
    Uniform,
    Triangular,
    Fixed,
    /// Nobody said it. The worst case does not need it.
    Unsaid,
}

#[derive(Debug, Clone)]
pub struct Size {
    pub line: usize,
    pub name: String,
    /// All lengths in metres.
    pub nominal: f64,
    pub plus: f64,
    pub minus: f64,
    pub adds: bool,
    pub dist: Dist,
    pub sigma: f64,
    pub mean: f64,
    pub mean_typed: bool,
}

impl Size {
    pub fn lsl(&self) -> f64 {
        self.nominal - self.minus
    }
    pub fn usl(&self) -> f64 {
        self.nominal + self.plus
    }
    pub fn mid(&self) -> f64 {
        0.5 * (self.lsl() + self.usl())
    }
    pub fn sign(&self) -> f64 {
        if self.adds { 1. } else { -1. }
    }
    pub fn cpk(&self) -> Option<f64> {
        (self.dist == Dist::Normal).then(|| (self.usl() - self.mean).min(self.mean - self.lsl()) / (3. * self.sigma))
    }
}

/// The sizes and the unit that they are shown in. All that is missing or wrong comes in one answer.
pub fn parse(text: &str, unit_opt: Option<&str>) -> Result<(Vec<Size>, String), Vec<String>> {
    let t = tab::read_with(text, END, "sizes", &COLUMNS, |c| if ["nominal", "plus", "minus", "sigma", "mean"].contains(&c) { &LENGTH } else { &[] }).map_err(|e| vec![e])?;
    let mut errs: Vec<String> = vec![];
    let absent: Vec<&str> = COLUMNS.iter().enumerate().filter(|(k, c)| t.at[*k].is_none() && !["distribution", "sigma", "mean"].contains(&c.0)).map(|(_, c)| c.0).collect();
    match absent.len() {
        0 => {}
        1 => errs.push(format!("the column {} is missing.", quoted(&absent))),
        _ => errs.push(format!("the columns {} are missing.", quoted(&absent))),
    }
    if t.rows.is_empty() {
        errs.push("the sizes have a heading and no row.".into());
    }
    // The factor of each length column to metres.
    let mut factor = [1.0_f64; 8];
    let mut label = String::new();
    let (mut unsaid, mut twice): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    for k in [1usize, 2, 3, 6, 7] {
        if t.at[k].is_none() {
            continue;
        }
        let u = match (t.units[k].as_deref(), unit_opt) {
            (Some(_), Some(_)) => {
                twice.push(COLUMNS[k].0);
                continue;
            }
            (Some(u), None) | (None, Some(u)) => u.to_string(),
            (None, None) => {
                unsaid.push(COLUMNS[k].0);
                continue;
            }
        };
        match units(&u) {
            Some((f, Kind::LENGTH)) => factor[k] = f,
            _ => errs.push(format!("the unit \"{u}\" of the column \"{}\" is not a length unit.", COLUMNS[k].0)),
        }
        if k == 1 {
            label = u;
        }
    }
    if !twice.is_empty() {
        errs.push(format!("{} {} has a unit in its heading and --unit is given too. Which one counts is not known.", if twice.len() == 1 { "the column" } else { "each of the columns" }, quoted(&twice)));
    }
    if !unsaid.is_empty() {
        errs.push(format!("the unit of {} {} is not said. Write it in the heading, as in \"nominal (mm)\", or give --unit.", if unsaid.len() == 1 { "the column" } else { "the columns" }, quoted(&unsaid)));
    }
    let mut out: Vec<Size> = vec![];
    let mut names: Vec<(String, usize)> = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0).to_string();
        if name.is_empty() && t.at[0].is_some() {
            errs.push(format!("line {}: the name of the size is blank.", r.line));
        } else if let Some(first) = names.iter().find(|n| n.0 == name.to_lowercase()).filter(|_| !name.is_empty()) {
            errs.push(format!("line {}: the size \"{name}\" is there twice (line {}).", r.line, first.1));
        }
        names.push((name.to_lowercase(), r.line));
        match size(&t, r, &factor, &name) {
            Ok(s) => out.push(s),
            Err(e) => errs.extend(e),
        }
    }
    if errs.is_empty() { Ok((out, label)) } else { Err(errs) }
}

/// One row, with all that is wrong in it. A column that is not there was said once, and is not said again for each row.
fn size(t: &tab::Table, r: &crate::csv::Record, factor: &[f64; 8], name: &str) -> Result<Size, Vec<String>> {
    let mut errs: Vec<String> = vec![];
    let cell = |k: usize| t.cell(r, k);
    let len = |k: usize, what: &str| -> Result<f64, String> {
        if t.at[k].is_none() && k < 6 {
            return Ok(0.);
        }
        let c = cell(k);
        if c.is_empty() {
            return Err(format!("line {}: the {what} of {name} is blank. A blank is not 0: type 0 if it is 0.", r.line));
        }
        Ok(bare(what, r.line, c)? * factor[k])
    };
    let mut take = |v: Result<f64, String>| v.unwrap_or_else(|e| {
        errs.push(e);
        f64::NAN
    });
    let (nominal, plus, minus) = (take(len(1, "nominal")), take(len(2, "plus")), take(len(3, "minus")));
    if plus < 0. || minus < 0. {
        errs.push(format!("line {}: plus and minus of {name} are 0 or more. The minus is how much smaller the size may be.", r.line));
    }
    let adds = match cell(4).to_lowercase().as_str() {
        "adds" | "add" | "+" => true,
        "subtracts" | "subtract" | "-" => false,
        "" => {
            if t.at[4].is_some() {
                errs.push(format!("line {}: the direction of {name} is blank. Say adds or subtracts.", r.line));
            }
            true
        }
        o => {
            errs.push(format!("line {}: the direction \"{o}\" is not known. Say adds or subtracts.", r.line));
            true
        }
    };
    let dist = match cell(5).to_lowercase().as_str() {
        "normal" => Dist::Normal,
        "uniform" => Dist::Uniform,
        "triangular" => Dist::Triangular,
        "fixed" => Dist::Fixed,
        "" => Dist::Unsaid,
        o => {
            errs.push(format!("line {}: the distribution \"{o}\" is not known. Known: normal, uniform, triangular, fixed. Leave it blank when only the worst case counts.", r.line));
            return Err(errs);
        }
    };
    let range = plus + minus;
    if t.at[2].is_some() && t.at[3].is_some() && plus >= 0. && minus >= 0. {
        if dist == Dist::Fixed && range > 0. {
            errs.push(format!("line {}: {name} is fixed and has a tolerance. A fixed size has plus 0 and minus 0.", r.line));
        }
        if !matches!(dist, Dist::Fixed | Dist::Unsaid) && range == 0. {
            errs.push(format!("line {}: {name} has plus 0 and minus 0 and a distribution. Say fixed, or give it a tolerance.", r.line));
        }
    }
    let (mut sigma, mut mean, mut mean_typed) = (0., nominal + 0.5 * (plus - minus), false);
    match dist {
        Dist::Normal => {
            match len(6, "sigma") {
                Ok(s) if s > 0. => sigma = s,
                Ok(_) => errs.push(format!("line {}: the sigma of {name} has to be more than 0.", r.line)),
                Err(e) if cell(6).is_empty() => errs.push(format!("{e} When only the worst case counts, leave the distribution blank: then no sigma is needed.")),
                Err(e) => errs.push(e),
            }
            if !cell(7).is_empty() {
                match bare("mean", r.line, cell(7)) {
                    Ok(m) => (mean, mean_typed) = (m * factor[7], true),
                    Err(e) => errs.push(e),
                }
            }
        }
        Dist::Unsaid if !cell(6).is_empty() || !cell(7).is_empty() => errs.push(format!("line {}: {name} has a sigma or a mean and no distribution. Say normal, or leave both blank.", r.line)),
        _ if !cell(6).is_empty() || !cell(7).is_empty() => errs.push(format!("line {}: {name} is not normal, and a sigma or a mean is typed. Leave both blank: the spread comes from the limits.", r.line)),
        Dist::Uniform => sigma = range / 12f64.sqrt(),
        Dist::Triangular => sigma = range / 24f64.sqrt(),
        _ => {}
    }
    if errs.is_empty() { Ok(Size { line: r.line, name: name.to_string(), nominal, plus, minus, adds, dist, sigma, mean, mean_typed }) } else { Err(errs) }
}

pub struct Run {
    pub n: usize,
    pub seed: u64,
    pub inside: usize,
    pub p: f64,
    pub low: f64,
    pub high: f64,
}

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn uniform(state: &mut u64) -> f64 {
    ((splitmix(state) >> 11) as f64 + 0.5) / 9_007_199_254_740_992.0
}

fn wilson(inside: usize, n: usize) -> (f64, f64, f64) {
    let (k, n) = (inside as f64, n as f64);
    let (p, z) = (k / n, 1.959_963_984_540_054);
    let d = 1. + z * z / n;
    let c = (p + z * z / (2. * n)) / d;
    let h = z * (p * (1. - p) / n + z * z / (4. * n * n)).sqrt() / d;
    (p, (c - h).max(0.), (c + h).min(1.))
}

/// N stacks drawn from the seed; the share that falls between the limits (metres, either may be missing).
pub fn simulate(sizes: &[Size], lo: Option<f64>, hi: Option<f64>, n: usize, seed: u64) -> Run {
    let mut state = seed;
    let mut inside = 0usize;
    for _ in 0..n {
        let mut gap = 0.;
        for s in sizes {
            let x = match s.dist {
                Dist::Fixed | Dist::Unsaid => s.nominal,
                Dist::Uniform => s.lsl() + (s.usl() - s.lsl()) * uniform(&mut state),
                Dist::Triangular => s.lsl() + (s.usl() - s.lsl()) * 0.5 * (uniform(&mut state) + uniform(&mut state)),
                Dist::Normal => {
                    let (u1, u2) = (uniform(&mut state), uniform(&mut state));
                    s.mean + s.sigma * (-2. * u1.ln()).sqrt() * (2. * std::f64::consts::PI * u2).cos()
                }
            };
            gap += s.sign() * x;
        }
        let gap = snap(gap);
        if lo.map_or(true, |l| gap >= l) && hi.map_or(true, |h| gap <= h) {
            inside += 1;
        }
    }
    let (p, low, high) = wilson(inside, n);
    Run { n, seed, inside, p, low, high }
}

pub struct Worked {
    pub nominal: f64,
    pub worst: (f64, f64),
    pub rss: (f64, f64),
    pub mean: f64,
    pub sigma: f64,
    pub all_normal: bool,
}

/// Sums of lengths carry rounding, so a stack that is line to line would be a hair under 0 and fail a smallest gap of 0.
/// Kept to a picometre, as stack.rs does.
fn snap(v: f64) -> f64 {
    (v * 1e12).round() / 1e12 + 0.
}

pub fn work(sizes: &[Size]) -> Worked {
    let nominal = sizes.iter().map(|s| s.sign() * s.nominal).sum();
    let lo = snap(sizes.iter().map(|s| if s.adds { s.lsl() } else { -s.usl() }).sum());
    let hi = snap(sizes.iter().map(|s| if s.adds { s.usl() } else { -s.lsl() }).sum());
    let mid: f64 = sizes.iter().map(|s| s.sign() * s.mid()).sum();
    let rss = sizes.iter().map(|s| (0.5 * (s.usl() - s.lsl())).powi(2)).sum::<f64>().sqrt();
    let mean = snap(sizes.iter().map(|s| s.sign() * s.mean).sum());
    let sigma = sizes.iter().map(|s| s.sigma * s.sigma).sum::<f64>().sqrt();
    Worked { nominal, worst: (lo, hi), rss: (mid - rss, mid + rss), mean, sigma, all_normal: sizes.iter().all(|s| matches!(s.dist, Dist::Normal | Dist::Fixed)) }
}

/// The share of stacks between the limits when the gap is normal with this mean and sigma.
pub fn normal_yield(mean: f64, sigma: f64, lo: Option<f64>, hi: Option<f64>) -> f64 {
    if sigma == 0. {
        return if lo.map_or(true, |l| mean >= l) && hi.map_or(true, |h| mean <= h) { 1. } else { 0. };
    }
    let up = hi.map_or(1., |h| phi((h - mean) / sigma));
    let down = lo.map_or(0., |l| phi((l - mean) / sigma));
    (up - down).max(0.)
}

fn dist_word(d: Dist) -> &'static str {
    match d {
        Dist::Normal => "normal",
        Dist::Uniform => "uniform",
        Dist::Triangular => "triangular",
        Dist::Fixed => "fixed",
        Dist::Unsaid => "no distribution",
    }
}

/// The sizes of the help and of the guide: a housing, with a shoulder and a bearing in it.
pub const EXAMPLE: &str = "name,nominal (mm),plus (mm),minus (mm),direction
housing,30,0.10,0.10,adds
shoulder,12,0.05,0.05,subtracts
bearing,17,0,0.12,subtracts
end of the sizes
";

fn help(usage: &str) -> String {
    format!("{usage}
Whether the gap of a tolerance stack stays inside its limits. An example of SIZES.csv:

{EXAMPLE}
statics tolerance SIZES.csv --min \"0.5 mm\" --max \"1.5 mm\"

A size lies between nominal - minus and nominal + plus. It adds to the gap or subtracts from it. The last line says that the file is whole.
That is all the worst case needs. For a yield, a Cpk or a sigma level add the columns distribution, sigma (mm) and mean (mm):
normal needs a sigma, and uniform, triangular and fixed need none.
")
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics tolerance SIZES.csv (--min \"0.05 mm\" | --max \"1 mm\") [--unit U] [--cpk-target X] [--yield-target PERCENT] [--sigma-target Z] [--simulate N] [--seed S] [--json]\n";
    if asks_help(argv) {
        return (help(usage), String::new(), 0);
    }
    let a = match parse_args(argv, usage, &["--min", "--max", "--unit", "--cpk-target", "--yield-target", "--sigma-target", "--simulate", "--seed"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let go = || -> Result<(String, String, i32), String> {
        let text = read_file(&a.file)?;
        let limitless = a.get("--min").is_none() && a.get("--max").is_none();
        let (sizes, label) = parse(&text, a.get("--unit")).map_err(|mut e| {
            if limitless {
                e.push("no limit for the gap is given. Say --min or --max, with the unit.".into());
            }
            format!("{}: {}", a.file, all_of(e, "tolerance"))
        })?;
        let lo = a.get("--min").map(|s| quantity("--min", s, Kind::LENGTH)).transpose()?.map(snap);
        let hi = a.get("--max").map(|s| quantity("--max", s, Kind::LENGTH)).transpose()?.map(snap);
        if lo.is_none() && hi.is_none() {
            return Err(format!("no limit for the gap is given. Say --min or --max, with the unit.\n{usage}"));
        }
        if let (Some(l), Some(h)) = (lo, hi) {
            if l > h {
                return Err("--min is above --max.".into());
            }
        }
        let positive = |key: &str| -> Result<Option<f64>, String> {
            let v = a.number(key)?;
            if v.is_some_and(|x| x <= 0.) {
                return Err(format!("{key} has to be more than 0."));
            }
            Ok(v)
        };
        let cpk_t = positive("--cpk-target")?;
        let sig_t = positive("--sigma-target")?;
        let yield_t = positive("--yield-target")?;
        if yield_t.is_some_and(|y| y > 100.) {
            return Err("--yield-target is a percent: 100 or less.".into());
        }
        if yield_t.is_some_and(|y| y <= 1.) {
            return Err("--yield-target is a percent and not a share: write 99.73 for 99.73 percent, not 0.9973.".into());
        }
        let sim_n = match a.number("--simulate")? {
            None => None,
            Some(v) if v.fract() == 0. && (LEAST_SIMULATED..=MOST_SIMULATED).contains(&v) => Some(v as usize),
            Some(_) => return Err(format!("--simulate has to be a whole number from {} to {}.", LEAST_SIMULATED, MOST_SIMULATED)),
        };
        let seed = match a.get("--seed") {
            None => 1u64,
            Some(s) => s.trim().parse::<u64>().map_err(|_| format!("--seed \"{s}\" has to be a whole number, 0 or more."))?,
        };
        if a.get("--seed").is_some() && sim_n.is_none() {
            return Err("--seed is given without --simulate.".into());
        }
        // Sizes whose distribution nobody said: the worst case stands, and nothing is told of the spread.
        let unsaid: Vec<&str> = sizes.iter().filter(|s| s.dist == Dist::Unsaid).map(|s| s.name.as_str()).collect();
        if sim_n.is_some() && !unsaid.is_empty() {
            return Err(format!("--simulate needs the distribution of every size. Nobody said it for {}.", unsaid.join(", ")));
        }
        let spread = unsaid.is_empty();
        let no_spread = format!("the distribution of {} is not said. Add it, with a sigma when it is normal.", unsaid.join(", "));
        let f = units(&label).map_or(1., |u| u.0);
        let show = |v: f64| number(v / f);
        let w = work(&sizes);
        // Which size contributes most. The variance goes by the sigmas when each spread is known, and by the tolerances, as RSS does, when not.
        let shares = stack::shares(sizes.iter().map(|s| { let half = 0.5 * (s.plus + s.minus); (s.name.clone(), half, if spread { s.sigma } else { half }) }).collect());
        let run = sim_n.map(|n| simulate(&sizes, lo, hi, n, seed));
        let exact = w.all_normal.then(|| normal_yield(w.mean, w.sigma, lo, hi));
        // The nearest limit in standard deviations of the gap (only when the gap is normal).
        let z = if w.all_normal && w.sigma > 0. { Some(lo.map(|l| (w.mean - l) / w.sigma).into_iter().chain(hi.map(|h| (h - w.mean) / w.sigma)).fold(f64::INFINITY, f64::min)) } else { None };
        let mut checks: Vec<Check> = vec![];
        if let Some(l) = lo {
            checks.push(Check::at_least("worst case, smallest gap", w.worst.0 / f, l / f, &label, format!("{} {label} against the least {} {label}", show(w.worst.0), show(l))));
        }
        if let Some(h) = hi {
            checks.push(Check::at_most("worst case, largest gap", w.worst.1 / f, h / f, &label, format!("{} {label} against the most {} {label}", show(w.worst.1), show(h))));
        }
        // The worst case stands on every piece inside its limits. A typed mean beyond them says that most pieces are not.
        let beyond: Vec<&str> = sizes.iter().filter(|s| s.mean < s.lsl() - 1e-9 * s.nominal.abs() || s.mean > s.usl() + 1e-9 * s.nominal.abs()).map(|s| s.name.as_str()).collect();
        if !beyond.is_empty() {
            for c in checks.iter_mut().filter(|c| c.say == Say::Pass) {
                *c = Check::not_checked(c.name.clone(), format!("the mean of {} is outside its own limits, so most pieces are too, and the worst case of the limits is not the worst case of the pieces.", beyond.join(", ")));
            }
        }
        if let Some(t) = cpk_t {
            for s in &sizes {
                match s.cpk() {
                    Some(c) => checks.push(Check::at_least(format!("Cpk of {}", s.name), c, t, "", format!("Cpk {} against the target {}", number(c), number(t)))),
                    None if s.dist == Dist::Unsaid => checks.push(Check::not_checked(format!("Cpk of {}", s.name), "its distribution is not said. Say normal, with its sigma.")),
                    None => checks.push(Check::not_checked(format!("Cpk of {}", s.name), format!("the size is {}, not normal: Cpk is defined for a normal size.", dist_word(s.dist)))),
                }
            }
        }
        if let Some(t) = sig_t {
            match z {
                Some(zv) => checks.push(Check::at_least("sigma level of the gap", zv, t, "sigma", format!("the nearest limit is {} standard deviations of the gap from its mean, against the target {}", number(zv), number(t)))),
                None if !spread => checks.push(Check::not_checked("sigma level of the gap", no_spread.clone())),
                None if w.all_normal => checks.push(Check::not_checked("sigma level of the gap", "the gap has no spread: every size is fixed.")),
                None => checks.push(Check::not_checked("sigma level of the gap", "a size is not normal, so the gap is not normal and a sigma level has no meaning. Use --yield-target with --simulate.")),
            }
        }
        if let Some(t) = yield_t {
            match (&exact, &run) {
                (Some(y), _) => checks.push(Check::at_least("yield of the gap", y * 100., t, "percent", format!("{} percent of stacks are inside the limits (exact for a normal gap), against the target {} percent", number(y * 100.), number(t)))),
                (None, Some(r)) => {
                    let (lo_p, hi_p) = (r.low * 100., r.high * 100.);
                    let what = format!("simulated yield {} percent, 95 percent interval {} to {} percent ({} stacks, seed {}), target {} percent", number(r.p * 100.), number(lo_p), number(hi_p), r.n, r.seed, number(t));
                    if lo_p >= t {
                        checks.push(Check::at_least("yield of the gap", lo_p, t, "percent", what));
                    } else if hi_p < t {
                        checks.push(Check::at_least("yield of the gap", hi_p, t, "percent", what));
                    } else {
                        checks.push(Check::not_checked("yield of the gap", format!("{what}: the target is inside the interval, so the sampling error does not allow a verdict. Use more stacks.")));
                    }
                }
                (None, None) if !spread => checks.push(Check::not_checked("yield of the gap", no_spread.clone())),
                (None, None) => checks.push(Check::not_checked("yield of the gap", "a size is not normal, so the yield of the gap is not known without a simulation. Use --simulate N.")),
            }
        }
        let code = verdict::code(&checks);
        let mut notes = if !spread { vec!["Worst case only: every size at its limit. For a yield, a Cpk or a sigma level say the distribution of each size.".to_string(), "RSS is told and not judged: it holds only for sizes that are independent, centred and normal.".to_string()] } else { vec![
            "Method: the sizes are taken as independent of each other. That is an assumption, not a check.".to_string(),
            "RSS is told and not judged: it holds only for sizes that are independent, centred and normal.".to_string(),
            "A normal size is not cut off at its limits: its tail is the part that is out of tolerance.".to_string(),
        ] };
        if sizes.iter().any(|s| s.dist == Dist::Normal && !s.mean_typed) {
            notes.push("A normal size with no mean typed is centred in its limits (the middle is printed).".into());
        }
        if run.is_some() && w.all_normal {
            notes.push("Every size is normal, so the exact yield decides and the simulation is printed beside it.".into());
        }
        if spread && cpk_t.is_none() && yield_t.is_none() && sig_t.is_none() {
            notes.push("No Cpk, yield or sigma target was typed: the statistics are told, and only the worst case is judged.".into());
        }
        if a.json {
            let sz: Vec<_> = sizes.iter().map(|s| json!({"name": s.name, "distribution": dist_word(s.dist), "direction": if s.adds { "adds" } else { "subtracts" }, "nominal": s.nominal / f, "lower_limit": s.lsl() / f, "upper_limit": s.usl() / f, "mean": s.mean / f, "mean_typed": s.mean_typed, "sigma": (s.dist != Dist::Unsaid).then(|| s.sigma / f), "cpk": s.cpk()})).collect();
            let v = json!({
                "result": verdict::result_word(code), "exit": code, "unit": label, "sizes": sz, "gap_nominal": w.nominal / f, "gap_min_limit": lo.map(|l| l / f), "gap_max_limit": hi.map(|h| h / f),
                "worst_case": {"smallest": w.worst.0 / f, "largest": w.worst.1 / f}, "rss": {"smallest": w.rss.0 / f, "largest": w.rss.1 / f, "judged": false},
                "statistical": {"all_normal": w.all_normal, "mean": spread.then(|| w.mean / f), "sigma": spread.then(|| w.sigma / f), "yield_exact": exact, "sigma_level": z, "cpk_of_gap": z.map(|v| v / 3.)},
                "contributors": shares.iter().map(|s| json!({"name": s.name, "half_range": s.half / f, "worst_case_share": s.worst, "variance_share": s.variance})).collect::<Vec<_>>(), "variance_share_from": if spread { "sigma" } else { "half_range" },
                "simulation": run.as_ref().map(|r| json!({"stacks": r.n, "seed": r.seed, "inside": r.inside, "yield": r.p, "interval_95_low": r.low, "interval_95_high": r.high})),
                "checks": verdict::checks_json(&checks), "notes": notes,
            });
            return Ok(pretty(&v, code));
        }
        let mut t = format!("{} of {} sizes, gap nominal {} {label}; limits {} to {} {label}\n", if spread { "Statistical stack" } else { "Worst case stack" }, sizes.len(), show(w.nominal), lo.map_or("none".into(), show), hi.map_or("none".into(), show));
        for s in &sizes {
            if s.dist == Dist::Unsaid {
                t += &format!("  {} ({}): {} to {} {label}\n", s.name, if s.adds { "adds" } else { "subtracts" }, show(s.lsl()), show(s.usl()));
                continue;
            }
            t += &format!("  {} ({}, {}): {} to {} {label}, mean {} {label}{}, sigma {} {label}, Cpk {}\n", s.name, if s.adds { "adds" } else { "subtracts" }, dist_word(s.dist), show(s.lsl()), show(s.usl()), show(s.mean), if s.mean_typed { "" } else { " (the middle)" }, show(s.sigma), s.cpk().map_or("none".into(), number));
        }
        t += &format!("Worst case: smallest gap {} {label}, largest {} {label}\n", show(w.worst.0), show(w.worst.1));
        t += &format!("RSS (told, not judged): {} to {} {label}\n", show(w.rss.0), show(w.rss.1));
        if !shares.is_empty() {
            t += &format!("What contributes most, by its share of the worst case and of the variance ({}):\n", if spread { "from the sigmas" } else { "from the tolerances, as RSS takes them" });
            shares.iter().for_each(|s| t += &format!("  {}: {} of the worst case, {} of the variance\n", s.name, stack::percent(s.worst), stack::percent(s.variance)));
        }
        if spread {
            t += &format!("Statistical: mean gap {} {label}, sigma of the gap {} {label}\n", show(w.mean), show(w.sigma));
        }
        match (exact, z) {
            _ if !spread => {}
            (Some(y), z) => t += &format!("Exact yield for a normal gap: {} percent{}\n", number(y * 100.), z.map_or(String::new(), |v| format!("; nearest limit at {} sigma, Cpk of the gap {}", number(v), number(v / 3.)))),
            _ => t += "A size is not normal: the gap is not normal, so no exact yield or sigma level.\n",
        }
        if let Some(r) = &run {
            t += &format!("Simulation: {} stacks, seed {}: yield {} percent, 95 percent interval {} to {} percent\n", r.n, r.seed, number(r.p * 100.), number(r.low * 100.), number(r.high * 100.));
        }
        t += &verdict::checks_text(&checks);
        notes.iter().for_each(|n| t += &format!("{n}\n"));
        Ok((t, String::new(), code))
    };
    match go() {
        Ok(x) => x,
        Err(e) => bad(e),
    }
}
