//! Rows 134 and 135: from the drawing to the inspection.
//!
//! `statics first-article FILE.fai [--to FOLDER] [--json]`: every requirement of a text DXF or a PDF drawing gets a number and a balloon, and the
//! measured results are held against it, in three tables laid out after the forms of AS9102 (part numbers, materials and processes,
//! characteristics). The standard is sold and was not opened: compare the layout with the forms that your customer wants.
//! `statics inspection-plan FILE.inspection [--to PLAN.csv] [--json]`: an instrument and a number of samples for every requirement.
//!
//! ```text
//! statics first article 1                                       statics inspection plan 1
//! part number = 4711-20                                         drawing = plate.dxf
//! part name = plate                                             general length = 0.2 mm
//! revision = C                                                  instrument = caliper: measures length + diameter, range 0 mm to 150 mm, uncertainty 0.02 mm
//! serial number = 001                                           instrument = go gauge: measures thread
//! report number = FAI-9                                         accuracy ratio = 4
//! drawing = plate.dxf                                           lot = 200
//! note layer = NOTES                                            class = critical: numbers 2 + 5, confidence 95 %, reliability 99 %
//! general length = 0.2 mm          (+ and -, for sizes          class = rest: confidence 90 %, reliability 90 %
//! general angle = 0.5 deg           with no tolerance)          end of the inspection
//! material = 7075-T6: certificate C-88
//! process = anodise: specification A-1, by Shop 3, certificate C-90
//! results = measured.csv           number,value,unit,instrument,nonconformance ... end of the results
//! end of the first article
//! ```
//! A PDF does not say which of its words are sizes, nor its unit. Every piece of text gets a number, but for the parts that you leave out, and
//! what cannot be told from the words is typed:
//! ```text
//! drawing = plate.pdf
//! drawing unit = mm
//! leave out = title block: page 1, box 0.55 0.85 1 1          in parts of the page, from its upper left corner
//! read = 7: kind flatness, from 0 mm, to 0.05 mm               a number that stands in a tolerance frame
//! read = 8: kind basic                                         a size in a box
//! counted by eye = 14                                          how many requirements a person counts on the drawing
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use quarter_units::{number, units, Kind};

use crate::dxfneeds::{self, Drawing, Item, Need, What};
use crate::field::{self, Book};
use crate::job::{all_of, asks_help, read_text, Job};
use crate::papers::{clean, page, table};
use crate::roundout::{named, need};
use crate::shop::{fail, pass, says_nothing, write_new};
use crate::tab;
use crate::verdict::{bad, parse_args, percent, Check};

/// The file of the help and of the guide, and the table of results that it names.
pub const EXAMPLE: &str = "statics first article 1
part number = 4711-20
part name = plate
revision = C
serial number = 001
report number = FAI-9
drawing = plate.dxf
note layer = NOTES
general length = 0.2 mm
general angle = 0.5 deg
material = 7075-T6: certificate C-88
process = anodise: specification A-1, by Shop 3, certificate C-90
results = plate-results.csv
signed = Ann Poe, 2026-12-20
end of the first article
";
pub const EXAMPLE_RESULTS: &str = "number,value,unit,instrument,nonconformance
1,50.03,mm,caliper 7,
2,6.61,mm,pins,
end of the results
";
const USAGE: &str = "usage: statics first-article FILE.fai [--to FOLDER] [--json]";
const KNOWN: &str = "part number, part name, revision, serial number, report number, drawing, drawing unit, note layer, leave out, read, counted by eye, general length, general angle, material, process, functional test, results, signed";

fn help() -> String {
    format!("{USAGE}

Numbers every requirement of a drawing and holds the measured results against it. An example of FILE.fai:

{EXAMPLE}
The drawing is a text DXF or a PDF beside the file. A PDF needs drawing unit = mm as well. An example of the results:

{EXAMPLE_RESULTS}
The numbers are those of the balloons. Run it once without the line results: it lists each requirement with its number. Words such as a note get pass
or fail as their value. --to FOLDER writes the ballooned drawing and the tables into a new folder.
")
}

const RESULTS: [(&str, &[&str]); 5] = [("number", &["number", "no", "char", "characteristic"]), ("value", &["value", "result", "measured"]), ("unit", &["unit"]), ("instrument", &["instrument", "gauge", "tool"]), ("nonconformance", &["nonconformance", "ncr"])];

/// The drawing with the general tolerances put to the sizes that have none of their own.
struct Sheet {
    text: String,
    d: Drawing,
    /// The file and its pages, when it is a PDF.
    pdf: Option<(Vec<u8>, Vec<crate::pdf::Page>)>,
    /// How many requirements a person counted.
    counted: Option<usize>,
    /// + and -, in mm and in degrees.
    general: [Option<f64>; 2],
}

fn sheet(b: &mut Book, dir: &Path) -> Result<Sheet, String> {
    let file = b.need("drawing", "The DXF drawing.")?;
    let unit = b.once("drawing unit")?.map(|g| units(&g.1).filter(|u| u.1 == Kind::LENGTH).map(|u| u.0 * 1e3).ok_or_else(|| format!("line {}: the drawing unit is mm or in.", g.0))).transpose()?;
    let layers: Vec<String> = b.many("note layer").into_iter().map(|g| g.1).collect();
    let length = b.once("general length")?.map(|g| field::pos("general length", &g, Kind::LENGTH).map(|v| v * 1e3)).transpose()?;
    let angle = b.once("general angle")?.map(|g| crate::shop::degrees("general angle", g.0, &g.1).and_then(|v| if v > 0. { Ok(v) } else { Err(format!("line {}: the general angle is more than 0.", g.0)) })).transpose()?;
    let path = quarter_engine::reach::beside(dir, &file.1);
    let (mut pdf, mut counted, mut text) = (None, None, String::new());
    let mut d = if file.1.to_lowercase().ends_with(".pdf") {
        let mm = unit.ok_or("a PDF does not say its unit: drawing unit = mm, or in.")?;
        let bytes = quarter_report::read_file(&path, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", file.1))?;
        let pages = crate::pdf::read(&bytes).map_err(|e| format!("{}: {e}", file.1))?;
        let mut out: Vec<dxfneeds::Area> = vec![];
        for g in b.many("leave out") {
            let (_, m) = named(&g, &["page", "box"])?;
            let page = crate::hold::whole("page", need(&m, "page", &g)?, 1, pages.len())?;
            let v: Vec<f64> = need(&m, "box", &g)?.1.split_whitespace().map(|w| field::bare("box", g.0, w)).collect::<Result<_, _>>()?;
            let corners = <[f64; 4]>::try_from(v).ok().filter(|c| c.iter().all(|x| (0. ..=1.).contains(x)) && c[0] < c[2] && c[1] < c[3]).ok_or_else(|| format!("line {}: a box is four numbers from 0 to 1: the upper left corner and the lower right one.", g.0))?;
            out.push(dxfneeds::Area { page, corners });
        }
        let mut d = dxfneeds::from_pdf(&pages, &out, mm);
        let mut told: Vec<usize> = vec![];
        for g in b.many("read") {
            let (n, m) = named(&g, &["kind", "from", "to"])?;
            let n = crate::hold::whole("the number", &(g.0, n), 1, d.items.len().max(1))?;
            if told.contains(&n) {
                return Err(format!("line {}: the number {n} is read twice.", g.0));
            }
            told.push(n);
            let kind = need(&m, "kind", &g)?.1.to_lowercase();
            if kind == "basic" {
                if let Some(i) = d.items.get_mut(n - 1) {
                    i.need = Need::Basic;
                }
                continue;
            }
            let what = match kind.as_str() {
                "length" => What::Length,
                "diameter" => What::Diameter,
                "radius" => What::Radius,
                "angle" => What::Angle,
                k => What::Frame(dxfneeds::frame_name(k).ok_or_else(|| format!("line {}: the kind \"{k}\" is length, diameter, radius, angle, basic, or the name of a geometric tolerance.", g.0))?),
            };
            let q = |k: &str| -> Result<f64, String> {
                let x = need(&m, k, &g)?;
                if what == What::Angle { crate::shop::degrees(k, x.0, &x.1) } else { field::qty(k, x, Kind::LENGTH).map(|v| v * 1e3) }
            };
            let (lo, hi) = (q("from")?, q("to")?);
            if lo > hi {
                return Err(format!("line {}: the limits go from the smaller to the larger one.", g.0));
            }
            if let Some(i) = d.items.get_mut(n - 1) {
                (i.what, i.need) = (what, Need::Limits(lo, hi));
            }
        }
        counted = b.once("counted by eye")?.map(|g| crate::hold::whole("counted by eye", &g, 1, 100_000)).transpose()?;
        pdf = Some((bytes, pages));
        d
    } else {
        text = read_text(&path.to_string_lossy())?;
        dxfneeds::read(&text, &layers, unit).map_err(|e| format!("{}: {e}", file.1))?
    };
    if d.items.is_empty() {
        return Err(format!("{} has no dimension, no tolerance frame and no note that is read.", file.1));
    }
    for i in d.items.iter_mut().filter(|i| i.need == Need::Bare) {
        let by = if i.what == What::Angle { angle } else { length };
        if let (Some(v), Some(t)) = (i.nominal, by) {
            i.need = Need::Limits(v - t, v + t);
        }
    }
    Ok(Sheet { text, d, pdf, counted, general: [length, angle] })
}

fn unit_of(i: &Item) -> &'static str {
    if i.what == What::Angle { "deg" } else { "mm" }
}

fn wanted(i: &Item) -> String {
    let u = unit_of(i);
    let v = match i.need {
        Need::Limits(a, b) => format!("{} to {} {u}", number(a), number(b)),
        Need::Bare => "no tolerance".into(),
        Need::Open => "its tolerance is not read here".into(),
        Need::Basic => "basic, held by its frame".into(),
        Need::Reference => "reference only".into(),
        Need::Words => String::new(),
    };
    let times = if i.times > 1 { format!("{}x ", i.times) } else { String::new() };
    format!("{times}{} [{v}]", i.text).replace(" []", "")
}

/// Whether a result is asked for.
fn counts(i: &Item) -> bool {
    !matches!(i.need, Need::Basic | Need::Reference)
}

/// What the drawing may hold and nobody has seen.
fn open(j: &mut Job, s: &Sheet) {
    j.checks.push(if s.d.closed.is_empty() { pass("the drawing is read whole", format!("{} requirements", s.d.items.len())) } else { Check::not_checked("the drawing is read whole", format!("not looked into: {}. A requirement may stand in there.", s.d.closed.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "))) });
    if s.pdf.is_some() {
        let name = "as many as a person counts";
        let have = s.d.items.len();
        j.checks.push(match s.counted {
            Some(n) if n == have => pass(name, format!("{n} requirements")),
            Some(n) => fail(name, format!("{n} were counted by eye and {have} are read: see which is missing or is none.")),
            None => Check::not_checked(name, format!("{have} are read. Words that were drawn as lines are not seen in a PDF, so count the requirements on it: counted by eye = {have}.")),
        });
    }
    let bare: Vec<String> = s.d.items.iter().enumerate().filter(|(_, i)| i.need == Need::Bare).map(|(n, _)| (n + 1).to_string()).collect();
    if !bare.is_empty() {
        j.checks.push(Check::not_checked("every size has a tolerance", format!("numbers {} have none, and no general tolerance was typed (general length = 0.2 mm, general angle = 0.5 deg).", bare.join(", "))));
    }
    if !s.d.other.is_empty() {
        j.notes.push(format!("Texts on layers that are not named as notes were not looked at: {}. If a requirement stands there, type note layer = NAME.", s.d.other.iter().map(|(l, n)| format!("{l} ({n})")).collect::<Vec<_>>().join(", ")));
    }
    if s.general.iter().any(Option::is_some) {
        j.notes.push("The general tolerance is one + and - for all sizes without their own, as typed. A table by size, such as ISO 2768, has to be typed size by size in the drawing.".into());
    }
}

fn csv(cells: &[String]) -> String {
    let c: Vec<String> = cells.iter().map(|c| if c.contains([',', '"', '\n', ';']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }).collect();
    c.join(",") + "\n"
}

pub struct Package {
    pub job: Job,
    pub files: Vec<(&'static str, Vec<u8>)>,
}

/// A result as it was typed: the number of its requirement, value, unit, instrument and nonconformance, and its line.
type Found = (usize, [String; 4], usize);

/// The lines of materials, processes and tests: which of the three, the name, and what stands behind it.
fn papers_of(b: &mut Book, errs: &mut Vec<String>) -> Vec<(&'static str, String, BTreeMap<String, field::Got>)> {
    let mut out = vec![];
    for (key, asks) in [("material", vec!["certificate"]), ("process", vec!["specification", "by", "certificate"]), ("functional test", vec!["procedure", "certificate"])] {
        for g in b.many(key) {
            if !g.1.contains(':') {
                out.push((key, g.1, BTreeMap::new()));
                continue;
            }
            match named(&g, &asks) {
                Ok((name, v)) => out.push((key, name, v)),
                Err(e) => errs.push(e),
            }
        }
    }
    out
}

/// The table of results. `many` is the number of requirements on the drawing, when it was read.
fn measured(r: &field::Got, dir: &Path, many: Option<usize>, errs: &mut Vec<String>) -> Vec<Found> {
    let read = read_text(&quarter_engine::reach::beside(dir, &r.1).to_string_lossy()).and_then(|t| tab::read(&t, "end of the results", "table of results", &RESULTS).map_err(|e| format!("{}: {e}", r.1)));
    let t = match read {
        Ok(t) => t,
        Err(e) => {
            errs.push(e);
            return vec![];
        }
    };
    if t.at[0].is_none() || t.at[1].is_none() {
        errs.push(format!("{}: the results need the columns number and value.", r.1));
        return vec![];
    }
    let mut out = vec![];
    for row in &t.rows {
        match (t.cell(row, 0).parse::<usize>().ok().filter(|n| *n > 0 && many.is_none_or(|m| *n <= m)), many) {
            (Some(n), _) => out.push((n, [1, 2, 3, 4].map(|k| t.cell(row, k).to_string()), row.line)),
            (None, Some(m)) => errs.push(format!("{}, line {}: \"{}\" is no number of the drawing (1 to {m}).", r.1, row.line, t.cell(row, 0))),
            (None, None) => errs.push(format!("{}, line {}: \"{}\" is no number of a requirement.", r.1, row.line, t.cell(row, 0))),
        }
    }
    out
}

/// One result against its requirement.
fn held(i: &Item, f: &Found, label: &str) -> Result<Check, String> {
    let (n, [value, unit, ..], line) = f;
    let no = |e: String| format!("the results, line {line}: {e}");
    Ok(match i.need {
        Need::Limits(lo, hi) => {
            let v = crate::shared::plain(value, "value").map_err(no)?;
            let u = unit_of(i);
            let v = match (unit.as_str(), i.what == What::Angle) {
                ("deg" | "°", true) => v,
                (_, true) => return Err(no(format!("number {n} is an angle: its unit is deg."))),
                (w, false) => v * units(w).filter(|x| x.1 == Kind::LENGTH && !w.is_empty()).ok_or_else(|| no(format!("number {n} is a length: the unit \"{w}\" is none.")))?.0 * 1e3,
            };
            let told = format!("{} {u}, wanted {} to {} {u}", number(v), number(lo), number(hi));
            // The nearer of the two limits.
            if v - lo < hi - v { Check::at_least(label, v, lo, u, told) } else { Check::at_most(label, v, hi, u, told) }
        }
        _ => match value.to_lowercase().as_str() {
            "pass" | "ok" | "conforms" => pass(label, format!("judged as met: {}", i.text)),
            "fail" | "not ok" => fail(label, format!("judged as not met: {}", i.text)),
            _ => Check::not_checked(label, format!("\"{value}\" cannot be held against anything. Wanted: {}. Write pass or fail for words.", wanted(i))),
        },
    })
}

/// "Ann Poe, 2026-12-20".
fn signature(g: &field::Got) -> Result<Check, String> {
    let (who, day) = g.1.rsplit_once(',').ok_or_else(|| format!("line {}: signed = NAME, 2026-12-20.", g.0))?;
    crate::shared::date("day", day).map_err(|e| format!("line {}: {e}", g.0))?;
    if who.trim().is_empty() {
        return Err(format!("line {}: signed needs a name before the date.", g.0));
    }
    Ok(pass("signed", format!("{}, {}: typed, which proves no identity", who.trim(), day.trim())))
}

pub fn first(text: &str, dir: &Path) -> Result<Package, String> {
    let mut b = Book::new(field::items(text, "statics first article 1", "end of the first article", "first article")?);
    // All that is missing or wrong comes in one answer.
    let mut errs = b.strays(KNOWN);
    let mut head: Vec<[String; 2]> = vec![];
    for k in ["part number", "part name", "revision", "serial number", "report number"] {
        match b.need(k, "Write it.") {
            Ok(g) if g.1.is_empty() => errs.push(format!("line {}: the {k} is blank.", g.0)),
            Ok(g) => head.push([k.into(), g.1]),
            Err(e) => errs.push(e),
        }
    }
    let s = sheet(&mut b, dir).map_err(|e| errs.push(e)).ok();
    let lines = papers_of(&mut b, &mut errs);
    let results = b.once("results").unwrap_or_else(|e| { errs.push(e); None });
    let signed = b.once("signed").unwrap_or_else(|e| { errs.push(e); None });
    if let Some(e) = signed.as_ref().and_then(|g| signature(g).err()) {
        errs.push(e);
    }
    let many = s.as_ref().map(|s| s.d.items.len());
    let found = results.as_ref().map_or(vec![], |r| measured(r, dir, many, &mut errs));
    if let Some(s) = &s {
        for f in &found {
            if let Some(Err(e)) = s.d.items.get(f.0 - 1).filter(|i| counts(i)).map(|i| held(i, f, "")) {
                errs.push(e);
            }
        }
    }
    let s = match s {
        Some(s) if errs.is_empty() => s,
        _ => {
            // A file that is refused says what else it lacks, so that the next try has all of it.
            for (k, like) in [("material", "material = 7075-T6: certificate C-88"), ("results", "results = measured.csv"), ("signed", "signed = NAME, 2026-12-20")] {
                if !b.has(k) {
                    errs.push(format!("the line \"{k}\" is missing. Without it that point stays Not checked: {like}."));
                }
            }
            return Err(all_of(errs, "first-article"));
        }
    };
    let mut j = Job::new(format!("First article inspection {} revision {}", head[0][1], head[2][1]));
    open(&mut j, &s);
    // Materials and processes, each with its proof.
    let mut second: Vec<Vec<String>> = vec![];
    if !lines.iter().any(|l| l.0 == "material") {
        j.checks.push(Check::not_checked("material", "no material was typed: material = 7075-T6: certificate C-88."));
    }
    for (key, name, v) in lines {
        let get = |k: &str| v.get(k).map(|x| x.1.clone()).unwrap_or_default();
        let label = format!("{key} {name}");
        // A process is held by its specification and a test by its procedure: a certificate to nothing named proves nothing.
        let to = if key == "process" { "specification" } else { "procedure" };
        j.checks.push(if says_nothing(&get("certificate")) {
            Check::not_checked(label, "no certificate is named.")
        } else if key != "material" && says_nothing(&get(to)) {
            Check::not_checked(label, format!("certificate {}, but no {to} is named that it holds for.", get("certificate")))
        } else {
            pass(label, format!("certificate {}", get("certificate")))
        });
        second.push(vec![key.into(), name, format!("{}{}", get("specification"), get("procedure")), get("by"), get("certificate")]);
    }
    b.finish(KNOWN)?;
    let mut third: Vec<Vec<String>> = vec![];
    for (k, i) in s.d.items.iter().enumerate() {
        let n = k + 1;
        let label = format!("{n} {}", i.text);
        let of: Vec<&Found> = found.iter().filter(|f| f.0 == n).collect();
        let place = match s.pdf.as_ref().and_then(|p| p.1.get(i.line - 1)) {
            Some(p) => format!("page {}, {:.2} {:.2}", i.line, i.at.0 / p.size.0.max(1.), 1. - i.at.1 / p.size.1.max(1.)),
            None => format!("x {}, y {}", number(i.at.0), number(i.at.1)),
        };
        let mut row = |value: String, tool: String, report: String| third.push(vec![n.to_string(), place.clone(), i.what.word().into(), wanted(i), value, tool, report]);
        if !counts(i) {
            j.lines.push(format!("{label}: {}", wanted(i)));
            row("not inspected".into(), String::new(), String::new());
            continue;
        }
        if of.is_empty() {
            j.checks.push(Check::not_checked(label, format!("no result. Wanted: {}", wanted(i))));
            row(String::new(), String::new(), String::new());
            continue;
        }
        let mut worst: Option<Check> = None;
        let mut take = |c: Check| {
            let rank = |c: &Check| match c.say { crate::margins::Say::Fail => 0, crate::margins::Say::NotChecked => 1, crate::margins::Say::Pass => 2 };
            if worst.as_ref().is_none_or(|w| (rank(&c), c.margin.unwrap_or(f64::MAX)) < (rank(w), w.margin.unwrap_or(f64::MAX))) {
                worst = Some(c);
            }
        };
        for f in of.iter().copied() {
            let [value, unit, tool, report] = &f.1;
            let c = held(i, f, &label)?;
            row(format!("{value} {unit}").trim().into(), tool.clone(), report.clone());
            let c = if c.say == crate::margins::Say::Fail && report.is_empty() { Check { detail: format!("{}. It needs a nonconformance number", c.detail), ..c } } else { c };
            take(c);
        }
        if of.len() < i.times {
            take(Check::not_checked(label.clone(), format!("{} results for {} features.", of.len(), i.times)));
        }
        if let Some(c) = worst {
            j.checks.push(c);
        }
    }
    if !s.d.items.iter().any(counts) {
        j.checks.push(Check::not_checked("something is measured", "every size that was read is basic or for reference, so no result is held against a limit."));
    }
    j.checks.push(match &signed {
        Some(g) => signature(g)?,
        None => Check::not_checked("signed", "nobody has signed for it: signed = NAME, 2026-12-20."),
    });
    let (h2, h3) = (["Kind", "Name", "Specification or procedure", "Supplier", "Certificate"], ["Number", "Place on the drawing", "Kind", "Requirement", "Result", "Instrument", "Nonconformance"]);
    let first: Vec<Vec<String>> = head.iter().map(|x| x.to_vec()).collect();
    let sheet_of = |head: &[&str], rows: &[Vec<String>]| -> String { csv(&head.iter().map(|x| x.to_string()).collect::<Vec<_>>()) + &rows.iter().map(|r| csv(r)).collect::<String>() };
    let body = format!("<h2>1 Part</h2>\n{}<h2>2 Materials, processes and tests</h2>\n{}<h2>3 Characteristics</h2>\n{}<p>{}</p>\n", table(&["", ""], &first), table(&h2, &second), table(&h3, &third), signed.map_or("Not signed.".into(), |g| format!("Signed: {}", clean(&g.1))));
    let files = vec![
        match &s.pdf {
            Some((bytes, pages)) => ("ballooned.pdf", dxfneeds::pdf_balloons(bytes, pages, &s.d)?),
            None => ("ballooned.dxf", dxfneeds::balloons(&s.text, &s.d)?.into_bytes()),
        },
        ("1-part.csv", sheet_of(&["field", "value"], &first).into_bytes()),
        ("2-materials.csv", sheet_of(&h2, &second).into_bytes()),
        ("3-characteristics.csv", sheet_of(&h3, &third).into_bytes()),
        ("first-article.html", page(&j.title, &body).into_bytes()),
    ];
    if s.pdf.is_some() {
        j.notes.push("A PDF tells words and not what they mean. A box round a basic size is not seen: write read = N: kind basic. Single capital letters are taken for datums and zones, and get no number.".into());
    }
    j.value("requirements on the drawing", s.d.items.len() as f64, "");
    j.value("results", found.len() as f64, "");
    j.notes.push("The tables are laid out after AS9102, written from memory. A result is held against its limits as it was typed: the uncertainty of the instrument is not taken off.".into());
    Ok(Package { job: j, files })
}

/// The least number of pieces out of a lot which, all good, show with confidence `c` that no more than 1 - `r` of the lot is bad.
pub fn samples(lot: usize, c: f64, r: f64) -> usize {
    // One bad piece more than is allowed: how likely is it that none of them is drawn?
    let bad = ((1. - r) * lot as f64 + 1e-9).floor() as usize + 1;
    let mut miss = 1.0f64;
    for n in 0..lot {
        if miss <= (1. - c) * (1. + 1e-12) {
            return n;
        }
        let left = lot - n;
        miss *= (left.saturating_sub(bad)) as f64 / left as f64;
    }
    lot
}

pub fn plan(text: &str, dir: &Path) -> Result<Package, String> {
    let mut b = Book::new(field::items(text, "statics inspection plan 1", "end of the inspection", "inspection plan")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let s = sheet(&mut b, dir)?;
    let g = b.need("accuracy ratio", "How many times half of the tolerance is larger than the uncertainty of the instrument. 4 is common.")?;
    let ratio = crate::hold::ratio_pos("accuracy ratio", &g)?;
    let g = b.need("lot", "How many pieces are delivered at once.")?;
    let lot = crate::hold::whole("lot", &g, 1, 10_000_000)?;
    struct Tool {
        name: String,
        measures: Vec<String>,
        range: Option<(f64, f64)>,
        unsure: Option<f64>,
    }
    let mut tools: Vec<Tool> = vec![];
    for g in b.many("instrument") {
        let (name, v) = named(&g, &["measures", "range", "uncertainty"])?;
        let measures: Vec<String> = need(&v, "measures", &g)?.1.split('+').map(|m| m.trim().to_string()).collect();
        let angle = measures.iter().any(|m| m == "angle");
        if angle && measures.len() > 1 {
            return Err(format!("line {}: an instrument for angles has a line of its own, with its range in deg.", g.0));
        }
        let q = |s: &str| if angle { crate::shop::degrees("range", g.0, s) } else { crate::job::q("range", g.0, s, Kind::LENGTH).map(|x| x * 1e3) };
        let range = v.get("range").map(|r| r.1.split_once(" to ").ok_or_else(|| format!("line {}: a range is 0 mm to 150 mm.", g.0)).and_then(|(a, b)| Ok((q(a)?, q(b)?)))).transpose()?;
        let unsure = v.get("uncertainty").map(|u| q(&u.1)).transpose()?;
        if range.is_some() != unsure.is_some() || unsure.is_some_and(|u| u <= 0.) || range.is_some_and(|r| r.0 >= r.1) {
            return Err(format!("line {}: a range (from the smaller to the larger) and an uncertainty of more than 0 belong together.", g.0));
        }
        tools.push(Tool { name, measures, range, unsure });
    }
    // Name, numbers (None for the rest), samples.
    let mut classes: Vec<(String, Option<Vec<usize>>, usize)> = vec![];
    for g in b.many("class") {
        let (name, v) = named(&g, &["numbers", "confidence", "reliability", "every piece"])?;
        let of = v.get("numbers").map(|x| x.1.split('+').map(|n| n.trim().parse::<usize>().ok().filter(|n| (1..=s.d.items.len()).contains(n)).ok_or_else(|| format!("line {}: \"{}\" is no number of the drawing (1 to {}).", x.0, n.trim(), s.d.items.len()))).collect::<Result<Vec<_>, _>>()).transpose()?;
        let n = match (v.get("confidence"), v.get("reliability"), v.get("every piece")) {
            (None, None, Some(e)) if crate::hold::yes("every piece", e)? => lot,
            (Some(c), Some(r), None) => {
                let (c, r) = (percent("confidence", c.0, &c.1)? / 100., percent("reliability", r.0, &r.1)? / 100.);
                if !(c > 0. && c < 1. && r > 0. && r < 1.) {
                    return Err(format!("line {}: confidence and reliability are over 0 % and under 100 %.", g.0));
                }
                samples(lot, c, r)
            }
            _ => return Err(format!("line {}: a class has a confidence and a reliability, or every piece yes.", g.0)),
        };
        if of.is_none() && classes.iter().any(|c| c.1.is_none()) {
            return Err(format!("line {}: two classes take the rest.", g.0));
        }
        classes.push((name, of, n));
    }
    b.finish("title, drawing, drawing unit, note layer, leave out, read, counted by eye, general length, general angle, instrument, accuracy ratio, lot, class")?;
    let mut j = Job::new(format!("Inspection plan {title}"));
    open(&mut j, &s);
    for c in &classes {
        j.value(format!("samples, {}", c.0), c.2 as f64, "");
    }
    let mut rows: Vec<Vec<String>> = vec![];
    for (k, i) in s.d.items.iter().enumerate() {
        let n = k + 1;
        let label = format!("{n} {}", i.text);
        if !counts(i) {
            rows.push(vec![n.to_string(), i.what.word().into(), wanted(i), "not inspected".into(), String::new(), String::new()]);
            continue;
        }
        let mine: Vec<&(String, Option<Vec<usize>>, usize)> = classes.iter().filter(|c| c.1.as_ref().is_some_and(|v| v.contains(&n))).collect();
        if mine.len() > 1 {
            return Err(format!("number {n} is in two classes."));
        }
        let class = mine.first().copied().or_else(|| classes.iter().find(|c| c.1.is_none()));
        let able: Vec<&Tool> = tools.iter().filter(|t| t.measures.iter().any(|m| m == i.what.word())).collect();
        let (tool, why) = match i.need {
            Need::Limits(lo, hi) => {
                let half = (hi - lo) / 2.;
                let reach: Vec<&&Tool> = able.iter().filter(|t| t.range.is_some_and(|r| r.0 <= lo && hi <= r.1)).collect();
                // The coarsest that is still fine enough: it is usually the quickest.
                let best = reach.iter().filter(|t| t.unsure.is_some_and(|u| half / u >= ratio * (1. - 1e-9))).max_by(|a, b| a.unsure.unwrap_or(0.).total_cmp(&b.unsure.unwrap_or(0.)));
                match best {
                    Some(t) => (Some(t.name.clone()), format!("half of the tolerance is {} times its uncertainty", number(half / t.unsure.unwrap_or(1.)))),
                    None if able.is_empty() => (None, format!("no instrument measures a {}", i.what.word())),
                    None if reach.is_empty() => (None, format!("no instrument reaches {} to {} {}", number(lo), number(hi), unit_of(i))),
                    None => (None, format!("no instrument is fine enough: it needs an uncertainty of {} {} or less", number(half / ratio), unit_of(i))),
                }
            }
            Need::Bare => (None, "it has no tolerance".into()),
            Need::Open => (None, "its tolerance is written in a way that is not read here. Write its limits in the drawing".into()),
            _ => match able.first() { Some(t) => (Some(t.name.clone()), "judged with it".into()), None => (None, format!("nothing is named to judge a {}: instrument = go gauge: measures {}", i.what.word(), i.what.word())) },
        };
        rows.push(vec![n.to_string(), i.what.word().into(), wanted(i), tool.clone().unwrap_or_default(), class.map_or(String::new(), |c| c.0.clone()), class.map_or(String::new(), |c| c.2.to_string())]);
        j.checks.push(match (tool, class) {
            (None, _) if able.is_empty() || matches!(i.need, Need::Bare | Need::Open) => Check::not_checked(label, format!("{why}.")),
            (None, _) => fail(label, why),
            (Some(_), None) => Check::not_checked(label, "it is in no class, so nobody knows how many are measured. Write class = rest: confidence 90 %, reliability 90 %."),
            (Some(t), Some(c)) => pass(label, format!("{t}: {why}; {} of {lot} pieces ({})", c.2, c.0)),
        });
    }
    j.value("requirements on the drawing", s.d.items.len() as f64, "");
    for r in &rows {
        j.lines.push(r.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join(" | "));
    }
    j.notes.push(format!("Samples: drawn at random from a lot of {lot}, all of them have to pass; one that fails stops the lot. Which requirements are critical is for the design to say."));
    let h = ["number", "kind", "requirement", "instrument", "class", "samples"].map(String::from);
    let csv = csv(&h) + &rows.iter().map(|r| csv(r)).collect::<String>();
    Ok(Package { job: j, files: vec![("plan", csv.into_bytes())] })
}

pub fn first_cli(argv: &[String]) -> (String, String, i32) {
    if asks_help(argv) {
        return (help(), String::new(), 0);
    }
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(argv, USAGE, &["--to"])?;
        let dir = Path::new(&a.file).parent().unwrap_or(Path::new(""));
        let mut p = first(&read_text(&a.file)?, dir).map_err(|e| format!("{}: {e}", a.file))?;
        if let Some(to) = a.get("--to") {
            std::fs::create_dir(to).map_err(|e| format!("{to} was not made: {e}. It has to be a new folder."))?;
            for (name, text) in &p.files {
                write_new(&Path::new(to).join(name), text)?;
            }
            p.job.lines.push(format!("written: {} files to {to}", p.files.len()));
        }
        Ok(p.job.out(a.json))
    };
    go().unwrap_or_else(bad)
}

pub fn plan_cli(argv: &[String]) -> (String, String, i32) {
    let go = || -> Result<(String, String, i32), String> {
        let a = parse_args(argv, "usage: statics inspection-plan FILE.inspection [--to PLAN.csv] [--json]", &["--to"])?;
        let dir = Path::new(&a.file).parent().unwrap_or(Path::new(""));
        let mut p = plan(&read_text(&a.file)?, dir).map_err(|e| format!("{}: {e}", a.file))?;
        if let (Some(to), Some(f)) = (a.get("--to"), p.files.first()) {
            write_new(Path::new(to), &f.1)?;
            p.job.lines.push(format!("written: {to}"));
        }
        Ok(p.job.out(a.json))
    };
    go().unwrap_or_else(bad)
}
