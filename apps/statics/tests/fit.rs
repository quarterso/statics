//! Limits and fits, held against the pages they were read from. All pages were opened on 2026-12-21.
//!
//! The table in fit.rs was read from MISUMI (kr.misumi-ec.com, a0192.html and a0191.html). The rows here were copied from
//! the other pages, so a slip in either place fails the test. Every value has to be the same to a tenth of a micrometre.
use std::process::Command;

use statics::fit::{classes, cli, fit, limits, PREFERRED};

const ROYMECH: &str = "https://www.roymech.co.uk/Useful_Tables/ISO_Tolerances/";

/// One cell of a page, "-9/-25" in micrometres, as tenths of a micrometre.
fn cell(c: &str) -> (i32, i32) {
    let v: Vec<i32> = c.split('/').map(|t| (t.parse::<f64>().unwrap_or_else(|_| panic!("{c}")) * 10.).round() as i32).collect();
    (v[0], v[1])
}

/// Holds one printed row against the code, just above the size step where a cell begins and exactly at the one where it ends.
fn row(page: &str, line: &str, mut from: f64, to: &[f64]) -> usize {
    let mut words = line.split(' ');
    let class = words.next().unwrap();
    let cells: Vec<&str> = words.collect();
    assert_eq!(cells.len(), to.len(), "{class} from {page}");
    for (c, to) in cells.iter().zip(to) {
        for size in [from + 0.001, (from + to) / 2., *to].into_iter().filter(|s| *s >= 1.) {
            let l = limits(class, size).unwrap_or_else(|e| panic!("{class} at {size}: {e}"));
            assert_eq!((l.upper, l.lower), cell(c), "{class} at {size} mm, {page} prints {c}");
            assert!(!l.worked_out, "{class} at {size} is printed by {page}");
        }
        from = *to;
    }
    cells.len()
}

/// RoyMech prints one cell for 30 to 50 mm, for 50 to 80 mm and so on in these rows.
const STEPS: [f64; 11] = [6., 10., 18., 30., 50., 80., 120., 180., 250., 315., 400.];
/// The rows where RoyMech and Wikipedia split those steps.
const ROY_FINE: [f64; 20] = [6., 10., 18., 30., 40., 50., 65., 80., 100., 120., 140., 160., 180., 200., 225., 250., 280., 315., 355., 400.];
const WIKI: [f64; 12] = [3., 6., 10., 18., 24., 30., 40., 50., 65., 80., 100., 120.];

#[test]
fn shafts_as_roymech_prints_them_from_3_to_400_mm() {
    let page = format!("{ROYMECH}ISO_286_2s.html");
    let n: usize = [
        "f6 -10/-18 -13/-22 -16/-27 -20/-33 -25/-41 -30/-49 -36/-58 -43/-68 -50/-79 -56/-88 -62/-98",
        "f7 -10/-22 -13/-28 -16/-34 -20/-41 -25/-50 -30/-60 -36/-71 -43/-83 -50/-96 -56/-108 -62/-119",
        "g5 -4/-9 -5/-11 -6/-14 -7/-16 -9/-20 -10/-23 -12/-27 -14/-32 -15/-35 -17/-40 -18/-43",
        "g6 -4/-12 -5/-14 -6/-17 -7/-20 -9/-25 -10/-29 -12/-34 -14/-39 -15/-44 -17/-49 -18/-54",
        "h5 0/-5 0/-6 0/-8 0/-9 0/-11 0/-13 0/-15 0/-18 0/-20 0/-23 0/-25",
        "h6 0/-8 0/-9 0/-11 0/-13 0/-16 0/-19 0/-22 0/-25 0/-29 0/-32 0/-36",
        "h7 0/-12 0/-15 0/-18 0/-21 0/-25 0/-30 0/-35 0/-40 0/-46 0/-52 0/-57",
        "h8 0/-18 0/-22 0/-27 0/-33 0/-39 0/-46 0/-54 0/-63 0/-72 0/-81 0/-89",
        "h9 0/-30 0/-36 0/-43 0/-52 0/-62 0/-74 0/-87 0/-100 0/-115 0/-130 0/-140",
        "h11 0/-75 0/-90 0/-110 0/-130 0/-160 0/-190 0/-220 0/-250 0/-290 0/-320 0/-360",
        "js5 +2.5/-2.5 +3/-3 +4/-4 +4.5/-4.5 +5.5/-5.5 +6.5/-6.5 +7.5/-7.5 +9/-9 +10/-10 +11.5/-11.5 +12.5/-12.5",
        "js6 +4/-4 +4.5/-4.5 +5.5/-5.5 +6.5/-6.5 +8/-8 +9.5/-9.5 +11/-11 +12.5/-12.5 +14.5/-14.5 +16/-16 +18/-18",
        "k5 +6/+1 +7/+1 +9/+1 +11/+2 +13/+2 +15/+2 +18/+3 +21/+3 +24/+4 +27/+4 +29/+4",
        "k6 +9/+1 +10/+1 +12/+1 +15/+2 +18/+2 +21/+2 +25/+3 +28/+3 +33/+4 +36/+4 +40/+4",
        "m5 +9/+4 +12/+6 +15/+7 +17/+8 +20/+9 +24/+11 +28/+13 +33/+15 +37/+17 +43/+20 +46/+21",
        "m6 +12/+4 +15/+6 +18/+7 +21/+8 +25/+9 +30/+11 +35/+13 +40/+15 +46/+17 +52/+20 +57/+21",
        "n6 +16/+8 +19/+10 +23/+12 +28/+15 +33/+17 +39/+20 +45/+23 +52/+27 +60/+31 +66/+34 +73/+37",
        "p6 +20/+12 +24/+15 +29/+18 +35/+22 +42/+26 +51/+32 +59/+37 +68/+43 +79/+50 +88/+56 +98/+62",
    ]
    .iter()
    .map(|l| row(&page, l, 3., &STEPS))
    .sum();
    let fine = "r6 +23/+15 +28/+19 +34/+23 +41/+28 +50/+34 +50/+34 +60/+41 +62/+43 +73/+51 +76/+54 +88/+63 +90/+65 +93/+68 +106/+77 +109/+80 +113/+84 +126/+94 +130/+98 +144/+108 +150/+114";
    assert_eq!(n + row(&page, fine, 3., &ROY_FINE), 218, "cells");
}

#[test]
fn holes_as_roymech_prints_them_from_3_to_400_mm() {
    let page = format!("{ROYMECH}ISO_286_2H.html");
    let n: usize = [
        "F6 +18/+10 +22/+13 +27/+16 +33/+20 +41/+25 +49/+30 +58/+36 +68/+43 +79/+50 +88/+56 +98/+62",
        "F7 +22/+10 +28/+13 +34/+16 +41/+20 +50/+25 +60/+30 +71/+36 +83/+43 +96/+50 +108/+56 +119/+62",
        "F8 +28/+10 +35/+13 +43/+16 +53/+20 +64/+25 +76/+30 +90/+36 +106/+43 +122/+50 +137/+56 +151/+62",
        "G6 +12/+4 +14/+5 +17/+6 +20/+7 +25/+9 +29/+10 +34/+12 +39/+14 +44/+15 +49/+17 +54/+18",
        "G7 +16/+4 +20/+5 +24/+6 +28/+7 +34/+9 +40/+10 +47/+12 +54/+14 +61/+15 +69/+17 +75/+18",
        "H6 +8/0 +9/0 +11/0 +13/0 +16/0 +19/0 +22/0 +25/0 +29/0 +32/0 +36/0",
        "H7 +12/0 +15/0 +18/0 +21/0 +25/0 +30/0 +35/0 +40/0 +46/0 +52/0 +57/0",
        "H8 +18/0 +22/0 +27/0 +33/0 +39/0 +46/0 +54/0 +63/0 +72/0 +81/0 +89/0",
        "H9 +30/0 +36/0 +43/0 +52/0 +62/0 +74/0 +87/0 +100/0 +115/0 +130/0 +140/0",
        "H10 +48/0 +58/0 +70/0 +84/0 +100/0 +120/0 +140/0 +160/0 +185/0 +210/0 +230/0",
        "H11 +75/0 +90/0 +110/0 +130/0 +160/0 +190/0 +220/0 +250/0 +290/0 +320/0 +360/0",
        "JS6 +4/-4 +4.5/-4.5 +5.5/-5.5 +6.5/-6.5 +8/-8 +9.5/-9.5 +11/-11 +12.5/-12.5 +14.5/-14.5 +16/-16 +18/-18",
        "K6 +2/-6 +2/-7 +2/-9 +2/-11 +3/-13 +4/-15 +4/-18 +4/-21 +5/-24 +5/-27 +7/-29",
        "K7 +3/-9 +5/-10 +6/-12 +6/-15 +7/-18 +9/-21 +10/-25 +12/-28 +13/-33 +16/-36 +17/-40",
        "M6 -1/-9 -3/-12 -4/-15 -4/-17 -4/-20 -5/-24 -6/-28 -8/-33 -8/-37 -9/-41 -10/-46",
        "M7 0/-12 0/-15 0/-18 0/-21 0/-25 0/-30 0/-35 0/-40 0/-46 0/-52 0/-57",
        "N6 -5/-13 -7/-16 -9/-20 -11/-24 -12/-28 -14/-33 -16/-38 -20/-45 -22/-51 -25/-57 -26/-62",
        "N7 -4/-16 -4/-19 -5/-23 -7/-28 -8/-33 -9/-39 -10/-45 -12/-52 -14/-60 -14/-66 -16/-73",
        "P6 -9/-17 -12/-21 -15/-26 -18/-31 -21/-37 -26/-45 -30/-52 -36/-61 -41/-70 -47/-79 -51/-87",
        "P7 -8/-20 -9/-24 -11/-29 -14/-35 -17/-42 -21/-51 -24/-59 -28/-68 -33/-79 -36/-88 -41/-98",
    ]
    .iter()
    .map(|l| row(&page, l, 3., &STEPS))
    .sum();
    let fine = "R7 -11/-23 -13/-28 -16/-34 -20/-41 -25/-50 -25/-50 -30/-60 -32/-62 -38/-73 -41/-76 -48/-88 -50/-90 -53/-93 -60/-106 -63/-109 -67/-113 -74/-126 -78/-130 -87/-144 -93/-150";
    assert_eq!(n + row(&page, fine, 3., &ROY_FINE), 240, "cells");
}

#[test]
fn limits_up_to_120_mm_as_wikipedia_prints_them() {
    let page = "https://en.wikipedia.org/wiki/Engineering_fit";
    let n: usize = [
        "d9 -20/-45 -30/-60 -40/-76 -50/-93 -65/-117 -65/-117 -80/-142 -80/-142 -100/-174 -100/-174 -120/-207 -120/-207",
        "f7 -6/-16 -10/-22 -13/-28 -16/-34 -20/-41 -20/-41 -25/-50 -25/-50 -30/-60 -30/-60 -36/-71 -36/-71",
        "g6 -2/-8 -4/-12 -5/-14 -6/-17 -7/-20 -7/-20 -9/-25 -9/-25 -10/-29 -10/-29 -12/-34 -12/-34",
        "h11 0/-60 0/-75 0/-90 0/-110 0/-130 0/-130 0/-160 0/-160 0/-190 0/-190 0/-220 0/-220",
        "k6 +6/0 +9/+1 +10/+1 +12/+1 +15/+2 +15/+2 +18/+2 +18/+2 +21/+2 +21/+2 +25/+3 +25/+3",
        "n6 +10/+4 +16/+8 +19/+10 +23/+12 +28/+15 +28/+15 +33/+17 +33/+17 +39/+20 +39/+20 +45/+23 +45/+23",
        "p6 +12/+6 +20/+12 +24/+15 +29/+18 +35/+22 +35/+22 +42/+26 +42/+26 +51/+32 +51/+32 +59/+37 +59/+37",
        "s6 +20/+14 +27/+19 +32/+23 +39/+28 +48/+35 +48/+35 +59/+43 +59/+43 +72/+53 +78/+59 +93/+71 +101/+79",
        "u6 +24/+18 +31/+23 +37/+28 +44/+33 +54/+41 +61/+48 +76/+60 +86/+70 +106/+87 +121/+102 +146/+124 +166/+144",
        "C11 +120/+60 +145/+70 +170/+80 +205/+95 +240/+110 +240/+110 +280/+120 +290/+130 +330/+140 +340/+150 +390/+170 +400/+180",
        "D9 +45/+20 +60/+30 +76/+40 +93/+50 +117/+65 +117/+65 +142/+80 +142/+80 +174/+100 +174/+100 +207/+120 +207/+120",
        "H7 +10/0 +12/0 +15/0 +18/0 +21/0 +21/0 +25/0 +25/0 +30/0 +30/0 +35/0 +35/0",
        "H8 +14/0 +18/0 +22/0 +27/0 +33/0 +33/0 +39/0 +39/0 +46/0 +46/0 +54/0 +54/0",
        "H9 +25/0 +30/0 +36/0 +43/0 +52/0 +52/0 +62/0 +62/0 +74/0 +74/0 +87/0 +87/0",
        "H11 +60/0 +75/0 +90/0 +110/0 +130/0 +130/0 +160/0 +160/0 +190/0 +190/0 +220/0 +220/0",
        "S7 -14/-24 -15/-27 -17/-32 -21/-39 -27/-48 -27/-48 -34/-59 -34/-59 -42/-72 -48/-78 -58/-93 -66/-101",
        "U7 -18/-28 -19/-31 -22/-37 -26/-44 -33/-54 -40/-61 -51/-76 -61/-86 -76/-106 -91/-121 -111/-146 -131/-166",
    ]
    .iter()
    .map(|l| row(page, l, 0., &WIKI))
    .sum();
    assert_eq!(n, 204, "cells");
    // c11 without its cell for 6 to 10 mm: see `where_the_pages_do_not_agree_nothing_is_told`.
    row(page, "c11 -60/-120 -70/-145", 0., &WIKI[..2]);
    row(page, "c11 -95/-205 -110/-240 -110/-240 -120/-280 -130/-290 -140/-330 -150/-340 -170/-390 -180/-400", 10., &WIKI[3..]);
}

const MIKI: &str = "https://www.mikipulley.co.jp/en/resources/standards-fitting-tolerances";

/// The classes that RoyMech's limits leave out, or where it prints a slip (E7 over 315 mm as +185 with a grade of 57).
#[test]
fn classes_from_3_to_500_mm_as_miki_pulley_prints_them() {
    let steps: Vec<f64> = STEPS.into_iter().chain([500.]).collect();
    let n: usize = [
        "d8 -30/-48 -40/-62 -50/-77 -65/-98 -80/-119 -100/-146 -120/-174 -145/-208 -170/-242 -190/-271 -210/-299 -230/-327",
        "d9 -30/-60 -40/-76 -50/-93 -65/-117 -80/-142 -100/-174 -120/-207 -145/-245 -170/-285 -190/-320 -210/-350 -230/-385",
        "e7 -20/-32 -25/-40 -32/-50 -40/-61 -50/-75 -60/-90 -72/-107 -85/-125 -100/-146 -110/-162 -125/-182 -135/-198",
        "e8 -20/-38 -25/-47 -32/-59 -40/-73 -50/-89 -60/-106 -72/-126 -85/-148 -100/-172 -110/-191 -125/-214 -135/-232",
        "e9 -20/-50 -25/-61 -32/-75 -40/-92 -50/-112 -60/-134 -72/-159 -85/-185 -100/-215 -110/-240 -125/-265 -135/-290",
        "f8 -10/-28 -13/-35 -16/-43 -20/-53 -25/-64 -30/-76 -36/-90 -43/-106 -50/-122 -56/-137 -62/-151 -68/-165",
        "E7 +32/+20 +40/+25 +50/+32 +61/+40 +75/+50 +90/+60 +107/+72 +125/+85 +146/+100 +162/+110 +182/+125 +198/+135",
        "E8 +38/+20 +47/+25 +59/+32 +73/+40 +89/+50 +106/+60 +126/+72 +148/+85 +172/+100 +191/+110 +214/+125 +232/+135",
        "E9 +50/+20 +61/+25 +75/+32 +92/+40 +112/+50 +134/+60 +159/+72 +185/+85 +215/+100 +240/+110 +265/+125 +290/+135",
    ]
    .iter()
    .map(|l| row(MIKI, l, 3., &steps))
    .sum();
    assert_eq!(n, 108, "cells");
}

/// Up to 3 mm: the deviation in the first row of RoyMech's ISO_SHAFT_LIM_1.html and ISO_Hole_LIM_1.html, with the grade in
/// the first column of ISO_Tol_T.htm: 4, 6, 10, 14 and 25 for the grades 5 to 9.
#[test]
fn from_1_to_3_mm_by_the_deviation_and_the_grade_of_roymech() {
    for l in [
        "e7 -14/-24", "e8 -14/-28", "e9 -14/-39", "f6 -6/-12", "f8 -6/-20", "g5 -2/-6", "h5 0/-4", "h6 0/-6", "h7 0/-10", "h8 0/-14", "h9 0/-25", "js5 +2/-2", "js6 +3/-3", "js7 +5/-5", "k5 +4/0", "m5 +6/+2", "m6 +8/+2", "r6 +16/+10", "x6 +26/+20", //
        "E7 +24/+14", "E8 +28/+14", "E9 +39/+14", "F6 +12/+6", "F7 +16/+6", "F8 +20/+6", "G6 +8/+2", "G7 +12/+2", "H6 +6/0", "H10 +40/0", "JS6 +3/-3", "JS7 +5/-5", "K7 0/-10", "M7 -2/-12", "P6 -6/-12", "P7 -6/-16", "R7 -10/-20",
    ] {
        row(ROYMECH, l, 0., &[3.]);
    }
    // One page alone prints these.
    for class in ["K6", "M6", "N6"] {
        assert!(limits(class, 3.).unwrap_err().contains("fewer than two of the pages"), "{class}");
        assert!(limits(class, 3.001).is_ok(), "{class}");
    }
}

#[test]
fn over_400_to_500_mm_as_miki_pulley_prints_them() {
    let page = MIKI;
    for l in [
        "F6 +108/+68", "F7 +131/+68", "F8 +165/+68", "G6 +60/+20", "G7 +83/+20", "H6 +40/0", "H7 +63/0", "H8 +97/0", "H9 +155/0", "H10 +250/0", "JS6 +20/-20", "K6 +8/-32", "K7 +18/-45", "M6 -10/-50", "M7 0/-63", "N6 -27/-67", "N7 -17/-80", "P7 -45/-108", //
        "f6 -68/-108", "f7 -68/-131", "g5 -20/-47", "g6 -20/-60", "h5 0/-27", "h6 0/-40", "h7 0/-63", "h8 0/-97", "h9 0/-155", "js5 +13.5/-13.5", "js6 +20/-20", "k5 +32/+5", "k6 +45/+5", "m5 +50/+23", "m6 +63/+23", "n6 +80/+40", "p6 +108/+68",
    ] {
        row(page, l, 400., &[500.]);
    }
    row(page, "r6 +166/+126 +172/+132", 400., &[450., 500.]);
    row(page, "R7 -103/-166 -109/-172", 400., &[450., 500.]);
}

/// The classes far from zero, where the second page prints the deviation (RoyMech, ISO_SHAFT_LIM_1.html and
/// ISO_Hole_LIM_1.html) and the grade (RoyMech, ISO_Tol_T.htm, and Wikipedia, IT_Grade) and not the two limits.
#[test]
fn deviations_and_grades_as_roymech_prints_them() {
    let sizes = [3., 6., 10., 14., 18., 24., 30., 40., 50., 65., 80., 100., 120., 140., 160., 180., 200., 225., 250., 280., 315., 355., 400., 450., 500.];
    // The grades by the wider steps, 3, 6, 10, 18, 30, 50 mm and on.
    let grade = |g: &str, size: f64| {
        let row = match g {
            "6" => [6, 8, 9, 11, 13, 16, 19, 22, 25, 29, 32, 36, 40],
            "7" => [10, 12, 15, 18, 21, 25, 30, 35, 40, 46, 52, 57, 63],
            "8" => [14, 18, 22, 27, 33, 39, 46, 54, 63, 72, 81, 89, 97],
            "9" => [25, 30, 36, 43, 52, 62, 74, 87, 100, 115, 130, 140, 155],
            "10" => [40, 48, 58, 70, 84, 100, 120, 140, 160, 185, 210, 230, 250],
            _ => [60, 75, 90, 110, 130, 160, 190, 220, 250, 290, 320, 360, 400],
        };
        row[[3., 6., 10., 18., 30., 50., 80., 120., 180., 250., 315., 400., 500.].iter().position(|s| size <= *s).unwrap()]
    };
    let (c, d) = ([60, 70, 80, 95, 95, 110, 110, 120, 130, 140, 150, 170, 180, 200, 210, 230, 240, 260, 280, 300, 330, 360, 400, 440, 480], [20, 30, 40, 50, 50, 65, 65, 80, 80, 100, 100, 120, 120, 145, 145, 145, 170, 170, 170, 190, 190, 210, 210, 230, 230]);
    let mut n = 0;
    for (i, size) in sizes.iter().enumerate() {
        // Letters before H are clear of the shaft: the deviation is the limit nearer to zero.
        for (class, dev) in [("C9", c[i]), ("C10", c[i]), ("C11", c[i]), ("D8", d[i]), ("D9", d[i]), ("D10", d[i]), ("c9", -c[i]), ("c11", -c[i]), ("d8", -d[i]), ("d9", -d[i])] {
            if class == "c11" && *size == 10. {
                continue;
            }
            let (l, t) = (limits(class, *size).unwrap(), grade(&class[1..], *size));
            let want = if dev > 0 { (dev + t, dev) } else { (dev, dev - t) };
            assert_eq!((l.upper, l.lower), (want.0 * 10, want.1 * 10), "{class} at {size}");
            assert_eq!(l.worked_out, class.ends_with("11") && *size > 120., "{class} at {size}");
            n += 1;
        }
    }
    // The lower limit of a shaft, up to the last size that two pages have.
    for (class, dev) in [
        ("s6", &[14, 19, 23, 28, 28, 35, 35, 43, 43, 53, 59, 71, 79, 92, 100, 108, 122, 130, 140][..]),
        ("u6", &[18, 23, 28, 33, 33, 41, 48, 60, 70, 87, 102, 124, 144][..]),
        ("x6", &[20, 28, 34, 40, 45, 54, 64][..]),
        ("t6", &[0, 0, 0, 0, 0, 0, 41, 48, 54, 66, 75, 91, 104, 122, 134, 146][..]),
    ] {
        for (dev, size) in dev.iter().zip(sizes).filter(|d| *d.0 != 0) {
            let l = limits(class, size).unwrap();
            assert_eq!((l.upper, l.lower), ((dev + grade("6", size)) * 10, dev * 10), "{class} at {size}");
            n += 1;
        }
        let after = sizes[dev.len()];
        assert!(limits(class, after).unwrap_err().contains("fewer than two of the pages"), "{class} at {after}");
    }
    // The upper limit of a hole.
    for (class, dev) in [
        ("S7", &[14, 15, 17, 21, 21, 27, 27, 34, 34, 42, 48, 58, 66, 77, 85, 93, 105, 113, 123][..]),
        ("U7", &[18, 19, 22, 26, 26, 33, 40, 51, 61, 76, 91, 111, 131][..]),
        ("X7", &[20, 24, 28, 33, 38, 46, 56][..]),
        ("T7", &[0, 0, 0, 0, 0, 0, 33, 39, 45, 55, 64, 78, 91, 107, 119, 131][..]),
    ] {
        for (dev, size) in dev.iter().zip(sizes).filter(|d| *d.0 != 0) {
            let l = limits(class, size).unwrap();
            assert_eq!((l.upper, l.lower), (-dev * 10, -(dev + grade("7", size)) * 10), "{class} at {size}");
            n += 1;
        }
        assert!(limits(class, sizes[dev.len()]).is_err(), "{class}");
    }
    assert_eq!(n, 249 + 2 * (19 + 13 + 7 + 10), "cells");
}

/// Four places where the opened pages contradict each other.
#[test]
fn where_the_pages_do_not_agree_nothing_is_told() {
    // MISUMI ±12, RoyMech and Miki Pulley ±12.5. MISUMI -4/-14, RoyMech -5. Wikipedia -80/-205, RoyMech -80 and 90 wide.
    for (class, size) in [("js7", 50.), ("JS7", 20.), ("JS7", 400.), ("N7", 3.), ("c11", 10.), ("c11", 6.001)] {
        let e = limits(class, size).unwrap_err();
        assert!(e.contains("do not agree"), "{class} at {size}: {e}");
    }
    for (class, size, upper) in [("js7", 18., 90), ("N7", 3.001, -40), ("c11", 6., -700), ("c11", 10.001, -950)] {
        assert_eq!(limits(class, size).unwrap().upper, upper, "{class} at {size}");
    }
}

/// Each size step belongs to the smaller side: 50 mm is in "30 to 50", 50.001 mm is not.
#[test]
fn a_size_on_a_step_is_in_the_smaller_one() {
    let h7 = |v| limits("H7", v).unwrap().upper / 10;
    for (at, below, above) in [(3., 10, 12), (6., 12, 15), (10., 15, 18), (18., 18, 21), (30., 21, 25), (50., 25, 30), (80., 30, 35), (120., 35, 40), (180., 40, 46), (250., 46, 52), (315., 52, 57), (400., 57, 63)] {
        assert_eq!((h7(at - 0.001), h7(at), h7(at + 0.001)), (below, below, above), "{at}");
        // The same as a person types it, in mm and in metres: reading must not push the size over the step.
        for text in [format!("{at}"), format!("{} m", at / 1000.)] {
            let (code, out) = json(&[text.as_str(), "H7/h6"]);
            assert_eq!((code, out["hole"]["upper_um"].as_f64()), (0, Some(below as f64)), "{text}");
        }
    }
}

fn run(args: &[&str]) -> (String, String, i32) {
    cli(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
}

fn json(args: &[&str]) -> (i32, serde_json::Value) {
    let args: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
    let (out, err, code) = run(&args);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: {e}: {out}{err}"));
    assert_eq!(v["exit"], code);
    (code, v)
}

/// Fractory's worked numbers for 25 mm (https://fractory.com/limits-and-fits/), and Wevolver's for 20 mm
/// (https://www.wevolver.com/article/h7-tolerance-explained-iso-286-hole-tolerance-charts). In micrometres, an
/// interference below 0.
#[test]
fn clearances_of_two_published_examples() {
    for (size, name, least, most, kind) in [
        (25., "H11/c11", 110, 370, "clearance"),
        (25., "H9/d9", 65, 169, "clearance"),
        (25., "H8/f7", 20, 74, "clearance"),
        (25., "H7/g6", 7, 41, "clearance"),
        (25., "H7/h6", 0, 34, "clearance"),
        (25., "H7/k6", -15, 19, "transition"),
        (25., "H7/n6", -28, 6, "transition"),
        (25., "H7/p6", -35, -1, "interference"),
        (25., "H7/s6", -48, -14, "interference"),
        (25., "H7/u6", -61, -27, "interference"),
        (20., "H7/g6", 7, 41, "clearance"),
        (20., "H7/k6", -15, 19, "transition"),
        (20., "H7/n6", -28, 6, "transition"),
        (20., "H7/p6", -35, -1, "interference"),
        (20., "H7/s6", -48, -14, "interference"),
        (20., "H7/u6", -54, -20, "interference"),
    ] {
        let (h, s) = classes(name).unwrap();
        let f = fit(&h, &s, size).unwrap();
        assert_eq!((f.least(), f.most(), f.kind()), (least * 10, most * 10, kind), "{name} at {size}");
    }
}

/// H7 is +25/0 and g6 is -9/-25 at 50 mm on all pages, so the hole is 50.000 to 50.025 and the shaft 49.975 to 49.991.
#[test]
fn h7_g6_at_50_mm_as_text_and_as_json() {
    let (out, err, code) = run(&["50", "H7/g6"]);
    assert_eq!((code, err.as_str()), (0, ""));
    for say in ["50 H7/g6: clearance fit, least clearance 0.009 mm, greatest clearance 0.050 mm", "50.000 to 50.025 mm", "49.975 to 49.991 mm", "+0.025", "-0.025", "No limit: ", "Not part of this answer", "ISO 286 itself is sold and was not opened"] {
        assert!(out.contains(say), "{say} is not in:\n{out}");
    }
    assert!(!out.contains("PASS"), "nothing was judged:\n{out}");
    let (code, v) = json(&["50", "H7/g6"]);
    assert_eq!((code, &v["answer"], &v["type"]), (0, &"No limit".into(), &"clearance".into()));
    assert_eq!((v["hole"]["largest_mm"].as_f64(), v["hole"]["smallest_mm"].as_f64()), (Some(50.025), Some(50.)));
    assert_eq!((v["shaft"]["largest_mm"].as_f64(), v["shaft"]["smallest_mm"].as_f64()), (Some(49.991), Some(49.975)));
    assert_eq!((v["least_clearance_mm"].as_f64(), v["greatest_clearance_mm"].as_f64()), (Some(0.009), Some(0.05)));
}

#[test]
fn a_needed_clearance_passes_or_fails_by_how_much() {
    let answer = |args: &[&str]| {
        let (code, v) = json(args);
        (code, v["answer"].as_str().unwrap().to_string(), v["why"].as_str().unwrap().to_string())
    };
    // Exactly at both ends it holds: 0.009 to 0.050.
    assert_eq!(answer(&["50", "H7/g6", "--least", "0.009", "--most", "0.05"]).1, "PASS");
    let (code, a, why) = answer(&["50", "H7/g6", "--least", "0.01", "--most", "0.05"]);
    assert_eq!((code, a.as_str(), why.as_str()), (3, "FAIL", "too tight by 0.001 mm"));
    let (code, a, why) = answer(&["50", "H7/g6", "--least", "0.01", "--most", "0.045"]);
    assert_eq!((code, a.as_str(), why.as_str()), (3, "FAIL", "too tight by 0.001 mm and too loose by 0.005 mm"));
    // An interference is a clearance below 0. H7/p6 at 20 mm is 1 to 35 micrometres tight.
    assert_eq!(answer(&["20", "H7/p6", "--least", "-0.035", "--most", "-0.001"]).1, "PASS");
    assert_eq!(answer(&["20", "H7/p6", "--least", "-0.035", "--most", "-0.002"]).2, "too loose by 0.001 mm");
    // What is not held is never a pass, with a limit or without.
    for args in [&["200", "H7/u6", "--least", "-1", "--most", "1"][..], &["200", "H7/u6"], &["501", "H7/g6"], &["0.5", "H7/g6"], &["50", "H7/z6"], &["50", "H12/g6"], &["50", "JS7/h6"]] {
        assert_eq!((answer(args).0, answer(args).1.as_str()), (5, "Not checked"), "{args:?}");
        let (out, _, code) = run(args);
        assert!(code == 5 && out.contains("Not checked") && !out.contains("PASS"), "{out}");
    }
}

#[test]
fn a_limit_that_no_page_prints_says_that_it_was_worked_out() {
    let (out, _, code) = run(&["200", "H11/c11"]);
    assert_eq!(code, 0);
    assert!(out.contains("The limits of c11 were worked out here as its deviation and its grade."), "{out}");
    assert!(!out.contains("The limits of H11 were"), "{out}");
    let (_, v) = json(&["200", "H11/c11"]);
    assert_eq!((&v["shaft"]["worked_out"], &v["hole"]["worked_out"], v["notes"].as_array().unwrap().len()), (&true.into(), &false.into(), 1));
    let (out, _, _) = run(&["50", "H11/c11"]);
    assert!(!out.contains("worked out here as"), "{out}");
}

/// At 50 mm by the cells of the pages above: H7/g6 0.009 to 0.050, H7/h6 0 to 0.041, H8/f7 0.025 to 0.089, G7/h6 0.009 to 0.050.
#[test]
fn the_preferred_fits_inside_a_clearance() {
    let names = |v: &serde_json::Value, at: &str| v[at].as_array().unwrap().iter().map(|f| f["fit"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (code, v) = json(&["50", "--least", "0.005", "--most", "0.06"]);
    assert_eq!((code, names(&v, "inside")), (0, vec!["H7/g6".to_string(), "G7/h6".into()]));
    assert_eq!((names(&v, "outside").len(), names(&v, "not_checked").len()), (PREFERRED.len() - 2, 0));
    let (_, v) = json(&["50", "--least", "0", "--most", "0.05"]);
    assert_eq!(names(&v, "inside"), ["H7/g6", "H7/h6", "G7/h6"]);
    // None lies there, and all were looked at.
    assert_eq!(json(&["50", "--least", "0.01", "--most", "0.011"]).0, 3);
    // At 200 mm u6 and U7 are not held, so the list is not whole, whatever it found.
    let (code, v) = json(&["200", "--least", "0", "--most", "0.1"]);
    assert_eq!((code, names(&v, "not_checked")), (5, vec!["H7/u6".to_string(), "U7/h6".into()]));
    assert!(names(&v, "inside").contains(&"H7/g6".to_string()));
    let (out, _, code) = run(&["200", "--least", "0", "--most", "0.1"]);
    assert!(code == 5 && out.contains("and 2 were not checked") && out.contains("Not checked  H7/u6"), "{out}");
}

#[test]
fn what_is_not_a_fit_is_refused_with_a_reason() {
    let long = "H".repeat(200_000);
    for args in [
        &[][..],
        &["50"],
        &["50", "H7/g6", "x"],
        &["", "H7/g6"],
        &["nan", "H7/g6"],
        &["inf", "H7/g6"],
        &["1e999", "H7/g6"],
        &["-50", "H7/g6"],
        &["0", "H7/g6"],
        &["50 kg", "H7/g6"],
        &["50", ""],
        &["50", "/"],
        &["50", "H7"],
        &["50", "H7-g6"],
        &["50", "H7/"],
        &["50", "H/g"],
        &["50", "7/6"],
        &["50", "H007/g6"],
        &["50", "H-7/g6"],
        &["50", "\u{0397}7/g6"],
        &["50", "g6/H7"],
        &["50", "H7/G6"],
        &["50", "h7/g6"],
        &["50", long.as_str()],
        &[long.as_str(), "H7/g6"],
        &["50", "H7/g6", "--least"],
        &["50", "H7/g6", "--least", "--json"],
        &["50", "H7/g6", "--least", "nan"],
        &["50", "H7/g6", "--least", "0", "--least", "1"],
        &["50", "H7/g6", "--least", "1", "--most", "0"],
        &["50", "H7/g6", "--loose"],
    ] {
        let (out, err, code) = run(args);
        let short: Vec<String> = args.iter().map(|a| a.chars().take(20).collect()).collect();
        assert_eq!((out.as_str(), code), ("", 2), "{short:?}");
        assert!(err.starts_with("refused: ") && err.len() < 2_000, "{short:?}: {} letters", err.len());
    }
    // JIS writes Js where ISO writes JS, and spaces do no harm.
    assert_eq!(classes(" Js6 / h5 ").unwrap(), ("JS6".to_string(), "h5".to_string()));
}

#[test]
fn the_program_answers_as_the_library_does() {
    let go = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("fit").args(args).output().expect("runs");
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    };
    for args in [&["50", "H7/g6"][..], &["50", "H7/g6", "--least", "0.01"], &["200", "H7/u6", "--json"], &["50", "H7"]] {
        let (out, err, code) = run(args);
        assert_eq!(go(args), (Some(code), out, err), "{args:?}");
    }
}
