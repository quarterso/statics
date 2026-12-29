//! Row 86: heat treatment, hardness and strength:
//! `statics hardness --from "40 HRC" [--doubt "10 percent" --least-strength "1100 MPa" --most-strength "1400 MPa"] [--json]` and
//! `statics hardness --tempered "600 C" --for "1 h" (--now-for "2 h" | --now-at "620 C") [--json]`.
//!
//! The table is for carbon and low alloy steels, HRC 25 to 60, as gordonengland.co.uk prints it (hardness conversion chart, read on 24 December 2026).
//! HRC, HV and HBW of it at every fifth row are the ones of ASTM E140 as remembered; the standard itself was not opened. Below HRC 25 the
//! Brinell column of that page looks shifted, so those rows are left out. Between two rows the numbers go straight. A strength from a hardness is a guess: a verdict
//! takes your doubt off it on the bad side.
//! Tempering: the parameter of Hollomon and Jaffe, T (20 + log10 t) with T in K and t in h: the same number gives about the same hardness.

use quarter_units::{number, Kind};

use crate::job::Job;
use crate::verdict::{bad, parse_options, percent, quantity, Args, Check};

const USAGE: &str = "usage: statics hardness --from \"40 HRC\" [--doubt \"10 percent\" --least-strength \"1100 MPa\" --most-strength \"1400 MPa\"] [--json]\n       statics hardness --tempered \"600 C\" --for \"1 h\" (--now-for \"2 h\" | --now-at \"620 C\") [--json]";

/// HRC, HV, HBW, strength in MPa.
const TABLE: [[f64; 4]; 36] = [
    [25., 266., 253., 855.], [26., 272., 258., 869.], [27., 279., 264., 889.], [28., 286., 271., 917.], [29., 294., 279., 945.], [30., 302., 286., 965.],
    [31., 310., 294., 993.], [32., 318., 301., 1014.], [33., 327., 311., 1048.], [34., 336., 319., 1076.], [35., 345., 327., 1103.], [36., 354., 336., 1138.],
    [37., 363., 344., 1165.], [38., 372., 353., 1193.], [39., 382., 362., 1220.], [40., 392., 371., 1255.], [41., 402., 381., 1289.], [42., 412., 390., 1317.],
    [43., 423., 400., 1351.], [44., 434., 409., 1379.], [45., 446., 421., 1420.], [46., 458., 432., 1462.], [47., 471., 443., 1496.], [48., 484., 455., 1524.],
    [49., 498., 469., 1565.], [50., 513., 481., 1607.], [51., 528., 496., 1648.], [52., 544., 512., 1689.], [53., 560., 523., 1772.], [54., 577., 543., 1834.],
    [55., 595., 560., 1889.], [56., 613., 577., 1944.], [57., 633., 595., 2000.], [58., 653., 615., 2069.], [59., 674., 634., 2137.], [60., 697., 654., 2206.],
];
const NAMES: [&str; 4] = ["HRC", "HV", "HBW", "MPa"];

/// All four numbers at this value of one column.
fn at(column: usize, v: f64) -> Option<[f64; 4]> {
    TABLE.windows(2).find(|w| w[0][column] <= v && v <= w[1][column]).map(|w| {
        let f = (v - w[0][column]) / (w[1][column] - w[0][column]);
        [0, 1, 2, 3].map(|k| w[0][k] + f * (w[1][k] - w[0][k]))
    })
}

fn kelvin(name: &str, s: &str) -> Result<f64, String> {
    let n = s.trim().strip_suffix('C').ok_or_else(|| format!("{name} is in degrees C, as in 600 C."))?;
    let c = crate::verdict::plain_number(name, n.trim_end_matches('°'))?;
    if !(100. ..=760.).contains(&c) {
        return Err(format!("{name}: tempering is from 100 to 760 C here."));
    }
    Ok(c + 273.15)
}

fn convert(a: &Args, from: &str) -> Result<Job, String> {
    let (n, scale) = from.trim().split_once(' ').ok_or("--from is a number and its scale, as in 40 HRC.")?;
    let scale = scale.trim();
    let column = NAMES.iter().position(|x| *x == scale).ok_or_else(|| format!("\"{scale}\" is not known: HRC, HV, HBW, or MPa for a strength."))?;
    let v = crate::verdict::plain_number("--from", n)?;
    let strength = |k: &str| a.get(k).map(|s| quantity(k, s, Kind::PRESSURE).map(|v| v / 1e6)).transpose();
    let (least, most) = (strength("--least-strength")?, strength("--most-strength")?);
    let doubt = a.get("--doubt").map(|d| percent("--doubt", 0, d)).transpose()?;
    if doubt.is_some_and(|d| !(0. ..100.).contains(&d)) {
        return Err("--doubt is from 0 to under 100 percent.".into());
    }
    if column == 3 && (least.is_some() || most.is_some()) {
        return Err("a strength limit is held against a hardness. Give --from a hardness.".into());
    }
    let mut j = Job::new(format!("{} {scale} of a carbon or low alloy steel", number(v)));
    let Some(row) = at(column, v) else {
        j.checks.push(Check::not_checked("conversion", format!("the table goes from {} to {} {scale}, and nothing is extrapolated.", number(TABLE[0][column]), number(TABLE[35][column]))));
        return Ok(j);
    };
    for (k, n) in NAMES.iter().enumerate() {
        j.value(if k == 3 { "tensile strength, about" } else { *n }, row[k], if k == 3 { "MPa" } else { "" });
    }
    let name = "strength from the hardness";
    match (doubt, least.is_some() || most.is_some()) {
        (_, false) => j.checks.push(Check::with_margin("conversion", 0., 1., "", "inside the table")),
        (None, true) => j.checks.push(Check::not_checked(name, "a strength from a hardness is a guess. Say your doubt with --doubt, or pull a test bar.")),
        (Some(d), true) => {
            if let Some(l) = least {
                j.at_least(&format!("{name}, at least"), row[3] * (1. - d / 100.), Some(l), "MPa");
            }
            if let Some(m) = most {
                j.at_most(&format!("{name}, at most"), row[3] * (1. + d / 100.), Some(m), "MPa");
            }
        }
    }
    j.notes.push("For carbon and low alloy steels, not for austenitic stainless steel, cast iron or aluminium. A surface that is harder than its core says nothing of the strength of the part.".into());
    Ok(j)
}

fn temper(a: &Args, first: &str) -> Result<Job, String> {
    let hours = |k: &str, s: &str| -> Result<f64, String> {
        let h = quantity(k, s, Kind::TIME)? / 3600.;
        if (0.05..=1000.).contains(&h) { Ok(h) } else { Err(format!("{k} is from 0.05 to 1000 h here.")) }
    };
    let t = kelvin("--tempered", first)?;
    let h = hours("--for", a.get("--for").ok_or_else(|| format!("--for is needed.\n{USAGE}"))?)?;
    let p = t * (20. + h.log10());
    let mut j = Job::new("Tempering to the same hardness");
    j.value("parameter of Hollomon and Jaffe", p, "K");
    match (a.get("--now-for"), a.get("--now-at")) {
        (Some(s), None) => j.value("temperature for the same hardness", p / (20. + hours("--now-for", s)?.log10()) - 273.15, "C"),
        (None, Some(s)) => j.value("time for the same hardness", 10f64.powf(p / kelvin("--now-at", s)? - 20.), "h"),
        _ => return Err(format!("say --now-for or --now-at, one of them.\n{USAGE}")),
    }
    j.checks.push(Check::not_checked("hardness after tempering", "the constant 20 is the usual one for steel, and a steel with secondary hardening does not follow it. Measure a test piece."));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_options(argv, USAGE, &["--from", "--doubt", "--least-strength", "--most-strength", "--tempered", "--for", "--now-for", "--now-at"])?;
        let j = match (a.get("--from"), a.get("--tempered")) {
            (Some(f), None) if a.get("--for").is_none() && a.get("--now-for").is_none() && a.get("--now-at").is_none() => convert(&a, f)?,
            (None, Some(t)) if a.get("--doubt").is_none() && a.get("--least-strength").is_none() && a.get("--most-strength").is_none() => temper(&a, t)?,
            _ => return Err(USAGE.into()),
        };
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(bad)
}
