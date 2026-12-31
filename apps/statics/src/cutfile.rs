//! The outline of a flat part at 1:1, as a DXF for a laser, a water jet or a router: lines, whole circles and arcs on the layer CUT, in mm, with nothing else.
//!
//! A part is flat here when it has the same outline all the way through its thickness: every face is one of its two sides, or stands square to them. A pocket, a
//! countersink or a chamfer has another outline at the top than at the bottom, and then there is no file, with the reason.

use std::f64::consts::TAU;

use quarter_solid::Hole;

use crate::faces::{axis_of, others, Face, Found};
use crate::facets::{Part, V};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Line([f64; 2], [f64; 2]),
    /// Middle, radius.
    Circle([f64; 2], f64),
    /// Middle, radius, and from where to where in degrees, counter-clockwise.
    Arc([f64; 2], f64, f64, f64),
}

#[derive(Clone, Debug)]
pub struct Outline {
    /// The axis square to the part, and how thick it is.
    pub axis: usize,
    pub thick: f64,
    /// Wide and high, in mm.
    pub size: [f64; 2],
    pub cuts: Vec<Cut>,
}

const AXES: [&str; 3] = ["x", "y", "z"];

/// Why the part is not flat along this axis, or its faces that stand square to its sides.
fn walls<'a>(p: &Part, found: &'a [Found], holes: &[Hole], axis: usize) -> Result<Vec<&'a Found>, String> {
    let (lo, hi) = (f64::from(p.shape.low[axis]), f64::from(p.shape.high[axis]));
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    // A wall goes from one side to the other.
    let whole = |f: &Found| {
        let (a, b) = f.tri.iter().flat_map(|i| p.tri[*i]).map(|q| q[axis]).fold((f64::MAX, f64::MIN), |m, z| (m.0.min(z), m.1.max(z)));
        near(a, lo) && near(b, hi)
    };
    let mut out = vec![];
    for f in found {
        let say = |what: String| Err(format!("{what}, so its outline is not the same all the way through {}.", AXES[axis]));
        match &f.face {
            Face::Flat { axis: a, place } if *a == axis => {
                if !near(*place, lo) && !near(*place, hi) {
                    return say(format!("the part has a step at {} {}", AXES[axis], crate::partdrawing::size(place - lo)));
                }
                continue;
            }
            Face::Hole(h) => {
                let Some(h) = holes.get(*h) else { continue };
                if axis_of(h.along) != Some(axis) || !near(h.long, hi - lo) {
                    return say(format!("the hole \u{d8}{} does not go straight through", crate::partdrawing::size(h.across)));
                }
            }
            Face::Flat { .. } => {}
            Face::Slant { look, .. } if *look == axis => {}
            Face::Round { axis: a, .. } if *a == axis => {}
            _ => return say("the part has a face that leans, such as a chamfer, or a round along its edge".into()),
        }
        if !whole(f) {
            return say("a face does not go from one side to the other".into());
        }
        out.push(f);
    }
    Ok(out)
}

/// The outline of a flat part, square to its least thickness. A long profile has an outline too, but nobody cuts that out of a plate as thick as it is long.
pub fn outline(p: &Part, found: &[Found], holes: &[Hole]) -> Result<Outline, String> {
    let thick = |a: usize| f64::from(p.shape.high[a]) - f64::from(p.shape.low[a]);
    let least = thick(0).min(thick(1)).min(thick(2));
    let axes: Vec<usize> = [2, 1, 0].into_iter().filter(|a| thick(*a) - least < 0.01).collect();
    let all: Vec<(usize, Result<Vec<&Found>, String>)> = axes.into_iter().map(|a| (a, walls(p, found, holes, a))).collect();
    let why = all.iter().find_map(|a| a.1.as_ref().err().cloned()).unwrap_or_default();
    let Some((axis, faces)) = all.into_iter().find_map(|(a, f)| f.ok().map(|f| (a, f))) else { return Err(why) };
    let (u, w) = others(axis);
    let lo: V = p.shape.low.map(f64::from);
    let flat = |q: V| [q[u] - lo[u], q[w] - lo[w]];
    let mut cuts = vec![];
    for f in faces {
        match &f.face {
            Face::Hole(h) => cuts.extend(holes.get(*h).map(|h| Cut::Circle(flat(h.at), h.across / 2.))),
            Face::Round { at, across, .. } => cuts.push(bend(f.tri.iter().flat_map(|i| p.tri[*i]).map(flat), flat(*at), across / 2.)),
            _ => cuts.extend(straight(f.tri.iter().flat_map(|i| p.tri[*i]).map(flat).collect())),
        }
    }
    closed(&cuts)?;
    Ok(Outline { axis, thick: thick(axis), size: [thick(u), thick(w)], cuts })
}

/// From the first to the last of points that lie on one line.
fn straight(points: Vec<[f64; 2]>) -> Option<Cut> {
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let one = *points.first()?;
    let a = points.iter().copied().max_by(|p, q| far(one, *p).total_cmp(&far(one, *q)))?;
    let b = points.iter().copied().max_by(|p, q| far(a, *p).total_cmp(&far(a, *q)))?;
    (far(a, b) > 1e-6).then_some(Cut::Line(a, b))
}

/// The round through these points: all but the largest gap between them, or the whole circle when no gap is larger than an eighth of it.
fn bend(points: impl Iterator<Item = [f64; 2]>, middle: [f64; 2], r: f64) -> Cut {
    let mut at: Vec<f64> = points.map(|p| (p[1] - middle[1]).atan2(p[0] - middle[0]).rem_euclid(TAU)).collect();
    at.sort_by(f64::total_cmp);
    let n = at.len();
    let gap = |i: usize| if i + 1 < n { at[i + 1] - at[i] } else { at[0] + TAU - at[n - 1] };
    let Some(widest) = (0..n).max_by(|a, b| gap(*a).total_cmp(&gap(*b))) else { return Cut::Circle(middle, r) };
    if gap(widest) < TAU / 8. {
        return Cut::Circle(middle, r);
    }
    Cut::Arc(middle, r, at[(widest + 1) % n].to_degrees(), at[widest].to_degrees())
}

fn ends(c: &Cut) -> Vec<[f64; 2]> {
    match *c {
        Cut::Line(a, b) => vec![a, b],
        Cut::Circle(..) => vec![],
        Cut::Arc(m, r, a, b) => [a, b].map(|t| [m[0] + r * t.to_radians().cos(), m[1] + r * t.to_radians().sin()]).to_vec(),
    }
}

/// Every end has to meet exactly one other end, or a tool would leave the part hanging or cut into it.
fn closed(cuts: &[Cut]) -> Result<(), String> {
    let all: Vec<[f64; 2]> = cuts.iter().flat_map(ends).collect();
    if cuts.is_empty() {
        return Err("the part has no outline.".into());
    }
    match all.iter().enumerate().find(|(i, a)| all.iter().enumerate().filter(|(k, b)| k != i && (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01).count() != 1) {
        Some((_, a)) => Err(format!("the outline is not closed at {}, {} mm, so no file was made.", crate::partdrawing::size(a[0]), crate::partdrawing::size(a[1]))),
        None => Ok(()),
    }
}

impl Outline {
    /// What is said of the file: the thickness is not in it.
    pub fn about(&self) -> String {
        let round = self.cuts.iter().filter(|c| matches!(c, Cut::Circle(..))).count();
        format!("1:1 in mm, {} x {} mm, {} thick, {round} {}", crate::partdrawing::size(self.size[0]), crate::partdrawing::size(self.size[1]), crate::partdrawing::size(self.thick), if round == 1 { "circle" } else { "circles" })
    }

    pub fn dxf(&self) -> String {
        let mut o = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n1\n0\nLAYER\n2\nCUT\n70\n0\n62\n7\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
        for c in &self.cuts {
            o += &match *c {
                Cut::Line(a, b) => format!("0\nLINE\n8\nCUT\n10\n{:.4}\n20\n{:.4}\n11\n{:.4}\n21\n{:.4}\n", a[0], a[1], b[0], b[1]),
                Cut::Circle(m, r) => format!("0\nCIRCLE\n8\nCUT\n10\n{:.4}\n20\n{:.4}\n40\n{r:.4}\n", m[0], m[1]),
                Cut::Arc(m, r, a, b) => format!("0\nARC\n8\nCUT\n10\n{:.4}\n20\n{:.4}\n40\n{r:.4}\n50\n{a:.6}\n51\n{b:.6}\n", m[0], m[1]),
            };
        }
        o + "0\nENDSEC\n0\nEOF\n"
    }
}
