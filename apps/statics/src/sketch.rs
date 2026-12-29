//! `statics sketch`: the sketch of a step, seen and changed by commands. They are the ones that the window sends, so a
//! person, a script and an agent draw the same way.

use std::path::Path;

use quarter_part::{Doc, Make, RULES_NOW};
use quarter_part::outline::{look, turned_solid};
use quarter_part::sketch::{Item, Sketch, begin, run};
use quarter_part::solve::{Solved, Wrong};
use serde_json::{Value, json};

pub const USAGE: &str = "statics sketch FILE.part STEP [\"COMMAND\" ...] [--format text]
With no command it says what is there, the degrees of freedom, and conflicting constraints.
Every command stands in quotes of its own. All of one call are done, or none.

the step
  new [cut] [on PLACE] [by SIZE|through] [lift SIZE]   first of all: makes the step, and the file if there is none.
                                  PLACE is ground, front, right, or a flat face such as Plate.top
  by SIZE   by through   lift SIZE   lift none          its height or depth, and how far it lies off its place
  value NAME = SIZE   delete value NAME                 a name for a size, to use in every size of the part
what is drawn
  add point NAME X Y              origin is there already, at 0, 0
  add line NAME FROM TO           FROM and TO are points
  add circle NAME MIDDLE RADIUS   MIDDLE is a point, RADIUS a number as drawn
  add arc NAME MIDDLE FROM TO     goes counter-clockwise from FROM to TO. The answer says how many degrees
  construction NAME               a construction line or circle, not an edge of the part. normal NAME undoes it
constraints, with add
  horizontal, vertical            LINE, or POINT POINT
  coincident                      POINT POINT, or POINT LINE|CIRCLE
  midpoint POINT LINE             symmetric POINT POINT LINE
  equal, parallel, perpendicular  LINE LINE; equal also CIRCLE CIRCLE
  tangent LINE CIRCLE             or CIRCLE CIRCLE. An arc counts as a circle
dimensions, with add, and with set to change them
  distance LINE = SIZE            or POINT POINT, or POINT LINE
  horizontal distance, vertical distance    LINE = SIZE, or POINT POINT = SIZE
  radius CIRCLE = SIZE            angle LINE LINE = DEGREES
to change
  move POINT X Y   move CIRCLE RADIUS   set distance l1 = wide / 2   delete NAME   delete distance l1

A SIZE is a number of mm, a sum, or has a unit or names in it: 40, 1/4 in, wide / 2 - 3 mm.
Exit codes: 0 solved, 1 not solved, 2 a command was refused and nothing was written.
Words of earlier versions are still read: level, upright, on, same, square, touch, middle, mirror, across, up, help, edge.
The whole file, with every kind of step, is explained in docs/guide/statics.md.
";

/// Whether a file differs from what would be written only in words of earlier versions, which are no loss.
fn same_but_words(written: &str, read: &str) -> bool {
    written.lines().count() == read.lines().count() && written.lines().zip(read.lines()).all(|(a, b)| a == b || a.starts_with("do = \"") && b.starts_with("do = \"") && b.ends_with('"') || Item::read(a).is_ok_and(|a| Item::read(b) == Ok(a)))
}

/// Whether writing the part of this text again would lose some of it: its remarks, or a layout of its own.
pub fn loses(text: &str) -> bool {
    Doc::read(text).is_ok_and(|d| {
        let (written, read) = (d.write(), text.replace("\r\n", "\n"));
        written != read && !same_but_words(&written, &read)
    })
}

/// What came of it, and whether all rules hold. Nothing is written when a command is refused, or when there is none.
pub fn go(file: &Path, step: &str, commands: &[String]) -> Result<(Value, bool), String> {
    let name = file.display();
    let begins = commands.first().is_some_and(|c| c.split_whitespace().next() == Some("new"));
    let text = match quarter_report::read_text(file, crate::LARGEST_FILE) {
        Ok(t) => t,
        Err(e) if begins && e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{name}: {e}")),
    };
    let mut doc = Doc::read(&text).map_err(|e| format!("{name}: {e}"))?;
    if text.is_empty() {
        doc.name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    }
    // A layout that is not ours, or a remark, goes when the file is written, and that is said. Words of before are no loss.
    let (written, read) = (doc.write(), text.replace("\r\n", "\n"));
    let own = text.is_empty() || written == read;
    let words = same_but_words(&written, &read);
    // A new file has the rules of now, and so has one in which nothing comes out different under them. Any other keeps saying
    // what is different until somebody has looked at it.
    if text.is_empty() || !may_differ(&doc) {
        doc.rules = RULES_NOW;
    }
    let mut rest = commands;
    if begins {
        begin(&mut doc, step, &commands[0].trim()[3..])?;
        rest = &commands[1..];
    }
    // How it was, to tell when a hole of it is none any more.
    let cut = |d: &Doc, step: &str| d.steps.iter().any(|s| s.name == step && matches!(s.make, Make::Pull { cut: true, .. } | Make::Turn { cut: true, .. }));
    let seen = |d: &Doc, step: &str, state: &Result<Solved, Wrong>| d.steps.iter().find(|s| s.name == step).and_then(|s| s.make.sketch()).zip(state.as_ref().ok()).map(|(s, at)| look(s, at, cut(d, step)));
    let before = if rest.is_empty() { None } else { run(&doc, step, &[]).ok().and_then(|s| seen(&doc, step, &s.state)) };
    let said = run(&doc, step, rest)?;
    let now = seen(&said.doc, step, &said.state);
    let mut notes = said.notes.clone();
    if let Some(now) = &now {
        notes.extend(before.iter().flat_map(|b| turned_solid(b, now, cut(&doc, step))));
        // What was said a moment ago is not said in other words too.
        let said: Vec<String> = now.told.iter().filter(|t| !(t.contains("is marked as a hole") && notes.iter().any(|n| n.split(' ').next() == t.split(' ').next()))).cloned().collect();
        notes.extend(said);
    }
    // A value is for the whole part, so every other sketch is looked at before and after too.
    if said.doc.values != doc.values {
        for s in doc.steps.iter().filter(|s| s.name != step && s.make.sketch().is_some()) {
            let (Ok(a), Ok(b)) = (run(&doc, &s.name, &[]), run(&said.doc, &s.name, &[])) else { continue };
            let mut more: Vec<String> = vec![];
            if let (Some(x), Some(y)) = (seen(&doc, &s.name, &a.state), seen(&said.doc, &s.name, &b.state)) {
                more.extend(turned_solid(&x, &y, cut(&doc, &s.name)));
                more.extend(y.open.filter(|_| x.open.is_none()));
            }
            match (&a.state, &b.state) {
                (Ok(x), Ok(y)) => more.extend(y.notes.iter().filter(|n| !x.notes.contains(n)).cloned()),
                (Ok(_), Err(w)) => more.push(format!("Not solved: {}", w.why)),
                _ => {}
            }
            notes.extend(more.into_iter().map(|n| format!("{}: {n}", s.name)));
        }
    }
    if !commands.is_empty() {
        crate::shop::replace(file, said.doc.write().as_bytes()).map_err(|e| format!("{name} was not written: {e}"))?;
        if !own && words {
            notes.push("The file used words of an earlier version. It was saved with the current ones, such as extrude and horizontal.".to_string());
        } else if !own {
            notes.push("The file had remarks or another layout. It was written in the layout of Statics, without them.".to_string());
        }
    }
    let sketch = said.doc.steps.iter().find(|s| s.name == step).and_then(|s| s.make.sketch()).map(Sketch::write).unwrap_or_default();
    let mut v = json!({ "step": step, "holds": said.state.is_ok(), "sketch": sketch.lines().collect::<Vec<_>>(), "take_back": said.back });
    if let Some(now) = &now {
        v["outline"] = json!(now.open.as_deref().unwrap_or("closed"));
        v["arc_degrees"] = now.arcs.iter().map(|(n, a)| (n.clone(), json!((a * 1e6).round() / 1e6))).collect::<serde_json::Map<_, _>>().into();
    }
    match &said.state {
        Ok(s) => {
            notes.extend(s.notes.iter().cloned());
            // So that 40 is not told as 40.00000000000001.
            let round = |v: f64| (v * 1e11).round() / 1e11 + 0.;
            let sorted = |m: Vec<(&String, Value)>| { let mut m = m; m.sort_by(|a, b| a.0.cmp(b.0)); m.into_iter().map(|(k, v)| (k.clone(), v)).collect::<serde_json::Map<_, _>>() };
            v["free_sizes"] = json!(s.free);
            v["can_move"] = json!(s.loose);
            v["says_nothing_new"] = json!(s.extra);
            v["points_mm"] = Value::Object(sorted(s.points.iter().map(|(k, p)| (k, json!(p.map(round)))).collect()));
            v["radius_mm"] = Value::Object(sorted(s.radius.iter().map(|(k, r)| (k, json!(round(*r)))).collect()));
        }
        Err(w) => {
            v["why"] = json!(w.why);
            v["to_blame"] = json!(w.rules);
        }
    }
    v["notes"] = json!(notes);
    Ok((v, said.state.is_ok()))
}

/// Whether a step of an old file could come out different under the rules of now. There is no solid here to find out, so it
/// is said too often rather than too seldom: statics-part warns only where something really is different.
fn may_differ(doc: &Doc) -> bool {
    let of = |on: &str| doc.steps.iter().find(|s| on.trim().strip_prefix(s.name.as_str()).is_some_and(|r| r.starts_with('.')));
    doc.rules < RULES_NOW && doc.steps.iter().any(|s| {
        let on = match &s.make {
            Make::Pull { place, .. } | Make::Turn { place, .. } => &place.on,
            Make::Hole { on, .. } => on,
            // The ends of a revolve have names of their own now.
            Make::Round { edges, .. } | Make::Bevel { edges, .. } => return edges.iter().any(|e| of(e).is_some_and(|o| matches!(o.make, Make::Turn { .. }))),
            _ => return false,
        };
        let moved = of(on).is_some_and(|o| matches!(&o.make, Make::Pull { cut: true, .. }) || matches!(&o.make, Make::Pull { draft, .. } if !draft.is_empty()));
        // Something may stand on that face, from whatever step.
        let face = of(on).is_some();
        moved || match &s.make { Make::Pull { through: true, place, draft, .. } => face || !place.lift.is_empty() || !draft.is_empty(), Make::Pull { both: true, draft, .. } => !draft.is_empty(), Make::Hole { .. } => face, _ => false }
    })
}

/// The same for a person to read.
pub fn text(v: &Value) -> String {
    let list = |k: &str, by: &str| v[k].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(by)).unwrap_or_default();
    let mut o = format!("{}\n", v["step"].as_str().unwrap_or_default());
    for l in v["sketch"].as_array().into_iter().flatten() {
        o += &format!("  {}\n", l.as_str().unwrap_or_default());
    }
    o += &match (v["why"].as_str(), v["free_sizes"].as_u64()) {
        (Some(w), _) => format!("not solved: {w}\n"),
        (_, Some(0)) => "fully constrained\n".to_string(),
        (_, n) => format!("underconstrained, {} {} of freedom ({})\n", n.unwrap_or_default(), if n == Some(1) { "degree" } else { "degrees" }, list("can_move", ", ")),
    };
    if let Some(l) = v["outline"].as_str() {
        o += &format!("outline: {l}\n");
    }
    for (n, a) in v["arc_degrees"].as_object().into_iter().flatten() {
        o += &format!("arc {n}: {} degrees\n", (a.as_f64().unwrap_or_default() * 100.).round() / 100.);
    }
    for (k, what) in [("says_nothing_new", "redundant constraints"), ("notes", "WARNING"), ("take_back", "undo with")] {
        let l = list(k, "; ");
        if !l.is_empty() {
            o += &format!("{what}: {l}\n");
        }
    }
    o
}
