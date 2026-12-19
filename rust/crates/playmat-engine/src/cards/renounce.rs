//! Renounce: "Sacrifice any number of permanents. You gain 2 life for each permanent sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Renounce.RenounceEffect", apply)];

/// Lets the controller sacrifice any number of permanents they control, then gain 2 life for each.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && !game.obj(p).phased_out)
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &perms, &perms, 0, usize::MAX, &rule)?;
    let mut amount = 0;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out {
            sacrifice(game, p);
            amount += 1;
        }
    }
    if amount > 0 {
        gain_life(game, you, amount * 2);
    }
    Some(())
}
