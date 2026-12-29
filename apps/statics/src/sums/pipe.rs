//! Row 148: pressure drop in a pipe or a duct: friction by the Darcy-Weisbach equation, fittings by loss coefficients, the Reynolds
//! number and the regime, round or rectangular. A height the fluid is lifted (optional, up is positive) adds ρ·g·Δz, with g = 9.80665 m/s²,
//! to the pressure difference that is held against the limit. Without it no height is in the sum, and that is said.

use super::*;

/// Flow in m³/s, and dynamic viscosity in Pa·s: kinds that the units crate has no name for.
const FLOW: Kind = Kind([0, 3, -1, 0, 0]);
const VISCOSITY: Kind = Kind([1, -1, -1, 0, 0]);
const SHAPES_OF_DUCT: &[&str] = &["Round pipe", "Rectangular duct"];
const FLUIDS: &[&str] = &["Liquid", "Gas or air"];
/// Laminar up to this Reynolds number, turbulent from the next one. Between them nothing is calculated.
pub const LAMINAR: f64 = 2300.;
pub const TURBULENT: f64 = 4000.;
/// A choice of Statics: a gas is taken as of one density when the pressure drop is at most this part of its absolute pressure.
pub const GAS: f64 = 0.1;
/// A choice of Statics: a rectangular duct is treated by its hydraulic diameter up to this ratio of its sides, and the error is told.
pub const SLENDER: f64 = 4.;
/// The range of the Colebrook equation as the Moody chart draws it: roughness over diameter up to 0.05, Reynolds number up to 1e8.
const ROUGHEST: f64 = 0.05;
const MOST_RE: f64 = 1e8;

/// The Colebrook equation, 1/√f = −2·log10(ε / (3.7·D) + 2.51 / (Re·√f)), solved for 1/√f by repeating it until it stops changing.
/// It is not the explicit approximation of Haaland or of Swamee and Jain: those are within about 2 % of it, and are not used.
pub fn colebrook(re: f64, rr: f64) -> f64 {
    let mut s = 7.;
    for _ in 0..500 {
        let next = -2. * (rr / 3.7 + 2.51 * s / re).log10();
        if (next - s).abs() <= 1e-14 * next.abs() { return next }
        s = next;
    }
    s
}

pub(super) fn pipe(i: &In) -> Result<Vec<Out>, String> {
    let round = i.pick("shape") == 0;
    let gas = i.pick("fluid") == 1;
    let (len, q, rho, mu) = (i.size("len")?, i.size("q")?, i.size("rho")?, i.size("mu")?);
    let eps = i.num("eps")?;
    if eps < 0. { return Err("The roughness cannot be less than 0. Type 0 for a smooth wall.".into()) }
    let fit = i.nothing_or_more("fit")?;
    let dz = if (i.given)("dz").trim().is_empty() { None } else { Some(i.num("dz")?) };
    // A round pipe has its diameter, a duct its two sides. The hydraulic diameter is four times the area over the wetted perimeter.
    let (area, dh, side) = if round {
        let d = i.size("d")?;
        i.mark("d", d, Kind::LENGTH, "inside diameter");
        (PI * d * d / 4., d, 1.)
    } else {
        let (a, b) = (i.size("w")?, i.size("ht")?);
        i.mark("a", a, Kind::LENGTH, "one side of the duct");
        i.mark("b", b, Kind::LENGTH, "the other side of the duct");
        (a * b, 2. * a * b / (a + b), a.max(b) / a.min(b))
    };
    let pabs = if gas { Some(i.size("pabs")?) } else { None };
    let v = q / area;
    let re = rho * v * dh / mu;
    let rr = eps / dh;
    let nr = Kind::NUMBER;
    [("L", len, Kind::LENGTH, "length of straight pipe"), ("Q", q, nr, "flow, m³/s"), ("A", area, Kind::AREA, "area of the cross section"), ("D_h", dh, Kind::LENGTH, "hydraulic diameter, four times the area over the wetted perimeter"), ("ρ", rho, Kind::DENSITY, "density of the fluid"), ("μ", mu, nr, "dynamic viscosity of the fluid, Pa·s"), ("ε", eps, Kind::LENGTH, "roughness of the wall"), ("v", v, Kind::SPEED, "mean speed"), ("Re", re, nr, "Reynolds number")]
        .into_iter().for_each(|(s, x, k, m)| i.mark(s, x, k, m));
    let mut outs = vec![out("speed", "Mean speed", v, Kind::SPEED, "v = Q / A"), out("re", "Reynolds number", re, nr, "Re = ρ·v·D_h / μ"), out("dh", "Hydraulic diameter", dh, Kind::LENGTH, if round { "D_h = d" } else { "D_h = 2·a·b / (a + b)" })];
    if !round {
        if side > SLENDER * (1. + 1e-12) {
            i.stop(&[], format!("The duct is {} times as wide as it is high. Its hydraulic diameter stands for it only up to {} times, a choice of Statics, and the pressure drop is not worked out beyond that.", number(side), number(SLENDER)));
        }
    }
    if rr > ROUGHEST * (1. + 1e-12) { i.stop(&[], format!("The roughness is {} of the diameter. The Colebrook equation stops at {}, and the pressure drop is not worked out.", number(rr), number(ROUGHEST))) }
    if re > MOST_RE * (1. + 1e-12) { i.stop(&[], format!("The Reynolds number is {}, over {}, where the Colebrook equation was not fitted.", number(re), number(MOST_RE))) }
    let laminar = re < LAMINAR;
    if !laminar && re <= TURBULENT {
        i.stop(&[], format!("The Reynolds number is {}, between {} and {}. The flow is neither laminar nor turbulent there and nobody can say what the friction is, so no pressure drop is worked out.", number(re), number(LAMINAR), number(TURBULENT)));
        i.miss("other", "The flow is in the transition between laminar and turbulent. Change the diameter or the flow, or measure it.");
        return Ok(outs);
    }
    let f = if laminar { 64. / re } else {
        let s = colebrook(re, rr);
        i.mark("s", s, nr, "1 / √f, solved from the Colebrook equation");
        1. / (s * s)
    };
    i.mark("f", f, nr, "friction factor");
    let kk = fit.unwrap_or(0.);
    if fit.is_some() { i.mark("K", kk, nr, "sum of the loss coefficients of the fittings") }
    let (dp_f, dp_k) = (f * (len / dh) * rho * v * v / 2., kk * rho * v * v / 2.);
    let dp_h = dz.map_or(0., |h| rho * 9.806_65 * h);
    let drop = dp_f + dp_k + dp_h;
    if !round {
        const WHY: &str = "A duct that is not round is taken by its hydraulic diameter. In laminar flow the friction of a square duct is 11 % below that of a round pipe by the factor 64 / Re, and a duct of 4 to 1 is 14 % above it; in turbulent flow it is within a few percent. 15 % is taken, which is a choice of Statics.";
        // The error is one of the friction. A fluid that runs down takes its height off the drop and not off that error, which is then a larger part of
        // what is left. A doubt is a part of the size of the value, so it holds for a drop below 0 too.
        if drop.abs() > 1e-9 * dp_f {
            let part = 0.15 * (dp_f / drop.abs()).max(1.);
            i.doubt("drop", part, if dp_f > drop.abs() { format!("{WHY} It is 15 % of the friction, because the fluid runs down and its height takes off from the drop and not from the error.") } else { WHY.into() });
        } else {
            i.notes.borrow_mut().unknown.push((&["drop"], format!("{WHY} The fluid runs down and the drop is 0, so the error cannot be taken as a part of it.")));
        }
    }
    if let Some(h) = dz { i.mark("dz", h, Kind::LENGTH, "height the fluid is lifted, up is positive") }
    outs.push(out("f", if laminar { "Friction factor, laminar" } else { "Friction factor, turbulent (Colebrook)" }, f, nr, if laminar { "f = 64 / Re" } else { "f = 1 / s², s from the Colebrook equation: 1/√f = −2·log10(ε / (3.7·D_h) + 2.51 / (Re·√f))" }));
    outs.push(out("friction", "Pressure drop of the straight length", dp_f, Kind::PRESSURE, "Δp_f = f·(L / D_h)·ρ·v² / 2"));
    if fit.is_some() { outs.push(out("fittings", "Pressure drop of the fittings", dp_k, Kind::PRESSURE, "Δp_k = K·ρ·v² / 2")) }
    if dz.is_some() { outs.push(out("height", "Pressure to lift the fluid", dp_h, Kind::PRESSURE, "Δp_h = ρ·g·Δz")) }
    outs.push(out("drop", "Pressure drop, all of it", drop, Kind::PRESSURE, match (fit.is_some(), dz.is_some()) {
        (true, true) => "Δp = f·(L / D_h)·ρ·v² / 2 + K·ρ·v² / 2 + ρ·g·Δz",
        (true, false) => "Δp = f·(L / D_h)·ρ·v² / 2 + K·ρ·v² / 2",
        (false, true) => "Δp = f·(L / D_h)·ρ·v² / 2 + ρ·g·Δz",
        (false, false) => "Δp = f·(L / D_h)·ρ·v² / 2",
    }));
    if let Some(p) = pabs {
        // The speed itself changes the density as well: a fast gas in a short pipe has a small drop and is still not of one density.
        let part = (dp_f + dp_k).max(rho * v * v / 2.) / p;
        if part > GAS * (1. + 1e-12) { i.stop(&[], format!("The pressure drop, or the dynamic pressure of the flow, is {} of the absolute pressure at the inlet, over {}. A gas expands along the pipe and its speed and density change; the sum of one density does not hold. This limit is a choice of Statics.", number(part), number(GAS))) }
        else { i.notes.borrow_mut().said.push(format!("A gas, taken as of one density because the drop and the dynamic pressure are at most {} of its absolute pressure, under the limit of {}.", number(part), number(GAS))) }
    }
    i.notes.borrow_mut().said.push(format!("{} flow: Reynolds number {}. {}", if laminar { "Laminar" } else { "Turbulent" }, number(re), if laminar { "The friction factor is 64 / Re." } else { "The friction factor is solved from the Colebrook equation by repeating it until it stops changing, and not by an approximation." }));
    if fit.is_none() { i.miss("fit", "No loss coefficient for the fittings was entered, so the drop of bends, valves, entries and exits is not in the number. Enter their sum, or 0 if there are none.") }
    i.miss("rough", "The roughness was used as entered. A wall that ages, scales or grows a film is rougher than a new one, and the drop grows with it.");
    i.miss("other", if dz.is_none() { "No height was entered, so the pressure to lift the fluid is not in the number (enter the height, or 0 if there is none). A change of diameter, a pump or fan curve and a flow that changes are not in the sum either." } else { "A change of diameter, a pump or fan curve and a flow that changes are not in the sum." });
    Ok(outs)
}

pub(super) const PIPE: Sum = Sum { id: "pipe", name: "Pressure drop in a pipe or duct", about: "Friction and fittings in a round pipe or a rectangular duct, with the Reynolds number and the regime.", work: pipe,
    fields: &[pick("shape", "Shape of the cross section", Ask::Choice(SHAPES_OF_DUCT)), num_when("d", "Inside diameter", L, "mm", "50", ("shape", &[0])), num_when("w", "Width of the duct", L, "mm", "200", ("shape", &[1])), num_when("ht", "Height of the duct", L, "mm", "100", ("shape", &[1])),
        num("len", "Length of straight pipe", L, "m", "10"), num("q", "Flow", FLOW, "L/s", "2"), pick("fluid", "Fluid", Ask::Choice(FLUIDS)), num_when("pabs", "Absolute pressure at the inlet", Kind::PRESSURE, "kPa", "101.325", ("fluid", &[1])),
        num("rho", "Density of the fluid, at the inlet", Kind::DENSITY, "kg/m³", "998"), num("mu", "Dynamic viscosity of the fluid", VISCOSITY, "Pa·s", "0.001"), num("eps", "Roughness of the wall, 0 for a smooth one (drawn steel 0.045 mm)", L, "mm", "0.045"),
        num("fit", "Sum of the loss coefficients of the fittings, valves, bends and entries (optional)", Kind::NUMBER, "", ""), num("dz", "Height the fluid is lifted, up is positive (optional)", L, "m", "")],
    leaves_out: &["A pump or a fan curve, a change of diameter, and a flow that changes with time.", "Fittings are held by the loss coefficients that were typed. Where they come from is the person's.", "A gas that is compressed along the way. The density is taken as constant, and only for a small pressure change.", "A duct beyond 4 to 1, and a wall rougher than 5 % of the diameter."] };
