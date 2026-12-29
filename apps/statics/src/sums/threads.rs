//! The threads behind the 13 metric coarse ones of `THREADS`: more metric sizes, metric fine threads, and the inch threads UNC and UNF
//! from No. 4 to 1 in, with the SAE and ASTM grades of inch bolts.
//!
//! A sheet keeps a choice by its words, and an older one was tested by its place. So the first 13 and "Other" keep their places,
//! and what came later stands behind them.

use super::*;

/// One inch, in m.
const INCH: f64 = 0.0254;
/// One ksi, in Pa.
const KSI: f64 = 6.894_757_293_168_361e6;

/// A thread of inches: nominal diameter in inches and threads per inch, kept in mm as all of them.
const fn u(name: &'static str, d: f64, n: f64) -> (&'static str, f64, f64) {
    (name, d * 25.4, 25.4 / n)
}

/// Where the metric ones end in `MORE`, and where UNC ends and UNF begins.
const METRIC: usize = 18;
const COARSE: usize = 34;

/// Name, diameter and pitch, in mm. Metric: the pitches of ISO 261 that ISO 898-1 has proof loads for, table 5 and 6. Inch: ASME B1.1,
/// UNC and UNF. None of the two standards was opened: the stress areas that follow from them are held against the printed tables in
/// tests/inch_threads.rs.
pub const MORE: [(&str, f64, f64); 50] = [
    ("M14", 14., 2.), ("M18", 18., 2.5), ("M22", 22., 2.5), ("M27", 27., 3.), ("M30", 30., 3.5),
    ("M8x1", 8., 1.), ("M10x1", 10., 1.), ("M10x1.25", 10., 1.25), ("M12x1.25", 12., 1.25), ("M12x1.5", 12., 1.5), ("M14x1.5", 14., 1.5), ("M16x1.5", 16., 1.5), ("M18x1.5", 18., 1.5), ("M20x1.5", 20., 1.5), ("M22x1.5", 22., 1.5), ("M24x2", 24., 2.), ("M27x2", 27., 2.), ("M30x2", 30., 2.),
    u("No. 4-40 UNC", 0.112, 40.), u("No. 5-40 UNC", 0.125, 40.), u("No. 6-32 UNC", 0.138, 32.), u("No. 8-32 UNC", 0.164, 32.), u("No. 10-24 UNC", 0.19, 24.), u("No. 12-24 UNC", 0.216, 24.), u("1/4-20 UNC", 0.25, 20.), u("5/16-18 UNC", 0.3125, 18.), u("3/8-16 UNC", 0.375, 16.), u("7/16-14 UNC", 0.4375, 14.), u("1/2-13 UNC", 0.5, 13.), u("9/16-12 UNC", 0.5625, 12.), u("5/8-11 UNC", 0.625, 11.), u("3/4-10 UNC", 0.75, 10.), u("7/8-9 UNC", 0.875, 9.), u("1-8 UNC", 1., 8.),
    u("No. 4-48 UNF", 0.112, 48.), u("No. 5-44 UNF", 0.125, 44.), u("No. 6-40 UNF", 0.138, 40.), u("No. 8-36 UNF", 0.164, 36.), u("No. 10-32 UNF", 0.19, 32.), u("No. 12-28 UNF", 0.216, 28.), u("1/4-28 UNF", 0.25, 28.), u("5/16-24 UNF", 0.3125, 24.), u("3/8-24 UNF", 0.375, 24.), u("7/16-20 UNF", 0.4375, 20.), u("1/2-20 UNF", 0.5, 20.), u("9/16-18 UNF", 0.5625, 18.), u("5/8-18 UNF", 0.625, 18.), u("3/4-16 UNF", 0.75, 16.), u("7/8-14 UNF", 0.875, 14.), u("1-12 UNF", 1., 12.),
];

/// One thread of the lists, with its sizes in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thread {
    pub name: &'static str,
    pub d: f64,
    pub p: f64,
    /// UNC and UNF. Their profile is the metric one, but their tolerances and their stress area are not.
    pub inch: bool,
    /// Finer than the usual pitch of its diameter.
    pub fine: bool,
}

/// The thread at this place of the choice. None for "Other", which stands between the first 13 and the later ones.
pub fn listed(at: usize) -> Option<Thread> {
    if let Some((name, d, p)) = THREADS.get(at).copied() {
        return Some(Thread { name, d: d * 1e-3, p: p * 1e-3, inch: false, fine: false });
    }
    let at = at.checked_sub(THREADS.len() + 1)?;
    let (name, d, p) = MORE.get(at).copied()?;
    Some(Thread { name, d: d * 1e-3, p: p * 1e-3, inch: at >= METRIC, fine: (5..METRIC).contains(&at) || at >= COARSE })
}

/// The place of the thread that a person wrote, when it is not written as in the list: 1/4-20, #10-32, M8 × 1, M10x1.5.
pub fn called(text: &str) -> Option<usize> {
    let key = |s: &str| {
        let s: String = s.to_lowercase().replace('×', "x").replace("no.", "").chars().filter(|c| !c.is_whitespace() && !matches!(c, '#' | '"')).collect();
        // The series: said for some and left out by many. Two of the list never differ by it alone.
        let series = ["unc", "unf"].into_iter().find(|w| s.ends_with(w));
        (series.map_or(s.as_str(), |w| s[..s.len() - w.len()].trim_end_matches('-')).to_string(), series)
    };
    let (want, series) = key(text);
    (0..=THREADS.len() + MORE.len()).find(|at| {
        listed(*at).is_some_and(|t| {
            let (name, own) = key(t.name);
            let same = name == want || (!t.inch && !t.fine && format!("{name}x{}", number(t.p * 1e3)) == want);
            same && series.is_none_or(|s| own == Some(s))
        })
    })
}

impl Inch {
    /// The ranges of diameter, over and up to, in inches, with proof, yield and tensile strength in ksi.
    pub fn ranges(&self) -> impl Iterator<Item = [f64; 5]> + '_ {
        self.rows.iter().map(|r| [r[0], r[1], r[2], r[3], r[4]])
    }
    pub fn coarse_only(&self) -> bool {
        self.coarse
    }
}

impl Thread {
    /// What is taken off the diameter for the stress area, in pitches. Metric, ISO 898-1: 0.9382. Inch, ASME B1.1: 0.9743, which is
    /// 9·√3/16.
    pub fn off(&self) -> f64 {
        if self.inch { 0.9743 } else { 0.9382 }
    }
    /// The tensile stress area.
    pub fn area(&self) -> f64 {
        PI / 4. * (self.d - self.off() * self.p).powi(2)
    }
    pub(super) fn how(&self) -> &'static str {
        if self.inch { "A = π / 4·(d − 0.9743·p)², per ASME B1.1" } else { "A = π / 4·(d − 0.9382·p)², per ISO 898-1" }
    }
    /// The sizes at which the least thread is left to shear, in the order of `limits_of_size`.
    pub(super) fn limits(&self) -> [f64; 4] {
        if self.inch { limits_of_inch(self.d, self.p, false) } else { limits_of_size(self.d, self.p) }
    }
}

/// The inch thread of the list that a typed diameter and pitch, in m, are. Its limits are not those of a metric thread.
pub(super) fn inch_like(d: f64, p: f64) -> Option<&'static str> {
    MORE[METRIC..].iter().find(|t| (t.1 * 1e-3 / d - 1.).abs() < 2e-3 && (t.2 * 1e-3 / p - 1.).abs() < 5e-3).map(|t| t.0)
}

/// As `limits_of_size`, for an inch thread: a screw of class 2A in a hole of class 2B, or of the wide classes 1A and 1B. In m.
///
/// The formulas are those of ASME B1.1, in inches, as remembered: the standard was not opened. With the engaged length of one diameter
/// that it takes for UNC and UNF, Td2 = 0.0015·∛d + 0.0015·√d + 0.015·∛P² is the tolerance on the pitch diameter of class 2A. The
/// allowance is 0.3·Td2, the major diameter has 0.060·∛P², and the pitch diameter of the hole 1.3·Td2. The classes 1A and 1B have 1.5·Td2,
/// 0.090·∛P² and 1.95·Td2. The minor diameter of the hole has 0.25·P − 0.4·P², and under 1/4 in 0.05·∛P² + 0.03·P/d − 0.002 when that is
/// more. Held against table C2 of Sandia SAND2008-0371, which has 5/8-11 of the wide classes: tests/inch_threads.rs.
pub fn limits_of_inch(d: f64, p: f64, wide: bool) -> [f64; 4] {
    let (di, pi) = (d / INCH, p / INCH);
    let third = pi.powf(2. / 3.);
    let td2 = 0.0015 * di.cbrt() + 0.0015 * di.sqrt() + 0.015 * third;
    let (screw, hole, major) = if wide { (1.5, 1.95, 0.09) } else { (1., 1.3, 0.06) };
    let plain = 0.25 * pi - 0.4 * pi * pi;
    let minor = if di < 0.25 - 1e-9 { (0.05 * third + 0.03 * pi / di - 0.002).clamp(plain, 0.394 * pi) } else { plain };
    let h = 3f64.sqrt() / 2. * pi;
    let (d2, d1, es) = (di - 0.75 * h, di - 1.25 * h, 0.3 * td2);
    [di - es - major * third, d2 - es - screw * td2, d1 + minor, d2 + hole * td2].map(|v| v * INCH)
}

/// A grade of inch bolts. Each row is a range of diameters, over the first and up to the second, in inches (the first row has its first
/// too): proof, yield and tensile strength in ksi, and the lowest and the highest hardness of the core, in Vickers.
pub struct Inch {
    pub name: &'static str,
    /// Made with coarse threads only.
    coarse: bool,
    rows: &'static [[f64; 7]],
}

/// SAE J429, table 1, and the ASTM standards that are named. **None of them was opened.** The strengths are those that the tables of
/// machine design books print (Shigley, tables 8-9 and 8-10), as remembered. Grade 5 up to 1 in, 85 and 92 ksi with 120 ksi, was read in the slides
/// MER419 of Union College. The hardness is in HRC there (grade 2 in HRB) and was turned into Vickers by ASTM E140.
pub const GRADES: [Inch; 9] = [
    Inch { name: "SAE J429 grade 2", coarse: false, rows: &[[0.25, 0.75, 55., 57., 74., 150., 240.], [0.75, 1.5, 33., 36., 60., 125., 240.]] },
    Inch { name: "SAE J429 grade 5", coarse: false, rows: &[[0.25, 1., 85., 92., 120., 266., 336.], [1., 1.5, 74., 81., 105., 235., 302.]] },
    Inch { name: "SAE J429 grade 8", coarse: false, rows: &[[0.25, 1.5, 120., 130., 150., 327., 382.]] },
    Inch { name: "ASTM A574 socket head", coarse: false, rows: &[[0.06, 0.5, 140., 162., 180., 382., 446.], [0.5, 1.5, 135., 153., 170., 363., 446.]] },
    Inch { name: "ASTM A449", coarse: false, rows: &[[0.25, 1., 85., 92., 120., 266., 336.], [1., 1.5, 74., 81., 105., 235., 302.]] },
    Inch { name: "ASTM A354 grade BC", coarse: false, rows: &[[0.25, 1.5, 105., 109., 125., 272., 354.]] },
    Inch { name: "ASTM A354 grade BD", coarse: false, rows: &[[0.25, 1.5, 120., 130., 150., 327., 382.]] },
    Inch { name: "ASTM F3125 grade A325", coarse: true, rows: &[[0.5, 1., 85., 92., 120., 266., 336.]] },
    Inch { name: "ASTM F3125 grade A490", coarse: true, rows: &[[0.5, 1.5, 120., 130., 150., 327., 372.]] },
];

/// The strengths of a class or a grade at one size, in Pa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strength {
    pub name: &'static str,
    pub proof: f64,
    pub yields: f64,
    pub tensile: f64,
    /// How much stronger the strongest bolt may be. None where nobody read it.
    pub stronger: Option<f64>,
    /// An SAE or ASTM grade, and no property class.
    pub inch: bool,
}

impl Strength {
    /// The values of a grade, so that a person can hold them against the certificate. Those of a property class are in its standard.
    pub(super) fn told(&self) -> Option<String> {
        self.inch.then(|| format!("{}: proof strength {} ksi, yield strength {} ksi, tensile strength {} ksi at this size, from the usual tables. Compare them with the certificate of the bolts.", self.name, number(self.proof / KSI), number(self.yields / KSI), number(self.tensile / KSI)))
    }
}

/// The strengths of the class or the grade that was picked. None for "Other". A class of metric bolts on an inch thread is refused, and so is a
/// grade on a metric one, and a size that the grade does not have.
pub(super) fn strength(i: &In, d: f64) -> Result<Option<Strength>, String> {
    let (at, thread) = (i.pick("class"), listed(i.pick("thread")));
    if at == CLASSES.len() { return Ok(None) }
    if let Some((name, proof, yields)) = CLASSES.get(at).copied() {
        if let Some(t) = thread.filter(|t| t.inch) {
            return Err(format!("{} is an inch thread, and class {name} is a class of metric bolts. Select an SAE or ASTM grade, or \"{OWN}\" and enter the strength.", t.name));
        }
        // ISO 898-1, table 3: above 16 mm class 8.8 is proved at 600 MPa and yields at 660.
        let (proof, yields) = if name == "8.8" && d > 0.016 { (600., 660.) } else { (proof, yields) };
        if name.starts_with('A') && d >= 0.02 { return Err(format!("The 0.2 % proof strength of {name} is available only for threads under M20. Select \"{OWN}\" and enter the value from the manufacturer.")) }
        let Some((tensile, stronger)) = breaks_at(name, d) else { return Err(format!("The tensile strength of class {name} is not known here. Select \"{OWN}\" and enter it.")) };
        return Ok(Some(Strength { name, proof: proof * 1e6, yields: yields * 1e6, tensile, stronger, inch: false }));
    }
    let Some(g) = GRADES.get(at - CLASSES.len() - 1) else { return Err("Select a property class or a grade.".into()) };
    if let Some(t) = thread.filter(|t| !t.inch) {
        return Err(format!("{} is a metric thread, and {} is a grade of inch bolts. Select a property class, or \"{OWN}\" and enter the strength.", t.name, g.name));
    }
    if let Some(t) = thread.filter(|t| t.fine && g.coarse) {
        return Err(format!("{} is made with coarse threads only, and {} is a fine one. Select the UNC thread, or another grade.", g.name, t.name));
    }
    let di = d / INCH;
    let row = g.rows.iter().find(|r| di <= r[1] * (1. + 1e-9)).filter(|_| di >= g.rows[0][0] * (1. - 1e-9));
    let Some([_, _, proof, yields, tensile, soft, hard]) = row.copied() else {
        return Err(format!("{} is listed here for diameters from {} to {} in. This thread has {} in. Select \"{OWN}\" and enter the strength from the manufacturer.", g.name, number(g.rows[0][0]), number(g.rows[g.rows.len() - 1][1]), number(di)));
    };
    Ok(Some(Strength { name: g.name, proof: proof * KSI, yields: yields * KSI, tensile: tensile * KSI, stronger: Some(hard / soft), inch: true }))
}
