//! Sums that a mechanical engineer does by hand before any model: a beam, a bolt, a shaft. Each has its formulas
//! written out, the values that went in, what came out, and what it leaves out.
//!
//! The formulas are the usual ones of any machine design or strength of materials book. Nothing here says that a part
//! is safe: it says how far a number is from a limit that a person chose.

use std::cell::RefCell;
use std::f64::consts::PI;

use quarter_units::{Kind, read};

mod bend;
mod bolts;
mod cases;
mod chain;
mod cool;
mod hertz;
mod line;
mod pipe;
mod pull;
mod threads;
mod tired;

pub use threads::{called, limits_of_inch, listed, Inch, Thread, GRADES, MORE};

/// Each value stands at the source that is named, and somebody read it there: our own notes, not part of this tree A value
/// without a source is not here, and the person types it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub name: &'static str,
    pub e: f64,
    pub yields: f64,
    pub density: f64,
    pub grows: f64,
    /// Poisson's ratio: how much it gets thinner when it is pulled.
    pub nu: f64,
    /// It has fibres, so it is stiff and strong along them and much less across. Every rule that takes a material to be
    /// the same every way is wrong for it, and mostly on the dangerous side.
    pub fibres: bool,
    pub source: &'static str,
}

const fn m(name: &'static str, e_gpa: f64, yields_mpa: f64, density: f64, grows: f64, nu: f64, source: &'static str) -> Material {
    Material { name, e: e_gpa * 1e9, yields: yields_mpa * 1e6, density: density * 1000., grows: grows * 1e-6, nu, fibres: false, source }
}

pub const MATERIALS: [Material; 6] = [
    m("Aluminum 6061-T6", 68.9, 276., 2.70, 23.6, 0.33, "Typical values, not for design: ASM data sheet MA6061T6, quickparts.com/wp-content/uploads/2024/05/Aluminum-6061.pdf"),
    m("Aluminum 7075-T6", 71.7, 503., 2.81, 23.6, 0.33, "Typical values, not for design: ASM data sheet MA7075T6, quickparts.com/wp-content/uploads/2024/05/Aluminum-7075.pdf"),
    m("Aluminum 5052-H32", 70.3, 193., 2.68, 23.8, 0.33, "Typical values, not for design: ASM data sheet, aerospacemetals.com/wp-content/uploads/2023/06/Aluminum-5052-H32.pdf"),
    m("Steel S235", 210., 235., 7.85, 12.0, 0.3, "Minimum yield strength, EN 10025-2: 235 MPa up to 16 mm thick, 225 MPa over 16 to 40 mm, 215 MPa over 40 to 100 mm: metinvestholding.com/en/products/steel-grades/s235jr. E, ν and expansion: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178"),
    m("Steel 4140, normalized", 205., 655., 7.85, 12.2, 0.29, "Typical values of a 25 mm bar, not for design: mwcomponents.com, Alloy Steel Grade 4140 Fact Sheet"),
    m("Stainless steel 304", 193., 215., 8.00, 17.3, 0.29, "Typical values, not for design: ASM data sheet, aerospacemetals.com/wp-content/uploads/2023/07/AISI-Type-304-Stainless-Steel.pdf. E is the lower end of 193 to 200 GPa"),
];
/// The place after the last material: a person types one.
/// The material that a drawn part names. Files of before spell it "Aluminium". A steel that was called hardened had other
/// values than the one of now, so it is not taken for it.
pub fn material_called(name: &str) -> Option<&'static Material> {
    let name = name.replace("Aluminium", "Aluminum");
    MATERIALS.iter().find(|m| m.name == name)
}

const TYPED: &[usize] = &[MATERIALS.len()];

/// Metric coarse threads: diameter, pitch, in mm. ISO 2306, table 1. The other threads of the choice are `MORE`, behind "Other".
pub const THREADS: [(&str, f64, f64); 13] = [("M1.6", 1.6, 0.35), ("M2", 2., 0.4), ("M2.5", 2.5, 0.45), ("M3", 3., 0.5), ("M4", 4., 0.7), ("M5", 5., 0.8), ("M6", 6., 1.), ("M8", 8., 1.25), ("M10", 10., 1.5), ("M12", 12., 1.75), ("M16", 16., 2.), ("M20", 20., 2.5), ("M24", 24., 3.)];
/// Property classes: name, the stress a bolt is proved at, and the one it yields at, in MPa. ISO 898-1:2013, table 3, and for
/// A2-70 and A4-80 the 0.2 % limit of ISO 3506-1, as SCI AD 342 prints it.
pub const CLASSES: [(&str, f64, f64); 6] = [("8.8", 580., 640.), ("10.9", 830., 940.), ("12.9", 970., 1100.), ("4.6", 225., 240.), ("A2-70", 450., 450.), ("A4-80", 600., 600.)];

/// The last choice of a thread, a class and a material: a person types it.
pub const OWN: &str = "Other (enter values)";

pub enum Ask {
    Number { kind: Kind, unit: &'static str, start: &'static str },
    Choice(&'static [&'static str]),
    Material,
    Thread,
    Class,
}

pub struct Field {
    pub id: &'static str,
    pub name: &'static str,
    pub ask: Ask,
    /// Shown only when another field has one of these choices.
    pub when: Option<(&'static str, &'static [usize])>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Plain,
    Good,
    Near,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    /// What it is, for the program: one of a kind in its sum. The name is for people, and may become a better one.
    pub id: &'static str,
    pub name: String,
    pub value: f64,
    pub kind: Kind,
    /// The formula that gave it.
    pub how: &'static str,
    pub grade: Grade,
    /// Something that turns, so it is told in turns a minute.
    pub turns: bool,
}

impl Out {
    pub fn text(&self) -> String {
        told(self.value, self.kind, self.turns)
    }
}

/// As `quarter_units::number`, with the digits in threes from 10 000 on: 1154404 is hard to read.
pub fn number(v: f64) -> String {
    in_threes(&quarter_units::number(v))
}

/// As `quarter_units::write`, with the digits in threes.
pub fn write(v: f64, kind: Kind) -> String {
    in_threes(&quarter_units::write(v, kind))
}

/// Spaces that do not break a line go into whole numbers of five digits and more. Digits behind a point stay together.
fn in_threes(text: &str) -> String {
    let (mut s, mut rest, mut before) = (String::new(), text, ' ');
    while let Some(c) = rest.chars().next() {
        let end = if c.is_ascii_digit() { rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len()) } else { c.len_utf8() };
        let (run, after) = rest.split_at(end);
        if end > 4 && c.is_ascii_digit() && before != '.' {
            run.char_indices().for_each(|(n, c)| {
                if n > 0 && (end - n) % 3 == 0 { s.push('\u{a0}') }
                s.push(c);
            });
        } else {
            s += run;
        }
        (rest, before) = (after, run.chars().last().unwrap_or(' '));
    }
    s
}

fn told(v: f64, kind: Kind, turns: bool) -> String {
    if turns && kind == Kind::RATE { format!("{} rpm", number(v * 60.)) } else { write(v, kind) }
}

pub struct Sum {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub fields: &'static [Field],
    work: fn(&In) -> Result<Vec<Out>, String>,
    /// What this sum does not know.
    pub leaves_out: &'static [&'static str],
}

/// A letter of the formulas: what it stands for, and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub sign: &'static str,
    pub value: f64,
    pub kind: Kind,
    pub means: &'static str,
    pub turns: bool,
}

/// What a sum says about itself beside its results.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    pub marks: Vec<Mark>,
    /// Why results may not be used: the ids of them, or nothing for all of them, and the reason.
    pub stops: Vec<(&'static [&'static str], String)>,
    /// Stresses that were stopped because they are above yield. They are right as elastic ones, and the safety factor is
    /// made of them.
    pub elastic: Vec<&'static str>,
    /// How much worse a result may be than it says, as a part of it, with the reason.
    pub doubts: Vec<(&'static str, f64, String)>,
    /// Results that something left out can only make worse, by an amount that cannot be worked out. A limit that they pass
    /// is not checked. One that they cross already stays crossed.
    pub unknown: Vec<(&'static [&'static str], String)>,
    /// How near to a limit a result cannot be called, as an amount. For one that can be nothing, where a part of it says nothing.
    pub near: f64,
    /// What else a person has to know.
    pub said: Vec<String>,
    /// Which yield strength was taken where the thickness that it goes by is not asked for. The quick page shows it beside the results.
    pub taken: Vec<String>,
    /// What can break it before the thing that was worked out does, and was not checked.
    pub missed: Vec<Missed>,
    /// The words of `stops` that name an empty box: only the results that need it wait for it.
    pub lacks: Vec<String>,
    /// The load cases beside each other, when there are some.
    pub rows: Option<Rows>,
}

/// A small table of words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub title: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Rows {
    /// The title of a table of bolts. The other tables are load cases, and the shares of a tolerance stack.
    pub const BOLTS: &'static str = "Load of each bolt";
    /// The title of the table of a tolerance stack that says which size contributes most.
    pub const SIZES: &'static str = "What contributes most";
    pub fn of_bolts(&self) -> bool {
        self.title == Rows::BOLTS
    }
    pub fn of_sizes(&self) -> bool {
        self.title == Rows::SIZES
    }
    /// A line of text for each row: "Case 1. Largest moment: 45 N·m. Largest stress: 30 MPa."
    pub fn lines(&self) -> Vec<String> {
        self.rows.iter().map(|r| {
            let rest = self.head.iter().zip(r).skip(1).filter(|c| !c.1.is_empty()).map(|(h, c)| format!(" {h}: {c}.")).collect::<String>();
            format!("{}.{rest}", r.first().map_or("", |c| c))
        }).collect()
    }
}

/// One of `POINTS`, with the reason why it counts here.
#[derive(Clone, Debug, PartialEq)]
pub struct Missed {
    pub id: &'static str,
    pub name: &'static str,
    pub why: String,
    /// Statics has worked it out, so only a limit closes it, and no word of a person.
    pub worked: bool,
}

/// What an engineer would miss first, by the sum, with the name that its box has in a sheet. What can decide before the thing
/// that was checked stands here, three at most for each. What only moves a number a little is room on the limit, or stands
/// in `leaves_out`.
pub const POINTS: &[(&str, &str, &str)] = &[
    ("beam", "notch", "Fatigue, welds, notches"),
    ("beam", "held", "Supports and attachment"),
    ("beam", "web", "Local load on a thin wall"),
    ("arm", "joint", "Joint stiffness"),
    ("arm", "blades", "Blade-pass and other excitation"),
    ("bolt", "cycles", "Cyclic load (fatigue)"),
    ("bolt", "thread", "Thread stripping"),
    ("bolt", "head", "Bearing under the head, prying"),
    ("screw", "walls", "Printed layers, thin walls"),
    ("screw", "creep", "Sustained load (creep)"),
    ("shaft", "fatigue", "Fatigue, notches, keyways"),
    ("shaft", "bend", "Deflection, slope at the bearings"),
    ("shaft", "mass", "Mass on the shaft"),
    ("line", "fatigue", "Fatigue, notches, keyways"),
    ("line", "steps", "Shoulders and other diameters"),
    ("tired", "place", "Weld, corrosion, fretting or plating"),
    ("tired", "other", "Other stresses at the same place"),
    ("pull", "weak", "Stress in the hook"),
    ("pull", "cycles", "Cyclic load (fatigue)"),
    ("wind", "cycles", "Cyclic load (fatigue)"),
    ("wind", "clear", "Coils closing on the pin"),
    ("wind", "legs", "Bends at the legs"),
    ("cases", "notch", "Fatigue, welds, notches, shoulders"),
    ("cases", "held", "Supports and attachment"),
    ("cases", "web", "Local load on a thin wall"),
    ("line", "soft", "Soft bearings, force along the shaft"),
    ("column", "beside", "Eccentric load"),
    ("column", "ends", "End fixity"),
    ("column", "twist", "Torsional buckling"),
    ("tube", "ports", "Ends, ports, welds"),
    ("tube", "cycles", "Cyclic pressure (fatigue)"),
    ("tube", "outside", "Vacuum or external pressure"),
    ("plate", "edge", "Edge support, bolts, seal"),
    ("plate", "holes", "Holes, cyclic pressure (fatigue)"),
    ("gap", "least", "Smallest gap, hot or cold"),
    ("gap", "warm", "Warming up: one part is hot before the other"),
    ("gap", "even", "Uneven temperature, other parts in the chain"),
    ("heat", "joint", "Joint between the two parts"),
    ("spring", "cycles", "Cyclic load (fatigue)"),
    ("spring", "side", "Spring buckling"),
    ("spring", "solid", "Coils closing solid"),
    ("stress", "cycles", "Cyclic load (fatigue)"),
    ("stress", "notch", "Stress concentration at holes, notches, welds"),
    ("stress", "brittle", "Brittle material"),
    ("weld", "cycles", "Cyclic load (fatigue)"),
    ("weld", "base", "Base metal at the weld: tearing along the fusion face"),
    ("weld", "joint", "Weld process, electrode and inspection"),
    ("wall", "bridges", "Thermal bridges, studs, fixings, gaps"),
    ("wall", "wet", "Moisture, air leakage and condensation in the wall"),
    ("wall", "time", "Heating up, sun, wind and rain"),
    ("press", "rough", "Surface roughness: part of the interference is smoothed away"),
    ("press", "ends", "Hub ends: higher pressure, fretting and a notch"),
    ("press", "cycles", "Cyclic load (fatigue)"),
    ("tap", "ends", "Countersink, incomplete threads and depth of the hole"),
    ("tap", "wall", "Thin wall round the hole, bending of the threads"),
    ("tap", "cycles", "Cyclic load (fatigue)"),
    ("bearing", "static", "Static load"),
    ("bearing", "axial", "Axial load"),
    ("bearing", "grease", "Lubrication, contamination, speed limit"),
    ("chain", "time", "Heating up: a pulse or a power that changes"),
    ("chain", "sink", "Resistance of the sink at this air flow and power"),
    ("chain", "path", "Heat that leaves another way, and other heat sources"),
    ("hertz", "cycles", "Repeated or rolling load (pitting)"),
    ("hertz", "depth", "Hard layer thinner than the depth of the largest shear"),
    ("hertz", "slide", "Friction and sliding at the surface"),
    ("cool", "film", "Heat transfer coefficient at these conditions"),
    ("cool", "inside", "Temperature differences inside the body (Biot number)"),
    ("cool", "other", "Heat that leaves another way, a power that changes"),
    ("pipe", "fit", "Fittings, valves and entries: none were entered"),
    ("pipe", "rough", "Roughness of the wall, new or aged"),
    ("pipe", "other", "Height difference, pumps, changes of diameter"),
];

/// Points that a calculation has only after a person selected to work something out, or only with some loads: a joint that can slip. A document for one of
/// `POINTS` is not a document for one of these.
pub const LATER: &[(&str, &str, &str)] = &[("bolt", "wall", "Fatigue of the plate and the wall"), ("bolt", "shear", "Bolt shear and hole bearing")];

impl Notes {
    /// The first reason why this result may not be used.
    pub fn stop(&self, out: &str) -> Option<&str> {
        self.stops.iter().find(|s| s.0.is_empty() || s.0.contains(&out)).map(|s| s.1.as_str())
    }
    /// Why a result that passes cannot be called checked.
    pub fn open(&self, out: &str) -> Option<&str> {
        self.unknown.iter().find(|s| s.0.contains(&out)).map(|s| s.1.as_str())
    }
    /// The result as it is shown: with its number, as an elastic stress above yield, or not at all.
    pub fn shown(&self, o: &Out) -> String {
        match self.stops.iter().filter(|s| s.0.is_empty() || s.0.contains(&o.id)).count() {
            0 => o.text(),
            1 if self.elastic.contains(&o.id) => format!("{} (elastic)", o.text()),
            _ => "not valid".into(),
        }
    }
    /// The result with all that the sum leaves out, and why: the other end of what it can be.
    pub fn worst(&self, o: &Out) -> Option<(f64, String)> {
        let less = matches!(o.id, "yield" | "fatigue" | "whirl" | "critical" | "proof" | "open" | "slip" | "seat" | "thread" | "cycles" | "tear" | "buckle" | "load" | "solid" | "first" | "mass" | "loaded" | "shakes" | "stiff" | "cut" | "both" | "bear");
        let (part, why) = self.doubt(o.id).filter(|d| d.0 > 5e-3)?;
        // A value can be below 0, as a pressure drop downhill is. More of it is then still up.
        Some((if less { o.value * (1. - part).max(0.) } else { o.value + o.value.abs() * part }, why))
    }
    /// All that is left out of a result, added up.
    pub fn doubt(&self, out: &str) -> Option<(f64, String)> {
        let all: Vec<_> = self.doubts.iter().filter(|d| out == d.0 && d.1 > 0.).collect();
        (!all.is_empty()).then(|| (all.iter().map(|d| d.1).sum(), all.iter().filter(|d| d.1 > 1e-3).map(|d| d.2.as_str()).collect::<Vec<_>>().join(" ")))
    }
}

/// The values of the fields, by their names.
pub struct In<'a> {
    pub sum: &'a Sum,
    pub given: &'a dyn Fn(&str) -> String,
    /// The material that a person typed, in place of those in the list.
    own: Option<&'a Material>,
    notes: RefCell<Notes>,
}

impl In<'_> {
    fn mark(&self, sign: &'static str, value: f64, kind: Kind, means: &'static str) {
        self.notes.borrow_mut().marks.push(Mark { sign, value, kind, means, turns: self.turns() });
    }
    /// A shaft and a bearing turn. A beam shakes, and that is told in Hz.
    fn turns(&self) -> bool {
        matches!(self.sum.id, "shaft" | "line" | "bearing")
    }
    fn stop(&self, outs: &'static [&'static str], why: String) {
        self.notes.borrow_mut().stops.push((outs, why));
    }
    fn doubt(&self, out: &'static str, part: f64, why: String) {
        self.notes.borrow_mut().doubts.push((out, part, why));
    }
    fn miss(&self, id: &str, why: impl Into<String>) {
        self.miss_as(id, None, why);
    }
    /// Under another name than in `POINTS` or `LATER`, when a part of it does not count here.
    fn miss_as(&self, id: &str, called: Option<&'static str>, why: impl Into<String>) {
        if let Some((_, id, name)) = POINTS.iter().chain(LATER).find(|p| p.0 == self.sum.id && p.1 == id) {
            self.notes.borrow_mut().missed.push(Missed { id, name: called.unwrap_or(name), why: why.into(), worked: false });
        }
    }
    /// The first of these boxes that is empty, as the words for it. None when all are filled, also when one is wrong: who reads that one refuses it.
    fn blank(&self, ids: &[&str]) -> Option<String> {
        for &id in ids {
            if (self.given)(id).trim().is_empty() { return self.num(id).err() }
        }
        None
    }
    /// A size that some of the results do without. When its box is empty it is NaN, with the words for that box: whoever takes it has to hold back all that is made of it.
    fn size_or(&self, id: &str) -> Result<(f64, Option<String>), String> {
        match self.blank(&[id]) {
            None => Ok((self.size(id)?, None)),
            why => Ok((f64::NAN, why)),
        }
    }
    /// Holds back the results that need an empty box, and only those. The point stays open under `name`, so that a sheet without it never passes as a whole.
    fn waits(&self, outs: &'static [&'static str], id: &'static str, name: &'static str, why: &str) {
        let why = format!("{why} It is needed for: {}.", name.to_lowercase());
        let mut notes = self.notes.borrow_mut();
        notes.stops.push((outs, why.clone()));
        notes.lacks.push(why.clone());
        notes.missed.push(Missed { id, name, why, worked: true });
    }
    /// The person says that the load does not change. Only then is fatigue not named.
    fn still(&self) -> bool {
        self.pick("change") == 1
    }
    /// A box that may stay empty.
    fn may(&self, id: &str) -> Result<Option<f64>, String> {
        if (self.given)(id).trim().is_empty() { Ok(None) } else { self.size(id).map(Some) }
    }
    /// A box that may stay empty, and may be 0 but not less.
    fn nothing_or_more(&self, id: &str) -> Result<Option<f64>, String> {
        if (self.given)(id).trim().is_empty() { return Ok(None) }
        let v = self.num(id)?;
        if v >= 0. { Ok(Some(v)) } else { Err(format!("{} cannot be less than 0.", self.raw(id).map_or("It", |f| f.name))) }
    }
    fn raw(&self, id: &str) -> Option<&Field> {
        self.sum.fields.iter().find(|f| f.id == id)
    }
    /// The material, for a sum that holds only when it is the same every way.
    fn same_every_way(&self, id: &str) -> Result<Material, String> {
        let m = self.material(id)?;
        if m.fibres {
            return Err(format!("{} is not isotropic: it is strong along its fibers and weak across them. This calculation is valid only for isotropic materials. Here it would be unconservative. Select a metal or a plastic, or ask the supplier for test data.", m.name));
        }
        Ok(m)
    }
    pub fn num(&self, id: &str) -> Result<f64, String> {
        let f = self.raw(id).ok_or("no such field")?;
        let Ask::Number { kind, unit, .. } = &f.ask else { return Err("not a number".into()) };
        read(&(self.given)(id), *kind, unit).map_err(|e| format!("{}: {e}", f.name))
    }
    /// One that cannot be nothing or less.
    fn size(&self, id: &str) -> Result<f64, String> {
        let v = self.num(id)?;
        if v > 0. { Ok(v) } else { Err(format!("{} must be greater than 0.", self.raw(id).map_or("It", |f| f.name))) }
    }
    pub fn pick(&self, id: &str) -> usize {
        (self.given)(id).parse().unwrap_or(0)
    }
    /// A steel of the list whose least yield strength goes by the thickness: the value of the sheet's table for this part. Where the
    /// thickness is not known, or the table ends before it, what rests on the yield strength is not called good.
    fn by_thickness(&self, m: Material) -> Material {
        const RESTS: &[&str] = &["yield", "tresca", "buckle", "load", "fatigue", "tear", "holds"];
        let rows: Vec<_> = crate::sheet::KNOWN.iter().filter(|k| k.0.split(',').next() == Some(m.name)).collect();
        if rows.is_empty() {
            return m;
        }
        let least = |k: &str| read(k, Kind::PRESSURE, "MPa").unwrap_or(m.yields);
        let Some(mm) = thickness(self.sum.id, self.given) else {
            // A contact and a tapped hole have no thickness to ask for: the least value of the table holds for all that the table has.
            if let ("hertz" | "tap", Some((low, to))) = (self.sum.id, self.thickest(&m)) {
                self.notes.borrow_mut().taken.push(format!("The yield strength of {} goes by the thickness, which is not asked for here. The least value of its source was taken: {}, for parts up to {} mm thick.", m.name, write(low, Kind::PRESSURE), number(to)));
                return Material { yields: low, ..m };
            }
            self.notes.borrow_mut().unknown.push((RESTS, format!("The yield strength of {} goes by the thickness, which this calculation does not know. {} holds up to 16 mm.", m.name, write(m.yields, Kind::PRESSURE))));
            return m;
        };
        if let Some(k) = rows.iter().find(|k| mm <= k.6.1 * (1. + 1e-9)) {
            return Material { yields: least(k.2), ..m };
        }
        let last = rows[rows.len() - 1];
        self.stop(RESTS, format!("This part is {} mm thick, and the source has no yield strength of {} over {} mm. Enter the value from the material certificate.", number(mm), m.name, number(last.6.1)));
        Material { yields: least(last.2), ..m }
    }
    /// The yield strength of the thickest part that the source of a steel of the list has, and that thickness in mm. None where it does not go by it.
    fn thickest(&self, m: &Material) -> Option<(f64, f64)> {
        if self.own.is_some() {
            return None;
        }
        let k = crate::sheet::KNOWN.iter().filter(|k| k.0.split(',').next() == Some(m.name)).next_back()?;
        Some((read(k.2, Kind::PRESSURE, "MPa").ok()?, k.6.1))
    }
    /// One of the list, or the one that a person typed into the boxes below it. A box that the sum does not need is not there.
    fn material(&self, id: &str) -> Result<Material, String> {
        if let Some(m) = self.own {
            return Ok(*m);
        }
        if let Some(m) = MATERIALS.get(self.pick(id)) {
            return Ok(self.by_thickness(*m));
        }
        let v = |k: &str| { let id = format!("{id}_{k}"); if self.raw(&id).is_some() { self.size(&id) } else { Ok(f64::NAN) } };
        let m = Material { name: "The entered material", e: v("e")?, yields: v("s")?, density: v("rho")?, grows: v("g")?, nu: v("nu")?, fibres: self.pick(&format!("{id}_same")) == 1, source: "Entered by hand" };
        if m.nu >= 0.5 { return Err("Poisson's ratio must be between 0 and 0.5.".into()) }
        Ok(m)
    }
}

/// The results alone, without what the sum says about them. Nobody would see there that one is not among them, so an empty box is an error here.
pub fn run(sum: &Sum, given: &dyn Fn(&str) -> String) -> Result<Vec<Out>, String> {
    let (outs, notes) = full(sum, given, None)?;
    notes.lacks.into_iter().next().map_or(Ok(outs), Err)
}

/// The results, with the letters of their formulas and what the sum says against itself.
pub fn full(sum: &Sum, given: &dyn Fn(&str) -> String, own: Option<&Material>) -> Result<(Vec<Out>, Notes), String> {
    let i = In { sum, given, own, notes: RefCell::default() };
    let mut out = (sum.work)(&i)?;
    out.iter_mut().for_each(|o| o.turns = i.turns());
    if own.is_some_and(|m| m.density.is_nan()) {
        // Nobody typed a density. What needs one is left away, and the rest holds.
        out.retain(|o| !o.value.is_nan());
        i.notes.borrow_mut().marks.retain(|m| !m.value.is_nan());
    }
    if out.iter().any(|o| !o.value.is_finite()) { Err("These dimensions give no valid result.".into()) } else { Ok((out, i.notes.into_inner())) }
}

/// A formula with its numbers put in: "σ = M·c / I" becomes "10 N·m · 5 mm / 1667 mm⁴". What stands behind a comma is said
/// in words and stays away.
pub fn put_in(how: &str, marks: &[Mark]) -> String {
    let f = how.split(", ").next().unwrap_or(how);
    let f = f.split_once(" = ").map_or(f, |x| x.1);
    let (mut s, mut rest) = (String::new(), f);
    while let Some(c) = rest.chars().next() {
        let end = if c.is_alphabetic() { rest.find(|c: char| !(c.is_alphabetic() || c.is_ascii_digit() || c == '_')).unwrap_or(rest.len()) } else { c.len_utf8() };
        let (word, after) = rest.split_at(end);
        match marks.iter().find(|m| m.sign == word) {
            Some(m) => {
                let v = told(m.value, m.kind, m.turns);
                // A power belongs to the number and its unit together, and a minus to the number.
                s += &if after.starts_with(['²', '³', '⁴', '^']) && m.kind != Kind::NUMBER || m.value < 0. { format!("({v})") } else { v };
            }
            None if word == "·" => s += " · ",
            None => s += word,
        }
        rest = after;
    }
    s
}

fn out(id: &'static str, name: impl Into<String>, value: f64, kind: Kind, how: &'static str) -> Out {
    Out { id, name: name.into(), value, kind, how, grade: Grade::Plain, turns: false }
}

/// The thickness of the part of a sum that the yield stress goes by, in mm: the diameter of what is round, the thinner side of
/// a flat bar, the wall of a tube and a box, and the thicker one of web and flange.
pub fn thickness(sum: &str, value: &dyn Fn(&str) -> String) -> Option<f64> {
    let v = |id: &str| read(&value(id), Kind::LENGTH, "mm").ok().map(|v| v * 1e3);
    match (sum, value("section").as_str()) {
        ("beam" | "cases" | "column", "0") => Some(v("b")?.min(v("h")?)),
        ("beam" | "cases" | "column", "1") | ("shaft" | "line", _) => v("d"),
        ("tired", _) if value("shape") == "2" => Some(v("b")?.min(v("h")?)),
        ("tired", _) => v("d"),
        ("beam" | "cases" | "column", "4") => Some(v("t")?.max(v("w")?)),
        ("beam" | "cases" | "column", "5") => None,
        ("beam" | "cases" | "column" | "tube" | "plate" | "stress", _) => v("t"),
        // The thicker of the wall of the hub and what the shaft is: its diameter, or the wall of a hollow one.
        ("press", _) => {
            let (d, od) = (v("d")?, v("od")?);
            Some(((od - d) / 2.).max(v("di").map_or(d, |di| (d - di) / 2.))).filter(|t| *t > 0.)
        }
        _ => None,
    }
}

/// How many times it could be loaded before it reaches the limit.
fn margin(id: &'static str, name: impl Into<String>, value: f64, want: f64, how: &'static str) -> Out {
    Out { id, name: name.into(), value, kind: Kind::NUMBER, how, grade: if value < 1. { Grade::Over } else if value < want { Grade::Near } else { Grade::Good }, turns: false }
}

/// What a safety factor loses when the load or the stress is more by this part.
fn loses(more: f64) -> f64 {
    more / (1. + more)
}

const fn num(id: &'static str, name: &'static str, kind: Kind, unit: &'static str, start: &'static str) -> Field {
    Field { id, name, ask: Ask::Number { kind, unit, start }, when: None }
}
const fn num_when(id: &'static str, name: &'static str, kind: Kind, unit: &'static str, start: &'static str, when: (&'static str, &'static [usize])) -> Field {
    Field { id, name, ask: Ask::Number { kind, unit, start }, when: Some(when) }
}
const fn pick(id: &'static str, name: &'static str, ask: Ask) -> Field {
    Field { id, name, ask, when: None }
}

/// Choices are saved by their words. These are the words of older files, and what they are called now.
pub const OLDER: &[(&str, &str)] = &[
    ("Held at one end, loaded at the other", "Cantilever, load at the free end"), ("Held at one end, loaded all along", "Cantilever, uniform load"), ("On two supports, loaded in the middle", "Simply supported, load at midspan"), ("On two supports, loaded all along", "Simply supported, uniform load"), ("Held fast at both ends, loaded in the middle", "Fixed at both ends, load at midspan"),
    ("Flat bar", "Rectangular bar"), ("Tube", "Round tube"), ("Box", "Rectangular tube"), ("I beam", "I-beam"), ("Another one, by its numbers", "Other (enter section properties)"),
    ("Leave room for it", "Allow for it in the check"), ("No room: it is in the load, or the bar stands upright", "Do not allow for it: already in the load, or the beam is vertical"),
    ("Another one, typed", OWN),
    ("Both can turn", "Pinned-pinned"), ("One held fast, the other free", "Fixed-free"), ("One held fast, the other can turn", "Fixed-pinned"), ("Both held fast", "Fixed-fixed"),
    ("Held fast", "Fixed"), ("Resting", "Simply supported"),
    ("Nobody said whether it changes", "Not stated"), ("Nobody said", "Not stated"), ("Comes and goes, between nothing and all of it", "Varies between zero and full torque"), ("Turns about, all of it both ways", "Fully reversed"), ("Comes and goes", "Cyclic"), ("As it was forged", "As-forged"),
];

const SECTIONS: &[&str] = &["Rectangular bar", "Round bar", "Round tube", "Rectangular tube", "I-beam", "Other (enter section properties)"];
const L: Kind = Kind::LENGTH;

/// A cross section: its area, its second moment over the side that it bends over, and the one over the other side.
struct Section {
    a: f64,
    i: f64,
    weak: f64,
    /// From the middle to the edge.
    c: f64,
    /// The formulas of the three.
    how: [&'static str; 3],
}

fn section(i: &In) -> Result<Section, String> {
    let size = |id: &str, sign: &'static str, means: &'static str| i.size(id).inspect(|v| i.mark(sign, *v, L, means));
    let inner = |v: f64, sign: &'static str, means: &'static str| { i.mark(sign, v, L, means); v };
    let x = match i.pick("section") {
        0 => {
            let (b, h) = (size("b", "b", "width")?, size("h", "h", "height")?);
            Section { a: b * h, i: b * h.powi(3) / 12., weak: h * b.powi(3) / 12., c: h / 2., how: ["A = b·h", "I = b·h³ / 12", "I = h·b³ / 12"] }
        }
        1 => {
            let d = size("d", "d", "diameter")?;
            let j = PI * d.powi(4) / 64.;
            Section { a: PI * d * d / 4., i: j, weak: j, c: d / 2., how: ["A = π·d² / 4", "I = π·d⁴ / 64", "I = π·d⁴ / 64"] }
        }
        2 => {
            let (d, t) = (size("d", "d", "outside diameter")?, size("t", "t", "wall")?);
            let k = d - 2. * t;
            if k < 0. { return Err("The wall is thicker than the radius of the tube.".into()) }
            inner(k, "d_i", "inside diameter");
            let j = PI * (d.powi(4) - k.powi(4)) / 64.;
            Section { a: PI * (d * d - k * k) / 4., i: j, weak: j, c: d / 2., how: ["A = π·(d² − d_i²) / 4", "I = π·(d⁴ − d_i⁴) / 64", "I = π·(d⁴ − d_i⁴) / 64"] }
        }
        3 => {
            let (b, h, t) = (size("b", "b", "width")?, size("h", "h", "height")?, size("t", "t", "wall")?);
            let (k, l) = (b - 2. * t, h - 2. * t);
            if k < 0. || l < 0. { return Err("The walls are thicker than the tube.".into()) }
            (inner(k, "b_i", "width inside"), inner(l, "h_i", "height inside"));
            Section { a: b * h - k * l, i: (b * h.powi(3) - k * l.powi(3)) / 12., weak: (h * b.powi(3) - l * k.powi(3)) / 12., c: h / 2., how: ["A = b·h − b_i·h_i", "I = (b·h³ − b_i·h_i³) / 12", "I = (h·b³ − h_i·b_i³) / 12"] }
        }
        5 => {
            // As the maker of a profile prints them.
            let (a, j, weak, c) = (i.size("sa")?, i.size("si")?, i.size("sw")?, i.size("sc")?);
            i.notes.borrow_mut().said.push("The section properties were entered by hand. Local buckling of a thin wall was not checked, because the wall thickness is not known.".into());
            Section { a, i: j, weak, c, how: ["A, as entered", "I, as entered", "I, as entered, about the weak axis"] }
        }
        _ => {
            let (b, h, t, w) = (size("b", "b", "width")?, size("h", "h", "height")?, size("t", "t", "flange")?, size("w", "w", "web")?);
            let l = h - 2. * t;
            if l < 0. || w > b { return Err("The flanges do not fit this height or width.".into()) }
            inner(l, "h_i", "height between the flanges");
            Section { a: b * h - (b - w) * l, i: (b * h.powi(3) - (b - w) * l.powi(3)) / 12., weak: (2. * t * b.powi(3) + l * w.powi(3)) / 12., c: h / 2., how: ["A = b·h − (b − w)·h_i", "I = (b·h³ − (b − w)·h_i³) / 12", "I = (2·t·b³ + h_i·w³) / 12"] }
        }
    };
    (i.mark("A", x.a, Kind::AREA, "cross-sectional area"), i.mark("c", x.c, L, "distance from the neutral axis to the outer fiber"));
    Ok(x)
}

/// Why a wall is so thin that it folds before the whole bar does anything. The bounds are those of AISC 360-16 for steel,
/// tables B4.1a for a push and B4.1b for bending; they go by E and the yield stress, so they are taken for other metals too.
fn folds(i: &In, m: &Material, bends: bool) -> Option<String> {
    let k = (m.e / m.yields).sqrt();
    let v = |id: &str| i.num(id).unwrap_or(0.);
    let (b, h, t, w, d) = (v("b"), v("h"), v("t"), v("w"), v("d"));
    let walls: Vec<(&str, f64, f64)> = match i.pick("section") {
        2 => vec![("Its wall", d / t, if bends { 0.07 } else { 0.11 } * k * k)],
        3 => vec![("The horizontal wall", (b - 2. * t) / t, if bends { 1.12 } else { 1.40 } * k), ("The vertical wall", (h - 2. * t) / t, if bends { 2.42 } else { 1.40 } * k)],
        4 => vec![("Its flange", b / 2. / t, if bends { 0.38 } else { 0.56 } * k), ("Its web", (h - 2. * t) / w, if bends { 3.76 } else { 1.49 } * k)],
        _ => vec![],
    };
    walls.into_iter().find(|w| w.1 > w.2).map(|(what, is, most)| format!("{what} is slender: its width-to-thickness ratio is {}. Above {} it can buckle locally before it yields.", number(is), number(most)))
}

/// Why a high and narrow bar tips over sideways before it yields, after AISC 360-16: F11 for a flat bar, F2-5 for an I beam
/// and F7-12 for a box.
fn tips(i: &In, x: &Section, l: f64, m: &Material) -> Option<String> {
    if x.weak >= x.i * 0.999 { return None }
    let (b, h, t, k) = (i.num("b").unwrap_or(0.), i.num("h").unwrap_or(0.), i.num("t").unwrap_or(0.), m.e / m.yields);
    let r = (x.weak / x.a).sqrt();
    let most = match i.pick("section") {
        0 => 0.08 * k * b * b / h,
        3 => {
            let twist = 2. * t * (b - t).powi(2) * (h - t).powi(2) / (b + h - 2. * t);
            let full = m.yields * (b * h * h - (b - 2. * t) * (h - 2. * t).powi(2)) / 4.;
            0.13 * m.e * r * (twist * x.a).sqrt() / full
        }
        // The rule for an I beam also for a section that nobody knows more of: a closed one holds much further.
        4 | 5 => 1.76 * r * k.sqrt(),
        _ => return None,
    };
    (l > most).then(|| format!("The section is tall and narrow, and can fail by lateral-torsional buckling before it yields. Without lateral bracing this calculation is valid up to a length of {}.", write(most, L)))
}

const SEC: Field = pick("section", "Cross section", Ask::Choice(SECTIONS));
const B: Field = num_when("b", "Width", L, "mm", "20", ("section", &[0, 3, 4]));
const H: Field = num_when("h", "Height, in the bending direction", L, "mm", "10", ("section", &[0, 3, 4]));
const D: Field = num_when("d", "Outside diameter", L, "mm", "16", ("section", &[1, 2]));
const T: Field = num_when("t", "Wall or flange thickness", L, "mm", "1.5", ("section", &[2, 3, 4]));
const W: Field = num_when("w", "Web thickness", L, "mm", "1.5", ("section", &[4]));
const SA: Field = num_when("sa", "Area A, from the manufacturer", Kind::AREA, "mm²", "", ("section", &[5]));
const SI: Field = num_when("si", "Second moment of area I, in the bending direction", Kind::INERTIA, "mm⁴", "", ("section", &[5]));
const SW: Field = num_when("sw", "Second moment of area I, about the other axis", Kind::INERTIA, "mm⁴", "", ("section", &[5]));
const SC: Field = num_when("sc", "Distance from the neutral axis to the outer fiber", L, "mm", "", ("section", &[5]));

fn beam(i: &In) -> Result<Vec<Out>, String> {
    let (l, f, want) = (i.size("l")?, i.num("f")?.abs(), i.size("want")?);
    (i.mark("L", l, L, "length"), i.mark("F", f, Kind::FORCE, "load, all of it"));
    let x = section(i)?;
    let (a, j, c) = (x.a, x.i, x.c);
    let m = i.material("material")?;
    let (e, how) = (m.e, i.pick("how"));
    // Load, its largest moment, how far it bends, and how far the shear that is left out would bend it, in F·L / (G·A).
    let (moment, bend, mh, bh, w1, sheared) = match how {
        0 => (f * l, f * l.powi(3) / (3. * e * j), "M = F·L", "δ = F·L³ / (3·E·I)", 3.516, 1.),
        1 => (f * l / 2., f * l.powi(3) / (8. * e * j), "M = F·L / 2", "δ = F·L³ / (8·E·I)", 3.516, 0.5),
        2 => (f * l / 4., f * l.powi(3) / (48. * e * j), "M = F·L / 4", "δ = F·L³ / (48·E·I)", PI * PI, 0.25),
        3 => (f * l / 8., 5. * f * l.powi(3) / (384. * e * j), "M = F·L / 8", "δ = 5·F·L³ / (384·E·I)", PI * PI, 0.125),
        _ => (f * l / 8., f * l.powi(3) / (192. * e * j), "M = F·L / 8", "δ = F·L³ / (192·E·I)", 22.373, 0.25),
    };
    let stress = moment * c / j;
    material_marks(i, &m);
    (i.mark("I", j, Kind::INERTIA, "second moment"), i.mark("M", moment, Kind::MOMENT, "largest moment"), i.mark("σ", stress, Kind::PRESSURE, "largest stress"), i.mark("ρ", m.density, Kind::DENSITY, "density"), i.mark("λ", f64::sqrt(w1), Kind::NUMBER, "mode constant for the supports"));
    let high = 2. * c;
    if l < 5. * high {
        i.stop(&[], format!("The length is only {} times the height. Beam theory needs at least 5 times.", number(l / high)));
    }
    if let Some(why) = folds(i, &m, true).or_else(|| tips(i, &x, l, &m)) {
        i.stop(&[], why);
    }
    if stress > m.yields {
        i.notes.borrow_mut().elastic.push("stress");
        i.stop(&["bend", "stress"], format!("The stress is above yield: {} against {}. The real deflection is larger than calculated, and some of it is permanent.", write(stress, Kind::PRESSURE), write(m.yields, Kind::PRESSURE)));
    }
    if bend > l / 10. {
        // Past its yield point it has failed by any sum, so that answer stays.
        i.stop(if stress > m.yields { &["bend", "stress"] } else { &["yield", "bend", "stress"] }, "The deflection is more than a tenth of the length. This calculation is valid only for small deflections.".into());
    }
    // The part of the area that takes the shear: 5/6 of a flat bar, 9/10 of a round one, half of a tube, else the web. Of
    // an unknown section a third is taken.
    let v = |id: &str| i.num(id).unwrap_or(0.);
    let web = match i.pick("section") { 0 => a * 5. / 6., 1 => a * 0.9, 2 => a / 2., 3 => 2. * v("t") * v("h"), 5 => a / 3., _ => v("w") * v("h") };
    let shear = sheared * f * l / (m.e / (2. * (1. + m.nu)) * web);
    if bend > 0. {
        // Bent far, the supports push slantwise and the bar between them is longer than their distance. Worked out as a thin
        // bar that bends freely, in tools/check/check_sheet.py: up to a tenth of the length these bounds hold it.
        let (more_bend, more_stress) = match how { 2 => (14.1, 8.1), 3 => (28., 22.), 4 => (3.5, 0.), _ => (0., 0.) };
        let far = (bend / l).powi(2);
        i.doubt("bend", more_bend * far, format!("The large deflection is neglected. It adds up to {} %.", number(more_bend * far * 100.)));
        i.doubt("stress", more_stress * far, format!("The large deflection is neglected. It adds up to {} %.", number(more_stress * far * 100.)));
        i.doubt("yield", loses(more_stress * far), format!("The large deflection is neglected. The stress is up to {} % higher.", number(more_stress * far * 100.)));
        // Its own weight, as a load all along that is held in the same way.
        if i.pick("weight") == 0 {
            let own = m.density * a * l * 9.806_65;
            let (w_bend, w_moment) = match how { 0 | 1 => (own * l.powi(3) / (8. * e * j), own * l / 2.), 2 | 3 => (5. * own * l.powi(3) / (384. * e * j), own * l / 8.), _ => (own * l.powi(3) / (384. * e * j), own * l / 12.) };
            if own.is_nan() {
                i.notes.borrow_mut().said.push("The self-weight is neglected. Without a density its size cannot be determined.".into());
                // Not checked, not passed: the weight is part of the load unless the person says it is already in it.
                i.notes.borrow_mut().unknown.push((&["yield", "bend", "stress"], "The self-weight cannot be allowed for: the material has no density. Type the density, or set Self-weight to \"Do not allow for it\".".into()));
            } else {
                let why = |part: f64, what: &str| format!("The self-weight of {} is neglected. On a horizontal beam it adds {} % {what}.", write(own, Kind::FORCE), number(part * 100.));
                i.doubt("bend", w_bend / bend, why(w_bend / bend, "to the deflection"));
                i.doubt("stress", w_moment / moment, why(w_moment / moment, "to the stress"));
                i.doubt("yield", loses(w_moment / moment), why(w_moment / moment, "to the stress"));
            }
        }
        i.doubt("bend", shear / bend, format!("Shear is neglected. It adds about {} %.", number(shear / bend * 100.)));
        let most = if how == 2 || how == 3 || how == 4 { f / 2. } else { f };
        let tau = 1.5 * most / (web * if i.pick("section") == 0 { 1.2 } else { 1. });
        let part = (1. + 3. * (tau / stress).powi(2)).sqrt() - 1.;
        ["yield", "stress"].into_iter().for_each(|o| i.doubt(o, part, format!("Shear is neglected. It adds up to {} %.", number(part * 100.))));
        if let Some(part) = lags(i, l, how) {
            let why = format!("Shear lag in the wide flange is neglected. Near the web the stress can be up to {} % higher, per EN 1993-1-5.", number(part * 100.));
            i.doubt("yield", loses(part), why.clone());
            ["stress", "bend"].into_iter().for_each(|o| i.doubt(o, part, why.clone()));
        }
    }
    // With what it carries. A mass at the load goes in after Dunkerley (Union College, the notes named at `shaft`), and one
    // that is spread adds to the mass of the bar.
    let freq = w1 / (2. * PI * l * l) * (e * j / (m.density * a)).sqrt();
    let shakes = i.nothing_or_more("kg")?.map(|kg| {
        i.mark("m_c", kg, Kind::MASS, "mass that it carries");
        let place = match how { 0 => 3., 2 => 48., 4 => 192., _ => 0. };
        let (v, text) = if place > 0. {
            let gives = l.powi(3) / (place * e * j);
            (i.mark("f", freq, Kind::RATE, "natural frequency without the mass"), i.mark("δ_1", gives, Kind::NUMBER, "deflection by a force of 1 N at the mass, m/N"));
            (1. / (1. / freq.powi(2) + 4. * PI * PI * kg * gives).sqrt(), "f_m = 1 / √(1 / f² + 4·π²·m_c·δ_1), after Dunkerley")
        } else {
            (w1 / (2. * PI * l * l) * (e * j / (m.density * a + kg / l)).sqrt(), "f_m = λ² / (2·π·L²)·√(E·I / (ρ·A + m_c / L))")
        };
        // Shear and the turning of the cuts, by the first term of the series: exact on two supports, and at most 3 times that for
        // the first mode of the other two. A force at the mass bends it by shear too, and half of that part goes off.
        let g = m.e / (2. * (1. + m.nu));
        let short = 0.5 * w1 * j / (a * l * l) * (1. + e / g * a / web) * if how == 2 || how == 3 { 1. } else { 3. };
        let short = short + 0.5 * sheared * l / (g * web) * place * e * j / l.powi(3);
        i.doubt("shakes", short.min(1.), format!("Shear and rotary inertia are neglected. They lower it by up to {} %.", number(short.min(1.) * 100.)));
        out("shakes", "Natural frequency with the mass that it carries", v, Kind::RATE, text)
    });
    let worst = if how == 2 || how == 3 { "at midspan" } else { "at the fixed end" };
    if i.still() {
        i.miss_as("notch", Some("Welds, holes, notches"), format!("The max bending moment is {worst}. A weld or a hole there is weaker than the plain beam that was calculated."));
    } else {
        i.miss("notch", format!("The max bending moment is {worst}. Under cyclic load a weld, a hole or a sharp corner there can break far below yield."));
    }
    if how != 2 && how != 3 {
        i.miss("held", format!("The wall, weld or bolts {} must carry {} and {}. They were not checked.", if how == 4 { "at each fixed end" } else { "at the fixed end" }, write(moment, Kind::MOMENT), write(if how == 4 { f / 2. } else { f }, Kind::FORCE)));
    }
    if matches!(i.pick("section"), 2..=5) {
        i.miss("web", "A local load or support can dent or buckle a thin wall before the beam yields.");
    }
    let mut v = vec![
        margin("yield", "Safety factor, yield", m.yields / stress, want, "n = S / σ, S is the yield strength"),
        out("stress", "Max bending stress", stress, Kind::PRESSURE, "σ = M·c / I"),
        out("bend", "Deflection", bend, L, bh),
        out("moment", "Max bending moment", moment, Kind::MOMENT, mh),
        out("freq", "Natural frequency, first mode", freq, Kind::RATE, "f = λ² / (2·π·L²)·√(E·I / (ρ·A)), without the load"),
        out("mass", "Mass", m.density * a * l, Kind::MASS, "m = ρ·A·L"),
        out("inertia", "Second moment of area, I", j, Kind::INERTIA, x.how[1]),
        out("area", "Cross-sectional area", a, Kind::AREA, x.how[0]),
    ];
    v.extend(shakes);
    Ok(v)
}

/// How much higher the stress of a wide flange is at its web, as a part of the mean one: 1/β − 1 of EN 1993-1-5, table 3.1.
/// β1 is for a load all along, and β2 for a moment with a peak.
fn lags(i: &In, l: f64, how: usize) -> Option<f64> {
    let v = |id: &str| i.num(id).unwrap_or(0.);
    let wide = match i.pick("section") { 3 => v("b") / 2. - v("t"), 4 => (v("b") - v("w")) / 2., _ => return None };
    // Between two places without a moment.
    let k = wide / match how { 0 | 1 => 2. * l, 2 | 3 => l, _ => l / 2. };
    let more = match (k, how) {
        (k, _) if k <= 0.02 => return None,
        (k, 3) if k <= 0.7 => 6.4 * k * k,
        (k, 3) => 5.9 * k - 1.,
        (k, _) if k <= 0.7 => 6. * (k - 1. / (2500. * k)) + 1.6 * k * k,
        _ => 8.6 * k - 1.,
    };
    Some(more)
}

fn material_marks(i: &In, m: &Material) {
    (i.mark("E", m.e, Kind::PRESSURE, "elastic modulus"), i.mark("S", m.yields, Kind::PRESSURE, "yield strength"));
}

fn arm(i: &In) -> Result<Vec<Out>, String> {
    let (l, tip, turns, away) = (i.size("l")?, i.num("tip")?, i.size("turns")?, i.size("away")?);
    if tip < 0. { return Err("The mass at the tip cannot be less than 0.".into()) }
    let Section { a, i: j, weak, c, .. } = section(i)?;
    let m = i.material("material")?;
    let own = m.density * a * l;
    let k = 3. * m.e * j / l.powi(3);
    let f = (k / (tip + 0.2357 * own)).sqrt() / (2. * PI);
    let ratio = f / turns;
    let far = (ratio - 1.).abs();
    // A motor that is out of balance shakes the arm sideways as well, over the other axis of its section.
    let side = f * (weak / j).sqrt();
    if far >= away && (side / turns - 1.).abs() < away {
        i.notes.borrow_mut().unknown.push((&["ratio"], format!("Over the other axis of its section the arm has a natural frequency of {}, which is {} times the motor speed. It can resonate sideways.", write(side, Kind::RATE), number(side / turns))));
    }
    // Its second mode is not under that of an arm whose tip cannot move, 15.418 / L² · √(E·I / (ρ·A)), over the weaker axis. A motor that
    // turns as fast can meet that one, or one above it.
    let second = 15.418 / (2. * PI * l * l) * (m.e * j.min(weak) / (m.density * a)).sqrt();
    if far >= away && turns * (1. + away) > second {
        i.notes.borrow_mut().unknown.push((&["ratio"], format!("The motor turns as fast as the second mode of the arm, which can be as low as {}. Only the first mode was calculated.", write(second, Kind::RATE))));
    }
    if l < 10. * c {
        i.notes.borrow_mut().unknown.push((&["ratio"], format!("The length is only {} times the height. Shear is neglected, so the real natural frequency is lower. This calculation needs at least 5 times.", number(l / (2. * c)))));
    }
    i.miss("joint", "A flexible joint lowers the natural frequency, and can bring it down to the motor speed.");
    i.miss("blades", format!("Blades and gear teeth excite at their number times the motor speed. Two blades excite at {}.", write(2. * turns, Kind::RATE)));
    Ok(vec![
        Out { grade: if far < away { Grade::Over } else { Grade::Good }, ..out("ratio", "Natural frequency / motor speed", ratio, Kind::NUMBER, "f / n. Near 1 the arm resonates") },
        out("freq", "Natural frequency, first mode", f, Kind::RATE, "f = √(k / (m + 0.236·m_arm)) / 2π"),
        out("speed", "Motor speed", turns, Kind::RATE, "as entered"),
        out("stiff", "Stiffness at the tip", k, Kind::LINE_LOAD, "k = 3·E·I / L³"),
        out("mass", "Mass of the arm", own, Kind::MASS, "m = ρ·A·L"),
    ])
}

/// The proof strength of the class or the grade that was picked, or the one that was typed. NaN when that box is empty, with the words for it.
fn proof_of(i: &In, d: f64) -> Result<(f64, Option<String>), String> {
    let Some(s) = threads::strength(i, d)? else { return i.size_or("own_proof") };
    i.notes.borrow_mut().said.extend(s.told());
    Ok((s.proof, None))
}

/// A result waits only for the boxes that it needs. The friction between the parts and the shear load are for slip and what comes after it, the proof strength is for
/// what is held against it, and C is for a tensile load or heat. The torque, K and the scatter make the preload, and all needs that.
fn bolt(i: &In) -> Result<Vec<Out>, String> {
    let thread = listed(i.pick("thread"));
    let (d, area, ah) = match &thread {
        Some(t) => {
            i.mark("p", t.p, L, "thread pitch");
            (t.d, t.area(), t.how())
        }
        None => (i.size("own_d")?, i.size("own_a")?, "A, as entered"),
    };
    let (proof, no_proof) = proof_of(i, d)?;
    let placed = bolts::placed(i, d)?;
    let many = if placed.is_some() { 1 } else { i.pick("cases").min(3) + 1 };
    let no_push = if placed.is_some() { None } else { i.blank(&["push", "push2", "push3", "push4"][..many]) };
    let shears = |id: &str| if i.blank(&[id]).is_some() { Ok(0.) } else { i.num(id).map(f64::abs) };
    let (n, pull, push) = match &placed {
        Some(b) => (b.len() as f64, 0., 0.),
        None => (i.size("n")?, i.num("pull")?.abs(), shears("push")?),
    };
    let k = i.size("k")?;
    let no_mu = i.blank(&["mu"]);
    let mu = if no_mu.is_some() { f64::NAN } else { i.num("mu")? };
    let (pre, torque) = bolts::tightened(i, d, area, proof, k)?;
    let clamp = bolts::clamp(i, d, area)?;
    // Where nothing pulls and nothing gets warm, C has no load to divide.
    let idle = i.pick("heat") == 0 && match &placed {
        Some(b) => b.iter().all(|b| b.pull == 0.),
        None => pull == 0. && ["pull2", "pull3", "pull4"][..many - 1].iter().all(|p| i.num(p).is_ok_and(|v| v == 0.)),
    };
    let no_share = clamp.is_none() && idle && i.blank(&["share"]).is_some();
    let share = match &clamp { Some(c) => c.share, None if no_share => 0., None => i.num("share")? };
    let (scatter, want) = (i.num("scatter")?, i.size("want")?);
    if n.fract() != 0. { return Err("The number of bolts must be a whole number.".into()) }
    if !(0. ..1.).contains(&share) { return Err("The joint constant C must be at least 0 and less than 1.".into()) }
    if mu < 0. { return Err("The coefficient of friction must be 0 or more.".into()) }
    if mu > 1. { return Err("The coefficient of friction is above 1. Enter it as a part of the force: 0.15, or 15 %.".into()) }
    if !(0. ..1.).contains(&scatter) { return Err("The preload scatter must be at least 0 and less than 1. 0.3 means 30 %.".into()) }
    let (high0, low0) = (pre * (1. + scatter), pre * (1. - scatter));
    let (more, less) = warmed(i, d, share)?;
    let (high, low) = (high0 + more, (low0 - less).max(0.));
    // Each bolt of a bracket stands here like a case of its own: the worst one counts.
    let mut loads: Vec<(f64, f64)> = match &placed {
        Some(b) => b.iter().map(|b| (b.pull.max(0.), b.push)).collect(),
        None => vec![(pull / n, push / n)],
    };
    // The pulls with their signs, for the fatigue alone: from 6 kN in one case to -6 kN in the next is a range of 12 kN and not of none.
    let mut signed = if placed.is_none() { vec![i.num("pull")? / n] } else { vec![] };
    for (p, q) in [("pull2", "push2"), ("pull3", "push3"), ("pull4", "push4")].into_iter().take(many - 1) {
        let p = i.num(p)? / n;
        loads.push((p.abs(), shears(q)? / n));
        signed.push(p);
    }
    // One case without its shear load leaves slip open, so the others are not shown as all there is.
    if no_push.is_some() {
        loads.iter_mut().for_each(|l| l.1 = 0.);
    }
    // One case at the temperature of assembly reads as it always did.
    let plain = many == 1 && placed.is_none() && i.pick("heat") == 0;
    let largest = |of: fn(&(f64, f64)) -> f64| loads.iter().map(of).fold(0., f64::max);
    let (each, slide) = (largest(|l| l.0), largest(|l| l.1));
    // Why it is not known whether the joint slips. Without a shear load nothing slips, and the friction is not asked for.
    let unsure = no_push.clone().or_else(|| no_mu.filter(|_| slide > 0.));
    if let Some(why) = &unsure {
        i.waits(if no_push.is_some() { &["slip", "cut", "both", "bear"] } else { &["slip"] }, "slip", "Joint slip", why);
    }
    if let Some(why) = &no_proof {
        i.waits(&["proof", "use"], "proof", "Bolt proof load", why);
    }
    // What the edge of a plate that bends adds to the pull of each bolt. Slip has none of it: what the edge presses on, it also holds.
    let lever = bolts::lever(i, d, each, placed.as_deref(), want)?;
    let q = lever.times;
    let pried = q > 1.;
    // Once the joint is open, the bolt has all of its pull to itself.
    let tension = |each: f64| (q * each).max(high + share * q * each);
    let shut = high + share * q * each;
    let most = tension(each);
    let mh = match (q * each > shut, plain, pried) {
        (true, _, false) => "F_max = P, the joint has separated and the bolt carries the full tensile load",
        (true, _, true) => "F_max = q·P, the joint has separated and the bolt carries the full tensile load with prying",
        (_, true, false) => "F_max = F_pre·(1 + s) + C·P",
        (_, true, true) => "F_max = F_pre·(1 + s) + C·q·P",
        (.., false) => "F_max = F_h + C·P",
        (.., true) => "F_max = F_h + C·q·P",
    };
    let marks = [("d", d, L, "nominal diameter"), ("A", area, Kind::AREA, "tensile stress area"), ("S_p", proof, Kind::PRESSURE, "proof strength of the bolt"), ("N", n, Kind::NUMBER, "number of bolts"), ("F", each * n, Kind::FORCE, "total tensile load, the largest of the cases"), ("V", slide * n, Kind::FORCE, "total shear load, the largest of the cases"), ("P", each, Kind::FORCE, "tensile load per bolt"), ("Q", slide, Kind::FORCE, "shear load per bolt"), ("T", torque, Kind::MOMENT, "torque"), ("K", k, Kind::NUMBER, "nut factor"), ("µ", mu, Kind::NUMBER, "coefficient of friction"), ("C", share, Kind::NUMBER, "joint constant"), ("s", scatter, Kind::NUMBER, "preload scatter"), ("F_pre", pre, Kind::FORCE, "preload"), ("F_max", most, Kind::FORCE, "max bolt tension")];
    // The bolts of a bracket have no total that the worst one could be taken from.
    marks.into_iter().filter(|m| (placed.is_none() || !matches!(m.0, "F" | "V")) && !m.1.is_nan() && !(no_share && m.0 == "C") && !(no_push.is_some() && matches!(m.0, "V" | "Q"))).for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    // Also when it opens only after the preload has settled.
    let opens = each > 0. && (1. - share) * q * each > low - SETTLES * pre;
    match &placed {
        Some(b) => bolts::beside(i, b, &tension, opens),
        None if n > 1. => i.notes.borrow_mut().said.push(format!("Each of the {} bolts was given the same part of the load. That holds only when the load goes through the middle of the bolts and does not turn the bracket. Else one bolt has more: set \"How the load goes to the bolts\" to their places, and enter the force, its point and the moment.", number(n))),
        None => {}
    }
    if !plain {
        [("F_h", high, "largest preload, with scatter and heat"), ("F_l", low, "smallest preload, with scatter and heat")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::FORCE, m));
    }
    // Tightening turns the bolt, and part of that stays in it. The friction follows from K, with 0.625·d to the middle of the
    // head's seat (NASA, ntrs.nasa.gov/citations/19960012183, equation 2), and the pitch from the stress area.
    let core = (4. * area / PI).sqrt();
    let p = ((d - core) / thread.map_or(0.9382, |t| t.off())).max(0.);
    let middle = d - 0.6495 * p;
    let rub = ((k * d / (1. + scatter) - p / (2. * PI)) / (0.577 * middle + 0.625 * d)).max(0.);
    let tau = 16. * high0 * (p / (2. * PI) + 0.577 * rub * middle) / (PI * core.powi(3));
    let part = 1. - 1. / (1. + 3. * (tau * area / most).powi(2)).sqrt();
    i.doubt("proof", part, format!("This is for tension only. Torsion left in the bolt by tightening can reduce it by up to {} %.", number(part * 100.)));
    // NASA names 2 to 10 % of the tension for metal that settles after tightening (the same paper, page 6). It is taken off the
    // nominal preload, after the scatter: 1 − s − 0.1 of it is left. Off the smallest preload it would be less strict.
    const SETTLES: f64 = 0.1;
    let settles = |part: f64| format!("Embedding after tightening is neglected. It can take up to 10 % of the nominal preload, which lowers this by {} %.", number(part * 100.));
    if low > 0. {
        let part = (SETTLES * (pre / low)).min(1.);
        i.doubt("open", part, settles(part));
    } else {
        i.notes.borrow_mut().said.push("The change of temperature takes all of the smallest preload. The joint is loose.".into());
    }
    // The factor against slip of each case, as it is and with the metal settled. The lowest of each counts, also when they
    // are not of the same case.
    let left = |each: f64| low - (1. - share) * each;
    let slips = |l: &(f64, f64), gone: f64| (left(l.0) - gone).max(0.) * mu / l.1;
    let lowest = |gone: f64| loads.iter().filter(|l| l.1 > 0. && unsure.is_none()).map(|l| (slips(l, gone), *l)).min_by(|a, b| a.0.total_cmp(&b.0));
    let (slip, settled) = (lowest(0.), lowest(SETTLES * pre));
    if let (Some((n, _)), Some((w, _))) = (slip, settled) {
        if n > 0. {
            let part = (1. - w / n).clamp(0., 1.);
            i.doubt("slip", part, settles(part));
        }
    }
    // Also without the proof strength: what it says of a load that reverses is for the other factors.
    let tired = if i.pick("fat_by") > 0 {
        bolts::tired(i, &bolts::Joint { d, area, share, lever: q, mu, unsure: unsure.as_deref(), proof, high, low, heat: more + less, left: low - SETTLES * pre, thread, loads: &loads, signed: &signed, placed: placed.as_deref() }, want)?
    } else {
        vec![]
    };
    if i.pick("fat_by") == 0 && !i.still() && (each > 0. || slide > 0. || no_push.is_some()) {
        let (part, all) = (share * q * each / 2. / area, q * each / 2. / area);
        let bolt = if each > 0. { format!("Under a cyclic tensile load the stress in each bolt alternates by ±{}. Fatigue can break a thread at a stress far below its proof strength.", write(if q * each > shut { all } else { part }, Kind::PRESSURE)) } else { "Under a cyclic shear load the joint can loosen the bolts and then break them.".into() };
        i.miss("cycles", format!("{bolt} The plate, the wall of the bracket and its weld can break by fatigue too, so a document has to cover them as well."));
    }
    let slipped = bolts::slipped(i, &bolts::Slip { d, area, pitch: p, proof, twist: tau, loads: &loads, placed: placed.as_deref(), many: n, unsure: unsure.as_deref(), factor: settled.map_or(f64::INFINITY, |s| s.0), opens }, &tension, want)?;
    let threads = if let Some(why) = no_proof.as_ref().filter(|_| i.pick("nut_by") > 0) {
        i.waits(&["thread"], "thread", "Thread stripping", why);
        vec![]
    } else {
        bolts::strip(i, d, proof, most, want)?
    };
    let seat = bolts::seat(i, d, most, want)?;
    // A bolt that is pressed as entered is pulled when the load reverses, so a bracket that is only pressed has a plate that tires too.
    let pressed = placed.as_deref().is_some_and(|all| all.iter().any(|b| b.pull < 0.));
    lever.missing(i, most, n > 1. && placed.is_none(), !i.still() && (each > 0. || slide > 0. || no_push.is_some() || pressed));
    let mut v = vec![
        margin("proof", "Safety factor, bolt proof load (tension only)", proof * area / most, want, "n = S_p·A / F_max, tension only"),
        out("preload", "Preload per bolt", pre, Kind::FORCE, if i.pick("tight") == 0 { "F_pre = T / (K·d)" } else { "F_pre = z·S_y·A" }),
        out("most", "Max bolt tension", most, Kind::FORCE, mh),
        out("use", "Nominal preload / proof load", pre / (proof * area), Kind::NUMBER, "F_pre / (S_p·A)"),
        out("use_high", "Max preload / proof load", high / (proof * area), Kind::NUMBER, if plain { "F_pre·(1 + s) / (S_p·A)" } else { "F_h / (S_p·A)" }),
    ];
    if each > 0. {
        v.insert(1, margin("open", "Safety factor, joint separation", low / ((1. - share) * q * each), want, match (plain, pried) {
            (true, false) => "n = F_pre·(1 − s) / ((1 − C)·P)",
            (true, true) => "n = F_pre·(1 − s) / ((1 − C)·q·P)",
            (false, false) => "n = F_l / ((1 − C)·P)",
            (false, true) => "n = F_l / ((1 − C)·q·P)",
        }));
        v.push(if placed.is_some() { out("pull", "Largest tensile load of a bolt", each, Kind::FORCE, "P, from the table of the bolts") } else { out("pull", "Tensile load per bolt", each, Kind::FORCE, "P = F / N") });
    }
    if let Some((n, (p, q))) = slip {
        if placed.is_some() {
            [("P_s", p, "tensile load of the bolt that slips first"), ("Q_s", q, "shear load of that bolt")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::FORCE, m));
        }
        if many > 1 {
            [("P_s", p, "tensile load per bolt in the case that slips first"), ("Q_s", q, "shear load per bolt in that case")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::FORCE, m));
        }
        v.insert(1, margin("slip", "Safety factor, joint slip", n, want, match (left(p) > 0., plain, many == 1 && placed.is_none()) {
            (false, ..) => "n = 0, the joint has separated, so there is no friction",
            (_, true, _) => "n = µ·(F_pre·(1 − s) − (1 − C)·P) / Q",
            (.., true) => "n = µ·(F_l − (1 − C)·P) / Q",
            _ => "n = µ·(F_l − (1 − C)·P_s) / Q_s",
        }));
    }
    if slide > 0. {
        v.push(if placed.is_some() { out("push", "Largest shear load of a bolt", slide, Kind::FORCE, "Q, from the table of the bolts") } else { out("push", "Shear load per bolt", slide, Kind::FORCE, "Q = V / N") });
        v.push(out("shear", "Shear stress per bolt if the joint slips", slide / area, Kind::PRESSURE, "τ = Q / A"));
    }
    if !plain {
        v.push(out("low", "Smallest preload", low, Kind::FORCE, if low > 0. && i.pick("heat") == 1 { "F_l = F_pre·(1 − s) − F_c" } else if low > 0. { "F_l = F_pre·(1 − s)" } else { "F_l = 0, heat takes all of it" }));
        v.push(out("high", "Largest preload", high, Kind::FORCE, if i.pick("heat") == 1 { "F_h = F_pre·(1 + s) + F_g" } else { "F_h = F_pre·(1 + s)" }));
    }
    if i.pick("heat") == 1 {
        v.push(out("gains", "Preload that heat adds", more, Kind::FORCE, "F_g = E_b·A_d·(1 − C)·Δα·T_g"));
        v.push(out("loses", "Preload that heat takes", less, Kind::FORCE, "F_c = E_b·A_d·(1 − C)·Δα·T_c"));
    }
    if many > 1 {
        for (l, w) in loads.iter().zip(CASES) {
            i.mark(w.p, l.0, Kind::FORCE, "tensile load per bolt in the case of that number");
            if no_push.is_none() {
                i.mark(w.q, l.1, Kind::FORCE, "shear load per bolt in the case of that number");
            }
            v.push(out(w.most.0, w.most.1, tension(l.0), Kind::FORCE, match (q * l.0 > high + share * q * l.0, pried) { (true, false) => w.apart, (true, true) => w.pried[1], (false, false) => w.most.2, (false, true) => w.pried[0] }));
            if l.0 > 0. {
                v.push(margin(w.open.0, w.open.1, low / ((1. - share) * q * l.0), want, if pried { w.pried[2] } else { w.open.2 }));
            }
            if l.1 > 0. && unsure.is_none() {
                v.push(margin(w.slip.0, w.slip.1, slips(l, 0.), want, if left(l.0) > 0. { w.slip.2 } else { "0, the joint has separated" }));
            }
        }
        i.notes.borrow_mut().said.push(format!("{many} load cases. Each safety factor above is the lowest of them, and each case stands below with its own."));
    }
    if i.pick("tight") > 0 {
        v.insert(1, out("tighten", "Tightening torque for this preload", torque, Kind::MOMENT, "T = K·d·F_pre"));
    }
    v.extend(tired);
    v.extend(slipped);
    v.extend(lever.outs());
    v.extend(seat);
    v.extend(threads);
    v.extend(clamp.iter().flat_map(bolts::Clamp::outs));
    v.push(out("area", "Tensile stress area", area, Kind::AREA, ah));
    v.push(out("torque", "Torque for 75 % of proof load", 0.75 * proof * area * k * d, Kind::MOMENT, "T = 0.75·S_p·A·K·d"));
    if no_proof.is_some() {
        v.retain(|o| !matches!(o.id, "proof" | "use" | "use_high" | "torque"));
    }
    // With the head and the thread worked out a sheet can pass as a whole. Then a factor that nobody set a limit for has to be named.
    if i.pick("head_by") == 1 && i.pick("nut_by") == 1 {
        let mut notes = i.notes.borrow_mut();
        for (id, name) in [("proof", "Bolt proof load"), ("open", "Joint separation"), ("slip", "Joint slip")] {
            let Some(o) = v.iter().find(|o| o.id == id) else { continue };
            // A factor below 1 is named already, or what follows from it was worked out.
            if notes.worst(o).map_or(o.value, |w| w.0) < 1. { continue }
            let why = format!("It was worked out: a safety factor of {}. No limit was set for it.", number(o.value));
            notes.missed.push(Missed { id, name, why, worked: true });
        }
    }
    Ok(v)
}

/// The words of one load case of a bolted joint: id, name and formula.
struct Case {
    p: &'static str,
    q: &'static str,
    most: (&'static str, &'static str, &'static str),
    apart: &'static str,
    /// The formulas of `most`, `apart` and `open` with the prying force in them.
    pried: [&'static str; 3],
    open: (&'static str, &'static str, &'static str),
    slip: (&'static str, &'static str, &'static str),
}

macro_rules! case {
    ($n:literal) => {
        Case {
            p: concat!("P_", $n),
            q: concat!("Q_", $n),
            most: (concat!("most_", $n), concat!("Case ", $n, ": max bolt tension"), concat!("F_h + C·P_", $n)),
            apart: concat!("P_", $n, ", the joint has separated"),
            pried: [concat!("F_h + C·q·P_", $n), concat!("q·P_", $n, ", the joint has separated"), concat!("F_l / ((1 − C)·q·P_", $n, ")")],
            open: (concat!("open_", $n), concat!("Case ", $n, ": safety factor, joint separation"), concat!("F_l / ((1 − C)·P_", $n, ")")),
            slip: (concat!("slip_", $n), concat!("Case ", $n, ": safety factor, joint slip"), concat!("µ·(F_l − (1 − C)·P_", $n, ") / Q_", $n)),
        }
    };
}
const CASES: [Case; 4] = [case!("1"), case!("2"), case!("3"), case!("4")];

/// What a change of temperature adds to the preload of a bolt at most, and what it takes at most. Bolt and parts are two
/// springs that are held to one length: Sandia SAND2008-0371, section 7, equations 29 to 33, read at
/// osti.gov/servlets/purl/929124. For parts of one expansion they come to F = (α_m − α_b)·ΔT·L·k_b·k_m / (k_b + k_m), and
/// k_m / (k_b + k_m) is 1 − C. A bolt is never stiffer than a rod of its nominal diameter, so k_b·L is taken as E_b·A_d. What
/// is added goes to the largest preload, and what is taken goes off the smallest, as that report does after NASA.
fn warmed(i: &In, d: f64, share: f64) -> Result<(f64, f64), String> {
    if i.pick("heat") == 0 { return Ok((0., 0.)) }
    let change = |id: &str| i.nothing_or_more(id)?.ok_or_else(|| format!("{}: enter it, or 0.", i.raw(id).map_or("Temperature", |f| f.name)));
    let (hot, cold, e, ab, am) = (change("hot")?, change("cold")?, i.size("eb")?, expands(i, "ab")?, expands(i, "am")?);
    if e > 1.5e12 { return Err("The elastic modulus of the bolt is higher than that of any solid. Check the unit.".into()) }
    let (rod, per) = (PI * d * d / 4., am - ab);
    let (tg, tc) = if per >= 0. { (hot, cold) } else { (cold, hot) };
    let force = |t: f64| e * rod * (1. - share) * per.abs() * t;
    let marks = [("E_b", e, Kind::PRESSURE, "elastic modulus of the bolt"), ("A_d", rod, Kind::AREA, "area of the nominal diameter"), ("Δα", per.abs(), Kind::NUMBER, "difference of the two coefficients of expansion, 1/K"), ("T_g", tg, Kind::NUMBER, "change of temperature that adds preload, K"), ("T_c", tc, Kind::NUMBER, "change of temperature that takes preload, K"), ("F_g", force(tg), Kind::FORCE, "preload that heat adds"), ("F_c", force(tc), Kind::FORCE, "preload that heat takes")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.notes.borrow_mut().said.push("The bolt and the parts have the same temperature, and the clamped length is all of one expansion. The strength of the bolt is the one at room temperature.".into());
    Ok((force(tg), force(tc)))
}

/// A coefficient of expansion that a person typed. "12e-6" with the unit µm/m/K beside it is a millionth of what was meant.
fn expands(i: &In, id: &str) -> Result<f64, String> {
    let v = i.num(id)?;
    if v != 0. && !(1e-8..=5e-4).contains(&v.abs()) {
        return Err(format!("{}: {} µm/m/K does not fit a solid. Steel has about 12. Check the unit.", i.raw(id).map_or("Expansion", |f| f.name), number(v * 1e6)));
    }
    Ok(v)
}

/// The gap between two parts that get warm: a part that the gap is measured in, such as a housing, and one that fills it, such
/// as a shaft with its bearings. Each grows by α·L·ΔT (Sandia SAND2008-0371, equation 29, osti.gov/servlets/purl/929124), the
/// first opens the gap and the second closes it.
fn gap(i: &In) -> Result<Vec<Out>, String> {
    let (gs, gl) = (i.num("gs")?, i.num("gl")?);
    if gl < gs { return Err("The largest gap at assembly is smaller than the smallest one.".into()) }
    let (lo, li, ao, ai) = (i.size("lo")?, i.size("li")?, expands(i, "ao")?, expands(i, "ai")?);
    let warm = |id: &str| celsius(i, id).and_then(|t| if t >= -273.15 { Ok(t) } else { Err("A temperature cannot be under -273.15 °C.".to_string()) });
    let t0 = warm("t0")?;
    let mut states = vec![(warm("to1")?, warm("ti1")?)];
    match ["to2", "ti2"].map(|id| (i.given)(id).trim().is_empty()) {
        [true, true] => {}
        [false, false] => states.push((warm("to2")?, warm("ti2")?)),
        _ => return Err("State 2 needs the temperature of both parts, or of neither.".into()),
    }
    let moves = |to: f64, ti: f64| ao * lo * (to - t0) - ai * li * (ti - t0);
    let u: Vec<f64> = states.iter().map(|s| moves(s.0, s.1)).collect();
    let marks = [("g_s", gs, L, "smallest gap at assembly"), ("g_l", gl, L, "largest gap at assembly"), ("L_o", lo, L, "length of the outer part"), ("L_i", li, L, "length of the inner part"), ("α_o", ao, Kind::NUMBER, "expansion of the outer part, 1/K"), ("α_i", ai, Kind::NUMBER, "expansion of the inner part, 1/K"), ("T_0", t0, Kind::NUMBER, "temperature at assembly, °C")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    for (n, s) in states.iter().enumerate() {
        let (o, p, q) = [("T_o1", "T_i1", "u_1"), ("T_o2", "T_i2", "u_2")][n];
        (i.mark(o, s.0, Kind::NUMBER, "temperature of the outer part in the state of that number, °C"), i.mark(p, s.1, Kind::NUMBER, "temperature of the inner part in that state, °C"), i.mark(q, u[n], L, "change of the gap in that state"));
    }
    // A gap that comes to nothing by the last digits of a computer is nothing.
    let clean = |v: f64| if v.abs() < 1e-12 { 0. } else { v };
    let by = |a: f64, b: f64| a.total_cmp(&b);
    let (at_s, us) = std::iter::once(0.).chain(u.iter().copied()).enumerate().min_by(|a, b| by(a.1, b.1)).unwrap_or((0, 0.));
    let (at_l, ul) = std::iter::once(0.).chain(u.iter().copied()).enumerate().max_by(|a, b| by(a.1, b.1)).unwrap_or((0, 0.));
    let (least, most) = (clean(gs + us), clean(gl + ul));
    // Half a percent of all that was added up, and not of the gap, which can be next to nothing.
    let sizes = states.iter().map(|s| (ao * lo * (s.0 - t0)).abs() + (ai * li * (s.1 - t0)).abs()).fold(0., f64::max);
    i.notes.borrow_mut().near = 5e-3 * (sizes + gs.abs().max(gl.abs()));
    if least < 0. {
        i.notes.borrow_mut().said.push(format!("The gap closes: the parts would overlap by {}. Then they press on each other, and that force and stress were not calculated.", write(-least, L)));
    }
    // One part can be warm while the other one still is not.
    let (os, is): (Vec<f64>, Vec<f64>) = std::iter::once((t0, t0)).chain(states.iter().copied()).unzip();
    let worst = os.iter().flat_map(|o| is.iter().map(move |t| moves(*o, *t))).fold(0., f64::min);
    i.miss("warm", format!("The two parts do not get warm at the same speed. With one part at its temperature of one state and the other still at that of another, the gap can go down to {}.", write(clean(gs + worst), L)));
    i.miss("even", "Each part has one temperature all along and one material. A part that is warm at one end, a screw or a seal in the chain, and a part that is held back grow by another amount.");
    i.miss("least", format!("The smallest gap is {}. No limit was set for it.", write(least, L)));
    i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "least").for_each(|m| m.worked = true);
    let mut v = vec![
        out("least", "Smallest gap, hot or cold", least, L, ["g_s, at assembly", "g_s + u_1, in state 1", "g_s + u_2, in state 2"][at_s]),
        out("most", "Largest gap, hot or cold", most, L, ["g_l, at assembly", "g_l + u_1, in state 1", "g_l + u_2, in state 2"][at_l]),
        out("u1", "Change of the gap in state 1", u[0], L, "u_1 = α_o·L_o·(T_o1 − T_0) − α_i·L_i·(T_i1 − T_0)"),
    ];
    if let Some(u) = u.get(1) {
        v.push(out("u2", "Change of the gap in state 2", *u, L, "u_2 = α_o·L_o·(T_o2 − T_0) − α_i·L_i·(T_i2 − T_0)"));
    }
    Ok(v)
}

fn screw(i: &In) -> Result<Vec<Out>, String> {
    let (d, l, pull, part, want) = (i.size("d")?, i.size("l")?, i.size("pull")?, i.size("part")?, i.size("want")?);
    if part > 1. { return Err("The share of the thread that carries cannot be more than 1.".into()) }
    let m = i.same_every_way("material")?;
    let shear = m.yields * 0.577;
    let holds = PI * d * l * part * shear;
    i.miss("walls", "Printed layers are much weaker in tension, and a thin wall around the hole can split before the thread strips.");
    i.miss("creep", "Plastic creeps under a sustained load, and can fail after weeks at a fraction of this load.");
    Ok(vec![
        margin("tear", "Safety factor, thread stripping", holds / pull, want, "F_max / F"),
        out("holds", "Stripping load, estimated", holds, Kind::FORCE, "F_max = π·d·L·x·τ, x is the share of the thread that carries"),
        out("shear", "Shear strength used", shear, Kind::PRESSURE, "τ = 0.577·yield"),
        out("depth", "Required depth", pull * want / (PI * d * part * shear), L, "L = F·n / (π·d·x·τ)"),
    ])
}

fn past_yield(i: &In, outs: &'static [&'static str], stress: f64, m: &Material) {
    if stress > m.yields {
        i.notes.borrow_mut().elastic.extend(["all", "shear", "bending", "hoop", "along", "stress"].into_iter().filter(|s| outs.contains(s)));
        i.stop(outs, format!("The stress is above yield: {} against {}. This calculation is valid only below yield.", write(stress, Kind::PRESSURE), write(m.yields, Kind::PRESSURE)));
    }
}

fn shaft(i: &In) -> Result<Vec<Out>, String> {
    let (d, inner, torque, bend, (l, no_l), want) = (i.size("d")?, i.num("inner")?, i.num("torque")?.abs(), i.num("bend")?.abs(), i.size_or("l")?, i.size("want")?);
    if inner < 0. || inner >= d { return Err("The bore must be smaller than the diameter.".into()) }
    // Often another length than between the bearings: to a pulley outside of them, for one.
    let over = if (i.given)("over").trim().is_empty() { None } else { Some(i.size("over")?) };
    let m = i.same_every_way("material")?;
    let j = PI * (d.powi(4) - inner.powi(4)) / 32.;
    let g = m.e / (2. * (1. + m.nu));
    let (tau, sig) = (torque * d / 2. / j, bend * d / j);
    let all = (sig * sig + 3. * tau * tau).sqrt();
    // The speed and the bearing span are for the critical speed and the slope at the bearings. The stresses do without them.
    let (turns, no_turns) = i.size_or("turns")?;
    let area = PI * (d * d - inner * inner) / 4.;
    let critical = PI / 2. / l.powi(2) * (m.e * j / 2. / (m.density * area)).sqrt();
    material_marks(i, &m);
    let marks = [("d", d, L, "diameter"), ("d_i", inner, L, "bore diameter"), ("T", torque, Kind::MOMENT, "torque"), ("M", bend, Kind::MOMENT, "bending moment"), ("L", l, L, "bearing span"), ("n", turns, Kind::RATE, "speed"), ("A", area, Kind::AREA, "cross-sectional area"), ("J", j, Kind::INERTIA, "polar second moment of area"), ("G", g, Kind::PRESSURE, "shear modulus"), ("ν", m.nu, Kind::NUMBER, "Poisson's ratio"), ("ρ", m.density, Kind::DENSITY, "density"), ("τ", tau, Kind::PRESSURE, "torsional shear stress"), ("σ", sig, Kind::PRESSURE, "bending stress"), ("σ_v", all, Kind::PRESSURE, "von Mises stress"), ("n_c", critical, Kind::RATE, "critical speed")];
    marks.into_iter().filter(|m| !m.1.is_nan()).for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    if let Some(why) = &no_l {
        i.waits(&["whirl", "critical", "mass", "loaded", "slope"], "whirl", if bend > 0. { "Critical speed, slope at the bearings" } else { "Critical speed" }, why);
    } else if let Some(why) = &no_turns {
        i.waits(&["whirl", "mass"], "whirl", "Critical speed against the running speed", why);
    }
    over.inspect(|v| i.mark("L_T", *v, L, "length under torque"));
    let (thin, most) = (2. * d / (d - inner), 0.07 * m.e / m.yields);
    if inner > 0. && thin > most {
        i.stop(&[], format!("The wall is thin: the diameter-to-thickness ratio is {}. Above {} the wall can buckle locally before it yields.", number(thin), number(most)));
    }
    past_yield(i, &["twist", "all", "shear", "bending", "slope"], all, &m);
    // Shear and the turning of the cuts, both left out: 9/10 of a full shaft takes the shear, and half of a tube.
    let carries = if inner > 0. { 0.5 } else { 0.9 };
    let short = 0.5 * (PI / l).powi(2) * (d * d + inner * inner) / 16. * (1. + 2. * (1. + m.nu) / carries);
    ["whirl", "critical", "mass", "loaded"].into_iter().filter(|_| no_l.is_none()).for_each(|o| i.doubt(o, short, format!("The shaft is short for its diameter. Shear and rotary inertia lower the critical speed by up to {} %.", number(short * 100.))));
    if l < 5. * d {
        i.stop(&["whirl", "critical", "mass", "loaded"], format!("The bearing span is only {} times the diameter. The critical speed formula needs at least 5 times.", number(l / d)));
    }
    // Masses on the shaft, after Dunkerley: 1 / n² = 1 / n_c² + 4·π²·Σ m·δ, with δ the deflection at a mass by a unit force
    // there. Class notes MER419 of Union College, slides 8 to 13: rbb.union.edu/courses/mer419/content/data/Lectures/
    // MER419%20L06%20Critical%20Frequency.pdf. It is never above the true one, so a limit that holds here holds.
    let mut on = vec![];
    for (kg, a, sm, sd) in [("m1", "a1", "m_1", "δ_1"), ("m2", "a2", "m_2", "δ_2")] {
        match (i.may(kg)?, i.may(a)?) {
            (None, None) => {}
            (Some(_), Some(_)) if no_l.is_some() => {}
            (Some(kg), Some(a)) if a < l => {
                let gives = (a * (l - a)).powi(2) / (3. * m.e * j / 2. * l);
                (i.mark(sm, kg, Kind::MASS, "mass on the shaft"), i.mark(sd, gives, Kind::NUMBER, "deflection at that mass by a force of 1 N there, m/N"));
                on.push((sm, kg * gives));
            }
            (Some(_), Some(_)) => return Err("A mass on the shaft must be between the bearings. One that hangs outside of them is not calculated.".into()),
            _ => return Err("A mass on the shaft needs its distance from the first bearing, and a distance needs its mass.".into()),
        }
    }
    let loaded = (!on.is_empty()).then(|| 1. / (1. / critical.powi(2) + 4. * PI * PI * on.iter().map(|o| o.1).sum::<f64>()).sqrt());
    loaded.inspect(|v| i.mark("n_m", *v, Kind::RATE, "critical speed with the masses"));
    // Fatigue first: it decides most often.
    let tired = fatigue(i, &m, (d, inner), (sig, tau), (bend, torque, turns), want)?;
    // Beam table of Missouri S&T, web.mst.edu/jthomas/classes/2210/formulas/mst_beam_table.pdf: F·L² / (16·E·I) with
    // F = 4·M / L for a load in the middle (1), and M·L / (3·E·I) at the bearing beside a load outside (7). No load that
    // makes no more than M between the bearings makes more than M·L / (2·E·I). The limits are those of Shigley, table 7-2, at
    // highered.mheducation.com/sites/dl/free/0070668612/365766/chapter07.pdf.
    let most = bend * l / (m.e * j);
    let slope = match i.pick("at") { 1 => Some((most / 2., "one load at midspan")), 2 => Some((most * 2. / 3., "one load outside this bearing")), _ => None }.filter(|_| bend > 0. && no_l.is_none());
    const USUAL: &str = "Typical limits are 0.001 to 0.003 rad for a deep-groove ball bearing and 0.0008 to 0.0012 rad for a cylindrical roller bearing.";
    match slope {
        _ if bend > 0. && all > m.yields => i.miss("bend", "The stress is above yield, so the slope at the bearings was not calculated."),
        None if most > 5e-4 => i.miss("bend", format!("The slope at the bearings depends on where the radial load acts. Select it under \"Radial load\" to calculate it. {USUAL}")),
        Some((v, load)) if v > 5e-4 => i.miss("bend", format!("The slope at the bearing is about {} rad, for a shaft of constant diameter with {load}. {USUAL} Compare it with the limit of your bearing.", number(v))),
        _ => {}
    }
    match loaded {
        _ if no_l.is_some() || no_turns.is_some() => {}
        None => i.miss("mass", "Only the mass of the shaft itself is included. A pulley, wheel or rotor on it lowers the critical speed. Enter its mass and place to calculate that."),
        Some(v) => {
            i.miss("mass", format!("With the masses on it the critical speed is {} times the running speed. No limit was set for that.", number(v / turns)));
            i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "mass").for_each(|m| m.worked = true);
        }
    }
    let mut v = vec![
        margin("yield", "Safety factor, yield", m.yields / all, want, "S / σ_v, S is the yield strength"),
        margin("whirl", "Critical speed ratio, bare shaft (critical / running)", critical / turns, want, "n_c / n"),
        out("all", "Von Mises stress", all, Kind::PRESSURE, "σ_v = √(σ² + 3·τ²), after von Mises"),
        out("shear", "Torsional shear stress", tau, Kind::PRESSURE, "τ = T·d / (2·J)"),
        out("bending", "Bending stress", sig, Kind::PRESSURE, "σ = M·d / J, as I = J / 2"),
        out("power", "Power transmitted", torque * turns * 2. * PI, Kind::POWER, "P = T·2·π·n"),
        out("critical", "Critical speed, bare shaft", critical, Kind::RATE, "n_c = π / (2·L²)·√(E·J / (2·ρ·A)), between two bearings, as I = J / 2"),
        out("polar", "Polar second moment of area, J", j, Kind::INERTIA, "J = π·(d⁴ − d_i⁴) / 32"),
        out("modulus", "Shear modulus, G", g, Kind::PRESSURE, "G = E / (2·(1 + ν))"),
        out("area", "Cross-sectional area", area, Kind::AREA, "A = π·(d² − d_i²) / 4"),
    ];
    if let Some(n) = loaded {
        v.insert(2, margin("mass", "Critical speed ratio with the masses on the shaft", n / turns, want, "n_m / n"));
        v.push(out("loaded", "Critical speed with the masses on the shaft", n, Kind::RATE, match on[..] { [_, _] => "n_m = 1 / √(1 / n_c² + 4·π²·(m_1·δ_1 + m_2·δ_2)), after Dunkerley", [("m_1", _)] => "n_m = 1 / √(1 / n_c² + 4·π²·m_1·δ_1), after Dunkerley", _ => "n_m = 1 / √(1 / n_c² + 4·π²·m_2·δ_2), after Dunkerley" }));
    }
    if let Some((s, _)) = slope {
        v.insert(5, out("slope", "Slope at the bearing, rad", s, Kind::NUMBER, if i.pick("at") == 1 { "θ = M·L / (2·E·J), as I = J / 2, one load at midspan" } else { "θ = 2·M·L / (3·E·J), as I = J / 2, at the bearing next to the load" }));
    }
    if let Some(over) = over {
        v.insert(5, out("twist", "Angle of twist, degrees", (torque * over / (g * j)).to_degrees(), Kind::NUMBER, "θ = T·L_T / (G·J)·180 / π"));
    }
    for (n, o) in tired.into_iter().enumerate() {
        v.insert(if n == 0 { 1 } else { v.len() }, o);
    }
    v.retain(|o| !(no_turns.is_some() && matches!(o.id, "whirl" | "mass" | "power") || no_l.is_some() && matches!(o.id, "whirl" | "critical" | "mass" | "loaded" | "slope")));
    Ok(v)
}

/// Off the safety factor for fatigue. It is no effect that was left out, so it has a title of its own.
pub const ALLOWED: f64 = 0.08;
const ALLOWED_WHY: &str = "The allowance is 8 %: in the one example that was compared, Norton's chart and his formula for the surface factor differ by that much. Errors in the notch factors and the loads are not included, so the real value can be lower.";

/// Where the load that bends a shaft acts, in the order of its box.
const ACTS: &[&str] = &["Not stated", "Between the bearings, at midspan", "Outside one bearing (overhung)"];

/// What the torque does, in the order of its box: nobody said, steady, between nothing and all of it, both ways.
const CHANGES: &[&str] = &["Not stated", "Steady", "Varies between zero and full torque", "Fully reversed"];
/// What the load does, for a sum that has no fatigue of its own.
const LOADS: &[&str] = &["Not stated", "Steady", "Cyclic"];
/// Whether a metal is ductile, by the usual bound of 5 % elongation at break (Shigley, ch. 5).
const DUCTILE: &[&str] = &["Not stated", "Yes: 5 % elongation at break or more", "No: brittle, such as gray cast iron"];
const SURFACES: &[&str] = &["Not stated", "Ground", "Machined or cold-drawn", "Hot-rolled", "As-forged"];
/// a and b of k_a = a·S_u^b in MPa, from Shigley's table 6-2. The older editions, read at
/// uoanbar.edu.iq/eStoreImages/Bank/3249.pdf, and the 11th of 2020, read in its solutions at
/// secs.oakland.edu/~latcha/ME4300/SM_PDF/CH6.pdf (problems 6-1, 6-16, 6-13 and 6-9; 12.7 in kpsi is 54.9 in MPa). Each is
/// the lower one somewhere, so the lower one is taken.
const ROUGH: [[(f64, f64); 4]; 2] = [[(1.58, -0.085), (4.51, -0.265), (57.7, -0.718), (272., -0.995)], [(1.38, -0.067), (3.04, -0.217), (38.6, -0.650), (54.9, -0.758)]];

/// Fatigue of a full round shaft of steel for endless turns, after Goodman, with the stresses of both kinds together after
/// von Mises: Shigley, chapters 6 and 7, read at eis.hu.edu.jo/acuploads/10526/CH%206.pdf (pages 4 to 6, 15, 17 and 18).
/// The fatigue limit is half of the tensile strength and never more than 700 MPa, times a factor for the surface, one for
/// the size, and 0.814 so that 99 of 100 hold. Nothing of it is taken when a box is empty: then it says what it lacks.
fn fatigue(i: &In, m: &Material, (d, inner): (f64, f64), (sig, tau): (f64, f64), (bend, torque, turns): (f64, f64, f64), want: f64) -> Result<Vec<Out>, String> {
    let (su, kf, kfs, rough, change) = (i.may("su")?, i.may("kf")?, i.may("kfs")?, i.pick("surface"), i.pick("change"));
    if [kf, kfs].iter().flatten().any(|k| *k < 1.) { return Err("A notch factor must be 1 or more. 1 means no notch at all.".into()) }
    if su.is_some_and(|s| s < m.yields) { return Err("The tensile strength cannot be lower than the yield strength.".into()) }
    if bend == 0. && (torque == 0. || change == 1) {
        return Ok(vec![]);
    }
    let (times, rpm) = (in_threes(&format!("{:.0}", turns * 3600.)), number(turns * 60.));
    let why = if bend > 0. && turns.is_nan() { "The bending stress goes through a full cycle in each turn. Fatigue can break the shaft at a stress far below yield, first at a shoulder or a keyway.".to_string() } else if bend > 0. { format!("At {rpm} rpm the bending stress goes through {times} full cycles an hour. Fatigue can break the shaft at a stress far below yield, first at a shoulder or a keyway.") } else { "The torque type is not given as steady. A cyclic torque can break the shaft at a stress far below yield, first at a shoulder or a keyway.".to_string() };
    let both = kf.is_none() && kfs.is_none();
    let lacks: Vec<&str> = [(su.is_none(), "the tensile strength"), (both, "both notch factors"), (kf.is_none() && !both, "the notch factor for bending"), (kfs.is_none() && !both, "the notch factor for torsion"), (rough == 0, "the surface finish"), (change == 0 && torque > 0., "the torque type")].iter().filter(|l| l.0).map(|l| l.1).collect();
    let size = d * 1e3;
    // Where the method does not apply nobody is asked for its values.
    let cannot = if inner > 0. {
        Some(" Statics calculates it only for a solid shaft without a bore.".into())
    } else if !(190e9..=215e9).contains(&m.e) {
        Some(" Statics calculates it only for steel.".into())
    } else if !(2.79..=254.).contains(&size) {
        Some(" Statics calculates it only for diameters of 2.79 to 254 mm.".into())
    } else if let Some((last, first)) = lacks.split_last() {
        Some(format!(" To calculate it, enter {}{}{last}.", first.join(", "), if first.is_empty() { "" } else { " and " }))
    } else {
        None
    };
    let (Some(su), Some(kf), Some(kfs), None) = (su, kf, kfs, &cannot) else {
        i.miss("fatigue", why + &cannot.unwrap_or_default());
        return Ok(vec![]);
    };
    let half = (su / 2.).min(700e6);
    let ka = ROUGH.iter().map(|t| t[(rough - 1).min(3)]).map(|(a, b)| a * (su / 1e6).powf(b)).fold(1., f64::min);
    let (ka, kb) = (ka, if size <= 51. { 1.24 * size.powf(-0.107) } else { 1.51 * size.powf(-0.157) });
    let limit = half * ka * kb * 0.814;
    // Bending goes all the way both ways. Of the torque a part stays and a part changes.
    let (goes, stays) = match change { 2 => (tau / 2., tau / 2.), 3 => (tau, 0.), _ => (0., tau) };
    let (sa, sm) = (((kf * sig).powi(2) + 3. * (kfs * goes).powi(2)).sqrt(), 3f64.sqrt() * kfs * stays);
    let n = 1. / (sa / limit + sm / su);
    let marks = [("S_u", su, Kind::PRESSURE, "tensile strength"), ("S_0", half, Kind::PRESSURE, "half of it, 700 MPa at most"), ("k_a", ka, Kind::NUMBER, "surface factor"), ("k_b", kb, Kind::NUMBER, "size factor"), ("S_e", limit, Kind::PRESSURE, "endurance limit of this shaft"), ("K_f", kf, Kind::NUMBER, "notch factor, bending"), ("K_fs", kfs, Kind::NUMBER, "notch factor, torsion"), ("τ_a", goes, Kind::PRESSURE, "alternating torsional shear stress"), ("τ_m", stays, Kind::PRESSURE, "mean torsional shear stress"), ("σ_a", sa, Kind::PRESSURE, "alternating stress, von Mises"), ("σ_m", sm, Kind::PRESSURE, "mean stress, von Mises")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    // In the example at me.psu.edu/sommer/me360/n05_static.pdf Norton's chart has 0.76 for a surface, and his formula 0.82.
    i.doubt("fatigue", ALLOWED, ALLOWED_WHY.into());
    if kf == 1. && kfs == 1. {
        i.notes.borrow_mut().said.push("Both notch factors are 1: no shoulder, keyway, ring groove or press fit was assumed at this section.".into());
    }
    let text = number(n);
    i.miss("fatigue", format!("The safety factor for fatigue is {text}. No limit was set for it."));
    i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "fatigue").for_each(|m| m.worked = true);
    Ok(vec![
        margin("fatigue", "Safety factor, fatigue", n, want, "n = 1 / (σ_a / S_e + σ_m / S_u), after Goodman"),
        out("limit", "Endurance limit of this shaft", limit, Kind::PRESSURE, "S_e = S_0·k_a·k_b·0.814, for 99 % reliability"),
        out("goes", "Alternating stress, with notch factor", sa, Kind::PRESSURE, "σ_a = √((K_f·σ)² + 3·(K_fs·τ_a)²)"),
        out("stays", "Mean stress, with notch factor", sm, Kind::PRESSURE, "σ_m = √3·K_fs·τ_m"),
    ])
}


/// Effective length factors, in the order of the choices: the one to design with, and the one of theory. A real base always
/// turns a little, so theory promises more than it holds. AISC Commentary, table C1.8.2, cases d, e, b and a, "recommended
/// design value when ideal conditions are approximated", as printed in Hooper, "Design of Beam-Columns", AISC Engineering
/// Journal, April 1967, page 43, figure 6: ej.aisc.org/index.php/engj/article/download/72/71. The table prints 0.7 for theory
/// where tan x = x gives 0.699.
const LENGTHS: [(f64, f64); 4] = [(1., 1.), (2.1, 2.), (0.80, 0.7), (0.65, 0.5)];

fn column(i: &In) -> Result<Vec<Out>, String> {
    let (l, f, want) = (i.size("l")?, i.size("f")?, i.size("want")?);
    let x = section(i)?;
    // It gives way over its weak side, whichever way it was drawn: a flat bar over its thin side, a box and an I beam
    // sideways when they are higher than wide.
    let (a, j, ih) = if x.weak < x.i { (x.a, x.weak, x.how[2]) } else { (x.a, x.i, x.how[1]) };
    let m = i.material("material")?;
    let (k, theory) = LENGTHS[i.pick("ends").min(3)];
    let slender = k * l / (j / a).sqrt();
    let bound = (2. * PI * PI * m.e / m.yields).sqrt();
    i.miss("beside", "An eccentric load bends the column from the start. Even a small eccentricity lowers the buckling load.");
    if k < 1. {
        let free = l / (j / a).sqrt();
        let loose = if free > bound { PI * PI * m.e / free.powi(2) } else { m.yields * (1. - m.yields * free.powi(2) / (4. * PI * PI * m.e)) };
        i.miss("ends", format!("Fixed ends are assumed. If the ends can rotate, it buckles at {}.", write(loose * a, Kind::FORCE)));
    } else if k > 1. {
        i.miss("ends", "A fixed base is assumed. If the base can rotate, it buckles at a lower load. This was not calculated.");
    }
    if k != theory {
        i.notes.borrow_mut().said.push(format!("K = {} is the design value of the AISC Commentary for these ends. The theoretical {} is not used: it needs an end that does not turn at all.", number(k), number(theory)));
    }
    if i.pick("section") == 5 {
        i.miss("twist", "An open section, such as an angle or a cruciform, can buckle in torsion before it buckles in bending.");
    }
    // A short one is crushed before it bends away.
    let (stress, how) = if slender > bound { (PI * PI * m.e / slender.powi(2), "F_max = π²·E / λ²·A, Euler, for a long column") } else { (m.yields * (1. - m.yields * slender.powi(2) / (4. * PI * PI * m.e)), "F_max = S·(1 − S·λ² / (4·π²·E))·A, Johnson, for a short column") };
    material_marks(i, &m);
    let marks = [("L", l, L, "length"), ("F", f, Kind::FORCE, "axial load"), ("K", k, Kind::NUMBER, "effective length factor"), ("I", j, Kind::INERTIA, "second moment of area about the weak axis"), ("λ", slender, Kind::NUMBER, "slenderness"), ("F_max", stress * a, Kind::FORCE, "critical buckling load")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    // A real bar is a little crooked and has stresses of its own. EN 1993-1-1 takes a bow of α·(λ̄ − 0.2)·W/A for that, and it
    // gives way when its edge yields: χ = 1 / (φ + √(φ² − λ̄²)). α = 0.76 is its lowest curve, d. Which of its curves a bar
    // has depends on how it was made, and the sheet does not know that.
    let thin = slender / PI * (m.yields / m.e).sqrt();
    let phi = 0.5 * (1. + 0.76 * (thin - 0.2).max(0.) + thin * thin);
    let real = m.yields * if thin <= 0.2 { 1. } else { 1. / (phi + (phi * phi - thin * thin).sqrt()) };
    let part = (1. - real / stress).max(0.);
    let of = if (190e9..=215e9).contains(&m.e) { "" } else { " That curve is for steel. No curve was available for this material, so this allowance is only a rough guide." };
    for o in ["buckle", "load"] {
        i.doubt(o, part, format!("This is for a perfectly straight column. The lowest buckling curve of EN 1993-1-1 (curve d, α = 0.76) gives {} % less.{of}", number(part * 100.)));
    }
    if let Some(why) = folds(i, &m, false) {
        i.stop(&[], why);
    }
    Ok(vec![
        margin("buckle", "Safety factor, buckling (straight column)", stress * a / f, want, "n = F_max / F"),
        out("load", "Critical buckling load", stress * a, Kind::FORCE, how),
        out("stress", "Axial stress", f / a, Kind::PRESSURE, "σ = F / A"),
        out("slender", "Slenderness ratio", slender, Kind::NUMBER, "λ = K·L / √(I / A)"),
        out("bound", "Transition slenderness, Johnson to Euler", bound, Kind::NUMBER, "√(2·π²·E / S)"),
        out("inertia", "Second moment of area, I", j, Kind::INERTIA, ih),
        out("area", "Cross-sectional area", a, Kind::AREA, x.how[0]),
    ])
}

fn tube(i: &In) -> Result<Vec<Out>, String> {
    let (d, t, p, want) = (i.size("d")?, i.size("t")?, i.size("p")?, i.size("want")?);
    let (b, a) = (d / 2., d / 2. - t);
    if a <= 0. { return Err("The wall is thicker than the radius of the tube.".into()) }
    let m = i.same_every_way("material")?;
    let hoop = p * (b * b + a * a) / (b * b - a * a);
    let (along, ah) = if i.pick("ends") == 0 { (p * a * a / (b * b - a * a), "σ_l = p·a² / (b² − a²)") } else { (0., "σ_l = 0, the ends are open") };
    let all = (0.5 * ((hoop - along).powi(2) + (along + p).powi(2) + (p + hoop).powi(2))).sqrt();
    let outside = 2. * p * a * a / (b * b - a * a);
    material_marks(i, &m);
    let marks = [("p", p, Kind::PRESSURE, "internal pressure"), ("a", a, L, "inside radius"), ("b", b, L, "outside radius"), ("t", t, L, "wall thickness"), ("ν", m.nu, Kind::NUMBER, "Poisson's ratio"), ("σ_t", hoop, Kind::PRESSURE, "hoop stress, inner surface"), ("σ_l", along, Kind::PRESSURE, "longitudinal stress"), ("σ_v", all, Kind::PRESSURE, "von Mises stress")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    past_yield(i, &["hoop", "along", "all", "wider"], all, &m);
    i.miss("ports", "Only the plain wall was calculated. A weld, a thread, a port or the corner of an end cap can fail first.");
    if !i.still() {
        i.miss("cycles", "Cyclic pressure can break a tube at a port or a weld far below yield.");
    }
    // A long tube folds at E / (4·(1 − ν²))·(t / r)³, r to the middle of its wall: arxiv.org/html/2602.23836v1, equation 6.
    // A real one is not quite round, so it is named as soon as that is under three times a whole vacuum.
    let folds = m.e / (4. * (1. - m.nu * m.nu)) * (2. * t / (a + b)).powi(3);
    if folds < 3. * 1.01325e5 {
        i.miss("outside", format!("A long tube of this size collapses at an external pressure of about {}, and earlier if it is out of round. A full vacuum is {}.", write(folds, Kind::PRESSURE), write(1.01325e5, Kind::PRESSURE)));
    }
    Ok(vec![
        margin("yield", "Safety factor, yield", m.yields / all, want, "n = S / σ_v, S is the yield strength"),
        out("hoop", "Hoop stress, inner surface", hoop, Kind::PRESSURE, "σ_t = p·(b² + a²) / (b² − a²), after Lamé"),
        out("along", "Longitudinal stress", along, Kind::PRESSURE, ah),
        out("all", "Von Mises stress", all, Kind::PRESSURE, "σ_v = √(((σ_t − σ_l)² + (σ_l + p)² + (p + σ_t)²) / 2), after von Mises"),
        out("thin", "Thin-wall hoop stress, for comparison", p * a / t, Kind::PRESSURE, "σ = p·a / t"),
        out("wider", "Increase in outside diameter", (outside - m.nu * along) / m.e * d, L, "Δd = 2·b·(2·p·a² / (b² − a²) − ν·σ_l) / E, outside"),
    ])
}

fn plate(i: &In) -> Result<Vec<Out>, String> {
    let (r, t, p, want) = (i.size("d")? / 2., i.size("t")?, i.size("p")?, i.size("want")?);
    let m = i.same_every_way("material")?;
    let nu = m.nu;
    let stiff = m.e * t.powi(3) / (12. * (1. - nu * nu));
    let (stress, bend, sh, bh) = if i.pick("edge") == 0 {
        (3. * p * r * r / (4. * t * t), p * r.powi(4) / (64. * stiff), "σ = 3·p·r² / (4·t²), at the edge", "δ = p·r⁴ / (64·D)")
    } else {
        (3. * (3. + nu) * p * r * r / (8. * t * t), (5. + nu) * p * r.powi(4) / (64. * (1. + nu) * stiff), "σ = 3·(3 + ν)·p·r² / (8·t²), at the center", "δ = (5 + ν)·p·r⁴ / (64·(1 + ν)·D)")
    };
    material_marks(i, &m);
    let marks = [("p", p, Kind::PRESSURE, "pressure"), ("r", r, L, "radius"), ("t", t, L, "thickness"), ("ν", nu, Kind::NUMBER, "Poisson's ratio"), ("D", stiff, Kind::MOMENT, "flexural rigidity"), ("σ", stress, Kind::PRESSURE, "largest stress")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    if 2. * r < 10. * t {
        i.stop(&[], format!("The diameter is only {} times the thickness. Plate theory needs at least 10 times.", number(2. * r / t)));
    }
    let rim = write(p * PI * r * r, Kind::FORCE);
    i.miss("edge", if i.pick("edge") == 0 { format!("A fixed edge is assumed. If the edge can rotate, the stress at the center is up to {} instead of {} at the edge. The rim, bolts and seal must carry {rim}. They were not checked.", write(3. * (3. + nu) * p * r * r / (8. * t * t), Kind::PRESSURE), write(stress, Kind::PRESSURE)) } else { format!("The support, bolts and seal must carry {rim}. They were not checked.") });
    if i.still() {
        i.miss_as("holes", Some("Holes and ports"), "Only the plain plate was calculated. A hole or a port raises the stress.");
    } else {
        i.miss("holes", "Only the plain plate was calculated. A hole or a port raises the stress, and under cyclic pressure the plate can break far below yield.");
    }
    let shear = p * r * r / (4. * 5. / 6. * m.e / (2. * (1. + nu)) * t) / bend;
    i.doubt("bulge", shear, format!("Shear is neglected. It adds about {} %.", number(shear * 100.)));
    past_yield(i, &["bulge", "stress"], stress, &m);
    if bend > t / 2. {
        i.stop(&["yield", "bulge", "stress"], format!("The center deflection is {}, more than half the thickness. Membrane stress then matters, and this calculation is not valid.", write(bend, L)));
    }
    Ok(vec![
        margin("yield", "Safety factor, yield", m.yields / stress, want, "n = S / σ, S is the yield strength"),
        Out { grade: if bend > t / 2. { Grade::Near } else { Grade::Plain }, ..out("bulge", "Center deflection", bend, L, bh) },
        out("stress", "Max bending stress", stress, Kind::PRESSURE, sh),
        out("push", "Total pressure force", p * PI * r * r, Kind::FORCE, "F = p·π·r²"),
        out("stiff", "Flexural rigidity, D", stiff, Kind::MOMENT, "D = E·t³ / (12·(1 − ν²))"),
    ])
}

fn heat(i: &In) -> Result<Vec<Out>, String> {
    let (l, dt) = (i.size("l")?, i.num("dt")?);
    let (a, b) = (i.material("a")?, i.material("b")?);
    let (ga, gb) = (a.grows * l * dt, b.grows * l * dt);
    i.miss("joint", "Adhesive, screws or a press fit between the two parts must take this difference. A thin part that is restrained can buckle.");
    // One way: E·α·ΔT. Held along both sides of a sheet, each direction also presses on the other: σ = E·α·ΔT / (1 − ν).
    let held = a.e * a.grows * dt.abs();
    // Nobody asks how thick the part is: between the least yield strength of the table and the one of a thin part it may give way.
    let low = i.thickest(&a);
    if let Some((low, to)) = low {
        i.notes.borrow_mut().taken.push(format!("The yield strength of {} goes by the thickness, which is not asked for here: {} for a thin part, and {} at {} mm. A stress between the two may be over it.", a.name, write(a.yields, Kind::PRESSURE), write(low, Kind::PRESSURE), number(to)));
    }
    let grade = |s: f64| if s > a.yields { Grade::Over } else if low.is_some_and(|l| s > l.0) { Grade::Near } else { Grade::Plain };
    let mut v = vec![
        out("first", format!("{}, change in length", a.name), ga, L, "ΔL = α·L·ΔT"),
        out("second", format!("{}, change in length", b.name), gb, L, "ΔL = α·L·ΔT"),
        out("differ", "Difference in expansion", (ga - gb).abs(), L, "|α_a − α_b|·L·ΔT"),
        Out { grade: grade(held), ..out("held", "Stress in the first material, held in one direction (a bar)", held, Kind::PRESSURE, "σ = E·α·ΔT") },
    ];
    // A typed material has no Poisson's ratio here.
    if a.nu.is_finite() {
        let both = held / (1. - a.nu);
        v.push(Out { grade: grade(both), ..out("held_both", "Stress in the first material, held in both directions (a sheet)", both, Kind::PRESSURE, "σ = E·α·ΔT / (1 − ν)") });
    }
    Ok(v)
}

/// How long a spring is when its coils touch, by its ends: the wires on top of its active coils, and the formula. Table 7-1 of
/// the source at `spring`.
const SOLID: [(f64, &str); 3] = [(3., "L_s = (N + 3)·d, closed ends that are not ground"), (2., "L_s = (N + 2)·d, closed and ground ends"), (1., "L_s = (N + 1)·d, plain ends")];
/// The most that the table of allowed shear has with the Wahl factor: 50 % of the tensile strength.
const SHARE_MOST: f64 = 0.5;

/// A round wire spring that is pressed. Shigley, Mechanical Engineering Design, 10th ed., ch. 10, read in the notes of the
/// University of Anbar that print it: uoanbar.edu.iq/eStoreImages/Bank/3260.pdf. Page 8 has the lengths (table 7-1), page 14
/// the allowed shear before set is removed, with the Wahl factor in the stress (table 7-5: 45 % of the tensile strength for music
/// wire and cold-drawn carbon steel, 50 % for hardened and tempered steel, 35 % for austenitic stainless steel and nonferrous
/// alloys), page 15 the index, 4 to 12.
fn spring(i: &In) -> Result<Vec<Out>, String> {
    let (d, dm, n, g, want) = (i.size("d")?, i.size("dm")?, i.size("n")?, i.size("g")?, i.size("want")?);
    if dm <= d { return Err("The mean coil diameter must be larger than the wire diameter.".into()) }
    let c = dm / d;
    let k = g * d.powi(4) / (8. * dm.powi(3) * n);
    let pressed = i.pick("by") == 1;
    let (f, x) = if pressed { let x = i.size("x")?; (k * x, x) } else { let f = i.num("f")?.abs(); (f, f / k) };
    let mut loads = vec![f];
    if i.pick("cases") > 0 {
        if pressed { return Err("Load cases need the load of each case. Under \"What is known\" choose Load, or set the number of load cases to 1.".into()) }
        for id in &["f2", "f3", "f4"][..i.pick("cases").min(3)] { loads.push(i.size(id)?) }
        if f == 0. { return Err("Case 1 has no load. Enter it, or choose fewer load cases.".into()) }
    }
    // Everything below is for the case that presses the most: rate and stress go up with the load alone.
    let worst = loads.iter().enumerate().fold(0, |a, (n, f)| if *f > loads[a] { n } else { a });
    let f = loads[worst];
    let x = if loads.len() > 1 { f / k } else { x };
    let wahl = (4. * c - 1.) / (4. * c - 4.) + 0.615 / c;
    let tau = 8. * f * dm / (PI * d.powi(3)) * wahl;
    let (more, how_solid) = SOLID[i.pick("coils").min(2)];
    let solid = (n + more) * d;
    let marks = [("G", g, Kind::PRESSURE, "shear modulus of the wire"), ("d", d, L, "wire diameter"), ("D", dm, L, "mean coil diameter"), ("N", n, Kind::NUMBER, "active coils"), ("F", f, Kind::FORCE, "load"), ("k", k, Kind::LINE_LOAD, "spring rate"), ("x", x, L, "deflection"), ("C", c, Kind::NUMBER, "spring index"), ("K_W", wahl, Kind::NUMBER, "Wahl factor"), ("τ", tau, Kind::PRESSURE, "shear stress in the wire"), ("L_s", solid, L, "solid length")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.miss("cycles", "Under cyclic load a spring can break far below the stress that it can carry once.");
    i.miss("side", "A long spring without a guide can buckle sideways before it is fully compressed.");
    // Shear across the wire adds 1 / (2·C²) to how far a load moves it. The rate leaves it away, as the source does.
    let shear = 1. / (2. * c * c);
    if !pressed {
        i.doubt("move", shear, format!("The direct shear in the wire is neglected. It adds about {} % to the deflection.", number(shear * 100.)));
    }

    let mut outs = vec![];
    // The strength of a wire goes by its diameter and its kind, so nothing stands in for it.
    match (i.may("su")?, i.may("share")?) {
        (Some(su), Some(share)) => {
            let allow = share * su;
            // "2000" typed as GPa. No wire has a tenth of its shear modulus as strength.
            if su * 10. > g { return Err(format!("A tensile strength of {} does not fit a shear modulus of {}. Check both units.", write(su, Kind::PRESSURE), write(g, Kind::PRESSURE))) }
            if f == 0. { return Err("The load is zero, so there is no stress to hold against the strength.".into()) }
            [("S_ut", su, Kind::PRESSURE, "tensile strength of the wire"), ("p", share, Kind::NUMBER, "allowed shear stress as a part of it"), ("S_a", allow, Kind::PRESSURE, "allowed shear stress")].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
            if share > SHARE_MOST + 1e-9 {
                i.stop(&["strength"], format!("An allowed shear stress of {} of the tensile strength is more than the 0.5 that the table has with the Wahl factor (Shigley, table 10-6). Higher values are for springs whose set was removed, with another stress factor. That is not calculated here.", number(share)));
            }
            outs.push(margin("strength", "Safety factor, shear in the wire", allow / tau, want, "n = S_a / τ"));
            outs.push(out("allow", "Allowed shear stress", allow, Kind::PRESSURE, "S_a = p·S_ut"));
        }
        _ => i.notes.borrow_mut().said.push("The tensile strength of the wire, or the allowed part of it, was not entered. The shear stress was not held against anything.".into()),
    }
    let mut closed = false;
    if let Some(free) = i.may("free")? {
        let way = free - solid;
        if way <= 1e-9 * free { return Err(format!("The free length is {}, and with its coils touching the spring is {} long. The free length must be larger.", write(free, L), write(solid, L))) }
        let left = way - x;
        i.mark("L_0", free, L, "free length");
        // A spring that is moved until its coils just touch is not past it by the last digit of a computer.
        closed = left < -1e-9 * free;
        if !pressed && left > 0. {
            i.doubt("solid", x * shear / left, format!("The direct shear in the wire is neglected. It adds about {} to the deflection.", write(x * shear, L)));
        }
        outs.push(Out { grade: if closed { Grade::Over } else { Grade::Plain }, ..out("solid", "Deflection left before the coils touch", left, L, "L_0 − L_s − x") });
        if closed {
            i.stop(&["strength", "stress", "move", "force", "energy"], format!("The coils touch after {}, and the spring would have to move {}. From there on it is a stack of wire and no spring.", write(way, L), write(x, L)));
        } else if way < 1.15 * x {
            i.notes.borrow_mut().said.push(format!("The deflection to the solid length is {} % more than the working deflection. At least 15 % is advised: near the solid length some coils touch early and the spring gets stiffer (Shigley, ch. 10).", number((way / x - 1.) * 100.)));
        }
        i.miss("solid", format!("The deflection left before the coils touch is {}. No limit was set for it.", write(left, L)));
        i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "solid").for_each(|m| m.worked = true);
    } else {
        i.miss("solid", "No free length was entered, so nothing here says whether the coils touch before this deflection.");
    }
    if c < 4. - 1e-9 {
        // A spring that closes solid still fails by it, whatever its index.
        let all: &'static [&'static str] = if closed { &["strength", "stiff", "move", "force", "stress", "energy"] } else { &["strength", "solid", "stiff", "move", "force", "stress", "energy"] };
        i.stop(all, format!("The spring index is {}. Under 4 the wire is hard to wind and can crack at its surface, and the stress on the inside of the coil rises steeply. Use an index of 4 to 12 (Shigley, ch. 10).", number(c)));
    } else if c > 12. + 1e-9 {
        i.notes.borrow_mut().said.push(format!("The spring index is {}. Above 12 springs tend to tangle, and often have to be packed one by one (Shigley, ch. 10).", number(c)));
    }
    outs.extend([
        out("stiff", "Spring rate", k, Kind::LINE_LOAD, "k = G·d⁴ / (8·D³·N)"),
        if pressed { out("force", "Force at this deflection", f, Kind::FORCE, "F = k·x") } else { out("move", "Deflection", x, L, "x = F / k") },
        out("stress", "Shear stress in the wire", tau, Kind::PRESSURE, "τ = 8·F·D / (π·d³) · K_W, with the Wahl factor"),
        out("wahl", "Wahl factor", wahl, Kind::NUMBER, "K_W = (4·C − 1) / (4·C − 4) + 0.615 / C"),
        out("ratio", "Spring index", c, Kind::NUMBER, "C = D / d"),
        out("shortest", "Solid length", solid, L, how_solid),
        out("energy", "Stored energy", f * f / k / 2., Kind::MOMENT, "E = F² / (2·k)"),
    ]);
    if loads.len() > 1 {
        let mut rows = Rows { title: "Load cases".into(), head: ["Load case", "Load", "Deflection", "Shear stress in the wire", "Worst of all for"].map(String::from).into(), rows: vec![] };
        for (n, (f, w)) in loads.iter().zip(PRESSED).enumerate() {
            i.mark(w.0, *f, Kind::FORCE, "load of this case");
            let (x, tau) = (f / k, 8. * f * dm / (PI * d.powi(3)) * wahl);
            outs.push(out(w.1.0, w.1.1, x, L, w.1.2));
            outs.push(out(w.2.0, w.2.1, tau, Kind::PRESSURE, w.2.2));
            rows.rows.push(vec![format!("Case {}", n + 1), write(*f, Kind::FORCE), write(x, L), write(tau, Kind::PRESSURE), if n == worst { "stress, deflection".into() } else { String::new() }]);
        }
        let mut notes = i.notes.borrow_mut();
        notes.said.push(format!("Worst case for the stress and the deflection: {}. The limits are held against it. The spring rate is the same in every case.", worst + 1));
        notes.rows = Some(rows);
    }
    Ok(outs)
}

type Words = (&'static str, &'static str, &'static str);
macro_rules! pressed {
    ($n:literal) => {
        (concat!("F_", $n), (concat!("move_", $n), concat!("Case ", $n, ": deflection"), concat!("F_", $n, " / k")), (concat!("stress_", $n), concat!("Case ", $n, ": shear stress in the wire"), concat!("8·F_", $n, "·D / (π·d³) · K_W, with the Wahl factor")))
    };
}
const PRESSED: [(&str, Words, Words); 4] = [pressed!("1"), pressed!("2"), pressed!("3"), pressed!("4")];

fn stress(i: &In) -> Result<Vec<Out>, String> {
    let (sx, sy, txy, want) = (i.num("sx")?, i.num("sy")?, i.num("txy")?, i.size("want")?);
    // The yield strength of a listed steel goes by this thickness (the sheet reads it there). It is not in the formulas.
    i.size("t")?;
    let m = i.same_every_way("material")?;
    if sx == 0. && sy == 0. && txy == 0. {
        return Err("All three stresses are zero: there is no stress to check.".into());
    }
    // Mohr's circle: centre and radius, and the two principal stresses in the plane. Shigley, Mechanical Engineering
    // Design, eq. 3-13. The stress out of the plane is zero, so the third principal stress is 0.
    let c = (sx + sy) / 2.;
    let r = (((sx - sy) / 2.).powi(2) + txy * txy).sqrt();
    let (p1, p2) = (c + r, c - r);
    // Maximum shear theory: the largest of the three principal stresses less the smallest, 0 among them. Shigley eq. 5-3.
    let span = p1.max(0.) - p2.min(0.);
    // Distortion energy: Shigley eq. 5-15, plane stress.
    let vm = (sx * sx - sx * sy + sy * sy + 3. * txy * txy).sqrt();
    material_marks(i, &m);
    let marks = [("σ_x", sx, "normal stress in x"), ("σ_y", sy, "normal stress in y"), ("τ_xy", txy, "shear stress"), ("C", c, "centre of Mohr's circle"), ("R", r, "radius of Mohr's circle"), ("σ_1", p1, "largest principal stress in the plane"), ("σ_2", p2, "smallest principal stress in the plane"), ("σ_s", span, "largest minus smallest of σ_1, σ_2 and 0"), ("σ_v", vm, "von Mises stress")];
    marks.into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::PRESSURE, m));
    i.notes.borrow_mut().said.push("Plane stress: the stress out of the plane is taken as zero. Enter the stresses of one point, in the same axes, tension positive. The point has to be the worst one of the part: Statics does not know where the numbers came from.".into());
    i.miss("notch", "The stresses are used as entered. A hole, a fillet, a notch or a weld raises the stress there, and nothing here applies a concentration factor.");
    if !i.still() {
        i.miss("cycles", "A stress that comes and goes can break a part far below yield. This is a check against yield only.");
    }
    if !(MATERIALS.iter().any(|x| x.name == m.name) || m.name.starts_with("Steel S")) {
        i.miss("brittle", "Yield is the limit only for a ductile metal. A brittle material (cast iron, ceramic, glass) breaks at a lower stress by the Coulomb-Mohr or Rankine rule. Nothing here says that this material is ductile.".to_string());
    }
    Ok(vec![
        margin("yield", "Safety factor, yield (von Mises)", m.yields / vm, want, "n = S / σ_v, distortion energy"),
        margin("tresca", "Safety factor, yield (maximum shear, Tresca)", m.yields / span, want, "n = S / σ_s, maximum shear"),
        out("vm", "Von Mises stress", vm, Kind::PRESSURE, "σ_v = √(σ_x² − σ_x·σ_y + σ_y² + 3·τ_xy²)"),
        out("p1", "Principal stress, largest", p1, Kind::PRESSURE, "σ_1 = (σ_x + σ_y) / 2 + √(((σ_x − σ_y) / 2)² + τ_xy²)"),
        out("p2", "Principal stress, smallest", p2, Kind::PRESSURE, "σ_2 = (σ_x + σ_y) / 2 − √(((σ_x − σ_y) / 2)² + τ_xy²)"),
        out("tmax", "Largest shear stress", span / 2., Kind::PRESSURE, "τ_max = σ_s / 2, with the third principal stress 0"),
        out("centre", "Centre of Mohr's circle", c, Kind::PRESSURE, "C = (σ_x + σ_y) / 2"),
        out("radius", "Radius of Mohr's circle", r, Kind::PRESSURE, "R = √(((σ_x − σ_y) / 2)² + τ_xy²)"),
    ])
}

/// The throat of a fillet weld, the shortest way through it, is 0.707 of its leg (45 degree triangle). Shigley and Budynas,
/// Mechanical Engineering Design, 11th ed., ch. 9.
const THROAT: f64 = 0.707;

/// Smallest leg of a fillet weld by the thickest part that it joins, in mm: 1/8, 3/16, 1/4 and 5/16 in for parts up to 1/4,
/// 1/2, 3/4 in and thicker. AWS D1.1 table 5.8 as Shigley prints it, table 9-6. Not for a special structure.
fn leg_least(plate: f64) -> f64 {
    let t = plate / 25.4e-3;
    let inch = if t <= 0.25 + 1e-9 { 0.125 } else if t <= 0.5 + 1e-9 { 0.1875 } else if t <= 0.75 + 1e-9 { 0.25 } else { 0.3125 };
    inch * 25.4e-3
}

fn weld(i: &In) -> Result<Vec<Out>, String> {
    let (h, d, b, f, want) = (i.size("h")?, i.size("d")?, i.size("b")?, i.size("f")?, i.size("want")?);
    // The thickness is for the least leg alone, and the strength of the weld metal for the safety factor alone.
    let ((plate, no_plate), (su, no_su)) = (i.size_or("plate")?, i.size_or("su")?);
    // The sign of the distance does not matter: the moment turns one way or the other, the same weld corner is the worst.
    let lever = i.num("a")?.abs();
    // Two parallel welds of length d, b apart, with the load F in their plane, a from the middle of the pair. Shigley ch. 9:
    // direct shear on the throat area, and torsion about the centre of the group.
    let area = 2. * THROAT * h * d;
    let direct = f / area;
    // Unit polar moment of two lines d long, b apart: 2·(d·(b/2)² + d³/12) = d·(3·b² + d²) / 6. J = 0.707·h·Ju.
    let j = THROAT * h * d * (3. * b * b + d * d) / 6.;
    let turn = f * lever;
    let r = (b / 2.).hypot(d / 2.);
    let second = turn * r / j;
    // The corner where the two add: the part along the load is F/A + T·(b/2)/J, the part across it T·(d/2)/J.
    let cos = b / (2. * r);
    let shear = (direct * direct + 2. * direct * second * cos + second * second).sqrt();
    // Allowable shear on the throat of the weld metal, 0.30 of its tensile strength: Shigley table 9-4, AWS D1.1.
    let allow = 0.30 * su;
    let least = leg_least(plate);
    // A long weld loaded along its length carries most of the load at its ends. AISC 360-16 J2.2b, from memory: the whole length counts up
    // to 100 legs, then β = 1.2 − 0.002·d/h of it, and over 300 legs no more than 180 legs in all.
    let legs = d / h;
    let beta = if legs <= 100. * (1. + 1e-9) { 1. } else if legs <= 300. { 1.2 - 0.002 * legs } else { 180. / legs };
    if beta < 1. {
        i.mark("β", beta, Kind::NUMBER, "part of the length of a long weld that counts");
        i.notes.borrow_mut().said.push(format!("The welds are {} times as long as their leg. Over 100 times a weld that is loaded along its length does not carry evenly, so only {} of its strength is counted (AISC 360 J2.2b, from memory).", number(legs), number(beta)));
    }
    let marks = [("F", f, Kind::FORCE, "load"), ("h", h, L, "leg of each weld"), ("d", d, L, "length of each weld"), ("b", b, L, "distance between the two welds"), ("a", lever, L, "distance of the load from the middle of the two welds"), ("T", turn, Kind::MOMENT, "torque on the group"), ("A", area, Kind::AREA, "throat area of both welds"), ("J", j, Kind::INERTIA, "polar second moment of the throat area"), ("r", r, L, "distance from the middle to a weld end"), ("cosθ", cos, Kind::NUMBER, "angle between the two shears at that end"), ("τ_1", direct, Kind::PRESSURE, "direct shear on the throat"), ("τ_2", second, Kind::PRESSURE, "shear from the torque, at the weld end"), ("τ", shear, Kind::PRESSURE, "largest shear on the throat"), ("S_ut", su, Kind::PRESSURE, "tensile strength of the weld metal"), ("S_a", allow, Kind::PRESSURE, "allowable shear on the throat"), ("h_min", if no_plate.is_some() { f64::NAN } else { least }, L, "least leg for the thickest part")];
    marks.into_iter().filter(|m| !m.1.is_nan()).for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.notes.borrow_mut().said.push("Two parallel fillet welds, loaded in their own plane, by one force that is a distance from their middle. The load is taken to run along the length of the welds: no field gives its direction, so a load across the welds or out of their plane is not what was worked out. The welds are taken as lines, without their ends. The worst end of a weld is the one that is worked out.".into());
    if d < 4. * h {
        i.stop(&["strength", "shear", "direct", "turn"], "A weld shorter than 4 times its leg is not counted as a weld of that size (AWS D1.1). Make it longer or the leg smaller.".to_string());
    }
    if let Some(why) = &no_su {
        i.waits(&["strength"], "strength", "Weld throat shear", why);
    }
    if let Some(why) = &no_plate {
        i.waits(&["size"], "size", "Weld leg against the least size", why);
    }
    i.miss("base", "Only the throat of the weld was checked. The plate beside it can tear or shear along the line where it joins the weld, and nothing here looks at that.");
    i.miss("joint", "The strength of the weld metal is as entered. Whether the electrode matches the plate, and that the weld is sound, a drawing, a procedure and an inspection say. Statics does not.");
    if !i.still() {
        i.miss("cycles", "A weld that is loaded again and again breaks far below this limit, at its toe or its root. This is a check of a steady load only.");
    }
    let mut outs = vec![
        margin("strength", "Safety factor, weld throat shear", beta * allow / shear, want, if beta < 1. { "n = β·S_a / τ, S_a = 0.30·S_ut" } else { "n = S_a / τ, S_a = 0.30·S_ut" }),
        margin("size", "Weld leg against the least size", h / least, want.min(1.), "n = h / h_min, from the thickest part joined"),
        out("shear", "Largest throat shear stress", shear, Kind::PRESSURE, "τ = √(τ_1² + 2·τ_1·τ_2·cosθ + τ_2²)"),
        out("direct", "Direct shear on the throat", direct, Kind::PRESSURE, "τ_1 = F / A, A = 1.414·h·d"),
        out("turn", "Shear from the torque, at the weld end", second, Kind::PRESSURE, "τ_2 = T·r / J, J = 0.707·h·d·(3·b² + d²) / 6"),
        out("allow", "Allowable throat shear", allow, Kind::PRESSURE, "S_a = 0.30·S_ut"),
        out("least", "Least leg size for the thickest part", least, L, "h_min, 1/8, 3/16, 1/4 or 5/16 in by the thickness of the thickest part"),
    ];
    outs.retain(|o| !(no_su.is_some() && matches!(o.id, "strength" | "allow") || no_plate.is_some() && matches!(o.id, "size" | "least")));
    Ok(outs)
}

/// A temperature in degrees Celsius, as a number. A difference in kelvin is the same number, but a temperature typed in
/// degrees Fahrenheit or kelvin would be read as a difference and come out wrong, so it is refused.
fn celsius(i: &In, id: &str) -> Result<f64, String> {
    if (i.given)(id).contains(['F', 'K', 'k']) {
        return Err(format!("{}: type the temperature in °C. A temperature in °F or K is not read here.", i.raw(id).map_or("Temperature", |f| f.name)));
    }
    i.num(id)
}

/// Steady heat flow through a wall of up to three layers with a film of air on each side. Series of resistances: ISO 6946
/// (R_si and R_se, here as 1/h), and Incropera, Fundamentals of Heat and Mass Transfer, ch. 3, composite walls.
fn wall(i: &In) -> Result<Vec<Out>, String> {
    let (area, hi, ho) = (i.size("area")?, i.size("hi")?, i.size("ho")?);
    let (ti, to) = (celsius(i, "ti")?, celsius(i, "to")?);
    let mut layers = vec![(i.size("t1")?, i.size("k1")?)];
    for (n, (t, k)) in [(2usize, ("t2", "k2")), (3, ("t3", "k3"))] {
        match (i.may(t)?, i.may(k)?) {
            (None, None) => {}
            (Some(t), Some(k)) if layers.len() == n - 1 => layers.push((t, k)),
            (Some(_), Some(_)) => return Err("Layer 3 is given but layer 2 is empty. Fill the layers in order.".into()),
            _ => return Err(format!("Layer {n} needs both a thickness and a conductivity, or neither.")),
        }
    }
    let dt = ti - to;
    let (rin, rout) = (1. / hi, 1. / ho);
    let rlayer: Vec<f64> = layers.iter().map(|(t, k)| t / k).collect();
    let rt = rin + rlayer.iter().sum::<f64>() + rout;
    let u = 1. / rt;
    // The same flux q goes through every layer. Positive from the inside to the outside.
    let q = u * dt;
    let loss = (q * area).abs();
    let inside = ti - q * rin;
    let outside = to + q * rout;
    // The temperature after each layer, from the inside surface outwards.
    let mut faces = vec![];
    let mut at = inside;
    for r in rlayer.iter().take(layers.len() - 1) {
        at -= q * r;
        faces.push(at);
    }
    let mut marks = vec![("A", area, Kind::AREA, "area of the wall"), ("ΔT", dt.abs(), Kind::NUMBER, "difference between the two air temperatures, K"), ("T_i", ti, Kind::NUMBER, "inside air, °C"), ("T_o", to, Kind::NUMBER, "outside air, °C"), ("h_i", hi, Kind::NUMBER, "film coefficient, inside surface, W/m²·K"), ("h_o", ho, Kind::NUMBER, "film coefficient, outside surface, W/m²·K"), ("R_t", rt, Kind::NUMBER, "total resistance, m²·K/W"), ("U", u, Kind::NUMBER, "U-value, W/m²·K"), ("q", q, Kind::NUMBER, "heat flux, from the inside to the outside, W/m²"), ("T_si", inside, Kind::NUMBER, "inside surface, °C")];
    let names = [("t_1", "k_1", "T_1"), ("t_2", "k_2", "T_2"), ("t_3", "k_3", "")];
    let said = [("thickness of layer 1", "conductivity of layer 1, W/m·K", "temperature after layer 1, °C"), ("thickness of layer 2", "conductivity of layer 2, W/m·K", "temperature after layer 2, °C"), ("thickness of layer 3", "conductivity of layer 3, W/m·K", "")];
    for (n, (t, k)) in layers.iter().enumerate() {
        marks.push((names[n].0, *t, L, said[n].0));
        marks.push((names[n].1, *k, Kind::NUMBER, said[n].1));
        if let Some(f) = faces.get(n) {
            marks.push((names[n].2, *f, Kind::NUMBER, said[n].2));
        }
    }
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.notes.borrow_mut().said.push(format!("Steady heat flow, one way, through {} layer{} with a film of air on each side. {}. Layer 1 is the one on the inside.", layers.len(), if layers.len() > 1 { "s" } else { "" }, if dt >= 0. { "The heat goes from the inside to the outside" } else { "The outside is warmer: the heat goes from the outside to the inside" }));
    i.miss("bridges", "The wall is taken as the same everywhere. Studs, fixings, joints and gaps in the insulation let more heat through, and nothing here looks at them.");
    i.miss("wet", "Wet insulation conducts more, and moving air carries heat. A surface colder than the dew point of the room air gets wet. Nothing here looks at that.");
    i.miss("time", "The flow is steady. A wall that heats up or cools down, sun on it and wind at it, change both the loss and the surface temperatures.");
    let how_r = match layers.len() { 1 => "R_t = 1 / h_i + t_1 / k_1 + 1 / h_o", 2 => "R_t = 1 / h_i + t_1 / k_1 + t_2 / k_2 + 1 / h_o", _ => "R_t = 1 / h_i + t_1 / k_1 + t_2 / k_2 + t_3 / k_3 + 1 / h_o" };
    let mut outs = vec![
        out("loss", "Heat flow through the wall", loss, Kind::POWER, "Q = U·A·ΔT"),
        out("u", "U-value of the wall", u, Kind::TRANSFER, "U = 1 / R_t"),
        out("flux", "Heat flux, positive from the inside to the outside, W/m²", q, Kind::NUMBER, "q = U·(T_i − T_o)"),
        out("rtot", "Total thermal resistance, m²·K/W", rt, Kind::NUMBER, how_r),
        out("inside", "Inside surface temperature, °C", inside, Kind::NUMBER, "T_si = T_i − q / h_i"),
        out("outside", "Outside surface temperature, °C", outside, Kind::NUMBER, "T_so = T_o + q / h_o"),
    ];
    for (n, f) in faces.iter().enumerate() {
        let (id, how) = if n == 0 { ("face1", "T = T_si − q·t_1 / k_1") } else { ("face2", "T = T_1 − q·t_2 / k_2") };
        outs.push(out(id, format!("Temperature between layer {} and layer {}, °C", n + 1, n + 2), *f, Kind::NUMBER, how));
    }
    Ok(outs)
}

/// How much more force a press needs than µ·p·π·d·L. Joint J5 of "Applied Sciences" 2021, 11, 11428, read at
/// mdpi.com/2076-3417/11/23/11428: shaft 8.017 mm, bore 8.005, hub 20, pressed 15 mm deep, E 200 GPa, µ 0.1. Its finite element
/// model needs 6437 N (table 4), and the formula here gives 4746 N: 36 % more. One test, so it is room and no rule.
const PRESSES: f64 = 0.36;

/// Press fit of a shaft in a hub, both of the material of the sheet. A thick-walled cylinder under a pressure on its bore
/// and another on its outside: Lamé's solution, as Shigley and Budynas print it in Mechanical Engineering Design, ch. 7
/// (stress and pressure in a press fit), and Timoshenko and Goodier, Theory of Elasticity, art. 28. With the same E and ν
/// on both parts, ν cancels, and in diameters the pressure is p = E·δ / (d·(k_h + k_s)) for a diametral interference δ,
/// k_h = (D² + d²) / (D² − d²) for the hub and k_s = (d² + d_i²) / (d² − d_i²) for the shaft (1 when it is solid).
fn press(i: &In) -> Result<Vec<Out>, String> {
    let (d, l, od, dd, want) = (i.size("d")?, i.size("l")?, i.size("od")?, i.size("dd")?, i.size("want")?);
    // Only what holds the fit needs its friction. The pressure and the stresses do without it.
    let (mu, no_mu) = i.size_or("mu")?;
    let di = i.may("di")?.unwrap_or(0.);
    // A tolerance gives a range. The fit holds by the smallest interference, and is stressed and pressed in by the largest.
    let (most, rub) = (i.may("dx")?, i.may("mup")?);
    if most.is_some_and(|x| x < dd) {
        return Err("The largest interference is smaller than the interference on the diameter. Enter the smallest one first.".into());
    }
    let range = most.filter(|x| *x > dd);
    let (torque, pull) = (i.may("tq")?, i.may("ax")?);
    let m = i.same_every_way("material")?;
    if od <= d {
        return Err("The outside diameter of the hub has to be larger than the diameter of the shaft.".into());
    }
    if di >= d {
        return Err("The bore of a hollow shaft has to be smaller than its diameter.".into());
    }
    if mu > 1. || rub.is_some_and(|m| m > 1.) {
        return Err("A coefficient of friction above 1 is not for a fit of metal. Enter the one of your source.".into());
    }
    let kh = (od * od + d * d) / (od * od - d * d);
    let ks = (d * d + di * di) / (d * d - di * di);
    let p = m.e * dd / (d * (kh + ks));
    let px = p * range.map_or(1., |x| x / dd);
    let hoop = px * kh;
    // Von Mises with the radial stress -p and the hoop stress of the part: the hub bore is in tension, the shaft in compression.
    // A hollow shaft is worst at its bore, where the radial stress is 0 and the hoop stress -2·p·d² / (d² − d_i²); a solid one is -p every way.
    let hub = px * (kh * kh + kh + 1.).sqrt();
    let shaft = if di > 0. { 2. * px * d * d / (d * d - di * di) } else { px };
    let worst = hub.max(shaft);
    let safe = m.yields / worst;
    // The friction that holds the fit: a force along the shaft, and a torque about it. Shigley, ch. 7.
    let hold = mu * p * PI * d * l;
    let cap = hold * d / 2.;
    // The torque as a force round the surface of the shaft, at right angles to the force along it.
    let load = pull.unwrap_or(0.).hypot(2. * torque.unwrap_or(0.) / d);
    // The shaft carries the torque and the force itself, beside the hub, and still has the pressure of the fit there. The force can pull or push.
    if torque.is_some() || pull.is_some() {
        let twist = 16. * torque.unwrap_or(0.) / (PI * d.powi(3) * (1. - (di / d).powi(4)));
        let along = pull.unwrap_or(0.) / (PI * (d * d - di * di) / 4.);
        let mises = |radial: f64, hoop: f64, along: f64, tau: f64| (((radial - hoop).powi(2) + (hoop - along).powi(2) + (along - radial).powi(2)) / 2. + 3. * tau * tau).sqrt();
        let outside = mises(-px, -px * ks, along, twist).max(mises(-px, -px * ks, -along, twist));
        let bore = if di > 0. { mises(0., -px * (1. + ks), along, twist * di / d).max(mises(0., -px * (1. + ks), -along, twist * di / d)) } else { 0. };
        let full = outside.max(bore);
        let why = format!("The torque and the force along the shaft stress the shaft itself, which is not in this value. With the pressure of the fit its von Mises stress is {}.", write(full, Kind::PRESSURE));
        i.doubt("yield", loses((full / worst - 1.).max(0.)), why.clone());
        i.doubt("shaft", (full / shaft - 1.).max(0.), why);
        // Past yield under these loads the elastic pressure is gone, and with it what is worked out from it, as when the pressure alone yields a part (below).
        // Slip and pressure keep their number, so that a limit they do not meet stays a FAIL. The pressing force stays: the shaft is pressed in before
        // the loads are on it, and the pressure alone is below yield then.
        if full > m.yields && safe >= 1. {
            let loads = match (torque, pull) { (Some(_), None) => "The torque brings", (None, _) => "The force along the shaft brings", _ => "The torque and the force along the shaft bring" };
            let past = format!("{loads} the shaft above yield: with the pressure of the fit its von Mises stress is {} against {}. The elastic pressure that holds the fit is not there then. Lower the load, or use a larger shaft or a stronger material.", write(full, Kind::PRESSURE), write(m.yields, Kind::PRESSURE));
            i.stop(&["hoop", "torque", "axial", "held"], format!("{past} The contact pressure and the safety factor for slip are shown as calculated without yield. They can fail a limit and cannot pass one."));
            i.notes.borrow_mut().unknown.push((&["slip", "pressure"], past));
        }
    }
    material_marks(i, &m);
    range.inspect(|x| (i.mark("δ_x", *x, L, "largest interference on the diameter"), i.mark("p_x", px, Kind::PRESSURE, "contact pressure at the largest interference")).1);
    let marks = [("d", d, L, "diameter of the fit"), ("L", l, L, "length of the fit"), ("D", od, L, "outside diameter of the hub"), ("d_i", di, L, "bore of the shaft, 0 when it is solid"), ("δ", dd, L, "interference on the diameter"), ("µ", mu, Kind::NUMBER, "coefficient of friction"), ("k_h", kh, Kind::NUMBER, "hoop factor of the hub"), ("k_s", ks, Kind::NUMBER, "hoop factor of the shaft"), ("p", p, Kind::PRESSURE, "contact pressure"), ("σ_t", hoop, Kind::PRESSURE, "hoop stress in the bore of the hub"), ("σ_h", hub, Kind::PRESSURE, "von Mises stress in the bore of the hub"), ("σ_s", shaft, Kind::PRESSURE, "von Mises stress in the shaft, at its bore when hollow"), ("σ_w", worst, Kind::PRESSURE, "the larger of the two"), ("F_c", hold, Kind::FORCE, "force along the shaft that makes the fit slip"), ("T", torque.unwrap_or(0.), Kind::MOMENT, "torque on the fit"), ("F", pull.unwrap_or(0.), Kind::FORCE, "force along the shaft")];
    marks.into_iter().filter(|m| !m.1.is_nan()).for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    if let Some(why) = &no_mu {
        i.waits(&["slip", "torque", "axial"], "slip", "Slip of the fit", why);
    }
    i.notes.borrow_mut().said.push("A shaft pressed into a hub, both of the material of the sheet, in the elastic range, with the pressure the same along the whole fit. The interference is the one on the diameter, after pressing.".into());
    if range.is_some() {
        i.notes.borrow_mut().said.push("The stresses, the pressure and the pressing force are for the largest interference. The torque and the force at which the fit slips are for the smallest.".into());
    } else {
        i.notes.borrow_mut().said.push("One interference was entered for everything. With tolerances the largest one stresses the hub, and the smallest one holds: enter both.".into());
    }
    if safe < 1. {
        i.stop(&["pressure", "hoop", "torque", "axial", "slip", "push"], format!("The stress is above yield: {} against {}. The elastic solution is valid only below yield. Take less interference.", write(worst, Kind::PRESSURE), write(m.yields, Kind::PRESSURE)));
    }
    i.miss("rough", "Pressing flattens the peaks of both surfaces and takes part of the interference away, so the real pressure is less than here, and the fit can hold less. Nothing here looks at it.");
    i.miss("ends", "The pressure is not even along the fit: it is higher at the ends of the hub, where a crack can start from fretting. Nothing here looks at the ends.");
    if !i.still() {
        i.miss("cycles", "A fit that is loaded again and again, or bent while it turns, wears and cracks at the ends of the hub far below yield. This is a check of a steady load only.");
    }
    let mut outs = vec![margin("yield", "Safety factor, yield (the weaker of hub and shaft)", safe, want, "n = S / σ_w, σ_w is the larger of σ_h and σ_s")];
    if torque.is_some() || pull.is_some() {
        outs.push(margin("slip", "Safety factor, slip of the fit", hold / load, want, "n = F_c / √(F² + (2·T / d)²)"));
    }
    if let Some(rub) = rub {
        i.mark("µ_p", rub, Kind::NUMBER, "highest coefficient of friction while it is pressed in");
        outs.push(out("push", "Largest force to press the shaft in", rub * px * PI * d * l, Kind::FORCE, if range.is_some() { "F_p = µ_p·p_x·π·d·L, at the end of the stroke" } else { "F_p = µ_p·p·π·d·L, at the end of the stroke" }));
        i.doubt("push", PRESSES, format!("In a published test of an 8 mm shaft a finite element model needed {} % more force to press it in than this formula gives (Applied Sciences 2021, 11, 11428, table 4).", number(PRESSES * 100.)));
        if rub < mu {
            i.stop(&["push"], "The friction while it is pressed in is lower than the friction that holds the fit. The force needs the highest friction that can come up.".into());
        }
    }
    let x = range.is_some();
    outs.extend([
        out("pressure", "Contact pressure of the fit", px, Kind::PRESSURE, if x { "p_x = E·δ_x / (d·(k_h + k_s)), Lamé, at the largest interference" } else { "p = E·δ / (d·(k_h + k_s)), Lamé" }),
        out("hoop", "Hoop stress in the bore of the hub", hoop, Kind::PRESSURE, if x { "σ_t = p_x·k_h, k_h = (D² + d²) / (D² − d²)" } else { "σ_t = p·k_h, k_h = (D² + d²) / (D² − d²)" }),
        out("hub", "Von Mises stress in the bore of the hub", hub, Kind::PRESSURE, if x { "σ_h = p_x·√(k_h² + k_h + 1)" } else { "σ_h = p·√(k_h² + k_h + 1)" }),
        out("shaft", "Von Mises stress in the shaft", shaft, Kind::PRESSURE, match (di > 0., x) {
            (true, false) => "σ_s = 2·p·d² / (d² − d_i²), at the bore of a hollow shaft",
            (true, true) => "σ_s = 2·p_x·d² / (d² − d_i²), at the bore of a hollow shaft",
            (false, false) => "σ_s = p, for a solid shaft",
            (false, true) => "σ_s = p_x, for a solid shaft",
        }),
        out("torque", "Torque that makes the fit slip", cap, Kind::MOMENT, "T_c = µ·p·π·d²·L / 2"),
        out("axial", "Force along the shaft that makes the fit slip", hold, Kind::FORCE, "F_c = µ·p·π·d·L"),
    ]);
    if x {
        outs.push(out("held", "Contact pressure at the smallest interference", p, Kind::PRESSURE, "p = E·δ / (d·(k_h + k_s)), Lamé"));
    }
    outs.retain(|o| no_mu.is_none() || !matches!(o.id, "slip" | "torque" | "axial"));
    Ok(outs)
}

/// How long a thread is counted, in diameters. The first threads carry most of the load, and more length adds less and less.
/// No standard that was read gives the bound: 1.5 is the choice of Statics.
const COUNTED: f64 = 1.5;
/// Von Mises: a ductile metal shears at 1/√3 of the stress at which it fails in tension.
const SHEARS: f64 = 0.577;

/// The next number of the series R40, in which the tolerances of ISO 965-1 stand. Rounded up only, in µm.
fn r40(v: f64) -> f64 {
    const R40: [f64; 41] = [100., 106., 112., 118., 125., 132., 140., 150., 160., 170., 180., 190., 200., 212., 224., 236., 250., 265., 280., 300., 315., 335., 355., 375., 400., 425., 450., 475., 500., 530., 560., 600., 630., 670., 710., 750., 800., 850., 900., 950., 1000.];
    let ten = 10f64.powf((v / 100.).log10().floor());
    R40.iter().map(|r| r * ten).find(|r| *r >= v * (1. - 1e-9)).unwrap_or(v)
}

/// The sizes at which the least thread is left to shear, for a 6g screw in a 6H hole, from its diameter and pitch in m: the
/// least major and the least pitch diameter of the screw, the largest minor and the largest pitch diameter of the hole.
///
/// The basic profile is that of ISO 68-1: H = 0.866025·p, d2 = d − 0.75·H, D1 = d − 1.25·H. The tolerances are the formulas of
/// ISO 965-1 for grade 6, in µm with sizes in mm, rounded up to R40. The standard rounds to the nearest, so a tolerance here is
/// never less than its own. Held against ISO 965-2:1998, tables 1 and 2, for M1.6 to M24: tests/tapped_hole.rs.
pub fn limits_of_size(d: f64, p: f64) -> [f64; 4] {
    let (dm, pm) = (d * 1e3, p * 1e3);
    // The geometric mean of the range of diameters that the standard puts this one in.
    const RANGES: [f64; 6] = [1.4, 2.8, 5.6, 11.2, 22.4, 45.];
    let at = RANGES.iter().position(|r| dm <= *r).unwrap_or(RANGES.len() - 1).max(1);
    let mean = (RANGES[at - 1] * RANGES[at]).sqrt();
    // Fundamental deviation g of the screw: es = −(15 + 11·P).
    let es = 15. + 11. * pm;
    // Major diameter of the screw: Td(6) = 180·P^(2/3) − 3.15/√P.
    let td = r40(180. * pm.powf(2. / 3.) - 3.15 / pm.sqrt());
    // Pitch diameter of the screw: Td2(6) = 90·P^0.4·d^0.1. Of the hole: TD2(6) = 1.32·Td2(6).
    let half = 90. * pm.powf(0.4) * mean.powf(0.1);
    let (td2, tdd2) = (r40(half), r40(1.32 * half));
    // Minor diameter of the hole: TD1(6) = 230·P^0.7 from a pitch of 1 mm on, and 433·P − 190·P^1.22 below it.
    let tdd1 = r40(if pm >= 1. { 230. * pm.powf(0.7) } else { 433. * pm - 190. * pm.powf(1.22) });
    let h = 3f64.sqrt() / 2. * p;
    let (d2, d1) = (d - 0.75 * h, d - 1.25 * h);
    [d - (es + td) * 1e-6, d2 - (es + td2) * 1e-6, d1 + tdd1 * 1e-6, d2 + tdd2 * 1e-6]
}

/// The least tensile strength of a listed class, and how much stronger its strongest screw may be. ISO 898-1:2013, table 3:
/// the strength in row 1, and the highest over the lowest Vickers hardness in row 10, as strength goes about by hardness.
/// The standard sets no highest strength from 4.6 to 12.9, and nobody read one for stainless steel. A2-70 and A4-80 have
/// their strength in their name, a tenth of it in MPa.
fn breaks_at(class: &str, d: f64) -> Option<(f64, Option<f64>)> {
    Some(match class {
        "4.6" => (400e6, Some(220. / 120.)),
        "8.8" if d > 0.016 => (830e6, Some(335. / 255.)),
        "8.8" => (800e6, Some(320. / 250.)),
        "10.9" => (1040e6, Some(380. / 320.)),
        "12.9" => (1220e6, Some(435. / 385.)),
        "A2-70" => (700e6, None),
        "A4-80" => (800e6, None),
        _ => return None,
    })
}

/// The areas of a thread that shear over the length `l`: that of the screw and that of the metal round it. The formulas stand at `tap`.
fn cut(l: f64, p: f64, [ds, es, kn, en]: [f64; 4]) -> (f64, f64) {
    (PI * l * kn * (0.5 + 0.57735 * (es - kn) / p), PI * l * ds * (0.5 + 0.57735 * (ds - en) / p))
}

/// A screw in a tapped hole of metal. Three things can break: the screw in tension, its thread, and the thread of the
/// hole. The areas that shear are those of FED-STD-H28/2B, as Machinery's Handbook prints them too, with n = 1/p:
/// A_s = π·n·L·K_n·(1/(2·n) + 0.57735·(E_s − K_n)) for the screw and A_n = π·n·L·D_s·(1/(2·n) + 0.57735·(D_s − E_n)) for the
/// hole. Shigley and Budynas, ch. 8, has the same three ways to fail.
fn tap(i: &In) -> Result<Vec<Out>, String> {
    let picked = listed(i.pick("thread"));
    let (d, p) = match &picked {
        Some(t) => (t.d, t.p),
        None => (i.size("own_d")?, i.size("own_p")?),
    };
    if let Some(name) = threads::inch_like(d, p).filter(|_| picked.is_none()) {
        return Err(format!("This diameter and pitch are {name}, an inch thread. Select it in the list: its limits of size are not those of a metric thread."));
    }
    let inch = picked.is_some_and(|t| t.inch);
    if !(1.6e-3 - 1e-9..=39e-3 + 1e-9).contains(&d) { return Err("The nominal diameter must be from 1.6 to 39 mm. The property classes of ISO 898-1 end there.".into()) }
    if p < 0.2e-3 - 1e-9 || p > d / 4. + 1e-9 { return Err(format!("A pitch of {} does not fit a diameter of {}. A metric thread has a pitch of at least 0.2 mm and at most a quarter of the diameter.", write(p, L), write(d, L))) }
    let (proof, su, stronger) = match threads::strength(i, d)? {
        Some(s) => {
            i.notes.borrow_mut().said.extend(s.told());
            (s.proof, s.tensile, s.stronger)
        }
        None => (i.size("own_proof")?, i.size("own_su")?, None),
    };
    if su < proof { return Err("The tensile strength of the screw cannot be lower than its proof strength.".into()) }
    if !(200e6..=2500e6).contains(&su) { return Err(format!("A tensile strength of {} is outside the range for metal screws, 200 to 2500 MPa. Check the unit.", write(su, Kind::PRESSURE))) }
    let m = i.same_every_way("material")?;
    if m.e < 10e9 { return Err("This calculation is for a hole in metal, with an elastic modulus of 10 GPa or more. For plastic use \"Screw or insert in plastic\".".into()) }
    let sh = i.size("su")?;
    if sh < m.yields { return Err("The tensile strength of the tapped part cannot be lower than its yield strength.".into()) }
    // Maraging steel, the strongest for its stiffness, reaches about an eightieth.
    if sh > m.e / 50. { return Err(format!("A tensile strength of {} is too high for a metal with an elastic modulus of {}. Check both units.", write(sh, Kind::PRESSURE), write(m.e, Kind::PRESSURE))) }
    let (le, long, load, want) = (i.size("le")?, i.may("ls")?, i.may("load")?, i.size("want")?);
    if le < p { return Err("The engaged length is shorter than one pitch, so not one full thread holds.".into()) }
    if le > 3. * d * (1. + 1e-9) { return Err(format!("The engaged length is more than 3 times the diameter. Check it. Only {} is counted in any case.", write(COUNTED * d, L))) }
    if long.is_some_and(|l| le > l) { return Err("The engaged length is longer than the screw.".into()) }
    let l = le.min(COUNTED * d);
    let (limits, a, ah) = match &picked { Some(t) => (t.limits(), t.area(), t.how()), None => (limits_of_size(d, p), PI / 4. * (d - 0.9382 * p).powi(2), "A = π / 4·(d − 0.9382·p)², per ISO 898-1") };
    let [ds, es, kn, en] = limits;
    let classes = if inch { ["least major diameter of the screw, 2A", "least pitch diameter of the screw, 2A", "largest minor diameter of the hole, 2B", "largest pitch diameter of the hole, 2B"] } else { ["least major diameter of the screw, 6g", "least pitch diameter of the screw, 6g", "largest minor diameter of the hole, 6H", "largest pitch diameter of the hole, 6H"] };
    let (cut_s, cut_n) = cut(l, p, [ds, es, kn, en]);
    let (ft, fs, fh) = (su * a, SHEARS * su * cut_s, SHEARS * sh * cut_n);
    let (thread, least) = (fs.min(fh), ft.min(fs).min(fh));
    // The strongest screw of the class takes its own thread with it, and not the hole.
    let r = stronger.unwrap_or(1.);
    let marks = [("d", d, L, "nominal diameter"), ("p", p, L, "thread pitch"), ("L", l, L, "engaged length that is counted"), ("D_s", ds, L, classes[0]), ("E_s", es, L, classes[1]), ("K_n", kn, L, classes[2]), ("E_n", en, L, classes[3]), ("A", a, Kind::AREA, "tensile stress area of the screw"), ("A_s", cut_s, Kind::AREA, "area of the thread of the screw that shears"), ("A_n", cut_n, Kind::AREA, "area of the thread of the hole that shears"), ("S_u", su, Kind::PRESSURE, "least tensile strength of the screw"), ("S_h", sh, Kind::PRESSURE, "tensile strength of the tapped part"), ("F_t", ft, Kind::FORCE, "load that breaks the screw"), ("F_s", fs, Kind::FORCE, "load that strips the thread of the screw"), ("F_h", fh, Kind::FORCE, "load that strips the thread of the hole"), ("F_w", thread, Kind::FORCE, "the lower one of the two threads"), ("F_b", least, Kind::FORCE, "the lowest one of the three")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let ductile = i.pick("ductile") == 1;
    let mut say = vec![];
    if ductile {
        let what = if least == ft { "The screw breaks first" } else if least == fh { "The thread of the hole strips first" } else { "The thread of the screw strips first" };
        say.push(format!("{what}, at {}, with the screw at its least strength.", write(least, Kind::FORCE)));
        if l * ft / thread > COUNTED * d * (1. + 1e-9) {
            say.push(format!("No engagement that is counted ({} at most) lets this screw break before a thread strips. Use a stronger part, or a larger screw of a lower class.", write(COUNTED * d, L)));
        }
    } else {
        i.stop(&["holds", "first", "hole", "least", "need", "need_most"], if i.pick("ductile") == 2 { "The metal of the hole is brittle. The shear strength used here, 0.577 of the tensile strength, is valid only for a ductile metal, and a brittle thread can crack one turn after the other.".into() } else { "Say whether the metal of the hole is ductile. The shear strength used here, 0.577 of the tensile strength, is valid only for a ductile metal.".into() });
    }
    if le > l * (1. + 1e-9) {
        say.push(format!("Of the engaged length of {}, {} is not counted.", write(le, L), write(le - l, L)));
    }
    say.push("At most 1.5 diameters of engagement are counted. The first threads carry most of the load, so more length adds little. That bound is a choice of Statics and stands in no standard that was read.".into());
    say.push(format!("The shear strength of both threads is 0.577 (von Mises) of their tensile strength, for a thread that strips once under a static load. The screw has tolerance {} and the hole {}, both at their worst limits.", if inch { "2A" } else { "6g" }, if inch { "2B" } else { "6H" }));
    if long.is_none() {
        say.push("No length of the screw was entered, so the engaged length was not compared with it.".into());
    }
    i.notes.borrow_mut().said.extend(say);
    if let Some(f) = load {
        i.mark("F", f, Kind::FORCE, "tensile load in the screw");
        // What stretches or shears for good at this load is no pass, also when it does not break.
        let bound = [(proof * a, "the proof load of the screw"), (SHEARS * proof * cut_s, "the load at which the thread of the screw yields"), (SHEARS * m.yields * cut_n, "the load at which the thread of the hole yields")];
        if let Some((v, what)) = bound.into_iter().filter(|b| f > b.0).min_by(|a, b| a.0.total_cmp(&b.0)) {
            i.notes.borrow_mut().unknown.push((&["holds"], format!("The load of {} is above {what}, {}. Nothing breaks yet, but it is stretched for good.", write(f, Kind::FORCE), write(v, Kind::FORCE))));
        }
    }
    let first = thread / ft;
    match stronger {
        Some(r) => {
            i.mark("r", r, Kind::NUMBER, "strongest screw of the class against the weakest");
            i.doubt("first", 1. - fs.min(fh / r) / ft / first, format!("A screw of this class may be up to {} times as strong as its least strength, by the hardness that {} allows. The hole does not get stronger with it.", number(r), if threads::strength(i, d)?.is_some_and(|s| s.inch) { "the standard of its grade" } else { "ISO 898-1" }));
        }
        None => i.notes.borrow_mut().unknown.push((&["first"], "The screw may be stronger than this strength, and nobody said by how much. The hole can then strip before it. Compare with the highest strength in the certificate of the screw.".into())),
    }
    i.miss("ends", "The engaged length must be full threads only. Leave out the countersink, the point of the screw and the last threads of the tap. Nothing here looks at the hole.");
    i.miss("wall", "A thin wall round the hole widens under the load, and threads bend. Both let the thread strip at a lower load than calculated. Nothing here looks at them.");
    if !i.still() {
        i.miss("cycles", "Under a cyclic load a screw breaks by fatigue in its first engaged thread, far below these loads. This is a check of a static load only.");
    }
    let mut outs = vec![margin("first", RATIO, first, 1., "F_w / F_t, F_w is the lower one of F_s and F_h")];
    if let Some(f) = load {
        outs.insert(0, margin("holds", HOLDS, least / f, want, "n = F_b / F, F_b is the lowest one of F_t, F_s and F_h"));
    }
    outs.extend([
        out("least", "Load at which the first of the three breaks", least, Kind::FORCE, if least == ft { "F_b = F_t, the screw breaks" } else if least == fh { "F_b = F_h, the thread of the hole strips" } else { "F_b = F_s, the thread of the screw strips" }),
        out("tension", "Load that breaks the screw in tension", ft, Kind::FORCE, "F_t = S_u·A"),
        out("screw", "Load that strips the thread of the screw", fs, Kind::FORCE, "F_s = 0.577·S_u·A_s"),
        out("hole", "Load that strips the thread of the hole", fh, Kind::FORCE, "F_h = 0.577·S_h·A_n"),
        out("need", "Engagement from which the screw breaks first", l * ft / thread, L, "L·F_t / F_w, for a screw at its least strength"),
    ]);
    if stronger.is_some() {
        let (own, hole) = (l * ft / fs, l * r * ft / fh);
        outs.push(out("need_most", "The same, for the strongest screw of its class", own.max(hole), L, if hole >= own { "L·r·F_t / F_h" } else { "L·F_t / F_s" }));
    }
    outs.extend([
        out("area", "Tensile stress area", a, Kind::AREA, ah),
        out("area_s", "Area of the thread of the screw that shears", cut_s, Kind::AREA, "A_s = π·L·K_n·(0.5 + 0.57735·(E_s − K_n) / p)"),
        out("area_n", "Area of the thread of the hole that shears", cut_n, Kind::AREA, "A_n = π·L·D_s·(0.5 + 0.57735·(D_s − E_n) / p)"),
    ]);
    Ok(outs)
}

/// The names of the two results that a sheet holds against a limit.
pub const HOLDS: &str = "Safety factor, load against the first thing that breaks";
pub const RATIO: &str = "Stripping load / breaking load of the screw (1 or more: the screw breaks first)";

/// What ends with the life of a bearing when ISO 281 does not hold. The static check goes on.
const LIFE: &[&str] = &["needs", "life", "rating"];

/// The loads of a bearing, radial and axial, become one: P = X·Fr + Y·Fa for its life, and P0 = X0·Fr + Y0·Fa against C0. Both
/// are at least Fr. X, Y, X0 and Y0 are data of the catalog, so the person types them. The life after ISO 281: JTEKT, bearing
/// knowledge, 5-7000, examples 2 and 3 (a catalog takes X and Y only over its e, and X = 1, Y = 0 under it). The static load:
/// NSK Technical Report E728, page 60, equations 1, 2 and 4, table 2 (X0 and Y0) and table 1 (the least C0 / P0): 1 for balls
/// and 1.5 for rollers as a standard, 1.5 and 2 with shocks, 2 and 3 to run quietly.
/// nsk.com/content/dam/nsk/common/catalogs/ctrgPdf/bearings/e728.pdf
fn bearing(i: &In) -> Result<Vec<Out>, String> {
    let (c, n, hours) = (i.size("c")?, i.size("turns")?, i.size("hours")?);
    let c0 = i.may("c0")?;
    let (mut outs, mut how) = (vec![], "");
    let p = if i.pick("by") == 0 {
        i.miss("axial", "An axial load must be converted to P with the factors from the manufacturer. P was used as entered.");
        i.size("p")?
    } else {
        let want = i.size("want")?;
        let fr = i.nothing_or_more("fr")?.ok_or("Radial load: enter it, or 0 when there is none.")?;
        let fa = i.nothing_or_more("fa")?;
        let push = fa.unwrap_or(0.);
        if fr == 0. && push == 0. { return Err("The radial and the axial load are both zero, so there is nothing to check.".into()) }
        let two = |x: &str, y: &str| -> Result<Option<(f64, f64)>, String> { Ok(i.nothing_or_more(x)?.zip(i.nothing_or_more(y)?)) };
        let (xy, xy0) = (two("x", "y")?, two("x0", "y0")?);
        [("F_r", fr, "radial load"), ("F_a", push, "axial load")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::FORCE, m));
        if let Some((x, y)) = xy {
            [("X", x, "radial load factor, from the catalog"), ("Y", y, "axial load factor, from the catalog")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::NUMBER, m));
        }
        let p = match xy {
            None if push > 0. => return Err("Enter X and Y from the catalog. The axial load counts by them, and they go by the bearing, Fa / C0 and Fa / Fr.".into()),
            Some((x, y)) if x * fr + y * push > fr => { how = "P = X·F_r + Y·F_a"; x * fr + y * push }
            _ => { how = "P = F_r, P is at least the radial load"; fr }
        };
        match (fa, xy) {
            (Some(_), Some((x, y))) => i.notes.borrow_mut().said.push(format!("The axial load was taken with X = {} and Y = {}, as entered. They are values of the catalog for this bearing at this Fa / C0 and Fa / Fr. Statics cannot check them.", number(x), number(y))),
            (None, _) => i.miss("axial", "No axial load was entered. P is the radial load alone."),
            _ => i.miss("axial", "The axial load was entered as 0, without X and Y. P is the radial load alone."),
        }
        let p0 = match xy0 {
            _ if push == 0. => Some((fr, "P_0 = F_r, there is no axial load")),
            Some((x, y)) => {
                [("X_0", x, "static radial load factor, from the catalog"), ("Y_0", y, "static axial load factor, from the catalog")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::NUMBER, m));
                Some(if x * fr + y * push > fr { (x * fr + y * push, "P_0 = X_0·F_r + Y_0·F_a") } else { (fr, "P_0 = F_r, P_0 is at least the radial load") })
            }
            None => None,
        };
        if let Some((p0, how)) = p0 {
            if p0 == 0. { return Err("The static load comes to zero with this X0 and Y0. Check them in the catalog.".into()) }
            i.mark("P_0", p0, Kind::FORCE, "equivalent static load");
            outs.push(out("p0", "Equivalent static load, P0", p0, Kind::FORCE, how));
        }
        match (c0, p0) {
            (Some(c0), Some((p0, _))) => {
                i.mark("C_0", c0, Kind::FORCE, "basic static load rating");
                outs.insert(0, margin("static", "Static safety factor, C0 / P0", c0 / p0, want, "s_0 = C_0 / P_0"));
                i.miss("static", format!("The static safety factor is {}. No limit was set for it.", number(c0 / p0)));
                i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "static").for_each(|m| m.worked = true);
                if p0 > c0 {
                    i.stop(LIFE, "The equivalent static load P0 is above the static load rating C0. The ISO 281 life is not valid there.".into());
                }
            }
            (Some(_), None) => i.miss("static", "The static load was not checked. Enter X0 and Y0 from the catalog: the axial load counts by them."),
            _ => {}
        }
        p
    };
    if p == 0. { return Err("The equivalent load comes to zero with this X and Y. Check them in the catalog.".into()) }
    let e = if i.pick("type") == 0 { 3. } else { 10. / 3. };
    let life = (c / p).powf(e) * 1e6 / n;
    let marks = [("C", c, Kind::FORCE, "basic dynamic load rating"), ("P", p, Kind::FORCE, "equivalent dynamic load"), ("n", n, Kind::RATE, "speed"), ("a", e, Kind::NUMBER, "3 for balls, 10/3 for rollers"), ("L10", life, Kind::TIME, "basic rating life, reached by 90 % of bearings"), ("t", hours, Kind::TIME, "required life")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    match c0 {
        None => i.miss("static", "No static load rating C0 was entered, so the static load was not checked. The rating life is not valid above C0."),
        Some(c0) if p > c0 => i.stop(LIFE, "The load is above the static load rating C0. The ISO 281 life is not valid there.".into()),
        _ => {}
    }
    i.miss("grease", "Contamination, poor lubrication or a speed above the manufacturer's limit can end a bearing long before this life.");
    if p > c / 2. {
        i.stop(LIFE, "The load is above half of the dynamic load rating C. The ISO 281 life is not valid there.".into());
    }
    let mut all = vec![
        margin("needs", "Rating life / required life", life / hours, 1., "L10 / t"),
        out("life", "Basic rating life, L10h", life, Kind::TIME, "L10 = (C / P)^a·10⁶ / n, per ISO 281"),
        out("rating", "Required dynamic load rating, C", p * (hours * n / 1e6).powf(1. / e), Kind::FORCE, "C = P·(t·n / 10⁶)^(1 / a)"),
    ];
    if !how.is_empty() {
        all.push(out("p", "Equivalent dynamic load, P", p, Kind::FORCE, how));
    }
    all.extend(outs);
    Ok(all)
}

const OWN_E: Field = num_when("material_e", "Elastic modulus E", Kind::PRESSURE, "GPa", "", ("material", TYPED));
const OWN_S: Field = num_when("material_s", "Yield strength", Kind::PRESSURE, "MPa", "", ("material", TYPED));
const OWN_RHO: Field = num_when("material_rho", "Density", Kind::DENSITY, "g/cm³", "", ("material", TYPED));
const OWN_NU: Field = num_when("material_nu", "Poisson's ratio", Kind::NUMBER, "", "", ("material", TYPED));
const OWN_SAME: Field = Field { id: "material_same", name: "Is it isotropic?", ask: Ask::Choice(&["Yes", "No: fibers, a weave or printed layers"]), when: Some(("material", TYPED)) };
/// The boxes of a bearing whose radial and axial load are known.
const BOTH: (&str, &[usize]) = ("by", &[1]);
/// The boxes of a joint that gets warm or cold.
const WARM: (&str, &[usize]) = ("heat", &[1]);
/// The bolts of a bracket, each by its place.
const PLACED: (&str, &[usize]) = ("layout", &[1, 2, 3, 4, 5, 6, 7]);
/// The boxes of the plate that bends between the wall of a bracket and its bolts.
const PRIED: (&str, &[usize]) = ("pry_by", &[1]);
/// The boxes of a joint that slips.
const SHEARED: (&str, &[usize]) = ("slip_by", &[1]);
const CHANGE: Field = pick("change", "Load type", Ask::Choice(LOADS));
const YIELD: Field = num("want", "Required safety factor", Kind::NUMBER, "", "2");

pub const SUMS: &[Sum] = &[
    Sum { id: "beam", name: "Beam", about: "Deflection, bending stress and natural frequency of a beam.", work: beam,
        fields: &[pick("how", "Supports and load", Ask::Choice(&["Cantilever, load at the free end", "Cantilever, uniform load", "Simply supported, load at midspan", "Simply supported, uniform load", "Fixed at both ends, load at midspan"])), num("l", "Length", L, "mm", "200"), num("f", "Total load", Kind::FORCE, "N", "50"), SEC, B, H, D, T, W, SA, SI, SW, SC, pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, pick("weight", "Self-weight", Ask::Choice(&["Allow for it in the check", "Do not allow for it: already in the load, or the beam is vertical"])), num("kg", "Mass that it carries where the load is, for its natural frequency. 0 when none (optional)", Kind::MASS, "kg", ""), YIELD, CHANGE],
        leaves_out: &["Shear lag in a wide flange. Where it matters, the check allows for it.", "Torsion.", "Self-weight, unless it is in the load. The check allows for it.", "Supports that cannot slide. The beam is then stiffer than calculated.", "Soft supports. They lower the natural frequency. Only the first mode is calculated."] },
    Sum { id: "arm", name: "Motor arm resonance", about: "Natural frequency of an arm compared with the speed of its motor.", work: arm,
        fields: &[num("l", "Length of the arm", L, "mm", "125"), num("tip", "Mass at the tip", Kind::MASS, "g", "40"), num("turns", "Motor speed", Kind::RATE, "rpm", "14000 rpm"), SEC, B, H, D, T, W, SA, SI, SW, SC, pick("material", "Material", Ask::Material), OWN_E, OWN_RHO, num("away", "Required separation from the motor speed: 0.3 means 30 %", Kind::NUMBER, "", "0.3")],
        leaves_out: &["Torsion of the arm, and the second bending mode."] },
    Sum { id: "bolt", name: "Bolted joint", about: "Bolt strength, joint separation and joint slip.", work: bolt,
        fields: &[pick("thread", "Thread", Ask::Thread), num_when("own_d", "Nominal diameter", L, "mm", "6", ("thread", &[13])), num_when("own_a", "Tensile stress area, from the standard", Kind::AREA, "mm²", "20.1", ("thread", &[13])), pick("class", "Property class or grade", Ask::Class), num_when("own_proof", "Proof strength, from the manufacturer", Kind::PRESSURE, "MPa", "580", ("class", &[6])), pick("layout", "How the load goes to the bolts", Ask::Choice(bolts::LAYOUTS)), num_when("n", "Number of bolts", Kind::NUMBER, "", "4", ("layout", &[0])), pick("tight", "Tightened", Ask::Choice(bolts::TIGHT)), num_when("torque", "Tightening torque", Kind::MOMENT, "N·m", "1.2", ("tight", &[0])), num_when("part", "Preload, as a part of the yield strength", Kind::NUMBER, "", "", ("tight", &[1, 2])), num_when("own_yield", "Yield strength of the bolt", Kind::PRESSURE, "MPa", "", ("tight", &[2])), num_when("pull", "Total tensile load on the joint", Kind::FORCE, "N", "400", ("layout", &[0])), num_when("push", "Total shear load on the joint", Kind::FORCE, "N", "200", ("layout", &[0])),
            num_when("x1", "Bolt 1: place x, from any corner that you choose", L, "mm", "", ("layout", &[1, 2, 3, 4, 5, 6, 7])), num_when("y1", "Bolt 1: place y", L, "mm", "", ("layout", &[1, 2, 3, 4, 5, 6, 7])), num_when("x2", "Bolt 2: place x", L, "mm", "", ("layout", &[1, 2, 3, 4, 5, 6, 7])), num_when("y2", "Bolt 2: place y", L, "mm", "", ("layout", &[1, 2, 3, 4, 5, 6, 7])), num_when("x3", "Bolt 3: place x", L, "mm", "", ("layout", &[2, 3, 4, 5, 6, 7])), num_when("y3", "Bolt 3: place y", L, "mm", "", ("layout", &[2, 3, 4, 5, 6, 7])), num_when("x4", "Bolt 4: place x", L, "mm", "", ("layout", &[3, 4, 5, 6, 7])), num_when("y4", "Bolt 4: place y", L, "mm", "", ("layout", &[3, 4, 5, 6, 7])),
            num_when("x5", "Bolt 5: place x", L, "mm", "", ("layout", &[4, 5, 6, 7])), num_when("y5", "Bolt 5: place y", L, "mm", "", ("layout", &[4, 5, 6, 7])), num_when("x6", "Bolt 6: place x", L, "mm", "", ("layout", &[5, 6, 7])), num_when("y6", "Bolt 6: place y", L, "mm", "", ("layout", &[5, 6, 7])), num_when("x7", "Bolt 7: place x", L, "mm", "", ("layout", &[6, 7])), num_when("y7", "Bolt 7: place y", L, "mm", "", ("layout", &[6, 7])), num_when("x8", "Bolt 8: place x", L, "mm", "", ("layout", &[7])), num_when("y8", "Bolt 8: place y", L, "mm", "", ("layout", &[7])),
            num_when("fx", "Force on the bracket along x", Kind::FORCE, "N", "", PLACED), num_when("fy", "Force on the bracket along y", Kind::FORCE, "N", "", PLACED), num_when("fz", "Force on the bracket away from its base, along the bolts", Kind::FORCE, "N", "", PLACED), num_when("px", "Where the force acts: x", L, "mm", "", PLACED), num_when("py", "Where the force acts: y", L, "mm", "", PLACED), num_when("pz", "Where the force acts: height over the base", L, "mm", "", PLACED), num_when("mx", "Moment on the bracket about x, beside the force. 0 when none", Kind::MOMENT, "N·m", "", PLACED), num_when("my", "Moment on the bracket about y, beside the force. 0 when none", Kind::MOMENT, "N·m", "", PLACED), num_when("mz", "Moment on the bracket about the bolts, beside the force. 0 when none", Kind::MOMENT, "N·m", "", PLACED),
            Field { id: "cases", name: "Number of load cases", ask: Ask::Choice(&["1", "2", "3", "4"]), when: Some(("layout", &[0])) }, num_when("pull2", "Case 2: total tensile load", Kind::FORCE, "N", "0", ("cases", &[1, 2, 3])), num_when("push2", "Case 2: total shear load", Kind::FORCE, "N", "0", ("cases", &[1, 2, 3])), num_when("pull3", "Case 3: total tensile load", Kind::FORCE, "N", "0", ("cases", &[2, 3])), num_when("push3", "Case 3: total shear load", Kind::FORCE, "N", "0", ("cases", &[2, 3])), num_when("pull4", "Case 4: total tensile load", Kind::FORCE, "N", "0", ("cases", &[3])), num_when("push4", "Case 4: total shear load", Kind::FORCE, "N", "0", ("cases", &[3])),
            num("k", "Nut factor K: about 0.2 dry, 0.11 to 0.15 oiled", Kind::NUMBER, "", "0.2"), num("mu", "Coefficient of friction between the parts", Kind::NUMBER, "", "0.15"), pick("parts", "Joint constant", Ask::Choice(bolts::PARTS)), num_when("share", "Joint constant C: bolt stiffness / (bolt + member stiffness)", Kind::NUMBER, "", "0.2", ("parts", &[0])),
            Field { id: "end", name: "What holds the end of the bolt", ask: Ask::Choice(bolts::ENDS), when: Some(("parts", &[1, 2, 3, 4, 5])) }, num_when("shank", "Shank without thread in the clamped parts. 0 when threaded all along", L, "mm", "", ("parts", &[1, 2, 3, 4, 5])), num_when("bolt_e", "Elastic modulus of the bolt, for its stiffness", Kind::PRESSURE, "GPa", "", ("parts", &[1, 2, 3, 4, 5])),
            num_when("g1", "Clamped part 1, under the head: thickness", L, "mm", "", ("parts", &[1, 2, 3, 4, 5])), Field { id: "m1", name: "Clamped part 1, under the head: material", ask: Ask::Choice(bolts::METALS), when: Some(("parts", &[1, 2, 3, 4, 5])) }, num_when("e1", "Clamped part 1, under the head: elastic modulus", Kind::PRESSURE, "GPa", "", ("m1", &[7])), num_when("h1", "Clamped part 1, under the head: diameter of its hole. Empty: that of the bolt (optional)", L, "mm", "", ("parts", &[1, 2, 3, 4, 5])),
            num_when("g2", "Clamped part 2: thickness", L, "mm", "", ("parts", &[2, 3, 4, 5])), Field { id: "m2", name: "Clamped part 2: material", ask: Ask::Choice(bolts::METALS), when: Some(("parts", &[2, 3, 4, 5])) }, num_when("e2", "Clamped part 2: elastic modulus", Kind::PRESSURE, "GPa", "", ("m2", &[7])), num_when("h2", "Clamped part 2: diameter of its hole. Empty: that of the bolt (optional)", L, "mm", "", ("parts", &[2, 3, 4, 5])),
            num_when("g3", "Clamped part 3: thickness", L, "mm", "", ("parts", &[3, 4, 5])), Field { id: "m3", name: "Clamped part 3: material", ask: Ask::Choice(bolts::METALS), when: Some(("parts", &[3, 4, 5])) }, num_when("e3", "Clamped part 3: elastic modulus", Kind::PRESSURE, "GPa", "", ("m3", &[7])), num_when("h3", "Clamped part 3: diameter of its hole. Empty: that of the bolt (optional)", L, "mm", "", ("parts", &[3, 4, 5])),
            num_when("g4", "Clamped part 4: thickness", L, "mm", "", ("parts", &[4, 5])), Field { id: "m4", name: "Clamped part 4: material", ask: Ask::Choice(bolts::METALS), when: Some(("parts", &[4, 5])) }, num_when("e4", "Clamped part 4: elastic modulus", Kind::PRESSURE, "GPa", "", ("m4", &[7])), num_when("h4", "Clamped part 4: diameter of its hole. Empty: that of the bolt (optional)", L, "mm", "", ("parts", &[4, 5])),
            num_when("g5", "Clamped part 5: thickness", L, "mm", "", ("parts", &[5])), Field { id: "m5", name: "Clamped part 5: material", ask: Ask::Choice(bolts::METALS), when: Some(("parts", &[5])) }, num_when("e5", "Clamped part 5: elastic modulus", Kind::PRESSURE, "GPa", "", ("m5", &[7])), num_when("h5", "Clamped part 5: diameter of its hole. Empty: that of the bolt (optional)", L, "mm", "", ("parts", &[5])),
            num("scatter", "Preload scatter, ±: 0.25 for a torque wrench on a lubricated bolt", Kind::NUMBER, "", "0.25"),
            pick("fat_by", "Fatigue of the bolt", Ask::Choice(bolts::FATIGUE)), num_when("fat_r", "Smallest load of a cycle / largest load: 0 when it comes and goes, -1 when it reverses", Kind::NUMBER, "", "", ("fat_by", &[1, 2, 3, 4])), num_when("fat_se", "Endurance strength of the bolt with its thread, as an alternating stress", Kind::PRESSURE, "MPa", "", ("fat_by", &[4])), num_when("fat_su", "Tensile strength of the bolt", Kind::PRESSURE, "MPa", "", ("fat_by", &[4])),
            pick("heat", "Change of temperature after tightening", Ask::Choice(&["Not included", "Included"])), num_when("hot", "Highest temperature above that at tightening, as a difference", Kind::HEAT, "K", "0", WARM), num_when("cold", "Lowest temperature below that at tightening, as a difference", Kind::HEAT, "K", "0", WARM), num_when("eb", "Elastic modulus of the bolt", Kind::PRESSURE, "GPa", "205", WARM), num_when("ab", "Coefficient of thermal expansion of the bolt", Kind::EXPANSION, "µm/m/K", "12", WARM), num_when("am", "Coefficient of thermal expansion of the clamped parts", Kind::EXPANSION, "µm/m/K", "23.6", WARM),
            pick("head_by", "Pressure under the head", Ask::Choice(bolts::LOOKS)), num_when("face", "Diameter of the bearing face. The smaller one of head and nut", L, "mm", "", ("head_by", &[1])), num_when("hole", "Diameter of the hole under it. The larger one of the two ends", L, "mm", "", ("head_by", &[1])), num_when("allow", "Permitted pressure of the softer part: its yield strength, or the value of your standard", Kind::PRESSURE, "MPa", "", ("head_by", &[1])),
            Field { id: "pry_by", name: "Prying: the plate bends under the pull, and its edge presses on the base", ask: Ask::Choice(bolts::LOOKS), when: Some(("head_by", &[1])) }, num_when("pry_t", "Plate that the bolts hold: thickness", L, "mm", "", PRIED), num_when("pry_b", "Plate: from the middle of the bolt to the wall that pulls on it. For a bent angle to the middle of its wall", L, "mm", "", PRIED), num_when("pry_a", "Plate: from the middle of the bolt to the edge on the other side", L, "mm", "", PRIED),
            num_when("pry_w", "Plate: width for one bolt, along the wall. The spacing of the bolts at most, and less beside an end", L, "mm", "", PRIED), num_when("pry_s", "Yield strength of the plate", Kind::PRESSURE, "MPa", "", PRIED), Field { id: "pry_d", name: "Is the metal of the plate ductile?", ask: Ask::Choice(DUCTILE), when: Some(PRIED) },
            pick("nut_by", "Thread stripping", Ask::Choice(bolts::LOOKS)), num_when("le", "Engaged length of full threads. For a nut its height without the chamfers", L, "mm", "", ("nut_by", &[1])), num_when("nut_s", "Yield strength of the nut or the tapped part", Kind::PRESSURE, "MPa", "", ("nut_by", &[1])), Field { id: "nut_d", name: "Is the metal of the nut or the tapped part ductile?", ask: Ask::Choice(DUCTILE), when: Some(("nut_by", &[1])) }, YIELD, CHANGE,
            // What came later stands at the end, so that a saved sheet keeps its lines.
            Field { id: "pry_wall", name: bolts::WALL, ask: Ask::Choice(bolts::WALLS), when: Some(PRIED) },
            pick("slip_by", "If the joint slips: shear of the bolts and bearing in the holes", Ask::Choice(bolts::SLIPS)), Field { id: "cut_n", name: "Shear planes of each bolt", ask: Ask::Choice(bolts::PLANES), when: Some(SHEARED) }, Field { id: "cut_at", name: "What is in the shear plane. With two planes the thread, when it is in one of them", ask: Ask::Choice(bolts::CUTS), when: Some(SHEARED) },
            num_when("cut_t", "Thinnest plate that carries the shear load: thickness", L, "mm", "", SHEARED), num_when("cut_su", "Plates that carry the shear load: tensile strength, the lowest of them", Kind::PRESSURE, "MPa", "", SHEARED), num_when("cut_h", "Diameter of the hole that the bolt leans on, the largest one. Round holes only", L, "mm", "", SHEARED), num_when("cut_e", "From the middle of a hole to the edge of the plate, along the shear load. The shortest one", L, "mm", "", SHEARED)],
        leaves_out: &["Torsion left in the bolt by tightening. The bolt safety factor is for tension only, and the check allows for the torsion.", "Embedding after tightening, also in metal. It takes 2 to 10 % of the preload in a usual joint (NASA, ntrs.nasa.gov/citations/19960012183), and more in a short one. The checks of separation and slip allow for 10 % of the nominal preload, on top of the scatter. Plastic and wood continue to creep.", "Uneven load sharing between the bolts, unless their places and the force are entered. Then the bracket and its base are taken as stiff.", "Prying, unless it is worked out. Then it is the plate between the wall and the bolts. The wall of the bracket itself and its welds are not included.", "Shear of the bolts and bearing in the holes of a joint that slips, unless it is worked out. Then block shear, the net section of the plates and bending of the bolts are not included, and slip is worked out with one friction face only. The formula for the hole is from AISC 360, section J3.10, written from memory. A person has to compare it with the book. It is for round holes, not for long slots across the load.", "Load cases that act at the same time. Each case is taken alone, so add up what acts together first.", "Heat, unless it is included. Then the strength is still the one at room temperature, and creep is not calculated.", "Fatigue, unless it is worked out. Then it is for a load along the bolt: bending of the bolt, a joint that opens or slips in a cycle and the plate itself are not included.", "VDI 2230 as a whole. This is the method of the two springs, and only the endurance limit of the bolt is from that guideline. A joint constant that is worked out takes a load that acts right under the head and the nut. A load that comes in between them takes less of the bolt and more of the clamping."] },
    Sum { id: "screw", name: "Screw or insert in plastic", about: "Load at which a thread strips out of the material around it.", work: screw,
        fields: &[num("d", "Outside diameter of the thread or insert", L, "mm", "4"), num("l", "Engagement depth", L, "mm", "6"), num("pull", "Tensile load", Kind::FORCE, "N", "300"), pick("material", "Material around it", Ask::Material), OWN_S, OWN_SAME, num("part", "Share of the thread that carries, from your own test", Kind::NUMBER, "", "0.5"), Field { id: "want", name: "Required safety factor", ask: Ask::Number { kind: Kind::NUMBER, unit: "", start: "3" }, when: None }],
        leaves_out: &["Scatter. Test at least three samples."] },
    Sum { id: "shaft", name: "Shaft", about: "Combined torsion and bending, angle of twist, and critical speed.", work: shaft,
        fields: &[num("d", "Diameter", L, "mm", "8"), num("inner", "Bore", L, "mm", "0"), num("torque", "Torque", Kind::MOMENT, "N·m", "3"), num("over", "Length under torque", L, "mm", "150"), num("bend", "Bending moment", Kind::MOMENT, "N·m", "2"), pick("at", "Radial load", Ask::Choice(ACTS)), num("turns", "Speed", Kind::RATE, "rpm", "3000 rpm"), num("l", "Bearing span", L, "mm", "150"), num("m1", "Mass on the shaft, such as a rotor or a pulley (optional)", Kind::MASS, "kg", ""), num("a1", "Its distance from the first bearing (optional)", L, "mm", ""), num("m2", "Second mass on the shaft (optional)", Kind::MASS, "kg", ""), num("a2", "Distance of the second mass from the first bearing (optional)", L, "mm", ""), pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, OWN_SAME, YIELD, pick("change", "Torque type", Ask::Choice(CHANGES)), num("su", "Fatigue: tensile strength of the steel (optional)", Kind::PRESSURE, "MPa", ""), num("kf", "Fatigue: notch factor Kf, bending. 1 only without a shoulder, keyway, groove or press fit", Kind::NUMBER, "", ""), num("kfs", "Fatigue: notch factor Kfs, torsion. 1 only without them", Kind::NUMBER, "", ""), pick("surface", "Fatigue: surface finish", Ask::Choice(SURFACES))],
        leaves_out: &["Deflection. Only the slope at the bearings is calculated, for a shaft of constant diameter and if the position of the radial load is given. It is listed as not checked if it can exceed 0.0005 rad or if the stress is above yield.", "Fatigue is calculated only if its inputs are entered. It is then for infinite life at room temperature without corrosion, and for a load with a fixed direction.", "Soft bearings and a soft housing. They lower the critical speed. So does a mass outside the bearings.", "The turning of a wide disc (gyroscopic effect), and critical speeds after the first."] },
    line::LINE,
    cases::CASES,
    tired::TIRED,
    Sum { id: "column", name: "Column", about: "The axial load at which a column buckles.", work: column,
        fields: &[pick("ends", "End conditions", Ask::Choice(&["Pinned-pinned", "Fixed-free", "Fixed-pinned", "Fixed-fixed"])), num("l", "Length", L, "mm", "400"), num("f", "Axial load", Kind::FORCE, "N", "500"), SEC, B, H, D, T, W, SA, SI, SW, SC, pick("material", "Material", Ask::Material), OWN_E, OWN_S, YIELD],
        leaves_out: &["Initial bow. A real column buckles at a clearly lower load than calculated. The check allows for it with the lowest buckling curve of EN 1993-1-1.", "Local buckling of a section entered by its properties."] },
    Sum { id: "tube", name: "Tube under pressure", about: "Stress in the wall of a tube or tank, thin or thick.", work: tube,
        fields: &[num("d", "Outside diameter", L, "mm", "40"), num("t", "Wall thickness", L, "mm", "1"), num("p", "Internal pressure", Kind::PRESSURE, "bar", "20"), pick("ends", "End conditions", Ask::Choice(&["Closed", "Open"])), pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_NU, OWN_SAME, Field { id: "want", name: "Required safety factor", ask: Ask::Number { kind: Kind::NUMBER, unit: "", start: "4" }, when: None }, CHANGE],
        leaves_out: &["External pressure or a vacuum inside. A tube then buckles, often far below yield. A thin tube is listed above.", "Pressure vessel codes. Above a small size they are required by law.", "Do not use this for rocket motors. Buy a certified motor."] },
    Sum { id: "plate", name: "Round plate under pressure", about: "Stress and center deflection of a lid or a window.", work: plate,
        fields: &[num("d", "Diameter", L, "mm", "100"), num("t", "Thickness", L, "mm", "3"), num("p", "Pressure", Kind::PRESSURE, "bar", "1"), pick("edge", "Edge support", Ask::Choice(&["Fixed", "Simply supported"])), pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_NU, OWN_SAME, YIELD, CHANGE],
        leaves_out: &["Membrane stress. Above a deflection of half the thickness the plate is stiffer than calculated."] },
    Sum { id: "gap", name: "Gap with heat", about: "Smallest and largest gap between two parts when they get warm or cold.", work: gap,
        fields: &[num("gs", "Smallest gap at assembly, such as the worst case of a tolerance stack. Negative for an overlap", L, "mm", "0.05"), num("gl", "Largest gap at assembly", L, "mm", "0.15"), num("lo", "Length of the outer part along the gap, such as a housing", L, "mm", "200"), num("ao", "Coefficient of thermal expansion of the outer part", Kind::EXPANSION, "µm/m/K", "23.6"), num("li", "Length of the inner part along the gap, such as a shaft", L, "mm", "200"), num("ai", "Coefficient of thermal expansion of the inner part", Kind::EXPANSION, "µm/m/K", "12"), num("t0", "Temperature at assembly", Kind::HEAT, "°C", "20"), num("to1", "State 1: temperature of the outer part", Kind::HEAT, "°C", "60"), num("ti1", "State 1: temperature of the inner part", Kind::HEAT, "°C", "70"), num("to2", "State 2: temperature of the outer part (optional)", Kind::HEAT, "°C", ""), num("ti2", "State 2: temperature of the inner part (optional)", Kind::HEAT, "°C", "")],
        leaves_out: &["The force when the gap closes. A negative gap is an overlap, and its stress is not calculated.", "Parts that bend, creep or are held back. Each part grows freely.", "Expansion that changes with temperature. One coefficient is taken for the whole range."] },
    Sum { id: "heat", name: "Thermal expansion", about: "Expansion of two materials, and the stress if they are restrained.", work: heat,
        fields: &[num("l", "Length", L, "mm", "200"), num("dt", "Temperature change", Kind::HEAT, "K", "40"), pick("a", "First material", Ask::Material), num_when("a_e", "Elastic modulus E", Kind::PRESSURE, "GPa", "", ("a", TYPED)), num_when("a_s", "Yield strength", Kind::PRESSURE, "MPa", "", ("a", TYPED)), num_when("a_g", "Coefficient of thermal expansion", Kind::EXPANSION, "µm/m/K", "", ("a", TYPED)), pick("b", "Second material", Ask::Material), num_when("b_g", "Coefficient of thermal expansion", Kind::EXPANSION, "µm/m/K", "", ("b", TYPED))],
        leaves_out: &["Carbon plates expand differently along and across their fibers.", "A sheet that is held in both directions has 1 / (1 − ν) times the stress of a bar, about 1.5 times for aluminum. It is given for the listed materials only."] },
    Sum { id: "spring", name: "Spring", about: "Rate, wire stress and solid length of a coil spring that is pressed.", work: spring,
        fields: &[num("d", "Wire diameter", L, "mm", "1"), num("dm", "Mean coil diameter", L, "mm", "8"), num("n", "Active coils", Kind::NUMBER, "", "8"), pick("coils", "Ends", Ask::Choice(&["Closed, not ground", "Closed and ground", "Plain"])), pick("by", "What is known", Ask::Choice(&["Load", "Working deflection"])), num_when("f", "Load", Kind::FORCE, "N", "10", ("by", &[0])), num_when("x", "Working deflection", L, "mm", "4", ("by", &[1])), pick("cases", "Number of load cases", Ask::Choice(&["1", "2", "3", "4"])), num_when("f2", "Case 2: load", Kind::FORCE, "N", "10", ("cases", &[1, 2, 3])), num_when("f3", "Case 3: load", Kind::FORCE, "N", "10", ("cases", &[2, 3])), num_when("f4", "Case 4: load", Kind::FORCE, "N", "10", ("cases", &[3])), num("g", "Shear modulus of the wire, G. Steel 4140 has 80 GPa", Kind::PRESSURE, "GPa", "80"), num("free", "Free length (optional)", L, "mm", ""), num("su", "Tensile strength of the wire at this diameter, from its data sheet (optional)", Kind::PRESSURE, "MPa", ""), num("share", "Allowed shear / tensile strength: 0.45 music or cold-drawn wire, 0.5 tempered steel, 0.35 stainless or nonferrous (Shigley, table 10-6)", Kind::NUMBER, "", "0.45"), num("want", "Required safety factor", Kind::NUMBER, "", "1.2")],
        leaves_out: &["Springs that are pulled or twisted: Extension spring and Torsion spring are calculations of their own. Wire that is not round.", "Springs whose set was removed, and shot peening. Both allow another stress.", "The tolerances of the wire, the coils and the free length. Enter the worst ones.", "Heat. A warm spring gets softer and loses load."] },
    pull::PULL,
    pull::WIND,
    Sum { id: "stress", name: "Stress at a point", about: "Principal stresses, Mohr's circle and the safety factor of a stressed point.", work: stress,
        fields: &[num("sx", "Normal stress σx, tension positive", Kind::PRESSURE, "MPa", "100"), num("sy", "Normal stress σy", Kind::PRESSURE, "MPa", "20"), num("txy", "Shear stress τxy", Kind::PRESSURE, "MPa", "40"), num("t", "Thickness of the part at that point: the yield strength of a listed steel goes by it", L, "mm", "10"), pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, OWN_SAME, YIELD, CHANGE],
        leaves_out: &["Stress out of the plane (plane stress only), and the direction of the principal stresses.", "Where the stresses come from. They are used as entered, for one point.", "Brittle materials. The limit is yield: it is not the limit of cast iron or glass."] },
    Sum { id: "weld", name: "Fillet weld", about: "Throat shear and size of two parallel fillet welds under a load that is off to one side.", work: weld,
        fields: &[num("h", "Leg of each weld", L, "mm", "6"), num("d", "Length of each weld", L, "mm", "80"), num("b", "Distance between the two welds", L, "mm", "60"), num("f", "Load, in the plane of the welds", Kind::FORCE, "N", "20000"), num("a", "Distance of the load from the middle of the two welds", L, "mm", "100"), num("plate", "Thickness of the thickest part that is joined", L, "mm", "10"), num("su", "Tensile strength of the weld metal: E70 electrode 482 MPa", Kind::PRESSURE, "MPa", "482"), YIELD, CHANGE],
        leaves_out: &["The plate beside the weld, and the ends of the welds.", "Welds in other arrangements, a weld that is loaded out of its plane, and a weld that is loaded by a bending moment."] },
    Sum { id: "wall", name: "Heat through a wall", about: "Heat flow, U-value and surface temperatures of a wall of up to three layers.", work: wall,
        fields: &[num("area", "Area of the wall", Kind::AREA, "m²", "10"), num("ti", "Air temperature on the inside", Kind::HEAT, "°C", "20"), num("to", "Air temperature on the outside", Kind::HEAT, "°C", "-10"), num("hi", "Film coefficient on the inside surface (ISO 6946: 7.69 for a wall)", Kind::TRANSFER, "W/m²·K", "7.69"), num("ho", "Film coefficient on the outside surface (ISO 6946: 25 for a wall)", Kind::TRANSFER, "W/m²·K", "25"),
            num("t1", "Thickness of layer 1, on the inside", L, "mm", "100"), num("k1", "Thermal conductivity of layer 1", Kind::CONDUCTIVITY, "W/m·K", "0.8"), num("t2", "Thickness of layer 2 (optional)", L, "mm", ""), num("k2", "Thermal conductivity of layer 2 (optional)", Kind::CONDUCTIVITY, "W/m·K", ""), num("t3", "Thickness of layer 3 (optional)", L, "mm", ""), num("k3", "Thermal conductivity of layer 3 (optional)", Kind::CONDUCTIVITY, "W/m·K", "")],
        leaves_out: &["Heat flow along the wall, corners, windows and doors.", "Layers that are not flat and in contact, and air spaces. A gap of air is a layer of its own, with its own resistance, and is not made here.", "Radiation and wind beyond the film coefficients that were entered."] },
    Sum { id: "press", name: "Press fit", about: "Contact pressure, stress, holding torque and pressing force of a shaft pressed into a hub.", work: press,
        fields: &[num("d", "Diameter of the fit", L, "mm", "50"), num("l", "Length of the fit", L, "mm", "60"), num("od", "Outside diameter of the hub", L, "mm", "100"), num("di", "Bore of a hollow shaft (leave empty for a solid one)", L, "mm", ""), num("dd", "Interference on the diameter: shaft larger than the hole by", L, "mm", "0.05"), num("dx", "Largest interference, when the tolerances give a range. The one above is then the smallest (optional)", L, "mm", ""), num("mu", "Coefficient of friction between shaft and hub, from your source", Kind::NUMBER, "", "0.12"), num("mup", "Highest coefficient of friction while it is pressed in (optional, for the pressing force)", Kind::NUMBER, "", ""), num("tq", "Torque on the fit (optional)", Kind::MOMENT, "N·m", ""), num("ax", "Force along the shaft (optional)", Kind::FORCE, "N", ""), pick("material", "Material of shaft and hub", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, OWN_SAME, YIELD, CHANGE],
        leaves_out: &["A shaft and a hub of two materials. Both are taken as the material of the sheet.", "A hub that is not a plain ring: a keyway, holes, a flange, or a hub that is shorter than the fit.", "Plastic flow. Above yield the pressure of the fit, and what is worked out from it, is not checked.", "Seizing, a shaft that starts at an angle, and a chamfer that shaves the surface. Each needs more force to press the shaft in."] },
    Sum { id: "tap", name: "Screw in a tapped hole, metal", about: "Whether the thread strips before the screw breaks, and how much engagement that needs.", work: tap,
        fields: &[pick("thread", "Thread", Ask::Thread), num_when("own_d", "Nominal diameter", L, "mm", "8", ("thread", &[13])), num_when("own_p", "Pitch", L, "mm", "1", ("thread", &[13])), pick("class", "Property class or grade of the screw", Ask::Class), num_when("own_proof", "Proof strength of the screw, from the manufacturer", Kind::PRESSURE, "MPa", "580", ("class", &[6])), num_when("own_su", "Tensile strength of the screw, from the manufacturer", Kind::PRESSURE, "MPa", "800", ("class", &[6])), num("le", "Engaged length, full threads only", L, "mm", "4"), num("ls", "Length of the screw under its head (optional)", L, "mm", ""), pick("material", "Material of the tapped part", Ask::Material), OWN_E, OWN_S, OWN_SAME, num("su", "Tensile strength of the tapped part, the least one of its data sheet", Kind::PRESSURE, "MPa", "310"), pick("ductile", "Is the metal of the hole ductile?", Ask::Choice(DUCTILE)), num("load", "Largest tensile load in the screw, with its preload (optional)", Kind::FORCE, "N", "500"), YIELD, CHANGE],
        leaves_out: &["How the load is shared along the thread. It is taken as even over the length that is counted.", "The countersink, the point of the screw and incomplete threads. Leave them out of the engaged length.", "Fatigue. All loads are static.", "Thread inserts, plastics, and threads other than 6g in 6H, or 2A in 2B for an inch thread, such as a coated, worn or oversize one.", "Torsion from tightening, bending and shear of the screw. Each lets it break at a lower tension.", "Heat, and a load that stays for years in a soft metal."] },
    Sum { id: "bearing", name: "Ball or roller bearing", about: "Rating life of a bearing under load.", work: bearing,
        fields: &[pick("type", "Type", Ask::Choice(&["Ball", "Roller"])), num("c", "Basic dynamic load rating C, from the catalog", Kind::FORCE, "N", "3250"), num("c0", "Basic static load rating C0, from the catalog (optional)", Kind::FORCE, "N", ""), pick("by", "What is known", Ask::Choice(&["Equivalent load P", "Radial and axial load"])), num_when("p", "Equivalent dynamic load P", Kind::FORCE, "N", "200", ("by", &[0])),
            num_when("fr", "Radial load Fr", Kind::FORCE, "N", "", BOTH), num_when("fa", "Axial load Fa", Kind::FORCE, "N", "", BOTH), num_when("x", "Factor X, from the catalog: 1 when Fa / Fr is not over its e", Kind::NUMBER, "", "", BOTH), num_when("y", "Factor Y, from the catalog: 0 when Fa / Fr is not over its e", Kind::NUMBER, "", "", BOTH), num_when("x0", "Static factor X0, from the catalog", Kind::NUMBER, "", "", BOTH), num_when("y0", "Static factor Y0, from the catalog", Kind::NUMBER, "", "", BOTH), num_when("want", "Required static safety factor: balls 1, with shocks 1.5, quiet running 2. Rollers 1.5, 2 and 3 (NSK E728)", Kind::NUMBER, "", "1", BOTH),
            num("turns", "Speed", Kind::RATE, "rpm", "3000 rpm"), num("hours", "Required life", Kind::TIME, "h", "5000")],
        leaves_out: &["Scatter of the life. 90 % of bearings reach L10h, and 10 % fail earlier.", "Whether X, Y, X0 and Y0 are the right ones for this bearing and these loads.", "The axial force that angular contact and tapered roller bearings make from a radial load. Add it to the axial load.", "Bearings for axial load only."] },
    chain::CHAIN,
    hertz::HERTZ,
    cool::COOL,
    pipe::PIPE,
];

/// The values a sum begins with.
pub fn start(f: &Field) -> String {
    match &f.ask {
        Ask::Number { start, .. } => (*start).into(),
        Ask::Thread => "3".into(),
        _ => "0".into(),
    }
}

/// Whether a box is asked for as the choices stand. One that hangs on a box that is not there is not there either.
pub fn shown(sum: &Sum, f: &Field, given: &dyn Fn(&str) -> String) -> bool {
    f.when.is_none_or(|(id, v)| v.contains(&given(id).parse().unwrap_or(0)) && sum.fields.iter().find(|p| p.id == id).is_none_or(|p| shown(sum, p, given)))
}
