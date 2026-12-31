# Statics: getting started

> Downloads, when there are any, are under Releases. How to install one is under Install in the [README](../../README.md). To build the app yourself, see [BUILD.md](../../BUILD.md).

Statics is the app for mechanical parts: open a part, set the load and the material, and check that it holds.

## Install: a plain folder
Nothing is installed and no administrator is needed. To remove Statics, delete the folder. If you added it to the Start menu of Windows, delete that entry too: right-click it, **Open file location**. Your settings stay, [see where](settings.md#files). You need no account.

| System | Steps | The warning, because nothing is signed yet |
|---|---|---|
| Windows 10 or 11, 64 bit | Right-click the zip, **Properties**, tick **Unblock** if it is there. Unpack. Open `Statics\Statics.exe` | "Windows protected your PC": **More info**, **Run anyway** |
| macOS 12 or newer | Open the `.dmg`, drag the app to Applications. Open `Statics.app` | macOS says it cannot check the app: **System Settings**, **Privacy & Security**, **Open Anyway** |
| Linux with a desktop | Unpack. In a terminal: `chmod +x Statics/Statics`, then `./Statics/Statics` | None |

Run only what you got from us. Check it first with `SHA256SUMS` from the same page ([how](start.md#check-the-download)).

## Your first task
1. On the start page click **Try the worked example**. A check sheet for the arm of a small crane opens on the check that failed, the deflection.
2. Set the height **h** to `60 mm`. The deflection passes.
3. Press **Ctrl+E** (`Cmd+E` on a Mac) to save the report. It still lists what was not checked.

## The whole job, on a bracket (UNTESTED)
1. On the start page click **Check the example bracket**. A bracket opens from its STEP file. Nothing is checked yet.
2. Under **Inputs**, enter `1500 N` as **Total load**.
3. Click **Part and material**, then **Select a structural steel**, then **Steel S235, up to 16 mm thick**. The safety factor is 1.54 and the limit is 2: FAIL.
4. Select **Steel S355, up to 16 mm thick** instead. The safety factor is 2.33: PASS.
5. Press **Save report…**, then **Open the last report**. Each formula stands there with its values, and each calculation with its sources. The screws in the wall stay Not checked, so the sheet as a whole does not pass.

Then do the same with a part of your own: **Check**, **Open part or sheet…**.

## Next
[Statics: how to](statics.md) · [what it never checks](statics-limits.md) · [every command](commands-statics.md)

An answer looks wrong? [Tell us](report.md). Every check says PASS, FAIL or Not checked, and Not checked is never a pass.
