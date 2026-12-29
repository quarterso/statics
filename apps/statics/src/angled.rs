//! Row 74: a pair of straight bevel gears on shafts at 90 degrees, and a worm with its gear: sizes, forces on the shafts,
//! efficiency, the hold of a stopped worm, and stress by the factors you type. Shigley ch. 13 and 15, from memory.
//!
//! Bevel: tan g1 = z1 / z2; the forces act at the middle of the face, r = d / 2 - F sin g / 2; radial Wt tan a cos g, axial
//! Wt tan a sin g. Bending (at the large end, W = 2 T / d): W K / (F m J). Contact: Ze sqrt(W K / (F d1 I)).
//! Worm: tan l = m z1 / d1; with the tooth load W: worm tangential W (cos a sin l + f cos l), gear tangential
//! W (cos a cos l - f sin l), both radial W sin a; efficiency (cos a - f tan l) / (cos a + f / tan l).

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{angle, margin, need_factor, no_pass, need_ratio_in, need_yes, ratio_pos, whole};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::shop::fail;
use crate::verdict::Check;

pub const BEVEL: &str = "statics bevel gears 1";
pub const WORM: &str = "statics worm gear 1";
pub const END: &str = "end of the gears";

pub fn bevel(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, BEVEL, END, "bevel gear")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let m = need_pos(&mut b, "module", Kind::LENGTH)?;
    let g = b.need("pinion teeth", "Enter a whole number.")?;
    let z1 = whole("pinion teeth", &g, 5, 500)? as f64;
    let g = b.need("gear teeth", "Enter a whole number.")?;
    let z2 = whole("gear teeth", &g, 5, 1000)? as f64;
    if z2 < z1 {
        return Err(format!("line {}: the gear has fewer teeth than the pinion.", g.0));
    }
    let g = b.need("pressure angle", "As in 20 deg.")?;
    let al = angle("pressure angle", &g, 45.)?;
    let face = need_pos(&mut b, "face width", Kind::LENGTH)?;
    let torque = need_pos(&mut b, "pinion torque", Kind::MOMENT)?;
    let fs = need_factor(&mut b, "safety factor")?;
    let load = b.once("load factor")?.map(|g| crate::roundout::factor("load factor", &g)).transpose()?;
    let mut opt = |k: &str| -> Result<Option<f64>, String> { b.once(k)?.map(|g| ratio_pos(k, &g)).transpose() };
    let (j1, j2, i) = (opt("pinion geometry factor")?, opt("gear geometry factor")?, opt("contact geometry factor")?);
    let (n1, n2) = (opt("pinion poisson ratio")?, opt("gear poisson ratio")?);
    let mut opt = |k: &str| opt_pos(&mut b, k, Kind::PRESSURE);
    let (e1, e2) = (opt("pinion modulus")?, opt("gear modulus")?);
    let (s1, s2) = (opt("pinion allowable bending stress")?, opt("gear allowable bending stress")?);
    let sc = opt("allowable contact stress")?;
    b.finish("title, module, pinion teeth, gear teeth, pressure angle, face width, pinion torque, safety factor, load factor, pinion geometry factor, gear geometry factor, contact geometry factor, pinion modulus, gear modulus, pinion poisson ratio, gear poisson ratio, pinion allowable bending stress, gear allowable bending stress, allowable contact stress")?;
    if [n1, n2].iter().flatten().any(|v| *v >= 0.5) {
        return Err("Poisson's ratio is under 0.5.".into());
    }
    let (d1, d2) = (m * z1, m * z2);
    let (g1, g2) = (z1.atan2(z2), z2.atan2(z1));
    let cone = d1 / (2. * g1.sin());
    if face >= cone / 2. {
        return Err(format!("the face width is half of the cone distance of {} mm or more: such a tooth cannot be cut to its inner end.", number(cone * 1e3)));
    }
    let r1 = d1 / 2. - face * g1.sin() / 2.;
    let wt = torque / r1;
    let (radial, axial) = (wt * al.tan() * g1.cos(), wt * al.tan() * g1.sin());
    let mut j = Job::new(format!("Straight bevel gears {title}"));
    for (n, v, u) in [
        ("pinion pitch diameter", d1 * 1e3, "mm"),
        ("gear pitch diameter", d2 * 1e3, "mm"),
        ("pinion pitch angle", g1.to_degrees(), "deg"),
        ("gear pitch angle", g2.to_degrees(), "deg"),
        ("cone distance", cone * 1e3, "mm"),
        ("face width / cone distance", face / cone, ""),
        ("virtual teeth of the pinion", z1 / g1.cos(), ""),
        ("gear torque without loss", torque * z2 / z1, "N·m"),
        ("tangential force at the middle of the face", wt / 1e3, "kN"),
        ("pinion radial force = gear axial force", radial / 1e3, "kN"),
        ("pinion axial force = gear radial force", axial / 1e3, "kN"),
    ] {
        j.value(n, v, u);
    }
    let w = 2. * torque / d1;
    for (n, geo, al) in [("pinion bending stress", j1, s1), ("gear bending stress", j2, s2)] {
        match (load, geo) {
            (Some(k), Some(f)) => margin(&mut j, n, w * k / (face * m * f), al, fs, 1e6, "MPa", "its allowable bending stress"),
            _ => j.checks.push(Check::not_checked(n, "Enter the load factor and the geometry factor of this gear from your standard.")),
        }
    }
    let n = "contact stress";
    match (load, i, e1, e2, n1, n2) {
        (Some(k), Some(i), Some(e1), Some(e2), Some(n1), Some(n2)) => {
            let ze = (1. / (PI * ((1. - n1 * n1) / e1 + (1. - n2 * n2) / e2))).sqrt();
            // Hertz: the stress goes with the root of the load, so the factor is on the load.
            let s = ze * (fs * w * k / (face * d1 * i)).sqrt();
            margin(&mut j, n, s, sc, 1., 1e6, "MPa", "the allowable contact stress");
            j.notes.push("The contact stress is worked out with the safety factor on the load.".into());
        }
        _ => j.checks.push(Check::not_checked(n, "Enter the load factor, the contact geometry factor, and modulus and Poisson's ratio of both gears.")),
    }
    // Shigley Eq. 15-24: F = min(0.3 A0, 10 / P), with 1 / P the module.
    let most = (0.3 * cone).min(10. * m);
    j.value("greatest recommended face width", most * 1e3, "mm");
    if face > most * (1. + 1e-9) {
        for n in ["pinion bending stress", "gear bending stress", "contact stress"] {
            no_pass(&mut j, n, "The face is wider than min(0.3 cone distance, 10 modules) (Shigley Eq. 15-24): the load does not spread over all of it.");
        }
    }
    j.notes.push("Straight teeth, shafts at 90 deg. The axial forces push both gears out of mesh. The load factor is the product of the factors of your standard (overload, dynamic, load distribution, size), and J and I are of the same standard.".into());
    Ok(j)
}

pub fn worm(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, WORM, END, "worm gear")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let m = need_pos(&mut b, "axial module", Kind::LENGTH)?;
    let g = b.need("worm starts", "Enter a whole number.")?;
    let z1 = whole("worm starts", &g, 1, 20)? as f64;
    let g = b.need("gear teeth", "Enter a whole number.")?;
    let z2 = whole("gear teeth", &g, 10, 1000)? as f64;
    let d1 = need_pos(&mut b, "worm pitch diameter", Kind::LENGTH)?;
    let g = b.need("normal pressure angle", "As in 20 deg.")?;
    let a = angle("normal pressure angle", &g, 45.)?;
    let f = need_ratio_in(&mut b, "running friction", 0.001, 0.5, "The friction coefficient at the sliding speed.")?;
    let out = need_pos(&mut b, "gear torque", Kind::MOMENT)?;
    let speed = need_pos(&mut b, "worm speed", Kind::RATE)?;
    let fs = need_factor(&mut b, "safety factor")?;
    let hold = need_yes(&mut b, "has to hold when stopped", "yes if the gear must not drive the worm back.")?;
    let still = b.once("least static friction")?.map(|g| crate::hold::ratio_in("least static friction", &g, 0., 1.)).transpose()?;
    let rated = opt_pos(&mut b, "allowable gear force", Kind::FORCE)?;
    let face = opt_pos(&mut b, "gear face width", Kind::LENGTH)?;
    let y = b.once("form factor")?.map(|g| ratio_pos("form factor", &g)).transpose()?;
    let bend = opt_pos(&mut b, "allowable bending stress", Kind::PRESSURE)?;
    let cool = opt_pos(&mut b, "heat path", Kind::RESISTANCE)?;
    let air = b.once("ambient")?.map(|g| crate::heat::temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    let hot = b.once("oil limit")?.map(|g| crate::heat::temperature(&g.1, None).map_err(|e| format!("line {}: {e}", g.0))).transpose()?;
    b.finish("title, axial module, worm starts, gear teeth, worm pitch diameter, normal pressure angle, running friction, gear torque, worm speed, safety factor, has to hold when stopped, least static friction, allowable gear force, gear face width, form factor, allowable bending stress, heat path, ambient, oil limit")?;
    let lead = (m * z1 / d1).atan();
    let d2 = m * z2;
    let along = a.cos() * lead.cos() - f * lead.sin();
    if along <= 0. {
        return Err("with this friction and lead angle the worm cannot turn the gear.".into());
    }
    let gt = 2. * out / d2;
    let w = gt / along;
    let wtan = w * (a.cos() * lead.sin() + f * lead.cos());
    let t1 = wtan * d1 / 2.;
    let eff = (a.cos() - f * lead.tan()) / (a.cos() + f / lead.tan());
    let input = t1 * 2. * PI * speed;
    let mut j = Job::new(format!("Worm gear {title}"));
    for (n, v, u) in [
        ("ratio", z2 / z1, ""),
        ("lead angle", lead.to_degrees(), "deg"),
        ("gear pitch diameter", d2 * 1e3, "mm"),
        ("centre distance", (d1 + d2) / 2. * 1e3, "mm"),
        ("gear tangential force = worm axial force", gt / 1e3, "kN"),
        ("worm tangential force = gear axial force", wtan / 1e3, "kN"),
        ("radial force on both", w * a.sin() / 1e3, "kN"),
        ("worm torque", t1, "N·m"),
        ("efficiency", eff * 100., "%"),
        ("input power", input, "W"),
        ("power lost", input * (1. - eff), "W"),
        ("sliding speed", PI * d1 * speed / lead.cos(), "m/s"),
    ] {
        j.value(n, v, u);
    }
    margin(&mut j, "gear force", gt, rated, fs, 1e3, "kN", "the allowable gear force for wear from your standard");
    let n = "gear bending stress";
    match (face, y) {
        // Lewis with the circular pitch across the tooth, as Buckingham has it.
        (Some(face), Some(y)) => {
            // Shigley Eq. 15-48: two thirds of the worm diameter for an axial pitch over 0.16 in.
            let used = face.min(2. * d1 / 3.);
            j.value("gear face width that counts", used * 1e3, "mm");
            margin(&mut j, n, gt / (PI * m * lead.cos() * used * y), bend, fs, 1e6, "MPa", "the allowable bending stress");
            if PI * m <= 0.16 * 0.0254 {
                no_pass(&mut j, n, "At an axial pitch of 0.16 in or less the face width that counts has a different formula (Shigley Eq. 15-48), which is not worked out here.");
            }
        }
        _ => j.checks.push(Check::not_checked(n, "Enter the gear face width and the form factor y (the one that goes with the circular pitch).")),
    }
    let n = "oil temperature";
    match (cool, air, hot) {
        (Some(r), Some(air), Some(hot)) => j.at_most(n, air + r * input * (1. - eff) - 273.15, Some(hot - 273.15), "°C"),
        _ => j.checks.push(Check::not_checked(n, format!("{} W are lost as heat. Enter the heat path (K/W), the ambient and the oil limit.", number(input * (1. - eff))))),
    }
    if hold {
        let need = a.cos() * lead.tan();
        let n = "friction holds the stopped gear";
        match still {
            None => j.checks.push(Check::not_checked(n, format!("a static friction of more than {} is needed. Enter the least static friction.", number(need)))),
            Some(s) if s <= need => j.checks.push(fail(n, format!("static friction {} at least, more than {} needed", number(s), number(need)))),
            // Vibration frees a worm that holds on paper, so this is never a PASS.
            Some(s) => j.checks.push(Check::not_checked(n, format!("static friction {} is over the {} needed at rest, but vibration can free it. Use a brake or test it.", number(s), number(need)))),
        }
    }
    j.notes.push("The allowable gear force has to be for a face of at most two thirds of the worm diameter. The worm drives, shafts at 90 deg. The friction belongs to the sliding speed above: look it up at that speed. Shaft bending, bearing loss and shock are not in this calculation.".into());
    Ok(j)
}

pub fn bevel_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("bevel", argv, bevel)
}

pub fn worm_cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("worm", argv, worm)
}
