//! Row 14: a cast or moulded part against its rules: draft, undercuts, the parting line, walls and ribs:
//! `statics mould PART.step --pull "0 0 1" --draft "1 deg" --wall "1.5 mm to 3 mm" [--rib "find 4" | --rib "1.2 mm high 8 mm"]... [--rib-rule "0.6 thick 3 high" --nominal "2.5 mm"] [--json]`.
//!
//! The pull is the way in which the two halves of the mould part. Every face needs the draft against it, and has to be free to leave with one of the halves. The thinnest wall is measured straight in from
//! places on every face, and the thickest place by the largest ball that fits, so that a lump where walls meet counts. A rib is typed as it stands on the drawing, or `--rib find` measures those with flat sides in the part itself (`ribs.rs`). Its rule is a part of the nominal wall: as thick as, and as high as. All limits are yours, from the moulder or the foundry.

use quarter_units::{number, Kind};

use crate::facets::{dot, lots, told, unit, Part, TURN};
use crate::job::Job;
use crate::margins::Say;
use crate::ribs;
use crate::shop::{degrees, fail, pass};
use crate::verdict::{bad, plain_number, quantity, Check};

const USAGE: &str = "usage: statics mould PART.step|stl --pull \"0 0 1\" --draft \"1 deg\" --wall \"1.5 mm to 3 mm\" [--rib \"find 4\" | --rib \"1.2 mm high 8 mm\"]... [--rib-rule \"0.6 thick 3 high\" --nominal \"2.5 mm\"] [--json]";

struct Ask {
    pull: [f64; 3],
    draft: f64,
    wall: (f64, f64),
    /// Thick and high.
    ribs: Vec<(f64, f64)>,
    /// The ribs are looked for in the part, and how many the person says it has.
    find: Option<Option<usize>>,
    rule: Option<(f64, f64)>,
    nominal: Option<f64>,
}

fn work(part: &Part, a: &Ask, name: &str) -> Job {
    let mut j = Job::new(format!("Cast or moulded part {name}"));
    let n = part.tri.len();
    // The angle between a face and the pull: over 0 it leaves with the half on the side of the pull, under 0 with the other.
    let lean: Vec<f64> = part.normal.iter().map(|m| dot(*m, a.pull).clamp(-1., 1.).asin() * TURN).collect();
    let real: Vec<usize> = (0..n).filter(|i| part.area[*i] > 0.).collect();
    // The numbers of a mesh are single precision, so a hundredth of a degree is let go.
    let steep: Vec<usize> = real.iter().copied().filter(|i| lean[*i].abs() < a.draft - 0.01).collect();
    let least = real.iter().map(|i| lean[*i].abs()).fold(90., f64::min);
    j.value("least draft", least, "deg");
    let say = "draft of every face";
    j.checks.push(if steep.is_empty() {
        pass(say, format!("{} deg or more against {} deg", number(least), number(a.draft)))
    } else {
        let l = lots(part, &steep);
        fail(say, format!("{} place(s) with less than {} deg, {} mm² in all; the first at {}", l.len(), number(a.draft), number(l.iter().map(|l| l.0).sum()), told(l[0].1)))
    });
    // A face leaves when nothing stands before it on its own side.
    let caught: Vec<usize> = real.iter().copied().filter(|i| lean[*i].abs() > 0.01).filter(|i| {
        let way = if lean[*i] > 0. { a.pull } else { a.pull.map(|v| -v) };
        part.places(*i).iter().any(|p| part.next(*p, way).is_some())
    }).collect();
    let say = "no undercut";
    j.checks.push(if caught.is_empty() {
        if real.iter().any(|i| lean[*i].abs() <= 0.01) { Check::not_checked(say, "a face stands straight along the pull, and what it slides past was not looked at. Give it draft first.") } else { pass(say, "every face is free to leave with one of the two halves") }
    } else {
        let l = lots(part, &caught);
        fail(say, format!("{} place(s), {} mm² in all, are held by the part itself; the first at {}. They need a slide or a core", l.len(), number(l.iter().map(|l| l.0).sum()), told(l[0].1)))
    });
    // The halves part where a face of the one meets a face of the other from the outside.
    let line: Vec<f64> = part.edges().into_iter().filter(|e| (lean[e.0] > 0.01) != (lean[e.1] > 0.01) && lean[e.0].abs() > 0.01 && lean[e.1].abs() > 0.01 && !part.inner(e.0, e.1, e.2)).flat_map(|e| [dot(e.2, a.pull), dot(e.3, a.pull)]).collect();
    let (lo, hi) = line.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
    if line.is_empty() {
        j.checks.push(Check::not_checked("parting line", "no edge divides the two halves: straight faces lie between them."));
    } else {
        j.value("parting line, lowest along the pull", lo, "mm");
        j.value("parting line, highest along the pull", hi, "mm");
        j.checks.push(pass("parting line", if hi - lo < part.size * 1e-4 { format!("flat, at {} mm along the pull", number(hi)) } else { format!("not flat: it goes from {} to {} mm along the pull, so the mould is stepped or curved there", number(lo), number(hi)) }));
    }
    let say = "walls";
    match part.walls() {
        None => j.checks.push(Check::not_checked(say, "no two faces stand against each other.")),
        Some((thin, thick)) => {
            j.value("thinnest wall", thin.0, "mm");
            j.value("thickest wall", thick.0, "mm");
            // A round wall is measured between flat pieces.
            let off = 2. * part.off.iter().copied().fold(0., f64::max);
            let (l, h) = a.wall;
            j.checks.push(if thin.0 < l - off - 1e-4 {
                fail(say, format!("{} mm at {}, under {} mm", number(thin.0), told(thin.1), number(l)))
            } else if thick.0 > h + off + 1e-4 {
                fail(say, format!("{} mm at {}, over {} mm: it sinks, or cools with holes in it", number(thick.0), told(thick.1), number(h)))
            } else if thin.0 < l - 1e-4 || thick.0 > h + 1e-4 {
                Check::not_checked(say, format!("{} to {} mm is at the limit, and round faces are measured to {} mm only.", number(thin.0), number(thick.0), number(off)))
            } else {
                pass(say, format!("{} to {} mm in {} to {} mm", number(thin.0), number(thick.0), number(l), number(h)))
            });
        }
    }
    match (a.ribs.is_empty(), a.rule, a.nominal) {
        (true, ..) if a.find.is_some() => {}
        (true, ..) => j.checks.push(Check::not_checked("ribs", "none was entered. Enter each with --rib, say --rib none, or have them looked for with --rib \"find 4\" when the part has 4.")),
        (false, Some((t, h)), Some(w)) => {
            for (n, r) in a.ribs.iter().enumerate().filter(|r| r.1.0 > 0.) {
                j.at_most(&format!("rib {}, thickness", n + 1), r.0, Some(t * w), "mm");
                j.at_most(&format!("rib {}, height", n + 1), r.1, Some(h * w), "mm");
            }
        }
        _ if a.ribs.iter().any(|r| r.0 > 0.) => j.checks.push(Check::not_checked("ribs", "enter --rib-rule and --nominal to hold them against.")),
        _ => {}
    }
    if a.find.is_some() {
        found(&mut j, part, a);
    }
    if j.checks.iter().all(|c| c.say == Say::Pass) {
        j.notes.push("Fit for the rules that were entered.".into());
    }
    j.notes.push("Walls are measured at the middle and near the corners of every triangle: a thin spot between them can be missed. Rounds at corners, gates, ejectors, shrinkage and the flow of the melt are not looked at.".into());
    j
}

/// The ribs that are in the part itself, each against the rule.
fn found(j: &mut Job, part: &Part, a: &Ask) {
    let (ribs, low) = ribs::find(part);
    // A web over a ledge that is about as thick as the nominal wall can be an outer wall over a flange. The shape does not say which.
    let (walls, ribs): (Vec<ribs::Rib>, Vec<ribs::Rib>) = ribs.into_iter().partition(|r| r.ledge && a.nominal.is_some_and(|w| r.thick > 0.9 * w));
    // A rib that is curved or very short is not seen, so the ones that were found are all of them only when the person says how many there are.
    j.checks.push(match a.find.flatten() {
        _ if ribs.is_empty() => Check::not_checked("ribs in the part", "no rib with two flat sides was found. Enter each with --rib, or say --rib none."),
        Some(n) if n == ribs.len() => pass("ribs in the part", format!("{n} found, as many as you typed")),
        Some(n) => Check::not_checked("ribs in the part", format!("{} found, and you typed {n}. A curved rib, and a very short one, is not found: enter it with --rib.", ribs.len())),
        None => Check::not_checked("ribs in the part", format!("{} found. A curved rib, and a very short one, is not found. When the part has {0}, say --rib \"find {0}\".", ribs.len())),
    });
    for r in &ribs {
        let name = format!("rib at {}", told(r.at));
        let (least, most) = (r.high[0], r.high[r.high.len() - 1]);
        j.value(format!("{name}, thickness"), r.thick, "mm");
        j.value(format!("{name}, height"), most, "mm");
        let (Some((t, h)), Some(w)) = (a.rule, a.nominal) else {
            j.checks.push(Check::not_checked(name, "enter --rib-rule and --nominal to hold it against."));
            continue;
        };
        j.at_most(&format!("{name}, thickness"), r.thick, Some(t * w), "mm");
        let (name, limit) = (format!("{name}, height"), h * w);
        if least <= limit && most > limit {
            j.checks.push(Check::not_checked(name, format!("it stands on two walls: {} mm over the one and {} mm over the other, against at most {} mm. Which one counts is yours to say: enter it with --rib.", number(least), number(most), number(limit))));
        } else {
            j.at_most(&name, most, Some(limit), "mm");
        }
    }
    // With as many ribs as the person counted, these are none of them.
    let counted = !ribs.is_empty() && a.find.flatten() == Some(ribs.len());
    for r in &walls {
        let size = format!("{} mm thick and {} mm high", number(r.thick), number(r.high[r.high.len() - 1]));
        if counted {
            j.lines.push(format!("Not counted as a rib, because it looks like an outer wall over a flange or an ear: {size} at {}", told(r.at)));
        } else {
            j.checks.push(Check::not_checked(format!("web at {}", told(r.at)), format!("{size}, about as thick as the nominal wall. It can be an outer wall over a flange or an ear, or a rib. If it is a rib, enter it with --rib. If it is a wall, leave it out of the number after find.")));
        }
    }
    for r in low.iter().take(10) {
        j.lines.push(format!("Not taken for a rib, because it is no higher than thick: {} mm thick and {} mm high at {}", number(r.thick), number(r.high[0]), told(r.at)));
    }
    if low.len() > 10 {
        j.lines.push(format!("and {} more like it", low.len() - 10));
    }
    j.notes.push("Ribs were looked for as webs with two flat sides that stand on a wall at both sides and are free at the far end. A curved rib, and one shorter than twice its thickness, is not found: enter it with --rib. The thickness is at the foot, over any round there.".into());
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let (mut js, mut file, mut ribs, mut opts) = (false, None::<&String>, vec![], std::collections::BTreeMap::<&str, &String>::new());
        let mut it = argv.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--json" => js = true,
                "--rib" | "--pull" | "--draft" | "--wall" | "--rib-rule" | "--nominal" => {
                    let v = it.next().ok_or_else(|| format!("{a} needs a value.\n{USAGE}"))?;
                    if a == "--rib" {
                        ribs.push(v);
                    } else if opts.insert(a, v).is_some() {
                        return Err(format!("{a} is there twice."));
                    }
                }
                f if !f.starts_with("--") && file.is_none() => file = Some(a),
                _ => return Err(USAGE.into()),
            }
        }
        let file = file.ok_or(USAGE)?;
        let need = |k: &str| opts.get(k).copied().ok_or_else(|| format!("{k} is needed.\n{USAGE}"));
        let mm = |k: &str, s: &str| -> Result<f64, String> {
            let v = quantity(k, s, Kind::LENGTH)? * 1e3;
            if v > 0. { Ok(v) } else { Err(format!("{k} has to be more than 0.")) }
        };
        let pull = unit(crate::job::three("--pull", 0, need("--pull")?)?).ok_or("--pull is 0 0 0.")?;
        let draft = degrees("--draft", 0, need("--draft")?)?;
        if !(0. ..45.).contains(&draft) {
            return Err("--draft is from 0 to under 45 deg.".into());
        }
        let (a, b) = need("--wall")?.split_once(" to ").ok_or("--wall is the least and the most, as in \"1.5 mm to 3 mm\".")?;
        let wall = (mm("--wall", a)?, mm("--wall", b)?);
        if wall.0 > wall.1 {
            return Err("--wall goes from the least to the most.".into());
        }
        let mut find = None;
        for r in ribs.iter().filter(|r| r.starts_with("find")) {
            let many = r["find".len()..].trim();
            let many = if many.is_empty() { None } else { Some(many.parse::<usize>().map_err(|_| "--rib find is followed by how many ribs the part has, as in \"find 4\".")?) };
            if find.replace(many).is_some() {
                return Err("--rib find is there twice.".into());
            }
        }
        let ribs = ribs.into_iter().filter(|r| !r.starts_with("find")).map(|r| -> Result<(f64, f64), String> {
            if r == "none" {
                return Ok((0., 0.));
            }
            let (t, h) = r.split_once(" high ").ok_or("--rib is its thickness, the word high, and its height, as in \"1.2 mm high 8 mm\".")?;
            Ok((mm("--rib", t)?, mm("--rib", h)?))
        }).collect::<Result<Vec<_>, _>>()?;
        let rule = opts.get("--rib-rule").map(|r| -> Result<(f64, f64), String> {
            let (t, h) = r.trim().strip_suffix("high").and_then(|r| r.split_once("thick")).ok_or("--rib-rule is as in \"0.6 thick 3 high\", in nominal walls.")?;
            Ok((plain_number("--rib-rule", t)?, plain_number("--rib-rule", h)?))
        }).transpose()?;
        let nominal = opts.get("--nominal").map(|n| mm("--nominal", n)).transpose()?;
        let name = crate::more_a::file_name(file);
        let bytes = quarter_report::read_file(file, crate::LARGEST_FILE).map_err(|e| format!("{file}: {e}"))?;
        let part = Part::read(&name, &bytes).map_err(|e| format!("{name}: {e}"))?;
        Ok(work(&part, &Ask { pull, draft, wall, ribs, find, rule, nominal }, &name).out(js))
    };
    done().unwrap_or_else(bad)
}
