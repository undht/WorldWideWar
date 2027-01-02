//! Diplomacy & statecraft overlay for multi-country v5 campaigns:
//! Relations & Politics, Trade offers/agreements, and Peace conferences.
use super::theater_ui::{DiploTab, TheaterDesk};
use super::*;
use frontier::diplomacy::{
    ALLIANCE_COST, CountryId, DEFAULT_TRUCE_HOURS, DiplomacyAction, DiplomaticCampaign,
    EMBARGO_COST, LEAVE_ALLIANCE_COST, PolicyKind, REQUISITION_COST, TerritoryTerm, Theater,
    TradeGood, WAR_COST, WAR_ECONOMY_COST,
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

fn caccent(t: &Theater, id: CountryId) -> u32 {
    t.country(id).map_or(LIGHT, |c| c.accent)
}

fn pname(t: &Theater, id: ProvinceId) -> &str {
    t.province(id).map_or("?", |p| p.name.as_str())
}

pub(super) fn draw(t: &Theater, d: &mut TheaterDesk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.76));
    let frame = Rect::new(88., 38., 1104., 644.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(90., 40., 1100., 76.), INK);

    let player = d.local_player();
    let pstate = d.game.country_state(player).unwrap();
    let depot_ok = d.game.controller(pstate.depot) == Some(player);
    text(&f.serif, f.tr("diplo.title"), 118., 89., 34, LIGHT);
    text(
        &f.bold,
        &format!(
            "{}   /   H{:02}   /   Political capital: {} ({})",
            cname(t, player),
            d.game.hour,
            pstate.political,
            if depot_ok { "+1/h" } else { "+0/h depot lost" }
        ),
        472.,
        86.,
        16,
        caccent(t, player),
    );
    if button(
        &f.bold,
        m,
        Rect::new(1046., 59., 120., 38.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = super::theater_ui::TheaterMenu::None;
        return;
    }

    // Tabs row.
    let pending_rel = d
        .game
        .alliance_proposals
        .iter()
        .filter(|p| p.to == player)
        .count();
    let pending_trade = d
        .game
        .trade_offers
        .iter()
        .filter(|o| o.to == player)
        .count();
    let pending_peace = d
        .game
        .peace_proposals
        .iter()
        .filter(|p| p.recipient == player)
        .count();
    let tabs = [
        (
            DiploTab::Relations,
            if pending_rel > 0 {
                format!("Relations & Politics  ({pending_rel})")
            } else {
                "Relations & Politics".to_owned()
            },
        ),
        (
            DiploTab::Trade,
            if pending_trade > 0 {
                format!("Trade  ({pending_trade})")
            } else {
                "Trade".to_owned()
            },
        ),
        (
            DiploTab::Peace,
            if pending_peace > 0 {
                format!("Peace & Treaties  ({pending_peace})")
            } else {
                "Peace & Treaties".to_owned()
            },
        ),
    ];
    for (i, (tab, label)) in tabs.into_iter().enumerate() {
        let r = Rect::new(118. + i as f32 * 244., 128., 234., 36.);
        if button(&f.bold, m, r, &label, d.diplo_tab == tab) {
            d.diplo_tab = tab;
        }
    }
    line(vec2(118., 174.), vec2(1164., 174.), 1., 0x476065);

    let mut pending_action: Option<DiplomacyAction> = None;
    match d.diplo_tab {
        DiploTab::Relations => draw_relations(t, d, f, m, &mut pending_action),
        DiploTab::Trade => draw_trade(t, d, f, m, &mut pending_action),
        DiploTab::Peace => draw_peace(t, d, f, m, &mut pending_action),
    }

    if let Some(action) = pending_action {
        match d.submit_action(t, action) {
            Ok(()) => {
                if d.is_mp() {
                    d.notify(format!("Order sent to server (H{}).", d.game.hour));
                } else {
                    let msg = d
                        .game
                        .messages
                        .last()
                        .cloned()
                        .unwrap_or_else(|| "Diplomatic action applied.".into());
                    d.notify(msg);
                }
            }
            Err(err) => d.notify(format!("Refused: {err}")),
        }
    }

    // Footer feedback strip.
    fill(Rect::new(118., 630., 1046., 36.), INK);
    let end_msg;
    let (note, tint) = if d.game.hour >= d.game.end_hour {
        end_msg = format!(
            "Campaign ended at H{}. Restart to negotiate new actions.",
            d.game.end_hour
        );
        (end_msg.as_str(), DIM)
    } else if get_time() < d.notice && d.note.starts_with("Refused:") {
        (d.note.as_str(), RED)
    } else if get_time() < d.notice {
        (d.note.as_str(), GREEN)
    } else {
        (
            "Disabled actions show their requirement below each card. Close and press Play for AI responses.",
            DIM,
        )
    };
    text(&f.body, note, 134., 653., 15, tint);
}

fn draw_relations(
    t: &Theater,
    d: &TheaterDesk,
    f: &Type,
    m: Vec2,
    pending: &mut Option<DiplomacyAction>,
) {
    let g = &d.game;
    let player = d.local_player();
    let pstate = g.country_state(player).unwrap();
    let live = g.hour < g.end_hour;

    // Alliance banner.
    let alliance_text = if let Some(aid) = g.alliance_of(player) {
        let a = &g.alliances[&aid];
        let members: Vec<_> = a.members.iter().map(|&c| cname(t, c)).collect();
        format!("YOUR ALLIANCE: {}  ({})", a.name, members.join(", "))
    } else {
        "YOUR ALLIANCE: Unaligned (propose an alliance below for shared transit and supply)"
            .to_owned()
    };
    text(&f.bold, &alliance_text, 118., 200., 15, BRASS);
    if g.alliance_of(player).is_some() {
        let leave_check = preview_check(t, g, player, DiplomacyAction::LeaveAlliance);
        if action_btn(
            f,
            m,
            Rect::new(974., 180., 190., 32.),
            &format!("Leave ({LEAVE_ALLIANCE_COST} PC)"),
            live && leave_check.is_ok(),
            false,
        ) {
            *pending = Some(DiplomacyAction::LeaveAlliance);
        }
    }

    // Foreign power cards (data-driven for arbitrary N countries).
    let others: Vec<_> = t.countries().iter().filter(|c| c.id != player).collect();
    for (idx, spec) in others.iter().take(3).enumerate() {
        let other = spec.id;
        let y = 222. + idx as f32 * 130.;
        let card = Rect::new(118., y, 1046., 118.);
        fill(card, INK);
        fill(Rect::new(118., y, 6., 118.), spec.accent);

        let status = if g.at_war(player, other) {
            ("AT WAR", RED)
        } else if g.are_allied(player, other) {
            ("ALLIED", GREEN)
        } else if let Some(until) = g.truce_until(player, other) {
            let _ = until;
            ("TRUCE", BRASS)
        } else if g.embargoed(player, other) {
            ("EMBARGOED", RED)
        } else {
            ("NEUTRAL", DIM)
        };
        text(&f.serif, &spec.name, 138., y + 32., 24, LIGHT);
        text(&f.bold, status.0, 290., y + 30., 15, status.1);

        let owned = g.owned_count(other);
        let ctrl = g.controlled_count(other);
        let depot_ok = g.controller(g.depot(other)) == Some(other);
        let truce_note = g
            .truce_until(player, other)
            .map(|u| format!("  ·  Truce to H{u}"))
            .unwrap_or_default();
        text(
            &f.body,
            &format!(
                "Owns {owned}  ·  Controls {ctrl}  ·  Depot {}{truce_note}",
                if depot_ok { "held" } else { "CAPTURED" }
            ),
            138.,
            y + 58.,
            15,
            DIM,
        );

        let incoming_ally = g
            .alliance_proposals
            .iter()
            .find(|p| p.from == other && p.to == player);
        let joinable_war = g.wars.values().find(|w| {
            !w.contains(player)
                && (w.attackers.iter().any(|&a| g.are_allied(player, a))
                    != w.defenders.iter().any(|&def| g.are_allied(player, def)))
                && w.contains(other)
        });

        let mut reasons = Vec::new();

        // Button 1: Alliance / Accept alliance.
        let r1 = Rect::new(506., y + 14., 210., 38.);
        if let Some(prop) = incoming_ally {
            if action_btn(f, m, r1, "Accept alliance (0 PC)", live, true) {
                *pending = Some(DiplomacyAction::AcceptAlliance { proposal: prop.id });
            }
        } else {
            let act = DiplomacyAction::ProposeAlliance { target: other };
            let check = preview_check(t, g, player, act.clone());
            if let Err(ref e) = check {
                reasons.push(format!("Alliance: {e}"));
            }
            if action_btn(
                f,
                m,
                r1,
                &format!("Propose alliance ({ALLIANCE_COST} PC)"),
                live && check.is_ok(),
                false,
            ) {
                *pending = Some(act);
            }
        }

        // Button 2: Declare war / Join ally's war.
        let r2 = Rect::new(728., y + 14., 206., 38.);
        if let Some(war) = joinable_war {
            let act = DiplomacyAction::JoinWar { war: war.id };
            let ok = preview_check(t, g, player, act.clone()).is_ok();
            if action_btn(f, m, r2, "Join ally war (0 PC)", live && ok, true) {
                *pending = Some(act);
            }
        } else {
            let act = DiplomacyAction::DeclareWar { target: other };
            let check = preview_check(t, g, player, act.clone());
            if let Err(ref e) = check {
                reasons.push(format!("War: {e}"));
            }
            if action_btn(
                f,
                m,
                r2,
                &format!("Declare war ({WAR_COST} PC)"),
                live && check.is_ok(),
                false,
            ) {
                *pending = Some(act);
            }
        }

        // Button 3: Embargo / Lift embargo.
        let r3 = Rect::new(946., y + 14., 202., 38.);
        let active_embargo = g.embargoes_target(player, other);
        let emb_act = DiplomacyAction::SetEmbargo {
            target: other,
            active: !active_embargo,
        };
        let emb_check = preview_check(t, g, player, emb_act.clone());
        let emb_label = if active_embargo {
            "Lift embargo (0 PC)".to_owned()
        } else {
            format!("Embargo ({EMBARGO_COST} PC)")
        };
        if action_btn(
            f,
            m,
            r3,
            &emb_label,
            live && emb_check.is_ok(),
            active_embargo,
        ) {
            *pending = Some(emb_act);
        }

        // Explanation line showing consequences or disabled reason.
        let explain = if g.at_war(player, other) {
            "At war: open Peace & Treaties to negotiate territory transfers or return.".to_owned()
        } else if g.are_allied(player, other) {
            "Allied: troops and supply lines pass freely; allies fight together against enemies."
                .to_owned()
        } else if !reasons.is_empty() {
            reasons.join("   |   ")
        } else {
            "Alliance grants transit & supply access. War calls allies and breaks enemy trade."
                .to_owned()
        };
        text(&f.body, &explain, 138., y + 96., 14, LIGHT);
    }

    // Domestic Politics strip.
    let py = 492.;
    text(&f.bold, "DOMESTIC POLITICAL DECISIONS", 118., py, 14, BRASS);
    let econ_act = DiplomacyAction::EnactPolicy(PolicyKind::WarEconomy);
    let econ_check = preview_check(t, g, player, econ_act.clone());
    fill(Rect::new(118., py + 12., 512., 108.), INK);
    text(&f.bold, "War Economy", 136., py + 41., 18, LIGHT);
    text(
        &f.body,
        "+1 permanent factory and +2 rifles & field kits.",
        136.,
        py + 75.,
        15,
        DIM,
    );
    text(
        &f.body,
        &if pstate.war_economy {
            format!("Active ({} factories online).", pstate.factories)
        } else if let Err(ref e) = econ_check {
            format!("Unavailable: {e}.")
        } else {
            format!("Cost: {WAR_ECONOMY_COST} PC (one-time decree).")
        },
        136.,
        py + 101.,
        14,
        if pstate.war_economy { GREEN } else { LIGHT },
    );
    if action_btn(
        f,
        m,
        Rect::new(436., py + 18., 178., 34.),
        if pstate.war_economy {
            "Enacted"
        } else {
            "Enact (8 PC)"
        },
        live && econ_check.is_ok(),
        false,
    ) {
        *pending = Some(econ_act);
    }

    let req_act = DiplomacyAction::EnactPolicy(PolicyKind::RequisitionSupplies);
    let req_check = preview_check(t, g, player, req_act.clone());
    fill(Rect::new(652., py + 12., 512., 108.), INK);
    text(&f.bold, "Requisition Supplies", 670., py + 41., 18, LIGHT);
    text(
        &f.body,
        "+40 depot supply, +2 steel and +2 cloth (6h cooldown).",
        670.,
        py + 75.,
        15,
        DIM,
    );
    text(
        &f.body,
        &if let Err(ref e) = req_check {
            format!("Unavailable: {e}.")
        } else {
            format!("Ready · Cost: {REQUISITION_COST} PC.")
        },
        670.,
        py + 101.,
        14,
        if req_check.is_ok() { GREEN } else { DIM },
    );
    if action_btn(
        f,
        m,
        Rect::new(970., py + 18., 178., 34.),
        &format!("Requisition ({REQUISITION_COST} PC)"),
        live && req_check.is_ok(),
        false,
    ) {
        *pending = Some(req_act);
    }
}

fn draw_trade(
    t: &Theater,
    d: &mut TheaterDesk,
    f: &Type,
    m: Vec2,
    pending: &mut Option<DiplomacyAction>,
) {
    let g = &d.game;
    let player = d.local_player();
    let live = g.hour < g.end_hour;

    // Stocks header.
    text(
        &f.bold,
        &format!(
            "AVAILABLE TO TRADE:   Steel {}   ·   Cloth {}   ·   Depot supplies {}",
            g.good_stock(player, TradeGood::Steel),
            g.good_stock(player, TradeGood::Cloth),
            g.good_stock(player, TradeGood::Supplies)
        ),
        118.,
        200.,
        15,
        BRASS,
    );

    // Left column: Propose new trade offer.
    fill(Rect::new(118., 216., 496., 392.), INK);
    text(
        &f.bold,
        "PROPOSE HOURLY TRADE AGREEMENT",
        136.,
        246.,
        15,
        BRASS,
    );

    let others: Vec<CountryId> = t
        .countries()
        .iter()
        .filter(|c| c.id != player)
        .map(|c| c.id)
        .collect();
    if !others.contains(&d.trade_partner)
        && let Some(&first) = others.first()
    {
        d.trade_partner = first;
    }

    text(&f.body, "Partner", 136., 282., 15, DIM);
    for (i, &cid) in others.iter().enumerate() {
        let r = Rect::new(230. + i as f32 * 124., 262., 116., 32.);
        if button(&f.bold, m, r, cname(t, cid), d.trade_partner == cid) {
            d.trade_partner = cid;
        }
    }

    let goods = [TradeGood::Steel, TradeGood::Cloth, TradeGood::Supplies];
    text(&f.body, "You give", 136., 334., 15, DIM);
    for (i, good) in goods.iter().enumerate() {
        let r = Rect::new(230. + i as f32 * 124., 314., 116., 32.);
        if button(&f.bold, m, r, good.label(), d.trade_give == *good) {
            d.trade_give = *good;
            if d.trade_want == *good {
                d.trade_want = goods[(i + 1) % goods.len()];
            }
        }
    }
    text(&f.body, "Amount", 136., 378., 15, DIM);
    for (i, amt) in [1u32, 2, 5, 10].into_iter().enumerate() {
        let r = Rect::new(230. + i as f32 * 90., 358., 82., 30.);
        if button(&f.bold, m, r, &amt.to_string(), d.trade_give_amt == amt) {
            d.trade_give_amt = amt;
        }
    }

    text(&f.body, "You ask", 136., 426., 15, DIM);
    for (i, good) in goods.iter().enumerate() {
        let r = Rect::new(230. + i as f32 * 124., 406., 116., 32.);
        if button(&f.bold, m, r, good.label(), d.trade_want == *good) {
            d.trade_want = *good;
            if d.trade_give == *good {
                d.trade_give = goods[(i + 1) % goods.len()];
            }
        }
    }
    text(&f.body, "Amount", 136., 470., 15, DIM);
    for (i, amt) in [1u32, 2, 5, 10].into_iter().enumerate() {
        let r = Rect::new(230. + i as f32 * 90., 450., 82., 30.);
        if button(&f.bold, m, r, &amt.to_string(), d.trade_want_amt == amt) {
            d.trade_want_amt = amt;
        }
    }

    let offer_act = DiplomacyAction::ProposeTrade {
        to: d.trade_partner,
        give_good: d.trade_give,
        give_amount: d.trade_give_amt,
        want_good: d.trade_want,
        want_amount: d.trade_want_amt,
    };
    let offer_check = preview_check(t, g, player, offer_act.clone());
    let (summary, tint) = match &offer_check {
        Ok(()) => (
            format!(
                "Route open · Swap {} {} for {} {} per hour with {}.",
                d.trade_give_amt,
                d.trade_give.label(),
                d.trade_want_amt,
                d.trade_want.label(),
                cname(t, d.trade_partner)
            ),
            GREEN,
        ),
        Err(reason) => (format!("Blocked: {reason}"), RED),
    };
    text(&f.body, &summary, 136., 522., 14, tint);
    if action_btn(
        f,
        m,
        Rect::new(136., 544., 224., 42.),
        "Send trade offer",
        live && offer_check.is_ok(),
        true,
    ) {
        *pending = Some(offer_act);
    }

    // Right column: Pending offers & active agreements.
    fill(Rect::new(634., 216., 530., 184.), INK);
    text(&f.bold, "PENDING OFFERS", 652., 244., 14, BRASS);
    let my_offers: Vec<_> = g
        .trade_offers
        .iter()
        .filter(|o| o.from == player || o.to == player)
        .collect();
    if my_offers.is_empty() {
        text(&f.body, "No pending trade offers.", 652., 278., 15, DIM);
    } else {
        for (i, o) in my_offers.iter().take(3).enumerate() {
            let y = 264. + i as f32 * 42.;
            let desc = format!(
                "{} -> {}: {} {} for {} {}",
                cname(t, o.from),
                cname(t, o.to),
                o.give_amount,
                o.give_good.label(),
                o.want_amount,
                o.want_good.label()
            );
            text(&f.body, &desc, 652., y + 20., 14, LIGHT);
            if o.to == player {
                let acc = DiplomacyAction::AcceptTrade { offer: o.id };
                let ok = preview_check(t, g, player, acc.clone()).is_ok();
                if action_btn(
                    f,
                    m,
                    Rect::new(974., y, 86., 28.),
                    "Accept",
                    live && ok,
                    true,
                ) {
                    *pending = Some(acc);
                }
                if action_btn(f, m, Rect::new(1066., y, 84., 28.), "Decline", live, false) {
                    *pending = Some(DiplomacyAction::RejectTrade { offer: o.id });
                }
            } else if action_btn(
                f,
                m,
                Rect::new(1046., y, 104., 28.),
                "Withdraw",
                live,
                false,
            ) {
                *pending = Some(DiplomacyAction::RejectTrade { offer: o.id });
            }
        }
    }

    fill(Rect::new(634., 416., 530., 192.), INK);
    text(&f.bold, "ACTIVE AGREEMENTS", 652., 444., 14, BRASS);
    let my_deals: Vec<_> = g
        .trade_agreements
        .iter()
        .filter(|a| a.from == player || a.to == player)
        .collect();
    if my_deals.is_empty() {
        text(
            &f.body,
            "No active trade agreements. Trade stops on war or embargo.",
            652.,
            478.,
            14,
            DIM,
        );
    } else {
        for (i, a) in my_deals.iter().take(3).enumerate() {
            let y = 462. + i as f32 * 46.;
            let desc = format!(
                "{} {} {} <-> {} {} {}  ({})",
                cname(t, a.from),
                a.give_amount,
                a.give_good.label(),
                cname(t, a.to),
                a.want_amount,
                a.want_good.label(),
                a.last_status
            );
            text(&f.body, &desc, 652., y + 18., 13, LIGHT);
            text(
                &f.body,
                &format!("{} transfers completed", a.transfers),
                652.,
                y + 36.,
                12,
                DIM,
            );
            if action_btn(
                f,
                m,
                Rect::new(1056., y + 4., 94., 30.),
                "Cancel",
                live,
                false,
            ) {
                *pending = Some(DiplomacyAction::CancelTrade { agreement: a.id });
            }
        }
    }
}

fn draw_peace(
    t: &Theater,
    d: &mut TheaterDesk,
    f: &Type,
    m: Vec2,
    pending: &mut Option<DiplomacyAction>,
) {
    let g = &d.game;
    let player = d.local_player();
    let live = g.hour < g.end_hour;

    let player_wars: Vec<_> = g
        .wars
        .values()
        .filter(|w| w.contains(player))
        .cloned()
        .collect();

    if player_wars.is_empty() {
        fill(Rect::new(118., 196., 1046., 140.), INK);
        text(&f.bold, "NO ACTIVE WARS", 138., 230., 16, GREEN);
        text(
            &f.body,
            "You are currently at peace. Declare war in Relations & Politics to contest territory.",
            138.,
            262.,
            16,
            LIGHT,
        );
        let truces: Vec<String> = g
            .truces
            .iter()
            .filter(|tr| tr.a == player || tr.b == player)
            .map(|tr| {
                let other = if tr.a == player { tr.b } else { tr.a };
                format!("Truce with {} until H{}", cname(t, other), tr.until)
            })
            .collect();
        if !truces.is_empty() {
            text(&f.bold, &truces.join("   ·   "), 138., 298., 15, BRASS);
        }
    } else {
        let war = &player_wars[0];
        let atk: Vec<_> = war.attackers.iter().map(|&c| cname(t, c)).collect();
        let def: Vec<_> = war.defenders.iter().map(|&c| cname(t, c)).collect();
        let opponents: Vec<CountryId> = if war.attackers.contains(&player) {
            war.defenders.iter().copied().collect()
        } else {
            war.attackers.iter().copied().collect()
        };
        let recipient = opponents[0];

        fill(Rect::new(118., 192., 620., 280.), INK);
        text(
            &f.bold,
            &format!(
                "PEACE CONFERENCE   /   {}  ({} vs {})",
                war.name,
                atk.join("+"),
                def.join("+")
            ),
            136.,
            220.,
            14,
            BRASS,
        );

        let occupied = g.occupied_in_war(war.id);
        if occupied.is_empty() {
            text(
                &f.body,
                "No provinces are currently occupied. You can offer a white peace (status quo).",
                136.,
                258.,
                15,
                LIGHT,
            );
        } else {
            text(
                &f.body,
                "Click each occupied province to toggle Return vs Transfer of legal ownership:",
                136.,
                248.,
                14,
                DIM,
            );
            for (i, &(prov, owner, occupier)) in occupied.iter().take(4).enumerate() {
                let y = 262. + i as f32 * 38.;
                let transfer = d.peace_transfers.contains(&prov);
                text(
                    &f.bold,
                    &format!(
                        "{}  (Owner: {} -> Occupier: {})",
                        pname(t, prov),
                        cname(t, owner),
                        cname(t, occupier)
                    ),
                    136.,
                    y + 21.,
                    14,
                    LIGHT,
                );
                let label = if transfer {
                    format!("Transfer -> {}", cname(t, occupier))
                } else {
                    format!("Return -> {}", cname(t, owner))
                };
                if button(&f.bold, m, Rect::new(506., y, 214., 30.), &label, transfer) {
                    if transfer {
                        d.peace_transfers.remove(&prov);
                    } else {
                        d.peace_transfers.insert(prov);
                    }
                }
            }
        }

        // Build terms from current toggles.
        let mut terms = Vec::new();
        for &(prov, _owner, occupier) in &occupied {
            if d.peace_transfers.contains(&prov) {
                terms.push(TerritoryTerm::Transfer {
                    province: prov,
                    to: occupier,
                });
            } else {
                terms.push(TerritoryTerm::Return(prov));
            }
        }
        let prop_act = DiplomacyAction::ProposePeace {
            war: war.id,
            to: recipient,
            terms,
            truce_hours: DEFAULT_TRUCE_HOURS,
        };
        let prop_check = preview_check(t, g, player, prop_act.clone());
        let explain = match &prop_check {
            Ok(()) => format!(
                "Ends hostilities with {} ({DEFAULT_TRUCE_HOURS}h truce) and withdraws displaced units.",
                cname(t, recipient)
            ),
            Err(e) => format!("Invalid terms: {e}"),
        };
        text(
            &f.body,
            &explain,
            136.,
            426.,
            13,
            if prop_check.is_ok() { GREEN } else { RED },
        );
        if action_btn(
            f,
            m,
            Rect::new(136., 434., 262., 30.),
            &format!("Propose peace to {} (0 PC)", cname(t, recipient)),
            live && prop_check.is_ok(),
            true,
        ) {
            *pending = Some(prop_act);
        }

        // Right box: incoming & outgoing peace proposals.
        fill(Rect::new(756., 192., 408., 280.), INK);
        text(&f.bold, "PENDING PEACE PROPOSALS", 774., 220., 14, BRASS);
        let my_props: Vec<_> = g
            .peace_proposals
            .iter()
            .filter(|p| p.proposer == player || p.recipient == player)
            .collect();
        if my_props.is_empty() {
            text(&f.body, "No pending peace proposals.", 774., 256., 14, DIM);
            text(
                &f.body,
                "Press Play after sending so opponents respond.",
                774.,
                280.,
                14,
                DIM,
            );
        } else {
            for (i, p) in my_props.iter().take(3).enumerate() {
                let y = 240. + i as f32 * 74.;
                text(
                    &f.bold,
                    &format!(
                        "{} -> {} ({}h truce)",
                        cname(t, p.proposer),
                        cname(t, p.recipient),
                        p.truce_hours
                    ),
                    774.,
                    y + 18.,
                    14,
                    LIGHT,
                );
                let term_summary = if p.terms.is_empty() {
                    "White peace (return all)".to_owned()
                } else {
                    p.terms
                        .iter()
                        .map(|term| match term {
                            TerritoryTerm::Return(id) => format!("Return {}", pname(t, *id)),
                            TerritoryTerm::Transfer { province, to } => {
                                format!("{} -> {}", pname(t, *province), cname(t, *to))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                text(&f.body, &term_summary, 774., y + 38., 13, DIM);
                if p.recipient == player {
                    let acc = DiplomacyAction::AcceptPeace { proposal: p.id };
                    let ok = preview_check(t, g, player, acc.clone()).is_ok();
                    if action_btn(
                        f,
                        m,
                        Rect::new(774., y + 44., 116., 26.),
                        "Ratify peace",
                        live && ok,
                        true,
                    ) {
                        *pending = Some(acc);
                    }
                    if action_btn(
                        f,
                        m,
                        Rect::new(900., y + 44., 90., 26.),
                        "Decline",
                        live,
                        false,
                    ) {
                        *pending = Some(DiplomacyAction::RejectPeace { proposal: p.id });
                    }
                } else if action_btn(
                    f,
                    m,
                    Rect::new(774., y + 44., 110., 26.),
                    "Withdraw",
                    live,
                    false,
                ) {
                    *pending = Some(DiplomacyAction::RejectPeace { proposal: p.id });
                }
            }
        }
    }

    // Signed treaties history strip.
    let ty = if player_wars.is_empty() { 356. } else { 488. };
    let th = 616. - ty;
    fill(Rect::new(118., ty, 1046., th), INK);
    text(&f.bold, "SIGNED PEACE TREATIES", 138., ty + 28., 14, BRASS);
    if g.treaties.is_empty() {
        text(
            &f.body,
            "No peace treaties signed yet.",
            138.,
            ty + 58.,
            15,
            DIM,
        );
    } else {
        for (i, tr) in g.treaties.iter().rev().take(3).enumerate() {
            let summary = if tr.terms.is_empty() {
                "Status quo (all territory returned)".to_owned()
            } else {
                tr.terms
                    .iter()
                    .map(|term| match term {
                        TerritoryTerm::Return(p) => format!("Return {}", pname(t, *p)),
                        TerritoryTerm::Transfer { province, to } => {
                            format!("{} transferred to {}", pname(t, *province), cname(t, *to))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            text(
                &f.body,
                &format!(
                    "H{:02}  ·  {} & {}  ·  {}  (Truce to H{})",
                    tr.hour,
                    cname(t, tr.proposer),
                    cname(t, tr.recipient),
                    summary,
                    tr.truce_until
                ),
                138.,
                ty + 54. + i as f32 * 24.,
                14,
                LIGHT,
            );
        }
    }
}

fn preview_check(
    t: &Theater,
    g: &DiplomaticCampaign,
    actor: CountryId,
    action: DiplomacyAction,
) -> Result<(), String> {
    let mut copy = g.clone();
    copy.apply(t, actor, action)
}
