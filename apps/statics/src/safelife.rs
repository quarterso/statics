//! Row 193: safe life with a scatter factor, for parts that cannot be inspected: `statics safelife FILE.safelife [--json]`.
//!
//! ```text
//! Statics safelife 1
//! title = invented gear fitting
//! unit = landings                  the word for one unit of life: flights, landings, cycles or hours
//! test = 180000 failed             each full-scale or coupon test life; or runout (stopped unbroken, counted at that life)
//! test = 240000 runout
//! analysis life = 200000           instead of tests: one calculated mean life
//! scatter factor = 5               yours, for this number of tests and material
//! required life = 30000
//! used = 8000                      optional: what the part in service has seen
//! end of the safelife
//! ```
//! Mean life = the geometric mean of the tests (the mean of a log-normal scatter). Safe life = mean / scatter factor.

use quarter_units::number;
use serde_json::json;

use crate::field::{bare, items, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::Check;

const USAGE: &str = "usage: statics safelife FILE.safelife [--json]\n";

fn life(name: &str, line: usize, s: &str) -> Result<f64, String> {
    let v = bare(name, line, s)?;
    if v <= 0. {
        return Err(format!("line {line}: the {name} has to be more than 0."));
    }
    Ok(v)
}

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics safelife 1", "end of the safelife", "safe life")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("unit", "Say flights, landings, cycles or hours.")?;
    let unit = g.1.clone();
    if !["flights", "landings", "cycles", "hours"].contains(&unit.as_str()) {
        return Err(format!("line {}: the unit is flights, landings, cycles or hours.", g.0));
    }
    let mut tests = vec![];
    for g in b.many("test") {
        let w: Vec<&str> = g.1.split_whitespace().collect();
        let [v, how @ ("failed" | "runout")] = w.as_slice() else { return Err(format!("line {}: a test is a life and failed or runout.", g.0)) };
        tests.push((life("test life", g.0, v)?, *how == "runout"));
    }
    let analysis = b.once("analysis life")?.map(|g| life("analysis life", g.0, &g.1)).transpose()?;
    let sf = factor("scatter factor", &b.need("scatter factor", "No factor is taken for you.")?)?;
    let g = b.need("required life", "Write the life the part has to reach.")?;
    let required = life("required life", g.0, &g.1)?;
    let used = b.once("used")?.map(|g| bare("used", g.0, &g.1)).transpose()?;
    b.finish("title, unit, test, analysis life, scatter factor, required life, used")?;
    let mean = match (tests.is_empty(), analysis) {
        (false, None) => (tests.iter().map(|t| t.0.ln()).sum::<f64>() / tests.len() as f64).exp(),
        (true, Some(a)) => a,
        _ => return Err("give the tests or one analysis life, not both and not neither.".into()),
    };
    let safe = mean / sf;
    let mut o = Out { title: format!("Safe life {title}"), ..Out::default() };
    let from = if tests.is_empty() { "one analysis life".to_string() } else { format!("{} test(s), {} of them runouts", tests.len(), tests.iter().filter(|t| t.1).count()) };
    o.lines.push(format!("Mean life {} {unit} from {from}; safe life {} / {} = {} {unit}", number(mean), number(mean), number(sf), number(safe)));
    o.checks.push(Check::at_least("safe life against the required life", safe, required, &unit, format!("{} against at least {} {unit}", number(safe), number(required))));
    if let Some(u) = used {
        if u < 0. {
            return Err("used is 0 or more.".into());
        }
        o.checks.push(Check::at_most("life used against the safe life", u, safe, &unit, format!("{} used, {} {unit} left before the part is retired", number(u), number((safe - u).max(0.)))));
        o.put("remaining", json!((safe - u).max(0.)));
    }
    o.put("mean_life", json!(mean));
    o.put("safe_life", json!(safe));
    o.notes.push("The tests or the analysis have to stand for the loads of service. The scatter factor is yours; runouts counted at their life make the mean low, not high.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
