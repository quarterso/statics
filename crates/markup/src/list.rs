//! The marks of a drawing as a list: CSV for a spreadsheet, and lines for a person.

use crate::{Mark, Marks};

/// One cell. A text that a spreadsheet would work out as a formula gets a ' in front, because a drawing and its marks
/// come from other people too. A plain size such as -0.1 mm stays as it is.
fn cell(t: &str) -> String {
    let first = t.trim_start().chars().next().unwrap_or(' ');
    let plain = t.trim_start().chars().skip(1).all(|c| c.is_alphanumeric() || " .,/°".contains(c));
    let t = if matches!(first, '=' | '@') || matches!(first, '+' | '-') && !plain { format!("'{t}") } else { t.to_string() };
    if t.contains([',', '"', '\n', '\r', ';']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
}

fn state(m: &Mark) -> &'static str {
    if m.done.is_some() { "done" } else { "open" }
}

/// One line for each mark, in the order they were made. Places are in percent of the page, from its left and its top.
pub fn csv(all: &Marks) -> String {
    let mut o = String::from("id,page,kind,state,text,by,date,done by,done on,left %,top %,to left %,to top %,drawing\n");
    for m in &all.marks {
        let mut c = vec![m.id.clone(), m.page.to_string(), m.shape.word().into(), state(m).into(), m.text.clone(), m.by.clone(), m.date.clone()];
        c.extend(m.done.as_ref().map_or([String::new(), String::new()], |d| [d.by.clone(), d.date.clone()]));
        let p = m.shape.places();
        c.extend((0..4).map(|i| p.get(i / 2).map_or(String::new(), |at| format!("{:.2}", at[i % 2] * 100.))));
        c.push(all.standing(m).words().into());
        o += &c.iter().map(|t| cell(t)).collect::<Vec<_>>().join(",");
        o.push('\n');
    }
    o
}

/// A list to read: what to look out for first, then the open marks by their page, then the ones that are done.
pub fn text(all: &Marks) -> String {
    let one = |t: &str| t.split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    all.warnings().iter().for_each(|w| o += &format!("{}\n", one(w)));
    let open = all.marks.iter().filter(|m| m.done.is_none()).count();
    o += &format!("{open} open, {} done\n", all.marks.len() - open);
    let mut v: Vec<_> = all.marks.iter().collect();
    v.sort_by_key(|m| (m.done.is_some(), m.page));
    for m in v {
        let at = m.shape.places()[0];
        o += &format!("{}  page {}  {:<5}  {:<4}  {:>3.0} %, {:>3.0} %  {}  ({}, {}", m.id, m.page, m.shape.word(), state(m), at[0] * 100., at[1] * 100., one(&m.text), one(&m.by), m.date);
        if let Some(d) = &m.done {
            o += &format!("; done by {}, {}", one(&d.by), d.date);
        }
        o += if all.standing(m) == crate::Standing::OtherVersion { ")  put on another version\n" } else { ")\n" };
    }
    o
}
