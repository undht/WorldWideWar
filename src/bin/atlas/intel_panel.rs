//! Intelligence, fog-of-war reconnaissance and coalition planning overlay
//! for v7 campaigns (`IntelView`-only, never leaks hidden enemy state).
use super::theater_ui::{TheaterDesk, TheaterMenu};
use super::*;
use frontier::diplomacy::{
    CountryId, DiplomacyAction, IntelView, RECON_COST_PC, RECON_DURATION_HOURS, SightSource,
    Theater,
};
use frontier::world::ProvinceId;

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

fn cname(t: &Theater, id: CountryId) -> &str {
    t.country(id).map_or("?", |c| c.name.as_str())
}

fn pname(t: &Theater, id: ProvinceId) -> &str {
    t.province(id).map_or("?", |p| p.name.as_str())
}

fn source_label(src: SightSource) -> &'static str {
    match src {
        SightSource::Own => "Own",
        SightSource::Ally => "Ally",
        SightSource::Recon => "Recon",
        SightSource::Combat => "Combat",
    }
}

pub(super) fn draw(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.78));
    let frame = Rect::new(88., 38., 1104., 644.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(90., 40., 1100., 76.), INK);

    let player = d.local_player();
    let Some(ci) = d.game.intel_country(player).cloned() else {
        d.menu = TheaterMenu::None;
        return;
    };
    let view = IntelView::from_campaign(t, &d.game, player);
    let pc = view.own_country.political;
    let live = d.game.hour < d.game.end_hour;

    text(&f.serif, f.tr("intel.title"), 118., 89., 33, LIGHT);
    let hr = format!("{:02}", d.game.hour);
    let vis = view.visible_provinces.len().to_string();
    let total = t.provinces().len().to_string();
    let pcs = pc.to_string();
    text(
        &f.bold,
        &f.fmt(
            "intel.header_meta",
            &[
                ("country", cname(t, player)),
                ("hour", &hr),
                ("vis", &vis),
                ("total", &total),
                ("pc", &pcs),
            ],
        ),
        504.,
        74.,
        15,
        t.country(player).map_or(LIGHT, |c| c.accent),
    );
    text(&f.body, f.tr("intel.subtitle"), 504., 97., 13, DIM);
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

    let mut pending: Option<DiplomacyAction> = None;

    // Top summary KPI cards (y = 126..196).
    let allies: Vec<String> = view
        .countries
        .iter()
        .copied()
        .filter(|&c| c != player && view.are_allied(player, c))
        .map(|c| cname(t, c).to_owned())
        .collect();
    let ally_txt = if allies.is_empty() {
        "None".to_owned()
    } else {
        allies.join(", ")
    };
    let cards = [
        ("OBSERVATIONS", format!("{}", ci.observations_made), GREEN),
        (
            "ALLY INTEL SHARES",
            format!("{}", ci.coalition_shares),
            0x98c9ed,
        ),
        ("RECON SWEEPS", format!("{}", ci.recon_sweeps_run), BRASS),
        ("SHARED ALLIES", ally_txt, LIGHT),
    ];
    for (i, (label, val, col)) in cards.into_iter().enumerate() {
        let x = 114. + i as f32 * 268.;
        let r = Rect::new(x, 126., 254., 68.);
        fill(r, INK);
        outline(r, 1., 0x476065);
        text(&f.bold, label, x + 14., 148., 12, BRASS);
        let sz = if val.len() > 14 { 15 } else { 22 };
        text(&f.bold, &val, x + 14., 178., sz, col);
    }

    // Left column: RECONNAISSANCE & FOG (x = 114..632, y = 210..448)
    text(
        &f.bold,
        &format!("RECONNAISSANCE SWEEP  ({RECON_COST_PC} PC · {RECON_DURATION_HOURS}h)"),
        114.,
        220.,
        13,
        BRASS,
    );
    let recon_box = Rect::new(114., 228., 518., 224.);
    fill(recon_box, INK);
    outline(recon_box, 1.3, 0x476065);

    let sel = d.target;
    let sel_vis = view.visible_provinces.contains(&sel);
    text(
        &f.bold,
        &format!(
            "Selected map province: {} ({})",
            pname(t, sel),
            if sel_vis { "LIVE" } else { "FOG" }
        ),
        130.,
        254.,
        15,
        LIGHT,
    );
    let can_recon_sel = live && pc >= RECON_COST_PC;
    if action_btn(
        f,
        m,
        Rect::new(130., 266., 226., 34.),
        &format!("Recon {} (-{RECON_COST_PC} PC)", pname(t, sel)),
        can_recon_sel,
        can_recon_sel && !sel_vis,
    ) {
        pending = Some(DiplomacyAction::DeployRecon { target: sel });
    }

    text(&f.bold, "DARK PROVINCES", 130., 324., 12, BRASS);
    let dark: Vec<ProvinceId> = t
        .provinces()
        .iter()
        .map(|p| p.id)
        .filter(|id| !view.visible_provinces.contains(id))
        .take(4)
        .collect();
    if dark.is_empty() {
        text(
            &f.body,
            "All provinces currently observed.",
            130.,
            348.,
            13,
            GREEN,
        );
    } else {
        for (i, pid) in dark.into_iter().enumerate() {
            let x = 130. + (i % 2) as f32 * 246.;
            let y = 334. + (i / 2) as f32 * 36.;
            if action_btn(
                f,
                m,
                Rect::new(x, y, 234., 28.),
                &format!("Scout {}", pname(t, pid)),
                can_recon_sel,
                false,
            ) {
                pending = Some(DiplomacyAction::DeployRecon { target: pid });
            }
        }
    }

    let active_txt = if ci.recon_sweeps.is_empty() {
        "Active sweeps: none".to_owned()
    } else {
        let items: Vec<String> = ci
            .recon_sweeps
            .iter()
            .take(3)
            .map(|s| format!("{} (H{})", pname(t, s.target), s.expires_hour))
            .collect();
        format!("Active: {}", items.join(", "))
    };
    text(&f.body, &active_txt, 130., 434., 13, 0x98c9ed);

    // Bottom-left: COALITION PLANNING (x = 114..632, y = 468..658)
    text(
        &f.bold,
        "COALITION FOCUS  (FREE · SHARED WITH ALLIES ONLY)",
        114.,
        476.,
        13,
        BRASS,
    );
    let coal_box = Rect::new(114., 484., 518., 172.);
    fill(coal_box, INK);
    outline(coal_box, 1.3, 0x476065);
    let my_focus = ci.coalition_focus;
    text(
        &f.bold,
        &format!(
            "Your shared focus: {}",
            my_focus.map_or("None", |p| pname(t, p))
        ),
        130.,
        510.,
        15,
        LIGHT,
    );
    if action_btn(
        f,
        m,
        Rect::new(130., 522., 234., 34.),
        &format!("Focus {}", pname(t, sel)),
        live && my_focus != Some(sel),
        false,
    ) {
        pending = Some(DiplomacyAction::SetCoalitionFocus { target: Some(sel) });
    }
    if action_btn(
        f,
        m,
        Rect::new(378., 522., 128., 34.),
        "Clear focus",
        live && my_focus.is_some(),
        false,
    ) {
        pending = Some(DiplomacyAction::SetCoalitionFocus { target: None });
    }
    let ally_focus_rows: Vec<(CountryId, ProvinceId)> = view
        .coalition_focuses
        .iter()
        .filter(|&(&c, _)| c != player)
        .map(|(&c, &p)| (c, p))
        .collect();
    if ally_focus_rows.is_empty() {
        text(
            &f.body,
            if allies.is_empty() {
                "Allied focuses appear here once an alliance is signed."
            } else {
                "Allies have not posted a shared coalition focus yet."
            },
            130.,
            584.,
            13,
            DIM,
        );
    } else {
        for (i, (cid, pid)) in ally_focus_rows.into_iter().take(2).enumerate() {
            text(
                &f.bold,
                &format!("{} focus -> {}", cname(t, cid), pname(t, pid)),
                130.,
                584. + i as f32 * 22.,
                14,
                0x98c9ed,
            );
        }
    }
    let ally_marches: Vec<String> = view
        .allied_units
        .iter()
        .filter(|u| u.strength > 0)
        .filter_map(|u| {
            let dest = u.path.last()?;
            let code = t
                .units()
                .iter()
                .find(|s| s.id == u.id)
                .map_or("?", |s| s.code.as_str());
            Some(format!("{code}->{}", pname(t, *dest)))
        })
        .collect();
    text(
        &f.body,
        &if ally_marches.is_empty() {
            "Allied orders: none moving".to_owned()
        } else {
            format!("Allied orders: {}", ally_marches.join(", "))
        },
        130.,
        638.,
        13,
        GREEN,
    );

    // Right column: OBSERVED FOREIGN UNITS LEDGER (x = 650..1166, y = 210..656)
    text(
        &f.bold,
        "OBSERVED FOREIGN UNITS  (NO SECRET PATHS)",
        650.,
        220.,
        13,
        BRASS,
    );
    let ledger = Rect::new(650., 228., 516., 428.);
    fill(ledger, INK);
    outline(ledger, 1.3, 0x476065);
    if view.observed_enemy_units.is_empty() {
        text(
            &f.body,
            "No foreign units observed yet. Deploy recon or ally with neighbors.",
            668.,
            262.,
            14,
            DIM,
        );
    } else {
        text(&f.bold, "UNIT", 666., 254., 12, BRASS);
        text(&f.bold, "OWNER", 734., 254., 12, BRASS);
        text(&f.bold, "LAST SEEN", 832., 254., 12, BRASS);
        text(&f.bold, "STR", 974., 254., 12, BRASS);
        text(&f.bold, "AGE", 1026., 254., 12, BRASS);
        text(&f.bold, "SRC", 1094., 254., 12, BRASS);
        for (i, u) in view.observed_enemy_units.iter().take(10).enumerate() {
            let y = 282. + i as f32 * 34.;
            line(vec2(664., y - 20.), vec2(1152., y - 20.), 1., 0x2d4144);
            let code = t
                .units()
                .iter()
                .find(|s| s.id == u.id)
                .map_or("?", |s| s.code.as_str());
            let stale = !view.visible_provinces.contains(&u.at);
            let col = if stale { DIM } else { LIGHT };
            text(&f.bold, code, 666., y, 14, col);
            text(
                &f.body,
                cname(t, u.owner),
                734.,
                y,
                14,
                t.country(u.owner).map_or(LIGHT, |c| c.accent),
            );
            text(&f.body, pname(t, u.at), 832., y, 14, col);
            text(&f.bold, &u.strength.to_string(), 974., y, 14, col);
            text(
                &f.body,
                &if stale {
                    format!("H{}*", u.seen_hour)
                } else {
                    format!("H{}", u.seen_hour)
                },
                1026.,
                y,
                13,
                if stale { BRASS } else { GREEN },
            );
            text(&f.body, source_label(u.source), 1094., y, 13, 0x98c9ed);
        }
        text(
            &f.body,
            "* = stale sighting (province currently under fog of war)",
            666.,
            636.,
            12,
            DIM,
        );
    }

    if let Some(act) = pending {
        match d.submit_action(t, act) {
            Ok(()) => {
                if d.is_mp() {
                    d.notify(format!("Order sent to server (H{}).", d.game.hour));
                } else {
                    d.notify("Intelligence orders updated.");
                }
            }
            Err(e) => d.notify(e),
        }
    }
}
