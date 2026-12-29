//! Heat from a part to the air as resistances in a row: junction to case, case to sink, sink to ambient.

use super::*;

/// A resistance of a data sheet: more than 0, and typed. A blank is not a resistance of 0, and a 0 is not a value that was read.
fn resistance(i: &In, id: &str) -> Result<f64, String> {
    let name = i.raw(id).map_or("Resistance", |f| f.name);
    let v = i.num(id)?;
    if v > 0. { Ok(v) } else { Err(format!("{name}: it has to be more than 0. A blank is not 0 and 0 is not a resistance: take the value from the data sheet or from a test.")) }
}

/// Steady state, one path: T_j = T_a + P·(R_jc + R_cs + R_sa), and the same for the case and the sink with the resistances that
/// are behind them. The usual sum of every power part data sheet: the temperature rise of a part is its power times the thermal
/// resistance of the path to the air (JEDEC JESD51-1 names the thermal resistances; the book was not opened, see sources).
pub(super) fn chain(i: &In) -> Result<Vec<Out>, String> {
    let (p, want) = (i.size("p")?, i.size("want")?);
    let (ta, tmax) = (celsius(i, "ta")?, celsius(i, "tmax")?);
    if ta < -273.15 || tmax < -273.15 { return Err("A temperature below -273.15 °C does not exist.".into()) }
    let (rjc, rcs, rsa) = (resistance(i, "rjc")?, resistance(i, "rcs")?, resistance(i, "rsa")?);
    if tmax <= ta { return Err("The limit of the part is not above the air around it, so it cannot carry any power.".into()) }
    let rt = rjc + rcs + rsa;
    // The rise is worked out from the power and the resistances, and not by taking one temperature from another: the
    // difference of two temperatures that are near each other has lost its digits.
    let rise = p * rt;
    let (tj, tc, ts) = (ta + rise, ta + p * (rcs + rsa), ta + p * rsa);
    let allowed = tmax - ta;
    let n = allowed / rise;
    let nr = Kind::NUMBER;
    [("P", p, Kind::POWER, "power that the part turns into heat"), ("T_a", ta, nr, "air around the sink, °C"), ("T_max", tmax, nr, "highest temperature that the part allows, °C"), ("R_jc", rjc, nr, "junction to case, K/W"), ("R_cs", rcs, nr, "case to sink, K/W"), ("R_sa", rsa, nr, "sink to air, K/W"), ("R_t", rt, nr, "all of them, K/W"), ("T_j", tj, nr, "temperature of the junction, °C"), ("T_c", tc, nr, "temperature of the case, °C"), ("T_s", ts, nr, "temperature of the sink, °C")]
        .into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    i.notes.borrow_mut().said.push("One path of heat: junction, case, sink, air. The three resistances and the air temperature were used as entered. Each is a value of a data sheet or of a test, at the conditions of that source, and Statics cannot check it.".into());
    if i.still() {
        i.miss_as("time", Some("Heating up: a pulse or a power that changes"), "The power was said to be steady. A power that comes in pulses or changes is not covered by one resistance in a row.");
    } else {
        i.miss("time", "The power was not said to be steady. A pulse heats a part less than the steady state does, and a long one reaches it. Only the steady state is worked out.");
    }
    i.miss("sink", "The resistance of a sink to the air goes by the air flow, the temperature rise and the position. The value was used as entered, and it is right only at the conditions of its source.");
    i.miss("path", "Heat that leaves another way (the board, a neighbour, radiation) and heat from other parts on the same sink are not in the sum.");
    Ok(vec![
        margin("ratio", "Allowed temperature rise / actual rise", n, want, "n = (T_max − T_a) / (T_j − T_a)"),
        Out { grade: if tj > tmax { Grade::Over } else { Grade::Plain }, ..out("junction", "Junction temperature, °C", tj, nr, "T_j = T_a + P·R_t") },
        out("case", "Case temperature, °C", tc, nr, "T_c = T_a + P·(R_cs + R_sa)"),
        out("sink", "Sink temperature, °C", ts, nr, "T_s = T_a + P·R_sa"),
        out("rtot", "Total thermal resistance, junction to air, K/W", rt, nr, "R_t = R_jc + R_cs + R_sa"),
        out("room", "Room below the limit of the part, K", allowed - rise, nr, "r = T_max − T_j"),
        out("power", "Largest power that the part allows, W", allowed / rt, Kind::POWER, "P_max = (T_max − T_a) / R_t"),
    ])
}

pub(super) const CHAIN: Sum = Sum { id: "chain", name: "Thermal resistance chain", about: "Junction, case and sink temperature of a part from its power and three thermal resistances in a row.", work: chain,
    fields: &[num("p", "Power that the part turns into heat", Kind::POWER, "W", "5"), num("ta", "Air temperature around the sink (the ambient)", Kind::HEAT, "°C", "40"),
        num("rjc", "Thermal resistance junction to case, from the data sheet", Kind::RESISTANCE, "K/W", "1.5"), num("rcs", "Thermal resistance case to sink: the paste, pad or screw joint", Kind::RESISTANCE, "K/W", "0.5"), num("rsa", "Thermal resistance sink to air", Kind::RESISTANCE, "K/W", "6"),
        num("tmax", "Highest junction temperature that the part allows, from the data sheet", Kind::HEAT, "°C", "125"), pick("change", "Power", Ask::Choice(&["Not stated", "Steady", "Pulses or changing"])), num("want", "Room that is wanted: allowed rise / actual rise, 1 is right at the limit", Kind::NUMBER, "", "1.25")],
    leaves_out: &["Heating up. Only the steady state is worked out, so a part that gets its power for a short time is cooler than this says.", "Resistances that change with the air flow, the power and the temperature. Each one is used as entered.", "Heat that leaves by another path, and heat from other parts on the same sink or in the same air."] };
