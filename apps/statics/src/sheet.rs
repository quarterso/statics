//! A check sheet: the sums that a person does for one part, with the material and its source, the limits that they chose,
//! and the part that it is about. It is kept as a readable text beside the part, and becomes a report to hand in.
//!
//! Nothing is judged that cannot be judged. A value that is missing, a material without a source, a sum whose conditions
//! do not hold and a part that changed since are "not checked", with the reason.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use quarter_report::limits::hold;
use quarter_report::{sha256, Answer, Cell, Part, Report, Source, Table, Verdict};
use quarter_solid::compare::mm;
use quarter_solid::measure::{counted, each_round, Whole};
use quarter_solid::{Shape, Size};
use quarter_units::{read, Kind};

use crate::nounit::Bare;
use crate::samepart::{self, Measures};
use crate::stack::{self, Row};
use crate::sums::{called, full, number, Grade, put_in, Rows, shown, start, write, Ask, Field, Material, Notes, Out, Sum, ALLOWED, CLASSES, HOLDS, LATER, MATERIALS, OLDER, OWN, POINTS, RATIO, SUMS, GRADES, MORE, THREADS};

const FIRST: &str = "Statics check sheet 1";
/// The first line of a sheet with a line that says what a name was given for. An older Statics does not know those lines, and by this
/// one it says that a newer version saved the sheet. The others keep [`FIRST`], so it still opens them.
const FIRST_MARKED: &str = "Statics check sheet 1.1";
/// A sheet that was cut off has lost a limit, or a digit of one.
const LAST: &str = "end of the sheet";
/// What the file of a sheet ends with.
pub const ENDS: &str = "check";
/// The id of the tolerance stack. It is a table of sizes and not a list of boxes, so it is not one of `SUMS`, and not in `KINDS`.
pub const STACK: &str = "stack";
/// What the stack leaves out.
pub const STACK_LEAVES: [&str; 4] = [
    "Direction. A stack in one line only: sizes at an angle, and rotations, are not taken into it.",
    "Where a size comes from. Tolerances are used as entered: the process that makes the part may not hold them.",
    "Distribution. Worst case needs no assumption. RSS assumes that the sizes are independent, centred and normally distributed, and that was not checked.",
    "Temperature, where none was entered: the sizes are then those at 20 °C. With temperatures each part is as warm all over. The parts at the temperatures of the stack are all at their lowest one together and all at their highest one together. A part with temperatures of its own can be at either end by itself, and the parts of one group only together.",
];
const MOST: usize = 1 << 20;
/// A result this near to its limit is not called. It is no room for the tolerances of what goes in: those are the person's.
const NEAR: f64 = 5e-3;

/// The sums of a sheet. The others on the page of sums are rules of thumb, or have no published example that they were
/// held against.
pub const KINDS: [&str; 23] = ["beam", "cases", "bolt", "shaft", "line", "tired", "column", "tube", "plate", "stress", "weld", "wall", "press", "tap", "bearing", "spring", "pull", "wind", "gap", "chain", "hertz", "cool", "pipe"];
/// Boxes that a sheet does not ask for: its limits stand in their place.
const ASIDE: [&str; 2] = ["want", "hours"];
/// Results that are made of them.
const ASIDE_OUT: [&str; 2] = ["needs", "rating"];

pub fn kind(id: &str) -> Option<&'static Sum> {
    SUMS.iter().find(|s| s.id == id && KINDS.contains(&id))
}

/// A limit that a sum can be held against.
pub struct Bound {
    /// Also the id of its result.
    pub id: &'static str,
    pub name: &'static str,
    /// The result may be at most this, else it has to be at least this.
    pub most: bool,
    pub kind: Kind,
    pub unit: &'static str,
    /// The unit of the report, and how many of the plain ones it is.
    said: (&'static str, f64),
}

const fn least(id: &'static str, name: &'static str) -> Bound {
    Bound { id, name, most: false, kind: Kind::NUMBER, unit: "", said: ("", 1.) }
}
const fn most(id: &'static str, name: &'static str, kind: Kind, unit: &'static str, said: (&'static str, f64)) -> Bound {
    Bound { id, name, most: true, kind, unit, said }
}

const MM: (&str, f64) = ("mm", 1e-3);

pub fn bounds(id: &str) -> &'static [Bound] {
    const BEAM: &[Bound] = &[least("yield", "Safety factor, yield"), most("bend", "Deflection", Kind::LENGTH, "mm", MM), most("stress", "Max bending stress", Kind::PRESSURE, "MPa", ("Pa", 1.)), Bound { id: "shakes", name: "Natural frequency with the mass that it carries", most: false, kind: Kind::RATE, unit: "Hz", said: ("Hz", 1.) }];
    const BOLT: &[Bound] = &[least("proof", "Safety factor, bolt proof load (tension only)"), least("open", "Safety factor, joint separation"), least("slip", "Safety factor, joint slip"), most("use", "Nominal preload / proof load", Kind::NUMBER, "", ("", 1.)), least("seat", "Safety factor, pressure under the head"), least("thread", "Safety factor, thread stripping"), least("cycles", "Safety factor, fatigue of the bolt"), least("plate", "Safety factor, bending of the plate"), least("cut", "Safety factor, bolt shear"), least("both", "Safety factor, bolt under tension and shear"), least("bear", "Safety factor, bearing and tear-out at the hole")];
    const SHAFT: &[Bound] = &[least("yield", "Safety factor, yield"), least("fatigue", "Safety factor, fatigue"), least("whirl", "Critical speed ratio, bare shaft (critical / running)"), least("mass", "Critical speed ratio with the masses on the shaft"), most("twist", "Angle of twist, degrees", Kind::NUMBER, "", ("°", 1.))];
    const LINE: &[Bound] = &[least("yield", "Safety factor, yield"), least("fatigue", "Safety factor, fatigue"), least("whirl", "Critical speed ratio with everything on the shaft (critical / running)"), most("bend", "Largest deflection", Kind::LENGTH, "mm", MM), most("slope", "Slope at the bearing, rad", Kind::NUMBER, "", ("", 1.)), most("twist", "Angle of twist, degrees", Kind::NUMBER, "", ("°", 1.))];
    const CASES: &[Bound] = &[least("yield", "Safety factor, yield, worst case"), most("bend", "Largest deflection of all cases", Kind::LENGTH, "mm", MM), most("stress", "Largest stress of all cases", Kind::PRESSURE, "MPa", ("Pa", 1.)), Bound { id: "stiff", name: "Stiffness at load 1", most: false, kind: Kind::LINE_LOAD, unit: "N/mm", said: ("N/mm", 1e3) }, most("twist", "Angle of twist of all cases, degrees", Kind::NUMBER, "", ("°", 1.))];
    const PULL: &[Bound] = &[least("weak", "Safety factor, weakest place"), least("strength", "Safety factor, shear in the body"), least("hook", "Safety factor, bending in the hook"), least("side", "Safety factor, shear where the hook leaves the body"), most("move", "Deflection", Kind::LENGTH, "mm", MM), most("long", "Length under load, over the hooks inside", Kind::LENGTH, "mm", MM)];
    const WIND: &[Bound] = &[least("strength", "Safety factor, bending in the wire"), most("turn", "Angle of twist under load, degrees", Kind::NUMBER, "", ("°", 1.)), Bound { id: "clear", name: "Clearance between coils and pin under load", most: false, kind: Kind::LENGTH, unit: "mm", said: MM }];
    const TIRED: &[Bound] = &[least("fatigue", "Safety factor, fatigue"), least("yield", "Safety factor, yield on the first cycle")];
    const COLUMN: &[Bound] = &[least("buckle", "Safety factor, buckling (straight column)")];
    const TUBE: &[Bound] = &[least("yield", "Safety factor, yield"), most("wider", "Increase in outside diameter", Kind::LENGTH, "mm", MM)];
    const PLATE: &[Bound] = &[least("yield", "Safety factor, yield"), most("bulge", "Center deflection", Kind::LENGTH, "mm", MM)];
    const STRESS: &[Bound] = &[least("yield", "Safety factor, yield (von Mises)"), least("tresca", "Safety factor, yield (maximum shear, Tresca)"), most("vm", "Von Mises stress", Kind::PRESSURE, "MPa", ("Pa", 1.))];
    const WELD: &[Bound] = &[least("strength", "Safety factor, weld throat shear"), least("size", "Weld leg against the least size"), most("shear", "Largest throat shear stress", Kind::PRESSURE, "MPa", ("Pa", 1.))];
    const WALL: &[Bound] = &[most("loss", "Heat flow through the wall", Kind::POWER, "W", ("W", 1.)), most("u", "U-value of the wall", Kind::TRANSFER, "W/m²·K", ("W/m²·K", 1.)), Bound { id: "inside", name: "Inside surface temperature", most: false, kind: Kind::HEAT, unit: "°C", said: ("°C", 1.) }, most("outside", "Outside surface temperature", Kind::HEAT, "°C", ("°C", 1.))];
    const PRESS: &[Bound] = &[least("yield", "Safety factor, yield (the weaker of hub and shaft)"), least("slip", "Safety factor, slip of the fit"), most("pressure", "Contact pressure of the fit", Kind::PRESSURE, "MPa", ("Pa", 1.)), most("push", "Largest force to press the shaft in", Kind::FORCE, "N", ("N", 1.))];
    const BEARING: &[Bound] = &[Bound { id: "life", name: "Basic rating life, L10h", most: false, kind: Kind::TIME, unit: "h", said: ("h", 3600.) }, least("static", "Static safety factor, C0 / P0")];
    const SPRING: &[Bound] = &[least("strength", "Safety factor, shear in the wire"), Bound { id: "solid", name: "Deflection left before the coils touch", most: false, kind: Kind::LENGTH, unit: "mm", said: MM }, most("move", "Deflection", Kind::LENGTH, "mm", MM)];
    const GAP: &[Bound] = &[Bound { id: "least", name: "Smallest gap, hot or cold", most: false, kind: Kind::LENGTH, unit: "mm", said: MM }, most("most", "Largest gap, hot or cold", Kind::LENGTH, "mm", MM)];
    const TAP: &[Bound] = &[least("holds", HOLDS), least("first", RATIO)];
    const CHAIN: &[Bound] = &[least("ratio", "Allowed temperature rise / actual rise"), most("junction", "Junction temperature", Kind::HEAT, "°C", ("°C", 1.)), most("case", "Case temperature", Kind::HEAT, "°C", ("°C", 1.)), most("sink", "Sink temperature", Kind::HEAT, "°C", ("°C", 1.))];
    const HERTZ: &[Bound] = &[least("yield", "Safety factor against first yield under the surface"), most("pressure", "Largest contact pressure", Kind::PRESSURE, "MPa", ("Pa", 1.)), most("shear", "Largest shear under the surface", Kind::PRESSURE, "MPa", ("Pa", 1.))];
    const COOL: &[Bound] = &[most("temp", "Temperature at the time", Kind::HEAT, "°C", ("°C", 1.)), most("end", "Steady end temperature", Kind::HEAT, "°C", ("°C", 1.)), Bound { id: "up", name: "Time until it warms up to the limit", most: false, kind: Kind::TIME, unit: "s", said: ("s", 1.) }, most("down", "Time until it cools down to the limit", Kind::TIME, "s", ("s", 1.))];
    const PIPE: &[Bound] = &[most("drop", "Pressure drop, all of it", Kind::PRESSURE, "kPa", ("Pa", 1.)), most("speed", "Mean speed", Kind::SPEED, "m/s", ("m/s", 1.))];
    match id { "beam" => BEAM, "bolt" => BOLT, "shaft" => SHAFT, "line" => LINE, "cases" => CASES, "pull" => PULL, "wind" => WIND, "tired" => TIRED, "column" => COLUMN, "tube" => TUBE, "plate" => PLATE, "stress" => STRESS, "weld" => WELD, "wall" => WALL, "press" => PRESS, "tap" => TAP, "bearing" => BEARING, "spring" => SPRING, "gap" => GAP, "chain" => CHAIN, "hertz" => HERTZ, "cool" => COOL, "pipe" => PIPE, _ => &[] }
}

/// The boxes of a sum that a sheet asks for, as the choices stand.
pub fn fields<'a>(sum: &'static Sum, given: &'a dyn Fn(&str) -> String) -> impl Iterator<Item = &'static Field> + 'a {
    sum.fields.iter().filter(move |f| !ASIDE.contains(&f.id) && !matches!(f.ask, Ask::Material) && shown(sum, f, given))
}

pub fn words(a: &Ask) -> Vec<&'static str> {
    match a {
        Ask::Choice(c) => c.to_vec(),
        Ask::Material => MATERIALS.iter().map(|m| m.name).collect(),
        // What came later stands behind "Other", so that the places of the older ones stay.
        Ask::Thread => THREADS.iter().map(|t| t.0).chain([OWN]).chain(MORE.iter().map(|t| t.0)).collect(),
        Ask::Class => CLASSES.iter().map(|t| t.0).chain([OWN]).chain(GRADES.iter().map(|g| g.name)).collect(),
        Ask::Number { .. } => vec![],
    }
}

/// The words of a choice with their places, as a list shows them: the one to enter values by hand at the end.
pub fn listed_words(a: &Ask) -> Vec<(usize, &'static str)> {
    let (own, mut all): (Vec<_>, Vec<_>) = words(a).into_iter().enumerate().partition(|w| w.1 == OWN);
    all.extend(own);
    all
}

/// A value as a person wrote it, with the unit that stood beside the box when they wrote none.
pub fn said(f: &Field, v: &str) -> String {
    let v = v.trim();
    match &f.ask {
        Ask::Number { unit, .. } => with_unit(v, unit),
        a => v.parse::<usize>().ok().and_then(|i| words(a).get(i).copied()).unwrap_or_default().into(),
    }
}

pub(crate) fn with_unit(v: &str, unit: &str) -> String {
    let bare = v.parse::<f64>().is_ok() || !v.contains(|c: char| c.is_alphabetic() || matches!(c, '%' | '°' | '"'));
    if bare && !unit.is_empty() && !v.is_empty() { format!("{v} {unit}") } else { v.into() }
}

/// The material as a person typed it, or took it from [`KNOWN`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    pub name: String,
    /// Where the values are from. Without it nothing is checked.
    pub source: String,
    pub e: String,
    pub yields: String,
    pub density: String,
    pub nu: String,
    /// The same every way: no fibres, no weave, no printed layers. Nobody said so yet when there is nothing.
    pub same: Option<bool>,
}

/// Materials with a published source: name, E, yield stress, density, Poisson's ratio, source, and the thickness in mm that
/// the yield stress holds over and up to. The yield stress is the
/// least one that the standard allows, so it goes with a thickness. Read at the pages that are named, not in the standard:
/// our own notes, not part of this tree
pub const KNOWN: [(&str, &str, &str, &str, &str, &str, (f64, f64)); 11] = [
    ("Steel S235, up to 16 mm thick", "210 GPa", "235 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2: metinvestholding.com/en/products/steel-grades/s235jr. E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (0., 16.)),
    ("Steel S235, over 16 to 40 mm thick", "210 GPa", "225 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2: metinvestholding.com/en/products/steel-grades/s235jr. E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (16., 40.)),
    ("Steel S235, over 40 to 100 mm thick", "210 GPa", "215 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2: metinvestholding.com/en/products/steel-grades/s235jr. E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (40., 100.)),
    ("Steel S275, up to 16 mm thick", "210 GPa", "275 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (0., 16.)),
    ("Steel S275, over 16 to 40 mm thick", "210 GPa", "265 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (16., 40.)),
    ("Steel S275, over 40 to 63 mm thick", "210 GPa", "255 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (40., 63.)),
    ("Steel S275, over 63 to 80 mm thick", "210 GPa", "245 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (63., 80.)),
    ("Steel S355, up to 16 mm thick", "210 GPa", "355 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (0., 16.)),
    ("Steel S355, over 16 to 40 mm thick", "210 GPa", "345 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (16., 40.)),
    ("Steel S355, over 40 to 63 mm thick", "210 GPa", "335 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (40., 63.)),
    ("Steel S355, over 63 to 80 mm thick", "210 GPa", "325 MPa", "7.85 g/cm³", "0.3", "Minimum yield strength for this thickness, EN 10025-2, with E and ν: steelconstruction.info/topics/design/steel-material-properties. Density: orangebook.arcelormittal.com/node/178", (63., 80.)),
];

type Slot = fn(&mut Made) -> &mut String;
/// The boxes of the material: its key in the file, its name, and where it is kept.
pub const MADE: [(&str, &str, Slot); 6] = [
    ("material", "Material", |m| &mut m.name),
    ("source", "Source of material properties", |m| &mut m.source),
    ("E", "Elastic modulus E, in GPa", |m| &mut m.e),
    ("yield", "Yield strength, in MPa", |m| &mut m.yields),
    ("density", "Density, in g/cm³ (optional)", |m| &mut m.density),
    ("poisson", "Poisson's ratio (0.3 is assumed if left empty)", |m| &mut m.nu),
];

impl Made {
    /// The one of the list that this is, untouched.
    fn listed(&self) -> Option<usize> {
        (0..KNOWN.len()).find(|i| Made::known(*i) == *self)
    }

    /// Whether the yield stress belongs to a piece of this thickness. Thicker ones have less.
    fn suits(&self, mm: f64) -> Result<Option<String>, String> {
        // A listed steel stays one when another value of it, such as its density, was typed over: its yield strength is
        // still the one of the list, from the same source, and holds only for its thickness. Another source is the person's.
        let same_yield = |k: &(&str, &str, &str, &str, &str, &str, (f64, f64))| read(&self.yields, Kind::PRESSURE, "MPa").ok() == read(k.2, Kind::PRESSURE, "MPa").ok();
        let Some(k) = self.listed().map(|i| KNOWN[i]).or_else(|| KNOWN.iter().find(|k| k.0 == self.name.trim() && k.5 == self.source.trim() && same_yield(k)).copied()) else {
            return Ok(Some(format!("The yield strength of a metal often drops with thickness. This part is {} thick. Check that the value you entered applies to that thickness. Statics cannot check it.", crate::sheet::mm(mm))));
        };
        if mm <= k.6.1 {
            return Ok(None);
        }
        let grade = k.0.split(',').next().unwrap_or(k.0);
        let right = KNOWN.iter().find(|o| o.0.starts_with(grade) && o.6.0 < mm && mm <= o.6.1);
        Err(format!("This part is {} thick. The yield strength of \"{}\" does not apply at that thickness. {}", crate::sheet::mm(mm), k.0, right.map_or_else(|| "The source has no value for that thickness. Enter the value from your material certificate.".into(), |r| format!("Select \"{}\", or enter the value from your material certificate.", r.0))))
    }

    pub fn known(i: usize) -> Made {
        let k = KNOWN[i.min(KNOWN.len() - 1)];
        Made { name: k.0.into(), source: k.5.into(), e: k.1.into(), yields: k.2.into(), density: k.3.into(), nu: k.4.into(), same: Some(true) }
    }

    /// Whether these are still the values of the source that Statics named, and not typed over.
    fn from_list(&self) -> bool {
        self.listed().is_some()
    }

    fn work(&self) -> Result<Material, String> {
        if self.name.trim().is_empty() {
            return Err("Enter a material.".into());
        }
        if self.source.trim().is_empty() {
            return Err(format!("Enter the source of the properties of {}.", self.name.trim()));
        }
        match self.same {
            None => return Err(format!("Say whether {} is isotropic.", self.name.trim())),
            Some(false) => return Err(format!("{} is not isotropic: it has fibers, a weave or layers. These calculations are valid only for isotropic materials. Here they would be unconservative.", self.name.trim())),
            Some(true) => {}
        }
        let v = |name: &str, t: &str, kind, unit| read(t, kind, unit).map_err(|e| format!("{name}: {e}")).and_then(|v| if v > 0. { Ok(v) } else { Err(format!("{name} must be greater than 0.")) });
        let nu = if self.nu.trim().is_empty() { 0.3 } else { read(&self.nu, Kind::NUMBER, "").map_err(|e| format!("Poisson's ratio: {e}"))? };
        if !(0. ..0.5).contains(&nu) {
            return Err("Poisson's ratio must be between 0 and 0.5.".into());
        }
        let m = Material {
            name: "This material",
            e: v("Elastic modulus E", &self.e, Kind::PRESSURE, "GPa")?,
            yields: v("Yield stress", &self.yields, Kind::PRESSURE, "MPa")?,
            density: if self.density.trim().is_empty() { f64::NAN } else { v("Density", &self.density, Kind::DENSITY, "g/cm³")? },
            grows: f64::NAN,
            nu,
            fibres: false,
            source: "",
        };
        // "210000" typed for MPa into the box for GPa. Diamond has 1200 GPa, osmium 22.6 g/cm³, and no foam is meant here.
        if m.e > 1.5e12 {
            return Err(format!("An elastic modulus of {} is higher than that of any solid. Check the unit.", with_unit(self.e.trim(), "GPa")));
        }
        if m.density > 25_000. || m.density < 10. {
            return Err(format!("A density of {} is outside the range for solids. Check the unit.", with_unit(self.density.trim(), "g/cm³")));
        }
        // "210" typed as MPa, or a yield stress as GPa. No solid gives way at a tenth of its stiffness.
        if m.yields * 10. > m.e {
            return Err(format!("A yield strength of {} does not fit an elastic modulus of {}. Check both units.", with_unit(&self.yields, "MPa"), with_unit(&self.e, "GPa")));
        }
        Ok(m)
    }
}

/// One sum of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub kind: &'static str,
    pub name: String,
    /// Where the load and the sizes are from.
    pub why: String,
    /// By the id of its box, as typed. A choice is the number of its place.
    pub given: BTreeMap<&'static str, String>,
    pub limits: BTreeMap<&'static str, String>,
    /// The document or drawing in which a person checked what this sum does not, by the id of its point in `POINTS` or `LATER`.
    pub seen: BTreeMap<&'static str, String>,
    /// Why a point does not apply here, in the words of a person.
    pub waived: BTreeMap<&'static str, String>,
    /// The sizes of a tolerance stack, as typed. Nothing for the other calculations.
    pub chain: Vec<Row>,
    /// What had no unit in the file. See [`crate::nounit`].
    pub bare: Bare,
}

/// A point that a person closed. Statics did not check it, so a sheet with one is never green.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub what: &'static str,
    /// It does not apply, with the reason. Else it was checked in this document.
    pub waived: bool,
    pub words: String,
}

/// The text without its fillers, and nothing when it says that nobody checked.
fn meant(words: &str, never: &[&str]) -> String {
    let t = one_line(words).to_lowercase().replace('’', "'");
    if never.iter().chain(&["tbd", "todo", "to do", "to be ", "not yet", "not check", "unchecked", "not done", "not looked", "don't know", "not know", "nobody", "no one", "skipped", "no time", "later", "not applicable", "?"]).any(|w| t.contains(w)) {
        return String::new();
    }
    t.split(|c: char| !c.is_alphanumeric()).filter(|w| !matches!(*w, "" | "ok" | "yes" | "no" | "done" | "na" | "n" | "a" | "none" | "fine" | "checked" | "it")).collect::<Vec<_>>().join(" ")
}

/// Whether a text names a document, such as "FEA-112", "Eurocode 3" or "see fatigue calculation 12-3". This only catches a
/// slip: whatever it says, the sheet is not green by it.
pub fn places_it(words: &str) -> bool {
    meant(words, &["never", "did not", "didn't"]).chars().filter(|c| c.is_alphanumeric()).count() >= 3
}

/// Whether a text gives a reason why a point does not apply.
pub fn gives_reason(words: &str) -> bool {
    let t = meant(words, &["never c", "does not apply"]);
    t.len() >= 8 && t.contains(' ')
}

/// The points of a sum that a person may close: their ids and their names.
pub fn points(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    POINTS.iter().chain(LATER).filter(move |p| p.0 == kind).map(|p| (p.1, p.2))
}

impl Check {
    /// Numbers begin empty, so none is in a report that nobody typed.
    pub fn new(kind: &'static str) -> Check {
        let given = SUMS.iter().filter(|s| s.id == kind).flat_map(|s| s.fields).filter(|f| !matches!(f.ask, Ask::Number { .. } | Ask::Material)).map(|f| (f.id, start(f))).collect();
        Check { kind, name: String::new(), why: String::new(), given, limits: BTreeMap::new(), seen: BTreeMap::new(), waived: BTreeMap::new(), chain: vec![], bare: Bare::default() }
    }

    pub fn is_stack(&self) -> bool {
        self.kind == STACK
    }

    /// The name of the calculation.
    pub fn title(&self) -> &'static str {
        if self.is_stack() { "Tolerance stack" } else { self.sum().name }
    }

    /// What the calculation does not include.
    pub fn leaves_out(&self) -> &'static [&'static str] {
        if self.is_stack() { &STACK_LEAVES } else { self.sum().leaves_out }
    }

    pub fn sum(&self) -> &'static Sum {
        SUMS.iter().find(|s| s.id == self.kind).unwrap_or(&SUMS[0])
    }

    pub fn value(&self, id: &str) -> String {
        match id {
            id if ASIDE.contains(&id) => "1".into(),
            // Sheets from before it was asked for: room is left for the weight, and of the others nobody said anything.
            "weight" | "change" | "surface" | "at" | "cases" | "heat" => self.given.get(id).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| "0".into()),
            // A joint from before the clamped parts and the preload could be entered has C and a torque.
            "layout" | "tight" | "parts" | "head_by" | "nut_by" | "pry_by" | "fat_by" | "nut_d" | "pry_d" | "pry_wall" | "slip_by" | "cut_n" | "cut_at" | "end" | "m1" | "m2" | "m3" | "m4" | "m5" if self.kind == "bolt" => self.given.get(id).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| "0".into()),
            // A bearing from before its two loads could be entered has P.
            "by" if self.kind == "bearing" => self.given.get(id).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| "0".into()),
            _ => self.given.get(id).cloned().unwrap_or_default(),
        }
    }

    /// The thickness that the yield stress goes by, in mm.
    fn thick(&self) -> Option<f64> {
        crate::sums::thickness(self.kind, &|id| self.value(id))
    }
}

/// The part that the sheet is about, by its name beside the sheet and the SHA-256 that it had.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub file: String,
    pub sha256: String,
}

/// The three roles of the record, in the order of its lines.
pub const ROLES: [&str; 3] = ["Prepared by", "Checked by", "Approved by"];

/// Who checked or approved, on which day, and for which result: its [`Sheet::result_mark`].
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub who: (String, String),
    pub mark: String,
}

/// In place of the mark of a result: the name or the date was typed after the result had changed, and that approves nothing.
pub const LATE: &str = "entered after a change";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub company: String,
    /// Who checked it. Older files had only this one name.
    pub by: String,
    /// Who prepared it and who approved it.
    pub prepared: String,
    pub approved: String,
    /// The dates of prepared, checked and approved, as typed. Empty until a person types one.
    pub dates: [String; 3],
    /// Which result the names of checked and approved were given for: its [`Sheet::result_mark`]. Empty when the file does not say,
    /// as in one from an older Statics, and [`LATE`] when the name or the date was typed after the result had changed.
    pub marks: [String; 2],
    /// What stood there before that was typed. It is not in the file: it is for a letter that is typed and taken back.
    pub late: [Option<Given>; 2],
    pub part: Option<About>,
    /// The sizes of that part, to name what moved when its file is another one. Older sheets have none. See [`Sheet::sizes`].
    pub measures: Option<Measures>,
    pub made: Made,
    pub checks: Vec<Check>,
    /// The values of the material that had no unit in the file.
    pub bare: Bare,
}

/// What one sum of a sheet came to.
#[derive(Clone, Debug, Default)]
pub struct Judged {
    pub outs: Vec<Out>,
    pub notes: Notes,
    /// Why there is no result at all.
    pub refused: Option<String>,
    pub verdicts: Vec<Verdict>,
    /// What a person closed, by a document or by a reason.
    pub elsewhere: Vec<Word>,
}

/// The name of a line in the file: what is in its brackets, or all of it.
fn in_brackets(k: &str) -> &str {
    k.strip_suffix(']').and_then(|k| k.rsplit_once('[')).map_or(k, |k| k.1)
}

fn one_line(s: &str) -> String {
    s.split(|c: char| c.is_control()).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

impl Sheet {
    /// What a person says about each point of a sum that they closed, with the place of the sum. The words can be newer than the check:
    /// they have the name under Checked by only while that name is for the result of now.
    pub fn statements(&self, judged: &[Judged], now: &Now) -> Vec<(usize, String)> {
        if judged.iter().all(|j| j.elsewhere.is_empty()) {
            return vec![];
        }
        let who = Some(self.by.trim()).filter(|b| !b.is_empty() && !self.stale(now)[0]).unwrap_or("the author of the sheet");
        judged.iter().enumerate().flat_map(|(n, j)| j.elsewhere.iter().map(move |w| (n, self.statement(n, w, who)))).collect()
    }

    /// One sentence that cannot be read as ours.
    fn statement(&self, n: usize, w: &Word, who: &str) -> String {
        format!("{}, {}: {}: {}. Stated by {who}.", self.label(n), w.what, if w.waived { "does not apply" } else { "document given" }, w.words.trim_end_matches('.'))
    }

    /// The place of a sum in the report: its number, and its name.
    pub fn label(&self, n: usize) -> String {
        let c = &self.checks[n];
        format!("{} {}", n + 1, if c.name.trim().is_empty() { c.title() } else { c.name.trim() })
    }

    /// What is wrong or missing in the material that this calculation uses. None as well when it uses none.
    pub fn material_lacks(&self, n: usize) -> Option<String> {
        if self.has_material(n) { self.made_for(n).work().err() } else { None }
    }

    pub fn judge(&self, n: usize) -> Judged {
        let c = &self.checks[n];
        if c.is_stack() {
            return self.judge_stack(n);
        }
        let sum = c.sum();
        let given = |id: &str| c.value(id);
        let worked = || {
            if let Some(f) = fields(sum, &given).find(|f| !matches!(f.ask, Ask::Number { .. }) && said(f, &c.value(f.id)).is_empty()) {
                return Err(format!("Select: {}.", f.name));
            }
            if let Some(why) = self.without_unit(n) {
                return Err(why);
            }
            let own = if sum.fields.iter().any(|f| matches!(f.ask, Ask::Material)) { Some(self.made_for(n).work()?) } else { None };
            let of = match (&own, c.thick()) {
                (Some(_), Some(mm)) => self.made.suits(mm)?,
                (Some(_), None) if c.value("section") == "5" => Some("The yield strength of a metal often drops with thickness. The wall thickness of this section is not known. Check that the value you entered applies to it.".into()),
                _ => None,
            };
            full(sum, &given, own.as_ref()).map(|(outs, mut notes)| {
                notes.said.extend(of);
                (outs, notes)
            })
        };
        let mut j = match worked() {
            Ok((outs, notes)) => Judged { outs: outs.into_iter().filter(|o| !ASIDE_OUT.contains(&o.id)).collect(), notes, ..Judged::default() },
            Err(e) => Judged { refused: Some(e), ..Judged::default() },
        };
        let place = vec![self.label(n)];
        let mut unasked = vec![];
        for b in bounds(c.kind) {
            let typed = c.limits.get(b.id).map_or("", |t| t.trim());
            if typed.is_empty() {
                // Nobody asked for it, and it is worked out: a joint that slips at once is said beside the bolt that holds.
                let at_one = |o: &Out| j.notes.worst(o).map_or(o.value, |w| w.0) < 1.;
                let tired = b.id == "yield" && j.outs.iter().any(|o| o.id == "fatigue");
                // Where the shear of the bolts was worked out, a joint may slip: what holds it then has limits of its own.
                let may = b.id == "slip" && j.outs.iter().any(|o| o.id == "cut");
                let low = j.outs.iter().find(|o| o.id == b.id).filter(|o| !b.most && b.kind == Kind::NUMBER && !may && !matches!(b.id, "static" | "seat" | "thread" | "cycles" | "plate" | "cut" | "both" | "bear") && (b.id != "fatigue" || c.kind == "tired") && j.notes.stop(o.id).is_none() && (tired || at_one(o)));
                if let Some(o) = low {
                    let found = with_worst(&j.notes, o, |v| four(v / b.said.1, b.said.0));
                    let why = if at_one(o) { "That is below 1 with the neglected effects." } else { "The fatigue check does not cover yield on the first cycle." };
                    unasked.push(Verdict { place: place.clone(), what: b.name.into(), value: Some(o.value), answer: Answer::NotChecked(format!("The value is {found}. {why} No limit was set for it.")), found, least: None, most: None, unit: String::new() });
                }
                continue;
            }
            // A temperature is read as a number of degrees, so °F and K would come out wrong.
            let limit = self.limit_without_unit(n, b.id, b.unit).map_or(Ok(()), Err).and_then(|()| (if b.kind == Kind::HEAT && typed.contains(['F', 'K', 'k']) { Err("type the temperature in °C. A temperature in °F or K is not read here.".to_string()) } else { read(typed, b.kind, b.unit) }).map_err(|e| format!("The limit cannot be read: {e}")).and_then(|v| if v > 0. || c.kind == "gap" { Ok(v / b.said.1) } else { Err("The limit has to be more than 0.".into()) }))
                // A ratio, and 75 for 75 % would pass every bolt.
                .and_then(|v| if b.id == "use" && v > 1.2 { Err(format!("The limit is a ratio: 0.75 means 75 %. {typed} is more than the proof load.")) } else { Ok(v) });
            let found = j.outs.iter().find(|o| o.id == b.id).filter(|o| j.notes.stop(o.id).is_none());
            let value = found.map(|o| o.value / b.said.1);
            let (answer, line) = match (&j.refused, limit) {
                (_, Err(e)) => (Answer::NotChecked(e), None),
                (Some(e), Ok(l)) => (Answer::NotChecked(e.clone()), Some(l)),
                (None, Ok(l)) => (self.hold(b, value, l, &j), Some(l)),
            };
            // A limit below 1 allows what the sum says will fail: yield by von Mises or by maximum shear, fatigue, proof load,
            // the load at which a tapped hole or its screw breaks, buckling, a weld throat and a weld leg under the least size, the wire of a spring, and a bearing over its static rating. Above its critical speed a shaft may run on purpose,
            // and a joint may be allowed to slip or to open: whirl, slip and open are the only factors left out. What the bolts and the holes do then is a
            // point of its own that a limit for slip does not close.
            let low = found.filter(|o| answer == Answer::Held && matches!(b.id, "weak" | "hook" | "side" | "yield" | "tresca" | "fatigue" | "proof" | "buckle" | "strength" | "size" | "static" | "holds" | "first" | "ratio" | "seat" | "thread" | "cycles" | "plate" | "cut" | "both" | "bear") && j.notes.worst(o).map_or(o.value, |w| w.0) < 1.);
            let answer = low.map_or(answer, |o| if b.id == "first" { Answer::NotChecked(format!("The value is {}. Below 1 a thread strips before the screw breaks, and the limit that was set allows it.", with_worst(&j.notes, o, |v| four(v, "")))) } else { Answer::NotChecked(format!("The value is {}. That is below 1 with the neglected effects. The calculated strength is exceeded, and the limit that was set allows it.", with_worst(&j.notes, o, |v| four(v / b.said.1, b.said.0)))) });
            let (least, most) = if b.most { (None, line) } else { (line, None) };
            j.verdicts.push(Verdict { place: place.clone(), what: b.name.into(), value, found: found.map(|o| with_worst(&j.notes, o, |v| four(v / b.said.1, b.said.0))).unwrap_or_default(), least, most, unit: b.said.0.into(), answer });
        }
        if j.verdicts.is_empty() {
            j.verdicts.push(Verdict { place: place.clone(), what: sum.name.into(), value: None, found: String::new(), least: None, most: None, unit: String::new(), answer: Answer::NotChecked(j.refused.clone().unwrap_or_else(|| "No limit was set. Enter at least one limit.".into())) });
        }
        j.verdicts.append(&mut unasked);
        // What is on the shaft only counts where its critical speed was asked for.
        j.notes.missed.retain(|m| m.id != "mass" || c.limits.get("whirl").is_some_and(|l| !l.trim().is_empty()));
        // What can break it before that does. A limit of its own answers it, or the word of a person, which stays their word.
        for m in &j.notes.missed {
            let of = |all: &BTreeMap<&'static str, String>| one_line(all.get(m.id).map_or("", |w| w));
            let (seen, waived) = (of(&c.seen), of(&c.waived));
            if c.limits.get(m.id).is_some_and(|l| !l.trim().is_empty()) {
                continue;
            } else if !m.worked && (places_it(&seen) || gives_reason(&waived)) {
                let seen_it = places_it(&seen);
                j.elsewhere.push(Word { what: m.name, waived: !seen_it, words: if seen_it { seen } else { waived } });
                continue;
            }
            let why = if m.worked || seen.is_empty() && waived.is_empty() { m.why.clone() } else if !seen.is_empty() { format!("{} \"{seen}\" does not name a document.", m.why) } else { format!("{} \"{waived}\" does not say why it does not apply.", m.why) };
            j.verdicts.push(Verdict { place: place.clone(), what: m.name.into(), value: None, found: String::new(), least: None, most: None, unit: String::new(), answer: Answer::NotChecked(why) });
        }
        j
    }

    /// The tolerance stack: the gap that the sizes come to, and the worst case held against the limits that were entered.
    fn judge_stack(&self, n: usize) -> Judged {
        let c = &self.checks[n];
        let place = vec![self.label(n)];
        let gap = Some(c.value("gap").trim().to_string()).filter(|g| !g.is_empty()).unwrap_or_else(|| "Gap".into());
        let none = |why: String| Verdict { place: place.clone(), what: gap.clone(), value: None, found: String::new(), least: None, most: None, unit: String::new(), answer: Answer::NotChecked(why) };
        let worked = self.without_unit(n).map_or(Ok(()), Err).and_then(|()| stack::sizes(&c.chain)).and_then(|s| {
            let warm = stack::warm(&c.chain, &c.value("cold"), &c.value("hot"))?;
            Ok((stack::states(&s, &warm)?, stack::shares_of(&s), s, warm))
        });
        let (states, shares, sizes, warm) = match worked {
            Ok(s) => s,
            Err(e) => return Judged { verdicts: vec![none(e.clone())], refused: Some(e), ..Judged::default() },
        };
        let out = |id: &'static str, name: String, mm: f64, how: &'static str| Out { id, name, value: mm * 1e-3, kind: Kind::LENGTH, how, grade: Grade::Plain, turns: false };
        let st = &states[0].low.stack;
        let own = warm.iter().any(|w| w.own);
        let mut outs = vec![
            out("nominal", format!("{gap}, nominal"), st.nominal, "gap = sum of (direction × nominal size)"),
            out("worst_least", format!("{gap}, worst case, smallest"), st.worst_least, "gap − sum of half the tolerance range of each size"),
            out("worst_most", format!("{gap}, worst case, largest"), st.worst_most, "gap + sum of half the tolerance range of each size"),
            out("rss_least", format!("{gap}, statistical (RSS), smallest"), st.rss_least, "gap − square root of the sum of squares of half the tolerance range of each size"),
            out("rss_most", format!("{gap}, statistical (RSS), largest"), st.rss_most, "gap + square root of the sum of squares of half the tolerance range of each size"),
        ];
        for s in states.iter().skip(1) {
            let [moves, moves_most, least, most] = s.ids;
            let how = "sum of (direction × α·L·ΔT), ΔT from 20 °C";
            if own {
                outs.push(out(moves, format!("Change of the gap {}, smallest gap", s.name), s.low.moves, how));
                outs.push(out(moves_most, format!("Change of the gap {}, largest gap", s.name), s.high.moves, how));
            } else {
                outs.push(out(moves, format!("Change of the gap {}", s.name), s.low.moves, how));
            }
            outs.push(out(least, format!("{gap}, worst case, smallest, {}", s.name), s.worst(true), "smallest worst case at 20 °C + change of the gap"));
            outs.push(out(most, format!("{gap}, worst case, largest, {}", s.name), s.worst(false), "largest worst case at 20 °C + change of the gap"));
        }
        let mut j = Judged { outs, ..Judged::default() };
        j.notes.said = st.said.clone();
        if !warm.is_empty() {
            let each = sizes.iter().zip(&warm).map(|(s, w)| format!("{} {} µm/m/K{}, {} to {} °C", if s.name.is_empty() { "a size" } else { &s.name }, number(w.alpha * 1e6), w.listed.map_or(String::new(), |m| format!(" ({m})")), number(w.cold), number(w.hot))).collect::<Vec<_>>().join("; ");
            j.notes.said.push(format!("Growth with temperature from 20 °C: {each}. A limit has to hold at 20 °C, at the lowest and at the highest temperature. RSS is at 20 °C."));
            if own {
                j.notes.said.push("A size with temperatures of its own can be cold while the others are warm, and the other way round. Two sizes with the same temperatures of their own are taken apart too. Each limit is held against the worst mix. Leave its own temperatures empty when a size is always as warm as the stack. For sizes that are always as warm as each other, write the same group behind their temperatures, as in 20..90 °C, group A.".into());
                for (i, w) in warm.iter().enumerate() {
                    // Each group once, with its first size.
                    if let Some(g) = w.group.as_ref().filter(|_| !warm[..i].iter().any(|o| o.with(w))) {
                        let names: Vec<&str> = sizes.iter().zip(&warm).filter(|(_, o)| o.with(w)).map(|(s, _)| if s.name.is_empty() { "a size" } else { s.name.as_str() }).collect();
                        j.notes.said.push(format!("Taken as always equally warm, as entered with group {g}: {}.", names.join(", ")));
                    }
                }
            }
        }
        if !shares.is_empty() {
            let rows = shares.iter().map(|s| vec![if s.name.is_empty() { "A size without a name".into() } else { s.name.clone() }, stack::percent(s.worst), stack::percent(s.variance), write(s.half * 1e-3, Kind::LENGTH)]).collect();
            j.notes.rows = Some(Rows { title: Rows::SIZES.into(), head: ["Size", "Share of the worst case", "Share of the variance (RSS)", "Half of its tolerance range"].map(String::from).into(), rows });
        }
        let limit = |id: &'static str| -> Option<Result<f64, String>> {
            let t = c.limits.get(id).map_or("", |t| t.trim());
            (!t.is_empty()).then(|| self.limit_without_unit(n, id, "mm").map_or(Ok(()), Err).and_then(|()| stack::mm_of(t).map_err(|e| format!("The limit cannot be read: {e}"))))
        };
        let (least, most) = (limit("least"), limit("most"));
        let mut asked = false;
        for (id, what, l) in [("least", "smallest gap, worst case", least), ("most", "largest gap, worst case", most)] {
            let Some(l) = l else { continue };
            asked = true;
            let (limit, (at, answer)) = match l {
                Ok(l) => (Some(l), stack::judge_states(&states, l, id == "least").unwrap_or((0, Answer::NotChecked("There is no stack to check.".into())))),
                Err(e) => (None, (0, Answer::NotChecked(e))),
            };
            let s = &states[at];
            let worst = s.worst(id == "least");
            let found = if warm.is_empty() { write(worst * 1e-3, Kind::LENGTH) } else { format!("{}, {}", write(worst * 1e-3, Kind::LENGTH), s.name) };
            let (least, most) = if id == "least" { (limit, None) } else { (None, limit) };
            j.verdicts.push(Verdict { place: place.clone(), what: format!("{gap}, {what}"), value: Some(worst), found, least, most, unit: "mm".into(), answer });
        }
        if !asked {
            j.verdicts.push(none(match stack::judge(st, None, None) { Answer::NotChecked(w) => w, _ => String::new() }));
        }
        j
    }

    fn hold(&self, b: &Bound, value: Option<f64>, limit: f64, j: &Judged) -> Answer {
        if let Some(why) = j.notes.stop(b.id) {
            return Answer::NotChecked(why.into());
        }
        let Some(v) = value else {
            return Answer::NotChecked(match b.id {
                "open" => "There is no tensile load on the joint, so separation was not checked. Enter the load if there is one.".into(),
                "seat" => "Set \"Pressure under the head\" to \"Work it out\" and enter the bearing face, the hole and the permitted pressure.".into(),
                "thread" => "Set \"Thread stripping\" to \"Work it out\" and enter the engaged length and the yield strength of the nut or the tapped part.".into(),
                "cycles" => "Set \"Fatigue of the bolt\" to a method and enter the smallest load of a cycle. When the load does not change there is nothing to check, so leave this limit empty.".into(),
                "plate" => "Set \"Prying\" to \"Work it out\" and enter the plate. It is listed when \"Pressure under the head\" is worked out. Without a tensile load there is nothing to check, so leave this limit empty.".into(),
                "cut" | "both" | "bear" => "Set \"If the joint slips\" to \"Work it out\" and enter the plate and the hole. Without a shear load there is nothing to check, so leave this limit empty.".into(),
                "slip" => "There is no shear load on the joint, so slip was not checked. Enter the load if there is one.".into(),
                "fatigue" => j.notes.missed.iter().find(|m| m.id == "fatigue").map_or("There is no bending moment and the torque is steady, so there is no cyclic load. Fatigue was not checked.".into(), |m| m.why.clone()),
                "push" => "Enter the highest coefficient of friction while it is pressed in. The one that holds the fit is the lowest, so it is not used here.".into(),
                "mass" => "Enter the mass on the shaft and its distance from the first bearing.".into(),
                "shakes" => "Enter the mass that the beam carries, or 0 when it carries none, and the density of the material.".into(),
                "holds" => "Enter the tensile load in the screw. Without it there is nothing to hold its strength against.".into(),
                "stiff" => "Load 1 is at a support, so it moves nothing and there is no stiffness there.".into(),
                "twist" => "Enter the length under torque. Without a torque there is no twist to check.".into(),
                "static" => "Enter C0 with the radial and axial load, and X0 and Y0 when there is an axial load.".into(),
                "strength" => "Enter the tensile strength of the wire, and the allowed part of it or the kind of the wire.".into(),
                "weak" | "hook" => "Enter the tensile strength and the kind of the wire.".into(),
                "side" => "Enter the radius of the side bend where the hook leaves the body, and the tensile strength and the kind of the wire.".into(),
                "clear" => "Enter the diameter of the pin inside of the spring.".into(),
                "solid" => "Enter the free length of the spring.".into(),
                "move" => "The working deflection was entered and not worked out. Hold the deflection that is left against a limit.".into(),
                "up" | "down" => "The temperature that is held against is reached the other way, or not at all, so this time is not worked out. Check the starting temperature, the temperature round the body and the limit.".into(),
                _ => "Enter the density of the material.".into(),
            });
        };
        // All that a sum leaves out makes it worse, so what is over its limit already stays over it.
        let near = (v.abs() * NEAR).max(j.notes.near / b.said.1);
        if if b.most { v - near > limit } else { v + near < limit } {
            return Answer::Crossed;
        }
        if let Some(why) = j.notes.open(b.id) {
            return Answer::NotChecked(why.into());
        }
        let (part, why) = j.notes.doubt(b.id).filter(|d| d.0 > NEAR).unwrap_or((NEAR, "It is within half a percent of its limit.".into()));
        let (least, most) = if b.most { (None, Some(limit)) } else { (Some(limit), None) };
        hold(v, (v.abs() * part.max(NEAR)).max(near), least, most, &why)
    }

    // ---------- as text

    pub fn to_text(&self) -> String {
        // A box that was emptied keeps its line while the old date stands there: the next name in it is not of that day.
        let marks = [0, 1].map(|n| if self.signed(n) == ("", "") { "" } else { self.marks[n].as_str() });
        let first = if marks.iter().all(|m| m.is_empty()) { FIRST } else { FIRST_MARKED };
        let mut s = format!("{first}\n\n");
        let mut line = |k: &str, v: &str| s += &format!("{}\n", format!("{k} = {}", one_line(v)).trim_end());
        line("title", &self.title);
        line("company", &self.company);
        // The names of the record are written only when there is one, so that a sheet without them reads as it always did.
        let signed = [("prepared by", &self.prepared), ("prepared on", &self.dates[0]), ("by", &self.by), ("checked on", &self.dates[1]), ("approved by", &self.approved), ("approved on", &self.dates[2])];
        for (k, v) in signed {
            if k == "by" || !v.trim().is_empty() {
                line(k, v);
            }
        }
        for (k, mark) in ["checked for", "approved for"].into_iter().zip(marks) {
            if !mark.is_empty() {
                line(k, mark);
            }
        }
        if let Some(p) = &self.part {
            line("part", &p.file);
            line("part sha256", &p.sha256);
            // Sizes of another file than this one are left out: they would name the wrong change.
            if let Some(m) = self.sizes() {
                m.lines().iter().for_each(|(k, v)| line(k, v));
            }
        }
        let (mut made, units) = (self.made.clone(), self.stated());
        // Only a sheet with values that have no unit has this line, so the others stay as they always were.
        if let Some(words) = self.units_line(&units) {
            line("units", words);
        }
        for (key, _, slot) in MADE {
            let unit = match key { "E" => "GPa", "yield" => "MPa", "density" => "g/cm³", _ => "" };
            line(key, &self.saved(&units, None, key, slot(&mut made), unit));
        }
        line("the same every way", match self.made.same { Some(true) => "yes", Some(false) => "no", None => "" });
        for (n, c) in self.checks.iter().enumerate() {
            s += &format!("\n[{}]\n", c.title());
            let mut line = |k: &str, v: &str| s += &format!("{}\n", format!("{k} = {}", one_line(v)).trim_end());
            line("name", &c.name);
            line("from", &c.why);
            let given = |id: &str| c.value(id);
            if c.is_stack() {
                line("Name of the gap [gap]", &c.value("gap"));
                line("Smallest gap allowed (min) [limit least]", &self.saved(&units, Some(n), "limit least", c.limits.get("least").map_or("", |l| l), "mm"));
                line("Largest gap allowed (max) [limit most]", &self.saved(&units, Some(n), "limit most", c.limits.get("most").map_or("", |l| l), "mm"));
                // Without temperatures the file stays as it always was, so an older Statics reads it too.
                let (cold, hot) = (c.value("cold"), c.value("hot"));
                if !(cold.trim().is_empty() && hot.trim().is_empty()) {
                    line("Lowest temperature, °C. The sizes hold at 20 °C [cold]", &self.saved(&units, Some(n), "cold", &cold, "°C"));
                    line("Highest temperature, °C [hot]", &self.saved(&units, Some(n), "hot", &hot, "°C"));
                }
                for (i, r) in c.chain.iter().enumerate() {
                    let t = |v: &str| v.replace('|', "/");
                    let mm = |v: &str| self.saved_size(&units, n, &t(v), "mm");
                    let five = [t(&r.name), mm(&r.nominal), mm(&r.plus), mm(&r.minus), t(&r.dir)].join(" | ");
                    // The name of the group stays behind the temperatures.
                    let warm = t(stack::grouped(&r.at).0);
                    let at = t(&r.at).replacen(&warm, &self.saved_size(&units, n, &warm, "°C"), 1);
                    if r.grows.trim().is_empty() && r.at.trim().is_empty() {
                        line(&format!("Size {}: name | nominal | plus | minus | direction, +1 or -1 [size {}]", i + 1, i + 1), &five);
                    } else {
                        line(&format!("Size {}: name | nominal | plus | minus | direction, +1 or -1 | material or expansion | its own temperatures [size {}]", i + 1, i + 1), &format!("{five} | {} | {}", self.saved_size(&units, n, &t(&r.grows), "µm/m/K"), at));
                    }
                }
                continue;
            }
            // What a person typed for a choice and then set back is kept, though no box shows it now. Nothing is worked out from it.
            for f in c.sum().fields.iter().filter(|f| !ASIDE.contains(&f.id) && !matches!(f.ask, Ask::Material)) {
                let typed = c.given.get(f.id).is_some_and(|v| !v.is_empty() && (matches!(f.ask, Ask::Number { .. }) || *v != start(f)));
                if !typed && !shown(c.sum(), f, &given) {
                    continue;
                }
                let v = c.value(f.id);
                line(&format!("{} [{}]", f.name, f.id), &match &f.ask { Ask::Number { unit, .. } => self.saved(&units, Some(n), f.id, &v, unit), _ => said(f, &v) });
            }
            for b in bounds(c.kind) {
                line(&format!("{} ({}) [limit {}]", b.name, if b.most { "max" } else { "min" }, b.id), &self.saved(&units, Some(n), &format!("limit {}", b.id), c.limits.get(b.id).map_or("", |l| l), b.unit));
            }
            for (id, name) in points(c.kind) {
                line(&format!("{name}, checked in document or drawing no. [seen {id}]"), c.seen.get(id).map_or("", |w| w));
                line(&format!("{name}, does not apply because [na {id}]"), c.waived.get(id).map_or("", |w| w));
            }
        }
        s + "\n" + LAST + "\n"
    }

    /// Reads a sheet. Every line has to be understood: a value that is lost here would be missing in a report.
    pub fn read(bytes: &[u8]) -> Result<Sheet, String> {
        if bytes.len() > MOST {
            return Err("The file is too large for a calculation sheet.".into());
        }
        let t = std::str::from_utf8(bytes).map_err(|_| "This is not a text file, so it is not a calculation sheet.".to_string())?.trim_start_matches('\u{feff}');
        let mut lines = t.lines().enumerate();
        match lines.next().map(|l| l.1.trim()) {
            Some(FIRST | FIRST_MARKED) => {}
            Some(l) if l.starts_with("Statics check sheet") => return Err("This file was saved by a newer version of Statics. Update Statics to open it.".into()),
            _ => return Err(format!("This is not a calculation sheet. The first line must be \"{FIRST}\".")),
        }
        if t.lines().rfind(|l| !l.trim().is_empty()).map(str::trim) != Some(LAST) {
            return Err(format!("The file is incomplete. The last line must be \"{LAST}\"."));
        }
        let (mut s, mut seen) = (Sheet::default(), std::collections::HashSet::new());
        for (i, l) in lines {
            let l = l.trim();
            let bad = |why: &str| format!("Line {}, \"{}\": {why}", i + 1, l.chars().take(80).collect::<String>());
            if l.is_empty() || l == LAST {
                continue;
            }
            if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let k = if name == "Tolerance stack" { STACK } else { KINDS.into_iter().find(|k| kind(k).is_some_and(|s| s.name == name)).ok_or_else(|| bad("this calculation is not recognized."))? };
                // What was chosen has to be in the file too. Nothing is filled in for it.
                s.checks.push(Check { given: BTreeMap::new(), ..Check::new(k) });
                seen.clear();
                continue;
            }
            let (k, v) = l.split_once(" =").map(|(k, v)| (k.trim(), v.trim())).ok_or_else(|| bad("enter a name, = and a value."))?;
            // Boxes are known by the name in their brackets, so their words may become better ones.
            let k = in_brackets(k);
            if !seen.insert(k.to_string()) {
                return Err(bad("this key appears twice."));
            }
            let Some(c) = s.checks.last_mut() else {
                match k {
                    "title" => s.title = v.into(),
                    "company" => s.company = v.into(),
                    "by" => s.by = v.into(),
                    "prepared by" => s.prepared = v.into(),
                    "approved by" => s.approved = v.into(),
                    "prepared on" => s.dates[0] = v.into(),
                    "checked on" => s.dates[1] = v.into(),
                    "approved on" => s.dates[2] = v.into(),
                    "checked for" => s.marks[0] = v.to_lowercase(),
                    "approved for" => s.marks[1] = v.to_lowercase(),
                    "part" => s.part = Some(About { file: v.into(), sha256: String::new() }),
                    "part sha256" => s.part.as_mut().ok_or_else(|| bad("no part is named before it."))?.sha256 = v.to_lowercase(),
                    k if k.starts_with("part ") => {
                        if s.part.is_none() {
                            return Err(bad("no part is named before it."));
                        }
                        s.measures.get_or_insert_with(Measures::default).take(k, v).map_err(|e| bad(&e))?;
                    }
                    "the same every way" => s.made.same = match v { "yes" => Some(true), "no" => Some(false), "" => None, _ => return Err(bad("enter yes or no.")) },
                    "units" => s.bare.states(v).map_err(|e| bad(&e))?,
                    _ => {
                        s.bare.keep(k, v);
                        *(MADE.iter().find(|m| m.0 == k).ok_or_else(|| bad("this key is not recognized."))?.2)(&mut s.made) = v.into();
                    }
                }
                continue;
            };
            match k {
                "name" => c.name = v.into(),
                "from" => c.why = v.into(),
                _ if c.is_stack() => {
                    if let Some(id) = ["gap", "cold", "hot"].into_iter().find(|id| *id == k) {
                        c.bare.keep(id, v);
                        c.given.insert(id, v.into());
                    } else if let Some(id) = k.strip_prefix("limit ").and_then(|k| ["least", "most"].into_iter().find(|id| *id == k)) {
                        c.bare.keep(&format!("limit {id}"), v);
                        c.limits.insert(id, v.into());
                    } else if let Some(i) = k.strip_prefix("size ").and_then(|i| i.parse::<usize>().ok()) {
                        let p: Vec<&str> = v.split('|').map(str::trim).collect();
                        let ([name, nominal, plus, minus, dir], [grows, at]) = match p[..] {
                            [a, b, c, d, e] => ([a, b, c, d, e], ["", ""]),
                            [a, b, c, d, e, f, g] => ([a, b, c, d, e], [f, g]),
                            _ => return Err(bad("a size has five parts: name | nominal | plus | minus | direction. With temperatures it has two more: | material or expansion | its own temperatures.")),
                        };
                        if i != c.chain.len() + 1 || c.chain.len() >= stack::MOST_ROWS {
                            return Err(bad("sizes must be numbered 1, 2, 3 … in order, and there can be at most 200."));
                        }
                        [nominal, plus, minus, grows, stack::grouped(at).0].iter().for_each(|t| c.bare.keep("size", t));
                        c.chain.push(Row { name: name.into(), nominal: nominal.into(), plus: plus.into(), minus: minus.into(), dir: dir.into(), grows: grows.into(), at: at.into() });
                    } else {
                        return Err(bad("this calculation has no such input."));
                    }
                }
                _ => {
                    if let Some((id, _)) = k.strip_prefix("seen ").and_then(|k| points(c.kind).find(|p| p.0 == k)) {
                        if !v.is_empty() { c.seen.insert(id, v.into()); }
                        continue;
                    }
                    if let Some((id, _)) = k.strip_prefix("na ").and_then(|k| points(c.kind).find(|p| p.0 == k)) {
                        if !v.is_empty() { c.waived.insert(id, v.into()); }
                        continue;
                    }
                    if let Some(b) = k.strip_prefix("limit ").and_then(|k| bounds(c.kind).iter().find(|b| b.id == k)) {
                        c.bare.keep(&format!("limit {}", b.id), v);
                        c.limits.insert(b.id, v.into());
                        continue;
                    }
                    let f = c.sum().fields.iter().find(|f| f.id == k && !ASIDE.contains(&f.id) && !matches!(f.ask, Ask::Material)).ok_or_else(|| bad("this calculation has no such input."))?;
                    let v = match &f.ask {
                        Ask::Number { .. } => {
                            c.bare.keep(f.id, v);
                            v.to_string()
                        }
                        _ if v.is_empty() => String::new(),
                        a => words(a).iter().position(|w| *w == v || OLDER.iter().any(|o| o.0 == v && o.1 == *w)).or_else(|| called(v).filter(|_| matches!(a, Ask::Thread))).ok_or_else(|| bad(&format!("use one of: {}.", words(a).join("; "))))?.to_string(),
                    };
                    c.given.insert(f.id, v);
                }
            }
        }
        // A listed steel is known by its source too, and older files have it in other words.
        if let Some(rest) = s.made.source.strip_prefix("Least yield stress for this thickness") {
            let now = format!("Minimum yield strength for this thickness{rest}");
            if KNOWN.iter().any(|k| k.5 == now) {
                s.made.source = now;
            }
        }
        // A sheet is sent around. It may name a part beside it, and no other place on this computer.
        if let Some(p) = &s.part {
            let mut c = Path::new(&p.file).components();
            if !matches!((c.next(), c.next()), (Some(Component::Normal(_)), None)) {
                return Err("The part must be in the same folder as the sheet. Enter its name without a folder.".into());
            }
        }
        s.settle(t);
        Ok(s)
    }
}

/// The name of a sheet with its ending, and whether that had to be added.
pub fn with_end(p: &Path) -> (std::path::PathBuf, bool) {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDS)) {
        return (p.into(), false);
    }
    (p.with_file_name(format!("{}.{ENDS}", p.file_name().unwrap_or_default().to_string_lossy())), true)
}

/// Writes a sheet, and never over something that the person does not know of. `known` is the SHA-256 of what they know to
/// be there.
pub fn keep(file: &Path, text: &str, known: Option<&str>) -> Result<(), String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match (quarter_report::read_file(file, crate::LARGEST_FILE), known) {
        (Ok(_), None) => return Err(format!("{name} already exists. Nothing was saved. Choose another name.")),
        (Ok(b), Some(k)) if sha256(&b) != k => return Err(format!("{name} was changed outside Statics after you opened it. Nothing was saved. Rename one of the two files.")),
        _ => {}
    }
    crate::shop::replace(file, text.as_bytes()).map_err(|e| format!("Could not save: {e}."))
}

/// What could be seen of the part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub sha256: String,
    pub facts: Vec<(String, String)>,
    /// What a person has to know before they believe the sizes.
    pub notes: Vec<String>,
    /// From corner to corner, in mm.
    pub across: Option<f64>,
    /// In mm³, when it closes.
    pub volume: Option<f64>,
    /// Faces that could not be read, or a surface with gaps: what is told of it is told of a part of it.
    pub partial: bool,
    /// What a sheet keeps of it. Nothing for a drawing of Statics, whose sizes are not read here.
    pub measures: Option<Measures>,
}

pub fn look(name: &str, bytes: &[u8]) -> Result<Seen, String> {
    let mut s = Seen { sha256: sha256(bytes), ..Seen::default() };
    if name.to_lowercase().ends_with(".part") {
        s.notes.push("The dimensions of a Statics drawing are not included in this report. Export it as STEP to include them.".into());
        // No size was read, so `statics look` does not end as if all was.
        s.partial = true;
        return Ok(s);
    }
    let shape = Shape::new(quarter_solid::read(name, bytes)?);
    let (w, m, mut n) = (Whole::of(&shape), &shape.model, shape.sides().map(f64::from));
    let all_rounds = each_round(&shape);
    let [inside, outsides] = counted(&all_rounds);
    // A circle is drawn with corners, so it is a hair narrower from some sides than its diameter.
    for side in &mut n {
        *side = outsides.iter().map(|r| r.0).find(|d| *side < *d && *side > d * 0.99).unwrap_or(*side);
    }
    s.partial = w.volume.is_none() || w.open > 0 || m.missing > 0;
    let mut fact = |k: &str, v: String| s.facts.push((k.into(), v));
    fact("Overall dimensions", format!("{} × {} × {}", mm(n[0]), mm(n[1]), mm(n[2])));
    // The volume of the bodies that close is not the volume of the part when another one has a gap or lost a face.
    if let Some(v) = w.volume.filter(|_| w.open == 0 && m.missing == 0) {
        fact("Volume", write(v * 1e-9, Kind::VOLUME));
    }
    if m.bodies.len() > 1 {
        fact("Number of bodies", m.bodies.len().to_string());
    }
    for (name, word, mut all) in [("Round holes", "deep", inside), ("Round outsides", "long", outsides)] {
        // The widest first: they are the ones that a sum asks for.
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let more = if all.len() > 10 { format!(", and {} more kinds", all.len() - 10) } else { String::new() };
        if !all.is_empty() {
            fact(name, all.iter().take(10).map(|(w, l, n)| format!("{n} × {}, {} {word}", mm(*w), mm(*l))).collect::<Vec<_>>().join("; ") + &more);
        }
    }
    (s.across, s.volume) = (Some(n.iter().map(|x| x * x).sum::<f64>().sqrt()), w.volume.filter(|_| w.open == 0 && m.missing == 0));
    s.measures = Some(Measures {
        of: s.sha256.clone(),
        sides: Some(n),
        volume: s.volume,
        area: (m.missing == 0).then_some(w.area),
        bodies: Some(m.bodies.len()),
        rounds: samepart::rounds(&all_rounds),
        ..Measures::of_file(name, bytes)
    });
    if m.size == Size::Assumed {
        s.notes.push("The file gives no unit. Millimeters were assumed.".into());
    }
    if m.missing > 0 {
        s.notes.push(format!("{} faces could not be read, so these dimensions may be wrong.", m.missing));
    }
    if w.volume.is_none() || w.open > 0 {
        s.notes.push("The surface has gaps as read by Statics, so the volume cannot be determined, or only in part.".into());
    }
    Ok(s)
}

/// The part of a sheet, as it is now beside it.
#[derive(Clone, Debug, PartialEq)]
pub enum Now {
    /// The sheet names none.
    None,
    /// The file that the sheet was made for, or the same part exported again. See [`Now::exported_again`].
    Same(Seen),
    /// It is another file than the one that the sizes were taken from.
    Changed(Seen),
    /// With the reason.
    Not(String),
}

impl Now {
    pub fn seen(&self) -> Option<&Seen> {
        match self { Now::Same(s) | Now::Changed(s) => Some(s), _ => None }
    }
}

pub fn find(sheet: &Sheet, folder: &Path) -> Now {
    let (Some(p), Some(file)) = (&sheet.part, sheet.part_file(folder)) else { return Now::None };
    if file.exists() && !file.is_file() {
        return Now::Not(format!("Could not read {}. It is not a file.", p.file));
    }
    match quarter_report::read_file(file, crate::LARGEST_FILE).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "It is not beside the sheet".to_string() } else { e.to_string() }) {
        Err(e) => Now::Not(format!("Could not read {}. {}.", p.file, e.trim_end_matches('.'))),
        Ok(b) => match look(&p.file, &b) {
            Err(e) => Now::Not(format!("Could not read {}. {}.", p.file, e.trim_end_matches('.'))),
            Ok(s) => sheet.stand(s),
        },
    }
}

impl Sheet {
    /// Sizes that are longer than the whole part, which are mostly a slip or another unit.
    pub fn too_long(&self, n: usize, now: &Now) -> Vec<String> {
        let c = &self.checks[n];
        let Some(most) = now.seen().and_then(|s| s.across).filter(|_| !matches!(c.kind, "bolt" | "bearing" | "stack")) else { return vec![] };
        let units = self.stated();
        let given = |id: &str| c.value(id);
        fields(c.sum(), &given).filter_map(|f| {
            let Ask::Number { kind: Kind::LENGTH, unit, .. } = f.ask else { return None };
            let typed = c.value(f.id);
            let v = read(&typed, Kind::LENGTH, unit).ok().filter(|_| !self.nothing_for(&units, Some(n), f.id, &typed, unit))? * 1e3;
            (v > most * 1.001).then(|| format!("{} is {}, but the whole part is only {} corner to corner. Check the part and the unit.", f.name, mm(v), mm(most)))
        }).collect()
    }

    /// The file of the part, for a sheet in this folder. A name that leads to another computer gives a path that no system opens.
    pub fn part_file(&self, folder: &Path) -> Option<std::path::PathBuf> {
        self.part.as_ref().map(|p| quarter_engine::reach::beside(folder, &p.file))
    }

    /// What stands against the whole sheet: a part that is gone, or is another one now.
    pub fn against(&self, now: &Now) -> Option<String> {
        match (now, &self.part) {
            (Now::Not(e), _) => Some(e.clone()),
            (Now::Changed(_), Some(p)) => {
                let moved = self.part_change(now).map(|c| format!(" {}", c.told())).unwrap_or_default();
                Some(format!("{} has changed since the dimensions were taken (SHA-256 then {}). The dimensions have not been confirmed for the new file.{moved}", p.file, if p.sha256.is_empty() { "not noted" } else { &p.sha256 }))
            }
            _ => None,
        }
    }

    /// Why no calculation of this sheet passes: its part is gone, or is another one now. Which dimension is of the part is not in the
    /// sheet, so this holds for each calculation. [`Sheet::against`] says it once with all that moved, and this stands on each card.
    pub fn unconfirmed(&self, now: &Now) -> Option<String> {
        match (now, &self.part) {
            (Now::Not(e), _) => Some(e.clone()),
            (Now::Changed(_), Some(p)) => Some(format!("{} has changed since the dimensions were taken.", p.file)),
            _ => None,
        }
    }

    /// The whole report. `file` is the name of the sheet and the SHA-256 of its bytes, or nothing when it is not saved.
    /// What the whole sheet comes to: the window and the report take their headline from here.
    pub fn result(&self, judged: &[Judged], now: &Now) -> Report {
        let mut verdicts: Vec<Verdict> = judged.iter().flat_map(|j| j.verdicts.clone()).collect();
        if let Some(why) = self.unconfirmed(now) {
            not_passed(&mut verdicts, &why);
        }
        Report {
            places: vec!["Check".into()],
            verdicts,
            not_read: self.against(now).into_iter().chain(self.checks.is_empty().then(|| "This sheet has no calculations yet.".into())).collect(),
            sentences: true,
            by_word: self.statements(judged, now).into_iter().map(|s| s.1).collect(),
            called: (0..self.checks.len())
                .map(|n| {
                    let label = self.label(n);
                    let words = format!("calculation {} ({}),", n + 1, label.split_once(' ').map_or("", |l| l.1));
                    (label, words)
                })
                .collect(),
            ..Report::default()
        }
    }

    /// The headline of a result as a sentence, with its calculation by number and name: "calculation 2 (Long arm), deflection".
    /// In tables and lists the label stays.
    pub fn headline(&self, r: &Report) -> String {
        format!("{}.", r.headline().trim_end_matches('.'))
    }

    /// The calculation that a sheet opens on: the first that failed, so that it is not behind one that passed.
    pub fn opens_at(&self) -> Option<usize> {
        let failed = |n: &usize| self.judge(*n).verdicts.iter().any(|v| v.answer == Answer::Crossed);
        (0..self.checks.len()).find(failed).or_else(|| (!self.checks.is_empty()).then_some(0))
    }

    pub fn report(&self, now: &Now, file: Option<(&str, &str)>) -> Report {
        let judged: Vec<Judged> = (0..self.checks.len()).map(|n| self.judge(n)).collect();
        let or = |s: &str, e: &str| if s.trim().is_empty() { e.to_string() } else { s.trim().to_string() };
        let mut r = Report {
            title: or(&self.title, "Calculation sheet"),
            company: self.company.trim().into(),
            made_by: format!("Statics {}", env!("CARGO_PKG_VERSION")),
            date: quarter_report::today(),
            unproven: crate::unproven(),
            last_word: "This report compares calculated values with the limits that were set. Whether the part is acceptable is for the engineer to decide.".into(),
            ..self.result(&judged, now)
        };
        r.summary = format!("{}{} calculation{}. {}", self.part.as_ref().map(|p| format!("{}, ", p.file)).unwrap_or_default(), self.checks.len(), if self.checks.len() == 1 { "" } else { "s" }, r.score());

        if let Some(p) = &self.part {
            r.parts.push(Part::Head("The part".into()));
            let seen = now.seen();
            r.parts.push(Part::Item { title: p.file.clone(), about: "Measured from the file. The dimensions in the calculations were typed, or taken from faces that a person clicked. Statics does not compare them with the part.".into(), notes: seen.map(|s| s.notes.clone()).unwrap_or_default() });
            if let Some(s) = seen {
                let density = read(&self.made.density, Kind::DENSITY, "g/cm³").ok().filter(|d| *d > 0. && !self.nothing_for(&self.stated(), None, "density", &self.made.density, "g/cm³"));
                let weight = s.volume.zip(density).map(|(v, d)| ("Mass, if all bodies are this material".to_string(), write(v * 1e-9 * d, Kind::MASS)));
                r.parts.push(Part::Facts(s.facts.iter().cloned().chain(weight).collect()));
            }
            r.parts.extend(self.moved_table(now).map(Part::Table));
        }
        if self.checks.iter().any(|c| !c.is_stack() && c.sum().fields.iter().any(|f| matches!(f.ask, Ask::Material))) {
            r.parts.push(Part::Table(self.material()));
        }
        let mut all = Table { title: "All results".into(), head: ["Check", "Result", "Value", "Unit", "Formula", "With values"].map(String::from).into(), rows: vec![] };
        for (n, j) in judged.iter().enumerate() {
            self.one(n, j, now, &mut r.parts);
            for o in j.outs.iter().filter(|o| j.notes.stop(o.id).is_none()) {
                all.rows.push(vec![self.label(n).into(), o.name.as_str().into(), Cell::Value(o.value, ""), plain(o.kind).into(), o.how.into(), put_in(o.how, &j.notes.marks).into()]);
            }
        }
        r.parts.push(Part::Sheet(all));
        // The workbook has only tables, so what a calculation leaves out and where it is from are one there.
        let mut basis = Table { title: "Sources and exclusions".into(), head: ["Check", "What", "Text"].map(String::from).into(), rows: vec![] };
        for (n, c) in self.checks.iter().enumerate() {
            for (what, lines) in [("Source of the method", crate::sources::of(c.kind)), ("Not included", c.leaves_out())] {
                basis.rows.extend(lines.iter().map(|l| vec![self.label(n).into(), what.into(), (*l).into()]));
            }
        }
        r.parts.push(Part::Sheet(basis));
        r.how = [
            "Each formula is shown with its values, so it can be checked by hand. Values are rounded to four significant figures, and values from 10\u{a0}000 to 10\u{a0}000\u{a0}000 to whole numbers. Zeros at the end are left out. The calculation uses full precision.",
            "Dimensions, loads and material properties are used exactly as entered. Tolerances are not included, so enter worst-case values.",
            "A result within 0.5 % of its limit is too close to call and is not checked. Some neglected effects can be estimated: self-weight of a beam, shear deflection, shear lag in a wide flange, initial bow of a column, torsion in a bolt from tightening, a press that needs more force than the formula says. A result passes only if it still meets the limit with those effects added. The value with them is given in parentheses.",
            "The yield strength of a listed steel is used only for the thickness range it applies to.",
            "A result is not checked where the method is not valid: a beam shorter than 5 times its height, a deflection over a tenth of the length, a plate deflection over half the thickness, a stress above yield, a section that can buckle locally or laterally first (limits of AISC 360-16), or a material that is not isotropic.",
            "Failure modes that can govern before the checked one are listed as not checked, a few for each calculation. The user can enter the document that covers one, or the reason why it does not apply. That is a statement and not a check, so a sheet with one never passes as a whole.",
            "All loads are static, except in the fatigue check of a shaft, of a part and of a bolt. Temperature is included only in a gap with heat, and in a bolted joint where it was entered.",
        ].map(String::from).into();
        if self.checks.iter().any(|c| c.is_stack()) {
            r.how.push("Tolerance stack: the gap is the sum of the nominal sizes, each with its direction. Worst case adds half the tolerance range of every size. RSS adds the squares of those halves and takes the root. Only the worst case is held against a limit. RSS is shown and never called a pass, because it holds only for sizes that are independent, centred and normally distributed.".into());
        }
        if self.checks.iter().any(|c| c.kind == "bolt") {
            r.how.push("Bolts: stress areas and proof strengths of property classes 4.6 to 12.9 per ISO 898-1, and for A2-70 and A4-80 the 0.2 % proof strength of ISO 3506-1. Inch threads: stress area per ASME B1.1, π / 4·(d − 0.9743·p)², and strengths of the SAE J429 and ASTM grades from the usual tables, shown with their values. Separation and slip use the minimum preload, and the bolt safety factor uses the maximum preload. The ratio of preload to proof load uses the nominal preload, as usual figures do. The pressure under the head and the thread are held against the maximum bolt tension. Prying, where it was worked out: each bolt has the full lever of the plate, and the plate has to carry the tensile load by its own bending and shear at the wall. Fatigue of the bolt, where it was worked out: the joint constant times the change of the load, against the endurance limit of VDI 2230, 0.85·(150 / d + 45) MPa, or the Goodman line. A joint that can slip: shear of the bolts and bearing in the holes stay open, whatever limit was entered for slip. Where they were worked out: 0.577 of the yield strength for shear, the proof strength against tension and shear together after von Mises, and for the hole the lower value of 1.2·l_c·t·F_u and 2.4·d·t·F_u. The formula for the hole is from AISC 360, section J3.10, written from memory. It is an ultimate strength, and a person has to compare it with the book.".into());
        }
        if self.checks.iter().any(|c| c.kind == "tap") {
            r.how.push("Tapped hole: the areas that shear are those of FED-STD-H28/2B, at the worst limits of a 6g screw in a 6H hole. The limits follow the formulas of ISO 965-1, with each tolerance rounded up. An inch thread has the limits of 2A in 2B, by the formulas of ASME B1.1, and its grade has the least strengths of the usual tables. Tensile strengths of property classes 4.6 to 12.9 are the least ones of ISO 898-1, table 3. A screw may be stronger than that: how much is estimated from the range of hardness in the same table.".into());
        }
        if self.checks.iter().enumerate().any(|(n, c)| matches!(c.kind, "shaft" | "line") && judged[n].notes.missed.iter().any(|m| m.worked && m.id != "whirl")) {
            r.how.push("Fatigue of a shaft: modified Goodman with von Mises stresses, as in Shigley's Mechanical Engineering Design. Endurance limit: half of the tensile strength, at most 700 MPa, times the surface and size factors, and 0.814 for 99 % reliability. The check uses an allowance of 8 % on the safety factor. The surface factor is the lower of two: the 11th edition (2020), table 6-2, and the older editions. Sources: secs.oakland.edu/~latcha/ME4300/SM_PDF/CH6.pdf, uoanbar.edu.iq/eStoreImages/Bank/3249.pdf and eis.hu.edu.jo/acuploads/10526/CH%206.pdf. The tensile strength and both notch factors were entered by the user.".into());
        }
        r.sign = Some(self.sign_for(now));
        if let (Some(p), Some(s)) = (&self.part, now.seen()) {
            r.sources.push(Source { name: p.file.clone(), sha256: s.sha256.clone() });
        }
        r.sources.push(file.map_or_else(|| Source { name: "Calculation sheet (not saved)".into(), sha256: sha256(self.to_text().as_bytes()) }, |(name, hash)| Source { name: name.into(), sha256: hash.into() }));
        r
    }

    /// The block that the record ends with: three names and their dates, as typed. A name that is not there stays empty, and
    /// the page leaves a line to sign by hand. Nothing is made up and nothing is signed.
    pub fn sign(&self) -> quarter_report::Sign {
        use quarter_report::{Sign, Signer};
        let who = [&self.prepared, &self.by, &self.approved];
        Sign { signers: ROLES.iter().zip(who).zip(&self.dates).map(|((r, n), d)| Signer { role: (*r).into(), name: n.trim().into(), date: d.trim().into() }).collect() }
    }

    /// The block of a report of this result. A name of checked or approved that was given for another result does not stand there
    /// as if it were for this one: the line says so. The name and the date stay in the sheet as they were typed.
    pub fn sign_for(&self, now: &Now) -> quarter_report::Sign {
        let mut sign = self.sign();
        for (n, why) in self.not_signed(now).into_iter().enumerate() {
            if let Some(why) = why {
                let s = &mut sign.signers[n + 1];
                s.name = format!("Not {} as it is now. {why}", ["checked", "approved"][n]);
                s.date.clear();
            }
        }
        sign
    }

    /// The name and the date of who checked (0) or approved (1).
    fn signed(&self, n: usize) -> (&str, &str) {
        let (name, date) = if n == 0 { (&self.by, &self.dates[1]) } else { (&self.approved, &self.dates[2]) };
        (name.trim(), date.trim())
    }

    /// The SHA-256 of all that a person checks: every input, limit and document, the part, and what each limit came to. Not the
    /// titles, the names of the record and their dates. It is taken from the sheet as its file has it, by the short names of the
    /// lines, so that saving and opening it, or better words for a box, change nothing.
    pub fn result_mark(&self) -> String {
        let mut s = self.clone();
        for t in [&mut s.title, &mut s.company, &mut s.prepared, &mut s.by, &mut s.approved] {
            t.clear();
        }
        (s.dates, s.marks, s.measures) = (Default::default(), Default::default(), None);
        let s = Sheet::read(s.to_text().as_bytes()).unwrap_or(s);
        let mut t = String::new();
        for l in s.to_text().lines() {
            match l.split_once(" =") {
                // An empty box says nothing, and a newer Statics may have more of them.
                Some((_, v)) if v.trim().is_empty() => {}
                Some((k, v)) => t += &format!("{} ={v}\n", in_brackets(k)),
                None => t += &format!("{l}\n"),
            }
        }
        for v in (0..s.checks.len()).flat_map(|n| s.judge(n).verdicts) {
            t += &format!("{} {}\n", v.found, v.answer.word());
        }
        sha256(t.as_bytes())
    }

    /// Why the names of checked and approved do not count for the result of now, each in a sentence that is true of what is known.
    /// A part that is gone or is another one now has no result that anybody approved. A name from an older file, which does not say
    /// what it was for, counts as it is.
    pub fn not_signed(&self, now: &Now) -> [Option<String>; 2] {
        let is = if self.marks.iter().all(String::is_empty) { String::new() } else { self.result_mark() };
        [0, 1].map(|n| {
            let (name, date) = self.signed(n);
            if name.is_empty() {
                return None;
            }
            let (done, it) = [("checked", "check"), ("approved", "approval")][n];
            let on = if date.is_empty() { String::new() } else { format!(" on {date}") };
            let mark = &self.marks[n];
            if mark == LATE {
                let dated = if date.is_empty() { String::new() } else { format!(" and the date {date}") };
                return Some(format!("The name or the date was entered after the result had changed, and it was not {done} again since. The sheet has the name {name}{dated}."));
            }
            if !mark.is_empty() && *mark != is {
                return Some(format!("{name} {done} an earlier result{on}, and it changed after that."));
            }
            match now {
                Now::Not(_) => Some(format!("The part cannot be read, so the {it} of {name}{on} cannot be held against it.")),
                Now::Changed(_) => Some(format!("The dimensions were not confirmed for the part file that is there now, so the {it} of {name}{on} is not for it.")),
                Now::None | Now::Same(_) => None,
            }
        })
    }

    /// Whether the names of checked and approved stand for another result than this one. See [`Sheet::not_signed`].
    pub fn stale(&self, now: &Now) -> [bool; 2] {
        self.not_signed(now).map(|why| why.is_some())
    }

    /// Whether one of the two names does not say what it was given for.
    pub fn unmarked(&self) -> bool {
        (0..2).any(|n| !self.signed(n).0.is_empty() && self.marks[n].is_empty())
    }

    /// After a change: the names that did not say what they were given for were given for the result before it, with this mark.
    pub fn names_were_for(&mut self, before: &str) {
        if !self.unmarked() || self.result_mark() == before {
            return;
        }
        for n in 0..2 {
            if !self.signed(n).0.is_empty() && self.marks[n].is_empty() {
                self.marks[n] = before.into();
            }
        }
    }

    /// The file of this sheet was written by another program, and the sheet was `was` before that. A name with its date that stood
    /// there already and does not say what it was given for was given for the result of before. True when there is such a one.
    pub fn follows(&mut self, was: &Sheet) -> bool {
        if !self.unmarked() {
            return false;
        }
        let (is, before) = (self.result_mark(), was.result_mark());
        let mut any = false;
        for n in 0..2 {
            let mark = if was.marks[n].is_empty() { &before } else { &was.marks[n] };
            if self.marks[n].is_empty() && !self.signed(n).0.is_empty() && self.signed(n) == was.signed(n) && *mark != is {
                self.marks[n] = mark.clone();
                any = true;
            }
        }
        any
    }

    /// A new sheet takes its part once that was read. Who checked or approved it while it was being read did so for this part.
    pub fn part_read(&mut self, sha256: &str) {
        if self.part.as_ref().is_none_or(|p| !p.sha256.is_empty()) {
            return;
        }
        let named = self.marks.iter().any(|m| !m.is_empty());
        let before = if named { self.result_mark() } else { String::new() };
        if let Some(p) = &mut self.part {
            p.sha256 = sha256.into();
        }
        if named {
            let is = self.result_mark();
            for m in self.marks.iter_mut().chain(self.late.iter_mut().flatten().map(|g| &mut g.mark)).filter(|m| **m == before) {
                m.clone_from(&is);
            }
        }
    }

    /// The name of who checked (0) or approved (1) was typed, or with `date` the date beside it. The first name is given for the
    /// result of now. Once the result has changed after that, typing approves nothing, also in a box that was emptied: only
    /// [`Sheet::sign_again`] does. When the same name and date stand there again, they are for what they were for.
    pub fn role_typed(&mut self, n: usize, date: bool, text: String) {
        let is = self.result_mark();
        let who = |s: &Sheet| {
            let (name, date) = s.signed(n);
            (name.to_string(), date.to_string())
        };
        let was = who(&*self);
        // A name from an older file counts for the result that is there, as long as nothing changed.
        if self.marks[n].is_empty() && !was.0.is_empty() {
            self.marks[n].clone_from(&is);
        }
        if !self.marks[n].is_empty() && self.marks[n] != is && self.late[n].is_none() {
            self.late[n] = Some(Given { who: was, mark: self.marks[n].clone() });
        }
        *match (n, date) { (_, true) => &mut self.dates[n + 1], (0, _) => &mut self.by, _ => &mut self.approved } = text;
        let typed = who(&*self);
        match self.late[n].take() {
            Some(g) if g.who == typed => self.marks[n] = g.mark,
            Some(g) => {
                self.marks[n] = LATE.into();
                self.late[n] = Some(g);
            }
            None if self.marks[n].is_empty() && !typed.0.is_empty() => self.marks[n] = is,
            None => {}
        }
    }

    /// The person whose name stands there checked (0) or approved (1) the result of now, on this day.
    pub fn sign_again(&mut self, n: usize, today: &str) {
        self.dates[n + 1] = today.into();
        if !self.signed(n).0.is_empty() {
            self.marks[n] = self.result_mark();
            self.late[n] = None;
        }
    }

    fn material(&self) -> Table {
        let (m, units) = (&self.made, self.stated());
        let from = if m.source.trim().is_empty() { "Not stated".to_string() } else if m.from_list() { m.source.trim().into() } else { format!("Entered by hand. Source given: {}", m.source.trim()) };
        let row = |key: &str, name: &str, v: &str, unit: &str| vec![name.into(), Cell::from(if v.trim().is_empty() { "not given".to_string() } else { self.shown(&units, None, key, v, unit) }), "As above".into()];
        let nu = if m.nu.trim().is_empty() { vec!["Poisson's ratio ν".into(), "0.3".into(), "Assumed. No value was entered".into()] } else { row("poisson", "Poisson's ratio ν", &m.nu, "") };
        let same = match m.same { Some(true) => "yes", Some(false) => "no", None => "not stated" };
        Table { title: "Material".into(), head: ["Property", "Value", "Source"].map(String::from).into(), rows: vec![
            vec!["Material".into(), or_not(&m.name).into(), from.into()],
            row("E", "Elastic modulus E", &m.e, "GPa"),
            row("yield", "Yield strength S", &m.yields, "MPa"),
            nu,
            row("density", "Density ρ", &m.density, "g/cm³"),
            vec!["Isotropic".into(), same.into(), "Stated by the user".into()],
        ] }
    }

    fn one(&self, n: usize, j: &Judged, now: &Now, parts: &mut Vec<Part>) {
        let (c, sum, label, units) = (&self.checks[n], self.checks[n].sum(), self.label(n), self.stated());
        let stacked = c.is_stack();
        parts.push(Part::Head(label.clone()));
        let mut notes: Vec<String> = j.refused.iter().map(|e| format!("Not checked. {e}")).collect();
        j.notes.stops.iter().for_each(|s| notes.push(format!("{} {}", if s.0.is_empty() { "Not checked." } else { "Not all results were checked." }, s.1)));
        notes.extend(j.notes.said.iter().cloned());
        notes.extend(self.too_long(n, now));
        // The table of a stack shows its sizes with their unit.
        notes.extend(self.units_taken(n).into_iter().filter(|_| !stacked));
        parts.push(Part::Item { title: c.title().into(), about: if c.why.trim().is_empty() { "No source was given for the loads and dimensions.".into() } else { c.why.trim().into() }, notes });
        let given = |id: &str| c.value(id);
        let typed = |b: &Bound| c.limits.get(b.id).map(|l| l.trim()).filter(|l| !l.is_empty()).map(|l| vec![format!("Limit: {} ({})", b.name, if b.most { "max" } else { "min" }).into(), self.shown(&units, Some(n), &format!("limit {}", b.id), l, b.unit).into()]);
        if stacked {
            let mm = |key: &str, t: &str| Cell::from(or_not(&self.shown(&units, Some(n), key, t, "mm")));
            let heat = [c.value("cold"), c.value("hot")];
            let warm = heat.iter().chain(c.chain.iter().flat_map(|r| [&r.grows, &r.at])).any(|t| !t.trim().is_empty());
            let rows = c.chain.iter().enumerate().filter(|r| !r.1.blank()).map(|(i, r)| {
                let mut row: Vec<Cell> = vec![(i + 1).to_string().into(), or_not(&r.name).into(), mm("size", &r.nominal), mm("size", &r.plus), mm("size", &r.minus), or_not(&r.dir).into()];
                if warm {
                    row.push(or_not(&r.grows).into());
                    row.push(if r.at.trim().is_empty() { "as the stack".into() } else { r.at.trim().into() });
                }
                row
            }).collect();
            let mut head: Vec<String> = ["No.", "Size", "Nominal", "Plus", "Minus", "Direction"].map(String::from).into();
            if warm {
                head.extend(["Material or expansion", "Temperatures"].map(String::from));
            }
            parts.push(Part::Table(Table { title: format!("{} Chain of sizes", n + 1), head, rows }));
            let lim = |id: &str, name: &str| vec![name.into(), mm(&format!("limit {id}"), c.limits.get(id).map_or("", |l| l.as_str()))];
            let mut rows = vec![vec!["Gap".into(), or_not(&c.value("gap")).into()], lim("least", "Smallest gap allowed (min)"), lim("most", "Largest gap allowed (max)")];
            if warm {
                rows.extend([("cold", "Lowest temperature"), ("hot", "Highest temperature")].into_iter().zip(&heat).map(|((key, name), t)| vec![name.into(), Cell::from(or_not(&self.shown(&units, Some(n), key, t, "°C")))]));
            }
            parts.push(Part::Table(Table { title: format!("{} Gap and limits", n + 1), head: vec!["Input".into(), "Value".into()], rows }));
        } else {
            let rows = fields(sum, &given).map(|f| vec![f.name.into(), Cell::from(or_not(&self.told(&units, n, f)))]).chain(bounds(c.kind).iter().filter_map(typed)).collect();
            parts.push(Part::Table(Table { title: format!("{} Inputs", n + 1), head: vec!["Input".into(), "Value".into()], rows }));
        }
        if !j.outs.is_empty() {
            let rows = j.outs.iter().map(|o| {
                vec![o.name.as_str().into(), o.how.into(), put_in(o.how, &j.notes.marks).into(), match j.notes.shown(o) { s if s == "not valid" => "not valid, see above".into(), s => s.into() }]
            }).collect();
            parts.push(Part::Table(Table { title: format!("{} Results", n + 1), head: ["Result", "Formula", "With values", "Value"].map(String::from).into(), rows }));
            if let Some(t) = &j.notes.rows {
                let rows = t.rows.iter().map(|r| r.iter().map(|c| c.as_str().into()).collect()).collect();
                parts.push(Part::Table(Table { title: format!("{} {}", n + 1, t.title), head: t.head.clone(), rows }));
            }
            let room = room(j);
            if !room.is_empty() {
                parts.push(Part::Text("Estimated effect of what was neglected:".into()));
                parts.push(Part::List(room));
            }
            let allowed = allowance(j);
            if !allowed.is_empty() {
                parts.push(Part::Text("Allowance used in the check:".into()));
                parts.push(Part::List(allowed));
            }
            if !stacked {
                let letters = j.notes.marks.iter().map(|m| format!("{} {}", m.sign, m.means)).collect::<Vec<_>>().join(", ");
                parts.push(Part::Text(format!("Symbols: {letters}.")));
            }
        }
        parts.push(Part::Text("Not included in this calculation:".into()));
        parts.push(Part::List(c.leaves_out().iter().map(|l| l.to_string()).collect()));
        parts.push(Part::Text("Source of the method:".into()));
        parts.push(Part::List(crate::sources::of(c.kind).iter().map(|l| l.to_string()).collect()));
    }
}

/// Takes each PASS away and says why: what it rests on is not known any more. A FAIL stays, so that it is not hidden by that.
pub fn not_passed(verdicts: &mut [Verdict], why: &str) {
    for v in verdicts.iter_mut().filter(|v| v.answer == Answer::Held) {
        v.answer = Answer::NotChecked(why.to_string());
    }
}

/// What each result becomes with all that can be told of what the sum leaves out, with the reason. It stands there also when a limit is held.
pub fn room(j: &Judged) -> Vec<String> {
    j.outs.iter().filter(|o| j.notes.stop(o.id).is_none() && !(o.id == "fatigue" && only_allowed(&j.notes))).filter_map(|o| {
        let (v, why) = j.notes.worst(o)?;
        Some(format!("{}: {} with this effect included, instead of {}. {why}", o.name, Out { value: v, ..o.clone() }.text(), o.text()))
    }).collect()
}

/// "0.0508 mm (up to 0.0601 mm)".
/// What is taken off a result without knowing an effect that does it: only the allowance for fatigue.
pub fn allowance(j: &Judged) -> Vec<String> {
    j.outs.iter().filter(|o| o.id == "fatigue" && only_allowed(&j.notes) && j.notes.stop(o.id).is_none()).filter_map(|o| {
        let (v, why) = j.notes.worst(o)?;
        Some(format!("{}: {} with the allowance, instead of {}. {why}", o.name, Out { value: v, ..o.clone() }.text(), o.text()))
    }).collect()
}

/// Nothing that was worked out is off the fatigue factor, at most the allowance.
fn only_allowed(n: &Notes) -> bool {
    !n.doubt("fatigue").is_some_and(|d| d.0 > ALLOWED + 1e-9)
}

fn with_worst(n: &Notes, o: &Out, say: impl Fn(f64) -> String) -> String {
    if let Some((v, _)) = n.worst(o).filter(|_| o.id == "fatigue" && only_allowed(n)) {
        return format!("{} ({} with an allowance of {} %)", say(o.value), say(v), number(ALLOWED * 100.));
    }
    let w = n.worst(o).map(|(v, _)| format!(" ({} to {})", if v < o.value { "down" } else { "up" }, say(v))).unwrap_or_default();
    format!("{}{w}", say(o.value))
}

/// A value with the four digits that the formulas have too, so that it never reads like a limit that it crossed.
fn four(v: f64, unit: &str) -> String {
    if unit == "Pa" { write(v, Kind::PRESSURE) } else if unit == "°" { format!("{}°", number(v)) } else { format!("{} {unit}", number(v)).trim_end().into() }
}

fn or_not(s: &str) -> String {
    if s.trim().is_empty() { "not given".into() } else { s.trim().into() }
}

/// The unit of a plain value, for the workbook.
fn plain(k: Kind) -> &'static str {
    match k {
        Kind::LENGTH => "m",
        Kind::AREA => "m²",
        Kind::INERTIA => "m⁴",
        Kind::MASS => "kg",
        Kind::TIME => "s",
        Kind::FORCE => "N",
        Kind::PRESSURE => "Pa",
        Kind::MOMENT => "N·m",
        Kind::POWER => "W",
        Kind::RATE => "1/s",
        _ => "",
    }
}

impl Sheet {
    /// Every result with its letters, so another program can work it out again.
    pub fn json(&self, r: &Report) -> serde_json::Value {
        use serde_json::json;
        let units = self.stated();
        // The report has the name under Checked by only while it is for the result of now. See [`Sheet::statements`].
        let by = r.sign.as_ref().and_then(|s| s.signers.get(1)).map(|s| s.name.as_str()).filter(|n| *n == self.by.trim()).unwrap_or("");
        let checks: Vec<_> = (0..self.checks.len()).map(|n| {
            let (c, j) = (&self.checks[n], self.judge(n));
            let given = |id: &str| c.value(id);
            let taken: BTreeMap<&str, String> = if c.is_stack() { BTreeMap::new() } else { fields(c.sum(), &given).map(|f| (f.id, self.told(&units, n, f))).collect() };
            let mut v = json!({
                "name": self.label(n), "kind": c.kind, "taken": taken, "why_not": j.refused, "said": j.notes.said, "units_taken": self.units_taken(n), "sources": crate::sources::of(c.kind), "not_included": c.leaves_out(),
                "elsewhere": j.elsewhere.iter().map(|w| json!({"what": w.what, "words": w.words, "applies": !w.waived, "by": by})).collect::<Vec<_>>(),
                "letters": j.notes.marks.iter().map(|m| json!({"sign": m.sign, "value": m.value, "unit": plain(m.kind), "means": m.means})).collect::<Vec<_>>(),
                "results": j.outs.iter().map(|o| json!({"id": o.id, "name": o.name, "value": o.value, "unit": plain(o.kind), "formula": o.how, "numbers": put_in(o.how, &j.notes.marks), "why_not": j.notes.stop(o.id), "worse_by": j.notes.doubt(o.id).map(|d| d.0)})).collect::<Vec<_>>(),
            });
            if let Some(t) = j.notes.rows.as_ref().filter(|t| !t.of_sizes()) {
                v[if t.of_bolts() { "bolts" } else { "load_cases" }] = t.rows.iter().map(|r| t.head.iter().cloned().zip(r.iter().map(|c| json!(c))).collect::<serde_json::Map<_, _>>()).collect();
            }
            if c.is_stack() {
                v["gap"] = json!(c.value("gap"));
                // The largest part of the worst case first. Half a tolerance range in mm, and shares from 0 to 1.
                v["contributors"] = stack::sizes(&c.chain).map(|s| stack::shares_of(&s)).unwrap_or_default().iter().map(|s| json!({"name": s.name, "half_range_mm": s.half, "worst_case_share": s.worst, "variance_share": s.variance})).collect();
                v["temperatures"] = json!({"lowest": c.value("cold"), "highest": c.value("hot")});
                v["chain"] = c.chain.iter().filter(|r| !r.blank()).map(|r| json!({"name": r.name, "nominal": r.nominal, "plus": r.plus, "minus": r.minus, "direction": r.dir, "expansion": r.grows, "own_temperatures": r.at})).collect();
            }
            v
        }).collect();
        // Which result a limit was held against, for a program that traces one.
        let of = |v: &Verdict| (0..self.checks.len()).find(|n| self.label(*n) == v.place[0]).and_then(|n| {
            // The limits of a tolerance stack are no bounds of a calculation: they are held against its worst case.
            if self.checks[n].is_stack() {
                // With temperatures it is the worst case of the state that was worst.
                let ids = [("smallest gap, worst case", ["worst_least", "cold_least", "hot_least", "own_least"]), ("largest gap, worst case", ["worst_most", "cold_most", "hot_most", "own_most"])].into_iter().find(|(end, _)| v.what.ends_with(end))?.1;
                let outs = self.judge(n).outs;
                return ids.into_iter().find(|id| outs.iter().any(|o| o.id == *id && v.value.is_some_and(|v| (o.value * 1e3 - v).abs() < 1e-9)));
            }
            bounds(self.checks[n].kind).iter().find(|b| b.name == v.what).map(|b| b.id)
        });
        let limits: Vec<_> = r.verdicts.iter().map(|v| json!({"check": v.place[0], "id": of(v), "what": v.what, "value": v.value, "least": v.least, "most": v.most, "unit": v.unit, "verdict": v.answer.word(), "why": v.answer.why()})).collect();
        json!({"made_by": r.made_by, "title": r.title, "checks": checks, "limits": limits, "not_read": r.not_read, "by_word": r.by_word, "files": r.sources.iter().map(|s| json!({"name": s.name, "sha256": s.sha256})).collect::<Vec<_>>(), "exit_code": r.exit_code()})
    }
}
