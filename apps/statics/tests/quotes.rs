//! Row 118: `statics quotes SCOPE.csv QUOTE.csv ... --quantities ...`. All suppliers, prices and rates are made up. By hand (and python3):
//!   Scope: bracket 2 per assembly, housing 1, cover 4. alpha (EUR): bracket 12.5 from 1, 10.2 from 200 pieces, tooling 800, lead 21 days; housing 40, tooling 2500, lead 35;
//!   cover 3.1, no tooling, lead 14. beta (USD, 0.92 EUR for 1 USD on 2026-12-01): bracket 13.6, tooling 500, lead 28; housing 38, tooling 3000, lead 40; cover 3.5, tooling 100, lead 14.
//!   gamma (EUR) has no cover line: bracket 11, tooling 600, lead 30; housing 36, tooling 2000, lead 25; and a label line that is not in the scope.
//!   10 assemblies: alpha 20 · 12.5 + 10 · 40 + 40 · 3.1 + 3300 tooling = 4074. beta (20 · 13.6 + 10 · 38 + 40 · 3.5 + 3600) · 0.92 = 4392 · 0.92 = 4040.64. gamma 220 + 360 + 2600 = 3180 (without the cover).
//!   99 assemblies: bracket 198 pieces, under the break: alpha 2475 + 3960 + 1227.6 + 3300 = 10962.6, beta 10525.536. So beta is cheaper.
//!   100 assemblies: bracket 200 pieces, at the break: alpha 2040 + 4000 + 1240 + 3300 = 10580, beta 11520 · 0.92 = 10598.4: alpha is cheaper (the break holds from exactly 200).
//!   1000: alpha 76100, beta 76176, gamma 60600 without the cover.

mod common;
use common::{close, js, st, TempDir};

const SCOPE: &str = "item,quantity per assembly\nbracket,2\nhousing,1\ncover,4\nend of the scope\n";
const ALPHA: &str = "item,min qty,unit price (EUR),tooling (EUR),lead time (days)\nbracket,1,12.5,800,21\nbracket,200,10.2,,\nhousing,1,40,2500,35\ncover,1,3.1,0,14\nend of the quote\n";
const BETA: &str = "item,unit price (USD),tooling (USD),lead time (days)\nbracket,13.6,500,28\nhousing,38,3000,40\ncover,3.5,100,14\nend of the quote\n";
const GAMMA: &str = "item,unit price (EUR),tooling (EUR),lead time (days)\nbracket,11,600,30\nhousing,36,2000,25\nlabel,0.1,0,5\nend of the quote\n";
const RATES: &str = "from,to,rate,date\nUSD,EUR,0.92,2026-12-01\nend of the rates\n";

fn setup(t: &TempDir) {
    t.write("scope.csv", SCOPE);
    t.write("alpha.csv", ALPHA);
    t.write("beta.csv", BETA);
    t.write("gamma.csv", GAMMA);
    t.write("rates.csv", RATES);
}

fn go(t: &TempDir, quotes: &[&str], more: &[&str]) -> (i32, serde_json::Value) {
    setup(t);
    let mut a = vec!["quotes", "scope.csv"];
    a.extend_from_slice(quotes);
    a.extend_from_slice(more);
    js(t, &a)
}

fn total(j: &serde_json::Value, quote: &str, n: f64) -> f64 {
    let q = j["quotes"].as_array().unwrap().iter().find(|q| q["quote"] == quote).unwrap();
    q["totals"].as_array().unwrap().iter().find(|x| x["quantity"].as_f64() == Some(n)).unwrap()["total"].as_f64().unwrap()
}

fn cheapest(j: &serde_json::Value, n: f64) -> serde_json::Value {
    j["cheapest"].as_array().unwrap().iter().find(|x| x["quantity"].as_f64() == Some(n)).unwrap().clone()
}

#[test]
fn totals_by_quantity_with_a_price_break_and_a_rate_by_hand() {
    let t = TempDir::new("qt-hand");
    let (code, j) = go(&t, &["alpha.csv", "beta.csv", "gamma.csv"], &["--quantities", "10,99,100,1000", "--currency", "EUR", "--rates", "rates.csv"]);
    assert_eq!(code, 5, "{j}");
    close(total(&j, "alpha", 10.), 4074.);
    close(total(&j, "beta", 10.), 4040.64);
    close(total(&j, "gamma", 10.), 3180.);
    close(total(&j, "alpha", 99.), 10962.6);
    close(total(&j, "beta", 99.), 10525.536);
    close(total(&j, "alpha", 100.), 10580.);
    close(total(&j, "beta", 100.), 10598.4);
    close(total(&j, "alpha", 1000.), 76100.);
    close(total(&j, "beta", 1000.), 76176.);
    close(total(&j, "gamma", 1000.), 60600.);
    assert_eq!(j["currency"], "EUR");
}

#[test]
fn a_quote_that_lacks_a_line_is_never_the_cheapest_though_its_total_is_lowest() {
    let t = TempDir::new("qt-gamma");
    let (_, j) = go(&t, &["alpha.csv", "beta.csv", "gamma.csv"], &["--quantities", "10,99,100,1000", "--currency", "EUR", "--rates", "rates.csv"]);
    assert_eq!(cheapest(&j, 10.)["quotes"][0], "beta");
    assert_eq!(cheapest(&j, 99.)["quotes"][0], "beta");
    assert_eq!(cheapest(&j, 100.)["quotes"][0], "alpha");
    assert_eq!(cheapest(&j, 1000.)["quotes"][0], "alpha");
    close(cheapest(&j, 100.)["total"].as_f64().unwrap(), 10580.);
    let g = j["quotes"].as_array().unwrap().iter().find(|q| q["quote"] == "gamma").unwrap();
    assert_eq!(g["missing"][0], "cover");
    assert_eq!(g["not_in_scope"][0], "label");
    assert_eq!(g["totals"][0]["complete"], false);
    let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"] == "quote gamma is complete").unwrap();
    assert_eq!(c["result"], "Not checked");
    assert!(c["detail"].as_str().unwrap().contains("no price for cover"), "{c}");
}

#[test]
fn with_no_complete_quote_none_is_called_the_cheapest_and_the_text_says_at_least() {
    let t = TempDir::new("qt-none");
    setup(&t);
    let (code, out, _) = st(&t, &["quotes", "scope.csv", "gamma.csv", "--quantities", "10"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("10 assemblies: at least 3180.00 EUR (incomplete: not the cheapest)"), "{out}");
    assert!(out.contains("Cheapest at 10 assemblies: none. No quote is complete and converted"), "{out}");
    assert!(out.contains("lines that are not in the scope and not counted: label"), "{out}");
}

#[test]
fn a_quote_in_another_currency_without_a_typed_rate_is_not_converted_and_not_the_cheapest() {
    let t = TempDir::new("qt-norate");
    let (code, j) = go(&t, &["alpha.csv", "beta.csv"], &["--quantities", "10", "--currency", "EUR"]);
    assert_eq!(code, 5, "{j}");
    let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"] == "quote beta is complete").unwrap();
    assert!(c["detail"].as_str().unwrap().contains("no rate from USD to EUR was typed"), "{c}");
    assert_eq!(cheapest(&j, 10.)["quotes"][0], "alpha");
    // With both complete and converted, the answer is whole and exit 0, and the rate and its date are told.
    let (code, j) = go(&t, &["alpha.csv", "beta.csv"], &["--quantities", "10,100", "--currency", "EUR", "--rates", "rates.csv"]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["rates"][0]["date"], "2026-12-01");
    let (_, out, _) = st(&t, &["quotes", "scope.csv", "alpha.csv", "beta.csv", "--quantities", "10", "--currency", "EUR", "--rates", "rates.csv"]);
    assert!(out.contains("Rates typed: USD to EUR 0.92 (of 2026-12-01)"), "{out}");
}

#[test]
fn quotes_in_one_currency_need_no_currency_option_and_the_lead_time_can_be_limited() {
    let t = TempDir::new("qt-lead");
    let (code, j) = go(&t, &["alpha.csv"], &["--quantities", "10"]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["currency"], "EUR");
    let (code, j) = go(&t, &["alpha.csv", "beta.csv", "gamma.csv"], &["--quantities", "10", "--currency", "EUR", "--rates", "rates.csv", "--max-lead-days", "36"]);
    assert_eq!(code, 3, "{j}");
    let find = |n: &str| j["checks"].as_array().unwrap().iter().find(|c| c["check"] == n).unwrap().clone();
    assert_eq!(find("quote alpha lead time")["result"], "PASS");
    close(find("quote alpha lead time")["margin"].as_f64().unwrap(), 1.);
    assert_eq!(find("quote beta lead time")["result"], "FAIL");
    close(find("quote beta lead time")["margin"].as_f64().unwrap(), -4.);
    assert_eq!(find("quote beta lead time")["margin_unit"], "days");
    let (code, _) = go(&t, &["alpha.csv"], &["--quantities", "10", "--max-lead-days", "35"]);
    assert_eq!(code, 0);
    let (code, _) = go(&t, &["alpha.csv"], &["--quantities", "10", "--max-lead-days", "34.9"]);
    assert_eq!(code, 3);
}

#[test]
fn a_quantity_below_the_smallest_price_break_is_not_priced_and_the_quote_is_incomplete() {
    let t = TempDir::new("qt-short");
    setup(&t);
    t.write("delta.csv", "item,min qty,unit price (EUR),tooling (EUR),lead time (weeks)\nbracket,50,9,100,2\nhousing,1,40,0,3\ncover,1,3,0,1\nend of the quote\n");
    let (code, j) = js(&t, &["quotes", "scope.csv", "delta.csv", "alpha.csv", "--quantities", "10,25", "--currency", "EUR"]);
    assert_eq!(code, 5, "{j}");
    // 10 assemblies is 20 bracket pieces, under the minimum of 50; 25 assemblies is 50 pieces: priced.
    let d = j["quotes"].as_array().unwrap().iter().find(|q| q["quote"] == "delta").unwrap();
    assert_eq!(d["totals"][0]["complete"], false);
    assert_eq!(d["totals"][1]["complete"], true);
    assert!(d["not_priced_at"][0].as_str().unwrap().contains("bracket at 10 assemblies (20 pieces, the smallest min qty is 50)"), "{d}");
    // 25 assemblies: 50 · 9 + 25 · 40 + 100 · 3 + 100 tooling = 450 + 1000 + 300 + 100 = 1850.
    close(total(&j, "delta", 25.), 1850.);
    assert_eq!(cheapest(&j, 25.)["quotes"][0], "delta");
    assert_eq!(cheapest(&j, 10.)["quotes"][0], "alpha");
    // Lead times in weeks are told in days.
    assert_eq!(d["lead_time_days"].as_f64().unwrap(), 21.);
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("qt-bad");
    setup(&t);
    let quote = |text: &str| -> String { t.write("x.csv", text).to_str().unwrap().to_string() };
    for (what, text, needle) in [
        ("a cut quote", ALPHA.replace("end of the quote\n", ""), "may be cut"),
        ("a price without a currency", ALPHA.replace("unit price (EUR)", "unit price"), "no currency"),
        ("a tooling heading in another currency", ALPHA.replace("tooling (EUR)", "tooling (USD)"), "same currency"),
        ("a currency that is no code", ALPHA.replace("(EUR)", "(euros)"), "code of 3 letters"),
        ("a lead time heading with no unit of time", ALPHA.replace("lead time (days)", "lead time"), "days or weeks"),
        ("a blank tooling on the first row", ALPHA.replace("bracket,1,12.5,800,21", "bracket,1,12.5,,21"), "tooling is blank"),
        ("a price of 0", ALPHA.replace("12.5", "0"), "0 or negative"),
        ("NaN as a price", ALPHA.replace("12.5", "NaN"), "line 2"),
        ("text as a price", ALPHA.replace("12.5", "cheap"), "line 2"),
        ("a decimal comma", ALPHA.replace("12.5", "12,5"), "comma"),
        ("a min qty of 0", ALPHA.replace("bracket,200", "bracket,0"), "whole number of 1 or more"),
        ("the same break twice", ALPHA.replace("bracket,200", "bracket,1"), "twice"),
        ("a tooling that changes on a later row", ALPHA.replace("bracket,200,10.2,,", "bracket,200,10.2,900,"), "not the same"),
        ("a blank item", ALPHA.replace("cover,1,3.1", ",1,3.1"), "blank"),
        ("an empty quote", String::new(), "empty"),
        ("an unknown column", ALPHA.replace("min qty", "colour"), "colour"),
    ] {
        let f = quote(&text);
        let (code, out, err) = st(&t, &["quotes", "scope.csv", f.as_str(), "--quantities", "10"]);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    for (what, scope, needle) in [
        ("a cut scope", SCOPE.replace("end of the scope\n", ""), "may be cut"),
        ("an item twice in the scope", SCOPE.replace("end of", "Cover,1\nend of"), "is there twice"),
        ("a quantity of 1.5 in the scope", SCOPE.replace("housing,1", "housing,1.5"), "whole number"),
        ("a scope with a blank quantity", SCOPE.replace("housing,1", "housing,"), "blank"),
    ] {
        t.write("s2.csv", &scope);
        let (code, _, err) = st(&t, &["quotes", "s2.csv", "alpha.csv", "--quantities", "10"]);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
    for (what, args, needle) in [
        ("no quantities", vec!["quotes", "scope.csv", "alpha.csv"], "--quantities"),
        ("a quantity of 0", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "0"], "whole number"),
        ("a quantity of 2.5", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "2.5"], "whole number"),
        ("a quantity twice", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "10,10"], "twice"),
        ("no quote file", vec!["quotes", "scope.csv", "--quantities", "10"], "one quote file or more"),
        ("different currencies and no currency option", vec!["quotes", "scope.csv", "alpha.csv", "beta.csv", "--quantities", "10"], "different currencies"),
        ("the same quote name twice", vec!["quotes", "scope.csv", "alpha.csv", "alpha.csv", "--quantities", "10"], "two quotes are called"),
        ("a currency that is no code", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "10", "--currency", "euro"], "code of 3 letters"),
        ("a missing file", vec!["quotes", "scope.csv", "nowhere.csv", "--quantities", "10"], "nowhere.csv"),
        ("an option that is not known", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "10", "--colour", "red"], "not known"),
        ("--json twice", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "10", "--json", "--json"], "twice"),
        ("a negative lead limit", vec!["quotes", "scope.csv", "alpha.csv", "--quantities", "10", "--max-lead-days", "-1"], "below 0"),
    ] {
        let (code, out, err) = st(&t, &args);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
    for (what, rates, needle) in [
        ("a rate of 0", RATES.replace("0.92", "0"), "0 or negative"),
        ("a rate with a comma", RATES.replace("0.92", "0,92"), "comma"),
        ("a rate with no date", RATES.replace("2026-12-01", ""), "not a date"),
        ("a rate with an impossible date", RATES.replace("2026-12-01", "2026-02-30"), "calendar"),
        ("a rate twice", RATES.replace("end of", "USD,EUR,0.9,2026-12-02\nend of"), "twice"),
        ("a cut rates file", RATES.replace("end of the rates\n", ""), "may be cut"),
    ] {
        t.write("r2.csv", &rates);
        let (code, _, err) = st(&t, &["quotes", "scope.csv", "alpha.csv", "beta.csv", "--quantities", "10", "--currency", "EUR", "--rates", "r2.csv"]);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
}
