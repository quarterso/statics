//! A value without a unit. In the window the unit stands beside its box, so a number alone is clear there. In a file nothing stands beside
//! it: 3000 in a joint in pounds, read as 3000 N, is a load four times too small and a pass that is none.
//!
//! So a sheet remembers which values had no unit in its file, and what the file says about them. They are read in the unit of their box only
//! when the line `units = metric` says so for the whole sheet, or when each of them is of a kind for which another value of the file has a
//! metric unit, and none is in inches or pounds. A length says nothing about a load. What was taken is said. Otherwise nothing is taken for
//! any of them: what needs one is Not checked, with its name. A value that is typed or picked in the window settles only itself. A 0 is 0 in
//! every unit but a temperature, and a time, a speed of turning, a power and a K/W have no other unit that a drawing in inches would mean.
//!
//! A sheet that the window saved is read as it was meant. Older ones wrote the material and the sizes of a stack as they were typed, beside
//! the words GPa, MPa, g/cm³ and mm, and every other value with its unit. They are known by their form, see `app_form`. With one value in inches or
//! pounds in it the form says nothing: a sheet that was edited by hand has it too, and 0.284 beside ksi is no density in g/cm³.

use quarter_units::{read, units, Kind};

use crate::sheet::{bounds, fields, said, with_unit, Made, Sheet, MADE};
use crate::stack::{grouped, who};
use crate::sums::{Ask, Field};

/// What the file says about all of its values together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Says {
    #[default]
    Nothing,
    /// The line `units = metric`.
    Metric,
    /// The line `units = not stated`. Statics writes it when it saves a sheet that is not clear, as the form of the window would settle it.
    NotStated,
    /// It has the form of the window, and no value in inches or pounds.
    Saved,
}

/// What a file says about its units. It is taken once, when the file is read.
#[derive(Clone, Debug, Default)]
struct FromFile {
    says: Says,
    /// The first value in inches or pounds, or an inch thread.
    inch: Option<String>,
    /// The kinds of which it has a value with a metric unit.
    metric: Vec<Kind>,
}

impl FromFile {
    /// Why the unit of the box is not taken for a value of this kind and name.
    fn why(&self, kind: Kind, name: &str) -> Option<String> {
        match (self.says, &self.inch) {
            (Says::Metric | Says::Saved, _) => None,
            (Says::NotStated, _) => Some("the sheet says that its units are not stated".into()),
            (_, Some(w)) => Some(format!("the sheet has inch or pound units ({w})")),
            _ if self.metric.contains(&kind) => None,
            _ if self.metric.is_empty() => Some("the sheet states no unit anywhere".into()),
            _ => Some(format!("no other value of the sheet has a metric unit that goes with \"{name}\"")),
        }
    }
}

/// The values that had no unit in the file, by the key of their box, as they stood there. A value that is typed anew is not one of them.
#[derive(Clone, Debug, Default)]
pub struct Bare {
    values: Vec<(String, String)>,
    file: FromFile,
}

/// Where the values of a sheet are from is no part of what it says, so two sheets that say the same are the same.
impl PartialEq for Bare {
    fn eq(&self, _: &Bare) -> bool {
        true
    }
}

impl Bare {
    pub(crate) fn keep(&mut self, key: &str, text: &str) {
        if bare(text) && !self.has(key, text) {
            self.values.push((key.into(), text.trim().into()));
        }
    }

    /// The line `units` of a file.
    pub(crate) fn states(&mut self, words: &str) -> Result<(), String> {
        self.file.says = match words.to_lowercase().as_str() {
            "" => Says::Nothing,
            "metric" => Says::Metric,
            "not stated" => Says::NotStated,
            _ => return Err("enter metric, or write the unit behind each number instead.".into()),
        };
        Ok(())
    }

    fn has(&self, key: &str, text: &str) -> bool {
        self.values.iter().any(|b| b.0 == key && b.1 == text.trim())
    }
}

/// Whether a text is a number and nothing else.
pub fn bare(text: &str) -> bool {
    let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | '/' | ' ' | '\u{a0}' | 'e' | 'E');
    text.contains(|c: char| c.is_ascii_digit()) && text.trim().chars().all(number)
}

/// Whether a number without a unit is 0, which it is in millimeters and in inches.
fn zero(text: &str) -> bool {
    !text.split(['e', 'E']).next().unwrap_or_default().contains(|c: char| matches!(c, '1'..='9'))
}

/// Whether a value is written in inches, pounds or what goes with them, also in a spelling that is not read here, such as 40 lbs.
pub fn inch(text: &str) -> bool {
    const WORDS: [&str; 25] = ["in", "inch", "inches", "ft", "foot", "feet", "yd", "mil", "mils", "thou", "lb", "lbs", "lbm", "lbf", "pound", "pounds", "kip", "kips", "slug", "oz", "ozf", "psi", "ksi", "msi", "mph"];
    text.contains('"') || text.split(|c: char| !c.is_alphabetic()).any(|w| w == "F" || WORDS.contains(&w.to_lowercase().as_str()))
}

/// Values that belong together, by their names: one in inches or pounds beside one without a unit is refused, as nobody can say what the
/// second one is in.
pub fn mixed(values: &[(&str, &str)]) -> Result<(), String> {
    let Some((with, unit)) = values.iter().find(|v| inch(v.1)) else { return Ok(()) };
    match values.iter().find(|v| bare(v.1) && !zero(v.1)) {
        Some((name, text)) => Err(format!("{name}: \"{}\" has no unit, and {with} is in inch or pound units, \"{}\". Nothing is taken for it. Write the unit behind the number.", text.trim(), unit.trim())),
        None => Ok(()),
    }
}

/// Whether this kind of value is another one in inches and pounds.
fn counts(kind: Kind) -> bool {
    !matches!(kind, Kind::NUMBER | Kind::TIME | Kind::RATE | Kind::POWER | Kind::RESISTANCE)
}

/// One value of a sheet that has a unit.
struct Value {
    key: String,
    name: String,
    text: String,
    /// The unit of its box.
    unit: &'static str,
    /// It has none in the file.
    bare: bool,
}

impl Value {
    fn kind(&self) -> Kind {
        units(self.unit).map_or(Kind::NUMBER, |u| u.1)
    }

    /// The temperatures of one size are two in one cell, as in 20..90.
    fn reads(&self) -> bool {
        read(&self.text, self.kind(), self.unit).is_ok() || self.unit == "°C" && self.text.contains("..")
    }
}

/// Whether a sheet is clear about the values that have no unit, as it stands now.
#[derive(Clone, Debug, Default)]
pub struct Stated {
    /// Why nothing is taken for any of them. It is one answer for the whole sheet.
    why: Option<String>,
    /// There is a value in inches or pounds, or an inch thread.
    inch: bool,
}

impl Stated {
    /// The same for one value. A 0 is clear, but not as a temperature: 0 °F is another one than 0 °C.
    fn unclear(&self, text: &str, unit: &str) -> Option<String> {
        if open(text, unit) { self.why.clone() } else { None }
    }
}

/// Whether a number needs its unit to be understood.
fn open(text: &str, unit: &str) -> bool {
    counts(units(unit).map_or(Kind::NUMBER, |u| u.1)) && (!zero(text) || unit == "°C")
}

impl Sheet {
    fn bare_of(&self, at: Option<usize>) -> &Bare {
        at.map_or(&self.bare, |n| &self.checks[n].bare)
    }

    /// The values with a unit of a calculation, as its choices stand, or those of the material.
    fn values(&self, at: Option<usize>) -> Vec<Value> {
        let mut out = vec![];
        let from = self.bare_of(at);
        let mut put = |key: &str, name: String, text: &str, unit: &'static str| {
            if !unit.is_empty() && !text.trim().is_empty() {
                out.push(Value { key: key.into(), name, text: text.trim().into(), unit, bare: from.has(key, text) });
            }
        };
        let Some(c) = at.map(|n| &self.checks[n]) else {
            let m = &self.made;
            for (key, text, unit) in [("E", &m.e, "GPa"), ("yield", &m.yields, "MPa"), ("density", &m.density, "g/cm³")] {
                // "Yield strength, in MPa" is the name of the box in the window.
                let name = MADE.iter().find(|s| s.0 == key).and_then(|s| s.1.split(',').next()).unwrap_or(key);
                put(key, name.into(), text, unit);
            }
            return out;
        };
        let limit = |id: &str| c.limits.get(id).cloned().unwrap_or_default();
        if c.is_stack() {
            put("limit least", "Smallest gap allowed".into(), &limit("least"), "mm");
            put("limit most", "Largest gap allowed".into(), &limit("most"), "mm");
            put("cold", "Lowest temperature".into(), &c.value("cold"), "°C");
            put("hot", "Highest temperature".into(), &c.value("hot"), "°C");
            for (i, r) in c.chain.iter().enumerate().filter(|r| !r.1.blank()) {
                for (what, text) in [("nominal size", &r.nominal), ("plus tolerance", &r.plus), ("minus tolerance", &r.minus)] {
                    put("size", format!("{}, {what}", who(i, r)), text, "mm");
                }
                // The name of a material is no value.
                if r.grows.trim().starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
                    put("size", format!("{}, expansion", who(i, r)), &r.grows, "µm/m/K");
                }
                put("size", format!("{}, its own temperatures", who(i, r)), grouped(&r.at).0, "°C");
            }
            return out;
        }
        let given = |id: &str| c.value(id);
        for f in fields(c.sum(), &given) {
            if let Ask::Number { unit, .. } = &f.ask {
                put(f.id, f.name.into(), &c.value(f.id), *unit);
            }
        }
        for b in bounds(c.kind) {
            put(&format!("limit {}", b.id), format!("Limit: {}", b.name), &limit(b.id), b.unit);
        }
        out
    }

    /// Whether the values without a unit are clear: those of all calculations, and of the material when one of them needs it.
    pub(crate) fn stated(&self) -> Stated {
        let mut all: Vec<(Option<usize>, Value)> = (0..self.checks.len()).flat_map(|n| self.values(Some(n)).into_iter().map(move |v| (Some(n), v))).collect();
        if (0..self.checks.len()).any(|n| self.has_material(n)) {
            all.extend(self.values(None).into_iter().map(|v| (None, v)));
        }
        Stated {
            // The material counts here too when no calculation needs it, as it does once the saved sheet is read again.
            inch: self.bare.file.inch.is_some() || all.iter().any(|(_, v)| inch(&v.text)) || self.values(None).iter().any(|v| inch(&v.text)),
            why: all.iter().filter(|(_, v)| v.bare && open(&v.text, v.unit)).find_map(|(at, v)| self.bare_of(*at).file.why(v.kind(), &v.name)),
        }
    }

    /// The threads that are chosen.
    fn threads(&self) -> Vec<String> {
        let mut out = vec![];
        for c in self.checks.iter().filter(|c| !c.is_stack()) {
            let given = |id: &str| c.value(id);
            out.extend(fields(c.sum(), &given).filter(|f| matches!(f.ask, Ask::Thread)).map(|f| said(f, &c.value(f.id))));
        }
        out
    }

    /// Takes down what a file says about its units, once it is read.
    pub(crate) fn settle(&mut self, text: &str) {
        let all: Vec<Value> = std::iter::once(None).chain((0..self.checks.len()).map(Some)).flat_map(|at| self.values(at)).collect();
        let threads = self.threads();
        let mut metric = vec![];
        // One that cannot be read says nothing.
        for v in all.iter().filter(|v| !v.bare && !inch(&v.text) && v.reads()) {
            metric.push(v.kind());
            // An expansion for each K names the K.
            if v.kind() == Kind::EXPANSION {
                metric.push(Kind::HEAT);
            }
        }
        // An M12 is a size in mm, as a 1/2-13 UNC is one in inches.
        if threads.iter().any(|t| t.starts_with('M')) {
            metric.push(Kind::LENGTH);
        }
        let word = all.into_iter().map(|v| v.text).find(|t| inch(t));
        // The name of an inch thread is no value in inches: the loads and the sizes beside it can all be in N and mm.
        let no_inch = word.is_none();
        let word = word.or_else(|| threads.into_iter().find(|t| t.ends_with("UNC") || t.ends_with("UNF")));
        let mut file = FromFile { says: self.bare.file.says, inch: word, metric };
        self.note(&file);
        if file.says == Says::Nothing && no_inch && self.stated().why.is_some() && self.app_form(text) {
            file.says = Says::Saved;
            self.note(&file);
        }
    }

    /// Each calculation keeps it too, as it can be put into another sheet.
    fn note(&mut self, file: &FromFile) {
        self.bare.file = file.clone();
        self.checks.iter_mut().for_each(|c| c.bare.file = file.clone());
    }

    /// Whether a file has the form in which the window saves a sheet, with nothing changed that it writes itself: all lines of the head, each line of
    /// a calculation with its words and its key, its limits too when they are empty, and a unit behind each number of a box.
    fn app_form(&self, text: &str) -> bool {
        let mut parts: Vec<Vec<&str>> = vec![vec![]];
        for l in text.lines().map(str::trim) {
            if l.starts_with('[') && l.ends_with(']') {
                parts.push(vec![]);
            } else if let (Some((key, _)), Some(part)) = (l.split_once(" ="), parts.last_mut()) {
                part.push(key.trim());
            }
        }
        let head = |keys: &[&str]| keys.iter().all(|k| parts[0].contains(k));
        if !head(&["title", "company", "by"]) || self.checks.iter().any(|c| !c.is_stack()) && !(head(&["the same every way"]) && MADE.iter().all(|m| head(&[m.0]))) {
            return false;
        }
        self.checks.iter().zip(&parts[1..]).enumerate().all(|(n, (c, lines))| {
            // The first versions had fewer limits than there are now.
            let least = match c.kind { _ if c.is_stack() => 2, "bearing" => 1, k => bounds(k).len().min(3) };
            let named = |l: &str| matches!(l, "name" | "from") || l.ends_with(']') && l.find(" [").is_some_and(|i| i > 0) && (!l.contains("[size ") || l.contains("| nominal | plus | minus |"));
            lines.contains(&"name") && lines.contains(&"from") && lines.iter().all(|l| named(l))
                && lines.iter().filter(|l| l.contains(" [limit ")).count() >= least
                && self.values(Some(n)).iter().all(|v| !v.bare || c.is_stack() && v.key == "size")
        })
    }

    pub(crate) fn has_material(&self, n: usize) -> bool {
        !self.checks[n].is_stack() && self.checks[n].sum().fields.iter().any(|f| matches!(f.ask, Ask::Material))
    }

    /// The values that a calculation is worked out from and held against, with the material when it needs one.
    fn needs(&self, n: usize) -> Vec<Value> {
        let mut all = self.values(Some(n));
        if self.has_material(n) {
            all.extend(self.values(None));
        }
        all
    }

    /// Why a calculation is not worked out: each of its inputs that has no unit in the file and that nothing is taken for. A limit is not
    /// one of them, as the calculation does not need it, and neither is the density, see `made_for`.
    pub fn without_unit(&self, n: usize) -> Option<String> {
        let mut all = self.needs(n);
        all.retain(|v| v.bare && v.key != "density" && !v.key.starts_with("limit "));
        if all.is_empty() {
            return None;
        }
        let s = self.stated();
        let why: Vec<String> = all.iter().filter_map(|v| s.unclear(&v.text, v.unit).map(|why| no_unit(&v.name, &v.text, &why))).collect();
        (!why.is_empty()).then(|| format!("{}{OR}", why.join(" ")))
    }

    /// The material that a calculation is worked out with. A density in no unit is none: what needs one waits for it, and the rest holds.
    pub(crate) fn made_for(&self, n: usize) -> Made {
        let mut made = self.made.clone();
        if self.has_material(n) && self.nothing_for(&self.stated(), None, "density", &made.density, "g/cm³") {
            made.density.clear();
        }
        made
    }

    /// Why nothing is held against this limit: it has no unit in the file, and the sheet does not say which.
    pub(crate) fn limit_without_unit(&self, n: usize, id: &str, unit: &str) -> Option<String> {
        let (key, text) = (format!("limit {id}"), self.checks[n].limits.get(id)?);
        if !self.checks[n].bare.has(&key, text) {
            return None;
        }
        self.stated().unclear(text, unit).map(|why| no_unit("The limit", text, &why) + OR)
    }

    /// The calculation whose values without a unit are spoken of for the whole sheet: the first that is no stack, as the table of a stack shows
    /// its sizes with their unit, or else the first.
    fn speaks(&self) -> Option<usize> {
        let takes = |n: &usize| self.needs(*n).iter().any(|v| v.bare && !zero(&v.text) && v.reads());
        let all: Vec<usize> = (0..self.checks.len()).filter(takes).collect();
        all.iter().copied().find(|n| !self.checks[*n].is_stack()).or(all.first().copied())
    }

    /// What was taken for the values of a calculation that have no unit in the file, one sentence each. When the whole sheet is metric it is one
    /// sentence, at one calculation.
    pub fn units_taken(&self, n: usize) -> Vec<String> {
        let mut all = self.needs(n);
        all.retain(|v| v.bare && !zero(&v.text) && v.reads());
        if all.is_empty() {
            return vec![];
        }
        let whole = match self.bare.file.says {
            Says::Metric => Some("The sheet says units = metric. Each of its numbers without a unit was taken in the metric unit of its box."),
            Says::Saved => Some("The sheet was saved by Statics. Its numbers without a unit were taken in the units beside their boxes: E in GPa, strength in MPa, density in g/cm³, sizes of a stack in mm."),
            _ => None,
        };
        if let Some(whole) = whole {
            return if self.speaks() == Some(n) { vec![whole.into()] } else { vec![] };
        }
        let s = self.stated();
        // The calculation says itself what it is Not checked for. It does not say so of a density that it can do without.
        let density = all.iter().find(|v| v.key == "density").and_then(|v| s.unclear(&v.text, v.unit).map(|why| no_unit(&v.name, &v.text, &why)));
        all.retain(|v| s.unclear(&v.text, v.unit).is_none());
        // The sizes of a stack are a table that is mostly written without a unit.
        let is_size = |v: &Value| v.key == "size" && v.unit == "mm";
        let table = all.iter().any(is_size).then(|| "Sizes without a unit in the file were taken as mm.".to_string());
        table.into_iter().chain(all.iter().filter(|v| !is_size(v)).map(|v| format!("{}: {} has no unit in the file and was taken as {}.", v.name, v.text, with_unit(&v.text, v.unit)))).chain(density).collect()
    }

    /// Whether nothing is taken for the value of this box. `at` is its calculation, or nothing for the material.
    pub(crate) fn nothing_for(&self, s: &Stated, at: Option<usize>, key: &str, text: &str, unit: &str) -> bool {
        self.bare_of(at).has(key, text) && s.unclear(text, unit).is_some()
    }

    /// A value as it is shown: with the unit that was taken for it, or with the word that it has none.
    pub(crate) fn shown(&self, s: &Stated, at: Option<usize>, key: &str, text: &str, unit: &str) -> String {
        if self.nothing_for(s, at, key, text, unit) { format!("{}, no unit", text.trim()) } else { with_unit(text.trim(), unit) }
    }

    /// The same for a box of a calculation, whatever it asks for.
    pub(crate) fn told(&self, s: &Stated, n: usize, f: &Field) -> String {
        let v = self.checks[n].value(f.id);
        match &f.ask {
            Ask::Number { unit, .. } => self.shown(s, Some(n), f.id, &v, unit),
            _ => said(f, &v),
        }
    }

    /// The line about the units of the whole sheet, when it needs one: that of the file, or that it is not clear. Without that word a sheet that is
    /// saved would have the form of the window, or a unit that was typed in one box, and both would settle the values that nobody gave a unit.
    pub(crate) fn units_line(&self, s: &Stated) -> Option<&'static str> {
        if self.bare.file.says == Says::Metric { Some("metric") } else { s.why.is_some().then_some("not stated") }
    }

    /// A value as it is saved. One that has no unit in the file gets one only when the sheet is clear and has a metric unit for its kind. A 0 too: a
    /// unit that nobody wrote would settle the others.
    pub(crate) fn saved(&self, s: &Stated, at: Option<usize>, key: &str, text: &str, unit: &str) -> String {
        let kind = units(unit).map_or(Kind::NUMBER, |u| u.1);
        let from = self.bare_of(at);
        let as_it_was = from.has(key, text) && counts(kind) && (s.why.is_some() || from.file.why(kind, key).is_some());
        if as_it_was { text.trim().into() } else { with_unit(text.trim(), unit) }
    }

    /// A size of a stack as it is saved. A number alone means mm there, and needs its unit only where the file does not say so by itself:
    /// beside a value in inches, or in a sheet that is not clear.
    pub(crate) fn saved_size(&self, s: &Stated, n: usize, text: &str, unit: &str) -> String {
        if !bare(text) || s.why.is_none() && !s.inch { text.into() } else { self.saved(s, Some(n), "size", text, unit) }
    }
}

/// The other way out, once at the end of the values that have no unit.
const OR: &str = " If every number without a unit is in the metric unit of its box, the line \"units = metric\" above the material says so for all of them.";

fn no_unit(name: &str, text: &str, why: &str) -> String {
    format!("{name}: \"{}\" has no unit, and {why}. Nothing was taken for it. Write the unit behind the number.", text.trim())
}
