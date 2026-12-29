//! Where the method of each calculation is from, for the report. Each line says whether the source was opened, or only the formula
//! is the usual one of a book that was not. The addresses and pages stand in our own notes, not part of this tree

/// The sources of one kind of calculation. Never empty for a kind that a sheet can have: a test asks for each.
pub fn of(kind: &str) -> &'static [&'static str] {
    match kind {
        "beam" => &[
            "Opened: beam table of Missouri S&T (deflection and slope). ANSI/AISC 360-16, tables B4.1 and part F (local and lateral buckling). EN 1993-1-5, table 3.1, as printed by Aalborg University (shear lag).",
            "Opened: class notes MER419 of Union College, lecture 6 (Dunkerley, for the natural frequency with a mass).",
            "Worked out here and tested against a second way of calculating: the natural frequencies of the bare beam.",
        ],
        "bolt" => &[
            "Opened: ISO 898-1:2013, table 3 (proof strength). ISO 2306, table 1 (pitch). NASA 19960012183 (preload, nut factor, scatter, settling). SCI AD 342 (A2-70 and A4-80).",
            "Opened: Sandia SAND2008-0371, section 7 (what heat does to the preload), section 5.2 and appendix C (stiffness of the clamped parts by cones of 30°, layer by layer).",
            "Opened: trfastenings.com, surface pressure under screw heads (area and pressure under the head). The thread is that of the calculation Tapped hole.",
            "Not opened: ASME B1.1 (stress area and limits of inch threads) and SAE J429 with the ASTM standards (strengths of the inch grades). The values are those of the usual tables, and the areas were held against them.",
            "Fatigue of the bolt. Opened: slides MER419 of Union College (alternating and mean stress of a bolt, and 18.6 ksi for SAE grade 5). Not opened: VDI 2230 (endurance limit, 0.85·(150 / d + 45) MPa) and Shigley, chapter 8 (Goodman line with a preload that stays, and 23.2 ksi for SAE grade 8).",
            "Prying. Not opened: AISC Steel Construction Manual, part 9, after Struik and de Back (which lengths and which width of the plate count). The two bounds were worked out here from the balance of the plate.",
            "A joint that slips. Opened: slides MER419 of Union College, lecture 12 (shear of a bolt, 0.577 of its yield strength). Not opened: AISC 360, section J3.10 (bearing and tear-out at the hole). The formula was written from memory, and a person has to compare it with the book.",
            "Not opened: NASA-STD-5020.",
        ],
        "shaft" => &[
            "Opened: class notes of the Hashemite University after Shigley, chapter 6, and solutions of the 11th edition (fatigue). Beam table of Missouri S&T (slope). Shigley, 8th edition, chapter 7 (limits of the slope).",
            "Opened: class notes MER419 of Union College, lecture 6 (Dunkerley, for the critical speed with masses).",
            "Usual textbook formulas, book not opened: bending and torsion of a round shaft, critical speed of the bare shaft.",
        ],
        "cases" => &[
            "Opened: beam table of Missouri S&T, rows 4 to 8 and 20 to 29 (deflection and slope by one load on two supports and on a cantilever).",
            "Worked out here from those rows, by adding them up: loads together, and the beams with one or two supports more than balance needs. The end that is held is pushed back to where it was.",
            "Usual textbook formulas, book not opened: torsion of a round bar, von Mises. EN 1993-1-5 as for the beam (shear lag).",
        ],
        "pull" => &[
            "Opened: slides of Philadelphia University after Shigley, chapter 10 (stress in the hooks, table 10-7, example 10-6), and class notes of the Hashemite University, chapter 10 (rate, active coils, free length, advised initial tension).",
            "The body is held with the Wahl factor, as in the calculation Spring. It is up to 2 % above the factor in those slides. Notes opened: University of Anbar.",
        ],
        "wind" => &["Opened: slides of Philadelphia University after Shigley, chapter 10 (torsion springs: stress, rate, legs, diameter under load, yield in bending, example 10-8)."],
        "line" => &[
            "Opened: beam table of Missouri S&T, rows 4 to 8 and 20 (deflection and slope by one load). Loads outside the bearings and loads in two planes were worked out here from those rows, by adding them up.",
            "Opened: class notes of the Hashemite University after Shigley, chapter 6, and solutions of the 11th edition (fatigue). Class notes MER419 of Union College, lecture 6 (Dunkerley, for the critical speed).",
            "Usual textbook formulas, book not opened: bending and torsion of a round shaft, critical speed of the bare shaft.",
            "Worked out here: how far a place outside the bearings moves by a force there, s²·(L + s) / (3·E·I), and the share of the shaft's own mass outside the bearings.",
        ],
        "tired" => &[
            "Opened: class notes of the Hashemite University after Shigley, 10th edition, chapter 6, pages 5 to 9 and 15 to 19 (endurance limit, size, load, temperature, notch, Goodman, torsion). Table 3-1 of the University of Anbar (surface, older editions).",
            "Opened: solutions of Shigley, 11th edition, chapter 6 (surface, size of a part that does not rotate, temperature, and no size factor over 1).",
            "Worked out here: the reliability factor, 1 − 0.08·z, from the scatter of 8 % that the notes name. It gives 0.897, 0.868, 0.814, 0.753 and 0.702. The table 6-5 of the book was not opened.",
        ],
        "column" => &[
            "Opened: AISC Commentary, table C1.8.2, as printed by Hooper, AISC Engineering Journal 1967 (effective length). University College London, Equivalent bow imperfections (EN 1993-1-1, equation 1). ANSI/AISC 360-16, table B4.1 (local buckling).",
            "Usual textbook formulas, book not opened: Euler and Johnson.",
        ],
        "tube" => &[
            "Opened: arXiv 2602.23836, equation 6 (a long tube that folds under pressure from outside).",
            "Usual textbook formulas, book not opened: Lamé, for a thick tube under pressure.",
        ],
        "plate" => &["Usual textbook formulas, book not opened: a thin round plate with a simply supported or a clamped edge. Tested against its differential equation, worked out a second way."],
        "stress" => &["Usual textbook formulas, book not opened: Mohr's circle, von Mises and maximum shear (Shigley, chapters 3 and 5)."],
        "weld" => &["Usual textbook formulas, book not opened: the weld as a line (Shigley, chapter 9). The allowed stress of 0.30 of the tensile strength and the least leg are those of AWS D1.1 as that book gives them. AWS D1.1 was not opened."],
        "wall" => &["Usual textbook formulas, book not opened: thermal resistances in series. The two surface resistances that are suggested are those of ISO 6946, which was not opened."],
        "press" => &[
            "Usual textbook formulas, book not opened: Lamé, for two rings of one material (Shigley, chapter 7).",
            "Opened: Applied Sciences 2021, 11, 11428, a press fit that was pressed and calculated. The allowance on the pressing force is from its joint J5.",
        ],
        "tap" => &[
            "Opened: ISO 898-1:2013, table 3 (strength and hardness). ISO 965-2:1998, tables 1 and 2 (limits of size).",
            "Usual formulas, standard not opened: the areas of a thread that shear (FED-STD-H28/2B), and the tolerances of ISO 965-1. They were held against the tables of ISO 965-2.",
            "Not opened: ASME B1.1 (limits of 2A and 2B) and SAE J429 with the ASTM standards (strengths of the inch grades). The formulas give the limits of 5/8-11 that Sandia SAND2008-0371 prints in table C2, which was opened.",
        ],
        "bearing" => &[
            "Opened: JTEKT, bearing knowledge 5-7000 and 5-2000 (P and the range of ISO 281). NSK, ABC of bearings (life) and Technical Report E728 (static load). C, C0 and the factors are entered by the person: no bearing is built in.",
            "Not opened: ISO 281 and ISO 76.",
        ],
        "spring" => &["Opened: notes of the University of Anbar and class notes of the Hashemite University after Shigley, chapter 10 (rate, stress with the Wahl factor, solid length, allowed share of the strength)."],
        "gap" => &["Opened: Sandia SAND2008-0371, equation 29 (free expansion, α·L·ΔT). The gap is the sum of the two."],
        "chain" => &["Usual textbook formulas, book not opened: the temperature rise of a part is its power times the thermal resistances in a row, as every data sheet of a power part uses them. JEDEC JESD51-1 names the resistances, and it was not opened."],
        "hertz" => &[
            "Usual textbook formulas, book not opened: the contact of Hertz for a sphere and for parallel cylinders (Johnson, Contact Mechanics, chapters 3 and 4; Shigley, chapter 3). The stresses under the surface, along the axis, were worked out here from them, and the largest shear is looked for by steps.",
            "Worked out here by hand and checked against 0.31·p0 at 0.48·a for a sphere and 0.30·p0 at 0.786·b for a line, the values that the books print for ν = 0.3. The books were not opened.",
        ],
        "cool" => &["Usual textbook formulas, book not opened: the lumped capacitance method, T = T_end + (T_0 − T_end)·e^(−t/τ) with τ = m·c / (h·A), and the Biot number rule of 0.1 (Incropera, Fundamentals of Heat and Mass Transfer, chapter 5)."],
        "pipe" => &[
            "Usual textbook formulas, book not opened: the Darcy-Weisbach equation, f = 64 / Re for laminar flow, the Colebrook equation for turbulent flow, the hydraulic diameter for a duct that is not round, and loss coefficients for fittings (White, Fluid Mechanics, chapter 6).",
            "Worked out here: the Colebrook equation is solved by repeating it until it stops changing (to 1e-14), and not by an approximation. The limits of 2300 and 4000 for the Reynolds number, 4 to 1 for a duct and 10 % of the pressure for a gas are choices of Statics.",
        ],
        "stack" => &["Sum of the sizes by hand. Worst case and RSS as spreadsheets for tolerances do them. No standard was opened.", "Growth with temperature, opened: Sandia SAND2008-0371, equation 29 (free expansion, α·L·ΔT). That the sizes of a drawing hold at 20 °C is ISO 1, which was not opened. The listed expansions are those of the list of materials."],
        _ => &[],
    }
}
