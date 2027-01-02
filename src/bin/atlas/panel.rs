use super::*;

pub(super) const SCENARIOS_BTN: Rect = Rect::new(738., 596., 190., 34.);

fn heading(f: &Type, label: &str, y: f32) {
    text(&f.bold, label, 964., y, 13, BRASS);
}
fn rule(y: f32) {
    line(vec2(964., y), vec2(1260., y), 1., 0x476065)
}
fn slot(d: &Desk, v: u8) -> PathBuf {
    let area = if d.regional { "region" } else { "map" };
    d.save
        .with_file_name(format!("www-kestrel-{area}-v{v}.json"))
}
fn save_slot(d: &Desk) -> PathBuf {
    slot(
        d,
        if d.game.operations.is_some() {
            4
        } else if d.game.strategy.is_some() {
            3
        } else {
            2
        },
    )
}
pub(super) fn save_campaign(d: &mut Desk, f: &Type) {
    let s = if std::fs::write(save_slot(d), d.game.encode()).is_ok() {
        f.tr("bar.save_ok")
    } else {
        f.tr("bar.save_err")
    };
    d.notify(s);
}
fn bar(w: &World, d: &mut Desk, f: &Type, m: Vec2) {
    fill(Rect::new(0., 0., 1280., 68.), INK);
    line(vec2(0., 67.), vec2(1280., 67.), 2., 0xbb995b);
    // Crossed chevrons on the command pennant.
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
    text(&f.serif, f.tr("bar.kestrel_title"), 75., 34., 28, LIGHT);
    text(
        &f.bold,
        if d.regional {
            f.tr("bar.regional_sub")
        } else {
            f.tr("bar.local_sub")
        },
        76.,
        52.,
        11,
        BRASS,
    );
    line(vec2(301., 14.), vec2(301., 53.), 1., 0x476065);
    let hr = format!("{:02}", d.game.hour);
    text(
        &f.bold,
        &f.fmt("bar.hour", &[("hour", &hr), ("end", "72")]),
        327.,
        32.,
        18,
        LIGHT,
    );
    fill(Rect::new(327., 44., 160., 5.), 0x425558);
    fill(
        Rect::new(327., 44., 160. * d.game.hour as f32 / 72., 5.),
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
            d.speed = i;
        }
    }
    button(&f.bold, m, tutorial::TAB, f.tr("bar.tutorial"), false);
    if d.game.hour == END
        && button(
            &f.bold,
            m,
            Rect::new(1090., 666., 166., 38.),
            f.tr("bar.view_summary"),
            true,
        )
    {
        d.summary = true;
    }
    let cnt = d.game.battles.len().to_string();
    let reports = f.fmt("bar.reports", &[("count", &cnt)]);
    if button(
        &f.bold,
        m,
        Rect::new(898., 16., 135., 36.),
        &reports,
        d.reports,
    ) {
        d.reports = !d.reports;
        if d.reports {
            d.speed = 0;
            d.history = 0
        }
    }
    if button(
        &f.bold,
        m,
        Rect::new(1045., 16., 64., 36.),
        f.tr("bar.save"),
        false,
    ) {
        save_campaign(d, f);
    }
    if button(
        &f.bold,
        m,
        Rect::new(1115., 16., 64., 36.),
        f.tr("bar.load"),
        false,
    ) {
        let path = [4, 3, 2]
            .into_iter()
            .map(|v| slot(d, v))
            .find(|p| p.exists())
            .unwrap_or_else(|| d.save.clone());
        match std::fs::read_to_string(path)
            .ok()
            .and_then(|s| Campaign::load(w, &s))
        {
            Some(g) => {
                d.replace(w, g);
                d.notify(f.tr("bar.load_ok"))
            }
            None => d.notify(f.tr("bar.load_err")),
        }
    }
    if button(
        &f.bold,
        m,
        Rect::new(1185., 16., 79., 36.),
        f.tr("bar.restart"),
        false,
    ) {
        d.restart(w, d.game.player)
    }
}
fn tools(d: &mut Desk, f: &Type, m: Vec2) {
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
        if d.regional {
            f.tr("tools.local_campaign")
        } else {
            f.tr("tools.regional_campaign")
        },
        false,
    ) {
        d.speed = 0;
        d.swap = true;
    }
    let short = d
        .game
        .strategy
        .as_ref()
        .is_some_and(|s| s.industry[d.game.player.index()].last.shortage.is_some());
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
        d.menu = Menu::Industry;
    }
    if button(
        &f.bold,
        m,
        Rect::new(601., 88., 124., 30.),
        f.tr("tools.staff_office"),
        false,
    ) {
        d.speed = 0;
        d.menu = Menu::Staff;
    }
    fill(LENS, INK);
    if button(&f.bold, m, Rect::new(753., 88., 32., 30.), "-", false) {
        d.cam.zoom_at(VIEW.center(), 0.8)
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
        d.cam.zoom_at(VIEW.center(), 1.25)
    }
    if button(
        &f.bold,
        m,
        Rect::new(876., 88., 48., 30.),
        f.tr("tools.fit"),
        false,
    ) {
        d.cam.reset()
    }
}
fn command(
    w: &World,
    d: &mut Desk,
    f: &Type,
    m: Vec2,
    supply: &[Delivery],
    preview: Option<&(Vec<Id>, u32)>,
) {
    heading(f, f.tr("panel.command"), 99.);
    for side in SIDES {
        if button(
            &f.bold,
            m,
            Rect::new(1056. + side.index() as f32 * 104., 79., 100., 31.),
            country(Some(side)),
            d.game.player == side,
        ) && d.game.player != side
        {
            d.change(w, side)
        }
    }
    let side = d.game.player;
    let stock = d.game.stock[side.index()].to_string();
    heading(f, f.tr("panel.formations"), 138.);
    text(
        &f.body,
        &f.fmt("panel.in_reserve", &[("stock", &stock)]),
        1158.,
        138.,
        14,
        DIM,
    );
    for j in 0..2 {
        let i = 2 * side.index() + j;
        let u = &d.game.units[i];
        let y = 148. + j as f32 * 63.;
        let r = Rect::new(964., y, 296., 56.);
        let active = d.unit == i;
        fill(
            r,
            if active || r.contains(m) {
                0x374b4c
            } else {
                INK
            },
        );
        if active {
            outline(r, 2., BRASS)
        }
        if r.contains(m) && is_mouse_button_pressed(MouseButton::Left) {
            d.unit = i;
        }
        fill(Rect::new(973., y + 10., 32., 36.), marker(Some(side)));
        center(&f.bold, code(i), 989., y + 24., 14, LIGHT);
        center(&f.bold, &u.strength.to_string(), 989., y + 39., 12, LIGHT);
        let role = d.game.front(side).map(|p| {
            if p.lead == i {
                "Lead"
            } else if p.sent_to.is_none() {
                "Reserve"
            } else {
                "Deployed"
            }
        });
        text(&f.bold, group(i), 1016., y + 22., 17, LIGHT);
        if let Some(role) = role {
            text(&f.bold, role, 1145., y + 22., 14, BRASS);
        }
        let loc = if u.strength == 0 {
            "Lost".into()
        } else if let Some(to) = u.path.last() {
            format!(
                "To {}  ·  H{}",
                w.province(*to).unwrap().name,
                d.game.hour + u.remaining + network::hours(w, &u.path)
            )
        } else {
            w.province(u.at).unwrap().name.clone()
        };
        text(&f.body, &loc, 1016., y + 43., 14, DIM);
        let n = supply[i].received;
        text(
            &f.bold,
            &format!("{n}/5"),
            1222.,
            y + 22.,
            14,
            if n < 5 { RED } else { GREEN },
        );
    }
    let g = &d.game;
    let u = &g.units[d.unit];
    let dest = w.province(d.target).unwrap();
    let owner = g.control[&d.target];
    rule(284.);
    heading(f, &format!("PROVINCE   /   {}", dest.id.0), 309.);
    text(&f.serif, &dest.name, 964., 340., 26, LIGHT);
    text(
        &f.body,
        &format!(
            "{:?}   ·   Owner {:?}   ·   {}",
            dest.terrain,
            dest.owner,
            if dest.id == w.objective() {
                "Objective"
            } else if SIDES.iter().any(|&s| dest.id == network::depot(s)) {
                "Depot"
            } else {
                "Transit"
            }
        ),
        964.,
        363.,
        15,
        DIM,
    );
    text(
        &f.bold,
        &format!("Control   /   {}", country(owner)),
        964.,
        387.,
        15,
        owner.map_or(BRASS, side_color),
    );
    let stationed = g
        .units
        .iter()
        .filter(|x| x.at == d.target && x.strength > 0)
        .map(|x| format!("{}  {}", code(x.id), x.strength))
        .collect::<Vec<_>>();
    text(
        &f.body,
        &if stationed.is_empty() {
            "No troops present".to_string()
        } else {
            stationed.join("    /    ")
        },
        964.,
        408.,
        14,
        LIGHT,
    );
    rule(422.);
    let grouped = g.grouped(side);
    let plans = grouped.then(|| g.group_plan(w, side, d.target));
    heading(
        f,
        &if grouped {
            "LINKED BRIGADES   /   ARRIVALS".to_string()
        } else {
            format!("{}    /    MARCH PREVIEW", code(u.id))
        },
        446.,
    );
    let lines = if let Some(plan) = &plans {
        match plan {
            Ok(plan) => plan
                .arrivals
                .iter()
                .map(|(id, h)| format!("{}   H{:02}", code(*id), g.hour + h))
                .collect::<Vec<_>>()
                .join("      /      "),
            Err(reason) => reason.clone(),
        }
    } else if let Some((path, h)) = preview {
        let eta = g.hour + h;
        let status = if eta > END {
            "Too late".to_string()
        } else {
            format!("Arrival H{eta:02}")
        };
        format!("{} links    ·    {h}h    ·    {status}", path.len() - 1)
    } else if g.hour >= END {
        "Campaign ended".into()
    } else if u.strength == 0 {
        "Select another formation".into()
    } else if u.at == d.target {
        "Select a different destination".into()
    } else {
        "Route blocked".into()
    };
    text(&f.bold, &lines, 964., 472., 17, LIGHT);
    let s = &supply[d.unit];
    let col = if s.received < 5 { RED } else { GREEN };
    text(
        &f.bold,
        &format!("Current supply     {} / 5 per hour", s.received),
        964.,
        508.,
        16,
        col,
    );
    if let Some(ops) = g
        .operations
        .as_ref()
        .filter(|_| u.strength > 0 && s.path.is_empty())
    {
        let streak = ops.isolated[u.id];
        let warning = if streak >= 2 {
            "−2 strength next shift".into()
        } else {
            format!("{}h until attrition", 2 - streak)
        };
        let hint = g.relief_target(w, side, u.at).map_or_else(
            || "Wait for the rail link to reopen.".to_owned(),
            |point| format!("Reopen the line at {}.", w.province(point).unwrap().name),
        );
        text(
            &f.bold,
            &format!("Encircled   /   {warning}"),
            964.,
            530.,
            15,
            RED,
        );
        text(&f.body, &hint, 964., 552., 14, LIGHT);
    } else {
        let desc = if u.strength == 0 {
            "Formation lost".into()
        } else if s.extra_hours > 0 {
            format!("{}   +{}h", s.reason, s.extra_hours)
        } else {
            s.reason.clone()
        };
        let size = if text_width(&f.body, &desc, 15) > 294. {
            13
        } else {
            15
        };
        text(&f.body, &desc, 964., 530., size, LIGHT);
        let suggestion = if u.strength == 0 {
            "Choose a surviving brigade."
        } else if g.stock[side.index()] == 0 {
            "Depot exhausted."
        } else if s.received < 5 {
            "Move off the shared link to free capacity."
        } else if d.supply {
            "Numbers on links show hourly capacity."
        } else {
            "Open Supply to trace the depot route."
        };
        text(&f.body, suggestion, 964., 552., 14, DIM);
    }
    let mut members = g.units.iter().filter(|x| x.side == side && x.strength > 0);
    let ordered = if let Some(plan) = &plans {
        plan.as_ref().is_ok_and(|plan| plan.assigned)
    } else {
        preview.is_some_and(|(path, _)| path[1..] == u.path)
    };
    let can_move = !ordered
        && plans.as_ref().map_or_else(
            || preview.is_some_and(|(_, h)| g.hour + h <= END),
            |p| p.is_ok(),
        );
    let can_stop = g.hour < END
        && if grouped {
            members.any(|x| !x.path.is_empty())
        } else {
            !u.path.is_empty()
        };
    let issue = button(
        &f.bold,
        m,
        Rect::new(964., 579., 191., 46.),
        if ordered {
            f.tr("panel.assigned")
        } else if grouped {
            f.tr("panel.order_group")
        } else {
            f.tr("panel.issue_order")
        },
        can_move,
    );
    let stop = button(
        &f.bold,
        m,
        Rect::new(1163., 579., 97., 46.),
        f.tr("panel.cancel"),
        false,
    );
    if issue {
        if can_move {
            match if grouped {
                d.game.group_order(w, side, d.target)
            } else {
                d.game.order(w, side, d.unit, d.target)
            } {
                Ok(()) => d.notify(format!(
                    "{} ordered to {}. Press Play to advance.",
                    if grouped { "Group" } else { code(d.unit) },
                    dest.name
                )),
                Err(e) => d.notify(e),
            }
        } else {
            d.notify(if ordered {
                "This formation already has that order."
            } else {
                "Choose an active formation and a reachable destination."
            })
        }
    } else if stop {
        if can_stop {
            let _ = if grouped {
                d.game.cancel_group(side)
            } else {
                d.game.cancel(side, d.unit)
            };
            d.notify("Order cancelled. Formation holding its last province.")
        } else {
            d.notify("No active march to cancel.")
        }
    }
}
fn reports(w: &World, d: &mut Desk, f: &Type, m: Vec2) {
    let g = &d.game;
    heading(f, "CAMPAIGN REPORT", 101.);
    text(
        &f.serif,
        &format!("Hour {}   /   72", g.hour),
        964.,
        134.,
        26,
        LIGHT,
    );
    for (i, side) in SIDES.iter().enumerate() {
        let y = 166. + i as f32 * 53.;
        text(
            &f.bold,
            country(Some(*side)),
            964.,
            y,
            17,
            side_color(*side),
        );
        text(
            &f.body,
            &format!(
                "{} lost    ·    {}h short    ·    {} orders",
                g.losses[i], g.shortages[i], g.changes[i]
            ),
            964.,
            y + 21.,
            15,
            LIGHT,
        );
    }
    rule(257.);
    let n = g.battles.len();
    if n == 0 {
        heading(f, "NO BATTLES YET", 290.);
    } else {
        let i = n - 1 - d.history.min(n - 1);
        let b = &g.battles[i];
        heading(
            f,
            &format!("BATTLE   {} / {}      ·      H{}", i + 1, n, b.hour),
            286.,
        );
        text(
            &f.serif,
            &w.province(b.site).unwrap().name,
            964.,
            317.,
            25,
            LIGHT,
        );
        text(&f.body, "Alder   /   Veyra", 964., 342., 15, DIM);
        for (j, (title, pair)) in [
            ("Power", b.power),
            ("Staff bonus included", b.bonuses),
            ("Supplies", b.supplied),
            ("Losses", b.losses),
        ]
        .into_iter()
        .enumerate()
        {
            text(
                &f.bold,
                &format!("{title}     {}   /   {}", pair[0], pair[1]),
                964.,
                360. + j as f32 * 18.,
                16,
                LIGHT,
            );
        }
        text(
            &f.bold,
            &format!("Control   /   {}", country(b.control)),
            964.,
            435.,
            16,
            BRASS,
        );
        for (j, &(unit, to)) in b.retreats.iter().enumerate() {
            text(
                &f.body,
                &format!(
                    "{} withdrew to {}",
                    code(unit),
                    w.province(to).unwrap().name
                ),
                964.,
                459. + 20. * j as f32,
                14,
                LIGHT,
            );
        }
        if button(
            &f.bold,
            m,
            Rect::new(964., 499., 142., 32.),
            "<   Older",
            false,
        ) {
            d.history = (d.history + 1).min(n - 1)
        }
        if button(
            &f.bold,
            m,
            Rect::new(1118., 499., 142., 32.),
            "Newer   >",
            false,
        ) {
            d.history = d.history.saturating_sub(1)
        }
    }
    text(
        &f.body,
        "Power = rounded-up strength / 10,",
        964.,
        555.,
        15,
        DIM,
    );
    text(
        &f.body,
        "+3/supply, +2 defending, plus staff.",
        964.,
        575.,
        15,
        DIM,
    );
    if button(
        &f.bold,
        m,
        Rect::new(964., 591., 296., 35.),
        "Return to command",
        true,
    ) {
        d.reports = false
    }
}

pub(super) fn draw(
    w: &World,
    d: &mut Desk,
    f: &Type,
    m: Vec2,
    hover: Option<Id>,
    supply: &[Delivery],
    preview: Option<&(Vec<Id>, u32)>,
) {
    tools(d, f, m);
    fill(Rect::new(944., 68., 336., 580.), PANEL);
    if d.reports {
        reports(w, d, f, m)
    } else {
        command(w, d, f, m, supply, preview)
    }
    bar(w, d, f, m);
    let g = &d.game;
    let legend = if let Some(id) = hover {
        let p = w.province(id).unwrap();
        format!(
            "{}    /    {:?}    /    Owner {:?}    /    Control {}",
            p.name,
            p.terrain,
            p.owner,
            country(g.control[&id])
        )
    } else if d.terrain {
        "Plains   /   Forest   /   Hills   /   Urban      ·      Hover for terrain".into()
    } else if d.supply {
        "Depot path    /    Hourly link capacity    /    CUT = rail closed".into()
    } else if g.operations.is_some() {
        "Red line    /    Opposing control      ·      Gold flag    /    Front objective".into()
    } else {
        "Railway north    /    Valley road south    /    Rail cut H22–30".into()
    };
    let width = text_width(&f.bold, &legend, 14) + 26.;
    fill(Rect::new(16., 596., width.min(710.), 34.), INK);
    text(&f.bold, &legend, 29., 618., 14, LIGHT);
    if button(
        &f.bold,
        m,
        SCENARIOS_BTN,
        f.tr("footer.scenarios_btn"),
        false,
    ) || (d.menu == Menu::None && !d.summary && is_key_pressed(KeyCode::M))
    {
        d.speed = 0;
        d.open_scenarios = true;
    }
    fill(Rect::new(0., 648., 1280., 72.), INK);
    line(vec2(0., 648.), vec2(1280., 648.), 2., 0xb18f5f);
    let result = if g.hour == END {
        match g.winner() {
            Some(c) if c == g.player => f.tr("footer.victory"),
            Some(_) => f.tr("footer.defeat"),
            None => f.tr("footer.draw"),
        }
    } else if d.speed == 0 {
        f.tr("footer.paused")
    } else {
        f.tr("footer.running")
    };
    fill(Rect::new(20., 664., 95., 39.), BRASS);
    center(&f.bold, result, 67., 689., 15, INK);
    let msg = if get_time() < d.notice {
        d.note.clone()
    } else if g.hour == END {
        format!(
            "Kestrel Crossing at H72   /   {}. See Reports for battles and losses.",
            country(g.winner())
        )
    } else if let Some(plan) = g.front(g.player) {
        let reserve = code(plan.lead ^ 1);
        let task = if let Some(to) = plan.sent_to {
            format!("{reserve} to {}", w.province(to).unwrap().name)
        } else if plan.automatic {
            format!("{reserve} in auto reserve")
        } else {
            format!("{reserve} holding in reserve")
        };
        format!(
            "{} leads at {}    /    {task}",
            code(plan.lead),
            w.province(plan.target).unwrap().name
        )
    } else {
        "Hold Kestrel Crossing at H72. Pick a brigade and a province to issue orders.".into()
    };
    let size = if text_width(&f.bold, &msg, 16) > 600. {
        14
    } else {
        16
    };
    text(&f.bold, &msg, 134., 677., size, LIGHT);
    text_fit(
        &f.body,
        f.tr("footer.controls_kestrel"),
        134.,
        701.,
        13,
        600.,
        DIM,
    );
    if g.operations.is_some() {
        let r = Rect::new(749., 658., 179., 52.);
        let weather = network::weather(g.hour, g.seed);
        fill(r, if r.contains(m) { 0x496064 } else { 0x304346 });
        outline(
            r,
            1.5,
            if g.front(g.player).is_some() {
                BRASS
            } else {
                0x63797e
            },
        );
        center(&f.bold, f.tr("footer.front_orders"), 838., 678., 16, LIGHT);
        let forecast = if g.hour == END {
            f.tr("footer.campaign_ended").to_owned()
        } else {
            let wname = match weather {
                network::Weather::Clear => f.tr("weather.clear"),
                network::Weather::Rain => f.tr("weather.rain"),
                network::Weather::Storm => f.tr("weather.storm"),
            };
            format!(
                "{wname}   /   H{:02}–{:02}",
                g.hour / 6 * 6,
                g.hour / 6 * 6 + 5
            )
        };
        let tint = match weather {
            network::Weather::Clear => GREEN,
            network::Weather::Rain => 0x98c9ed,
            network::Weather::Storm => RED,
        };
        center(&f.bold, &forecast, 838., 699., 14, tint);
        if d.menu == Menu::None
            && !d.summary
            && (is_key_pressed(KeyCode::P)
                || (r.contains(m) && is_mouse_button_pressed(MouseButton::Left)))
        {
            d.speed = 0;
            d.menu = Menu::Operations;
        }
    }
    heading(f, f.tr("footer.town_control"), 676.);
    text(
        &f.bold,
        country(g.winner()),
        964.,
        701.,
        20,
        g.winner().map_or(LIGHT, side_color),
    );
    if g.hour < END {
        let r = Rect::new(1090., 660., 170., 48.);
        fill(r, if r.contains(m) { 0x496064 } else { 0x304346 });
        outline(r, 1.5, BRASS);
        center(
            &f.bold,
            f.tr("footer.three_valleys"),
            1175.,
            680.,
            15,
            LIGHT,
        );
        center(
            &f.bold,
            f.tr("footer.three_nation_tag"),
            1175.,
            699.,
            13,
            BRASS,
        );
        if d.menu == Menu::None
            && !d.summary
            && (is_key_pressed(KeyCode::D)
                || (r.contains(m) && is_mouse_button_pressed(MouseButton::Left)))
        {
            d.speed = 0;
            d.enter_diplomacy = true;
        }
    } else if d.menu == Menu::None && !d.summary && is_key_pressed(KeyCode::D) {
        d.speed = 0;
        d.enter_diplomacy = true;
    }
}
