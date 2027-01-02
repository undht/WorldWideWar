//! Campaign debrief. The objective at the deadline decides the outcome, even
//! when the last battle was elsewhere or the town changed hands peacefully.
use super::*;

fn outcome(g: &Campaign) -> (&'static str, u32) {
    match g.winner() {
        Some(side) if side == g.player => ("Victory", GREEN),
        Some(_) => ("Defeat", RED),
        None => ("Draw", BRASS),
    }
}

// History counts back from the newest battle, as in the reports panel.
fn objective_report(w: &World, g: &Campaign) -> (String, usize) {
    if let Some((index, b)) = g
        .battles
        .iter()
        .rev()
        .enumerate()
        .find(|(_, b)| b.site == w.objective())
    {
        return (
            format!(
                "Last battle at the crossing    /    H{}    ·    Alder {} vs Veyra {} power",
                b.hour, b.power[0], b.power[1]
            ),
            index,
        );
    }
    let capture = format!(" took {}", w.province(w.objective()).unwrap().name);
    let note = g
        .messages
        .iter()
        .rev()
        .find(|s| s.ends_with(&capture))
        .map_or("No battle was fought at the crossing.", String::as_str);
    (note.into(), 0)
}

fn metrics(g: &Campaign) -> [(&'static str, [u32; 2]); 4] {
    let provinces =
        SIDES.map(|side| g.control.values().filter(|&&c| c == Some(side)).count() as u32);
    [
        ("Provinces held", provinces),
        ("Strength lost (points)", g.losses),
        ("Undersupplied (brigade-hours)", g.shortages),
        ("Supply remaining (units)", g.stock),
    ]
}

pub(super) fn draw(w: &World, d: &mut Desk, f: &Type, m: Vec2) {
    let g = &d.game;
    let (title, accent) = outcome(g);
    let objective = &w.province(w.objective()).unwrap().name;
    let reason = match g.winner() {
        Some(side) => format!("{side:?} held {objective} at H{}.", g.hour),
        None => format!("Neither side held {objective} at H{}.", g.hour),
    };
    let (report, history) = objective_report(w, g);

    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.72));
    let frame = Rect::new(294., 100., 692., 520.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(295., 101., 690., 181.), INK);
    for x in [331., 804.] {
        line(vec2(x, 139.), vec2(x + 145., 139.), 1., 0x796c4d);
    }
    center(
        &f.bold,
        "C A M P A I G N    /    F I N A L    R E P O R T",
        640.,
        144.,
        13,
        BRASS,
    );
    center(&f.serif, title, 640., 199., 52, accent);
    center(&f.bold, &reason, 640., 231., 20, LIGHT);
    center(&f.body, &report, 640., 259., 16, DIM);

    text(&f.bold, "FIELD TOTALS", 332., 319., 14, BRASS);
    let columns = [703., 871.];
    for side in SIDES {
        let label = if side == g.player {
            format!("{side:?}  (you)")
        } else {
            format!("{side:?}")
        };
        center(
            &f.bold,
            &label,
            columns[side.index()],
            319.,
            17,
            side_color(side),
        );
    }
    let attrition = g
        .operations
        .as_ref()
        .map(|o| ("     From encirclement", o.attrition));
    let mut rows = metrics(g).to_vec();
    if let Some(row) = attrition {
        rows.insert(2, row)
    }
    let spacing = if g.operations.is_some() { 38. } else { 44. };
    for (i, (name, values)) in rows.into_iter().enumerate() {
        let y = 335. + spacing * i as f32;
        line(vec2(331., y), vec2(949., y), 1., 0x415658);
        text(&f.body, name, 332., y + 28., 17, LIGHT);
        for (x, v) in columns.into_iter().zip(values) {
            center(&f.bold, &v.to_string(), x, y + 28., 18, LIGHT);
        }
    }

    let action =
        |x, label, active| button(&f.bold, m, Rect::new(x, 540., 196., 44.), label, active);
    if action(331., f.tr("summary.return_map"), false) || is_key_pressed(KeyCode::Escape) {
        d.summary = false;
        d.reports = false;
    }
    if action(542., "Restart campaign", false) {
        d.summary = false;
        d.restart(w, d.game.player);
    }
    if action(753., "Battle reports", true) {
        d.summary = false;
        d.reports = true;
        d.history = history;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_at_deadline_decides_even_without_a_battle() {
        let w = World::kestrel().unwrap();
        let mut g = Campaign::new(&w, 4, Country::Alder);
        assert_eq!(outcome(&g).0, "Draw");
        g.units[0].at = w.objective();
        for _ in 0..END {
            g.tick(&w);
        }
        assert_eq!(outcome(&g).0, "Victory");
        assert!(
            objective_report(&w, &g)
                .0
                .contains("H1 · Alder took Kestrel Crossing")
        );
        g.player = Country::Veyra;
        assert_eq!(outcome(&g).0, "Defeat");
    }

    #[test]
    fn review_opens_the_last_objective_battle_not_a_later_skirmish() {
        let w = World::kestrel().unwrap();
        let mut g = Campaign::new(&w, 4, Country::Alder);
        g.units[0].at = w.objective();
        g.units[2].at = w.objective();
        g.tick(&w);
        let mut later = g.battles[0].clone();
        later.site = w.depot();
        later.hour += 1;
        g.battles.push(later);
        let (report, index) = objective_report(&w, &g);
        assert_eq!(index, 1);
        assert!(report.contains("H1 "));
        assert_eq!(metrics(&g)[1].1, g.battles[0].losses);
    }
}
