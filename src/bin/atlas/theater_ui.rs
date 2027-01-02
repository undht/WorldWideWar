//! Data-driven multi-country desktop view for v5 diplomacy campaigns
//! (Three Valleys), v6 maritime/air campaigns (Skerry Strait), and v7
//! intelligence/fog-of-war/coalition campaigns.
use super::diplomacy_panel;
use super::intel_panel;
use super::maritime_panel;
use super::*;
use frontier::{
    diplomacy::{
        AirMissionKind, AirZone, CountryId, DiplomacyAction, DiplomaticCampaign, IntelView,
        Theater, TradeGood, UnitId, ai,
    },
    industry::{IndustryOrder, Product},
    net::{ClientEvent, NetClient},
    network::{self, Delivery, Weather},
    staff::{Doctrine, Kit, Technology},
    world::{ProvinceId, Terrain},
};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;

#[derive(Copy, Clone, PartialEq, Eq)]
pub(super) enum TheaterMenu {
    None,
    Diplomacy,
    Maritime,
    Intel,
    Industry,
    Staff,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(super) enum DiploTab {
    Relations,
    Trade,
    Peace,
}

pub(super) struct TheaterDesk {
    pub menu: TheaterMenu,
    pub diplo_tab: DiploTab,
    pub terrain: bool,
    pub supply: bool,
    pub exit_to_kestrel: bool,
    pub switch_theater: bool,
    pub switch_intel: bool,
    pub open_scenarios: bool,
    pub is_standalone: bool,
    pub game: DiplomaticCampaign,
    pub cam: Camera,
    pub unit: UnitId,
    pub target: ProvinceId,
    pub speed: usize,
    pub elapsed: f32,
    pub reports: bool,
    pub summary: bool,
    pub history: usize,
    pub drag: Option<(Vec2, Vec2)>,
    pub note: String,
    pub notice: f64,
    pub switch: Option<CountryId>,
    pub save: PathBuf,
    // Interactive composer state for Trade & Peace conference UI.
    pub trade_partner: CountryId,
    pub trade_give: TradeGood,
    pub trade_give_amt: u32,
    pub trade_want: TradeGood,
    pub trade_want_amt: u32,
    pub peace_transfers: BTreeSet<ProvinceId>,
    // Interactive planner state for v6 Air & Naval UI.
    pub air_zone: Option<AirZone>,
    pub air_kind: AirMissionKind,
    // Optional Step 22 multiplayer session state.
    pub mp_country: Option<CountryId>,
    pub mp_client: Option<NetClient>,
    pub mp_addr: Option<SocketAddr>,
    pub mp_name: String,
    pub mp_token: String,
    pub keyboard_focus: bool,
}

impl TheaterDesk {
    pub(super) fn new(t: &Theater, save_file: &str, enable_intel: bool) -> Self {
        Self::new_with_duration(t, save_file, enable_intel, t.duration_hours())
    }

    pub(super) fn new_with_duration(
        t: &Theater,
        save_file: &str,
        enable_intel: bool,
        end_hour: u32,
    ) -> Self {
        let player = t.countries()[0].id;
        let partner = t.countries()[1].id;
        let unit = t
            .units()
            .iter()
            .find(|u| u.owner == player)
            .map_or(t.units()[0].id, |u| u.id);
        let target = t
            .provinces()
            .iter()
            .find(|p| p.owner != player)
            .map_or(t.provinces()[0].id, |p| p.id);
        let save = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(save_file);
        let game = DiplomaticCampaign::new_with_duration(t, 4, player, enable_intel, end_hour);
        let note = if enable_intel {
            "Intel & Fog (v7): open Intel [I] for recon sweeps & coalition focus."
        } else if t.has_maritime() {
            "Skerry Strait: open Air & Naval [N] for escorts, raiders & air wings, or Diplomacy [D]."
        } else {
            "Three Valleys: open Diplomacy [D] to ally, trade, fight and settle peace."
        };
        Self {
            menu: TheaterMenu::None,
            diplo_tab: DiploTab::Relations,
            terrain: false,
            supply: false,
            exit_to_kestrel: false,
            switch_theater: false,
            switch_intel: false,
            open_scenarios: false,
            is_standalone: false,
            game,
            cam: Camera::new(VIEW),
            unit,
            target,
            speed: 0,
            elapsed: 0.,
            reports: false,
            summary: false,
            history: 0,
            drag: None,
            note: note.into(),
            notice: 0.,
            switch: None,
            save,
            trade_partner: partner,
            trade_give: TradeGood::Cloth,
            trade_give_amt: 1,
            trade_want: TradeGood::Steel,
            trade_want_amt: 1,
            peace_transfers: BTreeSet::new(),
            air_zone: t.sea_lanes().first().map(|l| AirZone::SeaLane(l.id)),
            air_kind: AirMissionKind::AirSuperiority,
            mp_country: None,
            mp_client: None,
            mp_addr: None,
            mp_name: String::new(),
            mp_token: String::new(),
            keyboard_focus: false,
        }
    }

    pub(super) fn new_multiplayer(
        t: &Theater,
        client: NetClient,
        addr: SocketAddr,
        name: String,
        token: String,
    ) -> Self {
        let country = client.assigned_country();
        let save_file = format!("www-mp-{}-{}.json", client.scenario().slug(), country.0);
        let mut desk = Self::new(t, &save_file, client.game().intel.is_some());
        desk.is_standalone = true;
        desk.mp_country = Some(country);
        desk.game = client.game().clone();
        desk.speed = client.speed();
        desk.unit = desk
            .game
            .units
            .iter()
            .find(|u| u.owner == country && u.strength > 0)
            .or_else(|| desk.game.units.iter().find(|u| u.owner == country))
            .map_or(t.units()[0].id, |u| u.id);
        desk.target = t
            .provinces()
            .iter()
            .find(|p| p.owner != country)
            .map_or(t.provinces()[0].id, |p| p.id);
        desk.trade_partner = t
            .countries()
            .iter()
            .map(|c| c.id)
            .find(|&id| id != country)
            .unwrap_or(country);
        desk.mp_addr = Some(addr);
        desk.mp_name = name;
        desk.mp_token = token;
        desk.mp_client = Some(client);
        desk.notify("Connected to multiplayer server. Orders sync via SHA-256.");
        desk
    }

    pub(super) fn is_mp(&self) -> bool {
        self.mp_client.is_some()
    }

    pub(super) fn local_player(&self) -> CountryId {
        self.mp_country.unwrap_or(self.game.player)
    }

    pub(super) fn submit_action(
        &mut self,
        t: &Theater,
        action: DiplomacyAction,
    ) -> Result<(), String> {
        if let Some(client) = &mut self.mp_client {
            client.submit_command(action).map(|_| ())
        } else {
            let actor = self.local_player();
            self.game.apply(t, actor, action)
        }
    }

    pub(super) fn set_speed_ui(&mut self, speed: usize) {
        if let Some(client) = &mut self.mp_client {
            if let Err(e) = client.set_speed(speed) {
                self.notify(format!("Cannot set speed: {e}"));
            }
        } else {
            self.speed = speed;
        }
    }

    pub(super) fn reconnect_mp(&mut self, _t: &Theater) {
        let Some(addr) = self.mp_addr else {
            return;
        };
        match NetClient::connect(addr, &self.mp_name, self.mp_country, &self.mp_token) {
            Ok((client, _)) => {
                self.game = client.game().clone();
                self.speed = client.speed();
                let h = self.game.hour;
                self.mp_client = Some(client);
                self.notify(format!("Reconnected at H{h} · SHA-256 verified."));
            }
            Err(e) => self.notify(format!("Reconnect failed: {e}")),
        }
    }

    pub(super) fn notify(&mut self, s: impl Into<String>) {
        self.note = s.into();
        self.notice = get_time() + 4.5;
    }

    fn replace(&mut self, t: &Theater, game: DiplomaticCampaign) {
        let player = self.mp_country.unwrap_or(game.player);
        self.unit = game
            .units
            .iter()
            .find(|u| u.owner == player && u.strength > 0)
            .or_else(|| game.units.iter().find(|u| u.owner == player))
            .map_or(t.units()[0].id, |u| u.id);
        self.summary = game.hour == game.end_hour;
        self.game = game;
        self.elapsed = 0.;
        self.speed = 0;
        self.reports = false;
        self.switch = None;
        self.history = 0;
        self.peace_transfers.clear();
        self.cam.reset();
    }

    fn restart(&mut self, t: &Theater, side: CountryId) {
        if self.is_mp() {
            self.reconnect_mp(t);
            return;
        }
        let fresh = DiplomaticCampaign::new_with_duration(
            t,
            self.game.seed,
            side,
            self.game.intel.is_some(),
            self.game.end_hour,
        );
        self.replace(t, fresh);
        let name = t.country(side).map_or("?", |c| c.name.as_str());
        self.notify(format!(
            "Commanding {name}. Open Diplomacy [D] to negotiate alliances, trade or war."
        ));
    }

    fn change(&mut self, t: &Theater, side: CountryId) {
        if self.is_mp() {
            self.notify("Seat assigned by server.");
            return;
        }
        if (self.game.hour != 0 || self.game.has_decisions()) && self.switch != Some(side) {
            self.speed = 0;
            self.switch = Some(side);
            let name = t.country(side).map_or("?", |c| c.name.as_str());
            self.notify(format!(
                "Start over as {name}? Click {name} again to confirm."
            ));
        } else {
            self.restart(t, side);
        }
    }

    fn advance(&mut self, t: &Theater) {
        if let Some(client) = &mut self.mp_client {
            let events = client.poll(t);
            let mut msg_to_show = None;
            let mut changed = false;
            for ev in events {
                match ev {
                    ClientEvent::TickAdvanced { .. } | ClientEvent::Synced { .. } => {
                        changed = true;
                    }
                    ClientEvent::CommandRejected { reason, .. } => {
                        msg_to_show = Some(format!("Server rejected: {reason}"));
                    }
                    ClientEvent::DesyncDetected { hour, .. } => {
                        msg_to_show =
                            Some(format!("Desync detected at H{hour}; requesting resync..."));
                    }
                    ClientEvent::LobbyUpdated { speed } => {
                        self.speed = speed;
                    }
                    ClientEvent::Disconnected(reason) => {
                        msg_to_show = Some(format!("Disconnected: {reason}"));
                    }
                    ClientEvent::CommandAck { .. } => {}
                }
            }
            if changed {
                let prev_battles = self.game.battles.len();
                self.game = client.game().clone();
                if self.game.battles.len() > prev_battles {
                    self.history = 0;
                }
                if self.game.hour == self.game.end_hour {
                    self.summary = true;
                    self.drag = None;
                }
            }
            self.speed = client.speed();
            if let Some(msg) = msg_to_show {
                self.notify(msg);
            }
            return;
        }
        self.elapsed += get_frame_time().min(0.25) * [0., 1., 6.][self.speed];
        while self.elapsed >= 1. && self.game.hour < self.game.end_hour {
            let events = self.game.messages.len();
            let reports = self.game.battles.len();
            let cpus: Vec<CountryId> = t
                .countries()
                .iter()
                .map(|c| c.id)
                .filter(|&id| id != self.game.player)
                .collect();
            for cpu in cpus {
                for action in ai::decide(t, &self.game, cpu) {
                    let _ = self.game.apply(t, cpu, action);
                }
            }
            self.game.tick(t);
            if self.game.hour == self.game.end_hour {
                self.summary = true;
                self.drag = None;
            }
            if self.game.messages.len() > events {
                self.notify(self.game.messages.last().unwrap().clone());
            }
            if self.game.battles.len() > reports {
                self.history = 0;
                let b = self.game.battles.last().unwrap();
                let pname = t.province(b.site).map_or("?", |p| p.name.as_str());
                let ctrl = b
                    .control
                    .and_then(|c| t.country(c))
                    .map_or("Contested", |c| c.name.as_str());
                self.notify(format!(
                    "H{}   Battle of {pname}   /   Control: {ctrl}   ·   Open Reports for details",
                    b.hour
                ));
            }
            self.elapsed -= 1.;
        }
        if self.game.hour >= self.game.end_hour {
            self.speed = 0;
            self.elapsed = 0.;
        }
    }

    fn keys(&mut self, t: &Theater, a: &Atlas) {
        if is_key_pressed(KeyCode::Tab) {
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            let ids: Vec<ProvinceId> = t.provinces().iter().map(|p| p.id).collect();
            if let Some(next) = accessibility::cycle_sorted(&ids, self.target, !shift) {
                self.target = next;
                self.keyboard_focus = true;
                self.reports = false;
                self.switch = None;
                let scr = self.cam.project(a.center(next));
                if !VIEW.contains(scr) {
                    self.cam.pan(VIEW.center() - scr);
                }
                if let Some(p) = t.province(next) {
                    self.notify(format!("Selected {} ({})", p.name, next.0));
                }
            }
        }
        let player = self.local_player();
        let my_units: Vec<UnitId> = self
            .game
            .units
            .iter()
            .filter(|u| u.owner == player && u.strength > 0)
            .map(|u| u.id)
            .collect();
        if !my_units.is_empty() {
            let num_keys = [
                KeyCode::Key1,
                KeyCode::Key2,
                KeyCode::Key3,
                KeyCode::Key4,
                KeyCode::Key5,
                KeyCode::Key6,
                KeyCode::Key7,
                KeyCode::Key8,
                KeyCode::Key9,
            ];
            for (idx, key) in num_keys.into_iter().enumerate() {
                if is_key_pressed(key)
                    && let Some(&uid) = my_units.get(idx)
                {
                    self.unit = uid;
                }
            }
            if is_key_pressed(KeyCode::LeftBracket) {
                if let Some(uid) = accessibility::cycle_sorted(&my_units, self.unit, false) {
                    self.unit = uid;
                }
            } else if is_key_pressed(KeyCode::RightBracket)
                && let Some(uid) = accessibility::cycle_sorted(&my_units, self.unit, true)
            {
                self.unit = uid;
            }
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::O) {
            match self.submit_action(
                t,
                DiplomacyAction::Move {
                    unit: self.unit,
                    target: self.target,
                },
            ) {
                Ok(()) => {
                    let pname = t.province(self.target).map_or("?", |p| p.name.as_str());
                    self.notify(format!("Ordered to {pname}. Press Space to advance."));
                }
                Err(e) => self.notify(e),
            }
        }
        if is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::X) {
            let _ = self.submit_action(t, DiplomacyAction::CancelMove { unit: self.unit });
            self.notify("Order cancelled.");
        }
        if is_key_pressed(KeyCode::F) {
            let next = if self.speed == 2 { 1 } else { 2 };
            self.set_speed_ui(next);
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
                self.set_speed_ui(0);
                self.history = 0;
            }
        }
        if is_key_pressed(KeyCode::K) {
            let ver = self.game.version;
            let msg = if std::fs::write(&self.save, self.game.encode()).is_ok() {
                format!("{} v{ver} campaign saved.", t.name())
            } else {
                format!("Cannot write v{ver} save.")
            };
            self.notify(msg);
        }
    }

    fn pointer(&mut self, atlas: &Atlas, m: Vec2) -> Option<ProvinceId> {
        let hit = on_map(m);
        if is_mouse_button_pressed(MouseButton::Left) && hit {
            self.drag = Some((m, m));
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
                    if let Some(u) =
                        self.game.units.iter().find(|u| {
                            u.at == id && u.owner == self.local_player() && u.strength > 0
                        })
                    {
                        self.unit = u.id;
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::Home) || is_key_pressed(KeyCode::Key0) {
            self.cam.reset();
        }
        if is_key_pressed(KeyCode::Space) {
            let next = usize::from(self.speed == 0);
            self.set_speed_ui(next);
        }
        let held = |k| u8::from(is_key_down(k)) as f32;
        let delta = vec2(
            held(KeyCode::Left) - held(KeyCode::Right),
            held(KeyCode::Up) - held(KeyCode::Down),
        );
        if delta != Vec2::ZERO {
            self.cam.pan(delta * get_frame_time() * 350.);
        }
        if hit {
            let wheel = mouse_wheel().1;
            if wheel != 0. {
                self.cam
                    .zoom_at(m, if wheel > 0. { 1.18 } else { 1. / 1.18 });
            }
            return atlas.pick(self.cam.unproject(m));
        }
        None
    }
}

const INTEL_BTN: Rect = Rect::new(738., 596., 190., 34.);
const THEATER_SCENARIOS_BTN: Rect = Rect::new(790., 16., 98., 36.);

#[allow(clippy::too_many_arguments)]
pub(super) fn frame(
    t: &Theater,
    a: &Atlas,
    d: &mut TheaterDesk,
    fonts: &Type,
    paper: &Texture2D,
    mouse: Vec2,
    overlay_open: bool,
) {
    if d.is_mp() {
        d.advance(t);
    }
    let menu = d.menu;
    let modal = overlay_open || d.summary || menu != TheaterMenu::None;
    let show_intel_btn = !t.has_maritime() || d.game.intel.is_some();
    let on_intel_btn = show_intel_btn && INTEL_BTN.contains(mouse);
    let hovered = if modal || on_intel_btn {
        None
    } else {
        d.keys(t, a);
        d.pointer(a, mouse)
    };
    let supply = d.game.forecast(t);
    let preview = d
        .game
        .preview_move(t, d.local_player(), d.unit, d.target)
        .ok();
    draw_map(t, a, d, fonts, paper, hovered, &supply, preview.as_ref());
    let input = if modal { vec2(-1., -1.) } else { mouse };
    draw_chrome(t, d, fonts, input, hovered, &supply, preview.as_ref());
    if overlay_open {
        return;
    }
    match menu {
        TheaterMenu::Diplomacy => diplomacy_panel::draw(t, d, fonts, mouse),
        TheaterMenu::Maritime => maritime_panel::draw(t, d, fonts, mouse),
        TheaterMenu::Intel => intel_panel::draw(t, d, fonts, mouse),
        TheaterMenu::Industry => draw_industry(t, d, fonts, mouse),
        TheaterMenu::Staff => draw_staff(t, d, fonts, mouse),
        TheaterMenu::None if modal => draw_summary(t, d, fonts, mouse),
        TheaterMenu::None if !d.is_mp() => d.advance(t),
        TheaterMenu::None => {}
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

fn draw_route(a: Vec2, b: Vec2, c: u32, solid: bool) {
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

#[allow(clippy::too_many_arguments)]
fn draw_map(
    t: &Theater,
    a: &Atlas,
    d: &TheaterDesk,
    f: &Type,
    tex: &Texture2D,
    hover: Option<ProvinceId>,
    supply: &BTreeMap<UnitId, Delivery>,
    preview: Option<&(Vec<ProvinceId>, u32)>,
) {
    let cam = &d.cam;
    let proj = |p| cam.project(p);
    let pos = |id| cam.project(a.center(id));
    let view = visible(cam);
    let shown = || a.cells.iter().filter(|c| view.overlaps(&c.bounds));
    let g = &d.game;
    let intel_view = g
        .intel
        .as_ref()
        .map(|_| IntelView::from_campaign(t, g, d.local_player()));
    let eff_ctrl = |id: ProvinceId| -> Option<CountryId> {
        if let Some(iv) = &intel_view {
            iv.believed_controller(id)
        } else {
            g.controller(id)
        }
    };

    // 1. Province fills: legal owner color, plus inset occupier polygon when occupied!
    for cell in shown() {
        let legal_owner = g.owner(cell.id);
        let ctrl = eff_ctrl(cell.id);
        let base = if d.terrain {
            terrain_color(t.province(cell.id).unwrap().terrain)
        } else {
            t.country(legal_owner).map_or(0xd7c49a, |c| c.fill)
        };
        let c = color(base);
        let shade = if cell.id == d.target {
            0.11
        } else if Some(cell.id) == hover {
            0.07
        } else {
            -0.016 * ((cell.id.0 / 10) % 3) as f32
        };
        let fill_col = Color::new(c.r + shade, c.g + shade, c.b + shade, 1.);
        for &[x, y, z] in &cell.triangles {
            draw_triangle(proj(x), proj(y), proj(z), fill_col);
        }
        // Distinct inner occupation overlay (owner perimeter + occupier core).
        if !d.terrain && ctrl != Some(legal_owner) {
            let occ_hex = ctrl
                .and_then(|cid| t.country(cid))
                .map_or(0xd7c49a, |c| c.fill);
            let occ_c = color(occ_hex);
            let occ_fill = Color::new(
                (occ_c.r + shade * 0.7).clamp(0., 1.),
                (occ_c.g + shade * 0.7).clamp(0., 1.),
                (occ_c.b + shade * 0.7).clamp(0., 1.),
                0.92,
            );
            let ctr = cell.center;
            for &[x, y, z] in &cell.triangles {
                let ix = ctr.lerp(x, 0.58);
                let iy = ctr.lerp(y, 0.58);
                let iz = ctr.lerp(z, 0.58);
                draw_triangle(proj(ix), proj(iy), proj(iz), occ_fill);
            }
            // Draw occupier ring around the inset polygon so occupation stands out crisply.
            let ring_col = ctrl
                .and_then(|cid| t.country(cid))
                .map_or(0x805922, |c| c.marker);
            for (p, q) in cell.border.iter().zip(cell.border.iter().cycle().skip(1)) {
                let ip = proj(ctr.lerp(*p, 0.58));
                let iq = proj(ctr.lerp(*q, 0.58));
                if crosses_view(ip, iq) {
                    line(ip, iq, 2.2, ring_col);
                }
            }
        }
        if a11y_non_color() && !d.terrain {
            let player = d.local_player();
            if ctrl != Some(player) {
                let is_ally = ctrl.is_some_and(|cid| g.are_allied(player, cid));
                let hatch_col = if is_ally {
                    Color::new(0.08, 0.25, 0.22, 0.26)
                } else if ctrl.is_none() {
                    Color::new(0.22, 0.18, 0.08, 0.34)
                } else {
                    Color::new(0.28, 0.08, 0.05, 0.34)
                };
                map::hatch_cell(
                    &cell.triangles,
                    cell.bounds,
                    &proj,
                    14.,
                    hatch_col,
                    ctrl.is_none(),
                );
            }
        }
        // Fog of war overlay for unobserved provinces in v7 Intel mode.
        if let Some(iv) = &intel_view
            && !iv.visible_provinces.contains(&cell.id)
        {
            let fog = Color::new(0.06, 0.11, 0.14, 0.46);
            for &[x, y, z] in &cell.triangles {
                draw_triangle(proj(x), proj(y), proj(z), fog);
            }
        }
    }

    // 2. Parchment grain & survey grid.
    let s = cam.scale();
    let tile = 768. * s;
    let offset = proj(Vec2::ZERO);
    let mut x = offset.x.rem_euclid(tile) - tile;
    while x < VIEW.w {
        let mut y = offset.y.rem_euclid(tile) - tile;
        while y < 650. {
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(tile, tile)),
                    ..Default::default()
                },
            );
            y += tile;
        }
        x += tile;
    }
    let grid = Color::new(0.18, 0.22, 0.20, 0.14);
    for i in -12..=23 {
        let p = proj(Vec2::splat(i as f32 * 100.));
        draw_line(p.x, 0., p.x, 666., 1., grid);
        draw_line(0., p.y, 955., p.y, 1., grid);
    }

    // 3. Province borders + active war fronts (red) + allied borders (teal).
    for pass in 0..2 {
        if pass == 1 && !d.terrain && !d.supply {
            for cell in shown() {
                let Some(c1) = g.controller(cell.id) else {
                    continue;
                };
                for edge in &cell.boundaries {
                    if edge.other <= cell.id {
                        continue;
                    }
                    let Some(c2) = g.controller(edge.other) else {
                        continue;
                    };
                    if c1 == c2 {
                        continue;
                    }
                    let style = if g.at_war(c1, c2) {
                        Some((5., 0x672b24, 2.2, 0xff9a73))
                    } else if g.are_allied(c1, c2) {
                        Some((3.5, 0x164a46, 1.8, 0x94daca))
                    } else {
                        None
                    };
                    if let Some((w1, outer, w2, inner)) = style {
                        for i in edge.segments.clone() {
                            let p = proj(cell.border[i]);
                            let q = proj(cell.border[(i + 1) % cell.border.len()]);
                            if crosses_view(p, q) {
                                line(p, q, w1, outer);
                                line(p, q, w2, inner);
                            }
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
                    line(p, q, width + 2., INK);
                }
                line(p, q, width, c);
            }
        }
    }

    // 4. Rail & road links.
    let mut caps = Vec::new();
    for cell in &a.cells {
        for &id in t.neighbors(cell.id).unwrap() {
            if id <= cell.id {
                continue;
            }
            let p1 = pos(cell.id);
            let p2 = pos(id);
            if !crosses_view(p1, p2) {
                continue;
            }
            let rail = t.is_rail(cell.id, id);
            let cap = t.field_capacity(cell.id, id, g.hour, g.seed);
            line(p1, p2, 6., if rail { 0x343b37 } else { 0x745a41 });
            if rail {
                let normal = (p2 - p1).normalize().perp() * 2.4;
                for i in 0..(p1.distance(p2) / 9.) as usize {
                    let pt = p1 + (p2 - p1).normalize() * 9. * i as f32;
                    line(pt - normal, pt + normal, 2.8, 0xd8ceb1);
                }
            } else {
                line(p1, p2, 3.5, 0xeee1bc);
            }
            if d.supply {
                caps.push((p1.lerp(p2, 0.5), cap));
            }
        }
    }

    // 4b. Sea lanes (dashed naval corridors with capacity & interdiction pills).
    let mut sea_pills: Vec<(Vec2, String, u32)> = Vec::new();
    for lane in t.sea_lanes() {
        let p1 = pos(lane.endpoints[0]);
        let p2 = pos(lane.endpoints[1]);
        if !crosses_view(p1, p2) {
            continue;
        }
        let snap = g.lane_status(t, d.local_player(), lane.id);
        let inner_col = if snap.effective_capacity == 0 {
            0xff7a63
        } else if snap.net_interdiction > 0 {
            BRASS
        } else if snap.escort_mitigation > 0 {
            0x7ce6d2
        } else {
            0x68b8e3
        };
        let dist = p1.distance(p2);
        let dir = (p2 - p1).normalize_or_zero();
        let step = 20.;
        let count = (dist / step) as i32;
        for n in 0..=count {
            let a_pt = p1 + dir * (n as f32 * step);
            let b_pt = p1 + dir * ((n as f32 * step + 12.).min(dist));
            line(a_pt, b_pt, 6.2, 0x112b3c);
            line(a_pt, b_pt, 3.0, inner_col);
        }
        let label = if snap.effective_capacity == 0 {
            format!("S{} CUT", lane.id.0)
        } else if snap.net_interdiction > 0 {
            let tag = if a11y_non_color() { " INT" } else { "" };
            format!(
                "S{} {}/{} -{}{tag}",
                lane.id.0, snap.effective_capacity, snap.weather_capacity, snap.net_interdiction
            )
        } else if snap.escort_mitigation > 0 {
            format!("S{} {} ESC", lane.id.0, snap.effective_capacity)
        } else if a11y_non_color() {
            format!("S{} {} OK", lane.id.0, snap.effective_capacity)
        } else {
            format!("S{} {}", lane.id.0, snap.effective_capacity)
        };
        sea_pills.push((p1.lerp(p2, 0.5), label, inner_col));
    }

    // 5. Supply route or march preview arrows.
    let draw_path = |ids: &[ProvinceId], col: u32, solid: bool| {
        for pair in ids.windows(2) {
            let (p1, p2) = (pos(pair[0]), pos(pair[1]));
            if crosses_view(p1, p2) {
                draw_route(p1, p2, col, solid);
            }
        }
    };
    if d.supply {
        if let Some(del) = supply.get(&d.unit) {
            draw_path(&del.path, 0xefffc8, true);
        }
    } else if let Some(u) = g.unit(d.unit) {
        if !u.path.is_empty() {
            let mut march = vec![u.at];
            march.extend(&u.path);
            draw_path(&march, 0xffdd72, true);
        }
        if let Some((ids, _)) = preview
            && ids[1..] != u.path
        {
            draw_path(ids, 0xfff4b4, false);
        }
    }

    // 6. Capacity badges, sea lane badges, markers, labels and unit stacks.
    let mut occupied = vec![LAYERS, LENS];
    for (p, cap) in caps {
        if !VIEW.contains(p) {
            continue;
        }
        occupied.push(Rect::new(p.x - 15., p.y - 10., 30., 20.));
        fill(Rect::new(p.x - 14., p.y - 9., 28., 18.), INK);
        center(&f.bold, &cap.to_string(), p.x, p.y + 4., 12, LIGHT);
    }
    for (p, label, tint) in sea_pills {
        if !VIEW.contains(p) {
            continue;
        }
        let w = text_width(&f.bold, &label, 12) + 12.;
        let h = (20. * ui_scale()).round();
        let r = Rect::new(p.x - w / 2., p.y - h / 2., w, h);
        occupied.push(r);
        fill(r, 0x112b3c);
        outline(r, 1.4, tint);
        center(
            &f.bold,
            &label,
            p.x,
            r.y + r.h / 2. + scaled_size(12) as f32 * 0.34,
            12,
            tint,
        );
    }

    let mut badges: Vec<(Vec2, UnitId, CountryId, bool, bool, Option<u32>)> = Vec::new();
    for cell in &a.cells {
        let id = cell.id;
        let p = cam.project(cell.center);
        if p.x < -120. || p.x > 1060. || p.y < 0. || p.y > 720. {
            continue;
        }
        let ctrl = eff_ctrl(id);
        let marker_col = ctrl
            .and_then(|c| t.country(c))
            .map_or(0x805922, |c| c.marker);
        let is_depot = g.countries.values().any(|cs| cs.depot == id);
        let is_port = t.is_port(id);
        let selected = id == d.target;
        if selected {
            draw_circle_lines(p.x, p.y, 16., 3., color(INK));
            draw_circle_lines(p.x, p.y, 13., 3., color(BRASS));
            if d.keyboard_focus {
                outline(Rect::new(p.x - 19., p.y - 19., 38., 38.), 2., BRASS);
            }
        }
        if is_port {
            draw_circle_lines(p.x, p.y, 10.5, 2., color(0x68b8e3));
        }
        if let Some(iv) = &intel_view {
            if iv.active_recon.iter().any(|s| s.target == id) {
                draw_circle_lines(p.x, p.y, 19., 2.2, color(0x98c9ed));
            }
            if iv.coalition_focuses.values().any(|&f| f == id) {
                let d_pts = [
                    vec2(p.x, p.y - 16.),
                    vec2(p.x + 16., p.y),
                    vec2(p.x, p.y + 16.),
                    vec2(p.x - 16., p.y),
                ];
                for i in 0..4 {
                    line(d_pts[i], d_pts[(i + 1) % 4], 2.2, BRASS);
                }
            }
        }
        let local_p = d.local_player();
        if is_depot {
            fill(Rect::new(p.x - 8., p.y - 8., 16., 16.), INK);
            fill(Rect::new(p.x - 5., p.y - 5., 10., 10.), LIGHT);
            fill(Rect::new(p.x - 3., p.y - 3., 6., 6.), marker_col);
        } else if a11y_non_color() && ctrl.is_some_and(|c| c != local_p) {
            let cid = ctrl.unwrap();
            if g.are_allied(local_p, cid) {
                // Diamond = allied control.
                let o = [
                    p + vec2(0., -8.),
                    p + vec2(8., 0.),
                    p + vec2(0., 8.),
                    p + vec2(-8., 0.),
                ];
                let i = [
                    p + vec2(0., -5.),
                    p + vec2(5., 0.),
                    p + vec2(0., 5.),
                    p + vec2(-5., 0.),
                ];
                draw_triangle(o[0], o[1], o[2], color(INK));
                draw_triangle(o[0], o[2], o[3], color(INK));
                draw_triangle(i[0], i[1], i[2], color(marker_col));
                draw_triangle(i[0], i[2], i[3], color(marker_col));
            } else {
                // Triangle = hostile/foreign control.
                draw_triangle(
                    p + vec2(0., -9.),
                    p + vec2(9., 7.),
                    p + vec2(-9., 7.),
                    color(INK),
                );
                draw_triangle(
                    p + vec2(0., -5.),
                    p + vec2(5., 5.),
                    p + vec2(-5., 5.),
                    color(marker_col),
                );
            }
        } else {
            draw_circle(p.x, p.y, 7., color(INK));
            draw_circle(p.x, p.y, 5., color(LIGHT));
            draw_circle(p.x, p.y, 3., color(marker_col));
        }
        if let Some(order) = g
            .maritime_country(d.local_player())
            .and_then(|mc| mc.air_missions.get(&AirZone::Province(id)))
        {
            let tag = format!("{} {}", order.kind.short(), order.wings);
            let tw = text_width(&f.bold, &tag, 11) + 8.;
            let tr = Rect::new(p.x + 12., p.y - 10., tw, 17.);
            fill(tr, 0x1a3a52);
            outline(tr, 1.2, 0x98c9ed);
            center(&f.bold, &tag, tr.x + tr.w / 2., tr.y + 12., 11, LIGHT);
        }

        let here: Vec<(UnitId, CountryId, bool, Option<u32>)> = if let Some(iv) = &intel_view {
            let mut list: Vec<_> = iv
                .my_units
                .iter()
                .chain(iv.allied_units.iter())
                .filter(|u| u.at == id && u.strength > 0)
                .map(|u| (u.id, u.owner, false, None))
                .collect();
            let stale = !iv.visible_provinces.contains(&id);
            for u in iv.observed_enemy_units.iter().filter(|u| u.at == id) {
                list.push((u.id, u.owner, stale, stale.then_some(u.seen_hour)));
            }
            list.sort_unstable_by_key(|x| x.0);
            list
        } else {
            g.units
                .iter()
                .filter(|u| u.at == id && u.strength > 0)
                .map(|u| (u.id, u.owner, false, None))
                .collect()
        };
        if !here.is_empty() {
            let columns = here.len().min(2) as f32;
            for (i, (uid, owner, stale, seen_h)) in here.into_iter().enumerate() {
                let q = p + vec2(
                    (i % 2) as f32 * 53. - (columns - 1.) * 26.5,
                    28. + (i / 2) as f32 * 29.,
                );
                occupied.push(Rect::new(q.x - 25., q.y - 14., 50., 28.));
                badges.push((q, uid, owner, uid == d.unit, stale, seen_h));
            }
        }
    }

    // Province labels (explicitly tag occupied and fogged provinces without relying on color alone).
    for cell in &a.cells {
        let id = cell.id;
        let p = cam.project(cell.center);
        if p.x < -120. || p.x > 1060. || p.y < 0. || p.y > 720. {
            continue;
        }
        let prov = t.province(id).unwrap();
        let owner = g.owner(id);
        let ctrl = eff_ctrl(id);
        let is_fog = intel_view
            .as_ref()
            .is_some_and(|iv| !iv.visible_provinces.contains(&id));
        let base_tag = if is_fog {
            format!("{} [?]", prov.name)
        } else if ctrl != Some(owner) {
            match ctrl.and_then(|c| t.country(c)) {
                Some(occ) => format!("{} [OCC {}]", prov.name, occ.code),
                None => format!("{} [!]", prov.name),
            }
        } else if d.supply {
            format!("{} {}", id.0, prov.name)
        } else {
            prov.name.clone()
        };
        let tag = if a11y_non_color() && !is_fog {
            let fcode = ctrl
                .and_then(|c| t.country(c))
                .map_or("--", |c| c.code.as_str());
            if d.terrain {
                let tcode = match prov.terrain {
                    Terrain::Plains => "P",
                    Terrain::Forest => "F",
                    Terrain::Hills => "H",
                    Terrain::Urban => "U",
                };
                format!("{base_tag} [{fcode}/{tcode}]")
            } else if ctrl == Some(owner) {
                format!("{base_tag} [{fcode}]")
            } else {
                base_tag
            }
        } else {
            base_tag
        };
        let width = text_width(&f.bold, &tag, 13) + 14.;
        let ph = (21. * ui_scale()).round();
        let r = Rect::new(p.x - width / 2., p.y - 13. - ph, width, ph);
        let focus = id == d.target || Some(id) == hover;
        if !focus && occupied.iter().any(|o| o.overlaps(&r)) {
            continue;
        }
        occupied.push(r);
        fill(
            r,
            if id == d.target {
                INK
            } else if is_fog {
                0x2b3c42
            } else {
                0xf6ecd4
            },
        );
        outline(r, 1.5, INK);
        center(
            &f.bold,
            &tag,
            p.x,
            r.y + r.h / 2. + scaled_size(13) as f32 * 0.34,
            13,
            if id == d.target {
                BRASS
            } else if is_fog {
                DIM
            } else {
                INK
            },
        );
    }

    // Draw unit badges on top (dimmed + H* tag for stale sightings under fog).
    for (q, uid, owner, selected, stale, seen_h) in badges {
        let r = Rect::new(q.x - 23., q.y - 12., 46., 24.);
        fill(Rect::new(r.x + 2., r.y + 3., 46., 24.), 0x4c554a);
        if selected {
            fill(Rect::new(r.x - 3., r.y - 3., 52., 30.), BRASS);
        }
        let mcol = t.country(owner).map_or(0x404040, |c| c.marker);
        fill(r, if stale { 0x3b484c } else { mcol });
        outline(
            r,
            2.,
            if selected {
                INK
            } else if stale {
                BRASS
            } else {
                LIGHT
            },
        );
        if !stale && supply.get(&uid).is_some_and(|s| s.path.is_empty()) {
            outline(Rect::new(q.x - 24., q.y - 13., 48., 26.), 2., RED);
        }
        let icon = Rect::new(q.x - 18., q.y - 5., 14., 10.);
        outline(icon, 1.6, if stale { DIM } else { LIGHT });
        line(
            vec2(icon.x, icon.y),
            vec2(icon.right(), icon.bottom()),
            1.,
            if stale { DIM } else { LIGHT },
        );
        line(
            vec2(icon.x, icon.bottom()),
            vec2(icon.right(), icon.y),
            1.,
            if stale { DIM } else { LIGHT },
        );
        let code = t
            .units()
            .iter()
            .find(|u| u.id == uid)
            .map_or("?", |u| u.code.as_str());
        center(
            &f.bold,
            code,
            q.x + 9.,
            q.y + 5.,
            14,
            if stale { BRASS } else { LIGHT },
        );
        if let Some(h) = seen_h {
            let age = format!("H{h}*");
            let ar = Rect::new(q.x - 15., q.y + 12., 30., 13.);
            fill(ar, INK);
            center(&f.bold, &age, q.x, q.y + 22., 10, BRASS);
        }
    }
}

fn draw_chrome(
    t: &Theater,
    d: &mut TheaterDesk,
    f: &Type,
    m: Vec2,
    hover: Option<ProvinceId>,
    supply: &BTreeMap<UnitId, Delivery>,
    preview: Option<&(Vec<ProvinceId>, u32)>,
) {
    // Toolbar over map.
    fill(LAYERS, INK);
    for (i, name) in [
        f.tr("tools.front"),
        f.tr("tools.supply"),
        f.tr("tools.terrain"),
    ]
    .iter()
    .enumerate()
    {
        let active = match i {
            0 => !d.supply && !d.terrain,
            1 => d.supply,
            _ => d.terrain,
        };
        if button(
            &f.bold,
            m,
            Rect::new(20. + 92. * i as f32, 88., 89., 30.),
            name,
            active,
        ) {
            d.supply = i == 1;
            d.terrain = i == 2;
        }
    }
    if button(
        &f.bold,
        m,
        Rect::new(308., 88., 157., 30.),
        f.tr("tools.kestrel_campaign"),
        false,
    ) {
        d.speed = 0;
        d.exit_to_kestrel = true;
    }
    let short = d
        .game
        .country_state(d.local_player())
        .is_some_and(|s| s.industry.last.shortage.is_some());
    if button(
        &f.bold,
        m,
        Rect::new(480., 88., 116., 30.),
        if short {
            f.tr("tools.industry_alert")
        } else {
            f.tr("tools.industry")
        },
        short,
    ) {
        d.speed = 0;
        d.menu = TheaterMenu::Industry;
    }
    if button(
        &f.bold,
        m,
        Rect::new(601., 88., 124., 30.),
        f.tr("tools.staff_office"),
        false,
    ) {
        d.speed = 0;
        d.menu = TheaterMenu::Staff;
    }
    fill(LENS, INK);
    if button(&f.bold, m, Rect::new(753., 88., 32., 30.), "-", false) {
        d.cam.zoom_at(VIEW.center(), 0.8);
    }
    center(
        &f.bold,
        &format!("{:.0}%", 100. * d.cam.zoom()),
        813.,
        108.,
        14,
        LIGHT,
    );
    if button(&f.bold, m, Rect::new(840., 88., 32., 30.), "+", false) {
        d.cam.zoom_at(VIEW.center(), 1.25);
    }
    if button(
        &f.bold,
        m,
        Rect::new(876., 88., 48., 30.),
        f.tr("tools.fit"),
        false,
    ) {
        d.cam.reset();
    }

    // Right inspector panel.
    fill(Rect::new(944., 68., 336., 580.), PANEL);
    if d.reports {
        draw_reports(t, d, f, m);
    } else {
        draw_command_panel(t, d, f, m, supply, preview);
    }

    // Top bar.
    fill(Rect::new(0., 0., 1280., 68.), INK);
    line(vec2(0., 67.), vec2(1280., 67.), 2., 0xbb995b);
    fill(Rect::new(22., 0., 37., 43.), BRASS);
    draw_triangle(
        vec2(22., 43.),
        vec2(59., 43.),
        vec2(40.5, 55.),
        color(BRASS),
    );
    for y in [20., 29.] {
        line(vec2(29., y + 7.), vec2(40.5, y), 4., INK);
        line(vec2(40.5, y), vec2(52., y + 7.), 4., INK);
    }
    let title_size = if t.name().chars().count() > 16 {
        22
    } else {
        26
    };
    text_fit(&f.serif, t.name(), 75., 34., title_size, 220., LIGHT);
    text(
        &f.bold,
        if d.game.intel.is_some() {
            f.tr("theater.sub_intel")
        } else if t.has_maritime() {
            f.tr("theater.sub_maritime")
        } else {
            f.tr("theater.sub_diplo")
        },
        76.,
        52.,
        11,
        BRASS,
    );
    line(vec2(301., 14.), vec2(301., 53.), 1., 0x476065);
    let clock_txt = if d.game.end_hour > 72 {
        let day = format!("{:02}", d.game.hour / 24 + 1);
        let hr = format!("{:03}", d.game.hour);
        let end_s = d.game.end_hour.to_string();
        f.fmt(
            "long.day_hour",
            &[("day", &day), ("hour", &hr), ("end", &end_s)],
        )
    } else {
        let hr = format!("{:02}", d.game.hour);
        f.fmt("bar.hour", &[("hour", &hr), ("end", "72")])
    };
    text_fit(&f.bold, &clock_txt, 327., 32., 18, 182., LIGHT);
    fill(Rect::new(327., 44., 160., 5.), 0x425558);
    fill(
        Rect::new(
            327.,
            44.,
            160. * d.game.hour as f32 / d.game.end_hour.max(1) as f32,
            5.,
        ),
        BRASS,
    );
    for (i, s) in [f.tr("bar.pause"), f.tr("bar.play"), f.tr("bar.fast")]
        .iter()
        .enumerate()
    {
        if button(
            &f.bold,
            m,
            Rect::new(515. + i as f32 * 90., 16., 84., 36.),
            s,
            d.speed == i,
        ) {
            d.set_speed_ui(i);
        }
    }
    if button(
        &f.bold,
        m,
        THEATER_SCENARIOS_BTN,
        f.tr("bar.scenarios_short"),
        false,
    ) || (d.menu == TheaterMenu::None && !d.summary && is_key_pressed(KeyCode::M))
    {
        d.speed = 0;
        d.open_scenarios = true;
    }
    let cnt = d.game.battles.len().to_string();
    let rep_label = f.fmt("bar.reports", &[("count", &cnt)]);
    if button(
        &f.bold,
        m,
        Rect::new(898., 16., 135., 36.),
        &rep_label,
        d.reports,
    ) {
        d.reports = !d.reports;
        if d.reports {
            d.speed = 0;
            d.history = 0;
        }
    }
    let ver = d.game.version;
    if button(
        &f.bold,
        m,
        Rect::new(1045., 16., 64., 36.),
        f.tr("bar.save"),
        false,
    ) {
        let msg = if std::fs::write(&d.save, d.game.encode()).is_ok() {
            format!("{} v{ver} campaign saved.", t.name())
        } else {
            format!("Cannot write v{ver} save.")
        };
        d.notify(msg);
    }
    if button(
        &f.bold,
        m,
        Rect::new(1115., 16., 64., 36.),
        f.tr("bar.load"),
        false,
    ) {
        if d.is_mp() {
            d.notify("Load disabled in multiplayer (authoritative server state).");
        } else {
            match std::fs::read_to_string(&d.save)
                .ok()
                .and_then(|s| DiplomaticCampaign::load(t, &s))
            {
                Some(g) => {
                    d.replace(t, g);
                    d.notify(format!("{} campaign restored and paused.", t.name()));
                }
                None => d.notify(format!(
                    "No valid v{ver} save found. Current game unchanged."
                )),
            }
        }
    }
    if d.is_mp() {
        let rr = Rect::new(1183., 16., 89., 36.);
        let on = d.mp_client.as_ref().is_some_and(|c| !c.is_connected());
        let over = rr.contains(m);
        fill(
            rr,
            match (on, over) {
                (true, true) => 0xffdb94,
                (true, false) => BRASS,
                (false, true) => 0x496064,
                _ => 0x304346,
            },
        );
        if !on {
            outline(rr, 1.5, 0x596a69);
        }
        center(
            &f.bold,
            f.tr("mp.reconnect"),
            rr.x + rr.w / 2.,
            rr.y + rr.h / 2. + 4.,
            13,
            if on { INK } else { LIGHT },
        );
        if over && is_mouse_button_pressed(MouseButton::Left) {
            d.restart(t, d.local_player());
        }
    } else if button(
        &f.bold,
        m,
        Rect::new(1185., 16., 79., 36.),
        f.tr("bar.restart"),
        false,
    ) {
        d.restart(t, d.local_player());
    }

    // Hover / map legend pill (fog-safe in v7 Intel mode).
    let g = &d.game;
    let iv = g
        .intel
        .as_ref()
        .map(|_| IntelView::from_campaign(t, g, d.local_player()));
    let legend = if let Some(id) = hover {
        let p = t.province(id).unwrap();
        let owner = t.country(g.owner(id)).map_or("?", |c| c.name.as_str());
        let port = if t.is_port(id) { " · Port" } else { "" };
        if let Some(iv) = &iv
            && !iv.visible_provinces.contains(&id)
        {
            let seen = iv.observed_controllers.get(&id).map_or_else(
                || f.tr("panel.never_seen").to_owned(),
                |&(_, h)| format!("Last seen H{h}"),
            );
            format!(
                "{}   /   {:?}{port}   /   Owner {owner}   ·   FOG ({seen})",
                p.name, p.terrain
            )
        } else {
            let eff_c = iv
                .as_ref()
                .map_or_else(|| g.controller(id), |v| v.believed_controller(id));
            let ctrl = eff_c
                .and_then(|c| t.country(c))
                .map_or(f.tr("panel.contested"), |c| c.name.as_str());
            if eff_c != Some(g.owner(id)) {
                format!(
                    "{}   /   {:?}{port}   /   Owner {owner}   ·   OCCUPIED BY {ctrl}",
                    p.name, p.terrain
                )
            } else {
                format!(
                    "{}   /   {:?}{port}   /   Owner {owner}   /   Control {ctrl}",
                    p.name, p.terrain
                )
            }
        }
    } else if d.terrain {
        f.tr("theater.legend_terrain").to_owned()
    } else if d.supply {
        if t.has_maritime() {
            f.tr("theater.legend_supply_sea").to_owned()
        } else {
            f.tr("theater.legend_supply_land").to_owned()
        }
    } else if iv.is_some() {
        f.tr("theater.legend_intel").to_owned()
    } else if t.has_maritime() {
        f.tr("theater.legend_maritime").to_owned()
    } else {
        f.tr("theater.legend_diplo").to_owned()
    };
    let width = text_width(&f.bold, &legend, 14) + 26.;
    fill(Rect::new(16., 596., width.min(710.), 34.), INK);
    text(&f.bold, &legend, 29., 618., 14, LIGHT);

    // Intel & Fog [I] button on the clear right side of the legend strip
    // (land theaters plus maritime+intel campaigns such as Narvik 1940).
    if !t.has_maritime() || g.intel.is_some() {
        let is_v7 = g.intel.is_some();
        let lbl = if is_v7 {
            f.tr("footer.intel_coalition")
        } else {
            f.tr("footer.enable_intel")
        };
        if button(&f.bold, m, INTEL_BTN, lbl, is_v7)
            || (d.menu == TheaterMenu::None && !d.summary && is_key_pressed(KeyCode::I))
        {
            d.speed = 0;
            if is_v7 {
                d.menu = TheaterMenu::Intel;
            } else {
                d.switch_intel = true;
            }
        }
    }

    // Bottom bar.
    fill(Rect::new(0., 648., 1280., 72.), INK);
    line(vec2(0., 648.), vec2(1280., 648.), 2., 0xb18f5f);
    let badge = if g.hour == g.end_hour {
        f.tr("footer.ended")
    } else if d.speed == 0 {
        f.tr("footer.paused")
    } else {
        f.tr("footer.running")
    };
    fill(Rect::new(20., 664., 95., 39.), BRASS);
    center(&f.bold, badge, 67., 689., 15, INK);

    let mp_banner = d.mp_client.as_ref().map(|c| {
        if c.is_connected() {
            let short = &c.last_sha256()[..8.min(c.last_sha256().len())];
            f.fmt("mp.synced", &[("hash", short)])
        } else {
            f.tr("mp.disconnected").to_owned()
        }
    });
    let msg = if get_time() < d.notice {
        d.note.clone()
    } else if let Some(b) = mp_banner {
        b
    } else if g.hour == g.end_hour {
        f.tr("theater.msg_ended").to_owned()
    } else if g.intel.is_some() {
        f.tr("theater.msg_intel").to_owned()
    } else if t.has_maritime() {
        let w = network::weather(g.hour, g.seed);
        format!("Weather: {w:?} · Open Air & Naval [N] for escorts, raiders & CAS · Diplomacy [D].")
    } else if !g.wars.is_empty() {
        format!(
            "{} active war(s) · Open Diplomacy [D] -> Peace & Treaties to settle territory.",
            g.wars.len()
        )
    } else {
        f.tr("theater.msg_diplo").to_owned()
    };
    let msize = if text_width(&f.bold, &msg, 16) > 600. {
        13
    } else {
        15
    };
    text(&f.bold, &msg, 134., 677., msize, LIGHT);
    text_fit(
        &f.body,
        if g.intel.is_some() {
            f.tr("theater.controls_intel")
        } else if t.has_maritime() {
            f.tr("theater.controls_maritime")
        } else {
            f.tr("theater.controls_diplo")
        },
        134.,
        701.,
        13,
        600.,
        DIM,
    );

    // Diplomacy [D] button with Political Capital & pending alert indicator.
    let player = d.local_player();
    let pc = g.country_state(player).map_or(0, |s| s.political);
    let pending = g
        .alliance_proposals
        .iter()
        .filter(|p| p.to == player)
        .count()
        + g.trade_offers.iter().filter(|o| o.to == player).count()
        + g.peace_proposals
            .iter()
            .filter(|p| p.recipient == player)
            .count();
    let dr = Rect::new(749., 658., 179., 52.);
    fill(dr, if dr.contains(m) { 0x496064 } else { 0x304346 });
    outline(
        dr,
        1.8,
        if pending > 0 || !g.wars.is_empty() {
            BRASS
        } else {
            0x63797e
        },
    );
    let dlabel = if pending > 0 {
        f.tr("footer.diplomacy_alert")
    } else {
        f.tr("footer.diplomacy")
    };
    center_fit(&f.bold, dlabel, 838., 678., 15, 166., LIGHT);
    center_fit(
        &f.bold,
        &format!("PC {pc}  /  {} wars", g.wars.len()),
        838.,
        699.,
        13,
        166.,
        if pending > 0 { BRASS } else { GREEN },
    );
    if d.menu == TheaterMenu::None
        && !d.summary
        && (is_key_pressed(KeyCode::D)
            || (dr.contains(m) && is_mouse_button_pressed(MouseButton::Left)))
    {
        d.speed = 0;
        d.menu = TheaterMenu::Diplomacy;
    }

    // Center-right contextual action: Air & Naval [N] in maritime campaigns, or Peace terms in v5/v7.
    if t.has_maritime() {
        let nr = Rect::new(940., 658., 162., 52.);
        let mc = g.maritime_country(player);
        let weather = network::weather(g.hour, g.seed);
        let cut_any = t
            .sea_lanes()
            .iter()
            .any(|l| g.lane_status(t, player, l.id).effective_capacity == 0);
        fill(nr, if nr.contains(m) { 0x496064 } else { 0x304346 });
        outline(
            nr,
            1.8,
            if cut_any || weather == Weather::Storm {
                RED
            } else {
                0x68b8e3
            },
        );
        center_fit(
            &f.bold,
            f.tr("footer.air_naval"),
            1021.,
            678.,
            15,
            150.,
            LIGHT,
        );
        let sub = if let Some(mc) = mc {
            format!(
                "Cnv {} · Esc {}/{} · {:?}",
                mc.convoys,
                mc.assigned_escorts(),
                mc.escorts,
                weather
            )
        } else {
            format!("{weather:?}")
        };
        center_fit(
            &f.bold,
            &sub,
            1021.,
            699.,
            12,
            150.,
            if cut_any { RED } else { 0x98c9ed },
        );
        if d.menu == TheaterMenu::None
            && !d.summary
            && (is_key_pressed(KeyCode::N)
                || (nr.contains(m) && is_mouse_button_pressed(MouseButton::Left)))
        {
            d.speed = 0;
            d.menu = TheaterMenu::Maritime;
        }
    } else if g.hour < g.end_hour
        && g.wars.values().any(|w| w.contains(player))
        && button(
            &f.bold,
            m,
            Rect::new(944., 664., 156., 40.),
            f.tr("footer.peace_terms"),
            true,
        )
    {
        d.speed = 0;
        d.diplo_tab = DiploTab::Peace;
        d.menu = TheaterMenu::Diplomacy;
    }

    // Far-right slot: View summary at end hour, Scenarios [M] for historical/mods, or standard switcher.
    if g.hour == g.end_hour {
        if button(
            &f.bold,
            m,
            Rect::new(1112., 664., 148., 40.),
            f.tr("bar.view_summary"),
            true,
        ) {
            d.summary = true;
        }
    } else if d.is_standalone {
        if button(
            &f.bold,
            m,
            Rect::new(1112., 664., 148., 40.),
            f.tr("footer.scenarios_btn"),
            false,
        ) {
            d.speed = 0;
            d.open_scenarios = true;
        }
    } else if g.intel.is_some() {
        if button(
            &f.bold,
            m,
            Rect::new(1112., 664., 148., 40.),
            f.tr("footer.standard_v5"),
            false,
        ) {
            d.speed = 0;
            d.switch_intel = true;
        }
    } else if button(
        &f.bold,
        m,
        Rect::new(1112., 664., 148., 40.),
        if t.has_maritime() {
            f.tr("footer.three_valleys")
        } else {
            f.tr("footer.skerry_strait")
        },
        false,
    ) {
        d.speed = 0;
        d.switch_theater = true;
    }
}

fn draw_command_panel(
    t: &Theater,
    d: &mut TheaterDesk,
    f: &Type,
    m: Vec2,
    supply: &BTreeMap<UnitId, Delivery>,
    preview: Option<&(Vec<ProvinceId>, u32)>,
) {
    text(&f.bold, f.tr("panel.command"), 964., 90., 13, BRASS);
    // Data-driven N-country switcher.
    let countries = t.countries();
    let count = countries.len().max(1);
    let gap = 6.;
    let bw = (296. - gap * (count - 1) as f32) / count as f32;
    let mut switch_to = None;
    for (idx, c) in countries.iter().enumerate() {
        let r = Rect::new(964. + idx as f32 * (bw + gap), 97., bw, 28.);
        if button(&f.bold, m, r, &c.name, d.local_player() == c.id) && d.local_player() != c.id {
            switch_to = Some(c.id);
        }
    }
    if let Some(cid) = switch_to {
        d.change(t, cid);
    }

    let player = d.local_player();
    let pstate = d.game.country_state(player).unwrap();
    let stock_s = pstate.stock.to_string();
    let pc_s = pstate.political.to_string();
    text(&f.bold, f.tr("panel.formations"), 964., 146., 13, BRASS);
    text(
        &f.body,
        &f.fmt("panel.stock_pc", &[("stock", &stock_s), ("pc", &pc_s)]),
        1126.,
        146.,
        13,
        DIM,
    );

    let player_units: Vec<UnitId> = d
        .game
        .units
        .iter()
        .filter(|u| u.owner == player)
        .map(|u| u.id)
        .collect();
    let pmarker = t.country(player).map_or(0x304040, |c| c.marker);
    for (row, uid) in player_units.iter().take(2).enumerate() {
        let u = d.game.unit(*uid).unwrap();
        let spec = t.units().iter().find(|s| s.id == *uid).unwrap();
        let y = 154. + row as f32 * 60.;
        let r = Rect::new(964., y, 296., 54.);
        let active = d.unit == *uid;
        fill(
            r,
            if active || r.contains(m) {
                0x374b4c
            } else {
                INK
            },
        );
        if active {
            outline(r, 2., BRASS);
        }
        if r.contains(m) && is_mouse_button_pressed(MouseButton::Left) {
            d.unit = *uid;
        }
        fill(Rect::new(973., y + 9., 32., 36.), pmarker);
        center(&f.bold, &spec.code, 989., y + 23., 14, LIGHT);
        center(&f.bold, &u.strength.to_string(), 989., y + 38., 12, LIGHT);
        text(&f.bold, &spec.name, 1016., y + 21., 16, LIGHT);
        let loc = if u.strength == 0 {
            "Lost".into()
        } else if let Some(&to) = u.path.last() {
            let prefix = if u.sea_transit.is_some() {
                "At sea -> "
            } else {
                "To "
            };
            format!(
                "{prefix}{} · H{}",
                t.province(to).unwrap().name,
                d.game.hour + u.remaining + t.hours(&u.path)
            )
        } else {
            t.province(u.at).unwrap().name.clone()
        };
        text(&f.body, &loc, 1016., y + 42., 14, DIM);
        let n = supply.get(uid).map_or(0, |s| s.received);
        text(
            &f.bold,
            &format!("{n}/5"),
            1222.,
            y + 21.,
            14,
            if n < 5 { RED } else { GREEN },
        );
    }

    // Province Inspector: clearly distinguish legal owner vs controller (fog-safe in v7)!
    let g = &d.game;
    let iv = g
        .intel
        .as_ref()
        .map(|_| IntelView::from_campaign(t, g, d.local_player()));
    let dest = t.province(d.target).unwrap();
    let legal_owner = g.owner(d.target);
    let in_fog = iv
        .as_ref()
        .is_some_and(|v| !v.visible_provinces.contains(&d.target));
    let ctrl = iv.as_ref().map_or_else(
        || g.controller(d.target),
        |v| v.believed_controller(d.target),
    );
    let owner_spec = t.country(legal_owner).unwrap();
    let is_depot = g.countries.values().any(|cs| cs.depot == d.target);
    let is_port = t.is_port(d.target);

    line(vec2(964., 282.), vec2(1260., 282.), 1., 0x476065);
    text(
        &f.bold,
        &format!("PROVINCE   /   {}", dest.id.0),
        964.,
        304.,
        13,
        BRASS,
    );
    text(&f.serif, &dest.name, 964., 334., 25, LIGHT);
    let role_str = match (is_depot, is_port) {
        (true, true) => "Depot · Port",
        (true, false) => "Depot",
        (false, true) => "Port",
        (false, false) => "Province",
    };
    text(
        &f.body,
        &format!("{:?}   ·   {role_str}", dest.terrain),
        964.,
        355.,
        14,
        DIM,
    );
    text(
        &f.bold,
        &format!("Legal owner   /   {}", owner_spec.name),
        964.,
        378.,
        15,
        owner_spec.accent,
    );
    let (ctrl_text, ctrl_tint) = if in_fog {
        let seen = iv
            .as_ref()
            .and_then(|v| v.observed_controllers.get(&d.target))
            .map_or("Unobserved".to_owned(), |&(_, h)| format!("Last H{h}"));
        (format!("FOG   /   {seen}"), DIM)
    } else {
        match ctrl {
            Some(c) if c == legal_owner => (
                format!("Control   /   {} (held)", owner_spec.name),
                owner_spec.accent,
            ),
            Some(c) => {
                let cs = t.country(c).unwrap();
                (format!("OCCUPIED   /   {}", cs.name), cs.accent)
            }
            None => ("Control   /   Contested".to_owned(), BRASS),
        }
    };
    text(&f.bold, &ctrl_text, 964., 400., 15, ctrl_tint);

    let stationed: Vec<String> = if let Some(v) = &iv {
        let mut list: Vec<String> = v
            .my_units
            .iter()
            .chain(v.allied_units.iter())
            .filter(|x| x.at == d.target && x.strength > 0)
            .map(|x| {
                let code = t
                    .units()
                    .iter()
                    .find(|s| s.id == x.id)
                    .map_or("?", |s| s.code.as_str());
                format!("{code} {}", x.strength)
            })
            .collect();
        for x in v.observed_enemy_units.iter().filter(|x| x.at == d.target) {
            let code = t
                .units()
                .iter()
                .find(|s| s.id == x.id)
                .map_or("?", |s| s.code.as_str());
            if in_fog {
                list.push(format!("{code} {} (H{}*)", x.strength, x.seen_hour));
            } else {
                list.push(format!("{code} {}", x.strength));
            }
        }
        list
    } else {
        g.units
            .iter()
            .filter(|x| x.at == d.target && x.strength > 0)
            .map(|x| {
                let code = t
                    .units()
                    .iter()
                    .find(|s| s.id == x.id)
                    .map_or("?", |s| s.code.as_str());
                format!("{code} {}", x.strength)
            })
            .collect()
    };
    text(
        &f.body,
        &if stationed.is_empty() {
            if in_fog {
                "No observed troops (fog)".to_owned()
            } else {
                "No troops present".to_owned()
            }
        } else {
            stationed.join("   /   ")
        },
        964.,
        421.,
        14,
        LIGHT,
    );

    // March preview & Supply.
    line(vec2(964., 434.), vec2(1260., 434.), 1., 0x476065);
    let u = g.unit(d.unit).unwrap();
    let ucode = t
        .units()
        .iter()
        .find(|s| s.id == u.id)
        .map_or("?", |s| s.code.as_str());
    text(
        &f.bold,
        &format!("{ucode}   /   MARCH PREVIEW"),
        964.,
        456.,
        13,
        BRASS,
    );
    let preview_err = g.preview_move(t, player, d.unit, d.target).err();
    let line_txt = if let Some((path, h)) = preview {
        let eta = g.hour + h;
        let status = if eta > g.end_hour {
            "Too late".to_owned()
        } else {
            format!("Arrival H{eta:02}")
        };
        let sea_leg = path
            .windows(2)
            .any(|p| t.sea_lane_between(p[0], p[1]).is_some());
        if sea_leg {
            format!("Sea crossing · {h}h · {status}")
        } else {
            format!("{} links · {h}h · {status}", path.len() - 1)
        }
    } else {
        preview_err.unwrap_or_else(|| "Select a destination".into())
    };
    let lsize = if text_width(&f.bold, &line_txt, 15) > 294. {
        12
    } else {
        15
    };
    text(&f.bold, &line_txt, 964., 480., lsize, LIGHT);

    let s = supply.get(&d.unit).cloned().unwrap_or_default();
    text(
        &f.bold,
        &format!("Current supply   {} / 5 per hour", s.received),
        964.,
        512.,
        15,
        if s.received < 5 { RED } else { GREEN },
    );
    let desc = if u.strength == 0 {
        "Formation lost".to_owned()
    } else if s.path.is_empty() {
        let warn = if u.isolated >= 2 {
            "−2 str next shift".to_owned()
        } else {
            format!("{}h to attrition", 2 - u.isolated)
        };
        format!("{} ({warn})", s.reason)
    } else {
        s.reason.clone()
    };
    text(&f.body, &desc, 964., 534., 14, LIGHT);
    let hint = if s.path.is_empty() && u.strength > 0 {
        if s.reason.contains("sea") || s.reason.contains("convoy") {
            "Assign escorts [N] to reopen sea lane.".to_owned()
        } else {
            g.relief_target(t, player, u.at).map_or_else(
                || "Secure your depot or ally for transit.".to_owned(),
                |pt| {
                    format!(
                        "Reclaim {} to restore supply.",
                        t.province(pt).unwrap().name
                    )
                },
            )
        }
    } else if t.has_maritime() {
        "Escorts & Air cover [N] protect sea lanes.".to_owned()
    } else {
        "Allied territory carries supply; neutral land blocks it.".to_owned()
    };
    text(&f.body, &hint, 964., 555., 13, DIM);

    let ordered = preview.is_some_and(|(path, _)| path[1..] == u.path);
    let can_move = !ordered && preview.is_some_and(|(_, h)| g.hour + h <= g.end_hour);
    let can_stop = g.hour < g.end_hour && !u.path.is_empty();
    if button(
        &f.bold,
        m,
        Rect::new(964., 579., 191., 46.),
        if ordered {
            f.tr("panel.assigned")
        } else {
            f.tr("panel.issue_order")
        },
        can_move,
    ) {
        if can_move {
            match d.submit_action(
                t,
                DiplomacyAction::Move {
                    unit: d.unit,
                    target: d.target,
                },
            ) {
                Ok(()) => d.notify(if d.is_mp() {
                    format!("{ucode} order sent to server (H{}).", d.game.hour)
                } else {
                    format!("{ucode} ordered to {}. Press Play to advance.", dest.name)
                }),
                Err(e) => d.notify(e),
            }
        } else {
            d.notify(if ordered {
                "This formation already has that order.".to_owned()
            } else {
                line_txt
            });
        }
    }
    if button(
        &f.bold,
        m,
        Rect::new(1163., 579., 97., 46.),
        f.tr("panel.cancel"),
        false,
    ) {
        if can_stop {
            let _ = d.submit_action(t, DiplomacyAction::CancelMove { unit: d.unit });
            d.notify("Order cancelled.");
        } else {
            d.notify("No active march to cancel.");
        }
    }
}

fn draw_reports(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    let g = &d.game;
    text(&f.bold, "THEATER REPORT", 964., 99., 13, BRASS);
    text(
        &f.serif,
        &format!("Hour {} / {}", g.hour, g.end_hour),
        964.,
        130.,
        24,
        LIGHT,
    );

    for (i, c) in t.countries().iter().enumerate() {
        let cs = &g.countries[&c.id];
        let y = 158. + i as f32 * 44.;
        text(&f.bold, &c.name, 964., y, 16, c.accent);
        text(
            &f.body,
            &format!(
                "Own {} · Ctrl {} · Lost {} · {}h short",
                g.owned_count(c.id),
                g.controlled_count(c.id),
                cs.losses,
                cs.shortages
            ),
            964.,
            y + 18.,
            13,
            LIGHT,
        );
    }

    line(vec2(964., 296.), vec2(1260., 296.), 1., 0x476065);
    let n = g.battles.len();
    if n == 0 {
        text(&f.bold, "NO BATTLES YET", 964., 324., 14, BRASS);
    } else {
        let i = n - 1 - d.history.min(n - 1);
        let b = &g.battles[i];
        text(
            &f.bold,
            &format!("BATTLE {} / {}   ·   H{}", i + 1, n, b.hour),
            964.,
            320.,
            13,
            BRASS,
        );
        text(
            &f.serif,
            &t.province(b.site).unwrap().name,
            964.,
            348.,
            22,
            LIGHT,
        );
        for (row, (&cid, &pow)) in b.power.iter().enumerate() {
            let cs = t.country(cid).unwrap();
            let loss = b.losses.get(&cid).copied().unwrap_or(0);
            let sup = b.supplied.get(&cid).copied().unwrap_or(0);
            let bon = b.bonuses.get(&cid).copied().unwrap_or(0);
            text(
                &f.body,
                &format!("{}: pow {pow} (+{bon}) · sup {sup} · -{loss}", cs.code),
                964.,
                374. + row as f32 * 22.,
                14,
                cs.accent,
            );
        }
        let ctrl_name = b
            .control
            .and_then(|c| t.country(c))
            .map_or("Contested", |c| c.name.as_str());
        text(
            &f.bold,
            &format!("Control   /   {ctrl_name}"),
            964.,
            456.,
            15,
            BRASS,
        );
        if button(
            &f.bold,
            m,
            Rect::new(964., 499., 142., 32.),
            "<   Older",
            false,
        ) {
            d.history = (d.history + 1).min(n - 1);
        }
        if button(
            &f.bold,
            m,
            Rect::new(1118., 499., 142., 32.),
            "Newer   >",
            false,
        ) {
            d.history = d.history.saturating_sub(1);
        }
    }
    if button(
        &f.bold,
        m,
        Rect::new(964., 591., 296., 35.),
        "Return to command",
        true,
    ) {
        d.reports = false;
    }
}

fn draw_industry(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(154., 60., 972., 600.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    text(&f.serif, "Industry & replacements", 188., 111., 36, LIGHT);
    if button(&f.bold, m, Rect::new(986., 88., 108., 38.), "Close", false)
        || is_key_pressed(KeyCode::Escape)
    {
        d.menu = TheaterMenu::None;
        return;
    }
    let player = d.local_player();
    let cspec = t.country(player).unwrap();
    let cs = d.game.country_state(player).unwrap();
    let line = &cs.industry;
    let shift = line.last;
    let factories = cs.factories;
    let live = d.game.hour < d.game.end_hour;
    text(
        &f.bold,
        &format!(
            "{}   /   H{}   /   {} FACTORIES{}",
            cspec.name,
            d.game.hour,
            factories,
            if cs.war_economy { " (WAR ECONOMY)" } else { "" }
        ),
        188.,
        139.,
        14,
        BRASS,
    );
    for (i, (label, stock, produced)) in [
        ("Steel", line.steel, shift.steel),
        ("Cloth", line.cloth, shift.cloth),
        ("Manpower", line.manpower, shift.recruits),
        ("Rifles", line.rifles, shift.rifles),
        ("Field kits", line.kits, shift.kits),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 188. + 183. * i as f32;
        fill(Rect::new(x, 155., 173., 69.), INK);
        text(&f.body, label, x + 14., 179., 16, DIM);
        text(&f.bold, &stock.to_string(), x + 14., 211., 26, LIGHT);
        text(&f.bold, &format!("+{produced}"), x + 120., 209., 17, GREEN);
    }

    let mut order = None;
    for (product, label, y, cost, output) in [
        (Product::Rifles, "Rifles", 296., "1 steel", shift.rifles),
        (
            Product::Kits,
            "Field kits",
            358.,
            "1 steel + 1 cloth",
            shift.kits,
        ),
    ] {
        fill(Rect::new(188., y - 27., 905., 54.), INK);
        text(&f.bold, label, 203., y + 6., 19, LIGHT);
        let count = line.factories_with_limit(product, factories);
        center(&f.bold, &count.to_string(), 508., y + 7., 22, LIGHT);
        for (x, symbol, assigned) in [
            (457., "−", count.checked_sub(1)),
            (559., "+", count.checked_add(1)),
        ] {
            let rect = Rect::new(x - 19., y - 19., 38., 38.);
            if let Some(new_count) = assigned.filter(|&n| live && n <= factories) {
                if button(&f.bold, m, rect, symbol, false) {
                    let rifles = if product == Product::Rifles {
                        new_count
                    } else {
                        factories - new_count
                    };
                    order = Some(IndustryOrder::AllocateRifles(rifles));
                }
            } else {
                center(&f.bold, symbol, x, y + 5., 15, 0x748783);
            }
        }
        text(&f.body, cost, 623., y + 6., 17, DIM);
        center(&f.bold, &format!("+{output}"), 860., y + 6., 18, GREEN);
        let first = product == line.priority;
        if button(
            &f.bold,
            m,
            Rect::new(935., y - 19., 138., 38.),
            if first { "First" } else { "Set first" },
            first,
        ) && !first
            && live
        {
            order = Some(IndustryOrder::Prioritize(product));
        }
    }
    text(
        &f.body,
        "Owned provinces yield 100% resources + recruits. Occupied foreign land yields 50% resources and 0 recruits.",
        188.,
        430.,
        15,
        LIGHT,
    );
    text(
        &f.body,
        "Enact War Economy in Diplomacy [D] for +1 factory, or trade surplus goods with peaceful partners.",
        188.,
        458.,
        15,
        DIM,
    );
    if let Some(reason) = shift.shortage {
        let (head, adv) = reason.advice();
        fill(Rect::new(188., 490., 905., 76.), INK);
        fill(Rect::new(188., 490., 4., 76.), RED);
        text(&f.bold, head, 208., 522., 20, RED);
        text(&f.body, adv, 208., 548., 16, LIGHT);
    }
    if let Some(change) = order
        && let Err(error) = d.submit_action(t, DiplomacyAction::Industry(change))
    {
        d.notify(error);
    }
}

fn draw_staff(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(150., 49., 980., 622.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(152., 51., 976., 86.), INK);
    let player = d.local_player();
    let cspec = t.country(player).unwrap();
    let staff = d.game.country_state(player).unwrap().staff.clone();
    let hour = d.game.hour;
    text(&f.serif, "General staff", 186., 104., 38, LIGHT);
    text(
        &f.bold,
        &format!("{}   /   HOUR  {hour:02}", cspec.name),
        474.,
        99.,
        17,
        cspec.accent,
    );
    if button(
        &f.bold,
        m,
        Rect::new(978., 74., 124., 42.),
        "Close   Esc",
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = TheaterMenu::None;
        return;
    }

    let mut pending = None;
    let option = |column: usize, y: f32| Rect::new(474. + column as f32 * 183., y - 20., 168., 40.);
    text(&f.bold, "01   RESEARCH", 186., 182., 15, BRASS);
    for (col, (tech, name)) in [
        (Technology::Radios, "Field radios (+3 atk)"),
        (Technology::Works, "Field works (+4 hold)"),
    ]
    .into_iter()
    .enumerate()
    {
        let end_h = d.game.end_hour;
        let selected = staff.research == Some(tech);
        let allowed = staff.research.is_none() && hour + tech.duration() < end_h;
        let r = option(col, 204.);
        if !selected && (!allowed || hour >= end_h) {
            fill(r, INK);
            center(&f.bold, name, r.x + r.w / 2., r.y + 25., 13, DIM);
        } else if button(&f.bold, m, r, name, selected) && !selected {
            pending = Some(DiplomacyAction::Research(tech));
        }
    }

    text(&f.bold, "02   DOCTRINE", 186., 304., 15, BRASS);
    for (col, doctrine) in [Doctrine::Balanced, Doctrine::Maneuver, Doctrine::Entrench]
        .into_iter()
        .enumerate()
    {
        let selected = staff.doctrine == doctrine;
        if button(
            &f.bold,
            m,
            option(col, 312.),
            &format!("{doctrine:?}"),
            selected,
        ) && !selected
            && hour < d.game.end_hour
        {
            pending = Some(DiplomacyAction::Doctrine(doctrine));
        }
    }

    text(&f.bold, "03   BRIGADE DESIGN", 186., 394., 15, BRASS);
    let my_units: Vec<_> = t.units().iter().filter(|u| u.owner == player).collect();
    for (row, spec) in my_units.iter().take(3).enumerate() {
        let y = 432. + row as f32 * 52.;
        let alive = d.game.unit(spec.id).is_some_and(|u| u.strength > 0);
        let cur_kit = staff.designs.get(&spec.id).copied().unwrap_or_default();
        text(&f.bold, &spec.code, 186., y + 6., 16, cspec.accent);
        text(&f.body, &spec.name, 231., y + 6., 17, LIGHT);
        for (col, kit) in [Kit::Rifles, Kit::Assault, Kit::Sappers]
            .into_iter()
            .enumerate()
        {
            let selected = cur_kit == kit;
            let r = option(col, y);
            if !selected && (!alive || hour >= d.game.end_hour) {
                fill(r, INK);
                center(
                    &f.bold,
                    &format!("{kit:?}"),
                    r.x + r.w / 2.,
                    r.y + 25.,
                    14,
                    DIM,
                );
            } else if button(&f.bold, m, r, &format!("{kit:?}"), selected) && !selected {
                pending = Some(DiplomacyAction::Design { unit: spec.id, kit });
            }
        }
        let atk = staff.bonus(spec.id, false);
        let hold = staff.bonus(spec.id, true);
        text(
            &f.bold,
            &format!("+{atk}/+{hold}"),
            1030.,
            y + 6.,
            16,
            GREEN,
        );
    }

    if let Some(act) = pending
        && let Err(e) = d.submit_action(t, act)
    {
        d.notify(e);
    }
}

fn draw_summary(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(254., 92., 772., 536.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(256., 94., 768., 142.), INK);

    let standings = d.game.standings();
    let leader = standings[0].0;
    let leader_name = t.country(leader).map_or("?", |c| c.name.as_str());
    let title = if leader == d.local_player() {
        "Preeminent Power"
    } else {
        "Campaign Concluded"
    };
    center(
        &f.bold,
        &format!("{}   /   FINAL STANDINGS", t.name().to_uppercase()),
        640.,
        130.,
        13,
        BRASS,
    );
    center(
        &f.serif,
        title,
        640.,
        182.,
        44,
        if leader == d.local_player() {
            GREEN
        } else {
            LIGHT
        },
    );
    center(
        &f.body,
        &format!(
            "{leader_name} leads at H{} · {} treaties signed · {} battles fought",
            d.game.end_hour,
            d.game.treaties.len(),
            d.game.battles.len()
        ),
        640.,
        214.,
        16,
        DIM,
    );

    text(&f.bold, "COUNTRY", 292., 272., 14, BRASS);
    center(&f.bold, "OWNED", 540., 272., 14, BRASS);
    center(&f.bold, "CONTROLLED", 670., 272., 14, BRASS);
    center(&f.bold, "STRENGTH", 805., 272., 14, BRASS);
    center(&f.bold, "LOSSES", 930., 272., 14, BRASS);

    for (i, (cid, owned, controlled, strength)) in standings.into_iter().enumerate() {
        let y = 290. + i as f32 * 56.;
        let spec = t.country(cid).unwrap();
        let cs = &d.game.countries[&cid];
        line(vec2(290., y), vec2(990., y), 1., 0x415658);
        let label = if cid == d.local_player() {
            format!("{} (you)", spec.name)
        } else {
            spec.name.clone()
        };
        text(&f.bold, &label, 292., y + 36., 18, spec.accent);
        center(&f.bold, &owned.to_string(), 540., y + 36., 18, LIGHT);
        center(&f.bold, &controlled.to_string(), 670., y + 36., 18, LIGHT);
        center(&f.bold, &strength.to_string(), 805., y + 36., 18, LIGHT);
        center(&f.bold, &cs.losses.to_string(), 930., y + 36., 18, LIGHT);
    }

    if button(
        &f.bold,
        m,
        Rect::new(292., 546., 210., 44.),
        "Return to map",
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.summary = false;
    }
    if button(
        &f.bold,
        m,
        Rect::new(535., 546., 210., 44.),
        "Restart campaign",
        false,
    ) {
        d.summary = false;
        d.restart(t, d.local_player());
    }
    if button(
        &f.bold,
        m,
        Rect::new(778., 546., 210., 44.),
        "Review treaties",
        true,
    ) {
        d.summary = false;
        d.diplo_tab = DiploTab::Peace;
        d.menu = TheaterMenu::Diplomacy;
    }
}
