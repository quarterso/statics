//! Row 145: heating and cooling of a lump over time: thermal mass and time constant, the temperature at a time, the time to a limit
//! and the steady end temperature, with the Biot number condition (0.1) that says whether one temperature for the body is right.

use super::*;

/// The Biot number up to which a body is taken as one temperature: 0.1, the usual rule of any heat transfer text (Incropera).
pub const BIOT: f64 = 0.1;

/// m·c·dT/dt = h·A·(T_air − T) + P gives T = T_end + (T_0 − T_end)·e^(−t/τ), with τ = m·c / (h·A) and T_end = T_air + P / (h·A).
/// The usual lumped-capacitance sum of any heat transfer book (Incropera, Fundamentals of Heat and Mass Transfer, ch. 5; the book
/// was not opened, see sources). Every box is typed: a blank is never 0, and the power may be 0 only when 0 is typed.
pub(super) fn cool(i: &In) -> Result<Vec<Out>, String> {
    let (m, c, h, a) = (i.size("m")?, i.size("c")?, i.size("h")?, i.size("a")?);
    let (t0, tair) = (celsius(i, "t0")?, celsius(i, "tair")?);
    let (tl, t) = (celsius(i, "tlim")?, i.size("t")?);
    if t0 < -273.15 || tair < -273.15 || tl < -273.15 { return Err("A temperature below -273.15 °C does not exist.".into()) }
    let p = i.num("p")?;
    if p < 0. { return Err("Heat put in cannot be less than 0. Type 0 for a body that only cools or warms by the air round it.".into()) }
    let (k, v) = (i.may("cond")?, i.may("vol")?);
    let (cap, ha) = (m * c, h * a);
    let tau = cap / ha;
    let end = tair + p / ha;
    let x = (-t / tau).exp();
    let temp = end + (t0 - end) * x;
    let nr = Kind::NUMBER;
    [("m", m, Kind::MASS, "mass of the body"), ("c", c, nr, "specific heat of the material, J/kg·K"), ("h", h, Kind::TRANSFER, "heat transfer coefficient, surface to the fluid"), ("A", a, Kind::AREA, "surface that exchanges heat"), ("T_0", t0, nr, "starting temperature, °C"), ("T_air", tair, nr, "temperature of the air or fluid round it, °C"), ("P", p, Kind::POWER, "heat put into the body"), ("t", t, Kind::TIME, "time"), ("T_lim", tl, nr, "temperature that is held against, °C"), ("τ", tau, Kind::TIME, "time constant"), ("T_end", end, nr, "steady end temperature, °C"), ("x", x, nr, "e^(−t / τ): the part of the first difference to the end temperature that is left")]
        .into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut outs = vec![
        out("cap", "Thermal mass, J/K", cap, nr, "C = m·c"),
        out("tau", "Time constant", tau, Kind::TIME, "τ = m·c / (h·A)"),
        out("end", "Steady end temperature, °C", end, nr, "T_end = T_air + P / (h·A)"),
        out("temp", "Temperature at the time, °C", temp, nr, "T = T_end + (T_0 − T_end)·x"),
    ];
    // The time to the limit: it is reached on the way from T_0 to T_end, or never.
    let (span, need) = (t0 - end, tl - end);
    let r = need / span;
    if span == 0. {
        i.stop(&["up", "down"], "The body starts at its steady temperature and does not change, so it never gets to the limit.".into());
    } else if !(r > 0. && r <= 1.) {
        i.stop(&["up", "down"], format!("The limit of {} °C is not on the way from the start, {} °C, to the steady end temperature, {} °C. The body never gets there.", number(tl), number(t0), number(end)));
    } else {
        let lambda = (1. / r).ln();
        i.mark("λ", lambda, nr, "ln((T_0 − T_end) / (T_lim − T_end))");
        let up = t0 < end;
        outs.push(out(if up { "up" } else { "down" }, if up { "Time until it warms up to the limit" } else { "Time until it cools down to the limit" }, tau * lambda, Kind::TIME, "t = τ·λ"));
    }
    // One temperature for the whole body holds when the Biot number is at most 0.1.
    match (k, v) {
        (Some(k), Some(v)) => {
            let bi = h * v / (a * k);
            i.mark("k", k, Kind::CONDUCTIVITY, "thermal conductivity of the body");
            i.mark("V", v, Kind::VOLUME, "volume of the body");
            outs.push(out("bi", "Biot number, h·(V / A) / k", bi, nr, "Bi = h·V / (A·k)"));
            if bi > BIOT * (1. + 1e-12) {
                i.stop(&[], format!("The Biot number is {}, over {}. The inside of the body is not at one temperature, and the sum of one lump does not hold: its surface follows the air faster than its core.", number(bi), number(BIOT)));
            } else {
                i.notes.borrow_mut().said.push(format!("The Biot number is {}, at most {}: the body is taken as one temperature.", number(bi), number(BIOT)));
            }
        }
        _ => i.miss("inside", "The Biot number was not worked out: the conductivity or the volume is blank. Without it nobody knows whether the body has one temperature. Enter both, or close the point with a document."),
    }
    i.notes.borrow_mut().said.push("One lump with one heat transfer coefficient, one specific heat and one temperature round it, all as entered and all constant. The heat put in is steady from the start.".into());
    i.miss("film", "The heat transfer coefficient moves with the temperature difference, the air speed and radiation. It was used as entered, and it is right only at the conditions of its source.");
    i.miss("other", "Heat that leaves another way (supports, radiation to a hot or cold wall), a power that changes, and a body that melts or boils are not in the sum.");
    Ok(outs)
}

pub(super) const COOL: Sum = Sum { id: "cool", name: "Heating and cooling of a lump", about: "Temperature at a time, time to a limit and steady end temperature of a body that is one temperature, from its mass, its specific heat and its surface.", work: cool,
    fields: &[num("m", "Mass of the body", Kind::MASS, "kg", "0.5"), num("c", "Specific heat of the material, J/kg·K (steel about 490, aluminium 900)", Kind::NUMBER, "", "490"), num("h", "Heat transfer coefficient, surface to the air or fluid", Kind::TRANSFER, "W/m²·K", "25"), num("a", "Surface that exchanges heat", Kind::AREA, "m²", "0.05"),
        num("t0", "Starting temperature of the body", Kind::HEAT, "°C", "80"), num("tair", "Temperature of the air or fluid round it", Kind::HEAT, "°C", "20"), num("p", "Heat put into the body, 0 if none", Kind::POWER, "W", "0"),
        num("t", "Time", Kind::TIME, "s", "600"), num("tlim", "Temperature that is held against, or reached", Kind::HEAT, "°C", "40"),
        num("cond", "Thermal conductivity of the body, for the Biot number (optional)", Kind::CONDUCTIVITY, "W/m·K", "45"), num("vol", "Volume of the body, for the Biot number (optional)", Kind::VOLUME, "m³", "6.4e-5")],
    leaves_out: &["Temperature differences inside the body. They are named by the Biot number, and without its two boxes the sum does not know them.", "A heat transfer coefficient that changes with temperature, speed or radiation. It is used as entered.", "Heat that leaves another way, a power that changes in time, and change of phase."] };
