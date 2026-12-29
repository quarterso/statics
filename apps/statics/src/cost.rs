//! Row 119: what a part should cost: material, machine time, setup, tooling, finishing, scrap, overhead and margin, at
//! each quantity, against a quoted or target price. Every price and rate is one you type: none is built in. The weight
//! can be typed or worked out from the STEP model and a typed density.

use std::path::Path;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{self, segs, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics cost 1";
pub const END: &str = "end of the cost";

fn share(b: &mut Book, key: &str) -> Result<f64, String> {
    let g = b.need(key, "A percent, as in 5 %. Write 0 % for none.")?;
    if !g.1.ends_with('%') {
        return Err(format!("line {}: the {key} is a percent, as in 5 %.", g.0));
    }
    let v = field::qty(key, &g, Kind::NUMBER)?;
    if !(0. ..10.).contains(&v) {
        return Err(format!("line {}: the {key} is from 0 %.", g.0));
    }
    Ok(v)
}

pub fn run(text: &str, folder: &Path) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "cost")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Should cost {title}"));
    let mass = match b.once("model")? {
        Some((l, m)) => {
            let rho = job::need_pos(&mut b, "density", Kind::DENSITY)?;
            let step = job::read_text(&quarter_engine::reach::beside(folder, &m).to_string_lossy())?;
            let a = quarter_solid::step::assembly(&step).map_err(|e| format!("line {l}: {m}: {e}"))?;
            let doubt: Vec<&String> = a.uses.iter().flat_map(|u| &u.doubt).collect();
            if !doubt.is_empty() || a.uses.len() != 1 {
                return Err(format!("line {l}: {m} has to be one whole part: it has {} uses{}.", a.uses.len(), doubt.first().map_or(String::new(), |d| format!(", and {d}"))));
            }
            let v: f64 = a.uses[0].solids.iter().map(|s| a.solids[s.0].volume).sum();
            j.value("volume from the model", v / 1000., "cm³");
            v * 1e-9 * rho
        }
        None => job::need_pos(&mut b, "mass", Kind::MASS)?,
    };
    if !(mass > 0.) {
        return Err("the part has no weight.".into());
    }
    let plain = |b: &mut Book, k: &str| -> Result<f64, String> {
        let g = b.need(k, "A plain number in your currency. Write 0 for none.")?;
        let v = field::plain(k, &g)?;
        if v < 0. {
            return Err(format!("line {}: the {k} is 0 or more.", g.0));
        }
        Ok(v)
    };
    let price = plain(&mut b, "material price per kg")?;
    let buy = plain(&mut b, "material bought per part")?;
    if buy < 1. {
        return Err("material bought per part is the bought weight over the part's weight, 1 or more.".into());
    }
    let tooling = plain(&mut b, "tooling")?;
    let finishing = plain(&mut b, "finishing per part")?;
    let scrap = share(&mut b, "scrap")?;
    if scrap >= 1. {
        return Err("the scrap is under 100 %.".into());
    }
    let overhead = share(&mut b, "overhead")?;
    let margin = share(&mut b, "margin")?;
    let (mut run_cost, mut setup_cost) = (0., 0.);
    for (l, v) in b.many("operation") {
        let s = segs(&v);
        let [name, setup, cycle, rate] = s[..] else { return Err(format!("line {l}: an operation is name; setup 30 min; cycle 4 min; rate 60.")) };
        let get = |x: &str, w: &str| x.strip_prefix(w).map(str::to_string).ok_or_else(|| format!("line {l}: \"{x}\" has to begin with {w}"));
        let setup = job::q("setup", l, &get(setup, "setup ")?, Kind::TIME)? / 3600.;
        let cycle = job::q("cycle", l, &get(cycle, "cycle ")?, Kind::TIME)? / 3600.;
        let rate = field::bare("rate per hour", l, &get(rate, "rate ")?)?;
        if setup < 0. || cycle < 0. || rate < 0. {
            return Err(format!("line {l}: times and rates are 0 or more."));
        }
        j.value(format!("{name} run cost per part"), cycle * rate, "");
        run_cost += cycle * rate;
        setup_cost += setup * rate;
    }
    if run_cost == 0. && setup_cost == 0. {
        return Err("there is no operation with a time and a rate.".into());
    }
    let qg = b.need("quantities", "As in 10, 100, 1000.")?;
    let mut quantities = vec![];
    for x in qg.1.split(',') {
        quantities.push(x.trim().parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("line {}: \"{x}\" is not a whole number above 0.", qg.0))?);
    }
    let mut quotes = vec![];
    for (l, v) in b.many("quote") {
        let s = segs(&v);
        let [q, p] = s[..] else { return Err(format!("line {l}: a quote is quantity; unit price.")) };
        let q = q.parse::<u32>().ok().filter(|q| quantities.contains(q)).ok_or_else(|| format!("line {l}: the quantity {q} is not one of the quantities."))?;
        let p = field::bare("price", l, p)?;
        if p <= 0. {
            return Err(format!("line {l}: a quoted price is more than 0."));
        }
        quotes.push((q, p));
    }
    let allow = match b.once("allowed above should cost")? {
        Some((l, v)) => {
            if !v.ends_with('%') {
                return Err(format!("line {l}: allowed above should cost is a percent, as in 10 %."));
            }
            Some(job::q("allowed above should cost", l, &v, Kind::NUMBER)?)
        }
        None => None,
    };
    b.finish("title, model, density, mass, material price per kg, material bought per part, operation, tooling, finishing per part, scrap, overhead, margin, quantities, quote, allowed above should cost")?;
    j.value("weight of the part", mass, "kg");
    j.value("material per part", mass * buy * price, "");
    j.value("machine time per part", run_cost, "");
    for q in &quantities {
        let n = f64::from(*q);
        let each = (mass * buy * price + run_cost + finishing + (setup_cost + tooling) / n) / (1. - scrap) * (1. + overhead) * (1. + margin);
        j.value(format!("should cost each at {q}"), each, "");
        j.value(format!("should cost in all at {q}"), each * n, "");
        for (_, p) in quotes.iter().filter(|x| x.0 == *q) {
            let name = format!("quote at {q}");
            match allow {
                Some(a) => j.at_most(&name, *p, Some(each * (1. + a)), ""),
                None => j.checks.push(Check::not_checked(name, format!("quoted {}, should cost {}. No line \"allowed above should cost\" was typed.", number(*p), number(each)))),
            }
        }
    }
    if quotes.is_empty() {
        j.checks.push(Check::not_checked("price", "no quote was typed to hold the estimate against."));
    }
    j.notes.push("An estimate from your own rates: cost of each = (material + machine time + finishing + (setup + tooling) / quantity) / (1 - scrap), then overhead, then margin.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let folder = argv.iter().find(|a| !a.starts_with("--")).and_then(|f| Path::new(f).parent()).unwrap_or(Path::new(".")).to_path_buf();
    job::one_file("cost", argv, |t| run(t, &folder))
}
