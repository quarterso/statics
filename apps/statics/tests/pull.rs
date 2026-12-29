//! Job 70: extension and torsion springs beside the compression spring, from the file to the words.
//!
//! samples/extension-spring.check, by hand. d 1.2, D 9.6, C 8, 14 coils, 8 N wound in, 30 N, G 80 and E 200 GPa.
//!   N_a = 14 + 80/200 = 14.4, k = 80 000·1.2⁴ / (8·9.6³·14.4) = 1.6276 N/mm, x = 22 / 1.6276 = 13.517 mm.
//!   Body: 8·30·9.6 / (π·1.2³) = 424.4 MPa, times K_W 1.18402 = 502.5 MPa, 0.45·1900 / 502.5 = 1.701.
//!   Hook: C_1 8, K_A = (256 − 9) / (32·7) = 1.10268, σ_A = 30·(1.10268·16·9.6 / (π·1.2³) + 4 / (π·1.2²)) = 962.5 MPa, 0.75·1900 / 962.5 = 1.4805.
//!   Side bend: C_2 4, K_B = 15/12 = 1.25, 530.5 MPa, 0.40·1900 / 530.5 = 1.4326: the weakest place.
//! samples/torsion-spring.check: d 1.5, D 12, C 8, 5.25 coils, legs of 25 mm, 300 N·mm.
//!   N_a = 5.25 + 50 / (3·π·12) = 5.6921, k = 1.5⁴·200 000 / (10.8·12·5.6921) = 1372.5 N·mm a turn, 78.69°.
//!   K_i 1.10268, σ = 1.10268·32·300 / (π·1.5³) = 998.4 MPa, 0.78·1800 / 998.4 = 1.4063.
//!   θ_c = 10.8·300·12·5.25 / (1.5⁴·200 000) = 0.2016, D' = 5.25·12 / 5.4516 = 11.556, less 1.5 and 9: 1.0562 mm.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sample::{PULL, SPRING, WIND};

#[test]
fn an_extension_spring_fails_at_its_hook_while_its_body_holds() {
    let (code, text) = check("pull", PULL);
    assert_eq!(code, 3, "{text}");
    for (what, word, v) in [("weakest place: ", "[fail]", "1.433"), ("shear in the body", "[pass]", "1.70"), (", deflection: ", "[pass]", "13.52 mm")] {
        assert!(line(&text, what).starts_with(word) && line(&text, what).contains(v), "{what}: {text}");
    }
    let j = judge(PULL, &[]);
    for (id, v) in [("active", 14.4), ("stiff", 1627.604), ("move", 13.516_8e-3), ("free", 34.8e-3), ("stress", 502.513e6), ("hook_stress", 962.508e6), ("hook", 1.480_507), ("side_stress", 530.516e6), ("side", 1.432_566), ("strength", 1.701_449)] { near(value(&j, id), v, 1e-5) }
    assert!(page(PULL).contains("The weakest place is the side bend, where the hook leaves the body"));
}

/// Shigley, example 10-6, as the slides of Philadelphia University print it: 0.035 in, 0.248 in outside, hook radii 0.106 and 0.089 in,
/// 1.19 lbf wound in, 12.17 coils, S_ut 264.7 kpsi, 5.25 lbf. Printed: 12.57 coils, 17.91 lbf/in, 0.817 in, 0.227 in, body n 1.45 with
/// K_B 1.234 (here Wahl, 1.2485: 1.436), hook 156.9 kpsi and n 1.27, side bend 78.4 kpsi and n 1.35.
#[test]
fn the_extension_spring_of_the_book() {
    let j = judge(PULL, &[("d", "0.035 in"), ("dm", "0.213 in"), ("n", "12.17"), ("fi", "1.19 lbf"), ("f", "5.25 lbf"), ("r1", "0.106 in"), ("r2", "0.089 in"), ("g", "11600 ksi"), ("e", "28700 ksi"), ("su", "264.7 ksi")]);
    let (inch, lbf) = (0.0254, 4.448_222);
    let ksi = 1000. * lbf / inch / inch;
    for (id, v, part) in [("active", 12.57, 1e-3), ("stiff", 17.91 * lbf / inch, 1e-3), ("free", 0.817 * inch, 1e-3), ("move", 0.227 * inch, 2e-3), ("start", 15.1 * ksi, 4e-3), ("hook_stress", 156.9 * ksi, 1e-3), ("hook", 1.27, 5e-3), ("side_stress", 78.4 * ksi, 4e-3), ("side", 1.35, 3e-3), ("strength", 1.45 * 1.234 / 1.2485, 3e-3)] { near(value(&j, id), v, part) }
}

#[test]
fn a_torsion_spring_with_its_angle_and_its_pin() {
    let (code, text) = check("wind", WIND);
    // Every limit holds, and what was not calculated is still open, so the sheet as a whole is not a pass.
    assert_eq!(code, 5, "{text}");
    for (what, v) in [("bending in the wire", "1.406"), ("angle of twist", "78.69"), ("clearance between", "1.056 mm")] {
        assert!(line(&text, what).starts_with("[pass]") && line(&text, what).contains(v), "{what}: {text}");
    }
    assert!(line(&text, "bends at the legs").starts_with("[not checked]"), "{text}");
    let j = judge(WIND, &[]);
    for (id, v) in [("active", 5.692_097), ("rate", 1.372_517), ("stress", 998.381e6), ("turn", 78.687_5), ("tight", 11.556_24e-3)] { near(value(&j, id), v, 1e-5) }
}

/// Shigley, example 10-8 in the same slides: 0.072 in, D 0.5218 in, 4.25 coils, legs of 1 in, S_ut 294.4 kpsi, pin 0.4 in. At 7.546 lbf·in
/// (0.85258 N·m) the wire is at its yield strength of 229.6 kpsi. Printed: 4.657 coils, 29.18 lbf·in a turn, 93.24°, D' 0.494 in, 0.022 in.
#[test]
fn the_torsion_spring_of_the_book() {
    let j = judge(WIND, &[("d", "0.072 in"), ("dm", "0.5218 in"), ("n", "4.25"), ("l1", "1 in"), ("l2", "1 in"), ("m", "0.852583 N·m"), ("e", "28500 ksi"), ("su", "294.4 ksi"), ("pin", "0.4 in")]);
    for (id, v, part) in [("active", 4.657, 1e-3), ("rate", 29.18 * 0.112_984_8, 1e-3), ("turn", 93.24, 2e-3), ("tight", 0.494 * 0.0254, 1e-3), ("clear", 0.022_35 * 0.0254, 2e-3), ("strength", 1., 1e-3)] { near(value(&j, id), v, part) }
}

#[test]
fn what_is_not_known_of_a_spring_is_said() {
    // Without the side bend the weakest place is not known: no pass, but a hook that fails already stays failed.
    not(&judge(PULL, &[("r2", ""), ("limit weak", "1.2")]), "Safety factor, weakest place", "was not entered");
    assert_eq!(of(&judge(PULL, &[("r2", ""), ("limit weak", "1.6")]), "Safety factor, weakest place").answer, Answer::Crossed);
    not(&judge(PULL, &[("r2", ""), ("limit side", "1.2")]), "Safety factor, shear where", "radius of the side bend");
    // Only the body has a limit: the hook is named with its factor.
    not(&judge(PULL, &[("limit weak", "")]), "Stress in the hook", "1.433");
    for k in ["su", "wire"] {
        let j = judge(PULL, &[(k, if k == "su" { "" } else { "Not stated" })]);
        not(&j, "Safety factor, weakest place", "the kind of the wire");
        not(&j, "Safety factor, shear in the body", "the kind of the wire");
    }
    // 10 N wound in are 141.5 MPa, over the 122.0 of this index: the body gets the 0.40 of the hook. 0.40·1900 / 502.5 = 1.5124.
    near(value(&judge(PULL, &[("fi", "10 N")]), "strength"), 1.512_399, 1e-5);
    // A load under the wound-in tension opens nothing, and the wire still holds that tension.
    let j = judge(PULL, &[("f", "5 N")]);
    assert_eq!(value(&j, "move"), 0.);
    near(value(&j, "stress"), 502.513e6 * 8. / 30., 1e-5);
    not(&judge(PULL, &[("dm", "4 mm"), ("r1", ""), ("r2", "")]), "Deflection", "Under 4");
    not(&judge(WIND, &[("way", "Opens them")]), "Safety factor, bending", "opens the coils");
    not(&judge(WIND, &[("way", "Not stated")]), "Safety factor, bending", "Select whether");
    not(&judge(WIND, &[("pin", "")]), "Clearance", "diameter of the pin");
    not(&judge(WIND, &[("limit clear", "")]), "Coils closing on the pin", "No limit was set");
    // 10.2 mm of pin: 11.556 − 1.5 − 10.2 is less than nothing.
    let j = judge(WIND, &[("pin", "10.2 mm")]);
    assert_eq!(of(&j, "Clearance").answer, Answer::Crossed);
    not(&j, "Safety factor, bending", "close on the pin");
}

#[test]
fn what_cannot_be_a_spring_is_refused() {
    for (k, v, says) in [("d", "", "Wire diameter"), ("fi", "", "Initial tension"), ("f", "", "Largest load"), ("fi", "-1 N", "less than 0"), ("dm", "1 mm", "larger than the wire"), ("r2", "0.5 mm", "half the wire"), ("e", "80 GPa", "higher than the shear modulus"), ("su", "2000 GPa", "Check both units"), ("f", "NaN", "Largest load")] { refused(&judge(PULL, &[(k, v)]), says) }
    for (k, v, says) in [("m", "", "Largest moment"), ("l1", "", "First leg"), ("l2", "-1 mm", "less than 0"), ("pin", "10.5 mm", "does not fit"), ("su", "1800 GPa", "Check both units")] { refused(&judge(WIND, &[(k, v)]), says) }
    let (code, text) = check("pull-open", &with(PULL, &[("fi", "")]));
    assert!(code == 5 && !text.contains("[pass]"), "{code}: {text}");
    // The compression spring stays what it was.
    assert_ne!(judge(SPRING, &[]).outs.len(), 0);
}
