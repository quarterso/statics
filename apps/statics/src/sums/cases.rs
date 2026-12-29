//! A beam or a shaft under several loads at once, in up to four load cases, also with one support more than balance needs.

use super::bend::{most, Bent, Ends};
use super::*;

const HELD: &[&str] = &["Cantilever: fixed at the left end", "Resting at both ends", "Fixed at the left end, resting at the right end", "Fixed at both ends"];

/// The ids, signs and words of one load case.
struct One {
    name: &'static str,
    given: [&'static str; 4],
    signs: [&'static str; 4],
    moment: (&'static str, &'static str, &'static str),
    stress: (&'static str, &'static str, [&'static str; 2]),
    bend: (&'static str, &'static str, &'static str),
    twist: (&'static str, &'static str, &'static str),
}

macro_rules! one {
    ($n:literal) => {
        One {
            name: concat!("Case ", $n),
            given: [concat!("p", $n), concat!("q", $n), concat!("w", $n), concat!("m", $n)],
            signs: [concat!("M_", $n), concat!("σ_", $n), concat!("δ_", $n), concat!("T_", $n)],
            moment: (concat!("moment_", $n), concat!("Case ", $n, ": largest bending moment"), concat!("M_", $n, ", each load by itself and added up")),
            stress: (concat!("stress_", $n), concat!("Case ", $n, ": largest stress"), [concat!("M_", $n, "·c / I"), concat!("√((M_", $n, "·c / I)² + 3·(T_", $n, "·c / (2·I))²), after von Mises, as J = 2·I")]),
            bend: (concat!("bend_", $n), concat!("Case ", $n, ": largest deflection"), concat!("δ_", $n, ", each load by itself and added up, along the whole length")),
            twist: (concat!("twist_", $n), concat!("Case ", $n, ": angle of twist, degrees"), concat!("T_", $n, "·L / (G·2·I)·180 / π")),
        }
    };
}
const EACH: [One; 4] = [one!("1"), one!("2"), one!("3"), one!("4")];

struct Found {
    moment: f64,
    stress: f64,
    bend: f64,
    twist: f64,
    shear: f64,
    /// How far shear alone would move it, before it is divided by G·A.
    slides: f64,
    f: f64,
}

/// Superposition: each load alone after the beam table that `sources.rs` names, then added up. A support too many gives the
/// force that keeps its end where it is, which is worked out here from the same rows.
pub(super) fn cases(i: &In) -> Result<Vec<Out>, String> {
    let (l, want, many) = (i.size("l")?, i.size("want")?, i.pick("cases") + 1);
    let x = section(i)?;
    let m = i.material("material")?;
    let round = matches!(i.pick("section"), 1 | 2);
    let ends = [Ends::Arm, Ends::Rests, Ends::Propped, Ends::Fixed][i.pick("held").min(3)];
    let empty = |id: &str| (i.given)(id).trim().is_empty();
    let place = |id: &str| -> Result<f64, String> {
        let v = i.num(id)?;
        if (0. ..=l).contains(&v) { Ok(v) } else { Err(format!("{} must be between 0 and the length.", i.raw(id).map_or("It", |f| f.name))) }
    };
    let (x1, second) = (place("x1")?, !empty("x2"));
    let x2 = if second { place("x2")? } else { 0. };
    let ei = m.e * x.i;
    let g = m.e / (2. * (1. + m.nu));

    let mut found = vec![];
    for one in &EACH[..many] {
        let [p, q, w, t] = one.given;
        let q = match (second, empty(q)) {
            (false, true) => 0.,
            (true, true) => return Err(format!("{} has no load 2. Enter it, or 0.", one.name)),
            (false, false) => return Err(format!("{} has a load 2, and its place is not entered.", one.name)),
            _ => i.num(q)?,
        };
        let (p, w, t) = (i.num(p)?, i.num(w)?, i.num(t)?.abs());
        if t > 0. && !round { return Err(format!("{} has a torque. Twist is calculated only for a round bar or a round tube.", one.name)) }
        if p == 0. && q == 0. && w == 0. && t == 0. { return Err(format!("{} has no load. Enter it, or choose fewer load cases.", one.name)) }
        let s = Bent::held(ends, l, &[(p, x1), (q, x2)], w / l);
        let at = s.places(l);
        let (up, down) = (at.iter().map(|x| s.moment(*x)).fold(f64::MIN, f64::max), at.iter().map(|x| s.moment(*x)).fold(f64::MAX, f64::min));
        let moment = up.max(-down);
        if t == 0. && moment <= 1e-9 * l * (p.abs() + q.abs() + w.abs()) { return Err(format!("{}: every load stands on a support, so nothing bends. Check the places.", one.name)) }
        let stress = ((moment * x.c / x.i).powi(2) + 3. * (t * x.c / 2. / x.i).powi(2)).sqrt();
        let twist = t * l / (g * 2. * x.i);
        found.push(Found { moment, stress, bend: most(&at, |x| s.sinks(x).abs()).0 / ei, twist, shear: most(&at, |x| s.shear(x).abs()).0, slides: up - down, f: t });
    }
    // The first of the largest, so equal cases do not change their places.
    let worst = |v: &dyn Fn(&Found) -> f64| found.iter().enumerate().fold(0, |a, (n, f)| if v(f) > v(&found[a]) * (1. + 1e-12) { n } else { a });
    let (by_stress, by_bend, by_twist) = (worst(&|f| f.stress), worst(&|f| f.bend), worst(&|f| f.twist));
    let (stress, bend, twist) = (found[by_stress].stress, found[by_bend].bend, found[by_twist].twist);
    let gives = Bent::held(ends, l, &[(1., x1)], 0.).sinks(x1) / ei;

    material_marks(i, &m);
    let marks = [("L", l, L, "length"), ("I", x.i, Kind::INERTIA, "second moment"), ("G", g, Kind::PRESSURE, "shear modulus"), ("ν", m.nu, Kind::NUMBER, "Poisson's ratio"), ("σ_w", stress, Kind::PRESSURE, "largest stress of the worst case"), ("δ_w", bend, L, "largest deflection of the worst case"), ("θ_w", twist.to_degrees(), Kind::NUMBER, "angle of twist of the worst case, degrees"), ("y_1", gives, Kind::NUMBER, "deflection at load 1 by a force of 1 N there, m/N")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    for (one, f) in EACH.iter().zip(&found) {
        let [a, b, c, d] = one.signs;
        (i.mark(a, f.moment, Kind::MOMENT, "largest bending moment of this case"), i.mark(b, f.stress, Kind::PRESSURE, "largest stress of this case"), i.mark(c, f.bend, L, "largest deflection of this case"), i.mark(d, f.f, Kind::MOMENT, "torque of this case"));
    }

    // ---------- where it does not hold
    let high = 2. * x.c;
    if l < 5. * high {
        i.stop(&[], format!("The length is only {} times the height. Beam theory needs at least 5 times.", number(l / high)));
    }
    if let Some(why) = folds(i, &m, true).or_else(|| tips(i, &x, l, &m)) {
        i.stop(&[], why);
    }
    if stress > m.yields {
        i.notes.borrow_mut().elastic.push("stress");
        i.stop(&["bend", "stress", "stiff", "twist"], format!("{} is above yield: {} against {}. The real deflection is larger than calculated, and some of it is permanent.", EACH[by_stress].name, write(stress, Kind::PRESSURE), write(m.yields, Kind::PRESSURE)));
    }
    if bend > l / 10. {
        i.stop(if stress > m.yields { &["bend", "stress"] } else { &["yield", "bend", "stress", "stiff"] }, "The deflection is more than a tenth of the length. This calculation is valid only for small deflections.".into());
    }

    // ---------- what is left out, as room on the limits
    let v = |id: &str| i.num(id).unwrap_or(0.);
    let web = match i.pick("section") { 0 => x.a * 5. / 6., 1 => x.a * 0.9, 2 => x.a / 2., 3 => 2. * v("t") * v("h"), 5 => x.a / 3., _ => v("w") * v("h") };
    let both = |part: f64, why: String| {
        i.doubt("stress", part, why.clone());
        i.doubt("yield", loses(part), why);
    };
    if ends != Ends::Arm {
        // The bounds of `beam` for supports that cannot slide, the larger ones.
        let far = (bend / l).powi(2);
        i.doubt("bend", 28. * far, format!("The large deflection is neglected. It adds up to {} %.", number(2800. * far)));
        both(22. * far, format!("The large deflection is neglected. The stress is up to {} % higher.", number(2200. * far)));
    }
    if i.pick("weight") == 0 {
        if m.density.is_nan() {
            i.notes.borrow_mut().unknown.push((&["yield", "bend", "stress"], "The self-weight cannot be allowed for: the material has no density. Type the density, or set Self-weight to \"Do not allow for it\".".into()));
        } else {
            let own = m.density * x.a * 9.806_65;
            let s = Bent::held(ends, l, &[], own);
            let at = s.places(l);
            let (sinks, adds) = (most(&at, |x| s.sinks(x).abs()).0 / ei, most(&at, |x| s.moment(x).abs()).0 * x.c / x.i);
            if bend > 0. {
                i.doubt("bend", sinks / bend, format!("The self-weight of {} is neglected. On a horizontal beam it adds up to {} % to the deflection.", write(own * l, Kind::FORCE), number(sinks / bend * 100.)));
            }
            both(adds / stress, format!("The self-weight of {} is neglected. On a horizontal beam it adds up to {} % to the stress.", write(own * l, Kind::FORCE), number(adds / stress * 100.)));
        }
    }
    if bend > 0. {
        let part = found.iter().map(|f| f.slides).fold(0., f64::max) / (g * web) / bend;
        i.doubt("bend", part, format!("Shear is neglected. It adds up to {} %.", number(part * 100.)));
        // By one force at load 1, moment and place go together: the moment under it, and at the ends that hold it.
        let s = Bent::held(ends, l, &[(1., x1)], 0.);
        let at = s.places(l);
        let slides = at.iter().map(|x| s.moment(*x)).fold(f64::MIN, f64::max) - at.iter().map(|x| s.moment(*x)).fold(f64::MAX, f64::min);
        let part = slides / (g * web) / gives;
        if part.is_finite() {
            i.doubt("stiff", loses(part), format!("Shear is neglected. It lowers the stiffness by up to {} %.", number(loses(part) * 100.)));
        }
        let tau = 1.5 * found.iter().map(|f| f.shear).fold(0., f64::max) / (web * if i.pick("section") == 0 { 1.2 } else { 1. });
        let part = (1. + 3. * (tau / stress).powi(2)).sqrt() - 1.;
        both(part, format!("Shear is neglected. It adds up to {} %.", number(part * 100.)));
        if let Some(part) = lags(i, l, [0, 2, 4, 4][i.pick("held").min(3)]) {
            let why = format!("Shear lag in the wide flange is neglected. Near the web the stress can be up to {} % higher, per EN 1993-1-5.", number(part * 100.));
            both(part, why.clone());
            i.doubt("bend", part, why.clone());
            i.doubt("stiff", loses(part), why);
        }
    }
    if i.still() {
        i.miss_as("notch", Some("Welds, holes, notches, shoulders"), "The plain section was calculated. A weld, a hole or a shoulder is weaker than that.");
    } else {
        i.miss("notch", "The plain section was calculated. Under cyclic load a weld, a hole or a shoulder can break far below yield.");
    }
    if ends != Ends::Rests {
        i.miss("held", "What holds a fixed end was taken as fully stiff, and was not checked. If it gives way, the deflection is larger than calculated.");
    }
    if matches!(i.pick("section"), 2..=5) {
        i.miss("web", "A local load or support can dent or buckle a thin wall before the beam yields.");
    }

    // ---------- the table, and the worst of it
    let mut table = Rows { title: "Load cases".into(), head: ["Load case", "Largest moment", "Largest stress", "Largest deflection"].map(String::from).into(), rows: vec![] };
    if round { table.head.push("Twist, degrees".into()) }
    table.head.push("Worst of all for".into());
    for (n, f) in found.iter().enumerate() {
        let mut row = vec![EACH[n].name.to_string(), write(f.moment, Kind::MOMENT), write(f.stress, Kind::PRESSURE), write(f.bend, L)];
        if round { row.push(number(f.twist.to_degrees())) }
        let worst: Vec<_> = [(by_stress, "stress"), (by_bend, "deflection")].into_iter().chain((twist > 0.).then_some((by_twist, "twist"))).filter(|w| w.0 == n).map(|w| w.1).collect();
        row.push(worst.join(", "));
        table.rows.push(row);
    }
    i.notes.borrow_mut().said.push(format!("Worst case for the stress: {}. Worst case for the deflection: {}. The limits are held against these.", by_stress + 1, by_bend + 1));
    i.notes.borrow_mut().rows = Some(table);

    let mut v = vec![
        margin("yield", "Safety factor, yield, worst case", m.yields / stress, want, "S / σ_w, S is the yield strength"),
        out("stress", format!("Largest stress, case {}", by_stress + 1), stress, Kind::PRESSURE, "σ_w, the largest one of the cases"),
        out("bend", format!("Largest deflection, case {}", by_bend + 1), bend, L, "δ_w, the largest one of the cases"),
    ];
    // At a support a force moves nothing, so there is no stiffness to tell.
    if gives * ei > 1e-9 * l.powi(3) {
        v.push(out("stiff", "Stiffness at load 1, the same in every case", 1. / gives, Kind::LINE_LOAD, "1 / y_1"));
    }
    if twist > 0. {
        v.push(out("twist", format!("Angle of twist, degrees, case {}", by_twist + 1), twist.to_degrees(), Kind::NUMBER, "θ_w, the largest one of the cases"));
    }
    if round {
        v.push(out("turn_stiff", "Torsional stiffness, N·m per degree", g * 2. * x.i / l * PI / 180., Kind::NUMBER, "G·2·I / L·π / 180, as J = 2·I"));
    }
    for (one, f) in EACH.iter().zip(&found) {
        v.push(out(one.moment.0, one.moment.1, f.moment, Kind::MOMENT, one.moment.2));
        v.push(out(one.stress.0, one.stress.1, f.stress, Kind::PRESSURE, one.stress.2[usize::from(round)]));
        v.push(out(one.bend.0, one.bend.1, f.bend, L, one.bend.2));
        if f.f > 0. { v.push(out(one.twist.0, one.twist.1, f.twist.to_degrees(), Kind::NUMBER, one.twist.2)) }
    }
    v.push(out("inertia", "Second moment of area, I", x.i, Kind::INERTIA, x.how[1]));
    v.push(out("modulus", "Shear modulus, G", g, Kind::PRESSURE, "E / (2·(1 + ν))"));
    Ok(v)
}

const N: Kind = Kind::FORCE;
const C2: (&str, &[usize]) = ("cases", &[1, 2, 3]);
const C3: (&str, &[usize]) = ("cases", &[2, 3]);
const C4: (&str, &[usize]) = ("cases", &[3]);

pub(super) const CASES: Sum = Sum { id: "cases", name: "Beam or shaft, load cases", about: "Deflection, stiffness and stress of a beam or a shaft under several loads, in up to four load cases.", work: cases,
    fields: &[pick("held", "Supports", Ask::Choice(HELD)), num("l", "Length", L, "mm", "400"), SEC, B, H, D, T, W, SA, SI, SW, SC,
        num("x1", "Load 1, distance from the left end", L, "mm", "200"), num("x2", "Load 2, distance from the left end. Empty when there is no load 2 (optional)", L, "mm", ""), pick("cases", "Number of load cases", Ask::Choice(&["1", "2", "3", "4"])),
        num("p1", "Case 1: load 1. Down is positive, up is negative", N, "N", "20"), num("q1", "Case 1: load 2 (optional)", N, "N", ""), num("w1", "Case 1: load spread over the whole length, all of it, 0 for none", N, "N", "0"), num("m1", "Case 1: torque over the whole length, 0 for none. Round sections only", Kind::MOMENT, "N·m", "0"),
        num_when("p2", "Case 2: load 1", N, "N", "20", C2), num_when("q2", "Case 2: load 2 (optional)", N, "N", "", C2), num_when("w2", "Case 2: load spread over the whole length, 0 for none", N, "N", "0", C2), num_when("m2", "Case 2: torque, 0 for none", Kind::MOMENT, "N·m", "0", C2),
        num_when("p3", "Case 3: load 1", N, "N", "20", C3), num_when("q3", "Case 3: load 2 (optional)", N, "N", "", C3), num_when("w3", "Case 3: load spread over the whole length, 0 for none", N, "N", "0", C3), num_when("m3", "Case 3: torque, 0 for none", Kind::MOMENT, "N·m", "0", C3),
        num_when("p4", "Case 4: load 1", N, "N", "20", C4), num_when("q4", "Case 4: load 2 (optional)", N, "N", "", C4), num_when("w4", "Case 4: load spread over the whole length, 0 for none", N, "N", "0", C4), num_when("m4", "Case 4: torque, 0 for none", Kind::MOMENT, "N·m", "0", C4),
        pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, pick("weight", "Self-weight", Ask::Choice(&["Allow for it in the check", "Do not allow for it: already in the loads, or the beam is vertical"])), YIELD, CHANGE],
    leaves_out: &["Loads in more than one plane, and supports between the ends. The calculation Shaft on two bearings has both.", "More than one section along the length.", "Supports that sink or turn.", "Self-weight, shear and shear lag, as numbers. The check allows for them.", "Load cases that act at the same time. Each one is taken alone. Enter their sum as a case of its own.", "Force along the beam, and buckling by it.", "Fatigue."] };
