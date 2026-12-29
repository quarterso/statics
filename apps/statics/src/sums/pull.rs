//! Coil springs that are pulled, with their hooks, and coil springs that are twisted.

use super::*;

/// The share of the tensile strength that shear in the body, shear in the hook and bending in the hook may take.
const WIRES: [(f64, f64, f64); 2] = [(0.45, 0.40, 0.75), (0.35, 0.30, 0.55)];
const WIRE_WORDS: &[&str] = &["Not stated", "Carbon or low-alloy steel, cold-drawn or tempered", "Austenitic stainless steel or nonferrous"];
/// Yield in bending as a share of the tensile strength.
const BENT: [f64; 3] = [0.78, 0.87, 0.61];
const BENT_WORDS: &[&str] = &["Not stated", "Music wire or cold-drawn carbon steel", "Oil-tempered carbon or low-alloy steel", "Austenitic stainless steel or nonferrous"];

const CYCLES: &str = "Under cyclic load a spring can break far below the stress that it can carry once.";
const TIGHT: &str = "Under 4 the wire is hard to wind and can crack at its surface. Use an index of 4 to 12 (Shigley, ch. 10).";

fn fits(su: f64, g: f64) -> Result<(), String> {
    if su * 10. > g { Err(format!("A tensile strength of {} does not fit a modulus of {}. Check both units.", write(su, Kind::PRESSURE), write(g, Kind::PRESSURE))) } else { Ok(()) }
}

fn index(i: &In, c: f64) {
    if c < 4. - 1e-9 {
        i.stop(&[], format!("The spring index is {}. {TIGHT}", number(c)));
    } else if c > 12. + 1e-9 {
        i.notes.borrow_mut().said.push(format!("The spring index is {}. Above 12 springs tend to tangle (Shigley, ch. 10).", number(c)));
    }
}

/// Shigley, chapter 10, extension springs: the class notes of the Hashemite University and the slides of Philadelphia University.
/// The body is held with the factor of Wahl, as in `spring`, which is a little higher than that of Bergsträsser there.
pub(super) fn pull(i: &In) -> Result<Vec<Out>, String> {
    let (d, dm, nb, g, e, want) = (i.size("d")?, i.size("dm")?, i.size("n")?, i.size("g")?, i.size("e")?, i.size("want")?);
    if dm <= d { return Err("The mean coil diameter must be larger than the wire diameter.".into()) }
    if e <= g { return Err("The elastic modulus must be higher than the shear modulus. Check both.".into()) }
    let (first, f) = (i.num("fi")?, i.size("f")?);
    if first < 0. { return Err("The initial tension cannot be less than 0.".into()) }
    let (r1, r2) = (i.may("r1")?.unwrap_or(dm / 2.), i.may("r2")?);
    if r1 <= d / 2. || r2.is_some_and(|r| r <= d / 2.) { return Err("The radius of a hook is measured to the middle of the wire, so it must be larger than half the wire.".into()) }
    let c = dm / d;
    let na = nb + g / e;
    let k = g * d.powi(4) / (8. * dm.powi(3) * na);
    let x = (f - first).max(0.) / k;
    // The wound-in tension stays in the wire when the load is smaller.
    let holds = f.max(first);
    let wahl = (4. * c - 1.) / (4. * c - 4.) + 0.615 / c;
    let plain = |f: f64| 8. * f * dm / (PI * d.powi(3));
    let tau = plain(holds) * wahl;
    let (c1, start) = (2. * r1 / d, plain(first));
    let ka = (4. * c1 * c1 - c1 - 1.) / (4. * c1 * (c1 - 1.));
    let sig = holds * (ka * 16. * dm / (PI * d.powi(3)) + 4. / (PI * d * d));
    let free = (2. * c - 1. + nb) * d;

    let nr = Kind::NUMBER;
    let marks = [("G", g, Kind::PRESSURE, "shear modulus of the wire"), ("E", e, Kind::PRESSURE, "elastic modulus of the wire"), ("d", d, L, "wire diameter"), ("D", dm, L, "mean coil diameter"), ("N_b", nb, nr, "coils of the body"), ("N_a", na, nr, "active coils"), ("F_i", first, Kind::FORCE, "initial tension"), ("F", f, Kind::FORCE, "largest load"), ("F_w", holds, Kind::FORCE, "force in the wire, the larger one of load and initial tension"), ("k", k, Kind::LINE_LOAD, "spring rate"), ("x", x, L, "deflection"), ("C", c, nr, "spring index"), ("K_W", wahl, nr, "Wahl factor"), ("r_1", r1, L, "bend radius of the hook"), ("C_1", c1, nr, "index of the hook"), ("K_A", ka, nr, "bending factor of the hook"), ("τ", tau, Kind::PRESSURE, "shear stress in the body"), ("σ_A", sig, Kind::PRESSURE, "stress in the bend of the hook"), ("L_0", free, L, "free length")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    index(i, c);
    let mut said = vec![];
    if (i.given)("r1").trim().is_empty() {
        said.push("No bend radius of the hook was entered. A full loop as wide as the body was taken, with a radius of half the mean diameter. A smaller one has a higher stress.".to_string());
    }
    if f <= first {
        said.push(format!("The load is not above the initial tension of {}, so the spring does not open.", write(first, Kind::FORCE)));
    }
    // What winding gives without trouble, in MPa: 231 / e^(0.105·C) ± 6.9·(4 − (C − 3) / 6.5).
    let (middle, off) = (231. / (0.105 * c).exp(), 6.9 * (4. - (c - 3.) / 6.5).max(0.));
    let high = start / 1e6 > middle + off;
    if high {
        said.push(format!("The initial tension gives {} in the wire, more than the {} MPa that are advised for this index. So the body was held to the lower share of the hook (Shigley, table 10-7).", write(start, Kind::PRESSURE), number(middle + off)));
    } else if first > 0. && start / 1e6 < middle - off {
        said.push(format!("The initial tension gives {} in the wire, less than the {} MPa from which on it can be wound evenly.", write(start, Kind::PRESSURE), number(middle - off)));
    }
    i.miss("cycles", CYCLES);
    i.doubt("move", 1. / (2. * c * c), format!("The direct shear in the wire is neglected. It adds about {} % to the deflection.", number(50. / (c * c))));

    let mut outs = vec![];
    match (i.may("su")?, i.pick("wire")) {
        (Some(su), wire @ 1..=2) => {
            fits(su, g)?;
            let (body, side, bend) = WIRES[wire - 1];
            let body = if high { side } else { body };
            [("S_ut", su, Kind::PRESSURE, "tensile strength of the wire"), ("p", body, nr, "allowed share of it, shear in the body"), ("p_A", bend, nr, "allowed share of it, bending in the hook"), ("p_B", side, nr, "allowed share of it, shear in the hook")].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
            let (na, nh) = (body * su / tau, bend * su / sig);
            let mut weak = (na.min(nh), if nh < na { "the bend of the hook" } else { "the body" });
            outs.push(margin("strength", "Safety factor, shear in the body", na, want, "n = p·S_ut / τ"));
            outs.push(margin("hook", "Safety factor, bending in the hook", nh, want, "n_A = p_A·S_ut / σ_A"));
            if let Some(r2) = r2 {
                let c2 = 2. * r2 / d;
                let kb = (4. * c2 - 1.) / (4. * c2 - 4.);
                let tb = plain(holds) * kb;
                [("r_2", r2, L, "side bend radius, where the hook leaves the body"), ("C_2", c2, nr, "index of the side bend"), ("K_B", kb, nr, "shear factor of the side bend"), ("τ_B", tb, Kind::PRESSURE, "shear stress in the side bend")].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
                let ns = side * su / tb;
                if ns < weak.0 { weak = (ns, "the side bend, where the hook leaves the body") }
                outs.push(margin("side", "Safety factor, shear where the hook leaves the body", ns, want, "n_B = p_B·S_ut / τ_B"));
                outs.push(out("side_stress", "Shear stress where the hook leaves the body", tb, Kind::PRESSURE, "τ_B = 8·F_w·D / (π·d³)·K_B"));
                outs.push(out("side_factor", "Shear factor of the side bend", kb, nr, "K_B = (4·C_2 − 1) / (4·C_2 − 4), as C_2 = 2·r_2 / d"));
            } else {
                i.notes.borrow_mut().unknown.push((&["weak"], "The radius of the bend where the hook leaves the body was not entered, so the shear there is not known. The spring can break there first.".into()));
            }
            i.mark("n_w", weak.0, nr, "smallest of the safety factors");
            outs.insert(0, margin("weak", "Safety factor, weakest place", weak.0, want, "n_w, the smallest one of body and hook"));
            said.push(format!("The weakest place is {}, with a safety factor of {}.", weak.1, number(weak.0)));
            i.miss("weak", format!("The weakest place is {}, with a safety factor of {}. No limit was set for the weakest place.", weak.1, number(weak.0)));
            i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "weak").for_each(|m| m.worked = true);
        }
        _ => {
            said.push("The tensile strength of the wire, or its kind, was not entered. No stress was held against anything.".into());
            i.miss("weak", "The hook of an extension spring breaks before its body more often than not. Without the strength and the kind of the wire it was not checked.");
        }
    }
    i.notes.borrow_mut().said.extend(said);
    outs.extend([
        out("stiff", "Spring rate", k, Kind::LINE_LOAD, "k = G·d⁴ / (8·D³·N_a)"),
        out("move", "Deflection", x, L, if f > first { "x = (F − F_i) / k" } else { "0, the load does not open the spring" }),
        out("long", "Length under load, over the hooks inside", free + x, L, "L_0 + x"),
        out("free", "Free length, over the hooks inside", free, L, "L_0 = (2·C − 1 + N_b)·d"),
        out("stress", "Shear stress in the body", tau, Kind::PRESSURE, "τ = 8·F_w·D / (π·d³)·K_W, with the Wahl factor"),
        out("hook_stress", "Stress in the bend of the hook, bending and pull", sig, Kind::PRESSURE, "σ_A = F_w·(K_A·16·D / (π·d³) + 4 / (π·d²))"),
        out("start", "Shear stress by the initial tension, without a factor", start, Kind::PRESSURE, "8·F_i·D / (π·d³)"),
        out("active", "Active coils, with the hooks", na, nr, "N_a = N_b + G / E"),
        out("ratio", "Spring index", c, nr, "C = D / d"),
        out("wahl", "Wahl factor", wahl, nr, "K_W = (4·C − 1) / (4·C − 4) + 0.615 / C"),
        out("hook_factor", "Bending factor of the hook", ka, nr, "K_A = (4·C_1² − C_1 − 1) / (4·C_1·(C_1 − 1)), as C_1 = 2·r_1 / d"),
    ]);
    Ok(outs)
}

/// Shigley, chapter 10, helical torsion springs, from the same slides. The wire is bent, and most at the inside of the coil.
pub(super) fn wind(i: &In) -> Result<Vec<Out>, String> {
    let (d, dm, nb, e, want) = (i.size("d")?, i.size("dm")?, i.size("n")?, i.size("e")?, i.size("want")?);
    if dm <= d { return Err("The mean coil diameter must be larger than the wire diameter.".into()) }
    let m = i.size("m")?;
    let legs = |id: &str| i.nothing_or_more(id)?.ok_or_else(|| format!("{}: enter it, or 0.", i.raw(id).map_or("Leg", |f| f.name)));
    let (l1, l2) = (legs("l1")?, legs("l2")?);
    let c = dm / d;
    let na = nb + (l1 + l2) / (3. * PI * dm);
    let k = d.powi(4) * e / (10.8 * dm * na);
    let ki = (4. * c * c - c - 1.) / (4. * c * (c - 1.));
    let sig = ki * 32. * m / (PI * d.powi(3));
    let turns = m / k;
    let coils = 10.8 * m * dm * nb / (d.powi(4) * e);
    let tight = nb * dm / (nb + coils);

    let nr = Kind::NUMBER;
    let marks = [("E", e, Kind::PRESSURE, "elastic modulus of the wire"), ("d", d, L, "wire diameter"), ("D", dm, L, "mean coil diameter"), ("N_b", nb, nr, "coils of the body"), ("l_1", l1, L, "first leg"), ("l_2", l2, L, "second leg"), ("N_a", na, nr, "active coils"), ("M", m, Kind::MOMENT, "largest moment"), ("C", c, nr, "spring index"), ("K_i", ki, nr, "bending factor inside of the coil"), ("σ", sig, Kind::PRESSURE, "bending stress in the wire"), ("k_t", k, Kind::MOMENT, "moment for one turn"), ("θ_c", coils, nr, "turns of the body"), ("D_t", tight, L, "mean coil diameter under load")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    index(i, c);
    match i.pick("way") {
        0 => i.stop(&["strength", "clear"], "Select whether the load winds the coils tighter or opens them.".into()),
        1 => (),
        _ => i.stop(&["strength", "clear"], "The load opens the coils. Stress left from winding then adds to the stress by the load, and how much is not known. Turn the spring round so that the load winds it tighter (Shigley, ch. 10).".into()),
    }
    i.miss("cycles", CYCLES);
    i.miss("legs", "The bend where each leg leaves the body has its own stress. It was not checked.");

    let mut outs = vec![];
    match (i.may("su")?, i.pick("wire")) {
        (Some(su), wire @ 1..=3) => {
            fits(su, e)?;
            let sy = BENT[wire - 1] * su;
            [("S_ut", su, Kind::PRESSURE, "tensile strength of the wire"), ("p", BENT[wire - 1], nr, "yield in bending as a share of it"), ("S_y", sy, Kind::PRESSURE, "yield strength in bending")].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
            outs.push(margin("strength", "Safety factor, bending in the wire", sy / sig, want, "n = S_y / σ"));
            outs.push(out("yields", "Yield strength of the wire in bending", sy, Kind::PRESSURE, "S_y = p·S_ut"));
        }
        _ => i.notes.borrow_mut().said.push("The tensile strength of the wire, or its kind, was not entered. The bending stress was not held against anything.".into()),
    }
    if let Some(pin) = i.may("pin")? {
        if pin >= dm - d { return Err("The pin does not fit into the coils even without a load.".into()) }
        i.mark("D_p", pin, L, "pin diameter");
        let left = tight - d - pin;
        outs.push(Out { grade: if left <= 0. { Grade::Over } else { Grade::Plain }, ..out("clear", "Clearance between coils and pin under load", left, L, "D_t − d − D_p") });
        if left <= 0. {
            i.stop(&["strength", "turn", "rate", "stress"], "Under this load the coils close on the pin. From there on it is no free spring.".into());
        }
        i.miss("clear", format!("The clearance to the pin under load is {}. No limit was set for it.", write(left, L)));
        i.notes.borrow_mut().missed.iter_mut().filter(|m| m.id == "clear").for_each(|m| m.worked = true);
    } else {
        i.miss("clear", "The coils get narrower under load. No pin diameter was entered, so nothing here says whether they close on a pin.");
    }
    outs.extend([
        out("turn", "Angle of twist under load, degrees", turns * 360., nr, "M / k_t·360"),
        out("rate", "Spring rate, moment for one full turn", k, Kind::MOMENT, "k_t = d⁴·E / (10.8·D·N_a)"),
        out("stress", "Bending stress in the wire", sig, Kind::PRESSURE, "σ = K_i·32·M / (π·d³)"),
        out("inside", "Bending factor inside of the coil", ki, nr, "K_i = (4·C² − C − 1) / (4·C·(C − 1))"),
        out("active", "Active coils, with the legs", na, nr, "N_a = N_b + (l_1 + l_2) / (3·π·D)"),
        out("tight", "Mean coil diameter under load", tight, L, "D_t = N_b·D / (N_b + θ_c), as θ_c = 10.8·M·D·N_b / (d⁴·E)"),
        out("ratio", "Spring index", c, nr, "C = D / d"),
    ]);
    Ok(outs)
}

const P: Kind = Kind::PRESSURE;
const N: Kind = Kind::NUMBER;
const WANT: Field = num("want", "Required safety factor", N, "", "1.2");
const SU: Field = num("su", "Tensile strength of the wire at this diameter, from its data sheet (optional)", P, "MPa", "");

pub(super) const PULL: Sum = Sum { id: "pull", name: "Extension spring", about: "Rate, deflection and stress of a coil spring that is pulled, also in its hooks.", work: pull,
    fields: &[num("d", "Wire diameter", L, "mm", "1"), num("dm", "Mean coil diameter", L, "mm", "8"), num("n", "Coils of the body", N, "", "12"), num("fi", "Initial tension, 0 when the coils do not press on each other", Kind::FORCE, "N", "5"), num("f", "Largest load", Kind::FORCE, "N", "25"),
        num("r1", "Bend radius of the hook, to the middle of the wire. Empty takes half the mean diameter (optional)", L, "mm", ""), num("r2", "Radius of the side bend where the hook leaves the body, to the middle of the wire (optional)", L, "mm", ""),
        num("g", "Shear modulus of the wire, G. Steel 4140 has 80 GPa", P, "GPa", "80"), num("e", "Elastic modulus of the wire, E", P, "GPa", "200"), pick("wire", "Kind of wire", Ask::Choice(WIRE_WORDS)), SU, WANT],
    leaves_out: &["Fatigue.", "Hooks of another shape than a loop that is bent up from the last coil.", "Wire that is not round, heat, and the tolerances of the wire, the coils and the initial tension. Enter the worst ones."] };

pub(super) const WIND: Sum = Sum { id: "wind", name: "Torsion spring", about: "Rate, angle and bending stress of a coil spring that is twisted, and its clearance to a pin.", work: wind,
    fields: &[num("d", "Wire diameter", L, "mm", "1"), num("dm", "Mean coil diameter", L, "mm", "8"), num("n", "Coils of the body, with the part of a turn between the legs", N, "", "5"), num("l1", "First leg, from the body to its load, 0 for none", L, "mm", "20"), num("l2", "Second leg, from the body to its load, 0 for none", L, "mm", "20"),
        num("m", "Largest moment: the force times its distance from the middle of the coils", Kind::MOMENT, "N·mm", "100"), pick("way", "What the load does to the coils", Ask::Choice(&["Not stated", "Winds them tighter", "Opens them"])), num("pin", "Diameter of the pin inside (optional)", L, "mm", ""),
        num("e", "Elastic modulus of the wire, E", P, "GPa", "200"), pick("wire", "Kind of wire", Ask::Choice(BENT_WORDS)), SU, WANT],
    leaves_out: &["Fatigue.", "Rubbing between the coils and on the pin, beyond the 10.8 in the formula of the rate.", "The body gets longer while it is wound up. Leave room for it.", "Wire that is not round, heat, and the tolerances of the wire and the coils. Enter the worst ones."] };
