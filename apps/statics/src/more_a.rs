//! The commands of the job rows 1 to 119 that came last, in a list of their own, and what they share: cells of a table that may be blank.

pub type Cmd = fn(&[String]) -> (String, String, i32);

pub const COMMANDS: &[(&str, Cmd)] = &[
    ("assembly-review", crate::dfa::cli),
    ("process", crate::process::cli),
    ("coating", crate::coating::cli),
    ("mill-certificate", crate::mill::cli),
    ("notes", crate::notes::cli),
    ("hardness", crate::hard::cli),
    ("geometric", crate::geotol::cli),
    ("datums", crate::datums::cli),
    ("drawing", crate::drawing::cli),
    ("agree", crate::agree::cli),
    ("pick", crate::pick::cli),
    ("step-edit", crate::stepedit::edit_cli),
    ("step-clean", crate::stepedit::clean_cli),
    ("picture", crate::picture::cli),
    ("mould", crate::mould::cli),
    ("machining", crate::machining::cli),
    ("title-block", crate::titleblock::cli),
    ("part-drawing", crate::partdrawing::cli),
    ("fe", crate::fe::cli),
    ("part-stress", crate::partstress::cli),
    ("topology", crate::topology::cli),
    ("frame", crate::frame::cli),
    ("assembly", crate::mates::cli),
    ("transmission", crate::transmission::cli),
    ("cooling", crate::cooling::cli),
    ("branch", crate::branch::cli),
    ("threads", crate::threads::cli),
];

/// Told below the usage of the older commands.
pub const USAGE: &str = "\
\x20 statics assembly-review PARTS.csv [--min-index \"30 percent\"] [--json]\n\
\x20 statics process PROCESSES.csv --quantity N --material M --wall \"2 mm\" --size \"120 mm\" --tolerance \"0.1 mm\" [--json]\n\
\x20 statics coating FILE.coating [--json]\n\
\x20 statics mill-certificate FILE.mill [--json]\n\
\x20 statics notes FILE.notes [--json]\n\
\x20 statics hardness --from \"40 HRC\" [--doubt \"10 percent\" --least-strength \"1100 MPa\" --most-strength \"1400 MPa\"] | --tempered \"600 C\" --for \"1 h\" (--now-for \"2 h\" | --now-at \"620 C\") [--json]\n\
\x20 statics geometric FILE.geometric [--json]\n\
\x20 statics datums FILE.datums [--json]\n\
\x20 statics drawing FILE.pdf [--must \"WORDS + WORDS\"] [--expect \"ASME Y14.5-2018 + third angle\"] | --mark \"TEXT\" --page N --box \"X Y X Y\" --by NAME | --done ID --by NAME [--json]\n\
\x20 statics agree DRAWING.pdf MODEL.step PARTS.csv [--json]\n\
\x20 statics pick \"m6 socket\" [--grip \"10 mm\"] [--suppliers LIST.csv] [--json]\n\
\x20 statics step-edit IN.step --hole \"X Y Z\" --diameter \"8 mm\" --to OUT.step | --face \"0 0 1\" --at \"10 mm\" --by \"5 mm\" --to OUT.step\n\
\x20 statics step-clean IN.step [--unit mm|cm|m|in] [--sew \"0.01 mm\"] [--to OUT.step]\n\
\x20 statics picture MODEL --to OUT.png [--view V | --turn DEG --tilt DEG] [--size \"1200 800\"] [--high \"100 mm\"] [--hide \"A + B\"] [--only \"C\"] [--section \"x 10 mm\"] [--explode 1.5] [--spin 24] [--edges no] [--json]\n\
\x20 statics mould PART --pull \"0 0 1\" --draft \"1 deg\" --wall \"1.5 mm to 3 mm\" [--rib \"find 4\" | --rib \"1.2 mm high 8 mm\"]... [--rib-rule \"0.6 thick 3 high\" --nominal \"2.5 mm\"] [--json]\n\
\x20 statics machining PART --tool \"6 mm\" --reach 4 --hole-depth 5 --wall \"1 mm\" [--setups 2] [--json]\n\
\x20 statics title-block FILE.title [--json]\n\
\x20 statics part-drawing PART.step --title FILE.title [--callouts FILE.callouts] --to OUT.svg|OUT.dxf|OUT.pdf [--to ...] [--json]\n\
\x20 statics fe FILE.fe [--json]\n\
\x20 statics part-stress FILE.partstress [--report OUT.html] [--json]\n\
\x20 statics topology FILE.topology [--svg OUT.svg] [--json]\n\
\x20 statics frame FILE.frame [--json]\n\
\x20 statics assembly FILE.assembly [--to OUT.stl] [--json]\n\
\x20 statics transmission FILE.transmission [--json]\n\
\x20 statics cooling FILE.cooling [--json]\n\
\x20 statics branch new FOLDER BRANCH | status BRANCH FOLDER | merge BRANCH FOLDER --who NAME [--json]\n\
\x20 statics threads [metric|UNC|UNF|NAME] [--grades] [--json]\n\
";

/// A plain number of 0 or more in a cell. A blank cell is not 0: it is None.
pub fn number_cell(name: &str, line: usize, s: &str) -> Result<Option<f64>, String> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    let v = crate::field::bare(name, line, s)?;
    if v < 0. {
        return Err(format!("line {line}: the {name} is 0 or more."));
    }
    Ok(Some(v))
}

/// yes or no in a cell. A blank cell is None.
pub fn yes_cell(name: &str, line: usize, s: &str) -> Result<Option<bool>, String> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    crate::hold::yes(name, &(line, s.to_string())).map(Some)
}

/// The names in a cell, divided by +.
pub fn names_cell(s: &str) -> Vec<String> {
    s.split('+').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
}

pub fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned()
}
