//! Row 229: the centre of gravity of each loading case against the weight, held inside an envelope:
//! `statics cg CASES.csv --envelope ENVELOPE.csv [--weight-unit kg] [--arm-unit mm] [--source cases|parts] [--axis x|y|z] [--way a,b,c] [--steps N] [--json]`.
//!
//! This extends `balance` (row 228) and does not build a second roll-up: with `--source parts` the file is a `balance` parts list with a `case`
//! column and every case is rolled up by `balance::roll_case`. With `--source cases` (the default) the cases are typed:
//! ```text
//! case,weight (kg),cg (mm)          one row for each loading case
//! ramp,1200,2310
//! end of the cases
//!
//! weight (kg),cg (mm)               the envelope, the corners in order round the edge (typed, from the flight manual or the drawing)
//! 800,2000
//! end of the envelope
//! ```
//! Units stand in the headings, in the cells, or are given with `--weight-unit` and `--arm-unit`; none is assumed. The envelope has to be a polygon
//! of 3 corners or more whose edges do not cross or touch each other (corners out of order make edges that cross: refused, with the two edges).
//! Each case is inside (the edge counts as inside) or outside. The margin is the distance to the nearest edge, signed: it is 0 or more inside and
//! below 0 outside. The distance is measured on a chart in which the weight range of the envelope is drawn as long as its CG range, so that it is in
//! the unit of the CG. A case above the largest weight of the envelope, or below the least, is outside and says so.
//! `--way a,b,c` also walks from case to case (fuel burned, load taken off): weight and moment are taken as linear between the two cases, as when a
//! lump is added or burned at one arm, so the CG at a step is moment over weight. `--steps N` (default 10) divides each leg, and every step is
//! held in the envelope. Only the steps are checked and not the points between them: a notch in the envelope narrower than a step can be missed.
//! A case that is Not checked (a parts list with a row that is not complete) makes the answer Not checked.

use quarter_units::{number, units, Kind};
use serde_json::json;

use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const END_CASES: &str = "end of the cases";
pub const END_ENVELOPE: &str = "end of the envelope";
const USAGE: &str = "usage: statics cg CASES.csv --envelope ENVELOPE.csv [--weight-unit kg] [--arm-unit mm] [--source cases|parts] [--axis x|y|z] [--way a,b,c] [--steps N] [--json]\n";
const COLS: [(&str, &[&str]); 3] = [("case", &["case", "name", "loadcase", "condition"]), ("weight", &["weight", "mass"]), ("cg", &["cg", "arm", "xcg", "cgx", "station"])];

struct Pt {
    name: String,
    line: usize,
    w: f64,
    a: f64,
}

type Pts = (Vec<Pt>, Option<String>, Option<String>);

fn read_points(text: &str, end: &str, what: &str, named: bool, wu: &Option<String>, au: &Option<String>) -> Result<Pts, String> {
    let t = tab::read_with(text, end, what, &COLS, |c| match c { "weight" => &[Kind::MASS], "cg" => &[Kind::LENGTH], _ => &[] })?;
    if t.at[1].is_none() || t.at[2].is_none() { return Err(format!("the {what} needs the columns weight and cg.")) }
    if named && t.at[0].is_none() { return Err(format!("the {what} needs a case column.")) }
    if !named && t.at[0].is_some() { return Err(format!("the {what} has a case column: an envelope is only corners, weight and cg.")) }
    let (wu, au) = (shared::col_unit(&t, 1, wu)?, shared::col_unit(&t, 2, au)?);
    let mut out: Vec<Pt> = vec![];
    for (n, r) in t.rows.iter().enumerate() {
        let at = |m: String| format!("line {}: {m}", r.line);
        let name = if named {
            let c = t.cell(r, 0);
            if c.is_empty() { return Err(at("the case name is blank.".into())) }
            if let Some(p) = out.iter().find(|p| p.name.eq_ignore_ascii_case(c)) { return Err(at(format!("the case \"{c}\" is also in line {}.", p.line))) }
            c.to_string()
        } else {
            format!("corner {}", n + 1)
        };
        let (ws, as_) = (t.cell(r, 1), t.cell(r, 2));
        if ws.is_empty() { return Err(at("the weight is blank. A blank is not 0.".into())) }
        if as_.is_empty() { return Err(at("the CG is blank. A blank is not 0.".into())) }
        let w = shared::cell(ws, Kind::MASS, &wu, "weight", "--weight-unit kg").map_err(&at)?;
        let a = shared::cell(as_, Kind::LENGTH, &au, "CG", "--arm-unit mm").map_err(&at)?;
        if w <= 0. { return Err(at(format!("the weight \"{ws}\" is 0 or negative."))) }
        out.push(Pt { name, line: r.line, w, a });
    }
    Ok((out, wu, au))
}

struct Env {
    p: Vec<(f64, f64)>,
    s: f64,
    wmin: f64,
    wmax: f64,
    arange: f64,
    eps: f64,
}

fn cross(o: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn on_box(p: (f64, f64), q: (f64, f64), r: (f64, f64)) -> bool {
    r.0 >= p.0.min(q.0) && r.0 <= p.0.max(q.0) && r.1 >= p.1.min(q.1) && r.1 <= p.1.max(q.1)
}

/// Whether two segments share a point (touching counts).
fn hit(p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), p4: (f64, f64), tol: f64) -> bool {
    let sg = |v: f64| if v > tol { 1 } else if v < -tol { -1 } else { 0 };
    let (s1, s2, s3, s4) = (sg(cross(p3, p4, p1)), sg(cross(p3, p4, p2)), sg(cross(p1, p2, p3)), sg(cross(p1, p2, p4)));
    if s1 * s2 < 0 && s3 * s4 < 0 { return true }
    (s1 == 0 && on_box(p3, p4, p1)) || (s2 == 0 && on_box(p3, p4, p2)) || (s3 == 0 && on_box(p1, p2, p3)) || (s4 == 0 && on_box(p1, p2, p4))
}

fn dist_seg(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0. { 0. } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0., 1.) };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

impl Env {
    /// The polygon of the envelope, checked: 3 corners or more, no two the same, edges that do not cross, an area.
    fn build(c: &[Pt]) -> Result<Env, String> {
        if c.len() < 3 { return Err(format!("the envelope has {} corner{}: a polygon needs 3 or more.", c.len(), if c.len() == 1 { "" } else { "s" })) }
        let (wmin, wmax) = (c.iter().map(|p| p.w).fold(f64::INFINITY, f64::min), c.iter().map(|p| p.w).fold(f64::NEG_INFINITY, f64::max));
        let (amin, amax) = (c.iter().map(|p| p.a).fold(f64::INFINITY, f64::min), c.iter().map(|p| p.a).fold(f64::NEG_INFINITY, f64::max));
        if wmax <= wmin || amax <= amin { return Err("the envelope has no area: all its corners have one weight, or one CG.".into()) }
        let s = (amax - amin) / (wmax - wmin);
        let p: Vec<(f64, f64)> = c.iter().map(|q| (q.a, q.w * s)).collect();
        let (arange, eps) = (amax - amin, 1e-12 * (amax - amin));
        let n = p.len();
        for i in 0..n {
            let j = (i + 1) % n;
            if (p[i].0 - p[j].0).abs() <= eps && (p[i].1 - p[j].1).abs() <= eps {
                return Err(format!("line {} and line {}: two corners in a row are the same point.", c[i].line, c[j].line));
            }
        }
        let tol = 1e-12 * arange * arange;
        for i in 0..n {
            for j in i + 1..n {
                let (i2, j2) = ((i + 1) % n, (j + 1) % n);
                // Edges that meet at a corner share it: they are looked at below, for a fold.
                if j == i + 1 || (i == 0 && j == n - 1) {
                    continue;
                }
                if hit(p[i], p[i2], p[j], p[j2], tol) {
                    return Err(format!("the edge from line {} to line {} crosses or touches the edge from line {} to line {}: the corners may be out of order. The edges of an envelope may not cross.", c[i].line, c[i2].line, c[j].line, c[j2].line));
                }
            }
        }
        // Two neighbouring edges that go back over each other leave a spike with no area.
        for i in 0..n {
            let (a, b, d) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
            let dot = (b.0 - a.0) * (d.0 - b.0) + (b.1 - a.1) * (d.1 - b.1);
            if cross(a, b, d).abs() <= tol && dot < 0. {
                return Err(format!("the edges at line {} fold back over each other.", c[(i + 1) % n].line));
            }
        }
        let area: f64 = (0..n).map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1).sum::<f64>() / 2.;
        if area.abs() <= tol { return Err("the envelope has no area.".into()) }
        Ok(Env { p, s, wmin, wmax, arange, eps })
    }

    /// The signed distance of a case to the edge (in metres on the scaled chart) and the number of the nearest edge.
    fn signed(&self, w: f64, a: f64) -> (f64, usize) {
        let q = (a, w * self.s);
        let n = self.p.len();
        let (mut best, mut at) = (f64::INFINITY, 0);
        for i in 0..n {
            let d = dist_seg(q, self.p[i], self.p[(i + 1) % n]);
            if d < best { best = d; at = i }
        }
        if best <= self.eps { return (0., at) }
        let mut inside = false;
        for i in 0..n {
            let (u, v) = (self.p[i], self.p[(i + 1) % n]);
            if (u.1 > q.1) != (v.1 > q.1) && q.0 < (v.0 - u.0) * (q.1 - u.1) / (v.1 - u.1) + u.0 { inside = !inside }
        }
        (if inside { best } else { -best }, at)
    }
}

struct Show {
    wf: f64,
    af: f64,
    wu: String,
    au: String,
}

fn judge(name: String, w: f64, a: f64, env: &Env, c: &[Pt], sh: &Show) -> (Check, f64) {
    let (d, edge) = env.signed(w, a);
    let n = env.p.len();
    let mut d_text = format!("weight {} {}, CG {} {}: {}", number(w / sh.wf), sh.wu, number(a / sh.af), sh.au, if d >= 0. { "inside" } else { "outside" });
    if w > env.wmax { d_text += &format!(", above the largest weight of the envelope ({} {}) by {} {}", number(env.wmax / sh.wf), sh.wu, number((w - env.wmax) / sh.wf), sh.wu) }
    if w < env.wmin { d_text += &format!(", below the least weight of the envelope ({} {}) by {} {}", number(env.wmin / sh.wf), sh.wu, number((env.wmin - w) / sh.wf), sh.wu) }
    d_text += &format!("; nearest edge is from line {} to line {}", c[edge].line, c[(edge + 1) % n].line);
    (Check::with_margin(name, d / sh.af, env.arange / sh.af, &sh.au, d_text), d)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--envelope", "--weight-unit", "--arm-unit", "--source", "--axis", "--way", "--steps"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let (wu, au) = (shared::option_unit("--weight-unit", a.get("--weight-unit"), Kind::MASS)?, shared::option_unit("--arm-unit", a.get("--arm-unit"), Kind::LENGTH)?);
        let Some(envf) = a.get("--envelope") else { return Err(format!("--envelope ENVELOPE.csv is needed: the polygon of weight and CG is typed, nothing is assumed.\n{USAGE}")) };
        let source = a.get("--source").unwrap_or("cases");
        if source != "cases" && source != "parts" { return Err(format!("--source \"{source}\" has to be cases or parts.")) }
        let axis = match a.get("--axis").unwrap_or("x") { "x" => 0, "y" => 1, "z" => 2, o => return Err(format!("--axis \"{o}\" has to be x, y or z.")) };
        if source == "cases" && a.get("--axis").is_some() { return Err("--axis goes with --source parts.".into()) }
        let steps = match a.get("--steps") { None => 10, Some(s) => shared::count("--steps", s, 1000)? };
        let (etext, ctext) = (read_file(envf)?, read_file(&a.file)?);
        let (ep, ewu, eau) = read_points(&etext, END_ENVELOPE, "envelope", false, &wu, &au).map_err(|e| format!("{envf}: {e}"))?;
        let env = Env::build(&ep).map_err(|e| format!("{envf}: {e}"))?;
        let sh = Show {
            wf: units(ewu.as_deref().unwrap_or("kg")).map_or(1., |x| x.0),
            af: units(eau.as_deref().unwrap_or("m")).map_or(1., |x| x.0),
            wu: ewu.unwrap_or_else(|| "kg".into()),
            au: eau.unwrap_or_else(|| "m".into()),
        };
        // The cases: typed, or rolled up by balance. A Not checked case has a reason and no numbers.
        let mut cases: Vec<(String, Result<(f64, f64), String>)> = vec![];
        if source == "cases" {
            let (cp, _, _) = read_points(&ctext, END_CASES, "cases", true, &wu, &au).map_err(|e| format!("{}: {e}", a.file))?;
            if cp.is_empty() { return Err(format!("{}: the cases have a heading and no case.", a.file)) }
            cases = cp.into_iter().map(|p| (p.name, Ok((p.w, p.a)))).collect();
        } else {
            let names = crate::balance::case_names(&ctext).map_err(|e| format!("{}: {e}", a.file))?;
            if names.is_empty() { return Err(format!("{}: the case column names no case.", a.file)) }
            for n in names {
                let r = crate::balance::roll_case(&ctext, &wu, &au, Some(&n)).map_err(|e| format!("{}: {e}", a.file))?;
                let res = if let Some(o) = r.open.first() {
                    Err(format!("{} row{} of this case are not complete, the first is line {}, {}: {}", r.open.len(), if r.open.len() == 1 { "" } else { "s" }, o.0, o.1, o.2))
                } else if r.rows.is_empty() {
                    Err("no part is in this case.".into())
                } else {
                    r.centre[axis].map(|c| (r.mass, c)).ok_or_else(|| "the total mass is 0.".to_string())
                };
                cases.push((n, res));
            }
        }
        let mut checks: Vec<Check> = vec![];
        for (n, res) in &cases {
            match res {
                Ok((w, c)) => checks.push(judge(format!("case {n}"), *w, *c, &env, &ep, &sh).0),
                Err(why) => checks.push(Check::not_checked(format!("case {n}"), why.clone())),
            }
        }
        if let Some(way) = a.get("--way") {
            let names: Vec<&str> = way.split(',').map(str::trim).collect();
            if names.len() < 2 || names.iter().any(|n| n.is_empty()) { return Err(format!("--way \"{way}\" needs two case names or more, divided by commas.")) }
            let find = |n: &str| cases.iter().find(|c| c.0.eq_ignore_ascii_case(n)).ok_or_else(|| format!("--way names the case \"{n}\", which is not in the cases."));
            for pair in names.windows(2) {
                let (x, y) = (find(pair[0])?, find(pair[1])?);
                let label = format!("way from {} to {}", x.0, y.0);
                let (Ok((w0, a0)), Ok((w1, a1))) = (&x.1, &y.1) else {
                    checks.push(Check::not_checked(label, "one of the two cases is not checked, so there is no way between them."));
                    continue;
                };
                let (m0, m1) = (w0 * a0, w1 * a1);
                let (mut worst, mut worst_at, mut outside) = (f64::INFINITY, 0usize, 0usize);
                for k in 0..=steps {
                    let t = k as f64 / steps as f64;
                    let w = w0 + t * (w1 - w0);
                    let c = (m0 + t * (m1 - m0)) / w;
                    let (d, _) = env.signed(w, c);
                    if d < 0. { outside += 1 }
                    if d < worst { worst = d; worst_at = k }
                }
                let t = worst_at as f64 / steps as f64;
                let w = w0 + t * (w1 - w0);
                let c = (m0 + t * (m1 - m0)) / w;
                let text = format!("{steps} steps, weight and moment taken as linear between the cases (a lump added or burned at one arm); the closest step is {worst_at} at {} {}, CG {} {}; {outside} of {} points outside; only the steps are checked", number(w / sh.wf), sh.wu, number(c / sh.af), sh.au, steps + 1);
                checks.push(Check::with_margin(label, worst / sh.af, env.arange / sh.af, &sh.au, text));
            }
        }
        let code = verdict::code(&checks);
        let mut t = format!("Centre of gravity envelope of {} corners, weight in {}, CG in {}; {} cases{}\n", ep.len(), sh.wu, sh.au, cases.len(), if source == "parts" { ", rolled up by balance" } else { "" });
        t += "Method: each case against a polygon that you typed. Margin = distance to the nearest edge, on a chart where the weight range of the envelope is as long as its CG range.\n";
        t += &verdict::checks_text(&checks);
        t += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "weight_unit": sh.wu, "cg_unit": sh.au, "corners": ep.len(), "cases": cases.len(), "source": source, "steps": steps,
            "envelope_weight_range": [env.wmin / sh.wf, env.wmax / sh.wf], "checks": verdict::checks_json(&checks)});
        Ok((t, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
