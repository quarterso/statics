//! Makes parts without a window, for scripts and for agents.
//!
//! ```text
//! statics-part FILE.part                      make it and say what it measures, or what is wrong
//! statics-part FILE.part OUT.step [OUT.stl]   and write it for CAD or for a printer
//! statics-part FILE.part --json               the same as data
//! statics-part FILE.part ... --layout L.part  its values that say "layout" are taken from the sketch of L.part
//! statics-part FILE.part --sizes T.csv --to FOLDER   the part in each of the sizes of a table, written as NAME.part and NAME.step
//! ```
//! What was made, but may not be as it was meant, is told: a part in loose pieces, or a hole that ended up outside.
//! Ends with 0 when every step worked, 1 when one did not, and 2 when the file cannot be read.

use crate::doc::family::on_layout;
use crate::{Built, Doc, Engine, Make, Place};
use quarter_solid::{Hole, each_hole, holes};
use quarter_solid::measure::Whole;

/// To a thousandth, as close as the triangles tell it, and never -0.
fn near(v: f64) -> f64 {
    (v * 1e3).round() / 1e3 + 0.
}

fn three(v: [f64; 3]) -> String {
    v.map(|x| near(x).to_string()).join(",")
}

/// Every hole, with its way always along and never against x, y or z.
fn each(b: &Built) -> Vec<Hole> {
    let mut all: Vec<Hole> = each_hole(&b.look).into_iter().map(|h| {
        let most = (0..3).max_by(|i, k| h.along[*i].abs().total_cmp(&h.along[*k].abs())).unwrap_or(2);
        let hundredth = |v: f64| (v * 100.).round() / 100.;
        Hole { along: h.along.map(|x| if h.along[most] < 0. { -x } else { x }), across: hundredth(h.across), long: hundredth(h.long), ..h }
    }).collect();
    all.sort_by(|a, b| a.across.total_cmp(&b.across).then(a.long.total_cmp(&b.long)).then(a.at.map(near).partial_cmp(&b.at.map(near)).unwrap_or(std::cmp::Ordering::Equal)));
    all
}

/// A direction in words: "x" or "-y", or its three numbers.
fn way(v: [f64; 3]) -> String {
    let v = v.map(near);
    (0..3).find(|i| v[*i].abs() == 1.).map_or_else(|| three(v).replace(',', ", "), |i| format!("{}{}", if v[i] < 0. { "-" } else { "" }, ["x", "y", "z"][i]))
}

/// The part in every size of the table. The table is read whole and every size worked out before anything is written.
fn family(doc: &Doc, table: &str, folder: &std::path::Path, json: bool) -> u8 {
    let all = std::fs::read_to_string(table).map_err(|e| e.to_string()).and_then(|t| crate::doc::family::table(&t)).and_then(|all| {
        all.into_iter().map(|(n, s)| crate::doc::family::with(doc, &s).map(|d| (n.clone(), Doc { name: format!("{} {n}", doc.name).trim().to_string(), ..d })).map_err(|e| format!("{n}: {e}"))).collect::<Result<Vec<_>, _>>()
    });
    let all = match all.and_then(|a| if folder.is_dir() { Ok(a) } else { Err(format!("{} is not a folder.", folder.display())) }) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{table}: {e}");
            return 2;
        }
    };
    // A file that is there may have been handed on, so it is never written over.
    if let Some(p) = all.iter().flat_map(|(n, _)| ["part", "step"].map(|e| folder.join(format!("{n}.{e}")))).find(|p| p.exists()) {
        eprintln!("{} is there already.", p.display());
        return 2;
    }
    let mut bad = false;
    let mut data = vec![];
    for (n, d) in all {
        let text = d.write();
        let (_, b) = Engine::default().build(d, true);
        let mut why: Vec<String> = b.wrong.iter().map(|w| w.1.clone()).collect();
        // A size at which a step fails gives no files, so nobody takes them for the part.
        if why.is_empty() {
            match &b.step_file {
                None => why.push("it could not be written as STEP".into()),
                Some(s) => {
                    for (e, t) in [("part", &text), ("step", s)] {
                        if let Err(x) = std::fs::write(folder.join(format!("{n}.{e}")), t) {
                            why.push(x.to_string());
                        }
                    }
                }
            }
        }
        bad |= !why.is_empty();
        let size = b.sides.map_or(b.look.sides().map(f64::from), |(lo, hi, _)| [0, 1, 2].map(|k| hi[k] - lo[k])).map(near);
        let volume = b.volume.filter(|_| why.is_empty());
        if json {
            let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "));
            data.push(format!("{{\"configuration\":{},\"size_mm\":[{}],\"volume_mm3\":{},\"wrong\":[{}]}}", q(&n), size.map(|v| v.to_string()).join(","), volume.map_or("null".into(), |v| v.to_string()), why.iter().map(|w| q(w)).collect::<Vec<_>>().join(",")));
        } else if why.is_empty() {
            println!("{n}: made, {} x {} x {} mm, {:.3} cm3{}", size[0], size[1], size[2], volume.unwrap_or(0.) / 1000., if b.notes.is_empty() { String::new() } else { format!(", with {} warnings", b.notes.len()) });
        } else {
            println!("{n}: not made: {}", why.join("; "));
        }
    }
    if json {
        println!("[{}]", data.join(","));
    }
    bad as u8
}

/// The whole command line of `statics-part`, with the words after the program's name; what it gives back is the exit code. `Statics.exe --part` runs it too:
/// the window's program holds the one copy of the geometry engine.
pub fn run(args: Vec<String>) -> u8 {
    if args.first().is_some_and(|a| a == "--version") {
        // The build: the room holds every program it hands on to the commit it was built from.
        println!("statics-part {} ({})", env!("CARGO_PKG_VERSION"), option_env!("QUARTER_COMMIT").unwrap_or("unknown"));
        return 0;
    }
    // The options that have a value are taken out first.
    let mut args = args;
    let mut take = |name: &str| -> Result<Option<String>, String> {
        let Some(i) = args.iter().position(|a| a == name) else { return Ok(None) };
        if i + 1 >= args.len() || args[i + 1].starts_with("--") {
            return Err(format!("{name} needs a value."));
        }
        args.remove(i);
        Ok(Some(args.remove(i)))
    };
    let (layout, sizes, folder) = match (take("--layout"), take("--sizes"), take("--to")) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let json = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let Some((from, to)) = files.split_first() else {
        eprintln!("usage: statics-part FILE.part [OUT.step] [OUT.stl] [--layout LAYOUT.part] [--json]\n       statics-part FILE.part --sizes TABLE.csv --to FOLDER [--json]");
        return 2;
    };
    let doc = match std::fs::read_to_string(from).map_err(|e| e.to_string()).and_then(|t| Doc::read(&t)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{from}: {e}");
            return 2;
        }
    };
    let doc = match layout.map(|l| std::fs::read_to_string(&l).map_err(|e| e.to_string()).and_then(|t| Doc::read(&t)).and_then(|l| on_layout(&doc, &l)).map_err(|e| format!("{l}: {e}"))) {
        None => doc,
        Some(Ok(d)) => d,
        Some(Err(e)) => {
            eprintln!("{e}");
            return 2;
        }
    };
    match (sizes, folder) {
        (None, None) => {}
        (Some(t), Some(f)) if to.is_empty() => return family(&doc, &t, std::path::Path::new(&f), json),
        _ => {
            eprintln!("--sizes TABLE.csv and --to FOLDER go together, with no other file.");
            return 2;
        }
    }
    let steps: Vec<String> = doc.steps.iter().map(|s| s.name.clone()).collect();
    let name = doc.name.clone();
    // Where each drawing lies, once the part is made.
    let drawn: Vec<(String, Place)> = doc.steps.iter().filter(|s| !s.off).filter_map(|s| match &s.make { Make::Pull { place, .. } | Make::Turn { place, .. } => Some((s.name.clone(), Place { on: if place.on.is_empty() { "ground".into() } else { place.on.clone() }, ..place.clone() })), _ => None }).collect();
    let (_, b) = Engine::default().build(doc, to.iter().any(|f| f.ends_with(".step") || f.ends_with(".stp")));
    let mut bad = !b.wrong.is_empty();
    for f in to {
        let out = if f.ends_with(".stl") { Ok(quarter_solid::make::stl(&b.look, &name)) } else if f.ends_with(".step") || f.ends_with(".stp") { b.step_file.clone().map(String::into_bytes).ok_or("the part could not be written as STEP".to_string()) } else { Err("it has to end with .step or .stl".into()) };
        if let Err(e) = out.and_then(|b| std::fs::write(f, b).map_err(|e| e.to_string())) {
            eprintln!("{f}: {e}");
            bad = true;
        }
    }
    // The box of the solid itself. Where it has a free surface it is only about right, and then it says so.
    let (size, exact) = b.sides.map_or((b.look.sides().map(f64::from), false), |(lo, hi, e)| ([0, 1, 2].map(|k| (hi[k] - lo[k]).max(0.)), e));
    let whole = Whole::of(&b.look);
    let at = |i: usize| steps.get(i).cloned().unwrap_or_default();
    if json {
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "));
        let num = |v: f64| if v.is_finite() { format!("{v}") } else { "null".into() };
        println!(
            "{{\"name\":{},\"size_mm\":[{}],\"size_exact\":{},\"volume_mm3\":{},\"centre_mm\":{},\"faces\":[{}],\"holes\":[{}],\"drawn_on\":[{}],\"pieces\":{},\"notes\":[{}],\"wrong\":[{}]}}",
            q(&name),
            size.map(|x| num((x * 1e9).round() / 1e9)).join(","),
            exact || b.volume.is_none(),
            b.volume.map_or("null".into(), num),
            whole.centre.map_or("null".into(), |c| format!("[{}]", c.map(num).join(","))),
            b.faces.iter().map(|f| q(f)).collect::<Vec<_>>().join(","),
            each(&b).iter().map(|h| format!("{{\"diameter_mm\":{},\"depth_mm\":{},\"at_mm\":[{}],\"axis\":[{}]{}}}", h.across, h.long, three(h.at), three(h.along), if b.closed(h) { ",\"closed\":true" } else { "" })).collect::<Vec<_>>().join(","),
            drawn.iter().filter_map(|(s, p)| b.frame(p).map(|f| format!("{{\"step\":{},\"on\":{},\"origin_mm\":[{}],\"x_direction\":[{}],\"y_direction\":[{}]}}", q(s), q(&p.on), three(f.at), three(f.x), three(f.y())))).collect::<Vec<_>>().join(","),
            b.pieces,
            b.notes.iter().map(|(i, e)| format!("{{\"step\":{},\"note\":{}}}", q(&at(*i)), q(e))).collect::<Vec<_>>().join(","),
            b.wrong.iter().map(|(i, e)| format!("{{\"step\":{},\"why\":{}}}", q(&at(*i)), q(e))).collect::<Vec<_>>().join(","),
        );
    } else {
        println!("{name}: {}", if bad { "not all of it worked" } else { "made" }.to_string() + &if b.pieces > 1 { format!(", in {} separate pieces", b.pieces) } else { String::new() } + &match b.notes.len() { 0 => String::new(), 1 => ", with 1 warning".into(), n => format!(", with {n} warnings") });
        println!("  overall    {}{:.2} x {:.2} x {:.2} mm", if exact || b.volume.is_none() { "" } else { "about " }, size[0], size[1], size[2]);
        if let Some(v) = b.volume {
            println!("  volume     {:.3} cm3", v / 1000.);
        }
        for (w, l, n) in holes(&b.look) {
            let at: Vec<String> = each(&b).iter().filter(|h| h.across == w && h.long == l).map(|h| three(h.at).replace(',', ", ") + if b.closed(h) { " (closed cavity)" } else { "" }).collect();
            println!("  holes      {n} of {w} mm, {l} mm deep, at {}", if at.len() > 6 { format!("{} and {} more", at[..5].join("; "), at.len() - 5) } else { at.join("; ") });
        }
        for (s, p) in drawn.iter().filter(|d| !["ground", "front", "right"].contains(&d.1.on.as_str())) {
            if let Some(f) = b.frame(p) {
                println!("  {s:<10} on {}: its 0, 0 is at {}, its x runs along {}, its y along {}", p.on, three(f.at).replace(',', ", "), way(f.x), way(f.y()));
            }
        }
        for (i, e) in b.notes.iter().chain(&b.wrong) {
            println!("  {}: {e}", at(*i));
        }
    }
    bad as u8
}
