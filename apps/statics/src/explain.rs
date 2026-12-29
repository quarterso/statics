//! What changed between two versions of a file of Statics': what Kernel and Hub show, asked through `--explain`.
#![allow(unused_imports)]

use std::path::Path;

use quarter_explain::{Line, Parts, Sort, count, headline, line, num, plain, with_unit};
use quarter_link::Kind;

/// A file's text, without the mark at its start. A file that is no UTF-8 is not compared.
fn text(b: &[u8]) -> Result<String, Parts> {
    String::from_utf8(b.to_vec()).map(|s| s.trim_start_matches('\u{feff}').to_string()).map_err(|_| Parts::no("it is not plain UTF-8 text"))
}

macro_rules! both {
    ($a:expr, $b:expr) => {
        match (text($a), text($b)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(p), _) | (_, Err(p)) => return Some(p),
        }
    };
}

/// Statics' engine for [`quarter_explain::serve`].
pub fn parts(kind: Kind, path: &Path, before: &[u8], after: &[u8]) -> Option<Parts> {
    Some(match kind {
        Kind::Solid => solid(path, before, after),
        Kind::Model => { let (a, b) = both!(before, after); model(path, &a, &b) }
        Kind::Drawn => { let (a, b) = both!(before, after); drawn(&a, &b) }
        Kind::MachineParts => { let (a, b) = both!(before, after); machine_parts(&a, &b) }
        _ => return None,
    })
}

// ---------- Statics


/// A STEP file: its surfaces, and what it says of its parts. When the surfaces cannot be read, only the second.
fn model(path: &Path, a: &str, b: &str) -> Parts {
    let said = model_words(a, b);
    let shape = solid(path, a.as_bytes(), b.as_bytes());
    if shape.refused.is_some() || said.refused.is_some() {
        return said;
    }
    let parts: Vec<Line> = said.lines.into_iter().filter(|l| l.sort != Sort::Look).collect();
    let headline = if parts.is_empty() { shape.headline } else if shape.lines.is_empty() { said.headline } else { format!("{}. {}", said.headline, shape.headline) };
    Parts { headline, lines: parts.into_iter().chain(shape.lines).collect(), not_checked: shape.not_checked, refused: None }
}

fn model_words(a: &str, b: &str) -> Parts {
    let r = crate::step::compare("before", a, "after", b);
    if let Some(e) = r.error {
        return Parts::no(e.message);
    }
    let part = |p: &crate::step::Part| if p.name.is_empty() || p.name == p.id { p.id.clone() } else { format!("{} ({})", p.name, p.id) };
    let mut lines: Vec<Line> = r.parts.changed.iter().map(|c| line(Sort::Changed, &c.id, c.field.replace('_', " "), plain(&c.a), plain(&c.b))).collect();
    lines.extend(r.parts.added.iter().map(|p| line(Sort::Added, part(p), "part", "", p.versions.join(", "))));
    lines.extend(r.parts.removed.iter().map(|p| line(Sort::Removed, part(p), "part", p.versions.join(", "), "")));
    lines.extend(r.header.iter().map(|h| line(Sort::Look, "The file", h.field.replace('_', " "), plain(&h.a), plain(&h.b))));
    lines.extend(r.entities.changed.iter().take(12).map(|e| line(Sort::Look, e.entity.replace('_', " ").to_lowercase(), "how many", e.a.to_string(), e.b.to_string())));
    let parts = r.parts.changed.len() + r.parts.added.len() + r.parts.removed.len();
    let otherwise = if r.entities.changed.is_empty() { "The same parts and the same number of shapes" } else { "The same parts, made of other shapes" };
    Parts {
        headline: headline(&[(r.parts.changed.len(), "change to a part", "changes to parts"), (r.parts.added.len(), "part added", "parts added"), (r.parts.removed.len(), "part removed", "parts removed")], otherwise),
        lines,
        not_checked: r.warnings.into_iter().chain(std::iter::once(if parts == 0 { "Where surfaces and holes are was not checked. A hole that moved does not show here.".to_string() } else { "Where surfaces and holes are was not checked.".to_string() })).chain(r.not_checked.into_iter().filter(|n| n != crate::step::GEOMETRY_NOT_CHECKED)).collect(),
        refused: None,
    }
}

fn machine_parts(a: &str, b: &str) -> Parts {
    let r = crate::bom::compare("before", a, "after", b, crate::bom::Options { sum_duplicates: true });
    if let Some(e) = r.report.error {
        return Parts::no(e.message);
    }
    let key = |v: &serde_json::Value| plain(&v["key"][0]);
    let row = |v: &serde_json::Value| ["revision", "quantity", "material", "description"].iter().map(|f| plain(&v["row"][*f])).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let mut lines: Vec<Line> = r.report.changed.iter().map(|c| line(Sort::Changed, key(c), plain(&c["column"]).replace('_', " "), plain(&c["a"]), plain(&c["b"]))).collect();
    lines.extend(r.report.added.iter().map(|p| line(Sort::Added, key(p), "", "", row(p))));
    lines.extend(r.report.removed.iter().map(|p| line(Sort::Removed, key(p), "", row(p), "")));
    lines.extend(r.warnings.iter().map(|w| line(Sort::Look, w.part_number.clone().unwrap_or_default(), w.message.clone(), "", "")));
    Parts {
        headline: headline(&[(r.report.changed.len(), "change to a part", "changes to parts"), (r.report.added.len(), "part added", "parts added"), (r.report.removed.len(), "part removed", "parts removed")], "The same parts. Only the layout of the file changed"),
        lines,
        not_checked: r.not_checked,
        refused: None,
    }
}

/// A part drawn in Statics: its values and its steps. The shape itself is made there, and not here.
fn drawn(a: &str, b: &str) -> Parts {
    let (a, b) = match (quarter_part::Doc::read(a), quarter_part::Doc::read(b)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return Parts::no(e.trim_end_matches('.').to_string()),
    };
    let lines: Vec<Line> = quarter_part::changes(&a, &b).into_iter().map(|c| line(if c.before.is_empty() { Sort::Added } else if c.after.is_empty() { Sort::Removed } else { Sort::Changed }, c.what, "", c.before, c.after)).collect();
    Parts {
        headline: match lines.as_slice() {
            [] => "The same part, written another way".into(),
            [l] => format!("{}: {}", l.what, [l.before.as_str(), l.after.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" to ")),
            all => format!("{} changes to its sizes and steps", all.len()),
        },
        lines,
        not_checked: vec!["What this does to its weight and its fit shows when it is opened in Statics.".into()],
        refused: None,
    }
}

fn solid(path: &Path, a: &[u8], b: &[u8]) -> Parts {
    use quarter_solid::{Shape, Size, compare, read};
    let name = path.to_string_lossy();
    let (a, b) = match (read(&name, a), read(&name, b)) {
        (Ok(a), Ok(b)) => (Shape::new(a), Shape::new(b)),
        (Err(e), _) | (_, Err(e)) => return Parts::no(e.trim_end_matches('.').to_string()),
    };
    let d = compare(&a, &b);
    let mut not_checked = vec![format!("Surfaces closer than {} count as the same.", quarter_solid::compare::mm(d.fine as f64))];
    if b.model.size == Size::Assumed {
        not_checked.push("The file has no unit. It is taken for millimetres.".into());
    }
    for (which, m) in [("before", &a.model), ("after", &b.model)] {
        if m.missing > 0 {
            not_checked.push(format!("{} of the file {which} could not be read, so its sizes may be off.", count(m.missing, "face", "faces")));
        }
    }
    let first = d.lines.first().map(|l| format!("{}: {} to {}", l.what, l.before, l.after));
    Parts {
        headline: match (first, d.same()) {
            (_, true) => "The same shape. Only how it is written changed".into(),
            (Some(l), _) => l,
            (None, _) => "Its surface changed, with the same size and volume".into(),
        },
        lines: d.lines.into_iter().map(|l| line(Sort::Changed, l.what, "", l.before, l.after)).collect(),
        not_checked,
        refused: None,
    }
}
