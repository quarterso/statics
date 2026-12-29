//! Row 212: blade frequencies against engine orders (Campbell diagram): `statics campbell FILE.campbell [--svg DRAWING.svg] [--json]`.
//!
//! ```text
//! Statics campbell 1
//! title = invented fan blade
//! mode = 1F: 0 rpm at 250 Hz; 5000 rpm at 265 Hz; 10000 rpm at 300 Hz     frequencies of your analysis or test, at two speeds or more
//! orders = 1 2 4                                                            engine orders: excitation at order x turns per second
//! running = cruise: 8000 rpm to 9500 rpm                                    each speed range where the blade may dwell
//! separation = 10 percent                                                   |blade - excitation| / excitation inside every running range
//! end of the campbell
//! ```
//! A mode frequency is a straight line between its points, so frequency over speed only rises or falls on a piece and the smallest
//! separation is at a crossing or at the end of a piece: the check is exact for those lines. A running range beyond the points of a
//! mode is Not checked.

use std::fmt::Write as _;

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, pos, qty, Book};
use crate::fieldd::write_new;
use crate::roundout::{answer, Out};
use crate::verdict::{bad, parse_args, percent, read_file, Check};

const USAGE: &str = "usage: statics campbell FILE.campbell [--svg DRAWING.svg] [--json]\n";

struct Mode {
    name: String,
    /// Turns per second and Hz.
    pts: Vec<(f64, f64)>,
}

impl Mode {
    fn at(&self, n: f64) -> Option<f64> {
        self.pts.windows(2).find(|w| n >= w[0].0 && n <= w[1].0).map(|w| w[0].1 + (w[1].1 - w[0].1) * (n - w[0].0) / (w[1].0 - w[0].0))
    }
}

fn run(text: &str, svg: Option<&str>) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics campbell 1", "end of the campbell", "campbell")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut modes: Vec<Mode> = vec![];
    for g in b.many("mode") {
        let Some((name, rest)) = g.1.split_once(':') else { return Err(format!("line {}: a mode is name: speed at frequency; ...", g.0)) };
        let mut pts = vec![];
        for p in rest.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let Some((n, f)) = p.split_once(" at ") else { return Err(format!("line {}: \"{p}\" has to be a speed at a frequency, as in 5000 rpm at 265 Hz.", g.0)) };
            let n = qty("speed", &(g.0, n.trim().into()), Kind::RATE)?;
            if n < 0. || !p.split_once(" at ").is_some_and(|(n, f)| n.trim().ends_with("rpm") && f.trim().ends_with("Hz")) {
                return Err(format!("line {}: write the speed in rpm (0 or more) and the frequency in Hz.", g.0));
            }
            pts.push((n, pos("frequency", &(g.0, f.trim().into()), Kind::RATE)?));
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        if pts.len() < 2 || pts.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(format!("line {}: a mode needs two or more different speeds.", g.0));
        }
        let name = name.trim().to_string();
        if name.is_empty() || modes.iter().any(|m| m.name == name) {
            return Err(format!("line {}: every mode needs its own name.", g.0));
        }
        modes.push(Mode { name, pts });
    }
    let g = b.need("orders", "Write the engine orders, as in 1 2 4.")?;
    let orders = g.1.split_whitespace().map(|k| bare("order", g.0, k)).collect::<Result<Vec<f64>, _>>()?;
    if orders.is_empty() || orders.iter().any(|k| *k <= 0.) {
        return Err(format!("line {}: the orders are numbers above 0, divided by spaces.", g.0));
    }
    let mut ranges = vec![];
    for g in b.many("running") {
        let parsed = g.1.split_once(':').and_then(|(n, r)| r.split_once(" to ").map(|(a, b)| (n.trim(), a.trim(), b.trim())));
        let Some((name, lo, hi)) = parsed else { return Err(format!("line {}: a running range is name: speed to speed.", g.0)) };
        if !lo.ends_with("rpm") || !hi.ends_with("rpm") {
            return Err(format!("line {}: write both speeds in rpm.", g.0));
        }
        let (lo, hi) = (pos("speed", &(g.0, lo.into()), Kind::RATE)?, pos("speed", &(g.0, hi.into()), Kind::RATE)?);
        if lo > hi {
            return Err(format!("line {}: the range runs from the lower speed to the higher.", g.0));
        }
        ranges.push((name.to_string(), lo, hi));
    }
    let g = b.need("separation", "Write the smallest separation, as in 10 percent.")?;
    let sep = percent("separation", g.0, &g.1)?;
    b.finish("title, mode, orders, running, separation")?;
    if modes.is_empty() || ranges.is_empty() || sep <= 0. {
        return Err("a mode, a running range and a separation above 0 percent are needed: with 0 a crossing would pass.".into());
    }
    let mut o = Out { title: format!("Campbell diagram {title}"), ..Out::default() };
    let mut crossings = vec![];
    for m in &modes {
        for &k in &orders {
            for w in m.pts.windows(2) {
                let slope = (w[1].1 - w[0].1) / (w[1].0 - w[0].0);
                let start = w[0].1 - slope * w[0].0;
                if k != slope {
                    let n = start / (k - slope);
                    let new = crossings.iter().all(|c: &(String, f64, f64)| !(c.0 == m.name && c.1 == k && (c.2 - n).abs() < 1e-9 * n.abs()));
                    if n >= w[0].0 && n <= w[1].0 && new {
                        o.lines.push(format!("{} crosses order {} at {} rpm ({} Hz)", m.name, number(k), number(n * 60.), number(k * n)));
                        crossings.push((m.name.clone(), k, n));
                    }
                }
            }
            for (rname, lo, hi) in &ranges {
                let label = format!("{} against order {} in {rname}", m.name, number(k));
                let (a, z) = (lo.max(m.pts[0].0), hi.min(m.pts[m.pts.len() - 1].0));
                let covered = a <= *lo && z >= *hi;
                let mut worst: Option<(f64, f64)> = None;
                if a <= z {
                    let mut ns = vec![a, z];
                    ns.extend(m.pts.iter().map(|p| p.0).filter(|n| *n > a && *n < z));
                    ns.sort_by(f64::total_cmp);
                    let gaps: Vec<(f64, f64)> = ns.iter().filter_map(|&n| m.at(n).map(|f| (f / (k * n) - 1., n))).collect();
                    for (i, &(r, n)) in gaps.iter().enumerate() {
                        let cross = i > 0 && gaps[i - 1].0 * r < 0.;
                        let here = if cross { (0., n) } else { (r.abs(), n) };
                        if worst.is_none_or(|w| here.0 < w.0) {
                            worst = Some(here);
                        }
                    }
                }
                match worst {
                    Some((r, _)) if covered || r * 100. < sep => {
                        let what = if r == 0. { "a crossing is inside the range".to_string() } else { format!("smallest separation {} percent", number(r * 100.)) };
                        o.checks.push(Check::at_least(label, r * 100., sep, "percent", format!("{what}, at least {} percent", number(sep))));
                    }
                    _ => o.checks.push(Check::not_checked(label, "the running range goes beyond the speeds of this mode.")),
                }
            }
        }
    }
    o.put("crossings", json!(crossings.iter().map(|c| json!({"mode": c.0, "order": c.1, "rpm": c.2 * 60.})).collect::<Vec<_>>()));
    if let Some(path) = svg {
        write_new(path, drawing(&title, &modes, &orders, &ranges).as_bytes())?;
        o.lines.push(format!("Drawing written: {path}"));
    }
    o.notes.push("Frequencies are yours; nothing here works out blade modes. A crossing outside the running ranges is passed through, not dwelt at.".into());
    Ok(o)
}

fn drawing(title: &str, modes: &[Mode], orders: &[f64], ranges: &[(String, f64, f64)]) -> String {
    let nmax = modes.iter().flat_map(|m| m.pts.iter().map(|p| p.0)).chain(ranges.iter().map(|r| r.2)).fold(0f64, f64::max);
    let fmax = modes.iter().flat_map(|m| m.pts.iter().map(|p| p.1)).fold(0f64, f64::max) * 1.15;
    let (x, y) = (|n: f64| 60. + 680. * n / nmax, |f: f64| 460. - 420. * f / fmax);
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 800 500\" font-family=\"sans-serif\" font-size=\"11\">\n<rect width=\"800\" height=\"500\" fill=\"white\"/>\n");
    for r in ranges {
        let _ = writeln!(s, "<rect x=\"{:.1}\" y=\"40\" width=\"{:.1}\" height=\"420\" fill=\"#ffe9b0\"/><text x=\"{:.1}\" y=\"52\">{}</text>", x(r.1), x(r.2) - x(r.1), x(r.1) + 2., esc(&r.0));
    }
    for &k in orders {
        let n = nmax.min(fmax / k);
        let _ = writeln!(s, "<line x1=\"60\" y1=\"460\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#888\" stroke-dasharray=\"4 3\"/><text x=\"{:.1}\" y=\"{:.1}\">{}E</text>", x(n), y(k * n), x(n) + 2., y(k * n), number(k));
    }
    for m in modes {
        let pts: Vec<String> = m.pts.iter().map(|p| format!("{:.1},{:.1}", x(p.0), y(p.1))).collect();
        let last = m.pts[m.pts.len() - 1];
        let _ = writeln!(s, "<polyline points=\"{}\" fill=\"none\" stroke=\"#1a56c4\" stroke-width=\"2\"/><text x=\"{:.1}\" y=\"{:.1}\">{}</text>", pts.join(" "), x(last.0) + 3., y(last.1) - 3., esc(&m.name));
    }
    let _ = writeln!(s, "<path d=\"M60 40 V460 H740\" fill=\"none\" stroke=\"black\"/><text x=\"60\" y=\"24\">{}</text><text x=\"700\" y=\"488\">{} rpm</text><text x=\"60\" y=\"488\">0</text><text x=\"8\" y=\"44\">{} Hz</text>\n</svg>", esc(title), number(nmax * 60.), number(fmax));
    s
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--svg"]) { Ok(a) => a, Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|t| run(&t, a.get("--svg"))), a.json)
}
