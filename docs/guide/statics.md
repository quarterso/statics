# Statics: how to

Statics is the app for mechanical parts. Its one job: open a bracket's STEP file, set the load and the material, check that it holds, and keep a check sheet next to the part. It also draws parts, measures and compares them, and does hand calculations. It is one of six apps: Statics, Voltage, Pilot, Entropy, Kernel and Wave.

New here? [Getting started](start-statics.md). Many more jobs are on the command line: [every command](commands-statics.md). An answer looks wrong? [Report it](report.md).

## The job: check a bracket and keep the sheet
You have a part or a bolted joint, and someone wants to see the calculation. Each check on the sheet says PASS, FAIL or Not checked.

1. Click **Check** at the left, then **Open part or sheet…**. Or click **Check this part…** above an open part. Without a part, select **Start without a part**. No STEP file at hand? Click **Check the example bracket** on the start page: a made-up bracket opens with the dimensions of its arm filled in, and you set the load and the material (UNTESTED). To see a finished sheet first, click **Try the worked example** on the start page or on an empty Check page.
2. **Part and material.** Enter the values from your material certificate or data sheet, and name the document. There are eleven entries for the structural steels S235, S275 and S355, with the minimum values of EN 10025-2 and their sources. Each yield strength applies to a thickness range. The sheet refuses it for a thicker part and names the right entry. Say whether the material is isotropic.
3. **Add a calculation**: beam, bolted joint, shaft, column, tube under pressure, round plate under pressure, screw in a tapped hole, bearing, spring, press fit, gap with heat. The round holes and the outside diameters of the part are listed under **Part and material**. Click a round face of the part, or two flat ones, to measure anything else. The value stands under **Measured on the part**, and **Use as…** puts it into the box that you choose (UNTESTED). Nothing checks that it is the right box. Enter the other dimensions and the loads. For a profile that is none of the five sections, select **Other (enter section properties)** and enter the values from the manufacturer. An empty input stays empty. A grey number is only an example.
   **Tolerance stack** is also there: enter each size with its plus and minus tolerance and +1 if it makes the gap larger or -1 if it makes it smaller, then a smallest or largest gap. Statics shows the worst case and RSS, and checks only the worst case against your limit, because RSS needs sizes that are independent, centred and normally spread. **What contributes most** lists each size with its share of the worst case and of the variance, the largest first: that is the tolerance to tighten first. With **Lowest temperature** and **Highest temperature** each size grows from 20 °C by its expansion. Enter for every size a material of the list, such as Steel S235, or a value such as 12 µm/m/K, and 0 for one that does not grow. A part that is warmer than the rest gets temperatures of its own, as in 20..90 °C. Such a part can be hot while the others are cold, and the other way round, so the worst mix counts. This also holds for two parts with the same temperatures of their own: nothing says that they are warm at the same time. When they are, write the same group behind the temperatures of each, as in 20..90 °C, group A. The parts of a group need the same temperatures, and are then all cold or all hot together. The report names the parts of each group. Leave the temperatures empty for a part that is always as warm as the stack. Each limit has to hold at 20 °C and at both ends. A listed expansion is a typical value and counts as good to 5 %, and only from -60 to 150 °C: closer to the limit than that the answer is "Not checked", and your own value decides it. An example is under **Examples**.
   When the material that a calculation uses is missing or not complete, the page of the calculation says what is missing. **Go to Part and material** takes you there.
4. **Limits.** A safety factor, a deflection, a stress. Only limits that you enter are checked. You choose them.
5. **Not checked here.** Up to three failure modes that can govern are listed next to your limits. For each one, enter the document or drawing that covers it, or the reason why it does not apply.
6. Enter the **Company name on the report**. **Save report…** (`Ctrl+E`) writes a page. Press **Open** in the message to see it in the browser, where it prints as PDF. **Open the last report** at the lower left does the same after the message is gone (UNTESTED). **Export to Excel…** writes a workbook. Both have the dimensions of the part, the material properties with their source, every formula with its values, the result of each check, and what the calculation does not include. The SHA-256 of the part and of the sheet are at the end.

**The sheet** is saved next to the part, as `bracket.step.check`. When that folder cannot be written, or the name is taken, Statics asks for another place. A sheet in another folder needs its part beside it, or it is Not checked. It is plain text, so Git shows which number changed. Sheets from older versions open with the same numbers. Write the unit behind each number when you edit the file by hand. Numbers without one are read in the metric units of their boxes only in two cases: the sheet has the line `units = metric` above the material, or another value in the file has a metric unit for each kind that is missing one. A length in mm says nothing about a load, and a metric thread such as M12 counts as a length. The result says what was taken. In every other sheet, and in one with an inch or pound unit or an inch thread, a calculation that needs such a number is Not checked. Typing one value in the window does not settle the others: they stay as they are, and the saved sheet has the line `units = not stated` until each has its unit. A sheet that an older Statics saved, with the material or the sizes of a tolerance stack without units, is read in metric units and says so once, but only when no value in it is in an inch or pound unit. A 0 needs no unit, unless it is a temperature. When the part file has changed, the sheet says so and is not checked until you click **I checked: the dimensions are still correct**. A new sheet asks the same when its part could not be read at first, such as one that was still being exported. An open sheet looks at its own file and at the part every two seconds, also while you work in another window. When one was saved again, by a text editor, Git or a colleague, it is read again by itself. While it is written, and when it cannot be read or is gone, the sheet says Not checked and names the file. A file that another program holds is tried again until it opens. When the part has changed or is gone, no calculation says PASS. A FAIL stays. When one of the files changes while the save dialog of a report is open, no report is written. Changes of yours that are not saved are never read over: the sheet then stays as you have it, with no PASS, until you save it under another name or open the file again. When an input or a limit changes although the name and date under **Checked by** or **Approved by** stay, **Save sheet** says which of them it is, and the report says so too: see below. From the **Draw a part** page, **Check** takes the part that you drew, once it is saved. Until then the Check page opens without a sheet, and you can start one without a part.

**Who checked and approved it.** A name under **Checked by** or **Approved by** belongs to the result that was there when you entered it. When an input, a limit, a document or the part changes after that, the report, the workbook and `statics check` say in its place "Not approved as it is now", with the reason: who approved an earlier result and when, or that the part cannot be read. The name and the date stay in the sheet as you typed them. Under **Part and material**, press **Check again** or **Approve again** when they still hold: that enters today's date, and Undo takes it back. Once the result has changed, a name or a date that you type does not do that, also in a box that you emptied first. After the button you can correct the date. A new title or company name changes nothing. The sheet file keeps this in the lines `checked for` and `approved for`. Such a file begins with `Statics check sheet 1.1`, and an older Statics says that a newer version saved it. What you entered as your statement has the name under **Checked by** only while that check counts. Otherwise it says "the author of the sheet". A name in a sheet from an older Statics has no such line and is shown as it is until something changes in the window, so look at those once. When another program changes such a sheet while it is open, the window says that the name is for the result before that, and **Save sheet** keeps that in the file. Until then the sheet counts as not saved, and the window asks before it closes. This is a record and not a digital signature: whoever can edit the file can edit these lines.

**A part that was exported again.** A CAD program writes a new time stamp into a STEP file each time, so its SHA-256 is another one though nothing moved. Run `statics check bracket.step.check --keep-sizes` once, while the part is still the one that you checked. That puts the sizes of the part into the sheet: outer sizes, volume, surface area, number of faces and bodies, and the round holes and round outsides with their diameter, length and place. The window does this by itself for a new sheet when it can read the part at once, and again when you press **I checked: the dimensions are still correct**. A sheet from before needs the command once. From then on:

- When only the header, comments or spaces of the STEP file differ, the sheet says "The same part, exported again" and its results stand.
- When something moved, the sheet is not checked, as before, and says what moved with the old and the new value. It also names the inputs that have the old value. It does not know where you took a dimension from, so check them all.
- When all these sizes agree but the data of the file is not the same, the sheet says that and is not checked. Something that is not compared can have changed, such as the place of a slot, or a name. Some CAD programs also write a date or new numbers into the data at each export. Then a person has to look each time.

A sheet without the sizes knows only the SHA-256 of its part, as before. A drawing of Statics (`.part`) has no sizes in the sheet.

**Undo** (`Ctrl+Z`) and **Redo** (`Ctrl+Y` or `Ctrl+Shift+Z`) work for every change of the sheet since it was opened: what you typed, chose, added or removed. The x next to a calculation removes it at once, and the message has a button that brings it back.

**The result of the whole sheet** is at the top, as on the report: how many checks failed, how many were not checked, and the worst one by name. The line below it counts the passed ones too. Click it to go there. A sheet with a failed check opens on that calculation.

## What Not checked means
Not checked means Statics could not decide. It is never a pass. Anything blank, missing or unreadable is Not checked, and the sheet names it. A sheet with one Not checked does not pass as a whole. On the command line that is exit code 5.

An empty box holds back only the results that need it, and the reason says which ones. (UNTESTED: some rows of the table below)

| Empty box | Not checked | Still worked out |
|---|---|---|
| Bolted joint: friction between the parts, with a shear load | Slip, and the fatigue of the bolt. The joint counts as one that can slip, so bolt shear and hole bearing stay open until you select **Work it out** | Proof load, separation, and the rest |
| Bolted joint: friction, without a shear load | Nothing. It is not needed | All |
| Bolted joint: shear load | Slip, shear of the bolts, the hole, fatigue of the bolt | Proof load, separation, head and thread |
| Bolted joint: proof strength of a bolt that is not in the list | Proof load, thread stripping, fatigue, tension and shear together | Separation, slip, head |
| Bolted joint: smallest load of a cycle, with the same load for each bolt | Fatigue of the bolt | Proof load, separation, plate, and the rest |
| Bolted joint: smallest load of a cycle, with bolts by their places | Everything, because a load that reverses pulls other bolts | Nothing |
| Bolted joint: torque, K, scatter, tensile load, number of bolts | Everything, because the preload or the load is not known | Nothing |
| Press fit: friction | Slip, with its torque and force | Stress and pressure |
| Fillet weld: thickness of the part | Leg against the least size | Throat shear |
| Fillet weld: strength of the weld metal | Safety factor of the throat | Stress, and leg against the least size |
| Shaft: speed | Critical speed against the running speed, power | Stress, twist, fatigue, critical speed |
| Shaft: bearing span | Critical speed, slope at the bearings | Stress, twist, fatigue |

In the other calculations an empty box can still hold back every result. The reason names the box.

Statics says Not checked when a value is missing or has the wrong unit, when the material source is missing, when a result is within 0.5 % of its limit, and when a failure mode that can govern has no document or reason from you. The tables below give each case.

**PASS, FAIL, Not checked.** Dimensions, loads and material properties are used exactly as entered. Tolerances are not included, so enter worst-case values. A result within 0.5 % of its limit is too close to call. Some neglected effects can be estimated: self-weight, large deflection and shear of a beam, shear of a thick plate, shear lag in a wide flange, the initial bow of a column, torsion and embedding in a tightened bolt, a short shaft, the shear force in a shaft on two bearings, the torque in the shaft of a press fit. A result passes only if it still meets the limit with them. The value with them is in parentheses, as in "0.0508 mm (up to 0.0601 mm)", and the reasons are below the formulas.

**What can govern first.** A shaft that passes on yield can still break by fatigue. Such failure modes are listed as "Not checked" before the passed checks, and the sheet does not pass as a whole. If you name a document, or the reason why one does not apply, the report lists that as your statement. The sheet still does not pass: it says "2 checks passed. 1 point relies on a person's statement and was not checked here". Text such as "ok", "later" or "I don't know" closes nothing.

| Calculation | Not checked | Listed when |
|---|---|---|
| Beam | Fatigue, welds, notches. Without fatigue when the load is steady | always |
| | Supports and attachment, with the moment and the force | an end is fixed |
| | Local load on a thin wall | tubes, I-beams and a section entered by its properties |
| Bolted joint | Cyclic load (fatigue), with the alternating stress in each bolt. A limit for the fatigue of the bolt answers it | there is a load and it is not steady |
| | Thread stripping. Bearing under the head | until you select **Work it out** and set a limit |
| | Prying | there is a tensile load, until you select **Work it out** and set a limit for the bending of the plate |
| | Fatigue of the plate and the wall | there is a load, it is not steady, and the fatigue of the bolt is worked out. Before that, Cyclic load (fatigue) names both. A limit for the bolt does not answer it, and a document for prying does not either |
| | Uneven load sharing | more than one bolt, with an equal share of the load. Enter their places instead |
| | Bolt shear and hole bearing | the joint can slip, or it can open under a tensile load, whatever limit you set for slip. It stays until you select **Work it out** and set the three limits, or raise the preload |
| Shaft | Fatigue, notches, keyways | there is a bending moment, or the torque is not steady |
| | Deflection, slope at the bearings, with the slope if you select where the radial load acts | the slope can exceed 0.0005 rad |
| | Mass on the shaft | there is a limit for the critical speed |
| Column | Eccentric load | always |
| | End fixity, with the buckling load if the ends can rotate | an end is fixed |
| | Torsional buckling | a section entered by its properties |
| Tube under pressure | Ends, ports, welds | always |
| | Cyclic pressure (fatigue) | the pressure is not steady |
| | Vacuum or external pressure, with the collapse pressure | that is below three times a full vacuum |
| Round plate | Edge support, bolts, seal, with the stress if the edge can rotate | always |
| | Holes, cyclic pressure (fatigue). Without fatigue when the pressure is steady | always |
| Heat through a wall | Thermal bridges, studs, fixings, gaps | always |
| | Moisture, air leakage and condensation in the wall. Heating up, sun, wind and rain | always |
| Fillet weld | The plate beside the weld. Electrode, procedure and inspection | always |
| | Cyclic load (fatigue) | the load is not steady |
| Press fit | Surface roughness, the ends of the hub | always |
| | Cyclic load (fatigue). Without fatigue when the load is steady | the load is not steady |
| Screw in a tapped hole | Countersink, incomplete threads, depth of the hole. Thin wall round the hole, bending of the threads | always |
| | Cyclic load (fatigue). Without fatigue when the load is steady | the load is not steady |
| Bearing | Static load | no rating C0 was entered |
| | Axial load. Lubrication, contamination, speed limit | always |

A safety factor below 1 is listed too, also when no limit was set for it. For yield (von Mises or maximum shear), fatigue, proof load, buckling, weld throat shear and weld leg size a limit below 1 does not make it pass. With a limit for fatigue and none for yield, the yield factor is listed with its value.

## Details of the checks
**Fatigue of a shaft** is calculated for a solid round steel shaft of 2.79 to 254 mm. Select the torque type and the surface finish, and enter the tensile strength and the notch factors Kf and Kfs. The notch factors are yours: Statics does not know your shoulder or keyway. The method is modified Goodman for infinite life at 99 % reliability, as in Shigley's Mechanical Engineering Design. The editions of that book have different surface factors, up to 19 % apart. The lower one is used. The check uses an allowance of 8 % on the safety factor: in the one example that was compared, a chart and a formula for the surface factor differ by that much. It is not a lower bound. Errors in the notch factors and the loads are not included. Temperature, corrosion and a press fit are not included.

"Not checked" always comes with its reason:

| Reason | Applies when |
|---|---|
| A value is missing, or its unit does not fit | always |
| A speed or a frequency is in 1/s, which can be turns or radians. Write rpm, 1/min or Hz | always |
| A value in the file has no unit | the sheet has inch or pound units or an inch thread, or no metric unit for each kind of value that lacks one. A sheet that an older Statics saved in metric units is the exception |
| The source of the material properties is missing | always |
| The material is not isotropic | always, except for bolts and bearings |
| The beam is too short | length under 5 times the height |
| The deflection is too large | over a tenth of the length |
| The part is thicker than the range of its yield strength | listed steels |
| A value is outside any solid | E over 1500 GPa, density outside 0.01 to 25 g/cm³ |
| The stress is above yield | deflection and stress. The safety factor fails |
| The torque or the force on a press fit brings its shaft above yield | slip and contact pressure. A value that does not meet its limit still fails. A sheet and its report show the torque and the force at which the fit slips as not valid. The page **Calculations** keeps their numbers, under the reason. Lower the load, or use a larger shaft or a stronger material |
| Local buckling, or lateral-torsional buckling of a tall narrow beam | limits of AISC 360-16 |
| Membrane stress in the plate, or a plate that is too thick | deflection over half the thickness, or diameter under 10 times the thickness |
| The bearing load is too high | over the static rating C0 or half of the dynamic rating C, per ISO 281 |

**Self-weight of a beam** has its own input. Select "Do not allow for it" if it is already in the load, or if the beam is vertical. **Angle of twist** needs the length under torque, from where the torque enters to where it leaves. That is often not the bearing span.

**Slope at the bearings of a shaft** needs to know where the radial load acts. Select "Between the bearings, at midspan" or "Outside one bearing (overhung)", as for a pulley at the end of a motor shaft. The slope is for one load and a constant diameter. Without that choice there is no number. **The critical speed** is that of the bare shaft, without a pulley or a rotor on it. Enter up to two masses and their distance from the first bearing, and you get it with them too.

**Choose a bearing.** No bearing list is built in: the numbers are the maker's, and you bring them. `statics bearing new my-bearings.csv` writes a file with made-up bearings that shows the form. Replace every row with the numbers from the maker's page. In the bearing calculation, select "Radial and axial load", enter the loads and the speed, and the least life under Limits, and open your list. It shows the bearings that hold. A spherical or self-aligning bearing also needs the columns X1 and Y1, the factors for Fa/Fr not over e. Select one to fill in its numbers. When the list is saved again while it is open, it is read again. Numbers that you filled in before stay in the sheet, so select the bearing again if they changed. A list that cannot be read then is closed, and opened again when its file can be read. As a command: `statics bearing --list my-bearings.csv --radial 3500 --axial 1000 --speed 800 --life 20000 --static 2 --to my.check` saves the sheet of the first one that holds.

**The bolts of a bracket.** A bolted joint gives each bolt the same part of the load at first. That holds only when the load goes through the middle of the bolts, and the sheet says so. A bracket that carries something in front of a wall loads its upper bolts more. For that, set **How the load goes to the bolts** to **By their places** and enter:

1. the x and y of each bolt, 2 to 8 of them, from any corner that you choose,
2. the force on the bracket along x, along y and away from the base,
3. the point where the force acts, with its height over the base,
4. a moment on the bracket beside the force, or 0.

The report then has a table with the tensile load and the shear load of each bolt, and each limit is held against the worst one. Example: 8 kN hang 100 mm in front of a wall on four bolts, 80 mm between the upper and the lower ones. Each upper bolt is pulled with 5 kN. An equal share would show no pull at all.

It holds for equal bolts and a stiff bracket that stays closed. When the bracket lifts off at a bolt, or would after the preload has settled, nothing about the bolts is called good: it fails or stays "Not checked". Two bolts on one line cannot hold a load that turns the bracket about that line, and the sheet says that too. Load cases are for an equal share only.

**Load cases of a bolted joint.** Select 2, 3 or 4 load cases and enter the two loads of each. The limits are held against the worst case, and each case is listed with its own factors. Each case acts alone: add up what acts together first.

**Joint constant of a bolted joint.** C says how much of the load goes into the bolt. Enter it, or select **Work it out from ... clamped parts** and enter each part from the head down: its thickness, its material and its hole. A washer is a part of its own. Say whether a nut or a tapped hole holds the bolt, how long the shank without thread is, and the elastic modulus of the bolt.

- The clamping force spreads as a cone of 30° from the head and from the nut. Each layer counts with the elastic modulus of its own metal, where the cone is as wide as it is there.
- Some calculations take one average modulus over the whole thickness. That comes out a little different when a soft layer lies near the head, where the cone is narrow and every layer counts more. Example: a 1/4 inch bolt through two washers of 0.065 in (28 million psi) and two plates of 0.4 and 0.5 in (30 million psi) has C = 0.159 by layers and 0.157 with one average modulus. For parts of one metal both give the same number.
- Of a tapped part, half of its thickness counts, and half of the bolt diameter at most.
- The sheet says how wide the parts have to be round the bolt. Narrower parts are softer, and C is then higher.

**Tightening a bolted joint.** Enter the torque, or the preload as a part of the yield strength, such as 65 %. Then the sheet gives the torque for it, with the nut factor K that you entered.

A joint loses some preload after tightening, because the metal settles. The checks of separation and slip allow for 10 % of the nominal preload, on top of the scatter: with a scatter of 25 % they count with 0.65 of the nominal preload.

**Under the head and in the thread.** Both are worked out when you select **Work it out**. Until then they stay "Not checked".

- *Pressure under the head* needs the diameter of the bearing face, the hole under it and the permitted pressure. The permitted pressure is yours: the yield strength of the softer part, or the value of the standard you work to. Example: an M10 head with a face of 14.6 mm on a hole of 11 mm has 72.4 mm², so 27.1 kN press with 374 MPa. A face wider than 2.4 times the bolt stays "Not checked", because a wide washer bends.
- *Thread stripping* needs the engaged length of full threads and the yield strength of the nut or the tapped part, which has to be ductile. It is for the threads of the list, metric and inch.
- Each has a limit of its own. Without one you see the number, and the point stays open. When both are worked out, proof load, separation and slip need a limit too before the sheet passes as a whole.
- Inputs that cannot both be true are refused: more engaged thread than the tapped part is thick, or a part with a wider hole than the one under the head.
- *Prying* is listed when the pressure under the head is worked out. See the next part.

**Prying.** A plate that bends under the pull presses on the base with its own edge, and the bolts carry that force too. Set **Prying** to **Work it out** and enter the plate that the bolts hold: its thickness, the distance from the bolt to the wall that pulls on it, the distance to the edge on the other side, the width that goes with one bolt, its yield strength, and whether the metal is ductile.

- The bolts get the most that the lever of the plate can add. It counts in the bolt tension, in separation, in the pressure under the head, in the thread and in fatigue. It does not count in slip, because the edge that presses also holds by friction.
- The plate gets a safety factor of its own: the strip at the wall has to carry the tensile load by its own bending and shear, without help from the prying force. Set a limit for **Safety factor, bending of the plate**. Without one the point stays open.
- Both are on the safe side. A plate that is too thin here can still hold with the prying force in it: `statics prying` works that out.
- A plate that is thicker than each clamped part is refused, and so is a bolt head that reaches over the edge of the plate.
- Two bolts cannot use the same strip of the plate. When the places of the bolts are entered and the width that counts for one bolt is more than the distance between the nearest two, a plate that would pass stays "Not checked". Enter the width that one bolt has to itself along the wall.
- Each bolt is assumed to have its own part of the plate beside the wall. A second row of bolts behind the first, on the same side of the wall, pulls on the same part. That is not calculated, and the places of the bolts alone do not show it. So select the direction in **Plate: which way the wall runs**. x and y are those of the places of the bolts:

  | The wall | The sheet gives a verdict when |
  |---|---|
  | Along x, or along y | the bolts that are pulled are in one row along it, or in two rows that are more than twice the distance from the bolt to the wall apart. With this choice you state that the wall is between the two rows |
  | All round | three or more bolts are on one circle, and each has enough width beside a round wall inside it. When only the width is too large, the sheet names the width that is enough |
  | Not stated, the start value | one bolt at most is pulled |

  In all other cases the plate, and all that has the prying force in it, is Not checked. A FAIL stays a FAIL. When both rows are on the same side of the wall, do not select a direction: a second row behind the first is not calculated.

  A sheet from before this choice opens as "Not stated". Select the direction, and it has its verdict again. When the wall is neither along x nor along y, enter the places of the bolts along the wall and square to it. The report says which wall was entered. Without the places of the bolts, uneven load sharing stays Not checked.
- Example: four M12 with 3 kN each at x 0 and 60 mm, y 0 and 50 mm, 30 mm from the wall, on an 8 mm plate of 235 MPa with 50 mm for each bolt. For a bolt with its own part of the plate the safety factor is 2.61. With the second row on the same part it is 0.64. With the wall along x the sheet shows 2.61 and Not checked. With the rows 70 mm apart and the wall along x between them, 2.61 is a PASS against a limit of 1.5. With six bolts on a radius of 100 mm and 70 mm from a round wall, a width of 50 mm is Not checked, and the sheet says that 30 mm are enough.
- The wall of the bracket itself and its welds are not included. With a cyclic load the fatigue of the plate, the wall and the weld stays "Not checked", and so the sheet does not pass as a whole. It is a point of its own with its own place for a document. A document for prying does not close it.
- Example: M12 bolts with 5 kN each, 30 mm from the wall and 30 mm from the edge of a 12 mm plate, 60 mm of plate for each bolt, 235 MPa. The edge adds 3.33 kN, so each bolt counts with 8.33 kN. The plate has a safety factor of 4.23.
- When you worked it out somewhere else, type the name of that document. The report then shows it as your statement, and the sheet as a whole is not a pass by calculation alone.

**When the joint slips.** Friction holds the shear load as long as the safety factor against slip is 1 or more. Below that the bolts press on the edges of their holes and are sheared. A limit for slip does not cover that, so "Bolt shear and hole bearing" is then Not checked, even when the limit for slip is 0.01. The same applies to a joint that can open under a tensile load. Raise the preload, or set **If the joint slips** to **Work it out**. Enter the number of shear planes, whether the thread or the shank is in them, and for the plates that carry the load the smallest thickness, the lowest tensile strength, the largest hole and the shortest distance to the edge along the load. The thinnest plate is not always the weakest one, so take each of the four from whichever plate is worst. Then set a limit for each of the three:

- *Bolt shear*: 0.577 of the yield strength of the bolt, times the area in the shear plane and the number of planes, divided by the shear load of the bolt. The start value is the thread. With two planes select the shank only when no thread is in either of them. Two planes need three plates: with exactly two clamped parts entered they are refused.
- *Bolt under tension and shear*: the proof strength divided by √(σ² + 3·τ²). Each bolt, and each load case, counts with its own two loads. The value in parentheses includes the torsion that tightening leaves in the bolt.
- *Bearing and tear-out at the hole*: the lower value of 1.2·l_c·t·F_u and 2.4·d·t·F_u, divided by the shear load of the bolt. l_c is the distance to the edge minus half the hole, or the metal between two holes when that is less. **This formula is from AISC 360, section J3.10, and was written from memory. No person has compared it with the book yet, so compare it before you rely on it.** It is an ultimate strength: at this load the hole tears out or is pressed wide. From memory too, AISC divides it by 2 for a permitted load. Enter a limit of 2 or more unless your standard has a different one.
- A value below 1 never passes, whatever limit you enter. When all three meet their limits, the point is worked out. A joint that can open stays Not checked also then, because its bolts are bent as well as sheared.
- For a bolt whose class is "Other" the yield strength is not known, so bolt shear stays Not checked.
- Slip is worked out with one friction face only. The full shear load of a bolt is put on one plate, with those four values.
- With the shank in the shear plane and clamped parts entered, the shank has to pass all but the last part, because the sheet does not know between which parts the plane is. It also has to be as long as the thinnest plate, twice that with two planes. Else the joint is Not checked.
- The holes are taken as round. A long slot across the load holds less, and that is not calculated.
- Not included: block shear and the net section of the plates, bending of the bolts, and bolts that touch their holes one after the other.
- Example: an M12 of class 8.8 with 100 kN across it has a safety factor of 0.311 for bolt shear, which is a FAIL. A plate of 6 mm with 360 MPa, a hole of 13 mm and 24 mm to the edge carries 45.36 kN, so 20 kN have a safety factor of 2.268.

**A bracket from the load to the page.** Open the example "Bracket on four bolts". It has the places of the bolts, the force and its point, the clamped parts, the preload as a part of the yield strength, the head, the plate, the thread and a limit for each safety factor. Every limit passes. Change the force to -20.4 kN, and the joint slips. The sheet then also lists bolt shear and hole bearing. Fill in who prepared, checked and approved it, and save the report.

**Fatigue of the bolt.** Set **Fatigue of the bolt** to a method and enter the smallest load of a cycle as a part of the largest one: 0 for a load that comes and goes, -1 for one that reverses. The largest load is the one of the joint. Then set a limit for **Safety factor, fatigue of the bolt**.

- *VDI 2230*, for class 8.8 to 12.9: the alternating stress is held against 0.85·(150/d + 45) MPa, with d in mm. A thread that was rolled after heat treatment permits more, and less of it the more the bolt is tightened. Most bolts are rolled before heat treatment, so select the other one only when the maker says so.
- *Goodman line*, for SAE grade 5 and 8 up to 1 in, or with an endurance strength that you enter. The usual American values are more than twice those of VDI 2230. The report says by how much.
- Example: an M10 of class 8.8 with 20 kN of preload, 0 to 6 kN of load and C = 0.2 has ±10.3 MPa in the thread. The limit is 51 MPa, so the factor is 4.9.
- It holds only while the parts stay together. A joint that can open or slip in a cycle, or a bolt over its proof load, stays "Not checked", and a fine thread too, because the limit is for coarse ones.
- With load cases, a cycle goes over all of them. Enter a load that presses the parts together with a minus: 6 kN in one case and -6 kN in the next is a change of 12 kN. The other safety factors take each load as a pull. Enter 1 for the smallest load of a cycle when each case is steady and only the change from one to the next counts. Each bolt of a bracket has its own range. Bending of the bolt is not included, and neither is a preload that goes up and down with the temperature.

**Threads and grades.** The bolted joint and the screw in a tapped hole have the same list: metric coarse threads from M1.6 to M30, metric fine threads from M8x1 to M30x2, and UNC and UNF from No. 4 to 1 in. In a `.check` file write a thread as the list does, or short: `1/4-20`, `10-32`, `M8x1`. `statics threads` prints the list with the stress areas, and `statics threads --grades` the strengths.

- For inch threads select a grade: SAE J429 grade 2, 5 or 8, or ASTM A574, A449, A354 or F3125. The report prints the strengths that it used. They are the least values of the usual tables, and the standards themselves were not opened, so compare them with the certificate of the bolts.
- A metric property class on an inch thread is refused, and an inch grade on a metric thread too. So is a size that the grade does not have. For a different bolt select "Other (enter values)" and enter its strength.
- Thread stripping takes the worst limits of a 6g screw in a 6H hole, and of 2A in 2B for an inch thread.
- Standard parts and the holes in the part drawing still have metric screws only.

**Heat.** In a bolted joint, include the change of temperature and enter how much warmer and colder it gets than at tightening. For a clearance or an end play, use Gap with heat. Between the two states one part can be hot before the other, and that stays "Not checked", with the gap that it could come to.

**Screw in a tapped hole** says whether the thread strips before a metric or an inch screw breaks, for a hole in ductile metal. Enter the engaged length with full threads only, the tensile strength of the tapped part, and the largest load in the screw with its preload. The result has three loads (screw in tension, thread of the screw, thread of the hole), the lowest of them against your load, and the engagement from which the screw breaks first. At most 1.5 diameters are counted, which is a choice of Statics. It is Not checked when no load was entered, when nobody said that the metal is ductile, and when the load is above the proof load of the screw or makes a thread yield. A screw can be stronger than the least strength of its class. The check allows for that in classes 4.6 to 12.9 and in the inch grades. For stainless steel or a typed strength, whether the screw breaks first is Not checked. Thread inserts are not included.

**Not included in a check sheet:** more than one material for the part, the strength of holes in a plate, the strength of welds other than two parallel fillet welds, and a picture of the part on the report. **Fillet weld** checks the throat shear and the leg against its least size for two parallel welds with a steady load in their plane. It takes the load to run along the length of the welds, and the report says so: there is no field for the direction, so do not use it for a load across the welds or out of their plane. The dimensions that you enter are not compared with the part. Only one that is longer than the whole part is reported.

**A shaft from its loads.** "Shaft on two bearings" takes the places of the bearings, up to three loads with their places and directions, the torque and the speed. It gives the bending moment, deflection, slope at the bearings, twist, fatigue and critical speed. It calculates one diameter: enter the smallest one. Shoulders, soft bearings and a force along the shaft stay on the list of what was not checked.

**Load cases.** "Beam or shaft, load cases" takes up to four. The table under the results shows each case and names the worst one for stress, deflection and twist. The limits are held against the worst ones.

**Run it again after a change.** Select "Compare from here on", then change the maker of a part, the material, or the sizes. The first page of the sheet lists what was changed and which verdicts changed with it. "Compare with an earlier sheet" does the same against a file, and so does `statics again old.check new.check`. The exit code is that of the new sheet. A limit that was taken out is listed as gone, and the sheet is then not a pass.

On the command line, `statics look bracket.step` lists the dimensions of a part, and `statics check bracket.step.check --to report.html --to report.xlsx` does the rest. Exit code: 0 all passed, 3 a limit failed, 5 something was not checked or relies on a statement.

## More calculations, and a worksheet of your own
Below the list on the **Calculations** page are 68 more, by group: drives, joints, strength, fatigue and cracks, composites, turning parts, seals and heat, making it, aircraft and vehicles. Each one opens with a made-up example that is worked out already (UNTESTED).

1. Change the lines at the left. A line is a name, `=`, and a value with its unit. A line with `#` in front is a note.
2. **Calculate** (`Ctrl+Enter`) shows the results at the right, each check with PASS, FAIL or Not checked. After a change the old results are pale until you calculate again, and they cannot be saved.
3. **Save** keeps the page as text, so Git shows which number changed. `statics` reads the same file: see [every command](commands-statics.md). **Open…** knows a page by its first line. **Save report…** writes a page to print, with the inputs and the results.

**Worksheet: your own formulas** is the first of them. Write your inputs with units, your formulas with the unit of the answer in brackets, and your limits:

```text
Statics formulas 1
input: force = 300 N
input: arm = 40 mm
input: width = 12 mm
input: thick = 5 mm
formula: stress [MPa] = 6 * force * arm / (width * thick * thick)
limit: stress <= 250 MPa
end of the formulas
```

**Deflection of a part, from its STEP file** makes the mesh itself (UNTESTED). Open the STEP file, press **Make drawing…** and then **Deflection…**: the page begins with your part and lists its faces and holes by the words to write. Enter the material, what holds it and what loads it. The part is filled with blocks, and a second mesh of half the size shows whether the number has come to rest. Rounds and holes become steps, so then the stress is Not checked, and a deflection passes only with a quarter to spare. A part with slopes or free shapes is Not checked.

Units are carried through, and a formula whose units do not fit is Not checked. **Sheet metal, flat pattern** also saves its DXF, and **Welded frame, cut list** has the length and the angles of every cut.

## Draw a part
**Draw a new part** begins empty. **Sketch** to draw with the pointer, **Extrude** for a plate or a block, **Revolve** for a round part. Or begin with one of the samples and change it.

A part is a list of steps, at the left. Pick one and its sizes are at the right. Change any of them, also the first one. What follows by itself:

- A step drawn on a face of the part, such as `Plate.top`, goes along with that face. Fillets, chamfers and holes find their edges and faces again.
- A step drawn on the ground, the front or the right stays where its own sizes put it. If it has to keep to another step, give both the same names from **Values**, or draw it on a face.

So look at the part after a change. When it falls into separate pieces, Statics says since which step, with a sign at that step. It does not stop, since pieces can be meant.

| Step | What it does | How to tell it where |
|---|---|---|
| **Extrude** | A profile extruded into a solid | Select a flat face first, or it begins on the ground |
| **Cut** | A profile cut into the part, or through all | Select the face first |
| **Revolve** | A profile revolved around an axis: shafts, wheels, knobs | |
| **Sweep** | A profile carried along a path, such as a pipe with bends or a handle (UNTESTED) | The path begins at 0, 0 of the plane and leaves it at a right angle. Add its points, and one bend radius for all corners |
| **Loft** | From one outline to a second one over it, such as a square to a circle (UNTESTED) | Choose the two shapes and the distance between them. The sides run straight from one to the other |
| **Holes** | Holes for screws M1.6 to M16: close, normal, or to cut a thread; with room for a cap head or a flat one | Click the face where each hole belongs |
| **Fillet**, **Chamfer** | Rounded and beveled edges | Click the edges. They light up under the pointer |
| **Shell** | Hollows out the part and leaves a wall | Click the faces that stay open |
| **Pattern** | Extrudes, cuts, revolves and holes again, linear or circular | |
| **Mirror** | The whole part again on the other side of a plane through 0 | |

**Values** are names for sizes, at the bottom left. Call one `wide`, and write `wide` in any box, or a sum: `wide / 2 - 5 mm`. A box also takes other units, such as `1/4 in`. One that cannot be worked out says why.

**Configurations**, below the values, are one part in several sizes (UNTESTED). The first button there saves a table with the sizes as they are now. Add a row for each configuration in a spreadsheet or a text editor, above the last line `end of the sizes`, and open it with the second button. A press on a configuration puts its sizes into the values, and Undo takes them back. Each row has to name values that the part has.

A step that does not work has a sign and says why. The part stays as it was before it, and the steps after it go on.

**Drawing a shape.** There are rectangles with round corners, circles, slots, polygons and free points. Several shapes in one step are joined, and one can be a hole in the others.

**Where 0, 0 is.** On a side of an extruded part it is the middle of that side: x runs to the right and y up, as you see it when you stand in front of it outside. So on a rear side x runs to the left of the part. On `top` it is the 0, 0 of the sketch that was extruded, with the same x and y. On `bottom` it is that 0, 0 too, with x turned round, as you see it from below. The floor of a cut is its `top`: it faces you when you look into the cut, and a cut drawn on it goes deeper. On a flat face of a revolve, 0, 0 is on the axis. The floor of a hole is `end`, and that of a counterbore `seat`.

**Not in the window:** assemblies. On the command line, `statics assembly` puts STEP parts together. A drawing with sizes is on [a page of its own](#make-a-drawing-of-a-part). See [every command](commands-statics.md).

### Draw with the pointer
**Sketch** begins on the ground, or on the selected flat face. Draw lines (L), rectangles (R), circles (C), arcs (A) and slots (O). A line goes on from the end of the last one until it meets an existing point, or until Esc. The pointer shows what it snaps to, such as "horizontal" or "same point as p3". That becomes a constraint when you click. Hold Ctrl (Cmd on a Mac) to turn snapping off.

While you draw, type a dimension and press Enter. Esc cancels. It may be a formula or the name of a value, after "=". X locks a line to horizontal, Y to vertical. The last line stays selected, so D dimensions it at once.

| To | Do |
|---|---|
| move something | Drag a point, or the rim of a circle. The rest follows, as far as the constraints allow |
| add a dimension | D, then click a line, a circle, or two items. Click a dimension to edit it |
| dimension one direction only | Select two points or a slanted line, then **horizontal distance** or **vertical distance** on the right |
| add a constraint | Select a line, Shift+click one more, and choose on the right: horizontal (H), vertical (V), equal, parallel, perpendicular, tangent, coincident, midpoint, symmetric |
| draw construction geometry | Select the line and choose "construction". It is dashed and not an edge of the part |
| delete | Del |
| finish | Enter, or **Finish sketch**. The profile is extruded, and an outline inside it is a hole. An outline outside is solid too, and Statics reports it: after a change it may be a hole that was left outside |

**Thin blue geometry can still move. Thick dark geometry is fully constrained.** The line at the bottom shows the degrees of freedom, and the panel on the right lists the points that can still move.

Conflicting constraints are red. The panel names them, the part is not made from them, and the sketch stays as it was. If a dimension would flip the sketch to its mirror image, Statics reports it and does not apply it. In a rough first sketch it uses the solution that it finds and reports when a second one is close. "No solution found from the current position" is different: the constraints may well be compatible, but not from here. Move the points closer to the intended shape.

A sketch is text in the `.part` file, one line for each item:

```toml
sketch = '''
point p1 60 0
line base origin p1
horizontal base
distance base = wide
'''
```

The coordinates are the last drawn positions. The constraints decide the shape. `origin` is the 0, 0 of the plane. The sides of the solid are called after the lines, such as "Plate.base", so a later step finds them again.

## Save and export
**Save** writes a `.part` file. It is plain text, so Git shows which dimension changed, and Kernel's review says it in words. **STEP** exports the part for any other CAD program, and **STL** for a 3D printer. Both are in the File menu too. When the `.part` file was changed by somebody else, also while the save dialog is open, no STL or STEP file is written: the part is read again and you look at it first. With changes of your own that are not saved, the page says so and keeps yours, and the second export writes the part as you have it.

## Make a drawing of a part
**Make drawing…** stands above a part on the Draw page and above a STEP part on Inspect, and is in the File menu. The page **Drawing** at the left (`Ctrl+7`) opens it again. To see one first, press **Drawing of the motor mount** under **Examples**, **Draw** on the start page, or **Try the example** on the empty Drawing page.

1. **The sheet** has the front, top and right view with hidden lines, the sizes measured on the part, the holes with their depth, and a title block. The wheel zooms, a drag moves it, `F` shows all of it.
2. **Title block.** Enter the part number, title, revision, material, general tolerance, and who drew, checked and approved it, each with a date such as `2026-12-20`. The material comes from the part. What is empty is said below the form in red, and the sheet says NOT ENTERED there. Without the three names it says DRAFT. A typed name is no signature.
3. **Sheet, angle, scale.** A4 to A0, third or first angle. The largest standard scale that has room is taken, or the one that you choose.
4. **Datums and tolerances.** Click a hole or a round on the sheet, or go through the list **Faces, holes and rounds** with Up and Down. The chosen one has a ring on the sheet. **Datum** gives it the next free letter. **Tolerance…** asks for the kind, the zone, the material condition and the datums, and Enter puts it on the sheet. One that does not belong to its feature is not drawn, and the reason is said.
5. **Sizes of your own.** Choose a hole or a face, press **Size…**, then choose the second one, and click on the sheet where the line has to stand. Two holes have a size across when you click over or under the view, and one upward beside it. A tolerance such as `±0.1` or `+0.02/0` goes into the box first. For the tolerance of a diameter, choose the hole, press **Size…**, enter it and press **Put on the diameter**. The size takes the place of an automatic one, so nothing has its size twice. A size that the others give already stands in parentheses, for reference. The ruler beside it in the list moves its line, and Undo takes it back.
6. **Section.** Choose a hole along y or z and press **Section through it**. The right view is then the part cut open through the middle of that hole, with the cut material hatched, and the front view shows where it is cut (UNTESTED).
7. **Checks**, at the bottom, say what is missing: a line of the title block, a name, a line for this revision under **Changes** (the first issue has one too), a face that has no size on the sheet. A face that leans in two directions, a ball or a blend is drawn without a size, and that is Not checked.
8. **Save PDF…** (`Ctrl+E`), **DXF…** or **SVG…**, and **Open** in the message shows the file.

**A flat part for a laser or a water jet.** **Cut file 1:1…** saves only its outline and its holes, at full size in mm, as lines, arcs and whole circles on one layer (UNTESTED). It works for a part with the same outline all the way through. A countersink, a chamfer or a pocket is named, and no file is made. The width of the cut is not taken off, and the thickness is in the name of the file only.

When you change the part, the sheet is drawn again as soon as you are back on the Drawing page. That page also looks at the part, the title block and the callouts every two seconds, also while you work in another window, and once more after the save dialog. The sheet of the part before is never saved: the page says what changed, and you save again when you have seen it. When the part is another one than the one that this revision was exported from, the page says so and asks for a new revision.

**A callout names its hole or face by its place**, such as `hole z 22 22`. When a changed dimension moves that hole, there is no sheet, and the page names the callout. When one feature went and one like it came, a button such as **Put T1 on hole z 25 25** moves it, and Undo takes that back. When it could be more than one, remove the callout and put it on again. Look at each callout after a change: a place that still has a hole or a face keeps its callout, also when it is another one than before.

**Save** (`Ctrl+S`) keeps the title block and the callouts beside the part, as `bracket.part.title` and `bracket.part.callouts`. They are plain text, and `statics part-drawing` reads them: with the part exported as STEP it makes the same drawing. The part has its own **Save**, on the Draw page. A part without a file is saved first.

**What it does not do.** Three views, one full section and no details. The section is square to x, and a second one or a stepped one is not there. Automatic sizes are places from one corner, to a hundredth of a mm. A placed size is along x, y or z, not aligned with a slope, and a nominal size with a tolerance less than 0.1 mm wide is Not checked. There is no surface finish. A part of several bodies, one with a step that failed, or one with more than 20 000 triangles gets no drawing, and the page says why. The rules for tolerances are those of ASME Y14.5 as they are taught. The standard itself was not opened. Have a person check the drawing before a part is made from it.

## See the stress in a part

**Stress** at the left (`Ctrl+8`), or **Stress…** above a STEP part on Inspect. To see one first, press **Try the L bracket** there.

1. Open a STEP file. It has to hold one solid part.
2. Choose **Hold** and click every face and hole that does not move. Each can be held along x, y and z, or along some of them.
3. Choose **Force** or **Pressure** and click where the load goes. A force in a hole pushes on half of its wall, as a pin does.
4. Choose the material, or **Other** and enter its modulus, Poisson's ratio and yield strength. Enter a safety factor, and the most deflection if there is one.
5. Press **Solve**. Three meshes are made and worked out, each with elements two thirds as large as the one before.
6. **Stress** and **Deflection** color the part. The highest place has its number on it, and a click on another place reads the value there. The part is drawn bent many times as far as it is, so that it is seen.
7. **Save report…** writes a page with both pictures, the results, how they were worked out, and the inputs. **Save setup…** writes the inputs as a small text file, which opens on the page Calculations and works with `statics part-stress`.

What it says, and when it says nothing:

- **Pass** needs a stress that hardly moved from the second mesh to the third, and room up to the limit for what may still be off.
- Beside a face that is held rigid, and in an inner corner without a round, a stress has no end: every finer mesh says more. That area is grey and is not the result. What the mesh shows there is told. When it is over the limit, the part is **Not checked**, and never a pass.
- Rounds and chamfers that are much smaller than the elements are run over by the mesh. The result says so, and no stress is judged beside them.
- When no sound mesh can be made, there is no result, and the reason is told.
- Not in the numbers: what a screw head and its preload do, contact between parts, yielding, large movement, buckling, and fatigue.

## Put parts together
**Assembly** (`Ctrl+9`) holds parts that you drew, STEP files and standard parts. To see one first, press **Try the shaft support** on the empty page. **Add part…** takes a file, and **Standard part** goes to the shelf, where **Add to assembly** brings a screw, a nut, a washer or a bearing. The first part is fixed. The others are mated to it.

A mate is two clicks. Choose its kind, click a face of the part that moves, then the face it goes on:
- **Against**: two flat faces look at each other, with a distance between them if you type one.
- **Flush**: two flat faces look the same way. A distance puts the first one further out.
- **Concentric**: two round faces have one axis, as a screw in its hole.
- **Angle**: the ways that two faces look have this angle between them.

Under each part stands what it can still do, such as "can turn around z". A screw in its hole goes on turning, and nothing is wrong with that. A mate that cannot hold together with the ones above it is named, and the others hold. **Turn over** makes against into flush, or turns a part around on its axis. **Open part** opens the part in Draw: when it is saved, the assembly follows.

At the right are the parts list, the mass and the balance point. The mass is given only when every part has one. For a STEP file without a density, choose what it is made of. **Check for clashes** looks whether two parts are in each other. **Export STEP…** writes the assembly as one file, each part in it once. Open that file on Inspect or make a drawing from it. **Save parts list…** writes a CSV that **Compare BOMs** reads.

An assembly is a text file (`.assy`) that names its parts from its own folder, so keep them together. There are no assemblies inside assemblies yet, no tangent mate, no dragging of a part, and no drawing with balloons.

## Inspect a part
**Open a part** reads STEP (`.step`, `.stp`), STL, 3MF and OBJ, including assemblies.

- Drag to rotate, drag with the right button to pan, scroll to zoom, double-click to zoom to fit. Keys 1 to 7 select the standard views.
- Click a face to measure it, and a second one for the distance. A round hole shows its diameter and depth.
- The knife shows a section along x, y or z.
- The panel on the right lists dimensions, volume, mass for a material or for a density that you enter, center of mass, round holes by diameter, and the parts of an assembly. Hide one, or explode the assembly. For an assembly, **Densities…** opens a list with the density of each part that the file gives none for. When that list is saved again, the mass is added up again. A list that cannot be read then is closed, and opened again when its file can be read.

Beside an assembly, **Save BOM…** writes its parts with levels, quantities and masses as CSV, and **Check for clashes** lists the parts that are in each other (UNTESTED). Parts that only touch do not clash, and the clearance is not measured.

**Compare with older version** shows two versions at once: green was added, red was removed, with the numbers that changed.

STL and OBJ files give no unit. Millimeters are assumed. A part whose surface is not closed has no mass, and the page says so.

When the window is narrow, the name gets shorter first. Then Export and Undo move to the File and Edit menus, and the pages show only their icons.

## Standard parts
Type `M3 x 12`, `M5 washer` or `608`. The sizes are the nominal ones of the standard, and beside them stands the hole that the part needs: for the thread, to pass through, and for a head that sinks in. **Open as part** models it, so you can get its mass or change it. Threads are drawn as plain cylinders.

## Calculations
Hand calculations: beam, motor arm resonance, bolted joint, screw in plastic, shaft, column, tube and round plate under pressure, thermal expansion, gap with heat, springs (pressed, pulled and twisted), fatigue, load cases and bearing, among others. Each shows its formulas, its safety factors, the failure modes that were not checked, and what is not included. **Copy calculation** copies all of it as text.

The six materials on this page have the values of the sources listed below them, not those of your supplier. For any other, select **Other (enter values)**. For a calculation that you hand in, use a calculation sheet.

## Compare BOMs
Select two CSV files from any CAD or PLM program. Both need a part number column. The page counts the cells that changed and the parts that were added and removed, part number by part number. When one of the two files is saved again, they are compared again by themselves. A file that another program holds is tried again until it opens. If you press **Stop**, press **Compare again** to compare them after all. For Excel files, a different key column or a report, use Compare two lists in Entropy.

## On the command line
```
statics-part arm.part
statics-part arm.part arm.step arm.stl
statics-part arm.part --json
statics-part support.assy support.step parts.csv
```
It makes a drawn part without a window and ends with 1 when a step did not work. So an agent can change a part and see at once whether it still can be made.

Every extrude, cut, revolve, holes, pattern and mirror step that changes an existing part is weighed: the part has to change by exactly what the two have in common. If not, the step is an error and is not used. The first solid is checked against its sketch when it has one and no draft. Fillets, chamfers and shells are not weighed.

**Warnings** stand at the step that they belong to. The program still ends with 0, so a script has to read `pieces` and `notes` in `--json`:

| Warning | What happened |
|---|---|
| This cut removes no material. hc removes no material. Copies 4, 5 of H remove no material. | All of a step, one outline of it, or some copies of a pattern cut only air |
| The counterbore of hole 1 removes no material | The hole is drawn over a pocket, and its counterbore or countersink lies in the open. If only a part of it does, you see that in the depth in the hole list |
| There is a closed cavity inside the part since this step | No tool reaches it. In the hole list it is marked as closed |
| The wall between B.side 2 and H.side is thinner than 0.01 mm | A hole touches, or nearly touches, the outside or another hole |
| This step adds no material | It is inside the part, or the part is already symmetric |
| The part is in 2 separate pieces since this step | Something does not touch the rest |
| hole lies outside the rest of the sketch and is solid, not a hole | A plate got smaller than the place of its hole |
| hole is marked as a hole, but it is not inside another outline | A bore got larger than its hub. See `hole` below |
| The corner at c now bends the other way | A dimension flipped a corner of the sketch |
| This part was saved by an earlier version, and this step comes out different now | See `rules` below |

**Wall thickness is not checked** beyond that. Walls of 0.01 mm and more give no warning, and walls beside cones, balls and free surfaces are not looked at.

The overall size is that of the solid, with the outermost points of round faces. With a free surface in the part it says "about".

An agent draws the sketch of a step with the same commands as the window:

```
statics sketch arm.part Plate "new by 4 mm" "add point a 40 0" "add line low origin a" "add horizontal low" "add distance low = 40 mm"
statics sketch arm.part Plate "value wide = 55 mm" "set distance low = wide" "by 6 mm"
statics sketch arm.part Slit "new cut on Plate.top by through" "add point m 10 0" "add circle slit m 2"
statics sketch arm.part Plate --format text
```

All commands of one call are done, or none. The answer gives the degrees of freedom, conflicting constraints, whether the outline is closed, the position of every point, the angle of each arc, and the commands that undo it all. Exit codes: 0 solved, 1 not solved, 2 a command was refused and nothing was written. **Fully constrained does not mean that the outline is closed or that the part is the intended one:** read `outline` and `notes`, and make the part with `statics-part`. `statics sketch` alone lists all commands.

There are commands for a sketch, for the height and the place of its step, and for values. All other steps are written into the file.

### A fatigue life from a logger file

You have the load or the stress of a part as a CSV from a logger, and an S-N curve. Write the curve in a text file, `curve.sn`:

```text
Statics S-N curve 1
title = my curve
unit = MPa
ultimate = 600 MPa
point = 1000 | 400
point = 1000000 | 150
below = no damage
end of the S-N curve
```

Add the line `end of the history` at the end of the CSV, and run:

```
statics life curve.sn history.csv --mean goodman --scatter 3 --factor 60
```

- `--unit MPa` is for a history in stress. A heading with a different unit, such as `Stress (ksi)`, is refused. `--factor F` is the stress for one unit of the history.
- Without the closing line the answer is Not checked, because a file that was cut off cannot be told from a whole one. If you know that the file is whole, use `--whole` instead of the line.
- Cycles above the curve are not counted, as the curve says nothing about them. The answer is then Not checked, with their number and stress, and no life is given: the damage is only a floor. A FAIL stands, and gives the life and the margin as "at most". Cycles below its lowest point are the same, unless the curve file says `below = no damage`.
- `statics life --help` prints an example of both files. More is on the page [every command](commands-statics.md#a-history-from-a-logger).

### A hose with an end that moves
`statics route FILE.route` (new, UNTESTED) takes a file such as this one. Each `moving end` is one place of the end, in the order of the movement:

```text
statics route 1
hose length = 1000 mm
outside diameter = 20 mm
min bend radius = 120 mm
bend radius at = inside
min slack = 100 mm
fixed end = 0 mm; 0 mm; 0 mm; 1 0 0
moving end = home; 0 mm; 0 mm; -300 mm; 1 0 0
moving end = out; 400 mm; 0 mm; -300 mm; 1 0 0
end of the route
```

The last three numbers are the direction in which the hose leaves its fitting. The answer has the length needed, the slack and the tightest bend at each place, and the worst of nine points on the way to the next one. `max slack` can be entered too, and is compared with the largest slack at the places and between them. It assumes an even, springy hose that is flat and touches nothing. Weight, pressure, twist and clamps are not included. When the ends are not in one plane the result is Not checked.

### The ribs of a moulded part
`statics mould PART.step ... --rib "find 4" --rib-rule "0.6 thick 3 high" --nominal "2.5 mm"` (new, UNTESTED) measures the ribs with two flat sides in the part itself and compares each with your rule. The 4 is how many ribs the part has: when another number is found, the result is Not checked. Enter a curved rib with `--rib`. The outer wall of a box over a flange has the shape of a rib. When a web like that is about as thick as the nominal wall, it is not judged as a rib: it is listed, or Not checked when the number of ribs does not match.

## The file of a part
A part is plain text (TOML). `statics-part` makes this one as it stands here:

```toml
name = "Mount"
material = "Aluminum 6061-T6"

[values]
wide = "60 mm"
thick = "6 mm"
bolts = "40 mm"

[[step]]
name = "Plate"
do = "extrude"
on = "ground"
by = "thick"
shape = [{ rect = ["wide", "wide"], corner = "5 mm" }]

[[step]]
name = "Bore"
do = "cut"
on = "Plate.top"
through = true
sketch = '''
circle bore origin 11
radius bore = 11 mm
'''

[[step]]
name = "Bolt"
do = "cut"
on = "Plate.top"
through = true
shape = [{ circle = "4.5 mm", at = ["bolts / 2", "bolts / 2"] }]

[[step]]
name = "Four bolts"
do = "pattern"
steps = ["Bolt"]
around = "z"
count = 4

[[step]]
name = "Rib"
do = "extrude"
on = "front"
lift = "-28 mm"
by = "4 mm"
shape = [{ points = [["-20 mm", "thick - 1 mm"], ["20 mm", "thick - 1 mm"], ["0", "20 mm"]] }]

[[step]]
name = "Rim"
do = "chamfer"
by = "0.5 mm"
edges = ["Bore.bore & Plate.top"]
```

| `do` | What else it takes |
|---|---|
| `extrude`, `cut` | `on`, `lift`, `by`, or for a cut `through = true`, `both = true` for both sides, `draft` in degrees, and `shape` or `sketch` |
| `revolve`, `revolved cut` | `on`, `lift`, `around = "x"` or `"y"` of the drawing, `angle`, and `shape` or `sketch` |
| `holes` | `on`, `at = [["x", "y"], ...]`, `size = "M4"` or a width, `fit = "close"`, `"normal"` or `"thread"`, `depth`, `head = "cap"` or `"flat"` |
| `fillet`, `chamfer` | `edges = ["Plate.side 1 & Plate.top"]`, or one face for all its edges, and `by` |
| `shell` | `wall`, `open = ["Plate.top"]` |
| `pattern` | `steps`, `count` with the first one, and `along = ["10 mm", "0", "0"]`, or `around = "z"` with `angle` |
| `mirror` | `across = "x"`, `"y"` or `"z"` |

Every step can have `off = true`: it is left out and kept. `lift` moves a drawing off its place, the way that place looks. A `shape` is `rect`, `circle` (its width), `slot`, `polygon` or `points`, with `at`, `turn`, `corner` and `hole = true`. The faces of an extrusion are `top`, `bottom` and one for each side: `side 1` and so on for a shape, the name of the line for a sketch. An unknown word is refused with the list of those that are known.

**`hole`** in a sketch, as in `hole bore`, says that this outline is a hole in another one. Statics writes it by itself. It changes nothing in the shape, but when a value makes the bore larger than its hub, it can tell that a hole is none any more. If that is what you want, delete the line.

**`rules = 2`** at the top of a file says which meaning its steps have. Faults were repaired on 16 December 2026, and a part drawn before can come out different where it met one of them:

- The floor of a cut faced into the part, so a bore or a boss drawn on it went the wrong way, and its y was turned round.
- A cut through all from a face began 1 mm in front of its plane, and cut that much into a wall on the same face. With an offset it was 1 mm too deep, with a draft too wide.
- The plane of a drafted side did not lie on that side.
- The flat ends of a revolve had the name of the wall beside them. A fillet or chamfer at that name has fewer edges now.

A file without this line says so at each step that comes out different. Check the part, and save it in the window, or write the line yourself. `statics sketch` writes it only when nothing in the file can be different, and leaves it out when in doubt.

Values can stand in any order. Values that depend on each other in a circle are refused, with their names.

Files and commands with the words of earlier versions still work: `pull`, `turn`, `turned cut`, `round`, `bevel`, `hollow`, `repeat`, and in a sketch `level`, `upright`, `on`, `same`, `square`, `touch`, `middle`, `mirror`, `across`, `up`, `help`. When Statics saves such a file it writes the new words, and the names of the steps stay. Git shows that once. A Statics from before this change cannot open the file then.

## Keys
| Key | Does |
|---|---|
| Ctrl+O | Open part… |
| Ctrl+S | Save the part, its drawing or the calculation sheet |
| Ctrl+E | Save report…, or on the Drawing page Save PDF… |
| Ctrl+Shift+O | Compare with older version… |
| Ctrl+Alt+S | Versions of this project… |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+1 to Ctrl+9 | Inspect part, Draw a part, Calculations, Standard parts, Compare BOMs, Check part, Drawing, Stress, Assembly |
| Up, Down | On the Drawing page: the next face, hole or round |
| 1 to 7 | Corner, front, right, top, back, left, bottom view |
| F | Zoom to fit |
| X | Section view |
| Ctrl+, | Settings |

On a Mac, Cmd takes the place of Ctrl. [All settings and keys](settings.md).

## How it was checked
- **STEP files:** 40 public ones, mostly the test parts of the US standards institute NIST, against the program OpenCASCADE. 38 could be read. The volume of every solid agrees within 0.1 %. In two large assemblies of 60 and 211 parts some bodies have small gaps, and the page says how many.
- **Sketches:** shapes with a known answer, and 1000 random sketches against a second solver made with NumPy: the same degrees of freedom, every constraint within 0.000001 mm, the same positions where fully constrained. 500 sets of conflicting constraints, where the ones that are named really conflict. 500 changes of one dimension: where fully constrained, each ended where 400 small steps end. `tools/check/sketch.py` does it again. **Not solved yet:** of twelve such runs, three had one or two sketches each that Statics refused although a solution exists. It says so and changes nothing.
- **Parts of nineteen public files, from eighteen makers:** 18 were read and 1 was refused, with its reason. 14 got a calculation sheet from start to end. Eight volumes agree with a calculation by hand within 0.09 %, and 24 diameters that stand in the files are all told.
- **Drawing:** the geometry engine is solidcore, from the free CAD program SolidCraft. Twenty usual jobs were tried, and what came out was read by OpenCASCADE with the same volume.
- **Calculations:** each against an answer worked out by hand, step by step. The seven of the calculation sheet also against examples that were published with their results, and against a second program that goes another way.

Statics compares values with limits. Whether the part is acceptable is your decision.
