//! Statics by Quarter: the mechanical app.
//!
//! First slice: two compares that need no CAD kernel.
//! - `bom`: two BOM or PLM CSV exports, keyed by part number (revision,
//!   quantity, material, plus unit and description when present).
//! - `step`: two revisions of an ISO 10303-21 file: header fields, entity
//!   counts by type, and named parts. Never geometry.

/// The most that is read of a part, a sheet or a table: more would fill the memory.
pub const LARGEST_FILE: u64 = 1 << 30;

pub mod job;
pub mod body;
pub mod boltfatigue;
pub mod drive;
pub mod belt;
pub mod loopstack;
pub mod gdt;
pub mod journal;
pub mod bomtree;
pub mod ebom;
pub mod change;
pub mod bomfrom;
pub mod rfq;
pub mod cost;
pub mod print;
pub mod again;
pub mod explain;
pub mod bar;
pub mod bearings;
pub mod bearing_list;
pub mod review;
pub mod formula;
pub mod section;
pub mod rainflow;
pub mod tab;
pub mod life;
pub mod margins;
pub mod random;
pub mod heat;
pub mod temps;
pub mod thermal;
pub mod heatsink;
pub mod disc;
pub mod balance;
pub mod mass;
pub mod field;
pub mod laminate;
pub mod crack;
pub mod plate;
pub mod lug;
pub mod rotor;
pub mod bending;
pub mod basis;
pub mod verdict;
pub mod envelope;
pub mod tolerance;
pub mod weibull;
pub mod operating;
pub mod natural;
pub mod oring;
pub mod materials;
pub mod gear;
pub mod shared;
pub mod cg;
pub mod growth;
pub mod comply;
pub mod requirements;
pub mod vn;
pub mod separate;
pub mod airflow;
pub mod gap;
pub mod surface;
pub mod quotes;

pub mod allowable;
pub mod campbell;
pub mod creep;
pub mod cylinder;
pub mod divergence;
pub mod dxf;
pub mod edgerules;
pub mod fieldd;
pub mod fmea;
pub mod modecompare;
pub mod safelife;
pub mod sandwich;
pub mod spectrum;
pub mod testing;
pub mod weighed;
pub mod blade;
pub mod factors;
pub mod joint;
pub mod lcf;
pub mod inertia;
pub mod knockdown;
pub mod holefatigue;
pub mod cabin;
pub mod panel;
pub mod angled;
pub mod kt;
pub mod shaftdetails;
pub mod prying;
pub mod flightbolt;
pub mod hold;
pub mod problem;
pub mod wfd;
pub mod coupons;
pub mod layup;
pub mod gentol;
pub mod pattern;
pub mod rerun;
pub mod ties;
pub mod rivets;
pub mod flutterscreen;
pub mod insulation;
pub mod attach;
pub mod residual;
pub mod roundout;
pub mod shear;
pub mod thermstress;
pub mod wing;
pub mod bom;
pub mod csv;
pub mod fit;
pub mod sample;
pub mod samepart;
pub mod sketch;
pub mod stack;
pub mod sheet;
pub mod sources;
pub mod steps;
pub mod step;
pub mod stock;
pub mod sums;
pub mod threads;

use quarter_shell::{base_palette, AppInfo, Capability, Palette};

/// Statics' accent. The same value as `quarter_shell::accent::COLLET`, kept
/// here until the shell crate renames that constant, so this crate does not
/// break when it does.
pub const ACCENT: &str = "#2B7FF5";

pub fn app() -> AppInfo {
    AppInfo { name: "Statics", discipline: "mechanical", accent: ACCENT }
}

/// The base commands plus this discipline's first ones.
pub fn palette() -> Palette {
    let mut p = base_palette();
    p.register("statics.compare-bom", "Compare two BOM or PLM exports by part number", Capability::Compare)
        .expect("unique");
    p.register("statics.compare-step", "Compare two STEP revisions (header, entity counts, parts)", Capability::Compare)
        .expect("unique");
    p.register("statics.fea-runs-diff", "Which inputs changed between two FEA runs", Capability::Runs).expect("unique");
    p.register("statics.checkpoint-assembly", "Checkpoint the assembly folder", Capability::Checkpoints)
        .expect("unique");
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn registers_its_commands() {
        let p = super::palette();
        assert!(p.len() > 4);
        assert_eq!(super::app().title(), "Statics");
    }
}

/// Readers that no real file has proven, with what is not known: it stands at the top of every page (quarter_report).
pub fn unproven() -> Vec<(String, String)> {
    vec![
        ("STEP files with steps, keyways or plates with a hole".into(), "not among the 19 public parts that were tried, of which 14 were read from start to end".into()),
    ]
}

pub mod shop;
pub mod adhesive;
pub mod allot;
pub mod convert;
pub mod dims;
pub mod find;
pub mod fitfor;
pub mod flat;
pub mod keep;
pub mod linkage;
pub mod mesh;
pub mod release;
pub mod route;
pub mod hose;
pub mod ribs;
pub mod capability;
pub mod clash;
pub mod footprint;
pub mod within;
pub mod sag;
pub mod more_a;
pub mod branch;
pub mod cooling;
pub mod transmission;
pub mod mates;
pub mod frame;
pub mod topology;
pub mod solidmesh;
pub mod fe;
pub mod partdrawing;
pub mod partstress;
/// The mesh that `partstress` makes of a part, and its sums.
pub mod delaunay;
pub mod tetshape;
pub mod tetmesh;
pub mod tetsolve;
pub mod titleblock;
pub mod machining;
pub mod mould;
pub mod facets;
pub mod faces;
pub mod callouts;
pub mod cutfile;
pub mod picture;
pub mod stepedit;
pub mod pick;
pub mod agree;
pub mod drawing;
pub mod pdf;
pub mod datums;
pub mod geotol;
pub mod hard;
pub mod notes;
pub mod nounit;
pub mod mill;
pub mod coating;
pub mod process;
pub mod dfa;
pub mod designs;
pub mod advise;
/// The calculations that are kept as a page of text, for the window.
pub mod worksheets;

pub mod rowsb;
pub mod boardfit;
pub mod dxfneeds;
pub mod fai;
pub mod plans;
pub mod exportmark;
pub mod papers;
pub mod warmprops;
pub mod cfd;
pub mod heatmap;
pub mod heatsolve;
pub mod solidjobs;
pub mod fem;
pub mod cutout;
pub mod sky;
pub mod beams;
pub mod framejobs;
pub mod bond;
pub mod splice;
pub mod groundloads;
pub mod burst;
pub mod diagonal;
