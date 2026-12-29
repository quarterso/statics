//! Row 130: a design FMEA: `statics fmea TABLE.csv --rpn 100 --severity 9 [--json]`.
//!
//! One row for each cause of a failure mode: item, function, mode, effect, cause, control, severity, occurrence, detection, action,
//! owner, due, severity after, occurrence after, detection after. The ratings are whole numbers from 1 to 10 by your own scale.
//! RPN = severity x occurrence x detection. A row with an RPN of `--rpn` or more, or a severity of `--severity` or more, needs an action
//! with an owner and a due date (else FAIL) and then the three ratings after it (else Not checked: the action is open). The RPN after
//! has to be under `--rpn`. The table ends with the line `end of the fmea`. The rows are listed worst first: severity, then RPN.

use quarter_units::number;
use serde_json::json;

use crate::roundout::{answer, Out};
use crate::shared;
use crate::tab;
use crate::verdict::{bad, parse_args, plain_number, read_file, Check};

const USAGE: &str = "usage: statics fmea TABLE.csv --rpn N --severity N [--json]\n";
const COLUMNS: [(&str, &[&str]); 15] = [
    ("item", &["item", "part"]),
    ("function", &["function"]),
    ("mode", &["mode", "failuremode"]),
    ("effect", &["effect", "effectoffailure"]),
    ("cause", &["cause"]),
    ("control", &["control", "currentcontrol"]),
    ("severity", &["severity", "s"]),
    ("occurrence", &["occurrence", "o"]),
    ("detection", &["detection", "d"]),
    ("action", &["action"]),
    ("owner", &["owner"]),
    ("due", &["due", "duedate"]),
    ("severity after", &["severityafter"]),
    ("occurrence after", &["occurrenceafter"]),
    ("detection after", &["detectionafter"]),
];

fn rating(s: &str, what: &str) -> Result<u32, String> {
    s.parse::<u32>().ok().filter(|n| (1..=10).contains(n)).ok_or_else(|| if s.is_empty() { format!("the {what} is blank.") } else { format!("the {what} \"{s}\" is not a whole number from 1 to 10.") })
}

fn run(text: &str, rpn_limit: f64, sev_limit: f64) -> Result<Out, String> {
    let t = tab::read(text, "end of the fmea", "FMEA table", &COLUMNS)?;
    for k in 0..9 {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing.", COLUMNS[k].0));
        }
    }
    if t.rows.is_empty() {
        return Err("the FMEA has no row.".into());
    }
    let mut o = Out { title: format!("Design FMEA: action at an RPN of {} or a severity of {}", number(rpn_limit), number(sev_limit)), ..Out::default() };
    let mut seen: Vec<String> = vec![];
    let mut rows = vec![];
    for r in &t.rows {
        let name = format!("line {} ({}, {})", r.line, t.cell(r, 0), t.cell(r, 2));
        let key = [0, 2, 3, 4].map(|k| t.cell(r, k).to_lowercase()).join("\u{1}");
        if seen.contains(&key) {
            return Err(format!("line {}: the same item, mode, effect and cause stand twice.", r.line));
        }
        seen.push(key);
        let blank: Vec<&str> = (0..6).filter(|k| t.cell(r, *k).is_empty()).map(|k| COLUMNS[k].0).collect();
        if !blank.is_empty() {
            o.checks.push(Check::not_checked(name.clone(), format!("blank: {}.", blank.join(", "))));
        }
        let three = |a: usize| -> Result<[u32; 3], String> { Ok([rating(t.cell(r, a), "severity")?, rating(t.cell(r, a + 1), "occurrence")?, rating(t.cell(r, a + 2), "detection")?]) };
        let before = match three(6) {
            Ok(x) => x,
            Err(e) => {
                o.checks.push(Check::not_checked(name, e));
                continue;
            }
        };
        let rpn = before.iter().product::<u32>();
        let needs = f64::from(rpn) >= rpn_limit || f64::from(before[0]) >= sev_limit;
        let has_after = (12..15).any(|k| !t.cell(r, k).is_empty());
        let after = if has_after { Some(three(12)) } else { None };
        let mut after_rpn = None;
        if needs {
            let missing: Vec<&str> = (9..12).filter(|k| crate::shop::says_nothing(t.cell(r, *k))).map(|k| COLUMNS[k].0).collect();
            if !missing.is_empty() {
                o.checks.push(Check { name: name.clone(), say: crate::margins::Say::Fail, margin: None, unit: String::new(), detail: format!("severity {} and RPN {rpn} need an action: {} is blank or names nothing.", before[0], missing.join(", ")) });
            } else {
                shared::date("due date", t.cell(r, 11)).map_err(|e| format!("line {}: {e}", r.line))?;
                match &after {
                    None => o.checks.push(Check::not_checked(name.clone(), format!("the action \"{}\" is open: no ratings after it yet.", t.cell(r, 9)))),
                    Some(Err(e)) => o.checks.push(Check::not_checked(name.clone(), format!("after the action, {e}"))),
                    Some(Ok(a)) => {
                        let n = a.iter().product::<u32>();
                        after_rpn = Some(n);
                        let ok = f64::from(n) < rpn_limit;
                        o.checks.push(Check { name: name.clone(), say: if ok { crate::margins::Say::Pass } else { crate::margins::Say::Fail }, margin: Some(rpn_limit - f64::from(n)), unit: "RPN".into(), detail: format!("RPN {rpn} before the action, {n} after it, against under {}", number(rpn_limit)) });
                    }
                }
            }
        } else if let Some(Err(e)) = &after {
            o.checks.push(Check::not_checked(name.clone(), format!("in the ratings after, {e}")));
        } else if let Some(Ok(a)) = after.as_ref().filter(|a| a.as_ref().is_ok_and(|a| f64::from(a.iter().product::<u32>()) >= rpn_limit || f64::from(a[0]) >= sev_limit)) {
            let n = a.iter().product::<u32>();
            after_rpn = Some(n);
            o.checks.push(Check { name: name.clone(), say: crate::margins::Say::Fail, margin: Some(rpn_limit - f64::from(n)), unit: "RPN".into(), detail: format!("the ratings after are severity {} and RPN {n}, which need an action", a[0]) });
        } else if blank.is_empty() {
            o.checks.push(Check { name: name.clone(), say: crate::margins::Say::Pass, margin: Some(rpn_limit - f64::from(rpn)), unit: "RPN".into(), detail: format!("severity {}, RPN {rpn}: no action needed", before[0]) });
        }
        rows.push((before[0], rpn, after_rpn, needs, r.line, [0, 1, 2, 3, 4, 5, 9, 10, 11].map(|k| t.cell(r, k).to_string())));
    }
    rows.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.4.cmp(&b.4)));
    for x in &rows {
        let w = &x.5;
        o.lines.push(format!("S {} RPN {}{}: {} ({}), {}: {}, because {}; controlled by {}{}", x.0, x.1, x.2.map_or(String::new(), |a| format!(" -> {a}")), w[0], w[1], w[2], w[3], w[4], w[5], if w[6].is_empty() { String::new() } else { format!("; action: {} ({}, {})", w[6], w[7], w[8]) }));
    }
    o.put("rows", json!(rows.iter().map(|x| json!({"line": x.4, "severity": x.0, "rpn": x.1, "rpn_after": x.2, "action_needed": x.3})).collect::<Vec<_>>()));
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--rpn", "--severity"]) { Ok(a) => a, Err(e) => return bad(e) };
    let (Some(rpn), Some(sev)) = (a.get("--rpn"), a.get("--severity")) else { return bad(format!("--rpn and --severity are needed: the limits of your own scale.\n{USAGE}")) };
    let limits = plain_number("--rpn", rpn).and_then(|r| Ok((r, plain_number("--severity", sev)?)));
    let (r, s) = match limits { Ok(x) if (1. ..=1000.).contains(&x.0) && (1. ..=10.).contains(&x.1) => x, Ok(_) => return bad("--rpn is from 1 to 1000 and --severity from 1 to 10.".into()), Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|t| run(&t, r, s)), a.json)
}
