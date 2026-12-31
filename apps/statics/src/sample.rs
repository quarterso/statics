//! Parts to try the app with. Made up, and nothing that flies.

/// A bracket with a drilled hole, and an assembly that has it twice on a rod, as STEP files.
pub const BRACKET: &[u8] = include_bytes!("../../../crates/solid/tests/step/bracket.step");
pub const STANDS: &[u8] = include_bytes!("../../../crates/solid/tests/step/stands.step");

/// A bracket for a wall, and the sheet of its arm. The dimensions are filled in, and the load and the material are left to the person:
/// with 1500 N and S235 the arm fails its safety factor, and with S355 it holds. Made up by us.
pub const WALL_BRACKET: &[u8] = include_bytes!("../samples/wall-bracket.step");
pub const WALL_BRACKET_SHEET: &str = include_str!("../samples/wall-bracket.check");

/// A bracket with an L for its side: four holes in its wall, one in its arm, and a round in the corner. Drawn in Statics: `samples/l-bracket.part` is its drawing. Made up by us.
pub const L_BRACKET: &[u8] = include_bytes!("../samples/l-bracket.step");
/// The page that works out its stress: held at the four screws, with a load on the arm.
pub const L_BRACKET_STRESS: &str = include_str!("../samples/pages/l-bracket.partstress");

/// A check sheet with a beam and a bolted joint.
pub const SHEET: &str = include_str!("../samples/arm.check");

/// A tolerance stack with a gap that is held against two limits, one of which fails. Made up by us, and says so.
pub const STACK: &str = include_str!("../samples/stack.check");

/// A point of a bracket, held against two safety factors: one passes, one fails, and what can break first is named. Made up by us.
pub const STRESS: &str = include_str!("../samples/stress.check");

/// Two fillet welds under a load off to one side: one limit holds, one fails, and what can break first is named. Made up by us.
pub const WELD: &str = include_str!("../samples/weld.check");

/// A wall of three layers in winter: its U-value fails a limit and its inside surface holds one, and what can break first is named. Made up by us.
pub const WALL: &str = include_str!("../samples/wall.check");

/// A gear hub pressed onto a motor shaft: the stress holds its limit and the fit slips under the torque of the limit, and what can
/// break first is named. Made up by us.
pub const PRESS: &str = include_str!("../samples/press.check");

/// A steel screw in a cover of aluminum: it carries its load with room, and the thread of the hole strips before the screw breaks.
/// Made up by us.
pub const TAP: &str = include_str!("../samples/tap.check");

/// The return spring of a latch: its coils stay apart, and its wire has less safety than was asked for. Made up by us.
pub const SPRING: &str = include_str!("../samples/spring.check");

/// A made-up bearing with a radial and an axial load, P = 0.56·3500 + 2·1000 = 3960 N and L10h = 41 936 h: its static limit holds and its life is too short.
pub const BEARING: &str = include_str!("../samples/bearing.check");

/// A steel shaft in a housing of aluminum: warm it runs free, and in the cold the gap closes. Made up by us.
pub const GAP: &str = include_str!("../samples/gap.check");

/// A drive shaft with a gear between its bearings and a pulley outside: five limits hold, and it tilts too much in one bearing. Made up by us.
pub const LINE: &str = include_str!("../samples/shaft.check");

/// An arm at its hole, bent again and again: the first cycle holds and fatigue does not. Made up by us.
pub const TIRED: &str = include_str!("../samples/fatigue.check");

/// A shelf beam with one support too many, under three load cases. Made up by us.
pub const CASES: &str = include_str!("../samples/cases.check");

/// A spring that is pulled: its body holds, and the place where the hook leaves it does not. Made up by us.
pub const PULL: &str = include_str!("../samples/extension-spring.check");
/// A spring that is twisted, on a pin. Made up by us.
pub const WIND: &str = include_str!("../samples/torsion-spring.check");

/// A bracket on four bolts, from the force on it to the plate that bends between tube and bolts: every limit holds. Made up by us.
pub const BOLTS: &str = include_str!("../samples/bracket-bolts.check");

/// One arm of the drone, cut from a 4 mm plate: two holes at the body, a place for the motor with its four screws,
/// and openings along it that make it lighter.
pub fn arm(long: f32) -> Vec<u8> {
    use quarter_solid::make::{circle, one, sheet, stl};
    use std::f32::consts::{FRAC_PI_2, PI};
    let round = |x: f32, r: f32, from: f32| (0..=32).map(move |i| { let a = from + PI * i as f32 / 32.; (x + r * a.cos(), r * a.sin()) });
    let motor = long - 14.;
    let mut edge = vec![(0., 9.), (0., -9.), (16., -9.), (30., -7.), (motor - 18., -7.)];
    edge.extend(round(motor, 14., -FRAC_PI_2));
    edge.extend([(motor - 18., 7.), (30., 7.), (16., 9.)]);
    let mut holes = vec![circle(7., -4.5, 3.2, 40), circle(7., 4.5, 3.2, 40), circle(motor, 0., 6., 48)];
    for (x, y) in [(8., 0.), (-8., 0.), (0., 8.), (0., -8.)] {
        holes.push(circle(motor + x, y, 3.2, 40));
    }
    let (from, to) = (34., motor - 22.);
    let each = (to - from) / 2.;
    for k in 0..2 {
        let (a, b) = (from + k as f32 * each + 5., from + (k + 1) as f32 * each - 5.);
        holes.push(round(b, 3.2, -FRAC_PI_2).chain(round(a, 3.2, FRAC_PI_2)).collect());
    }
    stl(&one("Arm", sheet(&edge, &holes, [0., 0., 2.], [1., 0., 0.], [0., 1., 0.], 4.)), "Arm of the sample drone")
}
