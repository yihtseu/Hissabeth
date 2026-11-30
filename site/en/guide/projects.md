# Projects and exchange

## Native project

Native Hissabeth JSON is the only format that preserves the entire project: the
sequential prescription, fields and wavelengths, custom glasses, configurations, the
bench and its catalog references.

`project_save_as` writes native JSON and links future saves to that file. Relative paths
resolve inside the workspace projects directory. `project_list` lists the active file,
saved projects and recent paths.

## Import and export

`project_import` replaces the current prescription from native or Geopter project text.
`project_export` returns native or Geopter JSON text. Use `project_open` for a file on
disk and `project_save_as` for a new linked project.

## ZMX

ZMX exchange covers a documented subset of Zemax OpticStudio sequential files:

- `UNIT MM`.
- STANDARD, EVENASPH, ODDASPHE, TOROIDAL and ZERNFRIN profiles.
- Circular CLAP apertures.
- Catalog, MODEL and MIRROR glasses.
- FLD, WAVM, ENPD, FNUM and OBNA.
- Symmetric VCX/VCY vignetting.
- TEM and PRES.

Constructs that would change the optical model but have no native representation produce
explicit errors. They are never silently dropped. The bench does not exist in ZMX, so
export and re-import through ZMX only the sequential part.

## Units and conventions

Sequential distances are millimetres, wavelengths are nanometres, and tilts are degrees.
The bench uses table millimetres and rotations in degrees. The tool schemas state the
units for each field; do not convert twice.

## Sharing with agents

Agents read and write the same project through the revision-aware tools. The file scope
limits which paths they can touch. A refused write returns a stable error code and named
details rather than a partial file.
