//! Row 49: a fit for a shaft and a bore from what it has to do. The function picks among the ten preferred hole basis
//! fits; the limits come from the same tables as `statics fit`, and the clearance you need is held against them.

use serde_json::json;

use crate::fit::{self, Need};
use crate::verdict::{self, Check};

pub const USAGE: &str = "usage: statics fit-for SIZE FUNCTION [--least MM] [--most MM] [--json]\n\
FUNCTION: loose-running, free-running, close-running, sliding, locating, keyed, tight-keyed, light-press, medium-press, heavy-press.";

/// Function, fit, what it is for, how it comes apart.
pub const CHOICES: [(&str, &str, &str, &str); 10] = [
    ("loose-running", "H11/c11", "wide tolerances, dirt, large temperature changes, rough bearing", "slides apart by hand"),
    ("free-running", "H9/d9", "high speed or heavy journal load, large temperature change; accuracy is not the point", "slides apart by hand"),
    ("close-running", "H8/f7", "accurate machines at moderate speed and journal load", "slides apart by hand"),
    ("sliding", "H7/g6", "not meant to run fast: moves and turns freely with accurate location", "slides apart by hand"),
    ("locating", "H7/h6", "snug location of parts that are stationary and can be freely taken apart", "goes together by hand"),
    ("keyed", "H7/k6", "accurate location, a compromise between clearance and interference", "needs a mallet; a key or screw carries torque"),
    ("tight-keyed", "H7/n6", "more accurate location where interference is allowed", "needs a press or a mallet; a key carries torque"),
    ("light-press", "H7/p6", "parts that need rigidity and alignment with prime accuracy, no special bore pressure", "pressed; can be taken apart with care"),
    ("medium-press", "H7/s6", "ordinary steel parts, shrink fits on light sections, cast iron", "pressed or shrunk; not meant to come apart"),
    ("heavy-press", "H7/u6", "parts that can be highly stressed, or shrink fits where heavy pressing force is impractical", "shrunk; does not come apart"),
];

fn run(argv: &[String]) -> Result<(String, i32), String> {
    let (mut js, mut words, mut least, mut most) = (false, vec![], None, None);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--least" | "--most" => {
                let v = verdict::plain_number(a, it.next().ok_or_else(|| format!("{a} needs a value in mm.\n{USAGE}"))?)?;
                let slot = if a == "--least" { &mut least } else { &mut most };
                if slot.replace(v).is_some() {
                    return Err(format!("{a} is there twice."));
                }
            }
            x if x.starts_with("--") => return Err(format!("{x} is not known.\n{USAGE}")),
            _ => words.push(a),
        }
    }
    let [size, function] = words[..] else { return Err(USAGE.into()) };
    let size = verdict::plain_number("size in mm", size)?;
    let choice = CHOICES.iter().find(|c| c.0 == function).ok_or_else(|| format!("\"{function}\" is not one of the functions.\n{USAGE}"))?;
    let (hole, shaft) = fit::classes(choice.1)?;
    let mut checks = vec![];
    let mut lines = vec![format!("{} at {} mm for {}: {}. {}.", choice.1, quarter_units::number(size), choice.0, choice.2, choice.3)];
    match fit::fit(&hole, &shaft, size) {
        Err(e) => checks.push(Check::not_checked("limits", e)),
        Ok(f) => {
            let um = |t: i32| f64::from(t) / 10_000.;
            let lim = |d: fit::Limits| format!("{:.4} to {:.4} mm", size + um(d.lower), size + um(d.upper));
            lines.push(format!("hole {hole}: {}", lim(f.hole.1)));
            lines.push(format!("shaft {shaft}: {}", lim(f.shaft.1)));
            lines.push(format!("clearance from {:.4} to {:.4} mm (below 0 is interference), a {} fit", um(f.least()), um(f.most()), f.kind()));
            if least.is_some() || most.is_some() {
                let (answer, why) = Need { least, most }.judge(&f);
                let name = "clearance needed";
                checks.push(match answer {
                    quarter_report::limits::Answer::Held => crate::shop::pass(name, "the fit lies inside it"),
                    quarter_report::limits::Answer::Crossed => crate::shop::fail(name, why),
                    _ => Check::not_checked(name, why),
                });
            } else {
                checks.push(Check::not_checked("clearance needed", "no --least and no --most were given, so the fit is offered for its function and not proven against a number."));
            }
        }
    }
    // The other preferred fits next to it, to weigh against.
    let at = CHOICES.iter().position(|c| c.0 == choice.0).unwrap_or(0);
    for i in [at.checked_sub(1), Some(at + 1)].into_iter().flatten() {
        if let Some(c) = CHOICES.get(i) {
            lines.push(format!("neighbour: {} ({}): {}", c.1, c.0, c.2));
        }
    }
    let note = "Hole basis. The choice follows the usual descriptions of the preferred fits; load, speed, material, surface and temperature of your case are yours to weigh. Press capacity is the press sum's job.";
    let code = verdict::code(&checks);
    let out = if js {
        format!("{}\n", serde_json::to_string_pretty(&json!({"function": choice.0, "fit": choice.1, "lines": lines, "checks": verdict::checks_json(&checks), "note": note})).unwrap_or_default())
    } else {
        format!("{}\n{}{note}\n", lines.join("\n"), verdict::checks_text(&checks))
    };
    Ok((out, code))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    match run(argv) {
        Ok((out, code)) => (out, String::new(), code),
        Err(e) => verdict::bad(e),
    }
}
