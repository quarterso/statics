//! Row 21: the mass and the centre of mass of an assembly, from its STEP file:
//! `statics mass ASSEMBLY.step [--densities DENSITIES.csv] [--json]`.
//!
//! Every use of every part is read with where the file puts it, a part used three times counts three times, each at its
//! own place. The volume, centre and second moments of each solid come from its faces (crates/solid, step/mass.rs). The
//! density of a part comes from the file where the file gives one, else from the densities list that the person gives,
//! else the use is Not checked with the reason: no density is ever taken for granted.
//!
//! The densities list has the columns `part` and `density` (with its unit in the cell, or in the heading: "density
//! (g/cm3)"), and ends with the line `end of the densities`. Names are matched without regard to small and capital
//! letters. A density of 0 or less, or without a unit, leaves its part Not checked. One under 10 kg/m³ or over 25 000
//! kg/m³ too: no solid part is that light or that heavy, and such a number is mostly a wrong unit. The same holds for a
//! density that the file gives: then the list is used for that part when it names it, and that is said.
//!
//! The total is only told when every use is counted. Otherwise the answer is Not checked, with the mass of the uses that
//! were counted, said as such: a total over missing parts is not the total. A file that is cut is refused.

use quarter_solid::step::{Assembly, assembly};
use quarter_units::{Kind, number, read};
use serde_json::{Value, json};

use crate::tab;

pub const END: &str = "end of the densities";
const USAGE: &str = "usage: statics mass ASSEMBLY.step [--densities DENSITIES.csv] [--json]\n";
/// Lighter or heavier than any solid part, in kg/m³.
const LIGHTEST: f64 = 10.;
const HEAVIEST: f64 = 25_000.;

const COLUMNS: [(&str, &[&str]); 3] = [("part", &["part", "name", "product", "partname"]), ("density", &["density", "rho"]), ("material", &["material"])];

/// One row of the densities list.
#[derive(Clone, Debug)]
pub struct Given {
    pub line: usize,
    pub part: String,
    /// kg/m³, or why it cannot be used.
    pub density: Result<f64, String>,
}

/// The rows of a densities list. A list that is cut, has no part or density column, or names a part twice is refused.
pub fn densities(text: &str) -> Result<Vec<Given>, String> {
    let t = tab::read_with(text, END, "densities list", &COLUMNS, |c| if c == "density" { &[Kind::DENSITY] } else { &[] })?;
    if t.at[0].is_none() || t.at[1].is_none() {
        return Err("the densities list needs a part column and a density column.".into());
    }
    if t.rows.is_empty() {
        return Err("the densities list has a heading and no part.".into());
    }
    let mut out: Vec<Given> = vec![];
    // Each name once, in any case of letters: looked up by name, so a long list is read in one pass.
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for r in &t.rows {
        let part = t.cell(r, 0).to_string();
        if part.is_empty() {
            return Err(format!("line {}: the part is blank.", r.line));
        }
        if let Some(line) = seen.insert(part.to_lowercase(), r.line) {
            return Err(format!("\"{part}\" is in line {line} and in line {}: which density is right is not known here.", r.line));
        }
        let cell = t.cell(r, 1);
        let density = (|| -> Result<f64, String> {
            if cell.is_empty() {
                return Err("its density is blank. A blank is not 0.".to_string());
            }
            let plain = match (read(cell, Kind::NUMBER, "").is_ok(), &t.units[1]) {
                (true, None) => return Err(format!("its density \"{cell}\" has no unit. Write it in the cell or in the heading. No unit is assumed.")),
                (true, Some(u)) => u.as_str(),
                (false, _) => "",
            };
            let v = read(cell, Kind::DENSITY, plain).map_err(|e| format!("its density \"{cell}\": {e}"))?;
            if !v.is_finite() || v <= 0. {
                return Err(format!("its density \"{cell}\" is 0 or less. A density has to be more than 0."));
            }
            if !(LIGHTEST..=HEAVIEST).contains(&v) {
                return Err(format!("its density \"{cell}\" is {} kg/m³, and no solid part is lighter than {LIGHTEST} or heavier than {HEAVIEST} kg/m³. Check the unit.", number(v)));
            }
            Ok(v)
        })();
        out.push(Given { line: r.line, part, density });
    }
    Ok(out)
}

/// One use of a part in the roll-up.
#[derive(Clone, Debug)]
pub struct Row {
    /// From the top of the assembly down to this use, divided by " / ".
    pub path: String,
    pub part: String,
    /// mm³.
    pub volume: Option<f64>,
    /// kg/m³.
    pub density: Option<f64>,
    /// Where the density comes from.
    pub from: String,
    /// kg.
    pub mass: Option<f64>,
    /// mm, in the axes of the file.
    pub centre: Option<[f64; 3]>,
    /// Why it is not counted. Empty when it is.
    pub why: Vec<String>,
    /// The product by its #id, and the assemblies above it (#id and name), from the top.
    pub product: u32,
    pub above: Vec<(u32, String)>,
    /// ∫ r rᵀ dm about its own centre, kg·mm², in the axes of the file.
    second: [[f64; 3]; 3],
}

impl Row {
    pub fn counted(&self) -> bool {
        self.why.is_empty() && self.mass.is_some()
    }
}

#[derive(Debug)]
pub struct Rollup {
    pub file: String,
    pub rows: Vec<Row>,
    /// The number of different parts.
    pub parts: usize,
    /// kg, of the uses that are counted.
    pub mass: f64,
    /// mm, of the uses that are counted.
    pub centre: Option<[f64; 3]>,
    /// The inertia tensor about the centre of mass, kg·mm², in the axes of the file: Ixx = ∫(y² + z²) dm on the diagonal,
    /// and -∫x·y dm and so on beside it.
    pub inertia: Option<[[f64; 3]; 3]>,
    /// The principal moments of inertia, least first, kg·mm².
    pub principal: Option<[f64; 3]>,
    pub notes: Vec<String>,
}

impl Rollup {
    pub fn counted(&self) -> usize {
        self.rows.iter().filter(|r| r.counted()).count()
    }

    /// Every use is counted.
    pub fn whole(&self) -> bool {
        !self.rows.is_empty() && self.counted() == self.rows.len()
    }

    pub fn exit_code(&self) -> i32 {
        if self.whole() { 0 } else { 5 }
    }

    pub fn text(&self) -> String {
        let n = |v: f64| sig(v, 6);
        let mut t = format!("Mass of the assembly {}\n{} uses of {} parts, {} counted.\n", self.file, self.rows.len(), self.parts, self.counted());
        let at = |c: [f64; 3]| format!("x = {} mm, y = {} mm, z = {} mm", mm(c[0]), mm(c[1]), mm(c[2]));
        if self.whole() {
            t += &format!("Total mass: {} kg\n", n(self.mass));
            if let Some(c) = self.centre {
                t += &format!("Centre of mass: {} (in the axes of the file)\n", at(c));
            }
            if let (Some(i), Some(p)) = (self.inertia, self.principal) {
                t += &format!("Inertia about the centre of mass, in the axes of the file: Ixx = {}, Iyy = {}, Izz = {} kg·mm²\n", n(i[0][0]), n(i[1][1]), n(i[2][2]));
                t += &format!("Products of inertia: Pxy = {}, Pyz = {}, Pzx = {} kg·mm² (Pxy = ∫x·y dm; the tensor has -Pxy)\n", n(-i[0][1]), n(-i[1][2]), n(-i[2][0]));
                t += &format!("Principal moments of inertia: {}, {}, {} kg·mm²\n", n(p[0]), n(p[1]), n(p[2]));
            }
        } else {
            let open = self.rows.len() - self.counted();
            t += &format!("Total mass: Not checked. {open} of the {} uses {} not counted, so there is no total of the assembly.\n", self.rows.len(), if open == 1 { "is" } else { "are" });
            match self.counted() {
                0 => {}
                1 => t += &format!("The one use that is counted comes to {} kg. That is not the mass of the assembly.\n", n(self.mass)),
                k => t += &format!("The {k} uses that are counted come to {} kg. That is not the mass of the assembly.\n", n(self.mass)),
            }
            t += "Centre of mass: Not checked.\n";
        }
        t += "Uses:\n";
        for r in &self.rows {
            if r.counted() {
                t += &format!("  {}: {}, {} cm³, {} kg/m³ ({}), {} kg, at {}\n", r.path, r.part, n(r.volume.unwrap_or(0.) / 1000.), n(r.density.unwrap_or(0.)), r.from, n(r.mass.unwrap_or(0.)), at(r.centre.unwrap_or([0.; 3])));
            }
        }
        for r in self.rows.iter().filter(|r| !r.counted()) {
            t += &format!("Not checked: {}: {}: {}\n", r.path, r.part, r.why.join("; "));
        }
        for x in &self.notes {
            t += &format!("Note: {x}\n");
        }
        t += "Method: each solid is cut into triangles along its faces, and its volume, centre and second moments are summed over them. Every use counts at its own place: its centre is turned and moved, and its second moments turned, then moved to the centre of the whole (parallel axes). Round faces are cut finely, so the volume of a round part is a little under the exact one.\n";
        t
    }

    pub fn json(&self) -> Value {
        let code = self.exit_code();
        let v3 = |c: [f64; 3]| json!({"x": c[0], "y": c[1], "z": c[2]});
        json!({
            "result": if code == 0 { "complete" } else { "not checked" }, "exit": code, "file": self.file,
            "units": {"mass": "kg", "length": "mm", "volume": "mm3", "density": "kg/m3", "inertia": "kg mm2"},
            "uses": self.rows.len(), "parts": self.parts, "counted": self.counted(),
            "total_mass": if self.whole() { json!(self.mass) } else { Value::Null },
            "mass_of_the_uses_counted": self.mass,
            "centre_of_mass": if self.whole() { self.centre.map_or(Value::Null, v3) } else { Value::Null },
            "inertia_about_centre": if self.whole() { self.inertia.map_or(Value::Null, |i| json!(i)) } else { Value::Null },
            "principal_moments": if self.whole() { self.principal.map_or(Value::Null, |p| json!(p)) } else { Value::Null },
            "rows": self.rows.iter().map(|r| json!({"path": r.path, "part": r.part, "counted": r.counted(), "volume": r.volume, "density": r.density, "density_from": r.from, "mass": r.mass, "centre": r.centre.map(v3), "not_checked": r.why})).collect::<Vec<_>>(),
            "notes": self.notes,
        })
    }
}

/// A number to `digits` significant figures, without a trail of zeros.
fn sig(v: f64, digits: i32) -> String {
    if v == 0. || !v.is_finite() {
        return number(v);
    }
    let places = (digits - 1 - v.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let s = format!("{v:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}

fn mm(v: f64) -> String {
    let s = format!("{:.3}", v + 0.);
    if s == "-0.000" { "0.000".into() } else { s }
}

fn turn(r: [[f64; 3]; 3], m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    // R M Rᵀ
    let rm = [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| r[i][k] * m[k][j]).sum::<f64>()));
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| rm[i][k] * r[j][k]).sum::<f64>()))
}

/// The roll-up of an assembly read from STEP text, with the densities list when there is one (its name and its text).
pub fn roll(file: &str, step: &str, list: Option<(&str, &str)>) -> Result<Rollup, String> {
    roll_of(file, assembly(step).as_ref().map_err(Clone::clone), list)
}

/// [`roll`] of a file whose uses were read already, or why they were not. A list that cannot be read is said first.
pub fn roll_of(file: &str, read: Result<&Assembly, String>, list: Option<(&str, &str)>) -> Result<Rollup, String> {
    let given = match list {
        Some((name, text)) => Some((name, densities(text).map_err(|e| format!("{name}: {e}"))?)),
        None => None,
    };
    let a = read?;
    let mut notes = a.notes.clone();
    let mut used = vec![false; given.as_ref().map_or(0, |g| g.1.len())];
    let mut rows = vec![];
    for u in &a.uses {
        let mut why = u.doubt.clone();
        let named = given.as_ref().and_then(|(name, g)| g.iter().position(|x| x.part.to_lowercase() == u.part.to_lowercase()).map(|k| (name, k, &g[k])));
        if let Some((_, k, _)) = named {
            used[k] = true;
        }
        let from_list = |(name, _, g): (&&str, usize, &Given)| g.density.clone().map(|d| (d, format!("{name} line {}", g.line))).map_err(|e| format!("{name} line {}: {e}", g.line));
        // A density from the file passes the same rule as one from the list. Mostly it is a wrong unit in the file.
        let in_file = match &u.density {
            Some(Ok((d, at))) if !(LIGHTEST..=HEAVIEST).contains(d) => Some(Err(format!("the file gives a density of {} kg/m³ ({at}), and no solid part is lighter than {LIGHTEST} or heavier than {HEAVIEST} kg/m³. Check the unit in the file", number(*d)))),
            d => d.clone(),
        };
        let density: Result<(f64, String), String> = match (&in_file, named) {
            (Some(Ok((d, at))), named) => {
                if let Some((name, _, Given { line, density: Ok(l), .. })) = named {
                    if (l / d - 1.).abs() > 1e-6 {
                        let note = format!("{name} line {line} says {} kg/m³ for {}, and the file says {} kg/m³. The file's is used.", number(*l), u.part, number(*d));
                        if !notes.contains(&note) {
                            notes.push(note);
                        }
                    }
                }
                Ok((*d, at.clone()))
            }
            (Some(Err(e)), Some(n)) => {
                let note = format!("For {}: {e}, so the densities list is used.", u.part);
                if !notes.contains(&note) {
                    notes.push(note);
                }
                from_list(n)
            }
            (Some(Err(e)), None) => Err(e.clone()),
            (None, Some(n)) => from_list(n),
            (None, None) => Err(if given.is_some() { "it has no density: the file gives none, and the densities list does not name it".into() } else { "it has no density: the file gives none, and no densities list was given".into() }),
        };
        let (density, from) = match density {
            Ok((d, f)) => (Some(d), f),
            Err(e) => {
                why.push(e);
                (None, String::new())
            }
        };
        // Each solid at its own place: what it holds is turned, and its centre turned and moved.
        let (mut v, mut first, mut sq) = (0., [0.; 3], [[0.; 3]; 3]);
        for (k, f) in &u.solids {
            let s = &a.solids[*k];
            let r = [0, 1, 2].map(|i| [f.x[i], f.y[i], f.z[i]]);
            let c = f.put(s.centre);
            let j = turn(r, s.second);
            v += s.volume;
            for i in 0..3 {
                first[i] += s.volume * c[i];
                for l in 0..3 {
                    sq[i][l] += j[i][l] + s.volume * c[i] * c[l];
                }
            }
        }
        let (volume, centre, second) = if v > 0. {
            let c = first.map(|x| x / v);
            (Some(v), Some(c), [0, 1, 2].map(|i| [0, 1, 2].map(|l| sq[i][l] - v * c[i] * c[l])))
        } else {
            (None, None, [[0.; 3]; 3])
        };
        // 1 kg/m³ is 1e-9 kg in a cubic millimetre.
        let mass = density.zip(volume).map(|(d, v)| d * 1e-9 * v).filter(|m| m.is_finite());
        if mass.is_none() && why.is_empty() {
            why.push("its mass is not a number".into());
        }
        let k = density.unwrap_or(0.) * 1e-9;
        rows.push(Row { product: u.product, above: u.above.clone(), path: u.path.join(" / "), part: u.part.clone(), volume, density, from, mass, centre, why, second: second.map(|r| r.map(|x| x * k)) });
    }
    if let Some((name, g)) = &given {
        for (k, x) in g.iter().enumerate() {
            if !used[k] {
                notes.push(format!("{name} line {} names \"{}\", which is no part of the assembly.", x.line, x.part));
            }
        }
    }
    let counted: Vec<&Row> = rows.iter().filter(|r| r.counted()).collect();
    let mass: f64 = counted.iter().map(|r| r.mass.unwrap_or(0.)).sum();
    let centre = (mass > 0.).then(|| [0, 1, 2].map(|i| counted.iter().map(|r| r.mass.unwrap_or(0.) * r.centre.unwrap_or([0.; 3])[i]).sum::<f64>() / mass));
    let inertia = centre.map(|c| {
        let mut s = [[0.; 3]; 3];
        for r in &counted {
            let (m, p) = (r.mass.unwrap_or(0.), r.centre.unwrap_or([0.; 3]));
            let d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
            for i in 0..3 {
                for j in 0..3 {
                    s[i][j] += r.second[i][j] + m * d[i] * d[j];
                }
            }
        }
        let tr = s[0][0] + s[1][1] + s[2][2];
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| if i == j { tr - s[i][i] } else { -s[i][j] }))
    });
    let principal = inertia.map(|i| quarter_solid::vec::axes(i).map(|a| a.0));
    // A part is a product of the file, by its #id. Two products may have one name, and a list names parts by name.
    let mut parts: Vec<(String, u32)> = a.uses.iter().map(|u| (u.part.to_lowercase(), u.product)).collect();
    parts.sort();
    parts.dedup();
    for (k, (name, _)) in parts.iter().enumerate() {
        let n = parts.iter().filter(|p| &p.0 == name).count();
        if n > 1 && parts[..k].iter().all(|p| &p.0 != name) {
            let shown = a.uses.iter().find(|u| u.part.to_lowercase() == *name).map_or(name.clone(), |u| u.part.clone());
            let many = if n == 2 { "Two".to_string() } else { n.to_string() };
            notes.push(format!("{many} different products are named {shown}. A densities list names parts by name, so it gives them all the same density."));
        }
    }
    Ok(Rollup { file: file.to_string(), rows, parts: parts.len(), mass, centre, inertia, principal, notes })
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let (mut file, mut list, mut js) = (None::<String>, None::<String>, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--densities" => match it.next() {
                Some(v) => list = Some(v.clone()),
                None => return bad(format!("--densities needs a file.\n{USAGE}")),
            },
            f if !f.starts_with("--") && file.is_none() => file = Some(f.to_string()),
            _ => return bad(USAGE.to_string()),
        }
    }
    let Some(file) = file else { return bad(format!("one STEP file is needed.\n{USAGE}")) };
    let name = |f: &str| std::path::Path::new(f).file_name().map_or(f.to_string(), |n| n.to_string_lossy().into_owned());
    let step = match quarter_report::read_file(&file, crate::LARGEST_FILE) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let list_text = match &list {
        Some(l) => match quarter_report::read_file(l, crate::LARGEST_FILE) {
            Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
            Err(e) => return bad(format!("{l}: {e}")),
        },
        None => None,
    };
    let list_name = list.as_deref().map(name);
    let r = match roll(&name(&file), &step, list_name.as_deref().zip(list_text.as_deref())) {
        Ok(r) => r,
        Err(e) => return bad(format!("{}: {e}", name(&file))),
    };
    if js { (format!("{:#}\n", r.json()), String::new(), r.exit_code()) } else { (r.text(), String::new(), r.exit_code()) }
}
