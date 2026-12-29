//! A design review kept as plain text beside the part, so that Git shows each change: `statics review FILE.review`.
//!
//! ```text
//! Statics review 1
//! title = Preliminary design review of the bracket
//! part = Bracket B-12, revision C
//! entry: met | Requirements are signed off | Anna K | 2026-12-01
//! exit: open | The stress check of the bracket is held | |
//! decision: Use 6061-T6 and not 7075 | Anna K | 2026-12-03
//! point: open | Ask the supplier for the anodizing thickness | Morgan | 2026-12-20
//! end of the review
//! ```
//!
//! A review is finished only when every entry criterion and every exit criterion is met and no open point is left. A criterion that
//! is met names who met it and when. A review with no exit criterion cannot be finished, as nothing is then asked of it.

use serde_json::json;

pub const HEADER: &str = "Statics review 1";
pub const END: &str = "end of the review";

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub line: usize,
    pub done: bool,
    pub text: String,
    pub who: String,
    pub when: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub line: usize,
    pub text: String,
    pub who: String,
    pub when: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub title: String,
    pub part: String,
    pub entry: Vec<Item>,
    pub exit: Vec<Item>,
    pub decisions: Vec<Decision>,
    pub points: Vec<Item>,
}

/// A date as ISO 8601 writes it, and one that exists.
pub fn date_ok(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 { return false }
    let (y, m, d) = (p[0], p[1], p[2]);
    if y.len() != 4 || m.len() != 2 || d.len() != 2 || ![y, m, d].iter().all(|x| x.bytes().all(|b| b.is_ascii_digit())) { return false }
    let (y, m, d): (u32, u32, u32) = (y.parse().unwrap(), m.parse().unwrap(), d.parse().unwrap());
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => if leap { 29 } else { 28 }, _ => return false };
    y >= 1900 && d >= 1 && d <= days
}

impl Review {
    pub fn parse(text: &str) -> Result<Review, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
        let Some((_, first)) = lines.first() else { return Err("the review is empty.".into()) };
        if *first != HEADER { return Err(format!("line {}: a review begins with \"{HEADER}\".", lines[0].0)) }
        let Some((_, last)) = lines.last() else { unreachable!() };
        if !last.eq_ignore_ascii_case(END) { return Err(format!("the review does not end with the line \"{END}\", so it may be cut.")) }
        let mut r = Review::default();
        let (mut got_title, mut got_part) = (false, false);
        for (n, l) in &lines[1..lines.len() - 1] {
            let n = *n;
            // "entry: met | safety factor = 2 | ..." is an entry: only a line with no colon before its = is a title or a part.
            if let Some((k, v)) = l.split_once('=').filter(|(k, _)| !k.contains(':')) {
                let (k, v) = (k.trim(), v.trim());
                let (slot, seen) = match k {
                    "title" => (&mut r.title, &mut got_title),
                    "part" => (&mut r.part, &mut got_part),
                    _ => return Err(format!("line {n}: \"{k}\" is not known. Known: title, part.")),
                };
                if *seen { return Err(format!("line {n}: \"{k}\" is there twice.")) }
                if v.is_empty() { return Err(format!("line {n}: \"{k}\" is blank.")) }
                *slot = v.to_string();
                *seen = true;
                continue;
            }
            let Some((kind, rest)) = l.split_once(':') else { return Err(format!("line {n}: not understood: \"{l}\".")) };
            let f: Vec<&str> = rest.split('|').map(str::trim).collect();
            let need = |count: usize, shape: &str| if f.len() == count { Ok(()) } else { Err(format!("line {n}: {} has {} parts, and the form is \"{shape}\".", kind.trim(), f.len())) };
            match kind.trim() {
                k @ ("entry" | "exit") => {
                    need(4, &format!("{k}: met or open | what | who | when"))?;
                    let done = match f[0] { "met" => true, "open" => false, o => return Err(format!("line {n}: the state \"{o}\" is not met or open.")) };
                    let item = Item { line: n, done, text: f[1].to_string(), who: f[2].to_string(), when: f[3].to_string() };
                    Self::item_ok(&item, "what is met")?;
                    if k == "entry" { r.entry.push(item) } else { r.exit.push(item) }
                }
                "decision" => {
                    need(3, "decision: what | who | when")?;
                    let d = Decision { line: n, text: f[0].to_string(), who: f[1].to_string(), when: f[2].to_string() };
                    if d.text.is_empty() { return Err(format!("line {n}: a decision says what was decided.")) }
                    if d.who.is_empty() { return Err(format!("line {n}: the decision \"{}\" has no one who decided it.", d.text)) }
                    if !date_ok(&d.when) { return Err(format!("line {n}: the decision \"{}\" has no date, or \"{}\" is not one (year-month-day, such as 2026-12-03).", d.text, d.when)) }
                    r.decisions.push(d);
                }
                "point" => {
                    need(4, "point: open or closed | what | who | when")?;
                    let done = match f[0] { "closed" => true, "open" => false, o => return Err(format!("line {n}: the state \"{o}\" is not open or closed.")) };
                    let item = Item { line: n, done, text: f[1].to_string(), who: f[2].to_string(), when: f[3].to_string() };
                    Self::item_ok(&item, "what is closed")?;
                    if !item.done && item.who.is_empty() { return Err(format!("line {n}: the open point \"{}\" has no one who is to close it.", item.text)) }
                    r.points.push(item);
                }
                other => return Err(format!("line {n}: \"{other}\" is not known. Known: entry, exit, decision, point.")),
            }
        }
        if !got_title || !got_part { return Err(format!("the review has no {}.", if got_title { "part" } else if got_part { "title" } else { "title and part" })) }
        for (name, items) in [("entry", &r.entry), ("exit", &r.exit), ("point", &r.points)] {
            for (i, a) in items.iter().enumerate() {
                if let Some(b) = items[..i].iter().find(|b| b.text.eq_ignore_ascii_case(&a.text)) { return Err(format!("line {}: the {name} \"{}\" is there already, on line {}.", a.line, a.text, b.line)) }
            }
        }
        Ok(r)
    }

    /// A line that says it is done names who did it and when. A date, where there is one, is a real one.
    fn item_ok(i: &Item, what: &str) -> Result<(), String> {
        if i.text.is_empty() { return Err(format!("line {}: say what the line is about.", i.line)) }
        if i.done && (i.who.is_empty() || i.when.is_empty()) { return Err(format!("line {}: \"{}\" says {what} and does not say who and when.", i.line, i.text)) }
        if !i.when.is_empty() && !date_ok(&i.when) { return Err(format!("line {}: \"{}\" is not a date (year-month-day, such as 2026-12-03).", i.line, i.when)) }
        Ok(())
    }

    /// Why it is not finished. Empty when it is.
    pub fn open(&self) -> Vec<String> {
        let mut v = vec![];
        if self.entry.is_empty() { v.push("there is no entry criterion, so it is not known that the review could begin".to_string()) }
        if self.exit.is_empty() { v.push("there is no exit criterion, so nothing says what finishes it".to_string()) }
        v.extend(self.entry.iter().filter(|i| !i.done).map(|i| format!("entry criterion open: {}", i.text)));
        v.extend(self.exit.iter().filter(|i| !i.done).map(|i| format!("exit criterion open: {}", i.text)));
        v.extend(self.points.iter().filter(|i| !i.done).map(|i| format!("open point: {} (to be closed by {})", i.text, i.who)));
        v
    }

    pub fn finished(&self) -> bool {
        self.open().is_empty()
    }

    pub fn told(&self, js: bool) -> String {
        let open = self.open();
        let met = |v: &[Item]| v.iter().filter(|i| i.done).count();
        if js {
            let items = |v: &[Item]| -> Vec<_> { v.iter().map(|i| json!({"line": i.line, "met": i.done, "text": i.text, "who": i.who, "when": i.when})).collect() };
            let dec: Vec<_> = self.decisions.iter().map(|d| json!({"line": d.line, "text": d.text, "who": d.who, "when": d.when})).collect();
            return format!("{:#}\n", json!({"title": self.title, "part": self.part, "finished": open.is_empty(), "why_not": open, "entry": items(&self.entry), "exit": items(&self.exit), "decisions": dec, "points": items(&self.points), "exit_code": if open.is_empty() { 0 } else { 5 }}));
        }
        let mut s = format!("{} ({})\n", self.title, self.part);
        s += &format!("Entry criteria: {} of {} met\n", met(&self.entry), self.entry.len());
        s += &format!("Exit criteria: {} of {} met\n", met(&self.exit), self.exit.len());
        s += &format!("Decisions: {}\n", self.decisions.len());
        for d in &self.decisions { s += &format!("  {}, {}: {}\n", d.when, d.who, d.text) }
        s += &format!("Open points: {} of {}\n", self.points.iter().filter(|i| !i.done).count(), self.points.len());
        if open.is_empty() {
            s + "FINISHED: every entry and exit criterion is met and no point is open.\n"
        } else {
            s + &format!("NOT FINISHED:\n{}", open.iter().map(|o| format!("  {o}\n")).collect::<String>())
        }
    }
}

const NEW: &str = "Statics review 1\n# One line for each thing. Fields are split by | . A date is year-month-day.\n# entry or exit: met or open | what | who | when   (a met line names who and when)\n# decision: what | who | when\n# point: open or closed | what | who | when   (an open point names who closes it)\ntitle = Design review of the part\npart = Name and revision of the part\nentry: open | The requirements are signed off | |\nexit: open | The calculations of the part are held | |\nend of the review\n";

/// `statics review FILE [--json]` reads one, `statics review new FILE` writes an empty one that is not finished. Exit 0 finished,
/// 5 not finished, 2 for what cannot be read.
pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics review FILE.review [--json]\n       statics review new FILE.review\n";
    if args.first().is_some_and(|a| a == "new") {
        let [_, file] = args else { return bad(format!("new needs one file name.\n{usage}")) };
        if !file.to_lowercase().ends_with(".review") { return bad(format!("{file}: the file must end in .review.")) }
        if std::path::Path::new(file).exists() { return bad(format!("{file} is there already, and was left as it is.")) }
        return match std::fs::write(file, NEW) {
            Ok(()) => (format!("Saved {file}. It is not finished: its criteria are open.\n"), String::new(), 0),
            Err(e) => bad(format!("{file}: {e}")),
        };
    }
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") { return bad(format!("{file} is not known.\n{usage}")) }
    let text = match quarter_report::read_text(file, crate::LARGEST_FILE) {
        Ok(t) => t,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    match Review::parse(&text) {
        Ok(r) => {
            let code = if r.finished() { 0 } else { 5 };
            (r.told(js), String::new(), code)
        }
        Err(e) => bad(format!("{file}: {e}")),
    }
}
