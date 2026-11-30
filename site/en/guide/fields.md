# Fields, pupils and vignetting

## Fields

Fields are stored as `(x, y)` with a weight and a drawing colour. The field type selects
how those numbers are interpreted:

- **Angle**: field angle in degrees.
- **Object height**: height at the object.
- **Image height**: target height at the image.

An on-axis field is `(0, 0)`. Fields with zero weight still appear in field-curvature
sweeps and reports.

## Wavelengths

Each wavelength has a value in nanometres and a weight. One is the reference
wavelength. The default set is the F, d and C Fraunhofer lines.

## Pupil

The pupil definition can be:

- Entrance pupil diameter.
- F-number.
- Object numerical aperture.
- Image numerical aperture.

The pupil mapping selects how normalized pupil coordinates are aimed:

- **Reference entrance pupil**: normalize by the wavelength's paraxial entrance pupil.
- **Real stop**: aim at the real stop.

`trace_inspect` and `trace_ray` use the saved mapping and vignetting; object rays use the
actual curved source instead of pupil aiming.

## Vignetting

`vignetting_update` computes four global-axis aperture boundaries per field and stores
directional vignetting factors: upper and lower Y, upper and lower X. The factors are
resolved at the reference wavelength.

Vignetting affects pupil sampling and analyses. Aperture reports list the drawing
envelopes that the chief and rim rays require, ignoring clipping.
