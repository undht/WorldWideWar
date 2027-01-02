mod a11y_panel;
mod content_panel;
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
    accessibility::{self, AccessibilityPrefs, UiScale},
    campaign::{Campaign, END, SIDES},
    content,
    diplomacy::{LONG_END, MAX_CAMPAIGN_HOURS, MIN_CAMPAIGN_HOURS, Theater},
    locale::{Locale, LocaleCatalog},
    network::{self, Delivery},
    opponent::{self, Policy},
    world::{Country, ProvinceId as Id, World},
};
use geometry::{Atlas, Camera};
use macroquad::prelude::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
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

thread_local! {
    static A11Y_STATE: Cell<AccessibilityPrefs> = const {
        Cell::new(AccessibilityPrefs {
            scale: UiScale::Normal,
            high_contrast: false,
            non_color_cues: false,
            keyboard_hints: true,
        })
    };
}

fn a11y_prefs_path() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("www-accessibility.json")
}
fn set_a11y(prefs: AccessibilityPrefs) {
    A11Y_STATE.with(|c| c.set(prefs));
}
fn a11y() -> AccessibilityPrefs {
    A11Y_STATE.with(Cell::get)
}
fn ui_scale() -> f32 {
    a11y().scale.factor()
}
fn a11y_non_color() -> bool {
    a11y().non_color_cues
}
fn a11y_high_contrast() -> bool {
    a11y().high_contrast
}

fn color(c: u32) -> Color {
    let mapped = if a11y_high_contrast() {
        match c {
            INK => 0x050809,
            PANEL => 0x0e1417,
            LIGHT => 0xffffff,
            DIM => 0xe0e8ec,
            BRASS => 0xffe042,
            GREEN => 0x5fffe0,
            RED => 0xff7052,
            0x304346 => 0x162228,
            0x596a69 | 0x476065 => 0xd8e2e6,
            _ => c,
        }
    } else {
        c
    };
    Color::from_hex(mapped)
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
    loc: Locale,
}
impl Type {
    fn load(loc: Locale) -> Self {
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
            loc,
        }
    }
    fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.loc.tr(key)
    }
    fn fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        self.loc.fmt(key, args)
    }
    fn set_locale(&mut self, loc: Locale) {
        self.loc = loc;
    }
}
fn scaled_size(size: u16) -> u16 {
    (size as f32 * ui_scale()).round().max(1.) as u16
}
fn text_width(font: &Font, s: &str, size: u16) -> f32 {
    measure_text(s, Some(font), scaled_size(size), 1.).width
}
fn text_fit(font: &Font, s: &str, x: f32, y: f32, size: u16, max_w: f32, c: u32) {
    let mut eff = scaled_size(size);
    while eff > 10 && measure_text(s, Some(font), eff, 1.).width > max_w {
        eff -= 1;
    }
    let scale = (screen_width() / 1280.).min(screen_height() / 720.);
    let px = (eff as f32 * scale).round().max(1.) as u16;
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: px,
            font_scale: eff as f32 / px as f32,
            color: color(c),
            ..Default::default()
        },
    );
}
fn text(font: &Font, s: &str, x: f32, y: f32, size: u16, c: u32) {
    let eff = scaled_size(size);
    let scale = (screen_width() / 1280.).min(screen_height() / 720.);
    let px = (eff as f32 * scale).round().max(1.) as u16;
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: px,
            font_scale: eff as f32 / px as f32,
            color: color(c),
            ..Default::default()
        },
    );
}
fn center(font: &Font, s: &str, x: f32, y: f32, size: u16, c: u32) {
    let w = text_width(font, s, size);
    text(font, s, x - w / 2., y, size, c);
}
fn center_fit(font: &Font, s: &str, x: f32, y: f32, size: u16, max_w: f32, c: u32) {
    let mut eff = scaled_size(size);
    while eff > 10 && measure_text(s, Some(font), eff, 1.).width > max_w {
        eff -= 1;
    }
    let w = measure_text(s, Some(font), eff, 1.).width;
    let scale = (screen_width() / 1280.).min(screen_height() / 720.);
    let px = (eff as f32 * scale).round().max(1.) as u16;
    draw_text_ex(
        s,
        x - w / 2.,
        y,
        TextParams {
            font: Some(font),
            font_size: px,
            font_scale: eff as f32 / px as f32,
            color: color(c),
            ..Default::default()
        },
    );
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
        outline(r, if a11y_high_contrast() { 2.2 } else { 1.5 }, 0x596a69)
    }
    let mut eff = (15. * ui_scale()).round().max(10.) as u16;
    let max_w = (r.w - 8.).max(8.);
    while eff > 10 && measure_text(s, Some(font), eff, 1.).width > max_w {
        eff -= 1;
    }
    let w = measure_text(s, Some(font), eff, 1.).width;
    let scale = (screen_width() / 1280.).min(screen_height() / 720.);
    let px = (eff as f32 * scale).round().max(1.) as u16;
    draw_text_ex(
        s,
        r.x + (r.w - w) / 2.,
        r.y + r.h / 2. + (eff as f32 * 0.34),
        TextParams {
            font: Some(font),
            font_size: px,
            font_scale: eff as f32 / px as f32,
            color: color(if on { INK } else { LIGHT }),
            ..Default::default()
        },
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
    open_scenarios: bool,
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
    keyboard_focus: bool,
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
            open_scenarios: false,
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
            keyboard_focus: false,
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
                    self.keyboard_focus = false;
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
        if is_key_pressed(KeyCode::Home) || is_key_pressed(KeyCode::Key0) {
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
    fn keys(&mut self, w: &World, atlas: &Atlas, f: &Type) {
        if is_key_pressed(KeyCode::Tab) {
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            let ids: Vec<Id> = w.provinces().iter().map(|p| p.id).collect();
            if let Some(next) = accessibility::cycle_sorted(&ids, self.target, !shift) {
                self.target = next;
                self.keyboard_focus = true;
                self.reports = false;
                self.switch = None;
                let scr = self.cam.project(atlas.center(next));
                if !VIEW.contains(scr) {
                    self.cam.pan(VIEW.center() - scr);
                }
                if let Some(p) = w.province(next) {
                    self.notify(format!("Selected {} ({})", p.name, next.0));
                }
            }
        }
        let side = self.game.player;
        let units = [side.index() * 2, side.index() * 2 + 1];
        if is_key_pressed(KeyCode::Key1) {
            self.unit = units[0];
        } else if is_key_pressed(KeyCode::Key2) {
            self.unit = units[1];
        } else if is_key_pressed(KeyCode::LeftBracket) {
            if let Some(u) = accessibility::cycle_sorted(&units, self.unit, false) {
                self.unit = u;
            }
        } else if is_key_pressed(KeyCode::RightBracket)
            && let Some(u) = accessibility::cycle_sorted(&units, self.unit, true)
        {
            self.unit = u;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::O) {
            match self.game.order(w, side, self.unit, self.target) {
                Ok(()) => {
                    let pname = w.province(self.target).map_or("?", |p| p.name.as_str());
                    self.notify(format!(
                        "{} ordered to {pname}. Press Space to advance.",
                        code(self.unit)
                    ));
                }
                Err(e) => self.notify(e),
            }
        }
        if (is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::X))
            && self.game.cancel(side, self.unit).is_ok()
        {
            self.notify(format!("{} order cancelled.", code(self.unit)));
        }
        if is_key_pressed(KeyCode::F) {
            self.speed = if self.speed == 2 { 1 } else { 2 };
        }
        if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
            self.cam.zoom_at(VIEW.center(), 1.25);
        }
        if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
            self.cam.zoom_at(VIEW.center(), 0.8);
        }
        if is_key_pressed(KeyCode::V) {
            if !self.supply && !self.terrain {
                self.supply = true;
            } else if self.supply {
                self.supply = false;
                self.terrain = true;
            } else {
                self.terrain = false;
            }
        }
        if is_key_pressed(KeyCode::R) {
            self.reports = !self.reports;
            if self.reports {
                self.speed = 0;
                self.history = 0;
            }
        }
        if is_key_pressed(KeyCode::K) {
            panel::save_campaign(self, f);
        }
    }
}
fn on_map(m: Vec2) -> bool {
    VIEW.contains(m)
        && !LAYERS.contains(m)
        && !LENS.contains(m)
        && !panel::SCENARIOS_BTN.contains(m)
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
    overlay_open: bool,
) {
    let menu = d.menu;
    let modal = overlay_open || d.summary || menu != Menu::None;
    let hovered = if modal {
        None
    } else {
        d.keys(w, a, fonts);
        d.pointer(a, mouse)
    };
    let supply = d.game.forecast(w);
    let preview = d.game.preview(w, d.game.player, d.unit, d.target).ok();
    map::draw(w, a, d, fonts, paper, hovered, &supply, preview.as_ref());
    let input = if modal { vec2(-1., -1.) } else { mouse };
    panel::draw(w, d, fonts, input, hovered, &supply, preview.as_ref());
    if overlay_open {
        return;
    }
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
    Narvik1940,
    Meuse1940,
    CustomMod,
    Multiplayer,
}

fn atlas_for_theater(t: &Theater) -> Atlas {
    let sites: Vec<_> = t.provinces().iter().map(|p| (p.id, p.center)).collect();
    Atlas::from_sites(&sites)
}

fn build_locale(code: &str, mod_locales: &BTreeMap<String, LocaleCatalog>) -> Locale {
    let mut loc = Locale::builtin(code).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    if let Some(ov) = mod_locales.get(code) {
        loc.merge_overrides(ov);
    }
    if let Some(loc_path) = super::arg_value("--locale") {
        let path = Path::new(&loc_path);
        match content::validate_locale_file(path, &loc, false) {
            Ok(cat) => loc.merge_overrides(&cat),
            Err(report) => {
                eprintln!("{report}");
                std::process::exit(1);
            }
        }
    }
    loc
}

type ModBundle = (
    Theater,
    Atlas,
    theater_ui::TheaterDesk,
    BTreeMap<String, LocaleCatalog>,
    String,
);

fn load_mod_bundle(dir: &Path) -> Result<ModBundle, content::ValidationReport> {
    let loaded = content::load_mod_pack(dir)?;
    let atlas = atlas_for_theater(&loaded.theater);
    let save_name = format!("www-mod-{}-v7.json", loaded.manifest.id);
    let mut desk = theater_ui::TheaterDesk::new(&loaded.theater, &save_name, true);
    desk.is_standalone = true;
    desk.notify(format!(
        "{} (mod v{}) loaded.",
        loaded.manifest.name, loaded.manifest.version
    ));
    let label = format!("{} (Mod)", loaded.manifest.name);
    Ok((loaded.theater, atlas, desk, loaded.locales, label))
}

fn load_scenario_bundle(path: &Path) -> Result<ModBundle, content::ValidationReport> {
    let theater = content::validate_theater_file(path)?;
    let atlas = atlas_for_theater(&theater);
    let slug: String = theater
        .name()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let intel = theater.metadata().is_some_and(|m| m.default_intel);
    let ver = if intel {
        7
    } else if theater.has_maritime() {
        6
    } else {
        5
    };
    let save_name = format!("www-scenario-{slug}-v{ver}.json");
    let mut desk = theater_ui::TheaterDesk::new(&theater, &save_name, intel);
    desk.is_standalone = true;
    let label = theater.name().to_owned();
    Ok((theater, atlas, desk, BTreeMap::new(), label))
}

pub async fn run() {
    let w = World::kestrel().expect("validated scenario");
    let a = Atlas::new(&w);
    let region = World::regional().expect("validated regional map");
    let regional_atlas = Atlas::new(&region);
    let three_valleys = Theater::three_valleys().expect("validated three-country scenario");
    let tv_atlas = atlas_for_theater(&three_valleys);
    let skerry = Theater::skerry_strait().expect("validated maritime scenario");
    let skerry_atlas = atlas_for_theater(&skerry);
    let narvik = Theater::narvik_1940().expect("validated Narvik 1940 scenario");
    let narvik_atlas = atlas_for_theater(&narvik);
    let meuse = Theater::low_countries_1940().expect("validated Meuse & Scheldt 1940 scenario");
    let meuse_atlas = atlas_for_theater(&meuse);

    let mut custom_bundle: Option<(Theater, Atlas, theater_ui::TheaterDesk, String)> = None;
    let mut mp_bundle: Option<(Theater, Atlas, theater_ui::TheaterDesk)> = None;
    let mut mod_locales: BTreeMap<String, LocaleCatalog> = BTreeMap::new();
    let mut cli_custom_mode = false;
    let mut cli_mp_mode = false;
    if let Some(conn_str) = super::arg_value("--connect") {
        use frontier::diplomacy::CountryId;
        use frontier::net::NetClient;
        let addr: std::net::SocketAddr = conn_str.parse().unwrap_or_else(|e| {
            eprintln!("Invalid --connect address '{conn_str}': {e}");
            std::process::exit(1);
        });
        let req_country = super::arg_value("--country")
            .and_then(|s| s.parse::<u32>().ok())
            .map(CountryId);
        let name = super::arg_value("--name")
            .unwrap_or_else(|| format!("Desktop-{}", std::env::consts::OS));
        let token = super::arg_value("--token")
            .unwrap_or_else(|| format!("tok-{name}-{}", std::process::id()));
        match NetClient::connect(addr, &name, req_country, &token) {
            Ok((client, t)) => {
                let at = atlas_for_theater(&t);
                let desk = theater_ui::TheaterDesk::new_multiplayer(&t, client, addr, name, token);
                mp_bundle = Some((t, at, desk));
                cli_mp_mode = true;
            }
            Err(err) => {
                eprintln!("Multiplayer connect failed: {err}");
                std::process::exit(1);
            }
        }
    } else if let Some(mod_dir) = super::arg_value("--mod") {
        match load_mod_bundle(Path::new(&mod_dir)) {
            Ok((t, at, desk, locs, lbl)) => {
                mod_locales = locs;
                custom_bundle = Some((t, at, desk, lbl));
                cli_custom_mode = true;
            }
            Err(report) => {
                eprintln!("{report}");
                std::process::exit(1);
            }
        }
    } else if let Some(scen_path) = super::arg_value("--scenario") {
        match load_scenario_bundle(Path::new(&scen_path)) {
            Ok((t, at, desk, locs, lbl)) => {
                mod_locales = locs;
                custom_bundle = Some((t, at, desk, lbl));
                cli_custom_mode = true;
            }
            Err(report) => {
                eprintln!("{report}");
                std::process::exit(1);
            }
        }
    }

    let mut prefs = AccessibilityPrefs::load_from(&a11y_prefs_path()).unwrap_or_default();
    if super::flag("--a11y") {
        prefs.scale = UiScale::Large;
        prefs.high_contrast = true;
        prefs.non_color_cues = true;
    }
    if let Some(sc_str) = super::arg_value("--ui-scale") {
        match UiScale::from_cli(&sc_str) {
            Some(sc) => prefs.scale = sc,
            None => {
                eprintln!("Invalid --ui-scale '{sc_str}' (use: 100, 115, 130)");
                std::process::exit(1);
            }
        }
    }
    if super::flag("--high-contrast") {
        prefs.high_contrast = true;
    }
    if super::flag("--non-color") {
        prefs.non_color_cues = true;
    }
    set_a11y(prefs);

    let startup_hours: u32 = if let Some(h_str) = super::arg_value("--hours") {
        let h: u32 = h_str.parse().unwrap_or_else(|_| {
            eprintln!("Invalid --hours '{h_str}'");
            std::process::exit(1);
        });
        if !(MIN_CAMPAIGN_HOURS..=MAX_CAMPAIGN_HOURS).contains(&h) {
            eprintln!("--hours must be between {MIN_CAMPAIGN_HOURS} and {MAX_CAMPAIGN_HOURS}");
            std::process::exit(1);
        }
        h
    } else if super::flag("--long") {
        LONG_END
    } else {
        END
    };
    let save_for = |base: &str, ver: u8, hrs: u32| -> String {
        if hrs == END {
            format!("www-{base}-v{ver}.json")
        } else {
            format!("www-{base}-{hrs}h-v{ver}.json")
        }
    };

    let mut campaigns = [Desk::new(&w), Desk::new(&region)];
    let mut tv_desk = theater_ui::TheaterDesk::new_with_duration(
        &three_valleys,
        &save_for("three-valleys", 5, startup_hours),
        false,
        startup_hours,
    );
    let mut tv_intel_desk = theater_ui::TheaterDesk::new_with_duration(
        &three_valleys,
        &save_for("three-valleys-intel", 7, startup_hours),
        true,
        startup_hours,
    );
    let mut skerry_desk = theater_ui::TheaterDesk::new_with_duration(
        &skerry,
        &save_for("skerry-strait", 6, startup_hours),
        false,
        startup_hours,
    );
    let mut narvik_desk = theater_ui::TheaterDesk::new_with_duration(
        &narvik,
        &save_for("narvik-1940", 7, startup_hours),
        true,
        startup_hours,
    );
    narvik_desk.is_standalone = true;
    let mut meuse_desk = theater_ui::TheaterDesk::new_with_duration(
        &meuse,
        &save_for("meuse-scheldt-1940", 7, startup_hours),
        true,
        startup_hours,
    );
    meuse_desk.is_standalone = true;

    let mut active = usize::from(super::flag("--region"));
    let mut mode = if cli_mp_mode {
        Mode::Multiplayer
    } else if cli_custom_mode {
        Mode::CustomMod
    } else if super::flag("--narvik") {
        Mode::Narvik1940
    } else if super::flag("--meuse") || super::flag("--low-countries") {
        Mode::Meuse1940
    } else if super::flag("--intel") || super::flag("--fog") {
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
    let start_lang = super::arg_value("--lang").unwrap_or_else(|| "en".into());
    let mut fonts = Type::load(build_locale(&start_lang, &mod_locales));
    let paper = map::paper();
    let mut screen = Vec2::ZERO;
    let mut lesson: Option<tutorial::Lesson> = None;
    let mut content_ui = content_panel::ContentOverlay {
        long_mode: startup_hours > END,
        ..Default::default()
    };
    let mut a11y_ui = a11y_panel::A11yOverlay::default();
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
            narvik_desk.cam.resize(VIEW);
            meuse_desk.cam.resize(VIEW);
            if let Some((_, _, desk, _)) = &mut custom_bundle {
                desk.cam.resize(VIEW);
            }
            if let Some((_, _, desk)) = &mut mp_bundle {
                desk.cam.resize(VIEW);
            }
            screen = size;
        }
        clear_background(color(INK));
        set_camera(&screen_camera(size, s));

        if !content_ui.open && !a11y_ui.open && lesson.is_none() && is_key_pressed(KeyCode::L) {
            let next = if fonts.loc.code() == "es" { "en" } else { "es" };
            fonts.set_locale(build_locale(next, &mod_locales));
        }
        let mut opened_a11y_this_frame = false;
        if !content_ui.open
            && !a11y_ui.open
            && lesson.is_none()
            && (is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::F2))
        {
            campaigns[active].speed = 0;
            tv_desk.speed = 0;
            tv_intel_desk.speed = 0;
            skerry_desk.speed = 0;
            narvik_desk.speed = 0;
            meuse_desk.speed = 0;
            if let Some((_, _, desk, _)) = &mut custom_bundle {
                desk.speed = 0;
            }
            a11y_ui.open = true;
            opened_a11y_this_frame = true;
        }
        let open_overlay = content_ui.open || a11y_ui.open;
        let frame_mouse = if open_overlay { vec2(-1., -1.) } else { mouse };

        let mut want_scenarios = false;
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
                    frame_mouse,
                    open_overlay,
                );
                if tv_desk.open_scenarios {
                    tv_desk.open_scenarios = false;
                    want_scenarios = true;
                } else if tv_desk.exit_to_kestrel {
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
                    frame_mouse,
                    open_overlay,
                );
                if tv_intel_desk.open_scenarios {
                    tv_intel_desk.open_scenarios = false;
                    want_scenarios = true;
                } else if tv_intel_desk.exit_to_kestrel {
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
                    frame_mouse,
                    open_overlay,
                );
                if skerry_desk.open_scenarios {
                    skerry_desk.open_scenarios = false;
                    want_scenarios = true;
                } else if skerry_desk.exit_to_kestrel {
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
            Mode::Narvik1940 => {
                if get_time() >= narvik_desk.notice {
                    narvik_desk.switch = None;
                }
                theater_ui::frame(
                    &narvik,
                    &narvik_atlas,
                    &mut narvik_desk,
                    &fonts,
                    &paper,
                    frame_mouse,
                    open_overlay,
                );
                if narvik_desk.open_scenarios {
                    narvik_desk.open_scenarios = false;
                    want_scenarios = true;
                } else if narvik_desk.exit_to_kestrel {
                    narvik_desk.exit_to_kestrel = false;
                    mode = Mode::Kestrel;
                    campaigns[active].notify("Returned to Kestrel Crossing. Narvik 1940 paused.");
                }
            }
            Mode::Meuse1940 => {
                if get_time() >= meuse_desk.notice {
                    meuse_desk.switch = None;
                }
                theater_ui::frame(
                    &meuse,
                    &meuse_atlas,
                    &mut meuse_desk,
                    &fonts,
                    &paper,
                    frame_mouse,
                    open_overlay,
                );
                if meuse_desk.open_scenarios {
                    meuse_desk.open_scenarios = false;
                    want_scenarios = true;
                } else if meuse_desk.exit_to_kestrel {
                    meuse_desk.exit_to_kestrel = false;
                    mode = Mode::Kestrel;
                    campaigns[active]
                        .notify("Returned to Kestrel Crossing. Meuse & Scheldt paused.");
                }
            }
            Mode::CustomMod => {
                if let Some((t, at, desk, _)) = &mut custom_bundle {
                    if get_time() >= desk.notice {
                        desk.switch = None;
                    }
                    theater_ui::frame(t, at, desk, &fonts, &paper, frame_mouse, open_overlay);
                    if desk.open_scenarios {
                        desk.open_scenarios = false;
                        want_scenarios = true;
                    } else if desk.exit_to_kestrel {
                        desk.exit_to_kestrel = false;
                        mode = Mode::Kestrel;
                        campaigns[active].notify("Returned to Kestrel Crossing. Mod paused.");
                    }
                } else {
                    mode = Mode::Kestrel;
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
                    let open_tut = !open_overlay
                        && d.menu == Menu::None
                        && !d.summary
                        && (is_key_pressed(KeyCode::F1)
                            || (tutorial::TAB.contains(mouse)
                                && is_mouse_button_pressed(MouseButton::Left)));
                    if open_tut {
                        d.speed = 0;
                        d.drag = None;
                        lesson = Some(tutorial::Lesson::new(&w));
                    }
                    if !open_overlay && d.menu == Menu::None && !d.summary && d.open_scenarios {
                        d.open_scenarios = false;
                        want_scenarios = true;
                    }
                    campaign_frame(world, atlas, d, &fonts, &paper, frame_mouse, open_overlay);
                    if d.open_scenarios {
                        d.open_scenarios = false;
                        want_scenarios = true;
                    } else if d.enter_diplomacy {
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
            Mode::Multiplayer => {
                if let Some((t, at, desk)) = &mut mp_bundle {
                    if get_time() >= desk.notice {
                        desk.switch = None;
                    }
                    theater_ui::frame(t, at, desk, &fonts, &paper, frame_mouse, open_overlay);
                    if desk.open_scenarios {
                        desk.open_scenarios = false;
                        want_scenarios = true;
                    } else if desk.exit_to_kestrel {
                        desk.exit_to_kestrel = false;
                        mode = Mode::Kestrel;
                        campaigns[active].notify("Left multiplayer view. Connection remains open.");
                    }
                } else {
                    mode = Mode::Kestrel;
                }
            }
        }
        if want_scenarios && !open_overlay {
            campaigns[active].speed = 0;
            tv_desk.speed = 0;
            tv_intel_desk.speed = 0;
            skerry_desk.speed = 0;
            narvik_desk.speed = 0;
            meuse_desk.speed = 0;
            if let Some((_, _, desk, _)) = &mut custom_bundle {
                desk.speed = 0;
            }
            content_ui.open = true;
        }
        if content_ui.open {
            let current = match mode {
                Mode::Kestrel if active == 0 => content_panel::LaunchTarget::KestrelLocal,
                Mode::Kestrel => content_panel::LaunchTarget::KestrelRegional,
                Mode::ThreeValleys => content_panel::LaunchTarget::ThreeValleys,
                Mode::SkerryStrait => content_panel::LaunchTarget::SkerryStrait,
                Mode::ThreeValleysIntel => content_panel::LaunchTarget::ThreeValleysIntel,
                Mode::Narvik1940 => content_panel::LaunchTarget::Narvik1940,
                Mode::Meuse1940 => content_panel::LaunchTarget::Meuse1940,
                Mode::CustomMod | Mode::Multiplayer => {
                    content_panel::LaunchTarget::ExampleOrCustomMod
                }
            };
            let mod_lbl = custom_bundle.as_ref().map(|b| b.3.as_str());
            let act = content_panel::draw(&mut content_ui, current, mod_lbl, &fonts, mouse);
            if let Some(lang) = act.set_lang {
                fonts.set_locale(build_locale(lang, &mod_locales));
            }
            if act.open_a11y {
                a11y_ui.open = true;
                opened_a11y_this_frame = true;
            }
            if let Some(target) = act.launch {
                let desired_h = if content_ui.long_mode { LONG_END } else { END };
                match target {
                    content_panel::LaunchTarget::KestrelLocal => {
                        active = 0;
                        mode = Mode::Kestrel;
                    }
                    content_panel::LaunchTarget::KestrelRegional => {
                        active = 1;
                        mode = Mode::Kestrel;
                    }
                    content_panel::LaunchTarget::ThreeValleys => {
                        if tv_desk.game.end_hour != desired_h {
                            tv_desk = theater_ui::TheaterDesk::new_with_duration(
                                &three_valleys,
                                &save_for("three-valleys", 5, desired_h),
                                false,
                                desired_h,
                            );
                        }
                        mode = Mode::ThreeValleys;
                    }
                    content_panel::LaunchTarget::SkerryStrait => {
                        if skerry_desk.game.end_hour != desired_h {
                            skerry_desk = theater_ui::TheaterDesk::new_with_duration(
                                &skerry,
                                &save_for("skerry-strait", 6, desired_h),
                                false,
                                desired_h,
                            );
                        }
                        mode = Mode::SkerryStrait;
                    }
                    content_panel::LaunchTarget::ThreeValleysIntel => {
                        if tv_intel_desk.game.end_hour != desired_h {
                            tv_intel_desk = theater_ui::TheaterDesk::new_with_duration(
                                &three_valleys,
                                &save_for("three-valleys-intel", 7, desired_h),
                                true,
                                desired_h,
                            );
                        }
                        mode = Mode::ThreeValleysIntel;
                    }
                    content_panel::LaunchTarget::Narvik1940 => {
                        if narvik_desk.game.end_hour != desired_h {
                            narvik_desk = theater_ui::TheaterDesk::new_with_duration(
                                &narvik,
                                &save_for("narvik-1940", 7, desired_h),
                                true,
                                desired_h,
                            );
                            narvik_desk.is_standalone = true;
                        }
                        mode = Mode::Narvik1940;
                        narvik_desk.notify(format!(
                            "Narvik 1940 ({desired_h}h, v7). Allied Norway & Britain vs Germany."
                        ));
                    }
                    content_panel::LaunchTarget::Meuse1940 => {
                        if meuse_desk.game.end_hour != desired_h {
                            meuse_desk = theater_ui::TheaterDesk::new_with_duration(
                                &meuse,
                                &save_for("meuse-scheldt-1940", 7, desired_h),
                                true,
                                desired_h,
                            );
                            meuse_desk.is_standalone = true;
                        }
                        mode = Mode::Meuse1940;
                        meuse_desk.notify(format!(
                            "Meuse & Scheldt 1940 ({desired_h}h, v7). Western Allies vs Germany."
                        ));
                    }
                    content_panel::LaunchTarget::ExampleOrCustomMod => {
                        if custom_bundle.is_none() {
                            match load_mod_bundle(Path::new("mods/example_baltic_1939")) {
                                Ok((t, at, desk, locs, lbl)) => {
                                    mod_locales = locs;
                                    let cur_code = fonts.loc.code().to_owned();
                                    fonts.set_locale(build_locale(&cur_code, &mod_locales));
                                    custom_bundle = Some((t, at, desk, lbl));
                                }
                                Err(rep) => {
                                    content_ui.record_report(
                                        &fonts,
                                        &rep,
                                        "mods/example_baltic_1939/",
                                    );
                                    content_ui.open = true;
                                }
                            }
                        }
                        if custom_bundle.is_some() {
                            mode = Mode::CustomMod;
                        }
                    }
                }
            }
            if act.close {
                content_ui.open = false;
            }
        }
        if a11y_ui.open && !opened_a11y_this_frame {
            let act = a11y_panel::draw(&mut a11y_ui, &fonts, mouse);
            if let Some(next_prefs) = act.prefs_changed {
                set_a11y(next_prefs);
            }
            if let Some(lang) = act.set_lang {
                fonts.set_locale(build_locale(lang, &mod_locales));
            }
            if act.start_tutorial {
                active = 0;
                mode = Mode::Kestrel;
                campaigns[0].speed = 0;
                campaigns[0].drag = None;
                lesson = Some(tutorial::Lesson::new(&w));
            }
            if act.close {
                a11y_ui.open = false;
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
            vec2(833., 613.),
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
