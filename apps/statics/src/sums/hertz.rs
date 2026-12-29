//! Contact stress between curved parts, after Hertz: a sphere or a cylinder on another one, on a flat, or in a socket.

use super::*;

const SHAPES: &[&str] = &["Sphere", "Cylinder with parallel axes (line contact)"];
const SETTINGS: &[&str] = &["On another convex part", "On a flat", "In a socket (hollow)"];
/// A choice of Statics: the contact is called small when its radius, or half its width, is at most this part of the smaller
/// radius of a convex part. Hertz needs it small, and nobody knows a sharper line.
pub const SMALL: f64 = 0.1;
/// A choice of Statics: a cylinder has to be at least this many times as long as the patch is wide, else its ends count.
pub const LONG: f64 = 10.;

/// The largest shear in the body under the middle of the patch, as a part of the largest pressure, and where it stands, as a
/// part of the radius (sphere) or of the half width (line). The stresses on the axis are those of Hertz, as Johnson, Contact
/// Mechanics, eq. (3.46) and (4.45) print them; the book was not opened, see sources. The shear is half of the largest principal
/// stress minus the smallest of the three, and it is looked for along the axis in steps of 0.0005.
pub fn under(line: bool, nu: f64) -> (f64, f64) {
    let (mut best, mut at) = (0., 0.);
    for k in 1..=6000 {
        let s = k as f64 * 0.0005;
        let (a, b, c) = if line {
            let r = (1. + s * s).sqrt();
            let across = (1. + 2. * s * s) / r - 2. * s;
            let down = 1. / r;
            (across, nu * (across + down), down)
        } else {
            let down = 1. / (1. + s * s);
            let round = (1. + nu) * (1. - s * (1. / s).atan()) - 0.5 / (1. + s * s);
            (round, round, down)
        };
        let t = (a.max(b).max(c) - a.min(b).min(c)) / 2.;
        if t > best {
            (best, at) = (t, s);
        }
    }
    (best, at)
}

pub(super) fn hertz(i: &In) -> Result<Vec<Out>, String> {
    let (shape, setting) = (i.pick("shape"), i.pick("setting"));
    let line = shape == 1;
    let (r1, f, want) = (i.size("r1")?, i.size("f")?, i.size("want")?);
    let r2 = if setting == 1 { None } else { Some(i.size("r2")?) };
    let l = if line { Some(i.size("l")?) } else { None };
    let m = i.same_every_way("material")?;
    let (e2, nu2) = match (i.may("e2")?, i.may("nu2")?) {
        (None, None) => (m.e, m.nu),
        (Some(e), Some(n)) if n < 0.5 => (e, n),
        (Some(_), Some(_)) => return Err("Poisson's ratio of the other part must be between 0 and 0.5.".into()),
        _ => return Err("The other part needs both E and Poisson's ratio, or neither. Nothing is taken for the one that is missing.".into()),
    };
    // One radius for the pair: 1/R = 1/R_1 + 1/R_2 for two convex parts, 1/R_1 - 1/R_2 in a socket, and R_1 on a flat.
    let (reff, how_r, small) = match (setting, r2) {
        (0, Some(r2)) => (1. / (1. / r1 + 1. / r2), "R = 1 / (1 / R_1 + 1 / R_2)", r1.min(r2)),
        (2, Some(r2)) if r2 <= r1 => return Err("The socket has to be larger than the part in it. With the same radius or a smaller one the two touch over a surface, and Hertz does not hold.".into()),
        (2, Some(r2)) => (1. / (1. / r1 - 1. / r2), "R = 1 / (1 / R_1 − 1 / R_2)", r1),
        _ => (r1, "R = R_1", r1),
    };
    let es = 1. / ((1. - m.nu * m.nu) / m.e + (1. - nu2 * nu2) / e2);
    let (half, how_half, how_p) = match l {
        None => ((3. * f * reff / (4. * es)).cbrt(), "a = (3·F·R / (4·E_s))^(1 / 3)", "p_0 = 3·F / (2·π·a²)"),
        Some(l) => ((4. * f * reff / (PI * l * es)).sqrt(), "b = √(4·F·R / (π·L·E_s))", "p_0 = 2·F / (π·b·L)"),
    };
    let p0 = match l { None => 3. * f / (2. * PI * half * half), Some(l) => 2. * f / (PI * half * l) };
    let (c, k) = under(line, m.nu);
    let (tau, z) = (c * p0, k * half);
    let part = half / small;
    let nr = Kind::NUMBER;
    let patch = if line { "b" } else { "a" };
    let mut marks = vec![("F", f, Kind::FORCE, "force pressing the two together"), ("R_1", r1, L, "radius of the part"), ("E_1", m.e, Kind::PRESSURE, "elastic modulus of the part"), ("ν_1", m.nu, nr, "Poisson's ratio of the part"), ("E_2", e2, Kind::PRESSURE, "elastic modulus of the other part"), ("ν_2", nu2, nr, "Poisson's ratio of the other part"), ("E_s", es, Kind::PRESSURE, "effective modulus of the pair"), ("R", reff, L, "effective radius of the pair"), (patch, half, L, if line { "half width of the contact" } else { "radius of the contact circle" }), ("p_0", p0, Kind::PRESSURE, "largest pressure, in the middle"), ("c_τ", c, nr, "largest shear under the surface as a part of p_0, looked for along the axis"), ("k_z", k, nr, "its depth as a part of the radius or the half width"), ("τ_max", tau, Kind::PRESSURE, "largest shear under the surface"), ("S", m.yields, Kind::PRESSURE, "yield strength"), ("R_c", small, L, "smallest radius of a convex part")];
    if let Some(r2) = r2 { marks.push(("R_2", r2, L, if setting == 2 { "radius of the socket" } else { "radius of the other part" })) }
    if let Some(l) = l { marks.push(("L", l, L, "length of the contact")) }
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.notes.borrow_mut().said.push(format!("{} {}, smooth surfaces pressed together without sliding. The largest shear is looked for under the middle of the patch, along its axis.", if line { "A cylinder" } else { "A sphere" }, ["on a convex part", "on a flat", "in a socket"][setting.min(2)]));
    if e2 != m.e || nu2 != m.nu {
        i.notes.borrow_mut().said.push("The shear under the surface is worked out in the part of the sheet's material, with its Poisson's ratio. The other part has a shear of its own that was not worked out.".into());
        i.notes.borrow_mut().unknown.push((&["yield"], "The other part is of another material, and its yield strength was not entered. Only the part of the sheet's material is held against yield.".into()));
    }
    // The elastic solution has no meaning past these, and then none of the numbers is valid.
    if tau >= 0.5 * m.yields {
        i.stop(&[], format!("The largest shear under the surface, {}, is at or over half of the yield strength, {}. The material gives way there, and the elastic solution of Hertz does not hold.", write(tau, Kind::PRESSURE), write(m.yields, Kind::PRESSURE)));
    }
    if part > SMALL {
        i.stop(&[], format!("The contact is not small: its {} is {} % of the smallest radius of a convex part, {}. Hertz needs it to be at most {} %.", if line { "half width" } else { "radius" }, number(part * 100.), write(small, L), number(SMALL * 100.)));
    }
    if let Some(l) = l.filter(|l| *l < LONG * 2. * half) {
        i.stop(&[], format!("The cylinder is {} long and the contact {} wide: it has to be at least {} times as long as it is wide, or its ends count.", write(l, L), write(2. * half, L), number(LONG)));
    }
    // The error of a theory for a small patch grows with the patch: the ratio itself is taken as the size of it.
    let why = format!("Hertz's theory takes the patch as small. At {} % of the radius the error is taken as that much, which is a choice of Statics.", number(part * 100.));
    i.doubt("pressure", part, why.clone());
    i.doubt("shear", part, why.clone());
    i.doubt("yield", loses(part), why);
    if i.still() {
        i.miss_as("cycles", Some("Repeated load, rolling"), "The load was said to be steady. A rolling or repeated load can pit the surface far below the pressure that holds once.");
    } else {
        i.miss("cycles", "Under repeated or rolling load the surface pits and flakes at pressures far below those that a steady load carries.");
    }
    i.miss("depth", format!("The largest shear is {} under the surface. A hard layer that is thinner than this does not take it, and the softer core below does.", write(z, L)));
    i.miss("slide", "Friction and sliding are not in the sum. They carry the largest shear up to the surface.");
    Ok(vec![
        margin("yield", "Safety factor against first yield under the surface", 0.5 * m.yields / tau, want, "n = S / (2·τ_max), S is the yield strength"),
        out("pressure", "Largest contact pressure, p0", p0, Kind::PRESSURE, how_p),
        out("shear", "Largest shear under the surface", tau, Kind::PRESSURE, "τ_max = c_τ·p_0"),
        out("depth", "Depth of the largest shear below the surface", z, L, if line { "z = k_z·b" } else { "z = k_z·a" }),
        out("radius", if line { "Half width of the contact, b" } else { "Radius of the contact circle, a" }, half, L, how_half),
        out("small", "Size of the contact / smallest radius of a convex part", part, nr, if line { "s = b / R_c" } else { "s = a / R_c" }),
        out("reff", "Effective radius of the pair, R", reff, L, how_r),
        out("modulus", "Effective modulus of the pair, E_s", es, Kind::PRESSURE, "E_s = 1 / ((1 − ν_1²) / E_1 + (1 − ν_2²) / E_2)"),
    ])
}

pub(super) const HERTZ: Sum = Sum { id: "hertz", name: "Contact stress between curved parts", about: "Largest pressure and shear under the surface where a sphere or a cylinder touches another part, a flat or a socket (Hertz).", work: hertz,
    fields: &[pick("shape", "Shape of the part", Ask::Choice(SHAPES)), pick("setting", "It lies", Ask::Choice(SETTINGS)), num("r1", "Radius of the sphere or the cylinder", L, "mm", "10"),
        num_when("r2", "Radius of the other part: its outside if it is convex, its hollow if it is a socket", L, "mm", "30", ("setting", &[0, 2])), num_when("l", "Length of the contact along the cylinder", L, "mm", "20", ("shape", &[1])),
        num("f", "Force pressing them together, all of it", Kind::FORCE, "N", "100"),
        pick("material", "Material of the part", Ask::Material), OWN_E, OWN_S, OWN_NU, OWN_SAME,
        num("e2", "Elastic modulus of the other part, if it is another material (optional)", Kind::PRESSURE, "GPa", ""), num("nu2", "Poisson's ratio of the other part (needed with its modulus)", Kind::NUMBER, "", ""),
        YIELD, CHANGE],
    leaves_out: &["Friction and sliding between the two. They move the largest shear to the surface.", "Edges, crowning, tilt and rough surfaces. The force is taken as evenly spread along a cylinder, and the surfaces as smooth.", "The yield strength of the other part, when it is of another material.", "A layer of hard metal on a softer one. The shear is worked out for one material."] };
