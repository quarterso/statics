//! Row 26: the title block of a drawing, its list of changes, and who drew, checked and approved it: `statics title-block FILE.title [--json]`.
//!
//! ```text
//! statics title block 1
//! part number = BR-10
//! title = Bracket
//! revision = B
//! material = 6061-T6, AMS 4027
//! scale = 1:1
//! projection = third                    or first
//! sheet = A3                            A4 to A0, lying
//! general tolerance = ISO 2768-m
//! drafter = Ann Poe, 2026-12-20
//! checker = Bo Lund, 2026-12-21
//! approver = Cy Dent, 2026-12-22
//! change = A: first issue, 2026-12-01, Ann Poe
//! change = B: hole 6 to 8 mm, 2026-12-20, Ann Poe
//! exported = B: bracket.step, SHA-256        written by the window: the part that revision B was exported from
//! end of the title block
//! ```
//! A line that nobody filled in says NOT ENTERED. It is drawn like that, and is Not checked. `statics part-drawing` draws it onto the sheet. A name here is typed: it is no signature. `statics release` keeps the record of an approval with the file that was approved.

use crate::bom::revision_order;
use crate::field::{self, Book, Got};
use crate::job::{self, Job};
use crate::shop::{fail, pass, says_nothing};
use crate::verdict::Check;

pub const HEADER: &str = "statics title block 1";
pub const END: &str = "end of the title block";
const KNOWN: &str = "part number, title, revision, material, scale, projection, sheet, general tolerance, drafter, checker, approver, change, exported";
/// What stands on the sheet and in the file where nobody entered anything.
pub const GAP: &str = "NOT ENTERED";
/// The sheets that are known, lying, with their width and height in mm.
pub const SHEETS: [(&str, (f64, f64)); 5] = [("A4", (297., 210.)), ("A3", (420., 297.)), ("A2", (594., 420.)), ("A1", (841., 594.)), ("A0", (1189., 841.))];

/// A name and a date.
pub type Who = (String, String);

pub struct Change {
    pub revision: String,
    pub what: String,
    pub who: Who,
}

/// The part that a revision was exported from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub revision: String,
    pub file: String,
    pub sha256: String,
}

pub struct Title {
    pub number: String,
    pub title: String,
    pub revision: String,
    pub material: String,
    pub tolerance: String,
    /// Paper to part: 1:2 is 0.5.
    pub scale: f64,
    pub scale_text: String,
    pub third: bool,
    pub sheet: String,
    /// Wide and high, in mm.
    pub size: (f64, f64),
    pub drafter: Option<Who>,
    pub checker: Option<Who>,
    pub approver: Option<Who>,
    pub changes: Vec<Change>,
    pub exported: Option<Exported>,
}

/// Paper to part, out of a text such as 1:2. None when it is no such text.
pub fn scale_of(text: &str) -> Option<f64> {
    let (a, z) = text.split_once(':')?;
    let s = a.trim().parse::<f64>().ok()? / z.trim().parse::<f64>().ok()?;
    (s.is_finite() && s > 0.).then_some(s)
}

/// Wide and high of a sheet by its name, in mm.
pub fn paper(name: &str) -> Option<(f64, f64)> {
    SHEETS.iter().find(|s| s.0 == name).map(|s| s.1)
}

impl Title {
    /// Not yet drawn, checked and approved by somebody each.
    pub fn is_draft(&self) -> bool {
        self.drafter.is_none() || self.checker.is_none() || self.approver.is_none()
    }

    /// The names of the lines that nobody filled in, or with a word that holds the place, such as TBD. A revision "-" is a first issue.
    pub fn gaps(&self) -> Vec<&'static str> {
        [("part number", &self.number), ("title", &self.title), ("revision", &self.revision), ("material", &self.material), ("general tolerance", &self.tolerance)].into_iter().filter(|f| f.1 == GAP || (says_nothing(f.1) && !(f.0 == "revision" && f.1 == "-"))).map(|f| f.0).collect()
    }

    /// What is said when this revision was exported from the file of this name, and that file is another one now.
    pub fn moved_on(&self, file: &str, sha256: &str) -> Option<String> {
        self.exported.as_ref().filter(|e| e.revision == self.revision && e.file == file && e.sha256 != sha256).map(|e| format!("the part has changed since revision {} was exported. Enter a new revision.", e.revision))
    }
}

/// Whether these are a name and a day such as 2026-12-20.
pub fn is_who(name: &str, date: &str) -> bool {
    !name.trim().is_empty() && quarter_markup::good_date(date.trim()) && date.trim().len() == 10
}

fn who(g: &Got, name: &str, date: &str) -> Result<Who, String> {
    let (name, date) = (name.trim(), date.trim());
    if !is_who(name, date) {
        return Err(format!("line {}: a name and a date such as 2026-12-20 are needed, not \"{name}, {date}\".", g.0));
    }
    Ok((name.to_string(), date.to_string()))
}

pub fn read(text: &str) -> Result<Title, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "title block")?);
    let need = |b: &mut Book, k: &str| -> Result<String, String> {
        let g = b.need(k, "A drawing without it cannot be told from another.")?;
        if g.1.is_empty() { Err(format!("line {}: {k} is empty.", g.0)) } else { Ok(g.1) }
    };
    let (number, title, revision, material, tolerance) = (need(&mut b, "part number")?, need(&mut b, "title")?, need(&mut b, "revision")?, need(&mut b, "material")?, need(&mut b, "general tolerance")?);
    let scale_text = need(&mut b, "scale")?;
    let scale = scale_of(&scale_text).ok_or("the scale is as in 1:2 or 5:1.")?;
    let third = match need(&mut b, "projection")?.to_lowercase().as_str() {
        "third" => true,
        "first" => false,
        o => return Err(format!("the projection is third or first, not \"{o}\".")),
    };
    let sheet = need(&mut b, "sheet")?.to_uppercase();
    let size = paper(&sheet).ok_or_else(|| format!("the sheet \"{sheet}\" is not known: A4 to A0."))?;
    let mut person = |k: &str| -> Result<Option<Who>, String> {
        b.once(k)?.filter(|g| !g.1.is_empty()).map(|g| { let (n, d) = g.1.rsplit_once(',').ok_or_else(|| format!("line {}: {k} is a name, a comma and a date.", g.0))?; who(&g, n, d) }).transpose()
    };
    let (drafter, checker, approver) = (person("drafter")?, person("checker")?, person("approver")?);
    let mut changes = vec![];
    for g in b.many("change") {
        let parts = g.1.split_once(':').and_then(|(r, rest)| { let (rest, n) = rest.rsplit_once(',')?; let (what, d) = rest.rsplit_once(',')?; Some((r.trim(), what.trim(), d, n)) });
        let Some((r, what, d, n)) = parts.filter(|p| !p.0.is_empty() && !p.1.is_empty()) else { return Err(format!("line {}: a change is REVISION: what changed, date, name.", g.0)) };
        changes.push(Change { revision: r.to_string(), what: what.to_string(), who: who(&g, n, d)? });
    }
    let exported = b.once("exported")?.map(|g| {
        let parts = g.1.split_once(':').and_then(|(r, rest)| rest.rsplit_once(',').map(|(f, h)| (r.trim(), f.trim(), h.trim())));
        parts.filter(|p| !p.0.is_empty() && !p.1.is_empty() && p.2.len() == 64 && p.2.chars().all(|c| c.is_ascii_hexdigit())).map(|(r, f, h)| Exported { revision: r.to_string(), file: f.to_string(), sha256: h.to_lowercase() }).ok_or_else(|| format!("line {}: exported is REVISION: the file of the part, its SHA-256.", g.0))
    }).transpose()?;
    b.finish(KNOWN)?;
    Ok(Title { number, title, revision, material, tolerance, scale, scale_text, third, sheet, size, drafter, checker, approver, changes, exported })
}

/// What is wrong or missing in it.
pub fn judge(t: &Title, j: &mut Job) {
    let gaps = t.gaps();
    if !gaps.is_empty() {
        j.checks.push(Check::not_checked("the title block is filled in", format!("nobody entered the {}.", gaps.join(", the "))));
    }
    let same = |a: &str, b: &str| a.split_whitespace().collect::<String>().eq_ignore_ascii_case(&b.split_whitespace().collect::<String>());
    let name = "drawn, checked and approved";
    let all = [("drafter", &t.drafter), ("checker", &t.checker), ("approver", &t.approver)];
    let gone: Vec<&str> = all.iter().filter(|p| p.1.is_none()).map(|p| p.0).collect();
    let named: Vec<(&str, &Who)> = all.iter().filter_map(|p| p.1.as_ref().map(|w| (p.0, w))).collect();
    let twice = named.iter().enumerate().find_map(|(i, a)| named[..i].iter().find(|b| same(&a.1.0, &b.1.0)).map(|b| format!("{} is {} and {}", a.1.0, b.0, a.0)));
    // Dates of this form stand in the order of their letters.
    let back = named.windows(2).find(|w| w[0].1.1 > w[1].1.1).map(|w| format!("the {} signed on {}, before the {} on {}", w[1].0, w[1].1.1, w[0].0, w[0].1.1));
    j.checks.push(match (twice, back) {
        (Some(w), _) | (_, Some(w)) => fail(name, w),
        _ if named.iter().any(|p| says_nothing(&p.1.0)) => Check::not_checked(name, "a name is TBD, unknown or the like: that is nobody."),
        _ if !gone.is_empty() => Check::not_checked(name, format!("no {} yet: the drawing is a draft.", gone.join(" and no "))),
        _ => pass(name, named.iter().map(|p| format!("{} {} on {}", p.0, p.1.0, p.1.1)).collect::<Vec<_>>().join(", ")),
    });
    let name = "revision and its list of changes";
    let mut wrong = vec![];
    for w in t.changes.windows(2) {
        match revision_order(&w[0].revision, &w[1].revision) {
            Some(std::cmp::Ordering::Less) => {}
            _ => wrong.push(format!("{} does not follow {}", w[1].revision, w[0].revision)),
        }
        if w[0].who.1 > w[1].who.1 {
            wrong.push(format!("{} is older than {}", w[1].revision, w[0].revision));
        }
    }
    match t.changes.last() {
        None => wrong.push("no change is listed, not even the first issue".into()),
        Some(l) if l.revision != t.revision => wrong.push(format!("the title says {} and the last change is {}", t.revision, l.revision)),
        Some(l) if t.checker.iter().chain(&t.approver).any(|a| a.1 < l.who.1) => wrong.push("it was checked or approved before its last change".into()),
        _ => {}
    }
    j.checks.push(if wrong.is_empty() { pass(name, format!("revision {}, {} changes", t.revision, t.changes.len())) } else { fail(name, wrong.join("; ")) });
}

pub fn run(text: &str) -> Result<Job, String> {
    let t = read(text)?;
    let mut j = Job::new(format!("Title block of {} {}", t.number, t.title));
    judge(&t, &mut j);
    t.changes.iter().for_each(|c| j.lines.push(format!("[change {}] {}, {} by {}", c.revision, c.what, c.who.1, c.who.0)));
    j.notes.push("A typed name is no signature: `statics release` keeps the record of an approval with the file that was approved.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("title-block", argv, run)
}
