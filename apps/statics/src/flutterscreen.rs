//! Row 207: screening of a wing or tail and its control surface for flutter: distance of the frequencies, and mass balance.
//!
//! About the hinge: static moment S = sum m x, inertia I = sum m x^2, product K = sum m x y, x aft of the hinge line and y out from the
//! line about which the main surface bends or rolls. A control surface that is balanced has S at 0 or under it. The limits are yours.

use quarter_units::{number, Kind};

use crate::field::{self, qty, Book};
use crate::hold::{need_ratio_in, need_ratio_pos};
use crate::job::{self, need_pos, Job};
use crate::roundout::{get, get_pos, named};
use crate::verdict::Check;

pub const HEADER: &str = "statics flutter screen 1";
pub const END: &str = "end of the flutter screen";
const KNOWN: &str = "title, bending frequency, torsion frequency, control frequency, torsion over bending min, control separation min, item, static moment max, balance ratio max, balance arm, limit source";

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "flutter screen")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let bend = need_pos(&mut b, "bending frequency", Kind::RATE)?;
    let twist = need_pos(&mut b, "torsion frequency", Kind::RATE)?;
    let control = need_pos(&mut b, "control frequency", Kind::RATE)?;
    let least = need_ratio_pos(&mut b, "torsion over bending min", "The least ratio that your rule asks for.")?;
    if least <= 1. {
        return Err("the torsion over bending min is over 1: the two frequencies have to stay apart.".into());
    }
    let apart = need_ratio_in(&mut b, "control separation min", 0.001, 10., "As in 20 %: how far the control surface stays from bending and from torsion.")?;
    let moment = Kind::MASS.times(Kind::LENGTH, 1);
    let g = b.need("static moment max", "As in 0 kg*m for a full balance.")?;
    let smax = qty("static moment max", &g, moment)?;
    let ratio = need_ratio_pos(&mut b, "balance ratio max", "The greatest K / I that your rule allows.")?;
    let g = b.need("balance arm", "How far before the hinge a balance weight can sit.")?;
    let arm = field::pos("balance arm", &g, Kind::LENGTH)?;
    let source = b.need("limit source", "Name the rule or the report that the limits are from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the limit source is empty or names nothing.", source.0));
    }
    let (mut m, mut s, mut i, mut k) = (0., 0., 0., 0.);
    let mut names: Vec<String> = vec![];
    for g in b.many("item") {
        let (name, v) = named(&g, &["mass", "aft", "out"])?;
        if names.contains(&name) {
            return Err(format!("line {}: the item \"{name}\" is there twice.", g.0));
        }
        names.push(name);
        let (one, x, y) = (get_pos(&v, "mass", &g, Kind::MASS)?, get(&v, "aft", &g, Kind::LENGTH)?, get(&v, "out", &g, Kind::LENGTH)?);
        m += one;
        s += one * x;
        i += one * x * x;
        k += one * x * y;
    }
    b.finish(KNOWN)?;
    if names.is_empty() || i <= 0. {
        return Err("the control surface needs its items: item = NAME: mass 1 kg, aft 40 mm, out 300 mm.".into());
    }
    let mut j = Job::new(format!("Flutter screening {title}"));
    j.value("control surface mass", m, "kg");
    j.value("static moment about the hinge", s, "kg·m");
    j.value("inertia about the hinge", i, "kg·m²");
    j.value("product of inertia", k, "kg·m²");
    j.value("balance ratio K / I", k / i, "");
    j.value("torsion over bending", twist / bend, "");
    j.at_least("torsion over bending", twist / bend, Some(least), "");
    for (name, f) in [("control surface apart from bending", bend), ("control surface apart from torsion", twist)] {
        j.at_least(name, (control / f - 1.).abs() * 100., Some(apart * 100.), "%");
    }
    j.checks.push(Check::with_margin("static balance", smax - s, smax.abs().max(s.abs()), "kg·m", format!("{} kg·m aft of the hinge, at most {} kg·m", number(s), number(smax))));
    j.at_most("dynamic balance", k / i, Some(ratio), "");
    if s > smax {
        j.value("balance weight for the static balance", (s - smax) / arm, "kg");
    }
    j.notes.push(format!("Limits typed from: {}. They are not compared with that source here.", source.1));
    j.notes.push("This is a screening and no clearance: a pass does not show that the aircraft is free of flutter. Speed, air loads, free play, tabs and the modes of the whole aircraft are not in it. The items are points; weigh in what they hold of their own as more items.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("flutter-screen", argv, run)
}
