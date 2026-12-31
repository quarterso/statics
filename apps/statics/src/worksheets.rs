//! The calculations that are kept as a page of text: the same files and the same engines as on the command line, with an example of each, for the window.
//! A page is told by its first line, so a file opens whatever its name ends with.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::field::first_line;
use crate::margins::Say;

pub type Run = fn(&[String]) -> (String, String, i32);

pub struct Page {
    pub id: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub example: &'static str,
    run: Run,
}

const fn p(id: &'static str, group: &'static str, name: &'static str, about: &'static str, example: &'static str, run: Run) -> Page {
    Page { id, group, name, about, example, run }
}

/// Pages of one group stand together.
pub const PAGES: &[Page] = &[
    // Your own formulas
    p("formula", "Your own formulas", "Worksheet: your own formulas", "Your inputs with units, your formulas and your limits. A formula with units that do not fit is refused.", include_str!("../samples/bracket.formula"), crate::formula::cli),
    // Drives
    p("gear", "Drives", "Spur gears", "Bending and contact stress of a pair of straight gears.", include_str!("../samples/spur-pair.gear"), crate::gear::cli),
    p("bevel", "Drives", "Bevel gears", "Sizes, forces on the shafts, bending and contact stress.", include_str!("../samples/rows/drive.bevel"), crate::angled::bevel_cli),
    p("worm", "Drives", "Worm gear", "Forces, efficiency, heat, and whether friction holds it when stopped.", include_str!("../samples/rows/hoist.worm"), crate::angled::worm_cli),
    p("transmission", "Drives", "Gear reducer, end to end", "Modules, shafts and bearings of each stage together.", include_str!("../samples/pages/reducer.transmission"), crate::transmission::cli),
    p("belt", "Drives", "Belts, chains, hoists", "Power, tension and life of a chain, a belt or a hoist.", include_str!("../samples/rows/conveyor.belt"), crate::belt::cli),
    p("drive", "Drives", "Clutches, brakes, couplings", "Torque, pressure and heat of a friction drive.", include_str!("../samples/rows/clutch.drive"), crate::drive::cli),
    p("shaft-details", "Drives", "Keys, splines, retaining rings", "The details of a shaft, each against its limit.", include_str!("../samples/rows/gearbox.shaftdetails"), crate::shaftdetails::cli),
    p("journal", "Drives", "Plain bearing", "Pressure, film and heat of a journal bearing.", include_str!("../samples/rows/shaft.journal"), crate::journal::cli),
    p("linkage", "Drives", "Linkage", "Positions, travel, link forces and drive torque of a flat mechanism.", include_str!("../samples/desk/fourbar.linkage"), crate::linkage::cli),
    p("assembly", "Drives", "Assembly with joints, moved", "Parts put on each other with hinges and sliders, moved through their range, with clashes of their boxes.", include_str!("../samples/pages/crank.assembly"), crate::mates::cli),
    // Joints
    p("lug", "Joints", "Lug and pin", "Net section, bearing and shear out of a lug.", include_str!("../samples/pages/clevis.lug"), crate::lug::cli),
    p("joint", "Joints", "Row of fasteners", "The load of each fastener, bearing, net section.", include_str!("../samples/splice.joint"), crate::joint::cli),
    p("splice", "Joints", "Splice", "A splice with its plates and rows of fasteners.", include_str!("../samples/r5b/wing.splice"), crate::splice::cli),
    p("prying", "Joints", "Prying of a fitting", "Prying and gapping of a bolted tension fitting.", include_str!("../samples/rows/fitting.prying"), crate::prying::cli),
    p("bolt-fatigue", "Joints", "Bolt fatigue", "A preloaded bolt under a load that comes and goes.", include_str!("../samples/rows/flange.boltfatigue"), crate::boltfatigue::cli),
    p("flight-bolt", "Joints", "Spaceflight bolt", "Preload, separation, strength, slip and locking.", include_str!("../samples/rows/deck.flightbolt"), crate::flightbolt::cli),
    p("adhesive", "Joints", "Lap joint, glued", "Shear and peel of a lap joint.", include_str!("../samples/desk/strap.adhesive"), crate::adhesive::cli),
    p("bond", "Joints", "Bonded joint", "Stress along a bonded joint.", include_str!("../samples/r5b/strap.bond"), crate::bond::cli),
    p("pattern", "Joints", "Position tolerance of a hole pattern", "Measured holes against the datums and within the pattern.", include_str!("../samples/rows/bolts.pattern"), crate::pattern::cli),
    // Strength
    p("part-stress", "Strength", "Stress in a part, as text", "The page behind Stress in a part: what is held, what is loaded, and the material, line by line. For the picture in color use the Stress page.", include_str!("../samples/pages/l-bracket.partstress"), crate::partstress::cli),
    p("section", "Strength", "Section properties", "Area, center, second moments and torsion of a section made of walls.", include_str!("../samples/pages/angle.section"), crate::section::cli),
    p("shear", "Strength", "Thin-walled section", "Shear flow, shear center and torsion, open or with cells.", include_str!("../samples/channel.shear"), crate::shear::cli),
    p("structure", "Strength", "Frame of beams", "Forces, moments and movement in a frame of beams.", include_str!("../samples/r5b/aircraft.frame"), crate::framejobs::loads_cli),
    p("structure-modes", "Strength", "Frame of beams: frequencies", "Natural frequencies of a frame of beams.", include_str!("../samples/r5b/wing.frame"), crate::framejobs::modes_cli),
    p("plate", "Strength", "Plate buckling", "A flat plate under compression and shear.", include_str!("../samples/pages/web.plate"), crate::plate::cli),
    p("panel", "Strength", "Stiffened panel", "Effective skin, crippling and column buckling.", include_str!("../samples/rows/wing.panel"), crate::panel::cli),
    p("kt", "Strength", "Stress concentration", "The peak stress from your own curves.", include_str!("../samples/rows/shoulder.kt"), crate::kt::cli),
    p("cutout", "Strength", "Cutout in a web", "The loads around a hole in a shear web.", include_str!("../samples/r5b/window.cutout"), crate::cutout::cli),
    p("natural", "Strength", "Natural frequency", "The first frequency against what shakes the part.", include_str!("../samples/bracket.natural"), crate::natural::cli),
    p("topology", "Strength", "Where material is needed", "A flat part, and which of its cells carry the load.", include_str!("../samples/pages/beam.topology"), crate::topology::cli),
    // Fatigue and cracks
    p("crack", "Fatigue and cracks", "Crack growth", "Life from a first crack to the critical one.", include_str!("../samples/pages/skin.crack"), crate::crack::cli),
    p("residual", "Fatigue and cracks", "Residual strength", "A cracked plate against limit load.", include_str!("../samples/rows/skin.residual"), crate::residual::cli),
    p("lcf", "Fatigue and cracks", "Low cycle fatigue", "Life by strain for each start and stop.", include_str!("../samples/disc-hole.lcf"), crate::lcf::cli),
    p("hole-fatigue", "Fatigue and cracks", "Fatigue at a fastener hole", "Severity factor, and life from your S-N curve.", include_str!("../samples/rows/splice.holefatigue"), crate::holefatigue::cli),
    // Composites
    p("laminate", "Composites", "Laminate", "Stiffness of a layup, and stress in each ply.", include_str!("../samples/pages/panel.laminate"), crate::laminate::cli),
    p("layup", "Composites", "Layup rules", "The rules of a layup in each zone.", include_str!("../samples/rows/skin.layup"), crate::layup::cli),
    p("knockdown", "Composites", "Knocked-down allowable", "An allowable for temperature, moisture and other effects.", include_str!("../samples/rows/skin.knockdown"), crate::knockdown::cli),
    // Turning parts
    p("rotor", "Turning parts", "Turning ring or disc", "Stress of an even disc that turns.", include_str!("../samples/pages/ring.rotor"), crate::rotor::cli),
    p("disc", "Turning parts", "Turning disc with a profile", "Stress and burst speed of a disc with a changing thickness.", include_str!("../samples/pages/flywheel.disc"), crate::disc::cli),
    p("blade", "Turning parts", "Turning blade", "Load and stress along a blade.", include_str!("../samples/turbine.blade"), crate::blade::cli),
    p("burst", "Turning parts", "Containment", "Whether a case holds a piece that comes off.", include_str!("../samples/r5b/fan.burst"), crate::burst::cli),
    // Seals, heat and flow
    p("oring", "Seals, heat and flow", "O-ring", "Squeeze, stretch and fill of a groove.", include_str!("../samples/piston-seal.oring"), crate::oring::cli),
    p("operating", "Seals, heat and flow", "Pump duty point", "Where the curve of the pump meets that of the pipe.", include_str!("../samples/pump.duty"), crate::operating::cli),
    p("cooling", "Seals, heat and flow", "Cooling loop", "Pipes, pump and cooler of a loop.", include_str!("../samples/pages/loop.cooling"), crate::cooling::cli),
    p("insulation", "Seals, heat and flow", "Insulation", "A heat pulse through insulation, and the least thickness.", include_str!("../samples/rows/bay.insulation"), crate::insulation::cli),
    p("thermstress", "Seals, heat and flow", "Thermal stress", "Joined parts of different temperature or material.", include_str!("../samples/skin-frame.thermstress"), crate::thermstress::cli),
    // Making it
    p("flat", "Making it", "Sheet metal, flat pattern", "Flanges and holes of a bent part, its flat pattern and its DXF.", include_str!("../samples/desk/tray.flat"), crate::flat::cli),
    p("frame", "Making it", "Welded frame, cut list", "The length and the angles of every cut, the mass, the welds and the bars to buy.", include_str!("../samples/pages/table.frame"), crate::frame::cli),
    p("route", "Making it", "Tube, hose or cable", "Cut length, bend table and clearances.", include_str!("../samples/desk/fuel.route"), crate::route::cli),
    p("cost", "Making it", "Cost of a part", "Material, machine time, setup and quantity.", include_str!("../samples/rows/bracket.cost"), crate::cost::cli),
    p("tolcost", "Making it", "Tolerances by cost", "The cheapest tolerances that hold a gap.", include_str!("../samples/desk/spacer.tolcost"), crate::allot::cli),
    p("dimensions", "Making it", "Dimension scheme", "Whether every size is there once.", include_str!("../samples/desk/plate.dims"), crate::dims::cli),
    p("loop", "Making it", "Tolerance loop", "A gap around a loop of sizes and angles.", include_str!("../samples/rows/arm.loop"), crate::loopstack::cli),
    p("gdt", "Making it", "Geometric tolerance, worked out", "Virtual condition and bonus of a feature.", include_str!("../samples/rows/cover.gdt"), crate::gdt::cli),
    p("notes", "Making it", "Finish and treatment notes", "Finish, heat treatment and coating notes that fit together.", include_str!("../samples/pages/housing.notes"), crate::notes::cli),
    p("coating", "Making it", "Coating", "Which coating holds, and the size before it.", include_str!("../samples/pages/cover.coating"), crate::coating::cli),
    p("mill-certificate", "Making it", "Material certificate", "A certificate against what was ordered.", include_str!("../samples/pages/plate.mill"), crate::mill::cli),
    // Aircraft and vehicles
    p("wing", "Aircraft and vehicles", "Wing loads", "Shear, bending and torque along a wing.", include_str!("../samples/tapered.wing"), crate::wing::cli),
    p("wing-structure", "Aircraft and vehicles", "Wing as a frame of beams", "Forces and moments along a wing that is modeled as beams.", include_str!("../samples/r5b/aircraft.frame"), crate::framejobs::loads_cli),
    p("ground-loads", "Aircraft and vehicles", "Landing loads", "Loads on the gear from landing and taxi.", include_str!("../samples/r5b/jet.ground"), crate::groundloads::cli),
    p("cabin", "Aircraft and vehicles", "Pressure cabin", "Skin, frames and stringers under pressure.", include_str!("../samples/rows/fuselage.cabin"), crate::cabin::cli),
    p("diagonal", "Aircraft and vehicles", "Diagonal tension", "A thin web after it buckles in shear.", include_str!("../samples/r5b/spar.diagonal"), crate::diagonal::cli),
    p("body", "Aircraft and vehicles", "Ground reactions of a rigid body", "Forces that hold a rigid body in place.", include_str!("../samples/rows/beam.body"), crate::body::cli),
    p("launch-loads", "Aircraft and vehicles", "Launch loads", "Launch loads into each attachment.", include_str!("../samples/rows/box.launch"), crate::attach::launch_cli),
    p("crash-loads", "Aircraft and vehicles", "Crash loads", "Emergency landing loads on a seat or a mass item.", include_str!("../samples/rows/seat.crash"), crate::attach::crash_cli),
    p("flutter-screen", "Aircraft and vehicles", "Flutter screening", "Frequency ratios and mass balance of a control surface.", include_str!("../samples/rows/aileron.flutter"), crate::flutterscreen::cli),
    p("wfd", "Aircraft and vehicles", "Widespread fatigue damage", "Against the limit of validity.", include_str!("../samples/rows/fleet.wfd"), crate::wfd::cli),
];

/// What came out: each line, with its result when it is a check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub lines: Vec<(Option<Say>, String)>,
    /// Why the page was not worked out. Then there are no lines.
    pub refused: Option<String>,
    pub code: i32,
}

impl Answer {
    /// The result of the whole page, in the words of every app.
    pub fn result(&self) -> String {
        if self.refused.is_some() {
            return "Not checked".into();
        }
        let count = |s: Say| self.lines.iter().filter(|l| l.0 == Some(s)).count();
        let (pass, fail, open) = (count(Say::Pass), count(Say::Fail), count(Say::NotChecked));
        if pass + fail + open == 0 { "No limit was checked".into() } else { format!("{pass} passed, {fail} failed, {open} not checked") }
    }

    /// The worst of its checks. A page without one, and one that the engine does not pass, is never a pass.
    pub fn worst(&self) -> Say {
        if self.refused.is_some() {
            Say::NotChecked
        } else if self.code == 3 || self.lines.iter().any(|l| l.0 == Some(Say::Fail)) {
            Say::Fail
        } else if self.code == 0 && self.lines.iter().any(|l| l.0 == Some(Say::Pass)) && !self.lines.iter().any(|l| l.0 == Some(Say::NotChecked)) {
            Say::Pass
        } else {
            Say::NotChecked
        }
    }
}

/// The page that a text is of, by its first line. Of two with the same first line the first one, or `like` when it is one of them.
pub fn of_text(text: &str, like: Option<usize>) -> Option<usize> {
    let head = first_line(text)?;
    let same = |i: &usize| first_line(PAGES[*i].example) == Some(head);
    like.filter(|i| *i < PAGES.len() && same(i)).or_else(|| (0..PAGES.len()).find(same))
}

fn say_of(line: &str) -> Option<Say> {
    let l = line.trim_start();
    // The worksheet writes the word without brackets.
    [("[PASS]", Say::Pass), ("[FAIL]", Say::Fail), ("[Not checked]", Say::NotChecked), ("PASS  ", Say::Pass), ("FAIL  ", Say::Fail), ("NOT CHECKED  ", Say::NotChecked)].into_iter().find(|w| l.starts_with(w.0)).map(|w| w.1)
}

/// A folder that is gone when this is.
pub(crate) struct Room(pub(crate) std::path::PathBuf);

impl Room {
    pub(crate) fn new() -> Result<Room, String> {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("statics-page-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).map_err(|e| format!("no room for the calculation in {}: {e}", d.display()))?;
        Ok(Room(d))
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The engine on this text. A page that is saved is read where it lies, so that a file it names beside it is found.
fn go(page: &Page, text: &str, saved: Option<&Path>, more: impl Fn(&Path) -> Vec<String>) -> Result<(String, String, i32, Room), String> {
    let room = Room::new()?;
    let at = match saved.filter(|f| std::fs::read(f).is_ok_and(|b| b == text.as_bytes())) {
        Some(f) => f.to_path_buf(),
        None => {
            let f = room.0.join("page.txt");
            std::fs::write(&f, text).map_err(|e| format!("no room for the calculation: {e}"))?;
            f
        }
    };
    let name = at.to_string_lossy().into_owned();
    let mut args = vec![name.clone()];
    args.extend(more(&room.0));
    let (out, err, code) = (page.run)(&args);
    // The person knows which page it is.
    let err = err.strip_prefix("refused: ").unwrap_or(&err).replace(&format!("{name}: "), "").replace(&name, "this page");
    Ok((out, err.trim().to_string(), code, room))
}

/// Works a page out, as the command does.
pub fn work(page: &Page, text: &str, saved: Option<&Path>) -> Answer {
    match go(page, text, saved, |_| vec![]) {
        Ok((out, err, code, _)) if code != 2 && err.is_empty() => Answer { lines: out.lines().filter(|l| !l.trim().is_empty()).map(|l| (say_of(l), l.trim_end().to_string())).collect(), refused: None, code },
        Ok((_, err, code, _)) => Answer { lines: vec![], refused: Some(if err.is_empty() { "it was refused without a reason.".into() } else { err }), code },
        Err(e) => Answer { lines: vec![], refused: Some(e), code: 2 },
    }
}

/// The drawing that a page can make beside its numbers: the option of the command, and the ending of the file.
pub fn drawing(page: &Page) -> Option<(&'static str, &'static str)> {
    match page.id {
        "flat" => Some(("--dxf", "dxf")),
        "topology" => Some(("--svg", "svg")),
        _ => None,
    }
}

/// The bytes of that drawing. Refused when a check of the page fails, as on the command line.
pub fn draw(page: &Page, text: &str, saved: Option<&Path>) -> Result<Vec<u8>, String> {
    let (flag, ending) = drawing(page).ok_or("this page makes no drawing.")?;
    let to = |room: &Path| room.join(format!("drawing.{ending}"));
    let (_, err, _, room) = go(page, text, saved, |room| vec![flag.to_string(), to(room).to_string_lossy().into_owned()])?;
    std::fs::read(to(&room.0)).map_err(|_| if err.is_empty() { "no drawing was made.".to_string() } else { err })
}

/// A page to print or to hand over: what went in, and what came out.
pub fn html(page: &Page, name: &str, text: &str, a: &Answer) -> String {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let row = |(say, l): &(Option<Say>, String)| {
        let class = match say { Some(Say::Pass) => "pass", Some(Say::Fail) => "fail", Some(Say::NotChecked) => "open", None => "" };
        format!("<div class=\"{class}\">{}</div>\n", safe(l))
    };
    let body: String = a.refused.iter().map(|w| format!("<div class=\"open\">Not checked: {}</div>\n", safe(w))).chain(a.lines.iter().map(row)).collect();
    format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{0}</title><style>body{{font:14px/1.5 sans-serif;max-width:60em;margin:2em auto;padding:0 1em}}pre,.out{{font:12px/1.6 monospace;white-space:pre-wrap;border:1px solid #bbb;padding:1em}}.pass{{color:#060}}.fail{{color:#a00;font-weight:bold}}.open{{color:#850}}</style></head><body>\n<h1>{0}</h1>\n<p>{1}. {2}.</p>\n<h2>Results</h2>\n<div class=\"out\">{body}</div>\n<h2>Inputs</h2>\n<pre>{3}</pre>\n<p>Statics {4}, {5}. SHA-256 of the inputs: {6}</p>\n<p>Whether the part is acceptable is for the engineer to decide.</p>\n</body></html>\n",
        safe(page.name), safe(name), safe(&a.result()), safe(text), env!("CARGO_PKG_VERSION"), quarter_report::today(), quarter_report::sha256(text.as_bytes()))
}
