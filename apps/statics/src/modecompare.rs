//! Row 209: a ground vibration test against the predicted modes:
//! `statics modes-compare PREDICTED.csv --test TESTED.csv --frequency "5 percent" --mac 0.9 [--json]`.
//!
//! ```text
//! mode,frequency (Hz),wing tip front,wing tip rear,mid front          the same points in both files, one real shape value each
//! bending 1,8.2,1.0,0.98,0.35
//! end of the modes
//! ```
//! MAC = (p·t)² / ((p·p)(t·t)): 1 is the same shape, whatever the scale or sign. Modes are paired one to one, the highest MAC first.
//! A pair needs a MAC of at least `--mac` and a frequency within `--frequency` of the prediction. A mode with no partner is Not checked.

use quarter_units::number;
use serde_json::json;

use crate::csv;
use crate::roundout::{answer, Out};
use crate::shared::plain;
use crate::verdict::{bad, parse_args, percent, plain_number, read_file, Check};

const USAGE: &str = "usage: statics modes-compare PREDICTED.csv --test TESTED.csv --frequency \"5 percent\" --mac 0.9 [--json]\n";

struct Modes {
    points: Vec<String>,
    list: Vec<(String, f64, Vec<f64>)>,
}

fn read(text: &str, what: &str) -> Result<Modes, String> {
    let clean: String = text.lines().map(|l| if l.trim_start().starts_with('#') { "" } else { l }).collect::<Vec<_>>().join("\n");
    let mut rows = csv::parse(&clean).map_err(|e| format!("{what}, line {}: {}", e.line, e.message))?;
    if !rows.pop().is_some_and(|l| l.fields.len() == 1 && l.fields[0].trim().eq_ignore_ascii_case("end of the modes")) {
        return Err(format!("the {what} modes do not end with the line \"end of the modes\", so the file may be cut."));
    }
    if rows.len() < 2 {
        return Err(format!("the {what} file has no mode."));
    }
    let head = rows.remove(0);
    let heads: Vec<String> = head.fields.iter().map(|h| h.trim().to_lowercase()).collect();
    if heads.len() < 5 || heads[0] != "mode" || heads[1] != "frequency (hz)" {
        return Err(format!("the {what} heading is mode, frequency (Hz), and then three or more points."));
    }
    let points = heads[2..].to_vec();
    if points.iter().enumerate().any(|(i, p)| p.is_empty() || points[..i].contains(p)) {
        return Err(format!("the {what} points need names, each once."));
    }
    let mut list: Vec<(String, f64, Vec<f64>)> = vec![];
    for r in rows {
        if r.fields.len() != heads.len() {
            return Err(format!("{what}, line {}: {} cells where the heading has {}.", r.line, r.fields.len(), heads.len()));
        }
        let name = r.fields[0].trim().to_string();
        if name.is_empty() || list.iter().any(|m| m.0 == name) {
            return Err(format!("{what}, line {}: every mode needs its own name.", r.line));
        }
        let v = r.fields[1..].iter().map(|c| plain(c, "value")).collect::<Result<Vec<_>, _>>().map_err(|e| format!("{what}, line {}: {e}", r.line))?;
        if v[0] <= 0. || v[1..].iter().all(|x| *x == 0.) {
            return Err(format!("{what}, line {}: the frequency has to be more than 0 and the shape not all 0.", r.line));
        }
        list.push((name, v[0], v[1..].to_vec()));
    }
    Ok(Modes { points, list })
}

fn mac(a: &[f64], b: &[f64]) -> f64 {
    let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f64>();
    dot(a, b).powi(2) / (dot(a, a) * dot(b, b))
}

fn run(pred: &str, test: &str, tol: f64, least: f64) -> Result<Out, String> {
    let p = read(pred, "predicted")?;
    let mut t = read(test, "tested")?;
    // The test points in the order of the prediction.
    let order = p.points.iter().map(|n| t.points.iter().position(|m| m == n)).collect::<Option<Vec<_>>>();
    let Some(order) = order.filter(|o| o.len() == t.points.len()) else { return Err("the two files do not have the same points.".into()) };
    for m in &mut t.list {
        m.2 = order.iter().map(|i| m.2[*i]).collect();
    }
    let mut pairs: Vec<(f64, usize, usize)> = p.list.iter().enumerate().flat_map(|(i, a)| t.list.iter().enumerate().map(move |(j, b)| (mac(&a.2, &b.2), i, j))).collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let (mut mine, mut taken) = (vec![None; p.list.len()], vec![false; t.list.len()]);
    for (m, i, j) in pairs {
        // A shape that shares under half is no partner at all.
        if m >= 0.5 && mine[i].is_none() && !taken[j] {
            mine[i] = Some((j, m));
            taken[j] = true;
        }
    }
    let mut o = Out { title: "Ground vibration test against the prediction".into(), ..Out::default() };
    let mut list = vec![];
    for (a, pair) in p.list.iter().zip(mine) {
        match pair {
            Some((j, m)) => {
                let b = &t.list[j];
                let gap = (b.1 - a.1) / a.1 * 100.;
                o.lines.push(format!("{} ({} Hz) with {} ({} Hz): MAC {}, frequency {} percent", a.0, number(a.1), b.0, number(b.1), number(m), number(gap)));
                o.checks.push(Check::at_least(format!("{} shape", a.0), m, least, "", format!("MAC {} with {}, at least {}", number(m), b.0, number(least))));
                o.checks.push(Check::at_most(format!("{} frequency", a.0), gap.abs(), tol, "percent", format!("{} Hz tested, {} Hz predicted: {} percent, at most {}", number(b.1), number(a.1), number(gap.abs()), number(tol))));
                list.push(json!({"predicted": a.0, "tested": b.0, "mac": m, "frequency_difference_percent": gap}));
            }
            None => o.checks.push(Check::not_checked(a.0.clone(), "no tested mode has a shape like it (MAC of 0.5 or more).")),
        }
    }
    for (b, taken) in t.list.iter().zip(taken) {
        if !taken {
            o.checks.push(Check::not_checked(format!("tested {}", b.0), format!("measured at {} Hz and in no predicted mode.", number(b.1))));
        }
    }
    o.put("pairs", json!(list));
    o.notes.push("Real mode shapes at the points given. Few points can make unlike shapes look alike: check the MAC against your sensor layout.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--test", "--frequency", "--mac"]) { Ok(a) => a, Err(e) => return bad(e) };
    let (Some(test), Some(f), Some(m)) = (a.get("--test"), a.get("--frequency"), a.get("--mac")) else { return bad(format!("--test, --frequency and --mac are needed.\n{USAGE}")) };
    let limits = percent("--frequency", 0, f).and_then(|f| Ok((f, plain_number("--mac", m)?)));
    let (tol, least) = match limits { Ok((t, m)) if t >= 0. && m > 0. && m <= 1. => (t, m), Ok(_) => return bad("--frequency is 0 percent or more and --mac above 0 up to 1.".into()), Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|p| run(&p, &read_file(test)?, tol, least)), a.json)
}
