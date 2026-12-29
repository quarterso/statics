//! Row 52: tolerance grade against cost. Each size of a one-line stack has the tolerances it can be made to, each with its
//! price. Every combination is tried and the cheapest one that holds the gap is named, with the price of tighter gaps.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{q, segs, Job};
use crate::shop::{fail, pass};

pub const HEADER: &str = "statics tolcost 1";
pub const END: &str = "end of the stack";
const MOST: usize = 2_000_000;

struct Size {
    name: String,
    sign: f64,
    nominal: f64,
    /// Label, half width mm, cost.
    ways: Vec<(String, f64, f64)>,
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "tolerance cost")?);
    let method = b.need("method", "Write method = worst case, or method = rss.")?;
    let rss = match method.1.as_str() {
        "worst case" => false,
        "rss" => true,
        other => return Err(format!("line {}: method \"{other}\" is not known. It is worst case or rss.", method.0)),
    };
    let gap = |b: &mut Book, key: &str| -> Result<Option<f64>, String> { b.once(key)?.map(|g| field::qty(key, &g, Kind::LENGTH).map(|v| v * 1000.)).transpose() };
    let least = gap(&mut b, "least gap")?;
    let most = gap(&mut b, "most gap")?;
    let mut sizes: Vec<Size> = vec![];
    for g in b.many("size") {
        let s = segs(&g.1);
        if s.len() < 4 {
            return Err(format!("line {}: a size is NAME; + or -; NOMINAL; then one or more of \"TOLERANCE at COST\".", g.0));
        }
        let sign = match s[1] {
            "+" => 1.,
            "-" => -1.,
            o => return Err(format!("line {}: \"{o}\" is neither + nor -.", g.0)),
        };
        let nominal = q("nominal", g.0, s[2], Kind::LENGTH)? * 1000.;
        let mut ways = vec![];
        for w in &s[3..] {
            let (tol, cost) = w.split_once(" at ").ok_or_else(|| format!("line {}: \"{w}\" has to be TOLERANCE at COST, as in 0.1 mm at 2.50.", g.0))?;
            let (label, tol) = match tol.trim().split_once(' ').filter(|(a, _)| a.starts_with("IT")) {
                Some((grade, rest)) => (format!("{grade} "), rest),
                None => (String::new(), tol),
            };
            let t = q("tolerance", g.0, tol, Kind::LENGTH)? * 1000.;
            let cost = field::bare("cost", g.0, cost)?;
            if t <= 0. || cost < 0. {
                return Err(format!("line {}: a tolerance is above 0 and a cost is not below 0.", g.0));
            }
            ways.push((format!("{label}+/- {} mm", number(t)), t, cost));
        }
        sizes.push(Size { name: s[0].into(), sign, nominal, ways });
    }
    b.finish("method, least gap, most gap, size")?;
    if sizes.is_empty() {
        return Err("there is no size.".into());
    }
    if least.is_none() && most.is_none() {
        return Err("write least gap, most gap or both: without one there is nothing to be cheapest against.".into());
    }
    let count = sizes.iter().try_fold(1usize, |a, s| a.checked_mul(s.ways.len()).filter(|n| *n <= MOST)).ok_or_else(|| format!("there are more than {MOST} combinations. Give fewer choices."))?;
    let nominal: f64 = sizes.iter().map(|s| s.sign * s.nominal).sum();
    let total = |t: &[usize]| -> (f64, f64) {
        let parts = sizes.iter().zip(t).map(|(s, &i)| (s.ways[i].1, s.ways[i].2));
        let cost = parts.clone().map(|p| p.1).sum();
        let tol = if rss { parts.map(|p| p.0 * p.0).sum::<f64>().sqrt() } else { parts.map(|p| p.0).sum() };
        (tol, cost)
    };
    let holds = |tol: f64| least.is_none_or(|l| nominal - tol >= l - 1e-9) && most.is_none_or(|m| nominal + tol <= m + 1e-9);
    let mut pick = vec![0usize; sizes.len()];
    let mut best: Option<(f64, f64, Vec<usize>)> = None;
    let mut tightest: Option<(f64, f64)> = None;
    // Every (spread, cost), to draw the price of a tighter gap.
    let mut all: Vec<(f64, f64)> = Vec::with_capacity(count);
    for _ in 0..count {
        let (tol, cost) = total(&pick);
        all.push((tol, cost));
        if tightest.is_none_or(|t| tol < t.0) {
            tightest = Some((tol, cost));
        }
        // The cheapest; among equal prices the one with the smaller spread.
        if holds(tol) && best.as_ref().is_none_or(|b| cost < b.0 - 1e-9 || (cost < b.0 + 1e-9 && tol < b.1)) {
            best = Some((cost, tol, pick.clone()));
        }
        for i in 0..pick.len() {
            pick[i] += 1;
            if pick[i] < sizes[i].ways.len() {
                break;
            }
            pick[i] = 0;
        }
    }
    let mut j = Job::new("Tolerance against cost");
    j.value("nominal gap", nominal, "mm");
    j.value("combinations tried", count as f64, "");
    match &best {
        None => {
            let (t, _) = tightest.unwrap_or_default();
            j.checks.push(fail("a combination holds the gap", format!("none does: even the tightest gives {} to {} mm. Change a nominal size or add a finer tolerance", number(nominal - t), number(nominal + t))));
        }
        Some((cost, tol, pick)) => {
            j.value("cheapest cost", *cost, "");
            j.value("gap, least", nominal - tol, "mm");
            j.value("gap, most", nominal + tol, "mm");
            for (s, &i) in sizes.iter().zip(pick) {
                j.lines.push(format!("[take] {}: {} at {}", s.name, s.ways[i].0, number(s.ways[i].2)));
            }
            j.checks.push(pass("a combination holds the gap", format!("{} to {} mm at a cost of {}", number(nominal - tol), number(nominal + tol), number(*cost))));
        }
    }
    // Cost against spread: each step is a price at which a tighter spread is first bought.
    all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    let mut reached = f64::INFINITY;
    let mut steps = 0;
    for (tol, cost) in all {
        if tol < reached - 1e-9 {
            reached = tol;
            steps += 1;
            if steps <= 25 {
                j.lines.push(format!("[trade] for {} the gap can be held to +/- {} mm", number(cost), number(tol)));
            }
        }
    }
    if steps > 25 {
        j.lines.push(format!("[trade] {} further steps are not listed", steps - 25));
    }
    j.notes.push(if rss { "RSS takes each size as centred and its tolerance as the same number of standard deviations, and the sizes as independent. It is not a worst case." } else { "Worst case: every size at its limit at once." }.into());
    j.notes.push("Costs and tolerances are what you typed. One line only; angles are not taken in.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::job::one_file("tolcost", argv, run)
}
