//! Row 117: a request for quotation put together as a folder to send: `statics rfq FILE.rfq --to FOLDER`. The model, the
//! drawing and the specifications are checked to be whole and copied in, with a cover letter, the scope and a quote form
//! that `statics quotes` reads back, and a list of the files with their SHA-256. Nothing is written while a check fails.

use std::path::Path;

use crate::field::{self, Book};
use crate::job::{read_text, Job};
use crate::verdict::{self, Check};

pub const HEADER: &str = "statics rfq 1";
pub const END: &str = "end of the request";

/// Why the bytes of a file of this name are not a whole file. None when nothing is seen to be wrong.
fn broken(name: &str, b: &[u8]) -> Option<&'static str> {
    if b.is_empty() {
        return Some("it is empty");
    }
    let has = |w: &[u8], from: usize| b[from..].windows(w.len()).any(|x| x == w);
    let tail = b.len().saturating_sub(2048);
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "step" | "stp" if !has(b"END-ISO-10303-21", tail) => Some("its last line END-ISO-10303-21 is not there: it is cut"),
        "dxf" if !String::from_utf8_lossy(&b[tail..]).trim_end().ends_with("EOF") => Some("its last line EOF is not there: it is cut"),
        "stl" => {
            let binary = b.len() >= 84 && b.len() as u64 == 84 + 50 * u64::from(u32::from_le_bytes([b[80], b[81], b[82], b[83]]));
            let text = b.starts_with(b"solid") && String::from_utf8_lossy(&b[tail..]).trim_end().lines().last().is_some_and(|l| l.trim_start().starts_with("endsolid"));
            (!binary && !text).then_some("it is cut: neither a whole binary STL nor a text STL that ends with endsolid")
        }
        "pdf" if !b.starts_with(b"%PDF-") || !has(b"%%EOF", tail) => Some("it is not a whole PDF"),
        _ => None,
    }
}

pub struct Package {
    pub job: Job,
    /// Name in the folder, and what it holds. Empty while a check fails.
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn make(text: &str, folder: &Path) -> Result<Package, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "request for quotation")?);
    let mut need = |k: &str| b.need(k, "Write it.").and_then(|g| if g.1.is_empty() { Err(format!("line {}: \"{k}\" is blank.", g.0)) } else { Ok(g.1) });
    let (part, rev, desc, material, reply) = (need("part number")?, need("revision")?, need("description")?, need("material")?, need("reply by")?);
    let currency = need("currency")?;
    let qg = b.need("quantities", "As in 10, 100, 1000.")?;
    let quantities: Vec<u64> = qg.1.split(',').map(|x| x.trim().parse::<u64>().ok().filter(|n| *n > 0).ok_or_else(|| format!("line {}: \"{x}\" is not a whole number above 0.", qg.0))).collect::<Result<_, _>>()?;
    let notes: Vec<String> = b.many("note").into_iter().map(|g| g.1).collect();
    let contact = b.once("contact")?.map(|g| g.1);
    let mut wanted: Vec<(&str, String)> = vec![];
    for k in ["model", "drawing", "specification"] {
        wanted.extend(b.many(k).into_iter().map(|g| (k, g.1)));
    }
    b.finish("part number, revision, description, material, reply by, currency, quantities, note, contact, model, drawing, specification")?;
    let mut j = Job::new(format!("Request for quotation {part} revision {rev}"));
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut listed = vec![];
    for k in ["model", "drawing"] {
        if !wanted.iter().any(|w| w.0 == k) {
            j.checks.push(Check::not_checked(k, format!("no {k} is named in the request.")));
        }
    }
    for (kind, path) in &wanted {
        // A request can come from somebody else: only files under its own folder go into what is sent.
        let file = crate::release::file_under(folder, path.strip_prefix("./").unwrap_or(path))
            .map_err(|_| format!("\"{path}\": a file is named by its way down from the folder of the request, with no .. and no / before it, and not through a link."))?;
        let name = file.file_name().ok_or_else(|| format!("\"{path}\" names no file."))?.to_string_lossy().into_owned();
        let label = format!("{kind} {name}");
        // Names that differ only in capitals are one file on macOS and Windows.
        let low = name.to_lowercase();
        if files.iter().any(|f| f.0.to_lowercase() == low) || ["cover.txt", "scope.csv", "quote.csv", "manifest.csv"].contains(&low.as_str()) {
            return Err(format!("two files of the package would be called {name}."));
        }
        match quarter_report::read_file(&file, crate::LARGEST_FILE) {
            Err(e) => j.checks.push(Check::with_margin(label, -1., 1., "", format!("it cannot be read: {e}"))),
            Ok(bytes) => match broken(&name, &bytes) {
                Some(why) => j.checks.push(Check::with_margin(label, -1., 1., "", why)),
                None => {
                    let ends = ["step", "stp", "pdf", "dxf", "stl"].contains(&low.rsplit('.').next().unwrap_or(""));
                    if ends {
                        j.checks.push(Check::with_margin(label, 0., 1., "", "read whole: its end is there"));
                    } else if *kind == "specification" {
                        j.checks.push(Check::with_margin(label, 0., 1., "", "there and not empty; this kind of file has no end mark to check"));
                    } else {
                        j.checks.push(Check::not_checked(label, "copied, but whether this kind of file is whole is not checked."));
                    }
                    listed.push(format!("{kind},{name},{},{}", bytes.len(), quarter_report::sha256(&bytes)));
                    files.push((name, bytes));
                }
            },
        }
    }
    j.value("files", files.len() as f64, "");
    if verdict::code(&j.checks) == 3 || ["model", "drawing"].iter().any(|k| !wanted.iter().any(|w| w.0 == *k)) {
        j.notes.push("No folder is written until every file is there and whole.".into());
        return Ok(Package { job: j, files: vec![] });
    }
    let q: Vec<String> = quantities.iter().map(u64::to_string).collect();
    let mut cover = format!("Request for quotation\nPart: {part}, revision {rev}\n{desc}\nMaterial: {material}\nQuantities: {}\nPlease reply by: {reply}\nCurrency: {currency}\n", q.join(", "));
    if let Some(c) = &contact {
        cover += &format!("Contact: {c}\n");
    }
    notes.iter().for_each(|n| cover += &format!("Note: {n}\n"));
    cover += "\nPlease fill in quote.csv: one line for each price break, with unit price, tooling and lead time, and send it back.\n\nFiles:\n";
    files.iter().for_each(|f| cover += &format!("  {}\n", f.0));
    files.push(("cover.txt".into(), cover.into_bytes()));
    files.push(("scope.csv".into(), format!("item,quantity per assembly\n{part},1\nend of the scope\n").into_bytes()));
    let breaks: String = quantities.iter().map(|q| format!("{part},{q},,,\n")).collect();
    files.push(("quote.csv".into(), format!("item,min qty,unit price ({currency}),tooling ({currency}),lead time (days)\n{breaks}end of the quote\n").into_bytes()));
    files.push(("manifest.csv".into(), format!("kind,file,bytes,sha256\n{}\n", listed.join("\n")).into_bytes()));
    Ok(Package { job: j, files })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics rfq FILE.rfq --to FOLDER [--json]";
    let (mut file, mut to, mut js) = (None, None, false);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--to" => to = it.next(),
            f if !f.starts_with("--") && file.is_none() => file = Some(a),
            _ => return verdict::bad(usage.into()),
        }
    }
    let (Some(file), Some(to)) = (file, to) else { return verdict::bad(usage.into()) };
    let here = Path::new(file).parent().unwrap_or(Path::new("."));
    let p = match read_text(file).and_then(|t| make(&t, here).map_err(|e| format!("{file}: {e}"))) {
        Ok(p) => p,
        Err(e) => return verdict::bad(e),
    };
    if !p.files.is_empty() {
        // A folder that is there already may have been sent.
        if let Err(e) = std::fs::create_dir(to) {
            return verdict::bad(format!("{to} was not written: {e}"));
        }
        for (name, bytes) in &p.files {
            if let Err(e) = std::fs::write(Path::new(to).join(name), bytes) {
                return verdict::bad(format!("{to} is not whole, {name} was not written: {e}"));
            }
        }
    }
    p.job.out(js)
}
