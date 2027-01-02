//! Air & Naval Command overlay for v6 maritime campaigns (Skerry Strait):
//! convoy building, sea-lane escort/raider allocation, air wing missions
//! (Air Superiority, Interdiction, Close Air Support), weather grounding,
//! and measurable escort cost / delivery loss / interception accounting.
use super::theater_ui::{TheaterDesk, TheaterMenu};
use super::*;
use frontier::{
    diplomacy::{
        AIR_WING_COST_STOCK, AMPHIBIOUS_PENALTY, AirMissionKind, AirZone, CONVOY_BUILD_COUNT,
        CONVOY_BUILD_PC, CONVOY_BUILD_STEEL, CountryId, DiplomacyAction, ESCORT_COST_STOCK,
        RAIDER_COST_STOCK, Theater,
    },
    network::{self, Weather},
};

fn action_btn(f: &Type, m: Vec2, r: Rect, label: &str, enabled: bool, highlight: bool) -> bool {
    if !enabled {
        fill(r, INK);
        outline(r, 1.2, 0x476065);
        center(
            &f.bold,
            label,
            r.x + r.w / 2.,
            r.y + r.h / 2. + 5.,
            13,
            0x6f8380,
        );
        false
    } else {
        button(&f.bold, m, r, label, highlight)
    }
}

fn zone_label(t: &Theater, zone: AirZone) -> String {
    match zone {
        AirZone::Province(p) => t
            .province(p)
            .map_or_else(|| format!("Prov {}", p.0), |pr| pr.name.clone()),
        AirZone::SeaLane(l) => t
            .sea_lane(l)
            .map_or_else(|| format!("Lane {}", l.0), |sl| sl.name.clone()),
    }
}

pub(super) fn draw(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.78));
    let frame = Rect::new(88., 38., 1104., 644.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(90., 40., 1100., 76.), INK);

    let player: CountryId = d.local_player();
    let cspec = t.country(player).unwrap();
    let cs = d.game.country_state(player).unwrap().clone();
    let Some(mc) = d.game.maritime_country(player).cloned() else {
        d.menu = TheaterMenu::None;
        return;
    };
    let weather = network::weather(d.game.hour, d.game.seed);
    let weather_str = match weather {
        Weather::Clear => "Clear (full air)",
        Weather::Rain => "Rain (reduced air)",
        Weather::Storm => "STORM (AIR GROUNDED)",
    };
    let weather_col = match weather {
        Weather::Clear => GREEN,
        Weather::Rain => 0x98c9ed,
        Weather::Storm => RED,
    };

    text(&f.serif, f.tr("maritime.title"), 118., 89., 34, LIGHT);
    text(
        &f.bold,
        &format!(
            "{}   /   H{:02}   /   Stock: {}   /   Steel: {}   /   PC: {}",
            cspec.name, d.game.hour, cs.stock, cs.industry.steel, cs.political
        ),
        466.,
        72.,
        15,
        cspec.accent,
    );
    text(
        &f.bold,
        &format!("Weather: {weather_str}"),
        466.,
        97.,
        14,
        weather_col,
    );

    if button(
        &f.bold,
        m,
        Rect::new(1046., 59., 120., 38.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = TheaterMenu::None;
        return;
    }

    let live = d.game.hour < d.game.end_hour;
    let mut pending: Option<DiplomacyAction> = None;

    // Top KPI & Fleet Pool Strip (y = 124..198).
    let escort_used = mc.assigned_escorts();
    let raider_used = mc.assigned_raiders();
    let air_used = mc.assigned_air_wings();
    let escort_hourly = escort_used * ESCORT_COST_STOCK
        + mc.air_missions
            .values()
            .filter(|o| o.kind == AirMissionKind::AirSuperiority)
            .map(|o| o.wings)
            .sum::<u32>()
            * if weather == Weather::Storm {
                0
            } else {
                AIR_WING_COST_STOCK
            };
    let off_hourly = raider_used * RAIDER_COST_STOCK
        + mc.air_missions
            .values()
            .filter(|o| o.kind != AirMissionKind::AirSuperiority)
            .map(|o| o.wings)
            .sum::<u32>()
            * if weather == Weather::Storm {
                0
            } else {
                AIR_WING_COST_STOCK
            };

    // Card 1: Convoys + Build button
    fill(Rect::new(114., 124., 270., 74.), INK);
    outline(Rect::new(114., 124., 270., 74.), 1., 0x476065);
    text(&f.bold, "CONVOYS", 126., 145., 12, BRASS);
    text(
        &f.bold,
        &format!("{}", mc.convoys),
        126.,
        174.,
        24,
        if mc.convoys < 4 { RED } else { LIGHT },
    );
    text(
        &f.body,
        &format!("{} lost", mc.convoys_lost),
        166.,
        174.,
        13,
        if mc.convoys_lost > 0 { RED } else { DIM },
    );
    let can_build = live
        && cs.industry.steel >= CONVOY_BUILD_STEEL
        && cs.political >= CONVOY_BUILD_PC
        && (d.game.controller(cs.depot) == Some(player)
            || t.ports()
                .iter()
                .any(|&p| d.game.controller(p) == Some(player)));
    if action_btn(
        f,
        m,
        Rect::new(236., 136., 138., 34.),
        &format!("+{CONVOY_BUILD_COUNT} Convoys"),
        can_build,
        can_build && mc.convoys < 8,
    ) {
        pending = Some(DiplomacyAction::BuildConvoys);
    }
    text(
        &f.body,
        &format!("{CONVOY_BUILD_STEEL} Stl · {CONVOY_BUILD_PC} PC"),
        258.,
        188.,
        12,
        DIM,
    );

    // Card 2: Naval Escorts
    fill(Rect::new(394., 124., 168., 74.), INK);
    outline(Rect::new(394., 124., 168., 74.), 1., 0x476065);
    text(&f.bold, "NAVAL ESCORTS", 406., 145., 12, BRASS);
    text(
        &f.bold,
        &format!("{escort_used} / {}", mc.escorts),
        406.,
        173.,
        21,
        GREEN,
    );
    text(
        &f.body,
        &format!("{ESCORT_COST_STOCK} stk/h · -2 int"),
        406.,
        190.,
        12,
        DIM,
    );

    // Card 3: Naval Raiders
    fill(Rect::new(572., 124., 168., 74.), INK);
    outline(Rect::new(572., 124., 168., 74.), 1., 0x476065);
    text(&f.bold, "NAVAL RAIDERS", 584., 145., 12, BRASS);
    text(
        &f.bold,
        &format!("{raider_used} / {}", mc.raiders),
        584.,
        173.,
        21,
        RED,
    );
    text(
        &f.body,
        &format!("{RAIDER_COST_STOCK} stk/h · +3 int"),
        584.,
        190.,
        12,
        DIM,
    );

    // Card 4: Air Wings
    fill(Rect::new(750., 124., 168., 74.), INK);
    outline(Rect::new(750., 124., 168., 74.), 1., 0x476065);
    text(&f.bold, "AIR WINGS", 762., 145., 12, BRASS);
    text(
        &f.bold,
        &format!("{air_used} / {}", mc.air_wings),
        762.,
        173.,
        21,
        0x98c9ed,
    );
    text(
        &f.body,
        &format!("{AIR_WING_COST_STOCK} stk/h · 0 Storm"),
        762.,
        190.,
        12,
        DIM,
    );

    // Card 5: Campaign Maritime Ledger
    fill(Rect::new(928., 124., 238., 74.), INK);
    outline(Rect::new(928., 124., 238., 74.), 1., 0x476065);
    text(&f.bold, "MARITIME LEDGER", 940., 145., 12, BRASS);
    text(
        &f.body,
        &format!(
            "Escort cost: {}   ·   Intcp: {}",
            mc.escort_cost_stock, mc.interceptions
        ),
        940.,
        168.,
        13,
        LIGHT,
    );
    text(
        &f.body,
        &format!(
            "Delivery lost: {}   ·   Ops: {}",
            mc.delivery_lost, mc.mission_cost_stock
        ),
        940.,
        188.,
        13,
        if mc.delivery_lost > 0 { RED } else { GREEN },
    );

    // Left column: SEA LANES (x = 114..706, y = 210..662)
    text(
        &f.bold,
        "SEA LANES   (EFFECTIVE CAPACITY, ESCORTS & RAIDERS)",
        114.,
        218.,
        13,
        BRASS,
    );
    for (idx, lane) in t.sea_lanes().iter().take(5).enumerate() {
        let y = 226. + idx as f32 * 86.;
        let row = Rect::new(114., y, 592., 78.);
        fill(row, INK);
        let snap = d.game.lane_status(t, player, lane.id);
        let border_col = if snap.effective_capacity == 0 {
            RED
        } else if snap.net_interdiction > 0 {
            BRASS
        } else if snap.escort_mitigation > 0 {
            GREEN
        } else {
            0x476065
        };
        outline(row, 1.4, border_col);

        let a_name = t
            .province(lane.endpoints[0])
            .map_or("?", |p| p.name.as_str());
        let b_name = t
            .province(lane.endpoints[1])
            .map_or("?", |p| p.name.as_str());
        text(
            &f.bold,
            &format!("S{} · {}", lane.id.0, lane.name),
            126.,
            y + 22.,
            15,
            LIGHT,
        );
        text(
            &f.body,
            &format!("{a_name} <-> {b_name} ({}h)", lane.hours),
            126.,
            y + 42.,
            13,
            DIM,
        );
        let status_txt = if snap.effective_capacity == 0 {
            format!(
                "CUT (0/{}) · Raw -{} · Mit +{}",
                snap.weather_capacity, snap.raw_interdiction, snap.escort_mitigation
            )
        } else if snap.net_interdiction > 0 {
            format!(
                "Cap {}/{} · Raw -{} · Mit +{} · Net -{}",
                snap.effective_capacity,
                snap.weather_capacity,
                snap.raw_interdiction,
                snap.escort_mitigation,
                snap.net_interdiction
            )
        } else if snap.escort_mitigation > 0 {
            format!(
                "Cap {}/{} · Protected (+{} mit)",
                snap.effective_capacity, snap.weather_capacity, snap.escort_mitigation
            )
        } else {
            format!(
                "Cap {}/{} (base {}) · Clear",
                snap.effective_capacity, snap.weather_capacity, snap.base_capacity
            )
        };
        text(
            &f.bold,
            &status_txt,
            126.,
            y + 64.,
            13,
            if snap.effective_capacity == 0 {
                RED
            } else if snap.net_interdiction > 0 {
                BRASS
            } else {
                GREEN
            },
        );

        // Escort stepper (right side of sea lane card)
        let my_esc = mc.escort_orders.get(&lane.id).copied().unwrap_or(0);
        let esc_free = mc.escorts.saturating_sub(escort_used);
        text(&f.bold, "ESC", 448., y + 20., 11, GREEN);
        if action_btn(
            f,
            m,
            Rect::new(432., y + 28., 28., 28.),
            "-",
            live && my_esc > 0,
            false,
        ) {
            pending = Some(DiplomacyAction::AssignEscorts {
                lane: lane.id,
                count: my_esc - 1,
            });
        }
        center(&f.bold, &my_esc.to_string(), 474., y + 48., 15, LIGHT);
        if action_btn(
            f,
            m,
            Rect::new(488., y + 28., 28., 28.),
            "+",
            live && esc_free > 0,
            false,
        ) {
            pending = Some(DiplomacyAction::AssignEscorts {
                lane: lane.id,
                count: my_esc + 1,
            });
        }

        // Raider stepper
        let my_raid = mc.raider_orders.get(&lane.id).copied().unwrap_or(0);
        let raid_free = mc.raiders.saturating_sub(raider_used);
        text(&f.bold, "RAID", 542., y + 20., 11, RED);
        if action_btn(
            f,
            m,
            Rect::new(530., y + 28., 28., 28.),
            "-",
            live && my_raid > 0,
            false,
        ) {
            pending = Some(DiplomacyAction::AssignRaiders {
                lane: lane.id,
                count: my_raid - 1,
            });
        }
        center(&f.bold, &my_raid.to_string(), 572., y + 48., 15, LIGHT);
        if action_btn(
            f,
            m,
            Rect::new(586., y + 28., 28., 28.),
            "+",
            live && raid_free > 0,
            false,
        ) {
            pending = Some(DiplomacyAction::AssignRaiders {
                lane: lane.id,
                count: my_raid + 1,
            });
        }

        // Quick target button for Air Planner
        let zone = AirZone::SeaLane(lane.id);
        let air_here = mc.air_missions.get(&zone);
        let air_btn_lbl = match air_here {
            Some(o) => format!("{} {}", o.kind.short(), o.wings),
            None => "Air".to_owned(),
        };
        if action_btn(
            f,
            m,
            Rect::new(626., y + 26., 68., 32.),
            &air_btn_lbl,
            true,
            d.air_zone == Some(zone),
        ) {
            d.air_zone = Some(zone);
            if d.air_kind == AirMissionKind::CloseAirSupport {
                d.air_kind = AirMissionKind::AirSuperiority;
            }
        }
    }

    // Right column: AIR MISSION PLANNER (x = 720..1166, y = 226..482)
    text(&f.bold, "AIR OPERATIONS", 720., 218., 13, BRASS);
    let planner = Rect::new(720., 226., 446., 254.);
    fill(planner, INK);
    outline(planner, 1.4, 0x476065);

    let sel_zone = d.air_zone.unwrap_or(AirZone::Province(d.target));
    if d.air_zone.is_none() {
        d.air_zone = Some(sel_zone);
    }

    text(&f.bold, "1. TARGET ZONE", 734., 249., 12, BRASS);
    let cur_zone_name = zone_label(t, sel_zone);
    let zone_kind = match sel_zone {
        AirZone::Province(_) => "Province",
        AirZone::SeaLane(_) => "Sea lane",
    };
    text(
        &f.bold,
        &format!("{zone_kind}: {cur_zone_name}"),
        734.,
        273.,
        16,
        LIGHT,
    );
    if button(
        &f.bold,
        m,
        Rect::new(734., 284., 196., 30.),
        "Use map province",
        matches!(sel_zone, AirZone::Province(p) if p == d.target),
    ) {
        d.air_zone = Some(AirZone::Province(d.target));
    }
    if button(
        &f.bold,
        m,
        Rect::new(940., 284., 212., 30.),
        "Next sea lane >",
        matches!(sel_zone, AirZone::SeaLane(_)),
    ) && !t.sea_lanes().is_empty()
    {
        let next = match sel_zone {
            AirZone::SeaLane(cur) => {
                let idx = t
                    .sea_lanes()
                    .iter()
                    .position(|l| l.id == cur)
                    .map_or(0, |i| (i + 1) % t.sea_lanes().len());
                t.sea_lanes()[idx].id
            }
            AirZone::Province(_) => t.sea_lanes()[0].id,
        };
        d.air_zone = Some(AirZone::SeaLane(next));
        if d.air_kind == AirMissionKind::CloseAirSupport {
            d.air_kind = AirMissionKind::AirSuperiority;
        }
    }

    let sel_zone = d.air_zone.unwrap_or(AirZone::Province(d.target));
    text(&f.bold, "2. MISSION TYPE", 734., 336., 12, BRASS);
    for (i, (kind, lbl, ok)) in [
        (AirMissionKind::AirSuperiority, "Air Sup", true),
        (AirMissionKind::Interdiction, "Interdict", true),
        (
            AirMissionKind::CloseAirSupport,
            "CAS (+3)",
            matches!(sel_zone, AirZone::Province(_)),
        ),
        (AirMissionKind::Recon, "Recon", true),
    ]
    .into_iter()
    .enumerate()
    {
        if action_btn(
            f,
            m,
            Rect::new(734. + i as f32 * 106., 346., 100., 32.),
            lbl,
            ok,
            d.air_kind == kind,
        ) {
            d.air_kind = kind;
        }
    }

    text(&f.bold, "3. ASSIGN WINGS TO ZONE", 734., 402., 12, BRASS);
    let cur_on_zone = mc.air_missions.get(&sel_zone).map_or(0, |o| o.wings);
    let air_free = mc.air_wings.saturating_sub(air_used);
    if action_btn(
        f,
        m,
        Rect::new(734., 414., 38., 34.),
        "-",
        live && cur_on_zone > 0,
        false,
    ) {
        pending = Some(DiplomacyAction::AssignAirMission {
            zone: sel_zone,
            kind: d.air_kind,
            wings: cur_on_zone - 1,
        });
    }
    center(
        &f.bold,
        &format!(
            "{cur_on_zone} wing{}",
            if cur_on_zone == 1 { "" } else { "s" }
        ),
        826.,
        437.,
        16,
        LIGHT,
    );
    if action_btn(
        f,
        m,
        Rect::new(880., 414., 38., 34.),
        "+",
        live && air_free > 0,
        false,
    ) {
        pending = Some(DiplomacyAction::AssignAirMission {
            zone: sel_zone,
            kind: d.air_kind,
            wings: cur_on_zone + 1,
        });
    }
    if action_btn(
        f,
        m,
        Rect::new(932., 414., 106., 34.),
        "Apply kind",
        live && cur_on_zone > 0,
        false,
    ) {
        pending = Some(DiplomacyAction::AssignAirMission {
            zone: sel_zone,
            kind: d.air_kind,
            wings: cur_on_zone,
        });
    }
    if action_btn(
        f,
        m,
        Rect::new(1046., 414., 106., 34.),
        "Stand down",
        live && cur_on_zone > 0,
        false,
    ) {
        pending = Some(DiplomacyAction::AssignAirMission {
            zone: sel_zone,
            kind: d.air_kind,
            wings: 0,
        });
    }
    text(
        &f.body,
        "Tip: Click a beachhead on the map, press N, then assign CAS.",
        734.,
        468.,
        12,
        DIM,
    );

    // Bottom-right card: ACTIVE AIR MISSIONS & RULES SUMMARY (y = 492..656)
    let brief = Rect::new(720., 492., 446., 164.);
    fill(brief, INK);
    outline(brief, 1.4, 0x476065);
    text(
        &f.bold,
        &format!("ACTIVE MISSIONS  ·  UPKEEP: {escort_hourly} DEF / {off_hourly} OFF STK/H"),
        734.,
        514.,
        12,
        BRASS,
    );
    if mc.air_missions.is_empty() {
        text(
            &f.body,
            "No active air missions assigned.",
            734.,
            540.,
            14,
            DIM,
        );
    } else {
        for (i, (&zone, &order)) in mc.air_missions.iter().take(3).enumerate() {
            let y = 538. + i as f32 * 24.;
            text(
                &f.body,
                &format!(
                    "{} · {} ({} wing{})",
                    order.kind.short(),
                    zone_label(t, zone),
                    order.wings,
                    if order.wings == 1 { "" } else { "s" }
                ),
                734.,
                y,
                14,
                0x98c9ed,
            );
            if action_btn(
                f,
                m,
                Rect::new(1082., y - 16., 70., 21.),
                "Clear",
                live,
                false,
            ) {
                pending = Some(DiplomacyAction::AssignAirMission {
                    zone,
                    kind: order.kind,
                    wings: 0,
                });
            }
        }
    }
    text(
        &f.body,
        &format!(
            "Amphibious assault: -{AMPHIBIOUS_PENALTY} combat power on landing (offset with CAS)."
        ),
        734.,
        626.,
        12,
        LIGHT,
    );
    text(
        &f.body,
        "Cut sea lane (cap 0) isolates beachheads & traps defeated units.",
        734.,
        645.,
        12,
        DIM,
    );

    if let Some(act) = pending {
        match d.submit_action(t, act) {
            Ok(()) => {
                if d.is_mp() {
                    d.notify(format!("Order sent to server (H{}).", d.game.hour));
                } else {
                    d.notify("Air & naval orders updated.");
                }
            }
            Err(e) => d.notify(e),
        }
    }
}
