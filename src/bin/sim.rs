use frontier::Game;
fn main() {
    println!("seed,smart_side,margin,shortage,baseline_shortage,changes");
    for seed in 0..20 {
        for side in 0..2 {
            let mut g = Game::new(seed);
            while g.hour < 72 {
                g.order(side, g.ai(side));
                g.tick()
            }
            println!(
                "{seed},{side},{},{},{},{}",
                g.points[side] as i32 - g.points[1 - side] as i32,
                g.shortage[side],
                g.shortage[1 - side],
                g.orders.len()
            )
        }
    }
}
