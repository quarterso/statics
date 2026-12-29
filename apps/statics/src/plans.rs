//! Rows 120, 126 and 132: three plans that are worked out and held together before anybody follows them.
//!
//! `statics proposal FILE.proposal`: can we make what a customer asks for, at what cost, and by when.
//! `statics test-procedure FILE.procedure [--to OUT.html]`: a test written down so that it can be run and judged.
//! `statics service-plan FILE.service [--to OUT.html]`: maintenance and safety steps, and the schedule of the visits.

use std::path::Path;

use quarter_units::{number, units, Kind};

use crate::field::{self, bare, Book, Got};
use crate::job::{read_text, Job};
use crate::papers::{clean, page, table};
use crate::roundout::{named, need};
use crate::shared::date;
use crate::shop::{fail, pass, write_new};
use crate::verdict::{bad, parse_args, percent, Check};

/// "4 to 6 weeks", "300 h" and "12.5 to 14": the low and the high number, and the word behind them.
fn range(what: &str, line: usize, s: &str) -> Result<(f64, f64, String), String> {
    let no = || format!("line {line}: {what} \"{s}\" is a number, or LOW to HIGH, with its unit at the end.");
    let split = |s: &str| -> Result<(f64, String), String> {
        let s = s.trim();
        let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(s.len());
        Ok((bare(what, line, &s[..end])?, s[end..].trim().to_string()))
    };
    let (low, high) = match s.split_once(" to ") { Some((a, b)) => (split(a)?, split(b)?), None => { let v = split(s)?; (v.clone(), v) } };
    if !low.1.is_empty() && low.1 != high.1 {
        return Err(no());
    }
    if low.0 > high.0 || low.0 < 0. {
        return Err(format!("line {line}: {what} goes from the smaller number, 0 or more, to the larger one."));
    }
    Ok((low.0, high.0, high.1))
}

/// The worst holds: PASS. Not even the best holds: FAIL. Between them nobody can say yet.
fn between(name: &str, best: f64, worst: f64, limit: f64, unit: &str, upper: bool) -> Check {
    let word = if upper { "at most" } else { "at least" };
    let told = if best == worst { format!("{} {unit}, {word} {} {unit}", number(best), number(limit)) } else { format!("{} to {} {unit}, {word} {} {unit}", number(best), number(worst), number(limit)) };
    let made = |v: f64| if upper { Check::at_most(name, v, limit, unit, told.clone()) } else { Check::at_least(name, v, limit, unit, told.clone()) };
    let holds = |v: f64| if upper { v <= limit } else { v >= limit };
    if holds(worst) { made(worst) } else if holds(best) { Check::not_checked(name, format!("{told}: it holds only when it goes well. Narrow the estimate, or agree another number.")) } else { made(best) }
}

pub fn proposal(text: &str) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, "statics proposal 1", "end of the proposal", "proposal")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Judgement of a proposal {title}"));
    let asks = b.many("ask");
    for g in &asks {
        let (name, v) = named(g, &["at most", "at least", "ours", "within", "from"])?;
        let (limit, upper) = match (v.get("at most"), v.get("at least")) { (Some(l), None) => (l, true), (None, Some(l)) => (l, false), _ => return Err(format!("line {}: an ask says at most or at least.", g.0)) };
        let one = |g: &Got| -> Result<(f64, Kind, String), String> {
            let (n, u) = g.1.split_once(' ').unwrap_or((g.1.as_str(), ""));
            let (f, k) = units(u).ok_or_else(|| format!("line {}: the unit \"{u}\" is not known here.", g.0))?;
            // A place on the scale of C or F is no multiple of one in K.
            if k == Kind::HEAT && u.trim() != "K" {
                return Err(format!("line {}: {name}: write a temperature in K here.", g.0));
            }
            Ok((bare(&name, g.0, n)? * f, k, u.trim().to_string()))
        };
        let (l, kind, unit) = one(limit)?;
        let scale = units(&unit).map_or(1., |u| u.0);
        let (Some(o), Some(w)) = (v.get("ours"), v.get("within")) else {
            j.checks.push(Check::not_checked(name, "enter ours, what we expect to reach, and within, how sure that is in percent."));
            continue;
        };
        let (o, k, _) = one(o)?;
        if k != kind {
            return Err(format!("line {}: ours is not of the kind that is asked for.", g.0));
        }
        let by = percent("within", w.0, &w.1)? / 100. * o.abs();
        if by < 0. {
            return Err(format!("line {}: within is 0 % or more: under 0 the worst would be better than the best.", w.0));
        }
        let (best, worst) = if upper { (o - by, o + by) } else { (o + by, o - by) };
        let mut c = between(&name, best / scale, worst / scale, l / scale, &unit, upper);
        match v.get("from") {
            Some(f) if !f.1.is_empty() => c.detail += &format!(", from {}", f.1),
            _ => c = Check::not_checked(name, format!("{}. Name where our number is from.", c.detail)),
        }
        j.checks.push(c);
    }
    if asks.is_empty() {
        return Err("there is no ask: ask = mass: at most 1.2 kg, ours 1.1 kg, within 5 %, from CALC-3.".into());
    }
    // Money: once for the order, and for each piece.
    let g = b.need("quantity", "How many pieces the customer orders.")?;
    let quantity = crate::hold::whole("quantity", &g, 1, 1_000_000_000)? as f64;
    let g = b.need("currency", "As in EUR.")?;
    let money = g.1.clone();
    let mut sums = [[0.0f64; 2]; 2];
    let mut count = 0;
    for (k, key) in ["cost once", "cost each"].iter().enumerate() {
        for g in b.many(key) {
            let (name, rest) = g.1.split_once(':').ok_or_else(|| format!("line {}: {key} = NAME: 400 to 600.", g.0))?;
            let (lo, hi, unit) = range(name.trim(), g.0, rest)?;
            if !unit.is_empty() && unit != money {
                return Err(format!("line {}: the costs are in {money}, and this one is in {unit}.", g.0));
            }
            sums[k][0] += lo;
            sums[k][1] += hi;
            count += 1;
        }
    }
    let over = b.once("overhead")?.map(|g| percent("overhead", g.0, &g.1)).transpose()?;
    if over.is_some_and(|o| o < 0.) {
        return Err("the overhead is 0 % or more.".into());
    }
    let price = b.once("price each")?.map(|g| range("price each", g.0, &g.1)).transpose()?;
    let want = b.once("profit wanted")?.map(|g| percent("profit wanted", g.0, &g.1)).transpose()?;
    if count == 0 {
        j.checks.push(Check::not_checked("cost", "no cost was typed: cost once = tooling: 4000 to 6000, cost each = machining: 12.5 to 14."));
    } else {
        let up = 1. + over.unwrap_or(0.) / 100.;
        let cost = [0, 1].map(|i| (sums[0][i] + sums[1][i] * quantity) * up);
        j.value("cost of the order, low", cost[0], &money);
        j.value("cost of the order, high", cost[1], &money);
        j.value("cost of a piece, high", cost[1] / quantity, &money);
        if over.is_none() {
            j.checks.push(Check::not_checked("overhead", "no overhead was typed. Write 0 % if the costs hold it already."));
        }
        match (price, want) {
            (Some((p, q, u)), Some(w)) if p == q && p > 0. && (u.is_empty() || u == money) => {
                let income = p * quantity;
                let profit = cost.map(|c| (income - c) / income * 100.);
                j.value("profit, worst", profit[1], "%");
                j.checks.push(between("profit", profit[0], profit[1], w, "%", false));
                // The order at which the money spent once is back.
                for (i, word) in ["low", "high"].iter().enumerate() {
                    let left = p - sums[1][i] * up;
                    if left > 0. { j.value(format!("pieces to earn back what is spent once, {word} cost"), (sums[0][i] * up / left).ceil(), "") } else { j.lines.push(format!("at the {word} cost a piece costs more than its price: no quantity earns it back")) }
                }
            }
            (Some(_), Some(_)) => return Err(format!("the price each is one number in {money}.")),
            _ => j.checks.push(Check::not_checked("profit", "enter price each, what the customer offers, and profit wanted in percent of the price.")),
        }
    }
    // Time: each step after those that it waits for.
    let steps = b.many("step");
    let mut done: Vec<(String, [f64; 2], Vec<String>)> = vec![];
    let mut unit = String::new();
    for g in &steps {
        let (name, rest) = g.1.split_once(':').ok_or_else(|| format!("line {}: step = NAME: 4 to 6 weeks, after OTHER.", g.0))?;
        let name = name.trim().to_string();
        let (time, after) = rest.split_once(", after ").map_or((rest, vec![]), |(t, a)| (t, a.split(" and ").map(|s| s.trim().to_string()).collect()));
        let (lo, hi, u) = range(&name, g.0, time)?;
        if !["days", "weeks", "months"].contains(&u.as_str()) || (!unit.is_empty() && unit != u) {
            return Err(format!("line {}: every step is in days, or in weeks, or in months.", g.0));
        }
        unit = u;
        if done.iter().any(|d| d.0 == name) {
            return Err(format!("line {}: the step \"{name}\" is there twice.", g.0));
        }
        let mut start = [0.0f64; 2];
        let mut way: Vec<String> = vec![];
        for a in &after {
            let d = done.iter().find(|d| d.0 == *a).ok_or_else(|| format!("line {}: \"{a}\" is no step before this one.", g.0))?;
            start[0] = start[0].max(d.1[0]);
            if d.1[1] > start[1] || way.is_empty() {
                start[1] = start[1].max(d.1[1]);
                way = d.2.clone();
            }
        }
        way.push(name.clone());
        done.push((name, [start[0] + lo, start[1] + hi], way));
    }
    let needed = b.once("needed in")?.map(|g| range("needed in", g.0, &g.1)).transpose()?;
    if let Some(last) = done.iter().max_by(|a, b| a.1[1].total_cmp(&b.1[1])) {
        let soon = done.iter().map(|d| d.1[0]).fold(0.0f64, f64::max);
        j.value("ready at the latest", last.1[1], &unit);
        j.lines.push(format!("the steps that set the date: {}", last.2.join(", ")));
        j.checks.push(match needed {
            Some((n, m, u)) if n == m && u == unit => between("delivery", soon, last.1[1], n, &unit, true),
            Some(_) => return Err(format!("needed in is one number in {unit}, as the steps are.")),
            None => Check::not_checked("delivery", "enter needed in, the time that the customer gives."),
        });
    } else {
        j.checks.push(Check::not_checked("delivery", "no step was typed: step = tooling: 4 to 6 weeks."));
    }
    match (b.once("hours")?, b.once("hours free")?) {
        (Some(h), Some(f)) => {
            let ((lo, hi, a), (free, other, c)) = (range("hours", h.0, &h.1)?, range("hours free", f.0, &f.1)?);
            if [&a, &c].iter().any(|u| !u.is_empty() && *u != "h") {
                return Err(format!("line {}: hours and hours free are both in h.", f.0));
            }
            if free != other {
                return Err(format!("line {}: hours free is one number.", f.0));
            }
            j.checks.push(between("people", lo, hi, free, "h", true));
        }
        _ => j.checks.push(Check::not_checked("people", "enter hours, the work that the order takes, and hours free, what is free in that time.")),
    }
    b.finish("title, ask, quantity, currency, cost once, cost each, overhead, price each, profit wanted, step, needed in, hours, hours free")?;
    let code = j.code();
    j.lines.insert(0, match code {
        0 => "Answer: it can be done. Everything holds even at the worst of the estimates.".into(),
        3 => format!("Answer: not as it is asked. Even at best this does not hold: {}.", j.checks.iter().filter(|c| c.say == crate::margins::Say::Fail).map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")),
        _ => format!("Answer: not certain yet. Open: {}.", j.checks.iter().filter(|c| c.say == crate::margins::Say::NotChecked).map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")),
    });
    j.notes.push("The estimates are those that you type: this holds them together and against what is asked. Law, patents, payment and the customer's own changes are not looked at.".into());
    let body = table(&["Question", "Result", "Why"], &j.checks.iter().map(|c| vec![c.name.clone(), crate::verdict::word(c.say).into(), c.detail.clone()]).collect::<Vec<_>>());
    let html = format!("<p><strong>{}</strong></p>\n{body}", clean(&j.lines[0]));
    Ok((j, html))
}

/// "0 mm to 10 mm" in SI, with its kind.
fn span(what: &str, g: &Got) -> Result<(f64, f64, Kind), String> {
    let (a, b) = g.1.split_once(" to ").ok_or_else(|| format!("line {}: the {what} is 0 mm to 10 mm.", g.0))?;
    let (a, b) = (quantity(what, &(g.0, a.into()))?, quantity(what, &(g.0, b.into()))?);
    if a.1 != b.1 || a.0 >= b.0 {
        return Err(format!("line {}: the {what} goes from a smaller to a larger value of one kind.", g.0));
    }
    Ok((a.0, b.0, a.1))
}

/// A number with any unit that is known, in SI, with its kind.
fn quantity(what: &str, g: &Got) -> Result<(f64, Kind), String> {
    let t = g.1.trim();
    let (n, u) = t.split_once(' ').unwrap_or((t, ""));
    let (f, k) = units(u).ok_or_else(|| format!("line {}: {what}: the unit \"{u}\" is not known here.", g.0))?;
    if k == Kind::HEAT && u.trim() != "K" {
        return Err(format!("line {}: {what}: write a temperature in K here.", g.0));
    }
    Ok((bare(what, g.0, n)? * f, k))
}

pub fn procedure(text: &str) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, "statics test procedure 1", "end of the procedure", "test procedure")?);
    let title = b.need("title", "What is tested.")?.1;
    let object = b.need("object", "The part, its number and its revision.")?.1;
    let day = b.need("test date", "The day of the test, as in 2027-02-01.")?;
    let at = date("test date", &day.1).map_err(|e| format!("line {}: {e}", day.0))?;
    let ratio = b.once("accuracy ratio")?.map(|g| crate::hold::ratio_pos("accuracy ratio", &g)).transpose()?;
    let pairs = |b: &mut Book, key: &str| -> Result<Vec<(usize, String, String)>, String> {
        let mut out: Vec<(usize, String, String)> = vec![];
        for g in b.many(key) {
            let (n, t) = g.1.split_once(':').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).filter(|x| !x.0.is_empty() && !x.1.is_empty()).ok_or_else(|| format!("line {}: {key} = NAME: text.", g.0))?;
            if out.iter().any(|o| o.1 == n) {
                return Err(format!("line {}: the {key} \"{n}\" is there twice.", g.0));
            }
            out.push((g.0, n, t));
        }
        Ok(out)
    };
    let requirements = pairs(&mut b, "requirement")?;
    let mut j = Job::new(format!("Test procedure {title}"));
    if requirements.is_empty() {
        return Err("a test answers a requirement: requirement = R1: the arm holds 500 N.".into());
    }
    struct Tool {
        name: String,
        low: f64,
        high: f64,
        kind: Kind,
        unsure: f64,
        until: i64,
        told: String,
    }
    let mut tools: Vec<Tool> = vec![];
    for g in b.many("instrument") {
        let (name, v) = named(&g, &["range", "uncertainty", "calibrated until"])?;
        if tools.iter().any(|t| t.name == name) {
            return Err(format!("line {}: the instrument \"{name}\" is there twice.", g.0));
        }
        let (low, high, kind) = span("range", need(&v, "range", &g)?)?;
        let u = need(&v, "uncertainty", &g)?;
        let (unsure, k) = quantity("uncertainty", u)?;
        if k != kind || unsure <= 0. {
            return Err(format!("line {}: the uncertainty is more than 0 and of the kind of the range.", g.0));
        }
        let until = need(&v, "calibrated until", &g)?;
        let told = format!("{}, uncertainty {}, calibrated until {}", v["range"].1, u.1, until.1);
        tools.push(Tool { low, high, kind, unsure, until: date("calibration", &until.1).map_err(|e| format!("line {}: {e}", g.0))?, told, name });
    }
    struct Measure {
        name: String,
        of: String,
        expected: String,
        limit: String,
        tool: String,
        samples: usize,
    }
    let mut measures: Vec<Measure> = vec![];
    for g in b.many("measure") {
        let (name, v) = named(&g, &["for", "expected", "at most", "at least", "with", "samples", "confidence", "reliability"])?;
        if measures.iter().any(|m| m.name == name) {
            return Err(format!("line {}: the measure \"{name}\" is there twice.", g.0));
        }
        let of = need(&v, "for", &g)?.1.clone();
        if !requirements.iter().any(|r| r.1 == of) {
            return Err(format!("line {}: \"{of}\" is no requirement.", g.0));
        }
        let e = need(&v, "expected", &g)?;
        let (expected, kind) = quantity("expected", e)?;
        let (l, upper) = match (v.get("at most"), v.get("at least")) { (Some(l), None) => (l, true), (None, Some(l)) => (l, false), _ => return Err(format!("line {}: a measure is judged by at most or at least.", g.0)) };
        let (limit, k) = quantity("limit", l)?;
        if k != kind {
            return Err(format!("line {}: the limit is not of the kind of the expected value.", g.0));
        }
        let gap = if upper { limit - expected } else { expected - limit };
        j.checks.push(if gap > 0. { pass(format!("{name}, expected to pass"), format!("expected {}, limit {}", e.1, l.1)) } else { fail(format!("{name}, expected to pass"), format!("the expected value {} does not hold the limit {}: change the part before it is tested", e.1, l.1)) });
        let with = need(&v, "with", &g)?;
        let label = format!("{name}, instrument");
        match tools.iter().find(|t| t.name == with.1) {
            None => return Err(format!("line {}: \"{}\" is no instrument.", g.0, with.1)),
            Some(t) if t.kind != kind => return Err(format!("line {}: {} does not measure this kind of value.", g.0, t.name)),
            Some(t) if expected < t.low || expected > t.high || limit < t.low || limit > t.high => j.checks.push(fail(label, format!("{} does not reach both the expected value and the limit: {}", t.name, t.told))),
            Some(t) if t.until < at => j.checks.push(fail(label, format!("{} is out of calibration on {}: {}", t.name, day.1, t.told))),
            Some(t) => j.checks.push(match ratio {
                None => Check::not_checked(label, "enter accuracy ratio: how many times the room to the limit has to be larger than the uncertainty (4 is common)."),
                Some(r) => Check::at_least(label, gap.abs() / t.unsure, r, "times", format!("the room to the limit is {} times the uncertainty of {}, at least {}", number(gap.abs() / t.unsure), t.name, number(r))),
            }),
        }
        let s = need(&v, "samples", &g)?;
        let samples = crate::hold::whole("samples", s, 1, 1_000_000)?;
        match (v.get("confidence"), v.get("reliability")) {
            (Some(c), Some(r)) => {
                let (c, r) = (percent("confidence", c.0, &c.1)? / 100., percent("reliability", r.0, &r.1)? / 100.);
                if !(c > 0. && c < 1. && r > 0. && r < 1.) {
                    return Err(format!("line {}: confidence and reliability are over 0 % and under 100 %.", g.0));
                }
                // No failure in n samples shows the reliability r with the confidence 1 - r^n.
                let n = ((1. - c).ln() / r.ln() - 1e-9).ceil();
                j.value(format!("{name}, samples needed with no failure"), n, "");
                j.checks.push(Check::at_least(format!("{name}, samples"), samples as f64, n, "", format!("{samples} samples; {} % reliability with {} % confidence needs {n} that all pass", number(r * 100.), number(c * 100.))));
            }
            (None, None) => j.lines.push(format!("{name}: {samples} samples. They show these pieces, and no reliability of all pieces.")),
            _ => return Err(format!("line {}: confidence and reliability belong together.", g.0)),
        }
        measures.push(Measure { name, of, expected: e.1.clone(), limit: format!("{} {}", if upper { "at most" } else { "at least" }, l.1), tool: with.1.clone(), samples });
    }
    for r in &requirements {
        let of: Vec<&str> = measures.iter().filter(|m| m.of == r.1).map(|m| m.name.as_str()).collect();
        let name = format!("{} is tested", r.1);
        j.checks.push(if of.is_empty() { fail(name, "no measure answers it") } else { pass(name, of.join(", ")) });
    }
    // Steps in their order, with what is written down at each.
    let mut steps: Vec<(String, Vec<String>)> = vec![];
    for g in b.many("step") {
        let (what, records) = g.1.split_once("; record ").map_or((g.1.as_str(), vec![]), |(a, r)| (a, r.split(',').map(|s| s.trim().to_string()).collect()));
        if let Some(r) = records.iter().find(|r| !measures.iter().any(|m| m.name == **r)) {
            return Err(format!("line {}: \"{r}\" is no measure.", g.0));
        }
        if what.trim().is_empty() {
            return Err(format!("line {}: the step says nothing.", g.0));
        }
        steps.push((what.trim().into(), records));
    }
    for m in &measures {
        let name = format!("{} is recorded", m.name);
        j.checks.push(match steps.iter().position(|s| s.1.contains(&m.name)) { Some(k) => pass(name, format!("in step {}", k + 1)), None => fail(name, "no step writes it down") });
    }
    let (hazards, stops) = (pairs(&mut b, "hazard")?, b.many("stop"));
    let none = b.once("no hazards")?;
    if let Some(g) = stops.iter().chain(&none).find(|g| g.1.is_empty()) {
        return Err(format!("line {}: this line is blank. Say what stops the test, or who found no hazards.", g.0));
    }
    b.finish("title, object, test date, accuracy ratio, requirement, instrument, measure, step, hazard, no hazards, stop")?;
    j.checks.push(match (&none, hazards.is_empty()) {
        (Some(_), false) => return Err("there are hazards, and no hazards says that there are none.".into()),
        (None, true) => Check::not_checked("hazards", "name each hazard with its guard: hazard = the arm may break: screen, glasses. Or say who looked: no hazards = Ann Poe, 2026-12-20."),
        (Some(w), true) => pass("hazards", format!("none, by {}", w.1)),
        (None, false) => pass("hazards", format!("{} with a guard for each", hazards.len())),
    });
    j.checks.push(if stops.is_empty() { Check::not_checked("when to stop", "say what ends the test early: stop = a crack is seen.") } else { pass("when to stop", stops.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join("; ")) });
    j.notes.push("This holds the procedure together. Whether the test loads the part as it is loaded in use is for the one who writes it to say.".into());
    let list = |v: Vec<String>| format!("<ol>{}</ol>\n", v.iter().map(|s| format!("<li>{}</li>", clean(s))).collect::<String>());
    let mut h = format!("<p>Object: {}. Test date: {}.</p>\n<h2>Requirements</h2>\n{}", clean(&object), clean(&day.1), table(&["", "Requirement"], &requirements.iter().map(|r| vec![r.1.clone(), r.2.clone()]).collect::<Vec<_>>()));
    h += &format!("<h2>Hazards</h2>\n{}", if hazards.is_empty() { format!("<p>{}</p>\n", none.map_or("Nobody has looked for hazards yet.".into(), |n| format!("None, by {}.", clean(&n.1)))) } else { table(&["Hazard", "Guard"], &hazards.iter().map(|r| vec![r.1.clone(), r.2.clone()]).collect::<Vec<_>>()) });
    h += &format!("<h2>Stop the test when</h2>\n{}", list(stops.into_iter().map(|s| s.1).collect()));
    h += &format!("<h2>Instruments</h2>\n{}", table(&["Instrument", ""], &tools.iter().map(|t| vec![t.name.clone(), t.told.clone()]).collect::<Vec<_>>()));
    h += &format!("<h2>Steps</h2>\n{}", list(steps.iter().map(|s| if s.1.is_empty() { s.0.clone() } else { format!("{} Write down: {}.", s.0, s.1.join(", ")) }).collect()));
    h += "<h2>Record</h2>\n";
    for m in &measures {
        // An empty line for each sample.
        let rows: Vec<Vec<String>> = (1..=m.samples.min(200)).map(|i| vec![i.to_string(), String::new(), String::new(), String::new()]).collect();
        h += &format!("<h3>{} ({}): {}, expected {}, with {}</h3>\n{}", clean(&m.name), clean(&m.of), clean(&m.limit), clean(&m.expected), clean(&m.tool), table(&["Sample", "Value and unit", "Pass or fail", "Who and when"], &rows));
    }
    Ok((j, h))
}

pub fn service(text: &str) -> Result<(Job, String), String> {
    let mut b = Book::new(field::items(text, "statics service plan 1", "end of the plan", "service plan")?);
    let title = b.need("title", "What is serviced.")?.1;
    let time = |b: &mut Book, k: &str, hint: &str| -> Result<f64, String> { let g = b.need(k, hint)?; field::pos(k, &g, Kind::TIME).map(|s| s / 3600.) };
    let year = time(&mut b, "use in a year", "Hours of use in one year, as in 2000 h.")?;
    let visit = time(&mut b, "visit every", "The hours of use between two visits, as in 500 h.")?;
    let until = time(&mut b, "plan up to", "The hours of use that the plan covers.")?;
    let ready = b.once("time for a visit")?.map(|g| field::pos("time for a visit", &g, Kind::TIME).map(|s| s / 60.)).transpose()?;
    if until < visit || until / visit > 500. {
        return Err("the plan covers one visit or more, and at most 500.".into());
    }
    let mut hazards: Vec<(String, String)> = vec![];
    for g in b.many("hazard") {
        let (n, t) = g.1.split_once(':').ok_or_else(|| format!("line {}: hazard = NAME: what makes it harmless before the work.", g.0))?;
        if t.trim().is_empty() || hazards.iter().any(|h| h.0 == n.trim()) {
            return Err(format!("line {}: the hazard says no guard, or is there twice.", g.0));
        }
        hazards.push((n.trim().into(), t.trim().into()));
    }
    let mut j = Job::new(format!("Service plan {title}"));
    struct Item {
        name: String,
        what: String,
        every: usize,
        takes: f64,
        who: String,
        spare: Option<String>,
        steps: Vec<String>,
        hazards: Vec<String>,
    }
    let mut items: Vec<Item> = vec![];
    let lines = b.many("item");
    let mut steps: Vec<(String, String, usize)> = vec![];
    for g in b.many("step") {
        let (n, t) = g.1.split_once(':').ok_or_else(|| format!("line {}: step = ITEM: what to do.", g.0))?;
        steps.push((n.trim().into(), t.trim().into(), g.0));
    }
    for g in &lines {
        let (name, v) = named(g, &["do", "life", "factor", "takes", "by", "spare", "hazards", "life from"])?;
        if items.iter().any(|i| i.name == name) {
            return Err(format!("line {}: the item \"{name}\" is there twice.", g.0));
        }
        let life = field::pos("life", need(&v, "life", g)?, Kind::TIME)? / 3600.;
        let by = crate::roundout::factor("factor", need(&v, "factor", g)?)?;
        let takes = field::pos("takes", need(&v, "takes", g)?, Kind::TIME)? / 60.;
        // The last visit before the life with its factor is over.
        let most = life / by;
        let every = (most / visit * (1. + 1e-12)).floor() as usize;
        let label = format!("{name}, in time");
        j.checks.push(if every == 0 { fail(label, format!("it lasts {} h with its factor, and the first visit is at {} h", number(most), number(visit))) } else { pass(label, format!("every {} h, of {} h of life with its factor {}", number(every as f64 * visit), number(life), number(by))) });
        if !v.get("life from").is_some_and(|f| !f.1.is_empty()) {
            j.checks.push(Check::not_checked(format!("{name}, its life"), "name where the life is from: life from bearing calculation 12."));
        }
        let on: Vec<String> = v.get("hazards").map_or(vec![], |h| h.1.split('+').map(|s| s.trim().to_string()).collect());
        if let Some(h) = on.iter().find(|h| !hazards.iter().any(|x| x.0 == **h) && *h != "none") {
            return Err(format!("line {}: \"{h}\" is no hazard line.", g.0));
        }
        if v.get("hazards").is_none() {
            j.checks.push(Check::not_checked(format!("{name}, hazards"), "say hazards NAME + NAME, or hazards none."));
        }
        let own: Vec<String> = steps.iter().filter(|s| s.0 == name).map(|s| s.1.clone()).collect();
        j.checks.push(if own.is_empty() { fail(format!("{name}, steps"), "nothing says how it is done") } else { pass(format!("{name}, steps"), format!("{} steps", own.len())) });
        let what = need(&v, "do", g)?.1.clone();
        let spare = v.get("spare").map(|s| s.1.clone());
        if what == "replace" && spare.is_none() {
            j.checks.push(Check::not_checked(format!("{name}, spare"), "it is replaced, and no spare part is named."));
        }
        items.push(Item { what, every: every.max(1), takes, who: need(&v, "by", g)?.1.clone(), spare, steps: own, hazards: on.into_iter().filter(|h| h != "none").collect(), name });
    }
    b.finish("title, use in a year, visit every, plan up to, time for a visit, hazard, item, step")?;
    if items.is_empty() {
        return Err("there is no item: item = filter: do replace, life 1500 h, factor 1.5, takes 10 min, by user, spare P-101, hazards none, life from maker.".into());
    }
    if let Some(s) = steps.iter().find(|s| !items.iter().any(|i| i.name == s.0)) {
        return Err(format!("line {}: \"{}\" is no item.", s.2, s.0));
    }
    for h in hazards.iter().filter(|h| !items.iter().any(|i| i.hazards.contains(&h.0))) {
        j.checks.push(Check::not_checked(format!("hazard {}", h.0), "no item names it: is an item missing, or its hazard?"));
    }
    // The visits: what is due at each, and how long it takes.
    let count = (until / visit * (1. + 1e-12)).floor() as usize;
    let mut rows: Vec<Vec<String>> = vec![];
    let mut longest = (0.0f64, 0usize);
    let mut whole = 0.;
    for n in 1..=count {
        let due: Vec<&Item> = items.iter().filter(|i| n % i.every == 0).collect();
        let takes: f64 = due.iter().map(|i| i.takes).sum();
        whole += takes;
        if takes > longest.0 {
            longest = (takes, n);
        }
        let names = if due.is_empty() { "nothing is due".to_string() } else { due.iter().map(|i| format!("{} {}", i.what, i.name)).collect::<Vec<_>>().join(", ") };
        j.lines.push(format!("{} h: {names} ({} min)", number(n as f64 * visit), number(takes)));
        rows.push(vec![format!("{} h", number(n as f64 * visit)), format!("{} years", number(n as f64 * visit / year)), names, format!("{} min", number(takes)), String::new()]);
    }
    j.value("visits", count as f64, "");
    j.value("longest visit", longest.0, "min");
    j.value("service time in a year", whole / (count as f64 * visit / year), "min");
    for i in &items {
        j.value(format!("{}, every", i.name), i.every as f64 * visit, "h");
        if let Some(s) = &i.spare {
            j.value(format!("spare {s}, in the plan"), (count / i.every) as f64, "");
        }
    }
    match ready {
        Some(r) => j.checks.push(Check::at_most("longest visit", longest.0, r, "min", format!("{} min at visit {}, at most {} min", number(longest.0), longest.1, number(r)))),
        None => j.checks.push(Check::not_checked("longest visit", format!("{} min. No time for a visit was typed.", number(longest.0)))),
    }
    j.notes.push("Lives and factors are typed. Wear by age, by dirt or by standing still is not in hours of use: give such an item the shorter life. Whether a guard is enough is for the one who assesses the risk.".into());
    let mut h = format!("<h2>Before any work</h2>\n{}", if hazards.is_empty() { "<p>No hazard is named in this plan.</p>\n".into() } else { table(&["Hazard", "Do this first"], &hazards.iter().map(|x| vec![x.0.clone(), x.1.clone()]).collect::<Vec<_>>()) });
    h += &format!("<h2>Schedule</h2>\n{}<h2>Procedures</h2>\n", table(&["At", "After", "Work", "Time", "Done, by whom"], &rows));
    for i in &items {
        h += &format!("<h3>{} {}</h3>\n<p>Every {} h, {} min, by {}{}.</p>\n", clean(&i.what), clean(&i.name), number(i.every as f64 * visit), number(i.takes), clean(&i.who), i.spare.as_ref().map_or(String::new(), |s| format!(", spare {}", clean(s))));
        // The guard of each hazard is the first step, always.
        let first = i.hazards.iter().filter_map(|x| hazards.iter().find(|k| k.0 == *x)).map(|k| format!("WARNING, {}: {}", k.0, k.1));
        h += &format!("<ol>{}</ol>\n", first.chain(i.steps.iter().cloned()).map(|s| format!("<li>{}</li>", clean(&s))).collect::<String>());
    }
    Ok((j, h))
}

fn cli(name: &str, argv: &[String], work: fn(&str) -> Result<(Job, String), String>) -> (String, String, i32) {
    let usage = format!("usage: statics {name} FILE [--to OUT.html] [--json]");
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(argv, &usage, &["--to"])?;
        let (mut j, body) = work(&read_text(&a.file)?).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--to") {
            // A paper that is not finished says so at its top.
            let open: Vec<Vec<String>> = j.checks.iter().filter(|c| c.say != crate::margins::Say::Pass).map(|c| vec![c.name.clone(), crate::verdict::word(c.say).into(), c.detail.clone()]).collect();
            let head = if open.is_empty() { String::new() } else { format!("<h2>Not finished</h2>\n{}", table(&["Point", "Result", "Why"], &open)) };
            write_new(Path::new(to), page(&j.title, &(head + &body)).as_bytes())?;
            j.lines.push(format!("written: {to}"));
        }
        Ok(j.out(a.json))
    };
    go().unwrap_or_else(bad)
}

pub fn proposal_cli(argv: &[String]) -> (String, String, i32) {
    cli("proposal", argv, proposal)
}
pub fn procedure_cli(argv: &[String]) -> (String, String, i32) {
    cli("test-procedure", argv, procedure)
}
pub fn service_cli(argv: &[String]) -> (String, String, i32) {
    cli("service-plan", argv, service)
}
