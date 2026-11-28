//! Hidden-line drawing of the layout's solids. Instead of ordering faces,
//! which no order can get right where parts interpenetrate or overlap in a
//! cycle, it draws edges and decides visibility per point: the feature edges
//! (where faces meet at more than [`CREASE_DEG`]), boundary edges (of open
//! surfaces such as hole decals) and silhouette edges (between a face toward
//! the viewer and one away from it) are sampled at a fixed page spacing, each
//! sample is tested by casting its sight line toward the viewer against every
//! surface, and where visibility switches between samples bisection locates
//! the switching point. Visible parts draw solid, hidden parts dashed or not
//! at all. Edges where two solids cut through each other are not drawn: the
//! drawing shows each solid's own edges, correctly occluded.
//!
//! Every solid hides edges behind it, glass included, as in an engineering
//! drawing; rays, as in the shaded style, hide only behind opaque parts.

use super::*;
use crate::optics::epsilon::TOLERANCES;

/// Faces meeting at more than this angle draw their shared edge. It lies
/// above the 11.25° between neighbouring facets of a revolved surface
/// (`SEGMENTS` = 32 about the axis, and finer along the profile), so curved
/// faces show only their silhouettes, and well below the right angles where
/// caps, rims and box faces meet.
const CREASE_DEG: f64 = TOLERANCES.drawing.crease_deg;
/// Page spacing (mm) of the visibility samples along an edge: about twice a
/// visible line width, so an occluder narrower than this on the page may be
/// missed between two samples; at 0.5 mm that is below drawing resolution.
const SAMPLE_MM: f64 = TOLERANCES.drawing.sample_mm;
/// Bisection stops once the switching point is known to this page distance
/// (mm), far below a line width.
const LOCATE_MM: f64 = TOLERANCES.drawing.locate_mm;
/// A surface hides a point only when nearer than it by more than this (bench
/// mm), so surfaces through the point itself (faces sharing its vertex,
/// coplanar neighbours) do not hide it, while hole decals 0.02 mm above the
/// table still show over it.
const DEPTH_MM: f64 = TOLERANCES.drawing.depth_mm;
/// Vertex positions are matched after rounding to this (bench mm).
const WELD_MM: f64 = TOLERANCES.drawing.weld_mm;

/// A projected surface triangle that can hide what lies behind it.
struct Occluder {
    flat: Flat,
    /// Index of the edge-owning face, so an edge is not hidden by its own faces.
    face: usize,
}

/// Occluders bucketed on a page grid.
struct Scene<'a> {
    camera: &'a Camera,
    occluders: Vec<Occluder>,
    low: P2,
    cell: P2,
    size: [usize; 2],
    cells: Vec<Vec<usize>>,
}

impl<'a> Scene<'a> {
    fn new(camera: &'a Camera, occluders: Vec<Occluder>) -> Self {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for o in &occluders {
            low = [low[0].min(o.flat.low[0]), low[1].min(o.flat.low[1])];
            high = [high[0].max(o.flat.high[0]), high[1].max(o.flat.high[1])];
        }
        let side = ((occluders.len() as f64).sqrt().ceil() as usize).clamp(1, 256);
        let size = [side, side];
        let cell = [
            ((high[0] - low[0]) / side as f64).max(TOLERANCES.geometry.on_boundary),
            ((high[1] - low[1]) / side as f64).max(TOLERANCES.geometry.on_boundary),
        ];
        let mut scene = Self {
            camera,
            occluders: vec![],
            low,
            cell,
            size,
            cells: vec![Vec::new(); side * side],
        };
        for (i, o) in occluders.iter().enumerate() {
            let ([c0, r0], [c1, r1]) = (scene.at(o.flat.low), scene.at(o.flat.high));
            for r in r0..=r1 {
                for c in c0..=c1 {
                    scene.cells[r * side + c].push(i);
                }
            }
        }
        scene.occluders = occluders;
        scene
    }

    /// Grid cell of a page point, clamped into the grid.
    fn at(&self, p: P2) -> [usize; 2] {
        std::array::from_fn(|k| {
            let i = ((p[k] - self.low[k]) / self.cell[k]).floor();
            (i.max(0.) as usize).min(self.size[k] - 1)
        })
    }

    /// Whether a surface other than `own` faces lies nearer than `p` on its sight line.
    fn hides(&self, p: V3, own: &[usize]) -> bool {
        let (page, depth) = (self.camera.page(p), self.camera.depth(p));
        if self.occluders.is_empty()
            || (page[0] < self.low[0]
                || page[1] < self.low[1]
                || page[0] > self.low[0] + self.cell[0] * self.size[0] as f64
                || page[1] > self.low[1] + self.cell[1] * self.size[1] as f64)
        {
            return false;
        }
        let [c, r] = self.at(page);
        self.cells
            .get(r * self.size[0] + c)
            .into_iter()
            .flatten()
            .map(|&i| &self.occluders[i])
            .filter(|o| !own.contains(&o.face))
            .any(|o| {
                o.flat.contains(page)
                    && o.flat
                        .depth_at(self.camera, page)
                        .is_some_and(|d| d > depth + DEPTH_MM)
            })
    }

    /// Visible and hidden pieces of the segment a → b as parameter runs
    /// (t0, t1, hidden): samples every `SAMPLE_MM` on the page, with each
    /// switch between two samples located by bisection.
    fn split(&self, a: V3, b: V3, own: &[usize]) -> Vec<(f64, f64, bool)> {
        let (pa, pb) = (self.camera.page(a), self.camera.page(b));
        let length = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
        let at = |t: f64| add(a, scale(sub(b, a), t));
        let hidden = |t: f64| self.hides(at(t), own);
        let n = ((length / SAMPLE_MM).ceil() as usize).max(1);
        let mut runs: Vec<(f64, f64, bool)> = Vec::new();
        let push =
            |t0: f64, t1: f64, h: bool, runs: &mut Vec<(f64, f64, bool)>| match runs.last_mut() {
                Some(last) if last.2 == h => last.1 = t1,
                _ => runs.push((t0, t1, h)),
            };
        let (mut t, mut state) = (0., hidden(0.));
        for k in 1..=n {
            let next = k as f64 / n as f64;
            let now = hidden(next);
            if now != state {
                let (mut lo, mut hi) = (t, next);
                while (hi - lo) * length > LOCATE_MM {
                    let mid = (lo + hi) / 2.;
                    if hidden(mid) == state {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let switch = (lo + hi) / 2.;
                push(t, switch, state, &mut runs);
                t = switch;
                state = now;
            }
            push(t, next, state, &mut runs);
            t = next;
        }
        runs
    }
}

/// An edge of one solid with the faces that share it.
pub(super) struct Edge {
    pub a: V3,
    pub b: V3,
    /// Global indices of the faces sharing the edge.
    pub faces: Vec<usize>,
    outline: bool,
    /// Index of the solid.
    pub part: usize,
}

/// The drawn edges of the solids, with every face (by global index) for the
/// occluders. Triangle diagonals inside a polygon never draw.
pub(super) fn edges<'a>(solids: &'a [Solid], camera: &Camera) -> (Vec<Edge>, Vec<&'a Face>) {
    let weld = |p: V3| p.map(|x| (x / WELD_MM).round() as i64);
    let mut faces = Vec::new();
    let mut found: BTreeMap<(usize, [i64; 3], [i64; 3]), Edge> = BTreeMap::new();
    for (s, solid) in solids.iter().enumerate() {
        for face in &solid.faces {
            let index = faces.len();
            faces.push(face);
            for i in 0..face.points.len() {
                let (a, b) = (face.points[i], face.points[(i + 1) % face.points.len()]);
                let (ka, kb) = (weld(a), weld(b));
                if ka == kb {
                    continue;
                }
                let key = if ka < kb { (s, ka, kb) } else { (s, kb, ka) };
                let edge = found.entry(key).or_insert(Edge {
                    a,
                    b,
                    faces: vec![],
                    outline: false,
                    part: s,
                });
                edge.faces.push(index);
                edge.outline |= face.outline[i];
            }
        }
    }
    let crease = CREASE_DEG.to_radians().cos();
    let toward = |f: usize| dot(faces[f].normal, camera.ez) > 0.;
    let drawn = found
        .into_values()
        .filter(|e| {
            e.outline
                && match e.faces[..] {
                    [f, g] => {
                        dot(faces[f].normal, faces[g].normal) < crease || toward(f) != toward(g)
                    }
                    _ => true,
                }
        })
        .collect();
    (drawn, faces)
}

/// Edge and ray marks of the hidden-line drawing: hidden edge pieces first,
/// then visible ones, then the visible ray pieces.
pub(super) fn draw(
    solids: &[Solid],
    rays: &[Ray],
    camera: &Camera,
    hidden_lines: HiddenLines,
) -> Vec<Mark> {
    let (edges, faces) = edges(solids, camera);
    // Hole decals draw their outlines but hide nothing.
    let decal: Vec<bool> = solids
        .iter()
        .flat_map(|s| s.faces.iter().map(|_| s.ground == Ground::Holes))
        .collect();
    let flat = |f: &Face| {
        let points: Vec<P2> = f.points.iter().map(|&p| camera.page(p)).collect();
        let low = points
            .iter()
            .fold([f64::INFINITY; 2], |l, p| [l[0].min(p[0]), l[1].min(p[1])]);
        let high = points.iter().fold([f64::NEG_INFINITY; 2], |h, p| {
            [h[0].max(p[0]), h[1].max(p[1])]
        });
        Flat {
            points,
            low,
            high,
            plane: (f.points[0], f.normal),
            alpha: f.alpha,
        }
    };
    let every = Scene::new(
        camera,
        faces
            .iter()
            .enumerate()
            .filter(|&(i, _)| !decal[i])
            .map(|(i, f)| Occluder {
                flat: flat(f),
                face: i,
            })
            .collect(),
    );
    let opaque = Scene::new(
        camera,
        faces
            .iter()
            .enumerate()
            .filter(|&(i, f)| !decal[i] && f.alpha >= OPAQUE)
            .map(|(i, f)| Occluder {
                flat: flat(f),
                face: i,
            })
            .collect(),
    );
    let mut pieces: [Vec<Mark>; 2] = [vec![], vec![]];
    for edge in &edges {
        let (pa, pb) = (camera.page(edge.a), camera.page(edge.b));
        if (pb[0] - pa[0]).hypot(pb[1] - pa[1]) < LOCATE_MM {
            continue;
        }
        let lerp = |t: f64| [pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])];
        for (t0, t1, hidden) in every.split(edge.a, edge.b, &edge.faces) {
            if hidden && hidden_lines == HiddenLines::Omitted {
                continue;
            }
            pieces[usize::from(!hidden)].push(Mark::Edge {
                from: lerp(t0),
                to: lerp(t1),
                hidden,
                part: solids[edge.part].part.clone(),
            });
        }
    }
    let [mut marks, visible] = pieces;
    marks.extend(visible);
    for ray in rays {
        let (pa, pb) = (camera.page(ray.from), camera.page(ray.to));
        if (pb[0] - pa[0]).hypot(pb[1] - pa[1]) < LOCATE_MM {
            continue;
        }
        let lerp = |t: f64| [pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])];
        for (t0, t1, hidden) in opaque.split(ray.from, ray.to, &[]) {
            if !hidden {
                marks.push(Mark::Ray {
                    from: lerp(t0),
                    to: lerp(t1),
                    color: ray.color.clone(),
                    stray: ray.stray,
                });
            }
        }
    }
    marks
}
