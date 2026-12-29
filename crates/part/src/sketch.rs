//! A drawing as text, one line for each thing in it, and the commands that change it. The window, the command line and an
//! agent all send these same commands.
//!
//! ```text
//! point a 0 0
//! point b 40 0
//! line base a b
//! circle hole m 4          its middle, and its radius as it was drawn
//! arc end m b c            its middle, and from b to c the left way round
//! construction line axis a b    helps to draw, and is no edge of the part
//! horizontal base
//! distance a b = wide / 2
//! ```
//! Places are where things were drawn last. What holds is what the rules say, worked out by [`crate::solve`]. `origin` is
//! the 0, 0 of the plane: it is always there and never moves.

use crate::{Doc, Make, Outline, Place, Shape, Step, Worked};
use crate::solve::{Solved, Wrong, settle, solve};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Two points on one spot, or a point on a line or a circle.
    Coincident,
    Level,
    Upright,
    Equal,
    Parallel,
    Square,
    Touch,
    Middle,
    Mirror,
    Distance,
    Across,
    Up,
    Radius,
    Angle,
    /// No place and no size, but what was meant: this outline is a hole in another. So it can be told when it is none.
    Hole,
}

/// The word of each rule, and what it can hold between: p a point, l a line, o a circle or an arc. These are the words of
/// the trade (docs/words.md). The names of [`Rule`] stay when a word changes.
pub const RULES: [(&str, Rule, &[&str]); 15] = [
    ("coincident", Rule::Coincident, &["pp", "pl", "po"]),
    ("horizontal", Rule::Level, &["l", "pp"]),
    ("vertical", Rule::Upright, &["l", "pp"]),
    ("equal", Rule::Equal, &["ll", "oo"]),
    ("parallel", Rule::Parallel, &["ll"]),
    ("perpendicular", Rule::Square, &["ll"]),
    ("tangent", Rule::Touch, &["lo", "ol", "oo"]),
    ("midpoint", Rule::Middle, &["pl"]),
    ("symmetric", Rule::Mirror, &["ppl"]),
    ("distance", Rule::Distance, &["l", "pp", "pl"]),
    ("horizontal distance", Rule::Across, &["l", "pp"]),
    ("vertical distance", Rule::Up, &["l", "pp"]),
    ("radius", Rule::Radius, &["o"]),
    ("angle", Rule::Angle, &["ll"]),
    ("hole", Rule::Hole, &["l", "o"]),
];

/// Words of before, which are in files and in fingers. They are read and never written.
const OLD: [(&str, Rule); 10] = [("same", Rule::Coincident), ("on", Rule::Coincident), ("level", Rule::Level), ("upright", Rule::Upright), ("square", Rule::Square), ("touch", Rule::Touch), ("middle", Rule::Middle), ("mirror", Rule::Mirror), ("across", Rule::Across), ("up", Rule::Up)];

/// The rule that some words begin with, and how many words it has.
fn rule_in(w: &[&str]) -> Option<(Rule, usize)> {
    let is = |r: &str| RULES.iter().find(|x| x.0 == r).map(|x| x.1);
    let two = w.get(..2).and_then(|w| is(&w.join(" "))).map(|r| (r, 2));
    two.or_else(|| { let first = w.first()?; is(first).or_else(|| OLD.iter().find(|o| o.0 == *first).map(|o| o.1)).map(|r| (r, 1)) })
}

impl Rule {
    fn row(self) -> &'static (&'static str, Rule, &'static [&'static str]) {
        RULES.iter().find(|r| r.1 == self).unwrap_or(&RULES[0])
    }
    pub fn word(self) -> &'static str {
        self.row().0
    }
    pub fn fits(self, kinds: &str) -> bool {
        self.row().2.contains(&kinds)
    }
    pub fn sized(self) -> bool {
        matches!(self, Rule::Distance | Rule::Across | Rule::Up | Rule::Radius | Rule::Angle)
    }
    /// What it goes with, in words and in the order that it wants.
    pub fn wants(self) -> String {
        let one = |k: &str| match k { "l" => "a line", "o" => "a circle or arc", "pp" => "two points", "ll" => "two lines", "oo" => "two circles or arcs", "pl" => "a point and a line", "po" => "a point and a circle or arc", "lo" | "ol" => "a line and a circle or arc", "ppl" => "two points and a line", _ => "something else" };
        let mut all: Vec<&str> = self.row().2.iter().map(|k| one(k)).collect();
        all.dedup();
        all.join(", or ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Point { name: String, at: [f64; 2] },
    Line { name: String, ends: [String; 2], help: bool },
    Circle { name: String, middle: String, radius: f64, help: bool },
    /// The left way round from its first end to its second.
    Arc { name: String, middle: String, ends: [String; 2], help: bool },
    Rule { rule: Rule, of: Vec<String>, size: String },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sketch {
    pub items: Vec<Item>,
}

/// Faces of the solid that a side would be taken for.
const TAKEN: [&str; 5] = ["origin", "top", "bottom", "start", "end"];
/// So that a mistake in a file cannot keep the window busy for minutes.
const MOST: usize = 3000;

fn num(t: &str) -> Result<f64, String> {
    t.trim_end_matches(',').parse::<f64>().ok().filter(|v| v.abs() <= 1e6).map(short).ok_or_else(|| format!("\"{t}\" is not a number of millimetres that fits here."))
}

/// Places are kept to a ten-thousandth of a millimetre, as they stand in the text.
pub(crate) fn short(v: f64) -> f64 {
    (v * 1e4).round() / 1e4 + 0.
}

impl Item {
    pub fn read(line: &str) -> Result<Item, String> {
        let (left, size) = line.split_once('=').map_or((line, None), |(a, b)| (a, Some(b.trim())));
        let mut w: Vec<&str> = left.split_whitespace().collect();
        let help = matches!(w.first(), Some(&("construction" | "help")));
        if help {
            w.remove(0);
        }
        let s = |t: &str| t.to_string();
        let item = match *w.as_slice() {
            ["point", n, x, y] if !help => Item::Point { name: s(n), at: [num(x)?, num(y)?] },
            ["line", n, a, b] => Item::Line { name: s(n), ends: [s(a), s(b)], help },
            ["circle", n, m, r] => Item::Circle { name: s(n), middle: s(m), radius: num(r).ok().filter(|r| *r > 0.).ok_or_else(|| format!("The radius of {n} has to be a number above 0."))?, help },
            ["arc", n, m, a, b] => Item::Arc { name: s(n), middle: s(m), ends: [s(a), s(b)], help },
            _ if !help && let Some((rule, n)) = rule_in(&w) => {
                if rule.sized() != size.is_some_and(|t| !t.is_empty()) {
                    let hint = if rule.sized() { "needs a dimension, such as = 10 mm".into() } else if matches!(rule, Rule::Level | Rule::Upright) { format!("takes no dimension. For the distance in one direction write {} distance {} = {}", rule.word(), w[n..].join(" "), size.unwrap_or_default()) } else { "takes no dimension".to_string() };
                    return Err(format!("\"{}\" {hint}.", line.trim()));
                }
                return Ok(Item::Rule { rule, of: w[n..].iter().map(|t| s(t)).collect(), size: s(size.unwrap_or_default()) });
            }
            _ => return Err(format!("\"{}\" is not a line that a sketch knows. It has point NAME X Y, line NAME FROM TO, circle NAME MIDDLE RADIUS, arc NAME MIDDLE FROM TO, or a constraint: {}.", line.trim(), RULES.map(|r| r.0).join(", "))),
        };
        if size.is_some() { Err(format!("\"{}\" takes no dimension. Add it as distance, radius or angle.", line.trim())) } else { Ok(item) }
    }

    pub fn write(&self) -> String {
        let h = |help: &bool| if *help { "construction " } else { "" };
        match self {
            Item::Point { name, at } => format!("point {name} {} {}", short(at[0]), short(at[1])),
            Item::Line { name, ends: [a, b], help } => format!("{}line {name} {a} {b}", h(help)),
            Item::Circle { name, middle, radius, help } => format!("{}circle {name} {middle} {}", h(help), short(*radius).max(1e-4)),
            Item::Arc { name, middle, ends: [a, b], help } => format!("{}arc {name} {middle} {a} {b}", h(help)),
            Item::Rule { size, .. } if !size.is_empty() => format!("{} = {size}", self.id()),
            Item::Rule { .. } => self.id(),
        }
    }

    /// What it is called: its name, or for a rule its words without the size, such as "distance a b".
    pub fn id(&self) -> String {
        match self {
            Item::Point { name, .. } | Item::Line { name, .. } | Item::Circle { name, .. } | Item::Arc { name, .. } => name.clone(),
            Item::Rule { rule, of, .. } => format!("{} {}", rule.word(), of.join(" ")),
        }
    }

    fn kind(&self) -> char {
        match self {
            Item::Point { .. } => 'p',
            Item::Line { .. } => 'l',
            Item::Circle { .. } | Item::Arc { .. } => 'o',
            Item::Rule { .. } => 'r',
        }
    }

    /// What it stands on.
    pub fn uses(&self) -> Vec<&str> {
        match self {
            Item::Point { .. } => vec![],
            Item::Line { ends: [a, b], .. } => vec![a, b],
            Item::Circle { middle, .. } => vec![middle],
            Item::Arc { middle, ends: [a, b], .. } => vec![middle, a, b],
            Item::Rule { of, .. } => of.iter().map(String::as_str).collect(),
        }
    }
}

/// "distance b a" is the same rule as "distance a b", and "level a" the same as "horizontal a". A name is one word.
fn key(id: &str) -> Vec<String> {
    let w: Vec<&str> = id.split_whitespace().collect();
    let (first, rest) = match rule_in(&w) { Some((r, n)) if w.len() > n => (r.word(), &w[n..]), _ => (w.first().copied().unwrap_or_default(), w.get(1..).unwrap_or_default()) };
    let mut of: Vec<String> = rest.iter().map(|t| t.to_string()).collect();
    of.sort_unstable();
    std::iter::once(first.to_string()).chain(of).collect()
}

impl Sketch {
    pub fn read(text: &str) -> Result<Sketch, String> {
        let items = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(Item::read).collect::<Result<_, _>>()?;
        let s = Sketch { items };
        s.check()?;
        Ok(s)
    }

    pub fn write(&self) -> String {
        self.items.iter().map(|i| i.write() + "\n").collect()
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        let k = key(id);
        self.items.iter().position(|i| if k.len() == 1 { i.kind() != 'r' && i.id() == k[0] } else { i.kind() == 'r' && key(&i.id()) == k })
    }

    pub fn get(&self, id: &str) -> Option<&Item> {
        self.items.get(self.find(id)?)
    }

    pub fn kind(&self, name: &str) -> Option<char> {
        if name == "origin" { Some('p') } else { self.get(name).map(Item::kind) }
    }

    /// A name that nothing has yet: line1, line2.
    pub fn fresh(&self, what: &str) -> String {
        (1..).map(|n| format!("{what}{n}")).find(|n| self.find(n).is_none()).unwrap_or_default()
    }

    /// Every name once, and everything that is named is there and fits.
    fn check(&self) -> Result<(), String> {
        if self.items.len() > MOST {
            return Err(format!("A sketch has {MOST} lines of text at most. Make more than one."));
        }
        let mut seen = std::collections::HashMap::new();
        let mut rules = std::collections::HashSet::new();
        for i in &self.items {
            let id = i.id();
            if i.kind() == 'r' {
                if !rules.insert(key(&id).join(" ")) {
                    return Err(format!("\"{id}\" is there twice."));
                }
                continue;
            }
            if let Some((_, r)) = OLD.iter().find(|r| r.0 == id) {
                return Err(format!("\"{id}\" is a word of the sketch language ({}). Use a different name.", r.word()));
            }
            if TAKEN.contains(&id.as_str()) || OLD.iter().any(|r| r.0 == id) || ["equal", "parallel", "distance", "radius", "angle"].contains(&id.as_str()) || !id.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Err(format!("\"{id}\" cannot be a name in a sketch. Take letters, digits and _, and none of {}.", TAKEN.join(", ")));
            }
            if seen.insert(id.clone(), i.kind()).is_some() {
                return Err(format!("Two things are called {id}."));
            }
        }
        for i in &self.items {
            let (id, uses) = (i.id(), i.uses());
            let mut kinds = String::new();
            for (n, u) in uses.iter().enumerate() {
                kinds.push(if *u == "origin" { 'p' } else { *seen.get(*u).ok_or_else(|| format!("{id}: there is no {u}."))? });
                if uses[..n].contains(u) {
                    return Err(format!("{id}: {u} is named twice."));
                }
            }
            let good = match i {
                Item::Rule { rule, .. } => rule.fits(&kinds),
                _ => kinds.chars().all(|k| k == 'p'),
            };
            if !good {
                let goes = match i { Item::Rule { rule, .. } => format!("{} goes with {}", rule.word(), rule.wants()), _ => "it goes from point to point".into() };
                return Err(format!("\"{id}\" does not fit: {goes}."));
            }
        }
        Ok(())
    }

    /// One command. The places are only written down here; [`run`] works them out after the last one.
    ///
    /// ```text
    /// add line l3 a b              any line of a sketch
    /// insert 4 line l3 a b         the same, as the fourth line of the text
    /// move a 10 5                  a point, or a circle to another radius; the rest follows
    /// place a 10 5                 the same, written down as it is, and nothing follows: to take a step back
    /// set distance a b = 50 mm
    /// construction l3              it only helps to draw; "normal l3" makes it an edge of the part again
    /// delete l3                    with the rules that name it, and its ends that nothing else needs
    /// ```
    pub fn act(&mut self, command: &str) -> Result<(), String> {
        let (word, rest) = command.trim().split_once(char::is_whitespace).unwrap_or((command.trim(), ""));
        let rest = rest.trim();
        let missing = |id: &str| format!("There is no {id} in this sketch.");
        let mut next = self.clone();
        match word {
            "add" => next.items.push(Item::read(rest)?),
            "insert" => {
                let (n, line) = rest.split_once(' ').unwrap_or((rest, ""));
                let n = n.parse::<usize>().ok().filter(|n| (1..=self.items.len() + 1).contains(n)).ok_or_else(|| format!("\"{n}\" is not the number of a line here."))?;
                next.items.insert(n - 1, Item::read(line)?);
            }
            "move" | "place" => {
                let w: Vec<&str> = rest.split_whitespace().collect();
                let n = w.first().and_then(|n| self.find(n)).ok_or_else(|| missing(w.first().unwrap_or(&"such point")))?;
                match (&mut next.items[n], &w[1..]) {
                    (Item::Point { at, .. }, [x, y]) => *at = [num(x)?, num(y)?],
                    (Item::Circle { radius, .. }, [r]) => *radius = num(r).ok().filter(|r| *r > 0.).ok_or("The radius has to be a number above 0.")?,
                    _ => return Err("Move a point to two numbers, or a circle to one, its radius.".into()),
                }
            }
            "set" => {
                let Item::Rule { size: new, .. } = Item::read(rest)? else { return Err("Only a distance, a radius or an angle has a size to set.".into()) };
                let id = rest.split('=').next().unwrap_or_default().trim();
                let n = self.find(id).ok_or_else(|| missing(id))?;
                if let Item::Rule { size, .. } = &mut next.items[n] {
                    *size = new;
                }
            }
            "construction" | "help" | "normal" | "edge" => match self.find(rest).map(|n| &mut next.items[n]) {
                Some(Item::Line { help, .. } | Item::Circle { help, .. } | Item::Arc { help, .. }) => *help = word == "construction" || word == "help",
                _ => return Err(format!("There is no line, circle or arc called {rest}.")),
            },
            "delete" => {
                let n = self.find(rest).ok_or_else(|| missing(rest))?;
                let ends: Vec<String> = match &self.items[n] { i @ (Item::Line { .. } | Item::Circle { .. } | Item::Arc { .. }) => i.uses().into_iter().map(String::from).collect(), _ => vec![] };
                let mut gone = vec![next.items.remove(n).id()];
                while let Some(id) = gone.pop() {
                    while let Some(k) = next.items.iter().position(|i| i.uses().contains(&id.as_str())) {
                        gone.push(next.items.remove(k).id());
                    }
                    if gone.is_empty() {
                        let idle = |p: &String| next.find(p).is_some() && !next.items.iter().any(|i| i.kind() != 'r' && i.uses().contains(&p.as_str()));
                        if let Some(p) = ends.iter().find(|p| idle(p)) {
                            gone.push(p.clone());
                            next.items.retain(|i| i.kind() == 'r' || i.id() != *p);
                        }
                    }
                }
            }
            _ => return Err(format!("\"{word}\" is not a command of a sketch. They are add, insert, move, place, set, construction, normal and delete.")),
        }
        next.check()?;
        *self = next;
        Ok(())
    }

    /// The commands that make `self` into `old` again.
    pub fn back_to(&self, old: &Sketch) -> Vec<String> {
        let short = self.way_back(old, false);
        let mut now = self.clone();
        if short.iter().all(|c| now.act(c).is_ok()) && now == *old { short } else { self.way_back(old, true) }
    }

    /// `all`: everything goes and comes again, for lines that stand in another order.
    fn way_back(&self, old: &Sketch, all: bool) -> Vec<String> {
        let (mut now, mut out) = (self.clone(), vec![]);
        let mut go = |now: &mut Sketch, c: String| if now.act(&c).is_ok() { out.push(c) };
        // Something else under the same name is gone too: an arc the other way round, or a circle where a line was.
        let same = |i: &Item| old.get(&i.id()).is_some_and(|o| o.kind() == i.kind() && (i.kind() == 'r' || o.uses() == i.uses()));
        for i in self.items.iter().rev().filter(|i| all || !same(i)).map(Item::id) {
            go(&mut now, format!("delete {i}"));
        }
        // A thing goes in after what it stands on.
        for rank in ["p", "lo", "r"] {
            for i in old.items.iter().filter(|i| rank.contains(i.kind()) && now.find(&i.id()).is_none()).collect::<Vec<_>>() {
                let n = old.items.iter().take_while(|o| *o != i).filter(|o| now.find(&o.id()).is_some()).count();
                go(&mut now, format!("insert {} {}", n + 1, i.write()));
            }
        }
        for i in &old.items {
            let helps = |i: &Item| matches!(i, Item::Line { help: true, .. } | Item::Circle { help: true, .. } | Item::Arc { help: true, .. });
            if now.get(&i.id()).is_some_and(|n| helps(n) != helps(i)) {
                go(&mut now, format!("{} {}", if helps(i) { "construction" } else { "normal" }, i.id()));
            }
            match (i, now.get(&i.id()).cloned()) {
                (Item::Point { name, at }, Some(Item::Point { at: b, .. })) if *at != b => go(&mut now, format!("place {name} {} {}", at[0], at[1])),
                (Item::Circle { name, radius, .. }, Some(Item::Circle { radius: b, .. })) if *radius != b => go(&mut now, format!("place {name} {radius}")),
                (Item::Rule { size, .. }, Some(Item::Rule { size: b, .. })) if *size != b => go(&mut now, format!("set {}", i.write())),
                _ => {}
            }
        }
        out
    }
}

/// A part after a few commands on one of its sketches.
pub struct Said {
    pub doc: Doc,
    /// The commands that take all of it back.
    pub back: Vec<String>,
    pub state: Result<Solved, Wrong>,
    /// What was asked for and did not come out so.
    pub notes: Vec<String>,
}

/// A size of a step: its height or depth, "through" for a cut.
fn height(make: &mut Make, t: &str, known: &[Worked]) -> Result<(), String> {
    let Make::Pull { by, through, cut, .. } = make else { return Err("This step has no height to set.".into()) };
    if t == "through" {
        if !*cut {
            return Err("Only a cut goes through. Give the height as a size.".into());
        }
        (*by, *through) = (String::new(), true);
        return Ok(());
    }
    if crate::length(t, known).map_err(|e| format!("\"{t}\" was not understood as a size: {e}"))? <= 0. {
        return Err(format!("\"{t}\" has to be more than 0."));
    }
    (*by, *through) = (t.into(), false);
    Ok(())
}

fn lifted(make: &mut Make, t: &str, known: &[Worked]) -> Result<(), String> {
    let (Make::Pull { place, .. } | Make::Turn { place, .. }) = make else { return Err("This step does not lie on a face.".into()) };
    if t != "none" {
        crate::length(t, known).map_err(|e| format!("\"{t}\" was not understood as a size: {e}"))?;
    }
    place.lift = if t == "none" { String::new() } else { t.into() };
    Ok(())
}

/// A new step with an empty sketch, from `[cut] [on PLACE] [by SIZE|through] [lift SIZE]`.
pub fn begin(doc: &mut Doc, name: &str, words: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.contains(" & ") || doc.steps.iter().any(|s| s.name == name) {
        return Err(format!("There is a step called {name} already, or this is no name for one."));
    }
    let known = crate::worked(&doc.values);
    let mut given: Vec<(&str, String)> = vec![];
    for w in words.split_whitespace() {
        match (w, given.last_mut()) {
            ("cut" | "on" | "by" | "lift", _) => given.push((w, String::new())),
            (_, Some((key, text))) if *key != "cut" => *text = format!("{text} {w}").trim().into(),
            _ => return Err(format!("\"{w}\" was not understood. It is new [cut] [on PLACE] [by SIZE|through] [lift SIZE].")),
        }
    }
    let of = |k: &str| given.iter().find(|g| g.0 == k).map(|g| g.1.as_str());
    let shapes = vec![Shape { kind: Outline::Sketch(Sketch::default()), ..Shape::default() }];
    let mut make = Make::Pull { place: Place { on: of("on").unwrap_or("ground").into(), lift: String::new() }, shapes, by: "5 mm".into(), through: false, both: false, draft: String::new(), cut: of("cut").is_some() };
    if let Some(t) = of("by") {
        height(&mut make, t, &known)?;
    }
    if let Some(t) = of("lift") {
        lifted(&mut make, t, &known)?;
    }
    doc.steps.push(Step { name: name.into(), off: false, make });
    Ok(())
}

/// Does commands on the sketch of a step, all of them or none, and then puts everything where the rules want it. A sketch
/// whose rules contradict each other is kept as it was drawn, and `state` says which ones they are.
///
/// Beside those of [`Sketch::act`] there are some for the step itself: `by SIZE`, `by through`, `lift SIZE`, and
/// `value NAME = SIZE` and `delete value NAME` for the values of the part.
pub fn run(doc: &Doc, step: &str, commands: &[String]) -> Result<Said, String> {
    let mut doc = doc.clone();
    let n = doc.steps.iter().position(|s| s.name == step).ok_or_else(|| format!("There is no step called {step}."))?;
    let old = doc.steps[n].make.sketch().cloned().ok_or_else(|| format!("{step} has no sketch."))?;
    let (mut sent, mut back) = (vec![], vec![]);
    for c in commands {
        let (word, rest) = c.trim().split_once(char::is_whitespace).unwrap_or((c.trim(), ""));
        let rest = rest.trim();
        let say = |e: String| format!("{c}: {e}");
        let gone = (word == "delete").then(|| rest.strip_prefix("value ")).flatten().map(str::trim);
        match (word, gone) {
            ("value", _) => {
                // "at 2" puts it back as the second, which only an undo needs, since their order does not matter.
                let (rest, place) = rest.rsplit_once(" at ").and_then(|(a, n)| Some((a, n.trim().parse::<usize>().ok()?))).map_or((rest, None), |(a, n)| (a, Some(n)));
                let (name, size) = rest.split_once('=').map(|(a, b)| (a.trim(), b.trim())).ok_or_else(|| say("It is value NAME = SIZE.".into()))?;
                if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    return Err(say(format!("\"{name}\" cannot be the name of a value. Take letters, digits and _.")));
                }
                match doc.values.iter_mut().find(|v| v.0 == name) {
                    Some(v) => back.push(format!("value {name} = {}", std::mem::replace(&mut v.1, size.into()))),
                    None => { doc.values.insert(place.map_or(doc.values.len(), |n| n.saturating_sub(1)).min(doc.values.len()), (name.into(), size.into())); back.push(format!("delete value {name}")) }
                }
                if let Some((_, Err(e))) = crate::worked(&doc.values).into_iter().find(|v| v.0 == name) {
                    return Err(say(e));
                }
            }
            (_, Some(name)) => {
                let i = doc.values.iter().position(|v| v.0 == name).ok_or_else(|| say(format!("There is no value called {name}.")))?;
                back.push(format!("value {name} = {} at {}", doc.values.remove(i).1, i + 1));
            }
            ("by" | "lift", _) => {
                let known = crate::worked(&doc.values);
                let make = &mut doc.steps[n].make;
                let was = match (word, &*make) { ("by", Make::Pull { through: true, .. }) => "through".into(), ("by", Make::Pull { by, .. }) => by.clone(), (_, Make::Pull { place, .. } | Make::Turn { place, .. }) if !place.lift.is_empty() => place.lift.clone(), _ => "none".into() };
                if word == "by" { height(make, rest, &known) } else { lifted(make, rest, &known) }.map_err(say)?;
                back.push(format!("{word} {was}"));
            }
            _ => if let Some(s) = doc.steps[n].make.sketch_mut() {
                s.act(c).map_err(say)?;
                if word == "move" && let Some(i) = rest.split_whitespace().next().and_then(|n| s.get(n)) {
                    sent.retain(|x: &Item| x.id() != i.id());
                    sent.push(i.clone());
                }
            },
        }
    }
    let known = crate::worked(&doc.values);
    let (size, number) = (|t: &str| crate::length(t, &known), |t: &str| crate::plain(t, &known));
    let mut notes = vec![];
    let Some(sketch) = doc.steps[n].make.sketch_mut() else { return Err(format!("{step} has no sketch.")) };
    let state = if commands.iter().any(|c| c.trim().starts_with("place ")) { solve(sketch, &size, &number) } else { settle(sketch, &sent.iter().map(Item::id).collect(), &size, &number) };
    if let Ok(at) = &state {
        let where_to = |i: &Item| match i { Item::Point { at, .. } => at.to_vec(), Item::Circle { radius, .. } => vec![*radius], _ => vec![] };
        let is = |n: &str| at.points.get(n).map(|p| p.to_vec()).or_else(|| at.radius.get(n).map(|r| vec![*r])).unwrap_or_default();
        let far = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt();
        let words = |v: &[f64]| v.iter().map(|x| ((x * 1e3).round() / 1e3 + 0.).to_string()).collect::<Vec<_>>().join(", ");
        for i in &sent {
            let (id, to, now) = (i.id(), where_to(i), is(&i.id()));
            let was = old.get(&id).map(where_to).unwrap_or_default();
            if far(&to, &now) > 1e-2 {
                notes.push(if !was.is_empty() && far(&was, &now) <= 1e-3 { format!("{id} stayed at {}. Its constraints hold it there.", words(&now)) } else { format!("{id} moved to {}, not {}. Its constraints limit it.", words(&now), words(&to)) });
            }
        }
        // What came back to where it was is written as it was, so that Git shows no change that is none.
        for i in sketch.items.iter_mut().filter(|_| !sent.is_empty()) {
            if let Some(o) = old.get(&i.id()).filter(|o| !where_to(o).is_empty() && o.kind() == i.kind() && o.uses() == i.uses() && far(&where_to(o), &is(&o.id())) <= 1e-3) {
                match (i, o) {
                    (Item::Point { at, .. }, Item::Point { at: was, .. }) => *at = *was,
                    (Item::Circle { radius, .. }, Item::Circle { radius: was, .. }) => *radius = *was,
                    _ => {}
                }
            }
        }
    }
    // What is a hole now is written down as one, so a later change of a size, also in the file itself, cannot turn it into
    // something else without a word.
    if let Ok(at) = &state && !commands.is_empty() {
        // Not while a hole that is marked is none, since then it is the others that are out of place.
        let seen = crate::outline::look(sketch, at, false);
        for name in seen.holes.iter().filter(|_| seen.lost.is_empty()).filter(|h| !h.iter().any(|n| sketch.find(&format!("hole {n}")).is_some())).map(|h| h[0].clone()).collect::<Vec<_>>() {
            sketch.items.push(Item::Rule { rule: Rule::Hole, of: vec![name], size: String::new() });
        }
    }
    back.reverse();
    // The values first, since the sizes of the sketch can name them.
    back.extend(sketch.back_to(&old));
    Ok(Said { back, state, notes, doc })
}
