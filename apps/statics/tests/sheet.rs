//! The check sheet: published examples with the results that they print, every written formula worked out again, and
//! everything that must not be called held.

use std::path::PathBuf;

use quarter_report::limits::Answer;
use quarter_units::{units, Kind};
use statics::sheet::{bounds, fields, find, kind, look, Check, Made, Now, Sheet, About, KINDS, KNOWN};
use statics::sums::{full, put_in, run, start, Mark, Material, Notes, Out, SUMS};

const PSI: f64 = 4.448_221_615_260_5 / 0.0254 / 0.0254;

fn stuff(e: f64, yields: f64, nu: f64) -> Material {
    Material { name: "This material", e, yields, density: 7850., grows: 0., nu, fibres: false, source: "" }
}

fn work(id: &str, m: &Material, given: &[(&str, &str)]) -> (Vec<Out>, Notes) {
    let s = SUMS.iter().find(|s| s.id == id).unwrap();
    full(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()), Some(m)).unwrap()
}

/// What we have, divided by what is printed, is 1 within half of the last printed digit.
#[track_caller]
fn prints(v: &(Vec<Out>, Notes), name: &str, want: f64, last: f64) {
    let o = v.0.iter().find(|o| o.id == name).unwrap_or_else(|| panic!("no {name}"));
    println!("{name}: {} against {want}, {:+.3} %", o.value, (o.value / want - 1.) * 100.);
    assert!((o.value - want).abs() <= last * 0.5001, "{name}: {} against the printed {want}", o.value);
}

// ---------- published examples

/// mechanicalc.com/calculators/beam-analysis/validation, "Cantilever Beam, End Load", and
/// engineeringtoolbox.com/cantilever-beams-d_1848.html and beam-stress-deflection-d_1312.html. The last two give I and the
/// height of a rolled beam; a flat bar with the same I and height has the same stress and bend.
#[test]
fn beams_as_they_are_published() {
    let v = work("beam", &stuff(9.9e6 * PSI, 40e3 * PSI, 0.33), &[("how", "0"), ("l", "10 in"), ("f", "1000 lbf"), ("section", "1"), ("d", "1 in")]);
    prints(&v, "bend", 0.6859 * 0.0254, 1e-4 * 0.0254);
    prints(&v, "moment", 10_000. * PSI * 0.0254_f64.powi(3), 1. * PSI * 0.0254_f64.powi(3));
    prints(&v, "stress", 101_859. * PSI, 1. * PSI);
    // UB 305 x 127 x 42: I = 8196 cm⁴, 300 mm high. b = 12·I/h³ = 36.4267 mm.
    let ub = [("l", "5 m"), ("section", "0"), ("b", "36.42667 mm"), ("h", "300 mm")];
    let with = |more: &[(&'static str, &'static str)]| work("beam", &stuff(200e9, 355e6, 0.3), &[&ub[..], more].concat());
    let v = with(&[("how", "0"), ("f", "3000 N")]);
    prints(&v, "bend", 7.6e-3, 0.1e-3);
    // The page prints 27.4 for 27.452: it cuts and does not round.
    prints(&v, "stress", 27.4e6, 0.2e6);
    let v = with(&[("how", "3"), ("f", "30 kN")]);
    prints(&v, "stress", 34.3e6, 0.1e6);
    prints(&v, "bend", 2.98e-3, 0.01e-3);
    // W 12 x 35: I = 285 in⁴, y = 6.25 in. b = 1.75104 in.
    let v = work("beam", &stuff(29e6 * PSI, 50e3 * PSI, 0.3), &[("how", "2"), ("l", "100 in"), ("f", "10000 lbf"), ("section", "0"), ("b", "1.75104 in"), ("h", "12.5 in")]);
    prints(&v, "stress", 5482. * PSI, 1. * PSI);
    prints(&v, "bend", 0.025 * 0.0254, 0.001 * 0.0254);
}

/// mechanicalc.com/calculators/bolted-joint-analysis/validation, case 1: 1/4-20 of 316 steel, At = 0.0318 in², tightened to
/// 0.67 of 30 ksi, C = 0.157, pulled with 500 lbf. Printed: preload 640, opens at 759, bolt 718 lbf.
#[test]
fn a_bolted_joint_as_it_is_published() {
    // The page rounds 639.2 lbf to 640 and goes on with that. F_pre = T / (K·d), so T = 0.2 · 0.25 in · 640 lbf = 32 lbf·in.
    let v = work("bolt", &stuff(1., 1., 0.3), &[("thread", "13"), ("own_d", "0.25 in"), ("own_a", "0.0318 in2"), ("class", "6"), ("own_proof", "30 ksi"), ("n", "1"), ("torque", "32 lbf*in"), ("k", "0.2"), ("share", "0.157"), ("pull", "500 lbf"), ("push", "0"), ("scatter", "0")]);
    let lbf = 4.448_221_615_260_5;
    prints(&v, "preload", 640. * lbf, 1. * lbf);
    prints(&v, "most", 718. * lbf, 1. * lbf);
    prints(&v, "open", 759. / 500., 1. / 500.);
}

/// engineeringtoolbox.com/torsion-shafts-d_947.html, and the sprocket shaft of www.me.psu.edu/sommer/me360/n05_static.pdf,
/// pages 3 and 4 (bending and torsion together, with its safety factor).
#[test]
fn shafts_as_they_are_published() {
    let steel = stuff(79e9 * 2.6, 355e6, 0.3);
    let solid = work("shaft", &steel, &[("d", "50 mm"), ("inner", "0"), ("torque", "1000 N*m"), ("bend", "0"), ("l", "1 m"), ("over", "1 m")]);
    // The page prints 40 764 331 Pa and then 40.8 MPa. It took 3.14 for π.
    prints(&solid, "shear", 40_764_331. * 3.14 / std::f64::consts::PI, 1.);
    prints(&solid, "twist", 1.2, 0.1);
    let hollow = work("shaft", &steel, &[("d", "50 mm"), ("inner", "30 mm"), ("torque", "1000 N*m"), ("bend", "0"), ("l", "1 m"), ("over", "1 m")]);
    prints(&hollow, "shear", 46.8e6, 0.1e6);
    prints(&hollow, "twist", 1.4, 0.1);
    let v = work("shaft", &stuff(30e6 * PSI, 77e3 * PSI, 0.3), &[("d", "0.5 in"), ("inner", "0"), ("torque", "157.6 lbf*in"), ("bend", "165 lbf*in"), ("turns", "400 rpm"), ("l", "10 in")]);
    prints(&v, "bending", 13.45e3 * PSI, 10. * PSI);
    prints(&v, "shear", 6.421e3 * PSI, 1. * PSI);
    prints(&v, "all", 17.45e3 * PSI, 10. * PSI);
    prints(&v, "yield", 4.41, 0.01);
    prints(&v, "power", 745.7, 0.4);
}

/// mechanicalc.com/calculators/column-buckling/validation, case 1. Timoshenko, Strength of Materials II, article 29, as
/// printed in problem VM127 of a public verification manual. And the numbers for aluminium 2024 that
/// en.wikipedia.org/wiki/Johnson's_parabolic_formula prints, for a short column.
#[test]
fn columns_as_they_are_published() {
    let lbf = 4.448_221_615_260_5;
    let v = work("column", &stuff(10e6 * PSI, 35e3 * PSI, 0.33), &[("ends", "0"), ("l", "24 in"), ("f", "5000 lbf"), ("section", "1"), ("d", "1 in")]);
    prints(&v, "load", 8411. * lbf, 1. * lbf);
    let v = work("column", &stuff(30e6 * PSI, 36e3 * PSI, 0.3), &[("ends", "0"), ("l", "200 in"), ("f", "1 lbf"), ("section", "0"), ("b", "0.5 in"), ("h", "0.5 in")]);
    prints(&v, "load", 38.553 * lbf, 0.001 * lbf);
    // 20 mm round, r = 5 mm, 200 mm long: l/k = 40. The page's line: 324e6 − 1/73.1e9·(324e6/2π)²·40² = 265.8 MPa.
    let v = work("column", &stuff(73.1e9, 324e6, 0.33), &[("ends", "0"), ("l", "200 mm"), ("f", "1 kN"), ("section", "1"), ("d", "20 mm")]);
    prints(&v, "bound", 66.7, 0.1);
    let page = 324e6 - (324e6 / (2. * std::f64::consts::PI)).powi(2) * 1600. / 73.1e9;
    prints(&v, "load", page * std::f64::consts::PI * 1e-4, 1.);
}

/// engineeringtoolbox.com/stress-thick-walled-tube-d_949.html, and Timoshenko, Strength of Materials II, page 213, as
/// printed in problem VM25 of a public verification manual.
#[test]
fn tubes_as_they_are_published() {
    let v = work("tube", &stuff(210e9, 900e6, 0.3), &[("d", "400 mm"), ("t", "100 mm"), ("p", "100 MPa"), ("ends", "0")]);
    prints(&v, "hoop", 167e6, 1e6);
    prints(&v, "along", 33.3e6, 0.1e6);
    let v = work("tube", &stuff(30e6 * PSI, 200e3 * PSI, 0.3), &[("d", "16 in"), ("t", "4 in"), ("p", "30000 psi"), ("ends", "1")]);
    prints(&v, "hoop", 50_000. * PSI, 1. * PSI);
    // Outside, 20 000 psi go around it and nothing else pushes there: 16 in · 20 000 / 30e6.
    prints(&v, "wider", 16. * 0.0254 * 20_000. / 30e6, 1e-9);
}

/// Timoshenko, Strength of Materials II, pages 96, 97 and 103, as printed in problem VM15 of a public verification manual:
/// 40 in radius, 1 in thick, 6 psi held fast and 1.5 psi resting.
#[test]
fn round_plates_as_they_are_published() {
    let m = stuff(30e6 * PSI, 36e3 * PSI, 0.3);
    let v = work("plate", &m, &[("d", "80 in"), ("t", "1 in"), ("p", "6 psi"), ("edge", "0")]);
    prints(&v, "bulge", 0.08736 * 0.0254, 1e-5 * 0.0254);
    prints(&v, "stress", 7200. * PSI, 1. * PSI);
    let v = work("plate", &m, &[("d", "80 in"), ("t", "1 in"), ("p", "1.5 psi"), ("edge", "1")]);
    prints(&v, "bulge", 0.08904 * 0.0254, 2e-5 * 0.0254);
    prints(&v, "stress", 2970. * PSI, 1. * PSI);
}

/// www.jtekt.co.jp, bearing knowledge, calculation examples 2 and 3: a 6308 with C = 50.9 kN, P = 3780 N, 800 turns a
/// minute. Printed for L10: 50 900 hours.
#[test]
fn a_bearing_as_it_is_published() {
    let v = work("bearing", &stuff(1., 1., 0.3), &[("type", "0"), ("c", "50.9 kN"), ("p", "3780 N"), ("turns", "800 rpm"), ("hours", "1")]);
    prints(&v, "life", 50_900. * 3600., 100. * 3600.);
}

// ---------- the formulas as they are written

/// A pocket calculator. It takes a formula with its letters, or with its numbers put in.
struct Calc<'a> {
    s: Vec<char>,
    at: usize,
    marks: &'a [Mark],
}

impl Calc<'_> {
    fn run(s: &str, marks: &[Mark]) -> f64 {
        let mut c = Calc { s: s.chars().collect(), at: 0, marks };
        let v = c.sum();
        assert_eq!(c.at, c.s.len(), "\"{s}\" stops making sense at letter {}", c.at);
        v
    }
    fn peek(&mut self) -> char {
        while self.s.get(self.at) == Some(&' ') { self.at += 1 }
        self.s.get(self.at).copied().unwrap_or('\0')
    }
    fn take(&mut self, ok: impl Fn(char) -> bool) -> String {
        let from = self.at;
        while self.s.get(self.at).is_some_and(|c| ok(*c)) { self.at += 1 }
        self.s[from..self.at].iter().collect()
    }
    fn sum(&mut self) -> f64 {
        let mut v = self.product();
        loop {
            match self.peek() {
                '+' => { self.at += 1; v += self.product() }
                '−' => { self.at += 1; v -= self.product() }
                _ => return v,
            }
        }
    }
    fn product(&mut self) -> f64 {
        let mut v = self.power();
        loop {
            match self.peek() {
                '·' => { self.at += 1; v *= self.power() }
                '/' => { self.at += 1; v /= self.power() }
                _ => return v,
            }
        }
    }
    fn power(&mut self) -> f64 {
        let v = self.one();
        match self.s.get(self.at) {
            Some('²') => { self.at += 1; v * v }
            Some('³') => { self.at += 1; v.powi(3) }
            Some('⁴') => { self.at += 1; v.powi(4) }
            Some('⁶') => { self.at += 1; v.powi(6) }
            Some('^') => { self.at += 1; v.powf(self.one()) }
            _ => v,
        }
    }
    fn one(&mut self) -> f64 {
        match self.peek() {
            '√' => { self.at += 1; self.one().sqrt() }
            '(' => {
                self.at += 1;
                let v = self.sum();
                assert_eq!(self.peek(), ')');
                self.at += 1;
                v
            }
            c if c.is_ascii_digit() || c == '-' => {
                let mut n = self.take(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '\u{a0}')).replace('\u{a0}', "");
                if self.s.get(self.at) == Some(&'e') { n += &self.take(|c| c.is_ascii_digit() || matches!(c, 'e' | '-')) }
                let v: f64 = n.parse().unwrap();
                if self.s.get(self.at) == Some(&' ') && self.s.get(self.at + 1).is_some_and(|c| c.is_alphabetic() && *c != 'π') {
                    self.at += 1;
                    let u = self.take(|c| c != ' ' && c != ')');
                    return v * units(&u).unwrap_or_else(|| panic!("no unit {u}")).0;
                }
                v
            }
            _ => {
                let w = self.take(|c| c.is_alphabetic() || c.is_ascii_digit() || c == '_');
                if w == "π" { return std::f64::consts::PI }
                self.marks.iter().find(|m| m.sign == w).unwrap_or_else(|| panic!("the letter \"{w}\" is not explained, in {}", self.s.iter().collect::<String>())).value
            }
        }
    }
}

/// Every formula on a sheet is a sum that gives the value beside it: with its letters to the last digit, and with the
/// numbers that are printed to what four digits can give. So the text cannot say one thing and the program do another.
#[test]
fn every_formula_gives_its_result_when_it_is_worked_out_again() {
    let m = Material { density: 2700., ..stuff(68.9e9, 276e6, 0.33) };
    let (mut n, mut refused) = (0, 0);
    for id in KINDS {
        let s = kind(id).unwrap();
        // Only steel has a fatigue limit by the rule.
        let m = if matches!(id, "shaft" | "line" | "tired") { Material { e: 205e9, ..m } } else { m };
        // Every choice of every box, with the others as they begin.
        let mut cases: Vec<Vec<(&str, String)>> = vec![vec![]];
        for (f, many) in [("how", 5), ("section", 5), ("ends", 4), ("edge", 2), ("type", 2), ("thread", 14), ("class", 7)] {
            if s.fields.iter().any(|x| x.id == f) {
                let many = if id == "tube" && f == "ends" { 2 } else { many };
                cases = cases.iter().flat_map(|c| (0..many).map(|i| [c.clone(), vec![(f, i.to_string())]].concat())).collect();
            }
        }
        let more: &[&[(&str, &str)]] = match id {
            // 42 and 8: 1/2-13 UNC of SAE J429 grade 5.
            "bolt" => &[&[], &[("thread", "42"), ("class", "8"), ("nut_by", "1"), ("le", "12 mm"), ("nut_s", "300 MPa"), ("nut_d", "1")], &[("thread", "8"), ("class", "0"), ("torque", "40 N·m"), ("fat_by", "1"), ("fat_r", "-0.5"), ("pull", "8 kN")], &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("fat_by", "2"), ("fat_r", "0")],
                &[("thread", "42"), ("class", "8"), ("torque", "80 N·m"), ("fat_by", "3"), ("fat_r", "0.2"), ("pull", "9 kN")], &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("fat_by", "4"), ("fat_r", "0"), ("fat_se", "60 MPa"), ("fat_su", "1040 MPa")],
                // A bracket that is pressed on at every bolt, and a load that turns from one case to the next.
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("fat_by", "4"), ("fat_r", "0"), ("fat_se", "60 MPa"), ("fat_su", "1040 MPa"), ("layout", "1"), ("x1", "0"), ("y1", "0"), ("x2", "90 mm"), ("y2", "0"), ("fx", "0"), ("fy", "0"), ("fz", "-9 kN"), ("px", "30 mm"), ("py", "0"), ("pz", "0"), ("mx", "0"), ("my", "0"), ("mz", "0")],
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("fat_by", "4"), ("fat_r", "0.9"), ("fat_se", "60 MPa"), ("fat_su", "1040 MPa"), ("cases", "1"), ("pull", "4 kN"), ("push", "0"), ("pull2", "-6 kN"), ("push2", "0")], &[("pull", "90 kN")], &[("push", "0"), ("pull", "0")], &[("cases", "3"), ("pull2", "90 kN"), ("push2", "50 N"), ("pull3", "0"), ("push3", "300 N"), ("pull4", "100 N"), ("push4", "0")], &[("cases", "1"), ("pull2", "10 N"), ("push2", "90 N"), ("heat", "1"), ("hot", "20"), ("cold", "5")],
                // What is clamped, a preload in % of yield and the pressure under the head.
                &[("parts", "2"), ("end", "1"), ("g1", "10 mm"), ("m1", "1"), ("g2", "12 mm"), ("m2", "7"), ("e2", "110 GPa"), ("shank", "5 mm"), ("bolt_e", "205 GPa"), ("tight", "2"), ("part", "0.6"), ("own_yield", "1200 MPa"), ("head_by", "1"), ("face", "40 mm"), ("hole", "30 mm"), ("allow", "300 MPa")],
                // A plate that bends: as it is, with sizes that do not all count and a joint that opens in one case, with one that opens in its only case, and with fatigue.
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("pull", "4 kN"), ("head_by", "1"), ("face", "14.6 mm"), ("hole", "11 mm"), ("allow", "300 MPa"), ("pry_by", "1"), ("pry_t", "12 mm"), ("pry_b", "30 mm"), ("pry_a", "30 mm"), ("pry_w", "50 mm"), ("pry_s", "235 MPa"), ("pry_d", "1")],
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("cases", "1"), ("pull", "4 kN"), ("push", "200 N"), ("pull2", "300 kN"), ("push2", "0"), ("head_by", "1"), ("face", "14.6 mm"), ("hole", "11 mm"), ("allow", "300 MPa"), ("pry_by", "1"), ("pry_t", "12 mm"), ("pry_b", "30 mm"), ("pry_a", "50 mm"), ("pry_w", "70 mm"), ("pry_s", "235 MPa"), ("pry_d", "1")],
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("pull", "300 kN"), ("head_by", "1"), ("face", "14.6 mm"), ("hole", "11 mm"), ("allow", "300 MPa"), ("pry_by", "1"), ("pry_t", "12 mm"), ("pry_b", "30 mm"), ("pry_a", "30 mm"), ("pry_w", "50 mm"), ("pry_s", "235 MPa"), ("pry_d", "1")],
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("fat_by", "2"), ("fat_r", "-0.5"), ("cases", "1"), ("pull", "4 kN"), ("push", "0"), ("pull2", "2 kN"), ("push2", "0"), ("head_by", "1"), ("face", "14.6 mm"), ("hole", "11 mm"), ("allow", "300 MPa"), ("pry_by", "1"), ("pry_t", "12 mm"), ("pry_b", "30 mm"), ("pry_a", "30 mm"), ("pry_w", "50 mm"), ("pry_s", "235 MPa"), ("pry_d", "1")],
                // A joint that slips: the thread and the tear-out, the shank with two planes and the bearing, two cases, and a bracket where the next hole is nearer than the edge.
                &[("thread", "8"), ("class", "0"), ("torque", "40 N·m"), ("pull", "3 kN"), ("push", "20 kN"), ("slip_by", "1"), ("cut_t", "6 mm"), ("cut_su", "360 MPa"), ("cut_h", "11 mm"), ("cut_e", "20 mm")],
                &[("thread", "42"), ("class", "8"), ("torque", "80 N·m"), ("pull", "0"), ("push", "9 kN"), ("slip_by", "1"), ("cut_n", "1"), ("cut_at", "1"), ("cut_t", "6 mm"), ("cut_su", "360 MPa"), ("cut_h", "14 mm"), ("cut_e", "60 mm")],
                &[("thread", "8"), ("class", "1"), ("torque", "60 N·m"), ("cases", "1"), ("pull", "4 kN"), ("push", "200 N"), ("pull2", "300 N"), ("push2", "7 kN"), ("slip_by", "1"), ("cut_t", "6 mm"), ("cut_su", "360 MPa"), ("cut_h", "11 mm"), ("cut_e", "20 mm")],
                &[("thread", "8"), ("class", "0"), ("torque", "40 N·m"), ("layout", "1"), ("x1", "0"), ("y1", "0"), ("x2", "30 mm"), ("y2", "0"), ("fx", "9 kN"), ("fy", "0"), ("fz", "2 kN"), ("px", "15 mm"), ("py", "0"), ("pz", "0"), ("mx", "0"), ("my", "0"), ("mz", "0"), ("slip_by", "1"), ("cut_t", "6 mm"), ("cut_su", "360 MPa"), ("cut_h", "11 mm"), ("cut_e", "60 mm")],
                // Four bolts of a bracket by their places.
                &[("layout", "3"), ("x1", "0"), ("y1", "0"), ("x2", "90 mm"), ("y2", "0"), ("x3", "0"), ("y3", "80 mm"), ("x4", "90 mm"), ("y4", "80 mm"), ("fx", "30 N"), ("fy", "-300 N"), ("fz", "50 N"), ("px", "20 mm"), ("py", "40 mm"), ("pz", "70 mm"), ("mx", "0"), ("my", "2 N·m"), ("mz", "0")]],
            "beam" => &[&[], &[("kg", "0.4 kg")]],
            "gap" => &[&[], &[("to2", "-30"), ("ti2", "-20")]],
            "column" => &[&[("l", "100 mm")], &[("l", "2 m")]],
            "shaft" => &[&[("inner", "3 mm")], &[("inner", "0")], &[("inner", "0"), ("su", "900 MPa"), ("kf", "1.5"), ("kfs", "1.3"), ("surface", "2"), ("change", "2")], &[("m1", "0.4 kg"), ("a1", "40 mm")], &[("m2", "300 g"), ("a2", "90 mm")], &[("m1", "0.4 kg"), ("a1", "40 mm"), ("m2", "300 g"), ("a2", "90 mm")]],
            "line" => &[&[], &[("inner", "8 mm"), ("weight", "1"), ("k1", "3 kg")], &[("f2", "400 N"), ("x2", "500 mm"), ("a2", "90"), ("k2", "2 kg"), ("su", "900 MPa"), ("kf", "1.5"), ("kfs", "1.3"), ("surface", "2"), ("change", "3")]],
            "cases" => &[&[], &[("held", "2"), ("cases", "3"), ("x2", "300 mm"), ("q1", "5 N"), ("q2", "-8 N"), ("q3", "0"), ("q4", "3"), ("w3", "10 N"), ("p4", "-20 N")], &[("held", "0"), ("x1", "400 mm")], &[("held", "3"), ("section", "1"), ("d", "16 mm"), ("cases", "1"), ("m1", "4 N·m"), ("m2", "-2 N·m")]],
            "tired" => &[&[], &[("load", "1"), ("low", "20"), ("notch", "1"), ("q", "0.8"), ("surface", "1"), ("sure", "4"), ("heat_c", "300")], &[("load", "2"), ("surface", "3"), ("sure", "2"), ("heat_c", "450"), ("d", "80 mm"), ("notch", "1")], &[("shape", "2"), ("surface", "4"), ("sure", "6"), ("low", "-300"), ("su", "1500")]],
            "press" => &[&[], &[("di", "20 mm"), ("tq", "300 N·m"), ("ax", "500 N")], &[("dx", "0.07 mm"), ("mup", "0.2")], &[("di", "20 mm"), ("dx", "0.06 mm"), ("mup", "0.15")]],
            // 4.5 mm is under 3 diameters of M1.6 and over the pitch of M24.
            "tap" => &[&[("le", "4.5 mm")], &[("thread", "42"), ("class", "8"), ("le", "15 mm")], &[("le", "4 mm"), ("load", ""), ("su", "600 MPa")]],
            "pull" => &[&[], &[("wire", "1"), ("su", "1900 MPa"), ("r1", "3"), ("r2", "2.5")], &[("wire", "2"), ("su", "1500 MPa"), ("fi", "9"), ("f", "8")], &[("wire", "1"), ("su", "1900"), ("fi", "0")]],
            "wind" => &[&[], &[("way", "1"), ("wire", "2"), ("su", "1900 MPa"), ("pin", "5"), ("l1", "0"), ("l2", "0")]],
            "spring" => &[&[], &[("cases", "3"), ("f2", "12"), ("f3", "3"), ("f4", "7")], &[("coils", "1"), ("free", "40 mm"), ("su", "2000 MPa")], &[("by", "1"), ("x", "7 mm"), ("coils", "2"), ("free", "40 mm"), ("su", "2000 MPa")]],
            "bearing" => &[
                &[],
                &[("by", "1"), ("fr", "150 N"), ("fa", "120 N"), ("x", "0.56"), ("y", "1.7"), ("c0", "1370 N"), ("x0", "0.6"), ("y0", "0.5")],
                &[("by", "1"), ("fr", "60 N"), ("fa", "120 N"), ("x", "0.56"), ("y", "1.7"), ("c0", "1370 N"), ("x0", "0.6"), ("y0", "0.5")],
                &[("by", "1"), ("fr", "150 N"), ("c0", "1370 N")],
            ],
            _ => &[&[]],
        };
        for c in &cases {
            for extra in more {
                let given = |f: &str| extra.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).or_else(|| c.iter().find(|g| g.0 == f).map(|g| g.1.clone())).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default());
                let (outs, notes) = match full(s, &given, Some(&m)) {
                    Ok(r) => r,
                    // A2-70 and A4-80 in M20 and M24: nobody read a value for them. Seven cases of a bolted joint, two of a tapped hole.
                    Err(e) if e.contains("under M20") => {
                        refused += 1;
                        continue;
                    }
                    Err(e) => panic!("{id} {c:?}: {e}"),
                };
                for o in outs {
                    let f = o.how.split(", ").next().unwrap();
                    let f = f.split_once(" = ").map_or(f, |x| x.1);
                    let (exact, shown) = (Calc::run(f, &notes.marks), Calc::run(&put_in(o.how, &notes.marks), &[]));
                    let near = |a: f64, part: f64| (a - o.value).abs() <= o.value.abs() * part;
                    assert!(near(exact, 1e-9), "{id}, {}: {} gives {exact}, and not {}", o.name, o.how, o.value);
                    assert!(near(shown, 6e-3), "{id}, {}: {} gives {shown}, and not {}", o.name, put_in(o.how, &notes.marks), o.value);
                    n += 1;
                }
            }
        }
    }
    println!("{n} formulas worked out again");
    assert!(n > 3000 && refused == 36, "{n}, {refused}");
}

// ---------- sheets

fn steel() -> Made {
    Made::known(0)
}

fn sheet(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Bracket".into(), made: steel(), checks: vec![c], ..Sheet::default() }
}

const ARM: [(&str, &str); 7] = [("how", "0"), ("l", "200"), ("f", "50"), ("section", "0"), ("b", "20"), ("h", "10"), ("t", "")];

fn arm(more: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Answer {
    let j = sheet("beam", &[&ARM[..], more].concat(), limits).judge(0);
    // What stands behind it are the points that nobody checked: tests/first_missed.rs.
    assert!(j.verdicts[1..].iter().all(|v| v.least.or(v.most).is_none() && matches!(v.answer, Answer::NotChecked(_))), "{:?}", j.verdicts);
    j.verdicts[0].answer.clone()
}

#[track_caller]
fn not(a: &Answer, why: &str) {
    assert!(matches!(a, Answer::NotChecked(w) if w.contains(why)), "{a:?} does not say \"{why}\"");
}

#[test]
fn a_limit_is_held_crossed_or_too_close() {
    // 50 N · 200 mm · 5 mm / 1666.7 mm⁴ = 30 MPa, and 235 / 30 = 7.833.
    assert_eq!(arm(&[], &[("yield", "2")]), Answer::Held);
    assert_eq!(arm(&[], &[("yield", "8")]), Answer::Crossed);
    assert_eq!(arm(&[], &[("stress", "20")]), Answer::Crossed);
    assert_eq!(arm(&[], &[("stress", "31 MPa")]), Answer::Held);
    not(&arm(&[], &[("yield", "7.83")]), "Too close to the limit to call");
    not(&arm(&[], &[("stress", "30")]), "Too close to the limit to call");
    // δ = 50·200³/(3·210e3·1666.7) = 0.381 mm.
    assert_eq!(arm(&[], &[("bend", "0.5")]), Answer::Held);
    assert_eq!(arm(&[], &[("bend", "0.3 mm")]), Answer::Crossed);
    for bad in ["0.5 N", "x", "-1", "0", "1,234.5", "nan", "inf"] {
        assert!(matches!(arm(&[], &[("bend", bad)]), Answer::NotChecked(_)), "{bad}");
    }
    not(&arm(&[], &[]), "No limit");
    not(&arm(&[], &[("bend", "   ")]), "No limit");
}

#[test]
fn a_value_that_nobody_typed_is_never_filled_in() {
    for id in ["l", "f", "b", "h"] {
        assert!(matches!(arm(&[(id, "")], &[("yield", "2")]), Answer::NotChecked(_)), "{id}");
    }
    not(&arm(&[("how", "")], &[("yield", "2")]), "Select: ");
    not(&arm(&[("section", "")], &[("yield", "2")]), "Select: ");
    not(&arm(&[("how", "9")], &[("yield", "2")]), "Select: ");
    // A new one has no number in it at all.
    for k in KINDS {
        let c = Check::new(k);
        let given = |id: &str| c.value(id);
        assert!(fields(c.sum(), &given).filter(|f| matches!(f.ask, statics::sums::Ask::Number { .. })).all(|f| c.value(f.id).is_empty()), "{k}");
        for b in bounds(k) {
            let j = sheet(k, &[], &[(b.id, "2")]).judge(0);
            assert!(j.verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))) && j.outs.is_empty(), "{k} {}", b.id);
        }
    }
}

#[test]
fn a_material_without_a_source_or_with_fibres_checks_nothing() {
    let with = |f: &dyn Fn(&mut Made)| { let mut s = sheet("beam", &ARM, &[("yield", "2")]); f(&mut s.made); s.judge(0).verdicts[0].answer.clone() };
    assert_eq!(with(&|_| ()), Answer::Held);
    not(&with(&|m| m.source = " ".into()), "Enter the source");
    not(&with(&|m| m.name.clear()), "Enter a material");
    not(&with(&|m| m.same = None), "is isotropic");
    not(&with(&|m| m.same = Some(false)), "unconservative");
    not(&with(&|m| m.yields.clear()), "Yield stress");
    not(&with(&|m| m.e = "0".into()), "greater than 0");
    not(&with(&|m| m.yields = "235 GPa".into()), "Check");
    not(&with(&|m| m.e = "210 MPa".into()), "Check");
    not(&with(&|m| m.nu = "3".into()), "between 0 and 0.5");
    // The density is only asked for where it counts.
    // A beam that is to carry itself needs it (audit A9); told that the weight is in the load already, it does not.
    not(&with(&|m| m.density.clear()), "density");
    let mut s = sheet("beam", &[ARM.as_slice(), &[("weight", "1")]].concat(), &[("yield", "2")]);
    s.made.density.clear();
    assert_eq!(s.judge(0).verdicts[0].answer, Answer::Held);
    let mut s = sheet("shaft", &[("d", "16"), ("inner", "0"), ("torque", "10"), ("bend", "5"), ("turns", "1000"), ("l", "300")], &[("whirl", "1.5"), ("yield", "2")]);
    assert!(s.judge(0).verdicts[..2].iter().all(|v| v.answer == Answer::Held), "{:?}", s.judge(0).verdicts);
    s.made.density.clear();
    let j = s.judge(0);
    assert_eq!(j.verdicts[0].answer, Answer::Held);
    not(&j.verdicts[1].answer, "density");
}

#[test]
fn a_sum_whose_conditions_do_not_hold_is_not_checked() {
    let y = [("yield", "1.5")];
    not(&arm(&[("l", "40")], &y), "times the height");
    not(&arm(&[("l", "60"), ("f", "50 kN")], &[("bend", "90")]), "above yield");
    // Past the yield point the safety factor itself is still right: the load was too much.
    assert_eq!(arm(&[("f", "50 kN")], &y), Answer::Crossed);
    let mut s = sheet("beam", &ARM, &[("bend", "900"), ("stress", "1000")]);
    (s.made.yields, s.made.e) = ("900".into(), "10 GPa".into());
    s.checks[0].given.insert("f", "500".into());
    s.judge(0).verdicts.iter().filter(|v| v.least.or(v.most).is_some()).for_each(|v| not(&v.answer, "a tenth of the length"));
    // A strip 2 mm wide and 100 mm high, 2 m long: it tips over long before it yields.
    not(&arm(&[("b", "2"), ("h", "100"), ("l", "2 m")], &y), "lateral-torsional buckling");
    assert_eq!(arm(&[("b", "100"), ("h", "2"), ("l", "100"), ("f", "10")], &y), Answer::Held, "lying flat it cannot");
    // A tube of 100 x 0.2 mm, an I beam and a box of sheet: they fold. d/t = 500 against 0.07·210/0.235 = 62.6.
    not(&arm(&[("section", "2"), ("d", "100"), ("t", "0.2"), ("l", "1 m")], &y), "can buckle locally");
    not(&arm(&[("section", "4"), ("b", "100"), ("h", "100"), ("t", "1"), ("w", "5"), ("l", "1 m")], &y), "flange is slender");
    not(&arm(&[("section", "3"), ("b", "100"), ("h", "100"), ("t", "0.5"), ("l", "1 m")], &y), "can buckle locally");
    // IPE 100 over 1 m holds (1.76·12.4 mm·√(210/0.235) = 652 mm is too short for it, so it says so), and over 0.6 m too.
    let ipe = [("section", "4"), ("b", "55"), ("h", "100"), ("t", "5.7"), ("w", "4.1"), ("f", "1 kN")];
    not(&arm(&[&ipe[..], &[("l", "1 m")]].concat(), &y), "lateral-torsional buckling");
    assert_eq!(arm(&[&ipe[..], &[("l", "600")]].concat(), &y), Answer::Held);
    let column = sheet("column", &[("l", "1 m"), ("f", "100"), ("section", "2"), ("d", "100"), ("t", "0.5"), ("ends", "0")], &[("buckle", "2")]);
    not(&column.judge(0).verdicts[0].answer, "can buckle locally");
    let plate = |d: &str, t: &str, p: &str, limit: (&'static str, &str)| sheet("plate", &[("d", d), ("t", t), ("p", p), ("edge", "0")], &[limit]).judge(0).verdicts[0].answer.clone();
    assert_eq!(plate("100", "3", "1", ("yield", "2")), Answer::Held);
    not(&plate("20", "3", "1", ("yield", "2")), "times the thickness");
    not(&plate("1000", "3", "1", ("yield", "0.1")), "half the thickness");
    let bearing = |p: &str| sheet("bearing", &[("type", "0"), ("c", "10 kN"), ("p", p), ("turns", "1000")], &[("life", "10 h")]).judge(0).verdicts[0].answer.clone();
    assert_eq!(bearing("4.9 kN"), Answer::Held);
    not(&bearing("5.1 kN"), "half of the dynamic load rating");
}

#[test]
fn shear_that_a_sum_leaves_out_keeps_a_near_limit_open() {
    // A bar 5 times as long as it is high: shear adds 3·2.6·(1/25)·... = E/(G·κ)·h²/(4·L²) = 2.6·1.2/4/25 = 3.1 %.
    let short = [("l", "50"), ("f", "1 kN"), ("weight", "1")];
    let j = sheet("beam", &[&ARM[..], &short].concat(), &[("bend", "1")]).judge(0);
    let (part, why) = j.notes.doubt("bend").unwrap();
    assert!((part - 2.6 * 1.2 / 4. / 25.).abs() < 1e-6, "{part} {why}");
    // δ = 1000·50³/(3·210e3·1666.7) = 0.11905 mm, and 0.1228 with shear.
    let at = |l: &str| sheet("beam", &[&ARM[..], &short].concat(), &[("bend", l)]).judge(0).verdicts[0].answer.clone();
    not(&at("0.121"), "Shear is neglected");
    assert_eq!((at("0.124"), at("0.11")), (Answer::Held, Answer::Crossed));
}

/// Before this day the bolt of an open joint was said to carry F_pre + C·P, which is less than all of P.
#[test]
fn the_bolt_of_an_open_joint_carries_all_of_its_pull() {
    let given = [("thread", "6"), ("class", "0"), ("n", "1"), ("torque", "2"), ("pull", "10 kN"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.3")];
    let j = sheet("bolt", &given, &[("proof", "1.1"), ("open", "1.2"), ("slip", "1")]).judge(0);
    // M6: 2 N·m / (0.2·6 mm) = 1667 N. The bolt has 10 kN, and 20.12 mm²·580 MPa = 11.67 kN.
    let get = |n: &str| j.outs.iter().find(|o| o.id == n).unwrap().value;
    assert!((get("most") - 10_000.).abs() < 1e-6 && (get("proof") - 1.167).abs() < 1e-3);
    assert_eq!(j.verdicts[1].answer, Answer::Crossed);
    not(&j.verdicts[2].answer, "no shear load");
    // With a push an open joint holds nothing by friction.
    let j = sheet("bolt", &[&given[..], &[("push", "10")]].concat(), &[("slip", "1")]).judge(0);
    assert_eq!((j.verdicts[0].value, &j.verdicts[0].answer), (Some(0.), &Answer::Crossed));
    // The lowest tension counts against opening, and the highest against the proof stress.
    let shut = sheet("bolt", &[&given[..], &[("torque", "10"), ("pull", "1 kN")]].concat(), &[("open", "1")]).judge(0);
    let get = |n: &str| shut.outs.iter().find(|o| o.id == n).unwrap().value;
    assert!((get("most") - (8333.333 * 1.3 + 200.)).abs() < 0.01 && (get("open") - 8333.333 * 0.7 / 800.).abs() < 1e-4);
    for (id, bad) in [("n", "2.5"), ("scatter", "1"), ("scatter", "-0.1"), ("scatter", "")] {
        assert!(run(kind("bolt").unwrap(), &|f| if f == id { bad.into() } else { kind("bolt").unwrap().fields.iter().find(|x| x.id == f).map(start).unwrap_or_default() }).is_err(), "{id} {bad}");
    }
}

// ---------- the file

fn full_sheet() -> Sheet {
    let mut s = sheet("beam", &ARM, &[("yield", "2"), ("bend", "0.5")]);
    (s.company, s.by) = ("Mill & Sons".into(), "A. Person".into());
    s.checks[0].given.remove("t");
    (s.checks[0].name, s.checks[0].why) = ("Long arm = the left one".into(), "Load from the test of 3 May".into());
    s.part = Some(About { file: "bracket.step".into(), sha256: "ab".repeat(32) });
    for k in &KINDS[1..] {
        s.checks.push(Check::new(k));
    }
    s
}

#[test]
fn a_sheet_opens_again_as_it_was() {
    let s = full_sheet();
    let t = s.to_text();
    let again = Sheet::read(t.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{t}"));
    assert_eq!(again.to_text(), t);
    assert_eq!((&again.made, &again.part, &again.checks[0].name, &again.company), (&s.made, &s.part, &s.checks[0].name, &s.company));
    for n in 0..s.checks.len() {
        let (a, b) = (s.judge(n), again.judge(n));
        assert_eq!((a.verdicts, a.outs), (b.verdicts, b.outs), "{}", s.label(n));
    }
    // As Windows and its editor write it.
    assert_eq!(Sheet::read(format!("\u{feff}{}", t.replace('\n', "\r\n")).as_bytes()).unwrap().to_text(), t);
    assert!(t.contains("Length [l] = 200 mm") && t.contains("Safety factor, yield (min) [limit yield] = 2\n"), "{t}");
    // A name with a line break stays one line and cannot bring lines of its own.
    let mut s = s;
    s.checks[0].name = "x\nLength [l] = 1 mm".into();
    assert_eq!(Sheet::read(s.to_text().as_bytes()).unwrap().checks[0].given["l"], "200 mm");
}

#[test]
fn a_damaged_sheet_is_refused_with_its_line() {
    let t = full_sheet().to_text();
    for (from, to, why) in [
        ("Length [l]", "Lenght [ll]", "no such input"),
        ("Length [l] = 200 mm", "Length [l] 200 mm", "enter a name"),
        ("Width [b] = 20 mm", "Width [l] = 20 mm", "appears twice"),
        ("Cross section [section] = Rectangular bar", "Cross section [section] = Rectangular bra", "one of"),
        ("[Beam]", "[Beem]", "not recognized"),
        ("the same every way = yes", "the same every way = perhaps", "yes or no"),
        ("E = 210 GPa", "F = 210 GPa", "not recognized"),
        ("part = bracket.step", "part = ../../secret.step", "without a folder"),
        ("part = bracket.step", "part = /etc/passwd", "without a folder"),
        ("part = bracket.step", "part = ..", "without a folder"),
        ("Statics check sheet 1", "Statics check sheet 2", "newer"),
        ("Statics check sheet 1", "Something else", "not a calculation sheet"),
    ] {
        assert!(t.contains(from), "{from}");
        let e = Sheet::read(t.replacen(from, to, 1).as_bytes()).err().unwrap_or_else(|| panic!("{to} was read"));
        assert!(e.contains(why), "{to}: {e}");
    }
    for b in [&b""[..], b"\0\0\0", &[0xff, 0xfe, 0x41], &vec![b'a'; 2 << 20]] {
        assert!(Sheet::read(b).is_err());
    }
    // Cut off anywhere, it is refused: the last limit could have lost a digit.
    for i in (0..t.trim_end().len()).filter(|i| t.is_char_boundary(*i)) {
        assert!(Sheet::read(&t.as_bytes()[..i]).is_err(), "cut at {i}");
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let d = std::env::temp_dir().join(format!("statics-sheet-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Folder(d)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn a_part_that_changed_or_is_gone_leaves_the_sheet_open() {
    let d = Folder::new("part");
    let file = d.0.join("bracket.step");
    std::fs::write(&file, statics::sample::BRACKET).unwrap();
    let seen = look("bracket.step", statics::sample::BRACKET).unwrap();
    let mut s = sheet("beam", &ARM, &[("yield", "2")]);
    for p in ["notch", "held"] {
        s.checks[0].seen.insert(p, "drawing 4, sheet 2".into());
    }
    s.part = Some(About { file: "bracket.step".into(), sha256: seen.sha256.clone() });
    let now = find(&s, &d.0);
    assert!(matches!(now, Now::Same(_)));
    let r = s.report(&now, Some(("bracket.check", "ab")));
    assert_eq!((r.exit_code(), r.by_word.len(), r.sources.len()), (5, 2, 2), "{:?}", r.not_read);
    assert!(r.not_read.is_empty() && r.headline().starts_with("1 check passed"), "{}", r.headline());
    assert_eq!(r.sources[0].sha256, seen.sha256);
    // The sample bracket is far shorter than 200 mm, or not: the sheet says it when it is.
    assert_eq!(s.too_long(0, &now).is_empty(), seen.across.unwrap() >= 200.);
    s.checks[0].given.insert("l", "9 m".into());
    assert_eq!(s.too_long(0, &now).len(), 1);
    s.checks[0].given.insert("l", "200".into());
    // One byte more.
    std::fs::write(&file, [statics::sample::BRACKET, b" "].concat()).unwrap();
    let r = s.report(&find(&s, &d.0), None);
    assert!(r.exit_code() == 5 && r.not_read[0].contains("has changed"), "{:?}", r.not_read);
    for (bytes, why) in [(&b""[..], "Could not read"), (b"ISO-10303-21;", "Could not read"), (&statics::sample::BRACKET[..400], "Could not read")] {
        std::fs::write(&file, bytes).unwrap();
        let r = s.report(&find(&s, &d.0), None);
        assert!(r.exit_code() == 5 && r.not_read[0].contains(why), "{:?}", r.not_read);
    }
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(matches!(find(&s, &d.0), Now::Not(w) if w.contains("not a file")));
    std::fs::remove_dir(&file).unwrap();
    let r = s.report(&find(&s, &d.0), None);
    assert!(r.exit_code() == 5 && r.not_read[0].contains("not beside the sheet"), "{:?}", r.not_read);
}

#[test]
fn the_report_has_everything_to_hand_in() {
    let mut s = full_sheet();
    s.part = None;
    s.title = "<b>Bracket</b>".into();
    s.made.source = "Certificate 4711".into();
    let r = s.report(&Now::None, None);
    let p = quarter_report::page::page(&r);
    for want in ["&lt;b&gt;Bracket&lt;/b&gt;", "Mill &amp; Sons", "A. Person", "Entered by hand. Source given: Certificate 4711", "σ = M·c / I", "10 N·m · 5 mm / 1667 mm⁴", "30 MPa", "Safety factor, yield", "≥ 2", "Not included in this calculation", "Self-weight, unless", "Fatigue, welds, notches", "Load from the test of 3 May", "Calculation sheet (not saved)", concat!("Statics ", env!("CARGO_PKG_VERSION"))] {
        assert!(p.contains(want), "{want} is not on the page");
    }
    // The six sums with nothing in them are not checked, and nobody is told that all held.
    assert!(r.exit_code() == 5 && p.contains("Not everything was checked"));
    assert!(quarter_report::book::book(&r).unwrap().starts_with(b"PK"));
    assert_eq!(Sheet::default().report(&Now::None, None).exit_code(), 5);
    assert_eq!(KNOWN.len(), 11);
    let _ = Kind::NUMBER;
}

#[test]
fn the_sample_sheet_is_as_the_program_writes_it() {
    let s = Sheet::read(statics::sample::SHEET.as_bytes()).unwrap();
    assert_eq!(s.to_text(), statics::sample::SHEET);
    let r = s.report(&Now::None, None);
    println!("{}", r.sorted().iter().map(|v| format!("{} {} {} {:?}\n", v.place[0], v.what, v.found, v.answer)).collect::<String>());
    // One limit is crossed, and the others are held. Of the six points beside them two are closed by a person's words.
    assert_eq!((r.exit_code(), r.count(|a| *a == Answer::Crossed), r.count(|a| *a == Answer::Held), r.count(|a| matches!(a, Answer::NotChecked(_)))), (3, 1, 4, 4));
    assert!(r.by_word.len() == 2 && r.headline().starts_with("1 of 9 checks failed, 4 not checked"), "{}", r.headline());
}
