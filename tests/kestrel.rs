use frontier::Game;

// Seed 4 gives rail seven units per hour. Script both sides so changes to AI
// policy cannot change the reference campaign. Orders precede the named tick.
const SEED: u32 = 4;
const RAIL: usize = 0;
const VALLEY: usize = 1;
const ORDERS: [(u32, usize, usize); 3] = [(0, 1, VALLEY), (15, 1, RAIL), (35, 0, VALLEY)];

fn play_hour(game: &mut Game) {
    for (hour, side, route) in ORDERS {
        if game.hour == hour {
            game.order(side, route);
        }
    }
    game.tick();
}

#[test]
fn campaign_matches_hand_calculated_checkpoints() {
    let mut game = Game::new(SEED);
    for hour in 0..72 {
        play_hour(&mut game);
        assert_eq!(game.hour, hour + 1);

        // Power belongs to the tick just played. H22 as a state means 22
        // completed ticks, before the first tick of the rail closure.
        let power = match hour {
            0..=5 | 22..=29 => [0, 0],
            6..=11 => [5, 0],
            12..=14 | 39..=71 => [5, 5],
            15 | 17 => [3, 0],
            16 | 18 => [4, 0],
            19 | 21 | 31 | 33 => [3, 4],
            20 | 30 | 32 | 34 => [4, 3],
            35..=38 => [0, 5],
            _ => unreachable!(),
        };
        assert_eq!(game.log[hour as usize], power, "power during H{hour}");

        let (points, stock, shortage) = match game.hour {
            // Separate routes cost 75 each, then shared rail costs 24/25.
            // Side 0 scores 30 before H12, 14 while side 1 travels, then 1.
            22 => ([45, 2], [401, 400], [7, 7]),
            // Eight closed hours cost no stock but count as shortages.
            30 => ([45, 2], [401, 400], [15, 15]),
            // Shared rail costs 18/17, then 37 hours cost 185 each.
            // Add 3/2 shared points and 20 for side 1 during the last switch.
            72 => ([48, 24], [198, 198], [20, 20]),
            _ => continue,
        };
        assert_eq!(game.points, points, "points at H{}", game.hour);
        assert_eq!(game.stock, stock, "stock at H{}", game.hour);
        assert_eq!(game.shortage, shortage, "shortages at H{}", game.hour);
    }
    assert_eq!(game.orders, ORDERS);
    assert_eq!(game.log.len(), 72);
    let final_state = game.clone();
    game.order(0, RAIL);
    game.tick();
    assert_eq!(game, final_state, "finished campaigns must stay frozen");
}

#[test]
fn mid_closure_reload_matches_every_remaining_tick() {
    let mut live = Game::new(SEED);
    for _ in 0..26 {
        play_hour(&mut live);
    }
    assert_eq!(live.hour, 26);
    let mut loaded = Game::load(&live.encode()).expect("valid H26 save");
    assert_eq!(loaded, live);
    for hour in 26..72 {
        play_hour(&mut live);
        play_hour(&mut loaded);
        assert_eq!(loaded, live, "diverged after tick H{hour}");
    }
}

#[test]
fn same_seed_restart_reproduces_campaign() {
    let mut first = Game::new(SEED);
    for _ in 0..72 {
        play_hour(&mut first);
    }

    // Use the same reset operation as the desktop Restart button.
    let mut restarted = Game::new(first.seed);
    assert_eq!(restarted.hour, 0);
    assert!(restarted.orders.is_empty() && restarted.log.is_empty());
    for _ in 0..72 {
        play_hour(&mut restarted);
    }
    assert_eq!(restarted, first);
}
