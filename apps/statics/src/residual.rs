//! Row 191: the residual strength of a cracked plate against limit load. Toughness and yielding are judged together on the
//! failure assessment diagram of the strip yield model (Dugdale): K / Kc is at most L / sqrt(8 / pi^2 ln sec(pi L / 2)), with L the
//! stress over the stress at which the section that is left yields. Taken one at a time they give too much where both are near.
//! It follows from the opening of Dugdale's crack, 8 Y a / (pi E) ln sec(pi s / 2Y), set equal to K^2 / (E Y): plane stress, no hardening,
//! a through crack in a wide sheet. For a plate of a width, yield is replaced by the stress of full plasticity, which is the usual step.
//!
//! Section that is left: a wide plate has all of it; a centre crack 1 - 2a / W; an edge crack bends its ligament b = W - a, whose
//! full plastic state with free ends is n^2 + 2 n a / b = 1, n the mean ligament stress over yield. K is as in `crack`.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::crack::{a_max, beta, kval, Case};
use crate::field::{self, Book};
use crate::hold::need_factor;
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics residual strength 1";
pub const END: &str = "end of the residual strength";
const KNOWN: &str = "title, case, width, crack size, toughness, toughness source, yield strength, limit stress, safety factor";

pub struct Plate {
    pub case: Case,
    pub w: f64,
    /// MPa sqrt(m) and MPa.
    pub kc: f64,
    pub yields: f64,
}

impl Plate {
    /// The gross stress over yield at which the section that is left yields all through.
    pub fn left(&self, a: f64) -> f64 {
        match self.case {
            Case::Wide => 1.,
            Case::Centre => 1. - 2. * a / self.w,
            Case::Edge => {
                let b = self.w - a;
                let r = a / b;
                ((r * r + 1.).sqrt() - r) * b / self.w
            }
        }
    }

    pub fn by_toughness(&self, a: f64) -> f64 {
        self.kc / (beta(self.case, self.w, a) * (PI * a).sqrt())
    }

    pub fn strength(&self, a: f64) -> f64 {
        let (yields, tough) = (self.left(a) * self.yields, self.by_toughness(a));
        let curve = |l: f64| if l < 1e-4 { 1. } else { l / (8. / (PI * PI) * (1. / (PI * l / 2.).cos()).ln()).sqrt() };
        let (mut lo, mut hi) = (0., yields);
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if m / tough < curve(m / yields) { lo = m } else { hi = m }
        }
        lo
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "residual strength")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("case", "Say wide plate, centre crack or edge crack.")?;
    let case = match g.1.to_lowercase().as_str() {
        "wide plate" => Case::Wide,
        "centre crack" | "center crack" => Case::Centre,
        "edge crack" => Case::Edge,
        o => return Err(format!("line {}: the case \"{o}\" is not known. It is wide plate, centre crack or edge crack.", g.0)),
    };
    let w = match (opt_pos(&mut b, "width", Kind::LENGTH)?, case) {
        (None, Case::Wide) => 1.,
        (Some(_), Case::Wide) => return Err("a wide plate has no width: use centre crack or edge crack.".into()),
        (Some(w), _) => w,
        (None, _) => return Err("the line \"width\" is missing.".into()),
    };
    let a = need_pos(&mut b, "crack size", Kind::LENGTH)?;
    let g = b.need("toughness", "The fracture toughness of your thickness, as in 60 MPa*sqrt(m).")?;
    let kc = kval("toughness", &g)?;
    let source = b.need("toughness source", "Name where the toughness is from, with its thickness.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the toughness source is empty or names nothing.", source.0));
    }
    let yields = need_pos(&mut b, "yield strength", Kind::PRESSURE)? / 1e6;
    let limit = need_pos(&mut b, "limit stress", Kind::PRESSURE)? / 1e6;
    let fs = need_factor(&mut b, "safety factor")?;
    b.finish(KNOWN)?;

    let p = Plate { case, w, kc, yields };
    let far = a_max(case, w);
    let need = limit * fs;
    let mut j = Job::new(format!("Residual strength {title}"));
    let name = "residual strength at limit load";
    if a > far {
        j.checks.push(Check::not_checked(name, format!("the crack of {} mm is past {} mm, where the stress intensity used here ends.", number(a * 1e3), number(far * 1e3))));
    } else {
        let s = p.strength(a);
        j.value("strength by toughness alone", p.by_toughness(a), "MPa");
        j.value("strength by yielding alone", p.left(a) * yields, "MPa");
        j.value("residual strength", s, "MPa");
        j.checks.push(Check::with_margin(name, s / need - 1., 1., "MS", format!("{} MPa x factor {} on the gross section, {} MPa carried", number(limit), number(fs), number(s))));
    }
    // The strength falls as the crack grows, and is never over the one by toughness alone.
    let top = if far.is_finite() { far } else { (kc / need).powi(2) / PI };
    if p.strength(top) >= need {
        j.notes.push(format!("The limit load is still carried at {} mm, where the stress intensity used here ends.", number(top * 1e3)));
    } else if need < yields {
        let (mut lo, mut hi) = (0., top);
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if p.strength(m) >= need { lo = m } else { hi = m }
        }
        j.value("largest crack that carries the limit load", lo * 1e3, "mm");
    }
    j.notes.push(format!("Toughness typed from: {}. It is not compared with that source here.", source.1));
    j.notes.push("The crack size is half the length of a centre crack and the whole depth of an edge crack. One flat plate in tension with free ends. Stiffeners, bulging of a curved skin, several cracks and slow tearing are not in this calculation.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("residual", argv, run)
}
