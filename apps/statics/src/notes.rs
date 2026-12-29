//! Row 43: finish, coating, heat treatment and general notes of a drawing: `statics notes FILE.notes [--json]`.
//!
//! ```text
//! statics notes 1
//! material = 6061-T6 plate, AMS 4027
//! feature = bore: hole, tolerance 0.021 mm
//! finish = all over: Ra 3.2 um
//! finish = bore: Ra 0.8 um
//! heat treatment = age: standard AMS 2770, hardness 95 HBW to 110 HBW, when before finish machining
//! coating = anodize: standard MIL-A-8625 type II class 2, thickness 8 um to 12 um, sizes after coating, bare bore
//! note = break sharp edges 0.1 mm to 0.3 mm
//! end of the notes
//! ```
//! `heat treatment = none` and `coating = none` say that the part needs none. The numbered notes are written out as they go on the drawing. What a shop would have to ask about is found: a treatment without its standard,
//! a hardness without its scale, a coating that does not say whether the sizes hold before or after it, a surface without a finish, an exception for a feature that is
//! not there, and a coating whose scatter alone is larger than the tolerance of a feature that it covers.

use quarter_units::{number, Kind};

use crate::field::{self, Book, Got};
use crate::job::{self, q, Job};
use crate::roundout::named;
use crate::shop::{fail, pass, says_nothing};
use crate::verdict::Check;

pub const HEADER: &str = "statics notes 1";
pub const END: &str = "end of the notes";
const KNOWN: &str = "title, material, feature, finish, heat treatment, coating, note";
const SCALES: [&str; 7] = ["HRC", "HRB", "HRA", "HV", "HBW", "HB", "HK"];

fn um(name: &str, g: &Got) -> Result<f64, String> {
    Ok(field::pos(name, g, Kind::LENGTH)? * 1e6)
}

fn split(g: &Got) -> Result<(String, String), String> {
    let (n, v) = g.1.split_once(':').ok_or_else(|| format!("line {}: write a name, a colon, and what is asked.", g.0))?;
    Ok((n.trim().to_string(), v.trim().to_string()))
}

/// The scale at the end of "38 HRC", and whether a number stands before it.
fn hardness(s: &str) -> Option<(f64, &str)> {
    let (n, scale) = s.trim().split_once(' ')?;
    let scale = scale.trim();
    SCALES.contains(&scale).then_some((n.parse::<f64>().ok().filter(|v| *v > 0.)?, scale))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "notes")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Notes {title}").trim_end().to_string());
    let mut out: Vec<String> = vec![];
    // Every gap, by the check that it belongs to.
    let mut gaps: Vec<(&str, String)> = vec![];
    match b.once("material")?.filter(|g| !g.1.is_empty()) {
        Some(g) => {
            if g.1.split_once(',').is_none_or(|(m, s)| says_nothing(m) || says_nothing(s)) {
                gaps.push(("material", "no standard: write the material, a comma, and its standard.".into()));
            }
            out.push(format!("MATERIAL: {}.", g.1));
        }
        None => gaps.push(("material", "no material is named.".into())),
    }
    // Name, whether it is a size of a hole or a shaft, its whole tolerance in um.
    let mut features: Vec<(String, Option<f64>)> = vec![];
    for g in b.many("feature") {
        let (n, v) = split(&g)?;
        let tolerance = match v.split_once(',') {
            Some((kind, t)) if ["hole", "shaft"].contains(&kind.trim()) => {
                let t = t.trim().strip_prefix("tolerance ").ok_or_else(|| format!("line {}: write hole or shaft, then tolerance and a length.", g.0))?;
                Some(um("tolerance", &(g.0, t.to_string()))?)
            }
            None if v == "surface" => None,
            _ => return Err(format!("line {}: a feature is surface, or hole or shaft with its tolerance.", g.0)),
        };
        if features.iter().any(|f| f.0.eq_ignore_ascii_case(&n)) || n.eq_ignore_ascii_case("all over") {
            return Err(format!("line {}: the feature \"{n}\" is there twice, or has a name that is taken.", g.0));
        }
        features.push((n, tolerance));
    }
    let known = |n: &str| features.iter().any(|f| f.0.eq_ignore_ascii_case(n));
    let mut finishes: Vec<String> = vec![];
    for g in b.many("finish") {
        let (n, v) = split(&g)?;
        if finishes.iter().any(|f| f.eq_ignore_ascii_case(&n)) {
            return Err(format!("line {}: {n} has two finishes.", g.0));
        }
        let ra = v.strip_prefix("Ra ").ok_or_else(|| format!("line {}: a finish is Ra and a length, as in Ra 3.2 um.", g.0))?;
        let ra = um("finish", &(g.0, ra.to_string()))?;
        let all = n.eq_ignore_ascii_case("all over");
        if !all && !known(&n) {
            gaps.push(("finish", format!("{n} is no feature of the list.")));
        }
        out.push(if all { format!("SURFACE FINISH Ra {} um ALL OVER UNLESS NOTED.", number(ra)) } else { format!("SURFACE FINISH OF {}: Ra {} um.", n.to_uppercase(), number(ra)) });
        finishes.push(n);
    }
    if !finishes.iter().any(|f| f.eq_ignore_ascii_case("all over")) {
        let bare: Vec<&str> = features.iter().filter(|f| !finishes.iter().any(|x| x.eq_ignore_ascii_case(&f.0))).map(|f| f.0.as_str()).collect();
        gaps.push(("finish", format!("no finish all over, so every other surface is open{}", if bare.is_empty() { ".".into() } else { format!(": {}.", bare.join(", ")) })));
    }
    // No line is not the same as none: the shop would ask.
    let mut unsaid: Vec<&str> = vec![];
    let mut asked = |b: &mut Book, key: &'static str| -> Result<Vec<Got>, String> {
        let all = b.many(key);
        if all.is_empty() {
            unsaid.push(key);
        }
        let none = |g: &Got| g.1.eq_ignore_ascii_case("none");
        if all.len() > 1 && all.iter().any(none) {
            return Err(format!("line {}: {key} is none, and another line names one.", all[0].0));
        }
        Ok(all.into_iter().filter(|g| !none(g)).collect())
    };
    let (treatments, coatings) = (asked(&mut b, "heat treatment")?, asked(&mut b, "coating")?);
    for g in treatments {
        let (n, m) = named(&g, &["standard", "hardness", "when"])?;
        let mut say = format!("HEAT TREAT: {}", n.to_uppercase());
        match m.get("standard").filter(|s| !says_nothing(&s.1)) { Some(s) => say += &format!(" PER {}", s.1), None => gaps.push(("heat treatment", format!("{n}: no standard."))) }
        match m.get("hardness") {
            None => gaps.push(("heat treatment", format!("{n}: no hardness, so nothing can be tested on the part."))),
            Some(h) => {
                let ends = h.1.split_once(" to ").map(|(a, z)| (hardness(a), hardness(z)));
                match ends {
                    Some((Some(a), Some(z))) if a.1 == z.1 && a.0 < z.0 => say += &format!(", {} TO {} {}", number(a.0), number(z.0), a.1),
                    _ => gaps.push(("heat treatment", format!("{n}: the hardness \"{}\" is not a range in one scale, as in 38 HRC to 42 HRC.", h.1))),
                }
            }
        }
        match m.get("when").filter(|w| !says_nothing(&w.1)) { Some(w) => say += &format!(", {}", w.1.to_uppercase()), None => gaps.push(("heat treatment", format!("{n}: it does not say when, before or after machining."))) }
        out.push(say + ".");
    }
    for g in coatings {
        let (n, m) = named(&g, &["standard", "thickness", "sizes", "bare"])?;
        let mut say = format!("COATING: {}", n.to_uppercase());
        match m.get("standard").filter(|s| !says_nothing(&s.1)) { Some(s) => say += &format!(" PER {}", s.1), None => gaps.push(("coating", format!("{n}: no standard."))) }
        let masked: Vec<String> = m.get("bare").map(|v| crate::more_a::names_cell(&v.1)).unwrap_or_default();
        for f in masked.iter().filter(|f| !known(f)) {
            gaps.push(("coating", format!("{n}: {f}, which stays bare, is no feature of the list.")));
        }
        let after = match m.get("sizes").map(|s| s.1.to_lowercase()).as_deref() {
            Some("after coating") => Some(true),
            Some("before coating") => Some(false),
            Some(o) => return Err(format!("line {}: the sizes hold \"before coating\" or \"after coating\", not \"{o}\".", g.0)),
            None => None,
        };
        match m.get("thickness") {
            None => gaps.push(("coating", format!("{n}: no thickness."))),
            Some(t) => {
                let Some((a, z)) = t.1.split_once(" to ") else { return Err(format!("line {}: a thickness goes from one length to another.", t.0)) };
                let (a, z) = (q("thickness", t.0, a, Kind::LENGTH)? * 1e6, q("thickness", t.0, z, Kind::LENGTH)? * 1e6);
                if a <= 0. || z < a {
                    return Err(format!("line {}: a thickness goes from the smaller to the larger length.", t.0));
                }
                say += &format!(", {} TO {} um THICK", number(a), number(z));
                // Both walls of a hole or a shaft are coated: its size spreads by twice the spread of the thickness.
                for (f, tolerance) in features.iter().filter(|f| after == Some(true) && !masked.iter().any(|m| m.eq_ignore_ascii_case(&f.0))) {
                    if let Some(tol) = tolerance.filter(|t| 2. * (z - a) >= *t) {
                        gaps.push(("coating", format!("{n} spreads the size of {f} by {} um, and its whole tolerance is {} um: leave it bare or allow more.", number(2. * (z - a)), number(tol))));
                    }
                }
            }
        }
        match after {
            Some(true) => say += ". SIZES APPLY AFTER COATING",
            Some(false) => say += ". SIZES APPLY BEFORE COATING",
            None => gaps.push(("coating", format!("{n}: it does not say whether the sizes hold before or after coating."))),
        }
        if !masked.is_empty() {
            say += &format!(". NO COATING ON {}", masked.join(", ").to_uppercase());
        }
        out.push(say + ".");
    }
    for g in b.many("note") {
        if g.1.is_empty() {
            return Err(format!("line {}: the note is empty.", g.0));
        }
        out.push(format!("{}.", g.1.trim_end_matches('.').to_uppercase()));
    }
    b.finish(KNOWN)?;
    for (n, t) in out.iter().enumerate() {
        j.lines.push(format!("{}. {t}", n + 1));
    }
    for name in ["material", "finish", "heat treatment", "coating"] {
        let mine: Vec<&str> = gaps.iter().filter(|g| g.0 == name).map(|g| g.1.as_str()).collect();
        j.checks.push(if unsaid.contains(&name) {
            Check::not_checked(name, format!("no line says it. Write {name} = none when the part needs none."))
        } else if mine.is_empty() { pass(name, "nothing is left open in what is written.") } else { fail(name, mine.join(" ")) });
    }
    j.notes.push("Whether the material, the treatment and the coating go together, and whether the standards named are the right ones and in force, is not judged: no standard is opened here.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("notes", argv, run)
}
