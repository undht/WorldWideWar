use frontier::{
    opponent::duel,
    world::{Country, World},
};

fn main() -> Result<(), String> {
    let world = World::kestrel()?;
    println!(
        "seed,adaptive_side,result,adaptive_losses,fixed_losses,adaptive_shortages,fixed_shortages,adaptive_changes,fixed_changes"
    );
    for seed in 0..20 {
        for (i, side) in [Country::Alder, Country::Veyra].into_iter().enumerate() {
            let game = duel(&world, seed, side)?;
            let result = match game.winner() {
                Some(winner) if winner == side => "win",
                Some(_) => "loss",
                None => "draw",
            };
            let j = 1 - i;
            println!(
                "{seed},{side:?},{result},{},{},{},{},{},{}",
                game.losses[i],
                game.losses[j],
                game.shortages[i],
                game.shortages[j],
                game.changes[i],
                game.changes[j]
            );
        }
    }
    Ok(())
}
