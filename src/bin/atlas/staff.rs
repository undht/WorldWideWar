//! General staff overlay for the province campaign.
use super::*;
use frontier::staff::{Doctrine, Kit, StaffOrder, Technology};

pub(super) fn draw(d: &mut Desk, f: &Type, m: Vec2) {
    let Some(strategy) = &d.game.strategy else {
        d.notify("Start a new campaign to enable the staff office.");
        d.menu = Menu::None;
        return;
    };
    let side = d.game.player;
    let staff = strategy.staff[side.index()];
    let hour = d.game.hour;
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(150., 49., 980., 622.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(152., 51., 976., 86.), INK);
    text(&f.serif, f.tr("staff.title"), 186., 104., 38, LIGHT);
    text(
        &f.bold,
        &format!("{side:?}    /    HOUR  {hour:02}"),
        474.,
        99.,
        17,
        side_color(side),
    );
    if button(
        &f.bold,
        m,
        Rect::new(978., 74., 124., 42.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = Menu::None;
        return;
    }

    let mut pending = None;
    let mut choose = |rect: Rect, label: &str, selected: bool, allowed: bool, order: StaffOrder| {
        if !selected && (!allowed || hour >= END) {
            fill(rect, INK);
            center(
                &f.bold,
                label,
                rect.x + rect.w / 2.,
                rect.y + rect.h / 2. + 5.,
                15,
                DIM,
            );
        } else if button(&f.bold, m, rect, label, selected) && !selected {
            pending = Some(order);
        }
    };
    let option = |column: usize, y: f32| Rect::new(474. + column as f32 * 183., y - 20., 168., 40.);
    let description =
        |column: usize, y: f32, s: &str| center(&f.body, s, option(column, y).x + 84., y, 16, DIM);
    for y in [265., 369., 535., 610.] {
        line(vec2(186., y), vec2(1096., y), 1., 0x476065);
    }
    text(&f.bold, "01    RESEARCH", 186., 182., 15, BRASS);
    text(
        &f.body,
        "Choose one project for this",
        186.,
        210.,
        18,
        LIGHT,
    );
    text(&f.body, "campaign. Play to advance.", 186., 233., 18, LIGHT);
    for (column, (tech, name, effect)) in [
        (Technology::Radios, "Field radios", "+3 attack"),
        (Technology::Works, "Field works", "+4 hold"),
    ]
    .into_iter()
    .enumerate()
    {
        choose(
            option(column, 204.),
            &format!("{name}    {}h", tech.duration()),
            staff.research == Some(tech),
            staff.research.is_none() && hour + tech.duration() < END,
            StaffOrder::Research(tech),
        );
        description(column, 247., effect);
    }
    let (progress, status) = match staff.research {
        None if hour + Technology::Radios.duration() >= END => {
            (0., "Too late for new research".to_owned())
        }
        None => (0., "Awaiting selection".to_owned()),
        Some(tech) if staff.progress == tech.duration() => {
            (1., "Active on both brigades".to_owned())
        }
        Some(tech) => {
            let remaining = tech.duration() - staff.progress;
            (
                staff.progress as f32 / tech.duration() as f32,
                format!("{remaining}h left   /   Ready H{}", hour + remaining),
            )
        }
    };
    text(&f.bold, &status, 853., 204., 17, GREEN);
    fill(Rect::new(853., 217., 236., 6.), INK);
    fill(Rect::new(853., 217., 236. * progress, 6.), GREEN);

    text(&f.bold, "02    DOCTRINE", 186., 304., 15, BRASS);
    text(&f.body, "Applies to both brigades.", 186., 333., 18, LIGHT);
    for (column, (doctrine, desc)) in [
        (Doctrine::Balanced, "+1 attack, +1 hold"),
        (Doctrine::Maneuver, "+2 attack"),
        (Doctrine::Entrench, "+2 hold"),
    ]
    .into_iter()
    .enumerate()
    {
        choose(
            option(column, 312.),
            &format!("{doctrine:?}"),
            staff.doctrine == doctrine,
            true,
            StaffOrder::Doctrine(doctrine),
        );
        description(column, 354., desc);
    }
    text(&f.bold, "03    BRIGADE DESIGN", 186., 394., 15, BRASS);
    for (x, label) in [(1034., "ATK"), (1082., "HOLD")] {
        center(&f.bold, label, x, 394., 13, BRASS);
    }
    for (i, y) in [422., 472.].into_iter().enumerate() {
        let id = side.index() * 2 + i;
        let alive = d.game.unit(id).is_some_and(|u| u.strength > 0);
        text(&f.bold, code(id), 186., y + 6., 17, side_color(side));
        text(&f.body, group(id), 231., y + 6., 18, LIGHT);
        for (column, kit) in [Kit::Rifles, Kit::Assault, Kit::Sappers]
            .into_iter()
            .enumerate()
        {
            choose(
                option(column, y),
                &format!("{kit:?}"),
                staff.design[i] == kit,
                alive,
                StaffOrder::Design(i, kit),
            );
        }
        for (x, holding) in [(1034., false), (1082., true)] {
            let value = if alive {
                format!("+{}", staff.bonus(i, holding))
            } else {
                "—".into()
            };
            center(&f.bold, &value, x, y + 6., 19, GREEN);
        }
    }
    for (column, s) in ["+1 attack, +1 hold", "+2 attack", "+2 hold"]
        .into_iter()
        .enumerate()
    {
        description(column, 516., s);
    }
    text(&f.bold, "04    COMMAND GROUP", 186., 564., 15, BRASS);
    text(
        &f.body,
        if d.game.front(side).is_some() {
            "Linked orders resume when the front plan ends."
        } else {
            "Link both brigades for joint move and stop orders."
        },
        186.,
        590.,
        17,
        LIGHT,
    );
    let group_label = if staff.grouped {
        "Linked   /   Unlink brigades"
    } else {
        "Link both brigades"
    };
    if button(
        &f.bold,
        m,
        Rect::new(823., 549., 266., 40.),
        group_label,
        staff.grouped,
    ) && hour < END
    {
        pending = Some(StaffOrder::Group(!staff.grouped));
    }

    text(
        &f.body,
        "ATK and HOLD include all staff bonuses. Hold applies in a province you already control.",
        186.,
        646.,
        17,
        DIM,
    );
    if let Some(order) = pending
        && let Err(error) = d.game.staff_order(side, order)
    {
        d.notify(error);
    }
}
