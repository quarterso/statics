//! A tolerance stack in one direction: sizes in a row, each with its plus and minus, that add to a gap or take from it.
//! Worst case and RSS, as Sigmetrix EZtol and a spreadsheet do them. The worst case is checked against a limit. RSS is
//! told, and never called a pass: it holds only for sizes that are independent, centred and normally spread, and the
//! sheet cannot know that.

use quarter_report::limits::{hold, Answer};
use quarter_units::{read, write, Kind};

use crate::sums::{number, MATERIALS};

/// One size of the stack. All lengths in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    pub name: String,
    pub nominal: f64,
    /// How much larger it may be, 0 or more.
    pub plus: f64,
    /// How much smaller it may be, 0 or more.
    pub minus: f64,
    /// It makes the gap larger, else smaller.
    pub adds: bool,
}

/// What the stack comes to, in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    pub nominal: f64,
    pub worst_least: f64,
    pub worst_most: f64,
    pub rss_least: f64,
    pub rss_most: f64,
    /// What a person has to know before they use the RSS numbers.
    pub said: Vec<String>,
}

/// Why RSS is never a pass here.
pub const RSS_ASSUMES: &str = "RSS assumes that the sizes are independent, centred in their tolerance and normally distributed. That was not checked, so only the worst case is held against the limit.";

pub fn work(sizes: &[Size]) -> Result<Stack, String> {
    if sizes.is_empty() {
        return Err("Enter at least one size.".into());
    }
    for s in sizes {
        let name = if s.name.trim().is_empty() { "A size" } else { s.name.trim() };
        if ![s.nominal, s.plus, s.minus].iter().all(|v| v.is_finite()) {
            return Err(format!("{name}: a value is not a number."));
        }
        if s.plus < 0. || s.minus < 0. {
            return Err(format!("{name}: enter the plus and the minus tolerance as 0 or more. The minus is how much smaller it may be."));
        }
    }
    let sign = |s: &Size| if s.adds { 1. } else { -1. };
    // An unequal tolerance moves the middle of the size: 10 +0.2/-0 is 10.1 ± 0.1.
    let middle: f64 = sizes.iter().map(|s| sign(s) * (s.nominal + (s.plus - s.minus) / 2.)).sum();
    let halves: Vec<f64> = sizes.iter().map(|s| (s.plus + s.minus) / 2.).collect();
    let (worst, rss) = (halves.iter().sum::<f64>(), halves.iter().map(|h| h * h).sum::<f64>().sqrt());
    let mut said = vec![RSS_ASSUMES.to_string()];
    if sizes.iter().any(|s| s.plus != s.minus) {
        said.push("Unequal tolerances were taken about the middle of their range.".into());
    }
    Ok(Stack {
        nominal: sizes.iter().map(|s| sign(s) * s.nominal).sum(),
        worst_least: middle - worst,
        worst_most: middle + worst,
        rss_least: middle - rss,
        rss_most: middle + rss,
        said,
    })
}

/// What one size adds to the spread of the gap. The gap is a straight sum, so each size counts with its own tolerance and nothing else.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub name: String,
    /// Half of its tolerance range, in the unit it was given in.
    pub half: f64,
    /// Its part of the worst case, h / Σh. All of them add up to 1.
    pub worst: f64,
    /// Its part of the variance, h² / Σh², or σ² / Σσ² where the spread of each size is known. All of them add up to 1.
    pub variance: f64,
}

/// Which size contributes most: from the name of each size, half of its tolerance range and its spread, the largest part of the worst
/// case first. The squares of an RSS add up, and so do variances, which is where the second share is from. Sizes that are equal stay
/// in their order. Nothing at all when no size has a tolerance.
pub fn shares(parts: Vec<(String, f64, f64)>) -> Vec<Share> {
    // Against the largest one first, so that a square stays in range.
    let (h, s) = parts.iter().fold((0f64, 0f64), |m, p| (m.0.max(p.1), m.1.max(p.2)));
    if !(h > 0. && s > 0. && h.is_finite() && s.is_finite()) {
        return vec![];
    }
    let worst: f64 = parts.iter().map(|p| p.1 / h).sum();
    let variance: f64 = parts.iter().map(|p| (p.2 / s).powi(2)).sum();
    let mut out: Vec<Share> = parts.into_iter().map(|(name, half, spread)| Share { name, half, worst: half / h / worst, variance: (spread / s).powi(2) / variance }).collect();
    out.sort_by(|a, b| b.worst.total_cmp(&a.worst));
    out
}

/// The shares of a stack from its tolerances alone, as RSS takes them.
pub fn shares_of(sizes: &[Size]) -> Vec<Share> {
    shares(sizes.iter().map(|s| { let half = (s.plus + s.minus) / 2.; (s.name.clone(), half, half) }).collect())
}

/// A share as a person reads it: "37.0 %".
pub fn percent(share: f64) -> String {
    if share > 0. && share < 5e-4 { "under 0.1 %".into() } else { format!("{:.1} %", share * 100.) }
}

/// Sums of lengths in mm carry rounding of about 1e-15, so a worst case of 1.75 against a limit of 1.75 is held, not missed.
fn snap(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

/// The worst case against the smallest gap that is allowed, and the largest when there is one. Values in mm.
pub fn judge(s: &Stack, least: Option<f64>, most: Option<f64>) -> Answer {
    if least.is_none() && most.is_none() {
        return Answer::NotChecked("No limit was set. Enter the smallest or the largest gap allowed.".into());
    }
    // The least gap is tested on the worst least, the most on the worst most.
    let low = least.map(|l| hold(snap(s.worst_least), 0., Some(snap(l)), None, ""));
    let high = most.map(|m| hold(snap(s.worst_most), 0., None, Some(snap(m)), ""));
    match (low, high) {
        (Some(Answer::Crossed), _) | (_, Some(Answer::Crossed)) => Answer::Crossed,
        (Some(a @ Answer::NotChecked(_)), _) | (_, Some(a @ Answer::NotChecked(_))) => a,
        _ => Answer::Held,
    }
}

/// One row of the chain as a person typed it. Lengths are in mm unless they carry a unit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub name: String,
    pub nominal: String,
    pub plus: String,
    pub minus: String,
    /// "+1" makes the gap larger, "-1" smaller.
    pub dir: String,
    /// What it is made of, by the name in the list of materials, or its expansion, "12 µm/m/K". Only asked for with temperatures.
    pub grows: String,
    /// Temperatures of its own, "20..90 °C", and the group of sizes that it moves with, "20..90 °C, group A". Empty: those of the
    /// whole stack.
    pub at: String,
}

/// The temperature that the sizes of a drawing hold at, in °C: ISO 1. The standard was not opened.
pub const DRAWN_AT: f64 = 20.;
/// Where the expansion of a listed material is used, in °C. The lists give it as a mean from about 20 to 100 °C, and it changes slowly.
/// Beyond this a person enters the value for the range. The two ends are our choice.
pub const LISTED_FOR: (f64, f64) = (-60., 150.);
/// How far the expansion of a listed material may be off, as a part of it. Handbooks and mills differ by about this much for one alloy.
/// Our choice.
pub const LISTED_TO: f64 = 0.05;

/// How one size grows: its expansion per K, the material when it is one of the list, and the two temperatures it is used at, in °C.
#[derive(Clone, Debug, PartialEq)]
pub struct Warm {
    pub alpha: f64,
    pub listed: Option<&'static str>,
    pub cold: f64,
    pub hot: f64,
    /// It has temperatures of its own, so it can be cold while the others are warm, and the other way round.
    pub own: bool,
    /// The name of its group. All sizes of a group have the same temperature at every moment.
    pub group: Option<String>,
}

impl Warm {
    /// Whether both are in one group. Capitals do not count.
    pub fn with(&self, other: &Warm) -> bool {
        self.group.as_ref().zip(other.group.as_ref()).is_some_and(|(a, b)| a.to_lowercase() == b.to_lowercase())
    }
}

/// "20..90 °C, group A": the temperatures, and the name of the group when the word is there.
pub(crate) fn grouped(at: &str) -> (&str, Option<&str>) {
    match at.to_ascii_lowercase().find("group") {
        Some(n) => (at[..n].trim_end_matches(|c: char| c == ',' || c.is_whitespace()), Some(at[n + 5..].trim())),
        None => (at, None),
    }
}

/// A temperature in °C. One in °F or K would be read as a difference and come out wrong, so it is refused.
fn celsius(text: &str) -> Result<f64, String> {
    if text.contains(['F', 'K', 'k']) {
        return Err(format!("\"{}\": enter the temperature in °C. A temperature in °F or K is not read here.", text.trim()));
    }
    let t = read(text, Kind::HEAT, "°C")?;
    if t < -273.15 { Err("A temperature cannot be under -273.15 °C.".into()) } else { Ok(t) }
}

fn span(cold: f64, hot: f64) -> Result<(f64, f64), String> {
    if cold > hot { Err(format!("The lowest temperature, {} °C, is above the highest one, {} °C.", number(cold), number(hot))) } else { Ok((cold, hot)) }
}

/// A material of the list, or a value with its unit.
fn expansion(text: &str) -> Result<(f64, Option<&'static str>), String> {
    let t = text.trim().replace("luminium", "luminum");
    if let Some(m) = MATERIALS.iter().find(|m| m.name.eq_ignore_ascii_case(&t)) {
        return Ok((m.grows, Some(m.name)));
    }
    if !t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
        return Err(format!("\"{t}\" is not in the list. Enter its expansion, such as 12 µm/m/K, or one of: {}.", MATERIALS.iter().map(|m| m.name).collect::<Vec<_>>().join("; ")));
    }
    let v = read(&t.replace("ppm", "µm/m"), Kind::EXPANSION, "µm/m/K")?;
    if v != 0. && !(1e-8..=5e-4).contains(&v.abs()) {
        return Err(format!("{} µm/m/K does not fit a solid. Steel has about 12. Check the unit.", number(v * 1e6)));
    }
    Ok((v, None))
}

/// The number of a size and its name, for a sentence.
pub(crate) fn who(i: usize, r: &Row) -> String {
    if r.name.trim().is_empty() { format!("Size {}", i + 1) } else { format!("Size {} ({})", i + 1, r.name.trim()) }
}

/// How each size of `sizes` grows, in the same order, or nothing at all when no temperature and no material was entered. With a
/// temperature every size needs its expansion: one that was forgotten would stand still, and the gap would come out wrong in silence.
pub fn warm(rows: &[Row], cold: &str, hot: &str) -> Result<Vec<Warm>, String> {
    let blank = |t: &str| t.trim().is_empty();
    let rows: Vec<(usize, &Row)> = rows.iter().enumerate().filter(|r| !r.1.blank()).collect();
    if blank(cold) && blank(hot) && rows.iter().all(|(_, r)| blank(&r.grows) && blank(&r.at)) {
        return Ok(vec![]);
    }
    let all = match (blank(cold), blank(hot)) {
        (true, true) => None,
        (false, false) => Some(span(celsius(cold)?, celsius(hot)?)?),
        _ => return Err("Enter the lowest and the highest temperature. Enter the same one twice if there is only one.".into()),
    };
    let one = |(i, r): &(usize, &Row)| -> Result<Warm, String> {
        let who = who(*i, r);
        let own = !blank(&r.at);
        let (at, group) = grouped(&r.at);
        if group == Some("") {
            return Err(format!("{who}: enter a name for its group, as in 20..90 °C, group A."));
        }
        let group = group.map(String::from);
        let (cold, hot) = if !own {
            all.ok_or_else(|| format!("{who}: enter the lowest and the highest temperature of the stack, or of this size."))?
        } else {
            let (a, b) = at.split_once("..").filter(|(_, b)| !b.starts_with('.')).ok_or_else(|| format!("{who}, its own temperatures: enter the lowest and the highest one, as in 20..90 °C."))?;
            celsius(a).and_then(|a| span(a, celsius(b)?)).map_err(|e| format!("{who}, its own temperatures: {e}"))?
        };
        if blank(&r.grows) {
            // What has no length does not grow, such as a position with a nominal of 0.
            return if mm_of(&r.nominal).is_ok_and(|n| n == 0.) { Ok(Warm { alpha: 0., listed: None, cold, hot, own, group }) } else { Err(format!("{who}: enter its material or its expansion. With temperatures every size needs one. Enter 0 for a size that does not grow.")) };
        }
        let (alpha, listed) = expansion(&r.grows).map_err(|e| format!("{who}, expansion: {e}"))?;
        if let Some(m) = listed.filter(|_| cold < LISTED_FOR.0 || hot > LISTED_FOR.1) {
            return Err(format!("{who}: the listed expansion of {m} is used from {} to {} °C. Enter the expansion for your range, as µm/m/K.", LISTED_FOR.0, LISTED_FOR.1));
        }
        Ok(Warm { alpha, listed, cold, hot, own, group })
    };
    let out = rows.iter().map(one).collect::<Result<Vec<Warm>, String>>()?;
    for (w, (i, r)) in out.iter().zip(&rows) {
        if out.iter().any(|o| o.with(w) && (o.cold, o.hot) != (w.cold, w.hot)) {
            return Err(format!("{}: the sizes of group {} have different temperatures. Enter the same ones for all of them, or take it out of the group.", who(*i, r), w.group.as_deref().unwrap_or_default()));
        }
    }
    Ok(out)
}

/// How far growth may be off because listed expansions are typical values. Two parts of one material are off by the same part, so what
/// they take from each other they do not add to the doubt. Each part is its material and what it gives to the gap.
fn off(parts: impl Iterator<Item = (Option<&'static str>, f64)>) -> f64 {
    let mut all: Vec<(&str, f64)> = vec![];
    for (m, g) in parts {
        let Some(m) = m else { continue };
        match all.iter_mut().find(|o| o.0 == m) {
            Some(o) => o.1 += g,
            None => all.push((m, g)),
        }
    }
    LISTED_TO * all.iter().map(|o| o.1.abs()).sum::<f64>()
}

/// The stack with each size at one temperature.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub stack: Stack,
    /// How far the gap moved from the one at 20 °C, in mm.
    pub moves: f64,
    /// How far that may be off because listed expansions are typical values, in mm. A value that a person entered is taken as it is.
    pub doubt: f64,
}

/// The stack at one end of its temperatures.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// "at the lowest temperature"
    pub name: &'static str,
    /// The ids of its results: how far the gap moves where it is smallest and where it is largest, the smallest gap and the largest one.
    pub ids: [&'static str; 4],
    /// Where the gap is smallest, and where it is largest. The two are the same when no size has temperatures of its own.
    pub low: End,
    pub high: End,
}

impl State {
    pub fn end(&self, least: bool) -> &End {
        if least { &self.low } else { &self.high }
    }
    /// The smallest or the largest gap at worst, in mm.
    pub fn worst(&self, least: bool) -> f64 {
        if least { self.low.stack.worst_least } else { self.high.stack.worst_most }
    }
}

const COLD: [&str; 4] = ["cold_moves", "cold_moves_most", "cold_least", "cold_most"];
const HOT: [&str; 4] = ["hot_moves", "hot_moves_most", "hot_least", "hot_most"];
const OWN: [&str; 4] = ["own_moves", "own_moves_most", "own_least", "own_most"];

/// The stack as drawn, and with temperatures also at the lowest and at the highest one. Each size grows by α·L·ΔT from 20 °C (Sandia
/// SAND2008-0371, equation 29), L its nominal size.
///
/// The sizes at the temperatures of the stack go from cold to hot together. A size with temperatures of its own goes by itself: a housing
/// can be hot while the part in it is still cold. So for the smallest gap each of those stands at the end that takes most from the gap, and
/// for the largest at the end that gives most. The gap is a straight sum of all of them, so no mix in between is worse than these. The
/// doubt grows slower than what it belongs to, so it moves none of these ends either.
///
/// Two sizes with the same temperatures of their own still go by themselves: nothing in the numbers says that they are one hot end. Sizes
/// of one group go together, and the end is the one that is worse for their sum. Parts of two materials can take nearly all of their growth
/// from each other and keep its doubt. The other end can then be worse by its doubt, and that much is added.
pub fn states(sizes: &[Size], warm: &[Warm]) -> Result<Vec<State>, String> {
    let drawn = End { stack: work(sizes)?, moves: 0., doubt: 0. };
    let mut out = vec![State { name: "at 20 °C", ids: ["", "", "worst_least", "worst_most"], low: drawn.clone(), high: drawn }];
    if warm.is_empty() {
        return Ok(out);
    }
    if warm.len() != sizes.len() {
        return Err("Not every size has its temperatures.".into());
    }
    let grown = |i: usize, t: f64| warm[i].alpha * sizes[i].nominal * (t - DRAWN_AT);
    let gives = |i: usize, g: f64| if sizes[i].adds { g } else { -g };
    // What size i, and all that go with it, give to the gap from their lowest to their highest temperature.
    let mates = |i: usize| (0..sizes.len()).filter(move |j| *j == i || warm[i].with(&warm[*j]));
    let turn = |i: usize| -> f64 { mates(i).map(|j| gives(j, grown(j, warm[j].hot) - grown(j, warm[j].cold))).sum() };
    // Each group once, by its first size.
    let slack: f64 = (0..sizes.len()).filter(|i| warm[*i].own && mates(*i).next() == Some(*i)).map(|i| {
        let doubt = off(mates(i).map(|j| (warm[j].listed, gives(j, grown(j, warm[j].hot) - grown(j, warm[j].cold)))));
        (doubt - turn(i).abs()).max(0.)
    }).sum();
    let end = |hot: bool, least: bool| -> Result<End, String> {
        let grows: Vec<f64> = warm.iter().enumerate().map(|(i, w)| {
            // The gap is smallest with the sizes that open it at their shortest and the ones that close it at their longest.
            let hot = if w.own { (turn(i) < 0.) == least } else { hot };
            grown(i, if hot { w.hot } else { w.cold })
        }).collect();
        let longer: Vec<Size> = sizes.iter().zip(&grows).map(|(s, g)| Size { nominal: s.nominal + g, ..s.clone() }).collect();
        let moves: f64 = grows.iter().enumerate().map(|(i, g)| gives(i, *g)).sum();
        let doubt = off(grows.iter().enumerate().map(|(i, g)| (warm[i].listed, gives(i, *g)))) + slack;
        Ok(End { stack: work(&longer)?, moves, doubt })
    };
    let own = warm.iter().any(|w| w.own);
    // Nothing is left that goes with the stack, so its two ends are one and the same.
    let alone = own && sizes.iter().zip(warm).all(|(s, w)| w.own || w.alpha * s.nominal == 0.);
    let ends = match (alone, own) {
        (true, _) => vec![("with all temperatures at their worst", OWN, false)],
        (_, true) => vec![("at the lowest temperature, own temperatures at their worst", COLD, false), ("at the highest temperature, own temperatures at their worst", HOT, true)],
        _ => vec![("at the lowest temperature", COLD, false), ("at the highest temperature", HOT, true)],
    };
    for (name, ids, hot) in ends {
        out.push(State { name, ids, low: end(hot, true)?, high: end(hot, false)? });
    }
    Ok(out)
}

/// The worst case of all states against one limit, and which state it is: a fail before a not checked before a pass, and among equals the
/// one that is furthest out. Values in mm.
pub fn judge_states(states: &[State], limit: f64, least: bool) -> Option<(usize, Answer)> {
    let one = |s: &State| {
        let doubt = s.end(least).doubt;
        let why = if doubt > 0. { format!("The listed expansions are typical values, taken as good to {} %. Here that is {}. Enter the expansion of your own material, as µm/m/K, to decide this.", number(LISTED_TO * 100.), write(doubt * 1e-3, Kind::LENGTH)) } else { String::new() };
        let l = Some(snap(limit));
        hold(snap(s.worst(least)), doubt, if least { l } else { None }, if least { None } else { l }, &why)
    };
    let rank = |a: &Answer| match a { Answer::Crossed => 0, Answer::NotChecked(_) => 1, _ => 2 };
    let far = |i: usize| if least { states[i].worst(true) } else { -states[i].worst(false) };
    states.iter().map(one).enumerate().min_by(|a, b| rank(&a.1).cmp(&rank(&b.1)).then(far(a.0).total_cmp(&far(b.0))))
}

/// Most rows in a chain.
pub const MOST_ROWS: usize = 200;

impl Row {
    pub fn blank(&self) -> bool {
        [&self.name, &self.nominal, &self.plus, &self.minus, &self.dir, &self.grows, &self.at].iter().all(|t| t.trim().is_empty())
    }
}

/// A length typed by a person, in mm.
pub fn mm_of(text: &str) -> Result<f64, String> {
    quarter_units::read(text, quarter_units::Kind::LENGTH, "mm").map(|m| m * 1e3)
}

/// The rows as sizes. A row with nothing in it is left out. Any other row has to be whole.
pub fn sizes(rows: &[Row]) -> Result<Vec<Size>, String> {
    let mut out = vec![];
    for (i, r) in rows.iter().enumerate().filter(|r| !r.1.blank()) {
        let who = who(i, r);
        let v = |what: &str, t: &str| if t.trim().is_empty() { Err(format!("{who}: enter {what}. Enter 0 for none.")) } else { mm_of(t).map_err(|e| format!("{who}, {what}: {e}")) };
        let adds = match r.dir.trim() {
            "+1" | "1" | "+" => true,
            "-1" | "-" => false,
            "" => return Err(format!("{who}: enter the direction, +1 if it makes the gap larger or -1 if it makes it smaller.")),
            d => return Err(format!("{who}: the direction is \"{d}\". Enter +1 or -1.")),
        };
        out.push(Size { name: r.name.trim().into(), nominal: v("the nominal size", &r.nominal)?, plus: v("the plus tolerance", &r.plus)?, minus: v("the minus tolerance", &r.minus)?, adds });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(nominal: f64, plus: f64, minus: f64, adds: bool) -> Size {
        Size { name: String::new(), nominal, plus, minus, adds }
    }

    /// A housing 50 ± 0.1 holds three parts of 16 ± 0.05: the gap is 2 mm, 1.75 to 2.25 at worst, 2 ± 0.132 by RSS.
    #[test]
    fn a_housing_with_three_parts() {
        let s = work(&[size(50., 0.1, 0.1, true), size(16., 0.05, 0.05, false), size(16., 0.05, 0.05, false), size(16., 0.05, 0.05, false)]).unwrap();
        assert!((s.nominal - 2.).abs() < 1e-9);
        assert!((s.worst_least - 1.75).abs() < 1e-9 && (s.worst_most - 2.25).abs() < 1e-9, "{s:?}");
        let rss = (0.1f64.powi(2) + 3. * 0.05f64.powi(2)).sqrt();
        assert!((s.rss_least - (2. - rss)).abs() < 1e-9, "{s:?}");
        assert_eq!(judge(&s, Some(1.8), None), Answer::Crossed, "1.75 at worst is below 1.8, though RSS stays above it");
        assert_eq!(judge(&s, Some(1.7), Some(2.3)), Answer::Held);
        assert!(matches!(judge(&s, None, None), Answer::NotChecked(_)));
    }

    /// By hand: half ranges 0.1 and three of 0.05 are 0.25 in all, so 40 and 20 %. Squares 0.01 and three of 0.0025 are 0.0175: 57.14 and 14.29 %.
    #[test]
    fn the_size_that_contributes_most_comes_first() {
        let part = |n: &str, h: f64| (n.to_string(), h, h);
        let s = shares(vec![part("a", 0.05), part("housing", 0.1), part("b", 0.05), part("c", 0.05), part("fixed", 0.)]);
        assert_eq!(s.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["housing", "a", "b", "c", "fixed"]);
        assert!((s[0].worst - 0.4).abs() < 1e-12 && (s[1].worst - 0.2).abs() < 1e-12 && s[4].worst == 0.);
        assert!((s[0].variance - 4. / 7.).abs() < 1e-12 && (s[1].variance - 1. / 7.).abs() < 1e-12);
        assert!(shares(vec![part("a", 0.), part("b", 0.)]).is_empty() && shares(vec![]).is_empty());
        assert_eq!([percent(0.4), percent(0.0001), percent(0.)], ["40.0 %", "under 0.1 %", "0.0 %"]);
    }

    #[test]
    fn an_unequal_tolerance_moves_the_middle() {
        let s = work(&[size(10., 0.2, 0., true), size(9., 0., 0., false)]).unwrap();
        assert!((s.worst_least - 1.).abs() < 1e-9 && (s.worst_most - 1.2).abs() < 1e-9, "{s:?}");
        assert!(s.said.iter().any(|w| w.contains("Unequal")));
    }

    #[test]
    fn nothing_or_a_negative_minus_is_refused() {
        assert!(work(&[]).is_err());
        assert!(work(&[size(10., 0.1, -0.1, true)]).unwrap_err().contains("0 or more"));
        assert!(work(&[size(f64::NAN, 0.1, 0.1, true)]).is_err());
    }
}
