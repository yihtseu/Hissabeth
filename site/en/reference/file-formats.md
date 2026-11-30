# File formats

## Native Hissabeth JSON

Native JSON is the complete project format. It preserves:

- Project name, note and surfaces.
- Wavelengths, fields, weights and colors.
- Field type, pupil definition and pupil mapping.
- Object distance and endpoint surfaces.
- Temperature, pressure and custom glasses.
- Configurations and the active configuration.
- The free-space bench.

Save with `project_save_as` or **Save**. Export text with `project_export` when the agent
needs to inspect or transform the project.

## Geopter JSON

Geopter JSON is a sequential exchange format. Hissabeth can import and export it for
systems that fit the shared representation. Features with no Geopter equivalent are not
silently approximated.

## ZMX

ZMX exchange covers a documented subset of Zemax OpticStudio sequential files:

- Units: `UNIT MM`.
- Profiles: STANDARD, EVENASPH, ODDASPHE, TOROIDAL, ZERNFRIN.
- Apertures: circular CLAP.
- Glasses: catalog, MODEL, MIRROR.
- Aperture and field keywords: FLD, WAVM, ENPD, FNUM, OBNA.
- Vignetting: symmetric VCX/VCY.
- Temperature and pressure: TEM, PRES.

Unsupported constructs that would change the optical model produce explicit errors.
The bench is native-only.

## AGF catalogs

`catalog_import` reads AGF text and stores it as a project catalog. Imported catalogs
travel with the project; vendor catalogs are installed separately in the desktop and are
not bundled.

## Conventions

| Quantity                     | Unit            |
| ---------------------------- | --------------- |
| Sequential lengths and radii | millimetres     |
| Wavelengths                  | nanometres      |
| Bench table coordinates      | millimetres     |
| Angles and tilts             | degrees         |
| Temperature                  | degrees Celsius |
| Pressure                     | pascals         |

The tool schema states the unit of every numeric field. Do not apply an extra conversion
when passing native values back to the engine.
