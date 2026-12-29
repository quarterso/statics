//! A shaft from its loads and the places of its two bearings: bending, twist, fatigue and critical speed in one.

use super::bend::{most, Bent};
use super::*;

/// The loads: force, place, direction against the first, mass there.
const ROWS: [[&str; 4]; 3] = [["f1", "x1", "", "k1"], ["f2", "x2", "a2", "k2"], ["f3", "x3", "a3", "k3"]];
const G0: f64 = 9.806_65;

/// The largest von Mises stress round the surface of a round section, from the bending stress at the top, the torsion, and the shear by the shear force at
/// half the height. At the angle θ from half the height, with c = cos θ, bending is σ·sin θ and the shear is τ + τ_v·c. It can be largest between the two.
fn across(sigma: f64, twist: f64, shear: f64) -> f64 {
    let c = if sigma * sigma > 3. * shear * shear { (3. * twist * shear / (sigma * sigma - 3. * shear * shear)).min(1.) } else { 1. };
    (sigma * sigma * (1. - c * c) + 3. * (twist + shear * c).powi(2)).sqrt()
}

/// Static bending of a bar on two supports, after the beam table that `sources.rs` names, each load by itself and added up in
/// two planes. The critical speed is after Dunkerley: 1 / n² is at most the sum of what each mass would give alone, so the
/// speed here is never above the true one of a shaft of one diameter on stiff bearings.
pub(super) fn line(i: &In) -> Result<Vec<Out>, String> {
    let (d, inner, len) = (i.size("d")?, i.num("inner")?, i.size("len")?);
    if inner < 0. || inner >= d { return Err("The bore must be smaller than the diameter.".into()) }
    let (a, b) = (i.num("ba")?, i.num("bb")?);
    if !(0. <= a && a < b && b <= len) { return Err("Both bearings must be on the shaft, and the second one must be farther from the left end than the first.".into()) }
    let m = i.same_every_way("material")?;
    let (turns, torque, want) = (i.size("turns")?, i.num("torque")?.abs(), i.size("want")?);
    let on_it = |id: &str| -> Result<f64, String> {
        let v = i.num(id)?;
        if (0. ..=len).contains(&v) { Ok(v) } else { Err(format!("{} must be between 0 and the length of the shaft.", i.raw(id).map_or("It", |f| f.name))) }
    };
    let over = (on_it("t2")? - on_it("t1")?).abs();
    if torque > 0. && over == 0. { return Err("The torque goes in and comes out at the same place. Enter two different places, or a torque of 0.".into()) }

    // ---------- the loads, in two planes
    let given = |id: &str| !(i.given)(id).trim().is_empty();
    let (mut planes, mut masses, mut heavy) = ([vec![], vec![]], vec![], None);
    for (n, [f, x, angle, kg]) in ROWS.into_iter().enumerate() {
        if n > 0 && ![f, x, angle, kg].iter().any(|id| given(id)) { continue }
        let missing = [f, x, angle].into_iter().find(|id| !id.is_empty() && !given(id));
        if let Some(id) = missing { return Err(format!("Load {} is not complete. Enter: {}.", n + 1, i.raw(id).map_or(id, |f| f.name))) }
        let (f, x, turn) = (i.num(f)?, on_it(x)?, if angle.is_empty() { 0. } else { i.num(angle)?.to_radians() });
        planes[0].push((f * turn.cos(), x));
        planes[1].push((f * turn.sin(), x));
        if let Some(kg) = i.nothing_or_more(kg)? {
            masses.push((kg, x));
            if kg * G0 > f.abs() * 1.0001 && heavy.is_none() { heavy = Some((n + 1, kg * G0)) }
        } else {
            i.notes.borrow_mut().unknown.push((&["whirl", "loaded"], format!("The mass at load {} was not entered. A mass lowers the critical speed. Enter it, or 0 when it is a force without a mass.", n + 1)));
        }
    }
    if planes.iter().flatten().all(|l| l.0.abs() < 1e-12) { return Err("Enter a load that is not 0. For a shaft without bending use the calculation \"Shaft\".".into()) }
    let planes_sum: f64 = planes.iter().flatten().map(|l| l.0.abs()).sum();
    let [(p, rp), (q, rq)] = planes.map(|loads| Bent::on_two(a, b, &loads));
    let (l, places) = (b - a, p.places(len));
    let both = |f: &dyn Fn(&Bent) -> f64| f(&p).hypot(f(&q));
    let (from_loads, at) = most(&places, |x| both(&|s| s.moment(x)));
    if from_loads <= 1e-9 * l * planes_sum { return Err("Every load stands on a bearing, so nothing bends the shaft. Check the places.".into()) }

    // ---------- the section, and its own weight
    let j = PI * (d.powi(4) - inner.powi(4)) / 32.;
    let (g, area, ei) = (m.e / (2. * (1. + m.nu)), PI * (d * d - inner * inner) / 4., m.e * j / 2.);
    let ends = [a, len - b];
    let far = ends[0].max(ends[1]);
    let own = if i.pick("weight") == 0 {
        if m.density.is_nan() { return Err("The weight of the shaft needs the density of the material. Enter it, or say under \"Weight of the shaft\" that it is already in the loads.".into()) }
        m.density * area * G0
    } else {
        0.
    };
    // In the direction that is worst, wherever the loads point.
    let by_own = own * (l * l / 8.).max(far * far / 2.);
    let bend = from_loads + by_own;
    let (tau, sig) = (torque * d / 2. / j, bend * d / j);
    let all = (sig * sig + 3. * tau * tau).sqrt();

    // ---------- deflection and slope
    let sinks = most(&places, |x| both(&|s| s.sinks(x)));
    let slope = both(&|s| s.slope(a)).max(both(&|s| s.slope(b)));
    let (delta, theta) = (sinks.0 / ei, slope / ei);

    // ---------- critical speed
    let critical = PI / 2. / l.powi(2) * (ei / (m.density * area)).sqrt();
    let carries = if inner > 0. { 0.5 } else { 0.9 };
    let ga = g * area * carries;
    // How far a place moves by a force of 1 N there: by bending, and by shear.
    let gives = |x: f64| if (a..=b).contains(&x) { ((x - a) * (b - x)).powi(2) / (3. * ei * l) } else { let s = (a - x).max(x - b); s * s * (l + s) / (3. * ei) };
    let slides = |x: f64| if (a..=b).contains(&x) { (x - a) * (b - x) / (l * ga) } else { let s = (a - x).max(x - b); s * (1. + s / l) / ga };
    let line = m.density * area;
    let outside: f64 = ends.iter().map(|c| line * (l * c.powi(3) / 3. + c.powi(4) / 4.) / (3. * ei)).sum();
    let outside_slides: f64 = ends.iter().map(|c| line * (c * c / 2. + c.powi(3) / (3. * l)) / ga).sum();
    let y = outside + masses.iter().map(|(kg, x)| kg * gives(*x)).sum::<f64>();
    let ys = outside_slides + masses.iter().map(|(kg, x)| kg * slides(*x)).sum::<f64>();
    let speed = |y: f64| 1. / (1. / critical.powi(2) + 4. * PI * PI * y).sqrt();
    let first = speed(y);

    material_marks(i, &m);
    let marks = [("d", d, L, "diameter"), ("d_i", inner, L, "bore diameter"), ("T", torque, Kind::MOMENT, "torque"), ("L", l, L, "bearing span"), ("n", turns, Kind::RATE, "speed"), ("A", area, Kind::AREA, "cross-sectional area"), ("J", j, Kind::INERTIA, "polar second moment of area"), ("G", g, Kind::PRESSURE, "shear modulus"), ("ν", m.nu, Kind::NUMBER, "Poisson's ratio"), ("ρ", m.density, Kind::DENSITY, "density"), ("L_T", over, L, "length under torque"), ("M_F", from_loads, Kind::MOMENT, "largest bending moment by the loads"), ("M_w", by_own, Kind::MOMENT, "bending moment by the weight of the shaft, at most"), ("M", bend, Kind::MOMENT, "bending moment"), ("R_A", rp[0].hypot(rq[0]), Kind::FORCE, "load on the first bearing"), ("R_B", rp[1].hypot(rq[1]), Kind::FORCE, "load on the second bearing"), ("τ", tau, Kind::PRESSURE, "torsional shear stress"), ("σ", sig, Kind::PRESSURE, "bending stress"), ("σ_v", all, Kind::PRESSURE, "von Mises stress"), ("δ_m", delta, L, "largest deflection"), ("θ_b", theta, Kind::NUMBER, "larger slope of the two bearings, rad"), ("n_c", critical, Kind::RATE, "critical speed of the shaft between the bearings alone"), ("Y", y, Kind::NUMBER, "each mass times its deflection by 1 N at it, and the shaft outside the bearings, added up, in kg·m/N"), ("n_m", first, Kind::RATE, "critical speed with everything on the shaft")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));

    // ---------- where it does not hold, and what it leaves out
    let (thin, thinnest) = (2. * d / (d - inner), 0.07 * m.e / m.yields);
    if inner > 0. && thin > thinnest {
        i.stop(&[], format!("The wall is thin: the diameter-to-thickness ratio is {}. Above {} the wall can buckle locally before it yields.", number(thin), number(thinnest)));
    }
    // Close to a bearing a short arm bends the shaft little, and the shear force is all there. It is largest at half the height of the section, where
    // bending gives nothing and torsion adds to it. The torque counts between the places where it goes in and comes out.
    let round = 4. / 3. * (d * d + d * inner + inner * inner) / (d * d + inner * inner) / area;
    let own_shear = own * (l / 2. + far.max(far * far / (2. * l)));
    let (from, to) = (i.num("t1")?.min(i.num("t2")?), i.num("t1")?.max(i.num("t2")?));
    let torqued = |x: f64| if (from..=to).contains(&x) { 1. } else { 0. };
    let bends = |x: f64| (both(&|s| s.moment(x)) + by_own) * d / j;
    // On both sides of a load, as the moment is largest there and the shear force jumps.
    let shears = |x: f64| (both(&|s| s.shear(x)).max(both(&|s| s.shear(x - 1e-9))) + own_shear) * round;
    let sheared = most(&places, |x| across(bends(x), tau * torqued(x), shears(x))).0;
    // Less than 0.1 % more is inside the half percent that is too close to call anyway.
    if sheared > 1.001 * all {
        let why = format!("The shear force is not in this value. With it, added to bending and torsion across the section, the von Mises stress is up to {}.", write(sheared, Kind::PRESSURE));
        i.doubt("yield", loses(sheared / all - 1.), why.clone());
        i.doubt("all", sheared / all - 1., why);
    }
    past_yield(i, &["twist", "all", "shear", "bending", "slope", "bend"], all, &m);
    if l < 5. * d {
        i.stop(&["whirl", "critical", "loaded", "bend", "slope"], format!("The bearing span is only {} times the diameter. Deflection, slope and critical speed need at least 5 times.", number(l / d)));
    }
    if delta > l / 10. {
        i.stop(&["bend", "slope", "yield", "fatigue"], "The deflection is more than a tenth of the bearing span. This calculation is valid only for small deflections.".into());
    }
    if let Some((n, weighs)) = heavy.filter(|_| i.pick("weight") != 2) {
        i.notes.borrow_mut().unknown.push((&["yield", "fatigue", "bend", "slope"], format!("The mass at load {n} weighs {}, and the load entered there is less. Enter the load with the weight in it, or say under \"Weight of the shaft\" that it stands upright.", write(weighs, Kind::FORCE))));
    }
    if own > 0. {
        let sum: f64 = ends.iter().sum();
        // The span by itself, and each end outside: it turns the bearing beside it, and hangs down as an arm.
        let turns_it = own * (l.powi(3) / 24. + (ends[0].powi(2) + ends[1].powi(2)) / 2. * l / 3.);
        let hangs = own * (5. * l.powi(4) / 384. + far.powi(4) / 8. + (ends[0].powi(2) + ends[1].powi(2)) / 2. * l * l / 9. / 3f64.sqrt()) + turns_it * far;
        let more = hangs / sinks.0;
        i.doubt("bend", more, format!("The weight of the shaft, {}, is not in this value. It adds up to {} %.", write(own * (l + sum), Kind::FORCE), number(more * 100.)));
        i.doubt("slope", turns_it / slope, format!("The weight of the shaft is not in this value. It adds up to {} %.", number(turns_it / slope * 100.)));
    }
    // Shear moves a place by M / (G·A_s) against the line through the bearings, and tilts it by V / (G·A_s).
    let slid = |s: &Bent, x: f64| (s.moment(x) - s.moment(a) - (s.moment(b) - s.moment(a)) * (x - a) / l) / ga;
    let by_shear = most(&places, |x| slid(&p, x).hypot(slid(&q, x))).0 / delta;
    i.doubt("bend", by_shear, format!("Shear is neglected. It adds up to {} %.", number(by_shear * 100.)));
    let tilt = most(&places, |x| both(&|s| s.shear(x))).0 * 2. / ga / theta;
    i.doubt("slope", tilt, format!("Shear is neglected. It adds up to {} %.", number(tilt * 100.)));
    let short = 0.5 * (PI / l).powi(2) * (d * d + inner * inner) / 16. * (1. + 2. * (1. + m.nu) / carries) + 1. - speed(y + ys) / first;
    ["whirl", "loaded"].into_iter().for_each(|o| i.doubt(o, short.min(1.), format!("Shear and rotary inertia lower the critical speed by up to {} %.", number(short.min(1.) * 100.))));

    let tired = fatigue(i, &m, (d, inner), (sig, tau), (bend, torque, turns), want)?;
    // The shaft turns under the shear force as well, so that stress goes both ways too. Fatigue by bending and torsion alone does not see it.
    if let ([n, se, goes, _], Some(kf), Some(kfs)) = (&tired[..], i.may("kf")?, i.may("kfs")?) {
        let turning = match i.pick("change") { 2 => tau / 2., 3 => tau, _ => 0. };
        let alt = most(&places, |x| across(kf * bends(x), kfs * turning * torqued(x), kfs * shears(x))).0;
        if alt > 1.001 * goes.value {
            let why = format!("The shear force is not in this value. The shaft turns under it, and with it, taken with the notch factor for torsion, the alternating stress is up to {}.", write(alt, Kind::PRESSURE));
            i.doubt("fatigue", loses(n.value * (alt - goes.value) / se.value), why.clone());
            i.doubt("goes", alt / goes.value - 1., why);
        }
    }
    i.miss("steps", "The shaft was calculated with one diameter. A shoulder, a groove or a thinner end bends more, and its notch is weaker. Enter the smallest diameter.");
    i.miss("soft", "Both bearings were taken as stiff and free to tilt, and no force along the shaft was included. A soft bearing or housing lowers the critical speed.");
    i.notes.borrow_mut().said.push(format!("The largest bending moment is {} from the left end. The full torque was taken to act there too.", write(at, L)));

    let mut v = vec![
        margin("yield", "Safety factor, yield", m.yields / all, want, "S / σ_v, S is the yield strength"),
        margin("whirl", "Critical speed ratio with everything on the shaft (critical / running)", first / turns, want, "n_m / n"),
        out("bend", "Largest deflection", delta, L, "δ_m, each load by itself and added up, along the whole shaft"),
        out("slope", "Slope at the bearing, rad", theta, Kind::NUMBER, "θ_b, each load by itself and added up, at the bearing that tilts more"),
        out("moment", "Largest bending moment", bend, Kind::MOMENT, "M = M_F + M_w"),
        out("all", "Von Mises stress", all, Kind::PRESSURE, "σ_v = √(σ² + 3·τ²), after von Mises"),
        out("bending", "Bending stress", sig, Kind::PRESSURE, "σ = M·d / J, as I = J / 2"),
        out("shear", "Torsional shear stress", tau, Kind::PRESSURE, "τ = T·d / (2·J)"),
        out("first_bearing", "Load on the first bearing, without the weight of the shaft", rp[0].hypot(rq[0]), Kind::FORCE, "R_A, from the balance of moments about the second bearing"),
        out("second_bearing", "Load on the second bearing, without the weight of the shaft", rp[1].hypot(rq[1]), Kind::FORCE, "R_B, from the balance of moments about the first bearing"),
        out("loaded", "Critical speed with everything on the shaft", first, Kind::RATE, "n_m = 1 / √(1 / n_c² + 4·π²·Y), after Dunkerley"),
        out("critical", "Critical speed, bare shaft between the bearings", critical, Kind::RATE, "n_c = π / (2·L²)·√(E·J / (2·ρ·A)), as I = J / 2"),
        out("power", "Power transmitted", torque * turns * 2. * PI, Kind::POWER, "P = T·2·π·n"),
        out("polar", "Polar second moment of area, J", j, Kind::INERTIA, "J = π·(d⁴ − d_i⁴) / 32"),
        out("modulus", "Shear modulus, G", g, Kind::PRESSURE, "G = E / (2·(1 + ν))"),
        out("area", "Cross-sectional area", area, Kind::AREA, "A = π·(d² − d_i²) / 4"),
    ];
    if torque > 0. {
        v.insert(4, out("twist", "Angle of twist, degrees", (torque * over / (g * j)).to_degrees(), Kind::NUMBER, "θ = T·L_T / (G·J)·180 / π"));
    }
    for (n, o) in tired.into_iter().enumerate() {
        v.insert(if n == 0 { 1 } else { v.len() }, o);
    }
    Ok(v)
}

const N: Kind = Kind::FORCE;

pub(super) const LINE: Sum = Sum { id: "line", name: "Shaft on two bearings", about: "Bending, twist, fatigue and critical speed of a shaft, from its loads and the places of its bearings.", work: line,
    fields: &[num("d", "Diameter, the smallest one", L, "mm", "30"), num("inner", "Bore, 0 for a solid shaft", L, "mm", "0"), num("len", "Length of the shaft", L, "mm", "500"), num("ba", "First bearing, distance from the left end", L, "mm", "0"), num("bb", "Second bearing, distance from the left end", L, "mm", "400"),
        num("f1", "Load 1, across the shaft, with the weight of what sits there", N, "N", "1000"), num("x1", "Load 1, distance from the left end", L, "mm", "200"), num("k1", "Load 1, mass that sits there, for the critical speed. 0 for a force without a mass (optional)", Kind::MASS, "kg", ""),
        num("f2", "Load 2, across the shaft (optional)", N, "N", ""), num("x2", "Load 2, distance from the left end (optional)", L, "mm", ""), num("a2", "Load 2, direction against load 1, in degrees. 0 is the same way (optional)", Kind::NUMBER, "°", ""), num("k2", "Load 2, mass that sits there, 0 for none (optional)", Kind::MASS, "kg", ""),
        num("f3", "Load 3, across the shaft (optional)", N, "N", ""), num("x3", "Load 3, distance from the left end (optional)", L, "mm", ""), num("a3", "Load 3, direction against load 1, in degrees (optional)", Kind::NUMBER, "°", ""), num("k3", "Load 3, mass that sits there, 0 for none (optional)", Kind::MASS, "kg", ""),
        pick("weight", "Weight of the shaft", Ask::Choice(&["Allow for it in the check", "Already in the loads", "The shaft stands upright"])),
        num("torque", "Torque, 0 for none", Kind::MOMENT, "N·m", "50"), num("t1", "Torque goes in, distance from the left end", L, "mm", "0"), num("t2", "Torque comes out, distance from the left end", L, "mm", "200"), num("turns", "Speed", Kind::RATE, "rpm", "1500 rpm"),
        pick("material", "Material", Ask::Material), OWN_E, OWN_S, OWN_RHO, OWN_NU, OWN_SAME, YIELD, pick("change", "Torque type", Ask::Choice(CHANGES)), num("su", "Fatigue: tensile strength of the steel (optional)", Kind::PRESSURE, "MPa", ""), num("kf", "Fatigue: notch factor Kf, bending. 1 only without a shoulder, keyway, groove or press fit (optional)", Kind::NUMBER, "", ""), num("kfs", "Fatigue: notch factor Kfs, torsion. 1 only without them (optional)", Kind::NUMBER, "", ""), pick("surface", "Fatigue: surface finish", Ask::Choice(SURFACES))],
    leaves_out: &["More than one diameter, more than two bearings, and more than three loads.", "Force along the shaft.", "Fatigue is calculated only if its inputs are entered. It is then for infinite life at room temperature without corrosion, and for loads with a fixed direction. The notch is taken to be where the bending moment is largest.", "Soft bearings and a soft housing. They lower the critical speed.", "The turning of a wide disc (gyroscopic effect), an unbalanced mass, and critical speeds after the first."] };
