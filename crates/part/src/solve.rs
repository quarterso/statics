//! Works out where the points of a sketch are, so that all its rules hold: damped Newton steps on the sum of squares, each
//! as short as it can be, so the drawing stays close to how it was. A size that changed goes to its new value in small
//! steps, so nothing jumps to its mirror image. What cannot be met is never given back as if it were.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use crate::sketch::{Item, Rule, Sketch};

/// The most unknowns in one equation.
const W: usize = 8;
/// No rule is further off than this, in mm.
const CLOSE: f64 = 1e-9;
/// A line shorter than this is none. Rules can be met by shrinking a line to nothing, which is never what is meant, and
/// the last steps towards nothing are slow, so it is well above what numbers could still tell apart.
const GONE: f64 = 1e-3;
/// How many times a rule is looked at in all to find the ones to blame, so that a large sketch does not hold up the window.
const ENOUGH: usize = 1_000_000;
const ROUNDS: usize = 600;
const NONE: usize = usize::MAX;

/// A number that knows how it changes with each unknown of its equation.
#[derive(Clone, Copy)]
struct D(f64, [f64; W]);

impl D {
    fn with(self, v: f64, by: f64) -> D {
        D(v, self.1.map(|x| x * by))
    }
    fn plus(self, o: D, k: f64) -> D {
        D(self.0 + k * o.0, std::array::from_fn(|i| self.1[i] + k * o.1[i]))
    }
    fn times(self, o: D) -> D {
        D(self.0 * o.0, std::array::from_fn(|i| self.1[i] * o.0 + self.0 * o.1[i]))
    }
}

type P = [D; 2];
fn sub(a: P, b: P) -> P {
    [a[0].plus(b[0], -1.), a[1].plus(b[1], -1.)]
}
fn dot(a: P, b: P) -> D {
    a[0].times(b[0]).plus(a[1].times(b[1]), 1.)
}
fn cross(a: P, b: P) -> D {
    a[0].times(b[1]).plus(a[1].times(b[0]), -1.)
}
fn len(a: P) -> D {
    let l = a[0].0.hypot(a[1].0);
    // Two points on one spot have no direction, so one is taken.
    if l < 1e-12 { a[0].with(l, 1.) } else { dot(a, a).with(l, 0.5 / l) }
}
fn unit(a: P) -> P {
    let l = len(a);
    let k = l.with(1. / l.0.max(1e-12), -1. / (l.0 * l.0).max(1e-24));
    [a[0].times(k), a[1].times(k)]
}

#[derive(Clone, Copy, Debug)]
enum How {
    /// The two are the same number.
    Gap,
    /// Two points this far apart.
    Far,
    /// So far to the side, or up, and no matter how far the other way.
    Apart,
    /// A point on a circle.
    Rim,
    /// A point beside a line, at this distance.
    Beside,
    /// A circle beside a line, at its own radius.
    TouchLine,
    /// Two circles side by side, or one in the other.
    Outside,
    Inside,
    /// A line and an arc that go on into each other at a point they share. Asked as a distance it would have no slope there.
    Smooth,
    SmoothArcs,
    Equal,
    Parallel,
    Square,
    Angle,
    Middle,
    MirrorOn,
    MirrorSquare,
    Is,
    /// Towards a place, but less than any rule.
    Pull,
}

#[derive(Clone, Copy)]
struct Eq {
    how: How,
    v: [usize; W],
    /// The line of the sketch that it comes from.
    of: usize,
    /// The size that is wanted, and the one that is drawn.
    size: f64,
    drawn: f64,
    side: f64,
    /// Turns the sine of an angle into millimetres.
    long: f64,
}

impl Eq {
    /// How far off it is, with `k` of the way from the drawn size to the wanted one.
    fn off(&self, x: &[f64], k: f64) -> D {
        let d = |i: usize| { let mut g = [0.; W]; g[i] = 1.; D(x[self.v[i]], g) };
        let p = |i: usize| [d(i), d(i + 1)];
        let way = |i: usize| sub(p(i + 2), p(i));
        let size = self.size + (self.drawn - self.size) * (1. - k);
        let less = |a: D, b: f64| D(a.0 - b, a.1);
        let sine = |a: D| a.with(a.0 * self.long, self.long);
        match self.how {
            How::Gap => d(0).plus(d(1), -1.),
            How::Far => less(len(way(0)), size),
            How::Apart => less(d(1).plus(d(0), -1.), self.side * size),
            How::Rim => len(way(0)).plus(d(4), -1.),
            How::Beside => less(cross(unit(way(0)), sub(p(4), p(0))), self.side * size),
            How::TouchLine => cross(unit(way(0)), sub(p(4), p(0))).plus(d(6), -self.side),
            How::Outside => len(way(0)).plus(d(4), -1.).plus(d(5), -1.),
            How::Inside => len(way(0)).plus(d(4), -self.side).plus(d(5), self.side),
            How::Smooth => sine(dot(unit(way(0)), unit(way(4)))),
            How::SmoothArcs => sine(cross(unit(sub(p(4), p(0))), unit(sub(p(4), p(2))))),
            How::Equal => len(way(0)).plus(len(way(4)), -1.),
            How::Parallel => sine(cross(unit(way(0)), unit(way(4)))),
            How::Square => sine(dot(unit(way(0)), unit(way(4)))),
            How::Angle => {
                let (a, b) = (unit(way(0)), unit(way(4)));
                let (s, c) = (cross(a, b), dot(a, b));
                let turn = s.times(c.with(1., 0.)).with(0., c.0).plus(c, -s.0);
                let off = (s.0.atan2(c.0) - self.side * size + PI).rem_euclid(2. * PI) - PI;
                turn.with(off * self.long, self.long / (s.0 * s.0 + c.0 * c.0).max(1e-24))
            }
            How::Middle => d(0).plus(d(1), 1.).plus(d(2), -2.),
            How::MirrorOn => cross(unit(way(0)), [0, 1].map(|i| { let m = p(4)[i].plus(p(6)[i], 1.); m.with(m.0 / 2., 0.5) }.plus(p(0)[i], -1.))),
            How::MirrorSquare => dot(unit(way(0)), way(4)),
            How::Is => less(d(0), size),
            How::Pull => { let a = less(d(0), self.size); a.with(a.0 * 1e-2, 1e-2) }
        }
    }

    /// The same rule, on the side where things lie in `x`: a distance to the left or the right of a line, a circle in
    /// another or beside it.
    fn faced(self, x: &[f64]) -> Eq {
        let raw = Eq { side: 0., ..self }.off(x, 1.).0;
        let side = if raw < 0. { -1. } else { 1. };
        match self.how {
            How::Beside | How::TouchLine | How::Angle | How::Apart => Eq { side, ..self },
            How::Outside | How::Inside => {
                let (far, r, q) = ((x[self.v[0]] - x[self.v[2]]).hypot(x[self.v[1]] - x[self.v[3]]), x[self.v[4]], x[self.v[5]]);
                if (far - r - q).abs() <= (far - (r - q).abs()).abs() { Eq { how: How::Outside, ..self } } else { Eq { how: How::Inside, side: if r < q { -1. } else { 1. }, ..self } }
            }
            _ => self,
        }
    }

    /// How close it is to having another side, from 0 on, when it could have one.
    fn doubt(&self, x: &[f64]) -> Option<f64> {
        let raw = Eq { side: 0., ..*self }.off(x, 1.).0.abs();
        match self.how {
            How::Angle => Some((raw / self.long).min(PI - raw / self.long)),
            How::Beside | How::Apart if self.size > 0. => Some(raw / self.size),
            How::TouchLine => Some(raw / x[self.v[6]].max(1e-9)),
            _ => None,
        }
    }

    fn many(&self) -> usize {
        self.v.iter().position(|v| *v == NONE).unwrap_or(W)
    }
}

/// The unknowns in an order that keeps neighbours together, and how far back each one reaches.
struct Band {
    at: Vec<usize>,
    from: Vec<usize>,
    start: Vec<usize>,
}

impl Band {
    fn of(eqs: &[Eq], n: usize) -> Band {
        let mut near: Vec<Vec<usize>> = vec![vec![]; n];
        for e in eqs {
            let v: Vec<usize> = e.v[..e.many()].iter().copied().filter(|v| *v > 1).collect();
            for a in &v {
                near[*a].extend(v.iter().filter(|b| *b != a));
            }
        }
        near.iter_mut().for_each(|l| { l.sort_unstable(); l.dedup() });
        let mut line: Vec<usize> = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        let mut firsts: Vec<usize> = (0..n).collect();
        firsts.sort_by_key(|v| near[*v].len());
        for f in firsts {
            let mut next = line.len();
            if !std::mem::replace(&mut seen[f], true) {
                line.push(f);
            }
            while next < line.len() {
                let mut more: Vec<usize> = near[line[next]].iter().copied().filter(|v| !seen[*v]).collect();
                more.sort_by_key(|v| near[*v].len());
                more.iter().for_each(|v| seen[*v] = true);
                line.extend(more);
                next += 1;
            }
        }
        let mut at = vec![0; n];
        line.iter().rev().enumerate().for_each(|(i, v)| at[*v] = i);
        let mut from: Vec<usize> = (0..n).collect();
        for (v, l) in near.iter().enumerate() {
            from[at[v]] = l.iter().map(|b| at[*b]).min().unwrap_or(n).min(at[v]);
        }
        let start = from.iter().enumerate().scan(0, |s, (i, f)| { let was = *s; *s += i - f + 1; Some(was) }).collect();
        Band { at, from, start }
    }

    /// Solves (JᵀJ + damp) d = -Jᵀr in place, with Cholesky along the band.
    fn step(&self, sum: &[f64], damp: f64, push: &[f64]) -> Option<Vec<f64>> {
        let (mut a, mut b, n) = (sum.to_vec(), push.to_vec(), push.len());
        let row = |i: usize| self.start[i]..self.start[i] + i - self.from[i] + 1;
        for i in 0..n {
            let (done, mine) = a.split_at_mut(self.start[i]);
            let mine = &mut mine[..i - self.from[i] + 1];
            for j in self.from[i]..i {
                let lo = self.from[i].max(self.from[j]);
                let other = &done[row(j)];
                let s: f64 = mine[lo - self.from[i]..j - self.from[i]].iter().zip(&other[lo - self.from[j]..]).map(|(x, y)| x * y).sum();
                mine[j - self.from[i]] = (mine[j - self.from[i]] - s) / other[j - self.from[j]];
            }
            let (last, rest) = mine.split_last_mut()?;
            let s = *last + damp - rest.iter().map(|x| x * x).sum::<f64>();
            if s.is_nan() || s <= 0. {
                return None;
            }
            *last = s.sqrt();
            b[i] = (b[i] - rest.iter().zip(&b[self.from[i]..]).map(|(x, y)| x * y).sum::<f64>()) / *last;
        }
        for i in (0..n).rev() {
            let r = &a[row(i)];
            b[i] /= r[r.len() - 1];
            let v = b[i];
            b[self.from[i]..i].iter_mut().zip(r).for_each(|(x, l)| *x -= l * v);
        }
        Some(b)
    }
}

fn worst(r: &[D]) -> f64 {
    r.iter().fold(0., |m, d| if d.0.is_nan() { f64::MAX } else { m.max(d.0.abs()) })
}

/// Goes down to where the sum of squares is least, and says how far off the worst rule is there. `f64::MAX` when it was
/// still on its way after so many steps.
/// No step moves the ends of a link, such as a line, against each other by more than a part of its length, so nothing jumps
/// over something else on the way.
fn descend(eqs: &[Eq], links: &[(usize, usize)], band: &Band, x: &mut [f64], k: f64, work: &Cell<usize>) -> f64 {
    let all = |x: &[f64]| eqs.iter().map(|e| e.off(x, k)).collect::<Vec<D>>();
    let cost = |r: &[D]| r.iter().map(|d| d.0 * d.0).sum::<f64>();
    // The further off, the more it is damped (Yamashita and Fukushima's rule). So it also comes to rest where two answers
    // meet in one, as in a rectangle that is held by equal sides, and the last steps stay quick.
    let (mut r, mut calm) = (all(x), 0.1);
    let wide = links.iter().map(|(a, b)| (x[*a] - x[*b]).hypot(x[a + 1] - x[b + 1])).sum::<f64>() / links.len().max(1) as f64;
    let total = band.start.last().map_or(0, |s| s + x.len() - band.from[x.len() - 1]);
    for round in 0..=ROUNDS {
        if round == ROUNDS {
            return f64::MAX;
        }
        work.set(work.get() + eqs.len());
        let now = cost(&r);
        if now == 0. {
            break;
        }
        let (mut sum, mut push) = (vec![0.; total], vec![0.; x.len()]);
        for (e, d) in eqs.iter().zip(&r) {
            for i in (0..e.many()).filter(|i| e.v[*i] > 1) {
                let a = band.at[e.v[i]];
                push[a] -= d.1[i] * d.0;
                for j in (0..e.many()).filter(|j| e.v[*j] > 1) {
                    let b = band.at[e.v[j]];
                    if b <= a {
                        sum[band.start[a] + b - band.from[a]] += d.1[i] * d.1[j];
                    }
                }
            }
        }
        let better = loop {
            let damp = (calm * (now.sqrt() / wide.max(1e-3)).min(1.)).max(1e-10);
            if let Some(d) = band.step(&sum, damp, &push) {
                let by = |v: usize| if v > 1 { d[band.at[v]] } else { 0. };
                let part = links.iter().fold(1f64, |m, (a, b)| {
                    let (long, far) = ((x[*a] - x[*b]).hypot(x[a + 1] - x[b + 1]), (by(*a) - by(*b)).hypot(by(a + 1) - by(b + 1)));
                    if far * m > long.max(1e-6) * 0.4 { long.max(1e-6) * 0.4 / far } else { m }
                });
                let y: Vec<f64> = x.iter().enumerate().map(|(v, a)| a + by(v) * part).collect();
                let s = all(&y);
                if cost(&s) < now {
                    calm = (calm / 4.).max(1e-3);
                    break Some((y, s));
                }
            }
            calm *= 10.;
            if calm > 1e12 {
                break None;
            }
        };
        let Some((y, s)) = better else { break };
        let (was, is) = (now, cost(&s));
        x.copy_from_slice(&y);
        r = s;
        // At the end of what numbers can say, or at the bottom of something that cannot be met.
        if worst(&r) < CLOSE && is > was * 0.1 || worst(&r) >= CLOSE && is > was * (1. - 1e-7) {
            break;
        }
    }
    worst(&r)
}

/// Where everything is.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Solved {
    pub points: HashMap<String, [f64; 2]>,
    /// Of the circles and the arcs.
    pub radius: HashMap<String, f64>,
    /// How many sizes are still free, and the points, and the circles with a free radius, that can still move.
    pub free: usize,
    pub loose: Vec<String>,
    /// Rules that say nothing that the ones before them do not say.
    pub extra: Vec<String>,
    /// Corners that bend the other way now, though nothing jumped.
    pub notes: Vec<String>,
}

/// Why there is no answer, and the rules that are to blame.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Wrong {
    pub why: String,
    pub rules: Vec<String>,
}

pub type Sized<'a> = dyn Fn(&str) -> Result<f64, String> + 'a;

struct Job<'a> {
    s: &'a Sketch,
    eqs: Vec<Eq>,
    x: Vec<f64>,
    vars: HashMap<&'a str, usize>,
    lines: Vec<(usize, usize, usize)>,
    links: Vec<(usize, usize)>,
    /// Two ways out from one point: the point, the two others, and whether both ways are lines.
    corners: Vec<([usize; 3], bool)>,
    /// It was never at a bottom, or so close that nobody can say that it cannot be.
    unsure: Cell<bool>,
    /// How many rules were looked at so far, each time they were.
    work: Cell<usize>,
    /// Where it came to when it got no further.
    stuck: std::cell::RefCell<Vec<f64>>,
}

impl<'a> Job<'a> {
    fn new(s: &'a Sketch, size: &Sized, number: &Sized) -> Result<Job<'a>, Wrong> {
        let (mut x, mut vars) = (vec![0., 0.], HashMap::from([("origin", 0)]));
        for i in &s.items {
            match i {
                Item::Point { name, at } => { vars.insert(name.as_str(), x.len()); x.extend(at); }
                Item::Circle { name, radius, .. } => { vars.insert(name.as_str(), x.len()); x.push(*radius); }
                Item::Arc { name, middle, ends: [a, b], .. } => {
                    let at = |p: &String| match s.get(p) { Some(Item::Point { at, .. }) => *at, _ => [0.; 2] };
                    let (m, a, b) = (at(middle), at(a), at(b));
                    vars.insert(name.as_str(), x.len());
                    x.push(((a[0] - m[0]).hypot(a[1] - m[1]) + (b[0] - m[0]).hypot(b[1] - m[1])) / 2.);
                }
                _ => {}
            }
        }
        // Points that a rule puts on one spot are one when it is asked what meets there.
        let mut spot: Vec<usize> = (0..x.len()).collect();
        for i in &s.items {
            if let Item::Rule { rule: Rule::Coincident, of, .. } = i && of.iter().all(|p| s.kind(p) == Some('p')) {
                let (a, b) = (spot[vars[of[0].as_str()]], spot[vars[of[1].as_str()]]);
                spot.iter_mut().filter(|v| **v == b).for_each(|v| *v = a);
            }
        }
        let mut job = Job { s, eqs: vec![], x, vars, lines: vec![], links: vec![], corners: vec![], unsure: Cell::default(), work: Cell::default(), stuck: Default::default() };
        for (of, i) in s.items.iter().enumerate() {
            job.add(of, i, &spot, size, number)?;
        }
        let mut out: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        job.links = job.lines.iter().map(|l| (l.1, l.2)).chain(job.eqs.iter().filter(|e| matches!(e.how, How::Far | How::Rim | How::Outside)).map(|e| (e.v[0], e.v[2]))).collect::<Vec<_>>();
        for &(a, b) in &job.links {
            out.entry(spot[a]).or_default().push((a, b));
            out.entry(spot[b]).or_default().push((b, a));
        }
        let mut out: Vec<_> = out.into_iter().collect();
        out.sort_unstable();
        let line = |l: &(usize, usize)| job.lines.iter().any(|x| (x.1, x.2) == *l || (x.2, x.1) == *l);
        for (_, w) in &out {
            for (i, a) in w.iter().enumerate().take(12) {
                job.corners.extend(w[..i].iter().filter(|b| spot[a.1] != spot[b.1]).map(|b| ([a.0, a.1, b.1], line(a) && line(b))));
            }
        }
        Ok(job)
    }

    fn add(&mut self, of: usize, i: &Item, spot: &[usize], size: &Sized, number: &Sized) -> Result<(), Wrong> {
        let var = |n: &str| self.vars[n];
        let eq = |how: How, v: &[usize]| { let mut all = [NONE; W]; all[..v.len()].copy_from_slice(v); Eq { how, v: all, of, size: 0., drawn: 0., side: 1., long: 1. } };
        let ends = |n: &str| match self.s.get(n) { Some(Item::Line { ends: [a, b], .. } | Item::Arc { ends: [a, b], .. }) => [var(a), var(b)], _ => [0, 0] };
        let hub = |n: &str| match self.s.get(n) { Some(Item::Circle { middle, .. } | Item::Arc { middle, .. }) => var(middle), _ => 0 };
        let x = &self.x;
        let gap = |a: usize, b: usize| (x[a] - x[b]).hypot(x[a + 1] - x[b + 1]);
        let pts = |v: &[usize]| v.iter().flat_map(|p| [*p, p + 1]).collect::<Vec<_>>();
        let kinds: String = i.uses().iter().filter_map(|u| self.s.kind(u)).collect();
        let mut fresh = vec![];
        match i {
            Item::Line { ends: [a, b], .. } => self.lines.push((of, var(a), var(b))),
            Item::Arc { name, middle, ends: [a, b], .. } => {
                fresh.extend([a, b].map(|p| { let mut v = pts(&[var(p), var(middle)]); v.push(var(name)); eq(How::Rim, &v) }));
            }
            Item::Rule { rule, of: w, size: text } => {
                let n = |k: usize| w[k].as_str();
                let want = |by: &Sized| by(text).map_err(|e| Wrong { why: format!("{}: {e}", i.id()), rules: vec![i.id()] });
                let more = || want(size).and_then(|v| if v > 0. { Ok(v) } else { Err(Wrong { why: format!("{} must be greater than 0.", i.id()), rules: vec![i.id()] }) });
                // Two lines as four points, each from the point that they share, if there is one.
                let two = || {
                    let ([a, b], [c, d]) = (ends(n(0)), ends(n(1)));
                    let s = |p: usize, q: usize| spot[p] == spot[q];
                    let (a, b, c, d) = if s(a, d) { (a, b, d, c) } else if s(b, c) { (b, a, c, d) } else if s(b, d) { (b, a, d, c) } else { (a, b, c, d) };
                    (pts(&[a, b, c, d]), gap(a, b).max(gap(c, d)).max(1e-3))
                };
                let point_or_line = || if kinds == "l" { ends(n(0)) } else { [var(n(0)), var(n(1))] };
                match rule {
                    Rule::Coincident if kinds == "pp" => fresh.extend([0, 1].map(|k| eq(How::Gap, &[var(n(0)) + k, var(n(1)) + k]))),
                    Rule::Level | Rule::Upright => { let ([a, b], k) = (point_or_line(), (*rule == Rule::Level) as usize); fresh.push(eq(How::Gap, &[a + k, b + k])) }
                    Rule::Coincident if kinds == "po" => { let mut v = pts(&[var(n(0)), hub(n(1))]); v.push(var(n(1))); fresh.push(eq(How::Rim, &v)) }
                    Rule::Coincident => { let [a, b] = ends(n(1)); fresh.push(eq(How::Beside, &pts(&[a, b, var(n(0))]))) }
                    Rule::Equal if kinds == "oo" => fresh.push(eq(How::Gap, &[var(n(0)), var(n(1))])),
                    Rule::Equal => fresh.push(eq(How::Equal, &pts(&[ends(n(0)), ends(n(1))].concat()))),
                    Rule::Parallel | Rule::Square => { let (v, long) = two(); fresh.push(Eq { long, ..eq(if *rule == Rule::Square { How::Square } else { How::Parallel }, &v) }) }
                    Rule::Middle => { let [a, b] = ends(n(1)); fresh.extend([0, 1].map(|k| eq(How::Middle, &[a + k, b + k, var(n(0)) + k]))) }
                    Rule::Mirror => { let [a, b] = ends(n(2)); let v = pts(&[a, b, var(n(0)), var(n(1))]); fresh.extend([eq(How::MirrorOn, &v), eq(How::MirrorSquare, &v)]) }
                    Rule::Hole => {}
                    Rule::Distance if kinds == "pl" => { let [a, b] = ends(n(1)); let e = eq(How::Beside, &pts(&[a, b, var(n(0))])); fresh.push(Eq { size: more()?, drawn: e.off(x, 1.).0.abs(), ..e }) }
                    Rule::Distance => { let [a, b] = point_or_line(); fresh.push(Eq { size: more()?, drawn: gap(a, b), ..eq(How::Far, &pts(&[a, b])) }) }
                    Rule::Across | Rule::Up => {
                        let ([a, b], k) = (point_or_line(), (*rule == Rule::Up) as usize);
                        let v = more().map_err(|mut w| { if w.why.ends_with("greater than 0.") { w.why += if k == 0 { " For points in a vertical line use vertical." } else { " For points in a horizontal line use horizontal." } } w })?;
                        fresh.push(Eq { size: v, drawn: (x[a + k] - x[b + k]).abs(), ..eq(How::Apart, &[a + k, b + k]) });
                    }
                    Rule::Radius => fresh.push(Eq { size: more()?, drawn: x[var(n(0))], ..eq(How::Is, &[var(n(0))]) }),
                    Rule::Angle => {
                        let turn = want(number)?;
                        if !(turn > 0. && turn < 180.) {
                            return Err(Wrong { why: format!("{} must be between 0 and 180 degrees. Use parallel for parallel lines.", i.id()), rules: vec![i.id()] });
                        }
                        let (v, long) = two();
                        let now = eq(How::Angle, &v).off(x, 1.).0;
                        fresh.push(Eq { size: turn.to_radians(), drawn: now.abs(), long, ..eq(How::Angle, &v) });
                    }
                    Rule::Touch => {
                        let (a, b) = if kinds == "ol" { (n(1), n(0)) } else { (n(0), n(1)) };
                        let meet = |p: [usize; 2], q: [usize; 2]| p.into_iter().find(|p| q.iter().any(|q| spot[*p] == spot[*q]));
                        let arc = |n: &str| matches!(self.s.get(n), Some(Item::Arc { .. }));
                        let shared = if arc(b) && (kinds != "oo" || arc(a)) { meet(ends(a), ends(b)) } else { None };
                        fresh.push(match (kinds == "oo", shared) {
                            (false, Some(p)) => { let [c, d] = ends(a); Eq { long: gap(c, d).max(1e-3), ..eq(How::Smooth, &pts(&[c, d, hub(b), p])) } }
                            (false, None) => { let [c, d] = ends(a); eq(How::TouchLine, &[pts(&[c, d, hub(b)]), vec![var(b)]].concat()) }
                            (true, Some(p)) => Eq { long: (x[var(a)] + x[var(b)]).max(1e-3), ..eq(How::SmoothArcs, &pts(&[hub(a), hub(b), p])) },
                            (true, None) => eq(How::Outside, &[pts(&[hub(a), hub(b)]), vec![var(a), var(b)]].concat()),
                        });
                    }
                }
            }
            _ => {}
        }
        self.eqs.extend(fresh.into_iter().map(|e| e.faced(x)));
        Ok(())
    }

    /// Goes to the wanted sizes in so many steps. `None` when a rule does not hold at the end, or a line or a circle is gone.
    fn go(&self, eqs: &[Eq], from: &[f64], steps: usize) -> Option<Vec<f64>> {
        let (band, mut x) = (Band::of(eqs, from.len()), from.to_vec());
        for k in 1..=steps {
            let left = descend(eqs, &self.links, &band, &mut x, k as f64 / steps as f64, &self.work);
            if left > CLOSE {
                // On its way to a line of no length is no way to an answer.
                let shrunk = self.lines.iter().any(|l| (x[l.1] - x[l.2]).hypot(x[l.1 + 1] - x[l.2 + 1]) < 0.05 * (from[l.1] - from[l.2]).hypot(from[l.1 + 1] - from[l.2 + 1]));
                self.unsure.set(self.unsure.get() || !shrunk && (left == f64::MAX || left < 1e-3));
                *self.stuck.borrow_mut() = x;
                return None;
            }
        }
        if self.gone(&x).is_none() {
            return Some(x);
        }
        *self.stuck.borrow_mut() = x;
        None
    }

    /// A line or a circle with nothing left of it.
    fn gone(&self, x: &[f64]) -> Option<usize> {
        let least = GONE + x.iter().fold(0f64, |m, v| m.max(v.abs())) * 2e-6;
        let round = |i: &Item| matches!(i, Item::Circle { .. } | Item::Arc { .. }) && x[self.vars[i.id().as_str()]] < least;
        self.lines.iter().find(|l| (x[l.1] - x[l.2]).hypot(x[l.1 + 1] - x[l.2 + 1]) < least).map(|l| l.0).or_else(|| self.s.items.iter().position(round))
    }

    /// The points where something bends the other way than before. `clear`: only where it was bent for everybody to see, and
    /// not where two things that only hang together swing a little.
    fn turned(&self, a: &[f64], b: &[f64], clear: bool) -> Vec<String> {
        let sine = |x: &[f64], c: &[usize; 3]| {
            let w = |p: usize| [x[p] - x[c[0]], x[p + 1] - x[c[0] + 1]];
            let (u, v) = (w(c[1]), w(c[2]));
            (u[0] * v[1] - u[1] * v[0]) / (u[0].hypot(u[1]) * v[0].hypot(v[1])).max(1e-12)
        };
        let least = |lines: bool| match (clear, lines) { (true, true) => 0.1, (true, false) => 0.6, (false, true) => 1e-3, (false, false) => 0.1 };
        let mut out: Vec<String> = self.corners.iter().filter(|(c, l)| { let (p, q) = (sine(a, c), sine(b, c)); p * q < 0. && p.abs().min(q.abs()) > least(*l) }).filter_map(|(c, _)| self.vars.iter().find(|v| *v.1 == c[0]).map(|v| v.0.to_string())).collect();
        out.sort();
        out.dedup();
        out
    }

    fn solve(&self) -> Result<(Vec<f64>, Vec<String>), Wrong> {
        let jump = self.eqs.iter().map(|e| (e.size - e.drawn).abs() / e.drawn.min(e.size).max(1e-3)).fold(0., f64::max);
        let steps = ((jump * 6.).ceil() as usize).clamp(1, 40);
        // The answer for the sizes as they are drawn: where a change begins. A first rough drawing is none itself, so it has
        // none to lose, and what would be refused for another is only told.
        let mut before = self.x.clone();
        let begins = descend(&self.eqs, &self.links, &Band::of(&self.eqs, before.len()), &mut before, 0., &self.work) < CLOSE;
        let rough = !begins || before.iter().zip(&self.x).any(|(a, b)| (a - b).abs() > 1e-2);
        // An answer that only a leap over the way finds is marked, since it can be any.
        // Where the way is steep a few steps do not get along it, and many small ones do.
        let fine = (steps * 64).min(256).max(steps * 8);
        let small = |eqs: &[Eq]| if rough || jump < 1e-4 || self.x.len() >= 300 { None } else { self.go(eqs, &before, fine) };
        let go = |eqs: &[Eq]| self.go(eqs, &self.x, steps).or_else(|| small(eqs)).map(|x| (x, false)).or_else(|| if steps > 1 { self.go(eqs, &self.x, 1).map(|x| (x, true)) } else { None });
        let mut eqs = self.eqs.clone();
        let mut found = go(&eqs);
        if found.is_none() && rough {
            // A line drawn nearly straight on from another bends to one side by chance. Then the other side is tried too.
            let mut doubt: Vec<(f64, usize)> = self.eqs.iter().enumerate().filter_map(|(i, e)| Some((e.doubt(&self.x)?, i))).filter(|d| d.0 < 0.3).collect();
            doubt.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, i) in doubt.into_iter().take(6) {
                eqs = self.eqs.clone();
                eqs[i].side *= -1.;
                found = go(&eqs);
                if found.is_some() {
                    break;
                }
            }
        }
        let Some((mut x, mut beside)) = found else { return Err(if rough || jump < 1e-9 { None } else { self.vanished(steps) }.unwrap_or_else(|| self.blame())) };
        // Two answers can lie close to each other, with no corner that tells them apart. Where nothing is free, the sign of
        // the determinant of all slopes does: it stays the same on every way without a jump, and is the other one in the
        // neighbouring answer.
        if jump > 1e-4 && begins && x.len() < 300 {
            let mut seen = Solved::default();
            let rows = self.freedom(&x, &mut seen);
            let was = self.sense(&eqs, &rows, &before);
            let same = |x: &[f64]| seen.free > 0 || self.sense(&eqs, &rows, x) == was;
            beside |= !same(&x);
            // Two folds on the way turn the sign back, and a few large steps can leap over both and come to the same place each
            // time. So where nothing is free the answer is the one that many small steps lead to. Those cannot get over a fold.
            let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-4 * (1. + p.abs()));
            if seen.free == 0 && !rough {
                let walk = |n: usize| self.go(&eqs, &before, n).filter(|y| same(y));
                let small = walk(fine);
                beside = match small {
                    Some(y) if !beside && near(&x, &y) => false,
                    Some(y) => match walk(fine * 4) {
                        Some(z) if near(&y, &z) => { x = z; false }
                        _ => true,
                    },
                    None => true,
                };
            }
            let mut n = steps * 4;
            while beside && (seen.free > 0 || rough) && n <= steps * 256 {
                if let Some(y) = self.go(&eqs, &before, n).filter(|y| same(y)) {
                    (x, beside) = (y, false);
                }
                n *= 4;
            }
        }
        // A corner that bends the other way. When ever smaller steps do the same it went there without a jump.
        let mut over = self.turned(&self.x, &x, true);
        let mut last = vec![];
        for n in [steps * 8, steps * 32] {
            if over.is_empty() || rough {
                break;
            }
            let Some(y) = self.go(&eqs, &self.x, n) else { break };
            let turned = self.turned(&self.x, &y, true);
            if turned.is_empty() || last == turned {
                (x, over) = (y, vec![]);
            } else {
                last = turned;
            }
        }
        if !rough && (beside || !over.is_empty()) {
            if let Some(w) = self.vanished(steps) {
                return Err(w);
            }
            let at = if over.is_empty() { String::new() } else { format!(" at {}", over.join(", ")) };
            return Err(Wrong { why: format!("This dimension would flip the sketch to a different solution, such as its mirror image{at}. Use a different dimension, or move the points to the intended side."), rules: vec![] });
        }
        // Corners that were nearly straight bend to one side by chance. That they moved to the other is only told.
        let mut told: Vec<String> = self.turned(&self.x, &x, false).iter().map(|n| format!("The corner at {n} now bends the other way.")).collect();
        if beside {
            told.push("A second solution is close to this one. Check that this is the intended one.".into());
        }
        Ok((x, told))
    }

    /// The lines that a change of a size takes the last of their length from, if that is what stops it.
    fn vanished(&self, steps: usize) -> Option<Wrong> {
        self.stuck.borrow_mut().clear();
        let there = self.go(&self.eqs, &self.x, steps * 8);
        let x = self.stuck.borrow();
        let way = |x: &[f64], l: &(usize, usize, usize)| [x[l.2] - x[l.1], x[l.2 + 1] - x[l.1 + 1]];
        let gone: Vec<String> = self.lines.iter().filter(|l| {
            let a = way(&self.x, l);
            let long = a[0].hypot(a[1]);
            match &there {
                // It came out the other way round, so it was nothing in between.
                Some(y) => { let b = way(y, l); a[0] * b[0] + a[1] * b[1] < -0.99 * long * b[0].hypot(b[1]) }
                None => !x.is_empty() && { let b = way(&x, l); b[0].hypot(b[1]) < (0.02 * long).max(2.5 * GONE) },
            }
        }).map(|l| self.s.items[l.0].id()).collect();
        if gone.is_empty() {
            return None;
        }
        let (it, its) = if gone.len() > 1 { ("them", "their") } else { ("it", "its") };
        let mut rules: Vec<String> = self.eqs.iter().filter(|e| (e.size - e.drawn).abs() > 1e-3).map(|e| self.s.items[e.of].id()).collect();
        rules.dedup();
        Some(Wrong { why: format!("{} would have zero length. Remove {it} and join {its} neighbors, or use a dimension that leaves some length.", gone.join(" and ")), rules })
    }

    /// Why it did not work: the fewest rules that do not go together.
    fn blame(&self) -> Wrong {
        let with = |rules: &[usize]| self.eqs.iter().filter(|e| !matches!(self.s.items[e.of], Item::Rule { .. }) || rules.contains(&e.of)).copied().collect::<Vec<_>>();
        // From how it is drawn, and then from other places too: a level line that has to be upright shrinks to nothing from
        // where it is, but that is no contradiction.
        self.work.set(0);
        let spent = || self.work.get() > ENOUGH;
        let stuck = |rules: &[usize]| { let e = with(rules); self.go(&e, &self.x, 1).is_none() && self.go(&e, &self.x, 12).is_none() };
        let wide = self.x.iter().fold(1f64, |m, v| m.max(v.abs()));
        let round: HashSet<usize> = self.s.items.iter().filter(|i| matches!(i, Item::Circle { .. } | Item::Arc { .. })).map(|i| self.vars[i.id().as_str()]).collect();
        let nowhere = |rules: &[usize], tries: usize| {
            let (e, mut seed) = (with(rules), 0x2545_f491_4f6c_dd1du64);
            let mut random = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5 };
            stuck(rules) && (0..tries).all(|n| {
                let wide = wide * [1., 0.3, 2.][n % 3];
                let y: Vec<f64> = self.x.iter().enumerate().map(|(i, v)| if i < 2 { 0. } else if round.contains(&i) { wide * (random() + 0.5) + 1e-3 } else { v + wide * random() }).collect();
                self.go(&e.iter().map(|e| e.faced(&y)).collect::<Vec<_>>(), &y, 1).is_none()
            })
        };
        let all: Vec<usize> = self.s.items.iter().enumerate().filter(|i| matches!(i.1, Item::Rule { .. })).map(|i| i.0).collect();
        // At the bottom of what cannot be met, only the rules that pull against each other are still off.
        let mut x = self.x.clone();
        descend(&self.eqs, &self.links, &Band::of(&self.eqs, x.len()), &mut x, 1., &self.work);
        let mut left: Vec<usize> = self.eqs.iter().filter(|e| e.off(&x, 1.).0.abs() > 1e-7 && all.contains(&e.of)).map(|e| e.of).collect();
        left.dedup();
        // A rule can be in the way without a pull of its own, as "level" is for a level line that is told to be longer.
        let mut never = !left.is_empty() && nowhere(&left, 6);
        if !never {
            left = all;
            never = nowhere(&left, 6);
        }
        let fails = |rules: &[usize]| if never { nowhere(rules, 6) } else { stuck(rules) };
        // Large parts first, so that a long sketch does not take long either.
        let mut part = left.len().div_ceil(2);
        while part > 0 {
            let mut at = 0;
            while at < left.len() && !spent() {
                let fewer: Vec<usize> = left.iter().enumerate().filter(|(i, _)| *i < at || *i >= at + part).map(|(_, r)| *r).collect();
                if fails(&fewer) { left = fewer } else { at += part }
            }
            part = if part == 1 { 0 } else { part.div_ceil(2) };
        }
        let whole = !spent();
        let rules: Vec<String> = left.iter().map(|i| self.s.items[*i].write()).collect();
        // Looked for once more and longer before anybody is told that it cannot be.
        self.unsure.set(false);
        let elsewhere = !never || !nowhere(&left, 200) || self.unsure.get();
        let names = if rules.len() > 9 { format!("{}; and {} more", rules[..8].join("; "), rules.len() - 8) } else { rules.join("; ") };
        let why = match (rules.len(), elsewhere) {
            (0, _) => "The sketch could not be solved.".into(),
            _ if !whole => format!("Conflicting constraints. The sketch is too large to name them exactly. They are among: {names}. Undo the last change, or remove constraints until it solves."),
            (_, true) => format!("No solution found from the current position: {names}. Move the points closer to the intended shape."),
            (1, _) => format!("Cannot be satisfied: {names}."),
            _ => format!("Conflicting constraints: {names}. Remove or change one."),
        };
        Wrong { why, rules: left.iter().map(|i| self.s.items[*i].id()).collect() }
    }

    /// The sign of the determinant of the slopes of these rules, as many as there are unknowns.
    fn sense(&self, eqs: &[Eq], rows: &[usize], x: &[f64]) -> bool {
        let n = x.len() - 2;
        let mut a: Vec<Vec<f64>> = rows.iter().map(|r| {
            let (e, mut row) = (&eqs[*r], vec![0.; n]);
            let d = e.off(x, 1.);
            (0..e.many()).filter(|i| e.v[*i] > 1).for_each(|i| row[e.v[i] - 2] += d.1[i]);
            row
        }).collect();
        let mut up = true;
        for i in 0..n.min(a.len()) {
            let p = (i..a.len()).max_by(|p, q| a[*p][i].abs().total_cmp(&a[*q][i].abs())).unwrap_or(i);
            a.swap(i, p);
            up ^= (p != i) ^ (a[i][i] < 0.);
            let (done, rest) = a.split_at_mut(i + 1);
            let top = &done[i];
            for row in rest.iter_mut().filter(|r| r[i] != 0.) {
                let k = row[i] / top[i];
                row[i..].iter_mut().zip(&top[i..]).for_each(|(v, t)| *v -= k * t);
            }
        }
        up
    }

    /// What can still move, and which rules say nothing new: the rows of the slopes, each made square to those before it.
    /// Gives back the rules that do say something.
    fn freedom(&self, x: &[f64], out: &mut Solved) -> Vec<usize> {
        let band = Band::of(&self.eqs, x.len());
        let mut rows: Vec<(usize, Vec<f64>)> = vec![];
        let mut new: HashMap<usize, bool> = HashMap::new();
        let mut kept = vec![];
        for (n, e) in self.eqs.iter().enumerate() {
            let d = e.off(x, 1.);
            let mut r = vec![0.; x.len()];
            (0..e.many()).filter(|i| e.v[*i] > 1).for_each(|i| r[band.at[e.v[i]]] += d.1[i]);
            let size = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>().sqrt();
            let l = size(&r);
            r.iter_mut().for_each(|v| *v /= l.max(1e-300));
            let ends = |r: &[f64]| (r.iter().position(|v| *v != 0.).unwrap_or(0), r.iter().rposition(|v| *v != 0.).map_or(0, |i| i + 1));
            // Again when little is left, since then what is left is not yet quite square to them.
            let mut was = 1.;
            for _ in 0..3 {
                let (lo, hi) = ends(&r);
                let by: Vec<f64> = rows.iter().map(|(s, q)| { let (a, b) = (lo.max(*s), hi.min(s + q.len())); if a < b { r[a..b].iter().zip(&q[a - s..]).map(|(x, y)| x * y).sum() } else { 0. } }).collect();
                for ((s, q), k) in rows.iter().zip(by).filter(|w| w.1 != 0.) {
                    r[*s..s + q.len()].iter_mut().zip(q).for_each(|(v, q)| *v -= k * q);
                }
                let is = size(&r);
                if is > was * 0.5 || is < 1e-9 {
                    break;
                }
                was = is;
            }
            let rest = size(&r);
            *new.entry(e.of).or_default() |= rest > 1e-6;
            if rest > 1e-6 {
                let (lo, hi) = ends(&r);
                kept.push(n);
                rows.push((lo, r[lo..hi].iter().map(|v| v / rest).collect()));
            }
        }
        out.free = x.len() - 2 - rows.len();
        let mut held = vec![0.; x.len()];
        for (s, q) in &rows {
            held[*s..s + q.len()].iter_mut().zip(q).for_each(|(h, v)| *h += v * v);
        }
        let loose = |v: usize| held[band.at[v]] < 1. - 1e-6;
        for (n, i) in self.s.items.iter().enumerate() {
            match i {
                Item::Point { name, .. } if [0, 1].iter().any(|k| loose(self.vars[name.as_str()] + k)) => out.loose.push(name.clone()),
                Item::Circle { name, .. } if loose(self.vars[name.as_str()]) => out.loose.push(name.clone()),
                Item::Rule { .. } if new.get(&n) == Some(&false) => out.extra.push(i.id()),
                _ => {}
            }
        }
        kept
    }
}

/// Where everything is when all rules hold. `size` works a text out in mm and `number` one without a unit.
pub fn solve(s: &Sketch, size: &Sized, number: &Sized) -> Result<Solved, Wrong> {
    let job = Job::new(s, size, number)?;
    let (x, notes) = job.solve()?;
    let mut out = Solved { notes, ..Solved::default() };
    for i in &s.items {
        match i {
            Item::Point { name, .. } => { let v = job.vars[name.as_str()]; out.points.insert(name.clone(), [x[v], x[v + 1]]); }
            Item::Circle { name, .. } | Item::Arc { name, .. } => { out.radius.insert(name.clone(), x[job.vars[name.as_str()]]); }
            _ => {}
        }
    }
    out.points.insert("origin".into(), [0., 0.]);
    job.freedom(&x, &mut out);
    Ok(out)
}

/// The same sketch with its places where the rules put them. What is in `moved` stays where it was put, if the rules let it.
pub fn settle(s: &mut Sketch, moved: &HashSet<String>, size: &Sized, number: &Sized) -> Result<Solved, Wrong> {
    if !moved.is_empty() {
        let job = Job::new(s, size, number)?;
        let mut eqs = job.eqs.clone();
        for (i, many) in s.items.iter().filter(|i| moved.contains(&i.id())).map(|i| (i, if matches!(i, Item::Point { .. }) { 2 } else { 1 })) {
            let v = job.vars[i.id().as_str()];
            eqs.extend((v..v + many).map(|v| { let mut all = [NONE; W]; all[0] = v; Eq { how: How::Pull, v: all, of: NONE, size: job.x[v], drawn: 0., side: 1., long: 1. } }));
        }
        let mut x = job.x.clone();
        descend(&eqs, &job.links, &Band::of(&eqs, x.len()), &mut x, 1., &job.work);
        let at: HashMap<String, usize> = job.vars.iter().map(|v| (v.0.to_string(), *v.1)).collect();
        if job.gone(&x).is_none() {
            place(s, &|n| at.get(n).map(|v| [x[*v], x.get(v + 1).copied().unwrap_or(0.)]), 0.);
        }
    }
    let out = solve(s, size, number)?;
    // What already stands where it belongs is not written again, so that one change is one change in Git.
    place(s, &|n| out.points.get(n).copied().or_else(|| out.radius.get(n).map(|r| [*r, 0.])), 1e-3);
    Ok(out)
}

fn place(s: &mut Sketch, to: &dyn Fn(&str) -> Option<[f64; 2]>, slack: f64) {
    let far = s.items.iter().any(|i| match i {
        Item::Point { name, at } => to(name).is_some_and(|p| (p[0] - at[0]).hypot(p[1] - at[1]) > slack),
        Item::Circle { name, radius, .. } => to(name).is_some_and(|p| (p[0] - radius).abs() > slack),
        _ => false,
    });
    for i in s.items.iter_mut().filter(|_| far) {
        match i {
            Item::Point { name, at } => if let Some(p) = to(name) { *at = p.map(crate::sketch::short) },
            Item::Circle { name, radius, .. } => if let Some(p) = to(name) { *radius = crate::sketch::short(p[0]).max(1e-4) },
            _ => {}
        }
    }
}
