//! Row 96: can the part be milled and drilled: `statics machining PART.step --tool "6 mm" --reach 4 --hole-depth 5 --wall "1 mm" [--setups 2] [--json]`.
//!
//! `--tool` is the smallest end mill that you want to use, `--reach` how many of its diameters it goes deep, `--hole-depth` how many diameters a hole may be deep. The limits are yours, from your shop.
//! Looked at: which faces a tool reaches from the six ways along the axes, and from how few of them; inner corners with no round; the round of inner corners against the tool and its reach; holes; and thin walls.

use quarter_solid::{each_hole, surface, Form};
use quarter_units::{number, Kind};

use crate::facets::{along, cross, dot, lots, told, unit, Part, V};
use crate::job::Job;
use crate::shop::{fail, pass};
use crate::verdict::{bad, parse_args, quantity, Check};

const USAGE: &str = "usage: statics machining PART.step --tool \"6 mm\" --reach 4 --hole-depth 5 --wall \"1 mm\" [--setups 2] [--json]";
const WAYS: [(&str, V); 6] = [("+z", [0., 0., 1.]), ("-z", [0., 0., -1.]), ("+x", [1., 0., 0.]), ("-x", [-1., 0., 0.]), ("+y", [0., 1., 0.]), ("-y", [0., -1., 0.])];

struct Limits {
    tool: f64,
    reach: f64,
    hole: f64,
    wall: f64,
    setups: Option<f64>,
}

fn work(part: &Part, l: &Limits, name: &str) -> Job {
    let mut j = Job::new(format!("Milling and drilling of {name}"));
    let real: Vec<usize> = (0..part.tri.len()).filter(|i| part.area[*i] > 0.).collect();
    // From which ways a tool comes to each triangle. A wall along the way is cut by the side of the tool.
    let open: Vec<u8> = (0..part.tri.len()).map(|i| {
        WAYS.iter().enumerate().filter(|(_, w)| {
            let look = dot(part.normal[i], w.1);
            // The flat pieces of a round wall lean a little.
            look > -1e-3 && part.places(i).iter().all(|p| part.next(along(*p, part.normal[i], part.size * 1e-5 + part.off[i]), w.1).is_none())
        }).fold(0, |m, (k, _)| m | 1 << k)
    }).collect();
    // An inner corner with no round is cut only from a way for which one of its faces is the floor, and that reaches both. The middle of each, and those ways.
    let corners: Vec<(V, u8)> = part.edges().into_iter().filter(|e| dot(part.normal[e.0], part.normal[e.1]) < 0.9 && part.inner(e.0, e.1, e.2)).map(|e| {
        let both = open[e.0] & open[e.1];
        let floor = WAYS.iter().enumerate().filter(|(_, w)| dot(part.normal[e.0], w.1) > 1. - 1e-6 || dot(part.normal[e.1], w.1) > 1. - 1e-6).fold(0, |m, (k, _)| m | 1 << k);
        ([0, 1, 2].map(|k| (e.2[k] + e.3[k]) / 2.), both & floor)
    }).collect();
    let sharp: Vec<V> = corners.iter().filter(|c| c.1 == 0).map(|c| c.0).collect();
    let shut: Vec<usize> = real.iter().copied().filter(|i| open[*i] == 0).collect();
    let say = "every face is reached";
    if shut.is_empty() {
        // The fewest ways that together reach all.
        let best = (1u8..64).filter(|s| real.iter().all(|i| open[*i] & s != 0) && corners.iter().all(|c| c.1 == 0 || c.1 & s != 0)).min_by_key(|s| (s.count_ones(), *s));
        if let Some(s) = best {
            let ways: Vec<&str> = WAYS.iter().enumerate().filter(|(k, _)| s >> k & 1 == 1).map(|(_, w)| w.0).collect();
            j.checks.push(pass(say, format!("from {}", ways.join(", "))));
            j.value("setups", ways.len() as f64, "");
            if let Some(most) = l.setups {
                j.at_most("number of setups", ways.len() as f64, Some(most), "");
            }
        }
    } else {
        let places = lots(part, &shut);
        j.checks.push(fail(say, format!("{} place(s), {} mm² in all, are not seen straight from any of the six ways; the first at {}", places.len(), number(places.iter().map(|p| p.0).sum()), told(places[0].1))));
        if l.setups.is_some() {
            j.checks.push(Check::not_checked("number of setups", "a face is not reached at all."));
        }
    }
    let say = "inner corners have a round";
    j.checks.push(match sharp.first() {
        None => pass(say, "no inner corner that a round tool cannot cut"),
        Some(p) => fail(say, format!("{} edge(s) of inner corners are sharp, and a mill leaves its own round; the first at {}", sharp.len(), told(*p))),
    });
    // The rounds of inner corners: walls that look at their axis and do not go all the way round.
    let mut seen = vec![false; part.tri.len()];
    let mut rounds: Vec<(f64, f64, V)> = vec![];
    for i in &real {
        if seen[*i] {
            continue;
        }
        let s = surface(&part.shape, *i);
        s.faces.iter().for_each(|f| seen[*f as usize] = true);
        seen[*i] = true;
        if let Form::Round { at, across, long, hole: true, all: false, .. } = s.form {
            rounds.push((across, long, at));
        }
    }
    if !rounds.is_empty() {
        let small = rounds.iter().fold(rounds[0], |m, c| if c.0 < m.0 { *c } else { m });
        // Measured on flat pieces, so a thousandth is let go.
        j.at_least("smallest round of an inner corner, across", (small.0 * 1000.).round() / 1000., Some(l.tool), "mm");
        let deep = rounds.iter().fold(rounds[0], |m, c| if c.1 / c.0 > m.1 / m.0 { *c } else { m });
        j.at_most("deepest inner corner, in diameters of the tool that fits", (deep.1 / deep.0 * 1000.).round() / 1000., Some(l.reach), "");
        j.lines.push(format!("{} rounded inner corners; the smallest at {}, the deepest at {}", rounds.len(), told(small.2), told(deep.2)));
    }
    let holes = each_hole(&part.shape);
    if let Some(deep) = holes.iter().max_by(|a, b| (a.long / a.across).total_cmp(&(b.long / b.across))) {
        j.value("holes", holes.len() as f64, "");
        j.at_most("deepest hole, in diameters", (deep.long / deep.across * 1000.).round() / 1000., Some(l.hole), "");
        j.lines.push(format!("the deepest hole: {} mm across, {} mm deep, at {}", number(deep.across), number(deep.long), told(deep.at)));
        for h in holes.iter().filter(|h| WAYS.iter().all(|w| unit(cross(h.along, w.1)).is_some_and(|_| dot(h.along, w.1).abs() < 1. - 1e-6))) {
            j.checks.push(Check::not_checked("a hole at an angle", format!("{} mm at {} does not run along an axis: it needs a turned table.", number(h.across), told(h.at))));
        }
    }
    match part.walls() {
        None => j.checks.push(Check::not_checked("walls", "no two faces stand against each other.")),
        Some((thin, _)) => {
            j.value("thinnest wall", thin.0, "mm");
            j.at_least("walls", (thin.0 * 1000.).round() / 1000., Some(l.wall), "mm");
            j.lines.push(format!("the thinnest wall is at {}", told(thin.1)));
        }
    }
    j.notes.push("Reach is a straight look from the middle and near the corners of each triangle: the width of the tool, its holder, the clamping and slanted setups are not looked at, and a thin spot between those places can be missed. Tolerances and finish have their own limits.".into());
    j
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--tool", "--reach", "--hole-depth", "--wall", "--setups"])?;
        let mm = |k: &str| -> Result<f64, String> {
            let v = quantity(k, a.get(k).ok_or_else(|| format!("{k} is needed.\n{USAGE}"))?, Kind::LENGTH)? * 1e3;
            if v > 0. { Ok(v) } else { Err(format!("{k} has to be more than 0.")) }
        };
        let times = |k: &str| a.number(k)?.filter(|v| *v > 0.).ok_or_else(|| format!("{k} is a number of diameters, more than 0.\n{USAGE}"));
        let l = Limits { tool: mm("--tool")?, wall: mm("--wall")?, reach: times("--reach")?, hole: times("--hole-depth")?, setups: a.number("--setups")? };
        let name = crate::more_a::file_name(&a.file);
        let bytes = quarter_report::read_file(&a.file, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", a.file))?;
        let part = Part::read(&name, &bytes).map_err(|e| format!("{name}: {e}"))?;
        Ok(work(&part, &l, &name).out(a.json))
    };
    done().unwrap_or_else(bad)
}
