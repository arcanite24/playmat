//! Monsoon: "At the beginning of each player's end step, tap all untapped Islands that player controls and Monsoon
//! deals X damage to the player, where X is the number of Islands tapped this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Monsoon.MonsoonEffect", apply)];

/// Taps all untapped Islands the active player controls and deals that much damage to them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let islands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out
                && game.obj(o).controller == player
                && !game.obj(o).tapped
                && game.has_subtype(o, "Island")
        })
        .collect();
    let mut damage = 0;
    for island in islands {
        tap(game, island);
        damage += 1;
    }
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), damage, false);
    }
    Some(())
}
