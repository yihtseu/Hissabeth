# Surfaces and profiles

## The surface table

Each internal surface has:

| Field           | Meaning                                                         |
| --------------- | --------------------------------------------------------------- |
| Radius          | Signed radius of curvature in millimetres; `0` is plane.        |
| Following gap   | Signed distance to the next surface; negative gaps are allowed. |
| Outgoing medium | Air, a catalog glass, a model glass, or a project glass.        |
| Semi-diameter   | Drawing and aperture size in millimetres.                       |
| Aperture        | Clear aperture used for clipping; can be disabled.              |
| Conic           | Conic constant of the base sphere or asphere.                   |
| Interaction     | Refract, reflect or pass through.                               |

The object and image are separate endpoint surfaces with their own radius, conic and
aspheric terms. The stop is an internal surface index.

## Profiles

Hissabeth supports these profiles:

- **Spherical** and **conic** surfaces.
- **Even asphere** coefficients up to 16 terms.
- **Odd asphere** coefficients up to 20 terms.
- **Toroidal** surfaces with a YZ conic profile swept about an axis, plus optional even
  terms in the sweep direction.
- **Zernike Fringe sag** with up to 37 terms and a normalization radius.

A toroidal profile takes no radial asphere coefficients. Zernike Fringe terms with a
non-zero azimuthal order break rotational symmetry and use the general intersection
path.

## Coordinate breaks

A surface can carry a coordinate transform for tilt and decenter. Sequential mirrors
are supported. Folded systems keep global coordinates for the layout and analysis
tables.

## Gap solves

A following gap can be:

- **Fixed**: the value you typed.
- **Pickup**: scaled from another gap.
- **Edge thickness**: solved from an edge height and target thickness.
- **Overall length**: solved to hold a half-open interval's total length.
- **Marginal height**: solved so the marginal ray reaches a target height in a zone.

Editing rows remaps stop and gap references. Deleting a gap that a retained solve
references is refused, so the prescription cannot be left internally inconsistent.

## Multiple configurations

A configuration is a named set of overrides on the base prescription: thickness,
radius, conic, aperture, material, or object distance. Activate a configuration and all
analysis tools evaluate it.
