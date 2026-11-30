# Introduction

Hissabeth is a desktop optical design workbench for sequential lens systems and
free-space laser benches. The optical engine is written in Rust and compiled into a
Tauri application; the interface is Vue.

The same saved project can be edited in the desktop workspace or through an agent. A
revision number guards every write, so an agent cannot silently overwrite an edit you
made in the app.

## Two optical models

| Model                   | Use it for                                                                 | Where                                   |
| ----------------------- | -------------------------------------------------------------------------- | --------------------------------------- |
| Sequential prescription | Lenses, stops, fields, wavelengths, profiles, optimization, tolerancing    | **Edit** and the optical analysis views |
| Free-space bench        | Splitters, mirrors, lens groups, detectors, power accounting, interference | **Optical layout** in 2D or 3D          |

A project can contain both. The bench can instantiate lens groups from the current
prescription, so the two models stay connected without pretending the bench is a
sequential lens.

## What the engine does

- Traces sequential systems with spherical, even and odd aspheric, toroidal and
  Zernike Fringe sag profiles, coordinate breaks, mirrors and multiple configurations.
- Computes first-order data, ray and OPD fans, spot diagrams, field curvature,
  distortion, wavefront, geometric and diffraction MTF, FFT and Huygens PSF, Zernike
  fits, Gaussian beams and fiber coupling.
- Runs damped least squares optimization, sensitivity ranking and seeded Monte Carlo
  tolerancing.
- Traces the free-space bench, accounts for power at every detector, checks Gaussian
  clearance and mount conflicts, and exports drawings and assembly data.

Every analysis result names the project revision it was computed from.

## Get started

- [Install Hissabeth](/en/guide/installation)
- [Quick start](/en/guide/quick-start)
- [Use an agent](/en/agents/)
- [Browse the tool catalog](/en/reference/tools)
