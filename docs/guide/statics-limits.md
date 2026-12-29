# Statics: what it never checks

A PASS from Statics is about the lines you wrote and the files you gave it. It is not a sign-off.

- That your loads, dimensions and material values are right. The dimensions you enter in a check sheet are not compared with the part. Only a length longer than the whole part is reported, and not in a bolted joint, a bearing or a tolerance stack.
- Yielding, contact or buckling by finite elements. `fe` and `solid-stress` are linear and elastic, with small movements. A check sheet uses hand formulas, not finite elements.
- The tolerances of what you type into a check sheet. Enter the worst case yourself. Its tolerance stack is there to find it.
- Your notch factors. Statics does not read a shoulder or a keyway from your part. `kt` works a factor from what you type.
- More than one material for the part of a check sheet. Some calculations take the values of a second one, such as thermal expansion.
- In a check sheet, fatigue of metals other than steel, or for a limited life. `life`, `lcf` and `hole-fatigue` are commands of their own.
- The strength of a hole in a plate, in a check sheet. `lug`, `rivets` and `joint` are commands of their own. The one exception is a bolted joint that slips: with **If the joint slips** set to **Work it out**, bolt shear, tension and shear together, and bearing and tear-out at the hole are worked out. The formula for the hole is from AISC 360, section J3.10, from memory, and no person has compared it with the book yet. Block shear, the net section of the plates and bending of the bolts are not included.
- In a bolted joint, a second row of bolts behind the first on the same side of the wall. The sheet asks which way the wall runs. It cannot see whether your answer is right.
- Slip of a press fit whose shaft is above yield under its torque and force. The pressure that holds the fit is calculated for elastic parts only. Slip and contact pressure are Not checked then, and a value that does not meet its limit still fails.
- The strength of welds other than two parallel fillet welds.
- Every record that a gauge cut off. `life` and `rainflow` find a highest or lowest value that is held flat again and again. They do not find one single cut peak, a cut of very little, or a channel that is cut at 0: the last one is named under "Look at this". Compare the largest value of the file with the range of your gauge.
- Whether a wall of a drawn part is thick enough, unless you say how thick: `mould`, `machining` and `print` hold the thinnest wall against your number. On its own, a drawn part warns only of walls under 0.01 mm.
- The unit of an STL or OBJ file. `within`, `heat-map` and `heat-solve` ask you for it. Elsewhere millimeters are assumed.

What it could not decide is shown as Not checked, never as a pass. More in [Statics: how to](statics.md).
