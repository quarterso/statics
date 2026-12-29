//! Row 118: supplier quotes compared on one scope: `statics quotes SCOPE.csv QUOTE.csv [QUOTE.csv ...] --quantities 10,100,1000 [--currency EUR] [--rates RATES.csv] [--max-lead-days N] [--json]`.
//!
//! ```text
//! item,quantity per assembly              the scope: every line that a quote has to price (SCOPE.csv, ends with `end of the scope`)
//! bracket,2
//! end of the scope
//!
//! item,min qty,unit price (EUR),tooling (EUR),lead time (days)     one quote, named by its file (alpha.csv is "alpha"), ends with `end of the quote`
//! bracket,1,12.5,800,21                  a price that holds from the minimum quantity up (price breaks are more rows of the item; min qty may be left out
//! bracket,200,10.2,,                     when the prices are flat). The tooling and the lead time are typed once for an item, on its first row.
//! end of the quote
//!
//! from,to,rate,date                       a typed rate: how many `to` for one `from`, with the day it is from (RATES.csv, ends with `end of the rates`)
//! USD,EUR,0.92,2026-12-01
//! end of the rates
//! ```
//! The money of a quote is the currency in the heading of its price and tooling columns. All quotes are compared in one currency: `--currency`, or the one
//! that they all have. A quote in another currency needs a typed rate to it with its date (only a direct rate is used, never a chain or an inverse); without it
//! that quote is not converted and is Not checked. The total of a quote for an order of N assemblies is, for each scope line, the unit price at N x (quantity per
//! assembly) pieces (the break with the largest min qty at or below it) times those pieces, plus the tooling of that line once. A quote with no row for a scope line, or
//! with no price for a quantity as small as that (below its smallest min qty), is incomplete: its total is told as "at least" and it is never called the cheapest. The cheapest is
//! told for each quantity among the complete quotes only, and when none is complete, none is called cheapest. Lead time of a quote is its longest item; `--max-lead-days`
//! holds it to a limit (FAIL over it). A quote line that is not in the scope is told and not counted. All prices, rates and dates are typed: nothing is taken from a market.

use std::collections::BTreeMap;

use serde_json::json;

use crate::heat;
use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, read_file, Check};

pub const END_SCOPE: &str = "end of the scope";
pub const END_QUOTE: &str = "end of the quote";
pub const END_RATES: &str = "end of the rates";
const USAGE: &str = "usage: statics quotes SCOPE.csv QUOTE.csv [QUOTE.csv ...] --quantities 10,100,1000 [--currency EUR] [--rates RATES.csv] [--max-lead-days N] [--json]\n";
const SCOPE_COLS: [(&str, &[&str]); 2] = [("item", &["item", "line", "part", "name"]), ("qty", &["quantityperassembly", "qtyperassembly", "quantity", "qty", "perassembly"])];
const QUOTE_COLS: [(&str, &[&str]); 5] = [("item", &["item", "line", "part", "name"]), ("min", &["minqty", "minimumquantity", "from", "minorder", "breakfrom"]), ("price", &["unitprice", "price"]), ("tooling", &["tooling", "nre", "toolingcost"]), ("lead", &["leadtime", "lead", "delivery"])];

struct Line {
    name: String,
    breaks: Vec<(f64, f64)>,
    tooling: f64,
    lead_typed: f64,
    lead_days: f64,
}

struct Quote {
    name: String,
    currency: String,
    lines: BTreeMap<String, Line>,
    extra: Vec<String>,
}

fn money(x: f64) -> String {
    format!("{x:.2}")
}

fn code(s: &str) -> Result<String, String> {
    let t = s.trim().to_uppercase();
    if t.len() == 3 && t.chars().all(|c| c.is_ascii_alphabetic()) { Ok(t) } else { Err(format!("the currency \"{s}\" is not a code of 3 letters such as EUR or USD.")) }
}

fn read_quote(path: &str, scope: &[(String, f64)]) -> Result<Quote, String> {
    let stem = std::path::Path::new(path).file_stem().map_or(path.to_string(), |s| s.to_string_lossy().into_owned());
    let t = heat::read_table(&read_file(path)?, END_QUOTE, "quote", &QUOTE_COLS, None, false).map_err(|e| format!("{path}: {e}"))?;
    for k in [0, 2, 3, 4] {
        if t.at[k].is_none() { return Err(format!("{path}: the quote needs the columns item, unit price, tooling and lead time (min qty is optional).")) }
    }
    let cur = code(t.units[2].as_deref().ok_or_else(|| format!("{path}: the unit price has no currency in its heading. Write it as unit price (EUR)."))?).map_err(|e| format!("{path}: {e}"))?;
    match t.units[3].as_deref() {
        Some(u) if code(u).map_err(|e| format!("{path}: {e}"))? == cur => {}
        _ => return Err(format!("{path}: the tooling heading has to carry the same currency as the price, {cur}, as in tooling ({cur}).")),
    }
    let per_unit = match t.units[4].as_deref().map(|u| u.trim().to_lowercase()) {
        Some(u) if ["days", "day", "d"].contains(&u.as_str()) => 1.,
        Some(u) if ["weeks", "week", "w"].contains(&u.as_str()) => 7.,
        _ => return Err(format!("{path}: the lead time heading has to say days or weeks, as in lead time (days).")),
    };
    let mut lines: BTreeMap<String, Line> = BTreeMap::new();
    for r in &t.rows {
        let at = |m: String| format!("{path}: line {}: {m}", r.line);
        let item = t.cell(r, 0);
        if item.is_empty() { return Err(at("the item is blank.".into())) }
        let key = item.to_lowercase();
        let min = if t.at[1].is_some() {
            let m = shared::plain(t.cell(r, 1), "min qty").map_err(&at)?;
            if m < 1. || m.fract() != 0. { return Err(at(format!("the min qty \"{}\" is not a whole number of 1 or more.", t.cell(r, 1)))) }
            m
        } else { 1. };
        let price = shared::plain(t.cell(r, 2), "unit price").map_err(&at)?;
        if price <= 0. { return Err(at("the unit price is 0 or negative.".into())) }
        let (tool_s, lead_s) = (t.cell(r, 3), t.cell(r, 4));
        match lines.get_mut(&key) {
            None => {
                if tool_s.is_empty() { return Err(at("the tooling is blank. Type 0 when there is none: a blank is not 0.".into())) }
                if lead_s.is_empty() { return Err(at("the lead time is blank.".into())) }
                let tooling = shared::plain(tool_s, "tooling").map_err(&at)?;
                let lead = shared::plain(lead_s, "lead time").map_err(&at)?;
                if tooling < 0. || lead < 0. { return Err(at("the tooling and the lead time are 0 or more.".into())) }
                lines.insert(key, Line { name: item.to_string(), breaks: vec![(min, price)], tooling, lead_typed: lead, lead_days: lead * per_unit });
            }
            Some(l) => {
                if t.at[1].is_none() { return Err(at(format!("\"{item}\" is there twice. Add a min qty column for price breaks."))) }
                if l.breaks.iter().any(|b| b.0 == min) { return Err(at(format!("\"{item}\" has the min qty {} twice.", min))) }
                for (s, now, what) in [(tool_s, l.tooling, "tooling"), (lead_s, l.lead_typed, "lead time")] {
                    if !s.is_empty() && shared::plain(s, what).map_err(&at)? != now { return Err(at(format!("the {what} of \"{item}\" is typed again and is not the same as on its first row."))) }
                }
                l.breaks.push((min, price));
            }
        }
    }
    for l in lines.values_mut() { l.breaks.sort_by(|a, b| a.0.total_cmp(&b.0)) }
    let extra = lines.iter().filter(|(k, _)| !scope.iter().any(|s| s.0 == **k)).map(|(_, l)| l.name.clone()).collect();
    Ok(Quote { name: stem, currency: cur, lines, extra })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let mut pos: Vec<&str> = vec![];
    let mut opts: Vec<(&str, &str)> = vec![];
    let mut js = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--json" {
            if js { return bad(format!("--json is there twice.\n{USAGE}")) }
            js = true;
        } else if ["--quantities", "--currency", "--rates", "--max-lead-days"].contains(&a) {
            let Some(v) = args.get(i + 1) else { return bad(format!("{a} needs a value.\n{USAGE}")) };
            if opts.iter().any(|o| o.0 == a) { return bad(format!("{a} is there twice.\n{USAGE}")) }
            opts.push((a, v.as_str()));
            i += 1;
        } else if a.starts_with("--") {
            return bad(format!("{a} is not known.\n{USAGE}"));
        } else {
            pos.push(a);
        }
        i += 1;
    }
    let get = |k: &str| opts.iter().find(|o| o.0 == k).map(|o| o.1);
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        if pos.len() < 2 { return Err(format!("a scope file and one quote file or more are needed.\n{USAGE}")) }
        let Some(qs) = get("--quantities") else { return Err(format!("--quantities is needed: the order sizes to compare, as in 10,100,1000.\n{USAGE}")) };
        let mut quantities: Vec<f64> = vec![];
        for part in qs.split(',') {
            let n = shared::plain(part, "--quantities").map_err(|e| format!("{e} (as in 10,100,1000)"))?;
            if n < 1. || n.fract() != 0. { return Err(format!("--quantities \"{}\" has to be a whole number of 1 or more.", part.trim())) }
            if quantities.contains(&n) { return Err(format!("--quantities has {} twice.", part.trim())) }
            quantities.push(n);
        }
        let max_lead = match get("--max-lead-days") { None => None, Some(s) => { let v = shared::plain(s, "--max-lead-days")?; if v < 0. { return Err("--max-lead-days is below 0.".into()) } Some(v) } };
        // The scope.
        let st = tab::read_with(&read_file(pos[0])?, END_SCOPE, "scope", &SCOPE_COLS, |_| &[]).map_err(|e| format!("{}: {e}", pos[0]))?;
        if st.at[0].is_none() || st.at[1].is_none() { return Err(format!("{}: the scope needs the columns item and quantity per assembly.", pos[0])) }
        let mut scope: Vec<(String, f64)> = vec![];
        let mut scope_names: Vec<String> = vec![];
        for r in &st.rows {
            let at = |m: String| format!("{}: line {}: {m}", pos[0], r.line);
            let item = st.cell(r, 0);
            if item.is_empty() { return Err(at("the item is blank.".into())) }
            if scope.iter().any(|s| s.0 == item.to_lowercase()) { return Err(at(format!("\"{item}\" is there twice."))) }
            let q = shared::plain(st.cell(r, 1), "quantity per assembly").map_err(&at)?;
            if q < 1. || q.fract() != 0. { return Err(at(format!("the quantity \"{}\" is not a whole number of 1 or more.", st.cell(r, 1)))) }
            scope.push((item.to_lowercase(), q));
            scope_names.push(item.to_string());
        }
        if scope.is_empty() { return Err(format!("{}: the scope has a heading and no item.", pos[0])) }
        let quotes: Vec<Quote> = pos[1..].iter().map(|p| read_quote(p, &scope)).collect::<Result<_, _>>()?;
        for (i, q) in quotes.iter().enumerate() {
            if quotes[..i].iter().any(|p| p.name.eq_ignore_ascii_case(&q.name)) { return Err(format!("two quotes are called \"{}\": give their files different names.", q.name)) }
        }
        let target = match get("--currency") {
            Some(c) => code(c)?,
            None => {
                let first = quotes[0].currency.clone();
                if quotes.iter().any(|q| q.currency != first) { return Err("the quotes are in different currencies: say the one to compare in with --currency, and give the rates with --rates.".into()) }
                first
            }
        };
        // The rates.
        let mut rates: Vec<(String, String, f64, String)> = vec![];
        if let Some(rf) = get("--rates") {
            let cols: [(&str, &[&str]); 4] = [("from", &["from"]), ("to", &["to"]), ("rate", &["rate"]), ("date", &["date", "asof"])];
            let t = tab::read_with(&read_file(rf)?, END_RATES, "rates file", &cols, |_| &[]).map_err(|e| format!("{rf}: {e}"))?;
            if t.at.iter().any(|x| x.is_none()) { return Err(format!("{rf}: the rates file needs the columns from, to, rate and date.")) }
            for r in &t.rows {
                let at = |m: String| format!("{rf}: line {}: {m}", r.line);
                let (f, to) = (code(t.cell(r, 0)).map_err(&at)?, code(t.cell(r, 1)).map_err(&at)?);
                let rate = shared::plain(t.cell(r, 2), "rate").map_err(&at)?;
                if rate <= 0. { return Err(at("the rate is 0 or negative.".into())) }
                shared::date("rate date", t.cell(r, 3)).map_err(&at)?;
                if rates.iter().any(|x| x.0 == f && x.1 == to) { return Err(at(format!("the rate {f} to {to} is there twice."))) }
                rates.push((f, to, rate, t.cell(r, 3).to_string()));
            }
        }
        let mut checks: Vec<Check> = vec![];
        let mut qjson: Vec<serde_json::Value> = vec![];
        // totals[q][n] = Some((total, complete))
        let mut totals: Vec<Vec<Option<(f64, bool)>>> = vec![];
        for q in &quotes {
            let factor: Result<f64, String> = if q.currency == target { Ok(1.) } else {
                rates.iter().find(|r| r.0 == q.currency && r.1 == target).map(|r| r.2).ok_or_else(|| format!("no rate from {} to {target} was typed (--rates), so the quote is not converted", q.currency))
            };
            let missing: Vec<String> = scope.iter().zip(&scope_names).filter(|(s, _)| !q.lines.contains_key(&s.0)).map(|(_, n)| n.clone()).collect();
            let mut row = vec![];
            let mut short: Vec<String> = vec![];
            let mut per_q = vec![];
            for &n in &quantities {
                let (mut sum, mut complete) = (0., missing.is_empty());
                for (key, per) in &scope {
                    let Some(l) = q.lines.get(key) else { continue };
                    let need = n * per;
                    match l.breaks.iter().filter(|b| b.0 <= need).last() {
                        Some(b) => sum += b.1 * need + l.tooling,
                        None => {
                            complete = false;
                            sum += l.tooling;
                            let msg = format!("{} at {} assemblies ({} pieces, the smallest min qty is {})", l.name, quantity_text(n), need, l.breaks[0].0);
                            if !short.contains(&msg) { short.push(msg) }
                        }
                    }
                }
                row.push(factor.as_ref().ok().map(|f| (sum * f, complete)));
                per_q.push(json!({"quantity": n, "total": factor.as_ref().ok().map(|f| sum * f), "complete": complete, "currency": if factor.is_ok() { target.clone() } else { q.currency.clone() }, "total_in_quote_currency": sum}));
            }
            let lead = q.lines.values().map(|l| l.lead_days).fold(0., f64::max);
            totals.push(row);
            let mut why: Vec<String> = vec![];
            if !missing.is_empty() { why.push(format!("no price for {}", missing.join(", "))) }
            if !short.is_empty() { why.push(format!("no price for a quantity as small as: {}", short.join("; "))) }
            if let Err(e) = &factor { why.push(e.clone()) }
            checks.push(if why.is_empty() {
                Check { name: format!("quote {} is complete", q.name), say: crate::margins::Say::Pass, margin: None, unit: String::new(), detail: format!("every line of the scope is priced at every quantity, in {}", q.currency) }
            } else {
                Check::not_checked(format!("quote {} is complete", q.name), why.join("; "))
            });
            if let Some(m) = max_lead { checks.push(Check::at_most(format!("quote {} lead time", q.name), lead, m, "days", format!("longest lead time {} days against at most {} days", quantity_text(lead), quantity_text(m)))) }
            qjson.push(json!({"quote": q.name, "currency": q.currency, "lead_time_days": lead, "missing": missing, "not_priced_at": short, "not_in_scope": q.extra, "totals": per_q}));
        }
        let mut cheapest = vec![];
        let mut o = format!("Quotes on {} scope lines, compared in {target}, for {} assemblies\n", scope.len(), quantities.iter().map(|n| quantity_text(*n)).collect::<Vec<_>>().join(", "));
        for ((q, row), j) in quotes.iter().zip(&totals).zip(&qjson) {
            o += &format!("{}: {}, lead time {} days\n", q.name, q.currency, quantity_text(j["lead_time_days"].as_f64().unwrap_or(0.)));
            for (n, t) in quantities.iter().zip(row) {
                match t {
                    Some((v, true)) => o += &format!("  {} assemblies: {} {target}\n", quantity_text(*n), money(*v)),
                    Some((v, false)) => o += &format!("  {} assemblies: at least {} {target} (incomplete: not the cheapest)\n", quantity_text(*n), money(*v)),
                    None => o += &format!("  {} assemblies: not converted\n", quantity_text(*n)),
                }
            }
            if !q.extra.is_empty() { o += &format!("  lines that are not in the scope and not counted: {}\n", q.extra.join(", ")) }
        }
        for (k, n) in quantities.iter().enumerate() {
            let best = quotes.iter().zip(&totals).filter_map(|(q, row)| match row[k] { Some((v, true)) => Some((q.name.clone(), v)), _ => None }).fold(None::<(Vec<String>, f64)>, |acc, (name, v)| match acc {
                None => Some((vec![name], v)),
                Some((names, bv)) if (v - bv).abs() <= 1e-9 * bv.abs().max(1.) => { let mut n2 = names; n2.push(name); Some((n2, bv)) }
                Some((names, bv)) => if v < bv { Some((vec![name], v)) } else { Some((names, bv)) },
            });
            match best {
                Some((names, v)) => {
                    o += &format!("Cheapest at {} assemblies: {} at {} {target} (complete quotes only)\n", quantity_text(*n), names.join(" and "), money(v));
                    cheapest.push(json!({"quantity": n, "quotes": names, "total": v}));
                }
                None => {
                    o += &format!("Cheapest at {} assemblies: none. No quote is complete and converted, so none can be called the cheapest.\n", quantity_text(*n));
                    cheapest.push(json!({"quantity": n, "quotes": null, "total": null}));
                }
            }
        }
        if !rates.is_empty() { o += &format!("Rates typed: {}\n", rates.iter().map(|r| format!("{} to {} {} (of {})", r.0, r.1, r.2, r.3)).collect::<Vec<_>>().join("; ")) }
        o += &verdict::checks_text(&checks);
        let c = verdict::code(&checks);
        o += &format!("Result: {}\n", verdict::result_word(c));
        let j = json!({"result": verdict::result_word(c), "exit": c, "currency": target, "quantities": quantities, "scope": scope_names, "quotes": qjson, "cheapest": cheapest,
            "rates": rates.iter().map(|r| json!({"from": r.0, "to": r.1, "rate": r.2, "date": r.3})).collect::<Vec<_>>(), "checks": verdict::checks_json(&checks)});
        Ok((o, j, c))
    };
    match run() {
        Ok((t, j, c)) => if js { verdict::pretty(&j, c) } else { (t, String::new(), c) },
        Err(e) => bad(e),
    }
}

fn quantity_text(v: f64) -> String {
    quarter_units::number(v)
}
