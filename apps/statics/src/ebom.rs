//! Row 106: an engineering BOM against the manufacturing BOM, for each variant: `statics ebom-mbom EBOM.csv MBOM.csv`.
//! The two may be built up differently (other sub-assemblies): what is compared is the number of each part that has no
//! parts of its own, in one product. A row of the manufacturing BOM with use `process` (glue, grease) is told and is not
//! a difference.

use std::collections::BTreeSet;

use quarter_units::number;

use crate::bomtree::{self, Row};
use crate::job::{read_text, Job};
use crate::verdict::{self, Check};

pub fn compare(e: &[Row], m: &[Row]) -> Job {
    let mut j = Job::new("Engineering BOM against manufacturing BOM");
    let variants: BTreeSet<String> = e.iter().chain(m).flat_map(|r| r.variants.clone()).collect();
    let list: Vec<Option<&str>> = if variants.is_empty() { vec![None] } else { variants.iter().map(|v| Some(v.as_str())).chain((variants.len() == 1).then_some(Some(""))).collect() };
    for v in list {
        let tag = v.map_or(String::new(), |v| format!("variant {}: ", if v.is_empty() { "none" } else { v }));
        let (a, b) = (bomtree::leaves(e, v), bomtree::leaves(m, v));
        let mut wrong = 0;
        for part in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            match (a.get(part), b.get(part)) {
                (Some(x), Some(y)) if (x.0 - y.0).abs() <= 1e-9 * x.0 => {}
                (Some(x), Some(y)) => {
                    wrong += 1;
                    j.lines.push(format!("{tag}{part}: {} in engineering, {} in manufacturing", number(x.0), number(y.0)));
                }
                (Some(x), None) => {
                    wrong += 1;
                    j.lines.push(format!("{tag}{part}: {} in engineering, missing in manufacturing", number(x.0)));
                }
                (None, Some(y)) if y.1 => j.lines.push(format!("{tag}{part}: {} added in manufacturing as a process item", number(y.0))),
                (None, Some(y)) => {
                    wrong += 1;
                    j.lines.push(format!("{tag}{part}: {} in manufacturing, not in engineering", number(y.0)));
                }
                (None, None) => {}
            }
        }
        j.value(format!("{tag}parts compared"), a.len() as f64, "");
        j.value(format!("{tag}differences"), wrong as f64, "");
        j.checks.push(Check::with_margin(format!("{tag}manufacturing holds the engineering parts"), -(wrong as f64), 1., "", format!("{wrong} part(s) differ")));
    }
    j.notes.push("Quantities are multiplied down the levels. Two or more variants are taken to be every build; with one, the build without it is compared too. Part numbers are matched letter for letter; revisions are part of the number only if you write them so.".into());
    j
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [a, b] = files[..] else { return verdict::bad("usage: statics ebom-mbom EBOM.csv MBOM.csv [--json]".into()) };
    let open = |f: &str| read_text(f).and_then(|t| bomtree::read(&t).map_err(|e| format!("{f}: {e}")));
    match (open(a), open(b)) {
        (Ok(a), Ok(b)) => compare(&a, &b).out(js),
        (Err(e), _) | (_, Err(e)) => verdict::bad(e),
    }
}
