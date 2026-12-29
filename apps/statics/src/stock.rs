//! Parts that are bought and not made: screws, nuts, washers, bearings. Their sizes, the holes that they need, and each
//! as a drawn part that can be weighed and put into others. Sizes are the nominal ones in millimetres, as makers list
//! them by the standard that is named. Threads are drawn as plain cylinders. Each table was held against the page that
//! [`Family::source`] names: our own notes, not part of this tree

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Socket,
    Button,
    Countersunk,
    Hex,
    Nut,
    LockNut,
    Washer,
    Bearing,
}

/// A size of a family, with the numbers of its table in the order of `Family::columns`.
pub struct Row {
    pub name: &'static str,
    pub v: &'static [f64],
}

const fn r(name: &'static str, v: &'static [f64]) -> Row {
    Row { name, v }
}

/// Head, its height, the key, the depth of the key.
const SOCKET: &[Row] = &[r("M2", &[2., 3.8, 2., 1.5, 1.]), r("M2.5", &[2.5, 4.5, 2.5, 2., 1.1]), r("M3", &[3., 5.5, 3., 2.5, 1.3]), r("M4", &[4., 7., 4., 3., 2.]), r("M5", &[5., 8.5, 5., 4., 2.5]), r("M6", &[6., 10., 6., 5., 3.]), r("M8", &[8., 13., 8., 6., 4.]), r("M10", &[10., 16., 10., 8., 5.]), r("M12", &[12., 18., 12., 10., 6.]), r("M16", &[16., 24., 16., 14., 8.]), r("M20", &[20., 30., 20., 17., 10.])];
const BUTTON: &[Row] = &[r("M3", &[3., 5.7, 1.65, 2., 1.04]), r("M4", &[4., 7.6, 2.2, 2.5, 1.3]), r("M5", &[5., 9.5, 2.75, 3., 1.56]), r("M6", &[6., 10.5, 3.3, 4., 2.08]), r("M8", &[8., 14., 4.4, 5., 2.6]), r("M10", &[10., 17.5, 5.5, 6., 3.12]), r("M12", &[12., 21., 6.6, 8., 4.16])];
const COUNTERSUNK: &[Row] = &[r("M3", &[3., 6., 1.7, 2., 1.2]), r("M4", &[4., 8., 2.3, 2.5, 1.8]), r("M5", &[5., 10., 2.8, 3., 2.3]), r("M6", &[6., 12., 3.3, 4., 2.5]), r("M8", &[8., 16., 4.4, 5., 3.5]), r("M10", &[10., 20., 5.5, 6., 4.4]), r("M12", &[12., 24., 6.5, 8., 4.6])];
/// Over the flats, and the height of the head.
const HEX: &[Row] = &[r("M3", &[3., 5.5, 2.]), r("M4", &[4., 7., 2.8]), r("M5", &[5., 8., 3.5]), r("M6", &[6., 10., 4.]), r("M8", &[8., 13., 5.3]), r("M10", &[10., 16., 6.4]), r("M12", &[12., 18., 7.5]), r("M16", &[16., 24., 10.]), r("M20", &[20., 30., 12.5])];
const NUT: &[Row] = &[r("M2", &[2., 4., 1.6]), r("M2.5", &[2.5, 5., 2.]), r("M3", &[3., 5.5, 2.4]), r("M4", &[4., 7., 3.2]), r("M5", &[5., 8., 4.7]), r("M6", &[6., 10., 5.2]), r("M8", &[8., 13., 6.8]), r("M10", &[10., 16., 8.4]), r("M12", &[12., 18., 10.8]), r("M16", &[16., 24., 14.8]), r("M20", &[20., 30., 18.])];
const LOCK_NUT: &[Row] = &[r("M3", &[3., 5.5, 4.]), r("M4", &[4., 7., 5.]), r("M5", &[5., 8., 5.]), r("M6", &[6., 10., 6.]), r("M8", &[8., 13., 8.]), r("M10", &[10., 17., 10.]), r("M12", &[12., 19., 12.]), r("M16", &[16., 24., 16.])];
/// Hole, outside, thickness.
const WASHER: &[Row] = &[r("M2", &[2.2, 5., 0.3]), r("M2.5", &[2.7, 6., 0.5]), r("M3", &[3.2, 7., 0.5]), r("M4", &[4.3, 9., 0.8]), r("M5", &[5.3, 10., 1.]), r("M6", &[6.4, 12., 1.6]), r("M8", &[8.4, 16., 1.6]), r("M10", &[10.5, 20., 2.]), r("M12", &[13., 24., 2.5]), r("M16", &[17., 30., 3.]), r("M20", &[21., 37., 3.])];
/// Shaft, outside, width.
const BEARING: &[Row] = &[r("623", &[3., 10., 4.]), r("624", &[4., 13., 5.]), r("625", &[5., 16., 5.]), r("626", &[6., 19., 6.]), r("608", &[8., 22., 7.]), r("6000", &[10., 26., 8.]), r("6001", &[12., 28., 8.]), r("6002", &[15., 32., 9.]), r("6003", &[17., 35., 10.]), r("6004", &[20., 42., 12.]), r("6005", &[25., 47., 12.]), r("6200", &[10., 30., 9.]), r("6201", &[12., 32., 10.]), r("6202", &[15., 35., 11.]), r("6203", &[17., 40., 12.]), r("6204", &[20., 47., 14.]), r("6205", &[25., 52., 15.])];

/// Thread, pitch and the drill for it (ISO 2306), and the close, the usual and the wide hole to pass through (ISO 273).
pub const HOLES: &str = "Holes to pass through: ISO 273, law.resource.org/pub/in/bis/S01/is.1821.1987.pdf. Pitch and the hole to cut a thread into: ISO 2306, cdn.standards.iteh.ai, sample of ISO 2306:1972";
const THREADS: &[(&str, [f64; 5])] = &[("M2", [0.4, 1.6, 2.2, 2.4, 2.6]), ("M2.5", [0.45, 2.05, 2.7, 2.9, 3.1]), ("M3", [0.5, 2.5, 3.2, 3.4, 3.6]), ("M4", [0.7, 3.3, 4.3, 4.5, 4.8]), ("M5", [0.8, 4.2, 5.3, 5.5, 5.8]), ("M6", [1., 5., 6.4, 6.6, 7.]), ("M8", [1.25, 6.8, 8.4, 9., 10.]), ("M10", [1.5, 8.5, 10.5, 11., 12.]), ("M12", [1.75, 10.2, 13., 13.5, 14.5]), ("M16", [2., 14., 17., 17.5, 18.5]), ("M20", [2.5, 17.5, 21., 22., 24.])];

const LENGTHS: &[f64] = &[4., 5., 6., 8., 10., 12., 16., 20., 25., 30., 35., 40., 45., 50., 55., 60., 65., 70., 80., 90., 100., 110., 120.];

pub const FAMILIES: [Family; 8] = [Family::Socket, Family::Button, Family::Countersunk, Family::Hex, Family::Nut, Family::LockNut, Family::Washer, Family::Bearing];

fn mm(v: f64) -> String {
    format!("{} mm", (v * 1000.).round() / 1000.)
}

impl Family {
    pub fn title(self) -> &'static str {
        match self {
            Family::Socket => "Socket head screw",
            Family::Button => "Button head screw",
            Family::Countersunk => "Countersunk screw",
            Family::Hex => "Hex head screw",
            Family::Nut => "Nut",
            Family::LockNut => "Nut with a nylon ring",
            Family::Washer => "Washer",
            Family::Bearing => "Ball bearing",
        }
    }

    pub fn standard(self) -> &'static str {
        match self {
            Family::Socket => "ISO 4762",
            Family::Button => "ISO 7380-1",
            Family::Countersunk => "DIN 7991",
            Family::Hex => "ISO 4017",
            Family::Nut => "ISO 4032",
            Family::LockNut => "DIN 985",
            Family::Washer => "ISO 7089",
            Family::Bearing => "ISO 15",
        }
    }

    /// The page where the sizes were read.
    pub fn source(self) -> &'static str {
        match self {
            Family::Socket => "fasten.it/norms/norm/din_en_iso_4762",
            Family::Button => "fasten.it/norms/norm/din_en_iso_7380-1",
            Family::Countersunk => "fasten.it/norms/norm/din_7991",
            Family::Hex => "fasten.it/norms/norm/din_en_iso_4017",
            Family::Nut => "law.resource.org/pub/in/bis/S01/is.1364.3.2002.pdf, the text of ISO 4032:1999",
            Family::LockNut => "fasten.it/norms/norm/din_985",
            Family::Washer => "fasten.it/norms/norm/din_en_iso_7089",
            Family::Bearing => "igus.co.uk/ball-bearings/wiki/ball-bearing-dimension-table",
        }
    }

    pub fn rows(self) -> &'static [Row] {
        match self {
            Family::Socket => SOCKET,
            Family::Button => BUTTON,
            Family::Countersunk => COUNTERSUNK,
            Family::Hex => HEX,
            Family::Nut => NUT,
            Family::LockNut => LOCK_NUT,
            Family::Washer => WASHER,
            Family::Bearing => BEARING,
        }
    }

    pub fn is_screw(self) -> bool {
        matches!(self, Family::Socket | Family::Button | Family::Countersunk | Family::Hex)
    }

    fn columns(self) -> &'static [&'static str] {
        match self {
            Family::Socket | Family::Button => &["Thread", "Head", "Head height", "Hex key size", "Key engagement"],
            Family::Countersunk => &["Thread", "Head", "Head height", "Hex key size", "Key engagement"],
            Family::Hex => &["Thread", "Width across flats", "Head is high"],
            Family::Nut | Family::LockNut => &["Thread", "Width across flats", "Height"],
            Family::Washer => &["Hole", "Outside", "Thickness"],
            Family::Bearing => &["Shaft", "Outside", "Width"],
        }
    }
}

/// One that was picked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    pub family: Family,
    pub row: usize,
    /// Only screws have one.
    pub long: f64,
}

/// The lengths that are sold of a size: from about its own thickness to ten times that.
pub fn lengths(f: Family, row: usize) -> Vec<f64> {
    if !f.is_screw() {
        return vec![];
    }
    let d = f.rows()[row].v[0];
    let least = if f == Family::Countersunk { f.rows()[row].v[2] + d * 0.5 } else { d };
    LENGTHS.iter().copied().filter(|l| *l >= least && *l <= (d * 10.).min(120.)).collect()
}

impl Pick {
    pub fn new(family: Family, row: usize) -> Pick {
        let row = row.min(family.rows().len() - 1);
        let all = lengths(family, row);
        let d = family.rows()[row].v[0];
        let long = all.iter().copied().min_by(|a, b| (a - d * 4.).abs().total_cmp(&(b - d * 4.).abs())).unwrap_or(0.);
        Pick { family, row, long }
    }

    /// "M3 x 12 ISO 4762", as it stands in a parts list.
    pub fn name(&self) -> String {
        let size = self.family.rows()[self.row].name;
        match self.family {
            Family::Bearing => format!("Bearing {size}"),
            f if f.is_screw() => format!("{size} x {} {}", self.long, f.standard()),
            f => format!("{size} {}", f.standard()),
        }
    }

    /// Its sizes, and the holes that it needs.
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let row = &self.family.rows()[self.row];
        let mut out: Vec<(&'static str, String)> = self.family.columns().iter().zip(row.v).map(|(n, v)| (*n, mm(*v))).collect();
        if self.family.is_screw() {
            out.insert(1, ("Length", mm(self.long)));
        }
        if let Some((_, t)) = THREADS.iter().find(|t| t.0 == row.name) {
            out.push(("Pitch", mm(t[0])));
            if self.family.is_screw() {
                out.push(("Tap drill", mm(t[1])));
            }
            out.push(("Clearance hole", format!("{}, close {}, wide {}", mm(t[3]), mm(t[2]), mm(t[4]))));
        }
        if self.family == Family::Countersunk {
            out.push(("Cone for the head", format!("{} wide, 90°", mm(row.v[1]))));
        }
        if self.family == Family::Bearing {
            out.push(("Seat for it", format!("{} for a light push fit, and check a first print or cut", mm(row.v[1]))));
        }
        out
    }

    /// It as a part that can be drawn, weighed and changed.
    pub fn part(&self) -> String {
        let v = self.family.rows()[self.row].v;
        let step = |name: &str, what: &str| format!("\n[[step]]\nname = \"{name}\"\n{what}\n");
        let circle = |d: f64| format!("{{ circle = \"{}\" }}", mm(d));
        let hole = |d: f64| format!("{{ circle = \"{}\", hole = true }}", mm(d));
        let six = |s: f64| format!("{{ polygon = [6, \"{}\"] }}", mm(s));
        let pull = |name: &str, on: &str, by: f64, shape: String| step(name, &format!("do = \"pull\"\non = \"{on}\"\nby = \"{}\"\nshape = [{shape}]", mm(by)));
        let cut = |name: &str, on: &str, by: f64, shape: String| step(name, &format!("do = \"cut\"\non = \"{on}\"\nby = \"{}\"\nshape = [{shape}]", mm(by)));
        let steps = match self.family {
            Family::Socket | Family::Button => pull("Shank", "ground", self.long, circle(v[0])) + &pull("Head", "Shank.top", v[2], circle(v[1])) + &cut("Key", "Head.top", v[4], six(v[3])),
            // Its length is told with the head.
            Family::Countersunk => step("Screw", &format!("do = \"turn\"\non = \"front\"\naround = \"y\"\nshape = [{{ points = [[\"0\", \"0\"], [\"{r}\", \"0\"], [\"{r}\", \"{a}\"], [\"{h}\", \"{l}\"], [\"0\", \"{l}\"]] }}]", r = mm(v[0] / 2.), h = mm(v[1] / 2.), a = mm(self.long - (v[1] - v[0]) / 2.), l = mm(self.long))),
            Family::Hex => pull("Shank", "ground", self.long, circle(v[0])) + &pull("Head", "Shank.top", v[2], six(v[1])),
            Family::Nut | Family::LockNut => pull("Nut", "ground", v[2], format!("{}, {}", six(v[1]), hole(v[0]))),
            Family::Washer => pull("Washer", "ground", v[2], format!("{}, {}", circle(v[1]), hole(v[0]))),
            Family::Bearing => {
                // The gap between the rings shows as a shallow groove.
                let ring = (v[1] - v[0]) / 2. * 0.28;
                pull("Rings", "ground", v[2], format!("{}, {}", circle(v[1]), hole(v[0]))) + &cut("Gap", "Rings.top", v[2] * 0.08, format!("{}, {}", circle(v[1] - 2. * ring), hole(v[0] + 2. * ring)))
            }
        };
        // For its weight alone: which steel a bought part is made of, its maker says.
        format!("name = \"{}\"\nmaterial = \"Steel S235\"\n{steps}", self.name())
    }
}

/// Finds by what people type: "m3 12", "m4 washer", "608".
pub fn find(text: &str) -> Vec<Pick> {
    // An x between sizes is a sign, as in "m3x12". The one in "hex" is a letter.
    let all: Vec<char> = text.to_lowercase().replace('×', " x ").chars().collect();
    let letter = |i: Option<usize>| i.and_then(|i| all.get(i)).is_some_and(|c| c.is_alphabetic());
    let text: String = all.iter().enumerate().map(|(i, c)| if *c == 'x' && !letter(i.checked_sub(1)) && !letter(Some(i + 1)) { ' ' } else { *c }).collect();
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for f in FAMILIES {
        for (row, x) in f.rows().iter().enumerate() {
            let mut p = Pick::new(f, row);
            let about = format!("{} {}", f.title(), f.standard()).to_lowercase();
            let fits = words.iter().all(|w| {
                if x.name.to_lowercase() == *w {
                    return true;
                }
                if let Some(l) = w.trim_end_matches("mm").parse::<f64>().ok().filter(|l| lengths(f, row).contains(l)) {
                    p.long = l;
                    return true;
                }
                w.len() > 1 && !w.starts_with(|c: char| c.is_ascii_digit()) && !(w.starts_with('m') && w[1..].parse::<f64>().is_ok()) && about.contains(w)
            });
            if fits {
                out.push(p);
            }
        }
    }
    out
}

/// The pitch of a thread, in mm.
pub fn pitch(thread: &str) -> Option<f64> {
    THREADS.iter().find(|t| t.0 == thread).map(|t| t.1[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_hold_together() {
        for f in FAMILIES {
            for (i, x) in f.rows().iter().enumerate() {
                assert_eq!(x.v.len(), f.columns().len(), "{} {}", f.title(), x.name);
                assert!(x.v.iter().all(|v| *v > 0.));
                if i > 0 && f != Family::Bearing {
                    assert!(x.v.iter().zip(f.rows()[i - 1].v).all(|(a, b)| a >= b), "{} {} is smaller than the one before", f.title(), x.name);
                }
                let p = Pick::new(f, i);
                assert_eq!(f.is_screw(), p.long > 0.);
                assert!(p.part().contains("[[step]]") && !p.facts().is_empty());
                if f.is_screw() || matches!(f, Family::Nut | Family::LockNut | Family::Washer) {
                    let d: f64 = x.name[1..].parse().unwrap();
                    let t = THREADS.iter().find(|t| t.0 == x.name).unwrap().1;
                    // The hole for the thread is what is left when the pitch is taken off.
                    assert!((d - t[0] - t[1]).abs() < 0.11, "{}", x.name);
                    assert!(t[2] > d && t[3] > t[2] && t[4] > t[3]);
                }
            }
        }
    }

    #[test]
    fn they_are_found_as_they_are_spoken_of() {
        let names = |s: &str| find(s).iter().map(Pick::name).collect::<Vec<_>>();
        assert_eq!(names("m3 x 12 socket"), ["M3 x 12 ISO 4762"]);
        assert_eq!(names("M4 washer"), ["M4 ISO 7089"]);
        assert_eq!(names("608"), ["Bearing 608"]);
        assert_eq!(names("M3x12 socket"), ["M3 x 12 ISO 4762"]);
        assert!(!names("M6 hex").is_empty() && names("M6 hex").iter().all(|n| !n.contains("4762") && !n.contains("7089")), "{:?}", names("M6 hex"));
        assert!(names("m3").len() >= 6 && !names("m3").iter().any(|n| n.starts_with("M2")));
        assert!(names("").is_empty() && names("m3 1000").is_empty());
        let p = Pick { family: Family::Socket, row: 2, long: 12. };
        assert!(p.facts().contains(&("Clearance hole", "3.4 mm, close 3.2 mm, wide 3.6 mm".into())));
        assert!(p.part().contains("name = \"M3 x 12 ISO 4762\"") && p.part().contains("polygon = [6, \"2.5 mm\"]"));
    }
}
