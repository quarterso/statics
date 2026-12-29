//! Row 156: bending stress in an unsymmetric thin-walled section under bending about both axes, from the walls of a `statics section` file:
//! `statics bending FILE.section --mx "100 N*m" --my "50 N*m" --tension-limit "200 MPa" --compression-limit "150 MPa" [--json]`.
//!
//! The section file is the one of `statics section` (the walls of the middle line, in its unit). Everything else is typed on the line, each with its
//! unit: the moment about the x axis, the moment about the y axis (0 is typed as 0), and the stress limits in tension and in compression, as positive
//! numbers. Axes x and y are the axes of the file, moved to the centroid. Moments follow the right-hand rule on the end of the beam that faces +z (x to the
//! right, y up, z towards you): Mx = integral of sigma · y dA, My = - integral of sigma · x dA, so a positive Mx puts tension where y is positive and a
//! positive My puts tension where x is negative.
//! With Ixx, Iyy and Ixy about the centroid, and D = Ixx Iyy - Ixy², the stress is a plane through the section:
//! sigma(x, y) = [ -(My Ixx + Mx Ixy) x + (Mx Iyy + My Ixy) y ] / D,
//! and the neutral axis is the line sigma = 0, at the angle atan2(-b, c) to the x axis for sigma = b x + c y. The stress is worked at the ends of every wall
//! and at the four corners of every wall (its middle line moved half the thickness to each side), so that the highest tension and compression are those of the
//! material and not of the middle line. Not in this sum: local buckling of the walls (type a compression limit that is already reduced for it), shear and
//! torsion, an axial load, and stress concentrations. A section that `statics section` would not call whole (a thick wall, a gap, parts apart) is Not checked.

use quarter_units::{number, read, units, Kind};
use serde_json::json;

use crate::margins::Say;
use crate::section;

const TOL: f64 = 1e-12;

fn value(flag: &str, text: &str, kind: Kind) -> Result<f64, String> {
    if text.contains(',') {
        return Err(format!("{flag} \"{text}\" has a comma. Write it without a comma."));
    }
    let v = read(text, kind, "").map_err(|e| {
        if e.starts_with("This has to be") && text.trim_end().ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            format!("{flag} \"{text}\" has no unit. Write the unit: nothing is taken for a missing one.")
        } else {
            format!("{flag} \"{text}\": {e}")
        }
    })?;
    Ok(v)
}

pub struct Answer {
    pub ixx: f64,
    pub iyy: f64,
    pub ixy: f64,
    pub b: f64,
    pub c: f64,
    pub na_angle: f64,
    /// Index of the node, x and y in the file unit, stress in Pa.
    pub nodes: Vec<(usize, f64, f64, f64)>,
    pub max: (f64, f64, f64),
    pub min: (f64, f64, f64),
    pub ms_t: Option<f64>,
    pub ms_c: Option<f64>,
    pub open: Vec<String>,
    pub say: Say,
}

#[allow(clippy::too_many_arguments)]
pub fn work(s: &section::Section, mx: f64, my: f64, t_lim: f64, c_lim: f64) -> Result<Answer, String> {
    let (f, k) = units(&s.unit).ok_or("the unit of the section is not known.")?;
    if k != Kind::LENGTH {
        return Err("the unit of the section is not a length.".into());
    }
    let p = section::work(s)?;
    let (ixx, iyy, ixy) = (p.ixx * f.powi(4), p.iyy * f.powi(4), p.ixy * f.powi(4));
    let d = ixx * iyy - ixy * ixy;
    if !(d > 1e-12 * ixx * iyy) {
        return Err("the section has no bending stiffness about one axis (its second moments make a singular matrix).".into());
    }
    let b = -(my * ixx + mx * ixy) / d;
    let c = (mx * iyy + my * ixy) / d;
    let at = |x: f64, y: f64| b * (x - p.cx) * f + c * (y - p.cy) * f;
    // The ends of the walls, once each.
    let scale = s.walls.iter().flat_map(|w| [w.a.0, w.a.1, w.b.0, w.b.1]).fold(1., |m: f64, v| m.max(v.abs()));
    let mut nodes: Vec<(usize, f64, f64, f64)> = vec![];
    for w in &s.walls {
        for q in [w.a, w.b] {
            if !nodes.iter().any(|m| (m.1 - q.0).abs() <= 1e-9 * scale && (m.2 - q.1).abs() <= 1e-9 * scale) {
                nodes.push((nodes.len() + 1, q.0, q.1, at(q.0, q.1)));
            }
        }
    }
    let mut max = (f64::NEG_INFINITY, 0., 0.);
    let mut min = (f64::INFINITY, 0., 0.);
    for w in &s.walls {
        let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
        let (nx, ny) = (-(w.b.1 - w.a.1) / len, (w.b.0 - w.a.0) / len);
        for q in [w.a, w.b] {
            for sign in [-1., 1.] {
                let (x, y) = (q.0 + sign * nx * w.t / 2., q.1 + sign * ny * w.t / 2.);
                let v = at(x, y);
                if v > max.0 {
                    max = (v, x, y);
                }
                if v < min.0 {
                    min = (v, x, y);
                }
            }
        }
    }
    let ms_t = if max.0 > 0. { Some(t_lim / max.0 - 1.) } else { None };
    let ms_c = if min.0 < 0. { Some(c_lim / -min.0 - 1.) } else { None };
    let mut na = (-b).atan2(c).to_degrees();
    if na <= -90. {
        na += 180.;
    }
    if na > 90. {
        na -= 180.;
    }
    if ![ixx, iyy, ixy, b, c, max.0, min.0].iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    let mut open: Vec<String> = p.thick.iter().map(|(l, r)| format!("the wall of line {l} is not thin (its thickness is {} of its length): the second moments are not trusted.", number(*r))).collect();
    if !p.near.is_empty() {
        open.push("walls that nearly meet are not joined: the section may not be what you meant.".into());
    }
    if p.parts > 1 {
        open.push(format!("the section is in {} parts that do not touch: they bend as one only if something joins them.", p.parts));
    }
    let bad = ms_t.is_some_and(|m| m < -TOL) || ms_c.is_some_and(|m| m < -TOL);
    let say = if bad { Say::Fail } else if !open.is_empty() { Say::NotChecked } else { Say::Pass };
    Ok(Answer { ixx, iyy, ixy, b, c, na_angle: na, nodes, max, min, ms_t, ms_c, open, say })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics bending FILE.section --mx \"100 N*m\" --my \"50 N*m\" --tension-limit \"200 MPa\" --compression-limit \"150 MPa\" [--json]\n";
    let (mut js, mut file) = (false, None::<String>);
    let mut flags: Vec<(String, String)> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--json" {
            js = true;
        } else if ["--mx", "--my", "--tension-limit", "--compression-limit"].contains(&a.as_str()) {
            let Some(v) = args.get(i + 1) else { return bad(format!("{a} needs a value with its unit.\n{usage}")) };
            if flags.iter().any(|f| f.0 == *a) {
                return bad(format!("{a} is there twice.\n{usage}"));
            }
            flags.push((a.clone(), v.clone()));
            i += 1;
        } else if a.starts_with("--") {
            return bad(format!("{a} is not known.\n{usage}"));
        } else if file.replace(a.clone()).is_some() {
            return bad(format!("one section file is needed.\n{usage}"));
        }
        i += 1;
    }
    let Some(file) = file else { return bad(format!("one section file is needed.\n{usage}")) };
    let get = |name: &str, kind: Kind| -> Result<f64, String> {
        let v = flags.iter().find(|f| f.0 == name).ok_or_else(|| format!("{name} is missing. Nothing is taken: type it with its unit (0 for no moment).\n{usage}"))?;
        value(name, &v.1, kind)
    };
    let vals = (|| -> Result<(f64, f64, f64, f64), String> {
        let (mx, my) = (get("--mx", Kind::MOMENT)?, get("--my", Kind::MOMENT)?);
        let (t, c) = (get("--tension-limit", Kind::PRESSURE)?, get("--compression-limit", Kind::PRESSURE)?);
        if t <= 0. || c <= 0. {
            return Err("the stress limits have to be more than 0, as positive numbers.".into());
        }
        if mx == 0. && my == 0. {
            return Err("both moments are 0: there is nothing to check.".into());
        }
        Ok((mx, my, t, c))
    })();
    let (mx, my, t_lim, c_lim) = match vals { Ok(v) => v, Err(e) => return bad(e) };
    let text = match quarter_report::read_file(&file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let s = match section::parse(&text) { Ok(s) => s, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&s, mx, my, t_lim, c_lim) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let code = match a.say { Say::Pass => 0, Say::Fail => 3, Say::NotChecked => 5 };
    let word = match a.say { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" };
    let mpa = |v: f64| format!("{} MPa", number(v / 1e6));
    let u = &s.unit;
    let notes = vec![
        "Method: elastic bending of a thin-walled section by its second moments about the centroid, both axes and the product of inertia. The stress is worked at the ends and corners of every wall.".to_string(),
        "Local buckling of the walls, shear, torsion and an axial load are not in this sum: the compression limit has to be one that already allows for buckling.".to_string(),
    ];
    if js {
        let nodes: Vec<_> = a.nodes.iter().map(|n| json!({"node": n.0, "x": n.1, "y": n.2, "stress_pa": n.3})).collect();
        let v = json!({
            "result": match a.say { Say::Pass => "pass", Say::Fail => "fail", Say::NotChecked => "not checked" }, "exit": code, "unit": s.unit, "title": s.title,
            "mx_nm": mx, "my_nm": my, "ixx_m4": a.ixx, "iyy_m4": a.iyy, "ixy_m4": a.ixy, "stress_plane_pa_per_m": {"b_x": a.b, "c_y": a.c}, "neutral_axis_angle_deg": a.na_angle,
            "highest_tension": {"stress_pa": a.max.0.max(0.), "x": a.max.1, "y": a.max.2, "limit_pa": t_lim, "margin": a.ms_t},
            "highest_compression": {"stress_pa": a.min.0.min(0.), "x": a.min.1, "y": a.min.2, "limit_pa": c_lim, "margin": a.ms_c},
            "nodes": nodes, "not_checked": a.open, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let mut t = format!("Bending of the section {} ({} walls, unit {u}): Mx = {} N*m, My = {} N*m\n", if s.title.is_empty() { "(no title)".to_string() } else { s.title.clone() }, s.walls.len(), number(mx), number(my));
    t += &format!("Second moments about the centroid: Ixx = {} m4, Iyy = {} m4, Ixy = {} m4\n", number(a.ixx), number(a.iyy), number(a.ixy));
    t += &format!("Neutral axis at {} degrees to the x axis\n", number(a.na_angle));
    for n in a.nodes.iter().take(60) {
        t += &format!("  node {} at ({}, {}) {u}: {}\n", n.0, number(n.1), number(n.2), mpa(n.3));
    }
    if a.nodes.len() > 60 {
        t += &format!("  and {} more nodes: use --json for all of them\n", a.nodes.len() - 60);
    }
    match a.ms_t {
        Some(m) => t += &format!("Highest tension {} at ({}, {}) {u}, limit {}: {}, margin {}\n", mpa(a.max.0), number(a.max.1), number(a.max.2), mpa(t_lim), if m >= -TOL { "PASS" } else { "FAIL" }, number(m)),
        None => t += "No tension anywhere: nothing to hold against the tension limit.\n",
    }
    match a.ms_c {
        Some(m) => t += &format!("Highest compression {} at ({}, {}) {u}, limit {}: {}, margin {}\n", mpa(-a.min.0), number(a.min.1), number(a.min.2), mpa(c_lim), if m >= -TOL { "PASS" } else { "FAIL" }, number(m)),
        None => t += "No compression anywhere: nothing to hold against the compression limit.\n",
    }
    t += &format!("{word}\n");
    for o in &a.open {
        t += &format!("Not checked: {o}\n");
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
