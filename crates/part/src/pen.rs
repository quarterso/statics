//! What a press of the pointer means in a sketch: what it catches, and the commands that a finished line or circle is. It
//! knows nothing of a window, so it is tested without one.

use crate::sketch::{Item, RULES, Rule, Sketch};
use crate::solve::Solved;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Line,
    Rectangle,
    Circle,
    Arc,
    Slot,
}

impl Tool {
    /// How many presses it takes.
    pub fn presses(self) -> usize {
        if matches!(self, Tool::Arc | Tool::Slot) { 3 } else { 2 }
    }
}

/// A place, and the rules that it gets when the pointer is pressed there.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Caught {
    pub at: [f64; 2],
    /// A point that is there already.
    pub point: Option<String>,
    /// On a line or circle, or the middle of a line.
    pub on: Option<(Rule, String)>,
    /// Level or upright, seen from the press before.
    pub way: Option<Rule>,
}

impl Caught {
    /// What will hold, in words, to stand at the pointer.
    pub fn says(&self) -> String {
        let on = self.on.iter().map(|(r, n)| if *r == Rule::Middle { format!("midpoint of {n}") } else { format!("on {n}") });
        self.point.iter().map(|p| if p == "origin" { "at 0, 0".into() } else { format!("same point as {p}") }).chain(on).chain(self.way.map(|w| w.word().to_string())).collect::<Vec<_>>().join(", ")
    }
}

fn gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The nearest place on a line or on a circle, and how far along a line that is.
pub fn nearest(s: &Sketch, at: &Solved, name: &str, p: [f64; 2]) -> Option<([f64; 2], f64)> {
    match s.get(name)? {
        Item::Line { ends: [a, b], .. } => {
            let (a, b) = (*at.points.get(a)?, *at.points.get(b)?);
            let u = [b[0] - a[0], b[1] - a[1]];
            let t = (((p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1]) / (u[0] * u[0] + u[1] * u[1]).max(1e-300)).clamp(0., 1.);
            Some(([a[0] + u[0] * t, a[1] + u[1] * t], t))
        }
        Item::Circle { middle, .. } => {
            let (m, r) = (*at.points.get(middle)?, *at.radius.get(name)?);
            let l = gap(p, m).max(1e-12);
            Some(([0, 1].map(|k| m[k] + (p[k] - m[k]) * r / l), 0.))
        }
        Item::Arc { middle, ends: [a, b], .. } => {
            let (m, a, b, r) = (*at.points.get(middle)?, *at.points.get(a)?, *at.points.get(b)?, *at.radius.get(name)?);
            let turn = |q: [f64; 2]| (q[1] - m[1]).atan2(q[0] - m[0]);
            let all = std::f64::consts::TAU;
            let l = gap(p, m).max(1e-12);
            let on = [0, 1].map(|k| m[k] + (p[k] - m[k]) * r / l);
            Some((if (turn(p) - turn(a)).rem_euclid(all) <= (turn(b) - turn(a)).rem_euclid(all) { on } else if gap(p, a) < gap(p, b) { a } else { b }, 0.))
        }
        _ => None,
    }
}

/// What lies under the pointer: a point before a line, within `reach` mm.
pub fn under(s: &Sketch, at: &Solved, p: [f64; 2], reach: f64) -> Option<String> {
    let point = s.items.iter().filter_map(|i| if let Item::Point { name, .. } = i { Some((name, gap(*at.points.get(name)?, p))) } else { None }).filter(|x| x.1 <= reach).min_by(|a, b| a.1.total_cmp(&b.1));
    point.map(|x| x.0.clone()).or_else(|| s.items.iter().filter_map(|i| { let n = i.id(); nearest(s, at, &n, p).map(|q| (n, gap(q.0, p))) }).filter(|x| x.1 <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0))
}

/// What the pointer catches at `p`. `from` is the press before, for level and upright.
pub fn catch(s: &Sketch, at: &Solved, from: Option<&Caught>, p: [f64; 2], reach: f64) -> Caught {
    let here = |n: &str| at.points.get(n).copied();
    let points = s.items.iter().filter_map(|i| if let Item::Point { name, .. } = i { Some(name.as_str()) } else { None }).chain(["origin"]);
    let first = from.map(|f| f.at);
    let way = |p: [f64; 2]| {
        let f = first?;
        let (dx, dy) = ((p[0] - f[0]).abs(), (p[1] - f[1]).abs());
        (dx.max(dy) > reach && dx.min(dy) <= (dx.max(dy) * 0.06).clamp(reach * 0.4, reach * 2.)).then_some(if dy > dx { Rule::Upright } else { Rule::Level })
    };
    if let Some((n, q)) = points.filter_map(|n| here(n).map(|q| (n, q))).filter(|x| gap(x.1, p) <= reach && first.is_none_or(|f| gap(f, x.1) > 1e-6)).min_by(|a, b| gap(a.1, p).total_cmp(&gap(b.1, p))) {
        return Caught { at: q, point: Some(n.into()), way: way(q), on: None };
    }
    let mut c = Caught { at: p, way: way(p), ..Caught::default() };
    if let (Some(f), Some(w)) = (first, c.way) {
        let k = (w == Rule::Level) as usize;
        c.at[k] = f[k];
    }
    if let Some((n, (q, t))) = s.items.iter().map(Item::id).filter_map(|n| nearest(s, at, &n, p).map(|q| (n, q))).filter(|x| gap(x.1.0, p) <= reach).min_by(|a, b| gap(a.1.0, p).total_cmp(&gap(b.1.0, p))) {
        let middle = match s.get(&n) { Some(Item::Line { ends: [a, b], .. }) => here(a).zip(here(b)).map(|(a, b)| [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]).filter(|m| (0.3..0.7).contains(&t) && gap(*m, p) <= reach), _ => None };
        // On it and level too, when the one does not spoil the other by more than the pointer can tell.
        let to = middle.unwrap_or(q);
        if c.way.is_some() && middle.is_some() && gap(c.at, to) > reach * 0.5 {
            c.way = None;
        }
        (c.at, c.on) = (to, Some((if middle.is_some() { Rule::Middle } else { Rule::Coincident }, n)));
    }
    c
}

/// Commands that build on each other, with a copy of the sketch that knows which names are taken.
struct Pen {
    s: Sketch,
    out: Vec<String>,
}

impl Pen {
    fn go(&mut self, c: String) {
        if self.s.act(&c).is_ok() {
            self.out.push(c);
        }
    }
    fn at(&mut self, p: [f64; 2]) -> String {
        let n = self.s.fresh("p");
        self.go(format!("add point {n} {} {}", p[0], p[1]));
        n
    }
    fn point(&mut self, c: &Caught) -> String {
        if let Some(p) = &c.point {
            return p.clone();
        }
        let n = self.at(c.at);
        if let Some((r, on)) = &c.on {
            self.go(format!("add {} {n} {on}", r.word()));
        }
        n
    }
    fn line(&mut self, a: &str, b: &str) -> String {
        let n = self.s.fresh("line");
        self.go(format!("add line {n} {a} {b}"));
        n
    }
    fn arc(&mut self, m: &str, a: &str, b: &str) -> String {
        let n = self.s.fresh("arc");
        self.go(format!("add arc {n} {m} {a} {b}"));
        n
    }
}

/// The middle of the circle through three points, none when they lie on one line.
fn middle(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<[f64; 2]> {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let k = 2. * (u[0] * v[1] - u[1] * v[0]);
    let (l, m) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    (k.abs() > 1e-6 * l.max(m)).then(|| [a[0] + (v[1] * l - u[1] * m) / k, a[1] + (u[0] * m - v[0] * l) / k])
}

/// The commands that draw something with the pointer. `typed` are sizes that were typed meanwhile: the length of a line,
/// the radius of a circle, the width and the height of a rectangle.
pub fn draw(s: &Sketch, tool: Tool, c: &[Caught], typed: &[String]) -> Vec<String> {
    let mut p = Pen { s: s.clone(), out: vec![] };
    let size = |k: usize| typed.get(k).map(|t| t.trim()).filter(|t| !t.is_empty());
    match (tool, c) {
        (Tool::Line, [a, b]) => {
            let (from, to) = (p.point(a), p.point(b));
            let n = p.line(&from, &to);
            if let Some(w) = b.way {
                p.go(format!("add {} {n}", w.word()));
            }
            if let Some(t) = size(0) {
                p.go(format!("add distance {n} = {t}"));
            }
        }
        (Tool::Rectangle, [a, c]) => {
            let (one, three) = (p.point(a), p.point(c));
            let (two, four) = (p.at([c.at[0], a.at[1]]), p.at([a.at[0], c.at[1]]));
            let l = [(&one, &two), (&two, &three), (&three, &four), (&four, &one)].map(|(a, b)| p.line(a, b));
            l.iter().enumerate().for_each(|(i, n)| p.go(format!("add {} {n}", if i % 2 == 0 { "level" } else { "upright" })));
            (0..2).for_each(|k| if let Some(t) = size(k) { p.go(format!("add distance {} = {t}", l[k])) });
        }
        (Tool::Circle, [m, rim]) => {
            let (mid, n) = (p.point(m), p.s.fresh("circle"));
            p.go(format!("add circle {n} {mid} {}", gap(m.at, rim.at)));
            match (size(0), &rim.point) {
                (Some(t), _) => p.go(format!("add radius {n} = {t}")),
                (None, Some(q)) => p.go(format!("add on {q} {n}")),
                _ => {}
            }
        }
        (Tool::Arc, [a, b, c]) => {
            let Some(m) = middle(a.at, b.at, c.at) else { return vec![] };
            let (from, to, mid) = (p.point(a), p.point(b), p.at(m));
            // Seen from the first point to the second, what goes the left way round lies at the right.
            let right = (b.at[0] - a.at[0]) * (c.at[1] - a.at[1]) - (b.at[1] - a.at[1]) * (c.at[0] - a.at[0]) < 0.;
            let n = if right { p.arc(&mid, &from, &to) } else { p.arc(&mid, &to, &from) };
            if let Some(t) = size(0) {
                p.go(format!("add radius {n} = {t}"));
            }
        }
        (Tool::Slot, [a, b, c]) => {
            let (u, l) = ([b.at[0] - a.at[0], b.at[1] - a.at[1]], gap(a.at, b.at));
            let r = ((u[0] * (c.at[1] - a.at[1]) - u[1] * (c.at[0] - a.at[0])) / l.max(1e-12)).abs();
            if l < 1e-3 || r < 1e-3 {
                return vec![];
            }
            let side = [-u[1] / l * r, u[0] / l * r];
            let (m, q) = (p.point(a), p.point(b));
            let e = [(a.at, -1.), (b.at, -1.), (b.at, 1.), (a.at, 1.)].map(|(m, k)| p.at([m[0] + side[0] * k, m[1] + side[1] * k]));
            let (low, right, high, left) = (p.line(&e[0], &e[1]), p.arc(&q, &e[1], &e[2]), p.line(&e[2], &e[3]), p.arc(&m, &e[3], &e[0]));
            for (a, b) in [(&low, &right), (&high, &right), (&high, &left), (&low, &left)] {
                p.go(format!("add touch {a} {b}"));
            }
            p.go(format!("add equal {right} {left}"));
            if let Some(w) = b.way {
                p.go(format!("add {} {m} {q}", w.word()));
            }
            if let Some(t) = size(0) {
                p.go(format!("add radius {right} = {t}"));
            }
        }
        _ => {}
    }
    p.out
}

/// The rules that what is picked can have, each as the command that gives it. Those with a size come with the size that is
/// drawn now.
pub fn offers(s: &Sketch, at: &Solved, picked: &[String]) -> Vec<(Rule, String)> {
    let mut out: Vec<(Rule, String)> = vec![];
    let mut orders = vec![picked.to_vec()];
    (1..picked.len()).for_each(|k| { let mut p = picked.to_vec(); p.rotate_left(k); orders.push(p) });
    for (word, rule, _) in RULES.into_iter().filter(|r| r.1 != Rule::Hole) {
        let fits = orders.iter().find(|o| rule.fits(&o.iter().filter_map(|n| s.kind(n)).collect::<String>()));
        let Some(o) = fits else { continue };
        let id = format!("{word} {}", o.join(" "));
        if s.find(&id).is_some() {
            continue;
        }
        if !rule.sized() {
            out.push((rule, format!("add {id}")));
        } else if let Some(v) = measured(s, at, rule, o) && v > 1e-4 && (rule != Rule::Angle || v < 179.99) {
            out.push((rule, format!("add {id} = {}{}", crate::sketch::short((v * 100.).round() / 100.), if rule == Rule::Angle { "" } else { " mm" })));
        }
    }
    out
}

/// The size of what is picked, as the command that takes it and the size it has now: one that is there to be changed, or a
/// new one.
pub fn size_of(s: &Sketch, at: &Solved, picked: &[String]) -> Option<(String, String)> {
    let has = s.items.iter().find_map(|i| match i { Item::Rule { rule, of, size } if rule.sized() && of.len() == picked.len() && of.iter().all(|o| picked.contains(o)) => Some((format!("set {}", i.id()), size.clone())), _ => None });
    let new = |p: &[String]| offers(s, at, p).into_iter().find(|o| o.0.sized()).and_then(|o| o.1.split_once(" = ").map(|(c, v)| (c.to_string(), v.to_string())));
    has.or_else(|| new(picked)).or_else(|| match picked {
        // Two lines in one direction have no angle, but a distance from the end of the one to the other.
        [a, b] => if let Some(Item::Line { ends, .. }) = s.get(b) { new(&[ends[0].clone(), a.clone()]).filter(|_| s.kind(a) == Some('l')) } else { None },
        _ => None,
    })
}

/// What is picked after a press with the size tool. `mine`: what was picked before was pressed with this tool too, so a
/// second thing can go with it. A line that is only still picked from being drawn does not count.
pub fn size_press(s: &Sketch, at: &Solved, picked: &[String], mine: bool, hit: Option<&str>) -> Vec<String> {
    let Some(hit) = hit.map(String::from) else { return vec![] };
    if let ([first], true) = (picked, mine) && *first != hit {
        let both = vec![first.clone(), hit.clone()];
        if size_of(s, at, &both).is_some() {
            return both;
        }
    }
    vec![hit]
}

/// The sign of a constraint in the drawing and in its list. Letters, since a dash and a bar look like the drawing itself.
pub fn sign(rule: Rule) -> &'static str {
    match rule {
        Rule::Level => "H",
        Rule::Upright => "V",
        Rule::Equal => "=",
        Rule::Parallel => "//",
        Rule::Square => "+",
        Rule::Touch => "T",
        Rule::Middle => "M",
        Rule::Mirror => "S",
        Rule::Coincident => "C",
        Rule::Distance | Rule::Across | Rule::Up | Rule::Radius | Rule::Angle | Rule::Hole => "",
    }
}

/// How far each box, given by its middle and its size, has to go so that it lies on no line and on no box before it. What
/// stands free stays. Each goes to the nearest place, and no further than 60: where there is no room, a line matters less
/// than another box, and then it stays where it is.
pub fn spread(boxes: &[([f64; 2], [f64; 2])], lines: &[[[f64; 2]; 2]]) -> Vec<[f64; 2]> {
    const FAR: f64 = 60.;
    let mut steps: Vec<[f64; 2]> = (-12i32..=12).flat_map(|i| (-12i32..=12).map(move |j| [i as f64 * 5., j as f64 * 5.])).filter(|s| s[0].hypot(s[1]) <= FAR).collect();
    steps.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
    let mut put: Vec<([f64; 2], [f64; 2])> = vec![];
    boxes.iter().map(|(at, size)| {
        let half = [size[0] / 2. + 1., size[1] / 2. + 1.];
        // Only what it can come to at all.
        let near: Vec<&[[f64; 2]; 2]> = lines.iter().filter(|l| (0..2).all(|k| l[0][k].min(l[1][k]) < at[k] + half[k] + FAR && l[0][k].max(l[1][k]) > at[k] - half[k] - FAR)).collect();
        let clear = |by: &[f64; 2]| put.iter().all(|(q, s)| (0..2).any(|k| (at[k] + by[k] - q[k]).abs() >= (size[k] + s[k]) / 2.));
        let off = |by: &[f64; 2]| near.iter().all(|l| !crosses(l, [at[0] + by[0], at[1] + by[1]], half));
        let by = steps.iter().find(|s| clear(s) && off(s)).or_else(|| steps.iter().find(|s| clear(s))).copied().unwrap_or_default();
        put.push(([at[0] + by[0], at[1] + by[1]], *size));
        by
    }).collect()
}

/// Whether a line goes through a box: what is left of it after each side of the box has cut it.
fn crosses(l: &[[f64; 2]; 2], at: [f64; 2], half: [f64; 2]) -> bool {
    let (mut from, mut to) = (0f64, 1f64);
    for k in 0..2 {
        let (start, way) = (l[0][k] - at[k], l[1][k] - l[0][k]);
        if way.abs() < 1e-12 {
            if start.abs() >= half[k] {
                return false;
            }
        } else {
            let (a, b) = ((-half[k] - start) / way, (half[k] - start) / way);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
    }
    from < to
}

/// A size as it is drawn, in mm or degrees.
pub fn measured(s: &Sketch, at: &Solved, rule: Rule, of: &[String]) -> Option<f64> {
    let p = |n: &String| at.points.get(n).copied();
    let line = |n: &String| match s.get(n)? { Item::Line { ends: [a, b], .. } => Some((a.clone(), b.clone())), _ => None };
    match (rule, of) {
        (Rule::Radius, [c]) => at.radius.get(c).copied(),
        (Rule::Across | Rule::Up, of) => {
            let (a, b) = match of { [l] => line(l)?, [a, b] => (a.clone(), b.clone()), _ => return None };
            let (a, b) = (p(&a)?, p(&b)?);
            let k = (rule == Rule::Up) as usize;
            // Straight up or straight across it is the distance, which is offered anyway.
            ((a[0] - b[0]).abs() > 1e-4 && (a[1] - b[1]).abs() > 1e-4).then(|| (a[k] - b[k]).abs())
        }
        (Rule::Distance, [l]) => { let (a, b) = line(l)?; Some(gap(p(&a)?, p(&b)?)) }
        (Rule::Distance, [a, b]) => match line(b) {
            None => Some(gap(p(a)?, p(b)?)),
            Some((c, d)) => { let (a, c, d) = (p(a)?, p(&c)?, p(&d)?); Some(((d[0] - c[0]) * (a[1] - c[1]) - (d[1] - c[1]) * (a[0] - c[0])).abs() / gap(c, d).max(1e-12)) }
        },
        (Rule::Angle, [l, k]) => {
            let ((a, b), (c, d)) = (line(l)?, line(k)?);
            // Away from the point that the two share, as the solver has it.
            let (a, b, c, d) = if a == d { (a, b, d, c) } else if b == c { (b, a, c, d) } else if b == d { (b, a, d, c) } else { (a, b, c, d) };
            let w = |a: &String, b: &String| { let (a, b) = (p(a)?, p(b)?); Some([b[0] - a[0], b[1] - a[1]]) };
            let (u, v) = (w(&a, &b)?, w(&c, &d)?);
            Some((u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]).abs().to_degrees())
        }
        _ => None,
    }
}

/// Where things stand in the text, for a sketch that has no answer.
pub fn drawn(s: &Sketch) -> Solved {
    let mut out = Solved::default();
    out.points.insert("origin".into(), [0.; 2]);
    for i in &s.items {
        if let Item::Point { name, at } = i { out.points.insert(name.clone(), *at); }
    }
    for i in &s.items {
        match i {
            Item::Circle { name, radius, .. } => _ = out.radius.insert(name.clone(), *radius),
            Item::Arc { name, middle, ends: [a, _], .. } => { let r = gap(out.points[middle], out.points[a]); out.radius.insert(name.clone(), r); }
            _ => {}
        }
    }
    out
}

/// A thing as points, for the screen.
pub fn trace(s: &Sketch, at: &Solved, name: &str) -> Vec<[f64; 2]> {
    let p = |n: &String| at.points.get(n).copied();
    let round = || {
        let r = at.radius.get(name).copied()?;
        Some(match s.get(name)? {
            Item::Circle { middle, .. } => (p(middle)?, r, 0., std::f64::consts::TAU),
            Item::Arc { middle, ends: [a, b], .. } => {
                let m = p(middle)?;
                let turn = |q: [f64; 2]| (q[1] - m[1]).atan2(q[0] - m[0]);
                let from = turn(p(a)?);
                (m, r, from, (turn(p(b)?) - from).rem_euclid(std::f64::consts::TAU))
            }
            _ => return None,
        })
    };
    if let Some(Item::Line { ends, .. }) = s.get(name) {
        return ends.iter().filter_map(p).collect();
    }
    let Some((m, r, from, by)) = round() else { return vec![] };
    let n = (by / 0.06).ceil().max(2.) as usize;
    (0..=n).map(|i| { let a = from + by * i as f64 / n as f64; [m[0] + r * a.cos(), m[1] + r * a.sin()] }).collect()
}
