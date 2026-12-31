//! A part as text: its values and its steps. It is TOML, so a person can write it, an agent can, and Git shows what
//! changed in it line by line.
//!
//! ```toml
//! name = "Motor mount"
//! material = "Aluminium 6061"
//!
//! [values]
//! wide = "40 mm"
//!
//! [[step]]
//! name = "Plate"
//! do = "extrude"
//! on = "ground"
//! by = "4 mm"
//! shape = [{ rect = ["wide", "30 mm"], corner = "3 mm" }]
//! ```
//!
//! Instead of a `shape`, a step can have a [`sketch`]: points, lines and rules between them.

pub mod assembly;
pub mod family;
pub mod mates;
pub mod outline;
pub mod pen;
pub mod sketch;
pub mod solve;

use quarter_units::{Kind, names_in, work};
use toml::{Table, Value as T};

use sketch::Sketch;

/// What the steps of a file mean changes when a fault in it is repaired. A file says which meaning it was drawn with.
pub const RULES_NOW: u8 = 2;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Doc {
    pub name: String,
    pub material: String,
    /// 0 for a file of before [`RULES_NOW`]. A step of it that comes out different now says so, until the file is saved.
    pub rules: u8,
    /// Names for sizes, with what they are worth. Later ones may use earlier ones.
    pub values: Vec<(String, String)>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: String,
    /// Left out, but kept.
    pub off: bool,
    pub make: Make,
}

/// Where and how a drawing lies: "ground", "front", "right", or a face such as "Plate.top".
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Place {
    pub on: String,
    /// Moved off that plane by this much.
    pub lift: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Make {
    /// A drawing pulled up into a solid, or with `cut` pushed into what is there.
    Pull { place: Place, shapes: Vec<Shape>, by: String, through: bool, both: bool, draft: String, cut: bool },
    /// A drawing turned around a line through its origin.
    Turn { place: Place, shapes: Vec<Shape>, around: String, angle: String, cut: bool },
    /// A drawing carried along a path. The path begins at the 0, 0 of the drawing, square to its plane; each point is x and y on the plane and how far away from it.
    /// Where it turns it is bent round with this radius.
    Sweep { place: Place, shapes: Vec<Shape>, path: Vec<[String; 3]>, bend: String, cut: bool },
    /// From one outline on the plane to a second one over it.
    Loft { place: Place, shapes: Vec<Shape>, by: String, cut: bool },
    /// Drilled holes, each at two numbers on its face.
    Hole { on: String, at: Vec<[String; 2]>, size: String, fit: String, depth: String, head: String },
    Round { edges: Vec<String>, by: String },
    Bevel { edges: Vec<String>, by: String },
    /// Hollowed out, open at these faces.
    Hollow { open: Vec<String>, wall: String },
    /// Steps done again along a line or around one.
    Repeat { steps: Vec<String>, along: [String; 3], around: String, count: String, angle: String },
    /// The whole part again on the other side of a plane.
    Mirror { across: String },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shape {
    pub kind: Outline,
    pub at: [String; 2],
    /// Degrees.
    pub turn: String,
    /// Taken out of the others.
    pub hole: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Rect { size: [String; 2], corner: String },
    Circle(String),
    /// Length from round end to round end, and width.
    Slot([String; 2]),
    /// How many sides, and how wide from side to side.
    Polygon([String; 2]),
    Points { at: Vec<[String; 2]>, corner: String },
    /// Drawn with the pointer, with rules. It stands alone in its step.
    Sketch(Sketch),
}

impl Default for Outline {
    fn default() -> Outline {
        Outline::Rect { size: ["20 mm".into(), "20 mm".into()], corner: String::new() }
    }
}

/// A value of a part as it was worked out: a length in m, or a plain number.
pub type Worked = (String, Result<(f64, Kind), String>);

/// What the names of a part are worth. They may stand in any order, and only a ring of them has no answer.
pub fn worked(values: &[(String, String)]) -> Vec<Worked> {
    let mut out: Vec<Worked> = vec![];
    let mut left: Vec<usize> = (0..values.len()).collect();
    // Each time all those whose names are known already. The first value of a name is the one that counts.
    let first = |n: &str| values.iter().position(|v| v.0 == n);
    let mut done = vec![false; values.len()];
    let mut found: Vec<Option<Result<(f64, Kind), String>>> = vec![None; values.len()];
    loop {
        let ready: Vec<usize> = left.iter().copied().filter(|i| names_in(&values[*i].1).iter().filter_map(|n| first(n)).all(|j| done[j])).collect();
        if ready.is_empty() {
            break;
        }
        for i in ready {
            let (name, text) = &values[i];
            let known = |n: &str| named(&out, n);
            // A value is a length, or a plain number such as how many.
            let v = [Kind::LENGTH, Kind::NUMBER].into_iter().find_map(|k| {
                let plain_number = k == Kind::LENGTH && text.trim().parse::<f64>().is_ok();
                work(text, k, if k == Kind::LENGTH { "mm" } else { "" }, &known).ok().filter(|_| !plain_number).map(|v| (v, k))
            });
            let v = v.ok_or_else(|| work(text, Kind::LENGTH, "mm", &known).err().map(|e| broken(&out, text).unwrap_or(e)).unwrap_or_else(|| "It could not be calculated.".into()));
            found[i] = Some(v.clone());
            done[i] = true;
            if first(name) == Some(i) {
                out.push((name.clone(), v));
            }
            left.retain(|x| *x != i);
        }
    }
    let ring: Vec<&str> = left.iter().map(|i| values[*i].0.as_str()).collect();
    values.iter().zip(found).map(|(v, f)| (v.0.clone(), f.unwrap_or_else(|| Err(format!("Circular reference: {} depend on each other.", ring.join(", ")))))).collect()
}

/// A name that is there, but has no value itself.
fn broken(values: &[Worked], text: &str) -> Option<String> {
    let names = names_in(text);
    values.iter().find_map(|(n, v)| v.as_ref().err().filter(|_| names.contains(n)).map(|e| format!("The value {n} is not valid: {e}")))
}

fn named(values: &[Worked], n: &str) -> Option<(f64, Kind)> {
    values.iter().find(|v| v.0 == n).and_then(|v| v.1.clone().ok())
}

/// A text as a length in mm.
pub fn length(t: &str, values: &[Worked]) -> Result<f64, String> {
    work(t, Kind::LENGTH, "mm", &|n| named(values, n)).map(|v| (v * 1e12).round() / 1e9).map_err(|e| broken(values, t).unwrap_or(e))
}

/// A text as a number without a unit, such as degrees.
pub fn plain(t: &str, values: &[Worked]) -> Result<f64, String> {
    work(t, Kind::NUMBER, "", &|n| named(values, n)).map_err(|e| broken(values, t).unwrap_or(e))
}

impl Make {
    pub fn sketch(&self) -> Option<&Sketch> {
        let (Make::Pull { shapes, .. } | Make::Turn { shapes, .. }) = self else { return None };
        shapes.iter().find_map(|s| if let Outline::Sketch(s) = &s.kind { Some(s) } else { None })
    }
    pub fn sketch_mut(&mut self) -> Option<&mut Sketch> {
        let (Make::Pull { shapes, .. } | Make::Turn { shapes, .. }) = self else { return None };
        shapes.iter_mut().find_map(|s| if let Outline::Sketch(s) = &mut s.kind { Some(s) } else { None })
    }
    pub fn word(&self) -> &'static str {
        match self {
            Make::Pull { cut: false, .. } => "Extrude",
            Make::Pull { .. } => "Cut",
            Make::Turn { cut: false, .. } => "Revolve",
            Make::Turn { .. } => "Revolved cut",
            Make::Sweep { cut: false, .. } => "Sweep",
            Make::Sweep { .. } => "Swept cut",
            Make::Loft { cut: false, .. } => "Loft",
            Make::Loft { .. } => "Lofted cut",
            Make::Hole { .. } => "Holes",
            Make::Round { .. } => "Fillet",
            Make::Bevel { .. } => "Chamfer",
            Make::Hollow { .. } => "Shell",
            Make::Repeat { .. } => "Pattern",
            Make::Mirror { .. } => "Mirror",
        }
    }
}

// ---------- reading

struct Reads<'a> {
    t: &'a Table,
    step: &'a str,
}

/// A number may be written without quotes.
fn text(v: &T) -> Option<String> {
    Some(match v {
        T::String(s) => s.clone(),
        T::Integer(i) => i.to_string(),
        T::Float(f) => f.to_string(),
        _ => return None,
    })
}

impl Reads<'_> {
    fn err<X>(&self, key: &str, want: &str) -> Result<X, String> {
        Err(format!("{}: \"{key}\" has to be {want}.", self.step))
    }
    fn say(&self, key: &str) -> Result<String, String> {
        match self.t.get(key) {
            None => Ok(String::new()),
            Some(v) => text(v).map_or_else(|| self.err(key, "a text or a number"), Ok),
        }
    }
    fn yes(&self, key: &str) -> Result<bool, String> {
        match self.t.get(key) {
            None => Ok(false),
            Some(T::Boolean(b)) => Ok(*b),
            Some(_) => self.err(key, "true or false"),
        }
    }
    fn list(&self, key: &str) -> Result<Vec<String>, String> {
        match self.t.get(key) {
            None => Ok(vec![]),
            Some(T::Array(a)) => a.iter().map(text).collect::<Option<_>>().map_or_else(|| self.err(key, "a list of texts"), Ok),
            Some(v) => text(v).map(|s| vec![s]).map_or_else(|| self.err(key, "a list of texts"), Ok),
        }
    }
    fn some<const N: usize>(&self, key: &str) -> Result<Option<[String; N]>, String> {
        if !self.t.contains_key(key) {
            return Ok(None);
        }
        self.list(key)?.try_into().map(Some).or_else(|_| self.err(key, &format!("a list of {N}")))
    }
    fn pairs(&self, key: &str) -> Result<Vec<[String; 2]>, String> {
        let Some(v) = self.t.get(key) else { return Ok(vec![]) };
        let pair = |v: &T| v.as_array()?.iter().map(text).collect::<Option<Vec<_>>>()?.try_into().ok();
        v.as_array().and_then(|a| a.iter().map(pair).collect::<Option<_>>()).map_or_else(|| self.err(key, "a list of pairs, such as [[\"10 mm\", \"5 mm\"]]"), Ok)
    }
    fn triples(&self, key: &str) -> Result<Vec<[String; 3]>, String> {
        let Some(v) = self.t.get(key) else { return Ok(vec![]) };
        let three = |v: &T| v.as_array()?.iter().map(text).collect::<Option<Vec<_>>>()?.try_into().ok();
        v.as_array().and_then(|a| a.iter().map(three).collect::<Option<_>>()).map_or_else(|| self.err(key, "a list of points, such as [[0, 0, \"20 mm\"]]"), Ok)
    }
    /// Shapes with sizes. A sketch with rules stands in an extrude or a revolve only.
    fn plain_shapes(&self) -> Result<Vec<Shape>, String> {
        let v = self.shapes()?;
        if v.iter().any(|s| matches!(s.kind, Outline::Sketch(_))) { Err(format!("{}: a sketch cannot be used here. Give it a shape.", self.step)) } else { Ok(v) }
    }
    fn only(&self, known: &[&str]) -> Result<(), String> {
        match self.t.keys().find(|k| !known.contains(&k.as_str())) {
            Some(k) => Err(format!("{}: \"{k}\" is not known here. Known are {}.", self.step, known.join(", "))),
            None => Ok(()),
        }
    }
    fn shapes(&self) -> Result<Vec<Shape>, String> {
        if self.t.contains_key("sketch") {
            if self.t.contains_key("shape") {
                return Err(format!("{}: it has a shape and a sketch. Keep one of them.", self.step));
            }
            let s = Sketch::read(&self.say("sketch")?).map_err(|e| format!("{}: {e}", self.step))?;
            return Ok(vec![Shape { kind: Outline::Sketch(s), ..Shape::default() }]);
        }
        let Some(v) = self.t.get("shape") else { return Err(format!("{}: it has no shape.", self.step)) };
        let all: Vec<&T> = v.as_array().map_or_else(|| vec![v], |a| a.iter().collect());
        all.into_iter().map(|v| {
            let Some(t) = v.as_table() else { return self.err("shape", "a list of shapes such as { circle = \"10 mm\" }") };
            let r = Reads { t, step: self.step };
            r.only(&["rect", "circle", "slot", "polygon", "points", "corner", "at", "turn", "hole"])?;
            let corner = r.say("corner")?;
            let kind = if let Some(size) = r.some("rect")? {
                Outline::Rect { size, corner }
            } else if t.contains_key("circle") {
                Outline::Circle(r.say("circle")?)
            } else if let Some(s) = r.some("slot")? {
                Outline::Slot(s)
            } else if let Some(s) = r.some("polygon")? {
                Outline::Polygon(s)
            } else if t.contains_key("points") {
                Outline::Points { at: r.pairs("points")?, corner }
            } else {
                return Err(format!("{}: a shape has to be a rect, circle, slot, polygon or points.", self.step));
            };
            Ok(Shape { kind, at: r.some("at")?.unwrap_or_default(), turn: r.say("turn")?, hole: r.yes("hole")? })
        }).collect()
    }
}

impl Doc {
    pub fn read(s: &str) -> Result<Doc, String> {
        let t: Table = s.parse().map_err(|e: toml::de::Error| format!("The file could not be read: {}", e.message()))?;
        let r = Reads { t: &t, step: "The part" };
        r.only(&["name", "material", "rules", "values", "step"])?;
        let rules = match t.get("rules") { None => 0, Some(T::Integer(n)) if (0..=RULES_NOW as i64).contains(n) => *n as u8, Some(T::Integer(_)) => return Err("This part was saved by a newer version of Statics.".into()), Some(_) => return r.err("rules", "a number") };
        let mut d = Doc { name: r.say("name")?, material: r.say("material")?, rules, ..Doc::default() };
        if let Some(v) = t.get("values") {
            let Some(v) = v.as_table() else { return r.err("values", "a table") };
            for (k, v) in v {
                d.values.push((k.clone(), text(v).ok_or_else(|| format!("The value {k} has to be a text or a number."))?));
            }
        }
        let steps = match t.get("step") {
            None => vec![],
            Some(T::Array(a)) => a.iter().collect(),
            Some(_) => return r.err("step", "a list, each begun with [[step]]"),
        };
        for (i, v) in steps.into_iter().enumerate() {
            let Some(t) = v.as_table() else { return r.err("step", "a list, each begun with [[step]]") };
            let name = t.get("name").and_then(text).unwrap_or_else(|| format!("Step {}", i + 1));
            if d.steps.iter().any(|s| s.name == name) {
                return Err(format!("Two steps are called {name}. Each needs its own name, since others point at it."));
            }
            let r = Reads { t, step: &name };
            let place = || Ok::<_, String>(Place { on: r.say("on")?, lift: r.say("lift")? });
            // The words of the trade, and those of before (docs/words.md).
            let what = r.say("do")?;
            let what = match what.as_str() { "extrude" => "pull", "revolve" => "turn", "revolved cut" => "turned cut", "fillet" => "round", "chamfer" => "bevel", "shell" => "hollow", "pattern" => "repeat", w => w };
            let make = match what {
                what @ ("pull" | "cut") => {
                    r.only(&["name", "off", "do", "on", "lift", "shape", "sketch", "by", "through", "both", "draft"])?;
                    Make::Pull { place: place()?, shapes: r.shapes()?, by: r.say("by")?, through: r.yes("through")?, both: r.yes("both")?, draft: r.say("draft")?, cut: what == "cut" }
                }
                what @ ("turn" | "turned cut") => {
                    r.only(&["name", "off", "do", "on", "lift", "shape", "sketch", "around", "angle"])?;
                    Make::Turn { place: place()?, shapes: r.shapes()?, around: r.say("around")?, angle: r.say("angle")?, cut: what != "turn" }
                }
                what @ ("sweep" | "swept cut") => {
                    r.only(&["name", "off", "do", "on", "lift", "shape", "path", "bend"])?;
                    Make::Sweep { place: place()?, shapes: r.plain_shapes()?, path: r.triples("path")?, bend: r.say("bend")?, cut: what != "sweep" }
                }
                what @ ("loft" | "lofted cut") => {
                    r.only(&["name", "off", "do", "on", "lift", "shape", "by"])?;
                    Make::Loft { place: place()?, shapes: r.plain_shapes()?, by: r.say("by")?, cut: what != "loft" }
                }
                "holes" => {
                    r.only(&["name", "off", "do", "on", "at", "size", "fit", "depth", "head"])?;
                    Make::Hole { on: r.say("on")?, at: r.pairs("at")?, size: r.say("size")?, fit: r.say("fit")?, depth: r.say("depth")?, head: r.say("head")? }
                }
                what @ ("round" | "bevel") => {
                    r.only(&["name", "off", "do", "edges", "by"])?;
                    let (edges, by) = (r.list("edges")?, r.say("by")?);
                    if what == "round" { Make::Round { edges, by } } else { Make::Bevel { edges, by } }
                }
                "hollow" => {
                    r.only(&["name", "off", "do", "open", "wall"])?;
                    Make::Hollow { open: r.list("open")?, wall: r.say("wall")? }
                }
                "repeat" => {
                    r.only(&["name", "off", "do", "steps", "along", "around", "count", "angle"])?;
                    Make::Repeat { steps: r.list("steps")?, along: r.some("along")?.unwrap_or_default(), around: r.say("around")?, count: r.say("count")?, angle: r.say("angle")? }
                }
                "mirror" => {
                    r.only(&["name", "off", "do", "across"])?;
                    Make::Mirror { across: r.say("across")? }
                }
                "" => return Err(format!("{name}: \"do\" is missing. It is extrude, cut, revolve, revolved cut, sweep, swept cut, loft, lofted cut, holes, fillet, chamfer, shell, pattern or mirror.")),
                other => return Err(format!("{name}: \"{other}\" is not something a step can do. It is extrude, cut, revolve, revolved cut, sweep, swept cut, loft, lofted cut, holes, fillet, chamfer, shell, pattern or mirror.")),
            };
            d.steps.push(Step { off: r.yes("off")?, name, make });
        }
        Ok(d)
    }

    /// The same text for the same part, so Git shows only what a person changed.
    pub fn write(&self) -> String {
        let q = |s: &str| T::String(s.into()).to_string();
        let mut o = format!("name = {}\n", q(&self.name));
        if !self.material.is_empty() {
            o += &format!("material = {}\n", q(&self.material));
        }
        if self.rules > 0 {
            o += &format!("rules = {}\n", self.rules);
        }
        if !self.values.is_empty() {
            o += "\n[values]\n";
            let mut written: Vec<String> = vec![];
            for (i, (k, v)) in self.values.iter().enumerate() {
                // TOML takes a name once, and a file with it twice cannot be opened again. A name finds the first value
                // that has it, so a later one gets a name of its own, which no other value has.
                let free = |n: &String| !written.contains(n) && !self.values[i + 1..].iter().any(|x| x.0 == *n);
                let k = if written.contains(k) { (2..).map(|n| format!("{k}_{n}")).find(free).unwrap_or_default() } else { k.clone() };
                let key = if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.is_empty() { k.clone() } else { q(&k) };
                o += &format!("{key} = {}\n", q(v));
                written.push(k);
            }
        }
        for s in &self.steps {
            o += &format!("\n[[step]]\nname = {}\n", q(&s.name));
            if s.off {
                o += "off = true\n";
            }
            let mut put = |k: &str, v: &str| if !v.is_empty() { o += &format!("{k} = {}\n", q(v)) };
            let list = |v: &[String]| format!("[{}]", v.iter().map(|x| q(x)).collect::<Vec<_>>().join(", "));
            match &s.make {
                Make::Pull { place, shapes, by, through, both, draft, cut } => {
                    put("do", if *cut { "cut" } else { "extrude" });
                    put("on", &place.on);
                    put("lift", &place.lift);
                    put("by", by);
                    put("draft", draft);
                    for (k, v) in [("through", through), ("both", both)] {
                        if *v {
                            o += &format!("{k} = true\n");
                        }
                    }
                    o += &write_shapes(shapes);
                }
                Make::Turn { place, shapes, around, angle, cut } => {
                    put("do", if *cut { "revolved cut" } else { "revolve" });
                    put("on", &place.on);
                    put("lift", &place.lift);
                    put("around", around);
                    put("angle", angle);
                    o += &write_shapes(shapes);
                }
                Make::Sweep { place, shapes, path, bend, cut } => {
                    put("do", if *cut { "swept cut" } else { "sweep" });
                    put("on", &place.on);
                    put("lift", &place.lift);
                    put("bend", bend);
                    o += &format!("path = [{}]\n", path.iter().map(|p| list(p)).collect::<Vec<_>>().join(", "));
                    o += &write_shapes(shapes);
                }
                Make::Loft { place, shapes, by, cut } => {
                    put("do", if *cut { "lofted cut" } else { "loft" });
                    put("on", &place.on);
                    put("lift", &place.lift);
                    put("by", by);
                    o += &write_shapes(shapes);
                }
                Make::Hole { on, at, size, fit, depth, head } => {
                    put("do", "holes");
                    put("on", on);
                    put("size", size);
                    put("fit", fit);
                    put("depth", depth);
                    put("head", head);
                    o += &format!("at = [{}]\n", at.iter().map(|p| list(p)).collect::<Vec<_>>().join(", "));
                }
                Make::Round { edges, by } | Make::Bevel { edges, by } => {
                    put("do", if matches!(s.make, Make::Round { .. }) { "fillet" } else { "chamfer" });
                    put("by", by);
                    o += &format!("edges = {}\n", list(edges));
                }
                Make::Hollow { open, wall } => {
                    put("do", "shell");
                    put("wall", wall);
                    o += &format!("open = {}\n", list(open));
                }
                Make::Repeat { steps, along, around, count, angle } => {
                    put("do", "pattern");
                    put("count", count);
                    put("around", around);
                    put("angle", angle);
                    o += &format!("steps = {}\n", list(steps));
                    if along.iter().any(|a| !a.is_empty()) {
                        o += &format!("along = {}\n", list(along));
                    }
                }
                Make::Mirror { across } => {
                    put("do", "mirror");
                    put("across", across);
                }
            }
        }
        o
    }
}

fn write_shapes(shapes: &[Shape]) -> String {
    if let [Shape { kind: Outline::Sketch(s), .. }] = shapes {
        return format!("sketch = '''\n{}'''\n", s.write());
    }
    let q = |s: &str| T::String(s.into()).to_string();
    let pair = |p: &[String; 2]| format!("[{}, {}]", q(&p[0]), q(&p[1]));
    let one = |s: &Shape| {
        let mut v = vec![];
        let mut round = "";
        match &s.kind {
            Outline::Rect { size, corner } => {
                v.push(format!("rect = {}", pair(size)));
                round = corner;
            }
            Outline::Circle(d) => v.push(format!("circle = {}", q(d))),
            Outline::Slot(p) => v.push(format!("slot = {}", pair(p))),
            Outline::Polygon(p) => v.push(format!("polygon = {}", pair(p))),
            Outline::Points { at, corner } => {
                v.push(format!("points = [{}]", at.iter().map(pair).collect::<Vec<_>>().join(", ")));
                round = corner;
            }
            // Never beside another shape, so this is not reached from a file or from the window.
            Outline::Sketch(s) => v.push(format!("sketch = {}", q(&s.write()))),
        }
        if !round.is_empty() {
            v.push(format!("corner = {}", q(round)));
        }
        if s.at.iter().any(|a| !a.is_empty()) {
            v.push(format!("at = {}", pair(&s.at)));
        }
        if !s.turn.is_empty() {
            v.push(format!("turn = {}", q(&s.turn)));
        }
        if s.hole {
            v.push("hole = true".into());
        }
        format!("{{ {} }}", v.join(", "))
    };
    match shapes {
        [s] => format!("shape = [{}]\n", one(s)),
        all => format!("shape = [\n{}]\n", all.iter().map(|s| format!("    {},\n", one(s))).collect::<String>()),
    }
}

/// One thing that is not the same: what, before, after. One side is empty for what is new or gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub what: String,
    pub before: String,
    pub after: String,
}

/// What a step says of itself, size by size.
fn sizes(m: &Make) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    let mut add = |k: String, t: &str| if !t.is_empty() { v.push((k, t.to_string())) };
    let yes = |b: bool| if b { "yes" } else { "" };
    let shapes = |add: &mut dyn FnMut(String, &str), all: &[Shape]| {
        for (i, s) in all.iter().enumerate() {
            let of = if all.len() > 1 { format!(" of shape {}", i + 1) } else { String::new() };
            match &s.kind {
                Outline::Rect { size, corner } => {
                    add(format!("size{of}"), &size.join(" × "));
                    add(format!("corners{of}"), corner);
                }
                Outline::Circle(d) => add(format!("diameter{of}"), d),
                Outline::Slot(p) => add(format!("slot{of}"), &p.join(" × ")),
                Outline::Polygon(p) => add(format!("polygon{of}"), &format!("{} sides, {}", p[0], p[1])),
                Outline::Points { at, corner } => {
                    add(format!("points{of}"), &at.iter().map(|p| p.join(", ")).collect::<Vec<_>>().join("; "));
                    add(format!("corners{of}"), corner);
                }
                Outline::Sketch(s) => s.items.iter().for_each(|i| {
                    let (id, all) = (i.id(), i.write());
                    let what = match i { sketch::Item::Rule { size, .. } => if size.is_empty() { "yes" } else { size }, _ => all.trim_start_matches(|c: char| c != ' ').trim_start().trim_start_matches(&id).trim() };
                    add(id, what);
                }),
            }
            if s.at.iter().any(|a| !a.is_empty()) {
                add(format!("place{of}"), &s.at.clone().map(|a| if a.is_empty() { "0".into() } else { a }).join(", "));
            }
            add(format!("turned{of}"), &s.turn);
            add(format!("is a hole{of}"), yes(s.hole));
        }
    };
    match m {
        Make::Pull { place, shapes: s, by, through, both, draft, cut } => {
            add("on".into(), &place.on);
            add(if *cut { "depth" } else { "height" }.into(), if *through { "through" } else { by });
            add("moved off its face".into(), &place.lift);
            add("to both sides".into(), yes(*both));
            add("leaning in".into(), draft);
            shapes(&mut add, s);
        }
        Make::Turn { place, shapes: s, around, angle, .. } => {
            add("on".into(), &place.on);
            add("moved off its face".into(), &place.lift);
            add("around".into(), around);
            add("angle".into(), angle);
            shapes(&mut add, s);
        }
        Make::Sweep { place, shapes: s, path, bend, .. } => {
            add("on".into(), &place.on);
            add("moved off its face".into(), &place.lift);
            path.iter().enumerate().for_each(|(i, p)| add(format!("path point {}", i + 1), &p.clone().map(|a| if a.is_empty() { "0".into() } else { a }).join(", ")));
            add("bend radius".into(), bend);
            shapes(&mut add, s);
        }
        Make::Loft { place, shapes: s, by, .. } => {
            add("on".into(), &place.on);
            add("moved off its face".into(), &place.lift);
            add("height".into(), by);
            shapes(&mut add, s);
        }
        Make::Hole { on, at, size, fit, depth, head } => {
            add("on".into(), on);
            add("size".into(), size);
            add("fit".into(), fit);
            add("depth".into(), depth);
            add("head".into(), head);
            at.iter().enumerate().for_each(|(i, p)| add(format!("hole {}", i + 1), &p.join(", ")));
        }
        Make::Round { edges, by } | Make::Bevel { edges, by } => {
            add(if matches!(m, Make::Round { .. }) { "radius" } else { "width" }.into(), by);
            add("edges".into(), &edges.join(", "));
        }
        Make::Hollow { open, wall } => {
            add("wall".into(), wall);
            add("open at".into(), &open.join(", "));
        }
        Make::Repeat { steps, along, around, count, angle } => {
            add("steps".into(), &steps.join(", "));
            add("how many".into(), count);
            add("around".into(), around);
            add("angle".into(), angle);
            if along.iter().any(|a| !a.is_empty()) {
                add("along".into(), &along.clone().map(|a| if a.is_empty() { "0".into() } else { a }).join(", "));
            }
        }
        Make::Mirror { across } => add("across".into(), across),
    }
    v
}

/// What changed from one version of a part to the next, in the words of the page it is drawn on.
pub fn changes(a: &Doc, b: &Doc) -> Vec<Change> {
    let mut out = vec![];
    let mut line = |what: String, before: &str, after: &str| if before != after { out.push(Change { what, before: before.into(), after: after.into() }) };
    line("name".into(), &a.name, &b.name);
    line("material".into(), &a.material, &b.material);
    let pairs = |a: &[(String, String)], b: &[(String, String)]| -> Vec<(String, String, String)> {
        let of = |l: &[(String, String)], k: &str| l.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
        a.iter().chain(b.iter().filter(|x| !a.iter().any(|y| y.0 == x.0))).map(|x| (x.0.clone(), of(a, &x.0), of(b, &x.0))).collect()
    };
    pairs(&a.values, &b.values).into_iter().for_each(|(k, x, y)| line(k, &x, &y));
    let find = |d: &Doc, n: &str| d.steps.iter().find(|s| s.name == n).cloned();
    for s in &a.steps {
        match find(b, &s.name) {
            None => line(format!("step {}", s.name), s.make.word(), ""),
            Some(t) if t.make.word() != s.make.word() => line(format!("step {}", s.name), s.make.word(), t.make.word()),
            Some(t) => {
                line(format!("step {}", s.name), if s.off { "left out" } else { "used" }, if t.off { "left out" } else { "used" });
                pairs(&sizes(&s.make), &sizes(&t.make)).into_iter().for_each(|(k, x, y)| line(format!("{}, {k}", s.name), &x, &y));
            }
        }
    }
    for s in b.steps.iter().filter(|s| find(a, &s.name).is_none()) {
        line(format!("step {}", s.name), "", s.make.word());
    }
    // The order matters: what is cut before it is rounded is rounded too.
    let order = |d: &Doc, o: &Doc| d.steps.iter().filter(|s| find(o, &s.name).is_some()).map(|s| s.name.clone()).collect::<Vec<_>>().join(", ");
    line("order of the steps".into(), &order(a, b), &order(b, a));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_in_a_part_is_said_in_its_own_words() {
        let a = r#"
name = "Arm"
[values]
long = "110 mm"
[[step]]
name = "Plate"
do = "pull"
by = "4 mm"
shape = [{ rect = ["long", "16 mm"] }]
[[step]]
name = "Holes"
do = "holes"
on = "Plate.top"
size = "M3"
at = [["5 mm", "0"]]
[[step]]
name = "Rim"
do = "bevel"
by = 1
edges = ["Plate.top"]
"#;
        let b = a.replace("110", "125").replace("M3", "M4").replace("name = \"Rim\"", "name = \"Corners\"").replace("\"5 mm\", \"0\"]", "\"5 mm\", \"0\"], [\"9 mm\", \"0\"]");
        let (a, b) = (Doc::read(a).unwrap(), Doc::read(&b).unwrap());
        assert!(changes(&a, &a).is_empty());
        let said: Vec<String> = changes(&a, &b).iter().map(|c| format!("{}: {} > {}", c.what, c.before, c.after)).collect();
        assert_eq!(said, ["long: 110 mm > 125 mm", "Holes, size: M3 > M4", "Holes, hole 2:  > 9 mm, 0", "step Rim: Chamfer > ", "step Corners:  > Chamfer"]);
        let mut c = a.clone();
        c.steps.swap(1, 2);
        assert_eq!(changes(&a, &c)[0].what, "order of the steps");
    }

    #[test]
    fn a_part_with_two_values_of_one_name_can_be_opened_again() {
        // TOML takes a key once in a table (https://toml.io/en/v1.0.0#keys), and the window lets a person type the name
        // of a value that is there already. What is saved has to be read again, with no size lost.
        let step = Step { name: "Plate".into(), off: false, make: Make::Pull { place: Place::default(), shapes: vec![Shape { kind: Outline::Circle("wide".into()), ..Shape::default() }], by: "wide_2".into(), through: false, both: false, draft: String::new(), cut: false } };
        let value = |n: &str, v: &str| (n.to_string(), v.to_string());
        let d = Doc { name: "Arm".into(), material: String::new(), rules: 0, values: vec![value("wide", "40 mm"), value("wide", "10 mm"), value("wide_2", "3 mm"), value("", "1 mm"), value("", "2 mm"), value("wide", "5 mm")], steps: vec![step] };
        let again = Doc::read(&d.write()).unwrap_or_else(|e| panic!("{e}\n{}", d.write()));
        // Every size is still there, in its order, and the steps are the same.
        assert_eq!(again.values.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(), ["40 mm", "10 mm", "3 mm", "1 mm", "2 mm", "5 mm"]);
        assert_eq!(again.steps, d.steps);
        // A name finds the first value that has it. Those keep their names, so every box means what it meant.
        assert_eq!((again.values[0].0.as_str(), again.values[2].0.as_str(), again.values[3].0.as_str()), ("wide", "wide_2", ""));
        let names: std::collections::HashSet<&str> = again.values.iter().map(|v| v.0.as_str()).collect();
        assert_eq!(names.len(), 6);
        // A part without such names is written as it always was.
        let plain = Doc { values: vec![value("wide", "40 mm"), value("high", "10 mm")], ..d.clone() };
        assert_eq!(Doc::read(&plain.write()).unwrap(), plain);
        assert!(plain.write().contains("\n[values]\nwide = \"40 mm\"\nhigh = \"10 mm\"\n"));
    }
}
