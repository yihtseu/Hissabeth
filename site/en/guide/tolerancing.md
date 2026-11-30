# Tolerancing

## Sensitivity

`tolerance_sensitivity` evaluates per-operand plus and minus perturbations and sorts the
worst offenders. It can include autofocus compensation and reports an RSS estimate.

Perturbations cover:

- Radius.
- Thickness.
- Decenter.
- Tilt.
- Refractive index.
- Abbe number.
- Element decenter and tilt.

## Monte Carlo

`tolerance_monte_carlo` runs seeded Monte Carlo trials in parallel. It returns:

- Distribution statistics: mean, standard deviation, minimum and maximum.
- Percentiles: p50, p80, p90, p95 and p98.
- Pass yield rate against a target.
- Compensator stroke range when autofocus compensation is enabled.
- A histogram for plotting.

The seed makes a run reproducible. Trials use the current saved prescription; changing
the design requires a new run.

## Compensation

Autofocus compensation adjusts the final image distance for each perturbed trial. Report
the compensator stroke alongside yield so a design that needs an impractical focus range
is visible.

## Reading the result

Start with sensitivity to find which tolerances dominate. Raise the tightest few only
when the yield needs it; tightening every tolerance usually increases cost without
changing the limiting aberration. Keep the Monte Carlo seed and trial count with the
report so the numbers can be reproduced.
