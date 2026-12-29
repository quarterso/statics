//! Rainflow counting of a load or strain history: `statics rainflow HISTORY.csv [--residue half|full] [--column NAME|N] [--whole] [--json]`.
//!
//! The file is a column of values in time order, with an optional header line, and ends with the line `end of the history`, so
//! that a cut file is known as cut. The CSV of a logger has no such line: it is counted, and the answer is Not checked until the line is
//! added or a person states with `--whole` that the file is whole. A blank or a value that is not a number is said with its line, and the file is refused:
//! counting across a gap would make cycles that did not happen. When a column of time stands beside the values and a step in it is
//! longer than three usual ones, samples are missing: the count is shown and the answer is Not checked. The same goes for a record whose
//! highest or lowest value is held flat again and again as a gauge or an amplifier does at the end of its range, see [`clipped`].
//!
//! The count is the three-point rule of ASTM E1049 (the standard was not opened): the history is cut to its peaks and valleys,
//! and with the last range X and the one before Y, X < Y reads on; else Y is a half cycle when it holds the start of the history
//! (the start is dropped), and a full cycle otherwise (its two points are dropped). What is left at the end is the residue. It
//! is counted as half cycles (each remaining range 0.5, the usual way) or, with `--residue full`, as full cycles (each 1, which
//! overstates what the residue does and stays on the safe side). The one used is always named in the answer.

use quarter_report::gaps;
use serde_json::json;

pub const END: &str = "end of the history";
/// The usage of `statics rainflow`.
pub const USAGE: &str = "usage: statics rainflow HISTORY.csv [--residue half|full] [--column NAME|N] [--whole] [--json]\n";
/// What a history file needs, for the help of the two commands that read one.
pub const FILE_HELP: &str = "\
HISTORY.csv is one column of values in time order. A heading and a column of time may stand beside it, as a logger writes them:

time (s),load
0,-2
1,1
2,-3
3,5
4,-1
end of the history

The last line says that the file is whole. Add it yourself. Without it a file that was cut off would look like a whole one, so the
cycles are counted and the answer is Not checked. If you know that the file is whole, use --whole instead of the line.
A column named load, strain, value, stress or force is found by its name, with or without a unit, as in \"Stress (MPa)\".
Select any other one with --column.
";

/// The line of the answer when a person states that the file is whole.
pub const STATED: &str = "The file has no closing line. It was stated to be whole with --whole\n";

/// What is asked of the end of a history file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// Without the closing line it is refused.
    Needed,
    /// Without the closing line it is read, and that is said.
    Asked,
    /// A person stated that the file is whole.
    Stated,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cycle {
    pub range: f64,
    pub mean: f64,
    pub count: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Residue {
    Half,
    Full,
}

impl Residue {
    pub fn word(self) -> &'static str {
        match self { Residue::Half => "half cycles (each range left at the end counts 0.5)", Residue::Full => "full cycles (each range left at the end counts 1)" }
    }
}

pub struct Counted {
    pub points: usize,
    pub reversals: usize,
    pub cycles: Vec<Cycle>,
    /// How much of the count came from the residue.
    pub residue_count: f64,
}

/// A heading has a word in every cell. A line with a number in it is data, so that a bad first value is not taken for a heading.
fn heading(cells: &[String]) -> bool {
    cells.iter().any(|c| c.chars().any(char::is_alphabetic)) && cells.iter().all(|c| c.parse::<f64>().is_err() && !c.starts_with(|x: char| x.is_ascii_digit() || "+-.,".contains(x)))
}

/// A heading as its name and its unit: "Stress (MPa)" and "Stress [MPa]" are Stress in MPa.
fn unit_apart(heading: &str) -> (&str, &str) {
    let h = heading.trim();
    match h.rfind(['(', '[']).filter(|i| *i > 0 && h.ends_with([')', ']'])) {
        Some(i) => (h[..i].trim(), h[i + 1..h.len() - 1].trim()),
        None => (h, ""),
    }
}

/// Why the values cannot be in the stress unit of `--unit`, `scale` Pa each: the heading of their column gives another one, or a force.
/// "Stress_ksi" gives its unit too. A word that is no unit of these says nothing.
pub fn other_unit(heading: &str, asked: &str, scale: f64) -> Option<String> {
    let own = match unit_apart(heading).1 {
        "" => heading.trim().rsplit(['_', ' ']).next().filter(|w| w.len() < heading.trim().len() && ["Pa", "psi", "ksi"].iter().any(|u| w.ends_with(u)))?,
        u => u,
    };
    let (factor, kind) = quarter_units::units(own)?;
    let apart = kind == quarter_units::Kind::FORCE || kind == quarter_units::Kind::PRESSURE && (factor / scale - 1.).abs() > 1e-6;
    apart.then(|| format!("the heading \"{}\" gives the values in {own}, and --unit says {asked}. Use the unit of the file, or --factor for a history that is not in stress.", heading.trim()))
}

/// Whether a column is the clock of the logger, by its heading: "Time (s)", "Date/Time", "Elapsed (s)", "t (s)". A "T" can be a temperature.
fn clock_name(heading: &str) -> bool {
    let name = unit_apart(heading).0;
    let words = name.to_lowercase().replace(['/', '_', '-', '&'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    name == "t" || words.starts_with("time") || words.starts_with("elapsed") || ["date time", "datetime", "date and time", "t s", "t ms", "zeit"].contains(&words.as_str())
}

/// The columns that a name can mean: those with that heading, or else those with that name before their unit.
fn called(heads: &[String], fits: impl Fn(&str) -> bool) -> Vec<usize> {
    let by = |f: &dyn Fn(&str) -> bool| heads.iter().enumerate().filter(|h| f(h.1)).map(|h| h.0).collect::<Vec<usize>>();
    let whole = by(&|h| fits(h.trim()));
    if whole.is_empty() { by(&|h| fits(unit_apart(h).0)) } else { whole }
}

fn several(heads: &[String], hits: &[usize]) -> String {
    let names: Vec<String> = hits.iter().map(|i| format!("\"{}\"", heads[*i])).collect();
    format!("{} can all be meant, so it is not clear which column is counted. Say which one with --column and its whole heading, or --column N.", names.join(" and "))
}

/// A history as it was recorded: the values that are there, and what is missing between them.
#[derive(Debug, Clone, Default)]
pub struct History {
    pub values: Vec<f64>,
    /// The lines on which the other cells stand and the value is blank: the recorder ran and had no value.
    pub empty: Vec<usize>,
    /// Why samples may be missing: a column of time shows a stretch without one, or cannot be read.
    pub hole: Option<String>,
    /// The line of each value in the file.
    pub lines: Vec<usize>,
    /// The column of time as it stands in the file, with the line of each cell.
    pub time: Vec<(usize, String)>,
    /// The first line, when it is a heading.
    pub heading: Option<String>,
    /// The heading of the column of values.
    pub named: Option<String>,
    /// Why the file may be cut: it has no closing line, and nobody stated that it is whole.
    pub unclosed: Option<String>,
    /// The file has no closing line, and a person stated with `--whole` that it is whole.
    pub stated: bool,
}

/// One end of a record that is held flat: the value, whether it is the highest one, how many times it is held, and the place of the first one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flat {
    pub value: f64,
    pub top: bool,
    pub times: usize,
    pub first: usize,
}

/// How a record comes to a value that it then holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// In too few samples, or over too small a rise, to tell.
    Short,
    /// In a straight ramp, as a test program does.
    Ramp,
    /// Slower and slower, as a load that settles.
    Settles,
    /// In a curve that stops at once.
    Stops,
}

/// This many equal values in a row are a hold. Two can be the top of a rounded peak.
const HELD: usize = 3;
/// A held value is cut when the record falls away from it, on both sides and within half the length of the hold, by this many steps of the file. The top of a
/// round peak y = a·x² that is flat only by rounding has at most one step from its middle to its end, so twice as far out it has 4, and 5.4 with three samples.
const FALLS: f64 = 8.;
/// A record with this many different peaks that are not held moves by itself, and does not run to a program with one level.
const LEVELS: usize = 5;

/// The ends of a record that are held flat the way a gauge or an amplifier does at the end of its range. The peaks that were cut are not in the file.
///
/// A flat top alone is no sign: a load that is held on purpose has one, and so has a square wave and a slow record with few digits. So all of this has to be true:
/// the value is the very highest or lowest one, it is held at least twice, and beside each hold the record falls away at once by many steps of the file. A load
/// that goes in steps has large steps between its values, so it never falls by many of them. Then either the record has several other peaks that
/// are not held, or most holds begin in the middle of a curve. A program that comes to its hold in a straight ramp is left alone, and so is one that settles.
///
/// What it does not tell: one hold alone, as a load that was held once looks the same, a cut of so little that the peaks fall away by fewer steps of the file,
/// as in a slow record in whole numbers, and a record that reaches its end in every cycle within four samples, which a square wave does too.
pub fn clipped(values: &[f64]) -> Vec<Flat> {
    let (low, high) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    let range = high - low;
    if !(range > 0. && range.is_finite()) { return vec![] }
    // The lower end is the upper one of the record upside down.
    let turned: Vec<f64> = values.iter().map(|v| -v).collect();
    let mut all = vec![];
    for (top, value, v) in [(true, high, values), (false, low, &turned[..])] {
        if let Some((times, first)) = cut_off(v, range) { all.push(Flat { value, top, times, first }) }
    }
    all
}

/// Whether the equal values from `from` up to `to` are a hold: `HELD` samples or more, and beside them the record falls away at once by `falls`.
fn held(v: &[f64], from: usize, to: usize, falls: f64) -> bool {
    let far = ((to - from) / 2).max(1);
    let away = |part: &[f64]| part.iter().any(|x| v[from] - x >= falls);
    to - from >= HELD && from > 0 && to < v.len() && away(&v[from.saturating_sub(far)..from]) && away(&v[to..(to + far).min(v.len())])
}

/// How many times the highest value is cut, and where the first one begins.
fn cut_off(v: &[f64], range: f64) -> Option<(usize, usize)> {
    let top = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // The step of the file near this end: how near two different values come to each other.
    let mut near: Vec<f64> = v.iter().copied().filter(|x| *x > top - range / 2.).collect();
    near.sort_by(f64::total_cmp);
    let step = near.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 1e-9 * range).fold(f64::INFINITY, f64::min);
    let falls = FALLS * step;
    if !(falls < range) { return None }
    let mut cut: Vec<usize> = vec![];
    let mut n = 0;
    while n < v.len() {
        if v[n] < top {
            n += 1;
            continue;
        }
        let from = n;
        while n < v.len() && v[n] >= top { n += 1 }
        if held(v, from, n, falls) { cut.push(from) }
    }
    if cut.len() < 2 { return None }
    let ways: Vec<Way> = cut.iter().map(|from| way(v, *from, step)).collect();
    let most = |w: Way| 2 * ways.iter().filter(|x| **x == w).count() >= ways.len();
    if most(Way::Ramp) { return None }
    (peaks(v, top, falls, range) >= LEVELS || most(Way::Stops)).then_some((cut.len(), cut[0]))
}

/// How the record comes up to the hold that begins at `to`, from the last value where it still went down.
fn way(v: &[f64], to: usize, step: f64) -> Way {
    let mut from = to - 1;
    while from > 0 && v[from - 1] <= v[from] { from -= 1 }
    // A valley that is held is no part of the way up.
    while from + 1 < to && v[from + 1] <= v[from] { from += 1 }
    // Without its two ends: a ramp can begin and end between two samples.
    let up = &v[from + 1..to];
    if up.len() < 4 { return Way::Short }
    let last = up.len() - 1;
    let rise = up[last] - up[0];
    if rise < FALLS * step { return Way::Short }
    let bow = up.iter().enumerate().map(|(n, x)| (x - up[0] - rise * n as f64 / last as f64).abs()).fold(0., f64::max);
    if bow <= 1.01 * step.min(0.01 * rise) + 5e-3 * rise { return Way::Ramp }
    // Where the curve would turn by itself: the top of the parabola through its last samples. A curve that settles turns at the hold, and a cut one well over it.
    let few = (up.len() / 6).max(1);
    let (a, b, c) = (up[last], up[last - few], up[last - 2 * few]);
    let (slope, bend) = (((3. * a - 4. * b + c) / 2.).max(0.), 2. * b - a - c);
    let turns = if bend > 0. { slope * slope / (2. * bend) } else { f64::INFINITY };
    if turns <= v[to] - a + 0.02 * rise + 2. * step { Way::Settles } else { Way::Stops }
}

/// How many different peaks below the highest value the record has. Smaller wiggles than `falls` are none, and neither is a level that is held: a program that
/// goes from hold to hold has as many of them as it has steps.
fn peaks(v: &[f64], top: f64, falls: f64, range: f64) -> usize {
    let (mut all, mut up, mut end, mut at) = (vec![], true, v[0], 0);
    for (n, &x) in v.iter().enumerate() {
        if if up { x > end } else { x < end } {
            (end, at) = (x, n);
        } else if (x - end).abs() >= falls {
            // `at` is the first sample of the peak.
            let to = at + v[at..].iter().take_while(|y| **y == end).count();
            if up && end < top && !held(v, at, to, falls) { all.push(end) }
            (up, end, at) = (!up, x, n);
        }
    }
    all.sort_by(f64::total_cmp);
    let (mut many, mut last) = (0, f64::NEG_INFINITY);
    for p in all {
        if p - last > 0.01 * range { (many, last) = (many + 1, p) }
    }
    many
}

/// What a flat end of the record means for the count: why it is too small, and what a person has to look at when that end is 0, where a part without a load rests.
pub fn flat_words(h: &History) -> (Vec<String>, Vec<String>) {
    let (mut open, mut look) = (vec![], vec![]);
    for f in clipped(&h.values) {
        let line = h.lines[f.first];
        let at = h.time.iter().find(|t| t.0 == line).map_or(String::new(), |t| format!(", at time {}", t.1));
        let what = format!("The {} value, {}, is held flat {} times, the first time from line {line} on{at}.", if f.top { "highest" } else { "lowest" }, quarter_units::number(f.value), f.times);
        let (ends, more) = if f.top { ("peaks", "higher") } else { ("valleys", "lower") };
        if f.value == 0. {
            look.push(format!("{what} A part without a load reads like that, and it was counted so. If the channel cannot record a value {} 0, the real {ends} are missing, and the real cycles are larger.", if f.top { "over" } else { "under" }));
        } else {
            open.push(format!("{what} A gauge or an amplifier at the end of its range reads like that. The real {ends} can then be {more}, and they are not in the file. Record the load again with a larger range. If the load was really held at that value, leave the repeats out of the file: a load that stays makes no cycle."));
        }
    }
    (open, look)
}

/// The values of a history file that has its closing line, or what is wrong with it.
pub fn parse(text: &str, column: Option<&str>) -> Result<Vec<f64>, String> {
    full(text, column, End::Needed).map(|h| h.values)
}

/// A history with a value in every row.
fn full(text: &str, column: Option<&str>, end: End) -> Result<History, String> {
    let (h, bad) = read(text, column, end)?;
    refuse(&bad.iter().map(|b| b.1.as_str()).collect::<Vec<_>>())?;
    if h.values.is_empty() { return Err("the history has a header and no value.".into()) }
    Ok(h)
}

/// Why a history with a hole in its time says too little.
fn hole_words(h: &gaps::Hole) -> String {
    format!("{}. A peak in it would not be counted. If the file is a list of peaks and valleys and no recording, leave its column of time out.", h.words(""))
}

/// The same for a check that can say Not checked: a row with a time and a blank value is a sample that is missing, and it is told
/// in `empty`, and a file without its closing line in `unclosed`, unless `whole` states that it is whole. All else that cannot be
/// read is refused as in [`parse`].
pub fn history(text: &str, column: Option<&str>, whole: bool) -> Result<History, String> {
    let (mut h, bad) = read(text, column, if whole { End::Stated } else { End::Asked })?;
    refuse(&bad.iter().filter(|b| !b.0).map(|b| b.1.as_str()).collect::<Vec<_>>())?;
    if h.values.is_empty() { return Err("the history has a header and no value.".into()) }
    h.empty = bad.iter().filter(|b| b.0).map(|b| b.2).collect();
    Ok(h)
}

fn refuse(bad: &[&str]) -> Result<(), String> {
    if bad.is_empty() { return Ok(()) }
    let shown = bad.iter().take(5).copied().collect::<Vec<_>>().join("; ");
    Err(format!("{} value{} in the history cannot be read: {shown}{}. The history has a gap there, and counting across it would make cycles that did not happen. Nothing was skipped.", bad.len(), if bad.len() == 1 { "" } else { "s" }, if bad.len() > 5 { "; and more" } else { "" }))
}

/// What cannot be read: whether only the value is blank in a row that has other cells, the words, and the line.
type Unread = (bool, String, usize);

fn read(text: &str, column: Option<&str>, end: End) -> Result<(History, Vec<Unread>), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim_end_matches('\r'))).collect();
    // Blank lines at the very end are no part of the history.
    let mut ended = text.ends_with('\n');
    while lines.last().is_some_and(|l| l.1.trim().is_empty()) { lines.pop(); ended = true; }
    let Some(last) = lines.last().copied() else { return Err("the file is empty.".into()) };
    let (mut unclosed, mut stated) = (None, false);
    // A spreadsheet writes the separators of its empty cells behind the closing line.
    let close = last.1.trim_end_matches([',', ';', '\t', ' ']).trim().trim_matches('"');
    if close.eq_ignore_ascii_case(END) {
        lines.pop();
    } else if end == End::Needed {
        return Err(format!("add the line \"{END}\" at the end of the file. Without it the file may be cut."));
    } else if close.to_ascii_lowercase().starts_with("end of") && (ended || end == End::Stated) {
        return Err(format!("line {}: write the closing line as \"{END}\". The file has \"{}\".", last.0, last.1.trim()));
    } else if end == End::Stated {
        stated = true;
    } else {
        let mut why = format!("The history has no closing line, so it cannot be determined whether the file was cut off. If the file is whole, add the line \"{END}\" at its end, or use --whole.");
        // The number in a line without its end may be a part of a number.
        if !ended {
            lines.pop();
            why += &format!(" Line {} has no line end and was not counted.", last.0);
        }
        unclosed = Some(why);
    }
    if lines.is_empty() { return Err("the history has no value.".into()) }
    // A line with a semicolon or a tab has its commas inside the numbers: "0;240,5" is 0 and 240,5, and not "0;240" and 5.
    let delim = [';', '\t', ','].into_iter().find(|d| lines[0].1.contains(*d));
    let split = |l: &str| -> Vec<String> { match delim { Some(d) => l.split(d).map(|c| c.trim().trim_matches('"').to_string()).collect(), None => vec![l.trim().trim_matches('"').to_string()] } };
    let first = split(lines[0].1);
    let header = heading(&first);
    let col = match (column, first.len()) {
        (Some(c), _) => match c.parse::<usize>() {
            Ok(n) if n >= 1 && n <= first.len() => n - 1,
            Ok(_) => return Err(format!("column {c} is not there: the file has {} columns.", first.len())),
            Err(_) => match called(if header { &first[..] } else { &[] }, |h| h.eq_ignore_ascii_case(c.trim()))[..] {
                [one] => one,
                [] if header => return Err(format!("no column is called \"{c}\". The columns are: {}.", first.join(", "))),
                [] => return Err(format!("no column is called \"{c}\": the file has no heading. Say which column with --column N.")),
                ref hits => return Err(several(&first, hits)),
            },
        },
        (None, 1) => 0,
        (None, _) => {
            let names = ["load", "strain", "value", "stress", "force"];
            let hits = called(if header { &first[..] } else { &[] }, |h| names.contains(&h.to_lowercase().as_str()));
            if hits.len() > 1 { return Err(several(&first, &hits)) }
            if hits.is_empty() { return Err("the file has several columns and none is named load, strain, value, stress or force. Say which one with --column NAME or --column N.".into()) }
            hits[0]
        }
    };
    let (mut values, mut at) = (vec![], vec![]);
    let mut bad: Vec<Unread> = vec![];
    // The column of time, in any unit: only how even it runs is asked.
    let clock = if header { first.iter().enumerate().position(|(i, h)| i != col && clock_name(h)) } else { None };
    let mut time: Vec<(usize, String)> = vec![];
    for (n, l) in lines.iter().skip(header as usize) {
        let cells = split(l);
        if cells.len() != first.len() && !l.trim().is_empty() {
            bad.push((false, format!("line {n}: {} cells where the first line has {} (a decimal comma?)", cells.len(), first.len()), *n));
            continue;
        }
        let cell = cells.get(col).map(String::as_str).unwrap_or("");
        if let Some(t) = clock.and_then(|c| cells.get(c)) { time.push((*n, t.clone())) }
        match cell.parse::<f64>() {
            _ if cell.is_empty() => bad.push((cells.iter().any(|c| !c.is_empty()), format!("line {n}: the value is blank"), *n)),
            Ok(v) if v.is_finite() => {
                values.push(v);
                at.push(*n);
            }
            _ if cell.replacen(',', ".", 1).parse::<f64>().is_ok() => bad.push((false, format!("line {n}: \"{cell}\" is not a number (a decimal comma? Export the file with decimal points)"), *n)),
            _ => bad.push((false, format!("line {n}: \"{cell}\" is not a number"), *n)),
        }
    }
    // A few corners written down by hand have a time and no even step.
    let hole = match gaps::times(&time.iter().map(|t| t.1.as_str()).collect::<Vec<&str>>()) {
        Ok(t) if gaps::by_hand(&t) => None,
        Ok(t) => gaps::first(&t).as_ref().map(hole_words),
        Err(i) => Some(format!("The time in line {} is blank, goes back or is no time, so samples that are missing would not be seen. If the file is a list of peaks and valleys and no recording, leave its column of time out.", time[i].0)),
    };
    let heading = header.then(|| lines[0].1.trim().to_string());
    let named = header.then(|| first[col].clone());
    Ok((History { values, empty: vec![], hole, lines: at, time, heading, named, unclosed, stated }, bad))
}

/// Peaks and valleys, with the first and the last point kept, and equal neighbours made one.
fn reversals(v: &[f64]) -> Vec<f64> {
    let mut d: Vec<f64> = vec![];
    for x in v { if d.last() != Some(x) { d.push(*x) } }
    if d.len() < 3 { return d }
    let mut r = vec![d[0]];
    for k in 1..d.len() - 1 {
        if (d[k] - d[k - 1]) * (d[k + 1] - d[k]) < 0. { r.push(d[k]) }
    }
    r.push(d[d.len() - 1]);
    r
}

pub fn count(values: &[f64], residue: Residue) -> Counted {
    let rev = reversals(values);
    let mut cycles = vec![];
    let mut stack: Vec<f64> = vec![];
    let mut add = |a: f64, b: f64, count: f64, out: &mut Vec<Cycle>| out.push(Cycle { range: (a - b).abs(), mean: (a + b) / 2., count });
    for p in &rev {
        stack.push(*p);
        while stack.len() >= 3 {
            let n = stack.len();
            let (a, b, c) = (stack[n - 3], stack[n - 2], stack[n - 1]);
            let (x, y) = ((c - b).abs(), (b - a).abs());
            if x < y { break }
            if n == 3 {
                add(a, b, 0.5, &mut cycles);
                stack.remove(0);
            } else {
                add(a, b, 1., &mut cycles);
                stack.drain(n - 3..n - 1);
            }
        }
    }
    let w = if residue == Residue::Half { 0.5 } else { 1. };
    let mut residue_count = 0.;
    for pair in stack.windows(2) {
        add(pair[0], pair[1], w, &mut cycles);
        residue_count += w;
    }
    Counted { points: values.len(), reversals: rev.len(), cycles, residue_count }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = USAGE;
    if crate::job::asks_help(args) {
        return (format!("{USAGE}\nThe cycles of a recorded load or strain, by the three-point rule.\n\n{FILE_HELP}\nExit codes: 0 counted, 2 refused, 5 not checked.\n"), String::new(), 0);
    }
    let (mut file, mut residue, mut column, mut js, mut whole, mut it) = (None, Residue::Half, None, false, false, args.iter());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--whole" => whole = true,
            "--residue" => match it.next().map(String::as_str) { Some("half") => residue = Residue::Half, Some("full") => residue = Residue::Full, _ => return bad(format!("--residue is half or full.\n{usage}")) },
            "--column" => match it.next() { Some(c) => column = Some(c.clone()), None => return bad(format!("--column needs a name or a number.\n{usage}")) },
            f if !f.starts_with("--") && file.is_none() => file = Some(f.to_string()),
            _ => return bad(usage.to_string()),
        }
    }
    let Some(file) = file else { return bad(format!("one file is needed.\n{usage}")) };
    let text = match quarter_report::read_file(&file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let h = match full(&text, column.as_deref(), if whole { End::Stated } else { End::Asked }) { Ok(h) => h, Err(e) => return bad(format!("{file}: {e}")) };
    let (cut, look) = flat_words(&h);
    let History { values, hole, heading: top, unclosed, stated, .. } = h;
    let c = count(&values, residue);
    if c.cycles.iter().any(|x| !x.range.is_finite() || !x.mean.is_finite()) { return bad(format!("{file}: the values are too large: a range is not a number.")) }
    let total: f64 = c.cycles.iter().map(|x| x.count).sum();
    let open = if c.cycles.is_empty() { Some("The history is one value, or the same value again and again, so there is no cycle to count. One point is not a history.".to_string()) } else { Some(unclosed.into_iter().chain(hole).chain(cut).collect::<Vec<String>>().join(" ")).filter(|w| !w.is_empty()) };
    let code = if open.is_some() { 5 } else { 0 };
    let largest = c.cycles.iter().map(|x| x.range).fold(0., f64::max);
    if js {
        let list: Vec<_> = c.cycles.iter().map(|x| json!({"range": x.range, "mean": x.mean, "count": x.count})).collect();
        let v = json!({"heading": top, "points": c.points, "reversals": c.reversals, "residue": match residue { Residue::Half => "half", Residue::Full => "full" }, "residue_treatment": residue.word(), "cycles_total": total, "largest_range": largest, "cycles": list, "not_checked": open, "look_at": look, "stated_whole": stated, "exit": code});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let n = quarter_units::number;
    let mut t = format!("Rainflow count of {} points ({} peaks and valleys), in the unit of the file\nResidue counted as {}\n", c.points, c.reversals, residue.word());
    if let Some(h) = &top { t += &format!("The first line, \"{h}\", was read as the heading\n") }
    if stated { t += STATED }
    t += &format!("{} cycles in all ({} of them from the residue), largest range {}\n", n(total), n(c.residue_count), n(largest));
    let mut sorted = c.cycles.clone();
    sorted.sort_by(|a, b| b.range.total_cmp(&a.range));
    for x in sorted.iter().take(10) { t += &format!("  range {}, mean {}, count {}\n", n(x.range), n(x.mean), n(x.count)) }
    if sorted.len() > 10 { t += &format!("  and {} more: use --json for all of them\n", sorted.len() - 10) }
    for l in &look { t += &format!("Look at this: {l}\n") }
    if let Some(o) = &open { t += &format!("Not checked: {o}\n") }
    (t, String::new(), code)
}
