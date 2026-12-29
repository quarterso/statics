//! What a bolted joint needs beside its bolt: how stiff the clamped parts are, what the head presses on, whether the thread holds, and
//! how much of the load each bolt of a bracket has.
//!
//! The clamped parts are springs in a row. The clamping force spreads in them as a cone of 30° from each end, which meet in the
//! middle of the clamped length. Shigley's way, as Sandia SAND2008-0371 writes it in section 5.2 and works it in appendix C
//! (osti.gov/servlets/purl/929124). Each layer has the elastic modulus of its own metal.

use super::*;

/// How many clamped parts were entered. The place in the list is their number.
pub(super) const PARTS: &[&str] = &["Enter C", "Work it out from 1 clamped part", "Work it out from 2 clamped parts", "Work it out from 3 clamped parts", "Work it out from 4 clamped parts", "Work it out from 5 clamped parts"];
pub(super) const ENDS: &[&str] = &["Not stated", "A nut", "A tapped hole in the last part"];
/// The metals of `MATERIALS`, in the same order, with one before them and one after them.
pub(super) const METALS: &[&str] = &["Not stated", "Aluminum 6061-T6", "Aluminum 7075-T6", "Aluminum 5052-H32", "Steel S235", "Steel 4140, normalized", "Stainless steel 304", "Other (enter E)"];
pub(super) const TIGHT: &[&str] = &["By a torque", "To a part of the yield strength of the property class", "To a part of a yield strength that I enter"];
/// How the fatigue of the bolt is worked out.
pub(super) const FATIGUE: &[&str] = &["Not worked out", "VDI 2230, thread rolled before heat treatment (the usual bolt)", "VDI 2230, thread rolled after heat treatment", "Goodman line, SAE grade 5 or 8 with a rolled thread", "Goodman line, with an endurance strength that I enter"];
pub(super) const LOOKS: &[&str] = &["Not worked out", "Work it out"];
/// How the load goes to the bolts. The place in the list and one more is the number of bolts.
pub(super) const LAYOUTS: &[&str] = &["Equally: the load goes through the middle of the bolts", "By their places: 2 bolts", "By their places: 3 bolts", "By their places: 4 bolts", "By their places: 5 bolts", "By their places: 6 bolts", "By their places: 7 bolts", "By their places: 8 bolts"];
/// The box that says which way the wall of a bracket runs. Its name is in the messages too.
pub(super) const WALL: &str = "Plate: which way the wall runs";
/// Along x and along y the person also says that no bolt that is pulled is behind another one on the same side. The places alone do not show that: two rows
/// may have the wall between them or beside them.
pub(super) const WALLS: &[&str] = &["Not stated", "Along x, with one row of bolts on each side at most", "Along y, with one row of bolts on each side at most", "All round, inside the circle of bolts"];
/// What to do about a joint that slips, how many joints between plates cut a bolt, and what of the bolt is there.
pub(super) const SLIPS: &[&str] = &["Leave it open", "Work it out"];
pub(super) const PLANES: &[&str] = &["1 shear plane", "2 shear planes"];
pub(super) const CUTS: &[&str] = &["The thread", "The shank without thread"];
const PLACES: [[&str; 2]; 8] = [["x1", "y1"], ["x2", "y2"], ["x3", "y3"], ["x4", "y4"], ["x5", "y5"], ["x6", "y6"], ["x7", "y7"], ["x8", "y8"]];
/// The widest bearing face that is taken as pressing evenly, in diameters of the bolt. A flange head has about 2.2. A choice of Statics.
const FACE: f64 = 2.4;
/// Thickness, material, elastic modulus and hole of each part.
const LAYERS: [[&str; 4]; 5] = [["g1", "m1", "e1", "h1"], ["g2", "m2", "e2", "h2"], ["g3", "m3", "e3", "h3"], ["g4", "m4", "e4", "h4"], ["g5", "m5", "e5", "h5"]];

/// The bolt and the parts as two springs.
pub(super) struct Clamp {
    pub share: f64,
    bolt: f64,
    parts: f64,
    grip: f64,
    wide: f64,
}

/// One part under the head: the thickness that counts, its elastic modulus and its hole.
struct Layer {
    t: f64,
    e: f64,
    hole: f64,
}

/// How much the layers give under 1 N: a cone from each end, cut where a layer ends and in the middle.
/// 1/k = ln((D₂ − h)·(D₁ + h) / ((D₂ + h)·(D₁ − h))) / (π·E·h·tan 30°) for the piece of a cone from D₁ to D₂ with a hole h.
fn gives(start: f64, layers: &[Layer]) -> f64 {
    let slope = 1. / 3f64.sqrt();
    let grip: f64 = layers.iter().map(|l| l.t).sum();
    let mid = grip / 2.;
    let (mut top, mut soft) = (0f64, 0f64);
    for l in layers {
        let (from, to) = (top, top + l.t);
        top = to;
        for (a, b) in [(from.min(mid), to.min(mid)), (from.max(mid), to.max(mid))] {
            if b - a <= grip * 1e-12 {
                continue;
            }
            // The narrow side of the piece is the one nearer to an end of the clamped length.
            let narrow = start + 2. * slope * a.min(grip - b);
            let wide = narrow + 2. * slope * (b - a);
            let h = l.hole;
            soft += ((wide - h) * (narrow + h) / ((wide + h) * (narrow - h))).ln() / (PI * l.e * h * slope);
        }
    }
    soft
}

/// The joint constant C of the parts that were entered. None when C itself was.
pub(super) fn clamp(i: &In, d: f64, area: f64) -> Result<Option<Clamp>, String> {
    let many = i.pick("parts").min(LAYERS.len());
    if many == 0 { return Ok(None) }
    let end = i.pick("end");
    if end == 0 { return Err("Say what the bolt is held by: a nut, or a tapped hole in the last part.".into()) }
    // The cone begins at the bearing face of a usual head and nut, 1.5 times the diameter.
    let start = 1.5 * d;
    let (mut layers, mut plain) = (vec![], vec![]);
    for (n, [t, m, e, h]) in LAYERS.into_iter().take(many).enumerate() {
        let n = n + 1;
        let t = i.size(t)?;
        let e = match i.pick(m) {
            0 => return Err(format!("Part {n}: select its material.")),
            m => match MATERIALS.get(m - 1) {
                Some(m) => m.e,
                None => i.size(e)?,
            },
        };
        if e > 1.5e12 { return Err(format!("Part {n}: its elastic modulus is higher than that of any solid. Check the unit.")) }
        let last = end == 2 && n == many;
        let hole = match i.may(h)? {
            Some(h) if last && (h - d).abs() > 1e-9 => return Err(format!("Part {n} has the thread. Leave its hole empty.")),
            Some(h) if h < d => return Err(format!("Part {n}: its hole is smaller than the bolt.")),
            Some(h) if h >= start * (1. - 1e-9) => return Err(format!("Part {n}: its hole is as wide as the head, {} or more. Such a joint is not worked out here.", write(start, L))),
            Some(h) => h,
            None => {
                if !last { plain.push(n.to_string()) }
                d
            }
        };
        // Of a tapped part only the first threads carry: half of its thickness, and half of the diameter at most.
        layers.push(Layer { t: if last { t.min(d) / 2. } else { t }, e, hole });
    }
    let grip: f64 = layers.iter().map(|l| l.t).sum();
    let shank = i.nothing_or_more("shank")?.ok_or("Enter the length of the shank without thread in the clamped parts, or 0 for a bolt that is threaded all along.")?;
    if shank > grip * (1. + 1e-9) { return Err(format!("The shank without thread is longer than the clamped length of {}.", write(grip, L))) }
    let e = i.size("bolt_e")?;
    if e > 1.5e12 { return Err("The elastic modulus of the bolt is higher than that of any solid. Check the unit.".into()) }
    let heat = i.pick("heat") == 1;
    if heat && (i.size("eb")? / e - 1.).abs() > 1e-6 { return Err("Two different elastic moduli were entered for the bolt: one for its stiffness and one for the change of temperature. Enter the same one.".into()) }
    let rod = PI * d * d / 4.;
    let bolt = e / (shank / rod + (grip - shank) / area);
    let parts = 1. / gives(start, &layers);
    let share = bolt / (bolt + parts);
    let wide = start + grip / 3f64.sqrt();
    if !heat {
        // The change of temperature names these two as well.
        i.mark("E_b", e, Kind::PRESSURE, "elastic modulus of the bolt");
        i.mark("A_d", rod, Kind::AREA, "area of the nominal diameter");
    }
    let marks = [("L_g", grip, L, "clamped length"), ("L_s", shank, L, "shank without thread in it"), ("k_b", bolt, Kind::LINE_LOAD, "stiffness of the bolt"), ("k_m", parts, Kind::LINE_LOAD, "stiffness of the clamped parts"), ("D_c", wide, L, "widest place of the cone")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut said = vec![format!("The joint constant was worked out from the clamped parts, layer by layer: a cone of 30° from the head and one from the {}, each layer with the elastic modulus of its own metal.", if end == 1 { "nut" } else { "thread" }),
        format!("The parts have to be at least {} wide round each bolt, and no other bolt may stand nearer than that. Else the parts are softer, C is higher, and the bolt takes more of the load.", write(wide, L))];
    if end == 2 {
        said.push("Of the tapped part half of its thickness was counted, and half of the diameter at most.".into());
    }
    if !plain.is_empty() {
        said.push(format!("No hole was entered for part {}. The nominal diameter of the bolt was taken. A wider hole makes the parts softer and C higher.", plain.join(", ")));
    }
    i.notes.borrow_mut().said.extend(said);
    Ok(Some(Clamp { share, bolt, parts, grip, wide }))
}

impl Clamp {
    pub(super) fn outs(&self) -> Vec<Out> {
        vec![
            out("share", "Joint constant C", self.share, Kind::NUMBER, "C = k_b / (k_b + k_m)"),
            out("bolt_k", "Stiffness of the bolt", self.bolt, Kind::LINE_LOAD, "k_b = E_b / (L_s / A_d + (L_g − L_s) / A)"),
            out("parts_k", "Stiffness of the clamped parts", self.parts, Kind::LINE_LOAD, "k_m, the layers in a row, each a piece of a cone of 30°"),
            out("grip", "Clamped length that is counted", self.grip, L, "L_g, the thicknesses added up"),
            out("wide", "Width that the parts need round the bolt", self.wide, L, "D_c = 1.5·d + L_g / √(3), the widest place of the cone"),
        ]
    }
}

/// The preload that the bolt is tightened to, and the torque for it.
pub(super) fn tightened(i: &In, d: f64, area: f64, proof: f64, k: f64) -> Result<(f64, f64), String> {
    let by = i.pick("tight");
    if by == 0 {
        let torque = i.size("torque")?;
        return Ok((torque / (k * d), torque));
    }
    let part = i.size("part")?;
    if part >= 1. { return Err("The preload as a part of the yield strength has to be less than 1. Enter 0.65, or 65 %.".into()) }
    let yields = match (by, threads::strength(i, d)?) {
        (2, _) => i.size("own_yield")?,
        (_, Some(s)) => s.yields,
        (_, None) => return Err(format!("The property class is \"{OWN}\", so its yield strength is not known here. Select \"{}\".", TIGHT[2])),
    };
    if yields < proof { return Err("The yield strength of the bolt cannot be lower than its proof strength.".into()) }
    let pre = part * yields * area;
    i.mark("z", part, Kind::NUMBER, "preload as a part of the yield strength");
    i.mark("S_y", yields, Kind::PRESSURE, "yield strength of the bolt");
    i.notes.borrow_mut().said.push(format!("The torque of {} was worked out from the wanted preload and the nut factor K. K scatters from bolt to bolt, so the preload does too.", write(pre * k * d, Kind::MOMENT)));
    Ok((pre, pre * k * d))
}

/// What the head or the nut presses on the part with: the largest bolt tension over the ring between the bearing face and the hole.
/// Held against trfastenings.com/knowledge-base/metric-screws/surface-pressure-data: M10 with a face of 14.6 mm on a hole of 11 mm has
/// 72.3 mm² and 375 N/mm². The permitted pressure is typed, as it goes by the metal and the standard that a person works to.
pub(super) fn seat(i: &In, d: f64, most: f64, want: f64) -> Result<Vec<Out>, String> {
    if i.pick("head_by") == 0 { return Ok(vec![]) }
    if let Some(why) = i.blank(&["face", "hole", "allow"]) {
        i.waits(&["seat"], "seat", "Pressure under the head", &why);
        return Ok(vec![]);
    }
    let (face, hole, allow) = (i.size("face")?, i.size("hole")?, i.size("allow")?);
    if hole < d { return Err("The hole under the head is smaller than the bolt.".into()) }
    if face <= hole { return Err("The bearing face is not wider than the hole, so the head falls through.".into()) }
    // The head stands on part 1, and a nut on the last one. A hole that was typed there wider than here would make the ring too large.
    let many = i.pick("parts").min(LAYERS.len());
    let ends = match (many, i.pick("end")) { (0, _) => vec![], (_, 1) => vec![1, many], _ => vec![1] };
    for n in ends {
        match i.may(LAYERS[n - 1][3])? {
            Some(h) if h > hole * (1. + 1e-9) => return Err(format!("The hole of part {n} is {}, wider than the {} that was entered under the head. Enter the wider one there.", write(h, L), write(hole, L))),
            _ => {}
        }
    }
    let ring = PI / 4. * (face * face - hole * hole);
    let (p, n) = (most / ring, allow * ring / most);
    let marks = [("D_w", face, L, "diameter of the bearing face"), ("D_h", hole, L, "diameter of the hole under it"), ("A_w", ring, Kind::AREA, "area that the head presses on"), ("p_w", p, Kind::PRESSURE, "pressure under the head"), ("p_G", allow, Kind::PRESSURE, "permitted pressure")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut notes = i.notes.borrow_mut();
    notes.said.push("The pressure under the head is the largest bolt tension, evenly over the ring between the bearing face and the hole. The permitted pressure was used as entered.".into());
    if face > FACE * d {
        notes.unknown.push((&["seat"], format!("The bearing face is wider than {} times the bolt. A washer that wide bends, so its outer part presses less than was worked out. Enter the face of the head.", number(FACE))));
    }
    notes.missed.push(Missed { id: "seat", name: "Pressure under the head", why: format!("It was worked out: {} against the permitted {}, a safety factor of {}. No limit was set for it.", write(p, Kind::PRESSURE), write(allow, Kind::PRESSURE), number(n)), worked: true });
    Ok(vec![margin("seat", "Safety factor, pressure under the head", n, want, "n = p_G·A_w / F_max"), out("under", "Pressure under the head", p, Kind::PRESSURE, "p_w = F_max / A_w"), out("ring", "Area under the head", ring, Kind::AREA, "A_w = π / 4·(D_w² − D_h²)")])
}

/// Whether the engaged thread holds the largest bolt tension without yielding: the areas of `tap`, with 0.577 of the proof strength of
/// the bolt and of the yield strength of the metal that it is screwed into. Says itself what stays open.
pub(super) fn strip(i: &In, d: f64, proof: f64, most: f64, want: f64) -> Result<Vec<Out>, String> {
    if i.pick("nut_by") == 0 {
        i.miss("thread", "A thread in a soft part, a short thread or a thin nut can strip before the bolt reaches its proof load.");
        return Ok(vec![]);
    }
    let Some(thread) = listed(i.pick("thread")) else { return Err("Thread stripping is worked out for the threads of the list only. For an entered thread set it to \"Not worked out\" and name the document where it was checked.".into()) };
    let p = thread.p;
    if let Some(why) = i.blank(&["le", "nut_s"]) {
        i.waits(&["thread"], "thread", "Thread stripping", &why);
        return Ok(vec![]);
    }
    let (le, soft) = (i.size("le")?, i.size("nut_s")?);
    if le < p { return Err("The engaged length is shorter than one pitch, so not one full thread holds.".into()) }
    let many = i.pick("parts").min(LAYERS.len());
    if many > 0 && i.pick("end") == 2 {
        let deep = i.size(LAYERS[many - 1][0])?;
        if le > deep * (1. + 1e-9) { return Err(format!("The engaged length is longer than the tapped part is thick: {} in part {many} of {}.", write(le, L), write(deep, L))) }
    }
    if le > 3. * d * (1. + 1e-9) { return Err(format!("The engaged length is more than 3 times the diameter. Check it. Only {} is counted in any case.", write(COUNTED * d, L))) }
    let ductile = i.pick("nut_d");
    if ductile != 1 {
        let why = if ductile == 2 { "The metal round the thread is brittle. The shear strength used here, 0.577 of the yield strength, is valid only for a ductile metal, and a brittle thread can crack one turn after the other." } else { "Say whether the metal round the thread is ductile. The shear strength used here, 0.577 of the yield strength, is valid only for a ductile metal." };
        i.stop(&["thread"], why.into());
        i.miss("thread", why);
        return Ok(vec![]);
    }
    let l = le.min(COUNTED * d);
    let (cut_s, cut_n) = cut(l, p, thread.limits());
    let (fs, fh) = (SHEARS * proof * cut_s, SHEARS * soft * cut_n);
    let (least, n) = (fs.min(fh), fs.min(fh) / most);
    let marks = [("L_e", l, L, "engaged length that is counted"), ("A_s", cut_s, Kind::AREA, "area of the thread of the bolt that shears"), ("A_n", cut_n, Kind::AREA, "area of the thread round it that shears"), ("S_n", soft, Kind::PRESSURE, "yield strength of the metal round the thread"), ("F_s", fs, Kind::FORCE, "tension at which the thread of the bolt yields"), ("F_n", fh, Kind::FORCE, "tension at which the thread round it yields"), ("F_w", least, Kind::FORCE, "the lower one of the two threads")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut notes = i.notes.borrow_mut();
    notes.said.push(format!("Thread stripping: only full threads count as engaged, and 1.5 diameters at most. The bolt has tolerance {}, both at their worst limits. A thin nut or a thin wall that widens holds less.", if thread.inch { "2A and the thread round it 2B" } else { "6g and the thread round it 6H" }));
    notes.missed.push(Missed { id: "thread", name: "Thread stripping", why: format!("It was worked out: the thread yields at {} and the bolt pulls with up to {}, a safety factor of {}. No limit was set for it.", write(least, Kind::FORCE), write(most, Kind::FORCE), number(n)), worked: true });
    Ok(vec![margin("thread", "Safety factor, thread stripping", n, want, "n = F_w / F_max"), out("strip_s", "Tension at which the thread of the bolt yields", fs, Kind::FORCE, "F_s = 0.577·S_p·A_s"), out("strip_n", "Tension at which the thread round it yields", fh, Kind::FORCE, "F_n = 0.577·S_n·A_n")])
}

/// What a pull does to the plate between the wall of the bracket and a bolt, and what the plate adds to the pull (prying).
pub(super) struct Lever {
    /// The pull with the prying force, as a multiple of the pull. 1 when prying is not worked out.
    pub times: f64,
    outs: Vec<Out>,
    /// Why prying is still open. None when it was worked out, or when nothing pulls.
    open: Option<String>,
}

/// Each bolt has its strip of the plate, held at the wall and pressed on the base beyond the bolt. The sizes are those of the T-stub in the
/// AISC Steel Construction Manual, part 9, after Struik and de Back, from memory: b' = b − d/2, a' = a + d/2 with a up to 1.25·b, and a strip
/// of 2·b at most. The command `statics prying` has the same ones, and works out a plate that needs the prying force.
///
/// Two bounds, so that nobody has to know how stiff the plate is. The plate holds when the strip at the wall carries P·b' alone, with
/// w·t²·S/4, and the shear P with 0.577·w·t·S. The wall never bends the strip the other way, so at most P·b' is left at the bolt, and the edge then presses with P·b'/a':
/// that is added to the pull of each bolt.
///
/// Two bolts cannot use the same strip. When their places are known, a strip wider than the distance to the nearest bolt is not called good: one that is
/// too narrow for its limit fails, and one that would hold only with that width stays open.
///
/// The same goes for a second row behind the first: it bends the strip of the first row with a longer lever. The person says which way the wall runs.
/// Without that nothing that comes from the plate is called good for two bolts or more, see [`stand`].
pub(super) fn lever(i: &In, d: f64, each: f64, placed: Option<&[Placed]>, want: f64) -> Result<Lever, String> {
    let none = |open: Option<String>| Ok(Lever { times: 1., outs: vec![], open });
    if i.pick("head_by") == 0 || each <= 0. { return none(None) }
    if i.pick("pry_by") == 0 {
        return none(Some("A plate that bends under the pull presses on its own edge, and the bolts carry that force too (prying). Set \"Prying\" to \"Work it out\" and enter the plate.".into()));
    }
    // The thickness and the strength are for the plate itself. The prying force on the bolts comes from the other sizes, and all that has it in it needs those.
    let bare = i.blank(&["pry_t", "pry_s"]);
    let (t, s) = if bare.is_some() { (f64::NAN, f64::NAN) } else { (i.size("pry_t")?, i.size("pry_s")?) };
    let (b, a, w) = (i.size("pry_b")?, i.size("pry_a")?, i.size("pry_w")?);
    let (hole, face) = (i.size("hole")?, i.size("face")?);
    if b < face / 2. { return Err(format!("The bolt is {} from the wall, and its head needs {}. Check the two.", write(b, L), write(face / 2., L))) }
    if b <= d / 2. { return Err("The bolt is nearer to the wall than half its diameter. Check the distance.".into()) }
    if a <= hole / 2. { return Err("The hole reaches the edge of the plate. Enter the distance from the middle of the bolt to the edge.".into()) }
    if w <= hole { return Err("The width of the plate for one bolt has to be more than the hole.".into()) }
    if a < face / 2. { return Err(format!("The edge of the plate is {} from the bolt, and its head needs {}. Check the two.", write(a, L), write(face / 2., L))) }
    // The plate is one of the clamped parts, so it cannot be thicker than every one of them.
    let mut thickest = 0f64;
    for [part, ..] in LAYERS.into_iter().take(i.pick("parts").min(LAYERS.len())) {
        thickest = thickest.max(i.size(part)?);
    }
    if thickest > 0. && t > thickest * (1. + 1e-9) { return Err(format!("The plate of {} is thicker than each clamped part, {} at most. Check the two.", write(t, L), write(thickest, L))) }
    let (a_in, w_in) = (a.min(1.25 * b), w.min(2. * b));
    // A load that reverses pulls the bolts that it pressed before. Only bolts by their places need to know it here.
    let turns = placed.is_some() && i.pick("fat_by") > 0 && !i.still() && i.num("fat_r")? < 0.;
    let runs = i.pick("pry_wall");
    let stands = placed.map(|all| stand(all, d, b, w_in, turns, runs));
    // Down to a tenth of a millimeter, so that the width that is named is enough.
    let enough = |room: f64| (room * 1e4 * (1. + 1e-6)).floor() / 1e4;
    let times = 1. + (b - d / 2.) / (a_in + d / 2.);
    let marks = [("t_f", t, L, "thickness of the plate"), ("b_f", b, L, "distance from the bolt to the wall"), ("a_f", a_in, L, "distance from the bolt to the edge that is counted"), ("w_f", w_in, L, "width of the plate that is counted for one bolt"), ("S_f", s, Kind::PRESSURE, "yield strength of the plate"), ("q", times, Kind::NUMBER, "tensile load with prying / tensile load")];
    marks.into_iter().filter(|m| !m.1.is_nan()).for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    // A thick plate with the bolt close to the wall shears there before it bends.
    let (bend, shear) = (w_in * t * t * s / (4. * (b - d / 2.) * each), SHEARS * w_in * t * s / each);
    let (n, how) = if shear < bend { (shear, "n = 0.577·w_f·t_f·S_f / P, the plate shears at the wall before it bends") } else { (bend, "n = w_f·t_f²·S_f / (4·(b_f − d / 2)·P)") };
    let mut outs = vec![out("pry_q", "Tensile load with prying / tensile load", times, Kind::NUMBER, "q = 1 + (b_f − d / 2) / (a_f + d / 2)"), out("pry", "Prying force per bolt", (times - 1.) * each, Kind::FORCE, "(q − 1)·P")];
    let mut notes = i.notes.borrow_mut();
    notes.said.push(format!("Prying: the edge of the plate presses on the base, so each bolt was given {} times its tensile load. That is the full lever of the plate, and a real plate adds less. It counts in the bolt tension, in separation and in the fatigue of the bolt. The table and the tensile load are without it.", number(times)));
    let wall: String = match &stands {
        Some(Stand::Row) => " As entered, the wall runs along the row of bolts that are pulled.".into(),
        Some(Stand::Sides(apart)) => format!(" As entered, the wall runs between the two rows of bolts that are pulled, {} apart, with one row on each side.", write(*apart, L)),
        Some(Stand::Ring | Stand::Wide(_)) => " As entered, the wall is round and inside the circle of bolts.".into(),
        _ => String::new(),
    };
    notes.said.push(format!("Prying: each bolt was assumed to have its own part of the plate beside the wall.{wall} A second row of bolts behind the first, on the same side of the wall, pulls on the same part. That is not calculated, and the safety factor of the plate does not apply to it."));
    // All that has the prying force in it.
    const PULLED: &[&str] = &["plate", "proof", "open", "seat", "thread", "cycles", "both"];
    let behind = || {
        let fits = if runs == 3 { "On a round wall all bolts are on one circle round it".to_string() } else { format!("Two rows on opposite sides of a wall are more than {} apart", write(2. * b, L)) };
        format!("The bolts that are pulled cannot all be {} from a wall that runs {}, with a part of the plate of their own. {fits}. A second row behind the first pulls on the same part of the plate, so the plate can bend more and the prying force can be higher than calculated. Check the distance from the bolt to the wall. If it is right, check the whole plate in a different calculation, such as a finite element model.", write(b, L), ["", "along x", "along y", "round inside them"][runs.min(3)])
    };
    match &stands {
        Some(Stand::Behind) => notes.unknown.push((PULLED, behind())),
        // On the same circle with a narrower strip it is worked out. The bolts have their load with any width, so only the plate stays open.
        Some(Stand::Wide(room)) if enough(*room) > hole => notes.unknown.push((&["plate"], format!("The plate was counted with a width of {} for each bolt. Beside a round wall the parts of two bolts are narrower than at the bolts, and only {} are there for each one. A smaller width is enough for a check: enter {} or less for \"Plate: width for one bolt\".", write(w_in, L), write(enough(*room), L), write(enough(*room), L)))),
        Some(Stand::Wide(_)) => notes.unknown.push((PULLED, behind())),
        Some(Stand::Unsaid) => {
            let round = placed.map(|all| stand(all, d, b, w_in, false, 3));
            let hint = match round {
                Some(Stand::Wide(room)) if enough(room) > hole => format!(" The bolts are on one circle. For a round wall inside it a smaller width is enough: enter {} or less for \"Plate: width for one bolt\".", write(enough(room), L)),
                _ => String::new(),
            };
            notes.unknown.push((PULLED, format!("More than one bolt pulls on the plate, and the sheet does not say which way the wall runs. A second row behind the first, on the same side of the wall, pulls on the same part of the plate. The plate then bends more and the prying force is higher than calculated. Select the direction in \"{WALL}\". For a wall that is neither along x nor along y, measure the places of the bolts along the wall and square to it.{hint}")));
        }
        _ => {}
    }
    if w > w_in * (1. + 1e-9) {
        notes.said.push(format!("Only {} of the width of the plate was counted for one bolt: twice the distance from the bolt to the wall.", write(w_in, L)));
    }
    if let Some(apart) = placed.map(nearest).filter(|apart| w_in > apart * (1. + 1e-9)) {
        notes.unknown.push((&["plate"], format!("The plate was counted with a width of {} for each bolt, and the nearest two bolts are {} apart. They would use the same part of the plate. Enter the width that one bolt has to itself along the wall, {} at most.", write(w_in, L), write(apart, L), write(apart, L))));
    }
    drop(notes);
    if let Some(why) = bare {
        i.waits(&["plate"], "plate", "Bending of the plate", &why);
        return Ok(Lever { times, outs, open: None });
    }
    // The full plastic moment of the strip is there only when the metal can yield.
    let ductile = i.pick("pry_d");
    if ductile != 1 {
        let why = if ductile == 2 { "The plate is brittle. Its bending was worked out for a metal that yields before it breaks, so it was not checked." } else { "Say whether the plate is ductile. Its bending was worked out for a metal that yields before it breaks." };
        i.stop(&["plate"], why.into());
        return Ok(Lever { times, outs, open: Some(why.into()) });
    }
    outs.insert(0, margin("plate", "Safety factor, bending of the plate", n, want, how));
    i.notes.borrow_mut().missed.push(Missed { id: "plate", name: "Bending of the plate", why: format!("It was worked out: a safety factor of {}. No limit was set for it.", number(n)), worked: true });
    Ok(Lever { times, outs, open: None })
}

impl Lever {
    /// What nobody works out here: prying, when it was not entered, and with an even share the load that goes to one bolt more than to another. With a
    /// load that `changes` the fatigue of all but the bolt is a point of its own, so that a document for prying does not close it. While the fatigue of the
    /// bolt is not worked out either, "Cyclic load (fatigue)" names both.
    pub(super) fn missing(&self, i: &In, most: f64, even: bool, changes: bool) {
        const DOCUMENT: &str = "Or check it in a different calculation and name the document. It then appears in the report as your statement.";
        const BEHIND: &str = "The places of the bolts were not entered, so a second row of bolts behind the first is not included in the prying either.";
        const UNEVEN: &str = "A load beside the middle of the bolts loads some of them more than others. Set \"How the load goes to the bolts\" to their places, also when the load goes through the middle.";
        const TIRED: &str = "The load was not entered as steady. A load that changes can break the plate, the wall of the bracket and its weld by fatigue, and that was not checked. A limit for the bolt does not cover it, and a document for prying does not either. Check it in a different calculation and name that document here. It then appears in the report as your statement.";
        if i.pick("head_by") == 0 {
            i.miss("head", format!("Each head presses on the plate with up to {}. A soft plate can yield under it. Prying and eccentric loads load some bolts more than others.", write(most, Kind::FORCE)));
        } else {
            match (&self.open, even) {
                (Some(pry), true) => i.miss_as("head", Some("Prying and uneven load sharing"), format!("{pry} {UNEVEN} {DOCUMENT}")),
                (Some(pry), false) => i.miss_as("head", Some("Prying"), format!("{pry} {DOCUMENT}")),
                (None, true) => i.miss_as("head", Some("Uneven load sharing"), format!("{UNEVEN} {}{DOCUMENT}", if self.times > 1. { format!("{BEHIND} ") } else { String::new() })),
                (None, false) => {}
            }
        }
        if changes && i.pick("fat_by") > 0 {
            i.miss("wall", TIRED);
        }
    }
    pub(super) fn outs(self) -> Vec<Out> {
        self.outs
    }
}

/// One bolt of a bracket: its place, and its pull and its shear load. A pull below 0 presses the parts together.
pub(super) struct Placed {
    at: [f64; 2],
    pub pull: f64,
    pub push: f64,
}

/// The distance between the two bolts that are nearest to each other.
fn nearest(bolts: &[Placed]) -> f64 {
    let mut least = f64::INFINITY;
    for (n, a) in bolts.iter().enumerate() {
        for b in &bolts[n + 1..] {
            least = least.min((a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]));
        }
    }
    least
}

/// Whether the bolts that are pulled can all have the entered distance to the entered wall, each one with its own part of the plate beside it.
enum Stand {
    /// One bolt at most. Any wall fits.
    Alone,
    /// One row along the wall.
    Row,
    /// Two rows this far apart, and the wall between them.
    Sides(f64),
    /// All bolts of the bracket on one circle, and a round wall inside it.
    Ring,
    /// The same, with strips that are too wide beside the wall. Up to this width they fit.
    Wide(f64),
    /// A second row is behind the first, or the distance to the wall is not that of each bolt.
    Behind,
    /// Two bolts or more, and nobody said which way the wall runs. For any places there is a wall with one bolt behind another.
    Unsaid,
}

/// `runs` is the place in [`WALLS`]. A bolt that is pressed does not pull on the plate. When the load `turns`, the pressed ones have their own turn. Places are
/// typed with rounding, so a tenth of the diameter off the line is still on it.
fn stand(bolts: &[Placed], d: f64, b: f64, w: f64, turns: bool, runs: usize) -> Stand {
    let near = d / 10.;
    let of = |pressed: bool| {
        let at: Vec<[f64; 2]> = bolts.iter().filter(|p| if pressed { p.pull < 0. } else { p.pull > 0. }).map(|p| p.at).collect();
        if at.len() < 2 { return Stand::Alone }
        match runs {
            // Along x the rows differ in y, and along y in x.
            1 | 2 => match rows(&at.iter().map(|p| p[2 - runs]).collect::<Vec<f64>>(), near) {
                Some(apart) if apart <= 0. => Stand::Row,
                // The wall between them has a thickness, so exactly twice the distance is not enough.
                Some(apart) if apart > 2. * b * (1. + 1e-9) => Stand::Sides(apart),
                _ => Stand::Behind,
            },
            3 => match ring(bolts, near).filter(|r| *r > b) {
                Some(r) => {
                    // Nearer to the middle the parts of two bolts are narrower than at the bolts.
                    let room = nearest(bolts) * (1. - b / r);
                    if w <= room * (1. + 1e-9) { Stand::Ring } else { Stand::Wide(room) }
                }
                None => Stand::Behind,
            },
            _ => Stand::Unsaid,
        }
    };
    if turns {
        let other = of(true);
        if matches!(other, Stand::Wide(_) | Stand::Behind | Stand::Unsaid) { return other }
    }
    of(false)
}

/// How far the rows along a wall are apart, from the places square to it: 0 for one row, None for more than two.
fn rows(at: &[f64], near: f64) -> Option<f64> {
    let (low, high) = (at.iter().copied().fold(f64::INFINITY, f64::min), at.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    if high - low <= near { return Some(0.) }
    let (one, two): (Vec<f64>, Vec<f64>) = at.iter().copied().partition(|v| *v - low <= near);
    two.iter().all(|v| high - *v <= near).then(|| two.iter().copied().fold(high, f64::min) - one.iter().copied().fold(low, f64::max))
}

/// The radius of the circle round the middle of three bolts or more, when all of them are on it.
fn ring(bolts: &[Placed], near: f64) -> Option<f64> {
    if bolts.len() < 3 { return None }
    let n = bolts.len() as f64;
    let (cx, cy) = (bolts.iter().map(|b| b.at[0]).sum::<f64>() / n, bolts.iter().map(|b| b.at[1]).sum::<f64>() / n);
    let (least, most) = bolts.iter().map(|b| (b.at[0] - cx).hypot(b.at[1] - cy)).fold((f64::INFINITY, 0f64), |(l, m), r| (l.min(r), m.max(r)));
    (most - least <= near).then_some(least)
}

/// The load of each bolt from the force and the moment on a stiff bracket, for equal bolts in one plane. None when they share equally.
///
/// All is moved to the middle of the bolts. The pull there and the moments over the plane give a pull that grows evenly with the place,
/// T = F_z/N + a·x + b·y. The push there is shared equally, and the moment in the plane pushes each bolt square to its arm, as much as
/// the arm is long. Any machine design book has it for bolts in rows; with the product Σx·y it holds for any places.
pub(super) fn placed(i: &In, d: f64) -> Result<Option<Vec<Placed>>, String> {
    let many = i.pick("layout");
    if many == 0 { return Ok(None) }
    let mut at: Vec<[f64; 2]> = vec![];
    for [x, y] in PLACES.into_iter().take(many + 1) {
        let new = [i.num(x)?, i.num(y)?];
        if let Some(n) = at.iter().position(|a| (a[0] - new[0]).hypot(a[1] - new[1]) < d) {
            return Err(format!("Bolts {} and {} are nearer to each other than one bolt is thick. Check their places.", n + 1, at.len() + 1));
        }
        at.push(new);
    }
    let [fx, fy, fz] = [i.num("fx")?, i.num("fy")?, i.num("fz")?];
    let [px, py, pz] = [i.num("px")?, i.num("py")?, i.num("pz")?];
    let [mx, my, mz] = [i.num("mx")?, i.num("my")?, i.num("mz")?];
    let n = at.len() as f64;
    let (cx, cy) = (at.iter().map(|a| a[0]).sum::<f64>() / n, at.iter().map(|a| a[1]).sum::<f64>() / n);
    let (rx, ry) = (px - cx, py - cy);
    // The moment about the middle of the bolts: what was entered, and the force on its arm.
    let (tx, ty, tz) = (mx + ry * fz - pz * fy, my + pz * fx - rx * fz, mz + rx * fy - ry * fx);
    let from: Vec<(f64, f64)> = at.iter().map(|a| (a[0] - cx, a[1] - cy)).collect();
    let sum = |of: fn(&(f64, f64)) -> f64| from.iter().map(of).sum::<f64>();
    let (xx, yy, xy) = (sum(|r| r.0 * r.0), sum(|r| r.1 * r.1), sum(|r| r.0 * r.1));
    let polar = xx + yy;
    let det = xx * yy - xy * xy;
    let (a, b) = if det > 1e-9 * polar * polar {
        ((-ty * yy - tx * xy) / det, (tx * xx + ty * xy) / det)
    } else {
        // All on one line: they hold a moment that turns the bracket along the line, and none that turns it about the line.
        let long = from.iter().copied().max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1))).unwrap_or((1., 0.));
        let (ux, uy) = (long.0 / long.0.hypot(long.1), long.1 / long.0.hypot(long.1));
        let about = tx * ux + ty * uy;
        let all = (mx.abs() + my.abs()).max(fx.hypot(fy).hypot(fz) * polar.sqrt());
        if about.abs() > 1e-6 * all {
            return Err(format!("The bolts stand on one line, and the load turns the bracket about that line with {}. The bolts cannot hold that by their places: the bracket leans on its edge. That is not worked out here.", write(about.abs(), Kind::MOMENT)));
        }
        let c = (tx * uy - ty * ux) / polar;
        (c * ux, c * uy)
    };
    // What is left over from rounding is no load.
    let small = 1e-9 * (fx.hypot(fy).hypot(fz) + tx.hypot(ty).hypot(tz) / polar.sqrt());
    let load = |v: f64| if v.abs() <= small { 0. } else { v };
    let bolts = at.iter().zip(&from).map(|(at, (x, y))| Placed { at: *at, pull: load(fz / n + a * x + b * y), push: load((fx / n - tz * y / polar).hypot(fy / n + tz * x / polar)) }).collect();
    Ok(Some(bolts))
}

/// The bolts beside each other, each with its own loads, and what the way of sharing takes for granted.
pub(super) fn beside(i: &In, bolts: &[Placed], tension: &dyn Fn(f64) -> f64, opens: bool) {
    let rows = bolts.iter().enumerate().map(|(n, b)| vec![format!("Bolt {}", n + 1), format!("{}, {}", write(b.at[0], L), write(b.at[1], L)), write(b.pull, Kind::FORCE), write(b.push, Kind::FORCE), write(tension(b.pull.max(0.)), Kind::FORCE)]).collect();
    let most = |of: fn(&Placed) -> f64| bolts.iter().map(of).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(1, |m| m.0 + 1);
    let mut notes = i.notes.borrow_mut();
    notes.rows = Some(Rows { title: Rows::BOLTS.into(), head: ["Bolt", "Place x, y", "Tensile load", "Shear load", "Max bolt tension"].map(String::from).into(), rows });
    notes.said.push(format!("The force and the moment were shared between {} bolts by their places. Bolt {} has the largest tensile load and bolt {} the largest shear load. Each safety factor is that of the worst bolt.", bolts.len(), most(|b| b.pull), most(|b| b.push)));
    notes.said.push("This holds for equal bolts and a stiff bracket on a stiff base that stays closed. A tensile load below 0 in the table presses the parts together there, and nothing was counted for it.".into());
    if opens {
        notes.unknown.push((&["proof", "open", "slip", "seat", "thread", "cycles", "plate", "cut", "both", "bear"], "The bracket lifts off at a bolt. It then turns about its edge, and the bolts have another load than was worked out.".into()));
    }
}

/// The joint as `slipped` needs it: lengths in m, forces in N, stresses in Pa.
pub(super) struct Slip<'a> {
    pub d: f64,
    pub area: f64,
    pub pitch: f64,
    pub proof: f64,
    /// The shear stress that tightening can leave in the bolt.
    pub twist: f64,
    /// The largest pull and the shear load of a bolt, for each load case, or for each bolt of a bracket. The pull is without prying.
    pub loads: &'a [(f64, f64)],
    pub placed: Option<&'a [Placed]>,
    /// The number of bolts with an equal share.
    pub many: f64,
    /// Why it is not known whether the joint slips: the words for the empty box.
    pub unsure: Option<&'a str>,
    /// The lowest factor against slip, with the metal settled.
    pub factor: f64,
    /// The joint opens under the pull, with the metal settled.
    pub opens: bool,
}

/// What a bolt and the hole of the thinnest plate do when friction does not hold the joint: the bolts lean on their holes and are sheared.
///
/// While the worst factor against slip is under 1, or the joint opens, this is an open point that no limit for slip closes. It is worked out when the person
/// asks for it. Shear of the bolt: 0.577 of its yield strength over the area in the shear plane. Tension and shear together, after von Mises, for each bolt
/// and each case with its own two loads: S_p / √(σ² + 3·τ²). The hole, with the smallest thickness and the lowest tensile strength of the plates, which may be two
/// different ones: the lower one of 1.2·l_c·t·F_u and 2.4·d·t·F_u, AISC 360, section J3.10, **from memory,
/// not opened, and compared with the book by no person yet**. It is an ultimate strength. The whole load of a bolt goes on that one plate.
///
/// `tension` is the largest tension of a bolt with this pull. The shear of a bolt is tested against slides MER419 of Union College in tests/bolt_shear.rs.
pub(super) fn slipped(i: &In, j: &Slip, tension: &dyn Fn(f64) -> f64, want: f64) -> Result<Vec<Out>, String> {
    let slide = j.loads.iter().map(|l| l.1).fold(0f64, f64::max);
    if slide <= 0. { return Ok(vec![]) }
    let bare = j.unsure.is_some() || j.factor < 1. || j.opens;
    let slips = if let Some(why) = j.unsure { format!("Slip was not checked, so the joint was taken as one that can slip. {why}") } else if j.factor < 1. { format!("The joint can slip: its lowest safety factor against slip is {}, with the preload that embedding takes.", number(j.factor)) } else { "The joint can open under the tensile load, and friction then does not hold it.".to_string() };
    if i.pick("slip_by") == 0 {
        if bare {
            i.miss("shear", format!("{slips} The bolts then press on the edges of their holes and carry the shear load themselves. Bolt shear and bearing in the holes were not checked, and a limit for slip does not cover them. Raise the preload, or set \"If the joint slips\" to \"Work it out\". Or check it in a different calculation and name the document."));
        }
        return Ok(vec![]);
    }
    let (planes, shank) = (i.pick("cut_n").min(1) + 1, i.pick("cut_at") == 1);
    // The bolt needs the plate only for the question where its shank ends. The hole needs all four.
    if let Some(why) = i.blank(&["cut_t"]).filter(|_| shank) {
        i.waits(&["cut", "both", "bear"], "cut", "Bolt shear and hole bearing", &why);
        return Ok(vec![]);
    }
    let no_hole = i.blank(&["cut_t", "cut_su", "cut_h", "cut_e"]);
    // An empty box is NaN here, and no comparison with it is true. A value that is there is still held against the others.
    let or_nan = |id: &str| if i.blank(&[id]).is_some() { Ok(f64::NAN) } else { i.size(id) };
    let (t, fu, hole, edge) = (or_nan("cut_t")?, or_nan("cut_su")?, or_nan("cut_h")?, or_nan("cut_e")?);
    if hole <= j.d * (1. + 1e-9) { return Err(format!("The hole that the bolt leans on is {}, and the bolt is {} thick. Enter a hole that is larger than the bolt.", write(hole, L), write(j.d, L))) }
    if edge <= hole / 2. * (1. + 1e-9) { return Err("The hole that the bolt leans on reaches the edge of the plate. Enter the distance from the middle of the hole to the edge.".into()) }
    // What was entered of the clamped parts has to agree with it.
    let mut thick: Vec<f64> = vec![];
    for [part, ..] in LAYERS.into_iter().take(i.pick("parts").min(LAYERS.len())) {
        thick.push(i.size(part)?);
    }
    // Two planes lie on the two sides of a plate in the middle. One part alone can be all the plates entered as one, and two parts cannot be three plates.
    if planes == 2 && thick.len() == 2 { return Err(format!("Two shear planes need three plates or more, and two clamped parts were entered. Enter each plate as a part of its own, or select \"{}\".", PLANES[0])) }
    if shank && !thick.is_empty() {
        // Nobody says between which parts a shear plane is. So it is taken as deep as it can be, behind all but the last part. Each plate in front of it is as
        // thick as the thinnest one at least, also where a washer is entered as a part, or all the plates as one.
        let (free, need) = (i.num("shank")?, thick[..thick.len() - 1].iter().sum::<f64>().max(planes as f64 * t));
        if free <= 0. || free < need * (1. - 1e-9) { return Err(format!("The shank without thread is {} long, so it does not reach the shear plane between the clamped parts. That plane was taken as deep as it can be, {} from the head. Select \"{}\" for the shear plane, or check the length.", write(free, L), write(need, L), CUTS[0])) }
    }
    thick.sort_by(|a, b| b.total_cmp(a));
    // Two plates at least carry the load, so the thinnest one is no thicker than the second thickest part.
    if thick.get(1).is_some_and(|second| t > second * (1. + 1e-9)) { return Err(format!("The thinnest plate that carries the shear load was entered as {}, and fewer than two of the clamped parts are that thick. Check the two.", write(t, L))) }
    if i.pick("head_by") == 1 && i.pick("pry_by") == 1 && j.loads.iter().any(|l| l.0 > 0.) && i.may("pry_t")?.is_some_and(|plate| t > plate * (1. + 1e-9)) { return Err("The thinnest plate that carries the shear load is thicker than the plate that was entered for prying. Check the two.".into()) }

    // The thread has the stress area at most, and at its root it is thinner than that: d3 = d − 1.2269·p, ISO 898-1.
    let rod = PI / 4. * j.d * j.d;
    let area = if shank { rod } else { j.area.min(rod) };
    let left = if shank { 1. } else { (PI / 4. * (j.d - 1.2269 * j.pitch).max(0.).powi(2) / area).clamp(1e-6, 1.) };
    let cuts = area * planes as f64;
    let mut outs = vec![];
    [("m_s", planes as f64, Kind::NUMBER, "number of shear planes of each bolt"), ("A_v", area, Kind::AREA, if shank { "area of the shank without thread" } else { "stress area of the thread in the shear plane" })].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut unknown = None;
    match threads::strength(i, j.d)? {
        Some(s) => {
            // A lower yield strength that was entered for the preload counts here too.
            let yields = if i.pick("tight") == 2 { s.yields.min(i.size("own_yield")?) } else { s.yields };
            i.mark("S_b", yields, Kind::PRESSURE, "yield strength of the bolt in shear");
            outs.push(margin("cut", "Safety factor, bolt shear", SHEARS * yields * cuts / slide, want, "n = 0.577·S_b·A_v·m_s / Q"));
            i.doubt("cut", 1. - left, format!("The thread is thinner at its root than its stress area. That can lower this by {} %.", number((1. - left) * 100.)));
        }
        None => {
            let why = format!("The property class is \"{OWN}\", so the yield strength of the bolt is not known here, and bolt shear was not checked.");
            i.stop(&["cut"], why.clone());
            unknown = Some(why);
        }
    }
    // Each bolt and each case has its own pull and its own shear load. The largest of each would be a bolt that is not there.
    let stress = |l: &(f64, f64)| (tension(l.0) / j.area, l.1 / cuts);
    let mises = |s: f64, t: f64| (s * s + 3. * t * t).sqrt();
    let all: Vec<(f64, f64)> = j.loads.iter().map(stress).collect();
    let Some((at, (s, cut))) = all.iter().copied().enumerate().max_by(|a, b| mises(a.1.0, a.1.1).total_cmp(&mises(b.1.0, b.1.1))) else { return Ok(vec![]) };
    let worst = mises(s, cut);
    // With the thread at its root, and with the torsion that tightening leaves in the bolt.
    let hard = all.iter().map(|(s, t)| mises(*s, t / left + j.twist)).fold(worst, f64::max);
    [("σ_b", s, "largest tensile stress in the bolt with the worst pair of loads"), ("τ_b", cut, "shear stress in that bolt"), ("σ_v", worst, "tension and shear together in that bolt, after von Mises")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::PRESSURE, m));
    if let Some(why) = i.blank(&["own_proof"]).filter(|_| j.proof.is_nan()) {
        i.waits(&["both"], "both", "Bolt under tension and shear", &why);
    } else {
        outs.push(margin("both", "Safety factor, bolt under tension and shear", j.proof / worst, want, "n = S_p / √(σ_b² + 3·τ_b²)"));
    }
    outs.push(out("both_s", "Stress in the bolt from tension and shear", worst, Kind::PRESSURE, "σ_v = √(σ_b² + 3·τ_b²)"));
    let part = 1. - worst / hard;
    i.doubt("both", part, format!("Torsion left in the bolt by tightening{} can lower this by {} %.", if shank { "" } else { " and the smaller area at the root of the thread" }, number(part * 100.)));

    // The clear distance in front of the bolt: to the edge, or to the next hole when that is nearer.
    let clear = if let Some(why) = no_hole {
        i.waits(&["bear"], "bear", "Bearing and tear-out at the hole", &why);
        None
    } else {
        let next = j.placed.map(|all| nearest(all) - hole);
        if next.is_some_and(|n| n <= 0.) { return Err("The holes of two bolts touch each other. Check the hole and the places of the bolts.".into()) }
        let (clear, how_c) = match next {
            Some(n) if n < edge - hole / 2. => (n, "l_c = s_b − d_h, to the next hole"),
            _ => (edge - hole / 2., "l_c = e_p − d_h / 2, to the edge"),
        };
        let (tear, press) = (1.2 * clear * t * fu, 2.4 * j.d * t * fu);
        let (most, how) = if tear < press { (tear, "F_b = 1.2·l_c·t_p·F_u, the plate tears out in front of the bolt") } else { (press, "F_b = 2.4·d·t_p·F_u, the bolt presses the hole wide") };
        let marks = [("t_p", t, L, "thickness of the thinnest plate that carries the load"), ("F_u", fu, Kind::PRESSURE, "lowest tensile strength of those plates"), ("d_h", hole, L, "diameter of the largest hole"), ("e_p", edge, L, "distance from the middle of the hole to the edge"), ("l_c", clear, L, "clear distance in front of the bolt"), ("F_b", most, Kind::FORCE, "ultimate load of the hole")];
        marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
        if let Some(n) = next {
            i.mark("s_b", n + hole, L, "distance of the nearest two bolts");
        }
        outs.push(margin("bear", "Safety factor, bearing and tear-out at the hole", most / slide, want, "n = F_b / Q, against an ultimate strength"));
        outs.push(out("bear_f", "Load at which the hole tears out or is pressed wide", most, Kind::FORCE, how));
        outs.push(out("clear", "Clear distance in front of the bolt", clear, L, how_c));
        Some(clear)
    };

    let whose = if j.placed.is_some() { format!("Bolt {} has the worst pair of tensile load and shear load.", at + 1) } else if all.len() > 1 { format!("Case {} has the worst pair of tensile load and shear load.", at + 1) } else { String::new() };
    let mut said = vec![
        format!("Bolt shear: 0.577 of the yield strength over {}, with {} for each bolt. Slip was worked out with one friction face only. {whose}", if shank { "the full area of the shank. A shank that is thinner than the thread has less" } else { "the stress area of the thread" }, PLANES[planes - 1]).trim_end().to_string(),
        "If the joint slips, these are not included: block shear and the net section of the plates, bending of the bolts, and bolts that touch their holes one after the other because the holes are larger.".to_string(),
    ];
    if clear.is_some() {
        said.insert(1, "Hole: the lower value of 1.2·l_c·t·F_u and 2.4·d·t·F_u, from AISC 360, section J3.10. It was written from memory, and no person has compared it with the book yet. Compare it before you rely on it. It is an ultimate strength: at this load the hole tears out or is pressed wide. From memory too, AISC divides it by 2 for a permitted load, so enter a limit of 2 or more unless your standard has a different one. The full shear load of a bolt was put on one plate, with the smallest thickness and the lowest tensile strength that were entered. The holes were taken as round. A long slot across the load holds less, and that is not calculated.".to_string());
    }
    if bare { said.push(slips) }
    if let Some(clear) = clear.filter(|_| j.placed.is_none() && j.many > 1.) { said.push(format!("The places of the bolts were not entered. The metal between two holes in a row along the load has to be at least the clear distance of {}.", write(clear, L))) }
    i.notes.borrow_mut().said.extend(said);
    if bare {
        // A joint that opens bends its bolts while they are sheared.
        let open = if j.opens { Some("The joint can open under the tensile load. The bolts are then bent and sheared at the same time, and that is not calculated here. Raise the preload, or check it in a different calculation and name the document.".to_string()) } else { unknown.map(|why| format!("{why} Select the class or the grade, or check it in a different calculation and name the document.")) };
        if let Some(why) = open { i.miss("shear", why) }
        let mut notes = i.notes.borrow_mut();
        for (id, name) in [("cut", "Bolt shear"), ("both", "Bolt under tension and shear"), ("bear", "Bearing and tear-out at the hole")] {
            if let Some(o) = outs.iter().find(|o| o.id == id) {
                notes.missed.push(Missed { id, name, why: format!("It was worked out: a safety factor of {}. No limit was set for it.", number(o.value)), worked: true });
            }
        }
    }
    Ok(outs)
}

/// The joint as `tired` needs it: forces in N, stresses in Pa.
pub(super) struct Joint<'a> {
    pub d: f64,
    pub area: f64,
    pub share: f64,
    /// How many times its tensile load a bolt has with prying. The loads here are without it.
    pub lever: f64,
    /// NaN when its box is empty. Read only when `unsure` is None, except to compare two directions of one load.
    pub mu: f64,
    /// Why it is not known whether the joint slips: the words for the empty box.
    pub unsure: Option<&'a str>,
    /// NaN when its box is empty.
    pub proof: f64,
    /// The largest preload, with scatter and heat, and the smallest one, also with the metal settled.
    pub high: f64,
    pub low: f64,
    pub left: f64,
    /// How far the preload moves from the coldest to the warmest.
    pub heat: f64,
    pub thread: Option<Thread>,
    /// The largest pull and the shear load of a bolt, for each load case, or for each bolt of a bracket.
    pub loads: &'a [(f64, f64)],
    /// The pull of a bolt for each load case as it was entered, below 0 when it presses. Nothing for a bracket.
    pub signed: &'a [f64],
    pub placed: Option<&'a [Placed]>,
}

/// Fatigue of the bolt, from the part of a changing pull that goes into it: σ_a = C·(P_u − P_o) / (2·A).
///
/// VDI 2230 part 1 holds that against an endurance limit that goes by the diameter alone, for 8.8 to 12.9 and 2·10⁶ cycles and more:
/// σ_ASV = 0.85·(150/d + 45) MPa for a thread that was rolled before heat treatment, and (2 − F_Sm/F_0.2min)·σ_ASV for one that was
/// rolled after it, with 0.3 ≤ F_Sm/F_0.2min < 1. The guideline was not opened. The numbers that follow from it for M8 to M16 are in
/// tests/bolt_tired.rs, worked out by hand.
///
/// For inch grades the modified Goodman line, with a preload that stays: n = S_e·(S_ut − σ_i) / (S_ut·σ_a + S_e·(σ_m − σ_i)), Shigley,
/// chapter 8, held against its example 8-5, from memory: 7.55 ksi and a factor of 2.44. S_e for grade 5 up to 1 in, 18.6 ksi, was read in
/// the slides MER419 of Union College. The one for grade 8, 23.2 ksi, is that of Shigley, table 8-17, from memory. The factor of 14.2 that
/// those slides print for their example is the distance to the proof strength, (85 − 77.06) / 0.5587, and not the Goodman line, which gives 10.4.
///
/// What it cannot call good gets a reason and no number: a joint that opens or slips in a cycle, a bolt over its proof load, bolts that
/// the method does not know.
pub(super) fn tired(i: &In, j: &Joint, want: f64) -> Result<Vec<Out>, String> {
    let by = i.pick("fat_by");
    let refuse = |why: String| {
        i.stop(&["cycles"], why.clone());
        i.miss("cycles", why);
        Ok(vec![])
    };
    // A bracket whose load reverses pulls other bolts than those that were entered, so there all the factors need this one.
    let low = match i.blank(&["fat_r"]).filter(|_| i.still() || j.placed.is_none()) {
        None => i.num("fat_r")?,
        Some(_) if i.still() => 0.,
        Some(why) => {
            i.waits(&["cycles"], "cycles", "Fatigue of the bolt", &why);
            return Ok(vec![]);
        }
    };
    if !(-1. ..=1.).contains(&low) { return Err("The smallest load of a cycle / the largest load must be from -1 to 1. Enter 0 for a load that comes and goes, and -1 for one that reverses. Enter the larger one as the load of the joint.".into()) }
    if i.still() {
        i.stop(&["cycles"], "The load type is \"Steady\", so there is no cycle to check. Select \"Cyclic\", or set \"Fatigue of the bolt\" to \"Not worked out\".".into());
        return Ok(vec![]);
    }
    // The largest and the smallest pull of each bolt in a cycle, and its shear load at the largest one. A pull below 0 presses the parts together.
    let cycles: Vec<(f64, f64)> = match j.placed {
        Some(all) => all.iter().map(|b| (j.lever * b.pull.max(low * b.pull), j.lever * b.pull.min(low * b.pull))).collect(),
        // A load that goes from one case to the next has the range of both, and one that turns from a pull to a push has the sum. The other factors
        // take every load as a pull, so the largest of them, whatever its sign, is one here too.
        None => {
            let top = j.signed.iter().copied().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.);
            let turn: f64 = if top < 0. { -1. } else { 1. };
            let ends: Vec<f64> = j.signed.iter().flat_map(|p| [turn * j.lever * p, turn * low * j.lever * p]).collect();
            vec![(ends.iter().copied().fold(f64::MIN, f64::max), ends.iter().copied().fold(f64::MAX, f64::min))]
        }
    };
    if cycles.iter().all(|c| c.0 - c.1 <= 0.) {
        if low >= 1. && cycles.iter().any(|c| c.0 != 0.) {
            return refuse("The smallest load of a cycle is the largest one, so nothing changes. Enter how far the load falls, or set the load type to \"Steady\".".into());
        }
        return refuse("There is no tensile load that changes, so the bolts were not checked for fatigue. A shear load that changes can loosen them and then break them.".into());
    }
    let most = cycles.iter().map(|c| c.0).fold(0., f64::max);
    // A bracket whose load reverses pulls the bolts that it pressed before. The other factors stand for the load as it was entered.
    if let Some(all) = j.placed.filter(|_| low < 0.) {
        let kept = j.lever * j.loads.iter().map(|l| l.0).fold(0., f64::max);
        // Which way the joint slips sooner is the same with any friction, so it is known without one too.
        let mu = if j.mu.is_nan() { 1. } else { j.mu };
        let slips = |preload: f64, turn: f64| all.iter().filter(|b| b.push > 0.).map(|b| (preload - (1. - j.share) * (turn * b.pull).max(0.)).max(0.) * mu / (turn.abs() * b.push)).fold(f64::INFINITY, f64::min);
        if most > kept * (1. + 1e-9) || slips(j.low, low) < slips(j.low, 1.) * (1. - 1e-9) {
            i.notes.borrow_mut().unknown.push((&["proof", "open", "slip", "seat", "thread", "plate", "both"], "The load reverses, and a bolt then has more than with the load that was entered. This factor is for the entered load only. Check the reversed load in a calculation of its own.".into()));
        }
        if j.unsure.is_none() && slips(j.left, low) < 1. {
            return refuse("The joint can slip when the load reverses. The bolts are then sheared and bent in each cycle, which is not worked out here.".into());
        }
    }
    if let Some(why) = j.unsure {
        i.waits(&["cycles"], "cycles", "Fatigue of the bolt", why);
        return Ok(vec![]);
    }
    if let Some(why) = i.blank(&["own_proof"]).filter(|_| j.proof.is_nan()) {
        i.waits(&["cycles"], "cycles", "Fatigue of the bolt", &why);
        return Ok(vec![]);
    }
    if j.share <= 0. { return refuse("The joint constant C is 0, so none of the load would go through the bolt. Work it out from the clamped parts, or enter the one of your joint.".into()) }
    if (1. - j.share) * most >= j.left {
        return refuse(format!("The joint can open in each cycle: a pull of {} takes the smallest preload away, after the metal has settled. The bolt then has the whole load, and it is bent. Raise the preload or lower the load.", write(most, Kind::FORCE)));
    }
    if j.loads.iter().any(|l| l.1 > 0. && (j.left - (1. - j.share) * l.0).max(0.) * j.mu < l.1) {
        return refuse("The joint can slip under the shear load, after the metal has settled. The bolts are then sheared and bent in each cycle, which is not worked out here.".into());
    }
    if j.high + j.share * most > j.proof * j.area {
        return refuse("The bolt has more than its proof load, so it yields and the stress of a cycle is not known. Lower the preload or take a stronger bolt.".into());
    }
    let grade = threads::strength(i, j.d)?;
    let part = |c: &(f64, f64)| (j.share * (c.0 - c.1) / 2. / j.area, j.share * (c.0 + c.1) / 2. / j.area);
    let held = j.high / j.area;
    // What the bolt permits, its factor for one cycle, and the words of both.
    let (limit, how, named): (f64, &'static str, &'static str) = match by {
        1 | 2 => {
            let Some(g) = grade.filter(|g| matches!(g.name, "8.8" | "10.9" | "12.9")) else {
                return refuse("The endurance limit of VDI 2230 is for bolts of class 8.8, 10.9 and 12.9. For a different bolt select the Goodman line.".into());
            };
            if j.d > 0.04 { return refuse("The endurance limit of VDI 2230 is for bolts under 40 mm.".into()) }
            // The guideline begins at M5. Under M6 the limit of M6 is taken: the formula would give more.
            let (d, z, y) = (j.d.max(6e-3), 150e3, 45e6);
            [("d_f", d, L, "nominal diameter, at least 6 mm for the endurance limit"), ("Z_d", z, Kind::LINE_LOAD, "constant of VDI 2230"), ("Y_d", y, Kind::PRESSURE, "constant of VDI 2230")].into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
            let plain = 0.85 * (z / d + y);
            match j.thread {
                Some(t) if t.fine => i.notes.borrow_mut().unknown.push((&["cycles"], "The endurance limit of VDI 2230 is for coarse threads, and a fine thread can have less. Ask the manufacturer for its value.".into())),
                None => i.notes.borrow_mut().unknown.push((&["cycles"], "The endurance limit of VDI 2230 is for metric coarse threads, and the entered thread is not known to be one. Select it in the list.".into())),
                Some(_) => {}
            }
            if by == 1 { (plain, "σ_A = 0.85·(Z_d / d_f + Y_d)", "VDI 2230, rolled before heat treatment") } else {
                // The more a bolt is tightened, the less is left of what the rolling pressed into the thread.
                let r = cycles.iter().map(|c| (held + part(c).1) / g.yields).fold(0.3, f64::max);
                i.mark("r_m", r, Kind::NUMBER, "mean bolt tension / tension at yield, at least 0.3");
                ((2. - r) * plain, "σ_A = 0.85·(2 − r_m)·(Z_d / d_f + Y_d)", "VDI 2230, rolled after heat treatment")
            }
        }
        _ => {
            let (se, su) = if by == 3 {
                match grade.map(|g| (g.name, j.d <= 1.0001 * 0.0254, g.tensile)) {
                    Some(("SAE J429 grade 5", true, su)) => (18.6 * 6.894_757_293e6, su),
                    Some(("SAE J429 grade 8", true, su)) => (23.2 * 6.894_757_293e6, su),
                    _ => return refuse("An endurance strength is listed only for SAE J429 grade 5 and 8 up to 1 in. For a different bolt select the Goodman line with an endurance strength that you enter, or VDI 2230 for class 8.8 to 12.9.".into()),
                }
            } else if let Some(why) = i.blank(&["fat_se", "fat_su"]) {
                i.waits(&["cycles"], "cycles", "Fatigue of the bolt", &why);
                return Ok(vec![]);
            } else {
                let (se, su) = (i.size("fat_se")?, i.size("fat_su")?);
                if su < j.proof { return Err("The tensile strength of the bolt cannot be lower than its proof strength.".into()) }
                if se > su / 2. { return Err("The endurance strength of the bolt is more than half of its tensile strength. Enter the alternating stress that the threaded bolt survives, and check the unit.".into()) }
                (se, su)
            };
            [("S_e", se, "endurance strength of the bolt with its thread"), ("S_ut", su, "tensile strength of the bolt")].into_iter().for_each(|(s, v, m)| i.mark(s, v, Kind::PRESSURE, m));
            (se, "S_e, the alternating stress without a mean stress", if by == 3 { "Goodman line, SAE grade" } else { "Goodman line" })
        }
    };
    let su = i.notes.borrow().marks.iter().find(|m| m.sign == "S_ut").map(|m| m.value);
    let factor = |c: &(f64, f64)| {
        let (a, m) = part(c);
        // A mean load that presses takes tension off the bolt. That is not counted as help: below 0 it would make the factor grow without end, and then negative.
        match su { Some(su) => limit * (su - held) / (su * a + limit * m.max(0.)), None => limit / a }
    };
    // A bolt whose load does not change has no factor.
    let Some((c, n)) = cycles.iter().filter(|c| c.0 > c.1).map(|c| (*c, factor(c))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return Ok(vec![]) };
    let (a, m) = part(&c);
    let how_n = match (su.is_some(), m < 0.) {
        (true, true) => "n = S_e·(S_ut − σ_i) / (S_ut·σ_a), the mean load presses and is not counted as help",
        (true, false) => "n = S_e·(S_ut − σ_i) / (S_ut·σ_a + S_e·σ_p)",
        _ => "n = σ_A / σ_a",
    };
    let marks = [("ΔP", c.0 - c.1, Kind::FORCE, "change of the tensile load per bolt in a cycle"), ("P_m", (c.0 + c.1) / 2., Kind::FORCE, "mean tensile load per bolt in a cycle"), ("σ_a", a, Kind::PRESSURE, "alternating stress in the bolt"), ("σ_p", m, Kind::PRESSURE, "mean stress from the load"), ("σ_i", held, Kind::PRESSURE, "stress from the largest preload"), ("σ_A", limit, Kind::PRESSURE, "alternating stress that the bolt permits")];
    marks.into_iter().for_each(|(s, v, k, m)| i.mark(s, v, k, m));
    let mut notes = i.notes.borrow_mut();
    notes.said.push(format!("Fatigue of the bolt, {named}: the tensile load of the worst bolt goes from {} to {}, and {} of that goes through the bolt. This is for a load along the bolt, 2 million cycles and more, and a plain bolt. Bending of the bolt, a hot-dip galvanized thread and corrosion lower the strength.", write(c.1, Kind::FORCE), write(c.0, Kind::FORCE), number(j.share)));
    if j.signed.iter().any(|p| *p < 0.) && j.signed.iter().any(|p| *p > 0.) {
        notes.said.push("One load case pulls and another one presses, so the cycle goes from one to the other. The larger one was taken as the pull. The other safety factors take each load as a pull.".into());
    }
    if i.pick("heat") == 1 {
        notes.said.push("Fatigue of the bolt: the change of temperature is in the largest preload and in the smallest one. A preload that goes up and down with the temperature is a cycle of its own, and that one was not worked out.".into());
    }
    // Its stress comes on top of that of the load, so a limit that the load alone crosses stays crossed.
    if j.heat > 0. {
        notes.unknown.push((&["cycles"], format!("The change of temperature moves the preload by {}. That is a cycle of its own, and it is not in this factor, which is for the changing load only. Check that cycle in a calculation of its own.", write(j.heat, Kind::FORCE))));
    }
    if by == 3 {
        notes.said.push(format!("The endurance strength of {} is that of the usual American table. For a metric bolt of this diameter VDI 2230 permits only {}. The two methods differ that much.", write(limit, Kind::PRESSURE), write(0.85 * (150e3 / j.d.max(6e-3) + 45e6), Kind::PRESSURE)));
    }
    notes.missed.push(Missed { id: "cycles", name: "Cyclic load (fatigue)", why: format!("It was worked out: a safety factor of {}. No limit was set for it.", number(n)), worked: true });
    Ok(vec![
        margin("cycles", "Safety factor, fatigue of the bolt", n, want, how_n),
        out("tired_a", "Alternating stress in the bolt, ±", a, Kind::PRESSURE, "σ_a = C·ΔP / (2·A)"),
        out("tired_m", "Mean stress in the bolt", held + m, Kind::PRESSURE, "σ_i + C·P_m / A"),
        out("tired_l", if su.is_some() { "Endurance strength of the bolt" } else { "Endurance limit of the bolt, ±" }, limit, Kind::PRESSURE, how),
    ])
}
