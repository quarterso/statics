//! An assembly as text: which parts stand in it, each from its own file, and the mates that hold them together.
//!
//! ```toml
//! name = "Shaft support"
//!
//! [[part]]
//! name = "Base"
//! file = "base.part"
//! fixed = true
//!
//! [[part]]
//! name = "Block"
//! file = "block.part"
//! at = [0, 0, 8]
//!
//! [[mate]]
//! name = "Mate 1"
//! do = "against"
//! part = ["Block", "Body.bottom"]
//! to = ["Base", "Plate.top"]
//! ```
//!
//! `at` is where the origin of the part stands, in mm, and `turn` how it is turned: a direction as long as the angle in
//! degrees. Both are what the mates gave last, so a file can be looked at before it is solved again.

use toml::Table;
use toml::Value as T;

use crate::{Reads, text};

/// The ending of these files.
pub const ENDS: &str = "assy";

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Assembly {
    pub name: String,
    pub parts: Vec<Part>,
    pub mates: Vec<Mate>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Part {
    /// Its own name in this assembly, such as "Screw 2".
    pub name: String,
    /// A `.part` or a STEP file, from the folder of the assembly.
    pub file: String,
    /// The part number for the parts list. Empty: the name of the file.
    pub number: String,
    /// What it is made of, where its file does not say.
    pub material: String,
    /// It stays where it is, and the others move to it.
    pub fixed: bool,
    pub at: [f64; 3],
    pub turn: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Two flat faces look at each other, `by` apart.
    Against,
    /// Two flat faces look the same way, the one of `part` further out by `by`.
    Flush,
    /// Two round faces have one axis.
    Concentric,
    /// The ways that two flat faces look have this angle between them, or two axes.
    Angle,
}

pub const HOWS: [How; 4] = [How::Against, How::Flush, How::Concentric, How::Angle];

impl How {
    pub fn word(self) -> &'static str {
        match self {
            How::Against => "against",
            How::Flush => "flush",
            How::Concentric => "concentric",
            How::Angle => "angle",
        }
    }
}

/// A face of one of the parts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Spot {
    pub part: String,
    pub face: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mate {
    pub name: String,
    pub how: How,
    /// The part that is put in place, and what it is put on.
    pub part: Spot,
    pub to: Spot,
    /// A distance such as "2 mm", or an angle such as "30 deg". Empty is 0.
    pub by: String,
    /// Left out, but kept.
    pub off: bool,
}

impl Mate {
    /// The distance in mm or the angle in degrees.
    pub fn value(&self) -> Result<f64, String> {
        let t = self.by.trim();
        if t.is_empty() || self.how == How::Concentric {
            return Ok(0.);
        }
        if self.how != How::Angle {
            return crate::length(t, &[]);
        }
        let t = ["degrees", "degree", "deg", "°"].iter().find_map(|e| t.strip_suffix(e)).unwrap_or(t);
        crate::plain(t.trim(), &[])
    }
}

fn three(r: &Reads, key: &str) -> Result<[f64; 3], String> {
    let Some(v) = r.t.get(key) else { return Ok([0.; 3]) };
    let one = |v: &T| match v {
        T::Integer(i) => Some(*i as f64),
        T::Float(f) if f.is_finite() => Some(*f),
        _ => None,
    };
    v.as_array().and_then(|a| a.iter().map(one).collect::<Option<Vec<f64>>>()).and_then(|v| v.try_into().ok()).map_or_else(|| r.err(key, "a list of 3 numbers, such as [0, 0, 8]"), Ok)
}

fn tables<'a>(t: &'a Table, key: &str) -> Result<Vec<&'a Table>, String> {
    match t.get(key) {
        None => Some(vec![]),
        Some(T::Array(a)) => a.iter().map(T::as_table).collect::<Option<_>>(),
        Some(_) => None,
    }
    .ok_or_else(|| format!("The assembly: \"{key}\" has to be a list, each begun with [[{key}]]."))
}

impl Assembly {
    pub fn read(s: &str) -> Result<Assembly, String> {
        let t: Table = s.parse().map_err(|e: toml::de::Error| format!("The file could not be read: {}", e.message()))?;
        let r = Reads { t: &t, step: "The assembly" };
        r.only(&["name", "part", "mate"])?;
        let mut a = Assembly { name: r.say("name")?, ..Assembly::default() };
        for (i, t) in tables(&t, "part")?.into_iter().enumerate() {
            let name = t.get("name").and_then(text).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Part {}", i + 1));
            let r = Reads { t, step: &name };
            r.only(&["name", "file", "number", "material", "fixed", "at", "turn"])?;
            if a.parts.iter().any(|p| p.name == name) {
                return Err(format!("Two parts are called {name}. Each needs its own name, since mates point at it."));
            }
            let p = Part { file: r.say("file")?, number: r.say("number")?, material: r.say("material")?, fixed: r.yes("fixed")?, at: three(&r, "at")?, turn: three(&r, "turn")?, name: name.clone() };
            if p.file.is_empty() {
                return Err(format!("{name}: \"file\" is missing."));
            }
            a.parts.push(p);
        }
        for (i, t) in tables(&t, "mate")?.into_iter().enumerate() {
            let name = t.get("name").and_then(text).unwrap_or_else(|| format!("Mate {}", i + 1));
            let r = Reads { t, step: &name };
            r.only(&["name", "do", "part", "to", "by", "off"])?;
            let what = r.say("do")?;
            let how = HOWS.into_iter().find(|h| h.word() == what).ok_or_else(|| format!("{name}: \"do\" has to be against, flush, concentric or angle, and it is \"{what}\"."))?;
            let spot = |key: &str| {
                let [part, face] = r.some::<2>(key)?.ok_or_else(|| format!("{name}: \"{key}\" is missing. It is the name of a part and of its face."))?;
                if a.parts.iter().any(|p| p.name == part) { Ok(Spot { part, face }) } else { Err(format!("{name}: there is no part called {part}.")) }
            };
            a.mates.push(Mate { how, part: spot("part")?, to: spot("to")?, by: r.say("by")?, off: r.yes("off")?, name });
        }
        Ok(a)
    }

    /// The same text for the same assembly, so Git shows only what a person changed.
    pub fn write(&self) -> String {
        let q = |s: &str| T::String(s.into()).to_string();
        let list = |v: [f64; 3]| format!("[{}]", v.map(|x| near(x).to_string()).join(", "));
        let mut o = format!("name = {}\n", q(&self.name));
        for p in &self.parts {
            o += &format!("\n[[part]]\nname = {}\nfile = {}\n", q(&p.name), q(&p.file));
            for (k, v) in [("number", &p.number), ("material", &p.material)] {
                if !v.is_empty() {
                    o += &format!("{k} = {}\n", q(v));
                }
            }
            if p.fixed {
                o += "fixed = true\n";
            }
            for (k, v) in [("at", p.at), ("turn", p.turn)] {
                if v.iter().any(|x| near(*x) != 0.) {
                    o += &format!("{k} = {}\n", list(v));
                }
            }
        }
        for m in &self.mates {
            o += &format!("\n[[mate]]\nname = {}\ndo = {}\n", q(&m.name), q(m.how.word()));
            for (k, s) in [("part", &m.part), ("to", &m.to)] {
                o += &format!("{k} = [{}, {}]\n", q(&s.part), q(&s.face));
            }
            if !m.by.trim().is_empty() {
                o += &format!("by = {}\n", q(&m.by));
            }
            if m.off {
                o += "off = true\n";
            }
        }
        o
    }

    /// A name that no part has yet: "Screw", "Screw 2".
    pub fn free_name(&self, want: &str) -> String {
        let want = if want.trim().is_empty() { "Part" } else { want.trim() };
        std::iter::once(want.to_string()).chain((2..).map(|n| format!("{want} {n}"))).find(|n| !self.parts.iter().any(|p| p.name == *n)).unwrap_or_default()
    }

    pub fn free_mate(&self) -> String {
        (1..).map(|n| format!("Mate {n}")).find(|n| !self.mates.iter().any(|m| m.name == *n)).unwrap_or_default()
    }

    /// Takes a part out, and the mates that hold it.
    pub fn remove(&mut self, i: usize) {
        if i < self.parts.len() {
            let gone = self.parts.remove(i).name;
            self.mates.retain(|m| m.part.part != gone && m.to.part != gone);
        }
    }

    /// Another name for a part, also in its mates.
    pub fn rename(&mut self, i: usize, name: &str) {
        let Some(old) = self.parts.get(i).map(|p| p.name.clone()) else { return };
        self.parts[i].name = name.into();
        for s in self.mates.iter_mut().flat_map(|m| [&mut m.part, &mut m.to]) {
            if s.part == old {
                s.part = name.into();
            }
        }
    }
}

/// To a millionth, as a file keeps it, and never -0.
fn near(v: f64) -> f64 {
    (v * 1e6).round() / 1e6 + 0.
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "name = \"Two\"\n\n[[part]]\nname = \"Base\"\nfile = \"base.part\"\nfixed = true\n\n[[part]]\nname = \"Pin \\\"A\\\"\"\nfile = \"pin.step\"\nnumber = \"QX-7\"\nmaterial = \"Steel S235\"\nat = [1.5, 0, -8]\nturn = [180, 0, 0]\n\n[[mate]]\nname = \"Mate 1\"\ndo = \"against\"\npart = [\"Pin \\\"A\\\"\", \"flat z 8\"]\nto = [\"Base\", \"Plate.top\"]\nby = \"2 mm\"\n\n[[mate]]\nname = \"Mate 2\"\ndo = \"angle\"\npart = [\"Pin \\\"A\\\"\", \"flat x 8\"]\nto = [\"Base\", \"Plate.side 1\"]\nby = \"30 deg\"\noff = true\n";

    #[test]
    fn it_is_written_as_it_was_read() {
        let a = Assembly::read(TEXT).unwrap();
        assert_eq!(a.parts[1].at, [1.5, 0., -8.]);
        assert_eq!((a.mates[0].value(), a.mates[1].value()), (Ok(2.), Ok(30.)));
        assert_eq!(Assembly::read(&a.write()).unwrap(), a);
        assert_eq!(a.write(), a.write().parse::<Table>().map(|_| Assembly::read(&a.write()).unwrap().write()).unwrap());
        // An inch is an inch, and no unit is mm.
        let by = |t: &str| Mate { by: t.into(), ..a.mates[0].clone() }.value();
        assert!((by("0.5 in").unwrap() - 12.7).abs() < 1e-9);
        assert_eq!(by("3"), Ok(3.));
        assert!(by("3 kg").is_err());
    }

    #[test]
    fn what_is_wrong_in_a_file_is_said() {
        let bad = |from: &str, to: &str| Assembly::read(&TEXT.replacen(from, to, 1)).unwrap_err();
        assert!(bad("[\"Base\", \"Plate.top\"]", "[\"Gone\", \"Plate.top\"]").contains("no part called Gone"));
        assert!(bad("\"against\"", "\"glued\"").contains("against, flush, concentric or angle"));
        assert!(bad("file = \"base.part\"\n", "").contains("Base: \"file\" is missing"));
        assert!(bad("[1.5, 0, -8]", "[1.5, 0]").contains("a list of 3 numbers"));
        assert!(bad("fixed = true", "fixd = true").contains("fixd"));
    }

    #[test]
    fn a_name_and_a_part_go_with_their_mates() {
        let mut a = Assembly::read(TEXT).unwrap();
        a.rename(0, "Foot");
        assert_eq!(a.mates[0].to.part, "Foot");
        assert_eq!((a.free_name("Foot"), a.free_mate()), ("Foot 2".into(), "Mate 3".into()));
        a.remove(1);
        assert!(a.parts.len() == 1 && a.mates.is_empty());
    }
}
