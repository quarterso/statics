//! The hand sums against references that do not come from Statics: tables that were published, and calculations that
//! go another way (a beam cut into pieces and solved, a plate and a tube from their equations, a section in small squares).
//!
//! Six of them showed numbers that Statics got wrong until 15 December 2026, and stood here switched off. None may be
//! switched off again: a sum that is known to be wrong is repaired or refused.

use std::f64::consts::PI;

use statics::sums::{run, start, Field, Out, MATERIALS, SUMS, THREADS};

fn of(id: &str, given: &[(&str, &str)]) -> Vec<Out> {
    let s = SUMS.iter().find(|s| s.id == id).unwrap();
    run(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default())).unwrap()
}

#[track_caller]
fn get(v: &[Out], name: &str) -> f64 {
    v.iter().find(|o| o.id == name).unwrap_or_else(|| panic!("{name} is not in {:?}", v.iter().map(|o| &o.id).collect::<Vec<_>>())).value
}

#[track_caller]
fn near(what: &str, ours: f64, want: f64, part: f64) {
    assert!((ours - want).abs() <= want.abs() * part, "{what}: Statics has {ours}, the reference {want}, apart by {:.2} %", (ours / want - 1.) * 100.);
}

fn material(name: &str) -> String {
    MATERIALS.iter().position(|m| m.name.starts_with(name)).unwrap().to_string()
}

/// Gauss, with the largest number of a column first.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs())).unwrap();
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            if f != 0. {
                for k in c..n {
                    let v = a[c][k];
                    a[r][k] -= f * v;
                }
                b[r] -= f * b[c];
            }
        }
    }
    for r in (0..n).rev() {
        let known: f64 = (r + 1..n).map(|k| a[r][k] * b[k]).sum();
        b[r] = (b[r] - known) / a[r][r];
    }
    b
}

/// What holds a beam at a joint: it cannot sink, or it cannot sink or turn.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Rests,
    Fast,
}

struct Beam {
    /// How far each joint sinks.
    sinks: Vec<f64>,
    /// What the support at each joint pushes up with.
    up: Vec<f64>,
    /// The moment at each joint: more than 0 when it sags, less when it is bent over a support.
    moment: Vec<f64>,
}

/// A beam of any number of supports and loads, cut into equal pieces and solved as one system (the direct stiffness
/// method). Its joints are exact for a slender beam, whatever the number of pieces.
fn beam(ei: f64, l: f64, pieces: usize, held: &[(usize, Held)], push: &[(usize, f64)], along: &dyn Fn(usize) -> f64) -> Beam {
    let (h, n) = (l / pieces as f64, 2 * (pieces + 1));
    let k = [[12., 6. * h, -12., 6. * h], [6. * h, 4. * h * h, -6. * h, 2. * h * h], [-12., -6. * h, 12., -6. * h], [6. * h, 2. * h * h, -6. * h, 4. * h * h]].map(|r| r.map(|v| v * ei / h.powi(3)));
    let load = |e: usize| [along(e) * h / 2., along(e) * h * h / 12., along(e) * h / 2., -along(e) * h * h / 12.];
    let (mut a, mut b) = (vec![vec![0.; n]; n], vec![0.; n]);
    for e in 0..pieces {
        let f = load(e);
        for r in 0..4 {
            b[2 * e + r] += f[r];
            for c in 0..4 {
                a[2 * e + r][2 * e + c] += k[r][c];
            }
        }
    }
    push.iter().for_each(|(at, f)| b[2 * at] += f);
    let (whole, loads) = (a.clone(), b.clone());
    for (at, how) in held {
        for d in if *how == Held::Fast { vec![2 * at, 2 * at + 1] } else { vec![2 * at] } {
            a[d] = vec![0.; n];
            a[d][d] = ei / h.powi(3);
            b[d] = 0.;
        }
    }
    let u = solve(a, b);
    let end = |e: usize, r: usize| (0..4).map(|c| k[r][c] * u[2 * e + c]).sum::<f64>() - load(e)[r];
    Beam {
        sinks: (0..=pieces).map(|i| u[2 * i]).collect(),
        up: (0..=pieces).map(|i| loads[2 * i] - (0..n).map(|c| whole[2 * i][c] * u[c]).sum::<f64>()).collect(),
        moment: (0..=pieces).map(|i| if i < pieces { end(i, 1) } else { -end(pieces - 1, 3) }).collect(),
    }
}

/// The calculation above against tables that were published: AISC Steel Construction Manual, table 3-23, and the same
/// numbers in Roark. It is also the reference for a beam with several supports, which Statics does not have yet.
#[test]
fn the_reference_for_beams_gives_the_published_numbers_for_several_supports() {
    use Held::{Fast, Rests};
    let most = |v: &[f64]| v.iter().fold(0_f64, |a, b| a.max(b.abs()));
    // Two equal spans, loaded all along: 3/8, 5/4 and 3/8 of w·l, and w·l²/8 over the middle support. It sinks w·l⁴/185.
    let b = beam(1., 2., 80, &[(0, Rests), (40, Rests), (80, Rests)], &[], &|_| 1.);
    near("end", b.up[0], 0.375, 1e-6);
    near("middle", b.up[40], 1.25, 1e-6);
    near("over the support", b.moment[40], -0.125, 1e-6);
    near("in the span", b.moment.iter().cloned().fold(0., f64::max), 9. / 128., 1e-3);
    near("sinks", most(&b.sinks), 1. / 185., 4e-3);
    // Three equal spans: 0.4, 1.1, 1.1, 0.4. Moments 0.100 over the supports, 0.080 and 0.025 in the spans.
    let b = beam(1., 3., 60, &[(0, Rests), (20, Rests), (40, Rests), (60, Rests)], &[], &|_| 1.);
    [(0, 0.4), (20, 1.1), (40, 1.1), (60, 0.4)].iter().for_each(|(at, want)| near("three spans", b.up[*at], *want, 1e-6));
    near("over the support", b.moment[20], -0.1, 1e-6);
    near("in the end span", b.moment[8], 0.08, 1e-6);
    near("in the middle span", b.moment[30], 0.025, 1e-6);
    // Two equal spans, a load in the middle of the first: 13/32, 22/32 and −3/32 of P, and 3/32 of P·l over the support.
    let b = beam(1., 2., 40, &[(0, Rests), (20, Rests), (40, Rests)], &[(10, 1.)], &|_| 0.);
    [(0, 13. / 32.), (20, 22. / 32.), (40, -3. / 32.)].iter().for_each(|(at, want)| near("one span loaded", b.up[*at], *want, 1e-6));
    near("over the support", b.moment[20], -3. / 32., 1e-6);
    near("under the load", b.moment[10], 13. / 64., 1e-6);
    // Held fast at one end and resting at the other, loaded all along: 5/8 and 3/8 of w·l, w·l²/8 at the wall, w·l⁴/185.
    let b = beam(1., 1., 80, &[(0, Fast), (80, Rests)], &[], &|_| 1.);
    near("wall", b.up[0], 0.625, 1e-6);
    near("wall", b.moment[0], -0.125, 1e-6);
    near("sinks", most(&b.sinks), 1. / 185., 4e-3);
    // An end that reaches out by a: P·a at the support, and the far support is pulled up with P·a/l.
    let b = beam(1., 1.5, 30, &[(0, Rests), (20, Rests)], &[(30, 1.)], &|_| 0.);
    near("far support", b.up[0], -0.5, 1e-6);
    near("over the support", b.moment[20], -0.5, 1e-6);
    near("the end sinks", b.sinks[30], 0.25 * 1.5 / 3., 1e-6);
}

#[test]
fn the_five_beams_of_statics_bend_as_the_reference_says() {
    use Held::{Fast, Rests};
    let (l, f, n) = (0.8, 120., 40);
    for name in ["Aluminum 6061-T6", "Steel S235", "Stainless steel 304"] {
        let e = MATERIALS.iter().find(|m| m.name.starts_with(name)).unwrap().e;
        let ei = e * 0.030 * 0.012_f64.powi(3) / 12.;
        let all = |_: usize| f / l;
        let none = |_: usize| 0.;
        let found = [
            beam(ei, l, n, &[(0, Fast)], &[(n, f)], &none),
            beam(ei, l, n, &[(0, Fast)], &[], &all),
            beam(ei, l, n, &[(0, Rests), (n, Rests)], &[(n / 2, f)], &none),
            beam(ei, l, n, &[(0, Rests), (n, Rests)], &[], &all),
            beam(ei, l, n, &[(0, Fast), (n, Fast)], &[(n / 2, f)], &none),
        ];
        for (how, b) in found.iter().enumerate() {
            let v = of("beam", &[("how", &how.to_string()), ("l", "800 mm"), ("f", "120 N"), ("section", "0"), ("b", "30 mm"), ("h", "12 mm"), ("material", &material(name))]);
            let most = |v: &[f64]| v.iter().fold(0_f64, |a, b| a.max(b.abs()));
            near("bend", get(&v, "bend"), most(&b.sinks), 1e-6);
            near("moment", get(&v, "moment"), most(&b.moment), 1e-6);
            near("stress", get(&v, "stress"), most(&b.moment) * 0.006 * 12. / (0.030 * 0.012_f64.powi(3)), 1e-6);
        }
    }
}

/// The smallest x above `from` where f changes its sign.
fn root(from: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = (from, from + 1e-3);
    while f(a) * f(b) > 0. {
        (a, b) = (b, b + 1e-3);
    }
    for _ in 0..80 {
        let m = (a + b) / 2.;
        if f(a) * f(m) > 0. { a = m } else { b = m }
    }
    (a + b) / 2.
}

/// The ways a slender bar swings follow from cos x · cosh x = −1 for one held end, sin x = 0 for two supports and
/// cos x · cosh x = 1 for two held ends (Timoshenko, Vibration Problems in Engineering; Blevins, table 8-1).
#[test]
fn a_beam_shakes_at_the_speed_its_equation_gives() {
    let x = [root(1., &|x: f64| x.cos() * x.cosh() + 1.), PI, root(1., &|x: f64| x.cos() * x.cosh() - 1.)];
    near("one end held", x[0], 1.8751, 1e-4);
    near("both ends held", x[2], 4.7300, 1e-4);
    let (e, rho) = (210e9_f64, 7850.);
    for (how, x) in [(0, x[0]), (1, x[0]), (2, x[1]), (3, x[1]), (4, x[2])] {
        let v = of("beam", &[("how", &how.to_string()), ("l", "1 m"), ("section", "1"), ("d", "20 mm"), ("material", &material("Steel S235"))]);
        // √(I/A) of a round bar is d/4.
        near("shakes", get(&v, "freq"), x * x / (2. * PI) * (e / rho).sqrt() * 0.005, 5e-4);
    }
}

/// Area and second moments of a section about its middle, over both sides, in squares of 0.05 mm.
fn squares(b: f64, h: f64, filled: &dyn Fn(f64, f64) -> bool) -> (f64, f64, f64) {
    let side = 0.05;
    let (across, up) = ((b / side).round() as usize, (h / side).round() as usize);
    let (mut a, mut strong, mut weak) = (0., 0., 0.);
    for i in 0..across {
        for j in 0..up {
            let (x, y) = ((i as f64 + 0.5) * side - b / 2., (j as f64 + 0.5) * side - h / 2.);
            if filled(x, y) {
                a += 1.;
                strong += y * y;
                weak += x * x;
            }
        }
    }
    (a * side * side, strong * side * side, weak * side * side)
}

const IPE100: [(&str, &str); 5] = [("section", "4"), ("b", "55 mm"), ("h", "100 mm"), ("t", "5.7 mm"), ("w", "4.1 mm")];

fn ipe100(x: f64, y: f64) -> bool {
    y.abs() > 44.3 || x.abs() < 2.05
}

#[test]
fn the_five_sections_have_the_area_and_stiffness_of_their_squares() {
    let check = |given: &[(&str, &str)], (a, i, _): (f64, f64, f64)| {
        let mut g = given.to_vec();
        g.extend([("l", "1 m"), ("material", "3")]);
        let v = of("beam", &g);
        near("area", get(&v, "mass") / 7850. * 1e6, a, 3e-3);
        near("second moment", get(&v, "inertia") * 1e12, i, 3e-3);
    };
    check(&[("section", "0"), ("b", "30"), ("h", "12")], squares(30., 12., &|_, _| true));
    check(&[("section", "1"), ("d", "24")], squares(24., 24., &|x, y| x.hypot(y) < 12.));
    check(&[("section", "2"), ("d", "24"), ("t", "3")], squares(24., 24., &|x, y| (9. ..12.).contains(&x.hypot(y))));
    check(&[("section", "3"), ("b", "40"), ("h", "60"), ("t", "4")], squares(40., 60., &|x, y| x.abs() > 16. || y.abs() > 26.));
    check(&IPE100, squares(55., 100., &ipe100));
    // EN 10365, IPE 100: 10.3 cm² and 171 cm⁴, with the round corners that Statics does not have. They are 5 %.
    let mut g = IPE100.to_vec();
    g.push(("l", "1 m"));
    let i = get(&of("beam", &g), "inertia") * 1e8;
    assert!((162. ..171.).contains(&i), "{i}");
}

/// Theory gives the length that a column counts from its equation: x = π for ends that turn, tan x = x for one end held and
/// the other turning, x = π/2 for a free end, x = 2π for both held (Timoshenko, Theory of Elastic Stability). Statics designs
/// with the longer lengths of the AISC Commentary (tests/column_design_k.rs), so it stands at (theory's K / design's K)² of
/// that load: 1, (2/2.1)² = 0.907, (0.699/0.8)² = 0.764 and (0.5/0.65)² = 0.592. Until 21 December 2026 it was all of it.
#[test]
fn a_round_column_buckles_below_what_its_equation_says() {
    let held_and_turning = root(4., &|x: f64| x.sin() - x * x.cos());
    near("tan x = x", held_and_turning, 4.4934, 1e-4);
    // S235 has 225 MPa over 16 to 40 mm.
    let (e, s, d) = (210e9, 225e6, 0.02_f64);
    let (a, i) = (PI * d * d / 4., PI * d.powi(4) / 64.);
    for (ends, x, part) in [(0, PI, 1.), (1, PI / 2., 0.907), (2, held_and_turning, 0.7638), (3, 2. * PI, 0.5917)] {
        let v = of("column", &[("ends", &ends.to_string()), ("l", "2 m"), ("section", "1"), ("d", "20 mm"), ("material", "3")]);
        near("buckles at", get(&v, "load"), x * x * e * i / 4. * part, 6e-4);
    }
    // Where a short one becomes a long one, at half the yield stress, the two rules meet (Shigley, 4-13: √(2π²E/S)).
    let bound = PI * (2. * e / s).sqrt();
    let at = |slender: f64| get(&of("column", &[("l", &format!("{} m", slender * d / 4.)), ("section", "1"), ("d", "20 mm"), ("material", "3")]), "load");
    near("just short", at(bound * 0.9999), s / 2. * a, 1e-3);
    near("just long", at(bound * 1.0001), s / 2. * a, 1e-3);
    near("a stub", at(1.), s * a, 1e-4);
}

/// IPE 100 of S235, 3 m, both ends turn. EN 10365 gives 15.9 cm⁴ over its weak side, so π²·E·I/L² = 36.6 kN.
#[test]
fn an_i_beam_buckles_over_its_weak_side() {
    let (_, _, weak) = squares(55., 100., &ipe100);
    near("the weak side of EN 10365", weak, 15.9e4, 0.01);
    let mut g = IPE100.to_vec();
    g.extend([("l", "3 m"), ("material", "3"), ("ends", "0")]);
    near("IPE 100", get(&of("column", &g), "load"), PI * PI * 210e3 * weak / 9e6, 0.01);
    let (_, _, weak) = squares(20., 60., &|x, y| x.abs() > 8. || y.abs() > 28.);
    let v = of("column", &[("section", "3"), ("b", "20"), ("h", "60"), ("t", "2"), ("l", "3 m"), ("material", "3")]);
    near("box 60 x 20 x 2", get(&v, "load"), PI * PI * 210e3 * weak / 9e6, 0.01);
}

/// Beer, Johnston, DeWolf, Mazurek, Mechanics of Materials, the first examples of the chapter on torsion: a hollow
/// shaft 60/40 mm, 1.5 m long, G = 77 GPa. 120 MPa is reached at 4.08 kN·m, with 80 MPa at the bore. A twist of 2°
/// needs 1.829 kN·m.
#[test]
fn a_hollow_shaft_from_a_textbook() {
    let steel = material("Steel S235");
    let of_torque = |t: &str| of("shaft", &[("d", "60 mm"), ("inner", "40 mm"), ("torque", t), ("bend", "0"), ("l", "1.5 m"), ("over", "1.5 m"), ("material", &steel)]);
    near("stress", get(&of_torque("4.08 kN·m"), "shear"), 120e6, 1e-3);
    // Statics takes G = E/2.6 = 80.77 GPa for this steel.
    near("twist", get(&of_torque("1.829 kN·m"), "twist") * (210. / 2.6) / 77., 2., 1e-3);
}

/// A shaft between two bearings whirls at the speed where a bar on two supports swings.
#[test]
fn a_shaft_whirls_where_a_bar_on_two_supports_swings() {
    let g = [("d", "30 mm"), ("l", "900 mm"), ("material", "3")];
    let mut as_beam = g.to_vec();
    as_beam.extend([("how", "2"), ("section", "1")]);
    near("critical speed", get(&of("shaft", &g), "critical"), get(&of("beam", &as_beam), "freq"), 1e-9);
}

/// Carbon cloth has G = 5 GPa when it is twisted along its fibres (performance-composites.com, "Mechanical Properties of
/// Carbon Fibre Composite Materials", standard cloth: E 70, G 5), and not E/2.6. So four sums refuse a material with fibres,
/// with the reason. A beam along them, an arm, a column and heat hold, and still answer.
#[test]
fn a_material_with_fibres_gets_no_sum_that_does_not_hold_for_it() {
    let typed = [("material", "6"), ("material_e", "60 GPa"), ("material_s", "500 MPa"), ("material_rho", "1.55"), ("material_nu", "0.1"), ("material_same", "1")];
    for id in ["shaft", "tube", "plate", "screw", "beam", "arm", "column"] {
        let s = SUMS.iter().find(|s| s.id == id).unwrap();
        let with = |same: &'static str| run(s, &|f| typed.iter().find(|g| g.0 == f).map(|g| if f == "material_same" { same } else { g.1 }.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()));
        let holds = matches!(id, "beam" | "arm" | "column");
        assert_eq!(with("1").is_ok(), holds, "{id}: {:?}", with("1"));
        if let Err(why) = with("1") {
            assert!(why.contains("across them"), "{why}");
        }
        // The same numbers for a material that is the same every way.
        assert!(with("0").is_ok(), "{id}: {:?}", with("0"));
    }
}

/// A round plate from its equation, d/dr(1/r · d(rφ)/dr) = −p·r / (2·D), solved at 400 places. Not from the formulas
/// in Roark (table 11.2, cases 10a and 10b), which Statics has.
#[test]
fn a_round_plate_from_its_equation() {
    let (a, t, p, e, nu, n) = (0.06_f64, 0.004_f64, 2e5, 210e9, 0.3, 400);
    let (d, h) = (e * t.powi(3) / (12. * (1. - nu * nu)), a / n as f64);
    for edge in 0..2 {
        let (mut m, mut b) = (vec![vec![0.; n + 1]; n + 1], vec![0.; n + 1]);
        m[0][0] = 1.;
        for i in 1..n {
            let r = i as f64 * h;
            m[i][i - 1] = 1. / (h * h) - 1. / (2. * h * r);
            m[i][i] = -2. / (h * h) - 1. / (r * r);
            m[i][i + 1] = 1. / (h * h) + 1. / (2. * h * r);
            b[i] = -p * r / (2. * d);
        }
        if edge == 0 {
            m[n][n] = 1.;
        } else {
            (m[n][n - 2], m[n][n - 1], m[n][n]) = (0.5 / h, -2. / h, 1.5 / h + nu / a);
        }
        let phi = solve(m, b);
        let sinks: f64 = (0..n).map(|i| (phi[i] + phi[i + 1]) / 2. * h).sum();
        let moment = if edge == 0 { d * (1.5 * phi[n] - 2. * phi[n - 1] + 0.5 * phi[n - 2]) / h } else { d * (1. + nu) * phi[1] / h };
        let v = of("plate", &[("d", "120 mm"), ("t", "4 mm"), ("p", "2 bar"), ("edge", &edge.to_string()), ("material", "3")]);
        near("bulge", get(&v, "bulge"), sinks, 1e-4);
        near("stress", get(&v, "stress"), 6. * moment.abs() / (t * t), 1e-3);
    }
}

struct Wall {
    around: f64,
    along: f64,
    mises: f64,
    /// How much wider the outside gets.
    wider: f64,
}

/// A tube from u = A·r + C/r, with A, C and its stretch found from what pushes on it inside, outside and at its ends.
fn wall(d: f64, t: f64, p: f64, closed: bool, e: f64, nu: f64) -> Wall {
    let (b, a) = (d / 2., d / 2. - t);
    let (la, g) = (e * nu / ((1. + nu) * (1. - 2. * nu)), e / (2. * (1. + nu)));
    let across = |r: f64| vec![2. * (la + g), -2. * g / (r * r), la];
    let push = if closed { p * a * a / (b * b - a * a) } else { 0. };
    let x = solve(vec![across(a), across(b), vec![2. * la, 0., la + 2. * g]], vec![-p, 0., push]);
    let around = 2. * (la + g) * x[0] + 2. * g * x[1] / (a * a) + la * x[2];
    let mises = (0.5 * ((around - push).powi(2) + (push + p).powi(2) + (p + around).powi(2))).sqrt();
    Wall { around, along: push, mises, wider: 2. * (x[0] * b + x[1] / b) }
}

const TUBES: [(&str, &str, f64, f64); 4] = [("40 mm", "1 mm", 0.040, 0.001), ("40 mm", "4 mm", 0.040, 0.004), ("40 mm", "10 mm", 0.040, 0.010), ("60 mm", "20 mm", 0.060, 0.020)];

#[test]
fn a_tube_from_its_equations() {
    for (d, t, dn, tn) in TUBES {
        for ends in 0..2 {
            let v = of("tube", &[("d", d), ("t", t), ("p", "50 bar"), ("ends", &ends.to_string()), ("material", "3")]);
            let w = wall(dn, tn, 5e6, ends == 0, 210e9, 0.3);
            near("around", get(&v, "hoop"), w.around, 1e-6);
            assert!((get(&v, "along") - w.along).abs() < 1.);
            near("together", get(&v, "all"), w.mises, 1e-6);
        }
    }
}

#[test]
fn a_tube_gets_wider_as_its_equations_say() {
    for (d, t, dn, tn) in TUBES {
        for ends in 0..2 {
            let v = of("tube", &[("d", d), ("t", t), ("p", "50 bar"), ("ends", &ends.to_string()), ("material", "3")]);
            near(&format!("{d} x {t}, ends {ends}"), get(&v, "wider"), wall(dn, tn, 5e6, ends == 0, 210e9, 0.3).wider, 0.01);
        }
    }
}

fn proof(thread: &str, class: usize) -> f64 {
    let at = THREADS.iter().position(|t| t.0 == thread).unwrap().to_string();
    let v = of("bolt", &[("thread", &at), ("class", &class.to_string())]);
    get(&v, "preload") / get(&v, "use")
}

/// ISO 898-1, stress areas and proof loads for coarse threads, in mm² and N. Classes in the order of Statics.
#[test]
fn bolts_have_the_areas_and_proof_loads_of_iso_898_1() {
    let areas = [("M3", 5.03), ("M4", 8.78), ("M5", 14.2), ("M6", 20.1), ("M8", 36.6), ("M10", 58.0), ("M12", 84.3), ("M16", 157.), ("M20", 245.), ("M24", 353.)];
    for (name, want) in areas {
        let at = THREADS.iter().position(|t| t.0 == name).unwrap().to_string();
        near(name, get(&of("bolt", &[("thread", &at)]), "area") * 1e6, want, 3e-3);
    }
    let loads: [(usize, &[(&str, f64)]); 4] = [
        (0, &[("M5", 8_230.), ("M6", 11_600.), ("M8", 21_200.), ("M10", 33_700.), ("M12", 48_900.), ("M16", 91_000.)]),
        (1, &[("M5", 11_800.), ("M6", 16_700.), ("M8", 30_400.), ("M10", 48_100.), ("M12", 70_000.), ("M16", 130_000.), ("M20", 203_000.), ("M24", 293_000.)]),
        (2, &[("M5", 13_800.), ("M6", 19_500.), ("M8", 35_500.), ("M10", 56_300.), ("M12", 81_800.), ("M16", 152_000.), ("M20", 238_000.), ("M24", 342_000.)]),
        (3, &[("M5", 3_200.), ("M6", 4_520.), ("M8", 8_240.), ("M10", 13_000.), ("M12", 19_000.), ("M16", 35_300.), ("M20", 55_100.), ("M24", 79_400.)]),
    ];
    // ISO 898-1 defines the proof load as As,nom · Sp,nom. For M6 in class 8.8 that is 20.1 mm² · 580 MPa = 11 658 N,
    // and the table prints 11 600, 0.50 % below its own product. The other 29 cells are within 0.38 % of theirs.
    // Statics takes the area from the formula, 20.12 mm², so it is 0.62 % above the printed number there.
    for (class, of) in loads {
        of.iter().for_each(|(name, want)| near(name, proof(name, class), *want, if (class, *name) == (0, "M6") { 7e-3 } else { 6e-3 }));
    }
}

/// ISO 898-1: class 8.8 is proved at 600 MPa above 16 mm, and yields at 660.
#[test]
fn a_large_bolt_of_class_8_8_has_its_own_proof_load() {
    near("M20 8.8", proof("M20", 0), 147_000., 6e-3);
    near("M24 8.8", proof("M24", 0), 212_000., 6e-3);
}

/// C is a part of a whole. Above 1 the joint "opens" at a pull below nothing.
#[test]
fn a_bolt_cannot_take_more_than_all_of_the_pull() {
    let s = SUMS.iter().find(|s| s.id == "bolt").unwrap();
    for (id, bad) in [("share", "1.5"), ("share", "1"), ("share", "-0.2"), ("mu", "-0.1"), ("mu", "15")] {
        let r = run(s, &|f| if f == id { bad.into() } else { s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default() });
        assert!(r.is_err(), "{id} {bad}: {:?}", r.unwrap()[1]);
    }
}

/// Bolt and parts as two springs: both stretch by the same, and the joint is open when nothing presses on the parts.
#[test]
fn a_joint_opens_where_its_two_springs_let_go() {
    for share in [0.1_f64, 0.25, 0.6] {
        // 4 bolts, M8 8.8, 20 N·m, K 0.2: 12 500 N in each.
        let given = |pull: &str| of("bolt", &[("thread", "7"), ("n", "4"), ("torque", "20"), ("pull", pull), ("push", "1 kN"), ("share", &share.to_string()), ("mu", "0.2"), ("scatter", "0")]);
        let (k_bolt, k_parts, pre, pull) = (share * 1e8, (1. - share) * 1e8, 12_500., 8_000. / 4.);
        let presses = |f: f64| pre - k_parts * f / (k_bolt + k_parts);
        let opens = root(1., &|f: f64| presses(f * 1e3)) * 1e3;
        let v = given("8 kN");
        near("opens", get(&v, "open") * pull, opens, 1e-6);
        near("slips", get(&v, "slip"), 0.2 * presses(pull) / 250., 1e-6);
        let bolt = pre + k_bolt * pull / (k_bolt + k_parts);
        near("proof", get(&v, "proof"), proof("M8", 0) / bolt, 1e-6);
    }
}

/// A spring by the energy in its twisted wire, coil by coil, and its stress against the factor of Bergsträsser,
/// K = (4C + 2)/(4C − 3), which is about 1 % under Wahl.
#[test]
fn a_spring_by_the_energy_in_its_wire() {
    for (d, dm, n) in [(1e-3_f64, 8e-3_f64, 8.), (2e-3, 12e-3, 6.5), (0.5e-3, 5e-3, 20.)] {
        let (j, f) = (PI * d.powi(4) / 32., 10.);
        // One coil is π·D of wire, twisted by F·D/2. Twice the energy over the force is how far it moves.
        let moves = (f * dm / 2.).powi(2) * PI * dm * n / (79.3e9 * j) / f;
        let v = of("spring", &[("d", &format!("{d} m")), ("dm", &format!("{dm} m")), ("n", &n.to_string()), ("f", "10 N"), ("g", "79.3 GPa")]);
        near("moves", get(&v, "move"), moves, 1e-6);
        let c = dm / d;
        near("stress", get(&v, "stress"), f * dm / 2. * d / 2. / j * (4. * c + 2.) / (4. * c - 3.), 0.012);
    }
}

/// Shigley, table 10-1: closed ends that are not ground are d·(Nt + 1) long when pressed flat, with Nt = Na + 2. Only
/// ground ones are d·Nt.
#[test]
fn a_spring_pressed_flat_says_that_its_ends_are_ground() {
    let v = of("spring", &[]);
    let o = v.iter().find(|o| o.id == "shortest").unwrap();
    assert!(o.how.contains("ground") || (o.value - 0.011).abs() < 1e-9, "{}: {}", o.value, o.how);
}

/// ISO 281 with the numbers of a 6309 ball bearing: C = 55.3 kN, 10 kN, 3000 rpm. 5.53³ = 169.1 million turns, which
/// are 939.5 hours. For rollers the power is 10/3.
#[test]
fn a_bearing_after_iso_281() {
    let g = [("c", "55.3 kN"), ("p", "10 kN"), ("turns", "3000 rpm"), ("hours", "940 h")];
    near("hours", get(&of("bearing", &g), "life") / 3600., 939.5, 1e-3);
    near("rating", get(&of("bearing", &g), "rating"), 55_300., 1e-3);
    let mut roller = g.to_vec();
    roller.push(("type", "1"));
    near("rollers", get(&of("bearing", &roller), "life") / 3600., (5.53_f64.ln() * 10. / 3.).exp() * 1e6 / 180_000., 1e-3);
}
