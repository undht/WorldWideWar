//! Plan a march from the map selection while keeping the active orders visible.
use super::*;
use frontier::{campaign::FrontOrder, network::Weather};

fn forecast(f: &Type, game: &Campaign) {
    text(&f.bold, "SUPPLY FORECAST", 168., 544., 15, BRASS);
    text(&f.body, "Capacity per open link", 168., 570., 16, LIGHT);
    text(&f.body, "Minimum 1 per hour", 168., 593., 15, DIM);
    let next = (game.hour / 6 + 1) * 6;
    for (i, start) in [game.hour, next, next + 6].into_iter().enumerate() {
        let x = 364. + i as f32 * 252.;
        let rect = Rect::new(x, 515., 242., 93.);
        fill(rect, INK);
        if start >= END {
            center(&f.body, "Campaign ends at H72", x + 121., 567., 15, DIM);
            break;
        }
        let weather = network::weather(start, game.seed);
        let (effect, tint) = match weather {
            Weather::Clear => ("Full capacity", GREEN),
            Weather::Rain => ("−1 capacity", 0x98c9ed),
            Weather::Storm => ("−3 capacity", RED),
        };
        let end = start / 6 * 6 + 5;
        let when = ["NOW", "NEXT", "LATER"][i];
        fill(Rect::new(x, 515., 242., 3.), tint);
        text(
            &f.bold,
            &format!("{when}    /    H{start:02}–{end:02}"),
            x + 16.,
            548.,
            14,
            DIM,
        );
        text(&f.bold, &format!("{weather:?}"), x + 16., 585., 23, tint);
        text(&f.body, effect, x + 116., 584., 16, LIGHT);
    }
}

fn selection(w: &World, d: &Desk, f: &Type) {
    let g = &d.game;
    let owner = g.control[&d.target];
    text(&f.bold, "TARGET ON MAP", 168., 157., 14, BRASS);
    text(
        &f.serif,
        &w.province(d.target).unwrap().name,
        168.,
        190.,
        26,
        LIGHT,
    );
    text(
        &f.body,
        &format!("Control   /   {}", country(owner)),
        168.,
        215.,
        16,
        DIM,
    );
    for (x, id, label) in [(488., d.unit, "LEAD"), (808., d.unit ^ 1, "RESERVE")] {
        let u = &g.units[id];
        text(
            &f.bold,
            &format!("{label}    /    {}", code(id)),
            x,
            157.,
            14,
            BRASS,
        );
        text(&f.bold, group(id), x, 190., 22, LIGHT);
        let place = &w.province(u.at).unwrap().name;
        let (detail, tint) = if u.strength == 0 {
            ("Formation lost".into(), RED)
        } else if u.at == d.target {
            ("At target".into(), GREEN)
        } else if let Ok((route, remaining)) = g.preview(w, g.player, id, d.target) {
            // Starting a plan stops the reserve. Only the lead keeps progress
            // on a shared first leg of the new route.
            let hours = if id == d.unit {
                remaining
            } else {
                network::hours(w, &route)
            };
            let arrival = g.hour + hours;
            if arrival > END {
                (format!("{place}   /   Too late for H72"), RED)
            } else if id == d.unit {
                (format!("{place}   /   Arrive H{arrival:02}"), DIM)
            } else {
                (format!("{place}   /   H{arrival:02} if sent now"), DIM)
            }
        } else if g.hour >= END {
            ("Campaign ended".into(), DIM)
        } else {
            ("Route blocked".into(), RED)
        };
        text(&f.body, &detail, x, 215., 16, tint);
    }
}

pub(super) fn draw(w: &World, d: &mut Desk, f: &Type, mouse: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(136., 40., 1008., 640.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(138., 42., 1004., 80.), INK);
    let side = d.game.player;
    let hour = d.game.hour;
    text(&f.serif, f.tr("ops.title"), 168., 95., 38, LIGHT);
    text(
        &f.bold,
        &format!("{side:?}    /    HOUR  {hour:02}"),
        488.,
        91.,
        17,
        side_color(side),
    );
    if button(
        &f.bold,
        mouse,
        Rect::new(978., 66., 124., 42.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = Menu::None;
        return;
    }
    if d.game.operations.is_none() {
        text(
            &f.body,
            "Restart the campaign to enable front orders, reserves and weather.",
            168.,
            185.,
            20,
            LIGHT,
        );
        return;
    }

    selection(w, d, f);
    let active = d.game.front(side);
    let mut pending = None;
    let mut choose =
        |order, label: &str, x: f32, y: f32, width: f32, enabled: bool, selected: bool| {
            let rect = Rect::new(x, y - 21., width, 42.);
            if hour >= END || !enabled {
                outline(rect, 1.5, 0x476065);
                center(&f.bold, label, x + width / 2., y + 5., 15, DIM);
            } else if button(&f.bold, mouse, rect, label, selected) && !selected {
                pending = Some(order);
            }
        };
    for (mode, label, y) in [
        (FrontOrder::Hold, "Hold reserve", 268.),
        (FrontOrder::Auto, "Auto reserve", 327.),
    ] {
        let selected = active.is_some_and(|p| {
            p.lead == d.unit
                && p.target == d.target
                && p.sent_to.is_none()
                && p.automatic == (mode == FrontOrder::Auto)
        });
        choose(mode, label, 168., y, 174., true, selected);
    }
    text(
        &f.body,
        "Send the lead now. The reserve waits until you choose Commit reserve.",
        364.,
        274.,
        17,
        LIGHT,
    );
    text(
        &f.body,
        "Send the lead now. The reserve moves once to restore supply or reinforce the lead",
        364.,
        322.,
        17,
        LIGHT,
    );
    text(
        &f.body,
        "on arrival, at a halt or at the last departure that still reaches the target by H72.",
        364.,
        344.,
        17,
        LIGHT,
    );

    fill(Rect::new(168., 371., 942., 122.), INK);
    let (heading, title, detail) = match active {
        None => (
            "NO ACTIVE PLAN",
            "Choose a reserve order above.".to_owned(),
            "Change the lead or target by selecting them on the map.".to_owned(),
        ),
        Some(plan) => {
            let reserve = plan.lead ^ 1;
            let name = &w.province(plan.target).unwrap().name;
            let state = if d.game.units[reserve].strength == 0 {
                "Formation lost".to_owned()
            } else if let Some(to) = plan.sent_to {
                format!("Committed to {}", w.province(to).unwrap().name)
            } else if plan.automatic {
                "Standing by for automatic orders".to_owned()
            } else {
                "Holding for your order".to_owned()
            };
            (
                "ACTIVE PLAN",
                format!("{}   /   {}", code(plan.lead), name),
                format!("{}   /   {state}", code(reserve)),
            )
        }
    };
    text(&f.bold, heading, 188., 402., 14, BRASS);
    text(&f.bold, &title, 188., 436., 21, LIGHT);
    text(&f.body, &detail, 188., 468., 17, DIM);
    choose(
        FrontOrder::Commit,
        "Commit reserve",
        762.,
        441.,
        178.,
        active.is_some_and(|p| p.sent_to.is_none() && d.game.units[p.lead ^ 1].strength > 0),
        false,
    );
    choose(
        FrontOrder::Stop,
        "Stop both",
        960.,
        441.,
        132.,
        active.is_some(),
        false,
    );
    forecast(f, &d.game);

    if let Some(order) = pending {
        let (lead, target) = match order {
            FrontOrder::Hold | FrontOrder::Auto => (d.unit, d.target),
            FrontOrder::Commit | FrontOrder::Stop => {
                let plan = active.expect("active order button");
                (plan.lead, plan.target)
            }
        };
        let message = match d.game.front_order(w, side, lead, target, order) {
            Ok(()) => match order {
                FrontOrder::Hold | FrontOrder::Auto => {
                    "Front plan set. Press Play on the map to advance.".into()
                }
                FrontOrder::Commit => "Reserve committed. Press Play to continue.".into(),
                FrontOrder::Stop => "Front plan cleared. Both brigades have stopped.".into(),
            },
            Err(reason) => format!("Order refused. {reason}"),
        };
        d.notify(message);
    }
    let (note, tint) = if hour >= END {
        ("Campaign ended. Restart to issue new orders.", DIM)
    } else if get_time() < d.notice && d.note.starts_with("Order refused.") {
        (d.note.as_str(), RED)
    } else if get_time() < d.notice
        && (d.note.starts_with("Front plan") || d.note.starts_with("Reserve committed."))
    {
        (d.note.as_str(), GREEN)
    } else {
        (
            "A new plan replaces the old one and overrides linked orders. A manual move or cancellation ends the plan.",
            DIM,
        )
    };
    text(&f.body, note, 168., 649., 16, tint);
}
