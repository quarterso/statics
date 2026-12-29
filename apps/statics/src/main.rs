//! The `statics` binary.
//!
//! ```text
//! statics [help]                            how to use it
//! statics bom A.csv B.csv [--sum-duplicates] [--format json|text]
//! statics step A.step B.step [--format json|text]
//! statics step-info FILE.step               header, counts and parts of one file
//! statics sketch FILE.part STEP [COMMAND]   the sketch of a step: what holds, what is free, and commands to change it
//! statics look PART                         the sizes of a part: around it, volume, round holes and outsides
//! statics check SHEET.check [--to PAGE.html|TABLE.xlsx]... [--keep-sizes] [--json]
//! statics again OLD.check NEW.check [--json]   run a sheet again after a change: what was changed, and which verdicts with it
//! statics review FILE.review [--json]      a design review kept as text: criteria, decisions, open points, finished or not
//! statics formula FILE.formula [--json]    your own formulas, with units, held against limits
//! statics life CURVE.sn HISTORY.csv --mean swt --scatter 3 --unit MPa   fatigue life under a spectrum: S-N curve, mean stress rule, Miner's sum
//! statics temps EXPORT --margin "10 K" --limits LIMITS.csv   peak temperature of each part in a solver export against its limit
//! statics thermal FILE.thermal [--json]       thermal resistance chain with parallel paths, each part against its limit
//! statics heatsink SINKS.csv --power "20 W" --ambient "40 C" --limit "125 C" --other "1.5 K/W" --airflow "2 m/s"   which heat sinks hold
//! statics margins TABLE.csv [--cases a,b,c] [--json]       margin of safety of every check, and the lowest per part and load case
//! statics random SPECTRUM.csv --fn 100 --q 10 --stress-per-g 2 --allowable 60   Miles' equation and the three-sigma stress
//! statics disc FILE.disc [--json]          burst margin of a spinning disc from its average hoop stress and its strength
//! statics cg CASES.csv --envelope ENVELOPE.csv [--way a,b,c]   each loading case (typed or from balance) against a typed weight and CG envelope
//! statics growth ESTIMATES.csv --growth "..." --target "1500 kg" --reserve "20 kg"   dated weight estimates with growth by maturity, against a target and a reserve
//! statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER   each paragraph to a means, a report and a status: closed or not
//! statics requirements REQUIREMENTS.csv [--json]   performance requirements, each traced to a result of a check (a --json output or a typed result with its source)
//! statics vn FILE.vn [--points POINTS.csv] [--svg DRAWING.svg] [--json]   V-n diagram: stall lines, limit load factors, discrete gust (Pratt), flight points inside or outside, drawn as an SVG
//! statics separate MODES.csv --excitation EXCITATION.csv --separation "15 percent" --complete-to "2000 Hz"   part modes against rotor, engine or launch excitation
//! statics airflow --power "60 W" --rise "10 K" --density "1.2 kg/m3" --flow "0.005 m3/s"   enclosure cooling by air: needed airflow and air rise
//! statics gap TABLE.csv --tolerance "5 percent"   a solver result against a hand sum, gaps over a percentage flagged, signs that differ always
//! statics surface --area "0.2 m2" --power "30 W" --ambient "25 C" --limit "60 C" --emissivity 0.85 --surroundings "25 C" --h "10 W/m2/K"   surface temperature from convection and radiation
//! statics quotes SCOPE.csv QUOTE.csv ... --quantities 10,100,1000   supplier quotes on one scope: what is missing, total by quantity, the cheapest of the complete ones
//! statics balance PARTS.csv [--mass-unit kg] [--length-unit mm]   total mass, centre of mass and moments of a parts list
//! statics mass ASSEMBLY.step [--densities DENSITIES.csv]   mass, centre of mass and inertia of an assembly, every use at its place
//! statics laminate FILE.laminate [--json]  classical laminate theory: ABD, ply stresses, first ply failure, layup rules
//! statics crack FILE.crack [--json]        crack growth by the Paris law, critical size, residual strength, inspection interval
//! statics plate FILE.plate [--json]        buckling of a flat plate in compression, shear or both
//! statics lug FILE.lug [--json]            a lug under an axial and a transverse load, and its pin
//! statics rotor FILE.rotor [--json]        hoop and radial stress in a flat rotating disc or ring, against a strength
//! statics bending FILE.section --mx .. --my .. --tension-limit .. --compression-limit ..   two-axis bending stress of a section
//! statics basis COUPONS.csv [--min-coupons N] [--require-b X] [--json]   B-basis and A-basis values from coupon tests
//! statics envelope CASES.csv --limits LIMITS.csv [--unit U] [--cases a,b,c]   the critical case at each location, against a limit per location
//! statics tolerance SIZES.csv --min "0.05 mm" --max "1 mm" [--cpk-target X] [--yield-target P] [--sigma-target Z] [--simulate N --seed S]   a statistical stack
//! statics weibull DATA.csv [--unit U] [--min-failures N] [--confidence P] [--life P] [--require-life X]   Weibull from failure data with suspended items
//! statics operating FILE.duty [--json]     where a pump or fan curve meets the system curve
//! statics natural FILE.natural [--json]    natural frequency of a beam, a plate or a mass on a spring, against a limit
//! statics oring FILE.oring [--json]        an O-ring groove: squeeze, stretch, fill and gap at the worst tolerances
//! statics materials TABLE.csv --shape beam --limited-by stiffness   compare materials by performance index, strength, stiffness, mass and cost
//! statics gear FILE.gear [--json]          spur and helical gears: size, contact ratio, undercut, bending and contact stress
//! statics body FILE [--json]               a free body: support reactions, and a stress turned to principal stresses
//! statics bolt-fatigue FILE [--json]       fatigue, proof load and separation of a preloaded bolt
//! statics drive FILE [--json]              disc clutch or brake, band brake, shoe brake, flywheel, flange coupling
//! statics belt FILE [--json]               a flat or V belt, a roller chain, a wire rope
//! statics loop FILE [--json]               a tolerance stack in two or three directions, with angles and rotations
//! statics gdt FILE [--json]                MMC, LMC, RFS, projected zone: bonus, virtual condition, measured position
//! statics journal FILE [--json]            a journal bearing: film thickness, pressure, friction, side flow
//! statics ebom-mbom EBOM.csv MBOM.csv      engineering against manufacturing BOM, for each variant
//! statics change REQUEST --bom P.csv ...   where-used, impact, redline and notice of an engineering change
//! statics bom-from ASSEMBLY.step [...]     a BOM from the model: levels, weight, cost
//! statics rfq FILE.rfq --to FOLDER         a request for quotation as a folder, the files checked whole
//! statics cost FILE [--json]               what a part should cost at each quantity, against a quote
//! statics print PART.stl --build ".. mm"   a part for 3D printing: closed, fits, overhang and support, thin walls
//! statics clash ASSEMBLY.step              bodies of an assembly that are in each other
//! statics within MODEL.step --envelope "X; Y; Z"   does the model fit its product envelope
//! statics footprint BOM.csv --factors F.csv   energy and carbon from a BOM export
//! statics residual FILE.residual   residual strength of a cracked plate against limit load
//! statics crash-loads FILE.crash   emergency landing loads on a seat or a mass item and its attachments
//! statics launch-loads FILE.launch   launch loads: quasi-static factors with random vibration, into each attachment
//! statics insulation FILE.insulation   insulation through a heat pulse: structure temperature and least thickness
//! statics flutter-screen FILE.flutter   flutter screening: frequency ratios and mass balance of a control surface
//! statics rivets LOADS.csv --table TABLE.csv --basis A|B|S --ultimate F --yield F --fitting F   rivets and pins against your table of allowables
//! statics ties TIES.csv --register REGISTER.csv   calculations tied to the revision of their drawing and loads
//! statics rerun COMMAND OLD NEW   a calculation worked again after a change: changed lines, and each margin before and after
//! statics problem FILE.problem   a failure record (NCR, 8D): containment, cause, fix, proof
//! statics capability MEASURED.csv --cpk 1.33   tolerances from measured pieces against the vendor's guide
//! statics flat FILE.flat [--dxf OUT.dxf]  sheet metal: bend allowance by your K factor, flat pattern and DXF
//! statics linkage FILE.linkage [--json]    planar linkage: positions, travel, link forces and drive torque
//! statics route FILE.route [--json]        tube, hose or cable route: cut length, bend table, clearances; a hose whose end moves: length, slack, bend radius
//! statics dimensions FILE.dims [--json]    dimension scheme: complete, nothing doubled, limits and reference sizes
//! statics fit-for 25 sliding               a preferred fit picked from what the shaft has to do
//! statics tolcost FILE.tolcost [--json]    the cheapest tolerances that hold a gap
//! statics adhesive FILE.adhesive [--json]  shear and peel of a lap joint
//! statics mesh quality|converge FILE       mesh quality of an .inp file, and convergence over three meshes
//! statics versions save|list|changes|back|verify FOLDER ...   versions of a part's folder
//! statics find FOLDER PARTNUMBER           the newest revision of each file of a part
//! statics release new|check-off|approve|reject|status|new-key FILE.release ...   release and approval of a design, with signatures
//! statics bom-convert SOURCE.csv --like HEADER.csv --to OUT.csv   a BOM rewritten in another tool's columns
//! statics fit 50 H7/g6 [--least CLEARANCE] [--most CLEARANCE] [--json]   the limits and the clearance of a hole and a shaft
//! statics shear FILE.shear [--json]        shear flow, shear centre, torsion and bending of a thin-walled section, open or with cells
//! statics factors PARTS.csv --factors FACTORS.csv --class NAME   design, proof and test factors with their sources, fitting, bearing, casting on top
//! statics allowable TABLE.csv --material M ... --path single|redundant   your allowables table: A-basis or B-basis by load path
//! statics wing FILE.wing [--json]          shear, bending and torque along a wing from lift and inertia relief
//! statics blade FILE.blade [--json]        centrifugal load and stress along a blade
//! statics lcf FILE.lcf [--json]            low cycle fatigue life per start and stop by strain-life
//! statics thermstress FILE.thermstress     thermal stress between joined parts and the margin with mechanical stress
//! statics joint FILE.joint [--json]        load of each fastener in a row, bearing, net section and bearing-bypass
//! statics testreport RESULTS.csv --limits L.csv ...   prototype test report held against limits
//! statics testplan PLAN.csv [--results R.csv]   test plan that backs an analysis, and test against analysis
//! statics fmea TABLE.csv --rpn N --severity N   design FMEA
//! statics weighed PARTS.csv --weighed W.csv     weighed masses replace estimates
//! statics cylinder FILE.cylinder            buckling of a thin cylinder, axial load and pressure
//! statics creep FILE.creep                  creep and stress rupture by Larson-Miller
//! statics sandwich FILE.sandwich            face wrinkling, core shear, dimpling
//! statics divergence FILE.divergence        wing divergence and aileron reversal speed
//! statics campbell FILE.campbell [--svg F]  blade frequencies against engine orders
//! statics edge-rules FILE.edges             hole edge distance and pitch rules
//! statics spectrum FILE.spectrum            load spectrum of a flight profile with the ground-air-ground cycle
//! statics safelife FILE.safelife            safe life with a scatter factor
//! statics modes-compare PRED.csv --test T.csv ...   ground vibration test against predicted modes
//! statics flight-bolt FILE [--json]        a spaceflight fastener by NASA-STD-5020B: preload, separation, strength, slip, locking
//! statics prying FILE [--json]             prying and gapping of a bolted tension fitting
//! statics shaft-details FILE [--json]      keys, splines, retaining rings and notched sections of a shaft
//! statics kt FILE [--json]                 a stress concentration factor from your curves, and the peak stress
//! statics bevel FILE [--json]              straight bevel gears: sizes, forces on the shafts, bending and contact stress
//! statics worm FILE [--json]               a worm gear: forces, efficiency, heat, and whether friction holds it when stopped
//! statics panel FILE [--json]              a stiffened panel in compression: effective skin, crippling, column buckling
//! statics cabin FILE [--json]              a pressure cabin: hoop and long stress in the skin, frame and stringer loads
//! statics hole-fatigue FILE [--json]       fatigue at a fastener hole: severity factor and life from your S-N curve
//! statics knockdown FILE [--json]          an allowable knocked down for temperature, moisture and other effects
//! statics inertia ITEMS.csv --products integral   mass, centre and inertia of a whole vehicle from its items
//! statics pattern FILE [--json]            a position tolerance on a pattern of holes or pins, to the datums and within the pattern
//! statics general-tolerance DIMS.csv [--shop m]   the class of a general tolerance note (ISO 2768-1)
//! statics layup FILE [--json]              layup rules of a laminate in every zone of its ply drops
//! statics composite-basis COUPONS.csv ...  composite allowables after hot-wet, open hole and impact, from coupons
//! statics wfd FILE [--json]                widespread fatigue damage against the limit of validity
//! statics designs COMMAND A B ...          alternate designs beside each other: which hold, and which is best
//! statics advise COMMAND FILE --change L   the smallest change of a line that removes a failure
//! (the commands of `more_a` tell their usage below these)
//! ```
//! Exit codes are the suite's: 0 same, 1 differs, 2 refused, 3 a limit crossed, 5 not everything checked.

use std::process::ExitCode as ProcessExit;

use quarter_engine::{ExitCode, ReportError};
use quarter_report::usage;
use statics::sheet::{self, Sheet};
use statics::{bom, sketch, step};

const USAGE: &str = "usage:\n  statics bom A.csv B.csv [--sum-duplicates] [--format json|text]\n  \
statics step A.step B.step [--format json|text]\n  statics step-info FILE.step\n  \
statics look PART\n  statics sketch FILE.part STEP [\"COMMAND\" ...] [--format text]\n  \
statics check SHEET.check [--to PAGE.html|TABLE.xlsx]... [--keep-sizes] [--json]\n  \
statics again OLD.check NEW.check [--json]\n  \
statics fit SIZE [HOLE/SHAFT] [--least CLEARANCE] [--most CLEARANCE] [--json]\n  \
statics bearing --list BEARINGS.csv --radial N --axial N --speed RPM --life HOURS [--static FACTOR] [--bore MM] [--to SHEET.check] [--json]\n  \
statics review FILE.review [--json]   statics review new FILE.review\n  \
statics formula FILE.formula [--json]\n  \
statics section FILE.section [--json]\n  \
statics rainflow HISTORY.csv [--residue half|full] [--column NAME|N] [--whole] [--json]\n  \
statics life CURVE.sn HISTORY.csv|--table BLOCKS.csv --mean goodman|gerber|morrow|swt|none --scatter J (--unit MPa | --factor F) [--blocks B] [--column NAME|N] [--whole] [--json]\n  \
statics margins TABLE.csv [--cases a,b,c] [--json]\n  \
statics temps EXPORT --margin \"10 K\" (--limits LIMITS.csv | --limit \"125 C\" | --limit \"NAME=125 C\" ...) [--unit U] [--rows N] [--json]\n  \
statics thermal FILE.thermal [--json]\n  \
statics heatsink SINKS.csv --power \"20 W\" --ambient \"40 C\" --limit \"125 C\" --other \"1.5 K/W\" --airflow \"2 m/s\" [--rows N] [--json]\n  \
statics random SPECTRUM.csv --fn HZ --q Q --stress-per-g S --allowable A [--json]\n  \
statics disc FILE.disc [--json]\n  \
statics laminate FILE.laminate [--json]\n  \
statics crack FILE.crack [--json]\n  \
statics plate FILE.plate [--json]\n  \
statics lug FILE.lug [--json]\n  \
statics rotor FILE.rotor [--json]\n  \
statics bending FILE.section --mx M --my M --tension-limit S --compression-limit S [--json]\n  \
statics basis COUPONS.csv [--unit U] [--min-coupons N] [--min-batches N] [--require-b X] [--require-a X] [--json]\n  \
statics envelope CASES.csv --limits LIMITS.csv [--unit U] [--cases a,b,c] [--json]\n  \
statics tolerance SIZES.csv (--min \"0.05 mm\" | --max \"1 mm\") [--unit U] [--cpk-target X] [--yield-target PERCENT] [--sigma-target Z] [--simulate N] [--seed S] [--json]\n  \
statics weibull DATA.csv [--unit U] [--min-failures N] [--confidence P] [--life P] [--require-life X] [--json]\n  \
statics operating FILE.duty [--json]\n  \
statics natural FILE.natural [--json]\n  \
statics oring FILE.oring [--json]\n  \
statics materials TABLE.csv --shape tie|beam|plate --limited-by stiffness|strength [--min-strength S] [--min-stiffness S] [--max-density S] [--max-cost X] [--cost-unit U] [--json]\n  \
statics gear FILE.gear [--json]\n  \
statics balance PARTS.csv [--mass-unit kg] [--length-unit mm] [--case NAME] [--json]\n  \
statics mass ASSEMBLY.step [--densities DENSITIES.csv] [--json]\n  \
statics cg CASES.csv --envelope ENVELOPE.csv [--weight-unit kg] [--arm-unit mm] [--source cases|parts] [--axis x|y|z] [--way a,b,c] [--steps N] [--json]\n  \
statics growth ESTIMATES.csv --growth \"estimated=10 percent,calculated=5 percent,weighed=1 percent\" --target \"1500 kg\" --reserve \"20 kg\" [--mass-unit kg] [--json]\n  \
statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER [--json]\n  \
statics requirements REQUIREMENTS.csv [--json]\n  \
statics vn FILE.vn [--points POINTS.csv] [--svg DRAWING.svg] [--json]\n  \
statics separate MODES.csv --excitation EXCITATION.csv --separation \"15 percent\" --complete-to \"2000 Hz\" [--json]\n  \
statics airflow --power \"60 W\" --rise \"10 K\" (--density \"1.2 kg/m3\" | --altitude \"1500 m\") [--cp \"1005 J/kg/K\"] [--flow \"0.005 m3/s\" | --fan FAN.csv --system \"50 Pa at 40 m3/h\"] [--json]\n  \
statics gap TABLE.csv --tolerance \"5 percent\" [--rows N] [--json]\n  \
statics surface --area \"0.2 m2\" --power \"30 W\" --ambient \"25 C\" --limit \"60 C\" --emissivity 0.85 --surroundings \"25 C\" (--h \"10 W/m2/K\" | --plate-height \"0.4 m\" --air \"k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C\") [--json]\n  \
statics quotes SCOPE.csv QUOTE.csv [QUOTE.csv ...] --quantities 10,100,1000 [--currency EUR] [--rates RATES.csv] [--max-lead-days N] [--json]\n  \
statics shear FILE.shear [--json]\n  \
statics factors PARTS.csv --factors FACTORS.csv --class NAME [--json]\n  \
statics allowable TABLE.csv --material M --temper T --form F --thickness \"20 mm\" --grain L --property Ftu --path single|redundant [--applied \"300 MPa\" --factor 1.5] [--json]\n  \
statics wing FILE.wing [--json]\n  \
statics blade FILE.blade [--json]\n  \
statics lcf FILE.lcf [--json]\n  \
statics thermstress FILE.thermstress [--json]\n  \
statics joint FILE.joint [--json]\n  \
statics testreport RESULTS.csv --limits LIMITS.csv --prototype NAME --date D --by NAME [--json]\n  \
statics testplan PLAN.csv [--results RESULTS.csv] [--json]\n  \
statics fmea TABLE.csv --rpn N --severity N [--json]\n  \
statics weighed PARTS.csv --weighed WEIGHED.csv [--tolerance \"5 percent\"] [--to NEW.csv] [--json]\n  \
statics cylinder FILE.cylinder [--json]\n  \
statics creep FILE.creep [--json]\n  \
statics sandwich FILE.sandwich [--json]\n  \
statics divergence FILE.divergence [--json]\n  \
statics campbell FILE.campbell [--svg DRAWING.svg] [--json]\n  \
statics edge-rules FILE.edges [--json]\n  \
statics spectrum FILE.spectrum [--json]\n  \
statics safelife FILE.safelife [--json]\n  \
statics modes-compare PREDICTED.csv --test TESTED.csv --frequency \"5 percent\" --mac 0.9 [--json]\n  \
statics flat FILE.flat [--dxf OUT.dxf] [--json]\n  \
statics linkage FILE.linkage [--json]\n  \
statics route FILE.route [--json]\n  \
statics dimensions FILE.dims [--json]\n  \
statics fit-for SIZE FUNCTION [--least MM] [--most MM] [--json]\n  \
statics tolcost FILE.tolcost [--json]\n  \
statics adhesive FILE.adhesive [--json]\n  \
statics mesh quality FILE.inp [--max-aspect N] [--min-jacobian N] | mesh converge FILE.converge [--json]\n  \
statics versions save|list|changes|back|verify FOLDER ...\n  \
statics find FOLDER PARTNUMBER [--json]\n  \
statics release new|check-off|approve|reject|status|new-key FILE.release ...\n  \
statics bom-convert SOURCE.csv --like HEADER.csv --to OUT.csv [--map T=S] [--fixed T=TEXT] [--drop S]\n  \
statics clash ASSEMBLY.step [--json]\n  \
statics within MODEL.step|stl --envelope \"X; Y; Z\" [--corner \"X; Y; Z\"] [--stl-unit mm|in] [--json]\n  \
statics footprint BOM.csv --factors FACTORS.csv [--power P --hours N --grid G] [--limit KG] [--json]\n  \
statics flight-bolt FILE.flightbolt [--json]\n  \
statics prying FILE.prying [--json]\n  \
statics shaft-details FILE.shaftdetails [--json]\n  \
statics kt FILE.kt [--json]\n  \
statics bevel FILE.bevel [--json]\n  \
statics worm FILE.worm [--json]\n  \
statics panel FILE.panel [--json]\n  \
statics cabin FILE.cabin [--json]\n  \
statics hole-fatigue FILE.holefatigue [--json]\n  \
statics knockdown FILE.knockdown [--json]\n  \
statics inertia ITEMS.csv --products integral|tensor [--ixx-min I] [--ixx-max I] [--iyy-min I] [--iyy-max I] [--izz-min I] [--izz-max I] [--json]\n  \
statics residual FILE.residual [--json]\n  \
statics crash-loads FILE.crash [--json]\n  \
statics launch-loads FILE.launch [--json]\n  \
statics insulation FILE.insulation [--json]\n  \
statics flutter-screen FILE.flutter [--json]\n  \
statics rivets LOADS.csv --table TABLE.csv --basis A|B|S --ultimate F --yield F --fitting F [--json]\n  \
statics ties TIES.csv --register REGISTER.csv [--json]\n  \
statics rerun COMMAND OLD NEW [--json]\n  \
statics problem FILE.problem [--json]\n  \
statics wfd FILE.wfd [--json]\n  \
statics composite-basis COUPONS.csv --environments \"cold dry, hot wet\" --states \"open hole, impact\" [--basis A|B] [--min-coupons N] [--min-batches N] [--applied \"compression=100 MPa\" --factor F] [--json]\n  \
statics layup FILE.layup [--json]\n  \
statics general-tolerance DIMS.csv [--shop f|m|c|v] [--class f|m|c|v] [--json]\n  \
statics pattern FILE.pattern [--json]\n  \
statics capability MEASURED.csv --cpk N [--guide GUIDE.csv --process NAME] [--json]\n";

fn read(path: &str) -> Result<String, ReportError> {
    quarter_report::read_file(path, statics::LARGEST_FILE)
        .map_err(|e| format!("{path}: {e}"))
        .and_then(|b| statics::csv::text_of(path, b))
        .map_err(|message| ReportError { kind: "read_error".into(), message })
}

/// Every command, one in a line.
fn all_commands() -> String {
    format!("{USAGE}{}{}", statics::more_a::USAGE, statics::rowsb::USAGE)
}

/// The commands that print a help of their own, with an example.
const OWN_HELP: [&str; 7] = ["tolerance", "mill-certificate", "first-article", "fit", "threads", "life", "rainflow"];

/// A wrong or a missing argument: one line that says which, and the usage of that command. The whole help pushed that line out of the terminal.
fn wrong(args: &[String]) -> ProcessExit {
    eprint!("refused: {}", usage::wrong(&all_commands(), "statics", args));
    exit(ExitCode::Error)
}

/// Prints what a command answered. A usage alone does not say what is wrong, so that comes before it.
fn said(args: &[String], out: &str, err: &str, code: i32) -> ProcessExit {
    print!("{out}");
    match err.strip_prefix("refused: ").filter(|e| e.starts_with("usage: ")) {
        Some(u) => eprint!("refused: {}\n{u}", usage::reason(u, "statics", args)),
        None => eprint!("{err}"),
    }
    ProcessExit::from(code as u8)
}

fn exit(code: ExitCode) -> ProcessExit {
    ProcessExit::from(code.code() as u8)
}

fn refused(e: ReportError) -> ProcessExit {
    eprintln!("refused: {}", e.message);
    exit(ExitCode::Error)
}

fn main() -> ProcessExit {
    // A file name that is not UTF-8 is refused and not half read: `args` would panic on it.
    let args: Vec<String> = match std::env::args_os().skip(1).map(std::ffi::OsString::into_string).collect::<Result<_, _>>() {
        Ok(a) => a,
        Err(word) => {
            eprintln!("refused: \"{}\" is not UTF-8 text. Rename the file.", word.to_string_lossy());
            return exit(ExitCode::Error);
        }
    };
    // `statics help COMMAND` is `statics COMMAND --help`.
    let args = match &args[..] {
        [h, c] if h == "help" && !c.starts_with('-') => vec![c.clone(), "--help".into()],
        _ => args,
    };
    let Some(cmd) = args.first().filter(|a| !matches!(a.as_str(), "help" | "--help" | "-h")) else {
        print!("Statics by Quarter: checks, calculations and compares for mechanical parts.\n\n{}\nHelp for one command: statics COMMAND --help\nExit codes: 0 same or passed, 1 differs, 2 refused, 3 a limit failed, 5 not everything checked.\n", all_commands());
        return exit(ExitCode::Fine);
    };
    if cmd == "--version" {
        // The build: the room holds every program it hands on to the commit it was built from.
        println!("statics {} ({})", env!("CARGO_PKG_VERSION"), option_env!("QUARTER_COMMIT").unwrap_or("unknown"));
        return exit(ExitCode::Fine);
    }
    if usage::asks(&args[1..]) && !OWN_HELP.contains(&cmd.as_str()) {
        let text = if cmd == "sketch" { Some(format!("usage: {}", sketch::USAGE)) } else { usage::of(&all_commands(), "statics", cmd) };
        if let Some(text) = text {
            print!("{text}");
            return exit(ExitCode::Fine);
        }
    }
    if cmd == "check" {
        return check(&args);
    }
    if cmd == "again" {
        return again(&args);
    }
    if ["review", "formula", "section", "rainflow", "life", "margins", "random", "disc", "balance", "mass", "temps", "thermal", "heatsink"].contains(&cmd.as_str()) {
        let (out, err, code) = match cmd.as_str() { "review" => statics::review::cli(&args[1..]), "section" => statics::section::cli(&args[1..]), "rainflow" => statics::rainflow::cli(&args[1..]), "life" => statics::life::cli(&args[1..]), "margins" => statics::margins::cli(&args[1..]), "temps" => statics::temps::cli(&args[1..]), "thermal" => statics::thermal::cli(&args[1..]), "heatsink" => statics::heatsink::cli(&args[1..]), "random" => statics::random::cli(&args[1..]), "disc" => statics::disc::cli(&args[1..]), "balance" => statics::balance::cli(&args[1..]), "mass" => statics::mass::cli(&args[1..]), _ => statics::formula::cli(&args[1..]) };
        return said(&args, &out, &err, code);
    }
    if ["laminate", "crack", "plate", "lug", "rotor", "bending", "basis", "envelope", "tolerance", "weibull", "operating", "natural", "oring", "materials", "gear"].contains(&cmd.as_str()) {
        let a = &args[1..];
        let (out, err, code) = match cmd.as_str() {
            "laminate" => statics::laminate::cli(a),
            "crack" => statics::crack::cli(a),
            "plate" => statics::plate::cli(a),
            "lug" => statics::lug::cli(a),
            "rotor" => statics::rotor::cli(a),
            "bending" => statics::bending::cli(a),
            "envelope" => statics::envelope::cli(a),
            "tolerance" => statics::tolerance::cli(a),
            "weibull" => statics::weibull::cli(a),
            "operating" => statics::operating::cli(a),
            "natural" => statics::natural::cli(a),
            "oring" => statics::oring::cli(a),
            "materials" => statics::materials::cli(a),
            "gear" => statics::gear::cli(a),
            _ => statics::basis::cli(a),
        };
        return said(&args, &out, &err, code);
    }
    if ["cg", "growth", "comply", "requirements", "vn", "separate", "airflow", "gap", "surface", "quotes"].contains(&cmd.as_str()) {
        let a = &args[1..];
        let (out, err, code) = match cmd.as_str() {
            "growth" => statics::growth::cli(a),
            "comply" => statics::comply::cli(a),
            "requirements" => statics::requirements::cli(a),
            "vn" => statics::vn::cli(a),
            "separate" => statics::separate::cli(a),
            "airflow" => statics::airflow::cli(a),
            "gap" => statics::gap::cli(a),
            "surface" => statics::surface::cli(a),
            "quotes" => statics::quotes::cli(a),
            _ => statics::cg::cli(a),
        };
        return said(&args, &out, &err, code);
    }
    if let Some(job) = statics::rowsb::job(cmd) {
        let (out, err, code) = job(&args[1..]);
        return said(&args, &out, &err, code);
    }
    type Job = fn(&[String]) -> (String, String, i32);
    let jobs: [(&str, Job); 74] = [("body", statics::body::cli), ("bolt-fatigue", statics::boltfatigue::cli), ("drive", statics::drive::cli), ("belt", statics::belt::cli), ("loop", statics::loopstack::cli), ("gdt", statics::gdt::cli), ("journal", statics::journal::cli), ("ebom-mbom", statics::ebom::cli), ("change", statics::change::cli), ("bom-from", statics::bomfrom::cli), ("rfq", statics::rfq::cli), ("cost", statics::cost::cli), ("print", statics::print::cli), ("shear", statics::shear::cli), ("factors", statics::factors::cli), ("allowable", statics::allowable::cli), ("wing", statics::wing::cli), ("blade", statics::blade::cli), ("lcf", statics::lcf::cli), ("thermstress", statics::thermstress::cli), ("joint", statics::joint::cli), ("testreport", statics::testing::report_cli), ("testplan", statics::testing::plan_cli), ("fmea", statics::fmea::cli), ("weighed", statics::weighed::cli), ("cylinder", statics::cylinder::cli), ("creep", statics::creep::cli), ("sandwich", statics::sandwich::cli), ("divergence", statics::divergence::cli), ("campbell", statics::campbell::cli), ("edge-rules", statics::edgerules::cli), ("spectrum", statics::spectrum::cli), ("safelife", statics::safelife::cli), ("modes-compare", statics::modecompare::cli), ("clash", statics::clash::cli), ("within", statics::within::cli), ("footprint", statics::footprint::cli), ("capability", statics::capability::cli), ("flat", statics::flat::cli), ("linkage", statics::linkage::cli), ("route", statics::route::cli), ("dimensions", statics::dims::cli), ("fit-for", statics::fitfor::cli), ("tolcost", statics::allot::cli), ("adhesive", statics::adhesive::cli), ("mesh", statics::mesh::cli), ("versions", statics::keep::cli), ("find", statics::find::cli), ("release", statics::release::cli), ("flight-bolt", statics::flightbolt::cli), ("prying", statics::prying::cli), ("shaft-details", statics::shaftdetails::cli), ("kt", statics::kt::cli), ("bevel", statics::angled::bevel_cli), ("worm", statics::angled::worm_cli), ("panel", statics::panel::cli), ("cabin", statics::cabin::cli), ("hole-fatigue", statics::holefatigue::cli), ("knockdown", statics::knockdown::cli), ("inertia", statics::inertia::cli), ("residual", statics::residual::cli), ("crash-loads", statics::attach::crash_cli), ("launch-loads", statics::attach::launch_cli), ("insulation", statics::insulation::cli), ("flutter-screen", statics::flutterscreen::cli), ("rivets", statics::rivets::cli), ("ties", statics::ties::cli), ("problem", statics::problem::cli), ("wfd", statics::wfd::cli), ("composite-basis", statics::coupons::cli), ("layup", statics::layup::cli), ("general-tolerance", statics::gentol::cli), ("pattern", statics::pattern::cli), ("bom-convert", statics::convert::cli)];
    if ["rerun", "designs", "advise", "thermal-statement", "stress-report", "at-temperature"].contains(&cmd.as_str()) {
        let older: [(&str, Job); 24] = [("temps", statics::temps::cli), ("thermal", statics::thermal::cli), ("heatsink", statics::heatsink::cli), ("surface", statics::surface::cli), ("airflow", statics::airflow::cli), ("margins", statics::margins::cli), ("life", statics::life::cli), ("random", statics::random::cli), ("disc", statics::disc::cli), ("section", statics::section::cli), ("laminate", statics::laminate::cli), ("plate", statics::plate::cli), ("lug", statics::lug::cli), ("rotor", statics::rotor::cli), ("bending", statics::bending::cli), ("envelope", statics::envelope::cli), ("separate", statics::separate::cli), ("formula", statics::formula::cli), ("crack", statics::crack::cli), ("operating", statics::operating::cli), ("natural", statics::natural::cli), ("oring", statics::oring::cli), ("gear", statics::gear::cli), ("vn", statics::vn::cli)];
        let run = |name: &str, a: &[String]| jobs.iter().chain(older.iter()).chain(statics::more_a::COMMANDS.iter()).find(|j| j.0 == name).map(|j| (j.1)(a)).or_else(|| statics::rowsb::job(name).map(|j| j(a)));
        let a = &args[1..];
        let (out, err, code) = match cmd.as_str() {
            "designs" => statics::designs::cli(a, &run),
            "advise" => statics::advise::cli(a, &run),
            "at-temperature" => statics::warmprops::cli(a, &run),
            "thermal-statement" | "stress-report" => statics::papers::cli(cmd, a, &run),
            _ => statics::rerun::cli(a, &run),
        };
        return said(&args, &out, &err, code);
    }
    if let Some((_, job)) = jobs.iter().chain(statics::more_a::COMMANDS.iter()).find(|j| j.0 == cmd.as_str()) {
        let (out, err, code) = job(&args[1..]);
        return said(&args, &out, &err, code);
    }
    if cmd == "fit" || cmd == "bearing" {
        let (out, err, code) = if cmd == "fit" { statics::fit::cli(&args[1..]) } else { statics::bearings::cli(&args[1..]) };
        return said(&args, &out, &err, code);
    }
    let flag = |f: &str| args.iter().any(|a| a == f);
    let text = args.windows(2).any(|w| w[0] == "--format" && w[1] == "text") || flag("--text");
    let files: Vec<&String> = {
        let mut out = Vec::new();
        let mut skip = false;
        for a in &args[1..] {
            if skip {
                skip = false;
            } else if a == "--format" {
                skip = true;
            } else if !a.starts_with("--") {
                out.push(a);
            }
        }
        out
    };

    match (cmd.as_str(), files.as_slice()) {
        ("bom", [a, b]) => {
            let (ta, tb) = match (read(a), read(b)) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(e), _) | (_, Err(e)) => return refused(e),
            };
            let opts = bom::Options { sum_duplicates: flag("--sum-duplicates") };
            let r = bom::compare(a, &ta, b, &tb, opts);
            if text {
                print!("{}", r.to_text());
            } else {
                println!("{}", serde_json::to_string(&r).expect("a report always serialises"));
            }
            exit(r.exit_code())
        }
        ("step", [a, b]) => {
            let (ta, tb) = match (read(a), read(b)) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(e), _) | (_, Err(e)) => return refused(e),
            };
            let r = step::compare(a, &ta, b, &tb);
            if text {
                print!("{}", r.to_text());
            } else {
                println!("{}", serde_json::to_string(&r).expect("a report always serialises"));
            }
            exit(r.exit_code())
        }
        ("look", [f]) => {
            let name = std::path::Path::new(f).file_name().unwrap_or_default().to_string_lossy().into_owned();
            match quarter_report::read_file(f, statics::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|b| sheet::look(&name, &b)) {
                Ok(s) => {
                    s.facts.iter().for_each(|(k, v)| println!("{k}: {v}"));
                    s.notes.iter().for_each(|n| println!("{n}"));
                    println!("SHA-256: {}", s.sha256);
                    // A part that was read only in part is not told in full.
                    exit(if s.partial { ExitCode::Unchecked } else { ExitCode::Fine })
                }
                Err(e) => refused(ReportError { kind: "read_error".into(), message: format!("{name}: {e}") }),
            }
        }
        ("step-info", [f]) => {
            let t = match read(f) {
                Ok(t) => t,
                Err(e) => return refused(e),
            };
            match step::parse(&t) {
                Ok(s) => {
                    println!("{}", serde_json::to_string_pretty(&s).expect("serialises"));
                    exit(ExitCode::Fine)
                }
                Err(e) => refused(ReportError { kind: "read_error".into(), message: format!("line {}: {}", e.line, e.message) }),
            }
        }
        ("sketch", [f, step, commands @ ..]) => match sketch::go(std::path::Path::new(f), step, &commands.iter().map(|c| c.to_string()).collect::<Vec<_>>()) {
            Ok((v, holds)) => {
                if text { print!("{}", sketch::text(&v)) } else { println!("{v}") }
                ProcessExit::from(!holds as u8)
            }
            Err(message) => refused(ReportError { kind: "refused".into(), message }),
        },
        ("sketch", _) => {
            eprint!("refused: {}\nusage: {}", usage::reason(&all_commands(), "statics", &args), sketch::USAGE);
            exit(ExitCode::Error)
        }
        _ => wrong(&args),
    }
}

/// A check sheet, worked out and held against its limits.
/// Both sheets are worked out anew, and the new one decides the exit code.
fn again(all: &[String]) -> ProcessExit {
    let no = |m: String| refused(ReportError { kind: "refused".into(), message: m });
    let (flags, files): (Vec<_>, Vec<_>) = all[1..].iter().partition(|a| a.starts_with("--"));
    let [old, new] = files[..] else { return wrong(all) };
    if flags.iter().any(|f| *f != "--json") { return wrong(all) }
    let open = |f: &str| {
        let file = std::path::Path::new(f);
        let sheet = quarter_report::read_file(file, statics::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|b| Sheet::read(&b)).map_err(|e| format!("{f}: {e}"))?;
        let now = sheet::find(&sheet, file.parent().unwrap_or(std::path::Path::new("")));
        Ok::<_, String>((sheet, now))
    };
    let (a, b) = match (open(old), open(new)) { (Ok(a), Ok(b)) => (a, b), (Err(e), _) | (_, Err(e)) => return no(e) };
    let r = statics::again::compare(&a.0, &a.1, &b.0, &b.1);
    if flags.is_empty() {
        println!("{}", r.headline());
        r.changed.iter().for_each(|l| println!("[changed] {l}"));
        r.lines().iter().for_each(|l| println!("{l}"));
    } else {
        println!("{:#}", r.json());
    }
    ProcessExit::from(r.exit_code as u8)
}

fn check(all: &[String]) -> ProcessExit {
    let no = |m: String| refused(ReportError { kind: "refused".into(), message: m });
    let (mut file, mut to, mut json, mut keep, mut args) = (None, vec![], false, false, all[1..].iter());
    while let Some(a) = args.next() {
        match (a.as_str(), args.as_slice().first()) {
            ("--json", _) => json = true,
            ("--keep-sizes", _) => keep = true,
            ("--to", Some(f)) => {
                to.push(std::path::PathBuf::from(f));
                args.next();
            }
            (f, _) if !f.starts_with("--") && file.is_none() => file = Some(std::path::PathBuf::from(f)),
            _ => return wrong(all),
        }
    }
    let Some(file) = file else { return wrong(all) };
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (mut sheet, mut hash) = match quarter_report::read_file(&file, statics::LARGEST_FILE).map_err(|e| e.to_string()).and_then(|b| Ok((Sheet::read(&b)?, quarter_report::sha256(&b)))) {
        Ok(s) => s,
        Err(e) => return no(format!("{name}: {e}")),
    };
    let now = sheet::find(&sheet, file.parent().unwrap_or(std::path::Path::new("")));
    // The sizes of the part go into the sheet, so that a later change can be named. It is written as the window saves it.
    if keep {
        if let Err(e) = sheet.keep_sizes(&now) {
            return no(format!("{name}: {e}"));
        }
        let text = sheet.to_text();
        let is = quarter_report::sha256(text.as_bytes());
        if is != hash {
            if let Err(e) = sheet::keep(&file, &text, Some(&hash)) {
                return no(format!("{name}: {e}"));
            }
            hash = is;
        }
    }
    let r = sheet.report(&now, Some((&name, &hash)));
    for f in &to {
        let bytes = match f.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
            Some("html" | "htm") => Ok(quarter_report::page::page(&r).into_bytes()),
            Some("xlsx") => quarter_report::book::book(&r),
            _ => Err("its name ends with neither .html nor .xlsx".into()),
        };
        // A report that is there already may have been handed in.
        let wrote = bytes.and_then(|b| std::fs::OpenOptions::new().write(true).create_new(true).open(f).and_then(|mut o| std::io::Write::write_all(&mut o, &b)).map_err(|e| e.to_string()));
        if let Err(e) = wrote {
            return no(format!("{} was not written: {e}", f.display()));
        }
    }
    if json {
        let mut v = sheet.json(&r);
        if let Some(p) = sheet.part_json(&now) {
            v["part"] = p;
        }
        println!("{v:#}");
    } else {
        println!("{}", r.summary);
        if keep {
            println!("[part] The sizes of {} are in the sheet.", sheet.part.as_ref().map_or("", |p| p.file.as_str()));
        }
        now.exported_again().iter().for_each(|l| println!("[part] {l}"));
        r.sorted().iter().for_each(|v| {
            let value = if v.range().is_empty() { String::new() } else { format!("{} (limit {}) ", if v.found.is_empty() { "no value" } else { &v.found }, v.range()) };
            println!("{}", format!("[{}] {}, {}: {value}{}", v.answer.word().to_lowercase(), v.place.join(" "), v.what.to_lowercase(), v.answer.why()).trim_end());
        });
        // The load cases of each calculation beside each other, with the worst one named.
        for n in 0..sheet.checks.len() {
            let j = sheet.judge(n);
            j.notes.rows.iter().for_each(|t| t.lines().iter().for_each(|l| println!("[{}] {}, {l}", if t.of_bolts() { "bolt" } else if t.of_sizes() { "contribution" } else { "load case" }, sheet.label(n))));
        }
        for n in 0..sheet.checks.len() {
            sheet.units_taken(n).iter().for_each(|l| println!("[unit] {}, {l}", sheet.label(n)));
        }
        r.by_word.iter().for_each(|w| println!("[statement, not checked here] {w}"));
        r.not_read.iter().for_each(|n| println!("[not read] {n}"));
        // The record ends as the page does: the result, what was not checked, and a line to sign for each name.
        println!();
        r.sign_text().iter().for_each(|l| println!("{l}"));
    }
    ProcessExit::from(r.exit_code() as u8)
}
