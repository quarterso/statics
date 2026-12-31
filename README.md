# Statics

Statics is a desktop app for mechanical parts, written in Rust. It draws parts in steps, opens STEP, STL, OBJ and 3MF files, measures and compares them, does hand calculations with units, and keeps check sheets and parts lists. It also has a command line, `statics`. It has no full sketcher and no assembly design like a large CAD program. It needs no account.

## How far it is

From our own list of the daily and weekly jobs of this field, as of 14 to 16 December 2026. "Works" means done from start to end in the app and checked by a test, a second program or by hand. It does not mean an engineer has used it. Later changes are not all in this list, and some were never run.

**Works:** first hand sums for beam, plate, shaft and bolt (textbook values); opening STEP parts (40 public files compared with OpenCASCADE, volumes within 0.1 %); measuring and cutting; building a part with steps and named sizes; STL and STEP for printing; comparing two versions and two parts lists; bolted joints.

**Partly:** sketches (no constraints); standard parts; part numbers; materials (16 of them); drawings with three views (never run when the list was made); shaft and bearing sums; calculation reports.

**Not there:** assemblies with joints, marking up a drawing, editing an imported part, clash checks, sheet metal, fits, stress analysis of a part, heat.

## What is not proven

- **This is pre-release software, built with Claude Code.** No engineer outside the project is known to have used it for real work. Do not rely on an answer without your own check.
- This copy was built and its tests were run on 30 December 2026 on Ubuntu under Windows (WSL). It has not been tried by a person on Windows or macOS, and the ten minute try below has not been run on it.
- Some tests need files that are not in this repository. They were removed, and other tests may fail for the same reason.

The app answers PASS, FAIL or Not checked. Something that is missing or cannot be read is meant to show as Not checked, never as a pass. If you see otherwise, that is a bug. What it never checks is in [docs/guide/statics-limits.md](docs/guide/statics-limits.md).

## Install

Downloads are under [Releases](../../releases). If there are none yet, build the app as shown below.

| System | File | Steps |
|---|---|---|
| Windows 10 or 11, 64 bit | `Statics-VERSION-windows-x64.exe` | Run it. It installs for you only and needs no administrator |
| The same, without installing | `Statics-VERSION-windows-x64.zip` | Unpack it and open `Statics\Statics.exe`. Keep the folder together |
| macOS 12 or newer | `Statics-VERSION-macos-arm64.dmg` for Apple Silicon, `-macos-x64.dmg` for Intel | Open it and drag Statics to Applications |
| Linux, 64 bit, glibc 2.35 or newer | `Statics-VERSION-linux-x64.tar.gz` | Unpack it and start `Statics/Statics`. `./add-to-menu.sh` in that folder adds it to your menu. You need a Vulkan driver |

**The builds are not signed.** Windows and macOS cannot tell who made them, and they warn you:

- **Windows** shows "Windows protected your PC" (SmartScreen). Choose **More info**, then **Run anyway**.
- **macOS** says that Apple could not verify the app (Gatekeeper). Close the message with **Done**. Open **System Settings**, **Privacy & Security**, scroll down, and choose **Open Anyway** beside Statics. You do this once for each version.

That allows this one app. Leave SmartScreen and Gatekeeper switched on. Take the file only from the Releases page of this repository, and compare it with `SHA256SUMS` there: `Get-FileHash FILE` on Windows, `shasum -a 256 FILE` on macOS, `sha256sum FILE` on Linux. If you see a different warning, or a virus scanner removes the file, do not go around it: open an issue.

## Build

You need Git and [rustup](https://rustup.rs). The system packages for Linux, Windows and macOS are in [BUILD.md](BUILD.md).

    cargo app

This is short for a release build of the window and the command line. Do not add `--locked`: the lock file was trimmed from a larger workspace, and Cargo drops what is not needed on the first build. The versions that stay do not change.

## Try it in ten minutes

After the build, start `target/release/statics-app`.

1. On the start page click **Try the worked example**. A check sheet for the arm of a small crane opens on the check that failed, the deflection.
2. Set the height **h** to `60 mm`. The deflection passes.
3. Press **Ctrl+E** (`Cmd+E` on a Mac) to save the report. It still lists what was not checked.

## More

The guide starts at [docs/guide](docs/guide/README.md). To send a change, read [CONTRIBUTING.md](CONTRIBUTING.md). The licence is Apache 2.0, in [LICENSE](LICENSE), with [NOTICE](NOTICE).
