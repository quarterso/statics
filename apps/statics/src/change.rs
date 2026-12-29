//! Row 114: an engineering change. `statics change REQUEST.change --bom PRODUCT.csv ... [--redline OLD.csv NEW.csv]
//! [--to NOTICE.txt]`: the request, where each changed part is used, what that touches, the redline of the BOM, and the
//! change notice as a text to hand on. The BOMs have levels, as for `ebom-mbom`; each is named after its file.

use quarter_units::number;

use crate::bomtree::{self, Row};
use crate::field::{self, Book};
use crate::job::{read_text, segs, Job};
use crate::verdict::{self, Check};

pub const HEADER: &str = "statics change 1";
pub const END: &str = "end of the change";

pub struct Part {
    pub part: String,
    pub what: String,
    pub stock: Option<f64>,
    pub disposition: Option<String>,
}

pub struct Request {
    pub number: String,
    pub title: String,
    pub by: String,
    pub reason: String,
    pub date: String,
    pub parts: Vec<Part>,
    /// Parts that the change brings in: in no BOM of today, and allowed in the redline.
    pub new: Vec<String>,
}

pub fn request(text: &str) -> Result<Request, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "change request")?);
    let mut need = |k: &str| b.need(k, "Write it.").and_then(|g| if g.1.is_empty() { Err(format!("line {}: \"{k}\" is blank.", g.0)) } else { Ok(g.1) });
    let (number, title, by, reason, date) = (need("number")?, need("title")?, need("requested by")?, need("reason")?, need("date")?);
    let mut parts = vec![];
    for (l, v) in b.many("part") {
        let s = segs(&v);
        if s.len() < 2 {
            return Err(format!("line {l}: a part is number; what changes; and stock N; disposition use up, rework or scrap."));
        }
        let mut p = Part { part: s[0].into(), what: s[1].into(), stock: None, disposition: None };
        for x in &s[2..] {
            if let Some(n) = x.strip_prefix("stock ") {
                let n = field::bare("stock", l, n)?;
                if n < 0. {
                    return Err(format!("line {l}: a stock is 0 or more."));
                }
                p.stock = Some(n);
            } else if let Some(d) = x.strip_prefix("disposition ") {
                if !["use up", "rework", "scrap"].contains(&d) {
                    return Err(format!("line {l}: a disposition is use up, rework or scrap."));
                }
                p.disposition = Some(d.into());
            } else {
                return Err(format!("line {l}: \"{x}\" is not known: stock or disposition."));
            }
        }
        parts.push(p);
    }
    let new = b.many("new part").into_iter().map(|g| g.1).collect();
    b.finish("number, title, requested by, reason, date, part, new part")?;
    if parts.is_empty() {
        return Err("the request names no part.".into());
    }
    Ok(Request { number, title, by, reason, date, parts, new })
}

pub fn work(r: &Request, boms: &[(String, Vec<Row>)], redline: Option<(&[Row], &[Row])>) -> Job {
    let mut j = Job::new(format!("Engineering change {}: {}", r.number, r.title));
    j.lines.push(format!("Requested by {} on {}. Reason: {}", r.by, r.date, r.reason));
    for p in &r.parts {
        j.lines.push(format!("Change: {}: {}", p.part, p.what));
        let mut used = 0;
        for (product, rows) in boms {
            let hits: Vec<_> = bomtree::paths(rows, None).into_iter().filter(|x| x.0.last() == Some(&p.part)).collect();
            if hits.is_empty() {
                continue;
            }
            used += 1;
            let total: f64 = hits.iter().map(|h| h.1).sum();
            for h in &hits {
                j.lines.push(format!("  Where used: {product} / {} ({} in one {product})", h.0.join(" / "), number(h.1)));
            }
            // Every assembly above the part is touched by the change.
            let mut above: Vec<&String> = hits.iter().flat_map(|h| h.0[..h.0.len() - 1].iter()).collect();
            above.sort();
            above.dedup();
            let list = above.iter().map(|s| s.as_str()).chain([product.as_str()]).collect::<Vec<_>>().join(", ");
            j.lines.push(format!("  Impact: {list}; {} of {} in one {product}", number(total), p.part));
        }
        j.value(format!("{} products that use it", p.part), used as f64, "");
        if used == 0 {
            j.checks.push(Check::not_checked(format!("{} where used", p.part), "it is in none of the BOMs given: is one missing?"));
        } else {
            j.checks.push(Check::with_margin(format!("{} where used", p.part), 0., 1., "", format!("found in {used} BOM(s)")));
        }
        match (&p.stock, &p.disposition) {
            (Some(s), Some(d)) => {
                j.lines.push(format!("  Stock: {} on hand, {d}", number(*s)));
                j.checks.push(Check::with_margin(format!("{} stock decided", p.part), 0., 1., "", d.clone()));
            }
            (Some(s), None) if *s == 0. => j.checks.push(Check::with_margin(format!("{} stock decided", p.part), 0., 1., "", "none on hand")),
            _ => j.checks.push(Check::not_checked(format!("{} stock decided", p.part), "the stock or its disposition is not written.")),
        }
    }
    r.new.iter().for_each(|n| j.lines.push(format!("New part: {n}")));
    match redline {
        Some((old, new)) => {
            let variants: std::collections::BTreeSet<String> = old.iter().chain(new).flat_map(|r| r.variants.clone()).collect();
            // Two or more variants are taken to be every build. With one, the product without it is a build as well: the empty
            // name is the tag of no row.
            let list: Vec<Option<&str>> = if variants.is_empty() { vec![None] } else { variants.iter().map(|v| Some(v.as_str())).chain((variants.len() == 1).then_some(Some(""))).collect() };
            let flat = |rows: &[Row], v: Option<&str>| {
                let mut m = std::collections::BTreeMap::new();
                for (path, n, _, process) in bomtree::paths(rows, v) {
                    let e = m.entry(path).or_insert((0., false));
                    e.0 += n;
                    e.1 |= process;
                }
                m
            };
            // Each variant is compared by itself; a line is told once, with the variants it holds for.
            let mut changes: std::collections::BTreeMap<(Vec<String>, String), Vec<&str>> = Default::default();
            for v in &list {
                let (a, b) = (flat(old, *v), flat(new, *v));
                let keys: std::collections::BTreeSet<&Vec<String>> = a.keys().chain(b.keys()).collect();
                for k in keys {
                    let line = match (a.get(k), b.get(k)) {
                        (Some(x), Some(y)) if x == y => continue,
                        (Some(x), Some(y)) if x.0 == y.0 => format!("Redline: ~ {} use changed to {}", k.join(" / "), if y.1 { "process" } else { "part" }),
                        (Some(x), Some(y)) => format!("Redline: ~ {} quantity {} -> {}", k.join(" / "), number(x.0), number(y.0)),
                        (Some(x), None) => format!("Redline: - {} ({})", k.join(" / "), number(x.0)),
                        (None, Some(y)) => format!("Redline: + {} ({})", k.join(" / "), number(y.0)),
                        (None, None) => continue,
                    };
                    changes.entry((k.clone(), line)).or_default().extend(v.iter());
                }
            }
            let mut stray = vec![];
            let count = changes.len();
            for ((k, line), v) in changes {
                let tag = if v.is_empty() || v.len() == list.len() { String::new() } else { format!(" [variant {}]", v.iter().map(|x| if x.is_empty() { "none" } else { x }).collect::<Vec<_>>().join(", ")) };
                j.lines.push(format!("{line}{tag}"));
                if !k.iter().any(|x| r.parts.iter().any(|p| &p.part == x) || r.new.contains(x)) {
                    stray.push(format!("{}{tag}", k.join(" / ")));
                }
            }
            j.value("redline lines", count as f64, "");
            j.checks.push(if count == 0 {
                Check::not_checked("redline", "the old and the new BOM are the same.")
            } else {
                let why = if stray.is_empty() { "every line of the redline is under a part of the request".into() } else { format!("not in the request: {}", stray.join(", ")) };
                Check::with_margin("redline", -(stray.len() as f64), 1., "", why)
            });
        }
        None => j.checks.push(Check::not_checked("redline", "no old and new BOM were given.")),
    }
    j.notes.push("Two or more variants are taken to be every build. This is the notice as text. It is not signed or released: that is done by the people of your change board.".into());
    j
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics change REQUEST.change --bom PRODUCT.csv [--bom ...] [--redline OLD.csv NEW.csv] [--to NOTICE.txt] [--json]";
    let (mut file, mut boms, mut red, mut to, mut js) = (None, vec![], None, None, false);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--bom" => match it.next() {
                Some(v) => boms.push(v),
                None => return verdict::bad(usage.into()),
            },
            "--redline" => match (it.next(), it.next()) {
                (Some(a), Some(b)) => red = Some((a, b)),
                _ => return verdict::bad(usage.into()),
            },
            "--to" => match it.next() {
                Some(v) => to = Some(v),
                None => return verdict::bad(format!("--to needs a file. {usage}")),
            },
            f if !f.starts_with("--") && file.is_none() => file = Some(a),
            _ => return verdict::bad(usage.into()),
        }
    }
    let Some(file) = file else { return verdict::bad(usage.into()) };
    if boms.is_empty() {
        return verdict::bad(format!("at least one --bom is needed. {usage}"));
    }
    let open = |f: &str| read_text(f).and_then(|t| bomtree::read(&t).map_err(|e| format!("{f}: {e}")));
    let done = (|| -> Result<Job, String> {
        let r = request(&read_text(file)?).map_err(|e| format!("{file}: {e}"))?;
        let read: Vec<(String, Vec<Row>)> = boms.iter().map(|f| Ok((std::path::Path::new(f).file_stem().unwrap_or_default().to_string_lossy().into_owned(), open(f)?))).collect::<Result<_, String>>()?;
        let red = red.map(|(a, b)| Ok::<_, String>((open(a)?, open(b)?))).transpose()?;
        Ok(work(&r, &read, red.as_ref().map(|(a, b)| (&a[..], &b[..]))))
    })();
    let j = match done {
        Ok(j) => j,
        Err(e) => return verdict::bad(e),
    };
    if let Some(to) = to {
        // A notice that is there already may have been sent.
        let wrote = std::fs::OpenOptions::new().write(true).create_new(true).open(to).and_then(|mut f| std::io::Write::write_all(&mut f, j.text().as_bytes()));
        if let Err(e) = wrote {
            return verdict::bad(format!("{to} was not written: {e}"));
        }
    }
    j.out(js)
}
