//! The commands of rows 120 to 239 that came after the table in `main.rs`: their names, what each takes, and where each is found.

use std::path::Path;

use crate::job::{read_text, Job};
use crate::verdict::bad;

pub type Run = fn(&[String]) -> (String, String, i32);

pub const USAGE: &str = "  statics diagonal FILE.diagonal [--json]\n  \
  statics burst FILE.burst [--json]\n  \
  statics ground-loads FILE.ground [--json]\n  \
  statics splice FILE.splice [--json]\n  \
  statics bond FILE.bond [--json]\n  \
  statics internal-loads FILE.frame [--json]\n  \
  statics assembly-modes FILE.frame [--json]\n  \
  statics distortion FILE.frame [--json]\n  \
  statics cutout FILE.cutout [--json]\n  \
  statics joggle FILE.joggle [--json]\n  \
  statics solid-stress FILE.solid [--json]\n  \
  statics crack-field FILE.solid [--json]\n  \
  statics heat-solve FILE.heat [--json]\n  \
  statics heat-map MODEL.step --field FIELD.csv --svg OUT.svg [--limit \"90 C\"] [--stl-unit mm|in] [--json]\n  \
  statics cfd-check FILE.cfd [--json]\n  \
  statics thermal-statement FILE.statement [--to OUT.html] [--json]\n  \
  statics stress-report FILE.report [--to OUT.html] [--json]\n  \
  statics at-temperature COMMAND FILE --properties TABLE.csv --temperature \"120 C\" [--exposure \"1000 h\"] [--fixed \"line, line\"] [--json]\n  \
  statics export-mark FILE.marking [--to FOLDER] [--json]\n  \
  statics proposal FILE.proposal [--to OUT.html] [--json]\n  \
  statics test-procedure FILE.procedure [--to OUT.html] [--json]\n  \
  statics service-plan FILE.service [--to OUT.html] [--json]\n  \
  statics first-article FILE.fai [--to FOLDER] [--json]\n  \
  statics inspection-plan FILE.inspection [--to PLAN.csv] [--json]\n  \
  statics board-fit FILE.boardfit [--outline OUT.dxf] [--json]\n";

const JOBS: &[(&str, Run)] = &[
    ("board-fit", crate::boardfit::cli),
    ("inspection-plan", crate::fai::plan_cli),
    ("first-article", crate::fai::first_cli),
    ("service-plan", crate::plans::service_cli),
    ("test-procedure", crate::plans::procedure_cli),
    ("proposal", crate::plans::proposal_cli),
    ("export-mark", crate::exportmark::cli),
    ("cfd-check", crate::cfd::cli),
    ("heat-map", crate::heatmap::cli),
    ("heat-solve", crate::heatsolve::cli),
    ("crack-field", crate::solidjobs::crack_cli),
    ("solid-stress", crate::solidjobs::stress_cli),
    ("joggle", crate::cutout::joggle_cli),
    ("cutout", crate::cutout::cli),
    ("distortion", crate::framejobs::distortion_cli),
    ("assembly-modes", crate::framejobs::modes_cli),
    ("internal-loads", crate::framejobs::loads_cli),
    ("bond", crate::bond::cli),
    ("splice", crate::splice::cli),
    ("ground-loads", crate::groundloads::cli),
    ("burst", crate::burst::cli),
    ("diagonal", crate::diagonal::cli),
];

pub fn job(name: &str) -> Option<Run> {
    JOBS.iter().find(|j| j.0 == name).map(|j| j.1)
}

/// `statics NAME FILE [--json]` for a file that names other files beside it: `work` gets the text and the folder.
pub fn one_file_in(name: &str, argv: &[String], work: impl Fn(&str, &Path) -> Result<Job, String>) -> (String, String, i32) {
    let usage = format!("usage: statics {name} FILE [--json]");
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let [file] = files[..] else { return bad(format!("one file is needed. {usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known. {usage}"));
    }
    match read_text(file).and_then(|t| work(&t, Path::new(file).parent().unwrap_or(Path::new(""))).map_err(|e| format!("{file}: {e}"))) {
        Ok(j) => j.out(js),
        Err(e) => bad(e),
    }
}
