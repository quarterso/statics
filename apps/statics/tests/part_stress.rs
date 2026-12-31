//! What a page of `statics part-stress` says and refuses. The numbers themselves are held against hand sums in `stress_known.rs`.

use std::path::Path;

use statics::margins::Say;
use statics::partstress::{places, run, BENDS, STRESS};

fn page(lines: &str) -> String {
    format!("statics part stress 1\npart = example bracket\nE = 210 GPa\nnu = 0.3\nyield = 235 MPa\n{lines}\nend of the part stress\n")
}

/// The bracket of the example: an arm of 60 x 8 mm that goes 80 mm out of a wall plate of 8 mm. With the whole back of the wall plate held the arm is a cantilever:
/// I = 60 x 8^3 / 12 = 2560 mm4, the load 1000 N at 65 mm from the plate. At the load F L^3 / (3 E I) = 0.170 mm, and the free end 15 mm behind it goes
/// 15 x F L^2 / (2 E I) = 0.059 mm further: 0.229 mm. The plate gives a little at the root, and a wide arm is a little stiffer than a narrow one.
#[test]
fn an_arm_bends_as_the_hand_sum_says_and_its_stress_is_told() {
    let j = run(&page("hold = face y 0\nload = hole z 30 73: force 0 0 -1000 N\nmost deflection = 0.6 mm\nclear = 4 mm"), Path::new(".")).expect("an answer");
    let v = j.value_of(BENDS).expect("a deflection");
    assert!((0.2..0.29).contains(&v), "{v}");
    assert_eq!(j.check(BENDS).map(|c| c.say), Some(Say::Pass), "{}", j.text());
    // At the root the hand sum says 6 x 1000 x 65 / (60 x 64) = 102 MPa. The hole and the inner corner without a round add to it.
    let s = j.value_of(STRESS).expect("a stress");
    assert!((70. ..200.).contains(&s), "{}", j.text());
    assert!(j.lines.iter().any(|l| l.contains("the supports push with 0 0 1000 N")), "{:?}", j.lines);
    // A limit that is nearer than the number may still be off is no pass.
    let near = run(&page(&format!("hold = face y 0\nload = hole z 30 73: force 0 0 -1000 N\nmost deflection = {:.6} mm", v * 1.00001)), Path::new(".")).expect("an answer");
    assert_eq!(near.check(BENDS).map(|c| c.say), Some(Say::NotChecked), "{}", near.text());
}

#[test]
fn what_is_missing_is_named() {
    for (lines, why) in [
        ("load = hole z 30 73: force 0 0 -1000 N", "nothing holds the part"),
        ("hold = \nload = hole z 30 73: force 0 0 -1000 N", "nothing holds the part"),
        ("hold = face y 0", "nothing loads the part"),
        ("hold = face y 3\nload = hole z 30 73: force 0 0 -1 N", "the model has no face y 3"),
        ("hold = face y 0\nload = hole z 30 73", "a load is a place"),
        ("hold = face y 0\nload = hole z 30 73: force 0 0 0 N", "the force is 0"),
        ("hold = face y 0\nload = face y 0: force 0 0 -1 N", "held and loaded at once"),
        ("hold = face y 0\nload = at 900 0 0: force 0 0 -1 N", "there is no face at"),
        ("hold = face y 0: y\nload = hole z 30 73: force 0 0 -1000 N", "hold one more place"),
        ("hold = face y 0\nload = hole z 30 73: force 0 0 -1 N\nmaterial = Unobtainium", "is not known here"),
        ("hold = face y 0\nload = hole z 30 73: force 0 0 -1 N\nsize = 0.1 mm", "Enter a larger size"),
        ("hold = face y 0\nload = hole z 30 73: force 0 0 -1 N\nclear = 500 mm", "Enter a smaller clear"),
    ] {
        let no = run(&page(lines), Path::new("."));
        assert!(no.as_ref().is_err_and(|e| e.contains(why)), "{why}: {:?}", no.map(|j| j.text()));
    }
}

#[test]
fn the_places_of_a_part_are_named_as_they_are_written() {
    let all = places(statics::sample::WALL_BRACKET, "wall-bracket.step").expect("places");
    for w in ["face y 0", "face z 8", "hole z 30 73", "hole y 15 35"] {
        assert!(all.iter().any(|p| p.0 == w), "{w}: {all:?}");
    }
}
