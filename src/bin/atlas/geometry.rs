//! Map units are independent of pixels. The authored centers define label
//! positions, not travel links. Only the renderer needs this tessellation.
use frontier::world::{ProvinceId, World};
use macroquad::prelude::{DVec2, Rect, Vec2, vec2};

const SIZE: Vec2 = vec2(1000., 600.);
const MIN: Vec2 = vec2(-1200., -1200.);
const MAX: Vec2 = vec2(2200., 1800.);

pub struct Camera {
    view: Rect,
    focus: Vec2,
    zoom: f32,
}

impl Camera {
    pub fn new(view: Rect) -> Self {
        Self {
            view,
            focus: SIZE * 0.5,
            zoom: 1.,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.view);
    }

    pub fn resize(&mut self, view: Rect) {
        self.view = view;
        self.constrain();
    }

    pub fn scale(&self) -> f32 {
        (self.view.w / SIZE.x)
            .min(self.view.h / SIZE.y)
            .max(f32::EPSILON)
            * self.zoom
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn project(&self, point: Vec2) -> Vec2 {
        self.view.center() + (point - self.focus) * self.scale()
    }

    pub fn unproject(&self, point: Vec2) -> Vec2 {
        self.focus + (point - self.view.center()) / self.scale()
    }

    pub fn pan(&mut self, delta: Vec2) {
        self.focus -= delta / self.scale();
        self.constrain();
    }

    pub fn zoom_at(&mut self, cursor: Vec2, factor: f32) {
        let anchor = self.unproject(cursor);
        self.zoom = (self.zoom * factor).clamp(0.85, 4.);
        self.focus += anchor - self.unproject(cursor);
        self.constrain();
    }

    fn constrain(&mut self) {
        // Keep the focus on the playfield, and avoid exposing the far edge
        // of the overscan on ultrawide screens.
        let half = vec2(self.view.w, self.view.h) * 0.5 / self.scale();
        let limit = SIZE * 0.5;
        let range = limit.min((MAX - MIN) * 0.5 - half).max(Vec2::ZERO);
        self.focus = self.focus.clamp(limit - range, limit + range);
    }
}

pub struct Atlas {
    pub cells: Vec<Cell>,
}

pub struct Boundary {
    pub other: ProvinceId,
    pub segments: std::ops::Range<usize>,
}

pub struct Cell {
    pub boundaries: Vec<Boundary>,
    pub id: ProvinceId,
    pub center: Vec2,
    pub bounds: Rect,
    /// The last vertex connects back to the first.
    pub border: Vec<Vec2>,
    pub triangles: Vec<[Vec2; 3]>,
}

impl Atlas {
    pub fn new(world: &World) -> Self {
        let points: Vec<_> = world.provinces().iter().map(|p| (p.id, p.center)).collect();
        Self::from_sites(&points)
    }

    pub fn from_sites(points: &[(ProvinceId, [u32; 2])]) -> Self {
        let compact = points.len() <= 20;
        let ids: Vec<ProvinceId> = points.iter().map(|&(id, _)| id).collect();
        let sites: Vec<_> = points
            .iter()
            .map(|&(id, [x, y])| {
                if compact {
                    return vec2(90. + 68. * x as f32, 112. + 46. * y as f32);
                }
                // Vary the new survey points only. Keep the two original
                // corridors easy to trace when switching theaters.
                let anchor = vec2(86. + 69. * x as f32, 86. + 53.5 * y as f32);
                if id.0 < 1000 {
                    return anchor;
                }
                let bits = id.0.wrapping_mul(2_654_435_761);
                anchor
                    + vec2(
                        ((bits >> 16) % 29) as f32 - 14.,
                        ((bits >> 9) % 21) as f32 - 10.,
                    )
            })
            .collect();

        let cells = ids
            .iter()
            .zip(&sites)
            .map(|(&id, &center)| {
                let (border, boundaries) = outline(center, &sites, &ids);
                let triangles = edges(&border).map(|(a, b)| [center, a, b]).collect();
                let min = border.iter().copied().fold(center, Vec2::min) - Vec2::splat(0.002);
                let max = border.iter().copied().fold(center, Vec2::max) + Vec2::splat(0.002);
                Cell {
                    boundaries,
                    bounds: Rect::new(min.x, min.y, max.x - min.x, max.y - min.y),
                    id,
                    center,
                    border,
                    triangles,
                }
            })
            .collect();
        Self { cells }
    }

    pub fn center(&self, id: ProvinceId) -> Vec2 {
        let i = self
            .cells
            .binary_search_by_key(&id, |c| c.id)
            .expect("known province");
        self.cells[i].center
    }

    /// The world's ascending ID order breaks ties on shared edges and vertices.
    pub fn pick(&self, point: Vec2) -> Option<ProvinceId> {
        self.cells
            .iter()
            .filter(|cell| cell.bounds.contains(point))
            .find(|cell| {
                cell.triangles.iter().any(|&[a, b, c]| {
                    inside(a, b, point) && inside(b, c, point) && inside(c, a, point)
                })
            })
            .map(|cell| cell.id)
    }
}

fn inside(a: Vec2, b: Vec2, p: Vec2) -> bool {
    let edge = b - a;
    // Allow a subpixel round trip through the screen transform.
    edge.perp_dot(p - a) >= -0.001 * edge.abs().max_element()
}

fn edges<T: Copy>(vertices: &[T]) -> impl Iterator<Item = (T, T)> {
    vertices
        .iter()
        .copied()
        .zip(vertices.iter().copied().cycle().skip(1))
}

fn perimeter(a: Vec2, b: Vec2) -> bool {
    (a.x == b.x && (a.x == MIN.x || a.x == MAX.x)) || (a.y == b.y && (a.y == MIN.y || a.y == MAX.y))
}

fn outline(center: Vec2, sites: &[Vec2], ids: &[ProvinceId]) -> (Vec<Vec2>, Vec<Boundary>) {
    let mut boundaries = Vec::new();
    let polygon = voronoi(center, sites);
    let mut border = vec![];
    for (a, b) in edges(&polygon) {
        border.push(a);
        if perimeter(a, b) {
            continue;
        }
        // The closest other site to a bisector's midpoint owns its far side.
        let mid = (a + b) * 0.5;
        let start = border.len() - 1;
        let (index, other) = sites
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, p)| p != center)
            .min_by(|(_, p), (_, q)| p.distance_squared(mid).total_cmp(&q.distance_squared(mid)))
            .expect("internal border needs two sites");
        // Use the same arithmetic on either side of the border.
        if (a.x, a.y) < (b.x, b.y) {
            subdivide(a, b, [center, other], &mut border);
        } else {
            let start = border.len();
            subdivide(b, a, [center, other], &mut border);
            border[start..].reverse();
        }
        boundaries.push(Boundary {
            other: ids[index],
            segments: start..border.len(),
        });
    }
    (border, boundaries)
}

// Clip the overscan rectangle against each perpendicular bisector. Compute
// intersections in f64 and snap once to a shared 1/1024 map-unit grid.
fn voronoi(center: Vec2, sites: &[Vec2]) -> Vec<Vec2> {
    let mut polygon = vec![MIN, vec2(MAX.x, MIN.y), MAX, vec2(MIN.x, MAX.y)]
        .into_iter()
        .map(|p| p.as_dvec2())
        .collect::<Vec<_>>();
    for &site in sites {
        if site == center {
            continue;
        }
        let normal = (site - center).as_dvec2();
        let midpoint = (site.as_dvec2() + center.as_dvec2()) * 0.5;
        let distance = |p: DVec2| (p - midpoint).dot(normal);
        let mut clipped = Vec::new();
        for (a, b) in edges(&polygon) {
            let (da, db) = (distance(a), distance(b));
            if da <= 0. {
                clipped.push(a);
            }
            if (da < 0. && db > 0.) || (db < 0. && da > 0.) {
                clipped.push(a.lerp(b, da / (da - db)));
            }
        }
        polygon = clipped;
    }
    let mut snapped: Vec<_> = polygon
        .into_iter()
        .map(|p| ((p * 1024.).round() / 1024.).as_vec2())
        .collect();
    snapped.dedup();
    if snapped.len() > 1 && snapped.first() == snapped.last() {
        snapped.pop();
    }
    snapped
}

// Displace each midpoint in a direction that is identical from both sides.
// Keep both label anchors visible from every sub-edge, so each polygon
// remains a triangle fan and no displaced segment can fold over its neighbor.
fn subdivide(a: Vec2, b: Vec2, sites: [Vec2; 2], out: &mut Vec<Vec2>) {
    let delta = b - a;
    let length = delta.length();
    let mid = (a + b) * 0.5;
    // Keep fine detail near the playfield but simplify distant overscan.
    let outside = mid.distance(mid.clamp(Vec2::ZERO, SIZE));
    if length <= 10. + 0.09 * outside {
        return;
    }
    let coords = (mid - MIN).as_uvec2();
    let hash = (coords.x * 4096 + coords.y).wrapping_mul(2_654_435_761);
    let wave = hash as f32 / u32::MAX as f32 * 2. - 1.;
    let mut offset = delta.perp() / length * wave * (length * 0.15).min(18.);
    let mut split = mid;
    for _ in 0..8 {
        let p = mid + offset;
        if sites.iter().all(|&s| {
            // Preserve at least 24% of each parent triangle for each half.
            let area = delta.perp_dot(s - a);
            (p - a).perp_dot(s - a) / area > 0.24 && (b - p).perp_dot(s - p) / area > 0.24
        }) {
            split = p;
            break;
        }
        offset *= 0.5;
    }
    subdivide(a, split, sites, out);
    out.push(split);
    subdivide(split, b, sites, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    #[ignore = "explicit release-mode picking workload"]
    fn profile_picking() {
        use std::{hint::black_box, time::Instant};
        for world in [World::kestrel().unwrap(), World::regional().unwrap()] {
            let start = Instant::now();
            let a = Atlas::new(&world);
            let elapsed = start.elapsed();
            let triangles: usize = a.cells.iter().map(|c| c.triangles.len()).sum();
            println!(
                "{} cells, {triangles} triangles in {elapsed:?}",
                a.cells.len()
            );
            for zoom in [1., 4.] {
                let mut cam = Camera::new(Rect::new(0., 68., 944., 580.));
                cam.zoom_at(vec2(472., 358.), zoom);
                let start = Instant::now();
                for i in 0..10_000 {
                    let p =
                        cam.unproject(vec2(((i * 19) % 944) as f32, 68. + ((i * 73) % 580) as f32));
                    black_box(a.pick(p));
                }
                println!("{zoom}x zoom, 10,000 lookups in {:?}", start.elapsed());
            }
        }
    }

    #[test]
    fn pan_resize_zoom_at_cursor_and_reset() {
        let atlas = Atlas::new(&World::kestrel().unwrap());
        for (w, h) in [(1280., 720.), (1920., 1080.)] {
            let view = Rect::new(0., 0., w, h);
            let mut camera = Camera::new(view);
            for cell in &atlas.cells {
                let px = camera.project(cell.center);
                assert!(view.contains(px));
                assert!(camera.unproject(px).distance(cell.center) < 0.001);
            }
            let cursor = vec2(w * 0.71, h * 0.27);
            let anchor = camera.unproject(cursor);
            camera.zoom_at(cursor, 1.75);
            assert!(camera.project(anchor).distance(cursor) < 0.001);
            let drag = vec2(-80., 27.);
            camera.pan(drag);
            assert!(camera.project(anchor).distance(cursor + drag) < 0.001);
            let focus = camera.unproject(view.center());
            let panel = Rect::new(21., 84., w - 324., h - 166.);
            camera.resize(panel);
            assert!(camera.project(focus).distance(panel.center()) < 0.001);
            camera.pan(vec2(1e6, -1e6));
            let focus = camera.unproject(panel.center());
            assert!(focus.cmpge(Vec2::ZERO).all() && focus.cmple(SIZE).all());
            camera.zoom_at(cursor, 100.);
            assert_eq!(camera.zoom(), 4.);
            camera.reset();
            assert_eq!(camera.zoom(), 1.);
            assert_eq!(camera.project(SIZE * 0.5), panel.center());
        }
    }

    #[test]
    fn rendered_edges_are_shared_exactly_and_picking_prefers_lower_id() {
        for world in [World::kestrel().unwrap(), World::regional().unwrap()] {
            check_edges(&Atlas::new(&world));
        }
        for theater in [
            frontier::diplomacy::Theater::three_valleys().unwrap(),
            frontier::diplomacy::Theater::skerry_strait().unwrap(),
        ] {
            let sites: Vec<_> = theater
                .provinces()
                .iter()
                .map(|p| (p.id, p.center))
                .collect();
            check_edges(&Atlas::from_sites(&sites));
        }
    }

    fn check_edges(atlas: &Atlas) {
        let mut segments = BTreeMap::new();
        let mut camera = Camera::new(Rect::new(0., 0., 1280., 720.));
        camera.zoom_at(vec2(316., 400.), 1.8);
        let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
        let mut area = 0.;
        let mut shared = 0;
        for cell in &atlas.cells {
            assert_eq!(atlas.pick(cell.center), Some(cell.id));
            for (index, &[center, a, b]) in cell.triangles.iter().enumerate() {
                let twice = (b - a).perp_dot(center - a);
                assert!(twice > 0., "fold at {:?}, {a} to {b}", cell.id);
                area += f64::from(twice) * 0.5;
                let across = cell
                    .boundaries
                    .iter()
                    .find(|e| e.segments.contains(&index))
                    .map(|e| e.other);
                assert_eq!(across.is_none(), perimeter(a, b));
                if let Some((first, other)) = segments.remove(&(key(b), key(a))) {
                    assert_eq!(other, Some(cell.id));
                    assert_eq!(across, Some(first));
                    let mid = (a + b) * 0.5;
                    assert_eq!(atlas.pick(mid), Some(first), "shared edge at {mid}");
                    let round_trip = camera.unproject(camera.project(mid));
                    assert_eq!(atlas.pick(round_trip), Some(first), "after zoom: {mid}");
                    shared += 1;
                } else {
                    assert!(
                        segments
                            .insert((key(a), key(b)), (cell.id, across))
                            .is_none()
                    );
                }
            }
        }
        assert!(shared > 0);
        // Only the rectangular outside perimeter can have unmatched edges.
        for ((a, b), (id, _)) in segments {
            let a = vec2(f32::from_bits(a.0), f32::from_bits(a.1));
            let b = vec2(f32::from_bits(b.0), f32::from_bits(b.1));
            assert!(perimeter(a, b), "unmatched {id:?}: {a}, {b}");
        }
        assert!((area - f64::from((MAX.x - MIN.x) * (MAX.y - MIN.y))).abs() < 1.);
        assert_eq!(atlas.pick(MIN - Vec2::ONE), None);
    }
}
