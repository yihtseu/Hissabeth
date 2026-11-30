# Optimization

## Damped least squares

The optimizer is a native Levenberg-Marquardt damped least squares solver over the
variables and merit operands you choose. It runs inside the Rust engine.

Variables can include:

- Radius.
- Thickness.
- Conic.
- Even and odd asphere coefficients.
- Model glass.
- Tilt and decenter.
- Configuration overrides.

Merit operands can include:

- RMS spot radius.
- Wavefront error.
- Effective and back focal length.
- F-number.
- Ray tracking.
- Center and edge thickness.
- Distortion.
- Color.
- Chief ray angle.
- Ray intercept.

## Preview, then apply

Run the optimizer without `apply` to get a dry-run preview. Inspect the resulting system
and merit change, then call it again with `apply: true` and the current revision to commit
the optimized system atomically.

A stale revision is refused. This is deliberate: an optimization you started before an
agent or another window edited the project should not overwrite that edit.

## Typical workflow

1. Save the starting design.
2. Set variables and operands, including bounds where the design requires them.
3. Run a preview and check the merit function and the prescription diff.
4. Apply when the result is acceptable.
5. Run analysis and tolerancing on the saved revision.

Use `design_summary` for a compact first-order and spot-radius summary before and after
an optimization.
