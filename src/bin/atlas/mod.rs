mod diplomacy_panel;
mod geometry;
mod industry;
mod intel_panel;
mod map;
mod maritime_panel;
mod operations;
mod panel;
mod profiling;
mod staff;
mod summary;
mod theater_ui;
mod tutorial;
use frontier::{
    campaign::{Campaign, END, SIDES},
    diplomacy::Theater,
    network::{self, Delivery},
    opponent::{self, Policy},
    world::{Country, ProvinceId as Id, World},
};
use geometry::{Atlas, Camera};
use macroquad::prelude::*;
use std::path::PathBuf;
const VIEW: Rect = Rect::new(0., 68., 944., 580.);
const LAYERS: Rect = Rect::new(16., 84., 713., 38.);
const LENS: Rect = Rect::new(749., 84., 179., 38.);
const INK: u32 = 0x152326;
const PANEL: u32 = 0x1e3134;
const LIGHT: u32 = 0xf5edd7;
const DIM: u32 = 0xb3c3bb;
const BRASS: u32 = 0xf0c675;
const GREEN: u32 = 0x94daca;
const RED: u32 = 0xffac91;
fn color(c: u32) -> Color {
    Color::from_hex(c)
}
fn side_color(side: Country) -> u32 {
    if side == Country::Alder { GREEN } else { RED }
}
fn country(side: Option<Country>) -> &'static str {
    match side {
        Some(Country::Alder) => "Alder",
        Some(Country::Veyra) => "Veyra",
        None => "Contested",
    }
}
fn code(id: usize) -> &'static str {
    ["A1", "A2", "V1", "V2"][id]
}
fn group(id: usize) -> &'static str {
    ["1st Rifles", "2nd Guard", "1st Lancers", "2nd Rifles"][id]
}
fn marker(side: Option<Country>) -> u32 {
    match side {
        Some(Country::Alder) => 0x175e59,
        Some(Country::Veyra) => 0x913f32,
        None => 0x805922,
    }
}
fn fill(r: Rect, c: u32) {
    draw_rectangle(r.x, r.y, r.w, r.h, color(c))
}
fn outline(r: Rect, w: f32, c: u32) {
    draw_rectangle_lines(r.x, r.y, r.w, r.h, w, color(c))
}
fn line(a: Vec2, b: Vec2, w: f32, c: u32) {
    draw_line(a.x, a.y, b.x, b.y, w, color(c))
}

struct Type {
    body: Font,
    bold: Font,
    serif: Font,
}
impl Type {
    fn load() -> Self {
        Self {
            body: load_ttf_font_from_bytes(include_bytes!(
                "../../../assets/fonts/LiberationSans-Regular.ttf"
            ))
            .unwrap(),
            bold: load_ttf_font_from_bytes(include_bytes!(
                "../../../assets/fonts/LiberationSans-Bold.ttf"
            ))
            .unwrap(),
            serif: load_ttf_font_from_bytes(include_bytes!(
                "../../../assets/fonts/LiberationSerif-Bold.ttf"
            ))
            .unwrap(),
        }
    }
}
fn text(font: &Font, s: &str, x: f32, y: f32, size: u16, c: u32) {
    let scale = (screen_width() / 1280.).min(screen_height() / 720.);
    let px = (size as f32 * scale).round().max(1.) as u16;
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: px,
            font_scale: size as f32 / px as f32,
            color: color(c),
            ..Default::default()
        },
    );
}
fn center(font: &Font, s: &str, x: f32, y: f32, size: u16, c: u32) {
    let w = measure_text(s, Some(font), size, 1.).width;
    text(font, s, x - w / 2., y, size, c);
}
fn button(font: &Font, m: Vec2, r: Rect, s: &str, on: bool) -> bool {
    let over = r.contains(m);
    fill(
        r,
        match (on, over) {
            (true, true) => 0xffdb94,
            (true, false) => BRASS,
            (false, true) => 0x496064,
            _ => 0x304346,
        },
    );
    if !on {
        outline(r, 1.5, 0x596a69)
    }
    center(
        font,
        s,
        r.x + r.w / 2.,
        r.y + r.h / 2. + 5.,
        15,
        if on { INK } else { LIGHT },
    );
    over && is_mouse_button_pressed(MouseButton::Left)
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Menu {
    None,
    Industry,
    Staff,
    Operations,
}
struct Desk {
    menu: Menu,
    terrain: bool,
    swap: bool,
    enter_diplomacy: bool,
    regional: bool,
    game: Campaign,
    cam: Camera,
    unit: usize,
    target: Id,
    speed: usize,
    elapsed: f32,
    supply: bool,
    reports: bool,
    summary: bool,
    history: usize,
    drag: Option<(Vec2, Vec2)>,
    note: String,
    notice: f64,
    switch: Option<Country>,
    save: PathBuf,
}
impl Desk {
    fn new(w: &World) -> Self {
        let regional = w.provinces().len() > 12;
        let save = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(if regional {
                "www-kestrel-region-v4.json"
            } else {
                "www-kestrel-map-v4.json"
            });
        Self {
            game: Campaign::operations(w, 4, Country::Alder),
            menu: Menu::None,
            terrain: false,
            regional,
            swap: false,
            enter_diplomacy: false,
            cam: Camera::new(VIEW),
            unit: 0,
            target: w.objective(),
            speed: 0,
            elapsed: 0.,
            supply: false,
            reports: false,
            summary: false,
            history: 0,
            drag: None,
            note: String::new(),
            notice: 0.,
            switch: None,
            save,
        }
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.note = s.into();
        self.notice = get_time() + 4.
    }
    fn replace(&mut self, w: &World, game: Campaign) {
        self.unit = game
            .units
            .iter()
            .find(|u| u.side == game.player && u.strength > 0)
            .map(|u| u.id)
            .unwrap_or(game.player.index() * 2);
        self.summary = game.hour == END;
        self.game = game;
        self.target = w.objective();
        self.elapsed = 0.;
        self.speed = 0;
        self.reports = false;
        self.switch = None;
        self.history = 0;
        self.cam.reset();
    }
    fn restart(&mut self, w: &World, side: Country) {
        self.replace(w, Campaign::operations(w, self.game.seed, side));
        self.notify(format!(
            "Commanding {side:?}. Capture Kestrel Crossing by H72."
        ));
    }
    fn change(&mut self, w: &World, side: Country) {
        if (self.game.hour != 0 || self.game.changes != [0, 0] || self.game.has_decisions())
            && self.switch != Some(side)
        {
            self.speed = 0;
            self.switch = Some(side);
            self.notify(format!(
                "Start over as {side:?}? Click {side:?} again to confirm."
            ));
        } else {
            self.restart(w, side)
        }
    }
    fn advance(&mut self, w: &World) {
        self.elapsed += get_frame_time().min(0.25) * [0., 1., 6.][self.speed];
        while self.elapsed >= 1. && self.game.hour < END {
            let cpu = self.game.player.other();
            let events = self.game.messages.len();
            let reports = self.game.battles.len();
            opponent::manage(&mut self.game, cpu);
            for (id, to) in opponent::plan(w, &self.game, cpu, Policy::Adaptive) {
                self.game.order(w, cpu, id, to).expect("legal plan");
            }
            self.game.tick(w);
            if self.game.hour == END {
                self.summary = true;
                self.drag = None;
            }
            if self.game.messages.len() > events {
                self.notify(self.game.messages.last().unwrap().clone())
            }
            if self.game.battles.len() > reports {
                self.history = 0;
                let b = self.game.battles.last().unwrap();
                self.notify(format!("H{}   Battle of {}   /   {} vs {} power   /   {}   ·   Open Reports for details",b.hour,w.province(b.site).unwrap().name,b.power[0],b.power[1],country(b.control)));
            }
            self.elapsed -= 1.;
        }
        if self.game.hour >= END {
            self.speed = 0;
            self.elapsed = 0.;
        }
    }
    fn pointer(&mut self, atlas: &Atlas, m: Vec2) -> Option<Id> {
        let hit = on_map(m);
        if is_mouse_button_pressed(MouseButton::Left) && hit {
            self.drag = Some((m, m))
        }
        if let Some((origin, last)) = self.drag {
            if is_mouse_button_down(MouseButton::Left) {
                if m.distance(origin) > 4. || last != origin {
                    self.cam.pan(m - last);
                    self.drag = Some((origin, m));
                }
            } else {
                self.drag = None;
                if origin == last
                    && m.distance(origin) <= 4.
                    && hit
                    && let Some(id) = atlas.pick(self.cam.unproject(m))
                {
                    self.target = id;
                    self.reports = false;
                    self.switch = None;
                    if let Some(u) = self
                        .game
                        .units
                        .iter()
                        .find(|u| u.at == id && u.side == self.game.player && u.strength > 0)
                    {
                        self.unit = u.id;
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::Home) {
            self.cam.reset()
        }
        if is_key_pressed(KeyCode::Space) {
            self.speed = usize::from(self.speed == 0)
        }
        let held = |k| u8::from(is_key_down(k)) as f32;
        let delta = vec2(
            held(KeyCode::Left) - held(KeyCode::Right),
            held(KeyCode::Up) - held(KeyCode::Down),
        );
        if delta != Vec2::ZERO {
            self.cam.pan(delta * get_frame_time() * 350.)
        }
        if hit {
            let wheel = mouse_wheel().1;
            if wheel != 0. {
                self.cam
                    .zoom_at(m, if wheel > 0. { 1.18 } else { 1. / 1.18 })
            }
            return atlas.pick(self.cam.unproject(m));
        }
        None
    }
}
fn on_map(m: Vec2) -> bool {
    VIEW.contains(m)
        && !LAYERS.contains(m)
        && !LENS.contains(m)
        && m.x < VIEW.w
        && m.y < VIEW.y + VIEW.h
}

// The window camera already inverts Y for screen output. Keep logical
// coordinates top-down, exactly as in the pointer transform.
fn screen_camera(size: Vec2, s: f32) -> Camera2D {
    Camera2D {
        target: vec2(640., 360.),
        zoom: vec2(2. * s / size.x, 2. * s / size.y),
        ..Default::default()
    }
}

fn campaign_frame(
    w: &World,
    a: &Atlas,
    d: &mut Desk,
    fonts: &Type,
    paper: &Texture2D,
    mouse: Vec2,
) {
    let menu = d.menu;
    let modal = d.summary || menu != Menu::None;
    let hovered = if modal { None } else { d.pointer(a, mouse) };
    let supply = d.game.forecast(w);
    let preview = d.game.preview(w, d.game.player, d.unit, d.target).ok();
    map::draw(w, a, d, fonts, paper, hovered, &supply, preview.as_ref());
    let input = if modal { vec2(-1., -1.) } else { mouse };
    panel::draw(w, d, fonts, input, hovered, &supply, preview.as_ref());
    match menu {
        Menu::Staff => staff::draw(d, fonts, mouse),
        Menu::Operations => operations::draw(w, d, fonts, mouse),
        Menu::Industry => industry::draw(d, fonts, mouse),
        Menu::None if modal => summary::draw(w, d, fonts, mouse),
        Menu::None => d.advance(w),
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Mode {
    Kestrel,
    ThreeValleys,
    ThreeValleysIntel,
    SkerryStrait,
}

pub async fn run() {
    let w = World::kestrel().expect("validated scenario");
    let a = Atlas::new(&w);
    let region = World::regional().expect("validated regional map");
    let regional_atlas = Atlas::new(&region);
    let three_valleys = Theater::three_valleys().expect("validated three-country scenario");
    let tv_sites: Vec<_> = three_valleys
        .provinces()
        .iter()
        .map(|p| (p.id, p.center))
        .collect();
    let tv_atlas = Atlas::from_sites(&tv_sites);
    let skerry = Theater::skerry_strait().expect("validated maritime scenario");
    let skerry_sites: Vec<_> = skerry
        .provinces()
        .iter()
        .map(|p| (p.id, p.center))
        .collect();
    let skerry_atlas = Atlas::from_sites(&skerry_sites);

    let mut campaigns = [Desk::new(&w), Desk::new(&region)];
    let mut tv_desk =
        theater_ui::TheaterDesk::new(&three_valleys, "www-three-valleys-v5.json", false);
    let mut tv_intel_desk =
        theater_ui::TheaterDesk::new(&three_valleys, "www-three-valleys-intel-v7.json", true);
    let mut skerry_desk = theater_ui::TheaterDesk::new(&skerry, "www-skerry-strait-v6.json", false);
    let mut active = usize::from(super::flag("--region"));
    let mut mode = if super::flag("--intel") || super::flag("--fog") {
        Mode::ThreeValleysIntel
    } else if super::flag("--maritime") || super::flag("--skerry") {
        Mode::SkerryStrait
    } else if super::flag("--diplomacy") || super::flag("--three-valleys") {
        Mode::ThreeValleys
    } else {
        Mode::Kestrel
    };
    let mut profile = super::flag("--profile-map").then(profiling::Profile::new);
    if profile.is_some() {
        mode = Mode::Kestrel;
        campaigns[active].speed = 2;
    }
    let fonts = Type::load();
    let paper = map::paper();
    let mut screen = Vec2::ZERO;
    let mut lesson: Option<tutorial::Lesson> = None;
    loop {
        let size = vec2(screen_width(), screen_height()).max(Vec2::ONE);
        let s = (size.x / 1280.).min(size.y / 720.);
        let offset = (size - vec2(1280., 720.) * s) * 0.5;
        let mouse = (Vec2::from(mouse_position()) - offset) / s;
        if screen != size {
            campaigns[active].cam.resize(VIEW);
            tv_desk.cam.resize(VIEW);
            tv_intel_desk.cam.resize(VIEW);
            skerry_desk.cam.resize(VIEW);
            screen = size;
        }
        clear_background(color(INK));
        set_camera(&screen_camera(size, s));

        match mode {
            Mode::ThreeValleys => {
                if get_time() >= tv_desk.notice {
                    tv_desk.switch = None;
                }
                theater_ui::frame(
                    &three_valleys,
                    &tv_atlas,
                    &mut tv_desk,
                    &fonts,
                    &paper,
                    mouse,
                );
                if tv_desk.exit_to_kestrel {
                    tv_desk.exit_to_kestrel = false;
                    mode = Mode::Kestrel;
                    campaigns[active]
                        .notify("Returned to Kestrel Crossing. Three Valleys is paused.");
                } else if tv_desk.switch_intel {
                    tv_desk.switch_intel = false;
                    mode = Mode::ThreeValleysIntel;
                    tv_intel_desk.notify(
                        "Intel & Fog (v7). Open Intel [I] for recon sweeps & coalition focus.",
                    );
                } else if tv_desk.switch_theater {
                    tv_desk.switch_theater = false;
                    mode = Mode::SkerryStrait;
                    skerry_desk.notify(
                        "Skerry Strait (v6). Open Air & Naval [N] for escorts, raiders & CAS.",
                    );
                }
            }
            Mode::ThreeValleysIntel => {
                if get_time() >= tv_intel_desk.notice {
                    tv_intel_desk.switch = None;
                }
                theater_ui::frame(
                    &three_valleys,
                    &tv_atlas,
                    &mut tv_intel_desk,
                    &fonts,
                    &paper,
                    mouse,
                );
                if tv_intel_desk.exit_to_kestrel {
                    tv_intel_desk.exit_to_kestrel = false;
                    mode = Mode::Kestrel;
                    campaigns[active]
                        .notify("Returned to Kestrel Crossing. Three Valleys Intel is paused.");
                } else if tv_intel_desk.switch_intel {
                    tv_intel_desk.switch_intel = false;
                    mode = Mode::ThreeValleys;
                    tv_desk.notify("Three Valleys (v5 standard). Intel & Fog paused.");
                } else if tv_intel_desk.switch_theater {
                    tv_intel_desk.switch_theater = false;
                    mode = Mode::SkerryStrait;
                    skerry_desk.notify(
                        "Skerry Strait (v6). Open Air & Naval [N] for escorts, raiders & CAS.",
                    );
                }
            }
            Mode::SkerryStrait => {
                if get_time() >= skerry_desk.notice {
                    skerry_desk.switch = None;
                }
                theater_ui::frame(
                    &skerry,
                    &skerry_atlas,
                    &mut skerry_desk,
                    &fonts,
                    &paper,
                    mouse,
                );
                if skerry_desk.exit_to_kestrel {
                    skerry_desk.exit_to_kestrel = false;
                    mode = Mode::Kestrel;
                    campaigns[active]
                        .notify("Returned to Kestrel Crossing. Skerry Strait is paused.");
                } else if skerry_desk.switch_theater {
                    skerry_desk.switch_theater = false;
                    mode = Mode::ThreeValleys;
                    tv_desk.notify("Three Valleys (v5). Skerry Strait is paused.");
                }
            }
            Mode::Kestrel => {
                let d = &mut campaigns[active];
                let (world, atlas) = if active == 0 {
                    (&w, &a)
                } else {
                    (&region, &regional_atlas)
                };
                if profile.is_some() && d.game.hour == END {
                    d.restart(world, d.game.player);
                    d.speed = 2;
                }
                if get_time() >= d.notice {
                    d.switch = None;
                }
                if let Some(session) = &mut lesson {
                    if session.draw(&w, &a, &fonts, &paper, mouse) {
                        lesson = None;
                        d.notify("Back to your campaign. Press Play to resume.");
                    }
                } else {
                    let open = d.menu == Menu::None
                        && !d.summary
                        && (is_key_pressed(KeyCode::F1)
                            || (tutorial::TAB.contains(mouse)
                                && is_mouse_button_pressed(MouseButton::Left)));
                    if open {
                        d.speed = 0;
                        d.drag = None;
                        lesson = Some(tutorial::Lesson::new(&w));
                    }
                    campaign_frame(world, atlas, d, &fonts, &paper, mouse);
                    if d.enter_diplomacy {
                        d.enter_diplomacy = false;
                        d.speed = 0;
                        mode = Mode::ThreeValleys;
                        tv_desk.notify(
                            "Three Valleys (3 countries). Open Diplomacy [D] or switch to Skerry Strait.",
                        );
                    } else if d.swap {
                        d.swap = false;
                        active = 1 - active;
                        campaigns[active].notify(if active == 1 {
                            "Regional campaign. The local campaign is paused."
                        } else {
                            "Local campaign. The regional campaign is paused."
                        });
                    }
                }
            }
        }
        // Mask the overscan if the window isn't 16:9.
        let margin = offset / s;
        for r in [
            Rect::new(-margin.x, -margin.y, margin.x, size.y / s),
            Rect::new(1280., -margin.y, margin.x, size.y / s),
            Rect::new(0., -margin.y, 1280., margin.y),
            Rect::new(0., 720., 1280., margin.y),
        ] {
            if r.w > 0. && r.h > 0. {
                fill(r, INK)
            }
        }
        set_default_camera();
        next_frame().await;
        if let Some(p) = &mut profile
            && p.sample(campaigns[active].terrain)
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_top_matches_input_at_both_resolutions() {
        use macroquad::camera::Camera as _;
        for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(960., 540.)] {
            let matrix = screen_camera(size, size.x / 1280.).matrix();
            for point in [vec2(835., 35.), vec2(213., 398.), vec2(1100., 527.)] {
                let ndc = matrix.transform_point3(point.extend(0.));
                let px = vec2(1. + ndc.x, 1. - ndc.y) * size * 0.5;
                assert!((px * 1280. / size.x - point).length() < 0.001);
            }
        }
    }

    #[test]
    fn overlays_and_inspector_cannot_be_map_orders() {
        for p in [
            vec2(56., 95.),
            vec2(891., 100.),
            vec2(950., 350.),
            vec2(1045., 605.),
            vec2(560., 666.),
            vec2(90., 26.),
        ] {
            assert!(!on_map(p))
        }
        assert!(on_map(vec2(445., 280.)));
    }
}
