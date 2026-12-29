//! A straight bar of one section that bends. Each load is taken by itself and the results are added up (superposition), so
//! all of it holds only for small deflections of an elastic bar.

/// Shear, moment, slope and deflection along the bar. Forces are in N, places in m. Slope and deflection still have to be
/// divided by E·I. What goes down is positive.
#[derive(Clone, Debug, Default)]
pub(super) struct Bent {
    /// Forces that push up, with their places: the supports, and the loads with a minus.
    up: Vec<(f64, f64)>,
    /// A load on each metre, from the left end on.
    even: f64,
    /// The moment that holds the left end.
    held: f64,
    c: (f64, f64),
}

/// How a bar of cases is held, in the order of its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ends {
    /// Fixed at the left, free at the right.
    Arm,
    /// Resting at both ends.
    Rests,
    /// Fixed at the left, resting at the right. One support more than balance needs.
    Propped,
    /// Fixed at both ends.
    Fixed,
}

fn after(x: f64, at: f64, power: i32) -> f64 {
    if x > at { (x - at).powi(power) } else { 0. }
}

impl Bent {
    pub fn moment(&self, x: f64) -> f64 {
        self.held + self.up.iter().map(|(f, p)| f * after(x, *p, 1)).sum::<f64>() - self.even * x * x / 2.
    }
    /// Just right of this place.
    pub fn shear(&self, x: f64) -> f64 {
        self.up.iter().filter(|u| x >= u.1).map(|u| u.0).sum::<f64>() - self.even * x
    }
    pub fn slope(&self, x: f64) -> f64 {
        -(self.held * x + self.up.iter().map(|(f, p)| f * after(x, *p, 2) / 2.).sum::<f64>() - self.even * x.powi(3) / 6. + self.c.0)
    }
    pub fn sinks(&self, x: f64) -> f64 {
        -(self.held * x * x / 2. + self.up.iter().map(|(f, p)| f * after(x, *p, 3) / 6.).sum::<f64>() - self.even * x.powi(4) / 24. + self.c.0 * x + self.c.1)
    }

    /// Two bearings at `a` and `b`, and loads anywhere, also outside of them. With the two reactions, up.
    pub fn on_two(a: f64, b: f64, loads: &[(f64, f64)]) -> (Bent, [f64; 2]) {
        let right = loads.iter().map(|(f, p)| f * (p - a)).sum::<f64>() / (b - a);
        let left = loads.iter().map(|l| l.0).sum::<f64>() - right;
        let mut s = Bent { up: loads.iter().map(|(f, p)| (-f, *p)).chain([(left, a), (right, b)]).collect(), ..Bent::default() };
        // Nothing sinks at a bearing: that gives the two constants.
        let (va, vb) = (-s.sinks(a), -s.sinks(b));
        let turn = -(vb - va) / (b - a);
        s.c = (turn, -va - turn * a);
        (s, [left, right])
    }

    /// A bar from 0 to `l` with loads on it and one that is spread over all of it. What balance does not give comes from the
    /// end that cannot sink, and the end that cannot turn.
    pub fn held(ends: Ends, l: f64, loads: &[(f64, f64)], even: f64) -> Bent {
        let sum = |power: i32, by: f64| loads.iter().map(|(f, p)| f * (l - p).powi(power) / by).sum::<f64>();
        // The moment, the slope and the deflection that the loads alone would give at the right end.
        let (m, turns, sinks) = (sum(1, 1.) + even * l * l / 2., sum(2, 2.) + even * l.powi(3) / 6., sum(3, 6.) + even * l.powi(4) / 24.);
        let all = loads.iter().map(|x| x.0).sum::<f64>() + even * l;
        let (left, held) = match ends {
            Ends::Arm => (all, m - all * l),
            Ends::Rests => (m / l, 0.),
            Ends::Propped => {
                let left = 3. * (m * l * l / 2. - sinks) / l.powi(3);
                (left, m - left * l)
            }
            Ends::Fixed => {
                let left = 12. * (turns * l / 2. - sinks) / l.powi(3);
                (left, turns / l - left * l / 2.)
            }
        };
        let right = if ends == Ends::Arm { 0. } else { all - left };
        let mut s = Bent { up: loads.iter().map(|(f, p)| (-f, *p)).chain([(left, 0.), (right, l)]).collect(), even, held, c: (0., 0.) };
        if ends == Ends::Rests {
            s.c.0 = s.sinks(l) / l;
        }
        s
    }

    /// Places where something can be largest: every load and support, and 2000 between the ends.
    pub fn places(&self, l: f64) -> Vec<f64> {
        (0..=2000).map(|n| l * f64::from(n) / 2000.).chain(self.up.iter().map(|u| u.1)).collect()
    }
}

/// The largest of a value over places, with its place.
pub(super) fn most(places: &[f64], v: impl Fn(f64) -> f64) -> (f64, f64) {
    places.iter().map(|x| (v(*x), *x)).fold((0., 0.), |a, b| if b.0 > a.0 { b } else { a })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-3), "{a} and not {b}");
    }

    /// Beam table of Missouri S&T, rows 4, 5, 7, 8, 11, 20 and 29, with E·I = 1, L = 2 and P = 3.
    #[test]
    fn it_gives_the_rows_of_a_printed_table() {
        let (l, p, a) = (2., 3., 0.5);
        let b = l - a;
        let s = Bent::held(Ends::Rests, l, &[(p, a)], 0.);
        near(s.slope(0.), p * b * (l * l - b * b) / (6. * l));
        near(s.sinks(a), p * a * a * b * b / (3. * l));
        near(Bent::held(Ends::Rests, l, &[], p).sinks(1.), 5. * p * l.powi(4) / 384.);
        near(Bent::held(Ends::Arm, l, &[(p, l)], 0.).sinks(l), p * l.powi(3) / 3.);
        near(Bent::held(Ends::Arm, l, &[], p).sinks(l), p * l.powi(4) / 8.);
        // Bearings with a load outside, at c = 0.4 from the second: the moment there is P·c, so row 7 gives M·L / 3 at it, and M·L / 6 at the other.
        let c = 0.4;
        let (s, r) = Bent::on_two(0., l, &[(p, l + c)]);
        near(s.slope(l), p * c * l / 3.);
        near(s.slope(0.), -p * c * l / 6.);
        // The slope carries on to the end, and an arm of length c bends more there: P·c²·(L + c) / 3.
        near(s.sinks(l + c), p * c * c * (l + c) / 3.);
        near(r[1], p * (l + c) / l);
    }

    /// Fixed and resting, load at midspan. The arm would sink 5·P·L³ / 48 at its end (row 23), and the support pushes it back by
    /// R·L³ / 3 (row 20), so R = 5·P / 16. The fixed end holds P·L / 2 − R·L = 3·P·L / 16.
    #[test]
    fn a_support_too_many_follows_from_the_table() {
        let (l, p) = (2., 3.);
        let s = Bent::held(Ends::Propped, l, &[(p, 1.)], 0.);
        near(s.moment(0.), -3. * p * l / 16.);
        near(s.moment(1.), 5. * p * l / 32.);
        near(s.sinks(1.), 7. * p * l.powi(3) / 768.);
        near(s.sinks(l) + 1., 1.);
        let s = Bent::held(Ends::Fixed, l, &[(p, 1.)], 0.);
        near(s.moment(0.), -p * l / 8.);
        near(s.sinks(1.), p * l.powi(3) / 192.);
        // Not in the middle: held by both ends in place and in direction, whatever the loads are.
        let s = Bent::held(Ends::Fixed, l, &[(p, 0.3), (-1., 1.7)], 2.);
        near(s.sinks(l) + 1., 1.);
        near(s.slope(l) + 1., 1.);
    }
}
