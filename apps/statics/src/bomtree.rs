//! Rows 106 and 114: a BOM with levels, read whole: a table with level, part, quantity and, where wanted, variant and
//! use, ending with `end of the BOM`. Level 1 is a part of the product; a row under a row is a part of it.

use std::collections::BTreeMap;

use crate::{field, tab};

pub const END: &str = "end of the BOM";

/// The columns after `use` are those that `bom-from` writes beside them: read past.
const COLUMNS: [(&str, &[&str]); 11] = [("level", &["level", "lvl"]), ("part", &["part", "partnumber", "pn", "item"]), ("quantity", &["quantity", "qty", "quantityperparent"]), ("variant", &["variant", "variants"]), ("use", &["use", "kind"]), ("total in the product", &["totalintheproduct"]), ("mass each", &["masseachkg"]), ("mass total", &["masstotalkg"]), ("price each", &["priceeach"]), ("cost total", &["costtotal"]), ("description", &["description"])];

#[derive(Clone, Debug)]
pub struct Row {
    pub level: usize,
    pub part: String,
    pub qty: f64,
    /// Empty: in every variant.
    pub variants: Vec<String>,
    /// Added when the product is made (glue, grease): not expected in the design BOM.
    pub process: bool,
}

pub fn read(text: &str) -> Result<Vec<Row>, String> {
    let t = tab::read(text, END, "BOM", &COLUMNS)?;
    if t.at[..3].iter().any(Option::is_none) {
        return Err("a BOM needs the columns level, part and quantity.".into());
    }
    let mut out: Vec<Row> = vec![];
    for r in &t.rows {
        let level: usize = t.cell(r, 0).parse().map_err(|_| format!("line {}: the level \"{}\" is not a whole number.", r.line, t.cell(r, 0)))?;
        if level == 0 || level > out.last().map_or(0, |x| x.level) + 1 {
            return Err(format!("line {}: level {level} does not follow: the first row is level 1, and a row goes one level down at most.", r.line));
        }
        let part = t.cell(r, 1).to_string();
        if part.is_empty() {
            return Err(format!("line {}: the part is blank.", r.line));
        }
        let qty = field::plain_cell("quantity", r.line, t.cell(r, 2))?;
        if qty <= 0. {
            return Err(format!("line {}: a quantity is more than 0.", r.line));
        }
        let variants = t.cell(r, 3).split(['|', ' ', '+']).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("all")).map(str::to_string).collect();
        let process = match t.cell(r, 4).to_lowercase().as_str() {
            "" | "part" => false,
            "process" => true,
            x => return Err(format!("line {}: the use \"{x}\" is blank, part or process.", r.line)),
        };
        out.push(Row { level, part, qty, variants, process });
    }
    if out.is_empty() {
        return Err("the BOM has no part.".into());
    }
    Ok(out)
}

/// Where each row of one variant sits: its path of parts from the product, and the number of it in one product.
pub fn paths(rows: &[Row], variant: Option<&str>) -> Vec<(Vec<String>, f64, bool, bool)> {
    let mut out: Vec<(Vec<String>, f64, bool, bool)> = vec![];
    let mut stack: Vec<(String, f64)> = vec![];
    // The level under which rows are left out, as their parent is not in this variant.
    let mut cut: Option<usize> = None;
    for (i, r) in rows.iter().enumerate() {
        if cut.is_some_and(|c| r.level > c) {
            continue;
        }
        cut = None;
        if variant.is_some_and(|v| !r.variants.is_empty() && !r.variants.iter().any(|x| x == v)) {
            cut = Some(r.level);
            continue;
        }
        stack.truncate(r.level - 1);
        let total = stack.last().map_or(1., |s| s.1) * r.qty;
        stack.push((r.part.clone(), total));
        let leaf = rows.get(i + 1).is_none_or(|n| n.level <= r.level);
        out.push((stack.iter().map(|s| s.0.clone()).collect(), total, leaf, r.process));
    }
    out
}

/// The parts that have no parts of their own, with their number in one product. The flag: every use of it is a process item.
pub fn leaves(rows: &[Row], variant: Option<&str>) -> BTreeMap<String, (f64, bool)> {
    let mut out: BTreeMap<String, (f64, bool)> = BTreeMap::new();
    for (path, n, leaf, process) in paths(rows, variant) {
        if leaf {
            let e = out.entry(path.last().cloned().unwrap_or_default()).or_insert((0., true));
            e.0 += n;
            e.1 &= process;
        }
    }
    out
}
