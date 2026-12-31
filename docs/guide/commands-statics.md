# Statics: every command

The command line of Statics, as the program itself lists it. Type `statics help` to print it, or `statics check --help` for one command only. A wrong or a missing word is answered with one line that says what is wrong and the usage of that command.

In a plain folder on Windows it is `Statics\cli\statics.exe`; after an installer it is `%LOCALAPPDATA%\Programs\Quarter\Statics\cli\statics.exe`. On a Mac it is `Statics.app/Contents/MacOS/cli/statics`, and on Linux `Statics/cli/statics`. Nothing is added to your PATH: name the whole path. `statics-part`, which makes a drawn part without a window, is beside the app: `Statics\statics-part.exe` on Windows, `Statics.app/Contents/MacOS/statics-part` on a Mac, and `Statics/statics-part` on Linux.

Exit codes: 0 passed or the same, 1 different or failed, 2 refused or could not run, 3 a limit failed, 5 something was not checked. Where a line in the list gives others, that line counts.

## New on 24 December 2026

These have not been through a full test run yet. Check their answers by hand, and [report what is wrong](report.md).

`advise`, `agree`, `assembly`, `assembly-modes`, `assembly-review`, `at-temperature`, `bevel`, `board-fit`, `bond`, `branch`, `burst`, `cabin`, `cfd-check`, `coating`, `composite-basis`, `cooling`, `crack-field`, `crash-loads`, `cutout`, `datums`, `designs`, `diagonal`, `distortion`, `drawing`, `export-mark`, `fe`, `first-article`, `flight-bolt`, `flutter-screen`, `frame`, `general-tolerance`, `geometric`, `ground-loads`, `hardness`, `heat-map`, `heat-solve`, `hole-fatigue`, `inertia`, `inspection-plan`, `insulation`, `internal-loads`, `joggle`, `knockdown`, `kt`, `launch-loads`, `layup`, `machining`, `mill-certificate`, `mould`, `notes`, `panel`, `part-drawing`, `pattern`, `pick`, `picture`, `problem`, `process`, `proposal`, `prying`, `rerun`, `residual`, `rivets`, `service-plan`, `shaft-details`, `solid-stress`, `splice`, `step-clean`, `step-edit`, `stress-report`, `test-procedure`, `thermal-statement`, `ties`, `title-block`, `topology`, `transmission`, `wfd`, `worm`

## The list

```text
  statics bom A.csv B.csv [--sum-duplicates] [--format json|text]
  statics step A.step B.step [--format json|text]
  statics step-info FILE.step
  statics look PART
  statics sketch FILE.part STEP ["COMMAND" ...] [--format text]
  statics check SHEET.check [--to PAGE.html|TABLE.xlsx]... [--keep-sizes] [--json]
  statics again OLD.check NEW.check [--json]
  statics fit SIZE [HOLE/SHAFT] [--least CLEARANCE] [--most CLEARANCE] [--json]
  statics bearing --list BEARINGS.csv --radial N --axial N --speed RPM --life HOURS [--static FACTOR] [--bore MM] [--to SHEET.check] [--json]
  statics review FILE.review [--json]   statics review new FILE.review
  statics formula FILE.formula [--json]
  statics section FILE.section [--json]
  statics rainflow HISTORY.csv [--residue half|full] [--column NAME|N] [--whole] [--json]
  statics life CURVE.sn HISTORY.csv|--table BLOCKS.csv --mean goodman|gerber|morrow|swt|none --scatter J (--unit MPa | --factor F) [--blocks B] [--column NAME|N] [--whole] [--json]
  statics margins TABLE.csv [--cases a,b,c] [--json]
  statics temps EXPORT --margin "10 K" (--limits LIMITS.csv | --limit "125 C" | --limit "NAME=125 C" ...) [--unit U] [--rows N] [--json]
  statics thermal FILE.thermal [--json]
  statics heatsink SINKS.csv --power "20 W" --ambient "40 C" --limit "125 C" --other "1.5 K/W" --airflow "2 m/s" [--rows N] [--json]
  statics random SPECTRUM.csv --fn HZ --q Q --stress-per-g S --allowable A [--json]
  statics disc FILE.disc [--json]
  statics laminate FILE.laminate [--json]
  statics crack FILE.crack [--json]
  statics plate FILE.plate [--json]
  statics lug FILE.lug [--json]
  statics rotor FILE.rotor [--json]
  statics bending FILE.section --mx M --my M --tension-limit S --compression-limit S [--json]
  statics basis COUPONS.csv [--unit U] [--min-coupons N] [--min-batches N] [--require-b X] [--require-a X] [--json]
  statics envelope CASES.csv --limits LIMITS.csv [--unit U] [--cases a,b,c] [--json]
  statics tolerance SIZES.csv (--min "0.05 mm" | --max "1 mm") [--unit U] [--cpk-target X] [--yield-target PERCENT] [--sigma-target Z] [--simulate N] [--seed S] [--json]
  statics weibull DATA.csv [--unit U] [--min-failures N] [--confidence P] [--life P] [--require-life X] [--json]
  statics operating FILE.duty [--json]
  statics natural FILE.natural [--json]
  statics oring FILE.oring [--json]
  statics materials TABLE.csv --shape tie|beam|plate --limited-by stiffness|strength [--min-strength S] [--min-stiffness S] [--max-density S] [--max-cost X] [--cost-unit U] [--json]
  statics gear FILE.gear [--json]
  statics balance PARTS.csv [--mass-unit kg] [--length-unit mm] [--case NAME] [--json]
  statics mass ASSEMBLY.step [--densities DENSITIES.csv] [--json]
  statics cg CASES.csv --envelope ENVELOPE.csv [--weight-unit kg] [--arm-unit mm] [--source cases|parts] [--axis x|y|z] [--way a,b,c] [--steps N] [--json]
  statics growth ESTIMATES.csv --growth "estimated=10 percent,calculated=5 percent,weighed=1 percent" --target "1500 kg" --reserve "20 kg" [--mass-unit kg] [--json]
  statics comply MATRIX.csv --requirements REQUIREMENTS.csv --reports FOLDER [--json]
  statics requirements REQUIREMENTS.csv [--json]
  statics vn FILE.vn [--points POINTS.csv] [--svg DRAWING.svg] [--json]
  statics separate MODES.csv --excitation EXCITATION.csv --separation "15 percent" --complete-to "2000 Hz" [--json]
  statics airflow --power "60 W" --rise "10 K" (--density "1.2 kg/m3" | --altitude "1500 m") [--cp "1005 J/kg/K"] [--flow "0.005 m3/s" | --fan FAN.csv --system "50 Pa at 40 m3/h"] [--json]
  statics gap TABLE.csv --tolerance "5 percent" [--rows N] [--json]
  statics surface --area "0.2 m2" --power "30 W" --ambient "25 C" --limit "60 C" --emissivity 0.85 --surroundings "25 C" (--h "10 W/m2/K" | --plate-height "0.4 m" --air "k=0.0265 W/m/K; nu=17e-6 m2/s; pr=0.71; at=40 C") [--json]
  statics quotes SCOPE.csv QUOTE.csv [QUOTE.csv ...] --quantities 10,100,1000 [--currency EUR] [--rates RATES.csv] [--max-lead-days N] [--json]
  statics shear FILE.shear [--json]
  statics factors PARTS.csv --factors FACTORS.csv --class NAME [--json]
  statics allowable TABLE.csv --material M --temper T --form F --thickness "20 mm" --grain L --property Ftu --path single|redundant [--applied "300 MPa" --factor 1.5] [--json]
  statics wing FILE.wing [--json]
  statics blade FILE.blade [--json]
  statics lcf FILE.lcf [--json]
  statics thermstress FILE.thermstress [--json]
  statics joint FILE.joint [--json]
  statics testreport RESULTS.csv --limits LIMITS.csv --prototype NAME --date D --by NAME [--json]
  statics testplan PLAN.csv [--results RESULTS.csv] [--json]
  statics fmea TABLE.csv --rpn N --severity N [--json]
  statics weighed PARTS.csv --weighed WEIGHED.csv [--tolerance "5 percent"] [--to NEW.csv] [--json]
  statics cylinder FILE.cylinder [--json]
  statics creep FILE.creep [--json]
  statics sandwich FILE.sandwich [--json]
  statics divergence FILE.divergence [--json]
  statics campbell FILE.campbell [--svg DRAWING.svg] [--json]
  statics edge-rules FILE.edges [--json]
  statics spectrum FILE.spectrum [--json]
  statics safelife FILE.safelife [--json]
  statics modes-compare PREDICTED.csv --test TESTED.csv --frequency "5 percent" --mac 0.9 [--json]
  statics flat FILE.flat [--dxf OUT.dxf] [--json]
  statics linkage FILE.linkage [--json]
  statics route FILE.route [--json]
  statics dimensions FILE.dims [--json]
  statics fit-for SIZE FUNCTION [--least MM] [--most MM] [--json]
  statics tolcost FILE.tolcost [--json]
  statics adhesive FILE.adhesive [--json]
  statics mesh quality FILE.inp [--max-aspect N] [--min-jacobian N] | mesh converge FILE.converge [--json]
  statics versions save|list|changes|back|verify FOLDER ...
  statics find FOLDER PARTNUMBER [--json]
  statics release new|check-off|approve|reject|status|new-key FILE.release ...
  statics bom-convert SOURCE.csv --like HEADER.csv --to OUT.csv [--map T=S] [--fixed T=TEXT] [--drop S]
  statics clash ASSEMBLY.step [--json]
  statics within MODEL.step|stl --envelope "X; Y; Z" [--corner "X; Y; Z"] [--stl-unit mm|in] [--json]
  statics footprint BOM.csv --factors FACTORS.csv [--power P --hours N --grid G] [--limit KG] [--json]
  statics flight-bolt FILE.flightbolt [--json]
  statics prying FILE.prying [--json]
  statics shaft-details FILE.shaftdetails [--json]
  statics kt FILE.kt [--json]
  statics bevel FILE.bevel [--json]
  statics worm FILE.worm [--json]
  statics panel FILE.panel [--json]
  statics cabin FILE.cabin [--json]
  statics hole-fatigue FILE.holefatigue [--json]
  statics knockdown FILE.knockdown [--json]
  statics inertia ITEMS.csv --products integral|tensor [--ixx-min I] [--ixx-max I] [--iyy-min I] [--iyy-max I] [--izz-min I] [--izz-max I] [--json]
  statics residual FILE.residual [--json]
  statics crash-loads FILE.crash [--json]
  statics launch-loads FILE.launch [--json]
  statics insulation FILE.insulation [--json]
  statics flutter-screen FILE.flutter [--json]
  statics rivets LOADS.csv --table TABLE.csv --basis A|B|S --ultimate F --yield F --fitting F [--json]
  statics ties TIES.csv --register REGISTER.csv [--json]
  statics rerun COMMAND OLD NEW [--json]
  statics problem FILE.problem [--json]
  statics wfd FILE.wfd [--json]
  statics composite-basis COUPONS.csv --environments "cold dry, hot wet" --states "open hole, impact" [--basis A|B] [--min-coupons N] [--min-batches N] [--applied "compression=100 MPa" --factor F] [--json]
  statics layup FILE.layup [--json]
  statics general-tolerance DIMS.csv [--shop f|m|c|v] [--class f|m|c|v] [--json]
  statics pattern FILE.pattern [--json]
  statics capability MEASURED.csv --cpk N [--guide GUIDE.csv --process NAME] [--json]

  statics assembly-review PARTS.csv [--min-index "30 percent"] [--json]
  statics process PROCESSES.csv --quantity N --material M --wall "2 mm" --size "120 mm" --tolerance "0.1 mm" [--json]
  statics coating FILE.coating [--json]
  statics mill-certificate FILE.mill [--json]
  statics notes FILE.notes [--json]
  statics hardness --from "40 HRC" [--doubt "10 percent" --least-strength "1100 MPa" --most-strength "1400 MPa"] | --tempered "600 C" --for "1 h" (--now-for "2 h" | --now-at "620 C") [--json]
  statics geometric FILE.geometric [--json]
  statics datums FILE.datums [--json]
  statics drawing FILE.pdf [--must "WORDS + WORDS"] [--expect "ASME Y14.5-2018 + third angle"] | --mark "TEXT" --page N --box "X Y X Y" --by NAME | --done ID --by NAME [--json]
  statics agree DRAWING.pdf MODEL.step PARTS.csv [--json]
  statics pick "m6 socket" [--grip "10 mm"] [--suppliers LIST.csv] [--json]
  statics step-edit IN.step --hole "X Y Z" --diameter "8 mm" --to OUT.step | --face "0 0 1" --at "10 mm" --by "5 mm" --to OUT.step
  statics step-clean IN.step [--unit mm|cm|m|in] [--sew "0.01 mm"] [--to OUT.step]
  statics picture MODEL --to OUT.png [--view V | --turn DEG --tilt DEG] [--size "1200 800"] [--high "100 mm"] [--hide "A + B"] [--only "C"] [--section "x 10 mm"] [--explode 1.5] [--spin 24] [--edges no] [--json]
  statics mould PART --pull "0 0 1" --draft "1 deg" --wall "1.5 mm to 3 mm" [--rib "find 4" | --rib "1.2 mm high 8 mm"]... [--rib-rule "0.6 thick 3 high" --nominal "2.5 mm"] [--json]
  statics machining PART --tool "6 mm" --reach 4 --hole-depth 5 --wall "1 mm" [--setups 2] [--json]
  statics title-block FILE.title [--json]
  statics part-drawing PART.step --title FILE.title [--callouts FILE.callouts] --to OUT.svg|OUT.dxf|OUT.pdf [--to ...] [--json]
  statics fe FILE.fe [--json]
  statics part-stress FILE.partstress [--report OUT.html] [--json]
  statics topology FILE.topology [--svg OUT.svg] [--json]
  statics frame FILE.frame [--json]
  statics assembly FILE.assembly [--to OUT.stl] [--json]
  statics transmission FILE.transmission [--json]
  statics cooling FILE.cooling [--json]
  statics branch new FOLDER BRANCH | status BRANCH FOLDER | merge BRANCH FOLDER --who NAME [--json]
  statics threads [metric|UNC|UNF|NAME] [--grades] [--json]

  statics diagonal FILE.diagonal [--json]
  statics burst FILE.burst [--json]
  statics ground-loads FILE.ground [--json]
  statics splice FILE.splice [--json]
  statics bond FILE.bond [--json]
  statics internal-loads FILE.frame [--json]
  statics assembly-modes FILE.frame [--json]
  statics distortion FILE.frame [--json]
  statics cutout FILE.cutout [--json]
  statics joggle FILE.joggle [--json]
  statics solid-stress FILE.solid [--json]
  statics crack-field FILE.solid [--json]
  statics heat-solve FILE.heat [--json]
  statics heat-map MODEL.step --field FIELD.csv --svg OUT.svg [--limit "90 C"] [--stl-unit mm|in] [--json]
  statics cfd-check FILE.cfd [--json]
  statics thermal-statement FILE.statement [--to OUT.html] [--json]
  statics stress-report FILE.report [--to OUT.html] [--json]
  statics at-temperature COMMAND FILE --properties TABLE.csv --temperature "120 C" [--exposure "1000 h"] [--fixed "line, line"] [--json]
  statics export-mark FILE.marking [--to FOLDER] [--json]
  statics proposal FILE.proposal [--to OUT.html] [--json]
  statics test-procedure FILE.procedure [--to OUT.html] [--json]
  statics service-plan FILE.service [--to OUT.html] [--json]
  statics first-article FILE.fai [--to FOLDER] [--json]
  statics inspection-plan FILE.inspection [--to PLAN.csv] [--json]
  statics board-fit FILE.boardfit [--outline OUT.dxf] [--json]

statics sketch FILE.part STEP ["COMMAND" ...] [--format text]
With no command it says what is there, the degrees of freedom, and conflicting constraints.
Every command stands in quotes of its own. All of one call are done, or none.

the step
  new [cut] [on PLACE] [by SIZE|through] [lift SIZE]   first of all: makes the step, and the file if there is none.
                                  PLACE is ground, front, right, or a flat face such as Plate.top
  by SIZE   by through   lift SIZE   lift none          its height or depth, and how far it lies off its place
  value NAME = SIZE   delete value NAME                 a name for a size, to use in every size of the part
what is drawn
  add point NAME X Y              origin is there already, at 0, 0
  add line NAME FROM TO           FROM and TO are points
  add circle NAME MIDDLE RADIUS   MIDDLE is a point, RADIUS a number as drawn
  add arc NAME MIDDLE FROM TO     goes counter-clockwise from FROM to TO. The answer says how many degrees
  construction NAME               a construction line or circle, not an edge of the part. normal NAME undoes it
constraints, with add
  horizontal, vertical            LINE, or POINT POINT
  coincident                      POINT POINT, or POINT LINE|CIRCLE
  midpoint POINT LINE             symmetric POINT POINT LINE
  equal, parallel, perpendicular  LINE LINE; equal also CIRCLE CIRCLE
  tangent LINE CIRCLE             or CIRCLE CIRCLE. An arc counts as a circle
dimensions, with add, and with set to change them
  distance LINE = SIZE            or POINT POINT, or POINT LINE
  horizontal distance, vertical distance    LINE = SIZE, or POINT POINT = SIZE
  radius CIRCLE = SIZE            angle LINE LINE = DEGREES
to change
  move POINT X Y   move CIRCLE RADIUS   set distance l1 = wide / 2   delete NAME   delete distance l1

A SIZE is a number of mm, a sum, or has a unit or names in it: 40, 1/4 in, wide / 2 - 3 mm.
Exit codes: 0 solved, 1 not solved, 2 a command was refused and nothing was written.
Words of earlier versions are still read: level, upright, on, same, square, touch, middle, mirror, across, up, help, edge.
The whole file, with every kind of step, is explained in docs/guide/statics.md.
```

## Also there, and not in the list the program prints

```text
statics advise COMMAND FILE --change "LINE" [--change "LINE" ...] [--within 3] [--json]
statics designs COMMAND A B [C ...] [--value NAME --goal least|most] [--json]
statics belt FILE [--json]
statics body FILE [--json]
statics bolt-fatigue FILE [--json]
statics bom-from ASSEMBLY.step [--densities D.csv] [--prices P.csv] [--to BOM.csv] [--json]
statics change REQUEST.change --bom PRODUCT.csv [--bom ...] [--redline OLD.csv NEW.csv] [--to NOTICE.txt] [--json]
statics cost FILE [--json]
statics drive FILE [--json]
statics ebom-mbom EBOM.csv MBOM.csv [--json]
statics gdt FILE [--json]
statics journal FILE [--json]
statics loop FILE [--json]
statics print PART.stl --build "220 220 250 mm" --overhang 45 [--wall "1.2 mm"] [--json]
statics rfq FILE.rfq --to FOLDER [--json]
```

Back to [Statics: how to](statics.md) and [getting started](start-statics.md).

## A history from a logger

`statics life` and `statics rainflow` read one column of values in time order. A heading and a column of time may stand beside it, as a logger writes them. The last line says that the file is whole. Add it yourself:

```text
time (s),load
0,-2
1,1
2,-3
3,5
4,-1
end of the history
```

Without the closing line, a file that was cut off looks like a whole one. The cycles are then counted, but the damage is only a floor ("at least"), and the life is given as "at most". The answer is Not checked, and the exit code is 5:

```
Not checked: The history has no closing line, so it cannot be determined whether the file was cut off. If the file is whole, add the line "end of the history" at its end, or use --whole.
```

- With `--whole` you state that the file is whole. The answer and its JSON (`stated_whole`) report that.
- The column is found by its name, with or without its unit: `Stress (MPa)`, or `--column stress`. `life` refuses a file whose heading gives a different unit than `--unit`.
- Write the numbers with a decimal point.
- `life` still says FAIL when the cycles in the file already do too much damage. The life is then given as "at most".
- A last line without a line end is not counted, because its number may be cut. With `--whole` it is counted.
- `statics life --help` prints an example of the curve file and of the history.

## A load history with its peaks cut off

`statics life` and `statics rainflow` read a recorded history. (New, UNTESTED: that twice is enough.) A gauge or an amplifier at the end of its range writes the same value until the load comes back. The real peaks are then not in the file, and the high ones do the most damage. When the highest or the lowest value is held flat like that at least twice, the answer is Not checked and the exit code is 5:

```
Not checked: The highest value, 160, is held flat 12 times, the first time from line 514 on, at time 25.60. A gauge or an amplifier at the end of its range reads like that. ...
```

- Record the load again with a larger range. When the load was really held at that value, leave the repeats out of the file: a load that stays makes no cycle.
- `life` still says FAIL when the cycles in the file are already too much.
- A program that comes to its hold in a straight ramp or slows down before it, a load that goes in steps, also with many levels that are held, a square wave and a slow record with rounded values are judged as before.
- A lowest or highest value of 0 is named under "Look at this" and changes no answer, because a part without a load rests at 0.
- One single flat peak is not found, and neither is a cut of very little. Compare the largest value of the file with the range of your gauge.

## Three files, written out

`statics tolerance --help`, `statics mill-certificate --help` and `statics first-article --help` print these examples. If a file is refused, the answer lists the missing lines and the errors that it found, all at once.

**A tolerance stack**, `statics tolerance SIZES.csv --min "0.5 mm" --max "1.5 mm"`:

```text
name,nominal (mm),plus (mm),minus (mm),direction
housing,30,0.10,0.10,adds
shoulder,12,0.05,0.05,subtracts
bearing,17,0,0.12,subtracts
end of the sizes
```

That is all a worst case needs: the gap is 0.85 to 1.27 mm. For a yield, a Cpk or a sigma level add the columns `distribution`, `sigma (mm)` and `mean (mm)`. Only `normal` needs a sigma. A target without a distribution stays Not checked. The answer lists which size contributes most, by its share of the worst case and of the variance. This table has no temperatures: a stack that gets warm or cold goes in a check sheet, as in `samples/stack-temperature.check`.

**A mill certificate**, `statics mill-certificate FILE.mill`. The lines `order` are your limits. The lines `certificate` are the values on the paper:

```text
statics mill certificate 1
ordered grade = S355J2
certificate grade = S355J2
ordered document = 3.1
certificate document = 3.1
heat on the certificate = 48213
heat on the piece = 48213
order = C: at most 0.20 %
order = yield strength: at least 355 MPa
order = elongation: 22 % to 35 %
certificate = C: 0.17 %
certificate = yield strength: 379 MPa
certificate = elongation: 26 %
end of the certificate
```

**A first article**, `statics first-article FILE.fai`. The drawing is a text DXF or a PDF. A PDF also needs `drawing unit = mm`:

```text
statics first article 1
part number = 4711-20
part name = plate
revision = C
serial number = 001
report number = FAI-9
drawing = plate.dxf
note layer = NOTES
general length = 0.2 mm
general angle = 0.5 deg
material = 7075-T6: certificate C-88
process = anodise: specification A-1, by Shop 3, certificate C-90
results = plate-results.csv
signed = Ann Poe, 2026-12-20
end of the first article
```

The table of results. The numbers are those of the balloons:

```text
number,value,unit,instrument,nonconformance
1,50.03,mm,caliper 7,
2,6.61,mm,pins,
end of the results
```

Run it once without the line `results`: it lists every requirement with its number.
