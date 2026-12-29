//! `statics threads`: the threads and the grades of bolts that the bolted joint and the tapped hole know, by the names that a sheet
//! takes, with their stress areas and strengths.

use std::fmt::Write;

use serde_json::{json, Value};

use crate::sheet::words;
use crate::sums::{called, listed, number, Ask, Thread, CLASSES, GRADES, OWN};
use crate::verdict::bad;

pub const USAGE: &str = "usage: statics threads [metric|UNC|UNF|NAME] [--grades] [--json]\n  statics threads UNF            every UNF thread\n  statics threads \"1/4-20\"       one thread\n  statics threads --grades       the property classes and grades";

const FROM: &str = "Stress area, metric: π/4·(d − 0.9382·p)², ISO 898-1. Inch: π/4·(d − 0.9743·p)², ASME B1.1. The two standards for inch threads and grades, ASME B1.1 and SAE J429, were not opened.";

fn all() -> Vec<Thread> {
    (0..words(&Ask::Thread).len()).filter_map(listed).collect()
}

fn as_json(t: &Thread) -> Value {
    json!({"name": t.name, "diameter_mm": t.d * 1e3, "pitch_mm": t.p * 1e3, "threads_per_inch": t.inch.then(|| (0.0254 / t.p).round()), "stress_area_mm2": t.area() * 1e6, "stress_area_in2": t.area() / 0.0254 / 0.0254})
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let (mut as_js, mut grades, mut want) = (false, false, vec![]);
    for a in argv {
        match a.as_str() {
            "--help" => return (format!("{USAGE}\n"), String::new(), 0),
            "--json" => as_js = true,
            "--grades" => grades = true,
            w if w.starts_with("--") => return bad(format!("threads has no {}\n{USAGE}", w.chars().take(40).collect::<String>())),
            w => want.push(w),
        }
    }
    if grades {
        return if want.is_empty() { strengths(as_js) } else { bad(format!("--grades takes no thread\n{USAGE}")) };
    }
    let want = want.join(" ");
    let found: Vec<Thread> = match want.trim().to_lowercase().as_str() {
        "" => all(),
        "metric" => all().into_iter().filter(|t| !t.inch).collect(),
        "unc" => all().into_iter().filter(|t| t.inch && !t.fine).collect(),
        "unf" => all().into_iter().filter(|t| t.inch && t.fine).collect(),
        _ => called(&want).and_then(listed).into_iter().collect(),
    };
    if found.is_empty() {
        return bad(format!("\"{}\" is not a listed thread. Metric threads are listed from M1.6 to M30, UNC and UNF from No. 4 to 1 in. For a different one select \"{OWN}\" in the sheet.\n{USAGE}", want.chars().take(40).collect::<String>()));
    }
    if as_js {
        return (format!("{:#}\n", json!({"threads": found.iter().map(as_json).collect::<Vec<_>>(), "from": FROM})), String::new(), 0);
    }
    let mut out = format!("{:<16}{:>12}{:>10}{:>10}{:>14}{:>14}\n", "Thread", "Diameter mm", "Pitch mm", "Per inch", "Area mm²", "Area in²");
    for t in &found {
        let per = if t.inch { number((0.0254 / t.p).round()) } else { "-".into() };
        let _ = writeln!(out, "{:<16}{:>12}{:>10}{per:>10}{:>14}{:>14}", t.name, number(t.d * 1e3), number(t.p * 1e3), number(t.area() * 1e6), number(t.area() / 0.0254 / 0.0254));
    }
    let _ = writeln!(out, "\n{FROM}");
    (out, String::new(), 0)
}

fn strengths(as_js: bool) -> (String, String, i32) {
    let note = "Property classes: ISO 898-1, and SCI AD 342 for A2-70 and A4-80. The grades are the least values of the usual tables, from memory and not from the standard. Compare them with the certificate of the bolts.";
    if as_js {
        let classes: Vec<Value> = CLASSES.iter().map(|c| json!({"name": c.0, "proof_mpa": c.1, "yield_mpa": c.2})).collect();
        let grades: Vec<Value> = GRADES.iter().flat_map(|g| g.ranges().map(|[a, b, p, y, u]| json!({"name": g.name, "over_in": a, "up_to_in": b, "proof_ksi": p, "yield_ksi": y, "tensile_ksi": u, "coarse_threads_only": g.coarse_only()})).collect::<Vec<_>>()).collect();
        return (format!("{:#}\n", json!({"classes": classes, "grades": grades, "from": note})), String::new(), 0);
    }
    let mut out = format!("{:<26}{:<18}{:>8}{:>8}{:>9}\n", "Class or grade", "Diameter", "Proof", "Yield", "Tensile");
    for c in &CLASSES {
        let _ = writeln!(out, "{:<26}{:<18}{:>8}{:>8}{:>9}", c.0, "in MPa", number(c.1), number(c.2), "");
    }
    for g in &GRADES {
        for [a, b, p, y, u] in g.ranges() {
            let _ = writeln!(out, "{:<26}{:<18}{:>8}{:>8}{:>9}", g.name, format!("{} to {} in, ksi", number(a), number(b)), number(p), number(y), number(u));
        }
    }
    let _ = writeln!(out, "\nClass 8.8 over 16 mm has 600 and 660 MPa. {note}");
    (out, String::new(), 0)
}
