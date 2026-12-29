//! Rows 196, 197 and 198: the manoeuvre and gust load factors and the V-n diagram of an aircraft:
//! `statics vn FILE.vn [--points POINTS.csv] [--svg DRAWING.svg] [--json]`.
//! Every number is typed. The formulas are from memory and were not checked against a book here, and nothing here shows compliance with a regulation:
//! the limit load factors, the speeds and the gust speeds are the ones that you type, and no rule is read or applied.
//!
//! ```text
//! Statics vn 1
//! title = invented light aircraft
//! wing loading = 700 Pa                 weight over wing area (N/m2); lbf/ft2 also goes
//! sea level density = 1.225 kg/m3       all speeds are equivalent airspeed, so this is the density that turns them into dynamic pressure
//! clmax up = 1.6                        the largest lift coefficient, flying up (positive number)
//! clmax down = 1.0                      the largest lift coefficient, upside down (given as a positive number)
//! limit load factor up = 3.8
//! limit load factor down = -1.5         below 0
//! manoeuvre speed = 55 m/s              typed; kt, km/h and mph go too
//! cruise speed = 70 m/s
//! dive speed = 90 m/s
//! density = 1.0 kg/m3                   the gust group (all five lines or none): the air density at the altitude of the gust,
//! mean chord = 1.5 m                    the mean geometric chord,
//! lift curve slope = 5.0                of the whole aircraft or the wing, per radian,
//! gust speed at cruise = 12 m/s         the gust speeds that you type (equivalent airspeed), at the cruise speed
//! gust speed at dive = 6 m/s            and at the dive speed
//! point = 60 m/s at 2.5                 flight points (speed at load factor), as many as you like; or --points POINTS.csv
//! end of the vn
//! ```
//! Stall speed (1 g) from lift: Vs = sqrt(2 (W/S) / (rho0 CLmax)), up and down. The stall line is n = (V / Vs)^2 (and the same down with a minus sign), and it
//! meets the limit load factor at V = Vs sqrt(n_limit): the speed that the manoeuvre speed has to reach or pass (a typed manoeuvre speed below it is a FAIL).
//! The discrete gust with the alleviation factor of Pratt, in SI form: mu = 2 (W/S) / (rho c a g), K = 0.88 mu / (5.3 + mu),
//! dn = K rho0 Ude V a / (2 W/S), n = 1 + dn up and 1 - dn down, g = 9.80665 m/s2, V equivalent airspeed, Ude the typed gust speed. It is held against the typed
//! limit load factors at the cruise and at the dive speed: a gust factor beyond the limit one is a FAIL (the limit load factor would not cover the gust).
//! Without the gust group the gust checks are Not checked. The cruise speed has to be at or below the dive speed, and the manoeuvre speed too.
//! A flight point is inside when its speed is at most the dive speed and its load factor is between the stall line and the limit load factor of each side
//! (the shape is a simple one: the negative limit is not reduced between cruise and dive). Outside it says why: above the dive speed (margin in m/s), below
//! the stall speed for that load factor, or beyond a limit load factor (margins in load factor, g). A point exactly on a line passes.
//! The points CSV has the columns name (optional), speed (with a unit in the heading or the cell) and load factor, and ends with the line `end of the points`.
//!
//! Numbers that are most likely a wrong unit are refused, not drawn: a speed over 1000 m/s of equivalent airspeed, a sea level density outside
//! 0.5 to 2 kg/m3, a density at the gust over 2 kg/m3, a CLmax over 10, a lift curve slope outside 0.5 to 8 per radian (one per degree is
//! near 0.1), a mean chord outside 0.05 to 50 m, and a limit load factor beyond 20 either way. A stall speed above the dive speed is refused:
//! no envelope is left between them. Numbers that come out too large to be a number refuse the file too. At most 500 flight points are taken.
//!
//! The drawing (row 197): `plot` lays the diagram out once, and the window and the SVG of `--svg` both draw that one layout. It shows the two stall
//! lines, the two limit load factors, the dive line, the typed VA, VC and VD, the gust lines when the gust group is typed, the corners with their
//! speed and load factor, and each flight point with its word and its margin. A file that is refused draws nothing.

use quarter_units::{number, Kind};
use serde_json::{json, Value};

use crate::field::{items, plain, pos, Book, Got};
use crate::margins::Say;
use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const HEADER: &str = "Statics vn 1";
pub const END: &str = "end of the vn";
pub const END_POINTS: &str = "end of the points";
pub const ENDS: &str = "vn";
const USAGE: &str = "usage: statics vn FILE.vn [--points POINTS.csv] [--svg DRAWING.svg] [--json]\n";
const G: f64 = 9.80665;
/// The fastest equivalent airspeed that is taken, in m/s. Above it the unit is most likely wrong.
const FASTEST: f64 = 1000.;
/// The largest limit load factor, either way. Above it the number is most likely wrong.
const MOST_N: f64 = 20.;
/// The most flight points in one diagram, from the file and the points file together.
const MOST_POINTS: usize = 500;
const KNOWN: &str = "title, wing loading, sea level density, clmax up, clmax down, limit load factor up, limit load factor down, manoeuvre speed, cruise speed, dive speed, density, mean chord, lift curve slope, gust speed at cruise, gust speed at dive, point";
pub const NOTE: &str = "The formulas are from memory and were not checked against a book here. Nothing here shows compliance with a regulation: the limit load factors, the speeds and the gust speeds are typed by you, and no rule is read or applied.";

/// The example of the window: made up, with one point inside, one below the stall line, and a gust at cruise that passes the limit down.
pub const EXAMPLE: &str = "Statics vn 1\ntitle = made-up light aircraft\nwing loading = 700 Pa\nsea level density = 1.225 kg/m3\nclmax up = 1.6\nclmax down = 1.0\nlimit load factor up = 3.8\nlimit load factor down = -1.5\nmanoeuvre speed = 55 m/s\ncruise speed = 70 m/s\ndive speed = 90 m/s\ndensity = 1.0 kg/m3\nmean chord = 1.5 m\nlift curve slope = 5.0\ngust speed at cruise = 12 m/s\ngust speed at dive = 6 m/s\npoint = 60 m/s at 2.5\npoint = 30 m/s at 2.0\nend of the vn\n";

struct Gust {
    rho: f64,
    chord: f64,
    a: f64,
    ude_c: f64,
    ude_d: f64,
}

struct Spec {
    title: Option<String>,
    ws: f64,
    rho0: f64,
    cl_up: f64,
    cl_dn: f64,
    n_up: f64,
    n_dn: f64,
    va: f64,
    vc: f64,
    vd: f64,
    gust: Option<Gust>,
    points: Vec<(String, f64, f64)>,
}

/// The gust of the Pratt formula, worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct GustLines {
    pub mass_ratio: f64,
    pub alleviation: f64,
    /// The load factor added by the gust at the cruise speed and at the dive speed.
    pub dn_cruise: f64,
    pub dn_dive: f64,
}

/// A flight point and what it was found to be.
#[derive(Debug, Clone)]
pub struct Point {
    pub name: String,
    pub speed: f64,
    pub n: f64,
    pub check: Check,
}

/// A corner of the outline, as the drawing labels it.
#[derive(Debug, Clone, PartialEq)]
pub struct Corner {
    pub mark: &'static str,
    pub name: &'static str,
    pub speed: f64,
    pub n: f64,
}

impl Corner {
    /// "A 52.1 m/s, n 3.8".
    pub fn label(&self) -> String {
        format!("{} {} m/s, n {}", self.mark, number(self.speed), number(self.n))
    }
}

/// The V-n diagram of one file, worked out. Speeds in m/s of equivalent airspeed, load factors in g.
#[derive(Debug, Clone)]
pub struct Diagram {
    pub title: Option<String>,
    pub ws: f64,
    pub rho0: f64,
    pub cl_up: f64,
    pub cl_dn: f64,
    pub n_up: f64,
    pub n_dn: f64,
    pub va: f64,
    pub vc: f64,
    pub vd: f64,
    pub vs_up: f64,
    pub vs_dn: f64,
    /// Where the stall line meets the limit load factor, up and down.
    pub va_up: f64,
    pub va_dn: f64,
    pub gust: Option<GustLines>,
    pub points: Vec<Point>,
    pub checks: Vec<Check>,
    pub code: i32,
}

fn speed(name: &str, g: &Got) -> Result<f64, String> {
    let v = pos(name, g, Kind::SPEED)?;
    too_fast(name, v).map_err(|e| format!("line {}: {e}", g.0))
}

fn too_fast(name: &str, v: f64) -> Result<f64, String> {
    if v > FASTEST {
        return Err(format!("the {name} is {} m/s ({} km/h) of equivalent airspeed, over {} m/s: check the unit. Nothing is drawn for it.", number(v), number(v * 3.6), number(FASTEST)));
    }
    Ok(v)
}

fn parse(text: &str) -> Result<Spec, String> {
    let mut b = Book::new(items(text, HEADER, END, "V-n")?);
    let title = b.once("title")?.map(|g| g.1);
    let g = b.need("wing loading", "Type the weight over the wing area, in Pa or lbf/ft2.")?;
    let ws = pos("wing loading", &g, Kind::PRESSURE)?;
    let g = b.need("sea level density", "Type it, for example 1.225 kg/m3 for the standard atmosphere: nothing is assumed.")?;
    let rho0 = pos("sea level density", &g, Kind::DENSITY)?;
    if !(0.5..=2.).contains(&rho0) {
        return Err(format!("line {}: the sea level density is {} kg/m3. The air at sea level is near 1.225 kg/m3: check the unit.", g.0, number(rho0)));
    }
    let g = b.need("clmax up", "Type the largest lift coefficient.")?;
    let cl_up = pos("clmax up", &g, Kind::NUMBER)?;
    let g2 = b.need("clmax down", "Type the largest lift coefficient upside down, as a positive number.")?;
    let cl_dn = pos("clmax down", &g2, Kind::NUMBER)?;
    for (v, g) in [(cl_up, &g), (cl_dn, &g2)] {
        if v > 10. {
            return Err(format!("line {}: a CLmax of {} is more than any wing gives (over 10): check the number.", g.0, number(v)));
        }
    }
    let g = b.need("limit load factor up", "Type it.")?;
    let n_up = plain("limit load factor up", &g)?;
    if n_up <= 1. { return Err(format!("line {}: the limit load factor up has to be more than 1.", g.0)) }
    if n_up > MOST_N { return Err(format!("line {}: a limit load factor up of {} is more than any aircraft is built for (over {}): check the number.", g.0, number(n_up), number(MOST_N))) }
    let g = b.need("limit load factor down", "Type it, a number below 0.")?;
    let n_dn = plain("limit load factor down", &g)?;
    if n_dn >= 0. { return Err(format!("line {}: the limit load factor down has to be below 0.", g.0)) }
    if n_dn < -MOST_N { return Err(format!("line {}: a limit load factor down of {} is more than any aircraft is built for (below -{}): check the number.", g.0, number(n_dn), number(MOST_N))) }
    let g = b.need("manoeuvre speed", "Type it with a unit.")?;
    let va = speed("manoeuvre speed", &g)?;
    let g = b.need("cruise speed", "Type it with a unit.")?;
    let vc = speed("cruise speed", &g)?;
    let g = b.need("dive speed", "Type it with a unit.")?;
    let vd = speed("dive speed", &g)?;
    let (d, c, a, uc, ud) = (b.once("density")?, b.once("mean chord")?, b.once("lift curve slope")?, b.once("gust speed at cruise")?, b.once("gust speed at dive")?);
    let gust = match (d, c, a, uc, ud) {
        (None, None, None, None, None) => None,
        (Some(d), Some(c), Some(a), Some(uc), Some(ud)) => {
            let rho = pos("density", &d, Kind::DENSITY)?;
            if rho > 2. {
                return Err(format!("line {}: the density at the gust is {} kg/m3, more than the air anywhere (over 2 kg/m3): check the unit.", d.0, number(rho)));
            }
            let chord = pos("mean chord", &c, Kind::LENGTH)?;
            if !(0.05..=50.).contains(&chord) {
                return Err(format!("line {}: a mean chord of {} m is not one of an aircraft (0.05 to 50 m): check the unit.", c.0, number(chord)));
            }
            let slope = pos("lift curve slope", &a, Kind::NUMBER)?;
            if !(0.5..=8.).contains(&slope) {
                return Err(format!("line {}: a lift curve slope of {} is not one of a wing, which is 0.5 to 8 per radian (2 pi is 6.28). One per degree is near 0.1: multiply it by 57.3.", a.0, number(slope)));
            }
            Some(Gust { rho, chord, a: slope, ude_c: speed("gust speed at cruise", &uc)?, ude_d: speed("gust speed at dive", &ud)? })
        }
        (d, c, a, uc, ud) => {
            let missing: Vec<&str> = [(d.is_none(), "density"), (c.is_none(), "mean chord"), (a.is_none(), "lift curve slope"), (uc.is_none(), "gust speed at cruise"), (ud.is_none(), "gust speed at dive")].iter().filter(|x| x.0).map(|x| x.1).collect();
            return Err(format!("the gust group is not whole: the lines {} are missing. Type all five, or none of them.", missing.join(", ")));
        }
    };
    let mut points = vec![];
    for (i, g) in b.many("point").into_iter().enumerate() {
        let Some((s, n)) = g.1.split_once(" at ") else { return Err(format!("line {}: a point is written as \"60 m/s at 2.5\".", g.0)) };
        let v = speed("point speed", &(g.0, s.trim().to_string()))?;
        let n = shared::plain(n, "load factor of the point").map_err(|e| format!("line {}: {e}", g.0))?;
        points.push((format!("point {}", i + 1), v, n));
    }
    if points.len() > MOST_POINTS { return Err(format!("there are {} points, more than {MOST_POINTS}: split them into more files.", points.len())) }
    b.finish(KNOWN)?;
    if vc > vd { return Err("the cruise speed is above the dive speed.".into()) }
    if va > vd { return Err("the manoeuvre speed is above the dive speed.".into()) }
    Ok(Spec { title, ws, rho0, cl_up, cl_dn, n_up, n_dn, va, vc, vd, gust, points })
}

fn read_points(text: &str) -> Result<Vec<(String, f64, f64)>, String> {
    let cols: [(&str, &[&str]); 3] = [("name", &["name", "point", "case"]), ("speed", &["speed", "airspeed", "v", "eas"]), ("n", &["n", "loadfactor", "g", "nz"])];
    let t = tab::read_with(text, END_POINTS, "points file", &cols, |c| match c { "speed" => &[Kind::SPEED], _ => &[] })?;
    if t.at[1].is_none() || t.at[2].is_none() { return Err("the points file needs the columns speed and load factor.".into()) }
    let unit = shared::col_unit(&t, 1, &None)?;
    let mut out: Vec<(String, f64, f64)> = vec![];
    for (i, r) in t.rows.iter().enumerate() {
        let at = |m: String| format!("line {}: {m}", r.line);
        let name = if t.cell(r, 0).is_empty() { format!("point {}", i + 1) } else { t.cell(r, 0).to_string() };
        if out.iter().any(|p| p.0.eq_ignore_ascii_case(&name)) { return Err(at(format!("the point \"{name}\" is there twice."))) }
        let v = shared::cell(t.cell(r, 1), Kind::SPEED, &unit, "speed", "a unit in the heading").map_err(&at)?;
        if v <= 0. { return Err(at("the speed is 0 or negative.".into())) }
        too_fast("speed", v).map_err(&at)?;
        let n = shared::plain(t.cell(r, 2), "load factor").map_err(&at)?;
        out.push((name, v, n));
    }
    Ok(out)
}

/// Reads a V-n file (and a points file, by its name and its text) and works the diagram out. The error names the file it is about.
pub fn read(name: &str, text: &str, points: Option<(&str, &str)>) -> Result<Diagram, String> {
    let mut s = parse(text).map_err(|e| format!("{name}: {e}"))?;
    if let Some((p, t)) = points {
        let more = read_points(t).map_err(|e| format!("{p}: {e}"))?;
        for m in more {
            if s.points.iter().any(|q| q.0.eq_ignore_ascii_case(&m.0)) { return Err(format!("{p}: the point \"{}\" is also in the V-n file.", m.0)) }
            s.points.push(m);
        }
        if s.points.len() > MOST_POINTS { return Err(format!("{p}: with the points of the V-n file there are {} points, more than {MOST_POINTS}: split them into more files.", s.points.len())) }
    }
    work(s).map_err(|e| format!("{name}: {e}"))
}

fn work(s: Spec) -> Result<Diagram, String> {
    let vs_up = (2. * s.ws / (s.rho0 * s.cl_up)).sqrt();
    let vs_dn = (2. * s.ws / (s.rho0 * s.cl_dn)).sqrt();
    let (va_up, va_dn) = (vs_up * s.n_up.sqrt(), vs_dn * (-s.n_dn).sqrt());
    let gust = s.gust.as_ref().map(|g| {
        let mu = 2. * s.ws / (g.rho * g.chord * g.a * G);
        let k = 0.88 * mu / (5.3 + mu);
        let dn = |ude: f64, v: f64| k * s.rho0 * ude * v * g.a / (2. * s.ws);
        GustLines { mass_ratio: mu, alleviation: k, dn_cruise: dn(g.ude_c, s.vc), dn_dive: dn(g.ude_d, s.vd) }
    });
    let mut all = vec![vs_up, vs_dn, va_up, va_dn];
    if let Some(g) = &gust { all.extend([g.mass_ratio, g.alleviation, g.dn_cruise, g.dn_dive]) }
    if all.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err("the numbers are too large or too small: a stall speed or a gust factor is not a number. Nothing was drawn.".into());
    }
    if vs_up > s.vd {
        return Err(format!("the stall speed (1 g) is {} m/s, above the dive speed {} m/s, so no envelope is left between them. Check the wing loading, the CLmax and their units. Nothing was drawn.", number(vs_up), number(s.vd)));
    }
    let ms = |v: f64| format!("{} m/s", number(v));
    let mut checks: Vec<Check> = vec![];
    checks.push(Check::at_least("manoeuvre speed against the stall line at the limit load factor up", s.va, va_up, "m/s", format!("typed {} against Vs {} x sqrt({}) = {}", ms(s.va), ms(vs_up), number(s.n_up), ms(va_up))));
    match &gust {
        None => {
            for n in ["gust at the cruise speed, up", "gust at the cruise speed, down", "gust at the dive speed, up", "gust at the dive speed, down"] {
                checks.push(Check::not_checked(n, "no gust group was typed (density, mean chord, lift curve slope, the two gust speeds)."));
            }
        }
        Some(g) => {
            for (label, d, v) in [("cruise", g.dn_cruise, s.vc), ("dive", g.dn_dive, s.vd)] {
                checks.push(Check::at_most(format!("gust at the {label} speed, up"), 1. + d, s.n_up, "g", format!("n = 1 + {} = {} at {} against the limit load factor up {}", number(d), number(1. + d), ms(v), number(s.n_up))));
                checks.push(Check::at_least(format!("gust at the {label} speed, down"), 1. - d, s.n_dn, "g", format!("n = 1 - {} = {} at {} against the limit load factor down {}", number(d), number(1. - d), ms(v), number(s.n_dn))));
            }
        }
    }
    let mut points = vec![];
    for (name, v, n) in &s.points {
        let label = format!("{name}, {} at n {}", ms(*v), number(*n));
        let c = if *v > s.vd * (1. + 1e-12) {
            Check::at_most(label, *v, s.vd, "m/s", format!("above the dive speed {} by {}", ms(s.vd), ms(v - s.vd)))
        } else {
            let (stall_up, stall_dn) = ((v / vs_up).powi(2), -(v / vs_dn).powi(2));
            let (upper, lower) = (stall_up.min(s.n_up), stall_dn.max(s.n_dn));
            let tol = 1e-12 * n.abs().max(1.);
            if *n > upper + tol {
                let why = if stall_up < s.n_up { format!("below the stall speed for this load factor: it needs {} or more, the stall line allows n {} at this speed", ms(vs_up * n.sqrt()), number(stall_up)) } else { format!("above the limit load factor {}", number(s.n_up)) };
                Check::at_most(label, *n, upper, "g", why)
            } else if *n < lower - tol {
                let why = if stall_dn > s.n_dn { format!("below the negative stall line: it needs {} or more, the stall line allows n {} at this speed", ms(vs_dn * (-n).sqrt()), number(stall_dn)) } else { format!("below the limit load factor down {}", number(s.n_dn)) };
                Check::at_least(label, *n, lower, "g", why)
            } else {
                Check::with_margin(label, (upper - n).min(n - lower), s.n_up, "g", format!("inside: n {} is between {} and {} at this speed", number(*n), number(lower), number(upper)))
            }
        };
        checks.push(c.clone());
        points.push(Point { name: name.clone(), speed: *v, n: *n, check: c });
    }
    if s.points.is_empty() { checks.push(Check::not_checked("flight points", "none were typed (point lines or --points), so nothing was held against the diagram.")) }
    let code = verdict::code(&checks);
    Ok(Diagram { title: s.title, ws: s.ws, rho0: s.rho0, cl_up: s.cl_up, cl_dn: s.cl_dn, n_up: s.n_up, n_dn: s.n_dn, va: s.va, vc: s.vc, vd: s.vd, vs_up, vs_dn, va_up, va_dn, gust, points, checks, code })
}

impl Diagram {
    /// The top of the outline at a speed: the stall line, or the limit load factor up where it is lower.
    pub fn upper(&self, v: f64) -> f64 {
        (v / self.vs_up).powi(2).min(self.n_up)
    }

    /// The bottom of the outline at a speed.
    pub fn lower(&self, v: f64) -> f64 {
        (-(v / self.vs_dn).powi(2)).max(self.n_dn)
    }

    /// The corners of the outline that the drawing labels. A corner that would lie past the dive speed is not one: the outline ends there.
    pub fn corners(&self) -> Vec<Corner> {
        let mut out = vec![];
        if self.vs_up <= self.vd {
            out.push(Corner { mark: "Vs", name: "stall speed up (n = 1)", speed: self.vs_up, n: 1. });
        }
        if self.va_up < self.vd {
            out.push(Corner { mark: "A", name: "stall line meets the limit up", speed: self.va_up, n: self.n_up });
        }
        out.push(Corner { mark: "D", name: "dive speed, top", speed: self.vd, n: self.upper(self.vd) });
        out.push(Corner { mark: "E", name: "dive speed, bottom", speed: self.vd, n: self.lower(self.vd) });
        if self.va_dn < self.vd {
            out.push(Corner { mark: "G", name: "stall line meets the limit down", speed: self.va_dn, n: self.n_dn });
        }
        // At n = -1 the negative stall line is on the outline only when the limit down is below -1. At -1 it is the corner G.
        if self.vs_dn <= self.vd && self.n_dn < -1. {
            out.push(Corner { mark: "Vs down", name: "stall speed down (n = -1)", speed: self.vs_dn, n: -1. });
        }
        out
    }

    fn check(&self, name: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.name == name)
    }

    /// What the command line prints.
    pub fn text(&self) -> String {
        let ms = |v: f64| format!("{} m/s", number(v));
        let mut o = format!("V-n diagram{}: wing loading {} Pa, density {} kg/m3, CLmax {} up and {} down, limit load factors {} and {}\n", self.title.as_ref().map_or(String::new(), |t| format!(" of {t}")), number(self.ws), number(self.rho0), number(self.cl_up), number(self.cl_dn), number(self.n_up), number(self.n_dn));
        o += &format!("Stall speed up {}, down {}; the stall line meets the limit up at {} and down at {}; cruise {}, dive {} (equivalent airspeed)\n", ms(self.vs_up), ms(self.vs_dn), ms(self.va_up), ms(self.va_dn), ms(self.vc), ms(self.vd));
        if let Some(g) = &self.gust {
            o += &format!("Gust (Pratt alleviation factor): mass ratio {}, K {}, dn {} at cruise and {} at dive\n", number(g.mass_ratio), number(g.alleviation), number(g.dn_cruise), number(g.dn_dive));
        }
        o += &format!("{NOTE}\n");
        o += &verdict::checks_text(&self.checks);
        o += &format!("Result: {}\n", verdict::result_word(self.code));
        o
    }

    pub fn json(&self) -> Value {
        let mut corners = vec![json!({"name": "stall speed up (n = 1)", "speed": self.vs_up, "load_factor": 1.}), json!({"name": "stall line meets the limit up", "speed": self.va_up, "load_factor": self.n_up}), json!({"name": "cruise speed, limit up", "speed": self.vc, "load_factor": self.n_up}), json!({"name": "dive speed, limit up", "speed": self.vd, "load_factor": self.n_up}), json!({"name": "stall line meets the limit down", "speed": self.va_dn, "load_factor": self.n_dn}), json!({"name": "dive speed, limit down", "speed": self.vd, "load_factor": self.n_dn})];
        let gust = match &self.gust {
            None => json!(null),
            Some(g) => {
                corners.push(json!({"name": "gust line up at cruise", "speed": self.vc, "load_factor": 1. + g.dn_cruise}));
                corners.push(json!({"name": "gust line down at cruise", "speed": self.vc, "load_factor": 1. - g.dn_cruise}));
                corners.push(json!({"name": "gust line up at dive", "speed": self.vd, "load_factor": 1. + g.dn_dive}));
                corners.push(json!({"name": "gust line down at dive", "speed": self.vd, "load_factor": 1. - g.dn_dive}));
                json!({"mass_ratio": g.mass_ratio, "alleviation_factor": g.alleviation, "delta_n_at_cruise": g.dn_cruise, "delta_n_at_dive": g.dn_dive})
            }
        };
        let drawn: Vec<Value> = self.corners().iter().map(|c| json!({"mark": c.mark, "name": c.name, "speed": c.speed, "load_factor": c.n, "label": c.label()})).collect();
        json!({"result": verdict::result_word(self.code), "exit": self.code, "units": {"speed": "m/s", "load_factor": "g"}, "stall_speed_up": self.vs_up, "stall_speed_down": self.vs_dn, "manoeuvre_speed_from_stall_up": self.va_up, "manoeuvre_speed_from_stall_down": self.va_dn,
            "corners": corners, "drawn_corners": drawn, "gust": gust, "note": NOTE, "checks": verdict::checks_json(&self.checks)})
    }
}

/// What a line, a dot or a word of the drawing is, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Axis,
    Grid,
    Edge,
    Speed,
    Gust,
    Pass,
    Fail,
    Open,
}

impl Ink {
    pub fn of(s: Say) -> Ink {
        match s {
            Say::Pass => Ink::Pass,
            Say::Fail => Ink::Fail,
            Say::NotChecked => Ink::Open,
        }
    }

    /// The colour of the SVG.
    pub fn hex(self) -> &'static str {
        match self {
            Ink::Axis => "#333333",
            Ink::Grid => "#e2e2e2",
            Ink::Edge => "#1f4e9a",
            Ink::Speed => "#8a8a8a",
            Ink::Gust => "#a35f00",
            Ink::Pass => "#1a7f37",
            Ink::Fail => "#c62828",
            Ink::Open => "#8a6d00",
        }
    }
}

/// Where a word stands from its point: it starts there, is centred on it, or ends there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub what: String,
    pub ink: Ink,
    pub dashed: bool,
    pub at: Vec<(f64, f64)>,
}

/// A word of the drawing. `kind` is tick, axis, speed, corner, gust, point or note. `y` is the foot of the text.
#[derive(Debug, Clone)]
pub struct Label {
    pub kind: &'static str,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub ink: Ink,
    pub side: Side,
}

#[derive(Debug, Clone)]
pub struct Spot {
    pub what: String,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub ink: Ink,
}

/// The diagram laid out in a box of `width` by `height` points, y down. The window and the SVG draw this.
#[derive(Debug, Clone)]
pub struct Plot {
    pub width: f64,
    pub height: f64,
    /// The outline of what may be flown, to be filled.
    pub outline: Vec<(f64, f64)>,
    pub lines: Vec<Line>,
    pub spots: Vec<Spot>,
    pub labels: Vec<Label>,
}

/// A round step for about six ticks over `span`.
fn step(span: f64) -> f64 {
    let raw = span / 6.;
    let p = 10f64.powf(raw.log10().floor());
    let f = raw / p;
    p * if f <= 1. { 1. } else if f <= 2. { 2. } else if f <= 5. { 5. } else { 10. }
}

pub fn plot(d: &Diagram, width: f64, height: f64) -> Plot {
    let (left, right, top, bottom) = (56., 28., 44., 40.);
    let (cw, ch) = ((width - left - right).max(40.), (height - top - bottom).max(40.));
    let (mut hi, mut lo) = (d.n_up, d.n_dn);
    if let Some(g) = &d.gust {
        let most = g.dn_cruise.max(g.dn_dive);
        (hi, lo) = (hi.max(1. + most), lo.min(1. - most));
    }
    let (span, mut vmax) = (hi - lo, d.vd);
    // A point far off is drawn at the edge, so that the diagram keeps its size.
    for p in &d.points {
        if p.speed <= 1.5 * d.vd {
            vmax = vmax.max(p.speed);
        }
        if p.n <= hi + span / 2. && p.n >= lo - span / 2. {
            (hi, lo) = (hi.max(p.n), lo.min(p.n));
        }
    }
    let pad = (hi - lo) * 0.08;
    let (hi, lo, vmax) = (hi + pad, lo - pad, vmax * 1.08);
    let x = |v: f64| left + v.clamp(0., vmax) / vmax * cw;
    let y = |n: f64| top + (hi - n.clamp(lo, hi)) / (hi - lo) * ch;
    let at = |v: f64, n: f64| (x(v), y(n));
    let (mut lines, mut spots, mut labels) = (vec![], vec![], vec![]);
    // The words that may move so that none lies on another or on a dot.
    let mut loose: Vec<Loose> = vec![];
    let line = |what: &str, ink: Ink, dashed: bool, at: Vec<(f64, f64)>| Line { what: what.to_string(), ink, dashed, at };
    let label = |kind: &'static str, text: String, x: f64, y: f64, ink: Ink, side: Side| Label { kind, text, x, y, ink, side };
    // The grid and its numbers.
    let sx = step(vmax);
    for i in 0..=((vmax / sx).floor() as usize).min(40) {
        let v = i as f64 * sx;
        labels.push(label("tick", number(v), x(v), top + ch + 16., Ink::Axis, Side::Middle));
        if i > 0 {
            lines.push(line(&format!("grid at {} m/s", number(v)), Ink::Grid, false, vec![at(v, lo), at(v, hi)]));
        }
    }
    let sy = step(hi - lo);
    for i in ((lo / sy).ceil() as i64).max(-400)..=((hi / sy).floor() as i64).min(400) {
        let n = i as f64 * sy;
        labels.push(label("tick", number(n), left - 6., y(n) + 4., Ink::Axis, Side::End));
        if i != 0 {
            lines.push(line(&format!("grid at n {}", number(n)), Ink::Grid, false, vec![at(0., n), at(vmax, n)]));
        }
    }
    labels.push(label("axis", "load factor n (g)".into(), 8., 16., Ink::Axis, Side::Start));
    labels.push(label("axis", "equivalent airspeed (m/s)".into(), left + cw / 2., height - 6., Ink::Axis, Side::Middle));
    lines.push(line("n = 0", Ink::Axis, false, vec![at(0., 0.), at(vmax, 0.)]));
    lines.push(line("V = 0", Ink::Axis, false, vec![at(0., lo), at(0., hi)]));
    lines.push(line("n = 1", Ink::Speed, true, vec![at(0., 1.), at(vmax, 1.)]));
    // The outline: the stall lines from 0, the limit load factors, and the dive line.
    let (a, gg) = (d.va_up.min(d.vd), d.va_dn.min(d.vd));
    let up: Vec<(f64, f64)> = (0..=48).map(|i| { let v = a * i as f64 / 48.; at(v, d.upper(v)) }).collect();
    let down: Vec<(f64, f64)> = (0..=48).map(|i| { let v = gg * i as f64 / 48.; at(v, d.lower(v)) }).collect();
    let (top_d, foot_d) = (at(d.vd, d.upper(d.vd)), at(d.vd, d.lower(d.vd)));
    let mut outline = up.clone();
    outline.push(top_d);
    outline.push(foot_d);
    outline.extend(down.iter().rev());
    lines.push(line("positive stall line", Ink::Edge, false, up.clone()));
    lines.push(line("limit load factor up", Ink::Edge, false, vec![*up.last().unwrap_or(&top_d), top_d]));
    lines.push(line("dive speed", Ink::Edge, false, vec![top_d, foot_d]));
    lines.push(line("limit load factor down", Ink::Edge, false, vec![*down.last().unwrap_or(&foot_d), foot_d]));
    lines.push(line("negative stall line", Ink::Edge, false, down.clone()));
    // The typed speeds. VD takes its row first and VA last, so VA moves up when its word would meet the VD word.
    for (name, v, lift, turn) in [("VA", d.va, 18., 2), ("VC", d.vc, 6., 1), ("VD", d.vd, 18., 0)] {
        if name != "VD" {
            lines.push(line(name, Ink::Speed, true, vec![at(v, lo), at(v, hi)]));
        }
        loose.push(Loose { word: labels.len(), turn, dot: x(v), short: None });
        labels.push(label("speed", format!("{name} {} m/s", number(v)), x(v), top - lift, Ink::Speed, Side::Middle));
    }
    // The gust lines from n = 1 at no speed, to the cruise and the dive speed, and between.
    if let Some(g) = &d.gust {
        for (side, sign) in [("up", 1.), ("down", -1.)] {
            let (c, e) = ((d.vc, 1. + sign * g.dn_cruise), (d.vd, 1. + sign * g.dn_dive));
            lines.push(line(&format!("gust line {side} to the cruise speed"), Ink::Gust, true, vec![at(0., 1.), at(c.0, c.1)]));
            lines.push(line(&format!("gust line {side} to the dive speed"), Ink::Gust, true, vec![at(0., 1.), at(e.0, e.1)]));
            lines.push(line(&format!("gust line {side} between cruise and dive"), Ink::Gust, true, vec![at(c.0, c.1), at(e.0, e.1)]));
            for (speed, (v, n)) in [("cruise", c), ("dive", e)] {
                let name = format!("gust at the {speed} speed, {side}");
                let (word, ink) = match d.check(&name) {
                    Some(k) => (said(k), Ink::of(k.say)),
                    None => ("Not checked".into(), Ink::Open),
                };
                let (px, py) = at(v, n);
                spots.push(Spot { what: name.clone(), x: px, y: py, r: 3.5, ink });
                let short = if speed == "cruise" { "VC" } else { "VD" };
                let text = format!("gust n {} at {short}: {word}", number(n));
                // A word that would run off the right edge is written to the left of its dot, so PASS or FAIL is seen.
                let (lx, side) = if px + 6. + wide(&text) > width - EDGE { (px - 6., Side::End) } else { (px + 6., Side::Start) };
                let short = (ink == Ink::Fail).then(|| format!("gust n {} at {short}: FAIL", number(n)));
                loose.push(Loose { word: labels.len(), turn: if short.is_some() { 4 } else { 6 }, dot: px, short });
                labels.push(label("gust", text, lx, py + if sign > 0. { 14. } else { -6. }, ink, side));
            }
        }
    }
    // The corners, with their speed and load factor.
    for c in d.corners() {
        let (px, py) = at(c.speed, c.n);
        spots.push(Spot { what: c.name.to_string(), x: px, y: py, r: 3., ink: Ink::Edge });
        let (dx, dy, side) = match c.mark {
            "Vs" => (6., 14., Side::Start),
            "Vs down" => (6., -6., Side::Start),
            "A" | "D" => (0., -8., Side::Middle),
            _ => (0., 16., Side::Middle),
        };
        loose.push(Loose { word: labels.len(), turn: 5, dot: px, short: None });
        labels.push(label("corner", c.label(), px + dx, py + dy, Ink::Edge, side));
    }
    // The flight points, with their word and margin.
    for p in &d.points {
        let off = p.speed > vmax || p.n > hi || p.n < lo;
        let (px, py) = at(p.speed, p.n);
        let ink = Ink::of(p.check.say);
        spots.push(Spot { what: p.name.clone(), x: px, y: py, r: 5., ink });
        let mut text = format!("{}: {}", p.name, said(&p.check));
        if off {
            text += " (off the drawing)";
        }
        let side = if px > left + cw * 0.6 { Side::End } else { Side::Start };
        let turn = match p.check.say { Say::Fail => 3, Say::NotChecked => 7, Say::Pass => 8 };
        let short = (ink == Ink::Fail).then(|| format!("{}: FAIL{}", p.name, if off { " (off)" } else { "" }));
        loose.push(Loose { word: labels.len(), turn, dot: px, short });
        labels.push(label("point", text, px + if side == Side::End { -9. } else { 9. }, py + 4., ink, side));
    }
    settle(&mut labels, loose, &spots, width, height, top);
    Plot { width, height, outline, lines, spots, labels }
}

/// A word that may move: which label, when its turn comes, the x of what it names, and for a FAIL the word cut to its name.
struct Loose {
    word: usize,
    turn: u8,
    dot: f64,
    short: Option<String>,
}

/// The words are placed one by one so that none lies on another or on a dot and none is cut at an edge. The numbers and titles
/// of the axes stay where they are. Then come the speeds, the FAILs, the corners and the rest: each takes the first of its
/// [`places`] that is free. A FAIL with no free place is cut to its name. A word that still has no place is left out of the
/// drawing and counted in a note at the foot, which counts the FAILs apart. The list under the drawing still has it.
fn settle(labels: &mut Vec<Label>, mut loose: Vec<Loose>, spots: &[Spot], width: f64, height: f64, top: f64) {
    // A word's box: from where to where, and its foot.
    let boxed = |l: &Label| { let (a, b) = span(l); (a, b, l.y) };
    let note = |n: usize, fails: usize| {
        let (text, ink) = if fails > 0 { (format!("{n} left out, {fails} FAIL"), Ink::Fail) } else { (format!("{n} left out, see below"), Ink::Axis) };
        Label { kind: "note", text, x: EDGE, y: height - 6., ink, side: Side::Start }
    };
    let mut taken = vec![];
    for (i, l) in labels.iter_mut().enumerate() {
        if !loose.iter().any(|w| w.word == i) {
            *l = inside(l.clone(), width, height);
            taken.push(boxed(l));
        }
    }
    // The note keeps its place, so that no word is put there. Without a FAIL it is at its longest.
    taken.push(boxed(&note(999, 0)));
    loose.sort_by_key(|w| w.turn);
    let mut out = vec![false; labels.len()];
    let mut fails = 0;
    for w in loose {
        let free = |l: &Label| places(l, w.dot, top).into_iter().map(|p| inside(p, width, height)).find(|p| {
            let (a, b, y) = boxed(p);
            // The letters are taken from 10 points above the foot to 2 below it.
            !taken.iter().any(|&(c, d, z): &(f64, f64, f64)| (y - z).abs() < TALL && a < d + 2. && c < b + 2.)
                && !spots.iter().any(|s| a < s.x + s.r && s.x - s.r < b && y - TALL + 2. < s.y + s.r && s.y - s.r < y + 2.)
        });
        let full = &labels[w.word];
        match free(full).or_else(|| free(&Label { text: w.short.clone()?, ..full.clone() })) {
            Some(p) => {
                taken.push(boxed(&p));
                labels[w.word] = p;
            }
            None => {
                out[w.word] = true;
                fails += usize::from(w.short.is_some());
            }
        }
    }
    let left = out.iter().filter(|o| **o).count();
    let mut now = out.into_iter();
    labels.retain(|_| now.next() != Some(true));
    if left > 0 {
        labels.push(note(left, fails));
    }
}

/// The places a word may take, its own first: there and on the other side of what it names (at x `dot`), then up to four
/// rows lower or higher. A speed word stays over its line and only takes another row above the diagram.
fn places(l: &Label, dot: f64, top: f64) -> Vec<Label> {
    if l.kind == "speed" {
        return [l.y, top - 30., top - 18., top - 6.].iter().map(|&y| Label { y, ..l.clone() }).collect();
    }
    let sides = match l.side {
        Side::Start => vec![(l.x, Side::Start), (2. * dot - l.x, Side::End)],
        Side::End => vec![(l.x, Side::End), (2. * dot - l.x, Side::Start)],
        Side::Middle => vec![(l.x, Side::Middle), (dot + 6., Side::Start), (dot - 6., Side::End)],
    };
    [0., 1., -1., 2., -2., 3., -3., 4., -4.].iter().flat_map(|k| sides.iter().map(move |&(x, side)| Label { x, side, y: l.y + k * ROW, ..l.clone() })).collect()
}

/// Where a word starts and ends.
fn span(l: &Label) -> (f64, f64) {
    let w = wide(&l.text);
    match l.side { Side::Start => (l.x, l.x + w), Side::Middle => (l.x - w / 2., l.x + w / 2.), Side::End => (l.x - w, l.x) }
}

/// A word moved until it is whole inside a drawing of this size.
fn inside(mut l: Label, width: f64, height: f64) -> Label {
    let (a, b) = span(&l);
    if b > width - EDGE {
        l.x -= b - (width - EDGE);
    } else if a < EDGE {
        l.x += EDGE - a;
    }
    l.y = l.y.max(TALL).min(height - 2.);
    l
}

/// The step from one row of words to the next.
const ROW: f64 = 13.;
/// How far a word stays from the edge of the drawing, in points.
const EDGE: f64 = 4.;
/// The height of a word at 11 px: its foot is at least this far down.
const TALL: f64 = 12.;

/// How wide a word is at 11 px, from above: 0.6 of the size for each letter. Helvetica, Arial and the window's font are
/// narrower than that on average, so a word that fits by this fits on the screen.
pub fn wide(text: &str) -> f64 {
    text.chars().count() as f64 * 0.6 * 11.
}

/// "PASS, margin 1.3 g", "FAIL, margin -0.74 g" or "Not checked, the reason".
pub fn said(c: &Check) -> String {
    match (c.say, c.margin) {
        (Say::NotChecked, _) => format!("Not checked, {}", c.detail),
        (s, Some(m)) => format!("{}, margin {} {}", verdict::word(s), number(m), c.unit).trim_end().to_string(),
        (s, None) => verdict::word(s).to_string(),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// The lines of text, cut at a word to at most `most` letters.
fn wrap(text: &str, most: usize) -> Vec<String> {
    let mut out = vec![];
    for l in text.lines() {
        let mut now = String::new();
        for w in l.split(' ') {
            if !now.is_empty() && now.chars().count() + 1 + w.chars().count() > most {
                out.push(std::mem::take(&mut now));
                now.push_str("    ");
            }
            if !now.is_empty() && !now.ends_with("    ") {
                now.push(' ');
            }
            now.push_str(w);
        }
        out.push(now);
    }
    out
}

/// The drawing as an SVG: the diagram, then every line that the command line prints, so the file says what it was checked against.
pub fn svg(d: &Diagram) -> String {
    let (w, h) = (900., 540.);
    let p = plot(d, w, h);
    let words = wrap(&d.text(), 140);
    let all = h + 12. + 16. * words.len() as f64;
    let pts = |v: &[(f64, f64)]| v.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
    let heading = format!("V-n diagram{}", d.title.as_ref().map_or(String::new(), |t| format!(" of {t}")));
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{all}\" viewBox=\"0 0 {w} {all}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"11\">\n");
    s += &format!("<title>{}</title>\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n", esc(&heading));
    s += &format!("<polygon class=\"outline\" points=\"{}\" fill=\"#eaf0fa\" stroke=\"none\"/>\n", pts(&p.outline));
    for l in &p.lines {
        let thick = if l.ink == Ink::Edge { 2. } else { 1. };
        let dash = if l.dashed { " stroke-dasharray=\"5 4\"" } else { "" };
        s += &format!("<polyline class=\"line\" data-what=\"{}\" points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{thick}\"{dash}/>\n", esc(&l.what), pts(&l.at), l.ink.hex());
    }
    for d in &p.spots {
        s += &format!("<circle class=\"spot\" data-what=\"{}\" cx=\"{:.1}\" cy=\"{:.1}\" r=\"{}\" fill=\"{}\"/>\n", esc(&d.what), d.x, d.y, d.r, d.ink.hex());
    }
    for l in &p.labels {
        let anchor = match l.side { Side::Start => "start", Side::Middle => "middle", Side::End => "end" };
        s += &format!("<text class=\"{}\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anchor}\" fill=\"{}\">{}</text>\n", l.kind, l.x, l.y, l.ink.hex(), esc(&l.text));
    }
    for (i, l) in words.iter().enumerate() {
        let ink = if l.starts_with("[PASS]") { Ink::Pass } else if l.starts_with("[FAIL]") { Ink::Fail } else if l.starts_with("[Not checked]") { Ink::Open } else { Ink::Axis };
        s += &format!("<text class=\"words\" x=\"12\" y=\"{:.1}\" fill=\"{}\">{}</text>\n", h + 12. + 16. * i as f64, ink.hex(), esc(l));
    }
    s += "</svg>\n";
    s
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &["--points", "--svg"]) { Ok(a) => a, Err(e) => return bad(e) };
    if let Some(f) = a.get("--svg") {
        if !f.to_ascii_lowercase().ends_with(".svg") {
            return bad(format!("--svg {f}: the name of the drawing has to end with .svg."));
        }
    }
    let run = || -> Result<(String, Value, i32), String> {
        let points = match a.get("--points") { Some(p) => Some((p, read_file(p)?)), None => None };
        let d = read(&a.file, &read_file(&a.file)?, points.as_ref().map(|(p, t)| (*p, t.as_str())))?;
        let (mut o, mut j) = (d.text(), d.json());
        if let Some(f) = a.get("--svg") {
            // A drawing that is there already may have been handed in: it is not written over.
            std::fs::OpenOptions::new().write(true).create_new(true).open(f).and_then(|mut o| std::io::Write::write_all(&mut o, svg(&d).as_bytes())).map_err(|e| format!("{f} was not written: {e}"))?;
            o += &format!("Drawing saved: {f}\n");
            j["drawing"] = json!(f);
        }
        Ok((o, j, d.code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
