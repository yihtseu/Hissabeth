# Quick start

This walkthrough designs, analyzes and saves a simple lens, then opens the result in the
laser bench.

## 1. Open a project

Start Hissabeth and create a project, or open an existing native Hissabeth JSON project.
The workspace keeps one active project and a projects directory.

## 2. Set up the prescription

Open **Edit** and set:

- The aperture or f-number.
- Fields and their weights.
- Wavelengths and the reference wavelength.
- The surface table: radius, following gap, outgoing medium, semi-diameter and conic.

Use **Prescription report** when you want the full profile coefficients, solves and
spectral data in one table.

## 3. Apply the draft

The editor keeps a draft. Press **Ctrl+S** to apply it to the saved revision. Analysis
views always evaluate the saved revision, not the draft, so apply before running them.

## 4. Look at the system

Open **Optical layout** to see the lens drawing. Then open analysis views:

- Spot diagrams and ray fans for geometric performance.
- Wavefront, PSF and MTF for diffraction performance.
- First-order data for focal length, back focal length, F-number and pupils.

Each view shows the revision it used. If the project changes, the result is marked stale
until you run the analysis again.

## 5. Optimize and tolerance

Choose variables and merit operands in the optimizer, run a dry-run preview, then apply
the result. After the design meets its targets, run sensitivity and Monte Carlo
tolerancing.

## 6. Build the bench

Open **Optical layout** and switch to the free-space bench. Place sources, mirrors,
splitters, lens groups and detectors on the table, aim the branches, then read detector
power, interference fields and lab checks.

## 7. Ask the assistant

Open **Assistant**, apply any outstanding draft, and describe the task. For example:

> Summarize the current lens with `design_summary`, then optimize the polychromatic RMS
> spot while holding the effective focal length.

The assistant reads and writes the same saved project through the tool catalog.
