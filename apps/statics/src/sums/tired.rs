//! Fatigue of any part of steel: the endurance limit with its Marin factors, and the Goodman line.

use super::*;

const LOADED: &[&str] = &["Bending", "Axial (pulled or pushed)", "Torsion"];
const SHAPES: &[&str] = &["Round, and it rotates", "Round, and it does not rotate", "Rectangular, and it does not rotate"];
const NOTCHED: &[&str] = &["Fatigue notch factor Kf", "Theoretical notch factor Kt"];
/// How many of 100 parts hold, and by how many times the scatter of 8 % the limit is lowered for that.
const HOLD: [(&str, f64); 6] = [("50 %", 0.), ("90 %", 1.288), ("95 %", 1.645), ("99 %", 2.326), ("99.9 %", 3.091), ("99.99 %", 3.719)];
const HOLD_WORDS: &[&str] = &["Not stated", HOLD[0].0, HOLD[1].0, HOLD[2].0, HOLD[3].0, HOLD[4].0, HOLD[5].0];
const ALL: &[&str] = &["fatigue", "limit"];

/// Shigley, Mechanical Engineering Design, chapter 6: the class notes of the Hashemite University after the 10th edition, and
/// the solutions of the 11th. Where the two have another formula, the one that promises less is taken. No factor is over 1:
/// what a small part or a warm one may hold more is not counted. The notch factor goes on the mean stress too.
pub(super) fn tired(i: &In) -> Result<Vec<Out>, String> {
    let (load, shape) = (i.pick("load"), i.pick("shape"));
    let (top, low, su, want) = (i.num("top")?, i.num("low")?, i.size("su")?, i.size("want")?);
    if low > top { return Err("The lowest stress is above the highest one. Enter tension as positive and compression as negative.".into()) }
    if top == 0. && low == 0. { return Err("Both stresses are 0, so there is nothing to check.".into()) }
    let m = i.same_every_way("material")?;
    if su < m.yields { return Err("The tensile strength cannot be lower than the yield strength.".into()) }
    let heat = celsius(i, "heat_c")?;
    let none = |id: &str| (i.given)(id).trim().is_empty();
    let at_least_1 = |v: f64| if v < 1. { Err("A notch factor must be 1 or more. 1 means no notch at all.".to_string()) } else { Ok(v) };
    let (kf, how_kf) = if i.pick("notch") == 0 {
        (at_least_1(i.num("kf")?)?, "K_f, as entered")
    } else {
        let kt = at_least_1(i.num("kt")?)?;
        i.mark("K_t", kt, Kind::NUMBER, "theoretical notch factor");
        if none("q") {
            i.notes.borrow_mut().said.push("No notch sensitivity was entered, so all of the theoretical notch factor was taken. The real part may hold more.".into());
            (kt, "K_f = K_t, no notch sensitivity was entered, so 1 was taken")
        } else {
            let q = i.num("q")?;
            if !(0. ..=1.).contains(&q) { return Err("The notch sensitivity q must be between 0 and 1.".into()) }
            i.mark("q", q, Kind::NUMBER, "notch sensitivity");
            (1. + q * (kt - 1.), "K_f = 1 + q·(K_t − 1), Hashemite University notes, page 8")
        }
    };

    // ---------- the factors
    let half = (su / 2.).min(700e6);
    let mpa = su / 1e6;
    let rough = i.pick("surface");
    let (ka, (fa, fb)) = ROUGH.iter().map(|t| t[(rough.max(1) - 1).min(3)]).map(|(a, b)| (a * mpa.powf(b), (a, b))).fold((f64::MAX, (0., 0.)), |x, y| if y.0 < x.0 { y } else { x });
    let how_ka = if ka >= 1. { "1, the formula gives more, and that is not counted" } else { "k_a = a·s^b, Shigley table 6-2, the lower one of the 11th and the older editions" };
    let ka = ka.min(1.);
    // The size: nothing for a pull. A part that does not rotate has less of it at the full stress, so a smaller size stands for it.
    let mm = |id: &str| i.size(id).map(|v| v * 1e3);
    let (de, how_de) = match shape {
        2 => { let (b, h) = (mm("b")?, mm("h")?); i.mark("b", b, Kind::NUMBER, "width in mm"); i.mark("h", h, Kind::NUMBER, "height in mm"); (0.808 * (b * h).sqrt(), "d_e = 0.808·√(h·b), Shigley 11th edition, equation 6-24") }
        s => { let d = mm("d")?; i.mark("d", d, Kind::NUMBER, "diameter in mm"); if s == 1 && load == 0 { (0.37 * d, "d_e = 0.37·d, Shigley, equation 6-23") } else { (d, "d_e = d, the full diameter") } }
    };
    let small = 1.24 * de.powf(-0.107);
    let (kb, how_kb) = match (load, de) {
        (1, _) => (1., "1, axial load, Shigley, equation 6-20"),
        (_, d) if d <= 51. && small >= 1. => (1., "1, the formula gives more for so small a part, and that is not counted"),
        (_, d) if d <= 51. => (small, "k_b = 1.24 / d_e^0.107, Shigley, equation 6-19, from 2.79 to 51 mm"),
        (_, d) => (1.51 * d.powf(-0.157), "k_b = 1.51 / d_e^0.157, Shigley, equation 6-19, over 51 to 254 mm"),
    };
    let (kc, how_kc) = [(1., "1, bending, Shigley, equation 6-25"), (0.85, "0.85, axial load, Shigley, equation 6-25"), (0.59, "0.59, torsion, Shigley, equation 6-25")][load.min(2)];
    let f = heat * 1.8 + 32.;
    let older = 0.9877 + 0.6507 * heat / 1e3 - 0.3414 * heat.powi(2) / 1e5 + 0.5621 * heat.powi(3) / 1e8 - 0.6246 * heat.powi(4) / 1e11;
    let newer = 0.98 + 3.5 * f / 1e4 - 6.3 * f * f / 1e7;
    let (kd, how_kd) = if heat < 40. || older.min(newer) >= 1. {
        (1., "1, no loss at this temperature")
    } else if older < newer {
        (older, "k_d = 0.9877 + 0.6507·t / 1000 − 0.3414·t² / 100000 + 0.5621·t³ / 10^8 − 0.6246·t⁴ / 10^11, Hashemite University notes, page 7")
    } else {
        (newer, "k_d = 0.98 + 3.5·t_F / 10000 − 6.3·t_F² / 10^7, Shigley 11th edition, equation 6-26")
    };
    let sure = i.pick("sure");
    let z = HOLD[sure.clamp(1, 6) - 1].1;
    let ke = 1. - 0.08 * z;
    let limit = half * ka * kb * kc * kd * ke;

    // ---------- the stresses
    let (sa, mean) = (kf * (top - low) / 2., kf * (top + low) / 2.);
    let sm = if load == 2 { mean.abs() } else { mean.max(0.) };
    let bears = kd * su * if load == 2 { 0.67 } else { 1. };
    let peak = top.abs().max(low.abs());
    let gives = m.yields * if load == 2 { 0.577 } else { 1. };

    let nr = Kind::NUMBER;
    material_marks(i, &m);
    let marks = [("σ_x", top, Kind::PRESSURE, "highest nominal stress"), ("σ_n", low, Kind::PRESSURE, "lowest nominal stress"), ("σ_p", peak, Kind::PRESSURE, "the larger one of the two, without its sign"), ("S_u", su, Kind::PRESSURE, "tensile strength"), ("s", mpa, nr, "tensile strength in MPa"), ("S_0", half, Kind::PRESSURE, "endurance limit of a polished test bar"), ("a", fa, nr, "surface constant a, for MPa"), ("k_a", ka, nr, "surface factor"), ("d_e", de, nr, "equivalent diameter in mm"), ("k_b", kb, nr, "size factor"), ("k_c", kc, nr, "load factor"), ("t", heat, nr, "temperature in °C"), ("t_F", f, nr, "temperature in °F"), ("k_d", kd, nr, "temperature factor"), ("z", z, nr, "standard deviations for the reliability"), ("k_e", ke, nr, "reliability factor"), ("S_e", limit, Kind::PRESSURE, "endurance limit of this part"), ("K_f", kf, nr, "fatigue notch factor"), ("σ_a", sa, Kind::PRESSURE, "alternating stress"), ("σ_m", sm, Kind::PRESSURE, "mean stress"), ("S_m", bears, Kind::PRESSURE, "strength against the mean stress")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    // The letter b is the width of a flat bar, and the exponent has its own.
    i.mark("b_s", fb, nr, "surface exponent");
    let how_ka = if ka < 1. { "k_a = a·s^b_s, Shigley table 6-2, the lower one of the 11th and the older editions" } else { how_ka };

    // ---------- where the method does not hold
    let no = |why: String| i.stop(ALL, why);
    if !(190e9..=215e9).contains(&m.e) {
        no("The endurance limit was not calculated. The rule of half the tensile strength is for steel only. Aluminum has no endurance limit, and for other metals use a test value.".into());
    }
    if rough == 0 { no("Select the surface finish. Without it there is no endurance limit.".into()) }
    if sure == 0 { no("Select the reliability. Without it there is no endurance limit.".into()) }
    if load != 1 && !(2.79..=254.).contains(&de) {
        no(format!("The equivalent diameter is {} mm. The size factor is known only from 2.79 to 254 mm, and it is not extended.", number(de)));
    }
    if load == 2 && shape == 2 { no("The size factor of a rectangular bar is known only for bending. Torsion of one is not calculated.".into()) }
    if heat < 20. {
        no(format!("At {} °C steel gets more brittle. The temperature factor begins at 20 °C, and it is not extended.", number(heat)));
    } else if f > 1000. {
        no(format!("At {} °C the temperature factor has no value. It ends at 1000 °F, which is 537.8 °C. Creep can break the part first.", number(heat)));
    }
    if heat > 40. || heat < 20. {
        i.notes.borrow_mut().unknown.push((&["yield"], format!("The yield strength was entered for room temperature, and the part is at {} °C. Enter the yield strength at that temperature and 20 °C in a calculation of its own.", number(heat))));
    }
    if mean < 0. && load != 2 {
        i.notes.borrow_mut().said.push("The mean stress is compression. It helps, and that is not counted: the mean stress was taken as 0.".into());
    }
    i.miss("place", "Corrosion, fretting under a press fit, plating, and a weld each lower the endurance limit, and none of them is in the factors.");
    i.miss("other", "One kind of stress was calculated. When bending, axial load and torsion act together, each alone promises too much.");

    let mut v = vec![];
    if sa > 0. {
        i.doubt("fatigue", ALLOWED, ALLOWED_WHY.into());
        v.push(margin("fatigue", "Safety factor, fatigue", 1. / (sa / limit + sm / bears), want, "n = 1 / (σ_a / S_e + σ_m / S_m), after Goodman, for endless life"));
    } else {
        i.stop(&["fatigue"], "The highest and the lowest stress are the same, so nothing is cyclic. Fatigue was not checked.".into());
    }
    v.extend([
        margin("yield", "Safety factor, yield on the first cycle", gives / (kf * peak), want, if load == 2 { "n_y = 0.577·S / (K_f·σ_p), S is the yield strength" } else { "n_y = S / (K_f·σ_p), S is the yield strength" }),
        out("limit", "Endurance limit of this part", limit, Kind::PRESSURE, "S_e = S_0·k_a·k_b·k_c·k_d·k_e"),
        out("half", "Endurance limit of a polished test bar", half, Kind::PRESSURE, if su > 1400e6 { "S_0, 700 MPa at most, Shigley, equation 6-10" } else { "S_0 = 0.5·S_u, Shigley, equation 6-10" }),
        out("ka", "Surface factor k_a", ka, nr, how_ka),
        out("kb", "Size factor k_b", kb, nr, how_kb),
        out("de", "Equivalent diameter in mm", de, nr, how_de),
        out("kc", "Load factor k_c", kc, nr, how_kc),
        out("kd", "Temperature factor k_d", kd, nr, how_kd),
        out("ke", "Reliability factor k_e", ke, nr, "k_e = 1 − 0.08·z, scatter of 8 %, Hashemite University notes, page 7"),
        out("notch", "Fatigue notch factor K_f", kf, nr, how_kf),
        out("goes", "Alternating stress, with notch factor", sa, Kind::PRESSURE, "σ_a = K_f·(σ_x − σ_n) / 2"),
        out("stays", "Mean stress, with notch factor", sm, Kind::PRESSURE, if load == 2 || mean >= 0. { if mean < 0. { "σ_m, without its sign" } else { "σ_m = K_f·(σ_x + σ_n) / 2" } } else { "0, a mean compression is not counted" }),
        out("bears", "Strength against the mean stress", bears, Kind::PRESSURE, if load == 2 { "S_m = 0.67·k_d·S_u, torsion, Hashemite University notes, page 18" } else { "S_m = k_d·S_u" }),
    ]);
    Ok(v)
}

const ROUND: (&str, &[usize]) = ("shape", &[0, 1]);
const FLAT: (&str, &[usize]) = ("shape", &[2]);
const P: Kind = Kind::PRESSURE;

pub(super) const TIRED: Sum = Sum { id: "tired", name: "Fatigue of a part", about: "Endurance limit with the Marin factors, and the safety factor by the Goodman line.", work: tired,
    fields: &[pick("load", "Kind of stress", Ask::Choice(LOADED)), num("top", "Highest nominal stress, without the notch. Tension is positive", P, "MPa", "100"), num("low", "Lowest nominal stress, without the notch. Negative when it turns round", P, "MPa", "-100"),
        pick("shape", "Shape at that place", Ask::Choice(SHAPES)), num_when("d", "Diameter", L, "mm", "25", ROUND), num_when("b", "Width", L, "mm", "20", FLAT), num_when("h", "Height", L, "mm", "10", FLAT),
        pick("notch", "What is known of the notch", Ask::Choice(NOTCHED)), num_when("kf", "Fatigue notch factor Kf. 1 only without a notch", Kind::NUMBER, "", "1", ("notch", &[0])), num_when("kt", "Theoretical notch factor Kt, from a chart", Kind::NUMBER, "", "1.5", ("notch", &[1])), num_when("q", "Notch sensitivity q, 0 to 1. Empty takes 1, the safe side (optional)", Kind::NUMBER, "", "", ("notch", &[1])),
        num("su", "Tensile strength of the steel, the least one", P, "MPa", "570"), pick("surface", "Surface finish", Ask::Choice(SURFACES)), num("heat_c", "Temperature of the part", Kind::HEAT, "°C", "20"), pick("sure", "Reliability: how many of 100 parts have to hold", Ask::Choice(HOLD_WORDS)),
        pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_SAME, YIELD],
    leaves_out: &["Metals other than steel.", "A limited life. The safety factor is for endless life, so a part for a few thousand cycles may hold more.", "Two kinds of stress at once, corrosion, fretting, plating, welds, and stresses left by making the part.", "The notch factor itself. It is used as entered."] };
