//! One part in many sizes, and several parts that take their sizes from one layout.
//!
//! A table of sizes gives the values of a part a new worth, a row for each configuration:
//!
//! ```text
//! configuration,wide,hole
//! small,40 mm,4 mm
//! large,80 mm,6 mm
//! end of the sizes
//! ```
//! A layout is a part file whose sketch says where things are. A value of another part that is written as `"layout"` takes its worth from the layout by its name: the values of the layout itself, and of
//! its sketches `NAME_x` and `NAME_y` of a point, `NAME_r` of a circle or an arc, and `NAME_long` of a line. So a change of the layout moves every part that was drawn on it.

use crate::sketch::Item;
use crate::{Doc, length, plain, solve, worked};
use quarter_units::Kind;

pub type Sizes = Vec<(String, String)>;

/// What a value says that is taken from the layout.
pub const FROM_LAYOUT: &str = "layout";
const END: &str = "end of the sizes";

/// The part with other worths for some of its values. A name that it does not have is refused: it would change nothing.
pub fn with(doc: &Doc, sizes: &[(String, String)]) -> Result<Doc, String> {
    let mut d = doc.clone();
    for (n, to) in sizes {
        d.values.iter_mut().find(|v| v.0 == *n).ok_or_else(|| format!("The part has no value called {n}."))?.1 = to.clone();
    }
    if let Some((n, Err(e))) = worked(&d.values).into_iter().find(|v| v.1.is_err()) {
        return Err(format!("The value {n}: {e}"));
    }
    Ok(d)
}

/// The configurations of a table: each with its name and its sizes.
pub fn table(text: &str) -> Result<Vec<(String, Sizes)>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
    let (_, head) = lines.next().ok_or("The table of sizes is empty.")?;
    if text.contains('"') {
        return Err("The table of sizes has quotes, which are not read here. Write the cells without them.".into());
    }
    let by = if head.contains(';') { ';' } else { ',' };
    let cells = |l: &str| l.split(by).map(|c| c.trim().to_string()).collect::<Vec<_>>();
    let head = cells(head);
    if head[0] != "configuration" || head.len() < 2 || head.iter().any(String::is_empty) || (1..head.len()).any(|i| head[..i].contains(&head[i])) {
        return Err("The table of sizes begins with the heading configuration and then the name of a value for each column, each once.".into());
    }
    let mut out: Vec<(String, Sizes)> = vec![];
    let mut whole = false;
    for (n, l) in lines {
        if whole {
            return Err(format!("line {n}: something stands after the end of the sizes."));
        }
        if l == END {
            whole = true;
            continue;
        }
        let c = cells(l);
        if c.len() != head.len() || c.iter().any(String::is_empty) {
            return Err(format!("line {n}: {} cells are needed and none may be blank.", head.len()));
        }
        // The name becomes the name of a file.
        if !c[0].chars().all(|x| x.is_alphanumeric() || "-_ ".contains(x)) || out.iter().any(|o| o.0.eq_ignore_ascii_case(&c[0])) {
            return Err(format!("line {n}: the configuration \"{}\" is there twice, or has a sign in its name that a file cannot have.", c[0]));
        }
        out.push((c[0].clone(), head[1..].iter().cloned().zip(c[1..].iter().cloned()).collect()));
    }
    if !whole {
        return Err(format!("The table does not end with the line \"{END}\", so it may be cut."));
    }
    if out.is_empty() { Err("The table of sizes has no configuration.".into()) } else { Ok(out) }
}

/// Everything that a layout gives, by name.
pub fn given(layout: &Doc) -> Result<Sizes, String> {
    let values = worked(&layout.values);
    let mut out: Sizes = vec![];
    let mm = |v: f64| format!("{v} mm");
    for (n, v) in &values {
        let (v, k) = v.as_ref().map_err(|e| format!("The value {n} of the layout: {e}"))?;
        out.push((n.clone(), if *k == Kind::LENGTH { mm(v * 1e3) } else { v.to_string() }));
    }
    let (size, number) = (|t: &str| length(t, &values), |t: &str| plain(t, &values));
    for s in layout.steps.iter().filter(|s| !s.off) {
        let Some(sketch) = s.make.sketch() else { continue };
        let at = solve::solve(sketch, &size, &number).map_err(|w| format!("The layout, {}: {}", s.name, w.why))?;
        // A layout that can still move would give another place each time that it is touched.
        if at.free > 0 {
            return Err(format!("The layout, {}: {} sizes are still free ({}). Fix them, or its parts would not stay where they are.", s.name, at.free, at.loose.join(", ")));
        }
        for i in &sketch.items {
            let mut give = |what: &str, v: f64| out.push((format!("{}_{what}", i.id()), mm((v * 1e9).round() / 1e9)));
            match i {
                Item::Point { name, .. } => {
                    let p = at.points[name];
                    give("x", p[0]);
                    give("y", p[1]);
                }
                Item::Line { ends, .. } => {
                    let (a, b) = (at.points[&ends[0]], at.points[&ends[1]]);
                    give("long", (a[0] - b[0]).hypot(a[1] - b[1]));
                }
                Item::Circle { name, .. } | Item::Arc { name, .. } => give("r", at.radius[name]),
                Item::Rule { .. } => {}
            }
        }
    }
    if let Some(i) = (1..out.len()).find(|i| out[..*i].iter().any(|o| o.0 == out[*i].0)) {
        return Err(format!("The layout gives {} twice. Give its points and values names of their own.", out[i].0));
    }
    Ok(out)
}

/// The part with every value that says `"layout"` taken from there.
pub fn on_layout(doc: &Doc, layout: &Doc) -> Result<Doc, String> {
    let has = given(layout)?;
    let mut sizes = vec![];
    for (n, _) in doc.values.iter().filter(|v| v.1.trim() == FROM_LAYOUT) {
        sizes.push(has.iter().find(|h| h.0 == *n).cloned().ok_or_else(|| format!("The layout has no {n}. It has {}.", has.iter().map(|h| h.0.as_str()).collect::<Vec<_>>().join(", ")))?);
    }
    if sizes.is_empty() {
        return Err("No value of the part says \"layout\", so the layout drives nothing of it.".into());
    }
    with(doc, &sizes)
}
