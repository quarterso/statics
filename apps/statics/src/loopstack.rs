//! Row 45: a tolerance stack in two or three directions, with angles and rotations: a loop of pieces, each a length in a
//! direction, and limits on the x, y and z of where the loop ends.
//!
//! `part = NAME; 50 mm +0.1 -0.1; angle 30 0.5 [; tilt 10 0.2] [; roll 90 1]` points the piece at 30 degrees from x in the x-y plane,
//! give or take 0.5, and 10 degrees out of the plane. `turn 90 0.5` in place of `angle` turns it from the piece before,
//! so a rotation error carries to every piece after it.
//! With `tilt` or `roll A T` in the loop, `turn` is about the piece before as it stands: its tilt, its roll (about its own length) and
//! their errors carry too. A piece has the frame Rz(angle) Ry(-tilt) Rx(roll), after the frame of the piece before when it is a `turn`.
//!
//! Worst case is the interval of each term added up. With `angle` only, each piece stands alone and the interval is the
//! true worst case. With `turn` the pieces share angle errors, so the interval can be wider than the truth: a PASS
//! still holds, and a FAIL is only told when a tried combination really is outside.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{self, segs, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics loop 1";
pub const END: &str = "end of the loop";

struct Piece {
    lo: f64,
    hi: f64,
    /// Nominal and give or take, in degrees. `turn` adds to the piece before.
    az: (f64, f64),
    turn: bool,
    el: (f64, f64),
    /// About its own length: it moves only the pieces that turn after it.
    roll: (f64, f64),
}

/// The smallest and largest cosine over an interval of degrees.
fn cos_range(a: f64, t: f64) -> (f64, f64) {
    let (x, y) = (a - t, a + t);
    let c = [x.to_radians().cos(), y.to_radians().cos()];
    let (mut lo, mut hi) = (c[0].min(c[1]), c[0].max(c[1]));
    if (x / 360.).ceil() * 360. <= y {
        hi = 1.;
    }
    if ((x - 180.) / 360.).ceil() * 360. + 180. <= y {
        lo = -1.;
    }
    (lo, hi)
}

fn times(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
    (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

type M = [[f64; 3]; 3];
type Range = (f64, f64);
const SAME: M = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

fn after(a: &M, b: &M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|k| (0..3).map(|n| a[i][n] * b[n][k]).sum()))
}

/// Rz(az) Ry(-el) Rx(roll), in degrees: its first column is the way of the piece.
fn frame(az: f64, el: f64, roll: f64) -> M {
    let ((sa, ca), (se, ce), (sr, cr)) = (az.to_radians().sin_cos(), el.to_radians().sin_cos(), roll.to_radians().sin_cos());
    after(&after(&[[ca, -sa, 0.], [sa, ca, 0.], [0., 0., 1.]], &[[ce, 0., -se], [0., 1., 0.], [se, 0., ce]]), &[[1., 0., 0.], [0., cr, -sr], [0., sr, cr]])
}

/// Every value that each cell of the product can have, and maybe more, but never less.
fn after_range(a: &[[Range; 3]; 3], b: &[[Range; 3]; 3]) -> [[Range; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|k| {
        let s = (0..3).map(|n| times(a[i][n], b[n][k])).fold((0., 0.), |s, v| (s.0 + v.0, s.1 + v.1));
        // The cell of a rotation is a cosine.
        (s.0.max(-1.), s.1.min(1.))
    }))
}

fn frame_range(az: Range, el: Range, roll: Range) -> [[Range; 3]; 3] {
    let cos = |a: Range| cos_range(a.0, a.1);
    let sin = |a: Range| cos_range(a.0 - 90., a.1);
    let minus = |r: Range| (-r.1, -r.0);
    let (zero, one) = ((0., 0.), (1., 1.));
    let z = [[cos(az), minus(sin(az)), zero], [sin(az), cos(az), zero], [zero, zero, one]];
    let y = [[cos(el), zero, minus(sin(el))], [zero, one, zero], [sin(el), zero, cos(el)]];
    let x = [[one, zero, zero], [zero, cos(roll), minus(sin(roll))], [zero, sin(roll), cos(roll)]];
    after_range(&after_range(&z, &y), &x)
}

/// The way of each piece, for an error of angle, tilt and roll of each.
fn ways(p: &[Piece], err: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut now = SAME;
    p.iter().zip(err).map(|(q, e)| {
        let own = frame(q.az.0 + e[0], q.el.0 + e[1], q.roll.0 + e[2]);
        now = if q.turn { after(&now, &own) } else { own };
        [now[0][0], now[1][0], now[2][0]]
    }).collect()
}

/// Where the loop ends, for a length and the errors of each piece.
fn end(p: &[Piece], len: &[f64], err: &[[f64; 3]]) -> [f64; 3] {
    ways(p, err).iter().zip(len).fold([0.; 3], |s, (w, l)| [s[0] + l * w[0], s[1] + l * w[1], s[2] + l * w[2]])
}

fn angle(name: &str, line: usize, s: &str) -> Result<(f64, f64), String> {
    let v: Vec<&str> = s.split_whitespace().collect();
    let [a, t] = v[..] else { return Err(format!("line {line}: {name} is two numbers in degrees: the angle and its give or take.")) };
    let (a, t) = (field::bare(name, line, a)?, field::bare(name, line, t)?);
    if t < 0. || t >= 90. {
        return Err(format!("line {line}: the give or take of {name} is from 0 to under 90 degrees."));
    }
    Ok((a, t))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "loop stack")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut p: Vec<Piece> = vec![];
    for (l, v) in b.many("part") {
        let s = segs(&v);
        if !(3..=5).contains(&s.len()) {
            return Err(format!("line {l}: a part is name; length +plus -minus; angle A T (or turn A T); and, for 3 directions, tilt A T, and roll A T."));
        }
        let t = crate::oring::tolerance(s[0], &(l, s[1].to_string()))?;
        let (az, turn) = if let Some(a) = s[2].strip_prefix("angle ") {
            (angle("angle", l, a)?, false)
        } else if let Some(a) = s[2].strip_prefix("turn ") {
            (angle("turn", l, a)?, true)
        } else {
            return Err(format!("line {l}: \"{}\" has to be angle A T or turn A T.", s[2]));
        };
        let (mut el, mut roll) = (None, None);
        for x in &s[3..] {
            let (name, slot, v) = if let Some(v) = x.strip_prefix("tilt ") {
                ("tilt", &mut el, v)
            } else if let Some(v) = x.strip_prefix("roll ") {
                ("roll", &mut roll, v)
            } else {
                return Err(format!("line {l}: \"{x}\" has to be tilt A T or roll A T."));
            };
            if slot.replace(angle(name, l, v)?).is_some() {
                return Err(format!("line {l}: {name} is there twice."));
            }
        }
        p.push(Piece { lo: t.lo * 1e3, hi: t.hi * 1e3, az, turn, el: el.unwrap_or((0., 0.)), roll: roll.unwrap_or((0., 0.)) });
    }
    if p.len() < 2 || p.len() > 200 {
        return Err("a loop has from 2 to 200 parts.".into());
    }
    let mut limits = vec![];
    for axis in ["x", "y", "z"] {
        let g = b.once(&format!("limit {axis}"))?;
        limits.push(match g {
            Some((l, v)) => {
                let s = segs(&v);
                let [lo, hi] = s[..] else { return Err(format!("line {l}: a limit is least; most, each with its unit.")) };
                let (lo, hi) = (job::q("least", l, lo, Kind::LENGTH)? * 1e3, job::q("most", l, hi, Kind::LENGTH)? * 1e3);
                if lo > hi {
                    return Err(format!("line {l}: the least is above the most."));
                }
                Some((lo, hi))
            }
            None => None,
        });
    }
    b.finish("title, part, limit x, limit y, limit z")?;

    let n = p.len();
    let chain = p.iter().any(|q| q.turn);
    let space = p.iter().any(|q| q.el != (0., 0.) || q.roll != (0., 0.));
    // Interval of each axis: each piece is a length times cosines, over its own intervals.
    let mut bound = [(0., 0.); 3];
    let (mut a, mut at) = (0., 0.);
    let mut now = frame_range((0., 0.), (0., 0.), (0., 0.));
    for q in &p {
        if chain && space {
            // The frames of the pieces one after the other, each cell with all the values it can have.
            let own = frame_range(q.az, q.el, q.roll);
            now = if q.turn { after_range(&now, &own) } else { own };
            for k in 0..3 {
                let t = times((q.lo, q.hi), now[k][0]);
                bound[k].0 += t.0;
                bound[k].1 += t.1;
            }
            continue;
        }
        a = if q.turn { a } else { 0. } + q.az.0;
        at = if q.turn { at } else { 0. } + q.az.1;
        let len = (q.lo, q.hi);
        let ce = cos_range(q.el.0, q.el.1);
        let terms = [times(times(len, ce), cos_range(a, at)), times(times(len, ce), cos_range(a - 90., at)), times(len, cos_range(q.el.0 - 90., q.el.1))];
        for k in 0..3 {
            bound[k].0 += terms[k].0;
            bound[k].1 += terms[k].1;
        }
    }
    let mid: Vec<f64> = p.iter().map(|q| (q.lo + q.hi) / 2.).collect();
    let zero = vec![[0.; 3]; n];
    let nom = end(&p, &mid, &zero);
    // RSS, linear about the middle of every length: one give or take moved at a time.
    let mut rss = [0.; 3];
    for i in 0..n {
        for (var, t) in [(0, p[i].az.1), (1, p[i].el.1), (2, p[i].roll.1), (3, (p[i].hi - p[i].lo) / 2.)] {
            if t == 0. {
                continue;
            }
            let at = |s: f64| {
                let (mut len, mut err) = (mid.clone(), zero.clone());
                if var == 3 { len[i] += s * t } else { err[i][var] = s * t }
                end(&p, &len, &err)
            };
            let (hi, lo) = (at(1.), at(-1.));
            (0..3).for_each(|k| rss[k] += ((hi[k] - lo[k]) / 2.).powi(2));
        }
    }
    // Combinations tried, to show that a FAIL is real: each angle at its low end, middle or high end (up to 10 of them),
    // and each length at the end that pushes the axis further.
    let free: Vec<(usize, usize, f64)> = (0..n).flat_map(|i| [(i, 0, p[i].az.1), (i, 1, p[i].el.1), (i, 2, p[i].roll.1)]).filter(|v| v.2 > 0.).take(10).collect();
    let mut seen = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for code in 0..3usize.pow(free.len() as u32) {
        let (mut err, mut c) = (zero.clone(), code);
        for &(i, var, t) in &free {
            err[i][var] = ((c % 3) as f64 - 1.) * t;
            c /= 3;
        }
        let one = ways(&p, &err);
        for k in 0..3 {
            let lo: f64 = (0..n).map(|i| one[i][k] * if one[i][k] > 0. { p[i].lo } else { p[i].hi }).sum();
            let hi: f64 = (0..n).map(|i| one[i][k] * if one[i][k] > 0. { p[i].hi } else { p[i].lo }).sum();
            seen[k] = (seen[k].0.min(lo), seen[k].1.max(hi));
        }
    }
    let mut j = Job::new(format!("Stack in {} directions {title}", if space { 3 } else { 2 }));
    let snap = |v: f64| if v.abs() < 1e-9 { 0. } else { v };
    for (k, axis) in ["x", "y", "z"].iter().enumerate() {
        if k == 2 && bound[2] == (0., 0.) && limits[2].is_none() {
            continue;
        }
        j.value(format!("{axis} nominal (middle sizes)"), snap(nom[k]), "mm");
        j.value(format!("{axis} worst case least"), snap(bound[k].0), "mm");
        j.value(format!("{axis} worst case most"), snap(bound[k].1), "mm");
        j.value(format!("{axis} RSS give or take"), rss[k].sqrt(), "mm");
        let name = format!("{axis} worst case");
        let Some((lo, hi)) = limits[k] else {
            j.checks.push(Check::not_checked(name, "no limit was typed."));
            continue;
        };
        let out = |v: (f64, f64)| (v.0 - lo).min(hi - v.1);
        let why = format!("{} to {} mm against {} to {} mm", number(snap(bound[k].0)), number(snap(bound[k].1)), number(lo), number(hi));
        if out(bound[k]) >= -1e-9 {
            j.checks.push(Check::with_margin(name, out(bound[k]).max(0.), 1., "mm", why));
        } else if !chain || out(seen[k]) < -1e-9 {
            j.checks.push(Check::with_margin(name, out(if chain { seen[k] } else { bound[k] }), 1., "mm", why));
        } else {
            j.checks.push(Check::not_checked(name, format!("{why}: the outer bound leaves the limit, but no tried combination does.")));
        }
    }
    j.notes.push("RSS is linear about the middle sizes, told and never a pass. Rigid pieces; joint play is a piece of its own.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("loop", argv, run)
}
