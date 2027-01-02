//! Factory assignments and the last completed replacement shift.
use super::*;
use frontier::industry::{FACTORIES, IndustryOrder, Product};

pub(super) fn draw(d: &mut Desk, f: &Type, m: Vec2) {
    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(154., 60., 972., 600.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    text(&f.serif, f.tr("industry.title"), 188., 111., 36, LIGHT);
    if button(
        &f.bold,
        m,
        Rect::new(986., 88., 108., 38.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        d.menu = Menu::None;
        return;
    }
    let Some(strategy) = &d.game.strategy else {
        text(
            &f.body,
            "Restart the campaign to enable production orders.",
            188.,
            181.,
            20,
            LIGHT,
        );
        return;
    };
    let side = d.game.player;
    let line = &strategy.industry[side.index()];
    let shift = line.last;
    let live = d.game.hour < END;
    text(
        &f.bold,
        &format!(
            "{}    /    H{}    /    STOCKS   +   LAST HOUR'S OUTPUT",
            country(Some(side)),
            d.game.hour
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

    text(&f.bold, "PRODUCTION QUEUE", 203., 254., 14, BRASS);
    center(&f.bold, "FACTORIES", 510., 254., 14, BRASS);
    text(&f.bold, "COST / ITEM", 623., 254., 14, BRASS);
    center(&f.bold, "LAST HOUR", 860., 254., 14, BRASS);
    center(&f.bold, "STEEL PRIORITY", 1004., 254., 14, BRASS);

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
        let count = line.factories(product);
        center(&f.bold, &count.to_string(), 508., y + 7., 22, LIGHT);
        for (x, symbol, assigned) in [
            (457., "−", count.checked_sub(1)),
            (559., "+", count.checked_add(1)),
        ] {
            let rect = Rect::new(x - 19., y - 19., 38., 38.);
            if let Some(new_count) = assigned.filter(|&n| live && n <= FACTORIES) {
                if button(&f.bold, m, rect, symbol, false) {
                    let rifles = if product == Product::Rifles {
                        new_count
                    } else {
                        FACTORIES - new_count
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
        "Each + moves one factory from the other queue. The first queue draws steel before the second.",
        188.,
        411.,
        16,
        DIM,
    );
    text(
        &f.bold,
        &format!(
            "LAST SHIFT     /     {} of {} replacements sent     /     {} this campaign",
            shift.replaced, shift.requested, line.total_replaced
        ),
        188.,
        451.,
        16,
        BRASS,
    );
    let (heading, advice, tint) = if let Some(reason) = shift.shortage {
        let (heading, advice) = reason.advice();
        (heading, advice, RED)
    } else if d.game.hour == 0 {
        (
            "Ready for the first shift",
            "Start the clock to produce equipment and send replacements after combat.",
            GREEN,
        )
    } else if shift.requested == 0 {
        (
            "No replacements requested",
            "Equipment and recruits stay in reserve until a brigade needs them.",
            GREEN,
        )
    } else {
        (
            "All requests filled",
            "The weakest surviving brigades receive replacements first.",
            GREEN,
        )
    };
    fill(Rect::new(188., 466., 905., 80.), INK);
    fill(Rect::new(188., 466., 4., 80.), tint);
    text(&f.bold, heading, 208., 498., 20, tint);
    text(&f.body, advice, 208., 525., 17, LIGHT);
    text(&f.bold, "FIELD GUIDE", 188., 576., 14, BRASS);
    text(
        &f.body,
        "A damaged brigade with full supply regains 1 strength per hour for 1 rifle, 1 kit and 1 recruit.",
        188.,
        602.,
        17,
        LIGHT,
    );
    text(
        &f.body,
        "Plains yield steel and cloth, hills yield steel, forests yield cloth. Every two provinces provide one recruit.",
        188.,
        628.,
        16,
        DIM,
    );
    if let Some(change) = order
        && let Err(error) = d.game.industry_order(side, change)
    {
        d.notify(error);
    }
}
