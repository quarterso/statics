//! Compare two BOM or PLM CSV exports keyed by part number.
//!
//! Columns are found by header name (SolidWorks, Windchill, Arena, Teamcenter
//! and plain spreadsheet spellings). The part number is the key; revision,
//! quantity, material, description and unit are compared when both files have
//! them. Every other column is named in `not_checked`, never silently dropped.
//!
//! The report is the engine's `Report` (same field names as `quarter diff
//! --format json`) plus `warnings` and `not_checked`.
//!
//! An indented (multi-level) BOM is never refused: its levels are read from a
//! Level column, from hierarchical item numbers ("1.2.1") or from dots before
//! the part number, and it is compared flattened, each quantity multiplied by
//! the quantities above it. Component values are read as values: 100nF is
//! 0.1uF and 4k7 is 4.7k. Parts marked not fitted (DNP) are shown apart and
//! never counted as added or removed. Without a part number, the reference
//! designators are the key.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use quarter_engine::{ExitCode, Report, ReportError};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::{csv, shared};

/// The fields Statics knows, in report order. `PartNumber` is the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    PartNumber,
    Revision,
    Quantity,
    Unit,
    Material,
    Description,
    /// A component's value: 100nF, 4k7.
    Value,
    /// Reference designators: R1, C3. The key when there is no part number.
    Designator,
    /// The level of a line in an indented BOM.
    Level,
    /// A hierarchical item number, "1.2.1", which also gives the level.
    Item,
    /// A column that marks a part not fitted: DNP, DNF.
    NotFitted,
    /// A column that marks a part fitted: Fitted, Populate, Mount.
    Fitted,
    /// The land pattern of a component: 0402, LQFP-64.
    Footprint,
    Manufacturer,
    /// The manufacturer's part number.
    Mpn,
}

impl Field {
    pub const ALL: [Field; 15] = [
        Field::PartNumber,
        Field::Revision,
        Field::Quantity,
        Field::Unit,
        Field::Material,
        Field::Description,
        Field::Value,
        Field::Designator,
        Field::Level,
        Field::Item,
        Field::NotFitted,
        Field::Fitted,
        Field::Footprint,
        Field::Manufacturer,
        Field::Mpn,
    ];

    /// The fields whose cells are compared between the two files. The level, the item number and the fitted marks are
    /// read for the structure and are not compared as cells.
    pub const COMPARED: [Field; 10] = [Field::Revision, Field::Quantity, Field::Unit, Field::Material, Field::Description, Field::Value, Field::Designator, Field::Footprint, Field::Manufacturer, Field::Mpn];

    pub fn name(self) -> &'static str {
        match self {
            Field::PartNumber => "part_number",
            Field::Revision => "revision",
            Field::Quantity => "quantity",
            Field::Unit => "unit",
            Field::Material => "material",
            Field::Description => "description",
            Field::Value => "value",
            Field::Designator => "designator",
            Field::Level => "level",
            Field::Item => "item",
            Field::NotFitted => "dnp",
            Field::Fitted => "fitted",
            Field::Footprint => "footprint",
            Field::Manufacturer => "manufacturer",
            Field::Mpn => "mpn",
        }
    }

    /// Header spellings, normalised (lowercase, letters and digits only), in
    /// priority order: the first one present wins. "ITEM NO." in a SolidWorks
    /// BOM is the balloon number, so `itemno` is deliberately not a part number;
    /// Arena's "Item Number" is.
    fn aliases(self) -> &'static [&'static str] {
        match self {
            Field::PartNumber => &[
                "partnumber",
                "partno",
                "pn",
                "partnum",
                "partid",
                "itemnumber",
                "componentnumber",
                "number",
            ],
            Field::Revision => &["revision", "rev", "itemrevision", "partrevision", "revlevel", "version"],
            Field::Quantity => &["quantity", "qty", "qtyper", "quantityper", "extendedquantity", "amount", "count"],
            Field::Unit => &["unit", "uom", "units", "unitofmeasure", "unitofmeasurement"],
            Field::Material => &["material", "materialspec", "materialname", "matl", "mat"],
            Field::Description => &["description", "desc", "partname", "itemname", "name"],
            Field::Value => &["value", "val", "componentvalue", "partvalue", "nominalvalue"],
            Field::Designator => &["designator", "designators", "reference", "references", "refdes", "ref", "refs", "referencedesignator", "referencedesignators"],
            Field::Level => &["level", "lvl", "bomlevel", "indentlevel", "indent", "structurelevel"],
            Field::Item => &["itemno", "item", "findno", "find", "pos", "position"],
            Field::NotFitted => &["dnp", "donotplace", "donotpopulate", "dnf", "donotfit", "nofit", "notfitted", "nopop", "dni", "donotinstall"],
            Field::Fitted => &["fitted", "fit", "populate", "populated", "mount", "mounted", "place", "placed", "install", "installed", "fitting"],
            Field::Footprint => &["footprint", "package", "pattern", "casesize", "packagecase"],
            Field::Manufacturer => &["manufacturer", "mfr", "mfg", "maker", "manufacturername", "mfgname"],
            Field::Mpn => &["mpn", "manufacturerpartnumber", "mfrpartnumber", "mfgpartnumber", "mfrpn", "mfgpn", "manufacturerpn", "manufacturerpart"],
        }
    }
}

fn normalise_header(h: &str) -> String {
    h.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Which column index holds each known field, and the columns nobody reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Columns {
    pub index: BTreeMap<Field, usize>,
    pub headers: Vec<String>,
    pub unread: Vec<String>,
}

impl Columns {
    fn from_header(headers: &[String]) -> Option<Columns> {
        let norm: Vec<String> = headers.iter().map(|h| normalise_header(h)).collect();
        let mut index = BTreeMap::new();
        for f in Field::ALL {
            for alias in f.aliases() {
                if let Some(i) = norm.iter().position(|h| h == alias) {
                    if !index.values().any(|&taken| taken == i) {
                        index.insert(f, i);
                        break;
                    }
                }
            }
        }
        if !index.contains_key(&Field::PartNumber) && !index.contains_key(&Field::Designator) {
            return None;
        }
        let used: Vec<usize> = index.values().copied().collect();
        let unread = headers
            .iter()
            .enumerate()
            .filter(|(i, h)| !used.contains(i) && !h.trim().is_empty())
            .map(|(_, h)| h.trim().to_string())
            .collect();
        Some(Columns { index, headers: headers.to_vec(), unread })
    }

    pub fn has(&self, f: Field) -> bool {
        self.index.contains_key(&f)
    }

    /// The key: the part number, or the reference designators when there is none.
    pub fn key(&self) -> Field {
        if self.has(Field::PartNumber) { Field::PartNumber } else { Field::Designator }
    }
}

/// One BOM line.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub line: usize,
    pub values: BTreeMap<Field, String>,
    /// Marked not fitted (DNP): shown apart, never counted as added or removed.
    pub not_fitted: bool,
    /// A repeated part whose lines differ in a field: every line's cell, in the order of the lines.
    pub mixed: BTreeMap<Field, Vec<String>>,
    /// A part fitted on some lines and not on others: the quantity of the lines not fitted, which its quantity leaves out,
    /// and their references.
    pub unfitted: Option<String>,
    pub unfitted_at: Vec<String>,
}

impl Line {
    pub fn get(&self, f: Field) -> Option<&str> {
        self.values.get(&f).map(String::as_str)
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (f, v) in self.values.iter().filter(|(f, _)| !matches!(f, Field::Level | Field::Item | Field::NotFitted | Field::Fitted)) {
            m.insert(f.name().to_string(), Value::String(v.clone()));
        }
        Value::Object(m)
    }
}

/// A BOM read from one file: lines keyed by part number.
#[derive(Debug, Clone, PartialEq)]
pub struct Bom {
    pub columns: Columns,
    pub lines: BTreeMap<String, Line>,
    /// Lines that had data but no part number.
    pub no_part_number: Vec<usize>,
    /// Part numbers that appeared more than once and were summed (only with `sum_duplicates`).
    pub summed: Vec<String>,
    /// Lines with more fields than the header: a comma in a value may have moved their columns.
    pub wide: Vec<usize>,
    /// The file is split by semicolons, so a comma in a number is a decimal one: "1,500" is one and a half.
    pub decimal_comma: bool,
    /// The file is split by tabs, where "1,500" can be one and a half or fifteen hundred: it is not read as a number.
    pub tab: bool,
    /// How many levels an indented BOM has (0 for a flat one), and where they were read.
    pub levels: usize,
    pub levels_from: &'static str,
    /// There was no quantity column, and the quantities are the lines counted.
    pub counted: bool,
    /// What was read in a way worth saying: a quantity that could not be multiplied, a repeat that differs.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Sum the quantity of repeated part numbers instead of refusing. Only
    /// when every repeat has the same revision, material and unit.
    pub sum_duplicates: bool,
}

/// Where a person goes with what this comparison does not do.
pub const ELSEWHERE: &str = "For Excel files, a different key column or a report, use Compare two lists in Entropy.";

/// Why a file cannot be one of the two, by its name: Excel files are no text.
pub fn not_text(name: &str) -> Option<String> {
    let small = name.to_lowercase();
    [".xlsx", ".xlsm", ".xls", ".xlsb", ".ods"].iter().any(|e| small.ends_with(e)).then(|| format!("{name} is an Excel file. Only CSV is supported here. {ELSEWHERE}"))
}

fn refuse(kind: &str, message: String) -> ReportError {
    ReportError { kind: kind.to_string(), message }
}

/// Read one BOM. The header is the first of the first ten records that has a
/// part-number column; anything above it (a title, an export date) is skipped.
pub fn read(text: &str, side: &str, opts: Options) -> Result<Bom, ReportError> {
    let records = csv::parse(text)
        .map_err(|e| refuse("read_error", format!("{side}: line {}: {}", e.line, e.message)))?;
    let (header_at, mut columns) = records
        .iter()
        .take(10)
        .enumerate()
        .find_map(|(i, r)| Columns::from_header(&r.fields).map(|c| (i, c)))
        .ok_or_else(|| {
            refuse(
                "no_key",
                format!("{side}: no part number column (looked for Part Number, PN, P/N, Item Number, Number) and no reference designators (Reference, Designator, RefDes). {ELSEWHERE}"),
            )
        })?;
    // Data in a column without a header, or past the last one, is read by nobody. It is named, so a "same" is not one.
    let nameless: std::collections::BTreeSet<usize> = records[header_at + 1..]
        .iter()
        .flat_map(|r| r.fields.iter().enumerate())
        .filter(|(i, v)| !v.trim().is_empty() && columns.headers.get(*i).is_none_or(|h| h.trim().is_empty()))
        .map(|(i, _)| i)
        .collect();
    columns.unread.extend(nameless.into_iter().map(|i| format!("column {} (no header)", i + 1)));

    // A column named like a fitted mark is one only when all that it holds is yes, no or a not-fitted word: "Fit" can
    // hold tolerances and "Mount" SMD or THT. Such a column is named as not read.
    if let Some(&named) = columns.index.get(&Field::Fitted) {
        let marks = |i: usize| records[header_at + 1..].iter().filter_map(|r| r.fields.get(i)).all(|v| { let v = v.trim().to_lowercase(); is_mark(&v) || is_open(&v) }) && records[header_at + 1..].iter().filter_map(|r| r.fields.get(i)).any(|v| !v.trim().is_empty() && is_mark(&v.trim().to_lowercase()));
        let norm: Vec<String> = columns.headers.iter().map(|h| normalise_header(h)).collect();
        let other: Vec<usize> = Field::Fitted.aliases().iter().filter_map(|a| norm.iter().position(|h| h == a)).filter(|i| *i == named || !columns.index.values().any(|t| t == i)).collect();
        match other.into_iter().find(|i| marks(*i)) {
            Some(i) => {
                columns.index.insert(Field::Fitted, i);
            }
            None => {
                columns.index.remove(&Field::Fitted);
            }
        }
        // A cell that is not filled in yet ("-", "TBD") leaves the column read, and named: it says nothing of its line.
        if let Some(&i) = columns.index.get(&Field::Fitted) {
            if records[header_at + 1..].iter().filter_map(|r| r.fields.get(i)).any(|v| is_open(&v.trim().to_lowercase())) {
                columns.unread.push(format!("{} (some cells say neither yes nor no)", columns.headers[i].trim()));
            }
        }
        let used: Vec<usize> = columns.index.values().copied().collect();
        let now = columns.index.get(&Field::Fitted).copied();
        if now != Some(named) {
            columns.unread.push(columns.headers[named].trim().to_string());
            if let Some(i) = now {
                let taken = columns.headers[i].trim().to_string();
                if let Some(at) = columns.unread.iter().position(|h| *h == taken).filter(|_| used.contains(&i)) {
                    columns.unread.remove(at);
                }
            }
        }
    }

    let delimiter = csv::sniff_delimiter(text);
    let (decimal_comma, tab) = (delimiter == ';', delimiter == '\t');
    let number = |q: &str| if tab && unclear_comma(q) { None } else { Quantity::parse_in(q, decimal_comma) };
    let wide: Vec<usize> = records[header_at + 1..].iter().filter(|r| r.fields.len() > columns.headers.len()).map(|r| r.line).collect();
    let key = columns.key();
    let mut notes = vec![];

    // Every line with data, its level (0 when the BOM is flat) and its own values.
    let mut rows: Vec<(usize, usize, BTreeMap<Field, String>)> = vec![];
    let mut no_part_number = Vec::new();
    // Item numbers are levels only when one of them has a dot. "1, 2, 3" with a blank among them is a flat list.
    let dotted = columns.index.get(&Field::Item).is_some_and(|&i| records[header_at + 1..].iter().filter_map(|r| r.fields.get(i)).any(|v| level_of(None, Some(v.as_str())).is_some_and(|l| l > 1)));
    for rec in &records[header_at + 1..] {
        if rec.fields.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let mut values = BTreeMap::new();
        for (&f, &i) in &columns.index {
            values.insert(f, rec.fields.get(i).map(|s| s.trim()).unwrap_or("").to_string());
        }
        // Dots before a part number are its level, in exports that indent the number itself.
        let raw = columns.index.get(&key).and_then(|&i| rec.fields.get(i)).map(|s| s.trim_end()).unwrap_or("");
        let lead = raw.len() - raw.trim_start_matches(['.', ' ', '\t']).len();
        let level = level_of(values.get(&Field::Level).map(String::as_str), values.get(&Field::Item).filter(|_| dotted).map(String::as_str)).or((lead > 0).then_some(lead + 1)).unwrap_or(0);
        if let Some(v) = values.get_mut(&key) {
            *v = v.trim_start_matches(['.', ' ', '\t']).to_string();
        }
        if values.get(&key).is_none_or(|v| v.is_empty()) {
            no_part_number.push(rec.line);
            continue;
        }
        // A grouped line, "R1, R2": its quantity is the number of its references, and then each is one. A quantity that is
        // another number is not overwritten: it is compared as written.
        if key == Field::Designator {
            let refs = designators(values.get(&Field::Designator).map(String::as_str).unwrap_or("")).len();
            if let Some(q) = values.get(&Field::Quantity).filter(|_| refs > 1).cloned() {
                let one = if q.is_empty() {
                    Some("1".to_string())
                } else {
                    number(&q).filter(|x| x.value == refs as f64).map(|x| Quantity { value: 1., unit: x.unit }.to_string())
                };
                match one {
                    Some(one) => {
                        values.insert(Field::Quantity, one);
                    }
                    None => notes.push(format!("{side}: line {}: the quantity {q:?} does not match the {refs} references on the line; it is compared as written", rec.line)),
                }
            }
        }
        rows.push((rec.line, level, values));
    }
    let depth = rows.iter().map(|r| r.1).collect::<std::collections::BTreeSet<_>>().len();
    let indented = depth > 1;
    let levels_from = if !indented {
        ""
    } else if columns.has(Field::Level) {
        "the Level column"
    } else if rows.iter().any(|r| r.2.get(&Field::Item).is_some_and(|v| v.contains('.'))) {
        "the item numbers"
    } else {
        "the dots before the part numbers"
    };
    // A level or an item number read for the structure is no unread column; in a flat BOM it is not read at all.
    if !indented {
        for f in [Field::Level, Field::Item] {
            if let Some(&i) = columns.index.get(&f) {
                columns.unread.push(columns.headers[i].trim().to_string());
            }
        }
    }

    // With no quantity column each line is one piece, and the lines of a part are counted.
    let counted = !columns.has(Field::Quantity) && key == Field::PartNumber && (indented || opts.sum_duplicates);
    if counted {
        columns.index.insert(Field::Quantity, usize::MAX);
        for r in &mut rows {
            r.2.insert(Field::Quantity, "1".into());
        }
    }

    // An indented BOM, flattened: each quantity times the quantities above it.
    if indented {
        let mut above: Vec<(usize, Option<Quantity>)> = vec![];
        for (line, level, values) in &mut rows {
            while above.last().is_some_and(|(l, _)| *l >= *level) {
                above.pop();
            }
            let written = values.get(&Field::Quantity).cloned().unwrap_or_default();
            let own = if written.is_empty() { Some(Quantity { value: 1., unit: String::new() }) } else { number(&written) };
            let whole = match (own, above.last()) {
                (Some(q), None) => Some(q),
                (Some(q), Some((_, Some(p)))) => Some(Quantity { value: p.value * q.value, unit: q.unit }),
                _ => None,
            };
            if whole.is_none() {
                notes.push(format!("{side}: line {line}: the quantity {written:?} could not be multiplied by the ones above it; it is compared as written"));
            }
            if let (Some(w), true) = (&whole, columns.has(Field::Quantity)) {
                values.insert(Field::Quantity, w.to_string());
            }
            above.push((*level, whole));
        }
    }

    // Designators may come grouped, "C1, C2, C5-C7": one line each, as a designator is one part.
    if key == Field::Designator {
        let mut split = vec![];
        for (line, level, values) in rows {
            let refs = designators(values.get(&Field::Designator).map(String::as_str).unwrap_or(""));
            for r in refs {
                let mut v = values.clone();
                v.insert(Field::Designator, r);
                split.push((line, level, v));
            }
        }
        rows = split;
    }

    let mut groups: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    for (at, _, values) in rows {
        let pn = values.get(&key).cloned().unwrap_or_default();
        let not_fitted = not_fitted(&values);
        groups.entry(pn).or_default().push(Line { line: at, values, not_fitted, mixed: BTreeMap::new(), unfitted: None, unfitted_at: vec![] });
    }

    if !opts.sum_duplicates && !indented {
        if let Some((pn, at)) = groups.iter().find(|g| g.1.len() > 1) {
            let lines_list: Vec<String> = at.iter().map(|l| l.line.to_string()).collect();
            let repeats = groups.values().filter(|g| g.len() > 1).count();
            let more = if repeats > 1 { format!(" ({repeats} part numbers repeat in all)") } else { String::new() };
            return Err(refuse(
                "duplicate_key",
                format!(
                    "{side}: part number {pn} appears {} times (lines {}){more}. \
                     An indented BOM repeats parts under different parents; give it a Level column, \
                     or export a flat (summarised) BOM, or use --sum-duplicates",
                    at.len(),
                    lines_list.join(", ")
                ),
            ));
        }
    }

    let mut lines: BTreeMap<String, Line> = BTreeMap::new();
    let mut summed = Vec::new();
    for (pn, group) in groups {
        let mut group = group.into_iter();
        let Some(mut first) = group.next() else { continue };
        let rest: Vec<Line> = group.collect();
        if rest.is_empty() {
            lines.insert(pn, first);
            continue;
        }
        let differs: Vec<(Field, usize)> = [Field::Revision, Field::Material, Field::Unit, Field::Value]
            .into_iter()
            .filter_map(|f| rest.iter().find(|line| first.get(f) != line.get(f)).map(|line| (f, line.line)))
            .collect();
        if !indented {
            if let Some(&(f, line)) = differs.iter().min_by_key(|d| d.1) {
                return Err(refuse(
                    "duplicate_key",
                    format!("{side}: part number {pn} appears on lines {} and {line} with a different {}; they cannot be summed", first.line, f.name()),
                ));
            }
        }
        // An indented BOM is never refused: every value of the lines is compared, and the difference is said.
        for (f, line) in &differs {
            notes.push(format!("{side}: {pn} has a different {} on lines {} and {line}; all of them are compared", f.name(), first.line));
        }
        // Lines that are fitted and lines that are not are added up apart. When none is fitted, or all are, they are one sum.
        let all: Vec<&Line> = std::iter::once(&first).chain(&rest).collect();
        let (off, on): (Vec<&Line>, Vec<&Line>) = all.iter().copied().partition(|l| l.not_fitted);
        let apart = !off.is_empty() && !on.is_empty();
        let total = quantity_of(side, &pn, if apart { &on } else { &all }, (indented, counted), &number, &mut notes)?;
        let unfitted = if apart { quantity_of(side, &pn, &off, (indented, counted), &number, &mut notes)? } else { None };
        let unfitted_at: Vec<String> = if apart && key != Field::Designator { off.iter().flat_map(|l| designators(l.get(Field::Designator).unwrap_or(""))).collect() } else { vec![] };
        let none_fitted = on.is_empty();
        if let Some(t) = total {
            first.values.insert(Field::Quantity, t);
        }
        if let Some(u) = &unfitted {
            let at = if unfitted_at.is_empty() { String::new() } else { format!(" ({})", unfitted_at.join(", ")) };
            notes.push(format!("{side}: {pn}: {u} not fitted{at}, not counted in its quantity"));
        }
        // A part fitted in one place and not in another is fitted.
        (first.not_fitted, first.unfitted, first.unfitted_at) = (none_fitted, unfitted, unfitted_at);
        // What the lines say besides the quantity: all of it is kept, not only what the first line says.
        for f in [Field::Revision, Field::Material, Field::Unit, Field::Value, Field::Description, Field::Footprint, Field::Manufacturer, Field::Mpn] {
            keep_all(f, &mut first, &rest);
        }
        // The references of every line. Without a part number they are the key, and the same on every line.
        if key != Field::Designator && first.values.contains_key(&Field::Designator) {
            let mut seen = std::collections::HashSet::new();
            let mut refs: Vec<String> = vec![];
            for line in std::iter::once(&first).chain(&rest) {
                for r in designators(line.get(Field::Designator).unwrap_or("")) {
                    if seen.insert(r.clone()) {
                        refs.push(r);
                    }
                }
            }
            first.values.insert(Field::Designator, refs.join(", "));
        }
        summed.push(pn.clone());
        lines.insert(pn, first);
    }

    Ok(Bom { columns, lines, no_part_number, summed, wide, decimal_comma, tab, levels: if indented { depth } else { 0 }, levels_from, counted, notes })
}

/// The quantities of several lines added up. The error is the line whose quantity cannot be added, that quantity and the
/// sum before it.
fn add<'a>(lines: impl Iterator<Item = &'a Line>, number: &dyn Fn(&str) -> Option<Quantity>) -> Result<Option<String>, (usize, String, String)> {
    let mut cells = lines.filter_map(|l| l.get(Field::Quantity).map(|q| (l.line, q)));
    let Some((_, first)) = cells.next() else { return Ok(None) };
    let mut total = number(first);
    let mut shown = first.to_string();
    for (line, y) in cells {
        match (&mut total, number(y)) {
            (Some(x), Some(q)) if x.unit == q.unit => {
                x.value += q.value;
                shown = x.to_string();
            }
            _ => return Err((line, y.to_string(), shown)),
        }
    }
    Ok(Some(shown))
}

/// Whether two cells of the unit column say the same unit: "EA" and a blank both count pieces, "LB" and "lb" are one unit.
fn same_unit(a: &str, b: &str) -> bool {
    match (shared::pieces(a), shared::pieces(b)) {
        (true, true) => true,
        (false, false) => a.trim().eq_ignore_ascii_case(b.trim()) || shared::unit_word(a).is_some_and(|u| shared::unit_word(b) == Some(u)),
        _ => false,
    }
}

/// The sum of quantities whose unit is in the unit column, in the largest of their units: 5 with lb and 3 with oz are 5.1875 LB.
/// None when a unit is not known, two are not of one kind, or a cell has a unit of its own beside the column.
fn in_one_unit(lines: &[&Line], number: &dyn Fn(&str) -> Option<Quantity>) -> Option<String> {
    let mut all: Vec<(f64, f64, quarter_units::Kind, &str)> = vec![];
    for l in lines {
        let q = number(l.get(Field::Quantity)?).filter(|q| q.unit.is_empty())?;
        let said = l.get(Field::Unit)?.trim();
        let (f, kind) = shared::unit_word(said)?;
        all.push((q.value, f, kind, said));
    }
    let big = *all.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    if all.iter().any(|x| x.2 != big.2) {
        return None;
    }
    let total: f64 = all.iter().map(|x| x.0 * x.1 / big.1).sum();
    // Twelve digits, so that the last ones do not depend on the order of the lines.
    let total = format!("{total:.11e}").parse().unwrap_or(total);
    Some(Quantity { value: total, unit: big.3.to_uppercase() }.to_string())
}

/// The quantity of some lines of a part. An indented BOM is never refused: what cannot be added is all kept, in one order.
/// With `counted` the quantities are numbers of lines, and the unit column says nothing of them.
fn quantity_of(side: &str, pn: &str, lines: &[&Line], (indented, counted): (bool, bool), number: &dyn Fn(&str) -> Option<Quantity>, notes: &mut Vec<String>) -> Result<Option<String>, ReportError> {
    if !counted && lines.iter().all(|l| l.get(Field::Quantity).is_some()) && lines.iter().any(|l| !same_unit(lines[0].get(Field::Unit).unwrap_or(""), l.get(Field::Unit).unwrap_or(""))) {
        if let Some(total) = in_one_unit(lines, number) {
            notes.push(format!("{side}: {pn} has quantities in different units; they are converted and added up to {total}"));
            return Ok(Some(total));
        }
        let mut all: Vec<String> = lines.iter().map(|l| format!("{} {}", l.get(Field::Quantity).unwrap_or(""), l.get(Field::Unit).unwrap_or("")).trim().to_string()).collect();
        all.sort_unstable();
        let all = all.join(" + ");
        notes.push(format!("{side}: {pn}: quantities in these units cannot be added: {all}; the quantities of all its lines are compared"));
        return Ok(Some(all));
    }
    match add(lines.iter().copied(), number) {
        Ok(total) => Ok(total),
        Err((line, y, x)) if indented => {
            notes.push(format!("{side}: {pn}: the quantity {y:?} on line {line} cannot be added to {x:?}; the quantities of all its lines are compared"));
            let mut all: Vec<&str> = lines.iter().filter_map(|l| l.get(Field::Quantity)).collect();
            all.sort_unstable();
            Ok(Some(all.join(" + ")))
        }
        Err((line, y, x)) => Err(refuse(
            "duplicate_key",
            format!("{side}: part number {pn} repeats on line {line} and its quantity {y:?} cannot be added to {x:?}"),
        )),
    }
}

/// When the lines of a part differ in a field, the line that stands for them shows each cell once and keeps them all.
fn keep_all(f: Field, first: &mut Line, rest: &[Line]) {
    if !first.values.contains_key(&f) {
        return;
    }
    let all: Vec<String> = std::iter::once(&*first).chain(rest).map(|l| l.get(f).unwrap_or("").to_string()).collect();
    if all.iter().all(|v| cells_equal(f, v, &all[0])) {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    let shown: Vec<&str> = all.iter().filter(|v| seen.insert(v.as_str())).map(|v| if v.is_empty() { "blank" } else { v.as_str() }).collect();
    first.values.insert(f, shown.join(" | "));
    first.mixed.insert(f, all);
}

/// Whether two cells of a field say the same, the quantity apart.
fn cells_equal(f: Field, a: &str, b: &str) -> bool {
    match f {
        Field::Value => value_equal(a, b),
        _ => a == b,
    }
}

/// Whether each cell of one list is in the other, in any order and number.
fn same_set(f: Field, a: &[&str], b: &[&str]) -> bool {
    let within = |x: &[&str], y: &[&str]| {
        let have: std::collections::BTreeSet<&str> = y.iter().copied().collect();
        x.iter().all(|v| have.contains(v) || have.iter().any(|w| cells_equal(f, v, w)))
    };
    within(a, b) && within(b, a)
}

/// The level of a line: from a Level cell ("2", "..2", "+2", or dots alone), else from a hierarchical item number
/// ("1.2.1" is level 3). None when neither says one.
pub fn level_of(level: Option<&str>, item: Option<&str>) -> Option<usize> {
    if let Some(l) = level.map(str::trim).filter(|l| !l.is_empty()) {
        let dots = l.chars().take_while(|c| *c == '.').count();
        let rest = l.trim_start_matches(['.', '+', '-', ' ']);
        if rest.is_empty() {
            return Some(dots);
        }
        if let Ok(n) = rest.parse::<usize>() {
            return Some(n);
        }
    }
    let item = item.map(str::trim).filter(|i| !i.is_empty())?;
    item.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())).then(|| item.split('.').count())
}

/// Grouped designators one by one: "C1, C2 C5-C7" is C1, C2, C5, C6, C7. A range only when both ends share a prefix.
pub fn designators(text: &str) -> Vec<String> {
    let mut out = vec![];
    for part in text.split([',', ';', ' ', '\t']).map(str::trim).filter(|p| !p.is_empty()) {
        let split = |r: &str| {
            let at = r.find(|c: char| c.is_ascii_digit())?;
            Some((r[..at].to_string(), r[at..].parse::<u32>().ok()?))
        };
        if let Some((a, b)) = part.split_once('-') {
            if let (Some((pa, na)), Some((pb, nb))) = (split(a), split(b)) {
                if pa == pb && na <= nb && nb - na < 1000 {
                    out.extend((na..=nb).map(|n| format!("{pa}{n}")));
                    continue;
                }
            }
        }
        out.push(part.to_string());
    }
    out
}

/// Whether a cell of a fitted column is left open.
fn is_open(v: &str) -> bool {
    matches!(v, "-" | "\u{2013}" | "?" | "tbd" | "tbc" | "n/a" | "na")
}

/// Whether a cell of a fitted column can be read as a mark.
fn is_mark(v: &str) -> bool {
    matches!(v, "" | "1" | "y" | "yes" | "x" | "true" | "\u{2713}" | "0" | "n" | "no" | "false" | "unfitted" | "fitted" | "populated" | "mounted" | "placed" | "installed" | "dnp" | "dnf" | "dni" | "nf" | "nofit" | "no fit" | "not fitted" | "do not place" | "do not fit")
}

/// Whether a line is marked not fitted: a DNP column that says yes, a Fitted column that says no, or the usual
/// markers in its value or description (DNP, DNF, DNI, "not fitted", "do not place").
pub fn not_fitted(values: &BTreeMap<Field, String>) -> bool {
    let low = |f: Field| values.get(&f).map(|v| v.trim().to_lowercase()).unwrap_or_default();
    let marker = |v: &str| matches!(v, "dnp" | "dnf" | "dni" | "nf" | "nofit" | "no fit" | "not fitted" | "do not place" | "do not fit");
    let yes = |v: &str| marker(v) || matches!(v, "1" | "y" | "yes" | "x" | "true" | "\u{2713}");
    let no = |v: &str| marker(v) || matches!(v, "0" | "n" | "no" | "false" | "unfitted");
    if yes(&low(Field::NotFitted)) || no(&low(Field::Fitted)) || marker(&low(Field::Value)) {
        return true;
    }
    [low(Field::Value), low(Field::Description)].iter().any(|t| {
        t.contains("not fitted") || t.contains("do not place") || t.contains("do not fit") || t.contains("do not populate")
            || t.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "dnp" | "dnf" | "dni"))
    })
}

/// A component value as a number and its unit: "100nF" is 1e-7 F, "0.1 µF" too, "4k7" is 4700, "2R2" is 2.2, "1M5"
/// 1.5e6, "10 kΩ" 10000 Ω. A rating after it ("10k 1%", "100n/50V") is left out. None when it is no value, as "BAT54".
pub fn value_of(text: &str) -> Option<(f64, String)> {
    let text = text.trim().replace(['µ', 'μ'], "u");
    // "100 nF": the number and what follows belong together; a further word is a rating.
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut s = match words.as_slice() {
        [] => return None,
        [n, u, ..] if n.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') && u.starts_with(|c: char| c.is_alphabetic() || c == 'Ω') => format!("{n}{u}"),
        [w, ..] => w.to_string(),
    };
    s = s.replace(',', ".");
    if let Some(cut) = s.find(['/', '±', '@']) {
        s.truncate(cut);
    }
    let mut unit = String::new();
    for u in ["ohms", "ohm", "Ohm", "Ω", "Hz", "F", "H", "V", "A", "W"] {
        if s.len() > u.len() && s.ends_with(u) {
            unit = if u.to_lowercase().starts_with('o') { "Ω".into() } else { u.to_string() };
            s.truncate(s.len() - u.len());
            break;
        }
    }
    // The number with its prefix is read as Voltage reads values ("4k7", "100n", "1meg"), from the one parser.
    let v = quarter_board::value::parse_eng(&s)?;
    v.is_finite().then_some((v, unit))
}

/// Two value cells are equal if they are the same value ("100nF" and "0.1uF", "4k7" and "4.7k"), otherwise if the text
/// is equal.
pub fn value_equal(a: &str, b: &str) -> bool {
    match (value_of(a), value_of(b)) {
        (Some((x, ux)), Some((y, uy))) => (ux == uy || ux.is_empty() || uy.is_empty()) && (x - y).abs() <= 1e-9 * x.abs().max(y.abs()),
        _ => a.trim().eq_ignore_ascii_case(b.trim()),
    }
}

/// A quantity: a number with an optional unit after it ("4", "2.5 kg", "3 EA").
#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    pub value: f64,
    pub unit: String,
}

impl Quantity {
    pub fn parse(s: &str) -> Option<Quantity> {
        Quantity::parse_in(s, false)
    }

    /// With `decimal_comma` a lone comma is always a decimal one, as in a file split by semicolons.
    pub fn parse_in(s: &str, decimal_comma: bool) -> Option<Quantity> {
        let s = s.trim();
        // The longest prefix that reads as a number; the rest is the unit.
        // "1e3" is a number, "2EA" is 2 of EA, "2.5 kg" is 2.5 of KG.
        let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).skip(1).chain([s.len()]).collect();
        for &end in ends.iter().rev() {
            let (num, unit) = s.split_at(end);
            let Some(num) = normalise_number(num.trim(), decimal_comma) else { continue };
            if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) {
                continue;
            }
            let Ok(value) = num.parse::<f64>() else { continue };
            if !value.is_finite() || unit.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            return Some(Quantity { value, unit: unit.trim().to_uppercase() });
        }
        None
    }

    fn same(&self, other: &Quantity) -> bool {
        self.unit == other.unit && (self.value - other.value).abs() <= 1e-9 * self.value.abs().max(1.0)
    }
}

impl std::fmt::Display for Quantity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.unit.is_empty() {
            write!(f, "{}", self.value)
        } else {
            write!(f, "{} {}", self.value, self.unit)
        }
    }
}

/// Thousands separators and decimal commas: "1,000" and "1.000,5" (European)
/// and "2,5" (a decimal comma, common in semicolon-delimited exports). A comma
/// followed by groups of exactly three digits is read as a thousands separator.
fn normalise_number(s: &str, decimal_comma: bool) -> Option<String> {
    match (s.rfind(','), s.rfind('.')) {
        (None, _) => Some(s.to_string()),
        (Some(c), Some(d)) if c > d => Some(s.replace('.', "").replace(',', ".")),
        (Some(_), Some(_)) => Some(s.replace(',', "")),
        (Some(_), None) => {
            let parts: Vec<&str> = s.split(',').collect();
            let first = parts[0].trim_start_matches(['+', '-']);
            if decimal_comma {
                return (parts.len() == 2).then(|| s.replace(',', "."));
            }
            // Thousands never begin with a lone 0: "0,500" is a half.
            if !first.trim_start_matches('0').is_empty() && first.len() <= 3 && parts[1..].iter().all(|p| p.len() == 3) {
                Some(parts.concat())
            } else if parts.len() == 2 {
                Some(s.replace(',', "."))
            } else {
                None
            }
        }
    }
}

/// Whether a number holds one comma that can be a decimal one or one of thousands: "1,500", not "2,5" and not "0,500".
pub(crate) fn unclear_comma(text: &str) -> bool {
    let s = text.trim().trim_start_matches(['+', '-']);
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).unwrap_or(s.len());
    let digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    s[..end].split_once(',').is_some_and(|(a, b)| digits(a) && digits(b) && !a.trim_start_matches('0').is_empty() && a.len() <= 3 && b.len() == 3)
}

/// Two quantity cells are equal if they are the same number in the same unit
/// ("2", "2.0" and "2.000" are one quantity), otherwise if the text is equal.
fn quantity_equal(a: &str, b: &str) -> bool {
    quantity_equal_in(a, false, b, false)
}

fn quantity_equal_in(a: &str, comma_a: bool, b: &str, comma_b: bool) -> bool {
    match (Quantity::parse_in(a, comma_a), Quantity::parse_in(b, comma_b)) {
        (Some(x), Some(y)) => x.same(&y),
        _ => a == b,
    }
}

/// Order two revision labels when the scheme is clear: numbers ("02" < "10"), letters ("B" < "AA", as ASME Y14.35 runs A..Z
/// then AA), or both in the same pattern, part by part ("A.1" < "A.2" < "B.1", "Rev 2" < "Rev 10"). None when the patterns
/// differ ("3" and "A", "A" and "A.1") or a word changed: then nobody can say from the label alone which one is later.
pub fn revision_order(a: &str, b: &str) -> Option<Ordering> {
    let (x, y) = (label_parts(a)?, label_parts(b)?);
    if x.len() != y.len() || x.iter().zip(&y).any(|(p, q)| p.0 != q.0) {
        return None;
    }
    let Some(((digits, p), (_, q))) = x.iter().zip(&y).find(|(p, q)| p != q) else { return Some(Ordering::Equal) };
    // Three letters and more are a word, and words have no order.
    if !digits && p.len().max(q.len()) > 2 {
        return None;
    }
    Some(p.len().cmp(&q.len()).then_with(|| p.cmp(q)))
}

/// The runs of digits and of letters in a label, each with whether it is digits. Leading zeros and small letters do not count.
fn label_parts(text: &str) -> Option<Vec<(bool, String)>> {
    let mut parts: Vec<(bool, String)> = vec![];
    let mut joined = false;
    for c in text.trim().chars() {
        if matches!(c, '.' | '-' | '_' | ' ' | '/') {
            joined = false;
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        let digit = c.is_ascii_digit();
        match parts.last_mut() {
            Some(l) if joined && l.0 == digit => l.1.push(c.to_ascii_uppercase()),
            _ => parts.push((digit, c.to_ascii_uppercase().to_string())),
        }
        joined = true;
    }
    parts.iter_mut().filter(|p| p.0).for_each(|p| p.1 = p.1.trim_start_matches('0').to_string());
    (!parts.is_empty()).then_some(parts)
}

/// A part number that ends in what can be its revision, as "BRK-100-03" or "4711_B": what is before it, and that ending.
/// At most two digits or two letters after a mark, and a digit before it, so that "PLATE-LH" is not one.
fn number_and_ending(pn: &str) -> Option<(&str, &str)> {
    let at = pn.rfind(['-', '_', '.', ' '])?;
    let (stem, end) = (&pn[..at], &pn[at + 1..]);
    let short = (1..=2).contains(&end.len()) && (end.chars().all(|c| c.is_ascii_digit()) || end.chars().all(|c| c.is_ascii_alphabetic()));
    (short && stem.chars().any(|c| c.is_ascii_digit())).then_some((stem, end))
}

/// Whether the second part number is the first with a lower ending.
fn number_went_back(a: &str, b: &str) -> bool {
    match (number_and_ending(a), number_and_ending(b)) {
        (Some((x, m)), Some((y, n))) => x == y && revision_order(m, n) == Some(Ordering::Greater),
        _ => false,
    }
}

/// Something worth a look that is not itself a difference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    /// material_changed_same_revision, revision_went_back, part_number_went_back, quantities_summed
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_number: Option<String>,
    pub message: String,
}

/// The engine report plus what a BOM compare adds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BomReport {
    #[serde(flatten)]
    pub report: Report,
    pub warnings: Vec<Warning>,
    pub not_checked: Vec<String>,
    /// Parts marked not fitted (DNP) on either side, apart from what was added, removed or changed.
    pub not_fitted: Vec<NotFitted>,
    /// How the files were read, in words: an indented BOM flattened, a quantity compared as written.
    pub read_as: Vec<String>,
}

/// A part marked not fitted on one side or both: what it is on each, "fitted", "not fitted" or "not in the list".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotFitted {
    pub key: String,
    pub a: &'static str,
    pub b: &'static str,
}

impl NotFitted {
    /// Fitted on one side and not on the other.
    pub fn changed(&self) -> bool {
        (self.a == FITTED) != (self.b == FITTED) && self.a != ABSENT && self.b != ABSENT
    }
}

pub const FITTED: &str = "fitted";
pub const NOT_FITTED: &str = "not fitted";
pub const ABSENT: &str = "not in the list";

impl BomReport {
    /// What was counted: cells, and whole parts.
    pub fn headline(&self) -> String {
        let n = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let r = &self.report;
        let mut h = format!("{} changed, {} added, {} removed", n(r.changed.len(), "cell"), n(r.added.len(), "part"), n(r.removed.len(), "part"));
        if !self.not_fitted.is_empty() {
            h.push_str(&format!(", {} fitted changed", self.not_fitted.len()));
        }
        h
    }

    fn refused(a: &str, b: &str, e: ReportError) -> BomReport {
        BomReport {
            report: Report {
                a: a.to_string(),
                b: b.to_string(),
                key: vec![Field::PartNumber.name().to_string()],
                error: Some(e),
                ..Report::default()
            },
            warnings: vec![],
            not_checked: vec![],
            not_fitted: vec![],
            read_as: vec![],
        }
    }

    /// 2 refused, 1 differs, 5 same but something was not checked, 0 same.
    pub fn exit_code(&self) -> ExitCode {
        let base = self.report.exit_code();
        // A part that became fitted or not fitted is a difference, though it is not counted as added or removed.
        if base == ExitCode::Fine && self.not_fitted.iter().any(NotFitted::changed) {
            ExitCode::Different
        } else if base == ExitCode::Fine && !self.not_checked.is_empty() {
            ExitCode::Unchecked
        } else {
            base
        }
    }

    pub fn verdict(&self) -> String {
        let mut v = self.report.verdict();
        let fit = self.not_fitted.iter().filter(|n| n.changed()).count();
        if self.report.error.is_none() && fit > 0 {
            v = if v == "same" { format!("differs: {fit} fitted changed") } else { format!("{v}, {fit} fitted changed") };
        }
        if self.report.error.is_none() {
            if !self.warnings.is_empty() {
                v.push_str(&format!("; {} warning(s)", self.warnings.len()));
            }
            if !self.not_checked.is_empty() {
                v.push_str(&format!("; {} not checked", self.not_checked.len()));
            }
        }
        v
    }

    /// A short human summary, one finding per line.
    pub fn to_text(&self) -> String {
        let mut out = format!("{}\n", self.verdict());
        let pn = |v: &Value| v["key"][0].as_str().unwrap_or("").to_string();
        for r in &self.report.added {
            out.push_str(&format!("  + {}  {}\n", pn(r), row_summary(&r["row"])));
        }
        for r in &self.report.removed {
            out.push_str(&format!("  - {}  {}\n", pn(r), row_summary(&r["row"])));
        }
        for c in &self.report.changed {
            out.push_str(&format!(
                "  ~ {}  {}: {} -> {}\n",
                pn(c),
                c["column"].as_str().unwrap_or(""),
                c["a"].as_str().unwrap_or(""),
                c["b"].as_str().unwrap_or("")
            ));
        }
        for n in &self.not_fitted {
            out.push_str(&format!("  o {}  {} -> {}\n", n.key, n.a, n.b));
        }
        for w in &self.warnings {
            out.push_str(&format!("  ! {}\n", w.message));
        }
        for r in &self.read_as {
            out.push_str(&format!("  i {r}\n"));
        }
        for n in &self.not_checked {
            out.push_str(&format!("  ? not checked: {n}\n"));
        }
        out
    }
}

fn row_summary(row: &Value) -> String {
    let mut parts = Vec::new();
    for f in [Field::Value, Field::Revision, Field::Quantity, Field::Material, Field::Description] {
        if let Some(v) = row.get(f.name()).and_then(Value::as_str) {
            if !v.is_empty() {
                parts.push(format!("{}={v}", f.name()));
            }
        }
    }
    parts.join(" ")
}

/// Compare BOM `a` (the older revision) with BOM `b` (the newer).
pub fn compare(a_name: &str, a_text: &str, b_name: &str, b_text: &str, opts: Options) -> BomReport {
    // Every sentence names its file: "a" and "b" say nothing to a reader. Two files of one name are told apart by age.
    let base = |name: &str| name.rsplit(['/', '\\']).next().unwrap_or(name).trim().to_string();
    let (a_base, b_base) = (base(a_name), base(b_name));
    let alike = a_base == b_base;
    let named = |n: &str, side: &str, age: &str| if n.is_empty() { side.to_string() } else if alike { format!("the {age} BOM") } else { n.to_string() };
    let (a_said, b_said) = (named(&a_base, "a", "older"), named(&b_base, "b", "newer"));
    let a = match read(a_text, &a_said, opts) {
        Ok(x) => x,
        Err(e) => return BomReport::refused(a_name, b_name, e),
    };
    let b = match read(b_text, &b_said, opts) {
        Ok(x) => x,
        Err(e) => return BomReport::refused(a_name, b_name, e),
    };

    // Both files are keyed alike: by part number when both have one, else by reference designators.
    let key = if a.columns.key() == b.columns.key() {
        a.columns.key()
    } else {
        return BomReport::refused(a_name, b_name, refuse("no_key", format!("{a_said} is keyed by {} and {b_said} by {}: they cannot be matched line by line. {ELSEWHERE}", a.columns.key().name().replace('_', " "), b.columns.key().name().replace('_', " "))));
    };
    let mut report = Report {
        a: a_name.to_string(),
        b: b_name.to_string(),
        key: vec![key.name().to_string()],
        ..Report::default()
    };
    let mut warnings = Vec::new();
    let mut not_checked = Vec::new();

    // Fields both sides have are compared; a field on one side only is a schema change.
    let mut compared = Vec::new();
    for f in Field::COMPARED.into_iter().filter(|f| *f != key) {
        match (a.columns.has(f), b.columns.has(f)) {
            (true, true) => compared.push(f),
            (false, true) => {
                report.schema.added_columns.push(json!(f.name()));
                not_checked.push(format!("{} (only in {b_said})", f.name()));
            }
            (true, false) => {
                report.schema.removed_columns.push(json!(f.name()));
                not_checked.push(format!("{} (only in {a_said})", f.name()));
            }
            (false, false) => {}
        }
    }
    // A file with a hundred thousand columns must not take a hundred thousand times that to compare.
    let mut unread: Vec<String> = a.columns.unread.clone();
    let mut said: std::collections::HashSet<&str> = a.columns.unread.iter().map(String::as_str).collect();
    for h in &b.columns.unread {
        if said.insert(h) {
            unread.push(h.clone());
        }
    }
    if !unread.is_empty() {
        not_checked.push(format!("columns Statics does not read: {}", unread.join(", ")));
    }
    for (side, text, bom) in [(&a_said, a_text, &a), (&b_said, b_text, &b)] {
        if !bom.no_part_number.is_empty() {
            let at: Vec<String> = bom.no_part_number.iter().map(|n| n.to_string()).collect();
            not_checked.push(format!(
                "{} line(s) in {side} with no part number (lines {})",
                at.len(),
                at.join(", ")
            ));
        }
        // The last line has fewer cells than the header and no end of its own: the file can have been cut there.
        if !quarter_report::ends_its_line(text) {
            let short = csv::parse(text).ok().and_then(|r| r.last().map(|r| (r.line, r.fields.len() < bom.columns.headers.len())));
            if let Some((line, true)) = short {
                not_checked.push(format!("whether {side} is whole: its last line ({line}) has fewer cells than the header and no line end, so the file may have been cut off"));
            }
        }
        // A character that was not UTF-8 reads as one mark, whatever it was: two cells with Ø and ° would be the same.
        if text.contains('\u{fffd}') {
            not_checked.push(format!("cells of {side} with characters that could not be read, as they all compare as the same: {side} is not UTF-8 text. Save it as CSV in UTF-8"));
        }
        if !bom.wide.is_empty() {
            let at: Vec<String> = bom.wide.iter().map(|n| n.to_string()).collect();
            not_checked.push(format!(
                "{} line(s) in {side} with more fields than the header (lines {}): a comma in a value may have moved their columns",
                at.len(),
                at.join(", ")
            ));
        }
        // In an indented BOM repeats under different parents are expected; "How the files were read" says so once.
        for pn in bom.summed.iter().filter(|_| bom.levels == 0) {
            warnings.push(Warning {
                kind: "quantities_summed".into(),
                part_number: Some(pn.clone()),
                message: format!("{pn} appears more than once in {side}; its {}", if bom.counted { "lines were counted" } else { "quantities were summed" }),
            });
        }
    }

    let mut read_as = vec![];
    for (side, bom) in [(&a_said, &a), (&b_said, &b)] {
        if bom.levels > 1 {
            read_as.push(format!("{side} is an indented BOM with {} levels, read from {}: compared flattened, each quantity multiplied by the quantities above it", bom.levels, bom.levels_from));
        }
        read_as.extend(bom.notes.iter().cloned());
    }

    // A part fitted on one side and not fitted on the other is listed apart, and only that: a part not fitted on both
    // sides is compared like any other, and a part that is new or gone is added or removed, marked not fitted.
    let state = |bom: &Bom, k: &str| match bom.lines.get(k) {
        None => ABSENT,
        Some(l) if l.not_fitted => NOT_FITTED,
        Some(_) => FITTED,
    };
    let mut not_fitted = vec![];
    for k in a.lines.keys().filter(|k| b.lines.contains_key(*k)) {
        let n = NotFitted { key: k.clone(), a: state(&a, k), b: state(&b, k) };
        if n.changed() {
            not_fitted.push(n);
        }
    }
    let row_of = |line: &Line| {
        let mut row = line.to_json();
        if let (true, Value::Object(m)) = (line.not_fitted, &mut row) {
            m.insert("not_fitted".into(), Value::Bool(true));
        }
        row
    };

    for (pn, line) in &a.lines {
        if !b.lines.contains_key(pn) {
            report.removed.push(json!({ "key": [pn], "row": row_of(line) }));
        }
    }
    for (pn, line) in &b.lines {
        if !a.lines.contains_key(pn) {
            report.added.push(json!({ "key": [pn], "row": row_of(line) }));
        }
    }
    // A part number that holds its own revision is one part gone and one new. Told only when one of each has that stem, as
    // several are the sizes of one family. The rest of a number's change is for a person to read.
    let went_back = |pn: &str, was: &str, now: &str| Warning {
        kind: "part_number_went_back".into(),
        part_number: Some(pn.to_string()),
        message: format!("{was} was replaced by {now}. If the ending is its revision, it went back; are the two files the right way round?"),
    };
    if key == Field::PartNumber {
        let ones = |here: &Bom, there: &Bom| {
            let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for pn in here.lines.keys().filter(|k| !there.lines.contains_key(*k)) {
                if let Some((stem, _)) = number_and_ending(pn) {
                    m.entry(stem.to_string()).or_default().push(pn.clone());
                }
            }
            m
        };
        let (gone, new) = (ones(&a, &b), ones(&b, &a));
        for (stem, was) in &gone {
            if let ([was], Some([now])) = (&was[..], new.get(stem).map(|v| &v[..])) {
                if number_went_back(was, now) {
                    warnings.push(went_back(now, was, now));
                }
            }
        }
    }
    let mut unordered: Vec<String> = vec![];
    let mut written_alike: Vec<String> = vec![];
    let mut by_line: Vec<String> = vec![];
    let mut unclear: Vec<String> = vec![];
    for (pn, la) in &a.lines {
        let Some(lb) = b.lines.get(pn) else { continue };
        let mut changed_fields = Vec::new();
        // Fitted on some lines and not on others, on either side: the fitted quantities are held against each other.
        let split = la.unfitted.is_some() || lb.unfitted.is_some();
        let fitted = |l: &'_ Line| if l.not_fitted { "0".to_string() } else { l.get(Field::Quantity).unwrap_or("").to_string() };
        let (on_a, on_b) = (fitted(la), fitted(lb));
        for &f in &compared {
            let (va, vb) = if split && f == Field::Quantity { (on_a.as_str(), on_b.as_str()) } else { (la.get(f).unwrap_or(""), lb.get(f).unwrap_or("")) };
            let same = match f {
                _ if la.mixed.contains_key(&f) || lb.mixed.contains_key(&f) => {
                    let all = |l: &Line| l.mixed.get(&f).cloned();
                    let (ma, mb) = (all(la), all(lb));
                    let sa: Vec<&str> = ma.as_ref().map_or_else(|| vec![va], |v| v.iter().map(String::as_str).collect());
                    let sb: Vec<&str> = mb.as_ref().map_or_else(|| vec![vb], |v| v.iter().map(String::as_str).collect());
                    let same = same_set(f, &sa, &sb);
                    if same && sa != sb {
                        by_line.push(format!("{pn} ({})", f.name()));
                    }
                    same
                }
                Field::Quantity if (a.tab && unclear_comma(va)) || (b.tab && unclear_comma(vb)) => {
                    // The same text in two tab files means the same. Anything else cannot be told.
                    if !(va == vb && a.tab == b.tab) {
                        unclear.push(format!("{pn} ({va} and {vb})"));
                    }
                    true
                }
                Field::Quantity => quantity_equal_in(va, a.decimal_comma, vb, b.decimal_comma),
                Field::Value => {
                    let same = value_equal(va, vb);
                    if same && va != vb {
                        written_alike.push(format!("{pn} ({va} and {vb})"));
                    }
                    same
                }
                // Designators in any order: "R2, R1" is "R1 R2".
                Field::Designator => {
                    let set = |v: &str| designators(v).into_iter().collect::<std::collections::BTreeSet<_>>();
                    set(va) == set(vb)
                }
                _ => va == vb,
            };
            if !same {
                changed_fields.push(f);
                report.changed.push(json!({ "key": [pn], "column": f.name(), "a": va, "b": vb }));
            }
        }
        if split && compared.contains(&Field::Quantity) {
            let off = |l: &Line| {
                let qty = if l.not_fitted { l.get(Field::Quantity).map(str::to_string) } else { l.unfitted.clone() };
                let at = if l.not_fitted { designators(l.get(Field::Designator).unwrap_or("")) } else { l.unfitted_at.clone() };
                (qty.unwrap_or_else(|| "0".into()), at.into_iter().collect::<std::collections::BTreeSet<_>>())
            };
            let ((qa, ra), (qb, rb)) = (off(la), off(lb));
            let refs = a.columns.has(Field::Designator) && b.columns.has(Field::Designator);
            if !quantity_equal_in(&qa, a.decimal_comma, &qb, b.decimal_comma) || (refs && ra != rb) {
                let said = |q: String, r: std::collections::BTreeSet<String>| if r.is_empty() { q } else { format!("{q} ({})", r.into_iter().collect::<Vec<_>>().join(", ")) };
                report.changed.push(json!({ "key": [pn], "column": "not_fitted", "a": said(qa, ra), "b": said(qb, rb) }));
            }
        }
        let rev_same = compared.contains(&Field::Revision) && !changed_fields.contains(&Field::Revision);
        if changed_fields.contains(&Field::Material) && rev_same {
            warnings.push(Warning {
                kind: "material_changed_same_revision".into(),
                part_number: Some(pn.clone()),
                message: format!(
                    "{pn}: material changed ({} -> {}) but the revision is still {}",
                    la.get(Field::Material).unwrap_or(""),
                    lb.get(Field::Material).unwrap_or(""),
                    la.get(Field::Revision).unwrap_or("")
                ),
            });
        }
        if changed_fields.contains(&Field::PartNumber) {
            let (was, now) = (la.get(Field::PartNumber).unwrap_or(""), lb.get(Field::PartNumber).unwrap_or(""));
            if number_went_back(was, now) {
                warnings.push(went_back(pn, was, now));
            }
        }
        if changed_fields.contains(&Field::Revision) {
            let (ra, rb) = (la.get(Field::Revision).unwrap_or(""), lb.get(Field::Revision).unwrap_or(""));
            if revision_order(ra, rb).is_none() {
                let word = |r: &str| if r.is_empty() { "blank".to_string() } else { r.to_string() };
                unordered.push(format!("{pn} ({} to {})", word(ra), word(rb)));
            }
            if revision_order(ra, rb) == Some(Ordering::Greater) {
                warnings.push(Warning {
                    kind: "revision_went_back".into(),
                    part_number: Some(pn.clone()),
                    message: format!("{pn}: revision went back from {ra} to {rb}; are the two files the right way round?"),
                });
            }
        }
    }

    if !unordered.is_empty() {
        let shown: Vec<&str> = unordered.iter().take(12).map(String::as_str).collect();
        let more = if unordered.len() > shown.len() { format!(" and {} more", unordered.len() - shown.len()) } else { String::new() };
        not_checked.push(format!("whether {} revision(s) went forward or back, as the two labels have no common order: {}{more}", unordered.len(), shown.join(", ")));
    }

    if !by_line.is_empty() {
        let shown: Vec<&str> = by_line.iter().take(12).map(String::as_str).collect();
        let more = if by_line.len() > shown.len() { format!(" and {} more", by_line.len() - shown.len()) } else { String::new() };
        not_checked.push(format!("which line of a repeated part has which value: both files have the same values, but not line by line: {}{more}", shown.join(", ")));
    }

    if !unclear.is_empty() {
        let shown: Vec<&str> = unclear.iter().take(12).map(String::as_str).collect();
        let more = if unclear.len() > shown.len() { format!(" and {} more", unclear.len() - shown.len()) } else { String::new() };
        not_checked.push(format!("{} quantities of a tab file, where the comma can be a decimal one or one of thousands: {}{more}. Write them with a point, or without the comma", unclear.len(), shown.join(", ")));
    }

    // A value written another way but read as the same (100nF and 0.1uF, 100 and 100R) is no change, and it is said.
    if !written_alike.is_empty() {
        let shown: Vec<&str> = written_alike.iter().take(12).map(String::as_str).collect();
        let more = if written_alike.len() > shown.len() { format!(" and {} more", written_alike.len() - shown.len()) } else { String::new() };
        read_as.push(format!("{} value(s) are written differently and read as the same, so they are not counted as changed: {}{more}", written_alike.len(), shown.join(", ")));
    }

    BomReport { report, warnings, not_checked, not_fitted, read_as }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_aliases() {
        let h = |s: &str| s.split(',').map(String::from).collect::<Vec<_>>();
        let c = Columns::from_header(&h("ITEM NO.,PART NUMBER,DESCRIPTION,QTY.,Material")).unwrap();
        assert_eq!(c.index[&Field::PartNumber], 1);
        assert_eq!(c.index[&Field::Quantity], 3);
        // ITEM NO. is read for the levels of an indented BOM; in a flat one, read() names it as not read.
        assert_eq!(c.index[&Field::Item], 0);
        assert!(c.unread.is_empty());
        let w = Columns::from_header(&h("Number,Name,Version,Quantity,Unit")).unwrap();
        assert_eq!(w.index[&Field::PartNumber], 0);
        assert_eq!(w.index[&Field::Revision], 2);
        assert_eq!(w.index[&Field::Description], 1);
        assert!(Columns::from_header(&h("Item,Qty")).is_none());
    }

    #[test]
    fn quantities() {
        assert!(quantity_equal("2", "2.000"));
        assert!(quantity_equal("1,000", "1000"));
        assert!(quantity_equal("2.5 kg", "2.5 KG"));
        assert!(!quantity_equal("2 EA", "2 M"));
        assert!(!quantity_equal("AR", "2"));
        assert!(quantity_equal("AR", "AR"));
        assert_eq!(Quantity::parse("1e3").unwrap().value, 1000.0);
        assert_eq!(Quantity::parse("2EA").unwrap(), Quantity { value: 2.0, unit: "EA".into() });
        assert_eq!(Quantity::parse("2,5").unwrap().value, 2.5);
        assert_eq!(Quantity::parse("1.000,5").unwrap().value, 1000.5);
        assert_eq!(Quantity::parse("12 3"), None);
        assert_eq!(Quantity::parse("nan"), None);
    }

    #[test]
    fn revision_ordering() {
        assert_eq!(revision_order("B", "A"), Some(Ordering::Greater));
        assert_eq!(revision_order("Z", "AA"), Some(Ordering::Less));
        assert_eq!(revision_order("02", "10"), Some(Ordering::Less));
        // Was None until 21 December 2026: a revision in two parts went back without a word.
        assert_eq!(revision_order("A.1", "A.2"), Some(Ordering::Less));
        for (a, b) in [("A2", "A10"), ("B.1", "C.0"), ("01-A", "01-B"), ("Rev 2", "Rev 10"), ("1.9", "1.10"), ("a", "B")] {
            assert_eq!((revision_order(a, b), revision_order(b, a)), (Some(Ordering::Less), Some(Ordering::Greater)), "{a} {b}");
        }
        assert_eq!(revision_order("02", "2"), Some(Ordering::Equal));
        for (a, b) in [("3", "A"), ("A", "A.1"), ("", "A"), ("-", "A"), ("DRAFT", "FINAL"), ("B", "DRAFT"), ("Ä", "B")] {
            assert_eq!((revision_order(a, b), revision_order(b, a)), (None, None), "{a} {b}");
        }
    }

    #[test]
    fn a_part_number_that_holds_its_revision() {
        assert!(number_went_back("BRK-100-03", "BRK-100-02") && number_went_back("4711_B", "4711_A") && number_went_back("100-10", "100-9"));
        for (a, b) in [("BRK-100-02", "BRK-100-03"), ("BRK-100-03", "BRK-101-02"), ("PLATE-RH", "PLATE-LH"), ("100-B", "100-2"), ("100-300", "100-200"), ("100", "99")] {
            assert!(!number_went_back(a, b), "{a} {b}");
        }
    }
}
