# Changelog

## 0.3.1 (2027-01-01)

Early work. Tested automatically on Linux. No person has tried these on Windows or macOS, and the builds are not signed.

Version 0.3.0 was never released. This is that version with these faults mended:

- An assembly that is not worked out yet, or was stopped, no longer shows a Pass from before.
- A clash check shows no answer when its parts changed meanwhile, and a stress result goes old when the file of its part is written again.
- An angle of 0 or 180 degrees between two faces takes away two turns, not one.
- An assembly is not written over the STEP file of one of its own parts.
- A part that is still being added is not saved without its name and place.

New since 0.2.0:

- Assemblies: put parts together with mates, with a parts list, mass, a clash check and one STEP file.
- Smaller programs. The Linux download is a .tar.xz file.

## 0.1.9 

The first source release. Early work.
