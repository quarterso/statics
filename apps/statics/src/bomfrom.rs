//! Row 104: a BOM made from the model: `statics bom-from ASSEMBLY.step [--densities D.csv] [--prices P.csv] [--to BOM.csv]`.
//! Levels and quantities are those of the assembly in the STEP file; weight is that of `statics mass`; cost is from your
//! price list (part, price each, ending with `end of the prices`). Sub-assemblies with the same content are one line.
//! The file written has levels and can be read by `ebom-mbom` and `change`.

use std::collections::{BTreeMap, BTreeSet};

use quarter_units::number;

use crate::job::{read_text, Job};
use crate::verdict::{self, Check};
use crate::{field, mass, tab};

pub const END: &str = "end of the prices";

#[derive(Default)]
struct Node {
    /// The product of this assembly: its #id and name.
    product: (u32, String),
    /// Assemblies in it, by their label in the path and their product: a label alone can be another product's name.
    subs: BTreeMap<(String, u32), Node>,
    /// Parts, by name and product: how many, mass of one.
    parts: BTreeMap<(String, u32), (f64, Option<f64>)>,
}

pub struct Line {
    pub level: usize,
    pub part: String,
    /// The name without what tells two products of one name apart: the name that a price is looked up by.
    pub name: String,
    pub qty: f64,
    pub total: f64,
    pub unit_mass: Option<f64>,
}

fn mass_of(n: &Node) -> Option<f64> {
    let mut m = 0.;
    for (q, u) in n.parts.values() {
        m += q * (*u)?;
    }
    for s in n.subs.values() {
        m += mass_of(s)?;
    }
    Some(m)
}

fn key(n: &Node) -> String {
    let parts: Vec<String> = n.parts.iter().map(|((_, p), q)| format!("{p}*{}", q.0)).collect();
    let mut subs: Vec<String> = n.subs.values().map(|s| format!("{}({})", s.product.0, key(s))).collect();
    subs.sort();
    format!("{}|{}", parts.join(","), subs.join(","))
}

/// A name that two products carry is told apart by the #id of each.
fn shown(name: &str, id: u32, names: &BTreeMap<String, BTreeSet<u32>>) -> String {
    if names.get(name).is_some_and(|s| s.len() > 1) { format!("{name} (#{id})") } else { name.to_string() }
}

fn lines(n: &Node, level: usize, above: f64, names: &BTreeMap<String, BTreeSet<u32>>, out: &mut Vec<Line>) {
    // Uses of one product with the same content are one line.
    let mut same: BTreeMap<(String, u32, String), (f64, &Node)> = BTreeMap::new();
    for s in n.subs.values() {
        same.entry((s.product.1.clone(), s.product.0, key(s))).or_insert((0., s)).0 += 1.;
    }
    for ((name, id, _), (q, s)) in same {
        out.push(Line { level, part: shown(&name, id, names), name, qty: q, total: above * q, unit_mass: mass_of(s) });
        lines(s, level + 1, above * q, names, out);
    }
    for ((name, id), (q, m)) in &n.parts {
        out.push(Line { level, part: shown(name, *id, names), name: name.clone(), qty: *q, total: above * q, unit_mass: *m });
    }
}

pub fn levels(rows: &[mass::Row]) -> Vec<Line> {
    let mut top = Node::default();
    let mut names: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for r in rows {
        let path: Vec<&str> = r.path.split(" / ").collect();
        let mut n = &mut top;
        // The first of `above` is the assembly itself; its label in the path is one step ahead.
        for (i, a) in r.above.iter().enumerate().skip(1) {
            names.entry(a.1.clone()).or_default().insert(a.0);
            n = n.subs.entry((path.get(i).copied().unwrap_or_default().to_string(), a.0)).or_default();
            n.product = a.clone();
        }
        names.entry(r.part.clone()).or_default().insert(r.product);
        // A mass that the roll-up does not count, such as that of a solid which is not closed, is not written.
        let mass = r.mass.filter(|_| r.counted());
        let e = n.parts.entry((r.part.clone(), r.product)).or_insert((0., mass));
        e.0 += 1.;
        e.1 = e.1.and(mass);
    }
    let mut out = vec![];
    lines(&top, 1, 1., &names, &mut out);
    out
}

/// The BOM of these uses as a CSV with levels, as `--to` writes it, without prices. A mass that is not known is left blank.
pub fn csv(rows: &[mass::Row]) -> String {
    let opt = |v: Option<f64>| v.map_or(String::new(), number);
    let mut out = HEAD.to_string();
    for x in levels(rows) {
        out += &format!("{},{},{},{},{},{},,\n", x.level, cell(&x.part), number(x.qty), number(x.total), opt(x.unit_mass), opt(x.unit_mass.map(|m| m * x.total)));
    }
    out + crate::bomtree::END + "\n"
}

const HEAD: &str = "level,part,quantity,total in the product,mass each (kg),mass total (kg),price each,cost total\n";

fn prices(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let t = tab::read(text, END, "price list", &[("part", &["part", "name", "partnumber"]), ("price", &["price", "unitprice"])])?;
    if t.at.iter().any(Option::is_none) {
        return Err("a price list needs the columns part and price.".into());
    }
    let mut out = BTreeMap::new();
    for r in &t.rows {
        let v = field::plain_cell("price", r.line, t.cell(r, 1))?;
        if v < 0. {
            return Err(format!("line {}: a price is 0 or more.", r.line));
        }
        if out.insert(t.cell(r, 0).to_lowercase(), v).is_some() {
            return Err(format!("line {}: \"{}\" has two prices.", r.line, t.cell(r, 0)));
        }
    }
    Ok(out)
}

fn cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics bom-from ASSEMBLY.step [--densities D.csv] [--prices P.csv] [--to BOM.csv] [--json]";
    let (mut file, mut dens, mut price, mut to, mut js) = (None, None, None, None, false);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--densities" | "--prices" | "--to" => {
                let Some(v) = it.next() else { return verdict::bad(format!("{a} needs a file.\n{usage}")) };
                *match a.as_str() { "--densities" => &mut dens, "--prices" => &mut price, _ => &mut to } = Some(v);
            }
            f if !f.starts_with("--") && file.is_none() => file = Some(a),
            _ => return verdict::bad(usage.into()),
        }
    }
    let Some(file) = file else { return verdict::bad(usage.into()) };
    let done = (|| -> Result<(Job, String), String> {
        let step = read_text(file)?;
        let list = dens.map(|d| read_text(d).map(|t| (d.clone(), t))).transpose()?;
        let r = mass::roll(file, &step, list.as_ref().map(|(n, t)| (n.as_str(), t.as_str())))?;
        let pr = match price {
            Some(p) => Some(prices(&read_text(p)?).map_err(|e| format!("{p}: {e}"))?),
            None => None,
        };
        let rows = levels(&r.rows);
        let mut j = Job::new(format!("BOM from the model {}", std::path::Path::new(file).file_name().unwrap_or_default().to_string_lossy()));
        // What the roll-up of the mass warns of holds for this list too.
        j.notes.extend(r.notes.clone());
        let mut csv = HEAD.to_string();
        let (mut cost, mut unpriced) = (0., vec![]);
        for (i, x) in rows.iter().enumerate() {
            let leaf = rows.get(i + 1).is_none_or(|n| n.level <= x.level);
            // A price is by name: where two products share one, the list cannot say which it means.
            let each = pr.as_ref().filter(|_| x.part == x.name).and_then(|p| p.get(&x.name.to_lowercase()).copied());
            if leaf {
                match each {
                    Some(p) => cost += p * x.total,
                    None => unpriced.push(x.part.clone()),
                }
            }
            let opt = |v: Option<f64>| v.map_or(String::new(), number);
            csv += &format!("{},{},{},{},{},{},{},{}\n", x.level, cell(&x.part), number(x.qty), number(x.total), opt(x.unit_mass), opt(x.unit_mass.map(|m| m * x.total)), opt(each.filter(|_| leaf)), opt(each.filter(|_| leaf).map(|p| p * x.total)));
            j.lines.push(format!("  {}{} x {} (total {}){}{}", "  ".repeat(x.level - 1), x.part, number(x.qty), number(x.total), x.unit_mass.map_or(", mass not known".into(), |m| format!(", {} kg each", number(m))), each.filter(|_| leaf).map_or(String::new(), |p| format!(", {} each", number(p)))));
        }
        csv += &format!("{}\n", crate::bomtree::END);
        j.value("lines", rows.len() as f64, "");
        if r.whole() {
            j.value("mass of the product", r.mass, "kg");
            j.checks.push(Check::with_margin("every part has a mass", 0., 1., "", "each use is counted"));
        } else {
            j.checks.push(Check::not_checked("every part has a mass", format!("{} of {} uses are not counted; see `statics mass`.", r.rows.len() - r.counted(), r.rows.len())));
        }
        match &pr {
            Some(_) if unpriced.is_empty() => {
                j.value("cost of the bought parts", cost, "");
                j.checks.push(Check::with_margin("every part has a price", 0., 1., "", "each part is priced"));
            }
            Some(_) => j.checks.push(Check::not_checked("every part has a price", format!("no price for {}, so there is no total cost.", unpriced.join(", ")))),
            None => j.checks.push(Check::not_checked("every part has a price", "no price list was given.")),
        }
        j.notes.push("Columns of the CSV are read by ebom-mbom and change where they need them. Parts that the model does not hold (screws left out, glue) are not in the list.".into());
        Ok((j, csv))
    })();
    let (j, csv) = match done {
        Ok(x) => x,
        Err(e) => return verdict::bad(e),
    };
    if let Some(to) = to {
        let wrote = std::fs::OpenOptions::new().write(true).create_new(true).open(to).and_then(|mut f| std::io::Write::write_all(&mut f, csv.as_bytes()));
        if let Err(e) = wrote {
            return verdict::bad(format!("{to} was not written: {e}"));
        }
    }
    j.out(js)
}
