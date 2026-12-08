# Materials and catalogs

## Where glass comes from

A surface's outgoing medium can be:

- `AIR`.
- A qualified catalog glass such as `N-BK7`.
- A model glass written as `nd:vd`, for example `1.5168:64.17`.
- A glass from a project catalog imported from AGF text.

Catalog glasses are qualified keys, not free-form names. Use `materials_list` to list the
installed keys, `material_search` to search metadata, and `material_index` to compute an
index at a wavelength with environmental corrections.

## Vendor catalogs

Vendor catalogs are not bundled with Hissabeth. Install them in the desktop **Glass
Catalogs** window. `catalog_list` reports each vendor catalog with its install status,
page and direct link. The engine cannot download catalogs.

`catalog_import` parses AGF text and replaces that named project catalog while preserving
other catalogs. Imported project catalogs travel with the project.

## Environmental model

The system stores temperature in degrees Celsius and pressure in pascals. Refractive
index and air index take both into account. The engine reports the actual medium used by
each surface in the prescription report.

## Model glasses

An `nd:vd` model glass derives its dispersion from the catalog value and Abbe number.
This is useful for a quick design before a real catalog glass is chosen. It is not a
replacement for a vendor glass when manufacturing data matters.

Its `nd` and `vd` are relative to air at 20 °C and 101325 Pa. A model glass has no
thermal coefficients, so the project temperature and pressure change only the
surrounding air: away from that reference the relative index shifts slightly, by about
7 × 10⁻⁶ at the 25 °C project default.
