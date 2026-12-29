//! Row 147: a temperature field on a grid, shown on the part: `statics heat-map MODEL.step --field FIELD.csv --svg OUT.svg [--limit "90 C"] [--stl-unit mm|in] [--json]`.
//!
//! The field is a table with the columns x, y, z (each with its unit in the heading) and temperature (with its unit), one row for each point
//! of a grid whose lines run along x, y and z, and the last line `end of the field`. Lines need not be evenly spaced. A blank temperature is
//! a point outside the part. The coordinates are those of the model.
//!
//! The picture shows the part from two opposite corners. A piece of the surface takes the temperature at its middle, read straight between
//! the grid points round it. Where no grid point is near, the piece is grey and the answer is Not checked.

use std::path::Path;

use quarter_units::{number, units, Kind};

use crate::heat::{c, temperature};
use crate::job::{read_text, Job};
use crate::shop::{pass, write_new};
use crate::tab;
use crate::verdict::{self, bad, Check};

const USAGE: &str = "usage: statics heat-map MODEL.step --field FIELD.csv --svg OUT.svg [--limit \"90 C\"] [--stl-unit mm|in] [--json]";
const COLUMNS: [(&str, &[&str]); 4] = [("x", &["x"]), ("y", &["y"]), ("z", &["z"]), ("temperature", &["temperature", "temp", "t"])];
/// From cold to hot.
const SHADES: [[f64; 3]; 5] = [[13., 8., 135.], [126., 3., 168.], [204., 71., 120.], [248., 149., 64.], [240., 249., 33.]];
const MOST: usize = 120_000;

type P = [f64; 3];

pub struct Field {
    lines: [Vec<f64>; 3],
    /// In K, by x, then y, then z.
    values: Vec<Option<f64>>,
}

impl Field {
    pub fn read(text: &str) -> Result<Field, String> {
        let t = tab::read_with(text, "end of the field", "field", &COLUMNS, |k| if k == "temperature" { &[Kind::HEAT] } else { &[Kind::LENGTH] })?;
        if let Some(k) = t.at.iter().position(Option::is_none) {
            return Err(format!("the field has no column {}.", COLUMNS[k].0));
        }
        let mut scale = [0.; 3];
        for (k, s) in scale.iter_mut().enumerate() {
            *s = t.units[k].as_deref().and_then(units).map(|u| u.0).ok_or_else(|| format!("the heading of {} has no unit. Write it as {} (mm).", COLUMNS[k].0, COLUMNS[k].0))?;
        }
        let mut points: Vec<(P, Option<f64>, usize)> = vec![];
        for r in &t.rows {
            let mut p = [0.; 3];
            for k in 0..3 {
                p[k] = crate::shared::plain(t.cell(r, k), COLUMNS[k].0).map_err(|e| format!("the field, line {}: {e}", r.line))? * scale[k];
            }
            let v = t.cell(r, 3);
            let v = if v.is_empty() || v.eq_ignore_ascii_case("nan") { None } else { Some(temperature(v, t.units[3].as_deref()).map_err(|e| format!("the field, line {}: {e}", r.line))?) };
            points.push((p, v, r.line));
        }
        // The lines of the grid. Places that differ by rounding only are one.
        let mut lines: [Vec<f64>; 3] = [vec![], vec![], vec![]];
        for (k, l) in lines.iter_mut().enumerate() {
            let mut v: Vec<f64> = points.iter().map(|p| p.0[k]).collect();
            v.sort_by(f64::total_cmp);
            let near = 1e-6 * (v.last().unwrap_or(&0.) - v.first().unwrap_or(&0.)).abs();
            v.dedup_by(|a, b| (*a - *b).abs() <= near);
            *l = v;
        }
        // Places that are no grid at all can make more than any number holds.
        let count = lines[0].len().saturating_mul(lines[1].len()).saturating_mul(lines[2].len());
        if count != points.len() {
            return Err(format!("the field is no full grid: {} x {} x {} lines need {count} points, and there are {}. Export it on a grid, with a blank temperature outside the part.", lines[0].len(), lines[1].len(), lines[2].len(), points.len()));
        }
        let mut values = vec![None; count];
        let mut seen = vec![false; count];
        for (p, v, line) in points {
            let at = |k: usize| nearest(&lines[k], p[k]);
            let i = (at(0) * lines[1].len() + at(1)) * lines[2].len() + at(2);
            if std::mem::replace(&mut seen[i], true) {
                return Err(format!("the field, line {line}: this point is there twice."));
            }
            values[i] = v;
        }
        if values.iter().all(Option::is_none) {
            return Err("the field has no temperature.".into());
        }
        Ok(Field { lines, values })
    }

    /// Straight between the points round a place, by those of them that have a temperature. None when none has, or the place is off the grid
    /// by more than half of its last step.
    pub fn at(&self, p: P) -> Option<f64> {
        let mut low = [0usize; 3];
        let mut share = [0.0f64; 3];
        for k in 0..3 {
            let l = &self.lines[k];
            if l.len() == 1 {
                continue;
            }
            let i = l.partition_point(|v| *v <= p[k]).clamp(1, l.len() - 1) - 1;
            let s = (p[k] - l[i]) / (l[i + 1] - l[i]);
            if !(-0.5..=1.5).contains(&s) {
                return None;
            }
            low[k] = i;
            share[k] = s.clamp(0., 1.);
        }
        let (mut sum, mut weight) = (0.0f64, 0.0f64);
        for corner in 0..8 {
            let (mut w, mut i) = (1.0f64, 0usize);
            for k in 0..3 {
                let up = corner >> k & 1;
                w *= if up == 1 { share[k] } else { 1. - share[k] };
                i = i * self.lines[k].len() + (low[k] + up).min(self.lines[k].len() - 1);
            }
            if let Some(v) = self.values[i] {
                sum += w * v;
                weight += w;
            }
        }
        // A sliver of a far point is no reading.
        (weight > 0.05).then(|| sum / weight)
    }
}

fn nearest(l: &[f64], v: f64) -> usize {
    let i = l.partition_point(|x| *x < v);
    if i == 0 { 0 } else if i == l.len() || v - l[i - 1] <= l[i] - v { i - 1 } else { i }
}

/// The colour of a share from 0 to 1.
pub fn shade(s: f64) -> String {
    let x = s.clamp(0., 1.) * (SHADES.len() - 1) as f64;
    let i = (x.floor() as usize).min(SHADES.len() - 2);
    let v = [0, 1, 2].map(|k| (SHADES[i][k] + (SHADES[i + 1][k] - SHADES[i][k]) * (x - i as f64)).round() as u8);
    format!("#{:02x}{:02x}{:02x}", v[0], v[1], v[2])
}

struct Piece {
    at: [P; 3],
    t: Option<f64>,
}

fn middle(t: &[P; 3]) -> P {
    [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.)
}

fn picture(name: &str, pieces: &[Piece], low: f64, high: f64, hot: P) -> String {
    let (w, h, gap) = (520.0f64, 460.0f64, 20.0f64);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" font-family=\"sans-serif\" font-size=\"14\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n", 2. * w + 160., h + 60.);
    let clean = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    s += &format!("<text x=\"{gap}\" y=\"28\">Temperature on {clean}</text>\n");
    for (n, side) in [1.0f64, -1.].iter().enumerate() {
        // Looking from the corner (side, -side, side) towards the part: the two see every way that a face can look.
        let f = 1. / 3f64.sqrt();
        let eye = [side * f, -side * f, side * f];
        let right = [side / 2f64.sqrt(), side / 2f64.sqrt(), 0.];
        let up = crate::beams::cross(eye, right);
        let place = |p: P| (crate::beams::dot3(p, right), crate::beams::dot3(p, up));
        let all: Vec<(f64, f64)> = pieces.iter().flat_map(|p| p.at.map(place)).collect();
        let (x0, x1) = all.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.0), r.1.max(p.0)));
        let (y0, y1) = all.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p.1), r.1.max(p.1)));
        let by = ((w - 2. * gap) / (x1 - x0).max(1e-12)).min((h - 2. * gap) / (y1 - y0).max(1e-12));
        let screen = |p: P| { let q = place(p); (n as f64 * w + w / 2. + (q.0 - (x0 + x1) / 2.) * by, 40. + h / 2. - (q.1 - (y0 + y1) / 2.) * by) };
        // Those that look at the eye, the farthest first.
        let mut seen: Vec<(f64, &Piece)> = pieces.iter().filter(|p| {
            let n = crate::beams::cross(crate::beams::sub(p.at[1], p.at[0]), crate::beams::sub(p.at[2], p.at[0]));
            crate::beams::dot3(n, eye) > 0.
        }).map(|p| (crate::beams::dot3(middle(&p.at), eye), p)).collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        s += &format!("<g id=\"view{}\">\n", n + 1);
        for (_, p) in seen {
            let q = p.at.map(screen);
            let colour = p.t.map_or("#b0b0b0".to_string(), |t| shade((t - low) / (high - low).max(1e-12)));
            let told = p.t.map_or("none".to_string(), |t| format!("{:.3}", c(t)));
            s += &format!("<polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{colour}\" stroke=\"{colour}\" stroke-width=\"0.4\" data-c=\"{told}\"/>\n", q[0].0, q[0].1, q[1].0, q[1].1, q[2].0, q[2].1);
        }
        let q = screen(hot);
        s += &format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"6\" fill=\"none\" stroke=\"#000000\"/>\n</g>\n", q.0, q.1);
    }
    let (x, y, tall) = (2. * w + 30., 70., 300.0f64);
    for i in 0..60 {
        let k = 1. - i as f64 / 59.;
        s += &format!("<rect x=\"{x}\" y=\"{:.2}\" width=\"24\" height=\"{:.2}\" fill=\"{}\"/>\n", y + tall * i as f64 / 60., tall / 60. + 0.5, shade(k));
    }
    for i in 0..5 {
        let k = i as f64 / 4.;
        s += &format!("<text x=\"{}\" y=\"{:.2}\">{} °C</text>\n", x + 32., y + tall * (1. - k) + 5., number(c(low + (high - low) * k)));
    }
    s += &format!("<text x=\"{x}\" y=\"{}\">circle: hottest</text>\n", y + tall + 36.);
    if pieces.iter().any(|p| p.t.is_none()) {
        s += &format!("<text x=\"{x}\" y=\"{}\">grey: no data</text>\n", y + tall + 56.);
    }
    s + "</svg>\n"
}

pub fn run(name: &str, bytes: &[u8], field: &str, unit: Option<&str>, limit: Option<f64>) -> Result<(Job, String), String> {
    let field = Field::read(field)?;
    let model = quarter_solid::read(name, bytes).map_err(|e| format!("{name}: {e}"))?;
    let step = crate::clash::is_step(name);
    let mm = match (model.size, unit) {
        (quarter_solid::Size::Said, None) => 1.,
        (quarter_solid::Size::Said, Some(_)) => return Err("the file says its own unit, so --stl-unit is not taken.".into()),
        (quarter_solid::Size::Assumed, Some("mm")) if !step => 1.,
        (quarter_solid::Size::Assumed, Some("in")) if !step => 25.4,
        _ => return Err("the file does not say its unit of length. For an STL say --stl-unit mm or in; export a STEP file again with its unit.".into()),
    };
    let gaps = if step { quarter_solid::step::left_out(&String::from_utf8_lossy(bytes))? } else { vec![] };
    // Pieces about as fine as the grid, so that the colours follow the field.
    let fine = (0..3).filter(|k| field.lines[*k].len() > 1).map(|k| { let l = &field.lines[k]; (l[l.len() - 1] - l[0]) / (l.len() - 1) as f64 }).fold(f64::INFINITY, f64::min);
    let tris: Vec<[P; 3]> = (0..model.faces.len()).map(|f| model.corners(f).map(|p| p.map(|v| f64::from(v) * mm / 1000.))).collect();
    let long = |t: &[P; 3]| (0..3).map(|i| { let e = crate::beams::sub(t[(i + 1) % 3], t[i]); crate::beams::dot3(e, e).sqrt() }).fold(0.0f64, f64::max);
    let mut size = fine;
    let parts = |t: &[P; 3], size: f64| ((long(t) / size).ceil().max(1.)).min(1000.) as usize;
    while tris.iter().map(|t| parts(t, size).pow(2)).sum::<usize>() > MOST {
        size *= 1.25;
        if tris.len() > MOST {
            return Err(format!("the part has {} triangles, more than a picture takes.", tris.len()));
        }
    }
    let mut pieces = vec![];
    let (mut low, mut high, mut hot) = (f64::MAX, f64::MIN, [0.; 3]);
    let (mut bare, mut whole) = (0.0f64, 0.0f64);
    for t in &tris {
        let n = parts(t, size);
        let at = |i: usize, j: usize| [0, 1, 2].map(|x| t[0][x] + (t[1][x] - t[0][x]) * i as f64 / n as f64 + (t[2][x] - t[0][x]) * j as f64 / n as f64);
        for i in 0..n {
            for j in 0..n - i {
                let mut both = vec![[at(i, j), at(i + 1, j), at(i, j + 1)]];
                if i + j + 1 < n {
                    both.push([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
                for p in both {
                    let v = field.at(middle(&p));
                    let c = crate::beams::cross(crate::beams::sub(p[1], p[0]), crate::beams::sub(p[2], p[0]));
                    let area = crate::beams::dot3(c, c).sqrt() / 2.;
                    whole += area;
                    if v.is_none() {
                        bare += area;
                    }
                    pieces.push(Piece { at: p, t: v });
                    // The hottest place is looked for at the corners too.
                    for (q, v) in p.iter().map(|q| (*q, field.at(*q))).chain([(middle(&p), v)]) {
                        if let Some(v) = v {
                            low = low.min(v);
                            if v > high {
                                (high, hot) = (v, q);
                            }
                        }
                    }
                }
            }
        }
    }
    if high < low {
        return Err("no place of the part lies on the grid. The coordinates of the field have to be those of the model.".into());
    }
    let mut j = Job::new(format!("Temperature map of {name}"));
    j.value("hottest on the surface", c(high), "C");
    j.value("coldest on the surface", c(low), "C");
    j.value("surface with data", (1. - bare / whole) * 100., "%");
    let inner = field.values.iter().flatten().copied().fold(f64::MIN, f64::max);
    j.value("hottest of the field", c(inner), "C");
    j.lines.push(format!("hottest at x {} mm, y {} mm, z {} mm", number(hot[0] * 1e3), number(hot[1] * 1e3), number(hot[2] * 1e3)));
    j.checks.push(if bare <= 1e-9 * whole { pass("the field covers the part", "every piece of the surface has a temperature") } else { Check::not_checked("the field covers the part", format!("{} % of the surface has no grid point near it and is grey.", number(bare / whole * 100.))) });
    // A flat field has nothing to say about what stands before it or behind it.
    for (k, axis) in ["x", "y", "z"].iter().enumerate().filter(|a| field.lines[a.0].len() == 1) {
        let off = tris.iter().flatten().map(|p| (p[k] - field.lines[k][0]).abs()).fold(0.0f64, f64::max);
        if off > 1e-6 {
            j.checks.push(Check::not_checked(format!("the field along {axis}"), format!("the field has one place along {axis}, and the part goes up to {} mm from it. Its temperature there was taken for all of that.", number(off * 1e3))));
        }
    }
    if model.missing > 0 || !gaps.is_empty() {
        j.checks.push(Check::not_checked("the whole part is shown", format!("{} face(s) could not be drawn{}.", model.missing, gaps.first().map_or(String::new(), |g| format!("; {g}")))));
    }
    if let Some(l) = limit {
        // A point inside the part can be hotter than its skin.
        j.checks.push(Check::at_most("hottest", c(high.max(inner)), c(l), "K", format!("{} C against {} C", number(c(high.max(inner))), number(c(l)))));
    }
    j.notes.push("Temperatures are read straight between the points of the field: a peak between two points is not seen. The field and the model are not compared further than by their places.".into());
    let svg = picture(name, &pieces, low, high, hot);
    Ok((j, svg))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let work = || -> Result<(String, String, i32), String> {
        let a = verdict::parse_args(argv, USAGE, &["--field", "--svg", "--limit", "--stl-unit"])?;
        let need = |k: &str| a.get(k).ok_or_else(|| format!("{k} is missing. {USAGE}"));
        let (field, svg) = (need("--field")?, need("--svg")?);
        let limit = a.get("--limit").map(|t| temperature(t, None)).transpose()?;
        let name = Path::new(&a.file).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let bytes = quarter_report::read_file(&a.file, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", a.file))?;
        let (mut j, picture) = run(&name, &bytes, &read_text(field)?, a.get("--stl-unit"), limit)?;
        write_new(Path::new(svg), picture.as_bytes())?;
        j.lines.push(format!("picture: {svg}"));
        Ok(j.out(a.json))
    };
    work().unwrap_or_else(bad)
}
