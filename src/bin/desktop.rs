mod atlas;

use frontier::Game;
use macroquad::prelude::*;

fn arrival_label(game: &Game, route: usize) -> String {
    if route == game.route[0] {
        let eta = game.eta[0];
        if game.hour >= eta {
            return format!("Arrived H{eta}");
        }
        return format!("Arrival H{eta}");
    }

    let eta = if game.hour == 0 {
        [6, 12][route]
    } else {
        game.hour + 4
    };
    if eta >= 72 {
        return "Too late".into();
    }
    format!("Arrival H{eta}")
}

#[test]
fn arrival_stays_fixed_after_reaching_town() {
    let mut game = Game::new(1);
    assert_eq!(arrival_label(&game, 0), "Arrival H6");
    assert_eq!(arrival_label(&game, 1), "Arrival H12");
    for _ in 0..8 {
        game.tick();
    }
    assert_eq!(arrival_label(&game, 0), "Arrived H6");
    assert_eq!(arrival_label(&game, 1), "Arrival H12");
    game.order(0, 1);
    assert_eq!(arrival_label(&game, 1), "Arrival H12");
    for _ in 8..25 {
        game.tick();
    }
    assert_eq!(arrival_label(&game, 1), "Arrived H12");
}

fn label(s: &str, x: f32, y: f32, size: f32, c: Color) {
    draw_text(s, x, y, size, c);
}
fn button(x: f32, y: f32, w: f32, s: &str, on: bool) -> bool {
    let rect = Rect::new(x, y, w, 42.);
    let hover = rect.contains(mouse_position().into());
    draw_rectangle(
        x,
        y,
        w,
        42.,
        if hover {
            DARKGRAY
        } else {
            Color::from_hex(0x243b43)
        },
    );
    draw_rectangle_lines(x, y, w, 42., 2., if on { GOLD } else { GRAY });
    label(s, x + 10., y + 27., 19., WHITE);
    hover && is_mouse_button_pressed(MouseButton::Left)
}
fn config() -> Conf {
    let custom = arg_value("--window").and_then(|s| {
        let (ws, hs) = s.split_once('x').or_else(|| s.split_once('X'))?;
        let w = ws.trim().parse::<i32>().ok()?.max(640);
        let h = hs.trim().parse::<i32>().ok()?.max(480);
        Some((w, h))
    });
    let (width, height) = if let Some(wh) = custom {
        wh
    } else if flag("--classic") {
        (960, 600)
    } else if flag("--small") {
        (960, 540)
    } else if flag("--full-hd") {
        (1920, 1080)
    } else {
        (1280, 720)
    };
    Conf {
        window_title: "WorldWideWar | Kestrel Crossing".into(),
        window_width: width,
        window_height: height,
        window_resizable: !flag("--classic"),
        ..Default::default()
    }
}
fn flag(name: &str) -> bool {
    std::env::args().any(|arg| arg == name)
}
pub(crate) fn arg_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let prefix = format!("{name}=");
    for i in 1..args.len() {
        if args[i] == name {
            return args.get(i + 1).cloned();
        }
        if let Some(rest) = args[i].strip_prefix(&prefix) {
            return Some(rest.to_owned());
        }
    }
    None
}
fn load_startup_locale() -> frontier::locale::Locale {
    use frontier::{content, locale::Locale};
    let base_code = arg_value("--lang").unwrap_or_else(|| "en".into());
    let base = Locale::builtin(&base_code).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    if let Some(loc_path) = arg_value("--locale") {
        let path = std::path::Path::new(&loc_path);
        match content::validate_locale_file(path, &base, false) {
            Ok(cat) => {
                let mut merged = base;
                merged.merge_overrides(&cat);
                return merged;
            }
            Err(report) => {
                eprintln!("{report}");
                std::process::exit(1);
            }
        }
    }
    base
}
#[macroquad::main(config)]
async fn main() {
    if !flag("--classic") {
        return atlas::run().await;
    }
    let mut loc = load_startup_locale();
    let mut g = Game::new(1);
    let mut speed = 0;
    let mut elapsed = 0.;
    let mut note = loc.tr("classic.hint_start").to_owned();
    let path = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join("www-kestrel-v1.json");
    loop {
        if is_key_pressed(KeyCode::L) {
            let next = if loc.code() == "es" { "en" } else { "es" };
            if let Ok(l) = frontier::locale::Locale::builtin(next) {
                loc = l;
            }
        }
        clear_background(Color::from_hex(0x10232b));
        label(loc.tr("classic.title"), 30., 45., 34., WHITE);
        label(loc.tr("classic.subtitle"), 30., 75., 20., LIGHTGRAY);
        let hr = format!("{:02}", g.hour);
        label(
            &loc.fmt("classic.hour", &[("hour", &hr)]),
            754.,
            46.,
            26.,
            GOLD,
        );
        for r in 0..2 {
            let y = 148. + r as f32 * 110.;
            let c = if r == 0 { GOLD } else { SKYBLUE };
            let name = [loc.tr("classic.rail"), loc.tr("classic.road")][r];
            let n = g.supply(0, r);
            if button(30., y - 20., 180., name, g.route[0] == r) {
                g.order(0, r)
            }
            draw_line(240., 203., 330., y, 3., c);
            draw_line(330., y, 790., y, 3., c);
            draw_line(790., y, 875., 203., 3., c);
            for j in 0..5 {
                draw_circle(330. + 115. * j as f32, y, 7., c)
            }
            label(
                &format!(
                    "Capacity {}   |   Brigade {n}/5 per hour   |   {}",
                    g.capacity(r),
                    arrival_label(&g, r)
                ),
                315.,
                y - 19.,
                19.,
                if n < 5 { ORANGE } else { WHITE },
            );
            let units = match (g.route[0] == r, g.route[1] == r) {
                (true, true) => "1st Brigade + Rival",
                (true, false) => "1st Brigade",
                (false, true) => "Rival",
                _ => "Clear",
            };
            label(units, 330., y + 28., 18., c)
        }
        for (x, s) in [(240., "Depot"), (875., "Town")] {
            draw_circle(x, 203., 11., WHITE);
            label(s, x - 24., 238., 20., WHITE)
        }
        label(
            &format!(
                "Combat points     Brigade {}    /    Rival {}       Last hourly power {:?}",
                g.points[0],
                g.points[1],
                g.log.last().unwrap_or(&[0, 0])
            ),
            30.,
            337.,
            22.,
            WHITE,
        );
        let msg = if g.hour == 72 {
            match g.points[0].cmp(&g.points[1]) {
                std::cmp::Ordering::Greater => "Victory: Brigade holds town",
                std::cmp::Ordering::Less => "Defeat: Rival holds town",
                _ => "Draw: town contested",
            }
        } else if g.capacity(0) == 0 && g.route[0] == 0 {
            "Rail closed until H30. Switching to Valley road costs 4 hours."
        } else if g.supply(0, g.route[0]) < 5 {
            "Shortage: check route capacity above. Switching costs 4 hours in transit."
        } else if g.capacity(0) == 0 {
            "Fully supplied. Rail closed until H30."
        } else if g.hour >= 30 {
            "Fully supplied. Rail has reopened."
        } else {
            "Fully supplied. Rail closes from H22 until H30."
        };
        label(msg, 30., 380., 21., GOLD);
        label(loc.tr("classic.rule"), 30., 411., 19., LIGHTGRAY);
        for (i, s) in [
            loc.tr("classic.pause"),
            loc.tr("classic.play"),
            loc.tr("classic.fast"),
        ]
        .iter()
        .enumerate()
        {
            if button(30. + 110. * i as f32, 450., 100., s, speed == i) {
                speed = i
            }
        }
        if button(470., 450., 110., loc.tr("classic.restart"), false) {
            g = Game::new(g.seed);
            speed = 0;
            elapsed = 0.;
            note = "Scenario restarted.".into()
        }
        if button(600., 450., 110., loc.tr("classic.save"), false) {
            note = if std::fs::write(&path, g.encode()).is_ok() {
                "Saved.".into()
            } else {
                "Save failed.".into()
            }
        }
        if button(730., 450., 110., loc.tr("classic.load"), false) {
            if let Some(saved) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| Game::load(&s))
            {
                g = saved;
                speed = 0;
                elapsed = 0.;
                note = "Loaded.".into()
            } else {
                note = "No valid save found.".into()
            }
        }
        label(&note, 30., 550., 20., LIGHTGRAY);
        elapsed += get_frame_time() * [0., 1., 6.][speed];
        while elapsed >= 1. && g.hour < 72 {
            g.order(1, g.ai(1));
            g.tick();
            elapsed -= 1.
        }
        if g.hour == 72 {
            speed = 0
        }
        next_frame().await
    }
}
