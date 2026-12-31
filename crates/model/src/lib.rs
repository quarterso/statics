//! Parts that are drawn here. A part is a list of steps, kept as plain text ([`quarter_part`]), and a solid that is made from
//! it, again after every change ([`solid`]). Faces are known by the step that made them, such as "Plate.top", and
//! edges by the two faces beside them, so a rounded edge finds its edge again when a size changes.

pub mod assembly;
pub mod draw;
/// The command line of `statics-part`, also run by the window's program when it is started with `--part`.
pub mod part_cli;
pub mod solid;

pub use quarter_part as doc;
pub use quarter_part::{Doc, Make, Outline, Place, Shape, Step};
pub use solid::{Built, Engine, Wire};

/// Screws: the thread, the hole that lets it through closely and freely, the one to cut the thread in, the head of a
/// cap screw (wide, high) and of a flat one (wide). In mm, after ISO 273, 4762 and 10642.
pub const SCREWS: [(&str, f64, f64, f64, f64, f64, f64); 11] = [
    ("M1.6", 1.7, 1.8, 1.25, 3.0, 1.6, 3.4),
    ("M2", 2.2, 2.4, 1.6, 3.8, 2.0, 4.4),
    ("M2.5", 2.7, 2.9, 2.05, 4.5, 2.5, 5.5),
    ("M3", 3.2, 3.4, 2.5, 5.5, 3.0, 6.7),
    ("M4", 4.3, 4.5, 3.3, 7.0, 4.0, 9.0),
    ("M5", 5.3, 5.5, 4.2, 8.5, 5.0, 11.2),
    ("M6", 6.4, 6.6, 5.0, 10.0, 6.0, 13.4),
    ("M8", 8.4, 9.0, 6.8, 13.0, 8.0, 17.9),
    ("M10", 10.5, 11.0, 8.5, 16.0, 10.0, 22.4),
    ("M12", 13.0, 13.5, 10.2, 18.0, 12.0, 26.9),
    ("M16", 17.0, 17.5, 14.0, 24.0, 16.0, 33.6),
];
