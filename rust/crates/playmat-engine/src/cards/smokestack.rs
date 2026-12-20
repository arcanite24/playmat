//! Smokestack: "At the beginning of each player's upkeep, that player sacrifices a permanent of their choice for each
//! soot counter on Smokestack."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Smokestack.SmokestackEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let src = game.obj(cx.source_id());
    let counters = if cx.source_on_battlefield(game) { &src.counters } else { &src.lki_counters };
    let count: i32 = counters.iter().filter(|(k, _)| k == "soot").map(|(_, n)| *n).sum();
    if count <= 0 {
        return Some(());
    }
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == player && !o.phased_out && !cant_be_sacrificed(game, p)
        })
        .collect();
    let amount = (count as usize).min(possible.len());
    if amount == 0 {
        return Some(());
    }
    let chosen = choose_cards(game, d, player, &possible, &possible, amount, amount, "permanents to sacrifice")?;
    for id in chosen {
        sacrifice(game, id);
    }
    Some(())
}
