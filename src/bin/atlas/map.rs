use super::*;
use frontier::world::Terrain;

// A translucent plate of grain and hand-drawn-style elevation lines.
// Generate once, then move the texture with the survey grid.
pub(super) fn paper() -> Texture2D {
    let mut surface = Image::gen_image_color(768, 768, BLANK);
    let mut state = 17u32;
    for y in 0..768 {
        for x in 0..768 {
            let u = x as f32 * std::f32::consts::TAU / 768.;
            let v = y as f32 * std::f32::consts::TAU / 768.;
            let h = (u * 3. + (v * 5.).sin()).sin()
                + (v * 4. + (u * 7.).cos()).cos()
                + 0.3 * (u * 11. + v * 8. + (v * 13.).sin()).sin()
                + 0.12 * (v * 22. - u * 14.).cos();
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut shade = (state >> 24) as f32 / 255. * 0.18 - 0.09 + h * 0.024;
            if (h * 4.).fract().abs() < 0.065 {
                shade -= 0.115;
            }
            let tint = if shade < 0. {
                color(0x413726)
            } else {
                color(0xfffbe0)
            };
            surface.set_pixel(
                x,
                y,
                Color {
                    a: shade.abs(),
                    ..tint
                },
            );
        }
    }
    Texture2D::from_image(&surface)
}

fn ridge(p: Vec2, s: f32) {
    let peak = p - vec2(0., 11.) * s;
    let ink = Color::new(0.24, 0.21, 0.17, 0.48);
    draw_triangle(
        p - vec2(9., 0.) * s,
        peak,
        p,
        Color::new(0.26, 0.22, 0.16, 0.17),
    );
    draw_line(p.x - 9. * s, p.y, peak.x, peak.y, s, ink);
    draw_line(peak.x, peak.y, p.x + 9. * s, p.y, s, ink);
    for j in 1..=4 {
        let q = peak + vec2(-1.25, 1.7) * j as f32 * s;
        draw_line(q.x, q.y, q.x + 3. * s, q.y + 4. * s, 0.65 * s, ink);
    }
}
fn tree(p: Vec2, s: f32) {
    let ink = Color::new(0.09, 0.25, 0.17, 0.42);
    draw_line(p.x, p.y, p.x, p.y - 4. * s, s, ink);
    for k in 0..2 {
        let q = p - vec2(0., 2. + k as f32 * 3.) * s;
        draw_triangle(
            q - vec2(4., 0.) * s,
            q - vec2(0., 7.) * s,
            q + vec2(4., 0.) * s,
            ink,
        );
    }
}
fn terrain_color(t: Terrain) -> u32 {
    match t {
        Terrain::Plains => 0xd9cf96,
        Terrain::Forest => 0x82ad8a,
        Terrain::Hills => 0xc49970,
        Terrain::Urban => 0x9ca8b5,
    }
}

fn visible(cam: &Camera) -> Rect {
    let a = cam.unproject(vec2(VIEW.x, VIEW.y) - Vec2::splat(4.));
    let b = cam.unproject(vec2(VIEW.right(), VIEW.bottom()) + Vec2::splat(4.));
    Rect::new(a.x, a.y, b.x - a.x, b.y - a.y)
}

fn crosses_view(a: Vec2, b: Vec2) -> bool {
    a.x.max(b.x) >= VIEW.x - 6.
        && a.x.min(b.x) <= VIEW.right() + 6.
        && a.y.max(b.y) >= VIEW.y - 6.
        && a.y.min(b.y) <= VIEW.bottom() + 6.
}

fn background(w: &World, a: &Atlas, d: &Desk, tex: &Texture2D, hover: Option<Id>) {
    let cam = &d.cam;
    let proj = |p| cam.project(p);
    let view = visible(cam);
    let shown = || a.cells.iter().filter(|c| view.overlaps(&c.bounds));
    for cell in shown() {
        let base = if d.terrain {
            terrain_color(w.province(cell.id).unwrap().terrain)
        } else {
            match d.game.control[&cell.id] {
                Some(Country::Alder) => 0x99b7a5,
                Some(Country::Veyra) => 0xd6a28a,
                None => 0xd7c49a,
            }
        };
        let c = color(base);
        let shade = if cell.id == d.target {
            0.12
        } else if Some(cell.id) == hover {
            0.08
        } else {
            -0.018 * ((cell.id.0 / 10) % 3) as f32
        };
        let c = Color::new(c.r + shade, c.g + shade, c.b + shade, 1.);
        for &[x, y, z] in &cell.triangles {
            draw_triangle(proj(x), proj(y), proj(z), c);
        }
    }
    let s = cam.scale();
    let t = 768. * s;
    let offset = proj(Vec2::ZERO);
    let mut x = offset.x.rem_euclid(t) - t;
    while x < VIEW.w {
        let mut y = offset.y.rem_euclid(t) - t;
        while y < 650. {
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(t, t)),
                    ..Default::default()
                },
            );
            y += t;
        }
        x += t;
    }
    let grid = Color::new(0.18, 0.22, 0.20, 0.14);
    for i in -12..=23 {
        let p = proj(Vec2::splat(i as f32 * 100.));
        draw_line(p.x, 0., p.x, 666., 1., grid);
        draw_line(0., p.y, 955., p.y, 1., grid);
    }
    // River bed and two banks. The centre line stays fixed in map space.
    let river = |x: f32| {
        proj(vec2(
            x,
            293. + (x * 0.016).sin() * 23. + (x * 0.039).sin() * 7. + (x * 0.091).cos() * 3.,
        ))
    };
    for (width, c) in [(12., 0x859d94), (9., 0x54818a), (5., 0x75a1a5)] {
        for j in -200..420 {
            let x = j as f32 * 5.;
            if proj(vec2(x, 0.)).x.abs() < 1010. {
                line(river(x), river(x + 5.), width * s, c)
            }
        }
    }
    if a.cells.len() <= 12 && !d.terrain {
        for i in 0..130 {
            let x = (i * 89 % 1350) as f32 - 180.;
            let y = (i * 157 % 840) as f32 - 118.;
            let q = vec2(x, y);
            if (y - 293.).abs() < 38.
                || a.cells
                    .iter()
                    .any(|cell| (cell.center.x - x).abs() < 71. && (cell.center.y - y).abs() < 52.)
            {
                continue;
            }
            let p = proj(q);
            if !VIEW.contains(p) {
                continue;
            }
            if i % 4 == 0 {
                for j in 0..5 {
                    ridge(
                        p + vec2(j as f32 * 12., ((j * 7) % 11) as f32) * s,
                        s * 0.85,
                    )
                }
            } else if i % 3 == 0 {
                for j in 0..16 {
                    tree(
                        p + vec2((j * 31 % 49) as f32, (j * 17 % 27) as f32) * s,
                        s * 0.8,
                    )
                }
            } else {
                for j in 0..6 {
                    let m = p + vec2(j as f32 * 3., 0.) * s;
                    draw_line(
                        m.x,
                        m.y,
                        m.x + 4. * s,
                        m.y - 6. * s,
                        s,
                        Color::new(0.27, 0.29, 0.21, 0.21),
                    )
                }
            }
        }
    }
    for pass in 0..2 {
        // Draw each shared front once on the same detailed edges as the
        // provinces. Selected and hovered province outlines stay on top.
        if pass == 1 && d.game.operations.is_some() && !d.terrain && !d.supply {
            for cell in shown().filter(|cell| d.game.control[&cell.id] == Some(Country::Alder)) {
                for edge in &cell.boundaries {
                    if d.game.control[&edge.other] != Some(Country::Veyra) {
                        continue;
                    }
                    for i in edge.segments.clone() {
                        let p = proj(cell.border[i]);
                        let q = proj(cell.border[(i + 1) % cell.border.len()]);
                        if crosses_view(p, q) {
                            line(p, q, 5., 0x672b24);
                            line(p, q, 2., 0xff9a73);
                        }
                    }
                }
            }
        }
        for cell in shown() {
            let emphasized = cell.id == d.target || Some(cell.id) == hover;
            if (pass == 1) != emphasized {
                continue;
            }
            let (width, c) = if cell.id == d.target {
                (3., 0xffe6a2)
            } else if emphasized {
                (2.5, 0xfef1cc)
            } else {
                (1.3, 0x59665b)
            };
            for (p, q) in cell.border.iter().zip(cell.border.iter().cycle().skip(1)) {
                let (p, q) = (proj(*p), proj(*q));
                if !crosses_view(p, q) {
                    continue;
                }
                if emphasized {
                    line(p, q, width + 2., INK)
                }
                line(p, q, width, c)
            }
        }
    }
}

fn route(a: Vec2, b: Vec2, c: u32, solid: bool) {
    let dir = (b - a).normalize();
    let count = (a.distance(b) / 13.) as i32;
    for n in 0..count {
        let p = a + dir * n as f32 * 13.;
        line(p, p + dir * if solid { 13. } else { 8. }, 4., c);
    }
    let tip = a.lerp(b, 0.62);
    let base = tip - dir * 13.;
    draw_triangle(
        tip,
        base + dir.perp() * 7.,
        base - dir.perp() * 7.,
        color(c),
    );
}

fn unit_badge(p: Vec2, side: Country, selected: bool) {
    let r = Rect::new(p.x - 23., p.y - 12., 46., 24.);
    fill(Rect::new(r.x + 2., r.y + 3., 46., 24.), 0x4c554a);
    if selected {
        fill(Rect::new(r.x - 3., r.y - 3., 52., 30.), BRASS)
    }
    fill(r, marker(Some(side)));
    outline(r, 2., if selected { INK } else { LIGHT });
    let icon = Rect::new(p.x - 18., p.y - 5., 14., 10.);
    outline(icon, 1.8, LIGHT);
    line(
        vec2(icon.x, icon.y),
        vec2(icon.right(), icon.bottom()),
        1.,
        LIGHT,
    );
    line(
        vec2(icon.x, icon.bottom()),
        vec2(icon.right(), icon.y),
        1.,
        LIGHT,
    );
}
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    w: &World,
    a: &Atlas,
    d: &Desk,
    f: &Type,
    tex: &Texture2D,
    hover: Option<Id>,
    supply: &[Delivery],
    preview: Option<&(Vec<Id>, u32)>,
) {
    let pos = |id| d.cam.project(a.center(id));
    let regional = a.cells.len() > 12;
    let zoom = d.cam.zoom();
    background(w, a, d, tex, hover);
    let g = &d.game;
    let mut caps = vec![];
    for cell in &a.cells {
        for &id in w.neighbors(cell.id).unwrap() {
            if id <= cell.id {
                continue;
            }
            let x = pos(cell.id);
            let y = pos(id);
            if !crosses_view(x, y) {
                continue;
            }
            let cap = if g.operations.is_some() {
                network::field_capacity(cell.id, id, g.hour, g.seed)
            } else {
                network::capacity(cell.id, id, g.hour, g.seed)
            };
            let feeder = id.0 >= 1000;
            let rail = !feeder && cell.id.0 <= 150 && id.0 != 210;
            let incident =
                [cell.id, id].contains(&d.target) || hover == Some(cell.id) || hover == Some(id);
            if feeder {
                let width = if d.supply || incident { 3. } else { 1.5 };
                draw_line(x.x, x.y, y.x, y.y, width, Color::new(0.23, 0.22, 0.17, 0.4));
                if d.supply && (zoom >= 1.8 || incident) {
                    caps.push((x.lerp(y, 0.5), cap));
                }
                continue;
            }
            let col = if cap == 0 {
                0x9b2518
            } else if rail {
                0x343b37
            } else {
                0x745a41
            };
            line(x, y, 7., col);
            if rail {
                let normal = (y - x).normalize().perp() * 2.5;
                for i in 0..(x.distance(y) / 9.) as usize {
                    let p = x + (y - x).normalize() * 9. * i as f32;
                    line(p - normal, p + normal, 3., 0xd8ceb1);
                }
            } else {
                line(x, y, 4., 0xeee1bc)
            }
            if d.supply || cap == 0 {
                caps.push((x.lerp(y, 0.5), cap))
            }
        }
    }
    let path = |ids: &[Id], c, solid| {
        for p in ids.windows(2) {
            let (x, y) = (pos(p[0]), pos(p[1]));
            if crosses_view(x, y) {
                route(x, y, c, solid)
            }
        }
    };
    if d.supply {
        path(&supply[d.unit].path, 0xefffc8, true)
    } else {
        let u = &g.units[d.unit];
        if !u.path.is_empty() {
            let mut march = vec![u.at];
            march.extend(&u.path);
            path(&march, 0xffdd72, true);
        }
        if let Some((ids, _)) = preview
            && ids[1..] != u.path
        {
            path(ids, 0xfff4b4, false)
        }
    }
    let mut occupied = Vec::new();
    for (p, cap) in caps {
        if !VIEW.contains(p) {
            continue;
        }
        occupied.push(Rect::new(p.x - 16., p.y - 11., 32., 22.));
        let label = if cap == 0 {
            "CUT".into()
        } else {
            cap.to_string()
        };
        fill(
            Rect::new(p.x - 15., p.y - 10., 30., 20.),
            if cap == 0 { 0x992d21 } else { INK },
        );
        center(&f.bold, &label, p.x, p.y + 5., 13, LIGHT);
    }
    // Reserve room for the objective, depots and selected labels before
    // trying lesser names. Labels and counters must not cover toolbar controls.
    let mut labels = Vec::new();
    occupied.extend([LAYERS, LENS]);
    let mut badges = Vec::new();
    for cell in &a.cells {
        let id = cell.id;
        let p = d.cam.project(cell.center);
        if p.x < -140. || p.x > 1080. || p.y < 0. || p.y > 725. {
            continue;
        }
        let c = g.control[&id];
        let depot = SIDES.iter().any(|&s| network::depot(s) == id);
        let selected = id == d.target;
        let here = g.units.iter().any(|u| u.at == id && u.strength > 0);
        let important = depot || id == w.objective() || here;
        let focus = hover == Some(id) || selected;
        if !regional || id.0 < 1000 || important || focus || zoom >= 1.6 {
            let priority = if focus {
                0
            } else if important {
                1
            } else if id.0 < 1000 {
                2
            } else {
                3
            };
            labels.push((priority, cell));
        }
        if g.front(g.player).is_some_and(|front| front.target == id) {
            // Brass pennant marks the objective even after selecting another province.
            line(p + vec2(16., -11.), p + vec2(16., 13.), 3., INK);
            draw_triangle(
                p + vec2(16., -12.),
                p + vec2(34., -6.),
                p + vec2(16., 0.),
                color(INK),
            );
            draw_triangle(
                p + vec2(18., -9.),
                p + vec2(30., -6.),
                p + vec2(18., -3.),
                color(BRASS),
            );
        }
        if selected {
            draw_circle_lines(p.x, p.y, 16., 3., color(INK));
            draw_circle_lines(p.x, p.y, 13., 3., color(BRASS));
        }
        if id == w.objective() {
            draw_circle(p.x, p.y, 10., color(INK));
            for i in 0..5 {
                let q = Vec2::from_angle(
                    i as f32 * std::f32::consts::TAU / 5. - std::f32::consts::FRAC_PI_2,
                );
                draw_triangle(
                    p + q * 9.,
                    p + q.perp() * 3. - q * 2.,
                    p - q.perp() * 3. - q * 2.,
                    color(BRASS),
                )
            }
        } else if depot {
            fill(Rect::new(p.x - 8., p.y - 8., 16., 16.), INK);
            fill(Rect::new(p.x - 5., p.y - 5., 10., 10.), LIGHT);
            fill(Rect::new(p.x - 3., p.y - 3., 6., 6.), marker(c));
        } else if regional && id.0 >= 1000 && !important && !focus {
            if d.terrain && zoom >= 1.25 {
                let terrain = w.province(id).unwrap().terrain;
                match terrain {
                    Terrain::Hills => ridge(p + vec2(0., 6.), 1.1),
                    Terrain::Forest => tree(p + vec2(0., 7.), 1.2),
                    Terrain::Urban => fill(Rect::new(p.x - 4., p.y - 4., 8., 8.), INK),
                    Terrain::Plains => draw_circle(p.x, p.y, 2.5, color(INK)),
                }
            } else {
                draw_circle(p.x, p.y, 3.8, color(LIGHT));
                draw_circle(p.x, p.y, 2.6, color(marker(c)));
            }
        } else {
            draw_circle(p.x, p.y, 7., color(INK));
            draw_circle(p.x, p.y, 5., color(LIGHT));
            draw_circle(p.x, p.y, 3., color(marker(c)));
        }
        if here {
            let stacks = stacks(g, id, d.unit, zoom);
            let columns = stacks.len().min(2) as f32;
            for (i, badge) in stacks.into_iter().enumerate() {
                let q = p + vec2(
                    (i % 2) as f32 * 53. - (columns - 1.) * 26.5,
                    31. + (i / 2) as f32 * 31.,
                );
                occupied.push(Rect::new(q.x - 26., q.y - 16., 52., 32.));
                badges.push((q, badge));
            }
        }
    }

    labels.sort_by_key(|(priority, _)| *priority);
    let size = if zoom < 0.95 || (regional && zoom < 1.6) {
        13
    } else {
        15
    };
    for (priority, cell) in labels {
        let p = d.cam.project(cell.center);
        let id = cell.id;
        let name = &w.province(id).unwrap().name;
        let label = if d.supply {
            format!("{}  {name}", id.0)
        } else {
            name.clone()
        };
        let width = measure_text(&label, Some(&f.bold), size, 1.).width + 14.;
        let r = Rect::new(p.x - width / 2., p.y - 35., width, 22.);
        if priority > 0 && occupied.iter().any(|o| o.overlaps(&r)) {
            continue;
        }
        occupied.push(r);
        let selected = id == d.target;
        fill(r, if selected { INK } else { 0xf6ecd4 });
        outline(r, 1.5, INK);
        center(
            &f.bold,
            &label,
            p.x,
            p.y - 19.,
            size,
            if selected { BRASS } else { INK },
        );
    }
    for (q, badge) in badges {
        unit_badge(q, badge.side, badge.selected);
        if g.operations.is_some() && supply[badge.first].path.is_empty() {
            outline(Rect::new(q.x - 24., q.y - 13., 48., 26.), 2., RED);
        }
        let count;
        let label = if badge.count == 1 {
            code(badge.first)
        } else {
            count = format!("×{}", badge.count);
            &count
        };
        center(&f.bold, label, q.x + 9., q.y + 5., 14, LIGHT);
    }
}

struct Stack {
    side: Country,
    selected: bool,
    first: usize,
    count: usize,
}

// Stack only friendly formations in the exact same province. Never imply
// that adjacent units occupy the same position or combine opposing armies.
fn stacks(g: &Campaign, at: Id, selected: usize, zoom: f32) -> Vec<Stack> {
    let mut groups: Vec<Stack> = vec![];
    for u in g.units.iter().filter(|u| u.strength > 0 && u.at == at) {
        if zoom < 1.5
            && let Some(s) = groups.iter_mut().find(|s| s.side == u.side)
        {
            s.count += 1;
            s.selected |= u.id == selected;
        } else {
            groups.push(Stack {
                side: u.side,
                selected: u.id == selected,
                first: u.id,
                count: 1,
            });
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_combine_only_with_friends_and_separate_at_close_zoom() {
        for w in [World::kestrel().unwrap(), World::regional().unwrap()] {
            let mut g = Campaign::new(&w, 4, Country::Alder);
            let at = w.objective();
            for u in &mut g.units {
                u.at = at;
            }
            let groups = stacks(&g, at, 1, 1.);
            assert_eq!(groups.len(), 2);
            assert!(groups[0].selected);
            assert_eq!(groups[0].count, 2);
            assert_eq!(stacks(&g, at, 1, 2.).len(), 4);
            g.units[1].strength = 0;
            assert_eq!(stacks(&g, at, 1, 1.)[0].count, 1);
        }
    }

    #[test]
    fn zoom_culls_offscreen_provinces_but_preserves_crossing_links() {
        let a = Atlas::new(&World::regional().unwrap());
        let mut cam = Camera::new(VIEW);
        let count = |cam: &Camera| {
            a.cells
                .iter()
                .filter(|c| visible(cam).overlaps(&c.bounds))
                .count()
        };
        assert_eq!(count(&cam), a.cells.len());
        cam.zoom_at(VIEW.center(), 4.);
        assert!(count(&cam) < a.cells.len() / 2);
        assert!(crosses_view(vec2(-10., 300.), vec2(990., 400.)));
        assert!(!crosses_view(vec2(-10., 4.), vec2(990., 5.)));
    }
}
