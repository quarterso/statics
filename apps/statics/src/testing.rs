//! Rows 127 and 236: a prototype test report held against limits, and a test plan that backs an analysis with the results held against
//! the prediction afterwards.
//!
//! `statics testreport RESULTS.csv --limits LIMITS.csv --prototype NAME --date 2026-12-23 --by NAME [--json]`
//! ```text
//! LIMITS.csv                          RESULTS.csv
//! test,unit,min,max,samples           test,sample,value,unit
//! leak rate,-,,0.5,3                  leak rate,P1,0.2,-
//! end of the limits                   end of the results
//! ```
//! Every value is held against the limits of its test; a test with fewer samples than asked, with no result or with no limit is Not checked.
//!
//! `statics testplan PLAN.csv [--results RESULTS.csv] [--json]`
//! ```text
//! id,quantity,analysis,method,predicted,unit,band,samples      (band: the percent by which a result may differ from the prediction)
//! T1,tip deflection,CALC-12 rev B,dead weight at the tip,2.4,mm,10,2
//! end of the plan
//! ```
//! Without results the plan is told and every row stays Not checked. With results every sample is held against the prediction.

use quarter_units::number;
use serde_json::json;

use crate::fieldd::{comparable, measured, names, told};
use crate::roundout::{answer, Out};
use crate::shared::{self, plain};
use crate::tab;
use crate::verdict::{bad, parse_args, read_file, Check};

const REPORT_USAGE: &str = "usage: statics testreport RESULTS.csv --limits LIMITS.csv --prototype NAME --date YEAR-MONTH-DAY --by NAME [--json]\n";
const PLAN_USAGE: &str = "usage: statics testplan PLAN.csv [--results RESULTS.csv] [--json]\n";
const LIMITS: [(&str, &[&str]); 5] = [("test", &["test", "characteristic"]), ("unit", &["unit"]), ("min", &["min", "minimum"]), ("max", &["max", "maximum"]), ("samples", &["samples", "samplesrequired"])];
const RESULTS: [(&str, &[&str]); 4] = [("test", &["test", "characteristic", "id"]), ("sample", &["sample", "specimen", "serial"]), ("value", &["value", "result", "measured"]), ("unit", &["unit"])];
const PLAN: [(&str, &[&str]); 8] = [("id", &["id", "test"]), ("quantity", &["quantity"]), ("analysis", &["analysis", "calculation"]), ("method", &["method", "procedure"]), ("predicted", &["predicted", "prediction"]), ("unit", &["unit"]), ("band", &["band", "bandpercent"]), ("samples", &["samples", "samplesrequired"])];

struct Got {
    test: String,
    sample: String,
    value: String,
    unit: String,
    line: usize,
}

fn results(text: &str) -> Result<Vec<Got>, String> {
    let t = tab::read(text, "end of the results", "results table", &RESULTS)?;
    let mut out: Vec<Got> = vec![];
    for r in &t.rows {
        let g = Got { test: t.cell(r, 0).to_string(), sample: t.cell(r, 1).to_string(), value: t.cell(r, 2).to_string(), unit: t.cell(r, 3).to_string(), line: r.line };
        if g.test.is_empty() || g.sample.is_empty() {
            return Err(format!("line {}: a result needs the name of its test and of its sample.", r.line));
        }
        if out.iter().any(|o| o.test.eq_ignore_ascii_case(&g.test) && o.sample.eq_ignore_ascii_case(&g.sample)) {
            return Err(format!("line {}: sample {} of \"{}\" is there twice.", r.line, g.sample, g.test));
        }
        out.push(g);
    }
    Ok(out)
}

fn count(s: &str) -> Result<usize, String> {
    shared::count("the number of samples", s, 100_000)
}

fn report(res: &str, lim: &str, who: [Option<&str>; 3]) -> Result<Out, String> {
    let results = results(res)?;
    let t = tab::read(lim, "end of the limits", "limits table", &LIMITS)?;
    if t.rows.is_empty() {
        return Err("the limits table has no test.".into());
    }
    let tests = names(&t, 0);
    if tests.len() != t.rows.len() || tests.iter().any(String::is_empty) {
        return Err("every row of the limits needs its own test name.".into());
    }
    let mut o = Out { title: "Prototype test report".into(), ..Out::default() };
    for (label, v) in ["Prototype", "Date", "Tested by"].iter().zip(who) {
        match v.map(str::trim).filter(|v| !v.is_empty()) {
            Some(v) => {
                if *label == "Date" {
                    shared::date("date", v)?;
                }
                o.lines.push(format!("{label}: {v}"));
                o.put(&label.to_lowercase().replace(' ', "_"), json!(v));
            }
            None => o.checks.push(Check::not_checked(*label, "not given. A report has to say what was tested, when and by whom.")),
        }
    }
    let mut list = vec![];
    for r in &t.rows {
        let (name, unit) = (t.cell(r, 0), t.cell(r, 1));
        let side = |c: usize, what: &str| -> Result<Option<f64>, String> {
            let s = t.cell(r, c);
            if s.is_empty() { Ok(None) } else { measured(s, unit, what).map(|x| Some(x.0)).map_err(|e| format!("line {}: {e}", r.line)) }
        };
        let (min, max) = (side(2, "minimum")?, side(3, "maximum")?);
        if min.zip(max).is_some_and(|(a, b)| a > b) {
            return Err(format!("line {}: the minimum is above the maximum.", r.line));
        }
        if min.is_none() && max.is_none() {
            o.checks.push(Check::not_checked(name, "it has no minimum and no maximum."));
        }
        let mine: Vec<&Got> = results.iter().filter(|g| g.test.eq_ignore_ascii_case(name)).collect();
        match count(t.cell(r, 4)) {
            Ok(n) if mine.len() >= n => {}
            Ok(n) => o.checks.push(Check::not_checked(format!("{name}: samples"), format!("{} of the {n} samples asked for have a result.", mine.len()))),
            Err(e) => o.checks.push(Check::not_checked(format!("{name}: samples"), e)),
        }
        for g in mine {
            let label = format!("{name}, sample {}", g.sample);
            let v = comparable(&g.unit, unit).and_then(|_| measured(&g.value, &g.unit, "value"));
            let v = match v {
                Ok(v) => v.0,
                Err(e) => {
                    o.checks.push(Check::not_checked(label, format!("line {}: {e}", g.line)));
                    continue;
                }
            };
            list.push(json!({"test": name, "sample": g.sample, "value_si": v}));
            if let Some(m) = min {
                o.checks.push(Check::at_least(format!("{label}, minimum"), v, m, "", format!("{} against at least {}", told(v, unit), told(m, unit))));
            }
            if let Some(m) = max {
                o.checks.push(Check::at_most(format!("{label}, maximum"), v, m, "", format!("{} against at most {}", told(v, unit), told(m, unit))));
            }
        }
    }
    for g in &results {
        if !tests.iter().any(|n| n.eq_ignore_ascii_case(&g.test)) {
            o.checks.push(Check::not_checked(format!("{}, sample {}", g.test, g.sample), "this result has no limit in the limits table."));
        }
    }
    o.put("results", json!(list));
    Ok(o)
}

fn plan(text: &str, res: Option<&str>) -> Result<Out, String> {
    let t = tab::read(text, "end of the plan", "test plan", &PLAN)?;
    if t.rows.is_empty() {
        return Err("the plan has no test.".into());
    }
    let ids = names(&t, 0);
    if ids.len() != t.rows.len() || ids.iter().any(String::is_empty) {
        return Err("every row of the plan needs its own id.".into());
    }
    let results = res.map(results).transpose()?;
    let mut o = Out { title: if results.is_some() { "Test against analysis".into() } else { "Test plan".into() }, ..Out::default() };
    let mut list = vec![];
    for r in &t.rows {
        let id = t.cell(r, 0);
        let unit = t.cell(r, 5);
        let missing: Vec<&str> = (1..PLAN.len()).filter(|k| t.cell(r, *k).is_empty()).map(|k| PLAN[k].0).collect();
        if !missing.is_empty() {
            o.checks.push(Check::not_checked(id, format!("the plan is not complete: {} is blank.", missing.join(", "))));
            continue;
        }
        let pred = measured(t.cell(r, 4), unit, "prediction").map_err(|e| format!("line {}: {e}", r.line))?.0;
        let band = plain(t.cell(r, 6), "band").map_err(|e| format!("line {}: {e}", r.line))?;
        let need = count(t.cell(r, 7)).map_err(|e| format!("line {}: {e}", r.line))?;
        if band <= 0. {
            return Err(format!("line {}: the band has to be more than 0 percent.", r.line));
        }
        o.lines.push(format!("{id}: {} by {} (backs {}); predicted {}, within {} percent, {need} sample(s)", t.cell(r, 1), t.cell(r, 3), t.cell(r, 2), told(pred, unit), number(band)));
        if pred == 0. {
            o.checks.push(Check::not_checked(id, "the prediction is 0, so a percent difference means nothing."));
            continue;
        }
        let Some(results) = &results else {
            o.checks.push(Check::not_checked(id, "no test result yet."));
            continue;
        };
        let mine: Vec<&Got> = results.iter().filter(|g| g.test.eq_ignore_ascii_case(id)).collect();
        if mine.len() < need {
            o.checks.push(Check::not_checked(format!("{id}: samples"), format!("{} of the {need} samples planned have a result.", mine.len())));
        }
        for g in mine {
            let label = format!("{id}, sample {}", g.sample);
            match comparable(&g.unit, unit).and_then(|_| measured(&g.value, &g.unit, "value")) {
                Ok((v, _)) => {
                    let gap = (v - pred) / pred.abs() * 100.;
                    list.push(json!({"id": id, "sample": g.sample, "difference_percent": gap}));
                    o.checks.push(Check::at_most(label, gap.abs(), band, "percent", format!("measured {} against predicted {}: {} percent {}", told(v, unit), told(pred, unit), number(gap.abs()), if gap >= 0. { "above" } else { "below" })));
                }
                Err(e) => o.checks.push(Check::not_checked(label, format!("line {}: {e}", g.line))),
            }
        }
    }
    for g in results.iter().flatten() {
        if !ids.iter().any(|n| n.eq_ignore_ascii_case(&g.test)) {
            o.checks.push(Check::not_checked(format!("{}, sample {}", g.test, g.sample), "this result is for no test of the plan."));
        }
    }
    o.put("comparisons", json!(list));
    Ok(o)
}

pub fn report_cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, REPORT_USAGE, &["--limits", "--prototype", "--date", "--by"]) { Ok(a) => a, Err(e) => return bad(e) };
    let Some(lim) = a.get("--limits") else { return bad(format!("--limits is needed.\n{REPORT_USAGE}")) };
    answer(read_file(&a.file).and_then(|r| report(&r, &read_file(lim)?, [a.get("--prototype"), a.get("--date"), a.get("--by")])), a.json)
}

pub fn plan_cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, PLAN_USAGE, &["--results"]) { Ok(a) => a, Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|p| plan(&p, a.get("--results").map(read_file).transpose()?.as_deref())), a.json)
}
