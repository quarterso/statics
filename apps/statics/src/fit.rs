//! Limits and fits: the limits of a hole and a shaft class such as H7/g6 at a nominal size, the clearance or interference
//! between them, and the preferred fits that lie inside a clearance a person asks for.
//!
//! ISO 286-1 and ISO 286-2 are sold and were not opened. The numbers are the ones that free pages print, all of them
//! opened on 2026-12-21, and a number is held here only when two of these agree on it:
//!
//! - MISUMI, shafts: <https://kr.misumi-ec.com/tech-info/categories/technical_data/td01/a0192.html> (JIS B 0401)
//! - MISUMI, holes: <https://kr.misumi-ec.com/tech-info/categories/technical_data/td01/a0191.html> (JIS B 0401)
//! - Miki Pulley: <https://www.mikipulley.co.jp/en/resources/standards-fitting-tolerances> (JIS B 0401), over 3 mm
//! - RoyMech, <https://www.roymech.co.uk/Useful_Tables/ISO_Tolerances/>: the limits of shafts (ISO_286_2s.html and
//!   ISO_286_2s_2.html) and holes (ISO_286_2H.html and ISO_286_2H_2.html), over 3 mm; the deviations of shafts
//!   (ISO_SHAFT_LIM_1.html) and holes (ISO_Hole_LIM_1.html); the grades (ISO_Tol_T.htm and ISO_Tol_T_2.html)
//! - Wikipedia, limits up to 120 mm: <https://en.wikipedia.org/wiki/Engineering_fit>
//! - Wikipedia, grades: <https://en.wikipedia.org/wiki/IT_Grade>
//!
//! simplybearings.co.uk prints RoyMech's table again, so it was not counted as a page of its own.
//! Where a page contradicts itself (RoyMech prints E7 over 315 mm as +185/+125 beside a grade of 57), its other table
//! counts, if two pages then agree. Where two pages contradict each other, nothing is held: see the cells marked `x`.

use std::fmt::Write;

use quarter_report::limits::{hold, Answer};
use serde_json::{json, Value};

/// The size steps of the tables: each cell is for sizes over the step before it, up to and with this one. In mm.
const WIDE: [f64; 13] = [3., 6., 10., 18., 30., 50., 80., 120., 180., 250., 315., 400., 500.];
/// The letters far from zero change within those steps.
const FINE: [f64; 25] = [3., 6., 10., 14., 18., 24., 30., 40., 50., 65., 80., 100., 120., 140., 160., 180., 200., 225., 250., 280., 315., 355., 400., 450., 500.];

/// Smallest and largest size that is answered. The pages print one column for all sizes up to 3 mm, and the standard has
/// rules of its own below 1 mm.
const SIZES: (f64, f64) = (1., 500.);

/// One class in each row: upper and lower limit in micrometres, one cell for each step of WIDE or FINE.
/// `.` fewer than two of the pages print it. `x` the pages do not agree. `w` see WORKED_OUT.
const ROWS: &[&str] = &[
    // Shafts, printed by MISUMI (shafts). Second page over 3 mm: Miki Pulley. Up to 3 mm: RoyMech, deviation and grade.
    "d8 -20/-34 -30/-48 -40/-62 -50/-77 -65/-98 -80/-119 -100/-146 -120/-174 -145/-208 -170/-242 -190/-271 -210/-299 -230/-327",
    "d9 -20/-45 -30/-60 -40/-76 -50/-93 -65/-117 -80/-142 -100/-174 -120/-207 -145/-245 -170/-285 -190/-320 -210/-350 -230/-385",
    "e7 -14/-24 -20/-32 -25/-40 -32/-50 -40/-61 -50/-75 -60/-90 -72/-107 -85/-125 -100/-146 -110/-162 -125/-182 -135/-198",
    "e8 -14/-28 -20/-38 -25/-47 -32/-59 -40/-73 -50/-89 -60/-106 -72/-126 -85/-148 -100/-172 -110/-191 -125/-214 -135/-232",
    "e9 -14/-39 -20/-50 -25/-61 -32/-75 -40/-92 -50/-112 -60/-134 -72/-159 -85/-185 -100/-215 -110/-240 -125/-265 -135/-290",
    "f6 -6/-12 -10/-18 -13/-22 -16/-27 -20/-33 -25/-41 -30/-49 -36/-58 -43/-68 -50/-79 -56/-88 -62/-98 -68/-108",
    "f7 -6/-16 -10/-22 -13/-28 -16/-34 -20/-41 -25/-50 -30/-60 -36/-71 -43/-83 -50/-96 -56/-108 -62/-119 -68/-131",
    "f8 -6/-20 -10/-28 -13/-35 -16/-43 -20/-53 -25/-64 -30/-76 -36/-90 -43/-106 -50/-122 -56/-137 -62/-151 -68/-165",
    "g5 -2/-6 -4/-9 -5/-11 -6/-14 -7/-16 -9/-20 -10/-23 -12/-27 -14/-32 -15/-35 -17/-40 -18/-43 -20/-47",
    "g6 -2/-8 -4/-12 -5/-14 -6/-17 -7/-20 -9/-25 -10/-29 -12/-34 -14/-39 -15/-44 -17/-49 -18/-54 -20/-60",
    "h5 0/-4 0/-5 0/-6 0/-8 0/-9 0/-11 0/-13 0/-15 0/-18 0/-20 0/-23 0/-25 0/-27",
    "h6 0/-6 0/-8 0/-9 0/-11 0/-13 0/-16 0/-19 0/-22 0/-25 0/-29 0/-32 0/-36 0/-40",
    "h7 0/-10 0/-12 0/-15 0/-18 0/-21 0/-25 0/-30 0/-35 0/-40 0/-46 0/-52 0/-57 0/-63",
    "h8 0/-14 0/-18 0/-22 0/-27 0/-33 0/-39 0/-46 0/-54 0/-63 0/-72 0/-81 0/-89 0/-97",
    "h9 0/-25 0/-30 0/-36 0/-43 0/-52 0/-62 0/-74 0/-87 0/-100 0/-115 0/-130 0/-140 0/-155",
    "js5 ±2 ±2.5 ±3 ±4 ±4.5 ±5.5 ±6.5 ±7.5 ±9 ±10 ±11.5 ±12.5 ±13.5",
    "js6 ±3 ±4 ±4.5 ±5.5 ±6.5 ±8 ±9.5 ±11 ±12.5 ±14.5 ±16 ±18 ±20",
    // MISUMI rounds a half micrometre down (±12 for 30 to 50 mm). RoyMech and Miki Pulley do not (±12.5).
    "js7 ±5 ±6 x ±9 x x ±15 x ±20 ±23 ±26 x x",
    "k5 +4/0 +6/+1 +7/+1 +9/+1 +11/+2 +13/+2 +15/+2 +18/+3 +21/+3 +24/+4 +27/+4 +29/+4 +32/+5",
    "k6 +6/0 +9/+1 +10/+1 +12/+1 +15/+2 +18/+2 +21/+2 +25/+3 +28/+3 +33/+4 +36/+4 +40/+4 +45/+5",
    "m5 +6/+2 +9/+4 +12/+6 +15/+7 +17/+8 +20/+9 +24/+11 +28/+13 +33/+15 +37/+17 +43/+20 +46/+21 +50/+23",
    "m6 +8/+2 +12/+4 +15/+6 +18/+7 +21/+8 +25/+9 +30/+11 +35/+13 +40/+15 +46/+17 +52/+20 +57/+21 +63/+23",
    "n6 +10/+4 +16/+8 +19/+10 +23/+12 +28/+15 +33/+17 +39/+20 +45/+23 +52/+27 +60/+31 +66/+34 +73/+37 +80/+40",
    "p6 +12/+6 +20/+12 +24/+15 +29/+18 +35/+22 +42/+26 +51/+32 +59/+37 +68/+43 +79/+50 +88/+56 +98/+62 +108/+68",
    "r6 +16/+10 +23/+15 +28/+19 +34/+23 +34/+23 +41/+28 +41/+28 +50/+34 +50/+34 +60/+41 +62/+43 +73/+51 +76/+54 +88/+63 +90/+65 +93/+68 +106/+77 +109/+80 +113/+84 +126/+94 +130/+98 +144/+108 +150/+114 +166/+126 +172/+132",
    // Shafts, printed by MISUMI (shafts). Second page: RoyMech, deviation and grade, and for s6 and u6 up to 120 mm also
    // Wikipedia (limits). Beyond the last cell only RoyMech has a number.
    "c9 -60/-85 -70/-100 -80/-116 -95/-138 -95/-138 -110/-162 -110/-162 -120/-182 -130/-192 -140/-214 -150/-224 -170/-257 -180/-267 -200/-300 -210/-310 -230/-330 -240/-355 -260/-375 -280/-395 -300/-430 -330/-460 -360/-500 -400/-540 -440/-595 -480/-635",
    "s6 +20/+14 +27/+19 +32/+23 +39/+28 +39/+28 +48/+35 +48/+35 +59/+43 +59/+43 +72/+53 +78/+59 +93/+71 +101/+79 +117/+92 +125/+100 +133/+108 +151/+122 +159/+130 +169/+140 . . . . . .",
    "t6 . . . . . . +54/+41 +64/+48 +70/+54 +85/+66 +94/+75 +113/+91 +126/+104 +147/+122 +159/+134 +171/+146 . . . . . . . . .",
    "u6 +24/+18 +31/+23 +37/+28 +44/+33 +44/+33 +54/+41 +61/+48 +76/+60 +86/+70 +106/+87 +121/+102 +146/+124 +166/+144 . . . . . . . . . . . .",
    "x6 +26/+20 +36/+28 +43/+34 +51/+40 +56/+45 +67/+54 +77/+64 . . . . . . . . . . . . . . . . . .",
    // Printed by Wikipedia (limits) up to 120 mm and by RoyMech (limits) over 3 mm. Second page over 120 mm: Wikipedia
    // (grades), as one of the two limits is 0.
    "h11 0/-60 0/-75 0/-90 0/-110 0/-130 0/-160 0/-190 0/-220 0/-250 0/-290 0/-320 0/-360 0/-400",
    "H11 +60/0 +75/0 +90/0 +110/0 +130/0 +160/0 +190/0 +220/0 +250/0 +290/0 +320/0 +360/0 +400/0",
    // Printed by Wikipedia (limits) up to 120 mm. Second page: RoyMech, deviation and grade. Over 6 to 10 mm Wikipedia has
    // -205 for the lower limit of c11, the number of the next step, where RoyMech comes to -170.
    // Over 120 mm no page prints them: see WORKED_OUT. The deviation is on RoyMech and, in c9 and C9, on MISUMI, and the
    // grade is on RoyMech and Wikipedia (grades).
    "c11 -60/-120 -70/-145 x -95/-205 -95/-205 -110/-240 -110/-240 -120/-280 -130/-290 -140/-330 -150/-340 -170/-390 -180/-400 w-200/-450 w-210/-460 w-230/-480 w-240/-530 w-260/-550 w-280/-570 w-300/-620 w-330/-650 w-360/-720 w-400/-760 w-440/-840 w-480/-880",
    "C11 +120/+60 +145/+70 +170/+80 +205/+95 +205/+95 +240/+110 +240/+110 +280/+120 +290/+130 +330/+140 +340/+150 +390/+170 +400/+180 w+450/+200 w+460/+210 w+480/+230 w+530/+240 w+550/+260 w+570/+280 w+620/+300 w+650/+330 w+720/+360 w+760/+400 w+840/+440 w+880/+480",
    // Holes, printed by MISUMI (holes). Second page over 3 mm: Miki Pulley. Up to 3 mm: RoyMech, deviation and grade, or
    // none for K6, M6 and N6.
    "E7 +24/+14 +32/+20 +40/+25 +50/+32 +61/+40 +75/+50 +90/+60 +107/+72 +125/+85 +146/+100 +162/+110 +182/+125 +198/+135",
    "E8 +28/+14 +38/+20 +47/+25 +59/+32 +73/+40 +89/+50 +106/+60 +126/+72 +148/+85 +172/+100 +191/+110 +214/+125 +232/+135",
    "E9 +39/+14 +50/+20 +61/+25 +75/+32 +92/+40 +112/+50 +134/+60 +159/+72 +185/+85 +215/+100 +240/+110 +265/+125 +290/+135",
    "F6 +12/+6 +18/+10 +22/+13 +27/+16 +33/+20 +41/+25 +49/+30 +58/+36 +68/+43 +79/+50 +88/+56 +98/+62 +108/+68",
    "F7 +16/+6 +22/+10 +28/+13 +34/+16 +41/+20 +50/+25 +60/+30 +71/+36 +83/+43 +96/+50 +108/+56 +119/+62 +131/+68",
    "F8 +20/+6 +28/+10 +35/+13 +43/+16 +53/+20 +64/+25 +76/+30 +90/+36 +106/+43 +122/+50 +137/+56 +151/+62 +165/+68",
    "G6 +8/+2 +12/+4 +14/+5 +17/+6 +20/+7 +25/+9 +29/+10 +34/+12 +39/+14 +44/+15 +49/+17 +54/+18 +60/+20",
    "G7 +12/+2 +16/+4 +20/+5 +24/+6 +28/+7 +34/+9 +40/+10 +47/+12 +54/+14 +61/+15 +69/+17 +75/+18 +83/+20",
    "H6 +6/0 +8/0 +9/0 +11/0 +13/0 +16/0 +19/0 +22/0 +25/0 +29/0 +32/0 +36/0 +40/0",
    "H7 +10/0 +12/0 +15/0 +18/0 +21/0 +25/0 +30/0 +35/0 +40/0 +46/0 +52/0 +57/0 +63/0",
    "H8 +14/0 +18/0 +22/0 +27/0 +33/0 +39/0 +46/0 +54/0 +63/0 +72/0 +81/0 +89/0 +97/0",
    "H9 +25/0 +30/0 +36/0 +43/0 +52/0 +62/0 +74/0 +87/0 +100/0 +115/0 +130/0 +140/0 +155/0",
    "H10 +40/0 +48/0 +58/0 +70/0 +84/0 +100/0 +120/0 +140/0 +160/0 +185/0 +210/0 +230/0 +250/0",
    "JS6 ±3 ±4 ±4.5 ±5.5 ±6.5 ±8 ±9.5 ±11 ±12.5 ±14.5 ±16 ±18 ±20",
    // As js7.
    "JS7 ±5 ±6 x ±9 x x ±15 x ±20 ±23 ±26 x x",
    "K6 . +2/-6 +2/-7 +2/-9 +2/-11 +3/-13 +4/-15 +4/-18 +4/-21 +5/-24 +5/-27 +7/-29 +8/-32",
    "K7 0/-10 +3/-9 +5/-10 +6/-12 +6/-15 +7/-18 +9/-21 +10/-25 +12/-28 +13/-33 +16/-36 +17/-40 +18/-45",
    "M6 . -1/-9 -3/-12 -4/-15 -4/-17 -4/-20 -5/-24 -6/-28 -8/-33 -8/-37 -9/-41 -10/-46 -10/-50",
    "M7 -2/-12 0/-12 0/-15 0/-18 0/-21 0/-25 0/-30 0/-35 0/-40 0/-46 0/-52 0/-57 0/-63",
    "N6 . -5/-13 -7/-16 -9/-20 -11/-24 -12/-28 -14/-33 -16/-38 -20/-45 -22/-51 -25/-57 -26/-62 -27/-67",
    // Up to 3 mm MISUMI and Wikipedia have -4 and -14, RoyMech -5 and so -15.
    "N7 x -4/-16 -4/-19 -5/-23 -7/-28 -8/-33 -9/-39 -10/-45 -12/-52 -14/-60 -14/-66 -16/-73 -17/-80",
    "P7 -6/-16 -8/-20 -9/-24 -11/-29 -14/-35 -17/-42 -21/-51 -24/-59 -28/-68 -33/-79 -36/-88 -41/-98 -45/-108",
    "R7 -10/-20 -11/-23 -13/-28 -16/-34 -16/-34 -20/-41 -20/-41 -25/-50 -25/-50 -30/-60 -32/-62 -38/-73 -41/-76 -48/-88 -50/-90 -53/-93 -60/-106 -63/-109 -67/-113 -74/-126 -78/-130 -87/-144 -93/-150 -103/-166 -109/-172",
    // Holes, printed by MISUMI (holes). Second page: RoyMech, deviation and grade, and for D9, S7 and U7 up to 120 mm also
    // Wikipedia (limits). Beyond the last cell only RoyMech has a number.
    "C9 +85/+60 +100/+70 +116/+80 +138/+95 +138/+95 +162/+110 +162/+110 +182/+120 +192/+130 +214/+140 +224/+150 +257/+170 +267/+180 +300/+200 +310/+210 +330/+230 +355/+240 +375/+260 +395/+280 +430/+300 +460/+330 +500/+360 +540/+400 +595/+440 +635/+480",
    "C10 +100/+60 +118/+70 +138/+80 +165/+95 +165/+95 +194/+110 +194/+110 +220/+120 +230/+130 +260/+140 +270/+150 +310/+170 +320/+180 +360/+200 +370/+210 +390/+230 +425/+240 +445/+260 +465/+280 +510/+300 +540/+330 +590/+360 +630/+400 +690/+440 +730/+480",
    "D8 +34/+20 +48/+30 +62/+40 +77/+50 +98/+65 +119/+80 +146/+100 +174/+120 +208/+145 +242/+170 +271/+190 +299/+210 +327/+230",
    "D9 +45/+20 +60/+30 +76/+40 +93/+50 +117/+65 +142/+80 +174/+100 +207/+120 +245/+145 +285/+170 +320/+190 +350/+210 +385/+230",
    "D10 +60/+20 +78/+30 +98/+40 +120/+50 +149/+65 +180/+80 +220/+100 +260/+120 +305/+145 +355/+170 +400/+190 +440/+210 +480/+230",
    "P6 -6/-12 -9/-17 -12/-21 -15/-26 -18/-31 -21/-37 -26/-45 -30/-52 -36/-61 -41/-70 -47/-79 -51/-87 -55/-95",
    "S7 -14/-24 -15/-27 -17/-32 -21/-39 -21/-39 -27/-48 -27/-48 -34/-59 -34/-59 -42/-72 -48/-78 -58/-93 -66/-101 -77/-117 -85/-125 -93/-133 -105/-151 -113/-159 -123/-169 . . . . . .",
    "T7 . . . . . . -33/-54 -39/-64 -45/-70 -55/-85 -64/-94 -78/-113 -91/-126 -107/-147 -119/-159 -131/-171 . . . . . . . . .",
    "U7 -18/-28 -19/-31 -22/-37 -26/-44 -26/-44 -33/-54 -40/-61 -51/-76 -61/-86 -76/-106 -91/-121 -111/-146 -131/-166 . . . . . . . . . . . .",
    "X7 -20/-30 -24/-36 -28/-43 -33/-51 -38/-56 -46/-67 -56/-77 . . . . . . . . . . . . . . . . . .",
];

/// The preferred fits. Wikipedia (Engineering fit) and AmesWeb
/// (<https://amesweb.info/fits-tolerances/preferred-tolerances-table.aspx>) print the same nineteen.
pub const PREFERRED: [&str; 19] = [
    "H11/c11", "H9/d9", "H8/f7", "H7/g6", "H7/h6", "H7/k6", "H7/n6", "H7/p6", "H7/s6", "H7/u6", //
    "C11/h11", "D9/h9", "F8/h7", "G7/h6", "K7/h6", "N7/h6", "P7/h6", "S7/h6", "U7/h6",
];

const WORKED_OUT: &str = "worked out here as its deviation and its grade. Two pages agree on each of these, but no page that was opened prints the two limits together";

/// Where the numbers are from, for the reader of the answer.
const FROM: &str = "Limits are read from free tables (MISUMI, Miki Pulley, RoyMech, Wikipedia) where two of them agree. ISO 286 itself is sold and was not opened.";

/// What a fit on paper does not say. It stands under every answer.
const LEFT_OUT: [&str; 4] = [
    "Heat: both parts are taken at the same temperature, the one they are measured at.",
    "Form: a hole or shaft inside its limits can still be out of round, bent or out of line.",
    "Strength: the pressure and the stress of a press fit are not worked out here.",
    "Coating or plating that is put on after the part was measured.",
];

pub const USAGE: &str = "statics fit SIZE HOLE/SHAFT [--least CLEARANCE] [--most CLEARANCE] [--json]
statics fit SIZE [--least CLEARANCE] [--most CLEARANCE] [--json]

  statics fit 50 H7/g6                          the limits of both parts and the clearance between them
  statics fit 50 H7/g6 --least 0.005 --most 0.06  the same, held against the clearance you need
  statics fit 50 --least 0.005 --most 0.06      which of the preferred fits lie inside that clearance

Lengths are in mm unless they carry a unit. When one of them is in inches, each needs its unit. An interference is a clearance below 0: --least -0.04 --most -0.01.

Exit 0 when it was answered and no limit failed, 3 when a limit failed, 5 when something was not checked, 2 when the input is wrong.
";

/// The two limits of a class at one size, in tenths of a micrometre: some are given to half a micrometre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub upper: i32,
    pub lower: i32,
    /// No page prints it: it was put together from the deviation and the grade.
    pub worked_out: bool,
}

/// A hole and a shaft of one nominal size.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub hole: (String, Limits),
    pub shaft: (String, Limits),
}

impl Fit {
    /// Tightest: the smallest hole on the largest shaft. Below 0 it is an interference.
    pub fn least(&self) -> i32 {
        self.hole.1.lower - self.shaft.1.upper
    }

    /// Loosest: the largest hole on the smallest shaft.
    pub fn most(&self) -> i32 {
        self.hole.1.upper - self.shaft.1.lower
    }

    /// A fit that can come to exactly 0 at its tightest, such as H7/h6, is still a clearance fit.
    pub fn kind(&self) -> &'static str {
        if self.least() >= 0 {
            "clearance"
        } else if self.most() <= 0 {
            "interference"
        } else {
            "transition"
        }
    }

    fn name(&self) -> String {
        format!("{}/{}", self.hole.0, self.shaft.0)
    }

    /// "least clearance 0.009 mm, greatest clearance 0.050 mm"
    fn says(&self) -> String {
        let (a, b) = (self.least(), self.most());
        match self.kind() {
            "clearance" => format!("least clearance {} mm, greatest clearance {} mm", plain(a), plain(b)),
            "interference" => format!("least interference {} mm, greatest interference {} mm", plain(-b), plain(-a)),
            _ => format!("greatest interference {} mm, greatest clearance {} mm", plain(-a), plain(b)),
        }
    }
}

fn cell(text: &str) -> Option<Limits> {
    let worked_out = text.starts_with('w');
    let text = text.trim_start_matches('w');
    let tenths = |t: &str| t.parse::<f64>().ok().map(|v| (v * 10.).round() as i32);
    if let Some(t) = text.strip_prefix('±') {
        let t = tenths(t)?;
        return Some(Limits { upper: t, lower: -t, worked_out });
    }
    let (a, b) = text.split_once('/')?;
    Some(Limits { upper: tenths(a)?, lower: tenths(b)?, worked_out })
}

fn row(class: &str) -> Option<&'static str> {
    ROWS.iter().find_map(|r| r.strip_prefix(class)?.strip_prefix(' '))
}

/// The limits of a class such as "H7" at a size in mm. The error is why they are not held here.
pub fn limits(class: &str, size: f64) -> Result<Limits, String> {
    // `contains` is false for a size that is not a number.
    if !(SIZES.0..=SIZES.1).contains(&size) {
        return Err(format!("the tables held here are for sizes from {} to {} mm, and this is {} mm", SIZES.0, SIZES.1, number(size)));
    }
    let Some(row) = row(class) else {
        let hole = class.starts_with(|c: char| c.is_uppercase());
        let held: Vec<&str> = ROWS.iter().filter_map(|r| r.split(' ').next()).filter(|c| c.starts_with(|c: char| c.is_uppercase()) == hole).collect();
        return Err(format!("the class {class} is not held here. The {} that are: {}", if hole { "holes" } else { "shafts" }, held.join(", ")));
    };
    let cells: Vec<&str> = row.split(' ').collect();
    let steps: &[f64] = if cells.len() == WIDE.len() { &WIDE } else { &FINE };
    match steps.iter().position(|s| size <= *s).and_then(|i| cells.get(i)) {
        Some(&"x") => Err(format!("the pages that were opened do not agree on {class} at {} mm", number(size))),
        Some(c) => cell(c).ok_or_else(|| format!("fewer than two of the pages that were opened have limits for {class} at {} mm", number(size))),
        None => Err(format!("there is no {class} at {} mm in the tables", number(size))),
    }
}

/// The fit of two classes at a size in mm.
pub fn fit(hole: &str, shaft: &str, size: f64) -> Result<Fit, String> {
    match (limits(hole, size), limits(shaft, size)) {
        (Ok(h), Ok(s)) => Ok(Fit { hole: (hole.into(), h), shaft: (shaft.into(), s) }),
        (Err(a), Err(b)) if a != b => Err(format!("{a}. Also, {b}")),
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

/// "H7" as H and 7.
fn class(t: &str) -> Option<(&str, &str)> {
    let t = t.trim();
    let (letters, grade) = t.split_at(t.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(t.len()));
    let whole = (1..=2).contains(&letters.len()) && (1..=2).contains(&grade.len()) && grade.bytes().all(|b| b.is_ascii_digit()) && !grade.starts_with('0');
    whole.then_some((letters, grade))
}

/// "H7/g6" as its hole and its shaft. This refuses what is not written as a fit. A class nobody holds is for `limits`.
pub fn classes(text: &str) -> Result<(String, String), String> {
    let short: String = text.chars().take(40).collect();
    let (h, s) = text.trim().split_once('/').ok_or_else(|| format!("\"{short}\" is not a fit. Write the hole, a slash and the shaft, such as H7/g6"))?;
    let (Some(h), Some(s)) = (class(h), class(s)) else {
        return Err(format!("\"{short}\" is not a fit. Each part is one or two letters and a grade, such as H7/g6"));
    };
    let big = |t: &str| t.starts_with(|c: char| c.is_ascii_uppercase());
    match (big(h.0), big(s.0)) {
        // JIS writes Js where ISO writes JS.
        (true, false) if s.0.bytes().all(|b| b.is_ascii_lowercase()) => Ok((format!("{}{}", h.0.to_uppercase(), h.1), format!("{}{}", s.0, s.1))),
        _ => Err(format!("\"{short}\" is not a fit of a hole and a shaft. The hole stands first and has a capital letter, the shaft a small one, such as H7/g6")),
    }
}

/// The clearance a person needs, in mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Need {
    pub least: Option<f64>,
    pub most: Option<f64>,
}

impl Need {
    fn asked(&self) -> bool {
        self.least.is_some() || self.most.is_some()
    }

    fn says(&self) -> String {
        match (self.least, self.most) {
            (Some(a), Some(b)) => format!("{} to {} mm", number(a), number(b)),
            (Some(a), None) => format!("{} mm or more", number(a)),
            (None, Some(b)) => format!("{} mm or less", number(b)),
            (None, None) => String::new(),
        }
    }

    /// The tightest and the loosest case, each against its own limit, and by how much each one misses.
    pub fn judge(&self, f: &Fit) -> (Answer, String) {
        if !self.asked() {
            return (Answer::NotChecked("No limit was set.".into()), "no needed clearance was given, so nothing was held against a limit. Give --least or --most".into());
        }
        let (least, most) = (f.least() as f64 / 1e4, f.most() as f64 / 1e4);
        let mut misses = vec![];
        for (v, a, b, by) in [(least, self.least, None, self.least.map(|l| l - least)), (most, None, self.most, self.most.map(|m| most - m))] {
            match hold(v, 0., a, b, "") {
                Answer::Held => {}
                Answer::Crossed => misses.push(format!("{} by {} mm", if a.is_some() { "too tight" } else { "too loose" }, number(by.unwrap_or(0.)))),
                n => return (n, "a limit is not a number".into()),
            }
        }
        if misses.is_empty() { (Answer::Held, format!("inside {}", self.says())) } else { (Answer::Crossed, misses.join(" and ")) }
    }
}

/// A length in mm, to the nanometre. Reading "140" as metres and back must not land above 140, in the next size step.
fn clean(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn number(v: f64) -> String {
    let v = clean(v);
    format!("{}", if v == 0. { 0. } else { v })
}

/// A number of tenths of a micrometre in mm: 0.025, and 0.0125 only when it has to be.
fn plain(t: i32) -> String {
    if t % 10 == 0 { format!("{:.3}", t as f64 / 1e4) } else { format!("{:.4}", t as f64 / 1e4) }
}

fn signed(t: i32) -> String {
    if t == 0 { "0".into() } else { format!("{}{}", if t > 0 { "+" } else { "" }, plain(t)) }
}

/// The size of a part at a limit, in mm.
fn at(size: f64, t: i32) -> f64 {
    ((size * 1e6).round() + t as f64 * 100.) / 1e6
}

fn at_text(size: f64, t: i32) -> String {
    let v = format!("{:.6}", at(size, t));
    let short = v.trim_end_matches('0');
    // Three places are always there, as on a drawing.
    let keep = short.len().max(v.len() - 3);
    v[..keep].into()
}

fn worked(f: &Fit) -> Vec<String> {
    [&f.hole, &f.shaft].into_iter().filter(|p| p.1.worked_out).map(|p| format!("The limits of {} were {WORKED_OUT}.", p.0)).collect()
}

fn as_json(f: &Fit, size: f64) -> Value {
    let part = |p: &(String, Limits)| json!({"class": p.0, "upper_um": p.1.upper as f64 / 10., "lower_um": p.1.lower as f64 / 10., "largest_mm": at(size, p.1.upper), "smallest_mm": at(size, p.1.lower), "worked_out": p.1.worked_out});
    json!({"fit": f.name(), "type": f.kind(), "hole": part(&f.hole), "shaft": part(&f.shaft), "least_clearance_mm": f.least() as f64 / 1e4, "greatest_clearance_mm": f.most() as f64 / 1e4, "notes": worked(f)})
}

fn with(mut a: Value, b: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
        a.extend(b);
    }
    a
}

fn first_up(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// `statics fit ...`: what to print, what to print on the error line, and the exit code.
pub fn cli(args: &[String]) -> (String, String, i32) {
    match run(args) {
        Ok((out, code)) => (out, String::new(), code),
        Err(e) => (String::new(), format!("refused: {e}\n"), 2),
    }
}

fn run(args: &[String]) -> Result<(String, i32), String> {
    let (mut words, mut need, mut as_js) = (vec![], Need::default(), false);
    let mut typed: Vec<(&str, &str)> = vec![];
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--help" => return Ok((USAGE.into(), 0)),
            "--json" => as_js = true,
            "--least" | "--most" => {
                let to = if a == "--least" { &mut need.least } else { &mut need.most };
                if to.is_some() {
                    return Err(format!("{a} is there twice"));
                }
                let v = rest.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{a} needs a clearance in mm"))?;
                typed.push((a.as_str(), v.as_str()));
                *to = Some(clean(length(v).map_err(|e| format!("{a}: {e}"))?));
            }
            w if w.starts_with("--") => return Err(format!("fit has no {}\n\n{USAGE}", w.chars().take(40).collect::<String>())),
            _ => words.push(a),
        }
    }
    if need.least.zip(need.most).is_some_and(|(a, b)| a > b) {
        return Err("--least is above --most. An interference is a clearance below 0, so the larger interference is --least".into());
    }
    let (size, pair) = match words[..] {
        [s] => (s, None),
        [s, f] => (s, Some(classes(f)?)),
        _ => return Err(format!("give one size and one fit\n\n{USAGE}")),
    };
    // A size of 2 in with --least 0.001 that was meant in inches too: read as mm it would pass.
    typed.push(("the size", size.as_str()));
    crate::nounit::mixed(&typed)?;
    let size = clean(length(size).map_err(|e| format!("the size: {e}"))?);
    if size <= 0. {
        return Err("the size has to be above 0".into());
    }
    match pair {
        Some((h, s)) => Ok(one(size, &h, &s, need, as_js)),
        None if need.asked() => Ok(find(size, need, as_js)),
        None => Err(format!("give a fit such as H7/g6, or the clearance you need with --least and --most\n\n{USAGE}")),
    }
}

/// A length typed by a person, in mm.
fn length(text: &str) -> Result<f64, String> {
    let short: String = text.chars().take(40).collect();
    quarter_units::read(text, quarter_units::Kind::LENGTH, "mm").map(|m| m * 1e3).ok().filter(|v| v.is_finite()).ok_or_else(|| format!("\"{short}\" is not a length. Write it in mm, such as 50 or 0.02, or with its unit"))
}

fn footer(out: &mut String) {
    let _ = writeln!(out, "\n{FROM}\nNot part of this answer:");
    LEFT_OUT.iter().for_each(|l| {
        let _ = writeln!(out, "  {l}");
    });
}

fn one(size: f64, hole: &str, shaft: &str, need: Need, as_js: bool) -> (String, i32) {
    let (name, wanted) = (format!("{hole}/{shaft}"), json!({"least_mm": need.least, "most_mm": need.most}));
    let f = match fit(hole, shaft, size) {
        Ok(f) => f,
        Err(why) if as_js => return (format!("{:#}\n", json!({"size_mm": size, "fit": name, "needed": wanted, "answer": "Not checked", "why": why, "from": FROM, "not_covered": LEFT_OUT, "exit": 5})), 5),
        Err(why) => return (format!("{} {name}: Not checked: {why}.\n", number(size)), 5),
    };
    let (answer, why) = need.judge(&f);
    // Limits alone were asked for, and they were answered. Nothing was judged, so it does not read PASS.
    let (says, code) = match &answer {
        Answer::Held => (answer.word(), 0),
        Answer::Crossed => (answer.word(), 3),
        _ if !need.asked() => ("No limit", 0),
        _ => (answer.word(), 5),
    };
    if as_js {
        let j = with(as_json(&f, size), json!({"size_mm": size, "needed": wanted, "answer": says, "why": why, "from": FROM, "not_covered": LEFT_OUT, "exit": code}));
        return (format!("{j:#}\n"), code);
    }
    let mut out = format!("{} {name}: {} fit, {}\n", number(size), f.kind(), f.says());
    for (what, p) in [("Hole", &f.hole), ("Shaft", &f.shaft)] {
        let _ = writeln!(out, "  {what:<6}{:<5}{:>8} {:>8}   {} to {} mm", p.0, signed(p.1.upper), signed(p.1.lower), at_text(size, p.1.lower), at_text(size, p.1.upper));
    }
    worked(&f).iter().for_each(|w| {
        let _ = writeln!(out, "{w}");
    });
    let _ = writeln!(out, "{says}: {why}.");
    footer(&mut out);
    (out, code)
}

fn find(size: f64, need: Need, as_js: bool) -> (String, i32) {
    let (mut inside, mut outside, mut open) = (vec![], vec![], vec![]);
    for name in PREFERRED {
        let (h, s) = name.split_once('/').unwrap_or((name, ""));
        match fit(h, s, size).map(|f| (need.judge(&f), f)) {
            Ok(((Answer::Held, _), f)) => inside.push(f),
            Ok(((Answer::Crossed, why), f)) => outside.push((f, why)),
            Ok(((_, why), _)) | Err(why) => open.push((name, why)),
        }
    }
    // A fit that could not be looked at may lie inside as well, so the list is not whole.
    let code = if !open.is_empty() { 5 } else if inside.is_empty() { 3 } else { 0 };
    let n = PREFERRED.len();
    let says = match (inside.len(), open.len()) {
        (i, 0) => format!("{i} of the {n} preferred fits lie inside {} at {} mm", need.says(), number(size)),
        (i, o) => format!("{i} of the {n} preferred fits lie inside {} at {} mm, and {o} were not checked", need.says(), number(size)),
    };
    if as_js {
        let j = json!({
            "size_mm": size,
            "needed": {"least_mm": need.least, "most_mm": need.most},
            "result": says,
            "inside": inside.iter().map(|f| as_json(f, size)).collect::<Vec<_>>(),
            "outside": outside.iter().map(|(f, why)| with(as_json(f, size), json!({"why": why}))).collect::<Vec<_>>(),
            "not_checked": open.iter().map(|(f, why)| json!({"fit": f, "why": why})).collect::<Vec<_>>(),
            "from": FROM, "not_covered": LEFT_OUT, "exit": code,
        });
        return (format!("{j:#}\n"), code);
    }
    let mut out = format!("{says}.\n");
    for f in &inside {
        let _ = writeln!(out, "  inside       {:<9}{:<13}{}", f.name(), f.kind(), f.says());
        worked(f).iter().for_each(|w| {
            let _ = writeln!(out, "               {w}");
        });
    }
    for (f, why) in &outside {
        let _ = writeln!(out, "  outside      {:<9}{:<13}{}", f.name(), f.kind(), why);
    }
    for (name, why) in &open {
        let _ = writeln!(out, "  Not checked  {name:<9}{}", first_up(why));
    }
    footer(&mut out);
    (out, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell that does not read would be told as "fewer than two pages", so a slip in the table would hide.
    #[test]
    fn every_row_is_whole_and_every_cell_reads() {
        for r in ROWS {
            let mut words = r.split(' ');
            let class = words.next().unwrap();
            let cells: Vec<&str> = words.collect();
            assert!([WIDE.len(), FINE.len()].contains(&cells.len()), "{class} has {} cells", cells.len());
            for c in cells.iter().filter(|c| !["x", "."].contains(*c)) {
                let l = cell(c).unwrap_or_else(|| panic!("{class}: {c}"));
                assert!(l.upper > l.lower, "{class}: {c}");
            }
            assert_eq!(ROWS.iter().filter(|o| o.split(' ').next() == Some(class)).count(), 1, "{class} is there twice");
        }
    }

    /// No row of the table may come from a rule that is hidden here: only c11 and C11 are worked out, and they say so.
    #[test]
    fn only_c11_is_worked_out() {
        let w: Vec<&str> = ROWS.iter().filter(|r| r.contains(" w")).filter_map(|r| r.split(' ').next()).collect();
        assert_eq!(w, ["c11", "C11"]);
    }

    #[test]
    fn a_size_that_is_not_a_number_is_not_held() {
        for v in [f64::NAN, f64::INFINITY, -50., 0.] {
            assert!(limits("H7", v).unwrap_err().contains("from 1 to 500 mm"), "{v}");
        }
    }
}
