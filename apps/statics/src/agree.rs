//! Row 105: do the drawing, the model and the parts list say the same: `statics agree DRAWING.pdf MODEL.step PARTS.csv [--json]`.
//!
//! The parts list is a BOM export with a part number and a quantity. The model is counted use by use. On the drawing the table of parts is looked for: a line with the words
//! for part number and for quantity, and the lines that stand against it. A number is taken from the column whose heading is nearest, and never from anywhere else on the sheet.
//! What cannot be read on one side is Not checked, and not taken for a difference.

use std::collections::{BTreeMap, BTreeSet};

use quarter_units::Kind;

use crate::bom::{self, Field, Quantity};
use crate::job::Job;
use crate::pdf::{self, Cell, Page};
use crate::shared;
use crate::shop::{fail, pass};
use crate::step;
use crate::tab;
use crate::verdict::{bad, Check};

const USAGE: &str = "usage: statics agree DRAWING.pdf MODEL.step PARTS.csv [--json]";

/// How many, and the revision where one is told.
#[derive(Default, Clone, Debug)]
struct Said {
    count: Option<f64>,
    revision: Option<String>,
    /// The unit of a quantity that is no number of pieces, as the parts list has it.
    unit: Option<String>,
}

fn key(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}

fn word(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// The table of parts on a page, by part number. None when there is no heading for it.
fn table(p: &Page) -> Option<Result<BTreeMap<String, Said>, String>> {
    let mut rows: Vec<Vec<&Cell>> = vec![];
    for c in &p.cells {
        match rows.last_mut() {
            Some(r) if (r[0].y - c.y).abs() < 0.3 * r[0].size.max(c.size) => r.push(c),
            _ => rows.push(vec![c]),
        }
    }
    let is = |c: &Cell, names: &[&str]| names.contains(&word(&c.text).as_str());
    const NUMBER: [&str; 4] = ["partnumber", "partno", "pn", "partnr"];
    const COUNT: [&str; 3] = ["qty", "quantity", "qtyreqd"];
    let column = |r: &[&Cell], names: &[&str]| r.iter().position(|c| is(c, names));
    let at = rows.iter().position(|r| column(r, &NUMBER).is_some() && column(r, &COUNT).is_some())?;
    let head = &rows[at];
    let (pn, qty, rev) = (column(head, &NUMBER)?, column(head, &COUNT)?, column(head, &["rev", "revision"]));
    // The heading whose left, middle or right is nearest.
    let of = |c: &Cell| -> usize {
        let far = |h: &Cell| (c.x - h.x).abs().min((c.end - h.end).abs()).min((c.x + c.end - h.x - h.end).abs() / 2.);
        (0..head.len()).min_by(|a, b| far(head[*a]).total_cmp(&far(head[*b]))).unwrap_or(0)
    };
    let mut out = BTreeMap::new();
    // A list of parts grows down from its heading, or up.
    let down: Vec<usize> = (at + 1..rows.len()).collect();
    let up: Vec<usize> = (0..at).rev().collect();
    for way in [down, up] {
        for i in way {
            let cell = |k: usize| rows[i].iter().filter(|c| of(c) == k).map(|c| c.text.as_str()).collect::<Vec<_>>();
            let (n, q) = (cell(pn), cell(qty));
            // The first line that has no number of parts in its place ends the table.
            let ([n], [q]) = (&n[..], &q[..]) else { break };
            // "As required" is a line of the list without a number.
            let count = q.trim().parse::<f64>().ok();
            if count.is_none() && !["AR", "A/R", "REF"].contains(&q.trim().to_uppercase().as_str()) {
                break;
            }
            let revision = rev.map(|r| cell(r).join(" ")).filter(|r| !r.is_empty());
            if out.insert(key(n), Said { count, revision, unit: None }).is_some() {
                return Some(Err(format!("the table on the drawing has {n} twice")));
            }
        }
    }
    Some(if out.is_empty() { Err("the table on the drawing has a heading and no line that can be read".into()) } else { Ok(out) })
}

/// The parts of the model with their number of uses, assemblies in it too, and the one at the top.
fn model(bytes: &[u8]) -> Result<(BTreeMap<String, Said>, BTreeSet<String>), String> {
    let text = String::from_utf8_lossy(bytes);
    let file = step::parse(&text).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let uses = quarter_solid::read_step(bytes).1?;
    let mut count: BTreeMap<String, f64> = BTreeMap::new();
    let mut top = BTreeSet::new();
    let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
    for u in &uses.uses {
        *count.entry(u.part.clone()).or_default() += 1.;
        for (i, a) in u.above.iter().enumerate() {
            if i == 0 {
                top.insert(key(&a.1));
            } else if u.path.len() > i && seen.insert(u.path[..=i].to_vec()) {
                *count.entry(a.1.clone()).or_default() += 1.;
            }
        }
    }
    let mut out: BTreeMap<String, Said> = BTreeMap::new();
    for (name, n) in count {
        // The number of a part is its id, or its name in files that leave the id out.
        let mine: Vec<&step::Part> = file.parts.iter().filter(|p| p.name == name || p.id == name).collect();
        if mine.len() > 1 {
            return Err(format!("two products of the model are named {name}, so they cannot be told apart"));
        }
        let id = mine.first().map(|p| p.id.as_str()).filter(|i| !i.trim().is_empty()).unwrap_or(&name);
        let revision = mine.first().and_then(|p| match &p.versions[..] { [v] if !v.trim().is_empty() => Some(v.trim().to_string()), _ => None });
        let s = Said { count: Some(n), revision, unit: None };
        if out.insert(key(id), s).is_some() {
            return Err(format!("two products of the model have the number {id}"));
        }
    }
    Ok((out, top))
}

fn list(text: &str) -> Result<BTreeMap<String, Said>, String> {
    let b = bom::read(text, "PARTS.csv", bom::Options::default()).map_err(|e| e.message)?;
    if b.columns.key() != Field::PartNumber || !b.columns.has(Field::Quantity) {
        return Err("the parts list needs a part number and a quantity.".into());
    }
    if !b.no_part_number.is_empty() {
        return Err(format!("line {} of the parts list has no part number.", b.no_part_number[0]));
    }
    // A column named only "unit" that stands right after the mass says the unit of the mass, as in `footprint`.
    let after_mass = b.columns.index.get(&Field::Unit).and_then(|u| u.checked_sub(1)).and_then(|i| b.columns.headers.get(i)).is_some_and(|h| ["mass", "weight", "unitmass", "unitweight"].contains(&word(tab::split(h).map_or(h.as_str(), |s| s.0)).as_str()));
    let of_mass = |u: &str| after_mass && shared::unit_word(u).is_some_and(|w| w.1 == Kind::MASS);
    Ok(b.lines.iter().map(|(n, l)| {
        let said = l.get(Field::Quantity).and_then(|q| Quantity::parse_in(q, b.decimal_comma));
        // 2 lb of a part, in the cell or by a unit column, is not two pieces: the model and the drawing count pieces.
        // Lines of one part that say EA, PCS or nothing all count pieces, so each of their cells is looked at.
        let cells: Vec<&str> = l.mixed.get(&Field::Unit).map_or_else(|| vec![l.get(Field::Unit).unwrap_or("")], |all| all.iter().map(String::as_str).collect());
        let own = said.as_ref().map_or("", |q| q.unit.as_str());
        let unit = std::iter::once(own).chain(cells.into_iter().filter(|u| !of_mass(u))).find(|u| !shared::pieces(u)).map(|u| u.trim().to_string());
        let count = said.filter(|_| unit.is_none()).map(|q| q.value);
        (key(n), Said { count, unit, revision: l.get(Field::Revision).map(|r| r.trim().to_string()).filter(|r| !r.is_empty() && r != "-") })
    }).collect())
}

pub fn work(drawing: &[u8], step: &[u8], parts: &str) -> Result<Job, String> {
    let pages = pdf::read(drawing).map_err(|e| format!("the drawing: {e}"))?;
    let (model, top) = model(step).map_err(|e| format!("the model: {e}"))?;
    let list = list(parts)?;
    let mut j = Job::new("Drawing, model and parts list");
    let found: Vec<_> = pages.iter().filter_map(table).collect();
    let name = "a table of parts on the drawing";
    let sheet = match &found[..] {
        [Ok(t)] => {
            j.checks.push(pass(name, format!("{} lines", t.len())));
            Some(t)
        }
        [Err(e)] => {
            j.checks.push(Check::not_checked(name, format!("{e}.")));
            None
        }
        [] => {
            j.checks.push(Check::not_checked(name, if pages.iter().any(|p| p.unread > 0 || p.pictures > 0 || p.cells.is_empty()) { "none was found, and not all of the drawing could be read." } else { "no line of the drawing has both a part number and a quantity as headings." }));
            None
        }
        _ => {
            j.checks.push(Check::not_checked(name, "more than one table was found, and it is not clear which one is the list."));
            None
        }
    };
    let all: BTreeSet<&String> = list.keys().chain(model.keys()).chain(sheet.iter().flat_map(|t| t.keys())).filter(|k| !top.contains(*k)).collect();
    j.value("parts named in any of the three", all.len() as f64, "");
    for n in all {
        let sides: Vec<(&str, Option<&Said>)> = [("parts list", Some(&list)), ("model", Some(&model)), ("drawing", sheet)].into_iter().filter_map(|(s, m)| m.map(|m| (s, m.get(n)))).collect();
        let gone: Vec<&str> = sides.iter().filter(|s| s.1.is_none()).map(|s| s.0).collect();
        if !gone.is_empty() {
            j.checks.push(fail(n.clone(), format!("not in the {}", gone.join(" and the "))));
            continue;
        }
        let tell = |f: &dyn Fn(&Said) -> Option<String>| sides.iter().map(|(s, v)| format!("{s} {}", v.and_then(|v| f(v)).unwrap_or("nothing".into()))).collect::<Vec<_>>().join(", ");
        let counts: Vec<Option<f64>> = sides.iter().map(|s| s.1.and_then(|v| v.count)).collect();
        let known: Vec<f64> = counts.iter().flatten().copied().collect();
        // A revision that one side does not carry is no difference: most models have none.
        let revisions: BTreeSet<String> = sides.iter().filter_map(|s| s.1.and_then(|v| v.revision.as_ref()).map(|r| r.to_uppercase())).collect();
        let how_many = tell(&|v| v.count.map(quarter_units::number));
        j.checks.push(if known.windows(2).any(|w| (w[0] - w[1]).abs() > 1e-9) {
            fail(n.clone(), format!("other quantities: {how_many}"))
        } else if revisions.len() > 1 {
            fail(n.clone(), format!("other revisions: {}", tell(&|v| v.revision.clone())))
        } else if let Some(u) = list.get(n).and_then(|s| s.unit.as_ref()) {
            Check::not_checked(n.clone(), format!("the parts list has its quantity in {u}, not in pieces: {how_many}"))
        } else if known.len() < counts.len() {
            Check::not_checked(n.clone(), format!("a quantity cannot be read: {how_many}"))
        } else {
            pass(n.clone(), format!("{how_many}{}", revisions.first().map_or(String::new(), |r| format!("; revision {r}"))))
        });
    }
    j.notes.push("Part numbers, quantities and revisions are compared. That the shape on the drawing is the shape of the model is not. The product at the top of the model is not a line of its own list.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [drawing, model, parts] = files[..] else { return bad(USAGE.into()) };
    if files.iter().any(|f| f.starts_with("--")) {
        return bad(USAGE.into());
    }
    let open = |f: &str| quarter_report::read_file(f, crate::LARGEST_FILE).map_err(|e| format!("{f}: {e}"));
    let done = || -> Result<Job, String> { work(&open(drawing)?, &open(model)?, &String::from_utf8_lossy(&open(parts)?)) };
    match done() {
        Ok(j) => j.out(js),
        Err(e) => bad(e),
    }
}
